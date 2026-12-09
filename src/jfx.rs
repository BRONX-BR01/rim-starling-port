//! Os efeitos visuais de todo tick do Jaeger gigante, como o lado cliente do original:
//! `JaegerEntity.tick` (fumaca de avaria, pos-combustor, jatos da esquiva e do Elbow Rocket,
//! brilho do peito, faiscas do EMP) e `Jaeger3xEntity` (`wounds`, `stump`, `charging`).
//! O servidor manda as particulas vanilla por comando e os `Fx.local` (jatos, carga) como `Fx`.

use crate::fx::{self, moving, Rng};
use crate::jaeger::{self, Special, Variant, Weapon};
use crate::jserver::place_at;
use crate::rig::JaegerStats;
use crate::weapons::Place;

/// O que os efeitos precisam saber do Jaeger neste tick.
pub struct Ambient<'a> {
    pub stats: &'a JaegerStats,
    pub v: &'a Variant,
    pub pos: [f64; 3],
    pub yaw: f32,
    /// Pitch do piloto (graus).
    pub pitch: f32,
    pub tick: u32,
    pub id: u32,
    pub hull: f32,
    pub powered: bool,
    pub emp: bool,
    pub assembling: bool,
    pub dead: bool,
    pub armless: bool,
    pub burning: bool,
    /// Combustivel / tanque (0..1).
    pub fuel: f32,
    /// Subindo (velocidade vertical acima de 0,03 x pace).
    pub climbing: bool,
    pub action: i32,
    /// `actionTime`: ticks da acao (ja divididos pelo pace).
    pub t: f32,
    pub impact: i32,
    /// `dodgeWay` do original: 0 frente (DASH), 1 tras, 2 esquerda, 3 direita.
    pub dodge_way: i32,
}

/// `Jaeger3xEntity.size()`.
const SIZE: f32 = 3.0;

fn forward(yaw: f32) -> [f64; 3] {
    let r = (yaw as f64).to_radians();
    [-r.sin(), 0.0, r.cos()]
}

fn right(yaw: f32) -> [f64; 3] {
    let r = (yaw as f64).to_radians();
    [-r.cos(), 0.0, -r.sin()]
}

fn model(a: &Ambient, x: f64, y: f64, z: f64) -> [f64; 3] {
    place_at(Place::Model(x, y, z), a.stats, a.pos, a.yaw)
}

/// `getRandomX(k)`: dentro da largura do corpo.
fn rand_x(a: &Ambient, r: &mut Rng, k: f64) -> f64 {
    a.pos[0] + a.stats.width as f64 * (2.0 * r.f() - 1.0) * k
}

fn rand_z(a: &Ambient, r: &mut Rng, k: f64) -> f64 {
    a.pos[2] + a.stats.width as f64 * (2.0 * r.f() - 1.0) * k
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// Todos os efeitos deste tick.
pub fn ambient(a: &Ambient) -> Vec<String> {
    if !fx::enabled() {
        return Vec::new();
    }
    let mut r = Rng((a.tick as u64) << 20 ^ a.id as u64 ^ 0x9E37_79B9);
    let mut out = Vec::new();
    let h = a.stats.height as f64;
    // Avaria (`hp < 0,45`): fumaca grossa; abaixo de 0,22, fogo e faiscas.
    if !a.assembling && !a.dead && a.hull < 0.45 && (r.f() as f32) < (0.45 - a.hull) * 1.6 {
        let p = [rand_x(a, &mut r, 0.45), a.pos[1] + h * (0.35 + r.f() * 0.6), rand_z(a, &mut r, 0.45)];
        out.push(moving("minecraft:large_smoke", p, [0.0, 0.06, 0.0]));
        if a.hull < 0.22 && r.f() < 1.0 / 3.0 {
            let p = [rand_x(a, &mut r, 0.4), a.pos[1] + h * (0.4 + r.f() * 0.5), rand_z(a, &mut r, 0.4)];
            out.push(moving("minecraft:flame", p, [0.0, 0.02, 0.0]));
            let p = [rand_x(a, &mut r, 0.45), a.pos[1] + h * r.f(), rand_z(a, &mut r, 0.45)];
            let v = [r.g() * 0.1, 0.05, r.g() * 0.1];
            out.push(moving("minecraft:electric_spark", p, v));
        }
    }
    // Pos-combustor: dois jatos nas costas, para baixo subindo, para tras e para baixo andando.
    if a.burning {
        let jet = if a.climbing { [0.0, -1.0, 0.0] } else { add(scale(forward(a.yaw), -1.0), [0.0, -0.35, 0.0]) };
        let burn = 1.0 - a.fuel;
        for (slot, side) in [-1.0, 1.0].into_iter().enumerate() {
            let at = model(a, side * 3.0, -29.0, 11.0);
            out.push(back_jet(a.id, slot as u8, at, jet, (1.0 + 0.8 * burn) * SIZE, true));
        }
        if a.climbing && r.f() < 0.2 {
            let p = [rand_x(a, &mut r, 0.8), a.pos[1] + 0.2, rand_z(a, &mut r, 0.8)];
            out.push(moving("minecraft:campfire_cosy_smoke", p, [r.g() * 0.05, 0.02, r.g() * 0.05]));
        }
    }
    // Esquiva: o jato contra a direcao do pulo, forte nos 2 primeiros ticks.
    if a.action == jaeger::DASH && a.t < 8.0 {
        let f = forward(a.yaw);
        let rt = right(a.yaw);
        let against = match a.dodge_way {
            1 => f,
            2 => rt,
            3 => scale(rt, -1.0),
            _ => scale(f, -1.0),
        };
        let back = add(against, [0.0, -0.6, 0.0]);
        for (slot, side) in [-1.0, 1.0].into_iter().enumerate() {
            let at = model(a, side * 3.0, -29.0, 11.0);
            out.push(back_jet(a.id, slot as u8, at, back, if a.t < 2.0 { 2.5 } else { 1.5 } * SIZE, false));
        }
    }
    // Elbow Rocket: o foguete do cotovelo entre 2 e 15.
    let special = matches!(a.action, jaeger::SPECIAL | jaeger::SPECIAL_ALT);
    if special && jaeger::special_for(a.v, a.action) == Special::ElbowRocket && a.t > 2.0 && a.t < 15.0 {
        let back = add(scale(forward(a.yaw), -1.0), [0.0, 0.15, 0.0]);
        let at = model(a, -17.0, -18.0, 8.0);
        out.push(thrust(at, back, if a.t > 7.0 { 2.2 } else { 1.2 } * SIZE, false));
    }
    // O reator no peito.
    if a.powered && r.f() < 1.0 / 6.0 {
        let c = model(a, 0.0, -29.0, -8.0);
        out.push(moving("minecraft:end_rod", r.near(c, 0.3), [0.0, 0.01, 0.0]));
    }
    // EMP: faiscas pelo corpo.
    if a.emp && r.f() < 0.5 {
        let p = [rand_x(a, &mut r, 0.5), a.pos[1] + h * r.f(), rand_z(a, &mut r, 0.5)];
        let v = [r.g() * 0.2, r.g() * 0.2, r.g() * 0.2];
        out.push(moving("minecraft:electric_spark", p, v));
    }
    // `wounds`: abaixo de 60% de casco, o ferimento A solta fumaca e faiscas; abaixo de 35%, o B.
    if !a.dead && !a.assembling && a.hull < 0.6 && a.tick % 2 == 0 {
        let mut wound = |p: [f64; 3], r: &mut Rng| {
            out.push(moving("minecraft:large_smoke", [p[0] + r.g() * 0.6, p[1], p[2] + r.g() * 0.6], [0.0, 0.16, 0.0]));
            if r.f() < 0.25 {
                out.push(moving("minecraft:electric_spark", p, [r.g() * 0.25, -0.05, r.g() * 0.25]));
            }
        };
        wound(model(a, -15.0, -34.0, 0.0), &mut r);
        if a.hull < 0.35 {
            wound(model(a, 8.0, -14.0, 2.0), &mut r);
        }
    }
    // `stump`: o toco do braco arrancado.
    if a.armless && !a.dead && a.tick % 2 == 0 {
        let at = model(a, 15.0, -34.0, 0.0);
        if r.f() < 1.0 / 3.0 {
            out.push(moving("minecraft:electric_spark", at, [r.g() * 0.3, -0.1, r.g() * 0.3]));
        }
        if a.tick % 8 == 0 {
            out.push(moving("minecraft:large_smoke", [at[0] + r.g() * 0.6, at[1], at[2] + r.g() * 0.6], [0.0, 0.12, 0.0]));
        }
    }
    charging(a, &mut r, &mut out);
    out
}

/// `Jaeger3xEntity.glow`: `GIANT_CHARGE` no ponto, carga limitada a 0..1,2.
fn glow(at: [f64; 3], charge: f32, _r: &mut Rng, out: &mut Vec<String>) {
    out.push(crate::fxc::Msg::new(crate::fxc::kind::GIANT_CHARGE, at, charge.clamp(0.0, 1.2), [0.0; 3], 0).marker());
}

/// `Fx.local(THRUST, ...)`: o jato do propulsor desenhado pelo `ClientFx` (flag 2 = continuo).
fn thrust(at: [f64; 3], dir: [f64; 3], size: f32, steady: bool) -> String {
    let flags = if steady { crate::fxc::FLAG_STEADY } else { 0 };
    crate::fxc::Msg::new(crate::fxc::kind::THRUST, at, size, dir, flags).marker()
}

/// Um jato das costas: o cliente o prende ao bocal do modelo desenhado (`fxc::Jet`).
fn back_jet(id: u32, slot: u8, at: [f64; 3], dir: [f64; 3], size: f32, steady: bool) -> String {
    let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
    let d = [(dir[0] / l) as f32, (dir[1] / l) as f32, (dir[2] / l) as f32];
    crate::fxc::Jet { id, slot, pos: at, size, dir: d, steady }.marker()
}

/// `Jaeger3xEntity.charging`: o brilho de carga antes do disparo de armas e especiais.
fn charging(a: &Ambient, r: &mut Rng, out: &mut Vec<String>) {
    let at = a.impact;
    let t = a.t;
    let is_special = matches!(a.action, jaeger::SPECIAL | jaeger::SPECIAL_ALT);
    if t >= at as f32 || at <= 0 || (a.action != jaeger::WEAPON && !is_special) {
        return;
    }
    let c = t / at as f32;
    if a.action == jaeger::WEAPON {
        match a.v.weapon {
            Weapon::PlasmaCannon => {
                if t >= 8.0 {
                    glow(plasma_muzzle(a), (t - 8.0) / (at as f32 - 8.0).max(1.0), r, out);
                }
            }
            Weapon::MissileSalvo => {
                glow(model(a, 8.0, -31.0, -9.0), 0.35 * c, r, out);
                glow(model(a, -8.0, -31.0, -9.0), 0.35 * c, r, out);
            }
            Weapon::PlasmaRepeater => {
                glow(model(a, 16.0, -34.0, -33.0), 0.45 * c, r, out);
                glow(model(a, -16.0, -34.0, -33.0), 0.45 * c, r, out);
            }
            Weapon::ArcCannon => {
                if t > 8.0 {
                    glow(model(a, 14.0, -42.5, -12.0), 0.7 * c, r, out);
                    glow(model(a, -14.0, -42.5, -12.0), 0.7 * c, r, out);
                }
            }
            Weapon::Incinerator => {
                let nozzle = model(a, 0.0, -36.0, -9.0);
                out.push(moving("minecraft:flame", [nozzle[0] + r.g() * 0.8, nozzle[1], nozzle[2] + r.g() * 0.8], [0.0, 0.05, 0.0]));
                let stack = model(a, 0.0, -46.0, 6.0);
                out.push(moving("minecraft:large_smoke", [stack[0] + r.g(), stack[1], stack[2] + r.g()], [0.0, 0.2 + 0.3 * c as f64, 0.0]));
            }
            Weapon::Harpoon => {}
        }
        return;
    }
    let fist = punch_point(a);
    match jaeger::special_for(a.v, a.action) {
        Special::TeslaFist => glow(fist, c, r, out),
        Special::IonCannon => {
            if t > 10.0 {
                glow(wrists_point(a), 1.2 * c, r, out);
            }
        }
        Special::DrillFist | Special::Thundercloud => {
            for _ in 0..3 {
                out.push(moving("minecraft:crit", r.near(fist, 1.5), [r.g() * 0.4, r.g() * 0.4, r.g() * 0.4]));
            }
        }
        Special::StingBlades => {
            if t > 7.0 && r.f() < 0.5 {
                out.push(moving("minecraft:end_rod", r.near(fist, 2.0), [0.0, 0.0, 0.0]));
            }
        }
        _ => {}
    }
}

/// `plasmaMuzzle`: no Gipsy, a ponta do canhao segue o pitch (e recua depois do tiro).
fn plasma_muzzle(a: &Ambient) -> [f64; 3] {
    if a.stats.id != "gipsy_danger" {
        return model(a, -16.0, -34.0, -33.0);
    }
    let pitch = (a.pitch as f64).to_radians();
    let mut ang = pitch;
    let mut back = 0.0;
    if a.action == jaeger::WEAPON && a.t >= a.impact as f32 {
        let settle = (-(a.t - a.impact as f32) as f64 / 7.0).exp();
        ang -= 0.29 * settle;
        back = 7.7 * settle;
    }
    let (dy, dz) = (-0.93, -33.58);
    let (c, s) = (ang.cos(), ang.sin());
    model(a, -12.3 - 2.4 * pitch, -28.6 + dy * c - dz * s, -7.8 + dy * s + dz * c + back)
}

/// `wristsPoint`: entre os pulsos, seguindo o pitch.
fn wrists_point(a: &Ambient) -> [f64; 3] {
    let ang = (a.pitch as f64).to_radians();
    let dz = -32.2;
    model(a, 0.0, -28.6 - dz * ang.sin(), -7.8 + dz * ang.cos())
}

/// `punchPoint`: a frente do corpo, na altura do soco conforme o pitch.
fn punch_point(a: &Ambient) -> [f64; 3] {
    let f = forward(a.yaw);
    let reach = a.stats.width as f64 * 0.5 + 3.2 * SIZE as f64 + 12.0;
    let h = a.stats.height as f64;
    let height = h * 0.58 - (a.pitch.clamp(-40.0, 60.0) as f64) / 60.0 * h * 0.42;
    [a.pos[0] + f[0] * reach, a.pos[1] + height, a.pos[2] + f[2] * reach]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jatos_do_pos_combustor_e_carga_das_armas() {
        let stats = crate::stats::JAEGERS.iter().find(|s| s.id == "gipsy_danger").unwrap();
        let v = jaeger::variant(stats.id);
        let mut a = Ambient {
            stats,
            v,
            pos: [0.0, 64.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            tick: 4,
            id: 1,
            hull: 1.0,
            powered: true,
            emp: false,
            assembling: false,
            dead: false,
            armless: false,
            burning: true,
            fuel: 0.5,
            climbing: true,
            action: 0,
            t: 0.0,
            impact: 0,
            dodge_way: 0,
        };
        let jets = ambient(&a);
        let thrusts: Vec<_> = jets.iter().filter_map(|c| crate::fxc::Jet::from_marker(c)).collect();
        assert_eq!(thrusts.len(), 2, "{jets:?}");
        assert!(thrusts.iter().all(|m| m.steady && m.dir == [0.0, -1.0, 0.0] && m.id == 1));
        assert_eq!((thrusts[0].slot, thrusts[1].slot), (0, 1));
        let b = crate::fxc::encode_jets(&thrusts);
        assert_eq!(crate::fxc::decode_jets(&b), thrusts);
        a.burning = false;
        a.action = jaeger::WEAPON;
        a.impact = 30;
        a.t = 20.0;
        let charge = ambient(&a);
        assert!(charge.iter().filter_map(|c| crate::fxc::Msg::from_marker(c)).any(|m| m.kind == crate::fxc::kind::GIANT_CHARGE), "{charge:?}");
        a.action = 0;
        a.hull = 0.3;
        let hurt = ambient(&a);
        assert!(hurt.iter().filter(|c| c.contains("large_smoke")).count() >= 2);
    }
}
