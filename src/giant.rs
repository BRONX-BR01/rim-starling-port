//! Escala gigante (3x) do Rim original: os Kaiju `*3xEntity` e o `Jaeger3xEntity`.
//!
//! O port usa as entidades no tamanho 3x, entao tudo aqui vem dessas classes: caixas de colisao do
//! corpo (`GiantBody.Part`), vida, armadura, resistencia (`toughness` -> durabilidade), escala de
//! dano, e as regras de dano do jogo (`CombatRules.getDamageAfterAbsorb`) que o original herda do
//! Minecraft.

/// Tamanho do modo gigante (`size()`).
pub const SIZE: f64 = 3.0;
/// Alcance extra dos golpes do Jaeger gigante (`reachExtra`).
pub const REACH_EXTRA: f64 = 12.0;
/// Peso dos golpes do Jaeger gigante (`blowScale`).
pub const BLOW_SCALE: f32 = 1.725;
/// Forca, recarga e explosao das armas do Jaeger gigante (`weaponPower/Reload/Blast`).
pub const WEAPON_POWER: f32 = 3.0;
pub const WEAPON_RELOAD: f32 = 3.0;
pub const WEAPON_BLAST: f32 = 1.8;
/// Ritmo do modo gigante (`GiantEffects.PACE` = raiz de 3).
pub const PACE: f32 = 1.732_050_8;
/// `ARMOR_TOUGHNESS` dos Jaegers (atributo base).
pub const JAEGER_TOUGHNESS: f32 = 8.0;

/// Parte do corpo (`GiantBody.Part`): lado direito, frente, meia largura, base e topo, em blocos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub right: f64,
    pub forward: f64,
    pub half: f64,
    pub up0: f64,
    pub up1: f64,
}

const fn p(right: f64, forward: f64, half: f64, up0: f64, up1: f64) -> Part {
    Part { right, forward, half, up0, up1 }
}

/// Caixa alinhada aos eixos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Aabb {
    pub fn new(a: [f64; 3], b: [f64; 3]) -> Aabb {
        Aabb { min: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])], max: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])] }
    }

    pub fn inflate(&self, g: f64) -> Aabb {
        Aabb { min: [self.min[0] - g, self.min[1] - g, self.min[2] - g], max: [self.max[0] + g, self.max[1] + g, self.max[2] + g] }
    }

    pub fn contains(&self, p: [f64; 3]) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] && p[i] < self.max[i])
    }

    pub fn intersects(&self, o: &Aabb) -> bool {
        (0..3).all(|i| self.min[i] < o.max[i] && self.max[i] > o.min[i])
    }

    /// Distancia ao quadrado do ponto mais perto da caixa ate `c` (`targetsInSphere`).
    pub fn dist2(&self, c: [f64; 3]) -> f64 {
        (0..3).map(|i| (c[i].clamp(self.min[i], self.max[i]) - c[i]).powi(2)).sum()
    }

    pub fn center(&self) -> [f64; 3] {
        [(self.min[0] + self.max[0]) * 0.5, (self.min[1] + self.max[1]) * 0.5, (self.min[2] + self.max[2]) * 0.5]
    }

    /// `AABB.clip`: onde o segmento entra na caixa (`None` se nao cruza ou comeca dentro).
    pub fn clip(&self, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let mut best: Option<f64> = None;
        for axis in 0..3 {
            if d[axis].abs() < 1e-7 {
                continue;
            }
            for (plane, sign) in [(self.min[axis], -1.0), (self.max[axis], 1.0)] {
                // So entra pela face voltada para a origem.
                if (sign < 0.0 && d[axis] < 0.0) || (sign > 0.0 && d[axis] > 0.0) {
                    continue;
                }
                let t = (plane - from[axis]) / d[axis];
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let pt = [from[0] + d[0] * t, from[1] + d[1] * t, from[2] + d[2] * t];
                let inside = (0..3).all(|i| i == axis || (pt[i] >= self.min[i] - 1e-7 && pt[i] <= self.max[i] + 1e-7));
                if inside && best.map_or(true, |b| t < b) {
                    best = Some(t);
                }
            }
        }
        best.map(|t| [from[0] + d[0] * t, from[1] + d[1] * t, from[2] + d[2] * t])
    }
}

/// `GiantBody.place`: as caixas das partes no mundo, viradas pelo yaw do corpo.
pub fn place(parts: &[Part], pos: [f64; 3], yaw: f32) -> Vec<Aabb> {
    let r = (yaw as f64).to_radians();
    let (f, rt) = ([-r.sin(), r.cos()], [-r.cos(), -r.sin()]);
    parts
        .iter()
        .map(|q| {
            let x = pos[0] + rt[0] * q.right + f[0] * q.forward;
            let z = pos[2] + rt[1] * q.right + f[1] * q.forward;
            Aabb { min: [x - q.half, pos[1] + q.up0, z - q.half], max: [x + q.half, pos[1] + q.up1, z + q.half] }
        })
        .collect()
}

/// Caixas do Kaiju gigante (`PARTS` de cada `*3xEntity`).
pub fn kaiju_parts(id: &str) -> &'static [Part] {
    match id {
        "karloff" => {
            const P: &[Part] = &[
            p(-4.8, -0.6, 5.0, 0.0, 23.0), p(4.8, -0.6, 5.0, 0.0, 23.0), p(0.0, -2.0, 6.5, 20.0, 34.0), p(0.0, 3.0, 6.0, 28.0, 40.0),
            p(0.0, 10.0, 5.0, 33.0, 48.0), p(0.0, 17.0, 5.0, 36.0, 55.0), p(-9.0, 5.0, 5.0, 26.0, 38.0), p(9.0, 5.0, 5.0, 26.0, 38.0),
            p(-9.3, 7.5, 5.0, 7.0, 28.0), p(9.3, 7.5, 5.0, 7.0, 28.0), p(0.0, -12.0, 4.0, 13.0, 26.0), p(0.0, -26.0, 3.5, 12.0, 22.0),
            ];
            P
        }
        "spineback" => {
            const P: &[Part] = &[
            p(-6.0, -1.4, 5.0, 0.0, 20.6), p(6.0, -1.4, 5.0, 0.0, 20.6), p(0.0, -3.0, 8.0, 18.0, 32.0), p(0.0, 3.5, 7.0, 23.5, 37.8),
            p(0.0, 14.0, 7.0, 29.8, 42.2), p(0.0, -4.0, 12.0, 32.0, 49.5), p(-10.0, 9.0, 5.0, 22.0, 34.8), p(10.0, 9.0, 5.0, 22.0, 34.8),
            p(-10.3, 10.5, 5.0, 6.7, 26.4), p(10.3, 10.5, 5.0, 6.7, 26.4), p(0.0, -14.0, 4.0, 16.0, 27.0), p(0.0, -28.0, 3.0, 16.0, 25.0),
            ];
            P
        }
        "knifehead" => {
            const P: &[Part] = &[
            p(-6.0, -2.0, 7.0, 0.0, 24.0), p(6.0, -2.0, 7.0, 0.0, 24.0), p(0.0, 1.0, 10.5, 14.0, 42.0), p(-13.0, 6.5, 8.5, 22.0, 46.0),
            p(13.0, 6.5, 8.5, 22.0, 46.0), p(-14.5, 14.0, 8.5, 3.0, 26.0), p(14.5, 14.0, 8.5, 3.0, 26.0), p(-14.5, 26.0, 5.0, 3.0, 12.0),
            p(14.5, 26.0, 5.0, 3.0, 12.0), p(0.0, 15.5, 6.5, 29.0, 43.0), p(0.0, 27.0, 7.5, 29.0, 44.0), p(0.0, 37.0, 3.5, 38.0, 48.0),
            p(0.0, 43.5, 3.5, 41.0, 50.0), p(0.0, 50.0, 3.5, 43.0, 52.0), p(0.0, 57.0, 3.5, 45.0, 54.0), p(0.0, -10.0, 6.0, 15.0, 27.0),
            p(0.0, -18.5, 5.0, 14.0, 24.0), p(0.0, -27.0, 4.0, 14.0, 22.0), p(0.0, -35.5, 3.5, 15.0, 22.0), p(0.0, -45.0, 6.0, 16.0, 22.0),
            ];
            P
        }
        "leatherback" => {
            const P: &[Part] = &[
            p(-8.7, -6.9, 6.0, 0.0, 21.5), p(8.7, -6.9, 6.0, 0.0, 21.5), p(0.0, -3.0, 9.0, 14.0, 30.0), p(0.0, 4.5, 12.0, 19.0, 40.0),
            p(0.0, 5.0, 10.0, 32.0, 44.0), p(0.0, 17.0, 7.0, 25.0, 39.0), p(0.0, 22.0, 6.5, 25.0, 38.6), p(-16.0, 8.0, 8.0, 21.0, 35.0),
            p(16.0, 8.0, 8.0, 21.0, 35.0), p(-16.5, 11.0, 8.0, 5.0, 21.0), p(16.5, 11.0, 8.0, 5.0, 21.0), p(-17.0, 14.0, 7.0, 0.0, 6.0),
            p(17.0, 14.0, 7.0, 0.0, 6.0), p(0.0, -14.3, 4.0, 15.0, 26.0),
            ];
            P
        }
        "otachi" => {
            const P: &[Part] = &[
            p(-6.7, -6.6, 5.0, 0.0, 17.8), p(6.7, -6.6, 5.0, 0.0, 17.8), p(0.0, -6.3, 6.4, 17.0, 28.4), p(0.0, 4.6, 8.2, 15.5, 30.6),
            p(0.0, 17.0, 5.0, 21.0, 35.0), p(0.0, 28.0, 6.0, 22.0, 35.3), p(-11.0, -2.0, 6.0, 18.0, 32.0), p(11.0, -2.0, 6.0, 18.0, 32.0),
            p(-15.5, 2.0, 5.0, 3.0, 27.0), p(15.5, 2.0, 5.0, 3.0, 27.0), p(-15.7, 3.8, 5.0, 0.0, 3.0), p(15.7, 3.8, 5.0, 0.0, 3.0),
            p(0.0, -14.0, 4.0, 22.0, 32.0), p(0.0, -25.0, 3.5, 30.0, 45.0), p(0.0, -30.0, 3.5, 44.0, 54.0),
            ];
            P
        }
        "raiju" => {
            const P: &[Part] = &[
            p(-8.7, -6.0, 6.0, 0.0, 22.0), p(8.7, -6.0, 6.0, 0.0, 22.0), p(0.0, 8.5, 9.0, 14.0, 28.0), p(0.0, -4.0, 9.0, 12.0, 26.0),
            p(0.0, 22.0, 8.0, 15.0, 32.0), p(0.0, 34.0, 7.0, 14.4, 29.0), p(-10.0, 13.0, 6.0, 8.0, 23.0), p(10.0, 13.0, 6.0, 8.0, 23.0),
            p(-10.0, 16.0, 5.0, 0.0, 11.0), p(10.0, 16.0, 5.0, 0.0, 11.0), p(0.0, -18.0, 5.0, 16.0, 28.7), p(0.0, -30.0, 4.5, 16.0, 27.0),
            p(0.0, -42.0, 4.0, 17.0, 26.0), p(0.0, -58.0, 3.5, 17.0, 25.0),
            ];
            P
        }
        "scunner" => {
            const P: &[Part] = &[
            p(-6.1, -0.2, 5.5, 0.0, 26.0), p(6.1, -0.2, 5.5, 0.0, 26.0), p(0.0, -3.0, 8.0, 22.0, 36.0), p(0.0, 3.0, 8.0, 29.0, 44.0),
            p(0.0, 10.0, 9.0, 37.0, 48.0), p(-15.0, 10.0, 5.0, 40.0, 50.0), p(15.0, 10.0, 5.0, 40.0, 50.0), p(-12.0, 5.0, 6.0, 30.0, 44.0),
            p(12.0, 5.0, 6.0, 30.0, 44.0), p(-12.0, 10.0, 6.0, 10.0, 33.0), p(12.0, 10.0, 6.0, 10.0, 33.0), p(0.0, -15.0, 5.0, 10.0, 28.0),
            p(0.0, -30.0, 4.0, 9.0, 22.0), p(0.0, -42.0, 3.5, 9.0, 18.0),
            ];
            P
        }
        "slattern" => {
            const P: &[Part] = &[
            p(-11.4, 4.8, 9.0, 0.0, 43.0), p(11.4, 4.8, 9.0, 0.0, 43.0), p(0.0, 10.0, 22.0, 22.0, 60.0), p(0.0, 25.0, 16.0, 25.0, 52.0),
            p(0.0, 42.0, 11.0, 30.0, 56.0), p(0.0, 55.0, 11.0, 32.0, 56.0), p(0.0, 68.0, 12.0, 30.0, 56.0), p(-17.4, 28.0, 7.0, 0.0, 40.0),
            p(17.4, 28.0, 7.0, 0.0, 40.0), p(-17.5, 28.0, 6.0, 0.0, 20.0), p(17.5, 28.0, 6.0, 0.0, 20.0), p(0.0, -15.0, 10.0, 40.0, 58.0),
            p(0.0, -36.0, 9.0, 38.0, 56.0), p(0.0, -56.0, 8.0, 36.0, 54.0), p(-8.0, -28.0, 9.0, 38.0, 52.0), p(8.0, -28.0, 9.0, 38.0, 52.0),
            ];
            P
        }
        _ => &[],
    }
}

const GIPSY_PARTS: [Part; 8] = [
    p(-3.7, 0.5, 4.2, 0.0, 22.0), p(3.7, 0.5, 4.2, 0.0, 22.0), p(0.0, 0.0, 7.5, 18.0, 40.0), p(0.0, 1.0, 3.4, 38.0, 45.0),
    p(-11.5, 0.0, 5.0, 26.0, 41.0), p(11.5, 0.0, 5.0, 26.0, 41.0), p(-10.5, 0.0, 4.5, 13.0, 27.0), p(10.5, 0.0, 4.5, 13.0, 27.0),
];

/// Partes do braco esquerdo (`armParts` = {4, 6}): somem quando o braco e arrancado.
pub const ARM_PARTS: [usize; 2] = [4, 6];

/// Caixas do Jaeger gigante (`Jaeger3xEntity.partsOf`).
pub fn jaeger_parts(id: &str) -> &'static [Part] {
    match id {
        "striker_eureka" => {
            const P: &[Part] = &[
            p(-3.7, 1.1, 5.0, 0.0, 22.4), p(3.7, 1.1, 5.0, 0.0, 22.4), p(0.0, 0.0, 7.5, 19.0, 41.0), p(0.0, 1.0, 5.0, 39.5, 46.8),
            p(-11.0, 0.0, 5.2, 27.0, 42.1), p(11.0, 0.0, 5.2, 27.0, 42.1), p(-10.2, 0.3, 4.5, 13.7, 28.5), p(10.2, 0.3, 4.5, 13.7, 28.5),
            ];
            P
        }
        "crimson_typhoon" => {
            const P: &[Part] = &[
            p(-3.2, 0.6, 4.3, 0.0, 20.1), p(3.2, 0.6, 4.3, 0.0, 20.1), p(0.0, 0.0, 7.2, 17.0, 36.0), p(0.0, 1.0, 3.3, 33.8, 41.2),
            p(-11.2, 0.0, 5.4, 25.0, 38.4), p(9.4, 0.0, 3.8, 25.0, 37.1), p(-10.1, 0.0, 4.4, 11.8, 25.6), p(8.8, 0.0, 2.5, 13.5, 25.3),
            ];
            P
        }
        "cherno_alpha" => {
            const P: &[Part] = &[
            p(-3.5, 0.4, 5.1, 0.0, 20.5), p(3.5, 0.4, 5.1, 0.0, 20.5), p(0.0, 0.0, 8.5, 17.0, 38.0), p(0.0, 0.6, 5.1, 36.2, 49.1),
            p(-11.3, 0.1, 5.4, 26.0, 38.9), p(11.3, 0.1, 5.4, 26.0, 38.9), p(-10.8, 0.2, 5.0, 11.5, 26.0), p(10.8, 0.2, 5.0, 11.5, 26.0),
            ];
            P
        }
        "coyote_tango" => {
            const P: &[Part] = &[
            p(-3.7, 0.9, 4.8, 0.0, 21.6), p(3.7, 0.9, 4.8, 0.0, 21.6), p(0.0, 0.0, 7.5, 18.0, 39.0), p(0.0, 1.3, 3.9, 37.0, 44.5),
            p(-10.8, -0.2, 5.0, 27.0, 40.2), p(10.8, -0.2, 5.0, 27.0, 40.2), p(-10.0, -0.2, 4.4, 13.2, 27.5), p(10.0, -0.2, 4.4, 13.2, 27.5),
            p(0.0, -6.0, 7.0, 39.0, 54.0),
            ];
            P
        }
        "horizon_brave" => {
            const P: &[Part] = &[
            p(-3.7, 0.2, 5.0, 0.0, 21.7), p(3.7, 0.2, 5.0, 0.0, 21.7), p(0.0, 1.0, 7.5, 18.0, 38.0), p(0.0, 2.2, 3.4, 38.1, 42.9),
            p(-11.1, 0.0, 4.5, 27.0, 39.6), p(11.1, 0.0, 4.5, 27.0, 39.6), p(-10.8, 0.2, 4.3, 13.1, 27.5), p(10.8, 0.2, 4.3, 13.1, 27.5),
            ];
            P
        }
        _ => &GIPSY_PARTS,
    }
}

/// Caixas do Jaeger no mundo, sem as do braco esquerdo se ele foi arrancado (`hitBoxes`).
pub fn jaeger_boxes(id: &str, pos: [f64; 3], yaw: f32, armless: bool) -> Vec<Aabb> {
    let mut b = place(jaeger_parts(id), pos, yaw);
    if armless {
        for i in [6usize, 4] {
            if i < b.len() {
                b.remove(i);
            }
        }
    }
    b
}

/// Numeros de combate de um Kaiju gigante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KaijuGiant {
    /// `MAX_HEALTH` do `*3xEntity`.
    pub health: f32,
    /// `ARMOR` e `ARMOR_TOUGHNESS` (atributos).
    pub armor: f32,
    pub armor_toughness: f32,
    /// `toughness()`: quanto o Kaiju aguenta (vira durabilidade).
    pub toughness: f32,
    /// `damageScale()`: quanto do dano dos golpes dele vale no modo gigante.
    pub damage_scale: f32,
    /// `KNOCKBACK_RESISTANCE`.
    pub knockback_resistance: f32,
}

pub fn kaiju_giant(id: &str) -> KaijuGiant {
    let k = |health, armor, armor_toughness, toughness, damage_scale, knockback_resistance| KaijuGiant { health, armor, armor_toughness, toughness, damage_scale, knockback_resistance };
    match id {
        "karloff" => k(255.0, 8.0, 0.0, 5.5, 1.52, 0.75),
        "spineback" => k(435.0, 10.0, 2.0, 4.6, 0.61, 0.85),
        "knifehead" => k(600.0, 12.0, 6.0, 5.3, 0.5, 0.92),
        "leatherback" => k(1080.0, 16.0, 8.0, 4.2, 0.65, 0.95),
        "otachi" => k(990.0, 10.0, 4.0, 3.0, 0.41, 0.9),
        "raiju" => k(930.0, 10.0, 4.0, 4.8, 0.5, 0.9),
        "scunner" => k(1200.0, 20.0, 10.0, 2.0, 0.46, 1.0),
        "slattern" => k(1536.0, 20.0, 12.0, 5.6, 0.43, 1.0),
        _ => k(500.0, 10.0, 0.0, 4.0, 0.5, 0.9),
    }
}

/// Fatores da categoria (`KaijuCategory`): dano recebido, eficiencia de armas comuns.
pub fn damage_taken(category: &str) -> f32 {
    match category {
        "I" => 0.85,
        "II" => 0.8,
        "III" => 0.75,
        "IV" => 0.7,
        _ => 0.62,
    }
}

/// Barra de vida e durabilidade do Kaiju (construtor do `KaijuEntity`): a vida fica no maximo 1024
/// e o dano e dividido pela durabilidade.
pub fn health_pool(k: &KaijuGiant, health_mult: f32) -> (f32, f32) {
    let species = k.health as f64 * health_mult as f64;
    let wanted = species * k.toughness as f64;
    let pool = wanted.min(1024.0);
    let bar = species.min(1024.0);
    let soak = (wanted / pool).max(1.0);
    (bar as f32, soak as f32)
}

/// `CombatRules.getDamageAfterAbsorb`: dano depois da armadura do Minecraft.
pub fn after_armor(damage: f32, armor: f32, toughness: f32) -> f32 {
    let f = 2.0 + toughness / 4.0;
    let g = (armor - damage / f).clamp(armor * 0.2, 20.0);
    damage * (1.0 - g / 25.0)
}

/// Jaeger gigante: casco, armadura e soco (`hull/armor/punch(true)`).
pub fn jaeger_hull(id: &str, normal: f32) -> f32 {
    match id {
        "striker_eureka" => 500.0,
        "crimson_typhoon" => 560.0,
        "cherno_alpha" => 660.0,
        "coyote_tango" => 540.0,
        _ => normal,
    }
}

pub fn jaeger_armor(id: &str, normal: f32) -> f32 {
    match id {
        "striker_eureka" => 14.0,
        "crimson_typhoon" => 12.0,
        "cherno_alpha" => 17.0,
        _ => normal,
    }
}

pub fn jaeger_punch(id: &str, normal: f32) -> f32 {
    match id {
        "crimson_typhoon" => 30.0,
        "cherno_alpha" => 40.0,
        _ => normal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caixas_viram_com_o_corpo() {
        let parts = [p(-4.8, -0.6, 5.0, 0.0, 23.0)];
        // Yaw 0 (sul): direita e -x, frente e +z.
        let b = place(&parts, [0.0, 10.0, 0.0], 0.0)[0];
        assert!((b.center()[0] - 4.8).abs() < 1e-9 && (b.center()[2] + 0.6).abs() < 1e-9);
        assert_eq!((b.min[1], b.max[1]), (10.0, 33.0));
        // Yaw 90 (oeste): frente e -x.
        let b = place(&[p(0.0, 10.0, 1.0, 0.0, 1.0)], [0.0; 3], 90.0)[0];
        assert!((b.center()[0] + 10.0).abs() < 1e-9);
    }

    #[test]
    fn clip_entra_pela_face_certa() {
        let b = Aabb::new([0.0; 3], [2.0, 2.0, 2.0]);
        let hit = b.clip([-5.0, 1.0, 1.0], [5.0, 1.0, 1.0]).unwrap();
        assert!((hit[0]).abs() < 1e-9);
        assert!(b.clip([-5.0, 5.0, 1.0], [5.0, 5.0, 1.0]).is_none());
        assert!(b.clip([-5.0, 1.0, 1.0], [-3.0, 1.0, 1.0]).is_none(), "segmento curto");
        assert!((b.dist2([4.0, 1.0, 1.0]) - 4.0).abs() < 1e-9);
    }

    #[test]
    fn todo_kaiju_e_jaeger_tem_caixas() {
        for k in ["karloff", "spineback", "knifehead", "leatherback", "otachi", "raiju", "scunner", "slattern"] {
            assert!(kaiju_parts(k).len() >= 12, "{k}");
            let g = kaiju_giant(k);
            assert!(g.health >= 255.0 && g.toughness >= 2.0);
        }
        for j in ["gipsy_danger", "striker_eureka", "crimson_typhoon", "cherno_alpha", "coyote_tango", "horizon_brave"] {
            assert!(jaeger_parts(j).len() >= 8);
            assert_eq!(jaeger_boxes(j, [0.0; 3], 0.0, true).len(), jaeger_parts(j).len() - 2);
        }
    }

    #[test]
    fn vida_do_kaiju_igual_ao_construtor_original() {
        // Raiju 3x: 930 de vida x 4,8 = 4464 -> barra 930, durabilidade 4464/1024.
        let (bar, soak) = health_pool(&kaiju_giant("raiju"), 1.0);
        assert_eq!(bar, 930.0);
        assert!((soak - 4464.0 / 1024.0).abs() < 1e-3);
        // Slattern passa de 1024: a barra para em 1024.
        assert_eq!(health_pool(&kaiju_giant("slattern"), 1.0).0, 1024.0);
    }

    #[test]
    fn armadura_igual_ao_minecraft() {
        // 20 de dano, armadura 10, sem tenacidade: g = max(10 - 20/2, 2) = 2 -> 20 x 0,92.
        assert!((after_armor(20.0, 10.0, 0.0) - 18.4).abs() < 1e-4);
        // Armadura alta segura no maximo 80%.
        assert!((after_armor(1.0, 30.0, 0.0) - 0.2).abs() < 1e-4);
    }
}
