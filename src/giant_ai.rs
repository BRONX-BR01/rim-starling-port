//! A parte do `GiantKaiju` / `*3xEntity` que decide os ataques: as tabelas `GIANT_ATTACKS`, o
//! `canUseAttack` (rugido e SIGHT fora do sorteio, ataques que precisam de um membro, o agarrao
//! que so pega Jaeger, as regras de cada especie), o `attackPreference` e a `Spec` dos membros.

use crate::attacks::{self, Attack};
use crate::giant_attacks as ga;

/// `GiantKaiju.Limb`: um membro que pode ser arrancado.
#[derive(Clone, Copy, Debug)]
pub struct Limb {
    /// Bit em `lostParts`.
    pub bit: i32,
    /// Caixas (`PARTS`) que contam como golpe no membro.
    pub struck: &'static [usize],
    /// Caixas que somem com ele.
    pub goes: &'static [usize],
    /// Onde o pedaco aparece (direita, frente, altura) e para onde e jogado.
    pub right: f64,
    pub forward: f64,
    pub up: f64,
    pub throw_right: f64,
    pub throw_forward: f64,
    pub said: &'static str,
}

const fn limb(bit: i32, struck: &'static [usize], goes: &'static [usize], right: f64, forward: f64, up: f64, throw_right: f64, throw_forward: f64, said: &'static str) -> Limb {
    Limb { bit, struck, goes, right, forward, up, throw_right, throw_forward, said }
}

/// A parte da `GiantKaiju.Spec` que decide ataques e membros.
#[derive(Debug)]
pub struct GSpec {
    pub id: &'static str,
    pub limbs: &'static [Limb],
    /// `limbSource` (bits das partes desenhadas no pedaco cortado).
    pub limb_source: i32,
    /// `needs`: (id do ataque, bits que nao podem estar perdidos).
    pub needs: &'static [(i32, i32)],
    /// `armHold`: o agarrao que pode arrancar o braco (so contra Jaeger; preferido 5x quando da).
    pub arm_attack: i32,
    pub roar: i32,
    pub sight: i32,
    /// `reach(strike, range)`: `rangeExtra` soma no alcance maximo de cada ataque.
    pub range_extra: f64,
}

/// `limbTakes`, `limbFrom`, `limbsAtMost`, `limbChance` (padroes da `Spec`, ninguem muda).
pub const LIMB_TAKES: f32 = 90.0;
pub const LIMB_FROM: f32 = 0.6;
pub const LIMBS_AT_MOST: u32 = 1;
pub const LIMB_CHANCE: f32 = 0.5;

pub fn spec(id: &str) -> Option<&'static GSpec> {
    Some(match id {
        "karloff" => {
            static S: GSpec = GSpec {
                id: "karloff",
                limbs: &[
                    limb(1, &[6, 8], &[8], -9.3, 7.5, 18.0, -1.0, 0.0, "You took its arm!"),
                    limb(2, &[7, 9], &[9], 9.3, 7.5, 18.0, 1.0, 0.0, "You took its arm!"),
                ],
                limb_source: 1536,
                needs: &[(4, 2), (6, 1)],
                arm_attack: -1,
                roar: 5,
                sight: 7,
                range_extra: 5.0,
            };
            &S
        }
        "spineback" => {
            static S: GSpec = GSpec {
                id: "spineback",
                limbs: &[
                    limb(1, &[6, 8], &[8], -10.3, 10.5, 16.0, -1.0, 0.0, "You took its arm!"),
                    limb(2, &[7, 9], &[9], 10.3, 10.5, 16.0, 1.0, 0.0, "You took its arm!"),
                ],
                limb_source: 1792,
                needs: &[(1, 2), (6, 1)],
                arm_attack: -1,
                roar: 5,
                sight: 7,
                range_extra: 6.0,
            };
            &S
        }
        "scunner" => {
            static S: GSpec = GSpec {
                id: "scunner",
                limbs: &[
                    limb(1, &[7, 9], &[9], -12.0, 10.0, 22.0, -1.0, 0.0, "You took its arm!"),
                    limb(2, &[8, 10], &[10], 12.0, 10.0, 22.0, 1.0, 0.0, "You took its arm!"),
                    limb(4, &[5], &[5], -15.0, 10.0, 45.0, -1.0, 0.5, "You broke off one of its horns!"),
                ],
                limb_source: 1024,
                needs: &[(1, 2), (5, 1), (2, 3)],
                arm_attack: 3,
                roar: 4,
                sight: 6,
                range_extra: 6.0,
            };
            &S
        }
        "raiju" => {
            static S: GSpec = GSpec {
                id: "raiju",
                limbs: &[
                    limb(1, &[5], &[], 3.0, 38.0, 20.0, 1.0, 1.0, "You tore off one of its mandibles!"),
                    limb(2, &[12, 13], &[13], 0.0, -50.0, 21.0, 0.0, -1.0, "You took the end of its tail!"),
                ],
                limb_source: 768,
                needs: &[(4, 2)],
                arm_attack: 3,
                roar: 5,
                sight: 6,
                range_extra: 6.0,
            };
            &S
        }
        "otachi" => {
            static S: GSpec = GSpec {
                id: "otachi",
                limbs: &[
                    limb(1, &[4], &[], 0.0, 18.0, 27.0, 0.0, 1.0, "You tore out its acid sac!"),
                    limb(2, &[13, 14], &[14], 0.0, -30.0, 48.0, 0.0, -1.0, "You took its tail claw!"),
                ],
                limb_source: 512,
                needs: &[(2, 1), (3, 2)],
                arm_attack: 8,
                roar: 5,
                sight: 7,
                range_extra: 6.0,
            };
            &S
        }
        "leatherback" => {
            static S: GSpec = GSpec {
                id: "leatherback",
                limbs: &[
                    limb(1, &[7, 9, 11], &[9, 11], -16.5, 11.0, 13.0, -1.0, 0.0, "You took its arm!"),
                    limb(2, &[8, 10, 12], &[10, 12], 16.5, 11.0, 13.0, 1.0, 0.0, "You took its arm!"),
                    limb(4, &[4], &[], 0.0, 6.5, 40.0, 0.0, -0.6, "Its EMP organ is ruptured! No more pulses!"),
                ],
                limb_source: 256,
                needs: &[(1, 2), (6, 1), (2, 3), (8, 3), (3, 4)],
                arm_attack: 8,
                roar: 5,
                sight: 7,
                range_extra: 6.0,
            };
            &S
        }
        "slattern" => {
            static S: GSpec = GSpec {
                id: "slattern",
                limbs: &[
                    limb(1, &[14], &[14], -8.0, -28.0, 46.0, -1.0, -1.0, "You took one of its tails!"),
                    limb(2, &[6], &[], -6.0, 66.0, 56.0, -1.0, 0.5, "You broke its crown!"),
                ],
                limb_source: 1280,
                needs: &[],
                arm_attack: 7,
                roar: 5,
                sight: 6,
                range_extra: -2.0,
            };
            &S
        }
        "knifehead" => {
            static S: GSpec = GSpec {
                id: "knifehead",
                limbs: &[
                    limb(1, &[3, 5, 7], &[5, 7], -14.5, 14.0, 15.0, -1.0, 0.0, "You took its arm!"),
                    limb(2, &[4, 6, 8], &[6, 8], 14.5, 14.0, 15.0, 1.0, 0.0, "You took its arm!"),
                    limb(4, &[15, 16, 17, 18, 19], &[17, 18, 19], 0.0, -27.0, 18.0, 0.0, -1.0, "You took its tail!"),
                ],
                limb_source: 0,
                needs: &[(1, 2), (7, 1), (11, 3)],
                arm_attack: 11,
                roar: 6,
                sight: 10,
                range_extra: 7.5,
            };
            &S
        }
        _ => return None,
    })
}

/// O estado do `GiantKaiju` e da `*3xEntity` que o servidor guarda por Kaiju.
#[derive(Clone, Debug, Default)]
pub struct GiantMob {
    /// `sighted` / `noFoeFor`: o SIGHT so uma vez por caca (volta depois de 300 ticks sem alvo).
    pub sighted: bool,
    pub no_foe_for: i32,
    /// `roaredAtTarget`: ruge uma vez a cada furia.
    pub roared: bool,
    /// `lostParts`.
    pub lost: i32,
    pub limb_wounds: [f32; 3],
    /// `healthSeen` (-1 = ainda nao viu).
    pub health_seen: Option<f32>,
    /// `limbToLose`: sorteado ao nascer (`limbChance`).
    pub limb_to_lose: bool,
    pub gore_spent: bool,
    pub gore_aim: Option<[f64; 3]>,
    pub carry_spent: bool,
    pub called: bool,
    pub fell_once: bool,
    /// Ja recuou para a agua (`hasFallenBack`); o port nao tem a retirada, fica falso.
    pub fallen_back: bool,
    /// `pounceTo` / `pounceClock` do Leatherback.
    pub pounce_to: Option<[f64; 3]>,
    /// Otachi: voando, ticks de voo e no chao, alvo do mergulho, Jaeger levado e de onde.
    pub flying: bool,
    pub flight_ticks: i32,
    pub grounded_ticks: i32,
    pub dive_target: Option<[f64; 3]>,
    pub carrying: Option<u32>,
    pub carry_from: Option<[f64; 3]>,
    /// Slattern: Jaeger erguido pela garganta.
    pub lifted: Option<u32>,
    /// `growlIn`: proximo rosnado da caca.
    pub growl_in: i32,
    /// Otachi voando: velocidade 3D (`deltaMovement`) e se bateu em algo no ultimo tick
    /// (`verticalCollision || horizontalCollision`).
    pub fly_vel: [f64; 3],
    pub collided: bool,
    /// Onde fica o Jaeger carregado/erguido neste tick (`holdPoint` / `carriedAt`).
    pub hold_point: Option<[f64; 3]>,
    /// Uma lamina cortou quem carrega (`cutAt`): o Jaeger que cortou.
    pub cut_by: Option<u32>,
    /// O ultimo golpe de Jaeger: onde pegou, quem e se foi de lamina (para os membros).
    pub struck: Option<(Option<[f64; 3]>, Option<u32>, bool)>,
}

/// `GIANT_ATTACKS` de cada especie (sem a guarda: ela so sobe como defesa, `considerGuard`).
pub fn giant_attacks(id: &str) -> Option<&'static [&'static Attack]> {
    use attacks as a;
    Some(match id {
        "karloff" => {
            static L: &[&Attack] = &[&a::karloff::BITE, &a::karloff::RAM, &a::karloff::TAIL, &a::karloff::CLAW, &a::karloff::ROAR, &a::karloff::CLAW_LEFT, &ga::karloff::SIGHT];
            L
        }
        "knifehead" => {
            static L: &[&Attack] = &[
                &a::knifehead::SLASH,
                &a::knifehead::BITE,
                &a::knifehead::STAB,
                &a::knifehead::CHARGE,
                &a::knifehead::TAIL,
                &a::knifehead::ROAR,
                &a::knifehead::SLASH_LEFT,
                &ga::knifehead::FEINT,
                &ga::knifehead::GORE,
                &ga::knifehead::SIGHT,
                &ga::knifehead::MAUL,
                &ga::knifehead::FALLEN,
                &ga::knifehead::RISE,
            ];
            L
        }
        "raiju" => {
            static L: &[&Attack] = &[&a::raiju::BITE, &a::raiju::MAUL, &a::raiju::LUNGE, &a::raiju::TAIL, &a::raiju::ROAR, &ga::raiju::SIGHT];
            L
        }
        "otachi" => {
            static L: &[&Attack] = &[&a::otachi::BITE, &a::otachi::ACID, &a::otachi::TAIL, &a::otachi::DIVE, &a::otachi::ROAR, &ga::otachi::SIGHT, &ga::otachi::CARRY];
            L
        }
        "leatherback" => {
            static L: &[&Attack] = &[
                &a::leatherback::SWIPE,
                &a::leatherback::SMASH,
                &a::leatherback::EMP,
                &a::leatherback::CHARGE,
                &a::leatherback::ROAR,
                &a::leatherback::SWIPE_LEFT,
                &ga::leatherback::SIGHT,
                &ga::leatherback::POUNCE,
            ];
            L
        }
        "scunner" => {
            static L: &[&Attack] = &[&a::scunner::HAYMAKER, &a::scunner::HAMMER, &a::scunner::RAM, &a::scunner::ROAR, &a::scunner::HAYMAKER_LEFT, &ga::scunner::SIGHT];
            L
        }
        "spineback" => {
            static L: &[&Attack] = &[&a::spineback::SLASH, &a::spineback::SPINES, &a::spineback::ROLL, &a::spineback::BITE, &a::spineback::ROAR, &a::spineback::SLASH_LEFT, &ga::spineback::SIGHT];
            L
        }
        "slattern" => {
            static L: &[&Attack] = &[&a::slattern::NECK, &a::slattern::TAILS, &a::slattern::STOMP, &a::slattern::SONIC, &a::slattern::ROAR, &ga::slattern::SIGHT, &ga::slattern::LIFT, &ga::slattern::CALL];
            L
        }
        _ => return None,
    })
}

/// `hitBoxes`: as partes que ainda estao no corpo (as de um membro perdido somem).
pub fn standing_parts(id: &str, lost: i32) -> Vec<crate::giant::Part> {
    let parts = crate::giant::kaiju_parts(id);
    let Some(s) = spec(id) else { return parts.to_vec() };
    let mut gone = vec![false; parts.len()];
    for l in s.limbs {
        if lost & l.bit != 0 {
            for &g in l.goes {
                if g < gone.len() {
                    gone[g] = true;
                }
            }
        }
    }
    parts.iter().zip(gone).filter(|(_, g)| !g).map(|(p, _)| *p).collect()
}

/// `limbNearest`: o membro (ainda no corpo) com a caixa mais perto do golpe, a menos de 18 blocos
/// (`324 = 18^2`). Empate: `coin` decide (o `nextBoolean` do original).
pub fn limb_nearest(id: &str, lost: i32, pos: [f64; 3], yaw: f32, at: [f64; 3], coin: &mut dyn FnMut() -> bool) -> Option<usize> {
    let s = spec(id)?;
    let boxes = crate::giant::place(crate::giant::kaiju_parts(id), pos, yaw);
    let mut best = None;
    let mut nearest = 324.0;
    for (i, l) in s.limbs.iter().enumerate() {
        if lost & l.bit != 0 {
            continue;
        }
        for &part in l.struck {
            let Some(b) = boxes.get(part) else { continue };
            let mut d = 0.0;
            for k in 0..3 {
                let c = at[k].clamp(b.min[k], b.max[k]);
                d += (at[k] - c) * (at[k] - c);
            }
            if d < nearest || (d == nearest && coin()) {
                nearest = d;
                best = Some(i);
            }
        }
    }
    best
}

/// `limbs`: depois de um golpe de Jaeger, a ferida soma no membro mais perto (lamina conta em
/// dobro). Devolve o bit do membro que caiu, se caiu: ferida >= 90, vida <= 60% e ainda nenhum
/// perdido (`limbsAtMost` 1).
pub fn wound_limb(gm: &mut GiantMob, id: &str, limb: usize, lost_hp: f32, blade: bool, health: f32, max: f32) -> Option<i32> {
    let s = spec(id)?;
    let l = s.limbs.get(limb)?;
    if limb >= gm.limb_wounds.len() {
        return None;
    }
    gm.limb_wounds[limb] += lost_hp * if blade { 2.0 } else { 1.0 };
    (gm.limb_wounds[limb] >= LIMB_TAKES && health <= max * LIMB_FROM && (gm.lost.count_ones()) < LIMBS_AT_MOST).then_some(l.bit)
}

/// O que `canUseAttack` precisa saber do gigante e do alvo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Can {
    /// `lostParts`.
    pub lost: i32,
    /// O alvo e um Jaeger.
    pub jaeger: bool,
    /// `gapTo(target)`: distancia da borda / tamanho.
    pub dist: f64,
    pub health: f32,
    pub max: f32,
    pub enraged: bool,
    pub fallen_back: bool,
    pub flying: bool,
    /// Ja usou (uma vez por vida): `goreSpent`, `carrySpent`, `called`.
    pub gore_spent: bool,
    pub carry_spent: bool,
    pub called: bool,
    pub fell_once: bool,
}

/// `canUseAttack` do gigante (o do `GiantKaiju` primeiro, depois o da `*3xEntity`, depois o da
/// especie normal).
pub fn can_use(s: &GSpec, a: &Attack, c: &Can) -> bool {
    // GiantKaiju.canUseAttack
    if a.id == s.roar || a.id == s.sight {
        return false;
    }
    if let Some(&(_, need)) = s.needs.iter().find(|(id, _)| *id == a.id) {
        if c.lost & need != 0 {
            return false;
        }
    }
    if a.id == s.arm_attack && !c.jaeger {
        return false;
    }
    let hp = c.health / c.max.max(1.0);
    match (s.id, a.id) {
        ("knifehead", 9) => !c.gore_spent && c.jaeger && (c.fell_once || c.fallen_back || hp <= 0.6),
        ("knifehead", 12 | 13) => false,
        ("knifehead", 8) => !c.enraged,
        ("otachi", 8) => !c.carry_spent && !c.flying && c.jaeger && (c.lost & 1 != 0 || c.fallen_back || hp <= 0.35),
        ("otachi", 3) if c.dist > 10.0 => false,
        // OtachiEntity.canUseAttack: o mergulho so voando; voando, so o acido.
        ("otachi", 4) => c.flying,
        ("otachi", _) if c.flying => a.id == 2,
        ("slattern", 8) => !c.called && hp <= 0.4,
        ("raiju", 3) if c.dist > 20.0 => false,
        ("scunner", 3) if c.dist > 24.0 => false,
        _ => true,
    }
}

/// `attackPreference` do gigante: o agarrao 5x quando pode arrancar o braco; o Knifehead que ja
/// caiu prefere o GORE (10).
pub fn preference(s: &GSpec, a: &Attack, arm_within: bool, fell_once: bool, usual: f32) -> f32 {
    let p = if a.id == s.arm_attack && arm_within { 5.0 * usual } else { usual };
    if s.id == "knifehead" && a.id == 9 && fell_once {
        return 10.0;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 8] = ["karloff", "spineback", "knifehead", "leatherback", "otachi", "raiju", "scunner", "slattern"];

    #[test]
    fn tabelas_gigantes_sem_guarda_e_ids_unicos() {
        for id in ALL {
            let l = giant_attacks(id).unwrap();
            let s = spec(id).unwrap();
            assert!(l.iter().all(|a| !a.guard), "{id} com guarda na tabela");
            let mut ids: Vec<i32> = l.iter().map(|a| a.id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), l.len(), "{id}: ids repetidos");
            assert!(l.iter().any(|a| a.id == s.roar && a.name == "roar"), "{id}: rugido");
            assert!(l.iter().any(|a| a.id == s.sight && a.name == "sight"), "{id}: sight");
            for (n, _) in s.needs {
                assert!(l.iter().any(|a| a.id == *n), "{id}: needs {n}");
            }
            if s.arm_attack >= 0 {
                assert!(l.iter().any(|a| a.id == s.arm_attack), "{id}: armHold");
            }
        }
    }

    #[test]
    fn membros_caem_como_no_original() {
        let pos = [0.0, 64.0, 0.0];
        // Golpe no braco direito do Karloff (caixa 9: direita 9,3, frente 7,5).
        let b = crate::giant::place(crate::giant::kaiju_parts("karloff"), pos, 0.0)[9];
        let at = [(b.min[0] + b.max[0]) * 0.5, (b.min[1] + b.max[1]) * 0.5, (b.min[2] + b.max[2]) * 0.5];
        let limb = limb_nearest("karloff", 0, pos, 0.0, at, &mut || false).unwrap();
        assert_eq!(spec("karloff").unwrap().limbs[limb].bit, 2);
        let mut gm = GiantMob::default();
        // Acima de 60% de vida nao cai, mesmo com a ferida cheia.
        assert_eq!(wound_limb(&mut gm, "karloff", limb, 100.0, false, 700.0, 1000.0), None);
        // Abaixo: cai (a lamina conta em dobro: 45 x 2 = 90).
        let mut gm = GiantMob::default();
        assert_eq!(wound_limb(&mut gm, "karloff", limb, 45.0, true, 500.0, 1000.0), Some(2));
        gm.lost = 2;
        let mut gm2 = gm.clone();
        assert_eq!(wound_limb(&mut gm2, "karloff", 0, 200.0, false, 100.0, 1000.0), None, "so um membro");
        // A caixa do antebraco some com ele.
        assert_eq!(standing_parts("karloff", 2).len(), crate::giant::kaiju_parts("karloff").len() - 1);
        // Com o braco direito perdido, o golpe no mesmo lugar nao acha membro (so o esquerdo resta, longe).
        assert_ne!(limb_nearest("karloff", 2, pos, 0.0, at, &mut || false), Some(limb));
    }

    #[test]
    fn regras_de_uso() {
        let kh = spec("knifehead").unwrap();
        let gore = &ga::knifehead::GORE;
        let mut c = Can { jaeger: true, health: 100.0, max: 100.0, ..Can::default() };
        assert!(!can_use(kh, gore, &c), "gore so abaixo de 60%");
        c.health = 55.0;
        assert!(can_use(kh, gore, &c));
        c.gore_spent = true;
        assert!(!can_use(kh, gore, &c), "gore uma vez so");
        assert!(!can_use(kh, &attacks::knifehead::ROAR, &c), "rugido fora do sorteio");
        c.lost = 2;
        assert!(!can_use(kh, &attacks::knifehead::SLASH, &c), "sem o braco direito");
        assert!(can_use(kh, &attacks::knifehead::SLASH_LEFT, &c));
        let ot = spec("otachi").unwrap();
        let f = Can { flying: true, jaeger: true, health: 10.0, max: 100.0, ..Can::default() };
        assert!(can_use(ot, &attacks::otachi::DIVE, &f));
        assert!(can_use(ot, &attacks::otachi::ACID, &f));
        assert!(!can_use(ot, &attacks::otachi::BITE, &f));
        assert!(!can_use(ot, &ga::otachi::CARRY, &f), "carry so no chao");
        let g = Can { jaeger: false, health: 10.0, max: 100.0, ..Can::default() };
        assert!(!can_use(ot, &ga::otachi::CARRY, &g), "carry so pega Jaeger");
    }
}
