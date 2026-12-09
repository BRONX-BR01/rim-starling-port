//! Os itens com uso proprio do original (`rim.modid.item`): Scanner LOCCENT, Drift Rig, Carga da
//! Fenda e Fertilizante de Kaiju. Os tonicos, o manual, o hazmat, as descricoes e o brilho sao
//! dados (componentes dos itens); as melhorias e o kit de reparo sao cliques no Jaeger (`lib.rs`).

use mod_api::{EntityRef, HostSide, InteractionResult, ItemPart, PermissionLevel, ServerHost, UseItemEvent, UseOnEvent};

use crate::server::Mobs;

fn cmd(host: &mut dyn ServerHost, who: EntityRef, line: &str) -> bool {
    who.run_command(host, line, PermissionLevel::Gamemasters, true)
}

/// `Compat.tell`: uma linha no chat.
fn tell(host: &mut dyn ServerHost, who: EntityRef, json: &str) {
    cmd(host, who, &format!("tellraw @s {json}"));
}

/// `Compat.message(..., true)`: na barra de acao.
fn bar(host: &mut dyn ServerHost, who: EntityRef, json: &str) {
    cmd(host, who, &format!("title @s actionbar {json}"));
}

fn tr(key: &str, with: &[String], style: &str) -> String {
    let args = if with.is_empty() { String::new() } else { format!(",\"with\":[{}]", with.join(",")) };
    format!("{{\"translate\":\"{key}\"{args}{style}}}")
}

fn s(v: impl std::fmt::Display) -> String {
    format!("\"{v}\"")
}

/// `level.playSound(null, x, y, z, ...)` com som vanilla.
fn sound(host: &mut dyn ServerHost, who: EntityRef, id: &str, at: [f64; 3], vol: f32, pitch: f32) {
    cmd(host, who, &format!("playsound {id} player @a {:.2} {:.2} {:.2} {vol} {pitch}", at[0], at[1], at[2]));
}

fn creative(host: &dyn mod_api::Host, who: mod_api::PlayerRef) -> bool {
    who.is_creative(host).unwrap_or(false)
}

struct Who {
    ent: EntityRef,
    pos: [f64; 3],
}

fn who(host: &mut dyn ServerHost, uuid: u128) -> Option<(mod_api::PlayerRef, Who)> {
    let p = host.player(uuid)?;
    let ent = p.entity();
    let pos = ent.position(&*host)?;
    Some((p, Who { ent, pos }))
}

// ---- Scanner LOCCENT ------------------------------------------------------------------------

pub struct ScannerPart {
    pub mobs: Mobs,
    pub kinds: crate::jserver::Kinds,
}

#[mod_api::sunrise_part]
impl ItemPart for ScannerPart {
    fn use_item(&self, host: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Success);
        };
        let (player, w) = who(host, event.player)?;
        let eye = [w.pos[0], w.pos[1], w.pos[2]];
        let in_body = w.ent.level(&*host).is_some_and(|l| l.dimension().id(&*host) == Some(crate::interior::DIM));
        if in_body {
            player.set_item_cooldown(host, "rim:kaiju_scanner", 40);
            sound(host, w.ent, "minecraft:block.note_block.chime", eye, 0.7, 0.9);
            match crate::interior::nearest_rare(&*host, w.pos) {
                None => tell(host, w.ent, &tr("scanner.rim.no_rare", &[], ",\"color\":\"gray\"")),
                Some((p, block)) => {
                    sound(host, w.ent, "minecraft:block.amethyst_block.chime", eye, 1.0, 1.2);
                    let c = [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5];
                    let dist = crate::interior::d2(c, w.pos).sqrt() as i32;
                    let dy = p[1] - w.pos[1].floor() as i32;
                    let key = if dy > 3 { "scanner.rim.rare_above" } else if dy < -3 { "scanner.rim.rare_below" } else { "scanner.rim.rare" };
                    let what = format!("{{\"translate\":\"block.{}\"}}", block.replace(':', "."));
                    let with = [what, s(dist), s(crate::breach::bearing(w.pos, p)), s(dy.abs())];
                    tell(host, w.ent, &tr(key, &with, ",\"color\":\"light_purple\""));
                }
            }
            return Some(InteractionResult::Consume);
        }
        let sneaking = w.ent.is_shift_key_down(&*host).unwrap_or(false);
        if sneaking {
            // Farol de um Jaeger caido (`JAEGER_WRECKS`): o destroco mais perto, a ate 24 celulas
            // de busca e 384 blocos.
            player.set_item_cooldown(host, "rim:kaiju_scanner", 100);
            sound(host, w.ent, "minecraft:block.note_block.chime", eye, 0.7, 1.1);
            let origin = [w.pos[0].floor() as i32, w.pos[1].floor() as i32, w.pos[2].floor() as i32];
            let found = w.ent.level(&*host).and_then(|l| l.find_nearest_structure(&*host, "rim:jaeger_wreck", mod_api::StructureSearch::new(origin, 24)));
            let near = found.map(|f| f.position).map(|p| (p, ((p[0] as f64 + 0.5 - w.pos[0]).powi(2) + (p[2] as f64 + 0.5 - w.pos[2]).powi(2)).sqrt())).filter(|(_, d)| *d * *d <= 147456.0);
            match near {
                Some((p, d)) => {
                    let with = [s(crate::breach::bearing(w.pos, p)), s(d as i32)];
                    tell(host, w.ent, &tr("scanner.rim.wreck", &with, ",\"color\":\"yellow\""));
                }
                None => tell(host, w.ent, &tr("scanner.rim.no_wreck", &[], ",\"color\":\"gray\"")),
            }
            return Some(InteractionResult::Consume);
        }
        player.set_item_cooldown(host, "rim:kaiju_scanner", 40);
        sound(host, w.ent, "minecraft:ui.button.click", eye, 0.6, 1.6);
        // Kaiju vivos a ate 512 na horizontal e 256 na vertical.
        let ids: Vec<(u32, f32)> = self.mobs.lock().unwrap().iter().filter(|(_, m)| !m.is_dead() && m.health > 0.0).map(|(id, m)| (*id, m.health)).collect();
        let mut found: Vec<(f64, String, [f64; 3], f32)> = Vec::new();
        for (id, hp) in ids {
            let Some(e) = host.entity(id) else { continue };
            let Some(p) = e.position(&*host) else { continue };
            if (p[0] - w.pos[0]).abs() > 512.0 || (p[2] - w.pos[2]).abs() > 512.0 || (p[1] - w.pos[1]).abs() > 256.0 {
                continue;
            }
            if e.level(&*host) != w.ent.level(&*host) {
                continue;
            }
            let Some(kind) = e.kind(&*host).and_then(|k| self.kinds.lock().unwrap().get(&k).cloned()) else { continue };
            let species = kind.trim_start_matches("rim:").to_string();
            let Some(st) = crate::stats::KAIJU.iter().find(|k| k.id == species) else { continue };
            let pct = 100.0 * hp / crate::server::max_health(st).max(1.0);
            found.push((crate::interior::d2(p, w.pos), species, p, pct));
        }
        let scan = crate::breach::scan(host);
        sound(host, w.ent, "minecraft:block.note_block.chime", eye, 0.7, 1.4);
        if !found.is_empty() || scan.phase == 1 {
            sound(host, w.ent, "minecraft:block.note_block.didgeridoo", eye, 0.8, 0.6);
        }
        tell(host, w.ent, &tr("scanner.rim.header", &[], ",\"color\":\"aqua\",\"bold\":true"));
        if !found.is_empty() {
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (d, species, p, pct) in found.into_iter().take(3) {
                let name = format!("{{\"translate\":\"entity.rim.{species}\"}}");
                let cat = crate::breach::category_json(crate::breach::category_of(&species));
                let to = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
                let with = [name, cat, s(d.sqrt() as i32), s(crate::breach::bearing(w.pos, to)), s(pct.round() as i32)];
                tell(host, w.ent, &tr("scanner.rim.signature", &with, ",\"color\":\"red\""));
            }
        } else if let (1, Some((at, cat))) = (scan.phase, scan.pending) {
            let c = [at[0] as f64 + 0.5, at[1] as f64 + 0.5, at[2] as f64 + 0.5];
            let with = [crate::breach::category_json(cat), s(crate::interior::d2(c, w.pos).sqrt() as i32), s(crate::breach::bearing(w.pos, at)), s(((scan.next_event - scan.now) / 20).max(0))];
            tell(host, w.ent, &tr("scanner.rim.incoming", &with, ",\"color\":\"gold\""));
        } else {
            tell(host, w.ent, &tr("scanner.rim.clear", &[], ",\"color\":\"green\""));
            if scan.next_event > 0 && scan.next_event != i64::MAX {
                let days = (scan.next_event - scan.now).max(0) as f64 / 24000.0;
                tell(host, w.ent, &tr("scanner.rim.next", &[s(format!("{days:.1}"))], ",\"color\":\"gray\""));
            }
        }
        // `totalKills`: o port conta as invasoes vencidas (`eventsCompleted`).
        tell(host, w.ent, &tr("scanner.rim.threat", &[s(scan.events.min(10)), s(scan.events)], ",\"color\":\"dark_aqua\""));
        if let Some(b) = scan.breach {
            if w.ent.tags(&*host).is_some_and(|t| t.contains(FIRST_DRIFT)) {
                let d = ((b[0] as f64 + 0.5 - w.pos[0]).powi(2) + (b[2] as f64 + 0.5 - w.pos[2]).powi(2)).sqrt() as i32;
                tell(host, w.ent, &tr("scanner.rim.breach", &[s(crate::breach::bearing(w.pos, b)), s(d), s(b[1])], ",\"color\":\"light_purple\""));
            }
        }
        Some(InteractionResult::Consume)
    }
}

/// `record(uuid).firstDrift`: o jogador ja derivou (e sabe onde fica a Fenda).
const FIRST_DRIFT: &str = "rim_first_drift";

// ---- Drift Rig -----------------------------------------------------------------------------

pub struct DriftRigPart;

#[mod_api::sunrise_part]
impl ItemPart for DriftRigPart {
    fn use_item(&self, host: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Success);
        };
        let (player, w) = who(host, event.player)?;
        // `findBrain`: um Fragmento de Cerebro de Kaiju na outra mao ou no inventario.
        if !cmd(host, w.ent, "execute if items entity @s container.* rim:kaiju_brain_fragment") && !cmd(host, w.ent, "execute if items entity @s weapon.offhand rim:kaiju_brain_fragment") {
            bar(host, w.ent, &tr("message.rim.drift_no_brain", &[], ",\"color\":\"gray\""));
            return Some(InteractionResult::Fail);
        }
        let cfg = crate::config::get();
        let breach = crate::breach::drift(host, w.pos, cfg.drift_draws_attack);
        player.set_item_cooldown(host, "rim:drift_rig", 200);
        cmd(host, w.ent, "advancement grant @s only rim:drift");
        if !creative(&*host, player) {
            cmd(host, w.ent, "clear @s rim:kaiju_brain_fragment 1");
            if let Some(l) = host.living(w.ent) {
                let slot = if event.hand == mod_api::Hand::Off { mod_api::EquipmentSlot::OffHand } else { mod_api::EquipmentSlot::MainHand };
                let _ = l.hurt_and_break(host, slot, 1);
            }
        }
        for (eff, t) in [("nausea", 220), ("darkness", 140), ("blindness", 40), ("weakness", 600)] {
            cmd(host, w.ent, &format!("effect give @s minecraft:{eff} {} 0", (t as f32 / 20.0).ceil() as i32));
        }
        // `Compat.notifySound`: so o jogador ouve.
        cmd(host, w.ent, "playsound rim:heartbeat player @s ~ ~ ~ 1.0 0.7");
        cmd(host, w.ent, "playsound rim:breach.pulse player @s ~ ~ ~ 0.8 0.6");
        tell(host, w.ent, &tr("message.rim.drift_start", &[], ",\"color\":\"dark_aqua\",\"italic\":true"));
        if let Some(b) = breach {
            let d = ((b[0] as f64 + 0.5 - w.pos[0]).powi(2) + (b[2] as f64 + 0.5 - w.pos[2]).powi(2)).sqrt() as i32;
            tell(host, w.ent, &tr("message.rim.drift_breach", &[s(crate::breach::bearing(w.pos, b)), s(d), s(b[0]), s(b[2])], ",\"color\":\"aqua\""));
        }
        // A Fenda nunca e selada no port (a Carga da Fenda nao tem a estrutura onde ser armada).
        tell(host, w.ent, &tr("message.rim.drift_hive", &[], ",\"color\":\"dark_purple\",\"italic\":true"));
        w.ent.add_tag(host, FIRST_DRIFT);
        Some(InteractionResult::Consume)
    }
}

// ---- Carga da Fenda ------------------------------------------------------------------------

/// `BreachChargeItem`: arma na fenda brilhante da estrutura da Fenda. A estrutura nao foi portada
/// (nao ha `breach_rift` no mundo), entao o uso da a resposta do original sem fenda por perto.
pub struct ChargePart;

#[mod_api::sunrise_part]
impl ItemPart for ChargePart {
    fn use_item(&self, host: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Success);
        };
        let (_, w) = who(host, event.player)?;
        bar(host, w.ent, &tr("message.rim.charge_no_rift", &[], ",\"color\":\"gray\""));
        Some(InteractionResult::Fail)
    }
}

// ---- Fertilizante de Kaiju -----------------------------------------------------------------

/// `KaijuFertilizerItem.useOn`: farinha de osso duas vezes em cada bloco de um 7 x 3 x 7.
pub struct FertilizerPart;

#[mod_api::sunrise_part]
impl ItemPart for FertilizerPart {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Success);
        };
        let player = host.player(event.player)?;
        let pe = player.entity();
        let level = pe.level(&*host)?;
        let c = event.pos;
        let mut any = false;
        for dx in -3..=3 {
            for dy in -1..=1 {
                for dz in -3..=3 {
                    let p = [c[0] + dx, c[1] + dy, c[2] + dz];
                    for _ in 0..2 {
                        if level.bone_meal(host, p) {
                            any = true;
                            cmd(host, pe, &format!("particle minecraft:happy_villager {} {} {} 0.3 0.3 0.3 0 6", p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5));
                        }
                    }
                }
            }
        }
        if !any {
            return Some(InteractionResult::Pass);
        }
        sound(host, pe, "minecraft:block.mud.place", [c[0] as f64 + 0.5, c[1] as f64 + 0.5, c[2] as f64 + 0.5], 1.0, 0.7);
        cmd(host, pe, "clear @s[gamemode=!creative] rim:kaiju_fertilizer 1");
        Some(InteractionResult::Success)
    }
}

// ---- Manual de Campo -----------------------------------------------------------------------

/// `FieldManualItem.use`: no cliente abre a tela do manual (`manual.rs`).
pub struct ManualPart;

#[mod_api::sunrise_part]
impl ItemPart for ManualPart {
    fn use_item(&self, host: HostSide<'_>, _event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if let HostSide::Client(host) = host {
            crate::manual::open(host);
        }
        Some(InteractionResult::Success)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// So componentes que algum item vanilla tem (o Starling recusa o resto e derruba todo o
    /// conteudo do mod: foi o que travou a 1.8.3 com `written_book_content`).
    #[test]
    fn itens_so_usam_componentes_de_item_vanilla() {
        const OK: &[&str] = &[
            "minecraft:lore", "minecraft:enchantment_glint_override", "minecraft:damage_resistant", "minecraft:max_damage",
            "minecraft:damage", "minecraft:consumable", "minecraft:use_remainder", "minecraft:equippable", "minecraft:enchantable",
            "minecraft:repairable", "minecraft:attribute_modifiers", "minecraft:item_model", "minecraft:item_name",
        ];
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/data/rim/sunrise/item")).unwrap() {
            let f = f.unwrap().path();
            let text = std::fs::read_to_string(&f).unwrap();
            // Chaves `"minecraft:x":` (os valores com id nao tem os dois pontos depois).
            for part in text.split('"').collect::<Vec<_>>().windows(2) {
                if part[0].starts_with("minecraft:") && part[1].trim_start().starts_with(':') {
                    assert!(OK.contains(&part[0]), "{}: {}", f.display(), part[0]);
                }
            }
        }
    }
}
