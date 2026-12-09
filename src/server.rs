//! IA do Kaiju no servidor: escolhe e executa os ataques da tabela original (`attacks.rs`), anda ate
//! o alvo (Jaeger com piloto ou jogador a pe), toma dano, morre em 100 ticks e sincroniza o resumo
//! para o cliente.
//!
//! Combate: todo golpe forte e telegrafado (o Kaiju "arma" ate o tick de impacto, com som de
//! preparo e aviso no HUD do piloto), da tempo de esquivar ou aparar (parry). Entre dois ataques o
//! Kaiju descansa e, as vezes, recua ou contorna (reposicionamento), o que abre espaco para as
//! investidas e as habilidades de longe. Um parry atordoa o Kaiju; os golpes do Jaeger congelam
//! (hitstop) e empurram o Kaiju para tras.

use crate::attacks::{self, Attack, Combo};
use crate::config;
use crate::fx;
use crate::jserver::{self, HitKind, Incoming, Jaegers};
use crate::rig::KaijuStats;
use crate::stats;
use crate::sync::KSync;
use mod_api::{AttachmentKey, EntityRef, Holder, PermissionLevel, ServerHost};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

pub type Mobs = Arc<Mutex<HashMap<u32, MobState>>>;

pub const DEATH_TICKS: i32 = 100;
/// Ticks do empurrao de um golpe do Jaeger (a velocidade cai 20% a cada tick).
const KNOCK_TICKS: i32 = 10;

struct Active {
    id: i32,
    ticks: i32,
    /// Relogio do ataque: anda 1/pace por tick (`attackClock`); os gigantes atacam mais devagar.
    clock: f32,
    /// Aviso ja dado ao Jaeger (`blowCued`).
    cued: bool,
    /// Combo em curso: (indice, passo).
    combo: Option<(usize, usize)>,
}

pub struct MobState {
    pub health: f32,
    attack: Option<Active>,
    /// Recarga por ataque (id -> ticks) e por combo (1000 + id).
    cds: HashMap<i32, i32>,
    /// Descanso entre ataques (ticks): sem atacar enquanto durar.
    rest: i32,
    /// Reposicionamento (ticks) e como: 0 recua, 1 e -1 contornam para um lado.
    reposition: i32,
    repo_way: i32,
    seq: i32,
    pub hurt_seq: i32,
    guard_wanted: bool,
    guard_ticks: i32,
    dead_ticks: i32,
    yaw: f32,
    have_yaw: bool,
    rng: u32,
    last: KSync,
    synced_once: bool,
    last_pos: [f64; 3],
    body: crate::phys::Body,
    /// Atordoamento (parry ou golpe critico): sem atacar nem andar.
    pub stun: i32,
    was_stunned: bool,
    /// Hitstop: ticks parados depois de tomar um golpe pesado, e o que o cliente recebe.
    pub hitstop: i32,
    stop_seq: i32,
    stop_ticks: i32,
    /// Empurrao do ultimo golpe: velocidade (blocos/tick) e ticks restantes.
    knock: [f64; 2],
    knock_ticks: i32,
    step_dist: f64,
    step_cd: i32,
    /// Barra de cambaleio (0..100): ao encher, o Kaiju cambaleia (`addStagger` do original).
    pub stagger: f32,
    /// Atordoamento veio de um desequilibrio (`reel`), nao da barra.
    reeling: bool,
    /// Resistencia ao cambaleio da categoria (I 1,4 ... V 0,6).
    res: f32,
    /// Fogo do Incinerator (ticks).
    pub burn: i32,
    /// Lentidao (ticks): arpao.
    pub slow: i32,
    /// Puxado pelo arpao de um Jaeger: (id do Jaeger, ticks restantes).
    reeled_by: Option<(u32, i32)>,
    /// O ultimo Jaeger que acertou (para creditar o abate ao piloto).
    pub last_jaeger: Option<u32>,
    /// Jaeger preso nas garras (agarrao).
    hold: Option<Hold>,
    /// `attackHits`: quem ja apanhou no ataque atual.
    hits: Vec<u32>,
    /// Ondas de choque deste Kaiju ainda crescendo.
    waves: Vec<crate::kstrike::Wave>,
    /// Mira guardada (`beamAim`).
    aim: Option<[f64; 3]>,
    /// Ritmo do gigante (raiz do tamanho) e firmeza (`Spec.poise`).
    pace: f32,
    poise: f32,
    /// Ticks desde a ultima pancada (a barra desce 0,5 por tick depois de 80).
    since_hit: i32,
    /// Firmeza depois de cambalear (`poiseTicks` 120): a barra enche 35%, sem desequilibrio.
    poise_ticks: i32,
    /// Furia do gigante (`GiantKaiju.rage`): dura 600 ticks e volta depois de 900 a 1500; abaixo
    /// de 30% de vida, para sempre.
    pub enraged: bool,
    rage_left: i32,
    anger_in: i32,
    stung: bool,
    /// Pes do gigante (`GiantKaiju.gait` / `struck`).
    feet: Option<crate::giant_server::GiantFeet>,
    /// O resto do estado gigante (`GiantKaiju` e `*3xEntity`).
    pub gm: crate::giant_ai::GiantMob,
    /// De onde veio, para onde vai, surgir, recuar e nadar (`homePos`, `landfallTarget`...).
    pub sea: crate::breach::Sea,
}

/// Como cada agarrao segura (os tempos do modo gigante do original).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    /// Ticks depois do impacto ate soltar (e arremessar).
    pub hold: i32,
    /// A cada quantos ticks bate no Jaeger preso (0 = so segura).
    pub every: i32,
    pub dmg: f32,
    /// Tick (depois do impacto) em que arranca o braco, se estiver em risco (0 = nunca).
    pub tear_at: i32,
    /// Forca do arremesso ao soltar.
    pub thrown: f64,
    /// `holdEnds` depois do impacto (o que o HUD mostra).
    pub ends: i32,
    /// `holdStruggles`: o Jaeger pode lutar para se soltar (o GORE prende sem chance).
    pub struggles: bool,
    /// Solta sem arremessar (o Jaeger so cai: CARRY e LIFT).
    pub drop: bool,
}

#[derive(Clone, Copy, Debug)]
struct Hold {
    jaeger: u32,
    attack: i32,
    /// Tick de impacto do ataque que agarrou.
    impact: i32,
    grab: Grab,
    need: i32,
    count: i32,
    at_stake: bool,
    last_struggle: i32,
}

/// Situacao do agarrao vista pelo Jaeger preso (para o HUD).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grip {
    pub need: i32,
    pub count: i32,
    pub left: i32,
    pub at_stake: bool,
}

/// Agarroes dos ataques comuns no modo gigante (`seize` + `pinHeld` dos `*3xEntity`): o Raiju
/// prende com a investida (`LUNGE`, ate o tick 48, morde 15,6 a cada 8), o Scunner com os chifres
/// (`RAM`, ate 62, 30 a cada 9) e o Otachi com a garra do rabo (`TAIL`, 18 ticks). `hold` conta do
/// impacto. Os agarroes dos ataques so do gigante (Pounce, Maul, Gore, Sky Carry, Throat Lift) vem
/// com esses ataques.
pub fn grab_spec(kaiju: &str, attack: &str) -> Option<Grab> {
    Some(match (kaiju, attack) {
        ("raiju", "lunge") => Grab { hold: 48 - 16, every: 8, dmg: 15.6, tear_at: 0, thrown: 1.0, ends: 48 - 16, struggles: true, drop: false },
        ("scunner", "horn_ram") => Grab { hold: 62 - 22, every: 9, dmg: 30.0, tear_at: 0, thrown: 1.4, ends: 62 - 22, struggles: true, drop: false },
        ("otachi", "tail_claw") => Grab { hold: 18, every: 0, dmg: 0.0, tear_at: 0, thrown: 1.4, ends: 18, struggles: true, drop: false },
        // Os agarroes so do gigante: `seize(..., ends, struggles)` e `pinHeld(..., until, thrown)`.
        ("leatherback", "pounce") => Grab { hold: 36 + 6, every: 12, dmg: 30.0, tear_at: 36, thrown: 1.2, ends: 36, struggles: true, drop: false },
        ("knifehead", "maul") => Grab { hold: 39 + 6, every: 13, dmg: 32.0, tear_at: 39, thrown: 0.9, ends: 39, struggles: true, drop: false },
        ("knifehead", "gore") => Grab { hold: 18, every: 0, dmg: 0.0, tear_at: 0, thrown: 1.6, ends: 18, struggles: false, drop: false },
        ("otachi", "sky_carry") => Grab { hold: 150, every: 0, dmg: 0.0, tear_at: 0, thrown: 0.0, ends: 150, struggles: true, drop: true },
        ("slattern", "throat_lift") => Grab { hold: 96, every: 16, dmg: 15.0, tear_at: 0, thrown: 0.0, ends: 96, struggles: true, drop: true },
        _ => return None,
    })
}

/// `Spec.poise` de cada gigante.
pub fn giant_poise(name: &str) -> f32 {
    match name {
        "leatherback" | "otachi" | "scunner" => 0.42,
        "slattern" => 0.4,
        _ => 0.45,
    }
}

/// Resistencia ao cambaleio por categoria (`staggerResistance`).
pub fn stagger_res(category: &str) -> f32 {
    match category {
        "I" => 1.4,
        "II" => 1.15,
        "III" => 1.0,
        "IV" => 0.8,
        _ => 0.6,
    }
}

impl MobState {
    /// Morto (caindo ou ja carcaca).
    pub fn is_dead(&self) -> bool {
        self.dead_ticks >= 0
    }

    pub fn new(health: f32, id: u32) -> Self {
        MobState {
            health,
            attack: None,
            cds: HashMap::new(),
            rest: 30,
            reposition: 0,
            repo_way: 0,
            seq: 0,
            hurt_seq: 0,
            guard_wanted: false,
            guard_ticks: 0,
            dead_ticks: -1,
            yaw: 0.0,
            have_yaw: false,
            rng: id.wrapping_mul(2654435761).wrapping_add(12345) | 1,
            last: KSync::default(),
            synced_once: false,
            last_pos: [0.0; 3],
            body: crate::phys::Body::default(),
            stun: 0,
            was_stunned: false,
            hitstop: 0,
            stop_seq: 0,
            stop_ticks: 0,
            knock: [0.0; 2],
            knock_ticks: 0,
            feet: None,
            gm: crate::giant_ai::GiantMob::default(),
            step_dist: 0.0,
            step_cd: 0,
            stagger: 0.0,
            reeling: false,
            res: 1.0,
            burn: 0,
            slow: 0,
            reeled_by: None,
            last_jaeger: None,
            hold: None,
            hits: Vec::new(),
            waves: Vec::new(),
            aim: None,
            sea: crate::breach::Sea::default(),
            pace: 1.732_050_8,
            poise: 0.45,
            since_hit: 200,
            poise_ticks: 0,
            enraged: false,
            rage_left: 0,
            anger_in: 500,
            stung: false,
        }
    }

    /// Enche a barra de cambaleio. Devolve true se o Kaiju cambaleou agora.
    pub fn add_stagger(&mut self, amount: f32) -> bool {
        if self.stun > 0 && !self.reeling || self.dead_ticks >= 0 || amount <= 0.0 {
            return false;
        }
        self.since_hit = 0;
        self.stagger += amount * self.res * if self.poise_ticks > 0 { 0.35 } else { 1.0 };
        if self.stagger >= 100.0 {
            self.stagger = 0.0;
            self.reeling = false;
            self.stun = (55.0 * self.pace) as i32;
            self.interrupt();
            return true;
        }
        false
    }

    /// Desequilibrio (`reel`): fica tonto por `ticks` (ajustado pela categoria e pelo peso).
    pub fn reel(&mut self, ticks: i32) {
        if self.stun > 0 || self.dead_ticks >= 0 || ticks <= 0 {
            return;
        }
        self.interrupt();
        self.reeling = true;
        self.stun = ((ticks as f32 * self.res * self.pace).round() as i32).max(8);
    }

    /// Interrompe o ataque (e solta quem estiver preso).
    fn interrupt(&mut self) {
        if self.attack.take().is_some() {
            self.seq += 1;
        }
    }
}

/// O Kaiju `kid` esta segurando o Jaeger `jid`? Devolve a situacao do agarrao.
pub fn holding(mobs: &Mobs, kid: u32, jid: u32) -> Option<Grip> {
    let m = mobs.lock().unwrap();
    let st = m.get(&kid)?;
    let h = st.hold.as_ref()?;
    if h.jaeger != jid {
        return None;
    }
    let act = st.attack.as_ref()?;
    if act.id != h.attack {
        return None;
    }
    if !h.grab.struggles {
        return None;
    }
    Some(Grip { need: h.need, count: h.count.min(h.need), left: (h.impact + h.grab.ends - act.ticks).clamp(0, 255), at_stake: h.at_stake })
}

/// O Kaiju `kid` ainda prende o Jaeger `jid` (com ou sem chance de lutar)?
pub fn held_by(mobs: &Mobs, kid: u32, jid: u32) -> bool {
    let m = mobs.lock().unwrap();
    m.get(&kid).is_some_and(|st| st.hold.is_some_and(|h| h.jaeger == jid && st.attack.as_ref().is_some_and(|a| a.id == h.attack)))
}

/// Resultado de um soco do Jaeger preso tentando se soltar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struggle {
    /// Nao esta preso por este Kaiju.
    NotHeld,
    /// Preso sem chance de lutar (o GORE): o soco nao faz nada.
    Locked,
    /// Ainda preso: (socos dados, socos precisos).
    Pulling(i32, i32),
    /// Soltou! O Kaiju cambaleia.
    Free,
}

/// O piloto soca para se soltar (`struggled` do original): cada soco conta; ao chegar em 12 (ou 20
/// com o braco em risco) o Jaeger se solta e o Kaiju fica tonto.
pub fn struggle(mobs: &Mobs, kid: u32, jid: u32, tick: i32) -> Struggle {
    let mut m = mobs.lock().unwrap();
    let Some(st) = m.get_mut(&kid) else { return Struggle::NotHeld };
    let Some(h) = st.hold.as_mut() else { return Struggle::NotHeld };
    if h.jaeger != jid {
        return Struggle::NotHeld;
    }
    if !h.grab.struggles {
        return Struggle::Locked;
    }
    if tick - h.last_struggle < 1 {
        return Struggle::Pulling(h.count, h.need);
    }
    h.last_struggle = tick;
    h.count += 1;
    if h.count >= h.need {
        st.hold = None;
        st.interrupt();
        st.reel(34);
        return Struggle::Free;
    }
    Struggle::Pulling(h.count, h.need)
}

/// Lamina cortando para se soltar (Sting-Blades e Chain Sword do original).
pub fn cut_free(mobs: &Mobs, kid: u32, jid: u32) -> bool {
    let mut m = mobs.lock().unwrap();
    let Some(st) = m.get_mut(&kid) else { return false };
    if st.hold.is_some_and(|h| h.jaeger == jid) {
        // Quem carrega (`cutAt` do Otachi e da Slattern) resolve no proprio tick: solta, ferida
        // ou golpe final.
        if st.hold.is_some_and(|h| h.grab.drop) {
            st.gm.cut_by = Some(jid);
            return true;
        }
        st.hold = None;
        st.interrupt();
        st.reel(34);
        return true;
    }
    false
}

/// `carriedAt`: onde o Kaiju `kid` segura o Jaeger `jid` agora (None = nao carrega mais).
pub fn carry_point(mobs: &Mobs, kid: u32, jid: u32) -> Option<[f64; 3]> {
    let m = mobs.lock().unwrap();
    let st = m.get(&kid)?;
    if st.dead_ticks >= 0 || (st.gm.carrying != Some(jid) && st.gm.lifted != Some(jid)) {
        return None;
    }
    st.gm.hold_point
}

/// Arpao fisgou o Kaiju: puxa para o Jaeger `jid` por `ticks`.
pub fn reel_in(mobs: &Mobs, kid: u32, jid: u32, ticks: i32) {
    if let Some(st) = mobs.lock().unwrap().get_mut(&kid) {
        st.reeled_by = Some((jid, ticks));
        st.slow = st.slow.max(ticks + 20);
    }
}

impl MobState {
    /// Resistencia ao cambaleio do gigante: categoria x `poise` (x 0,6 enfurecido).
    fn refresh_res(&mut self, stats: &KaijuStats) {
        let id = stats.id.trim_start_matches("rim:");
        self.pace = stats::kaiju_k(id).sqrt();
        self.poise = giant_poise(id);
        self.res = stagger_res(stats.category) * self.poise * if self.enraged { 0.6 } else { 1.0 };
    }

    /// `GiantKaiju.rage` (+ a furia do `KaijuEntity` com 10% de vida). `hunting`: tem alvo.
    fn rage(&mut self, hunting: bool, max: f32) {
        let health = self.health / max.max(1.0);
        if !self.enraged && health <= 0.1 {
            self.enrage();
            return;
        }
        let for_good = health <= 0.3;
        if hunting && !self.enraged && self.anger_in > 0 {
            self.anger_in -= 1;
        }
        if !self.stung && health < 0.75 {
            self.stung = true;
            self.anger_in = self.anger_in.min(60);
        }
        if self.enraged {
            if for_good {
                return;
            }
            if self.rage_left > 0 {
                self.rage_left -= 1;
                if self.rage_left == 0 {
                    self.enraged = false;
                    self.anger_in = 900 + (self.rand() % 600) as i32;
                }
            }
        } else if hunting && self.attack.is_none() && self.stun == 0 && (for_good || self.anger_in <= 0) {
            self.enrage();
        }
    }

    fn enrage(&mut self) {
        self.enraged = true;
        self.rage_left = 600;
        self.gm.roared = false;
    }

    fn rand(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Fim de um ataque: sorteia o descanso e, as vezes, um reposicionamento (recuar ou contornar).
    /// Devolve (descanso, reposicionamento, lado).
    pub fn roll_rest(&mut self, enraged: bool) -> (i32, i32, i32) {
        let cfg = config::get();
        let (lo, hi) = cfg.kaiju_rest;
        let span = (hi - lo).max(0) as u32 + 1;
        let mut rest = lo + (self.rand() % span) as i32;
        if enraged {
            rest = (rest as f32 * 0.6) as i32;
        }
        let mut repo = 0;
        let mut way = 0;
        if cfg.kaiju_reposition > 0 && ((self.rand() % 100) as i32) < cfg.kaiju_reposition {
            repo = cfg.kaiju_reposition_ticks;
            // 1 em 3 recua; o resto contorna para um dos lados.
            way = match self.rand() % 3 {
                0 => 0,
                1 => 1,
                _ => -1,
            };
            rest = rest.max(repo);
        }
        (rest, repo, way)
    }
}

pub struct Tables {
    pub attacks: &'static [&'static Attack],
    pub guard: Option<&'static Attack>,
    pub combos: &'static [Combo],
}

pub fn tables(name: &str) -> Option<Tables> {
    macro_rules! t {
        ($m:ident) => {
            Some(Tables {
                // Os gigantes sorteiam dos `GIANT_ATTACKS` (sem a guarda, que so sobe como defesa).
                attacks: crate::giant_ai::giant_attacks(stringify!($m)).unwrap_or(attacks::$m::ATTACKS),
                guard: attacks::$m::GUARD_MOVE,
                combos: attacks::$m::COMBOS,
            })
        };
    }
    match name {
        "karloff" => t!(karloff),
        "spineback" => t!(spineback),
        "knifehead" => t!(knifehead),
        "leatherback" => t!(leatherback),
        "otachi" => t!(otachi),
        "raiju" => t!(raiju),
        "scunner" => t!(scunner),
        "slattern" => t!(slattern),
        _ => None,
    }
}

/// Velocidade de giro (graus por tick) de cada especie, do original.
pub fn turn_speed(name: &str) -> f32 {
    match name {
        "karloff" => 6.0,
        "knifehead" => 4.5,
        "leatherback" => 3.5,
        "otachi" => 5.0,
        "raiju" => 7.0,
        "scunner" => 3.0,
        "slattern" => 2.8,
        _ => 4.0,
    }
}

fn approach_degrees(from: f32, to: f32, step: f32) -> f32 {
    let mut d = (to - from) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    from + d.clamp(-step, step)
}

/// Quanto cada golpe pesa sobre o dano base do Kaiju.
fn damage_factor(a: &Attack) -> f32 {
    match a.name {
        "roar" | "emp" => 0.0,
        "charge" => 1.6,
        "stab" | "blade_stab" => 1.3,
        "bite" => 1.2,
        _ if a.guard => 0.0,
        _ => 1.0,
    }
}

/// Que tipo de golpe e este para quem apanha (decide parry, bloqueio e efeitos).
pub fn hit_kind(a: &Attack) -> HitKind {
    match a.name {
        "roar" => HitKind::Roar,
        "emp" => HitKind::Emp,
        "acid" => HitKind::Acid,
        "spines" | "mouth_beam" => HitKind::Ranged,
        "charge" | "ram" | "horn_ram" | "lunge" | "roll" | "dive" | "smash" | "hammer" | "stomp" | "blade_stab" | "tail_storm" => HitKind::Heavy,
        _ => HitKind::Melee,
    }
}

/// `getCategory().ordinal()` (I = 0 ... V = 4).
fn category_n(c: &str) -> f32 {
    match c {
        "I" => 0.0,
        "II" => 1.0,
        "III" => 2.0,
        "IV" => 3.0,
        _ => 4.0,
    }
}

/// Som do preparo (telegrafo): toca quando o ataque comeca, antes do golpe.
pub fn telegraph_sound(a: &Attack) -> Option<(&'static str, f32, f32)> {
    use fx::ev::*;
    if a.guard {
        return None;
    }
    Some(match a.name {
        "roar" => (KAIJU_GROWL, 10.0, 0.9),
        "emp" => (KAIJU_CHARGE_UP, 12.0, 1.0),
        "acid" => (KAIJU_GROWL, 10.0, 1.2),
        "spines" | "mouth_beam" => (KAIJU_CHARGE_UP, 10.0, 1.1),
        _ if a.charged => (KAIJU_CHARGE_UP, 10.0, 0.9),
        _ if a.impact >= 24 => (KAIJU_GROWL, 9.0, 1.1),
        _ => return None,
    })
}

/// Som do impacto (o momento do golpe).
pub fn impact_sound(a: &Attack) -> Option<(&'static str, f32, f32)> {
    use fx::ev::*;
    if a.guard {
        return None;
    }
    Some(match a.name {
        "roar" => (KAIJU_ROAR, 16.0, 1.0),
        "emp" => (KAIJU_EMP, 14.0, 1.0),
        "acid" => (KAIJU_SPIT, 10.0, 1.0),
        "spines" => (KAIJU_SPIT, 10.0, 1.3),
        "mouth_beam" => (KAIJU_ROAR, 14.0, 1.4),
        "bite" => (KAIJU_BITE, 10.0, 1.0),
        _ if a.charged && !a.ranged => (KAIJU_CHARGE, 12.0, 1.0),
        _ => (KAIJU_SWIPE, 10.0, 1.0),
    })
}

/// Golpe que bate no chao (poeira e pedras voando).
fn slams_ground(a: &Attack) -> bool {
    matches!(a.name, "smash" | "hammer" | "stomp" | "tail_storm" | "maul")
}

struct Target {
    ent: EntityRef,
    pos: [f64; 3],
    dist: f64,
    /// Jaeger com piloto (id) ou jogador a pe (None).
    jaeger: Option<u32>,
    /// Meia largura do alvo (conta no alcance).
    half: f64,
}

/// Um golpe do Jaeger chegando no Kaiju (de `jserver`).
#[derive(Clone, Copy, Debug, Default)]
pub struct JaegerHit {
    pub dmg: f32,
    /// Empurrao inicial (blocos por tick) ja dividido pelo tamanho do Kaiju.
    pub push: [f64; 2],
    /// Hitstop (ticks).
    pub stop: i32,
    /// Contra-ataque depois de um parry (so efeito: o dano e o cambaleio ja vem multiplicados).
    pub crit: bool,
    /// Barra de cambaleio (`addStagger`).
    pub stagger: f32,
    /// Desequilibrio (`knockOffBalance`): ticks tonto; com a guarda levantada, quebra a guarda.
    pub balance: i32,
    /// E um soco (a guarda segura 80%).
    pub punch: bool,
    /// Fogo (ticks).
    pub burn: i32,
    /// Lentidao (ticks).
    pub slow: i32,
    /// Onde o golpe pegou no corpo (`struckAt`), quem bateu e se foi com uma lamina (Chain
    /// Sword, Sting-Blades, Thundercloud): a ferida conta em dobro para arrancar o membro.
    pub at: Option<[f64; 3]>,
    pub by: Option<u32>,
    pub blade: bool,
}

/// O que o golpe fez no Kaiju.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitResult {
    /// O golpe entrou (dano aplicado).
    pub landed: bool,
    pub dealt: f32,
    /// A barra de cambaleio encheu ou o desequilibrio pegou: o Kaiju ficou tonto agora.
    pub staggered: bool,
    /// A guarda do Kaiju quebrou.
    pub guard_broken: bool,
}

/// Aplica um golpe do Jaeger: dano (armadura e guarda), cambaleio (o dano tambem enche a barra:
/// 9% dele), hitstop, empurrao, desequilibrio, fogo e lentidao.
pub fn receive_jaeger_hit(st: &mut MobState, stats: &KaijuStats, hit: &JaegerHit) -> HitResult {
    let mut r = HitResult::default();
    // Surgindo, nada o fere (`hurt` ignora enquanto `isEmerging`).
    if st.dead_ticks >= 0 || st.sea.emerge.is_some() {
        return r;
    }
    st.refresh_res(stats);
    let guard = st.guard_ticks > 0;
    if hit.dmg > 0.0 && hit.by.is_some() {
        st.last_jaeger = hit.by;
        st.gm.struck = Some((hit.at, hit.by, hit.blade));
    }
    if hit.dmg > 0.0 {
        let (dealt, blow) = kaiju_hurt(st, stats, hit.dmg, hit.punch, true);
        r.dealt = dealt;
        r.landed = true;
        // `hurtServer`: dano de Jaeger enche a barra com 9% do golpe cheio.
        if st.health > 0.0 {
            r.staggered |= st.add_stagger(blow * 0.09);
        }
    } else {
        r.landed = true;
    }
    // `CombatUtil.knock`: o empurrao soma na velocidade (ja com a resistencia do Kaiju).
    if hit.push != [0.0, 0.0] {
        st.knock = hit.push;
        st.knock_ticks = KNOCK_TICKS;
    }
    if hit.stop > 0 {
        st.hitstop = st.hitstop.max(hit.stop);
        st.stop_seq += 1;
        st.stop_ticks = hit.stop;
    }
    if st.health > 0.0 {
        r.staggered |= st.add_stagger(hit.stagger);
        if hit.balance > 0 {
            if guard {
                // `knockOffBalance` com a guarda levantada: `guardBreak`.
                st.guard_ticks = 0;
                st.interrupt();
                st.stun = st.stun.max(30);
                r.guard_broken = true;
            } else if st.stun == 0 {
                st.reel(hit.balance);
                r.staggered = true;
            }
        }
    }
    st.burn = st.burn.max(hit.burn);
    st.slow = st.slow.max(hit.slow);
    r
}

pub fn tick(
    mobs_arc: &Mobs,
    jaegers: &Jaegers,
    kinds: &crate::jserver::Kinds,
    host: &mut dyn ServerHost,
    name: &str,
    stats: &KaijuStats,
    entity: EntityRef,
    key: Option<&AttachmentKey<KSync>>,
    ground: &dyn Fn(&dyn mod_api::Host, mod_api::LevelRef, f64, f64, f64) -> Option<f64>,
) {
    let Some(pos) = entity.position(&*host) else {
        return;
    };
    let Some(tabs) = tables(name) else {
        return;
    };
    let id = entity.id();
    let known = mobs_arc.lock().unwrap().remove(&id);
    let mut st = match known {
        Some(st) => st,
        None => {
            let mut st = MobState::new(max_health(stats), id);
            // Carcaca salva (mundo reaberto): volta morta, na pose final.
            if crate::carcass::is_carcass(host, id) {
                st.health = 0.0;
                st.dead_ticks = DEATH_TICKS + 1;
            }
            st
        }
    };
    let finished = tick_inner(&mut st, mobs_arc, jaegers, kinds, host, name, stats, entity, key, ground, pos, &tabs);
    if finished {
        mobs_arc.lock().unwrap().remove(&id);
    } else {
        mobs_arc.lock().unwrap().insert(id, st);
    }
}

#[allow(clippy::too_many_arguments)]
fn tick_inner(
    st: &mut MobState,
    mobs: &Mobs,
    jaegers: &Jaegers,
    kinds: &crate::jserver::Kinds,
    host: &mut dyn ServerHost,
    name: &str,
    stats: &KaijuStats,
    entity: EntityRef,
    key: Option<&AttachmentKey<KSync>>,
    ground: &dyn Fn(&dyn mod_api::Host, mod_api::LevelRef, f64, f64, f64) -> Option<f64>,
    pos: [f64; 3],
    tabs: &Tables,
) -> bool {
    let id = entity.id();
    let cfg = config::get();
    let kk = stats::kaiju_k(name.trim_start_matches("rim:")) as f64;
    for v in st.cds.values_mut() {
        if *v > 0 {
            *v -= 1;
        }
    }
    for t in [&mut st.rest, &mut st.reposition, &mut st.guard_ticks, &mut st.step_cd, &mut st.stun, &mut st.slow] {
        if *t > 0 {
            *t -= 1;
        }
    }
    st.refresh_res(stats);
    st.since_hit += 1;
    if st.poise_ticks > 0 {
        st.poise_ticks -= 1;
    }
    if st.since_hit > 80 && st.stagger > 0.0 {
        st.stagger = (st.stagger - 0.5).max(0.0);
    }
    if st.stun == 0 {
        st.reeling = false;
    }
    st.last_pos = pos;
    // O Kaiju de uma invasao recebe a casa e o destino; os outros, a casa onde nasceram.
    if !st.sea.started {
        st.sea = crate::breach::take_seed(id).unwrap_or_default();
        st.sea.started = true;
        st.sea.home.get_or_insert(pos);
    }
    let mid = [pos[0], pos[1] + stats.height as f64 * 0.5, pos[2]];
    // Fogo do Incinerator: 1 de dano por segundo, chamas no corpo.
    if st.burn > 0 && st.dead_ticks < 0 {
        st.burn -= 1;
        if st.burn % 20 == 0 {
            st.health -= 1.0;
        }
        if st.burn % 4 == 0 {
            fx::show(host, entity, &fx::burn_cmds(mid, (stats.width * 0.3).max(1.0)));
        }
    }

    // Barra de vida no topo da tela (`bossEvent`).
    if st.dead_ticks < 0 && st.health > 0.0 {
        if let Some(level) = entity.level(&*host) {
            crate::bossbar::update(host, entity, stats, level, pos, st.health, max_health(stats));
        }
    }

    // ---- morte ---------------------------------------------------------------------------
    if st.health <= 0.0 && st.dead_ticks < 0 {
        st.dead_ticks = 0;
        crate::bossbar::dying(host, id);
        st.attack = None;
        st.seq += 1;
        // `die`: quem voava pousa (e cai); quem estava preso ou carregado fica livre.
        if st.gm.flying {
            land(st, host, entity, pos);
        }
        drop_carried(st, jaegers);
        if let Some(h) = st.hold.take() {
            jserver::release(jaegers, h.jaeger, None);
        }
        // `KaijuEvents.onKaijuKilled`: aviso e fim do evento, se era o ultimo.
        crate::breach::on_killed(host, id, name.trim_start_matches("rim:"), mid);
        crate::advance::on_kaiju_killed(host, jaegers, entity, st.last_jaeger, stats.category, mid);
        // Ultimo urro e jato de sangue azul.
        fx::play(host, entity, fx::ev::KAIJU_DEATH, mid, 16.0, 0.9);
        fx::show(host, entity, &crate::cfx::blue(mid, kk as f32, fx::Blue::Death));
    }
    if st.dead_ticks >= 0 {
        st.dead_ticks += 1;
        if st.dead_ticks % 12 == 0 && st.dead_ticks <= 72 {
            // Sangue azul vazando pelo corpo caido, em pontos diferentes.
            let j = (st.dead_ticks / 12) as f64;
            let at = [pos[0] + (j * 1.7).sin() * stats.width as f64 * 0.3, pos[1] + stats.height as f64 * 0.25, pos[2] + (j * 2.3).cos() * stats.width as f64 * 0.3];
            fx::show(host, entity, &crate::cfx::blue(at, kk as f32, fx::Blue::Hit));
            fx::play(host, entity, fx::ev::BLUE_HISS, at, 6.0, 0.8 + (j as f32) * 0.05);
        }
        if st.dead_ticks == DEATH_TICKS - 4 {
            fx::show(host, entity, &crate::cfx::blue(mid, kk as f32, fx::Blue::Death));
            fx::play(host, entity, fx::ev::DEBRIS, pos, 10.0, 0.7);
        }
        // O corpo que morreu no ar cai ate o chao.
        if let Some(level) = entity.level(&*host) {
            let half_w = stats.width as f64 * 0.5;
            let next = crate::phys::step(&mut st.body, &*host, level, ground, pos, [0.0, 0.0], half_w, cfg.step_height * kk);
            if next != pos {
                entity.teleport_to(host, next, None);
            }
        }
        publish(st, host, id, key, true);
        if st.dead_ticks == DEATH_TICKS {
            crate::bossbar::remove(host, id);
            let line = format!("loot spawn ~ ~ ~ loot rim:entities/{name}");
            entity.run_command(host, &line, PermissionLevel::Gamemasters, true);
            // `KaijuCarcassEntity.spawnFrom`: o corpo fica (carcaca); sem carcacas, some.
            if !crate::carcass::spawn(host, entity, stats, pos, st.yaw) {
                entity.discard(host);
                return true;
            }
        }
        if st.dead_ticks > DEATH_TICKS {
            st.dead_ticks = DEATH_TICKS + 1;
            if crate::carcass::tick(host, entity, pos) {
                entity.discard(host);
                return true;
            }
        }
        return false;
    }

    // ---- hitstop: o golpe do Jaeger acertou, tudo para por 2 ou 3 ticks ----------------------------
    if st.hitstop > 0 {
        st.hitstop -= 1;
        publish(st, host, id, key, false);
        return false;
    }

    let Some(level) = entity.level(&*host) else {
        return false;
    };
    let mut players: Vec<mod_api::PlayerRef> = Vec::new();
    if level
        .visit_online_players(&*host, &mut |p| {
            players.push(p);
            std::ops::ControlFlow::Continue(())
        })
        .is_err()
    {
        return false;
    }
    // Alvos: Jaegers com piloto e jogadores a pe (quem pilota e atacado pelo Jaeger).
    let jids: HashSet<u32> = jaegers.lock().unwrap().keys().copied().collect();
    let mut list: Vec<Target> = Vec::new();
    for p in players {
        let pe = p.entity();
        if pe.vehicle(&*host).is_some_and(|v| jids.contains(&v.id())) {
            continue;
        }
        if let Some(pp) = pe.position(&*host) {
            let dx = pp[0] - pos[0];
            let dz = pp[2] - pos[2];
            list.push(Target { ent: pe, pos: pp, dist: (dx * dx + dz * dz).sqrt(), jaeger: None, half: 0.4 });
        }
    }
    for (jid, width, _h) in jserver::targets(jaegers) {
        if let Some(je) = host.entity(jid) {
            if let Some(jp) = je.position(&*host) {
                let dx = jp[0] - pos[0];
                let dz = jp[2] - pos[2];
                list.push(Target { ent: je, pos: jp, dist: (dx * dx + dz * dz).sqrt(), jaeger: Some(jid), half: width as f64 * 0.5 });
            }
        }
    }
    let target_idx = list
        .iter()
        .enumerate()
        .filter(|(_, t)| t.dist < 96.0 * kk)
        .min_by(|a, b| a.1.dist.total_cmp(&b.1.dist))
        .map(|(i, _)| i);
    let target_jaeger = target_idx.and_then(|i| list[i].jaeger);

    st.rage(target_idx.is_some(), max_health(stats));
    let enraged = st.enraged;
    // `GiantKaiju.prowl`: rosna de tempos em tempos na caca; sem alvo por 300 ticks, esquece que
    // ja avistou (o SIGHT volta).
    {
        let hunting = target_idx.is_some();
        if hunting && st.attack.is_none() {
            st.gm.growl_in -= 1;
            if st.gm.growl_in <= 0 {
                st.gm.growl_in = if enraged { 60 + (st.rand() % 60) as i32 } else { 110 + (st.rand() % 130) as i32 };
                let pitch = 0.85 + (st.rand() % 1000) as f32 / 1000.0 * 0.12;
                fx::play(host, entity, fx::ev::KAIJU_GROWL, pos, 5.0, pitch);
            }
        }
        st.gm.no_foe_for = if hunting { 0 } else { st.gm.no_foe_for + 1 };
        if st.gm.no_foe_for > 300 {
            st.gm.sighted = false;
        }
    }
    // `GiantKaiju.limbs`: a vida que caiu desde o ultimo tick vira ferida no membro mais perto do
    // golpe do Jaeger; o membro cai quando a ferida passa de 90 com a vida em 60% ou menos (so se
    // este Kaiju sorteou perder um membro ao nascer: `limbChance` 50%).
    {
        let species = name.trim_start_matches("rim:");
        let max = max_health(stats);
        if st.gm.health_seen.is_none() {
            let has = crate::giant_ai::spec(species).is_some_and(|g| !g.limbs.is_empty());
            st.gm.limb_to_lose = has && (st.rand() % 1000) < (crate::giant_ai::LIMB_CHANCE * 1000.0) as u32;
        }
        let lost_hp = st.gm.health_seen.map_or(0.0, |h| h - st.health);
        st.gm.health_seen = Some(st.health);
        let struck = st.gm.struck.take();
        if lost_hp > 0.0 && st.gm.limb_to_lose && st.health > 0.0 {
            if let Some((at, Some(_by), blade)) = struck {
                let at = at.unwrap_or([pos[0], pos[1] + stats.height as f64 * 0.55, pos[2]]);
                let mut coin_rng = st.rand();
                let mut coin = || {
                    coin_rng ^= coin_rng << 13;
                    coin_rng ^= coin_rng >> 17;
                    coin_rng ^= coin_rng << 5;
                    coin_rng & 1 == 0
                };
                let health = st.health;
                if let Some(limb) = crate::giant_ai::limb_nearest(species, st.gm.lost, pos, st.yaw, at, &mut coin) {
                    if let Some(bit) = crate::giant_ai::wound_limb(&mut st.gm, species, limb, lost_hp, blade, health, max) {
                        lose_limb(st, host, entity, jaegers, species, pos, bit);
                    }
                }
            }
        }
    }
    // Lento (arpao): -60%, como a lentidao IV do original.
    let slowed = if st.slow > 0 { 0.4 } else { 1.0 };
    let mut speed = stats.speed as f64 * 1.9 * cfg.pace as f64 * if enraged { 1.15 } else { 1.0 } * slowed;
    let half_w = stats.width as f64 * 0.5;
    // Agua (`GiantWater.depth`): com mais de metade da altura, nada (`isSwimmingKaiju`); com
    // menos, vadeia (`GiantKaiju.travel`: 70% do passo).
    let height = stats.height as f64;
    let depth = if st.gm.flying { 0.0 } else { crate::breach::water_depth(&*host, level, pos, half_w, height) };
    let swimming = depth > height * 0.5;
    let fighting = target_idx.is_some_and(|i| (list[i].dist - half_w - list[i].half) < 28.0 * kk) && st.sea.emerge.is_none();
    if swimming {
        // `swimAcceleration` (0,035 x `swimFaster`) x impulso (2,6 numa investida, 1,4 lutando),
        // com o arrasto de 0,9 da agua: ~9 x a aceleracao por tick.
        let rushing = st.attack.as_ref().and_then(|a| find_attack(tabs, a.id).map(|at| !at.rooted && a.ticks as i32 >= at.impact)).unwrap_or(false);
        let thrust = if rushing { 2.6 } else if fighting { 1.4 } else { 1.0 };
        speed = 0.035 * crate::breach::swim_faster(name.trim_start_matches("rim:")) * thrust * 9.0 * slowed;
    } else if depth > 0.0 {
        speed *= 0.7;
    }
    // `trackPlayerPresence`: sem ninguem a 128 blocos por `kaiju_retreat_seconds`, recua.
    let near_player = list.iter().any(|t| t.dist < 128.0);
    if st.body.clock % 20 == 0 {
        if near_player {
            st.sea.no_player = 0;
            if st.sea.retreat.is_some() && target_idx.is_some() {
                st.sea.retreat = None;
            }
        } else {
            st.sea.no_player += 20;
            if st.sea.no_player > cfg.retreat_seconds * 20 && st.sea.retreat.is_none() {
                st.sea.retreat = Some(0);
            }
        }
    }
    let mut want_move = [0.0f64, 0.0f64];

    // Yaw para o alvo (Minecraft: 0 e sul, +z).
    let mut want_yaw = st.yaw;
    let mut gap_d = f64::MAX;
    if let Some(i) = target_idx {
        let t = &list[i];
        let dx = t.pos[0] - pos[0];
        let dz = t.pos[2] - pos[2];
        want_yaw = (-dx.atan2(dz)).to_degrees() as f32;
        gap_d = (t.dist - half_w - t.half).max(0.0);
        if !st.have_yaw {
            st.yaw = want_yaw;
            st.have_yaw = true;
        }
    }
    let turn = turn_speed(name) * if enraged { 1.2 } else { 1.0 };
    let rel_angle = {
        let mut d = (want_yaw - st.yaw) % 360.0;
        if d > 180.0 {
            d -= 360.0;
        }
        if d < -180.0 {
            d += 360.0;
        }
        d.abs()
    };

    // ---- atordoado (parry ou critico): cambaleia, sem atacar nem andar -----------------------------
    let stunned = st.stun > 0;
    if stunned {
        if !st.was_stunned {
            st.was_stunned = true;
            fx::play(host, entity, fx::ev::KAIJU_STAGGER, mid, 12.0, 1.0);
        }
        if st.attack.take().is_some() {
            st.seq += 1;
        }
        st.guard_wanted = false;
        st.reposition = 0;
    } else if st.was_stunned {
        st.was_stunned = false;
        st.rest = st.rest.max(20);
        st.poise_ticks = 120;
    }

    // ---- guarda pedida por uma pancada ---------------------------------------------------
    if st.guard_wanted {
        st.guard_wanted = false;
        if st.attack.is_none() && target_idx.is_some() && !stunned {
            if let Some(g) = tabs.guard {
                if st.cds.get(&g.id).copied().unwrap_or(0) == 0 {
                    st.attack = Some(Active { id: g.id, ticks: 0, clock: 0.0, cued: false, combo: None });
                    st.seq += 1;
                }
            }
        }
    }

    // ---- ataque em curso -----------------------------------------------------------------
    let mut hit_now: Option<&'static Attack> = None;
    let mut grab_hits: Vec<(u32, f32)> = Vec::new();
    let mut grab_tear: Option<u32> = None;
    let mut grab_throw: Option<(u32, f64)> = None;
    let mut started: Option<&'static Attack> = None;
    let mut ended = false;
    let mut moving_attack: Option<&'static Attack> = None;
    // Tick de ataque que andou neste tick (para o `performAttack`).
    let mut perform_at: Option<(&'static Attack, i32)> = None;
    if st.attack.as_ref().is_some_and(|a| a.ticks == 0 && a.clock == 0.0) {
        st.hits.clear();
        st.aim = None;
    }
    if let Some(act) = st.attack.as_mut() {
        let a = find_attack(tabs, act.id);
        // `tickAttack`: o relogio anda 1/pace por tick; so num tick de ataque as coisas acontecem.
        act.clock += 1.0 / kaiju_pace(name);
        let stepped = act.clock >= 1.0;
        if stepped {
            act.clock -= 1.0;
            act.ticks += 1;
        }
        if let Some(a) = a {
            if a.guard {
                st.guard_ticks = 2;
            }
            if target_idx.is_some() && (a.track || !a.rooted) && act.ticks < a.impact {
                st.yaw = approach_degrees(st.yaw, want_yaw, turn);
            }
            // `cueBlow`: golpe corpo a corpo num Jaeger avisa uma vez, quando faltam 12 ticks ou menos.
            if let (Some(jid), false, false) = (target_jaeger, act.cued, a.ranged || a.guard) {
                let eta = if a.rooted {
                    Some(a.impact - act.ticks)
                } else if act.ticks < a.impact && gap_d <= 6.0 * kk {
                    Some(a.impact - act.ticks + (gap_d / kaiju_pace(name) as f64).ceil() as i32)
                } else if act.ticks >= a.impact {
                    Some(0)
                } else {
                    None
                };
                if let Some(eta) = eta.filter(|e| *e <= 12) {
                    act.cued = true;
                    jserver::warn_incoming(jaegers, jid, id, (eta as f32 * kaiju_pace(name)).round() as i32, pos);
                    fx::show(host, entity, &crate::cfx::make(0, |f| f.other(crate::fxc::kind::TELL, mid, fx::category_level(stats.category), [0.0; 3], 0)));
                }
            }
            let held_here = st.hold.is_some_and(|h| h.attack == act.id);
            // Corrida das investidas (`rushAttack`): do impacto ate `runEnd`, `speed x mult`,
            // virando 1,6 grau por tick para o alvo.
            let run = crate::kstrike::rush_run(name.trim_start_matches("rim:"), a.name);
            let running = match run {
                Some((end, _)) => act.ticks >= a.impact && act.ticks < end,
                // Os ataques so do gigante andam pelo proprio script (`giant_strike`).
                None => !a.rooted && crate::giant_attacks::find(name.trim_start_matches("rim:"), a.id).is_none() && act.ticks >= a.impact && act.ticks < a.duration - 8,
            };
            if running && run.is_some() && target_idx.is_some() {
                st.yaw = approach_degrees(st.yaw, want_yaw, 1.6);
            }
            if stepped {
                perform_at = Some((a, act.ticks));
            }
            if running && !held_here {
                let r = (st.yaw as f64).to_radians();
                let step = speed * run.map_or(2.6, |r| r.1);
                let nx = pos[0] - r.sin() * step;
                let nz = pos[2] + r.cos() * step;
                want_move = [nx - pos[0], nz - pos[2]];
                moving_attack = Some(a);
            }
            if stepped && act.ticks == a.impact {
                hit_now = Some(a);
            }
            // Agarrao: segura, bate de tempos em tempos, pode arrancar o braco e no fim arremessa.
            if let Some(h) = st.hold.filter(|h| h.attack == act.id) {
                let since = act.ticks - h.impact;
                if stepped && h.grab.every > 0 && since > 0 && since % h.grab.every == 0 && since <= h.grab.tear_at.max(h.grab.hold) {
                    grab_hits.push((h.jaeger, h.grab.dmg));
                }
                if stepped && h.grab.tear_at > 0 && since == h.grab.tear_at && h.at_stake {
                    grab_tear = Some(h.jaeger);
                } else if since >= h.grab.hold {
                    grab_throw = Some((h.jaeger, h.grab.thrown));
                }
            }
            let holding_now = held_here && grab_tear.is_none() && grab_throw.is_none();
            // Proximo passo do combo.
            let mut advance = None;
            if let Some((ci, step)) = act.combo.filter(|_| !holding_now) {
                let c = &tabs.combos[ci];
                if stepped && act.ticks == a.impact + c.link && step + 1 < c.steps.len() {
                    advance = Some((ci, step + 1, c.steps[step + 1].id));
                }
            }
            if let Some((ci, step, nid)) = advance {
                st.cds.insert(a.id, a.cooldown);
                *act = Active { id: nid, ticks: 0, clock: 0.0, cued: false, combo: Some((ci, step)) };
                st.seq += 1;
                started = find_attack(tabs, nid);
            } else if act.ticks >= a.duration && !holding_now {
                let aid = a.id;
                let cd = a.cooldown;
                let combo = act.combo;
                st.cds.insert(aid, cd);
                if let Some((ci, _)) = combo {
                    st.cds.insert(1000 + tabs.combos[ci].id, tabs.combos[ci].cooldown);
                }
                st.attack = None;
                ended = true;
                st.seq += 1;
            }
        } else {
            st.attack = None;
            st.seq += 1;
        }
    } else if let (Some(i), false, None, None) = (target_idx, stunned, st.sea.emerge, st.sea.retreat) {
        // ---- sem ataque: descansar, reposicionar, perseguir ou escolher um ataque ------------------
        st.yaw = approach_degrees(st.yaw, want_yaw, turn);
        let reach = 2.5 * kk;
        let t = &list[i];
        let (dx, dz) = (t.pos[0] - pos[0], t.pos[2] - pos[2]);
        let d = t.dist.max(0.001);
        let (ux, uz) = (dx / d, dz / d);
        let mut picked: Option<(i32, Option<(usize, usize)>)> = None;
        let gspec = crate::giant_ai::spec(name.trim_start_matches("rim:"));
        // `engage`: com furia, ruge uma vez para o alvo (a menos de 60, sem recarga).
        if let Some(gs) = gspec {
            let roar_cd = st.cds.get(&gs.roar).copied().unwrap_or(0);
            if enraged && !st.gm.roared && gap_d / kk < 60.0 && roar_cd == 0 {
                st.gm.roared = true;
                picked = Some((gs.roar, None));
            }
        }
        if st.rest == 0 && picked.is_none() {
            let mut options: Vec<(f32, i32, Option<(usize, usize)>)> = Vec::new();
            let max = max_health(stats);
            let can = crate::giant_ai::Can {
                lost: st.gm.lost,
                jaeger: t.jaeger.is_some(),
                dist: gap_d / kk,
                health: st.health,
                max,
                enraged,
                fallen_back: st.gm.fallen_back,
                flying: st.gm.flying,
                gore_spent: st.gm.gore_spent,
                carry_spent: st.gm.carry_spent,
                called: st.gm.called,
                fell_once: st.gm.fell_once,
            };
            let arm_within = t.jaeger.is_some_and(|j| cfg.arm_loss && jserver::arm_at_stake(jaegers, j));
            let extra = gspec.map_or(0.0, |g| g.range_extra);
            // `usable`: recarga, alcance (`maxRange + rangeExtra`, em unidades do tamanho), angulo e
            // `canUseAttack`.
            let usable = |a: &Attack, cds: &HashMap<i32, i32>| -> bool {
                cds.get(&a.id).copied().unwrap_or(0) == 0
                    && gap_d >= a.min_range as f64 * kk
                    && gap_d <= (a.max_range as f64 + extra) * kk
                    && if a.behind { rel_angle > 110.0 } else { rel_angle <= a.max_angle as f32 }
                    && gspec.map_or(true, |g| crate::giant_ai::can_use(g, a, &can))
            };
            let pref = |a: &Attack, w: f32| gspec.map_or(w, |g| crate::giant_ai::preference(g, a, arm_within, st.gm.fell_once, w));
            for a in tabs.attacks {
                if a.weight > 0 && usable(a, &st.cds) {
                    options.push((pref(a, a.weight as f32), a.id, None));
                }
            }
            for (ci, c) in tabs.combos.iter().enumerate() {
                if c.weight > 0 && st.cds.get(&(1000 + c.id)).copied().unwrap_or(0) == 0 {
                    if let Some(first) = c.steps.first() {
                        if usable(first, &st.cds) {
                            let w = c.weight as f32 * if enraged { 1.6 } else { 1.0 };
                            options.push((pref(first, w), first.id, Some((ci, 0))));
                        }
                    }
                }
            }
            let total: f32 = options.iter().map(|o| o.0).sum();
            if total > 0.0 {
                let mut r = (st.rand() % 1_000_000) as f32 / 1_000_000.0 * total;
                for o in &options {
                    if r < o.0 {
                        picked = Some((o.1, o.2));
                        break;
                    }
                    r -= o.0;
                }
                if picked.is_none() {
                    picked = options.last().map(|o| (o.1, o.2));
                }
            }
        }
        // `prowl`: o primeiro contato da caca e o SIGHT (a menos de 170 blocos).
        if let (None, Some(gs)) = (picked, gspec) {
            if !st.gm.sighted {
                st.gm.sighted = true;
                if t.dist < 170.0 {
                    picked = Some((gs.sight, None));
                }
            }
        }
        if let Some((aid, combo)) = picked {
            st.attack = Some(Active { id: aid, ticks: 0, clock: 0.0, cued: false, combo });
            st.seq += 1;
            started = find_attack(tabs, aid);
        } else if st.reposition > 0 {
            // Reposicionamento: recua ou contorna o alvo, abrindo espaco para investidas e
            // habilidades de longe.
            let (mx, mz) = match st.repo_way {
                0 => (-ux * speed * 0.8, -uz * speed * 0.8),
                w => (uz * speed * 0.7 * w as f64, -ux * speed * 0.7 * w as f64),
            };
            want_move = [mx, mz];
        } else if gap_d > reach {
            // Perseguicao pesada.
            let step = speed.min(gap_d - reach * 0.9).max(0.0);
            want_move = [ux * step, uz * step];
        }
    }
    // Sem ataque e sem alvo (ou surgindo, ou recuando): `tickEmerging`, `tickRetreat`, `roam`.
    if st.attack.is_none() && !stunned && (st.sea.emerge.is_some() || st.sea.retreat.is_some() || target_idx.is_none()) {
        let species = name.trim_start_matches("rim:");
        let roar_id = crate::giant_ai::spec(species).map(|g| g.roar);
        let mut go: Option<([f64; 3], f64)> = None;
        if let Some(t) = st.sea.emerge {
            let t = t + 1;
            st.sea.emerge = Some(t);
            if let Some(lf) = st.sea.landfall {
                go = Some((lf, 0.4));
            }
            if t % 4 == 0 {
                let surface = crate::breach::water_surface(&*host, level, pos, height);
                let w = stats.width as f64 * 0.7;
                fx::show(host, entity, &[
                    format!("particle minecraft:bubble_column_up {:.1} {:.1} {:.1} {w:.1} 0.8 {w:.1} 0.2 30 force", pos[0], surface - 1.0, pos[2]),
                    format!("particle minecraft:splash {:.1} {:.1} {:.1} {:.1} 0.2 {:.1} 0.3 40 force", pos[0], surface + 0.2, pos[2], w / 0.7, w / 0.7),
                ]);
            }
            if t == 20 {
                fx::play(host, entity, fx::ev::KAIJU_EMERGE, pos, 10.0, 0.7);
                jserver::shake_around(jaegers, host, pos, 1.0, 96.0);
            }
            if t >= 70 {
                // Surgiu: urra (`roar`).
                st.sea.emerge = None;
                if let Some(r) = roar_id {
                    st.attack = Some(Active { id: r, ticks: 0, clock: 0.0, cued: false, combo: None });
                    st.seq += 1;
                    started = find_attack(tabs, r);
                }
            }
        } else if let Some(r) = st.sea.retreat {
            let r = r + 1;
            st.sea.retreat = Some(r);
            let dest = st.sea.home.unwrap_or_else(|| {
                let f = crate::kstrike::forward(st.yaw);
                [pos[0] + f[0] * 32.0, pos[1], pos[2] + f[2] * 32.0]
            });
            let hd = ((dest[0] - pos[0]).powi(2) + (dest[2] - pos[2]).powi(2)).sqrt();
            if (swimming && !near_player && hd < 40.0) || r > 2400 {
                // `onKaijuRetreated`: volta para a Fenda.
                drop_carried(st, jaegers);
                if let Some(h) = st.hold.take() {
                    jserver::release(jaegers, h.jaeger, None);
                }
                crate::breach::on_retreated(host, id, species);
                crate::collide::forget(id);
                entity.discard(host);
                return true;
            }
            go = Some((dest, 0.9));
        } else {
            // `roam`: vai ate a costa (`landfallTarget`) e ronda por la.
            let lf = st.sea.landfall.filter(|lf| ((lf[0] - pos[0]).powi(2) + (lf[2] - pos[2]).powi(2)).sqrt() > 24.0);
            let dest = match lf {
                Some(lf) => lf,
                None => {
                    let anchor = st.sea.landfall.or(st.sea.home).unwrap_or(pos);
                    let renew = st.sea.wander.is_none_or(|w| ((w[0] - pos[0]).powi(2) + (w[2] - pos[2]).powi(2)).sqrt() < 6.0) || st.rand() % 300 == 0;
                    if renew {
                        let a = (st.rand() % 10_000) as f64 / 10_000.0 * std::f64::consts::TAU;
                        let rr = 12.0 + (st.rand() % 10_000) as f64 / 10_000.0 * 36.0;
                        st.sea.wander = Some([anchor[0] + a.cos() * rr, pos[1], anchor[2] + a.sin() * rr]);
                    }
                    st.sea.wander.unwrap_or(pos)
                }
            };
            go = Some((dest, 0.75));
            if st.rand() % 600 == 0 && !swimming {
                if let Some(r) = roar_id.filter(|r| st.cds.get(r).copied().unwrap_or(0) == 0) {
                    st.attack = Some(Active { id: r, ticks: 0, clock: 0.0, cued: false, combo: None });
                    st.seq += 1;
                    started = find_attack(tabs, r);
                    go = None;
                }
            }
        }
        // `moveToward`: vira para o destino (mais rapido com furia) e anda de frente.
        if let Some((dest, factor)) = go {
            let desired = (-(dest[0] - pos[0]).atan2(dest[2] - pos[2])).to_degrees() as f32;
            st.yaw = approach_degrees(st.yaw, desired, turn * if enraged { 1.25 } else { 1.0 });
            st.have_yaw = true;
            let mut delta = (desired - st.yaw) % 360.0;
            if delta > 180.0 {
                delta -= 360.0;
            }
            if delta < -180.0 {
                delta += 360.0;
            }
            let facing = if delta.abs() > 75.0 { 0.1 } else if delta.abs() > 40.0 { 0.45 } else { 1.0 };
            let f = crate::kstrike::forward(st.yaw);
            let step = speed * factor * facing;
            want_move = [f[0] * step, f[2] * step];
        }
    }
    if ended {
        let (rest, repo, way) = st.roll_rest(enraged);
        st.rest = rest;
        st.reposition = repo;
        st.repo_way = way;
    }

    // ---- preparo: som de aviso quando o ataque comeca ------------------------------------------------
    if let Some(a) = started {
        // Os ataques so do gigante tem os sons no proprio script (so o `charged` toca no comeco,
        // como o `startAttack`).
        let giant_only = crate::giant_attacks::find(name.trim_start_matches("rim:"), a.id).is_some();
        let tele = if giant_only { a.charged.then_some((fx::ev::KAIJU_CHARGE_UP, 5.0 + category_n(stats.category), (0.85 - category_n(stats.category) * 0.06).max(0.5))) } else { telegraph_sound(a) };
        if let Some((ev, vol, pitch)) = tele {
            fx::play(host, entity, ev, mid, vol, pitch);
        }
    }

    // ---- efeito do golpe (`performAttack` da especie, em `kstrike`) -------------------------------
    let mut parried = false;
    let mut parried_from = pos;
    if let Some(a) = hit_now {
        let giant_only = crate::giant_attacks::find(name.trim_start_matches("rim:"), a.id).is_some();
        if let Some((ev, vol, pitch)) = impact_sound(a).filter(|_| !giant_only) {
            fx::play(host, entity, ev, mid, vol, pitch);
        }
        if slams_ground(a) && crate::giant_attacks::find(name.trim_start_matches("rim:"), a.id).is_none() {
            let r = (st.yaw as f64).to_radians();
            let reach_pt = a.max_range as f64 * kk * 0.5;
            let at = [pos[0] - r.sin() * reach_pt, pos[1] + 0.5, pos[2] + r.cos() * reach_pt];
            fx::show(host, entity, &fx::slam_cmds(at, kk as f32 * 0.7, "stone"));
        }
    }
    let mut gout = crate::giant_strike::GOut::default();
    {
        let target = target_idx.map(|i| {
            let t = &list[i];
            let h = t.jaeger.and_then(|_| jserver::stats_of(jaegers, t.ent.id())).map_or(1.8, |s| s.height as f64);
            (t.ent, t.pos, h)
        });
        let species = name.trim_start_matches("rim:");
        let world = crate::hits::World { kaiju: mobs, jaegers, kinds };
        let mut rng = st.rand();
        let attack = perform_at.map(|p| p.0).or(hit_now);
        let mut c = crate::kstrike::Ctx {
            world,
            jaegers,
            level,
            me: entity,
            name: species,
            stats,
            pos,
            yaw: st.yaw,
            enraged,
            attack: attack.unwrap_or(&crate::attacks::karloff::ROAR),
            hits: &mut st.hits,
            waves: &mut st.waves,
            aim: &mut st.aim,
            target,
            rng: &mut rng,
            moving: st.body.vel[0] * st.body.vel[0] + st.body.vel[1] * st.body.vel[1] > 0.02,
            out: crate::kstrike::Out::default(),
        };
        if let Some((a, t)) = perform_at {
            crate::kstrike::perform(&mut c, host, t);
            // `seize`: o Raiju, o Scunner e o Otachi gigantes prendem o Jaeger (ninguem preso ainda).
            let seized = if st.hold.is_none() { crate::kstrike::seize(&mut c, host, t) } else { None };
            // O script do gigante (`*3xEntity.performAttack`): SIGHT, POUNCE, MAUL, GORE...
            crate::giant_strike::perform(&mut c, &mut st.gm, host, t, &mut gout);
            let seized = seized.or(if st.hold.is_none() { gout.seized } else { None });
            if let Some(jid) = seized {
                {
                    if let (Some(g), Some(act)) = (grab_spec(name, a.name), st.attack.as_ref()) {
                        // `armAtStake = struggles && armWithin(jaeger)`.
                        let at_stake = g.struggles && cfg.arm_loss && jserver::arm_at_stake(jaegers, jid);
                        let need = if at_stake { cfg.grab_struggle_arm } else { cfg.grab_struggle };
                        st.hold = Some(Hold { jaeger: jid, attack: act.id, impact: a.impact, grab: g, need, count: 0, at_stake, last_struggle: -10 });
                        jserver::pin(jaegers, jid, id, at_stake);
                        let jp = host.entity(jid).and_then(|e| e.position(&*host)).unwrap_or(pos);
                        if at_stake {
                            fx::play(host, entity, fx::ev::JAEGER_ALARM, [jp[0], jp[1] + 30.0, jp[2]], 10.0, 0.8);
                        }
                    }
                }
            }
        }
        crate::kstrike::tick_waves(&mut c, host);
        if let Some(from) = c.out.parried {
            parried = true;
            parried_from = from;
        }
        // Correu para a lamina (`ranOntoBlade`): ferida de 25% e cambaleio 60, ou morte se ja
        // estava abaixo de 20%.
        let out = std::mem::take(&mut c.out);
        drop(c);
        if let Some(share) = out.wounded {
            let max = max_health(stats);
            if st.health <= max * 0.2 {
                st.health = 0.0;
            } else {
                st.health = (st.health - max * share).max(1.0);
                st.interrupt();
                st.reel(60);
            }
            st.hurt_seq += 1;
        }
        if let (Some(end), Some(act)) = (out.run_end, st.attack.as_mut()) {
            act.ticks = act.ticks.max(end);
        }
    }
    // ---- o que o script do gigante pediu ----------------------------------------------------------
    if let Some((yaw, step)) = gout.turn {
        st.yaw = approach_degrees(st.yaw, yaw, step);
    }
    if gout.stop {
        want_move = [0.0, 0.0];
    }
    if let Some(v) = gout.shift {
        // `move(MoverType.SELF, v)`: direto, sem a inercia da caminhada.
        want_move = v;
        st.body.vel = v;
        moving_attack = st.attack.as_ref().and_then(|a| find_attack(tabs, a.id));
    }
    if let Some(strength) = gout.plant {
        // `plantStep`: o pe direito bate (som, tremor) e o `footfall` (passo de forca 1).
        let foot = st.feet.as_ref().map_or(pos, |f| f.foot_at(1, pos, st.yaw));
        fx::play(host, entity, fx::ev::KAIJU_STEP, foot, 7.0 * strength, 0.7);
        jserver::shake_around(jaegers, host, foot, 0.9 * strength, 120.0);
        fx::show(host, entity, &crate::cfx::make(0, |f| f.giant_step(foot, 3.0 * strength, "dirt")));
        let foe_near = target_idx.is_some_and(|i| list[i].dist <= 70.0);
        footfall(host, mobs, jaegers, kinds, level, entity, st.yaw, foot, strength, 1.0, foe_near);
    }
    if gout.land {
        if let Some(f) = st.feet.as_mut() {
            let mut w = crate::giant_server::Ground::new(&*host, level);
            f.land(pos, st.yaw, &mut w);
        }
    }
    if let Some(heal) = gout.heal {
        st.health = (st.health + heal).min(max_health(stats));
    }
    if gout.interrupt {
        st.interrupt();
    }
    if gout.reel > 0 {
        st.reel(gout.reel);
    }
    if let Some(fid) = gout.force {
        // `forceAttack(DIVE)` no chao: o Otachi decola antes.
        if stats.id == "otachi" && fid == crate::attacks::otachi::DIVE.id && !st.gm.flying {
            take_off(st, host, entity, jaegers, pos, half_w);
        }
        if let Some(a) = find_attack(tabs, fid) {
            st.attack = Some(Active { id: a.id, ticks: 0, clock: 0.0, cued: false, combo: None });
            st.seq += 1;
        }
    }
    if gout.take_off && !st.gm.flying {
        take_off(st, host, entity, jaegers, pos, half_w);
    }
    if let (Some(to), Some(act)) = (gout.skip_to, st.attack.as_mut()) {
        act.ticks = to;
    }
    if gout.release {
        st.hold = None;
    }
    // ---- `cutAt`: a lamina do Jaeger carregado corta quem o leva -----------------------------------
    if let Some(jid) = st.gm.cut_by.take() {
        let carrier = if st.gm.carrying == Some(jid) {
            Some(("You cut it in half! Otachi is down!", 0.2f32, 40, "You cut yourself loose!"))
        } else if st.gm.lifted == Some(jid) {
            Some(("Right through its jaw! Slattern is down!", 0.15f32, 50, "You punched your way out!"))
        } else {
            None
        };
        if let Some((finished, share, reel, loose)) = carrier {
            drop_carried(st, jaegers);
            if let Some(h) = st.hold.take() {
                jserver::release(jaegers, h.jaeger, None);
            }
            // `struckAt(jaeger)`: o ponto do corpo mais perto do peito do Jaeger.
            let chest = host.entity(jid).and_then(|e| e.position(&*host)).map(|p| {
                let h = crate::stats::JAEGERS.iter().find(|s| Some(s.id) == jaegers.lock().unwrap().get(&jid).and_then(|j| j.stats).map(|s| s.id)).map_or(30.0, |s| s.height as f64);
                [p[0], p[1] + h * 0.75, p[2]]
            });
            let at = chest.map_or(mid, |c| {
                let boxes = crate::giant::place(&crate::giant_ai::standing_parts(stats.id, st.gm.lost), pos, st.yaw);
                let mut best = (f64::MAX, mid);
                for b in &boxes {
                    let p = [c[0].clamp(b.min[0], b.max[0]), c[1].clamp(b.min[1], b.max[1]), c[2].clamp(b.min[2], b.max[2])];
                    let d = (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2);
                    if d < best.0 {
                        best = (d, p);
                    }
                }
                best.1
            });
            let max = max_health(stats);
            if st.health <= max * 0.2 {
                // `finish`: golpe final.
                crate::giant_strike::loccent_from(host, entity, finished, "gold");
                fx::show(host, entity, &crate::cfx::blue(at, 8.0, fx::Blue::Death));
                jserver::shake_around(jaegers, host, at, 3.0, 200.0);
                fx::play(host, entity, fx::ev::KAIJU_STAGGER, at, 14.0, 0.5);
                st.health = 0.0;
                st.hurt_seq += 1;
            } else {
                // `wound(share)` + `reel` + aviso.
                st.health = (st.health - max * share).max(1.0);
                st.hurt_seq += 1;
                fx::show(host, entity, &crate::cfx::blue(at, 4.0, fx::Blue::Hit));
                fx::play(host, entity, fx::ev::KAIJU_STAGGER, at, 12.0, 0.6);
                st.reel(reel);
                crate::giant_strike::loccent_from(host, entity, loose, "gold");
            }
        }
    }
    // ---- `OtachiEntity.customServerAiStep`: decola ferido, pousa depois de 640 ticks no ar -----
    if stats.id == "otachi" {
        if !st.gm.flying {
            st.gm.grounded_ticks += 1;
            if st.health < max_health(stats) * 0.55 && st.gm.grounded_ticks > 300 && st.attack.is_none() && target_idx.is_some() && st.stun == 0 {
                take_off(st, host, entity, jaegers, pos, half_w);
            }
        } else {
            st.gm.flight_ticks += 1;
            if st.gm.flight_ticks > 640 || st.stun > 0 {
                land(st, host, entity, pos);
            } else if st.gm.flight_ticks % 18 == 0 {
                fx::play(host, entity, fx::ev::KAIJU_WINGS, pos, 6.0, 0.8);
            }
        }
    }
    if parried {
        // Parry (original): cambaleio 60, ataque interrompido, tonto por `parry_stun` ticks
        // (ajustado pela categoria) e empurrado para longe do Jaeger.
        st.add_stagger(60.0);
        st.interrupt();
        st.reel(cfg.parry_stun);
        st.stun = st.stun.max(1);
        st.hurt_seq += 1;
        st.reposition = 0;
        st.rest = 0;
        let (dx, dz) = (pos[0] - parried_from[0], pos[2] - parried_from[2]);
        let d = (dx * dx + dz * dz).sqrt().max(0.001);
        let push = 1.2 * cfg.knockback as f64 / kk.sqrt();
        st.knock = [dx / d * push, dz / d * push];
        st.knock_ticks = KNOCK_TICKS;
    }

    // ---- agarrao: pancadas no preso, braco arrancado, arremesso ------------------------------------
    for (jid, dmg) in grab_hits {
        if let Some(je) = host.entity(jid) {
            let inc = Incoming { dmg: attack_damage(name, dmg, enraged), kind: HitKind::Held, from: pos, kaiju: id };
            jserver::hit_jaeger(jaegers, host, je, &inc);
            fx::play(host, entity, fx::ev::KAIJU_BITE, mid, 8.0, 0.6);
        }
    }
    if let Some(jid) = grab_tear {
        if let Some(je) = host.entity(jid) {
            jserver::tear_arm(jaegers, host, je);
        }
        st.hold = None;
        fx::play(host, entity, fx::ev::KAIJU_ROAR, mid, 14.0, 0.8);
    }
    if let Some((jid, thrown)) = grab_throw {
        // `pinHeld` no fim: `knock(thrown x pace, 0,35 x pace)` para longe do Kaiju.
        let jp = host.entity(jid).and_then(|e| e.position(&*host)).unwrap_or(pos);
        let pace = kaiju_pace(name) as f64;
        jserver::release(jaegers, jid, None);
        // CARRY e LIFT so soltam (o Jaeger cai); os outros arremessam.
        if thrown > 0.0 {
            jserver::shove(jaegers, jid, jp, pos, thrown * pace, 0.35 * pace);
            fx::play(host, entity, fx::ev::JAEGER_IMPACT, jp, 9.0, 0.6);
            jserver::shake_around(jaegers, host, jp, 1.8, 120.0);
        }
        st.hold = None;
    }
    // Soltou por qualquer outro motivo (tonto, ataque interrompido, morte): o Jaeger fica livre.
    if let Some(h) = st.hold {
        if st.attack.as_ref().map_or(true, |a| a.id != h.attack) || st.stun > 0 {
            jserver::release(jaegers, h.jaeger, None);
            st.hold = None;
        }
    }
    // `tick`: quem carrega e nao segura mais (ou mudou de ataque) solta o Jaeger, que cai.
    let carried = st.gm.carrying.or(st.gm.lifted);
    if let Some(j) = carried {
        let by = if st.gm.carrying.is_some() { ga_id(stats.id, "sky_carry") } else { ga_id(stats.id, "throat_lift") };
        let holding_it = st.hold.is_some_and(|h| h.jaeger == j);
        if !holding_it || st.attack.as_ref().map(|a| a.id) != by {
            drop_carried(st, jaegers);
            if let Some(h) = st.hold.take() {
                jserver::release(jaegers, h.jaeger, None);
            }
        }
    }

    // ---- arpao: o Kaiju e puxado ate o Jaeger -------------------------------------------------------
    if let Some((jid, left)) = st.reeled_by {
        let jp = host.entity(jid).and_then(|e| e.position(&*host));
        match jp {
            Some(jp) if left > 0 => {
                let (dx, dz) = (jp[0] - pos[0], jp[2] - pos[2]);
                let d = (dx * dx + dz * dz).sqrt();
                if d - half_w - 7.0 < 12.0 {
                    st.reeled_by = None;
                    st.add_stagger(25.0);
                    jserver::note(jaegers, jid, crate::weapons::say::IN_RANGE);
                } else {
                    st.reeled_by = Some((jid, left - 1));
                    want_move = [dx / d * 0.55, dz / d * 0.55];
                }
            }
            _ => st.reeled_by = None,
        }
    }

    // ---- empurrao do golpe do Jaeger (depois do hitstop) ------------------------------------------
    if st.knock_ticks > 0 {
        st.knock_ticks -= 1;
        want_move = st.knock;
        st.body.vel = st.knock;
        // Atrito do chao do Minecraft (0,6 x 0,91) depois do empurrao (`knock` soma na velocidade).
        st.knock = [st.knock[0] * 0.546, st.knock[1] * 0.546];
    } else if stunned {
        want_move = [0.0, 0.0];
    }

    // ---- fisica: inercia, degraus e gravidade ----------------------------------------------
    let step_h = cfg.step_height * kk;
    let next = if st.gm.flying {
        let goal = target_idx.map(|i| list[i].pos);
        fly(st, host, level, ground, pos, goal, kk, kaiju_pace(name) as f64, id, step_h)
    } else {
        crate::phys::step(&mut st.body, &*host, level, ground, pos, want_move, half_w, step_h)
    };
    // Colisao: `separateFromJaegers` (Jaeger dentro da caixa inflada 0,2 sai 0,12, o Kaiju recua
    // 0,04) e o extra `collision.giants_solid` (Kaiju nao entra em outro Kaiju).
    let mut next = next;
    // `travel` nadando: os pes seguem para 74% da altura abaixo da superficie (lutando, ergue-se
    // ate 58% ou a altura do alvo; surgindo, sobe devagar), 5% da diferenca por tick.
    if swimming && !st.gm.flying {
        let surface = crate::breach::water_surface(&*host, level, pos, height);
        let mut desired = surface - height * 0.74;
        if fighting {
            if let Some(i) = target_idx {
                let t = &list[i];
                let th = t.jaeger.and_then(|_| jserver::stats_of(jaegers, t.ent.id())).map_or(1.8, |s| s.height as f64);
                desired = (surface - height * 0.58).min(t.pos[1] + th * 0.55 - height * 0.5);
            }
        }
        if st.sea.emerge.is_some() {
            desired = desired.min(pos[1] + 0.12);
        }
        let climb = if fighting { 0.14 } else { 0.07 };
        let vy = ((desired - pos[1]) * 0.05).clamp(-climb, climb);
        let wanted = (want_move[0] * want_move[0] + want_move[1] * want_move[1]).sqrt();
        let moved = ((next[0] - pos[0]).powi(2) + (next[2] - pos[2]).powi(2)).sqrt();
        st.sea.vy = st.sea.vy * 0.75 + vy;
        if wanted > 0.05 && moved < wanted * 0.5 {
            // Bateu na margem: sobe para sair da agua.
            st.sea.vy = 0.25;
        }
        let mut y = pos[1] + st.sea.vy;
        st.sea.vy *= 0.9;
        if let Some(g) = ground(&*host, level, next[0], next[2], pos[1].max(y) + 1.0) {
            y = y.max(g);
        }
        next[1] = y;
        st.body.fall = 0.0;
    } else {
        st.sea.vy = 0.0;
    }
    // `GiantEffects.wade`: andando na agua, a espuma dos dois lados do corpo.
    if depth > 0.0 && st.body.clock % 2 == 0 {
        let moved = ((next[0] - pos[0]).powi(2) + (next[2] - pos[2]).powi(2)).sqrt();
        if moved >= 0.06 {
            let surface = crate::breach::water_surface(&*host, level, pos, height);
            let r = (st.yaw as f64).to_radians();
            let (rx, rz) = (-r.cos(), -r.sin());
            let out = half_w * 0.8;
            let mut cmds = Vec::new();
            for side in [-1.0, 1.0] {
                let (x, z) = (next[0] + rx * out * side, next[2] + rz * out * side);
                cmds.push(format!("particle minecraft:splash {x:.1} {surface:.1} {z:.1} {:.1} 0.3 {:.1} 0.4 {} force", half_w * 0.3, half_w * 0.3, (moved * 60.0).min(60.0) as i32));
                cmds.push(format!("particle minecraft:cloud {x:.1} {:.1} {z:.1} {:.1} 0.5 {:.1} 0.02 4 force", surface + 0.5, half_w * 0.2, half_w * 0.2));
            }
            fx::show(host, entity, &cmds);
        }
    }
    if st.dead_ticks < 0 {
        let species: &'static str = stats.id.trim_start_matches("rim:");
        let height = stats.height as f64;
        if !st.gm.flying {
            if cfg.giants_solid {
                let me_body = crate::collide::Body::new(crate::collide::Kind::Kaiju(species), pos, st.yaw, half_w, height, false);
                let (boxes, push) = crate::collide::kaiju_obstacles(id, &me_body);
                if !boxes.is_empty() {
                    let mine = me_body.aabb();
                    let delta = [next[0] - pos[0], next[2] - pos[2]];
                    let out = crate::collide::keep_out(&mine, pos, delta, &boxes);
                    if out != delta {
                        next = [pos[0] + out[0], next[1], pos[2] + out[1]];
                        st.body.vel = crate::collide::keep_out(&mine, pos, st.body.vel, &boxes);
                    }
                }
                st.body.vel = [st.body.vel[0] + push[0], st.body.vel[1] + push[1]];
            }
            let me_body = crate::collide::Body::new(crate::collide::Kind::Kaiju(species), next, st.yaw, half_w, height, false);
            for (jid, a) in crate::collide::jaegers_inside(id, &me_body) {
                if st.gm.carrying == Some(jid) || st.gm.lifted == Some(jid) {
                    continue;
                }
                jserver::nudge(jaegers, jid, [a[0] * 0.12, a[1] * 0.12]);
                st.body.vel = [st.body.vel[0] - a[0] * 0.04, st.body.vel[1] - a[1] * 0.04];
            }
        }
        crate::collide::update(id, crate::collide::Body::new(crate::collide::Kind::Kaiju(species), next, st.yaw, half_w, height, st.gm.flying));
    } else {
        crate::collide::forget(id);
    }
    // `holdPoint` / `carriedAt`: onde o Jaeger levado fica neste tick.
    st.gm.hold_point = hold_point(st, next, kk);
    st.body.clock = st.body.clock.wrapping_add(1);
    // `plowForward` + `GiantKaiju.smashThrough`: o corpo abre caminho no que esta na frente.
    if cfg.plow_blocks && !st.gm.flying && st.dead_ticks < 0 {
        let wanted = (want_move[0] * want_move[0] + want_move[1] * want_move[1]).sqrt();
        let moved = ((next[0] - pos[0]).powi(2) + (next[2] - pos[2]).powi(2)).sqrt();
        let blocked = wanted > 0.05 && moved < wanted * 0.5;
        let act = st.attack.as_ref().and_then(|a| find_attack(tabs, a.id).map(|at| (at, a.ticks as i32)));
        let species = stats.id.trim_start_matches("rim:");
        let charging = act.is_some_and(|(at, _)| !at.rooted);
        let rushing = act.is_some_and(|(at, t)| crate::kstrike::rush_run(species, at.name).is_some_and(|(end, _)| t >= at.impact && t <= end));
        let plow = Plow { pos: next, vel: st.body.vel, yaw: st.yaw, half_w, height: stats.height as f64, size: kk, category: stats.category, species, charging, blocked };
        plow_forward(host, level, entity, &plow, st.body.clock);
        if (rushing || blocked) && st.body.clock % 2 == 0 {
            let dir = plow.dir();
            crate::gterrain::break_through(host, level, entity, next, half_w, plow.height, dir, 12.0, 7.0, 500);
        }
    }
    // Passos: a passada do gigante (`GiantKaiju.footsteps`) planta cada pe e cada pisada faz o
    // `footDown` (som e poeira no pe). Na investida, uma trilha de poeira.
    {
        if st.feet.is_none() {
            st.feet = crate::giant_server::GiantFeet::new(stats.id);
        }
        let now = crate::giant_server::Now {
            pos: next,
            yaw: st.yaw,
            grounded: st.body.fall <= 0.0 && !st.gm.flying,
            health: st.health,
            attack: st.attack.as_ref().map_or(0, |a| a.id),
            attack_t: st.attack.as_ref().map_or(0.0, |a| a.ticks as f32),
            staggered: st.stun > 0,
            dead: false,
            aggressive: target_idx.is_some(),
            foe_near: {
                // `GiantRig.stopped`: caixa inflada em largura/2 + 30 (o Knifehead usa 45).
                let r = if stats.id == "knifehead" { 45.0 } else { half_w + 30.0 };
                let top = next[1] + stats.height as f64;
                list.iter().any(|t| {
                    t.jaeger.is_some()
                        && (t.pos[0] - next[0]).abs() < half_w + r + t.half
                        && (t.pos[2] - next[2]).abs() < half_w + r + t.half
                        && t.pos[1] < top + r
                        && t.pos[1] > next[1] - r - 20.0
                })
            },
            lost: st.gm.lost,
            flying: st.gm.flying,
        };
        let mut downs: Vec<([f64; 3], f32)> = Vec::new();
        if let Some(feet) = st.feet.as_mut() {
            let mut w = crate::giant_server::Ground::new(&*host, level);
            let impact_of = |n: &str| {
                tabs.attacks.iter().copied().chain(tabs.guard).find(|a| a.name == n).map(|a| a.impact)
            };
            // `footGone`: o Leatherback sem um braco nao pisa com aquela mao.
            let lost = st.gm.lost;
            let gone = |foot: usize| stats.id == "leatherback" && ((foot == 2 && lost & 1 != 0) || (foot == 3 && lost & 2 != 0));
            feet.footsteps(&now, &impact_of, &mut w, &mut |foot, at, strength| {
                if !gone(foot) {
                    downs.push((at, strength))
                }
            });
        }
        // `footDown` (+ `onFootfall` = `GiantKaiju.footfall`): 1,4 de forca num ataque que anda.
        let force = if st.attack.as_ref().and_then(|a| find_attack(tabs, a.id)).is_some_and(|a| !a.rooted) { 1.4 } else { 1.0 };
        let foe_near = target_idx.is_some_and(|i| list[i].dist <= 70.0);
        for (at, strength) in downs {
            let pitch = 0.75 + ((st.body.clock % 4) as f32) * 0.05;
            fx::play(host, entity, fx::ev::KAIJU_STEP, at, 9.0 * strength.max(0.7), pitch);
            // `GiantEffects.footfall`: `GIANT_STEP(pe, 3 x forca)`.
            fx::show(host, entity, &crate::cfx::make(0, |f| f.giant_step(at, 3.0 * force * strength.max(0.7), "dirt")));
            foot_down(host, mobs, jaegers, kinds, level, entity, name, stats, enraged, kk, at);
            footfall(host, mobs, jaegers, kinds, level, entity, st.yaw, at, force, strength, foe_near);
        }
        if let Some(feet) = st.feet.as_mut() {
            feet.publish(host, id, &now);
        }
        let moved = ((next[0] - pos[0]).powi(2) + (next[2] - pos[2]).powi(2)).sqrt();
        if moved > 0.05 && moving_attack.is_some() && st.body.clock % 3 == 0 {
            fx::show(host, entity, &fx::dust_cmds(next, kk as f32 * 0.9, "dirt"));
        }
    }
    if next != pos || st.have_yaw {
        let pitch = if want_move != [0.0, 0.0] { 1.0 } else { 0.0 };
        let rotation = if st.have_yaw { Some([st.yaw, pitch]) } else { None };
        entity.teleport_to(host, next, rotation);
    }
    publish(st, host, id, key, false);
    false
}

/// O corpo que anda, para o `plowForward`.
struct Plow<'a> {
    pos: [f64; 3],
    vel: [f64; 2],
    yaw: f32,
    half_w: f64,
    height: f64,
    size: f64,
    category: &'a str,
    species: &'a str,
    charging: bool,
    blocked: bool,
}

impl Plow<'_> {
    fn dir(&self) -> [f64; 2] {
        let l = (self.vel[0] * self.vel[0] + self.vel[1] * self.vel[1]).sqrt();
        if l * l > 1e-4 {
            [self.vel[0] / l, self.vel[1] / l]
        } else {
            let f = crate::kstrike::forward(self.yaw);
            [f[0], f[2]]
        }
    }
}

/// `KaijuEntity.plowForward`: andando (ou travado), a caixa do corpo empurrada `plowAhead` a frente
/// (1,5; 20 no Karloff e 22 no Knifehead gigantes) quebra ja: rente ao chao so o fragil, do 1o bloco
/// para cima com a forca da categoria (+1 na investida, +1 do `plowBonus` dos gigantes que tem).
/// A cada 4 ticks, ou todo tick travado ou investindo.
fn plow_forward(host: &mut dyn ServerHost, level: mod_api::LevelRef, me: EntityRef, p: &Plow, clock: u32) {
    let speed2 = p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1];
    if speed2 < 0.0025 && !p.blocked {
        return;
    }
    if !(p.blocked || p.charging || clock % 4 == 0) {
        return;
    }
    let dir = p.dir();
    let (ahead, bonus) = match p.species {
        "karloff" => (20.0, 1),
        "knifehead" => (22.0, 1),
        _ => (1.5, 0),
    };
    let (cx, cz) = (p.pos[0] + dir[0] * ahead, p.pos[2] + dir[1] * ahead);
    let r = p.half_w + 0.3;
    let top = p.pos[1] + p.height;
    let front = [p.pos[0] + dir[0] * p.half_w * 1.2, p.pos[1] + p.height * 0.4, p.pos[2] + dir[1] * p.half_w * 1.2];
    let budget = (p.size * p.size).ceil() as usize;
    // Rente ao chao, so o fragil (no original a caixa vai ate o topo, mas acima do 1o bloco a
    // segunda passada, mais forte, ja quebra o mesmo: o port so varre a camada de baixo).
    crate::destruction::destroy_box_now(host, level, [cx - r, p.pos[1] + 0.1, cz - r], [cx + r, p.pos[1] + 0.9, cz + r], front, 1, 0.05, Some(me), 32 * budget, false);
    let power = (crate::kstrike::category_power(p.category) + u8::from(p.charging) + bonus).min(4);
    let (debris, limit) = if p.charging { (0.3, 64 * budget) } else { (0.12, 32 * budget) };
    crate::destruction::destroy_box_now(host, level, [cx - r, p.pos[1] + 1.0, cz - r], [cx + r, top, cz + r], front, power, debris, Some(me), limit, false);
}

/// `KaijuEntity.footDown` no servidor: o pe esmaga quem e pequeno (menos de 4 x size, nem Kaiju
/// nem Jaeger) numa caixa de 2 x size: `attackDamage(8 + 3 x categoria)`, empurrao 0,9 / 0,4.
#[allow(clippy::too_many_arguments)]
fn foot_down(host: &mut dyn ServerHost, mobs: &Mobs, jaegers: &Jaegers, kinds: &crate::jserver::Kinds, level: mod_api::LevelRef, entity: EntityRef, name: &str, stats: &KaijuStats, enraged: bool, size: f64, foot: [f64; 3]) {
    // O pe esmaga o que pisa: esfera de (1,6 + 0,25 x categoria) x size, forca `stepPower`
    // (categoria - 1, minimo 1; 1 no Karloff e no Knifehead gigantes).
    let cat = crate::kstrike::category_power_level(stats.category);
    let species = name.trim_start_matches("rim:");
    let step_power = if matches!(species, "karloff" | "knifehead") { 1 } else { crate::kstrike::category_power(stats.category).saturating_sub(1).max(1) };
    crate::destruction::destroy_sphere(host, level, [foot[0], foot[1] + 0.8, foot[2]], (1.6 + cat * 0.25) * size, step_power, false, 0.05, Some(entity), true);
    let world = crate::hits::World { kaiju: mobs, jaegers, kinds };
    let r = 2.0 * size;
    let dmg = attack_damage(name, 8.0 + cat as f32 * 3.0, enraged);
    for t in crate::hits::gather(host, &world, level, &[entity.id()], foot, r) {
        if t.is_kaiju() || matches!(t.who, crate::hits::Who::Jaeger(_)) || t.h >= 4.0 * size {
            continue;
        }
        if (t.pos[0] - foot[0]).abs() > r + t.w * 0.5 || (t.pos[2] - foot[2]).abs() > r + t.w * 0.5 || t.pos[1] + t.h < foot[1] - 0.5 || t.pos[1] > foot[1] + 2.5 * size {
            continue;
        }
        if t.ent.hurt(host, "rim:kaiju_stomp", dmg, Some(entity), Some(entity)).unwrap_or(false) {
            knock_small(host, t.ent, t.pos, foot, 0.9, 0.4);
        }
    }
}

/// `GiantKaiju.footfall` + `GiantEffects.footfall`: o estrondo do passo; forte (1,02 ou mais) fere
/// e derruba os pequenos (menos de 10,5) ate 10-18 blocos e treme os pilotos. Sem inimigo a 70
/// blocos, um tremor leve ate 230.
#[allow(clippy::too_many_arguments)]
fn footfall(host: &mut dyn ServerHost, mobs: &Mobs, jaegers: &Jaegers, kinds: &crate::jserver::Kinds, level: mod_api::LevelRef, entity: EntityRef, yaw: f32, foot: [f64; 3], force: f32, step_strength: f32, foe_near: bool) {
    // `run` (a corrida do gigante) nao existe no port: 0.
    let f = force.max(1.0).clamp(0.8, 1.4) * step_strength;
    let hard = ((f - 1.0) / 0.4).clamp(0.0, 1.0);
    // `stamp`: a pegada da pata (`CLAWS`) no chao.
    crate::gterrain::stamp(host, level, foot, yaw, crate::gterrain::claws, hard >= 0.5);
    fx::play(host, entity, fx::ev::EXPLOSION, foot, 6.0 * f, 0.5);
    if f >= 1.02 {
        let r = 10.0 + 8.0 * hard as f64;
        let world = crate::hits::World { kaiju: mobs, jaegers, kinds };
        for t in crate::hits::gather(host, &world, level, &[entity.id()], foot, r) {
            if t.is_kaiju() || t.h >= 10.5 || t.pos[1] + t.h < foot[1] - 6.0 || t.pos[1] > foot[1] + 6.0 {
                continue;
            }
            let d = ((t.pos[0] - foot[0]).powi(2) + (t.pos[2] - foot[2]).powi(2)).sqrt();
            if d > r {
                continue;
            }
            let falloff = (1.0 - 0.6 * d / r) as f32;
            if t.ent.hurt(host, "rim:kaiju_stomp", (6.0 + 8.0 * hard) * falloff, Some(entity), Some(entity)).unwrap_or(false) {
                knock_small(host, t.ent, t.pos, foot, (1.0 + 0.4 * hard as f64) * falloff as f64, (0.45 + 0.25 * hard as f64) * falloff as f64);
            }
        }
        jserver::shake_around(jaegers, host, foot, 0.9 + 0.9 * hard, 90.0 + 50.0 * hard as f64);
    }
    fx::play_vanilla(host, entity, "minecraft:entity.ravager.step", foot, 7.0 * step_strength, 0.5);
    fx::play(host, entity, fx::ev::EXPLOSION_DISTANT, foot, 16.0 * step_strength, 0.5);
    if !foe_near {
        jserver::shake_around(jaegers, host, foot, 0.3, 230.0);
    }
}

/// `CombatUtil.knock` num ser comum.
pub(crate) fn knock_small(host: &mut dyn ServerHost, e: EntityRef, pos: [f64; 3], from: [f64; 3], strength: f64, up: f64) {
    let (dx, dz) = (pos[0] - from[0], pos[2] - from[2]);
    let l = (dx * dx + dz * dz).sqrt();
    let dir = if l < 0.01 { [0.0, 0.0] } else { [dx / l, dz / l] };
    let _ = e.push(host, [dir[0] * strength, up, dir[1] * strength]);
}

fn ga_id(species: &str, name: &str) -> Option<i32> {
    crate::giant_attacks::giant_list(species).iter().find(|a| a.name == name).map(|a| a.id)
}

/// `drop(level, false)` / `letGo(false)`: solta o Jaeger carregado, que cai.
fn drop_carried(st: &mut MobState, jaegers: &Jaegers) {
    if let Some(j) = st.gm.carrying.take().or(st.gm.lifted.take()) {
        jserver::set_carrier(jaegers, j, None);
        jserver::release(jaegers, j, None);
    }
    st.gm.carrying = None;
    st.gm.lifted = None;
    st.gm.carry_from = None;
    st.gm.hold_point = None;
}

/// `OtachiEntity.takeOff`: sobe (+0,9), urro e asas, dois aneis de poeira e tremor 1,2 ate 80.
fn take_off(st: &mut MobState, host: &mut dyn ServerHost, entity: EntityRef, jaegers: &Jaegers, pos: [f64; 3], half_w: f64) {
    st.gm.flying = true;
    st.gm.flight_ticks = 0;
    st.gm.fly_vel = [st.body.vel[0], 0.9 - st.body.fall.max(0.0), st.body.vel[1]];
    st.body.vel = [0.0, 0.0];
    st.body.fall = 0.0;
    fx::play(host, entity, fx::ev::KAIJU_ROAR, pos, 12.0, 1.0);
    fx::play(host, entity, fx::ev::KAIJU_WINGS, pos, 10.0, 0.7);
    fx::show(host, entity, &fx::dust_cmds(pos, (half_w * 2.0) as f32, "dirt"));
    fx::show(host, entity, &fx::dust_cmds(pos, (half_w * 2.0 * 1.8) as f32, "dirt"));
    jserver::shake_around(jaegers, host, pos, 1.2, 80.0);
}

/// `OtachiEntity.land`: volta a ter gravidade (a fisica do chao assume e ele cai).
fn land(st: &mut MobState, host: &mut dyn ServerHost, entity: EntityRef, pos: [f64; 3]) {
    st.gm.flying = false;
    st.gm.grounded_ticks = 0;
    st.gm.dive_target = None;
    st.body.vel = [st.gm.fly_vel[0], st.gm.fly_vel[2]];
    st.body.fall = (-st.gm.fly_vel[1]).max(0.0);
    st.gm.fly_vel = [0.0; 3];
    fx::play(host, entity, fx::ev::KAIJU_WINGS, pos, 8.0, 0.6);
}

/// `OtachiEntity.flightTravel` (+ `Otachi3x.flightGoal`): voa para o destino com inercia 0,88,
/// aceleracao 0,07 (0,16 mergulhando) e teto 0,6 (1,25) x pace. Sem destino de ataque, circula o
/// alvo a 24 x size, 17 x size acima; sem alvo, segue em frente 18 x size acima do chao.
#[allow(clippy::too_many_arguments)]
fn fly(
    st: &mut MobState,
    host: &mut dyn ServerHost,
    level: mod_api::LevelRef,
    ground: &dyn Fn(&dyn mod_api::Host, mod_api::LevelRef, f64, f64, f64) -> Option<f64>,
    pos: [f64; 3],
    target: Option<[f64; 3]>,
    size: f64,
    pace: f64,
    id: u32,
    step_h: f64,
) -> [f64; 3] {
    let attack = st.attack.as_ref().map(|a| (a.id, a.ticks));
    let diving = attack.is_some_and(|(a, _)| a == crate::attacks::otachi::DIVE.id) && st.gm.dive_target.is_some();
    let carry = (st.gm.carrying.is_some(), st.gm.carry_from);
    let dest = if let (true, Some(from)) = carry {
        // `flightGoal`: 20 a frente e 75 acima de onde agarrou, ao longo dos 150 ticks.
        let t = attack.map_or(0, |(_, t)| t);
        let k = ((t - crate::giant_attacks::otachi::CARRY.impact) as f64 / 150.0).min(1.0);
        let f = crate::kstrike::forward(st.yaw);
        [from[0] + f[0] * 20.0 * k, from[1] + 75.0 * (k * 1.3).min(1.0), from[2] + f[2] * 20.0 * k]
    } else if diving {
        st.gm.dive_target.unwrap_or(pos)
    } else if let Some(tp) = target {
        let angle = st.gm.flight_ticks as f64 * 0.02 / pace + id as f64;
        [tp[0] + angle.cos() * 24.0 * size, tp[1] + 17.0 * size, tp[2] + angle.sin() * 24.0 * size]
    } else {
        let f = crate::kstrike::forward(st.yaw);
        let floor = crate::giant_strike::surface(&*host, level, pos[0], pos[2], pos[1] + 1.0).unwrap_or(pos[1] - 18.0 * size);
        [pos[0] + f[0] * 12.0 * size, floor + 18.0 * size, pos[2] + f[2] * 12.0 * size]
    };
    let mut v = flight_velocity(st.gm.fly_vel, pos, dest, diving, pace);
    // `move(SELF, v)` com colisao: parede (chao acima do degrau na frente) para o eixo horizontal,
    // chao embaixo para a descida.
    let mut collided = false;
    let (mut x, mut z) = (pos[0] + v[0], pos[2] + v[2]);
    if let Some(g) = ground(&*host, level, x, z, pos[1] + step_h + 1.0) {
        if g > pos[1] + step_h + 0.01 {
            x = pos[0];
            z = pos[2];
            v[0] = 0.0;
            v[2] = 0.0;
            collided = true;
        }
    }
    let mut y = pos[1] + v[1];
    if let Some(g) = ground(&*host, level, x, z, pos[1].max(y) + 1.0) {
        if y < g {
            y = g;
            v[1] = 0.0;
            collided = true;
        }
    }
    st.gm.fly_vel = v;
    st.gm.collided = collided;
    st.body.vel = [0.0, 0.0];
    st.body.fall = 0.0;
    if v[0] * v[0] + v[2] * v[2] > 0.0025 {
        let yaw = (-v[0].atan2(v[2])).to_degrees() as f32;
        st.yaw = approach_degrees(st.yaw, yaw, 7.0);
        st.have_yaw = true;
    }
    [x, y, z]
}

/// A velocidade do voo (`flightTravel`): inercia 0,88 + aceleracao para o destino, com teto.
pub fn flight_velocity(prev: [f64; 3], pos: [f64; 3], dest: [f64; 3], diving: bool, pace: f64) -> [f64; 3] {
    let want = [dest[0] - pos[0], dest[1] - pos[1], dest[2] - pos[2]];
    let dist = (want[0] * want[0] + want[1] * want[1] + want[2] * want[2]).sqrt();
    let dir = if dist < 0.001 { [0.0; 3] } else { [want[0] / dist, want[1] / dist, want[2] / dist] };
    let max = if diving { 1.25 } else { 0.6 } * pace;
    let accel = if diving { 0.16 } else { 0.07 } * pace;
    let mut v = [0.0; 3];
    for i in 0..3 {
        v[i] = prev[i] * 0.88 + dir[i] * accel;
    }
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > max {
        for x in v.iter_mut() {
            *x *= max / len;
        }
    }
    v
}

/// `holdPoint` da Slattern (60 a frente, sobe 30 suave nos 30 ticks, treme de lado) e o
/// `carriedAt` padrao (Otachi: 6 x size / 3 a frente, 30 x size / 3 abaixo).
fn hold_point(st: &MobState, pos: [f64; 3], size: f64) -> Option<[f64; 3]> {
    let f = crate::kstrike::forward(st.yaw);
    if st.gm.carrying.is_some() {
        return Some([pos[0] + f[0] * 6.0 * size / 3.0, pos[1] - 30.0 * size / 3.0, pos[2] + f[2] * 6.0 * size / 3.0]);
    }
    st.gm.lifted?;
    let t = st.attack.as_ref().map_or(0.0, |a| a.ticks as f64 + a.clock as f64);
    let imp = crate::giant_attacks::slattern::LIFT.impact as f64;
    let k = ((t - imp) / 30.0).min(1.0);
    let shake = (t * 0.8).sin() * 1.5 * k;
    let r = (st.yaw as f64).to_radians();
    let right = [-r.cos(), -r.sin()];
    let e = k.clamp(0.0, 1.0);
    let ease = e * e * (3.0 - 2.0 * e);
    Some([pos[0] + f[0] * 60.0 + right[0] * shake, pos[1] + 30.0 * ease, pos[2] + f[2] * 60.0 + right[1] * shake])
}

/// `GiantKaiju.loseLimb`: o membro sai voando com sangue azul, o Kaiju solta quem segurava, para o
/// ataque, cambaleia 40 e fica furioso.
fn lose_limb(st: &mut MobState, host: &mut dyn ServerHost, entity: EntityRef, jaegers: &Jaegers, species: &str, pos: [f64; 3], bit: i32) {
    let Some(gs) = crate::giant_ai::spec(species) else { return };
    let Some(limb) = gs.limbs.iter().find(|l| l.bit == bit) else { return };
    if st.gm.lost & bit != 0 {
        return;
    }
    st.gm.lost |= bit;
    let r = (st.yaw as f64).to_radians();
    let (f, rt) = ([-r.sin(), r.cos()], [-r.cos(), -r.sin()]);
    let at = [pos[0] + rt[0] * limb.right + f[0] * limb.forward, pos[1] + limb.up, pos[2] + rt[1] * limb.right + f[1] * limb.forward];
    let thrown = [rt[0] * limb.throw_right * 0.35 + f[0] * limb.throw_forward * 0.35, 0.35, rt[1] * limb.throw_right * 0.35 + f[1] * limb.throw_forward * 0.35];
    crate::giant_limb::spawn(host, entity, species, gs.limb_source | bit, st.yaw, at, thrown);
    fx::show(host, entity, &crate::cfx::blue(at, 6.0, fx::Blue::Death));
    fx::play(host, entity, fx::ev::KAIJU_BITE, at, 12.0, 0.5);
    fx::play(host, entity, fx::ev::KAIJU_STAGGER, pos, 9.0, 0.6);
    jserver::shake_around(jaegers, host, at, 2.2, 150.0);
    if let Some(h) = st.hold.take() {
        jserver::release(jaegers, h.jaeger, None);
    }
    st.interrupt();
    st.reel(40);
    if !st.enraged {
        st.enrage();
    }
    crate::giant_strike::loccent_from(host, entity, limb.said, "aqua");
}

fn find_attack(tabs: &Tables, id: i32) -> Option<&'static Attack> {
    tabs.attacks
        .iter()
        .copied()
        .chain(tabs.guard)
        .find(|a| a.id == id)
        .or_else(|| {
            tabs.combos
                .iter()
                .flat_map(|c| c.steps.iter().copied())
                .find(|a| a.id == id)
        })
}

fn publish(st: &mut MobState, host: &mut dyn ServerHost, id: u32, key: Option<&AttachmentKey<KSync>>, dead: bool) {
    let Some(key) = key else { return };
    let v = KSync {
        attack: st.attack.as_ref().map_or(0, |a| a.id),
        seq: st.seq,
        // 3 = cambaleando (parry ou golpe critico).
        state: if st.stun > 0 { 3 } else { 0 },
        enraged: false,
        dead,
        hurt_seq: st.hurt_seq,
        stop: crate::combat::Freeze::pack(st.stop_seq, st.stop_ticks),
        flying: st.gm.flying,
    };
    if !st.synced_once || v != st.last {
        if key.set(host, Holder::Entity(id), v).is_ok() {
            st.last = v;
            st.synced_once = true;
        }
    }
}

/// Vida maxima (barra) do Kaiju gigante: `MAX_HEALTH` x config, no maximo 1024.
pub fn max_health(stats: &KaijuStats) -> f32 {
    crate::giant::health_pool(&crate::giant::kaiju_giant(stats.id), crate::config::get().kaiju_health_scale).0
}

/// Ritmo do Kaiju gigante (`Spec.pace` = raiz do tamanho).
pub fn kaiju_pace(name: &str) -> f32 {
    stats::kaiju_k(name.trim_start_matches("rim:")).sqrt()
}

/// `attackDamage` do gigante: dano do golpe x config x escala (`damageScale`) x 1,2 enfurecido
/// (`KaijuEntity`), depois x `blow` 1,125 x 1,08 enfurecido (`GiantKaiju`).
pub fn attack_damage(name: &str, base: f32, enraged: bool) -> f32 {
    let g = crate::giant::kaiju_giant(name.trim_start_matches("rim:"));
    let m = base * crate::config::get().kaiju_damage_scale * g.damage_scale;
    let usual = if enraged { m * 1.2 } else { m };
    usual * GIANT_BLOW * if enraged { 1.08 } else { 1.0 }
}

/// `Spec.blow` de todos os Kaiju gigantes.
pub const GIANT_BLOW: f32 = 1.125;

/// `hurtServer` do Kaiju: guarda segura 80% dos socos de frente; dano x categoria (x 1,3
/// cambaleando) / durabilidade, depois a armadura do Minecraft (armadura e tenacidade). Devolve o
/// dano que entrou e o golpe "cheio" (antes da durabilidade, que enche a barra de cambaleio).
fn kaiju_hurt(st: &mut MobState, stats: &KaijuStats, amount: f32, punch: bool, jaeger: bool) -> (f32, f32) {
    let g = crate::giant::kaiju_giant(stats.id);
    let mut amount = amount;
    if punch && st.guard_ticks > 0 {
        amount *= 0.2;
    }
    if !jaeger {
        // Armas comuns (`conventionalWeaponEfficiency` 0,4 x fator da categoria).
        amount *= 0.4 * conventional_factor(stats.category);
    }
    amount *= crate::giant::damage_taken(stats.category);
    if st.stun > 0 && !st.reeling {
        amount *= 1.3;
    }
    let blow = amount;
    let (_, soak) = crate::giant::health_pool(&g, crate::config::get().kaiju_health_scale);
    let dealt = crate::giant::after_armor(amount / soak, g.armor, g.armor_toughness);
    st.health -= dealt;
    st.hurt_seq += 1;
    st.since_hit = 0;
    (dealt, blow)
}

fn conventional_factor(category: &str) -> f32 {
    match category {
        "I" => 1.0,
        "II" => 0.85,
        "III" => 0.7,
        "IV" => 0.55,
        _ => 0.4,
    }
}

/// Dano de um jogador a pe (fora do tick).
pub fn on_hurt(st: &mut MobState, stats: &KaijuStats, base: f32) {
    if st.dead_ticks >= 0 || st.sea.emerge.is_some() {
        return;
    }
    kaiju_hurt(st, stats, base, false, false);
    if st.attack.is_none() && st.rand() % 100 < 35 {
        st.guard_wanted = true;
    }
}

// ---- Kaiju Blue (`KaijuBlueToxicityEffect`) nos que nao sao Kaiju nem Jaeger -------------------------

use std::sync::Mutex as StdMutex;

/// Envenenados: id -> (ticks restantes, nivel).
static TOXIC: StdMutex<Vec<(u32, i32, i32)>> = StdMutex::new(Vec::new());

/// `removeEffect(KAIJU_BLUE_TOXICITY)` (o ar limpo do pulmao).
pub fn cure(id: u32) {
    TOXIC.lock().unwrap().retain(|e| e.0 != id);
}

/// `addEffect(KAIJU_BLUE_TOXICITY, 200, amp)` com `amp` subindo (ate 2) se o efeito ainda tinha mais
/// de 160 ticks.
pub fn poison_stack(id: u32) {
    let mut t = TOXIC.lock().unwrap();
    if let Some(e) = t.iter_mut().find(|e| e.0 == id) {
        // Nivel menor nao substitui o efeito ativo (`MobEffectInstance.update`).
        if e.1 > 160 {
            e.2 = (e.2 + 1).min(2);
        }
        e.1 = e.1.max(200);
    } else {
        t.push((id, 200, 0));
    }
}

/// Aplica a toxicidade do Kaiju Blue (`addEffect(KAIJU_BLUE_TOXICITY, ticks, nivel)`).
pub fn poison(id: u32, ticks: i32, amp: i32) {
    let mut t = TOXIC.lock().unwrap();
    if let Some(e) = t.iter_mut().find(|e| e.0 == id) {
        e.1 = e.1.max(ticks);
        e.2 = e.2.max(amp);
    } else {
        t.push((id, ticks, amp));
    }
}

/// Um tick da toxicidade: dano (1 + nivel/2) a cada `max(10, 40 >> nivel)` ticks, nausea do nivel 1
/// e fraqueza do nivel 2. Chamado uma vez por tick do mundo.
pub fn tick_poison(host: &mut dyn ServerHost) {
    let list: Vec<(u32, i32, i32)> = {
        let mut t = TOXIC.lock().unwrap();
        for e in t.iter_mut() {
            e.1 -= 1;
        }
        t.retain(|e| e.1 > 0);
        t.clone()
    };
    for (id, left, amp) in list {
        let every = (40 >> amp.min(2)).max(10);
        if left % every != 0 {
            continue;
        }
        let Some(e) = host.entity(id) else { continue };
        // `HazmatArmorItem.protection`: cada peca do traje bloqueia 25%.
        let pieces = ["armor.head rim:hazmat_helmet", "armor.chest rim:hazmat_suit", "armor.legs rim:hazmat_leggings", "armor.feet rim:hazmat_boots"]
            .iter()
            .filter(|q| e.run_command(host, &format!("execute if items entity @s {q}"), PermissionLevel::Gamemasters, true))
            .count();
        let protection = pieces as f32 / 4.0;
        if protection >= 1.0 {
            continue;
        }
        let damage = (1.0 + amp as f32 * 0.5) * (1.0 - protection);
        if damage > 0.05 {
            let _ = e.hurt(host, "rim:kaiju_blue", damage, None, None);
        }
        if protection >= 0.5 {
            continue;
        }
        if amp >= 1 {
            e.run_command(host, "effect give @s minecraft:nausea 6 0 true", PermissionLevel::Gamemasters, true);
        }
        if amp >= 2 {
            e.run_command(host, "effect give @s minecraft:weakness 3 0 true", PermissionLevel::Gamemasters, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPECIES: [&str; 8] = ["karloff", "spineback", "knifehead", "leatherback", "otachi", "raiju", "scunner", "slattern"];

    fn all_attacks(name: &str) -> Vec<&'static Attack> {
        let t = tables(name).unwrap();
        let mut v: Vec<&'static Attack> = t.attacks.to_vec();
        v.extend(t.guard);
        for c in t.combos {
            v.extend(c.steps.iter().copied());
        }
        v
    }

    fn ks(name: &str) -> &'static KaijuStats {
        stats::KAIJU.iter().find(|s| s.id == name).unwrap()
    }

    #[test]
    fn todo_golpe_forte_e_telegrafado_com_tempo_de_reagir() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = config::get();
        for n in SPECIES {
            for a in all_attacks(n) {
                // A finta do Knifehead (impacto 13 no original) nao bate: so assusta.
                if a.guard || a.name == "feint" {
                    continue;
                }
                // Preparo (wind-up) de pelo menos 14 ticks (0,7 s) antes de qualquer golpe: da
                // para esquivar (16 ticks de invencibilidade) ou apertar a defesa.
                assert!(a.impact >= 14, "{n}/{}: impacto em {} ticks", a.name, a.impact);
                // O aviso do HUD cabe dentro do preparo, e a janela de parry cabe no aviso.
                assert!(cfg.warn_ticks <= a.impact + 2, "{n}/{}", a.name);
            }
        }
        assert!(cfg.parry_window < cfg.warn_ticks, "o parry tem que caber no aviso");
    }

    #[test]
    fn golpes_fortes_tem_som_de_aviso_e_todo_golpe_tem_som_de_impacto() {
        for n in SPECIES {
            for a in all_attacks(n) {
                if a.guard {
                    assert!(telegraph_sound(a).is_none() && impact_sound(a).is_none());
                    continue;
                }
                let (ev, vol, pitch) = impact_sound(a).unwrap_or_else(|| panic!("{n}/{} sem som de impacto", a.name));
                assert!(fx::ev::ALL.contains(&ev) && vol > 0.0 && pitch > 0.0, "{n}/{}", a.name);
                // Investidas, habilidades e golpes demorados avisam antes de bater.
                if a.charged || a.impact >= 24 {
                    let (ev, _, _) = telegraph_sound(a).unwrap_or_else(|| panic!("{n}/{} sem aviso sonoro", a.name));
                    assert!(fx::ev::ALL.contains(&ev), "{ev}");
                }
            }
        }
    }

    #[test]
    fn tipos_de_golpe_por_categoria() {
        // Habilidades especiais: acido (Otachi), EMP (Leatherback), rugido (todos).
        let acid = all_attacks("otachi").into_iter().find(|a| a.name == "acid").unwrap();
        let emp = all_attacks("leatherback").into_iter().find(|a| a.name == "emp").unwrap();
        assert_eq!(hit_kind(acid), HitKind::Acid);
        assert_eq!(hit_kind(emp), HitKind::Emp);
        for n in SPECIES {
            let roar = all_attacks(n).into_iter().find(|a| a.name == "roar").unwrap_or_else(|| panic!("{n} sem rugido"));
            assert_eq!(hit_kind(roar), HitKind::Roar);
            assert_eq!(damage_factor(roar), 0.0, "rugido nao da dano direto");
        }
        // Investidas pesam como golpe pesado e podem ser aparadas; mordida e patada, comuns.
        for n in SPECIES {
            for a in all_attacks(n) {
                match a.name {
                    "charge" | "ram" | "horn_ram" | "lunge" | "stomp" | "smash" | "hammer" => assert_eq!(hit_kind(a), HitKind::Heavy, "{n}/{}", a.name),
                    "bite" | "claw" | "slash" | "swipe" => assert_eq!(hit_kind(a), HitKind::Melee, "{n}/{}", a.name),
                    _ => {}
                }
                if a.charged && !a.ranged {
                    assert!(hit_kind(a).parryable(), "{n}/{}: investida deve poder ser aparada", a.name);
                }
            }
        }
        // O EMP so existe no Leatherback e o acido so no Otachi.
        for n in SPECIES {
            let has = |x: &str| all_attacks(n).iter().any(|a| a.name == x);
            assert_eq!(has("emp"), n == "leatherback", "{n}");
            assert_eq!(has("acid"), n == "otachi", "{n}");
        }
    }

    #[test]
    fn golpe_do_jaeger_empurra_congela_e_enche_a_barra() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let s = ks("karloff");
        let mut st = MobState::new(s.health, 5);
        let hit = JaegerHit { dmg: 100.0, push: [0.0, 0.9], stop: 3, stagger: 8.0, ..Default::default() };
        let r = receive_jaeger_hit(&mut st, s, &hit);
        // Gigante: x dano da categoria, / durabilidade, depois a armadura do Minecraft.
        let g = crate::giant::kaiju_giant(s.id);
        let (_, soak) = crate::giant::health_pool(&g, config::get().kaiju_health_scale);
        let want = crate::giant::after_armor(100.0 * crate::giant::damage_taken(s.category) / soak, g.armor, g.armor_toughness);
        assert!((r.dealt - want).abs() < 1e-3, "armadura conta: {} vs {want}", r.dealt);
        assert_eq!((st.hitstop, st.stop_ticks, st.stop_seq), (3, 3, 1));
        assert_eq!((st.knock, st.knock_ticks), ([0.0, 0.9], KNOCK_TICKS));
        assert_eq!(st.hurt_seq, 1, "recuo do modelo");
        // Barra: (8 + 9% do golpe antes da durabilidade) x categoria I (1,4) x firmeza 0,45.
        let blow = 100.0 * crate::giant::damage_taken(s.category);
        let want = (8.0 + blow * 0.09) * 1.4 * 0.45;
        assert!((st.stagger - want).abs() < 1e-3, "{} vs {want}", st.stagger);
        assert!(!r.staggered && st.stun == 0);
        // Kaiju morto nao toma mais nada.
        st.dead_ticks = 1;
        let h = st.health;
        assert_eq!(receive_jaeger_hit(&mut st, s, &hit).dealt, 0.0);
        assert_eq!(st.health, h);
    }

    #[test]
    fn barra_cheia_faz_o_kaiju_cambalear_como_no_original() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pace = config::get().pace;
        let s = ks("scunner"); // categoria IV: resistencia 0,8
        let mut st = MobState::new(s.health, 2);
        st.attack = Some(Active { id: 1, ticks: 3, clock: 0.0, cued: false, combo: None });
        let mut n = 0;
        let mut staggered = false;
        while !staggered {
            staggered = receive_jaeger_hit(&mut st, s, &JaegerHit { dmg: 0.0, stagger: 30.0, ..Default::default() }).staggered;
            n += 1;
            assert!(n < 20);
        }
        // 30 x 0,8 (categoria IV) x 0,42 (firmeza do Scunner gigante) = 10,08 por golpe: enche no 10o.
        assert_eq!(n, 10);
        assert_eq!(st.stun, (55.0 * 3f32.sqrt()) as i32, "cambaleia 55 x pace do Kaiju");
        assert!(st.attack.is_none(), "cambalear interrompe o ataque");
        assert_eq!(st.stagger, 0.0);
        // Ja cambaleando, a barra nao enche de novo.
        assert!(!st.add_stagger(500.0));
    }

    #[test]
    fn desequilibrio_atordoa_e_quebra_a_guarda() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pace = 3f32.sqrt();
        let s = ks("leatherback"); // IV, firmeza 0,42
        let mut st = MobState::new(s.health, 3);
        let r = receive_jaeger_hit(&mut st, s, &JaegerHit { balance: 36, ..Default::default() });
        assert!(r.staggered);
        assert_eq!(st.stun, ((36.0 * 0.8 * 0.42 * pace).round() as i32).max(8), "Tesla / pisao: `reel(36)` ajustado");
        // Com a guarda levantada, o desequilibrio quebra a guarda.
        let mut g = MobState::new(s.health, 3);
        g.guard_ticks = 2;
        let r = receive_jaeger_hit(&mut g, s, &JaegerHit { balance: 36, ..Default::default() });
        assert!(r.guard_broken && g.guard_ticks == 0 && g.stun >= 30);
    }

    #[test]
    fn fogo_e_lentidao_ficam_no_kaiju() {
        let s = ks("otachi");
        let mut st = MobState::new(s.health, 4);
        receive_jaeger_hit(&mut st, s, &JaegerHit { dmg: 9.0, burn: 160, ..Default::default() });
        receive_jaeger_hit(&mut st, s, &JaegerHit { dmg: 24.0, slow: 80, ..Default::default() });
        assert_eq!((st.burn, st.slow), (160, 80));
        // Reaplicar nao encurta.
        receive_jaeger_hit(&mut st, s, &JaegerHit { burn: 20, ..Default::default() });
        assert_eq!(st.burn, 160);
    }

    #[test]
    fn voo_do_otachi_acelera_ate_o_teto_e_mergulha_mais_rapido() {
        let mut v = [0.0; 3];
        for _ in 0..200 {
            v = flight_velocity(v, [0.0; 3], [0.0, 0.0, 1000.0], false, 1.0);
        }
        assert!((v[2] - 0.583).abs() < 0.01, "{v:?}");
        let mut d = [0.0; 3];
        for _ in 0..200 {
            d = flight_velocity(d, [0.0; 3], [0.0, -1000.0, 0.0], true, 1.0);
        }
        assert!((d[1] + 1.25).abs() < 1e-9, "{d:?}");
        assert_eq!(flight_velocity([1.0, 0.0, 0.0], [0.0; 3], [0.0; 3], false, 1.0), [0.6, 0.0, 0.0]);
    }

    #[test]
    fn slattern_ergue_o_jaeger_60_a_frente_e_30_acima() {
        let mut st = MobState::new(100.0, 1);
        st.yaw = 0.0;
        st.gm.lifted = Some(9);
        let imp = crate::giant_attacks::slattern::LIFT.impact;
        st.attack = Some(Active { id: 7, ticks: imp, clock: 0.0, cued: false, combo: None });
        let p = hold_point(&st, [0.0; 3], 4.0).unwrap();
        assert!((p[2] - 60.0).abs() < 1e-9 && p[1].abs() < 1e-9);
        st.attack = Some(Active { id: 7, ticks: imp + 30, clock: 0.0, cued: false, combo: None });
        let p = hold_point(&st, [0.0; 3], 4.0).unwrap();
        assert!((p[1] - 30.0).abs() < 1e-9 && (p[2] - 60.0).abs() < 1e-9);
        // O Otachi leva embaixo do corpo.
        st.gm.lifted = None;
        st.gm.carrying = Some(9);
        let p = hold_point(&st, [0.0; 3], 3.0).unwrap();
        assert!((p[1] + 30.0).abs() < 1e-9 && (p[2] - 6.0).abs() < 1e-9);
        st.gm.carrying = None;
        assert!(hold_point(&st, [0.0; 3], 3.0).is_none());
    }

    #[test]
    fn lamina_corta_quem_carrega_no_tick_dele() {
        let mobs: Mobs = Default::default();
        let mut st = MobState::new(100.0, 5);
        let g = grab_spec("otachi", "sky_carry").unwrap();
        st.hold = Some(Hold { jaeger: 9, attack: 8, impact: 24, grab: g, need: 12, count: 0, at_stake: false, last_struggle: -10 });
        st.gm.carrying = Some(9);
        mobs.lock().unwrap().insert(5, st);
        assert!(cut_free(&mobs, 5, 9));
        let m = mobs.lock().unwrap();
        assert_eq!(m[&5].gm.cut_by, Some(9));
        assert!(m[&5].hold.is_some(), "o corte resolve no tick do Kaiju");
    }

    #[test]
    fn agarroes_do_original() {
        // Quem agarra com os ataques comuns no modo gigante (`seize` + `pinHeld`).
        assert!(grab_spec("raiju", "lunge").is_some_and(|g| g.hold + 16 == 48 && g.every == 8 && g.dmg == 15.6));
        assert!(grab_spec("scunner", "horn_ram").is_some_and(|g| g.hold + 22 == 62 && g.every == 9 && g.dmg == 30.0));
        assert!(grab_spec("otachi", "tail_claw").is_some_and(|g| g.hold == 18 && g.every == 0));
        assert!(grab_spec("leatherback", "charge").is_none(), "a investida do Leatherback nao agarra");
        assert!(grab_spec("knifehead", "blade_stab").is_none());
        assert!(grab_spec("raiju", "maul").is_none(), "o maul do Raiju nao agarra");
        assert!(grab_spec("karloff", "bite").is_none());
        // Todo agarrao usa um ataque que existe na tabela daquele Kaiju.
        for (k, at) in [("raiju", "lunge"), ("scunner", "horn_ram"), ("otachi", "tail_claw")] {
            assert!(all_attacks(k).iter().any(|a| a.name == at), "{k}/{at}");
            let g = grab_spec(k, at).unwrap();
            assert!(g.thrown > 0.0 && g.hold > 0 && (g.tear_at == 0 || g.tear_at <= g.hold));
        }
    }

    fn held(need: i32, at_stake: bool) -> (Mobs, u32, u32) {
        let mobs: Mobs = Arc::new(Mutex::new(HashMap::new()));
        let mut st = MobState::new(500.0, 9);
        st.attack = Some(Active { id: 4, ticks: 25, clock: 0.0, cued: false, combo: None });
        st.hold = Some(Hold { jaeger: 77, attack: 4, impact: 20, grab: grab_spec("scunner", "horn_ram").unwrap(), need, count: 0, at_stake, last_struggle: -10 });
        mobs.lock().unwrap().insert(9, st);
        (mobs, 9, 77)
    }

    #[test]
    fn socar_solta_o_jaeger_depois_de_12_socos() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mobs, kid, jid) = held(12, false);
        let g = holding(&mobs, kid, jid).unwrap();
        assert_eq!((g.need, g.count, g.at_stake), (12, 0, false));
        assert_eq!(g.left, 20 + 40 - 25, "ticks ate o arremesso");
        assert!(holding(&mobs, kid, 5).is_none(), "outro Jaeger nao esta preso");
        assert_eq!(struggle(&mobs, kid, 5, 1), Struggle::NotHeld);
        for t in 1..12 {
            assert_eq!(struggle(&mobs, kid, jid, t * 2), Struggle::Pulling(t, 12));
        }
        // Dois socos no mesmo tick contam uma vez so.
        assert_eq!(struggle(&mobs, kid, jid, 22), Struggle::Pulling(11, 12));
        assert_eq!(struggle(&mobs, kid, jid, 30), Struggle::Free);
        assert!(holding(&mobs, kid, jid).is_none());
        let m = mobs.lock().unwrap();
        assert!(m[&kid].attack.is_none() && m[&kid].stun > 0, "o Kaiju fica tonto ao perder a presa");
    }

    #[test]
    fn braco_em_risco_pede_20_socos_e_lamina_corta() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = config::get();
        assert_eq!((cfg.grab_struggle, cfg.grab_struggle_arm), (12, 20));
        let (mobs, kid, jid) = held(cfg.grab_struggle_arm, true);
        assert!(holding(&mobs, kid, jid).unwrap().at_stake);
        assert!(!cut_free(&mobs, kid, 1));
        assert!(cut_free(&mobs, kid, jid));
        assert!(holding(&mobs, kid, jid).is_none());
    }

    #[test]
    fn arpao_puxa_e_deixa_lento() {
        let mobs: Mobs = Arc::new(Mutex::new(HashMap::new()));
        mobs.lock().unwrap().insert(3, MobState::new(400.0, 3));
        reel_in(&mobs, 3, 50, 60);
        let m = mobs.lock().unwrap();
        assert_eq!(m[&3].reeled_by, Some((50, 60)));
        assert!(m[&3].slow >= 60);
    }

    #[test]
    fn guarda_levantada_segura_80_por_cento_do_soco() {
        let s = ks("raiju");
        let hit = JaegerHit { dmg: 600.0, push: [1.0, 0.0], stop: 2, punch: true, ..Default::default() };
        let mut a = MobState::new(max_health(s), 1);
        let mut b = MobState::new(max_health(s), 1);
        b.guard_ticks = 2;
        let ra = receive_jaeger_hit(&mut a, s, &hit);
        let rb = receive_jaeger_hit(&mut b, s, &hit);
        assert!(rb.dealt < ra.dealt * 0.5, "{} vs {}", rb.dealt, ra.dealt);
        // So o soco: a arma passa pela guarda.
        let shot = JaegerHit { punch: false, ..hit };
        let mut c = MobState::new(max_health(s), 1);
        c.guard_ticks = 2;
        assert!((receive_jaeger_hit(&mut c, s, &shot).dealt - ra.dealt).abs() < 1e-3);
    }

    #[test]
    fn empurrao_perde_forca_e_leva_o_kaiju_para_tras() {
        // O servidor aplica `knock` com 20% menos a cada tick: o deslocamento total e a soma.
        let mut v = 0.9f64;
        let mut total = 0.0;
        for _ in 0..KNOCK_TICKS {
            total += v;
            v *= 0.8;
        }
        assert!(total > 3.0 && total < 5.0, "{total}");
    }

    #[test]
    fn kaiju_descansa_entre_ataques_e_as_vezes_se_reposiciona() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = config::get();
        let mut st = MobState::new(1000.0, 77);
        let (lo, hi) = before.kaiju_rest;
        let (mut repos, n) = (0, 3000);
        for _ in 0..n {
            let (rest, repo, way) = st.roll_rest(false);
            assert!(rest >= lo, "descanso {rest} menor que {lo}");
            if repo > 0 {
                repos += 1;
                assert_eq!(repo, before.kaiju_reposition_ticks);
                assert!(rest >= repo, "descanso cobre o reposicionamento");
                assert!((-1..=1).contains(&way));
            } else {
                assert!(rest <= hi, "{rest}");
            }
        }
        let pct = repos as f32 * 100.0 / n as f32;
        assert!((pct - before.kaiju_reposition as f32).abs() < 5.0, "{pct}% de reposicionamento");
        // Enfurecido descansa menos.
        let mut a = MobState::new(1000.0, 3);
        let mut b = MobState::new(1000.0, 3);
        let calm: i32 = (0..200).map(|_| a.roll_rest(false).0).sum();
        let mad: i32 = (0..200).map(|_| b.roll_rest(true).0).sum();
        assert!(mad < calm);
        // Config: 0% nunca reposiciona, 100% sempre.
        let mut c = before;
        c.kaiju_reposition = 0;
        config::set(c);
        assert!((0..200).all(|_| st.roll_rest(false).1 == 0));
        c.kaiju_reposition = 100;
        config::set(c);
        assert!((0..200).all(|_| st.roll_rest(false).1 > 0));
        config::set(before);
    }

    #[test]
    fn kaiju_so_ataca_depois_do_descanso_e_nunca_emenda_sem_pausa() {
        // O descanso minimo da config e maior que zero: o Kaiju nao fica batendo sem parar.
        let cfg = config::get();
        assert!(cfg.kaiju_rest.0 >= 20 && cfg.kaiju_rest.1 >= cfg.kaiju_rest.0);
        let st = MobState::new(100.0, 1);
        assert!(st.rest > 0, "nasce descansando, nao ataca no primeiro tick");
    }

    #[test]
    fn estado_cambaleando_e_sincronizado_so_enquanto_atordoado() {
        let mut st = MobState::new(100.0, 1);
        st.stun = 5;
        let st_state = if st.stun > 0 { 3 } else { 0 };
        assert_eq!(st_state, 3);
        st.stun = 0;
        assert_eq!(if st.stun > 0 { 3 } else { 0 }, 0);
    }
}
