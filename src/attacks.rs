// Gerado por rim-gen/gen_attacks.py a partir das classes *Entity do Rim. Nao editar a mao.
#![allow(dead_code)]
pub struct Attack {
    pub id: i32,
    pub name: &'static str,
    pub duration: i32,
    pub impact: i32,
    pub cooldown: i32,
    pub min_range: f32,
    pub max_range: f32,
    pub max_angle: f32,
    pub weight: i32,
    pub behind: bool,
    pub rooted: bool,
    pub track: bool,
    pub ranged: bool,
    pub guard: bool,
    pub side: i32,
    pub charged: bool,
}

pub struct Combo {
    pub id: i32,
    pub name: &'static str,
    pub weight: i32,
    pub cooldown: i32,
    pub link: i32,
    pub steps: &'static [&'static Attack],
}
pub mod karloff {
    use super::{Attack, Combo};
    pub static BITE: Attack = Attack { id: 1, name: "bite", duration: 32, impact: 17, cooldown: 42, min_range: 0.0, max_range: 4.5, max_angle: 40.0, weight: 10, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static RAM: Attack = Attack { id: 2, name: "ram", duration: 64, impact: 20, cooldown: 168, min_range: 8.0, max_range: 32.0, max_angle: 25.0, weight: 10, behind: false, rooted: false, track: true, ranged: false, guard: false, side: 1, charged: true };
    pub static TAIL: Attack = Attack { id: 3, name: "tail", duration: 40, impact: 21, cooldown: 84, min_range: 0.0, max_range: 7.0, max_angle: 45.0, weight: 8, behind: true, rooted: true, track: false, ranged: false, guard: false, side: 1, charged: false };
    pub static CLAW: Attack = Attack { id: 4, name: "claw", duration: 36, impact: 18, cooldown: 50, min_range: 0.0, max_range: 5.5, max_angle: 55.0, weight: 8, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static ROAR: Attack = Attack { id: 5, name: "roar", duration: 68, impact: 28, cooldown: 700, min_range: 0.0, max_range: 48.0, max_angle: 180.0, weight: 2, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static CLAW_LEFT: Attack = Attack { id: 6, name: "claw_left", duration: 36, impact: 18, cooldown: 50, min_range: 0.0, max_range: 5.5, max_angle: 55.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: false, side: -1, charged: false };
    pub static GUARD: Attack = Attack { id: 20, name: "skull_guard", duration: 30, impact: 6, cooldown: 160, min_range: 0.0, max_range: 6.0, max_angle: 45.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: true, side: 1, charged: false };
    pub static ATTACKS: &[&Attack] = &[&BITE, &RAM, &TAIL, &CLAW, &ROAR, &CLAW_LEFT];
    pub static GUARD_MOVE: Option<&Attack> = Some(&GUARD);
    pub static COMBOS: &[Combo] = &[Combo { id: 1, name: "maul", weight: 7, cooldown: 160, link: 6, steps: &[&CLAW, &CLAW_LEFT, &BITE] }];
}
pub mod spineback {
    use super::{Attack, Combo};
    pub static SLASH: Attack = Attack { id: 1, name: "slash", duration: 38, impact: 19, cooldown: 48, min_range: 0.0, max_range: 6.5, max_angle: 50.0, weight: 10, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static SPINES: Attack = Attack { id: 2, name: "spines", duration: 46, impact: 26, cooldown: 122, min_range: 8.0, max_range: 40.0, max_angle: 30.0, weight: 12, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static ROLL: Attack = Attack { id: 3, name: "roll", duration: 62, impact: 14, cooldown: 200, min_range: 10.0, max_range: 36.0, max_angle: 25.0, weight: 8, behind: false, rooted: false, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static BITE: Attack = Attack { id: 4, name: "bite", duration: 34, impact: 18, cooldown: 56, min_range: 0.0, max_range: 5.0, max_angle: 35.0, weight: 6, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static ROAR: Attack = Attack { id: 5, name: "roar", duration: 72, impact: 28, cooldown: 650, min_range: 0.0, max_range: 56.0, max_angle: 180.0, weight: 2, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static SLASH_LEFT: Attack = Attack { id: 6, name: "slash_left", duration: 38, impact: 19, cooldown: 48, min_range: 0.0, max_range: 6.5, max_angle: 50.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: false, side: -1, charged: false };
    pub static GUARD: Attack = Attack { id: 20, name: "bristle", duration: 34, impact: 7, cooldown: 180, min_range: 0.0, max_range: 6.0, max_angle: 45.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: true, side: 1, charged: false };
    pub static ATTACKS: &[&Attack] = &[&SLASH, &SPINES, &ROLL, &BITE, &ROAR, &SLASH_LEFT];
    pub static GUARD_MOVE: Option<&Attack> = Some(&GUARD);
    pub static COMBOS: &[Combo] = &[Combo { id: 1, name: "rake", weight: 7, cooldown: 160, link: 6, steps: &[&SLASH, &SLASH_LEFT, &BITE] }];
}
pub mod leatherback {
    use super::{Attack, Combo};
    pub static SWIPE: Attack = Attack { id: 1, name: "swipe", duration: 42, impact: 21, cooldown: 52, min_range: 0.0, max_range: 9.0, max_angle: 60.0, weight: 10, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static SMASH: Attack = Attack { id: 2, name: "smash", duration: 52, impact: 30, cooldown: 116, min_range: 0.0, max_range: 9.5, max_angle: 40.0, weight: 10, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static EMP: Attack = Attack { id: 3, name: "emp", duration: 80, impact: 44, cooldown: 650, min_range: 0.0, max_range: 48.0, max_angle: 180.0, weight: 7, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static CHARGE: Attack = Attack { id: 4, name: "charge", duration: 68, impact: 20, cooldown: 244, min_range: 12.0, max_range: 40.0, max_angle: 25.0, weight: 9, behind: false, rooted: false, track: true, ranged: false, guard: false, side: 1, charged: true };
    pub static ROAR: Attack = Attack { id: 5, name: "roar", duration: 74, impact: 30, cooldown: 600, min_range: 0.0, max_range: 64.0, max_angle: 180.0, weight: 3, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static SWIPE_LEFT: Attack = Attack { id: 6, name: "swipe_left", duration: 42, impact: 21, cooldown: 52, min_range: 0.0, max_range: 9.0, max_angle: 60.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: false, side: -1, charged: false };
    pub static GUARD: Attack = Attack { id: 20, name: "forearm_guard", duration: 40, impact: 7, cooldown: 160, min_range: 0.0, max_range: 6.0, max_angle: 45.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: true, side: 1, charged: false };
    pub static ATTACKS: &[&Attack] = &[&SWIPE, &SMASH, &EMP, &CHARGE, &ROAR, &SWIPE_LEFT];
    pub static GUARD_MOVE: Option<&Attack> = Some(&GUARD);
    pub static COMBOS: &[Combo] = &[Combo { id: 1, name: "pummel", weight: 8, cooldown: 200, link: 7, steps: &[&SWIPE, &SWIPE_LEFT, &SMASH] }, Combo { id: 2, name: "one_two", weight: 6, cooldown: 160, link: 7, steps: &[&SWIPE, &SWIPE_LEFT] }];
}
pub mod otachi {
    use super::{Attack, Combo};
    pub static BITE: Attack = Attack { id: 1, name: "bite", duration: 34, impact: 18, cooldown: 52, min_range: 0.0, max_range: 6.0, max_angle: 40.0, weight: 10, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static ACID: Attack = Attack { id: 2, name: "acid", duration: 48, impact: 26, cooldown: 122, min_range: 6.0, max_range: 48.0, max_angle: 25.0, weight: 12, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static TAIL: Attack = Attack { id: 3, name: "tail_claw", duration: 44, impact: 24, cooldown: 84, min_range: 0.0, max_range: 15.0, max_angle: 70.0, weight: 9, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static DIVE: Attack = Attack { id: 4, name: "dive", duration: 56, impact: 30, cooldown: 90, min_range: 0.0, max_range: 90.0, max_angle: 180.0, weight: 20, behind: false, rooted: false, track: false, ranged: false, guard: false, side: 1, charged: false };
    pub static ROAR: Attack = Attack { id: 5, name: "roar", duration: 74, impact: 30, cooldown: 600, min_range: 0.0, max_range: 64.0, max_angle: 180.0, weight: 3, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static GUARD: Attack = Attack { id: 20, name: "wing_leap", duration: 24, impact: 6, cooldown: 140, min_range: 0.0, max_range: 6.0, max_angle: 45.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: true, side: 1, charged: false };
    pub static ATTACKS: &[&Attack] = &[&BITE, &ACID, &TAIL, &DIVE, &ROAR];
    pub static GUARD_MOVE: Option<&Attack> = Some(&GUARD);
    pub static COMBOS: &[Combo] = &[Combo { id: 1, name: "sting", weight: 8, cooldown: 180, link: 7, steps: &[&BITE, &TAIL] }, Combo { id: 2, name: "lash", weight: 6, cooldown: 220, link: 7, steps: &[&TAIL, &ACID] }];
}
pub mod raiju {
    use super::{Attack, Combo};
    pub static BITE: Attack = Attack { id: 1, name: "bite", duration: 30, impact: 16, cooldown: 38, min_range: 0.0, max_range: 8.0, max_angle: 40.0, weight: 12, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static MAUL: Attack = Attack { id: 2, name: "maul", duration: 56, impact: 20, cooldown: 138, min_range: 0.0, max_range: 7.5, max_angle: 30.0, weight: 8, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static LUNGE: Attack = Attack { id: 3, name: "lunge", duration: 52, impact: 16, cooldown: 158, min_range: 10.0, max_range: 36.0, max_angle: 25.0, weight: 10, behind: false, rooted: false, track: true, ranged: false, guard: false, side: 1, charged: true };
    pub static TAIL: Attack = Attack { id: 4, name: "tail", duration: 42, impact: 23, cooldown: 82, min_range: 0.0, max_range: 12.0, max_angle: 80.0, weight: 7, behind: true, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static ROAR: Attack = Attack { id: 5, name: "roar", duration: 68, impact: 28, cooldown: 600, min_range: 0.0, max_range: 64.0, max_angle: 180.0, weight: 3, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static GUARD: Attack = Attack { id: 20, name: "sidestep", duration: 20, impact: 6, cooldown: 120, min_range: 0.0, max_range: 6.0, max_angle: 45.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: true, side: 1, charged: false };
    pub static ATTACKS: &[&Attack] = &[&BITE, &MAUL, &LUNGE, &TAIL, &ROAR];
    pub static GUARD_MOVE: Option<&Attack> = Some(&GUARD);
    pub static COMBOS: &[Combo] = &[Combo { id: 1, name: "frenzy", weight: 9, cooldown: 160, link: 6, steps: &[&BITE, &BITE, &MAUL] }];
}
pub mod scunner {
    use super::{Attack, Combo};
    pub static HAYMAKER: Attack = Attack { id: 1, name: "haymaker", duration: 44, impact: 22, cooldown: 52, min_range: 0.0, max_range: 10.0, max_angle: 60.0, weight: 12, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static HAMMER: Attack = Attack { id: 2, name: "hammer", duration: 54, impact: 31, cooldown: 124, min_range: 0.0, max_range: 10.0, max_angle: 45.0, weight: 9, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static RAM: Attack = Attack { id: 3, name: "horn_ram", duration: 66, impact: 22, cooldown: 226, min_range: 12.0, max_range: 40.0, max_angle: 25.0, weight: 9, behind: false, rooted: false, track: true, ranged: false, guard: false, side: 1, charged: true };
    pub static ROAR: Attack = Attack { id: 4, name: "roar", duration: 74, impact: 32, cooldown: 600, min_range: 0.0, max_range: 64.0, max_angle: 180.0, weight: 3, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static HAYMAKER_LEFT: Attack = Attack { id: 5, name: "haymaker_left", duration: 44, impact: 22, cooldown: 52, min_range: 0.0, max_range: 10.0, max_angle: 60.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: false, side: -1, charged: false };
    pub static GUARD: Attack = Attack { id: 20, name: "horn_guard", duration: 44, impact: 7, cooldown: 160, min_range: 0.0, max_range: 6.0, max_angle: 45.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: true, side: 1, charged: false };
    pub static ATTACKS: &[&Attack] = &[&HAYMAKER, &HAMMER, &RAM, &ROAR, &HAYMAKER_LEFT];
    pub static GUARD_MOVE: Option<&Attack> = Some(&GUARD);
    pub static COMBOS: &[Combo] = &[Combo { id: 1, name: "one_two", weight: 8, cooldown: 160, link: 7, steps: &[&HAYMAKER, &HAYMAKER_LEFT] }, Combo { id: 2, name: "batter", weight: 7, cooldown: 220, link: 7, steps: &[&HAYMAKER, &HAYMAKER_LEFT, &HAMMER] }];
}
pub mod slattern {
    use super::{Attack, Combo};
    pub static NECK: Attack = Attack { id: 1, name: "neck_strike", duration: 42, impact: 23, cooldown: 56, min_range: 0.0, max_range: 20.0, max_angle: 35.0, weight: 10, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static TAILS: Attack = Attack { id: 2, name: "tail_storm", duration: 54, impact: 30, cooldown: 134, min_range: 0.0, max_range: 20.0, max_angle: 180.0, weight: 8, behind: false, rooted: true, track: false, ranged: false, guard: false, side: 1, charged: false };
    pub static STOMP: Attack = Attack { id: 3, name: "stomp", duration: 60, impact: 37, cooldown: 174, min_range: 0.0, max_range: 14.0, max_angle: 180.0, weight: 9, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static SONIC: Attack = Attack { id: 4, name: "mouth_beam", duration: 62, impact: 26, cooldown: 288, min_range: 0.0, max_range: 44.0, max_angle: 40.0, weight: 8, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static ROAR: Attack = Attack { id: 5, name: "roar", duration: 82, impact: 32, cooldown: 600, min_range: 0.0, max_range: 80.0, max_angle: 180.0, weight: 3, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static GUARD: Attack = Attack { id: 20, name: "crown_guard", duration: 40, impact: 8, cooldown: 180, min_range: 0.0, max_range: 6.0, max_angle: 45.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: true, side: 1, charged: false };
    pub static ATTACKS: &[&Attack] = &[&NECK, &TAILS, &STOMP, &SONIC, &ROAR];
    pub static GUARD_MOVE: Option<&Attack> = Some(&GUARD);
    pub static COMBOS: &[Combo] = &[Combo { id: 1, name: "crush", weight: 7, cooldown: 220, link: 8, steps: &[&NECK, &STOMP] }, Combo { id: 2, name: "storm", weight: 6, cooldown: 260, link: 8, steps: &[&NECK, &TAILS] }];
}
pub mod knifehead {
    use super::{Attack, Combo};
    pub static SLASH: Attack = Attack { id: 1, name: "slash", duration: 46, impact: 22, cooldown: 52, min_range: 0.0, max_range: 8.5, max_angle: 55.0, weight: 10, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static BITE: Attack = Attack { id: 2, name: "bite", duration: 36, impact: 19, cooldown: 60, min_range: 0.0, max_range: 5.5, max_angle: 35.0, weight: 6, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static STAB: Attack = Attack { id: 3, name: "blade_stab", duration: 54, impact: 31, cooldown: 108, min_range: 1.5, max_range: 14.0, max_angle: 22.0, weight: 9, behind: false, rooted: true, track: true, ranged: false, guard: false, side: 1, charged: false };
    pub static CHARGE: Attack = Attack { id: 4, name: "charge", duration: 74, impact: 22, cooldown: 240, min_range: 14.0, max_range: 48.0, max_angle: 25.0, weight: 12, behind: false, rooted: false, track: true, ranged: false, guard: false, side: 1, charged: true };
    pub static TAIL: Attack = Attack { id: 5, name: "tail_sweep", duration: 48, impact: 25, cooldown: 116, min_range: 0.0, max_range: 11.0, max_angle: 45.0, weight: 10, behind: true, rooted: true, track: false, ranged: false, guard: false, side: 1, charged: false };
    pub static ROAR: Attack = Attack { id: 6, name: "roar", duration: 76, impact: 30, cooldown: 600, min_range: 0.0, max_range: 64.0, max_angle: 180.0, weight: 3, behind: false, rooted: true, track: true, ranged: true, guard: false, side: 1, charged: true };
    pub static SLASH_LEFT: Attack = Attack { id: 7, name: "slash_left", duration: 46, impact: 22, cooldown: 52, min_range: 0.0, max_range: 8.5, max_angle: 55.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: false, side: -1, charged: false };
    pub static GUARD: Attack = Attack { id: 20, name: "crest_guard", duration: 36, impact: 6, cooldown: 160, min_range: 0.0, max_range: 6.0, max_angle: 45.0, weight: 0, behind: false, rooted: true, track: true, ranged: false, guard: true, side: 1, charged: false };
    pub static ATTACKS: &[&Attack] = &[&SLASH, &BITE, &STAB, &CHARGE, &TAIL, &ROAR, &SLASH_LEFT];
    pub static GUARD_MOVE: Option<&Attack> = Some(&GUARD);
    pub static COMBOS: &[Combo] = &[Combo { id: 1, name: "rend", weight: 8, cooldown: 180, link: 7, steps: &[&SLASH, &SLASH_LEFT, &BITE] }, Combo { id: 2, name: "gore", weight: 6, cooldown: 220, link: 7, steps: &[&SLASH, &STAB] }];
}
