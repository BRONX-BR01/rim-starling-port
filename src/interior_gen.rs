//! `InteriorGenerator` + `InteriorPlan` do original: o corpo por dentro de um Kaiju morto.
//! Puro (sem host): monta a lista de blocos a partir da semente, como o original faz em outra
//! thread. A mesma semente da sempre o mesmo interior, entao o servidor pode refazer o plano ao
//! reabrir o mundo em vez de salvar milhares de posicoes.

use std::collections::{HashMap, HashSet, VecDeque};
use std::f64::consts::PI;

// ---- Random do Java (mesma sequencia do original) -------------------------------------------

pub struct JRand(i64);

impl JRand {
    const MUL: i64 = 0x5DEECE66D;
    const MASK: i64 = (1 << 48) - 1;
    pub fn new(seed: i64) -> JRand {
        JRand((seed ^ Self::MUL) & Self::MASK)
    }
    fn next(&mut self, bits: u32) -> i32 {
        self.0 = (self.0.wrapping_mul(Self::MUL).wrapping_add(0xB)) & Self::MASK;
        (self.0 >> (48 - bits)) as i32
    }
    pub fn next_int(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        if bound & -bound == bound {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % bound;
            if bits.wrapping_sub(val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }
    pub fn next_long(&mut self) -> i64 {
        ((self.next(32) as i64) << 32).wrapping_add(self.next(32) as i64)
    }
    pub fn next_bool(&mut self) -> bool {
        self.next(1) != 0
    }
    pub fn next_double(&mut self) -> f64 {
        let hi = (self.next(26) as i64) << 27;
        let lo = self.next(27) as i64;
        (hi + lo) as f64 * (1.0 / (1u64 << 53) as f64)
    }
    /// `Collections.shuffle(list, random)`.
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        let n = v.len();
        for i in (2..=n).rev() {
            let j = self.next_int(i as i32) as usize;
            v.swap(i - 1, j);
        }
    }
}

// ---- Blocos ---------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ax {
    X,
    Y,
    Z,
}

impl Ax {
    pub fn name(self) -> &'static str {
        match self {
            Ax::X => "x",
            Ax::Y => "y",
            Ax::Z => "z",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum B {
    Air,
    Flesh,
    Tissue,
    Placenta,
    Ichor,
    Vein,
    Membrane,
    Carapace,
    Sinew(Ax),
    Rib(Ax),
    Cartilage(Ax),
    Marrow(Ax),
    Heart,
    Brain,
    BrainCore,
    Valve,
    Exit,
    Cord,
    CordTip,
    Polyps,
    Liver,
    Spleen,
    Lung,
    Ganglion,
    BoneDeposit,
    FangBed,
    BlueGland,
    Hide,
    Tooth,
    BlueSac,
    Vent,
    Anemone,
    Amnion,
    Nerve,
    Pearl,
    BlueCrystal,
    Implant,
    PrecursorOre,
    Eye,
    Mucus,
    Spur { hanging: bool, tip: bool },
    Dung,
    Acid,
    BoneBlock(Ax),
    DriedKelp,
    WeatheredCopper,
    ExposedCopper,
    IronBars,
    IronChain(Ax),
    RawIron,
    /// 0 sul, 1 oeste, 2 norte, 3 leste (`Direction.from2DDataValue`).
    Chest(u8),
    SprucePlanks,
    StrippedSpruce(Ax),
    SpruceFence,
    SpruceSlab,
}

impl B {
    /// Nome do bloco no jogo e as propriedades do estado.
    pub fn id(self) -> (&'static str, Vec<(&'static str, &'static str)>) {
        let ax = |a: Ax| vec![("axis", a.name())];
        match self {
            B::Air => ("minecraft:air", vec![]),
            B::Flesh => ("rim:kaiju_flesh", vec![]),
            B::Tissue => ("rim:kaiju_tissue", vec![]),
            B::Placenta => ("rim:kaiju_placenta", vec![]),
            B::Ichor => ("rim:kaiju_ichor", vec![]),
            B::Vein => ("rim:kaiju_vein", vec![]),
            B::Membrane => ("rim:kaiju_membrane", vec![]),
            B::Carapace => ("rim:kaiju_carapace", vec![]),
            B::Sinew(a) => ("rim:kaiju_sinew", ax(a)),
            B::Rib(a) => ("rim:kaiju_rib", ax(a)),
            B::Cartilage(a) => ("rim:kaiju_cartilage_ring", ax(a)),
            B::Marrow(a) => ("rim:kaiju_marrow", ax(a)),
            B::Heart => ("rim:kaiju_heart", vec![]),
            B::Brain => ("rim:kaiju_brain", vec![]),
            B::BrainCore => ("rim:kaiju_brain_core", vec![]),
            B::Valve => ("rim:kaiju_valve", vec![]),
            B::Exit => ("rim:kaiju_exit", vec![]),
            B::Cord => ("rim:kaiju_cord", vec![]),
            B::CordTip => ("rim:kaiju_cord_tip", vec![]),
            B::Polyps => ("rim:kaiju_polyps", vec![]),
            B::Liver => ("rim:kaiju_liver_tissue", vec![]),
            B::Spleen => ("rim:kaiju_spleen_tissue", vec![]),
            B::Lung => ("rim:kaiju_lung_tissue", vec![]),
            B::Ganglion => ("rim:kaiju_ganglion", vec![]),
            B::BoneDeposit => ("rim:kaiju_bone_deposit", vec![]),
            B::FangBed => ("rim:kaiju_fang_bed", vec![]),
            B::BlueGland => ("rim:kaiju_blue_gland", vec![]),
            B::Hide => ("rim:kaiju_hide_block", vec![]),
            B::Tooth => ("rim:kaiju_tooth_block", vec![]),
            B::BlueSac => ("rim:kaiju_blue_sac", vec![]),
            B::Vent => ("rim:kaiju_vent", vec![]),
            B::Anemone => ("rim:kaiju_anemone", vec![]),
            B::Amnion => ("rim:kaiju_amnion", vec![]),
            B::Nerve => ("rim:kaiju_nerve", vec![]),
            B::Pearl => ("rim:kaiju_pearl", vec![]),
            B::BlueCrystal => ("rim:kaiju_blue_crystal", vec![]),
            B::Implant => ("rim:kaiju_precursor_implant", vec![]),
            B::PrecursorOre => ("rim:kaiju_precursor_ore", vec![]),
            B::Eye => ("rim:kaiju_eye", vec![]),
            B::Mucus => ("rim:kaiju_mucus", vec![]),
            B::Spur { hanging, tip } => (
                "rim:kaiju_bone_spur",
                vec![("hanging", if hanging { "true" } else { "false" }), ("tip", if tip { "true" } else { "false" })],
            ),
            B::Dung => ("rim:kaiju_dung", vec![]),
            B::Acid => ("rim:kaiju_blue_pool", vec![]),
            B::BoneBlock(a) => ("minecraft:bone_block", ax(a)),
            B::DriedKelp => ("minecraft:dried_kelp_block", vec![]),
            B::WeatheredCopper => ("minecraft:weathered_copper", vec![]),
            B::ExposedCopper => ("minecraft:exposed_copper", vec![]),
            B::IronBars => ("minecraft:iron_bars", vec![]),
            B::IronChain(a) => ("minecraft:iron_chain", ax(a)),
            B::RawIron => ("minecraft:raw_iron_block", vec![]),
            B::Chest(d) => ("minecraft:chest", vec![("facing", ["south", "west", "north", "east"][(d & 3) as usize])]),
            B::SprucePlanks => ("minecraft:spruce_planks", vec![]),
            B::StrippedSpruce(a) => ("minecraft:stripped_spruce_log", ax(a)),
            B::SpruceFence => ("minecraft:spruce_fence", vec![]),
            B::SpruceSlab => ("minecraft:spruce_slab", vec![]),
        }
    }

    fn is_rib(self) -> bool {
        matches!(self, B::Rib(_))
    }

    fn plain_tissue(self) -> bool {
        matches!(self, B::Flesh | B::Tissue | B::Placenta | B::Vein | B::Membrane | B::Sinew(_))
    }

    /// `InteriorManager.isNode`: os pontos de saque contados para "saqueado".
    pub fn is_node(self) -> bool {
        matches!(self, B::Marrow(_) | B::Hide | B::Tooth | B::BlueSac | B::BrainCore)
    }
}

// ---- Plano ---------------------------------------------------------------------------------

pub type P = [i32; 3];

#[derive(Default)]
pub struct Plan {
    pub anchor: P,
    pos: Vec<P>,
    state: Vec<B>,
    index: HashMap<P, usize>,
    pub spawn: P,
    pub heart: Option<P>,
    pub brain: Option<P>,
    pub exits: i32,
    pub nodes: Vec<P>,
    node_set: HashSet<P>,
    pub cores: Vec<P>,
    pub guardian: Option<[f64; 4]>,
    pub nerves: Vec<P>,
    pub nerve_next: Vec<i32>,
    pub nerve_hops: Vec<i32>,
    pub spots: Vec<P>,
    pub vents: Vec<P>,
    pub chests: Vec<P>,
    pub chest_tier: i32,
    pub rares: Vec<P>,
    /// Bolsas de ar: centro e raio.
    pub lungs: Vec<[f64; 4]>,
    pub valves: Vec<Vec<P>>,
    pub min: P,
    pub max: P,
}

impl Plan {
    fn new(anchor: P) -> Plan {
        Plan { anchor, ..Default::default() }
    }
    fn add(&mut self, p: P, s: B) {
        if let Some(&at) = self.index.get(&p) {
            self.state[at] = s;
        } else {
            self.index.insert(p, self.pos.len());
            self.pos.push(p);
            self.state.push(s);
        }
    }
    pub fn get(&self, p: P) -> Option<B> {
        self.index.get(&p).map(|&i| self.state[i])
    }
    fn node(&mut self, p: P) {
        self.nodes.push(p);
        self.node_set.insert(p);
    }
    fn has_node(&self, p: P) -> bool {
        self.node_set.contains(&p)
    }
    pub fn size(&self) -> usize {
        self.pos.len()
    }
    pub fn count(&self, f: impl Fn(B) -> bool) -> usize {
        self.state.iter().filter(|s| f(**s)).count()
    }
    pub fn at(&self, i: usize) -> (P, B) {
        (self.pos[i], self.state[i])
    }
}

// ---- Formas --------------------------------------------------------------------------------

pub const MAW: u8 = 1;
pub const THROAT: u8 = 2;
pub const RIBS: u8 = 3;
pub const HEART: u8 = 4;
pub const STOMACH: u8 = 5;
pub const WOMB: u8 = 6;
pub const BRAIN: u8 = 7;
pub const SAC: u8 = 8;
pub const TUBE: u8 = 9;
pub const NURSERY: u8 = 10;
pub const PANTRY: u8 = 11;
pub const WASTE: u8 = 12;
pub const HOARD: u8 = 13;
pub const LIVER: u8 = 14;
pub const SPLEEN: u8 = 15;
pub const LUNG: u8 = 16;
pub const POUCH: u8 = 17;
pub const GANGLION: u8 = 18;

const VOID: u8 = 0;
const AIR: u8 = 1;
const WALL: u8 = 2;
const SHELL: u8 = 3;

#[derive(Clone, Copy, Debug)]
struct Ell {
    tag: u8,
    cx: f64,
    cy: f64,
    cz: f64,
    rx: f64,
    ry: f64,
    rz: f64,
    rmin: f64,
}

impl Ell {
    fn new(tag: u8, cx: f64, cy: f64, cz: f64, rx: f64, ry: f64, rz: f64) -> Ell {
        Ell { tag, cx, cy, cz, rx, ry, rz, rmin: rx.min(ry.min(rz)) }
    }
    fn sdf(&self, x: f64, y: f64, z: f64) -> f64 {
        let dx = (x - self.cx) / self.rx;
        let dy = (y - self.cy) / self.ry;
        let dz = (z - self.cz) / self.rz;
        ((dx * dx + dy * dy + dz * dz).sqrt() - 1.0) * self.rmin
    }
}

#[derive(Clone, Copy, Debug)]
struct Tube {
    a: [f64; 3],
    b: [f64; 3],
    ra: f64,
    rb: f64,
    len2: f64,
}

impl Tube {
    fn sdf(&self, x: f64, y: f64, z: f64) -> f64 {
        let [ax, ay, az] = self.a;
        let [bx, by, bz] = self.b;
        let t = (((x - ax) * (bx - ax) + (y - ay) * (by - ay) + (z - az) * (bz - az)) / self.len2).clamp(0.0, 1.0);
        let qx = ax + (bx - ax) * t - x;
        let qy = ay + (by - ay) * t - y;
        let qz = az + (bz - az) * t - z;
        (qx * qx + qy * qy + qz * qz).sqrt() - (self.ra + (self.rb - self.ra) * t)
    }
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    E(Ell),
    T(Tube),
}

#[derive(Clone, Copy, Debug)]
struct Prim {
    tag: u8,
    warp: f64,
    lo: [f64; 3],
    hi: [f64; 3],
    shape: Shape,
}

impl Prim {
    fn ell(e: Ell) -> Prim {
        Prim {
            tag: e.tag,
            warp: 1.0,
            lo: [e.cx - e.rx, e.cy - e.ry, e.cz - e.rz],
            hi: [e.cx + e.rx, e.cy + e.ry, e.cz + e.rz],
            shape: Shape::E(e),
        }
    }
    fn tube(tag: u8, a: [f64; 3], b: [f64; 3], ra: f64, rb: f64) -> Prim {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(1.0e-6);
        let r = ra.max(rb);
        Prim {
            tag,
            warp: 0.45,
            lo: [a[0].min(b[0]) - r, a[1].min(b[1]) - r, a[2].min(b[2]) - r],
            hi: [a[0].max(b[0]) + r, a[1].max(b[1]) + r, a[2].max(b[2]) + r],
            shape: Shape::T(Tube { a, b, ra, rb, len2 }),
        }
    }
    fn sdf(&self, x: f64, y: f64, z: f64) -> f64 {
        match &self.shape {
            Shape::E(e) => e.sdf(x, y, z),
            Shape::T(t) => t.sdf(x, y, z),
        }
    }
}

struct Valve {
    c: [f64; 3],
    axis: [f64; 3],
    r: f64,
}

struct Duct {
    a: [f64; 3],
    b: [f64; 3],
    out: f64,
}

// ---- Grade ---------------------------------------------------------------------------------

struct Grid {
    o: [i32; 3],
    n: [i32; 3],
    kind: Vec<u8>,
    tag: Vec<u8>,
    anchor: P,
}

impl Grid {
    fn index(&self, x: i32, y: i32, z: i32) -> i32 {
        let i = x - self.o[0];
        let j = y - self.o[1];
        let k = z - self.o[2];
        if i >= 0 && j >= 0 && k >= 0 && i < self.n[0] && j < self.n[1] && k < self.n[2] {
            (i * self.n[1] + j) * self.n[2] + k
        } else {
            -1
        }
    }
    fn kind(&self, x: i32, y: i32, z: i32) -> u8 {
        let i = self.index(x, y, z);
        if i < 0 { VOID } else { self.kind[i as usize] }
    }
    fn tag(&self, x: i32, y: i32, z: i32) -> u8 {
        let i = self.index(x, y, z);
        if i < 0 { 0 } else { self.tag[i as usize] }
    }
    fn air(&self, x: i32, y: i32, z: i32) -> bool {
        self.kind(x, y, z) == AIR
    }
    fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        let k = self.kind(x, y, z);
        k == WALL || k == SHELL
    }
    fn world(&self, x: i32, y: i32, z: i32) -> P {
        [self.anchor[0] + x, self.anchor[1] + y, self.anchor[2] + z]
    }
    fn cell(&self, idx: usize) -> [i32; 3] {
        let idx = idx as i32;
        let k = idx % self.n[2];
        let j = idx / self.n[2] % self.n[1];
        let i = idx / (self.n[2] * self.n[1]);
        [self.o[0] + i, self.o[1] + j, self.o[2] + k]
    }
    fn world_of(&self, idx: usize) -> P {
        let c = self.cell(idx);
        self.world(c[0], c[1], c[2])
    }
}

// ---- Ruido ---------------------------------------------------------------------------------

pub fn hash(x: i32, y: i32, z: i32, seed: i32) -> i32 {
    let mut h = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(z.wrapping_mul(1274126177))
        .wrapping_add(seed.wrapping_mul(1442695041));
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    h ^ ((h as u32) >> 16) as i32
}

fn rnd(x: i32, y: i32, z: i32, seed: i32) -> f64 {
    (hash(x, y, z, seed) & 16777215) as f64 / 16777215.0 * 2.0 - 1.0
}

pub fn noise(x: f64, y: f64, z: f64, seed: i32) -> f64 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let z0 = z.floor() as i32;
    let mut fx = x - x0 as f64;
    let mut fy = y - y0 as f64;
    let mut fz = z - z0 as f64;
    fx = fx * fx * (3.0 - 2.0 * fx);
    fy = fy * fy * (3.0 - 2.0 * fy);
    fz = fz * fz * (3.0 - 2.0 * fz);
    let c000 = rnd(x0, y0, z0, seed);
    let c100 = rnd(x0 + 1, y0, z0, seed);
    let c010 = rnd(x0, y0 + 1, z0, seed);
    let c110 = rnd(x0 + 1, y0 + 1, z0, seed);
    let c001 = rnd(x0, y0, z0 + 1, seed);
    let c101 = rnd(x0 + 1, y0, z0 + 1, seed);
    let c011 = rnd(x0, y0 + 1, z0 + 1, seed);
    let c111 = rnd(x0 + 1, y0 + 1, z0 + 1, seed);
    let a = c000 + (c100 - c000) * fx;
    let b = c010 + (c110 - c010) * fx;
    let c = c001 + (c101 - c001) * fx;
    let d = c011 + (c111 - c011) * fx;
    let e = a + (b - a) * fy;
    let f = c + (d - c) * fy;
    e + (f - e) * fz
}

fn swelling(x: f64, y: f64, z: f64, seed: i32) -> f64 {
    let cx = (x / 8.0).floor() as i32;
    let cy = (y / 8.0).floor() as i32;
    let cz = (z / 8.0).floor() as i32;
    let mut best: f64 = 0.0;
    for i in -1..=1 {
        for j in -1..=1 {
            for k in -1..=1 {
                let (gx, gy, gz) = (cx + i, cy + j, cz + k);
                let h = hash(gx, gy, gz, seed);
                if h & 3 != 0 {
                    let u = h as u32;
                    let ox = (gx as f64 + 0.15 + 0.7 * (((u >> 4) & 255) as f64 / 255.0)) * 8.0;
                    let oy = (gy as f64 + 0.15 + 0.7 * (((u >> 12) & 255) as f64 / 255.0)) * 8.0;
                    let oz = (gz as f64 + 0.15 + 0.7 * (((u >> 20) & 255) as f64 / 255.0)) * 8.0;
                    let r = 1.6 + 1.4 * (((u >> 28) & 15) as f64 / 15.0);
                    let dist = ((x - ox) * (x - ox) + (y - oy) * (y - oy) + (z - oz) * (z - oz)).sqrt();
                    best = best.max(r - dist);
                }
            }
        }
    }
    best
}

fn smooth(a: f64, b: f64, v: f64) -> f64 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sq(v: f64) -> f64 {
    v * v
}

fn fl(v: f64) -> i32 {
    v.floor() as i32
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: [f64; 3]) -> [f64; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l < 1.0e-9 { [0.0, 0.0, 1.0] } else { [a[0] / l, a[1] / l, a[2] / l] }
}

/// `InteriorGenerator.bodySize`: o tamanho do corpo deitado comparado ao de referencia.
pub fn body_size(rest_length: f64, rest_width: f64, giant: bool) -> f64 {
    if rest_length <= 0.0 || rest_width <= 0.0 {
        return 0.0;
    }
    let reference = 559.32 * if giant { 9.0 } else { 1.0 };
    (rest_length * rest_width / reference).sqrt().clamp(0.8, 1.5)
}

const DIRS6: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

struct Gen {
    rich: f64,
}

impl Gen {
    fn rich(&self, n: f64) -> i32 {
        (n * self.rich).round() as i32
    }
}

fn tube(prims: &mut Vec<Prim>, record: Option<&mut Vec<[f64; 7]>>, tag: u8, a: [f64; 3], b: [f64; 3], ra: f64, rb: f64, r: &mut JRand, bend: f64) {
    let m = [
        (a[0] + b[0]) / 2.0 + (r.next_double() - 0.5) * bend,
        (a[1] + b[1]) / 2.0 + (r.next_double() - 0.5) * bend * 0.5,
        (a[2] + b[2]) / 2.0 + (r.next_double() - 0.5) * bend * 2.0,
    ];
    let rm = (ra + rb) / 2.0;
    prims.push(Prim::tube(tag, a, m, ra, rm));
    prims.push(Prim::tube(tag, m, b, rm, rb));
    if let Some(rec) = record {
        rec.push([a[0], a[1], a[2], b[0], b[1], b[2], rm]);
    }
}

fn valve(a: [f64; 3], b: [f64; 3], at: f64, r: f64) -> Valve {
    let c = [a[0] + (b[0] - a[0]) * at, a[1] + (b[1] - a[1]) * at, a[2] + (b[2] - a[2]) * at];
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    Valve { c, axis: [d[0] / l, d[1] / l, d[2] / l], r }
}

#[allow(clippy::too_many_arguments)]
fn room(
    prims: &mut Vec<Prim>,
    record: &mut Vec<[f64; 7]>,
    rooms: &mut Vec<Ell>,
    order: &[u8],
    most: usize,
    from: [f64; 3],
    dir: [f64; 3],
    tr: f64,
    s: f64,
    r: &mut JRand,
    chance: f64,
) {
    if rooms.len() >= most || r.next_double() > chance {
        return;
    }
    let kind = order[rooms.len()];
    let rx = if kind == NURSERY { 8.0 } else { 6.5 } * s;
    let ry = if kind == NURSERY { 4.4 } else { 3.8 } * s;
    let len = (9.0 + r.next_double() * 5.0) * s;
    let cx = from[0] + dir[0] * (len + rx);
    let cz = from[2] + dir[2] * (len + rx);
    let cy = from[1] - tr + ry * 0.92;
    for p in prims.iter() {
        if let Shape::E(e) = &p.shape {
            if e.tag != SAC {
                let dx = e.cx - cx;
                let dz = e.cz - cz;
                if dx * dx + dz * dz < (e.rx.max(e.rz) + rx + 3.0 * s).powi(2) && (e.cy - cy).abs() < e.ry + ry + 2.0 * s {
                    return;
                }
            }
        }
    }
    let rz = rx * (0.85 + r.next_double() * 0.3);
    let rm = Ell::new(kind, cx, cy, cz, rx, ry, rz);
    rooms.push(rm);
    prims.push(Prim::ell(rm));
    tube(prims, Some(record), TUBE, from, [cx - dir[0] * rx * 0.7, from[1], cz - dir[2] * rx * 0.7], tr, tr, r, 1.5);
    let floor_axis = cy - ry + tr;
    let next = [dir, [dir[2], 0.0, -dir[0]], [-dir[2], 0.0, dir[0]]];
    for d in next {
        let start = [cx + d[0] * rx * 0.7, floor_axis, cz + d[2] * rm.rz * 0.7];
        room(prims, record, rooms, order, most, start, d, tr, s, r, chance * 0.55);
    }
}

fn carve(prims: &[Prim], anchor: P, seed: i64) -> Grid {
    let mut lo = [1.0e9f64; 3];
    let mut hi = [-1.0e9f64; 3];
    for p in prims {
        for a in 0..3 {
            lo[a] = lo[a].min(p.lo[a]);
            hi[a] = hi[a].max(p.hi[a]);
        }
    }
    let pad = 9;
    let o = [fl(lo[0]) - pad, fl(lo[1]) - pad, fl(lo[2]) - pad];
    let n = [
        hi[0].ceil() as i32 + pad - o[0],
        hi[1].ceil() as i32 + pad - o[1],
        hi[2].ceil() as i32 + pad - o[2],
    ];
    let total = (n[0] * n[1] * n[2]) as usize;
    let mut g = Grid { o, n, kind: vec![VOID; total], tag: vec![0; total], anchor };
    let ns = seed as i32;
    let reach = 8.0;
    for i in 0..n[0] {
        let px = (o[0] + i) as f64 + 0.5;
        // Primitivas que alcancam esta fatia em x.
        let near_x: Vec<&Prim> = prims.iter().filter(|p| !(px < p.lo[0] - reach || px > p.hi[0] + reach)).collect();
        for j in 0..n[1] {
            let py = (o[1] + j) as f64 + 0.5;
            for k in 0..n[2] {
                let pz = (o[2] + k) as f64 + 0.5;
                let mut best = 1.0e9;
                let mut near: Option<&Prim> = None;
                for p in &near_x {
                    if !(py < p.lo[1] - reach || py > p.hi[1] + reach || pz < p.lo[2] - reach || pz > p.hi[2] + reach) {
                        let d = p.sdf(px, py, pz);
                        if d < best {
                            best = d;
                            near = Some(p);
                        }
                    }
                }
                let Some(near) = near else { continue };
                if best > reach {
                    continue;
                }
                let nz = noise(px * 0.085, py * 0.085, pz * 0.085, ns) * 1.7 + noise(px * 0.22, py * 0.22, pz * 0.22, ns.wrapping_add(9)) * 0.7;
                let mut d = best + nz * near.warp;
                let inside = if near.tag == MAW { 0.0 } else { (0.5 - d).clamp(0.0, 1.0) };
                if inside > 0.0 {
                    let ridge = 1.0 - noise(px * 0.05, py * 0.07, pz * 0.05, ns.wrapping_add(21)).abs();
                    let fold = if ridge > 0.84 { (ridge - 0.84) / 0.16 * 1.9 } else { 0.0 };
                    d += (fold + swelling(px, py, pz, ns.wrapping_add(23))).min(2.8) * near.warp * inside;
                }
                let idx = ((i * n[1] + j) * n[2] + k) as usize;
                if d < 0.0 {
                    g.kind[idx] = AIR;
                } else if d < 3.0 {
                    g.kind[idx] = WALL;
                } else if d < 5.0 {
                    g.kind[idx] = SHELL;
                }
                g.tag[idx] = near.tag;
            }
        }
    }
    g
}

/// `InteriorGenerator.plan`: o interior inteiro, da boca ao cerebro.
pub fn plan(anchor: P, category: i32, giant: bool, body: f64, seed: i64) -> Plan {
    let mut r = JRand::new(seed);
    let cat = category.clamp(1, 5);
    let size = if body > 0.0 { body } else { (0.8 + 0.12 * cat as f64) / 1.16 };
    let s = 1.16 * size * if giant { 1.5 } else { 1.0 };
    let gn = Gen { rich: size * size };
    let mut prims: Vec<Prim> = Vec::new();
    let mut valves: Vec<Valve> = Vec::new();
    let mut sac_tubes: Vec<[f64; 7]> = Vec::new();
    let mrx = 6.5 * s;
    let mry = 4.4 * s;
    let mrz = 5.8 * s;
    let maw = Ell::new(MAW, 0.0, 0.0, 0.0, mrx, mry, mrz);
    prims.push(Prim::ell(maw));
    let throat_a = [mrx * 0.45, -1.0, 0.0];
    let throat_b = [mrx + 22.0 * s, -6.0 * s, (r.next_double() - 0.5) * 8.0];
    tube(&mut prims, Some(&mut sac_tubes), THROAT, throat_a, throat_b, 2.7 * s, 3.3 * s, &mut r, 3.0);
    let rrx = 15.0 * s;
    let rry = 8.5 * s;
    let rrz = 10.5 * s;
    let ribs_c = [throat_b[0] + rrx * 0.8, throat_b[1] - 1.5 * s, throat_b[2] * 0.5];
    let ribs = Ell::new(RIBS, ribs_c[0], ribs_c[1], ribs_c[2], rrx, rry, rrz);
    prims.push(Prim::ell(ribs));
    let mut heart: Option<Ell> = None;
    if cat >= 3 {
        let side = if r.next_bool() { 1.0 } else { -1.0 };
        let hr = 6.2 * s;
        let hc = [ribs_c[0] + rrx * 0.15, ribs_c[1] + 1.5, ribs_c[2] + side * (rrz + 5.5 * s + hr)];
        let h = Ell::new(HEART, hc[0], hc[1], hc[2], hr, hr * 0.95, hr);
        heart = Some(h);
        prims.push(Prim::ell(h));
        tube(&mut prims, Some(&mut sac_tubes), TUBE, [ribs_c[0] + rrx * 0.15, ribs_c[1] - 1.0, ribs_c[2] + side * rrz * 0.6], hc, 3.0 * s, 3.0 * s, &mut r, 1.5);
    }
    let srx = 12.0 * s;
    let sry = 7.0 * s;
    let srz = 9.5 * s;
    let sz = (if r.next_bool() { 1.0 } else { -1.0 }) * 5.0 * s;
    let stomach_c = [ribs_c[0] + rrx + 7.5 * s + srx, ribs_c[1] - 3.0 * s, sz];
    let stomach = Ell::new(STOMACH, stomach_c[0], stomach_c[1], stomach_c[2], srx, sry, srz);
    prims.push(Prim::ell(stomach));
    let gut_a = [ribs_c[0] + rrx * 0.7, ribs_c[1] - 2.0, ribs_c[2]];
    let gut_b = [stomach_c[0] - srx * 0.7, stomach_c[1], stomach_c[2]];
    tube(&mut prims, Some(&mut sac_tubes), TUBE, gut_a, gut_b, 3.0 * s, 3.0 * s, &mut r, 2.0);
    valves.push(valve(gut_a, gut_b, 0.5, 3.0 * s));
    let mut last = stomach_c;
    let mut last_rx = srx;
    let mut womb: Option<Ell> = None;
    if cat >= 2 {
        let wrx = 10.0 * s;
        let wry = 7.0 * s;
        let wrz = 8.5 * s;
        let womb_c = [stomach_c[0] + srx + 6.5 * s + wrx, stomach_c[1] + 2.0 * s, -sz * 0.6];
        let w = Ell::new(WOMB, womb_c[0], womb_c[1], womb_c[2], wrx, wry, wrz);
        womb = Some(w);
        prims.push(Prim::ell(w));
        tube(
            &mut prims,
            Some(&mut sac_tubes),
            TUBE,
            [stomach_c[0] + srx * 0.7, stomach_c[1] + 0.5, stomach_c[2]],
            [womb_c[0] - wrx * 0.7, womb_c[1] - 1.0, womb_c[2]],
            2.9 * s,
            2.9 * s,
            &mut r,
            2.0,
        );
        last = womb_c;
        last_rx = wrx;
    }
    let brx = 8.5 * s;
    let bry = 8.0 * s;
    let brz = 8.5 * s;
    let brain_c = [last[0] + last_rx + 7.0 * s + brx, last[1] + 9.0 * s, last[2] * 0.3];
    let vault = Ell::new(BRAIN, brain_c[0], brain_c[1], brain_c[2], brx, bry, brz);
    prims.push(Prim::ell(vault));
    let up_a = [last[0] + last_rx * 0.7, last[1] + 1.0, last[2]];
    let up_b = [brain_c[0] - brx * 0.7, brain_c[1] - bry * 0.4, brain_c[2]];
    tube(&mut prims, Some(&mut sac_tubes), TUBE, up_a, up_b, 2.8 * s, 2.8 * s, &mut r, 1.5);
    valves.push(valve(up_a, up_b, 0.55, 2.8 * s));
    let side_z = if stomach_c[2] >= 0.0 { 1.0 } else { -1.0 };
    let mut liver: Option<Ell> = None;
    let mut spleen: Option<Ell> = None;
    let mut lung: Option<Ell> = None;
    let mut pouch: Option<Ell> = None;
    let mut ganglion: Option<Ell> = None;
    let mut lungs: Vec<[f64; 4]> = Vec::new();
    if r.next_double() < 0.55 + 0.08 * cat as f64 {
        let lrx = 8.0 * s;
        let lry = 4.2 * s;
        let lrz = 6.0 * s;
        let lc = [stomach_c[0] + srx * 0.15, stomach_c[1] + s, stomach_c[2] - side_z * (srz + 5.0 * s + lrz)];
        let l = Ell::new(LIVER, lc[0], lc[1], lc[2], lrx, lry, lrz);
        liver = Some(l);
        prims.push(Prim::ell(l));
        tube(
            &mut prims,
            Some(&mut sac_tubes),
            TUBE,
            [stomach_c[0], stomach_c[1] - sry * 0.2, stomach_c[2] - side_z * srz * 0.6],
            [lc[0], lc[1] - lry * 0.3, lc[2] + side_z * lrz * 0.6],
            2.5 * s,
            2.5 * s,
            &mut r,
            1.5,
        );
    }
    let heart_side = match heart {
        None => {
            if r.next_bool() {
                1.0
            } else {
                -1.0
            }
        }
        Some(h) => (h.cz - ribs_c[2]).signum(),
    };
    if r.next_double() < 0.4 + 0.05 * cat as f64 {
        let spr = 4.6 * s;
        let pc = [ribs_c[0] - rrx * 0.25, ribs_c[1] - s, ribs_c[2] - heart_side * (rrz + 4.0 * s + spr)];
        let e = Ell::new(SPLEEN, pc[0], pc[1], pc[2], spr, spr * 0.85, spr);
        spleen = Some(e);
        prims.push(Prim::ell(e));
        tube(&mut prims, Some(&mut sac_tubes), TUBE, [pc[0], ribs_c[1] - 2.0, ribs_c[2] - heart_side * rrz * 0.6], pc, 2.4 * s, 2.4 * s, &mut r, 1.2);
    }
    if r.next_double() < 0.5 {
        let ar = 5.4 * s;
        let tm = [(throat_a[0] + throat_b[0]) / 2.0, (throat_a[1] + throat_b[1]) / 2.0, (throat_a[2] + throat_b[2]) / 2.0];
        let az = if r.next_bool() { 1.0 } else { -1.0 };
        let ac = [tm[0], tm[1] + s, tm[2] + az * (3.0 * s + 4.0 * s + ar)];
        let e = Ell::new(LUNG, ac[0], ac[1], ac[2], ar * 1.1, ar * 0.85, ar);
        lung = Some(e);
        prims.push(Prim::ell(e));
        tube(&mut prims, Some(&mut sac_tubes), TUBE, tm, [ac[0], ac[1] - ar * 0.3, ac[2] - az * ar * 0.6], 2.3 * s, 2.3 * s, &mut r, 1.2);
        lungs.push([ac[0], ac[1], ac[2], ar * 1.1]);
    }
    if r.next_double() < 0.22 + 0.12 * (size - 1.0) + 0.04 * (cat - 3) as f64 {
        let pr = 3.4 * s;
        let qc = [stomach_c[0] + srx * 0.55, stomach_c[1] - sry * 0.25, stomach_c[2] + side_z * (srz + 5.5 * s + pr)];
        let e = Ell::new(POUCH, qc[0], qc[1], qc[2], pr, pr * 0.8, pr);
        pouch = Some(e);
        prims.push(Prim::ell(e));
        tube(&mut prims, None, TUBE, [stomach_c[0] + srx * 0.5, stomach_c[1] - sry * 0.3, stomach_c[2] + side_z * srz * 0.6], qc, 1.7 * s, 1.7 * s, &mut r, 3.0);
    }
    let gchance = if cat >= 4 { 1.0 } else if cat == 3 { 0.45 } else { 0.15 };
    if r.next_double() < gchance {
        let gr = 4.8 * s;
        let gc = [brain_c[0] + brx + 5.0 * s + gr, brain_c[1] + 2.0 * s, brain_c[2] + (r.next_double() - 0.5) * 6.0 * s];
        let e = Ell::new(GANGLION, gc[0], gc[1], gc[2], gr, gr * 0.9, gr);
        ganglion = Some(e);
        prims.push(Prim::ell(e));
        let ga = [brain_c[0] + brx * 0.7, brain_c[1] + s, brain_c[2]];
        let gb = [gc[0] - gr * 0.7, gc[1] - gr * 0.3, gc[2]];
        tube(&mut prims, Some(&mut sac_tubes), TUBE, ga, gb, 2.4 * s, 2.4 * s, &mut r, 1.0);
        valves.push(valve(ga, gb, 0.5, 2.4 * s));
    }
    let dr = 2.0 * s;
    let mut ducts: Vec<Duct> = Vec::new();
    if let Some(w) = womb {
        if r.next_double() < 0.65 {
            ducts.push(Duct {
                a: [ribs_c[0] + rrx * 0.45, ribs_c[1] - 1.0, ribs_c[2] - side_z * rrz * 0.55],
                b: [w.cx - w.rx * 0.55, w.cy - w.ry * 0.3, w.cz - side_z * w.rz * 0.4],
                out: -side_z * (srz + 8.0 * s),
            });
        }
    }
    if let Some(h) = heart {
        if r.next_double() < 0.55 {
            ducts.push(Duct {
                a: [h.cx + h.rx * 0.55, h.cy - h.ry * 0.3, h.cz],
                b: [stomach_c[0] - srx * 0.35, stomach_c[1] - sry * 0.1, stomach_c[2] + (h.cz - stomach_c[2]).signum() * srz * 0.5],
                out: h.cz.signum() * 6.0 * s,
            });
        }
    }
    if let (Some(sp), Some(lv)) = (spleen, liver) {
        if r.next_double() < 0.5 {
            ducts.push(Duct { a: [sp.cx + sp.rx * 0.5, sp.cy, sp.cz], b: [lv.cx - lv.rx * 0.6, lv.cy, lv.cz], out: sp.cz.signum() * 4.0 * s });
        }
    }
    for d in &ducts {
        let m = [(d.a[0] + d.b[0]) / 2.0, (d.a[1] + d.b[1]) / 2.0 - s, (d.a[2] + d.b[2]) / 2.0 + d.out];
        tube(&mut prims, None, TUBE, d.a, m, dr, dr * 1.1, &mut r, 3.0 * s);
        tube(&mut prims, None, TUBE, m, d.b, dr * 1.1, dr, &mut r, 3.0 * s);
    }
    let organs = [liver, spleen, lung, pouch, ganglion];
    let pockets = 1 + cat;
    let mut i = 0;
    while i < pockets && !sac_tubes.is_empty() {
        let t = sac_tubes[r.next_int(sac_tubes.len() as i32) as usize];
        let k = 0.25 + r.next_double() * 0.5;
        let p = [t[0] + (t[3] - t[0]) * k, t[1] + (t[4] - t[1]) * k, t[2] + (t[5] - t[2]) * k];
        let a = r.next_double() * PI * 2.0;
        let out = t[6] + 2.2;
        prims.push(Prim::ell(Ell::new(SAC, p[0] + a.cos() * out * 0.3, p[1] + 0.5, p[2] + a.sin() * out, 2.7, 2.4, 2.7)));
        i += 1;
    }
    let mut rooms: Vec<Ell> = Vec::new();
    if let Some(w) = womb {
        let order = [PANTRY, WASTE, HOARD, PANTRY, HOARD, WASTE, PANTRY, HOARD];
        let most = (order.len() as i32).min(2 + cat + giant as i32 + (size > 1.2) as i32 + (size > 1.45) as i32) as usize;
        let tr = 2.4 * s;
        for side in [-1.0, 1.0] {
            let ty = w.cy - w.ry * 0.6 + tr;
            let from = [w.cx + (r.next_double() - 0.5) * w.rx * 0.6, ty, w.cz + side * w.rz * 0.75];
            room(&mut prims, &mut sac_tubes, &mut rooms, &order, most, from, [0.0, 0.0, side], tr, s, &mut r, 1.0);
        }
    }
    let mut g = carve(&prims, anchor, seed);
    let mut plan = Plan::new(anchor);
    for l in &lungs {
        plan.lungs.push([anchor[0] as f64 + l[0], anchor[1] as f64 + l[1], anchor[2] as f64 + l[2], l[3]]);
    }
    let mut f = JRand::new(seed ^ 25214903917);
    let parts = Parts { cat, s, giant, maw, ribs, heart, stomach, womb, vault, throat_a, throat_b };
    furnish(&gn, &mut g, &mut plan, &mut f, &parts, &valves, &rooms);
    rare_finds(&g, &mut plan, &mut f, cat, size, &organs);
    plan
}

struct Parts {
    cat: i32,
    s: f64,
    giant: bool,
    maw: Ell,
    ribs: Ell,
    heart: Option<Ell>,
    stomach: Ell,
    womb: Option<Ell>,
    vault: Ell,
    throat_a: [f64; 3],
    throat_b: [f64; 3],
}

fn rib_at(g: &Grid, over: &mut [Option<B>], rib_cells: &mut Vec<usize>, x: i32, y: i32, z: i32, thick: i32, ax: Ax, end: bool) {
    for t in 0..thick {
        let idx = g.index(x + t, y, z);
        if idx >= 0 && g.kind[idx as usize] != VOID && g.kind[idx as usize] != SHELL {
            let idx = idx as usize;
            if !over[idx].is_some_and(|b| b.is_rib()) {
                rib_cells.push(idx);
            }
            over[idx] = Some(B::Rib(ax));
            if end {
                root(g, over, x + t, y, z, ax);
            }
        }
    }
}

fn root(g: &Grid, over: &mut [Option<B>], x: i32, y: i32, z: i32, ax: Ax) {
    for d in DIRS6 {
        let n = g.index(x + d[0], y + d[1], z + d[2]);
        if n >= 0 && g.kind[n as usize] == WALL && over[n as usize].is_none() {
            over[n as usize] = Some(B::Sinew(ax));
        }
    }
}

fn ore(x: i32, y: i32, z: i32, tag: u8, exposed: bool, ns: i32) -> Option<B> {
    let h = hash(x, y, z, ns.wrapping_add(71));
    let u = h as u32;
    let hoard = tag == HOARD;
    let (xf, yf, zf) = (x as f64, y as f64, z as f64);
    let bone_lim = if hoard { 0.4 } else if tag != RIBS && tag != THROAT { 0.72 } else { 0.62 };
    if tag != MAW && noise(xf * 0.23, yf * 0.23, zf * 0.23, ns.wrapping_add(61)) > bone_lim && h & 3 != 0 {
        return Some(B::BoneDeposit);
    }
    if (tag == MAW || tag == THROAT || hoard) && noise(xf * 0.27, yf * 0.27, zf * 0.27, ns.wrapping_add(63)) > if hoard { 0.55 } else { 0.62 } && (u >> 2) & 3 != 0 {
        return Some(B::FangBed);
    }
    let gland_lim = if hoard { 0.45 } else if tag == SAC { 0.52 } else { 0.68 };
    if (tag == STOMACH || tag == SAC || tag == TUBE || hoard) && noise(xf * 0.25, yf * 0.25, zf * 0.25, ns.wrapping_add(65)) > gland_lim && (u >> 4) & 3 != 0 {
        return Some(B::BlueGland);
    }
    let nerve = noise(xf * 0.3, yf * 0.3, zf * 0.3, ns.wrapping_add(67));
    if tag == BRAIN {
        if nerve <= 0.66 {
            return None;
        }
    } else if hoard {
        if nerve <= 0.7 {
            return None;
        }
    } else if exposed || nerve <= 0.88 {
        return None;
    }
    if (u >> 6) & 7 < 3 { Some(B::Ganglion) } else { None }
}

fn blob(g: &mut Grid, over: &mut [Option<B>], cx: f64, cy: f64, cz: f64, rad: f64, state: B, seed: i32) {
    let rr = (rad + 1.5).ceil() as i32;
    for x in -rr..=rr {
        for y in -rr..=rr {
            for z in -rr..=rr {
                let px = cx.floor() + x as f64 + 0.5;
                let py = cy.floor() + y as f64 + 0.5;
                let pz = cz.floor() + z as f64 + 0.5;
                let d = ((px - cx) * (px - cx) + (py - cy) * (py - cy) * 1.2 + (pz - cz) * (pz - cz)).sqrt();
                if d + noise(px * 0.4, py * 0.4, pz * 0.4, seed) * 0.9 > rad {
                    continue;
                }
                let idx = g.index(fl(px), fl(py), fl(pz));
                if idx >= 0 && g.kind[idx as usize] != SHELL {
                    if g.kind[idx as usize] == VOID {
                        g.kind[idx as usize] = WALL;
                    }
                    over[idx as usize] = Some(state);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn line(g: &Grid, over: &mut [Option<B>], x: f64, y: f64, z: f64, dx: f64, dy: f64, dz: f64, max: f64, state: B, thick: i32) {
    let l = (dx * dx + dy * dy + dz * dz).sqrt();
    let (dx, dy, dz) = (dx / l, dy / l, dz / l);
    let mut entered = false;
    let mut t = 0.0;
    while t < max {
        let ix = fl(x + dx * t);
        let iy = fl(y + dy * t);
        let iz = fl(z + dz * t);
        let idx = g.index(ix, iy, iz);
        if idx < 0 {
            return;
        }
        let k = g.kind[idx as usize];
        if k == AIR {
            entered = true;
        }
        if entered && k != AIR {
            return;
        }
        if k == SHELL {
            return;
        }
        for a in -thick..=thick {
            for b in -thick..=thick {
                let j = g.index(ix + a, iy, iz + b);
                if j >= 0 && g.kind[j as usize] == AIR && over[j as usize].is_none() {
                    over[j as usize] = Some(state);
                }
            }
        }
        t += 0.5;
    }
}

fn reach(g: &Grid, x: f64, y: f64, z: f64, dx: f64, dz: f64) -> f64 {
    let mut t = 0.0;
    while t < 200.0 {
        if !g.air(fl(x + dx * t), fl(y), fl(z + dz * t)) {
            return t;
        }
        t += 0.5;
    }
    0.0
}

fn ceiling_above(g: &Grid, x: f64, y: f64, z: f64) -> Option<[i32; 3]> {
    let (ix, iy, iz) = (fl(x), fl(y), fl(z));
    if !g.air(ix, iy, iz) {
        return None;
    }
    for k in 1..120 {
        if g.solid(ix, iy + k, iz) {
            return if g.kind(ix, iy + k, iz) == WALL { Some([ix, iy + k, iz]) } else { None };
        }
    }
    None
}

fn floor_below(g: &Grid, x: f64, y: f64, z: f64) -> f64 {
    let (ix, iy, iz) = (fl(x), fl(y), fl(z));
    for k in 0..120 {
        if g.solid(ix, iy - k, iz) {
            return (iy - k + 1) as f64;
        }
    }
    y
}

#[allow(clippy::too_many_arguments)]
fn hang(g: &Grid, over: &mut [Option<B>], r: &mut JRand, cx: f64, cy: f64, cz: f64, dx: f64, dz: f64, span: f64, headroom: i32, floor_min: f64) {
    let l1 = reach(g, cx, cy, cz, dx, dz);
    let l2 = reach(g, cx, cy, cz, -dx, -dz);
    if l1 < 3.0 || l2 < 3.0 {
        return;
    }
    let (Some(a), Some(b)) = (
        ceiling_above(g, cx + dx * l1 * span, cy, cz + dz * l1 * span),
        ceiling_above(g, cx - dx * l2 * span, cy, cz - dz * l2 * span),
    ) else {
        return;
    };
    let (ax, ay, az) = (a[0] as f64 + 0.5, a[1] as f64 + 0.5, a[2] as f64 + 0.5);
    let (bx, by, bz) = (b[0] as f64 + 0.5, b[1] as f64 + 0.5, b[2] as f64 + 0.5);
    let span3 = ((ax - bx) * (ax - bx) + (az - bz) * (az - bz)).sqrt();
    let floor = floor_min.max(floor_below(g, cx, cy, cz));
    let mut low = ay.min(by) - span3 * (0.28 + r.next_double() * 0.12);
    low = low.max(floor + headroom as f64);
    let mid = (ay + by) / 2.0;
    let depth = mid - low;
    if depth < 2.0 {
        return;
    }
    let steps = (span3 * 4.0 + depth * 8.0) as i32 + 8;
    let mut prev: Option<[i32; 3]> = None;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let x = ax + (bx - ax) * t;
        let z = az + (bz - az) * t;
        let y = ay + (by - ay) * t - 4.0 * depth * t * (1.0 - t);
        let ty = by - ay - 4.0 * depth * (1.0 - 2.0 * t);
        let th = (bx - ax).abs().max((bz - az).abs());
        let axis = if ty.abs() > th {
            Ax::Y
        } else if (bx - ax).abs() > (bz - az).abs() {
            Ax::X
        } else {
            Ax::Z
        };
        let at = [fl(x), fl(y), fl(z)];
        let mut c = prev.unwrap_or(at);
        loop {
            let idx = g.index(c[0], c[1], c[2]);
            if idx >= 0 && g.kind[idx as usize] == AIR && over[idx as usize].is_none() {
                over[idx as usize] = Some(B::Sinew(axis));
            }
            let k = if c[1] != at[1] {
                1
            } else if c[0] != at[0] {
                0
            } else if c[2] != at[2] {
                2
            } else {
                prev = Some(at);
                break;
            };
            c[k] += (at[k] - c[k]).signum();
        }
    }
    for end in [a, b] {
        for ox in -3..=3 {
            for oz in -3..=3 {
                let d = ((ox * ox + oz * oz) as f64).sqrt();
                for oy in 0..=2 {
                    let (x, y, z) = (end[0] + ox, end[1] + oy, end[2] + oz);
                    let idx = g.index(x, y, z);
                    if idx >= 0 && g.kind[idx as usize] == WALL && over[idx as usize].is_none() {
                        if d + oy as f64 * 0.8 < 1.6 {
                            over[idx as usize] = Some(B::Sinew(Ax::Y));
                        } else if d + oy as f64 * 0.6 < 3.1 && hash(x, y, z, 61) & 3 != 0 {
                            over[idx as usize] = Some(B::Tissue);
                        }
                    }
                }
            }
        }
    }
}

fn room_of(rooms: &[Ell], x: i32, y: i32, z: i32) -> usize {
    let mut best = 0;
    let mut d = 1.0e9;
    for (i, rm) in rooms.iter().enumerate() {
        let s = rm.sdf(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
        if s < d {
            d = s;
            best = i;
        }
    }
    best
}

fn pick(g: &Grid, plan: &mut Plan, candidates: &mut [usize], count: i32, r: &mut JRand, node: B) {
    r.shuffle(candidates);
    let mut made = 0;
    for &idx in candidates.iter() {
        if made >= count {
            break;
        }
        let p = g.world_of(idx);
        if !plan.has_node(p) {
            plan.add(p, node);
            plan.node(p);
            made += 1;
        }
    }
}

fn furnish(gn: &Gen, g: &mut Grid, plan: &mut Plan, r: &mut JRand, pt: &Parts, valves: &[Valve], rooms: &[Ell]) {
    let (cat, s, giant) = (pt.cat, pt.s, pt.giant);
    let (maw, ribs, stomach, vault) = (pt.maw, pt.ribs, pt.stomach, pt.vault);
    let n = g.kind.len();
    let mut over: Vec<Option<B>> = vec![None; n];
    let ns = r.next_long() as i32;
    let mut rib_cells: Vec<usize> = Vec::new();
    let n_ribs = 4.max((ribs.rx * 1.5 / if giant { 4.2 } else { 3.2 }).round() as i32);
    let thick = if giant { 2 } else { 1 };
    for k in 0..n_ribs {
        let x = ribs.cx - ribs.rx * 0.75 + k as f64 * (ribs.rx * 1.5 / (n_ribs - 1) as f64);
        let shrink = (1.0 - ((x - ribs.cx) / ribs.rx).powi(2)).max(0.2).sqrt();
        let steps = (PI * ribs.ry.max(ribs.rz) * shrink * 4.0) as i32;
        for layer in 0..thick {
            let mut py = i32::MIN;
            let mut pz = 0;
            for a in 0..=steps {
                let th = (-118.0 + 236.0 * a as f64 / steps as f64).to_radians();
                let y = ribs.cy + (ribs.ry * 0.9 * shrink - layer as f64) * th.cos();
                let z = ribs.cz + (ribs.rz * 0.9 * shrink - layer as f64) * th.sin();
                let (iy, iz) = (fl(y), fl(z));
                if iy != py || iz != pz {
                    let ax = if th.sin().abs() > 0.7 { Ax::Y } else { Ax::Z };
                    let end = a <= 2 || a >= steps - 2;
                    if py != i32::MIN && iy != py && iz != pz {
                        rib_at(g, &mut over, &mut rib_cells, fl(x), iy, pz, thick, ax, end);
                    }
                    rib_at(g, &mut over, &mut rib_cells, fl(x), iy, iz, thick, ax, end);
                    py = iy;
                    pz = iz;
                }
            }
        }
    }
    // Aneis de cartilagem na garganta.
    let (ta, tb) = (pt.throat_a, pt.throat_b);
    let (tx, ty, tz) = (tb[0] - ta[0], tb[1] - ta[1], tb[2] - ta[2]);
    let tl = (tx * tx + ty * ty + tz * tz).sqrt();
    let axis = [tx / tl, ty / tl, tz / tl];
    let side = norm(cross(axis, [0.0, 1.0, 0.0]));
    let up = norm(cross(side, axis));
    let mut d = 4.0;
    while d < tl - 2.0 {
        let cx = ta[0] + axis[0] * d;
        let cy = ta[1] + axis[1] * d;
        let cz = ta[2] + axis[2] * d;
        let rr = (2.7 + 0.6 * d / tl) * s * 0.92;
        let steps = (rr * 12.0) as i32;
        let mut prev: Option<[i32; 3]> = None;
        for a in 0..=steps {
            let th = (-140.0 + 280.0 * a as f64 / steps as f64).to_radians();
            let px = cx + (up[0] * th.cos() + side[0] * th.sin()) * rr;
            let py = cy + (up[1] * th.cos() + side[1] * th.sin()) * rr;
            let pz = cz + (up[2] * th.cos() + side[2] * th.sin()) * rr;
            let at = [fl(px), fl(py), fl(pz)];
            let ax = if th.cos().abs() > 0.7 { Ax::Z } else { Ax::Y };
            let mut c = prev.unwrap_or(at);
            loop {
                let idx = g.index(c[0], c[1], c[2]);
                if idx >= 0 {
                    let i = idx as usize;
                    if (g.kind[i] == AIR || g.kind[i] == WALL) && !matches!(over[i], Some(B::Rib(_)) | Some(B::Cartilage(_))) {
                        over[i] = Some(B::Cartilage(ax));
                        if a <= 1 || a >= steps - 1 {
                            root(g, &mut over, c[0], c[1], c[2], ax);
                        }
                    }
                }
                let k = if c[0] != at[0] {
                    0
                } else if c[1] != at[1] {
                    1
                } else if c[2] != at[2] {
                    2
                } else {
                    prev = Some(at);
                    break;
                };
                c[k] += (at[k] - c[k]).signum();
            }
        }
        d += 4.5;
    }
    if let Some(heart) = pt.heart {
        let hr = 3.0 * s;
        blob(g, &mut over, heart.cx, heart.cy - heart.ry * 0.15, heart.cz, hr, B::Heart, ns.wrapping_add(3));
        for _ in 0..4 {
            let a = r.next_double() * PI * 2.0;
            let b = (r.next_double() - 0.3) * 1.2;
            line(g, &mut over, heart.cx, heart.cy, heart.cz, a.cos() * b.cos(), b.sin(), a.sin() * b.cos(), heart.rx * 1.3, B::Heart, 1);
        }
        plan.heart = Some(g.world(fl(heart.cx), fl(heart.cy), fl(heart.cz)));
    }
    let bcy = vault.cy - vault.ry * 0.1;
    let br = 3.3 * s;
    blob(g, &mut over, vault.cx, bcy, vault.cz, br, B::Brain, ns.wrapping_add(5));
    for v in 0..6 {
        let a = v as f64 * PI / 3.0 + r.next_double() * 0.6;
        let b = 0.5 + r.next_double() * 0.8;
        line(g, &mut over, vault.cx, bcy, vault.cz, a.cos() * b.cos(), b.sin(), a.sin() * b.cos(), vault.rx * 1.4, B::Sinew(Ax::Y), 0);
    }
    let cores = (if cat >= 5 { 3 } else if cat >= 4 { 2 } else { 1 }) + if gn.rich > 1.8 { 1 } else { 0 };
    let mut core_list: Vec<P> = Vec::new();
    for c in 0..cores {
        let cx = fl(vault.cx) + if c == 1 { 1 } else if c == 2 { -1 } else { 0 };
        let cy = fl(bcy) + if c == 2 { 1 } else { 0 };
        let cz = fl(vault.cz) + if c == 1 { 1 } else { 0 };
        let idx = g.index(cx, cy, cz);
        if idx >= 0 {
            over[idx as usize] = Some(B::BrainCore);
            core_list.push(g.world(cx, cy, cz));
        }
    }
    plan.brain = Some(g.world(fl(vault.cx), fl(bcy), fl(vault.cz)));
    let acid_level = stomach.cy - stomach.ry * 0.72;
    for e in [Some(ribs), Some(stomach), pt.womb].into_iter().flatten() {
        let strands = 2 + cat / 2 + if giant { 2 } else { 0 };
        for _ in 0..strands {
            let a = r.next_double() * PI;
            let dx = a.cos();
            let dz = a.sin();
            let sx = e.cx + (r.next_double() - 0.5) * e.rx * 0.6;
            let sz = e.cz + (r.next_double() - 0.5) * e.rz * 0.5;
            let floor = if e.tag == STOMACH { acid_level + 1.0 } else { -1.0e9 };
            let span = 0.45 + r.next_double() * 0.35;
            hang(g, &mut over, r, sx, e.cy, sz, dx, dz, span, if giant { 9 } else { 5 }, floor);
        }
    }
    for v in valves {
        let mut cells: Vec<P> = Vec::new();
        let rad = (v.r + 2.0).ceil() as i32;
        for x in -rad..=rad {
            for y in -rad..=rad {
                for z in -rad..=rad {
                    let ix = fl(v.c[0]) + x;
                    let iy = fl(v.c[1]) + y;
                    let iz = fl(v.c[2]) + z;
                    let dx = ix as f64 + 0.5 - v.c[0];
                    let dy = iy as f64 + 0.5 - v.c[1];
                    let dz = iz as f64 + 0.5 - v.c[2];
                    let along = dx * v.axis[0] + dy * v.axis[1] + dz * v.axis[2];
                    if along.abs() > 0.55 {
                        continue;
                    }
                    let idx = g.index(ix, iy, iz);
                    if idx >= 0 && g.kind[idx as usize] == AIR {
                        over[idx as usize] = Some(B::Valve);
                        cells.push(g.world(ix, iy, iz));
                    }
                }
            }
        }
        if !cells.is_empty() {
            plan.valves.push(cells);
        }
    }

    let mut wall_faces: Vec<usize> = Vec::new();
    let mut sac_faces: Vec<usize> = Vec::new();
    let mut maw_edges: Vec<usize> = Vec::new();
    let mut floor_spots: Vec<usize> = Vec::new();
    let mut womb_floor: Vec<usize> = Vec::new();
    let mut room_floor: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut brain_faces: Vec<usize> = Vec::new();
    let mut spur_floor: Vec<usize> = Vec::new();
    let mut spur_ceiling: Vec<usize> = Vec::new();
    let mut shore: Vec<usize> = Vec::new();
    let mut mucus_spots: Vec<usize> = Vec::new();
    let exit_x = maw.cx - maw.rx * 0.6;
    let acid_y = stomach.cy - stomach.ry * 0.72;
    let womb = pt.womb;
    for i in 0..g.n[0] {
        let x = g.o[0] + i;
        for j in 0..g.n[1] {
            let y = g.o[1] + j;
            for k in 0..g.n[2] {
                let z = g.o[2] + k;
                let idx = ((i * g.n[1] + j) * g.n[2] + k) as usize;
                let kind = g.kind[idx];
                if kind == VOID {
                    continue;
                }
                let tag = g.tag[idx];
                if let Some(b) = over[idx] {
                    plan.add(g.world(x, y, z), b);
                } else if kind == SHELL {
                    plan.add(g.world(x, y, z), B::Carapace);
                } else if kind == WALL {
                    let open_above = g.air(x, y + 1, z);
                    let open_below = g.air(x, y - 1, z);
                    let open_side = g.air(x + 1, y, z) || g.air(x - 1, y, z) || g.air(x, y, z + 1) || g.air(x, y, z - 1);
                    let (xf, yf, zf) = (x as f64, y as f64, z as f64);
                    let mut b = B::Flesh;
                    if open_above || open_below || open_side {
                        let zone = noise(xf * 0.07, yf * 0.07, zf * 0.07, ns.wrapping_add(31));
                        let pick = (hash(x, y, z, ns.wrapping_add(47)) & 0xFFFF) as f64 / 65535.0;
                        let mut p_womb = 0.0;
                        let mut p_tissue;
                        if tag == NURSERY {
                            p_womb = 0.9;
                            p_tissue = 0.6;
                        } else if tag != WOMB && tag != HEART {
                            if tag != THROAT && tag != TUBE {
                                p_tissue = smooth(0.1, 0.45, zone);
                            } else {
                                p_tissue = smooth(-0.45, -0.05, zone);
                            }
                        } else {
                            p_womb = smooth(-0.65, -0.25, zone);
                            p_tissue = smooth(-0.95, -0.6, zone);
                        }
                        if let Some(w) = womb {
                            if tag != WOMB && tag != HEART && tag != NURSERY {
                                let nd = w.sdf(xf + 0.5, yf + 0.5, zf + 0.5) / w.rmin + 1.0;
                                p_womb = f64::max(p_womb, smooth(1.5, 1.05, nd) * 0.8);
                                p_tissue = f64::max(p_tissue, smooth(1.8, 1.2, nd) * 0.6);
                            }
                        }
                        b = if pick < p_womb {
                            B::Placenta
                        } else if pick < p_womb + (1.0 - p_womb) * p_tissue {
                            B::Tissue
                        } else {
                            B::Flesh
                        };
                        let vn = noise(xf * 0.17 + 5.0, yf * 0.17, zf * 0.17, ns.wrapping_add(11));
                        let vn2 = noise(xf * 0.09, yf * 0.09 + 3.0, zf * 0.09, ns.wrapping_add(37));
                        if vn.abs() < 0.045 || vn2.abs() < 0.022 {
                            b = B::Vein;
                        } else if open_above
                            && (tag == NURSERY || ((tag == STOMACH || tag == WOMB || tag == SAC) && noise(xf * 0.25, 0.0, zf * 0.25, ns.wrapping_add(13)) > -0.25))
                        {
                            b = B::Membrane;
                        } else if open_side
                            && (tag == RIBS || tag == TUBE)
                            && (yf * 0.9 + noise(xf * 0.1, yf * 0.1, zf * 0.1, ns.wrapping_add(17)) * 3.0).sin() > 0.92
                        {
                            b = B::Sinew(Ax::Y);
                        }
                        if open_side && !open_above {
                            if tag == SAC {
                                sac_faces.push(idx);
                            } else if tag == BRAIN {
                                brain_faces.push(idx);
                            } else if tag != MAW {
                                wall_faces.push(idx);
                            }
                        }
                    }
                    if (LIVER..=GANGLION).contains(&tag) && b != B::Vein {
                        let oh = hash(x, y, z, ns.wrapping_add(83));
                        b = match tag {
                            LIVER => B::Liver,
                            SPLEEN => B::Spleen,
                            LUNG => B::Lung,
                            GANGLION => {
                                if noise(xf * 0.3, yf * 0.3, zf * 0.3, ns.wrapping_add(67)) > 0.35 && oh & 3 != 0 {
                                    B::Ganglion
                                } else {
                                    B::Brain
                                }
                            }
                            _ => {
                                if open_above {
                                    B::Membrane
                                } else {
                                    B::Tissue
                                }
                            }
                        };
                        plan.add(g.world(x, y, z), b);
                    } else {
                        if matches!(b, B::Flesh | B::Tissue | B::Placenta) {
                            if let Some(o) = ore(x, y, z, tag, open_above || open_below || open_side, ns) {
                                b = o;
                            }
                        }
                        plan.add(g.world(x, y, z), b);
                    }
                } else if tag == MAW && x as f64 + 0.5 < exit_x {
                    plan.add(g.world(x, y, z), B::Exit);
                    plan.exits += 1;
                } else if tag == STOMACH && y as f64 + 0.5 < acid_y {
                    plan.add(g.world(x, y, z), B::Acid);
                } else {
                    let floor = g.solid(x, y - 1, z);
                    let ceiling = g.solid(x, y + 1, z);
                    if tag == RIBS || tag == THROAT {
                        if floor && g.air(x, y + 1, z) {
                            spur_floor.push(idx);
                        }
                        if ceiling && g.air(x, y - 1, z) {
                            spur_ceiling.push(idx);
                        }
                    }
                    if floor && ((tag == STOMACH && (y as f64) < acid_y + 3.0) || tag == SAC) {
                        shore.push(idx);
                    }
                    if (tag == NURSERY || tag == TUBE)
                        && !floor
                        && !ceiling
                        && (g.solid(x + 1, y, z) || g.solid(x - 1, y, z) || g.solid(x, y, z + 1) || g.solid(x, y, z - 1))
                    {
                        mucus_spots.push(idx);
                    }
                    if tag == MAW && (floor || ceiling) && (x as f64 + 0.5) < maw.cx + maw.rx * 0.2 {
                        maw_edges.push(idx);
                    }
                    if floor && g.air(x, y + 1, z) && g.air(x, y + 2, z) {
                        if tag == WOMB {
                            womb_floor.push(idx);
                        } else if (NURSERY..=HOARD).contains(&tag) {
                            room_floor.entry(room_of(rooms, x, y, z)).or_default().push(idx);
                        } else if tag != MAW {
                            floor_spots.push(idx);
                        }
                    }
                    if floor && tag != MAW && tag != NURSERY && tag != PANTRY && tag != WASTE && over[idx].is_none() {
                        let (xf, yf, zf) = (x as f64, y as f64, z as f64);
                        let pn = noise(xf * 0.15, yf * 0.05, zf * 0.15, ns.wrapping_add(41)) + 0.35 * noise(xf * 0.4, 0.0, zf * 0.4, ns.wrapping_add(43));
                        if pn > if tag == WOMB { 0.15 } else { 0.38 } {
                            plan.add(g.world(x, y, z), B::Ichor);
                            continue;
                        }
                        if tag != WOMB
                            && g.air(x, y + 1, z)
                            && noise(xf * 0.2, yf * 0.1, zf * 0.2, ns.wrapping_add(57)) > 0.15
                            && hash(x, y, z, ns.wrapping_add(59)) & 7 < 3
                        {
                            plan.add(g.world(x, y, z), B::Polyps);
                            continue;
                        }
                    }
                    let brood = tag == WOMB || tag == NURSERY;
                    if ceiling
                        && tag != MAW
                        && tag != POUCH
                        && tag != GANGLION
                        && ((hash(x, y, z, ns.wrapping_add(19)) & 1023) as f64)
                            < (if brood { 75.0 } else { 40.0 }) + 50.0 * noise(x as f64 * 0.12, 0.0, z as f64 * 0.12, ns.wrapping_add(53)).max(0.0)
                    {
                        let mut len = 1
                            + (hash(x, y, z, ns.wrapping_add(23)) & 3)
                            + if hash(x, y, z, ns.wrapping_add(29)) & 7 == 0 { 3 } else { 0 }
                            + if brood { 2 } else { 0 };
                        if giant {
                            len = len * 2 - 1;
                        }
                        let mut last = -1;
                        let mut dd = 0;
                        while dd < len && g.air(x, y - dd, z) && !g.solid(x, y - dd - 1, z) && !g.solid(x, y - dd - 2, z) {
                            let ci = g.index(x, y - dd, z) as usize;
                            if over[ci].is_some() || (tag == STOMACH && ((y - dd - 1) as f64) < acid_y) {
                                break;
                            }
                            over[ci] = Some(B::Cord);
                            plan.add(g.world(x, y - dd, z), B::Cord);
                            last = dd;
                            dd += 1;
                        }
                        if last >= 0 {
                            let ci = g.index(x, y - last, z) as usize;
                            over[ci] = Some(B::CordTip);
                            plan.add(g.world(x, y - last, z), B::CordTip);
                        }
                    }
                }
            }
        }
    }

    let marrow = gn.rich((4 + 2 * cat) as f64);
    let hide = gn.rich((6 + 2 * cat) as f64);
    let teeth = gn.rich((3 + cat) as f64);
    let sacs = gn.rich((2 + cat) as f64);
    r.shuffle(&mut rib_cells);
    let mut made = 0;
    for &idx in &rib_cells {
        if made >= marrow {
            break;
        }
        if let Some(B::Rib(a)) = over[idx] {
            over[idx] = Some(B::Marrow(a));
            let p = g.world_of(idx);
            plan.add(p, B::Marrow(a));
            plan.node(p);
            made += 1;
        }
    }
    pick(g, plan, &mut wall_faces, hide, r, B::Hide);
    let mut sac_spots = sac_faces.clone();
    if (sac_spots.len() as i32) < sacs {
        sac_spots.extend_from_slice(&wall_faces);
    }
    pick(g, plan, &mut sac_spots, sacs, r, B::BlueSac);
    r.shuffle(&mut maw_edges);
    let mut made = 0;
    for &idx in &maw_edges {
        if made >= teeth {
            break;
        }
        let p = g.world_of(idx);
        plan.add(p, B::Tooth);
        plan.node(p);
        made += 1;
    }
    for c in &core_list {
        plan.node(*c);
        plan.cores.push(*c);
    }
    let vents_n = gn.rich((4 + cat * 2 + if giant { 3 } else { 0 }) as f64);
    let mut vent_spots = floor_spots.clone();
    r.shuffle(&mut vent_spots);
    let mut vent_at: Vec<[i32; 3]> = Vec::new();
    for &idx in &vent_spots {
        if vent_at.len() as i32 >= vents_n {
            break;
        }
        let c = g.cell(idx);
        let below = g.index(c[0], c[1] - 1, c[2]);
        if below >= 0
            && g.kind[below as usize] == WALL
            && over[below as usize].is_none()
            && (g.tag[idx] != STOMACH || (c[1] as f64) >= acid_y + 1.0)
            && g.tag[idx] < LIVER
        {
            let apart = vent_at.iter().all(|o| (o[0] - c[0]).abs() + (o[2] - c[2]).abs() + (o[1] - c[1]).abs() >= if giant { 14 } else { 9 });
            let p = g.world(c[0], c[1] - 1, c[2]);
            if apart && !plan.has_node(p) {
                vent_at.push(c);
                plan.add(p, B::Vent);
                plan.vents.push(p);
                for d in [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [-1, -1]] {
                    let ax = c[0] + d[0];
                    let az = c[2] + d[1];
                    let ai = g.index(ax, c[1], az);
                    if ai >= 0
                        && g.kind[ai as usize] == AIR
                        && over[ai as usize].is_none()
                        && g.solid(ax, c[1] - 1, az)
                        && hash(ax, c[1], az, ns.wrapping_add(97)) & 3 != 0
                    {
                        over[ai as usize] = Some(B::Anemone);
                        plan.add(g.world(ax, c[1], az), B::Anemone);
                    }
                }
            }
        }
    }
    let egg = match womb {
        Some(w) if cat >= 4 => guardian(g, plan, &mut over, w, giant, ns),
        _ => None,
    };
    for (ri, rm) in rooms.iter().enumerate() {
        let fl_spots = room_floor.get(&ri).cloned().unwrap_or_default();
        if rm.tag == PANTRY {
            pantry(g, plan, &fl_spots, ns);
        } else if rm.tag == WASTE {
            waste(g, plan, &fl_spots, giant, ns);
        }
    }
    let lists = Lists { floor_spots: &floor_spots, brain_faces: &mut brain_faces, spur_floor: &spur_floor, spur_ceiling: &spur_ceiling, shore: &shore, mucus_spots: &mucus_spots };
    features(gn, g, plan, &mut over, r, ns, cat, s, giant, stomach, acid_y, lists);
    let mut nerve_spots = floor_spots.clone();
    nerve_spots.extend_from_slice(&womb_floor);
    let mut keys: Vec<&usize> = room_floor.keys().collect();
    keys.sort();
    for k in keys {
        nerve_spots.extend_from_slice(&room_floor[k]);
    }
    nerves(g, plan, &mut over, &nerve_spots, &womb_floor, egg, vault, giant, r);
    let mut spawn: Option<[i32; 3]> = None;
    let mut best = 1.0e9;
    for &idx in &maw_edges {
        let c = g.cell(idx);
        if g.solid(c[0], c[1] - 1, c[2]) && g.air(c[0], c[1] + 1, c[2]) {
            let d = (c[0] as f64 + 0.5 - (maw.cx - maw.rx * 0.15)).abs() + (c[2] as f64 + 0.5 - maw.cz).abs() * 0.7;
            if d < best {
                best = d;
                spawn = Some(c);
            }
        }
    }
    let spawn = spawn.unwrap_or([fl(maw.cx), fl(maw.cy - maw.ry * 0.5), fl(maw.cz)]);
    plan.spawn = g.world(spawn[0], spawn[1], spawn[2]);
    r.shuffle(&mut floor_spots);
    for &idx in floor_spots.iter().take(300) {
        plan.spots.push(g.world_of(idx));
    }
    plan.min = [g.anchor[0] + g.o[0], g.anchor[1] + g.o[1], g.anchor[2] + g.o[2]];
    plan.max = [g.anchor[0] + g.o[0] + g.n[0] - 1, g.anchor[1] + g.o[1] + g.n[1] - 1, g.anchor[2] + g.o[2] + g.n[2] - 1];
}

struct Lists<'a> {
    floor_spots: &'a [usize],
    brain_faces: &'a mut Vec<usize>,
    spur_floor: &'a [usize],
    spur_ceiling: &'a [usize],
    shore: &'a [usize],
    mucus_spots: &'a [usize],
}

/// O ninho do ovo guardiao na parede do utero (so categoria IV e V). Devolve o centro do ovo e a
/// frente dele, por onde os nervos chegam.
fn guardian(g: &Grid, plan: &mut Plan, over: &mut [Option<B>], womb: Ell, giant: bool, ns: i32) -> Option<[f64; 5]> {
    let sz = if giant { 3.0 } else { 1.0 };
    let len = 2.75 * sz;
    let hi = 2.1 * sz;
    let dep = 1.9 * sz;
    let fx = fl(womb.cx);
    let fz = fl(womb.cz);
    let mut floor_y = i32::MIN;
    let mut y = fl(womb.cy);
    while (y as f64) > womb.cy - womb.ry - 6.0 {
        if g.air(fx, y, fz) && g.solid(fx, y - 1, fz) {
            floor_y = y;
            break;
        }
        y -= 1;
    }
    if floor_y == i32::MIN {
        return None;
    }
    let dirs = [[0, 1], [0, -1], [1, 0], [-1, 0]];
    let mut best = -1.0e9;
    let mut pick: Option<[f64; 7]> = None;
    let nodes: HashSet<P> = plan.nodes.iter().copied().collect();
    for nn in dirs {
        let along_x = nn[0] == 0;
        let ex = if along_x { len } else { dep };
        let ez = if along_x { dep } else { len };
        let reach = if along_x { womb.rz } else { womb.rx };
        let side = if along_x { womb.rx } else { womb.rz };
        let mut off = -0.5;
        while off <= 0.5001 {
            let mut t = 0.35 * reach;
            while t <= reach * 1.25 {
                let mx = womb.cx + if along_x { off * side } else { nn[0] as f64 * t };
                let mz = womb.cz + if along_x { nn[1] as f64 * t } else { off * side };
                for yb in floor_y..=floor_y + (womb.ry * 0.6).ceil() as i32 {
                    let mut score = fit(g, &nodes, over, mx, yb, mz, ex, hi, ez, nn);
                    if score > -1.0e8 {
                        score -= off.abs() * 2.0 + (yb - floor_y) as f64 * 0.08;
                        if score > best {
                            best = score;
                            pick = Some([mx, yb as f64, mz, ex, ez, nn[0] as f64, nn[1] as f64]);
                        }
                    }
                }
                t += 1.0;
            }
            off += 0.08333333333333333;
        }
    }
    let pick = pick?;
    let (mx, mz, ex, ez) = (pick[0], pick[2], pick[3], pick[4]);
    let yb = pick[1] as i32;
    let (nx, nz) = (pick[5] as i32, pick[6] as i32);
    let pad = 0.7;
    let x0 = mx - ex / 2.0 - pad;
    let x1 = mx + ex / 2.0 + pad;
    let z0 = mz - ez / 2.0 - pad;
    let z1 = mz + ez / 2.0 + pad;
    let y1 = yb as f64 + hi + pad;
    for x in fl(x0)..=fl(x1) {
        for y in yb..=fl(y1) {
            for z in fl(z0)..=fl(z1) {
                let (xc, yc, zc) = (x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                if xc < x0 || xc > x1 || yc > y1 || zc < z0 || zc > z1 {
                    continue;
                }
                let i = g.index(x, y, z);
                if i >= 0 {
                    over[i as usize] = Some(B::Air);
                    plan.add(g.world(x, y, z), B::Air);
                }
            }
        }
    }
    let win = if giant { 2 } else { 1 };
    for x in fl(x0) - win..=fl(x1) + win {
        for y in yb - 1..=fl(y1) + win {
            for z in fl(z0) - win..=fl(z1) + win {
                let i = g.index(x, y, z);
                if i < 0 || g.kind[i as usize] != WALL || over[i as usize].is_some() {
                    continue;
                }
                let mut lining = false;
                let mut surface = false;
                for d in DIRS6 {
                    let j = g.index(x + d[0], y + d[1], z + d[2]);
                    if j >= 0 {
                        let j = j as usize;
                        if over[j] == Some(B::Air) {
                            lining = true;
                        } else if g.kind[j] == AIR && g.tag[j] == WOMB {
                            surface = true;
                        }
                    }
                }
                let w = win as f64;
                let edge = (x as f64) < x0 - w + 1.5 || (x as f64) > x1 + w - 1.5 || (y as f64) > y1 + w - 1.5 || (z as f64) < z0 - w + 1.5 || (z as f64) > z1 + w - 1.5;
                if lining || (surface && (!edge || hash(x, y, z, ns.wrapping_add(211)) & 1 == 0)) {
                    over[i as usize] = Some(B::Amnion);
                    plan.add(g.world(x, y, z), B::Amnion);
                }
            }
        }
    }
    let yaw = (nx as f64).atan2(-(nz as f64)).to_degrees();
    plan.guardian = Some([g.anchor[0] as f64 + mx, (g.anchor[1] + yb) as f64, g.anchor[2] as f64 + mz, yaw]);
    Some([mx, yb as f64 + hi * 0.5, mz, mx - nx as f64 * (ex / 2.0), mz - nz as f64 * (ez / 2.0)])
}

#[allow(clippy::too_many_arguments)]
fn fit(g: &Grid, nodes: &HashSet<P>, over: &[Option<B>], mx: f64, yb: i32, mz: f64, ex: f64, hi: f64, ez: f64, n: [i32; 2]) -> f64 {
    let x0 = fl(mx - ex / 2.0 + 0.5);
    let x1 = fl(mx + ex / 2.0 - 0.5);
    let z0 = fl(mz - ez / 2.0 + 0.5);
    let z1 = fl(mz + ez / 2.0 - 0.5);
    let y1 = yb + hi.ceil() as i32 - 1;
    let (mut wall, mut total) = (0, 0);
    for x in x0..=x1 {
        for y in yb..=y1 {
            for z in z0..=z1 {
                let i = g.index(x, y, z);
                if i < 0 || g.kind[i as usize] == SHELL || g.kind[i as usize] == VOID {
                    return -1.0e9;
                }
                let i = i as usize;
                total += 1;
                if g.kind[i] == AIR {
                    if g.tag[i] != WOMB {
                        return -1.0e9;
                    }
                } else {
                    wall += 1;
                }
                let free = matches!(over[i], None | Some(B::Cord) | Some(B::CordTip));
                if !free || nodes.contains(&g.world(x, y, z)) {
                    return -1.0e9;
                }
            }
        }
    }
    let share = wall as f64 / total.max(1) as f64;
    if share < 0.3 || share > 0.62 {
        return -1.0e9;
    }
    let (mut fronts, mut front_open, mut under, mut held) = (0, 0, 0, 0);
    let (a0, a1) = if n[0] == 0 { (x0, x1) } else { (z0, z1) };
    for a in a0..=a1 {
        let fxc = if n[0] == 0 { a } else if n[0] > 0 { x0 - 1 } else { x1 + 1 };
        let fzc = if n[0] == 0 { if n[1] > 0 { z0 - 1 } else { z1 + 1 } } else { a };
        for y in yb..=y1 {
            fronts += 1;
            if g.air(fxc, y, fzc) {
                front_open += 1;
            }
        }
        let bxc = if n[0] == 0 { a } else if n[0] > 0 { x0 } else { x1 };
        let bzc = if n[0] == 0 { if n[1] > 0 { z0 } else { z1 } } else { a };
        under += 1;
        if g.solid(bxc, yb - 1, bzc) {
            held += 1;
        }
    }
    if (front_open as f64) < fronts as f64 * 0.75 || (held as f64) < under as f64 * 0.6 {
        return -1.0e9;
    }
    -(share - 0.45).abs() * 10.0
}

fn apart(at: &[[i32; 3]], c: [i32; 3], gap: f64) -> bool {
    at.iter().all(|o| sq((o[0] - c[0]) as f64) + sq((o[1] - c[1]) as f64) * 2.0 + sq((o[2] - c[2]) as f64) >= gap * gap)
}

fn clear(g: &Grid, a: [f64; 3], b: [f64; 3]) -> bool {
    let d = (sq(b[0] - a[0]) + sq(b[1] - a[1]) + sq(b[2] - a[2])).sqrt();
    let steps = 1.max((d * 2.0).ceil() as i32);
    let mut blocked = 0;
    for k in 1..steps {
        let t = k as f64 / steps as f64;
        if g.solid(fl(a[0] + (b[0] - a[0]) * t), fl(a[1] + (b[1] - a[1]) * t), fl(a[2] + (b[2] - a[2]) * t)) {
            blocked += 1;
            if blocked > 2 {
                return false;
            }
        }
    }
    true
}

/// Os nervos no chao, ligados em rede ate o ovo (ou o cerebro): pisar num manda o sinal.
#[allow(clippy::too_many_arguments)]
fn nerves(g: &Grid, plan: &mut Plan, over: &mut [Option<B>], spots: &[usize], womb_floor: &[usize], egg: Option<[f64; 5]>, vault: Ell, giant: bool, r: &mut JRand) {
    let gap = if giant { 9.0 } else { 6.0 };
    let most = if giant { 220 } else { 140 };
    let mut at: Vec<[i32; 3]> = Vec::new();
    let free = |plan: &Plan, over: &[Option<B>], c: [i32; 3]| -> bool {
        let i = g.index(c[0], c[1], c[2]);
        let tg = g.tag(c[0], c[1], c[2]);
        if i >= 0 && over[i as usize].is_none() && tg != MAW && tg != LUNG && g.solid(c[0], c[1] - 1, c[2]) {
            plan.get(g.world(c[0], c[1] - 1, c[2])) != Some(B::Vent)
        } else {
            false
        }
    };
    if let Some(egg) = egg {
        let mut near = womb_floor.to_vec();
        r.shuffle(&mut near);
        let reach = if giant { 9.0 } else { 5.0 };
        for &idx in &near {
            if at.len() >= 3 {
                break;
            }
            let c = g.cell(idx);
            let d = (c[0] as f64 + 0.5 - egg[3]).hypot(c[2] as f64 + 0.5 - egg[4]);
            if d > 2.0 && d < reach && free(plan, over, c) && apart(&at, c, gap * 0.6) {
                at.push(c);
            }
        }
    }
    let mut all = spots.to_vec();
    r.shuffle(&mut all);
    for &idx in &all {
        if at.len() >= most {
            break;
        }
        let c = g.cell(idx);
        if free(plan, over, c) && apart(&at, c, gap) {
            at.push(c);
        }
    }
    let n = at.len();
    let mut links: Vec<Vec<usize>> = vec![Vec::new(); n];
    let link = gap * 2.4;
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (at[i], at[j]);
            let d = (sq((a[0] - b[0]) as f64) + sq((a[1] - b[1]) as f64) + sq((a[2] - b[2]) as f64)).sqrt();
            if d <= link
                && clear(
                    g,
                    [a[0] as f64 + 0.5, a[1] as f64 + 1.5, a[2] as f64 + 0.5],
                    [b[0] as f64 + 0.5, b[1] as f64 + 1.5, b[2] as f64 + 0.5],
                )
            {
                links[i].push(j);
                links[j].push(i);
            }
        }
    }
    let target = match egg {
        Some(e) => [e[0], e[1], e[2]],
        None => [vault.cx, vault.cy - vault.ry * 0.5, vault.cz],
    };
    let close = if giant { 15.0 } else { 9.0 };
    let mut hops = vec![-1i32; n];
    let mut next = vec![-1i32; n];
    let mut open: VecDeque<usize> = VecDeque::new();
    let mut nearest: Option<usize> = None;
    let mut nd = 1.0e18;
    for i in 0..n {
        let a = at[i];
        let d = (sq(a[0] as f64 + 0.5 - target[0]) + sq((a[1] + 1) as f64 - target[1]) + sq(a[2] as f64 + 0.5 - target[2])).sqrt();
        if d < nd {
            nd = d;
            nearest = Some(i);
        }
        if d < close && clear(g, [a[0] as f64 + 0.5, a[1] as f64 + 1.5, a[2] as f64 + 0.5], target) {
            hops[i] = 0;
            open.push_back(i);
        }
    }
    if open.is_empty() {
        if let Some(i) = nearest {
            hops[i] = 0;
            open.push_back(i);
        }
    }
    while let Some(i) = open.pop_front() {
        for &j in &links[i] {
            if hops[j] < 0 {
                hops[j] = hops[i] + 1;
                next[j] = i as i32;
                open.push_back(j);
            }
        }
    }
    for i in 0..n {
        let c = at[i];
        let p = g.world(c[0], c[1], c[2]);
        over[g.index(c[0], c[1], c[2]) as usize] = Some(B::Nerve);
        plan.add(p, B::Nerve);
        plan.nerves.push(p);
        plan.nerve_next.push(next[i]);
        plan.nerve_hops.push(hops[i]);
    }
}

fn pantry(g: &Grid, plan: &mut Plan, spots: &[usize], ns: i32) {
    for &idx in spots {
        let c = g.cell(idx);
        let n = noise(c[0] as f64 * 0.25, 0.0, c[2] as f64 * 0.25, ns.wrapping_add(85)) + 0.35;
        let h = (n * 3.2).floor() as i32;
        let mut k = 0;
        while k < h && g.air(c[0], c[1] + k, c[2]) && g.air(c[0], c[1] + k + 1, c[2]) {
            let r = hash(c[0], c[1] + k, c[2], ns.wrapping_add(81)) & 127;
            let mut b = if r < 64 {
                B::BoneBlock(Ax::Y)
            } else if r < 84 {
                B::DriedKelp
            } else if r < 100 {
                B::WeatheredCopper
            } else if r < 112 {
                B::ExposedCopper
            } else if r < 119 {
                B::IronBars
            } else if r < 125 {
                B::IronChain(Ax::Y)
            } else {
                B::RawIron
            };
            if matches!(b, B::BoneBlock(_)) {
                b = B::BoneBlock(if r & 1 == 0 {
                    Ax::X
                } else if r & 2 == 0 {
                    Ax::Z
                } else {
                    Ax::Y
                });
            }
            if matches!(b, B::IronBars | B::IronChain(_)) && k + 1 < h {
                b = B::BoneBlock(Ax::Y);
            }
            plan.add(g.world(c[0], c[1] + k, c[2]), b);
            k += 1;
        }
    }
}

fn waste(g: &Grid, plan: &mut Plan, spots: &[usize], giant: bool, ns: i32) {
    for &idx in spots {
        let c = g.cell(idx);
        let n = noise(c[0] as f64 * 0.22, 0.0, c[2] as f64 * 0.22, ns.wrapping_add(83)) + 0.25;
        let h = (n * if giant { 5.0 } else { 3.0 }).floor() as i32;
        let mut k = 0;
        while k < h && g.air(c[0], c[1] + k, c[2]) && g.air(c[0], c[1] + k + 1, c[2]) {
            plan.add(g.world(c[0], c[1] + k, c[2]), B::Dung);
            k += 1;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn features(gn: &Gen, g: &Grid, plan: &mut Plan, over: &mut [Option<B>], r: &mut JRand, ns: i32, cat: i32, s: f64, giant: bool, stomach: Ell, acid_y: f64, l: Lists<'_>) {
    whale(g, plan, over, stomach, acid_y, s, r, l.floor_spots, cat, gn);
    for &idx in l.shore {
        let c = g.cell(idx);
        if over[idx].is_some() {
            continue;
        }
        let h = hash(c[0], c[1], c[2], ns.wrapping_add(101)) & 1023;
        let (x, y, z) = (c[0] as f64, c[1] as f64, c[2] as f64);
        if noise(x * 0.18, y * 0.1, z * 0.18, ns.wrapping_add(103)) > 0.05 && h < 260 {
            over[idx] = Some(B::Anemone);
            plan.add(g.world_of(idx), B::Anemone);
        } else if noise(x * 0.2, y * 0.1, z * 0.2, ns.wrapping_add(107)) > 0.3 && h < 200 {
            over[idx] = Some(B::BlueCrystal);
            plan.add(g.world_of(idx), B::BlueCrystal);
        }
    }
    spurs(g, plan, over, l.spur_floor, false, giant, ns);
    spurs(g, plan, over, l.spur_ceiling, true, giant, ns);
    r.shuffle(l.brain_faces);
    let faces: &[usize] = l.brain_faces;
    let clusters = gn.rich((3 + cat) as f64);
    let mut made = 0;
    let mut i = 0;
    while i < faces.len() && made < clusters {
        let c = g.cell(faces[i]);
        if !plan.has_node(g.world(c[0], c[1], c[2])) {
            made += 1;
            let mut n = 0;
            let want = 6 + (hash(c[0], c[1], c[2], ns.wrapping_add(109)) & 3);
            let mut j = 0;
            while j < faces.len() && n < want {
                let o = g.cell(faces[j]);
                if (o[0] - c[0]).abs() <= 3 && (o[1] - c[1]).abs() <= 3 && (o[2] - c[2]).abs() <= 3 && !plan.has_node(g.world(o[0], o[1], o[2])) {
                    plan.add(g.world(o[0], o[1], o[2]), B::Eye);
                    n += 1;
                }
                j += 1;
            }
        }
        i += 1;
    }
    for &idx in l.mucus_spots {
        let c = g.cell(idx);
        let lim = if g.tag(c[0], c[1], c[2]) == NURSERY { 22 } else { 9 };
        if over[idx].is_none()
            && (hash(c[0], c[1], c[2], ns.wrapping_add(113)) & 1023) < lim
            && noise(c[0] as f64 * 0.15, c[1] as f64 * 0.15, c[2] as f64 * 0.15, ns.wrapping_add(117)) > 0.1
        {
            over[idx] = Some(B::Mucus);
            plan.add(g.world_of(idx), B::Mucus);
        }
    }
}

fn spurs(g: &Grid, plan: &mut Plan, over: &mut [Option<B>], spots: &[usize], hanging: bool, giant: bool, ns: i32) {
    for &idx in spots {
        let c = g.cell(idx);
        let h = hash(c[0], c[1], c[2], ns.wrapping_add(if hanging { 121 } else { 127 }));
        if h & 1023 >= 150 || noise(c[0] as f64 * 0.12, c[1] as f64 * 0.12, c[2] as f64 * 0.12, ns.wrapping_add(131)) < 0.28 {
            continue;
        }
        let len = 1 + ((h >> 10) & 1) + ((h >> 11) & 1) + giant as i32;
        let dir = if hanging { -1 } else { 1 };
        let mut built = 0;
        for d in 0..len {
            let y = c[1] + d * dir;
            let i = g.index(c[0], y, c[2]);
            if i < 0 || g.kind[i as usize] != AIR || over[i as usize].is_some() || !g.air(c[0], y + dir, c[2]) {
                break;
            }
            built += 1;
        }
        for d in 0..built {
            let y = c[1] + d * dir;
            let b = B::Spur { hanging, tip: d == built - 1 };
            over[g.index(c[0], y, c[2]) as usize] = Some(b);
            plan.add(g.world(c[0], y, c[2]), b);
        }
    }
}

fn bone(g: &Grid, plan: &mut Plan, over: &mut [Option<B>], x: i32, y: i32, z: i32, b: B) {
    let i = g.index(x, y, z);
    if i >= 0 && g.kind[i as usize] == AIR {
        over[i as usize] = Some(b);
        plan.add(g.world(x, y, z), b);
    }
}

fn wreck_block(g: &Grid, plan: &mut Plan, over: &mut [Option<B>], x: i32, y: i32, z: i32, b: Option<B>) {
    let Some(b) = b else { return };
    let mut yy = y + 1;
    while yy >= y - 2 {
        let i = g.index(x, yy, z);
        let below = g.index(x, yy - 1, z);
        if i >= 0 && g.kind[i as usize] == AIR && over[i as usize].is_none() && (g.solid(x, yy - 1, z) || (below >= 0 && over[below as usize].is_some())) {
            over[i as usize] = Some(b);
            plan.add(g.world(x, yy, z), b);
            return;
        }
        yy -= 1;
    }
}

/// O esqueleto de baleia no acido do estomago e o barco afundado com o bau.
#[allow(clippy::too_many_arguments)]
fn whale(g: &Grid, plan: &mut Plan, over: &mut [Option<B>], stomach: Ell, acid_y: f64, s: f64, r: &mut JRand, floor_spots: &[usize], cat: i32, gn: &Gen) {
    let len = stomach.rx * 1.1;
    let cz = stomach.cz + (r.next_double() - 0.5) * stomach.rz * 0.4;
    let x0 = stomach.cx - len / 2.0;
    let x1 = stomach.cx + len / 2.0;
    let sy = fl(acid_y + 1.2 * s);
    let sz = fl(cz);
    let along = B::BoneBlock(Ax::X);
    let up = B::BoneBlock(Ax::Y);
    let mut x = fl(x0);
    while (x as f64) <= x1 {
        bone(g, plan, over, x, sy, sz, along);
        x += 1;
    }
    let rib = 4.6 * s;
    let mut x = x0 + len * 0.14;
    while x < x1 - len * 0.24 {
        let rr = rib * (0.35 + 0.65 * (PI * ((x - x0) / len * 1.2).min(1.0)).sin());
        for side in [-1.0, 1.0] {
            let mut a: f64 = 0.1;
            while a <= 2.4504422698000385 {
                bone(g, plan, over, fl(x), fl(sy as f64 - rr * (1.0 - a.cos()) * 1.05), fl(cz + side * rr * a.sin()), up);
                a += 0.07;
            }
        }
        x += 2.5f64.max(1.7 * s);
    }
    let sk = 1.8 * s;
    for x in fl(x1 - sk)..=fl(x1 + sk) {
        for y in fl(sy as f64 - sk)..=fl(sy as f64 + sk) {
            for z in fl(cz - sk)..=fl(cz + sk) {
                let dx = (x as f64 + 0.5 - x1) / (sk * 1.3);
                let dy = (y as f64 + 0.5 - sy as f64) / (sk * 0.8);
                let dz = (z as f64 + 0.5 - cz) / sk;
                if dx * dx + dy * dy + dz * dz < 1.0 {
                    bone(g, plan, over, x, y, z, along);
                }
            }
        }
    }
    for side in [-1.0, 1.0] {
        let mut d = 0.0;
        while d < 2.4 * s {
            bone(g, plan, over, fl(x1 + sk + d), fl(sy as f64 - sk * 0.6 + d * 0.15), fl(cz + side * (sk * 0.7 - d * 0.18)), along);
            d += 0.5;
        }
    }
    let mut best: Option<usize> = None;
    let mut bd = 1.0e9;
    for &idx in floor_spots {
        let c = g.cell(idx);
        if g.tag(c[0], c[1], c[2]) == STOMACH && (c[1] as f64) >= acid_y + 0.5 && over[idx].is_none() {
            let d = (c[0] as f64 - x0).powi(2) + (c[2] as f64 - cz).powi(2) + (((c[1] - sy) * 2) as f64).powi(2);
            if d < bd {
                bd = d;
                best = Some(idx);
            }
        }
    }
    let Some(best) = best else { return };
    let w = g.cell(best);
    let facing = r.next_int(4) as u8;
    over[best] = Some(B::Chest(facing));
    plan.add(g.world(w[0], w[1], w[2]), B::Chest(facing));
    plan.chests.push(g.world(w[0], w[1], w[2]));
    let rich = gn.rich;
    plan.chest_tier = (if rich >= 1.8 { 2 } else if rich >= 1.25 { 1 } else { 0 }).max(if cat >= 5 { 2 } else if cat >= 4 { 1 } else { 0 });
    let keel = B::StrippedSpruce(Ax::X);
    for dx in -4..=4 {
        wreck_block(g, plan, over, w[0] + dx, w[1], w[2], if dx == 0 { None } else { Some(keel) });
        if dx.abs() <= 3 {
            for side in [-1, 1] {
                wreck_block(g, plan, over, w[0] + dx, w[1], w[2] + side, Some(if (dx + side) % 3 == 0 { B::SpruceSlab } else { B::SprucePlanks }));
                if dx % 2 == 0 {
                    wreck_block(g, plan, over, w[0] + dx, w[1], w[2] + side * 2, Some(B::SpruceFence));
                    if (dx + side * 3) % 4 != 0 {
                        wreck_block(g, plan, over, w[0] + dx, w[1] + 1, w[2] + side * 2, Some(B::SpruceFence));
                    }
                }
            }
        }
    }
    wreck_block(g, plan, over, w[0] + 5, w[1], w[2] + 1, Some(B::IronChain(Ax::X)));
    wreck_block(g, plan, over, w[0] + 6, w[1], w[2] + 1, Some(B::IronChain(Ax::X)));
}

fn floor_near(g: &Grid, e: Ell, tag: u8, n: usize, gap: i32) -> Vec<[i32; 3]> {
    let mut spots: Vec<[i32; 3]> = Vec::new();
    for x in fl(e.cx - e.rx)..=(e.cx + e.rx).ceil() as i32 {
        for y in fl(e.cy - e.ry - 2.0)..=(e.cy + e.ry).ceil() as i32 {
            for z in fl(e.cz - e.rz)..=(e.cz + e.rz).ceil() as i32 {
                if g.air(x, y, z) && g.tag(x, y, z) == tag && g.solid(x, y - 1, z) && g.air(x, y + 1, z) {
                    spots.push([x, y, z]);
                }
            }
        }
    }
    let key = |c: &[i32; 3]| sq(c[0] as f64 + 0.5 - e.cx) + sq(c[2] as f64 + 0.5 - e.cz);
    spots.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<[i32; 3]> = Vec::new();
    for c in spots {
        if out.len() >= n {
            break;
        }
        if out.iter().all(|o| (o[0] - c[0]).abs() + (o[2] - c[2]).abs() >= gap) {
            out.push(c);
        }
    }
    out
}

/// Perola na bolsa, implante precursor no ganglio e veios de liga precursora.
fn rare_finds(g: &Grid, plan: &mut Plan, r: &mut JRand, cat: i32, size: f64, organs: &[Option<Ell>; 5]) {
    if let Some(pouch) = organs[3] {
        let pearls = 1 + (r.next_double() < 0.3 * (size * size - 1.0)) as usize;
        for at in floor_near(g, pouch, POUCH, pearls, 3) {
            let p = g.world(at[0], at[1], at[2]);
            plan.add(p, B::Pearl);
            plan.rares.push(p);
            let mut crystals = 0;
            for d in [[2, 0], [-2, 1], [1, -2], [-1, 2], [2, 2]] {
                let cx = at[0] + d[0];
                let cz = at[2] + d[1];
                if crystals < 3 && g.air(cx, at[1], cz) && g.solid(cx, at[1] - 1, cz) {
                    plan.add(g.world(cx, at[1], cz), B::BlueCrystal);
                    crystals += 1;
                }
            }
        }
    }
    if let Some(gang) = organs[4] {
        if r.next_double() < (0.4 + 0.3 * (size - 1.0) + 0.08 * (cat - 4) as f64).clamp(0.15, 0.8) {
            for at in floor_near(g, gang, GANGLION, 1, 1) {
                let p = g.world(at[0], at[1], at[2]);
                plan.add(p, B::Implant);
                plan.rares.push(p);
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        if g.solid(at[0] + dx, at[1] - 1, at[2] + dz) {
                            plan.add(g.world(at[0] + dx, at[1] - 1, at[2] + dz), B::Vein);
                        }
                    }
                }
            }
        }
    }
    if r.next_double() < (0.25 + 0.3 * (size - 1.0) + 0.06 * (cat - 3) as f64).clamp(0.1, 0.7) {
        let mut centres: Vec<[i32; 3]> = Vec::new();
        for c in [plan.brain, plan.heart].into_iter().flatten() {
            centres.push([c[0] - g.anchor[0], c[1] - g.anchor[1], c[2] - g.anchor[2]]);
        }
        let veins = 2 + (size * size).round() as i32 + cat / 2;
        let mut v = 0;
        while v < veins && !centres.is_empty() {
            let c = centres[v as usize % centres.len()];
            let a = r.next_double() * PI * 2.0;
            let b = (r.next_double() - 0.4) * 1.4;
            let (dx, dy, dz) = (a.cos() * b.cos(), b.sin(), a.sin() * b.cos());
            let mut at: Option<[i32; 3]> = None;
            let mut t = 1.0;
            while t < 48.0 {
                let x = fl(c[0] as f64 + 0.5 + dx * t);
                let y = fl(c[1] as f64 + 0.5 + dy * t);
                let z = fl(c[2] as f64 + 0.5 + dz * t);
                let k = g.kind(x, y, z);
                if k == WALL {
                    at = Some([x, y, z]);
                    break;
                }
                if k == VOID || k == SHELL {
                    break;
                }
                t += 0.5;
            }
            if let Some(start) = at {
                let len = 3 + r.next_int(4);
                let mut made = 0;
                let mut p = start;
                let mut s = 0;
                while s < len * 3 && made < len {
                    let w = g.world(p[0], p[1], p[2]);
                    if g.kind(p[0], p[1], p[2]) == WALL && plan.get(w).is_some_and(|b| b.plain_tissue()) {
                        plan.add(w, B::PrecursorOre);
                        if made == 0 {
                            plan.rares.push(w);
                        }
                        made += 1;
                    }
                    let axis = r.next_int(3) as usize;
                    p[axis] += if r.next_bool() { 1 } else { -1 };
                    s += 1;
                }
            }
            v += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_do_java_bate_com_o_original() {
        // new Random(42): nextInt() = -1170105035, nextDouble() seguinte = 0.6832234717598454.
        let mut r = JRand::new(42);
        assert_eq!(r.next(32), -1170105035);
        let mut r = JRand::new(42);
        assert!((r.next_double() - 0.7275636800328681).abs() < 1e-15);
    }

    #[test]
    fn interior_completo_para_cada_categoria() {
        for cat in 1..=5 {
            let anchor = [cat * 512, 100, 0];
            let p = plan(anchor, cat, true, 0.0, 1234 + cat as i64);
            assert!(p.size() > 10_000, "cat {cat}: {} blocos", p.size());
            assert!(p.exits > 0, "cat {cat}: sem saida");
            assert!(!p.nodes.is_empty(), "cat {cat}: sem saque");
            assert!(!p.cores.is_empty(), "cat {cat}: sem nucleo do cerebro");
            assert!(p.brain.is_some());
            assert_eq!(p.heart.is_some(), cat >= 3);
            assert!(!p.chests.is_empty(), "cat {cat}: sem bau");
            assert!(!p.nerves.is_empty());
            assert!(p.min[1] >= 1 && p.max[1] <= 255, "cat {cat}: altura {:?}..{:?}", p.min, p.max);
            assert!(p.max[0] - anchor[0] < 500 && anchor[0] - p.min[0] < 40, "cat {cat}: cabe na celula: {:?}..{:?}", p.min, p.max);
            eprintln!("cat {cat}: {} blocos, {:?}..{:?}, saque {}, nervos {}", p.size(), p.min, p.max, p.nodes.len(), p.nerves.len());
            // A mesma semente da o mesmo interior.
            let q = plan(anchor, cat, true, 0.0, 1234 + cat as i64);
            assert_eq!((p.size(), p.nodes.clone(), p.spawn), (q.size(), q.nodes.clone(), q.spawn));
        }
    }
}
