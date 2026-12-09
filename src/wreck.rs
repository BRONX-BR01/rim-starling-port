//! Destroco de Jaeger (`JaegerWreckStructure` + `JaegerWreckPiece`): um Mark-1 (Cherno Alpha,
//! Coyote Tango ou Horizon Brave) caido em terra firme, desligado, com 12% a 32% do casco, numa
//! cratera de pedra queimada com sulco, entulho, destrocos e um bau (`chests/jaeger_wreck`). Entrar
//! nele o reivindica; depois e so consertar. Gerado pelo `structure_set` `rim:jaeger_wreck`.

use std::sync::Arc;

use mod_api::{BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext, PieceContext, Registrar, StructureError, StructurePiece, StructureType, Tag};
use mod_api::{HeightmapType, JavaString};

/// `MARK_ONES`.
pub const MARK_ONES: [&str; 3] = ["cherno_alpha", "coyote_tango", "horizon_brave"];
/// `ShatterdomePiece.scaleNow`: os Jaegers do port sao os gigantes (3x).
const SCALE: i32 = 3;

const SCORCH: &[&str] = &["minecraft:blackstone", "minecraft:basalt", "minecraft:smooth_basalt", "minecraft:cobbled_deepslate", "minecraft:gravel"];
const FURROW: &[&str] = &["minecraft:gravel", "minecraft:cobblestone", "minecraft:gravel", "minecraft:mossy_cobblestone"];
const RUBBLE: &[&str] = &["minecraft:gravel", "minecraft:andesite", "minecraft:tuff", "minecraft:cobblestone", "minecraft:gravel", "minecraft:mossy_cobblestone"];
const DEBRIS: &[&str] = &[
    "minecraft:light_gray_concrete",
    "minecraft:gray_concrete",
    "minecraft:iron_bars",
    "minecraft:polished_deepslate",
    "minecraft:iron_chain",
    "minecraft:cobbled_deepslate_wall",
    "minecraft:mossy_cobblestone",
    "minecraft:iron_trapdoor",
];

#[derive(Clone)]
struct Keys {
    air: BlockKey,
    scorch: Vec<BlockKey>,
    furrow: Vec<BlockKey>,
    rubble: Vec<BlockKey>,
    debris: Vec<BlockKey>,
    iron: BlockKey,
    moss: BlockKey,
    chest: BlockKey,
}

pub struct WreckType {
    keys: Keys,
}

pub fn register(r: &mut dyn Registrar) {
    let mut k = |n: &str| r.block_key(n);
    let keys = Keys {
        air: k("minecraft:air"),
        scorch: SCORCH.iter().map(|n| k(n)).collect(),
        furrow: FURROW.iter().map(|n| k(n)).collect(),
        rubble: RUBBLE.iter().map(|n| k(n)).collect(),
        debris: DEBRIS.iter().map(|n| k(n)).collect(),
        iron: k("minecraft:iron_block"),
        moss: k("minecraft:moss_carpet"),
        chest: k("minecraft:chest"),
    };
    r.register_structure_type("jaeger_wreck", WreckType { keys });
}

/// `java.util.Random` (o original sorteia variante, casco e giro com `RandomSource.create(seed)`).
struct JRand(i64);

impl JRand {
    fn new(seed: i64) -> Self {
        JRand((seed ^ 0x5DEECE66D) & ((1 << 48) - 1))
    }
    fn next(&mut self, bits: u32) -> i32 {
        self.0 = (self.0.wrapping_mul(0x5DEECE66D).wrapping_add(0xB)) & ((1 << 48) - 1);
        (self.0 >> (48 - bits)) as i32
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        if bound & (-bound) == bound {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % bound;
            if bits - val + (bound - 1) >= 0 {
                return val;
            }
        }
    }
    fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1 << 24) as f32
    }
}

#[derive(Debug, Clone)]
pub struct WreckPiece {
    center: [i32; 3],
    seed: i64,
    s: i32,
    variant: i32,
    hull: f32,
    yaw: f32,
    keys: KeysDbg,
}

#[derive(Clone)]
struct KeysDbg(Keys);

impl std::fmt::Debug for KeysDbg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("keys")
    }
}

impl WreckPiece {
    fn new(center: [i32; 3], seed: i64, s: i32, keys: Keys) -> Self {
        let mut r = JRand::new(seed);
        let variant = r.next_int(MARK_ONES.len() as i32);
        let hull = 0.12 + r.next_float() * 0.2;
        let yaw = r.next_float() * 360.0;
        WreckPiece { center, seed, s, variant, hull, yaw, keys: KeysDbg(keys) }
    }

    fn noise(&self, x: i32, z: i32, salt: i64) -> f64 {
        let mut h = self.seed ^ (x as i64).wrapping_mul(73428767) ^ (z as i64).wrapping_mul(1234567891) ^ salt.wrapping_mul(912931);
        h = (h ^ ((h as u64) >> 29) as i64).wrapping_mul(-4658895280553007687);
        h ^= ((h as u64) >> 32) as i64;
        (h & 16777215) as f64 / 1.6777215E7f32 as f64
    }
}

fn pick(from: &[BlockKey], n: f64) -> BlockKey {
    from[((n * from.len() as f64) as usize).min(from.len() - 1)]
}

fn inside(b: &BoundingBox, x: i32, z: i32) -> bool {
    x >= b.min[0] && x <= b.max[0] && z >= b.min[2] && z <= b.max[2]
}

impl StructureType for WreckType {
    fn find_generation_point(&self, ctx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let sea = ctx.sea_level();
        let ch = ctx.chunk();
        let (x, z) = (ch.x * 16 + 8, ch.z * 16 + 8);
        let mut dry = |ctx: &mut dyn GenerationContext, x: i32, z: i32| {
            let surface = ctx.base_height(x, z, HeightmapType::WorldSurfaceWg);
            let floor = ctx.base_height(x, z, HeightmapType::OceanFloorWg);
            if floor < surface { i32::MIN } else { surface }
        };
        let ground = dry(ctx, x, z);
        if ground <= sea + 1 {
            return None;
        }
        let r = 8 * SCALE;
        for d in [[r, 0], [-r, 0], [0, r], [0, -r], [r, r], [-r, -r]] {
            let h = dry(ctx, x + d[0], z + d[1]);
            if h <= sea || (h - ground).abs() > 4 * SCALE {
                return None;
            }
        }
        let center = [x, ground + 1, z];
        let seed = ctx.random().next_long();
        Some(FoundStructure { position: center, pieces: vec![Arc::new(WreckPiece::new(center, seed, SCALE, self.keys.clone()))], ..Default::default() })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let int = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Int(v)) => Ok(*v),
            _ => Err(StructureError::new(std::io::Error::other(format!("missing {k}")))),
        };
        let seed = match tag.get(&"Seed".into()) {
            Some(Tag::Long(v)) => *v,
            _ => return Err(StructureError::new(std::io::Error::other("missing Seed"))),
        };
        let float = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Float(b)) => f32::from_bits(*b),
            _ => 0.0,
        };
        let s = int("Scale").unwrap_or(SCALE).max(1);
        Ok(Arc::new(WreckPiece {
            center: [int("X")?, int("Y")?, int("Z")?],
            seed,
            s,
            variant: int("Variant").unwrap_or(0).clamp(0, 2),
            hull: float("Hull"),
            yaw: float("Yaw"),
            keys: KeysDbg(self.keys.clone()),
        }))
    }
}

impl StructurePiece for WreckPiece {
    fn bounding_box(&self) -> BoundingBox {
        let r = 16 * self.s;
        let c = self.center;
        BoundingBox::new([c[0] - r, c[1] - 6 * self.s, c[2] - r], [c[0] + r, c[1] + 6 * self.s, c[2] + r])
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        for (k, v) in [("X", self.center[0]), ("Y", self.center[1]), ("Z", self.center[2]), ("Scale", self.s), ("Variant", self.variant)] {
            tag.insert(k.into(), Tag::Int(v));
        }
        tag.insert("Seed".into(), Tag::Long(self.seed));
        tag.insert("Hull".into(), Tag::Float(self.hull.to_bits()));
        tag.insert("Yaw".into(), Tag::Float(self.yaw.to_bits()));
    }

    fn post_process(&self, ctx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let k = &self.keys.0;
        let chunk = ctx.chunk_box();
        let r = (16 * self.s) as f64;
        let rad = self.yaw.to_radians();
        let (fx, fz) = (-(rad.sin()) as f64, rad.cos() as f64);
        let (rx, rz) = (-fz, fx);
        let mut center_ground = i32::MIN;
        let air = ctx.state(k.air);
        let st = |ctx: &dyn PieceContext, key: BlockKey| -> BlockState { ctx.state(key) };
        let ri = r as i32;
        for x in self.center[0] - ri..=self.center[0] + ri {
            for z in self.center[2] - ri..=self.center[2] + ri {
                if !inside(&chunk, x, z) {
                    continue;
                }
                let (dx, dz) = ((x - self.center[0]) as f64, (z - self.center[2]) as f64);
                let dist = (dx * dx + dz * dz).sqrt();
                if dist > r {
                    continue;
                }
                let along = dx * fx + dz * fz;
                let across = dx * rx + dz * rz;
                let n = self.noise(x, z, 1);
                let Some(h) = ctx.height(HeightmapType::WorldSurfaceWg, x, z) else { continue };
                let top = h - 1;
                let wet = ctx.block([x, top, z]).and_then(|s| ctx.metadata().name(s.block()).ok().map(|n| n == "minecraft:water" || n == "minecraft:lava")).unwrap_or(false);
                if wet {
                    continue;
                }
                let wobble = 0.85 + 0.3 * self.noise(x, z, 2);
                let crater = dist <= 0.24 * r * wobble;
                let scorched = dist <= 0.42 * r * wobble;
                let back = (along + 0.45 * r) / (0.6 * r);
                let furrow = along < 0.15 * r && back * back + (across / (0.2 * r)) * (across / (0.2 * r)) <= wobble;
                let mut ground = top;
                if crater {
                    ctx.set_block([x, top, z], air);
                    let s = st(ctx, pick(&k.scorch, n));
                    ctx.set_block([x, top - 1, z], s);
                    ground = top - 1;
                } else if scorched {
                    let s = st(ctx, pick(&k.scorch, n));
                    ctx.set_block([x, top, z], s);
                } else if furrow {
                    let s = st(ctx, pick(&k.furrow, n));
                    if across.abs() < 0.08 * r {
                        ctx.set_block([x, top, z], air);
                        ctx.set_block([x, top - 1, z], s);
                        ground = top - 1;
                    } else {
                        ctx.set_block([x, top, z], s);
                    }
                } else if dist <= 0.68 * r * wobble || n < 0.5 * (1.0 - dist / r) {
                    let s = st(ctx, pick(&k.rubble, self.noise(x, z, 7)));
                    ctx.set_block([x, top, z], s);
                }
                if x == self.center[0] && z == self.center[2] {
                    center_ground = ground;
                }
                let d = self.noise(x, z, 3);
                if !crater && dist > 0.28 * r && d < 0.045 * (1.0 - dist / r) + 0.004 {
                    let kind = self.noise(x, z, 4);
                    let key = if kind < 0.035 { k.iron } else { pick(&k.debris, self.noise(x, z, 5)) };
                    let piece = st(ctx, key);
                    ctx.set_block([x, ground + 1, z], piece);
                    // `isCollisionShapeFullBlock`: concreto, deepslate polido, musgo e ferro.
                    let full = [0usize, 1, 3, 6].iter().any(|i| k.debris[*i] == key) || key == k.iron;
                    let tall = self.s > 1 && kind > 0.6 && full;
                    if tall {
                        ctx.set_block([x, ground + 2, z], piece);
                    }
                    if self.noise(x, z, 6) < 0.4 && full {
                        let m = st(ctx, k.moss);
                        ctx.set_block([x, ground + if tall { 3 } else { 2 }, z], m);
                    }
                }
            }
        }
        // O bau ao lado do casco.
        let lx = self.center[0] + (rx * 0.36 * r - fx * 0.05 * r).round() as i32;
        let lz = self.center[2] + (rz * 0.36 * r - fz * 0.05 * r).round() as i32;
        if inside(&chunk, lx, lz) {
            if let Some(ly) = ctx.height(HeightmapType::WorldSurfaceWg, lx, lz) {
                let chest = ctx.state(k.chest);
                if ctx.set_block([lx, ly, lz], chest) {
                    let seed = self.seed ^ 0x5bd1e995;
                    let nbt = Tag::compound([
                        ("id", Tag::String(JavaString::from("minecraft:chest"))),
                        ("LootTable", Tag::String(JavaString::from("rim:chests/jaeger_wreck"))),
                        ("LootTableSeed", Tag::Long(seed)),
                    ]);
                    if let Tag::Compound(c) = nbt {
                        ctx.block_entity([lx, ly, lz], c);
                    }
                }
            }
        }
        // `placeJaeger`: o Mark-1 desligado, deitado no centro da cratera.
        if center_ground != i32::MIN && inside(&chunk, self.center[0], self.center[2]) {
            let id = MARK_ONES[self.variant.clamp(0, 2) as usize];
            let max = crate::stats::JAEGERS.iter().find(|s| s.id == id).map_or(500.0, |s| s.health);
            let hp = (max * self.hull).round().max(1.0) as i32;
            let nbt = Tag::compound([
                ("id", Tag::String(JavaString::from(format!("rim:{id}").as_str()))),
                ("Pos", Tag::List(vec![Tag::Double((self.center[0] as f64 + 0.5).to_bits()), Tag::Double(((center_ground + 1) as f64).to_bits()), Tag::Double((self.center[2] as f64 + 0.5).to_bits())])),
                ("Rotation", Tag::List(vec![Tag::Float(self.yaw.to_bits()), Tag::Float(0f32.to_bits())])),
                ("Tags", Tag::List(vec![Tag::String(JavaString::from("rim_wreck")), Tag::String(JavaString::from(format!("rim_hp_{hp}").as_str()))])),
            ]);
            if let Tag::Compound(c) = nbt {
                ctx.entity(c);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_random_igual_ao_original() {
        // `new Random(42).nextInt(3)` = 0, `nextFloat()` seguintes como no Java.
        let mut r = JRand::new(42);
        assert_eq!(r.next_int(10), 0);
        let mut r = JRand::new(0);
        assert_eq!(r.next_int(100), 60);
    }
}
