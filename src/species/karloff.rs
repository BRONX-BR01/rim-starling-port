// Gerado por rim-gen/gen_species.py a partir de KarloffModel.java; ajustado a mao.
#![allow(unused_variables, unused_mut, clippy::all)]
use crate::anim::*;
use crate::attacks;
use std::f32::consts::PI;

const CORE_LEAD: f32 = 3.0;

pub struct KarloffSp {
    right_claw: Pt,
    left_claw: Pt,
    right_mandible: Pt,
    left_mandible: Pt,
}

impl KarloffSp {
    pub fn new(s: &Skel) -> Self {
        KarloffSp {
            right_claw: s.get("right_claw"),
            left_claw: s.get("left_claw"),
            right_mandible: s.get("right_mandible"),
            left_mandible: s.get("left_mandible"),
        }
    }

    fn claw(&self, m: &mut KModel, t: f32, side: i32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::karloff::CLAW.impact as f32);
        let duration: f32 = (attacks::karloff::CLAW.duration as f32);
        let release: f32 = impact - 7.0;
        let wind: f32 = draw_back(t, release, impact);
        let strike: f32 = blow(t, release, impact, duration, 0.2);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.12);
        let arm = if side > 0 { l.right_arm } else { l.left_arm };
        let other = if side > 0 { l.left_arm } else { l.right_arm };
        m.rotate(l.body, core_wind * -0.12 + core * 0.22, (side as f32) * (core_wind * 0.35 - core * 0.5), (side as f32) * (core_wind * 0.06 - core * 0.06));
        m.lift(l.body, 0.0, -core_wind * 0.5 + core * 1.0, 0.0);
        m.sink(core_wind * 0.35 + core * 0.8);
        m.counter_tail((side as f32) * (-core_wind * 0.25 + core * 0.35));
        m.rotate(arm, wind * -2.3 + strike * -0.6, (side as f32) * (wind * 0.2 - strike * 0.6), (side as f32) * (wind * 0.5 - strike * 0.3));
        m.rotate(if side > 0 { l.right_forearm } else { l.left_forearm }, wind * -0.7 + strike * -0.2, 0.0, 0.0);
        m.rotate(if side > 0 { self.right_claw } else { self.left_claw }, wind * 0.45 - strike * 0.35, 0.0, 0.0);
        m.curl(&l.digits[if side > 0 { 0 } else { 1 }], wind * -0.6 + strike * 0.9);
        m.rotate(other, wind * -0.3 + strike * 0.4, 0.0, ((-side) as f32) * (wind * 0.1 + strike * 0.25));
        m.rotate(if side > 0 { l.left_forearm } else { l.right_forearm }, wind * -0.35 + strike * 0.2, 0.0, 0.0);
        m.curl(&l.digits[if side > 0 { 1 } else { 0 }], wind * 0.3 - strike * 0.35);
        m.rotate(if side > 0 { l.left_leg } else { l.right_leg }, core_wind * 0.12 - core * 0.15, 0.0, 0.0);
        m.rotate(l.jaw, wind * 0.3 + strike * 0.4, 0.0, 0.0);
        m.rotate(l.neck, 0.0, ((-side) as f32) * (core_wind * 0.25 - core * 0.3), 0.0);
    }

    fn bite(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::karloff::BITE.impact as f32);
        let duration: f32 = (attacks::karloff::BITE.duration as f32);
        let release: f32 = impact - 6.0;
        let wind: f32 = draw_back(t, release, impact);
        let lunge: f32 = blow(t, release, impact, duration, 0.06);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.05);
        m.rotate(l.body, core_wind * -0.15 + core * 0.2, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_wind * 0.5 + core * 0.9, 0.0);
        m.sink(core_wind * 0.3 + core * 0.5);
        m.rotate(l.neck, wind * -0.4 + lunge * 0.3, 0.0, 0.0);
        m.rotate(l.head, wind * -0.2 + lunge * 0.08, 0.0, 0.0);
        m.rotate(l.jaw, (if t < impact { f32::max(wind, lunge) } else { 0.0 }) * 0.9, 0.0, 0.0);
        m.rotate(l.right_arm, wind * -0.4 + lunge * -0.7, 0.0, wind * 0.4 - lunge * 0.1);
        m.rotate(l.left_arm, wind * -0.4 + lunge * -0.7, 0.0, -wind * 0.4 + lunge * 0.1);
        m.rotate(l.right_forearm, wind * -0.4 + lunge * -0.4, 0.0, 0.0);
        m.rotate(l.left_forearm, wind * -0.4 + lunge * -0.4, 0.0, 0.0);
        m.curl(&l.digits[0], wind * -0.5 + lunge * 0.9);
        m.curl(&l.digits[1], wind * -0.5 + lunge * 0.9);
        m.rotate(l.right_leg, -core * 0.15, 0.0, 0.0);
        m.rotate(l.left_leg, core * 0.12, 0.0, 0.0);
    }

    fn tail_lash(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::karloff::TAIL.impact as f32);
        let duration: f32 = (attacks::karloff::TAIL.duration as f32);
        let release: f32 = impact - 8.0;
        let wind: f32 = draw_back(t, release, impact);
        let sweep: f32 = blow(t, release, impact, duration, 0.18);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.12);
        m.rotate(l.body, core_wind * 0.06, core_wind * -0.45 + core * 0.8, 0.0);
        m.lift(l.body, 0.0, core_wind * 0.5, 0.0);
        m.sink(core_wind * 0.5 + core * 0.5);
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

    fn ram(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let mut lower: f32;
        let impact: f32 = (attacks::karloff::RAM.impact as f32);
        let duration: f32 = (attacks::karloff::RAM.duration as f32);
        let run_end: f32 = 48.0;
        lower = if t < impact { draw_back(t, impact - 3.0, impact + 20.0) } else { 1.0 }; let f: f32 = lower;
        let run: f32 = if t < impact { 0.0 } else { (if t < run_end { smooth((t - impact) / 6.0) } else { 1.0 - smooth((t - run_end) / 5.0) }) };
        let skid: f32 = if t >= run_end { envelope(t, run_end, run_end + 3.0, duration - 5.0, duration) } else { 0.0 };
        let down: f32 = if t < run_end { lower } else { 1.0 - skid };
        m.sink(lower * 0.4 * (1.0 - run) + skid * 0.9);
        m.rotate(l.body, down * 0.25 + run * 0.25 - skid * 0.35, 0.0, 0.0);
        m.rotate(l.neck, down * 0.3 + run * 0.1 - skid * 0.2, 0.0, 0.0);
        m.rotate(l.head, down * 0.95, 0.0, 0.0);
        m.rotate(l.jaw, down * 0.25, 0.0, 0.0);
        m.rotate(l.right_arm, down * 0.45, 0.0, down * 0.2);
        m.rotate(l.left_arm, down * 0.45, 0.0, -down * 0.2);
        if run > 0.0 {
            let g: f32 = age * 0.55;
            let wr: f32 = g - 0.35 * (g).sin();
            let c: f32 = (wr).cos();
            let s: f32 = (wr).sin();
            m.rotate(l.right_leg, c * 0.85 * run, 0.0, 0.0);
            m.rotate(l.left_leg, -c * 0.85 * run, 0.0, 0.0);
            m.rotate(l.right_shin, f32::max(0.0, s) * 0.9 * run, 0.0, 0.0);
            m.rotate(l.left_shin, f32::max(0.0, -s) * 0.9 * run, 0.0, 0.0);
            m.rotate(l.right_arm, -c * 0.4 * run, 0.0, 0.0);
            m.rotate(l.left_arm, c * 0.4 * run, 0.0, 0.0);
            m.lift(l.body, 0.0, (0.4 + f32::abs(c) * c * c * 1.4) * run, 0.0);
            m.rotate(l.body, 0.0, s * 0.06 * run, 0.0);
        }
        if skid > 0.0 {
            m.rotate(l.right_leg, -0.45 * skid, 0.0, 0.0);
            m.rotate(l.left_leg, -0.2 * skid, 0.0, 0.0);
            m.rotate(l.right_arm, -0.6 * skid, 0.0, 0.35 * skid);
            m.rotate(l.left_arm, -0.6 * skid, 0.0, -0.35 * skid);
        }
    }

    fn roar(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let mut shake: f32;
        let mut i: i32;
        let impact: f32 = (attacks::karloff::ROAR.impact as f32);
        let duration: f32 = (attacks::karloff::ROAR.duration as f32);
        let rear: f32 = if t < impact { draw_back(t, impact - 7.0, impact) * 0.4 + smooth(t / impact) * 0.6 } else { held_blow(t, impact - 7.0, impact, duration) };
        let open: f32 = held_blow(t, impact - 5.0, impact, duration);
        m.rotate(l.body, rear * -0.25, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 1.0, 0.0);
        m.rotate(l.neck, rear * -0.5, 0.0, 0.0);
        m.rotate(l.head, rear * -0.35, 0.0, open * (age * 1.6).sin() * 0.06);
        m.rotate(l.jaw, open * 1.0, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.5, 0.0, rear * 0.9);
        m.rotate(l.left_arm, rear * -0.5, 0.0, -rear * 0.9);
        m.rotate(l.right_forearm, rear * -0.4, 0.0, 0.0);
        m.rotate(l.left_forearm, rear * -0.4, 0.0, 0.0);
        for i in 0..l.digits[0].len() {
            shake = (age * 1.7 + (i as f32) * 1.3).sin() * 0.06 * open;
            m.s.cur[l.digits[0][i]].rx += rear * -0.5 + shake;
        }
        for i in 0..l.digits[1].len() {
            shake = (age * 1.7 + (i as f32) * 1.3 + 0.7).sin() * 0.06 * open;
            m.s.cur[l.digits[1][i]].rx += rear * -0.5 + shake;
        }
        if l.plates.len() > 0 {
            m.rotate(l.plates[0], rear * 0.35, 0.0, 0.0);
        }
        for i in 1..l.plates.len() {
            m.rotate(l.plates[i], rear * -(0.25 + (i as f32) * 0.04), 0.0, 0.0);
        }
        m.rotate(self.right_mandible, open * -0.3, 0.0, open * 0.2);
        m.rotate(self.left_mandible, open * -0.3, 0.0, -open * 0.2);
    }

    fn skull_guard(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let k: f32 = m.guard_up(attacks::karloff::GUARD.impact, attacks::karloff::GUARD.duration, t);
        m.cross_guard(k, 1.4, 0.7, 0.96, 0.65);
        m.rotate(l.body, 0.05 * k, 0.0, 0.0);
        m.rotate(l.head, 0.45 * k, 0.0, 0.0);
        m.lift(l.body, 0.0, 1.0 * k, 0.0);
    }

}

impl Species for KarloffSp {
    fn attack_extras(&self, m: &mut KModel, e: &EState, attack_id: i32, t: f32, age: f32) {
        let l = m.lay.clone();
        match attack_id {
            1 => {
                self.bite(m, t);
            }
            2 => {
                self.ram(m, t, age);
            }
            3 => {
                self.tail_lash(m, t);
            }
            4 => {
                self.claw(m, t, 1);
            }
            6 => {
                self.claw(m, t, -1);
            }
            5 => {
                self.roar(m, t, age);
            }
            20 => {
                self.skull_guard(m, t);
            }
            _ => {}
        }
    }
    fn extras(&self, m: &mut KModel, e: &EState, age: f32) {
        let l = m.lay.clone();
        let f: f32 = (age * 0.13).sin() * 0.06 + (age * 0.37).sin() * 0.03;
        m.rotate(self.right_mandible, f, 0.0, -f * 0.5);
        m.rotate(self.left_mandible, f, 0.0, f * 0.5);
    }
    fn timing(&self, id: i32) -> Option<AtkTiming> {
        let a = attacks::karloff::ATTACKS.iter().copied().chain(attacks::karloff::GUARD_MOVE).find(|a| a.id == id)?;
        Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
    }
}

pub fn cfg() -> Cfg {
    Cfg {
        stride: 0.6,
        arm_swing: 0.38,
        tail_sway: 0.8,
        sink_drop: 2.66,
        death: ["body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;root:0,0,0@0,10,0", "root:80,0,-12@0,-12,0;neck:-42,10,0;neck2:-22,10,0;head:-12,0,75;jaw:30,0,0;right_arm:-160,0,-35;right_forearm:15,0,0;left_arm:30,0,-35;left_forearm:-40,0,0;right_leg:14,0,10;right_shin:-18,0,0;right_foot:80,0,0;left_leg:-30,0,-25;left_shin:60,0,0;left_foot:40,0,0;tail1:-85,0,0;tail2:-8,14,0;tail3:-6,16,0;tail4:-4,18,0;tail5:-2,16,0"],
        ..Cfg::default()
    }
}

/* CTOR JAVA:
        super(root, new String[0]);
        this.stride = 0.6f;
        this.armSwing = 0.38f;
        this.tailSway = 0.8f;
        this.sinkDrop = 2.66f;
        this.death("body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;root:0,0,0@0,10,0", "root:80,0,-12@0,-12,0;neck:-42,10,0;neck2:-22,10,0;head:-12,0,75;jaw:30,0,0;right_arm:-160,0,-35;right_forearm:15,0,0;left_arm:30,0,-35;left_forearm:-40,0,0;right_leg:14,0,10;right_shin:-18,0,0;right_foot:80,0,0;left_leg:-30,0,-25;left_shin:60,0,0;left_foot:40,0,0;tail1:-85,0,0;tail2:-8,14,0;tail3:-6,16,0;tail4:-4,18,0;tail5:-2,16,0");
*/
