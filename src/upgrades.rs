//! `JaegerUpgradeItem` / `PrecursorImplantItem`: melhorias instaladas clicando no Jaeger com o item.
//! Cada sistema vai ate o nivel 3 (4 com o Implante Precursor). Os niveis ficam salvos no proprio
//! Jaeger, como tags da entidade (`rim_up_<sistema>_<n>`), e valem como no original:
//! armor: casco +15%/nivel e blindagem +2; fists: soco +12%; reactor: tanque e energia +15%,
//! recarga +20%, recarga do especial -10% (minimo 50%); servos: velocidade +6% e giro +8%;
//! weapons: armas +12%.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;

use mod_api::{EntityRef, PermissionLevel, ServerHost};

use crate::rig::JaegerStats;

pub const KEYS: [&str; 6] = ["armor", "fists", "reactor", "servos", "weapons", "precursor"];
pub const ARMOR: usize = 0;
pub const FISTS: usize = 1;
pub const REACTOR: usize = 2;
pub const SERVOS: usize = 3;
pub const WEAPONS: usize = 4;
pub const PRECURSOR: usize = 5;
pub const MAX_LEVEL: u8 = 3;

pub type Ups = [u8; 6];

thread_local! {
    static CUR: Cell<Ups> = const { Cell::new([0; 6]) };
}

/// As melhorias do Jaeger cujo tick (ou comando) esta rodando agora.
pub fn current() -> Ups {
    CUR.with(|c| c.get())
}

pub fn set_current(u: Ups) {
    CUR.with(|c| c.set(u));
}

pub fn level(i: usize) -> f32 {
    current()[i] as f32
}

fn tag(key: &str, n: u8) -> String {
    format!("rim_up_{key}_{n}")
}

/// Le os niveis salvos nas tags da entidade.
pub fn read(host: &dyn mod_api::Host, e: EntityRef) -> Ups {
    let mut out = [0u8; 6];
    let Some(tags) = e.tags(host) else { return out };
    for (i, key) in KEYS.iter().enumerate() {
        let top = if i == PRECURSOR { 1 } else { MAX_LEVEL + 1 };
        for n in 1..=top {
            if tags.contains(&tag(key, n)) {
                out[i] = n;
            }
        }
    }
    out
}

static CACHE: Mutex<Option<HashMap<(&'static str, Ups), &'static JaegerStats>>> = Mutex::new(None);

/// As medidas do Jaeger com as melhorias (casco, blindagem, velocidade, energia).
pub fn upgraded(base: &'static JaegerStats, u: Ups) -> &'static JaegerStats {
    if u[ARMOR] == 0 && u[SERVOS] == 0 && u[REACTOR] == 0 {
        return base;
    }
    let key = (base.id, [u[ARMOR], 0, u[REACTOR], u[SERVOS], 0, 0]);
    let mut g = CACHE.lock().unwrap();
    let map = g.get_or_insert_with(HashMap::new);
    *map.entry(key).or_insert_with(|| {
        let s = JaegerStats {
            health: base.health * (1.0 + 0.15 * u[ARMOR] as f32),
            armor: (base.armor + 2.0 * u[ARMOR] as f32).min(30.0),
            speed: base.speed * (1.0 + 0.06 * u[SERVOS] as f32),
            max_energy: base.max_energy * (1.0 + 0.15 * u[REACTOR] as f32),
            ..*base
        };
        Box::leak(Box::new(s))
    })
}

/// Resultado de usar um item de melhoria no Jaeger.
pub enum Applied {
    Installed(Ups),
    Refused,
}

/// `applyTo`: instala `key` (um de `KEYS`) no Jaeger. Gasta o item fora do criativo.
pub fn apply(host: &mut dyn ServerHost, jaeger: EntityRef, player: EntityRef, item: &str, height: f32, width: f32) -> Applied {
    let Some(i) = item.strip_prefix("rim:").and_then(|n| if n == "precursor_implant" { Some(PRECURSOR) } else { n.strip_prefix("upgrade_").and_then(|k| KEYS.iter().position(|x| *x == k)) }) else {
        return Applied::Refused;
    };
    let mut u = read(&*host, jaeger);
    let say = |host: &mut dyn ServerHost, json: String| {
        player.run_command(host, &format!("title @s actionbar {json}"), PermissionLevel::Gamemasters, true);
    };
    if i == PRECURSOR {
        if u[PRECURSOR] >= 1 {
            say(host, "{\"translate\":\"message.rim.implant_already\",\"color\":\"red\"}".into());
            return Applied::Refused;
        }
    } else if u[i] >= MAX_LEVEL + u[PRECURSOR] {
        say(host, "{\"translate\":\"message.rim.upgrade_max\",\"color\":\"red\"}".into());
        return Applied::Refused;
    }
    u[i] += 1;
    jaeger.add_tag(host, &tag(KEYS[i], u[i]));
    player.run_command(host, &format!("clear @s[gamemode=!creative] {item} 1"), PermissionLevel::Gamemasters, true);
    let Some(p) = jaeger.position(&*host) else { return Applied::Installed(u) };
    let (h, w) = (height as f64, width as f64);
    if i == PRECURSOR {
        let mid = [p[0], p[1] + h * 0.6, p[2]];
        crate::fx::play(host, jaeger, crate::fx::ev::JAEGER_POWER_UP, mid, 3.0, 0.6);
        particles(host, jaeger, "electric_spark", mid, [w * 0.4, h * 0.3, w * 0.4], 0.6, 60);
        particles(host, jaeger, "glow", mid, [w * 0.4, h * 0.3, w * 0.4], 0.1, 30);
        say(host, "{\"translate\":\"message.rim.implant_installed\",\"with\":[\"4\"],\"color\":\"aqua\"}".into());
    } else {
        let mid = [p[0], p[1] + h * 0.5, p[2]];
        crate::fx::play(host, jaeger, crate::fx::ev::JAEGER_ASSEMBLE, mid, 3.0, 1.1);
        crate::fx::play(host, jaeger, crate::fx::ev::JAEGER_POWER_UP, mid, 2.0, 1.4);
        particles(host, jaeger, "electric_spark", mid, [w * 0.5, h * 0.4, w * 0.5], 0.3, 40);
        particles(host, jaeger, "wax_off", mid, [w * 0.5, h * 0.4, w * 0.5], 0.5, 25);
        say(host, format!("{{\"translate\":\"message.rim.upgrade_installed\",\"with\":[{{\"translate\":\"upgrade.rim.{}\"}},\"{}\"],\"color\":\"green\"}}", KEYS[i], u[i]));
    }
    Applied::Installed(u)
}

fn particles(host: &mut dyn ServerHost, who: EntityRef, kind: &str, at: [f64; 3], spread: [f64; 3], speed: f64, count: i32) {
    let line = format!(
        "particle minecraft:{kind} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {speed} {count} force",
        at[0], at[1], at[2], spread[0], spread[1], spread[2]
    );
    who.run_command(host, &line, PermissionLevel::Gamemasters, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn melhorias_mudam_as_medidas_como_o_original() {
        let base = crate::stats::JAEGERS.iter().find(|s| s.id == "gipsy_danger").unwrap();
        assert!(std::ptr::eq(upgraded(base, [0; 6]), base));
        let u = upgraded(base, [2, 3, 1, 3, 0, 1]);
        assert!((u.health - base.health * 1.3).abs() < 1e-3);
        assert!((u.armor - (base.armor + 4.0)).abs() < 1e-3);
        assert!((u.speed - base.speed * 1.18).abs() < 1e-5);
        assert!((u.max_energy - base.max_energy * 1.15).abs() < 1e-3);
        assert_eq!(u.punch, base.punch);
        // Mesmo conjunto: mesma copia.
        assert!(std::ptr::eq(u, upgraded(base, [2, 0, 1, 3, 2, 0])));
    }
}
