//! Efeitos: sons e particulas do combate. Tudo vira comando (`playsound`, `particle`) rodado
//! pela entidade que age, entao funciona igual em mundo unico e em servidor, e e a mesma via
//! que o resto do mod ja usa. As funcoes `*_cmds` sao puras (so montam o texto) para teste;
//! `play`/`show` rodam o texto. `effects.particles`, `effects.sounds` e `effects.sound_volume`
//! da config ligam, desligam e ajustam.

use crate::config;
use mod_api::{EntityRef, PermissionLevel, ServerHost};

/// Eventos de som (`assets/rim/sounds.json`).
pub mod ev {
    pub const KAIJU_ROAR: &str = "kaiju.roar";
    pub const KAIJU_EMERGE: &str = "kaiju.emerge";
    pub const KAIJU_GROWL: &str = "kaiju.growl";
    pub const KAIJU_HURT: &str = "kaiju.hurt";
    pub const KAIJU_DEATH: &str = "kaiju.death";
    pub const KAIJU_STEP: &str = "kaiju.step";
    pub const KAIJU_BITE: &str = "kaiju.bite";
    pub const KAIJU_SWIPE: &str = "kaiju.swipe";
    pub const KAIJU_CHARGE: &str = "kaiju.charge";
    pub const KAIJU_SPIT: &str = "kaiju.spit";
    pub const KAIJU_STAGGER: &str = "kaiju.stagger";
    pub const KAIJU_EMP: &str = "kaiju.emp";
    pub const KAIJU_CHARGE_UP: &str = "kaiju.charge_up";
    pub const KAIJU_WINGS: &str = "kaiju.wings";
    pub const JAEGER_STEP: &str = "jaeger.step";
    pub const JAEGER_SERVO: &str = "jaeger.servo";
    pub const JAEGER_SWING: &str = "jaeger.swing";
    pub const JAEGER_IMPACT: &str = "jaeger.impact";
    pub const JAEGER_HURT: &str = "jaeger.hurt";
    pub const JAEGER_PLASMA_CHARGE: &str = "jaeger.plasma_charge";
    pub const JAEGER_PLASMA_FIRE: &str = "jaeger.plasma_fire";
    pub const JAEGER_MISSILE: &str = "jaeger.missile_launch";
    pub const JAEGER_ROCKET: &str = "jaeger.rocket";
    pub const JAEGER_THRUSTER: &str = "jaeger.thruster";
    pub const JAEGER_ALARM: &str = "jaeger.alarm";
    pub const JAEGER_SLAM: &str = "jaeger.slam";
    pub const JAEGER_TESLA: &str = "jaeger.tesla";
    pub const JAEGER_FLAME: &str = "jaeger.flamethrower";
    pub const JAEGER_BLADE: &str = "jaeger.blade";
    pub const JAEGER_PARRY: &str = "jaeger.parry";
    pub const JAEGER_POWER_DOWN: &str = "jaeger.power_down";
    pub const JAEGER_POWER_UP: &str = "jaeger.power_up";
    pub const JAEGER_HORN: &str = "jaeger.horn";
    pub const JAEGER_ASSEMBLE: &str = "jaeger.assemble";
    pub const BLUE_HISS: &str = "kaiju_blue.hiss";
    pub const EXPLOSION: &str = "explosion.big";
    pub const EXPLOSION_DISTANT: &str = "explosion.distant";
    pub const DEBRIS: &str = "debris";

    /// Todos os eventos usados (o teste confere com o `sounds.json`).
    pub const ALL: &[&str] = &[
        KAIJU_ROAR, KAIJU_GROWL, KAIJU_HURT, KAIJU_DEATH, KAIJU_STEP, KAIJU_BITE, KAIJU_SWIPE, KAIJU_CHARGE, KAIJU_SPIT,
        KAIJU_STAGGER, KAIJU_EMP, KAIJU_CHARGE_UP, KAIJU_WINGS, JAEGER_STEP, JAEGER_SERVO, JAEGER_SWING, JAEGER_IMPACT, JAEGER_HURT,
        JAEGER_PLASMA_CHARGE, JAEGER_PLASMA_FIRE, JAEGER_MISSILE, JAEGER_ROCKET, JAEGER_THRUSTER, JAEGER_ALARM, JAEGER_SLAM,
        JAEGER_TESLA, JAEGER_FLAME, JAEGER_BLADE, JAEGER_PARRY, JAEGER_POWER_DOWN, JAEGER_POWER_UP, JAEGER_HORN, JAEGER_ASSEMBLE, BLUE_HISS, EXPLOSION, EXPLOSION_DISTANT, DEBRIS,
    ];
}

// ---- comandos puros -------------------------------------------------------------------------

/// `playsound` do evento do mod em `at`. `None` com os sons desligados na config.
pub fn sound_cmd(event: &str, at: [f64; 3], volume: f32, pitch: f32) -> Option<String> {
    let c = config::get();
    if !c.sounds {
        return None;
    }
    let vol = (volume * c.sound_volume).clamp(0.0, 16.0);
    if vol <= 0.0 {
        return None;
    }
    Some(format!(
        "playsound rim:{event} neutral @a {:.2} {:.2} {:.2} {:.3} {:.3}",
        at[0],
        at[1],
        at[2],
        vol,
        pitch.clamp(0.5, 2.0)
    ))
}

/// Alarme/aviso so para o piloto: toca na posicao dele, so para ele (`@s`).
pub fn private_sound_cmd(event: &str, volume: f32, pitch: f32) -> Option<String> {
    let c = config::get();
    if !c.sounds {
        return None;
    }
    let vol = (volume * c.sound_volume).clamp(0.0, 4.0);
    if vol <= 0.0 {
        return None;
    }
    Some(format!("playsound rim:{event} master @s ~ ~ ~ {:.3} {:.3}", vol, pitch.clamp(0.5, 2.0)))
}

pub(crate) fn particle(spec: &str, at: [f64; 3], spread: [f64; 3], speed: f64, count: u32) -> String {
    format!(
        "particle {spec} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.3} {} force",
        at[0],
        at[1],
        at[2],
        spread[0],
        spread[1],
        spread[2],
        speed,
        count.clamp(1, 300)
    )
}

fn block_spec(block: &str) -> String {
    format!("minecraft:block{{block_state:{{Name:\"minecraft:{block}\"}}}}")
}

fn dust_spec(rgb: [f32; 3], scale: f32) -> String {
    format!("minecraft:dust{{color:[{:.2},{:.2},{:.2}],scale:{:.1}}}", rgb[0], rgb[1], rgb[2], scale)
}

/// Quantidade de particulas conforme o tamanho do efeito (1.0 = normal), com teto.
fn n(base: f32, scale: f32) -> u32 {
    ((base * scale.clamp(0.2, 4.0)).round() as u32).clamp(1, 200)
}

pub fn enabled() -> bool {
    config::get().particles
}

/// Faiscas metalicas: o Kaiju acertando o Jaeger (ou o Jaeger acertando metal).
pub fn sparks_cmds(at: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    vec![
        particle("minecraft:electric_spark", at, [1.2 * s, 1.0 * s, 1.2 * s], 0.9, n(40.0, scale)),
        particle("minecraft:crit", at, [1.0 * s, 0.8 * s, 1.0 * s], 0.7, n(30.0, scale)),
        particle("minecraft:lava", at, [0.8 * s, 0.5 * s, 0.8 * s], 0.0, n(6.0, scale)),
        particle("minecraft:small_flame", at, [0.6 * s, 0.4 * s, 0.6 * s], 0.08, n(8.0, scale)),
    ]
}

/// Poeira e pedras: pisada e Ground Slam. `block` e o bloco do chao (so o nome, sem namespace).
pub fn dust_cmds(at: [f64; 3], scale: f32, block: &str) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    vec![
        particle("minecraft:poof", at, [1.5 * s, 0.2, 1.5 * s], 0.06, n(14.0, scale)),
        particle("minecraft:campfire_cosy_smoke", at, [1.2 * s, 0.1, 1.2 * s], 0.03, n(4.0, scale)),
        particle(&block_spec(block), [at[0], at[1] + 0.3, at[2]], [1.0 * s, 0.3, 1.0 * s], 0.5 + 0.2 * s, n(36.0, scale)),
    ]
}

/// Onda de choque do Ground Slam: anel de poeira + pedras grandes voando.
pub fn slam_cmds(at: [f64; 3], scale: f32, block: &str) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    let mut v = dust_cmds(at, scale * 1.6, block);
    v.push(particle("minecraft:explosion", at, [2.5 * s, 0.3, 2.5 * s], 0.0, n(5.0, scale)));
    v.push(particle("minecraft:large_smoke", [at[0], at[1] + 0.5, at[2]], [3.0 * s, 0.4, 3.0 * s], 0.05, n(24.0, scale)));
    v.push(particle(&block_spec("stone"), [at[0], at[1] + 0.6, at[2]], [2.0 * s, 0.4, 2.0 * s], 1.1, n(60.0, scale)));
    v
}

/// Fogo e fumaca do propulsor (Elbow Rocket / Afterburner): sai para tras de `dir` (xz unitario).
pub fn thruster_cmds(at: [f64; 3], dir: [f64; 2], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    let back = [at[0] - dir[0] * 1.6 * s, at[1], at[2] - dir[1] * 1.6 * s];
    vec![
        particle("minecraft:flame", back, [0.35 * s, 0.35 * s, 0.35 * s], 0.12, n(24.0, scale)),
        particle("minecraft:large_smoke", back, [0.5 * s, 0.5 * s, 0.5 * s], 0.03, n(10.0, scale)),
        particle("minecraft:smoke", back, [0.6 * s, 0.6 * s, 0.6 * s], 0.02, n(14.0, scale)),
    ]
}

/// Uma particula com velocidade propria (`count 0`: `dx dy dz` viram a velocidade).
pub(crate) fn moving(spec: &str, at: [f64; 3], vel: [f64; 3]) -> String {
    format!("particle {spec} {:.2} {:.2} {:.2} {:.3} {:.3} {:.3} 1 0 force", at[0], at[1], at[2], vel[0], vel[1], vel[2])
}

/// Gerador simples e deterministico para espalhar as particulas (0..1).
pub(crate) struct Rng(pub u64);
impl Rng {
    pub(crate) fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64) / ((1u64 << 31) as f64)
    }
    pub(crate) fn rr(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
    pub(crate) fn g(&mut self) -> f64 {
        (self.f() + self.f() + self.f() - 1.5) * 1.15
    }
    /// `ClientFx.cone`: a direcao `d` (unitaria) com um desvio de `spread`.
    pub(crate) fn cone(&mut self, d: [f64; 3], spread: f64) -> [f64; 3] {
        let v = [d[0] + self.g() * spread, d[1] + self.g() * spread, d[2] + self.g() * spread];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
        [v[0] / l, v[1] / l, v[2] / l]
    }
    pub(crate) fn near(&mut self, p: [f64; 3], r: f64) -> [f64; 3] {
        [p[0] + self.g() * r, p[1] + self.g() * r, p[2] + self.g() * r]
    }
}

fn scaled(v: [f64; 3], k: f64) -> [f64; 3] {
    [v[0] * k, v[1] * k, v[2] * k]
}

/// `ClientFx.thrust` (`steady` = `steadyThrust`, o pos-combustor ligado): fogo em cone na direcao
/// do jato, fumaca grossa e (no `thrust`) brilhos de fogos de artificio.
pub fn jet_cmds(p: [f64; 3], dir: [f64; 3], size: f32, steady: bool, seed: u64) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
    let d = [dir[0] / l, dir[1] / l, dir[2] / l];
    let s = size as f64;
    let mut r = Rng(seed.wrapping_mul(2654435761).wrapping_add(17));
    let count = |x: f64| -> usize { (x.round() as usize).clamp(1, 40) };
    let mut v = Vec::new();
    if steady {
        for _ in 0..count(4.0 * s) {
            let c = r.cone(d, 0.15);
            let k = r.rr(0.35, 0.7);
            v.push(moving("minecraft:flame", r.near(p, 0.12 * s), scaled(c, k)));
        }
        if r.f() < 1.0 / 3.0 {
            let k = r.rr(0.1, 0.2);
            v.push(moving("minecraft:large_smoke", r.near(p, 0.2 * s), scaled(d, k)));
        }
    } else {
        for _ in 0..count(14.0 * s) {
            let c = r.cone(d, 0.25);
            let k = r.rr(0.35, 0.8);
            v.push(moving("minecraft:flame", r.near(p, 0.2 * s), scaled(c, k)));
        }
        for _ in 0..count(2.4 * s) {
            let c = r.cone(d, 0.4);
            let k = r.rr(0.15, 0.3);
            v.push(moving("minecraft:large_smoke", r.near(p, 0.3 * s), scaled(c, k)));
        }
        for _ in 0..count(4.0 * s) {
            let c = r.cone(d, 0.5);
            let k = r.rr(0.3, 0.6);
            v.push(moving("minecraft:firework", r.near(p, 0.2), scaled(c, k)));
        }
        if s >= 2.0 {
            v.push(particle("minecraft:flash", p, [0.0, 0.0, 0.0], 0.0, 1));
        }
    }
    v
}

/// Intensidade do sangue azul (Kaiju Blue).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blue {
    Hit,
    Crit,
    Death,
}

const KAIJU_BLUE: [f32; 3] = [0.12, 0.68, 1.0];

/// Sangue azul brilhante: jorra no golpe, forte no critico, enorme na morte.
pub fn blue_cmds(at: [f64; 3], size: f32, kind: Blue) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let (amt, spread, dot) = match kind {
        Blue::Hit => (1.0f32, 0.8f64, 1.6f32),
        Blue::Crit => (2.6, 1.4, 2.4),
        Blue::Death => (5.0, 2.4, 3.2),
    };
    let s = spread * size.clamp(0.5, 4.0) as f64;
    vec![
        particle(&dust_spec(KAIJU_BLUE, dot), at, [s, s * 0.8, s], 0.25, n(30.0 * amt, 1.0)),
        particle("minecraft:soul_fire_flame", at, [s * 0.6, s * 0.5, s * 0.6], 0.05, n(10.0 * amt, 1.0)),
        particle("minecraft:dripping_water", at, [s, s * 0.6, s], 0.0, n(12.0 * amt, 1.0)),
        particle("minecraft:splash", at, [s, s * 0.5, s], 0.4, n(16.0 * amt, 1.0)),
        particle("minecraft:glow", at, [s * 0.8, s * 0.6, s * 0.8], 0.15, n(8.0 * amt, 1.0)),
    ]
}

/// Uma gota de sangue azul caindo do pedaco cortado (`KAIJU_BLUE_DUST`).
pub fn limb_drip_cmd(at: [f64; 3]) -> String {
    particle(&dust_spec(KAIJU_BLUE, 1.6), at, [1.5, 1.0, 1.5], 0.0, 1)
}

/// Cuspe de acido/toxina (verde).
pub fn acid_cmds(at: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    vec![
        particle(&dust_spec([0.35, 1.0, 0.15], 2.4), at, [1.0 * s, 0.8 * s, 1.0 * s], 0.2, n(36.0, scale)),
        particle("minecraft:happy_villager", at, [1.2 * s, 0.8 * s, 1.2 * s], 0.0, n(14.0, scale)),
        particle("minecraft:dripping_lava", at, [0.8 * s, 0.6 * s, 0.8 * s], 0.0, n(6.0, scale)),
    ]
}

/// Pulso EMP: faiscas eletricas em volta.
pub fn emp_cmds(at: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    vec![
        particle("minecraft:electric_spark", at, [3.0 * s, 2.0 * s, 3.0 * s], 1.0, n(80.0, scale)),
        particle(&dust_spec([0.4, 0.8, 1.0], 2.0), at, [3.0 * s, 2.0 * s, 3.0 * s], 0.0, n(40.0, scale)),
        particle("minecraft:flash", at, [0.1, 0.1, 0.1], 0.0, 1),
    ]
}

/// Parry: clarao de faiscas na frente do punho/antebraco.
pub fn parry_cmds(at: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let mut v = sparks_cmds(at, scale * 1.6);
    v.push(particle("minecraft:flash", at, [0.1, 0.1, 0.1], 0.0, 1));
    v.push(particle("minecraft:end_rod", at, [1.0 * scale as f64, 1.0 * scale as f64, 1.0 * scale as f64], 0.5, n(30.0, scale)));
    v
}


// ---- armas: feixes, arcos, estrondos, projeteis ---------------------------------------------------

/// Pontos ao longo de um segmento, no maximo `max`, sem contar a origem.
pub fn along(from: [f64; 3], to: [f64; 3], max: usize) -> Vec<[f64; 3]> {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len < 0.01 || max == 0 {
        return vec![];
    }
    let n = ((len / 2.5).ceil() as usize).clamp(1, max);
    (1..=n).map(|i| {
        let k = i as f64 / n as f64;
        [from[0] + d[0] * k, from[1] + d[1] * k, from[2] + d[2] * k]
    }).collect()
}

/// Feixe: plasma (azul), ion (roxo/branco) ou chamas.
pub fn beam_cmds(from: [f64; 3], to: [f64; 3], width: f32, look: crate::weapons::BeamLook) -> Vec<String> {
    use crate::weapons::BeamLook;
    if !enabled() {
        return vec![];
    }
    let w = (width as f64 * 0.25).clamp(0.1, 3.0);
    let mut v = Vec::new();
    for p in along(from, to, 18) {
        match look {
            BeamLook::Plasma => {
                v.push(particle(&dust_spec([0.35, 0.85, 1.0], 3.0), p, [w, w, w], 0.0, 6));
                v.push(particle("minecraft:end_rod", p, [w * 0.5, w * 0.5, w * 0.5], 0.02, 2));
            }
            BeamLook::Ion => {
                v.push(particle(&dust_spec([0.75, 0.45, 1.0], 3.2), p, [w, w, w], 0.0, 6));
                v.push(particle("minecraft:electric_spark", p, [w, w, w], 0.2, 3));
            }
            BeamLook::Flame => {
                v.push(particle("minecraft:flame", p, [w, w, w], 0.08, 8));
                v.push(particle("minecraft:large_smoke", p, [w, w, w], 0.03, 2));
            }
        }
    }
    v
}

/// Arco eletrico de `from` ate `to` (zigue-zague fixo, sem sorteio).
pub fn arc_cmds(from: [f64; 3], to: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 3.0) as f64;
    along(from, to, 14)
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let j = if i % 2 == 0 { 0.6 } else { -0.6 } * s;
            particle("minecraft:electric_spark", [p[0] + j, p[1] + j * 0.5, p[2] - j], [0.2 * s, 0.2 * s, 0.2 * s], 0.15, n(4.0, scale))
        })
        .collect()
}

/// Estrondo sonico (golpes pesados, Elbow Rocket, final do Thundercloud).
pub fn sonic_boom_cmds(at: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    vec![
        particle("minecraft:sonic_boom", at, [0.5 * s, 0.5 * s, 0.5 * s], 0.0, n(2.0, scale)),
        particle("minecraft:cloud", at, [1.2 * s, 0.8 * s, 1.2 * s], 0.15, n(20.0, scale)),
    ]
}

/// Fumaca grossa (casco avariado, toco do braco).
pub fn smoke_cmds(at: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    vec![
        particle("minecraft:campfire_signal_smoke", at, [0.4 * s, 0.2, 0.4 * s], 0.02, 1),
        particle("minecraft:large_smoke", at, [0.6 * s, 0.4 * s, 0.6 * s], 0.03, n(3.0, scale)),
    ]
}

/// Explosao com clarao.
pub fn blast_cmds(at: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = scale.clamp(0.2, 4.0) as f64;
    vec![
        particle("minecraft:explosion_emitter", at, [0.4 * s, 0.4 * s, 0.4 * s], 0.0, n(2.0, scale)),
        particle("minecraft:flash", at, [0.1, 0.1, 0.1], 0.0, 1),
        particle("minecraft:flame", at, [1.0 * s, 1.0 * s, 1.0 * s], 0.15, n(20.0, scale)),
    ]
}

/// Raio so visual (Tesla Fist): coluna de faiscas e clarao.
pub fn lightning_cmds(at: [f64; 3], height: f64) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let top = [at[0], at[1] + height, at[2]];
    let mut v = arc_cmds(top, at, 1.6);
    v.push(particle("minecraft:flash", at, [0.1, 0.1, 0.1], 0.0, 1));
    v
}

/// Rastro de projetil a cada tick.
pub fn trail_cmds(at: [f64; 3], kind: crate::weapons::ShotKind) -> Vec<String> {
    use crate::weapons::ShotKind;
    if !enabled() {
        return vec![];
    }
    match kind {
        ShotKind::Missile => vec![
            particle("minecraft:flame", at, [0.2, 0.2, 0.2], 0.02, 3),
            particle("minecraft:large_smoke", at, [0.3, 0.3, 0.3], 0.01, 2),
        ],
        ShotKind::Bolt => vec![particle(&dust_spec([1.0, 0.45, 0.2], 2.4), at, [0.3, 0.3, 0.3], 0.0, 4)],
        ShotKind::Mortar => vec![
            particle(&dust_spec([0.4, 0.8, 1.0], 3.0), at, [0.5, 0.5, 0.5], 0.0, 6),
            particle("minecraft:electric_spark", at, [0.5, 0.5, 0.5], 0.2, 3),
        ],
    }
}

/// Fogo no corpo do Kaiju (Incinerator).
pub fn burn_cmds(at: [f64; 3], size: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = size.clamp(0.5, 6.0) as f64;
    vec![
        particle("minecraft:flame", at, [s, s, s], 0.04, n(14.0, 1.0)),
        particle("minecraft:smoke", at, [s, s, s], 0.02, n(6.0, 1.0)),
    ]
}

/// Faiscas e fumaca do Jaeger apanhando (`hurtServer`): min(40, 6 + dano) faiscas.
pub fn jaeger_hurt_cmds(at: [f64; 3], dealt: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    vec![
        particle("minecraft:electric_spark", at, [1.0, 1.0, 1.0], 0.5, (6.0 + dealt).min(40.0) as u32),
        particle("minecraft:large_smoke", at, [0.8, 0.8, 0.8], 0.05, 4),
    ]
}

/// `playsound` de um som do proprio Minecraft (sem o prefixo do mod).
pub fn vanilla_sound_cmd(id: &str, at: [f64; 3], volume: f32, pitch: f32) -> Option<String> {
    let c = config::get();
    if !c.sounds {
        return None;
    }
    let vol = (volume * c.sound_volume).clamp(0.0, 16.0);
    (vol > 0.0).then(|| format!("playsound {id} neutral @a {:.2} {:.2} {:.2} {:.3} {:.3}", at[0], at[1], at[2], vol, pitch.clamp(0.5, 2.0)))
}


/// Explosao de plasma (`FxKind.PLASMA_BLAST`): clarao azul e faiscas.
pub fn plasma_blast_cmds(at: [f64; 3], size: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let s = size.clamp(0.2, 8.0) as f64;
    vec![
        particle(&dust_spec([0.55, 0.85, 1.0], 3.0), at, [0.8 * s, 0.8 * s, 0.8 * s], 0.0, n(30.0, size)),
        particle("minecraft:end_rod", at, [0.6 * s, 0.6 * s, 0.6 * s], 0.2, n(16.0, size)),
        particle("minecraft:flash", at, [0.1, 0.1, 0.1], 0.0, 1),
        particle("minecraft:explosion", at, [0.5 * s, 0.5 * s, 0.5 * s], 0.0, n(2.0, size)),
    ]
}

/// Rastro do `PlasmaBoltEntity` (o original desenha no cliente; aqui sai do servidor).
pub fn bolt_trail_cmds(from: [f64; 3], to: [f64; 3], kind: u8, scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let steps = ((if kind == 2 { 5.0 } else { 12.0 }) * scale).round().max(1.0) as usize;
    let core = if kind == 1 { "minecraft:soul_fire_flame" } else { "minecraft:end_rod" };
    let dust = if kind == 1 { dust_spec([0.6, 1.0, 0.7], 1.8) } else { dust_spec([0.55, 0.85, 1.0], 1.6) };
    let spread = 0.1 * scale as f64;
    let mut v = Vec::new();
    for (i, p) in along(from, to, steps.min(16)).into_iter().enumerate() {
        v.push(particle(core, p, [0.0, 0.0, 0.0], 0.0, 1));
        if i % 2 == 0 {
            v.push(particle(&dust, p, [spread, spread, spread], 0.0, 1));
        }
        // Faisca eletrica em 2 de cada 3 pontos (menos no repetidor).
        if kind != 2 && (i * 7 + steps) % 3 != 0 {
            v.push(particle("minecraft:electric_spark", p, [0.0, 0.0, 0.0], 0.08, 1));
        }
    }
    if kind != 2 {
        v.push(particle("minecraft:soul_fire_flame", to, [0.0, 0.0, 0.0], 0.0, 1));
        v.push(particle("minecraft:end_rod", to, [0.15, 0.15, 0.15], 0.0, 1));
    }
    if kind == 1 {
        v.push(particle("minecraft:large_smoke", from, [0.0, 0.0, 0.0], 0.02, 1));
        v.push(particle("minecraft:flame", to, [0.03, 0.03, 0.03], 0.0, 1));
    }
    v
}

/// Rastro do missil: fogos, fumaca e chama atras.
pub fn missile_trail_cmds(from: [f64; 3], to: [f64; 3], _vel: [f64; 3], scale: f32) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let mut v = Vec::new();
    for p in along(from, to, ((5.0 * scale).round() as usize).clamp(1, 12)) {
        v.push(particle("minecraft:firework", p, [0.02, 0.02, 0.02], 0.0, 1));
        v.push(particle("minecraft:large_smoke", p, [0.0, 0.0, 0.0], 0.02, 1));
    }
    v.push(particle("minecraft:campfire_cosy_smoke", from, [0.4 * scale as f64, 0.4 * scale as f64, 0.4 * scale as f64], 0.005, scale.max(1.0) as u32));
    // Chama do motor saindo para tras (`-movimento x 0,2 / 0,15 / 0,1`).
    let back = |k: f64| [-_vel[0] * k, -_vel[1] * k, -_vel[2] * k];
    for _ in 1..scale.max(1.0) as usize {
        v.push(moving("minecraft:flame", to, back(0.2)));
    }
    v.push(moving("minecraft:flame", to, back(0.15)));
    v.push(moving("minecraft:flame", to, back(0.1)));
    v
}

/// Rastro do cuspe de acido ou do espinho do Kaiju.
pub fn kaiju_shot_trail_cmds(from: [f64; 3], to: [f64; 3], acid: bool) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    if acid {
        let mut v: Vec<String> = along(from, to, 3).into_iter().map(|p| particle(&dust_spec([0.45, 1.0, 0.2], 1.8), p, [0.0, 0.0, 0.0], 0.0, 1)).collect();
        v.push(particle("minecraft:item_slime", to, [0.0, 0.0, 0.0], 0.0, 1));
        v.push(particle("minecraft:sneeze", to, [0.02, 0.0, 0.02], 0.0, 1));
        v
    } else {
        vec![particle("minecraft:crit", to, [0.0, 0.0, 0.0], 0.0, 1)]
    }
}

/// Cabo do arpao (`CRIT` ao longo da linha).
pub fn harpoon_line_cmds(from: [f64; 3], to: [f64; 3]) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    along(from, to, 24).into_iter().map(|p| particle("minecraft:crit", p, [0.05, 0.05, 0.05], 0.0, 1)).collect()
}

// ---- execucao --------------------------------------------------------------------------------

fn run(host: &mut dyn ServerHost, who: EntityRef, line: &str) {
    who.run_command(host, line, PermissionLevel::Gamemasters, true);
}

/// Toca um som do mod em `at`, comandado por `who`.
pub fn play(host: &mut dyn ServerHost, who: EntityRef, event: &str, at: [f64; 3], volume: f32, pitch: f32) {
    if let Some(l) = sound_cmd(event, at, volume, pitch) {
        run(host, who, &l);
    }
}

/// Toca um som do Minecraft em `at`.
pub fn play_vanilla(host: &mut dyn ServerHost, who: EntityRef, id: &str, at: [f64; 3], volume: f32, pitch: f32) {
    if let Some(l) = vanilla_sound_cmd(id, at, volume, pitch) {
        run(host, who, &l);
    }
}

/// Toca um som so para quem `who` e (o piloto).
pub fn play_private(host: &mut dyn ServerHost, who: EntityRef, event: &str, volume: f32, pitch: f32) {
    if let Some(l) = private_sound_cmd(event, volume, pitch) {
        run(host, who, &l);
    }
}

/// Mostra um conjunto de particulas (saida de `*_cmds`).
pub fn show(host: &mut dyn ServerHost, who: EntityRef, cmds: &[String]) {
    let mut sends = Vec::new();
    let mut jets = Vec::new();
    for l in cmds {
        if l.starts_with("#jet ") {
            jets.extend(crate::fxc::Jet::from_marker(l));
        } else if l.starts_with("#fx ") {
            // Um `Fx.send` (de `cfx`): vai num pacote para os clientes desenharem (`fxc`).
            sends.extend(crate::fxc::Msg::from_marker(l));
        } else {
            run(host, who, l);
        }
    }
    crate::fxc::send(host, who, &sends);
    crate::fxc::send_jets(host, who, &jets);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    const AT: [f64; 3] = [10.5, 64.0, -3.25];

    fn all_effects() -> Vec<(&'static str, Vec<String>)> {
        vec![
            ("sparks", sparks_cmds(AT, 1.0)),
            ("dust", dust_cmds(AT, 1.0, "dirt")),
            ("slam", slam_cmds(AT, 1.0, "grass_block")),
            ("thruster", thruster_cmds(AT, [0.0, 1.0], 1.0)),
            ("blue_hit", blue_cmds(AT, 1.0, Blue::Hit)),
            ("blue_crit", blue_cmds(AT, 1.0, Blue::Crit)),
            ("blue_death", blue_cmds(AT, 2.0, Blue::Death)),
            ("acid", acid_cmds(AT, 1.0)),
            ("emp", emp_cmds(AT, 1.0)),
            ("parry", parry_cmds(AT, 1.0)),
        ]
    }

    #[test]
    fn todos_os_efeitos_geram_comandos_validos() {
        let _g = lock();
        for (name, cmds) in all_effects() {
            assert!(!cmds.is_empty(), "{name} vazio");
            for c in &cmds {
                assert!(c.starts_with("particle minecraft:"), "{name}: {c}");
                assert!(c.ends_with(" force"), "{name}: {c}");
                assert!(!c.contains(",,"), "{name}: virgula dupla {c}");
                // Contagem dentro do teto, numeros com ponto decimal (sem virgula de locale).
                let count: u32 = c.trim_end_matches(" force").rsplit(' ').next().unwrap().parse().unwrap();
                assert!((1..=300).contains(&count), "{name}: contagem {count}");
            }
        }
    }

    #[test]
    fn sangue_azul_e_azul_e_cresce_com_a_gravidade() {
        let _g = lock();
        let count = |k| -> u32 {
            blue_cmds(AT, 1.0, k).iter().map(|c| c.trim_end_matches(" force").rsplit(' ').next().unwrap().parse::<u32>().unwrap()).sum()
        };
        assert!(count(Blue::Hit) < count(Blue::Crit));
        assert!(count(Blue::Crit) < count(Blue::Death));
        let hit = blue_cmds(AT, 1.0, Blue::Hit).join("\n");
        // A cor do Kaiju Blue: pouco vermelho, muito azul.
        assert!(hit.contains("color:[0.12,0.68,1.00]"), "{hit}");
        assert!(hit.contains("soul_fire_flame"));
    }

    #[test]
    fn propulsor_solta_fogo_e_fumaca_para_tras() {
        let _g = lock();
        let c = thruster_cmds([0.0, 70.0, 0.0], [0.0, 1.0], 1.0);
        assert!(c.iter().any(|l| l.contains("minecraft:flame")));
        assert!(c.iter().any(|l| l.contains("smoke")));
        // Indo para +z, o fogo sai atras (z negativo).
        let flame = c.iter().find(|l| l.contains("minecraft:flame")).unwrap();
        let z: f64 = flame.split(' ').nth(4).unwrap().parse().unwrap();
        assert!(z < 0.0, "fogo saiu na frente: z={z}");
    }

    #[test]
    fn faiscas_poeira_e_pedras_existem() {
        let _g = lock();
        assert!(sparks_cmds(AT, 1.0).iter().any(|l| l.contains("electric_spark")));
        let d = dust_cmds(AT, 1.0, "stone").join("\n");
        assert!(d.contains("minecraft:poof") && d.contains("Name:\"minecraft:stone\""));
        let s = slam_cmds(AT, 1.0, "dirt").join("\n");
        assert!(s.contains("minecraft:explosion") && s.contains("large_smoke") && s.contains("block_state"));
    }

    #[test]
    fn efeitos_maiores_usam_mais_particulas() {
        let _g = lock();
        let sum = |v: Vec<String>| -> u32 { v.iter().map(|c| c.trim_end_matches(" force").rsplit(' ').next().unwrap().parse::<u32>().unwrap()).sum() };
        assert!(sum(sparks_cmds(AT, 2.0)) > sum(sparks_cmds(AT, 1.0)));
        assert!(sum(slam_cmds(AT, 2.0, "dirt")) > sum(slam_cmds(AT, 1.0, "dirt")));
    }

    #[test]
    fn config_desliga_particulas_e_sons() {
        let _g = lock();
        let before = config::get();
        let mut c = before;
        c.particles = false;
        c.sounds = false;
        config::set(c);
        for (name, cmds) in all_effects() {
            assert!(cmds.is_empty(), "{name} saiu com particulas desligadas");
        }
        assert_eq!(sound_cmd(ev::JAEGER_STEP, AT, 1.0, 1.0), None);
        assert_eq!(private_sound_cmd(ev::JAEGER_ALARM, 1.0, 1.0), None);
        config::set(before);
        assert!(sound_cmd(ev::JAEGER_STEP, AT, 1.0, 1.0).is_some());
    }

    #[test]
    fn volume_da_config_escala_e_zero_cala() {
        let _g = lock();
        let before = config::get();
        let vol = |c: &str| -> f32 { c.split(' ').nth(7).unwrap().parse().unwrap() };
        let normal = vol(&sound_cmd(ev::KAIJU_ROAR, AT, 2.0, 1.0).unwrap());
        let mut c = before;
        c.sound_volume = 0.5;
        config::set(c);
        let half = vol(&sound_cmd(ev::KAIJU_ROAR, AT, 2.0, 1.0).unwrap());
        c.sound_volume = 0.0;
        config::set(c);
        assert_eq!(sound_cmd(ev::KAIJU_ROAR, AT, 2.0, 1.0), None);
        config::set(before);
        assert!((half - normal * 0.5).abs() < 1e-3, "{half} vs {normal}");
    }

    #[test]
    fn som_do_mod_usa_o_namespace_e_posicao() {
        let _g = lock();
        let l = sound_cmd(ev::JAEGER_STEP, AT, 1.5, 0.8).unwrap();
        assert!(l.starts_with("playsound rim:jaeger.step neutral @a 10.50 64.00 -3.25"), "{l}");
        let p = private_sound_cmd(ev::JAEGER_ALARM, 1.0, 1.0).unwrap();
        assert!(p.starts_with("playsound rim:jaeger.alarm master @s ~ ~ ~"), "{p}");
    }

    #[test]
    fn todos_os_eventos_existem_no_sounds_json() {
        // Confere com o arquivo do pacote quando ele esta no disco (no empacotamento).
        for path in ["/tmp/rimpack/assets/rim/sounds.json", "../rimpack/assets/rim/sounds.json"] {
            if let Ok(text) = std::fs::read_to_string(path) {
                for e in ev::ALL {
                    assert!(text.contains(&format!("\"{e}\": {{")), "evento {e} falta no sounds.json");
                }
                return;
            }
        }
    }

    #[test]
    fn feixe_e_arco_ficam_limitados() {
        let _g = crate::config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let far = [500.0, 0.0, 0.0];
        assert!(along([0.0; 3], far, 18).len() <= 18);
        assert!(along([0.0; 3], [0.0; 3], 18).is_empty());
        let pts = along([0.0; 3], [10.0, 0.0, 0.0], 18);
        assert!((pts.last().unwrap()[0] - 10.0).abs() < 1e-9, "chega no fim");
        for look in [crate::weapons::BeamLook::Plasma, crate::weapons::BeamLook::Ion, crate::weapons::BeamLook::Flame] {
            let v = beam_cmds([0.0; 3], far, 6.0, look);
            assert!(!v.is_empty() && v.len() <= 40);
            assert!(v.iter().all(|l| l.starts_with("particle ") && l.ends_with(" force")));
        }
        assert!(arc_cmds([0.0; 3], far, 1.0).len() <= 14);
    }
}

/// `ClientFx.tell`: aviso do golpe (clarao + rastros de end_rod + faiscas), maior por categoria.
/// `Category.level` (I a V).
pub fn category_level(category: &str) -> f32 {
    match category {
        "I" => 1.0,
        "II" => 2.0,
        "III" => 3.0,
        "IV" => 4.0,
        _ => 5.0,
    }
}

#[allow(dead_code)]
pub fn tell_cmds(at: [f64; 3], category: &str) -> Vec<String> {
    if !enabled() {
        return vec![];
    }
    let cat = match category {
        "I" => 1.0,
        "II" => 2.0,
        "III" => 3.0,
        "IV" => 4.0,
        _ => 5.0,
    };
    let r = 0.7 + 0.25 * cat as f64;
    vec![
        particle("minecraft:flash", at, [0.0, 0.0, 0.0], 0.0, 1),
        particle("minecraft:end_rod", at, [0.2 * r, 0.2 * r, 0.2 * r], 0.375 * r, (14.0 + 3.0 * cat) as u32),
        particle("minecraft:electric_spark", at, [0.3 * r, 0.3 * r, 0.3 * r], 0.9 * r, (10.0 + 2.0 * cat) as u32),
    ]
}
