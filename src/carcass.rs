//! `KaijuCarcassEntity` + `KaijuRemains` + `KaijuParasiteEntity` do original.
//!
//! No original o Kaiju morto vira outra entidade (a carcaca) deitada na pose final da morte. Aqui a
//! carcaca e o proprio Kaiju morto, que fica no fim da pose (o cliente ja segura a pose quando ve
//! `dead`). Os dados dela ficam no anexo `rim:carcass` da entidade, para voltar depois de reabrir o
//! mundo.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use mod_api::{
    AttachmentCodec, AttachmentDescriptor, AttachmentError, AttachmentKey, BlockMetadata, EntityRef, HostBlockStates, Holder, LevelRef,
    PermissionLevel, Registrar, ServerHost, Tag,
};

use crate::config;
use crate::interior::{self, BLUE_DUST, BLUE_DUST_SMALL};
use crate::rig::KaijuStats;

pub const PARASITE: &str = "rim:kaiju_parasite";
const SWALLOW_TICKS: i32 = 40;
const HOSTLESS_LIFE: i32 = 3600;

/// `deathMouth` e `deathRestBounds` de cada especie (pixels do modelo).
fn death_data(species: &str) -> Option<([f64; 3], [f64; 5])> {
    Some(match species {
        "raiju" => ([2.8, 13.9, -22.4], [-35.3, 27.0, -39.9, 50.3, 22.7]),
        "leatherback" => ([-2.2, 18.6, -39.0], [-38.8, 28.1, -57.9, 20.8, 33.8]),
        "spineback" => ([-4.8, 15.1, -52.1], [-26.2, 38.0, -74.1, 11.7, 40.0]),
        "scunner" => ([-1.3, 5.5, 52.5], [-41.6, 44.5, -13.4, 59.4, 28.7]),
        "slattern" => ([-6.3, 22.0, -77.5], [-24.1, 37.7, -88.4, 12.2, 29.3]),
        "otachi" => ([-5.8, 10.2, -22.6], [-36.7, 39.4, -35.3, 50.9, 32.3]),
        "karloff" => ([-6.6, 21.6, -54.1], [-23.9, 28.1, -73.4, 8.2, 25.6]),
        "knifehead" => ([-41.4, 16.3, -29.1], [-61.6, -1.3, -80.4, 54.5, 35.6]),
        _ => return None,
    })
}

fn category_level(c: &str) -> i32 {
    match c {
        "I" => 1,
        "II" => 2,
        "III" => 3,
        "IV" => 4,
        "V" => 5,
        _ => 1,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carcass {
    pub species: String,
    pub category: i32,
    pub harvests: i32,
    pub max_harvests: i32,
    pub blue_left: i32,
    pub parasites: i32,
    pub age: i32,
    pub cell: i32,
    pub died_at: i64,
    pub died_day: i64,
    pub rest_length: f64,
    pub rest_width: f64,
    /// Centro do corpo deitado e boca, relativos a posicao da entidade.
    pub center: [f64; 3],
    pub mouth: [f64; 3],
    /// `DATA_WIDTH` / `DATA_HEIGHT` da carcaca.
    pub width: f64,
    pub height: f64,
    pub yaw: f32,
}

impl Carcass {
    fn line(&self) -> String {
        format!(
            "{};{};{};{};{};{};{};{};{};{};{:.3};{:.3};{:.3};{:.3};{:.3};{:.3};{:.3};{:.3};{:.3};{:.3};{:.3}",
            self.species,
            self.category,
            self.harvests,
            self.max_harvests,
            self.blue_left,
            self.parasites,
            self.age,
            self.cell,
            self.died_at,
            self.died_day,
            self.rest_length,
            self.rest_width,
            self.center[0],
            self.center[1],
            self.center[2],
            self.mouth[0],
            self.mouth[1],
            self.mouth[2],
            self.width,
            self.height,
            self.yaw
        )
    }

    fn parse(s: &str) -> Option<Carcass> {
        let f: Vec<&str> = s.split(';').collect();
        if f.len() < 21 {
            return None;
        }
        let i = |k: usize| f[k].parse::<i64>().ok();
        let d = |k: usize| f[k].parse::<f64>().ok();
        Some(Carcass {
            species: f[0].to_string(),
            category: i(1)? as i32,
            harvests: i(2)? as i32,
            max_harvests: i(3)? as i32,
            blue_left: i(4)? as i32,
            parasites: i(5)? as i32,
            age: i(6)? as i32,
            cell: i(7)? as i32,
            died_at: i(8)?,
            died_day: i(9)?,
            rest_length: d(10)?,
            rest_width: d(11)?,
            center: [d(12)?, d(13)?, d(14)?],
            mouth: [d(15)?, d(16)?, d(17)?],
            width: d(18)?,
            height: d(19)?,
            yaw: d(20)? as f32,
        })
    }

    /// `entryRadius`.
    fn entry_radius(&self) -> f64 {
        (self.width * 0.12).clamp(2.5, 7.0)
    }

    /// `outward`: da carcaca para a boca, no chao.
    fn outward(&self) -> [f64; 3] {
        let o = [self.mouth[0] - self.center[0], 0.0, self.mouth[2] - self.center[2]];
        let l = (o[0] * o[0] + o[2] * o[2]).sqrt();
        if l < 1e-2 {
            let y = (self.yaw as f64).to_radians();
            return [-y.sin(), 0.0, y.cos()];
        }
        [o[0] / l, 0.0, o[2] / l]
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Saved(pub String);

fn codec() -> AttachmentCodec<Saved> {
    AttachmentCodec {
        encode: |s, _| Ok(Some([("Carcass".into(), Tag::String(s.0.as_str().into()))].into_iter().collect())),
        decode: |t, _| match t.get(&"Carcass".into()) {
            Some(Tag::String(s)) => Ok(Saved(s.to_string().map_err(|_| AttachmentError::Decode)?)),
            _ => Err(AttachmentError::Decode),
        },
    }
}

#[derive(Default)]
struct State {
    bodies: HashMap<u32, Carcass>,
    saved: HashMap<u32, String>,
    entering: HashMap<u32, HashMap<u32, i32>>,
    hostless: HashMap<u32, i32>,
    cooldown: HashMap<u32, i64>,
    rng: u64,
}

impl State {
    fn rand(&mut self) -> f64 {
        if self.rng == 0 {
            self.rng = 0x2545_F491_4F6C_DD1D;
        }
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64
    }
}

static ST: Mutex<Option<State>> = Mutex::new(None);
static KEY: Mutex<Option<AttachmentKey<Saved>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = ST.lock().unwrap();
    f(g.get_or_insert_with(State::default))
}

fn rand() -> f64 {
    with(|s| s.rand())
}

pub fn register(r: &mut dyn Registrar) {
    if let Ok(k) = r.register_attachment_type(AttachmentDescriptor::new("rim:carcass", Saved::default).serialize(codec())) {
        *KEY.lock().unwrap() = Some(k);
    }
}

pub fn enabled() -> bool {
    config::get().carcasses
}

fn store(host: &mut dyn ServerHost, id: u32, c: &Carcass) {
    let line = c.line();
    if with(|s| s.saved.get(&id) == Some(&line)) {
        return;
    }
    let Some(key) = KEY.lock().unwrap().clone() else { return };
    if key.set(host, Holder::Entity(id), Saved(line.clone())).is_ok() {
        with(|s| s.saved.insert(id, line));
    }
}

/// A carcaca desta entidade, lida do anexo se ainda nao esta na memoria.
pub fn get(host: &mut dyn ServerHost, id: u32) -> Option<Carcass> {
    if let Some(c) = with(|s| s.bodies.get(&id).cloned()) {
        return Some(c);
    }
    let key = KEY.lock().unwrap().clone()?;
    let Saved(text) = key.get_existing(host, Holder::Entity(id), |v| v.cloned()).ok().flatten()?;
    let c = Carcass::parse(&text)?;
    with(|s| {
        s.bodies.insert(id, c.clone());
        s.saved.insert(id, text);
    });
    Some(c)
}

/// E carcaca (Kaiju morto que ficou)?
pub fn is_carcass(host: &mut dyn ServerHost, id: u32) -> bool {
    get(host, id).is_some()
}

fn put(id: u32, c: Carcass) {
    with(|s| s.bodies.insert(id, c));
}

fn forget(id: u32) {
    with(|s| {
        s.bodies.remove(&id);
        s.saved.remove(&id);
        s.entering.remove(&id);
    });
}

fn day_time(host: &dyn mod_api::Host, level: LevelRef) -> i64 {
    level.day_time(host).unwrap_or(0)
}

/// `KaijuCarcassEntity.spawnFrom`: o Kaiju terminou de morrer; guarda o corpo.
pub fn spawn(host: &mut dyn ServerHost, entity: EntityRef, stats: &KaijuStats, pos: [f64; 3], yaw: f32) -> bool {
    if !enabled() {
        return false;
    }
    let Some((m, b)) = death_data(stats.id) else { return false };
    let Some(level) = entity.level(&*host) else { return false };
    let scale = stats.model_scale;
    let mp = |x: f64, y: f64, z: f64| crate::kstrike::model_to_world(pos, yaw, scale, x, y, z);
    let center = mp((b[0] + b[1]) * 0.5, 24.0, (b[2] + b[3]) * 0.5);
    let k = scale as f64 / 16.0;
    let size = [(b[3] - b[2]) * k, b[4] * k, (b[1] - b[0]) * k];
    let mouth = mp(m[0], m[1].min(23.0), m[2]);
    let cat = category_level(stats.category);
    let giant = true;
    let c = Carcass {
        species: stats.id.to_string(),
        category: cat,
        harvests: 0,
        max_harvests: 6 + cat * 6,
        blue_left: 2 + cat * 2,
        parasites: (3 + cat * 2) * if giant { 2 } else { 1 },
        age: 0,
        cell: -1,
        died_at: level.game_time(&*host).unwrap_or(0),
        died_day: day_time(&*host, level),
        rest_length: size[0].max(size[2]),
        rest_width: size[0].min(size[2]),
        center: [center[0] - pos[0], 0.0, center[2] - pos[2]],
        // `DATA_MOUTH_Y = max(0, mouth.y - y)` (o corpo nao esta "deitado" no port).
        mouth: [mouth[0] - pos[0], (mouth[1] - pos[1]).max(0.0), mouth[2] - pos[2]],
        width: ((size[0] + size[2]) * 0.5 * 0.8).max(2.0),
        height: (size[1] * 0.85).max(1.5),
        yaw,
    };
    store(host, entity.id(), &c);
    put(entity.id(), c);
    true
}

fn at(pos: [f64; 3], off: [f64; 3]) -> [f64; 3] {
    [pos[0] + off[0], pos[1] + off[1], pos[2] + off[2]]
}

fn dim_of(host: &dyn mod_api::Host, level: LevelRef) -> String {
    level.dimension().id(host).map(|d| d.to_string()).unwrap_or_else(|| "minecraft:overworld".into())
}

fn sound(host: &mut dyn ServerHost, dim: &str, id: &str, p: [f64; 3], vol: f32, pitch: f32) {
    interior::sound(host, dim, id, p, vol, pitch);
}

fn particle(host: &mut dyn ServerHost, dim: &str, what: &str, p: [f64; 3], spread: [f64; 3], speed: f64, count: i32) {
    interior::particle(host, dim, what, p, spread, speed, count);
}

struct Near {
    ent: EntityRef,
    pos: [f64; 3],
    spectator: bool,
    creative: bool,
    passenger: bool,
}

fn players(host: &dyn mod_api::Host, level: LevelRef) -> Vec<Near> {
    let mut out = Vec::new();
    let _ = level.visit_online_players(host, &mut |p| {
        let e = p.entity();
        if let Some(pos) = e.position(host) {
            if e.is_alive(host) != Some(false) {
                out.push(Near {
                    ent: e,
                    pos,
                    spectator: p.is_spectator(host).unwrap_or(false),
                    creative: p.is_creative(host).unwrap_or(false),
                    passenger: e.is_passenger(host).unwrap_or(false),
                });
            }
        }
        std::ops::ControlFlow::Continue(())
    });
    out
}

/// O tick da carcaca. `true`: ela desabou (a entidade deve sumir).
pub fn tick(host: &mut dyn ServerHost, entity: EntityRef, pos: [f64; 3]) -> bool {
    let id = entity.id();
    let Some(mut c) = get(host, id) else { return false };
    let Some(level) = entity.level(&*host) else { return false };
    let dim = dim_of(&*host, level);
    let now = level.game_time(&*host).unwrap_or(0);
    let cfg = config::get();
    let center = at(pos, c.center);
    let mouth = at(pos, c.mouth);
    c.age += 1;
    // Fumaca e sangue azul pingando, e a boca que borbulha (no original sao particulas do cliente).
    if c.age % 4 == 0 {
        let r = c.width * 0.4;
        particle(host, &dim, BLUE_DUST_SMALL, [center[0], pos[1] + c.height * 0.5, center[2]], [r, c.height * 0.4, r], 0.0, 1);
    }
    if c.age % 30 == 0 {
        particle(host, &dim, "campfire_cosy_smoke", [center[0], pos[1] + c.height, center[2]], [c.width * 0.3, 0.2, c.width * 0.3], 0.01, 1);
    }
    if interior::enabled() && c.age % 3 == 0 {
        let r = c.entry_radius() * 0.6;
        particle(host, &dim, BLUE_DUST_SMALL, [mouth[0], mouth[1] + r * 0.5, mouth[2]], [r * 0.5, r * 0.5, r * 0.5], 0.0, 1);
        if c.age % 18 == 0 {
            particle(host, &dim, "sneeze", [mouth[0], mouth[1] + 0.5, mouth[2]], [0.1, 0.1, 0.1], 0.03, 1);
        }
    }
    // Pocas de Kaiju Blue em volta (a cada 20 s) e o fluido escorrendo (a cada minuto).
    if c.age % 400 == 0 && c.blue_left > 0 {
        interior::spill(host, level, center, c.width * 0.8, 2 + c.category);
        if c.age % 1200 == 0 {
            pour(host, level, center, c.width * 0.5, 1 + c.category / 2);
        }
    }
    // Toxicidade em quem encosta no corpo.
    if c.age % 20 == 0 {
        let half = c.width * 0.5 + 1.0;
        let top = pos[1] + c.height + 0.5;
        for p in players(&*host, level) {
            if p.spectator || p.creative {
                continue;
            }
            if (p.pos[0] - center[0]).abs() <= half && (p.pos[2] - center[2]).abs() <= half && p.pos[1] >= pos[1] - 0.5 && p.pos[1] <= top {
                crate::server::poison(p.ent.id(), 100, 0);
            }
        }
    }
    if c.died_at < 0 {
        c.died_at = now;
    }
    let today = day_time(&*host, level);
    if c.died_day < 0 || today < c.died_day {
        c.died_day = today;
    }
    if c.parasites > 0 && c.age % 15 == 0 {
        drop_parasite(host, level, &dim, &mut c, pos);
    }
    let inside = interior::enabled();
    if inside && c.age % 2 == 0 {
        tick_mouth(host, entity, level, &dim, &mut c, pos, now);
    }
    let mut collapsed = inside && c.age % 20 == 0 && tick_interior(host, entity, level, &dim, &mut c, pos, now);
    if !collapsed {
        let elapsed = (now - c.died_at).max(today - c.died_day);
        let rotten = elapsed as f64 > cfg.carcass_rot_days as f64 * 24000.0;
        if rotten && (!inside || !interior::occupied(c.cell)) {
            collapse(host, entity, level, &dim, &mut c, pos);
            collapsed = true;
        }
    }
    if collapsed {
        forget(id);
        return true;
    }
    if c.age % 100 == 0 {
        store(host, id, &c);
    }
    put(id, c);
    false
}

/// `dropParasite`: com alguem a 64 blocos, um parasita cai de cima do corpo.
fn drop_parasite(host: &mut dyn ServerHost, level: LevelRef, dim: &str, c: &mut Carcass, pos: [f64; 3]) {
    let near = players(&*host, level).iter().any(|p| !p.spectator && interior::d2(p.pos, pos) < 64.0 * 64.0);
    if !near {
        return;
    }
    let along = c.outward();
    let across = [-along[2], 0.0, along[0]];
    let l = (rand() - 0.5) * c.rest_length * 0.8;
    let w = (rand() - 0.5) * c.rest_width * 0.6;
    let center = at(pos, c.center);
    let x = center[0] + along[0] * l + across[0] * w;
    let z = center[2] + along[2] * l + across[2] * w;
    let y = pos[1] + c.height * (0.55 + rand() * 0.3);
    let yaw = rand() * 360.0;
    let line = format!("execute in {dim} run summon {PARASITE} {x:.2} {y:.2} {z:.2} {{Rotation:[{yaw:.1}f,0f]}}");
    if host.commands().run_command(&line) {
        c.parasites -= 1;
        sound(host, dim, "minecraft:entity.silverfish.ambient", [x, y, z], 0.8, 0.6 + rand() as f32 * 0.2);
    }
}

fn body(host: &mut dyn ServerHost, entity: EntityRef, level: LevelRef, dim: &str, c: &Carcass, pos: [f64; 3], now: i64) -> Option<interior::Body> {
    let (exit, exit_yaw) = exit_point(&*host, level, c, pos);
    Some(interior::Body {
        uuid: entity.uuid(host)?,
        species: c.species.clone(),
        category: c.category,
        rest_length: c.rest_length,
        rest_width: c.rest_width,
        exit,
        exit_yaw,
        dim: dim.to_string(),
        now,
    })
}

/// `exitPoint` / `exitYaw`: na frente da boca, no chao.
fn exit_point(host: &dyn mod_api::Host, level: LevelRef, c: &Carcass, pos: [f64; 3]) -> ([f64; 3], f32) {
    let out = c.outward();
    let m = at(pos, c.mouth);
    let d = c.entry_radius() + 2.5;
    let x = m[0] + out[0] * d;
    let z = m[2] + out[2] * d;
    let y = crate::breach::height(host, level, x.floor() as i32, z.floor() as i32, mod_api::Heightmap::MotionBlockingNoLeaves).unwrap_or(m[1] as i32);
    let yaw = (out[2].atan2(out[0]).to_degrees() - 90.0) as f32;
    ([x, (y as f64).max(m[1] - 2.0), z], yaw)
}

/// `tickMouth`: quem chega na boca e puxado para dentro em 2 s (40 ticks) e entra no corpo.
fn tick_mouth(host: &mut dyn ServerHost, entity: EntityRef, level: LevelRef, dim: &str, c: &mut Carcass, pos: [f64; 3], now: i64) {
    let m = at(pos, c.mouth);
    let r = c.entry_radius();
    let me = entity.id();
    let mut here: HashSet<u32> = HashSet::new();
    for p in players(&*host, level) {
        if p.spectator || p.passenger {
            continue;
        }
        let (dx, dz) = (p.pos[0] - m[0], p.pos[2] - m[2]);
        if dx * dx + dz * dz > r * r || p.pos[1] < m[1] - r - 3.0 || p.pos[1] > m[1] + 3.0 {
            continue;
        }
        let pid = p.ent.id();
        if interior::on_cooldown(pid, now) {
            continue;
        }
        here.insert(pid);
        let Some(uuid) = entity.uuid(host) else { continue };
        let mut cell = interior::cell_of(c.cell, uuid);
        if cell.is_none() {
            if let Some(b) = body(host, entity, level, dim, c, pos, now) {
                if let Some(id) = interior::prepare(host, &b) {
                    c.cell = id;
                    store(host, me, c);
                    cell = interior::cell_of(id, uuid);
                }
            }
        }
        let Some((state, progress)) = cell else { continue };
        if state != interior::READY {
            let pct = format!("\"{}\"", (progress * 100.0) as i32);
            interior::tell(host, p.ent, "message.rim.interior_opening", "gray", &[pct], true);
            continue;
        }
        let t = with(|s| {
            let e = s.entering.entry(me).or_default().entry(pid).or_insert(0);
            *e += 2;
            *e
        });
        let k = t as f64 / SWALLOW_TICKS as f64;
        if t == 2 {
            sound(host, dim, "minecraft:block.honey_block.slide", p.pos, 1.0, 0.5);
            interior::tell(host, p.ent, "message.rim.interior_climbing", "dark_aqua", &[], true);
        }
        let toward = [m[0] - p.pos[0], m[2] - p.pos[2]];
        let len = (toward[0] * toward[0] + toward[1] * toward[1]).sqrt();
        if len > 0.2 {
            if let Some(lv) = host.living(p.ent) {
                // `knockback` empurra para o lado oposto da direcao dada.
                let _ = lv.knockback(host, 0.04 + 0.06 * k, [-toward[0] / len, -toward[1] / len]);
            }
        }
        if t % 10 == 6 {
            sound(host, dim, "minecraft:entity.slime.squish", p.pos, 0.8, 0.4 + 0.2 * k as f32);
        }
        particle(host, dim, "item_slime", [p.pos[0], p.pos[1] + 1.0, p.pos[2]], [0.5, 0.6, 0.5], 0.05, 2);
        if t >= SWALLOW_TICKS {
            with(|s| {
                if let Some(e) = s.entering.get_mut(&me) {
                    e.remove(&pid);
                }
            });
            interior::enter(host, p.ent, c.cell);
        }
    }
    with(|s| {
        if let Some(e) = s.entering.get_mut(&me) {
            e.retain(|k, _| here.contains(k));
        }
    });
}

/// `tickInterior`: prepara o interior quando alguem chega perto; o corpo todo saqueado e vazio desaba.
fn tick_interior(host: &mut dyn ServerHost, entity: EntityRef, level: LevelRef, dim: &str, c: &mut Carcass, pos: [f64; 3], now: i64) -> bool {
    let Some(uuid) = entity.uuid(host) else { return false };
    if c.cell >= 0 && interior::cell_of(c.cell, uuid).is_none() {
        c.cell = -1;
    }
    if c.cell < 0 {
        let reach = 64.0 + c.rest_length.max(c.rest_width) * 0.5;
        let near = players(&*host, level).iter().any(|p| interior::d2(p.pos, pos) < reach * reach);
        if near {
            if let Some(b) = body(host, entity, level, dim, c, pos, now) {
                if let Some(id) = interior::prepare(host, &b) {
                    c.cell = id;
                    store(host, entity.id(), c);
                }
            }
        }
        return false;
    }
    let Some((_share, looted, occupants, empty_since)) = interior::touch(c.cell, now) else { return false };
    if looted && occupants == 0 && empty_since > 0 && now - empty_since > 40 {
        collapse(host, entity, level, dim, c, pos);
        return true;
    }
    false
}

/// `collapse`: o corpo desaba e deixa a ossada (`KaijuRemains`); a celula do interior e liberada.
fn collapse(host: &mut dyn ServerHost, _entity: EntityRef, level: LevelRef, dim: &str, c: &mut Carcass, pos: [f64; 3]) {
    if config::get().remains {
        remains(host, level, c, pos);
    }
    if c.cell >= 0 {
        interior::release(host, c.cell);
        c.cell = -1;
    }
    let mid = [pos[0] + c.center[0], pos[1] + 1.0, pos[2] + c.center[2]];
    if interior::enabled() {
        let w = c.width;
        particle(host, dim, "block{block_state:\"minecraft:bone_block\"}", mid, [w * 0.45, 0.25, w * 0.45], 0.25, 160);
        particle(host, dim, BLUE_DUST, mid, [w * 0.4, 0.5, w * 0.4], 0.02, 60);
        sound(host, dim, "minecraft:block.bone_block.break", pos, 4.0, 0.4);
        sound(host, dim, "minecraft:block.mud.break", pos, 4.0, 0.5);
    } else {
        crumble(host, dim, c, pos);
    }
}

/// `crumble`: sem interior, a carcaca se desfaz em ossos (o que sobrou de colheita / 4).
fn crumble(host: &mut dyn ServerHost, dim: &str, c: &Carcass, pos: [f64; 3]) {
    let mid = [pos[0] + c.center[0], pos[1] + 1.0, pos[2] + c.center[2]];
    let w = c.width;
    particle(host, dim, "block{block_state:\"minecraft:bone_block\"}", mid, [w * 0.4, 0.4, w * 0.4], 0.2, 120);
    particle(host, dim, "campfire_cosy_smoke", mid, [w * 0.4, 0.4, w * 0.4], 0.03, 30);
    sound(host, dim, "minecraft:block.bone_block.break", pos, 3.0, 0.5);
    let bones = ((c.max_harvests - c.harvests) / 4).max(0);
    for _ in 0..bones {
        drop_item(host, dim, c, pos, "rim:kaiju_bone");
    }
}

fn drop_item(host: &mut dyn ServerHost, dim: &str, c: &Carcass, pos: [f64; 3], item: &str) {
    let x = pos[0] + c.center[0] + (rand() - 0.5) * c.width * 0.5;
    let z = pos[2] + c.center[2] + (rand() - 0.5) * c.width * 0.5;
    let y = pos[1] + c.height + 0.3;
    let (mx, mz) = ((rand() - 0.5) * 0.2, (rand() - 0.5) * 0.2);
    let line = format!("execute in {dim} run summon item {x:.2} {y:.2} {z:.2} {{Item:{{id:\"{item}\",count:1}},PickupDelay:10,Motion:[{mx:.3}d,0.25d,{mz:.3}d]}}");
    host.commands().run_command(&line);
}

/// `KaijuBlueFluid.pour`: fontes de Kaiju Blue no chao em volta do corpo.
fn pour(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], radius: f64, count: i32) -> i32 {
    if !config::get().blue_spills || count <= 0 {
        return 0;
    }
    let fluid = {
        let states = host.block_states();
        states.key("rim:kaiju_blue_pool").and_then(|k| states.default_state(k).ok())
    };
    let Some(fluid) = fluid else { return 0 };
    let mut placed = 0;
    let mut i = 0;
    while i < count * 2 && placed < count {
        i += 1;
        let a = rand() * std::f64::consts::TAU;
        let r = rand().sqrt() * radius;
        let bx = (center[0] + a.cos() * r).floor() as i32;
        let bz = (center[2] + a.sin() * r).floor() as i32;
        if !level.is_loaded(&*host, [bx, center[1] as i32, bz]) {
            continue;
        }
        let Some(floor) = crate::breach::height(&*host, level, bx, bz, mod_api::Heightmap::OceanFloor) else { continue };
        if (floor as f64 - center[1]).abs() > 8.0 {
            continue;
        }
        let p = [bx, floor, bz];
        let here = level.block_state(&*host, p);
        let free = here.is_some_and(|s| host.block_states().is_air(s) == Some(true)) || interior::block_is(&*host, level, p, "rim:kaiju_blue");
        if !free {
            continue;
        }
        let below = level.block_state(&*host, [bx, floor - 1, bz]);
        if below.is_none_or(|s| host.block_states().is_air(s) == Some(true)) {
            continue;
        }
        if level.set_block(host, p, fluid, mod_api::BlockUpdateFlags::CLIENTS | mod_api::BlockUpdateFlags::NEIGHBORS).is_ok() {
            placed += 1;
        }
    }
    placed
}

// ---- Ossada (`KaijuRemains`) ----------------------------------------------------------------

struct Ground {
    level: LevelRef,
    rf: i32,
    up: i32,
    down: i32,
    min_y: i32,
}

impl Ground {
    fn passable(&self, host: &dyn mod_api::Host, p: [i32; 3]) -> bool {
        let Some(s) = self.level.block_state(host, p) else { return true };
        let states = host.block_states();
        if states.is_air(s) == Some(true) {
            return true;
        }
        let name = states.name(s.block()).map(|n| n.to_string()).unwrap_or_default();
        name.ends_with("_leaves")
            || name.ends_with("_log")
            || name.ends_with("_wood")
            || name.ends_with("_stem")
            || matches!(
                name.as_str(),
                "minecraft:water"
                    | "minecraft:lava"
                    | "minecraft:short_grass"
                    | "minecraft:tall_grass"
                    | "minecraft:fern"
                    | "minecraft:large_fern"
                    | "minecraft:snow"
                    | "minecraft:seagrass"
                    | "minecraft:tall_seagrass"
                    | "minecraft:kelp"
                    | "minecraft:kelp_plant"
                    | "minecraft:dead_bush"
                    | "minecraft:vine"
                    | "rim:kaiju_blue"
                    | "rim:kaiju_blue_pool"
            )
            || name.contains("flower")
            || name.ends_with("_tulip")
            || name.ends_with("_sapling")
    }

    fn at(&self, host: &dyn mod_api::Host, x: f64, z: f64) -> Option<i32> {
        let (bx, bz) = (x.floor() as i32, z.floor() as i32);
        if !self.level.is_loaded(host, [bx, self.rf, bz]) {
            return None;
        }
        let top = crate::breach::height(host, self.level, bx, bz, mod_api::Heightmap::OceanFloor)?;
        let mut y = top.min(self.rf + self.up);
        if !self.passable(host, [bx, y, bz]) {
            return None;
        }
        let floor = (self.rf - self.down).max(self.min_y);
        while y > floor {
            if !self.passable(host, [bx, y - 1, bz]) {
                return Some(y);
            }
            y -= 1;
        }
        None
    }
}

fn rib_state(host: &dyn mod_api::Host, axis: &str) -> Option<mod_api::BlockState> {
    let states = host.block_states();
    let k = states.key("rim:kaiju_rib")?;
    let st = states.default_state(k).ok()?;
    Some(st.with(&states, "axis", axis).unwrap_or(st))
}

fn plain(host: &dyn mod_api::Host, name: &str) -> Option<mod_api::BlockState> {
    let states = host.block_states();
    states.key(name).and_then(|k| states.default_state(k).ok())
}

/// `KaijuRemains.put`: so onde e ar, substituivel ou agua; a poca azul so em cima de chao.
fn put_block(host: &mut dyn ServerHost, level: LevelRef, x: f64, y: f64, z: f64, st: Option<mod_api::BlockState>, puddle: bool) {
    let Some(st) = st else { return };
    let p = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
    if !level.is_loaded(&*host, p) {
        return;
    }
    let Some(was) = level.block_state(&*host, p) else { return };
    let states = host.block_states();
    let air = states.is_air(was) == Some(true);
    let name = states.name(was.block()).map(|n| n.to_string()).unwrap_or_default();
    let soft = air
        || matches!(
            name.as_str(),
            "minecraft:water" | "minecraft:short_grass" | "minecraft:tall_grass" | "minecraft:fern" | "minecraft:large_fern" | "minecraft:snow" | "minecraft:seagrass" | "minecraft:tall_seagrass" | "minecraft:dead_bush" | "minecraft:vine"
        )
        || name.contains("flower")
        || name.ends_with("_tulip");
    if !soft {
        return;
    }
    if puddle {
        let below = level.block_state(&*host, [p[0], p[1] - 1, p[2]]);
        if !air || below.is_none_or(|s| host.block_states().is_air(s) == Some(true)) {
            return;
        }
    }
    let _ = level.set_block(host, p, st, mod_api::BlockUpdateFlags::CLIENTS | mod_api::BlockUpdateFlags::NEIGHBORS);
}

/// `KaijuRemains.place`: espinha ao longo do corpo, costelas em arco, cranio oco e pedacos de carne,
/// tendao e poca azul espalhados.
fn remains(host: &mut dyn ServerHost, level: LevelRef, c: &Carcass, pos: [f64; 3]) {
    let cpos = [pos[0] + c.center[0], pos[1], pos[2] + c.center[2]];
    let head = at(pos, c.mouth);
    let mut dir = [head[0] - cpos[0], 0.0, head[2] - cpos[2]];
    if dir[0] * dir[0] + dir[2] * dir[2] < 0.001 {
        let y = (c.yaw as f64).to_radians();
        dir = [-y.sin(), 0.0, y.cos()];
    }
    let l = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt();
    let dir = [dir[0] / l, 0.0, dir[2] / l];
    let side = [-dir[2], 0.0, dir[0]];
    let length = c.rest_length.max(4.0);
    let width = c.rest_width.max(2.0);
    let giant = length > 30.0;
    let along_x = dir[0].abs() > dir[2].abs();
    let (along, across) = if along_x { ("x", "z") } else { ("z", "x") };
    let spine = rib_state(&*host, along);
    let upright = rib_state(&*host, "y");
    let flat = rib_state(&*host, across);
    let rib = plain(&*host, "rim:kaiju_rib");
    let min_y = level.height(&*host).map_or(-64, |h| h.0);
    let g = Ground { level, rf: cpos[1].floor() as i32, up: if giant { 10 } else { 5 }, down: if giant { 40 } else { 14 }, min_y };
    let tail = [cpos[0] - dir[0] * length * 0.5, cpos[1], cpos[2] - dir[2] * length * 0.5];
    let skull = [cpos[0] + dir[0] * length * 0.45, cpos[1], cpos[2] + dir[2] * length * 0.45];
    let mut last: Option<[f64; 3]> = None;
    let mut last_y = i32::MIN;
    let mut t = 0.0;
    while t <= length * 0.95 {
        let p = [tail[0] + dir[0] * t, 0.0, tail[2] + dir[2] * t];
        match g.at(&*host, p[0], p[2]) {
            None => {
                last = None;
                last_y = i32::MIN;
            }
            Some(y) => {
                let thick = giant && t > length * 0.15;
                put_block(host, level, p[0], y as f64, p[2], spine, false);
                if thick {
                    put_block(host, level, p[0], (y + 1) as f64, p[2], spine, false);
                }
                if let Some(lp) = last {
                    if (y - last_y).abs() > 1 && (y - last_y).abs() <= 12 {
                        let low = if y < last_y { p } else { lp };
                        let from = y.min(last_y) + if thick { 2 } else { 1 };
                        for yy in from..=y.max(last_y) {
                            put_block(host, level, low[0], yy as f64, low[2], upright, false);
                        }
                    }
                }
                last = Some(p);
                last_y = y;
            }
        }
        t += 1.0;
    }
    let rib_h = (if giant { 22.0 } else { 8.0f64 }).min(width * 0.55);
    let half = width * 0.5;
    let mut t = length * 0.2;
    while t < length * 0.65 {
        let step = if giant { 4.0 } else { 2.5 };
        if with(|s| s.rand()) < 0.2 {
            t += step;
            continue;
        }
        let a0 = [tail[0] + dir[0] * t, 0.0, tail[2] + dir[2] * t];
        if let Some(base) = g.at(&*host, a0[0], a0[2]) {
            let taper = 1.0 - (t / length - 0.42).abs() * 1.2;
            let top_y = base as f64 + rib_h * taper;
            let broken = if rand() < 1.0 / 3.0 { 0.35 + rand() * 0.4 } else { 1.0 };
            for sgn in [-1.0f64, 1.0] {
                let foot_at = [a0[0] + side[0] * half * taper * sgn, 0.0, a0[2] + side[2] * half * taper * sgn];
                let Some(foot) = g.at(&*host, foot_at[0], foot_at[2]) else { continue };
                if (foot as f64) < base as f64 - rib_h * taper {
                    continue;
                }
                let rise = top_y - foot as f64;
                if rise < 1.0 {
                    continue;
                }
                let steps = (std::f64::consts::PI * (half * taper).max(rise) * 1.5).ceil() as i32;
                for k in 0..=steps {
                    let a = k as f64 / steps as f64 * std::f64::consts::FRAC_PI_2;
                    if a / std::f64::consts::FRAC_PI_2 > broken && sgn == 1.0 {
                        break;
                    }
                    let lat = a.cos() * half * taper * sgn;
                    let p = [a0[0] + side[0] * lat, 0.0, a0[2] + side[2] * lat];
                    put_block(host, level, p[0], foot as f64 + a.sin() * rise, p[2], if a.sin() < 0.7 { upright } else { flat }, false);
                }
            }
        }
        t += step;
    }
    let sr = (width * if giant { 0.22 } else { 0.3 }).max(1.5);
    if let Some(sy0) = g.at(&*host, skull[0], skull[2]) {
        let mut lowest = sy0;
        for off in [dir, [-dir[0], 0.0, -dir[2]], side, [-side[0], 0.0, -side[2]]] {
            if let Some(y) = g.at(&*host, skull[0] + off[0] * sr, skull[2] + off[2] * sr) {
                lowest = lowest.min(y);
            }
        }
        let sy = lowest.max((sy0 as f64 - sr).floor() as i32);
        let n = sr as i32 + 1;
        for x in -n..=n {
            for y in 0..=n {
                for z in -n..=n {
                    let d = ((x * x) as f64 + (y * y) as f64 * 1.3 + (z * z) as f64).sqrt();
                    if d <= sr && d > sr - 1.2 && rand() >= 1.0 / 6.0 {
                        put_block(host, level, skull[0] + x as f64, (sy + y) as f64, skull[2] + z as f64, rib, false);
                    }
                }
            }
        }
    }
    let scatter = (if giant { 900.0 } else { 160.0f64 }).min(length * width * 0.35) as i32;
    let flesh = plain(&*host, "rim:kaiju_flesh");
    let sinew = plain(&*host, "rim:kaiju_sinew");
    let blue = plain(&*host, "rim:kaiju_blue");
    for _ in 0..scatter {
        let u = (rand() - 0.5) * length * 1.1;
        let v = (rand() - 0.5) * width * 1.3;
        if u * u / (length * length * 0.3) + v * v / (width * width * 0.42) > 1.0 {
            continue;
        }
        let p = [cpos[0] + dir[0] * u + side[0] * v, 0.0, cpos[2] + dir[2] * u + side[2] * v];
        let Some(y) = g.at(&*host, p[0], p[2]) else { continue };
        let pick = (rand() * 10.0) as i32;
        if pick < 5 {
            put_block(host, level, p[0], y as f64, p[2], flesh, false);
            if giant && rand() < 1.0 / 3.0 {
                put_block(host, level, p[0], (y + 1) as f64, p[2], flesh, false);
            }
        } else if pick < 7 {
            put_block(host, level, p[0], y as f64, p[2], sinew, false);
        } else {
            put_block(host, level, p[0], y as f64, p[2], blue, true);
        }
    }
}

// ---- Bater e usar na carcaca ----------------------------------------------------------------

/// `skipAttackInteraction`: com o interior ligado, so avisa que se entra pela boca. Sem interior,
/// espada/machado tira couro (e as vezes fragmento de cerebro), picareta/pa/enxada tira osso e dente.
pub fn attacked(host: &mut dyn ServerHost, entity: EntityRef) {
    let id = entity.id();
    let Some(mut c) = get(host, id) else { return };
    let Some(player) = host.players().acting_player() else { return };
    let pe = player.entity();
    if interior::enabled() {
        interior::tell(host, pe, "message.rim.carcass_mouth", "gray", &[], true);
        return;
    }
    let blade = pe.run_command(host, "execute if items entity @s weapon.mainhand #minecraft:swords", PermissionLevel::Gamemasters, true)
        || pe.run_command(host, "execute if items entity @s weapon.mainhand #minecraft:axes", PermissionLevel::Gamemasters, true);
    let pick = !blade
        && (pe.run_command(host, "execute if items entity @s weapon.mainhand #minecraft:pickaxes", PermissionLevel::Gamemasters, true)
            || pe.run_command(host, "execute if items entity @s weapon.mainhand #minecraft:shovels", PermissionLevel::Gamemasters, true)
            || pe.run_command(host, "execute if items entity @s weapon.mainhand #minecraft:hoes", PermissionLevel::Gamemasters, true));
    if !blade && !pick {
        interior::tell(host, pe, "message.rim.carcass_tool", "gray", &[], true);
        return;
    }
    let Some(level) = entity.level(&*host) else { return };
    let now = level.game_time(&*host).unwrap_or(0);
    if with(|s| s.cooldown.get(&pe.id()).is_some_and(|t| now < *t)) {
        return;
    }
    with(|s| s.cooldown.insert(pe.id(), now + 8));
    let dim = dim_of(&*host, level);
    let (Some(eye), Some(pos)) = (pe.eye_position(&*host), entity.position(&*host)) else { return };
    let hit = [eye[0] + (pos[0] + c.center[0] - eye[0]) * 0.3, eye[1], eye[2] + (pos[2] + c.center[2] - eye[2]) * 0.3];
    particle(host, &dim, BLUE_DUST, hit, [0.3, 0.3, 0.3], 0.05, 10);
    sound(host, &dim, if pick { "minecraft:block.bone_block.hit" } else { "minecraft:entity.slime.squish" }, hit, 1.0, 0.6 + rand() as f32 * 0.2);
    let r = rand();
    let loot = if pick {
        if r < 0.5 {
            Some("rim:kaiju_bone")
        } else if r < 0.8 {
            Some("rim:kaiju_tooth")
        } else {
            None
        }
    } else if c.category >= 4 && r < 0.04 {
        Some("rim:kaiju_brain_fragment")
    } else if r < 0.65 {
        Some("rim:kaiju_hide")
    } else if r < 0.75 {
        Some("rim:kaiju_bone")
    } else {
        None
    };
    if let Some(item) = loot {
        drop_item(host, &dim, &c, pos, item);
    }
    c.harvests += 1;
    if c.harvests >= c.max_harvests {
        interior::tell(host, pe, "message.rim.carcass_stripped", "dark_aqua", &[], true);
        crumble(host, &dim, &c, pos);
        forget(id);
        entity.discard(host);
        return;
    }
    store(host, id, &c);
    put(id, c);
}

/// `interact`: frasco de vidro no corpo (sem interior) enche de Kaiju Blue.
pub fn bottle(host: &mut dyn ServerHost, entity: EntityRef, holding_bottle: bool) -> bool {
    let id = entity.id();
    if !holding_bottle || interior::enabled() {
        return false;
    }
    let Some(mut c) = get(host, id) else { return false };
    let Some(player) = host.players().acting_player() else { return false };
    let pe = player.entity();
    if c.blue_left <= 0 {
        interior::tell(host, pe, "message.rim.carcass_dry", "gray", &[], true);
        return true;
    }
    c.blue_left -= 1;
    pe.run_command(host, "clear @s[gamemode=!creative] minecraft:glass_bottle 1", PermissionLevel::Gamemasters, true);
    pe.run_command(host, "give @s rim:kaiju_blue_vial 1", PermissionLevel::Gamemasters, true);
    if let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) {
        let dim = dim_of(&*host, level);
        sound(host, &dim, "minecraft:item.bottle.fill", pos, 1.0, 0.7);
        crate::fx::play(host, entity, crate::fx::ev::BLUE_HISS, pos, 0.8, 0.8);
    }
    store(host, id, &c);
    put(id, c);
    true
}

// ---- Parasita -------------------------------------------------------------------------------

/// `KaijuParasiteEntity.tick` (servidor): sem hospedeiro por 3 min, some em fumaca.
pub fn parasite_tick(host: &mut dyn ServerHost, id: u32) {
    let n = with(|s| {
        let e = s.hostless.entry(id).or_insert(0);
        *e += 1;
        *e
    });
    let Some(e) = host.entity(id) else { return };
    // O molde do port e o zumbi, que queima no sol; o parasita do original (aranha) nao queima.
    if n == 1 {
        e.set_fire_immunity(host, true);
    }
    if e.is_on_fire(&*host) == Some(true) {
        e.extinguish_fire(host);
    }
    if n > HOSTLESS_LIFE && rand() < 1.0 / 40.0 {
        if let (Some(level), Some(p)) = (e.level(&*host), e.position(&*host)) {
            let dim = dim_of(&*host, level);
            particle(host, &dim, "smoke", [p[0], p[1] + 0.2, p[2]], [0.3, 0.1, 0.3], 0.01, 6);
            sound(host, &dim, "minecraft:entity.silverfish.death", p, 0.6, 0.5);
        }
        e.discard(host);
        with(|s| s.hostless.remove(&id));
    }
}

/// Frasco de amonia no parasita: vira parasita engarrafado.
pub fn bottle_parasite(host: &mut dyn ServerHost, id: u32) -> bool {
    let Some(e) = host.entity(id) else { return false };
    let Some(player) = host.players().acting_player() else { return false };
    let pe = player.entity();
    if let (Some(level), Some(p)) = (e.level(&*host), e.position(&*host)) {
        let dim = dim_of(&*host, level);
        sound(host, &dim, "minecraft:item.bottle.fill", p, 1.0, 0.6);
        particle(host, &dim, "item_slime", [p[0], p[1] + 0.3, p[2]], [0.2, 0.1, 0.2], 0.05, 8);
    }
    pe.run_command(host, "clear @s[gamemode=!creative] rim:ammonia_bottle 1", PermissionLevel::Gamemasters, true);
    pe.run_command(host, "give @s rim:bottled_skin_parasite 1", PermissionLevel::Gamemasters, true);
    e.discard(host);
    with(|s| s.hostless.remove(&id));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carcass_line_round_trips() {
        let c = Carcass {
            species: "knifehead".into(),
            category: 3,
            harvests: 1,
            max_harvests: 24,
            blue_left: 8,
            parasites: 18,
            age: 400,
            cell: 2,
            died_at: 1234,
            died_day: 5678,
            rest_length: 80.5,
            rest_width: 40.25,
            center: [1.5, 0.0, -2.25],
            mouth: [10.0, 3.0, -4.0],
            width: 48.0,
            height: 20.0,
            yaw: 90.0,
        };
        assert_eq!(Carcass::parse(&c.line()), Some(c));
    }

    #[test]
    fn every_kaiju_has_death_data() {
        for s in crate::stats::KAIJU {
            assert!(death_data(s.id).is_some(), "{}", s.id);
        }
    }
}
