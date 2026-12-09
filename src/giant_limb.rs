//! `GiantLimbEntity`: o pedaco que o gigante perde (braco, cauda, chifre, mandibula, coroa, saco
//! de acido, orgao do EMP). Sai voando do corpo, cai girando ate deitar, bate no chao com um
//! estrondo, solta sangue azul (ou faiscas, se for metal) por 400 ticks e some depois de 6000.
//! O desenho e a parte do modelo do Kaiju (`severed`), na escala do gigante.

use crate::fx;
use crate::rig::Rig;
use mod_api::{
    AttachmentCodec, AttachmentDescriptor, AttachmentError, AttachmentKey, AttachmentSyncCodec, BlockEntityDrawContext, ClipBlock, ClipFluid,
    ClipOutcome, CollisionContext, EntityRef, EntityRenderState, EntityRenderer, Holder, ModelPart, Registrar, ServerHost, Tag,
};
use std::collections::HashMap;
use std::sync::OnceLock;

/// `TIPS`, `FALLS`, `DRAG`, `RUNS_FOR`, `LIES_FOR`.
const TIPS: f32 = 0.035;
const FALLS: f64 = 0.08;
const DRAG: f64 = 0.98;
const RUNS_FOR: i32 = 400;
const LIES_FOR: i32 = 6000;
/// `JAEGER_ARM` (bit de metal).
pub const METAL: i32 = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limb {
    /// `limbSource | bit` (fonte << 8 | parte).
    pub code: i32,
    pub vel: [f64; 3],
    pub life: i32,
    pub landed: bool,
    pub live: bool,
}

fn d(v: f64) -> Tag {
    Tag::Double(v.to_bits())
}

fn encode(l: &Limb) -> mod_api::Compound {
    [
        ("Code".into(), Tag::Int(l.code)),
        ("Vx".into(), d(l.vel[0])),
        ("Vy".into(), d(l.vel[1])),
        ("Vz".into(), d(l.vel[2])),
        ("Life".into(), Tag::Int(l.life)),
        ("Landed".into(), Tag::Int(l.landed as i32)),
        ("Live".into(), Tag::Int(l.live as i32)),
    ]
    .into()
}

fn decode(t: &mod_api::Compound) -> Result<Limb, AttachmentError> {
    let int = |k: &str| match t.get(&k.into()) {
        Some(Tag::Int(n)) => Ok(*n),
        _ => Err(AttachmentError::Decode),
    };
    let dbl = |k: &str| match t.get(&k.into()) {
        Some(Tag::Double(n)) => Ok(f64::from_bits(*n)),
        _ => Err(AttachmentError::Decode),
    };
    Ok(Limb { code: int("Code")?, vel: [dbl("Vx")?, dbl("Vy")?, dbl("Vz")?], life: int("Life")?, landed: int("Landed")? != 0, live: int("Live")? != 0 })
}

const SAVE: AttachmentCodec<Limb> = AttachmentCodec { encode: |l, _| Ok(Some(encode(l))), decode: |t, _| decode(t) };

const SYNC: AttachmentSyncCodec<Limb> = AttachmentSyncCodec {
    encode: |l, _, _| Ok(Some([("c".into(), Tag::Int(l.code)), ("l".into(), Tag::Int(l.landed as i32))].into())),
    decode: |t, _| {
        let code = match t.get(&"c".into()) {
            Some(Tag::Int(n)) => *n,
            _ => return Err(AttachmentError::Decode),
        };
        let landed = matches!(t.get(&"l".into()), Some(Tag::Int(1)));
        Ok(Limb { code, landed, ..Limb::default() })
    },
};

static KEY: OnceLock<AttachmentKey<Limb>> = OnceLock::new();

pub fn register(r: &mut dyn Registrar) -> Option<AttachmentKey<Limb>> {
    let k = r.register_attachment_type(AttachmentDescriptor::new("rim:giant_limb", Limb::default).serialize(SAVE).sync(SYNC)).ok()?;
    let _ = KEY.set(k.clone());
    Some(k)
}

pub fn key() -> Option<&'static AttachmentKey<Limb>> {
    KEY.get()
}

/// `new GiantLimbEntity(level, at, limb, yaw, thrown)`.
pub fn spawn(host: &mut dyn ServerHost, by: EntityRef, _species: &str, code: i32, yaw: f32, at: [f64; 3], thrown: [f64; 3]) -> Option<EntityRef> {
    let key = KEY.get()?;
    let level = by.level(&*host)?;
    let e = level.summon(host, "rim:giant_limb", at, mod_api::Compound::new()).ok().flatten()?;
    e.teleport_to(host, at, Some([yaw, 0.0]));
    key.set(host, Holder::Entity(e.id()), Limb { code, vel: thrown, life: 0, landed: false, live: true }).ok()?;
    Some(e)
}

/// Um tick do pedaco. Devolve falso quando ele deve sumir.
pub fn tick(host: &mut dyn ServerHost, jaegers: &crate::jserver::Jaegers, me: EntityRef, l: &mut Limb) -> bool {
    let Some(level) = me.level(&*host) else { return false };
    let Some(pos) = me.position(&*host) else { return false };
    if !l.live {
        return false;
    }
    l.life += 1;
    let metal = l.code & METAL != 0;
    if !l.landed {
        l.vel[1] -= FALLS;
        for v in l.vel.iter_mut() {
            *v *= DRAG;
        }
        let to = [pos[0] + l.vel[0], pos[1] + l.vel[1], pos[2] + l.vel[2]];
        let hit = match level.clip(&*host, pos, to, ClipBlock::Collider, ClipFluid::Any, CollisionContext::Entity(me)) {
            Ok(ClipOutcome::Hit(h)) => Some(h.location),
            _ => None,
        };
        let next = hit.unwrap_or(to);
        let rot = me.rotation(&*host).map(|r| [r[0], 0.0]);
        me.teleport_to(host, next, rot);
        if hit.is_some() {
            l.landed = true;
            l.vel = [0.0; 3];
            fx::show(host, me, &fx::dust_cmds(next, 2.7, "dirt"));
            if metal {
                fx::play_vanilla(host, me, "minecraft:block.anvil.land", next, 8.0, 0.5);
                fx::play_vanilla(host, me, "minecraft:entity.iron_golem.step", next, 8.0, 0.5);
            } else {
                fx::play(host, me, fx::ev::KAIJU_STEP, next, 8.0, 0.6);
            }
            fx::play_vanilla(host, me, "minecraft:entity.ravager.step", next, 8.0, 0.5);
            crate::jserver::shake_around(jaegers, host, next, 1.2, 90.0);
        }
    }
    if l.life < RUNS_FOR {
        let at = [pos[0], pos[1] + 2.0, pos[2]];
        if metal {
            if l.life % 4 == 0 {
                fx::show(host, me, &[format!("particle minecraft:electric_spark {:.2} {:.2} {:.2} 1.5 1.0 1.5 0.2 1 force", at[0], at[1], at[2])]);
            }
        } else if l.life % 2 == 0 {
            fx::show(host, me, &[fx::limb_drip_cmd(at)]);
        }
        if l.life % (if metal { 16 } else { 40 }) == 0 {
            fx::show(host, me, &[format!("particle minecraft:campfire_cosy_smoke {:.2} {:.2} {:.2} 0 0 0 0.02 1 force", pos[0], pos[1] + 1.0, pos[2])]);
        }
    }
    l.life <= LIES_FOR
}

pub struct LimbPart {
    pub jaegers: crate::jserver::Jaegers,
}

#[mod_api::sunrise_part]
impl mod_api::EntityPart for LimbPart {
    fn general_entity_tick(&self, event: &mut mod_api::GeneralEntityTickEvent<'_>) {
        let Some(me) = event.subject.with_view(|view| view.handle()) else { return };
        let host = event.subject.host();
        let Some(key) = KEY.get() else { return };
        let Some(mut l) = key.get_existing(host, Holder::Entity(me.id()), |v| v.copied()).ok().flatten() else {
            me.discard(host);
            return;
        };
        if tick(host, &self.jaegers, me, &mut l) {
            let _ = key.set(host, Holder::Entity(me.id()), l);
        } else {
            me.discard(host);
        }
    }
}

/// De onde vem o pedaco (`limbSource >> 8`), na ordem do `GiantLimbRenderer`.
pub fn source_species(source: i32) -> &'static str {
    match source {
        1 => "leatherback",
        2 => "otachi",
        3 => "raiju",
        4 => "scunner",
        5 => "slattern",
        6 => "karloff",
        7 => "spineback",
        _ => "knifehead",
    }
}

/// `severed(part)` de cada `Giant*Model`: a parte do modelo que sai com o bit.
pub fn severed_part(species: &str, bit: i32) -> &'static str {
    match (species, bit) {
        ("knifehead", 4) => "tail3",
        ("leatherback", 4) => "emp_organ",
        ("scunner", 4) => "left_horn",
        ("otachi", 2) => "tail6",
        ("otachi", _) => "collar",
        ("raiju", 2) => "tail4",
        ("raiju", _) => "right_mandible",
        ("slattern", 2) => "left_fork",
        ("slattern", _) => "ltail1",
        (_, 2) => "right_forearm",
        _ => "left_forearm",
    }
}

/// `Source.scale` e `flat` (deita a 4 graus em vez de 80).
fn source_look(species: &str, bit: i32) -> (f32, bool) {
    match species {
        "leatherback" => (7.5, bit == 4),
        "otachi" => (7.05, bit == 1),
        "raiju" => (8.4, bit == 2),
        "scunner" => (6.75, bit == 4),
        "slattern" => (12.28, bit == 1),
        "karloff" => (7.31, false),
        "spineback" => (6.3, false),
        _ => (6.3, bit == 4),
    }
}

/// `GiantLimbRenderer`.
pub struct LimbRenderer {
    pub key: AttachmentKey<Limb>,
    pub mod_id: String,
    pieces: std::sync::Mutex<HashMap<i32, Option<(ModelPart, f32, f32, String)>>>,
}

impl LimbRenderer {
    pub fn new(mod_id: &str, key: AttachmentKey<Limb>) -> Self {
        LimbRenderer { key, mod_id: mod_id.to_string(), pieces: std::sync::Mutex::new(HashMap::new()) }
    }

    fn piece(&self, code: i32) -> Option<(ModelPart, f32, f32, String)> {
        let species = source_species(code >> 8);
        let bit = code & 0xFF;
        let rig: &Rig = crate::client::kaiju_rig(species)?;
        let part = rig.bake_from(severed_part(species, bit))?;
        let (scale, flat) = source_look(species, bit);
        let lies = if flat { 4.0 } else { 80.0 };
        Some((part, scale / rig.detail, lies, format!("{}:entity/kaiju/{species}", self.mod_id)))
    }
}

impl EntityRenderer for LimbRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let l = entity.attachments.as_ref().and_then(|a| a.get(&self.key).ok().flatten()).copied().unwrap_or_default();
        if l.code & METAL != 0 {
            // Braco de Jaeger: o modelo gigante do Jaeger ainda nao foi portado (`GiantGipsyModel`).
            return Ok(());
        }
        let mut cache = self.pieces.lock().map_err(|_| "pedaco travado".to_string())?;
        let entry = cache.entry(l.code).or_insert_with(|| self.piece(l.code));
        let Some((part, scale, lies, texture)) = entry.as_ref() else { return Ok(()) };
        let tipped = if l.landed { 1.0 } else { (entity.age * TIPS).min(1.0) };
        // Java: Y(180 - yaw), sobe 1,5, X(lies x tipped), escala (-s, -s, s). Com o Y(180) passado
        // para dentro: Y(-yaw), sobe 1,5, X(-lies x tipped), escala (s, -s, -s).
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], -entity.yaw, [0.0; 3]);
        draw.translate([0.0, 1.5, 0.0]);
        draw.rotate_about([1.0, 0.0, 0.0], -lies * tipped, [0.0; 3]);
        draw.scale([*scale, -*scale, -*scale]);
        draw.model_part(part, texture, 0xFFFFFF);
        draw.pop();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estado_ida_e_volta() {
        let l = Limb { code: 256 | 4, vel: [0.1, 0.35, -0.2], life: 12, landed: true, live: true };
        assert_eq!(decode(&encode(&l)).unwrap(), l);
    }

    #[test]
    fn toda_parte_cortada_existe_no_rig() {
        for (sp, bits) in [
            ("knifehead", &[1, 2, 4][..]),
            ("leatherback", &[1, 2, 4]),
            ("otachi", &[1, 2]),
            ("raiju", &[1, 2]),
            ("scunner", &[1, 2, 4]),
            ("slattern", &[1, 2]),
            ("karloff", &[1, 2]),
            ("spineback", &[1, 2]),
        ] {
            let rig = crate::client::kaiju_rig(sp).unwrap();
            for &b in bits {
                let name = severed_part(sp, b);
                assert!(rig.bake_from(name).is_some(), "{sp}: sem a parte {name}");
            }
            let src = crate::giant_ai::spec(sp).unwrap().limb_source >> 8;
            assert_eq!(source_species(src), sp);
        }
    }
}
