//! Os scripts dos ataques que so os gigantes tem (`performAttack` das `*3xEntity` e do
//! `GiantKaiju`): o SIGHT, o POUNCE do Leatherback, o MAUL, o GORE, a FEINT e o FALLEN / RISE do
//! Knifehead. O agarrao em si (pancadas, braco arrancado, soltar) corre no `server` com a `Grab`
//! de cada um; aqui fica o que acontece em cada tick do ataque.

use crate::fx;
use crate::giant_ai::GiantMob;
use crate::giant_attacks as ga;
use crate::hits::{self, Who};
use crate::jserver::{self, HitKind};
use crate::kstrike::Ctx;
use mod_api::{PermissionLevel, ServerHost};

/// O que o script pede ao resto do tick do Kaiju.
#[derive(Default, Debug)]
pub struct GOut {
    /// Jaeger agarrado agora (o `server` cria o `Hold` com a `Grab` do ataque).
    pub seized: Option<u32>,
    /// `interruptAttack`.
    pub interrupt: bool,
    /// `reel(ticks)`.
    pub reel: i32,
    /// `move(MoverType.SELF, v)`: deslocamento direto neste tick (sem a inercia da caminhada).
    pub shift: Option<[f64; 2]>,
    /// `stopMoving`.
    pub stop: bool,
    /// `turnTowards(yaw, passo)`.
    pub turn: Option<(f32, f32)>,
    /// `plantStep(forca)`: os dois pes batem (som e poeira).
    pub plant: Option<f32>,
    /// `gait().land()`: o salto acabou, os pes plantam onde estao.
    pub land: bool,
    /// `forceAttack(id)`.
    pub force: Option<i32>,
    /// `setHealth(min(max, vida + x))`: cura.
    pub heal: Option<f32>,
    /// `takeOff()` (Otachi).
    pub take_off: bool,
    /// `attackTicks = x`: o relogio do ataque pula (mergulho que bateu antes da hora).
    pub skip_to: Option<i32>,
    /// `giant.release()`: o Kaiju largou quem segurava (sem arremesso).
    pub release: bool,
}

/// `loccent`: aviso a todos os jogadores a menos de 240 blocos (`distanceToSqr < 57600`).
pub fn loccent(host: &mut dyn ServerHost, c: &Ctx, said: &str, colour: &str) {
    loccent_from(host, c.me, said, colour);
}

pub fn loccent_from(host: &mut dyn ServerHost, me: mod_api::EntityRef, said: &str, colour: &str) {
    let text = said.replace('\\', "\\\\").replace('"', "\\\"");
    let line = format!("title @a[distance=..240] actionbar {{\"text\":\"LOCCENT: {text}\",\"color\":\"{colour}\"}}");
    me.run_command(host, &line, PermissionLevel::Gamemasters, true);
}

/// Mensagem na barra so para o piloto de um Jaeger.
fn tell_pilot(host: &mut dyn ServerHost, c: &Ctx, jaeger: u32, said: &str) {
    if let Some(p) = jserver::pilot_of(c.jaegers, jaeger).and_then(|p| host.entity(p)) {
        let line = format!("title @s actionbar {{\"text\":\"{said}\"}}");
        p.run_command(host, &line, PermissionLevel::Gamemasters, true);
    }
}

fn add(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

/// O script do ataque `a` no tick `t` (chamado depois do `performAttack` comum).
pub fn perform(c: &mut Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, t: i32, out: &mut GOut) {
    let a = c.attack;
    // `GiantKaiju.performAttack`: o SIGHT rosna no tick 10 e vira para o alvo.
    if a.name == "sight" {
        if t == 10 {
            fx::play(host, c.me, fx::ev::KAIJU_GROWL, c.pos, 6.0, 0.75);
            loccent(host, c, "Contact. It has seen you.", "gold");
        }
        if let Some((_, p, _)) = c.target {
            out.turn = Some((hits::yaw_towards(c.pos, p), crate::server::turn_speed(c.name)));
        }
        return;
    }
    match (c.name, a.name) {
        ("leatherback", "pounce") => pounce(c, gm, host, t, out),
        ("leatherback", "smash") if t == a.impact => {
            let f = c.forward();
            c.body_fall(host, add(c.pos, f, 18.0), 24.0);
        }
        ("knifehead", "maul") => maul(c, host, t, out),
        ("otachi", "dive") => dive(c, gm, host, t, out),
        ("otachi", "sky_carry") => carry(c, gm, host, t, out),
        ("slattern", "throat_lift") => lift(c, gm, host, t, out),
        ("slattern", "call_for_aid") => call(c, gm, host, t),
        ("knifehead", "gore") => gore(c, gm, host, t, out),
        ("knifehead", "feint") => {
            if t == 2 {
                fx::play(host, c.me, fx::ev::KAIJU_GROWL, c.pos, 5.0, 1.1);
            } else if t == a.impact {
                fx::play(host, c.me, fx::ev::KAIJU_BITE, c.pos, 6.0, 0.9);
                shake(host, c, c.pos, 0.9, 110.0);
            } else if t == a.impact + 6 {
                fx::play(host, c.me, fx::ev::KAIJU_GROWL, c.pos, 6.0, 0.8);
            }
        }
        ("knifehead", "fallen") => {
            // O "fingir de morto" (desligado no original: `FALSE_ENDING_ON = false`).
            if t == 2 {
                fx::play(host, c.me, fx::ev::KAIJU_STAGGER, c.pos, 7.0, 0.8);
            } else if t == 50 {
                out.plant = Some(1.4);
                c.body_fall(host, c.pos, 50.0);
            } else if t == 66 {
                loccent(host, c, "No life signs. Good work.", "green");
            } else if t == 130 - 1 {
                out.force = Some(ga::knifehead::RISE.id);
            }
        }
        ("knifehead", "second_wind") => {
            if t == 3 {
                fx::play(host, c.me, fx::ev::KAIJU_GROWL, c.pos, 7.0, 0.65);
                loccent(host, c, "It's still alive!", "red");
            } else if t == ga::knifehead::RISE.duration - 1 {
                let max = crate::server::max_health(c.stats);
                out.heal = Some(max * 0.08);
                out.force = Some(crate::attacks::knifehead::ROAR.id);
            }
        }
        _ => {}
    }
}

/// `ModNetworking.shakeAround`: tremor de camera nos pilotos perto (o port manda pelo Jaeger).
fn shake(host: &mut dyn ServerHost, c: &Ctx, at: [f64; 3], power: f32, radius: f64) {
    jserver::shake_around(c.jaegers, host, at, power, radius);
}

/// `Leatherback3xEntity.pounce`: agacha mirando, salta 14 ticks antes do impacto ate 18 blocos do
/// alvo, cai com os punhos (34) e agarra o Jaeger; o `server` martela de 12 em 12 ticks (30) e
/// arranca o braco no 36 se estiver em risco. Sem ninguem nas maos: cambaleia 50.
fn pounce(c: &mut Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, t: i32, out: &mut GOut) {
    let impact = ga::leatherback::POUNCE.impact;
    let leap = impact - 14;
    if t == 2 {
        fx::play(host, c.me, fx::ev::KAIJU_GROWL, c.pos, 6.0, 0.85);
    }
    if t < leap {
        out.stop = true;
        if let Some((_, p, _)) = c.target {
            out.turn = Some((hits::yaw_towards(c.pos, p), crate::server::turn_speed(c.name)));
            let (dx, dz) = (p[0] - c.pos[0], p[2] - c.pos[2]);
            let d = (dx * dx + dz * dz).sqrt();
            gm.pounce_to = Some(if d < 0.001 {
                c.pos
            } else {
                let k = (d - 18.0).max(0.0) / d;
                [c.pos[0] + dx * k, c.pos[1], c.pos[2] + dz * k]
            });
        }
        return;
    }
    if t == leap {
        out.plant = Some(1.2);
        fx::play(host, c.me, fx::ev::KAIJU_ROAR, c.pos, 9.0, 0.9);
        fx::play(host, c.me, fx::ev::KAIJU_CHARGE, c.pos, 9.0, 0.7);
    }
    if t < impact {
        if let Some(to) = gm.pounce_to {
            let n = (impact - t).max(1) as f64;
            out.shift = Some([(to[0] - c.pos[0]) / n, (to[2] - c.pos[2]) / n]);
        }
        return;
    }
    if t == impact {
        let f = c.forward();
        let fists = [c.pos[0] + f[0] * 18.0, c.pos[1] + 14.0, c.pos[2] + f[2] * 18.0];
        out.plant = Some(1.5);
        out.land = true;
        c.body_fall(host, add(c.pos, f, 10.8), 30.0);
        for tg in c.gather(host, fists, 16.0) {
            if out.seized.is_some() || !matches!(tg.who, Who::Jaeger(_)) || !tg.in_sphere(fists, 16.0) {
                continue;
            }
            let from = c.pos;
            c.hit_target(host, &tg, 34.0, from, 0.0, 0.0, HitKind::Held);
            out.seized = Some(tg.id());
        }
        if out.seized.is_none() {
            out.reel = 50;
        }
    }
}

/// `Knifehead3xEntity.maul`: agarra com as maos (36 a frente, 28 acima, raio 15), 30 de dano;
/// o `server` morde de 13 em 13 ticks (32) e arranca o braco no 39. Sem ninguem: o ataque acaba.
fn maul(c: &mut Ctx, host: &mut dyn ServerHost, t: i32, out: &mut GOut) {
    let impact = ga::knifehead::MAUL.impact;
    if t == 3 {
        fx::play(host, c.me, fx::ev::KAIJU_GROWL, c.pos, 5.0, 1.05);
    } else if t == impact - 4 {
        out.plant = Some(1.0);
        fx::play(host, c.me, fx::ev::KAIJU_SWIPE, c.pos, 6.0, 0.7);
    }
    if t == impact {
        let f = c.forward();
        let hands = [c.pos[0] + f[0] * 36.0, c.pos[1] + 28.0, c.pos[2] + f[2] * 36.0];
        for tg in c.gather(host, hands, 15.0) {
            if out.seized.is_some() || !matches!(tg.who, Who::Jaeger(_)) || !tg.in_sphere(hands, 15.0) {
                continue;
            }
            let from = c.pos;
            c.hit_target(host, &tg, 30.0, from, 0.0, 0.0, HitKind::Held);
            out.seized = Some(tg.id());
        }
        if out.seized.is_none() {
            out.interrupt = true;
        }
    }
}

/// `Knifehead3xEntity.gore`: recua mirando a cabine, afunda e estoca com a lamina da cabeca (um
/// feixe de 46 blocos). No Jaeger tira 30% do casco e prende sem chance de lutar; errou, cambaleia
/// 80. Uma vez so.
fn gore(c: &mut Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, t: i32, out: &mut GOut) {
    let impact = ga::knifehead::GORE.impact;
    if t == 2 {
        fx::play(host, c.me, fx::ev::KAIJU_CHARGE_UP, c.pos, 6.0, 0.8);
    } else if t == impact - 22 {
        fx::play(host, c.me, fx::ev::KAIJU_GROWL, c.pos, 6.0, 0.75);
    } else if t == impact - 5 {
        out.plant = Some(1.3);
        fx::play(host, c.me, fx::ev::KAIJU_SWIPE, c.pos, 8.0, 0.5);
    }
    if t < impact - 9 {
        if let Some((_, p, h)) = c.target {
            out.turn = Some((hits::yaw_towards(c.pos, p), crate::server::turn_speed(c.name) * 0.8));
            gm.gore_aim = Some([p[0], p[1] + h * 0.85, p[2]]);
        }
    }
    if t < impact - 18 {
        if let Some((_, p, _)) = c.target {
            let (ax, az) = (c.pos[0] - p[0], c.pos[2] - p[2]);
            let l = (ax * ax + az * az).sqrt();
            if l > 0.01 && l < 55.0 {
                out.shift = Some([ax / l * 0.55, az / l * 0.55]);
            }
        }
    }
    if t == impact {
        gore_strike(c, gm, host, out);
    }
}

fn gore_strike(c: &mut Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, out: &mut GOut) {
    gm.gore_spent = true;
    let f = c.forward();
    let from = [c.pos[0] + f[0] * 22.0, c.pos[1] + 42.0, c.pos[2] + f[2] * 22.0];
    let mut aim = gm.gore_aim.unwrap_or(add(from, f, 40.0));
    if let Some((e, p, h)) = c.target {
        if jserver::stats_of(c.jaegers, e.id()).is_some() {
            let pod = [p[0], p[1] + h * 0.85, p[2]];
            let at = hits::dist2(pod, from).sqrt();
            let off = hits::yaw_delta(hits::yaw_towards(c.pos, p), c.yaw);
            if off < 30.0 && at < 44.0 {
                aim = pod;
            }
        }
    }
    let d = [aim[0] - from[0], aim[1] - from[1], aim[2] - from[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
    let dir = [d[0] / l, d[1] / l, d[2] / l];
    let end = add(from, dir, 46.0);
    let mid = add(from, dir, 23.0);
    let mut landed = false;
    for tg in c.gather(host, mid, 23.0 + 5.0) {
        if !tg.in_beam(from, end, 5.0) {
            continue;
        }
        let jaeger = matches!(tg.who, Who::Jaeger(_));
        let dmg = match jserver::stats_of(c.jaegers, tg.id()) {
            Some(s) if jaeger => s.health * 0.3,
            _ => 120.0,
        };
        let me = c.pos;
        if !c.deliver(host, &tg, dmg, me, 0.1 * c.pace(), 0.0, HitKind::Heavy) {
            continue;
        }
        landed = true;
        let at = add([tg.pos[0], tg.pos[1] + tg.h * 0.85, tg.pos[2]], dir, -14.0);
        fx::show(host, c.me, &fx::sparks_cmds(at, 0.8 * c.size() as f32));
        shake(host, c, at, 3.0, 170.0);
        fx::play(host, c.me, fx::ev::JAEGER_IMPACT, at, 12.0, 0.5);
        if jaeger && out.seized.is_none() {
            out.seized = Some(tg.id());
            fx::play(host, c.me, fx::ev::JAEGER_ALARM, at, 10.0, 1.0);
            tell_pilot(host, c, tg.id(), "CONN-POD BREACHED");
        }
    }
    if !landed {
        out.reel = 80;
    }
}

/// `OtachiEntity.dive`: no tick 1 sobe para 20 x size acima do alvo, no 18 mergulha nele (urro e
/// asas); bate no impacto ou antes, se colidir depois do tick 20: esfera de 7 (42), `groundSmash`
/// de 11 x size (14) e volta a subir 18 x size.
fn dive(c: &mut Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, t: i32, out: &mut GOut) {
    let imp = crate::attacks::otachi::DIVE.impact;
    let size = c.size();
    if t == 1 {
        gm.dive_target = Some(match c.target {
            Some((_, p, _)) => [p[0], p[1] + 20.0 * size, p[2]],
            None => [c.pos[0], c.pos[1] + 12.0 * size, c.pos[2]],
        });
    }
    if t == 18 {
        gm.dive_target = Some(match c.target {
            Some((_, p, h)) => [p[0], p[1] + h * 0.4, p[2]],
            None => [c.pos[0], c.pos[1] - 16.0 * size, c.pos[2]],
        });
        fx::play(host, c.me, fx::ev::KAIJU_ROAR, c.pos, 12.0, 1.2);
        fx::play(host, c.me, fx::ev::KAIJU_WINGS, c.pos, 10.0, 1.2);
    }
    let impact_now = t == imp || (t > 20 && t < imp && gm.collided);
    if impact_now && gm.dive_target.is_some() && t <= imp {
        let at = c.pos;
        c.sphere(host, [at[0], at[1] + 2.0, at[2]], 7.0, 42.0, 2.4, 0.8);
        let floor = surface(host, c.level, at[0], at[2], at[1] + 2.0).unwrap_or(at[1]);
        c.ground_smash(host, [at[0], floor, at[2]], 11.0 * size, 14.0, 3.0);
        gm.dive_target = Some([at[0], at[1] + 18.0 * size, at[2]]);
        out.skip_to = Some(imp + 1);
    }
    if t > imp + 18 {
        gm.dive_target = None;
    }
}

/// `Otachi3xEntity.carry`: chega a 4 blocos do Jaeger, agarra com as patas (12 a frente, 12 acima,
/// raio 20), decola e leva para cima (`flightGoal`); solta no impacto + 150. Uma vez por luta.
fn carry(c: &mut Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, t: i32, out: &mut GOut) {
    let imp = ga::otachi::CARRY.impact;
    if t == 2 {
        fx::play(host, c.me, fx::ev::KAIJU_ROAR, c.pos, 10.0, 1.1);
        fx::play(host, c.me, fx::ev::KAIJU_WINGS, c.pos, 10.0, 0.7);
    }
    if t < imp {
        if let Some((te, p, _)) = c.target {
            out.turn = Some((hits::yaw_towards(c.pos, p), crate::server::turn_speed(c.name)));
            let way = [p[0] - c.pos[0], p[2] - c.pos[2]];
            let d = (way[0] * way[0] + way[1] * way[1]).sqrt();
            let tw = c.gather(host, p, 2.0).into_iter().find(|g| g.id() == te.id()).map_or(0.0, |g| g.w);
            let need = d - (c.w() * 0.5 + tw * 0.5 + 4.0);
            if need > 0.0 && d > 0.001 {
                let k = need / d / (imp - t).max(1) as f64;
                out.shift = Some([way[0] * k, way[1] * k]);
            }
        }
        return;
    }
    if t == imp {
        let f = c.forward();
        let claws = [c.pos[0] + f[0] * 12.0, c.pos[1] + 12.0, c.pos[2] + f[2] * 12.0];
        for tg in c.gather(host, claws, 20.0) {
            if out.seized.is_some() || !matches!(tg.who, Who::Jaeger(_)) || !tg.in_sphere(claws, 20.0) {
                continue;
            }
            out.seized = Some(tg.id());
            gm.carrying = Some(tg.id());
            gm.carry_from = Some(c.pos);
            gm.carry_spent = true;
            out.take_off = true;
            jserver::set_carrier(c.jaegers, tg.id(), Some(c.id()));
            loccent(host, c, "It's taking you up! Break free, or cut it loose!", "red");
        }
        if gm.carrying.is_none() {
            gm.carry_spent = true;
            out.interrupt = true;
        }
        return;
    }
    if gm.carrying.is_some() {
        if t % 9 == 0 {
            fx::play(host, c.me, fx::ev::KAIJU_WINGS, c.pos, 10.0, 0.75);
        }
        if t >= imp + 150 {
            let_go(c, gm, host, out, true);
        }
    }
}

/// `Slattern3xEntity.lift`: pega pela garganta (60 a frente, 30 acima, raio 26), 30 de dano, ergue
/// (`holdPoint`); o `server` morde de 16 em 16 (15) e larga no impacto + 96.
fn lift(c: &mut Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, t: i32, out: &mut GOut) {
    let imp = ga::slattern::LIFT.impact;
    if t == 4 {
        fx::play(host, c.me, fx::ev::KAIJU_GROWL, c.pos, 8.0, 0.7);
    } else if t == imp - 6 {
        fx::play(host, c.me, fx::ev::KAIJU_SWIPE, c.pos, 10.0, 0.5);
    }
    if t == imp {
        let f = c.forward();
        let jaws = [c.pos[0] + f[0] * 60.0, c.pos[1] + 30.0, c.pos[2] + f[2] * 60.0];
        for tg in c.gather(host, jaws, 26.0) {
            if out.seized.is_some() || !matches!(tg.who, Who::Jaeger(_)) || !tg.in_sphere(jaws, 26.0) {
                continue;
            }
            let from = c.pos;
            c.hit_target(host, &tg, 30.0, from, 0.0, 0.0, HitKind::Held);
            out.seized = Some(tg.id());
            gm.lifted = Some(tg.id());
            jserver::set_carrier(c.jaegers, tg.id(), Some(c.id()));
            fx::play(host, c.me, fx::ev::KAIJU_ROAR, c.pos, 14.0, 0.6);
            loccent(host, c, "It has you by the throat! Break free, or punch your way out!", "red");
        }
        if gm.lifted.is_none() {
            out.interrupt = true;
        }
        return;
    }
    if let Some(j) = gm.lifted {
        if (t - imp) % 16 == 0 {
            if let Some(jp) = host.entity(j).and_then(|e| e.position(&*host)) {
                shake(host, c, jp, 1.4, 160.0);
            }
        }
        if t >= imp + 96 {
            let_go(c, gm, host, out, true);
        }
    }
}

/// `drop` (Otachi) / `letGo` (Slattern): o Jaeger carregado cai; `meant` = soltou de proposito.
fn let_go(c: &Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, out: &mut GOut, meant: bool) {
    let otachi = gm.carrying.is_some();
    let Some(j) = gm.carrying.take().or(gm.lifted.take()) else { return };
    gm.carry_from = None;
    jserver::set_carrier(c.jaegers, j, None);
    jserver::release(c.jaegers, j, None);
    out.release = true;
    if meant {
        if otachi {
            fx::play(host, c.me, fx::ev::KAIJU_ROAR, c.pos, 12.0, 1.0);
            loccent(host, c, "It let go! Brace for impact!", "red");
        } else {
            loccent(host, c, "It's dropping you! Brace!", "red");
        }
    }
}

/// `Slattern3xEntity.call`: chama ajuda uma vez (abaixo de 40%): um Scunner gigante se ha dois ou
/// mais jogadores, senao um Karloff, 110 blocos para la do alvo e 30 de lado.
fn call(c: &mut Ctx, gm: &mut GiantMob, host: &mut dyn ServerHost, t: i32) {
    let imp = ga::slattern::CALL.impact;
    if t == 4 {
        loccent(host, c, "It's calling for help! Second signature inbound!", "red");
    }
    if t != imp || gm.called {
        return;
    }
    gm.called = true;
    fx::play(host, c.me, fx::ev::KAIJU_ROAR, c.pos, 20.0, 0.45);
    let f = c.forward();
    let away = match c.target {
        Some((_, p, _)) => [p[0] - c.pos[0], p[2] - c.pos[2]],
        None => [-f[0], -f[2]],
    };
    let len = (away[0] * away[0] + away[1] * away[1]).sqrt();
    let dir = if len * len < 1.0e-4 { [f[0], f[2]] } else { [away[0] / len, away[1] / len] };
    // `Vec3.yRot(1.2)`.
    let (cs, sn) = (1.2f64.cos(), 1.2f64.sin());
    let side = [dir[0] * cs + dir[1] * sn, dir[1] * cs - dir[0] * sn];
    let (x, z) = (c.pos[0] + dir[0] * 110.0 + side[0] * 30.0, c.pos[2] + dir[1] * 110.0 + side[1] * 30.0);
    let y = surface(host, c.level, x, z, c.pos[1] + 120.0).unwrap_or(c.pos[1]);
    let mut players = 0;
    let _ = c.level.visit_online_players(&*host, &mut |_| {
        players += 1;
        std::ops::ControlFlow::Continue(())
    });
    let kind = if players >= 2 { "rim:scunner" } else { "rim:karloff" };
    let at = [x, y, z];
    if let Ok(Some(aid)) = c.level.summon(host, kind, at, mod_api::Compound::new()) {
        let yaw = hits::yaw_towards(at, c.pos);
        aid.teleport_to(host, at, Some([yaw, 0.0]));
    }
}

/// `getHeight(MOTION_BLOCKING_NO_LEAVES)`: o primeiro piso de `from` para baixo (ate 320 blocos).
pub fn surface(host: &dyn mod_api::Host, level: mod_api::LevelRef, x: f64, z: f64, from: f64) -> Option<f64> {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let top = from.floor() as i32;
    let mut y = top;
    while y >= top - 320 {
        if let Some(h) = level.block_floor_height(host, [bx, y, bz]) {
            if h.is_finite() {
                return Some(y as f64 + h);
            }
        }
        y -= 1;
    }
    None
}
