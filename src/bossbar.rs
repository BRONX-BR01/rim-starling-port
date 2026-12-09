//! A barra de vida do Kaiju (`KaijuEntity.bossEvent`): "Nome — Categoria N" na cor da categoria,
//! 10 entalhes, tela escurecida, nevoa nas categorias IV e V, para quem esta vendo o Kaiju.
//!
//! O SDK so cria barras pelo `/bossbar` (`create_boss_bar`), que ficam salvas no mundo; por isso
//! cada barra se chama `rim:kaiju_<id>`, some quando o Kaiju morre ou sai de vista, e as que sobram
//! de uma sessao anterior sao apagadas na primeira passada.

use std::collections::HashMap;
use std::sync::Mutex;

use mod_api::{BossBarColor, BossBarOverlay, BossBarRef, EntityRef, LevelRef, ServerHost, Text};

use crate::config;
use crate::rig::KaijuStats;

/// Alcance de quem "ve" o Kaiju (o rastreio da entidade: 16 chunks).
const SEEN: f64 = 256.0;
const MAX: i32 = 1000;

struct Bar {
    bar: BossBarRef,
    value: i32,
    seen: i64,
}

#[derive(Default)]
struct State {
    bars: HashMap<u32, Bar>,
    world: Option<LevelRef>,
    swept: bool,
    tick: i64,
}

static ST: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = ST.lock().unwrap();
    f(g.get_or_insert_with(State::default))
}

fn bar_id(id: u32) -> String {
    format!("rim:kaiju_{id}")
}

/// `KaijuCategory`: numeral, cor do texto e cor da barra.
fn category(c: &str) -> (&'static str, &'static str, BossBarColor) {
    match c {
        "II" => ("II", "aqua", BossBarColor::Blue),
        "III" => ("III", "blue", BossBarColor::Blue),
        "IV" => ("IV", "light_purple", BossBarColor::Purple),
        "V" => ("V", "dark_red", BossBarColor::Red),
        _ => ("I", "gray", BossBarColor::White),
    }
}

/// `bossName`: nome do Kaiju + " — " + "Categoria N" colorida.
fn name(stats: &KaijuStats) -> Text {
    let (num, colour, _) = category(stats.category);
    let mut cat = Text::translate("category.rim.kaiju", vec![Text::literal(num)]);
    cat.style.color = Some(colour.to_string());
    Text::literal("").append(Text::translate(format!("entity.rim.{}", stats.id), Vec::new())).append(Text::literal(" — ")).append(cat)
}

/// Uma vez por mundo: apaga as barras `rim:kaiju_*` que ficaram salvas de outra sessao.
fn sweep_old(host: &mut dyn ServerHost) {
    let world = host.level("minecraft:overworld");
    let fresh = with(|s| {
        if s.world != world {
            s.world = world;
            s.swept = false;
            s.bars.clear();
        }
        !std::mem::replace(&mut s.swept, true)
    });
    if !fresh {
        return;
    }
    for b in host.boss_bars() {
        if b.id(&*host).is_some_and(|id| id.starts_with("rim:kaiju_")) {
            b.remove(host);
        }
    }
}

/// Um tick do Kaiju vivo: cria a barra, atualiza a vida e quem a ve.
pub fn update(host: &mut dyn ServerHost, entity: EntityRef, stats: &KaijuStats, level: LevelRef, pos: [f64; 3], health: f32, max_health: f32) {
    if !config::get().boss_bars {
        remove(host, entity.id());
        return;
    }
    sweep_old(host);
    let id = entity.id();
    let now = with(|s| s.tick);
    let known = with(|s| s.bars.get(&id).map(|b| (b.bar, b.value)));
    let (bar, last) = match known {
        Some(k) => k,
        None => {
            let bar = match host.boss_bar(&bar_id(id)) {
                Some(b) => b,
                None => match host.create_boss_bar(&bar_id(id), name(stats)) {
                    Ok(Some(b)) => b,
                    _ => return,
                },
            };
            // `initBossBar`.
            let (_, _, colour) = category(stats.category);
            let _ = bar.set_name(host, name(stats));
            bar.set_color(host, colour);
            bar.set_overlay(host, BossBarOverlay::Notched10);
            bar.set_darken_screen(host, true);
            bar.set_create_world_fog(host, crate::fx::category_level(stats.category) >= 4.0);
            bar.set_max(host, MAX);
            bar.set_visible(host, true);
            with(|s| s.bars.insert(id, Bar { bar, value: -1, seen: now }));
            (bar, -1)
        }
    };
    let value = ((health / max_health.max(1.0)).clamp(0.0, 1.0) * MAX as f32).round() as i32;
    if value != last {
        bar.set_value(host, value);
    }
    with(|s| {
        if let Some(b) = s.bars.get_mut(&id) {
            b.value = value;
            b.seen = now;
        }
    });
    // `startSeenByPlayer` / `stopSeenByPlayer`, a cada 10 ticks.
    if (now + id as i64) % 10 != 0 {
        return;
    }
    let mut near = Vec::new();
    let _ = level.visit_online_players(&*host, &mut |p| {
        if let Some(q) = p.entity().position(&*host) {
            let (dx, dz) = (q[0] - pos[0], q[2] - pos[2]);
            if dx * dx + dz * dz < SEEN * SEEN {
                near.push(p);
            }
        }
        std::ops::ControlFlow::Continue(())
    });
    let have = bar.players(&*host).unwrap_or_default();
    for p in &have {
        if !near.iter().any(|n| n.entity().id() == p.entity().id()) {
            bar.remove_player(host, *p);
        }
    }
    for p in near {
        if !have.iter().any(|h| h.entity().id() == p.entity().id()) {
            bar.add_player(host, p);
        }
    }
}

/// `die`: a barra zera (`bossEvent.setProgress(0)`).
pub fn dying(host: &mut dyn ServerHost, id: u32) {
    if let Some(bar) = with(|s| s.bars.get_mut(&id).map(|b| {
        b.value = 0;
        b.bar
    })) {
        bar.set_value(host, 0);
    }
}

/// `remove`: tira a barra de todos.
pub fn remove(host: &mut dyn ServerHost, id: u32) {
    let gone = with(|s| s.bars.remove(&id));
    if let Some(b) = gone {
        b.bar.remove(host);
    } else if let Some(b) = host.boss_bar(&bar_id(id)) {
        b.remove(host);
    }
}

/// Uma vez por tick do servidor: barras de Kaiju que pararam de ser atualizados (chunk
/// descarregado, entidade removida) somem depois de 2 s.
pub fn tick(host: &mut dyn ServerHost) {
    let stale: Vec<u32> = with(|s| {
        s.tick += 1;
        let now = s.tick;
        s.bars.iter().filter(|(_, b)| now - b.seen > 40).map(|(id, _)| *id).collect()
    });
    for id in stale {
        remove(host, id);
    }
}
