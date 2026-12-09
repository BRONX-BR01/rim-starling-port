//! Motor de animacao dos Kaiju: port do `RigKaijuModel` / `RimModel` do Rim original.
//!
//! O esqueleto aqui e proprio (poses em arrays); no fim de cada quadro a pose e copiada para o
//! `ModelPart`. Convencoes do original mantidas: +y para baixo, rotacoes em radianos, `lift` em
//! unidades do rig multiplicadas por `detail`.

use crate::rig::Rig;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;

pub type Pt = usize;

#[derive(Clone, Copy, Default)]
pub struct P {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rx: f32,
    pub ry: f32,
    pub rz: f32,
    pub visible: bool,
    /// `skipDraw`: desenha os filhos mas nao as proprias faces.
    pub skip: bool,
}

pub struct Skel {
    pub names: Vec<&'static str>,
    pub parent: Vec<i32>,
    pub rest: Vec<P>,
    pub cur: Vec<P>,
    index: HashMap<&'static str, usize>,
    /// Parte "nula": escritas em partes que o rig nao tem caem aqui.
    pub nil: Pt,
}

impl Skel {
    /// Indice 0 e a raiz; depois vem as partes do rig na ordem do rig.
    pub fn from_rig(rig: &'static Rig) -> Skel {
        let mut names = vec!["root"];
        let mut parent = vec![-1];
        let mut rest = vec![P { visible: true, ..P::default() }];
        let mut index = HashMap::new();
        index.insert("root", 0usize);
        for part in rig.parts {
            let par = index.get(part.parent).copied().map(|i| i as i32).unwrap_or(0);
            index.insert(part.name, names.len());
            names.push(part.name);
            parent.push(par);
            rest.push(P {
                x: part.pivot[0],
                y: part.pivot[1],
                z: part.pivot[2],
                rx: part.rotation[0].to_radians(),
                ry: part.rotation[1].to_radians(),
                rz: part.rotation[2].to_radians(),
                visible: true,
                skip: false,
            });
        }
        let nil = names.len();
        names.push("<nil>");
        parent.push(-1);
        rest.push(P { visible: true, ..P::default() });
        let cur = rest.clone();
        Skel { names, parent, rest, cur, index, nil }
    }

    pub fn find(&self, name: &str) -> Option<Pt> {
        self.index.get(name).copied()
    }
    pub fn get(&self, name: &str) -> Pt {
        self.find(name).unwrap_or(self.nil)
    }
    pub fn has(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }
    pub fn reset(&mut self) {
        self.cur.clone_from(&self.rest);
    }
}

// ---------------------------------------------------------------------------------------------
// Utilidades matematicas do Mth / RimModel
// ---------------------------------------------------------------------------------------------

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn envelope(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    if t <= a || t >= d {
        return 0.0;
    }
    if t < b {
        return smooth((t - a) / (b - a));
    }
    if t <= c {
        return 1.0;
    }
    1.0 - smooth((t - c) / (d - c))
}

pub fn wrap_degrees(mut d: f32) -> f32 {
    d %= 360.0;
    if d >= 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    d
}

pub fn draw_back(t: f32, release: f32, impact: f32) -> f32 {
    if t <= 0.0 || t >= impact {
        return 0.0;
    }
    if t < release {
        let reach = release * 0.75;
        if t < reach {
            return 0.94 * smooth(t / reach);
        }
        return 0.94 + 0.06 * smooth((t - reach) / (release - reach).max(0.5));
    }
    let x = (t - release) / (impact - release).max(0.5);
    1.0 - x * x
}

fn carry_ticks(span: f32) -> f32 {
    (span * 1.25).clamp(5.0, 12.0)
}

fn carry_curve(s: f32) -> f32 {
    if s < 0.35 {
        let u = s / 0.35;
        return 1.0 - (1.0 - u) * (1.0 - u);
    }
    1.0 - smooth((s - 0.35) / 0.65)
}

pub fn blow(t: f32, release: f32, impact: f32, duration: f32, overshoot: f32) -> f32 {
    if t <= release {
        return 0.0;
    }
    let span = (impact - release).max(0.5);
    if t < impact {
        let x = (t - release) / span;
        return x * x;
    }
    let carry = carry_ticks(span);
    if t < impact + carry {
        return 1.0 + overshoot * carry_curve((t - impact) / carry);
    }
    let hold = (impact + carry + 2.0).min(duration - 1.0);
    if t < hold {
        return 1.0;
    }
    1.0 - smooth((t - hold) / (duration - hold).max(1.0))
}

pub fn held_blow(t: f32, release: f32, impact: f32, duration: f32) -> f32 {
    if t <= release {
        return 0.0;
    }
    if t < impact {
        let x = (t - release) / (impact - release).max(0.5);
        return x * x;
    }
    let carry = carry_ticks(impact - release);
    if t < impact + carry {
        return 1.0 + 0.06 * carry_curve((t - impact) / carry);
    }
    if t < duration - 6.0 {
        return 1.0;
    }
    1.0 - smooth((t - (duration - 6.0)) / 6.0)
}

fn clench(x: f32) -> f32 {
    let c = x.sin().max(0.0);
    let c2 = c * c;
    c2 * c2 * c2
}

fn plant_pulse(x: f32) -> f32 {
    let c = x.cos().max(0.0);
    let c2 = c * c;
    c2 * c2 * c2
}

// ---------------------------------------------------------------------------------------------
// Estado de entrada (o que o original le da entidade)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Default)]
pub struct EState {
    pub id: u32,
    /// Idade (ticks + parcial), ja dividida pelo `pace` quando o original divide.
    pub age: f32,
    pub raw_age: f32,
    pub tick_count: f32,
    pub limb_swing: f32,
    pub limb_amp: f32,
    pub yaw_deg: f32,
    pub attack_id: i32,
    pub attack_t: f32,
    pub prev_attack_id: i32,
    pub prev_attack_t: f32,
    pub attack_blend: f32,
    pub flinch: f32,
    pub enraged: bool,
    /// 0 andando, 1 nadando, 2 emergindo, 3 cambaleando
    pub state: i32,
    pub dead: bool,
    pub death_time: f32,
    pub walk_frequency: f32,
    pub category_level: f32,
    pub pace: f32,
    pub flying: bool,
    /// Deslocamento por tick (blocos) na ultima atualizacao.
    pub dx: f32,
    pub dz: f32,
}

impl EState {
    pub fn swimming(&self) -> bool {
        self.state == 1 || self.state == 2
    }
    pub fn staggered(&self) -> bool {
        self.state == 3
    }
    pub fn emerging(&self) -> bool {
        self.state == 2
    }
}

/// Dados de um ataque que o modelo precisa (tempos).
#[derive(Clone, Copy)]
pub struct AtkTiming {
    pub id: i32,
    pub duration: i32,
    pub impact: i32,
    pub charged: bool,
    pub guard: bool,
}

// ---------------------------------------------------------------------------------------------
// Estruturas do modelo
// ---------------------------------------------------------------------------------------------

/// Listas de partes (imutaveis depois de montadas).
pub struct Lay {
    pub body: Pt,
    pub neck: Pt,
    pub head: Pt,
    pub jaw: Pt,
    pub right_arm: Pt,
    pub right_forearm: Pt,
    pub left_arm: Pt,
    pub left_forearm: Pt,
    pub right_leg: Pt,
    pub right_shin: Pt,
    pub right_foot: Pt,
    pub left_leg: Pt,
    pub left_shin: Pt,
    pub left_foot: Pt,
    pub right_wing: Pt,
    pub left_wing: Pt,
    pub tails: Vec<Vec<Pt>>,
    pub neck_chain: Vec<Pt>,
    /// right_finger, left_finger, right_toe, left_toe
    pub digits: [Vec<Pt>; 4],
    pub plates: Vec<Pt>,
}

/// Configuracao por especie.
#[derive(Clone)]
pub struct Cfg {
    pub quadruped: bool,
    pub stride: f32,
    pub arm_swing: f32,
    pub tail_sway: f32,
    pub sink_drop: f32,
    pub death_wings: bool,
    pub tail_prefixes: Vec<&'static str>,
    pub death: [&'static str; 3],
    /// nome, omega, zeta, sag, slack
    pub follow: Vec<(&'static str, [f32; 4])>,
    pub hang: Vec<(&'static str, f32)>,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            quadruped: false,
            stride: 0.55,
            arm_swing: 0.42,
            tail_sway: 1.0,
            sink_drop: 2.5,
            death_wings: false,
            tail_prefixes: vec![],
            death: ["", "", ""],
            follow: vec![],
            hang: vec![],
        }
    }
}

/// Parte especifica de cada especie.
pub trait Species: Send + Sync {
    fn attack_extras(&self, _m: &mut KModel, _e: &EState, _id: i32, _t: f32, _age: f32) {}
    fn extras(&self, _m: &mut KModel, _e: &EState, _age: f32) {}
    /// Pose de voo propria da especie; `true` substitui a base.
    fn flying(&self, _m: &mut KModel, _e: &EState, _age: f32) -> bool {
        false
    }
    /// Movimento extra depois da caminhada base.
    fn walking_extra(&self, _m: &mut KModel, _e: &EState, _limb_swing: f32, _amp: f32, _age: f32) {}
    fn hands_planted(&self, _m: &mut KModel, _e: &EState, _age: f32) -> f32 {
        0.0
    }
    fn timing(&self, id: i32) -> Option<AtkTiming>;
}

struct Motion {
    sim: Vec<f32>,
    vel: Vec<f32>,
    fresh: bool,
    age: f32,
    yaw: f64,
    last_yaw_deg: f32,
    mass: f32,
    mass_vel: f32,
    stride: f32,
    stride_age: f32,
    eased: [f32; 4],
    eased_age: [f32; 4],
    touched: u64,
}

impl Motion {
    fn new(parts: usize) -> Motion {
        Motion {
            sim: vec![0.0; parts * 3],
            vel: vec![0.0; parts * 3],
            fresh: true,
            age: 0.0,
            yaw: 0.0,
            last_yaw_deg: 0.0,
            mass: 0.0,
            mass_vel: 0.0,
            stride: 0.0,
            stride_age: 0.0,
            eased: [0.0; 4],
            eased_age: [0.0; 4],
            touched: 0,
        }
    }
}

struct DeathKeys {
    parts: Vec<Pt>,
    /// [chave 0..4][parte] = [rx, ry, rz, x, y, z]
    keys: Vec<Vec<[f32; 6]>>,
    /// [chave 0..4] = [rx, ry, rz, px, py, pz, ox, oy, oz]
    root: [[f32; 9]; 4],
}

pub struct KModel {
    pub lay: Arc<Lay>,
    pub s: Skel,
    pub cfg: Cfg,
    pub detail: f32,
    pub planted: f32,
    pub species: &'static dyn Species,
    // molas
    rig_parts: Vec<Pt>,
    rig_parent: Vec<i32>,
    rig_index: HashMap<Pt, usize>,
    spring_omega: Vec<f32>,
    spring_zeta: Vec<f32>,
    spring_sag: Vec<f32>,
    spring_slack: Vec<f32>,
    spring_hang: Vec<f32>,
    rest_world_x: Vec<f32>,
    rest_world_z: Vec<f32>,
    world: Vec<f32>,
    springs_built: bool,
    motions: HashMap<u32, Motion>,
    frame: u64,
    cur_id: u32,
    layer_base: Vec<P>,
    death: Option<DeathKeys>,
    /// Camada gigante (`Giant*Model`): o que a especie faz com a passada de verdade.
    pub gsp: Option<&'static dyn crate::giant_models::GiantSp>,
    pub grig: crate::giant_rig::GiantRig,
    /// A entidade gigante deste quadro (posta pelo desenho antes de `animate`).
    pub giant: Option<crate::giant_rig::GiantIn>,
}

impl KModel {
    pub fn new(rig: &'static Rig, cfg: Cfg, species: &'static dyn Species) -> KModel {
        let s = Skel::from_rig(rig);
        let g = |n: &str| s.get(n);
        let mut tails = Vec::new();
        let prefixes: Vec<&str> = if cfg.tail_prefixes.is_empty() { vec!["tail"] } else { cfg.tail_prefixes.clone() };
        for prefix in prefixes {
            let mut chain = Vec::new();
            for i in 1..=12 {
                let n = format!("{prefix}{i}");
                match s.find(&n) {
                    Some(p) => chain.push(p),
                    None => break,
                }
            }
            if !chain.is_empty() {
                tails.push(chain);
            }
        }
        let mut neck_chain = Vec::new();
        if s.has("neck") {
            neck_chain.push(g("neck"));
            for i in 2..=8 {
                match s.find(&format!("neck{i}")) {
                    Some(p) => neck_chain.push(p),
                    None => break,
                }
            }
        }
        let digit_names = ["right_finger", "left_finger", "right_toe", "left_toe"];
        let mut digits: [Vec<Pt>; 4] = Default::default();
        for (l, dn) in digit_names.iter().enumerate() {
            for i in 1..=5 {
                match s.find(&format!("{dn}{i}")) {
                    Some(p) => digits[l].push(p),
                    None => break,
                }
            }
        }
        let mut plates = Vec::new();
        for i in 1..=16 {
            match s.find(&format!("plate{i}")) {
                Some(p) => plates.push(p),
                None => break,
            }
        }
        let lay = Lay {
            body: g("body"),
            neck: g("neck"),
            head: g("head"),
            jaw: g("jaw"),
            right_arm: g("right_arm"),
            right_forearm: g("right_forearm"),
            left_arm: g("left_arm"),
            left_forearm: g("left_forearm"),
            right_leg: g("right_leg"),
            right_shin: g("right_shin"),
            right_foot: g("right_foot"),
            left_leg: g("left_leg"),
            left_shin: g("left_shin"),
            left_foot: g("left_foot"),
            right_wing: g("right_wing"),
            left_wing: g("left_wing"),
            tails,
            neck_chain,
            digits,
            plates,
        };
        // hierarquia das molas: todas as partes do rig (sem a raiz), pai antes do filho
        let mut rig_parts = Vec::new();
        let mut rig_parent = Vec::new();
        let mut local: HashMap<Pt, usize> = HashMap::new();
        for i in 1..s.nil {
            let par = s.parent[i];
            local.insert(i, rig_parts.len());
            rig_parent.push(if par <= 0 { -1 } else { local.get(&(par as usize)).map(|&v| v as i32).unwrap_or(-1) });
            rig_parts.push(i);
        }
        let n = rig_parts.len();
        let rig_index = rig_parts.iter().enumerate().map(|(i, &p)| (p, i)).collect();
        KModel {
            lay: Arc::new(lay),
            s,
            cfg,
            detail: rig.detail,
            planted: 0.0,
            species,
            rig_parts,
            rig_parent,
            rig_index,
            spring_omega: vec![],
            spring_zeta: vec![],
            spring_sag: vec![],
            spring_slack: vec![],
            spring_hang: vec![],
            rest_world_x: vec![],
            rest_world_z: vec![],
            world: vec![0.0; n * 3],
            springs_built: false,
            motions: HashMap::new(),
            frame: 0,
            cur_id: 0,
            layer_base: vec![],
            death: None,
            gsp: None,
            grig: crate::giant_rig::GiantRig::default(),
            giant: None,
        }
    }

    /// Liga a camada gigante da especie (`Giant*Model`).
    pub fn with_giant(mut self, gsp: &'static dyn crate::giant_models::GiantSp) -> KModel {
        self.grig = gsp.setup(&self);
        self.gsp = Some(gsp);
        self
    }

    /// Roda `f` com a camada gigante (se houver entidade gigante neste quadro).
    fn giant_do<R>(&mut self, f: impl FnOnce(&mut KModel, &'static dyn crate::giant_models::GiantSp, &mut crate::giant_rig::GiantRig, &mut crate::giant_rig::GiantIn) -> R) -> Option<R> {
        let gsp = self.gsp?;
        let mut g = self.giant.take()?;
        let mut rig = std::mem::take(&mut self.grig);
        let r = f(self, gsp, &mut rig, &mut g);
        self.grig = rig;
        self.giant = Some(g);
        Some(r)
    }

    /// Tempos de um ataque: os da especie ou os que so o gigante tem.
    pub fn timing(&self, id: i32) -> Option<AtkTiming> {
        self.species.timing(id).or_else(|| {
            let a = crate::giant_attacks::find(self.gsp?.species(), id)?;
            Some(AtkTiming { id, duration: a.duration, impact: a.impact, charged: a.charged, guard: a.guard })
        })
    }

    // ---- primitivas -------------------------------------------------------------------------

    pub fn get(&self, name: &str) -> Pt {
        self.s.get(name)
    }
    pub fn rotate(&mut self, p: Pt, x: f32, y: f32, z: f32) {
        let q = &mut self.s.cur[p];
        q.rx += x;
        q.ry += y;
        q.rz += z;
    }
    pub fn offset(&mut self, p: Pt, x: f32, y: f32, z: f32) {
        let q = &mut self.s.cur[p];
        q.x += x;
        q.y += y;
        q.z += z;
    }
    pub fn lift(&mut self, p: Pt, x: f32, y: f32, z: f32) {
        let d = self.detail;
        self.offset(p, x * d, y * d, z * d);
    }
    pub fn curl(&mut self, digits: &[Pt], a: f32) {
        for &d in digits {
            self.s.cur[d].rx += a;
        }
    }
    pub fn spread(&mut self, yaw: f32, pitch: f32, parts: &[Pt]) {
        let n = parts.len() as f32;
        for &p in parts {
            self.s.cur[p].ry += yaw / n;
            self.s.cur[p].rx += pitch / n;
        }
    }
    pub fn chain_swing(&mut self, parts: &[Pt], speed: f32, degree: f32, root_offset: f64, f: f32, amount: f32) {
        let offset = (root_offset * std::f64::consts::PI / (2 * parts.len()) as f64) as f32;
        for (i, &p) in parts.iter().enumerate() {
            self.s.cur[p].ry += (f * speed + offset * i as f32).cos() * amount * degree;
        }
    }
    pub fn chain_wave(&mut self, parts: &[Pt], speed: f32, degree: f32, root_offset: f64, f: f32, amount: f32) {
        let offset = (root_offset * std::f64::consts::PI / (2 * parts.len()) as f64) as f32;
        for (i, &p) in parts.iter().enumerate() {
            self.s.cur[p].rx += (f * speed + offset * i as f32).cos() * amount * degree;
        }
    }

    fn turn_root(&mut self, r: [f32; 9]) {
        let [rx, ry, rz, px, py, pz, ox, oy, oz] = r;
        if rx == 0.0 && ry == 0.0 && rz == 0.0 && ox == 0.0 && oy == 0.0 && oz == 0.0 {
            return;
        }
        // rotationZYX(rz, ry, rx) aplicada ao ponto de pivo
        let (sx, cx) = rx.sin_cos();
        let (sy, cy) = ry.sin_cos();
        let (sz, cz) = rz.sin_cos();
        // R = Rz * Ry * Rx
        let v = [px, py, pz];
        let v1 = [v[0], cx * v[1] - sx * v[2], sx * v[1] + cx * v[2]];
        let v2 = [cy * v1[0] + sy * v1[2], v1[1], -sy * v1[0] + cy * v1[2]];
        let v3 = [cz * v2[0] - sz * v2[1], sz * v2[0] + cz * v2[1], v2[2]];
        let q = &mut self.s.cur[0];
        q.x += px + ox - v3[0];
        q.y += py + oy - v3[1];
        q.z += pz + oz - v3[2];
        q.rx += rx;
        q.ry += ry;
        q.rz += rz;
    }

    pub fn sink(&mut self, k: f32) {
        if k == 0.0 {
            return;
        }
        let l = self.lay.clone();
        let a = 0.12 * k;
        self.rotate(l.right_leg, -a, 0.0, 0.0);
        self.rotate(l.left_leg, -a, 0.0, 0.0);
        self.rotate(l.right_shin, 2.0 * a, 0.0, 0.0);
        self.rotate(l.left_shin, 2.0 * a, 0.0, 0.0);
        self.rotate(l.right_foot, -a, 0.0, 0.0);
        self.rotate(l.left_foot, -a, 0.0, 0.0);
        let d = self.cfg.sink_drop * k;
        self.lift(0, 0.0, d, 0.0);
    }

    pub fn counter_tail(&mut self, yaw: f32) {
        let l = self.lay.clone();
        let Some(tail) = l.tails.first() else { return };
        let n = tail.len();
        for (i, &p) in tail.iter().enumerate() {
            self.s.cur[p].ry += yaw * (1.0 - 0.5 * i as f32 / (n.saturating_sub(1)).max(1) as f32) * 2.0 / n as f32;
        }
    }

    pub fn guard_up(&self, impact: i32, duration: i32, t: f32) -> f32 {
        envelope(t, 0.0, impact as f32, (duration - 6) as f32, duration as f32)
    }

    pub fn cross_guard(&mut self, k: f32, raise: f32, across: f32, bend: f32, duck: f32) {
        let l = self.lay.clone();
        self.rotate(l.right_arm, -raise * k, -across * k, 0.0);
        self.rotate(l.left_arm, -raise * k, across * k, 0.0);
        self.rotate(l.right_forearm, -bend * k, 0.0, 0.0);
        self.rotate(l.left_forearm, -bend * k, 0.0, 0.0);
        self.rotate(l.body, 0.12 * k, 0.0, 0.0);
        if !l.neck_chain.is_empty() {
            self.spread(0.0, duck * 0.6 * k, &l.neck_chain);
        }
        self.rotate(l.head, duck * 0.4 * k, 0.0, 0.0);
        self.rotate(l.jaw, -0.05 * k, 0.0, 0.0);
        self.rotate(l.right_leg, -0.12 * k, 0.0, 0.05 * k);
        self.rotate(l.left_leg, 0.15 * k, 0.0, -0.05 * k);
        self.curl(&l.digits[0], 0.6 * k);
        self.curl(&l.digits[1], 0.6 * k);
    }

    fn guard_flinch(&mut self, k: f32) {
        let l = self.lay.clone();
        self.rotate(l.body, -0.08 * k, 0.0, 0.0);
        self.rotate(l.neck, -0.1 * k, 0.0, 0.0);
        self.rotate(l.head, -0.08 * k, 0.0, 0.0);
        self.rotate(l.right_arm, -0.12 * k, 0.0, 0.0);
        self.rotate(l.left_arm, -0.12 * k, 0.0, 0.0);
    }

    /// Suavizacao por entidade (slot 0..4), como `ease` do original.
    pub fn ease(&mut self, e: &EState, slot: usize, target: f32, up: f32, down: f32, age: f32) -> f32 {
        let Some(m) = self.motions.get_mut(&e.id) else { return target };
        let dt = age - m.eased_age[slot];
        m.eased_age[slot] = age;
        if !(0.0..=8.0).contains(&dt) {
            m.eased[slot] = target;
            return target;
        }
        let step = (if target > m.eased[slot] { up } else { down }) * dt;
        m.eased[slot] += (target - m.eased[slot]).clamp(-step, step);
        m.eased[slot]
    }

    pub fn stride_now(&self, e: &EState) -> f32 {
        self.motions.get(&e.id).map_or(0.0, |m| m.stride.clamp(0.0, 1.0))
    }

    // ---- quadro ----------------------------------------------------------------------------

    /// Anima um quadro: deixa a pose pronta em `self.s.cur`.
    pub fn animate(&mut self, e: &EState) {
        self.frame += 1;
        self.cur_id = e.id;
        self.animate_pose(e);
        if e.dead {
            self.motions.remove(&e.id);
        } else {
            let a = e.raw_age / e.pace.max(0.01);
            let partial = e.raw_age - e.tick_count;
            self.secondary_motion(e, a, partial);
        }
        self.giant_do(|m, gs, rig, g| gs.after(m, rig, g, e, e.raw_age));
        if self.motions.len() > 128 {
            let frame = self.frame;
            self.motions.retain(|_, m| frame.saturating_sub(m.touched) < 600);
        }
    }

    fn animate_pose(&mut self, e: &EState) {
        let l = self.lay.clone();
        self.s.reset();
        let nil = self.s.nil;
        self.s.cur[nil] = self.s.rest[nil];
        self.capture_rest();
        let sp = self.species;
        let age = e.raw_age / e.pace.max(0.01);
        self.planted = if e.dead { 0.0 } else { sp.hands_planted(self, e, age) };
        let amp = e.limb_amp.clamp(0.0, 1.0);
        let breathe = (age * if e.enraged { 0.12 } else { 0.05 }).sin();
        if e.dead {
            self.death_pose(e, e.death_time.min(100.0), age);
            return;
        }
        let swimming = e.swimming();
        let sp = self.species;
        if e.flying {
            if !sp.flying(self, e, age) {
                self.flying(age);
            }
        } else if swimming {
            self.swimming(age);
        } else if self.giant_do(|m, gs, rig, g| gs.walking(m, rig, g, e, age)).is_none() {
            self.walking(e, e.limb_swing, amp, age);
            sp.walking_extra(self, e, e.limb_swing, amp, age);
        }
        self.idle(e, age, breathe, swimming);
        if e.staggered() {
            self.rotate(l.body, -0.1, 0.0, (age * 0.6).sin() * 0.1);
            self.rotate(l.neck, 0.35, 0.0, 0.0);
            self.rotate(l.jaw, 0.5, 0.0, 0.0);
            self.rotate(l.right_arm, 0.3, 0.0, 0.2);
            self.rotate(l.left_arm, 0.3, 0.0, -0.2);
            for chain in &l.tails {
                self.chain_swing(chain, 0.6, 0.08, 2.0, age, 1.0);
            }
            return;
        }
        if e.prev_attack_id != 0 {
            self.begin_layer();
            self.play_attack(e, e.prev_attack_id, e.prev_attack_t, age);
            self.end_layer(1.0 - smooth(e.attack_blend));
        }
        if e.attack_id != 0 {
            self.play_attack(e, e.attack_id, e.attack_t, age);
            if let Some(cur) = self.timing(e.attack_id) {
                if cur.charged {
                    self.gather(cur, e.attack_t);
                }
                if !cur.guard {
                    self.impact_shudder(e.attack_t - cur.impact as f32);
                }
            }
        }
        if e.flinch > 0.0 {
            self.guard_flinch(e.flinch);
        }
        sp.extras(self, e, age);
        self.giant_do(|m, gs, rig, g| gs.extras(m, rig, g, e, age));
    }

    fn play_attack(&mut self, e: &EState, id: i32, t: f32, age: f32) {
        let sp = self.species;
        if self.giant_do(|m, gs, rig, g| gs.attack_extras(m, rig, g, e, id, t, age)).is_none() {
            sp.attack_extras(self, e, id, t, age);
        }
    }

    fn gather(&mut self, attack: AtkTiming, t: f32) {
        let l = self.lay.clone();
        let impact = (attack.impact as f32).max(1.0);
        if t < impact {
            let k = t / impact;
            let coil = (k * PI).sin() * (1.0 - 0.35 * k);
            self.lift(l.body, 0.0, coil * 1.6, 0.0);
            self.rotate(l.body, coil * 0.08, 0.0, 0.0);
            if !l.neck_chain.is_empty() {
                self.spread(0.0, coil * 0.3, &l.neck_chain);
            }
            self.rotate(l.head, coil * 0.12, 0.0, 0.0);
            self.rotate(l.right_arm, coil * 0.12, 0.0, -coil * 0.15);
            self.rotate(l.left_arm, coil * 0.12, 0.0, coil * 0.15);
            let shake = k * k * 0.035;
            self.rotate(l.body, 0.0, 0.0, (t * 2.7).sin() * shake);
            self.rotate(l.head, (t * 3.3).sin() * shake, (t * 2.1).sin() * shake, 0.0);
            for (i, &p) in l.plates.iter().enumerate() {
                self.s.cur[p].rx += k * 0.1 + (t * 3.0 + i as f32).sin() * shake;
            }
        } else if t < impact + 6.0 {
            let j = 1.0 - (t - impact) / 6.0;
            self.rotate(l.body, -0.07 * j * j, 0.0, 0.0);
            self.rotate(l.head, -0.06 * j * j, 0.0, 0.0);
        }
    }

    fn impact_shudder(&mut self, since: f32) {
        if !(0.0..14.0).contains(&since) {
            return;
        }
        let l = self.lay.clone();
        let k = 1.0 - since / 14.0;
        let s = (since * 0.95).sin() * k * k;
        self.rotate(l.body, s * 0.025, 0.0, s * 0.015);
        self.lift(l.body, 0.0, -s * 0.4, 0.0);
        self.rotate(l.head, s * 0.03, 0.0, 0.0);
    }

    fn capture_rest(&mut self) {
        let n = self.rig_parts.len();
        if self.rest_world_x.len() == n {
            return;
        }
        let mut rx = vec![0.0; n];
        let mut rz = vec![0.0; n];
        for i in 0..n {
            let par = self.rig_parent[i];
            let p = self.s.cur[self.rig_parts[i]];
            rx[i] = if par < 0 { 0.0 } else { rx[par as usize] } + p.rx;
            rz[i] = if par < 0 { 0.0 } else { rz[par as usize] } + p.rz;
        }
        self.rest_world_x = rx;
        self.rest_world_z = rz;
    }

    // ---- ocioso ----------------------------------------------------------------------------

    fn idle(&mut self, e: &EState, age: f32, breathe: f32, swimming: bool) {
        let l = self.lay.clone();
        let speed = if e.enraged { 0.09 } else { 0.05 };
        let ts = self.cfg.tail_sway;
        for chain in &l.tails {
            self.chain_swing(chain, speed, 0.12 * ts, -2.0, age, 1.0);
            self.chain_wave(chain, speed, 0.05 * ts, -2.0, age, 1.0);
        }
        if !l.neck_chain.is_empty() {
            self.chain_wave(&l.neck_chain, speed, -0.04, -3.0, age, 1.0);
        }
        if !swimming {
            self.lift(l.body, 0.0, (breathe + 1.0) * 0.25, 0.0);
        }
        for (i, &p) in l.plates.iter().enumerate() {
            self.s.cur[p].rx += (breathe + 1.0) * 0.025 + if e.enraged { 0.12 + (age * 0.5 + i as f32).sin() * 0.03 } else { 0.0 };
        }
        self.rotate(l.body, breathe * 0.02, 0.0, 0.0);
        self.rotate(l.jaw, (breathe + 1.0) * 0.03 + if e.enraged { 0.12 } else { 0.0 }, 0.0, 0.0);
        let still = if swimming { 0.0 } else { 1.0 - self.stride_now(e) };
        if still > 0.01 {
            let phase = e.id as f32 * 1.7;
            let planted = self.planted;
            let shift = ((age * 0.033 + phase).sin() * 0.7 + (age * 0.011 + phase * 2.0).sin() * 0.3) * still * (1.0 - 0.75 * planted);
            self.lift(l.body, shift * 0.8, 0.0, 0.0);
            self.rotate(l.body, 0.0, 0.0, -shift * 0.025);
            self.rotate(l.right_leg, 0.0, 0.0, shift * 0.02);
            self.rotate(l.left_leg, 0.0, 0.0, shift * 0.02);
            let look = ((age * 0.021 + phase).sin() * 0.12 + (age * 0.053 + phase * 3.0).sin() * 0.05) * still;
            let nod = (age * 0.017 + phase * 0.5).sin() * 0.05 * still;
            if !l.neck_chain.is_empty() {
                self.spread(look, nod, &l.neck_chain);
                let n = l.neck_chain.len() as f32;
                for &p in &l.neck_chain {
                    self.s.cur[p].rz += shift * 0.02 / n;
                }
            } else {
                self.rotate(l.head, nod, look, 0.0);
            }
            let swell = (breathe + 1.0) * 0.5 * still;
            self.rotate(l.right_arm, 0.0, 0.0, swell * 0.03);
            self.rotate(l.left_arm, 0.0, 0.0, -swell * 0.03);
            if !self.cfg.quadruped {
                let free = still * (1.0 - planted);
                self.rotate(l.right_arm, (age * 0.041 + phase).sin() * 0.04 * free, 0.0, (age * 0.029 + phase).sin() * 0.02 * free);
                self.rotate(l.left_arm, (age * 0.037 + phase + 2.0).sin() * 0.04 * free, 0.0, -(age * 0.031 + phase + 1.0).sin() * 0.02 * free);
                self.rotate(l.right_forearm, (age * 0.052 + phase + 1.0).sin() * 0.06 * free, 0.0, 0.0);
                self.rotate(l.left_forearm, (age * 0.047 + phase + 3.0).sin() * 0.06 * free, 0.0, 0.0);
                let work_r = clench(age * 0.019 + phase);
                let work_l = clench(age * 0.017 + phase + 2.5);
                self.curl(&l.digits[0], ((age * 0.07 + phase).sin() * 0.06 + work_r * 0.5) * free);
                self.curl(&l.digits[1], ((age * 0.066 + phase + 1.0).sin() * 0.06 + work_l * 0.5) * free);
                self.rotate(l.right_forearm, -work_r * 0.12 * free, 0.0, 0.0);
                self.rotate(l.left_forearm, -work_l * 0.12 * free, 0.0, 0.0);
            }
        }
    }

    // ---- marcha ----------------------------------------------------------------------------

    pub(crate) fn ramp_stride(&mut self, e: &EState, amp: f32, age: f32) -> f32 {
        let Some(m) = self.motions.get_mut(&e.id) else { return amp };
        let dt = age - m.stride_age;
        m.stride_age = age;
        if dt <= 0.0 || dt > 8.0 {
            if dt != 0.0 {
                m.stride = amp;
            }
            return m.stride;
        }
        let rate = if amp > m.stride { 0.07 } else { 0.22 };
        m.stride += (amp - m.stride) * (rate * dt).min(1.0);
        m.stride
    }

    fn walking(&mut self, e: &EState, limb_swing: f32, amp: f32, age: f32) {
        let l = self.lay.clone();
        let amp = self.ramp_stride(e, amp, age);
        if amp < 0.001 {
            self.fold_wings();
            return;
        }
        let speed = e.walk_frequency;
        let stride = self.cfg.stride;
        let arm_swing = self.cfg.arm_swing;
        let ts = self.cfg.tail_sway;
        let w = limb_swing * speed;
        let wr = w - 0.35 * w.sin();
        let wl = w + PI - 0.35 * (w + PI).sin();
        let swing = stride * amp;
        let r_lift = wr.sin().max(0.0);
        let l_lift = wl.sin().max(0.0);
        let r_leg = wr.cos() * swing;
        let l_leg = wl.cos() * swing;
        let r_plant = plant_pulse(w - PI);
        let l_plant = plant_pulse(w);
        let plant = r_plant + l_plant;
        self.rotate(l.right_leg, r_leg, 0.0, 0.0);
        self.rotate(l.left_leg, l_leg, 0.0, 0.0);
        let r_shin = r_lift * 0.65 * amp + r_plant * 0.14 * amp;
        let l_shin = l_lift * 0.65 * amp + l_plant * 0.14 * amp;
        self.rotate(l.right_shin, r_shin, 0.0, 0.0);
        self.rotate(l.left_shin, l_shin, 0.0, 0.0);
        self.rotate(l.right_foot, -(r_leg + r_shin) * 0.8, 0.0, 0.0);
        self.rotate(l.left_foot, -(l_leg + l_shin) * 0.8, 0.0, 0.0);
        let hips = w.sin() * 0.07 * amp;
        self.rotate(l.right_leg, 0.0, hips, 0.0);
        self.rotate(l.left_leg, 0.0, hips, 0.0);
        if self.cfg.quadruped {
            self.rotate(l.right_arm, l_leg / stride * arm_swing, 0.0, 0.0);
            self.rotate(l.left_arm, r_leg / stride * arm_swing, 0.0, 0.0);
            self.rotate(l.right_forearm, l_lift * 0.5 * amp, 0.0, 0.0);
            self.rotate(l.left_forearm, r_lift * 0.5 * amp, 0.0, 0.0);
            self.curl(&l.digits[0], l_lift * 0.5 * amp);
            self.curl(&l.digits[1], r_lift * 0.5 * amp);
        } else {
            let r_arm = -r_leg / stride * arm_swing;
            let l_arm = -l_leg / stride * arm_swing;
            self.rotate(l.right_arm, r_arm, 0.0, 0.03 * amp);
            self.rotate(l.left_arm, l_arm, 0.0, -0.03 * amp);
            self.rotate(l.right_forearm, r_arm.min(0.0) * 0.9 - l_lift * 0.15 * amp, 0.0, 0.0);
            self.rotate(l.left_forearm, l_arm.min(0.0) * 0.9 - r_lift * 0.15 * amp, 0.0, 0.0);
            self.curl(&l.digits[0], r_arm.max(0.0) * 0.7 + r_arm.min(0.0) * 0.3);
            self.curl(&l.digits[1], l_arm.max(0.0) * 0.7 + l_arm.min(0.0) * 0.3);
        }
        self.curl(&l.digits[2], r_lift * 0.55 * amp);
        self.curl(&l.digits[3], l_lift * 0.55 * amp);
        for (i, &p) in l.plates.iter().enumerate() {
            self.s.cur[p].rx += (w * 2.0 - i as f32 * 0.6).sin() * 0.025 * amp + plant * 0.03 * amp;
        }
        let roll = -w.sin() * 0.06 * amp;
        let pitch = plant * 0.05 * amp;
        let yaw = -hips * 0.8;
        self.lift(l.body, w.sin() * 0.9 * amp, (0.3 + plant * 1.2) * amp, 0.0);
        self.rotate(l.body, pitch, yaw, roll);
        if !l.neck_chain.is_empty() {
            self.spread(-yaw * 0.85, -pitch * 0.8, &l.neck_chain);
            let n = l.neck_chain.len() as f32;
            for &p in &l.neck_chain {
                self.s.cur[p].rz -= roll * 0.8 / n;
            }
        } else {
            self.rotate(l.head, -pitch * 0.8, -yaw * 0.85, -roll * 0.8);
        }
        for chain in &l.tails {
            self.chain_swing(chain, speed, 0.1 * ts, -2.0, limb_swing, amp);
            self.chain_wave(chain, speed * 2.0, 0.03 * ts, 2.0, limb_swing, amp);
        }
        self.fold_wings();
    }

    fn swimming(&mut self, age: f32) {
        let l = self.lay.clone();
        let s = age * 0.18;
        self.rotate(l.body, 0.4, 0.0, (s * 0.5).sin() * 0.04);
        self.rotate(l.neck, -0.4, 0.0, 0.0);
        self.rotate(l.right_leg, 0.9 + s.sin() * 0.25, 0.0, 0.0);
        self.rotate(l.left_leg, 0.9 - s.sin() * 0.25, 0.0, 0.0);
        self.rotate(l.right_arm, -0.6 + s.sin() * 0.7, 0.0, 0.3);
        self.rotate(l.left_arm, -0.6 - s.sin() * 0.7, 0.0, -0.3);
        for chain in &l.tails {
            self.chain_swing(chain, 0.18, 0.22, -3.0, age, 1.0);
        }
        if !l.neck_chain.is_empty() {
            self.chain_swing(&l.neck_chain, 0.18, -0.05, -2.0, age, 1.0);
        }
        self.fold_wings();
    }

    fn flying(&mut self, age: f32) {
        let l = self.lay.clone();
        let f = age * 0.32;
        self.rotate(l.body, 0.5, 0.0, 0.0);
        self.rotate(l.neck, -0.45, 0.0, 0.0);
        self.rotate(l.right_leg, 0.9, 0.0, 0.0);
        self.rotate(l.left_leg, 0.9, 0.0, 0.0);
        self.rotate(l.right_arm, 0.6, 0.0, 0.2);
        self.rotate(l.left_arm, 0.6, 0.0, -0.2);
        self.s.cur[l.left_wing].visible = true;
        self.s.cur[l.right_wing].visible = true;
        self.rotate(l.right_wing, 0.0, 0.0, f.sin() * 0.6 + 0.15);
        self.rotate(l.left_wing, 0.0, 0.0, -f.sin() * 0.6 - 0.15);
        self.lift(l.body, 0.0, -f.sin() * 1.5, 0.0);
        for chain in &l.tails {
            self.chain_wave(chain, 0.32, 0.06, -2.0, age, 1.0);
            self.chain_swing(chain, 0.1, 0.05, -2.0, age, 1.0);
        }
    }

    pub(crate) fn fold_wings(&mut self) {
        let l = self.lay.clone();
        self.s.cur[l.left_wing].visible = false;
        self.s.cur[l.right_wing].visible = false;
    }

    // ---- molas (movimento secundario) -------------------------------------------------------

    fn spring(&mut self, p: Pt, omega: f32, zeta: f32, sag: f32, slack: f32) {
        if let Some(&i) = self.rig_index.get(&p) {
            self.spring_omega[i] = omega;
            self.spring_zeta[i] = zeta;
            self.spring_sag[i] = sag;
            self.spring_slack[i] = slack;
        }
    }

    fn build_springs(&mut self) {
        let l = self.lay.clone();
        let n = self.rig_parts.len();
        self.spring_omega = vec![0.0; n];
        self.spring_zeta = vec![0.0; n];
        self.spring_sag = vec![0.0; n];
        self.spring_slack = vec![0.0; n];
        self.spring_hang = vec![0.0; n];
        for chain in &l.tails {
            for (i, &p) in chain.iter().enumerate() {
                let f = if chain.len() == 1 { 1.0 } else { i as f32 / (chain.len() - 1) as f32 };
                self.spring(p, lerp(0.7, 0.3, f), 0.38, 0.035 + 0.05 * f, 0.45 + 0.4 * f);
            }
        }
        for &p in &l.neck_chain {
            self.spring(p, 0.9, 0.8, -0.03, 0.25);
        }
        self.spring(l.head, 1.0, 0.82, -0.025, 0.2);
        self.spring(l.jaw, 1.15, 0.3, 0.0, 0.25);
        self.spring(l.right_forearm, 0.8, 0.48, 0.0, 0.6);
        self.spring(l.left_forearm, 0.8, 0.48, 0.0, 0.6);
        if !self.cfg.quadruped {
            for arm in [l.right_arm, l.left_arm] {
                self.spring(arm, 1.0, 0.62, 0.02, 0.5);
                if let Some(&i) = self.rig_index.get(&arm) {
                    self.spring_hang[i] = 0.35;
                }
            }
            for hand in ["right_claw", "left_claw", "right_hand", "left_hand"] {
                let p = self.get(hand);
                self.spring(p, 1.05, 0.45, 0.0, 0.5);
            }
        }
        for k in 0..2 {
            for &d in &l.digits[k] {
                self.spring(d, 0.9, 0.35, 0.0, 0.5);
            }
        }
        for &p in &l.plates {
            self.spring(p, 0.8, 0.26, 0.03, 0.3);
        }
        for (name, v) in self.cfg.follow.clone() {
            let p = self.get(name);
            self.spring(p, v[0], v[1], v[2], v[3]);
        }
        for (name, v) in self.cfg.hang.clone() {
            let p = self.get(name);
            if let Some(&i) = self.rig_index.get(&p) {
                self.spring_hang[i] = v;
            }
        }
        self.springs_built = true;
    }

    fn secondary_motion(&mut self, e: &EState, age: f32, _partial: f32) {
        let n = self.rig_parts.len();
        if n == 0 {
            return;
        }
        if !self.springs_built {
            self.build_springs();
        }
        let l = self.lay.clone();
        let frame = self.frame;
        let mut m = self.motions.remove(&e.id).unwrap_or_else(|| Motion::new(n));
        m.touched = frame;
        let yaw_deg = e.yaw_deg;
        let mut dt = age - m.age;
        let reset = m.fresh || dt < -1.0 || dt > 8.0;
        if reset {
            m.yaw = (yaw_deg * PI / 180.0) as f64;
            dt = 0.0;
        } else {
            m.yaw += (wrap_degrees(yaw_deg - m.last_yaw_deg) * PI / 180.0) as f64;
            dt = dt.max(0.0);
        }
        m.fresh = false;
        m.last_yaw_deg = yaw_deg;
        m.age = age;
        if m.yaw.abs() > 60.0 {
            let shift = ((m.yaw / (std::f64::consts::PI * 2.0)).round() * std::f64::consts::PI * 2.0) as f32;
            m.yaw -= shift as f64;
            for i in 0..n {
                m.sim[i * 3 + 1] -= shift;
            }
        }
        let root_yaw = m.yaw as f32;
        let steps = if dt <= 0.0 { 0 } else { ((dt / 0.34).ceil() as i32).max(1) };
        let h = if steps == 0 { 0.0 } else { dt / steps as f32 };
        let body_y = self.s.cur[l.body].y / self.detail;
        if reset {
            m.mass = body_y;
            m.mass_vel = 0.0;
        }
        for _ in 0..steps {
            m.mass_vel += (0.36 * (body_y - m.mass) - 0.72 * m.mass_vel) * h;
            m.mass += m.mass_vel * h;
        }
        let drop = (body_y - m.mass).clamp(-4.0, 4.0);
        let tempo = (1.2 - 0.08 * e.category_level).clamp(0.75, 1.1);
        for i in 0..n {
            let p = self.s.cur[self.rig_parts[i]];
            let par = self.rig_parent[i];
            let bx = if par < 0 { 0.0 } else { self.world[par as usize * 3] };
            let by = if par < 0 { root_yaw } else { self.world[par as usize * 3 + 1] };
            let bz = if par < 0 { 0.0 } else { self.world[par as usize * 3 + 2] };
            let mut tx = bx + p.rx;
            let ty = by + p.ry;
            let mut tz = bz + p.rz;
            let o = i * 3;
            let w = self.spring_omega[i] * tempo;
            if w <= 0.0 {
                self.world[o] = tx;
                self.world[o + 1] = ty;
                self.world[o + 2] = tz;
                continue;
            }
            tx += self.spring_sag[i] * drop;
            let hang = self.spring_hang[i] * (1.0 - self.planted);
            if hang > 0.0 && par >= 0 && self.rest_world_x.len() == n {
                tx -= hang * (bx - self.rest_world_x[par as usize]);
                tz -= hang * (bz - self.rest_world_z[par as usize]);
            }
            if reset {
                m.sim[o] = tx;
                m.sim[o + 1] = ty;
                m.sim[o + 2] = tz;
                m.vel[o] = 0.0;
                m.vel[o + 1] = 0.0;
                m.vel[o + 2] = 0.0;
            } else if steps > 0 {
                let k = w * w;
                let c = 2.0 * self.spring_zeta[i] * w;
                let slack = self.spring_slack[i];
                settle(&mut m, o, tx, k, c, h, steps, slack);
                settle(&mut m, o + 1, ty, k, c, h, steps, slack);
                settle(&mut m, o + 2, tz, k, c, h, steps, slack);
            }
            self.world[o] = m.sim[o];
            self.world[o + 1] = m.sim[o + 1];
            self.world[o + 2] = m.sim[o + 2];
            let q = &mut self.s.cur[self.rig_parts[i]];
            q.rx = m.sim[o] - bx;
            q.ry = m.sim[o + 1] - by;
            q.rz = m.sim[o + 2] - bz;
        }
        self.motions.insert(e.id, m);
    }

    // ---- camadas (mistura do ataque anterior) -----------------------------------------------

    fn begin_layer(&mut self) {
        self.layer_base = self.s.cur.clone();
    }

    fn end_layer(&mut self, weight: f32) {
        for i in 0..self.s.cur.len() {
            let b = self.layer_base[i];
            let p = &mut self.s.cur[i];
            p.rx = lerp(b.rx, p.rx, weight);
            p.ry = lerp(b.ry, p.ry, weight);
            p.rz = lerp(b.rz, p.rz, weight);
            p.x = lerp(b.x, p.x, weight);
            p.y = lerp(b.y, p.y, weight);
            p.z = lerp(b.z, p.z, weight);
        }
    }

    // ---- morte ------------------------------------------------------------------------------

    fn group(&self, name: &str) -> Vec<Pt> {
        let l = &self.lay;
        match name {
            "neck*" => l.neck_chain.clone(),
            "tail*" => l.tails.iter().flatten().copied().collect(),
            "fingers*" => l.digits[0].iter().chain(l.digits[1].iter()).copied().collect(),
            "toes*" => l.digits[2].iter().chain(l.digits[3].iter()).copied().collect(),
            "plates*" => l.plates.clone(),
            _ => vec![self.get(name)],
        }
    }

    fn compile_death(&mut self) {
        let mut root = [[0.0f32; 9]; 4];
        // o pivo de y no original e 24 (altura dos pes no modelo); no rig daqui os pes ficam em y=0
        for r in root.iter_mut() {
            r[4] = 0.0;
        }
        let mut order: Vec<Pt> = Vec::new();
        let mut by_part: HashMap<Pt, [[f32; 6]; 4]> = HashMap::new();
        let specs = self.cfg.death;
        for k in 0..3 {
            for entry in specs[k].split(';') {
                let entry = entry.trim();
                if entry.is_empty() {
                    continue;
                }
                let mut kv = entry.split(':');
                let name = kv.next().unwrap().trim();
                let rest = kv.next().unwrap_or("");
                let groups: Vec<&str> = rest.split('@').collect();
                let mut v = [0.0f32; 9];
                for (g, grp) in groups.iter().enumerate().take(3) {
                    for (i, c) in grp.split(',').enumerate().take(3) {
                        v[g * 3 + i] = c.trim().parse().unwrap_or(0.0);
                    }
                }
                if name == "root" {
                    let r = &mut root[k + 1];
                    r[0] = v[0].to_radians();
                    r[1] = v[1].to_radians();
                    r[2] = v[2].to_radians();
                    r[6] = v[3];
                    r[7] = v[4];
                    r[8] = v[5];
                    if groups.len() > 2 {
                        // pivo informado: y vem em coordenadas do modelo (pes em 24)
                        r[3] = v[6];
                        r[4] = v[7] - 24.0;
                        r[5] = v[8];
                    }
                    continue;
                }
                let targets = self.group(name);
                let share = if name == "neck*" && !targets.is_empty() { 1.0 / targets.len() as f32 } else { 1.0 };
                for p in targets {
                    if !by_part.contains_key(&p) {
                        order.push(p);
                    }
                    let slot = &mut by_part.entry(p).or_insert([[0.0; 6]; 4])[k + 1];
                    for i in 0..3 {
                        slot[i] += v[i].to_radians() * share;
                        slot[3 + i] += v[3 + i];
                    }
                }
            }
        }
        for k in 1..3 {
            if root[k][0] != 0.0 || root[k][1] != 0.0 || root[k][2] != 0.0 {
                continue;
            }
            let src = [root[3][3], root[3][4], root[3][5]];
            root[k][3] = src[0];
            root[k][4] = src[1];
            root[k][5] = src[2];
        }
        let src = [root[1][3], root[1][4], root[1][5]];
        root[0][3] = src[0];
        root[0][4] = src[1];
        root[0][5] = src[2];
        let mut keys = vec![Vec::new(); 4];
        for &p in &order {
            let k = by_part[&p];
            for (kk, key) in keys.iter_mut().enumerate() {
                key.push(k[kk]);
            }
        }
        self.death = Some(DeathKeys { parts: order, keys, root });
    }

    pub(crate) fn death_pose(&mut self, _e: &EState, t: f32, age: f32) {
        if self.death.is_none() {
            self.compile_death();
        }
        let l = self.lay.clone();
        let (a, b, s, root_s);
        if t < 6.0 {
            a = 0;
            b = 1;
            s = smooth(t / 6.0);
            root_s = s;
        } else if t < 22.0 {
            a = 1;
            b = 1;
            s = 0.0;
            root_s = 0.0;
        } else if t < 34.0 {
            a = 1;
            b = 2;
            s = smooth((t - 22.0) / 12.0);
            root_s = s;
        } else if t < 50.0 {
            a = 2;
            b = 3;
            let k = (t - 34.0) / 16.0;
            s = smooth((k * 1.15).min(1.0));
            root_s = k * k;
        } else {
            a = 3;
            b = 3;
            s = 0.0;
            root_s = 0.0;
        }
        let (parts, apply, mut r) = {
            let d = self.death.as_ref().unwrap();
            let mut apply: Vec<(Pt, [f32; 6])> = Vec::new();
            for (i, &p) in d.parts.iter().enumerate() {
                let from = d.keys[a][i];
                let to = d.keys[b][i];
                let mut v = [0.0; 6];
                for j in 0..6 {
                    v[j] = lerp(from[j], to[j], s);
                }
                apply.push((p, v));
            }
            let mut r = [0.0f32; 9];
            for i in 0..9 {
                r[i] = lerp(d.root[a][i], d.root[b][i], root_s);
            }
            (d.parts.len(), apply, r)
        };
        let _ = parts;
        for (p, v) in apply {
            self.rotate(p, v[0], v[1], v[2]);
            self.offset(p, v[3], v[4], v[5]);
        }
        let ts = self.cfg.tail_sway;
        let agony = envelope(t, 1.0, 5.0, 20.0, 34.0);
        if agony > 0.0 {
            let ph = age;
            for chain in &l.tails {
                self.chain_swing(chain, 0.9, 0.2 * ts, -2.0, ph, agony);
                self.chain_wave(chain, 0.7, 0.08 * ts, -2.0, ph, agony);
            }
            self.rotate(l.right_arm, (ph * 0.9).sin() * 0.35 * agony, 0.0, (ph * 0.7).cos() * 0.15 * agony);
            self.rotate(l.left_arm, (ph * 0.9 + 2.0).sin() * 0.35 * agony, 0.0, -(ph * 0.7 + 1.0).cos() * 0.15 * agony);
            self.rotate(l.head, 0.0, (ph * 1.1).sin() * 0.2 * agony, (ph * 0.8).sin() * 0.08 * agony);
            self.rotate(l.jaw, (ph * 2.3).sin() * 0.08 * agony, 0.0, 0.0);
            self.rotate(l.body, 0.0, 0.0, (ph * 0.45).sin() * 0.07 * agony);
            self.rotate(l.right_leg, (ph * 0.45).sin() * 0.18 * agony, 0.0, 0.0);
            self.rotate(l.left_leg, -(ph * 0.45).sin() * 0.18 * agony, 0.0, 0.0);
            self.curl(&l.digits[0], (ph * 1.4).sin() * 0.3 * agony);
            self.curl(&l.digits[1], (ph * 1.4 + 1.0).sin() * 0.3 * agony);
        }
        let since = t - 50.0;
        if since > 0.0 && since < 12.0 {
            let k = since / 12.0;
            let bounce = (k * PI).sin() * (1.0 - k);
            r[7] -= bounce * 3.0 * self.detail;
            let flop = (k * 3.0 * PI).sin() * (1.0 - k) * (1.0 - k) * 0.22;
            self.rotate(l.right_arm, flop, 0.0, 0.0);
            self.rotate(l.left_arm, -flop, 0.0, 0.0);
            self.rotate(l.right_leg, -flop * 0.6, 0.0, 0.0);
            self.rotate(l.left_leg, flop * 0.6, 0.0, 0.0);
            self.rotate(l.head, flop * 0.5, 0.0, 0.0);
            for chain in &l.tails {
                self.chain_wave(chain, 1.0, 0.6, -2.0, k * 9.0, flop);
            }
        }
        let flick = envelope(t, 62.0, 65.0, 67.0, 72.0);
        if flick > 0.0 {
            for chain in &l.tails {
                let n = chain.len();
                for i in n.saturating_sub(3)..n {
                    self.s.cur[chain[i]].ry += ((t - 62.0) * 1.6).sin() * 0.3 * flick;
                }
            }
        }
        let cl = envelope(t, 70.0, 73.0, 75.0, 80.0);
        if cl > 0.0 {
            self.curl(&l.digits[0], 0.5 * cl);
            self.curl(&l.digits[1], 0.35 * cl);
            self.rotate(l.right_forearm, 0.1 * cl, 0.0, 0.0);
        }
        let breath = envelope(t, 80.0, 87.0, 89.0, 98.0);
        if breath > 0.0 {
            self.lift(l.body, 0.0, -0.8 * breath, 0.0);
            self.rotate(l.jaw, 0.15 * breath, 0.0, 0.0);
            self.rotate(l.head, -0.05 * breath, 0.0, 0.0);
            for &p in &l.plates {
                self.s.cur[p].rx += 0.12 * breath;
            }
        }
        self.turn_root(r);
        let vis = self.cfg.death_wings || _e.flying;
        self.s.cur[l.left_wing].visible = vis;
        self.s.cur[l.right_wing].visible = vis;
    }
}

#[allow(clippy::too_many_arguments)]
fn settle(m: &mut Motion, o: usize, target: f32, k: f32, c: f32, h: f32, steps: i32, slack: f32) {
    let mut x = m.sim[o];
    let mut v = m.vel[o];
    for _ in 0..steps {
        v += (k * (target - x) - c * v) * h;
        x += v * h;
    }
    if x > target + slack {
        x = target + slack;
        v = v.min(0.0);
    } else if x < target - slack {
        x = target - slack;
        v = v.max(0.0);
    }
    m.sim[o] = x;
    m.vel[o] = v;
}
