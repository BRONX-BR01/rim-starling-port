//! Nucleo de Jaeger no Survival (`JaegerCoreItem` + `JaegerEntity.recall`/`saveJaegerData`):
//! usar o nucleo num bloco monta o Jaeger (se houver espaco), gasta o item e traz o casco, as
//! melhorias e o dono guardados nele; agachar com a mao vazia no proprio Jaeger o guarda de volta.
//! O estado fica em tags da entidade: `rim_hp_<casco>`, `rim_up_*` (melhorias) e
//! `rim_owner_<uuid>`.

use mod_api::{EntityRef, EntitySpawn, HostSide, InteractionResult, ItemPart, PermissionLevel, ServerHost, SpawnBody, Tag, UseOnEvent};

use crate::jserver::Jaegers;
use crate::rig::JaegerStats;
use crate::upgrades::{self, Ups};

const HP: &str = "rim_hp_";
const OWNER: &str = "rim_owner_";

/// O casco salvo na entidade (`rim_hp_<n>`).
pub fn saved_hp(host: &dyn mod_api::Host, e: EntityRef) -> Option<f32> {
    let tags = e.tags(host)?;
    tags.iter_utf16().find_map(|t| String::from_utf16(t).ok()?.strip_prefix(HP)?.parse::<f32>().ok())
}

/// Grava o casco em `rim_hp_<n>` quando mudou. Devolve o valor salvo.
pub fn save_hp(host: &mut dyn ServerHost, e: EntityRef, hp: f32, last: i32) -> i32 {
    let n = hp.round().max(1.0) as i32;
    if n == last {
        return last;
    }
    if last >= 0 {
        e.remove_tag(host, &format!("{HP}{last}"));
    } else if let Some(old) = saved_hp(&*host, e) {
        e.remove_tag(host, &format!("{HP}{}", old.round() as i32));
    }
    e.add_tag(host, &format!("{HP}{n}"));
    n
}

pub fn owner(host: &dyn mod_api::Host, e: EntityRef) -> Option<u128> {
    let tags = e.tags(host)?;
    tags.iter_utf16().find_map(|t| u128::from_str_radix(String::from_utf16(t).ok()?.strip_prefix(OWNER)?, 16).ok())
}

pub fn set_owner(host: &mut dyn ServerHost, e: EntityRef, uuid: u128) {
    if owner(&*host, e).is_none() {
        e.add_tag(host, &format!("{OWNER}{uuid:032x}"));
    }
}

/// `saveJaegerData` em SNBT: casco, melhorias e dono.
pub fn jaeger_data(host: &dyn mod_api::Host, e: EntityRef, health: f32, ups: Ups) -> String {
    let mut up = Vec::new();
    for (i, k) in upgrades::KEYS.iter().enumerate() {
        if ups[i] > 0 {
            up.push(format!("{k}:{}", ups[i]));
        }
    }
    let mut s = format!("{{Health:{:.1}f,Upgrades:{{{}}}", health.max(1.0), up.join(","));
    if let Some(o) = owner(host, e) {
        let w = [(o >> 96) as u32 as i32, (o >> 64) as u32 as i32, (o >> 32) as u32 as i32, o as u32 as i32];
        s.push_str(&format!(",Owner:[I;{},{},{},{}]", w[0], w[1], w[2], w[3]));
    }
    s.push('}');
    s
}

/// O que o nucleo guarda (`loadJaegerData`).
#[derive(Default, Debug, PartialEq)]
pub struct CoreData {
    pub health: Option<f32>,
    pub ups: Ups,
    pub owner: Option<u128>,
}

fn num(t: &Tag) -> Option<f64> {
    Some(match t {
        Tag::Byte(v) => *v as f64,
        Tag::Short(v) => *v as f64,
        Tag::Int(v) => *v as f64,
        Tag::Long(v) => *v as f64,
        Tag::Float(b) => f32::from_bits(*b) as f64,
        Tag::Double(b) => f64::from_bits(*b),
        _ => return None,
    })
}

pub fn read_core(stack: &mod_api::ItemStack) -> CoreData {
    let mut out = CoreData::default();
    let Some(c) = stack.components() else { return out };
    let patch = Tag::Compound(c.as_nbt().clone());
    let Some(d) = patch.get("minecraft:custom_data").and_then(|t| t.get("JaegerData")) else { return out };
    out.health = d.get("Health").and_then(num).map(|v| v as f32);
    if let Some(u) = d.get("Upgrades") {
        for (i, k) in upgrades::KEYS.iter().enumerate() {
            out.ups[i] = u.get(k).and_then(num).map_or(0, |v| v.clamp(0.0, 4.0) as u8);
        }
    }
    if let Some(Tag::IntArray(w)) = d.get("Owner") {
        if w.len() == 4 {
            out.owner = Some(w.iter().fold(0u128, |a, x| (a << 32) | (*x as u32 as u128)));
        }
    }
    out
}

/// `JaegerCoreItem.useOn`.
pub struct CorePart {
    pub kind: String,
    pub stats: &'static JaegerStats,
    pub jaegers: Jaegers,
}

/// Ha espaco para o Jaeger? A caixa sem os 2,5 de baixo (o original ignora o chao irregular).
fn room(host: &dyn mod_api::Host, level: mod_api::LevelRef, at: [f64; 3], half: f64, height: f64) -> bool {
    let lo = [at[0] - half + 0.3, at[1] + 2.5, at[2] - half + 0.3];
    let hi = [at[0] + half - 0.3, at[1] + height - 0.3, at[2] + half - 0.3];
    for x in lo[0].floor() as i32..=hi[0].floor() as i32 {
        for y in lo[1].floor() as i32..=hi[1].floor() as i32 {
            for z in lo[2].floor() as i32..=hi[2].floor() as i32 {
                let mut hit = false;
                let _ = level.visit_block_collision(host, [x, y, z], &mut |b| {
                    let (x0, y0, z0, x1, y1, z1) = (x as f64 + b[0], y as f64 + b[1], z as f64 + b[2], x as f64 + b[3], y as f64 + b[4], z as f64 + b[5]);
                    if x0 < hi[0] && x1 > lo[0] && y0 < hi[1] && y1 > lo[1] && z0 < hi[2] && z1 > lo[2] {
                        hit = true;
                        return std::ops::ControlFlow::Break(());
                    }
                    std::ops::ControlFlow::Continue(())
                });
                if hit {
                    return false;
                }
            }
        }
    }
    true
}

#[mod_api::sunrise_part]
impl ItemPart for CorePart {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Success);
        };
        let player = host.player(event.player)?;
        let pe = player.entity();
        let level = pe.level(&*host)?;
        let up = event.face == [0, 1, 0];
        let pos = [
            event.pos[0] as f64 + 0.5 + if up { 0.0 } else { event.face[0] as f64 },
            event.pos[1] as f64 + if up { 1.0 } else { event.face[1] as f64 },
            event.pos[2] as f64 + 0.5 + if up { 0.0 } else { event.face[2] as f64 },
        ];
        let (hw, hh) = crate::config::hitbox(self.stats.width, self.stats.height);
        if !room(&*host, level, pos, hw as f64 * 0.5, hh as f64) {
            pe.run_command(host, "title @s actionbar {\"translate\":\"message.rim.no_space\",\"color\":\"red\"}", PermissionLevel::Gamemasters, true);
            return Some(InteractionResult::Fail);
        }
        let data = read_core(event.stack);
        let yaw = pe.rotation(&*host).map_or(0.0, |r| r[0]);
        let mut spawn = EntitySpawn::new(SpawnBody::General);
        spawn.rotation = Some([yaw, 0.0]);
        let Some(e) = level.spawn_entity(host, &self.kind, pos, &spawn) else {
            return Some(InteractionResult::Fail);
        };
        for (i, k) in upgrades::KEYS.iter().enumerate() {
            for n in 1..=data.ups[i] {
                e.add_tag(host, &format!("rim_up_{k}_{n}"));
            }
        }
        let ups_now = upgrades::upgraded(self.stats, data.ups);
        if let Some(hp) = data.health {
            save_hp(host, e, hp.min(ups_now.health), -1);
        }
        set_owner(host, e, data.owner.unwrap_or(event.player));
        if !player.is_creative(&*host).unwrap_or(false) {
            let slot = if event.hand == mod_api::Hand::Off { "weapon.offhand" } else { "weapon.mainhand" };
            pe.run_command(host, &format!("item replace entity @s {slot} with minecraft:air"), PermissionLevel::Gamemasters, true);
        }
        let line = format!("title @s actionbar {{\"translate\":\"message.rim.deploying\",\"with\":[{{\"translate\":\"jaeger.rim.{}\"}}],\"color\":\"aqua\"}}", self.stats.id);
        pe.run_command(host, &line, PermissionLevel::Gamemasters, true);
        pe.run_command(host, "advancement grant @s only rim:deploy_jaeger", PermissionLevel::Gamemasters, true);
        let _ = &self.jaegers;
        Some(InteractionResult::Consume)
    }
}

/// `recall`: agachado e de mao vazia no proprio Jaeger (sem piloto), ele volta para o nucleo.
pub fn recall(host: &mut dyn ServerHost, jaegers: &Jaegers, jaeger: EntityRef, stats: &'static JaegerStats, player: mod_api::PlayerRef) -> InteractionResult {
    let pe = player.entity();
    let me = pe.uuid(host);
    let creative = player.is_creative(&*host).unwrap_or(false);
    if let (Some(o), Some(me)) = (owner(&*host, jaeger), me) {
        if o != me && !creative {
            pe.run_command(host, "title @s actionbar {\"translate\":\"message.rim.not_owner\"}", PermissionLevel::Gamemasters, true);
            return InteractionResult::Fail;
        }
    }
    let id = jaeger.id();
    let (health, ups) = {
        let jm = jaegers.lock().unwrap();
        jm.get(&id).map_or((stats.health, upgrades::read(&*host, jaeger)), |st| (st.health, st.ups))
    };
    let data = jaeger_data(&*host, jaeger, health, ups);
    pe.run_command(host, &format!("give @s rim:{}_core[minecraft:custom_data={{JaegerData:{data}}}]", stats.id), PermissionLevel::Gamemasters, true);
    if let Some(p) = jaeger.position(&*host) {
        let mid = [p[0], p[1] + stats.height as f64 * 0.5, p[2]];
        crate::fx::play(host, jaeger, crate::fx::ev::JAEGER_POWER_DOWN, mid, 3.0, 1.2);
        let w = stats.width as f64 * 0.6;
        jaeger.run_command(host, &format!("particle minecraft:cloud {:.2} {:.2} {:.2} {w:.2} 0.05 {w:.2} 0.05 40 force", mid[0], mid[1], mid[2]), PermissionLevel::Gamemasters, true);
    }
    let line = format!("title @s actionbar {{\"translate\":\"message.rim.recalled\",\"with\":[{{\"translate\":\"jaeger.rim.{}\"}}]}}", stats.id);
    pe.run_command(host, &line, PermissionLevel::Gamemasters, true);
    jaegers.lock().unwrap().remove(&id);
    jaeger.discard(host);
        InteractionResult::Success
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dados_do_nucleo_vao_e_voltam() {
        // O texto SNBT que o nucleo recebe tem o formato que `read_core` le.
        let ups: Ups = [2, 0, 1, 0, 3, 1];
        let mut up = Vec::new();
        for (i, k) in upgrades::KEYS.iter().enumerate() {
            if ups[i] > 0 {
                up.push(format!("{k}:{}", ups[i]));
            }
        }
        assert_eq!(up.join(","), "armor:2,reactor:1,weapons:3,precursor:1");
        let o: u128 = 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210;
        let w = [(o >> 96) as u32 as i32, (o >> 64) as u32 as i32, (o >> 32) as u32 as i32, o as u32 as i32];
        assert_eq!(w.iter().fold(0u128, |a, x| (a << 32) | (*x as u32 as u128)), o);
    }
}
