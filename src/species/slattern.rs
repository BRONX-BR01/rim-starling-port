// Gerado por rim-gen/gen_species.py a partir de SlatternModel.java; ajustado a mao.
#![allow(unused_variables, unused_mut, clippy::all)]
use crate::anim::*;
use crate::attacks;
use std::f32::consts::PI;

const CORE_LEAD: f32 = 3.0;

pub struct SlatternSp {
    chest_spike: Pt,
    right_hammer: Pt,
    left_hammer: Pt,
    neck2: Pt,
}

impl SlatternSp {
    pub fn new(s: &Skel) -> Self {
        SlatternSp {
            chest_spike: s.get("chest_spike"),
            right_hammer: s.get("right_hammer"),
            left_hammer: s.get("left_hammer"),
            neck2: s.get("neck2"),
        }
    }

    fn flare_crown(&self, m: &mut KModel, k: f32) {
        let l = m.lay.clone();
        m.rotate(self.right_hammer, 0.0, -0.12 * k, 0.15 * k);
        m.rotate(self.left_hammer, 0.0, 0.12 * k, -0.15 * k);
    }

    fn neck_strike(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::slattern::NECK.impact as f32);
        let duration: f32 = (attacks::slattern::NECK.duration as f32);
        let release: f32 = impact - 8.0;
        let wind: f32 = draw_back(t, release, impact);
        let strike: f32 = blow(t, release, impact, duration, 0.1);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.08);
        let mid: f32 = blow(t, release - 1.5, impact - 1.5, duration, 0.1);
        let mid_wind: f32 = draw_back(t, release - 1.5, impact - 1.5);
        m.rotate(l.body, core_wind * -0.2 + core * 0.2, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_wind * 1.2 + core * 1.5, 0.0);
        m.sink(core_wind * 0.3 + core * 0.8);
        m.rotate(l.neck, mid_wind * -0.45 + mid * 0.45, 0.0, 0.0);
        m.rotate(self.neck2, wind * -0.35 + strike * 0.35, 0.0, 0.0);
        m.rotate(l.head, wind * -0.2 + strike * 0.2, 0.0, 0.0);
        m.rotate(l.jaw, (if t < impact { f32::max(wind, strike) } else { 0.0 }) * 0.8, 0.0, 0.0);
        m.lift(self.chest_spike, 0.0, 0.0, -5.0 * strike);
        m.rotate(l.right_arm, wind * -0.3 + strike * -0.5, 0.0, wind * 0.3);
        m.rotate(l.left_arm, wind * -0.3 + strike * -0.5, 0.0, -wind * 0.3);
        m.curl(&l.digits[0], wind * -0.5 + strike * 0.8);
        m.curl(&l.digits[1], wind * -0.5 + strike * 0.8);
        m.rotate(l.right_leg, -core * 0.15, 0.0, 0.0);
        m.rotate(l.left_leg, core * 0.12, 0.0, 0.0);
        for chain in l.tails.iter() {
            m.s.cur[chain[0]].rx += core_wind * 0.12 - core * 0.15;
        }
    }

    fn tail_storm(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::slattern::TAILS.impact as f32);
        let duration: f32 = (attacks::slattern::TAILS.duration as f32);
        let release: f32 = impact - 9.0;
        let wind: f32 = draw_back(t, release, impact);
        let sweep: f32 = blow(t, release, impact, duration, 0.2);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.15);
        m.rotate(l.body, core_wind * 0.06, core_wind * -0.4 + core * 0.9, 0.0);
        m.sink(core_wind * 0.4 + core * 0.6);
        m.rotate(l.right_arm, 0.0, 0.0, core * 0.6);
        m.rotate(l.left_arm, 0.0, 0.0, -core * 0.6);
        m.rotate(l.neck, 0.0, core_wind * 0.3 - core * 0.45, 0.0);
        m.rotate(l.jaw, wind * 0.5, 0.0, 0.0);
        for c in 0..l.tails.len() {
            let chain = &l.tails[c as usize];
            let spread: f32 = if c == 0 { 0.0 } else { (if c == 1 { 0.35 } else { -0.35 }) };
            for i in 0..chain.len() {
                let k: f32 = 1.0 - 0.4 * (i as f32) / ((((1) as f32).max((chain.len() - 1) as f32)) as f32);
                m.s.cur[chain[i]].ry += ((wind * 0.7 - sweep * 1.1) * k + spread * sweep) * 3.0 / (chain.len() as f32);
                m.s.cur[chain[i]].rx += sweep * 0.15 * k / (chain.len() as f32);
            }
        }
    }

    fn stomp(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::slattern::STOMP.impact as f32);
        let duration: f32 = (attacks::slattern::STOMP.duration as f32);
        let release: f32 = impact - 8.0;
        let raise: f32 = draw_back(t, release, impact);
        let down: f32 = blow(t, release, impact, duration, 0.05);
        let core_lift: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.05);
        m.rotate(l.body, core_lift * -0.25 + core * 0.2, 0.0, core_lift * 0.08);
        m.lift(l.body, 0.0, -core_lift * 1.5 + core * 2.0, 0.0);
        m.rotate(l.right_leg, raise * -1.1 + down * -0.2, 0.0, 0.0);
        m.rotate(l.right_shin, raise * 0.9, 0.0, 0.0);
        m.rotate(l.right_foot, raise * 0.3, 0.0, 0.0);
        m.rotate(l.left_leg, core_lift * 0.1 - core * 0.15, 0.0, 0.0);
        m.rotate(l.left_shin, core * 0.3, 0.0, 0.0);
        m.rotate(l.right_arm, 0.0, 0.0, core_lift * 0.5);
        m.rotate(l.left_arm, 0.0, 0.0, -core_lift * 0.5);
        m.rotate(l.neck, core_lift * -0.3 + core * 0.3, 0.0, 0.0);
        m.rotate(l.jaw, raise * 0.6, 0.0, 0.0);
        for chain in l.tails.iter() {
            m.s.cur[chain[0]].rx += core_lift * 0.15 - core * 0.1;
        }
    }

    fn sonic(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::slattern::SONIC.impact as f32);
        let duration: f32 = (attacks::slattern::SONIC.duration as f32);
        let rear: f32 = draw_back(t, impact - 7.0, impact);
        let blast: f32 = held_blow(t, impact - 7.0, impact, duration);
        m.rotate(l.body, rear * -0.2 + blast * 0.05, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 1.5, 0.0);
        m.rotate(l.neck, rear * -0.5 + blast * 0.25, 0.0, 0.0);
        m.rotate(self.neck2, rear * -0.5 + blast * 0.3, 0.0, 0.0);
        m.rotate(l.head, rear * -0.4 + blast * 0.15, 0.0, blast * (age * 2.0).sin() * 0.05);
        m.rotate(l.jaw, rear * 0.6 + blast * 1.2, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.4, 0.0, rear * 0.6 + blast * 0.3);
        m.rotate(l.left_arm, rear * -0.4, 0.0, -rear * 0.6 - blast * 0.3);
        self.flare_crown(m, f32::max(rear, blast));
        for i in 0..l.plates.len() {
            m.rotate(l.plates[i], f32::max(rear, blast) * -(0.2 + (i as f32) * 0.04), 0.0, 0.0);
        }
    }

    fn roar(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::slattern::ROAR.impact as f32);
        let duration: f32 = (attacks::slattern::ROAR.duration as f32);
        let rear: f32 = if t < impact { draw_back(t, impact - 7.0, impact) * 0.4 + smooth(t / impact) * 0.6 } else { held_blow(t, impact - 7.0, impact, duration) };
        let open: f32 = held_blow(t, impact - 5.0, impact, duration);
        m.rotate(l.body, rear * -0.25, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 1.5, 0.0);
        m.rotate(l.neck, rear * -0.6, 0.0, 0.0);
        m.rotate(self.neck2, rear * -0.4, 0.0, 0.0);
        m.rotate(l.head, rear * -0.4, 0.0, open * (age * 1.4).sin() * 0.06);
        m.rotate(l.jaw, open * 1.2, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.3, 0.0, rear * 0.9);
        m.rotate(l.left_arm, rear * -0.3, 0.0, -rear * 0.9);
        m.curl(&l.digits[0], rear * -0.5);
        m.curl(&l.digits[1], rear * -0.5);
        self.flare_crown(m, rear);
        for i in 0..l.plates.len() {
            m.rotate(l.plates[i], rear * -(0.22 + (i as f32) * 0.04), 0.0, 0.0);
        }
        for chain in l.tails.iter() {
            m.s.cur[chain[0]].rx += rear * 0.35;
        }
    }

}

impl Species for SlatternSp {
    fn attack_extras(&self, m: &mut KModel, e: &EState, attack_id: i32, t: f32, age: f32) {
        let l = m.lay.clone();
        match attack_id {
            1 => {
                self.neck_strike(m, t);
            }
            2 => {
                self.tail_storm(m, t, age);
            }
            3 => {
                self.stomp(m, t);
            }
            4 => {
                self.sonic(m, t, age);
            }
            5 => {
                self.roar(m, t, age);
            }
            20 => {
                let k: f32 = m.guard_up(attacks::slattern::GUARD.impact, attacks::slattern::GUARD.duration, t);
                m.cross_guard(k, 1.4, 0.6, 1.0, 0.75);
                self.flare_crown(m, 0.8 * k);
                for chain in l.tails.iter() {
                    m.s.cur[chain[0]].rx += 0.25 * k;
                }
            }
            _ => {}
        }
    }
    fn extras(&self, m: &mut KModel, e: &EState, age: f32) {
        let l = m.lay.clone();
        for i in 1..l.tails.len() {
            let chain = &l.tails[i as usize];
            for j in 0..chain.len() {
                m.rotate(chain[j], (age * 0.07 + (i as f32) * 2.1 - (j as f32) * 0.7).sin() * 0.06, (age * 0.09 + (i as f32) * 1.3 - (j as f32) * 0.6).sin() * 0.1, 0.0);
            }
        }
    }
    fn timing(&self, id: i32) -> Option<AtkTiming> {
        let a = attacks::slattern::ATTACKS.iter().copied().chain(attacks::slattern::GUARD_MOVE).find(|a| a.id == id)?;
        Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
    }
}

pub fn cfg() -> Cfg {
    Cfg {
        stride: 0.5,
        arm_swing: 0.32,
        tail_sway: 1.0,
        sink_drop: 4.24,
        tail_prefixes: vec!["tail", "ltail", "rtail"],
        death: ["body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0;neck*:-20,0,0", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;root:0,0,0@0,15,0", "root:80,0,10@0,-15,0;neck:-42,10,0;neck2:-22,12,0;head:-18,10,22;jaw:12,0,0;right_arm:-160,0,-35;right_forearm:15,0,0;left_arm:45,0,-35;left_forearm:-10,0,0;fingers*:40,0,0;right_leg:5,0,10;right_shin:-20,0,0;right_foot:80,0,0;left_leg:5,0,-25;left_shin:20,0,0;left_foot:80,0,0;tail1:-85,0,0;tail2:-8,12,0;tail3:-6,14,0;tail4:-4,14,0;rtail1:-95,0,-35;rtail2:-6,-12,0;rtail3:-4,-14,0;ltail1:-95,0,40;ltail2:-6,14,0;ltail3:-4,16,0"],
        ..Cfg::default()
    }
}

/* CTOR JAVA:
        super(root, "tail", "ltail", "rtail");
        this.stride = 0.5f;
        this.armSwing = 0.32f;
        this.tailSway = 1.0f;
        this.sinkDrop = 4.24f;
        this.death("body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0;neck*:-20,0,0", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;root:0,0,0@0,15,0", "root:80,0,10@0,-15,0;neck:-42,10,0;neck2:-22,12,0;head:-18,10,22;jaw:12,0,0;right_arm:-160,0,-35;right_forearm:15,0,0;left_arm:45,0,-35;left_forearm:-10,0,0;fingers*:40,0,0;right_leg:5,0,10;right_shin:-20,0,0;right_foot:80,0,0;left_leg:5,0,-25;left_shin:20,0,0;left_foot:80,0,0;tail1:-85,0,0;tail2:-8,12,0;tail3:-6,14,0;tail4:-4,14,0;rtail1:-95,0,-35;rtail2:-6,-12,0;rtail3:-4,-14,0;ltail1:-95,0,40;ltail2:-6,14,0;ltail3:-4,16,0");
*/
