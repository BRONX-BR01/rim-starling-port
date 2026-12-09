//! A camada de animacao dos gigantes: `GiantLeg` (IK de duas juntas que poe o pe no chao de
//! verdade), `GiantRig` (tranco, caça, `stopped`, carne que treme) e o que o modelo recebe de
//! cada entidade (`GiantIn`). Port do `client/render/entity/giant` do original.
//!
//! As contas de quaternio seguem a JOML (`rotationZYX`, `transformInverse`, `slerp`,
//! `rotationTo`, `get(Matrix3f)`), para dar os mesmos angulos do Java.

use crate::anim::{Pt, P};
use crate::gait::{self, Body, Foot, GiantGait, Spring};

// ---- quaternio (JOML) -----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Q {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Default for Q {
    fn default() -> Q {
        Q::ID
    }
}

type V = [f32; 3];

impl Q {
    pub const ID: Q = Q { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    /// `rotationZYX(z, y, x)` da JOML.
    pub fn zyx(angle_z: f32, angle_y: f32, angle_x: f32) -> Q {
        let (sx, cx) = (angle_x * 0.5).sin_cos();
        let (sy, cy) = (angle_y * 0.5).sin_cos();
        let (sz, cz) = (angle_z * 0.5).sin_cos();
        let cycz = cy * cz;
        let sysz = sy * sz;
        let sycz = sy * cz;
        let cysz = cy * sz;
        Q { w: cx * cycz + sx * sysz, x: sx * cycz - cx * sysz, y: cx * sycz + sx * cysz, z: cx * cysz - sx * sycz }
    }

    pub fn of(p: &P) -> Q {
        Q::zyx(p.rz, p.ry, p.rx)
    }

    pub fn rot_x(a: f32) -> Q {
        let (s, c) = (a * 0.5).sin_cos();
        Q { x: s, y: 0.0, z: 0.0, w: c }
    }

    pub fn rot_y(a: f32) -> Q {
        let (s, c) = (a * 0.5).sin_cos();
        Q { x: 0.0, y: s, z: 0.0, w: c }
    }

    /// `this.mul(q)` = this * q.
    pub fn mul(self, q: Q) -> Q {
        Q {
            x: self.w * q.x + self.x * q.w + self.y * q.z - self.z * q.y,
            y: self.w * q.y - self.x * q.z + self.y * q.w + self.z * q.x,
            z: self.w * q.z + self.x * q.y - self.y * q.x + self.z * q.w,
            w: self.w * q.w - self.x * q.x - self.y * q.y - self.z * q.z,
        }
    }

    pub fn conj(self) -> Q {
        Q { x: -self.x, y: -self.y, z: -self.z, w: self.w }
    }

    /// `transform(v)` (gira `v`).
    pub fn tr(self, v: V) -> V {
        let (x, y, z, w) = (self.x, self.y, self.z, self.w);
        let xx = x * x;
        let yy = y * y;
        let zz = z * z;
        let ww = w * w;
        let xy = x * y;
        let xz = x * z;
        let yz = y * z;
        let xw = x * w;
        let zw = z * w;
        let yw = y * w;
        let k = 1.0 / (xx + yy + zz + ww);
        [
            ((xx - yy - zz + ww) * v[0] + 2.0 * (xy - zw) * v[1] + 2.0 * (xz + yw) * v[2]) * k,
            (2.0 * (xy + zw) * v[0] + (yy - xx - zz + ww) * v[1] + 2.0 * (yz - xw) * v[2]) * k,
            (2.0 * (xz - yw) * v[0] + 2.0 * (yz + xw) * v[1] + (zz - xx - yy + ww) * v[2]) * k,
        ]
    }

    /// `transformInverse(v)`.
    pub fn tr_inv(self, v: V) -> V {
        self.conj().tr(v)
    }

    /// `slerp` da JOML (sem normalizar no fim).
    pub fn slerp(self, t: Q, alpha: f32) -> Q {
        let cosom = self.x * t.x + self.y * t.y + self.z * t.z + self.w * t.w;
        let abs = cosom.abs();
        let (scale0, mut scale1);
        if 1.0 - abs > 1e-6 {
            let sin_sqr = 1.0 - abs * abs;
            let sinom = 1.0 / sin_sqr.sqrt();
            let omega = (sin_sqr * sinom).atan2(abs);
            scale0 = ((1.0 - alpha) * omega).sin() * sinom;
            scale1 = (alpha * omega).sin() * sinom;
        } else {
            scale0 = 1.0 - alpha;
            scale1 = alpha;
        }
        if cosom < 0.0 {
            scale1 = -scale1;
        }
        Q {
            x: scale0 * self.x + scale1 * t.x,
            y: scale0 * self.y + scale1 * t.y,
            z: scale0 * self.z + scale1 * t.z,
            w: scale0 * self.w + scale1 * t.w,
        }
    }

    /// `rotationTo(from, to)`: o menor giro de `from` para `to`.
    pub fn rotation_to(from: V, to: V) -> Q {
        let fl = len(from);
        let tl = len(to);
        let fx = [from[0] / fl, from[1] / fl, from[2] / fl];
        let tx = [to[0] / tl, to[1] / tl, to[2] / tl];
        let dot = fx[0] * tx[0] + fx[1] * tx[1] + fx[2] * tx[2];
        if dot < -1.0 + 1e-6 {
            // 180 graus: qualquer eixo perpendicular (o da JOML)
            let (mut x, mut y, mut z) = (fx[1], -fx[0], 0.0f32);
            if x * x + y * y < 1e-12 {
                x = 0.0;
                y = fx[2];
                z = -fx[1];
            }
            let l = (x * x + y * y + z * z).sqrt();
            return Q { x: x / l, y: y / l, z: z / l, w: 0.0 };
        }
        let sd2 = ((1.0 + dot) * 2.0).sqrt();
        let isd2 = 1.0 / sd2;
        let c = cross(fx, tx);
        let q = Q { x: c[0] * isd2, y: c[1] * isd2, z: c[2] * isd2, w: sd2 * 0.5 };
        q.normalized()
    }

    pub fn normalized(self) -> Q {
        let l = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        Q { x: self.x / l, y: self.y / l, z: self.z / l, w: self.w / l }
    }

    /// `GiantLeg.eulerZYX`: de volta a (xRot, yRot, zRot).
    pub fn euler_zyx(self) -> V {
        let (x, y, z, w) = (self.x, self.y, self.z, self.w);
        let w2 = w * w;
        let x2 = x * x;
        let y2 = y * y;
        let z2 = z * z;
        let zw = z * w;
        let xy = x * y;
        let xz = x * z;
        let yw = y * w;
        let yz = y * z;
        let xw = x * w;
        let m00 = w2 + x2 - z2 - y2;
        let m01 = xy + zw + zw + xy;
        let m02 = xz - yw + xz - yw;
        let m11 = y2 - z2 + w2 - x2;
        let m12 = yz + yz + xw + xw;
        let m21 = yz + yz - xw - xw;
        let m22 = z2 - y2 - x2 + w2;
        let r20 = m02;
        let ry = (-r20).clamp(-1.0, 1.0).asin();
        if r20.abs() < 0.99999 {
            [m12.atan2(m22), ry, m01.atan2(m00)]
        } else {
            [(-m21).atan2(m11), ry, 0.0]
        }
    }
}

fn len(v: V) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn len_sq(v: V) -> f32 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn norm(v: V) -> V {
    let l = len(v);
    [v[0] / l, v[1] / l, v[2] / l]
}

fn mlerp(a: f32, from: f32, to: f32) -> f32 {
    from + a * (to - from)
}

// ---- GiantLeg -------------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct GiantLeg {
    chain: Vec<Pt>,
    pub leg: Pt,
    pub shin: Pt,
    pub foot: Pt,
    ready: bool,
    thigh: f32,
    thigh_rest: f32,
    calf: f32,
    calf_rest: f32,
    foot_rest: f32,
    pub knee_bend: f32,
    pub swing: f32,
    elbow: bool,
    general: bool,
    leg_rest_q: Q,
    shin_rest_q: Q,
    foot_rest_q: Q,
    to_knee: V,
    to_ankle: V,
    nearest: bool,
    upright: bool,
    foot_rest_in_model: Q,
}

impl GiantLeg {
    pub fn new(chain: &[Pt], leg: Pt, shin: Pt, foot: Pt, elbow: bool) -> GiantLeg {
        GiantLeg { chain: chain.to_vec(), leg, shin, foot, elbow, ..GiantLeg::default() }
    }

    pub fn general(mut self) -> GiantLeg {
        self.general = true;
        self
    }

    pub fn nearest(mut self) -> GiantLeg {
        self.nearest = true;
        self
    }

    pub fn upright(mut self) -> GiantLeg {
        self.upright = true;
        self
    }

    fn chain_rotation(&self, s: &[P]) -> Q {
        let mut q = Q::ID;
        for &p in &self.chain {
            q = q.mul(Q::of(&s[p]));
        }
        q
    }

    pub fn capture(&mut self, s: &[P]) {
        if self.ready {
            return;
        }
        let (leg, shin, foot) = (s[self.leg], s[self.shin], s[self.foot]);
        self.leg_rest_q = Q::of(&leg);
        self.shin_rest_q = Q::of(&shin);
        self.foot_rest_q = Q::of(&foot);
        self.to_knee = [shin.x, shin.y, shin.z];
        self.to_ankle = [foot.x, foot.y, foot.z];
        self.thigh = (shin.y * shin.y + shin.z * shin.z).sqrt();
        self.thigh_rest = shin.z.atan2(shin.y);
        self.calf = (foot.y * foot.y + foot.z * foot.z).sqrt();
        self.calf_rest = foot.z.atan2(foot.y);
        self.foot_rest = leg.rx + shin.rx + foot.rx;
        self.foot_rest_in_model = self.chain_rotation(s).mul(self.leg_rest_q).mul(self.shin_rest_q).mul(self.foot_rest_q);
        self.ready = true;
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn reach(&self) -> f32 {
        self.thigh + self.calf
    }

    pub fn to_hip(&self, s: &[P], x: f32, y: f32, z: f32) -> V {
        let mut v = [x, y, z];
        for &p in &self.chain {
            let c = s[p];
            v = [v[0] - c.x, v[1] - c.y, v[2] - c.z];
            v = Q::of(&c).tr_inv(v);
        }
        let l = s[self.leg];
        [v[0] - l.x, v[1] - l.y, v[2] - l.z]
    }

    pub fn overreach(&self, s: &[P], x: f32, y: f32, z: f32, margin: f32) -> f32 {
        let mut v = self.to_hip(s, x, y, z);
        if self.upright {
            v = self.chain_rotation(s).tr(v);
        }
        let flat = v[0] * v[0] + v[2] * v[2];
        let limit = self.reach() * margin;
        if flat >= limit * limit {
            return v[1].max(0.0);
        }
        (v[1] - (limit * limit - flat).sqrt()).max(0.0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn solve(&mut self, s: &mut [P], x: f32, y: f32, z: f32, pitch: f32, twist: f32, weight: f32) {
        if weight <= 0.0 {
            return;
        }
        if self.general {
            self.solve_rolled(s, x, y, z, pitch, twist, weight);
            return;
        }
        let mut v = self.to_hip(s, x, y, z);
        let parent = if self.upright { Some(self.chain_rotation(s)) } else { None };
        if let Some(p) = parent {
            v = p.tr(v);
        }
        let out = (-v[0]).atan2(v[1]);
        let down = (v[0] * v[0] + v[1] * v[1]).sqrt();
        let d = (down * down + v[2] * v[2]).sqrt();
        let d = d.clamp((self.thigh - self.calf).abs() * 1.02 + 0.01, (self.thigh + self.calf) * 0.999);
        let aim = v[2].atan2(down);
        let g1 = ((d * d + self.thigh * self.thigh - self.calf * self.calf) / (2.0 * d * self.thigh)).clamp(-1.0, 1.0).acos();
        let g2 = ((d * d + self.calf * self.calf - self.thigh * self.thigh) / (2.0 * d * self.calf)).clamp(-1.0, 1.0).acos();
        let thigh_dir = if self.elbow { aim + g1 } else { aim - g1 };
        let shin_dir = if self.elbow { aim - g2 } else { aim + g2 };
        let a1 = thigh_dir - self.thigh_rest;
        let a2 = shin_dir - self.calf_rest;
        self.knee_bend = g1 + g2;
        self.swing = thigh_dir;
        if let Some(parent) = parent {
            let in_model = Q::zyx(out, 0.0, a1);
            blend_to(&mut s[self.leg], parent.conj().mul(in_model), weight);
            s[self.shin].rx = mlerp(weight, s[self.shin].rx, a2 - a1);
            let shin_q = Q::of(&s[self.shin]);
            let foot_at = Q::rot_y(twist).mul(Q::rot_x(pitch)).mul(self.foot_rest_in_model);
            blend_to(&mut s[self.foot], in_model.mul(shin_q).conj().mul(foot_at), weight);
            return;
        }
        let leg = &mut s[self.leg];
        leg.rx = mlerp(weight, leg.rx, a1);
        leg.ry = mlerp(weight, leg.ry, 0.0);
        leg.rz = mlerp(weight, leg.rz, out);
        s[self.shin].rx = mlerp(weight, s[self.shin].rx, a2 - a1);
        let foot = &mut s[self.foot];
        foot.rx = mlerp(weight, foot.rx, self.foot_rest + pitch - a2);
        foot.ry = mlerp(weight, foot.ry, twist);
        foot.rz = mlerp(weight, foot.rz, -out);
    }

    #[allow(clippy::too_many_arguments)]
    fn solve_rolled(&mut self, s: &mut [P], x: f32, y: f32, z: f32, pitch: f32, twist: f32, weight: f32) {
        let target = self.to_hip(s, x, y, z);
        let p = self.shin_rest_q.tr_inv(self.to_knee);
        let a = p[1] * self.to_ankle[1] + p[2] * self.to_ankle[2];
        let b = p[2] * self.to_ankle[1] - p[1] * self.to_ankle[2];
        let c = p[0] * self.to_ankle[0];
        let r = (a * a + b * b).sqrt();
        let base = len_sq(self.to_knee) + len_sq(self.to_ankle);
        let mut bend = 0.0;
        if r > 1.0e-4 {
            let d2 = len_sq(target).clamp(base + 2.0 * (c - r) + 0.01, base + 2.0 * (c + r) - 0.01);
            let phi = b.atan2(a);
            let off = (((d2 - base) * 0.5 - c) / r).clamp(-1.0, 1.0).acos();
            let b1 = gait::wrap_degrees((phi + off) * 57.295776) * (std::f32::consts::PI / 180.0);
            let b2 = gait::wrap_degrees((phi - off) * 57.295776) * (std::f32::consts::PI / 180.0);
            let want_up = self.elbow;
            let up1 = b1 >= 0.0;
            let up2 = b2 >= 0.0;
            bend = if self.nearest {
                if b1.abs() < b2.abs() { b1 } else { b2 }
            } else if up1 == up2 {
                if b1.abs() < b2.abs() { b1 } else { b2 }
            } else if up1 == want_up {
                b1
            } else {
                b2
            };
        }
        let shin_q = self.shin_rest_q.mul(Q::rot_x(bend));
        let reach = add(shin_q.tr(self.to_ankle), self.to_knee);
        let from = norm(self.leg_rest_q.tr(reach));
        let leg_q = if len_sq(target) > 1.0e-6 { Q::rotation_to(from, norm(target)).mul(self.leg_rest_q) } else { self.leg_rest_q };
        let foot_at = Q::rot_y(twist).mul(Q::rot_x(pitch)).mul(self.leg_rest_q).mul(self.shin_rest_q).mul(self.foot_rest_q);
        let foot_q = leg_q.mul(shin_q).conj().mul(foot_at);
        self.knee_bend = bend.abs();
        self.swing = 0.0;
        blend_to(&mut s[self.leg], leg_q, weight);
        blend_to(&mut s[self.shin], shin_q, weight);
        blend_to(&mut s[self.foot], foot_q, weight);
    }
}

fn blend_to(part: &mut P, q: Q, weight: f32) {
    let now = Q::of(part);
    let to = if weight >= 0.999 { q } else { now.slerp(q, weight) };
    let e = to.euler_zyx();
    part.rx = e[0];
    part.ry = e[1];
    part.rz = e[2];
}

// ---- o que cada entidade traz para o modelo -------------------------------------------------

/// `GiantRig.Motion` (e os `Motion` proprios do Knifehead e do Leatherback): as molas do corpo.
#[derive(Clone, Debug)]
pub struct GMotion {
    pub age: f32,
    pub fresh: bool,
    pub drop: Spring,
    pub sway: Spring,
    pub lean: Spring,
    pub roll: Spring,
    pub yaw: Spring,
    pub arm: [Spring; 2],
    pub elbow: [Spring; 2],
    pub hunt: f32,
    pub hit_age: f32,
    pub hit_power: f32,
    pub stagger: f32,
    pub stagger_at: f32,
    pub rage: f32,
    pub dripped: i32,
}

impl Default for GMotion {
    fn default() -> GMotion {
        GMotion {
            age: 0.0,
            fresh: true,
            drop: Spring::default(),
            sway: Spring::default(),
            lean: Spring::default(),
            roll: Spring::default(),
            yaw: Spring::default(),
            arm: [Spring::default(); 2],
            elbow: [Spring::default(); 2],
            hunt: 0.0,
            hit_age: -1.0,
            hit_power: 0.0,
            stagger: 0.0,
            stagger_at: 0.0,
            rage: 0.0,
            dripped: -1,
        }
    }
}

/// Uma entidade gigante vista pelo modelo neste quadro.
pub struct GiantIn {
    pub gait: GiantGait,
    pub motion: GMotion,
    /// `GiantStruck` na idade do cliente.
    pub struck_at: f32,
    pub struck_power: f32,
    pub lost: i32,
    pub aggressive: bool,
    /// Ha um Jaeger perto (`stopped`: `foeNear`).
    pub foe_near: bool,
    pub partial: f32,
    /// Corpo interpolado (posicao e `yBodyRot` no `partial`) e o `yBodyRot` do tick.
    pub at: Body,
    pub yaw_now: f32,
    /// `getModelScale()`.
    pub model_scale: f32,
}

impl GiantIn {
    pub fn struck_since(&self, age: f32) -> f32 {
        age - self.struck_at
    }
    pub fn struck_side(&self) -> f32 {
        if (self.struck_at as i32) & 1 == 0 { 1.0 } else { -1.0 }
    }
}

/// `GiantRig.Feet`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Feet {
    pub ankle_up: f32,
    pub ankle_back: f32,
    pub toe_ahead: f32,
    pub wrist_up: f32,
}

/// `GiantRig.Flesh`: uma parte que treme com as pisadas.
#[derive(Clone, Copy, Debug)]
pub struct Flesh {
    pub part: Pt,
    pub axis: u8,
    pub amount: f32,
    pub delay: f32,
}

impl Flesh {
    pub fn apply(&self, s: &mut [P], wave: f32) {
        let a = self.amount * wave;
        match self.axis {
            0 => s[self.part].rx += a,
            1 => s[self.part].ry += a,
            _ => s[self.part].rz += a,
        }
    }
}

/// `GiantRig.Body`.
#[derive(Clone, Debug, Default)]
pub struct GBody {
    pub root: Pt,
    pub body: Pt,
    pub head: Pt,
    pub jaw: Pt,
    pub neck: Vec<Pt>,
    pub arms: [Pt; 2],
    pub forearms: [Pt; 2],
    pub tails: Vec<Vec<Pt>>,
}

/// O `GiantRig` de um modelo: pernas, bracos que pisam, carne e as partes do corpo.
#[derive(Clone, Debug, Default)]
pub struct GiantRig {
    pub legs: Vec<GiantLeg>,
    pub fore: Vec<GiantLeg>,
    pub feet: Feet,
    pub flesh: Vec<Flesh>,
    pub parts: GBody,
}

fn turn(s: &mut [P], chain: &[Pt], pitch: f32, yaw: f32) {
    let n = chain.len() as f32;
    for &p in chain {
        s[p].rx += pitch / n;
        s[p].ry += yaw / n;
    }
}

impl GiantRig {
    pub fn capture(&mut self, s: &[P]) {
        for l in &mut self.legs {
            l.capture(s);
        }
        for l in &mut self.fore {
            l.capture(s);
        }
    }

    pub fn ready(&self) -> bool {
        self.legs.first().is_some_and(|l| l.is_ready()) && self.fore.first().is_none_or(|l| l.is_ready())
    }

    /// `GiantRig.struck`.
    pub fn struck(&self, s: &mut [P], g: &GiantIn, raw: f32, k: f32, pace: f32) {
        let b = &self.parts;
        let a = g.struck_since(raw) / pace;
        if !(0.0..=26.0).contains(&a) {
            return;
        }
        let p = g.struck_power;
        let side = g.struck_side();
        let top = gait::kick(a, 0.0, 16.0) * p;
        let mid = gait::kick(a, 1.0, 22.0) * p;
        let low = gait::kick(a, 2.5, 24.0) * p;
        s[b.root].x += side * low * 0.9 / k;
        s[b.root].y += low * 2.2 / k;
        s[b.root].z += low * 2.8 / k;
        s[b.body].rx -= mid * 0.15;
        s[b.body].ry += side * mid * 0.12;
        s[b.body].rz += side * mid * 0.06;
        turn(s, &b.neck, -top * 0.32, side * top * 0.4);
        s[b.head].rz += side * top * 0.12;
        s[b.jaw].rx += top * 0.3;
        for i in 0..2 {
            let out = if i == 1 { 1.0 } else { -1.0 };
            s[b.arms[i]].rx += mid * 0.18;
            s[b.arms[i]].rz += out * mid * 0.2;
            s[b.forearms[i]].rx -= mid * 0.15;
        }
        for chain in &b.tails {
            for (i, &c) in chain.iter().enumerate() {
                s[c].ry -= side * gait::kick(a, 3.0 + i as f32, 22.0) * p * 0.06;
            }
        }
    }

    /// `GiantRig.hunting`: abaixado e de cabeça baixa enquanto caça.
    #[allow(clippy::too_many_arguments)]
    pub fn hunting(&self, s: &mut [P], g: &mut GiantIn, hunted: bool, dt: f32, reset: bool, k: f32, low: f32, neck: f32) {
        let b = &self.parts;
        if !reset {
            g.motion.hunt = gait::approach(g.motion.hunt, if hunted { 1.0 } else { 0.0 }, dt / if hunted { 44.0 } else { 14.0 });
        }
        if g.motion.hunt <= 0.0 {
            return;
        }
        let h = gait::ease(g.motion.hunt);
        s[b.root].y += h * low / k;
        s[b.body].rx += 0.04 * h;
        turn(s, &b.neck, neck * h, 0.0);
        s[b.head].rx -= neck * 0.8 * h;
        for chain in &b.tails {
            if let Some(&c) = chain.first() {
                s[c].rx -= 0.06 * h;
            }
        }
    }

    /// `GiantRig.stand`: as pernas (e os bracos que pisam) no chao de verdade.
    pub fn stand(&mut self, s: &mut [P], g: &mut GiantIn, age: f32, k: f32, grounded: bool, down: [f32; 2]) {
        let partial = g.partial;
        let feet = self.feet;
        stand(s, g, &mut self.legs, self.parts.root, partial, age, k, feet.ankle_up, feet.ankle_back, feet.toe_ahead, 0.975, grounded, 1.0);
        if !self.fore.is_empty() {
            stand_fore(s, g, &mut self.fore, partial, k, feet.wrist_up, down);
        }
        for fl in &self.flesh {
            fl.apply(s, gait::knock(&g.gait, age, fl.delay, 0.62, 6.0));
        }
    }
}

/// `GiantRig.stopped`: o golpe "para" no impacto quando ha um Jaeger perto (peso do acerto).
pub fn stopped(g: &GiantIn, ranged_or_guard: bool, impact: f32, t: f32) -> f32 {
    if ranged_or_guard {
        return t;
    }
    if g.foe_near { gait::hit_stop(t, impact, 1.6, 6.0) } else { t }
}

/// `GiantRig.down`: quanto cada braco pisa durante um golpe que o levanta.
pub fn down(t: f32, duration: f32, lifts: i32) -> [f32; 2] {
    let off = gait::ease(t / 6.0) * (1.0 - gait::ease((t - (duration - 10.0)) / 10.0));
    [if lifts & 1 != 0 { 1.0 - off } else { 1.0 }, if lifts & 2 != 0 { 1.0 - off } else { 1.0 }]
}

/// `GiantLeg.stand`.
#[allow(clippy::too_many_arguments)]
pub fn stand(
    s: &mut [P],
    g: &mut GiantIn,
    legs: &mut [GiantLeg],
    pelvis: Pt,
    partial: f32,
    age: f32,
    k: f32,
    ankle_up: f32,
    ankle_back: f32,
    toe_ahead: f32,
    margin: f32,
    grounded: bool,
    extra: f32,
) -> [Foot; 2] {
    let raw = g.at.tick as f32 + partial;
    let _ = age;
    let (ex, ey, ez) = (g.at.x, g.at.y, g.at.z);
    let body_yaw = g.at.yaw;
    let fw = gait::forward(body_yaw);
    let rt = gait::right(body_yaw);
    let feet = [g.gait.foot(0, &g.at, g.yaw_now, partial), g.gait.foot(1, &g.at, g.yaw_now, partial)];
    let rides = g.gait.ride(&g.at, g.yaw_now, partial, raw, grounded);
    let weight = g.gait.ride_weight() * extra;
    s[pelvis].y -= (rides - ey) as f32 / k * weight;
    let mut ankle = [[0.0f32; 3]; 2];
    let mut over = 0.0f32;
    for i in 0..2 {
        let f = feet[i];
        let pitch = f.pitch;
        let back = toe_ahead + ankle_back;
        let mut along = -back;
        let mut up = ankle_up;
        if pitch > 0.0 {
            let c = pitch.cos();
            let n = pitch.sin();
            along = -back * c + ankle_up * n;
            up = ankle_up * c + back * n;
        }
        along += toe_ahead;
        let ff = gait::forward(f.yaw);
        let wx = f.x + ff[0] * along as f64 - ex;
        let wz = f.z + ff[1] * along as f64 - ez;
        let fwd = (wx * fw[0] + wz * fw[1]) as f32;
        let side = (wx * rt[0] + wz * rt[1]) as f32;
        ankle[i] = [-side / k, 24.0 - (f.y + up as f64 - ey) as f32 / k, -fwd / k];
        let hold = if f.swing <= 0.0 { 1.0 } else { gait::ease((f.swing - 0.55) / 0.45) };
        if !(hold > 0.0) {
            continue;
        }
        over = over.max(legs[i].overreach(s, ankle[i][0], ankle[i][1], ankle[i][2], margin) * hold);
    }
    s[pelvis].y += g.gait.ease_drop(over, raw, k) * weight;
    for i in 0..2 {
        let f = feet[i];
        let twist = (gait::wrap_degrees(f.yaw - body_yaw) * (std::f32::consts::PI / 180.0) - s[pelvis].ry).clamp(-0.8, 0.8);
        legs[i].solve(s, ankle[i][0], ankle[i][1], ankle[i][2], f.pitch, twist, weight);
    }
    feet
}

/// `GiantLeg.standFore`.
pub fn stand_fore(s: &mut [P], g: &mut GiantIn, fore: &mut [GiantLeg], partial: f32, k: f32, wrist_up: f32, down: [f32; 2]) -> [Foot; 2] {
    let (ex, ey, ez) = (g.at.x, g.at.y, g.at.z);
    let body_yaw = g.at.yaw;
    let fw = gait::forward(body_yaw);
    let rt = gait::right(body_yaw);
    let feet = [g.gait.foot(2, &g.at, g.yaw_now, partial), g.gait.foot(3, &g.at, g.yaw_now, partial)];
    let weight = g.gait.ride_weight();
    for i in 0..2 {
        let f = feet[i];
        let wx = f.x - ex;
        let wz = f.z - ez;
        let fwd = (wx * fw[0] + wz * fw[1]) as f32;
        let side = (wx * rt[0] + wz * rt[1]) as f32;
        let twist = (gait::wrap_degrees(f.yaw - body_yaw) * (std::f32::consts::PI / 180.0)).clamp(-0.8, 0.8);
        fore[i].solve(s, -side / k, 24.0 - (f.y + wrist_up as f64 - ey) as f32 / k, -fwd / k, f.pitch, twist, weight * down[i]);
    }
    feet
}

/// O inicio comum do `walking` gigante de cada especie: relogio, `reset` e o `dt`.
pub struct Clock {
    pub raw: f32,
    pub partial: f32,
    pub dt: f32,
    pub reset: bool,
    pub k: f32,
}

pub fn clock(g: &mut GiantIn, age: f32, pace: f32, detail: f32) -> Clock {
    let raw = age * pace;
    let partial = (raw - g.at.tick as f32).clamp(0.0, 1.0);
    let m = &mut g.motion;
    let dt = (raw - m.age).clamp(0.0, 8.0);
    let reset = m.fresh || raw < m.age;
    m.age = raw;
    m.fresh = false;
    Clock { raw, partial, dt, reset, k: g.model_scale / detail / 16.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn euler_ida_e_volta() {
        for &(x, y, z) in &[(0.3f32, -0.2f32, 0.5f32), (-1.0, 0.7, -0.4), (0.0, 0.0, 0.0), (2.0, 0.1, -2.5)] {
            let e = Q::zyx(z, y, x).euler_zyx();
            let q2 = Q::zyx(e[2], e[1], e[0]);
            let q1 = Q::zyx(z, y, x);
            let d = (q1.x * q2.x + q1.y * q2.y + q1.z * q2.z + q1.w * q2.w).abs();
            assert!(close(d, 1.0), "{x} {y} {z} -> {e:?}");
        }
    }

    #[test]
    fn giro_e_inverso() {
        let q = Q::zyx(0.4, -0.9, 1.2);
        let v = [1.0, 2.0, -3.0];
        let w = q.tr_inv(q.tr(v));
        assert!(close(w[0], v[0]) && close(w[1], v[1]) && close(w[2], v[2]));
        let r = Q::rotation_to([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]);
        let t = r.tr([0.0, 1.0, 0.0]);
        assert!(close(t[0], 1.0) && close(t[1], 0.0));
        let half = Q::ID.slerp(Q::rot_y(1.0), 0.5);
        assert!(close(half.euler_zyx()[1], 0.5));
    }

    /// A perna de dois ossos alcanca o alvo: a ponta do pe cai onde foi pedido.
    #[test]
    fn perna_alcanca_o_alvo() {
        let mut s = vec![P { visible: true, ..P::default() }; 4];
        // raiz 0, coxa 1 (no quadril y=-24), canela 2 (25 abaixo), pe 3 (23 abaixo)
        s[1] = P { y: -24.0, rx: -0.3, visible: true, ..P::default() };
        s[2] = P { y: 25.0, rx: 0.8, visible: true, ..P::default() };
        s[3] = P { y: 23.0, rx: -0.4, visible: true, ..P::default() };
        let mut leg = GiantLeg::new(&[0], 1, 2, 3, false);
        leg.capture(&s);
        for &(x, y, z) in &[(0.0f32, 18.0f32, 4.0f32), (2.0, 20.0, -6.0), (-3.0, 10.0, 8.0)] {
            leg.solve(&mut s, x, y, z, 0.0, 0.0, 1.0);
            // posicao do tornozelo pelo encadeamento das rotacoes
            let q1 = Q::of(&s[1]);
            let knee = add([s[1].x, s[1].y, s[1].z], q1.tr([s[2].x, s[2].y, s[2].z]));
            let q2 = q1.mul(Q::of(&s[2]));
            let ankle = add(knee, q2.tr([s[3].x, s[3].y, s[3].z]));
            assert!((ankle[0] - x).abs() < 0.05 && (ankle[1] - y).abs() < 0.05 && (ankle[2] - z).abs() < 0.05, "alvo {x},{y},{z} -> {ankle:?}");
        }
    }

    #[test]
    fn perna_geral_alcanca_o_alvo() {
        let mut s = vec![P { visible: true, ..P::default() }; 4];
        s[1] = P { y: -20.0, rx: -0.2, rz: 0.1, visible: true, ..P::default() };
        s[2] = P { x: 1.0, y: 18.0, z: 2.0, rx: 0.6, visible: true, ..P::default() };
        s[3] = P { y: 16.0, z: -1.0, rx: -0.3, visible: true, ..P::default() };
        let mut leg = GiantLeg::new(&[0], 1, 2, 3, true).general();
        leg.capture(&s);
        let (x, y, z) = (2.0f32, 8.0f32, 6.0f32);
        leg.solve(&mut s, x, y, z, 0.0, 0.0, 1.0);
        let q1 = Q::of(&s[1]);
        let knee = add([s[1].x, s[1].y, s[1].z], q1.tr([s[2].x, s[2].y, s[2].z]));
        let q2 = q1.mul(Q::of(&s[2]));
        let ankle = add(knee, q2.tr([s[3].x, s[3].y, s[3].z]));
        assert!((ankle[0] - x).abs() < 0.1 && (ankle[1] - y).abs() < 0.1 && (ankle[2] - z).abs() < 0.1, "{ankle:?}");
    }
}
