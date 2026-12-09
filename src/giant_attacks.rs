//! Os ataques que so os gigantes (`*3xEntity`) tem, com os tempos do original. As tabelas
//! `GIANT_ATTACKS` (sem a guarda) usam estes mais os ataques comuns de `attacks.rs`.
#![allow(dead_code)]
use crate::attacks::Attack;

const fn atk(id: i32, name: &'static str, duration: i32, impact: i32, cooldown: i32, range: (f32, f32), angle: f32, weight: i32) -> Attack {
    Attack {
        id,
        name,
        duration,
        impact,
        cooldown,
        min_range: range.0,
        max_range: range.1,
        max_angle: angle,
        weight,
        behind: false,
        rooted: true,
        track: true,
        ranged: false,
        guard: false,
        side: 1,
        charged: false,
    }
}

const fn ranged(mut a: Attack) -> Attack {
    a.ranged = true;
    a
}
const fn no_track(mut a: Attack) -> Attack {
    a.track = false;
    a
}
const fn charged(mut a: Attack) -> Attack {
    a.charged = true;
    a
}
const fn mobile(mut a: Attack) -> Attack {
    a.rooted = false;
    a
}

/// `SIGHT`: o urro ao avistar o Jaeger (id diferente em cada especie; Slattern ve de 260).
pub const fn sight(id: i32, range: f32) -> Attack {
    ranged(atk(id, "sight", 46, 24, 0, (0.0, range), 180.0, 0))
}

pub mod karloff {
    use super::*;
    pub static SIGHT: Attack = sight(7, 200.0);
}
pub mod knifehead {
    use super::*;
    pub static FEINT: Attack = atk(8, "feint", 34, 13, 170, (0.0, 12.0), 35.0, 6);
    pub static SIGHT: Attack = sight(10, 200.0);
    pub static GORE: Attack = no_track(charged(atk(9, "gore", 92, 54, 500, (0.0, 11.0), 28.0, 34)));
    pub static MAUL: Attack = atk(11, "maul", 85, 20, 280, (0.0, 6.0), 30.0, 8);
    pub static FALLEN: Attack = no_track(ranged(atk(12, "fallen", 175, 174, 0, (0.0, 200.0), 180.0, 0)));
    pub static RISE: Attack = ranged(atk(13, "second_wind", 24, 23, 0, (0.0, 200.0), 180.0, 0));
}
pub mod raiju {
    use super::*;
    pub static SIGHT: Attack = sight(6, 200.0);
}
pub mod otachi {
    use super::*;
    pub static SIGHT: Attack = sight(7, 200.0);
    pub static CARRY: Attack = atk(8, "sky_carry", 240, 24, 900, (0.0, 18.0), 40.0, 40);
}
pub mod leatherback {
    use super::*;
    pub static SIGHT: Attack = sight(7, 200.0);
    pub static POUNCE: Attack = mobile(atk(8, "pounce", 110, 40, 360, (18.0, 70.0), 28.0, 10));
}
pub mod scunner {
    use super::*;
    pub static SIGHT: Attack = sight(6, 200.0);
}
pub mod spineback {
    use super::*;
    pub static SIGHT: Attack = sight(7, 200.0);
}
pub mod slattern {
    use super::*;
    pub static SIGHT: Attack = sight(6, 260.0);
    pub static LIFT: Attack = atk(7, "throat_lift", 150, 34, 420, (0.0, 22.0), 30.0, 12);
    pub static CALL: Attack = ranged(atk(8, "call_for_aid", 100, 46, 2000, (0.0, 260.0), 180.0, 60));
}

/// Os ataques que so o gigante tem, por especie.
pub fn giant_list(species: &str) -> &'static [&'static Attack] {
    match species {
        "karloff" => {
            static L: &[&Attack] = &[&karloff::SIGHT];
            L
        }
        "knifehead" => {
            static L: &[&Attack] = &[&knifehead::FEINT, &knifehead::SIGHT, &knifehead::GORE, &knifehead::MAUL, &knifehead::FALLEN, &knifehead::RISE];
            L
        }
        "raiju" => {
            static L: &[&Attack] = &[&raiju::SIGHT];
            L
        }
        "otachi" => {
            static L: &[&Attack] = &[&otachi::SIGHT, &otachi::CARRY];
            L
        }
        "leatherback" => {
            static L: &[&Attack] = &[&leatherback::SIGHT, &leatherback::POUNCE];
            L
        }
        "scunner" => {
            static L: &[&Attack] = &[&scunner::SIGHT];
            L
        }
        "spineback" => {
            static L: &[&Attack] = &[&spineback::SIGHT];
            L
        }
        "slattern" => {
            static L: &[&Attack] = &[&slattern::SIGHT, &slattern::LIFT, &slattern::CALL];
            L
        }
        _ => &[],
    }
}

/// Acha um ataque gigante (so os novos) pela especie e id.
pub fn find(species: &str, id: i32) -> Option<&'static Attack> {
    giant_list(species).iter().copied().find(|a| a.id == id)
}
