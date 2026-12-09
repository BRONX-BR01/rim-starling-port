//! Os `Giant*Model` do original, um por especie: a passada gigante (`walking`), o "parar no
//! impacto" dos golpes (`stopped`), as poses dos ataques que so o gigante tem, as pernas e bracos
//! no chao (`stand`) e as partes perdidas. Cada um sobrepoe o modelo comum da especie, como as
//! subclasses do Java.

use crate::anim::{envelope, smooth, EState, KModel, Pt};
use crate::attacks::{self, Attack};
use crate::gait::{self, approach};
use crate::giant_attacks as ga;
use crate::giant_rig::{self, clock, Feet, Flesh, GBody, GiantIn, GiantLeg, GiantRig};

pub trait GiantSp: Send + Sync {
    fn species(&self) -> &'static str;
    /// O construtor do `Giant*Model`: pernas, bracos que pisam, carne.
    fn setup(&self, m: &KModel) -> GiantRig;
    /// `walking` gigante (substitui a caminhada da especie).
    fn walking(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32);
    /// `attackExtras` gigante: por padrao, o da especie com o tempo "parado no impacto".
    fn attack_extras(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, id: i32, t: f32, age: f32) {
        let _ = rig;
        let t = stopped(self.species(), g, id, t);
        let sp = m.species;
        sp.attack_extras(m, e, id, t, age);
    }
    /// `extras` a mais do gigante (depois do da especie).
    fn extras(&self, _m: &mut KModel, _rig: &mut GiantRig, _g: &mut GiantIn, _e: &EState, _age: f32) {}
    /// O fim do `animate`: partes perdidas e o `stand`. `age` e a idade crua (ticks + parcial).
    fn after(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32);
}

/// A camada gigante de cada especie.
pub fn for_species(id: &str) -> Option<&'static dyn GiantSp> {
    Some(match id {
        "karloff" => &Biped { id: "karloff" },
        "spineback" => &Biped { id: "spineback" },
        "scunner" => &Biped { id: "scunner" },
        "raiju" => &Raiju,
        "otachi" => &Otachi,
        "slattern" => &Slattern,
        "leatherback" => &Leatherback,
        "knifehead" => &Knifehead,
        _ => return None,
    })
}

// ---- comum ----------------------------------------------------------------------------------

/// Um ataque da tabela do gigante (os comuns e os so de gigante).
pub fn attack_of(species: &str, id: i32) -> Option<&'static Attack> {
    if id == 0 {
        return None;
    }
    if let Some(a) = ga::find(species, id) {
        return Some(a);
    }
    let tabs = crate::server::tables(species)?;
    tabs.attacks.iter().copied().chain(tabs.guard).find(|a| a.id == id).or_else(|| {
        tabs.combos.iter().flat_map(|c| c.steps.iter().copied()).find(|a| a.id == id)
    })
}

/// `GiantRig.stopped`.
fn stopped(species: &str, g: &GiantIn, id: i32, t: f32) -> f32 {
    match attack_of(species, id) {
        Some(a) => giant_rig::stopped(g, a.ranged || a.guard, a.impact as f32, t),
        None => t,
    }
}

fn hunted(g: &GiantIn, e: &EState) -> bool {
    g.aggressive && e.attack_id == 0 && !e.staggered()
}

fn swimming(e: &EState) -> bool {
    e.state == 1
}

fn cos(x: f32) -> f32 {
    x.cos()
}

fn sin(x: f32) -> f32 {
    x.sin()
}

const TAU: f32 = std::f32::consts::PI * 2.0;

fn body_of(m: &KModel) -> GBody {
    let l = m.lay.clone();
    GBody {
        root: 0,
        body: l.body,
        head: l.head,
        jaw: l.jaw,
        neck: l.neck_chain.clone(),
        arms: [l.left_arm, l.right_arm],
        forearms: [l.left_forearm, l.right_forearm],
        tails: l.tails.clone(),
    }
}

fn legs_of(m: &KModel) -> Vec<GiantLeg> {
    let l = m.lay.clone();
    vec![GiantLeg::new(&[0], l.left_leg, l.left_shin, l.left_foot, false), GiantLeg::new(&[0], l.right_leg, l.right_shin, l.right_foot, false)]
}

fn fore_of(m: &KModel, claw: &str) -> Vec<GiantLeg> {
    let l = m.lay.clone();
    vec![
        GiantLeg::new(&[0, l.body], l.left_arm, l.left_forearm, m.get(&format!("left_{claw}")), true),
        GiantLeg::new(&[0, l.body], l.right_arm, l.right_forearm, m.get(&format!("right_{claw}")), true),
    ]
}

fn fl(m: &KModel, name: &str, axis: u8, amount: f32, delay: f32) -> Flesh {
    Flesh { part: m.get(name), axis, amount, delay }
}

fn neck_roll(m: &mut KModel, roll: f32) {
    let l = m.lay.clone();
    let n = l.neck_chain.len() as f32;
    for &p in &l.neck_chain {
        m.s.cur[p].rz -= roll / n;
    }
}

fn k_of(g: &GiantIn, m: &KModel) -> f32 {
    g.model_scale / m.detail / 16.0
}

// ---- Karloff, Spineback, Scunner: bipedes com o GiantRig -------------------------------------

struct Biped {
    id: &'static str,
}

impl GiantSp for Biped {
    fn species(&self) -> &'static str {
        self.id
    }

    fn setup(&self, m: &KModel) -> GiantRig {
        let mut rig = GiantRig { legs: legs_of(m), parts: body_of(m), ..GiantRig::default() };
        match self.id {
            "karloff" => {
                rig.feet = Feet { ankle_up: 3.2, ankle_back: 2.0, toe_ahead: 2.0, wrist_up: 0.0 };
                rig.flesh.push(fl(m, "chest", 0, 0.012, 2.6));
                rig.flesh.push(fl(m, "jaw", 0, 0.03, 5.0));
            }
            "spineback" => {
                rig.feet = Feet { ankle_up: 3.4, ankle_back: 2.2, toe_ahead: 2.2, wrist_up: 0.0 };
                rig.flesh.push(fl(m, "chest", 0, 0.012, 2.6));
                rig.flesh.push(fl(m, "jaw", 0, 0.03, 5.0));
                for (i, &p) in m.lay.plates.iter().enumerate() {
                    rig.flesh.push(Flesh { part: p, axis: 0, amount: 0.03, delay: 2.5 + i as f32 * 0.35 });
                }
            }
            _ => {
                rig.feet = Feet { ankle_up: 4.0, ankle_back: 2.5, toe_ahead: 2.5, wrist_up: 0.0 };
                for (n, out) in [("left_", 1.0f32), ("right_", -1.0)] {
                    rig.flesh.push(fl(m, &format!("{n}shin_mass"), 2, out * 0.03, 0.6));
                    rig.flesh.push(fl(m, &format!("{n}forearm_mass"), 2, out * 0.03, 4.6));
                    rig.flesh.push(fl(m, &format!("{n}minor_arm"), 0, 0.05, 4.0));
                }
                rig.flesh.push(fl(m, "chest", 0, 0.012, 2.8));
                rig.flesh.push(fl(m, "jaw", 0, 0.03, 5.0));
            }
        }
        rig
    }

    fn walking(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        rig.capture(&m.s.cur);
        let l = m.lay.clone();
        let c = clock(g, age, e.pace, m.detail);
        let (raw, dt, reset, k) = (c.raw, c.dt, c.reset, c.k);
        let moving = g.gait.moving();
        let mv = m.ramp_stride(e, moving, age);
        let run = g.gait.run();
        let tau = g.gait.cycle(c.partial) * TAU;
        let left_ahead = cos(tau);
        let over_left = cos(tau - 2.0106194);
        let scunner = self.id == "scunner";
        // (crouch, sway, thud do quadril, lean base, lean mv, lean run, yaw, roll, molas)
        let (crouch_a, crouch_b) = match self.id {
            "karloff" => (0.7, 1.4),
            "spineback" => (0.8, 1.4),
            _ => (0.8, 1.5),
        };
        let crouch = mv * (crouch_a + crouch_b * run);
        let drop = if reset { crouch } else { g.motion.drop.to(crouch + (0.5 + 0.6 * run) * mv * cos(2.0 * tau - 0.7), 0.5, 0.68, dt) };
        let sway = if reset {
            0.0
        } else if scunner {
            g.motion.sway.to(over_left * (1.4 - 0.6 * run) * mv, 0.28, 0.85, dt)
        } else {
            g.motion.sway.to(over_left * (1.2 - 0.5 * run) * mv, 0.3, 0.84, dt)
        };
        let (hip_delay, hip_k) = if scunner { (1.5, 0.42) } else { (1.4, 0.4) };
        m.offset(0, sway / k, (drop + gait::thud(&g.gait, raw, hip_delay) * hip_k) / k, 0.0);
        let accel = (g.gait.acceleration() * 3.0).clamp(-0.18, 0.18);
        let lean = if reset {
            0.0
        } else {
            let target = match self.id {
                "karloff" => (0.03 + 0.05 * mv + 0.22 * run) * mv - accel,
                "spineback" => (0.05 + 0.05 * mv + 0.2 * run) * mv - accel,
                _ => (0.04 + 0.05 * mv + 0.22 * run) * mv - accel,
            };
            if scunner { g.motion.lean.to(target, 0.15, 0.72, dt) } else { g.motion.lean.to(target, 0.16, 0.72, dt) }
        };
        let yaw = if reset {
            0.0
        } else {
            match self.id {
                "karloff" => g.motion.yaw.to(-left_ahead * 0.09 * mv, 0.4, 0.74, dt),
                "spineback" => g.motion.yaw.to(-left_ahead * 0.08 * mv, 0.4, 0.74, dt),
                _ => g.motion.yaw.to(-left_ahead * 0.08 * mv, 0.38, 0.75, dt),
            }
        };
        let roll = if reset {
            0.0
        } else {
            match self.id {
                "karloff" => g.motion.roll.to(-over_left * 0.08 * mv, 0.34, 0.76, dt),
                "spineback" => g.motion.roll.to(-over_left * 0.07 * mv, 0.34, 0.76, dt),
                _ => g.motion.roll.to(-over_left * 0.07 * mv, 0.32, 0.78, dt),
            }
        };
        let thud = gait::thud(&g.gait, raw, if scunner { 2.5 } else { 2.3 });
        m.rotate(l.body, lean + thud * 0.03, yaw, roll);
        if scunner {
            let chest = m.get("chest");
            m.rotate(chest, thud * 0.012, left_ahead * 0.06 * mv, 0.0);
            m.spread(-(yaw + left_ahead * 0.06 * mv) * 0.88, -(lean + thud * 0.03) * 0.82, &l.neck_chain);
            let swing = (0.24 + 0.3 * run) * mv;
            for s in 0..2 {
                let side = if s == 0 { 1.0 } else { -1.0 };
                let (a, f) = if s == 0 { (l.left_arm, l.left_forearm) } else { (l.right_arm, l.right_forearm) };
                m.rotate(a, side * left_ahead * swing + gait::thud(&g.gait, raw, 4.5) * 0.05, 0.0, 0.0);
                m.rotate(f, -(-side * left_ahead).max(0.0) * swing * 0.6, 0.0, 0.0);
            }
        } else {
            m.spread(-yaw * 0.9, -(lean + thud * 0.03) * 0.82, &l.neck_chain);
            let swing = if self.id == "karloff" { (0.28 + 0.3 * run) * mv } else { (0.24 + 0.3 * run) * mv };
            m.rotate(l.left_arm, left_ahead * swing, 0.0, 0.0);
            m.rotate(l.right_arm, -left_ahead * swing, 0.0, 0.0);
        }
        let sway_t = m.cfg.tail_sway;
        for chain in &l.tails {
            m.chain_swing(chain, 1.0, 0.09 * sway_t * mv, -2.0, tau, 1.0);
        }
        rig.struck(&mut m.s.cur, g, raw, k, e.pace);
        let h = hunted(g, e);
        let (low, neck) = match self.id {
            "karloff" => (1.2, 0.1),
            "spineback" => (1.3, 0.1),
            _ => (1.4, 0.12),
        };
        rig.hunting(&mut m.s.cur, g, h, dt, reset, k, low, neck);
        if self.id == "spineback" && g.motion.hunt > 0.0 {
            let hs = smooth(g.motion.hunt);
            for &p in &l.plates {
                m.s.cur[p].rx -= 0.12 * hs;
            }
        }
    }

    fn attack_extras(&self, m: &mut KModel, _rig: &mut GiantRig, g: &mut GiantIn, e: &EState, id: i32, t: f32, age: f32) {
        let t = stopped(self.id, g, id, t);
        if self.id == "scunner" && id == ga::scunner::SIGHT.id {
            let l = m.lay.clone();
            let d = ga::scunner::SIGHT.duration as f32;
            let up = smooth(t / 12.0) * (1.0 - smooth((t - (d - 12.0)) / 12.0));
            m.rotate(l.body, -0.25 * up, 0.0, 0.0);
            m.spread(0.0, 0.25 * up, &l.neck_chain);
            m.rotate(l.head, sin(t * 0.2) * 0.05 * up, sin(t * 0.13) * 0.2 * up, 0.0);
            return;
        }
        let sp = m.species;
        sp.attack_extras(m, e, id, t, age);
    }

    fn after(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        let l = m.lay.clone();
        let gone = g.lost;
        m.s.cur[l.left_forearm].visible = gone & 1 == 0;
        m.s.cur[l.right_forearm].visible = gone & 2 == 0;
        if self.id == "scunner" {
            let horn = m.get("left_horn");
            m.s.cur[horn].visible = gone & 4 == 0;
        }
        if !e.dead && !swimming(e) && rig.ready() {
            let k = k_of(g, m);
            let grounded = !g.gait.in_air();
            rig.stand(&mut m.s.cur, g, age, k, grounded, [0.0, 0.0]);
        }
    }
}

// ---- Raiju ----------------------------------------------------------------------------------

struct Raiju;

impl GiantSp for Raiju {
    fn species(&self) -> &'static str {
        "raiju"
    }

    fn setup(&self, m: &KModel) -> GiantRig {
        let mut rig = GiantRig { legs: legs_of(m), fore: fore_of(m, "claw"), parts: body_of(m), ..GiantRig::default() };
        rig.feet = Feet { ankle_up: 3.7, ankle_back: 2.5, toe_ahead: 2.5, wrist_up: 3.0 };
        for (n, out) in [("left_", 1.0f32), ("right_", -1.0)] {
            rig.flesh.push(fl(m, &format!("{n}shin_mass"), 2, out * 0.03, 0.6));
            rig.flesh.push(fl(m, &format!("{n}thigh"), 2, out * 0.026, 1.4));
            rig.flesh.push(fl(m, &format!("{n}forearm_mass"), 2, out * 0.03, 0.8));
            rig.flesh.push(fl(m, &format!("{n}upper_arm"), 2, out * 0.02, 1.6));
            for i in 1..=3 {
                rig.flesh.push(fl(m, &format!("{n}frill{i}"), 1, out * 0.03, 3.6 + i as f32 * 0.3));
            }
        }
        rig.flesh.push(fl(m, "chest", 0, 0.012, 2.4));
        rig.flesh.push(fl(m, "neck_scales1", 0, 0.02, 3.0));
        rig.flesh.push(fl(m, "neck_scales2", 0, 0.02, 3.3));
        rig.flesh.push(fl(m, "jaw", 0, 0.03, 5.0));
        for i in 1..=5 {
            rig.flesh.push(fl(m, &format!("tail{i}_scales"), 0, 0.016 + i as f32 * 0.004, 3.0 + i as f32 * 1.2));
        }
        rig
    }

    fn walking(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        rig.capture(&m.s.cur);
        let l = m.lay.clone();
        let c = clock(g, age, e.pace, m.detail);
        let (raw, dt, reset, k) = (c.raw, c.dt, c.reset, c.k);
        let mv = m.ramp_stride(e, g.gait.moving(), age);
        let run = g.gait.run();
        let tau = g.gait.cycle(c.partial) * TAU;
        let fore_tau = tau - 1.5707964;
        let crouch = mv * (0.5 + 1.0 * run);
        let drop = if reset { crouch } else { g.motion.drop.to(crouch + 0.4 * mv * cos(2.0 * tau - 0.5), 0.55, 0.66, dt) };
        m.offset(0, 0.0, (drop + gait::thud(&g.gait, raw, 1.4) * 0.3) / k, 0.0);
        let snake = if reset { 0.0 } else { g.motion.yaw.to(sin(fore_tau) * (0.09 + 0.04 * run) * mv, 0.36, 0.74, dt) };
        let roll = if reset { 0.0 } else { g.motion.roll.to(-cos(fore_tau - 1.8849558) * 0.06 * mv, 0.32, 0.76, dt) };
        let accel = (g.gait.acceleration() * 3.0).clamp(-0.14, 0.14);
        let lean = if reset { 0.0 } else { g.motion.lean.to(0.06 * run * mv - accel, 0.16, 0.72, dt) };
        let thud = gait::thud(&g.gait, raw, 2.2);
        m.rotate(l.body, lean + thud * 0.018, snake, roll);
        let chest = m.get("chest");
        m.rotate(chest, thud * 0.01, -snake * 0.4, 0.0);
        m.spread(-snake * 1.1, -(lean + thud * 0.018) * 0.85, &l.neck_chain);
        let sway_t = m.cfg.tail_sway;
        for chain in &l.tails {
            m.chain_swing(chain, 1.0, 0.12 * sway_t * mv, -2.0, tau, 1.0);
            for (i, &p) in chain.iter().enumerate() {
                m.s.cur[p].ry -= snake * (0.6 + i as f32 * 0.2);
            }
        }
        let h = hunted(g, e);
        if !reset {
            g.motion.hunt = approach(g.motion.hunt, if h { 1.0 } else { 0.0 }, dt / if h { 40.0 } else { 14.0 });
        }
        if g.motion.hunt > 0.0 {
            let hs = smooth(g.motion.hunt);
            m.offset(0, 0.0, hs * 1.6 / k, 0.0);
            m.rotate(l.jaw, 0.12 * hs, 0.0, 0.0);
        }
        rig.struck(&mut m.s.cur, g, raw, k, e.pace);
    }

    fn attack_extras(&self, m: &mut KModel, _rig: &mut GiantRig, g: &mut GiantIn, e: &EState, id: i32, t: f32, age: f32) {
        let t = stopped("raiju", g, id, t);
        if id == ga::raiju::SIGHT.id {
            let l = m.lay.clone();
            let d = ga::raiju::SIGHT.duration as f32;
            let up = smooth(t / 12.0) * (1.0 - smooth((t - (d - 12.0)) / 12.0));
            m.spread(0.0, 0.3 * up, &l.neck_chain);
            m.rotate(l.head, sin(t * 0.2) * 0.05 * up, sin(t * 0.13) * 0.2 * up, 0.0);
            m.rotate(l.jaw, 0.3 * up, 0.0, 0.0);
            return;
        }
        let sp = m.species;
        sp.attack_extras(m, e, id, t, age);
    }

    fn after(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        let gone = g.lost;
        let mandible = m.get("right_mandible");
        let tail_end = m.get("tail4");
        m.s.cur[mandible].visible = gone & 1 == 0;
        m.s.cur[tail_end].visible = gone & 2 == 0;
        if !e.dead && !swimming(e) && rig.ready() {
            let id = e.attack_id;
            let dur = attack_of("raiju", id).map_or(1.0, |a| a.duration as f32);
            let lifts = if e.staggered() || id == 5 || id == 20 { 3 } else { 0 };
            let k = k_of(g, m);
            let grounded = !g.gait.in_air();
            rig.stand(&mut m.s.cur, g, age, k, grounded, giant_rig::down(e.attack_t, dur, lifts));
        }
    }
}

// ---- Otachi ---------------------------------------------------------------------------------

struct Otachi;

impl GiantSp for Otachi {
    fn species(&self) -> &'static str {
        "otachi"
    }

    fn setup(&self, m: &KModel) -> GiantRig {
        let mut fore = fore_of(m, "claw");
        fore = fore.into_iter().map(|f| f.general()).collect();
        let mut rig = GiantRig { legs: legs_of(m), fore, parts: body_of(m), ..GiantRig::default() };
        rig.feet = Feet { ankle_up: 3.4, ankle_back: 2.5, toe_ahead: 2.5, wrist_up: 3.0 };
        for (n, out) in [("left_", 1.0f32), ("right_", -1.0)] {
            rig.flesh.push(fl(m, &format!("{n}shin_mass"), 2, out * 0.03, 0.6));
            rig.flesh.push(fl(m, &format!("{n}thigh"), 2, out * 0.026, 1.4));
            rig.flesh.push(fl(m, &format!("{n}forearm_mass"), 2, out * 0.03, 0.8));
            rig.flesh.push(fl(m, &format!("{n}wing_fold"), 0, 0.04, 1.6));
            rig.flesh.push(fl(m, &format!("{n}upper_arm"), 2, out * 0.02, 1.8));
            rig.flesh.push(fl(m, &format!("{n}brow"), 0, 0.02, 4.6));
        }
        rig.flesh.push(fl(m, "abdomen", 0, 0.03, 2.2));
        rig.flesh.push(fl(m, "chest", 0, 0.012, 2.6));
        rig.flesh.push(fl(m, "collar", 0, 0.03, 3.0));
        for i in 1..=3 {
            rig.flesh.push(fl(m, &format!("scute{i}"), 0, 0.02, 2.4 + i as f32 * 0.3));
        }
        for i in 1..=5 {
            rig.flesh.push(fl(m, &format!("plate{i}"), 0, 0.02 + i as f32 * 0.003, 3.0 + i as f32 * 0.35));
        }
        rig.flesh.push(fl(m, "jaw", 0, 0.03, 5.0));
        rig
    }

    fn walking(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        rig.capture(&m.s.cur);
        m.fold_wings();
        let l = m.lay.clone();
        let c = clock(g, age, e.pace, m.detail);
        let (raw, dt, reset, k) = (c.raw, c.dt, c.reset, c.k);
        let mv = m.ramp_stride(e, g.gait.moving(), age);
        let run = g.gait.run();
        let tau = g.gait.cycle(c.partial) * TAU;
        let fore_tau = tau - 1.5707964;
        let over_left_claw = cos(fore_tau - 1.8849558);
        let over_left_foot = cos(tau - 2.0106194);
        let crouch = mv * (0.7 + 1.4 * run);
        let bob = (0.5 + 0.7 * run) * mv * cos(2.0 * fore_tau - 0.6);
        let drop = if reset { crouch } else { g.motion.drop.to(crouch + bob, 0.55, 0.66, dt) };
        let sway = if reset { 0.0 } else { g.motion.sway.to(over_left_foot * (1.0 - 0.4 * run) * mv, 0.3, 0.82, dt) };
        m.offset(0, sway / k, (drop + gait::thud(&g.gait, raw, 1.4) * 0.35) / k, 0.0);
        let accel = (g.gait.acceleration() * 3.0).clamp(-0.16, 0.16);
        let lean = if reset { 0.0 } else { g.motion.lean.to((0.03 + 0.05 * mv + 0.2 * run) * mv - accel, 0.16, 0.72, dt) };
        let roll = if reset { 0.0 } else { g.motion.roll.to(-over_left_claw * (0.1 - 0.03 * run) * mv, 0.32, 0.76, dt) };
        let yaw = if reset { 0.0 } else { g.motion.yaw.to(-cos(fore_tau) * 0.07 * mv, 0.38, 0.74, dt) };
        let thud = gait::thud(&g.gait, raw, 2.3);
        m.rotate(l.body, lean + thud * 0.022, yaw, roll);
        let chest = m.get("chest");
        m.rotate(chest, thud * 0.012, 0.0, over_left_claw * 0.03 * mv);
        m.spread(-yaw * 0.9, -(lean + thud * 0.022) * 0.85 + 0.06 * run * mv, &l.neck_chain);
        neck_roll(m, roll * 0.85);
        let sway_t = m.cfg.tail_sway;
        for chain in &l.tails {
            m.chain_swing(chain, 1.0, 0.08 * sway_t * mv, -2.0, tau, 1.0);
            for (i, &p) in chain.iter().enumerate() {
                m.s.cur[p].rx += gait::thud(&g.gait, raw, 3.2 + i as f32 * 1.6) * (0.01 + i as f32 * 0.005);
            }
        }
        let h = hunted(g, e);
        if !reset {
            g.motion.hunt = approach(g.motion.hunt, if h { 1.0 } else { 0.0 }, dt / if h { 40.0 } else { 14.0 });
        }
        if g.motion.hunt > 0.0 {
            let hs = smooth(g.motion.hunt);
            m.offset(0, 0.0, hs * 1.2 / k, 0.0);
            m.spread(0.0, 0.1 * hs, &l.neck_chain);
            for chain in &l.tails {
                for &p in chain {
                    m.s.cur[p].rx += 0.05 * hs;
                }
            }
        }
        rig.struck(&mut m.s.cur, g, raw, k, e.pace);
    }

    fn attack_extras(&self, m: &mut KModel, _rig: &mut GiantRig, g: &mut GiantIn, e: &EState, id: i32, t: f32, age: f32) {
        let k = k_of(g, m);
        let t = stopped("otachi", g, id, t);
        let l = m.lay.clone();
        if id == ga::otachi::SIGHT.id {
            let d = ga::otachi::SIGHT.duration as f32;
            let up = smooth(t / 12.0) * (1.0 - smooth((t - (d - 12.0)) / 12.0));
            m.offset(0, 0.0, -up * 3.0 / k, 0.0);
            m.rotate(l.body, -0.42 * up, 0.0, 0.0);
            m.spread(0.0, 0.32 * up, &l.neck_chain);
            m.rotate(l.head, sin(t * 0.25) * 0.05 * up, sin(t * 0.13) * 0.22 * up, 0.0);
            return;
        }
        if id == ga::otachi::CARRY.id {
            let impact = ga::otachi::CARRY.impact as f32;
            let open = smooth(t / impact);
            m.s.cur[l.right_wing].visible = true;
            m.s.cur[l.left_wing].visible = true;
            m.rotate(l.left_wing, 0.0, 0.0, 1.1 * open);
            m.rotate(l.right_wing, 0.0, 0.0, -1.1 * open);
            if t < impact {
                m.rotate(l.body, -0.35 * open, 0.0, 0.0);
                m.offset(0, 0.0, -open * 2.0 / k, 0.0);
                return;
            }
            let hold = ((t - impact) / 6.0).min(1.0) * (1.0 - smooth((t - impact - 150.0) / 8.0));
            m.rotate(l.left_arm, 0.7 * hold, 0.0, 0.15 * hold);
            m.rotate(l.right_arm, 0.7 * hold, 0.0, -0.15 * hold);
            m.rotate(l.left_forearm, -0.5 * hold, 0.0, 0.0);
            m.rotate(l.right_forearm, -0.5 * hold, 0.0, 0.0);
            m.curl(&l.digits[0], 0.6 * hold);
            m.curl(&l.digits[1], 0.6 * hold);
            return;
        }
        let sp = m.species;
        sp.attack_extras(m, e, id, t, age);
    }

    fn after(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        let gone = g.lost;
        let tail_claw = m.get("tail6");
        m.s.cur[tail_claw].visible = gone & 2 == 0;
        if !e.dead && !e.flying && rig.ready() {
            let id = e.attack_id;
            let dur = attack_of("otachi", id).map_or(1.0, |a| a.duration as f32);
            let lifts = if e.staggered() || matches!(id, 5 | 7 | 8 | 20) { 3 } else { 0 };
            let k = k_of(g, m);
            let grounded = !g.gait.in_air() && !swimming(e);
            rig.stand(&mut m.s.cur, g, age, k, grounded, giant_rig::down(e.attack_t, dur, lifts));
        }
    }
}

// ---- Slattern -------------------------------------------------------------------------------

struct Slattern;

impl Slattern {
    /// Quanto ela se ergue nas patas de tras (`reared`).
    fn reared(e: &EState) -> f32 {
        let id = e.attack_id;
        let Some(a) = attack_of("slattern", id) else { return 0.0 };
        if e.staggered() {
            return 0.0;
        }
        let t = e.attack_t;
        let up = gait::ease(t / 10.0) * (1.0 - gait::ease((t - (a.duration as f32 - 14.0)) / 14.0));
        match id {
            5 | 6 | 8 => 0.85 * up,
            20 => 0.3 * up,
            _ => 0.0,
        }
    }

    /// Anda de quatro: corpo deitado, pescoço e caudas erguidos.
    fn quadruped(m: &mut KModel, quad: f32) {
        let l = m.lay.clone();
        m.rotate(l.body, 0.99 * quad, 0.0, 0.0);
        m.offset(0, 0.0, 16.0 * quad, 0.0);
        m.rotate(l.neck, -0.7 * quad, 0.0, 0.0);
        let neck2 = m.get("neck2");
        m.rotate(neck2, -0.17 * quad, 0.0, 0.0);
        for chain in &l.tails {
            if let Some(&p) = chain.first() {
                m.s.cur[p].rx += -0.78 * quad;
            }
        }
    }

    fn hands_down(e: &EState) -> [f32; 2] {
        let id = e.attack_id;
        let Some(a) = attack_of("slattern", id) else { return [1.0, 1.0] };
        if e.staggered() {
            return [1.0, 1.0];
        }
        let t = e.attack_t;
        let off = if id == attacks::slattern::STOMP.id {
            let impact = attacks::slattern::STOMP.impact as f32;
            if t < impact { gait::ease(t / 6.0) * (1.0 - gait::ease((t - (impact - 3.0)) / 3.0)) } else { 0.0 }
        } else if matches!(id, 1 | 2 | 5 | 6 | 8 | 20) {
            gait::ease(t / 6.0) * (1.0 - gait::ease((t - (a.duration as f32 - 10.0)) / 10.0))
        } else {
            0.0
        };
        [1.0 - off, 1.0 - off]
    }

    fn stomp(m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact = attacks::slattern::STOMP.impact as f32;
        let duration = attacks::slattern::STOMP.duration as f32;
        let raise = gait::coil(t, impact - 7.0, impact);
        let down = gait::drive(t, impact - 7.0, impact, duration, 0.06);
        let shock = gait::kick(t, impact, 8.0);
        m.rotate(l.body, -0.75 * raise + 0.08 * down, 0.0, 0.0);
        m.offset(0, 0.0, -6.0 * raise + 2.0 * shock, 0.0);
        m.rotate(l.left_arm, -1.3 * raise, 0.0, -0.2 * raise);
        m.rotate(l.right_arm, -1.3 * raise, 0.0, 0.2 * raise);
        m.rotate(l.left_forearm, -0.6 * raise, 0.0, 0.0);
        m.rotate(l.right_forearm, -0.6 * raise, 0.0, 0.0);
        m.spread(0.0, 0.45 * raise - 0.15 * down, &l.neck_chain);
        m.rotate(l.jaw, 0.6 * raise + 0.3 * shock, 0.0, 0.0);
        for chain in &l.tails {
            if let Some(&p) = chain.first() {
                m.s.cur[p].rx += 0.25 * raise - 0.1 * shock;
            }
        }
    }

    fn lift(m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact = ga::slattern::LIFT.impact as f32;
        let drop = impact + 96.0;
        let coil = gait::coil(t, impact * 0.75, impact);
        let dart = gait::drive(t, impact * 0.75, impact, ga::slattern::LIFT.duration as f32, 0.1);
        let up = if t < impact { 0.0 } else { smooth((t - impact) / 30.0) * (1.0 - smooth((t - drop) / 10.0)) };
        let shake = if t > impact && t < drop { sin(t * 0.8) * 0.06 * up } else { 0.0 };
        m.rotate(l.body, coil * -0.15 + dart * 0.12 - up * 0.25, shake, 0.0);
        m.spread(shake * 2.0, coil * -0.3 + dart * 0.55 - up * 0.75, &l.neck_chain);
        m.rotate(l.head, dart * 0.2 - up * 0.1, 0.0, 0.0);
        m.rotate(l.jaw, coil * 0.5 + if t < impact { 0.0 } else { 0.1 }, 0.0, 0.0);
    }
}

impl GiantSp for Slattern {
    fn species(&self) -> &'static str {
        "slattern"
    }

    fn setup(&self, m: &KModel) -> GiantRig {
        let fore = fore_of(m, "claw").into_iter().map(|f| f.upright()).collect();
        let mut rig = GiantRig { legs: legs_of(m), fore, parts: body_of(m), ..GiantRig::default() };
        rig.feet = Feet { ankle_up: 7.6, ankle_back: 4.0, toe_ahead: 4.0, wrist_up: 6.0 };
        for (n, out) in [("left_", 1.0f32), ("right_", -1.0)] {
            rig.flesh.push(fl(m, &format!("{n}shin_mass"), 2, out * 0.025, 0.8));
            rig.flesh.push(fl(m, &format!("{n}forearm_mass"), 2, out * 0.03, 1.0));
            rig.flesh.push(fl(m, &format!("{n}cheek"), 1, out * 0.02, 6.0));
        }
        rig.flesh.push(fl(m, "chest", 0, 0.01, 2.4));
        rig.flesh.push(fl(m, "jaw", 0, 0.025, 6.4));
        rig
    }

    fn walking(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        rig.capture(&m.s.cur);
        let l = m.lay.clone();
        let c = clock(g, age, e.pace, m.detail);
        let (raw, dt, reset, k) = (c.raw, c.dt, c.reset, c.k);
        Slattern::quadruped(m, 1.0 - Slattern::reared(e));
        let mv = m.ramp_stride(e, g.gait.moving(), age);
        let run = g.gait.run();
        let tau = g.gait.cycle(c.partial) * TAU;
        let fore_tau = tau - 1.5707964;
        let over_left_hand = cos(fore_tau - 1.8849558);
        let over_left_foot = cos(tau - 2.0106194);
        let crouch = mv * (0.8 + 1.3 * run);
        let drop = if reset { crouch } else { g.motion.drop.to(crouch + (0.6 + 0.6 * run) * mv * cos(2.0 * fore_tau - 0.6), 0.45, 0.7, dt) };
        let sway = if reset { 0.0 } else { g.motion.sway.to(over_left_foot * (1.6 - 0.6 * run) * mv, 0.25, 0.86, dt) };
        m.offset(0, sway / k, (drop + gait::thud(&g.gait, raw, 1.8) * 0.5) / k, 0.0);
        let accel = (g.gait.acceleration() * 3.0).clamp(-0.14, 0.14);
        let lean = if reset { 0.0 } else { g.motion.lean.to((0.03 + 0.03 * mv + 0.12 * run) * mv - accel, 0.13, 0.74, dt) };
        let yaw = if reset { 0.0 } else { g.motion.yaw.to(-cos(fore_tau) * 0.05 * mv, 0.34, 0.76, dt) };
        let roll = if reset { 0.0 } else { g.motion.roll.to(-over_left_hand * 0.06 * mv, 0.3, 0.8, dt) };
        let thud = gait::thud(&g.gait, raw, 3.0);
        m.rotate(l.body, lean + thud * 0.02, yaw, roll);
        let chest = m.get("chest");
        m.rotate(chest, thud * 0.01, 0.0, over_left_hand * 0.025 * mv);
        m.spread(-yaw * 0.9, -(lean + thud * 0.02) * 0.85, &l.neck_chain);
        neck_roll(m, roll * 0.85);
        let sway_t = m.cfg.tail_sway;
        for chain in &l.tails {
            m.chain_swing(chain, 1.0, 0.07 * sway_t * mv, -2.0, tau, 1.0);
            for (i, &p) in chain.iter().enumerate() {
                m.s.cur[p].rx += gait::thud(&g.gait, raw, 4.0 + i as f32 * 1.8) * (0.01 + i as f32 * 0.005);
            }
        }
        rig.struck(&mut m.s.cur, g, raw, k, e.pace);
        let h = hunted(g, e);
        rig.hunting(&mut m.s.cur, g, h, dt, reset, k, 1.8, 0.08);
    }

    fn attack_extras(&self, m: &mut KModel, _rig: &mut GiantRig, g: &mut GiantIn, e: &EState, id: i32, t: f32, age: f32) {
        let t = stopped("slattern", g, id, t);
        let l = m.lay.clone();
        match id {
            3 => Slattern::stomp(m, t),
            6 => {
                let d = ga::slattern::SIGHT.duration as f32;
                let up = smooth(t / 14.0) * (1.0 - smooth((t - (d - 14.0)) / 14.0));
                m.spread(0.0, -0.3 * up, &l.neck_chain);
                m.rotate(l.head, 0.15 * up, sin(t * 0.11) * 0.2 * up, 0.0);
            }
            7 => Slattern::lift(m, t),
            8 => {
                let up = smooth(t / 30.0) * (1.0 - smooth((t - (ga::slattern::CALL.duration as f32 - 16.0)) / 16.0));
                m.rotate(l.body, -0.25 * up, 0.0, 0.0);
                m.spread(0.0, -0.6 * up, &l.neck_chain);
                m.rotate(l.head, -0.3 * up, 0.0, 0.0);
                m.rotate(l.jaw, 0.6 * up + sin(t * 1.3) * 0.05 * up, 0.0, 0.0);
            }
            _ => {
                let sp = m.species;
                sp.attack_extras(m, e, id, t, age);
            }
        }
    }

    fn after(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        let gone = g.lost;
        let left_tail = m.get("ltail1");
        let crown = m.get("left_fork");
        m.s.cur[left_tail].visible = gone & 1 == 0;
        m.s.cur[crown].visible = gone & 2 == 0;
        if e.dead {
            let quad = 1.0 - smooth(e.death_time / 14.0);
            if quad > 0.0 {
                Slattern::quadruped(m, quad);
            }
            return;
        }
        if !swimming(e) && rig.ready() {
            let k = k_of(g, m);
            let grounded = !g.gait.in_air();
            rig.stand(&mut m.s.cur, g, age, k, grounded, Slattern::hands_down(e));
        }
    }
}

// ---- Leatherback ----------------------------------------------------------------------------

struct Leatherback;

impl Leatherback {
    fn pounce_air(e: &EState) -> bool {
        e.attack_id == ga::leatherback::POUNCE.id && {
            let t = e.attack_t;
            let impact = ga::leatherback::POUNCE.impact as f32;
            t >= impact - 14.0 && t < impact
        }
    }

    fn struck(m: &mut KModel, g: &GiantIn, raw: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let a = g.struck_since(raw) / pace;
        if !(0.0..=26.0).contains(&a) {
            return;
        }
        let p = g.struck_power;
        let side = g.struck_side();
        let top = gait::kick(a, 0.0, 16.0) * p;
        let mid = gait::kick(a, 1.0, 22.0) * p;
        let low = gait::kick(a, 2.5, 24.0) * p;
        m.offset(0, side * low * 0.9 / k, low * 2.2 / k, low * 2.8 / k);
        m.rotate(l.body, -mid * 0.15, side * mid * 0.12, side * mid * 0.06);
        m.spread(side * top * 0.4, -top * 0.3, &l.neck_chain);
        m.rotate(l.head, 0.0, 0.0, side * top * 0.12);
        m.rotate(l.jaw, top * 0.3, 0.0, 0.0);
    }

    fn sight(m: &mut KModel, t: f32, k: f32) {
        let l = m.lay.clone();
        let d = ga::leatherback::SIGHT.duration as f32;
        let up = smooth(t / 12.0) * (1.0 - smooth((t - (d - 12.0)) / 12.0));
        m.offset(0, 0.0, -up * 4.0 / k, 0.0);
        m.rotate(l.body, -0.5 * up, 0.0, 0.0);
        m.spread(0.0, 0.38 * up, &l.neck_chain);
        m.rotate(l.head, 0.1 * up + sin(t * 0.25) * 0.04 * up, sin(t * 0.13) * 0.2 * up, 0.0);
        m.rotate(l.jaw, 0.12 * up, 0.0, 0.0);
    }

    fn pounce(m: &mut KModel, t: f32, k: f32) {
        let l = m.lay.clone();
        let impact = ga::leatherback::POUNCE.impact as f32;
        let leap = impact - 14.0;
        let hold = impact + 36.0 + 6.0;
        let end = ga::leatherback::POUNCE.duration as f32;
        let coil = if t < leap { gait::coil(t, leap * 0.8, leap) } else { 0.0 };
        let air = if t >= leap && t < impact { sin((t - leap) / (impact - leap) * std::f32::consts::PI) } else { 0.0 };
        let reach = if t < leap {
            0.0
        } else if t < impact {
            smooth((t - leap) / 5.0)
        } else {
            1.0 - smooth((t - hold) / (end - hold).max(1.0))
        };
        let land = gait::kick(t, impact, 9.0);
        m.offset(0, 0.0, (coil * 3.2 - air * 9.0 + land * 2.6) / k, (-coil * 1.5 + air * 1.5) / k);
        m.rotate(l.body, coil * 0.22 - air * 0.3 + reach * 0.12 + land * 0.06, 0.0, 0.0);
        let hump = m.get("hump");
        m.rotate(hump, coil * 0.1, 0.0, 0.0);
        m.spread(0.0, coil * 0.25 - air * 0.2 + reach * 0.15, &l.neck_chain);
        m.rotate(l.jaw, air * 0.5 + land * 0.4, 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 0 { 1.0 } else { -1.0 };
            let a = if s == 0 { l.left_arm } else { l.right_arm };
            let fa = if s == 0 { l.left_forearm } else { l.right_forearm };
            let mut pound = 0.0;
            if t >= impact && t < hold {
                let beat = (t - impact) / 12.0;
                let phase = beat + if s == 0 { 0.0 } else { 0.5 };
                pound = sin((phase - phase.floor()) * std::f32::consts::PI).max(0.0);
            }
            m.rotate(a, coil * 0.3 - air * 2.1 - reach * 1.1 - pound * 0.9, 0.0, side * (air * 0.35 + reach * 0.15));
            m.rotate(fa, -air * 0.4 - pound * 0.6, 0.0, 0.0);
        }
    }

    fn arms_down(e: &EState) -> [f32; 2] {
        if e.staggered() {
            return [0.0, 0.0];
        }
        let id = e.attack_id;
        let (left, right) = match id {
            1 => (false, true),
            6 => (true, false),
            2 | 5 | 8 | 20 | 7 => (true, true),
            _ => (false, false),
        };
        let t = e.attack_t;
        let duration = attack_of("leatherback", id).map_or(1.0, |a| a.duration as f32);
        let off = smooth(t / 6.0) * (1.0 - smooth((t - (duration - 10.0)) / 10.0));
        [if left { 1.0 - off } else { 1.0 }, if right { 1.0 - off } else { 1.0 }]
    }
}

impl GiantSp for Leatherback {
    fn species(&self) -> &'static str {
        "leatherback"
    }

    fn setup(&self, m: &KModel) -> GiantRig {
        let mut rig = GiantRig { legs: legs_of(m), fore: fore_of(m, "claw"), parts: body_of(m), ..GiantRig::default() };
        rig.feet = Feet { ankle_up: 4.3, ankle_back: 3.3, toe_ahead: 3.5, wrist_up: 6.0 };
        for (n, out) in [("left_", 1.0f32), ("right_", -1.0)] {
            rig.flesh.push(fl(m, &format!("{n}shin_mass"), 2, out * 0.03, 0.6));
            rig.flesh.push(fl(m, &format!("{n}thigh"), 2, out * 0.028, 1.4));
            rig.flesh.push(fl(m, &format!("{n}forearm_mass"), 2, out * 0.035, 0.8));
            rig.flesh.push(fl(m, &format!("{n}forearm_ridge"), 2, out * 0.02, 1.0));
            rig.flesh.push(fl(m, &format!("{n}elbow_fin"), 0, 0.04, 1.2));
            rig.flesh.push(fl(m, &format!("{n}upper_arm"), 2, out * 0.02, 1.8));
            rig.flesh.push(fl(m, &format!("{n}deltoid"), 2, out * 0.035, 2.2));
            rig.flesh.push(fl(m, &format!("{n}trap"), 2, out * 0.024, 2.8));
            rig.flesh.push(fl(m, &format!("{n}pec"), 1, -out * 0.03, 2.6));
            rig.flesh.push(fl(m, &format!("{n}shoulder_fin"), 0, 0.03, 3.2));
            rig.flesh.push(fl(m, &format!("{n}face_plate"), 1, out * 0.03, 4.6));
            rig.flesh.push(fl(m, &format!("{n}crown"), 0, 0.02, 4.8));
        }
        rig.flesh.push(fl(m, "belly", 0, 0.03, 2.4));
        rig.flesh.push(fl(m, "chest", 0, 0.01, 2.6));
        rig.flesh.push(fl(m, "hump", 0, -0.016, 3.4));
        rig.flesh.push(fl(m, "emp_organ", 0, -0.012, 3.8));
        rig.flesh.push(fl(m, "plate1", 0, 0.02, 3.6));
        rig.flesh.push(fl(m, "plate2", 0, 0.022, 4.0));
        rig.flesh.push(fl(m, "plate3", 0, 0.024, 4.4));
        rig.flesh.push(fl(m, "jaw", 0, 0.03, 5.0));
        rig
    }

    fn walking(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        rig.capture(&m.s.cur);
        let l = m.lay.clone();
        let c = clock(g, age, e.pace, m.detail);
        let (raw, dt, reset, k) = (c.raw, c.dt, c.reset, c.k);
        let mv = m.ramp_stride(e, g.gait.moving(), age);
        let run = g.gait.run();
        let tau = g.gait.cycle(c.partial) * TAU;
        let fore_tau = tau - 1.5707964;
        let over_left_fist = cos(fore_tau - 1.8849558);
        let over_left_foot = cos(tau - 2.0106194);
        let lowest = cos(2.0 * fore_tau - 0.6);
        let crouch = mv * (0.9 + 1.6 * run);
        let bob = (0.6 + 0.8 * run) * mv * lowest;
        let drop = if reset { crouch } else { g.motion.drop.to(crouch + bob, 0.5, 0.68, dt) };
        let sway = if reset { 0.0 } else { g.motion.sway.to(over_left_foot * (1.1 - 0.5 * run) * mv, 0.28, 0.85, dt) };
        m.offset(0, sway / k, (drop + gait::thud(&g.gait, raw, 1.5) * 0.4) / k, 0.0);
        let accel = (g.gait.acceleration() * 3.0).clamp(-0.16, 0.16);
        let lean = if reset { 0.0 } else { g.motion.lean.to((0.04 + 0.04 * mv + 0.18 * run) * mv - accel, 0.15, 0.72, dt) };
        let roll = if reset { 0.0 } else { g.motion.roll.to(-over_left_fist * (0.09 - 0.03 * run) * mv, 0.3, 0.78, dt) };
        let yaw = if reset { 0.0 } else { g.motion.yaw.to(-cos(fore_tau) * 0.06 * mv, 0.36, 0.75, dt) };
        let thud_body = gait::thud(&g.gait, raw, 2.5);
        m.rotate(l.body, lean + thud_body * 0.025, yaw, roll);
        let (chest, hump) = (m.get("chest"), m.get("hump"));
        m.rotate(chest, thud_body * 0.012, 0.0, over_left_fist * 0.025 * mv);
        m.rotate(hump, -thud_body * 0.02, 0.0, -over_left_fist * 0.02 * mv);
        m.spread(-yaw * 0.9, -(lean + thud_body * 0.025) * 0.85 + 0.07 * run * mv, &l.neck_chain);
        neck_roll(m, roll * 0.85);
        m.rotate(l.jaw, 0.2 * run * mv + gait::thud(&g.gait, raw, 6.0) * 0.03, 0.0, 0.0);
        let sway_t = m.cfg.tail_sway;
        for chain in &l.tails {
            m.chain_swing(chain, 1.0, 0.06 * sway_t * mv, -2.0, tau, 1.0);
        }
        Leatherback::struck(m, g, raw, k, e.pace);
        let h = hunted(g, e);
        if !reset {
            g.motion.hunt = approach(g.motion.hunt, if h { 1.0 } else { 0.0 }, dt / if h { 44.0 } else { 14.0 });
        }
        if g.motion.hunt > 0.0 {
            let hs = smooth(g.motion.hunt);
            m.offset(0, 0.0, hs * 1.4 / k, 0.0);
            m.rotate(l.body, 0.05 * hs, 0.0, 0.0);
            m.spread(0.0, 0.12 * hs, &l.neck_chain);
            m.rotate(l.head, -0.1 * hs, 0.0, 0.0);
            let (lt, rt) = (m.get("left_trap"), m.get("right_trap"));
            m.rotate(lt, 0.0, 0.0, 0.06 * hs);
            m.rotate(rt, 0.0, 0.0, -0.06 * hs);
        }
    }

    fn attack_extras(&self, m: &mut KModel, _rig: &mut GiantRig, g: &mut GiantIn, e: &EState, id: i32, t: f32, age: f32) {
        let k = k_of(g, m);
        match id {
            7 => Leatherback::sight(m, t, k),
            8 => Leatherback::pounce(m, t, k),
            _ => {
                let sp = m.species;
                sp.attack_extras(m, e, id, t, age);
            }
        }
    }

    fn after(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        let l = m.lay.clone();
        let gone = g.lost;
        let organ = m.get("emp_organ");
        m.s.cur[l.left_forearm].visible = gone & 1 == 0;
        m.s.cur[l.right_forearm].visible = gone & 2 == 0;
        m.s.cur[organ].visible = gone & 4 == 0;
        if e.dead || !rig.ready() || Leatherback::pounce_air(e) {
            return;
        }
        let raw = age;
        let partial = g.partial;
        let k = k_of(g, m);
        let grounded = !g.gait.in_air() && !swimming(e);
        let feet = rig.feet;
        giant_rig::stand(&mut m.s.cur, g, &mut rig.legs, 0, partial, raw, k, feet.ankle_up, feet.ankle_back, feet.toe_ahead, 0.975, grounded, 1.0);
        let mut down = Leatherback::arms_down(e);
        if gone & 1 != 0 {
            down[0] = 0.0;
        }
        if gone & 2 != 0 {
            down[1] = 0.0;
        }
        giant_rig::stand_fore(&mut m.s.cur, g, &mut rig.fore, partial, k, feet.wrist_up, down);
        for s in 0..2 {
            let since = g.gait.since_plant(2 + s, raw);
            let press = if since > 0.0 && since < 20.0 { (-since / 7.0).exp() } else { 0.0 };
            let digits = l.digits[if s == 0 { 1 } else { 0 }].clone();
            m.curl(&digits, 0.2 * press * down[s]);
        }
        for f in &rig.flesh {
            f.apply(&mut m.s.cur, gait::knock(&g.gait, raw, f.delay, 0.62, 6.0));
        }
    }
}

// ---- Knifehead ------------------------------------------------------------------------------

struct Knifehead;

/// As partes so do Knifehead (as do Java, pelo nome).
struct KParts {
    chest: Pt,
    claw: [Pt; 2],
    minor_arm: [Pt; 2],
    minor_forearm: [Pt; 2],
    minor_fingers: [[Pt; 2]; 2],
    toes: [[Pt; 3]; 2],
    toe_claws: [[Pt; 3]; 2],
}

const K_SKID: f32 = 62.0;

impl Knifehead {
    fn parts(m: &KModel) -> KParts {
        let side = |s: usize| if s == 0 { "left_" } else { "right_" };
        KParts {
            chest: m.get("chest"),
            claw: [m.get("left_claw"), m.get("right_claw")],
            minor_arm: [m.get("left_minor_arm"), m.get("right_minor_arm")],
            minor_forearm: [m.get("left_minor_forearm"), m.get("right_minor_forearm")],
            minor_fingers: [0, 1].map(|s| [m.get(&format!("{}minor_finger1", side(s))), m.get(&format!("{}minor_finger2", side(s)))]),
            toes: [0, 1].map(|s| [1, 2, 3].map(|i| m.get(&format!("{}toe{i}", side(s))))),
            toe_claws: [0, 1].map(|s| [1, 2, 3].map(|i| m.get(&format!("{}toe{i}_claw", side(s))))),
        }
    }

    fn arm(m: &KModel, s: usize) -> Pt {
        if s == 0 { m.lay.left_arm } else { m.lay.right_arm }
    }

    fn forearm(m: &KModel, s: usize) -> Pt {
        if s == 0 { m.lay.left_forearm } else { m.lay.right_forearm }
    }

    fn hand(m: &KModel, s: usize) -> Vec<Pt> {
        m.lay.digits[if s == 0 { 1 } else { 0 }].clone()
    }

    fn minors(m: &mut KModel, p: &KParts, s: usize, reach: f32, grip: f32) {
        let side = if s == 1 { 1.0 } else { -1.0 };
        m.rotate(p.minor_arm[s], -0.9 * reach, 0.0, side * 0.35 * reach);
        m.rotate(p.minor_forearm[s], 0.8 * reach, 0.0, 0.0);
        for &d in &p.minor_fingers[s] {
            m.rotate(d, 0.7 * grip - 0.4 * reach * (1.0 - grip), 0.0, 0.0);
        }
    }

    fn thorns(m: &mut KModel, amount: f32, by: f32) {
        let plates = m.lay.plates.clone();
        for (i, &p) in plates.iter().enumerate() {
            m.s.cur[p].rx -= amount * by * (1.0 + i as f32 * 0.2);
        }
    }

    fn tail_lift(m: &mut KModel, amount: f32) {
        let tails = m.lay.tails.clone();
        for chain in &tails {
            for (i, &p) in chain.iter().enumerate() {
                m.s.cur[p].rx -= amount * (0.6 + 0.25 * i as f32);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tail_wave(m: &mut KModel, t: f32, release: f32, impact: f32, duration: f32, cock: f32, through: f32, carry: f32) {
        let Some(tail) = m.lay.tails.first().cloned() else { return };
        let n = tail.len();
        for (i, &p) in tail.iter().enumerate() {
            let lead = (n - 1 - i) as f32 * 1.1;
            m.s.cur[p].ry += gait::coil(t + lead, release, impact) * cock + gait::drive(t + lead, release, impact, duration, carry) * through;
        }
    }

    fn strain(t: f32, release: f32) -> f32 {
        if t < release * 0.6 || t >= release + 1.0 {
            return 0.0;
        }
        let a = if t < release { smooth((t - release * 0.6) / (release * 0.4)) } else { 1.0 - (t - release) };
        a * sin(t * 3.3)
    }

    fn bearing(n: i32, by: f32) -> f32 {
        let h = n.wrapping_mul(734287) ^ ((n as u32) >> 3) as i32;
        ((h & 0xFF) as f32 / 127.5 - 1.0) * by
    }

    fn landed(g: &mut GiantIn, t: f32, at: f32, power: f32, pace: f32) {
        if t >= at {
            g.motion.hit_age = (t - at) * pace;
            g.motion.hit_power = power;
        }
    }

    fn stopped(t: f32, impact: i32, hold: f32, foe: bool) -> f32 {
        if foe { gait::hit_stop(t, impact as f32, hold, 6.0) } else { t }
    }

    fn struck(m: &mut KModel, p: &KParts, g: &GiantIn, raw: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let a = g.struck_since(raw) / pace;
        if !(0.0..=26.0).contains(&a) {
            return;
        }
        let pw = g.struck_power;
        let side = g.struck_side();
        let top = gait::kick(a, 0.0, 16.0) * pw;
        let mid = gait::kick(a, 1.0, 22.0) * pw;
        let low = gait::kick(a, 2.5, 24.0) * pw;
        m.offset(0, side * low * 0.9 / k, low * 2.4 / k, low * 3.0 / k);
        m.rotate(l.body, -mid * 0.17, side * mid * 0.13, side * mid * 0.06);
        m.spread(side * top * 0.42, -top * 0.34, &l.neck_chain);
        m.rotate(l.head, 0.0, 0.0, side * top * 0.14);
        m.rotate(l.jaw, top * 0.32, 0.0, 0.0);
        for s in 0..2 {
            let out = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), mid * 0.18, 0.0, out * mid * 0.2);
            m.rotate(Knifehead::forearm(m, s), -mid * 0.15, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, -top * 0.5);
        }
        let _ = p;
        Knifehead::tail_lift(m, mid * 0.04);
        m.counter_tail(-side * mid * 0.14);
    }

    #[allow(clippy::too_many_arguments)]
    fn staggered(m: &mut KModel, g: &mut GiantIn, e: &EState, age: f32, raw: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let now = e.staggered();
        let w = smooth(g.motion.stagger);
        let base = if now { w - 1.0 } else { w };
        m.rotate(l.body, -0.1 * base, 0.0, if now { -sin(age * 0.6) * 0.1 } else { 0.0 });
        m.rotate(l.neck, 0.35 * base, 0.0, 0.0);
        m.rotate(l.jaw, 0.5 * base, 0.0, 0.0);
        m.rotate(l.right_arm, 0.3 * base, 0.0, 0.2 * base);
        m.rotate(l.left_arm, 0.3 * base, 0.0, -0.2 * base);
        let since = (raw - g.motion.stagger_at) / pace;
        let reel = (-since / 16.0).exp();
        let sway = sin(since * 0.22) * (0.35 + 0.65 * reel);
        m.offset(0, sway * 1.6 * w / k, (3.0 + 1.5 * reel) * w / k, (2.5 + 2.0 * reel) * w / k);
        m.rotate(l.body, w * (0.1 * (1.0 - reel) - 0.12 * reel), sway * 0.06 * w, sway * 0.1 * w);
        m.spread(sway * 0.2 * w, w * (0.12 * (1.0 - reel) - 0.24 * reel), &l.neck_chain);
        m.rotate(l.head, 0.0, 0.0, -sway * 0.14 * w);
        for s in 0..2 {
            let h = Knifehead::hand(m, s);
            m.curl(&h, -0.3 * w);
        }
        Knifehead::tail_lift(m, 0.05 * w);
        if now && since < 24.0 {
            g.motion.hit_age = since * pace;
            g.motion.hit_power = 1.3;
        }
    }

    fn hunting(m: &mut KModel, p: &KParts, g: &GiantIn, e: &EState, w: f32, raw: f32, k: f32, run: f32) {
        let l = m.lay.clone();
        let low = w * (1.0 - run);
        m.offset(0, 0.0, 1.5 * low / k, 0.0);
        m.rotate(p.chest, 0.05 * low, 0.0, 0.0);
        m.spread(0.0, 0.2 * low, &l.neck_chain);
        m.rotate(l.head, -0.16 * low, 0.0, 0.0);
        let id = e.id as i32 as f32;
        let rage = g.motion.rage;
        let pant = 0.5 + 0.5 * sin(raw * 0.05 + id);
        m.rotate(l.jaw, w * (0.08 + 0.06 * pant + 0.18 * rage), 0.0, 0.0);
        Knifehead::thorns(m, w, 0.06 + 0.07 * rage);
        m.spread(0.0, 0.08 * low * rage, &l.neck_chain);
        let span = if rage > 0.5 { 40.0 } else { 74.0 };
        let clock = raw + id * 61.0;
        let n = (clock / span).floor() as i32;
        let u = (clock / span - n as f32) * span;
        let mv = smooth(u / 5.0);
        let stop = if u > 5.0 && u < 9.0 { sin((u - 5.0) / 4.0 * std::f32::consts::PI) * (1.0 - (u - 5.0) / 4.0) * 0.05 } else { 0.0 };
        let lerp = |a: f32, b: f32| a + mv * (b - a);
        let yaw = lerp(Knifehead::bearing(n - 1, 0.3), Knifehead::bearing(n, 0.3)) + stop;
        let pitch = lerp(Knifehead::bearing(n * 3 + 7, 0.14), Knifehead::bearing(n * 3 + 10, 0.14));
        let tilt = lerp(Knifehead::bearing(n * 5 + 3, 0.2), Knifehead::bearing(n * 5 + 8, 0.2));
        m.rotate(l.head, pitch * w, yaw * w, tilt * w);
        for chain in &l.tails {
            m.chain_swing(chain, 1.0, 0.06 * w, -3.0, raw * 0.042, 1.0);
            m.chain_swing(chain, 1.0, 0.05 * w * rage, -3.0, raw * 0.11, 1.0);
        }
        Knifehead::tail_lift(m, 0.025 * low);
        let clench = 0.5 + 0.5 * sin(raw * 0.03 + id * 2.0);
        for s in 0..2 {
            let h = Knifehead::hand(m, s);
            m.curl(&h, (clench * 0.3 - 0.1) * w);
            Knifehead::minors(m, p, s, 0.25 * w, clench * w);
        }
    }

    // ---- golpes ----

    fn slash(m: &mut KModel, p: &KParts, g: &mut GiantIn, t: f32, side: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let s = if side > 0.0 { 1 } else { 0 };
        let o = 1 - s;
        let impact = attacks::knifehead::SLASH.impact as f32;
        let duration = attacks::knifehead::SLASH.duration as f32;
        let release = impact - 5.5;
        let pull = gait::coil(t, release, impact);
        let pull_body = gait::coil(t + 2.0, release, impact);
        let legs = gait::drive(t + 4.0, release, impact, duration, 0.1);
        let core = gait::drive(t + 2.5, release, impact, duration, 0.16);
        let blow = gait::drive(t, release, impact, duration, 0.2);
        let wrist = gait::drive(t - 1.2, release, impact, duration, 0.3);
        let shake = Knifehead::strain(t, release);
        m.offset(0, side * (2.6 * legs - 1.8 * pull_body) / k, (1.0 * pull_body + 4.4 * legs) / k, (2.8 * pull_body - 6.5 * legs) / k);
        m.rotate(0, 0.0, side * (0.2 * pull_body - 0.26 * legs), 0.0);
        m.rotate(l.body, -0.34 * pull_body + 0.3 * core, side * (0.56 * pull_body - 0.7 * core), side * (0.1 * pull_body - 0.14 * core));
        m.rotate(p.chest, -0.08 * pull + 0.1 * core, side * (0.2 * pull - 0.24 * core), 0.0);
        let turn = side * (0.76 * pull_body - 0.26 * legs - 0.94 * core + 0.2 * pull);
        m.spread(-turn * 0.7, 0.2 * pull_body - 0.1 * core + shake * 0.008, &l.neck_chain);
        m.rotate(l.head, 0.08 * pull_body + 0.06 * core, 0.0, 0.0);
        m.rotate(l.jaw, 0.3 * pull + 0.45 * blow * (1.0 - smooth((t - impact) / 8.0)), 0.0, 0.0);
        m.rotate(Knifehead::arm(m, s), pull * -2.05 + blow * -1.0 + shake * 0.012, side * (pull * 0.3 - blow * 0.95), -side * (pull * 0.42 + blow * 0.3));
        m.rotate(Knifehead::forearm(m, s), pull * -1.35 + wrist * -0.18, 0.0, 0.0);
        m.rotate(p.claw[s], pull * 0.5 - wrist * 0.4, 0.0, 0.0);
        let hs = Knifehead::hand(m, s);
        m.curl(&hs, pull * -0.65 + wrist * 0.75 + shake * 0.03);
        m.rotate(Knifehead::arm(m, o), pull * -0.8 + core * 0.7, side * pull * 0.2, -side * core * 0.25);
        m.rotate(Knifehead::forearm(m, o), pull * -0.7 + core * -0.4, 0.0, 0.0);
        let ho = Knifehead::hand(m, o);
        m.curl(&ho, pull * -0.3 + core * 0.35);
        Knifehead::minors(m, p, s, pull * -0.3 + blow * 0.7, blow);
        Knifehead::minors(m, p, o, pull * -0.3 + blow * 0.5, blow);
        m.counter_tail(side * (-0.42 * pull_body + 0.55 * core));
        Knifehead::tail_lift(m, -0.05 * pull_body + 0.03 * core);
        Knifehead::thorns(m, pull, 0.05);
        Knifehead::landed(g, t, impact, 1.0, pace);
    }

    fn bite(m: &mut KModel, p: &KParts, g: &mut GiantIn, t: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let impact = attacks::knifehead::BITE.impact as f32;
        let duration = attacks::knifehead::BITE.duration as f32;
        let release = impact - 4.5;
        let pull = gait::coil(t, release, impact);
        let pull_body = gait::coil(t + 1.5, release, impact);
        let legs = gait::drive(t + 3.0, release, impact, duration, 0.08);
        let core = gait::drive(t + 1.5, release, impact, duration, 0.1);
        let snap = gait::drive(t, release, impact, duration, 0.08);
        let shake = Knifehead::strain(t, release);
        let since = t - impact;
        let wrench = if since > 0.0 && since < 15.0 { sin(since * 0.95) * (1.0 - since / 15.0) } else { 0.0 };
        m.offset(0, 0.0, (1.2 * pull_body + 2.4 * legs) / k, (3.0 * pull_body - 5.5 * legs) / k);
        m.rotate(l.body, -0.2 * pull_body + 0.14 * core, wrench * -0.06, wrench * 0.015);
        m.rotate(p.chest, -0.06 * pull + 0.05 * core, 0.0, 0.0);
        let (n0, nl) = (l.neck_chain[0], l.neck_chain[l.neck_chain.len() - 1]);
        m.rotate(n0, pull * -0.62 + snap * 0.12 + shake * 0.01, wrench * 0.14, 0.0);
        m.rotate(nl, pull * 0.6 + snap * 0.02, wrench * 0.16, 0.0);
        m.rotate(l.head, pull * 0.1 + snap * 0.02, wrench * 0.1, wrench * 0.1);
        let open = if t < impact { smooth(t / release) * (1.0 - smooth((t - (impact - 2.0)) / 2.0)) } else { 0.0 };
        m.rotate(l.jaw, open * 1.2 + if since > 0.0 && since < 10.0 { -0.05 } else { 0.0 }, 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), pull * -0.45 + snap * -1.2, side * (pull * 0.75 - snap * 0.45), 0.0);
            m.rotate(Knifehead::forearm(m, s), pull * -0.5 + snap * -0.8, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, pull * -0.55 + snap * 0.95);
            Knifehead::minors(m, p, s, pull.max(snap), snap);
        }
        Knifehead::tail_lift(m, 0.03 * pull_body - 0.07 * core);
        Knifehead::thorns(m, pull, 0.04);
        Knifehead::landed(g, t, impact, 0.8, pace);
    }

    fn stab(m: &mut KModel, p: &KParts, g: &mut GiantIn, t: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let impact = attacks::knifehead::STAB.impact as f32;
        let duration = attacks::knifehead::STAB.duration as f32;
        let release = impact - 6.0;
        let rear = gait::coil(t, release, impact);
        let rear_body = gait::coil(t + 2.5, release, impact);
        let legs = gait::drive(t + 4.5, release, impact, duration, 0.08);
        let core = gait::drive(t + 3.0, release, impact, duration, 0.1);
        let thrust = gait::drive(t, release, impact, duration, 0.07);
        let shake = Knifehead::strain(t, release);
        let haul = if t > impact + 12.0 { envelope(t, impact + 12.0, impact + 17.0, duration - 7.0, duration) } else { 0.0 };
        let quiver = if t >= impact && t < impact + 12.0 { sin(t * 3.1) * (1.0 - (t - impact) / 12.0) } else { 0.0 };
        m.offset(0, 0.0, (0.6 * rear_body + 4.6 * legs) / k, (4.0 * rear_body - 8.5 * legs) / k);
        m.rotate(l.body, -0.6 * rear_body + 0.36 * core + quiver * 0.006, 0.0, quiver * 0.005);
        m.rotate(p.chest, -0.1 * rear + 0.06 * core, 0.0, 0.0);
        m.spread(shake * 0.012, -0.6 * rear + 0.06 * thrust - 0.14 * haul + shake * 0.012, &l.neck_chain);
        m.rotate(l.head, -0.4 * rear + 0.02 * thrust - 0.1 * haul, 0.0, 0.0);
        m.rotate(l.jaw, 0.6 * rear + 0.12 * thrust, 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), rear * 0.5 + thrust * 0.75 + side * shake * 0.01, side * rear * 0.2, side * (rear * 1.2 + thrust * 0.15));
            m.rotate(Knifehead::forearm(m, s), rear * -0.8 + thrust * 0.3, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, rear * -0.6 + thrust * 0.55 + shake * 0.04);
            Knifehead::minors(m, p, s, -0.3 * thrust + rear * 0.3, thrust);
        }
        Knifehead::tail_lift(m, -0.09 * rear_body + 0.1 * core);
        Knifehead::thorns(m, rear, 0.08);
        Knifehead::landed(g, t, impact, 1.6, pace);
    }

    fn charge(m: &mut KModel, p: &KParts, t: f32, k: f32) {
        let l = m.lay.clone();
        let impact = attacks::knifehead::CHARGE.impact as f32;
        let duration = attacks::knifehead::CHARGE.duration as f32;
        let lower = if t < impact { gait::ease(t / impact) } else { 1.0 };
        let going = if t < impact {
            0.0
        } else if t < K_SKID {
            gait::ease((t - impact) / 6.0)
        } else {
            1.0 - gait::ease((t - K_SKID) / 5.0)
        };
        let skid = if t >= K_SKID { envelope(t, K_SKID, 65.0, duration - 4.0, duration) } else { 0.0 };
        let set = lower * (1.0 - going);
        m.offset(0, 0.0, (set * 3.4 + skid * 3.6) / k, (set * 1.8 + skid * 3.2) / k);
        m.rotate(l.body, set * 0.14 + going * 0.1 - skid * 0.42, 0.0, 0.0);
        m.spread(0.0, lower * 0.16 + going * 0.24 - skid * 0.1, &l.neck_chain);
        m.rotate(l.head, lower * 0.04 + going * 0.1 - skid * 0.06, 0.0, 0.0);
        m.rotate(l.jaw, lower * (0.4 + sin(t * 0.8) * 0.12), 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), set * 0.3 + going * 0.3 - skid * 0.75, 0.0, side * (set * 0.18 + skid * 0.4));
            m.rotate(Knifehead::forearm(m, s), set * -0.4 - skid * 0.2, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, set * 0.5 - skid * 0.5);
            Knifehead::minors(m, p, s, -0.4 * going, going);
        }
        Knifehead::tail_lift(m, -0.04 * lower - 0.03 * going + 0.08 * skid);
        Knifehead::thorns(m, set, 0.05);
    }

    fn tail_sweep(m: &mut KModel, p: &KParts, g: &mut GiantIn, t: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let impact = attacks::knifehead::TAIL.impact as f32;
        let duration = attacks::knifehead::TAIL.duration as f32;
        let release = impact - 7.0;
        let end = impact + 4.0;
        let pull_hips = gait::coil(t + 3.5, release, end);
        let pull_body = gait::coil(t + 2.5, release, end);
        let hips = gait::drive(t + 3.0, release, end, duration, 0.14);
        let core = gait::drive(t + 2.0, release, end, duration, 0.18);
        let shake = Knifehead::strain(t, release);
        m.offset(0, (pull_body - core) * 1.4 / k, (1.8 * pull_body + 3.0 * hips) / k, (core - pull_body) * 1.8 / k);
        m.rotate(0, 0.0, -0.26 * pull_hips + 0.34 * hips, 0.0);
        m.rotate(l.body, 0.06 * pull_body + 0.16 * core, -0.62 * pull_body + 0.95 * core, 0.08 * pull_body - 0.1 * core);
        m.rotate(p.chest, 0.0, -0.14 * pull_body + 0.2 * core, 0.0);
        let turn = -0.88 * pull_body - 0.14 * pull_body + 0.34 * hips + 1.15 * core;
        m.spread(-turn * 0.72, shake * 0.008 - 0.06 * pull_body - 0.1 * core, &l.neck_chain);
        m.rotate(l.jaw, 0.2 * pull_body + 0.3 * core * (1.0 - smooth((t - impact) / 8.0)), 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), pull_body * -0.35 + core * 0.55, 0.0, side * (pull_body * -0.14 + core * 1.0));
            m.rotate(Knifehead::forearm(m, s), pull_body * -0.7 + core * 0.25, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, pull_body * 0.45 - core * 0.45);
            Knifehead::minors(m, p, s, pull_body * 0.3 - core * 0.3, pull_body);
        }
        Knifehead::tail_wave(m, t, release, end, duration, -0.14, 0.24, 0.2);
        Knifehead::tail_lift(m, -0.03 * pull_body - 0.01 * core);
        Knifehead::thorns(m, pull_body, 0.05);
        Knifehead::landed(g, t, impact, 1.3, pace);
    }

    fn roar(m: &mut KModel, p: &KParts, g: &mut GiantIn, t: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let impact = attacks::knifehead::ROAR.impact as f32;
        let duration = attacks::knifehead::ROAR.duration as f32;
        let rear = if t < impact { gait::ease((t - 4.0) / (impact - 6.0)) } else { 1.0 - gait::ease((t - (duration - 24.0)) / 18.0) };
        let bellow = if t < impact - 1.0 { 0.0 } else { envelope(t, impact - 1.0, impact + 1.5, duration - 22.0, duration - 10.0) };
        let sag = if t >= duration - 26.0 { envelope(t, duration - 26.0, duration - 14.0, duration - 9.0, duration) } else { 0.0 };
        let pant = sin((t - (duration - 26.0)) * 0.5) * sag;
        let shake = sin(t * 3.1) * bellow;
        let look = sin((t - impact) * 0.16) * bellow;
        m.offset(0, 0.0, (-0.5 * rear + 3.0 * sag) / k, (3.0 * rear - 2.0 * sag) / k);
        m.rotate(l.body, -0.5 * rear + 0.2 * sag + 0.08 * bellow + shake * 0.007 + pant * 0.018, 0.0, sin(t * 2.3) * bellow * 0.006);
        m.rotate(p.chest, -0.16 * rear - pant * 0.03, 0.0, 0.0);
        m.spread(look * 0.34, -0.55 * rear + 0.28 * bellow + 0.28 * sag, &l.neck_chain);
        m.rotate(l.head, -0.3 * rear + 0.06 * bellow + 0.08 * sag, 0.0, sin(t * 2.7) * bellow * 0.035);
        m.rotate(l.jaw, 0.25 * rear + 1.05 * bellow + 0.22 * sag + pant * 0.05, 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), rear * 0.6 + sag * 0.12 + shake * 0.01, side * rear * 0.2, side * rear * 1.35);
            m.rotate(Knifehead::forearm(m, s), rear * -0.75 + sag * 0.1, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, rear * -0.6 + sag * 0.3 + sin(t * 3.4 + s as f32) * 0.06 * bellow);
            Knifehead::minors(m, p, s, rear * 0.7, 0.0);
        }
        for chain in &l.tails {
            m.chain_wave(chain, 1.0, 0.018 * bellow, 3.0, t * 2.2, 1.0);
        }
        Knifehead::tail_lift(m, -0.09 * rear + 0.03 * sag);
        Knifehead::thorns(m, rear, 0.14);
        Knifehead::landed(g, t, impact, 1.8, pace);
    }

    fn feint(m: &mut KModel, p: &KParts, g: &mut GiantIn, t: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let impact = ga::knifehead::FEINT.impact as f32;
        let duration = ga::knifehead::FEINT.duration as f32;
        let release = impact - 3.5;
        let pull = gait::coil(t, release, impact);
        let legs = gait::drive(t + 2.0, release, impact, duration, 0.06);
        let snap = gait::drive(t, release, impact, duration, 0.05);
        m.offset(0, 0.0, (1.4 * pull + 2.0 * legs) / k, (2.4 * pull - 5.5 * legs) / k);
        m.rotate(l.body, -0.18 * pull + 0.14 * legs, 0.0, 0.0);
        let (n0, nl) = (l.neck_chain[0], l.neck_chain[l.neck_chain.len() - 1]);
        m.rotate(n0, pull * -0.5 + snap * 0.16, 0.0, 0.0);
        m.rotate(nl, pull * 0.46 + snap * 0.02, 0.0, 0.0);
        m.rotate(l.head, pull * 0.06 - snap * 0.04, 0.0, 0.0);
        let open = if t < impact + 1.0 { smooth(t / release) } else { 1.0 - smooth((t - (impact + 1.0)) / 1.5) };
        m.rotate(l.jaw, open * 1.25, 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), pull * -0.3 + snap * -0.6, side * (pull * 0.5 + snap * 0.25), 0.0);
            m.rotate(Knifehead::forearm(m, s), pull * -0.5 + snap * -0.25, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, pull.max(snap) * -0.6);
            Knifehead::minors(m, p, s, pull.max(snap) * 0.7, 0.0);
        }
        Knifehead::tail_lift(m, 0.03 * pull - 0.05 * legs);
        Knifehead::thorns(m, pull.max(snap), 0.09);
        Knifehead::landed(g, t, impact, 0.5, pace);
    }

    fn maul(m: &mut KModel, p: &KParts, g: &mut GiantIn, t: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let impact = ga::knifehead::MAUL.impact as f32;
        let duration = ga::knifehead::MAUL.duration as f32;
        let release = impact - 4.0;
        let pull = gait::coil(t, release, impact);
        let grab = gait::drive(t, release, impact, duration, 0.04);
        let legs = gait::drive(t + 2.0, release, impact, duration, 0.06);
        let since = t - impact;
        let hold_end = 45.0;
        let held = if since > 0.0 && since < hold_end + 6.0 { (since / 3.0).min(1.0) * (1.0 - smooth((since - hold_end) / 6.0)) } else { 0.0 };
        let chew = if held > 0.0 { 0.5 + 0.5 * cos(since * TAU / 10.0) } else { 0.0 };
        let wrench = sin(since * 0.63) * held;
        m.offset(0, wrench * 0.8 / k, (1.2 * pull + 2.8 * legs) / k, (2.2 * pull - 5.0 * legs) / k);
        m.rotate(l.body, -0.2 * pull + 0.18 * legs, wrench * -0.08, wrench * 0.03);
        m.rotate(p.chest, -0.05 * pull + 0.06 * legs, 0.0, 0.0);
        m.spread(wrench * 0.3, -0.14 * pull + 0.1 * grab, &l.neck_chain);
        m.rotate(l.head, 0.06 * grab, wrench * 0.1, wrench * 0.14);
        m.rotate(l.jaw, 0.8 * pull + 0.95 * chew * held, 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), pull * -0.55 + grab * -1.3, side * (pull * 0.8 - grab * 0.5), 0.0);
            m.rotate(Knifehead::forearm(m, s), pull * -0.5 + grab * -0.85, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, pull * -0.6 + grab * 1.0);
            Knifehead::minors(m, p, s, pull.max(grab), grab);
        }
        Knifehead::tail_lift(m, 0.03 * pull - 0.05 * legs);
        m.counter_tail(-wrench * 0.2);
        Knifehead::thorns(m, pull.max(grab), 0.06);
        Knifehead::landed(g, t, impact, 1.0, pace);
    }

    fn sight(m: &mut KModel, p: &KParts, t: f32, k: f32) {
        let l = m.lay.clone();
        let duration = ga::knifehead::SIGHT.duration as f32;
        let up = envelope(t, 3.0, 15.0, duration - 14.0, duration);
        m.offset(0, 0.0, -0.4 * up / k, 1.2 * up / k);
        m.rotate(l.body, -0.22 * up, 0.0, 0.0);
        m.rotate(p.chest, -0.06 * up, 0.0, 0.0);
        m.spread(0.0, -0.14 * up, &l.neck_chain);
        m.rotate(l.head, 0.16 * up, 0.0, 0.0);
        Knifehead::thorns(m, up, 0.1);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), 0.12 * up, 0.0, side * 0.05 * up);
            let h = Knifehead::hand(m, s);
            m.curl(&h, 0.25 * up);
            Knifehead::minors(m, p, s, -0.2 * up, 0.0);
        }
        Knifehead::tail_lift(m, -0.03 * up);
    }

    fn gore(m: &mut KModel, p: &KParts, g: &mut GiantIn, t: f32, k: f32, pace: f32) {
        let l = m.lay.clone();
        let impact = ga::knifehead::GORE.impact as f32;
        let duration = ga::knifehead::GORE.duration as f32;
        let release = impact - 6.0;
        let sink = gait::coil(t, release, impact);
        let sink_body = gait::coil(t + 3.0, release, impact);
        let legs = gait::drive(t + 5.0, release, impact, duration, 0.05);
        let core = gait::drive(t + 3.0, release, impact, duration, 0.07);
        let thrust = gait::drive(t, release, impact, duration, 0.05);
        let shake = Knifehead::strain(t, release);
        let since = t - impact;
        let wrench = if since > 1.0 && since < 24.0 { sin(since * 0.75) * (1.0 - (since - 1.0) / 23.0) } else { 0.0 };
        m.offset(0, 0.0, (6.5 * sink_body + 1.5 * legs) / k, (6.0 * sink_body - 11.0 * legs) / k);
        m.rotate(l.body, 0.32 * sink_body - 0.12 * core + shake * 0.006, wrench * -0.09, wrench * 0.03);
        m.rotate(p.chest, 0.08 * sink - 0.1 * core, 0.0, 0.0);
        let (n0, nl) = (l.neck_chain[0], l.neck_chain[l.neck_chain.len() - 1]);
        m.rotate(n0, 0.22 * sink + 0.04 * thrust, wrench * 0.12, 0.0);
        m.rotate(nl, -0.2 * sink + 0.02 * thrust, wrench * 0.14, 0.0);
        m.rotate(l.head, -0.72 * sink - 0.12 * thrust + shake * 0.01, wrench * 0.1, wrench * 0.14);
        let open = smooth(t / (release * 0.7)) * (1.0 - 0.55 * smooth(since / 4.0));
        m.rotate(l.jaw, open * 1.15, 0.0, 0.0);
        for s in 0..2 {
            let side = if s == 1 { 1.0 } else { -1.0 };
            m.rotate(Knifehead::arm(m, s), sink * 0.55 + thrust * -1.3 + side * shake * 0.008, -side * thrust * 0.42, side * sink * 0.25);
            m.rotate(Knifehead::forearm(m, s), sink * -0.35 + thrust * -0.85, 0.0, 0.0);
            let h = Knifehead::hand(m, s);
            m.curl(&h, sink * -0.5 + thrust * 0.95);
            Knifehead::minors(m, p, s, (sink * 0.5).max(thrust), thrust);
        }
        Knifehead::tail_lift(m, -0.1 * sink_body + 0.1 * core);
        Knifehead::thorns(m, sink.max(thrust), 0.14);
        Knifehead::landed(g, t, impact, 2.2, pace);
    }

    fn guard(m: &mut KModel, p: &KParts, t: f32, k: f32) {
        let l = m.lay.clone();
        let gd = &attacks::knifehead::GUARD;
        let up = envelope(t, 0.0, gd.impact as f32, gd.duration as f32 - 8.0, gd.duration as f32);
        m.offset(0, 0.0, 2.2 * up / k, 2.8 * up / k);
        m.rotate(l.body, -0.1 * up, 0.0, 0.0);
        m.rotate(p.chest, 0.14 * up, 0.0, 0.0);
        m.spread(0.0, -0.2 * up, &l.neck_chain);
        m.rotate(l.head, -1.6 * up, 0.0, 0.0);
        Knifehead::tail_lift(m, 0.06 * up);
        Knifehead::thorns(m, up, 0.08);
    }
}

impl GiantSp for Knifehead {
    fn species(&self) -> &'static str {
        "knifehead"
    }

    fn setup(&self, m: &KModel) -> GiantRig {
        let mut rig = GiantRig { legs: legs_of(m), parts: body_of(m), ..GiantRig::default() };
        rig.feet = Feet { ankle_up: 2.1, ankle_back: 3.66, toe_ahead: 2.0, wrist_up: 0.0 };
        for (n, out) in [("left_", 1.0f32), ("right_", -1.0)] {
            let mut add = |name: &str, axis: u8, amount: f32, delay: f32| rig.flesh.push(fl(m, &format!("{n}{name}"), axis, amount, delay));
            add("shin_mass", 2, out * 0.03, 0.6);
            add("ham", 0, 0.06, 1.2);
            add("thigh", 2, out * 0.028, 1.4);
            add("pec", 1, -out * 0.03, 3.6);
            add("trap", 2, out * 0.022, 4.0);
            add("deltoid", 2, out * 0.032, 4.2);
            add("upper_arm", 2, out * 0.016, 4.6);
            add("shoulder_horn", 0, 0.022, 4.8);
            add("forearm_mass", 2, out * 0.03, 5.6);
            add("forearm_ridge", 2, out * 0.02, 5.8);
            add("forearm_spike1", 0, 0.03, 6.0);
            add("forearm_spike2", 0, 0.03, 6.2);
            add("minor_arm", 0, 0.05, 5.0);
            add("minor_forearm", 0, 0.06, 5.6);
            add("cheek", 1, -out * 0.026, 7.0);
            add("jaw_flare", 1, -out * 0.03, 7.4);
            for i in 1..=5 {
                add(&format!("hump_thorn{i}"), 2, out * 0.03, 3.0 + i as f32 * 0.4);
            }
        }
        for (name, amount, delay) in [
            ("belly", 0.025, 2.4),
            ("scute3", 0.018, 2.6),
            ("scute2", 0.018, 2.9),
            ("scute1", 0.018, 3.2),
            ("hump", -0.016, 3.4),
            ("hump_crest", -0.02, 3.8),
            ("chest", 0.01, 3.2),
            ("crest", 0.006, 7.6),
            ("crest_blade1", 0.012, 8.2),
            ("crest_tip", 0.018, 8.8),
            ("tail1_ridge", 0.02, 5.2),
            ("tail2_ridge", 0.024, 6.4),
            ("tail3_ridge", 0.028, 7.6),
        ] {
            rig.flesh.push(fl(m, name, 0, amount, delay));
        }
        rig
    }

    fn walking(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        rig.capture(&m.s.cur);
        let l = m.lay.clone();
        let p = Knifehead::parts(m);
        let c = clock(g, age, e.pace, m.detail);
        let (raw, dt, reset, k) = (c.raw, c.dt, c.reset, c.k);
        let mv = m.ramp_stride(e, g.gait.moving(), age);
        let run = g.gait.run();
        let tau = g.gait.cycle(c.partial) * TAU;
        let left_ahead = cos(tau);
        let over_left = cos(tau - 2.0106194);
        let lowest = cos(2.0 * tau - 0.7);
        let crouch = mv * (0.75 + 1.5 * run);
        let bob = (0.5 + 0.6 * run) * mv * lowest;
        let drop = if reset { crouch } else { g.motion.drop.to(crouch + bob, 0.5, 0.68, dt) };
        let sway = if reset { 0.0 } else { g.motion.sway.to(over_left * (1.3 - 0.6 * run) * mv, 0.28, 0.85, dt) };
        let thud_hips = gait::thud(&g.gait, raw, 1.5);
        m.offset(0, sway / k, (drop + thud_hips * 0.42) / k, 0.0);
        let accel = (g.gait.acceleration() * 3.0).clamp(-0.18, 0.18);
        let lean = if reset { 0.0 } else { g.motion.lean.to((0.03 + 0.05 * mv + 0.24 * run) * mv - accel, 0.15, 0.72, dt) };
        let yaw = if reset { 0.0 } else { g.motion.yaw.to(-left_ahead * 0.075 * mv, 0.38, 0.75, dt) };
        let roll = if reset { 0.0 } else { g.motion.roll.to(-over_left * 0.06 * mv, 0.32, 0.78, dt) };
        let thud_body = gait::thud(&g.gait, raw, 2.5);
        m.rotate(l.body, lean + thud_body * 0.03, yaw, roll);
        m.rotate(p.chest, thud_body * 0.012, left_ahead * 0.06 * mv, over_left * 0.02 * mv);
        m.spread(-(yaw + left_ahead * 0.06 * mv) * 0.88, -(lean + thud_body * 0.03) * 0.82 + 0.08 * run * mv, &l.neck_chain);
        neck_roll(m, (roll + over_left * 0.02 * mv) * 0.82);
        m.rotate(l.jaw, 0.26 * run * mv + gait::thud(&g.gait, raw, 7.0) * 0.03, 0.0, 0.0);
        let swing = (0.2 + 0.3 * run) * mv;
        let thud_arm = gait::thud(&g.gait, raw, 4.5);
        let thud_fore = gait::thud(&g.gait, raw, 5.5);
        for s in 0..2 {
            let side = if s == 0 { 1.0 } else { -1.0 };
            let (a, f) = if s == 0 { (l.left_arm, l.left_forearm) } else { (l.right_arm, l.right_forearm) };
            let target = side * left_ahead * swing - 0.28 * run * mv;
            let x = if reset { target } else { g.motion.arm[s].to(target, 0.3, 0.7, dt) };
            m.rotate(a, x + thud_arm * 0.05, 0.0, -side * 0.02 * mv);
            let bend = (-x).max(0.0) * 0.75 + 0.5 * run * mv;
            let b = if reset { bend } else { g.motion.elbow[s].to(bend, 0.3, 0.75, dt) };
            m.rotate(f, -b + thud_fore * 0.06, 0.0, 0.0);
            let digits = l.digits[if s == 0 { 1 } else { 0 }].clone();
            m.curl(&digits, x.max(0.0) * 0.5 + 0.15 * run * mv);
        }
        m.rotate(p.minor_arm[1], 0.5 * run * mv, 0.0, -0.2 * run * mv);
        m.rotate(p.minor_arm[0], 0.5 * run * mv, 0.0, 0.2 * run * mv);
        let sway_t = m.cfg.tail_sway;
        for chain in &l.tails {
            m.chain_swing(chain, 1.0, 0.09 * sway_t * mv, -2.0, tau, 1.0);
            m.chain_wave(chain, 2.0, 0.03 * sway_t * mv, 2.0, tau, 1.0);
            for (i, &pt) in chain.iter().enumerate() {
                m.s.cur[pt].rx += gait::thud(&g.gait, raw, 3.5 + i as f32 * 1.8) * (0.012 + i as f32 * 0.006) - 0.03 * run * mv;
            }
        }
        for (i, &pt) in l.plates.iter().enumerate() {
            m.s.cur[pt].rx += sin(2.0 * tau - i as f32 * 0.6) * 0.028 * mv;
        }
        let stunned = e.staggered();
        if stunned && g.motion.stagger <= 0.0 {
            g.motion.stagger_at = raw;
        }
        if reset {
            // o original so le o valor no reset (nao grava)
        } else {
            g.motion.stagger = approach(g.motion.stagger, if stunned { 1.0 } else { 0.0 }, dt / if stunned { 9.0 } else { 26.0 });
        }
        if g.motion.stagger > 0.0 {
            Knifehead::staggered(m, g, e, age, raw, k, e.pace);
        }
        Knifehead::struck(m, &p, g, raw, k, e.pace);
        let h = g.aggressive && e.attack_id == 0 && !stunned;
        if !reset {
            g.motion.hunt = approach(g.motion.hunt, if h { 1.0 } else { 0.0 }, dt / if h { 44.0 } else { 14.0 });
            g.motion.rage = approach(g.motion.rage, if e.enraged { 1.0 } else { 0.0 }, dt / 30.0);
        }
        if g.motion.hunt > 0.0 {
            let w = smooth(g.motion.hunt);
            Knifehead::hunting(m, &p, g, e, w, raw, k, run);
        }
    }

    fn attack_extras(&self, m: &mut KModel, _rig: &mut GiantRig, g: &mut GiantIn, e: &EState, id: i32, t: f32, age: f32) {
        let p = Knifehead::parts(m);
        let k = k_of(g, m);
        let pace = e.pace;
        g.motion.hit_age = -1.0;
        let foe = g.foe_near;
        use attacks::knifehead as kh;
        match id {
            1 => Knifehead::slash(m, &p, g, Knifehead::stopped(t, kh::SLASH.impact, 1.6, foe), 1.0, k, pace),
            7 => Knifehead::slash(m, &p, g, Knifehead::stopped(t, kh::SLASH_LEFT.impact, 1.6, foe), -1.0, k, pace),
            2 => Knifehead::bite(m, &p, g, Knifehead::stopped(t, kh::BITE.impact, 1.6, foe), k, pace),
            3 => Knifehead::stab(m, &p, g, Knifehead::stopped(t, kh::STAB.impact, 2.2, foe), k, pace),
            4 => Knifehead::charge(m, &p, t, k),
            5 => Knifehead::tail_sweep(m, &p, g, Knifehead::stopped(t, kh::TAIL.impact, 1.6, foe), k, pace),
            6 => Knifehead::roar(m, &p, g, t, k, pace),
            8 => Knifehead::feint(m, &p, g, t, k, pace),
            9 => Knifehead::gore(m, &p, g, Knifehead::stopped(t, ga::knifehead::GORE.impact, 3.0, foe), k, pace),
            10 => Knifehead::sight(m, &p, t, k),
            11 => Knifehead::maul(m, &p, g, Knifehead::stopped(t, ga::knifehead::MAUL.impact, 1.2, foe), k, pace),
            20 => {
                let sp = m.species;
                sp.attack_extras(m, e, id, t, age);
                Knifehead::guard(m, &p, t, k);
            }
            12 => m.death_pose(e, t.min(99.0), age),
            13 => m.death_pose(e, (50.0 * (1.0 - smooth(t / ga::knifehead::RISE.duration as f32))).max(0.0), age),
            _ => {
                let sp = m.species;
                sp.attack_extras(m, e, id, t, age);
            }
        }
    }

    fn extras(&self, m: &mut KModel, _rig: &mut GiantRig, _g: &mut GiantIn, e: &EState, age: f32) {
        let l = m.lay.clone();
        let t = (age + e.id as i32 as f32 * 91.0) % 150.0;
        let inn = if t < 70.0 {
            smooth(t / 70.0)
        } else if t < 88.0 {
            1.0
        } else {
            1.0 - smooth((t - 88.0) / 26.0)
        };
        let out = if (88.0..126.0).contains(&t) { envelope(t, 88.0, 94.0, 104.0, 126.0) } else { 0.0 };
        let (chest, belly, hump, rpec, lpec) = (m.get("chest"), m.get("belly"), m.get("hump"), m.get("right_pec"), m.get("left_pec"));
        m.rotate(chest, -inn * 0.03, 0.0, 0.0);
        m.rotate(belly, inn * 0.035, 0.0, 0.0);
        m.rotate(hump, -inn * 0.018, 0.0, 0.0);
        m.rotate(rpec, 0.0, inn * 0.02, 0.0);
        m.rotate(lpec, 0.0, -inn * 0.02, 0.0);
        m.rotate(l.jaw, out * 0.1, 0.0, 0.0);
        for (i, &pt) in l.plates.iter().enumerate() {
            m.s.cur[pt].rx += inn * 0.03 + out * sin((t - 88.0) * 0.9 - i as f32 * 0.7) * 0.018;
        }
    }

    fn after(&self, m: &mut KModel, rig: &mut GiantRig, g: &mut GiantIn, e: &EState, age: f32) {
        let l = m.lay.clone();
        let gone = g.lost;
        m.s.cur[l.left_forearm].visible = gone & 1 == 0;
        m.s.cur[l.right_forearm].visible = gone & 2 == 0;
        let tail_end = m.get("tail3");
        m.s.cur[tail_end].visible = gone & 4 == 0;
        if e.dead || !rig.legs[0].is_ready() {
            return;
        }
        let p = Knifehead::parts(m);
        let raw = age;
        let partial = g.partial;
        let k = k_of(g, m);
        let id = e.attack_id;
        let grounded = !g.gait.in_air() && !swimming(e) && id != ga::knifehead::FALLEN.id && id != ga::knifehead::RISE.id;
        let feet = rig.feet;
        let fts = giant_rig::stand(&mut m.s.cur, g, &mut rig.legs, 0, partial, raw, k, feet.ankle_up, feet.ankle_back, feet.toe_ahead, 0.975, grounded, 1.0);
        for s in 0..2 {
            let f = fts[s];
            let side = if s == 0 { 1.0 } else { -1.0 };
            let since = g.gait.since_plant(s, raw);
            let splay = if since > 0.0 && since < 22.0 && f.swing <= 0.0 { (-since / 8.0).exp() } else { 0.0 };
            let lifted = f.pitch.max(0.0) + smooth(f.swing / 0.25) * (1.0 - smooth((f.swing - 0.7) / 0.3)) * 0.5;
            for i in 0..3 {
                let fan = (i as f32 - 1.0) * side;
                m.rotate(p.toes[s][i], -f.pitch.max(0.0) * 1.1 + lifted * 0.55 - splay * 0.08, fan * (0.14 * splay - 0.05 * lifted), 0.0);
                m.rotate(p.toe_claws[s][i], lifted * 0.3 + splay * 0.22, 0.0, 0.0);
            }
        }
        let taken = g.struck_since(raw);
        if g.motion.hit_age < 0.0 && taken < 24.0 {
            g.motion.hit_age = taken;
            g.motion.hit_power = g.struck_power * 1.3;
        }
        for f in &rig.flesh {
            let mut wave = gait::knock(&g.gait, raw, f.delay, 0.62, 6.0);
            if g.motion.hit_age >= 0.0 {
                let a = g.motion.hit_age - (8.0 - f.delay) * 0.6;
                if a > 0.0 && a < 24.0 {
                    wave += g.motion.hit_power * 1.6 * sin(a * 0.62) * (-a / 6.0).exp();
                }
            }
            f.apply(&mut m.s.cur, wave);
        }
        if e.attack_id == 0 {
            g.motion.hit_age = -1.0;
        }
    }
}
