//! `InteriorManager` + `InteriorCell` do original: a dimensao `rim:kaiju_interior`, onde cada Kaiju
//! morto ganha uma celula (a 512 blocos da anterior, em x) com o corpo por dentro.
//!
//! O plano (`interior_gen::plan`) e feito em outra thread e posto 6000 blocos por tick. Salvamos so
//! o registro de cada celula (semente, especie, volta, o que ja foi pego); ao reabrir o mundo o
//! plano e refeito da semente, que da o mesmo interior, para recuperar nos, nervos, respiros etc.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};

use mod_api::{
    AttachmentCodec, AttachmentDescriptor, AttachmentError, AttachmentKey, BlockMetadata, BlockState, EntityRef, Holder, HostBlockStates,
    LevelRef, PermissionLevel, Registrar, ServerHost, Tag,
};

use crate::config;
use crate::interior_gen::{self, Plan, B, P};

pub const DIM: &str = "rim:kaiju_interior";
const PLACE_PER_TICK: usize = 6000;
const WIPE_PER_TICK: i32 = 24000;
const ORPHAN_AFTER: i64 = 96000;
pub const LOOTED_SHARE: f32 = 0.8;
const JET_TICKS: i32 = 34;
const JET_BLOW: i32 = 22;

pub const BUILDING: i32 = 0;
pub const READY: i32 = 1;
pub const WIPING: i32 = 2;
pub const FREE: i32 = 3;

// ---- Celula --------------------------------------------------------------------------------

#[derive(Clone, Default)]
pub struct Cell {
    pub id: i32,
    pub state: i32,
    pub seed: i64,
    pub species: String,
    pub category: i32,
    pub body: f32,
    pub carcass: Option<u128>,
    pub ret_dim: String,
    pub ret: [f64; 3],
    pub ret_yaw: f32,
    // Do plano (refeitos da semente).
    pub plan: Option<Arc<Plan>>,
    // Salvos.
    pub eggs_laid: bool,
    pub parasites: i32,
    pub brain_taken: bool,
    pub crest_given: bool,
    pub trophy_rolled: bool,
    pub looted: bool,
    pub taken_share: f32,
    pub last_seen: i64,
    pub taken_nodes: Vec<bool>,
    // Do tick.
    pub occupants: i32,
    pub empty_since: i64,
}

impl Cell {
    pub fn anchor(id: i32) -> P {
        [id * 512, 100, 0]
    }
    pub fn id_at(x: f64) -> i32 {
        ((x + 256.0) / 512.0).floor() as i32
    }
    /// Os Kaiju do port sao todos os gigantes do original ("big").
    pub fn giant(&self) -> bool {
        true
    }
    fn bounds(&self) -> Option<(P, P)> {
        self.plan.as_ref().map(|p| (p.min, p.max))
    }
    pub fn contains(&self, x: f64, y: f64, z: f64) -> bool {
        let Some((min, max)) = self.bounds() else { return false };
        x >= (min[0] - 2) as f64 && x <= (max[0] + 3) as f64 && y >= (min[1] - 8) as f64 && y <= (max[1] + 3) as f64 && z >= (min[2] - 2) as f64 && z <= (max[2] + 3) as f64
    }

    fn line(&self) -> String {
        format!(
            "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            self.id,
            self.state,
            self.seed,
            self.species,
            self.category,
            self.body,
            self.carcass.map_or("-".to_string(), |u| format!("{u:x}")),
            self.ret_dim,
            self.ret[0],
            self.ret[1],
            self.ret[2],
            self.ret_yaw,
            self.eggs_laid as i32,
            self.parasites,
            self.brain_taken as i32,
            self.crest_given as i32,
            self.trophy_rolled as i32,
            self.looted as i32,
            self.taken_share,
            self.last_seen,
            if self.taken_nodes.is_empty() { "-".to_string() } else { self.taken_nodes.iter().map(|t| if *t { '1' } else { '0' }).collect() },
        )
    }

    fn parse(line: &str) -> Option<Cell> {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 20 {
            return None;
        }
        let b = |s: &str| s == "1";
        Some(Cell {
            id: f[0].parse().ok()?,
            state: f[1].parse().ok()?,
            seed: f[2].parse().ok()?,
            species: f[3].to_string(),
            category: f[4].parse().ok()?,
            body: f[5].parse().ok()?,
            carcass: if f[6] == "-" { None } else { u128::from_str_radix(f[6], 16).ok() },
            ret_dim: f[7].to_string(),
            ret: [f[8].parse().ok()?, f[9].parse().ok()?, f[10].parse().ok()?],
            ret_yaw: f[11].parse().ok()?,
            eggs_laid: b(f[12]),
            parasites: f[13].parse().ok()?,
            brain_taken: b(f[14]),
            crest_given: b(f[15]),
            trophy_rolled: b(f[16]),
            looted: b(f[17]),
            taken_share: f[18].parse().ok()?,
            last_seen: f[19].parse().ok()?,
            taken_nodes: f.get(20).filter(|s| **s != "-").map(|s| s.chars().map(|c| c == '1').collect()).unwrap_or_default(),
            ..Default::default()
        })
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Saved(pub String);

pub fn saved_codec() -> AttachmentCodec<Saved> {
    AttachmentCodec {
        encode: |s, _| Ok(Some([("Cells".into(), Tag::String(s.0.as_str().into()))].into_iter().collect())),
        decode: |t, _| match t.get(&"Cells".into()) {
            Some(Tag::String(s)) => Ok(Saved(s.to_string().map_err(|_| AttachmentError::Decode)?)),
            _ => Err(AttachmentError::Decode),
        },
    }
}

// ---- Estado ---------------------------------------------------------------------------------

struct Build {
    cell: i32,
    out: Arc<Mutex<Option<Plan>>>,
    plan: Option<Arc<Plan>>,
    next: usize,
    forced: bool,
    /// Falso ao reabrir o mundo: os blocos ja estao la, so refazemos o plano.
    place: bool,
}

struct Wipe {
    cell: i32,
    min: P,
    max: P,
    at: P,
    started: bool,
}

struct Signal {
    cell: i32,
    next: i32,
    left: i32,
    culprit: Option<u32>,
    arrives: i64,
}

#[derive(Default)]
struct State {
    world: Option<LevelRef>,
    loaded: bool,
    dirty: bool,
    cells: BTreeMap<i32, Cell>,
    builds: Vec<Build>,
    wipes: Vec<Wipe>,
    exposure: HashMap<u32, i32>,
    cooldown: HashMap<u32, i64>,
    signals: Vec<Signal>,
    nerve_rest: HashMap<P, i64>,
    jets: HashMap<P, i32>,
    states: HashMap<B, Option<BlockState>>,
    on_nerve: HashMap<u32, P>,
    rng: u64,
}

impl State {
    fn rand(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64
    }
    fn int(&mut self, n: i32) -> i32 {
        ((self.rand() * n.max(1) as f64) as i32).min(n.max(1) - 1)
    }
}

static ST: Mutex<Option<State>> = Mutex::new(None);
static KEY: Mutex<Option<AttachmentKey<Saved>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = ST.lock().unwrap();
    let s = g.get_or_insert_with(|| State { rng: 0x9E37_79B9_7F4A_7C15, ..Default::default() });
    f(s)
}

pub fn register(r: &mut dyn Registrar) {
    if let Ok(k) = r.register_attachment_type(AttachmentDescriptor::new("rim:interiors", Saved::default).serialize(saved_codec())) {
        *KEY.lock().unwrap() = Some(k);
    }
    crate::carcass::register(r);
    // `data/rim/dimension{,_type}/kaiju_interior.json` do original: vazio, sem ceu, luz 0,28.
    r.register_chunk_generator("void", Void);
    r.register_dimension(
        "kaiju_interior",
        mod_api::DimensionSettings {
            min_y: 0,
            height: 256,
            logical_height: 256,
            has_skylight: false,
            has_ceiling: true,
            generator: "rim:void".into(),
            biome: "minecraft:the_void".into(),
            has_fixed_time: true,
            ambient_light: 0.28,
            monster_spawn_light_level: (0, 0),
            monster_spawn_block_light_limit: 0,
            skybox: "none".into(),
            cardinal_light: "nether".into(),
            respawn_anchor_works: false,
            can_start_raid: false,
            sky_light_level: 0.0,
            bed_can_sleep: "never".into(),
            bed_can_set_spawn: "never".into(),
            bed_destroy_on_use: true,
            straw_bed_can_sleep: "never".into(),
            straw_bed_can_set_spawn: "never".into(),
            straw_bed_destroy_on_use: true,
            ..Default::default()
        },
    );
}

/// O gerador do interior: tudo ar (o corpo e posto bloco a bloco quando alguem chega).
struct Void;

impl mod_api::ChunkGenerator for Void {
    fn build_terrain(&self, _chunk: &mut dyn mod_api::ChunkAccess) {}
}

pub fn level(host: &dyn mod_api::Host) -> Option<LevelRef> {
    host.level(DIM)
}

pub fn enabled() -> bool {
    let c = config::get();
    c.carcasses && c.interiors
}

fn save(host: &mut dyn ServerHost) {
    let Some(key) = KEY.lock().unwrap().clone() else { return };
    let text = with(|s| {
        s.dirty = false;
        s.cells.values().map(|c| c.line()).collect::<Vec<_>>().join("\n")
    });
    let _ = key.set(host, Holder::Level, Saved(text));
}

/// Abre os dados deste mundo: celulas prontas sao replanejadas (sem por blocos), as que estavam
/// sendo montadas recomecam e as que estavam sendo limpas voltam a ser limpas.
fn load(host: &mut dyn ServerHost) {
    let world = host.level("minecraft:overworld");
    let fresh = with(|s| {
        if s.world != world {
            let rng = s.rng;
            *s = State { world, rng, ..Default::default() };
        }
        !s.loaded
    });
    if !fresh {
        return;
    }
    let key = KEY.lock().unwrap().clone();
    let got = key.and_then(|k| k.get_existing(host, Holder::Level, |v| v.cloned()).ok().flatten());
    with(|s| {
        s.loaded = true;
        if let Some(Saved(text)) = got {
            for line in text.lines() {
                if let Some(c) = Cell::parse(line) {
                    s.cells.insert(c.id, c);
                }
            }
        }
        let ids: Vec<(i32, i32)> = s.cells.values().map(|c| (c.id, c.state)).collect();
        for (id, state) in ids {
            match state {
                BUILDING => start_build(s, id, true),
                READY | WIPING => start_build(s, id, false),
                _ => {}
            }
        }
    });
}

fn start_build(s: &mut State, id: i32, place: bool) {
    if s.builds.iter().any(|b| b.cell == id) {
        return;
    }
    let Some(c) = s.cells.get(&id) else { return };
    let out = Arc::new(Mutex::new(None));
    let o = out.clone();
    let (anchor, cat, giant, body, seed) = (Cell::anchor(id), c.category, c.giant(), c.body as f64, c.seed);
    let spawned = std::thread::Builder::new().name(format!("rim-interior-{id}")).spawn(move || {
        let p = interior_gen::plan(anchor, cat, giant, body, seed);
        *o.lock().unwrap() = Some(p);
    });
    if spawned.is_err() {
        // Sem thread: planeja aqui mesmo (trava um instante, mas funciona).
        *out.lock().unwrap() = Some(interior_gen::plan(anchor, cat, giant, body, seed));
    }
    s.builds.push(Build { cell: id, out, plan: None, next: 0, forced: false, place });
}

/// O estado de bloco de cada peca do plano, achado uma vez.
fn state_of(host: &dyn mod_api::Host, s: &mut State, b: B) -> Option<BlockState> {
    if let Some(v) = s.states.get(&b) {
        return *v;
    }
    let states = host.block_states();
    let (name, props) = b.id();
    let mut st = states.key(name).and_then(|k| states.default_state(k).ok());
    if let Some(mut cur) = st {
        for (k, v) in props {
            if let Ok(n) = cur.with(&states, k, v) {
                cur = n;
            }
        }
        st = Some(cur);
    }
    s.states.insert(b, st);
    st
}

pub(crate) fn block_is(host: &dyn mod_api::Host, level: LevelRef, p: P, name: &str) -> bool {
    level
        .block_state(host, p)
        .and_then(|s| host.block_states().name(s.block()).ok().map(|n| n == name))
        .unwrap_or(false)
}

fn set(host: &mut dyn ServerHost, level: LevelRef, p: P, st: Option<BlockState>) {
    if let Some(st) = st {
        write(host, level, &[(p, st)]);
    }
}

/// Grava blocos com `edit_blocks`. No Starling so a dimensao "em uso" aceita `set_block`; o
/// interior quase sempre esta estacionado (o tick do mod roda com o Overworld em uso), e ali o
/// `set_block` recusa tudo. Por isso a 1.8.0 montava o corpo e nada aparecia: o jogador caia no
/// vazio. `edit_blocks` grava em dimensao estacionada (so em chunks carregados).
pub(crate) fn write(host: &mut dyn ServerHost, level: LevelRef, blocks: &[(P, BlockState)]) -> u64 {
    if blocks.is_empty() {
        return 0;
    }
    let mut palette: Vec<BlockState> = Vec::new();
    let mut runs = Vec::with_capacity(blocks.len());
    for (p, st) in blocks {
        let i = match palette.iter().position(|x| x == st) {
            Some(i) => i,
            None => {
                palette.push(*st);
                palette.len() - 1
            }
        };
        runs.push(mod_api::BlockRun { x: p[0], z: p[2], y: p[1], height: 1, surface: None, block: i as u32, only: None });
    }
    let edit = mod_api::BlockEdit { palette, filters: Vec::new(), runs };
    level.edit_blocks(host, &edit).unwrap_or(0)
}

/// O corpo montado ainda esta la? Confere ate 96 blocos do plano (a 1.8.0 marcava pronto sem
/// ter posto nada).
fn intact(host: &dyn mod_api::Host, level: LevelRef, plan: &Plan) -> bool {
    let n = plan.size();
    if n == 0 {
        return false;
    }
    let step = (n / 96).max(1);
    let (mut seen, mut ok) = (0, 0);
    let mut k = 0;
    while k < n {
        let (p, b) = plan.at(k);
        k += step;
        if b == B::Air || !level.is_loaded(host, p) {
            continue;
        }
        seen += 1;
        if block_is(host, level, p, b.id().0) {
            ok += 1;
        }
    }
    seen == 0 || ok * 2 >= seen
}

fn force(host: &mut dyn ServerHost, level: LevelRef, min: P, max: P, on: bool) {
    for cx in (min[0] >> 4)..=(max[0] >> 4) {
        for cz in (min[2] >> 4)..=(max[2] >> 4) {
            if on {
                let _ = level.load_chunk(host, [cx, cz]);
            }
            if let Some(ch) = level.chunk_ref(&*host, [cx, cz]) {
                let _ = ch.set_forced(host, on);
            }
        }
    }
}

pub(crate) fn run(host: &mut dyn ServerHost, line: &str) {
    host.commands().run_command(line);
}

/// Comando no interior, do console.
pub(crate) fn run_in(host: &mut dyn ServerHost, line: &str) {
    run(host, &format!("execute in {DIM} run {line}"));
}

pub(crate) fn tell(host: &mut dyn ServerHost, who: EntityRef, key: &str, colour: &str, with: &[String], bar: bool) {
    let w = if with.is_empty() { String::new() } else { format!(",\"with\":[{}]", with.join(",")) };
    let line = if bar {
        format!("title @s actionbar {{\"translate\":\"{key}\",\"color\":\"{colour}\"{w}}}")
    } else {
        format!("tellraw @s {{\"translate\":\"{key}\",\"color\":\"{colour}\"{w}}}")
    };
    who.run_command(host, &line, PermissionLevel::Gamemasters, true);
}

pub(crate) fn sound(host: &mut dyn ServerHost, dim: &str, id: &str, at: [f64; 3], vol: f32, pitch: f32) {
    if let Some(l) = crate::fx::vanilla_sound_cmd(id, at, vol, pitch) {
        run(host, &format!("execute in {dim} run {l}"));
    }
}

pub(crate) fn particle(host: &mut dyn ServerHost, dim: &str, what: &str, at: [f64; 3], spread: [f64; 3], speed: f64, count: i32) {
    run(
        host,
        &format!(
            "execute in {dim} run particle {what} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {speed:.3} {count} force",
            at[0], at[1], at[2], spread[0], spread[1], spread[2]
        ),
    );
}

pub(crate) const BLUE_DUST: &str = "dust{color:[0.18,0.65,1.0],scale:1.4}";
pub(crate) const BLUE_DUST_SMALL: &str = "dust{color:[0.18,0.65,1.0],scale:0.8}";
const GAS: &str = "dust{color:[0.55,0.9,1.0],scale:3.4}";

/// O capacete de hazmat (`HAZMAT_HELMET`) na cabeca.
pub(crate) fn helmet(host: &mut dyn ServerHost, who: EntityRef) -> bool {
    who.run_command(host, "execute if items entity @s armor.head rim:hazmat_helmet", PermissionLevel::Gamemasters, true)
}

pub(crate) fn species_json(species: &str) -> String {
    format!("{{\"translate\":\"entity.rim.{}\"}}", species.trim_end_matches("_3x"))
}

pub(crate) fn center(p: P) -> [f64; 3] {
    [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5]
}

pub(crate) fn d2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

// ---- Preparar, entrar, sair ---------------------------------------------------------------

/// O que a carcaca passa para o interior.
pub struct Body {
    pub uuid: u128,
    pub species: String,
    pub category: i32,
    pub rest_length: f64,
    pub rest_width: f64,
    pub exit: [f64; 3],
    pub exit_yaw: f32,
    pub dim: String,
    pub now: i64,
}

/// A celula `id`, se existe e ainda e desta carcaca.
pub fn cell_of(id: i32, uuid: u128) -> Option<(i32, f32)> {
    with(|s| {
        let c = s.cells.get(&id)?;
        if c.carcass != Some(uuid) || c.state == WIPING || c.state == FREE {
            return None;
        }
        let progress = if c.state == READY {
            1.0
        } else {
            s.builds.iter().find(|b| b.cell == id).and_then(|b| b.plan.as_ref().map(|p| b.next as f32 / p.size().max(1) as f32)).unwrap_or(0.0)
        };
        Some((c.state, progress))
    })
}

/// `InteriorManager.prepare`: abre uma celula livre para o corpo e comeca a montar.
pub fn prepare(host: &mut dyn ServerHost, body: &Body) -> Option<i32> {
    level(&*host)?;
    load(host);
    let id = with(|s| {
        let mut id = 0;
        while s.cells.get(&id).is_some_and(|c| c.state != FREE) {
            id += 1;
        }
        let rest = body.rest_length.max(body.rest_width);
        let _ = rest;
        let cell = Cell {
            id,
            state: BUILDING,
            seed: ((body.uuid >> 64) as i64) ^ body.now.wrapping_mul(31),
            species: body.species.clone(),
            category: body.category,
            body: interior_gen::body_size(body.rest_length, body.rest_width, true) as f32,
            carcass: Some(body.uuid),
            ret_dim: body.dim.clone(),
            ret: body.exit,
            ret_yaw: body.exit_yaw,
            last_seen: body.now,
            ..Default::default()
        };
        s.cells.insert(id, cell);
        s.builds.retain(|b| b.cell != id);
        start_build(s, id, true);
        s.dirty = true;
        id
    });
    save(host);
    Some(id)
}

pub fn touch(id: i32, now: i64) -> Option<(f32, bool, i32, i64)> {
    with(|s| {
        let c = s.cells.get_mut(&id)?;
        c.last_seen = now;
        Some((c.taken_share, c.looted, c.occupants, c.empty_since))
    })
}

pub fn occupied(id: i32) -> bool {
    with(|s| s.cells.get(&id).is_some_and(|c| c.state == READY && c.occupants > 0))
}

pub fn on_cooldown(player: u32, now: i64) -> bool {
    with(|s| s.cooldown.get(&player).is_some_and(|t| now < *t))
}

/// `InteriorManager.enter`: para dentro da boca, no ponto de entrada da celula.
pub fn enter(host: &mut dyn ServerHost, player: EntityRef, id: i32) -> bool {
    let Some((spawn, species)) = with(|s| {
        let c = s.cells.get(&id)?;
        (c.state == READY).then(|| (c.plan.as_ref().map(|p| p.spawn), c.species.clone()))
    }) else {
        return false;
    };
    let Some(sp) = spawn else { return false };
    // Corpo sumido (montado pela 1.8.0, que nao gravava nada): monta de novo antes de entrar.
    if let (Some(lv), Some(plan)) = (level(&*host), with(|s| s.cells.get(&id).and_then(|c| c.plan.clone()))) {
        if !intact(&*host, lv, &plan) {
            with(|s| {
                if let Some(c) = s.cells.get_mut(&id) {
                    c.state = BUILDING;
                    s.dirty = true;
                }
                s.builds.retain(|b| b.cell != id);
                start_build(s, id, true);
            });
            return false;
        }
    }
    let at = [sp[0] as f64 + 0.5, sp[1] as f64, sp[2] as f64 + 0.5];
    if let Some(p) = player.position(&*host) {
        crate::fx::play_vanilla(host, player, "minecraft:entity.slime.squish", p, 1.2, 0.5);
    }
    if !player.teleport_to_level(host, DIM, at, Some([-90.0, 5.0])) {
        return false;
    }
    with(|s| {
        s.exposure.remove(&player.id());
    });
    sound(host, DIM, "minecraft:block.honey_block.slide", [at[0], at[1] + 1.0, at[2]], 1.4, 0.5);
    sound(host, DIM, "minecraft:block.slime_block.fall", [at[0], at[1] + 1.0, at[2]], 1.2, 0.5);
    particle(host, DIM, "item_slime", [at[0], at[1] + 0.2, at[2]], [1.2, 0.1, 1.2], 0.12, 24);
    tell(host, player, "message.rim.interior_enter", "dark_aqua", &[species_json(&species)], true);
    true
}

/// `InteriorManager.exit`: de volta para fora, na frente da boca (ou no ponto de nascer do mundo).
pub fn exit(host: &mut dyn ServerHost, player: EntityRef, id: Option<i32>, now: i64) {
    let back = id.and_then(|id| with(|s| s.cells.get(&id).map(|c| (c.ret_dim.clone(), c.ret, c.ret_yaw))));
    let (dim, at, yaw) = match back {
        Some(b) if host.level(&b.0).is_some() => b,
        _ => {
            let ow = host.level("minecraft:overworld");
            let spawn = ow.and_then(|l| crate::breach::height(&*host, l, 0, 0, mod_api::Heightmap::MotionBlockingNoLeaves)).unwrap_or(80);
            ("minecraft:overworld".to_string(), [0.5, spawn as f64 + 1.0, 0.5], 0.0)
        }
    };
    with(|s| {
        s.cooldown.insert(player.id(), now + 100);
        s.exposure.remove(&player.id());
    });
    player.teleport_to_level(host, &dim, at, Some([yaw, 0.0]));
    sound(host, &dim, "minecraft:entity.slime.squish", at, 1.2, 0.6);
    particle(host, &dim, "item_slime", [at[0], at[1] + 0.2, at[2]], [1.0, 0.1, 1.0], 0.15, 24);
    // O empurrao para frente (`setDeltaMovement(-sin*0,6, 0,35, cos*0,6)`).
    if let Some(lv) = host.living(player) {
        let yr = (yaw as f64).to_radians();
        let _ = lv.knockback(host, 0.6, [yr.sin(), -yr.cos()]);
    }
    tell(host, player, "message.rim.interior_exit", "gray", &[], true);
}

// ---- O tick ---------------------------------------------------------------------------------

struct Inside {
    ent: EntityRef,
    pos: [f64; 3],
    eye: [f64; 3],
    creative: bool,
    spectator: bool,
    crouching: bool,
}

fn players_in(host: &dyn mod_api::Host, level: LevelRef) -> Vec<Inside> {
    let mut out = Vec::new();
    let _ = level.visit_online_players(host, &mut |p| {
        let e = p.entity();
        if let Some(pos) = e.position(host) {
            out.push(Inside {
                ent: e,
                pos,
                eye: e.eye_position(host).unwrap_or([pos[0], pos[1] + 1.62, pos[2]]),
                creative: p.is_creative(host) == Some(true),
                spectator: p.is_spectator(host) == Some(true),
                crouching: e.is_crouching(host) == Some(true),
            });
        }
        ControlFlow::Continue(())
    });
    out
}

/// `cellAt`: a celula pronta que contem o ponto (olhando a vizinha tambem).
fn cell_at(s: &State, x: f64, y: f64, z: f64) -> Option<i32> {
    let id = Cell::id_at(x);
    for k in [id, id - 1, id + 1] {
        if let Some(c) = s.cells.get(&k) {
            if c.state == READY && c.contains(x, y, z) {
                return Some(k);
            }
        }
    }
    s.cells.contains_key(&id).then_some(id)
}

pub fn tick(host: &mut dyn ServerHost) {
    let Some(level) = level(&*host) else { return };
    load(host);
    let now = host.level("minecraft:overworld").and_then(|l| l.game_time(&*host)).unwrap_or(0);
    if now % 10 == 0 && config::get().carcasses {
        blue_contact(host);
    }
    // Sem celulas so importa quem caiu aqui (comando, portal): volta para fora, como no original.
    if with(|s| s.cells.is_empty() && s.builds.is_empty() && s.wipes.is_empty()) && players_in(&*host, level).is_empty() {
        return;
    }
    tick_builds(host, level);
    tick_wipes(host, level);
    signals(host, level, now);
    let players = players_in(&*host, level);
    with(|s| {
        for c in s.cells.values_mut() {
            c.occupants = 0;
        }
    });
    for p in &players {
        let (cell, ready, inside) = with(|s| {
            let id = cell_at(s, p.pos[0], p.pos[1], p.pos[2]);
            let c = id.and_then(|i| s.cells.get(&i));
            let ready = c.is_some_and(|c| c.state == READY && c.plan.is_some());
            let inside = c.is_some_and(|c| c.contains(p.pos[0], p.pos[1], p.pos[2]));
            (id, ready, inside)
        });
        if ready && inside {
            let id = cell.unwrap();
            with(|s| {
                if let Some(c) = s.cells.get_mut(&id) {
                    c.occupants += 1;
                }
            });
            let feet = [p.pos[0].floor() as i32, p.pos[1].floor() as i32, p.pos[2].floor() as i32];
            let eyes = [p.eye[0].floor() as i32, p.eye[1].floor() as i32, p.eye[2].floor() as i32];
            if block_is(&*host, level, feet, "rim:kaiju_exit") || block_is(&*host, level, eyes, "rim:kaiju_exit") {
                exit(host, p.ent, Some(id), now);
                continue;
            }
            // Corpo sem blocos (celula da 1.8.0): tira o jogador do vazio e monta de novo.
            if now % 40 == 0 {
                let plan = with(|s| s.cells.get(&id).and_then(|c| c.plan.clone()));
                if plan.is_some_and(|pl| !intact(&*host, level, &pl)) {
                    with(|s| {
                        if let Some(c) = s.cells.get_mut(&id) {
                            c.state = BUILDING;
                            s.dirty = true;
                        }
                        s.builds.retain(|b| b.cell != id);
                        start_build(s, id, true);
                    });
                    tell(host, p.ent, "message.rim.interior_lost", "gray", &[], true);
                    exit(host, p.ent, Some(id), now);
                    continue;
                }
            }
            if now % 20 == 0 {
                breathe(host, p, id);
            }
            // O nervo (um sensor de sculk no original) dispara com a vibracao dos passos.
            let under = [feet[0], (p.pos[1] - 0.2).floor() as i32, feet[2]];
            let was = with(|s| s.on_nerve.get(&p.ent.id()).copied());
            if !p.crouching && !p.spectator && was != Some(under) && block_is(&*host, level, under, "rim:kaiju_nerve") {
                nerve_fired(host, level, under, Some(p.ent.id()), now);
            }
            with(|s| {
                s.on_nerve.insert(p.ent.id(), under);
            });
        } else {
            // Planos sendo refeitos depois de abrir o mundo: espera, sem expulsar ninguem.
            let waiting = with(|s| s.builds.iter().any(|b| !b.place && Some(b.cell) == cell));
            if waiting {
                continue;
            }
            if !(p.spectator || p.creative) || !ready {
                tell(host, p.ent, "message.rim.interior_lost", "gray", &[], true);
                let back = with(|s| cell.filter(|i| s.cells.get(i).is_some_and(|c| c.state != FREE)));
                exit(host, p.ent, back, now);
            }
        }
    }
    let (live_cells, orphans): (Vec<i32>, Vec<i32>) = with(|s| {
        let mut live = Vec::new();
        let mut orphans = Vec::new();
        for c in s.cells.values_mut() {
            if c.state != READY || c.plan.is_none() {
                continue;
            }
            if c.occupants > 0 {
                c.empty_since = 0;
                live.push(c.id);
            } else {
                if c.empty_since == 0 {
                    c.empty_since = now.max(1);
                }
                if now - c.last_seen > ORPHAN_AFTER {
                    orphans.push(c.id);
                }
            }
        }
        (live, orphans)
    });
    for id in live_cells {
        let inside: Vec<&Inside> = players.iter().filter(|p| with(|s| s.cells.get(&id).is_some_and(|c| c.contains(p.pos[0], p.pos[1], p.pos[2])))).collect();
        live(host, level, id, &inside, now);
        if now % 40 == (id % 40) as i64 {
            scan(host, level, id, &inside);
        }
    }
    for id in orphans {
        release(host, id);
    }
    if with(|s| s.dirty) || now % 600 == 0 {
        save(host);
    }
}

fn tick_builds(host: &mut dyn ServerHost, level: LevelRef) {
    let n = with(|s| s.builds.len());
    let mut i = 0;
    while i < n {
        let step = with(|s| {
            let b = s.builds.get_mut(i)?;
            if b.plan.is_none() {
                let got = b.out.lock().unwrap().take();
                b.plan = got.map(Arc::new);
            }
            let plan = b.plan.clone()?;
            Some((b.cell, plan, b.next, b.forced, b.place))
        });
        i += 1;
        let Some((cell, plan, next, forced, place)) = step else { continue };
        if !place {
            // Ao reabrir: o plano so devolve os dados da celula.
            with(|s| {
                if let Some(c) = s.cells.get_mut(&cell) {
                    if c.taken_nodes.len() != plan.nodes.len() {
                        c.taken_nodes = vec![false; plan.nodes.len()];
                    }
                    c.plan = Some(plan.clone());
                    if c.state == WIPING {
                        s.wipes.push(Wipe { cell, min: plan.min, max: plan.max, at: plan.min, started: false });
                    }
                }
                if let Some(b) = s.builds.iter_mut().find(|b| b.cell == cell) {
                    b.next = usize::MAX;
                }
            });
            continue;
        }
        if !forced {
            force(host, level, plan.min, plan.max, true);
            with(|s| {
                if let Some(b) = s.builds.iter_mut().find(|b| b.cell == cell) {
                    b.forced = true;
                }
            });
        }
        let mut end = plan.size().min(next + PLACE_PER_TICK);
        let mut batch: Vec<(P, BlockState)> = Vec::with_capacity(end - next);
        let mut loaded: HashMap<[i32; 2], bool> = HashMap::new();
        for k in next..end {
            let (p, b) = plan.at(k);
            let ch = [p[0] >> 4, p[2] >> 4];
            let ok = *loaded.entry(ch).or_insert_with(|| level.is_loaded(&*host, p));
            if !ok {
                // Chunk ainda carregando: para aqui e tenta de novo no proximo tick.
                let _ = level.load_chunk(host, ch);
                end = k;
                break;
            }
            if let Some(st) = with(|s| state_of(&*host, s, b)) {
                batch.push((p, st));
            }
        }
        write(host, level, &batch);
        with(|s| {
            if let Some(b) = s.builds.iter_mut().find(|b| b.cell == cell) {
                b.next = end;
            }
        });
        if end >= plan.size() {
            with(|s| {
                if let Some(c) = s.cells.get_mut(&cell) {
                    c.plan = Some(plan.clone());
                    c.taken_nodes = vec![false; plan.nodes.len()];
                    c.state = READY;
                    // `layEggs`: o ovo guardiao nao foi portado; fica a contagem de parasitas.
                    if !c.eggs_laid {
                        c.eggs_laid = true;
                        c.parasites = 4 + c.category * 3;
                    }
                    s.dirty = true;
                }
                if let Some(b) = s.builds.iter_mut().find(|b| b.cell == cell) {
                    b.next = usize::MAX;
                }
            });
            fill_chests(host, cell, &plan);
            force(host, level, plan.min, plan.max, false);
        }
    }
    with(|s| s.builds.retain(|b| b.next != usize::MAX));
}

/// `fillChests`: a tabela `rim:chests/kaiju_gut_<nivel>` no bau do barco afundado.
fn fill_chests(host: &mut dyn ServerHost, cell: i32, plan: &Plan) {
    let seed = with(|s| s.cells.get(&cell).map_or(0, |c| c.seed));
    for c in &plan.chests {
        let packed = ((c[0] as i64 & 0x3FFFFFF) << 38) | ((c[2] as i64 & 0x3FFFFFF) << 12) | (c[1] as i64 & 0xFFF);
        run_in(
            host,
            &format!("data merge block {} {} {} {{LootTable:\"rim:chests/kaiju_gut_{}\",LootTableSeed:{}L}}", c[0], c[1], c[2], plan.chest_tier, seed ^ packed),
        );
    }
}

fn tick_wipes(host: &mut dyn ServerHost, level: LevelRef) {
    let air = with(|s| state_of(&*host, s, B::Air));
    let n = with(|s| s.wipes.len());
    for i in 0..n {
        let Some((cell, min, max, mut at, started)) = with(|s| s.wipes.get(i).map(|w| (w.cell, w.min, w.max, w.at, w.started))) else { continue };
        if !started {
            force(host, level, min, max, true);
        }
        let mut budget = WIPE_PER_TICK;
        let mut batch: Vec<(P, BlockState)> = Vec::new();
        while budget > 0 && at[0] <= max[0] {
            if !level.is_loaded(&*host, at) {
                let _ = level.load_chunk(host, [at[0] >> 4, at[2] >> 4]);
                break;
            }
            budget -= 1;
            let is_air = level.block_state(&*host, at).is_none_or(|s| host.block_states().is_air(s) == Some(true));
            if !is_air {
                if let Some(a) = air {
                    batch.push((at, a));
                }
            }
            at[1] += 1;
            if at[1] > max[1] {
                at[1] = min[1];
                at[2] += 1;
                if at[2] > max[2] {
                    at[2] = min[2];
                    at[0] += 1;
                }
            }
        }
        write(host, level, &batch);
        let done = at[0] > max[0];
        if done {
            force(host, level, min, max, false);
        }
        with(|s| {
            if let Some(w) = s.wipes.get_mut(i) {
                w.at = at;
                w.started = true;
                if done {
                    w.cell = -1;
                }
            }
            if done {
                if let Some(c) = s.cells.get_mut(&cell) {
                    c.state = FREE;
                    c.plan = None;
                    c.taken_nodes.clear();
                    s.dirty = true;
                }
            }
        });
    }
    with(|s| s.wipes.retain(|w| w.cell >= 0));
}

/// `InteriorManager.release`: o corpo acabou; quem esta dentro sai, os itens soltos vao para fora
/// e a celula e limpa aos poucos.
pub fn release(host: &mut dyn ServerHost, id: i32) {
    let Some(level) = level(&*host) else { return };
    let now = host.level("minecraft:overworld").and_then(|l| l.game_time(&*host)).unwrap_or(0);
    let Some((built, bounds, ret_dim, ret)) = with(|s| {
        let c = s.cells.get_mut(&id)?;
        if c.state == WIPING || c.state == FREE {
            return None;
        }
        let built = c.state == READY;
        let bounds = c.plan.as_ref().map(|p| (p.min, p.max)).unwrap_or_else(|| {
            let a = Cell::anchor(id);
            ([a[0] - 40, a[1] - 60, a[2] - 90], [a[0] + 260, a[1] + 60, a[2] + 90])
        });
        c.state = WIPING;
        s.dirty = true;
        s.builds.retain(|b| b.cell != id);
        s.signals.retain(|g| g.cell != id);
        Some((built, bounds, c.ret_dim.clone(), c.ret))
    }) else {
        return;
    };
    let _ = built;
    let (min, max) = bounds;
    // O bau esvazia (`clearContent`).
    if let Some(chests) = with(|s| s.cells.get(&id).and_then(|c| c.plan.as_ref().map(|p| p.chests.clone()))) {
        for c in chests {
            run_in(host, &format!("data merge block {} {} {} {{Items:[]}}", c[0], c[1], c[2]));
        }
    }
    for p in players_in(&*host, level) {
        let inside = with(|s| s.cells.get(&id).is_some_and(|c| c.contains(p.pos[0], p.pos[1], p.pos[2])));
        if inside {
            tell(host, p.ent, "message.rim.interior_lost", "gray", &[], true);
            exit(host, p.ent, Some(id), now);
        }
    }
    let area = format!(
        "x={},y={},z={},dx={},dy={},dz={}",
        min[0] - 4,
        min[1] - 4,
        min[2] - 4,
        max[0] - min[0] + 9,
        max[1] - min[1] + 9,
        max[2] - min[2] + 9
    );
    if host.level(&ret_dim).is_some() {
        run_in(
            host,
            &format!("execute as @e[type=item,{area}] in {ret_dim} run tp @s {:.2} {:.2} {:.2}", ret[0], ret[1] + 0.5, ret[2]),
        );
    }
    run_in(host, &format!("kill @e[type=!player,type=!item,{area}]"));
    with(|s| {
        s.wipes.retain(|w| w.cell != id);
        s.wipes.push(Wipe { cell: id, min, max, at: min, started: false });
    });
    save(host);
}

// ---- Dentro do corpo ------------------------------------------------------------------------

/// `breathe`: o ar de dentro e toxico; o capacete de hazmat protege e a bolsa de ar (pulmao) limpa.
fn breathe(host: &mut dyn ServerHost, p: &Inside, id: i32) {
    if !config::get().interior_toxic_air || p.creative || p.spectator {
        return;
    }
    let pid = p.ent.id();
    if helmet(host, p.ent) {
        with(|s| s.exposure.remove(&pid));
        return;
    }
    let lung = with(|s| s.cells.get(&id).and_then(|c| c.plan.as_ref().map(|pl| in_lung(pl, p.eye)))).unwrap_or(false);
    if lung {
        let (was, left) = with(|s| {
            let was = s.exposure.get(&pid).copied();
            let left = was.map(|w| w - 120);
            match left {
                Some(l) if l > 0 => {
                    s.exposure.insert(pid, l);
                }
                _ => {
                    s.exposure.remove(&pid);
                }
            }
            (was, left)
        });
        if let (Some(w), Some(l)) = (was, left) {
            if w >= 20 && l <= 0 {
                tell(host, p.ent, "message.rim.interior_clean_air", "aqua", &[], true);
            }
        }
        crate::server::cure(pid);
        return;
    }
    let breathed = with(|s| {
        let e = s.exposure.entry(pid).or_insert(0);
        *e += 20;
        *e
    });
    if breathed == 20 {
        tell(host, p.ent, "message.rim.interior_air", "green", &[], true);
    }
    if breathed % 40 == 0 {
        crate::server::poison(pid, 60, (breathed / 600).min(2));
    }
}

/// `inLung`: dentro da bolsa de ar (90% do raio).
pub fn in_lung(plan: &Plan, at: [f64; 3]) -> bool {
    plan.lungs.iter().any(|l| {
        let c = [l[0].floor() + 0.5, l[1].floor() + 0.5, l[2].floor() + 0.5];
        let r = l[3] * 0.9;
        d2(at, c) < r * r
    })
}

fn any_core_left(host: &dyn mod_api::Host, level: LevelRef, plan: &Plan) -> bool {
    plan.cores.iter().any(|c| level.is_loaded(host, *c) && block_is(host, level, *c, "rim:kaiju_brain_core"))
}

fn arc(host: &mut dyn ServerHost, who: EntityRef, from: [f64; 3], dir: [f64; 3], size: f32) {
    let to = [from[0] + dir[0], from[1] + dir[1], from[2] + dir[2]];
    let cmds = crate::cfx::make(0, |f| f.arc(from, to, size));
    crate::fx::show(host, who, &cmds);
}

fn gauss(s: &mut State) -> f64 {
    // Box-Muller.
    let u = s.rand().max(1e-9);
    let v = s.rand();
    (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
}

fn norm3(v: [f64; 3], len: f64) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    [v[0] / l * len, v[1] / l * len, v[2] / l * len]
}

/// `live`: o corpo ainda "vive" com alguem dentro: valvulas, coracao, raios do cerebro, tremores,
/// gas e os jatos dos respiros.
fn live(host: &mut dyn ServerHost, level: LevelRef, id: i32, inside: &[&Inside], now: i64) {
    if inside.is_empty() {
        return;
    }
    let Some(plan) = with(|s| s.cells.get(&id).and_then(|c| c.plan.clone())) else { return };
    let who = inside[0].ent;
    if now % 10 == 0 {
        for group in &plan.valves {
            valve(host, level, group, inside);
        }
    }
    if let Some(h) = plan.heart {
        let beat = now % 30;
        if (beat == 0 || beat == 7) && block_is(&*host, level, h, "rim:kaiju_heart") {
            let hp = center(h);
            sound(host, DIM, "rim:heartbeat", hp, if beat == 0 { 3.0 } else { 2.2 }, if beat == 0 { 0.55 } else { 0.5 });
            if beat == 0 {
                particle(host, DIM, BLUE_DUST_SMALL, hp, [2.5, 2.5, 2.5], 0.05, 12);
            }
        }
    }
    if let Some(b) = plan.brain {
        let roll = with(|s| s.int(35));
        if roll == 0 && any_core_left(&*host, level, &plan) {
            let from = center(b);
            let (mut dir, pick) = with(|s| {
                let g = [gauss(s), gauss(s) * 0.6, gauss(s)];
                let len = 4.0 + s.rand() * 5.0;
                let mut pick = None;
                for (i, p) in inside.iter().enumerate() {
                    if d2(p.pos, from) < 64.0 && s.int(3) == 0 {
                        pick = Some(i);
                    }
                }
                (norm3(g, len), pick)
            });
            if let Some(i) = pick {
                let p = inside[i];
                dir = [p.pos[0] - from[0], p.pos[1] + 1.0 - from[1], p.pos[2] - from[2]];
                let _ = p.ent.hurt(host, "minecraft:lightning_bolt", 3.0, None, None);
            }
            arc(host, who, from, dir, 0.6);
            let pitch = 1.7 + with(|s| s.rand()) as f32 * 0.3;
            sound(host, DIM, "minecraft:entity.lightning_bolt.impact", from, 0.6, pitch);
        }
    }
    if (now + id as i64 * 97) % 900 == 0 {
        for p in inside {
            let pitch = 0.5 + with(|s| s.rand()) as f32 * 0.2;
            sound(host, DIM, "rim:rumble", p.pos, 1.4, pitch);
            particle(host, DIM, "falling_dripstone_water", [p.pos[0], p.pos[1] + 4.0, p.pos[2]], [5.0, 1.0, 5.0], 0.0, 40);
            tell(host, p.ent, "message.rim.interior_quake", "dark_purple", &[], true);
        }
    }
    if now % 60 == 0 && !plan.spots.is_empty() {
        let pick = with(|s| s.int(inside.len() as i32)) as usize;
        let p = inside[pick];
        let near: Vec<P> = plan
            .spots
            .iter()
            .copied()
            .filter(|s| {
                let d = d2(center(*s), p.pos);
                d > 16.0 && d < 256.0
            })
            .collect();
        if !near.is_empty() {
            let s = near[with(|st| st.int(near.len() as i32)) as usize];
            let g = [s[0] as f64 + 0.5, s[1] as f64, s[2] as f64 + 0.5];
            particle(host, DIM, "sneeze", [g[0], g[1] + 0.3, g[2]], [0.6, 0.6, 0.6], 0.02, 30);
            particle(host, DIM, BLUE_DUST, [g[0], g[1] + 0.5, g[2]], [0.5, 0.8, 0.5], 0.0, 10);
            sound(host, DIM, "minecraft:block.bubble_column.upwards_ambient", g, 1.0, 0.5);
        }
    }
    vents(host, level, id, &plan, inside, now);
}

/// `valve`: o esfincter abre quando alguem chega perto e fecha (sem ninguem no meio) depois.
fn valve(host: &mut dyn ServerHost, level: LevelRef, group: &[P], inside: &[&Inside]) {
    if group.is_empty() {
        return;
    }
    let n = group.len() as f64;
    let c = [
        group.iter().map(|p| p[0] as f64).sum::<f64>() / n + 0.5,
        group.iter().map(|p| p[1] as f64).sum::<f64>() / n + 0.5,
        group.iter().map(|p| p[2] as f64).sum::<f64>() / n + 0.5,
    ];
    let reach = group.iter().map(|p| d2(center(*p), c)).fold(0.0, f64::max).sqrt() + 3.5;
    let reach = reach.max(5.5);
    let open = inside.iter().any(|p| d2(p.pos, c) < reach * reach);
    let want = with(|s| state_of(&*host, s, if open { B::Valve } else { B::Valve }));
    let (want_name, want) = if open { ("rim:kaiju_valve_open", with(|s| valve_open(&*host, s))) } else { ("rim:kaiju_valve", want) };
    let mut changed = false;
    for p in group {
        let Some(st) = level.block_state(&*host, *p) else { continue };
        let name = host.block_states().name(st.block()).map(|n| n.to_string()).unwrap_or_default();
        if (name == "rim:kaiju_valve" || name == "rim:kaiju_valve_open") && name != want_name {
            let blocked = !open && inside.iter().any(|q| {
                let f = [q.pos[0].floor() as i32, q.pos[1].floor() as i32, q.pos[2].floor() as i32];
                f == *p || [f[0], f[1] + 1, f[2]] == *p
            });
            if open || !blocked {
                if let Some(w) = want {
                    changed |= write(host, level, &[(*p, w)]) > 0;
                }
            }
        }
    }
    if changed {
        if open {
            sound(host, DIM, "minecraft:block.honey_block.slide", c, 1.3, 0.5);
        } else {
            sound(host, DIM, "minecraft:block.slime_block.fall", c, 1.3, 0.6);
        }
    }
}

fn valve_open(host: &dyn mod_api::Host, s: &mut State) -> Option<BlockState> {
    let states = host.block_states();
    states.key("rim:kaiju_valve_open").and_then(|k| states.default_state(k).ok()).or_else(|| state_of(host, s, B::Air))
}

/// `vents`: os respiros borbulham e sopram gas para cima (levanta e intoxica quem esta em cima).
fn vents(host: &mut dyn ServerHost, level: LevelRef, id: i32, plan: &Plan, inside: &[&Inside], now: i64) {
    if plan.vents.is_empty() {
        return;
    }
    if now % 20 == (id % 20) as i64 {
        for p in inside {
            if with(|s| s.int(5)) != 0 {
                continue;
            }
            let near: Vec<P> = plan
                .vents
                .iter()
                .copied()
                .filter(|v| {
                    let d = d2(center(*v), p.pos);
                    d > 9.0 && d < 576.0 && !with(|s| s.jets.contains_key(v))
                })
                .filter(|v| block_is(&*host, level, *v, "rim:kaiju_vent"))
                .collect();
            if !near.is_empty() {
                let v = near[with(|s| s.int(near.len() as i32)) as usize];
                with(|s| s.jets.insert(v, JET_TICKS));
                sound(host, DIM, "minecraft:block.bubble_column.whirlpool_inside", [v[0] as f64 + 0.5, v[1] as f64 + 1.0, v[2] as f64 + 0.5], 1.2, 0.5);
            }
        }
    }
    let reach: f64 = 9.0;
    for v in &plan.vents {
        let Some(left) = with(|s| s.jets.get(v).copied()) else { continue };
        let (x, y, z) = (v[0] as f64 + 0.5, v[1] as f64 + 1.05, v[2] as f64 + 0.5);
        if left > JET_BLOW {
            particle(host, DIM, "bubble_pop", [x, y, z], [0.35, 0.05, 0.35], 0.02, 3);
            particle(host, DIM, BLUE_DUST_SMALL, [x, y, z], [0.3, 0.05, 0.3], 0.0, 2);
        } else {
            if left == JET_BLOW {
                sound(host, DIM, "minecraft:block.lava.extinguish", [x, y, z], 2.0, 0.5);
                sound(host, DIM, "minecraft:block.bubble_column.upwards_ambient", [x, y, z], 1.5, 0.6);
            }
            let blowing = JET_BLOW - left;
            let top = reach.min(1.5 + blowing as f64 * 1.8);
            for i in 0..9 {
                let h = with(|s| s.rand()).sqrt() * top;
                let spread = 0.15 + h / reach * 0.7;
                particle(host, DIM, if i % 3 == 0 { BLUE_DUST } else { GAS }, [x, y + h, z], [spread, 0.25, spread], 0.0, 2);
            }
            particle(host, DIM, "sneeze", [x, y + 0.5, z], [0.2, 0.5, 0.2], 0.06, 2);
            for p in inside {
                if (p.pos[0] - x).abs() < 1.2 && (p.pos[2] - z).abs() < 1.2 && p.pos[1] > y - 0.2 && p.pos[1] < y + reach {
                    // `setDeltaMovement(y = max(y, 0,32))` + `fallDistance = 0`.
                    p.ent.run_command(host, "effect give @s minecraft:levitation 1 5 true", PermissionLevel::Gamemasters, true);
                    p.ent.run_command(host, "effect give @s minecraft:slow_falling 3 0 true", PermissionLevel::Gamemasters, true);
                    if left % 5 == 0 && !p.creative && !helmet(host, p.ent) {
                        crate::server::poison(p.ent.id(), 120, 1);
                    }
                }
            }
        }
        with(|s| {
            if left <= 1 {
                s.jets.remove(v);
            } else {
                s.jets.insert(*v, left - 1);
            }
        });
    }
}

/// `scan`: o que ja foi arrancado (tutano, couro, dentes, bolsas, nucleos do cerebro); o cerebro
/// tirado da o trofeu da especie, e 80% saqueado encerra o corpo quando todos saem.
fn scan(host: &mut dyn ServerHost, level: LevelRef, id: i32, inside: &[&Inside]) {
    let Some(plan) = with(|s| s.cells.get(&id).and_then(|c| c.plan.clone())) else { return };
    if plan.nodes.is_empty() {
        return;
    }
    let mut taken = with(|s| s.cells.get(&id).map(|c| c.taken_nodes.clone())).unwrap_or_default();
    if taken.len() != plan.nodes.len() {
        taken = vec![false; plan.nodes.len()];
    }
    let node_names = ["rim:kaiju_marrow", "rim:kaiju_hide_block", "rim:kaiju_tooth_block", "rim:kaiju_blue_sac", "rim:kaiju_brain_core"];
    let mut gone = 0;
    for (i, p) in plan.nodes.iter().enumerate() {
        if !taken[i] && level.is_loaded(&*host, *p) {
            let name = level.block_state(&*host, *p).and_then(|s| host.block_states().name(s.block()).ok().map(|n| n.to_string())).unwrap_or_default();
            if !node_names.contains(&name.as_str()) {
                taken[i] = true;
                let at = center(*p);
                particle(host, DIM, BLUE_DUST, at, [0.4, 0.4, 0.4], 0.0, 8);
                sound(host, DIM, "minecraft:entity.slime.squish", at, 0.8, 0.6);
            }
        }
        if taken[i] {
            gone += 1;
        }
    }
    let share = gone as f32 / plan.nodes.len() as f32;
    let (brain_taken, crest, rolled, species, body, category, looted) = with(|s| {
        let c = s.cells.get_mut(&id).unwrap();
        c.taken_nodes = taken;
        c.taken_share = share;
        s.dirty = true;
        (c.brain_taken, c.crest_given, c.trophy_rolled, c.species.clone(), c.body, c.category, c.looted)
    });
    if !brain_taken && !any_core_left(&*host, level, &plan) && plan.cores.iter().all(|c| level.is_loaded(&*host, *c)) {
        with(|s| s.cells.get_mut(&id).unwrap().brain_taken = true);
        for p in inside {
            tell(host, p.ent, "message.rim.interior_brain", "aqua", &[], true);
        }
        if !crest && !rolled && !plan.cores.is_empty() {
            let knifehead = species.starts_with("knifehead");
            let b = if body > 0.0 { body as f64 } else { 1.0 };
            let roll = with(|s| {
                let c = s.cells.get_mut(&id).unwrap();
                c.trophy_rolled = true;
                s.rand()
            });
            if let Some(prize) = trophy_of(&species) {
                if knifehead || roll < 0.35 + 0.3 * (b - 1.0) + 0.04 * category as f64 {
                    with(|s| s.cells.get_mut(&id).unwrap().crest_given = true);
                    let at = plan.cores[0];
                    run_in(host, &format!("summon item {} {} {} {{Item:{{id:\"{prize}\",count:1}},PickupDelay:10}}", at[0] as f64 + 0.5, at[1] as f64 + 0.5, at[2] as f64 + 0.5));
                    if !knifehead {
                        let name = format!("{{\"translate\":\"item.{}\"}}", prize.replace(':', "."));
                        for p in inside {
                            tell(host, p.ent, "message.rim.interior_trophy", "gold", std::slice::from_ref(&name), false);
                        }
                    }
                }
            }
        }
    }
    let brain_taken = with(|s| s.cells.get(&id).unwrap().brain_taken);
    if !looted && brain_taken && share >= LOOTED_SHARE {
        with(|s| s.cells.get_mut(&id).unwrap().looted = true);
        for p in inside {
            tell(host, p.ent, "message.rim.interior_looted", "gold", &[], false);
        }
    }
}

/// `ModItems.trophyOf`.
pub fn trophy_of(species: &str) -> Option<&'static str> {
    Some(match species.trim_end_matches("_3x") {
        "knifehead" => "rim:knifehead_crest",
        "leatherback" => "rim:leatherback_emp_organ",
        "otachi" => "rim:otachi_acid_sac",
        "raiju" => "rim:raiju_mandible",
        "scunner" => "rim:scunner_horn",
        "slattern" => "rim:slattern_crown",
        "karloff" => "rim:karloff_beak",
        "spineback" => "rim:spineback_quill",
        _ => return None,
    })
}

// ---- Nervos ---------------------------------------------------------------------------------

/// `wiring`/`wired`: se o sinal de um nervo chega ao fim da rede (mais perto, mais certo).
fn wiring(seed: i64, i: usize) -> f64 {
    let mut r = interior_gen::JRand::new(seed ^ (i as i64).wrapping_mul(-7046029254386353131));
    r.next_double()
}

fn wired(seed: i64, hops: i32, i: usize) -> bool {
    if hops < 0 {
        return false;
    }
    let chance = if hops <= 1 {
        0.95
    } else if hops <= 3 {
        0.7
    } else if hops <= 6 {
        0.5
    } else {
        0.35
    };
    wiring(seed, i) < chance
}

/// `nerveFired`: pisaram num nervo. O sinal corre pela rede ate o cerebro (ou acaba antes e solta
/// gas por perto).
fn nerve_fired(host: &mut dyn ServerHost, level: LevelRef, pos: P, culprit: Option<u32>, now: i64) {
    let Some((id, plan, seed)) = with(|s| {
        let id = cell_at(s, pos[0] as f64, pos[1] as f64, pos[2] as f64)?;
        let c = s.cells.get(&id)?;
        (c.state == READY).then(|| (id, c.plan.clone(), c.seed))
    }) else {
        return;
    };
    let Some(plan) = plan else { return };
    let Some(i) = plan.nerves.iter().position(|n| *n == pos) else { return };
    let rested = with(|s| s.nerve_rest.get(&pos).is_none_or(|t| *t <= now));
    if !rested {
        return;
    }
    with(|s| s.nerve_rest.insert(pos, now + 80));
    let at = center(pos);
    sound(host, DIM, "minecraft:entity.slime.squish", at, 1.0, 0.5);
    particle(host, DIM, BLUE_DUST_SMALL, at, [0.3, 0.3, 0.3], 0.02, 6);
    let hops = plan.nerve_hops[i];
    let left = if hops < 0 {
        0
    } else if wired(seed, hops, i) {
        i32::MAX
    } else {
        1 + ((wiring(seed, i) * 1000.0) as i32) % 3
    };
    if left == 0 {
        hazard(host, level, id, &plan, at, true);
    } else {
        send(host, id, &plan, i, left, culprit, now);
    }
    let _ = level;
}

fn send(host: &mut dyn ServerHost, id: i32, plan: &Plan, from: usize, left: i32, culprit: Option<u32>, now: i64) {
    let a = center(plan.nerves[from]);
    let next = plan.nerve_next[from];
    let b = if next >= 0 {
        center(plan.nerves[next as usize])
    } else if let Some(g) = plan.guardian {
        [g[0], g[1] + 2.0, g[2]]
    } else {
        plan.brain.map(center).unwrap_or(a)
    };
    let ticks = ((d2(a, b).sqrt() / 1.6).ceil() as i32).max(6);
    run_in(
        host,
        &format!(
            "particle vibration{{destination:{{type:\"block\",pos:[{},{},{}]}},arrival_in_ticks:{ticks}}} {:.2} {:.2} {:.2} 0 0 0 0 1 force",
            b[0].floor() as i32,
            b[1].floor() as i32,
            b[2].floor() as i32,
            a[0],
            a[1],
            a[2]
        ),
    );
    with(|s| s.signals.push(Signal { cell: id, next, left, culprit, arrives: now + ticks as i64 }));
}

fn signals(host: &mut dyn ServerHost, level: LevelRef, now: i64) {
    let due: Vec<Signal> = with(|s| {
        let mut due = Vec::new();
        let mut keep = Vec::new();
        for g in s.signals.drain(..) {
            if g.arrives <= now {
                due.push(g);
            } else {
                keep.push(g);
            }
        }
        s.signals = keep;
        due
    });
    for g in due {
        let Some(plan) = with(|s| s.cells.get(&g.cell).filter(|c| c.state == READY).and_then(|c| c.plan.clone())) else { continue };
        if g.next < 0 {
            reached(host, level, g.cell, &plan, g.culprit);
            continue;
        }
        let np = plan.nerves[g.next as usize];
        if !block_is(&*host, level, np, "rim:kaiju_nerve") {
            continue;
        }
        let at = center(np);
        sound(host, DIM, "minecraft:block.sculk_sensor.clicking", at, 1.0, 0.8);
        with(|s| s.nerve_rest.insert(np, now + 80));
        let left = if g.left == i32::MAX { g.left } else { g.left - 1 };
        if left <= 0 {
            hazard(host, level, g.cell, &plan, at, true);
        } else {
            if with(|s| s.int(6)) == 0 {
                hazard(host, level, g.cell, &plan, at, false);
            }
            send(host, g.cell, &plan, g.next as usize, left, g.culprit, now);
        }
    }
}

/// `reached`: o sinal chegou ao fim. O ovo guardiao nao foi portado, entao o cerebro (se ainda tem
/// nucleo) responde com descargas em quem esta a ate 14 blocos.
fn reached(host: &mut dyn ServerHost, level: LevelRef, id: i32, plan: &Plan, _culprit: Option<u32>) {
    let Some(b) = plan.brain else { return };
    if !any_core_left(&*host, level, plan) {
        return;
    }
    let from = center(b);
    let inside: Vec<Inside> = players_in(&*host, level).into_iter().filter(|p| with(|s| s.cells.get(&id).is_some_and(|c| c.contains(p.pos[0], p.pos[1], p.pos[2])))).collect();
    let Some(who) = inside.first().map(|p| p.ent) else { return };
    for _ in 0..5 {
        let dir = with(|s| {
            let g = [gauss(s), gauss(s) * 0.6, gauss(s)];
            let len = 5.0 + s.rand() * 6.0;
            norm3(g, len)
        });
        arc(host, who, from, dir, 0.8);
    }
    sound(host, DIM, "minecraft:entity.lightning_bolt.thunder", from, 1.2, 1.6);
    for p in &inside {
        if d2(p.pos, from) < 196.0 {
            let _ = p.ent.hurt(host, "minecraft:lightning_bolt", 4.0, None, None);
        }
    }
}

/// `hazard`: um respiro perto sopra (ou, sem respiro, uma bolsa de Kaiju Blue estoura).
fn hazard(host: &mut dyn ServerHost, level: LevelRef, id: i32, plan: &Plan, at: [f64; 3], sure: bool) {
    let mut best: Option<P> = None;
    let mut bd = 14.0f64 * 14.0;
    for v in &plan.vents {
        let d = d2(center(*v), at);
        if d < bd && !with(|s| s.jets.contains_key(v)) && block_is(&*host, level, *v, "rim:kaiju_vent") {
            bd = d;
            best = Some(*v);
        }
    }
    let coin = with(|s| s.int(2) == 0);
    match best {
        Some(v) if sure || coin => {
            with(|s| s.jets.insert(v, JET_TICKS));
            sound(host, DIM, "minecraft:block.bubble_column.whirlpool_inside", [v[0] as f64 + 0.5, v[1] as f64 + 1.0, v[2] as f64 + 0.5], 1.4, 0.5);
        }
        _ => pop(host, level, id, at),
    }
}

/// `pop`: a bolsa azul mais perto estoura em gas (ou o gas sai da parede).
fn pop(host: &mut dyn ServerHost, level: LevelRef, id: i32, at: [f64; 3]) {
    let r = 7;
    let c = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    let mut sac: Option<P> = None;
    'find: for x in -r..=r {
        for y in -2..=r {
            for z in -r..=r {
                let q = [c[0] + x, c[1] + y, c[2] + z];
                if block_is(&*host, level, q, "rim:kaiju_blue_sac") {
                    sac = Some(q);
                    break 'find;
                }
            }
        }
    }
    let burst = if let Some(q) = sac {
        let air = with(|s| state_of(&*host, s, B::Air));
        set(host, level, q, air);
        let b = center(q);
        spill(host, level, [b[0], b[1] - 0.5, b[2]], 1.5, 3);
        b
    } else {
        let mut burst = None;
        for _ in 0..8 {
            let dir = with(|s| norm3([gauss(s), gauss(s) * 0.5 + 0.3, gauss(s)], 1.0));
            let mut d = 1.0;
            while d < r as f64 {
                let p = [at[0] + dir[0] * d, at[1] + dir[1] * d, at[2] + dir[2] * d];
                let bp = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
                let solid = level.block_state(&*host, bp).is_some_and(|s| host.block_states().is_air(s) != Some(true));
                if solid {
                    let k = (d - 0.6).max(0.5);
                    burst = Some([at[0] + dir[0] * k, at[1] + dir[1] * k, at[2] + dir[2] * k]);
                    break;
                }
                d += 0.5;
            }
            if burst.is_some() {
                break;
            }
        }
        burst.unwrap_or([at[0], at[1] + 1.0, at[2]])
    };
    sound(host, DIM, "minecraft:block.slime_block.break", burst, 1.8, 0.55);
    sound(host, DIM, "minecraft:block.bubble_column.upwards_ambient", burst, 1.4, 0.7);
    particle(host, DIM, GAS, burst, [0.9, 0.7, 0.9], 0.0, 30);
    particle(host, DIM, BLUE_DUST, burst, [0.6, 0.6, 0.6], 0.05, 20);
    particle(host, DIM, "sneeze", burst, [0.5, 0.5, 0.5], 0.08, 12);
    let reach = 4.5;
    for p in players_in(&*host, level) {
        if d2(p.pos, burst) > reach * reach * 3.0 || (p.pos[0] - burst[0]).abs() > reach || (p.pos[2] - burst[2]).abs() > reach || (p.pos[1] - burst[1]).abs() > reach + 1.8 {
            continue;
        }
        if !helmet(host, p.ent) {
            crate::server::poison(p.ent.id(), 140, 0);
        }
        if let Some(lv) = host.living(p.ent) {
            let dx = p.pos[0] - burst[0];
            let dz = p.pos[2] - burst[2];
            let l = (dx * dx + dz * dz).sqrt().max(1e-3);
            let _ = lv.knockback(host, 0.45, [-dx / l, -dz / l]);
        }
    }
    let _ = id;
}

/// `KaijuBluePuddleBlock.spill`: pocas de Kaiju Blue no chao em volta (nao no interior: so onde ha
/// chao com ar em cima).
pub fn spill(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], radius: f64, attempts: i32) -> i32 {
    if !config::get().blue_spills {
        return 0;
    }
    let puddle = {
        let states = host.block_states();
        states.key("rim:kaiju_blue").and_then(|k| states.default_state(k).ok())
    };
    let Some(puddle) = puddle else { return 0 };
    let mut placed = 0;
    for _ in 0..attempts {
        let (a, r) = with(|s| (s.rand() * std::f64::consts::TAU, s.rand().sqrt() * radius));
        let x = (at[0] + a.cos() * r).floor() as i32;
        let z = (at[2] + a.sin() * r).floor() as i32;
        // Desce do ponto ate achar chao (o mapa de altura nao serve dentro do corpo).
        let mut y = (at[1] + 3.0).floor() as i32;
        let bottom = y - 12;
        while y > bottom {
            let here = level.block_state(&*host, [x, y, z]);
            let below = level.block_state(&*host, [x, y - 1, z]);
            let air = here.is_some_and(|s| host.block_states().is_air(s) == Some(true));
            let floor = below.is_some_and(|s| host.block_states().is_air(s) != Some(true)) && !block_is(&*host, level, [x, y - 1, z], "rim:kaiju_blue") && !block_is(&*host, level, [x, y - 1, z], "rim:kaiju_blue_pool");
            if air && floor {
                // Fora do interior a dimensao esta em uso (vizinhos avisados); dentro, so `edit_blocks`.
                let done = level.set_block(host, [x, y, z], puddle, mod_api::BlockUpdateFlags::CLIENTS | mod_api::BlockUpdateFlags::NEIGHBORS).unwrap_or(false)
                    || write(host, level, &[([x, y, z], puddle)]) > 0;
                if done {
                    placed += 1;
                }
                break;
            }
            y -= 1;
        }
    }
    placed
}

/// `KaijuBluePuddleBlock.entityInside` / `KaijuBlueFluidBlock.entityInside`: quem pisa na poca ou
/// entra no Kaiju Blue ganha toxicidade (200 ticks), que sobe de nivel se ja estava forte.
fn blue_contact(host: &mut dyn ServerHost) {
    for dim in ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end", DIM] {
        let Some(level) = host.level(dim) else { continue };
        let mut hit = Vec::new();
        for p in players_in(&*host, level) {
            if p.spectator || p.creative {
                continue;
            }
            let feet = [p.pos[0].floor() as i32, p.pos[1].floor() as i32, p.pos[2].floor() as i32];
            let body = [feet[0], feet[1] + 1, feet[2]];
            let wet = [feet, body].iter().any(|q| block_is(&*host, level, *q, "rim:kaiju_blue") || block_is(&*host, level, *q, "rim:kaiju_blue_pool"));
            if wet {
                hit.push(p.ent.id());
            }
        }
        for id in hit {
            crate::server::poison_stack(id);
        }
    }
}

/// `InteriorManager.nearestRare`: o bloco raro (perola, implante, minerio precursor) ainda no
/// lugar mais perto de `at`, dentro da celula onde esta. Devolve a posicao e o id do bloco.
pub fn nearest_rare(host: &dyn mod_api::Host, at: [f64; 3]) -> Option<(P, String)> {
    let level = level(host)?;
    let rares: Vec<P> = with(|s| {
        s.cells.get(&Cell::id_at(at[0])).filter(|c| c.contains(at[0], at[1], at[2])).and_then(|c| c.plan.as_ref()).map(|p| p.rares.clone())
    })?;
    let mut best: Option<(f64, P, String)> = None;
    for p in rares {
        let Some(name) = level.block_state(host, p).and_then(|s| host.block_states().name(s.block()).ok().map(|n| n.to_string())) else { continue };
        if !matches!(name.as_str(), "rim:kaiju_pearl" | "rim:kaiju_precursor_implant" | "rim:kaiju_precursor_ore") {
            continue;
        }
        let d = d2(center(p), at);
        if best.as_ref().map_or(true, |b| d < b.0) {
            best = Some((d, p, name));
        }
    }
    best.map(|b| (b.1, b.2))
}
