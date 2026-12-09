// Gerado por rim-gen/gen_species.py a partir de RaijuModel.java; ajustado a mao.
#![allow(unused_variables, unused_mut, clippy::all)]
use crate::anim::*;
use crate::attacks;
use std::f32::consts::PI;

const CORE_LEAD: f32 = 3.0;

pub struct RaijuSp {
    right_mandible: Pt,
    left_mandible: Pt,
    inner_head: Pt,
}

impl RaijuSp {
    pub fn new(s: &Skel) -> Self {
        RaijuSp {
            right_mandible: s.get("right_mandible"),
            left_mandible: s.get("left_mandible"),
            inner_head: s.get("inner_head"),
        }
    }

    fn casing(&self, m: &mut KModel, open: f32, drop: f32) {
        let l = m.lay.clone();
        m.rotate(self.right_mandible, 0.0, 0.8 * open, 0.0);
        m.rotate(self.left_mandible, 0.0, -0.8 * open, 0.0);
        m.rotate(l.jaw, 0.9 * drop, 0.0, 0.0);
    }

    fn bite(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::raiju::BITE.impact as f32);
        let duration: f32 = (attacks::raiju::BITE.duration as f32);
        let release: f32 = impact - 6.0;
        let wind: f32 = draw_back(t, release, impact);
        let lunge: f32 = blow(t, release, impact, duration, 0.1);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.08);
        m.rotate(l.body, core_wind * -0.1 + core * 0.08, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_wind * 0.8 + core * 0.6, -core_wind * 1.5 + core * 2.0);
        m.sink(core * 0.4);
        m.rotate(l.right_arm, core_wind * -0.25 + core * 0.2, 0.0, 0.0);
        m.rotate(l.left_arm, core_wind * -0.25 + core * 0.2, 0.0, 0.0);
        m.rotate(l.neck, wind * -0.3 + lunge * 0.25, 0.0, 0.0);
        m.rotate(l.head, wind * -0.2 + lunge * 0.12, 0.0, 0.0);
        let gape: f32 = if t < impact { f32::max(wind, lunge) } else { 0.0 };
        self.casing(m, gape * 0.9, gape);
        m.counter_tail(0.0);
    }

    fn maul(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::raiju::MAUL.impact as f32);
        let duration: f32 = (attacks::raiju::MAUL.duration as f32);
        let wind: f32 = draw_back(t, impact - 6.0, impact);
        let drive: f32 = held_blow(t, impact - 6.0, impact, duration);
        m.rotate(l.body, wind * -0.12 + drive * 0.06, 0.0, 0.0);
        m.rotate(l.neck, wind * -0.35 + drive * 0.3, 0.0, 0.0);
        m.rotate(l.head, wind * -0.2 + drive * 0.2, 0.0, 0.0);
        self.casing(m, wind * 1.1, wind * 1.1 + drive * 0.15);
        m.sink(drive * 0.5);
        if t >= impact && t < impact + 26.0 {
            let k: f32 = 1.0 - smooth((t - impact - 18.0) / 8.0);
            let shake: f32 = (age * 1.4).sin() * 0.35 * k;
            m.rotate(l.neck, 0.0, shake, shake * 0.5);
            m.rotate(l.body, 0.0, -shake * 0.3, shake * 0.08);
            m.counter_tail(shake * 0.6);
        }
    }

    fn lunge(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let mut crouch: f32;
        let impact: f32 = (attacks::raiju::LUNGE.impact as f32);
        let duration: f32 = (attacks::raiju::LUNGE.duration as f32);
        let run_end: f32 = 36.0;
        crouch = if t < impact { draw_back(t, impact - 3.0, impact + 16.0) } else { 1.0 }; let f: f32 = crouch;
        let run: f32 = if t < impact { 0.0 } else { (if t < run_end { smooth((t - impact) / 4.0) } else { 1.0 - smooth((t - run_end) / 5.0) }) };
        let skid: f32 = if t >= run_end { envelope(t, run_end, run_end + 3.0, duration - 5.0, duration) } else { 0.0 };
        m.sink(crouch * 0.8 * (1.0 - run) + skid * 0.7);
        m.rotate(l.body, crouch * 0.08 - run * 0.05, 0.0, 0.0);
        m.rotate(l.neck, crouch * 0.15 - run * 0.1, 0.0, 0.0);
        self.casing(m, crouch * 0.4 + run * 0.4, crouch * 0.4 + run * 0.5);
        if run > 0.0 {
            let g: f32 = age * 0.8;
            let wr: f32 = g - 0.35 * (g).sin();
            m.rotate(l.right_arm, -(wr).cos() * 0.9 * run, 0.0, 0.0);
            m.rotate(l.left_arm, (wr).cos() * 0.9 * run, 0.0, 0.0);
            m.rotate(l.right_leg, (wr + 0.6).cos() * 0.8 * run, 0.0, 0.0);
            m.rotate(l.left_leg, -(wr + 0.6).cos() * 0.8 * run, 0.0, 0.0);
            m.lift(l.body, 0.0, f32::abs((wr).sin()) * 1.4 * run, 0.0);
            m.rotate(l.body, 0.0, (wr).sin() * 0.08 * run, 0.0);
            m.counter_tail(-(wr).sin() * 0.4 * run);
        }
    }

    fn tail_lash(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::raiju::TAIL.impact as f32);
        let duration: f32 = (attacks::raiju::TAIL.duration as f32);
        let release: f32 = impact - 8.0;
        let wind: f32 = draw_back(t, release, impact);
        let sweep: f32 = blow(t, release, impact, duration, 0.18);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.12);
        m.rotate(l.body, 0.0, core_wind * 0.3 - core * 0.4, 0.0);
        m.sink(core_wind * 0.4 + core * 0.5);
        m.rotate(l.right_arm, 0.0, 0.0, core * 0.25);
        m.rotate(l.left_arm, 0.0, 0.0, -core * 0.25);
        m.rotate(l.neck, 0.0, -core_wind * 0.25 + core * 0.35, 0.0);
        if l.tails.is_empty() {
            return;
        }
        let tail = &l.tails[0 as usize];
        for i in 0..tail.len() {
            let k: f32 = 1.0 - 0.4 * (i as f32) / ((((1) as f32).max((tail.len() - 1) as f32)) as f32);
            m.s.cur[tail[i]].ry += (wind * -0.7 + sweep * 1.0) * k * 4.0 / (tail.len() as f32);
        }
    }

    fn roar(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::raiju::ROAR.impact as f32);
        let duration: f32 = (attacks::raiju::ROAR.duration as f32);
        let rear: f32 = if t < impact { draw_back(t, impact - 7.0, impact) * 0.4 + smooth(t / impact) * 0.6 } else { held_blow(t, impact - 7.0, impact, duration) };
        let open: f32 = held_blow(t, impact - 5.0, impact, duration);
        m.rotate(l.body, rear * -0.3, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 2.0, 0.0);
        m.rotate(l.right_leg, rear * 0.2, 0.0, 0.0);
        m.rotate(l.left_leg, rear * 0.2, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.6, 0.0, rear * 0.3);
        m.rotate(l.left_arm, rear * -0.6, 0.0, -rear * 0.3);
        m.curl(&l.digits[0], rear * -0.5);
        m.curl(&l.digits[1], rear * -0.5);
        m.rotate(l.neck, rear * -0.5, 0.0, 0.0);
        m.rotate(l.head, rear * -0.3, 0.0, open * (age * 1.6).sin() * 0.06);
        self.casing(m, open, open);
        for i in 0..l.plates.len() {
            m.rotate(l.plates[i], rear * 0.3, 0.0, 0.0);
        }
        m.counter_tail(open * (age * 0.6).sin() * 0.3);
    }

    fn sidestep(&self, m: &mut KModel, e: &EState, t: f32) {
        let l = m.lay.clone();
        let k: f32 = m.guard_up(attacks::raiju::GUARD.impact, attacks::raiju::GUARD.duration, t);
        let yaw: f32 = e.yaw_deg * (PI / 180.0);
        let across: f64 = (e.dx as f64) * (yaw.cos() as f64) + (e.dz as f64) * (yaw.sin() as f64);
        let lean: f32 = ((across * 0.6) as f32).clamp(-1.0, 1.0) * k;
        m.sink(0.8 * k);
        m.rotate(l.body, -0.1 * k, 0.0, -0.3 * lean);
        m.rotate(l.right_leg, 0.0, 0.0, 0.35 * k);
        m.rotate(l.left_leg, 0.0, 0.0, -0.35 * k);
        m.rotate(l.right_arm, -0.2 * k, 0.0, 0.4 * k);
        m.rotate(l.left_arm, -0.2 * k, 0.0, -0.4 * k);
        m.rotate(l.neck, -0.35 * k, 0.3 * lean, 0.0);
        self.casing(m, 0.6 * k, 0.3 * k);
        m.counter_tail(-0.6 * lean);
    }

}

impl Species for RaijuSp {
    fn attack_extras(&self, m: &mut KModel, e: &EState, attack_id: i32, t: f32, age: f32) {
        let l = m.lay.clone();
        match attack_id {
            1 => {
                self.bite(m, t);
            }
            2 => {
                self.maul(m, t, age);
            }
            3 => {
                self.lunge(m, t, age);
            }
            4 => {
                self.tail_lash(m, t);
            }
            5 => {
                self.roar(m, t, age);
            }
            20 => {
                self.sidestep(m, e, t);
            }
            _ => {}
        }
    }
    fn extras(&self, m: &mut KModel, e: &EState, age: f32) {
        let l = m.lay.clone();
        let twitch: f32 = (age * 0.3).sin() * 0.05;
        m.rotate(self.right_mandible, 0.0, twitch, 0.0);
        m.rotate(self.left_mandible, 0.0, -twitch, 0.0);
        let open: f32 = ((m.s.cur[self.right_mandible].ry / 0.8)).clamp(0.0, 1.0);
        m.lift(self.inner_head, 0.0, -0.5 * open, -2.5 * open);
    }
    fn timing(&self, id: i32) -> Option<AtkTiming> {
        let a = attacks::raiju::ATTACKS.iter().copied().chain(attacks::raiju::GUARD_MOVE).find(|a| a.id == id)?;
        Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
    }
}

pub fn cfg() -> Cfg {
    Cfg {
        quadruped: true,
        stride: 0.7,
        arm_swing: 0.65,
        tail_sway: 1.3,
        sink_drop: 1.8,
        follow: vec![("right_mandible", [1.0, 0.35, 0.0, 0.4]), ("left_mandible", [1.0, 0.35, 0.0, 0.4])],
        death: ["body:-26,0,0;neck*:-30,0,0;head:-12,0,0;jaw:50,0,0;right_arm:-75,0,25;left_arm:-75,0,-25;right_forearm:-30,0,0;left_forearm:-30,0,0;right_leg:18,0,0;left_leg:18,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:-3,0,0;right_mandible:0,40,0;left_mandible:0,-40,0", "body:10,0,0;neck*:30,0,0;head:14,0,0;jaw:36,0,0;right_arm:-28,0,12;left_arm:-28,0,-12;right_forearm:60,0,0;left_forearm:60,0,0;right_leg:-30,0,8;left_leg:-30,0,-8;right_shin:60,0,0;left_shin:60,0,0;tail*:3,0,0;root:0,0,0@0,5,0", "root:0,0,-10@0,14,0;right_leg:-40,0,65;right_shin:30,0,0;left_leg:20,0,-70;left_shin:20,0,0;right_arm:-70,0,65;right_forearm:10,0,0;left_arm:-10,0,-65;left_forearm:20,0,0;neck:6,-20,0;head:8,-15,-25;jaw:40,0,0;right_mandible:0,35,0;left_mandible:0,-30,0;tail1:4,-10,0;tail2:0,-14,0;tail3:0,-16,0;tail4:0,-12,0;tail5:0,-8,0"],
        ..Cfg::default()
    }
}

/* CTOR JAVA:
        super(root, new String[0]);
        this.quadruped = true;
        this.stride = 0.7f;
        this.armSwing = 0.65f;
        this.tailSway = 1.3f;
        this.sinkDrop = 1.8f;
        this.rightMandible = this.get("right_mandible");
        this.leftMandible = this.get("left_mandible");
        this.innerHead = this.get("inner_head");
        this.follow("right_mandible", 1.0f, 0.35f, 0.0f, 0.4f);
        this.follow("left_mandible", 1.0f, 0.35f, 0.0f, 0.4f);
        this.death("body:-26,0,0;neck*:-30,0,0;head:-12,0,0;jaw:50,0,0;right_arm:-75,0,25;left_arm:-75,0,-25;right_forearm:-30,0,0;left_forearm:-30,0,0;right_leg:18,0,0;left_leg:18,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:-3,0,0;right_mandible:0,40,0;left_mandible:0,-40,0", "body:10,0,0;neck*:30,0,0;head:14,0,0;jaw:36,0,0;right_arm:-28,0,12;left_arm:-28,0,-12;right_forearm:60,0,0;left_forearm:60,0,0;right_leg:-30,0,8;left_leg:-30,0,-8;right_shin:60,0,0;left_shin:60,0,0;tail*:3,0,0;root:0,0,0@0,5,0", "root:0,0,-10@0,14,0;right_leg:-40,0,65;right_shin:30,0,0;left_leg:20,0,-70;left_shin:20,0,0;right_arm:-70,0,65;right_forearm:10,0,0;left_arm:-10,0,-65;left_forearm:20,0,0;neck:6,-20,0;head:8,-15,-25;jaw:40,0,0;right_mandible:0,35,0;left_mandible:0,-30,0;tail1:4,-10,0;tail2:0,-14,0;tail3:0,-16,0;tail4:0,-12,0;tail5:0,-8,0");
*/
