// Gerado por rim-gen/gen_species.py a partir de SpinebackModel.java; ajustado a mao.
#![allow(unused_variables, unused_mut, clippy::all)]
use crate::anim::*;
use crate::attacks;
use std::f32::consts::PI;

const CORE_LEAD: f32 = 3.0;

pub struct SpinebackSp {
    quills: Pt,
    right_claw: Pt,
    left_claw: Pt,
    spines: Vec<Pt>,
    spine_side: Vec<f32>,
}

impl SpinebackSp {
    pub fn new(s: &Skel) -> Self {
        let mut spines = Vec::new();
        let mut sides = Vec::new();
        for (row, side) in [("spine_c", 0.0f32), ("right_spine_s", -1.0), ("left_spine_s", 1.0), ("right_spine_o", -1.0), ("left_spine_o", 1.0)] {
            for i in 1..=8 {
                match s.find(&format!("{}{}", row, i)) {
                    Some(p) => {
                        spines.push(p);
                        sides.push(side);
                    }
                    None => break,
                }
            }
        }
        SpinebackSp {
            quills: s.get("quills"),
            right_claw: s.get("right_claw"),
            left_claw: s.get("left_claw"),
            spines: spines.clone(),
            spine_side: sides,
        }
    }

    fn bristle(&self, m: &mut KModel, i: usize, raise: f32, splay: f32, age: f32) {
        let l = m.lay.clone();
        m.rotate(self.spines[i], raise + (age * 1.9 + (i as f32) * 1.3).sin() * 0.025 * (if raise.abs() > 0.0 { 1.0 } else { 0.0 }), 0.0, self.spine_side[i] * splay);
    }

    fn curl_tails(&self, m: &mut KModel, k: f32) {
        let l = m.lay.clone();
        
        for chain in l.tails.iter() {
            
            for &p in chain.iter() {
                m.s.cur[p].rx += k / (chain.len() as f32);
            }
        }
    }

    fn slash(&self, m: &mut KModel, t: f32, side: i32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::spineback::SLASH.impact as f32);
        let duration: f32 = (attacks::spineback::SLASH.duration as f32);
        let release: f32 = impact - 7.0;
        let wind: f32 = draw_back(t, release, impact);
        let strike: f32 = blow(t, release, impact, duration, 0.2);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.12);
        let arm = if side > 0 { l.right_arm } else { l.left_arm };
        let other = if side > 0 { l.left_arm } else { l.right_arm };
        m.rotate(l.body, core_wind * -0.12 + core * 0.2, (side as f32) * (core_wind * 0.35 - core * 0.5), (side as f32) * (core_wind * 0.06 - core * 0.06));
        m.lift(l.body, 0.0, -core_wind * 0.6 + core * 1.1, 0.0);
        m.sink(core_wind * 0.35 + core * 0.8);
        m.rotate(arm, wind * -2.0 + strike * -0.6, (side as f32) * (wind * 0.2 - strike * 0.6), (side as f32) * (wind * 0.6 - strike * 0.3));
        m.rotate(if side > 0 { l.right_forearm } else { l.left_forearm }, wind * -0.5 + strike * -0.15, 0.0, 0.0);
        m.rotate(if side > 0 { self.right_claw } else { self.left_claw }, wind * 0.4 - strike * 0.35, 0.0, 0.0);
        m.curl(&l.digits[if side > 0 { 0 } else { 1 }], wind * -0.6 + strike * 0.9);
        m.rotate(other, wind * -0.3 + strike * 0.4, 0.0, ((-side) as f32) * (wind * 0.1 + strike * 0.25));
        m.rotate(if side > 0 { l.left_forearm } else { l.right_forearm }, wind * -0.35 + strike * 0.2, 0.0, 0.0);
        m.rotate(if side > 0 { l.left_leg } else { l.right_leg }, core_wind * 0.12 - core * 0.15, 0.0, 0.0);
        m.rotate(l.jaw, wind * 0.3 + strike * 0.4, 0.0, 0.0);
        m.rotate(l.neck, 0.0, ((-side) as f32) * (core_wind * 0.25 - core * 0.3), 0.0);
        m.rotate(self.quills, wind * 0.15, 0.0, 0.0);
        m.counter_tail((side as f32) * (-core_wind * 0.2 + core * 0.3));
    }

    fn volley(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        'block3: {
            let mut impact: f32;
            'block2: {
                impact = (attacks::spineback::SPINES.impact as f32);
                let duration: f32 = (attacks::spineback::SPINES.duration as f32);
                let coil: f32 = draw_back(t, impact - 6.0, impact);
                let heave: f32 = blow(t, impact - 6.0, impact, duration, 0.15);
                m.rotate(l.body, coil * -0.25 + heave * 0.22, 0.0, 0.0);
                m.sink(coil * 0.5 + heave * 0.4);
                m.rotate(l.neck, coil * -0.2 + heave * 0.2, 0.0, 0.0);
                m.rotate(l.jaw, coil * 0.5, 0.0, 0.0);
                m.rotate(self.quills, coil * 0.45 - heave * 0.35, 0.0, 0.0);
                m.rotate(l.right_arm, coil * 0.2, 0.0, coil * 0.25);
                m.rotate(l.left_arm, coil * 0.2, 0.0, -coil * 0.25);
                self.curl_tails(m, coil * 0.4 - heave * 0.2);
                if !(t < impact) { break 'block2; }
                m.rotate(self.quills, (age * 2.2).sin() * 0.08, 0.0, (age * 1.7).sin() * 0.04);
                let build: f32 = t / impact;
                for i in 0..self.spines.len() {
                    let s: f32 = smooth(build * 1.6 - (i as f32) * 0.6 / (self.spines.len() as f32));
                    self.bristle(m, i, s * 0.45, s * 0.2, age);
                }
                break 'block3;
            }
            if !(t < impact + 6.0) { break 'block3; }
            let kick: f32 = 1.0 - (t - impact) / 6.0;
            for i in 0..self.spines.len() {
                self.bristle(m, i, -0.3 * kick, 0.1 * kick, age);
            }
        }
    }

    fn roll(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::spineback::ROLL.impact as f32);
        let k: f32 = if t < impact { smooth(t / impact) } else { (if t < 50.0 { 1.0 } else { 1.0 - smooth((t - 50.0) / 8.0) }) };
        m.rotate(l.body, 0.9 * k, 0.0, 0.0);
        m.rotate(l.neck, 0.8 * k, 0.0, 0.0);
        m.rotate(l.head, 0.6 * k, 0.0, 0.0);
        m.rotate(l.right_arm, -1.4 * k, 0.0, 0.4 * k);
        m.rotate(l.left_arm, -1.4 * k, 0.0, -0.4 * k);
        m.rotate(l.right_leg, -1.3 * k, 0.0, 0.0);
        m.rotate(l.left_leg, -1.3 * k, 0.0, 0.0);
        m.rotate(l.right_shin, 1.6 * k, 0.0, 0.0);
        m.rotate(l.left_shin, 1.6 * k, 0.0, 0.0);
        m.rotate(self.quills, 0.3 * k, 0.0, 0.0);
        self.curl_tails(m, 0.9 * k);
    }

    fn bite(&self, m: &mut KModel, t: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::spineback::BITE.impact as f32);
        let duration: f32 = (attacks::spineback::BITE.duration as f32);
        let release: f32 = impact - 6.0;
        let wind: f32 = draw_back(t, release, impact);
        let lunge: f32 = blow(t, release, impact, duration, 0.06);
        let core_wind: f32 = draw_back(t, release - 3.0, impact - 3.0);
        let core: f32 = blow(t, release - 3.0, impact - 3.0, duration, 0.05);
        m.rotate(l.body, core_wind * -0.15 + core * 0.15, 0.0, 0.0);
        m.lift(l.body, 0.0, -core_wind * 0.6 + core * 0.8, 0.0);
        m.sink(core_wind * 0.3 + core * 0.5);
        m.rotate(l.neck, wind * -0.35 + lunge * 0.35, 0.0, 0.0);
        m.rotate(l.head, wind * -0.15 + lunge * 0.1, 0.0, 0.0);
        m.rotate(l.jaw, (if t < impact { f32::max(wind, lunge) } else { 0.0 }) * 0.9, 0.0, 0.0);
        m.rotate(l.right_arm, wind * -0.3 + lunge * -0.5, 0.0, wind * 0.3);
        m.rotate(l.left_arm, wind * -0.3 + lunge * -0.5, 0.0, -wind * 0.3);
        m.curl(&l.digits[0], wind * -0.5 + lunge * 0.9);
        m.curl(&l.digits[1], wind * -0.5 + lunge * 0.9);
    }

    fn roar(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let impact: f32 = (attacks::spineback::ROAR.impact as f32);
        let duration: f32 = (attacks::spineback::ROAR.duration as f32);
        let rear: f32 = if t < impact { draw_back(t, impact - 7.0, impact) * 0.4 + smooth(t / impact) * 0.6 } else { held_blow(t, impact - 7.0, impact, duration) };
        let open: f32 = held_blow(t, impact - 5.0, impact, duration);
        m.rotate(l.body, rear * -0.3, 0.0, 0.0);
        m.lift(l.body, 0.0, -rear * 1.2, 0.0);
        m.rotate(l.neck, rear * -0.55, 0.0, 0.0);
        m.rotate(l.head, rear * -0.3, 0.0, open * (age * 1.6).sin() * 0.06);
        m.rotate(l.jaw, open * 1.0, 0.0, 0.0);
        m.rotate(l.right_arm, rear * -0.3, 0.0, rear * 0.8);
        m.rotate(l.left_arm, rear * -0.3, 0.0, -rear * 0.8);
        m.curl(&l.digits[0], rear * -0.5);
        m.curl(&l.digits[1], rear * -0.5);
        m.rotate(self.quills, rear * 0.35, 0.0, 0.0);
        for i in 0..self.spines.len() {
            self.bristle(m, i, 0.35 * rear, 0.25 * rear, age);
        }
        self.curl_tails(m, rear * 0.3);
    }

    fn bristle_guard(&self, m: &mut KModel, t: f32, age: f32) {
        let l = m.lay.clone();
        let k: f32 = m.guard_up(attacks::spineback::GUARD.impact, attacks::spineback::GUARD.duration, t);
        m.rotate(l.body, 0.4 * k, 0.9 * k, 0.1 * k);
        m.rotate(l.neck, 0.35 * k, -0.4 * k, 0.0);
        m.rotate(l.head, 0.2 * k, -0.3 * k, 0.0);
        m.rotate(l.right_arm, 0.3 * k, 0.0, -0.4 * k);
        m.rotate(l.left_arm, -0.6 * k, 0.0, 0.5 * k);
        m.rotate(l.left_forearm, -0.7 * k, 0.0, 0.0);
        m.sink(0.5 * k);
        m.rotate(self.quills, 0.45 * k + (age * 2.2).sin() * 0.05 * k, 0.0, 0.0);
        for i in 0..self.spines.len() {
            self.bristle(m, i, 0.5 * k, 0.3 * k, age);
        }
    }

}

impl Species for SpinebackSp {
    fn attack_extras(&self, m: &mut KModel, e: &EState, attack_id: i32, t: f32, age: f32) {
        let l = m.lay.clone();
        match attack_id {
            1 => {
                self.slash(m, t, 1);
            }
            6 => {
                self.slash(m, t, -1);
            }
            2 => {
                self.volley(m, t, age);
            }
            3 => {
                self.roll(m, t);
            }
            4 => {
                self.bite(m, t);
            }
            5 => {
                self.roar(m, t, age);
            }
            20 => {
                self.bristle_guard(m, t, age);
            }
            _ => {}
        }
    }
    fn extras(&self, m: &mut KModel, e: &EState, age: f32) {
        let l = m.lay.clone();
        if e.enraged {
            m.rotate(self.quills, 0.2 + (age * 0.9).sin() * 0.04, 0.0, 0.0);
            for i in 0..self.spines.len() {
                self.bristle(m, i, 0.18, 0.12, age);
            }
        }
    }
    fn timing(&self, id: i32) -> Option<AtkTiming> {
        let a = attacks::spineback::ATTACKS.iter().copied().chain(attacks::spineback::GUARD_MOVE).find(|a| a.id == id)?;
        Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
    }
}

pub fn cfg() -> Cfg {
    Cfg {
        stride: 0.55,
        arm_swing: 0.42,
        tail_sway: 0.7,
        sink_drop: 3.12,
        follow: vec![("tail_spear", [0.7, 0.3, 0.04, 0.5])],
        death: ["body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0;quills:40,0,0", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;root:0,0,0@0,14,0;quills:15,0,0", "root:70,0,10@0,-14,0;right_leg:30,0,12;right_shin:-30,0,0;right_foot:60,0,0;left_leg:5,0,-25;left_shin:40,0,0;left_foot:40,0,0;right_arm:-130,0,-35;right_forearm:25,0,0;left_arm:45,0,-35;left_forearm:-10,0,0;fingers*:45,0,0;neck:-45,0,0;head:-5,10,55;jaw:35,0,0;tail1:-33,0,0;tail2:-14,12,0;tail3:-8,14,0;tail4:-8,14,0;quills:20,0,0"],
        ..Cfg::default()
    }
}

/* CTOR JAVA:
        super(root, new String[0]);
        String[][] rows;
        this.stride = 0.55f;
        this.armSwing = 0.42f;
        this.tailSway = 0.7f;
        this.sinkDrop = 3.12f;
        ArrayList<ModelPart> found = new ArrayList<ModelPart>();
        ArrayList<Float> sides = new ArrayList<Float>();
        for (String[] row : rows = new String[][]{{"spine_c", "0"}, {"right_spine_s", "-1"}, {"left_spine_s", "1"}, {"right_spine_o", "-1"}, {"left_spine_o", "1"}}) {
            for (int i = 1; i <= 8 && this.getAnyDescendantWithName(row[0] + i).isPresent(); ++i) {
                found.add(this.get(row[0] + i));
                sides.add(Float.valueOf(Float.parseFloat(row[1])));
            }
        }
        this.spines = found.toArray(new ModelPart[0]);
        this.spineSide = new float[sides.size()];
        for (int i = 0; i < this.spineSide.length; ++i) {
            this.spineSide[i] = ((Float)sides.get(i)).floatValue();
        }
        this.follow("tail_spear", 0.7f, 0.3f, 0.04f, 0.5f);
        this.death("body:-16,0,0;neck*:-28,0,0;head:-14,0,0;jaw:50,0,0;right_arm:-105,0,30;left_arm:-105,0,-30;right_forearm:-35,0,0;left_forearm:-35,0,0;fingers*:-30,0,0;plates*:16,0,0;tail*:6,0,0;quills:40,0,0", "body:22,0,0;neck*:26,0,0;head:16,0,0;jaw:38,0,0;right_arm:12,0,10;left_arm:12,0,-10;right_leg:-38,0,0;left_leg:-38,0,0;right_shin:70,0,0;left_shin:70,0,0;right_foot:-32,0,0;left_foot:-32,0,0;fingers*:20,0,0;tail*:3,0,0;root:0,0,0@0,14,0;quills:15,0,0", "root:70,0,10@0,-14,0;right_leg:30,0,12;right_shin:-30,0,0;right_foot:60,0,0;left_leg:5,0,-25;left_shin:40,0,0;left_foot:40,0,0;right_arm:-130,0,-35;right_forearm:25,0,0;left_arm:45,0,-35;left_forearm:-10,0,0;fingers*:45,0,0;neck:-45,0,0;head:-5,10,55;jaw:35,0,0;tail1:-33,0,0;tail2:-14,12,0;tail3:-8,14,0;tail4:-8,14,0;quills:20,0,0");
*/
