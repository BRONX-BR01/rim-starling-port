//! O Jaeger gigante (`Jaeger3xEntity` + `GiantGipsyModel`): a passada no servidor (`detectFootsteps`,
//! `scriptSteps`, `machinery`, `onFootfall`) e, no cliente, as poses gigantes de todos os Jaegers
//! (o original usa o `GiantGipsyModel` para todas as variantes do Jaeger 3x).

use crate::anim::{envelope, Pt, Skel, P};
use crate::gait::{self, coil, drive, ease, kick, Body, Build, GiantGait, Spring, Struck, Terrain};
use crate::giant_rig::{GiantIn, GiantLeg};
use crate::jaeger::{self, Special, Variant, Weapon};
use crate::sync::{GSync, GAIT_KEY};
use mod_api::{Holder, ServerHost};
use std::collections::HashMap;
use std::f32::consts::PI;

// ---------------------------------------------------------------------------------------------
// Passada (servidor)
// ---------------------------------------------------------------------------------------------

/// `Jaeger3xEntity.FITS`: a passada de cada variante (`walkingAs`) e o peso do golpe (`struck`).
pub fn jaeger_build(id: &str) -> (Build, f32) {
    let g = (3.45, 0.5, 13.0, 24.0, 0.525, 1.9, 0.62f32, 0.42f32, 5.0, 3.2);
    if id == "gipsy_danger" {
        return (Build::new(g.0, g.1, g.2, g.3, g.4, g.5, g.6, g.7, g.8, g.9), 36.0);
    }
    let speed = crate::stats::JAEGERS.iter().find(|s| s.id == id).map_or(0.172, |s| s.speed as f64);
    let pace = speed / 0.172;
    let stride = pace.sqrt();
    let side = if id == "cherno_alpha" { g.0 * 1.12 } else { g.0 };
    let struck = match id {
        "cherno_alpha" => 46.0,
        "striker_eureka" => 32.0,
        "crimson_typhoon" => 34.0,
        _ => 38.0,
    };
    let clearance = g.9 * (stride as f32) as f64;
    (Build::new(side, g.1, g.2 * stride, g.3 * stride, g.4 * pace, g.5 * pace, g.6, g.7, g.8, clearance), struck)
}

/// Um som da maquina (`rig`: 26 blocos acima dos pes) ou um aviso ao piloto (`bootStage`).
#[derive(Clone, Debug, PartialEq)]
pub enum Machine {
    Vanilla(&'static str, f32, f32),
    Servo(f32, f32),
    Say(&'static str),
}

/// O que `detectFootsteps` precisa saber do Jaeger neste tick.
pub struct JNow {
    pub pos: [f64; 3],
    pub yaw: f32,
    pub grounded: bool,
    pub health: f32,
    pub action: i32,
    /// `actionTime(0)`: ticks da acao.
    pub t: f32,
    pub impact: i32,
    pub variant: &'static Variant,
    pub bracing: bool,
    pub dead: bool,
    pub assembling: bool,
}

/// O estado de pes do Jaeger gigante (fica no `JMob`).
pub struct JFeet {
    pub gait: GiantGait,
    pub struck: Struck,
    step_action: i32,
    step_clock: f32,
    was_bracing: bool,
    pub age: i32,
    last: Option<GSync>,
    pace: f32,
}

fn crossed(from: f32, to: f32, at: f32) -> bool {
    from < at && to >= at
}

impl JFeet {
    pub fn new(id: &str) -> JFeet {
        let (build, struck) = jaeger_build(id);
        JFeet {
            gait: GiantGait::new(build),
            struck: Struck::new(struck),
            step_action: 0,
            step_clock: -1.0,
            was_bracing: false,
            age: 0,
            last: None,
            pace: crate::config::get().pace,
        }
    }

    fn body(&self, n: &JNow) -> Body {
        Body { x: n.pos[0], y: n.pos[1], z: n.pos[2], yaw: n.yaw, tick: self.age }
    }

    /// `detectFootsteps`: `down(pe, onde, forca)` e o `footDown` de cada pisada.
    pub fn footsteps(&mut self, n: &JNow, w: &mut dyn Terrain, out: &mut Vec<Machine>, down: &mut dyn FnMut(usize, [f64; 3], f32)) {
        self.age += 1;
        if n.assembling || n.dead {
            return;
        }
        self.script_steps(n, w, out);
        let body = self.body(n);
        let free = n.action == jaeger::NONE && !n.bracing;
        self.gait.tick(&body, n.grounded, free, w, down);
    }

    fn step(&mut self, f: usize, body: &Body, w: &mut dyn Terrain, ahead: f64, out: f64, ticks: i32, strength: f32) {
        self.gait.take_step(f, body, w, ahead, out, ticks, strength);
    }

    fn script_steps(&mut self, n: &JNow, w: &mut dyn Terrain, out: &mut Vec<Machine>) {
        let a = n.action;
        let t = n.t;
        if a != self.step_action || t < self.step_clock {
            self.step_action = a;
            self.step_clock = -1.0;
        }
        let from = self.step_clock;
        self.step_clock = t;
        let body = self.body(n);
        let heavy = self.struck.tick(n.health, self.age);
        if heavy && a == jaeger::NONE && self.gait.moving() < 0.5 {
            self.step(1, &body, w, -4.0, 0.3, 14, 0.8);
        }
        if heavy {
            out.push(Machine::Vanilla("minecraft:entity.zombie.attack_iron_door", 6.0, 0.45));
            out.push(Machine::Vanilla("minecraft:entity.iron_golem.damage", 5.0, 0.5));
        }
        machinery(a, from, t, n.impact, out);
        if n.bracing && !self.was_bracing {
            self.step(1, &body, w, -4.0, 0.3, 12, 0.7);
        }
        self.was_bracing = n.bracing;
        if self.gait.moving() > 0.5 {
            return;
        }
        let pace = self.pace;
        let quick = |k: f32| (k * pace) as i32;
        let impact = n.impact as f32;
        match a {
            jaeger::PUNCH_LEFT | jaeger::PUNCH_RIGHT => {
                if crossed(from, t, 0.5) && self.gait.ahead(0, &body) < 2.5 {
                    self.step(0, &body, w, 7.5, 0.4, quick(7.0), 0.8);
                }
            }
            jaeger::UPPERCUT => {
                if crossed(from, t, 1.0) && self.gait.ahead(0, &body) < 2.5 {
                    self.step(0, &body, w, 4.5, 0.5, quick(8.0), 0.8);
                }
            }
            jaeger::SLAM => {
                if crossed(from, t, 2.0) {
                    self.step(0, &body, w, 1.5, 2.2, quick(6.0), 0.7);
                }
                if crossed(from, t, 10.0) {
                    self.step(1, &body, w, -1.5, 2.2, quick(6.0), 0.7);
                }
            }
            jaeger::WEAPON => {
                let wp = n.variant.weapon;
                let big = matches!(wp, Weapon::ArcCannon | Weapon::Incinerator);
                let out_ = if wp == Weapon::Incinerator { 1.4 } else { 0.6 };
                if crossed(from, t, 1.0) && self.gait.ahead(0, &body) < 2.5 {
                    self.step(0, &body, w, if big { 3.8 } else { 4.5 }, out_, quick(8.0), 0.7);
                }
                if big && crossed(from, t, 4.0) && self.gait.ahead(1, &body) > -2.0 {
                    self.step(1, &body, w, -3.2, out_, quick(8.0), 0.7);
                }
            }
            jaeger::SPECIAL | jaeger::SPECIAL_ALT => {
                let q = quick(8.0);
                match jaeger::special_for(n.variant, a) {
                    Special::ElbowRocket => {
                        if crossed(from, t, impact - 15.0) {
                            self.step(0, &body, w, 8.0, 0.4, quick(9.0), 1.0);
                        }
                    }
                    Special::ChainSword => {
                        if crossed(from, t, impact - 14.0) {
                            self.step(0, &body, w, 5.0, 1.6, q, 0.8);
                        }
                    }
                    Special::StingBlades => {
                        if crossed(from, t, 4.0) {
                            self.step(0, &body, w, 5.0, 0.4, q, 0.7);
                        }
                        if crossed(from, t, impact + 2.0) {
                            self.step(1, &body, w, 4.0, 0.4, quick(6.0), 0.6);
                        }
                        if crossed(from, t, impact + 9.0) {
                            self.step(0, &body, w, 4.0, 0.4, quick(6.0), 0.6);
                        }
                    }
                    Special::Thundercloud => {
                        if crossed(from, t, 1.0) {
                            self.step(0, &body, w, 0.8, 2.6, q, 0.7);
                        }
                        if crossed(from, t, 4.0) {
                            self.step(1, &body, w, -0.8, 2.6, q, 0.7);
                        }
                    }
                    Special::TeslaFist | Special::DrillFist => {
                        if crossed(from, t, impact - 6.0) && self.gait.ahead(0, &body) < 2.5 {
                            self.step(0, &body, w, 7.5, 0.5, quick(7.0), 0.9);
                        }
                    }
                    Special::IonCannon => {
                        if crossed(from, t, 2.0) {
                            self.step(0, &body, w, 4.0, 0.8, q, 0.7);
                        }
                        if crossed(from, t, 6.0) {
                            self.step(1, &body, w, -3.5, 0.8, q, 0.7);
                        }
                    }
                }
            }
            jaeger::STAGGER => {
                if crossed(from, t, 0.0) {
                    self.step(1, &body, w, -5.0, 0.5, 11, 0.9);
                }
            }
            _ => {}
        }
    }

    /// Onde esta o pe `f` agora.
    pub fn foot_at(&self, f: usize, pos: [f64; 3], yaw: f32) -> [f64; 3] {
        let body = Body { x: pos[0], y: pos[1], z: pos[2], yaw, tick: self.age };
        let ft = self.gait.foot(f, &body, yaw, 0.0);
        [ft.x, ft.y, ft.z]
    }

    /// Manda a passada ao cliente se mudou. `flags`: 1 no chao, 2 preso, 4 Kaiju ao alcance.
    /// `clearance`: altura sobre o chao (decimos de bloco) quando no ar.
    pub fn publish(&mut self, host: &mut dyn ServerHost, id: u32, flags: i32, clearance: i32) {
        let Some(key) = GAIT_KEY.get() else { return };
        let v = GSync { gait: self.gait.snapshot(self.age), struck_at: self.struck.at, struck_power: self.struck.power, lost: clearance, flags };
        if self.last.as_ref().is_some_and(|l| l.same(&v)) {
            return;
        }
        if key.set(host, Holder::Entity(id), v.clone()).is_ok() {
            self.last = Some(v);
        }
    }
}

/// `machinery` + `bootStage`: os sons de pistao, servo e vapor de cada acao.
fn machinery(a: i32, from: f32, t: f32, impact: i32, out: &mut Vec<Machine>) {
    let imp = impact as f32;
    let mut at = |when: f32, m: Machine| {
        if crossed(from, t, when) {
            out.push(m);
        }
    };
    match a {
        jaeger::POWER_UP => {
            for (when, said, sound, vol, pitch) in [
                (2.0, "REACTOR ONLINE", "minecraft:block.fire.extinguish", 4.0, 0.5),
                (10.0, "RIGHT HEMISPHERE CALIBRATED", "minecraft:block.piston.extend", 6.0, 0.5),
                (18.0, "LEFT HEMISPHERE CALIBRATED", "minecraft:block.piston.extend", 6.0, 0.55),
                (28.0, "NEURAL HANDSHAKE HOLDING", "minecraft:block.iron_trapdoor.close", 8.0, 0.5),
            ] {
                at(when, Machine::Vanilla(sound, vol, pitch));
                at(when, Machine::Say(said));
            }
        }
        jaeger::WEAPON => {
            at(1.0, Machine::Vanilla("minecraft:block.piston.extend", 5.0, 0.6));
            at(8.0, Machine::Vanilla("minecraft:block.iron_trapdoor.close", 6.0, 0.5));
            at(imp + 4.0, Machine::Vanilla("minecraft:block.fire.extinguish", 4.0, 0.7));
            at(imp + 10.0, Machine::Vanilla("minecraft:block.piston.contract", 4.0, 0.5));
        }
        jaeger::PUNCH_LEFT | jaeger::PUNCH_RIGHT | jaeger::UPPERCUT | jaeger::SLAM | jaeger::SPECIAL | jaeger::SPECIAL_ALT => {
            at(1.0, Machine::Servo(4.0, 0.55));
            at(imp - 5.0, Machine::Vanilla("minecraft:block.piston.extend", 5.0, 0.5));
            at(imp + 4.0, Machine::Vanilla("minecraft:block.fire.extinguish", 3.0, 0.6));
            at(imp + 10.0, Machine::Vanilla("minecraft:block.piston.contract", 4.0, 0.5));
        }
        _ => {}
    }
}

/// `onFootfall` do Jaeger gigante: forca 1 a 1,4 pela velocidade (de 0,36 a 0,96 por pace).
pub fn boot_force(speed: f32, pace: f32) -> f32 {
    1.0 + 0.4 * ((speed / pace - 0.36) / 0.6).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------------------------
// Modelo (cliente): `GiantGipsyModel`
// ---------------------------------------------------------------------------------------------

/// O que o modelo gigante le do Jaeger neste quadro.
pub struct JGiantIn {
    pub g: GiantIn,
    pub m: JMotion,
    /// Idade real (ticks + parcial, sem dividir pelo pace).
    pub raw: f32,
    pub pace: f32,
    pub seized: bool,
    pub armless: bool,
    pub body_in_reach: bool,
    pub on_ground: bool,
    /// Velocidade vertical (blocos por tick) e altura sobre o chao.
    pub vy: f32,
    pub clearance: f32,
    pub powered: bool,
    /// `isWreck`.
    pub wreck: bool,
    /// `isBurning`: o pos-combustor ligado.
    pub burning: bool,
    pub emp: bool,
    pub emp_immune: bool,
    pub dead: bool,
    pub id: u32,
    pub variant: usize,
}

/// `GiantGipsyModel.Motion`.
#[derive(Clone, Debug)]
pub struct JMotion {
    pub age: f32,
    pub fresh: bool,
    drop: Spring,
    sway: Spring,
    lean: Spring,
    torso_yaw: Spring,
    torso_roll: Spring,
    arm: [Spring; 2],
    elbow: [Spring; 2],
    turbine: f32,
    hit_age: f32,
    hit_power: f32,
    seize: f32,
    dt: f32,
    emp: f32,
    air: Spring,
    climb: Spring,
    brace: Spring,
    air_amt: f32,
    climb_amt: f32,
    brace_amt: f32,
    fall_fast: f32,
    aloft: bool,
    apex: f64,
    launch_age: f32,
    land_age: f32,
    land_power: f32,
    great: bool,
}

impl Default for JMotion {
    fn default() -> JMotion {
        JMotion {
            age: 0.0,
            fresh: true,
            drop: Spring::default(),
            sway: Spring::default(),
            lean: Spring::default(),
            torso_yaw: Spring::default(),
            torso_roll: Spring::default(),
            arm: [Spring::default(); 2],
            elbow: [Spring::default(); 2],
            turbine: 0.0,
            hit_age: -1.0,
            hit_power: 0.0,
            seize: 0.0,
            dt: 0.0,
            emp: 0.0,
            air: Spring::default(),
            climb: Spring::default(),
            brace: Spring::default(),
            air_amt: 0.0,
            climb_amt: 0.0,
            brace_amt: 0.0,
            fall_fast: 0.0,
            aloft: false,
            apex: 0.0,
            launch_age: -1.0,
            land_age: -1.0,
            land_power: 0.0,
            great: false,
        }
    }
}

/// `Carriage`: o jeito de andar de cada variante.
#[derive(Clone, Copy)]
struct Carriage {
    swagger: f32,
    sway: f32,
    bob: f32,
    crouch: f32,
    lean: f32,
    arm_swing: f32,
    guard: f32,
    spread: f32,
}

const fn car(swagger: f32, sway: f32, bob: f32, crouch: f32, lean: f32, arm_swing: f32, guard: f32, spread: f32) -> Carriage {
    Carriage { swagger, sway, bob, crouch, lean, arm_swing, guard, spread }
}

fn carriage(variant: usize) -> Carriage {
    match jaeger::VARIANTS.get(variant).map_or("", |v| v.name) {
        "striker_eureka" => car(0.55, 0.7, 0.85, 0.9, 1.4, 1.2, 0.25, 0.8),
        "crimson_typhoon" => car(0.7, 0.8, 0.75, 1.25, 1.2, 0.7, 0.6, 1.1),
        "cherno_alpha" => car(0.45, 1.5, 1.6, 1.35, 1.8, 0.75, 0.2, 1.4),
        "coyote_tango" => car(0.6, 0.6, 0.8, 1.0, 0.8, 0.85, 0.1, 1.0),
        "horizon_brave" => car(0.8, 1.2, 1.3, 1.15, 2.2, 0.9, 0.2, 1.1),
        _ => car(1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0),
    }
}

/// `Jank`: uma placa que balanca com as pisadas e os golpes.
#[derive(Clone, Copy)]
struct Jank {
    part: Pt,
    axis: u8,
    amount: f32,
    delay: f32,
    quick: f32,
}

impl Jank {
    fn apply(&self, s: &mut [P], kick: f32) {
        let a = self.amount * kick;
        match self.axis {
            0 => s[self.part].rx += a,
            1 => s[self.part].ry += a,
            _ => s[self.part].rz += a,
        }
    }
}

const STAGE_AT: [f32; 9] = [0.04, 0.14, 0.24, 0.32, 0.44, 0.58, 0.66, 0.74, 0.86];
const STAGE_DROPS: [bool; 9] = [true, false, false, false, true, true, true, true, true];

/// As partes do `GiantGipsyModel` (indice 0 = esquerda, 1 = direita, como no original).
pub struct GiantGipsy {
    hips: Pt,
    torso: Pt,
    head: Pt,
    turbine: Pt,
    arm: [Pt; 2],
    forearm: [Pt; 2],
    fist: [Pt; 2],
    thumb: [Pt; 2],
    finger: [[Pt; 4]; 2],
    tip: [[Pt; 4]; 2],
    toe: [Pt; 2],
    skirt: [Pt; 2],
    knee: [Pt; 2],
    calf: [Pt; 2],
    pauldron: [Pt; 2],
    p_front: [Pt; 2],
    p_back: [Pt; 2],
    louver: [Pt; 8],
    missile_door: [Pt; 2],
    back_cannon: [Pt; 2],
    ion: [Pt; 2],
    launcher: [Pt; 2],
    drill: [Pt; 2],
    sting_plate: [Pt; 2],
    sting_blade: [Pt; 2],
    harpoon_head: Pt,
    third_fist: Pt,
    third_finger: [Pt; 4],
    third_tip: [Pt; 4],
    third_arm: Pt,
    plasma_barrel: Pt,
    chain_sword: Pt,
    sword: [Pt; 7],
    flap1: Pt,
    flap2: Pt,
    telescoping: bool,
    stages: Vec<Vec<Pt>>,
    stage_roots: Vec<Vec<Pt>>,
    legs: [GiantLeg; 2],
    jank: Vec<Jank>,
    detail: f32,
    nil: Pt,
}

fn rot(s: &mut [P], p: Pt, x: f32, y: f32, z: f32) {
    s[p].rx += x;
    s[p].ry += y;
    s[p].rz += z;
}

fn off(s: &mut [P], p: Pt, x: f32, y: f32, z: f32) {
    s[p].x += x;
    s[p].y += y;
    s[p].z += z;
}

fn smooth01(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn approach(from: f32, to: f32, by: f32) -> f32 {
    gait::approach(from, to, by)
}

/// `dodgeWay` do original (0 frente, 1 tras, 2 esquerda, 3 direita) a partir do do port.
pub fn java_way(port: i32) -> i32 {
    match port {
        0 => 1,
        1 => 0,
        w => w,
    }
}

/// `stopped`: com o corpo de um Kaiju ao alcance, o golpe "para" no impacto.
fn stopped(t: f32, impact: i32, hold: f32, something: bool) -> f32 {
    if something { gait::hit_stop(t, impact as f32, hold, 6.0) } else { t }
}

fn landed(m: &mut JMotion, t: f32, at: f32, power: f32, pace: f32) {
    if t >= at {
        m.hit_age = (t - at) * pace;
        m.hit_power = power;
    }
}

fn readied(t: f32, fire: i32, duration: i32, most: f32) -> f32 {
    envelope(t, 0.0, 3.0f32.max(most.min(fire as f32 * 0.45)), duration as f32 - 7.0, duration as f32)
}

fn settled(t: f32, fire: f32, over: f32) -> f32 {
    if t >= fire { (-(t - fire) / over).exp() } else { 0.0 }
}

fn pod_hunt(t: f32) -> f32 {
    let span = 92.0;
    let n = (t / span).floor() as i32;
    let u = t / span - n as f32;
    let from = bearing(n - 1);
    let to = bearing(n);
    let mv = smooth01(u * span / 9.0);
    let stop = u * span - 9.0;
    let kick = if stop > 0.0 && stop < 3.0 { (stop / 3.0 * PI).sin() * (1.0 - stop / 3.0) * 0.012 } else { 0.0 };
    from + mv * (to - from) + kick
}

fn bearing(n: i32) -> f32 {
    let h = n.wrapping_mul(734287) ^ ((n as u32) >> 3) as i32;
    ((h & 0xFF) as f32 / 255.0 - 0.5) * 0.34
}

fn servo_check(t: f32) -> f32 {
    let ph = t.rem_euclid(260.0);
    let k = if ph < 130.0 { ph } else { ph - 130.0 };
    let v = if k < 3.0 {
        k / 3.0
    } else if k < 13.0 {
        1.0
    } else if k < 21.0 {
        1.0 - smooth01((k - 13.0) / 8.0)
    } else {
        0.0
    };
    (if ph < 130.0 { 0.6 } else { -0.6 }) * v
}

fn twitch(t: f32) -> f32 {
    let ph = t.rem_euclid(37.0);
    let v = if ph < 1.5 {
        ph / 1.5
    } else if ph < 4.0 {
        1.0 - (ph - 1.5) / 2.5
    } else {
        0.0
    };
    (if ((t / 37.0) as i32) % 2 == 0 { 1.0 } else { -1.0 }) * v
}

fn turned(t: f32, a: f32, b: f32, c: f32, d: f32, v: f32) -> f32 {
    if t <= a {
        return 0.0;
    }
    if t < b {
        let x = t - a;
        return v * x * x / (2.0 * (b - a));
    }
    let up = v * (b - a) / 2.0;
    if t < c {
        return up + v * (t - b);
    }
    let flat = up + v * (c - b);
    if t < d {
        let x = t - c;
        return flat + v * (x - x * x / (2.0 * (d - c)));
    }
    flat + v * (d - c) / 2.0
}

fn cloud_turn(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    let v = 0.55;
    let total = turned(d, a, b, c, d, v);
    let whole = ((total / (PI * 2.0)).round() as i32).max(1) as f32 * (PI * 2.0);
    turned(t, a, b, c, d, v) * whole / total
}

impl GiantGipsy {
    pub fn new(s: &Skel, detail: f32) -> GiantGipsy {
        let g = |n: &str| s.get(n);
        let sides = ["left_", "right_"];
        let two = |f: &dyn Fn(&str) -> String| [g(&f(sides[0])), g(&f(sides[1]))];
        let mut finger = [[0; 4]; 2];
        let mut tip = [[0; 4]; 2];
        let mut louver = [0; 8];
        for sd in 0..2 {
            for k in 0..4 {
                finger[sd][k] = g(&format!("{}finger{}", sides[sd], k + 1));
                tip[sd][k] = g(&format!("{}finger{}_tip", sides[sd], k + 1));
                louver[sd * 4 + k] = g(&format!("{}vent_louver{}", sides[sd], k + 1));
            }
        }
        let mut third_finger = [0; 4];
        let mut third_tip = [0; 4];
        for k in 0..4 {
            third_finger[k] = g(&format!("third_finger{}", k + 1));
            third_tip[k] = g(&format!("third_finger{}_tip", k + 1));
        }
        let mut sword = [0; 7];
        for (i, n) in ["sword_seg1", "sword_seg2", "sword_seg3", "sword_seg4", "sword_seg5", "sword_seg6", "sword_point"].iter().enumerate() {
            sword[i] = g(n);
        }
        let hips = g("hips");
        let legs = [
            GiantLeg::new(&[0, hips], g("left_leg"), g("left_shin"), g("left_foot"), false),
            GiantLeg::new(&[0, hips], g("right_leg"), g("right_shin"), g("right_foot"), false),
        ];
        let mut jank = Vec::new();
        let mut add = |n: &str, axis: u8, amount: f32, delay: f32, quick: f32| {
            if let Some(p) = s.find(n) {
                jank.push(Jank { part: p, axis, amount, delay, quick });
            }
        };
        for sd in 0..2 {
            let n = sides[sd];
            let out = if sd == 0 { 1.0 } else { -1.0 };
            let list: &[(&str, u8, f32, f32, f32)] = &[
                ("heel", 0, 0.05, 0.0, 1.5),
                ("toe_cap", 0, 0.018, 0.0, 1.7),
                ("shin_outer", 2, out * 0.024, 1.0, 1.3),
                ("shin_inner", 2, -out * 0.018, 1.0, 1.6),
                ("shin_front", 0, 0.02, 1.0, 1.4),
                ("calf", 0, 0.03, 1.3, 1.2),
                ("knee", 0, -0.03, 1.5, 1.4),
                ("thigh_outer", 2, out * 0.022, 2.0, 1.25),
                ("thigh_plate", 0, -0.016, 2.0, 1.45),
                ("thigh_back", 0, 0.02, 2.2, 1.3),
                ("hip_skirt", 0, 0.04, 2.6, 1.1),
                ("rib", 2, out * 0.01, 3.6, 1.5),
                ("pec_side", 2, out * 0.01, 4.0, 1.4),
                ("collar", 2, out * 0.022, 4.6, 1.2),
                ("cheek", 1, out * 0.018, 5.2, 1.6),
                ("pauldron", 2, out * 0.024, 4.6, 1.1),
                ("pauldron_cap", 2, out * 0.03, 5.0, 1.3),
                ("pauldron_front", 0, -0.03, 5.0, 1.45),
                ("pauldron_back", 0, 0.03, 5.0, 1.45),
                ("bicep_plate", 2, out * 0.02, 5.2, 1.5),
                ("forearm_outer", 2, out * 0.024, 5.8, 1.35),
                ("forearm_top", 0, -0.02, 5.8, 1.5),
                ("cuff", 0, 0.018, 6.2, 1.6),
                ("rocket_flap1", 0, 0.05, 5.6, 1.7),
                ("rocket_flap2", 0, -0.05, 5.8, 1.7),
                ("knuckle_guard", 0, 0.018, 6.6, 1.6),
                ("claw1", 0, 0.02, 0.3, 1.8),
                ("claw2", 0, 0.02, 0.3, 1.8),
                ("claw3", 0, 0.02, 0.3, 1.8),
                ("toe1_plate", 0, 0.02, 0.2, 1.7),
                ("toe2_plate", 0, 0.02, 0.2, 1.7),
                ("toe3_plate", 0, 0.02, 0.2, 1.7),
                ("shin_band", 0, 0.02, 1.0, 1.5),
                ("knee_spike", 0, -0.03, 1.6, 1.3),
                ("thigh_strap", 2, out * 0.02, 2.0, 1.4),
                ("nappy_side", 0, 0.03, 2.6, 1.2),
                ("cod_side", 2, out * 0.02, 2.8, 1.3),
                ("chest_side", 2, out * 0.014, 3.8, 1.4),
                ("pec", 2, out * 0.012, 4.0, 1.4),
                ("chest", 0, 0.01, 4.0, 1.4),
                ("dome_flank", 2, out * 0.02, 4.4, 1.3),
                ("exhaust_stack", 0, 0.025, 4.6, 1.2),
                ("tower_side", 2, out * 0.015, 4.8, 1.3),
                ("dome_shoulder", 2, out * 0.025, 4.8, 1.2),
                ("neck_piston", 0, 0.02, 5.0, 1.6),
                ("cab_side", 2, out * 0.015, 5.0, 1.5),
                ("angel_wing", 0, 0.03, 5.0, 1.1),
                ("angel_wing_tip", 0, 0.04, 5.6, 1.0),
                ("cannon_jacket", 0, 0.02, 5.0, 1.3),
                ("pauldron_under", 2, out * 0.02, 5.0, 1.3),
                ("pauldron_rim", 2, out * 0.025, 5.2, 1.4),
                ("upper_arm", 2, out * 0.015, 5.2, 1.4),
                ("cheek_guard", 1, out * 0.02, 5.2, 1.6),
                ("canopy", 0, 0.012, 5.2, 1.6),
                ("knuckles", 0, 0.018, 6.6, 1.6),
            ];
            for &(name, axis, amount, delay, quick) in list {
                add(&format!("{n}{name}"), axis, amount, delay, quick);
            }
        }
        let mut center: Vec<(String, u8, f32, f32, f32)> = vec![
            ("nappy".into(), 0, 0.024, 2.6, 1.3),
            ("waist_band".into(), 0, 0.015, 3.0, 1.4),
            ("belly".into(), 0, 0.012, 3.2, 1.5),
            ("keel".into(), 0, 0.015, 3.4, 1.4),
            ("bib".into(), 0, 0.015, 4.0, 1.4),
            ("emblem".into(), 0, 0.01, 4.2, 1.6),
            ("turbine_mount".into(), 0, 0.012, 4.6, 1.3),
            ("tower_front".into(), 0, 0.02, 4.8, 1.2),
            ("tower_back".into(), 0, 0.02, 4.9, 1.2),
        ];
        for i in 0..4 {
            center.push((format!("tower_corner{i}"), 0, 0.015, 5.0, 1.3));
        }
        for (n, axis, amount, delay, quick) in [
            ("dome_top", 0, 0.012, 5.0, 1.4),
            ("cab_roof", 0, 0.015, 5.3, 1.4),
            ("grille_cap", 0, 0.012, 5.2, 1.5),
            ("hood", 0, 0.014, 5.3, 1.5),
            ("chin", 0, 0.012, 5.4, 1.6),
            ("cod", 0, 0.024, 2.8, 1.3),
            ("abs1", 0, 0.01, 3.2, 1.6),
            ("abs2", 0, -0.01, 3.4, 1.6),
            ("abs3", 0, 0.01, 3.6, 1.6),
            ("yoke", 0, 0.012, 4.2, 1.2),
            ("crest", 0, 0.014, 5.4, 1.6),
            ("brow", 0, 0.008, 5.4, 1.7),
        ] {
            center.push((n.into(), axis, amount, delay, quick));
        }
        for (n, axis, amount, delay, quick) in center {
            add(&n, axis, amount, delay, quick);
        }
        // `buildStages`: cada parte pertence ao estagio do menor antepassado listado.
        let names: [&[&str]; 9] = [
            &["left_foot", "right_foot"],
            &["left_shin", "right_shin"],
            &["left_leg", "right_leg"],
            &["hips"],
            &["torso"],
            &["left_arm", "right_arm", "third_arm"],
            &["left_forearm", "right_forearm", "third_forearm"],
            &["left_fist", "right_fist", "third_fist"],
            &["head"],
        ];
        let mut stage_of: HashMap<Pt, usize> = HashMap::new();
        let mut stage_roots = Vec::new();
        for (st, list) in names.iter().enumerate() {
            let roots: Vec<Pt> = list.iter().filter_map(|n| s.find(n)).collect();
            for &r in &roots {
                stage_of.insert(r, st);
            }
            stage_roots.push(roots);
        }
        let mut stages = vec![Vec::new(); 9];
        for p in 1..s.names.len() {
            if p == s.nil {
                continue;
            }
            let mut q = p as i32;
            while q >= 0 {
                if let Some(&st) = stage_of.get(&(q as usize)) {
                    stages[st].push(p);
                    break;
                }
                q = s.parent[q as usize];
            }
        }
        GiantGipsy {
            hips,
            torso: g("torso"),
            head: g("head"),
            turbine: g("turbine"),
            arm: two(&|n| format!("{n}arm")),
            forearm: two(&|n| format!("{n}forearm")),
            fist: two(&|n| format!("{n}fist")),
            thumb: two(&|n| format!("{n}thumb")),
            finger,
            tip,
            toe: two(&|n| format!("{n}toe")),
            skirt: two(&|n| format!("{n}hip_skirt")),
            knee: two(&|n| format!("{n}knee")),
            calf: two(&|n| format!("{n}calf")),
            pauldron: two(&|n| format!("{n}pauldron")),
            p_front: two(&|n| format!("{n}pauldron_front")),
            p_back: two(&|n| format!("{n}pauldron_back")),
            louver,
            missile_door: two(&|n| format!("{n}missile_door")),
            back_cannon: two(&|n| format!("{n}back_cannon")),
            ion: two(&|n| format!("{n}ion_emitter")),
            launcher: two(&|n| format!("{n}shoulder_launcher")),
            drill: two(&|n| format!("{n}drill")),
            sting_plate: two(&|n| format!("{n}sting_plate")),
            sting_blade: two(&|n| format!("{n}sting_blade")),
            harpoon_head: g("harpoon_head"),
            third_fist: g("third_fist"),
            third_finger,
            third_tip,
            third_arm: g("third_arm"),
            plasma_barrel: g("plasma_barrel"),
            chain_sword: g("chain_sword"),
            sword,
            flap1: g("right_rocket_flap1"),
            flap2: g("right_rocket_flap2"),
            telescoping: s.has("right_fist_ram"),
            stages,
            stage_roots,
            legs,
            jank,
            detail,
            nil: s.nil,
        }
    }

    fn k(&self, g: &GiantIn) -> f32 {
        g.model_scale / self.detail / 16.0
    }

    fn hand(&self, s: &mut [P], side: usize, curl: f32, raw: f32) {
        let curl = curl.min(1.0);
        let mirror = if side == 0 { -1.0 } else { 1.0 };
        for k in 0..4 {
            let c = curl * (0.92 + 0.03 * k as f32) + (raw * 0.02 + k as f32 * 1.1).sin() * 0.012;
            rot(s, self.finger[side][k], c * 0.9, 0.0, 0.0);
            rot(s, self.tip[side][k], c * 0.8, 0.0, 0.0);
        }
        rot(s, self.thumb[side], curl * 0.4, 0.0, curl * 0.5 * mirror);
    }

    fn vents(&self, s: &mut [P], open: f32) {
        for i in 0..8 {
            rot(s, self.louver[i], open * (0.85 + (i % 4) as f32 * 0.05), 0.0, 0.0);
        }
    }

    /// Antes de qualquer pose: as pernas guardam a pose de descanso (`capture`).
    pub fn capture(&mut self, s: &[P]) {
        for l in &mut self.legs {
            l.capture(s);
        }
    }

    // ---- walkAndStand -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn walk_and_stand(&mut self, s: &mut [P], j: &mut JGiantIn, head_pitch: f32, head_yaw: f32) {
        let w = carriage(j.variant);
        let raw = j.raw;
        let k = self.k(&j.g);
        let partial = j.g.partial;
        let m = &mut j.m;
        let g = &j.g.gait;
        let dt = (raw - m.age).clamp(0.0, 8.0);
        let reset = m.fresh || raw < m.age;
        m.age = raw;
        m.dt = dt;
        let unit = k;
        let mv = g.moving();
        let run = g.run();
        let rest = 1.0 - mv;
        let tau = g.cycle(partial) * (PI * 2.0);
        let left_ahead = tau.cos();
        let over_left = (tau - 1.947_787_5).cos();
        let lowest = (2.0 * tau - 0.6).cos();
        let crouch = (0.75 * rest + mv * (1.45 + 1.3 * run)) * w.crouch;
        let bob = (0.42 + 0.5 * run) * mv * lowest * w.bob;
        let drift = (raw * 0.0135 + j.id as f32).sin() * rest;
        let drop = if reset { crouch } else { m.drop.to(crouch + bob, 0.55, 0.72, dt) };
        let sway = if reset { 0.0 } else { m.sway.to((over_left * (1.05 - 0.55 * run) * mv + drift * 0.32 - rest * 1.0) * w.sway, 0.3, 0.92, dt) };
        let thud_hips = gait::thud(g, raw, 1.5);
        off(s, self.hips, sway / unit, (drop + thud_hips * 0.34) / unit, 0.0);
        let hip_roll = (-over_left * 0.075 * mv - drift * 0.012 + rest * 0.04) * w.sway;
        let hip_yaw = (left_ahead * 0.15 * (1.0 + 0.35 * run) * mv + rest * 0.05) * w.swagger;
        let hip_pitch = (0.025 + 0.09 * run) * mv + thud_hips * 0.008;
        rot(s, self.hips, hip_pitch, hip_yaw, hip_roll);
        let accel = (g.acceleration() * 2.4).clamp(-0.12, 0.12);
        let torso_lean = if reset {
            0.0
        } else {
            m.lean.to((0.05 + 0.04 * mv) * w.lean * mv.max(0.35) + 0.2 * run * mv.max(0.35) - accel, 0.17, 0.8, dt)
        };
        let torso_yaw = if reset { 0.0 } else { m.torso_yaw.to(-hip_yaw * 1.35, 0.5, 0.85, dt) };
        let torso_roll = if reset { 0.0 } else { m.torso_roll.to(over_left * 0.05 * mv + drift * 0.018 - rest * 0.06, 0.38, 0.88, dt) };
        let thud_torso = gait::thud(g, raw, 3.0);
        rot(s, self.torso, torso_lean + thud_torso * 0.02, torso_yaw, torso_roll);
        let thud_head = gait::thud(g, raw, 5.0);
        let hunt = rest * pod_hunt(raw + j.id as f32 * 53.0);
        rot(
            s,
            self.head,
            -(hip_pitch + torso_lean) * 0.85 + thud_head * 0.03 + head_pitch.to_radians() * 0.55,
            -(hip_yaw + torso_yaw) * 0.92 + hunt + head_yaw.to_radians() * 0.75,
            -(hip_roll + torso_roll) * 0.9,
        );
        let swing = (0.26 * w.arm_swing + 0.34 * run) * mv;
        let thud_arm = gait::thud(g, raw, 4.5);
        let thud_fore = gait::thud(g, raw, 5.5);
        for sd in 0..2 {
            let side = if sd == 0 { 1.0 } else { -1.0 };
            let target = side * left_ahead * swing + drift * side * 0.012;
            let a = if reset { target } else { m.arm[sd].to(target, 0.42, 0.82, dt) };
            rot(s, self.arm[sd], a - 0.1 * run + thud_arm * 0.045 - w.guard * 0.35 * (1.0 - run), 0.0, -side * (0.13 * w.spread + 0.04 * run));
            let bend = 0.3 + w.guard + (-a).max(0.0) * 0.8 + 0.8 * run;
            let b = if reset { bend } else { m.elbow[sd].to(bend, 0.36, 0.85, dt) };
            rot(s, self.forearm[sd], -b + thud_fore * 0.07, 0.0, 0.0);
            rot(s, self.p_front[sd], a.min(0.0) * 0.35, 0.0, 0.0);
            rot(s, self.p_back[sd], a.max(0.0) * 0.35, 0.0, 0.0);
        }
        let exert = run.max(mv * 0.25);
        m.turbine += (0.22 + 0.5 * exert) * dt;
        if j.powered {
            s[self.turbine].rz += m.turbine;
        }
        let breath = 0.5 + 0.5 * (raw * 0.024).sin();
        let vents = 0.08 * breath * rest + exert * 0.55;
        for i in 0..8 {
            rot(s, self.louver[i], vents * (0.85 + (i % 4) as f32 * 0.05), 0.0, 0.0);
        }
        let check = servo_check(raw + j.id as f32 * 37.0) * rest;
        self.hand(s, 0, 0.3 + 0.45 * run + check.max(0.0), raw);
        self.hand(s, 1, 0.3 + 0.45 * run + (-check).max(0.0), raw);
        m.fresh = false;
        m.seize = approach(m.seize, if j.seized { 1.0 } else { 0.0 }, dt * 0.16);
        self.struck(s, &j.g, raw, unit, j.pace);
    }

    fn seized(&self, s: &mut [P], amount: f32, raw: f32, unit: f32, armless: bool) {
        let held = if armless { 1 } else { 0 };
        let free = 1 - held;
        let m = if held == 1 { 1.0 } else { -1.0 };
        let wrench = (raw * 0.34).sin() * amount;
        let hammer = (raw * 0.9).sin() * amount;
        off(s, self.hips, wrench * 0.5 / unit, 2.4 * amount / unit, -1.8 * amount / unit);
        rot(s, self.torso, 0.15 * amount, m * (-0.3 * amount + wrench * 0.1), m * wrench * 0.05);
        rot(s, self.head, -0.1 * amount, m * 0.22 * amount, 0.0);
        rot(s, self.arm[held], -1.55 * amount + wrench * 0.16, m * -0.2 * amount, m * 0.1 * amount);
        rot(s, self.forearm[held], -0.25 * amount + wrench * 0.1, 0.0, 0.0);
        self.hand(s, held, 0.2 * amount, raw);
        rot(s, self.arm[free], -1.15 * amount + hammer * 0.22, m * 0.5 * amount, 0.0);
        rot(s, self.forearm[free], -1.15 * amount - hammer * 0.3, 0.0, 0.0);
        self.hand(s, free, 0.8 * amount, raw);
        self.vents(s, 0.6 * amount);
    }

    fn struck(&self, s: &mut [P], g: &GiantIn, raw: f32, unit: f32, pace: f32) {
        let a = g.struck_since(raw) / pace;
        if !(0.0..=22.0).contains(&a) {
            return;
        }
        let p = g.struck_power;
        let side = g.struck_side();
        let top = kick(a, 0.0, 12.0) * p;
        let mid = kick(a, 0.8, 18.0) * p;
        let low = kick(a, 2.0, 20.0) * p;
        off(s, self.hips, side * low * 0.5 / unit, low * 1.7 / unit, low * 1.8 / unit);
        rot(s, self.hips, -low * 0.04, 0.0, side * low * 0.02);
        rot(s, self.torso, -mid * 0.2, side * mid * 0.1, side * mid * 0.04);
        rot(s, self.head, top * 0.1, -side * top * 0.14, 0.0);
        for sd in 0..2 {
            let out = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], -mid * 0.16, 0.0, out * mid * 0.22);
            rot(s, self.forearm[sd], -mid * 0.25, 0.0, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, out * top * 0.06);
        }
    }

    // ---- playAction -------------------------------------------------------------------------

    /// `playAction` gigante. Devolve false quando a acao fica com a pose normal (tropeco).
    #[allow(clippy::too_many_arguments)]
    pub fn play_action(&self, s: &mut [P], j: &mut JGiantIn, v: &Variant, action: i32, t: f32, impact: i32, duration: i32, aim: f32, dodge: i32) -> bool {
        let k = self.k(&j.g);
        let pace = j.pace;
        let body = j.body_in_reach;
        let m = &mut j.m;
        m.hit_age = -1.0;
        match action {
            jaeger::PUNCH_RIGHT => self.punch(s, m, stopped(t, impact, 1.2, body), impact, duration, 1, aim, k, pace),
            jaeger::PUNCH_LEFT => self.punch(s, m, stopped(t, impact, 1.2, body), impact, duration, 0, aim, k, pace),
            jaeger::UPPERCUT => self.uppercut(s, m, stopped(t, impact, 2.0, body), impact, duration, k, pace),
            jaeger::SLAM => self.slam(s, m, stopped(t, impact, 2.4, true), impact, duration, k, pace),
            // O port numera a esquiva com frente e tras trocados (1 frente, 0 tras).
            jaeger::DASH => self.dash(s, m, t, duration, k, pace, java_way(dodge)),
            jaeger::HORN => self.horn(s, m, t, impact, duration, k, pace),
            jaeger::WEAPON => match v.weapon {
                Weapon::PlasmaCannon => self.plasma(s, m, t, impact, duration, aim, k, pace),
                Weapon::MissileSalvo => self.missiles(s, m, t, impact, duration, aim, k, pace),
                Weapon::PlasmaRepeater => self.repeater(s, m, t, impact, duration, aim, k, pace),
                Weapon::ArcCannon => self.mortars(s, m, t, impact, duration, aim, k, pace),
                Weapon::Harpoon => self.harpoon(s, m, t, impact, duration, aim, k, pace),
                Weapon::Incinerator => self.incinerator(s, m, t, impact, duration, aim, k, pace),
            },
            jaeger::SPECIAL | jaeger::SPECIAL_ALT => match jaeger::special_for(v, action) {
                Special::ElbowRocket => self.rocket(s, m, stopped(t, impact, 2.4, body), impact, duration, aim, k, pace),
                Special::ChainSword => self.sword(s, m, stopped(t, impact, 1.6, body), impact, duration, k, pace),
                Special::StingBlades => self.sting_blades(s, m, t, impact, duration, aim, k, pace),
                Special::Thundercloud => self.thundercloud(s, m, t, impact, duration, k, pace),
                Special::TeslaFist => self.tesla(s, m, stopped(t, impact, 2.4, body), impact, duration, aim, k, pace),
                Special::IonCannon => self.ion(s, m, t, impact, duration, aim, k, pace),
                Special::DrillFist => self.drill_fist(s, m, stopped(t, impact, 1.4, body), impact, duration, aim, k, pace),
            },
            _ => return false,
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn dash(&self, s: &mut [P], m: &mut JMotion, t: f32, duration: i32, k: f32, pace: f32, way: i32) {
        let dur = duration as f32;
        let end = dur - 4.0;
        let lean = envelope(t, 0.0, 2.5, end, dur);
        let lag = envelope(t, 0.8, 4.0, end, dur);
        let brake = kick(t, end, 11.0);
        if way != 0 {
            self.dodge(s, m, t, end, lean, lag, brake, k, pace, way);
            return;
        }
        off(s, self.hips, 0.0, (lean * 2.2 + brake * 3.4) / k, (-lean * 1.8 + brake * 1.2) / k);
        rot(s, self.hips, lean * 0.1 - brake * 0.06, 0.0, 0.0);
        rot(s, self.torso, lag * 0.5 + brake * 0.3, 0.0, 0.0);
        rot(s, self.head, -lag * 0.46 - brake * 0.2, 0.0, 0.0);
        for sd in 0..2 {
            let side = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], lag * 0.9 - brake * 0.6, 0.0, side * lag * 0.3);
            rot(s, self.forearm[sd], lag * -0.55 - brake * 0.5, 0.0, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, side * brake * 0.05);
            self.hand(s, sd, 0.7 * lean, t);
        }
        self.vents(s, lean);
        landed(m, t, end, 0.8, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn dodge(&self, s: &mut [P], m: &mut JMotion, t: f32, end: f32, lean: f32, lag: f32, brake: f32, k: f32, pace: f32, way: i32) {
        if way == 1 {
            off(s, self.hips, 0.0, (lean * 2.4 + brake * 3.0) / k, (lean * 1.8 - brake * 0.8) / k);
            rot(s, self.hips, -lean * 0.06 + brake * 0.04, 0.0, 0.0);
            rot(s, self.torso, -lag * 0.3 + brake * 0.2, 0.0, 0.0);
            rot(s, self.head, lag * 0.25 - brake * 0.1, 0.0, 0.0);
        } else {
            let sg = if way == 2 { 1.0 } else { -1.0 };
            off(s, self.hips, sg * lean * 2.0 / k, (lean * 2.6 + brake * 3.0) / k, 0.0);
            rot(s, self.hips, 0.0, 0.0, -sg * lean * 0.05);
            rot(s, self.torso, lag * 0.08, sg * lag * 0.12, sg * (lag * 0.3 - brake * 0.08));
            rot(s, self.head, 0.0, 0.0, -sg * lag * 0.22);
        }
        for i in 0..2 {
            let side = if i == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[i], -lag * 0.75, 0.0, side * lag * 0.25);
            rot(s, self.forearm[i], -lag * 0.85, 0.0, 0.0);
            rot(s, self.pauldron[i], 0.0, 0.0, side * brake * 0.05);
            self.hand(s, i, 0.8 * lean, t);
        }
        self.vents(s, lean);
        landed(m, t, end, 0.8, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn horn(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, k: f32, pace: f32) {
        let imp = impact as f32;
        let dur = duration as f32;
        let dip = envelope(t, 0.0, 2.5, 3.5, imp);
        let cry = envelope(t, imp - 1.0, imp + 1.5, dur - 12.0, dur);
        let hum = (t * 3.1).sin() * cry;
        off(s, self.hips, 0.0, (dip * 3.0 + cry * 0.5) / k, (dip * 0.6 + cry * 1.2) / k);
        rot(s, self.hips, dip * 0.05 - cry * 0.05, 0.0, 0.0);
        rot(s, self.torso, dip * 0.2 - cry * 0.26 + hum * 0.005, 0.0, hum * 0.003);
        rot(s, self.head, dip * 0.24 - cry * 0.52 + hum * 0.006, 0.0, 0.0);
        for sd in 0..2 {
            let side = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], dip * -0.2 + cry * 0.45, 0.0, side * cry * 0.6);
            rot(s, self.forearm[sd], dip * -0.5 - cry * 0.35, 0.0, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, -side * cry * 0.14);
            self.hand(s, sd, (dip * 0.5).max(cry), t);
        }
        self.vents(s, cry);
        landed(m, t, imp, 1.1, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn punch(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, sd: usize, aim: f32, k: f32, pace: f32) {
        let o = 1 - sd;
        let side = if sd == 1 { 1.0 } else { -1.0 };
        let imp = impact as f32;
        let dur = duration as f32;
        let release = imp - 5.0;
        let pull = coil(t, release, imp);
        let blow = drive(t, release, imp, dur, 0.06);
        let wrist = drive(t - 0.8, release, imp, dur, 0.09);
        let core = drive(t + 1.5, release, imp, dur, 0.1);
        let hip = drive(t + 2.8, release, imp, dur, 0.06);
        let legs = drive(t + 4.0, release, imp, dur, 0.0);
        off(s, self.hips, 0.0, (pull * 1.5 + legs * 1.4) / k, (pull * 1.3 - legs * 4.2) / k);
        rot(s, self.hips, -pull * 0.03 + hip * 0.07, side * (pull * 0.16 - hip * 0.26), 0.0);
        rot(s, self.torso, -pull * 0.07 + core * 0.2, side * (pull * 0.46 - core * 0.66), side * (core - pull) * 0.03);
        rot(s, self.arm[sd], pull * 0.7 + blow * (-1.62 + aim * 0.8), -side * blow * 0.2, side * pull * 0.14);
        rot(s, self.forearm[sd], -pull * 1.5 + blow * 0.16, 0.0, 0.0);
        rot(s, self.fist[sd], pull * 0.22 - wrist * 0.2, 0.0, 0.0);
        rot(s, self.arm[o], -pull * 0.55 + core * 0.5, 0.0, 0.0);
        rot(s, self.forearm[o], -pull * 1.35 - core * 1.25, 0.0, 0.0);
        rot(s, self.pauldron[sd], 0.0, 0.0, -side * pull * 0.1 + side * blow * 0.04);
        rot(s, self.head, 0.0, side * (core * 0.66 + hip * 0.26 - pull * 0.62) * 0.9, 0.0);
        let clench = pull.max(blow).min(1.0);
        self.hand(s, sd, clench * 0.7, t);
        self.hand(s, o, clench * 0.35, t);
        self.vents(s, kick(t, imp, 8.0) * 0.5 + pull * 0.08);
        landed(m, t, imp, 1.0, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn uppercut(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, k: f32, pace: f32) {
        let imp = impact as f32;
        let dur = duration as f32;
        let release = imp - 5.0;
        let pull = coil(t, release, imp);
        let legs = drive(t + 3.5, release, imp, dur, 0.0);
        let core = drive(t + 2.0, release, imp, dur, 0.07);
        let blow = drive(t, release, imp, dur, 0.05);
        off(s, self.hips, 0.0, (pull * 3.6 - legs * 1.4) / k, (pull * 0.9 - legs * 1.7) / k);
        rot(s, self.hips, pull * 0.05 - legs * 0.05, pull * 0.14 - core * 0.2, 0.0);
        rot(s, self.torso, pull * 0.28 - core * 0.34, pull * 0.44 - core * 0.46, 0.0);
        rot(s, self.arm[1], pull * 0.75 - blow * 2.7, 0.0, pull * 0.1);
        rot(s, self.forearm[1], -pull * 1.9 - blow * 0.5, 0.0, 0.0);
        rot(s, self.arm[0], -pull * 0.5 + core * 0.5, 0.0, core * 0.2);
        rot(s, self.forearm[0], -pull * 1.3 - core * 0.6, 0.0, 0.0);
        rot(s, self.head, -pull * 0.2 - core * 0.14, -pull * 0.36 + core * 0.36, 0.0);
        self.hand(s, 1, pull.max(blow).min(1.0) * 0.7, t);
        self.hand(s, 0, 0.3, t);
        self.vents(s, kick(t, imp, 8.0).max(blow.min(1.0) * 0.5));
        landed(m, t, imp, 1.3, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn slam(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, k: f32, pace: f32) {
        let base = jaeger::base_timing(jaeger::SLAM).1 as f32;
        let imp = impact as f32;
        let dur = duration as f32;
        let lock_at = imp - (base - 34.0);
        let release = imp - (base - 44.0);
        let raise = coil(t, release, imp);
        let raise_l = if t < release { raise.min(ease((t - 7.0) / (lock_at - 9.0))) } else { raise };
        let join = if t < imp + 4.0 { ease((t - (lock_at - 8.0)) / 8.0) } else { 1.0 - ease((t - imp - 4.0) / 10.0) };
        let lock = kick(t, lock_at, 6.0);
        let strain = if t > lock_at && t < release { (t * 2.6).sin() * 0.012 } else { 0.0 };
        let down = drive(t, release, imp, dur, 0.07);
        let body = drive(t + 1.5, release, imp, dur, 0.06);
        off(s, self.hips, 0.0, (-raise * 0.5 + body * 4.6 + lock * 0.5) / k, (raise * 0.5 - body * 1.2) / k);
        rot(s, self.hips, body * 0.1, 0.0, 0.0);
        rot(s, self.torso, raise * -0.3 + body * 0.66 + lock * 0.04, 0.0, 0.0);
        rot(s, self.head, raise * -0.16 + body * -0.42 + lock * 0.05, 0.0, 0.0);
        for sd in 0..2 {
            let out = if sd == 1 { 1.0 } else { -1.0 };
            let r = if sd == 1 { raise } else { raise_l };
            let lift = r * -2.95 + down * -0.95;
            let inn = (0.12 * r + 0.38 * join) * lift.cos();
            rot(s, self.arm[sd], lift + lock * 0.06 + strain, 0.0, -out * inn);
            rot(s, self.forearm[sd], r * -0.3 + down * 0.2 - join * 0.25, 0.0, 0.0);
            self.hand(s, sd, (0.7 * r.max(down).min(1.0)).max(join), t);
            rot(s, self.pauldron[sd], 0.0, 0.0, out * 0.08 * lock);
        }
        self.vents(s, if t >= imp { envelope(t, imp, imp + 2.0, imp + 10.0, imp + 22.0) } else { (raise * 0.15).max(lock * 0.6) });
        landed(m, t, lock_at, 0.7, pace);
        landed(m, t, imp, 2.4, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn plasma(&self, s: &mut [P], m: &mut JMotion, t: f32, fire: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let f = fire as f32;
        let dur = duration as f32;
        let set = envelope(t, 0.0, 4.0f32.max(7.0f32.min(f * 0.35)), dur - 8.0, dur);
        let kk = kick(t, f, 6.0);
        let settle = if t >= f { (-(t - f) / 7.0).exp() } else { 0.0 };
        let fold = ease((t - 3.0) / 4.0) * set;
        let barrel = ease((t - 6.0) / 4.0) * set;
        let charge = ease((t - 6.0) / (f - 6.0).max(1.0)) * set;
        off(s, self.hips, 0.0, (set * 1.9 + settle * 0.9) / k, (settle * 1.7 - set * 0.5) / k);
        rot(s, self.torso, set * 0.05 - settle * 0.14, set * -0.24, 0.0);
        rot(s, self.arm[1], set * (-1.57 + aim) - settle * 0.28, set * 0.12, 0.0);
        rot(s, self.forearm[1], set * 0.2, 0.0, 0.0);
        rot(s, self.arm[0], set * (-1.2 + aim * 0.8) - settle * 0.1, set * 0.55, 0.0);
        rot(s, self.forearm[0], set * -0.9, 0.0, 0.0);
        rot(s, self.head, set * -0.04, set * 0.22, 0.0);
        rot(s, self.fist[1], fold * 1.45, 0.0, 0.0);
        off(s, self.fist[1], 0.0, -fold * 3.0, fold * 4.0);
        self.hand(s, 1, fold * 0.7, t);
        self.hand(s, 0, set * 0.5, t);
        off(s, self.plasma_barrel, 0.0, barrel * 15.0 - kk * 3.0, 0.0);
        self.vents(s, kk.max(charge * 0.5));
        rot(s, self.arm[1], (t * 2.3).sin() * 0.006 * charge * if t < f { 1.0 } else { 0.0 }, 0.0, 0.0);
        landed(m, t, f, 1.5, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn rocket(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let imp = impact as f32;
        let dur = duration as f32;
        let release = imp - 5.0;
        let pull = coil(t, release, imp);
        let thrust = drive(t, release, imp, dur, 0.13);
        let core = drive(t + 1.5, release, imp, dur, 0.14);
        let legs = drive(t + 3.0, release, imp, dur, 0.05);
        off(s, self.hips, 0.0, (pull * 2.2 + legs * 1.9) / k, (pull * 1.8 - legs * 3.9) / k);
        rot(s, self.hips, -pull * 0.04 + legs * 0.12, pull * 0.2 - core * 0.3, 0.0);
        rot(s, self.torso, -pull * 0.13 + core * 0.34, pull * 0.58 - core * 0.74, 0.0);
        rot(s, self.arm[1], pull * 0.98 + thrust * (-1.68 + aim * 0.8), -thrust * 0.16, pull * 0.26);
        rot(s, self.forearm[1], pull * -1.85 + thrust * 0.16, 0.0, 0.0);
        rot(s, self.arm[0], -pull * 0.5 + core * 0.65, 0.0, -core * 0.2);
        rot(s, self.forearm[0], -pull * 1.3 - core * 0.5, 0.0, 0.0);
        rot(s, self.head, 0.0, core * 0.9 - pull * 0.7, 0.0);
        self.hand(s, 1, pull.max(thrust).min(1.0) * 0.7, t);
        self.hand(s, 0, 0.4, t);
        let ignite = release - 1.0;
        let flaps = if t >= ignite { envelope(t, ignite, ignite + 1.0, imp + 4.0, imp + 12.0) } else { 0.0 };
        rot(s, self.flap1, 1.25 * flaps, 0.0, 0.0);
        rot(s, self.flap2, -1.25 * flaps, 0.0, 0.0);
        rot(s, self.pauldron[1], 0.0, 0.0, -0.09 * kick(t, ignite, 4.0));
        self.vents(s, thrust.min(1.0));
        landed(m, t, imp, 2.0, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn sword(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, k: f32, pace: f32) {
        let imp = impact as f32;
        let dur = duration as f32;
        let release = imp - 5.0;
        let pull = coil(t, release, imp);
        let cut = drive(t, release, imp, dur, 0.07);
        let core = drive(t + 1.8, release, imp, dur, 0.08);
        let hip = drive(t + 3.0, release, imp, dur, 0.05);
        off(s, self.hips, 0.0, (pull * 1.7 + hip * 1.3) / k, (pull * 1.1 - hip * 2.3) / k);
        rot(s, self.hips, 0.0, 0.2 * pull - 0.3 * hip, 0.0);
        rot(s, self.torso, -pull * 0.05 + core * 0.12, 0.62 * pull - 0.98 * core, 0.0);
        rot(s, self.arm[1], -1.4 * pull - 1.5 * cut, 0.0, 1.1 * pull - 0.45 * cut);
        rot(s, self.forearm[1], -0.5 * pull + cut * 0.2, 0.0, 0.0);
        rot(s, self.arm[0], -0.4 * pull + 0.3 * core, 0.0, 0.3 * core);
        rot(s, self.forearm[0], -1.2 * pull, 0.0, 0.0);
        rot(s, self.head, 0.0, -0.7 * pull + 1.1 * core, 0.0);
        s[self.chain_sword].visible = true;
        let out = if t < imp - 2.0 {
            smooth01(t / (imp - 2.0).max(1.0))
        } else if t < dur - 6.0 {
            1.0
        } else {
            1.0 - smooth01((t - (dur - 6.0)) / 6.0)
        };
        let locked = if t < imp - 3.0 {
            0.0
        } else if t < imp {
            smooth01((t - (imp - 3.0)) / 3.0)
        } else {
            out
        };
        let n_seg = self.sword.len() as f32;
        for (i, &seg) in self.sword.iter().enumerate() {
            let n = (out * (n_seg + 1.0) - i as f32).clamp(0.0, 1.0);
            off(s, seg, 0.0, -7.0 * (1.0 - n), 0.0);
            let whip = (1.0 - locked) * n;
            rot(s, seg, (t * 1.1 - i as f32 * 0.9).sin() * 0.3 * whip, 0.0, (t * 0.8 - i as f32 * 0.7).sin() * 0.12 * whip);
        }
        self.hand(s, 1, 0.7, t);
        self.hand(s, 0, 0.35, t);
        landed(m, t, imp, 1.5, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn missiles(&self, s: &mut [P], m: &mut JMotion, t: f32, fire: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let f = fire as f32;
        let set = readied(t, fire, duration, 7.0);
        let doors = ease((t - 3.0) / 4.0) * set;
        let lock = kick(t, 7.0, 4.0) * set;
        let mut shove = 0.0;
        for i in 0..6 {
            shove += kick(t, f + 3.0 * i as f32, 4.0);
        }
        let shove: f32 = f32::min(shove, 1.6);
        off(s, self.hips, 0.0, (set * 1.6 + shove * 0.4) / k, (set * 0.4 + shove * 0.6) / k);
        rot(s, self.hips, -set * 0.04, 0.0, 0.0);
        rot(s, self.torso, -set * 0.2 - shove * 0.05, 0.0, 0.0);
        rot(s, self.head, set * (0.17 + aim * 0.3) + shove * 0.03, 0.0, 0.0);
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.missile_door[sd], 0.0, r * (1.35 * doors + lock * 0.08), 0.0);
            rot(s, self.arm[sd], set * 0.4 - shove * 0.04, 0.0, r * set * 0.42);
            rot(s, self.forearm[sd], -set * 0.55, 0.0, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, -r * shove * 0.03);
            self.hand(s, sd, set * 0.8, t);
        }
        self.vents(s, (shove * 0.6).max(set * 0.2));
        for i in (0..6).step_by(2) {
            landed(m, t, f + 3.0 * i as f32, 0.9, pace);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn repeater(&self, s: &mut [P], m: &mut JMotion, t: f32, fire: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let f = fire as f32;
        let set = readied(t, fire, duration, 6.0);
        let open = ease((t - 2.0) / 2.0) * set;
        let shot_r = kick(t, f, 4.0) + kick(t, f + 4.0, 4.0);
        let shot_l = kick(t, f + 2.0, 4.0);
        let shove = shot_r + shot_l;
        off(s, self.hips, 0.0, (set * 1.3 + shove * 0.2) / k, (set * 0.3 + shove * 0.45) / k);
        rot(s, self.torso, set * 0.04 - shove * 0.04, 0.0, (shot_l - shot_r) * 0.01);
        rot(s, self.head, -set * 0.03, 0.0, 0.0);
        rot(s, self.arm[1], set * (-1.57 + aim) - shot_r * 0.16, set * 0.1, 0.0);
        rot(s, self.arm[0], set * (-1.57 + aim) - shot_l * 0.13, -set * 0.1, 0.0);
        rot(s, self.forearm[1], set * 0.05 - shot_r * 0.14, 0.0, 0.0);
        rot(s, self.forearm[0], set * 0.05 - shot_l * 0.12, 0.0, 0.0);
        self.hand(s, 1, -0.95 * open, t);
        self.hand(s, 0, -0.95 * open, t);
        self.vents(s, shove * 0.4);
        landed(m, t, f, 0.6, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn mortars(&self, s: &mut [P], m: &mut JMotion, t: f32, fire: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let f = fire as f32;
        let set = readied(t, fire, duration, 9.0);
        let swing = ease((t - 1.5) / 7.0) * set;
        let lock = kick(t, 8.5, 4.0) * set;
        let shot_r = kick(t, f, 7.0);
        let shot_l = kick(t, f + 3.0, 7.0);
        let shot = shot_r.max(shot_l);
        let settle = settled(t, f, 6.0) + 0.6 * settled(t, f + 3.0, 6.0);
        for &c in &self.back_cannon {
            rot(s, c, swing * (2.3 + aim * 0.5) - lock * 0.06, 0.0, 0.0);
        }
        rot(s, self.back_cannon[1], -shot_r * 0.3, 0.0, 0.0);
        rot(s, self.back_cannon[0], -shot_l * 0.3, 0.0, 0.0);
        off(s, self.hips, 0.0, (set * 2.4 + shot * 0.6) / k, (set * 0.4 + settle * 1.6) / k);
        rot(s, self.hips, set * 0.05, 0.0, 0.0);
        rot(s, self.torso, set * 0.16 - settle * 0.14, 0.0, 0.0);
        rot(s, self.head, set * (-0.14 + aim * 0.3) + settle * 0.06, 0.0, 0.0);
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], -set * 0.35 + settle * 0.1, 0.0, r * set * 0.18);
            rot(s, self.forearm[sd], -set * 0.7, 0.0, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, -r * lock * 0.05);
            self.hand(s, sd, set * 0.7, t);
        }
        self.vents(s, shot.max(swing * 0.15));
        landed(m, t, f, 1.4, pace);
        landed(m, t, f + 3.0, 1.4, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn harpoon(&self, s: &mut [P], m: &mut JMotion, t: f32, fire: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let f = fire as f32;
        let dur = duration as f32;
        let set = readied(t, fire, duration, 8.0);
        let shot = kick(t, f, 6.0);
        let settle = settled(t, f, 5.0);
        let reel = if t >= f + 2.0 { envelope(t, f + 2.0, f + 5.0, dur - 5.0, dur) } else { 0.0 };
        let haul = ((t - f) * 0.9).sin() * reel;
        off(s, self.hips, 0.0, (set * 1.8 + shot * 0.5) / k, (set * 0.3 + settle * 1.4 + reel * 0.9) / k);
        rot(s, self.torso, -settle * 0.12 - reel * 0.12, set * 0.24, 0.0);
        rot(s, self.head, set * aim * 0.4 + settle * 0.05, -set * 0.2, 0.0);
        rot(s, self.arm[1], set * -0.45, 0.0, set * 0.3);
        rot(s, self.arm[0], set * -0.3 - reel * (0.75 + haul * 0.1), reel * 0.3, -set * 0.2);
        rot(s, self.forearm[0], -reel * (0.8 + haul * 0.25), 0.0, 0.0);
        self.hand(s, 0, (set * 0.4).max(reel), t);
        self.hand(s, 1, set * 0.5, t);
        rot(s, self.launcher[1], set * aim * 0.6 - shot * 0.3, 0.0, 0.0);
        s[self.harpoon_head].visible = t < f || t >= dur - 3.0;
        self.vents(s, shot);
        landed(m, t, f, 1.3, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn incinerator(&self, s: &mut [P], m: &mut JMotion, t: f32, fire: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let f = fire as f32;
        let dur = duration as f32;
        let set = readied(t, fire, duration, 9.0);
        let burn = if t >= f { envelope(t, f, f + 3.0, dur - 6.0, dur - 2.0) } else { 0.0 };
        let light = kick(t, f, 6.0);
        let rumble = (t * 5.1).sin() * burn;
        let sway = (t * 3.7 + 1.0).sin() * burn;
        off(s, self.hips, sway * 0.06 / k, (set * 2.2 + light * 0.5 + rumble * 0.06) / k, (set * 0.4 + light * 0.9 + burn * 0.5) / k);
        rot(s, self.torso, set * 0.26 - light * 0.08 + rumble * 0.008, 0.0, sway * 0.006);
        rot(s, self.head, set * (-0.14 + aim * 0.5) + rumble * 0.006, 0.0, 0.0);
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], set * -0.4, 0.0, r * set * 0.38);
            rot(s, self.forearm[sd], set * -0.8 + rumble * 0.01, 0.0, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, r * (rumble * 0.012 + light * 0.05));
            self.hand(s, sd, set, t);
        }
        let spun = if t < 20.0 { t * t * 0.02 } else { 8.0 + (t - 20.0) * 0.9 };
        s[self.turbine].rz += spun * set;
        self.vents(s, set);
        landed(m, t, f, 1.0, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn sting_blades(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let aim = aim.clamp(-0.3, 0.45);
        let dur = duration as f32;
        let imp = impact as f32;
        let plates = envelope(t, 0.0, 3.0, dur - 4.0, dur);
        let blades = envelope(t, 3.0, 7.0, dur - 6.0, dur - 2.0);
        let clank = kick(t, 3.0, 4.0) + kick(t, 7.0, 4.0);
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.sting_blade[sd], blades * PI, 0.0, 0.0);
            rot(s, self.sting_plate[sd], 0.0, 0.0, r * 0.55 * plates);
            rot(s, self.arm[sd], -0.5 * plates, 0.0, r * 0.05 * plates);
            rot(s, self.forearm[sd], -0.9 * plates + clank * 0.03, 0.0, 0.0);
            self.hand(s, sd, 0.8 * plates, t);
        }
        off(s, self.hips, 0.0, plates * 1.4 / k, 0.0);
        rot(s, self.torso, plates * 0.1, 0.0, 0.0);
        rot(s, self.head, -plates * 0.08 + clank * 0.02, 0.0, 0.0);
        let every = 5.0;
        let cross_at = imp + 28.0;
        let give_way = 1.0 - coil(t - (cross_at - 10.0), 6.0, 10.0);
        for i in 0..5 {
            self.stab(s, t, imp + every * i as f32, if i % 2 == 0 { 1 } else { 0 }, aim, k, give_way);
            landed(m, t, imp + every * i as f32, 0.8, pace);
        }
        self.cross_cut(s, t, cross_at, aim, k);
        landed(m, t, imp + 28.0, 1.6, pace);
        self.vents(s, clank * 0.3);
    }

    fn cross_cut(&self, s: &mut [P], t: f32, at: f32, aim: f32, k: f32) {
        let local = t - (at - 10.0);
        let pull = coil(local, 6.0, 10.0);
        let cut = drive(local, 6.0, 10.0, 22.0, 0.1);
        if pull <= 0.0 && cut <= 0.0 {
            return;
        }
        off(s, self.hips, 0.0, (pull * 0.6 + cut * 1.8) / k, (pull * 0.8 - cut * 1.8) / k);
        rot(s, self.torso, -pull * 0.12 + cut * 0.22, 0.0, 0.0);
        rot(s, self.head, pull * 0.06 - cut * 0.12, 0.0, 0.0);
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], pull * (-1.25 + aim * 0.3) + cut * (-0.45 + aim * 0.4), r * (pull * 0.6 - cut * 0.9), r * (pull * -0.2 + cut * 0.45));
            rot(s, self.forearm[sd], -pull * 0.7 + cut * 0.25, 0.0, 0.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stab(&self, s: &mut [P], t: f32, at: f32, sd: usize, aim: f32, k: f32, weight: f32) {
        let local = t - (at - 6.0);
        let pull = coil(local, 4.0, 6.0) * weight;
        let dr = drive(local, 4.0, 6.0, 11.0, 0.06) * weight;
        if pull <= 0.0 && dr <= 0.0 {
            return;
        }
        let r = if sd == 1 { 1.0 } else { -1.0 };
        let core = drive(local + 1.0, 4.0, 6.0, 11.0, 0.08);
        off(s, self.hips, 0.0, (pull * 0.4 + dr * 0.6) / k, (pull * 0.5 - core * 1.6) / k);
        rot(s, self.hips, 0.0, r * (pull * 0.08 - core * 0.14), 0.0);
        rot(s, self.torso, dr * 0.08, r * (pull * 0.24 - core * 0.4), 0.0);
        rot(s, self.arm[sd], pull * 0.4 + dr * (-0.95 + aim * 0.5), -r * dr * 0.1, 0.0);
        rot(s, self.forearm[sd], -pull * 0.6 + dr * 0.85, 0.0, 0.0);
        rot(s, self.head, 0.0, -r * (pull * 0.32 - core * 0.54) * 0.9, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn thundercloud(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, k: f32, pace: f32) {
        let imp = impact as f32;
        let dur = duration as f32;
        let a = 7.0f32.max(imp - 15.0);
        let b = a + 10.0;
        let c = dur - 10.0;
        let d = dur - 3.0;
        let arms = envelope(t, 0.0, 6.0, dur - 6.0, dur);
        let split = envelope(t, 5.0, 7.0, dur - 6.0, dur - 3.0);
        let wind = envelope(t, 0.0, a - 1.0, a, a + 3.0);
        let speed = if t <= a || t >= d {
            0.0
        } else if t < b {
            (t - a) / (b - a)
        } else if t < c {
            1.0
        } else {
            1.0 - (t - c) / (d - c)
        };
        let mut chatter = 0.0;
        let mut hit = imp;
        while hit <= dur - 12.0 {
            chatter += kick(t, hit, 3.0);
            landed(m, t, hit, 0.5, pace);
            hit += 5.0;
        }
        let last = kick(t, dur - 8.0, 6.0);
        landed(m, t, dur - 8.0, 1.4, pace);
        off(s, self.hips, 0.0, arms * 2.0 / k, 0.0);
        rot(s, self.hips, 0.0, -wind * 0.12, 0.0);
        rot(s, self.torso, arms * 0.06, -wind * 0.5 + cloud_turn(t, a, b, c, d) + kick(t, d, 4.0) * 0.08, 0.0);
        chatter += last;
        rot(s, self.head, chatter * 0.02, 0.0, 0.0);
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], -0.2 * arms - speed * 0.1, 0.0, r * (1.45 * arms + speed * 0.14 + last * 0.25));
            rot(s, self.forearm[sd], -0.2 * arms + speed * 0.15 + chatter * 0.03, 0.0, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, -r * chatter * 0.04);
        }
        rot(s, self.third_arm, -1.2 * arms, 0.0, 0.0);
        self.saws(s, split, t);
        self.vents(s, arms);
    }

    fn saws(&self, s: &mut [P], spin: f32, t: f32) {
        for sd in 0..2 {
            for f in 0..4 {
                rot(s, self.finger[sd][f], -2.0 * spin, 0.0, 0.0);
                rot(s, self.tip[sd][f], -0.45 * spin, 0.0, 0.0);
            }
        }
        for f in 0..4 {
            rot(s, self.third_finger[f], -2.0 * spin, 0.0, 0.0);
            rot(s, self.third_tip[f], -0.45 * spin, 0.0, 0.0);
        }
        let a = t * 1.7 * spin;
        s[self.fist[1]].ry += a;
        s[self.fist[0]].ry -= a;
        s[self.third_fist].ry += a * 1.1;
    }

    #[allow(clippy::too_many_arguments)]
    fn tesla(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        self.punch(s, m, t, impact, duration, 1, aim, k, pace);
        let imp = impact as f32;
        let dur = duration as f32;
        let charge = if t < imp - 5.0 {
            ease((t - 4.0) / (imp - 9.0).max(1.0))
        } else if t < imp {
            1.0
        } else {
            0.0
        };
        let buzz = (t * 6.3).sin() * charge;
        off(s, self.hips, 0.0, charge * 0.8 / k, 0.0);
        rot(s, self.forearm[1], buzz * 0.012, 0.0, buzz * 0.008);
        rot(s, self.fist[1], buzz * 0.02, 0.0, 0.0);
        let ram = envelope(t, imp - 1.0, imp, imp + 6.0, dur - 4.0);
        if self.telescoping {
            off(s, self.fist[1], 0.0, ram * 4.0 * self.detail, 0.0);
        }
        rot(s, self.pauldron[1], 0.0, 0.0, kick(t, imp, 5.0) * 0.08);
        self.vents(s, envelope(t, imp, imp + 1.0, imp + 8.0, imp + 14.0).max(charge * 0.3));
        landed(m, t, imp, 1.8, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn ion(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let imp = impact as f32;
        let dur = duration as f32;
        let set = envelope(t, 0.0, 8.0, dur - 6.0, dur);
        let emit = envelope(t, 7.0, 10.0, dur - 6.0, dur - 2.0);
        let lock = kick(t, 10.0, 4.0);
        let charge = if t < imp { ease((t - 10.0) / (imp - 10.0).max(1.0)) } else { 0.0 };
        let beam_end = dur - 6.0;
        let beam = if t >= imp { envelope(t, imp, imp + 1.0, beam_end - 1.0, beam_end + 2.0) } else { 0.0 };
        let shudder = (t * 4.3).sin() * (0.4 * charge + beam);
        let push = if t >= imp { ease((t - imp) / (beam_end - imp)) * set } else { 0.0 };
        off(s, self.hips, 0.0, (set * 2.4 + beam * 0.4) / k, (set * 0.3 + push * 1.8 + kick(t, imp, 6.0) * 0.8) / k);
        rot(s, self.hips, set * 0.04, 0.0, 0.0);
        rot(s, self.torso, set * 0.1 - beam * 0.1 + shudder * 0.01, 0.0, shudder * 0.008);
        rot(s, self.head, -set * 0.08 + lock * 0.02, 0.0, 0.0);
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], set * (-1.57 + aim) - beam * 0.06 + r * shudder * 0.02, -r * set * 0.35, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, -r * lock * 0.05);
            off(s, self.ion[sd], 0.0, 14.0 * emit, 0.0);
            self.hand(s, sd, -0.45 * set, t);
        }
        self.vents(s, beam.max(charge * 0.3));
        landed(m, t, imp, 1.6, pace);
    }

    #[allow(clippy::too_many_arguments)]
    fn drill_fist(&self, s: &mut [P], m: &mut JMotion, t: f32, impact: i32, duration: i32, aim: f32, k: f32, pace: f32) {
        let imp = impact as f32;
        let dur = duration as f32;
        let release = imp - 5.0;
        let pull = coil(t, release, imp);
        let x = (t - release) / (imp - release).max(1.0);
        let thrust = if t <= release {
            0.0
        } else if t < imp {
            x * x
        } else if t < dur - 6.0 {
            1.0
        } else {
            1.0 - ease((t - (dur - 6.0)) / 6.0)
        };
        let bore = ease(t / 5.0) * if t < dur - 4.0 { 1.0 } else { 1.0 - ease((t - (dur - 4.0)) / 4.0) };
        let grinding = if t >= imp && t < dur - 6.0 { 1.0 } else { 0.0 };
        let mut bite = 0.0;
        let mut i = 0;
        while 3.0 * (i as f32) < 27.0 {
            bite += kick(t, imp + 3.0 * i as f32, 2.5);
            landed(m, t, imp + 3.0 * i as f32, if i == 0 { 1.3 } else { 0.4 }, pace);
            i += 1;
        }
        let through = kick(t, imp + 27.0, 6.0);
        bite += through * 2.0;
        landed(m, t, imp + 27.0, 1.6, pace);
        let torque = (t * 4.7).sin() * grinding;
        off(s, self.hips, 0.0, (pull * 1.2 + thrust * 1.8) / k, (pull * 1.0 - thrust * 2.6) / k);
        rot(s, self.hips, 0.0, pull * 0.16 - thrust * 0.2, 0.0);
        rot(s, self.torso, thrust * 0.16 + torque * 0.01, pull * 0.4 - thrust * 0.5, torque * 0.012 + grinding * 0.04);
        rot(s, self.arm[1], pull * 0.6 + thrust * (-1.6 + aim * 0.8) - bite * 0.04, -thrust * 0.1, pull * 0.15);
        rot(s, self.forearm[1], -pull * 1.4 - thrust * 0.05 + bite * 0.05, 0.0, 0.0);
        rot(s, self.arm[0], -pull * 0.4 + thrust * 0.5, 0.0, -thrust * 0.2);
        rot(s, self.forearm[0], -thrust * 1.1, 0.0, 0.0);
        rot(s, self.head, 0.0, -(pull * 0.56 - thrust * 0.7) * 0.9, 0.0);
        let spin_up = (t - 3.0).max(0.0);
        let ang = if spin_up < 12.0 { spin_up * spin_up * 0.06 } else { 8.64 + (spin_up - 12.0) * 1.44 };
        s[self.fist[1]].ry += ang * 0.5 * bore;
        off(s, self.drill[1], 0.0, 16.0 * bore, 0.0);
        s[self.drill[1]].ry += ang * bore;
        self.hand(s, 1, pull.max(thrust).min(1.0) * 0.7, t);
        self.hand(s, 0, thrust * 0.6, t);
        self.vents(s, thrust);
    }

    // ---- systems ----------------------------------------------------------------------------

    pub fn systems(&self, s: &mut [P], j: &mut JGiantIn, action: i32, t: f32) {
        let k = self.k(&j.g);
        let pace = j.pace;
        let m = &mut j.m;
        let down = j.emp && !j.emp_immune && j.powered && action != jaeger::POWER_UP;
        m.emp = approach(m.emp, if down { 1.0 } else { 0.0 }, m.dt * if down { 0.09 } else { 0.025 });
        if action == jaeger::POWER_UP {
            self.boot(s, m, t, k, pace);
        } else if !j.powered && j.wreck {
            self.wreck_pose(s, k, t);
        } else if !j.powered {
            self.off_pose(s, 1.0, 1.0, 0.0, 0.0, k, t);
        } else if m.emp > 0.0 {
            let sag = ease(m.emp);
            self.off_pose(s, sag * 0.85, sag, 0.0, 0.0, k, t);
            if down {
                let spasm = twitch(m.age * 0.6 + j.id as f32);
                rot(s, self.torso, 0.0, 0.0, spasm * 0.03);
                rot(s, self.head, spasm * 0.1, 0.0, 0.0);
                rot(s, self.forearm[1], spasm.max(0.0) * 0.3, 0.0, 0.0);
                rot(s, self.forearm[0], (-spasm).max(0.0) * 0.3, 0.0, 0.0);
            }
        }
    }

    /// `wreck`: o Mark-1 caido, tombado de lado, cabeca baixa, bracos largados.
    fn wreck_pose(&self, s: &mut [P], k: f32, t: f32) {
        off(s, self.hips, -0.8 / k, 9.0 / k, 1.4 / k);
        rot(s, self.hips, 0.14, 0.08, 0.12);
        rot(s, self.torso, 0.62, 0.16, 0.1);
        rot(s, self.head, 0.72, -0.18, -0.22);
        rot(s, self.arm[1], -0.32, 0.0, 0.08);
        rot(s, self.forearm[1], -0.08, 0.0, 0.0);
        self.hand(s, 1, 0.25, t);
        rot(s, self.arm[0], 0.3, 0.0, -0.34);
        rot(s, self.forearm[0], -0.62, 0.0, 0.0);
        self.hand(s, 0, -0.35, t);
        for sd in 0..2 {
            rot(s, self.pauldron[sd], 0.0, 0.0, if sd == 1 { 0.06 } else { -0.1 });
        }
        self.vents(s, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn off_pose(&self, s: &mut [P], body: f32, pod: f32, right: f32, left: f32, k: f32, t: f32) {
        off(s, self.hips, 0.0, body * 2.6 / k, body * 0.4 / k);
        rot(s, self.hips, body * 0.05, 0.0, 0.0);
        rot(s, self.torso, body * 0.22, 0.0, 0.0);
        rot(s, self.head, pod * 0.55, 0.0, 0.0);
        let up = [left, right];
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            let slack = body * (1.0 - up[sd]);
            rot(s, self.arm[sd], -slack * 0.12, 0.0, r * slack * 0.05);
            rot(s, self.forearm[sd], -slack * 0.3, 0.0, 0.0);
            self.hand(s, sd, -0.35 * slack, t);
        }
        self.vents(s, 0.0);
    }

    fn boot(&self, s: &mut [P], m: &mut JMotion, t: f32, k: f32, pace: f32) {
        let right = 10.0;
        let left = 18.0;
        let held = 28.0;
        let rise = ease((t - held) / 8.0);
        let pod = 1.0 - (ease((t - right) / 3.0) * 0.5 + rise * 0.5);
        let arm_r = envelope(t, right, right + 3.0, left + 2.0, held + 2.0);
        let arm_l = envelope(t, left, left + 3.0, held + 2.0, held + 8.0);
        self.off_pose(s, 1.0 - rise, pod, ease((t - right) / 3.0), ease((t - left) / 3.0), k, t);
        let look = envelope(t, right, right + 2.0, left - 1.0, left + 1.0) - envelope(t, left, left + 2.0, held - 1.0, held + 2.0);
        rot(s, self.head, 0.0, look * 0.3, 0.0);
        rot(s, self.arm[1], -arm_r * 0.55, 0.0, 0.0);
        rot(s, self.forearm[1], -arm_r * 1.05, 0.0, 0.0);
        rot(s, self.arm[0], -arm_l * 0.55, 0.0, 0.0);
        rot(s, self.forearm[0], -arm_l * 1.05, 0.0, 0.0);
        self.hand(s, 1, envelope(t, right + 3.0, right + 4.0, right + 6.0, right + 8.0), t);
        self.hand(s, 0, envelope(t, left + 3.0, left + 4.0, left + 6.0, left + 8.0), t);
        rot(s, self.pauldron[1], 0.0, 0.0, kick(t, right + 3.0, 4.0) * 0.07);
        rot(s, self.pauldron[0], 0.0, 0.0, -kick(t, left + 3.0, 4.0) * 0.07);
        self.vents(s, envelope(t, 2.0, 6.0, held - 2.0, held + 8.0));
        landed(m, t, 2.0, 0.5, pace);
        landed(m, t, right + 3.0, 0.6, pace);
        landed(m, t, left + 3.0, 0.6, pace);
        landed(m, t, held + 8.0, 1.3, pace);
    }

    // ---- dying / assembling -----------------------------------------------------------------

    /// `dying` gigante (depois da queda normal): ajoelha no 28, cai de cara no 70, placas tremem.
    pub fn dying(&self, s: &mut [P], t: f32, pace: f32) {
        let kneel = 28.0;
        let down = 70.0;
        let knees = kick(t, kneel, 5.0);
        let face = kick(t, down, 5.0);
        rot(s, self.torso, knees * 0.1, 0.0, 0.0);
        rot(s, self.head, kick(t, kneel + 0.8, 5.0) * 0.14 + kick(t, down + 0.6, 4.0) * 0.12, 0.0, 0.0);
        for sd in 0..2 {
            let r = if sd == 1 { 1.0 } else { -1.0 };
            rot(s, self.arm[sd], -kick(t, kneel + 0.5, 6.0) * 0.25, 0.0, r * face * 0.1);
            rot(s, self.forearm[sd], -kick(t, kneel + 1.0, 6.0) * 0.2, 0.0, 0.0);
            rot(s, self.pauldron[sd], 0.0, 0.0, r * (knees + face) * 0.06);
        }
        for jk in &self.jank {
            let a = (t - kneel) * pace - jk.delay * 0.7;
            let b = (t - down) * pace - jk.delay * 0.25;
            let mut kk = 0.0;
            if a > 0.0 && a < 11.0 {
                kk += 1.5 * (a * jk.quick).sin() * (-a / 2.8).exp();
            }
            if b > 0.0 && b < 11.0 {
                kk += 2.0 * (b * jk.quick).sin() * (-b / 2.8).exp();
            }
            jk.apply(s, kk);
        }
    }

    /// `assembling` gigante: cada estagio aparece (so as proprias pecas, `skipDraw`) e cai no lugar.
    pub fn assembling(&self, s: &mut [P], p: f32, k: f32) {
        for st in 0..self.stages.len() {
            let shown = p > STAGE_AT[st];
            for &part in &self.stages[st] {
                s[part].skip = !shown;
            }
            for &r in &self.stage_roots[st] {
                s[r].visible = true;
                let since = (p - STAGE_AT[st]) * 100.0;
                if !shown || !STAGE_DROPS[st] || since >= 6.0 {
                    continue;
                }
                let drop = if since < 4.0 { 1.0 - ease(since / 4.0) } else { 0.0 };
                s[r].y += -(drop * 3.0 - kick(since, 4.0, 2.0) * 0.15) / k;
            }
        }
    }

    /// A escala do modelo (`k`) para quem nao tem a passada (montagem).
    pub fn unit(&self, model_scale: f32) -> f32 {
        model_scale / self.detail / 16.0
    }

    // ---- finishPose -------------------------------------------------------------------------

    pub fn finish_pose(&mut self, s: &mut [P], j: &mut JGiantIn) {
        let raw = j.raw;
        let k = self.k(&j.g);
        if j.m.seize > 0.0 {
            self.seized(s, j.m.seize, raw, k, j.armless);
        }
        self.air(s, j, k);
        let grounded = !j.g.gait.in_air();
        let partial = j.g.partial;
        let hips = self.hips;
        let feet = crate::giant_rig::stand(s, &mut j.g, &mut self.legs, hips, partial, raw, k, 2.47, 0.5, 3.5, 0.975, grounded, 1.0);
        self.air_legs(s, &j.m);
        for sd in 0..2 {
            let f = feet[sd];
            rot(s, self.toe[sd], -f.pitch.max(0.0) * 1.05 + f.pitch.min(0.0) * 0.3, 0.0, 0.0);
            rot(s, self.skirt[sd], self.legs[sd].swing.min(0.0) * 0.55, 0.0, 0.0);
            let shin_x = s[self.legs[sd].shin].rx;
            rot(s, self.knee[sd], -shin_x * 0.28, 0.0, 0.0);
            rot(s, self.calf[sd], shin_x * 0.12, 0.0, 0.0);
        }
        let g = &j.g;
        let m = &mut j.m;
        let taken = g.struck_since(raw);
        if m.hit_age < 0.0 && taken < 14.0 {
            m.hit_age = taken;
            m.hit_power = g.struck_power * 1.2;
        }
        let reach = if m.hit_age >= 0.0 { m.hit_power } else { 0.0 };
        for jk in &self.jank {
            let mut kk = gait::knock(&g.gait, raw, jk.delay, jk.quick, 2.6);
            let a = m.hit_age - (7.0 - jk.delay) * 0.7;
            if reach > 0.0 && a > 0.0 && a < 11.0 {
                kk += reach * 1.7 * (a * jk.quick).sin() * (-a / 2.8).exp();
            }
            jk.apply(s, kk);
        }
        if reach > 0.0 {
            let a = m.hit_age;
            for sd in 0..2 {
                rot(s, self.fist[sd], kick(a, 0.0, 5.0) * 0.1 * reach, 0.0, 0.0);
                rot(s, self.forearm[sd], kick(a, 1.0, 6.0) * 0.05 * reach, 0.0, 0.0);
            }
            rot(s, self.torso, kick(a, 3.0, 8.0) * -0.03 * reach, 0.0, 0.0);
            rot(s, self.head, kick(a, 4.0, 7.0) * 0.05 * reach, 0.0, 0.0);
            s[self.hips].y += kick(a, 4.0, 12.0) * 0.45 * reach / k;
        }
        for sd in 0..2 {
            let side = if sd == 0 { 1.0 } else { -1.0 };
            rot(s, self.pauldron[sd], 0.0, 0.0, side * gait::thud(&g.gait, raw, 4.5) * 0.012);
            rot(s, self.fist[sd], gait::thud(&g.gait, raw, 6.5) * 0.05, 0.0, 0.0);
        }
        for i in 0..8 {
            rot(s, self.louver[i], gait::knock(&g.gait, raw, 4.0, 1.6, 2.6) * 0.05, 0.0, 0.0);
        }
        // A parte "nula" absorve escritas em partes que esta variante nao tem.
        s[self.nil] = P { visible: true, ..P::default() };
    }

    /// `air`: no ar (empurrado, solto do alto), braços abertos; a aterrissagem dobra o corpo.
    fn air(&self, s: &mut [P], j: &mut JGiantIn, k: f32) {
        let pace = j.pace;
        let raw = j.raw;
        let y = j.g.at.y;
        let vy = j.vy;
        let in_air = j.g.gait.in_air();
        let m = &mut j.m;
        let dt = m.dt;
        let able = j.powered && !j.dead && m.seize < 0.01;
        let up = able && (in_air || (!j.on_ground && vy > 0.05));
        let jets = up && j.burning;
        if up && !m.aloft {
            m.aloft = true;
            m.apex = y;
            m.launch_age = if jets && vy > 0.0 { 0.0 } else { -1.0 };
        } else if up {
            m.apex = m.apex.max(y);
        } else if m.aloft {
            m.aloft = false;
            let fell = (m.apex - y) as f32;
            let drop = fell / 3.0;
            if able && drop > 3.0 {
                m.land_age = 0.0;
                m.land_power = ((drop - 3.0) / 22.0).clamp(0.15, 1.0);
                m.great = fell >= 100.0;
            }
        }
        if !able {
            m.land_age = -1.0;
            m.launch_age = -1.0;
        }
        m.air_amt = m.air.to(if up { 1.0 } else { 0.0 }, 0.3, 0.95, dt);
        m.climb_amt = m.climb.to(if jets && vy > -0.1 { 1.0 } else { 0.0 }, 0.28, 0.9, dt).clamp(0.0, 1.0);
        m.fall_fast = (-vy / (1.2 * pace)).clamp(0.0, 1.0);
        let near = if up && vy < 0.0 { 1.0 - smooth01(j.clearance / (12.0 * 3.0)) } else { 0.0 };
        m.brace_amt = m.brace.to(near, 0.4, 0.9, dt).clamp(0.0, 1.0);
        if m.launch_age >= 0.0 {
            m.launch_age += dt;
            if m.launch_age > 30.0 * pace {
                m.launch_age = -1.0;
            }
        }
        if m.land_age >= 0.0 {
            m.land_age += dt;
            let total = if m.great { 50.0 } else { 26.0 };
            if m.land_age > total * pace {
                m.land_age = -1.0;
            }
        }
        let c = m.climb_amt;
        if c > 0.001 {
            let push = if m.launch_age >= 0.0 { kick(m.launch_age, 0.0, 12.0 * pace) } else { 0.0 };
            off(s, self.hips, 0.0, -push * 1.6 / k, 0.0);
            rot(s, self.hips, c * 0.06, 0.0, 0.0);
            rot(s, self.torso, c * 0.12 + push * 0.08, 0.0, 0.0);
            rot(s, self.head, -c * 0.16, 0.0, 0.0);
            for sd in 0..2 {
                let out = if sd == 1 { 1.0 } else { -1.0 };
                rot(s, self.arm[sd], c * 0.5 + push * 0.25, 0.0, out * c * 0.38);
                rot(s, self.forearm[sd], -c * 0.22, 0.0, 0.0);
                rot(s, self.pauldron[sd], 0.0, 0.0, out * c * 0.06);
                self.hand(s, sd, 0.12 * c, raw);
            }
            self.vents(s, c);
        }
        let f = (m.air_amt - c).max(0.0);
        if f > 0.001 {
            let fast = m.fall_fast;
            let b = m.brace_amt;
            let open = f * (1.0 - b);
            rot(s, self.torso, -open * 0.06 + f * b * 0.22, 0.0, 0.0);
            rot(s, self.head, open * 0.18 - f * b * 0.2, 0.0, 0.0);
            for sd in 0..2 {
                let out = if sd == 1 { 1.0 } else { -1.0 };
                let buffet = (raw * 0.55 + sd as f32 * 1.9).sin() * 0.05 * fast * f;
                rot(
                    s,
                    self.arm[sd],
                    -open * (0.5 + 0.3 * fast) - f * b * 0.3 + buffet,
                    0.0,
                    out * (open * (0.55 + 0.25 * fast) + f * b * 0.28) + buffet,
                );
                rot(s, self.forearm[sd], -open * 0.45 - f * b * 0.7, 0.0, 0.0);
                self.hand(s, sd, 0.1 * open + 0.7 * f * b, raw);
            }
            self.vents(s, 0.4 * f + 0.6 * f * fast);
        }
        if m.land_age >= 0.0 {
            let a = m.land_age / pace;
            let p = m.land_power;
            let great = m.great;
            let total = if great { 50.0 } else { 26.0 };
            let hold = if great { 22.0 } else { 4.0 };
            let down = if a < 3.0 {
                smooth01(a / 3.0)
            } else if a < 3.0 + hold {
                1.0
            } else {
                1.0 - smooth01((a - 3.0 - hold) / (total - 3.0 - hold))
            };
            if great {
                off(s, self.hips, 0.0, 9.0 * down / k, -1.5 * down / k);
                rot(s, self.hips, 0.18 * down, 0.0, 0.0);
                rot(s, self.torso, 0.55 * down, 0.0, 0.0);
                rot(s, self.head, -0.6 * down, 0.0, 0.0);
                rot(s, self.arm[1], -0.45 * down, 0.0, 0.05 * down);
                rot(s, self.forearm[1], -0.12 * down, 0.0, 0.0);
                self.hand(s, 1, down, raw);
                rot(s, self.arm[0], 0.6 * down, 0.0, -0.6 * down);
                rot(s, self.forearm[0], -0.35 * down, 0.0, 0.0);
                self.hand(s, 0, 0.2 * down, raw);
                rot(s, self.pauldron[1], 0.0, 0.0, 0.08 * down);
                self.vents(s, down);
            } else {
                off(s, self.hips, 0.0, (2.5 + 5.5 * p) * down / k, -0.6 * p * down / k);
                rot(s, self.hips, 0.08 * p * down, 0.0, 0.0);
                rot(s, self.torso, (0.22 + 0.3 * p) * down, 0.0, 0.0);
                rot(s, self.head, -(0.18 + 0.22 * p) * down, 0.0, 0.0);
                for sd in 0..2 {
                    let out = if sd == 1 { 1.0 } else { -1.0 };
                    rot(s, self.arm[sd], -0.35 * p * down, 0.0, out * 0.2 * down);
                    rot(s, self.forearm[sd], -0.5 * down, 0.0, 0.0);
                    self.hand(s, sd, 0.8 * down, raw);
                }
                self.vents(s, 0.7 * p * down);
            }
            if a < 14.0 {
                m.hit_age = a;
                m.hit_power = if great { 3.2 } else { 1.0 + 1.6 * p };
            }
        }
    }

    fn air_legs(&self, s: &mut [P], m: &JMotion) {
        let c = m.climb_amt;
        let f = (m.air_amt - c).max(0.0);
        let b = m.brace_amt * f;
        let open = f - b;
        for sd in 0..2 {
            let l = &self.legs[sd];
            let lead = if sd == 0 { 1.0 } else { 0.0 };
            rot(s, l.leg, c * 0.14, 0.0, 0.0);
            rot(s, l.shin, c * 0.28, 0.0, 0.0);
            rot(s, l.foot, c * 0.5, 0.0, 0.0);
            rot(s, l.leg, open * (lead * -0.34 + (1.0 - lead) * 0.12), 0.0, 0.0);
            rot(s, l.shin, open * (0.3 + lead * 0.18), 0.0, 0.0);
            rot(s, l.foot, -open * 0.12, 0.0, 0.0);
            rot(s, l.leg, -b * 0.42, 0.0, 0.0);
            rot(s, l.shin, b * 0.78, 0.0, 0.0);
            rot(s, l.foot, -b * 0.36, 0.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passada_de_cada_jaeger_como_o_original() {
        let (g, struck) = jaeger_build("gipsy_danger");
        assert_eq!(struck, 36.0);
        assert!((g.walk_step - 13.0).abs() < 1e-9 && (g.side - 3.45).abs() < 1e-9);
        let (c, cs) = jaeger_build("cherno_alpha");
        assert_eq!(cs, 46.0);
        assert!((c.side - 3.45 * 1.12).abs() < 1e-9);
        let pace = 0.128 / 0.172;
        assert!((c.walk_speed - 0.525 * pace).abs() < 1e-6, "{}", c.walk_speed);
        assert_eq!(jaeger_build("striker_eureka").1, 32.0);
        assert_eq!(jaeger_build("crimson_typhoon").1, 34.0);
        assert_eq!(jaeger_build("horizon_brave").1, 38.0);
    }

    #[test]
    fn maquina_toca_nos_tempos_certos() {
        let mut out = Vec::new();
        machinery(jaeger::POWER_UP, 9.5, 10.0, 0, &mut out);
        assert!(out.contains(&Machine::Say("RIGHT HEMISPHERE CALIBRATED")));
        out.clear();
        machinery(jaeger::PUNCH_RIGHT, 0.0, 1.0, 12, &mut out);
        assert_eq!(out, vec![Machine::Servo(4.0, 0.55)]);
        out.clear();
        machinery(jaeger::WEAPON, 15.0, 17.0, 7, &mut out);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn forca_da_pisada_pela_velocidade() {
        assert_eq!(boot_force(0.0, 1.0), 1.0);
        assert!((boot_force(0.96, 1.0) - 1.4).abs() < 1e-6);
        assert!((boot_force(0.66, 1.0) - 1.2).abs() < 1e-6);
    }
}
