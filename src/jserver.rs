//! Servidor do Jaeger: montagem, piloto, golpes e dano. Os comandos chegam pelo canal `rim:pilot`
//! (ver `pilot.rs`); o Jaeger vira para onde o piloto olha.

use crate::jaeger::{self, Special, Weapon};
use crate::phys;
use crate::pilot::{self, Inputs};
use crate::rig::JaegerStats;
use crate::server::{self, Mobs};
use crate::combat::CombatState;
use crate::config;
use crate::fx;
use crate::stats;
use crate::sync::JSync;
use mod_api::{AttachmentKey, EntityRef, Holder, PermissionLevel, ServerHost};
use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};

pub type Jaegers = Arc<Mutex<HashMap<u32, JMob>>>;
/// Tipo de entidade -> nome (`rim:karloff`), preenchido no registro.
pub type Kinds = Arc<Mutex<HashMap<mod_api::EntityTypeKey, String>>>;

const ASSEMBLE_TICKS: i32 = 100;
const DEATH_TICKS: i32 = 164;

/// Que tipo de golpe o Kaiju esta dando no Jaeger.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HitKind {
    /// Mordida, patada, rabada: pode ser aparada (parry).
    Melee,
    /// Investida, pisao, esmagada: tambem pode ser aparada, bate mais forte.
    Heavy,
    /// A distancia (espinhos, raio): so a defesa comum ajuda.
    Ranged,
    /// Cuspe de acido: dano e corrosao por alguns segundos.
    Acid,
    /// Pulso EMP: desliga o painel e a energia (menos os Jaegers imunes).
    Emp,
    /// Rugido de intimidacao: tremor e perda de energia.
    Roar,
    /// Pancada no Jaeger preso nas garras: nao da para esquivar nem defender.
    Held,
}

impl HitKind {
    pub fn parryable(self) -> bool {
        matches!(self, HitKind::Melee | HitKind::Heavy)
    }
}

/// Um golpe do Kaiju chegando no Jaeger.
#[derive(Clone, Copy, Debug)]
pub struct Incoming {
    /// Dano ja com o `attackDamage` do Kaiju (antes da armadura do Jaeger).
    pub dmg: f32,
    pub kind: HitKind,
    /// De onde veio (posicao do Kaiju), para as faiscas e para saber se o Jaeger esta de frente.
    pub from: [f64; 3],
    /// Id do Kaiju que bateu (o parry olha o aviso deste Kaiju).
    pub kaiju: u32,
}

/// O que aconteceu com o golpe.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Nada (Jaeger montando, morto ou imune).
    Ignored,
    /// O Jaeger estava na esquiva (quadros de invencibilidade).
    Dodged,
    /// Defesa no momento exato: sem dano, o Kaiju fica atordoado e abre o contra-ataque.
    Parried,
    /// Defesa comum (de frente): 35% do dano.
    Blocked,
    /// Dano cheio (ou EMP/rugido, que nao tiram vida).
    Hit,
}

impl Outcome {
    /// O Kaiju deve ficar atordoado (parry).
    pub fn stuns(self) -> bool {
        self == Outcome::Parried
    }
}

pub struct JMob {
    pub health: f32,
    spawned: bool,
    shots_left: i32,
    pub hurt_seq: i32,
    dead_ticks: i32,
    yaw: f32,
    have_yaw: bool,
    pub pilot: Option<u32>,
    was_powered: bool,
    /// `isWreck`: destroco reivindicavel (desligado, cai no pose de destroco).
    pub wreck: bool,
    /// Estava montando no tick anterior (o fim da montagem toca o `JAEGER_POWER_UP`).
    was_assembling: bool,
    last_slot: usize,
    slot_used: bool,
    punch_right: bool,
    gap: i32,
    cd_weapon: i32,
    cd_special: i32,
    cd_slam: i32,
    cd_horn: i32,
    last: JSync,
    synced_once: bool,
    stepped: i32,
    energy: f32,
    cds: [i32; 6],
    combo_step: i32,
    since_punch: i32,
    weapon_ready: i32,
    bracing: bool,
    momentum: f32,
    /// Aceleradores (frente e lado), como o `throttle` do original.
    throttle: f32,
    strafe_thr: f32,
    /// Estado de combate: uma acao por vez.
    pub cs: CombatState,
    body: phys::Body,
    dodge_way: i32,
    dodge_ticks: i32,
    dodge_dir: [f64; 2],
    last_yaw: f32,
    hud: i32,
    powered_sent: bool,
    /// Preenchido pelo tick: quem e este Jaeger (o Kaiju precisa para mirar).
    pub stats: Option<&'static JaegerStats>,
    /// Ticks com a defesa levantada (`braceTicks`).
    brace_ticks: i32,
    /// Tick em que a defesa foi levantada (`braceStartTick`) e se ela vale parry (`parryArmed`:
    /// pelo menos 20 ticks desde a defesa anterior).
    brace_start: i32,
    parry_armed: bool,
    /// Aviso de golpe (`warnIncoming`): tick e Kaiju.
    cue_tick: i32,
    cue_kaiju: u32,
    /// Depois de um parry, o mesmo Kaiju nao acerta por 8 ticks (`parriedUntil`).
    parried_kaiju: u32,
    parried_until: i32,
    /// Janela de contra-ataque critico (ticks) aberta por um parry.
    pub counter_ticks: i32,
    /// Ticks de EMP restantes (painel e energia desligados).
    pub emp_ticks: i32,
    /// Tremor de tela a enviar (0..1) e contador de impactos.
    shake: f32,
    shake_seq: u8,
    shake_fresh: bool,
    /// Hitstop enviado ao cliente: contador e duracao.
    stop_seq: i32,
    stop_ticks: i32,
    /// Ticks ate o proximo golpe de Kaiju neste Jaeger (aviso do HUD); o Kaiju renova a cada tick.
    pub warn_left: i32,
    /// Duracao do aviso (`cueTicks`) e de onde vem o golpe (para `cueBehind`).
    pub cue_len: i32,
    /// Melhorias instaladas (`upgradeLevel`), lidas das tags da entidade.
    pub ups: crate::upgrades::Ups,
    pub ups_read: bool,
    /// Casco salvo na tag `rim_hp_<n>` da entidade (o estado do port nao vai no save).
    pub saved_hp: i32,
    pub cue_from: [f64; 3],
    /// Brilho "PARRY" no HUD.
    parry_flash: i32,
    /// Pos-combustor (`tickAfterburner`/`pushAfterburner`): combustivel (-1 = cheio na 1a vez),
    /// ligado, ticks desde a ultima queima e ticks de queima seguida.
    pub fuel: f32,
    pub burning: bool,
    since_burn: i32,
    burn_ticks: i32,
    /// A passada gigante (`Jaeger3xEntity.gait`/`struck`).
    pub feet: Option<crate::jgiant::JFeet>,
    step_cd: i32,
    alarm_cd: i32,
    last_hull_alarm: bool,
    /// Som da defesa levantando (tocado no tick).
    brace_sound: bool,
    /// Ligou o pos-combustor neste tick (som `JAEGER_THRUSTER` 5,0 / 0,7).
    burn_sound: bool,
    /// A onda de choque do pisao e da aterrissagem (`ShockwaveManager` gigante): centro, raio
    /// atual, raio maximo e quanto anda por tick.
    wave: Option<([f64; 3], f64, f64, f64)>,
    /// `fallDistance`: quanto caiu desde o ultimo chao (zera enquanto o pos-combustor levanta).
    fall_dist: f64,
    /// Braco esquerdo arrancado por um Kaiju (volta com o casco 100%).
    pub armless: bool,
    /// Preso nas garras deste Kaiju.
    pub seized_by: Option<u32>,
    /// `DATA_CARRIED`: levado no ar (Otachi) ou erguido pela garganta (Slattern) por este Kaiju.
    pub carried_by: Option<u32>,
    /// `droppedFrom`: altura de onde caiu ao ser solto (NaN = marcar no proximo tick).
    dropped_from: Option<f64>,
    /// Situacao do agarrao (para o HUD).
    grip: Option<server::Grip>,
    /// Arremesso (o Kaiju soltou e jogou longe): velocidade e ticks.
    knock: [f64; 2],
    knock_ticks: i32,
    /// Empurrao de colisao deste tick (somado ao movimento pedido, como o `setDeltaMovement`).
    push: [f64; 2],
    /// Quanto o empurrao perde por tick (0,85 no arremesso, 0,546 no atrito de um golpe).
    knock_decay: f64,
    /// Espinhos do Spineback cravados no casco (`quills`, ate 16).
    pub quills: i32,
    /// Arpao puxando um alvo: (id, ticks restantes) (`reelTick`).
    pub reel: Option<(u32, i32)>,
    /// Mensagem do visor e contador (muda a cada mensagem nova).
    msg: u8,
    msg_seq: u8,
    /// Relogio proprio (ticks vivos) e espera do Jaeger Bay.
    clock: i32,
    bay_cd: i32,
}

impl JMob {
    pub fn new(health: f32) -> Self {
        JMob {
            health,
            spawned: false,
            shots_left: 0,
            hurt_seq: 0,
            dead_ticks: -1,
            yaw: 0.0,
            have_yaw: false,
            pilot: None,
            was_powered: false,
            wreck: false,
            was_assembling: false,
            last_slot: 99,
            slot_used: false,
            punch_right: true,
            gap: 0,
            cd_weapon: 0,
            cd_special: 0,
            cd_slam: 0,
            cd_horn: 0,
            last: JSync::default(),
            synced_once: false,
            stepped: 0,
            energy: 0.0,
            cds: [0; 6],
            combo_step: 0,
            since_punch: 999,
            weapon_ready: 0,
            bracing: false,
            momentum: 0.0,
            throttle: 0.0,
            cs: CombatState::default(),
            strafe_thr: 0.0,
            body: phys::Body::default(),
            dodge_way: 0,
            dodge_ticks: 0,
            dodge_dir: [0.0; 2],
            last_yaw: 0.0,
            hud: 0,
            powered_sent: false,
            stats: None,
            brace_ticks: 0,
            brace_start: -1000,
            parry_armed: false,
            cue_tick: -1000,
            cue_kaiju: 0,
            parried_kaiju: 0,
            parried_until: -1000,
            counter_ticks: 0,
            emp_ticks: 0,
            shake: 0.0,
            shake_seq: 0,
            shake_fresh: false,
            stop_seq: 0,
            stop_ticks: 0,
            warn_left: 0,
            cue_len: 0,
            ups: [0; 6],
            ups_read: false,
            saved_hp: -1,
            cue_from: [0.0; 3],
            parry_flash: 0,
            feet: None,
            fuel: -1.0,
            burning: false,
            since_burn: 0,
            burn_ticks: 0,
            step_cd: 0,
            alarm_cd: 0,
            last_hull_alarm: false,
            brace_sound: false,
            burn_sound: false,
            wave: None,
            fall_dist: 0.0,
            armless: false,
            seized_by: None,
            carried_by: None,
            dropped_from: None,
            grip: None,
            knock: [0.0; 2],
            knock_ticks: 0,
            push: [0.0; 2],
            knock_decay: 0.85,
            quills: 0,
            reel: None,
            msg: 0,
            msg_seq: 0,
            clock: 0,
            bay_cd: 20,
        }
    }

    /// Mostra uma mensagem no visor (`weapons::MSGS`).
    pub fn say(&mut self, msg: u8) {
        self.msg = msg;
        self.msg_seq = self.msg_seq.wrapping_add(1);
        self.hud = 0;
    }

    /// Tremor de tela para o piloto: vale o maior entre os impactos ainda nao enviados.
    pub fn add_shake(&mut self, amp: f32) {
        let amp = amp.clamp(0.0, 1.0);
        self.shake = if self.shake_fresh { self.shake.max(amp) } else { amp };
        self.shake_fresh = true;
        self.shake_seq = self.shake_seq.wrapping_add(1);
        self.hud = 0; // manda o HUD agora, sem esperar os 3 ticks
    }

    /// Janela de parry aberta agora (so para o HUD): defesa armada nos primeiros ticks.
    pub fn parry_open(&self) -> bool {
        self.bracing && self.parry_armed && self.brace_ticks <= config::get().parry_window
    }

    /// `parries`: a defesa apara este golpe? Defesa armada e levantada ha no maximo 10 ticks, ou
    /// levantada logo depois do aviso deste mesmo Kaiju (ate 3 ticks antes e 30 depois do aviso).
    fn parries(&self, kaiju: u32, kind: HitKind) -> bool {
        if !self.parry_armed || !kind.parryable() {
            return false;
        }
        if self.brace_ticks <= config::get().parry_window {
            return true;
        }
        kaiju == self.cue_kaiju && self.brace_start >= self.cue_tick - 3 && self.clock - self.cue_tick <= 30
    }
}

/// O Jaeger esta de frente para `point` (`faces`: ate 135 graus).
pub fn faces(yaw: f32, pos: [f64; 3], point: [f64; 3]) -> bool {
    let want = (-(point[0] - pos[0]).atan2(point[2] - pos[2])).to_degrees() as f32;
    angle_diff(want, yaw) <= 135.0
}

/// Aplica um golpe do Kaiju (`hurtServer` do `JaegerEntity`): esquiva, parry, defesa de frente
/// (35% do dano), dano depois da armadura (regras do Minecraft, tenacidade 8). `facing` diz se o
/// Jaeger esta de frente para quem bateu. Devolve o desfecho e o dano que entrou no casco.
pub fn receive_hit(st: &mut JMob, stats: &JaegerStats, inc: &Incoming, facing: bool) -> (Outcome, f32) {
    let cfg = config::get();
    if st.dead_ticks >= 0 || st.health <= 0.0 || !st.spawned || st.cs.action == jaeger::ASSEMBLE {
        return (Outcome::Ignored, 0.0);
    }
    match inc.kind {
        HitKind::Emp => {
            // `hitByEmp`: os imunes so recebem a mensagem; os outros apagam e ficam com 30% da energia.
            if jaeger::variant(stats.id).emp_immune {
                st.say(crate::weapons::say::EMP_IMMUNE);
                return (Outcome::Ignored, 0.0);
            }
            // `hitByEmp(ticks)`: o Kaiju diz quanto tempo (o Leatherback gigante, 300); sem isso, a config.
            let ticks = if inc.dmg > 0.0 { inc.dmg as i32 } else { cfg.emp_ticks };
            st.emp_ticks = st.emp_ticks.max(ticks);
            st.energy *= 0.3;
            st.bracing = false;
            st.cs.buffered = None;
            st.say(crate::weapons::say::EMP);
            return (Outcome::Hit, 0.0);
        }
        HitKind::Roar => {
            // O rugido so treme (`shakeAround`); quem esta dentro do Jaeger nao sofre o efeito.
            st.add_shake(0.7);
            return (Outcome::Hit, 0.0);
        }
        _ => {}
    }
    let held = inc.kind == HitKind::Held;
    if st.dodge_ticks > 0 && !held {
        st.say(crate::weapons::say::EVADED);
        return (Outcome::Dodged, 0.0);
    }
    if inc.kaiju != 0 && inc.kaiju == st.parried_kaiju && st.clock <= st.parried_until {
        return (Outcome::Ignored, 0.0);
    }
    let mut amount = inc.dmg;
    let armor = stats.armor;
    // Acido no gigante: atravessa metade da armadura.
    let armor_now = if inc.kind == HitKind::Acid { armor * 0.5 } else { armor };
    let mut outcome = Outcome::Hit;
    if st.bracing && !held && facing {
        if st.parries(inc.kaiju, inc.kind) {
            // `parry`: +15 de energia, 70 ticks de contra-ataque, o aviso zera.
            st.counter_ticks = cfg.counter_window;
            st.cue_tick = -1000;
            st.parried_kaiju = inc.kaiju;
            st.parried_until = st.clock + 8;
            st.parry_flash = 14;
            st.energy = (st.energy + 15.0).min(stats.max_energy);
            st.add_shake(wp_shake(1.2));
            st.say(crate::weapons::say::PARRY);
            return (Outcome::Parried, 0.0);
        }
        amount *= 1.0 - cfg.block_reduction;
        outcome = Outcome::Blocked;
    }
    let dealt = crate::giant::after_armor(amount, armor_now, crate::giant::JAEGER_TOUGHNESS);
    if dealt <= 0.0 {
        return (outcome, 0.0);
    }
    st.health -= dealt;
    st.hurt_seq += 1;
    // `sendShake(min(3, 0.4 + dano/14))`.
    st.add_shake(wp_shake((0.4 + dealt / 14.0).min(3.0)));
    (outcome, dealt)
}

fn wp_shake(v: f32) -> f32 {
    crate::weapons::shake01(v)
}

/// Golpe do Kaiju em um Jaeger (de fora do tick do Jaeger): resolve e toca faiscas e sons.
pub fn hit_jaeger(jaegers: &Jaegers, host: &mut dyn ServerHost, ent: EntityRef, inc: &Incoming) -> Outcome {
    let id = ent.id();
    let pos = ent.position(&*host);
    let yaw = ent.rotation(&*host).map_or(0.0, |r| r[0]);
    let facing = pos.map_or(true, |p| faces(yaw, p, inc.from));
    let (out, dealt, stats) = {
        let mut m = jaegers.lock().unwrap();
        let Some(st) = m.get_mut(&id) else { return Outcome::Ignored };
        let Some(stats) = st.stats else { return Outcome::Ignored };
        let (o, d) = receive_hit(st, stats, inc, facing);
        (o, d, stats)
    };
    let Some(pos) = pos else { return out };
    let body = [pos[0], pos[1] + stats.height as f64 * 0.55, pos[2]];
    // Faiscas entre o corpo e quem bateu (`lerp(at, 0.35)`).
    let spark = [body[0] + (inc.from[0] - body[0]) * 0.35, body[1] + (inc.from[1] + stats.height as f64 * 0.6 - body[1]) * 0.35, body[2] + (inc.from[2] - body[2]) * 0.35];
    match out {
        Outcome::Parried => {
            let point = [body[0] + (inc.from[0] - body[0]) * 0.4, pos[1] + stats.height as f64 * 0.6, body[2] + (inc.from[2] - body[2]) * 0.4];
            fx::show(host, ent, &fx::parry_cmds(point, 1.2));
            fx::play(host, ent, fx::ev::JAEGER_PARRY, point, 6.0, 0.9);
        }
        Outcome::Dodged => {
            // `PLAYER_ATTACK_SWEEP` 4,0 / 0,5 no original.
            fx::play_vanilla(host, ent, "minecraft:entity.player.attack.sweep", body, 4.0, 0.5);
        }
        Outcome::Hit | Outcome::Blocked if dealt > 0.0 => {
            fx::show(host, ent, &fx::jaeger_hurt_cmds(spark, dealt));
            fx::play(host, ent, fx::ev::JAEGER_HURT, body, 4.0, 0.8 + ((id as f32 * 0.37 + dealt) % 1.0) * 0.2);
        }
        Outcome::Hit if inc.kind == HitKind::Emp => {
            fx::play(host, ent, fx::ev::JAEGER_POWER_DOWN, body, 5.0, 0.6);
        }
        _ => {}
    }
    out
}

/// Jaegers que um Kaiju pode atacar: com piloto, vivos e montados. (id, largura, altura)
pub fn targets(jaegers: &Jaegers) -> Vec<(u32, f32, f32)> {
    jaegers
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, st)| st.pilot.is_some() && st.dead_ticks < 0 && st.health > 0.0 && st.spawned)
        .filter_map(|(id, st)| st.stats.map(|s| (*id, s.width, s.height)))
        .collect()
}

/// O braco esquerdo esta em risco num agarrao (`armWithin`): ainda tem o braco e o casco esta em
/// 60% ou menos.
pub fn arm_at_stake(jaegers: &Jaegers, id: u32) -> bool {
    jaegers.lock().unwrap().get(&id).is_some_and(|st| {
        !st.armless && st.dead_ticks < 0 && st.stats.is_some_and(|s| st.health <= s.health * 0.6)
    })
}

/// O piloto de um Jaeger.
pub fn pilot_of(jaegers: &Jaegers, id: u32) -> Option<u32> {
    jaegers.lock().unwrap().get(&id).and_then(|st| st.pilot)
}

/// `ModNetworking.shakeAround`: treme a camera de quem pilota perto, `forca x (1 - d/raio)^2`.
pub fn shake_around(jaegers: &Jaegers, host: &mut dyn ServerHost, at: [f64; 3], power: f32, radius: f64) {
    let ids: Vec<u32> = jaegers.lock().unwrap().iter().filter(|(_, st)| st.pilot.is_some()).map(|(id, _)| *id).collect();
    for id in ids {
        let Some(p) = host.entity(id).and_then(|e| e.position(&*host)) else { continue };
        let d = ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2)).sqrt();
        if d > radius {
            continue;
        }
        let f = 1.0 - d / radius;
        if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
            st.add_shake(wp_shake(power * (f * f) as f32));
        }
    }
}

/// Um Kaiju agarrou este Jaeger.
pub fn pin(jaegers: &Jaegers, id: u32, kaiju: u32, at_stake: bool) {
    if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
        st.seized_by = Some(kaiju);
        st.bracing = false;
        st.dodge_ticks = 0;
        st.add_shake(0.8);
        let _ = at_stake;
        st.say(crate::weapons::say::SEIZED);
    }
}

/// `CombatUtil.knock` num Jaeger: empurrao de `strength` (resistencia 0,8: x0,32) para longe de
/// `from`, que o atrito do chao (x0,546 por tick) vai freando; `up` levanta (x0,44).
pub fn shove(jaegers: &Jaegers, id: u32, pos: [f64; 3], from: [f64; 3], strength: f64, up: f64) {
    let (dx, dz) = (pos[0] - from[0], pos[2] - from[2]);
    let l = (dx * dx + dz * dz).sqrt();
    let k = strength * (1.0 - 0.8 * 0.85);
    let u = up * (1.0 - 0.8 * 0.7);
    if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
        let dir = if l < 0.01 { [0.0, 0.0] } else { [dx / l, dz / l] };
        let carry = if st.knock_ticks > 0 { st.knock } else { st.body.vel };
        st.knock = [carry[0] + dir[0] * k, carry[1] + dir[1] * k];
        st.knock_ticks = 12;
        st.knock_decay = 0.546;
        if u > 0.0 {
            st.body.fall = st.body.fall.min(0.0) - u;
        }
    }
}

/// Empurrao continuo de colisao (`setDeltaMovement(delta + push)`): entra no movimento do proximo
/// tick, junto com o comando do piloto.
fn add_push(st: &mut JMob, push: [f64; 2]) {
    st.push = [st.push[0] + push[0], st.push[1] + push[1]];
}

/// `separateFromJaegers`: o Kaiju empurra o Jaeger `id` para fora (0,12 por tick).
pub fn nudge(jaegers: &Jaegers, id: u32, push: [f64; 2]) {
    if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
        if st.seized_by.is_none() && st.carried_by.is_none() {
            add_push(st, push);
        }
    }
}

/// `onTheBlade` (Raiju gigante): o Jaeger esta golpeando com uma lamina (Chain Sword, Sting-Blades,
/// Thundercloud) ou em guarda tendo uma dessas.
pub fn on_the_blade(jaegers: &Jaegers, id: u32) -> bool {
    use crate::jaeger::Special;
    let m = jaegers.lock().unwrap();
    let Some(st) = m.get(&id) else { return false };
    let Some(stats) = st.stats else { return false };
    let v = jaeger::variant(stats.id);
    let blade = |s: Special| matches!(s, Special::ChainSword | Special::StingBlades | Special::Thundercloud);
    let swinging = (st.cs.action == jaeger::SPECIAL && blade(v.special)) || (st.cs.action == jaeger::SPECIAL_ALT && v.alt.is_some_and(blade));
    let braced = st.bracing && (blade(v.special) || v.alt.is_some_and(blade));
    swinging || braced
}

/// O Jaeger esta golpeando com o especial de lamina (`BLADES`: Chain Sword, Sting-Blades,
/// Thundercloud).
fn swinging_blade(st: &JMob, stats: &JaegerStats) -> bool {
    use crate::jaeger::Special;
    let v = jaeger::variant(stats.id);
    let blade = |s: Special| matches!(s, Special::ChainSword | Special::StingBlades | Special::Thundercloud);
    (st.cs.action == jaeger::SPECIAL && blade(v.special)) || (st.cs.action == jaeger::SPECIAL_ALT && v.alt.is_some_and(blade))
}

/// `stickQuills`: espinhos cravados (no maximo 16); o primeiro avisa o piloto.
pub fn stick_quills(jaegers: &Jaegers, id: u32, n: i32) {
    if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
        if st.quills == 0 && n > 0 {
            st.say(crate::weapons::say::QUILLS);
        }
        st.quills = (st.quills + n).min(16);
    }
}

/// `setCarrier`: o Kaiju passa a carregar o Jaeger (ou o solta: entao ele cai e a altura conta).
pub fn set_carrier(jaegers: &Jaegers, id: u32, kaiju: Option<u32>) {
    if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
        let was = st.carried_by.is_some();
        st.carried_by = kaiju;
        if kaiju.is_none() && was {
            st.dropped_from = Some(f64::NAN);
            st.body.vel = [st.body.vel[0] * 0.3, st.body.vel[1] * 0.3];
        }
    }
}

/// O Kaiju soltou o Jaeger; com `throw`, arremessado (blocos por tick).
pub fn release(jaegers: &Jaegers, id: u32, throw: Option<[f64; 2]>) {
    if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
        st.seized_by = None;
        st.grip = None;
        if let Some(v) = throw {
            st.knock = v;
            st.knock_ticks = 12;
            st.knock_decay = 0.85;
            st.add_shake(0.8);
        }
    }
}

/// `Jaeger3xEntity.landFromDrop`: `bodyFall` de 40 (onda que derruba os pequenos), dano de
/// `vidaMax x 0,006 x (queda - 11)` (nunca abaixo de 1), tremor 3,0 e "IMPACT: HULL DAMAGE".
fn land_from_drop(st: &mut JMob, world: &crate::hits::World, host: &mut dyn ServerHost, entity: EntityRef, stats: &'static JaegerStats, at: [f64; 3], fell: f64) {
    let max = stats.health;
    let hurt = (max * 0.006) as f64 * (fell - 21.0 + 10.0);
    st.health = (st.health - hurt as f32).max(1.0);
    // `shakeAround(3,0, 160)`: o proprio piloto (fora do mapa agora) e os outros perto.
    st.add_shake(wp_shake(3.0));
    shake_around(world.jaegers, host, at, 3.0, 160.0);
    if let Some(level) = entity.level(&*host) {
        crate::kstrike::body_fall_at(host, world, level, entity, at, 40.0);
    }
    fx::play(host, entity, fx::ev::JAEGER_IMPACT, at, 12.0, 0.5);
    fx::play(host, entity, fx::ev::KAIJU_STEP, at, 12.0, 0.6);
    fx::show(host, entity, &fx::dust_cmds(at, 6.0, "dirt"));
    if let Some(pe) = st.pilot.and_then(|p| host.entity(p)) {
        pe.run_command(host, "title @s actionbar {\"text\":\"IMPACT: HULL DAMAGE\"}", PermissionLevel::Gamemasters, true);
    }
}

/// `pushAfterburner`: o pos-combustor levanta? No original, so olhando mais de 30 graus para cima ou
/// sem direcao; `always` (config) faz sempre vencer a gravidade.
fn afterburner_lifts(always: bool, pitch: f32, fwd: i8, strafe: i8) -> bool {
    always || pitch < -30.0 || (fwd == 0 && strafe == 0)
}

/// `JaegerEntity.landing`: a aterrissagem pesada (`causeFallDamage` acima do limite). Onda de choque
/// com dano e empurrao em quem nao e Jaeger, Kaiju perto cambaleiam, `GIANT_IMPACT` + `BLAST`, sons,
/// tremor e a frente da onda andando (`ShockwaveManager`).
fn landing(st: &mut JMob, a: &Act, host: &mut dyn ServerHost, feet: [f64; 3], distance: f32) {
    let k = (distance / 100.0).clamp(0.0, 2.0);
    let k1 = k.min(1.0);
    let pace = config::get().pace as f64;
    let size = wp::S;
    let wave_scale = 2.0;
    let radius = (10.0 + 15.0 * k as f64).min(45.0) * wave_scale;
    let damage = melee(a.stats) * (2.0 + 3.0 * k);
    // A onda: dano e empurrao (`knock (1 + k) x pace`, `up (0,6 + 0,4k) x pace`), menos em Jaegers.
    let wave = HitSpec {
        dmg: damage,
        dtype: "rim:jaeger_slam",
        knock: 1.0 + k as f64,
        up: 0.6 + 0.4 * k1 as f64,
        from: feet,
        at: Some(feet),
        ..Default::default()
    };
    let center = [feet[0], feet[1] + 2.0, feet[2]];
    for t in hit_targets(host, a, center, radius) {
        if matches!(t.who, Who::Jaeger(_)) || !t.in_sphere(center, radius) {
            continue;
        }
        hit_one(host, a, &t, &wave);
    }
    if k >= 0.3 {
        let reel = radius * 0.7;
        let tonto = HitSpec { from: feet, stagger: 20.0 + 30.0 * k, balance: (18.0 + 26.0 * k) as i32, ..Default::default() };
        for t in hit_targets(host, a, feet, reel + 20.0) {
            let edge = hits::dist2([t.pos[0], 0.0, t.pos[2]], [feet[0], 0.0, feet[2]]).sqrt() - t.w * 0.5;
            if t.is_kaiju() && edge <= reel && (t.pos[1] - feet[1]).abs() < 6.0 * size {
                let (_, stag) = hit_one(host, a, &t, &tonto);
                if stag {
                    st.say(wp::say::STAGGERED);
                }
            }
        }
    }
    // `destroySphere(pes, min(9, 2,5 + 3,5k) x size, HEAVY, terreno, 0,3 + 0,2k)`, o chao chamuscado
    // (k >= 0,5) e `flingDebris(pes, 4 + 8k, (0,6 + 0,4k) x pace)`.
    if let Some(level) = a.entity.level(&*host) {
        // A onda (`ShockwaveManager.spawn(..., shatter)`) tambem quebra o chao macio.
        crate::destruction::shockwave(host, level, feet, radius, true, Some(a.entity), true);
        let crater = (2.5 + 3.5 * k as f64).min(9.0) * size;
        crate::destruction::destroy_sphere(host, level, feet, crater, crate::destruction::HEAVY, true, 0.3 + 0.2 * k1, Some(a.entity), true);
        if k >= 0.5 {
            crate::destruction::scorch_ground(host, level, feet, radius * 0.45);
        }
        crate::destruction::fling_debris(host, level, feet, (4.0 + 8.0 * k) as i32, (0.6 + 0.4 * k1 as f64) * pace);
    }
    // `dustRing(pes + 0,5, raio x 0,35, 14 + 14k)`.
    let points = (14.0 + 14.0 * k1) as usize;
    let ring_r = radius * 0.35;
    let mut dust = Vec::new();
    for i in 0..points {
        let ang = std::f64::consts::TAU * i as f64 / points as f64;
        let p = [feet[0] + ang.cos() * ring_r, feet[1] + 0.8, feet[2] + ang.sin() * ring_r];
        dust.push(fx::particle("minecraft:cloud", p, [0.2, 0.1, 0.2], 0.05, 1));
    }
    fx::show(host, a.entity, &dust);
    cfx(st, host, a.entity, feet, |f| {
        f.giant_impact(feet, radius as f32, k);
        if k >= 0.4 {
            let at = [feet[0], feet[1] + 2.0 * size, feet[2]];
            f.blast(at, (0.6 + 0.6 * k1) * size as f32, None);
        }
    });
    fx::play(host, a.entity, fx::ev::JAEGER_SLAM, feet, 6.0 + 3.0 * k1, 0.8 - 0.25 * k1);
    if k >= 0.3 {
        fx::play(host, a.entity, fx::ev::EXPLOSION, feet, 6.0 + 4.0 * k1, 0.6 - 0.1 * k1);
    }
    shake_around(a.jaegers, host, feet, (1.2 + 2.3 * k).min(3.5), radius * 4.0);
    st.add_shake(wp_shake((1.2 + 2.3 * k).min(3.5)));
    if distance >= 100.0 {
        if let Some(pe) = a.pilot {
            pe.run_command(host, "title @s actionbar {\"text\":\"IMPACT\",\"color\":\"red\",\"bold\":true}", PermissionLevel::Gamemasters, true);
        }
        st.add_shake(wp_shake(3.0));
    }
    // A frente da onda andando (`(1,2 + 0,4k) x pace` por tick).
    st.wave = Some((feet, 0.5, radius, (1.2 + 0.4 * k1 as f64) * pace));
}

/// `kneesDown`: os dois joelhos (3,5 a frente, 3,7 para cada lado) batem no chao.
fn knees_down(st: &JMob, jaegers: &Jaegers, host: &mut dyn ServerHost, entity: EntityRef, pos: [f64; 3]) {
    let (f, r) = axes(st.yaw);
    for s in [-1.0, 1.0] {
        let knee = [pos[0] + f[0] * 3.5 + r[0] * s * 3.7, pos[1], pos[2] + f[1] * 3.5 + r[1] * s * 3.7];
        cfx(st, host, entity, knee, |x| x.giant_step(knee, 3.0, "dirt"));
        fx::play(host, entity, fx::ev::EXPLOSION, knee, 8.0, 0.5);
    }
    fx::play_vanilla(host, entity, "minecraft:entity.zombie.attack_iron_door", [pos[0], pos[1] + 10.0, pos[2]], 6.0, 0.45);
    shake_around(jaegers, host, pos, 1.8, 120.0);
}

/// `footDown` do Jaeger gigante (size 3): pisa em quem e pequeno e faz o estrondo da bota.
#[allow(clippy::too_many_arguments)]
fn boot_down(st: &mut JMob, world: &crate::hits::World, host: &mut dyn ServerHost, level: mod_api::LevelRef, entity: EntityRef, foot: [f64; 3], speed: f32, strength: f32) {
    let size = 3.0;
    // O lado do cliente: o passo metalico e o tremor (`impactShake(0,75, 34 x size)`).
    let pitch = 0.7 + ((st.body.clock % 7) as f32) * 0.02;
    fx::play(host, entity, fx::ev::JAEGER_STEP, foot, 3.0 + speed, pitch);
    shake_around(world.jaegers, host, foot, 0.75, 34.0 * size);
    let pilot = st.pilot;
    let pilot_ent = pilot.and_then(|p| host.entity(p));
    let r = 1.6 * size;
    let mut skip = vec![entity.id()];
    skip.extend(pilot);
    for t in crate::hits::gather(host, world, level, &skip, foot, r + 4.0) {
        if t.is_kaiju() || matches!(t.who, crate::hits::Who::Jaeger(_)) || t.h >= 3.5 * size {
            continue;
        }
        if (t.pos[0] - foot[0]).abs() > r || (t.pos[2] - foot[2]).abs() > r || t.pos[1] + t.h < foot[1] - 0.5 || t.pos[1] > foot[1] + 2.0 * size {
            continue;
        }
        if t.ent.hurt(host, "rim:kaiju_stomp", 10.0 * 1.725, Some(entity), pilot_ent).unwrap_or(false) {
            server::knock_small(host, t.ent, t.pos, foot, 0.8, 0.3);
        }
    }
    // `footDown`: `destroySphere(pe + 0,6, 1,7 x size, 1)` (so o que e macio: folhas, flores, vidro).
    crate::destruction::destroy_sphere(host, level, [foot[0], foot[1] + 0.6, foot[2]], 1.7 * size, 1, false, 0.0, Some(entity), true);
    // `onFootfall` + `GiantEffects.footfall(BOOT)`.
    let pace = config::get().pace;
    let f = crate::jgiant::boot_force(speed, pace) * strength;
    let hard = ((f - 1.0) / 0.4).clamp(0.0, 1.0);
    cfx(st, host, entity, foot, |x| x.giant_step(foot, 3.0 * f, "dirt"));
    fx::play(host, entity, fx::ev::EXPLOSION, foot, 6.0 * f, 0.5);
    if f >= 1.02 {
        let rr = 10.0 + 8.0 * hard as f64;
        for t in crate::hits::gather(host, world, level, &skip, foot, rr) {
            if t.h >= 10.5 || t.pos[1] + t.h < foot[1] - 6.0 || t.pos[1] > foot[1] + 6.0 {
                continue;
            }
            let d = ((t.pos[0] - foot[0]).powi(2) + (t.pos[2] - foot[2]).powi(2)).sqrt();
            if d > rr {
                continue;
            }
            let falloff = (1.0 - 0.6 * d / rr) as f32;
            let by = pilot_ent.or(Some(entity));
            if t.ent.hurt(host, "rim:kaiju_stomp", (6.0 + 8.0 * hard) * falloff, Some(entity), by).unwrap_or(false) {
                server::knock_small(host, t.ent, t.pos, foot, (1.0 + 0.4 * hard as f64) * falloff as f64, (0.45 + 0.25 * hard as f64) * falloff as f64);
            }
        }
        shake_around(world.jaegers, host, foot, 0.9 + 0.9 * hard, 90.0 + 50.0 * hard as f64);
    }
    fx::play_vanilla(host, entity, "minecraft:entity.iron_golem.step", foot, 6.0 * strength, 0.5);
    fx::play_vanilla(host, entity, "minecraft:block.piston.contract", [foot[0], foot[1] + 8.0, foot[2]], 2.0 * strength, 0.55);
}

/// O Kaiju arrancou o braco esquerdo (`loseArm`).
pub fn tear_arm(jaegers: &Jaegers, host: &mut dyn ServerHost, ent: EntityRef) {
    let id = ent.id();
    let stats = {
        let mut m = jaegers.lock().unwrap();
        let Some(st) = m.get_mut(&id) else { return };
        if st.armless || st.dead_ticks >= 0 {
            return;
        }
        st.armless = true;
        st.seized_by = None;
        st.grip = None;
        st.add_shake(1.0);
        st.say(crate::weapons::say::ARM_LOST);
        st.stats
    };
    let (Some(stats), Some(pos)) = (stats, ent.position(&*host)) else { return };
    let yaw = ent.rotation(&*host).map_or(0.0, |r| r[0]);
    let at = place_at(crate::weapons::Place::Model(15.0, -34.0, 0.0), stats, pos, yaw);
    fx::show(host, ent, &fx::sparks_cmds(at, stats.model_scale * 0.5));
    fx::show(host, ent, &fx::smoke_cmds(at, 3.0));
    fx::play(host, ent, fx::ev::JAEGER_IMPACT, at, 10.0, 0.6);
    fx::play(host, ent, fx::ev::DEBRIS, at, 10.0, 0.4);
}

/// Mensagem para o visor de um Jaeger (de fora do tick dele).
pub fn note(jaegers: &Jaegers, id: u32, msg: u8) {
    if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
        st.say(msg);
    }
}

/// Conserta o casco (kit de reparo, bloco de ferro, Jaeger Bay). Devolve false se ja esta inteiro.
pub fn repair(st: &mut JMob, stats: &JaegerStats, amount: f32) -> bool {
    if st.dead_ticks >= 0 || st.health >= stats.health || amount <= 0.0 {
        return false;
    }
    st.health = (st.health + amount).min(stats.health);
    true
}

/// Um segundo de Jaeger Bay num Jaeger estacionado (`JaegerBayBlockEntity.serverTick`): +6 de
/// energia se faltar; conserta `min(12, ceil(falta), estoque)` se faltar mais de 0,5 de casco.
/// Devolve (casco consertado, se trabalhou). So Jaegers parados: sem piloto, vivos, montados.
pub fn bay_service(jaegers: &Jaegers, id: u32, stock: i32) -> Option<(i32, bool)> {
    let mut m = jaegers.lock().unwrap();
    let st = m.get_mut(&id)?;
    let stats = st.stats?;
    if st.pilot.is_some() || st.dead_ticks >= 0 || st.health <= 0.0 || !st.spawned || st.cs.action == jaeger::ASSEMBLE {
        return None;
    }
    let mut working = false;
    if st.energy < stats.max_energy {
        st.energy = (st.energy + 6.0).min(stats.max_energy);
        working = true;
    }
    let missing = stats.health - st.health;
    let mut healed = 0;
    if missing > 0.5 && stock > 0 {
        healed = (12.0f32.min(missing.ceil()) as i32).min(stock);
        st.health = (st.health + healed as f32).min(stats.health);
        working = true;
    }
    Some((healed, working))
}

/// `warnIncoming`: o Kaiju `kaiju` vai acertar em `eta` ticks. Marca o aviso (o parry pode vir
/// logo depois dele) e mostra no HUD.
pub fn warn_incoming(jaegers: &Jaegers, id: u32, kaiju: u32, eta: i32, from: [f64; 3]) {
    if let Some(st) = jaegers.lock().unwrap().get_mut(&id) {
        st.cue_tick = st.clock;
        st.cue_kaiju = kaiju;
        st.warn_left = eta.max(1);
        st.cue_len = eta.max(1);
        st.cue_from = from;
        st.hud = 0;
    }
}

/// Medidas do Jaeger vivo `id`.
pub fn stats_of(jaegers: &Jaegers, id: u32) -> Option<&'static JaegerStats> {
    jaegers.lock().unwrap().get(&id).and_then(|j| j.stats)
}

pub fn stats_for(name: &str) -> Option<&'static JaegerStats> {
    stats::JAEGERS.iter().find(|s| s.id == name)
}

/// Texto curto dos comandos, mostrado ao piloto ao entrar.
pub const CONTROLS: &str = "WASD anda, correr acelera, clique esq soco, dir arma, pulo esquiva. R pisao, Z especial, X especial 2, C defesa, V buzina, G luzes. Agache duas vezes para sair (segurar agachar defende).";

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

fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    d.abs()
}

pub fn tick(
    jaegers: &Jaegers,
    kaiju: &Mobs,
    kinds: &Kinds,
    host: &mut dyn ServerHost,
    stats: &'static JaegerStats,
    entity: EntityRef,
    key: Option<&AttachmentKey<JSync>>,
    ground: &dyn Fn(&dyn mod_api::Host, mod_api::LevelRef, f64, f64, f64) -> Option<f64>,
    inputs: &Inputs,
    bay: Option<mod_api::BlockKey>,
) {
    let Some(pos) = entity.position(&*host) else { return };
    let id = entity.id();
    let mut st = {
        let mut m = jaegers.lock().unwrap();
        m.remove(&id).unwrap_or_else(|| JMob::new(stats.health))
    };
    if !st.ups_read {
        // Primeiro tick deste Jaeger nesta sessao: casco salvo (nucleo, destroco, save) e dono.
        if let Some(hp) = crate::cores::saved_hp(&*host, entity) {
            st.health = hp.max(1.0);
            st.saved_hp = hp.round() as i32;
        }
        st.wreck = entity.tags(&*host).is_some_and(|t| t.contains("rim_wreck"));
    }
    if !st.ups_read || st.clock % 100 == 0 {
        st.ups = crate::upgrades::read(&*host, entity);
        st.ups_read = true;
    }
    let stats = crate::upgrades::upgraded(stats, st.ups);
    crate::upgrades::set_current(st.ups);
    st.stats = Some(stats);
    let done = tick_inner(&mut st, jaegers, kaiju, kinds, host, stats, entity, key, ground, pos, inputs, bay);
    crate::upgrades::set_current([0; 6]);
    if !done && st.clock % 100 == 0 && st.dead_ticks < 0 {
        st.saved_hp = crate::cores::save_hp(host, entity, st.health, st.saved_hp);
    }
    if !done {
        jaegers.lock().unwrap().insert(id, st);
    }
}


fn find_player(host: &mut dyn ServerHost, level: mod_api::LevelRef, id: u32) -> Option<mod_api::PlayerRef> {
    let mut found = None;
    let _ = level.visit_online_players(&*host, &mut |p| {
        if p.entity().id() == id {
            found = Some(p);
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    });
    found
}

fn energy_regen(stats: &JaegerStats) -> f32 {
    jaeger::energy_regen(stats.id) * (1.0 + 0.2 * crate::upgrades::level(crate::upgrades::REACTOR))
}

/// Bonus de velocidade maxima (fracao) dos Jaegers rapidos.
fn momentum_boost(id: &str) -> f64 {
    match id {
        "gipsy_danger" => 1.7,
        "striker_eureka" => 2.2,
        "crimson_typhoon" => 2.0,
        "cherno_alpha" => 0.95,
        "coyote_tango" => 1.65,
        "horizon_brave" => 1.2,
        _ => 0.0,
    }
}

/// Velocidade maxima (blocos por tick): a do original (speed x pace x 0,8 x corrida x 2,2 x
/// (1 + impulso)) vezes `movement.speed_scale` da config.
pub(crate) fn top_speed(stats: &JaegerStats, cfg: &config::Config) -> f64 {
    let attr = stats.speed as f64 * cfg.pace as f64 * cfg.speed_scale;
    attr * 0.8 * cfg.sprint_multiplier * 2.2 * (1.0 + cfg.momentum_scale * momentum_boost(stats.id))
}

/// Recarga da arma: a do original vezes o `weaponReload` do gigante (3).
fn weapon_cooldown(v: &jaeger::Variant) -> i32 {
    config::cooldown((v.weapon.cooldown() as f32 * crate::giant::WEAPON_RELOAD).round() as i32)
}

/// Recarga do especial: a do original vezes o `specialReload` do modo gigante.
fn special_cooldown(sp: Special) -> i32 {
    let reactor = (1.0 - 0.1 * crate::upgrades::level(crate::upgrades::REACTOR)).max(0.5);
    config::cooldown((sp.cooldown() as f32 * reactor * sp.reload()).round() as i32)
}

/// `getMaxFuel`: 60 + 40 x impulso, +15% por nivel de reator.
pub(crate) fn max_fuel(stats: &JaegerStats) -> f32 {
    (60.0 + 40.0 * momentum_boost(stats.id) as f32) * (1.0 + 0.15 * crate::upgrades::level(crate::upgrades::REACTOR))
}

/// `getFuel`: -1 vale como tanque cheio.
fn fuel_of(st: &JMob, stats: &JaegerStats) -> f32 {
    if st.fuel < 0.0 { max_fuel(stats) } else { st.fuel }
}

/// `afterburnBoost`: sobe em curva exponencial ate +30% em 80 ticks de queima.
pub(crate) fn afterburn_boost(burn_ticks: i32) -> f32 {
    let t = (burn_ticks as f32).min(80.0);
    0.3 * ((t / 24.0).exp() - 1.0) / ((80.0f32 / 24.0).exp() - 1.0)
}

/// `tickAfterburner`: gasta 1 por tick queimando; parado 60 ticks, recarrega o tanque em 400.
fn tick_afterburner(st: &mut JMob, host: &mut dyn ServerHost, entity: EntityRef, stats: &JaegerStats, pos: [f64; 3], piloted: bool, down: bool, assembling: bool) {
    let max = max_fuel(stats);
    if st.fuel < 0.0 {
        st.fuel = max;
    }
    if st.burning && (!piloted || down || assembling) {
        st.burning = false;
    }
    if st.burning {
        st.fuel = (st.fuel - 1.0).max(0.0);
        st.since_burn = 0;
        if st.fuel <= 0.0 {
            st.burning = false;
            fx::play(host, entity, fx::ev::JAEGER_SERVO, pos, 3.0, 0.5);
        } else if st.clock % 6 == 0 {
            fx::play(host, entity, fx::ev::JAEGER_THRUSTER, pos, 3.5, 0.75 + 0.5 * (1.0 - st.fuel / max));
        }
    } else {
        st.since_burn += 1;
        if st.since_burn > 60 {
            st.fuel = (st.fuel + max / 400.0).min(max);
        }
    }
    st.fuel = st.fuel.min(max);
}

fn can_act(st: &JMob, _v: &jaeger::Variant, _free: bool) -> bool {
    st.cs.action == 0 && !st.bracing
}

/// Um comando do piloto (evento do canal `rim:pilot`). Ocupado: descarta (CombatState).
fn handle_input(st: &mut JMob, v: &'static jaeger::Variant, stats: &JaegerStats, ev: u8, _yaw: f32) {
    match ev {
        pilot::AFTERBURNER_START => {
            // `AFTERBURNER_START`: sem sistemas fora, sem montar, com mais de 1 de combustivel.
            let down = st.emp_ticks > 0 || st.pilot.is_none();
            if down || st.cs.action == jaeger::ASSEMBLE || !(fuel_of(st, stats) > 1.0) {
                return;
            }
            st.burning = true;
            st.burn_sound = true;
            return;
        }
        pilot::AFTERBURNER_STOP => {
            st.burning = false;
            return;
        }
        pilot::BRACE_START => {
            // `BRACE_START` do original: nao durante acao que prende o corpo, sem EMP, energia > 4.
            let rooted = st.cs.action != 0 && jaeger::base_timing(st.cs.action).2;
            if rooted || st.emp_ticks > 0 || st.energy <= 4.0 {
                return;
            }
            st.bracing = true;
            st.brace_ticks = 0;
            // Defesa so vale parry se a anterior comecou ha pelo menos 20 ticks.
            st.parry_armed = st.clock - st.brace_start >= 20;
            st.brace_start = st.clock;
            st.brace_sound = true;
            st.hud = 0;
            return;
        }
        pilot::BRACE_STOP => {
            st.bracing = false;
            return;
        }
        pilot::LIGHTS | pilot::HORN if st.cs.action != 0 => return,
        _ => {}
    }
    if st.bracing {
        return;
    }
    if st.cs.action != 0 {
        if matches!(ev, pilot::PUNCH | pilot::SLAM | pilot::WEAPON | pilot::SPECIAL | pilot::SPECIAL_ALT | pilot::DASH | pilot::DODGE_BACK | pilot::DODGE_LEFT | pilot::DODGE_RIGHT) {
            // Trava de combate: o clique durante uma acao e descartado (ou guardado, se o
            // `input_buffer_ticks` da config for maior que 0).
            st.cs.offer(ev);
        }
        return;
    }
    let _ = stats;
    let spend = |st: &mut JMob, cost: f32| -> bool {
        if st.energy >= cost {
            st.energy -= cost;
            true
        } else {
            false
        }
    };
    match ev {
        pilot::PUNCH => {
            if !spend(st, 0.0) {
                return;
            }
            if st.since_punch as f32 > 40.0 * config::get().pace {
                st.combo_step = 0;
            }
            let a = if st.combo_step >= 2 {
                jaeger::UPPERCUT
            } else if st.combo_step % 2 == 0 {
                jaeger::PUNCH_RIGHT
            } else {
                jaeger::PUNCH_LEFT
            };
            st.combo_step = if st.combo_step >= 2 { 0 } else { st.combo_step + 1 };
            st.since_punch = 0;
            // Sem o braco esquerdo, o soco sai do direito (`punchWith` do original).
            let a = if st.armless && a == jaeger::PUNCH_LEFT { jaeger::PUNCH_RIGHT } else { a };
            start(st, a);
        }
        pilot::SLAM => {
            if st.cds[1] > 0 || !spend(st, jaeger::slam_energy()) {
                return;
            }
            st.cds[1] = jaeger::slam_cooldown();
            start(st, jaeger::SLAM);
        }
        pilot::WEAPON => {
            if st.cds[2] > 0 {
                return;
            }
            let chained = st.weapon_ready > 0 && st.shots_left > 0;
            let cost = if chained { v.weapon.energy() * 0.6 } else { v.weapon.energy() };
            if !spend(st, cost) {
                return;
            }
            st.cs.refire = chained;
            st.shots_left += 1;
            st.weapon_ready = 40;
            if st.shots_left >= v.weapon_clip() {
                st.shots_left = 0;
                st.weapon_ready = 0;
                st.cds[2] = weapon_cooldown(v);
            }
            start(st, jaeger::WEAPON);
        }
        pilot::SPECIAL | pilot::SPECIAL_ALT => {
            if ev == pilot::SPECIAL_ALT && v.alt.is_none() {
                return;
            }
            let sp = jaeger::special_for(v, if ev == pilot::SPECIAL_ALT { jaeger::SPECIAL_ALT } else { jaeger::SPECIAL });
            if st.cds[3] > 0 || !spend(st, sp.energy()) {
                return;
            }
            st.cds[3] = special_cooldown(sp);
            start(st, if ev == pilot::SPECIAL_ALT { jaeger::SPECIAL_ALT } else { jaeger::SPECIAL });
        }
        pilot::DASH | pilot::DODGE_BACK | pilot::DODGE_LEFT | pilot::DODGE_RIGHT => {
            if st.cds[4] > 0 || !spend(st, jaeger::dash_energy()) {
                return;
            }
            st.cds[4] = jaeger::dash_cooldown();
            let r = (st.yaw as f64).to_radians();
            let (fx, fz) = (-r.sin(), r.cos());
            let (lx, lz) = (r.cos(), r.sin());
            let push = 0.9 * config::get().pace as f64 * 1.3;
            let (way, d) = match ev {
                pilot::DASH => (1, [fx, fz]),
                pilot::DODGE_BACK => (0, [-fx, -fz]),
                pilot::DODGE_LEFT => (2, [lx, lz]),
                _ => (3, [-lx, -lz]),
            };
            st.dodge_way = way;
            st.dodge_dir = [d[0] * push, d[1] * push];
            st.dodge_ticks = (9.0 * config::get().pace).round() as i32;
            start(st, jaeger::DASH);
        }
        pilot::HORN => {
            if st.cds[5] > 0 {
                return;
            }
            st.cds[5] = jaeger::horn_cooldown();
            start(st, jaeger::HORN);
        }
        _ => {}
    }
}

/// Avanca o relogio da acao 1/pace por tick; devolve true quando passa um "tick de acao".
pub(crate) fn clock_step(st: &mut JMob) -> bool {
    st.cs.advance()
}

fn start(st: &mut JMob, action: i32) {
    st.cs.force(action);
}

#[allow(clippy::too_many_arguments)]
fn tick_inner(
    st: &mut JMob,
    jaegers: &Jaegers,
    kaiju: &Mobs,
    kinds: &Kinds,
    host: &mut dyn ServerHost,
    stats: &'static JaegerStats,
    entity: EntityRef,
    key: Option<&AttachmentKey<JSync>>,
    ground: &dyn Fn(&dyn mod_api::Host, mod_api::LevelRef, f64, f64, f64) -> Option<f64>,
    pos: [f64; 3],
    inputs: &Inputs,
    bay: Option<mod_api::BlockKey>,
) -> bool {
    let id = entity.id();
    let v = jaeger::variant(stats.id);
    if st.gap > 0 {
        st.gap -= 1;
    }
    st.clock += 1;

    // Ainda preso? (o Kaiju pode ter soltado, morrido ou sido interrompido.)
    if let Some(kid) = st.seized_by {
        st.grip = server::holding(kaiju, kid, entity.id());
        if !server::held_by(kaiju, kid, entity.id()) {
            st.seized_by = None;
        }
    }
    if st.bracing {
        st.brace_ticks += 1;
    }
    for t in [&mut st.counter_ticks, &mut st.parry_flash, &mut st.warn_left, &mut st.step_cd, &mut st.alarm_cd] {
        if *t > 0 {
            *t -= 1;
        }
    }
    let emp = st.emp_ticks > 0;
    if emp {
        st.emp_ticks -= 1;
    }
    // `quillsTick`: o pisao (slam) sacode os espinhos; senao, 0,6 de dano por espinho a cada segundo.
    if st.quills > 0 && st.dead_ticks < 0 {
        if st.cs.action == jaeger::SLAM {
            st.quills = 0;
            let at = [pos[0], pos[1] + stats.height as f64 * 0.6, pos[2]];
            fx::show(host, entity, &[format!("particle minecraft:crit {:.2} {:.2} {:.2} 4 0.6 4 0.6 40 force", at[0], at[1], at[2])]);
            fx::play_vanilla(host, entity, "minecraft:entity.zombie.attack_iron_door", [pos[0], pos[1] + 30.0, pos[2]], 6.0, 0.7);
        } else if st.clock % 20 == 0 {
            st.health = (st.health - 0.6 * st.quills as f32).max(1.0);
        }
    }
    for c in [&mut st.cd_weapon, &mut st.cd_special, &mut st.cd_slam, &mut st.cd_horn] {
        if *c > 0 {
            *c -= 1;
        }
    }

    // ---- morte ---------------------------------------------------------------------------
    if st.health <= 0.0 && st.dead_ticks < 0 {
        st.dead_ticks = 0;
        st.cs.action = 0;
        st.cs.seq += 1;
        {
            // Pane no reator: apaga, explode e solta faiscas.
            let mid = [pos[0], pos[1] + stats.height as f64 * 0.5, pos[2]];
            fx::play(host, entity, fx::ev::JAEGER_POWER_DOWN, pos, 8.0, 0.8);
            fx::play(host, entity, fx::ev::EXPLOSION, mid, 10.0, 0.8);
            fx::show(host, entity, &fx::sparks_cmds(mid, stats.model_scale * 1.5));
        }
        entity.eject_passengers(host);
        if let (Some(p), Some(level)) = (st.pilot, entity.level(&*host)) {
            if let Some(pe) = host.entity(p) {
                crate::dismount::place(host, level, pos, st.yaw, stats.width, stats.height, pe);
            }
            if let Some(pl) = find_player(host, level, p) {
                let _ = pl.send_payload(host, &mod_api::PayloadId(pilot::CHANNEL.into()), mod_api::PayloadBytes(vec![0]));
            }
            inputs.lock().unwrap().remove(&p);
        }
        st.pilot = None;
    }
    if st.dead_ticks >= 0 {
        st.dead_ticks += 1;
        // `kneesDown`: no 28 do relogio da morte (que anda 1/pace), os joelhos batem no chao.
        let pace = config::get().pace;
        if ((st.dead_ticks - 1) as f32 / pace) < 28.0 && (st.dead_ticks as f32 / pace) >= 28.0 {
            knees_down(st, jaegers, host, entity, pos);
        }
        if st.dead_ticks % 28 == 0 && st.dead_ticks < DEATH_TICKS - 20 {
            let mid = [pos[0], pos[1] + stats.height as f64 * 0.4, pos[2]];
            fx::show(host, entity, &fx::sparks_cmds(mid, stats.model_scale));
            fx::play(host, entity, fx::ev::JAEGER_IMPACT, mid, 4.0, 0.6);
        }
        publish(st, host, id, key, true, false, false);
        if st.dead_ticks >= DEATH_TICKS {
            // `detonate`: o nucleo volta com 15% do casco e as melhorias, mais 2 a 4 placas.
            let data = crate::cores::jaeger_data(&*host, entity, stats.health * 0.15, st.ups);
            let plates = 2 + (st.clock.rem_euclid(3)) as i32;
            for line in [
                format!("summon minecraft:item ~ ~1.5 ~ {{Invulnerable:1b,PickupDelay:10,Motion:[0.25,0.7,0.0],Item:{{id:\"rim:{}_core\",count:1,components:{{\"minecraft:custom_data\":{{JaegerData:{data}}}}}}}}}", stats.id),
                format!("summon minecraft:item ~ ~1.5 ~ {{Invulnerable:1b,PickupDelay:10,Motion:[-0.25,0.7,0.1],Item:{{id:\"rim:hull_plating\",count:{plates}}}}}"),
            ] {
                entity.run_command(host, &line, PermissionLevel::Gamemasters, true);
            }
            entity.discard(host);
            return true;
        }
        return false;
    }

    // ---- montagem ------------------------------------------------------------------------
    if !st.spawned {
        st.spawned = true;
        st.energy = stats.max_energy;
        start(st, jaeger::ASSEMBLE);
    }
    let assembling = st.cs.action == jaeger::ASSEMBLE;
    tick_assembly(st, jaegers, host, entity, stats, pos, assembling);

    // ---- piloto --------------------------------------------------------------------------
    let level = entity.level(&*host);
    if let Some(p) = st.pilot {
        let still = host
            .entity(p)
            .and_then(|pe| pe.vehicle(&*host))
            .is_some_and(|ve| ve.id() == id);
        if !still {
            st.pilot = None;
            st.bracing = false;
            // `getDismountLocationForPassenger`: no pe do Jaeger, no chao (nao no alto da caixa).
            if let (Some(l), Some(pe)) = (level, host.entity(p)) {
                if pe.vehicle(&*host).is_none() && pe.is_alive(&*host).unwrap_or(false) && pe.level(&*host).is_some_and(|pl| pl.dimension().id(&*host) == l.dimension().id(&*host))
                    // Um /tp para longe tambem desmonta: esse fica onde foi parar.
                    && pe.position(&*host).is_some_and(|q| (q[0] - pos[0]).hypot(q[2] - pos[2]) < stats.width as f64 + 8.0 && (q[1] - pos[1]).abs() < stats.height as f64 + 8.0)
                {
                    crate::dismount::place(host, l, pos, st.yaw, stats.width, stats.height, pe);
                }
            }
            if let Some(pl) = level.and_then(|l| find_player(host, l, p)) {
                let _ = pl.send_payload(host, &mod_api::PayloadId(pilot::CHANNEL.into()), mod_api::PayloadBytes(vec![0]));
            }
            inputs.lock().unwrap().remove(&p);
        }
    }
    let powered = st.pilot.is_some() && !assembling && !emp;
    if powered != st.was_powered {
        st.was_powered = powered;
        if powered && st.cs.action == 0 {
            // Ligou (ou o EMP passou): religa os sistemas.
            start(st, jaeger::POWER_UP);
        }
    }

    let mut want_yaw = st.yaw;
    let mut pitch = 0.0f32;
    let mut raw_pitch = 0.0f32;
    let (mut fwd, mut strafe, mut sprint) = (0i8, 0i8, false);
    let mut events: Vec<u8> = Vec::new();
    if let Some(p) = st.pilot {
        if let Some(pe) = host.entity(p) {
            if let Some(rot) = pe.rotation(&*host) {
                want_yaw = rot[0];
                raw_pitch = rot[1];
                pitch = rot[1].clamp(-45.0, 45.0);
            }
        }
        if let Some(inp) = inputs.lock().unwrap().get_mut(&p) {
            fwd = inp.fwd;
            strafe = inp.strafe;
            sprint = inp.flags & pilot::FLAG_SPRINT != 0;
            events = std::mem::take(&mut inp.events);
        }
    }
    if !st.have_yaw {
        st.yaw = entity.rotation(&*host).map_or(0.0, |r| r[0]);
        st.have_yaw = true;
    }
    if st.pilot.is_none() {
        fwd = 0;
        strafe = 0;
        sprint = false;
    }

    // ---- energia, recargas ---------------------------------------------------------------
    for c in st.cds.iter_mut() {
        if *c > 0 {
            *c -= 1;
        }
    }
    st.since_punch += 1;
    if st.weapon_ready > 0 {
        st.weapon_ready -= 1;
        if st.weapon_ready == 0 && st.shots_left > 0 {
            st.shots_left = 0;
            st.cds[2] = weapon_cooldown(v);
        }
    }
    let mut regen = energy_regen(stats);
    if st.bracing {
        regen = -0.3;
    } else if st.cs.action != 0 {
        regen *= 0.35;
    }
    if sprint && fwd > 0 && st.pilot.is_some() {
        regen -= 0.25;
    }
    if st.pilot.is_none() {
        regen = regen.max(0.0);
    }
    if emp {
        // EMP: energia zerada ate o pulso passar.
        regen = 0.0;
        st.energy = 0.0;
        st.bracing = false;
    }
    st.energy = (st.energy + regen).clamp(0.0, stats.max_energy);
    if st.burn_sound {
        st.burn_sound = false;
        fx::play(host, entity, fx::ev::JAEGER_THRUSTER, pos, 5.0, 0.7);
    }
    tick_afterburner(st, host, entity, stats, pos, st.pilot.is_some(), emp || !powered, assembling);
    // Alarme de dano critico no cockpit (so o piloto ouve).
    // Alarme do casco abaixo de 25%, a cada 60 ticks, so para o piloto (0,7 de volume).
    if st.clock % 60 == 0 && st.health > 0.0 && st.health < stats.health * 0.25 {
        if let Some(pe) = st.pilot.and_then(|p| host.entity(p)) {
            fx::play_private(host, pe, fx::ev::JAEGER_ALARM, 0.7 * 0.5, 1.0);
        }
    }
    if st.bracing && st.energy <= 0.5 {
        st.bracing = false;
    }

    // ---- comandos -------------------------------------------------------------------------
    if st.pilot.is_some() && powered && !assembling {
        for ev in events {
            // Preso nas garras: soco luta para se soltar; lamina (Sting-Blades, Chain Sword) corta.
            if let Some(kid) = st.seized_by {
                if ev == pilot::PUNCH {
                    match server::struggle(kaiju, kid, id, st.clock) {
                        server::Struggle::Free => {
                            st.seized_by = None;
                            st.grip = None;
                            st.say(crate::weapons::say::TORN_FREE);
                            st.add_shake(0.8);
                            let mid = [pos[0], pos[1] + stats.height as f64 * 0.7, pos[2]];
                            fx::play(host, entity, fx::ev::JAEGER_IMPACT, mid, 9.0, 0.7);
                            fx::show(host, entity, &fx::sparks_cmds(mid, 2.0));
                        }
                        server::Struggle::Pulling(..) => {
                            st.add_shake(0.12);
                            let mid = [pos[0], pos[1] + stats.height as f64 * 0.7, pos[2]];
                            fx::play(host, entity, fx::ev::JAEGER_SERVO, mid, 5.0, 0.5 + st.grip.map_or(0, |g| g.count) as f32 * 0.04);
                            fx::show(host, entity, &fx::sparks_cmds(mid, 0.6));
                        }
                        server::Struggle::NotHeld => st.seized_by = None,
                        server::Struggle::Locked => {}
                    }
                    continue;
                }
                if matches!(ev, pilot::SPECIAL | pilot::SPECIAL_ALT) {
                    let which = if ev == pilot::SPECIAL_ALT { jaeger::SPECIAL_ALT } else { jaeger::SPECIAL };
                    let blade = (ev == pilot::SPECIAL || v.alt.is_some()) && matches!(jaeger::special_for(v, which), Special::StingBlades | Special::ChainSword | Special::Thundercloud | Special::ElbowRocket);
                    if blade && st.cs.action == 0 && server::cut_free(kaiju, kid, id) {
                        st.seized_by = None;
                        st.grip = None;
                        st.say(crate::weapons::say::CUT_FREE);
                    }
                }
            }
            handle_input(st, v, stats, ev, want_yaw);
        }
        if let Some((ev, left)) = st.cs.buffered {
            if left <= 1 {
                st.cs.buffered = None;
            } else {
                st.cs.buffered = Some((ev, left - 1));
                if can_act(st, v, ev != pilot::SLAM) {
                    st.cs.buffered = None;
                    handle_input(st, v, stats, ev, want_yaw);
                }
            }
        }
    }

    if st.brace_sound {
        st.brace_sound = false;
        fx::play(host, entity, fx::ev::JAEGER_SERVO, [pos[0], pos[1] + stats.height as f64 * 0.5, pos[2]], 2.0, 0.6);
    }
    let act = Act { kaiju, jaegers, kinds, stats, entity, pos, yaw: st.yaw, pitch: raw_pitch, pilot: st.pilot.and_then(|p| host.entity(p)) };
    // Som e fumaca do preparo: tocam uma vez, quando a acao comeca.
    if let Some(a) = st.cs.take_started() {
        let begin = match a {
            jaeger::WEAPON => crate::weapons::begin_weapon(v.weapon),
            jaeger::SPECIAL | jaeger::SPECIAL_ALT => crate::weapons::begin_special(jaeger::special_for(v, a)),
            _ => Vec::new(),
        };
        if begin.is_empty() {
            start_fx(host, entity, st, v, stats, pos, a);
        }
        for ev in begin {
            exec(st, host, &act, ev);
        }
    }

    // ---- acao em curso -------------------------------------------------------------------
    // Giro: igual ao original (rooted 1,2; defesa 2,0; normal 4,5 / pace, 5,3 e 3,2 conforme o Mark).
    let base_turn = match stats.id {
        "crimson_typhoon" | "striker_eureka" => 5.3,
        "cherno_alpha" => 3.2,
        _ => 4.5,
    } * (1.0 + 0.08 * crate::upgrades::level(crate::upgrades::SERVOS));
    if st.cs.action != 0 {
        let (duration, impact) = jaeger::action_timing(v, st.cs.action, st.cs.refire);
        let (_, _, rooted) = jaeger::base_timing(st.cs.action);
        let turn = if rooted {
            1.2
        } else if st.bracing {
            2.0
        } else {
            base_turn * config::get().turn_scale / config::get().pace
        };
        if st.pilot.is_some() && st.cs.action != jaeger::ASSEMBLE {
            st.yaw = approach_degrees(st.yaw, want_yaw, turn);
        }
        // O relogio da acao anda 1/PACE por tick: as acoes duram PACE vezes mais, com peso.
        if clock_step(st) {
            let t = st.cs.ticks;
            let act = Act { yaw: st.yaw, ..act };
            match st.cs.action {
                // Armas e especiais: o roteiro tick a tick do original (`weapons.rs`).
                jaeger::WEAPON => {
                    for ev in crate::weapons::weapon_events(v.weapon, t, impact, duration) {
                        exec(st, host, &act, ev);
                    }
                    st.cs.hit_done |= t >= impact;
                }
                jaeger::SPECIAL | jaeger::SPECIAL_ALT => {
                    let sp = jaeger::special_for(v, st.cs.action);
                    for ev in crate::weapons::special_events(sp, t, impact, duration) {
                        exec(st, host, &act, ev);
                    }
                    st.cs.hit_done |= t >= impact;
                }
                jaeger::PUNCH_LEFT | jaeger::PUNCH_RIGHT | jaeger::UPPERCUT | jaeger::SLAM => {
                    if t == impact.max(1) && !st.cs.hit_done {
                        st.cs.hit_done = true;
                        strike(st, host, &act);
                    }
                }
                _ => {}
            }
            if st.cs.ticks >= duration {
                st.cs.action = 0;
                st.cs.seq += 1;
            }
        }
    } else if st.pilot.is_some() && powered {
        let turn = if st.bracing { 2.0 } else { base_turn * config::get().turn_scale / config::get().pace };
        st.yaw = approach_degrees(st.yaw, want_yaw, turn);
    }

    // ---- movimento -----------------------------------------------------------------------
    let rooted_now = st.cs.action != 0 && jaeger::base_timing(st.cs.action).2;
    let mut mult = 1.0f64;
    if st.cs.action == jaeger::ASSEMBLE || !powered {
        mult = 0.0;
    } else if rooted_now {
        mult = 0.08;
    } else if st.cs.action != 0 && st.cs.action != jaeger::DASH {
        mult = 0.55;
    }
    if st.bracing {
        mult *= 0.3;
    }
    // Preso nas garras de um Kaiju: nao anda.
    if st.seized_by.is_some() {
        mult = 0.0;
        st.momentum = 0.0;
    }
    // Momento (igual ao original): cresce andando para frente, cai ao parar ou virar.
    let driving = fwd > 0 && !rooted_now && !st.bracing && powered && st.energy > 1.0;
    let cap = if sprint { 1.0 } else { 0.45 };
    if driving {
        let rate = if sprint { 0.009 } else { 0.006 };
        st.momentum = if st.momentum < cap { (st.momentum + rate).min(cap) } else { (st.momentum - 0.02).max(cap) };
    } else {
        st.momentum = (st.momentum - if fwd < 0 { 0.08 } else { 0.035 }).max(0.0);
    }
    let yaw_delta = angle_diff(st.yaw, st.last_yaw);
    if yaw_delta > 2.5 {
        st.momentum *= 1.0 - ((yaw_delta - 2.5) * 0.012).min(0.06);
    }
    st.last_yaw = st.yaw;
    // Acelerador (throttle): sobe devagar (0,055 / pace) e solta mais rapido (0,08 / pace).
    let want_f = if fwd < 0 { fwd as f32 * 0.45 } else { fwd as f32 };
    let want_s = strafe as f32 * 0.45;
    let cfg = config::get();
    let approach = |cur: f32, want: f32| -> f32 {
        let step = (if want.abs() > cur.abs() && want * cur >= 0.0 { cfg.throttle_up } else { cfg.throttle_down }) / cfg.pace;
        if (want - cur).abs() <= step { want } else { cur + step * (want - cur).signum() }
    };
    st.throttle = approach(st.throttle, want_f);
    st.strafe_thr = approach(st.strafe_thr, want_s);
    let sprinting = sprint && !st.bracing && st.energy > 1.0;
    let boost = momentum_boost(stats.id);
    // Velocidade: a do original (speed x pace x 0,8 x 2,2) vezes `movement.speed_scale`.
    let attr = stats.speed as f64 * cfg.pace as f64 * cfg.speed_scale;
    let mut base = attr * 0.8 * 2.2;
    if sprinting {
        base *= cfg.sprint_multiplier;
    }
    base *= 1.0 + st.momentum as f64 * cfg.momentum_scale * boost;
    // `pushAfterburner`: queimando, +ate 30% de velocidade; olhando para cima (pitch < -30) ou sem
    // mover, sobe; no ar, empurra para onde o piloto manda.
    let mut lifted = false;
    if st.burning && fuel_of(st, stats) > 0.0 && powered {
        st.burn_ticks += 1;
        let b = afterburn_boost(st.burn_ticks);
        base *= 1.0 + b as f64;
        let pace = cfg.pace as f64;
        // O original so levanta olhando mais de 30 graus para cima ou sem direcao; com
        // `afterburner_always_lift` (padrao) o pos-combustor sempre vence a gravidade.
        let lift = afterburner_lifts(cfg.afterburner_always_lift, raw_pitch, fwd, strafe);
        lifted = lift;
        if lift {
            let rise = (0.12 + 0.096 * (b as f64 / 0.3)) * pace;
            st.body.fall = st.body.fall.min(-rise);
        }
        if st.body.fall != 0.0 {
            let r = (st.yaw as f64).to_radians();
            let (fx_, fz_) = (-r.sin(), r.cos());
            let (rx_, rz_) = (-r.cos(), -r.sin());
            let (zza, xxa) = (fwd as f64, strafe as f64);
            let d = [fx_ * zza - rx_ * xxa, fz_ * zza - rz_ * xxa];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if l > 0.1 {
                let k = 0.035 * (1.0 + b as f64) * pace / l;
                st.body.vel[0] += d[0] * k;
                st.body.vel[1] += d[1] * k;
            }
        }
    } else {
        st.burn_ticks = 0;
    }
    let top = top_speed(stats, &cfg);
    let r = (st.yaw as f64).to_radians();
    let (fx, fz) = (-r.sin(), r.cos());
    let (lx, lz) = (r.cos(), r.sin());
    let tf = st.throttle as f64 * mult * base;
    let ts = st.strafe_thr as f64 * mult * base;
    let mut dx = fx * tf + lx * ts;
    let mut dz = fz * tf + lz * ts;
    if st.dodge_ticks > 0 && st.seized_by.is_none() {
        st.dodge_ticks -= 1;
        // Esquiva: impulso direto no corpo (depois ele desacelera pela inercia).
        st.body.vel = st.dodge_dir;
        dx = st.dodge_dir[0];
        dz = st.dodge_dir[1];
    }
    // Arremessado pelo Kaiju ao soltar.
    if st.knock_ticks > 0 {
        st.knock_ticks -= 1;
        st.body.vel = st.knock;
        dx = st.knock[0];
        dz = st.knock[1];
        st.knock = [st.knock[0] * st.knock_decay, st.knock[1] * st.knock_decay];
    }
    if st.push != [0.0, 0.0] {
        dx += st.push[0];
        dz += st.push[1];
        st.push = [0.0, 0.0];
    }
    // Carregado (`carriedAt`): vai onde o Kaiju segura, sem velocidade nem queda.
    if let Some(kid) = st.carried_by {
        match server::carry_point(kaiju, kid, id) {
            Some(_) => {}
            None => {
                st.carried_by = None;
                st.dropped_from = Some(pos[1]);
                st.body.vel = [st.body.vel[0] * 0.3, st.body.vel[1] * 0.3];
            }
        }
    }
    if st.dropped_from.is_some_and(f64::is_nan) {
        st.dropped_from = Some(pos[1]);
    }
    let carried_at = st.carried_by.and_then(|kid| server::carry_point(kaiju, kid, id));
    let was_air = st.body.fall != 0.0;
    let next = match level {
        _ if carried_at.is_some() => {
            st.body.vel = [0.0, 0.0];
            st.body.fall = 0.0;
            carried_at.unwrap_or(pos)
        }
        Some(level) => {
            let half = stats.width as f64 * 0.5;
            let n = phys::step(&mut st.body, &*host, level, ground, pos, [dx, dz], half, cfg.step_height);
            st.body.clock = st.body.clock.wrapping_add(1);
            if cfg.plow_blocks && st.body.vel != [0.0, 0.0] && st.body.clock % 4 == 0 && st.pilot.is_some() {
                phys::plow(host, level, n, st.body.vel, half, cfg.plow_height, cfg.plow_limit);
            }
            if st.body.vel == [0.0, 0.0] && (dx != 0.0 || dz != 0.0) {
                st.momentum = 0.0;
            }
            n
        }
        None => pos,
    };

    // Colisao entre gigantes (`Jaeger3xEntity.keepOut` + o extra `collision.giants_solid`).
    let mut next = next;
    let alive_body = st.dead_ticks < 0 && st.spawned;
    if alive_body && carried_at.is_none() && st.seized_by.is_none() && level.is_some() {
        let half = stats.width as f64 * 0.5;
        let me_body = crate::collide::Body::new(crate::collide::Kind::Jaeger, pos, st.yaw, half, stats.height as f64, false);
        let (boxes, push) = crate::collide::jaeger_obstacles(id, &me_body, cfg.giants_solid);
        if !boxes.is_empty() {
            let mine = me_body.aabb();
            let delta = [next[0] - pos[0], next[2] - pos[2]];
            let out = crate::collide::keep_out(&mine, pos, delta, &boxes);
            if out != delta {
                next = [pos[0] + out[0], next[1], pos[2] + out[1]];
                st.body.vel = crate::collide::keep_out(&mine, pos, st.body.vel, &boxes);
                if st.knock_ticks > 0 {
                    st.knock = crate::collide::keep_out(&mine, pos, st.knock, &boxes);
                }
            }
        }
        if push != [0.0, 0.0] {
            add_push(st, push);
        }
    }
    if alive_body {
        let half = stats.width as f64 * 0.5;
        crate::collide::update(id, crate::collide::Body::new(crate::collide::Kind::Jaeger, next, st.yaw, half, stats.height as f64, false));
    } else {
        crate::collide::forget(id);
    }

    // `landFromDrop`: tocou o chao depois de ser solto; de 21 blocos para cima, dano no casco.
    if let Some(from) = st.dropped_from {
        if st.carried_by.is_none() && st.body.fall <= 0.0 && next[1] >= pos[1] - 1e-6 {
            st.dropped_from = None;
            let fell = from - next[1];
            if fell >= 21.0 {
                let world = crate::hits::World { kaiju, jaegers, kinds };
                land_from_drop(st, &world, host, entity, stats, next, fell);
            }
        }
    }

    // `fallDistance` + `causeFallDamage`: caiu mais de max(7, degrau + 2) x size e tocou o chao
    // (depois do pos-combustor, de um penhasco...): a aterrissagem (`landing`).
    if st.carried_by.is_some() || st.dropped_from.is_some() || lifted {
        st.fall_dist = 0.0;
    } else if next[1] < pos[1] {
        st.fall_dist += pos[1] - next[1];
    }
    if st.body.fall == 0.0 && st.carried_by.is_none() {
        let fell = std::mem::take(&mut st.fall_dist);
        let slam_above = 7.0f64.max(config::get().step_height + 2.0);
        if was_air && fell / 3.0 > slam_above && powered && level.is_some() {
            let act = Act { kaiju, jaegers, kinds, stats, entity, pos: next, yaw: st.yaw, pitch: raw_pitch, pilot: st.pilot.and_then(|p| host.entity(p)) };
            landing(st, &act, host, next, fell as f32);
        }
    }

    // ---- passada gigante (`detectFootsteps` / `footDown` / `onFootfall`) --------------------------
    if let Some(level) = level {
        let grounded = st.carried_by.is_none() && st.body.fall == 0.0;
        let feet = st.feet.get_or_insert_with(|| crate::jgiant::JFeet::new(stats.id));
        let impact = if st.cs.action != 0 { jaeger::action_timing(v, st.cs.action, st.cs.refire).1 } else { 0 };
        let now = crate::jgiant::JNow {
            pos: next,
            yaw: st.yaw,
            grounded,
            health: st.health,
            action: st.cs.action,
            t: st.cs.ticks as f32,
            impact,
            variant: v,
            bracing: st.bracing,
            dead: false,
            assembling,
        };
        let mut downs: Vec<([f64; 3], f32)> = Vec::new();
        let mut machine = Vec::new();
        {
            let mut w = crate::giant_server::Ground::new(&*host, level);
            feet.footsteps(&now, &mut w, &mut machine, &mut |_, at, strength| downs.push((at, strength)));
        }
        let rig = [next[0], next[1] + 26.0, next[2]];
        for m in machine {
            match m {
                crate::jgiant::Machine::Vanilla(sound, vol, pitch) => fx::play_vanilla(host, entity, sound, rig, vol, pitch),
                crate::jgiant::Machine::Servo(vol, pitch) => fx::play(host, entity, fx::ev::JAEGER_SERVO, rig, vol, pitch),
                crate::jgiant::Machine::Say(text) => {
                    if let Some(pe) = st.pilot.and_then(|p| host.entity(p)) {
                        let line = format!("title @s actionbar {{\"text\":\"{text}\"}}");
                        pe.run_command(host, &line, PermissionLevel::Gamemasters, true);
                    }
                }
            }
        }
        let speed = ((next[0] - pos[0]).powi(2) + (next[2] - pos[2]).powi(2)).sqrt() as f32;
        let world = crate::hits::World { kaiju, jaegers, kinds };
        for (at, strength) in downs {
            boot_down(st, &world, host, level, entity, at, speed, strength);
        }
        // Flags da passada: 1 no chao, 4 corpo de Kaiju ao alcance (`bodyInReach`); altura no ar.
        let mut flags = if grounded { 1 } else { 0 };
        let me = stats.width as f64;
        if crate::hits::gather(host, &world, level, &[id], next, 110.0 + me).iter().any(|t| {
            t.is_kaiju() && (((t.pos[0] - next[0]).powi(2) + (t.pos[2] - next[2]).powi(2)).sqrt() - (me + t.w) * 0.5).max(0.0) < 36.0
        }) {
            flags |= 4;
        }
        let clearance = if grounded { 0 } else { ground(&*host, level, next[0], next[1], next[2]).map_or(0, |g| ((next[1] - g).max(0.0) * 10.0) as i32) };
        if let Some(feet) = st.feet.as_mut() {
            feet.publish(host, id, flags, clearance);
        }
    }

    // ---- arpao puxando: linha e servos (`reelTick`) -----------------------------------------------
    if let Some((tid, left)) = st.reel {
        let alive = host.entity(tid).and_then(|e| e.position(&*host));
        match alive {
            Some(tp) if left > 0 && st.dead_ticks < 0 => {
                st.reel = Some((tid, left - 1));
                if st.clock % 2 == 0 {
                    let from = place_at(Place::Model(-10.5, -43.0, -12.0), stats, next, st.yaw);
                    fx::show(host, entity, &fx::harpoon_line_cmds(from, [tp[0], tp[1] + 8.0, tp[2]]));
                }
                if left % 10 == 0 {
                    let rig = [next[0], next[1] + 26.0, next[2]];
                    fx::play_vanilla(host, entity, "minecraft:block.piston.contract", rig, 6.0, 0.5);
                    fx::play(host, entity, fx::ev::JAEGER_SERVO, rig, 5.0, 0.6);
                }
            }
            _ => st.reel = None,
        }
    }

    // ---- avarias: fumaca, faiscas, toco do braco (`wounds`, `stump`, `damagedAmbience`) ----------
    let hull = st.health / stats.health;
    let cfg_now = config::get();
    {
        let (_, impact_now) = if st.cs.action != 0 { jaeger::action_timing(v, st.cs.action, st.cs.refire) } else { (0, 0) };
        let a = crate::jfx::Ambient {
            stats,
            v,
            pos: next,
            yaw: st.yaw,
            pitch: raw_pitch,
            tick: st.clock as u32,
            id,
            hull,
            powered,
            emp,
            assembling,
            dead: st.dead_ticks >= 0,
            armless: st.armless,
            burning: st.burning,
            fuel: fuel_of(st, stats) / max_fuel(stats),
            climbing: st.body.fall < -0.03 * cfg_now.pace as f64,
            action: st.cs.action,
            t: st.cs.ticks as f32,
            impact: impact_now,
            dodge_way: crate::jgiant::java_way(st.dodge_way),
        };
        let cmds = crate::jfx::ambient(&a);
        if !cmds.is_empty() {
            fx::show(host, entity, &cmds);
        }
        // `Shockwave.tick`: a frente da onda anda 1,5 x pace por tick ate o raio maximo (12 x 2).
        if let Some((c, r, max, speed)) = st.wave {
            let r = (r + speed).min(max);
            let seed = st.clock as u64 * 31 + 7;
            fx::show(host, entity, &crate::cfx::make(seed, |f| f.giant_ring(c, r as f32, "dirt")));
            st.wave = if r >= max { None } else { Some((c, r, max, speed)) };
        }
    }
    if hull < cfg_now.critical_hull && st.clock % 50 == 25 && st.dead_ticks < 0 {
        // Pane eletrica: faiscas e chiado de fogo apagando.
        let (f, r) = axes(st.yaw);
        let j = ((st.clock / 50) % 5) as f64 - 2.0;
        let at = [next[0] + r[0] * j * 2.0 + f[0], next[1] + stats.height as f64 * (0.3 + 0.1 * (j + 2.0)), next[2] + r[1] * j * 2.0 + f[1]];
        fx::show(host, entity, &fx::sparks_cmds(at, 1.4));
        fx::play(host, entity, fx::ev::BLUE_HISS, at, 3.0, 0.6);
    }
    st.last_hull_alarm = hull < cfg_now.critical_hull;
    // Braco reconstruido com o casco 100% (`rebuildArm`).
    if st.armless && st.health >= stats.health && st.dead_ticks < 0 {
        st.armless = false;
        st.say(crate::weapons::say::ARM_BACK);
        let at = place_at(Place::Model(15.0, -34.0, 0.0), stats, next, st.yaw);
        fx::show(host, entity, &fx::sparks_cmds(at, 1.6));
        fx::play(host, entity, fx::ev::JAEGER_ASSEMBLE, at, 6.0, 0.8);
    }
    // ---- painel: estado para o HUD do piloto ----------------------------------------------
    if let Some(p) = st.pilot {
        st.hud -= 1;
        if st.hud <= 0 {
            st.hud = 3;
            let frac = |c: i32, max: i32| -> u8 { if max <= 0 { 0 } else { ((c.max(0) as f32 / max as f32).min(1.0) * 255.0) as u8 } };
            let sp = v.special;
            let sp_cd = special_cooldown(sp);
            let data = crate::hud::HudData {
                variant: jaeger::variant_index(stats.id) as u8,
                emp,
                bracing: st.bracing,
                assembling,
                powered,
                combo: if st.since_punch <= 40 { (st.combo_step as u8).min(3) } else { 0 },
                cds: [
                    0,
                    frac(st.cds[1], jaeger::slam_cooldown()),
                    frac(st.cds[2], weapon_cooldown(v)),
                    frac(st.cds[3], sp_cd),
                    frac(st.cds[4], jaeger::dash_cooldown()),
                    frac(st.cds[5], jaeger::horn_cooldown()),
                ],
                health: st.health.max(0.0),
                energy: st.energy,
                speed: ((next[0] - pos[0]).powi(2) + (next[2] - pos[2]).powi(2)).sqrt() as f32,
                top: top as f32,
                momentum: st.momentum,
                yaw: st.yaw,
                shake: (st.shake * 255.0).round() as u8,
                shake_seq: st.shake_seq,
                warn: if emp { 0 } else { st.warn_left.clamp(0, 255) as u8 },
                counter: st.counter_ticks.clamp(0, 255) as u8,
                parry: st.parry_open() || st.parry_flash > 0,
                warn_len: st.cue_len.clamp(1, 255) as u8,
                behind: !faces(st.yaw, pos, st.cue_from),
                parried: st.parry_flash.clamp(0, 255) as u8,
                armor_up: st.ups[crate::upgrades::ARMOR],
                reactor_up: st.ups[crate::upgrades::REACTOR],
                msg: st.msg,
                msg_seq: st.msg_seq,
                grip_need: st.grip.map_or(0, |g| g.need.clamp(0, 255) as u8),
                grip_count: st.grip.map_or(0, |g| g.count.clamp(0, 255) as u8),
                grip_left: st.grip.map_or(0, |g| g.left.clamp(0, 255) as u8),
                grip_arm: st.grip.is_some_and(|g| g.at_stake),
                armless: st.armless,
                fuel: ((fuel_of(st, stats) / max_fuel(stats)).clamp(0.0, 1.0) * 255.0).round() as u8,
                burning: st.burning,
            };
            st.shake_fresh = false;
            if let Some(level) = level {
                if let Some(pl) = find_player(host, level, p) {
                    let _ = pl.send_payload(host, &mod_api::PayloadId(crate::hud::CHANNEL.into()), mod_api::PayloadBytes(crate::hud::encode(&data)));
                }
            }
        }
    }

    let rotation = Some([st.yaw, pitch]);
    entity.teleport_to(host, next, rotation);
    publish(st, host, id, key, false, powered, assembling);
    false
}

/// Como cada golpe pesa no impacto: congelamento (hitstop), empurrao no Kaiju (blocos por tick no
/// inicio, divididos pela raiz do tamanho do Kaiju) e tremor de tela (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub stop: i32,
    pub push: f64,
    pub shake: f32,
}

pub fn impact_for(action: i32, v: &jaeger::Variant) -> Impact {
    let c = config::get();
    let (light, heavy) = (c.hitstop_light, c.hitstop_heavy);
    let (stop, push, shake) = match action {
        jaeger::PUNCH_LEFT | jaeger::PUNCH_RIGHT => (light, 1.4, 0.35),
        jaeger::UPPERCUT => (heavy, 2.0, 0.6),
        jaeger::SLAM => (heavy, 3.0, 1.0),
        jaeger::WEAPON => (light, 1.0, 0.3),
        jaeger::SPECIAL | jaeger::SPECIAL_ALT => match jaeger::special_for(v, action) {
            Special::ElbowRocket => (heavy, 2.0, 0.7),
            Special::TeslaFist => (heavy, 1.4, 0.55),
            Special::DrillFist => (heavy, 1.6, 0.6),
            Special::IonCannon => (heavy, 1.2, 0.5),
            Special::StingBlades => (light, 1.0, 0.4),
            Special::ChainSword => (light, 1.2, 0.4),
            Special::Thundercloud => (light, 1.0, 0.5),
        },
        _ => (0, 0.0, 0.0),
    };
    Impact { stop, push, shake }
}

/// Som do preparo (wind-up): evento, volume e tom. `None` = sem som.
pub fn start_sound(action: i32, v: &jaeger::Variant) -> Option<(&'static str, f32, f32)> {
    use fx::ev::*;
    Some(match action {
        jaeger::PUNCH_LEFT | jaeger::PUNCH_RIGHT => (JAEGER_SERVO, 3.0, 1.0),
        jaeger::UPPERCUT => (JAEGER_SERVO, 3.0, 0.8),
        jaeger::SLAM => (JAEGER_SERVO, 4.0, 0.65),
        jaeger::WEAPON => match v.weapon {
            Weapon::PlasmaCannon => (JAEGER_PLASMA_CHARGE, 4.0, 1.0),
            Weapon::ArcCannon => (JAEGER_PLASMA_CHARGE, 4.0, 1.25),
            Weapon::Incinerator => (JAEGER_FLAME, 4.0, 1.0),
            Weapon::MissileSalvo | Weapon::PlasmaRepeater | Weapon::Harpoon => (JAEGER_SERVO, 3.0, 1.2),
        },
        jaeger::SPECIAL | jaeger::SPECIAL_ALT => match jaeger::special_for(v, action) {
            Special::ElbowRocket => (JAEGER_ROCKET, 5.0, 1.0),
            Special::StingBlades => (JAEGER_BLADE, 4.0, 1.0),
            Special::ChainSword => (JAEGER_BLADE, 4.0, 0.8),
            Special::TeslaFist | Special::Thundercloud => (JAEGER_TESLA, 4.0, 1.0),
            Special::DrillFist => (JAEGER_SERVO, 4.0, 0.6),
            Special::IonCannon => (JAEGER_PLASMA_CHARGE, 4.0, 0.8),
        },
        jaeger::DASH => (JAEGER_THRUSTER, 5.0, 1.0),
        jaeger::HORN => (JAEGER_HORN, 8.0, 1.0),
        jaeger::POWER_UP => (JAEGER_POWER_UP, 4.0, 1.0),
        jaeger::ASSEMBLE => (JAEGER_ASSEMBLE, 6.0, 1.0),
        jaeger::STAGGER => (JAEGER_HURT, 4.0, 0.8),
        _ => return None,
    })
}

/// `JaegerEntity.tickAssembly`: a cada 6 ticks o som `JAEGER_ASSEMBLE` (2,5, tom 0,7 a 1,1);
/// faiscas subindo com a altura montada (`altura x min(1, (t + 10) / 100)`), criticos e fumaca a
/// cada 4 ticks; no fim, `JAEGER_POWER_UP` (5, 0,8), nuvem no alto e tremor 0,6 ate 40.
fn tick_assembly(st: &mut JMob, jaegers: &Jaegers, host: &mut dyn ServerHost, entity: EntityRef, stats: &JaegerStats, pos: [f64; 3], assembling: bool) {
    let w = stats.width as f64;
    if assembling {
        let t = st.cs.ticks;
        let seed = (st.clock as u64) << 16 ^ entity.id() as u64 ^ 0xA55E;
        let mut r = fx::Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut cmds = Vec::new();
        if t % 6 == 0 {
            fx::play(host, entity, fx::ev::JAEGER_ASSEMBLE, [pos[0], pos[1] + stats.height as f64 * 0.5, pos[2]], 2.5, 0.7 + r.f() as f32 * 0.4);
        }
        let h = stats.height as f64 * (1.0f64).min((t + 10) as f64 / 100.0);
        for _ in 0..3 {
            let p = [pos[0] + w * (2.0 * r.f() - 1.0) * 0.6, pos[1] + r.f() * h, pos[2] + w * (2.0 * r.f() - 1.0) * 0.6];
            cmds.push(fx::particle("minecraft:electric_spark", p, [0.2, 0.2, 0.2], 0.25, 3));
        }
        if t % 4 == 0 {
            let p = [pos[0] + w * (2.0 * r.f() - 1.0) * 0.5, pos[1] + r.f() * h, pos[2] + w * (2.0 * r.f() - 1.0) * 0.5];
            cmds.push(fx::particle("minecraft:crit", p, [0.3, 0.3, 0.3], 0.4, 6));
            let p = [pos[0] + w * (2.0 * r.f() - 1.0) * 0.5, pos[1] + h, pos[2] + w * (2.0 * r.f() - 1.0) * 0.5];
            cmds.push(fx::particle("minecraft:smoke", p, [0.4, 0.1, 0.4], 0.02, 3));
        }
        if fx::enabled() {
            fx::show(host, entity, &cmds);
        }
    } else if st.was_assembling {
        fx::play(host, entity, fx::ev::JAEGER_POWER_UP, [pos[0], pos[1] + stats.height as f64 * 0.5, pos[2]], 5.0, 0.8);
        let top = [pos[0], pos[1] + stats.height as f64 * 0.6, pos[2]];
        if fx::enabled() {
            fx::show(host, entity, &[fx::particle("minecraft:cloud", top, [w * 0.5, w * 0.5, w * 0.5], 0.1, 40)]);
        }
        shake_around(jaegers, host, pos, 0.6, 40.0);
    }
    st.was_assembling = assembling;
}

/// Montando (`isAssembling`): ainda nao nasceu ou a acao `ASSEMBLE` nao acabou. Ninguem entra.
pub fn is_assembling(jaegers: &Jaegers, id: u32) -> bool {
    jaegers.lock().unwrap().get(&id).is_none_or(|st| !st.spawned || st.cs.action == jaeger::ASSEMBLE)
}

/// Som e fumaca do inicio de cada acao (o "preparo" que o jogador ouve antes do golpe).
fn start_fx(host: &mut dyn ServerHost, entity: EntityRef, st: &mut JMob, v: &'static jaeger::Variant, stats: &'static JaegerStats, pos: [f64; 3], action: i32) {
    let mid = [pos[0], pos[1] + stats.height as f64 * 0.5, pos[2]];
    if let Some((ev, vol, pitch)) = start_sound(action, v) {
        fx::play(host, entity, ev, mid, vol, pitch);
    }
}


// ---- execucao das armas e golpes -------------------------------------------------------------

use crate::hits::{self, Target, Who, World};
use crate::weapons::{self as wp, Ev, Look, Place, ShotKind};

/// Quem esta agindo: o Jaeger, onde esta e para onde mira.
#[derive(Clone, Copy)]
pub(crate) struct Act<'a> {
    pub kaiju: &'a Mobs,
    pub jaegers: &'a Jaegers,
    pub kinds: &'a Kinds,
    pub stats: &'static JaegerStats,
    pub entity: EntityRef,
    pub pos: [f64; 3],
    pub yaw: f32,
    /// Pitch do piloto (graus).
    pub pitch: f32,
    /// O piloto (a mira sai dos olhos dele).
    pub pilot: Option<EntityRef>,
}

impl Act<'_> {
    fn world(&self) -> World<'_> {
        World { kaiju: self.kaiju, jaegers: self.jaegers, kinds: self.kinds }
    }
    fn exclude(&self) -> Vec<u32> {
        let mut v = vec![self.entity.id()];
        if let Some(p) = self.pilot {
            v.push(p.id());
        }
        v
    }
}

/// Frente e direita no plano (yaw do Minecraft: 0 = sul, +z).
fn axes(yaw: f32) -> ([f64; 2], [f64; 2]) {
    let r = (yaw as f64).to_radians();
    ([-r.sin(), r.cos()], [-r.cos(), -r.sin()])
}

/// Ponto do mundo de um lugar no corpo do Jaeger. `pitch` do piloto so mexe no punho
/// (`punchPoint`: olhar para baixo abaixa o golpe).
pub(crate) fn place_at(p: Place, stats: &JaegerStats, pos: [f64; 3], yaw: f32) -> [f64; 3] {
    place_pitched(p, stats, pos, yaw, 0.0)
}

pub(crate) fn place_pitched(p: Place, stats: &JaegerStats, pos: [f64; 3], yaw: f32, pitch: f32) -> [f64; 3] {
    let (f, r) = axes(yaw);
    let (w, h) = (stats.width as f64, stats.height as f64);
    let at = |ahead: f64, right: f64, up: f64| [pos[0] + f[0] * ahead + r[0] * right, pos[1] + up, pos[2] + f[1] * ahead + r[1] * right];
    match p {
        Place::Fist(extra) => {
            let reach = w * 0.5 + 3.2 * wp::S + crate::giant::REACH_EXTRA;
            let height = h * 0.58 - (pitch.clamp(-40.0, 60.0) as f64) / 60.0 * h * 0.42;
            at(reach + extra, 0.0, height)
        }
        Place::Chest => at(0.0, 0.0, h * 0.7),
        Place::Center => at(0.0, 0.0, h * 0.5),
        Place::Ground(extra) => at(w * 0.5 + extra, 0.0, 0.5),
        Place::Model(x, y, z) => {
            // `RimMath.modelToWorld`: 16 px = 1 bloco x escala do modelo, pes em y = 24 px.
            let k = stats.model_scale as f64 / 16.0;
            at(-z * k, -x * k, (24.0 - y) * k)
        }
    }
}

fn add(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-6 { [0.0, 0.0, 1.0] } else { [v[0] / l, v[1] / l, v[2] / l] }
}

/// Direcao do olhar (yaw/pitch do Minecraft).
pub(crate) fn look_dir(yaw: f32, pitch: f32) -> [f64; 3] {
    let (y, p) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
    [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
}

/// `aimPoint(range)`: raio dos olhos do piloto ate `range` blocos; para no primeiro bloco solido e
/// depois no primeiro corpo (caixas crescidas 0,5) antes dele. Sem piloto, reto a frente.
pub(crate) fn aim_point(host: &mut dyn ServerHost, a: &Act, range: f64) -> [f64; 3] {
    let (f, _) = axes(a.yaw);
    let fallback = [a.pos[0] + f[0] * range, a.pos[1] + a.stats.height as f64 * 0.6, a.pos[2] + f[1] * range];
    let (Some(pilot), Some(level)) = (a.pilot, a.entity.level(&*host)) else { return fallback };
    let Some(pilot_eye) = pilot.eye_position(&*host) else { return fallback };
    let rot = pilot.rotation(&*host).unwrap_or([a.yaw, a.pitch]);
    // Em 3a pessoa o raio sai da camera (centro da tela, onde fica a mira) e nao dos olhos do
    // piloto: a camera de ombro gira para dentro e os dois raios so se cruzam a uns 60 blocos.
    // O alcance continua contado a partir do piloto.
    let cam = if config::get().aim_from_camera { crate::pilot::camera_ray(pilot.id()) } else { None };
    let (eye, dir, range) = match cam {
        Some((cam, yaw, pitch)) if hits::dist2(cam, pilot_eye) < 160.0 * 160.0 => (cam, look_dir(yaw, pitch), range + hits::dist2(cam, pilot_eye).sqrt()),
        _ => (pilot_eye, look_dir(rot[0], rot[1]), range),
    };
    let end = add(eye, dir, range);
    let mut best = end;
    if let Ok(mod_api::ClipOutcome::Hit(h)) = level.clip(&*host, eye, end, mod_api::ClipBlock::Collider, mod_api::ClipFluid::None, mod_api::CollisionContext::Entity(pilot)) {
        if !h.miss {
            best = h.location;
        }
    }
    let mid = [(eye[0] + best[0]) * 0.5, (eye[1] + best[1]) * 0.5, (eye[2] + best[2]) * 0.5];
    let reach = hits::dist2(eye, best).sqrt() * 0.5 + 4.0;
    let mut best_d = hits::dist2(eye, best);
    for t in hits::gather(host, &a.world(), level, &a.exclude(), mid, reach) {
        if let Some(c) = t.clip(eye, best, 0.5) {
            let d = hits::dist2(eye, c);
            if d < best_d {
                best_d = d;
                best = c;
            }
        }
    }
    best
}

/// Tudo que pode apanhar perto de `center` (menos o Jaeger e o piloto).
fn hit_targets(host: &mut dyn ServerHost, a: &Act, center: [f64; 3], range: f64) -> Vec<Target> {
    let Some(level) = a.entity.level(&*host) else { return vec![] };
    hits::gather(host, &a.world(), level, &a.exclude(), center, range)
}

/// Como um golpe entra num alvo (`CombatUtil.strike` + `addStagger`/`knockOffBalance`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct HitSpec {
    pub dmg: f32,
    pub dtype: &'static str,
    /// Empurrao e subida (`knock * pace`, `up * pace`).
    pub knock: f64,
    pub up: f64,
    pub from: [f64; 3],
    pub stagger: f32,
    pub balance: i32,
    /// Fogo em ticks (`setOnFire`).
    pub burn: i32,
    pub slow: i32,
    pub stop: i32,
    pub crit: bool,
    /// E um soco (a guarda do Kaiju segura 80%).
    pub punch: bool,
    /// Centro do golpe (para achar onde pegou no corpo) e se e de lamina.
    pub at: Option<[f64; 3]>,
    pub blade: bool,
}

impl Default for HitSpec {
    fn default() -> Self {
        HitSpec { dmg: 0.0, dtype: "rim:jaeger_melee", knock: 0.0, up: 0.0, from: [0.0; 3], stagger: 0.0, balance: 0, burn: 0, slow: 0, stop: 0, crit: false, punch: false, at: None, blade: false }
    }
}

/// Multiplicador de dano das armas (`damageMultiplier`): config x peso do golpe gigante.
fn damage_mult() -> f32 {
    config::get().jaeger_damage_scale * (1.0 + 0.12 * crate::upgrades::level(crate::upgrades::WEAPONS)) * crate::giant::BLOW_SCALE
}

/// Dano de soco (`meleeDamage`): soco do Jaeger x config x peso do golpe gigante.
fn melee(stats: &JaegerStats) -> f32 {
    stats.punch * config::get().jaeger_damage_scale * (1.0 + 0.12 * crate::upgrades::level(crate::upgrades::FISTS)) * crate::giant::BLOW_SCALE
}

/// Aplica o golpe num alvo. Devolve (acertou, o Kaiju cambaleou agora).
pub(crate) fn hit_one(host: &mut dyn ServerHost, a: &Act, t: &Target, h: &HitSpec) -> (bool, bool) {
    let pace = config::get().pace as f64;
    match t.who {
        Who::Kaiju(ks) => {
            let resist = crate::giant::kaiju_giant(ks.id).knockback_resistance as f64;
            let k = h.knock * pace * (1.0 - resist * 0.85);
            let (dx, dz) = (t.pos[0] - h.from[0], t.pos[2] - h.from[2]);
            let l = (dx * dx + dz * dz).sqrt();
            let push = if l < 1e-2 { [0.0, 0.0] } else { [dx / l * k, dz / l * k] };
            // `struckAt`: a linha do peito do Jaeger ate o golpe, cortando as caixas do corpo.
            let chest = [a.pos[0], a.pos[1] + a.stats.height as f64 * 0.75, a.pos[2]];
            let aim = h.at.unwrap_or_else(|| t.center());
            let d = [aim[0] - chest[0], aim[1] - chest[1], aim[2] - chest[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let past = if l < 1e-3 { aim } else { [aim[0] + d[0] / l * 40.0, aim[1] + d[1] / l * 40.0, aim[2] + d[2] / l * 40.0] };
            let at = t.clip(chest, past, 0.0).unwrap_or_else(|| t.nearest_point(aim));
            let hit = server::JaegerHit {
                dmg: h.dmg,
                push,
                stop: h.stop,
                crit: h.crit,
                stagger: h.stagger,
                balance: h.balance,
                burn: h.burn,
                slow: h.slow,
                punch: h.punch,
                at: Some(at),
                by: Some(a.entity.id()),
                blade: h.blade,
            };
            let id = t.id();
            let r = {
                let mut mobs = a.kaiju.lock().unwrap();
                let ms = mobs.entry(id).or_insert_with(|| server::MobState::new(server::max_health(ks), id));
                server::receive_jaeger_hit(ms, ks, &hit)
            };
            (r.landed, r.staggered)
        }
        Who::Jaeger(_) => {
            // Jaeger contra Jaeger: 25% do dano (`jaegerVersusJaegerDamage`).
            let inc = Incoming { dmg: h.dmg * config::get().jaeger_vs_jaeger, kind: HitKind::Melee, from: h.from, kaiju: 0 };
            let out = hit_jaeger(a.jaegers, host, t.ent, &inc);
            (matches!(out, Outcome::Hit | Outcome::Blocked), false)
        }
        _ => {
            let causing = a.pilot.or(Some(a.entity));
            let ok = t.ent.hurt(host, h.dtype, h.dmg, Some(a.entity), causing).unwrap_or(false);
            if ok && h.knock > 0.0 {
                let (dx, dz) = (t.pos[0] - h.from[0], t.pos[2] - h.from[2]);
                let l = (dx * dx + dz * dz).sqrt().max(1e-4);
                if let Some(lv) = host.living(t.ent) { let _ = lv.knockback(host, h.knock * pace, [-dx / l, -dz / l]); }
            }
            if ok && h.burn > 0 {
                t.ent.run_command(host, &format!("data merge entity @s {{Fire:{}s}}", h.burn.min(600)), PermissionLevel::Gamemasters, true);
            }
            if ok && h.slow > 0 {
                t.ent.run_command(host, &format!("effect give @s minecraft:slowness {} 3 true", (h.slow / 20).max(1)), PermissionLevel::Gamemasters, true);
            }
            (ok, false)
        }
    }
}

/// Golpe em esfera (`targetsInSphere` + `strike`): devolve os alvos acertados.
fn blow(st: &mut JMob, host: &mut dyn ServerHost, a: &Act, center: [f64; 3], radius: f64, mut h: HitSpec, bleed: f32) -> Vec<Target> {
    let mut landed = Vec::new();
    h.at = Some(center);
    h.blade = swinging_blade(st, a.stats);
    for t in hit_targets(host, a, center, radius) {
        if !t.in_sphere(center, radius) {
            continue;
        }
        let (ok, stag) = hit_one(host, a, &t, &h);
        if ok {
            if stag {
                st.say(wp::say::STAGGERED);
            }
            if bleed > 0.0 && t.is_kaiju() {
                fx::show(host, a.entity, &crate::cfx::blue(t.nearest_point(center), bleed.max(1.0), fx::Blue::Hit));
            }
            landed.push(t);
        }
    }
    landed
}

/// Hitstop: o golpe pesa (servidor e cliente congelam a animacao pelo mesmo tempo).
fn hitstop(st: &mut JMob, stop: i32) {
    if stop > 0 {
        st.cs.freeze(stop);
        st.stop_seq += 1;
        st.stop_ticks = stop;
    }
}

/// O Kaiju mais perto de `around` ate `radius`, senao o mais perto em 96 blocos (`nearestThreat`).
fn nearest_threat(host: &mut dyn ServerHost, a: &Act, around: [f64; 3], radius: f64) -> Option<u32> {
    let pick = |ts: Vec<Target>, c: [f64; 3]| ts.into_iter().filter(|t| t.is_kaiju()).min_by(|x, y| hits::dist2(x.pos, c).total_cmp(&hits::dist2(y.pos, c))).map(|t| t.id());
    let near = hit_targets(host, a, around, radius).into_iter().filter(|t| hits::dist2(t.pos, around) <= radius * radius + t.w * t.w).collect::<Vec<_>>();
    pick(near, around).or_else(|| pick(hit_targets(host, a, a.pos, 96.0), around))
}

/// Raio maximo da onda do pisao (`12 x waveScale 2`).
const SLAM_WAVE: f64 = 24.0;

/// O chao abaixo de `p` (ate `below` blocos), para os efeitos que levantam terra.
fn ground_near(host: &mut dyn ServerHost, ent: EntityRef, p: [f64; 3], below: f64) -> Option<(f64, &'static str)> {
    let level = ent.level(&*host)?;
    crate::giant_strike::surface(&*host, level, p[0], p[2], p[1] + 1.0).filter(|y| p[1] - y <= below).map(|y| (y, "dirt"))
}

fn fx_seed(st: &JMob, p: [f64; 3]) -> u64 {
    (st.clock as u64).wrapping_mul(0x9E37_79B9) ^ ((p[0] * 7.0) as i64 as u64) ^ (((p[2] * 13.0) as i64 as u64) << 20)
}

/// `DestructionManager.destroySphere(..., j)` com o Jaeger gigante (`GiantBody`) como fonte.
fn wreck(host: &mut dyn ServerHost, ent: EntityRef, at: [f64; 3], radius: f64, power: u8, terrain: bool, debris: f32) {
    if let Some(level) = ent.level(&*host) {
        crate::destruction::destroy_sphere(host, level, at, radius, power, terrain, debris, Some(ent), true);
    }
}

/// `DestructionManager.flingDebris`.
fn fling(host: &mut dyn ServerHost, ent: EntityRef, at: [f64; 3], count: i32, speed: f64) {
    if let Some(level) = ent.level(&*host) {
        crate::destruction::fling_debris(host, level, at, count, speed);
    }
}

/// `heavyBlow` (terreno): cratera `raio x 0,85` (forca 3, com terreno, 0,45) e, se bateu em algo
/// solido (`hitsSolid`), 5 escombros.
fn heavy_wreck(host: &mut dyn ServerHost, ent: EntityRef, hit: [f64; 3], radius: f64) {
    let struck = ground_near(host, ent, hit, radius).is_some();
    wreck(host, ent, hit, radius * 0.85, 3, true, 0.45);
    if struck {
        fling(host, ent, hit, 5, 0.7);
    }
}

/// Desenha um efeito do `ClientFx`.
fn cfx(st: &JMob, host: &mut dyn ServerHost, ent: EntityRef, p: [f64; 3], f: impl FnOnce(&mut crate::cfx::Fx)) {
    let cmds = crate::cfx::make(fx_seed(st, p), f);
    fx::show(host, ent, &cmds);
}

/// `GiantEffects.blow` (o `onBlow` do Jaeger gigante): o estrondo do golpe. Golpe sem corpo no ar
/// aberto nao faz nada.
fn blow_fx(st: &mut JMob, host: &mut dyn ServerHost, ent: EntityRef, at: [f64; 3], dir: [f64; 3], metal: bool, force: f32) {
    if force <= 0.0 {
        return;
    }
    let ground = ground_near(host, ent, at, 48.0);
    if !metal && ground.map_or(true, |(y, _)| at[1] - y > 6.0) {
        return;
    }
    cfx(st, host, ent, at, |f| f.giant_blow(at, 3.0 * force, dir, metal, ground));
    fx::play(host, ent, fx::ev::EXPLOSION, at, 10.0 * force, 0.55);
    st.add_shake(wp::shake01(1.4 * force) * 0.5);
}

/// `CombatUtil.impactBurst`.
fn impact_fx(st: &JMob, host: &mut dyn ServerHost, ent: EntityRef, at: [f64; 3], size: f32, metal: bool, dir: [f64; 3]) {
    cfx(st, host, ent, at, |f| f.impact(at, size, dir, metal));
}

/// `GiantEffects.lance` (o `onShot` do Jaeger gigante): clarao na boca e explosoes de plasma no
/// chao ao longo do feixe, a cada 5 blocos (a partir de 8), onde ele passa rente (< 7).
fn lance(st: &JMob, host: &mut dyn ServerHost, ent: EntityRef, muzzle: [f64; 3], end: [f64; 3]) {
    let span = [end[0] - muzzle[0], end[1] - muzzle[1], end[2] - muzzle[2]];
    let len = (span[0] * span[0] + span[1] * span[1] + span[2] * span[2]).sqrt();
    let mut grounds = Vec::new();
    if len >= 1.0 {
        let mut d = 8.0;
        while d < len {
            let p = [muzzle[0] + span[0] / len * d, muzzle[1] + span[1] / len * d, muzzle[2] + span[2] / len * d];
            if let Some((y, b)) = ground_near(host, ent, p, 7.0) {
                grounds.push(([p[0], y + 1.0, p[2]], (y, b)));
            }
            d += 5.0;
        }
    }
    cfx(st, host, ent, muzzle, |f| {
        f.giant_shot(muzzle, 3.0, span, None);
        for (p, g) in grounds {
            f.plasma(p, 2.0, Some(g));
        }
    });
}

/// Executa um evento do roteiro de uma arma ou especial.
pub(crate) fn exec(st: &mut JMob, host: &mut dyn ServerHost, a: &Act, ev: Ev) {
    let cfg = config::get();
    let stats = a.stats;
    let at = |p: Place| place_pitched(p, stats, a.pos, a.yaw, a.pitch);
    let s = stats.model_scale / 3.29 / 3.0;
    match ev {
        Ev::Say(m) => st.say(m),
        Ev::Shake(v) => st.add_shake(wp::shake01(v)),
        Ev::Sound { ev, at: p, vol, pitch } => fx::play(host, a.entity, ev, at(p), vol, pitch),
        Ev::Fx { look, at: p, scale } => {
            let pt = at(p);
            let sc = scale * s;
            // Tamanho do `Fx.send` do original (`k x size`, size 3).
            let js = scale * s as f32 * 3.0;
            let (f2, _) = axes(a.yaw);
            let fwd = [f2[0], 0.0, f2[1]];
            let seed = fx_seed(st, pt);
            let cmds = match look {
                Look::Sparks => fx::sparks_cmds(pt, sc * 1.6),
                Look::Thrust(jet) => {
                    let dir = match jet {
                        wp::Jet::Down => [-fwd[0] * 0.5, -1.0, -fwd[2] * 0.5],
                        wp::Jet::Back => [-fwd[0], 0.2, -fwd[2]],
                        wp::Jet::Aim => {
                            let aim = aim_point(host, a, 40.0 * wp::S);
                            [aim[0] - pt[0], aim[1] - pt[1], aim[2] - pt[2]]
                        }
                    };
                    crate::cfx::make(seed, |f| f.thrust(pt, norm(dir), js, false))
                }
                Look::SonicBoom => crate::cfx::make(seed, |f| f.boom(pt, fwd, js)),
                Look::Smoke => vec![fx::particle("minecraft:large_smoke", pt, [1.5, 1.5, 1.5], 0.05, 10)],
                Look::Blast => {
                    let g = ground_near(host, a.entity, pt, 4.0);
                    crate::cfx::make(seed, |f| f.blast(pt, js, g))
                }
                Look::GiantShot { aim, reach } => {
                    let to = aim_point(host, a, aim as f64 * wp::S);
                    let dir = norm([to[0] - pt[0], to[1] - pt[1], to[2] - pt[2]]);
                    let span = [dir[0] * reach as f64 * wp::S, dir[1] * reach as f64 * wp::S, dir[2] * reach as f64 * wp::S];
                    let g = ground_near(host, a.entity, pt, 16.0 * js as f64);
                    crate::cfx::make(seed, |f| f.giant_shot(pt, js, span, g))
                }
                Look::BoomRing => {
                    let rad = stats.width as f64 * 0.5 + 5.5 * wp::S;
                    crate::cfx::make(seed, |f| {
                        for i in 0..8 {
                            let (o, _) = axes(a.yaw + i as f32 * 45.0);
                            let out = [o[0], 0.0, o[1]];
                            f.boom([pt[0] + out[0] * rad * 0.8, pt[1], pt[2] + out[2] * rad * 0.8], out, js);
                        }
                    })
                }
                Look::Particles { kind, count, spread, speed } => vec![fx::particle(kind, pt, [spread as f64; 3], speed as f64, count)],
                Look::Arcs => {
                    // Tesla carregando: 2 `ARC` do punho ate `punho + gauss x 3 x size`.
                    let mut r = fx::Rng(seed);
                    let k = 3.0 * wp::S;
                    let ends = [r.near(pt, k), r.near(pt, k)];
                    crate::cfx::make(seed, |f| {
                        for e in ends {
                            f.arc(pt, e, scale);
                        }
                    })
                }
                Look::ShoulderArc => {
                    let (r, l) = (at(Place::Model(-14.0, -42.5, -12.0)), at(Place::Model(14.0, -42.5, -12.0)));
                    crate::cfx::make(seed, |f| f.arc(r, l, scale))
                }
                Look::Lightning => fx::lightning_cmds([pt[0], a.pos[1], pt[2]], stats.height as f64 * 0.8),
                Look::BladeRing => {
                    // 24 pontos na borda (`SWEEP_ATTACK` + 3 faiscas) e 4 `impactBurst(0,8 x size)`.
                    let rad = stats.width as f64 * 0.5 + 5.5 * wp::S;
                    let mut r = fx::Rng(seed);
                    let mut v = Vec::new();
                    for i in 0..24 {
                        let ang = i as f64 * std::f64::consts::PI / 12.0 + st.clock as f64 * 0.4;
                        let p = [pt[0] + ang.cos() * rad * 0.85, pt[1] + (r.f() - 0.5) * 8.0 * wp::S, pt[2] + ang.sin() * rad * 0.85];
                        v.push(fx::particle("minecraft:sweep_attack", p, [0.0; 3], 0.0, 1));
                        v.push(fx::particle("minecraft:electric_spark", p, [0.5; 3], 0.3, 3));
                    }
                    let angs: Vec<f64> = (0..4).map(|_| r.f() * std::f64::consts::TAU).collect();
                    v.extend(crate::cfx::make(seed, |f| {
                        for ang in angs {
                            let at = [pt[0] + ang.cos() * rad * 0.7, pt[1], pt[2] + ang.sin() * rad * 0.7];
                            f.impact(at, 0.8 * wp::S as f32, [-ang.sin(), 0.0, ang.cos()], true);
                        }
                    }));
                    v
                }
                Look::CrossCut => {
                    // O X do corte: 9 pontos em cada diagonal, 4 faiscas em cada.
                    let (_, r) = axes(a.yaw);
                    let mut v = Vec::new();
                    for k in -4..=4 {
                        let d = k as f64 * 0.9 * wp::S;
                        for up in [d, -d] {
                            v.push(fx::particle("minecraft:electric_spark", [pt[0] + r[0] * d, pt[1] + up, pt[2] + r[1] * d], [0.3; 3], 0.3, 4));
                        }
                    }
                    v
                }
            };
            fx::show(host, a.entity, &cmds);
        }
        Ev::Blow(b) => {
            let center = at(b.at);
            let dmg = if b.melee { melee(stats) * b.dmg } else { b.dmg * damage_mult() };
            let stop = if b.heavy { cfg.hitstop_heavy } else { 0 };
            let h = HitSpec { dmg, knock: b.knock, up: 0.1, from: a.pos, stagger: b.stagger, balance: b.balance, stop, ..Default::default() };
            let struck = !b.heavy && b.force <= 0.0 && ground_near(host, a.entity, center, 3.0).is_some();
            let hit = !blow(st, host, a, center, b.radius, h, b.bleed).is_empty();
            let (f, _) = axes(a.yaw);
            let fwd = [f[0], 0.0, f[1]];
            if b.heavy {
                // `heavyBlow` usa o raio do original (sem o `x size` do alcance do port).
                heavy_wreck(host, a.entity, center, b.radius / wp::S);
            } else if b.force <= 0.0 {
                // Broca (`drill`): `destroySphere(ponta, 3, 3, terreno, 0,35)`; sem acertar e batendo
                // em algo solido, 3 escombros.
                wreck(host, a.entity, center, 3.0, 3, true, 0.35);
                if !hit && struck {
                    fling(host, a.entity, center, 3, 0.6);
                }
            }
            if b.heavy {
                // `heavyBlow`: impacto, estrondo sonico atras do punho, sons, tremor e `onBlow(1,7)`.
                impact_fx(st, host, a.entity, center, b.fx * wp::S as f32, true, fwd);
                let behind = [center[0] - fwd[0] * 2.0 * wp::S, center[1], center[2] - fwd[2] * 2.0 * wp::S];
                cfx(st, host, a.entity, behind, |f| f.boom(behind, fwd, 2.5 * wp::S as f32));
                fx::play(host, a.entity, fx::ev::JAEGER_IMPACT, center, 8.0, 0.6);
                fx::play(host, a.entity, fx::ev::EXPLOSION, center, 6.0, 0.8);
                st.add_shake(wp::shake01(if hit { 2.2 } else { 0.8 }));
                blow_fx(st, host, a.entity, center, fwd, hit, b.force);
            } else {
                // Sting-Blades: so quando acerta (`impactBurst(0,9 x size)` + `onBlow(0,8)`);
                // broca: sempre, para tras (`impactBurst((1,0 | 0,6) x size, -frente)`).
                let drill = b.force <= 0.0;
                let size = if hit { b.fx } else { b.fx_miss };
                if size > 0.0 {
                    let d = if drill { [-fwd[0], 0.0, -fwd[2]] } else { fwd };
                    impact_fx(st, host, a.entity, center, size * wp::S as f32, true, d);
                }
                if hit {
                    fx::play(host, a.entity, fx::ev::JAEGER_IMPACT, center, 6.0, 1.0);
                    blow_fx(st, host, a.entity, center, fwd, true, b.force);
                }
            }
            if hit {
                hitstop(st, stop);
            }
        }
        Ev::Cone(c) => {
            // `targetsInArc` com meio-angulo 70 a partir do corpo.
            let origin = [a.pos[0], a.pos[1] + stats.height as f64 * 0.55, a.pos[2]];
            let reach = stats.width as f64 * 0.5 + c.reach;
            let h = HitSpec { dmg: melee(stats) * c.dmg, knock: c.knock, up: 0.2, from: origin, stagger: c.stagger, stop: cfg.hitstop_heavy, ..Default::default() };
            let mut landed = false;
            for t in hit_targets(host, a, origin, reach) {
                if !t.in_arc(origin, a.yaw, reach, c.half, a.pos[1] - 1.0, a.pos[1] + stats.height as f64 + 2.0) {
                    continue;
                }
                let (ok, stag) = hit_one(host, a, &t, &h);
                if ok {
                    landed = true;
                    if stag {
                        st.say(wp::say::STAGGERED);
                    }
                    if t.is_kaiju() {
                        fx::show(host, a.entity, &crate::cfx::blue(t.center(), c.bleed.max(1.0), fx::Blue::Crit));
                    }
                }
            }
            // `CHAIN_SWORD`: `destroySphere(frente a largura/2 + 4 x size, 4 x size, 3)` e, no gigante,
            // 5 esferas de 2,8 x size em leque (28 graus) a largura/2 + 7 x size.
            {
                let (f, _) = axes(a.yaw);
                let d = stats.width as f64 * 0.5 + 4.0 * wp::S;
                wreck(host, a.entity, [origin[0] + f[0] * d, origin[1], origin[2] + f[1] * d], 4.0 * wp::S, 3, false, 0.3);
                for i in -2..=2 {
                    let (g, _) = axes(a.yaw + i as f32 * 28.0);
                    let d = stats.width as f64 * 0.5 + 7.0 * wp::S;
                    wreck(host, a.entity, [origin[0] + g[0] * d, origin[1], origin[2] + g[1] * d], 2.8 * wp::S, 3, false, 0.2);
                }
            }
            // Sete cortes em leque a `largura/2 + 6 x size`; `impactBurst(0,8 x size)` de lado.
            let arc = stats.width as f64 * 0.5 + 6.0 * wp::S;
            for i in -3..=3 {
                let (f, r) = axes(a.yaw + i as f32 * 20.0);
                let p = [origin[0] + f[0] * arc, origin[1], origin[2] + f[1] * arc];
                fx::show(host, a.entity, &[fx::particle("minecraft:sweep_attack", p, [0.5, 0.5, 0.5], 0.0, 2)]);
                if landed || i % 2 == 0 {
                    impact_fx(st, host, a.entity, p, 0.8 * wp::S as f32, true, [r[0], 0.0, r[1]]);
                }
            }
            let (f, _) = axes(a.yaw);
            let fwd = [f[0], 0.0, f[1]];
            let at = [origin[0] + fwd[0] * arc, origin[1], origin[2] + fwd[2] * arc];
            blow_fx(st, host, a.entity, at, fwd, landed, if landed { 1.2 } else { 0.6 });
            fx::play(host, a.entity, if landed { fx::ev::JAEGER_IMPACT } else { fx::ev::JAEGER_SWING }, origin, 6.0, 0.8);
            if landed {
                hitstop(st, cfg.hitstop_heavy);
            }
        }
        Ev::Ring(rg) => {
            let center = match rg.ground_ahead {
                Some(g) => at(Place::Ground(g)),
                None => at(Place::Center),
            };
            let radius = (stats.width as f64 * 0.5 + rg.reach) * rg.grow;
            let dmg = if rg.melee { melee(stats) * rg.dmg } else { rg.dmg * damage_mult() };
            let h = HitSpec { dmg, knock: rg.knock, up: 0.05, from: center, stagger: rg.stagger, balance: rg.balance, ..Default::default() };
            let landed = blow(st, host, a, center, radius, h, rg.bleed);
            // Thundercloud, a cada corte: `destroySphere(centro, min(raio x 0,75, 10), 2, 0,15)`.
            if rg.grow == 1.0 && rg.ground_ahead.is_none() {
                wreck(host, a.entity, center, (radius * 0.75).min(10.0), 2, false, 0.15);
            }
            if !landed.is_empty() && rg.balance > 0 {
                hitstop(st, cfg.hitstop_heavy);
            }
        }
        Ev::Beam(bm) => {
            let from = at(bm.from);
            let aim = aim_point(host, a, bm.aim);
            let dir = norm([aim[0] - from[0], aim[1] - from[1], aim[2] - from[2]]);
            let to_aim = hits::dist2(from, aim).sqrt();
            // Comprimento: ate a mira (+ folga) ou fixo (lanca-chamas).
            let (len, reach) = match bm.fit {
                Some(extra) => (bm.length.min(to_aim + extra), bm.length.min(to_aim + extra)),
                None => (bm.length, bm.length),
            };
            let end = add(from, dir, len);
            if !bm.visual_only {
                let reach_end = add(from, dir, reach);
                let dtype = match bm.look {
                    wp::BeamLook::Flame => "rim:jaeger_flame",
                    _ => "rim:jaeger_plasma",
                };
                let h = HitSpec { dmg: bm.dmg * damage_mult(), dtype, from, stagger: bm.stagger, burn: bm.burn, ..Default::default() };
                let mid = [(from[0] + reach_end[0]) * 0.5, (from[1] + reach_end[1]) * 0.5, (from[2] + reach_end[2]) * 0.5];
                for t in hit_targets(host, a, mid, reach * 0.5 + bm.width) {
                    if !t.in_beam(from, reach_end, bm.width) {
                        continue;
                    }
                    let (ok, stag) = hit_one(host, a, &t, &h);
                    if ok {
                        if stag {
                            st.say(wp::say::STAGGERED);
                        }
                        if bm.bleed > 0.0 && t.is_kaiju() {
                            fx::show(host, a.entity, &crate::cfx::blue(t.nearest_point(from), bm.bleed.max(1.0), fx::Blue::Hit));
                        }
                    }
                }
            }
            let span = [end[0] - from[0], end[1] - from[1], end[2] - from[2]];
            let sz = wp::S as f32;
            match bm.look {
                wp::BeamLook::Flame => {
                    // `FLAME_JET(s x 1,4, dir x 22 x s)`.
                    let jet = [dir[0] * 22.0 * wp::S, dir[1] * 22.0 * wp::S, dir[2] * 22.0 * wp::S];
                    cfx(st, host, a.entity, from, |f| f.flame_jet(from, jet, 1.4 * sz));
                }
                wp::BeamLook::Plasma => {
                    // `plasmaBeam`: feixe 2,6 x size x raiz(blast); depois o rastro (2,2 - k x 0,4).
                    let rb = crate::giant::WEAPON_BLAST.sqrt();
                    let blast = crate::giant::WEAPON_BLAST;
                    let g = ground_near(host, a.entity, end, 3.0);
                    if bm.blast > 0.0 {
                        cfx(st, host, a.entity, from, |f| {
                            f.beam(from, span, 2.6 * sz * rb);
                            f.plasma(from, sz * rb, None);
                            f.plasma(end, 3.0 * sz * blast, g);
                            if blast > 1.0 {
                                f.blast(end, 1.2 * sz * blast, g);
                            }
                        });
                    } else {
                        cfx(st, host, a.entity, from, |f| f.beam(from, span, bm.width as f32 * rb));
                    }
                }
                wp::BeamLook::Ion => {
                    let g = ground_near(host, a.entity, end, 4.0);
                    cfx(st, host, a.entity, from, |f| {
                        f.beam(from, span, 2.4 * sz);
                        if bm.blast >= 3.0 {
                            let shot = [dir[0] * 10.0 * wp::S, dir[1] * 10.0 * wp::S, dir[2] * 10.0 * wp::S];
                            f.giant_shot(from, sz, shot, None);
                            f.plasma(end, 3.0 * sz, g);
                            f.blast(end, 1.2 * sz, g);
                        } else if bm.blast > 0.0 {
                            f.plasma(end, 1.4 * sz, g);
                        }
                    });
                }
            }
            if !bm.visual_only {
                match bm.look {
                    // `plasmaBeam`: `destroySphere(fim, 3,2 x size x raiz(blast), 3, terreno, 0,4)` e
                    // `flingDebris(fim, 5 x blast, 0,8 x raiz(blast))`.
                    wp::BeamLook::Plasma if bm.blast > 0.0 => {
                        let blast = crate::giant::WEAPON_BLAST as f64;
                        wreck(host, a.entity, end, 3.2 * wp::S * blast.sqrt(), 3, true, 0.4);
                        fling(host, a.entity, end, (5.0 * blast).round() as i32, 0.8 * blast.sqrt());
                    }
                    // Ion Cannon, no disparo: `destroySphere(fim, 4 x raiz(size), 3, terreno, 0,4)` + 10 escombros.
                    wp::BeamLook::Ion if bm.blast >= 3.0 => {
                        wreck(host, a.entity, end, 4.0 * wp::S.sqrt(), 3, true, 0.4);
                        fling(host, a.entity, end, 10, 0.9);
                    }
                    _ => {}
                }
            }
            if bm.lance {
                lance(st, host, a.entity, from, end);
            }
        }
        Ev::Shot(sp) => {
            let Some(level) = a.entity.level(&*host) else { return };
            let from = at(sp.from);
            let (f, r) = axes(a.yaw);
            let mut p = crate::projectile::Proj {
                kind: match sp.kind {
                    ShotKind::Bolt => crate::projectile::REPEATER,
                    ShotKind::Mortar => crate::projectile::SHELL,
                    ShotKind::Missile => crate::projectile::MISSILE,
                },
                scale: sp.scale,
                damage: sp.dmg * damage_mult(),
                splash: sp.splash * damage_mult(),
                radius: sp.radius,
                source: a.entity.id(),
                owner: a.pilot.map_or(0, |p| p.id()),
                ..Default::default()
            };
            match sp.kind {
                ShotKind::Missile => {
                    // Sai para cima e para o lado; busca o Kaiju mais perto da mira.
                    let aim = aim_point(host, a, 140.0 * wp::S);
                    p.target = nearest_threat(host, a, aim, 24.0 * wp::S).unwrap_or(0);
                    p.target_point = aim;
                    p.vel = [f[0] * 0.6 + r[0] * sp.side * 0.5, 0.9, f[1] * 0.6 + r[1] * sp.side * 0.5];
                }
                _ => {
                    // `fireBolt`: mira em `aimPoint(160)`.
                    let aim = aim_point(host, a, 160.0);
                    let dir = norm([aim[0] - from[0], aim[1] - from[1], aim[2] - from[2]]);
                    p.vel = [dir[0] * sp.speed, dir[1] * sp.speed, dir[2] * sp.speed];
                }
            }
            crate::projectile::spawn(host, level, from, p);
        }
        Ev::Harpoon { length, dmg } => {
            let origin = at(Place::Model(-10.5, -43.0, -12.0));
            let aim = aim_point(host, a, length);
            let dir = norm([aim[0] - origin[0], aim[1] - origin[1], aim[2] - origin[2]]);
            let len = length.min(hits::dist2(origin, aim).sqrt() + 3.0 * wp::S);
            let pool = hit_targets(host, a, add(origin, dir, len * 0.5), len * 0.5 + 2.0 * wp::S);
            let mut hooked: Option<(Target, [f64; 3])> = None;
            let mut d = 2.0;
            while d < len && hooked.is_none() {
                let p = add(origin, dir, d);
                if let Some(t) = pool.iter().find(|t| t.in_sphere(p, 1.8 * wp::S)) {
                    hooked = Some((t.clone(), p));
                }
                d += wp::S;
            }
            let end = hooked.as_ref().map_or(add(origin, dir, len), |h| h.1);
            fx::show(host, a.entity, &fx::harpoon_line_cmds(origin, end));
            let shot = [dir[0] * 6.0 * wp::S, dir[1] * 6.0 * wp::S, dir[2] * 6.0 * wp::S];
            let g = ground_near(host, a.entity, origin, 16.0 * 0.5 * wp::S);
            cfx(st, host, a.entity, origin, |f| f.giant_shot(origin, 0.5 * wp::S as f32, shot, g));
            match hooked {
                None => st.say(wp::say::HARPOON_MISSED),
                Some((t, p)) => {
                    let h = HitSpec { dmg: dmg * damage_mult(), dtype: "rim:jaeger_missile", from: origin, stagger: 20.0, ..Default::default() };
                    hit_one(host, a, &t, &h);
                    if t.is_kaiju() {
                        fx::show(host, a.entity, &crate::cfx::blue(p, 2.0, fx::Blue::Hit));
                    }
                    // `reel`: 60 ticks puxando (o Kaiju, e qualquer ser vivo, fica lento).
                    server::reel_in(a.kaiju, t.id(), a.entity.id(), 60);
                    impact_fx(st, host, a.entity, p, 1.2 * wp::S as f32, true, dir);
                    fx::play(host, a.entity, fx::ev::JAEGER_IMPACT, p, 9.0, 0.8);
                    st.reel = Some((t.id(), 60));
                    st.say(wp::say::HOOKED);
                }
            }
        }
        Ev::Scorch(p) => {
            // `incinerator`, a cada 6 ticks: onde o jato passa a 8, 14 e 20 x size e o chao esta a
            // menos de 10 x size, chao queimado (4), fogo (3,5, 3 tentativas) e a esfera macia (2,5).
            let origin = at(p);
            let aim = aim_point(host, a, 26.0 * wp::S);
            let dir = norm([aim[0] - origin[0], aim[1] - origin[1], aim[2] - origin[2]]);
            let Some(level) = a.entity.level(&*host) else { return };
            for d in [8.0, 14.0, 20.0] {
                let q = add(origin, dir, d * wp::S);
                let Some(top) = crate::giant_strike::surface(&*host, level, q[0], q[2], q[1] + 1.0) else { continue };
                if q[1] - top < 10.0 * wp::S {
                    let ground = [q[0], top, q[2]];
                    crate::destruction::scorch_ground(host, level, ground, 4.0);
                    crate::destruction::scatter_fire(host, level, ground, 3.5, 3);
                    crate::destruction::destroy_sphere(host, level, [ground[0], ground[1] + 1.0, ground[2]], 2.5, 1, false, 0.0, Some(a.entity), true);
                }
            }
        }
        Ev::Tesla { radius, stagger, balance } => {
            let fist = at(Place::Fist(0.0));
            let h = HitSpec { dmg: 0.0, from: fist, stagger, balance, ..Default::default() };
            for t in hit_targets(host, a, fist, radius) {
                if !t.in_sphere(fist, radius) {
                    continue;
                }
                let to = t.center();
                cfx(st, host, a.entity, to, |f| f.arc(fist, to, 2.2));
                fx::show(host, a.entity, &fx::lightning_cmds(t.pos, t.h.max(20.0)));
                if t.is_kaiju() {
                    let (_, stag) = hit_one(host, a, &t, &h);
                    if stag {
                        st.say(wp::say::STAGGERED);
                    }
                }
            }
            for i in 0..4 {
                let (f, _) = axes(a.yaw + i as f32 * 90.0 + 45.0);
                let p = [fist[0] + f[0] * 10.0 * wp::S, a.pos[1], fist[2] + f[1] * 10.0 * wp::S];
                fx::show(host, a.entity, &fx::lightning_cmds(p, stats.height as f64));
            }
        }
    }
}

/// Socos e pisao (`punchImpact` / `slamImpact` do original).
fn strike(st: &mut JMob, host: &mut dyn ServerHost, a: &Act) {
    let v = jaeger::variant(a.stats.id);
    let cfg = config::get();
    let imp = impact_for(st.cs.action, v);
    let stats = a.stats;
    match st.cs.action {
        jaeger::PUNCH_LEFT | jaeger::PUNCH_RIGHT | jaeger::UPPERCUT => {
            let up = st.cs.action == jaeger::UPPERCUT;
            let counter = st.counter_ticks > 0;
            // `meleeDamage x 1,5` (gancho x 1,65; contra-ataque x 1,8).
            let dmg = melee(stats) * 1.5 * if up { 1.65 } else { 1.0 } * if counter { cfg.crit_multiplier } else { 1.0 };
            let radius = if up { 3.6 } else { 3.2 } * wp::S + crate::giant::REACH_EXTRA * 0.35;
            let center = place_pitched(Place::Fist(0.0), stats, a.pos, a.yaw, a.pitch);
            let h = HitSpec {
                dmg,
                knock: if up { 1.1 } else { 1.5 },
                up: if up { 1.0 } else { 0.25 },
                from: a.pos,
                stagger: if up { 18.0 } else { 8.0 } * if counter { 2.0 } else { 1.0 },
                stop: imp.stop + counter as i32,
                crit: counter,
                punch: true,
                ..Default::default()
            };
            let landed = blow(st, host, a, center, radius, h, if up { 2.0 } else { 1.4 });
            let (f, _) = axes(a.yaw);
            let fwd = [f[0], 0.0, f[1]];
            let pace = crate::giant::PACE;
            // `hitsSolid` antes de quebrar; depois `destroySphere(punho, (2,8 | 2,4) x size, 3, terreno, 0,4)`.
            let solid = (if up { 2.6 } else { 2.2 }) * wp::S;
            let struck = ground_near(host, a.entity, center, solid).is_some();
            wreck(host, a.entity, center, (if up { 2.8 } else { 2.4 }) * wp::S, 3, true, 0.4);
            if landed.is_empty() {
                if struck {
                    fling(host, a.entity, center, 3, 0.5 * pace as f64);
                    impact_fx(st, host, a.entity, center, (if up { 1.8 } else { 1.3 }) * pace, false, fwd);
                    fx::play(host, a.entity, fx::ev::DEBRIS, center, 4.0, 0.7);
                    st.add_shake(wp::shake01(0.7));
                    blow_fx(st, host, a.entity, center, fwd, false, 0.8);
                } else {
                    fx::show(host, a.entity, &[fx::particle("minecraft:cloud", center, [0.6, 0.6, 0.6], 0.02, 4)]);
                    blow_fx(st, host, a.entity, center, fwd, false, 0.4);
                }
                return;
            }
            hitstop(st, h.stop);
            st.add_shake(wp::shake01(if up { 1.7 } else { 1.15 }));
            impact_fx(st, host, a.entity, center, (if up { 2.5 } else { 1.9 }) * if counter { 1.4 } else { 1.0 } * pace, true, fwd);
            if counter {
                fx::play(host, a.entity, fx::ev::JAEGER_PARRY, center, 4.0, 0.6);
                st.say(wp::say::COUNTER);
            }
            fx::play(host, a.entity, fx::ev::JAEGER_IMPACT, center, 6.0, if up { 0.6 } else { 0.7 + (st.clock % 3) as f32 * 0.04 });
            blow_fx(st, host, a.entity, center, fwd, true, if up { 1.3 } else { 1.0 });
        }
        jaeger::SLAM => {
            let (f, _) = axes(a.yaw);
            let out = stats.width as f64 * 0.5 + 2.2 * wp::S;
            let center = [a.pos[0] + f[0] * out, a.pos[1], a.pos[2] + f[1] * out];
            let fists = [center[0] + f[0] * wp::S, center[1] + 5.0 * wp::S, center[2] + f[1] * wp::S];
            // `heavyBlow(fists, 4,4, melee x 6, 1,2, 0, 60)`.
            let h = HitSpec { dmg: melee(stats) * 6.0, knock: 1.2, from: a.pos, stagger: 60.0, stop: imp.stop, ..Default::default() };
            let hit = !blow(st, host, a, fists, 4.4 * wp::S, h, 2.5).is_empty();
            heavy_wreck(host, a.entity, fists, 4.4);
            // `ShockwaveManager.spawn(centro, 12 x 2, shatter)`: escombros e o chao macio quebrado.
            if let Some(level) = a.entity.level(&*host) {
                crate::destruction::shockwave(host, level, center, SLAM_WAVE, true, Some(a.entity), true);
            }
            // Onda de choque: raio 12 x 2, dano melee x 2, empurrao 1,8 / 1,0.
            let wave = HitSpec { dmg: melee(stats) * 2.0, dtype: "rim:jaeger_slam", knock: 1.8, up: 1.0, from: center, ..Default::default() };
            blow(st, host, a, [center[0], center[1] + 2.0, center[2]], 24.0, wave, 0.0);
            // Kaiju perto perdem o equilibrio (`knockOffBalance(36)`), menos os que voam.
            let reel = 6.0 * wp::S + crate::giant::REACH_EXTRA;
            let tonto = HitSpec { from: center, stagger: 30.0, balance: 36, ..Default::default() };
            for t in hit_targets(host, a, center, reel) {
                let edge = hits::dist2([t.pos[0], 0.0, t.pos[2]], [center[0], 0.0, center[2]]).sqrt() - t.w * 0.5;
                if t.is_kaiju() && edge <= reel && (t.pos[1] - center[1]).abs() < 4.0 * wp::S {
                    let (_, stag) = hit_one(host, a, &t, &tonto);
                    if stag {
                        st.say(wp::say::STAGGERED);
                    }
                }
            }
            if hit {
                hitstop(st, imp.stop);
            }
            let fwd = [f[0], 0.0, f[1]];
            let sz = wp::S as f32;
            // `heavyBlow(fists, ..., fxSize 3,4)`.
            impact_fx(st, host, a.entity, fists, 3.4 * sz, true, fwd);
            let behind = [fists[0] - fwd[0] * 2.0 * wp::S, fists[1], fists[2] - fwd[2] * 2.0 * wp::S];
            cfx(st, host, a.entity, behind, |fx| fx.boom(behind, fwd, 2.5 * sz));
            fx::play(host, a.entity, fx::ev::JAEGER_IMPACT, fists, 8.0, 0.6);
            fx::play(host, a.entity, fx::ev::EXPLOSION, fists, 6.0, 0.8);
            blow_fx(st, host, a.entity, fists, fwd, hit, 1.7);
            // A onda (`ShockwaveManager` gigante): `GIANT_STEP(raio x 0,3)` e a frente andando.
            cfx(st, host, a.entity, center, |fx| fx.giant_step(center, (SLAM_WAVE * 0.3) as f32, "dirt"));
            st.wave = Some((center, 0.5, SLAM_WAVE, 1.5 * crate::giant::PACE as f64));
            // `destroySphere(centro, 4,2 x size, 3, terreno, 0,5)` e `scorchGround(centro, 7,5 x 2)`.
            wreck(host, a.entity, center, 4.2 * wp::S, 3, true, 0.5);
            if let Some(level) = a.entity.level(&*host) {
                crate::destruction::scorch_ground(host, level, center, 7.5 * 2.0);
            }
            // `impactBurst(centro + 0,6; 3,2 x size)` para baixo, sons e `onBlow(1,6)`.
            let low = [center[0], center[1] + 0.6, center[2]];
            impact_fx(st, host, a.entity, low, 3.2 * sz, false, [0.0, -1.0, 0.0]);
            fx::play(host, a.entity, fx::ev::JAEGER_SLAM, center, 9.0, 0.75);
            fx::play(host, a.entity, fx::ev::EXPLOSION, center, 6.0, 0.6);
            st.add_shake(1.0);
            blow_fx(st, host, a.entity, [center[0], center[1] + 1.0, center[2]], [0.0, -1.0, 0.0], false, 1.6);
        }
        _ => {}
    }
}

/// Tem um Jaeger Bay ate `range` blocos (na altura dos pes)?
fn near_bay(host: &dyn mod_api::Host, level: mod_api::LevelRef, at: [f64; 3], bay: mod_api::BlockKey, range: i32) -> bool {
    let (cx, cy, cz) = (at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32);
    for dy in [-1, 0] {
        for dx in -range..=range {
            for dz in -range..=range {
                if dx * dx + dz * dz > range * range {
                    continue;
                }
                if level.block(host, [cx + dx, cy + dy, cz + dz]) == Some(bay) {
                    return true;
                }
            }
        }
    }
    false
}

fn kaiju_size(kind: &str) -> (f64, f64) {
    if let Some(name) = kind.strip_prefix("rim:") {
        if let Some(k) = stats::KAIJU.iter().find(|s| s.id == name) {
            return (k.width as f64, k.height as f64);
        }
    }
    (0.8, 1.8)
}

fn publish(st: &mut JMob, host: &mut dyn ServerHost, id: u32, key: Option<&AttachmentKey<JSync>>, dead: bool, powered: bool, assembling: bool) {
    let Some(key) = key else { return };
    let mut flags = 0;
    if powered {
        flags |= 4;
    }
    if assembling {
        flags |= 8;
    }
    if dead {
        flags |= 16;
    }
    if st.cs.refire {
        flags |= 32;
    }
    if st.bracing {
        flags |= 1;
    }
    if st.emp_ticks > 0 {
        flags |= 2;
    }
    if st.armless {
        flags |= 64;
    }
    if st.seized_by.is_some() {
        flags |= 128;
    }
    if st.burning {
        flags |= 256;
    }
    if st.wreck {
        flags |= 512;
    }
    let val = JSync {
        action: st.cs.action,
        seq: st.cs.seq,
        flags,
        dodge: st.dodge_way,
        hurt_seq: st.hurt_seq,
        run: 0,
        stop: crate::combat::Freeze::pack(st.stop_seq, st.stop_ticks),
    };
    if !st.synced_once || val != st.last {
        if key.set(host, Holder::Entity(id), val).is_ok() {
            st.last = val;
            st.synced_once = true;
        }
    }
}

/// Dano de um jogador (fora do tick).
pub fn on_hurt(st: &mut JMob, stats: &JaegerStats, base: f32) {
    if st.dead_ticks >= 0 {
        return;
    }
    let dealt = (base - stats.armor * 0.5).max(1.0);
    st.health -= dealt;
    st.hurt_seq += 1;
}

#[cfg(test)]
mod tests {

    #[test]
    fn pos_combustor_levanta() {
        // Original: so olhando para cima (> 30 graus) ou parado.
        assert!(!afterburner_lifts(false, 0.0, 1, 0));
        assert!(afterburner_lifts(false, -35.0, 1, 0));
        assert!(afterburner_lifts(false, 0.0, 0, 0));
        // Padrao do port: o impulso sempre sai do chao.
        assert!(afterburner_lifts(true, 0.0, 1, 1));
        assert!(config::Config::default().afterburner_always_lift);
    }

    use super::*;

    /// Ticks reais (20 = 1 s) que uma acao de `duration` ticks de acao leva com o relogio de peso.
    fn real_ticks(duration: i32) -> i32 {
        let mut st = JMob::new(100.0);
        st.cs.action = jaeger::PUNCH_LEFT;
        let mut real = 0;
        while st.cs.ticks < duration {
            real += 1;
            clock_step(&mut st);
            assert!(real < 10_000);
        }
        real
    }

    fn fresh(name: &str) -> (JMob, &'static jaeger::Variant, &'static JaegerStats) {
        let stats = stats::JAEGERS.iter().find(|s| s.id == name).unwrap();
        let mut st = JMob::new(stats.health);
        st.energy = stats.max_energy;
        (st, jaeger::variant(name), stats)
    }

    /// Duracoes base (ticks de acao) e se prendem o corpo, direto do `JaegerAction` original.
    const ORIGINAL_ACTIONS: [(i32, i32, i32, bool); 11] = [
        (jaeger::PUNCH_LEFT, 22, 11, false),
        (jaeger::PUNCH_RIGHT, 22, 11, false),
        (jaeger::UPPERCUT, 32, 16, true),
        (jaeger::SLAM, 72, 52, true),
        (jaeger::WEAPON, 16, 7, false),
        (jaeger::SPECIAL, 30, 14, true),
        (jaeger::DASH, 12, 1, false),
        (jaeger::HORN, 40, 4, false),
        (jaeger::STAGGER, 18, 0, true),
        (jaeger::ASSEMBLE, 100, 0, true),
        (jaeger::POWER_UP, 40, 0, true),
    ];

    #[test]
    fn duracao_das_acoes_igual_ao_original() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (a, dur, imp, rooted) in ORIGINAL_ACTIONS {
            assert_eq!(jaeger::base_timing(a), (dur, imp, rooted), "acao {a}");
        }
    }

    #[test]
    fn acoes_duram_pace_vezes_mais_em_ticks_reais() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Soco: 22 ticks de acao = ~38 ticks reais = 1,9 s. Pisao: 72 = ~125 = 6,2 s.
        let punch = real_ticks(22);
        let slam = real_ticks(72);
        assert!((37..=40).contains(&punch), "soco {punch}");
        assert!((123..=127).contains(&slam), "pisao {slam}");
        assert!(punch as f32 / 20.0 > 1.8, "soco rapido demais: {} s", punch as f32 / 20.0);
        // Nenhuma acao de combate dura menos que o original em tempo real.
        for (a, dur, _, _) in ORIGINAL_ACTIONS {
            if a != jaeger::ASSEMBLE && a != jaeger::POWER_UP {
                assert!(real_ticks(dur) as f32 >= dur as f32 * 1.7, "acao {a}");
            }
        }
    }

    #[test]
    fn harpao_e_broca_com_tempos_e_custos_do_original() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // (energia, recarga, duracao, tick de disparo) do JaegerWeapon/JaegerSpecial original.
        let h = jaeger::Weapon::Harpoon;
        assert_eq!((h.energy(), h.cooldown(), h.timing().0, h.timing().1), (20.0, 160, 24, 14));
        let d = jaeger::Special::DrillFist;
        assert_eq!((d.energy(), d.cooldown(), d.timing()), (45.0, 240, (46, 22)));
        let v = jaeger::variant("horizon_brave");
        assert_eq!(v.weapon_clip(), 1);
    }

    #[test]
    fn recargas_sao_multiplicadas_pelo_peso() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = fresh("horizon_brave");
        let pace = config::get().pace;
        handle_input(&mut st, v, stats, pilot::SLAM, 0.0);
        assert_eq!(st.cds[1], (100.0 * pace) as i32, "pisao");
        assert!(st.cds[1] >= 170, "pisao deveria passar de 8 s ({} ticks)", st.cds[1]);
        st.cs.action = 0;
        handle_input(&mut st, v, stats, pilot::DASH, 0.0);
        assert_eq!(st.cds[4], (34.0 * pace) as i32, "esquiva");
        st.cs.action = 0;
        handle_input(&mut st, v, stats, pilot::HORN, 0.0);
        assert_eq!(st.cds[5], (120.0 * pace) as i32, "buzina");
        st.cs.action = 0;
        handle_input(&mut st, v, stats, pilot::SPECIAL, 0.0);
        assert_eq!(st.cds[3], ((240.0f32 * 1.6).round() * pace) as i32, "punhos de broca (x1,6 do modo gigante)");
        st.cs.action = 0;
        st.energy = stats.max_energy;
        handle_input(&mut st, v, stats, pilot::WEAPON, 0.0);
        assert_eq!(st.cds[2], (160.0 * 3.0 * pace) as i32, "arpao (pente de 1 tiro, recarga x3 do gigante)");
    }

    #[test]
    fn spam_de_cliques_nao_repete_ataque() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = fresh("horizon_brave");
        for _ in 0..50 {
            handle_input(&mut st, v, stats, pilot::PUNCH, 0.0);
        }
        // So o primeiro soco comeca; o resto vira (no maximo) um unico comando guardado.
        assert_eq!(st.cs.action, jaeger::PUNCH_RIGHT);
        assert_eq!(st.cs.seq, 1, "iniciou mais de uma acao");
        assert_eq!(st.cs.buffered, None, "buffer padrao e 0: cliques extras sao descartados");
        // Pisao em spam: um so, a energia sai uma vez e a recarga bloqueia o resto.
        let (mut st, v, stats) = fresh("horizon_brave");
        handle_input(&mut st, v, stats, pilot::SLAM, 0.0);
        let spent = stats.max_energy - st.energy;
        assert_eq!(spent, jaeger::slam_energy());
        for _ in 0..20 {
            st.cs.action = 0; // acabou a acao, o jogador clica de novo
            handle_input(&mut st, v, stats, pilot::SLAM, 0.0);
            assert_eq!(st.cs.action, 0, "segundo pisao passou pela recarga");
        }
        assert_eq!(stats.max_energy - st.energy, spent, "gastou energia no spam");
    }

    #[test]
    fn combo_de_socos_como_o_original() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = fresh("horizon_brave");
        let mut seen = vec![];
        for _ in 0..4 {
            handle_input(&mut st, v, stats, pilot::PUNCH, 0.0);
            seen.push(st.cs.action);
            st.cs.action = 0;
            st.since_punch = 10; // dentro da janela de 40 x pace ticks
        }
        assert_eq!(seen, vec![jaeger::PUNCH_RIGHT, jaeger::PUNCH_LEFT, jaeger::UPPERCUT, jaeger::PUNCH_RIGHT]);
        // Parou por mais de 40 x pace ticks: recomeca o combo.
        st.since_punch = (41.0 * config::get().pace) as i32;
        st.combo_step = 2;
        handle_input(&mut st, v, stats, pilot::PUNCH, 0.0);
        assert_eq!(st.cs.action, jaeger::PUNCH_RIGHT);
    }

    #[test]
    fn defesa_bloqueia_ataques_e_exige_energia() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = fresh("horizon_brave");
        handle_input(&mut st, v, stats, pilot::BRACE_START, 0.0);
        assert!(st.bracing);
        for ev in [pilot::PUNCH, pilot::SLAM, pilot::WEAPON, pilot::SPECIAL, pilot::DASH] {
            handle_input(&mut st, v, stats, ev, 0.0);
            assert_eq!(st.cs.action, 0, "evento {ev} passou durante a defesa");
        }
        handle_input(&mut st, v, stats, pilot::BRACE_STOP, 0.0);
        assert!(!st.bracing);
        st.energy = 3.0;
        handle_input(&mut st, v, stats, pilot::BRACE_START, 0.0);
        assert!(!st.bracing, "defesa sem energia");
    }

    #[test]
    fn giro_do_original_dividido_pelo_peso() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // base 4,5 / pace ~2,6 graus por tick: virar 90 graus leva ~35 ticks, nao 20.
        let per_tick = 4.5 / config::get().pace;
        assert!(per_tick < 2.7 && per_tick > 2.5);
        assert!((90.0 / per_tick) > 33.0);
    }

    #[test]
    fn velocidade_maxima_e_lenta_e_vem_da_config() {
        let c = config::get();
        for s in stats::JAEGERS {
            let top = top_speed(s, &c);
            // Ritmo colossal: andando, a passo de jogador (nao de carro); correndo com todo o
            // impulso, ainda abaixo de 20 blocos/s.
            let bps = top * 20.0;
            let walk = bps / (c.sprint_multiplier * (1.0 + c.momentum_scale * momentum_boost(s.id)));
            assert!(walk > 1.0 && walk < 5.0, "{}: andando {walk:.2} blocos/s", s.id);
            assert!(bps < 20.0, "{}: no maximo {bps:.2} blocos/s", s.id);
            // Escalar a config escala a velocidade na mesma proporcao.
            let mut half = c;
            half.speed_scale = c.speed_scale * 0.5;
            assert!((top_speed(s, &half) - top * 0.5).abs() < 1e-9, "{}", s.id);
        }
        // O original andava bem mais rapido: o fator padrao realmente reduz.
        let mut orig = c;
        orig.speed_scale = 1.0;
        let g = stats::JAEGERS.iter().find(|s| s.id == "gipsy_danger").unwrap();
        assert!(top_speed(g, &orig) > top_speed(g, &c) * 2.0);
    }

    #[test]
    fn tempos_de_ataque_vem_da_config_e_escalam() {
        let before = config::get();
        let v = jaeger::variant("horizon_brave");
        let mut c = before;
        c.punch = (30, 15);
        c.duration_scale = 2.0;
        config::set(c);
        assert_eq!(jaeger::base_timing(jaeger::PUNCH_RIGHT), (30, 15, false));
        assert_eq!(jaeger::action_timing(v, jaeger::PUNCH_RIGHT, false), (60, 30));
        // Montagem e ligar nao mudam com a escala.
        assert_eq!(jaeger::action_timing(v, jaeger::ASSEMBLE, false), (100, 0));
        config::set(before);
        assert_eq!(jaeger::base_timing(jaeger::PUNCH_RIGHT), (22, 11, false));
    }

    #[test]
    fn recargas_e_energia_vem_da_config() {
        let before = config::get();
        let mut c = before;
        c.slam_cooldown = 50;
        c.cooldown_scale = 2.0;
        c.slam_energy = 5.0;
        config::set(c);
        assert_eq!(jaeger::slam_cooldown(), (50.0 * 2.0 * c.pace) as i32);
        assert_eq!(jaeger::slam_energy(), 5.0);
        config::set(before);
    }

    #[test]
    fn ataque_so_comeca_depois_do_anterior_terminar() {
        // Dois ataques seguidos: o segundo so entra quando o primeiro termina por inteiro.
        let (mut st, v, stats) = fresh("horizon_brave");
        handle_input(&mut st, v, stats, pilot::PUNCH, 0.0);
        let first = st.cs.action;
        let (duration, _) = jaeger::action_timing(v, first, false);
        let mut real = 0;
        while st.cs.ticks < duration {
            handle_input(&mut st, v, stats, pilot::SLAM, 0.0);
            assert_eq!(st.cs.action, first, "outro ataque entrou no tick {real}");
            clock_step(&mut st);
            real += 1;
        }
        // Um soco dura ~38 ticks reais (1,9 s) com o peso padrao.
        assert!((36..=40).contains(&real), "{real}");
    }

    // ---- combate pesado: parry, defesa, esquiva, EMP, impacto ----------------------------------

    fn ready(name: &str) -> (JMob, &'static jaeger::Variant, &'static JaegerStats) {
        let (mut st, v, stats) = fresh(name);
        st.spawned = true;
        (st, v, stats)
    }

    fn melee(dmg: f32) -> Incoming {
        Incoming { dmg, kind: HitKind::Melee, from: [10.0, 0.0, 0.0], kaiju: 50 }
    }

    /// Dano do original depois da armadura (tenacidade 8).
    fn through(stats: &JaegerStats, amount: f32) -> f32 {
        crate::giant::after_armor(amount, stats.armor, crate::giant::JAEGER_TOUGHNESS)
    }

    /// Levanta a defesa num relogio adiantado (a anterior foi ha mais de 20 ticks: parry armado).
    fn brace_now(st: &mut JMob, v: &'static jaeger::Variant, stats: &'static JaegerStats) {
        st.clock += 100;
        handle_input(st, v, stats, pilot::BRACE_START, 0.0);
    }

    #[test]
    fn parry_na_hora_certa_bloqueia_tudo_e_abre_o_contra_ataque() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = config::get();
        let (mut st, v, stats) = ready("gipsy_danger");
        brace_now(&mut st, v, stats);
        assert!(st.bracing && st.parry_open());
        st.energy = 40.0;
        let hp = st.health;
        // Defesa levantada ha no maximo 10 ticks: parry.
        st.brace_ticks = cfg.parry_window;
        let (out, dealt) = receive_hit(&mut st, stats, &melee(80.0), true);
        assert_eq!(out, Outcome::Parried);
        assert!(out.stuns());
        assert_eq!(dealt, 0.0);
        assert_eq!(st.health, hp, "parry nao pode tirar vida");
        assert_eq!(st.counter_ticks, cfg.counter_window, "abre a janela do contra-ataque");
        assert_eq!(st.energy, 55.0, "parry devolve 15 de energia");
        assert_eq!(st.hurt_seq, 0, "parry nao faz o Jaeger recuar");
        // Logo depois, o mesmo Kaiju nao acerta (`parriedUntil`).
        assert_eq!(receive_hit(&mut st, stats, &melee(80.0), true).0, Outcome::Ignored);
    }

    #[test]
    fn defesa_tarde_demais_e_so_bloqueio_comum() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = config::get();
        let (mut st, v, stats) = ready("gipsy_danger");
        brace_now(&mut st, v, stats);
        let hp = st.health;
        st.brace_ticks = cfg.parry_window + 1;
        let (out, dealt) = receive_hit(&mut st, stats, &melee(80.0), true);
        assert_eq!(out, Outcome::Blocked);
        assert!(!out.stuns());
        assert_eq!(st.counter_ticks, 0);
        // Defesa de frente: 35% do golpe, depois a armadura.
        assert!((dealt - through(stats, 80.0 * 0.35)).abs() < 1e-4, "{dealt}");
        assert_eq!(st.health, hp - dealt);
        // De costas a defesa nao vale.
        let (out, full) = receive_hit(&mut st, stats, &melee(80.0), false);
        assert_eq!(out, Outcome::Hit);
        assert!((full - through(stats, 80.0)).abs() < 1e-4);
    }

    #[test]
    fn aviso_do_kaiju_estende_o_parry() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = ready("gipsy_danger");
        st.clock = 500;
        st.cue_tick = 500;
        st.cue_kaiju = 50;
        brace_now(&mut st, v, stats);
        // Defesa levantada depois do aviso, golpe 25 ticks depois: ainda parry (ate 30).
        st.clock = st.cue_tick + 25;
        st.brace_ticks = 25;
        assert_eq!(receive_hit(&mut st, stats, &melee(60.0), true).0, Outcome::Parried);
        // Outro Kaiju nao ganha a janela do aviso.
        let (mut st2, v2, stats2) = ready("gipsy_danger");
        st2.clock = 500;
        st2.cue_tick = 500;
        st2.cue_kaiju = 50;
        brace_now(&mut st2, v2, stats2);
        st2.clock = st2.cue_tick + 25;
        st2.brace_ticks = 25;
        let other = Incoming { kaiju: 51, ..melee(60.0) };
        assert_eq!(receive_hit(&mut st2, stats2, &other, true).0, Outcome::Blocked);
    }

    #[test]
    fn nao_da_para_spamar_parry() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = ready("gipsy_danger");
        brace_now(&mut st, v, stats);
        handle_input(&mut st, v, stats, pilot::BRACE_STOP, 0.0);
        // Aperta de novo em menos de 20 ticks: so defesa comum, sem parry.
        st.clock += 5;
        handle_input(&mut st, v, stats, pilot::BRACE_START, 0.0);
        assert!(st.bracing && !st.parry_open());
        assert_eq!(receive_hit(&mut st, stats, &melee(50.0), true).0, Outcome::Blocked);
        // Passados 20 ticks, arma de novo.
        handle_input(&mut st, v, stats, pilot::BRACE_STOP, 0.0);
        st.clock += 25;
        handle_input(&mut st, v, stats, pilot::BRACE_START, 0.0);
        assert!(st.parry_open());
    }

    #[test]
    fn golpe_a_distancia_nao_pode_ser_aparado() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = ready("gipsy_danger");
        brace_now(&mut st, v, stats);
        for kind in [HitKind::Ranged, HitKind::Acid] {
            st.brace_ticks = 0;
            let (out, _) = receive_hit(&mut st, stats, &Incoming { dmg: 40.0, kind, from: [5.0, 0.0, 5.0], kaiju: 50 }, true);
            assert_eq!(out, Outcome::Blocked, "{kind:?}");
        }
        assert!(!HitKind::Ranged.parryable() && !HitKind::Emp.parryable() && HitKind::Heavy.parryable());
    }

    #[test]
    fn esquiva_tem_quadros_de_invencibilidade() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = ready("striker_eureka");
        st.energy = stats.max_energy;
        handle_input(&mut st, v, stats, pilot::DODGE_LEFT, 0.0);
        assert!(st.dodge_ticks > 0);
        let hp = st.health;
        let (out, dealt) = receive_hit(&mut st, stats, &melee(500.0), true);
        assert_eq!((out, dealt), (Outcome::Dodged, 0.0));
        assert_eq!(st.health, hp);
        // A janela dura os ticks da esquiva; depois dela o golpe entra.
        st.dodge_ticks = 0;
        let (out, dealt) = receive_hit(&mut st, stats, &melee(500.0), true);
        assert_eq!(out, Outcome::Hit);
        assert!((dealt - through(stats, 500.0)).abs() < 1e-3);
        assert!(st.hurt_seq == 1 && st.health < hp);
    }

    #[test]
    fn emp_desliga_o_jaeger_menos_os_imunes() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = config::get();
        let emp = Incoming { dmg: 0.0, kind: HitKind::Emp, from: [0.0, 0.0, 20.0], kaiju: 50 };
        for s in stats::JAEGERS {
            let (mut st, _, stats) = ready(s.id);
            st.bracing = true;
            st.energy = stats.max_energy;
            let hp = st.health;
            let (out, dealt) = receive_hit(&mut st, stats, &emp, true);
            assert_eq!(dealt, 0.0);
            assert_eq!(st.health, hp, "EMP nao tira vida");
            if jaeger::variant(s.id).emp_immune {
                assert_eq!(out, Outcome::Ignored, "{}", s.id);
                assert_eq!(st.emp_ticks, 0);
                assert!(st.bracing && st.energy == stats.max_energy, "{} imune perdeu energia", s.id);
            } else {
                assert_eq!(out, Outcome::Hit, "{}", s.id);
                assert_eq!(st.emp_ticks, cfg.emp_ticks);
                assert!((st.energy - stats.max_energy * 0.3).abs() < 1e-3, "fica com 30% da energia");
                assert!(!st.bracing, "{}", s.id);
            }
        }
        // O Leatherback gigante diz quanto tempo (300 ticks).
        let (mut st, _, stats) = ready("crimson_typhoon");
        st.dodge_ticks = 10;
        let giant = Incoming { dmg: 300.0, ..emp };
        assert_eq!(receive_hit(&mut st, stats, &giant, true).0, Outcome::Hit, "esquiva nao segura o pulso");
        assert_eq!(st.emp_ticks, 300);
    }

    #[test]
    fn acido_atravessa_metade_da_armadura_e_rugido_so_treme() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, _, stats) = ready("gipsy_danger");
        let (out, dealt) = receive_hit(&mut st, stats, &Incoming { dmg: 30.0, kind: HitKind::Acid, from: [8.0, 0.0, 0.0], kaiju: 50 }, true);
        assert_eq!(out, Outcome::Hit);
        let half = crate::giant::after_armor(30.0, stats.armor * 0.5, crate::giant::JAEGER_TOUGHNESS);
        assert!((dealt - half).abs() < 1e-4 && dealt > through(stats, 30.0));
        let hp = st.health;
        st.energy = 50.0;
        let (out, dealt) = receive_hit(&mut st, stats, &Incoming { dmg: 0.0, kind: HitKind::Roar, from: [8.0, 0.0, 0.0], kaiju: 50 }, true);
        assert_eq!((out, dealt), (Outcome::Hit, 0.0));
        assert_eq!(st.health, hp);
        assert_eq!(st.energy, 50.0, "quem esta dentro do Jaeger nao sofre o rugido");
    }

    #[test]
    fn jaeger_montando_ou_morto_ignora_golpes() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, _, stats) = fresh("gipsy_danger"); // ainda nao montou (spawned = false)
        assert_eq!(receive_hit(&mut st, stats, &melee(50.0), true).0, Outcome::Ignored);
        st.spawned = true;
        st.cs.action = jaeger::ASSEMBLE;
        assert_eq!(receive_hit(&mut st, stats, &melee(50.0), true).0, Outcome::Ignored);
        st.cs.action = 0;
        st.dead_ticks = 3;
        assert_eq!(receive_hit(&mut st, stats, &melee(50.0), true).0, Outcome::Ignored);
        assert_eq!(st.hurt_seq, 0);
    }

    #[test]
    fn dano_manda_tremor_e_hud_na_hora() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, _, stats) = ready("gipsy_danger");
        st.hud = 3;
        let seq = st.shake_seq;
        receive_hit(&mut st, stats, &melee(60.0), true);
        assert_eq!(st.shake_seq, seq.wrapping_add(1));
        assert!(st.shake > 0.0 && st.shake <= 1.0);
        assert_eq!(st.hud, 0, "HUD sai no mesmo tick");
        // Golpe forte treme mais que um leve.
        let (mut a, _, _) = ready("gipsy_danger");
        let (mut b, _, _) = ready("gipsy_danger");
        receive_hit(&mut a, stats, &melee(30.0), true);
        receive_hit(&mut b, stats, &melee(300.0), true);
        assert!(b.shake > a.shake, "{} vs {}", b.shake, a.shake);
    }

    #[test]
    fn aviso_do_hud_guarda_o_golpe_mais_proximo() {
        let jaegers: Jaegers = Arc::new(Mutex::new(HashMap::new()));
        let mut st = JMob::new(500.0);
        st.pilot = Some(1);
        st.spawned = true;
        st.stats = stats_for("gipsy_danger");
        jaegers.lock().unwrap().insert(7, st);
        warn_incoming(&jaegers, 7, 3, 12, [0.0; 3]);
        warn_incoming(&jaegers, 7, 3, 5, [0.0; 3]);
        warn_incoming(&jaegers, 7, 3, 9, [0.0; 3]);
        // `warnIncoming`: vale o ultimo aviso (o original manda cada um ao piloto).
        assert_eq!(jaegers.lock().unwrap()[&7].warn_left, 9);
        assert_eq!(jaegers.lock().unwrap()[&7].cue_kaiju, 3);
        // So Jaeger vivo e com piloto vira alvo do Kaiju.
        assert_eq!(targets(&jaegers).len(), 1);
        jaegers.lock().unwrap().get_mut(&7).unwrap().pilot = None;
        assert!(targets(&jaegers).is_empty());
        let mut dead = JMob::new(500.0);
        dead.pilot = Some(2);
        dead.spawned = true;
        dead.dead_ticks = 4;
        dead.stats = stats_for("gipsy_danger");
        jaegers.lock().unwrap().insert(8, dead);
        assert!(targets(&jaegers).is_empty());
    }

    #[test]
    fn baia_atende_so_jaeger_parado_e_gasta_estoque() {
        let jaegers: Jaegers = Arc::new(Mutex::new(HashMap::new()));
        let stats = stats_for("gipsy_danger").unwrap();
        let mut st = JMob::new(stats.health - 30.0);
        st.spawned = true;
        st.stats = Some(stats);
        st.energy = stats.max_energy - 1.0;
        jaegers.lock().unwrap().insert(1, st);
        assert_eq!(bay_service(&jaegers, 1, 100), Some((12, true)), "ate 12 por segundo");
        assert_eq!(bay_service(&jaegers, 1, 5), Some((5, true)), "so o que tem no estoque");
        assert_eq!(bay_service(&jaegers, 1, 0), Some((0, false)), "sem estoque nao conserta");
        jaegers.lock().unwrap().get_mut(&1).unwrap().pilot = Some(9);
        assert_eq!(bay_service(&jaegers, 1, 100), None, "com piloto nao e estacionado");
    }

    #[test]
    fn espinhos_cravados_e_empurrao_do_golpe() {
        let jaegers: Jaegers = Arc::new(Mutex::new(HashMap::new()));
        jaegers.lock().unwrap().insert(1, JMob::new(500.0));
        stick_quills(&jaegers, 1, 4);
        stick_quills(&jaegers, 1, 14);
        assert_eq!(jaegers.lock().unwrap()[&1].quills, 16, "no maximo 16");
        shove(&jaegers, 1, [10.0, 0.0, 0.0], [0.0, 0.0, 0.0], 2.0, 0.0);
        let m = jaegers.lock().unwrap();
        // Resistencia 0,8: 2,0 x 0,32 para +x, freando pelo atrito.
        assert!((m[&1].knock[0] - 0.64).abs() < 1e-9 && m[&1].knock[1].abs() < 1e-9);
        assert_eq!(m[&1].knock_decay, 0.546);
    }

    #[test]
    fn golpes_do_jaeger_pesam_do_soco_ao_pisao() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = config::get();
        let v = jaeger::variant("gipsy_danger");
        let punch = impact_for(jaeger::PUNCH_RIGHT, v);
        let upper = impact_for(jaeger::UPPERCUT, v);
        let slam = impact_for(jaeger::SLAM, v);
        // Hitstop de 2 a 3 ticks, como pedido.
        assert_eq!(punch.stop, cfg.hitstop_light);
        assert_eq!(slam.stop, cfg.hitstop_heavy);
        assert!((2..=3).contains(&punch.stop) && (2..=3).contains(&slam.stop));
        // Empurrao e tremor crescem com o peso do golpe.
        assert!(punch.push < upper.push && upper.push < slam.push);
        assert!(punch.shake < upper.shake && upper.shake < slam.shake);
        assert!(slam.shake <= 1.0);
        // Sem golpe, sem impacto.
        assert_eq!(impact_for(jaeger::DASH, v), Impact { stop: 0, push: 0.0, shake: 0.0 });
        // Todo golpe de todo Jaeger empurra, congela e treme.
        for s in stats::JAEGERS {
            let v = jaeger::variant(s.id);
            for a in [jaeger::WEAPON, jaeger::SPECIAL, jaeger::SPECIAL_ALT] {
                if a == jaeger::SPECIAL_ALT && v.alt.is_none() {
                    continue;
                }
                let i = impact_for(a, v);
                assert!(i.stop > 0 && i.push > 0.0 && i.shake > 0.0, "{} acao {a}", s.id);
            }
        }
    }

    #[test]
    fn toda_acao_tem_som_de_preparo_e_de_impacto_que_existem() {
        for s in stats::JAEGERS {
            let v = jaeger::variant(s.id);
            for a in [jaeger::PUNCH_LEFT, jaeger::PUNCH_RIGHT, jaeger::UPPERCUT, jaeger::SLAM, jaeger::WEAPON, jaeger::SPECIAL, jaeger::DASH, jaeger::HORN, jaeger::POWER_UP, jaeger::ASSEMBLE, jaeger::STAGGER] {
                let (ev, vol, pitch) = start_sound(a, v).unwrap_or_else(|| panic!("{} acao {a} sem som de preparo", s.id));
                assert!(fx::ev::ALL.contains(&ev), "{ev}");
                assert!(vol > 0.0 && pitch > 0.0);
            }
            if v.alt.is_some() {
                assert!(start_sound(jaeger::SPECIAL_ALT, v).is_some());
            }
        }
    }

    #[test]
    fn hitstop_do_golpe_alonga_a_acao_no_servidor() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let v = jaeger::variant("gipsy_danger");
        let stop = impact_for(jaeger::UPPERCUT, v).stop;
        let run = |frozen: bool| {
            let mut st = JMob::new(100.0);
            st.cs.force(jaeger::UPPERCUT);
            let (_, impact) = jaeger::action_timing(v, jaeger::UPPERCUT, false);
            let (mut real, mut done) = (0, false);
            while st.cs.ticks < 32 {
                clock_step(&mut st);
                real += 1;
                if !done && st.cs.ticks == impact.max(1) {
                    done = true;
                    if frozen {
                        st.cs.freeze(stop);
                    }
                }
            }
            real
        };
        assert_eq!(run(true), run(false) + stop);
    }

    // ---- combate completo: agarrao, braco, reparo, mira ---------------------------------------------

    #[test]
    fn preso_nas_garras_nao_esquiva_nem_defende() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = ready("gipsy_danger");
        st.energy = 80.0;
        handle_input(&mut st, v, stats, pilot::BRACE_START, 0.0);
        st.dodge_ticks = 10;
        let hp = st.health;
        let (out, dealt) = receive_hit(&mut st, stats, &Incoming { dmg: 30.0, kind: HitKind::Held, from: [0.0; 3], kaiju: 50 }, true);
        assert_eq!(out, Outcome::Hit);
        assert!((dealt - through(stats, 30.0)).abs() < 1e-4);
        assert_eq!(st.health, hp - dealt);
        assert!(!HitKind::Held.parryable());
    }

    #[test]
    fn sem_o_braco_esquerdo_o_soco_sai_do_direito() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut st, v, stats) = ready("gipsy_danger");
        st.armless = true;
        let mut seen = vec![];
        for _ in 0..3 {
            handle_input(&mut st, v, stats, pilot::PUNCH, 0.0);
            seen.push(st.cs.action);
            st.cs.action = 0;
            st.since_punch = 10;
        }
        assert_eq!(seen, vec![jaeger::PUNCH_RIGHT, jaeger::PUNCH_RIGHT, jaeger::UPPERCUT]);
    }

    #[test]
    fn braco_so_fica_em_risco_com_casco_ate_60_por_cento() {
        let jaegers: Jaegers = Arc::new(Mutex::new(HashMap::new()));
        let stats = stats_for("gipsy_danger").unwrap();
        let mut st = JMob::new(stats.health);
        st.stats = Some(stats);
        jaegers.lock().unwrap().insert(1, st);
        assert!(!arm_at_stake(&jaegers, 1), "casco cheio");
        jaegers.lock().unwrap().get_mut(&1).unwrap().health = stats.health * 0.6;
        assert!(arm_at_stake(&jaegers, 1));
        jaegers.lock().unwrap().get_mut(&1).unwrap().armless = true;
        assert!(!arm_at_stake(&jaegers, 1), "ja perdeu o braco");
        assert!(!arm_at_stake(&jaegers, 99));
    }

    #[test]
    fn agarrao_prende_e_arremesso_joga_longe() {
        let jaegers: Jaegers = Arc::new(Mutex::new(HashMap::new()));
        let mut st = JMob::new(500.0);
        st.bracing = true;
        st.dodge_ticks = 5;
        jaegers.lock().unwrap().insert(1, st);
        pin(&jaegers, 1, 42, true);
        {
            let m = jaegers.lock().unwrap();
            let st = &m[&1];
            assert_eq!(st.seized_by, Some(42));
            assert!(!st.bracing && st.dodge_ticks == 0);
            assert_eq!(st.msg, crate::weapons::say::SEIZED);
        }
        release(&jaegers, 1, Some([1.5, 0.0]));
        let m = jaegers.lock().unwrap();
        assert_eq!(m[&1].seized_by, None);
        assert_eq!((m[&1].knock, m[&1].knock_ticks), ([1.5, 0.0], 12));
    }

    #[test]
    fn reparo_nao_passa_do_maximo() {
        let stats = stats_for("cherno_alpha").unwrap();
        let mut st = JMob::new(stats.health - 50.0);
        assert!(repair(&mut st, stats, 120.0));
        assert_eq!(st.health, stats.health);
        assert!(!repair(&mut st, stats, 25.0), "casco cheio");
        st.dead_ticks = 2;
        st.health = 10.0;
        assert!(!repair(&mut st, stats, 25.0), "destrocos nao consertam");
        let c = config::get();
        assert_eq!((c.repair_kit, c.repair_iron), (120.0, 25.0));
    }

    #[test]
    fn mira_e_pontos_do_corpo() {
        let stats = stats_for("gipsy_danger").unwrap();
        let pos = [100.0, 64.0, 100.0];
        // Yaw 0 = sul (+z): `punchPoint` a frente (largura/2 + 3,2 x 3 + 12), a 58% da altura.
        let fist = place_at(Place::Fist(0.0), stats, pos, 0.0);
        let reach = stats.width as f64 * 0.5 + 3.2 * 3.0 + 12.0;
        assert!((fist[0] - 100.0).abs() < 1e-6 && (fist[2] - (100.0 + reach)).abs() < 1e-6);
        assert!((fist[1] - (64.0 + stats.height as f64 * 0.58)).abs() < 1e-6);
        // Canhao de plasma do Gipsy (x = -16 px): braco direito; olhando para o sul, direita e -x.
        let muzzle = place_at(Place::Model(-16.0, -34.0, -33.0), stats, pos, 0.0);
        assert!(muzzle[0] < 100.0, "direita do Jaeger olhando para o sul e -x");
        assert!(muzzle[2] > 100.0 && muzzle[1] > 64.0);
        // Mira reta e olhando para cima.
        let d = look_dir(0.0, 0.0);
        assert!((d[2] - 1.0).abs() < 1e-9 && d[1].abs() < 1e-9);
        assert!(look_dir(90.0, -30.0)[1] > 0.0, "pitch negativo olha para cima");
        assert!((look_dir(90.0, 0.0)[0] + 1.0).abs() < 1e-9, "yaw 90 = oeste (-x)");
    }

    #[test]
    fn especiais_do_modo_gigante_recarregam_mais_devagar() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert!(special_cooldown(Special::TeslaFist) > config::cooldown(Special::TeslaFist.cooldown()));
        assert_eq!(special_cooldown(Special::ElbowRocket), config::cooldown(Special::ElbowRocket.cooldown()));
    }
}
