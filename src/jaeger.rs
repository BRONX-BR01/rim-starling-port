//! Animacao dos Jaegers: port do `JaegerModel` do Rim original (andar, socos, armas, especiais,
//! montagem, desligar, morte). Mesmo esquema do `anim.rs`: poses em um `Skel`, copiadas no fim
//! para o `ModelPart`. Convencoes: +y para baixo, radianos, `lift` multiplicado por `detail`.

use crate::anim::{blow, draw_back, envelope, lerp, smooth, Pt, Skel, P};
use crate::rig::Rig;
use std::collections::HashMap;
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weapon {
    PlasmaCannon,
    MissileSalvo,
    Incinerator,
    ArcCannon,
    PlasmaRepeater,
    Harpoon,
}

impl Weapon {
    /// (duracao, tick de disparo, recarga rapida)
    pub fn timing(self) -> (i32, i32, i32) {
        match self {
            Weapon::PlasmaCannon => (34, 24, 8),
            Weapon::MissileSalvo => (34, 18, 8),
            Weapon::Incinerator => (56, 16, 16),
            Weapon::ArcCannon => (36, 26, 10),
            Weapon::PlasmaRepeater => (14, 10, 3),
            Weapon::Harpoon => (24, 14, 14),
        }
    }

    /// Preparo extra do modo gigante (`weaponBuildUp`): o braco arma antes de disparar.
    pub fn build_up(self) -> i32 {
        match self {
            Weapon::MissileSalvo => 14,
            Weapon::PlasmaRepeater | Weapon::Harpoon => 8,
            Weapon::ArcCannon => 12,
            Weapon::Incinerator => 10,
            Weapon::PlasmaCannon => 0,
        }
    }

    /// Tempo extra depois do disparo no modo gigante (`weaponLonger`).
    pub fn longer(self) -> i32 {
        match self {
            Weapon::MissileSalvo | Weapon::PlasmaRepeater => 4,
            Weapon::Incinerator => 10,
            Weapon::Harpoon => 30,
            _ => 0,
        }
    }
}

impl Weapon {
    /// Energia gasta por tiro (encadeado gasta 60%).
    pub fn energy(self) -> f32 {
        match self {
            Weapon::PlasmaCannon => 18.0,
            Weapon::MissileSalvo => 26.0,
            Weapon::Incinerator => 30.0,
            Weapon::ArcCannon => 26.0,
            Weapon::PlasmaRepeater => 5.0,
            Weapon::Harpoon => 20.0,
        }
    }
    /// Recarga (ticks) depois de esvaziar o pente.
    pub fn cooldown(self) -> i32 {
        match self {
            Weapon::PlasmaCannon => 220,
            Weapon::MissileSalvo => 240,
            Weapon::Incinerator => 200,
            Weapon::ArcCannon => 240,
            Weapon::PlasmaRepeater => 120,
            Weapon::Harpoon => 160,
        }
    }
}

impl Special {
    pub fn energy(self) -> f32 {
        match self {
            Special::ElbowRocket => 45.0,
            Special::StingBlades => 40.0,
            Special::Thundercloud => 50.0,
            Special::TeslaFist => 45.0,
            Special::IonCannon => 55.0,
            Special::ChainSword => 40.0,
            Special::DrillFist => 45.0,
        }
    }
    pub fn cooldown(self) -> i32 {
        match self {
            Special::ElbowRocket => 260,
            Special::StingBlades => 220,
            Special::Thundercloud => 280,
            Special::TeslaFist => 240,
            Special::IonCannon => 320,
            Special::ChainSword => 180,
            Special::DrillFist => 240,
        }
    }
}

/// Regeneracao de energia por tick de cada Jaeger.
pub fn energy_regen(name: &str) -> f32 {
    match name {
        "striker_eureka" => 0.85,
        "crimson_typhoon" => 0.82,
        "cherno_alpha" => 0.55,
        "gipsy_danger" => 0.72,
        _ => 0.7,
    }
}

/// Energia e recargas dos golpes fixos: vem de `config/rim.json` (secao `combat`).
pub fn slam_energy() -> f32 {
    crate::config::get().slam_energy
}
pub fn dash_energy() -> f32 {
    crate::config::get().dash_energy
}
/// Recargas ja em ticks reais (base x cooldown_scale x peso).
pub fn slam_cooldown() -> i32 {
    crate::config::cooldown(crate::config::get().slam_cooldown)
}
pub fn dash_cooldown() -> i32 {
    crate::config::cooldown(crate::config::get().dash_cooldown)
}
pub fn horn_cooldown() -> i32 {
    crate::config::cooldown(crate::config::get().horn_cooldown)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Special {
    ElbowRocket,
    StingBlades,
    Thundercloud,
    TeslaFist,
    IonCannon,
    ChainSword,
    DrillFist,
}

impl Special {
    /// (duracao, tick de impacto)
    pub fn timing(self) -> (i32, i32) {
        match self {
            Special::ElbowRocket => (44, 30),
            Special::StingBlades => (44, 20),
            Special::Thundercloud => (60, 22),
            Special::TeslaFist => (42, 28),
            Special::IonCannon => (56, 40),
            Special::ChainSword => (38, 24),
            Special::DrillFist => (46, 22),
        }
    }

    /// Preparo extra do modo gigante (`specialBuildUp`).
    pub fn build_up(self) -> i32 {
        match self {
            Special::DrillFist | Special::StingBlades => 12,
            Special::Thundercloud => 14,
            Special::TeslaFist | Special::IonCannon => 20,
            _ => 0,
        }
    }

    /// Tempo extra no fim (`specialLonger`).
    pub fn longer(self) -> i32 {
        match self {
            Special::StingBlades => 14,
            Special::TeslaFist | Special::Thundercloud => 6,
            Special::IonCannon => 8,
            Special::DrillFist => 10,
            _ => 0,
        }
    }

    /// Forca do especial no modo gigante (`specialPower`).
    pub fn power(self) -> f32 {
        match self {
            Special::Thundercloud | Special::StingBlades => 1.5,
            Special::TeslaFist | Special::IonCannon => 1.8,
            Special::DrillFist => 1.15,
            _ => 1.0,
        }
    }

    /// Multiplicador da recarga no modo gigante (`specialReload`).
    pub fn reload(self) -> f32 {
        match self {
            Special::DrillFist | Special::Thundercloud | Special::StingBlades => 1.6,
            Special::TeslaFist | Special::IonCannon => 1.7,
            _ => 1.0,
        }
    }

    /// (duracao, impacto) com o preparo e o tempo extra do modo gigante.
    pub fn giant_timing(self) -> (i32, i32) {
        let (d, i) = self.timing();
        (d + self.build_up() + self.longer(), i + self.build_up())
    }
}

#[derive(Clone, Copy)]
pub struct Personality {
    pub stride: f32,
    pub knee: f32,
    pub bob: f32,
    pub hip_yaw: f32,
    pub hip_roll: f32,
    pub lean: f32,
    pub torso_yaw: f32,
    pub torso_roll: f32,
    pub arm_swing: f32,
    pub guard: f32,
}

const fn pers(a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32, i: f32, j: f32) -> Personality {
    Personality { stride: a, knee: b, bob: c, hip_yaw: d, hip_roll: e, lean: f, torso_yaw: g, torso_roll: h, arm_swing: i, guard: j }
}

pub struct Variant {
    pub name: &'static str,
    pub weapon: Weapon,
    pub special: Special,
    pub alt: Option<Special>,
    pub emp_immune: bool,
    pub personality: Personality,
}

pub static VARIANTS: [Variant; 6] = [
    Variant { name: "gipsy_danger", weapon: Weapon::PlasmaCannon, special: Special::ElbowRocket, alt: Some(Special::ChainSword), emp_immune: true, personality: pers(0.52, 0.75, 1.7, 0.09, 0.065, 0.08, 0.12, 0.09, 0.32, 0.2) },
    Variant { name: "striker_eureka", weapon: Weapon::MissileSalvo, special: Special::StingBlades, alt: None, emp_immune: false, personality: pers(0.6, 0.8, 1.4, 0.06, 0.045, 0.1, 0.09, 0.06, 0.38, 0.3) },
    Variant { name: "crimson_typhoon", weapon: Weapon::PlasmaRepeater, special: Special::Thundercloud, alt: None, emp_immune: false, personality: pers(0.55, 0.92, 1.3, 0.07, 0.05, 0.1, 0.14, 0.07, 0.24, 0.55) },
    Variant { name: "cherno_alpha", weapon: Weapon::Incinerator, special: Special::TeslaFist, alt: None, emp_immune: true, personality: pers(0.42, 0.6, 2.6, 0.05, 0.11, 0.14, 0.08, 0.13, 0.2, 0.28) },
    Variant { name: "coyote_tango", weapon: Weapon::ArcCannon, special: Special::IonCannon, alt: None, emp_immune: true, personality: pers(0.5, 0.7, 1.5, 0.05, 0.04, 0.06, 0.07, 0.05, 0.28, 0.2) },
    Variant { name: "horizon_brave", weapon: Weapon::Harpoon, special: Special::DrillFist, alt: None, emp_immune: true, personality: pers(0.46, 0.7, 2.0, 0.07, 0.09, 0.17, 0.09, 0.1, 0.3, 0.3) },
];

impl Variant {
    pub fn weapon_clip(&self) -> i32 {
        match self.weapon {
            Weapon::PlasmaCannon => 3,
            Weapon::MissileSalvo => 2,
            Weapon::Incinerator => 1,
            Weapon::ArcCannon => 2,
            Weapon::PlasmaRepeater => 12,
            Weapon::Harpoon => 1,
        }
    }
}

pub fn variant(name: &str) -> &'static Variant {
    VARIANTS.iter().find(|v| v.name == name).unwrap_or(&VARIANTS[0])
}

pub fn variant_index(name: &str) -> usize {
    VARIANTS.iter().position(|v| v.name == name).unwrap_or(0)
}

// Acoes (ids do `JaegerAction` do original).
pub const NONE: i32 = 0;
pub const PUNCH_LEFT: i32 = 1;
pub const PUNCH_RIGHT: i32 = 2;
pub const UPPERCUT: i32 = 3;
pub const SLAM: i32 = 4;
pub const WEAPON: i32 = 5;
pub const SPECIAL: i32 = 6;
pub const DASH: i32 = 7;
pub const HORN: i32 = 8;
pub const STAGGER: i32 = 9;
pub const ASSEMBLE: i32 = 10;
pub const POWER_UP: i32 = 11;
pub const SPECIAL_ALT: i32 = 12;

/// (duracao, impacto, parado) das acoes fixas. Punch, uppercut, slam, dash, horn e o especial
/// generico vem de `config/rim.json`; `duration_scale` estica ou encurta todas elas.
pub fn base_timing(a: i32) -> (i32, i32, bool) {
    let c = crate::config::get();
    let (d, i, rooted) = match a {
        PUNCH_LEFT | PUNCH_RIGHT => (c.punch.0, c.punch.1, false),
        UPPERCUT => (c.uppercut.0, c.uppercut.1, true),
        SLAM => (c.slam.0, c.slam.1, true),
        WEAPON => (16, 7, false),
        SPECIAL | SPECIAL_ALT => (c.special.0, c.special.1, true),
        DASH => (c.dash.0, c.dash.1, false),
        HORN => (c.horn.0, c.horn.1, false),
        STAGGER => (18, 0, true),
        ASSEMBLE => (100, 0, true),
        POWER_UP => (40, 0, true),
        _ => (0, 0, false),
    };
    (d, i, rooted)
}

/// Aplica `duration_scale` (so as acoes de combate; montagem e ligar nao mudam).
fn scaled(a: i32, d: i32, i: i32) -> (i32, i32) {
    let s = crate::config::get().duration_scale;
    if (s - 1.0).abs() < 1e-4 || matches!(a, ASSEMBLE | POWER_UP | NONE) {
        return (d, i);
    }
    let dd = ((d as f32 * s).round() as i32).max(1);
    let ii = if i > 0 { ((i as f32 * s).round() as i32).clamp(1, dd) } else { 0 };
    (dd, ii)
}

pub fn special_for(v: &Variant, a: i32) -> Special {
    if a == SPECIAL_ALT {
        v.alt.unwrap_or(v.special)
    } else {
        v.special
    }
}

/// (duracao, impacto) de uma acao para essa variante. `refire` = flag 16 do original.
pub fn action_timing(v: &Variant, a: i32, refire: bool) -> (i32, i32) {
    let (d, i) = raw_timing(v, a, refire);
    scaled(a, d, i)
}

fn raw_timing(v: &Variant, a: i32, refire: bool) -> (i32, i32) {
    match a {
        WEAPON => {
            // `actionDuration`/`actionImpact` do original no modo gigante.
            let w = v.weapon;
            let (dur, fire, quick) = w.timing();
            let impact = if refire { quick } else { fire + w.build_up() };
            (impact + dur - fire + w.longer(), impact)
        }
        SPECIAL | SPECIAL_ALT => special_for(v, a).giant_timing(),
        _ => {
            let (d, i, _) = base_timing(a);
            (d, i)
        }
    }
}

/// O que o modelo le da entidade.
#[derive(Clone, Default)]
pub struct JState {
    pub id: u32,
    pub variant: usize,
    pub age: f32,
    pub tick_count: f32,
    pub limb_swing: f32,
    pub limb_amp: f32,
    pub run: f32,
    pub action: i32,
    pub action_t: f32,
    pub refire: bool,
    pub bracing: bool,
    pub emp: bool,
    pub powered: bool,
    pub wreck: bool,
    pub assembling: bool,
    pub dead: bool,
    pub death_time: f32,
    pub dodge: i32,
    /// graus
    pub head_yaw: f32,
    pub head_pitch: f32,
}

#[derive(Clone, Copy)]
struct Parts {
    hips: Pt,
    torso: Pt,
    head: Pt,
    r_arm: Pt,
    r_fore: Pt,
    r_fist: Pt,
    l_arm: Pt,
    l_fore: Pt,
    l_fist: Pt,
    r_leg: Pt,
    r_shin: Pt,
    r_foot: Pt,
    l_leg: Pt,
    l_shin: Pt,
    l_foot: Pt,
    extra_arm: Pt,
    extra_fore: Pt,
    turbine: Pt,
    r_pauldron: Pt,
    l_pauldron: Pt,
    fingers: [[Pt; 4]; 2],
    tips: [[Pt; 4]; 2],
    thumbs: [Pt; 2],
    r_toe: Pt,
    l_toe: Pt,
    flaps: [Pt; 4],
    louvers: [Pt; 8],
    plasma_barrel: Pt,
    chain_sword: Pt,
    sword: [Pt; 7],
    third_fist: Pt,
    third_fingers: [Pt; 4],
    third_tips: [Pt; 4],
    sting_plates: [Pt; 2],
    sting_blades: [Pt; 2],
    missile_doors: [Pt; 2],
    back_cannons: [Pt; 2],
    ion: [Pt; 2],
    launchers: [Pt; 2],
    drills: [Pt; 2],
    harpoon_head: Pt,
}

const SPRING: [[f32; 4]; 7] = [
    [0.7, 0.95, 0.07, 0.002],
    [1.0, 0.92, 0.12, -0.004],
    [1.0, 0.88, 0.22, 0.005],
    [1.0, 0.88, 0.22, 0.005],
    [1.6, 0.95, 0.12, 0.002],
    [1.6, 0.95, 0.12, 0.002],
    [0.9, 0.85, 0.3, 0.005],
];

pub struct JModel {
    pub s: Skel,
    p: Parts,
    pub detail: f32,
    telescoping: bool,
    sprung: [Pt; 7],
    chains: [Vec<Pt>; 7],
    motion: HashMap<u32, Vec<f32>>,
    dodge_way: i32,
    /// `GiantGipsyModel`: as poses gigantes (usadas quando ha passada do servidor).
    pub giant: crate::jgiant::GiantGipsy,
}

fn ss(x: f32) -> f32 {
    smooth(x)
}

fn recoil(t: f32, at: f32) -> f32 {
    let u = (t - at) / 3.0;
    if u <= 0.0 || u >= 1.0 {
        0.0
    } else {
        (u * PI).sin() * (1.0 - u) * 1.6
    }
}

fn plant_drop(u: f32) -> f32 {
    if u < 0.06 {
        ss(u / 0.06)
    } else {
        1.0 - ss((u - 0.06) / 0.34)
    }
}

fn plant_clack(u: f32) -> f32 {
    let x = u / 0.12;
    if x >= 1.0 {
        0.0
    } else {
        (x * PI).sin() * (1.0 - x) * 1.6
    }
}

fn servo_check(t: f32) -> f32 {
    let ph = t.rem_euclid(140.0);
    let k = if ph < 70.0 { ph } else { ph - 70.0 };
    let v = if k < 2.0 {
        k / 2.0
    } else if k < 9.0 {
        1.0
    } else if k < 14.0 {
        1.0 - ss((k - 9.0) / 5.0)
    } else {
        0.0
    };
    (if ph < 70.0 { 0.7 } else { -0.7 }) * v
}

impl JModel {
    pub fn new(rig: &'static Rig) -> JModel {
        let s = Skel::from_rig(rig);
        let g = |n: &str| s.get(n);
        let sides = ["right_", "left_"];
        let mut fingers = [[0; 4]; 2];
        let mut tips = [[0; 4]; 2];
        let mut thumbs = [0; 2];
        let mut flaps = [0; 4];
        let mut louvers = [0; 8];
        let mut sting_plates = [0; 2];
        let mut sting_blades = [0; 2];
        let mut missile_doors = [0; 2];
        let mut back_cannons = [0; 2];
        let mut ion = [0; 2];
        let mut launchers = [0; 2];
        let mut drills = [0; 2];
        for sd in 0..2 {
            for k in 0..4 {
                fingers[sd][k] = g(&format!("{}finger{}", sides[sd], k + 1));
                tips[sd][k] = g(&format!("{}finger{}_tip", sides[sd], k + 1));
            }
            thumbs[sd] = g(&format!("{}thumb", sides[sd]));
            flaps[sd * 2] = g(&format!("{}rocket_flap1", sides[sd]));
            flaps[sd * 2 + 1] = g(&format!("{}rocket_flap2", sides[sd]));
            for i in 0..4 {
                louvers[sd * 4 + i] = g(&format!("{}vent_louver{}", sides[sd], i + 1));
            }
            sting_plates[sd] = g(&format!("{}sting_plate", sides[sd]));
            sting_blades[sd] = g(&format!("{}sting_blade", sides[sd]));
            missile_doors[sd] = g(&format!("{}missile_door", sides[sd]));
            back_cannons[sd] = g(&format!("{}back_cannon", sides[sd]));
            ion[sd] = g(&format!("{}ion_emitter", sides[sd]));
            launchers[sd] = g(&format!("{}shoulder_launcher", sides[sd]));
            drills[sd] = g(&format!("{}drill", sides[sd]));
        }
        let mut third_fingers = [0; 4];
        let mut third_tips = [0; 4];
        for k in 0..4 {
            third_fingers[k] = g(&format!("third_finger{}", k + 1));
            third_tips[k] = g(&format!("third_finger{}_tip", k + 1));
        }
        let mut sword = [0; 7];
        for i in 0..6 {
            sword[i] = g(&format!("sword_seg{}", i + 1));
        }
        sword[6] = g("sword_point");
        let p = Parts {
            hips: g("hips"),
            torso: g("torso"),
            head: g("head"),
            r_arm: g("right_arm"),
            r_fore: g("right_forearm"),
            r_fist: g("right_fist"),
            l_arm: g("left_arm"),
            l_fore: g("left_forearm"),
            l_fist: g("left_fist"),
            r_leg: g("right_leg"),
            r_shin: g("right_shin"),
            r_foot: g("right_foot"),
            l_leg: g("left_leg"),
            l_shin: g("left_shin"),
            l_foot: g("left_foot"),
            extra_arm: g("third_arm"),
            extra_fore: g("third_forearm"),
            turbine: g("turbine"),
            r_pauldron: g("right_pauldron"),
            l_pauldron: g("left_pauldron"),
            fingers,
            tips,
            thumbs,
            r_toe: g("right_toe"),
            l_toe: g("left_toe"),
            flaps,
            louvers,
            plasma_barrel: g("plasma_barrel"),
            chain_sword: g("chain_sword"),
            sword,
            third_fist: g("third_fist"),
            third_fingers,
            third_tips,
            sting_plates,
            sting_blades,
            missile_doors,
            back_cannons,
            ion,
            launchers,
            drills,
            harpoon_head: g("harpoon_head"),
        };
        let telescoping = s.has("right_fist_ram");
        let sprung = [p.torso, p.head, p.r_fore, p.l_fore, p.r_fist, p.l_fist, p.extra_fore];
        let chains = [
            vec![p.hips],
            vec![p.hips, p.torso],
            vec![p.hips, p.torso, p.r_arm],
            vec![p.hips, p.torso, p.l_arm],
            vec![p.hips, p.torso, p.r_arm, p.r_fore],
            vec![p.hips, p.torso, p.l_arm, p.l_fore],
            vec![p.hips, p.torso, p.extra_arm],
        ];
        let giant = crate::jgiant::GiantGipsy::new(&s, rig.detail);
        JModel { s, p, detail: rig.detail, telescoping, sprung, chains, motion: HashMap::new(), dodge_way: 0, giant }
    }

    // ---- primitivas -------------------------------------------------------------------------

    fn rot(&mut self, p: Pt, x: f32, y: f32, z: f32) {
        let q = &mut self.s.cur[p];
        q.rx += x;
        q.ry += y;
        q.rz += z;
    }

    fn off(&mut self, p: Pt, x: f32, y: f32, z: f32) {
        let q = &mut self.s.cur[p];
        q.x += x;
        q.y += y;
        q.z += z;
    }

    fn lift(&mut self, p: Pt, x: f32, y: f32, z: f32) {
        let d = self.detail;
        self.off(p, x * d, y * d, z * d);
    }

    fn toward(&mut self, p: Pt, x: f32, w: f32) {
        let q = &mut self.s.cur[p];
        q.rx = lerp(q.rx, x, w);
    }

    /// Esconde a cabeca (visao em 1a pessoa do piloto, como o original).
    pub fn hide_head(&mut self) {
        let h = self.p.head;
        self.vis(h, false);
    }

    /// Esconde o braco esquerdo arrancado (o original so arranca o esquerdo).
    pub fn hide_left_arm(&mut self) {
        let (a, f, h) = (self.p.l_arm, self.p.l_fore, self.p.l_fist);
        self.vis(a, false);
        self.vis(f, false);
        self.vis(h, false);
    }

    fn vis(&mut self, p: Pt, v: bool) {
        self.s.cur[p].visible = v;
    }

    fn impact_kick(&mut self, kick: f32, strength: f32) {
        if kick <= 0.0 {
            return;
        }
        let (h, rp, lp, rf, lf) = (self.p.head, self.p.r_pauldron, self.p.l_pauldron, self.p.r_fist, self.p.l_fist);
        self.rot(h, 0.08 * kick * strength, 0.0, 0.0);
        self.rot(rp, 0.0, 0.0, -0.09 * kick * strength);
        self.rot(lp, 0.0, 0.0, 0.09 * kick * strength);
        self.rot(rf, 0.1 * kick * strength, 0.0, 0.0);
        self.rot(lf, 0.1 * kick * strength, 0.0, 0.0);
    }

    fn stride(&mut self, leg: Pt, shin: Pt, foot: Pt, toe: Pt, u: f32, reach: f32, stance: f32, knee: f32, amp: f32) -> f32 {
        let mut dangle = 0.0;
        let mut push = 0.0;
        let ang;
        let bend;
        if u < stance {
            let k = u / stance;
            ang = -reach + 2.0 * reach * k;
            let give = if u < 0.06 { ss(u / 0.06) } else { 1.0 - ss((u - 0.06) / 0.3) };
            bend = 0.04 + 0.1 * give;
            push = ss((k - 0.82) / 0.18);
        } else {
            let s = (u - stance) / (1.0 - stance);
            ang = reach - 2.0 * reach * s * s;
            bend = 0.04 + knee * (s * PI).sin();
            dangle = 0.3 * (s * PI).sin();
        }
        self.rot(leg, ang * amp, 0.0, 0.0);
        self.rot(shin, bend * amp, 0.0, 0.0);
        self.rot(foot, (-(ang + bend) * (1.0 - dangle) + push * 0.3) * amp, 0.0, 0.0);
        self.rot(toe, -push * 0.3 * amp, 0.0, 0.0);
        ang * amp
    }

    // ---- dedos, bocas de fogo, pernas -------------------------------------------------------

    fn curl_digits(&mut self, digits: &[Pt], tips: &[Pt], curl: f32, mirror: f32) {
        for k in 0..digits.len() {
            let c = if curl > 0.0 { curl } else { curl * 0.7 };
            let spread = if curl < 0.0 { -curl * (k as f32 - 1.5) * 0.12 * mirror } else { 0.0 };
            self.rot(digits[k], c * 0.9, spread, 0.0);
            self.rot(tips[k], c * 0.8, 0.0, 0.0);
        }
    }

    fn hand(&mut self, side: usize, curl: f32) {
        let mirror = if side == 0 { 1.0 } else { -1.0 };
        let f = self.p.fingers[side];
        let t = self.p.tips[side];
        self.curl_digits(&f, &t, curl, mirror);
        let th = self.p.thumbs[side];
        self.rot(th, curl * 0.4, 0.0, curl * 0.5 * mirror);
    }

    fn hands(&mut self, right: f32, left: f32) {
        let right = right.min(1.0);
        let left = left.min(1.0);
        self.hand(0, right);
        self.hand(1, left);
        let (f, t) = (self.p.third_fingers, self.p.third_tips);
        self.curl_digits(&f, &t, right, 1.0);
    }

    fn saws(&mut self, spin: f32, t: f32) {
        for s in 0..2 {
            for k in 0..4 {
                let (f, tp) = (self.p.fingers[s][k], self.p.tips[s][k]);
                self.rot(f, -2.0 * spin, 0.0, 0.0);
                self.rot(tp, -0.45 * spin, 0.0, 0.0);
            }
        }
        for k in 0..4 {
            let (f, tp) = (self.p.third_fingers[k], self.p.third_tips[k]);
            self.rot(f, -2.0 * spin, 0.0, 0.0);
            self.rot(tp, -0.45 * spin, 0.0, 0.0);
        }
        let a = t * 1.7 * spin;
        let (rf, lf, tf) = (self.p.r_fist, self.p.l_fist, self.p.third_fist);
        self.rot(rf, 0.0, a, 0.0);
        self.rot(lf, 0.0, -a, 0.0);
        self.rot(tf, 0.0, a * 1.1, 0.0);
    }

    fn vents(&mut self, open: f32) {
        for i in 0..8 {
            let l = self.p.louvers[i];
            self.rot(l, open * (0.85 + (i % 4) as f32 * 0.05), 0.0, 0.0);
        }
    }

    fn rocket(&mut self, right: bool, open: f32) {
        let i = if right { 0 } else { 2 };
        let (a, b) = (self.p.flaps[i], self.p.flaps[i + 1]);
        self.rot(a, 1.25 * open, 0.0, 0.0);
        self.rot(b, -1.25 * open, 0.0, 0.0);
    }

    fn slump(&mut self, k: f32) {
        if k <= 0.0 {
            return;
        }
        let p = &self.p;
        let (h, t, ra, la, rf, lf) = (p.head, p.torso, p.r_arm, p.l_arm, p.r_fore, p.l_fore);
        self.rot(h, 0.55 * k, 0.0, 0.0);
        self.rot(t, 0.16 * k, 0.0, 0.0);
        self.rot(ra, -0.12 * k, 0.0, 0.05 * k);
        self.rot(la, -0.12 * k, 0.0, -0.05 * k);
        self.rot(rf, -0.3 * k, 0.0, 0.0);
        self.rot(lf, -0.3 * k, 0.0, 0.0);
        self.crouch(0.25 * k);
    }

    fn crouch(&mut self, k: f32) {
        let p = &self.p;
        let (hips, rl, ll, rs, ls, rf, lf) = (p.hips, p.r_leg, p.l_leg, p.r_shin, p.l_shin, p.r_foot, p.l_foot);
        self.lift(hips, 0.0, 4.0 * k, 0.0);
        self.rot(rl, -0.55 * k, 0.0, 0.0);
        self.rot(ll, -0.55 * k, 0.0, 0.0);
        self.rot(rs, 1.0 * k, 0.0, 0.0);
        self.rot(ls, 1.0 * k, 0.0, 0.0);
        self.rot(rf, -0.45 * k, 0.0, 0.0);
        self.rot(lf, -0.45 * k, 0.0, 0.0);
    }

    fn step_in(&mut self, right_front: bool, k: f32) {
        if k <= 0.0 {
            return;
        }
        let p = &self.p;
        let (fl, fs, ff, bl, bs, bf) = if right_front {
            (p.r_leg, p.r_shin, p.r_foot, p.l_leg, p.l_shin, p.l_foot)
        } else {
            (p.l_leg, p.l_shin, p.l_foot, p.r_leg, p.r_shin, p.r_foot)
        };
        let hips = p.hips;
        self.rot(fl, -0.3 * k, 0.0, 0.0);
        self.rot(fs, 0.22 * k, 0.0, 0.0);
        self.rot(ff, 0.08 * k, 0.0, 0.0);
        self.rot(bl, 0.22 * k, 0.0, 0.0);
        self.rot(bs, 0.05 * k, 0.0, 0.0);
        self.rot(bf, -0.27 * k, 0.0, 0.0);
        self.lift(hips, 0.0, 1.2 * k, 0.0);
    }

    // ---- suavizacao por entidade ------------------------------------------------------------

    fn state_vec(&mut self, id: u32) -> &mut Vec<f32> {
        let n = self.sprung.len();
        self.motion.entry(id).or_insert_with(|| vec![0.0; n * 4 + 8])
    }

    fn eased(&mut self, id: u32, slot: usize, target: f32, up: f32, down: f32, age: f32) -> f32 {
        let n = self.sprung.len();
        let s = self.state_vec(id);
        let i = n * 4 + 4 + slot * 2;
        let dt = age - s[i + 1];
        s[i + 1] = age;
        if !(0.0..=8.0).contains(&dt) {
            s[i] = target;
            return target;
        }
        let step = (if target > s[i] { up } else { down }) * dt;
        s[i] += (target - s[i]).clamp(-step, step);
        s[i]
    }

    fn follow_through(&mut self, id: u32, age: f32) {
        let n = self.sprung.len();
        let hips_y = self.s.cur[self.p.hips].y;
        let sums: Vec<(f32, f32, f32, f32)> = (0..n)
            .map(|i| {
                let (mut px, mut pz) = (0.0, 0.0);
                for &c in &self.chains[i] {
                    px += self.s.cur[c].rx;
                    pz += self.s.cur[c].rz;
                }
                let part = self.s.cur[self.sprung[i]];
                (px, pz, part.rx, part.rz)
            })
            .collect();
        let s = self.state_vec(id);
        let dt = age - s[n * 4];
        let reset = s[n * 4 + 3] == 0.0 || dt < 0.0 || dt > 8.0;
        s[n * 4] = age;
        s[n * 4 + 3] = 1.0;
        let vy = if reset || dt <= 0.0 { 0.0 } else { (hips_y - s[n * 4 + 1]) / dt };
        let jolt = if reset { 0.0 } else { vy - s[n * 4 + 2] };
        s[n * 4 + 1] = hips_y;
        s[n * 4 + 2] = vy;
        let mut out = vec![(0.0f32, 0.0f32); n];
        for i in 0..n {
            let (px, pz, rx, rz) = sums[i];
            let k = SPRING[i];
            let o = i * 4;
            let tx = px + rx;
            let tz = pz + rz;
            if reset {
                s[o] = tx;
                s[o + 1] = 0.0;
                s[o + 2] = tz;
                s[o + 3] = 0.0;
            } else if dt > 0.0 {
                s[o + 1] += jolt * k[3];
                let mut left = dt;
                while left > 0.0 {
                    let h = left.min(0.25);
                    s[o + 1] += (-k[0] * k[0] * (s[o] - tx) - 2.0 * k[1] * k[0] * s[o + 1]) * h;
                    s[o] += s[o + 1] * h;
                    s[o + 3] += (-k[0] * k[0] * (s[o + 2] - tz) - 2.0 * k[1] * k[0] * s[o + 3]) * h;
                    s[o + 2] += s[o + 3] * h;
                    left -= 0.25;
                }
                if (s[o] - tx).abs() > k[2] {
                    s[o] = tx + k[2].copysign(s[o] - tx);
                    s[o + 1] *= 0.5;
                }
                if (s[o + 2] - tz).abs() > k[2] {
                    s[o + 2] = tz + k[2].copysign(s[o + 2] - tz);
                    s[o + 3] *= 0.5;
                }
            }
            out[i] = (s[o] - px, s[o + 2] - pz);
        }
        for i in 0..n {
            let p = self.sprung[i];
            self.s.cur[p].rx = out[i].0;
            self.s.cur[p].rz = out[i].1;
        }
    }

    // ---- quadro -----------------------------------------------------------------------------

    pub fn animate(&mut self, e: &JState) {
        self.animate_with(e, None);
    }

    /// `animate` do `JaegerModel` com os ganchos do `GiantGipsyModel` quando `g` existe.
    pub fn animate_with(&mut self, e: &JState, mut g: Option<&mut crate::jgiant::JGiantIn>) {
        self.dodge_way = e.dodge;
        self.s.reset();
        let nil = self.s.nil;
        self.s.cur[nil] = self.s.rest[nil];
        let v = &VARIANTS[e.variant.min(VARIANTS.len() - 1)];
        let amp = e.limb_amp.clamp(0.0, 1.0);
        let t = e.action_t;
        let p = &self.p;
        self.vis(p.chain_sword, false);
        let hh = self.p.harpoon_head;
        self.vis(hh, true);

        if e.assembling || e.action == ASSEMBLE {
            let k = (t / 100.0).clamp(0.0, 1.0);
            let (lf, rf, ls, rs, ll, rl, hips, torso) = (self.p.l_foot, self.p.r_foot, self.p.l_shin, self.p.r_shin, self.p.l_leg, self.p.r_leg, self.p.hips, self.p.torso);
            let (la, ra, lfo, rfo, lfi, rfi, head) = (self.p.l_arm, self.p.r_arm, self.p.l_fore, self.p.r_fore, self.p.l_fist, self.p.r_fist, self.p.head);
            self.vis(lf, k > 0.04);
            self.vis(rf, k > 0.04);
            self.vis(ls, k > 0.14);
            self.vis(rs, k > 0.14);
            self.vis(ll, k > 0.24);
            self.vis(rl, k > 0.24);
            self.vis(hips, k > 0.32);
            self.vis(torso, k > 0.44);
            self.vis(la, k > 0.58);
            self.vis(ra, k > 0.58);
            self.vis(lfo, k > 0.66);
            self.vis(rfo, k > 0.66);
            self.vis(lfi, k > 0.74);
            self.vis(rfi, k > 0.74);
            self.vis(head, k > 0.86);
            self.slump(1.0);
            self.hands(-0.3, -0.3);
            if let Some(j) = g.as_deref() {
                let unit = self.giant.unit(j.g.model_scale);
                self.giant.assembling(&mut self.s.cur, k, unit);
            }
            return;
        }
        self.show_all();
        if e.dead {
            let dt = e.death_time.min(124.0);
            self.death(dt);
            self.extra_follow();
            if let Some(j) = g.as_deref() {
                self.giant.dying(&mut self.s.cur, dt, j.pace);
            }
            return;
        }
        match g.as_deref_mut() {
            Some(j) => {
                self.giant.capture(&self.s.cur);
                self.giant.walk_and_stand(&mut self.s.cur, j, e.head_pitch, e.head_yaw);
                self.giant.systems(&mut self.s.cur, j, e.action, t);
            }
            None => {
                self.walk_and_stand(e, v, amp);
                self.systems(e, v, t);
            }
        }
        let brace = ss(self.eased(e.id, 0, if e.bracing { 1.0 } else { 0.0 }, 0.25, 0.12, e.age));
        if brace > 0.0 {
            let p = &self.p;
            let (ra, rf, la, lf, tor, hd, rl, ll, rfo, lfo) = (p.r_arm, p.r_fore, p.l_arm, p.l_fore, p.torso, p.head, p.r_leg, p.l_leg, p.r_foot, p.l_foot);
            self.rot(ra, -1.3 * brace, -0.5 * brace, 0.0);
            self.rot(rf, -1.3 * brace, 0.0, 0.0);
            self.rot(la, -1.3 * brace, 0.5 * brace, 0.0);
            self.rot(lf, -1.3 * brace, 0.0, 0.0);
            self.rot(tor, 0.2 * brace, 0.0, 0.0);
            self.rot(hd, 0.12 * brace, 0.0, 0.0);
            self.crouch(0.42 * brace);
            self.rot(rl, 0.18 * brace, 0.0, -0.06 * brace);
            self.rot(ll, -0.12 * brace, 0.0, 0.06 * brace);
            self.rot(rfo, -0.18 * brace, 0.0, 0.0);
            self.rot(lfo, 0.12 * brace, 0.0, 0.0);
            self.hands(0.5 * brace, 0.5 * brace);
        }
        let (duration, impact) = action_timing(v, e.action, e.refire);
        let aim = e.head_pitch.to_radians();
        let giant_done = match g.as_deref_mut() {
            Some(j) => self.giant.play_action(&mut self.s.cur, j, v, e.action, t, impact, duration, aim, e.dodge),
            None => false,
        };
        if !giant_done {
            self.play_action(v, e.action, t, impact, duration, aim);
        }
        self.extra_follow();
        self.follow_through(e.id, e.age);
        if let Some(j) = g.as_deref_mut() {
            self.giant.finish_pose(&mut self.s.cur, j);
        }
        if self.motion.len() > 64 {
            self.motion.clear();
        }
    }

    /// Terceiro braco (Crimson Typhoon) acompanha o direito.
    fn extra_follow(&mut self) {
        let (ea, ef, ra, rf) = (self.p.extra_arm, self.p.extra_fore, self.p.r_arm, self.p.r_fore);
        let rax = self.s.cur[ra].rx;
        let rfx = self.s.cur[rf].rx;
        self.rot(ea, rax * 0.8 - 0.2, 0.0, 0.25);
        self.rot(ef, rfx * 0.8, 0.0, 0.0);
    }

    fn show_all(&mut self) {
        let p = &self.p;
        for q in [p.l_shin, p.r_shin, p.l_foot, p.r_foot, p.torso, p.hips, p.l_leg, p.r_leg, p.l_fore, p.r_fore, p.l_arm, p.r_arm, p.l_fist, p.r_fist, p.head] {
            self.s.cur[q].visible = true;
        }
    }

    fn systems(&mut self, e: &JState, v: &Variant, t: f32) {
        let p = &self.p;
        let (head, torso, ra, la, rf, lf) = (p.head, p.torso, p.r_arm, p.l_arm, p.r_fore, p.l_fore);
        if e.action == POWER_UP {
            let pod = ss((t - 6.0) / 4.0);
            let arms = ss((t - 12.0) / 6.0);
            let body = ss((t - 18.0) / 10.0);
            self.rot(head, 0.55 * (1.0 - pod), 0.0, 0.0);
            self.rot(torso, 0.16 * (1.0 - body), 0.0, 0.0);
            self.rot(ra, -0.12 * (1.0 - arms), 0.0, 0.05 * (1.0 - arms));
            self.rot(la, -0.12 * (1.0 - arms), 0.0, -0.05 * (1.0 - arms));
            self.rot(rf, -0.3 * (1.0 - arms), 0.0, 0.0);
            self.rot(lf, -0.3 * (1.0 - arms), 0.0, 0.0);
            self.crouch(0.25 * (1.0 - body));
            self.hands(-0.35 * (1.0 - arms), -0.35 * (1.0 - arms));
            self.impact_kick(recoil(t, 10.0), 0.8);
            self.impact_kick(recoil(t, 18.0), 0.8);
            self.impact_kick(recoil(t, 28.0), 1.2);
            self.vents(envelope(t, 2.0, 6.0, 26.0, 36.0));
        } else if !e.powered {
            self.slump(1.0);
            self.hands(-0.35, -0.35);
        } else if e.emp && !v.emp_immune {
            self.slump(0.6);
            let spasm = servo_check(e.age * 3.1 + e.id as f32);
            self.rot(torso, 0.0, 0.0, spasm * 0.03);
            self.rot(head, spasm * 0.08, 0.0, 0.0);
            self.rot(rf, spasm.max(0.0) * 0.25, 0.0, 0.0);
        }
    }

    fn walk_and_stand(&mut self, e: &JState, v: &Variant, amp: f32) {
        let ps = v.personality;
        let run = e.run;
        let w = e.limb_swing * 0.25;
        let cycle = w / (PI * 2.0);
        let ul = cycle - cycle.floor();
        let ur = if ul < 0.5 { ul + 0.5 } else { ul - 0.5 };
        let reach = ps.stride + 0.3 * run;
        let stance = 0.6 - 0.18 * run;
        let knee = ps.knee * 0.9 + 0.5 * run;
        let p = &self.p;
        let (ll, ls, lf, lt, rl, rs, rf, rt) = (p.l_leg, p.l_shin, p.l_foot, p.l_toe, p.r_leg, p.r_shin, p.r_foot, p.r_toe);
        let (hips, torso, head, ra, la, rfo, lfo) = (p.hips, p.torso, p.head, p.r_arm, p.l_arm, p.r_fore, p.l_fore);
        let (rpa, lpa, turbine) = (p.r_pauldron, p.l_pauldron, p.turbine);
        let ang_l = self.stride(ll, ls, lf, lt, ul, reach, stance, knee, amp);
        let ang_r = self.stride(rl, rs, rf, rt, ur, reach, stance, knee, amp);
        let drop = plant_drop(ul).max(plant_drop(ur)) * amp;
        let clack = plant_clack(ul).max(plant_clack(ur)) * amp;
        self.lift(hips, 0.0, drop * ps.bob, 0.0);
        self.rot(torso, drop * 0.015, 0.0, 0.0);
        self.rot(rpa, 0.0, 0.0, -clack * 0.05);
        self.rot(lpa, 0.0, 0.0, clack * 0.05);
        let sway = (PI * 2.0 * (ul - stance / 2.0)).cos() * amp;
        self.lift(hips, sway * ps.hip_roll * 14.0, 0.0, 0.0);
        self.rot(hips, 0.0, 0.0, -sway * ps.hip_roll);
        self.rot(ll, 0.0, 0.0, sway * ps.hip_roll);
        self.rot(rl, 0.0, 0.0, sway * ps.hip_roll);
        self.rot(torso, 0.0, 0.0, sway * ps.torso_roll * 0.7);
        let lead = if reach > 0.0 { (ang_r - ang_l) / (2.0 * reach) } else { 0.0 };
        self.rot(hips, 0.0, lead * ps.hip_yaw, 0.0);
        self.rot(torso, ps.lean * amp, -lead * ps.torso_yaw, 0.0);
        self.rot(head, -ps.lean * 0.7 * amp, -lead * (ps.hip_yaw - ps.torso_yaw) * 0.9, sway * (ps.hip_roll - ps.torso_roll * 0.7) * 0.9);
        let cos = w.cos();
        self.rot(ra, -cos * ps.arm_swing * amp, 0.0, 0.0);
        self.rot(la, cos * ps.arm_swing * amp, 0.0, 0.0);
        self.rot(rfo, (-ps.guard - (-(w - 0.6).cos()).max(0.0) * 0.22) * amp, 0.0, 0.0);
        self.rot(lfo, (-ps.guard - (w - 0.6).cos().max(0.0) * 0.22) * amp, 0.0, 0.0);
        if run > 0.0 {
            self.rot(torso, 0.24 * run, 0.0, 0.0);
            self.rot(head, -0.2 * run, 0.0, 0.0);
            self.rot(ra, -cos * 0.45 * run * amp - 0.15 * run, 0.0, 0.08 * run);
            self.rot(la, cos * 0.45 * run * amp - 0.15 * run, 0.0, -0.08 * run);
            self.rot(rfo, -0.9 * run, 0.0, 0.0);
            self.rot(lfo, -0.9 * run, 0.0, 0.0);
            self.hands(0.8 * run, 0.8 * run);
        }
        let rest = 1.0 - amp;
        let shift = (e.age * 0.021).sin() * rest;
        self.rot(hips, 0.0, 0.0, shift * 0.025);
        self.rot(rl, 0.0, 0.0, -shift * 0.025);
        self.rot(ll, 0.0, 0.0, -shift * 0.025);
        self.rot(torso, ps.lean * 0.5 * rest, 0.0, -shift * 0.035);
        self.rot(head, -ps.lean * 0.4 * rest, 0.0, 0.0);
        self.rot(ra, 0.0, 0.0, 0.07);
        self.rot(la, 0.0, 0.0, -0.07);
        self.rot(rfo, -ps.guard * 0.6 * rest, 0.0, 0.0);
        self.rot(lfo, -ps.guard * 0.6 * rest, 0.0, 0.0);
        self.rot(head, e.head_pitch.to_radians() * 0.55, e.head_yaw.to_radians() * 0.75, 0.0);
        let check = servo_check(e.age + (e.id.wrapping_mul(37) % 100000) as f32) * rest;
        self.hands(check.max(0.0), (-check).max(0.0));
        self.vents(0.1 * (0.5 + 0.5 * (e.age * 0.04).sin()) * rest);
        if e.powered {
            self.rot(turbine, 0.0, 0.0, e.age * 0.35);
        }
    }

    fn play_action(&mut self, v: &Variant, a: i32, t: f32, impact: i32, duration: i32, aim: f32) {
        match a {
            PUNCH_RIGHT => self.punch(t, impact, duration, true, aim),
            PUNCH_LEFT => self.punch(t, impact, duration, false, aim),
            UPPERCUT => self.uppercut(t, impact, duration),
            SLAM => self.slam(t, impact, duration),
            WEAPON => self.weapon(v.weapon, t, impact, duration, aim),
            SPECIAL | SPECIAL_ALT => self.special(special_for(v, a), t, impact, duration, aim),
            DASH => self.dash(t, duration, self.dodge_way),
            HORN => self.horn(t, impact, duration),
            STAGGER => self.stagger(t, duration),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Acoes
// ---------------------------------------------------------------------------------------------

impl JModel {
    fn punch(&mut self, t: f32, impact: i32, duration: i32, right: bool, aim: f32) {
        let p = self.p;
        let impact = impact as f32;
        let duration = duration as f32;
        let (arm, fore, other, other_fore) = if right { (p.r_arm, p.r_fore, p.l_arm, p.l_fore) } else { (p.l_arm, p.l_fore, p.r_arm, p.r_fore) };
        let side = if right { 1.0 } else { -1.0 };
        let release = impact - 4.0;
        let pull = draw_back(t, release, impact);
        let drive = blow(t, release, impact, duration, 0.06);
        let core = blow(t + 2.0, release, impact, duration, 0.08);
        let legs = blow(t + 3.0, release, impact, duration, 0.0);
        self.crouch(pull * 0.25);
        self.rot(p.torso, -pull * 0.06 + core * 0.14, side * (pull * 0.42 - core * 0.55), 0.0);
        self.rot(p.hips, 0.0, side * (pull * 0.12 - core * 0.18), 0.0);
        self.rot(arm, pull * 0.65 + drive * (-1.6 + aim * 0.8), -side * drive * 0.2, side * pull * 0.12);
        self.rot(fore, -pull * 1.5 - drive * 0.06, 0.0, 0.0);
        self.rot(if right { p.r_pauldron } else { p.l_pauldron }, 0.0, 0.0, -side * pull * 0.08);
        self.rot(other, -pull * 0.55 + core * 0.45, 0.0, 0.0);
        self.rot(other_fore, -pull * 1.4 - core * 1.3, 0.0, 0.0);
        self.step_in(!right, legs);
        self.rot(p.head, 0.0, side * (core * 0.58 - pull * 0.43), 0.0);
        let clench = pull.max(drive).min(1.0);
        if right {
            self.hands(clench, 0.6 * clench);
        } else {
            self.hands(0.6 * clench, clench);
        }
        let kick = recoil(t, impact);
        self.impact_kick(kick, 1.0);
        self.vents(kick * 0.5);
        if self.telescoping {
            let fist = if right { p.r_fist } else { p.l_fist };
            self.lift(fist, 0.0, drive.min(1.0) * 7.0, 0.0);
        }
    }

    fn uppercut(&mut self, t: f32, impact: i32, duration: i32) {
        let p = self.p;
        let impact = impact as f32;
        let duration = duration as f32;
        let release = impact - 4.0;
        let pull = draw_back(t, release, impact);
        let legs = blow(t + 3.0, release, impact, duration, 0.0);
        let core = blow(t + 2.0, release, impact, duration, 0.06);
        let strike = blow(t, release, impact, duration, 0.05);
        self.crouch(pull * 0.65);
        self.lift(p.hips, 0.0, -legs.min(1.0) * 2.0, 0.0);
        self.rot(p.torso, pull * 0.25 - core * 0.3, pull * 0.4 - core * 0.38, 0.0);
        self.rot(p.hips, 0.0, pull * 0.12 - core * 0.15, 0.0);
        self.rot(p.r_arm, pull * 0.7 - strike * 2.65, 0.0, pull * 0.1);
        self.rot(p.r_fore, -pull * 1.9 - strike * 0.55, 0.0, 0.0);
        self.rot(p.l_arm, -pull * 0.5 + core * 0.5, 0.0, -core * 0.2);
        self.rot(p.l_fore, -pull * 1.3 - core * 0.6, 0.0, 0.0);
        self.rot(p.head, -core * 0.15, -pull * 0.3 + core * 0.3, 0.0);
        self.step_in(false, legs * 0.6);
        self.hands(pull.max(strike), 0.6);
        let kick = recoil(t, impact);
        self.impact_kick(kick, 1.2);
        self.vents(kick.max(strike.min(1.0) * 0.6));
        if self.telescoping {
            self.lift(p.r_fist, 0.0, strike.min(1.0) * 6.0, 0.0);
        }
    }

    fn slam(&mut self, t: f32, impact: i32, duration: i32) {
        let p = self.p;
        let impact_f = impact as f32;
        let release = impact_f - 6.0;
        let raise = draw_back(t, release, impact_f);
        let raise_l = if t < release { raise.min(ss((t - 4.0) / 10.0)) } else { raise };
        let down = blow(t, release, impact_f, duration as f32, 0.08);
        self.rot(p.r_arm, raise * -2.9 + down * -0.95, 0.0, raise * -0.15);
        self.rot(p.l_arm, raise_l * -2.9 + down * -0.95, 0.0, raise_l * 0.15);
        self.rot(p.r_fore, raise * -0.35, 0.0, 0.0);
        self.rot(p.l_fore, raise_l * -0.35, 0.0, 0.0);
        self.rot(p.torso, raise * -0.28 + down * 0.62, 0.0, 0.0);
        self.rot(p.head, raise * -0.15 + down * -0.35, 0.0, 0.0);
        self.crouch(down * 1.05);
        let lock = raise.max(down).min(1.0);
        self.hands(lock, lock);
        self.impact_kick(recoil(t, 10.0), 0.5);
        self.impact_kick(recoil(t, 14.0), 0.5);
        self.impact_kick(recoil(t, impact_f), 1.8);
        let open = if t >= impact_f { envelope(t, impact_f, impact_f + 2.0, impact_f + 10.0, impact_f + 18.0) } else { 0.0 };
        self.vents(open);
    }

    fn weapon(&mut self, w: Weapon, t: f32, fire: i32, duration: i32, aim_pitch: f32) {
        let p = self.p;
        let firef = fire as f32;
        let dur = duration as f32;
        let aim = envelope(t, 0.0, 3.0f32.max(9.0f32.min(firef * 0.7)), dur - 6.0, dur);
        let kick = recoil(t, firef);
        match w {
            Weapon::PlasmaCannon => {
                let fold = ss((t - 2.0) / 3.0) * aim;
                let barrel = ss((t - 4.0) / 3.0) * aim;
                self.rot(p.r_arm, aim * (-1.57 + aim_pitch) - kick * 0.25, aim * 0.12, 0.0);
                self.rot(p.r_fore, aim * 0.05, 0.0, 0.0);
                self.rot(p.l_arm, aim * (-1.2 + aim_pitch * 0.8), aim * 0.55, 0.0);
                self.rot(p.l_fore, aim * -0.9, 0.0, 0.0);
                self.rot(p.torso, -kick * 0.1, aim * -0.22, 0.0);
                self.rot(p.head, 0.0, aim * 0.2, 0.0);
                self.crouch(aim * 0.18 + kick * 0.15);
                self.step_in(false, aim * 0.5);
                self.hand(0, fold);
                self.rot(p.r_fist, fold * 1.45, 0.0, 0.0);
                self.lift(p.r_fist, 0.0, -fold * 1.5, fold * 2.0);
                self.off(p.plasma_barrel, 0.0, barrel * 15.0 - kick * 3.0, 0.0);
                self.impact_kick(recoil(t, 7.0) * aim, 0.5);
                self.impact_kick(kick, 1.0);
                self.vents(kick.max(ss((t - 4.0) / (firef - 4.0).max(1.0)) * 0.5 * aim));
            }
            Weapon::PlasmaRepeater => {
                let open = ss((t - 2.0) / 2.0) * aim;
                self.rot(p.r_arm, aim * (-1.57 + aim_pitch) - kick * 0.2, aim * 0.12, 0.0);
                self.rot(p.l_arm, aim * (-1.57 + aim_pitch) - kick * 0.15, aim * -0.12, 0.0);
                self.rot(p.torso, -kick * 0.06, 0.0, 0.0);
                self.crouch(aim * 0.15);
                self.step_in(true, aim * 0.4);
                self.hands(-1.3 * open, -1.3 * open);
                self.impact_kick(recoil(t, 4.0) * aim, 0.4);
                self.impact_kick(kick, 0.6);
            }
            Weapon::ArcCannon => {
                let swing = ss((t - 1.0) / 7.0) * aim;
                for c in p.back_cannons {
                    self.rot(c, swing * (2.3 + aim_pitch * 0.5), 0.0, 0.0);
                }
                self.rot(p.back_cannons[0], -kick * 0.3, 0.0, 0.0);
                self.rot(p.back_cannons[1], -kick * 0.12, 0.0, 0.0);
                self.rot(p.torso, aim * 0.12 - kick * 0.12, 0.0, 0.0);
                self.rot(p.head, aim * -0.1, 0.0, 0.0);
                self.crouch(aim * 0.3 + kick * 0.2);
                self.step_in(false, aim * 0.6);
                self.hands(aim * 0.7, aim * 0.7);
                self.impact_kick(recoil(t, 8.0) * aim, 0.7);
                self.impact_kick(kick, 1.2);
            }
            Weapon::MissileSalvo => {
                let doors = ss((t - 3.0) / 3.0) * aim;
                self.rot(p.missile_doors[0], 0.0, 1.35 * doors, 0.0);
                self.rot(p.missile_doors[1], 0.0, -1.35 * doors, 0.0);
                self.rot(p.torso, aim * -0.15 - kick * 0.06, 0.0, 0.0);
                self.rot(p.head, aim * 0.1, 0.0, 0.0);
                self.rot(p.r_arm, aim * 0.35, 0.0, aim * 0.4);
                self.rot(p.l_arm, aim * 0.35, 0.0, aim * -0.4);
                self.rot(p.r_fore, aim * -0.5, 0.0, 0.0);
                self.rot(p.l_fore, aim * -0.5, 0.0, 0.0);
                self.crouch(aim * 0.2 + kick * 0.1);
                self.step_in(false, aim * 0.5);
                self.hands(aim * 0.8, aim * 0.8);
                self.impact_kick(recoil(t, 6.0) * aim, 0.6);
                self.impact_kick(kick, 0.9);
            }
            Weapon::Harpoon => {
                self.rot(p.torso, -kick * 0.1, aim * 0.22, 0.0);
                self.rot(p.r_arm, aim * -0.45, 0.0, aim * 0.3);
                self.rot(p.l_arm, aim * -0.3, 0.0, aim * -0.2);
                self.rot(p.head, aim * aim_pitch * 0.4, aim * -0.15, 0.0);
                self.rot(p.launchers[0], aim * aim_pitch * 0.6 - kick * 0.3, 0.0, 0.0);
                self.crouch(aim * 0.25 + kick * 0.2);
                self.step_in(false, aim * 0.6);
                self.impact_kick(kick, 1.3);
                self.vis(p.harpoon_head, t < firef || t >= dur - 3.0);
            }
            Weapon::Incinerator => {
                let burn = if t >= firef { aim } else { 0.0 };
                self.rot(p.torso, aim * 0.2, 0.0, 0.0);
                self.rot(p.head, aim * (0.12 + aim_pitch * 0.5), 0.0, 0.0);
                self.crouch(aim * 0.35);
                self.step_in(false, aim * 0.7);
                self.rot(p.r_arm, aim * -0.4, 0.0, aim * 0.35);
                self.rot(p.l_arm, aim * -0.4, 0.0, aim * -0.35);
                self.rot(p.r_fore, aim * -0.8, 0.0, 0.0);
                self.rot(p.l_fore, aim * -0.8, 0.0, 0.0);
                self.hands(aim, aim);
                let spun = if t < 20.0 { t * t * 0.02 } else { 8.0 + (t - 20.0) * 0.9 };
                self.rot(p.turbine, 0.0, 0.0, spun * aim);
                let rumble = (t * 5.1).sin() * 0.006 * burn;
                self.rot(p.torso, rumble, 0.0, rumble);
                self.impact_kick(kick, 1.0);
                self.vents(aim);
            }
        }
    }

    fn special(&mut self, sp: Special, t: f32, impact: i32, duration: i32, aim_pitch: f32) {
        let p = self.p;
        let impf = impact as f32;
        let dur = duration as f32;
        match sp {
            Special::ElbowRocket => {
                let wind_end = impf - 5.0;
                let pull = draw_back(t, wind_end, impf);
                let thrust = blow(t, wind_end, impf, dur, 0.12);
                let core = blow(t + 2.0, wind_end, impf, dur, 0.1);
                self.crouch(pull * 0.3);
                self.rot(p.r_arm, pull * 0.95 + thrust * (-1.65 + aim_pitch * 0.8), -thrust * 0.15, pull * 0.25);
                self.rot(p.r_fore, pull * -1.85, 0.0, 0.0);
                self.rot(p.torso, -pull * 0.12 + core * 0.32, pull * 0.55 - core * 0.6, 0.0);
                self.rot(p.hips, 0.0, pull * 0.15 - core * 0.18, 0.0);
                self.rot(p.l_arm, -pull * 0.5 + core * 0.6, 0.0, -core * 0.2);
                self.rot(p.l_fore, -pull * 1.3 - core * 0.5, 0.0, 0.0);
                self.rot(p.head, 0.0, core * 0.55 - pull * 0.5, 0.0);
                self.step_in(false, core.min(1.0));
                self.hands(pull.max(thrust), 0.6);
                let ignite = wind_end - 1.0;
                let open = if t >= ignite { envelope(t, ignite, ignite + 1.0, impf + 4.0, impf + 10.0) } else { 0.0 };
                self.rocket(true, open);
                self.impact_kick(recoil(t, ignite), 0.8);
                self.impact_kick(recoil(t, impf), 1.4);
                self.vents(thrust.min(1.0));
            }
            Special::StingBlades => {
                let plates = envelope(t, 0.0, 3.0, dur - 4.0, dur);
                let blades = envelope(t, 3.0, 7.0, dur - 6.0, dur - 2.0);
                for b in p.sting_blades {
                    self.rot(b, blades * PI, 0.0, 0.0);
                }
                self.rot(p.sting_plates[0], 0.0, 0.0, 0.55 * plates);
                self.rot(p.sting_plates[1], 0.0, 0.0, -0.55 * plates);
                self.rot(p.r_arm, -0.5 * plates, 0.0, 0.0);
                self.rot(p.l_arm, -0.5 * plates, 0.0, 0.0);
                self.rot(p.r_fore, -0.9 * plates, 0.0, 0.0);
                self.rot(p.l_fore, -0.9 * plates, 0.0, 0.0);
                self.crouch(0.2 * plates);
                self.hands(0.8 * plates, 0.8 * plates);
                self.impact_kick(recoil(t, 3.0), 0.5);
                self.impact_kick(recoil(t, 7.0), 0.7);
                self.stab(t, impf, true, aim_pitch);
                self.stab(t, impf + 7.0, false, aim_pitch);
                self.stab(t, impf + 14.0, true, aim_pitch);
            }
            Special::Thundercloud => {
                let arms = envelope(t, 0.0, 6.0, dur - 6.0, dur);
                let split = envelope(t, 5.0, 7.0, dur - 6.0, dur - 3.0);
                let spin_t = (t - 7.0).max(0.0);
                let spin = if spin_t < 10.0 { spin_t * spin_t * 0.0275 } else { 2.75 + (spin_t - 10.0) * 0.55 };
                self.rot(p.torso, 0.0, spin * arms, 0.0);
                self.rot(p.r_arm, -0.2 * arms, 0.0, 1.45 * arms);
                self.rot(p.l_arm, -0.2 * arms, 0.0, -1.45 * arms);
                self.rot(p.extra_arm, -1.2 * arms, 0.0, 0.0);
                self.crouch(0.25 * arms);
                self.saws(split, t);
                self.impact_kick(recoil(t, 7.0), 0.6);
                self.vents(arms);
            }
            Special::TeslaFist => {
                self.punch(t, impact, duration, true, aim_pitch);
                self.rot(p.l_arm, 0.2, 0.0, 0.0);
                if self.telescoping {
                    self.lift(p.r_fist, 0.0, envelope(t, impf - 1.0, impf, impf + 4.0, dur) * 4.0, 0.0);
                }
                self.impact_kick(recoil(t, impf), 0.8);
                self.vents(envelope(t, impf, impf + 1.0, impf + 8.0, impf + 14.0));
            }
            Special::ChainSword => {
                let release = impf - 5.0;
                let coil = draw_back(t, release, impf);
                let sweep = blow(t, release, impf, dur, 0.07);
                let core = blow(t + 2.0, release, impf, dur, 0.08);
                self.rot(p.r_arm, -1.4 * coil - 1.5 * sweep, 0.0, 1.1 * coil - 0.45 * sweep);
                self.rot(p.r_fore, -0.5 * coil, 0.0, 0.0);
                self.rot(p.torso, 0.0, 0.6 * coil - 0.9 * core, 0.0);
                self.rot(p.hips, 0.0, 0.15 * coil - 0.2 * core, 0.0);
                self.rot(p.head, 0.0, -0.55 * coil + 0.8 * core, 0.0);
                self.rot(p.l_arm, -0.4 * coil + 0.3 * core, 0.0, -0.3 * core);
                self.rot(p.l_fore, -1.2 * coil, 0.0, 0.0);
                self.step_in(false, core.min(1.0));
                self.crouch(0.2 * coil);
                self.chain_sword(t, impact, duration);
                self.impact_kick(recoil(t, impf), 1.0);
            }
            Special::DrillFist => {
                let release = impf - 4.0;
                let pull = draw_back(t, release, impf);
                let s = (t - release) / (impf - release).max(1.0);
                let thrust = if t <= release {
                    0.0
                } else if t < impf {
                    s * s
                } else if t < dur - 6.0 {
                    1.0
                } else {
                    1.0 - ss((t - (dur - 6.0)) / 6.0)
                };
                let bore = ss(t / 5.0) * if t < dur - 4.0 { 1.0 } else { 1.0 - ss((t - (dur - 4.0)) / 4.0) };
                self.rot(p.r_arm, pull * 0.6 + thrust * (-1.6 + aim_pitch * 0.8), thrust * -0.1, pull * 0.15);
                self.rot(p.r_fore, -pull * 1.4 - thrust * 0.05, 0.0, 0.0);
                self.rot(p.torso, thrust * 0.14, pull * 0.35 - thrust * 0.42, 0.0);
                self.rot(p.l_arm, -pull * 0.4 + thrust * 0.4, 0.0, -thrust * 0.15);
                self.crouch(pull * 0.2 + thrust * 0.28);
                self.step_in(false, thrust);
                let spin_up = (t - 3.0).max(0.0);
                let ang = if spin_up < 12.0 { spin_up * spin_up * 0.06 } else { 8.64 + (spin_up - 12.0) * 1.44 };
                self.rot(p.r_fist, 0.0, ang * 0.5 * bore, 0.0);
                self.off(p.drills[0], 0.0, 16.0 * bore, 0.0);
                self.rot(p.drills[0], 0.0, ang * bore, 0.0);
                let grind = if t >= impf { (t * 4.7).sin() * 0.008 * thrust } else { 0.0 };
                self.rot(p.torso, grind, 0.0, grind);
                self.impact_kick(recoil(t, 5.0), 0.4);
                self.impact_kick(recoil(t, impf), 1.1);
                self.vents(thrust);
            }
            Special::IonCannon => {
                let aim = envelope(t, 0.0, 8.0, dur - 6.0, dur);
                let emit = envelope(t, 7.0, 10.0, dur - 6.0, dur - 2.0);
                let firing = if t >= impf { aim } else { 0.0 };
                let shudder = (t * 4.3).sin() * 0.01 * firing;
                self.rot(p.r_arm, aim * (-1.57 + aim_pitch) - firing * 0.06 + shudder * 2.0, aim * -0.35, 0.0);
                self.rot(p.l_arm, aim * (-1.57 + aim_pitch) - firing * 0.06 - shudder * 2.0, aim * 0.35, 0.0);
                self.rot(p.torso, aim * 0.08 - firing * 0.1 + shudder, 0.0, shudder);
                self.crouch(aim * 0.3);
                self.step_in(false, aim * 0.6);
                for em in p.ion {
                    self.off(em, 0.0, 14.0 * emit, 0.0);
                }
                self.hands(-0.6 * aim, -0.6 * aim);
                self.impact_kick(recoil(t, 10.0), 0.6);
                self.impact_kick(recoil(t, impf), 1.3);
                self.vents(firing);
            }
        }
    }

    fn dash(&mut self, t: f32, duration: i32, way: i32) {
        let p = self.p;
        let dur = duration as f32;
        let lunge = envelope(t, 0.0, 2.0, dur - 5.0, dur);
        let brake = recoil(t, dur - 5.0);
        if way == 1 {
            self.rot(p.torso, -0.22 * lunge + 0.1 * brake, 0.0, 0.0);
            self.rot(p.head, 0.18 * lunge, 0.0, 0.0);
            self.rot(p.r_arm, -0.75 * lunge, 0.0, 0.12 * lunge);
            self.rot(p.l_arm, -0.75 * lunge, 0.0, -0.12 * lunge);
            self.rot(p.r_fore, -0.8 * lunge, 0.0, 0.0);
            self.rot(p.l_fore, -0.8 * lunge, 0.0, 0.0);
            self.crouch(0.28 * lunge);
        } else if way >= 2 {
            let s = if way == 2 { 1.0 } else { -1.0 };
            self.rot(p.torso, 0.08 * lunge, 0.12 * s * lunge, 0.32 * s * lunge - 0.08 * s * brake);
            self.rot(p.head, 0.0, 0.0, -0.22 * s * lunge);
            self.rot(p.r_arm, -0.55 * lunge, 0.0, 0.35 * lunge);
            self.rot(p.l_arm, -0.55 * lunge, 0.0, -0.35 * lunge);
            self.rot(p.r_fore, -0.6 * lunge, 0.0, 0.0);
            self.rot(p.l_fore, -0.6 * lunge, 0.0, 0.0);
            self.crouch(0.3 * lunge);
        } else {
            self.rot(p.torso, 0.42 * lunge + 0.1 * brake, 0.0, 0.0);
            self.rot(p.head, -0.3 * lunge, 0.0, 0.0);
            self.rot(p.r_arm, 0.7 * lunge, 0.0, 0.28 * lunge);
            self.rot(p.l_arm, 0.7 * lunge, 0.0, -0.28 * lunge);
            self.rot(p.r_fore, -0.4 * lunge, 0.0, 0.0);
            self.rot(p.l_fore, -0.4 * lunge, 0.0, 0.0);
            self.step_in(true, lunge);
            self.crouch(0.2 * lunge);
        }
        self.hands(lunge, lunge);
        self.vents(lunge);
        self.impact_kick(brake, if way == 0 { 0.8 } else { 0.6 });
    }

    fn horn(&mut self, t: f32, impact: i32, duration: i32) {
        let p = self.p;
        let imp = impact as f32;
        let dur = duration as f32;
        let dip = envelope(t, 0.0, 2.0, 3.0, imp);
        let cry = envelope(t, imp - 1.0, imp + 1.0, dur - 10.0, dur);
        self.crouch(0.3 * dip);
        self.rot(p.torso, 0.15 * dip - 0.16 * cry, 0.0, 0.0);
        self.rot(p.head, 0.2 * dip - 0.5 * cry, 0.0, 0.0);
        self.rot(p.r_arm, 0.35 * cry, 0.0, 0.5 * cry);
        self.rot(p.l_arm, 0.35 * cry, 0.0, -0.5 * cry);
        self.rot(p.r_fore, -0.3 * cry, 0.0, 0.0);
        self.rot(p.l_fore, -0.3 * cry, 0.0, 0.0);
        self.rot(p.r_pauldron, 0.0, 0.0, -0.12 * cry);
        self.rot(p.l_pauldron, 0.0, 0.0, 0.12 * cry);
        self.hands(cry, cry);
        self.vents(cry);
        self.impact_kick(recoil(t, imp + 1.0), 1.0);
    }

    fn stagger(&mut self, t: f32, duration: i32) {
        let p = self.p;
        let k = 1.0 - ss(t / (duration as f32).max(1.0));
        let jolt = recoil(t, 0.0);
        self.rot(p.torso, -0.22 * k - 0.12 * jolt, 0.0, (t * 3.7).sin() * 0.03 * k);
        self.rot(p.head, 0.3 * k, 0.0, 0.0);
        self.rot(p.r_arm, -0.25 * k, 0.0, 0.35 * k);
        self.rot(p.l_arm, -0.25 * k, 0.0, -0.35 * k);
        self.step_in(false, 0.7 * k);
        self.crouch(0.35 * k);
        self.hands(-0.5 * k, -0.5 * k);
        self.impact_kick(jolt, 1.4);
    }

    fn chain_sword(&mut self, t: f32, impact: i32, duration: i32) {
        let p = self.p;
        let imp = impact as f32;
        let dur = duration as f32;
        self.vis(p.chain_sword, true);
        let out = if t < dur - 6.0 { 1.0 } else { 1.0 - smooth((t - (dur - 6.0)) / 6.0) };
        let out = if t < imp - 2.0 { smooth(t / (imp - 2.0).max(1.0)) } else { out };
        let locked = if t < imp - 3.0 {
            0.0
        } else if t < imp {
            smooth((t - (imp - 3.0)) / 3.0)
        } else {
            out
        };
        let n = p.sword.len();
        for i in 0..n {
            let k = (out * (n as f32 + 1.0) - i as f32).clamp(0.0, 1.0);
            self.off(p.sword[i], 0.0, -7.0 * (1.0 - k), 0.0);
            let whip = (1.0 - locked) * k;
            self.rot(p.sword[i], (t * 1.1 - i as f32 * 0.9).sin() * 0.3 * whip, 0.0, (t * 0.8 - i as f32 * 0.7).sin() * 0.12 * whip);
        }
        self.hand(0, 1.0);
    }

    fn stab(&mut self, t: f32, at: f32, right: bool, aim_pitch: f32) {
        let p = self.p;
        let local = t - (at - 6.0);
        let pull = draw_back(local, 4.0, 6.0);
        let drive = blow(local, 4.0, 6.0, 11.0, 0.05);
        if pull <= 0.0 && drive <= 0.0 {
            return;
        }
        let (arm, fore) = if right { (p.r_arm, p.r_fore) } else { (p.l_arm, p.l_fore) };
        let side = if right { 1.0 } else { -1.0 };
        let aim = aim_pitch.clamp(-0.3, 0.45);
        self.rot(arm, pull * 0.4 + drive * (-0.95 + aim * 0.5), side * drive * -0.1, 0.0);
        self.rot(fore, -pull * 0.6 + drive * 0.85, 0.0, 0.0);
        self.rot(p.torso, drive * 0.06, side * (pull * 0.2 - drive * 0.35), 0.0);
        self.step_in(!right, drive.min(1.0) * 0.5);
        self.impact_kick(recoil(t, at), 0.6);
    }

    fn death(&mut self, t: f32) {
        let p = self.p;
        let (kneel_t, topple_t, down_t) = (28.0f32, 54.0f32, 70.0f32);
        let hip_height = 24.0 - self.s.rest[p.hips].y;
        let thigh = self.s.rest[p.r_shin].y;
        let drop = (hip_height - thigh - 2.5 * self.detail).max(0.0);
        let knee_z = -thigh * 0.14;
        let kneel = if t < topple_t { smooth((t - 8.0) / (kneel_t - 8.0)) } else { 1.0 };
        let fall = if t < topple_t { 0.0 } else { ((t - topple_t) / (down_t - topple_t)).min(1.0) };
        let limbs = smooth((fall * 1.15).min(1.0));
        let body = fall * fall;
        self.toward(p.r_leg, lerp(-0.14, 0.0, limbs), kneel);
        self.toward(p.l_leg, lerp(-0.24, -0.1, limbs), kneel);
        self.toward(p.r_shin, lerp(1.71, 0.07, limbs), kneel);
        self.toward(p.l_shin, lerp(1.75, 0.24, limbs), kneel);
        self.toward(p.r_foot, lerp(-0.7, 1.22, limbs), kneel);
        self.toward(p.l_foot, lerp(-0.7, 1.22, limbs), kneel);
        self.toward(p.r_toe, lerp(-0.6, 0.0, limbs), kneel);
        self.toward(p.l_toe, lerp(-0.6, 0.0, limbs), kneel);
        self.rot(p.r_leg, 0.0, 0.0, lerp(0.07, 0.1, limbs) * kneel);
        self.rot(p.l_leg, 0.0, 0.0, lerp(-0.07, -0.14, limbs) * kneel);
        self.off(p.hips, 0.0, drop * kneel * (1.0 - limbs), 0.0);
        self.rot(p.torso, lerp(0.44, 0.07, limbs) * kneel, 0.0, 0.0);
        self.rot(p.head, lerp(0.52, -0.35, limbs) * kneel, 0.0, 0.96 * limbs);
        self.rot(p.r_arm, 0.17 * kneel, 0.0, lerp(0.14, 0.31, limbs) * kneel);
        self.rot(p.l_arm, lerp(0.17, -2.6, limbs) * kneel, 0.0, lerp(-0.14, -0.35, limbs) * kneel);
        self.rot(p.r_fore, -0.17 * kneel, 0.0, 0.0);
        self.rot(p.l_fore, -0.17 * kneel, 0.0, 0.0);
        self.hands(lerp(-0.3, 0.25, limbs) * kneel, lerp(-0.3, 0.1, limbs) * kneel);
        self.vents(kneel);
        let breach = envelope(t, 0.0, 3.0, 7.0, 16.0);
        if breach > 0.0 {
            self.rot(p.torso, -0.4 * breach, 0.0, 0.0);
            self.rot(p.head, -0.5 * breach, 0.0, 0.0);
            self.rot(p.r_arm, -0.7 * breach, 0.0, 0.9 * breach);
            self.rot(p.l_arm, -0.7 * breach, 0.0, -0.9 * breach);
            self.rot(p.r_fore, -0.5 * breach, 0.0, 0.0);
            self.rot(p.l_fore, -0.5 * breach, 0.0, 0.0);
            self.rot(p.r_leg, 0.25 * breach, 0.0, 0.0);
            self.rot(p.l_leg, -0.15 * breach, 0.0, 0.0);
            self.hands(-0.8 * breach, -0.8 * breach);
        }
        let stagger = envelope(t, 6.0, 12.0, kneel_t - 4.0, kneel_t);
        if stagger > 0.0 {
            self.rot(p.torso, 0.0, (t * 0.5).sin() * 0.12 * stagger, (t * 0.35).sin() * 0.1 * stagger);
            self.rot(p.r_arm, (t * 0.7).sin() * 0.25 * stagger, 0.0, 0.0);
            self.rot(p.l_arm, -(t * 0.6 + 1.0).sin() * 0.25 * stagger, 0.0, 0.0);
            self.rot(p.head, 0.0, (t * 0.9).sin() * 0.15 * stagger, 0.0);
        }
        if t > kneel_t && t < topple_t {
            let sway = ((t - kneel_t) / 6.0).min(1.0);
            self.rot(p.torso, ((t - kneel_t) * 0.22).sin() * 0.05 * sway, 0.0, ((t - kneel_t) * 0.3).sin() * 0.04 * sway);
        }
        let mut root_y = -8.0 * self.detail * body;
        let since = t - down_t;
        if since > 0.0 && since < 10.0 {
            let k = since / 10.0;
            root_y -= (k * PI).sin() * (1.0 - k) * 2.5 * self.detail;
            let flop = (k * 3.0 * PI).sin() * (1.0 - k) * 0.2;
            self.rot(p.r_arm, flop, 0.0, 0.0);
            self.rot(p.l_arm, -flop, 0.0, 0.0);
            self.rot(p.head, flop * 0.6, 0.0, 0.0);
        }
        let jerk = envelope(t, 80.0, 81.0, 83.0, 86.0);
        self.rot(p.r_arm, -0.5 * jerk, 0.0, 0.2 * jerk);
        self.hands((t * 3.1).sin() * 0.4 * jerk, 0.0);
        let kick = envelope(t, 89.0, 90.0, 92.0, 95.0);
        self.rot(p.l_leg, -0.3 * kick, 0.0, 0.0);
        self.rot(p.l_shin, 0.5 * kick, 0.0, 0.0);
        let twitch = envelope(t, 97.0, 98.0, 99.0, 101.0);
        self.rot(p.head, 0.0, 0.2 * twitch, 0.0);
        let critical = smooth((t - 94.0) / 30.0);
        if critical > 0.0 {
            self.rot(p.torso, 0.0, 0.0, (t * 2.7).sin() * 0.02 * critical);
            self.rot(p.head, 0.0, 0.0, (t * 3.3).sin() * 0.03 * critical);
        }
        self.turn_root(1.536 * body, 0.0, 0.1 * body, 0.0, 24.0, knee_z, 0.0, root_y, 0.0);
    }

    fn turn_root(&mut self, rx: f32, ry: f32, rz: f32, px: f32, py: f32, pz: f32, ox: f32, oy: f32, oz: f32) {
        if rx == 0.0 && ry == 0.0 && rz == 0.0 && ox == 0.0 && oy == 0.0 && oz == 0.0 {
            return;
        }
        let (sx, cx) = rx.sin_cos();
        let (sy, cy) = ry.sin_cos();
        let (sz, cz) = rz.sin_cos();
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
}

#[allow(dead_code)]
fn _unused(_: P) {}
