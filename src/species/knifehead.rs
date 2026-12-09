// Gerado por rim-gen/gen_species.py a partir de KnifeheadModel.java; ajustado a mao.
#![allow(unused_variables, unused_mut, clippy::all)]
use crate::anim::*;
use crate::attacks;
use std::f32::consts::PI;

const SLASH_SPAN: f32 = 8.0;
const CORE_LEAD: f32 = 3.0;

pub struct KnifeheadSp {
    right_claw: Pt,
    left_claw: Pt,
    right_minor_arm: Pt,
    left_minor_arm: Pt,
    right_minor_forearm: Pt,
    left_minor_forearm: Pt,
    minor_fingers: Vec<Pt>,
}

impl KnifeheadSp {
    pub fn new(s: &Skel) -> Self {
        KnifeheadSp {
            right_claw: s.get("right_claw"),
            left_claw: s.get("left_claw"),
            right_minor_arm: s.get("right_minor_arm"),
            left_minor_arm: s.get("left_minor_arm"),
            right_minor_forearm: s.get("right_minor_forearm"),
            left_minor_forearm: s.get("left_minor_forearm"),
            minor_fingers: vec![s.get("right_minor_finger1"), s.get("right_minor_finger2"), s.get("left_minor_finger1"), s.get("left_minor_finger2")],
        }
    }

    fn crest_guard(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let k: f32 = m.guard_up(attacks::knifehead::GUARD.impact, attacks::knifehead::GUARD.duration, t);
        m.cross_guard(k, 1.2, 0.5, 0.9, 0.25);
        m.rotate(self.right_minor_arm, 0.5 * k, 0.0, -0.3 * k);
        m.rotate(self.left_minor_arm, 0.5 * k, 0.0, 0.3 * k);
        for i in 0..l.plates.len() {
            m.rotate(l.plates[i], 0.18 * k, 0.0, 0.0);
        }
    }

    fn knuckle_rest(&self, m: &mut KModel, e: &EState, k: f32, age: f32) {
        let l = m.lay.clone();
        if k <= 0.001 {
            return;
        }
        let phase: f32 = (e.id as f32) * 0.9;
        let shift: f32 = (age * 0.045 + phase).sin();
        let lift_r: f32 = smooth((shift - 0.7) / 0.3) * k;
        let lift_l: f32 = smooth((-shift - 0.7) / 0.3) * k;
        m.sink(0.5 * k);
        m.rotate(l.body, 0.244 * k, 0.0, -shift * 0.015 * k);
        m.spread(0.0, -0.18 * k, &l.neck_chain);
        m.rotate(l.head, -0.06 * k, 0.0, 0.0);
        m.rotate(l.right_arm, -0.175 * k - lift_r * 0.25, 0.0, -0.07 * k);
        m.rotate(l.left_arm, -0.175 * k - lift_l * 0.25, 0.0, 0.07 * k);
        m.rotate(l.right_forearm, 0.489 * k - lift_r * 0.35, 0.0, 0.0);
        m.rotate(l.left_forearm, 0.489 * k - lift_l * 0.35, 0.0, 0.0);
        m.rotate(self.right_claw, -0.524 * k + lift_r * 0.3, 0.0, 0.0);
        m.rotate(self.left_claw, -0.524 * k + lift_l * 0.3, 0.0, 0.0);
        m.curl(&l.digits[0], -0.15 * k + lift_r * 0.6 + (age * 0.09 + phase).sin() * 0.05 * k);
        m.curl(&l.digits[1], -0.15 * k + lift_l * 0.6 + (age * 0.083 + phase + 1.3).sin() * 0.05 * k);
        m.rotate(self.right_minor_arm, 0.3 * k, 0.0, -0.15 * k);
        m.rotate(self.left_minor_arm, 0.3 * k, 0.0, 0.15 * k);
    }

    fn minor_arms(&self, m: &mut KModel, reach: f32, grip: f32) {
        let l = m.lay.clone();
        m.rotate(self.right_minor_arm, -0.9 * reach, 0.0, 0.35 * reach);
        m.rotate(self.left_minor_arm, -0.9 * reach, 0.0, -0.35 * reach);
        m.rotate(self.right_minor_forearm, 0.8 * reach, 0.0, 0.0);
        m.rotate(self.left_minor_forearm, 0.8 * reach, 0.0, 0.0);
        for &d in &self.minor_fingers {
            m.rotate(d, 0.7 * grip - 0.4 * reach * (1.0 - grip), 0.0, 0.0);
        }
    }

    fn slash(&self, m: &mut KModel, t: f32, side: i32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::knifehead::SLASH.impact as f32);
        let duration: f32 = (attacks::knifehead::SLASH.duration as f32);
        let release: f32 = impact - 8.0;
        let wind: f32 = draw_back(t, release, impact);
        let strike: f32 = blow(t, release, impact, duration, 0.2);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.12);
        let arm = if side > 0 { l.right_arm } else { l.left_arm };
        let other = if side > 0 { l.left_arm } else { l.right_arm };
        m.rotate(l.body, core_wind * -0.14 + core * 0.24, (side as f32) * (core_wind * 0.38 - core * 0.55), (side as f32) * (core_wind * 0.05 - core * 0.06));
        m.lift(l.body, 0.0, -core_wind * 0.6 + core * 1.2, 0.0);
        m.sink(core_wind * 0.4 + core * 0.9);
        m.counter_tail((side as f32) * (-core_wind * 0.25 + core * 0.35));
        m.rotate(arm, wind * -1.9 + strike * -0.85, (side as f32) * (wind * 0.3 - strike * 0.85), (side as f32) * (wind * 0.95 - strike * 0.35));
        m.rotate(if side > 0 { l.right_forearm } else { l.left_forearm }, wind * -0.7 + strike * -0.15, 0.0, 0.0);
        m.rotate(if side > 0 { self.right_claw } else { self.left_claw }, wind * 0.45 - strike * 0.35, 0.0, 0.0);
        m.rotate(other, wind * -0.3 + strike * 0.4, 0.0, ((-side) as f32) * (wind * 0.1 + strike * 0.25));
        m.rotate(if side > 0 { l.left_forearm } else { l.right_forearm }, wind * -0.35 + strike * 0.2, 0.0, 0.0);
        m.curl(&l.digits[if side > 0 { 1 } else { 0 }], wind * 0.3 - strike * 0.35);
        m.rotate(if side > 0 { l.left_leg } else { l.right_leg }, core_wind * 0.12 - core * 0.15, 0.0, 0.0);
        m.rotate(l.jaw, wind * 0.25 + strike * 0.35, 0.0, 0.0);
        m.rotate(l.neck, 0.0, ((-side) as f32) * (core_wind * 0.25 - core * 0.3), 0.0);
        let fingers: &str = if side > 0 { "right_finger" } else { "left_finger" };
        for i in 1..=4 {
            m.rotate(m.get(&format!("{}{}", fingers, i)), wind * -0.5 + strike * 0.8, if i == 4 { (side as f32) * wind * -0.5 } else { 0.0 }, 0.0);
        }
        self.minor_arms(m, strike * 0.5, strike);
    }

    fn bite(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::knifehead::BITE.impact as f32);
        let duration: f32 = (attacks::knifehead::BITE.duration as f32);
        let release: f32 = impact - 7.0;
        let wind: f32 = draw_back(t, release, impact);
        let lunge: f32 = blow(t, release, impact, duration, 0.06);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.05);
        m.rotate(l.body, core_wind * -0.2 + core * 0.2, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_wind * 0.6 + core * 1.0, 0.0);
        m.sink(core_wind * 0.3 + core * 0.5);
        m.rotate(l.neck, wind * -0.5 + lunge * 0.24, 0.0, 0.0);
        m.rotate(l.head, wind * -0.28 + lunge * 0.04, 0.0, 0.0);
        let gape: f32 = if t < impact { f32::max(wind, lunge) } else { 0.0 };
        m.rotate(l.jaw, gape * 1.0, 0.0, 0.0);
        m.rotate(l.right_arm, wind * -0.3 + lunge * -0.55, 0.0, wind * 0.45 - lunge * 0.15);
        m.rotate(l.left_arm, wind * -0.3 + lunge * -0.55, 0.0, -wind * 0.45 + lunge * 0.15);
        m.rotate(l.right_forearm, wind * -0.3 + lunge * -0.45, 0.0, 0.0);
        m.rotate(l.left_forearm, wind * -0.3 + lunge * -0.45, 0.0, 0.0);
        m.curl(&l.digits[0], wind * -0.5 + lunge * 0.9);
        m.curl(&l.digits[1], wind * -0.5 + lunge * 0.9);
        m.rotate(l.right_leg, -core * 0.2, 0.0, 0.0);
        m.rotate(l.left_leg, core * 0.15, 0.0, 0.0);
        self.minor_arms(m, f32::max(wind, lunge), lunge);
    }

    fn stab(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::knifehead::STAB.impact as f32);
        let duration: f32 = (attacks::knifehead::STAB.duration as f32);
        let release: f32 = impact - 8.0;
        let rear: f32 = draw_back(t, release, impact);
        let thrust: f32 = blow(t, release, impact, duration, 0.08);
        let core_rear: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.06);
        m.rotate(l.body, core_rear * -0.45 + core * 0.36, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_rear * 2.0 + core * 1.6, 0.0);
        m.sink(-core_rear * 0.25 + core * 1.0);
        m.rotate(l.neck, rear * -0.55 + thrust * 0.3, 0.0, 0.0);
        m.rotate(l.head, rear * -0.35 + thrust * 0.12, 0.0, 0.0);
        m.rotate(l.jaw, rear * 0.5, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.5 + thrust * 0.45, 0.0, rear * 0.6);
        m.rotate(l.left_arm, rear * -0.5 + thrust * 0.45, 0.0, -rear * 0.6);
        m.rotate(l.right_forearm, rear * -0.55 + thrust * 0.25, 0.0, 0.0);
        m.rotate(l.left_forearm, rear * -0.55 + thrust * 0.25, 0.0, 0.0);
        m.curl(&l.digits[0], rear * -0.5 + thrust * 0.6);
        m.curl(&l.digits[1], rear * -0.5 + thrust * 0.6);
        m.rotate(l.right_leg, core_rear * 0.2 - core * 0.4, 0.0, 0.0);
        m.rotate(l.left_leg, -core_rear * 0.1 + core * 0.3, 0.0, 0.0);
        m.rotate(l.right_shin, core * 0.2, 0.0, 0.0);
        
        for chain in l.tails.iter() {
            
            for &p in chain.iter() {
                m.s.cur[p].rx += (core_rear * 0.12 - core * 0.15) / (chain.len() as f32) * 2.0;
            }
        }
        m.rotate(self.right_minor_arm, thrust * 0.4, 0.0, -thrust * 0.2);
        m.rotate(self.left_minor_arm, thrust * 0.4, 0.0, thrust * 0.2);
    }

    fn charge(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let mut lower: f32;
        let impact: f32 = (attacks::knifehead::CHARGE.impact as f32);
        let duration: f32 = (attacks::knifehead::CHARGE.duration as f32);
        lower = if t < impact { draw_back(t, impact - 3.0, impact + 20.0) } else { 1.0 }; let f: f32 = lower;
        let run: f32 = if t < impact { 0.0 } else { (if t < 62.0 { smooth((t - impact) / 6.0) } else { 1.0 - smooth((t - 62.0) / 5.0) }) };
        let skid: f32 = if t >= 62.0 { envelope(t, 62.0, 65.0, duration - 5.0, duration) } else { 0.0 };
        m.sink(lower * 0.35 * (1.0 - run) + skid * 0.9);
        m.rotate(l.body, lower * 0.2 + run * 0.3 - skid * 0.35, 0.0, 0.0);
        m.rotate(l.neck, lower * 0.35 + run * 0.15 - skid * 0.2, 0.0, 0.0);
        m.rotate(l.head, lower * 0.25, 0.0, 0.0);
        m.rotate(l.jaw, lower * (0.45 + (t * 0.8).sin() * 0.15), 0.0, 0.0);
        if run > 0.0 {
            let g: f32 = age * 0.5;
            let wr: f32 = g - 0.35 * (g).sin();
            let c: f32 = (wr).cos();
            let s: f32 = (wr).sin();
            m.rotate(l.right_leg, c * 0.8 * run, 0.0, 0.0);
            m.rotate(l.left_leg, -c * 0.8 * run, 0.0, 0.0);
            m.rotate(l.right_shin, f32::max(0.0, s) * 0.8 * run, 0.0, 0.0);
            m.rotate(l.left_shin, f32::max(0.0, -s) * 0.8 * run, 0.0, 0.0);
            m.rotate(l.right_arm, -0.35 * run - c * 0.55 * run, 0.0, 0.0);
            m.rotate(l.left_arm, -0.35 * run + c * 0.55 * run, 0.0, 0.0);
            m.lift(l.body, 0.0, (0.4 + f32::abs(c) * c * c * 1.6) * run, 0.0);
            m.rotate(l.body, 0.0, s * 0.06 * run, 0.0);
            m.rotate(self.right_minor_arm, 0.5 * run, 0.0, -0.2 * run);
            m.rotate(self.left_minor_arm, 0.5 * run, 0.0, 0.2 * run);
        }
        if skid > 0.0 {
            m.rotate(l.right_leg, -0.45 * skid, 0.0, 0.0);
            m.rotate(l.left_leg, -0.2 * skid, 0.0, 0.0);
            m.rotate(l.right_arm, -0.6 * skid, 0.0, 0.35 * skid);
            m.rotate(l.left_arm, -0.6 * skid, 0.0, -0.35 * skid);
        }
    }

    fn tail_sweep(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::knifehead::TAIL.impact as f32);
        let duration: f32 = (attacks::knifehead::TAIL.duration as f32);
        let release: f32 = impact - 9.0;
        let wind: f32 = draw_back(t, release, impact);
        let sweep: f32 = blow(t, release, impact, duration, 0.18);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.12);
        m.rotate(l.body, core_wind * 0.06, core_wind * -0.5 + core * 0.85, 0.0);
        m.lift(l.body, 0.0, core_wind * 0.6, 0.0);
        m.sink(core_wind * 0.5 + core * 0.6);
        m.rotate(l.right_arm, core_wind * -0.3 - core * 0.2, 0.0, core_wind * -0.15 + core * 0.6);
        m.rotate(l.left_arm, core_wind * -0.3 - core * 0.2, 0.0, core_wind * 0.15 - core * 0.6);
        m.rotate(l.right_forearm, core_wind * -0.4 + core * 0.2, 0.0, 0.0);
        m.rotate(l.left_forearm, core_wind * -0.4 + core * 0.2, 0.0, 0.0);
        m.curl(&l.digits[0], core_wind * 0.4 - core * 0.4);
        m.curl(&l.digits[1], core_wind * 0.4 - core * 0.4);
        m.rotate(l.neck, 0.0, core_wind * 0.3 - core * 0.4, 0.0);
        if l.tails.is_empty() {
            return;
        }
        let tail = &l.tails[0 as usize];
        for i in 0..tail.len() {
            let k: f32 = 1.0 - 0.5 * (i as f32) / ((((1) as f32).max((tail.len() - 1) as f32)) as f32);
            m.s.cur[tail[i]].ry += (wind * 0.8 - sweep * 1.1) * k * 4.0 / (tail.len() as f32);
        }
    }

    fn roar(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let mut i: i32;
        let impact: f32 = (attacks::knifehead::ROAR.impact as f32);
        let duration: f32 = (attacks::knifehead::ROAR.duration as f32);
        let rear: f32 = if t < impact { draw_back(t, impact - 7.0, impact) * 0.4 + smooth(t / impact) * 0.6 } else { held_blow(t, impact - 7.0, impact, duration) };
        let open: f32 = held_blow(t, impact - 5.0, impact, duration);
        m.rotate(l.body, rear * -0.2, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 1.2, 0.0);
        m.rotate(l.neck, rear * -0.65, 0.0, 0.0);
        m.rotate(l.head, rear * -0.3, 0.0, open * (age * 1.6).sin() * 0.06);
        m.rotate(l.jaw, open * 1.1, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.4, 0.0, rear * 0.85);
        m.rotate(l.left_arm, rear * -0.4, 0.0, -rear * 0.85);
        m.rotate(l.right_forearm, rear * -0.3, 0.0, 0.0);
        m.rotate(l.left_forearm, rear * -0.3, 0.0, 0.0);
        for i in 1..=4 {
            let shake: f32 = (age * 1.7 + (i as f32) * 1.3).sin() * 0.06 * open;
            m.rotate(m.get(&format!("right_finger{}", i)), rear * -0.5 + shake, 0.0, 0.0);
            m.rotate(m.get(&format!("left_finger{}", i)), rear * -0.5 - shake, 0.0, 0.0);
        }
        for i in 0..l.plates.len() {
            m.rotate(l.plates[i], rear * -(0.2 + (i as f32) * 0.04), 0.0, 0.0);
        }
        self.minor_arms(m, rear * 0.7, 0.0);
    }

}

impl Species for KnifeheadSp {
    fn attack_extras(&self, m: &mut KModel, e: &EState, attack_id: i32, t: f32, age: f32) {
        let l = m.lay.clone();
        match attack_id {
            1 => {
                self.slash(m, t, 1);
            }
            7 => {
                self.slash(m, t, -1);
            }
            2 => {
                self.bite(m, t);
            }
            3 => {
                self.stab(m, t);
            }
            4 => {
                self.charge(m, t, age);
            }
            5 => {
                self.tail_sweep(m, t);
            }
            6 => {
                self.roar(m, t, age);
            }
            20 => {
                self.crest_guard(m, t);
            }
            _ => {}
        }
    }
    fn extras(&self, m: &mut KModel, e: &EState, age: f32) {
        let l = m.lay.clone();
        self.knuckle_rest(m, e, m.planted, age);
        let f: f32 = (age * 0.11).sin();
        m.rotate(self.right_minor_forearm, f * 0.08, 0.0, 0.0);
        m.rotate(self.left_minor_forearm, -f * 0.08, 0.0, 0.0);
        for i in 0..self.minor_fingers.len() {
            m.rotate(self.minor_fingers[i], (age * 0.17 + (i as f32) * 1.7).sin() * 0.12, 0.0, 0.0);
        }
    }
    fn hands_planted(&self, m: &mut KModel, e: &EState, age: f32) -> f32 {
        let l = m.lay.clone();
        let cycle: f32 = (age + (e.id as f32) * 131.0) % 400.0;
        let calm: bool = cycle < 260.0 && !e.enraged && !e.staggered() && e.attack_id == 0 && e.state != 1 && !e.emerging() && m.stride_now(e) < 0.05;
        return smooth(m.ease(e, 0, if calm { 1.0 } else { 0.0 }, 0.025, 0.12, age));
    }
    fn timing(&self, id: i32) -> Option<AtkTiming> {
        let a = attacks::knifehead::ATTACKS.iter().copied().chain(attacks::knifehead::GUARD_MOVE).find(|a| a.id == id)?;
        Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
    }
}

pub fn cfg() -> Cfg {
    Cfg {
        stride: 0.72,
        arm_swing: 0.34,
        tail_sway: 0.9,
        sink_drop: 2.85,
        death: ["body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0;right_minor_arm:-50,0,30;left_minor_arm:-50,0,-30", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;root:0,0,0@0,17,0;right_minor_arm:30,0,0;left_minor_arm:30,0,0", "root:0,0,-90@0,-20,0;right_leg:-30,0,0;right_shin:20,0,0;left_leg:-55,0,35;left_shin:40,0,0;left_foot:10,0,0;right_arm:-50,0,0;right_forearm:-30,0,0;left_arm:-20,0,55;left_forearm:10,0,30;fingers*:40,0,0;neck:0,8,0;neck2:6,4,0;head:0,2,0;jaw:30,0,0;right_minor_arm:40,0,0;left_minor_arm:10,0,40;tail1:20,0,0;tail2:8,-6,0;tail3:8,-6,0;tail4:10,-4,0"],
        ..Cfg::default()
    }
}

/* CTOR JAVA:
        super(root, new String[0]);
        this.stride = 0.72f;
        this.armSwing = 0.34f;
        this.tailSway = 0.9f;
        this.sinkDrop = 2.85f;
        this.rightMinorArm = this.get("right_minor_arm");
        this.leftMinorArm = this.get("left_minor_arm");
        this.rightMinorForearm = this.get("right_minor_forearm");
        this.leftMinorForearm = this.get("left_minor_forearm");
        this.minorFingers = new ModelPart[]{this.get("right_minor_finger1"), this.get("right_minor_finger2"), this.get("left_minor_finger1"), this.get("left_minor_finger2")};
        this.death("body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0;right_minor_arm:-50,0,30;left_minor_arm:-50,0,-30", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;root:0,0,0@0,17,0;right_minor_arm:30,0,0;left_minor_arm:30,0,0", "root:0,0,-90@0,-20,0;right_leg:-30,0,0;right_shin:20,0,0;left_leg:-55,0,35;left_shin:40,0,0;left_foot:10,0,0;right_arm:-50,0,0;right_forearm:-30,0,0;left_arm:-20,0,55;left_forearm:10,0,30;fingers*:40,0,0;neck:0,8,0;neck2:6,4,0;head:0,2,0;jaw:30,0,0;right_minor_arm:40,0,0;left_minor_arm:10,0,40;tail1:20,0,0;tail2:8,-6,0;tail3:8,-6,0;tail4:10,-4,0");
*/
