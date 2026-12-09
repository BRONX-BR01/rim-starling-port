//! A parte do `GiantKaiju` que cuida dos pes no servidor: `footsteps` (passada + passos dos
//! golpes, `scriptSteps` e `footwork` de cada `*3xEntity`), o `GiantStruck` e o anexo que leva
//! tudo isso ao modelo do cliente.

use crate::gait::{self, Body, GiantGait, Struck, Terrain};
use crate::sync::{GSync, GAIT_KEY};
use mod_api::{Holder, Host, LevelRef, ServerHost};

/// Um passo roteirizado: quando o relogio do ataque passa de `at` (o impacto do golpe `base` mais
/// `at`, ou `at` absoluto sem `base`), o pe `foot` da um passo `ahead` a frente e `out` para fora.
#[derive(Clone, Copy)]
struct Scripted {
    attack: i32,
    base: Option<&'static str>,
    at: f32,
    foot: usize,
    ahead: f64,
    out: f64,
}

const fn s(attack: i32, base: Option<&'static str>, at: f32, foot: usize, ahead: f64, out: f64) -> Scripted {
    Scripted { attack, base, at, foot, ahead, out }
}

/// `footwork` de cada `*3xEntity`, na ordem do original.
fn footwork(species: &str) -> &'static [Scripted] {
    match species {
        "karloff" => {
            const L: &[Scripted] = &[
            s(1, Some("bite"), -10.0, 0, 4.0, 0.2),
            s(4, Some("claw"), -12.0, 0, 5.0, 0.4),
            s(6, Some("claw_left"), -12.0, 1, 5.0, 0.4),
            s(3, Some("tail"), -12.0, 1, -4.0, 1.4),
            s(3, Some("tail"), 6.0, 0, 2.0, 0.8),
            s(5, None, 6.0, 0, -2.0, 1.8),
            s(5, None, 12.0, 1, -2.0, 1.8),
            s(20, None, 1.0, 1, -4.0, 0.5),
            ];
            L
        }
        "knifehead" => {
            const L: &[Scripted] = &[
            s(1, Some("slash"), -15.0, 0, 6.0, 0.4),
            s(1, Some("slash"), 7.0, 1, 3.0, 0.2),
            s(7, Some("slash_left"), -15.0, 1, 6.0, 0.4),
            s(7, Some("slash_left"), 7.0, 0, 3.0, 0.2),
            s(2, Some("bite"), -13.0, 0, 4.0, 0.2),
            s(4, None, 5.0, 1, -5.0, 0.2),
            s(4, None, 13.0, 0, 3.0, 0.1),
            s(9, None, 10.0, 1, -6.0, 0.5),
            s(9, Some("gore"), -11.0, 0, 11.0, 0.3),
            s(9, Some("gore"), 22.0, 1, 5.0, 0.2),
            s(3, Some("stab"), -17.0, 0, 8.0, 0.3),
            s(3, Some("stab"), 9.0, 1, 4.0, 0.0),
            s(5, Some("tail"), -13.0, 1, -5.0, 1.6),
            s(5, Some("tail"), 7.0, 0, 2.5, 1.0),
            s(6, Some("roar"), -30.0, 0, 2.5, 2.4),
            s(6, Some("roar"), -16.0, 1, -2.5, 2.4),
            s(20, None, 1.0, 1, -5.0, 0.5),
            ];
            L
        }
        "leatherback" => {
            const L: &[Scripted] = &[
            s(1, Some("swipe"), -12.0, 0, 4.0, 0.4),
            s(6, Some("swipe_left"), -12.0, 1, 4.0, 0.4),
            s(2, Some("smash"), -18.0, 0, 2.5, 1.0),
            s(2, Some("smash"), -14.0, 1, 2.5, 1.0),
            s(3, None, 6.0, 0, -2.0, 1.6),
            s(3, None, 12.0, 1, -2.0, 1.6),
            s(5, None, 6.0, 0, -2.0, 1.6),
            s(5, None, 12.0, 1, -2.0, 1.6),
            s(8, None, 8.0, 0, -3.0, 0.8),
            s(8, None, 14.0, 1, -3.0, 0.8),
            s(20, None, 1.0, 1, -4.0, 0.5),
            ];
            L
        }
        "otachi" => {
            const L: &[Scripted] = &[
            s(1, Some("bite"), -10.0, 0, 4.0, 0.2),
            s(3, Some("tail"), -14.0, 1, -3.0, 1.2),
            s(3, Some("tail"), -8.0, 0, 2.0, 0.8),
            s(2, None, 6.0, 0, -2.0, 1.4),
            s(2, None, 12.0, 1, -2.0, 1.4),
            s(5, None, 6.0, 0, -2.0, 1.4),
            s(5, None, 12.0, 1, -2.0, 1.4),
            s(20, None, 1.0, 1, -4.0, 0.5),
            ];
            L
        }
        "raiju" => {
            const L: &[Scripted] = &[
            s(1, Some("bite"), -10.0, 0, 4.0, 0.2),
            s(2, Some("maul"), -12.0, 1, 4.0, 0.4),
            s(4, Some("tail"), -12.0, 1, -3.0, 1.4),
            s(4, Some("tail"), 6.0, 0, 2.0, 0.8),
            s(5, None, 6.0, 0, -2.0, 1.4),
            s(5, None, 12.0, 1, -2.0, 1.4),
            s(20, None, 1.0, 1, -4.0, 0.5),
            ];
            L
        }
        "scunner" => {
            const L: &[Scripted] = &[
            s(1, Some("haymaker"), -14.0, 0, 6.0, 0.4),
            s(5, Some("haymaker_left"), -14.0, 1, 6.0, 0.4),
            s(2, Some("hammer"), -20.0, 0, 3.0, 1.0),
            s(2, Some("hammer"), -14.0, 1, 3.0, 1.0),
            s(3, None, 6.0, 1, -4.0, 0.4),
            s(3, None, 14.0, 0, 2.0, 0.2),
            s(4, Some("roar"), -28.0, 0, 2.5, 2.2),
            s(4, Some("roar"), -14.0, 1, -2.5, 2.2),
            s(20, None, 1.0, 1, -4.0, 0.5),
            ];
            L
        }
        "slattern" => {
            const L: &[Scripted] = &[
            s(1, Some("neck"), -12.0, 0, 7.0, 0.4),
            s(3, Some("stomp"), -18.0, 1, 6.0, 0.6),
            s(4, None, 6.0, 0, -3.0, 2.4),
            s(4, None, 14.0, 1, -3.0, 2.4),
            s(5, None, 6.0, 0, -3.0, 2.4),
            s(5, None, 14.0, 1, -3.0, 2.4),
            s(8, None, 6.0, 0, -3.0, 2.4),
            s(8, None, 14.0, 1, -3.0, 2.4),
            s(7, Some("lift"), -12.0, 0, 8.0, 0.4),
            s(7, Some("lift"), 30.0, 1, -4.0, 1.2),
            s(20, None, 1.0, 1, -5.0, 0.5),
            ];
            L
        }
        "spineback" => {
            const L: &[Scripted] = &[
            s(1, Some("slash"), -12.0, 0, 5.0, 0.4),
            s(6, Some("slash_left"), -12.0, 1, 5.0, 0.4),
            s(2, None, 6.0, 0, -2.0, 1.6),
            s(2, None, 12.0, 1, -2.0, 1.6),
            s(5, None, 6.0, 0, -2.0, 1.6),
            s(5, None, 12.0, 1, -2.0, 1.6),
            s(4, Some("bite"), -10.0, 0, 4.0, 0.2),
            s(20, None, 1.0, 1, -4.0, 0.5),
            ];
            L
        }
        _ => &[],
    }
}

/// O terreno do servidor para a passada (`groundAt` / `groundWithin` do original).
pub struct Ground<'a> {
    host: &'a dyn Host,
    level: LevelRef,
    trees: [Option<mod_api::TagKey<mod_api::BlockKey>>; 2],
}

impl<'a> Ground<'a> {
    pub fn new(host: &'a dyn Host, level: LevelRef) -> Ground<'a> {
        let key = |n: &str| {
            let id = mod_api::Identifier::parse(n).ok()?;
            Some(host.tags().key(&id)?.typed::<mod_api::BlockKey>())
        };
        Ground { host, level, trees: [key("minecraft:leaves"), key("minecraft:logs")] }
    }

    /// Bloco com colisao propria em `pos` (nao folha nem tronco quando `skip_trees`): o topo.
    fn top(&self, pos: [i32; 3], skip_trees: bool) -> Option<f64> {
        let h = self.level.block_floor_height(self.host, pos)?;
        if !(h > 0.0) || !h.is_finite() {
            return None;
        }
        if skip_trees {
            if let Some(b) = self.level.block(self.host, pos) {
                let tags = self.host.tags();
                if self.trees.iter().flatten().any(|t| tags.block_in_tag(b, *t) == Some(true)) {
                    return None;
                }
            }
        }
        Some(pos[1] as f64 + h)
    }
}

impl Terrain for Ground<'_> {
    fn ground_at(&mut self, x: f64, z: f64, from: f64) -> f64 {
        let (bx, bz) = (x.floor() as i32, z.floor() as i32);
        let top = from.floor() as i32 + 10;
        let mut y = top;
        while y >= top - 22 {
            if let Some(h) = self.top([bx, y, bz], true) {
                return h;
            }
            y -= 1;
        }
        from
    }

    fn ground_within(&mut self, x: f64, y: f64, z: f64) -> bool {
        let (bx, bz) = (x.floor() as i32, z.floor() as i32);
        let top = y.floor() as i32;
        (0..=7).any(|d| self.top([bx, top - d, bz], false).is_some())
    }
}

/// O estado de pes de um gigante (fica no `MobState`).
pub struct GiantFeet {
    species: &'static str,
    pub gait: GiantGait,
    pub struck: Struck,
    step_attack: i32,
    step_clock: f32,
    stagger_clock: i32,
    was_staggered: bool,
    pub age: i32,
    last: Option<GSync>,
    pace: f32,
}

/// O que `footsteps` precisa saber do Kaiju neste tick.
pub struct Now {
    pub pos: [f64; 3],
    pub yaw: f32,
    pub grounded: bool,
    pub health: f32,
    /// Ataque atual e o seu relogio (`attackTime(0)` no servidor = ticks do ataque).
    pub attack: i32,
    pub attack_t: f32,
    pub staggered: bool,
    pub dead: bool,
    pub aggressive: bool,
    /// Um Jaeger vivo dentro da caixa inflada (`foeNear`: o golpe para no impacto).
    pub foe_near: bool,
    pub lost: i32,
    /// Voando (Otachi): sem passos.
    pub flying: bool,
}

impl GiantFeet {
    pub fn new(species: &'static str) -> Option<GiantFeet> {
        let (build, struck) = gait::kaiju_build(species)?;
        Some(GiantFeet {
            species,
            gait: GiantGait::new(build),
            struck: Struck::new(struck),
            step_attack: 0,
            step_clock: -1.0,
            stagger_clock: 0,
            was_staggered: false,
            age: 0,
            last: None,
            pace: crate::server::kaiju_pace(species),
        })
    }

    fn body(&self, n: &Now) -> Body {
        Body { x: n.pos[0], y: n.pos[1], z: n.pos[2], yaw: n.yaw, tick: self.age }
    }

    /// `GiantKaiju.footsteps` (sem nado nem voo, que os Kaiju do port nao fazem em terra).
    /// `down(onde, forca)` e o `footDown` de cada pisada.
    pub fn footsteps(&mut self, n: &Now, impact_of: &dyn Fn(&str) -> Option<i32>, w: &mut dyn Terrain, down: &mut dyn FnMut(usize, [f64; 3], f32)) {
        self.age += 1;
        // `footsteps`: nada nadando, voando ou morto.
        if n.dead || n.flying {
            return;
        }
        self.script_steps(n, impact_of, w);
        let body = self.body(n);
        self.gait.tick(&body, n.grounded, n.attack == 0, w, &mut |foot, at, strength| down(foot, at, strength));
    }

    fn script_steps(&mut self, n: &Now, impact_of: &dyn Fn(&str) -> Option<i32>, w: &mut dyn Terrain) {
        let id = n.attack;
        let t = n.attack_t;
        if id != self.step_attack || t < self.step_clock {
            self.step_attack = id;
            self.step_clock = -1.0;
        }
        let from = self.step_clock;
        self.step_clock = t;
        let body = self.body(n);
        let heavy = self.struck.tick(n.health, self.age);
        if heavy && id == 0 && self.gait.moving() < 0.5 {
            self.gait.take_step(1, &body, w, -4.0, 0.4, 14, 0.8);
        }
        let stunned = n.staggered;
        self.stagger_clock = if stunned { self.stagger_clock + 1 } else { 0 };
        if stunned && !self.was_staggered {
            self.gait.take_step(1, &body, w, -5.0, 0.6, 14, 0.9);
        } else if self.stagger_clock == 34 {
            self.gait.take_step(0, &body, w, -3.0, 0.8, 18, 0.7);
        }
        self.was_staggered = stunned;
        if self.gait.moving() > 0.5 {
            return;
        }
        let ticks = (9.0 * self.pace) as i32;
        for sc in footwork(self.species).iter().filter(|sc| sc.attack == id) {
            let at = match sc.base {
                Some(name) => match impact_of(name) {
                    Some(i) => i as f32 + sc.at,
                    None => continue,
                },
                None => sc.at,
            };
            // `step(from, to, at, ...)`: so no tick em que o relogio passa por `at`.
            if from < at && t >= at {
                self.gait.take_step(sc.foot, &body, w, sc.ahead, sc.out, ticks, 0.85);
            }
        }
    }

    /// Onde esta o pe `f` agora.
    pub fn foot_at(&self, f: usize, pos: [f64; 3], yaw: f32) -> [f64; 3] {
        let body = Body { x: pos[0], y: pos[1], z: pos[2], yaw, tick: self.age };
        let ft = self.gait.foot(f, &body, yaw, 0.0);
        [ft.x, ft.y, ft.z]
    }

    /// `gait().land()`: depois de um salto, os pes plantam onde o corpo caiu.
    pub fn land(&mut self, pos: [f64; 3], yaw: f32, w: &mut dyn Terrain) {
        let body = Body { x: pos[0], y: pos[1], z: pos[2], yaw, tick: self.age };
        self.gait.land(&body, w);
    }

    /// Manda a passada ao cliente se mudou.
    pub fn publish(&mut self, host: &mut dyn ServerHost, id: u32, n: &Now) {
        let Some(key) = GAIT_KEY.get() else { return };
        let v = GSync {
            gait: self.gait.snapshot(self.age),
            struck_at: self.struck.at,
            struck_power: self.struck.power,
            lost: n.lost,
            flags: n.aggressive as i32 | if n.foe_near { 4 } else { 0 },
        };
        if self.last.as_ref().is_some_and(|l| l.same(&v)) {
            return;
        }
        if key.set(host, Holder::Entity(id), v.clone()).is_ok() {
            self.last = Some(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;
    impl Terrain for Flat {
        fn ground_at(&mut self, _: f64, _: f64, _: f64) -> f64 {
            0.0
        }
        fn ground_within(&mut self, _: f64, _: f64, _: f64) -> bool {
            true
        }
    }

    #[test]
    fn golpe_da_os_passos_do_roteiro() {
        let mut f = GiantFeet::new("knifehead").unwrap();
        let mut n = Now { pos: [0.0; 3], yaw: 0.0, grounded: true, health: 100.0, attack: 0, attack_t: 0.0, staggered: false, dead: false, aggressive: true, foe_near: false, lost: 0, flying: false };
        let mut downs = 0;
        for _ in 0..5 {
            f.footsteps(&n, &|_| Some(20), &mut Flat, &mut |_, _, _| downs += 1);
        }
        // SLASH (id 1, impacto 20): passo do pe esquerdo em 5 e do direito em 27
        n.attack = 1;
        for t in 0..60 {
            n.attack_t = t as f32;
            f.footsteps(&n, &|_| Some(20), &mut Flat, &mut |_, _, _| downs += 1);
        }
        assert!(downs >= 2, "pisadas {downs}");
    }

    #[test]
    fn pancada_forte_marca_o_tranco() {
        let mut f = GiantFeet::new("scunner").unwrap();
        let mut n = Now { pos: [0.0; 3], yaw: 0.0, grounded: true, health: 500.0, attack: 0, attack_t: 0.0, staggered: false, dead: false, aggressive: false, foe_near: false, lost: 0, flying: false };
        f.footsteps(&n, &|_| None, &mut Flat, &mut |_, _, _| {});
        n.health = 480.0;
        f.footsteps(&n, &|_| None, &mut Flat, &mut |_, _, _| {});
        assert_eq!(f.struck.at, 2);
        assert!(f.struck.power > 0.6);
    }
}
