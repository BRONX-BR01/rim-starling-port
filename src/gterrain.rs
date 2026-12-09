//! O chao dos gigantes (`GiantEffects` do original): a pegada de cada passo (`footfall` -> `stamp`
//! com a sola `CLAWS` dos Kaiju ou `BOOT` dos Jaegers), o rastro das garras (`rake`), a derrapada
//! (`skid`), a cauda que varre (`tailSweep`), o urro que racha (`roar`), o corpo que abre caminho
//! (`breakThrough`) e as rachaduras que correm na onda de choque (`cracks` + `waveFront`).
//!
//! Nada disto quebra o que e construido: o chao so afunda, compacta (areia vira arenito, terra vira
//! terra grossa ou lama) ou racha (pedra vira pedregulho). Tudo respeita `destruction.level` e a
//! regra `mob_griefing` como o original (`effectivePower(2) >= 2`).

use mod_api::{BlockMetadata, BlockState, EntityRef, HostBlockStates, LevelRef, ServerHost};

use crate::destruction;

/// A sola: quanto a pegada afunda no ponto `(u, v)` (lado, frente), 0 = fora.
pub type Sole = fn(f64, f64) -> f32;

/// `GiantEffects.CLAWS`: a pata dos Kaiju (palma oval e tres dedos).
pub fn claws(u: f64, v: f64) -> f32 {
    let du = u / 4.2;
    let dv = (v + 2.45) / 4.5;
    if du * du + dv * dv <= 1.0 {
        return 1.0;
    }
    let k = (v - 0.3) / 7.0;
    if (0.0..=1.0).contains(&k) {
        let half = 1.4 - 0.8 * k;
        if u.abs() <= half || (u.abs() - (2.8 + 1.8 * k)).abs() <= half {
            return if k > 0.72 { 1.5 } else { 1.0 };
        }
    }
    0.0
}

/// `GiantEffects.BOOT`: a bota dos Jaegers.
pub fn boot(u: f64, v: f64) -> f32 {
    let a = u.abs();
    if v > 0.9 && v <= 4.9 {
        if a <= 4.2 - (v - 3.9).max(0.0) {
            1.0
        } else {
            0.0
        }
    } else if (-0.7..=0.9).contains(&v) {
        if a <= 3.2 {
            0.5
        } else {
            0.0
        }
    } else if (-4.9..-0.7).contains(&v) {
        if a <= 3.6 - (-v - 4.1).max(0.0) {
            1.0
        } else {
            0.0
        }
    } else {
        0.0
    }
}

fn forward(yaw: f32) -> [f64; 2] {
    let r = (yaw as f64).to_radians();
    [-r.sin(), r.cos()]
}

fn right(yaw: f64) -> [f64; 2] {
    let r = yaw.to_radians();
    [-r.cos(), -r.sin()]
}

type Tag = Option<mod_api::TagKey<mod_api::BlockKey>>;

/// Os blocos e tags que o original usa.
struct Kit {
    air: Option<BlockState>,
    dirt: Option<BlockState>,
    coarse: Option<BlockState>,
    packed_mud: Option<BlockState>,
    cobble: Option<BlockState>,
    cobbled_deepslate: Option<BlockState>,
    sand: Option<BlockState>,
    red_sand: Option<BlockState>,
    sandstone: Option<BlockState>,
    red_sandstone: Option<BlockState>,
    cracked_bricks: Option<BlockState>,
    t_dirt: Tag,
    t_sand: Tag,
    t_leaves: Tag,
    t_logs: Tag,
    t_stone: Tag,
    t_immune: Tag,
}

impl Kit {
    fn new(host: &dyn mod_api::Host) -> Kit {
        let states = host.block_states();
        let st = |n: &str| states.key(n).and_then(|k| states.default_state(k).ok());
        let tag = |n: &str| {
            let id = mod_api::Identifier::parse(n).ok()?;
            Some(host.tags().key(&id)?.typed::<mod_api::BlockKey>())
        };
        Kit {
            air: st("minecraft:air"),
            dirt: st("minecraft:dirt"),
            coarse: st("minecraft:coarse_dirt"),
            packed_mud: st("minecraft:packed_mud"),
            cobble: st("minecraft:cobblestone"),
            cobbled_deepslate: st("minecraft:cobbled_deepslate"),
            sand: st("minecraft:sand"),
            red_sand: st("minecraft:red_sand"),
            sandstone: st("minecraft:sandstone"),
            red_sandstone: st("minecraft:red_sandstone"),
            cracked_bricks: st("minecraft:cracked_stone_bricks"),
            t_dirt: tag("minecraft:dirt"),
            t_sand: tag("minecraft:sand"),
            t_leaves: tag("minecraft:leaves"),
            t_logs: tag("minecraft:logs"),
            t_stone: tag("minecraft:base_stone_overworld"),
            t_immune: tag("rim:kaiju_immune"),
        }
    }

    fn is(&self, host: &dyn mod_api::Host, s: BlockState, t: Tag) -> bool {
        t.is_some_and(|t| s.is_in_tag(host.tags(), t) == Some(true))
    }
}

fn name(host: &dyn mod_api::Host, s: BlockState) -> String {
    host.block_states().name(s.block()).map(|n| n.to_string()).unwrap_or_default()
}

fn get(host: &dyn mod_api::Host, level: LevelRef, p: [i32; 3]) -> Option<BlockState> {
    level.block_state(host, p)
}

/// `set(level, pos, state)`: flags 18 (clientes + forma conhecida), sem atualizar vizinhos.
fn set(host: &mut dyn ServerHost, level: LevelRef, p: [i32; 3], s: Option<BlockState>) {
    if let Some(s) = s {
        let _ = level.set_block(host, p, s, mod_api::BlockUpdateFlags::CLIENTS | mod_api::BlockUpdateFlags::KNOWN_SHAPE);
    }
}

fn wet(host: &dyn mod_api::Host, level: LevelRef, p: [i32; 3]) -> bool {
    level.fluid_state(host, p).is_some_and(|f| !f.is_empty())
}

/// `ground`: o topo solido da coluna, procurando de `y0 + 12` ate `y0 - 10`. Agua, coluna toda
/// cheia ou nada achado = sem chao.
fn ground(host: &dyn mod_api::Host, k: &Kit, level: LevelRef, x: i32, y0: i32, z: i32) -> Option<i32> {
    let start = y0 + 12;
    let states = host.block_states();
    let mut y = start;
    while y >= y0 - 10 {
        let p = [x, y, z];
        let s = get(host, level, p)?;
        if wet(host, level, p) {
            return None;
        }
        if !states.is_air(s).unwrap_or(true) && states.replaceable(s) != Some(true) && !k.is(host, s, k.t_leaves) && !k.is(host, s, k.t_logs) {
            return if y == start { None } else { Some(y) };
        }
        y -= 1;
    }
    None
}

fn is_loose(host: &dyn mod_api::Host, k: &Kit, s: BlockState) -> bool {
    k.is(host, s, k.t_sand) || matches!(name(host, s).as_str(), "minecraft:snow_block" | "minecraft:powder_snow")
}

fn is_soft(host: &dyn mod_api::Host, k: &Kit, s: BlockState) -> bool {
    k.is(host, s, k.t_dirt)
        || k.is(host, s, k.t_sand)
        || matches!(
            name(host, s).as_str(),
            "minecraft:gravel" | "minecraft:clay" | "minecraft:snow_block" | "minecraft:powder_snow" | "minecraft:soul_sand" | "minecraft:soul_soil" | "minecraft:farmland" | "minecraft:dirt_path"
        )
}

fn packed(host: &dyn mod_api::Host, k: &Kit, s: BlockState) -> Option<BlockState> {
    let n = name(host, s);
    if n == "minecraft:red_sand" {
        k.red_sandstone
    } else if k.is(host, s, k.t_sand) {
        k.sandstone
    } else if n == "minecraft:mud" {
        k.packed_mud
    } else if k.is(host, s, k.t_dirt) || n == "minecraft:farmland" || n == "minecraft:dirt_path" {
        k.coarse
    } else {
        Some(s)
    }
}

fn cracked(host: &dyn mod_api::Host, k: &Kit, s: BlockState) -> Option<BlockState> {
    let n = name(host, s);
    if n == "minecraft:deepslate" {
        k.cobbled_deepslate
    } else if k.is(host, s, k.t_stone) {
        k.cobble
    } else if n == "minecraft:sandstone" {
        k.sand
    } else if n == "minecraft:red_sandstone" {
        k.red_sand
    } else if n == "minecraft:stone_bricks" {
        k.cracked_bricks
    } else {
        None
    }
}

fn untouchable(host: &dyn mod_api::Host, k: &Kit, s: BlockState) -> bool {
    k.is(host, s, k.t_immune) || host.block_states().has_block_entity(s) == Some(true)
}

/// `clearPlants`: o mato e as flores (substituiveis, secos) nos 2 blocos acima do chao somem.
fn clear_plants(host: &mut dyn ServerHost, k: &Kit, level: LevelRef, x: i32, top: i32, z: i32) {
    for y in [top + 2, top + 1] {
        let p = [x, y, z];
        let Some(s) = get(&*host, level, p) else { continue };
        let states = host.block_states();
        if !states.is_air(s).unwrap_or(true) && states.replaceable(s) == Some(true) && !wet(&*host, level, p) {
            set(host, level, p, k.air);
        }
    }
}

/// `mark`: a marca de uma pisada/garra. Areia e neve afundam (2 blocos se for forte), terra vira
/// terra, terra grossa ou lama, cascalho vira pedregulho, argila vira lama, pedra racha.
fn mark(host: &mut dyn ServerHost, k: &Kit, level: LevelRef, x: i32, y0: i32, z: i32, weight: f32, hard: bool) {
    let Some(top) = ground(&*host, k, level, x, y0, z) else { return };
    clear_plants(host, k, level, x, top, z);
    let Some(s) = get(&*host, level, [x, top, z]) else { return };
    if untouchable(&*host, k, s) {
        return;
    }
    if is_loose(&*host, k, s) {
        let depth = if hard && weight >= 1.0 { 2 } else { 1 };
        let mut dug = 0;
        while dug < depth && get(&*host, level, [x, top - dug, z]).is_some_and(|b| is_loose(&*host, k, b)) {
            set(host, level, [x, top - dug, z], k.air);
            dug += 1;
        }
        if let Some(floor) = get(&*host, level, [x, top - dug, z]) {
            if is_loose(&*host, k, floor) {
                let to = packed(&*host, k, floor);
                set(host, level, [x, top - dug, z], to);
            }
        }
        return;
    }
    let n = name(&*host, s);
    let to = if k.is(&*host, s, k.t_dirt) || n == "minecraft:farmland" || n == "minecraft:dirt_path" {
        let mud = weight > 1.0 || hard;
        if mud {
            k.packed_mud
        } else if weight >= 1.0 {
            k.coarse
        } else {
            k.dirt
        }
    } else if n == "minecraft:gravel" {
        k.cobble
    } else if n == "minecraft:clay" {
        k.packed_mud
    } else {
        cracked(&*host, k, s)
    };
    if let Some(to) = to {
        if to != s {
            set(host, level, [x, top, z], Some(to));
        }
    }
}

/// `press`: a rachadura da onda. O macio afunda `depth` e compacta; o duro racha.
fn press(host: &mut dyn ServerHost, k: &Kit, level: LevelRef, x: i32, y0: i32, z: i32, depth: i32) {
    let Some(top) = ground(&*host, k, level, x, y0, z) else { return };
    clear_plants(host, k, level, x, top, z);
    let Some(s) = get(&*host, level, [x, top, z]) else { return };
    if untouchable(&*host, k, s) {
        return;
    }
    if !is_soft(&*host, k, s) {
        if let Some(c) = cracked(&*host, k, s) {
            set(host, level, [x, top, z], Some(c));
        }
        return;
    }
    let mut dug = 0;
    while dug < depth && get(&*host, level, [x, top - dug, z]).is_some_and(|b| is_soft(&*host, k, b)) {
        set(host, level, [x, top - dug, z], k.air);
        dug += 1;
    }
    let Some(floor) = get(&*host, level, [x, top - dug, z]) else { return };
    let to = if is_soft(&*host, k, floor) { packed(&*host, k, floor) } else { cracked(&*host, k, floor) };
    if to.is_some_and(|t| t != floor) {
        set(host, level, [x, top - dug, z], to);
    }
}

/// `scuff`: a borda da pegada, grama/podzol/micelio pisados viram terra.
fn scuff(host: &mut dyn ServerHost, k: &Kit, level: LevelRef, x: i32, y0: i32, z: i32) {
    let Some(top) = ground(&*host, k, level, x, y0, z) else { return };
    let Some(s) = get(&*host, level, [x, top, z]) else { return };
    if matches!(name(&*host, s).as_str(), "minecraft:grass_block" | "minecraft:podzol" | "minecraft:mycelium") {
        set(host, level, [x, top, z], k.dirt);
    }
}

fn allowed(host: &dyn mod_api::Host, level: LevelRef) -> bool {
    destruction::effective_power(host, level, 2) >= 2
}

/// `stamp`: a pegada inteira da sola (ate 12 blocos do pe) e a borda pisada.
pub fn stamp(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], yaw: f32, sole: Sole, hard: bool) {
    if !allowed(&*host, level) {
        return;
    }
    let k = Kit::new(&*host);
    let f = forward(yaw);
    let r = right(yaw as f64);
    let (cx, cz, y0) = (at[0].floor() as i32, at[2].floor() as i32, at[1].floor() as i32);
    for x in cx - 12..=cx + 12 {
        for z in cz - 12..=cz + 12 {
            let ox = x as f64 + 0.5 - at[0];
            let oz = z as f64 + 0.5 - at[2];
            let u = ox * r[0] + oz * r[1];
            let v = ox * f[0] + oz * f[1];
            let d = sole(u, v);
            if d > 0.0 {
                mark(host, &k, level, x, y0, z, d, hard);
            } else if (sole(u + 1.3, v) > 0.0 || sole(u - 1.3, v) > 0.0 || sole(u, v + 1.3) > 0.0 || sole(u, v - 1.3) > 0.0) && ((x.wrapping_mul(31) ^ z.wrapping_mul(17)) & 3) != 0 {
                scuff(host, &k, level, x, y0, z);
            }
        }
    }
}

/// A forca do passo para a pegada (`hard` = forca 1,2 ou mais).
pub fn hard(force: f32) -> bool {
    ((force - 1.0) / 0.4).clamp(0.0, 1.0) >= 0.5
}

/// `rake`: tres arcos de garra (23, 27 e 31 blocos, de -52 a +52 graus) riscados no chao.
pub fn rake(host: &mut dyn ServerHost, level: LevelRef, pos: [f64; 3], yaw: f32, side: f32) {
    if !allowed(&*host, level) {
        return;
    }
    let k = Kit::new(&*host);
    let y0 = pos[1].floor() as i32;
    let mut pressed = std::collections::HashSet::new();
    for radius in [23.0, 27.0, 31.0] {
        let mut angle = -52.0f32;
        while angle <= 52.0 {
            let f = forward(yaw + side * angle);
            let (x, z) = ((pos[0] + f[0] * radius).floor() as i32, (pos[2] + f[1] * radius).floor() as i32);
            if pressed.insert((x, z)) {
                mark(host, &k, level, x, y0, z, if angle.abs() < 30.0 { 1.5 } else { 1.0 }, false);
            }
            angle += 2.0;
        }
    }
}

/// `skid`: o pe que derrapa marca um disco de raio ~3,7.
pub fn skid(host: &mut dyn ServerHost, level: LevelRef, foot: [f64; 3]) {
    if !allowed(&*host, level) {
        return;
    }
    let k = Kit::new(&*host);
    let (cx, cz, y0) = (foot[0].floor() as i32, foot[2].floor() as i32, foot[1].floor() as i32);
    for dx in -4..=4 {
        for dz in -4..=4 {
            if dx * dx + dz * dz <= 14 {
                mark(host, &k, level, cx + dx, y0, cz + dz, 1.0, false);
            }
        }
    }
}

/// `tailSweep`: sete esferas de 9 num arco atras (40 blocos, 14 acima), forca da categoria.
pub fn tail_sweep(host: &mut dyn ServerHost, level: LevelRef, me: EntityRef, pos: [f64; 3], yaw: f32, power: u8) {
    for i in -3..=3 {
        let f = forward(yaw + 180.0 + i as f32 * 30.0);
        let at = [pos[0] + f[0] * 40.0, pos[1] + 14.0, pos[2] + f[1] * 40.0];
        destruction::destroy_sphere(host, level, at, 9.0, power, false, 0.25, Some(me), true);
    }
}

/// `GiantEffects.roar` (a parte do chao): esfera de 24 de forca 1 no chao sob a boca.
pub fn roar(host: &mut dyn ServerHost, level: LevelRef, me: EntityRef, under: [f64; 3]) {
    destruction::destroy_sphere(host, level, [under[0], under[1] + 2.0, under[2]], 24.0, 1, false, 0.0, Some(me), true);
}

/// `breakThrough`: a caixa da frente do corpo (`ahead` blocos, de `above` ate o topo) cai ja, forca
/// 4 com terreno (ate `limit` blocos).
#[allow(clippy::too_many_arguments)]
pub fn break_through(host: &mut dyn ServerHost, level: LevelRef, me: EntityRef, pos: [f64; 3], half_w: f64, height: f64, dir: [f64; 2], ahead: f64, above: f64, limit: usize) -> usize {
    let (bmin_x, bmax_x, bmin_z, bmax_z) = (pos[0] - half_w, pos[0] + half_w, pos[2] - half_w, pos[2] + half_w);
    let (mut min_x, mut max_x, mut min_z, mut max_z) = (bmin_x, bmax_x, bmin_z, bmax_z);
    if dir[0].abs() >= dir[1].abs() {
        min_x = if dir[0] > 0.0 { bmax_x - 1.0 } else { bmin_x - ahead };
        max_x = if dir[0] > 0.0 { bmax_x + ahead } else { bmin_x + 1.0 };
        min_z += (dir[1] * ahead).min(0.0);
        max_z += (dir[1] * ahead).max(0.0);
    } else {
        min_z = if dir[1] > 0.0 { bmax_z - 1.0 } else { bmin_z - ahead };
        max_z = if dir[1] > 0.0 { bmax_z + ahead } else { bmin_z + 1.0 };
        min_x += (dir[0] * ahead).min(0.0);
        max_x += (dir[0] * ahead).max(0.0);
    }
    let min = [min_x - 0.5, pos[1] + above, min_z - 0.5];
    let max = [max_x + 0.5, pos[1] + height + 0.5, max_z + 0.5];
    let reach = half_w + ahead * 0.5;
    let front = [pos[0] + dir[0] * reach, pos[1] + height * 0.4, pos[2] + dir[1] * reach];
    destruction::destroy_box_now(host, level, min, max, front, 4, 0.04, Some(me), limit, true)
}

/// `cracks(count)`: os angulos das rachaduras de uma onda.
pub fn cracks(rng: &mut impl FnMut() -> f64, count: usize) -> Vec<f64> {
    (0..count).map(|i| (i as f64 + rng() * 0.7) * std::f64::consts::TAU / count as f64).collect()
}

/// `waveFront`: as rachaduras avancam com a frente da onda, de 40% a 85% do raio maximo,
/// serpenteando, com 2 de largura na primeira metade.
#[allow(clippy::too_many_arguments)]
pub fn wave_front(host: &mut dyn ServerHost, level: LevelRef, center: [f64; 3], inner: f64, outer: f64, reach: f64, cracks: &[f64], pressed: &mut std::collections::HashSet<(i32, i32)>) {
    if cracks.is_empty() || !allowed(&*host, level) {
        return;
    }
    let k = Kit::new(&*host);
    let y0 = center[1].floor() as i32;
    let (from, to) = (reach * 0.4, reach * 0.85);
    for &a in cracks {
        let mut d = from.max(inner);
        while d < to.min(outer) {
            let wander = (d * 0.55 + a * 7.0).sin() * 1.3;
            let px = center[0] + a.cos() * d - a.sin() * wander;
            let pz = center[2] + a.sin() * d + a.cos() * wander;
            let wide = if d < (from + to) * 0.5 { 1 } else { 0 };
            for u in 0..=wide {
                let x = (px - a.sin() * u as f64).floor() as i32;
                let z = (pz + a.cos() * u as f64).floor() as i32;
                if pressed.insert((x, z)) {
                    press(host, &k, level, x, y0, z, 1);
                }
            }
            d += 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solas_do_original() {
        // A palma da garra no centro, os dedos a frente, nada atras do calcanhar.
        assert_eq!(claws(0.0, -2.45), 1.0);
        assert_eq!(claws(0.0, 7.0), 1.5);
        assert_eq!(claws(0.0, -8.0), 0.0);
        // A bota: sola cheia a frente, arco no meio (0,5), salto atras.
        assert_eq!(boot(0.0, 2.0), 1.0);
        assert_eq!(boot(0.0, 0.0), 0.5);
        assert_eq!(boot(0.0, -3.0), 1.0);
        assert_eq!(boot(5.0, 2.0), 0.0);
    }

    #[test]
    fn rachaduras_espalhadas_na_volta() {
        let mut n = 0.0;
        let mut r = || {
            n += 0.5;
            n % 1.0
        };
        let c = cracks(&mut r, 6);
        assert_eq!(c.len(), 6);
        assert!(c.windows(2).all(|w| w[1] > w[0]));
        assert!(c[5] < std::f64::consts::TAU);
    }

    #[test]
    fn forca_dura_a_partir_de_1_2() {
        assert!(!hard(1.0));
        assert!(hard(1.2));
        assert!(hard(1.4));
    }
}
