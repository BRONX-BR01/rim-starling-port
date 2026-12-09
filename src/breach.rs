//! As invasoes do original (`BreachManager`, `KaijuEvents`, `WarningSirens`): de tempos em tempos
//! a LOCCENT detecta um Kaiju (alerta com titulo, rumo e distancia, alarme e sirene), a sirene
//! repete ate ele surgir no mar a 70-160 blocos de um jogador (ou rompendo o chao, se nao houver
//! mar), ele nada ate a costa (`landfallTarget`) e enfrenta os Jaegers. Quando todos os Kaiju do
//! evento morrem (ou recuam), "All clear" e o proximo evento e marcado.
//!
//! O que fica de fora: a estrutura fisica da Fenda (`BreachStructure`, a guarnicao, a carga que a
//! sela e o guardiao), a defesa das vilas e o relatorio de estragos. A Fenda existe aqui so como um
//! ponto no oceano profundo, que da a direcao de onde os Kaiju vem (como no original).

use std::collections::HashMap;
use std::sync::Mutex;

use mod_api::{AttachmentCodec, AttachmentError, AttachmentKey, BlockMetadata, EntityRef, Holder, HostBlockStates, LevelRef, ServerHost, Tag};

use crate::config;

/// O lado do Kaiju: de onde veio, para onde vai, o surgir e o recuo (`KaijuEntity`:
/// `homePos`, `landfallTarget`, `STATE_EMERGING`, `STATE_RETREATING`).
#[derive(Clone, Debug, Default)]
pub struct Sea {
    pub home: Option<[f64; 3]>,
    pub landfall: Option<[f64; 3]>,
    /// Ticks surgindo (`emergeTicks`); `None` = ja surgiu.
    pub emerge: Option<i32>,
    /// Ticks recuando (`retreatTicks`); `None` = nao recua.
    pub retreat: Option<i32>,
    /// Ticks sem jogador a 128 blocos (`noPlayerTicks`).
    pub no_player: i32,
    pub wander: Option<[f64; 3]>,
    /// Velocidade vertical do nado (`getDeltaMovement().y`).
    pub vy: f64,
    pub started: bool,
}

/// `GiantKaiju.Spec.water(lurk, swimFaster, wade)`: quanto mais rapido nada.
pub fn swim_faster(species: &str) -> f64 {
    match species {
        "otachi" => 1.8,
        "raiju" => 2.0,
        "slattern" => 1.4,
        "leatherback" | "scunner" => 1.5,
        _ => 1.6,
    }
}

/// `KaijuSpecies.register`: categoria e peso de cada especie.
pub const ROSTER: [(&str, i32, i32); 8] = [
    ("karloff", 1, 10),
    ("spineback", 2, 10),
    ("knifehead", 3, 10),
    ("leatherback", 4, 10),
    ("otachi", 4, 10),
    ("raiju", 4, 9),
    ("scunner", 4, 9),
    ("slattern", 5, 10),
];

pub fn category_of(species: &str) -> i32 {
    ROSTER.iter().find(|r| r.0 == species).map_or(1, |r| r.1)
}

const NUMERAL: [&str; 6] = ["", "I", "II", "III", "IV", "V"];
const COLOR: [&str; 6] = ["gray", "gray", "aqua", "blue", "light_purple", "dark_red"];

/// O que fica salvo no mundo (`RimWorldData`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub next_event: i64,
    pub events_completed: i32,
    pub breach: Option<[i32; 3]>,
}

pub fn saved_codec() -> AttachmentCodec<Saved> {
    AttachmentCodec {
        encode: |s, _| {
            let mut c: Vec<(mod_api::JavaString, Tag)> = vec![("Next".into(), Tag::Long(s.next_event)), ("Done".into(), Tag::Int(s.events_completed))];
            if let Some(b) = s.breach {
                c.push(("BreachX".into(), Tag::Int(b[0])));
                c.push(("BreachY".into(), Tag::Int(b[1])));
                c.push(("BreachZ".into(), Tag::Int(b[2])));
            }
            Ok(Some(c.into_iter().collect()))
        },
        decode: |saved, _| {
            let long = |k: &str| match saved.get(&k.into()) {
                Some(Tag::Long(n)) => Some(*n),
                Some(Tag::Int(n)) => Some(*n as i64),
                _ => None,
            };
            let next_event = long("Next").ok_or(AttachmentError::Decode)?;
            let events_completed = long("Done").unwrap_or(0) as i32;
            let breach = match (long("BreachX"), long("BreachY"), long("BreachZ")) {
                (Some(x), Some(y), Some(z)) => Some([x as i32, y as i32, z as i32]),
                _ => None,
            };
            Ok(Saved { next_event, events_completed, breach })
        },
    }
}

#[derive(Default)]
struct Data {
    /// O mundo destes dados: abrir outro mundo recomeca do zero (e relê o salvo).
    world: Option<LevelRef>,
    loaded: bool,
    saved: Saved,
    /// 0 calmo, 1 alerta, 2 Kaiju ativos.
    phase: u8,
    pending_spawn: Option<[i32; 3]>,
    pending_target: Option<[i32; 3]>,
    pending_category: i32,
    pending_inland: bool,
    pending_double: bool,
    active: Vec<u32>,
    /// Categoria de cada Kaiju ativo (para o aviso na tela).
    cats: HashMap<u32, i32>,
    missing: i32,
    rng: u64,
}

static DATA: Mutex<Option<Data>> = Mutex::new(None);
static KEY: Mutex<Option<AttachmentKey<Saved>>> = Mutex::new(None);
static SEEDS: Mutex<Option<HashMap<u32, Sea>>> = Mutex::new(None);

pub fn set_key(k: AttachmentKey<Saved>) {
    *KEY.lock().unwrap() = Some(k);
}

/// O Kaiju recem-nascido do evento pega o seu `Sea` no primeiro tick.
pub fn take_seed(id: u32) -> Option<Sea> {
    SEEDS.lock().unwrap().as_mut()?.remove(&id)
}

fn with<R>(f: impl FnOnce(&mut Data) -> R) -> R {
    let mut g = DATA.lock().unwrap();
    let d = g.get_or_insert_with(|| Data { saved: Saved { next_event: -1, ..Saved::default() }, rng: 0x9E37_79B9_7F4A_7C15, ..Data::default() });
    f(d)
}

impl Data {
    fn next(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64
    }
    fn int(&mut self, n: i32) -> i32 {
        ((self.next() * n.max(1) as f64) as i32).min(n.max(1) - 1)
    }
}

fn save(host: &mut dyn ServerHost) {
    let Some(key) = KEY.lock().unwrap().clone() else { return };
    let s = with(|d| d.saved.clone());
    let _ = key.set(host, Holder::Level, s);
}

fn load(host: &mut dyn ServerHost, now: i64) {
    if with(|d| d.loaded) {
        return;
    }
    let key = KEY.lock().unwrap().clone();
    let got = key.and_then(|k| k.get_existing(host, Holder::Level, |v| v.cloned()).ok().flatten());
    with(|d| {
        d.loaded = true;
        d.rng ^= (now as u64).wrapping_mul(0x2545_F491_4F6C_DD1D) | 1;
        if let Some(s) = got {
            d.saved = s;
        }
    });
}

struct Player {
    ent: EntityRef,
    pos: [f64; 3],
}

fn players(host: &dyn mod_api::Host, level: LevelRef) -> Vec<Player> {
    let mut out = Vec::new();
    let _ = level.visit_online_players(host, &mut |p| {
        if p.is_spectator(host) != Some(true) {
            if let Some(pos) = p.entity().position(host) {
                out.push(Player { ent: p.entity(), pos });
            }
        }
        std::ops::ControlFlow::Continue(())
    });
    out
}

fn overworld(host: &dyn mod_api::Host) -> Option<LevelRef> {
    host.level("minecraft:overworld")
}

fn run(host: &mut dyn ServerHost, line: &str) {
    host.commands().run_command(line);
}

fn cat_json(cat: i32) -> String {
    let c = cat.clamp(1, 5) as usize;
    format!("{{\"translate\":\"category.rim.kaiju\",\"with\":[\"{}\"],\"color\":\"{}\"}}", NUMERAL[c], COLOR[c])
}

/// `bearing`: o rumo (N, NE...) de `from` para `to`.
pub fn bearing(from: [f64; 3], to: [i32; 3]) -> &'static str {
    let dx = to[0] as f64 + 0.5 - from[0];
    let dz = to[2] as f64 + 0.5 - from[2];
    let deg = (dx.atan2(-dz).to_degrees() + 360.0) % 360.0;
    const N: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    N[((deg / 45.0).round() as usize) % 8]
}

fn is_water(host: &dyn mod_api::Host, level: LevelRef, p: [i32; 3]) -> bool {
    level.fluid_state(host, p).is_some_and(|f| !f.is_empty())
        && level.block_state(host, p).and_then(|s| host.block_states().name(s.block()).map(|n| n != "minecraft:lava").ok()).unwrap_or(false)
}

fn sea_level(host: &dyn mod_api::Host, level: LevelRef) -> i32 {
    level.sea_level(host).unwrap_or(63)
}

/// `level.getHeight(MOTION_BLOCKING*, x, z)`: o primeiro y livre acima da coluna.
pub fn height(host: &dyn mod_api::Host, level: LevelRef, x: i32, z: i32, kind: mod_api::Heightmap) -> Option<i32> {
    let mut out = None;
    let _ = level.visit_surface_heights(host, &[(x, z)], kind, &mut |_, h| {
        out = h;
        std::ops::ControlFlow::Break(())
    });
    out
}

/// `findSeaFloor`: desce da linha do mar ate sair da agua.
pub fn find_sea_floor(host: &dyn mod_api::Host, level: LevelRef, x: i32, z: i32) -> i32 {
    let mut y = sea_level(host, level) - 1;
    let min = level.height(host).map_or(-64, |h| h.0);
    while y > min && level.fluid_state(host, [x, y, z]).is_some_and(|f| !f.is_empty()) {
        y -= 1;
    }
    y
}

/// `openWater`: agua na linha do mar no centro e a `r` blocos nos 4 lados, sem nada acima.
fn open_water(host: &dyn mod_api::Host, level: LevelRef, x: i32, z: i32, sea: i32, r: i32) -> bool {
    for o in [[0, 0], [r, 0], [-r, 0], [0, r], [0, -r]] {
        let p = [x + o[0], sea, z + o[1]];
        if !level.is_loaded(host, p) || !is_water(host, level, p) {
            return false;
        }
        if height(host, level, p[0], p[2], mod_api::Heightmap::MotionBlocking).is_some_and(|h| h > sea + 1) {
            return false;
        }
    }
    true
}

/// `findOceanSpawn`: 120 tentativas a 100-160 (depois 70-125) blocos, puxadas para o lado da
/// Fenda; agua aberta com 9+ de fundo em bioma de oceano (ou 14+ em qualquer um).
fn find_ocean_spawn(host: &dyn mod_api::Host, level: LevelRef, around: [f64; 3], breach: Option<[i32; 3]>, d: &mut Data) -> Option<[i32; 3]> {
    let base = match breach {
        Some(b) => (b[2] as f64 - around[2]).atan2(b[0] as f64 - around[0]),
        None => d.next() * std::f64::consts::TAU,
    };
    let sea = sea_level(host, level) - 1;
    for attempt in 0..120 {
        let spread = if breach.is_some() && attempt % 60 < 40 { 0.9 } else { std::f64::consts::PI };
        let a = base + (d.next() * 2.0 - 1.0) * spread;
        let dist = if attempt < 60 { 100.0 + d.next() * 60.0 } else { 70.0 + d.next() * 55.0 };
        let x = (around[0] + a.cos() * dist).floor() as i32;
        let z = (around[2] + a.sin() * dist).floor() as i32;
        let column = [x, sea, z];
        if level.is_loaded(host, column) && is_water(host, level, column) && open_water(host, level, x, z, sea, 12) {
            let depth = sea - find_sea_floor(host, level, x, z);
            if depth >= 9 {
                let ocean = level
                    .biome_at(host, column)
                    .and_then(|b| level.biome_in_tag(host, &b, "minecraft:is_ocean"))
                    .unwrap_or(false);
                if ocean || depth >= 14 {
                    return Some(column);
                }
            }
        }
    }
    None
}

/// `wild`: chao natural (terra, areia, pedra, troncos, folhas, neve, gelo, terracota, agua) no
/// centro e nos 8 pontos a `r` blocos: nada de construcoes.
fn wild(host: &dyn mod_api::Host, level: LevelRef, x: i32, z: i32, r: i32) -> bool {
    const NATURAL: [&str; 9] = ["minecraft:dirt", "minecraft:sand", "minecraft:base_stone_overworld", "minecraft:logs", "minecraft:leaves", "minecraft:snow", "minecraft:ice", "minecraft:terracotta", "minecraft:mineable/shovel"];
    let tags: Vec<_> = NATURAL
        .iter()
        .filter_map(|n| mod_api::Identifier::parse(n).ok().and_then(|id| host.tags().key(&id)).map(|k| k.typed::<mod_api::BlockKey>()))
        .collect();
    for o in [[0, 0], [r, 0], [-r, 0], [0, r], [0, -r], [r, r], [-r, -r], [r, -r], [-r, r]] {
        let (px, pz) = (x + o[0], z + o[1]);
        if !level.is_loaded(host, [px, 0, pz]) {
            return false;
        }
        let Some(h) = height(host, level, px, pz, mod_api::Heightmap::MotionBlockingNoLeaves) else { return false };
        let top = [px, h - 1, pz];
        let Some(s) = level.block_state(host, top) else { return false };
        let name = host.block_states().name(s.block()).unwrap_or_default().to_string();
        let natural = tags.iter().any(|t| s.is_in_tag(host.tags(), *t) == Some(true))
            || matches!(name.as_str(), "minecraft:gravel" | "minecraft:clay" | "minecraft:sandstone")
            || level.fluid_state(host, top).is_some_and(|f| !f.is_empty());
        if !natural {
            return false;
        }
    }
    true
}

/// `findInlandSpawn`: 60 tentativas a 90-140 (depois 70-110) blocos, em chao natural.
fn find_inland_spawn(host: &dyn mod_api::Host, level: LevelRef, around: [f64; 3], d: &mut Data) -> Option<[i32; 3]> {
    let sea = sea_level(host, level);
    for attempt in 0..60 {
        let a = d.next() * std::f64::consts::TAU;
        let dist = if attempt < 40 { 90.0 + d.next() * 50.0 } else { 70.0 + d.next() * 40.0 };
        let x = (around[0] + a.cos() * dist).floor() as i32;
        let z = (around[2] + a.sin() * dist).floor() as i32;
        if level.is_loaded(host, [x, sea, z]) {
            let Some(y) = height(host, level, x, z, mod_api::Heightmap::MotionBlockingNoLeaves) else { continue };
            if level.fluid_state(host, [x, y - 1, z]).is_some_and(|f| f.is_empty()) && wild(host, level, x, z, 12) {
                return Some([x, y, z]);
            }
        }
    }
    None
}

/// `chooseCategory`: a categoria sobe com os eventos vencidos.
pub fn choose_category(events: i32, roll: f64) -> i32 {
    let w: [i32; 5] = match events {
        0 => [100, 0, 0, 0, 0],
        1 => [60, 40, 0, 0, 0],
        2 => [10, 60, 30, 0, 0],
        3 | 4 => [0, 30, 60, 10, 0],
        5..=7 => [0, 5, 45, 45, 5],
        _ => [0, 0, 25, 55, 20],
    };
    let total: i32 = w.iter().sum();
    let mut r = (roll * total as f64) as i32;
    for (i, wi) in w.iter().enumerate() {
        r -= wi;
        if r < 0 {
            return i as i32 + 1;
        }
    }
    1
}

/// `pickSpecies`: uma especie da categoria (pelo peso), ou da mais perto que tiver.
pub fn pick_species(category: i32, roll: f64) -> Option<&'static str> {
    for offset in 0..5 {
        for sign in [-1, 1] {
            let c = category + offset * sign;
            if !(1..=5).contains(&c) {
                continue;
            }
            let list: Vec<_> = ROSTER.iter().filter(|r| r.1 == c).collect();
            if !list.is_empty() {
                let total: i32 = list.iter().map(|r| r.2).sum();
                let mut r = (roll * total as f64) as i32;
                for s in &list {
                    r -= s.2;
                    if r < 0 {
                        return Some(s.0);
                    }
                }
                return Some(list[0].0);
            }
            if offset == 0 {
                break;
            }
        }
    }
    None
}

/// `intervalTicks`: de 2,5 dias (no comeco) a 0,8 dia (depois de 8 eventos), +-15%.
fn interval_ticks(events: i32, roll: f64) -> i64 {
    let cfg = config::get();
    let t = (events as f64 / 8.0).min(1.0);
    let days = cfg.max_interval_days + (cfg.min_interval_days - cfg.max_interval_days) * t;
    ((days * (0.85 + roll * 0.3)) * 24000.0) as i64
}

/// `ensureBreach`: a Fenda fica no oceano profundo mais perto de um ponto a 700 blocos.
fn ensure_breach(host: &mut dyn ServerHost, level: LevelRef, near: [f64; 3]) {
    if with(|d| d.saved.breach.is_some()) {
        return;
    }
    let a = with(|d| d.next()) * std::f64::consts::TAU;
    let probe = [(near[0] + a.cos() * 700.0) as i32, 64, (near[2] + a.sin() * 700.0) as i32];
    let search = mod_api::BiomeSearch::new(probe, 2400, 48, 64);
    let found = level
        .find_closest_biome(&*host, "minecraft:deep_ocean", search)
        .or_else(|| level.find_closest_biome(&*host, "minecraft:ocean", search))
        .map(|r| r.position)
        .unwrap_or(probe);
    let sea = sea_level(&*host, level) - 1;
    with(|d| d.saved.breach = Some([found[0], sea, found[2]]));
    save(host);
}

/// `BreachManager.tick`.
pub fn tick(host: &mut dyn ServerHost) {
    let Some(level) = overworld(&*host) else { return };
    let Some(now) = level.game_time(&*host) else { return };
    if with(|d| d.world != Some(level)) {
        *DATA.lock().unwrap() = None;
        with(|d| d.world = Some(level));
    }
    load(host, now);
    let cfg = config::get();
    if now % 20 == 0 {
        sync_threat(host, level, now);
    }
    if with(|d| d.phase == 2) && now % 40 == 0 {
        check_active(host, level, now);
    }
    if !cfg.events || level.difficulty(&*host) == Some("peaceful") || players(&*host, level).is_empty() {
        return;
    }
    if with(|d| d.saved.next_event < 0) {
        with(|d| d.saved.next_event = now + (cfg.first_event_days * 24000.0) as i64);
        save(host);
    }
    let lead = cfg.alert_lead_seconds as i64 * 20;
    let (phase, next) = with(|d| (d.phase, d.saved.next_event));
    if phase == 0 && now >= next - lead {
        begin_alert(host, level, now, false, 0);
    } else if phase == 1 {
        let remaining = next - now;
        if remaining > 0 && remaining % 400 == 0 {
            siren_pulse(host, level);
        }
        if now >= next {
            spawn_event(host, level, now);
        }
    }
}

/// `beginAlert`: escolhe o jogador, a categoria e o lugar; LOCCENT avisa.
pub fn begin_alert(host: &mut dyn ServerHost, level: LevelRef, now: i64, forced: bool, category: i32) -> bool {
    let ps = players(&*host, level);
    if ps.is_empty() {
        with(|d| d.saved.next_event = now + 1200);
        return false;
    }
    let pick = with(|d| d.int(ps.len() as i32)) as usize;
    let target = ps[pick].pos;
    ensure_breach(host, level, target);
    let cfg = config::get();
    let fighters = ps.len() as i32;
    let ok = with(|d| {
        let breach = d.saved.breach;
        let mut category = if forced && category > 0 { category } else { choose_category(d.saved.events_completed, d.next()) };
        category = category.clamp(1, 5);
        let mut inland = false;
        let spawn = match find_ocean_spawn(&*host, level, target, breach, d) {
            Some(s) => s,
            None => {
                if !cfg.allow_inland && !forced {
                    d.saved.next_event = now + 2400;
                    return false;
                }
                inland = true;
                match find_inland_spawn(&*host, level, target, d) {
                    Some(s) => s,
                    None => {
                        d.saved.next_event = now + 1200;
                        return false;
                    }
                }
            }
        };
        d.phase = 1;
        d.pending_spawn = Some(spawn);
        d.pending_target = Some([target[0].floor() as i32, target[1].floor() as i32, target[2].floor() as i32]);
        d.pending_category = category;
        d.pending_inland = inland;
        d.pending_double = d.saved.events_completed >= 5 && fighters >= 2 && d.next() < cfg.double_event_chance;
        let lead = cfg.alert_lead_seconds as i64 * 20;
        d.saved.next_event = if forced { now + lead.min(200) } else { d.saved.next_event.max(now + lead) };
        true
    });
    save(host);
    if ok {
        announce_alert(host, level);
    }
    ok
}

fn announce_alert(host: &mut dyn ServerHost, level: LevelRef) {
    let (spawn, cat, inland, double) = with(|d| (d.pending_spawn, d.pending_category, d.pending_inland, d.pending_double));
    let Some(spawn) = spawn else { return };
    let vol = config::get().siren_volume;
    for p in players(&*host, level) {
        let dist = ((p.pos[0] - spawn[0] as f64).powi(2) + (p.pos[1] - spawn[1] as f64).powi(2) + (p.pos[2] - spawn[2] as f64).powi(2)).sqrt() as i32;
        let dir = bearing(p.pos, spawn);
        let title = if double { "title.rim.double_event" } else { "title.rim.kaiju_alert" };
        let sub = if inland { "title.rim.kaiju_alert.inland" } else { "title.rim.kaiju_alert.sub" };
        let c = cat_json(cat);
        let lines = [
            "title @s times 10 80 25".to_string(),
            format!("title @s subtitle {{\"translate\":\"{sub}\",\"with\":[{c},\"{dir}\",\"{dist}\"],\"color\":\"gold\"}}"),
            format!("title @s title {{\"translate\":\"{title}\",\"color\":\"red\",\"bold\":true}}"),
            format!("tellraw @s {{\"translate\":\"message.rim.loccent_alert\",\"with\":[{c},\"{dir}\",\"{dist}\"],\"color\":\"red\"}}"),
            "playsound rim:alert hostile @s ~ ~ ~ 1 0.8".to_string(),
            format!("playsound rim:siren hostile @s ~ ~ ~ {:.2} 1", 0.6 * vol),
        ];
        for l in lines {
            p.ent.run_command(host, &l, mod_api::PermissionLevel::Gamemasters, true);
        }
    }
}

/// `sirenPulse`: a cada 20 s do alerta, a sirene de novo.
fn siren_pulse(host: &mut dyn ServerHost, level: LevelRef) {
    let vol = config::get().siren_volume * 0.45;
    for p in players(&*host, level) {
        p.ent.run_command(host, &format!("playsound rim:siren hostile @s ~ ~ ~ {vol:.2} 0.95"), mod_api::PermissionLevel::Gamemasters, true);
    }
}

/// `spawnEvent`: o Kaiju (dois num evento duplo) surge; categoria V com escolta de Raiju e Scunner
/// (evento triplo) depois de 8 eventos.
fn spawn_event(host: &mut dyn ServerHost, level: LevelRef, now: i64) {
    let cfg = config::get();
    let mut spawn = with(|d| d.pending_spawn);
    if spawn.is_none_or(|s| !level.is_loaded(&*host, s)) {
        let ps = players(&*host, level);
        let found = ps.first().and_then(|p| {
            let around = p.pos;
            with(|d| {
                let breach = d.saved.breach;
                let mut s = find_ocean_spawn(&*host, level, around, breach, d);
                d.pending_inland = false;
                if s.is_none() && cfg.allow_inland {
                    s = find_inland_spawn(&*host, level, around, d);
                    d.pending_inland = true;
                }
                s.map(|s| (s, [around[0] as i32, around[1] as i32, around[2] as i32]))
            })
        });
        match found {
            Some((s, t)) => {
                with(|d| {
                    d.pending_spawn = Some(s);
                    d.pending_target = Some(t);
                });
                spawn = Some(s);
            }
            None => {
                with(|d| d.saved.next_event = now + 600);
                return;
            }
        }
    }
    let Some(spawn) = spawn else { return };
    let (count, cat, inland, target) = with(|d| (if d.pending_double { 2 } else { 1 }, d.pending_category, d.pending_inland, d.pending_target));
    let mut spawned = 0;
    for i in 0..count {
        let Some(species) = pick_species(cat, with(|d| d.next())) else { continue };
        let mut at = if i == 0 { spawn } else { with(|d| [spawn[0] + d.int(41) - 20, spawn[1], spawn[2] + d.int(41) - 20]) };
        if i > 0 && !inland && !is_water(&*host, level, at) {
            at = [spawn[0] + if with(|d| d.next() < 0.5) { 18 } else { -18 }, spawn[1], spawn[2]];
        }
        if let Some(e) = spawn_kaiju(host, level, species, at, target, inland) {
            with(|d| {
                d.active.push(e.id());
                d.cats.insert(e.id(), category_of(species));
            });
            spawned += 1;
        }
    }
    let fighters = players(&*host, level).len();
    let mut triple = false;
    let (events, roll) = with(|d| (d.saved.events_completed, d.next()));
    if spawned > 0 && cat >= 5 && events >= cfg.triple_event_after && fighters >= 2 && roll < cfg.triple_event_chance {
        for (escort, side) in [("raiju", 1), ("scunner", -1)] {
            let mut at = [spawn[0] + side * 26, spawn[1], spawn[2] + with(|d| d.int(21)) - 10];
            if !inland && !is_water(&*host, level, at) {
                at = [spawn[0], spawn[1], spawn[2] + side * 26];
            }
            if let Some(e) = spawn_kaiju(host, level, escort, at, target, inland) {
                with(|d| {
                    d.active.push(e.id());
                    d.cats.insert(e.id(), category_of(escort));
                });
                spawned += 1;
                triple = true;
            }
        }
    }
    if spawned == 0 {
        with(|d| d.saved.next_event = now + 600);
        return;
    }
    if triple {
        run(host, "tellraw @a {\"translate\":\"message.rim.triple_event\",\"color\":\"dark_red\",\"bold\":true}");
    }
    with(|d| {
        d.phase = 2;
        d.saved.next_event = i64::MAX;
        d.missing = 0;
    });
    save(host);
    if cat >= 3 && cfg.storms {
        level.set_weather(host, 0, 9000, true, true);
    }
    announce_surfacing(host, level, spawned, cat, inland);
}

fn announce_surfacing(host: &mut dyn ServerHost, level: LevelRef, count: i32, cat: i32, inland: bool) {
    let title = if inland { "title.rim.kaiju_burrowing" } else { "title.rim.kaiju_surfacing" };
    let c = cat_json(cat);
    let sub = if count > 2 {
        format!("{{\"translate\":\"title.rim.surfacing.group\",\"with\":[\"{count}\",{c}],\"color\":\"red\"}}")
    } else if count == 2 {
        format!("{{\"translate\":\"title.rim.surfacing.double\",\"with\":[{c}],\"color\":\"red\"}}")
    } else {
        format!("{{\"translate\":\"title.rim.surfacing.sub\",\"with\":[{c}],\"color\":\"red\"}}")
    };
    let vol = config::get().siren_volume * 0.8;
    for p in players(&*host, level) {
        for l in [
            "title @s times 10 60 25".to_string(),
            format!("title @s subtitle {sub}"),
            format!("title @s title {{\"translate\":\"{title}\",\"color\":\"dark_red\",\"bold\":true}}"),
            format!("playsound rim:siren hostile @s ~ ~ ~ {vol:.2} 0.9"),
        ] {
            p.ent.run_command(host, &l, mod_api::PermissionLevel::Gamemasters, true);
        }
    }
}

/// `spawnKaiju`: no mar, no fundo (ou com 95% da altura abaixo da linha do mar), virado para o
/// alvo, e surge (`startEmerging`); em terra, rompe o chao (`burstOut`).
fn spawn_kaiju(host: &mut dyn ServerHost, level: LevelRef, species: &'static str, at: [i32; 3], target: Option<[i32; 3]>, inland: bool) -> Option<EntityRef> {
    let stats = crate::stats::KAIJU.iter().find(|s| s.id == species)?;
    let y = if inland {
        height(&*host, level, at[0], at[2], mod_api::Heightmap::MotionBlockingNoLeaves)? as f64
    } else {
        let floor = find_sea_floor(&*host, level, at[0], at[2]);
        ((floor + 1) as f64).max(sea_level(&*host, level) as f64 - stats.height as f64 * 0.95)
    };
    let pos = [at[0] as f64 + 0.5, y, at[2] as f64 + 0.5];
    let yaw = match target {
        Some(t) => (-(t[0] as f64 + 0.5 - pos[0]).atan2(t[2] as f64 + 0.5 - pos[2])).to_degrees() as f32,
        None => (with(|d| d.next()) * 360.0) as f32,
    };
    let mut spawn = mod_api::EntitySpawn::new(mod_api::SpawnBody::General);
    spawn.rotation = Some([yaw, 0.0]);
    let e = level.spawn_entity(host, &format!("rim:{species}"), pos, &spawn)?;
    let _ = e.set_persistent(host, true);
    let sea = Sea {
        home: Some(pos),
        landfall: target.map(|t| [t[0] as f64 + 0.5, t[1] as f64, t[2] as f64 + 0.5]),
        emerge: (!inland).then_some(0),
        ..Sea::default()
    };
    SEEDS.lock().unwrap().get_or_insert_with(HashMap::new).insert(e.id(), sea);
    if inland {
        // `burstOut`: o chao explode por baixo dele.
        let w = stats.width as f64;
        crate::destruction::destroy_sphere(host, level, [pos[0], pos[1] + 1.0, pos[2]], w * 0.9, 3, true, 0.6, Some(e), true);
        crate::destruction::fling_debris(host, level, pos, 16, 0.9);
        crate::fx::play(host, e, crate::fx::ev::KAIJU_EMERGE, pos, 12.0, 0.6);
        run(host, &format!("particle minecraft:explosion_emitter {:.1} {:.1} {:.1} {:.1} 0 {:.1} 0 2 force", pos[0], pos[1], pos[2], w * 0.4, w * 0.4));
        run(host, &format!("particle minecraft:campfire_cosy_smoke {:.1} {:.1} {:.1} {:.1} 1 {:.1} 0.05 30 force", pos[0], pos[1], pos[2], w * 0.6, w * 0.6));
    }
    Some(e)
}

/// `checkActive`: Kaiju do evento que sumiram contam como recuo; 15 min sem achar nenhum, acabou.
fn check_active(host: &mut dyn ServerHost, level: LevelRef, now: i64) {
    let ids = with(|d| d.active.clone());
    let mut found = false;
    let mut gone = Vec::new();
    for id in ids {
        match host.entity(id) {
            Some(e) if e.is_alive(&*host) == Some(false) => gone.push(id),
            Some(_) => found = true,
            None => {}
        }
    }
    let resolve = with(|d| {
        d.active.retain(|i| !gone.contains(i));
        if d.active.is_empty() {
            return true;
        }
        d.missing = if found { 0 } else { d.missing + 40 };
        if d.missing > 18000 {
            d.active.clear();
            return true;
        }
        false
    });
    if resolve {
        resolve_event(host, level, now, false);
    }
}

/// `onKaijuKilled` (+ `KaijuEvents`): "KAIJU NEUTRALISED" para quem esta a 512 blocos; o ultimo
/// do evento encerra com vitoria.
pub fn on_killed(host: &mut dyn ServerHost, id: u32, species: &str, at: [f64; 3]) {
    let Some(level) = overworld(&*host) else { return };
    let c = cat_json(category_of(species));
    let line = format!("tellraw @s {{\"translate\":\"message.rim.kaiju_neutralized\",\"with\":[{{\"translate\":\"entity.rim.{species}\"}},{c}],\"color\":\"green\",\"bold\":true}}");
    for p in players(&*host, level) {
        let d2 = (p.pos[0] - at[0]).powi(2) + (p.pos[1] - at[1]).powi(2) + (p.pos[2] - at[2]).powi(2);
        if d2 < 262_144.0 {
            p.ent.run_command(host, &line, mod_api::PermissionLevel::Gamemasters, true);
        }
    }
    let last = with(|d| {
        let was = d.active.contains(&id);
        d.active.retain(|i| *i != id);
        was && d.active.is_empty() && d.phase == 2
    });
    if last {
        if let Some(now) = level.game_time(&*host) {
            resolve_event(host, level, now, true);
        }
    }
}

/// `onKaijuRetreated`: "voltou para a Fenda"; o ultimo do evento encerra sem vitoria.
pub fn on_retreated(host: &mut dyn ServerHost, id: u32, species: &str) {
    run(host, &format!("tellraw @a {{\"translate\":\"message.rim.kaiju_retreated\",\"with\":[{{\"translate\":\"entity.rim.{species}\"}}],\"color\":\"gray\"}}"));
    let Some(level) = overworld(&*host) else { return };
    let last = with(|d| {
        let was = d.active.contains(&id);
        d.active.retain(|i| *i != id);
        was && d.active.is_empty() && d.phase == 2
    });
    if last {
        if let Some(now) = level.game_time(&*host) {
            resolve_event(host, level, now, false);
        }
    }
}

/// `resolveEvent`: o evento acaba, conta, marca o proximo e acalma a tempestade.
fn resolve_event(host: &mut dyn ServerHost, level: LevelRef, now: i64, victory: bool) {
    let next = with(|d| {
        d.phase = 0;
        d.saved.events_completed += 1;
        d.pending_spawn = None;
        d.pending_target = None;
        d.pending_category = 0;
        let roll = d.next();
        d.saved.next_event = now + interval_ticks(d.saved.events_completed, roll);
        d.saved.next_event - now
    });
    save(host);
    if config::get().storms && level.is_thundering(&*host) == Some(true) {
        level.set_weather(host, 0, 2400, true, false);
    }
    let msg = if victory { "message.rim.all_clear" } else { "message.rim.threat_receded" };
    run(host, &format!("tellraw @a {{\"translate\":\"{msg}\",\"color\":\"aqua\"}}"));
    run(host, &format!("tellraw @a {{\"translate\":\"message.rim.next_event\",\"with\":[\"{:.1}\"],\"color\":\"gray\"}}", next as f64 / 24000.0));
}

/// `syncThreat`: o aviso na tela (o original tem um HUD proprio; aqui vai na barra de acao):
/// no alerta, categoria, distancia, rumo e tempo; com Kaiju ativo, o mais perto.
fn sync_threat(host: &mut dyn ServerHost, level: LevelRef, now: i64) {
    let (phase, spawn, cat, next, active) = with(|d| (d.phase, d.pending_spawn, d.pending_category, d.saved.next_event, d.active.iter().map(|i| (*i, d.cats.get(i).copied().unwrap_or(1))).collect::<Vec<_>>()));
    if phase == 0 {
        return;
    }
    let mut kaiju: Vec<([f64; 3], i32)> = Vec::new();
    for (id, c) in &active {
        if let Some(p) = host.entity(*id).and_then(|e| e.position(&*host)) {
            kaiju.push((p, *c));
        }
    }
    for p in players(&*host, level) {
        let line = if let Some((kp, kc)) = kaiju.iter().min_by(|a, b| dist(a.0, p.pos).total_cmp(&dist(b.0, p.pos))) {
            let d = dist(*kp, p.pos) as i32;
            let to = [kp[0] as i32, kp[1] as i32, kp[2] as i32];
            let colour = if d < 80 || *kc >= 4 { "red" } else { "gold" };
            format!("title @s actionbar {{\"translate\":\"hud.rim.alert_active\",\"with\":[{},\"{d}\",\"{}\"],\"color\":\"{colour}\"}}", cat_json(*kc), bearing(p.pos, to))
        } else if let (1, Some(s)) = (phase, spawn) {
            let d = dist([s[0] as f64, s[1] as f64, s[2] as f64], p.pos) as i32;
            let eta = ((next - now).max(0) / 20) as i32;
            format!("title @s actionbar {{\"translate\":\"hud.rim.alert_incoming\",\"with\":[{},\"{d}\",\"{}\",\"{}:{:02}\"],\"color\":\"gold\"}}", cat_json(cat), bearing(p.pos, s), eta / 60, eta % 60)
        } else {
            continue;
        };
        p.ent.run_command(host, &line, mod_api::PermissionLevel::Gamemasters, true);
    }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// `/rim breach status`.
pub fn status(host: &mut dyn ServerHost) -> String {
    let now = overworld(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    with(|d| {
        let phase = match d.phase {
            0 => {
                if d.saved.next_event < 0 {
                    "calm (no event scheduled yet)".to_string()
                } else {
                    format!("calm, next event in {:.2} days", (d.saved.next_event - now) as f64 / 24000.0)
                }
            }
            1 => format!("ALERT, Category {} surfacing in {} s", NUMERAL[d.pending_category.clamp(1, 5) as usize], (d.saved.next_event - now).max(0) / 20),
            _ => format!("ACTIVE, {} Kaiju", d.active.len()),
        };
        let breach = d.saved.breach.map_or("not located yet".to_string(), |b| format!("{} {} {}", b[0], b[1], b[2]));
        format!("Breach: {phase}. Events completed: {}. The Breach: {breach}.", d.saved.events_completed)
    })
}

/// `/rim breach trigger [category]`.
pub fn trigger(host: &mut dyn ServerHost, category: i32) -> Result<String, String> {
    let Some(level) = overworld(&*host) else { return Err("No overworld.".into()) };
    let now = level.game_time(&*host).unwrap_or(0);
    load(host, now);
    if with(|d| d.phase != 0) {
        return Err("An event is already in progress.".into());
    }
    if begin_alert(host, level, now, true, category) {
        let c = with(|d| d.pending_category);
        Ok(format!("Breach alert triggered: {}", NUMERAL[c.clamp(1, 5) as usize]))
    } else {
        Err("Could not find a spawn site near any player.".into())
    }
}

/// `GiantWater.depth`: a agua mais funda sob o corpo (4 x 4 colunas da caixa), a partir dos pes.
pub fn water_depth(host: &dyn mod_api::Host, level: LevelRef, pos: [f64; 3], half_w: f64, height: f64) -> f64 {
    let y0 = pos[1].floor() as i32;
    let y1 = (pos[1] + height).ceil() as i32;
    let mut deepest: f64 = 0.0;
    for i in 0..4 {
        for j in 0..4 {
            let x = (pos[0] - half_w + (i as f64 + 0.5) / 4.0 * half_w * 2.0).floor() as i32;
            let z = (pos[2] - half_w + (j as f64 + 0.5) / 4.0 * half_w * 2.0).floor() as i32;
            let mut wet = false;
            for y in y0..y1 {
                let p = [x, y, z];
                if is_water(host, level, p) {
                    let top = y as f64 + level.fluid_height(host, p).unwrap_or(1.0) as f64;
                    if top > pos[1] {
                        wet = true;
                        deepest = deepest.max(top - pos[1]);
                    }
                } else if wet || y == y0 {
                    // Seco no pe: a coluna nao tem agua por cima (atalho do port).
                    break;
                }
            }
        }
    }
    deepest
}

/// `waterSurfaceY`: sobe do pe enquanto for agua.
pub fn water_surface(host: &dyn mod_api::Host, level: LevelRef, pos: [f64; 3], height: f64) -> f64 {
    let (x, z) = (pos[0].floor() as i32, pos[2].floor() as i32);
    let mut y = pos[1].floor() as i32;
    let top = (pos[1] + height + 3.0).floor() as i32;
    while y < top && is_water(host, level, [x, y, z]) {
        y += 1;
    }
    y as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categoria_sobe_com_os_eventos() {
        assert_eq!(choose_category(0, 0.99), 1);
        assert_eq!(choose_category(1, 0.7), 2);
        assert_eq!(choose_category(2, 0.05), 1);
        assert_eq!(choose_category(9, 0.0), 3);
        assert_eq!(choose_category(9, 0.99), 5);
    }

    #[test]
    fn especies_por_categoria() {
        assert_eq!(pick_species(1, 0.5), Some("karloff"));
        assert_eq!(pick_species(5, 0.1), Some("slattern"));
        assert_eq!(pick_species(3, 0.0), Some("knifehead"));
        let iv = pick_species(4, 0.99).unwrap();
        assert_eq!(category_of(iv), 4);
    }

    #[test]
    fn rumo_como_a_bussola() {
        assert_eq!(bearing([0.0; 3], [0, 0, -100]), "N");
        assert_eq!(bearing([0.0; 3], [100, 0, 0]), "E");
        assert_eq!(bearing([0.0; 3], [0, 0, 100]), "S");
        assert_eq!(bearing([0.0; 3], [-100, 0, 0]), "W");
    }

    #[test]
    fn nadadores_mais_rapidos() {
        assert_eq!(swim_faster("raiju"), 2.0);
        assert_eq!(swim_faster("slattern"), 1.4);
        assert_eq!(swim_faster("karloff"), 1.6);
    }
}

/// O que o Scanner LOCCENT le dos dados das invasoes (`RimWorldData`).
pub struct Scan {
    pub phase: i32,
    pub pending: Option<([i32; 3], i32)>,
    pub next_event: i64,
    pub events: i32,
    pub breach: Option<[i32; 3]>,
    pub now: i64,
}

pub fn scan(host: &mut dyn ServerHost) -> Scan {
    let now = overworld(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    load(host, now);
    with(|d| Scan {
        phase: d.phase as i32,
        pending: d.pending_spawn.map(|p| (p, d.pending_category)),
        next_event: d.saved.next_event,
        events: d.saved.events_completed,
        breach: d.saved.breach,
        now,
    })
}

/// `cat_json` para quem esta fora do modulo.
pub fn category_json(cat: i32) -> String {
    cat_json(cat)
}

/// Deriva com o Kaiju (`DriftRigItem`): garante a Fenda e, com `driftDrawsAttack`, puxa o proximo
/// evento para no maximo 5 minutos. Devolve a Fenda.
pub fn drift(host: &mut dyn ServerHost, near: [f64; 3], draws_attack: bool) -> Option<[i32; 3]> {
    let level = overworld(&*host)?;
    let now = level.game_time(&*host).unwrap_or(0);
    load(host, now);
    ensure_breach(host, level, near);
    if draws_attack {
        with(|d| {
            let soon = now + 6000;
            if d.phase == 0 && d.saved.next_event > 0 && d.saved.next_event > soon {
                d.saved.next_event = soon;
            }
        });
    }
    save(host);
    with(|d| d.saved.breach)
}
