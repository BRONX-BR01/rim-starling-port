// Gerado por rim-gen/gen_species.py a partir de ScunnerModel.java; ajustado a mao.
#![allow(unused_variables, unused_mut, clippy::all)]
use crate::anim::*;
use crate::attacks;
use std::f32::consts::PI;

const CORE_LEAD: f32 = 3.0;

pub struct ScunnerSp {
    right_minor_arm: Pt,
    left_minor_arm: Pt,
    right_minor_forearm: Pt,
    left_minor_forearm: Pt,
    right_claw: Pt,
    left_claw: Pt,
}

impl ScunnerSp {
    pub fn new(s: &Skel) -> Self {
        ScunnerSp {
            right_minor_arm: s.get("right_minor_arm"),
            left_minor_arm: s.get("left_minor_arm"),
            right_minor_forearm: s.get("right_minor_forearm"),
            left_minor_forearm: s.get("left_minor_forearm"),
            right_claw: s.get("right_claw"),
            left_claw: s.get("left_claw"),
        }
    }

    fn walking_impl(&self, m: &mut KModel, e: &EState, limb_swing: f32, amp: f32, age: f32) {
        let l = m.lay.clone();
        let w: f32 = limb_swing * e.walk_frequency;
        m.rotate(self.right_minor_arm, (w).sin() * 0.35 * amp, 0.0, 0.0);
        m.rotate(self.left_minor_arm, -(w).sin() * 0.35 * amp, 0.0, 0.0);
        m.rotate(self.right_minor_forearm, f32::max(0.0, (w).cos()) * 0.3 * amp, 0.0, 0.0);
        m.rotate(self.left_minor_forearm, f32::max(0.0, -(w).cos()) * 0.3 * amp, 0.0, 0.0);
    }

    fn minor_arms(&self, m: &mut KModel, reach: f32, grip: f32) {
        let l = m.lay.clone();
        m.rotate(self.right_minor_arm, -0.8 * reach, 0.0, 0.3 * reach);
        m.rotate(self.left_minor_arm, -0.8 * reach, 0.0, -0.3 * reach);
        m.rotate(self.right_minor_forearm, 0.6 * reach - 0.4 * (1.0 - grip), 0.0, 0.0);
        m.rotate(self.left_minor_forearm, 0.6 * reach - 0.4 * (1.0 - grip), 0.0, 0.0);
    }

    fn haymaker(&self, m: &mut KModel, t: f32, side: i32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::scunner::HAYMAKER.impact as f32);
        let duration: f32 = (attacks::scunner::HAYMAKER.duration as f32);
        let release: f32 = impact - 8.0;
        let wind: f32 = draw_back(t, release, impact);
        let strike: f32 = blow(t, release, impact, duration, 0.2);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.12);
        let arm = if side > 0 { l.right_arm } else { l.left_arm };
        let other = if side > 0 { l.left_arm } else { l.right_arm };
        m.rotate(l.body, core_wind * -0.1 + core * 0.2, (side as f32) * (core_wind * 0.45 - core * 0.6), (side as f32) * (core_wind * 0.06 - core * 0.06));
        m.lift(l.body, 0.0, -core_wind * 0.6 + core * 1.2, 0.0);
        m.sink(core_wind * 0.35 + core * 0.8);
        m.counter_tail((side as f32) * (-core_wind * 0.3 + core * 0.4));
        m.rotate(arm, wind * 0.3 + strike * -0.84, (side as f32) * (wind * 0.4 - strike * 0.73), (side as f32) * (wind * 1.0 + strike * 0.2));
        m.rotate(if side > 0 { l.right_forearm } else { l.left_forearm }, wind * -0.5 + strike * -0.42, 0.0, 0.0);
        m.rotate(if side > 0 { self.right_claw } else { self.left_claw }, wind * 0.4 - strike * 0.35, 0.0, 0.0);
        m.curl(&l.digits[if side > 0 { 0 } else { 1 }], wind * -0.6 + strike * 0.9);
        m.rotate(other, wind * -0.3 + strike * 0.4, 0.0, ((-side) as f32) * (wind * 0.1 + strike * 0.25));
        m.rotate(if side > 0 { l.left_forearm } else { l.right_forearm }, wind * -0.35 + strike * 0.2, 0.0, 0.0);
        m.rotate(if side > 0 { l.left_leg } else { l.right_leg }, core_wind * 0.12 - core * 0.15, 0.0, 0.0);
        m.rotate(l.jaw, wind * 0.3 + strike * 0.4, 0.0, 0.0);
        m.rotate(l.neck, -core * 0.14, ((-side) as f32) * (core_wind * 0.25 - core * 0.38), 0.0);
        m.rotate(l.head, core * 0.14, 0.0, 0.0);
        self.minor_arms(m, strike * 0.6, strike);
    }

    fn hammer(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::scunner::HAMMER.impact as f32);
        let duration: f32 = (attacks::scunner::HAMMER.duration as f32);
        let release: f32 = impact - 9.0;
        let rise: f32 = draw_back(t, release, impact);
        let drop: f32 = blow(t, release, impact, duration, 0.08);
        let core_rise: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.06);
        m.rotate(l.body, core_rise * -0.4 + core * 0.45, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_rise * 1.5 + core * 2.0, 0.0);
        m.sink(-core_rise * 0.2 + core * 1.2);
        m.rotate(l.right_arm, rise * -2.9 + drop * -0.6, 0.0, rise * 0.25);
        m.rotate(l.left_arm, rise * -2.9 + drop * -0.6, 0.0, -rise * 0.25);
        m.rotate(l.right_forearm, rise * -0.4 - drop * 0.3, 0.0, 0.0);
        m.rotate(l.left_forearm, rise * -0.4 - drop * 0.3, 0.0, 0.0);
        m.curl(&l.digits[0], rise * -0.6 + drop * 0.9);
        m.curl(&l.digits[1], rise * -0.6 + drop * 0.9);
        m.rotate(l.neck, core_rise * -0.3 + core * 0.3, 0.0, 0.0);
        m.rotate(l.jaw, rise * 0.7, 0.0, 0.0);
        self.minor_arms(m, rise * 0.5 - drop * 0.3, drop);
        
        for chain in l.tails.iter() {
            
            for &p in chain.iter() {
                m.s.cur[p].rx += (core_rise * 0.2 - core * 0.15) / (chain.len() as f32) * 2.0;
            }
        }
    }

    fn ram(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let mut lower: f32;
        let impact: f32 = (attacks::scunner::RAM.impact as f32);
        let duration: f32 = (attacks::scunner::RAM.duration as f32);
        let run_end: f32 = 54.0;
        lower = if t < impact { draw_back(t, impact - 3.0, impact + 20.0) } else { 1.0 }; let f: f32 = lower;
        let run: f32 = if t < impact { 0.0 } else { (if t < run_end { smooth((t - impact) / 6.0) } else { 1.0 - smooth((t - run_end) / 5.0) }) };
        let skid: f32 = if t >= run_end { envelope(t, run_end, run_end + 3.0, duration - 5.0, duration) } else { 0.0 };
        let down: f32 = if t < run_end { lower } else { 1.0 - skid };
        m.sink(lower * 0.4 * (1.0 - run) + skid * 0.9);
        m.rotate(l.body, down * 0.25 + run * 0.25 - skid * 0.35, 0.0, 0.0);
        m.rotate(l.neck, down * 0.35, 0.0, 0.0);
        m.rotate(l.head, down * 0.4, 0.0, 0.0);
        m.rotate(l.jaw, down * 0.3, 0.0, 0.0);
        m.rotate(l.right_arm, down * 0.5, 0.0, down * 0.25);
        m.rotate(l.left_arm, down * 0.5, 0.0, -down * 0.25);
        self.minor_arms(m, -down * 0.5, 1.0);
        if run > 0.0 {
            let g: f32 = age * 0.5;
            let wr: f32 = g - 0.35 * (g).sin();
            let c: f32 = (wr).cos();
            let s: f32 = (wr).sin();
            m.rotate(l.right_leg, c * 0.8 * run, 0.0, 0.0);
            m.rotate(l.left_leg, -c * 0.8 * run, 0.0, 0.0);
            m.rotate(l.right_shin, f32::max(0.0, s) * 0.8 * run, 0.0, 0.0);
            m.rotate(l.left_shin, f32::max(0.0, -s) * 0.8 * run, 0.0, 0.0);
            m.rotate(l.right_arm, -c * 0.35 * run, 0.0, 0.0);
            m.rotate(l.left_arm, c * 0.35 * run, 0.0, 0.0);
            m.lift(l.body, 0.0, (0.4 + f32::abs(c) * c * c * 1.5) * run, 0.0);
        }
        if skid > 0.0 {
            m.rotate(l.right_leg, -0.45 * skid, 0.0, 0.0);
            m.rotate(l.left_leg, -0.2 * skid, 0.0, 0.0);
        }
    }

    fn roar(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::scunner::ROAR.impact as f32);
        let duration: f32 = (attacks::scunner::ROAR.duration as f32);
        let rear: f32 = if t < impact { draw_back(t, impact - 7.0, impact) * 0.4 + smooth(t / impact) * 0.6 } else { held_blow(t, impact - 7.0, impact, duration) };
        let open: f32 = held_blow(t, impact - 5.0, impact, duration);
        m.rotate(l.body, rear * -0.35, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 1.2, 0.0);
        m.rotate(l.neck, rear * -0.5, 0.0, 0.0);
        m.rotate(l.head, rear * -0.35, open * (age * 0.9).sin() * 0.25, 0.0);
        m.rotate(l.jaw, open * 1.0, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.5, 0.0, rear * 1.0);
        m.rotate(l.left_arm, rear * -0.5, 0.0, -rear * 1.0);
        m.rotate(l.right_forearm, rear * -0.4, 0.0, 0.0);
        m.rotate(l.left_forearm, rear * -0.4, 0.0, 0.0);
        m.curl(&l.digits[0], rear * -0.6);
        m.curl(&l.digits[1], rear * -0.6);
        m.rotate(self.right_minor_arm, rear * -0.4, 0.0, rear * 0.8);
        m.rotate(self.left_minor_arm, rear * -0.4, 0.0, -rear * 0.8);
        for i in 0..l.plates.len() {
            m.rotate(l.plates[i], rear * -(0.22 + (i as f32) * 0.03), 0.0, 0.0);
        }
    }

}

impl Species for ScunnerSp {
    fn walking_extra(&self, m: &mut KModel, e: &EState, limb_swing: f32, amp: f32, age: f32) {
        self.walking_impl(m, e, limb_swing, amp, age);
    }
    fn attack_extras(&self, m: &mut KModel, e: &EState, attack_id: i32, t: f32, age: f32) {
        let l = m.lay.clone();
        match attack_id {
            1 => {
                self.haymaker(m, t, 1);
            }
            5 => {
                self.haymaker(m, t, -1);
            }
            2 => {
                self.hammer(m, t);
            }
            3 => {
                self.ram(m, t, age);
            }
            4 => {
                self.roar(m, t, age);
            }
            20 => {
                let k: f32 = m.guard_up(attacks::scunner::GUARD.impact, attacks::scunner::GUARD.duration, t);
                m.cross_guard(k, 0.79, 0.96, 0.87, 0.75);
                m.rotate(l.head, 0.3 * k, 0.0, 0.0);
                self.minor_arms(m, -0.4 * k, 1.0);
            }
            _ => {}
        }
    }
    fn extras(&self, m: &mut KModel, e: &EState, age: f32) {
        let l = m.lay.clone();
        let f: f32 = (age * 0.09).sin();
        m.rotate(self.right_minor_forearm, f * 0.06, 0.0, 0.0);
        m.rotate(self.left_minor_forearm, -f * 0.06, 0.0, 0.0);
    }
    fn timing(&self, id: i32) -> Option<AtkTiming> {
        let a = attacks::scunner::ATTACKS.iter().copied().chain(attacks::scunner::GUARD_MOVE).find(|a| a.id == id)?;
        Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
    }
}

pub fn cfg() -> Cfg {
    Cfg {
        stride: 0.6,
        arm_swing: 0.38,
        tail_sway: 0.9,
        sink_drop: 3.65,
        follow: vec![("right_horn", [0.9, 0.5, -0.02, 0.2]), ("left_horn", [0.9, 0.5, -0.02, 0.2])],
        death: ["body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0;body:-10,0,0;right_minor_arm:-60,0,40;left_minor_arm:-60,0,-40", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;body:-36,0,0;root:0,0,0@0,13,0;right_minor_arm:20,0,10;left_minor_arm:20,0,-10", "root:-100,0,8@0,-20,0;right_leg:35,0,10;right_shin:-10,0,0;right_foot:-30,0,0;left_leg:-5,0,-15;left_shin:60,0,0;left_foot:-20,0,0;right_arm:0,0,80;right_forearm:30,0,0;left_arm:15,0,-75;left_forearm:20,0,0;fingers*:40,0,0;neck:-30,0,0;head:-25,0,35;jaw:45,0,0;right_minor_arm:-30,0,40;left_minor_arm:10,0,-50;tail1:-40,0,0;tail2:-12,20,0;tail3:-8,20,0"],
        ..Cfg::default()
    }
}

/* CTOR JAVA:
        super(root, new String[0]);
        this.stride = 0.6f;
        this.armSwing = 0.38f;
        this.tailSway = 0.9f;
        this.sinkDrop = 3.65f;
        this.rightMinorArm = this.get("right_minor_arm");
        this.leftMinorArm = this.get("left_minor_arm");
        this.rightMinorForearm = this.get("right_minor_forearm");
        this.leftMinorForearm = this.get("left_minor_forearm");
        this.rightClaw = this.get("right_claw");
        this.leftClaw = this.get("left_claw");
        this.follow("right_horn", 0.9f, 0.5f, -0.02f, 0.2f);
        this.follow("left_horn", 0.9f, 0.5f, -0.02f, 0.2f);
        this.death("body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0;body:-10,0,0;right_minor_arm:-60,0,40;left_minor_arm:-60,0,-40", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;body:-36,0,0;root:0,0,0@0,13,0;right_minor_arm:20,0,10;left_minor_arm:20,0,-10", "root:-100,0,8@0,-20,0;right_leg:35,0,10;right_shin:-10,0,0;right_foot:-30,0,0;left_leg:-5,0,-15;left_shin:60,0,0;left_foot:-20,0,0;right_arm:0,0,80;right_forearm:30,0,0;left_arm:15,0,-75;left_forearm:20,0,0;fingers*:40,0,0;neck:-30,0,0;head:-25,0,35;jaw:45,0,0;right_minor_arm:-30,0,40;left_minor_arm:10,0,-50;tail1:-40,0,0;tail2:-12,20,0;tail3:-8,20,0");
*/
