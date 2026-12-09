//! Golpes dos Kaiju como no Rim original (`performAttack` de cada especie + os ajudantes do
//! `KaijuEntity`: `arcStrike`, `sphereStrike`, `rushAttack`, `shoot`, `groundSmash`, `hitTarget`,
//! `roar`, o EMP do Leatherback e o raio sonico da Slattern), no modo gigante (`*3xEntity`).
//!
//! Cada golpe acha os alvos pelas caixas do corpo (`hits`), acerta cada um uma vez por ataque
//! (`attackHits`) e entrega o dano com `attackDamage` (config x escala x `blow` 1,125 x furia).

use crate::attacks::Attack;
use crate::destruction;
use crate::fx;
use crate::giant::Aabb;
use crate::gterrain;
use crate::hits::{self, Target, World};
use crate::jserver::{self, HitKind, Incoming, Jaegers, Outcome};
use crate::projectile::{self, Proj};
use crate::rig::KaijuStats;
use crate::server;
use crate::stats;
use mod_api::{EntityRef, LevelRef, PermissionLevel, ServerHost};

/// Onda de choque que cresce pelo chao (`ShockwaveManager.Shockwave`, versao dos gigantes).
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    pub center: [f64; 3],
    pub max: f64,
    pub speed: f64,
    pub radius: f64,
    /// Dano ja com `attackDamage` (0 = so empurra).
    pub dmg: f32,
    pub knock: f64,
    pub launch: f64,
    /// So pega quem tem menos de 10,5 de altura (`bodyFall`, `roar`): os Jaegers gigantes nao.
    pub short_only: bool,
    pub hit: Vec<u32>,
    /// `GiantEffects.cracks`: os angulos das rachaduras que correm com a frente (so com `shatter`).
    pub cracks: Vec<f64>,
    /// As colunas ja rachadas.
    pub pressed: std::collections::HashSet<(i32, i32)>,
}

impl Wave {
    pub fn new(center: [f64; 3], max: f64, speed: f64, dmg: f32, knock: f64, launch: f64, short_only: bool) -> Self {
        Wave { center, max, speed, radius: 0.5, dmg, knock, launch, short_only, hit: Vec::new(), cracks: Vec::new(), pressed: Default::default() }
    }

    /// A frente da onda neste tick: quem esta no anel `[inner - speed - 1,5, radius + 0,5]`.
    pub fn band(&mut self) -> (f64, f64) {
        let inner = self.radius;
        self.radius = (self.radius + self.speed).min(self.max);
        (inner, self.radius)
    }

    pub fn done(&self) -> bool {
        self.radius >= self.max
    }

    /// Perda pela distancia (`1 - 0,6 x d / max`).
    pub fn falloff(&self, d: f64) -> f32 {
        (1.0 - 0.6 * (d.max(0.0) / self.max).min(1.0)) as f32
    }
}

/// O que um golpe precisa saber do Kaiju.
pub struct Ctx<'a> {
    pub world: World<'a>,
    pub jaegers: &'a Jaegers,
    pub level: LevelRef,
    pub me: EntityRef,
    pub name: &'a str,
    pub stats: &'a KaijuStats,
    pub pos: [f64; 3],
    pub yaw: f32,
    pub enraged: bool,
    pub attack: &'static Attack,
    /// `attackHits`: quem ja apanhou neste ataque.
    pub hits: &'a mut Vec<u32>,
    pub waves: &'a mut Vec<Wave>,
    /// Mira guardada (`beamAim` da Slattern).
    pub aim: &'a mut Option<[f64; 3]>,
    /// O alvo: entidade, posicao, altura.
    pub target: Option<(EntityRef, [f64; 3], f64)>,
    pub rng: &'a mut u32,
    /// Andou neste tick (`getDeltaMovement().horizontalDistanceSqr() > 0,02`).
    pub moving: bool,
    pub out: Out,
}

/// O que o golpe deixou para o resto do tick.
#[derive(Default)]
pub struct Out {
    /// Um Jaeger aparou: de onde (o Kaiju cambaleia para longe dele).
    pub parried: Option<[f64; 3]>,
    /// Jaegers que levaram o golpe (para os agarroes).
    pub landed: Vec<u32>,
    /// A investida bateu num Jaeger: pula para o fim da corrida (`attackTicks = runEnd`).
    pub run_end: Option<i32>,
    /// O Kaiju se feriu na lamina do Jaeger (`giant.wound(share)`, ou `finish` abaixo de 20%).
    pub wounded: Option<f32>,
}

impl Ctx<'_> {
    pub(crate) fn id(&self) -> u32 {
        self.me.id()
    }

    pub fn size(&self) -> f64 {
        stats::kaiju_k(self.name) as f64
    }

    pub fn pace(&self) -> f64 {
        self.size().sqrt()
    }

    pub(crate) fn w(&self) -> f64 {
        self.stats.width as f64
    }

    pub(crate) fn h(&self) -> f64 {
        self.stats.height as f64
    }

    pub(crate) fn rand(&mut self) -> f64 {
        *self.rng ^= *self.rng << 13;
        *self.rng ^= *self.rng >> 17;
        *self.rng ^= *self.rng << 5;
        (*self.rng % 1_000_000) as f64 / 1_000_000.0
    }

    /// Normal aproximada (soma de uniformes), como o `nextGaussian`.
    fn gauss(&mut self) -> f64 {
        (0..6).map(|_| self.rand()).sum::<f64>() - 3.0
    }

    /// `modelPoint`: ponto do modelo (pixels) no mundo, com a escala do gigante.
    pub fn model_point(&self, mx: f64, my: f64, mz: f64) -> [f64; 3] {
        model_to_world(self.pos, self.yaw, self.stats.model_scale, mx, my, mz)
    }

    /// `mouthPosition` (com as trocas do Knifehead e da Slattern gigantes).
    pub fn mouth(&self) -> [f64; 3] {
        let (x, y, z) = mouth_model(self.name, self.attack.id);
        self.model_point(x, y, z)
    }

    pub(crate) fn forward(&self) -> [f64; 3] {
        forward(self.yaw)
    }

    /// `attackDamage` do gigante.
    fn damage(&self, base: f32) -> f32 {
        server::attack_damage(self.name, base, self.enraged)
    }

    pub(crate) fn kind(&self) -> HitKind {
        server::hit_kind(self.attack)
    }

    pub(crate) fn gather(&mut self, host: &mut dyn ServerHost, center: [f64; 3], range: f64) -> Vec<Target> {
        let me = self.id();
        hits::gather(host, &self.world, self.level, &[me], center, range).into_iter().filter(|t| !t.is_kaiju()).collect()
    }

    /// `hitTarget`: dano, empurrao (x pace) e o estalo do impacto. Devolve se entrou.
    pub fn hit_target(&mut self, host: &mut dyn ServerHost, t: &Target, base: f32, from: [f64; 3], knock: f64, up: f64, kind: HitKind) -> bool {
        let dmg = self.damage(base);
        self.deliver(host, t, dmg, from, knock * self.pace(), up * self.pace(), kind)
    }

    /// Entrega um dano ja pronto (sem `attackDamage` de novo) e empurra.
    pub fn deliver(&mut self, host: &mut dyn ServerHost, t: &Target, dmg: f32, from: [f64; 3], knock: f64, up: f64, kind: HitKind) -> bool {
        let me = self.me;
        let metal = matches!(t.who, hits::Who::Jaeger(_));
        let hurt = if metal {
            let inc = Incoming { dmg, kind, from, kaiju: me.id() };
            let out = jserver::hit_jaeger(self.jaegers, host, t.ent, &inc);
            if out.stuns() {
                self.out.parried = Some(t.pos);
            }
            let landed = matches!(out, Outcome::Hit | Outcome::Blocked);
            if landed {
                self.out.landed.push(t.id());
                jserver::shove(self.jaegers, t.id(), t.pos, from, knock, up);
            }
            landed
        } else {
            let dtype = match kind {
                HitKind::Acid => "rim:kaiju_acid",
                HitKind::Roar => "rim:kaiju_roar",
                _ => "rim:kaiju_melee",
            };
            let ok = t.ent.hurt(host, dtype, dmg, Some(me), Some(me)).unwrap_or(false);
            if ok {
                knock_entity(host, t.ent, t.pos, from, knock, up);
            }
            ok
        };
        if hurt {
            let at = [t.pos[0], t.pos[1] + t.h * 0.6, t.pos[2]];
            let size = (if metal { 2.0 } else { 1.0 }) * self.size() as f32;
            fx::show(host, me, &fx::sparks_cmds(at, size * 0.5));
            let ev = if metal { fx::ev::JAEGER_IMPACT } else { fx::ev::KAIJU_BITE };
            fx::play(host, me, ev, at, 5.0, 0.8);
        }
        hurt
    }

    /// `arcStrike`: leque a partir do centro do Kaiju, com o alcance extra do gigante.
    pub fn arc(&mut self, host: &mut dyn ServerHost, yaw_off: f32, reach: f64, half: f32, base: f32, knock: f64, up: f64, min_f: f64, max_f: f64) -> bool {
        let origin = self.pos;
        let range = self.w() * 0.5 + reach * self.size() + strike_extra(self.name);
        let (lo, hi) = (self.pos[1] + self.h() * min_f - 1.0, self.pos[1] + self.h() * max_f + 1.0);
        let yaw = self.yaw + yaw_off;
        let kind = self.kind();
        let mut landed = false;
        for t in self.gather(host, origin, range) {
            if !t.in_arc(origin, yaw, range, half, lo, hi) || self.hits.contains(&t.id()) {
                continue;
            }
            self.hits.push(t.id());
            landed |= self.hit_target(host, &t, base, origin, knock, up, kind);
        }
        landed
    }

    /// `sphereStrike`: esfera de raio `radius x size`.
    pub fn sphere(&mut self, host: &mut dyn ServerHost, center: [f64; 3], radius: f64, base: f32, knock: f64, up: f64) -> bool {
        let r = radius * self.size();
        let kind = self.kind();
        let from = self.pos;
        let mut landed = false;
        for t in self.gather(host, center, r) {
            if !t.in_sphere(center, r) || self.hits.contains(&t.id()) {
                continue;
            }
            self.hits.push(t.id());
            landed |= self.hit_target(host, &t, base, from, knock, up, kind);
        }
        landed
    }

    /// A caixa da frente na investida (`getBoundingBox().move(fwd x ahead).inflate(side, -0,5, side)`).
    fn front_box(&self, ahead: f64, side: f64) -> Aabb {
        let f = self.forward();
        let hw = self.w() * 0.5;
        let (cx, cz) = (self.pos[0] + f[0] * ahead, self.pos[2] + f[2] * ahead);
        Aabb::new([cx - hw - side, self.pos[1] + 0.5, cz - hw - side], [cx + hw + side, self.pos[1] + self.h() - 0.5, cz + hw + side])
    }

    /// `rushAttack` (e o `charge` do Knifehead): na corrida, quem a caixa da frente pega apanha;
    /// pegou um Jaeger, a corrida acaba.
    pub fn rush(&mut self, host: &mut dyn ServerHost, t: i32, run_end: i32, ahead: f64, side: f64, base: f32, knock: f64) {
        if t == 2 {
            fx::play(host, self.me, fx::ev::KAIJU_CHARGE, self.pos, 9.0, 0.8);
        }
        if t < self.attack.impact || t >= run_end {
            return;
        }
        let area = self.front_box(ahead, side);
        let c = [(area.min[0] + area.max[0]) * 0.5, self.pos[1], (area.min[2] + area.max[2]) * 0.5];
        let range = self.w() + ahead + side;
        let from = self.pos;
        let mut hit_jaeger = false;
        for tg in self.gather(host, c, range) {
            if !tg.touches(&area) || self.hits.contains(&tg.id()) {
                continue;
            }
            self.hits.push(tg.id());
            if self.hit_target(host, &tg, base, from, knock, 0.5, HitKind::Heavy) {
                hit_jaeger |= matches!(tg.who, hits::Who::Jaeger(_));
            }
        }
        if hit_jaeger {
            fx::play(host, self.me, fx::ev::EXPLOSION, self.pos, 6.0, 0.6);
            self.out.run_end = Some(run_end);
        }
    }

    /// `shoot`: projetil de verdade (`KaijuProjectileEntity`) com o dano do Kaiju.
    pub fn shoot(&mut self, host: &mut dyn ServerHost, kind: u8, base: f32, from: [f64; 3], to: [f64; 3], speed: f32) {
        let p = Proj {
            kind,
            scale: 1.0,
            damage: self.damage(base),
            source: self.id(),
            owner: self.id(),
            vel: projectile::launch_at(kind, from, to, speed),
            ..Proj::default()
        };
        projectile::spawn(host, self.level, from, p);
    }

    /// `groundSmash`: onda de choque (dano x perda, empurrao 2, lancamento 0,9) e o estrondo.
    /// No chao: a onda quebra (`shatter`) e racha (6 rachaduras), cratera de forca 3 com terreno
    /// (`crater`) e o chao chamuscado em 60% do raio.
    pub fn ground_smash(&mut self, host: &mut dyn ServerHost, center: [f64; 3], radius: f64, base: f32, crater: f64) {
        let dmg = self.damage(base);
        let mut w = Wave::new(center, radius, 1.5, dmg, 2.0, 0.9, false);
        self.shatter_wave(host, &mut w);
        self.waves.push(w);
        let me = Some(self.me);
        destruction::destroy_sphere(host, self.level, center, crater, 3, true, 0.5, me, true);
        destruction::scorch_ground(host, self.level, center, radius * 0.6);
        fx::show(host, self.me, &fx::slam_cmds([center[0], center[1] + 0.5, center[2]], (radius * 0.3) as f32, "stone"));
        fx::play(host, self.me, fx::ev::JAEGER_SLAM, center, 10.0, 0.55);
        fx::play(host, self.me, fx::ev::EXPLOSION, center, 8.0, 0.5);
    }

    /// `GiantEffects.bodyFall`: o corpo cai, onda sem dano que derruba os pequenos.
    pub fn body_fall(&mut self, host: &mut dyn ServerHost, center: [f64; 3], length: f64) {
        let mut w = Wave::new(center, (length * 0.35).min(36.0), 2.6, 0.0, 1.6, 0.8, true);
        self.shatter_wave(host, &mut w);
        self.waves.push(w);
    }

    /// `ShockwaveManager.spawn(..., shatter = true)` de um gigante: escombros, o que e fragil ate 80%
    /// do raio, o que e pesado ate 50%, e as 6 rachaduras.
    fn shatter_wave(&mut self, host: &mut dyn ServerHost, w: &mut Wave) {
        destruction::shockwave(host, self.level, w.center, w.max, true, Some(self.me), true);
        let mut r = || self.rand();
        w.cracks = gterrain::cracks(&mut r, 6);
    }

    /// `getCategory().destructionPower`: I = 1, II e III = 2, IV e V = 3.
    pub fn power(&self) -> u8 {
        category_power(self.stats.category)
    }

    /// `destroySphere` com o Kaiju como fonte.
    pub fn wreck(&self, host: &mut dyn ServerHost, at: [f64; 3], radius: f64, power: u8, terrain: bool, debris: f32) {
        destruction::destroy_sphere(host, self.level, at, radius, power, terrain, debris, Some(self.me), true);
    }

    /// `roar` (+ `GiantEffects.roar`): urro, onda que empurra os pequenos, lentidao e fraqueza nos
    /// jogadores a pe ate 36 x size, tremor no piloto.
    pub fn roar(&mut self, host: &mut dyn ServerHost) {
        let mouth = self.mouth();
        fx::play(host, self.me, fx::ev::KAIJU_ROAR, mouth, 14.0, 0.85);
        fx::show(host, self.me, &fx::sonic_boom_cmds(mouth, self.size() as f32));
        // `DestructionManager.shatter`: vidro e gelo ate (14 + 2 x categoria) x size.
        let cat = category_power_level(self.stats.category);
        destruction::shatter(host, self.level, mouth, (14.0 + 2.0 * cat) * self.size(), Some(self.me));
        let under = [mouth[0], self.pos[1], mouth[2]];
        self.waves.push(Wave::new(under, 36.0, 3.0, 0.0, 1.1, 0.35, true));
        gterrain::roar(host, self.level, self.me, under);
        let reach = 36.0 * self.size() + self.w() * 0.5;
        let pos = self.pos;
        for t in self.gather(host, pos, reach) {
            match t.who {
                hits::Who::Player => {
                    t.ent.run_command(host, "effect give @s[gamemode=!creative] minecraft:slowness 4 1 true", PermissionLevel::Gamemasters, true);
                    t.ent.run_command(host, "effect give @s[gamemode=!creative] minecraft:weakness 6 0 true", PermissionLevel::Gamemasters, true);
                }
                hits::Who::Jaeger(_) => {
                    let inc = Incoming { dmg: 0.0, kind: HitKind::Roar, from: pos, kaiju: self.id() };
                    jserver::hit_jaeger(self.jaegers, host, t.ent, &inc);
                }
                _ => {}
            }
        }
    }
}

/// `KaijuCategory.destructionPower`.
pub fn category_power(cat: &str) -> u8 {
    match cat {
        "I" => 1,
        "II" | "III" => 2,
        _ => 3,
    }
}

/// `KaijuCategory.level` (1 a 5).
pub fn category_power_level(cat: &str) -> f64 {
    match cat {
        "I" => 1.0,
        "II" => 2.0,
        "III" => 3.0,
        "IV" => 4.0,
        _ => 5.0,
    }
}

/// `RimMath.forward`.
pub fn forward(yaw: f32) -> [f64; 3] {
    let r = (yaw as f64).to_radians();
    [-r.sin(), 0.0, r.cos()]
}

/// `RimMath.modelToWorld`.
pub fn model_to_world(base: [f64; 3], yaw: f32, scale: f32, mx: f64, my: f64, mz: f64) -> [f64; 3] {
    let k = scale as f64 / 16.0;
    let r = (yaw as f64).to_radians();
    let (f, rt) = ([-r.sin(), r.cos()], [-r.cos(), -r.sin()]);
    let side = -mx * k;
    let up = (24.0 - my) * k;
    let fwd = -mz * k;
    [base[0] + rt[0] * side + f[0] * fwd, base[1] + up, base[2] + rt[1] * side + f[1] * fwd]
}

/// `mouthModelPoint` de cada especie (o Knifehead gigante muda no urro e na mordida; a Slattern
/// gigante levanta a boca no urro, no chamado e ao avistar).
pub fn mouth_model(name: &str, attack: i32) -> (f64, f64, f64) {
    match name {
        "karloff" => (0.0, -16.0, -22.0),
        "spineback" => (0.0, -15.0, -23.0),
        "leatherback" => (0.0, -4.0, -26.0),
        "otachi" => (0.0, -3.0, -34.0),
        "raiju" => (0.0, 6.0, -36.0),
        "scunner" => (0.0, -18.0, -19.0),
        "knifehead" => match attack {
            6 => (0.0, -50.0, -17.0),
            2 => (0.0, -12.0, -52.0),
            _ => (0.0, -19.0, -40.0),
        },
        "slattern" => match attack {
            5 => (0.0, -24.0, -42.0),
            _ => (0.0, -2.0, -48.0),
        },
        _ => (0.0, 0.0, -20.0),
    }
}

/// `Spec.reach(strike, ...)`: alcance extra dos golpes de cada gigante.
pub fn strike_extra(name: &str) -> f64 {
    match name {
        "knifehead" => 27.0,
        "slattern" => 30.0,
        "karloff" | "spineback" => 16.0,
        _ => 18.0,
    }
}

/// Corrida das investidas (`rushAttack(..., runEnd, speedMult, ...)` e o `charge` do Knifehead).
pub fn rush_run(name: &str, attack: &str) -> Option<(i32, f64)> {
    Some(match (name, attack) {
        ("karloff", "ram") => (48, 2.4),
        ("spineback", "roll") => (50, 2.7),
        ("leatherback", "charge") => (54, 2.5),
        ("raiju", "lunge") => (36, 3.4),
        ("scunner", "horn_ram") => (54, 2.7),
        ("knifehead", "charge") => (62, 2.6),
        _ => return None,
    })
}

/// `GiantEffects.bodyFall` fora de um Kaiju (o Jaeger que cai do alto): a mesma onda sem dano
/// (raio `min(36, comprimento x 0,35)`), aplicada de uma vez nos pequenos (menos de 10,5 de altura).
pub fn body_fall_at(host: &mut dyn ServerHost, world: &World, level: LevelRef, me: EntityRef, at: [f64; 3], length: f64) {
    let w = Wave::new(at, (length * 0.35).min(36.0), 2.6, 0.0, 1.6, 0.8, true);
    fx::show(host, me, &fx::dust_cmds([at[0], at[1] + 0.3, at[2]], (w.max * 0.15) as f32, "stone"));
    for tg in hits::gather(host, world, level, &[me.id()], at, w.max + 1.0) {
        if tg.is_kaiju() || tg.h >= 10.5 || tg.pos[1] + tg.h < at[1] - 9.0 || tg.pos[1] > at[1] + 12.0 {
            continue;
        }
        let d = ((tg.pos[0] - at[0]).powi(2) + (tg.pos[2] - at[2]).powi(2)).sqrt() - tg.w * 0.5;
        if d > w.max + 0.5 {
            continue;
        }
        let fall = w.falloff(d) as f64;
        knock_entity(host, tg.ent, tg.pos, at, w.knock * fall, w.launch * fall);
    }
}

/// `CombatUtil.knock` num ser comum (sem resistencia): empurra e levanta.
fn knock_entity(host: &mut dyn ServerHost, e: EntityRef, pos: [f64; 3], from: [f64; 3], strength: f64, up: f64) {
    let (dx, dz) = (pos[0] - from[0], pos[2] - from[2]);
    let l = (dx * dx + dz * dz).sqrt();
    let dir = if l < 0.01 { [0.0, 0.0] } else { [dx / l, dz / l] };
    let _ = e.push(host, [dir[0] * strength, up, dir[1] * strength]);
}

/// Um tick do ataque (`performAttack(attack, t, ...)`), so nos ticks em que o relogio anda.
pub fn perform(c: &mut Ctx, host: &mut dyn ServerHost, t: i32) {
    let a = c.attack;
    let imp = a.impact;
    let side = a.side as f64;
    match (c.name, a.name) {
        (_, "roar") => {
            if t == imp {
                c.roar(host);
            }
        }
        // ---- Karloff -------------------------------------------------------------------------
        ("karloff", "bite") => {
            if t == imp {
                let m = c.mouth();
                fx::play(host, c.me, fx::ev::KAIJU_BITE, m, 4.0, 1.2);
                c.sphere(host, m, 2.6, 19.0, 0.5, 0.1);
                c.wreck(host, m, 1.8, 2, false, 0.1);
            }
        }
        ("karloff", "ram") => c.rush(host, t, 48, 2.0, 0.8, 20.0, 1.6),
        ("karloff", "tail") => {
            if t == imp - 3 {
                fx::play(host, c.me, fx::ev::KAIJU_SWIPE, c.pos, 4.0, 1.0);
            }
            if t == imp {
                c.arc(host, 180.0, 7.0, 100.0, 14.0, 1.6, 0.3, 0.0, 0.6);
                let p = c.model_point(0.0, 20.0, 36.0);
                c.wreck(host, p, 3.0, 2, false, 0.2);
                // `Karloff3x`: a cauda varre o arco de tras.
                gterrain::tail_sweep(host, c.level, c.me, c.pos, c.yaw, c.power());
            }
        }
        ("karloff", "claw" | "claw_left") => {
            if t == imp - 4 {
                fx::play(host, c.me, fx::ev::KAIJU_SWIPE, c.pos, 4.0, 1.1);
            }
            if t == imp {
                c.arc(host, 0.0, 5.0, 55.0, 17.0, 1.2, 0.2, 0.0, 0.8);
                gterrain::rake(host, c.level, c.pos, c.yaw, side as f32);
            }
        }
        // ---- Spineback ---------------------------------------------------------------------------
        ("spineback", "slash" | "slash_left") => {
            if t == imp {
                c.arc(host, 0.0, 6.0, 60.0, 24.0, 1.4, 0.25, 0.0, 0.85);
                let p = c.model_point(0.0, 0.0, -24.0);
                c.wreck(host, p, 3.0, c.power(), false, 0.2);
                gterrain::rake(host, c.level, c.pos, c.yaw, side as f32);
            }
        }
        ("spineback", "spines") => {
            // 5 rajadas (impacto, +2 ... +8), 5 espinhos em leque de 9 graus cada.
            if let Some((_, tp, th)) = c.target {
                if t >= imp && t < imp + 9 && (t - imp) % 2 == 0 {
                    let origin = c.model_point(0.0, -23.0, 3.0);
                    let aim = [tp[0], tp[1] + th * 0.6, tp[2]];
                    let base = hits::yaw_towards(origin, aim);
                    let dist = ((aim[0] - origin[0]).powi(2) + (aim[1] - origin[1]).powi(2) + (aim[2] - origin[2]).powi(2)).sqrt();
                    for i in -2..=2 {
                        let jitter = (c.rand() as f32 - 0.5) * 4.0;
                        let d = forward(base + i as f32 * 9.0 + jitter);
                        let to = [origin[0] + d[0] * dist, aim[1], origin[2] + d[2] * dist];
                        c.shoot(host, projectile::SPINE, 9.0, origin, to, 2.2);
                    }
                    fx::play(host, c.me, fx::ev::KAIJU_SPIT, origin, 10.0, 1.3);
                }
            }
            // `Spineback3x`: no impacto, Jaegers gigantes no cone de 25 graus ficam com espinhos.
            if t == imp {
                let reach = a.max_range as f64 * c.size() + c.w();
                let pos = c.pos;
                for tg in c.gather(host, pos, reach) {
                    if let hits::Who::Jaeger(_) = tg.who {
                        let off = hits::yaw_delta(hits::yaw_towards(pos, tg.pos), c.yaw);
                        let d = ((tg.pos[0] - pos[0]).powi(2) + (tg.pos[1] - pos[1]).powi(2) + (tg.pos[2] - pos[2]).powi(2)).sqrt();
                        if off < 25.0 && d < reach {
                            jserver::stick_quills(c.jaegers, tg.id(), 4);
                        }
                    }
                }
            }
        }
        ("spineback", "roll") => {
            c.rush(host, t, 50, 2.0, 0.8, 22.0, 1.8);
            // O corpo enrolado esmaga o que atravessa (esfera de 0,6 x largura, forca 2).
            if t >= imp && t < 50 {
                let p = [c.pos[0], c.pos[1] + c.h() * 0.4, c.pos[2]];
                c.wreck(host, p, c.w() * 0.6, 2, false, 0.2);
            }
        }
        ("spineback", "bite") => {
            if t == imp {
                let m = c.mouth();
                c.sphere(host, m, 3.0, 29.0, 0.5, 0.1);
            }
        }
        // ---- Leatherback -------------------------------------------------------------------------
        ("leatherback", "swipe" | "swipe_left") => {
            if t == imp {
                c.arc(host, -20.0 * side as f32, 8.5, 65.0, 36.0, 2.0, 0.35, 0.0, 0.9);
                let p = c.model_point(-10.0 * side, 6.0, -30.0);
                c.wreck(host, p, 4.0, c.power(), false, 0.35);
                gterrain::rake(host, c.level, c.pos, c.yaw, side as f32);
            }
        }
        ("leatherback", "smash") => {
            if t == imp {
                let f = c.forward();
                let d = c.w() * 0.5 + 4.0;
                let center = [c.pos[0] + f[0] * d, c.pos[1], c.pos[2] + f[2] * d];
                c.sphere(host, [center[0], center[1] + 1.5, center[2]], 4.5, 48.0, 1.0, 1.2);
                c.ground_smash(host, center, 16.0, 26.0, 5.0);
                // O `bodyFall` do `Leatherback3x` (18 blocos a frente) fica no `giant_strike`.
            }
        }
        ("leatherback", "emp") => emp(c, host, t),
        ("leatherback", "charge") => c.rush(host, t, 54, 2.0, 0.8, 40.0, 2.4),
        // ---- Otachi ------------------------------------------------------------------------------
        ("otachi", "bite") => {
            if t == imp {
                let m = c.mouth();
                c.sphere(host, m, 3.4, 38.0, 0.6, 0.1);
                c.wreck(host, m, 2.5, c.power(), false, 0.2);
            }
        }
        ("otachi", "acid") => {
            if let Some((_, tp, th)) = c.target {
                let mouth = c.mouth();
                if t == imp || t == imp + 5 {
                    let mut aim = [tp[0], tp[1] + th * 0.5, tp[2]];
                    if t > imp {
                        aim[0] += c.gauss() * 4.0;
                        aim[2] += c.gauss() * 4.0;
                    }
                    c.shoot(host, projectile::ACID, if t == imp { 22.0 } else { 14.0 }, mouth, aim, 1.5);
                    fx::play(host, c.me, fx::ev::KAIJU_SPIT, mouth, 10.0, 1.0);
                }
                // `Otachi3x`: depois, um leque de 7 jatos varrendo de -22 a +22 graus.
                if t > imp && t <= imp + 14 && (t - imp) % 2 == 0 {
                    let n = (t - imp) / 2;
                    let sweep = (-22.0 + 44.0 * n as f64 / 6.0).to_radians();
                    let to = [tp[0] - mouth[0], tp[1] + th * 0.5 - mouth[1], tp[2] - mouth[2]];
                    // `Vec3.yRot`: gira em torno de y.
                    let (cs, sn) = (sweep.cos(), sweep.sin());
                    let r = [to[0] * cs + to[2] * sn, to[1], to[2] * cs - to[0] * sn];
                    let aim = [mouth[0] + r[0], mouth[1] + r[1], mouth[2] + r[2]];
                    let speed = 1.6 * c.pace() as f32;
                    c.shoot(host, projectile::ACID, 9.0, mouth, aim, speed);
                }
            }
        }
        ("otachi", "tail_claw") => {
            if t == imp {
                let f = c.forward();
                let d = c.w() * 0.5 + 9.0;
                let hit = [c.pos[0] + f[0] * d, c.pos[1] + c.h() * 0.55, c.pos[2] + f[2] * d];
                c.sphere(host, hit, 4.2, 36.0, 1.6, 0.3);
                c.wreck(host, hit, 3.4, c.power(), false, 0.3);
            }
        }
        // ("otachi", "dive"): no `giant_strike` (precisa do voo e da colisao).
        // ---- Raiju -------------------------------------------------------------------------------
        ("raiju", "bite") => {
            if t == imp {
                c.arc(host, 0.0, 7.0, 35.0, 34.0, 1.2, 0.2, 0.0, 0.8);
            }
        }
        ("raiju", "maul") => {
            if t >= imp && t <= imp + 24 && (t - imp) % 6 == 0 {
                c.hits.clear();
                let m = c.mouth();
                c.sphere(host, m, 4.5, if t == imp { 18.0 } else { 11.0 }, 0.25, 0.05);
            }
        }
        ("raiju", "lunge") => c.rush(host, t, 36, 2.0, 0.8, 34.0, 2.0),
        ("raiju", "tail") => {
            if t == imp {
                c.arc(host, 180.0, 11.0, 80.0, 31.0, 2.4, 0.4, 0.0, 0.7);
                let p = c.model_point(0.0, 14.0, 50.0);
                c.wreck(host, p, 4.0, c.power(), false, 0.3);
            }
        }
        // ---- Scunner -----------------------------------------------------------------------------
        ("scunner", "haymaker" | "haymaker_left") => {
            if t == imp {
                c.arc(host, -15.0 * side as f32, 9.5, 60.0, 41.0, 2.4, 0.45, 0.1, 0.9);
                let p = c.model_point(-18.0 * side, 6.0, -24.0);
                c.wreck(host, p, 4.0, c.power(), false, 0.35);
                gterrain::rake(host, c.level, c.pos, c.yaw, side as f32);
            }
        }
        ("scunner", "hammer") => {
            if t == imp {
                let f = c.forward();
                let d = c.w() * 0.5 + 4.0;
                let center = [c.pos[0] + f[0] * d, c.pos[1], c.pos[2] + f[2] * d];
                c.sphere(host, [center[0], center[1] + 1.5, center[2]], 5.0, 52.0, 1.0, 1.3);
                c.ground_smash(host, center, 18.0, 28.0, 5.5);
            }
        }
        ("scunner", "horn_ram") => c.rush(host, t, 54, 2.0, 0.8, 52.0, 3.2),
        // ---- Slattern ----------------------------------------------------------------------------
        ("slattern", "neck_strike") => {
            if t == imp {
                // `neckStrike`: esferas de 3,2 em linha descendo pelo pescoco.
                let f = c.forward();
                let start = [c.pos[0], c.pos[1] + c.h() * 0.65, c.pos[2]];
                let mut d = c.w() * 0.5;
                while d <= c.w() * 0.5 + 18.0 {
                    let p = [start[0] + f[0] * d, start[1] - d * 0.2, start[2] + f[2] * d];
                    c.sphere(host, p, 3.2, 48.0, 1.6, 0.3);
                    d += 2.5;
                }
                let d = c.w() * 0.5 + 14.0;
                let p = [start[0] + f[0] * d, start[1] - 3.0, start[2] + f[2] * d];
                c.wreck(host, p, 4.0, 3, false, 0.35);
            }
        }
        ("slattern", "tail_storm") => {
            if t >= imp && t <= imp + 10 && (t - imp) % 5 == 0 {
                c.hits.clear();
                // `Slattern3x.tailReach` = 6.
                c.arc(host, 0.0, 6.0, 180.0, 36.0, 2.6, 0.5, 0.0, 0.5);
                // `Slattern3x`: sem o `tailWreck` do pequeno, a cauda varre o arco de tras.
                if t == imp {
                    gterrain::tail_sweep(host, c.level, c.me, c.pos, c.yaw, c.power());
                }
            }
        }
        ("slattern", "stomp") => {
            if t == imp {
                // `Slattern3x.stompPoint`: 32 blocos a frente.
                let f = c.forward();
                let foot = [c.pos[0] + f[0] * 32.0, c.pos[1], c.pos[2] + f[2] * 32.0];
                c.ground_smash(host, foot, 24.0, 36.0, 7.0);
                c.wreck(host, foot, 8.0, 3, true, 0.6);
                c.body_fall(host, foot, 40.0);
            }
        }
        ("slattern", "mouth_beam") => sonic(c, host, t),
        // ---- Knifehead ---------------------------------------------------------------------------
        ("knifehead", "slash" | "slash_left") => {
            if t == imp {
                c.arc(host, 0.0, 7.0, 62.0, 34.0, 1.8, 0.35, 0.0, 0.85);
                let p = c.model_point(0.0, -2.0, -30.0);
                c.wreck(host, p, 3.6 * c.size(), c.power(), false, 0.3);
                gterrain::rake(host, c.level, c.pos, c.yaw, if side < 0.0 { -1.0 } else { 1.0 });
            }
        }
        ("knifehead", "bite") => {
            if t == imp {
                let m = c.mouth();
                c.sphere(host, m, 3.4, 40.0, 0.6, 0.15);
                c.wreck(host, m, 2.6 * c.size(), c.power(), false, 0.2);
            }
        }
        ("knifehead", "blade_stab") => {
            if t == imp {
                // `stab`: esferas de 2,4 ao longo da lamina, ate 14 x size a frente.
                let f = c.forward();
                let start = [c.pos[0], c.pos[1] + c.h() * 0.62, c.pos[2]];
                let reach = c.w() * 0.5 + 14.0 * c.size();
                let mut d = c.w() * 0.4;
                while d <= reach {
                    let p = [start[0] + f[0] * d, start[1], start[2] + f[2] * d];
                    c.sphere(host, p, 2.4, 48.0, 2.4, 0.2);
                    d += 2.0 * c.size();
                }
                let tip = [start[0] + f[0] * reach, start[1], start[2] + f[2] * reach];
                c.wreck(host, tip, 3.0 * c.size(), c.power() + 1, false, 0.35);
            }
        }
        ("knifehead", "charge") => {
            // `chargeReach` do gigante = 4,4 (x size), caixa alargada 0,8 x size.
            let s = c.size();
            c.rush(host, t, 62, 4.4 * s, 0.8 * s, 34.0, 2.2);
            // `Knifehead3x`: na freada (tick 62 em diante) os dois pes derrapam no chao.
            if t >= 62 && t % 2 == 0 && c.moving {
                for left in [true, false] {
                    // `KnifeheadEntity.footModelPoint`.
                    let p = c.model_point(if left { 7.0 } else { -7.0 }, 24.0, 2.0);
                    gterrain::skid(host, c.level, p);
                }
            }
        }
        ("knifehead", "tail_sweep") => {
            if t == imp {
                c.arc(host, 180.0, 10.5, 100.0, 28.0, 2.2, 0.45, 0.0, 0.5);
                let p = c.model_point(0.0, 6.0, 46.0);
                c.wreck(host, p, 4.5 * c.size(), c.power(), false, 0.35);
                gterrain::tail_sweep(host, c.level, c.me, c.pos, c.yaw, c.power());
            }
        }
        _ => {}
    }
}

/// `seize` dos ataques comuns no modo gigante. Devolve o Jaeger que ficou preso.
/// - Raiju (`LUNGE`): do impacto ao tick 36, o Jaeger alvo a menos de 14 + largura da boca; se ele
///   estiver com a lamina (golpe ou guarda), o Raiju se fere nela em vez de morder.
/// - Scunner (`RAM`): do impacto ao 54, a menos de largura/2 + 16 + largura do Jaeger; o corpo desaba.
/// - Otachi (`TAIL`): no impacto, Jaegers a 16 blocos da garra (26 a frente, 26 acima).
pub fn seize(c: &mut Ctx, host: &mut dyn ServerHost, t: i32) -> Option<u32> {
    const DONE: u32 = u32::MAX;
    let a = c.attack;
    if c.hits.contains(&DONE) {
        return None;
    }
    let target_jaeger = c.target.and_then(|(e, p, _)| jserver::stats_of(c.jaegers, e.id()).map(|s| (e, p, s)));
    match (c.name, a.name) {
        ("raiju", "lunge") if t >= a.impact && t <= 36 => {
            let (e, p, js) = target_jaeger?;
            let m = c.mouth();
            let d = ((p[0] - m[0]).powi(2) + (p[1] - m[1]).powi(2) + (p[2] - m[2]).powi(2)).sqrt();
            if d >= 14.0 + js.width as f64 {
                return None;
            }
            c.hits.push(DONE);
            c.out.run_end = Some(36);
            if jserver::on_the_blade(c.jaegers, e.id()) {
                c.out.wounded = Some(0.25);
                return None;
            }
            let pos = c.pos;
            let tg = c.gather(host, p, js.width as f64).into_iter().find(|t| t.id() == e.id())?;
            c.hit_target(host, &tg, 26.0, pos, 0.0, 0.0, HitKind::Held);
            Some(e.id())
        }
        ("scunner", "horn_ram") if t >= a.impact && t <= 54 => {
            let (e, p, js) = target_jaeger?;
            let d = ((p[0] - c.pos[0]).powi(2) + (p[1] - c.pos[1]).powi(2) + (p[2] - c.pos[2]).powi(2)).sqrt();
            if d >= c.w() * 0.5 + 16.0 + js.width as f64 {
                return None;
            }
            c.hits.push(DONE);
            c.out.run_end = Some(54);
            c.body_fall(host, p, 30.0);
            Some(e.id())
        }
        ("otachi", "tail_claw") if t == a.impact => {
            let f = c.forward();
            let claw = [c.pos[0] + f[0] * 26.0, c.pos[1] + 26.0, c.pos[2] + f[2] * 26.0];
            let found = c.gather(host, claw, 16.0).into_iter().find(|t| matches!(t.who, hits::Who::Jaeger(_)) && t.in_sphere(claw, 16.0));
            c.hits.push(DONE);
            found.map(|t| t.id())
        }
        _ => None,
    }
}

/// O EMP do Leatherback (`emp`): no impacto, todo Jaeger ate 144 blocos (gigante) apaga por 300
/// ticks; quem esta a pe ate 96 fica com nausea e lentidao.
fn emp(c: &mut Ctx, host: &mut dyn ServerHost, t: i32) {
    let a = c.attack;
    let organ = c.model_point(0.0, -21.0, -8.0);
    if t < a.impact {
        if t % (8 - t / 6).max(2) == 0 {
            let to = [c.pos[0] + c.gauss() * c.w() * 0.6, c.pos[1] + c.rand() * c.h(), c.pos[2] + c.gauss() * c.w() * 0.6];
            fx::show(host, c.me, &crate::cfx::make(0, |f| f.arc(organ, to, 0.8 + t as f32 / a.impact as f32)));
        }
        if t == 4 {
            let line = "title @a[distance=..96] actionbar {\"translate\":\"message.rim.emp_warning\",\"color\":\"aqua\"}";
            c.me.run_command(host, line, PermissionLevel::Gamemasters, true);
        }
        return;
    }
    if t != a.impact {
        return;
    }
    fx::show(host, c.me, &crate::cfx::make(0, |f| f.plasma(organ, 3.0, None)));
    fx::show(host, c.me, &crate::cfx::make(0, |f| f.other(crate::fxc::kind::EMP_WAVE, c.pos, (a.max_range as f64 * 144.0 / 48.0 / 16.0) as f32, [0.0; 3], 0)));
    fx::play(host, c.me, fx::ev::KAIJU_EMP, organ, 16.0, 1.0);
    for i in 0..14 {
        let ang = i as f64 * std::f64::consts::TAU / 14.0 + c.rand() * 0.3;
        let reach = 10.0 + c.rand() * 14.0;
        let to = [c.pos[0] + ang.cos() * reach, c.pos[1] + c.rand() * 3.0, c.pos[2] + ang.sin() * reach];
        fx::show(host, c.me, &crate::cfx::make(0, |f| f.arc(organ, to, 2.0)));
    }
    let pos = c.pos;
    let half = c.w() * 0.5;
    for tg in c.gather(host, pos, 144.0 + half) {
        let inside = |r: f64| (tg.pos[0] - pos[0]).abs() <= half + r && (tg.pos[2] - pos[2]).abs() <= half + r;
        match tg.who {
            hits::Who::Jaeger(_) if inside(144.0) => {
                let to = [tg.pos[0], tg.pos[1] + tg.h * 0.6, tg.pos[2]];
                fx::show(host, c.me, &crate::cfx::make(0, |f| f.arc(organ, to, 2.5)));
                let inc = Incoming { dmg: 300.0, kind: HitKind::Emp, from: pos, kaiju: c.id() };
                jserver::hit_jaeger(c.jaegers, host, tg.ent, &inc);
            }
            hits::Who::Player if inside(96.0) => {
                tg.ent.run_command(host, "effect give @s minecraft:nausea 6 0 true", PermissionLevel::Gamemasters, true);
                tg.ent.run_command(host, "effect give @s minecraft:slowness 4 1 true", PermissionLevel::Gamemasters, true);
            }
            _ => {}
        }
    }
}

/// O raio sonico da Slattern (`sonic`): mira no alvo durante o preparo; depois varre de -14 a +14
/// graus por 18 ticks, batendo a cada 3 (9 de dano) e derrubando a energia dos Jaegers (EMP 20).
fn sonic(c: &mut Ctx, host: &mut dyn ServerHost, t: i32) {
    let a = c.attack;
    let mouth = c.mouth();
    let s = c.size();
    if t < a.impact {
        if t % (7 - t / 5).max(2) == 0 {
            let to = [mouth[0] + c.gauss() * 6.0 * s, mouth[1] + c.rand() * 6.0 * s, mouth[2] + c.gauss() * 6.0 * s];
            fx::show(host, c.me, &crate::cfx::make(0, |f| f.arc(mouth, to, (0.8 * s) as f32)));
        }
        let f = c.forward();
        *c.aim = Some(match c.target {
            Some((_, tp, th)) => [tp[0], tp[1] + th * 0.6, tp[2]],
            None => [mouth[0] + f[0] * 56.0 * s, mouth[1] - 10.0 * s, mouth[2] + f[2] * 56.0 * s],
        });
        return;
    }
    if t > a.impact + 18 {
        return;
    }
    let k = (t - a.impact) as f64 / 18.0;
    let f = c.forward();
    let aim = c.aim.unwrap_or([mouth[0] + f[0] * 56.0 * s, mouth[1], mouth[2] + f[2] * 56.0 * s]);
    let line = [aim[0] - mouth[0], aim[1] - mouth[1], aim[2] - mouth[2]];
    let len = (line[0] * line[0] + line[1] * line[1] + line[2] * line[2]).sqrt().max(0.001);
    let rot = (-14.0 + 28.0 * k).to_radians();
    let (cs, sn) = (rot.cos(), rot.sin());
    let r = [line[0] * cs + line[2] * sn, line[1], line[2] * cs - line[0] * sn];
    let dir = [r[0] / len, r[1] / len, r[2] / len];
    let length = (56.0 * s).min(len + 6.0 * s);
    let end = [mouth[0] + dir[0] * length, mouth[1] + dir[1] * length, mouth[2] + dir[2] * length];
    fx::show(host, c.me, &crate::cfx::make(0, |f| f.beam(mouth, [end[0] - mouth[0], end[1] - mouth[1], end[2] - mouth[2]], (1.4 * s) as f32)));
    if (t - a.impact) % 3 != 0 {
        return;
    }
    fx::show(host, c.me, &crate::cfx::make(0, |f| f.plasma(end, (1.6 * s) as f32, None)));
    let dmg = c.damage(9.0);
    let mid = [(mouth[0] + end[0]) * 0.5, (mouth[1] + end[1]) * 0.5, (mouth[2] + end[2]) * 0.5];
    for tg in c.gather(host, mid, length * 0.5 + 3.0 * s) {
        let key = tg.id().wrapping_mul(31).wrapping_add(t as u32);
        if !tg.in_beam(mouth, end, 3.0 * s) || c.hits.contains(&key) {
            continue;
        }
        c.hits.push(key);
        let from = c.pos;
        c.deliver(host, &tg, dmg, from, 0.0, 0.0, HitKind::Ranged);
        if let hits::Who::Jaeger(_) = tg.who {
            let inc = Incoming { dmg: 20.0, kind: HitKind::Emp, from, kaiju: c.id() };
            jserver::hit_jaeger(c.jaegers, host, tg.ent, &inc);
        }
    }
}

/// Um tick das ondas de choque deste Kaiju (`ShockwaveManager.tick`).
pub fn tick_waves(c: &mut Ctx, host: &mut dyn ServerHost) {
    if c.waves.is_empty() {
        return;
    }
    let mut waves = std::mem::take(c.waves);
    for w in waves.iter_mut() {
        let (inner, radius) = w.band();
        fx::show(host, c.me, &fx::dust_cmds([w.center[0], w.center[1] + 0.3, w.center[2]], (radius * 0.15) as f32, "stone"));
        if !w.cracks.is_empty() {
            let (center, max) = (w.center, w.max);
            let cracks = std::mem::take(&mut w.cracks);
            gterrain::wave_front(host, c.level, center, inner, radius, max, &cracks, &mut w.pressed);
            w.cracks = cracks;
        }
        let reach = radius + 1.0 + 40.0;
        let me = c.id();
        let found = hits::gather(host, &c.world, c.level, &[me], w.center, reach);
        for tg in found {
            if tg.is_kaiju() || w.hit.contains(&tg.id()) {
                continue;
            }
            if w.short_only && tg.h >= 10.5 {
                continue;
            }
            // Faixa de 3 x 3 para baixo e 3 x 4 para cima (`tall` = 3 nos gigantes).
            if tg.pos[1] + tg.h < w.center[1] - 9.0 || tg.pos[1] > w.center[1] + 12.0 {
                continue;
            }
            let d = ((tg.pos[0] - w.center[0]).powi(2) + (tg.pos[2] - w.center[2]).powi(2)).sqrt() - tg.w * 0.5;
            if d > radius + 0.5 || d < inner - w.speed - 1.5 {
                continue;
            }
            w.hit.push(tg.id());
            let fall = w.falloff(d);
            let center = w.center;
            if w.dmg > 0.0 {
                c.deliver(host, &tg, w.dmg * fall, center, w.knock * fall as f64, w.launch * fall as f64, HitKind::Heavy);
            } else if let hits::Who::Jaeger(_) = tg.who {
                jserver::shove(c.jaegers, tg.id(), tg.pos, center, w.knock * fall as f64, w.launch * fall as f64);
            } else {
                knock_entity(host, tg.ent, tg.pos, center, w.knock * fall as f64, w.launch * fall as f64);
            }
        }
    }
    waves.retain(|w| !w.done());
    *c.waves = waves;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ponto_do_modelo_como_o_original() {
        // Olhando para o sul (yaw 0): frente = +z, direita = -x.
        let p = model_to_world([0.0; 3], 0.0, 16.0, 0.0, 24.0, -10.0);
        assert!((p[2] - 10.0).abs() < 1e-9 && p[0].abs() < 1e-9 && p[1].abs() < 1e-9);
        let side = model_to_world([0.0; 3], 0.0, 16.0, 4.0, 24.0, 0.0);
        assert!((side[0] - 4.0).abs() < 1e-9, "mx positivo vai para a esquerda do bicho");
        let up = model_to_world([0.0; 3], 0.0, 32.0, 0.0, 0.0, 0.0);
        assert!((up[1] - 48.0).abs() < 1e-9);
    }

    #[test]
    fn onda_cresce_e_perde_forca() {
        let mut w = Wave::new([0.0; 3], 16.0, 1.5, 30.0, 2.0, 0.9, false);
        let (inner, r) = w.band();
        assert_eq!((inner, r), (0.5, 2.0));
        assert!((w.falloff(0.0) - 1.0).abs() < 1e-6);
        assert!((w.falloff(16.0) - 0.4).abs() < 1e-6);
        let mut n = 1;
        while !w.done() {
            w.band();
            n += 1;
        }
        assert_eq!(n, 11, "16 blocos a 1,5 por tick");
    }

    #[test]
    fn corridas_e_alcances_do_original() {
        assert_eq!(rush_run("raiju", "lunge"), Some((36, 3.4)));
        assert_eq!(rush_run("knifehead", "charge"), Some((62, 2.6)));
        assert_eq!(rush_run("karloff", "bite"), None);
        assert_eq!(strike_extra("knifehead"), 27.0);
        assert_eq!(strike_extra("slattern"), 30.0);
        assert_eq!(mouth_model("knifehead", 2), (0.0, -12.0, -52.0));
    }
}
