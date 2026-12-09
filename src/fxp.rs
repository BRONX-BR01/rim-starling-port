//! As particulas do `ClientFx` original no cliente, com tamanho, duracao e cor por particula.
//!
//! O Java cria as particulas vanilla direto no `ParticleEngine` e depois chama `scale(k)`,
//! `setLifetime(n)` e `setColor(r, g, b)`. O comando `/particle` do Starling nao faz isso, entao
//! cada particula vanilla que o `ClientFx` usa vira um tipo proprio (`rim:fx_*`) com os sprites do
//! vanilla e o comportamento da classe vanilla (`FlameParticle`, `SmokeParticle`,
//! `CampfireSmokeParticle`, `PlayerCloudParticle`, `ExplodeParticle`, `GlowParticle`,
//! `EndRodParticle`, `FireworkParticles.SparkParticle`, `CritParticle`, `HugeExplosionParticle`,
//! `SonicBoomParticle`, `FlashParticle`, `LavaParticle`, `WaterDropParticle`, `DustParticle`,
//! `SquidInkParticle`, `TerrainParticle`, `FallingDustParticle`...), mais a escala, a duracao e a
//! cor que o original aplica. Os tipos ignoram o limite de 32 blocos da camera, como o
//! `createParticle` do original (efeitos de Jaeger e Kaiju sao vistos de longe).

use mod_api::{
    CustomParticle, ParticleBlend, ParticleExtractView, ParticleLevelView, ParticleProvider, ParticleQuad, ParticleSpawn,
    ParticleSpriteSet, ParticleTickView, ParticleType, ParticleView, QuadParticleRenderState,
};
use std::sync::OnceLock;

/// O que o `ClientFx` muda numa particula: `scale(k)`, `setLifetime(n)`, `setColor(r, g, b)`.
/// `aux` e o primeiro valor auxiliar do vanilla (o tamanho do `EXPLOSION`, a escala do `DUST`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub scale: f32,
    /// Duracao em ticks (0 = a do vanilla).
    pub life: i32,
    pub rgb: [f32; 3],
    pub tint: bool,
    pub aux: f32,
}

impl Default for Look {
    fn default() -> Self {
        Look { scale: 1.0, life: 0, rgb: [1.0; 3], tint: false, aux: 0.0 }
    }
}

impl Look {
    pub fn s(scale: f32) -> Look {
        Look { scale, ..Look::default() }
    }
    pub fn life(mut self, n: i32) -> Look {
        self.life = n;
        self
    }
    pub fn rgb(mut self, r: f32, g: f32, b: f32) -> Look {
        self.rgb = [r, g, b];
        self.tint = true;
        self
    }
    pub fn aux(mut self, a: f32) -> Look {
        self.aux = a;
        self
    }
}

/// As particulas vanilla que o `ClientFx` usa (e os torroes de chao e as lascas, que no original
/// sao `BlockParticleOption`/`ItemParticleOption` escalados).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Flame,
    SoulFlame,
    LargeSmoke,
    Cosy,
    Signal,
    Cloud,
    Sneeze,
    Poof,
    Spark,
    EndRod,
    Firework,
    Crit,
    SonicBoom,
    Glow,
    Soul,
    Splash,
    FallingWater,
    Dust,
    Ink,
    Bubble,
    BubblePop,
    /// Torrao de bloco (`TerrainParticle`) ou lasca de item (`BreakingItemParticle`).
    Clod,
    FallingDust,
    Flash,
    Explosion,
    Lava,
}

pub const ALL: [Kind; 26] = [
    Kind::Flame,
    Kind::SoulFlame,
    Kind::LargeSmoke,
    Kind::Cosy,
    Kind::Signal,
    Kind::Cloud,
    Kind::Sneeze,
    Kind::Poof,
    Kind::Spark,
    Kind::EndRod,
    Kind::Firework,
    Kind::Crit,
    Kind::SonicBoom,
    Kind::Glow,
    Kind::Soul,
    Kind::Splash,
    Kind::FallingWater,
    Kind::Dust,
    Kind::Ink,
    Kind::Bubble,
    Kind::BubblePop,
    Kind::Clod,
    Kind::FallingDust,
    Kind::Flash,
    Kind::Explosion,
    Kind::Lava,
];

impl Kind {
    /// Nome do tipo (`rim:fx_<nome>`) e do arquivo `assets/rim/particles/fx_<nome>.json`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Flame => "fx_flame",
            Kind::SoulFlame => "fx_soul_fire_flame",
            Kind::LargeSmoke => "fx_large_smoke",
            Kind::Cosy => "fx_campfire_cosy_smoke",
            Kind::Signal => "fx_campfire_signal_smoke",
            Kind::Cloud => "fx_cloud",
            Kind::Sneeze => "fx_sneeze",
            Kind::Poof => "fx_poof",
            Kind::Spark => "fx_electric_spark",
            Kind::EndRod => "fx_end_rod",
            Kind::Firework => "fx_firework",
            Kind::Crit => "fx_crit",
            Kind::SonicBoom => "fx_sonic_boom",
            Kind::Glow => "fx_glow",
            Kind::Soul => "fx_soul",
            Kind::Splash => "fx_splash",
            Kind::FallingWater => "fx_falling_water",
            Kind::Dust => "fx_dust",
            Kind::Ink => "fx_glow_squid_ink",
            Kind::Bubble => "fx_bubble",
            Kind::BubblePop => "fx_bubble_pop",
            Kind::Clod => "fx_clod",
            Kind::FallingDust => "fx_falling_dust",
            Kind::Flash => "fx_flash",
            Kind::Explosion => "fx_explosion",
            Kind::Lava => "fx_lava",
        }
    }

    /// Os sprites, na ordem dos JSON vanilla (`particles/*.json`).
    pub fn textures(self) -> Vec<String> {
        let seq = |name: &str, from: i32, to: i32| -> Vec<String> {
            let step = if to >= from { 1 } else { -1 };
            let mut v = Vec::new();
            let mut i = from;
            loop {
                v.push(format!("minecraft:{name}_{i}"));
                if i == to {
                    break;
                }
                i += step;
            }
            v
        };
        let one = |name: &str| vec![name.to_string()];
        match self {
            Kind::Flame => one("minecraft:flame"),
            Kind::SoulFlame => one("minecraft:soul_fire_flame"),
            Kind::LargeSmoke | Kind::Cloud | Kind::Sneeze | Kind::Poof | Kind::Dust | Kind::Ink | Kind::FallingDust => seq("generic", 7, 0),
            Kind::Cosy | Kind::Signal => seq("big_smoke", 0, 11),
            Kind::Spark | Kind::Glow => one("minecraft:glow"),
            Kind::EndRod => seq("glitter", 7, 0),
            Kind::Firework => seq("spark", 7, 0),
            Kind::Crit => one("minecraft:critical_hit"),
            Kind::SonicBoom => seq("sonic_boom", 0, 15),
            Kind::Soul => seq("soul", 0, 10),
            Kind::Splash => seq("splash", 0, 3),
            Kind::FallingWater => one("minecraft:drip_fall"),
            Kind::Bubble => one("minecraft:bubble"),
            Kind::BubblePop => seq("bubble_pop", 0, 4),
            Kind::Clod => (0..4).map(|i| format!("rim:clod_{i}")).collect(),
            Kind::Flash => one("minecraft:flash"),
            Kind::Explosion => seq("explosion", 0, 15),
            Kind::Lava => one("minecraft:lava"),
        }
    }

    /// O JSON do conjunto de sprites.
    pub fn sprite_json(self) -> String {
        let list: Vec<String> = self.textures().iter().map(|t| format!("\"{t}\"")).collect();
        format!("{{\"textures\":[{}]}}", list.join(","))
    }
}

static TYPES: OnceLock<Vec<ParticleType<Look>>> = OnceLock::new();

/// Registra os tipos (lado comum: o pacote e `side = "both"`).
pub fn register(r: &mut dyn mod_api::Registrar) {
    let mut v = Vec::with_capacity(ALL.len());
    for k in ALL {
        let ty = r.register_particle_type(
            k.name(),
            true,
            mod_api::ParticleMapCodec::new(|_, _| Ok(Look::default()), |_, _| Ok(mod_api::Compound::default())),
            mod_api::ParticleStreamCodec::mapped(
                |w: (f32, i32, [f32; 3], bool, f32), _| Ok(Look { scale: w.0, life: w.1, rgb: w.2, tint: w.3, aux: w.4 }),
                |l: &Look, _| Ok((l.scale, l.life, l.rgb, l.tint, l.aux)),
            ),
        );
        v.push(ty);
    }
    let _ = TYPES.set(v);
}

/// Cliente: liga cada tipo ao seu comportamento.
pub fn providers(event: &mut mod_api::RegisterParticleProvidersEvent<'_>) {
    let Some(types) = TYPES.get() else { return };
    for (i, k) in ALL.iter().enumerate() {
        let kind = *k;
        event.providers.register_sprite_set(types[i], move |sprites: ParticleSpriteSet| Prov { kind, frames: sprites.frame_count().max(1) });
    }
}

/// `ParticleEngine.createParticle` com o tipo proprio. `false` sem mundo ou sem registro.
pub fn spawn(host: &mut dyn mod_api::ClientHost, kind: Kind, at: [f64; 3], v: [f64; 3], look: Look) -> bool {
    let Some(types) = TYPES.get() else { return false };
    if !at.iter().chain(v.iter()).all(|x| x.is_finite()) {
        return false;
    }
    host.add_particle(&types[kind as usize].options(look), at, v)
}

// ---- comportamento ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Curve {
    Flat,
    /// `FlameParticle.getQuadSize`: `size x (1 - t^2 / 2)`.
    Flame,
    /// `quadSize x clamp(t x 32, 0, 1)` (fumaca, nuvem, poeira, crit).
    GrowIn,
    /// `LavaParticle.getQuadSize`: `size x (1 - t^2)`.
    Lava,
    /// `FlashParticle`: `7,1 x sin((idade - 1) x pi/4)`.
    Flash,
}

#[derive(Clone, Copy, PartialEq)]
enum Light {
    World,
    /// `getLightColor` da chama e do brilho: a luz de bloco sobe com a idade.
    Age,
    Full,
}

#[derive(Clone, Copy, PartialEq)]
enum Tick {
    /// `Particle.tick`.
    Base,
    /// `Particle.tick` + `setSpriteFromAge`.
    Animated,
    /// `CampfireSmokeParticle.tick`: deriva, sem atrito, some nos 60 ticks finais.
    Campfire,
    /// `SimpleAnimatedParticle.tick`: sprite pela idade, alfa cai na segunda metade, cor vai a `fade`.
    Fading,
    /// `CritParticle.tick`: esverdeia e azula menos a cada tick.
    Crit,
    /// `HugeExplosionParticle`/`SonicBoomParticle`/`FlashParticle`: parados.
    Still,
    /// `WaterDropParticle`/`DripParticle`: some ao bater no chao.
    Drop,
    /// `FallingDustParticle`: gira e cai devagar.
    FallingDust,
    /// `BubbleParticle`: sobe e para.
    Bubble,
}

struct Prov {
    kind: Kind,
    frames: usize,
}

struct Live {
    curve: Curve,
    light: Light,
    layer: ParticleBlend,
    tick: Tick,
    uv: [f32; 4],
    fade: Option<[f32; 3]>,
    roll_speed: f32,
    seed: u64,
}

impl Live {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        ((self.seed >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// O construtor de `Particle(level, x, y, z, xa, ya, za)`: velocidade aleatoria somada.
fn base_moving(r: &mut dyn mod_api::RandomSource, v: [f64; 3]) -> [f64; 3] {
    let mut d = [
        v[0] + (r.next_double() * 2.0 - 1.0) * 0.4,
        v[1] + (r.next_double() * 2.0 - 1.0) * 0.4,
        v[2] + (r.next_double() * 2.0 - 1.0) * 0.4,
    ];
    let f = (r.next_double() + r.next_double() + 1.0) * 0.15;
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
    d = [d[0] / l * f * 0.4, d[1] / l * f * 0.4 + 0.1, d[2] / l * f * 0.4];
    d
}

impl ParticleProvider<Look> for Prov {
    fn create_particle(&self, spawn: &mut ParticleSpawn<'_, Look>, p: &mut dyn ParticleTickView) -> Option<Box<dyn CustomParticle>> {
        let o = *spawn.options;
        let v = spawn.velocity;
        let r = &mut *spawn.random;
        let frames = self.frames;
        let mut live = Live {
            curve: Curve::Flat,
            light: Light::World,
            layer: ParticleBlend::Opaque,
            tick: Tick::Base,
            uv: [0.0, 0.0, 1.0, 1.0],
            fade: None,
            roll_speed: 0.0,
            seed: (r.next_long() as u64) | 1,
        };
        // `Particle(...)`: tamanho 0,1 a 0,2, gravidade 0, atrito 0,98, fisica.
        let mut size = 0.1 * (r.next_float() * 0.5 + 0.5) * 2.0;
        let mut life = (4.0 / (r.next_float() * 0.9 + 0.1)) as i32;
        let mut gravity = 0.0f32;
        let mut friction = 0.98f32;
        let mut physics = true;
        let mut rgba = [1.0f32; 4];
        let mut vel = v;
        let mut sprite: Option<usize> = None;
        let gray = |c: f32| [c, c, c, 1.0];
        match self.kind {
            Kind::Flame | Kind::SoulFlame => {
                // `RisingParticle` + `FlameParticle`: move sem colidir, apaga encolhendo, brilha.
                friction = 0.96;
                life = (8.0 / (r.next_double() * 0.8 + 0.2)) as i32 + 4;
                physics = false;
                live.curve = Curve::Flame;
                live.light = Light::Age;
            }
            Kind::Soul => {
                friction = 0.96;
                life = (8.0 / (r.next_double() * 0.8 + 0.2)) as i32 + 4;
                size *= 1.5;
                live.tick = Tick::Animated;
                live.layer = ParticleBlend::Translucent;
                sprite = Some(0);
            }
            Kind::LargeSmoke => {
                // `LargeSmokeParticle` (`BaseAshSmokeParticle`, multiplicador 2,5): sobe, cinza.
                friction = 0.96;
                gravity = -0.1;
                let c = r.next_float() * 0.3;
                rgba = gray(c);
                size *= 0.75 * 2.5;
                life = ((8.0 / (r.next_float() * 0.8 + 0.2)) * 2.5).max(1.0) as i32;
                live.curve = Curve::GrowIn;
                live.tick = Tick::Animated;
                sprite = Some(0);
            }
            Kind::Cosy | Kind::Signal => {
                // `CampfireSmokeParticle`.
                size *= 3.0;
                gravity = 3.0e-6;
                friction = 1.0;
                life = r.next_int_bound(50) + if self.kind == Kind::Cosy { 80 } else { 280 };
                rgba[3] = if self.kind == Kind::Cosy { 0.9 } else { 0.95 };
                live.tick = Tick::Campfire;
                live.layer = ParticleBlend::Translucent;
                sprite = Some(r.next_int_bound(frames as i32) as usize);
            }
            Kind::Cloud | Kind::Sneeze => {
                // `PlayerCloudParticle`.
                friction = 0.96;
                let c = 1.0 - r.next_float() * 0.3;
                rgba = gray(c);
                size *= 1.875;
                life = ((8.0 / (r.next_float() * 0.8 + 0.3)) * 2.5).max(1.0) as i32;
                physics = false;
                if self.kind == Kind::Sneeze {
                    rgba = [0.22, 1.0, 0.53, 0.4];
                }
                live.curve = Curve::GrowIn;
                live.tick = Tick::Animated;
                live.layer = ParticleBlend::Translucent;
                sprite = Some(0);
            }
            Kind::Poof => {
                // `ExplodeParticle`.
                gravity = -0.1;
                friction = 0.9;
                let c = r.next_float() * 0.3 + 0.7;
                rgba = gray(c);
                let k = r.next_float();
                size = 0.1 * (k * k * 6.0 + 1.0);
                life = (16.0 / (r.next_float() * 0.8 + 0.2)) as i32 + 2;
                live.tick = Tick::Animated;
                sprite = Some(0);
            }
            Kind::Spark | Kind::Glow => {
                // `GlowParticle` (`ELECTRIC_SPARK` e `GLOW`).
                friction = 0.96;
                size *= 0.75;
                physics = false;
                live.light = Light::Age;
                live.tick = Tick::Animated;
                if self.kind == Kind::Spark {
                    rgba = [1.0, 0.9, 1.0, 1.0];
                    life = r.next_int_bound(2) + 2;
                } else {
                    rgba = if r.next_boolean() { [0.6, 1.0, 0.8, 1.0] } else { [0.08, 0.4, 0.4, 1.0] };
                    life = (8.0 / (r.next_double() * 0.8 + 0.2)) as i32;
                }
                sprite = Some(0);
            }
            Kind::EndRod => {
                // `EndRodParticle` (`SimpleAnimatedParticle`).
                friction = 0.91;
                gravity = 0.0125;
                size *= 0.75;
                life = 60 + r.next_int_bound(12);
                physics = false;
                live.fade = Some([0xF2 as f32 / 255.0, 0xDE as f32 / 255.0, 0xC9 as f32 / 255.0]);
                live.light = Light::Full;
                live.tick = Tick::Fading;
                live.layer = ParticleBlend::Translucent;
                sprite = Some(0);
            }
            Kind::Firework => {
                // `FireworkParticles.SparkParticle`.
                friction = 0.91;
                gravity = 0.1;
                size *= 0.75;
                life = 48 + r.next_int_bound(12);
                rgba[3] = 0.99;
                live.light = Light::Full;
                live.tick = Tick::Fading;
                live.layer = ParticleBlend::Translucent;
                sprite = Some(0);
            }
            Kind::Crit => {
                friction = 0.7;
                gravity = 0.5;
                let c = r.next_float() * 0.3 + 0.6;
                rgba = gray(c);
                size *= 0.75;
                life = ((6.0 / (r.next_double() * 0.8 + 0.6)) as i32).max(1);
                physics = false;
                live.curve = Curve::GrowIn;
                live.tick = Tick::Crit;
            }
            Kind::SonicBoom | Kind::Explosion => {
                // `HugeExplosionParticle` / `SonicBoomParticle`: parado, aceso, anima pela idade.
                let c = r.next_float() * 0.6 + 0.4;
                rgba = gray(c);
                if self.kind == Kind::SonicBoom {
                    life = 16;
                    size = 1.5;
                } else {
                    life = 6 + r.next_int_bound(4);
                    size = 2.0 * (1.0 - o.aux * 0.5);
                }
                physics = false;
                vel = [0.0; 3];
                live.light = Light::Full;
                live.tick = Tick::Still;
                sprite = Some(0);
            }
            Kind::Flash => {
                life = 4;
                size = 1.0;
                physics = false;
                vel = [0.0; 3];
                live.curve = Curve::Flash;
                live.light = Light::Full;
                live.tick = Tick::Still;
                live.layer = ParticleBlend::Translucent;
            }
            Kind::Lava => {
                // `LavaParticle` (o original a cria com velocidade 0: a do construtor base).
                let b = base_moving(r, [0.0; 3]);
                gravity = 0.75;
                friction = 0.999;
                vel = [b[0] * 0.8, (r.next_float() * 0.4 + 0.05) as f64, b[2] * 0.8];
                size *= r.next_float() * 2.0 + 0.2;
                life = (16.0 / (r.next_double() * 0.8 + 0.2)) as i32;
                live.curve = Curve::Lava;
                live.light = Light::Full;
            }
            Kind::Splash | Kind::FallingWater => {
                // `WaterDropParticle` / `DripParticle.FallAndLandParticle` da agua.
                gravity = if self.kind == Kind::Splash { 0.04 } else { 0.06 };
                life = (8.0 / (r.next_double() * 0.8 + 0.2)) as i32;
                if self.kind == Kind::FallingWater {
                    rgba = [0.2, 0.3, 1.0, 1.0];
                    life = (64.0 / (r.next_double() * 0.8 + 0.2)) as i32;
                }
                live.tick = Tick::Drop;
                sprite = Some(if self.kind == Kind::Splash { r.next_int_bound(frames as i32) as usize } else { 0 });
            }
            Kind::Dust => {
                // `DustParticle`: a cor das opcoes, variada; dura e cresce com a escala das opcoes.
                let k = if o.aux > 0.0 { o.aux } else { 1.0 };
                friction = 0.96;
                size *= 0.75 * k;
                life = ((8.0 / (r.next_double() * 0.8 + 0.2)) as i32 as f32 * k).max(1.0) as i32;
                let factor = r.next_float() * 0.4 + 0.6;
                let mut c = [0.0f32; 3];
                for (i, ch) in c.iter_mut().enumerate() {
                    *ch = (r.next_float() * 0.2 + 0.8) * o.rgb[i] * factor;
                }
                rgba = [c[0], c[1], c[2], 1.0];
                live.curve = Curve::GrowIn;
                live.tick = Tick::Animated;
                sprite = Some(0);
            }
            Kind::Ink => {
                // `SquidInkParticle` do `GLOW_SQUID_INK`.
                friction = 0.92;
                size = 0.5;
                rgba = [51.0 / 255.0, 204.0 / 255.0, 153.0 / 255.0, 1.0];
                life = (size * 12.0 / (r.next_float() * 0.8 + 0.2)) as i32;
                physics = false;
                live.light = Light::Full;
                live.tick = Tick::Fading;
                live.layer = ParticleBlend::Translucent;
                sprite = Some(0);
            }
            Kind::Bubble => {
                friction = 0.85;
                size *= r.next_float() * 0.6 + 0.2;
                life = (8.0 / (r.next_double() * 0.8 + 0.2)) as i32;
                live.tick = Tick::Bubble;
            }
            Kind::BubblePop => {
                life = 4;
                gravity = 0.008;
                live.tick = Tick::Animated;
                sprite = Some(0);
            }
            Kind::Clod => {
                // `TerrainParticle` / `BreakingItemParticle`: gravidade 1, metade do tamanho, um
                // quarto do sprite ao acaso, escurecido a 0,6 (a cor do bloco vem em `rgb`).
                gravity = 1.0;
                size /= 2.0;
                let (uo, vo) = (r.next_float() * 3.0, r.next_float() * 3.0);
                live.uv = [uo / 4.0, vo / 4.0, (uo + 1.0) / 4.0, (vo + 1.0) / 4.0];
                rgba = [o.rgb[0], o.rgb[1], o.rgb[2], 1.0];
                sprite = Some(r.next_int_bound(frames as i32) as usize);
            }
            Kind::FallingDust => {
                rgba = [o.rgb[0], o.rgb[1], o.rgb[2], 1.0];
                size *= 0.675;
                life = (((32.0 / (r.next_float() * 0.8 + 0.2)) as i32) as f32 * 0.9).max(1.0) as i32;
                live.roll_speed = (r.next_float() - 0.5) * 0.1;
                let _ = p.set_roll(r.next_float() * std::f32::consts::TAU);
                friction = 1.0;
                vel = [0.0; 3];
                live.curve = Curve::GrowIn;
                live.tick = Tick::FallingDust;
                sprite = Some(r.next_int_bound(frames as i32) as usize);
            }
        }
        // O que o `ClientFx` faz depois de criar: velocidade exata, escala, duracao e cor.
        if !matches!(self.kind, Kind::SonicBoom | Kind::Explosion | Kind::Flash | Kind::Lava | Kind::FallingDust) {
            vel = v;
        }
        size *= o.scale;
        if o.life > 0 {
            life = o.life;
        }
        if o.tint && !matches!(self.kind, Kind::Dust | Kind::Clod | Kind::FallingDust) {
            rgba = [o.rgb[0], o.rgb[1], o.rgb[2], rgba[3]];
        }
        let _ = p.set_velocity(vel);
        let _ = p.set_size(size);
        p.set_lifetime(life.max(1));
        let _ = p.set_gravity(gravity);
        let _ = p.set_friction(friction);
        p.set_has_physics(physics);
        let _ = p.set_rgba(rgba);
        match sprite {
            Some(i) => {
                let _ = p.set_sprite_index(i.min(frames - 1));
            }
            None => {
                let _ = p.set_sprite_index(0);
            }
        }
        Some(Box::new(live))
    }
}

impl CustomParticle for Live {
    fn tick(&mut self, p: &mut dyn ParticleTickView, _level: &dyn ParticleLevelView) {
        match self.tick {
            Tick::Base => p.tick_base(),
            Tick::Animated => {
                p.tick_base();
                if p.is_alive() {
                    p.set_sprite_from_age();
                }
            }
            Tick::Campfire => {
                if !p.advance_age() {
                    return;
                }
                let mut c = p.rgba();
                if c[3] <= 0.0 {
                    p.remove();
                    return;
                }
                let mut v = p.velocity();
                let sx = if self.rand() < 0.5 { 1.0 } else { -1.0 };
                v[0] += (self.rand() / 5000.0 * sx) as f64;
                let sz = if self.rand() < 0.5 { 1.0 } else { -1.0 };
                v[2] += (self.rand() / 5000.0 * sz) as f64;
                v[1] -= 3.0e-6;
                let _ = p.set_velocity(v);
                let _ = p.move_by(v);
                if p.age() >= p.lifetime() - 60 && c[3] > 0.01 {
                    c[3] -= 0.015;
                    let _ = p.set_rgba(c);
                }
            }
            Tick::Fading => {
                p.tick_base();
                if !p.is_alive() {
                    return;
                }
                p.set_sprite_from_age();
                let (age, life) = (p.age(), p.lifetime().max(1));
                let mut c = p.rgba();
                if age > life / 2 {
                    c[3] = 1.0 - (age - life / 2) as f32 / life as f32;
                }
                if let Some(f) = self.fade {
                    for i in 0..3 {
                        c[i] += (f[i] - c[i]) * 0.2;
                    }
                }
                let _ = p.set_rgba(c);
            }
            Tick::Crit => {
                p.tick_base();
                let mut c = p.rgba();
                c[1] *= 0.96;
                c[2] *= 0.9;
                let _ = p.set_rgba(c);
            }
            Tick::Still => {
                if p.advance_age() {
                    p.set_sprite_from_age();
                }
            }
            Tick::Drop => {
                p.tick_base();
                if p.on_ground() {
                    p.remove();
                }
            }
            Tick::FallingDust => {
                if !p.advance_age() {
                    return;
                }
                let roll = p.roll() + std::f32::consts::PI * self.roll_speed * 2.0;
                let _ = p.set_roll(if p.on_ground() { 0.0 } else { roll });
                let mut v = p.velocity();
                let _ = p.move_by(v);
                v[1] = (v[1] - 0.003).max(-0.14);
                let _ = p.set_velocity(v);
            }
            Tick::Bubble => {
                let mut v = p.velocity();
                v[1] += 0.002;
                let _ = p.set_velocity(v);
                p.tick_base();
            }
        }
    }

    fn extract(&self, p: &dyn ParticleView, view: &ParticleExtractView, out: &mut dyn QuadParticleRenderState) {
        let pt = view.partial_tick;
        let (a, b) = (p.previous_position(), p.position());
        let mut center = [0.0f32; 3];
        for i in 0..3 {
            center[i] = (a[i] + (b[i] - a[i]) * pt as f64 - view.camera[i]) as f32;
        }
        let age = p.age() as f32 + pt;
        let life = p.lifetime().max(1) as f32;
        let t = (age / life).clamp(0.0, 1.0);
        let mut size = p.size();
        let mut rgba = p.rgba();
        match self.curve {
            Curve::Flat => {}
            Curve::Flame => size *= 1.0 - t * t * 0.5,
            Curve::GrowIn => size *= (age / life * 32.0).clamp(0.0, 1.0),
            Curve::Lava => size *= 1.0 - t * t,
            Curve::Flash => {
                let k = (age - 1.0) * 0.25;
                size *= 7.1 * (k * std::f32::consts::PI).sin().max(0.0);
                rgba[3] = (0.6 - k * 0.5).clamp(0.0, 1.0);
            }
        }
        if size <= 0.0 || rgba[3] <= 0.0 {
            return;
        }
        let light = match self.light {
            Light::World => view.light_coords,
            Light::Full => 0x00F0_00F0,
            Light::Age => {
                let l = view.light_coords;
                let block = ((l & 0xFF) as f32 + t * 240.0).min(240.0) as u32;
                (l & 0xFFFF_0000) | block
            }
        };
        let roll = {
            let r = p.roll();
            let pr = view.previous_roll;
            if r == 0.0 { 0.0 } else { pr + (r - pr) * pt }
        };
        let mut q = ParticleQuad::default();
        q.layer = self.layer;
        q.center = center;
        q.rotation = if roll == 0.0 { view.rotation } else { quat_mul(view.rotation, [0.0, 0.0, (roll * 0.5).sin(), (roll * 0.5).cos()]) };
        q.half_size = size;
        q.frame = p.sprite_index() as u32;
        q.uv = self.uv;
        q.color = pack(rgba);
        q.light_coords = light;
        out.add(q);
    }
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn pack(c: [f32; 4]) -> u32 {
    let ch = |x: f32| ((x.clamp(0.0, 1.0) * 255.0).round() as u32) & 0xFF;
    (ch(c[3]) << 24) | (ch(c[0]) << 16) | (ch(c[1]) << 8) | ch(c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_e_nomes() {
        let mut names = std::collections::HashSet::new();
        for k in ALL {
            assert!(names.insert(k.name()), "{k:?}");
            assert!(!k.textures().is_empty());
            let path = format!("{}/assets/rim/particles/{}.json", env!("CARGO_MANIFEST_DIR"), k.name());
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            assert_eq!(text.trim(), k.sprite_json(), "{path}");
        }
        assert_eq!(Kind::LargeSmoke.textures()[0], "minecraft:generic_7");
        assert_eq!(Kind::Cosy.textures().len(), 12);
        assert_eq!(ALL[Kind::Lava as usize], Kind::Lava);
    }

    #[test]
    fn cor_empacotada() {
        assert_eq!(pack([1.0, 0.0, 0.0, 1.0]), 0xFFFF0000);
        let q = quat_mul([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.5f32.sin(), 0.5f32.cos()]);
        assert!((q[2] - 0.5f32.sin()).abs() < 1e-6);
    }
}
