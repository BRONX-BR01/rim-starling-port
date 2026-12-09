// Gerado por rim-gen/gen_species.py a partir de OtachiModel.java; ajustado a mao.
#![allow(unused_variables, unused_mut, clippy::all)]
use crate::anim::*;
use crate::attacks;
use std::f32::consts::PI;

const CORE_LEAD: f32 = 3.0;

pub struct OtachiSp {
    right_jaw_half: Pt,
    left_jaw_half: Pt,
    pincer_top: Pt,
    right_pincer: Pt,
    left_pincer: Pt,
    right_wing_root: Pt,
    left_wing_root: Pt,
    right_wing_fold: Pt,
    left_wing_fold: Pt,
}

impl OtachiSp {
    pub fn new(s: &Skel) -> Self {
        OtachiSp {
            right_jaw_half: s.get("right_jaw_half"),
            left_jaw_half: s.get("left_jaw_half"),
            pincer_top: s.get("pincer_top"),
            right_pincer: s.get("right_pincer"),
            left_pincer: s.get("left_pincer"),
            right_wing_root: s.get("right_wing_root"),
            left_wing_root: s.get("left_wing_root"),
            right_wing_fold: s.get("right_wing_fold"),
            left_wing_fold: s.get("left_wing_fold"),
        }
    }

    fn flying_impl(&self, m: &mut KModel, e: &EState, age: f32) {
        let l = m.lay.clone();
        let f: f32 = age * 0.26;
        let beat: f32 = (f - 0.35 * (f).sin()).sin();
        m.rotate(l.body, 0.15, 0.0, 0.0);
        m.rotate(l.neck, -0.2, 0.0, 0.0);
        m.rotate(l.head, 0.05, 0.0, 0.0);
        m.rotate(l.right_leg, 1.1, 0.0, 0.0);
        m.rotate(l.left_leg, 1.1, 0.0, 0.0);
        m.rotate(l.right_shin, -0.6, 0.0, 0.0);
        m.rotate(l.left_shin, -0.6, 0.0, 0.0);
        m.rotate(l.right_arm, -0.2, 0.0, -0.52 + beat * 0.45);
        m.rotate(l.left_arm, -0.2, 0.0, 0.52 - beat * 0.45);
        m.rotate(l.right_forearm, 0.0, 0.0, 2.09 + beat * 0.15);
        m.rotate(l.left_forearm, 0.0, 0.0, -2.09 - beat * 0.15);
        m.curl(&l.digits[0], 0.6);
        m.curl(&l.digits[1], 0.6);
        m.s.cur[l.left_wing].visible = true;
        m.s.cur[l.right_wing].visible = true;
        m.lift(l.body, 0.0, beat * 1.5, 0.0);
        for chain in l.tails.iter() {
            m.chain_wave(chain, 0.26, 0.05, -2.0, age, 1.0);
        }
        self.curl_tail(m, &[-0.25, -0.2, -0.15, -0.1, 0.0]);
    }

    fn split_jaw(&self, m: &mut KModel, amount: f32) {
        let l = m.lay.clone();
        m.rotate(self.right_jaw_half, 0.0, amount, 0.0);
        m.rotate(self.left_jaw_half, 0.0, -amount, 0.0);
    }

    fn pincer(&self, m: &mut KModel, open: f32) {
        let l = m.lay.clone();
        m.rotate(self.pincer_top, -0.6 * open, 0.0, 0.0);
        m.rotate(self.right_pincer, 0.5 * open, -0.3 * open, 0.0);
        m.rotate(self.left_pincer, 0.5 * open, 0.3 * open, 0.0);
    }

    fn curl_tail(&self, m: &mut KModel, per_segment: &[f32]) {
        let l = m.lay.clone();
        if l.tails.is_empty() {
            return;
        }
        let tail = &l.tails[0 as usize];
        for i in 0..tail.len().min(per_segment.len()) {
            m.s.cur[tail[i]].rx += per_segment[i];
        }
    }

    fn bite(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::otachi::BITE.impact as f32);
        let duration: f32 = (attacks::otachi::BITE.duration as f32);
        let release: f32 = impact - 6.0;
        let wind: f32 = draw_back(t, release, impact);
        let lunge: f32 = blow(t, release, impact, duration, 0.08);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.06);
        m.rotate(l.body, core_wind * -0.15 + core * 0.12, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_wind * 1.2 + core * 0.8, 0.0);
        m.sink(core * 0.4);
        m.rotate(l.right_arm, core_wind * -0.2 + core * 0.15, 0.0, 0.0);
        m.rotate(l.left_arm, core_wind * -0.2 + core * 0.15, 0.0, 0.0);
        m.rotate(l.neck, wind * -0.45 + lunge * 0.45, 0.0, 0.0);
        m.rotate(l.head, wind * -0.2 + lunge * 0.15, 0.0, 0.0);
        let gape: f32 = if t < impact { f32::max(wind, lunge) } else { 0.0 };
        m.rotate(l.jaw, gape * 0.9, 0.0, 0.0);
        self.split_jaw(m, gape * 0.3);
        self.curl_tail(m, &[core_wind * 0.1, core_wind * 0.08, 0.0, 0.0, 0.0]);
    }

    fn acid(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::otachi::ACID.impact as f32);
        let duration: f32 = (attacks::otachi::ACID.duration as f32);
        let rear: f32 = draw_back(t, impact - 7.0, impact);
        let spit: f32 = held_blow(t, impact - 7.0, impact, duration);
        m.rotate(l.body, rear * -0.25 + spit * 0.05, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 2.0, 0.0);
        m.rotate(l.right_arm, rear * -0.35, 0.0, rear * 0.15);
        m.rotate(l.left_arm, rear * -0.35, 0.0, -rear * 0.15);
        m.rotate(l.neck, rear * -0.55 + spit * 0.35, 0.0, 0.0);
        m.rotate(l.head, rear * -0.3 + spit * 0.25, 0.0, 0.0);
        m.rotate(l.jaw, rear * 0.4 + spit * 0.6, 0.0, 0.0);
        if t < impact {
            m.rotate(l.neck, (age * 1.5).sin() * 0.04 * (t / impact), 0.0, 0.0);
        }
        self.split_jaw(m, envelope(t, impact - 6.0, impact, duration - 8.0, duration) * 0.55);
    }

    fn tail_claw(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::otachi::TAIL.impact as f32);
        let duration: f32 = (attacks::otachi::TAIL.duration as f32);
        let release: f32 = impact - 8.0;
        let wind: f32 = draw_back(t, release, impact);
        let strike: f32 = blow(t, release, impact, duration, 0.15);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.1);
        m.rotate(l.body, core_wind * 0.12 - core * 0.1, 0.0, 0.0);
        m.sink(core_wind * 0.4 + core * 0.5);
        m.rotate(l.right_arm, core_wind * 0.2, 0.0, 0.0);
        m.rotate(l.left_arm, core_wind * 0.2, 0.0, 0.0);
        m.rotate(l.neck, core_wind * 0.2 - core * 0.25, 0.0, 0.0);
        m.rotate(l.jaw, wind * 0.5, 0.0, 0.0);
        self.curl_tail(m, &[wind * -0.3 + strike * 0.6, wind * -0.25 + strike * 0.55, wind * -0.2 + strike * 0.5, wind * -0.1 + strike * 0.35, wind * 0.1 + strike * 0.1, wind * 0.2 - strike * 0.4]);
        let gape: f32 = if t < impact - 1.0 { smooth(t / f32::max(1.0, impact - 3.0)) } else { f32::max(0.0, 1.0 - (t - impact + 1.0) / 2.0) };
        let snap: f32 = if t >= impact - 1.0 { envelope(t, impact - 1.0, impact, impact + 3.0, impact + 9.0) } else { 0.0 };
        self.pincer(m, gape - snap * 0.35);
    }

    fn dive(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::otachi::DIVE.impact as f32);
        let up: f32 = smooth(t / 18.0) * (if t < impact { 1.0 } else { 1.0 - smooth((t - impact) / 10.0) });
        let stoop: f32 = if t >= 18.0 { smooth((t - 18.0) / 8.0) * (if t < impact { 1.0 } else { 1.0 - smooth((t - impact) / 10.0) }) } else { 0.0 };
        m.rotate(l.body, up * -0.3 + stoop * 1.2, 0.0, 0.0);
        m.rotate(l.neck, up * -0.3 + stoop * 0.3, 0.0, 0.0);
        m.rotate(l.jaw, up * 0.6 + stoop * 0.3, 0.0, 0.0);
        m.rotate(l.right_arm, 0.7 * stoop, 0.0, 0.0);
        m.rotate(l.left_arm, 0.7 * stoop, 0.0, 0.0);
        m.rotate(l.right_forearm, 0.0, 0.0, -0.3 * stoop);
        m.rotate(l.left_forearm, 0.0, 0.0, 0.3 * stoop);
    }

    fn roar(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::otachi::ROAR.impact as f32);
        let duration: f32 = (attacks::otachi::ROAR.duration as f32);
        let rear: f32 = if t < impact { draw_back(t, impact - 7.0, impact) * 0.4 + smooth(t / impact) * 0.6 } else { held_blow(t, impact - 7.0, impact, duration) };
        let open: f32 = held_blow(t, impact - 5.0, impact, duration);
        m.rotate(l.body, rear * -0.45, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 2.5, 0.0);
        m.rotate(l.right_leg, rear * 0.3, 0.0, 0.0);
        m.rotate(l.left_leg, rear * 0.3, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.7, 0.0, rear * 0.35);
        m.rotate(l.left_arm, rear * -0.7, 0.0, -rear * 0.35);
        m.curl(&l.digits[0], rear * -0.5);
        m.curl(&l.digits[1], rear * -0.5);
        m.rotate(l.neck, rear * -0.6, 0.0, 0.0);
        m.rotate(l.head, rear * -0.3, 0.0, open * (age * 1.6).sin() * 0.06);
        m.rotate(l.jaw, open * 1.0, 0.0, 0.0);
        self.split_jaw(m, open * 0.45);
        for i in 0..l.plates.len() {
            m.rotate(l.plates[i], rear * -(0.25 + (i as f32) * 0.03), 0.0, 0.0);
        }
        self.curl_tail(m, &[rear * 0.2, rear * 0.15, open * (age * 0.5).sin() * 0.1, 0.0, 0.0]);
        self.pincer(m, open * 0.8);
    }

    fn wing_leap(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let k: f32 = m.guard_up(attacks::otachi::GUARD.impact, attacks::otachi::GUARD.duration, t);
        let beat: f32 = (((t / 14.0)).clamp(0.0, 1.0) * (PI as f32) * 2.0).sin();
        let vis = k > 0.05;
        m.s.cur[l.left_wing].visible = vis;
        m.s.cur[l.right_wing].visible = vis;
        m.rotate(l.right_arm, -0.21 * k, 0.0, (-0.52 + beat * 0.5) * k);
        m.rotate(l.left_arm, -0.21 * k, 0.0, (0.52 - beat * 0.5) * k);
        m.rotate(l.right_forearm, 0.0, 0.0, 2.09 * k);
        m.rotate(l.left_forearm, 0.0, 0.0, -2.09 * k);
        m.rotate(l.body, -0.35 * k, 0.0, 0.0);
        m.rotate(l.neck, -0.35 * k, 0.0, 0.0);
        self.split_jaw(m, 0.4 * k);
        self.pincer(m, 0.8 * k);
        self.curl_tail(m, &[0.2 * k, 0.15 * k, 0.1 * k, 0.0, 0.0]);
    }

}

impl Species for OtachiSp {
    fn flying(&self, m: &mut KModel, e: &EState, age: f32) -> bool {
        self.flying_impl(m, e, age);
        true
    }
    fn attack_extras(&self, m: &mut KModel, e: &EState, attack_id: i32, t: f32, age: f32) {
        let l = m.lay.clone();
        match attack_id {
            1 => {
                self.bite(m, t);
            }
            2 => {
                self.acid(m, t, age);
            }
            3 => {
                self.tail_claw(m, t);
            }
            4 => {
                self.dive(m, t);
            }
            5 => {
                self.roar(m, t, age);
            }
            20 => {
                self.wing_leap(m, t);
            }
            _ => {}
        }
    }
    fn extras(&self, m: &mut KModel, e: &EState, age: f32) {
        let l = m.lay.clone();
                self.pincer(m, 0.12 + (age * 0.13).sin() * 0.1);
        let out = m.s.cur[l.right_wing].visible;
        m.s.cur[self.right_wing_root].visible = out;
        m.s.cur[self.left_wing_root].visible = out;
        m.s.cur[self.left_wing_fold].visible = !out;
        m.s.cur[self.right_wing_fold].visible = !out;
    }
    fn timing(&self, id: i32) -> Option<AtkTiming> {
        let a = attacks::otachi::ATTACKS.iter().copied().chain(attacks::otachi::GUARD_MOVE).find(|a| a.id == id)?;
        Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
    }
}

pub fn cfg() -> Cfg {
    Cfg {
        quadruped: true,
        stride: 0.55,
        arm_swing: 0.5,
        tail_sway: 1.2,
        sink_drop: 2.39,
        death_wings: true,
        follow: vec![("right_wing_fold", [0.8, 0.4, 0.02, 0.4]), ("left_wing_fold", [0.8, 0.4, 0.02, 0.4]), ("tail6", [0.45, 0.35, 0.05, 0.6])],
        death: ["body:-26,0,0;neck*:-30,0,0;head:-12,0,0;jaw:50,0,0;right_arm:-75,0,25;left_arm:-75,0,-25;right_forearm:-30,0,0;left_forearm:-30,0,0;right_leg:18,0,0;left_leg:18,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:-3,0,0;right_wing:0,0,35;left_wing:0,0,-35;right_jaw_half:0,30,0;left_jaw_half:0,-30,0", "body:10,0,0;neck*:30,0,0;head:14,0,0;jaw:36,0,0;right_arm:-28,0,12;left_arm:-28,0,-12;right_forearm:60,0,0;left_forearm:60,0,0;right_leg:-30,0,8;left_leg:-30,0,-8;right_shin:60,0,0;left_shin:60,0,0;tail*:3,0,0;root:0,0,0@0,6,0;right_wing:0,0,-10;left_wing:0,0,10", "root:0,0,8@0,20,0;right_leg:-30,0,60;right_shin:40,0,0;left_leg:-30,0,-60;left_shin:40,0,0;right_arm:-50,0,60;right_forearm:20,0,0;left_arm:-50,0,-60;left_forearm:20,0,0;neck:10,20,0;neck2:10,15,0;head:10,0,25;jaw:35,0,0;right_jaw_half:0,20,0;left_jaw_half:0,-20,0;tail1:-15,0,0;tail2:-12,12,0;tail3:-12,12,0;tail4:-6,10,0;tail5:0,8,0;right_wing:0,10,-22;left_wing:0,-35,25"],
        ..Cfg::default()
    }
}

/* CTOR JAVA:
        super(root, new String[0]);
        this.quadruped = true;
        this.stride = 0.55f;
        this.armSwing = 0.5f;
        this.tailSway = 1.2f;
        this.sinkDrop = 2.39f;
        this.rightJawHalf = this.get("right_jaw_half");
        this.leftJawHalf = this.get("left_jaw_half");
        this.pincerTop = this.get("pincer_top");
        this.rightPincer = this.get("right_pincer");
        this.leftPincer = this.get("left_pincer");
        this.rightWingRoot = this.get("right_wing_root");
        this.leftWingRoot = this.get("left_wing_root");
        this.rightWingFold = this.get("right_wing_fold");
        this.leftWingFold = this.get("left_wing_fold");
        this.follow("right_wing_fold", 0.8f, 0.4f, 0.02f, 0.4f);
        this.follow("left_wing_fold", 0.8f, 0.4f, 0.02f, 0.4f);
        this.follow("tail6", 0.45f, 0.35f, 0.05f, 0.6f);
        this.deathWings = true;
        this.death("body:-26,0,0;neck*:-30,0,0;head:-12,0,0;jaw:50,0,0;right_arm:-75,0,25;left_arm:-75,0,-25;right_forearm:-30,0,0;left_forearm:-30,0,0;right_leg:18,0,0;left_leg:18,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:-3,0,0;right_wing:0,0,35;left_wing:0,0,-35;right_jaw_half:0,30,0;left_jaw_half:0,-30,0", "body:10,0,0;neck*:30,0,0;head:14,0,0;jaw:36,0,0;right_arm:-28,0,12;left_arm:-28,0,-12;right_forearm:60,0,0;left_forearm:60,0,0;right_leg:-30,0,8;left_leg:-30,0,-8;right_shin:60,0,0;left_shin:60,0,0;tail*:3,0,0;root:0,0,0@0,6,0;right_wing:0,0,-10;left_wing:0,0,10", "root:0,0,8@0,20,0;right_leg:-30,0,60;right_shin:40,0,0;left_leg:-30,0,-60;left_shin:40,0,0;right_arm:-50,0,60;right_forearm:20,0,0;left_arm:-50,0,-60;left_forearm:20,0,0;neck:10,20,0;neck2:10,15,0;head:10,0,25;jaw:35,0,0;right_jaw_half:0,20,0;left_jaw_half:0,-20,0;tail1:-15,0,0;tail2:-12,12,0;tail3:-12,12,0;tail4:-6,10,0;tail5:0,8,0;right_wing:0,10,-22;left_wing:0,-35,25");
*/
