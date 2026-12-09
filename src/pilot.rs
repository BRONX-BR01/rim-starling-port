//! Controles do piloto, como no original: o cliente le W/A/S/D, o clique esquerdo (soco), o
//! direito (arma), pulo (desvio) e as teclas do mod (pisao, especiais, defesa, buzina, luzes) e
//! manda ao servidor pelo canal `rim:pilot`. O servidor avisa de volta quando o jogador entra ou
//! sai do Jaeger (1 byte: 1 piloto, 0 saiu).

use mod_api::{
    ClientHost, IPayloadContext, IPayloadHandler, ModKeyMappingRef, MovementInput, PayloadBytes, PayloadHandleError, PayloadId, VanillaKeyMappingRef,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub const CHANNEL: &str = "rim:pilot";

// Ids dos comandos (os do `JaegerInput` do original).
pub const PUNCH: u8 = 0;
pub const SLAM: u8 = 1;
pub const WEAPON: u8 = 2;
pub const SPECIAL: u8 = 3;
pub const DASH: u8 = 4;
pub const BRACE_START: u8 = 5;
pub const BRACE_STOP: u8 = 6;
pub const HORN: u8 = 7;
pub const SPECIAL_ALT: u8 = 10;
pub const AFTERBURNER_START: u8 = 11;
pub const AFTERBURNER_STOP: u8 = 12;
pub const LIGHTS: u8 = 13;
pub const DODGE_BACK: u8 = 14;
pub const DODGE_LEFT: u8 = 15;
pub const DODGE_RIGHT: u8 = 16;

pub const FLAG_SPRINT: u8 = 1;
pub const FLAG_JUMP: u8 = 2;
/// O pacote traz a camera de 3a pessoa (posicao + yaw/pitch, 5 x f32) depois dos comandos.
pub const FLAG_CAMERA: u8 = 4;

#[derive(Default, Clone, Debug)]
pub struct PilotInput {
    pub fwd: i8,
    pub strafe: i8,
    pub flags: u8,
    pub events: Vec<u8>,
    /// Camera de 3a pessoa do piloto: posicao, yaw e pitch (graus).
    pub camera: Option<([f64; 3], f32, f32)>,
}

pub type Inputs = Arc<Mutex<HashMap<u32, PilotInput>>>;

pub fn encode(fwd: i8, strafe: i8, flags: u8, events: &[u8]) -> Vec<u8> {
    let mut v = vec![fwd as u8, strafe as u8, flags, events.len().min(16) as u8];
    v.extend(events.iter().take(16));
    v
}

/// `encode` + a camera de 3a pessoa (para a mira sair do centro da tela).
pub fn encode_with_camera(fwd: i8, strafe: i8, flags: u8, events: &[u8], cam: ([f64; 3], f32, f32)) -> Vec<u8> {
    let mut v = encode(fwd, strafe, flags | FLAG_CAMERA, events);
    for f in [cam.0[0] as f32, cam.0[1] as f32, cam.0[2] as f32, cam.1, cam.2] {
        v.extend_from_slice(&f.to_le_bytes());
    }
    v
}

pub fn decode(b: &[u8]) -> Option<PilotInput> {
    if b.len() < 4 {
        return None;
    }
    let n = b[3] as usize;
    if b.len() < 4 + n || n > 16 {
        return None;
    }
    let mut camera = None;
    if b[2] & FLAG_CAMERA != 0 && b.len() >= 4 + n + 20 {
        let f = |i: usize| f32::from_le_bytes([b[4 + n + i * 4], b[5 + n + i * 4], b[6 + n + i * 4], b[7 + n + i * 4]]);
        let vals = [f(0), f(1), f(2), f(3), f(4)];
        if vals.iter().all(|v| v.is_finite()) {
            camera = Some(([vals[0] as f64, vals[1] as f64, vals[2] as f64], vals[3], vals[4]));
        }
    }
    Some(PilotInput { fwd: b[0] as i8, strafe: b[1] as i8, flags: b[2] & !FLAG_CAMERA, events: b[4..4 + n].to_vec(), camera })
}

/// Camera de 3a pessoa de cada piloto (servidor), com o instante em que chegou.
static CAMERAS: Mutex<Option<HashMap<u32, (([f64; 3], f32, f32), std::time::Instant)>>> = Mutex::new(None);

/// O raio do centro da tela do piloto (origem, yaw, pitch), se chegou ha menos de 1 s.
pub fn camera_ray(player: u32) -> Option<([f64; 3], f32, f32)> {
    let g = CAMERAS.lock().unwrap();
    let (cam, at) = g.as_ref()?.get(&player)?;
    (at.elapsed().as_secs_f32() < 1.0).then_some(*cam)
}

/// Servidor: guarda o ultimo estado de teclas e enfileira os comandos.
pub struct ServerHandler {
    pub inputs: Inputs,
}

impl IPayloadHandler for ServerHandler {
    fn handle(&self, payload: PayloadBytes, ctx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let player = ctx.player().map_err(|_| PayloadHandleError::Failed("sem jogador".into()))?;
        let msg = decode(&payload.0).ok_or_else(|| PayloadHandleError::Failed("pacote ruim".into()))?;
        let id = player.entity().id();
        let mut map = self.inputs.lock().unwrap();
        let slot = map.entry(id).or_default();
        slot.fwd = msg.fwd.clamp(-1, 1);
        slot.strafe = msg.strafe.clamp(-1, 1);
        slot.flags = msg.flags;
        {
            let mut cams = CAMERAS.lock().unwrap();
            let cams = cams.get_or_insert_with(HashMap::new);
            match msg.camera {
                Some(c) => {
                    cams.insert(id, (c, std::time::Instant::now()));
                }
                None => {
                    cams.remove(&id);
                }
            }
        }
        for e in msg.events {
            if slot.events.len() < 32 {
                slot.events.push(e);
            }
        }
        Ok(())
    }
}

// ---- cliente -----------------------------------------------------------------------------

pub static PILOTING: AtomicBool = AtomicBool::new(false);
/// Ultima camera desenhada (cliente): posicao, yaw e pitch finais.
static CAM_POS: Mutex<Option<[f64; 3]>> = Mutex::new(None);
static CAM_ROT: Mutex<Option<(f32, f32)>> = Mutex::new(None);

pub fn note_camera_pos(p: [f64; 3]) {
    *CAM_POS.lock().unwrap() = Some(p);
}

/// Camera atual (cliente): posicao, yaw e pitch.
pub fn camera_now() -> Option<([f64; 3], f32, f32)> {
    match (*CAM_POS.lock().unwrap(), *CAM_ROT.lock().unwrap()) {
        (Some(p), Some((y, x))) => Some((p, y, x)),
        _ => None,
    }
}

pub fn note_camera_rot(yaw: f32, pitch: f32) {
    *CAM_ROT.lock().unwrap() = Some((yaw, pitch));
}
/// Id da entidade Jaeger que o jogador local pilota em 1a pessoa (u32::MAX = nenhuma).
pub static FIRST_PERSON_PILOT: AtomicU32 = AtomicU32::new(u32::MAX);
/// Avanco (blocos, para a frente do corpo) da camera em 1a pessoa; ver `cockpit.rs`.
static PUSH_BITS: AtomicU32 = AtomicU32::new(0);
static PUSH_FOR: Mutex<String> = Mutex::new(String::new());

pub fn first_person_push() -> f64 {
    f32::from_bits(PUSH_BITS.load(Ordering::Relaxed)) as f64
}

fn remember_push(kind: &str) {
    let mut cur = PUSH_FOR.lock().unwrap();
    if *cur == kind {
        return;
    }
    let name = kind.strip_prefix("rim:").unwrap_or(kind);
    let push = match (crate::jaeger_rig(name), crate::stats::JAEGERS.iter().find(|s| s.id == name)) {
        (Some(rig), Some(s)) => crate::cockpit::first_person_push(rig, s.model_scale),
        _ => 0.0,
    };
    PUSH_BITS.store((push as f32).to_bits(), Ordering::Relaxed);
    *cur = kind.to_string();
}

/// Confere no proprio cliente se o jogador local esta mesmo montado num Jaeger do mod. Fora disso
/// o mod nao mexe em movimento, camera nem colisao.
fn refresh_riding(host: &mut dyn ClientHost) {
    let mut riding = None;
    if let Some(p) = host.local_player() {
        if let Some(v) = p.entity().vehicle(&*host) {
            if let Some(kind) = v.kind(&*host).and_then(|k| k.id(&*host)) {
                let kind = kind.to_string();
                if kind.starts_with("rim:") {
                    remember_push(&kind);
                    riding = Some(v.id());
                }
            }
        }
    }
    PILOTING.store(riding.is_some(), Ordering::Relaxed);
    let first = riding.filter(|_| host.camera_type().is_first_person());
    FIRST_PERSON_PILOT.store(first.unwrap_or(u32::MAX), Ordering::Relaxed);
}

pub struct ClientHandler;

impl IPayloadHandler for ClientHandler {
    fn handle(&self, payload: PayloadBytes, _ctx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        // O estado real vem de `refresh_riding` (jogador montado num Jaeger); o byte so avisa.
        let _ = payload;
        Ok(())
    }
}

#[derive(Default)]
pub struct ClientKeys {
    pub fwd: i8,
    pub strafe: i8,
    pub flags: u8,
    pub jump_prev: bool,
    pub events: Vec<u8>,
    pub last_sent: Option<(i8, i8, u8)>,
    pub idle_ticks: u32,
    /// Ticks desde o ultimo comando vindo do teclado fisico (evita contar duas vezes).
    pub since_attack: u32,
    pub since_use: u32,
    pub since_jump: u32,
    pub held: [bool; 3],
    pub repeat: [u32; 2],
    /// `PilotControls`: ticks com o pulo seguro (6 = pos-combustor), pos-combustor ligado e um
    /// toque no pulo visto entre dois ticks (`consumeClick`).
    pub jump_held: u32,
    pub burning: bool,
    pub jump_tapped: bool,
    /// Agachar (botao de toque do celular) segurado = defesa; dois toques rapidos = sair do Jaeger.
    pub sneak_prev: bool,
    pub sneak_brace: bool,
    pub since_sneak_up: u32,
    pub let_sneak: bool,
}

pub static CLIENT: Mutex<Option<ClientKeys>> = Mutex::new(None);

pub fn with_client<R>(f: impl FnOnce(&mut ClientKeys) -> R) -> R {
    let mut g = CLIENT.lock().unwrap();
    f(g.get_or_insert_with(ClientKeys::default))
}

/// Teclas do mod (id, tecla padrao). A ordem casa com `KEY_EVENTS`.
pub const KEYS: [(&str, &str); 7] = [
    ("slam", "key.keyboard.r"),
    ("special", "key.keyboard.z"),
    ("special_alt", "key.keyboard.x"),
    ("brace", "key.keyboard.c"),
    ("horn", "key.keyboard.v"),
    ("lights", "key.keyboard.g"),
    ("camera", "key.keyboard.b"),
];
const KEY_EVENTS: [u8; 7] = [SLAM, SPECIAL, SPECIAL_ALT, BRACE_START, HORN, LIGHTS, 255];

static MAPPINGS: Mutex<Vec<ModKeyMappingRef>> = Mutex::new(Vec::new());
static BRACE_HELD: AtomicBool = AtomicBool::new(false);
static VANILLA: Mutex<Vec<VanillaKeyMappingRef>> = Mutex::new(Vec::new());

fn dodge_for(fwd: i8, strafe: i8) -> u8 {
    if fwd < 0 {
        DODGE_BACK
    } else if fwd == 0 && strafe > 0 {
        DODGE_LEFT
    } else if fwd == 0 && strafe < 0 {
        DODGE_RIGHT
    } else {
        DASH
    }
}

/// Distancia da camera: so muda quando o jogador pilota um Jaeger.
/// Esconde o modelo do jogador? So o seu proprio, e so enquanto voce pilota um Jaeger.
pub fn hide_local_model(is_local: bool, piloting: bool) -> bool {
    is_local && piloting
}

/// Esconde mao e braco de 1a pessoa? So enquanto voce pilota.
pub fn hide_first_person_hand(piloting: bool) -> bool {
    piloting
}

pub fn is_piloting() -> bool {
    PILOTING.load(Ordering::Relaxed)
}

pub fn camera_distance_for(piloting: bool, current: f32) -> f32 {
    if piloting {
        crate::hud::camera_distance()
    } else {
        current
    }
}

/// Giro da camera em 3a pessoa: so mexe quando pilota e nao esta em 1a pessoa.
pub fn camera_yaw_for(piloting: bool, first_person: bool, yaw: f32) -> f32 {
    if piloting && !first_person {
        let mut y = yaw;
        crate::hud::camera_angles(&mut y);
        y
    } else {
        yaw
    }
}

/// Posicao da camera em 3a pessoa (por cima do ombro): so quando pilota.
pub fn camera_pos_for(piloting: bool, first_person: bool, pos: [f64; 3]) -> [f64; 3] {
    if piloting && !first_person {
        crate::hud::camera_shift(pos)
    } else {
        pos
    }
}

fn piloting() -> bool {
    PILOTING.load(Ordering::Relaxed)
}

/// WASD, correr e pulo: viram direcao, corrida e esquiva. O corpo do jogador nao anda sozinho.
pub fn on_movement(input: &mut MovementInput) {
    if !piloting() {
        return;
    }
    let k = input.key_presses;
    let sneak_braces = crate::config::get().sneak_braces;
    let pass_sneak = with_client(|c| {
        if !sneak_braces {
            return true;
        }
        if k.sneak && !c.sneak_prev {
            // Segundo toque logo depois do primeiro: deixa o agachar passar (desmonta).
            c.let_sneak = (1..8).contains(&c.since_sneak_up);
        }
        if !k.sneak && c.sneak_prev {
            // 0 = nunca soltou (o primeiro toque depois de montar nao desmonta).
            c.since_sneak_up = 1;
        }
        c.sneak_prev = k.sneak;
        if !k.sneak {
            c.let_sneak = false;
        }
        c.sneak_brace = k.sneak && !c.let_sneak;
        c.let_sneak
    });
    if !pass_sneak {
        input.key_presses.sneak = false;
    }
    let fwd = k.forward as i8 - k.backward as i8;
    let strafe = k.left as i8 - k.right as i8;
    with_client(|c| {
        c.fwd = fwd;
        c.strafe = strafe;
        c.flags = if k.sprint { FLAG_SPRINT } else { 0 };
        if k.jump && !c.jump_prev {
            c.since_jump = 0;
            c.jump_tapped = true;
        }
        c.jump_prev = k.jump;
    });
    input.move_vector = [0.0, 0.0];
    input.key_presses.jump = false;
    input.key_presses.forward = false;
    input.key_presses.backward = false;
    input.key_presses.left = false;
    input.key_presses.right = false;
}

/// Clique esquerdo = soco, direito = arma. Retorna true para descartar o clique do jogo.
pub fn on_key(mapping: &str, pressed: bool) -> bool {
    if !piloting() || !pressed {
        return false;
    }
    let ev = match mapping {
        "key.attack" => PUNCH,
        "key.use" => WEAPON,
        _ => return false,
    };
    with_client(|c| {
        if c.events.len() < 16 {
            c.events.push(ev);
        }
        if ev == PUNCH {
            c.since_attack = 0;
        } else {
            c.since_use = 0;
        }
    });
    true
}

/// Teclas do mod e envio ao servidor (muda, tem comando, ou a cada meio segundo).
pub fn on_tick(host: &mut dyn ClientHost) {
    refresh_riding(host);
    if !piloting() {
        let was = with_client(|c| {
            let was = c.last_sent.is_some();
            *c = ClientKeys::default();
            was
        });
        BRACE_HELD.store(false, Ordering::Relaxed);
        if was {
            let _ = host.send_payload_to_server(&PayloadId(CHANNEL.into()), PayloadBytes(encode(0, 0, 0, &[BRACE_STOP])));
        }
        return;
    }
    let mut maps = MAPPINGS.lock().unwrap();
    if maps.is_empty() {
        for (id, _) in KEYS {
            if let Ok(m) = host.mod_key_mapping("rim", id) {
                maps.push(m);
            }
        }
        if maps.len() != KEYS.len() {
            maps.clear();
        }
    }
    let maps: Vec<ModKeyMappingRef> = maps.clone();
    let mut evs: Vec<u8> = Vec::new();
    for (i, m) in maps.iter().enumerate() {
        if KEY_EVENTS[i] == BRACE_START {
            let down = m.is_down(host).unwrap_or(false) || with_client(|c| c.sneak_brace);
            let was = BRACE_HELD.swap(down, Ordering::Relaxed);
            if down && !was {
                evs.push(BRACE_START);
            } else if !down && was {
                evs.push(BRACE_STOP);
            }
        } else if KEY_EVENTS[i] == 255 {
            if m.consume_click(host).unwrap_or(false) {
                if host.camera_type().is_first_person() {
                    host.set_camera_type(mod_api::CameraType::ThirdPersonBack);
                } else {
                    crate::hud::cycle_camera();
                }
            }
        } else if m.consume_click(host).unwrap_or(false) {
            evs.push(KEY_EVENTS[i]);
        }
    }
    // Botoes da tela do celular (e do teclado) pelo estado logico: ataque, uso e pulo.
    let held: [bool; 3] = {
        let mut v = VANILLA.lock().unwrap();
        if v.is_empty() {
            for name in ["key.attack", "key.use", "key.jump"] {
                if let Ok(m) = host.vanilla_key_mapping(name) {
                    v.push(m);
                }
            }
            if v.len() != 3 {
                v.clear();
            }
        }
        let mut h = [false; 3];
        for (i, m) in v.iter().enumerate() {
            h[i] = m.is_down(host).unwrap_or(false);
        }
        h
    };
    let msg = with_client(|c| {
        c.events.extend(evs);
        c.since_attack += 1;
        c.since_use += 1;
        c.since_jump += 1;
        if c.since_sneak_up > 0 {
            c.since_sneak_up = c.since_sneak_up.saturating_add(1);
        }
        for i in 0..2 {
            if held[i] {
                c.repeat[i] += 1;
            } else {
                c.repeat[i] = 0;
            }
        }
        let fresh = |h: bool, was: bool| h && !was;
        if (fresh(held[0], c.held[0]) || (held[0] && c.repeat[0] >= 14)) && c.since_attack > 3 && c.events.len() < 16 {
            c.events.push(PUNCH);
            c.repeat[0] = 1;
        }
        if (fresh(held[1], c.held[1]) || (held[1] && c.repeat[1] >= 14)) && c.since_use > 3 && c.events.len() < 16 {
            c.events.push(WEAPON);
            c.repeat[1] = 1;
        }
        // Pulo (tecla ou botao de toque): segurar 6 ticks liga o pos-combustor; soltar antes
        // disso esquiva (`PilotControls` do original).
        let jump = held[2] || c.jump_prev;
        let pressed = std::mem::take(&mut c.jump_tapped) || fresh(held[2], c.held[2]);
        if jump {
            c.jump_held += 1;
            if c.jump_held == 6 {
                c.burning = true;
                c.events.push(AFTERBURNER_START);
            }
        } else {
            if c.burning {
                c.burning = false;
                c.events.push(AFTERBURNER_STOP);
            } else if (c.jump_held > 0 || pressed) && c.jump_held < 6 && c.events.len() < 16 {
                c.events.push(dodge_for(c.fwd, c.strafe));
            }
            c.jump_held = 0;
        }
        c.held = held;
        let cur = (c.fwd, c.strafe, c.flags);
        c.idle_ticks += 1;
        if c.last_sent != Some(cur) || !c.events.is_empty() || c.idle_ticks >= 10 {
            c.last_sent = Some(cur);
            c.idle_ticks = 0;
            let ev = std::mem::take(&mut c.events);
            Some((cur, ev))
        } else {
            None
        }
    });
    // Em 3a pessoa vai junto a camera: a mira e os tiros saem do centro da tela.
    let cam = if host.camera_type().is_first_person() {
        None
    } else {
        match (*CAM_POS.lock().unwrap(), *CAM_ROT.lock().unwrap()) {
            (Some(p), Some((y, x))) => Some((p, y, x)),
            _ => None,
        }
    };
    let msg = match (msg, cam) {
        (Some(m), _) => Some(m),
        // A camera muda sem tecla nenhuma: manda a cada 2 ticks enquanto mira em 3a pessoa.
        (None, Some(_)) if with_client(|c| c.idle_ticks % 2 == 0) => {
            let cur = with_client(|c| c.last_sent).unwrap_or((0, 0, 0));
            Some((cur, Vec::new()))
        }
        _ => None,
    };
    if let Some((cur, ev)) = msg {
        let bytes = match cam {
            Some(c) => encode_with_camera(cur.0, cur.1, cur.2, &ev, c),
            None => encode(cur.0, cur.1, cur.2, &ev),
        };
        let _ = host.send_payload_to_server(&PayloadId(CHANNEL.into()), PayloadBytes(bytes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::MovementKeys;
    use std::sync::Mutex as StdMutex;

    /// Os testes mexem em estado global (PILOTING, camera): rodam um de cada vez.
    static SERIAL: StdMutex<()> = StdMutex::new(());

    fn keys(forward: bool, backward: bool, left: bool, right: bool, jump: bool, sprint: bool) -> MovementInput {
        MovementInput {
            move_vector: [if left { 1.0 } else if right { -1.0 } else { 0.0 }, if forward { 1.0 } else if backward { -1.0 } else { 0.0 }],
            key_presses: MovementKeys { forward, backward, left, right, jump, sneak: false, sprint },
        }
    }

    #[test]
    fn camera_vai_no_pacote() {
        let b = encode_with_camera(1, -1, FLAG_SPRINT, &[PUNCH, WEAPON], ([10.5, 80.25, -3.0], 45.0, -12.5));
        let m = decode(&b).unwrap();
        assert_eq!((m.fwd, m.strafe, m.flags, m.events.clone()), (1, -1, FLAG_SPRINT, vec![PUNCH, WEAPON]));
        assert_eq!(m.camera, Some(([10.5, 80.25, -3.0], 45.0, -12.5)));
        assert_eq!(decode(&encode(0, 0, 0, &[])).unwrap().camera, None);
    }

    #[test]
    fn agachar_segurado_defende_e_dois_toques_saem() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        PILOTING.store(true, Ordering::Relaxed);
        with_client(|c| *c = ClientKeys::default());
        let sneak = |down: bool| {
            let mut i = keys(false, false, false, false, false, false);
            i.key_presses.sneak = down;
            on_movement(&mut i);
            with_client(|c| {
                if c.since_sneak_up > 0 {
                    c.since_sneak_up += 1;
                }
            });
            i.key_presses.sneak
        };
        // Primeiro toque: defesa, sem desmontar.
        assert!(!sneak(true));
        assert!(with_client(|c| c.sneak_brace));
        assert!(!sneak(true));
        assert!(!sneak(false));
        assert!(!with_client(|c| c.sneak_brace));
        // Segundo toque logo depois: passa (desmonta).
        assert!(sneak(true));
        assert!(!with_client(|c| c.sneak_brace));
        assert!(!sneak(false));
        // Um toque bem depois volta a ser defesa.
        for _ in 0..20 {
            sneak(false);
        }
        assert!(!sneak(true));
        assert!(with_client(|c| c.sneak_brace));
        PILOTING.store(false, Ordering::Relaxed);
        with_client(|c| *c = ClientKeys::default());
    }

    #[test]
    fn jogador_livre_nada_muda_fora_do_jaeger() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        PILOTING.store(false, Ordering::Relaxed);
        with_client(|c| *c = ClientKeys::default());
        // Movimento: todas as combinacoes de teclas voltam identicas.
        for bits in 0..64u32 {
            let original = keys(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0, bits & 16 != 0, bits & 32 != 0);
            let mut input = original;
            on_movement(&mut input);
            assert_eq!(input, original, "tecla {bits:06b} alterada");
        }
        // Cliques de ataque/uso passam para o jogo.
        assert!(!on_key("key.attack", true));
        assert!(!on_key("key.use", true));
        assert!(!on_key("key.attack", false));
        with_client(|c| assert!(c.events.is_empty() && c.fwd == 0 && c.strafe == 0));
        // Camera: distancia, giro e posicao ficam como o jogo mandou (1a e 3a pessoa).
        for fp in [true, false] {
            assert_eq!(camera_distance_for(false, 4.0), 4.0);
            assert_eq!(camera_yaw_for(false, fp, 123.5), 123.5);
            assert_eq!(camera_pos_for(false, fp, [10.0, 70.5, -3.25]), [10.0, 70.5, -3.25]);
        }
        assert_eq!(first_person_push(), first_person_push());
        assert!(!is_piloting());
    }

    #[test]
    fn piloto_so_muda_quando_monta_no_jaeger() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        PILOTING.store(true, Ordering::Relaxed);
        with_client(|c| *c = ClientKeys::default());
        let mut input = keys(true, false, false, false, false, true);
        on_movement(&mut input);
        assert_eq!(input.move_vector, [0.0, 0.0]);
        assert!(!input.key_presses.forward);
        assert!(on_key("key.attack", true));
        // 3a pessoa muda; 1a pessoa nao mexe no giro.
        assert_ne!(camera_distance_for(true, 4.0), 4.0);
        assert_eq!(camera_yaw_for(true, true, 10.0), 10.0);
        assert_ne!(camera_pos_for(true, false, [0.0, 70.0, 0.0]), [0.0, 70.0, 0.0]);
        assert_eq!(camera_pos_for(true, true, [0.0, 70.0, 0.0]), [0.0, 70.0, 0.0]);
        PILOTING.store(false, Ordering::Relaxed);
        with_client(|c| *c = ClientKeys::default());
        let mut input = keys(true, false, false, false, false, false);
        let original = input;
        on_movement(&mut input);
        assert_eq!(input, original, "ao descer do Jaeger o controle voltou ao normal");
    }

    #[test]
    fn pacote_ida_e_volta() {
        let b = encode(1, -1, FLAG_SPRINT, &[PUNCH, SLAM]);
        let d = decode(&b).unwrap();
        assert_eq!((d.fwd, d.strafe, d.flags, d.events), (1, -1, FLAG_SPRINT, vec![PUNCH, SLAM]));
        assert!(decode(&[0, 0]).is_none());
    }

    #[test]
    fn modelo_e_mao_so_somem_dentro_do_jaeger() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        // Jogador livre: nada some, nem o seu modelo nem a mao.
        assert!(!hide_local_model(true, false));
        assert!(!hide_local_model(false, false));
        assert!(!hide_first_person_hand(false));
        // Pilotando: some o seu modelo, nunca o dos outros jogadores.
        assert!(hide_local_model(true, true));
        assert!(!hide_local_model(false, true));
        assert!(hide_first_person_hand(true));
    }
}
