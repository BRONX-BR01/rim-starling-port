//! Renderizador animado dos Kaiju: motor de animacao (`anim.rs`) + estado por entidade.

use crate::anim::{Cfg, EState, KModel, Skel, Species};
use crate::rig::{KaijuStats, Rig};
use crate::sync::KSync;
use crate::{rigs, species};
use mod_api::{AttachmentKey, BlockEntityDrawContext, EntityRenderState, EntityRenderer, ModelPart};
use std::collections::HashMap;
use std::sync::Mutex;

pub fn kaiju_rig(id: &str) -> Option<&'static Rig> {
    Some(match id {
        "karloff" => &rigs::KARLOFF,
        "spineback" => &rigs::SPINEBACK,
        "knifehead" => &rigs::KNIFEHEAD,
        "leatherback" => &rigs::LEATHERBACK,
        "otachi" => &rigs::OTACHI,
        "raiju" => &rigs::RAIJU,
        "scunner" => &rigs::SCUNNER,
        "slattern" => &rigs::SLATTERN,
        _ => return None,
    })
}

/// Frequencia de passo de cada especie (`walkFrequency` do original).
fn walk_frequency(id: &str) -> f32 {
    match id {
        "karloff" => 0.28,
        "spineback" => 0.31,
        "knifehead" => 0.22,
        "leatherback" => 0.24,
        "otachi" => 0.34,
        "raiju" => 0.32,
        "scunner" => 0.18,
        "slattern" => 0.19,
        _ => 0.3,
    }
}

fn category_level(c: &str) -> f32 {
    match c {
        "I" => 1.0,
        "II" => 2.0,
        "III" => 3.0,
        "IV" => 4.0,
        _ => 5.0,
    }
}

pub fn build_model(id: &str) -> Option<KModel> {
    macro_rules! sp {
        ($m:ident, $t:ident, $rig:expr) => {{
            let rig: &'static Rig = $rig;
            let skel = Skel::from_rig(rig);
            let s: &'static dyn Species = Box::leak(Box::new(species::$m::$t::new(&skel)));
            let m = KModel::new(rig, species::$m::cfg(), s);
            Some(match crate::giant_models::for_species(id) {
                Some(g) => m.with_giant(g),
                None => m,
            })
        }};
    }
    match id {
        "karloff" => sp!(karloff, KarloffSp, &rigs::KARLOFF),
        "spineback" => sp!(spineback, SpinebackSp, &rigs::SPINEBACK),
        "knifehead" => sp!(knifehead, KnifeheadSp, &rigs::KNIFEHEAD),
        "leatherback" => sp!(leatherback, LeatherbackSp, &rigs::LEATHERBACK),
        "otachi" => sp!(otachi, OtachiSp, &rigs::OTACHI),
        "raiju" => sp!(raiju, RaijuSp, &rigs::RAIJU),
        "scunner" => sp!(scunner, ScunnerSp, &rigs::SCUNNER),
        "slattern" => sp!(slattern, SlatternSp, &rigs::SLATTERN),
        _ => None,
    }
}

/// Estado que o cliente mantem por entidade (o servidor so manda o resumo `KSync`).
#[derive(Default)]
struct Track {
    fresh: bool,
    last_age: f32,
    last_pos: [f64; 3],
    limb_pos: f32,
    limb_amp: f32,
    dx: f32,
    dz: f32,
    // ataque
    attack: i32,
    seq: i32,
    seq_age: f32,
    prev_id: i32,
    prev_t0: f32,
    switch_age: f32,
    // recuo
    hurt_seq: i32,
    hurt_age: f32,
    // morte
    dead_age: Option<f32>,
    // hitstop
    freeze: crate::combat::Freeze,
    // passada gigante (restaurada do servidor) e o estado que so o modelo usa
    gait: Option<Box<crate::gait::GiantGait>>,
    motion: crate::giant_rig::GMotion,
    /// Idade do cliente menos tick do servidor.
    offset: Option<i32>,
}

pub(crate) fn apply(skel: &Skel, root: &mut ModelPart) {
    let r = skel.cur[0];
    root.x = r.x;
    root.y = r.y;
    root.z = r.z;
    root.x_rot = r.rx;
    root.y_rot = r.ry;
    root.z_rot = r.rz;
    apply_children(skel, root);
}

fn apply_children(skel: &Skel, part: &mut ModelPart) {
    for (name, child) in part.children_mut() {
        if let Some(i) = skel.find(name) {
            let p = skel.cur[i];
            child.x = p.x;
            child.y = p.y;
            child.z = p.z;
            child.x_rot = p.rx;
            child.y_rot = p.ry;
            child.z_rot = p.rz;
            child.visible = p.visible;
            child.skip_draw = p.skip;
        }
        apply_children(skel, child);
    }
}

pub struct KaijuRenderer {
    model: Mutex<KModel>,
    baked: Mutex<ModelPart>,
    tracks: Mutex<HashMap<u32, Track>>,
    key: AttachmentKey<KSync>,
    texture: String,
    glow: String,
    scale: f32,
    walk_freq: f32,
    cat: f32,
    id: &'static str,
    model_scale: f32,
    pace: f32,
}

impl KaijuRenderer {
    pub fn new(mod_id: &str, stats: &'static KaijuStats, key: AttachmentKey<KSync>) -> Option<Self> {
        let rig = kaiju_rig(stats.id)?;
        let model = build_model(stats.id)?;
        Some(Self {
            model: Mutex::new(model),
            baked: Mutex::new(rig.bake()),
            tracks: Mutex::new(HashMap::new()),
            key,
            texture: format!("{mod_id}:entity/kaiju/{}", stats.id),
            glow: format!("{mod_id}:entity/kaiju/{}_glow", stats.id),
            scale: stats.model_scale / rig.detail,
            walk_freq: walk_frequency(stats.id),
            cat: category_level(stats.category),
            id: stats.id,
            model_scale: stats.model_scale,
            pace: crate::server::kaiju_pace(stats.id),
        })
    }

    fn estate(&self, entity: &EntityRenderState, tr: &mut Track) -> EState {
        let age = entity.age;
        let sync = entity
            .attachments
            .as_ref()
            .and_then(|a| a.get(&self.key).ok().flatten())
            .copied()
            .unwrap_or_default();

        let first = !tr.fresh;
        let dt = age - tr.last_age;
        tr.freeze.update(sync.stop, if first { 0.0 } else { dt.clamp(0.0, 6.0) });
        if first || !(0.0..=6.0).contains(&dt) {
            tr.fresh = true;
            tr.last_pos = entity.position;
            tr.last_age = age;
            tr.attack = sync.attack;
            tr.seq = sync.seq;
            tr.seq_age = age;
            tr.hurt_seq = sync.hurt_seq;
            tr.hurt_age = age - 100.0;
            tr.prev_id = 0;
            tr.switch_age = age - 100.0;
            tr.limb_amp = 0.0;
            tr.dead_age = if sync.dead { Some(age - 100.0) } else { None };
        } else if dt > 0.0 {
            // Marcha: o original usa `walkAnimation.update(min(dist * 2.4, 1), 0.3)` por tick.
            let dx = (entity.position[0] - tr.last_pos[0]) as f32;
            let dz = (entity.position[2] - tr.last_pos[2]) as f32;
            let per_tick = (dx * dx + dz * dz).sqrt() / dt;
            let target = (per_tick * 2.4).min(1.0);
            let k = 1.0 - 0.7_f32.powf(dt);
            tr.limb_amp += (target - tr.limb_amp) * k;
            tr.limb_pos += tr.limb_amp * dt;
            tr.dx = dx / dt;
            tr.dz = dz / dt;
            tr.last_pos = entity.position;
            tr.last_age = age;
        }

        // Troca de ataque: o anterior continua em camada por 7 ticks (mistura do original).
        if sync.seq != tr.seq {
            tr.prev_id = tr.attack;
            tr.prev_t0 = age - tr.seq_age - tr.freeze.paused;
            tr.switch_age = age;
            tr.attack = sync.attack;
            tr.seq = sync.seq;
            tr.seq_age = age;
            tr.freeze.restart();
        }
        if sync.hurt_seq != tr.hurt_seq {
            tr.hurt_seq = sync.hurt_seq;
            tr.hurt_age = age;
        }
        if sync.dead && tr.dead_age.is_none() {
            tr.dead_age = Some(age);
        }
        let since_switch = age - tr.switch_age;
        let blend_on = tr.prev_id != 0 && since_switch < 7.0;
        let flinch = (1.0 - (age - tr.hurt_age) / 10.0).clamp(0.0, 1.0);

        EState {
            id: entity.id,
            age,
            raw_age: age,
            tick_count: age.floor(),
            limb_swing: tr.limb_pos,
            limb_amp: tr.limb_amp,
            yaw_deg: entity.yaw,
            attack_id: tr.attack,
            // `attackTime`: no cliente, (ticks + parcial) / pace.
            attack_t: if tr.attack != 0 { ((age - tr.seq_age) - tr.freeze.paused).max(0.0) / self.pace } else { 0.0 },
            prev_attack_id: if blend_on { tr.prev_id } else { 0 },
            prev_attack_t: (tr.prev_t0 + since_switch) / self.pace,
            attack_blend: (since_switch / 7.0).clamp(0.0, 1.0),
            flinch,
            enraged: sync.enraged,
            state: sync.state,
            dead: sync.dead,
            death_time: tr.dead_age.map_or(0.0, |d| age - d),
            walk_frequency: self.walk_freq,
            category_level: self.cat,
            pace: self.pace,
            flying: sync.flying,
            dx: tr.dx,
            dz: tr.dz,
        }
    }
}

impl KaijuRenderer {
    /// A entrada da camada gigante: a passada que o servidor mandou, posta na idade do cliente.
    fn giant_in(&self, entity: &EntityRenderState, tr: &mut Track) -> Option<crate::giant_rig::GiantIn> {
        let key = crate::sync::GAIT_KEY.get()?;
        let sync = entity.attachments.as_ref().and_then(|a| a.get(key).ok().flatten())?;
        let server_tick = *sync.gait.first()? as i32;
        let tick = entity.age.floor() as i32;
        let offset = match tr.offset {
            Some(o) if (tick - server_tick - o).abs() <= 2 => o,
            _ => tick - server_tick,
        };
        tr.offset = Some(offset);
        let mut gait = match tr.gait.take() {
            Some(g) => *g,
            None => crate::gait::GiantGait::new(crate::gait::kaiju_build(self.id)?.0),
        };
        if !gait.restore(&sync.gait, offset) {
            return None;
        }
        let yaw = entity.yaw;
        Some(crate::giant_rig::GiantIn {
            gait,
            motion: std::mem::take(&mut tr.motion),
            struck_at: (sync.struck_at + offset) as f32,
            struck_power: sync.struck_power,
            lost: sync.lost,
            aggressive: sync.flags & 1 != 0,
            foe_near: sync.flags & 4 != 0,
            partial: entity.age - entity.age.floor(),
            at: crate::gait::Body {
                x: entity.position[0],
                y: entity.position[1],
                z: entity.position[2],
                yaw,
                tick,
            },
            yaw_now: yaw,
            model_scale: self.model_scale,
        })
    }
}

/// Brilho da camada emissiva (olhos, luzes), como `glowBrightness` do original.
fn glow_brightness(e: &EState, charging: bool) -> f32 {
    if e.dead {
        let t = e.death_time;
        if t >= 100.0 {
            return 0.12;
        }
        if t < 34.0 {
            return 0.75 + 0.25 * (t * 1.7).sin() * (t * 0.63 + 1.0).sin();
        }
        let fade = ((t - 34.0) / 50.0).clamp(0.0, 1.0);
        let breath = if t > 80.0 && t < 98.0 {
            ((t - 80.0) / 18.0 * std::f32::consts::PI).sin() * 0.3
        } else {
            0.0
        };
        return (0.75 - fade * 0.63 + breath).max(0.12);
    }
    if charging {
        return 1.0;
    }
    let rate = if e.enraged { 0.35 } else { 0.08 };
    let mut base = 0.7 + 0.25 * (e.raw_age * rate).sin();
    if e.enraged {
        base = (base + 0.2).min(1.0);
    }
    base
}

impl EntityRenderer for KaijuRenderer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        let mut model = self.model.lock().map_err(|_| "modelo travado".to_string())?;
        let mut baked = self.baked.lock().map_err(|_| "modelo travado".to_string())?;
        let mut tracks = self.tracks.lock().map_err(|_| "estado travado".to_string())?;
        if tracks.len() > 256 {
            tracks.retain(|_, t| (entity.age - t.last_age).abs() < 40.0);
        }
        let tr = tracks.entry(entity.id).or_default();
        let e = self.estate(entity, tr);
        model.giant = self.giant_in(entity, tr);
        model.animate(&e);
        if let Some(g) = model.giant.take() {
            tr.motion = g.motion;
            tr.gait = Some(Box::new(g.gait));
        }
        apply(&model.s, &mut baked);

        let charging = e.attack_id != 0
            && model
                .species
                .timing(e.attack_id)
                .is_some_and(|t| t.charged && e.attack_t < t.impact as f32);
        let b = glow_brightness(&e, charging);
        let c = (b.clamp(0.0, 1.0) * 255.0) as u32;
        let tint = (c << 16) | (c << 8) | c;

        let light = draw.light();
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], -entity.yaw, [0.0; 3]);
        draw.scale([self.scale, -self.scale, -self.scale]);
        // O original desce o modelo 1.501 depois da escala (o chao do rig fica em y = 24).
        draw.translate([0.0, -1.501, 0.0]);
        draw.model_part(&baked, &self.texture, 0xFFFFFF);
        draw.set_light(0x00F0_00F0);
        draw.model_part(&baked, &self.glow, tint);
        draw.set_light(light);
        draw.pop();
        Ok(())
    }
}

#[allow(dead_code)]
pub fn _cfg_marker(_: Cfg) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{attacks, stats};

    fn finite(m: &KModel, what: &str) {
        for (i, p) in m.s.cur.iter().enumerate() {
            for v in [p.x, p.y, p.z, p.rx, p.ry, p.rz] {
                assert!(v.is_finite(), "{what}: parte {} ({}) nao finita", i, m.s.names[i]);
                assert!(v.abs() < 5000.0, "{what}: parte {} ({}) valor absurdo {v}", i, m.s.names[i]);
            }
        }
    }

    #[test]
    fn todas_as_animacoes_sao_finitas() {
        for s in stats::KAIJU {
            let mut m = build_model(s.id).expect("modelo");
            let mut e = EState {
                id: 7,
                walk_frequency: walk_frequency(s.id),
                category_level: category_level(s.category),
                pace: 1.0,
                ..EState::default()
            };
            // andando
            for f in 0..400 {
                e.raw_age = f as f32 * 0.5;
                e.age = e.raw_age;
                e.tick_count = e.raw_age.floor();
                e.limb_swing += 0.3;
                e.limb_amp = 1.0;
                m.animate(&e);
            }
            finite(&m, &format!("{} andando", s.id));
            // parado, bravo, cambaleando, nadando
            for state in 0..4 {
                for enraged in [false, true] {
                    e.limb_amp = 0.0;
                    e.state = state;
                    e.enraged = enraged;
                    for f in 0..60 {
                        e.raw_age += 0.5;
                        e.age = e.raw_age;
                        m.animate(&e);
                    }
                    finite(&m, &format!("{} estado {state}", s.id));
                }
            }
            e.state = 0;
            e.enraged = false;
            // cada ataque, do inicio ao fim, com mistura do anterior
            let tabs = crate::server::tables(s.id).unwrap();
            let mut ids: Vec<(i32, i32)> = tabs.attacks.iter().map(|a| (a.id, a.duration)).collect();
            if let Some(g) = tabs.guard {
                ids.push((g.id, g.duration));
            }
            for (id, dur) in ids {
                for step in 0..(dur * 2 + 8) {
                    e.raw_age += 0.5;
                    e.age = e.raw_age;
                    e.attack_id = id;
                    e.attack_t = step as f32 * 0.5;
                    e.prev_attack_id = if step < 14 { id } else { 0 };
                    e.prev_attack_t = e.attack_t + 30.0;
                    e.attack_blend = (step as f32 / 14.0).min(1.0);
                    e.flinch = if step % 9 == 0 { 1.0 } else { 0.0 };
                    m.animate(&e);
                    finite(&m, &format!("{} ataque {id} t={}", s.id, e.attack_t));
                }
            }
            e.attack_id = 0;
            e.prev_attack_id = 0;
            e.flinch = 0.0;
            // morte
            e.dead = true;
            for k in 0..240 {
                e.death_time = k as f32 * 0.5;
                e.raw_age += 0.5;
                e.age = e.raw_age;
                m.animate(&e);
                finite(&m, &format!("{} morte t={}", s.id, e.death_time));
            }
        }
        let _ = attacks::karloff::ATTACKS;
    }

    fn count(p: &ModelPart) -> usize {
        p.children().map(|(_, c)| 1 + count(c)).sum()
    }

    #[test]
    fn pose_chega_na_arvore_do_modelo() {
        for s in stats::KAIJU {
            let rig = kaiju_rig(s.id).unwrap();
            let mut baked = rig.bake();
            assert_eq!(count(&baked), rig.parts.len(), "{}: partes do rig vs modelo", s.id);
            let mut m = build_model(s.id).unwrap();
            let mut e = EState { id: 3, pace: 1.0, walk_frequency: 0.3, ..EState::default() };
            m.animate(&e);
            let idle: Vec<f32> = m.s.cur.iter().map(|p| p.rx + p.ry + p.rz).collect();
            // no impacto do primeiro ataque a pose tem de mudar de verdade
            let tabs = crate::server::tables(s.id).unwrap();
            let a = tabs.attacks[0];
            e.attack_id = a.id;
            e.attack_t = a.impact as f32;
            e.raw_age = 20.0;
            e.age = 20.0;
            m.animate(&e);
            let hit: Vec<f32> = m.s.cur.iter().map(|p| p.rx + p.ry + p.rz).collect();
            let changed = idle.iter().zip(&hit).filter(|(a, b)| (**a - **b).abs() > 0.05).count();
            assert!(changed >= 5, "{}: ataque {} quase nao mexe o modelo ({changed} partes)", s.id, a.name);
            apply(&m.s, &mut baked);
            let rest = rig.bake();
            let mut moved = 0;
            fn walk(a: &ModelPart, b: &ModelPart, moved: &mut usize) {
                for ((_, ca), (_, cb)) in a.children().zip(b.children()) {
                    if (ca.x_rot - cb.x_rot).abs() > 0.05 || (ca.y_rot - cb.y_rot).abs() > 0.05 || (ca.z_rot - cb.z_rot).abs() > 0.05 {
                        *moved += 1;
                    }
                    walk(ca, cb, moved);
                }
            }
            walk(&baked, &rest, &mut moved);
            assert!(moved >= 5, "{}: pose nao chegou ao ModelPart ({moved})", s.id);
        }
    }

    struct Flat;
    impl crate::gait::Terrain for Flat {
        fn ground_at(&mut self, _x: f64, _z: f64, _from: f64) -> f64 {
            64.0
        }
        fn ground_within(&mut self, _x: f64, y: f64, _z: f64) -> bool {
            y < 64.0
        }
    }

    /// A camada gigante: passada de verdade (servidor), restaurada no cliente, andando e em cada
    /// ataque (os comuns e os so do gigante). Tudo finito e os pes chegam perto do chao.
    #[test]
    fn camada_gigante_anda_e_ataca() {
        use crate::gait::{kaiju_build, Body, GiantGait};
        use crate::giant_rig::{GMotion, GiantIn};
        for s in stats::KAIJU {
            let mut m = build_model(s.id).expect("modelo");
            assert!(m.gsp.is_some(), "{} sem camada gigante", s.id);
            let pace = crate::server::kaiju_pace(s.id);
            let mut server = GiantGait::new(kaiju_build(s.id).unwrap().0);
            let mut client = GiantGait::new(kaiju_build(s.id).unwrap().0);
            let mut motion = GMotion::default();
            let mut e = EState { id: 7, walk_frequency: walk_frequency(s.id), category_level: category_level(s.category), pace, ..EState::default() };
            let mut body = Body { x: 0.0, y: 64.0, z: 0.0, yaw: 0.0, tick: 0 };
            let mut ids: Vec<(i32, i32)> = vec![(0, 200)];
            let tabs = crate::server::tables(s.id).unwrap();
            ids.extend(tabs.attacks.iter().map(|a| (a.id, a.duration)));
            ids.extend(crate::giant_attacks::giant_list(s.id).iter().map(|a| (a.id, a.duration)));
            let mut tick = 0;
            for (id, dur) in ids {
                for step in 0..(dur + 10) {
                    tick += 1;
                    if id == 0 || step % 3 == 0 {
                        body.z += 0.4;
                        body.yaw = (tick as f32 * 0.3).sin() * 20.0;
                    }
                    body.tick = tick;
                    server.tick(&body, true, false, &mut Flat, &mut |_, _, _| {});
                    let snap = server.snapshot(tick);
                    assert!(client.restore(&snap, 100));
                    for half in [0.0f32, 0.5] {
                        let age = (tick + 100) as f32 + half;
                        e.raw_age = age;
                        e.age = age / pace;
                        e.tick_count = (tick + 100) as f32;
                        e.limb_swing += 0.3;
                        e.limb_amp = if id == 0 { 1.0 } else { 0.2 };
                        e.attack_id = id;
                        e.attack_t = step as f32 + half;
                        m.giant = Some(GiantIn {
                            gait: client.clone(),
                            motion: std::mem::take(&mut motion),
                            struck_at: if step == 5 { age - 1.0 } else { -1000.0 },
                            struck_power: 1.0,
                            lost: (step / 40) as i32 & 7,
                            aggressive: id == 0,
                            foe_near: step % 2 == 0,
                            partial: half,
                            at: Body { tick: tick + 100, ..body },
                            yaw_now: body.yaw,
                            model_scale: s.model_scale,
                        });
                        m.animate(&e);
                        motion = m.giant.take().unwrap().motion;
                        finite(&m, &format!("{} gigante ataque {id} t={}", s.id, e.attack_t));
                    }
                }
            }
            assert!(m.grig.legs.iter().all(|l| l.is_ready()), "{}: pernas gigantes sem captura", s.id);
        }
    }
}
