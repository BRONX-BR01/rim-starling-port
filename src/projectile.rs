//! Projeteis de verdade (entidades), como no Rim original: `PlasmaBoltEntity` (raio de plasma,
//! granada dos canhoes de ombro, raio do Plasmacaster), `JaegerMissileEntity` (missil teleguiado do
//! Striker) e `KaijuProjectileEntity` (cuspe de acido e espinhos dos Kaiju).
//!
//! Cada um e uma entidade com estado proprio salvo no mundo (anexo `rim:projectile`), fisica
//! (velocidade, gravidade, direcao), caixa de colisao e impacto: bate em bloco (raio do mundo) ou nas
//! caixas do corpo dos gigantes (`CombatUtil.projectileHit`), e explode com dano em area.

use crate::fx;
use crate::giant::Aabb;
use crate::hits::{self, Target, Who, World};
use crate::jserver::{self, HitKind, Incoming, Jaegers, Kinds};
use crate::server::{self, Mobs};
use mod_api::{
    AttachmentCodec, AttachmentDescriptor, AttachmentError, AttachmentKey, AttachmentSyncCodec, ClipBlock, ClipFluid,
    ClipOutcome, CollisionContext, EntityRef, Holder, PermissionLevel, Registrar, ServerHost, Tag,
};
use std::sync::OnceLock;

/// Tipos (o `kind` do original e o tipo de entidade).
pub const PLASMA: u8 = 0;
pub const SHELL: u8 = 1;
pub const REPEATER: u8 = 2;
pub const MISSILE: u8 = 10;
pub const SPINE: u8 = 20;
pub const ACID: u8 = 21;

/// Entidade de cada tipo (nomes e tamanhos do `ModEntities` original).
pub fn entity_of(kind: u8) -> &'static str {
    match kind {
        MISSILE => "rim:missile",
        SPINE | ACID => "rim:kaiju_projectile",
        _ => "rim:plasma_bolt",
    }
}

/// Estado do projetil (o que o original salva + o que ele guarda em campos).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Proj {
    pub kind: u8,
    pub scale: f32,
    pub damage: f32,
    pub splash: f32,
    pub radius: f64,
    /// Jaeger ou Kaiju que disparou, e o piloto (dono do dano).
    pub source: u32,
    pub owner: u32,
    /// Missil: alvo seguido e ponto mirado.
    pub target: u32,
    pub target_point: [f64; 3],
    pub vel: [f64; 3],
    pub life: i32,
    /// Ja recebeu o estado (um projetil sem estado e descartado).
    pub live: bool,
}

fn d(v: f64) -> Tag {
    Tag::Double(v.to_bits())
}

fn encode(p: &Proj) -> mod_api::Compound {
    [
        ("Kind".into(), Tag::Int(p.kind as i32)),
        ("Scale".into(), d(p.scale as f64)),
        ("Damage".into(), d(p.damage as f64)),
        ("Splash".into(), d(p.splash as f64)),
        ("Radius".into(), d(p.radius)),
        ("Source".into(), Tag::Int(p.source as i32)),
        ("Owner".into(), Tag::Int(p.owner as i32)),
        ("Target".into(), Tag::Int(p.target as i32)),
        ("Tx".into(), d(p.target_point[0])),
        ("Ty".into(), d(p.target_point[1])),
        ("Tz".into(), d(p.target_point[2])),
        ("Vx".into(), d(p.vel[0])),
        ("Vy".into(), d(p.vel[1])),
        ("Vz".into(), d(p.vel[2])),
        ("Life".into(), Tag::Int(p.life)),
        ("Live".into(), Tag::Int(p.live as i32)),
    ]
    .into()
}

fn decode(t: &mod_api::Compound) -> Result<Proj, AttachmentError> {
    let int = |k: &str| match t.get(&k.into()) {
        Some(Tag::Int(n)) => Ok(*n),
        _ => Err(AttachmentError::Decode),
    };
    let dbl = |k: &str| match t.get(&k.into()) {
        Some(Tag::Double(n)) => Ok(f64::from_bits(*n)),
        _ => Err(AttachmentError::Decode),
    };
    Ok(Proj {
        kind: int("Kind")? as u8,
        scale: dbl("Scale")? as f32,
        damage: dbl("Damage")? as f32,
        splash: dbl("Splash")? as f32,
        radius: dbl("Radius")?,
        source: int("Source")? as u32,
        owner: int("Owner")? as u32,
        target: int("Target")? as u32,
        target_point: [dbl("Tx")?, dbl("Ty")?, dbl("Tz")?],
        vel: [dbl("Vx")?, dbl("Vy")?, dbl("Vz")?],
        life: int("Life")?,
        live: int("Live")? != 0,
    })
}

const SAVE: AttachmentCodec<Proj> = AttachmentCodec { encode: |p, _| Ok(Some(encode(p))), decode: |t, _| decode(t) };

/// O cliente so precisa do tipo e do tamanho (para desenhar).
const SYNC: AttachmentSyncCodec<Proj> = AttachmentSyncCodec {
    encode: |p, _, _| Ok(Some([("k".into(), Tag::Int(p.kind as i32)), ("s".into(), d(p.scale as f64))].into())),
    decode: |t, _| {
        let kind = match t.get(&"k".into()) {
            Some(Tag::Int(n)) => *n as u8,
            _ => return Err(AttachmentError::Decode),
        };
        let scale = match t.get(&"s".into()) {
            Some(Tag::Double(n)) => f64::from_bits(*n) as f32,
            _ => 1.0,
        };
        Ok(Proj { kind, scale, ..Proj::default() })
    },
};

static KEY: OnceLock<AttachmentKey<Proj>> = OnceLock::new();

pub fn register(r: &mut dyn Registrar) -> Option<AttachmentKey<Proj>> {
    let k = r.register_attachment_type(AttachmentDescriptor::new("rim:projectile", Proj::default).serialize(SAVE).sync(SYNC)).ok()?;
    let _ = KEY.set(k.clone());
    Some(k)
}

pub fn key() -> Option<&'static AttachmentKey<Proj>> {
    KEY.get()
}

/// Cria o projetil no mundo (`level.addFreshEntity`). Devolve a entidade.
pub fn spawn(host: &mut dyn ServerHost, level: mod_api::LevelRef, at: [f64; 3], mut p: Proj) -> Option<EntityRef> {
    let key = KEY.get()?;
    let e = level.summon(host, entity_of(p.kind), at, mod_api::Compound::new()).ok().flatten()?;
    p.live = true;
    key.set(host, Holder::Entity(e.id()), p).ok()?;
    Some(e)
}

/// `KaijuProjectileEntity.launchAt`: velocidade para cair em `target` com a gravidade do tipo.
pub fn launch_at(kind: u8, from: [f64; 3], target: [f64; 3], speed: f32) -> [f64; 3] {
    let delta = [target[0] - from[0], target[1] - from[1], target[2] - from[2]];
    let horizontal = (delta[0] * delta[0] + delta[2] * delta[2]).sqrt();
    let gravity = if kind == ACID { 0.05 } else { 0.015 };
    let flight = (horizontal / speed as f64).max(4.0);
    let vy = delta[1] / flight + 0.5 * gravity * flight;
    [delta[0] / flight, vy, delta[2] / flight]
}

/// O que um projetil acertou neste tick.
enum Hit {
    Miss,
    Block([f64; 3]),
    Body(Target, [f64; 3]),
}

/// `CombatUtil.projectileHit`: raio do mundo ate onde o movimento leva, depois as caixas dos corpos
/// (crescidas 0,3) entre o comeco e esse ponto; vale o mais perto.
fn trace(host: &mut dyn ServerHost, world: &World, level: mod_api::LevelRef, me: EntityRef, from: [f64; 3], motion: [f64; 3], can_hit: &dyn Fn(&Target) -> bool) -> Hit {
    let mut to = [from[0] + motion[0], from[1] + motion[1], from[2] + motion[2]];
    let mut block = None;
    if let Ok(ClipOutcome::Hit(h)) = level.clip(&*host, from, to, ClipBlock::Collider, ClipFluid::None, CollisionContext::Entity(me)) {
        if !h.miss {
            to = h.location;
            block = Some(h.location);
        }
    }
    let len = hits::dist2(from, to).sqrt();
    let mid = [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5, (from[2] + to[2]) * 0.5];
    let mut best: Option<(Target, [f64; 3], f64)> = None;
    for t in hits::gather(host, world, level, &[me.id()], mid, len * 0.5 + 2.0) {
        if !can_hit(&t) {
            continue;
        }
        let at = if t.boxes.iter().any(|b| b.inflate(0.3).contains(from)) { Some(from) } else { t.clip(from, to, 0.3) };
        if let Some(at) = at {
            let dd = hits::dist2(from, at);
            if best.as_ref().map_or(true, |b| dd < b.2) {
                best = Some((t, at, dd));
            }
        }
    }
    match (best, block) {
        (Some((t, at, _)), _) => Hit::Body(t, at),
        (None, Some(b)) => Hit::Block(b),
        _ => Hit::Miss,
    }
}

/// Dano de projetil do Jaeger num alvo (pipeline do alvo: Kaiju, outro Jaeger, gente).
fn jaeger_damage(host: &mut dyn ServerHost, world: &World, me: EntityRef, p: &Proj, t: &Target, amount: f32, dtype: &str, from: [f64; 3], knock: f64) {
    let source = host.entity(p.source).unwrap_or(me);
    match t.who {
        Who::Kaiju(ks) => {
            let push = knock_vec(t.pos, from, knock * (1.0 - crate::giant::kaiju_giant(ks.id).knockback_resistance as f64 * 0.85));
            // O tiro pega onde o projetil esta; o dono (Jaeger) conta para os membros.
            let by = (p.owner != 0).then_some(p.owner).filter(|o| world.jaegers.lock().unwrap().contains_key(o));
            let hit = server::JaegerHit { dmg: amount, push, at: Some(t.nearest_point(from)), by, ..Default::default() };
            let mut mobs = world.kaiju.lock().unwrap();
            let id = t.id();
            let ms = mobs.entry(id).or_insert_with(|| server::MobState::new(server::max_health(ks), id));
            server::receive_jaeger_hit(ms, ks, &hit);
        }
        Who::Jaeger(_) => {
            let inc = Incoming { dmg: amount * crate::config::get().jaeger_vs_jaeger, kind: HitKind::Ranged, from, kaiju: 0 };
            jserver::hit_jaeger(world.jaegers, host, t.ent, &inc);
        }
        _ => {
            let causing = host.entity(p.owner).or(Some(source));
            let _ = t.ent.hurt(host, dtype, amount, Some(me), causing);
            let (dx, dz) = (t.pos[0] - from[0], t.pos[2] - from[2]);
            let l = (dx * dx + dz * dz).sqrt().max(1e-4);
            if let Some(lv) = host.living(t.ent) { let _ = lv.knockback(host, knock, [-dx / l, -dz / l]); }
        }
    }
}

fn knock_vec(at: [f64; 3], from: [f64; 3], strength: f64) -> [f64; 2] {
    let (dx, dz) = (at[0] - from[0], at[2] - from[2]);
    let l = (dx * dx + dz * dz).sqrt();
    if l < 1e-2 {
        [0.0, 0.0]
    } else {
        [dx / l * strength, dz / l * strength]
    }
}

/// Um tick do projetil. Devolve false quando ele acabou (a entidade e descartada).
pub fn tick(host: &mut dyn ServerHost, world: &World, me: EntityRef, p: &mut Proj) -> bool {
    let Some(level) = me.level(&*host) else { return false };
    let Some(pos) = me.position(&*host) else { return false };
    if !p.live {
        return false;
    }
    p.life += 1;
    match p.kind {
        MISSILE => tick_missile(host, world, level, me, pos, p),
        SPINE | ACID => tick_kaiju(host, world, level, me, pos, p),
        _ => tick_bolt(host, world, level, me, pos, p),
    }
}

/// Filtro do Jaeger (`canHitEntity`): nem o proprio Jaeger nem o piloto dele; so seres vivos.
fn jaeger_filter(p: &Proj) -> impl Fn(&Target) -> bool + use<> {
    let (source, owner) = (p.source, p.owner);
    move |t: &Target| t.id() != source && t.id() != owner
}

fn tick_bolt(host: &mut dyn ServerHost, world: &World, level: mod_api::LevelRef, me: EntityRef, pos: [f64; 3], p: &mut Proj) -> bool {
    if p.life > 100 {
        return false;
    }
    let filter = jaeger_filter(p);
    match trace(host, world, level, me, pos, p.vel, &filter) {
        Hit::Body(t, at) => {
            // `onHitEntity`: dano cheio no alvo, depois a explosao.
            jaeger_damage(host, world, me, p, &t, p.damage, "rim:jaeger_plasma", at, 0.0);
            bolt_explode(host, world, level, me, p, at);
            return false;
        }
        Hit::Block(at) => {
            bolt_explode(host, world, level, me, p, at);
            return false;
        }
        Hit::Miss => {}
    }
    if p.kind == SHELL {
        p.vel[1] -= 0.015;
    }
    let next = [pos[0] + p.vel[0], pos[1] + p.vel[1], pos[2] + p.vel[2]];
    fx::show(host, me, &fx::bolt_trail_cmds(pos, next, p.kind, p.scale));
    move_to(host, me, next, p.vel);
    true
}

fn bolt_explode(host: &mut dyn ServerHost, world: &World, level: mod_api::LevelRef, me: EntityRef, p: &Proj, at: [f64; 3]) {
    let size = match p.kind {
        SHELL => 2.4,
        REPEATER => 0.6,
        _ => 1.4,
    } * p.scale;
    let filter = jaeger_filter(p);
    for t in hits::gather(host, world, level, &[me.id()], at, p.radius) {
        if !filter(&t) || !t.in_sphere(at, p.radius) {
            continue;
        }
        let dist = hits::dist2(t.pos, at).sqrt();
        let falloff = (1.0 - dist / (p.radius + t.w)).max(0.35) as f32;
        jaeger_damage(host, world, me, p, &t, p.splash * falloff, "rim:jaeger_plasma", at, 0.5 * size as f64);
    }
    // `PLASMA_BLAST(size)` (+ `BLAST(size x 0,8)` do morteiro), como no `ClientFx`.
    let g = ground_below(host, level, at);
    let shell = p.kind == SHELL;
    let seed = (at[0] * 31.0 + at[2] * 17.0) as i64 as u64 ^ me.id() as u64;
    fx::show(host, me, &crate::cfx::make(seed, |f| {
        f.plasma(at, size, g);
        if shell {
            f.blast(at, size * 0.8, g);
        }
    }));
    if shell {
        crate::destruction::fling_debris(host, level, at, 5, 0.7);
    }
    let (ev, vol, pitch) = if p.kind == REPEATER { (fx::ev::JAEGER_IMPACT, 1.5, 1.1 - size * 0.12) } else { (fx::ev::EXPLOSION, 4.0 + size, 1.1 - size * 0.12) };
    fx::play(host, me, ev, at, vol, pitch);
    // `PlasmaBoltEntity.explode`: cratera `(1,2 | 1,4 + size/escala x 0,7) x min(2, escala)`, forca 3
    // no morteiro (2 nos outros), com terreno menos no raio do repetidor; fogo e mais escombros.
    let scale = p.scale as f64;
    let sz = size as f64;
    let crater = if p.kind == REPEATER { 1.2 } else { 1.4 + sz / scale * 0.7 } * scale.min(2.0);
    let power = if shell { 3 } else { 2 };
    crate::destruction::destroy_sphere(host, level, at, crater, power, p.kind != REPEATER, 0.25, Some(me), false);
    if p.kind != REPEATER {
        crate::destruction::scatter_fire(host, level, at, 2.5 + sz, (3.0 * sz) as i32);
    }
    if scale > 1.0 && shell {
        crate::destruction::fling_debris(host, level, at, (4.0 * scale).round() as i32, 0.9);
    }
}

fn tick_missile(host: &mut dyn ServerHost, world: &World, level: mod_api::LevelRef, me: EntityRef, pos: [f64; 3], p: &mut Proj) -> bool {
    if p.life > 160 {
        missile_explode(host, world, level, me, p, pos, None);
        return false;
    }
    // `steer`: acelera ate 2,4 e vira cada vez mais para o alvo.
    let mut dest = p.target_point;
    if p.target != 0 {
        if let Some(t) = host.entity(p.target) {
            if t.is_alive(&*host) != Some(false) {
                if let (Some(tp), Some(h)) = (t.position(&*host), t.dimensions(&*host).map(|d| d[1])) {
                    dest = [tp[0], tp[1] + h as f64 * 0.6, tp[2]];
                }
            }
        }
    }
    let speed = (0.7 + p.life as f64 * 0.09).min(2.4);
    let dir = norm(p.vel);
    if p.life < 6 {
        p.vel = scale(dir, speed);
    } else {
        let want = norm([dest[0] - pos[0], dest[1] - pos[1], dest[2] - pos[2]]);
        let turn = (0.08 + p.life as f64 * 0.012).min(0.35);
        let next = norm([dir[0] + (want[0] - dir[0]) * turn, dir[1] + (want[1] - dir[1]) * turn, dir[2] + (want[2] - dir[2]) * turn]);
        p.vel = scale(next, speed);
    }
    let filter = jaeger_filter(p);
    if p.life > 2 {
        match trace(host, world, level, me, pos, p.vel, &filter) {
            Hit::Body(t, at) => {
                jaeger_damage(host, world, me, p, &t, p.damage, "rim:jaeger_missile", at, 0.0);
                missile_explode(host, world, level, me, p, at, None);
                return false;
            }
            Hit::Block(at) => {
                missile_explode(host, world, level, me, p, at, None);
                return false;
            }
            Hit::Miss => {}
        }
    }
    let next = [pos[0] + p.vel[0], pos[1] + p.vel[1], pos[2] + p.vel[2]];
    fx::show(host, me, &fx::missile_trail_cmds(pos, next, p.vel, p.scale));
    move_to(host, me, next, p.vel);
    true
}

fn missile_explode(host: &mut dyn ServerHost, world: &World, level: mod_api::LevelRef, me: EntityRef, p: &Proj, at: [f64; 3], _skip: Option<u32>) {
    let s = p.scale as f64;
    let filter = jaeger_filter(p);
    for t in hits::gather(host, world, level, &[me.id()], at, 3.2 * s) {
        if filter(&t) && t.in_sphere(at, 3.2 * s) {
            jaeger_damage(host, world, me, p, &t, p.damage * 0.55, "rim:jaeger_missile", at, 0.4);
        }
    }
    // `BLAST(1,5 x s)` e, no gigante, `PLASMA_BLAST(1,2 x s)`.
    let g = ground_below(host, level, at);
    let seed = (at[0] * 29.0 + at[2] * 13.0) as i64 as u64 ^ me.id() as u64;
    let sc = p.scale;
    fx::show(host, me, &crate::cfx::make(seed, |f| {
        f.blast(at, 1.5 * sc, g);
        if s > 1.0 {
            f.plasma(at, 1.2 * sc, g);
        }
    }));
    crate::destruction::fling_debris(host, level, at, (3.0 * s).round() as i32, 0.6);
    fx::play(host, me, fx::ev::EXPLOSION, at, 3.5 * p.scale, 1.2 / (p.scale.sqrt()));
    // `destroySphere(pos, 2 x min(2, s), 2, terreno, 0,2)` e `scatterFire(pos, 2,5 x s, 2 x s)`.
    crate::destruction::destroy_sphere(host, level, at, 2.0 * s.min(2.0), 2, true, 0.2, Some(me), false);
    crate::destruction::scatter_fire(host, level, at, 2.5 * s, (2.0 * s).round() as i32);
}

fn tick_kaiju(host: &mut dyn ServerHost, world: &World, level: mod_api::LevelRef, me: EntityRef, pos: [f64; 3], p: &mut Proj) -> bool {
    if p.life > 160 {
        return false;
    }
    // `canHitEntity`: seres vivos que nao sao Kaiju.
    let filter = |t: &Target| !t.is_kaiju() && t.id() != p.source;
    match trace(host, world, level, me, pos, p.vel, &filter) {
        Hit::Body(t, at) => {
            kaiju_hit(host, world, me, p, Some(&t), at);
            kaiju_impact(host, world, level, me, p, at);
            return false;
        }
        Hit::Block(at) => {
            kaiju_impact(host, world, level, me, p, at);
            return false;
        }
        Hit::Miss => {}
    }
    let g = if p.kind == ACID { 0.05 } else { 0.015 };
    let v = p.vel;
    p.vel[1] -= g;
    let next = [pos[0] + v[0], pos[1] + v[1], pos[2] + v[2]];
    fx::show(host, me, &fx::kaiju_shot_trail_cmds(pos, next, p.kind == ACID));
    move_to(host, me, next, p.vel);
    true
}

/// Dano do cuspe/espinho num alvo: Jaeger pelo pipeline dele (acido atravessa metade da armadura),
/// gente e bichos com o dano e a toxicidade do Kaiju Blue.
fn kaiju_hit(host: &mut dyn ServerHost, world: &World, me: EntityRef, p: &Proj, t: Option<&Target>, at: [f64; 3]) {
    let Some(t) = t else { return };
    let acid = p.kind == ACID;
    match t.who {
        Who::Jaeger(_) => {
            let inc = Incoming { dmg: p.damage, kind: if acid { HitKind::Acid } else { HitKind::Ranged }, from: at, kaiju: p.source };
            jserver::hit_jaeger(world.jaegers, host, t.ent, &inc);
        }
        Who::Kaiju(_) => {}
        _ => {
            let src = host.entity(p.source);
            let _ = t.ent.hurt(host, if acid { "rim:kaiju_acid" } else { "rim:kaiju_melee" }, p.damage, Some(me), src);
            if acid {
                server::poison(t.ent.id(), 160, 1);
            }
        }
    }
}

fn kaiju_impact(host: &mut dyn ServerHost, world: &World, level: mod_api::LevelRef, me: EntityRef, p: &Proj, at: [f64; 3]) {
    if p.kind == ACID {
        for t in hits::gather(host, world, level, &[me.id()], at, 4.0) {
            if t.is_kaiju() || !t.in_sphere(at, 4.0) {
                continue;
            }
            match t.who {
                Who::Jaeger(_) => {
                    let inc = Incoming { dmg: p.damage * 0.5, kind: HitKind::Acid, from: at, kaiju: p.source };
                    jserver::hit_jaeger(world.jaegers, host, t.ent, &inc);
                }
                _ => {
                    let src = host.entity(p.source);
                    let _ = t.ent.hurt(host, "rim:kaiju_acid", p.damage * 0.5, Some(me), src);
                    server::poison(t.ent.id(), 200, 1);
                }
            }
        }
        fx::show(host, me, &crate::cfx::make(0, |f| f.other(crate::fxc::kind::ACID_SPLASH, at, 1.6, [0.0; 3], 0)));
        fx::play_vanilla(host, me, "minecraft:block.lava.extinguish", at, 3.0, 0.6);
        fx::play(host, me, fx::ev::KAIJU_SPIT, at, 3.0, 0.7);
        // O acido corroi: esfera de 2,6, forca 2, com terreno.
        crate::destruction::destroy_sphere(host, level, at, 2.6, 2, true, 0.0, Some(me), false);
    } else {
        fx::show(host, me, &crate::cfx::make(0, |f| f.impact(at, 0.7, p.vel, false)));
        fx::play_vanilla(host, me, "minecraft:item.trident.hit", at, 1.5, 0.6);
        crate::destruction::destroy_sphere(host, level, at, 1.2, 1, false, 0.0, Some(me), false);
    }
}

/// O chao logo abaixo da explosao (ate 4 blocos), para a poeira do `step`.
fn ground_below(host: &mut dyn ServerHost, level: mod_api::LevelRef, at: [f64; 3]) -> Option<(f64, &'static str)> {
    crate::giant_strike::surface(&*host, level, at[0], at[2], at[1] + 1.0).filter(|y| at[1] - y < 4.0).map(|y| (y, "dirt"))
}

fn move_to(host: &mut dyn ServerHost, me: EntityRef, next: [f64; 3], vel: [f64; 3]) {
    let yaw = (-vel[0].atan2(vel[2])).to_degrees() as f32;
    let pitch = (-vel[1].atan2((vel[0] * vel[0] + vel[2] * vel[2]).sqrt())).to_degrees() as f32;
    me.teleport_to(host, next, Some([yaw, pitch]));
}

fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-9 { [0.0, 0.0, 1.0] } else { [v[0] / l, v[1] / l, v[2] / l] }
}

fn scale(v: [f64; 3], k: f64) -> [f64; 3] {
    [v[0] * k, v[1] * k, v[2] * k]
}

/// Liga o tick dos projeteis ao tipo de entidade.
pub struct ProjPart {
    pub kaiju: Mobs,
    pub jaegers: Jaegers,
    pub kinds: Kinds,
}

#[mod_api::sunrise_part]
impl mod_api::EntityPart for ProjPart {
    fn general_entity_tick(&self, event: &mut mod_api::GeneralEntityTickEvent<'_>) {
        let Some(me) = event.subject.with_view(|view| view.handle()) else { return };
        let host = event.subject.host();
        let Some(key) = KEY.get() else { return };
        let Some(mut p) = key.get_existing(host, Holder::Entity(me.id()), |v| v.copied()).ok().flatten() else {
            me.discard(host);
            return;
        };
        let world = World { kaiju: &self.kaiju, jaegers: &self.jaegers, kinds: &self.kinds };
        if tick(host, &world, me, &mut p) {
            let _ = key.set(host, Holder::Entity(me.id()), p);
        } else {
            me.discard(host);
        }
    }
}

/// Desenho: o raio de plasma so tem particulas (`NoopRenderer`); missil e cuspe sao itens virados
/// para a camera (`ThrownItemRenderer` 1,8 e 2,0).
pub struct ProjRenderer {
    pub items: [Option<mod_api::ItemStack>; 3],
    pub key: AttachmentKey<Proj>,
}

impl mod_api::EntityRenderer for ProjRenderer {
    fn submit(&self, entity: &mod_api::EntityRenderState, draw: &mut dyn mod_api::BlockEntityDrawContext) -> Result<(), String> {
        let p = entity.attachments.as_ref().and_then(|a| a.get(&self.key).ok().flatten()).copied().unwrap_or_default();
        let (stack, size) = match p.kind {
            MISSILE => (&self.items[0], 1.8 * p.scale.max(1.0)),
            ACID => (&self.items[1], 2.0),
            SPINE => (&self.items[2], 2.0),
            _ => return Ok(()),
        };
        let Some(stack) = stack else { return Ok(()) };
        draw.push();
        draw.scale([size, size, size]);
        draw.rotate_about([0.0, 1.0, 0.0], -entity.yaw, [0.0; 3]);
        let _ = draw.item(stack, mod_api::ItemDisplayContext::Ground, None, entity.id as i32);
        draw.pop();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estado_salvo_ida_e_volta() {
        let p = Proj { kind: SHELL, scale: 3.0, damage: 450.0, splash: 180.0, radius: 12.0, source: 7, owner: 9, target: 3, target_point: [1.0, 2.0, 3.0], vel: [0.1, -0.2, 3.0], life: 12, live: true };
        assert_eq!(decode(&encode(&p)).unwrap(), p);
    }

    #[test]
    fn cuspe_cai_no_alvo() {
        // Simula a trajetoria com a gravidade do tipo: passa perto do alvo.
        for kind in [ACID, SPINE] {
            let from = [0.0, 30.0, 0.0];
            let target = [60.0, 0.0, 20.0];
            let mut v = launch_at(kind, from, target, 2.0);
            let g = if kind == ACID { 0.05 } else { 0.015 };
            let mut p = from;
            let mut best = f64::MAX;
            for _ in 0..200 {
                p = [p[0] + v[0], p[1] + v[1], p[2] + v[2]];
                v[1] -= g;
                best = best.min(hits::dist2(p, target).sqrt());
            }
            assert!(best < 2.5, "tipo {kind}: passou a {best:.2} blocos");
        }
    }

    #[test]
    fn tipos_e_entidades() {
        assert_eq!(entity_of(MISSILE), "rim:missile");
        assert_eq!(entity_of(SHELL), "rim:plasma_bolt");
        assert_eq!(entity_of(ACID), "rim:kaiju_projectile");
        let _ = Aabb::new([0.0; 3], [1.0; 3]);
    }
}
