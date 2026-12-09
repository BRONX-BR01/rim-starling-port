// Gerado por rim-gen/gen_species.py a partir de LeatherbackModel.java; ajustado a mao.
#![allow(unused_variables, unused_mut, clippy::all)]
use crate::anim::*;
use crate::attacks;
use std::f32::consts::PI;

const CORE_LEAD: f32 = 3.0;

pub struct LeatherbackSp {
    right_face_plate: Pt,
    left_face_plate: Pt,
    right_claw: Pt,
    left_claw: Pt,
    ribs: Vec<Pt>,
}

impl LeatherbackSp {
    pub fn new(s: &Skel) -> Self {
        LeatherbackSp {
            right_face_plate: s.get("right_face_plate"),
            left_face_plate: s.get("left_face_plate"),
            right_claw: s.get("right_claw"),
            left_claw: s.get("left_claw"),
            ribs: (1..=5).map(|i| s.get(&format!("emp_rib{}", i))).collect(),
        }
    }

    fn flare_face(&self, m: &mut KModel, amount: f32) {
        let l = m.lay.clone();
        m.rotate(self.right_face_plate, 0.0, 0.75 * amount, 0.0);
        m.rotate(self.left_face_plate, 0.0, -0.75 * amount, 0.0);
    }

    fn swipe(&self, m: &mut KModel, t: f32, side: i32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::leatherback::SWIPE.impact as f32);
        let duration: f32 = (attacks::leatherback::SWIPE.duration as f32);
        let release: f32 = impact - 8.0;
        let wind: f32 = draw_back(t, release, impact);
        let strike: f32 = blow(t, release, impact, duration, 0.2);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.12);
        let arm = if side > 0 { l.right_arm } else { l.left_arm };
        let other = if side > 0 { l.left_arm } else { l.right_arm };
        m.rotate(l.body, core_wind * -0.22 + core * 0.12, (side as f32) * (core_wind * 0.4 - core * 0.55), (side as f32) * (core_wind * 0.12 - core * 0.1));
        m.lift(l.body, (side as f32) * core_wind * 1.5, -core_wind * 1.5 + core * 1.4, 0.0);
        m.sink(core_wind * 0.3 + core * 0.7);
        m.rotate(arm, wind * -1.5 + strike * -1.2, (side as f32) * (wind * 0.2 - strike * 0.9), (side as f32) * (wind * 0.9 - strike * 0.25));
        m.rotate(if side > 0 { l.right_forearm } else { l.left_forearm }, wind * -0.5 + strike * -0.1, 0.0, 0.0);
        m.rotate(if side > 0 { self.right_claw } else { self.left_claw }, wind * 0.3 - strike * 0.3, 0.0, 0.0);
        m.curl(&l.digits[if side > 0 { 0 } else { 1 }], wind * -0.8 + strike * 1.0);
        m.rotate(other, core_wind * 0.15 + core * 0.25, 0.0, ((-side) as f32) * (core_wind * 0.12));
        m.rotate(if side > 0 { l.left_forearm } else { l.right_forearm }, -core * 0.15, 0.0, 0.0);
        m.rotate(l.jaw, wind * 0.4 + strike * 0.2, 0.0, 0.0);
        m.rotate(l.neck, 0.0, ((-side) as f32) * (core_wind * 0.25 - core * 0.3), 0.0);
        m.counter_tail((side as f32) * (-core_wind * 0.2 + core * 0.3));
    }

    fn smash(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::leatherback::SMASH.impact as f32);
        let duration: f32 = (attacks::leatherback::SMASH.duration as f32);
        let release: f32 = impact - 9.0;
        let rise: f32 = draw_back(t, release, impact);
        let drop: f32 = blow(t, release, impact, duration, 0.08);
        let core_rise: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.06);
        m.rotate(l.body, core_rise * -0.7 + core * 0.25, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_rise * 5.0 + core * 2.0, 0.0);
        m.sink(-core_rise * 0.2 + core * 1.2);
        m.rotate(l.right_leg, core_rise * 0.35 - core * 0.15, 0.0, 0.0);
        m.rotate(l.left_leg, core_rise * 0.35 - core * 0.15, 0.0, 0.0);
        m.rotate(l.right_arm, rise * -2.6 + drop * -0.6, 0.0, rise * 0.25);
        m.rotate(l.left_arm, rise * -2.6 + drop * -0.6, 0.0, -rise * 0.25);
        m.rotate(l.right_forearm, rise * -0.6 - drop * 0.3, 0.0, 0.0);
        m.rotate(l.left_forearm, rise * -0.6 - drop * 0.3, 0.0, 0.0);
        m.curl(&l.digits[0], rise * 0.6 + drop * 0.6);
        m.curl(&l.digits[1], rise * 0.6 + drop * 0.6);
        m.rotate(l.neck, core_rise * -0.35 + core * 0.25, 0.0, 0.0);
        m.rotate(l.jaw, rise * 0.7 + drop * 0.2, 0.0, 0.0);
        
        for chain in l.tails.iter() {
            
            for &p in chain.iter() {
                m.s.cur[p].rx += (core_rise * 0.25 - core * 0.15) / (chain.len() as f32) * 2.0;
            }
        }
    }

    fn emp(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::leatherback::EMP.impact as f32);
        let duration: f32 = (attacks::leatherback::EMP.duration as f32);
        let rear: f32 = if t < impact { smooth(t / impact) } else { held_blow(t, impact - 6.0, impact, duration) };
        let jolt: f32 = blow(t, impact - 3.0, impact, duration, 0.1);
        m.rotate(l.body, rear * -0.5 + jolt * 0.2, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 3.0, 0.0);
        m.rotate(l.right_arm, rear * -0.6 - jolt * 0.2, 0.0, rear * 1.0);
        m.rotate(l.left_arm, rear * -0.6 - jolt * 0.2, 0.0, -rear * 1.0);
        m.rotate(l.right_forearm, rear * -0.3, 0.0, 0.0);
        m.rotate(l.left_forearm, rear * -0.3, 0.0, 0.0);
        m.curl(&l.digits[0], rear * -0.6);
        m.curl(&l.digits[1], rear * -0.6);
        m.rotate(l.neck, rear * -0.5 + jolt * 0.15, 0.0, 0.0);
        m.rotate(l.head, rear * -0.3, 0.0, 0.0);
        m.rotate(l.jaw, rear * 0.6 + jolt * 0.4, 0.0, 0.0);
        if t < impact {
            let charge: f32 = t / impact;
            m.rotate(l.body, 0.0, 0.0, (age * 1.4).sin() * 0.05 * charge);
            m.rotate(l.head, 0.0, (age * 1.1).sin() * 0.06 * charge, 0.0);
            for i in 0..self.ribs.len() {
                let open: f32 = smooth(charge * 1.5 - (i as f32) * 0.1);
                m.lift(self.ribs[i], 0.0, -2.2 * open, 0.0);
                m.rotate(self.ribs[i], (if i % 2 == 0 { 0.12 } else { -0.12 }) * open + (age * 2.5 + (i as f32)).sin() * 0.02 * open, 0.0, 0.0);
            }
            self.flare_face(m, charge);
        } else if t < impact + 5.0 {
            let k: f32 = 1.0 - (t - impact) / 5.0;
            for &rib in &self.ribs {
                m.lift(rib, 0.0, 0.8 * k, 0.0);
            }
            self.flare_face(m, k);
        }
    }

    fn charge(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let mut lower: f32;
        let impact: f32 = (attacks::leatherback::CHARGE.impact as f32);
        let duration: f32 = (attacks::leatherback::CHARGE.duration as f32);
        let run_end: f32 = 54.0;
        lower = if t < impact { draw_back(t, impact - 3.0, impact + 20.0) } else { 1.0 }; let f: f32 = lower;
        let run: f32 = if t < impact { 0.0 } else { (if t < run_end { smooth((t - impact) / 6.0) } else { 1.0 - smooth((t - run_end) / 5.0) }) };
        let skid: f32 = if t >= run_end { envelope(t, run_end, run_end + 3.0, duration - 5.0, duration) } else { 0.0 };
        m.sink(lower * 0.4 * (1.0 - run) + skid * 0.8);
        m.rotate(l.body, lower * 0.15 + run * 0.1 + skid * 0.12, 0.0, 0.0);
        m.rotate(l.neck, lower * 0.3, 0.0, 0.0);
        m.rotate(l.jaw, lower * 0.4, 0.0, 0.0);
        if run > 0.0 {
            let g: f32 = age * 0.5;
            let wr: f32 = g - 0.35 * (g).sin();
            let c: f32 = (wr).cos();
            m.rotate(l.right_arm, -c * 0.75 * run, 0.0, 0.0);
            m.rotate(l.left_arm, c * 0.75 * run, 0.0, 0.0);
            m.rotate(l.right_forearm, f32::max(0.0, -(wr).sin()) * -0.5 * run, 0.0, 0.0);
            m.rotate(l.left_forearm, f32::max(0.0, (wr).sin()) * -0.5 * run, 0.0, 0.0);
            m.rotate(l.right_leg, (wr + 0.8).cos() * 0.6 * run, 0.0, 0.0);
            m.rotate(l.left_leg, -(wr + 0.8).cos() * 0.6 * run, 0.0, 0.0);
            m.lift(l.body, 0.0, (0.5 + f32::abs((wr).sin()) * 1.6) * run, 0.0);
            m.rotate(l.body, (wr * 2.0).sin() * 0.04 * run, 0.0, 0.0);
        }
        if skid > 0.0 {
            m.rotate(l.right_arm, -0.35 * skid, 0.0, 0.1 * skid);
            m.rotate(l.left_arm, -0.35 * skid, 0.0, -0.1 * skid);
        }
    }

    fn roar(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::leatherback::ROAR.impact as f32);
        let duration: f32 = (attacks::leatherback::ROAR.duration as f32);
        let rear: f32 = if t < impact { draw_back(t, impact - 7.0, impact) * 0.4 + smooth(t / impact) * 0.6 } else { held_blow(t, impact - 7.0, impact, duration) };
        let open: f32 = held_blow(t, impact - 5.0, impact, duration);
        m.rotate(l.body, rear * -0.55, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 3.0, 0.0);
        m.rotate(l.right_leg, rear * 0.25, 0.0, 0.0);
        m.rotate(l.left_leg, rear * 0.25, 0.0, 0.0);
        m.rotate(l.neck, rear * -0.5, 0.0, 0.0);
        m.rotate(l.head, rear * -0.3, 0.0, open * (age * 1.6).sin() * 0.06);
        m.rotate(l.jaw, open * 1.0, 0.0, 0.0);
        self.flare_face(m, rear);
        let beat: f32 = open * (age * 1.2).sin() * 0.45;
        m.rotate(l.right_arm, rear * -0.9 + beat, 0.0, rear * 0.5);
        m.rotate(l.left_arm, rear * -0.9 - beat, 0.0, -rear * 0.5);
        m.rotate(l.right_forearm, rear * -0.6, 0.0, 0.0);
        m.rotate(l.left_forearm, rear * -0.6, 0.0, 0.0);
        m.curl(&l.digits[0], rear * 0.6);
        m.curl(&l.digits[1], rear * 0.6);
        for i in 0..l.plates.len() {
            m.rotate(l.plates[i], rear * -0.25, 0.0, 0.0);
        }
    }

}

impl Species for LeatherbackSp {
    fn attack_extras(&self, m: &mut KModel, e: &EState, attack_id: i32, t: f32, age: f32) {
        let l = m.lay.clone();
        match attack_id {
            1 => {
                self.swipe(m, t, 1);
            }
            6 => {
                self.swipe(m, t, -1);
            }
            2 => {
                self.smash(m, t);
            }
            3 => {
                self.emp(m, t, age);
            }
            4 => {
                self.charge(m, t, age);
            }
            5 => {
                self.roar(m, t, age);
            }
            20 => {
                let k: f32 = m.guard_up(attacks::leatherback::GUARD.impact, attacks::leatherback::GUARD.duration, t);
                m.cross_guard(k, 1.13, 0.96, 0.44, 0.87);
            }
            _ => {}
        }
    }
    fn timing(&self, id: i32) -> Option<AtkTiming> {
        let a = attacks::leatherback::ATTACKS.iter().copied().chain(attacks::leatherback::GUARD_MOVE).find(|a| a.id == id)?;
        Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
    }
}

pub fn cfg() -> Cfg {
    Cfg {
        quadruped: true,
        stride: 0.45,
        arm_swing: 0.5,
        tail_sway: 0.5,
        sink_drop: 1.54,
        death: ["body:-26,0,0;neck*:-30,0,0;head:-12,0,0;jaw:50,0,0;right_arm:-75,0,25;left_arm:-75,0,-25;right_forearm:-30,0,0;left_forearm:-30,0,0;right_leg:18,0,0;left_leg:18,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:-3,0,0;right_face_plate:0,40,0;left_face_plate:0,-40,0", "body:10,0,0;neck*:30,0,0;head:14,0,0;jaw:36,0,0;right_arm:-28,0,12;left_arm:-28,0,-12;right_forearm:60,0,0;left_forearm:60,0,0;right_leg:-30,0,8;left_leg:-30,0,-8;right_shin:60,0,0;left_shin:60,0,0;tail*:3,0,0;root:0,0,0@0,8,0;right_face_plate:0,20,0;left_face_plate:0,-20,0", "root:55,0,6@0,4,10;right_leg:30,0,25;right_shin:-10,0,0;right_foot:70,0,0;left_leg:20,0,-35;left_shin:30,0,0;left_foot:60,0,0;right_arm:-115,0,-45;right_forearm:-20,0,0;left_arm:-95,0,-75;left_forearm:-30,0,0;fingers*:30,0,0;neck:-60,0,0;head:-15,0,30;jaw:35,0,0;right_face_plate:0,25,0;left_face_plate:0,-15,0;tail1:20,0,0"],
        ..Cfg::default()
    }
}

/* CTOR JAVA:
        super(root, new String[0]);
        this.quadruped = true;
        this.stride = 0.45f;
        this.armSwing = 0.5f;
        this.tailSway = 0.5f;
        this.sinkDrop = 1.54f;
        this.ribs = new ModelPart[5];
        for (int i = 0; i < this.ribs.length; ++i) {
            this.ribs[i] = this.get("emp_rib" + (i + 1));
        }
        this.rightFacePlate = this.get("right_face_plate");
        this.leftFacePlate = this.get("left_face_plate");
        this.rightClaw = this.get("right_claw");
        this.leftClaw = this.get("left_claw");
        this.death("body:-26,0,0;neck*:-30,0,0;head:-12,0,0;jaw:50,0,0;right_arm:-75,0,25;left_arm:-75,0,-25;right_forearm:-30,0,0;left_forearm:-30,0,0;right_leg:18,0,0;left_leg:18,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:-3,0,0;right_face_plate:0,40,0;left_face_plate:0,-40,0", "body:10,0,0;neck*:30,0,0;head:14,0,0;jaw:36,0,0;right_arm:-28,0,12;left_arm:-28,0,-12;right_forearm:60,0,0;left_forearm:60,0,0;right_leg:-30,0,8;left_leg:-30,0,-8;right_shin:60,0,0;left_shin:60,0,0;tail*:3,0,0;root:0,0,0@0,8,0;right_face_plate:0,20,0;left_face_plate:0,-20,0", "root:55,0,6@0,4,10;right_leg:30,0,25;right_shin:-10,0,0;right_foot:70,0,0;left_leg:20,0,-35;left_shin:30,0,0;left_foot:60,0,0;right_arm:-115,0,-45;right_forearm:-20,0,0;left_arm:-95,0,-75;left_forearm:-30,0,0;fingers*:30,0,0;neck:-60,0,0;head:-15,0,30;jaw:35,0,0;right_face_plate:0,25,0;left_face_plate:0,-15,0;tail1:20,0,0");
*/
