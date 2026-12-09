//! `DestructionManager` do original: quebra de blocos em esfera (`destroySphere`), a fila que
//! quebra um tanto por tick (`tick`), o chao chamuscado (`scorchGround`) e os escombros
//! arremessados (`flingDebris` / `spawnDebris`, o `DebrisEntity`).
//!
//! O `DebrisEntity` do original e um bloco que voa girando, fere quem atinge e se desfaz ao tocar
//! o chao. Aqui ele e um bloco em queda do jogo, sem item, que esta fila acompanha: fere quem
//! atinge e se desfaz (particulas do bloco, `POOF`/`SPLASH`, som de escombro) antes de pousar.

use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::sync::Mutex;

use mod_api::{BlockMetadata, BlockState, EntityRef, HostBlockStates, LevelRef, ServerHost};

use crate::config;
use crate::fx::{self, Rng};

/// Forcas (`SOFT`..`CATACLYSMIC`).
pub const HEAVY: u8 = 3;
/// `GIANT_CRATER`: o raio de terreno de um gigante.
const GIANT_CRATER: f64 = 4.5;

struct Job {
    level: LevelRef,
    pos: [i32; 3],
    power: u8,
    terrain: bool,
    origin: [f64; 3],
    debris: f32,
    source: Option<u32>,
    giant: bool,
}

struct Debris {
    ent: u32,
    level: LevelRef,
    state: BlockState,
    scale: f32,
    life: u32,
    struck: Vec<u32>,
}

struct State {
    queue: VecDeque<Job>,
    debris: Vec<Debris>,
    rng: Rng,
}

static STATE: Mutex<State> = Mutex::new(State { queue: VecDeque::new(), debris: Vec::new(), rng: Rng(0x5EED_1234_ABCD) });

static KEYS: Mutex<Option<Particles>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct Particles {
    block: mod_api::ParticleKey,
    poof: mod_api::ParticleKey,
    splash: mod_api::ParticleKey,
}

pub fn register(r: &mut dyn mod_api::Registrar) {
    *KEYS.lock().unwrap() = Some(Particles {
        block: r.particle_key("minecraft:block"),
        poof: r.particle_key("minecraft:poof"),
        splash: r.particle_key("minecraft:splash"),
    });
}

/// `RimConfig.destructionLevel` aplicado ao pedido (0 = nada, 1 = so o macio, 2 = ate pesado,
/// 3 = um nivel acima); com `respectMobGriefing`, a regra `mob_griefing` desligada zera.
pub fn effective_power(host: &dyn mod_api::Host, level: LevelRef, requested: u8) -> u8 {
    let cfg = config::get();
    if cfg.respect_mob_griefing && !griefing(host, level) {
        return 0;
    }
    power_for(cfg.destruction_level, requested)
}

fn power_for(level: u8, requested: u8) -> u8 {
    match level {
        0 => 0,
        1 => requested.min(1),
        2 => requested.min(3),
        _ => requested + u8::from(requested >= 2),
    }
}

fn griefing(host: &dyn mod_api::Host, level: LevelRef) -> bool {
    for name in ["mob_griefing", "mobGriefing"] {
        if let Ok(Some(mod_api::GameRuleValue::Bool(b))) = level.game_rule(host, name) {
            return b;
        }
    }
    true
}

fn max_hardness(power: u8) -> f32 {
    match power {
        1 => 0.6,
        2 => 3.0,
        3 => 5.5,
        _ => 12.0,
    }
}

fn terrain_hardness(power: u8) -> f32 {
    match power {
        1 => 0.0,
        2 => 0.7,
        3 => 1.6,
        _ => 3.5,
    }
}

/// As tags que o original consulta.
struct Tags {
    immune: Option<mod_api::TagKey<mod_api::BlockKey>>,
    shatterable: Option<mod_api::TagKey<mod_api::BlockKey>>,
    trampleable: Option<mod_api::TagKey<mod_api::BlockKey>>,
    terrain: Option<mod_api::TagKey<mod_api::BlockKey>>,
    leaves: Option<mod_api::TagKey<mod_api::BlockKey>>,
}

impl Tags {
    fn new(host: &dyn mod_api::Host) -> Tags {
        let key = |n: &str| {
            let id = mod_api::Identifier::parse(n).ok()?;
            Some(host.tags().key(&id)?.typed::<mod_api::BlockKey>())
        };
        Tags {
            immune: key("rim:kaiju_immune"),
            shatterable: key("rim:shatterable"),
            trampleable: key("rim:trampleable"),
            terrain: key("rim:kaiju_terrain"),
            leaves: key("minecraft:leaves"),
        }
    }

    fn is(&self, host: &dyn mod_api::Host, state: BlockState, tag: Option<mod_api::TagKey<mod_api::BlockKey>>) -> bool {
        tag.is_some_and(|t| state.is_in_tag(host.tags(), t) == Some(true))
    }
}

fn name_of(host: &dyn mod_api::Host, state: BlockState) -> String {
    host.block_states().name(state.block()).map(|s| s.to_string()).unwrap_or_default()
}

/// Blocos com inventario (`Container`): o original so os poupa com `destroyContainers` desligado.
fn is_container(name: &str) -> bool {
    const C: &[&str] = &[
        "chest", "barrel", "shulker_box", "furnace", "smoker", "hopper", "dispenser", "dropper", "brewing_stand", "crafter",
        "chiseled_bookshelf", "decorated_pot", "lectern", "jukebox", "campfire",
    ];
    C.iter().any(|c| name.contains(c))
}

/// `canDestroy`.
fn can_destroy(host: &dyn mod_api::Host, tags: &Tags, state: BlockState, power: u8, terrain: bool) -> bool {
    let states = host.block_states();
    if power == 0 || states.is_air(state).unwrap_or(true) {
        return false;
    }
    let name = name_of(host, state);
    if matches!(name.as_str(), "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column") || states.is_fire(state) == Some(true) {
        return false;
    }
    if tags.is(host, state, tags.immune) {
        return false;
    }
    let Some(hardness) = states.destroy_speed(state) else { return false };
    if hardness < 0.0 {
        return false;
    }
    let soft = hardness <= 0.6
        || tags.is(host, state, tags.leaves)
        || tags.is(host, state, tags.shatterable)
        || tags.is(host, state, tags.trampleable)
        || states.replaceable(state) == Some(true);
    if !tags.is(host, state, tags.terrain) {
        if !soft && hardness > max_hardness(power) {
            return false;
        }
        if !config::get().destroy_containers && states.has_block_entity(state) == Some(true) && is_container(&name) {
            return false;
        }
        true
    } else {
        terrain && hardness <= terrain_hardness(power)
    }
}

/// `destroySphere(level, center, radius, power, terrain, debrisChance, source)`. `giant` = a fonte
/// e um `GiantBody` (todo Jaeger do port e Kaiju gigante): com `terrain`, primeiro a esfera inteira
/// sem terreno e depois o terreno so ate `min(raio x 0,45, 4,5)`.
#[allow(clippy::too_many_arguments)]
pub fn destroy_sphere(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], radius: f64, power: u8, terrain: bool, debris: f32, source: Option<EntityRef>, giant: bool) {
    let p = effective_power(&*host, level, power);
    if p == 0 || radius <= 0.0 {
        return;
    }
    let mut radius = radius;
    if terrain && giant {
        destroy_sphere(host, level, center, radius, power, false, debris, source, giant);
        radius = (radius * 0.45).min(GIANT_CRATER);
    }
    let tags = Tags::new(&*host);
    let r = radius.ceil() as i32;
    let c = [center[0].floor() as i32, center[1].floor() as i32, center[2].floor() as i32];
    let r2 = radius * radius;
    let mut list = Vec::new();
    {
        let mut st = STATE.lock().unwrap();
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    let d2 = (dx * dx + dy * dy + dz * dz) as f64;
                    if d2 > r2 * (0.75 + st.rng.f() * 0.35) {
                        continue;
                    }
                    let pos = [c[0] + dx, c[1] + dy, c[2] + dz];
                    let Some(state) = level.block_state(&*host, pos) else { continue };
                    if can_destroy(&*host, &tags, state, p, terrain) && !(!terrain && giant && name_of(&*host, state) == "minecraft:snow") {
                        list.push(pos);
                    }
                }
            }
        }
    }
    enqueue(host, level, list, center, p, terrain, debris, source, giant);
}

/// `shatter(level, center, radius, source)`: so o que e `rim:shatterable` (vidro, gelo...), numa
/// esfera achatada embaixo (`-r/2 .. r`), forca 1 na fila. O urro dos Kaiju.
pub fn shatter(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], radius: f64, source: Option<EntityRef>) {
    if effective_power(&*host, level, 1) == 0 || radius <= 0.0 {
        return;
    }
    let tags = Tags::new(&*host);
    let r = radius.ceil() as i32;
    let c = [center[0].floor() as i32, center[1].floor() as i32, center[2].floor() as i32];
    let mut list = Vec::new();
    for dx in -r..=r {
        for dy in (-r / 2)..=r {
            for dz in -r..=r {
                let pos = [c[0] + dx, c[1] + dy, c[2] + dz];
                let d2: f64 = (0..3).map(|i| (pos[i] as f64 + 0.5 - center[i]).powi(2)).sum();
                if d2 > radius * radius {
                    continue;
                }
                let Some(state) = level.block_state(&*host, pos) else { continue };
                if tags.is(&*host, state, tags.shatterable) && !tags.is(&*host, state, tags.immune) {
                    list.push(pos);
                }
            }
        }
    }
    enqueue(host, level, list, center, 1, false, 0.0, source, true);
}

/// `destroyBoxNow(level, box, origin, power, debrisChance, source, limit, terrain)`: quebra ja os
/// `limit` blocos mais perto da origem (1 em 3 com o efeito do jogo, ate 3 escombros) e poe o resto
/// na frente da fila. Devolve quantos solidos quebrou; 12 ou mais solidos fazem o `COLLAPSE`.
#[allow(clippy::too_many_arguments)]
pub fn destroy_box_now(host: &mut dyn ServerHost, level: LevelRef, min: [f64; 3], max: [f64; 3], origin: [f64; 3], power: u8, debris: f32, source: Option<EntityRef>, limit: usize, terrain: bool) -> usize {
    let p = effective_power(&*host, level, power);
    if p == 0 {
        return 0;
    }
    let tags = Tags::new(&*host);
    let lo = [min[0].floor() as i32, min[1].floor() as i32, min[2].floor() as i32];
    let hi = [max[0].floor() as i32, max[1].floor() as i32, max[2].floor() as i32];
    // Um gigante varre caixas enormes: um teto para nao travar o tick.
    if (hi[0] - lo[0] + 1) as i64 * (hi[1] - lo[1] + 1) as i64 * (hi[2] - lo[2] + 1) as i64 > 400_000 {
        return 0;
    }
    let mut list: Vec<([i32; 3], BlockState)> = Vec::new();
    for x in lo[0]..=hi[0] {
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                let pos = [x, y, z];
                let Some(state) = level.block_state(&*host, pos) else { continue };
                if host.block_states().is_air(state).unwrap_or(true) {
                    continue;
                }
                if can_destroy(&*host, &tags, state, p, terrain) && !(!terrain && source.is_some() && name_of(&*host, state) == "minecraft:snow") {
                    list.push((pos, state));
                }
            }
        }
    }
    if list.is_empty() {
        return 0;
    }
    let d2 = |p: &[i32; 3]| (0..3).map(|i| (p[i] as f64 + 0.5 - origin[i]).powi(2)).sum::<f64>();
    list.sort_by(|a, b| d2(&a.0).total_cmp(&d2(&b.0)));
    let now = limit.min(list.len());
    {
        let mut st = STATE.lock().unwrap();
        for (pos, _) in list[now..].iter().rev() {
            if st.queue.len() >= 6000 {
                break;
            }
            st.queue.push_front(Job { level, pos: *pos, power: p, terrain, origin, debris, source: source.map(|e| e.id()), giant: true });
        }
    }
    let cfg = config::get();
    let keys = *KEYS.lock().unwrap();
    let mut debris_left = if cfg.debris { 3 } else { 0 };
    let mut broken = 0;
    for (i, (pos, state)) in list[..now].iter().enumerate() {
        let (roll, roll_debris) = {
            let mut st = STATE.lock().unwrap();
            (st.rng.f(), st.rng.f() as f32)
        };
        if i % 3 == 0 {
            let _ = level.destroy_block(host, *pos, roll < cfg.block_drop_chance, None, source, false);
        } else {
            level.remove_block(host, *pos, false);
            if let Some(k) = keys {
                let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
                level.send_particles(host, &mod_api::ParticleOptions::simple(k.block), Some(*state), at, [0.3; 3], 0.05, 3);
            }
        }
        let states = host.block_states();
        let flimsy = states.replaceable(*state) == Some(true) || states.destroy_speed(*state).unwrap_or(0.0) < 0.5 || tags.is(&*host, *state, tags.leaves);
        if debris_left > 0 && roll_debris < debris && states.replaceable(*state) != Some(true) {
            debris_left -= 1;
            spawn_debris(host, level, *pos, *state, origin);
        }
        if !flimsy {
            broken += 1;
        }
    }
    if broken >= 12 {
        if let Some(src) = source {
            let size = (2.0 + broken as f64 * 0.15).min(10.0) as f32;
            crate::fxc::send(host, src, &[crate::fxc::Msg::new(crate::fxc::kind::COLLAPSE, origin, size, [0.0; 3], 0)]);
        }
    }
    broken
}

#[allow(clippy::too_many_arguments)]
fn enqueue(host: &mut dyn ServerHost, level: LevelRef, mut list: Vec<[i32; 3]>, origin: [f64; 3], power: u8, terrain: bool, debris: f32, source: Option<EntityRef>, giant: bool) {
    if list.is_empty() {
        return;
    }
    let d2 = |p: &[i32; 3]| (0..3).map(|i| (p[i] as f64 + 0.5 - origin[i]).powi(2)).sum::<f64>();
    list.sort_by(|a, b| d2(a).total_cmp(&d2(b)));
    if list.len() >= 30 && power >= 2 {
        if let Some(src) = source {
            let size = (2.0 + (list.len() as f64).sqrt() * 0.6).min(12.0) as f32;
            crate::fxc::send(host, src, &[crate::fxc::Msg::new(crate::fxc::kind::COLLAPSE, origin, size, [0.0; 3], 0)]);
        }
    }
    let cap = if giant { 24000 } else { 6000 };
    let mut st = STATE.lock().unwrap();
    for pos in list {
        if st.queue.len() >= cap {
            break;
        }
        st.queue.push_back(Job { level, pos, power, terrain, origin, debris, source: source.map(|e| e.id()), giant });
    }
}

/// `DestructionManager.tick`: quebra a fila (`maxBlocksDestroyedPerTick`, um gigante gasta 1/4),
/// os 10 primeiros com o efeito do jogo, os outros so somem (1 em 3 com particulas); escombros
/// (no maximo 8 por tick) e o som deles (2). Depois, os escombros em voo.
pub fn tick(host: &mut dyn ServerHost) {
    let cfg = config::get();
    let keys = *KEYS.lock().unwrap();
    let mut budget = cfg.max_blocks_per_tick as f32;
    let mut fx_budget = 10;
    let mut debris_budget = if cfg.debris { 8 } else { 0 };
    let mut sound_budget = 2;
    let mut tags: Option<Tags> = None;
    loop {
        if budget <= 0.0 {
            break;
        }
        let Some(job) = STATE.lock().unwrap().queue.pop_front() else { break };
        budget -= if job.giant { 0.25 } else { 1.0 };
        if !job.level.is_loaded(&*host, job.pos) {
            continue;
        }
        let Some(state) = job.level.block_state(&*host, job.pos) else { continue };
        let tags = tags.get_or_insert_with(|| Tags::new(&*host));
        if !can_destroy(&*host, tags, state, job.power, job.terrain) {
            continue;
        }
        let (roll, roll_debris) = {
            let mut st = STATE.lock().unwrap();
            (st.rng.f(), st.rng.f())
        };
        let drop = roll < cfg.block_drop_chance * if job.giant { 0.25 } else { 1.0 };
        let source = job.source.and_then(|id| host.entity(id));
        if fx_budget > 0 || drop {
            fx_budget -= 1;
            let _ = job.level.destroy_block(host, job.pos, drop, None, source, false);
        } else {
            job.level.remove_block(host, job.pos, false);
            if roll_debris < 1.0 / 3.0 {
                if let Some(k) = keys {
                    let at = [job.pos[0] as f64 + 0.5, job.pos[1] as f64 + 0.5, job.pos[2] as f64 + 0.5];
                    job.level.send_particles(host, &mod_api::ParticleOptions::simple(k.block), Some(state), at, [0.3; 3], 0.05, 4);
                }
            }
        }
        let flimsy = host.block_states().replaceable(state) == Some(true);
        if debris_budget > 0 && job.debris > 0.0 && !flimsy && (STATE.lock().unwrap().rng.f() as f32) < job.debris {
            debris_budget -= 1;
            if let Some(e) = spawn_debris(host, job.level, job.pos, state, job.origin) {
                if sound_budget > 0 {
                    sound_budget -= 1;
                    let pitch = 0.8 + STATE.lock().unwrap().rng.f() as f32 * 0.3;
                    let at = [job.pos[0] as f64 + 0.5, job.pos[1] as f64 + 0.5, job.pos[2] as f64 + 0.5];
                    fx::play(host, e, fx::ev::DEBRIS, at, 1.5, pitch);
                }
            }
        }
    }
    tick_debris(host, keys);
}

/// `spawnDebris`: sai do centro do bloco para longe da origem.
fn spawn_debris(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], state: BlockState, origin: [f64; 3]) -> Option<EntityRef> {
    let center = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    let mut away = [center[0] - origin[0], center[1] - origin[1], center[2] - origin[2]];
    let (speed, v) = {
        let mut st = STATE.lock().unwrap();
        let r = &mut st.rng;
        let len = (away[0] * away[0] + away[1] * away[1] + away[2] * away[2]).sqrt();
        if len < 0.01 {
            let (a, b) = (r.g(), r.g());
            let l = (a * a + b * b).sqrt().max(1e-6);
            away = [a / l, 0.0, b / l];
        } else {
            away = [away[0] / len, away[1] / len, away[2] / len];
        }
        let speed = 0.35 + r.f() * 0.5;
        let v = [away[0] * speed + r.g() * 0.08, 0.45 + r.f() * 0.55, away[2] * speed + r.g() * 0.08];
        (speed, v)
    };
    let _ = speed;
    add_debris(host, level, state, center, v)
}

/// `flingDebris(level, center, count, speed)`: lascas do chao sob `center` jogadas para cima.
pub fn fling_debris(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], count: i32, speed: f64) {
    if !config::get().debris {
        return;
    }
    let tags = Tags::new(&*host);
    for _ in 0..count {
        let (gx, gz, a, s1, s2) = {
            let mut st = STATE.lock().unwrap();
            let r = &mut st.rng;
            (r.g(), r.g(), r.f() * std::f64::consts::TAU, r.f(), r.f())
        };
        let mut below = [(center[0] + gx * 1.5).floor() as i32, (center[1] - 0.5).floor() as i32, (center[2] + gz * 1.5).floor() as i32];
        let mut state = level.block_state(&*host, below);
        let air = |h: &dyn mod_api::Host, s: Option<BlockState>| s.is_none_or(|s| h.block_states().is_air(s).unwrap_or(true));
        let mut k = 0;
        while k < 3 && air(&*host, state) {
            below[1] -= 1;
            state = level.block_state(&*host, below);
            k += 1;
        }
        let Some(state) = state else { continue };
        if air(&*host, Some(state)) || tags.is(&*host, state, tags.immune) {
            continue;
        }
        let wet = state.fluid_state(&host.block_states()).is_some_and(|f| !f.is_empty());
        if wet {
            continue;
        }
        let s = speed * (0.6 + s1 * 0.6);
        let v = [a.cos() * s * 0.6, s * (0.9 + s2 * 0.5), a.sin() * s * 0.6];
        add_debris(host, level, state, [center[0], center[1] + 0.6, center[2]], v);
    }
}

fn add_debris(host: &mut dyn ServerHost, level: LevelRef, state: BlockState, at: [f64; 3], v: [f64; 3]) -> Option<EntityRef> {
    let mut falling = mod_api::Falling::default();
    falling.drop_item = false;
    falling.hurts = false;
    let e = level.spawn_falling_block(host, state, at, v, falling).ok().flatten()?;
    let mut st = STATE.lock().unwrap();
    let scale = 0.45 + st.rng.f() as f32 * 0.5;
    if st.debris.len() < 400 {
        st.debris.push(Debris { ent: e.id(), level, state, scale, life: 0, struck: Vec::new() });
    }
    Some(e)
}

/// O voo de cada escombro: fere quem atinge (menos Jaegers e Kaiju) e se desfaz no chao, numa
/// parede, na agua ou depois de 140 ticks, antes que o bloco em queda pouse e vire bloco.
fn tick_debris(host: &mut dyn ServerHost, keys: Option<Particles>) {
    let list = std::mem::take(&mut STATE.lock().unwrap().debris);
    let mut keep = Vec::with_capacity(list.len());
    for mut d in list {
        let Some(e) = host.entity(d.ent) else { continue };
        if e.is_alive(&*host) != Some(true) {
            continue;
        }
        let Some(p) = e.position(&*host) else { continue };
        let v = e.delta_movement(&*host).unwrap_or([0.0; 3]);
        d.life += 1;
        // Quem o escombro atinge.
        let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let mut hit = Vec::new();
        let _ = d.level.visit_entities_in(&*host, [p[0] - 0.74, p[1] - 0.25, p[2] - 0.74], [p[0] + 0.74, p[1] + 1.23, p[2] + 0.74], &mut |o| {
            if o.id() != d.ent && !d.struck.contains(&o.id()) {
                hit.push(o);
            }
            ControlFlow::Continue(())
        });
        for o in hit {
            let kind = o.kind(&*host).and_then(|k| k.id(&*host)).map(|s| s.to_string()).unwrap_or_default();
            if kind.starts_with("rim:") || kind == "minecraft:falling_block" || kind == "minecraft:item" {
                continue;
            }
            d.struck.push(o.id());
            let dmg = 3.0 + d.scale * 5.0 * (speed * 2.0).min(1.5) as f32;
            let _ = o.hurt(host, "rim:debris", dmg, Some(e), None);
        }
        let wet = e.is_in_water(&*host) == Some(true);
        let wall = e.horizontal_collision(&*host) == Some(true);
        let ground = e.on_ground(&*host) == Some(true);
        // Onde estara no fim deste tick (gravidade 0,04 do bloco em queda): se ali ja ha bloco, pousaria.
        let next = [p[0] + v[0], p[1] + v[1] - 0.04 - 0.05, p[2] + v[2]];
        let landing = v[1] <= 0.0 && {
            let b = [next[0].floor() as i32, next[1].floor() as i32, next[2].floor() as i32];
            d.level.block_state(&*host, b).is_some_and(|s| !host.block_states().is_air(s).unwrap_or(true))
        };
        if (ground && d.life > 3) || wall || d.life > 140 || wet || landing {
            shatter_debris(host, &d, e, p, wet, keys);
            continue;
        }
        keep.push(d);
    }
    let mut st = STATE.lock().unwrap();
    keep.append(&mut st.debris);
    st.debris = keep;
}

/// `DebrisEntity.shatter`.
fn shatter_debris(host: &mut dyn ServerHost, d: &Debris, e: EntityRef, p: [f64; 3], wet: bool, keys: Option<Particles>) {
    if let Some(k) = keys {
        d.level.send_particles(host, &mod_api::ParticleOptions::simple(k.block), Some(d.state), [p[0], p[1] + 0.3, p[2]], [0.3; 3], 0.12, 14);
        if wet {
            d.level.send_particles(host, &mod_api::ParticleOptions::simple(k.splash), None, [p[0], p[1] + 0.5, p[2]], [0.4, 0.1, 0.4], 0.1, 12);
        } else {
            d.level.send_particles(host, &mod_api::ParticleOptions::simple(k.poof), None, [p[0], p[1] + 0.2, p[2]], [0.2, 0.1, 0.2], 0.02, 2);
        }
    }
    let (roll, pitch) = {
        let mut st = STATE.lock().unwrap();
        (st.rng.f(), 0.9 + st.rng.f() as f32 * 0.3)
    };
    if roll < 1.0 / 3.0 {
        fx::play(host, e, fx::ev::DEBRIS, p, 0.8, pitch);
    }
    e.discard(host);
}

/// `scatterFire(level, center, radius, attempts)`: com `impactFires`, fogo em pontos ao acaso do
/// quadrado (altura -1 a +1) que estejam no ar sobre um bloco solido.
pub fn scatter_fire(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], radius: f64, attempts: i32) {
    if !config::get().impact_fires || effective_power(&*host, level, 1) == 0 {
        return;
    }
    let (fire, soul) = {
        let states = host.block_states();
        let st_of = |n: &str| states.key(n).and_then(|k| states.default_state(k).ok());
        (st_of("minecraft:fire"), st_of("minecraft:soul_fire"))
    };
    let Some(fire) = fire else { return };
    let flags = mod_api::BlockUpdateFlags::NEIGHBORS | mod_api::BlockUpdateFlags::CLIENTS;
    for _ in 0..attempts {
        let (a, b, c) = {
            let mut st = STATE.lock().unwrap();
            (st.rng.f(), st.rng.f(), (st.rng.f() * 3.0).floor())
        };
        let pos = [
            (center[0] + (a - 0.5) * 2.0 * radius).floor() as i32,
            (center[1] + c - 1.0).floor() as i32,
            (center[2] + (b - 0.5) * 2.0 * radius).floor() as i32,
        ];
        let below = [pos[0], pos[1] - 1, pos[2]];
        let states = host.block_states();
        let air = level.block_state(&*host, pos).is_some_and(|s| states.is_air(s) == Some(true));
        let Some(under) = level.block_state(&*host, below) else { continue };
        if !air || states.is_solid_render(under) != Some(true) {
            continue;
        }
        // `BaseFireBlock.getState`: fogo das almas sobre areia/solo das almas.
        let name = name_of(&*host, under);
        let f = if matches!(name.as_str(), "minecraft:soul_sand" | "minecraft:soul_soil") { soul.unwrap_or(fire) } else { fire };
        let _ = level.set_block(host, pos, f, flags);
    }
}

/// `ShockwaveManager.spawn` (a parte do terreno): `flingDebris(min(24 no gigante, 10), 2 + r/2)`,
/// e com `shatter` a esfera macia `r x 0,8` (forca 1) e, no gigante, `r x 0,5` (forca 2).
pub fn shockwave(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], max_radius: f64, shatter: bool, source: Option<EntityRef>, giant: bool) {
    let n = (2.0 + max_radius * 0.5).min(if giant { 24.0 } else { 10.0 }) as i32;
    fling_debris(host, level, center, n, 0.5 + max_radius * 0.04);
    if shatter {
        let up = [center[0], center[1] + 1.0, center[2]];
        destroy_sphere(host, level, up, max_radius * 0.8, 1, false, 0.0, source, giant);
        if giant {
            destroy_sphere(host, level, up, max_radius * 0.5, 2, false, 0.15, source, giant);
        }
    }
}

/// `scorchGround(level, center, radius)`: 1 em 3 colunas do disco viram terra/terra grossa
/// (grama, podzol, micelio), terra (caminho, cultivo) ou tijolo rachado.
pub fn scorch_ground(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], radius: f64) {
    if effective_power(&*host, level, 2) == 0 {
        return;
    }
    let states = host.block_states();
    let st_of = |n: &str| states.key(n).and_then(|k| states.default_state(k).ok());
    let (dirt, coarse, cracked) = (st_of("minecraft:dirt"), st_of("minecraft:coarse_dirt"), st_of("minecraft:cracked_stone_bricks"));
    let r = radius.ceil() as i32;
    let c = [center[0].floor() as i32, center[1].floor() as i32, center[2].floor() as i32];
    let flags = mod_api::BlockUpdateFlags::NEIGHBORS | mod_api::BlockUpdateFlags::CLIENTS;
    let mut writes: Vec<([i32; 3], Option<BlockState>)> = Vec::new();
    for dx in -r..=r {
        for dz in -r..=r {
            if (dx * dx + dz * dz) as f64 > radius * radius {
                continue;
            }
            let (pick, coin) = {
                let mut st = STATE.lock().unwrap();
                (st.rng.f() < 1.0 / 3.0, st.rng.f() < 0.5)
            };
            if !pick {
                continue;
            }
            let mut dy = 1;
            while dy >= -2 {
                let pos = [c[0] + dx, c[1] + dy, c[2] + dz];
                let Some(s) = level.block_state(&*host, pos) else { break };
                let name = name_of(&*host, s);
                match name.as_str() {
                    "minecraft:grass_block" | "minecraft:podzol" | "minecraft:mycelium" => {
                        writes.push((pos, if coin { coarse } else { dirt }));
                        break;
                    }
                    "minecraft:dirt_path" | "minecraft:farmland" => {
                        writes.push((pos, dirt));
                        break;
                    }
                    "minecraft:stone_bricks" => {
                        writes.push((pos, cracked));
                        break;
                    }
                    _ => {}
                }
                if !host.block_states().is_air(s).unwrap_or(true) {
                    break;
                }
                dy -= 1;
            }
        }
    }
    for (pos, s) in writes {
        if let Some(s) = s {
            let _ = level.set_block(host, pos, s, flags);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forca_efetiva_segue_destruction_level() {
        assert_eq!(power_for(0, 3), 0);
        assert_eq!(power_for(1, 3), 1);
        assert_eq!(power_for(2, 3), 3);
        assert_eq!(power_for(2, 4), 3);
        assert_eq!(power_for(3, 3), 4);
        assert_eq!(power_for(3, 1), 1);
    }

    #[test]
    fn dureza_por_forca() {
        assert_eq!(max_hardness(3), 5.5);
        assert_eq!(terrain_hardness(3), 1.6);
        assert!(is_container("minecraft:chest") && !is_container("minecraft:stone"));
    }
}
