//! Armas e especiais dos Jaegers: o roteiro, tick a tick, de cada uma, igual ao `GiantAbilities` /
//! `JaegerAbilities` do Rim original (o port roda na escala gigante, 3x).
//!
//! Este modulo e puro: para cada tick da acao ele diz o que acontece (golpe, feixe, tiro, som,
//! particula, mensagem no visor). Quem executa e o `jserver`. Assim cada arma pode ser testada sem
//! o jogo.
//!
//! Danos: os do modo gigante. Golpes corpo a corpo multiplicam o soco (`meleeDamage`, que ja leva o
//! `blowScale` 1,725); armas levam o `weaponPower` 3 aqui e o `damageMultiplier` (config x 1,725) na
//! hora de bater; especiais levam o `specialPower`.

use crate::fx::ev;
use crate::jaeger::{Special, Weapon};

/// Lugar no corpo do Jaeger de onde sai o efeito.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Ponto do soco (na frente do punho), mais `ahead` blocos para frente.
    Fist(f64),
    /// Peito (70% da altura).
    Chest,
    /// Centro do corpo.
    Center,
    /// Chao na frente do Jaeger, a `ahead` blocos da borda do corpo.
    Ground(f64),
    /// Ponto do modelo em pixels do original (`modelPoint`): x negativo = direita, y negativo = para
    /// cima a partir dos pes, z negativo = para frente.
    Model(f64, f64, f64),
}

/// Efeitos visuais que o `jserver` sabe desenhar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Sparks,
    /// `THRUST`: jato de fogo na direcao dada.
    Thrust(Jet),
    SonicBoom,
    /// Fumaca grossa do lancador (`particles(LARGE_SMOKE, 10, 1,5, 0,05)`).
    Smoke,
    /// `GIANT_SHOT`: clarao na boca do canhao, apontado para `aimPoint(aim x S)`, alcance `reach x S`.
    GiantShot { aim: f32, reach: f32 },
    /// Os 8 estrondos sonicos em volta do corpo (fim do Thundercloud).
    BoomRing,
    /// `CombatUtil.particles(tipo, n, espalhamento, velocidade)` do original.
    Particles { kind: &'static str, count: u32, spread: f32, speed: f32 },
    Blast,
    /// Arcos eletricos em volta do ponto (carga do Tesla, do Thundercloud).
    Arcs,
    /// Arco entre os dois canhoes de ombro do Coyote Tango.
    ShoulderArc,
    /// Raio (so visual) no ponto.
    Lightning,
    /// Ondas de laminas girando em volta do corpo (Thundercloud).
    BladeRing,
    /// Faiscas em X (corte cruzado das Sting-Blades).
    CrossCut,
}

/// Para onde sai o jato de um `THRUST`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jet {
    /// Para baixo e para tras (`(0, -1, 0) - frente x 0,5`): lancador de misseis.
    Down,
    /// Na direcao da mira (`aimPoint(60 x S)`): canhoes de ombro.
    Aim,
    /// Para tras e um pouco para cima (`-frente + (0; 0,2; 0)`): foguete do cotovelo.
    Back,
}

/// Golpe em esfera (soco, lamina, broca, golpe pesado).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub at: Place,
    /// Raio em blocos.
    pub radius: f64,
    /// Dano: multiplica o soco do Jaeger (`melee`) ou e fixo.
    pub dmg: f32,
    pub melee: bool,
    /// Empurrao (velocidade inicial do original).
    pub knock: f64,
    /// Barra de cambaleio do Kaiju (100 = cambaleia).
    pub stagger: f32,
    /// Desequilibrio (ticks em que o Kaiju fica tonto), 0 = nenhum.
    pub balance: i32,
    /// Sangue azul.
    pub bleed: f32,
    /// Golpe pesado: estrondo sonico, explosao, hitstop forte.
    pub heavy: bool,
    /// `impactBurst` (tamanho x S) quando acerta / quando erra (0 = nenhum).
    pub fx: f32,
    pub fx_miss: f32,
    /// `onBlow` (`GiantEffects.blow`) com esta forca, 0 = nenhum.
    pub force: f32,
}

/// Corte em leque na frente do Jaeger (Chain Swords).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    /// Alcance alem da borda do corpo.
    pub reach: f64,
    /// Meio-angulo em graus.
    pub half: f32,
    pub dmg: f32,
    pub knock: f64,
    pub stagger: f32,
    pub bleed: f32,
}

/// Golpe em volta do corpo todo (Thundercloud, onda do pisao).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// Raio alem da borda do corpo.
    pub reach: f64,
    /// Fator do raio (1,3 no golpe final do Thundercloud).
    pub grow: f64,
    pub dmg: f32,
    pub melee: bool,
    pub knock: f64,
    pub stagger: f32,
    pub balance: i32,
    pub bleed: f32,
    /// Centro no chao a frente (onda do pisao) em vez do corpo.
    pub ground_ahead: Option<f64>,
}

/// Visual do feixe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamLook {
    Plasma,
    Ion,
    Flame,
}

/// Feixe reto da arma ate o alvo (canhao de plasma, ion, lanca-chamas).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub from: Place,
    /// Comprimento maximo (blocos).
    pub length: f64,
    /// Alcance da mira (`aimPoint(aim)`).
    pub aim: f64,
    /// `Some(folga)`: o feixe vai ate a mira mais a folga (sem passar do maximo); `None`: fixo.
    pub fit: Option<f64>,
    /// Meia largura em blocos.
    pub width: f64,
    pub dmg: f32,
    pub stagger: f32,
    pub bleed: f32,
    /// Fogo no alvo (ticks).
    pub burn: i32,
    pub look: BeamLook,
    /// So desenha (o dano deste tick e de outro evento).
    pub visual_only: bool,
    /// Explosao no fim do feixe (tamanho), 0 = nenhuma.
    pub blast: f32,
    /// `onShot` (`GiantEffects.lance`) neste tick.
    pub lance: bool,
}

/// Tipos de projetil.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    /// Raio de plasma (Plasmacaster do Crimson Typhoon).
    Bolt,
    /// Canhao de ombro do Coyote Tango (tiro balistico pesado).
    Mortar,
    /// Missil anti-Kaiju teleguiado (Striker Eureka).
    Missile,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotSpec {
    pub from: Place,
    pub kind: ShotKind,
    /// Blocos por tick.
    pub speed: f64,
    pub dmg: f32,
    /// Dano em area na explosao e raio.
    pub splash: f32,
    pub radius: f64,
    /// Lado da saida (missil: abre para os lados antes de virar), -1 esquerda, 1 direita.
    pub side: f64,
    /// Tamanho do projetil (`scaled`).
    pub scale: f32,
}

/// Um acontecimento num tick de acao.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    /// Mensagem no visor (indice em `MSGS`).
    Say(u8),
    Sound { ev: &'static str, at: Place, vol: f32, pitch: f32 },
    Fx { look: Look, at: Place, scale: f32 },
    Blow(Blow),
    Cone(Cone),
    Ring(Ring),
    Beam(Beam),
    Shot(ShotSpec),
    /// Arpao: dispara ate `length`, fisga o primeiro alvo, puxa por 60 ticks.
    Harpoon { length: f64, dmg: f32 },
    /// Descarga Tesla: arcos em tudo ate `radius`, tonteira e cambaleio.
    Tesla { radius: f64, stagger: f32, balance: i32 },
    /// `incinerator`: chao queimado e fogo onde o jato passa (a cada 6 ticks).
    Scorch(Place),
    /// Tremor de tela do piloto (escala do original, 0..3).
    Shake(f32),
}

/// Mensagens do visor (iguais as do original; 0 = nenhuma). Cor: 0 ouro, 1 vermelho, 2 cinza, 3 ciano.
pub const MSGS: &[(&str, u8)] = &[
    ("", 0),
    ("CHEST LAUNCHER OPEN: ACQUIRING", 0),
    ("TARGET LOCKED: FIRING", 1),
    ("PLASMA CANNONS SPINNING UP", 0),
    ("SHOULDER CANNONS UP: CHARGING", 0),
    ("CANNONS CHARGED: FIRING", 1),
    ("INCINERATOR TURBINES SPOOLING", 0),
    ("INCINERATOR: BURN", 1),
    ("HARPOON ARMED: TAKE AIM", 0),
    ("HARPOON: MISSED", 2),
    ("HOOKED: REELING IN", 1),
    ("STING-BLADES DEPLOYED", 0),
    ("STING-BLADES: CROSS-CUT", 1),
    ("THUNDERCLOUD FORMATION", 0),
    ("THUNDERCLOUD!", 1),
    ("TESLA FIST: CHARGING", 0),
    ("TESLA FIST CHARGED", 1),
    ("DISCHARGE!", 1),
    ("ION CANNON: CHARGING", 0),
    ("ION CANNON: FIRING", 1),
    ("DRILL SPINNING UP", 0),
    ("BROKE THROUGH!", 1),
    ("ELBOW ROCKET!", 1),
    ("PARRY! COUNTER NOW", 3),
    ("EVADED", 3),
    ("TORN FREE", 0),
    ("LEFT ARM LOST! KEEP FIGHTING!", 1),
    ("LEFT ARM REBUILT", 3),
    ("SEIZED: PUNCH TO BREAK FREE", 1),
    ("IN RANGE: DRILL IT", 1),
    ("KAIJU STAGGERED", 0),
    ("COUNTER!", 1),
    ("EMP: SYSTEMS DOWN", 1),
    ("EMP IMMUNE", 3),
    ("CUT FREE", 0),
    ("PLASMA CASTER: FIRE", 1),
    ("CHAIN SWORD", 1),
    ("HULL CRITICAL: RETURN TO SHATTERDOME", 1),
    ("REPAIRED", 3),
    ("QUILLS LODGED: SLAM TO SHAKE THEM OFF", 1),
];

pub mod say {
    pub const LAUNCHER_OPEN: u8 = 1;
    pub const TARGET_LOCKED: u8 = 2;
    pub const CANNONS_SPIN: u8 = 3;
    pub const SHOULDERS_UP: u8 = 4;
    pub const CANNONS_FIRE: u8 = 5;
    pub const TURBINES: u8 = 6;
    pub const BURN: u8 = 7;
    pub const HARPOON_ARMED: u8 = 8;
    pub const HARPOON_MISSED: u8 = 9;
    pub const HOOKED: u8 = 10;
    pub const BLADES_OUT: u8 = 11;
    pub const CROSS_CUT: u8 = 12;
    pub const THUNDER_FORM: u8 = 13;
    pub const THUNDER: u8 = 14;
    pub const TESLA_CHARGING: u8 = 15;
    pub const TESLA_CHARGED: u8 = 16;
    pub const DISCHARGE: u8 = 17;
    pub const ION_CHARGING: u8 = 18;
    pub const ION_FIRING: u8 = 19;
    pub const DRILL_UP: u8 = 20;
    pub const BROKE_THROUGH: u8 = 21;
    pub const ELBOW: u8 = 22;
    pub const PARRY: u8 = 23;
    pub const EVADED: u8 = 24;
    pub const TORN_FREE: u8 = 25;
    pub const ARM_LOST: u8 = 26;
    pub const ARM_BACK: u8 = 27;
    pub const SEIZED: u8 = 28;
    pub const IN_RANGE: u8 = 29;
    pub const STAGGERED: u8 = 30;
    pub const COUNTER: u8 = 31;
    pub const EMP: u8 = 32;
    pub const EMP_IMMUNE: u8 = 33;
    pub const CUT_FREE: u8 = 34;
    pub const PLASMA: u8 = 35;
    pub const CHAIN: u8 = 36;
    pub const HULL_CRITICAL: u8 = 37;
    pub const REPAIRED: u8 = 38;
    pub const QUILLS: u8 = 39;
}

/// Escala gigante do original (`size()`): distancias "x s" viram blocos.
pub const S: f64 = 3.0;
/// Alcance extra do modo gigante (`reachExtra`).
pub const REACH_EXTRA: f64 = 12.0;

// ---- utilitarios ------------------------------------------------------------------------------

fn snd(ev: &'static str, at: Place, vol: f32, pitch: f32) -> Ev {
    Ev::Sound { ev, at, vol, pitch }
}

fn fx(look: Look, at: Place, scale: f32) -> Ev {
    Ev::Fx { look, at, scale }
}

/// `spool` do original: som subindo de tom enquanto a arma carrega.
fn spool(out: &mut Vec<Ev>, t: i32, from: i32, fire: i32, every: i32, ev: &'static str, p0: f32, p1: f32) {
    if t >= from && t < fire && (t - from) % every == 0 {
        let k = (t - from) as f32 / (fire - from).max(1) as f32;
        out.push(snd(ev, Place::Chest, 4.0, p0 + (p1 - p0) * k));
    }
}

/// Golpe pesado do original (`heavyBlow`): esfera, explosao, estrondo sonico, tremor.
fn heavy(at: Place, radius: f64, dmg: f32, knock: f64, stagger: f32, fx: f32) -> Ev {
    Ev::Blow(Blow { at, radius: radius * S, dmg, melee: true, knock, stagger, balance: 0, bleed: 2.5, heavy: true, fx, fx_miss: fx, force: 1.7 })
}

// ---- inicio (som e mensagem de quando a acao comeca) -----------------------------------------

/// Eventos do tick 0 da arma.
pub fn begin_weapon(w: Weapon) -> Vec<Ev> {
    use ev::*;
    match w {
        Weapon::PlasmaCannon => vec![snd(JAEGER_PLASMA_CHARGE, Place::Chest, 5.0, 0.8), Ev::Say(say::PLASMA)],
        Weapon::MissileSalvo => vec![snd(JAEGER_SERVO, Place::Chest, 5.0, 0.7), Ev::Say(say::LAUNCHER_OPEN)],
        Weapon::PlasmaRepeater => vec![snd(JAEGER_SERVO, Place::Chest, 5.0, 1.1), Ev::Say(say::CANNONS_SPIN)],
        Weapon::ArcCannon => vec![snd(JAEGER_PLASMA_CHARGE, Place::Chest, 5.0, 0.6), Ev::Say(say::SHOULDERS_UP)],
        Weapon::Incinerator => vec![snd(JAEGER_SERVO, Place::Chest, 6.0, 0.5), Ev::Say(say::TURBINES)],
        Weapon::Harpoon => vec![snd(JAEGER_SERVO, Place::Chest, 5.0, 0.6), Ev::Say(say::HARPOON_ARMED)],
    }
}

/// Eventos do tick 0 do especial.
pub fn begin_special(s: Special) -> Vec<Ev> {
    use ev::*;
    match s {
        Special::ElbowRocket => vec![snd(JAEGER_ROCKET, Place::Chest, 6.0, 0.9), Ev::Say(say::ELBOW)],
        Special::ChainSword => vec![snd(JAEGER_BLADE, Place::Chest, 4.0, 0.9), Ev::Say(say::CHAIN)],
        Special::StingBlades => vec![snd(JAEGER_BLADE, Place::Chest, 8.0, 0.7), Ev::Say(say::BLADES_OUT)],
        Special::Thundercloud => vec![snd(JAEGER_SERVO, Place::Chest, 7.0, 0.9), Ev::Say(say::THUNDER_FORM)],
        Special::TeslaFist => vec![snd(JAEGER_TESLA, Place::Chest, 7.0, 0.5), Ev::Say(say::TESLA_CHARGING)],
        Special::IonCannon => vec![snd(JAEGER_PLASMA_CHARGE, Place::Chest, 8.0, 0.5), Ev::Say(say::ION_CHARGING)],
        Special::DrillFist => vec![snd(JAEGER_SERVO, Place::Chest, 8.0, 1.2), Ev::Say(say::DRILL_UP)],
    }
}

// ---- armas -----------------------------------------------------------------------------------

/// O que a arma faz no tick `t` (ticks de acao). `fire` = tick do disparo, `last` = duracao.
pub fn weapon_events(w: Weapon, t: i32, fire: i32, last: i32) -> Vec<Ev> {
    use ev::*;
    let mut out = Vec::new();
    match w {
        // Gipsy Danger: Plasma Caster no braco direito. Um feixe so, pesado, que abre buraco.
        Weapon::PlasmaCannon => {
            let muzzle = Place::Model(-16.0, -34.0, -33.0);
            if t == fire {
                out.push(Ev::Beam(Beam {
                    from: muzzle,
                    length: 80.0 * S,
                    aim: 80.0 * S,
                    fit: Some(4.0 * S),
                    width: 2.2 * S,
                    dmg: 70.0 * crate::giant::WEAPON_POWER,
                    stagger: 35.0,
                    bleed: 1.6,
                    burn: 0,
                    look: BeamLook::Plasma,
                    visual_only: false,
                    blast: 3.0 * crate::giant::WEAPON_BLAST,
                    lance: true,
                }));
                out.push(snd(JAEGER_PLASMA_FIRE, muzzle, 9.0, 0.7 / crate::giant::WEAPON_BLAST.sqrt()));
                out.push(snd(EXPLOSION, muzzle, 7.0, 0.8));
                out.push(Ev::Shake(1.4));
            } else if t > fire && t <= fire + 3 {
                out.push(Ev::Beam(Beam {
                    from: muzzle,
                    length: 80.0 * S,
                    aim: 80.0 * S,
                    fit: Some(4.0 * S),
                    width: (2.2 - (t - fire) as f64 * 0.4) * S,
                    dmg: 0.0,
                    stagger: 0.0,
                    bleed: 0.0,
                    burn: 0,
                    look: BeamLook::Plasma,
                    visual_only: true,
                    blast: 0.0,
                    lance: false,
                }));
            }
        }
        // Striker Eureka: lancador no peito, salva de 6 misseis teleguiados (um a cada 3 ticks).
        Weapon::MissileSalvo => {
            spool(&mut out, t, 4, fire, 3, JAEGER_SERVO, 1.3, 2.0);
            if t == fire - 2 {
                out.push(Ev::Say(say::TARGET_LOCKED));
            }
            if t >= fire && t < fire + 18 && (t - fire) % 3 == 0 {
                let index = (t - fire) / 3;
                let left = index % 2 == 0;
                let muzzle = Place::Model(if left { 8.0 } else { -8.0 }, -31.0, -9.0);
                out.push(Ev::Shot(ShotSpec { from: muzzle, kind: ShotKind::Missile, speed: 2.4, dmg: 22.0 * crate::giant::WEAPON_POWER, splash: 0.0, radius: 3.2 * S, side: if left { -1.0 } else { 1.0 }, scale: S as f32 }));
                out.push(snd(JAEGER_MISSILE, muzzle, 7.0, 0.7 + index as f32 * 0.05));
                out.push(fx(Look::Thrust(Jet::Down), muzzle, 1.6));
                out.push(fx(Look::Smoke, muzzle, 1.0));
                out.push(Ev::Shake(0.5));
            }
        }
        // Crimson Typhoon: Plasmacaster de repeticao, 3 raios por gatilho (pente de 12).
        Weapon::PlasmaRepeater => {
            spool(&mut out, t, 1, fire, 2, JAEGER_SERVO, 1.2, 1.9);
            for i in 0..3 {
                if t == fire + 2 * i {
                    let left = i == 1;
                    let muzzle = Place::Model(if left { 16.0 } else { -16.0 }, -34.0, -33.0);
                    out.push(Ev::Shot(ShotSpec { from: muzzle, kind: ShotKind::Bolt, speed: 4.2, dmg: 20.0, splash: 6.0, radius: 1.8 * S, side: 0.0, scale: S as f32 * 0.8 }));
                    out.push(fx(Look::GiantShot { aim: 60.0, reach: 6.0 }, muzzle, 0.35));
                    out.push(snd(JAEGER_PLASMA_FIRE, muzzle, 5.0, 1.2 + i as f32 * 0.08));
                    out.push(Ev::Shake(0.35));
                }
            }
        }
        // Coyote Tango: canhoes de ombro (morteiros). Arco entre os dois, depois dois tiros pesados.
        Weapon::ArcCannon => {
            spool(&mut out, t, 6, fire, 4, JAEGER_PLASMA_CHARGE, 0.55, 1.1);
            if t >= 9 && t < fire && t % 3 == 0 {
                out.push(fx(Look::ShoulderArc, Place::Model(-14.0, -42.5, -12.0), 1.2));
            }
            if t == fire - 2 {
                out.push(Ev::Say(say::CANNONS_FIRE));
            }
            if t == fire || t == fire + 3 {
                let muzzle = if t == fire { Place::Model(-14.0, -42.5, -12.0) } else { Place::Model(14.0, -42.5, -12.0) };
                out.push(Ev::Shot(ShotSpec { from: muzzle, kind: ShotKind::Mortar, speed: 3.0, dmg: 150.0, splash: 60.0, radius: 5.0 * S * 0.8, side: 0.0, scale: S as f32 }));
                out.push(fx(Look::GiantShot { aim: 60.0, reach: 8.0 }, muzzle, 0.7));
                out.push(fx(Look::Blast, muzzle, 0.8));
                out.push(fx(Look::Thrust(Jet::Aim), muzzle, 2.0));
                out.push(snd(EXPLOSION, muzzle, 10.0, 0.8));
                out.push(snd(JAEGER_PLASMA_FIRE, muzzle, 8.0, 0.6));
                out.push(Ev::Shake(1.4));
            }
        }
        // Cherno Alpha: Incinerator (lanca-chamas). Jato continuo que poe fogo.
        Weapon::Incinerator => {
            let origin = Place::Model(0.0, -36.0, -9.0);
            spool(&mut out, t, 1, fire, 3, JAEGER_SERVO, 0.45, 0.9);
            if t == fire {
                out.push(fx(Look::Blast, origin, 0.7));
                out.push(snd(JAEGER_FLAME, origin, 9.0, 0.6));
                out.push(snd(EXPLOSION, origin, 6.0, 0.7));
                out.push(Ev::Say(say::BURN));
            }
            if t >= fire && t < last - 4 {
                let hurts = t % 3 == 0;
                if t % 2 == 0 || hurts {
                    out.push(Ev::Beam(Beam {
                        from: origin,
                        length: 24.0 * S,
                        aim: 26.0 * S,
                        fit: None,
                        width: 3.4 * S,
                        dmg: if hurts { 9.0 * crate::giant::WEAPON_POWER } else { 0.0 },
                        stagger: if hurts { 4.0 } else { 0.0 },
                        bleed: 0.0,
                        burn: if hurts { 160 } else { 0 },
                        look: BeamLook::Flame,
                        visual_only: !hurts,
                        blast: 0.0,
                        lance: false,
                    }));
                }
                if t % 6 == 0 {
                    out.push(snd(JAEGER_FLAME, origin, 7.0, 0.55));
                    out.push(Ev::Scorch(origin));
                }
            }
        }
        // Horizon Brave: arpao. Fisga, puxa o Kaiju por 3 s e deixa ele lento.
        Weapon::Harpoon => {
            spool(&mut out, t, 2, fire, 4, JAEGER_SERVO, 0.6, 1.0);
            if t == fire {
                let origin = Place::Model(-10.5, -43.0, -12.0);
                out.push(Ev::Harpoon { length: 60.0 * S, dmg: 24.0 * crate::giant::WEAPON_POWER });
                out.push(snd(JAEGER_MISSILE, origin, 9.0, 0.5));
                out.push(snd(JAEGER_BLADE, origin, 8.0, 0.5));
                out.push(Ev::Shake(1.0));
            }
        }
    }
    out
}

// ---- especiais -------------------------------------------------------------------------------

/// O que o especial faz no tick `t`. `impact` e `duration` ja com o preparo do modo gigante.
pub fn special_events(s: Special, t: i32, impact: i32, duration: i32) -> Vec<Ev> {
    use ev::*;
    let mut out = Vec::new();
    let power = s.power();
    match s {
        // Gipsy Danger: soco com foguete no cotovelo. Dano enorme, joga o Kaiju longe.
        Special::ElbowRocket => {
            if t == impact - 5 {
                out.push(fx(Look::Thrust(Jet::Back), Place::Model(-17.0, -18.0, 8.0), 3.0));
                out.push(fx(Look::SonicBoom, Place::Model(-17.0, -18.0, 10.0), 2.5));
                out.push(snd(JAEGER_THRUSTER, Place::Chest, 8.0, 0.8));
            }
            if t == impact {
                out.push(heavy(Place::Fist(1.5 * S), 4.2, 2.3 * 2.4, 3.2, 90.0, 3.8));
                out.push(Ev::Shake(2.2));
            }
        }
        // Gipsy Danger: espadas de corrente. Um corte em leque que faz o Kaiju sangrar.
        Special::ChainSword => {
            if t == impact {
                out.push(Ev::Cone(Cone { reach: 9.0 * S, half: 70.0, dmg: 1.9 * 2.4, knock: 1.4, stagger: 60.0, bleed: 2.0 }));
                out.push(snd(JAEGER_BLADE, Place::Fist(0.0), 6.0, 0.8));
                out.push(Ev::Shake(1.2));
            }
        }
        // Striker Eureka: Sting-Blades. 5 cortes rapidos e um corte cruzado final.
        Special::StingBlades => {
            if t == 7 {
                out.push(snd(JAEGER_BLADE, Place::Fist(0.0), 8.0, 1.1));
                out.push(fx(Look::Particles { kind: "minecraft:electric_spark", count: 30, spread: 2.0, speed: 0.4 }, Place::Fist(0.0), 1.0));
            }
            for i in 0..5 {
                if t == impact + 5 * i {
                    out.push(Ev::Blow(Blow {
                        at: Place::Fist(0.0),
                        radius: 3.8 * S + REACH_EXTRA * 0.35,
                        dmg: 0.63 * 2.4 * power,
                        melee: true,
                        knock: 0.6,
                        stagger: 16.0,
                        balance: 0,
                        bleed: 1.4,
                        heavy: false,
                        fx: 0.9,
                        fx_miss: 0.0,
                        force: 0.8,
                    }));
                    out.push(snd(JAEGER_SWING, Place::Fist(0.0), 6.0, 1.0 + i as f32 * 0.08));
                    out.push(Ev::Shake(0.6));
                }
            }
            if t == impact + 28 {
                out.push(heavy(Place::Fist(S), 4.4, 1.6 * 2.4 * power, 2.4, 70.0, 3.0));
                out.push(fx(Look::CrossCut, Place::Fist(S), 1.0));
                out.push(snd(JAEGER_BLADE, Place::Fist(S), 10.0, 0.6));
                out.push(Ev::Say(say::CROSS_CUT));
            }
        }
        // Crimson Typhoon: Thundercloud Formation. Laminas girando, dano continuo e um golpe final.
        Special::Thundercloud => {
            spool(&mut out, t, 2, impact, 3, JAEGER_SERVO, 1.0, 2.0);
            if t < impact && t % 4 == 0 {
                out.push(fx(Look::Particles { kind: "minecraft:electric_spark", count: 14, spread: 1.2 * S as f32, speed: 0.5 }, Place::Fist(0.0), 1.0));
            }
            let last_cut = duration - 12;
            if t >= impact && t <= last_cut && (t - impact) % 5 == 0 {
                out.push(Ev::Ring(Ring {
                    reach: 5.5 * S,
                    grow: 1.0,
                    dmg: 0.7 * 2.4 * power,
                    melee: true,
                    knock: 0.5,
                    stagger: 10.0,
                    balance: 0,
                    bleed: 1.0,
                    ground_ahead: None,
                }));
                out.push(fx(Look::BladeRing, Place::Center, 1.0));
                out.push(snd(JAEGER_SWING, Place::Center, 7.0, 1.0 + (t - impact) as f32 * 0.01));
                out.push(Ev::Shake(0.35));
            }
            if t == last_cut + 4 {
                out.push(Ev::Ring(Ring {
                    reach: 5.5 * S,
                    grow: 1.3,
                    dmg: 1.4 * 2.4 * power,
                    melee: true,
                    knock: 2.0,
                    stagger: 40.0,
                    balance: 30,
                    bleed: 1.6,
                    ground_ahead: None,
                }));
                out.push(fx(Look::BoomRing, Place::Center, 2.0));
                out.push(snd(JAEGER_IMPACT, Place::Center, 10.0, 0.6));
                out.push(snd(EXPLOSION, Place::Center, 8.0, 0.8));
                out.push(Ev::Shake(1.8));
                out.push(Ev::Say(say::THUNDER));
            }
        }
        // Cherno Alpha: Tesla Fist. Carrega, soca e descarrega: arcos em tudo em volta e o Kaiju
        // fica tonto (atordoado).
        Special::TeslaFist => {
            if t >= 6 && t < impact && t % 3 == 0 {
                out.push(fx(Look::Arcs, Place::Fist(0.0), 0.6 + 0.6 * t as f32 / impact as f32));
            }
            if t >= 6 && t < impact && t % 8 == 0 {
                out.push(snd(JAEGER_TESLA, Place::Fist(0.0), 5.0, 0.5 + 0.5 * t as f32 / impact as f32));
            }
            if t == impact - 8 {
                out.push(Ev::Say(say::TESLA_CHARGED));
            }
            if t == impact {
                out.push(heavy(Place::Fist(0.0), 3.8, 1.6 * 2.4 * power, 1.8, 90.0, 3.0));
                out.push(Ev::Tesla { radius: 14.0 * S, stagger: 30.0, balance: 36 });
                out.push(fx(Look::Lightning, Place::Fist(0.0), 1.0));
                out.push(snd(JAEGER_TESLA, Place::Fist(0.0), 10.0, 0.7));
                out.push(Ev::Say(say::DISCHARGE));
                out.push(Ev::Shake(2.2));
            }
            if t > impact && t <= impact + 14 && t % 2 == 0 {
                out.push(fx(Look::Arcs, Place::Fist(0.0), 1.1));
            }
        }
        // Coyote Tango: Ion Cannon dos pulsos. Feixe continuo por quase 1 s.
        Special::IonCannon => {
            spool(&mut out, t, 10, impact, 6, JAEGER_PLASMA_CHARGE, 0.5, 1.4);
            if t == impact - 6 {
                out.push(Ev::Say(say::ION_FIRING));
            }
            let beam_end = duration - 6;
            if t >= impact && t < beam_end {
                out.push(Ev::Beam(Beam {
                    from: Place::Model(0.0, -30.0, -10.0),
                    length: 110.0 * S,
                    aim: 110.0 * S,
                    fit: Some(4.0 * S),
                    width: 2.4 * S,
                    dmg: 21.6 * power,
                    stagger: 8.0,
                    bleed: if t % 3 == 0 { 1.2 } else { 0.0 },
                    burn: 0,
                    look: BeamLook::Ion,
                    visual_only: false,
                    blast: if t == impact { 3.0 } else if t % 2 == 0 { 1.4 } else { 0.0 },
                    lance: (t - impact) % 4 == 0,
                }));
                if t == impact {
                    out.push(snd(JAEGER_PLASMA_FIRE, Place::Fist(0.0), 12.0, 0.5));
                    out.push(snd(EXPLOSION, Place::Fist(0.0), 10.0, 0.6));
                    out.push(Ev::Shake(1.8));
                } else if t % 2 == 0 {
                    out.push(Ev::Shake(0.4));
                }
                if (t - impact) % 4 == 0 && t != impact {
                    out.push(snd(JAEGER_PLASMA_FIRE, Place::Fist(0.0), 6.0, 0.45));
                }
            }
        }
        // Horizon Brave: punhos de broca. 9 perfuracoes seguidas e um golpe final que atravessa.
        Special::DrillFist => {
            spool(&mut out, t, 1, impact, 2, JAEGER_SERVO, 1.0, 2.0);
            if t < impact && t % 3 == 0 {
                out.push(fx(Look::Particles { kind: "minecraft:crit", count: 8, spread: 0.6 * S as f32, speed: 0.4 }, Place::Fist(0.0), 1.0));
            }
            if t >= impact && t < impact + 27 && (t - impact) % 3 == 0 {
                out.push(Ev::Blow(Blow {
                    at: Place::Fist(S),
                    radius: 3.6 * S + REACH_EXTRA * 0.3,
                    dmg: 0.55 * 2.4 * power,
                    melee: true,
                    knock: 0.2,
                    stagger: 12.0,
                    balance: 0,
                    bleed: 1.6,
                    heavy: false,
                    fx: 1.0,
                    fx_miss: 0.6,
                    force: 0.0,
                }));
                out.push(fx(Look::Particles { kind: "minecraft:electric_spark", count: 24, spread: S as f32, speed: 0.8 }, Place::Fist(S), 1.0));
                out.push(snd(JAEGER_SERVO, Place::Fist(S), 7.0, 1.2 + (t - impact) as f32 * 0.025));
                out.push(Ev::Shake(0.5));
            }
            if t == impact + 27 {
                out.push(heavy(Place::Fist(S), 4.0, 1.4 * 2.4 * power, 2.2, 60.0, 3.0));
                out.push(Ev::Say(say::BROKE_THROUGH));
            }
        }
    }
    out
}

/// Tremor do piloto do original (0..3) para a escala do HUD (0..1).
pub fn shake01(v: f32) -> f32 {
    (v / 2.2).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jaeger;

    fn all_weapons() -> [Weapon; 6] {
        [Weapon::PlasmaCannon, Weapon::MissileSalvo, Weapon::Incinerator, Weapon::ArcCannon, Weapon::PlasmaRepeater, Weapon::Harpoon]
    }

    fn all_specials() -> [Special; 7] {
        [Special::ElbowRocket, Special::StingBlades, Special::Thundercloud, Special::TeslaFist, Special::IonCannon, Special::ChainSword, Special::DrillFist]
    }

    fn var(w: Weapon) -> &'static jaeger::Variant {
        crate::stats::JAEGERS.iter().map(|s| jaeger::variant(s.id)).find(|v| v.weapon == w).unwrap()
    }

    fn run_weapon(w: Weapon) -> Vec<(i32, Ev)> {
        let v = var(w);
        let (dur, fire) = jaeger::action_timing(v, jaeger::WEAPON, false);
        let mut out = vec![];
        for t in 1..=dur {
            for e in weapon_events(w, t, fire, dur) {
                out.push((t, e));
            }
        }
        out
    }

    fn run_special(s: Special) -> Vec<(i32, Ev)> {
        let (dur, imp) = s.giant_timing();
        let mut out = vec![];
        for t in 1..=dur {
            for e in special_events(s, t, imp, dur) {
                out.push((t, e));
            }
        }
        out
    }

    #[test]
    fn salva_do_striker_tem_6_misseis() {
        let shots: Vec<_> = run_weapon(Weapon::MissileSalvo).into_iter().filter(|(_, e)| matches!(e, Ev::Shot(s) if s.kind == ShotKind::Missile)).collect();
        assert_eq!(shots.len(), 6);
        // Um a cada 3 ticks, alternando os lados.
        for w in shots.windows(2) {
            assert_eq!(w[1].0 - w[0].0, 3);
        }
        let sides: Vec<f64> = shots.iter().map(|(_, e)| if let Ev::Shot(s) = e { s.side } else { 0.0 }).collect();
        assert_eq!(sides, vec![-1.0, 1.0, -1.0, 1.0, -1.0, 1.0]);
    }

    #[test]
    fn plasmacaster_do_crimson_solta_3_raios_e_coyote_2_tiros_de_ombro() {
        let bolts = run_weapon(Weapon::PlasmaRepeater).iter().filter(|(_, e)| matches!(e, Ev::Shot(s) if s.kind == ShotKind::Bolt)).count();
        assert_eq!(bolts, 3);
        let mortars = run_weapon(Weapon::ArcCannon).iter().filter(|(_, e)| matches!(e, Ev::Shot(s) if s.kind == ShotKind::Mortar)).count();
        assert_eq!(mortars, 2);
    }

    #[test]
    fn plasma_caster_do_gipsy_e_um_feixe_pesado() {
        let beams: Vec<_> = run_weapon(Weapon::PlasmaCannon).into_iter().filter_map(|(_, e)| if let Ev::Beam(b) = e { Some(b) } else { None }).collect();
        let hits: Vec<_> = beams.iter().filter(|b| !b.visual_only).collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].dmg, 70.0 * 3.0, "70 x poder do gigante");
        assert!(hits[0].blast > 0.0);
        assert!(beams.len() > 1, "feixe some aos poucos");
    }

    #[test]
    fn incinerator_poe_fogo_varias_vezes() {
        let burns: Vec<_> = run_weapon(Weapon::Incinerator).into_iter().filter_map(|(_, e)| if let Ev::Beam(b) = e { Some(b) } else { None }).filter(|b| b.burn > 0).collect();
        assert!(burns.len() >= 8, "{}", burns.len());
        assert!(burns.iter().all(|b| b.look == BeamLook::Flame && b.dmg > 0.0));
    }

    #[test]
    fn arpao_dispara_uma_vez() {
        let n = run_weapon(Weapon::Harpoon).iter().filter(|(_, e)| matches!(e, Ev::Harpoon { .. })).count();
        assert_eq!(n, 1);
    }

    #[test]
    fn todo_especial_bate_e_tem_som_e_mensagem() {
        for s in all_specials() {
            let evs = run_special(s);
            let hits = evs.iter().filter(|(_, e)| matches!(e, Ev::Blow(_) | Ev::Cone(_) | Ev::Ring(_) | Ev::Beam(Beam { visual_only: false, .. }))).count();
            assert!(hits >= 1, "{s:?} nao bate");
            assert!(evs.iter().any(|(_, e)| matches!(e, Ev::Sound { .. })), "{s:?} sem som");
            assert!(!begin_special(s).is_empty());
            for (_, e) in &evs {
                if let Ev::Sound { ev, .. } = e {
                    assert!(crate::fx::ev::ALL.contains(ev), "{ev}");
                }
                if let Ev::Say(i) = e {
                    assert!((*i as usize) < MSGS.len());
                }
            }
        }
        for w in all_weapons() {
            for (_, e) in run_weapon(w).iter().chain(begin_weapon(w).iter().map(|e| (0, *e)).collect::<Vec<_>>().iter()) {
                if let Ev::Sound { ev, .. } = e {
                    assert!(crate::fx::ev::ALL.contains(ev), "{ev}");
                }
            }
        }
    }

    #[test]
    fn cortes_e_golpes_iguais_ao_original() {
        let count = |s: Special| run_special(s).iter().filter(|(_, e)| matches!(e, Ev::Blow(_))).count();
        assert_eq!(count(Special::StingBlades), 6, "5 cortes + corte cruzado");
        assert_eq!(count(Special::DrillFist), 10, "9 perfuracoes + golpe final");
        assert_eq!(count(Special::ElbowRocket), 1);
        assert_eq!(count(Special::TeslaFist), 1);
        let rings = run_special(Special::Thundercloud).iter().filter(|(_, e)| matches!(e, Ev::Ring(_))).count();
        assert!(rings >= 6, "Thundercloud e dano continuo: {rings}");
        let ion = run_special(Special::IonCannon).iter().filter(|(_, e)| matches!(e, Ev::Beam(b) if !b.visual_only)).count();
        assert!(ion >= 10, "Ion Cannon e feixe continuo: {ion}");
        let tesla = run_special(Special::TeslaFist).iter().filter(|(_, e)| matches!(e, Ev::Tesla { balance, .. } if *balance > 0)).count();
        assert_eq!(tesla, 1, "Tesla atordoa");
        let chain: Vec<_> = run_special(Special::ChainSword).into_iter().filter_map(|(_, e)| if let Ev::Cone(c) = e { Some(c) } else { None }).collect();
        assert_eq!(chain.len(), 1);
        assert!(chain[0].bleed >= 2.0, "Chain Sword faz sangrar");
    }

    #[test]
    fn golpes_acontecem_dentro_da_acao() {
        for s in all_specials() {
            let (dur, imp) = s.giant_timing();
            assert!(imp < dur);
            for (t, _) in run_special(s) {
                assert!(t <= dur, "{s:?} evento fora da acao em {t}");
            }
        }
        for w in all_weapons() {
            let v = var(w);
            let (dur, _) = jaeger::action_timing(v, jaeger::WEAPON, false);
            let last_shot = run_weapon(w).iter().filter(|(_, e)| matches!(e, Ev::Shot(_) | Ev::Beam(_) | Ev::Harpoon { .. })).map(|(t, _)| *t).max().unwrap();
            assert!(last_shot <= dur, "{w:?}: ultimo tiro {last_shot} depois do fim {dur}");
        }
    }

    #[test]
    fn mensagens_validas() {
        assert!(MSGS.len() > say::REPAIRED as usize);
        assert!(MSGS.iter().skip(1).all(|(m, c)| !m.is_empty() && *c <= 3));
    }
}

#[cfg(test)]
mod tests_destruicao {
    use super::*;

    #[test]
    fn incinerador_queima_o_chao_a_cada_6_ticks() {
        let has = |t: i32| weapon_events(Weapon::Incinerator, t, 12, 60).iter().any(|e| matches!(e, Ev::Scorch(_)));
        assert!(has(18) && has(24));
        assert!(!has(19) && !has(6));
    }
}
