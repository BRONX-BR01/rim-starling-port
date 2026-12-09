//! `RimAdvancements.onKaijuKilled`: quem derrubou um Kaiju ganha `first_kill`, a conquista da
//! categoria (III, IV, V) e, se matou fora de um Jaeger, `on_foot`.
//!
//! O jogo nao diz ao mod quem deu o golpe final. O credito vai ao piloto do ultimo Jaeger que
//! acertou o Kaiju; sem Jaeger, ao jogador a pe mais perto (ate 32 blocos).

use mod_api::{EntityRef, PermissionLevel, ServerHost};

use crate::jserver::Jaegers;

/// As conquistas que o abate de um Kaiju desta categoria concede.
pub fn kill_awards(category: &str, on_foot: bool) -> Vec<&'static str> {
    let mut out = vec!["first_kill"];
    match category {
        "III" => out.push("category_iii"),
        "IV" => out.push("category_iv"),
        "V" => out.push("category_v"),
        _ => {}
    }
    if on_foot {
        out.push("on_foot");
    }
    out
}

fn grant(host: &mut dyn ServerHost, player: EntityRef, ids: &[&str]) {
    for id in ids {
        player.run_command(host, &format!("advancement grant @s only rim:{id}"), PermissionLevel::Gamemasters, true);
    }
}

pub fn on_kaiju_killed(host: &mut dyn ServerHost, jaegers: &Jaegers, kaiju: EntityRef, last_jaeger: Option<u32>, category: &str, at: [f64; 3]) {
    if let Some(p) = last_jaeger.and_then(|j| crate::jserver::pilot_of(jaegers, j)).and_then(|p| host.entity(p)) {
        grant(host, p, &kill_awards(category, false));
        return;
    }
    let Some(level) = kaiju.level(&*host) else { return };
    let piloting: Vec<u32> = jaegers.lock().unwrap().values().filter_map(|s| s.pilot).collect();
    let mut best: Option<(f64, EntityRef)> = None;
    let _ = level.visit_online_players(&*host, &mut |p| {
        let e = p.entity();
        if p.is_spectator(&*host) != Some(true) && !piloting.contains(&e.id()) {
            if let Some(q) = e.position(&*host) {
                let d2 = (q[0] - at[0]).powi(2) + (q[1] - at[1]).powi(2) + (q[2] - at[2]).powi(2);
                if d2 < 32.0 * 32.0 && best.is_none_or(|(b, _)| d2 < b) {
                    best = Some((d2, e));
                }
            }
        }
        std::ops::ControlFlow::Continue(())
    });
    if let Some((_, p)) = best {
        grant(host, p, &kill_awards(category, true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conquistas_do_abate_como_no_original() {
        assert_eq!(kill_awards("II", false), vec!["first_kill"]);
        assert_eq!(kill_awards("IV", true), vec!["first_kill", "category_iv", "on_foot"]);
        assert_eq!(kill_awards("V", false), vec!["first_kill", "category_v"]);
    }
}
