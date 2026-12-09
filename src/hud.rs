//! HUD e camera do piloto, como no original: painel do casco/reator/velocidade a esquerda,
//! painel de habilidades (tecla, nome, recarga) a direita, avisos no centro, moldura da cabine
//! em primeira pessoa e camera de terceira pessoa distante, por cima do ombro.
//!
//! O servidor manda o estado do Jaeger pelo canal `rim:hud` (a cada poucos ticks); o cliente
//! guarda e desenha numa camada de HUD.

use crate::stats;
use mod_api::{
    ClientHost, DrawContext, IPayloadContext, IPayloadHandler, PayloadBytes, PayloadHandleError,
};
use std::sync::Mutex;
use std::time::Instant;

pub const CHANNEL: &str = "rim:hud";

// Cores do original (ARGB inteiros do Java).
const CYAN: u32 = -11149057i32 as u32;
const AMBER: u32 = -19641i32 as u32;
const RED: u32 = -49088i32 as u32;
const LABEL: u32 = -4663072i32 as u32;
const MUTED: u32 = -8410952i32 as u32;
const PANEL: u32 = 1879446040u32;
const TRACK: u32 = -1441980376i32 as u32;
const CHIP: u32 = -871555032i32 as u32;
const WHITE: u32 = 0xFFFF_FFFF;
const GREEN: u32 = -9633910i32 as u32;
const BLUE: u32 = -6629121i32 as u32;

#[derive(Clone, Copy, Default, Debug)]
pub struct HudData {
    pub variant: u8,
    pub emp: bool,
    pub bracing: bool,
    pub assembling: bool,
    pub powered: bool,
    pub combo: u8,
    /// Recarga restante (0..255) de: soco, pisao, arma, especial, esquiva, buzina.
    pub cds: [u8; 6],
    pub health: f32,
    pub energy: f32,
    pub speed: f32,
    pub top: f32,
    pub momentum: f32,
    pub yaw: f32,
    /// Tremor de tela (0..255) e contador do tremor (muda a cada impacto novo).
    pub shake: u8,
    pub shake_seq: u8,
    /// Ticks ate o proximo golpe de Kaiju no piloto (0 = nenhum aviso).
    pub warn: u8,
    /// Ticks restantes da janela de contra-ataque critico (0 = fechada).
    pub counter: u8,
    /// Janela de parry aberta: a defesa acabou de ser ativada.
    pub parry: bool,
    /// Mensagem do visor (`weapons::MSGS`) e contador.
    pub msg: u8,
    pub msg_seq: u8,
    /// Agarrao: socos precisos, dados, ticks ate soltar, braco em risco.
    pub grip_need: u8,
    pub grip_count: u8,
    pub grip_left: u8,
    pub grip_arm: bool,
    /// Braco esquerdo arrancado.
    pub armless: bool,
    /// Pos-combustor: combustivel (0..255 do tanque) e ligado.
    pub fuel: u8,
    pub burning: bool,
    /// Duracao total do aviso de golpe (`cueTicks`), golpe vindo de tras (`cueBehind`) e brilho
    /// do parry recem-feito (`parryTime`, ticks restantes).
    pub warn_len: u8,
    pub behind: bool,
    pub parried: u8,
    /// Niveis das melhorias de blindagem e reator (o casco e a energia maximos crescem).
    pub armor_up: u8,
    pub reactor_up: u8,
}

pub fn encode(d: &HudData) -> Vec<u8> {
    let mut v = vec![
        d.variant,
        d.emp as u8
            | (d.bracing as u8) << 1
            | (d.assembling as u8) << 2
            | (d.powered as u8) << 3
            | (d.parry as u8) << 4
            | (d.behind as u8) << 5,
        d.combo,
    ];
    v.extend(d.cds);
    for f in [d.health, d.energy, d.speed, d.top, d.momentum, d.yaw] {
        v.extend(f.to_le_bytes());
    }
    v.extend([d.shake, d.shake_seq, d.warn, d.counter]);
    v.extend([d.msg, d.msg_seq, d.grip_need, d.grip_count, d.grip_left, d.grip_arm as u8 | (d.armless as u8) << 1 | (d.burning as u8) << 2, d.fuel, d.warn_len, d.parried, d.armor_up, d.reactor_up]);
    v
}

pub fn decode(b: &[u8]) -> Option<HudData> {
    if b.len() < 9 + 24 {
        return None;
    }
    let f = |i: usize| f32::from_le_bytes([b[9 + i * 4], b[10 + i * 4], b[11 + i * 4], b[12 + i * 4]]);
    let mut cds = [0u8; 6];
    cds.copy_from_slice(&b[3..9]);
    let extra = |i: usize| b.get(9 + 24 + i).copied().unwrap_or(0);
    Some(HudData {
        variant: b[0],
        emp: b[1] & 1 != 0,
        bracing: b[1] & 2 != 0,
        assembling: b[1] & 4 != 0,
        powered: b[1] & 8 != 0,
        combo: b[2],
        cds,
        health: f(0),
        energy: f(1),
        speed: f(2),
        top: f(3),
        momentum: f(4),
        yaw: f(5),
        shake: extra(0),
        shake_seq: extra(1),
        warn: extra(2),
        counter: extra(3),
        parry: b[1] & 16 != 0,
        msg: extra(4),
        msg_seq: extra(5),
        grip_need: extra(6),
        grip_count: extra(7),
        grip_left: extra(8),
        grip_arm: extra(9) & 1 != 0,
        armless: extra(9) & 2 != 0,
        burning: extra(9) & 4 != 0,
        fuel: if b.len() > 9 + 24 + 10 { extra(10) } else { 255 },
        warn_len: extra(11),
        behind: b[1] & 32 != 0,
        parried: extra(12),
        armor_up: extra(13),
        reactor_up: extra(14),
    })
}

struct Shared {
    data: Option<(HudData, Instant)>,
    camera_choice: f64,
    camera_msg: Option<Instant>,
    yaw: f32,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { data: None, camera_choice: 0.0, camera_msg: None, yaw: 0.0 });
static START: Mutex<Option<Instant>> = Mutex::new(None);

/// Cliente: recebe o estado do HUD.
pub struct HudHandler;

impl IPayloadHandler for HudHandler {
    fn handle(&self, payload: PayloadBytes, _ctx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        if let Some(d) = decode(&payload.0) {
            SHARED.lock().unwrap().data = Some((d, Instant::now()));
            note_shake(d.shake_seq, d.shake as f32 / 255.0);
            note_msg(d.msg_seq, d.msg);
        }
        Ok(())
    }
}

// ---- tremor de tela dos impactos -----------------------------------------------------------------
// Separado do balanco de andar (`sway`): so existe durante alguns ticks depois de um golpe.

struct ShakeState {
    seq: Option<u8>,
    amp: f32,
    at: Option<Instant>,
}

static SHAKE: Mutex<ShakeState> = Mutex::new(ShakeState { seq: None, amp: 0.0, at: None });

/// Duracao (em ticks) de um tremor de amplitude `amp` (0..1): golpe leve ~10, pisao ~26.
pub(crate) fn shake_duration(amp: f32) -> f32 {
    10.0 + amp.clamp(0.0, 1.0) * 16.0
}

/// Deslocamento do tremor `age` ticks depois do impacto: (rolagem em radianos, x, y em blocos).
/// `None` quando acabou ou a escala e zero.
pub(crate) fn shake_for(amp: f32, age: f32, scale: f32) -> Option<(f32, f32, f32)> {
    let amp = amp.clamp(0.0, 1.0);
    let dur = shake_duration(amp);
    if amp <= 0.0 || scale <= 0.0 || age < 0.0 || age >= dur {
        return None;
    }
    let k = amp * scale * (1.0 - age / dur).powi(2);
    Some(((age * 2.7).sin() * 0.030 * k, (age * 3.1).sin() * 0.10 * k, (age * 4.3).cos() * 0.16 * k))
}

/// Chamado a cada pacote do HUD: um contador novo e um impacto novo.
pub(crate) fn note_shake(seq: u8, amp: f32) {
    let mut s = SHAKE.lock().unwrap();
    let first = s.seq.is_none();
    let changed = s.seq != Some(seq);
    s.seq = Some(seq);
    if first || !changed || amp <= 0.0 {
        return;
    }
    let now = Instant::now();
    let left = match s.at {
        Some(at) => {
            let age = at.elapsed().as_millis() as f32 / 50.0;
            let dur = shake_duration(s.amp);
            if age < dur { s.amp * (1.0 - age / dur).powi(2) } else { 0.0 }
        }
        None => 0.0,
    };
    s.amp = amp.max(left);
    s.at = Some(now);
}

// ---- mensagens do visor (as frases do original: "TARGET LOCKED: FIRING", "TORN FREE"...) ------------

struct MsgState {
    seq: Option<u8>,
    msg: u8,
    at: Option<Instant>,
}

static MSG: Mutex<MsgState> = Mutex::new(MsgState { seq: None, msg: 0, at: None });

/// Quanto tempo (ms) a mensagem fica no visor.
pub(crate) const MSG_MS: u128 = 2500;

/// Chamado a cada pacote: contador novo = mensagem nova.
pub(crate) fn note_msg(seq: u8, msg: u8) {
    let mut m = MSG.lock().unwrap();
    let first = m.seq.is_none();
    if m.seq == Some(seq) {
        return;
    }
    m.seq = Some(seq);
    if first || msg == 0 {
        return;
    }
    m.msg = msg;
    m.at = Some(Instant::now());
}

/// Mensagem ainda visivel: (texto, cor).
fn current_msg() -> Option<(&'static str, u32)> {
    let m = MSG.lock().unwrap();
    let at = m.at?;
    if at.elapsed().as_millis() >= MSG_MS {
        return None;
    }
    let (text, c) = crate::weapons::MSGS.get(m.msg as usize)?;
    if text.is_empty() {
        return None;
    }
    Some((text, msg_color(*c)))
}

fn msg_color(c: u8) -> u32 {
    match c {
        0 => AMBER,
        1 => RED,
        2 => MUTED,
        _ => CYAN,
    }
}

/// Faiscas na cabine com o casco critico: pontos que piscam nos cantos (deterministico).
pub(crate) fn cockpit_sparks(w: f32, h: f32, t: f32) -> Vec<[f32; 4]> {
    let mut out = Vec::new();
    let frame = (t * 2.0) as i32;
    for i in 0..10 {
        let k = hash(frame, i, 7);
        if k % 3 != 0 {
            continue;
        }
        let left = i % 2 == 0;
        let x = if left { (k % 60) as f32 + 4.0 } else { w - 4.0 - (k % 60) as f32 };
        let y = (hash(i, frame, 3).rem_euclid(1000) as f32 / 1000.0) * h * 0.6 + h * 0.08;
        let s = 1.0 + (k % 3) as f32;
        out.push([x, y, x + s, y + s]);
    }
    out
}

/// Tremor atual da camera do piloto (somado ao balanco, sem mexer nele).
pub fn shake() -> Option<(f32, f32, f32)> {
    if !crate::pilot::PILOTING.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let s = SHAKE.lock().unwrap();
    let at = s.at?;
    shake_for(s.amp, at.elapsed().as_millis() as f32 / 50.0, crate::config::get().screen_shake)
}

fn current() -> Option<HudData> {
    let s = SHARED.lock().unwrap();
    s.data.filter(|(_, at)| at.elapsed().as_millis() < 2000).map(|(d, _)| d)
}

pub(crate) fn ticks() -> f32 {
    let mut g = START.lock().unwrap();
    let start = *g.get_or_insert_with(Instant::now);
    start.elapsed().as_millis() as f32 / 50.0
}

// ---- camera -----------------------------------------------------------------------------------

const CAMERA_DISTANCES: [f64; 5] = [8.0, 12.0, 18.0, 28.0, 40.0];
const DEFAULT_DISTANCE: f64 = 12.0;
/// Fator da camera dos gigantes (`GiantDirector.zoom`).
const ZOOM: f64 = 0.55;

fn chosen() -> f64 {
    let c = SHARED.lock().unwrap().camera_choice;
    if c > 0.0 { c } else { DEFAULT_DISTANCE }
}

/// Distancia final da camera de terceira pessoa.
pub fn camera_distance() -> f32 {
    (chosen() * stats::JAEGER_K as f64 * ZOOM) as f32
}

/// Passa para a proxima distancia (8, 12, 18, 28, 40) e avisa na tela.
pub fn cycle_camera() -> i64 {
    let mut s = SHARED.lock().unwrap();
    let now = if s.camera_choice > 0.0 { s.camera_choice } else { DEFAULT_DISTANCE };
    let mut next = CAMERA_DISTANCES[0];
    for d in CAMERA_DISTANCES {
        if d > now + 0.01 {
            next = d;
            break;
        }
    }
    s.camera_choice = next;
    s.camera_msg = Some(Instant::now());
    (next * stats::JAEGER_K as f64 * ZOOM).round() as i64
}

fn shoulder(distance: f64) -> f64 {
    20.0 + distance * 0.5
}

fn turn_in(distance: f64) -> f32 {
    shoulder(distance).atan2(distance + 60.0).to_degrees() as f32
}

/// Gira a camera para dentro (o Jaeger fica de lado, como no original).
pub fn camera_angles(yaw: &mut f32) {
    SHARED.lock().unwrap().yaw = *yaw;
    *yaw -= turn_in(camera_distance() as f64);
}

/// Desloca a camera para o lado (por cima do ombro).
pub fn camera_shift(pos: [f64; 3]) -> [f64; 3] {
    let d = camera_distance() as f64;
    let side = shoulder(d);
    let a = (SHARED.lock().unwrap().yaw as f64).to_radians();
    [pos[0] - a.cos() * side, pos[1], pos[2] - a.sin() * side]
}

// ---- desenho ----------------------------------------------------------------------------------

fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 4] {
    [x0, y0, x1 - x0, y1 - y0]
}

fn fill(d: &mut dyn DrawContext, x0: f32, y0: f32, x1: f32, y1: f32, c: u32) {
    if x1 > x0 && y1 > y0 {
        d.fill(r(x0, y0, x1, y1), c);
    }
}

fn grad(d: &mut dyn DrawContext, x0: f32, y0: f32, x1: f32, y1: f32, top: u32, bottom: u32) {
    if x1 > x0 && y1 > y0 {
        d.fill_gradient(r(x0, y0, x1, y1), top, bottom);
    }
}

fn text(d: &mut dyn DrawContext, s: &str, x: f32, y: f32, c: u32, shadow: bool) {
    d.text(s, [x, y], c, shadow);
}

fn centered(d: &mut dyn DrawContext, s: &str, cx: f32, y: f32, c: u32) {
    let w = d.text_width(s);
    d.text(s, [cx - w / 2.0, y], c, true);
}

fn plated(d: &mut dyn DrawContext, s: &str, cx: f32, y: f32, c: u32) {
    let half = d.text_width(s) / 2.0 + 4.0;
    fill(d, cx - half, y - 2.0, cx + half, y + 10.0, -1728053248i32 as u32);
    centered(d, s, cx, y, c);
}

fn variant_name(id: &str) -> (&'static str, u32) {
    match id {
        "gipsy_danger" => ("Gipsy Danger", 3),
        "striker_eureka" => ("Striker Eureka", 5),
        "crimson_typhoon" => ("Crimson Typhoon", 4),
        "cherno_alpha" => ("Cherno Alpha", 1),
        "coyote_tango" => ("Coyote Tango", 1),
        "horizon_brave" => ("Horizon Brave", 1),
        _ => ("Jaeger", 1),
    }
}

fn weapon_name(id: &str) -> &'static str {
    match crate::jaeger::variant(id).weapon {
        crate::jaeger::Weapon::PlasmaCannon => "Plasma Caster",
        crate::jaeger::Weapon::MissileSalvo => "Missile Salvo",
        crate::jaeger::Weapon::Incinerator => "Incinerators",
        crate::jaeger::Weapon::ArcCannon => "Arc Cannon",
        crate::jaeger::Weapon::PlasmaRepeater => "Repeaters",
        crate::jaeger::Weapon::Harpoon => "Harpoon",
    }
}

fn special_name(s: crate::jaeger::Special) -> &'static str {
    use crate::jaeger::Special::*;
    match s {
        ElbowRocket => "Elbow Rocket",
        StingBlades => "Sting Blades",
        Thundercloud => "Thundercloud",
        TeslaFist => "Tesla Fist",
        IonCannon => "Ion Cannon",
        ChainSword => "Chain Sword",
        DrillFist => "Drill Fists",
    }
}

struct Ability {
    key: String,
    name: String,
    cooldown: f32,
    affordable: bool,
    extra: String,
}

fn key_label(host: &dyn ClientHost, id: &str, fallback: &str) -> String {
    let Ok(m) = host.mod_key_mapping("rim", id) else { return fallback.to_string() };
    let name = match m.binding(host) {
        Ok((name, _)) => name.to_string(),
        Err(_) => return fallback.to_string(),
    };
    pretty_key(&name)
}

fn pretty_key(name: &str) -> String {
    match name {
        "key.mouse.left" => "LMB".into(),
        "key.mouse.right" => "RMB".into(),
        "key.mouse.middle" => "MMB".into(),
        "key.keyboard.space" => "SPC".into(),
        "key.keyboard.left.shift" => "SHFT".into(),
        "key.keyboard.left.control" => "CTRL".into(),
        "key.keyboard.left.alt" => "ALT".into(),
        "key.keyboard.unknown" => "-".into(),
        other => {
            let tail = other.rsplit('.').next().unwrap_or(other).to_uppercase();
            tail.chars().take(5).collect()
        }
    }
}

fn abilities(host: &dyn ClientHost, id: &str, d: &HudData) -> Vec<Ability> {
    let v = crate::jaeger::variant(id);
    let frac = |i: usize| d.cds[i] as f32 / 255.0;
    let mut out = Vec::new();
    let combo: String = (0..3).map(|i| if i < d.combo { '\u{25cf}' } else { '\u{25cb}' }).collect();
    out.push(Ability { key: "LMB".into(), name: "Punch".into(), cooldown: frac(0), affordable: true, extra: combo });
    out.push(Ability { key: "RMB".into(), name: weapon_name(id).into(), cooldown: frac(2), affordable: d.energy >= v.weapon.energy(), extra: String::new() });
    out.push(Ability { key: key_label(host, "slam", "R"), name: "Ground Slam".into(), cooldown: frac(1), affordable: d.energy >= crate::jaeger::slam_energy(), extra: String::new() });
    out.push(Ability { key: key_label(host, "special", "Z"), name: special_name(v.special).into(), cooldown: frac(3), affordable: d.energy >= v.special.energy(), extra: String::new() });
    if let Some(alt) = v.alt {
        out.push(Ability { key: key_label(host, "special_alt", "X"), name: special_name(alt).into(), cooldown: frac(3), affordable: d.energy >= alt.energy(), extra: String::new() });
    }
    out.push(Ability { key: "SPC".into(), name: "Dodge (tap)".into(), cooldown: frac(4), affordable: d.energy >= crate::jaeger::dash_energy(), extra: String::new() });
    let fuel = d.fuel as f32 / 255.0;
    out.push(Ability { key: "SPC".into(), name: "Afterburner (hold)".into(), cooldown: 1.0 - fuel, affordable: fuel > 0.15, extra: if d.burning { "\u{25cf}".into() } else { String::new() } });
    out.push(Ability { key: key_label(host, "brace", "C"), name: "Brace / Parry".into(), cooldown: 0.0, affordable: true, extra: if d.bracing { "\u{25cf}".into() } else { String::new() } });
    out
}

fn chip_width(dc: &dyn DrawContext, list: &[Ability]) -> f32 {
    list.iter().fold(20.0f32, |w, a| w.max(dc.text_width(&a.key) + 6.0))
}

fn systems_width(dc: &dyn DrawContext, list: &[Ability]) -> f32 {
    let chip = chip_width(dc, list);
    let mut w = dc.text_width("DRIFT STABLE") + 6.0;
    for a in list {
        let extra = if a.extra.is_empty() { 0.0 } else { dc.text_width(&a.extra) + 3.0 };
        w = w.max(extra + dc.text_width(&a.name) + 4.0 + chip);
    }
    w + 8.0 + 2.0
}

fn systems_height(rows: usize) -> f32 {
    16.0 + rows as f32 * 11.0 + 4.0 - 2.0
}

fn vitals_width(dc: &dyn DrawContext, name: &str, mark: &str) -> f32 {
    (dc.text_width(name) + 8.0 + dc.text_width(mark) + 8.0 + 2.0).max(100.0)
}

fn frame(d: &mut dyn DrawContext, x: f32, width: f32, height: f32, right_edge: bool) {
    fill(d, x, 0.0, x + width, height, PANEL);
    let ex = if right_edge { x + width - 1.0 } else { x };
    fill(d, ex, 0.0, ex + 1.0, height, CYAN);
    let tx = if right_edge { ex - 6.0 } else { ex + 1.0 };
    fill(d, tx, 0.0, tx + 6.0, 1.0, CYAN);
    fill(d, tx, height - 1.0, tx + 6.0, height, CYAN);
}

fn stat(d: &mut dyn DrawContext, x: f32, y: f32, width: f32, label: &str, value: &str, fraction: f32, color: u32) {
    text(d, label, x, y, LABEL, true);
    let vw = d.text_width(value);
    text(d, value, x + width - vw, y, WHITE, true);
    let by = y + 10.0;
    fill(d, x, by, x + width, by + 2.0, TRACK);
    fill(d, x, by, x + width * fraction.clamp(0.0, 1.0), by + 2.0, color);
    for i in 1..10 {
        let sx = x + (i as f32) * width / 10.0;
        fill(d, sx, by, sx + 1.0, by + 2.0, -1728053248i32 as u32);
    }
}

#[allow(clippy::too_many_arguments)]
fn vitals(d: &mut dyn DrawContext, ox: f32, oy: f32, id: &str, data: &HudData, hull: f32, energy: f32, blink: bool, framed: bool, max_health: f32) {
    let (name, mark_n) = variant_name(id);
    let mark = format!("MK-{mark_n}");
    let width = vitals_width(d, name, &mark);
    if framed {
        let (px, py) = (ox, oy);
        fill(d, px, py, px + width, py + 60.0, PANEL);
        fill(d, px, py, px + 1.0, py + 60.0, CYAN);
        fill(d, px + 1.0, py, px + 7.0, py + 1.0, CYAN);
        fill(d, px + 1.0, py + 59.0, px + 7.0, py + 60.0, CYAN);
    }
    let x = ox + 6.0;
    let inner = width - 6.0 - 4.0;
    let mut y = oy + 4.0;
    text(d, name, x, y, CYAN, true);
    let mw = d.text_width(&mark);
    text(d, &mark, x + inner - mw, y, MUTED, true);
    let hull_color = if hull < 0.25 { if blink { RED } else { AMBER } } else if hull < 0.5 { AMBER } else { GREEN };
    y += 12.0;
    stat(d, x, y, inner, "HULL", &format!("{}/{}", data.health.round() as i32, max_health.round() as i32), hull, hull_color);
    y += 14.0;
    stat(d, x, y, inner, "REACTOR", &format!("{}%", (energy * 100.0).round() as i32), energy, CYAN);
    y += 14.0;
    let kmh = (data.speed as f64 * 20.0 * 3.6).round() as i32;
    let speed_color = if data.speed > 1.3 { if blink { WHITE } else { AMBER } } else if data.momentum > 0.7 { AMBER } else { BLUE };
    stat(d, x, y, inner, "SPEED", &format!("{kmh} km/h"), data.speed / data.top.max(0.1), speed_color);
}

fn ability_row(d: &mut dyn DrawContext, right: f32, y: f32, chip_w: f32, a: &Ability) {
    let cooling = a.cooldown > 0.001;
    let ready = !cooling && a.affordable;
    let chip_x = right - chip_w;
    fill(d, chip_x, y - 1.0, right, y + 9.0, CHIP);
    let key_color = if ready { AMBER } else if cooling { -10066330i32 as u32 } else { RED };
    let kw = d.text_width(&a.key);
    text(d, &a.key, chip_x + (chip_w - kw + 1.0).floor() / 2.0, y, key_color, false);
    let name_right = chip_x - 4.0;
    let name_w = d.text_width(&a.name);
    let name_color = if ready { -2034440i32 as u32 } else if cooling { -8746352i32 as u32 } else { -4165520i32 as u32 };
    text(d, &a.name, name_right - name_w, y, name_color, true);
    if cooling {
        fill(d, name_right - name_w * a.cooldown, y + 9.0, name_right, y + 10.0, CYAN);
    }
    if !a.extra.is_empty() {
        let ew = d.text_width(&a.extra);
        text(d, &a.extra, name_right - name_w - 3.0 - ew, y, CYAN, true);
    }
}

// ---- moldura da cabine (primeira pessoa) -------------------------------------------------------

const FRAME_C: u32 = -15394273i32 as u32;
const FRAME_LIT: u32 = -14275019i32 as u32;
const EDGE: u32 = -12167583i32 as u32;
const SEAM: u32 = -16052719i32 as u32;
const SCREEN_TOP: u32 = -16114652i32 as u32;
const SCREEN_BOTTOM: u32 = -16578291i32 as u32;
const BEAT: [f32; 36] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.15, 0.25, 0.1, 0.0, -0.2, 1.0, -0.7, 0.1, 0.0, 0.0, 0.0, 0.2, 0.3, 0.2, 0.0,
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
];

fn pod_side(w: f32) -> f32 {
    (w / 22.0).floor().max(14.0)
}

fn pod_bottom(h: f32) -> f32 {
    (h / 8.0).floor().max(36.0)
}

fn hash(a: i32, b: i32, c: i32) -> i32 {
    let mut n = a.wrapping_mul(734287).wrapping_add(b.wrapping_mul(912931)).wrapping_add(c.wrapping_mul(438289));
    n ^= ((n as u32) >> 13) as i32;
    n = n.wrapping_mul(1540483477);
    (n ^ (((n as u32) >> 15) as i32)) & i32::MAX
}

fn light(d: &mut dyn DrawContext, x: f32, y: f32, rgb: u32, brightness: f32) {
    let a = (brightness.clamp(0.0, 1.0) * 255.0) as u32;
    fill(d, x - 1.0, y - 1.0, x + 3.0, y + 3.0, (a / 4) << 24 | rgb);
    fill(d, x, y, x + 2.0, y + 2.0, a << 24 | rgb);
}

fn glare(d: &mut dyn DrawContext, x0: f32, y0: f32, length: f32, argb: u32) {
    let mut i = 0.0;
    while i < length {
        let x = x0 + i * 0.6;
        fill(d, x, y0 + i, x + 10.0, y0 + i + 2.0, argb);
        i += 2.0;
    }
}

fn handshake_width(w: f32) -> f32 {
    (w / 4.0).floor().min(130.0)
}

fn pod(d: &mut dyn DrawContext, w: f32, h: f32, reactor: u32, t: f32, hull: f32) {
    let side = pod_side(w);
    let top = (h / 14.0).floor().max(10.0);
    let bottom = pod_bottom(h);
    let cut = (w.min(h) / 7.0).floor().max(16.0);
    grad(d, side, top, w - side, top + (h / 6.0).floor(), 709533912, 4890840);
    grad(d, side, h - bottom - (h / 6.0).floor(), w - side, h - bottom, 4890840, 575316184);
    glare(d, (w * 0.22).floor(), top + 6.0, (h * 0.42).floor(), 0x0FFF_FFFF);
    glare(d, (w * 0.28).floor(), top + 4.0, (h * 0.26).floor(), 0x0AFF_FFFF);
    fill(d, 0.0, 0.0, w, top, FRAME_C);
    fill(d, 0.0, top, side, h - bottom, FRAME_C);
    fill(d, w - side, top, w, h - bottom, FRAME_C);
    fill(d, 0.0, h - bottom, w, h, FRAME_C);
    let step = 2.0;
    let mut i2 = 0.0;
    while i2 < cut {
        let inset = cut - i2;
        fill(d, side, top + i2, side + inset, top + i2 + step, FRAME_C);
        fill(d, w - side - inset, top + i2, w - side, top + i2 + step, FRAME_C);
        fill(d, side, h - bottom - i2 - step, side + inset, h - bottom - i2, FRAME_C);
        fill(d, w - side - inset, h - bottom - i2 - step, w - side, h - bottom - i2, FRAME_C);
        fill(d, side + inset - 1.0, top + i2, side + inset, top + i2 + step, EDGE);
        fill(d, w - side - inset, top + i2, w - side - inset + 1.0, top + i2 + step, EDGE);
        fill(d, side + inset - 1.0, h - bottom - i2 - step, side + inset, h - bottom - i2, EDGE);
        fill(d, w - side - inset, h - bottom - i2 - step, w - side - inset + 1.0, h - bottom - i2, EDGE);
        i2 += step;
    }
    fill(d, side + cut, top - 1.0, w - side - cut, top, EDGE);
    fill(d, side + cut, h - bottom, w - side - cut, h - bottom + 1.0, EDGE);
    fill(d, side - 1.0, top + cut, side, h - bottom - cut, EDGE);
    fill(d, w - side, top + cut, w - side + 1.0, h - bottom - cut, EDGE);
    let mut x = (w / 8.0).floor();
    while x < w {
        fill(d, x, 0.0, x + 1.0, top - 2.0, SEAM);
        fill(d, x, h - bottom + 3.0, x + 1.0, h, SEAM);
        x += (w / 8.0).floor().max(1.0);
    }
    fill(d, (w / 3.0).floor(), h - bottom + 4.0, (w * 2.0 / 3.0).floor(), h - 4.0, FRAME_LIT);
    fill(d, (side / 2.0).floor() - 1.0, top + cut, (side / 2.0).floor(), h - bottom - cut, SEAM);
    fill(d, w - (side / 2.0).floor(), top + cut, w - (side / 2.0).floor() + 1.0, h - bottom - cut, SEAM);
    let half = handshake_width(w) / 2.0 + 4.0 + 6.0;
    let time = t as i64;
    for i in 0..6i64 {
        let col = (i % 3) as f32;
        let y = h - (bottom / 2.0).floor() + if i < 3 { -5.0 } else { 3.0 };
        let pulse = 0.55 + 0.45 * (t * 0.15 + i as f32 * 0.9).sin();
        let alarm = hull < 0.3 && i % 2 == 0 && (time / 5 + i) % 2 == 0;
        let col_rgb = if alarm { 16724000 } else { reactor };
        light(d, w / 2.0 - half - 2.0 - col * 7.0, y, col_rgb, if alarm { 1.0 } else { pulse });
        light(d, w / 2.0 + half + col * 7.0, y, col_rgb, if alarm { 1.0 } else { 1.1 - pulse });
    }
    for i in 0..5i64 {
        let y = top + cut + 10.0 + i as f32 * 12.0;
        let a = 0.4 + 0.6 * if (time / 8 + i) % 5 == 0 { 1.0 } else { 0.3 };
        let b = 0.4 + 0.6 * if (time / 8 + i + 2) % 5 == 0 { 1.0 } else { 0.3 };
        light(d, (side / 2.0).floor() - 2.0, y, reactor, a);
        light(d, w - (side / 2.0).floor() - 1.0, y, reactor, b);
    }
}

fn monitor(d: &mut dyn DrawContext, x: f32, y: f32, width: f32, height: f32) {
    let (x0, y0, x1, y1) = (x - 4.0, y - 4.0, x + width + 4.0, y + height + 4.0);
    fill(d, x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0, SEAM);
    fill(d, x0, y0, x1, y1, FRAME_LIT);
    fill(d, x0, y0, x1, y0 + 1.0, EDGE);
    fill(d, x0, y0, x0 + 1.0, y1, EDGE);
    fill(d, x0 + 1.0, y0 + 1.0, x0 + 3.0, y0 + 3.0, SEAM);
    fill(d, x1 - 3.0, y0 + 1.0, x1 - 1.0, y0 + 3.0, SEAM);
    fill(d, x0 + 1.0, y1 - 3.0, x0 + 3.0, y1 - 1.0, SEAM);
    fill(d, x1 - 3.0, y1 - 3.0, x1 - 1.0, y1 - 1.0, SEAM);
    fill(d, x - 1.0, y - 1.0, x + width + 1.0, y + height + 1.0, SEAM);
    grad(d, x, y, x + width, y + height, SCREEN_TOP, SCREEN_BOTTOM);
}

fn glass(d: &mut dyn DrawContext, x: f32, y: f32, width: f32, height: f32, t: f32, hull: f32, lost: bool) {
    let tick = t as i32;
    if lost {
        let mut sy = 0.0;
        while sy < height - 1.0 {
            let mut sx = 0.0;
            while sx < width - 2.0 {
                let n = hash(sx as i32, sy as i32, tick);
                if n & 3 == 0 {
                    fill(d, x + sx, y + sy, x + sx + 3.0, y + sy + 2.0, ((48 + ((n >> 4) & 0x5F)) as u32) << 24 | 0x9FB8C0);
                }
                sx += 3.0;
            }
            sy += 2.0;
        }
        if (tick / 8) % 2 == 0 {
            let tw = d.text_width("NO SIGNAL");
            text(d, "NO SIGNAL", x + (width - tw) / 2.0, y + (height - 8.0) / 2.0, RED, true);
        }
    }
    let mut sy = 1.0;
    while sy < height {
        fill(d, x, y + sy, x + width, y + sy + 1.0, 0x1C00_0000);
        sy += 2.0;
    }
    let band = (t * 1.5) % (height + 10.0);
    let b0 = (band - 8.0).max(0.0);
    let b1 = band.min(height);
    if b1 > b0 {
        grad(d, x, y + b0, x + width, y + b1, 8442111, 343986431);
    }
    if hull < 0.3 && hash(tick, 7, tick / 3) % 5 == 0 {
        let tear = hash(tick, 3, 1).rem_euclid((height as i32 - 2).max(1)) as f32;
        fill(d, x, y + tear, x + width, y + tear + 2.0, 1627336736);
    }
    fill(d, x, y, x + width, y + 1.0, 0x18FF_FFFF);
}

#[allow(clippy::too_many_arguments)]
fn trace(d: &mut dyn DrawContext, x: f32, width: f32, base: f32, amp: f32, t: f32, lag: f32, color: u32, strain: f32) {
    let mut prev = base;
    let mut i = 1.0;
    while i < width - 1.0 {
        let p = ((i + t * 1.6 + lag) as i32).rem_euclid(BEAT.len() as i32) as usize;
        let mut v = BEAT[p];
        if strain > 0.0 {
            v += (((hash(i as i32, t as i32, lag as i32) & 7) as f32) - 3.5) * 0.06 * strain;
        }
        let y = base - (v.clamp(-1.0, 1.0) * amp).round();
        fill(d, x + i, prev.min(y), x + i + 1.0, prev.max(y) + 1.0, color);
        prev = y;
        i += 1.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn handshake(d: &mut dyn DrawContext, w: f32, h: f32, t: f32, hull: f32, lost: bool, heading: &str) {
    let width = handshake_width(w);
    let height = pod_bottom(h) - 8.0 - 8.0;
    let x = (w / 2.0 - width / 2.0).floor();
    let y = h - pod_bottom(h) + 4.0 + 4.0;
    monitor(d, x, y, width, height);
    if !lost {
        text(d, heading, x + 3.0, y + 2.0, CYAN, false);
        let top = y + 3.0 + 9.0;
        let amp = (((y + height - top) / 2.0).floor() - 1.0).max(2.0);
        let base = top + amp;
        let strain = ((0.4 - hull) / 0.4).clamp(0.0, 1.0);
        trace(d, x, width, base, amp, t, 0.0, GREEN, strain);
        trace(d, x, width, base, amp, t, 2.0 + strain * 5.0, -1604984577i32 as u32, strain);
    }
    glass(d, x, y, width, height, t, hull, lost);
}

fn compass(bearing: f32) -> &'static str {
    let names = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    names[((bearing / 45.0).round() as i32).rem_euclid(8) as usize]
}

/// Camada do HUD: so desenha enquanto o jogador pilota (estado recente do servidor).
/// Abaixo disto (blocos por tick) o Jaeger conta como parado e o visor congela.
pub const STILL_SPEED: f32 = 0.01;

/// Relogio das animacoes do visor: parado = congelado (t = 0, sem piscar); andando = ao vivo.
pub(crate) fn clock_for(speed: f32, live: f32) -> (f32, bool) {
    if speed > STILL_SPEED {
        (live, (live as i64 / 6) % 2 == 0)
    } else {
        (0.0, true)
    }
}

/// Retangulos (x0, y0, x1, y1) da mira: quatro tracos e o ponto central.
pub(crate) fn crosshair_rects(w: f32, h: f32, size: f32) -> [(f32, f32, f32, f32); 5] {
    let (cx, cy) = ((w / 2.0).floor(), (h / 2.0).floor());
    let gap = 2.0;
    let len = size.max(2.0).floor();
    [
        (cx - gap - len, cy, cx - gap, cy + 1.0),
        (cx + gap + 1.0, cy, cx + gap + 1.0 + len, cy + 1.0),
        (cx, cy - gap - len, cx + 1.0, cy - gap),
        (cx, cy + gap + 1.0, cx + 1.0, cy + gap + 1.0 + len),
        (cx, cy, cx + 1.0, cy + 1.0),
    ]
}

/// Balanco do visor para uma velocidade: (rolagem em radianos, subida em blocos); `None` parado.
pub(crate) fn sway_for(speed: f32, top: f32, t: f32, intensity: f32) -> Option<(f32, f32)> {
    if speed <= STILL_SPEED {
        return None;
    }
    let k = intensity * (speed / top.max(0.001)).clamp(0.0, 1.0);
    if k <= 0.0 {
        return None;
    }
    Some(((t * 0.175).sin() * 0.004 * k, (t * 0.35).sin() * 0.035 * k))
}

/// Mira central do visor: quatro tracos com ponto no meio e contorno escuro (le em qualquer fundo).
fn crosshair(d: &mut dyn DrawContext, w: f32, h: f32, size: f32) {
    let shadow = 0xC000_0000u32;
    let rects = crosshair_rects(w, h, size);
    for (x0, y0, x1, y1) in rects {
        fill(d, x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0, shadow);
    }
    for (x0, y0, x1, y1) in &rects[..4] {
        fill(d, *x0, *y0, *x1, *y1, CYAN);
    }
    let (x0, y0, x1, y1) = rects[4];
    fill(d, x0, y0, x1, y1, WHITE);
}

/// Linhas de diagnostico (`"debug": true` no config/rim.json).
fn debug_lines(d: &mut dyn DrawContext, data: &HudData, cfg: &crate::config::Config) {
    let kmh = data.speed * 20.0 * 3.6;
    let lines = [
        format!("rim debug  speed {:.3} b/t ({:.1} km/h)  top {:.3}", data.speed, kmh, data.top),
        format!("momentum {:.2}  yaw {:.0}  powered {}  bracing {}  combo {}", data.momentum, data.yaw, data.powered, data.bracing, data.combo),
        format!("cfg speed_scale {}  step {}  gravity {}  pace {}  lock {}", cfg.speed_scale, cfg.step_height, cfg.gravity, cfg.pace, cfg.lock_actions),
    ];
    for (i, l) in lines.iter().enumerate() {
        let tw = d.text_width(l);
        fill(d, 2.0, 2.0 + i as f32 * 10.0, 4.0 + tw, 12.0 + i as f32 * 10.0, -1728053248i32 as u32);
        text(d, l, 4.0, 3.0 + i as f32 * 10.0, WHITE, true);
    }
}

/// Balanço calmo da câmera em 1a pessoa: (rolagem em radianos, subida em blocos). `None` quando
/// o Jaeger esta parado (sem nenhum movimento) ou fora do Jaeger.
pub fn sway(_partial: f32) -> Option<(f32, f32)> {
    if !crate::pilot::PILOTING.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let data = current()?;
    if data.speed <= STILL_SPEED {
        return None;
    }
    let cfg = crate::config::get();
    sway_for(data.speed, data.top, ticks(), cfg.shake_intensity)
}

pub fn draw(host: &dyn ClientHost, d: &mut dyn DrawContext) {
    if !crate::pilot::PILOTING.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if !matches!(host.hud_mode(), mod_api::HudMode::AllVisible) {
        return;
    }
    let Some(data) = current() else { return };
    let Some(base) = stats::JAEGERS.get(data.variant as usize) else { return };
    let stats = crate::upgrades::upgraded(base, [data.armor_up, 0, data.reactor_up, 0, 0, 0]);
    let [w, h] = d.size();
    let cfg = crate::config::get();
    // Jaeger parado: o visor fica 100% fixo (sem varredura, sem pulso, sem piscar).
    let (t, blink) = clock_for(data.speed, ticks());
    let hull = (data.health / stats.health).clamp(0.0, 1.0);
    let energy = (data.energy / stats.max_energy.max(1.0)).clamp(0.0, 1.0);
    let in_pod = host.camera_type().is_first_person();
    let list = abilities(host, stats.id, &data);
    let reactor = stats.reactor_color & 0xFF_FFFF;
    if in_pod {
        pod(d, w, h, reactor, t, hull);
    }
    if hull < 0.3 {
        let a = ((0.3 - hull) / 0.3 * 120.0 * if blink { 1.0 } else { 0.6 }) as u32;
        let col = a << 24 | 0xAA0000;
        grad(d, 0.0, 0.0, w, 24.0, col, 0);
        grad(d, 0.0, h - 24.0, w, h, 0, col);
    }
    let lost = data.emp && !crate::jaeger::variant(stats.id).emp_immune;
    if in_pod {
        let (name, mark_n) = variant_name(stats.id);
        let mark = format!("MK-{mark_n}");
        let vw = vitals_width(d, name, &mark);
        let vh = 60.0;
        let vx = pod_side(w) + 10.0;
        let vy = h - 10.0 - vh;
        monitor(d, vx, vy, vw, vh);
        if !lost {
            vitals(d, vx, vy, stats.id, &data, hull, energy, blink, false, stats.health);
        }
        glass(d, vx, vy, vw, vh, t, hull, lost);
        let sw = systems_width(d, &list);
        let sh = systems_height(list.len());
        let sx = w - pod_side(w) - 10.0 - sw;
        let sy = h - 10.0 - sh;
        monitor(d, sx, sy, sw, sh);
        if !lost {
            // Painel direito sem moldura, deslocado para a posicao do monitor.
            systems_at(d, sx + sw, sy, &list, t);
        }
        glass(d, sx, sy, sw, sh, t, hull, lost);
        let bearing = ((data.yaw + 180.0).round() as i32).rem_euclid(360);
        handshake(d, w, h, t, hull, lost, &format!("HDG {bearing:03} {}", compass(bearing as f32)));
        if cfg.crosshair {
            crosshair(d, w, h, cfg.crosshair_size);
        }
    } else {
        let panel_top = |ph: f32| 4.0f32.max(((h - ph) / 2.0).min(h - 4.0 - ph));
        vitals(d, 0.0, panel_top(60.0), stats.id, &data, hull, energy, blink, true, stats.health);
        let sh = systems_height(list.len());
        let sw = systems_width(d, &list);
        let top = panel_top(sh);
        fill(d, w - sw, top, w, top + sh, PANEL);
        fill(d, w - 1.0, top, w, top + sh, CYAN);
        fill(d, w - 7.0, top, w - 1.0, top + 1.0, CYAN);
        fill(d, w - 7.0, top + sh - 1.0, w - 1.0, top + sh, CYAN);
        systems_at(d, w, top, &list, t);
        // `aimMark`: a marca na cor do reator vai onde a mira do piloto bate (ate 320 blocos).
        if cfg.crosshair {
            if cfg.aim_from_camera {
                crosshair(d, w, h, cfg.crosshair_size);
            } else {
                aim_mark(host, d, w, h, reactor);
            }
        }
    }
    let cx = w / 2.0;
    let mut wy = h / 2.0 + 22.0;
    if lost {
        centered(d, "EMP - SYSTEMS OFFLINE", cx, wy, if blink { RED } else { AMBER });
        wy += 11.0;
    }
    if hull < 0.25 && blink {
        centered(d, "HULL CRITICAL", cx, wy, RED);
    }
    if hull < 0.25 && blink {
        wy += 11.0;
    }
    if !lost {
        render_parry(host, d, &data, cx, h / 2.0, wy, cfg.counter_window);
    }
    // Agarrao: soque para se soltar.
    if data.grip_need > 0 {
        let need = data.grip_need as f32;
        let done = (data.grip_count as f32).min(need);
        let y = h / 2.0 + 34.0;
        let label = format!("SEIZED! PUNCH TO BREAK FREE  {}/{}", data.grip_count, data.grip_need);
        centered(d, &label, cx, y, if blink { RED } else { AMBER });
        let bw = 120.0;
        fill(d, cx - bw / 2.0, y + 11.0, cx + bw / 2.0, y + 14.0, TRACK);
        fill(d, cx - bw / 2.0, y + 11.0, cx - bw / 2.0 + bw * done / need, y + 14.0, if data.grip_arm { RED } else { AMBER });
        if data.grip_arm {
            centered(d, "LEFT ARM AT STAKE!", cx, y + 17.0, RED);
        }
    }
    if data.armless {
        text(d, "L-ARM OFFLINE", 6.0, 6.0, if blink { RED } else { AMBER }, true);
    }
    // Faiscas na cabine com o casco critico.
    if in_pod && hull < cfg.critical_hull && !data.assembling {
        for [x0, y0, x1, y1] in cockpit_sparks(w, h, ticks()) {
            fill(d, x0, y0, x1, y1, if (x0 as i32) % 2 == 0 { WHITE } else { AMBER });
        }
    }
    // Mensagem do sistema (igual as do original).
    if let Some((msg, col)) = current_msg() {
        plated(d, msg, cx, h / 2.0 - 84.0, col);
    }
    if data.assembling {
        centered(d, "ASSEMBLY IN PROGRESS", cx, h / 2.0 - 30.0, AMBER);
    }
    if cfg.debug {
        debug_lines(d, &data, &cfg);
    }
    if let Some(at) = SHARED.lock().unwrap().camera_msg {
        if at.elapsed().as_millis() < 2000 {
            let n = (chosen() * stats::JAEGER_K as f64 * ZOOM).round() as i64;
            plated(d, &format!("Camera distance: {n} blocks"), cx, h - 60.0, WHITE);
        }
    }
}

/// Painel de habilidades com o canto direito em (`right`, `top`).
fn systems_at(d: &mut dyn DrawContext, right_edge: f32, top: f32, list: &[Ability], t: f32) {
    let chip_w = chip_width(d, list);
    let right = right_edge - 6.0;
    let mut y = top + 4.0;
    let pulse = 0.55 + 0.45 * (t * 0.25).sin();
    let light = ((pulse * 255.0) as u32) << 24 | 0x6CFF8A;
    let hw = d.text_width("DRIFT STABLE");
    text(d, "DRIFT STABLE", right - hw, y, -12607312i32 as u32, true);
    let lx = right - hw - 6.0;
    fill(d, lx, y + 2.0, lx + 3.0, y + 5.0, light);
    y += 12.0;
    for a in list {
        ability_row(d, right, y, chip_w, a);
        y += 11.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estado_do_hud_ida_e_volta() {
        let d = HudData { variant: 2, emp: true, bracing: true, assembling: false, powered: true, combo: 2, cds: [0, 10, 20, 30, 40, 50], health: 410.5, energy: 77.0, speed: 0.4, top: 1.2, momentum: 0.6, yaw: 90.0, shake: 200, shake_seq: 7, warn: 12, counter: 80, parry: true, msg: 5, msg_seq: 9, grip_need: 20, grip_count: 7, grip_left: 30, grip_arm: true, armless: true, fuel: 140, burning: true, warn_len: 18, behind: true, parried: 6, armor_up: 2, reactor_up: 1 };
        let e = decode(&encode(&d)).unwrap();
        assert_eq!((e.variant, e.emp, e.bracing, e.powered, e.combo, e.cds), (2, true, true, true, 2, [0, 10, 20, 30, 40, 50]));
        assert!((e.health - 410.5).abs() < 1e-3 && (e.top - 1.2).abs() < 1e-3);
        assert!(decode(&[1, 2, 3]).is_none());
        // Campos novos do combate.
        assert_eq!((e.shake, e.shake_seq, e.warn, e.counter, e.parry), (200, 7, 12, 80, true));
        assert_eq!((e.warn_len, e.behind, e.parried, e.armor_up, e.reactor_up), (18, true, 6, 2, 1));
        assert_eq!((e.msg, e.msg_seq, e.grip_need, e.grip_count, e.grip_left, e.grip_arm, e.armless), (5, 9, 20, 7, 30, true, true));
        // Pacote antigo (sem os 4 bytes extras) ainda le: tudo zerado.
        let old = &encode(&d)[..9 + 24];
        let o = decode(old).unwrap();
        assert_eq!((o.shake, o.shake_seq, o.warn, o.counter), (0, 0, 0, 0));
    }

    #[test]
    fn faiscas_da_cabine_ficam_na_tela_e_piscam() {
        let (w, h) = (400.0, 240.0);
        let mut total = 0;
        let mut differ = false;
        let first = cockpit_sparks(w, h, 0.0);
        for i in 0..40 {
            let v = cockpit_sparks(w, h, i as f32);
            total += v.len();
            differ |= v != first;
            for [x0, y0, x1, y1] in v {
                assert!(x0 >= 0.0 && x1 <= w && y0 >= 0.0 && y1 <= h);
            }
        }
        assert!(total > 0 && differ);
    }

    #[test]
    fn tremor_de_impacto_decai_e_acaba() {
        let s = 1.0;
        let start = shake_for(1.0, 0.0, s).unwrap();
        assert!(start.2.abs() > 0.0 || start.1.abs() >= 0.0);
        // Cresce com a amplitude e some depois da duracao.
        let mag = |a: f32, age: f32| shake_for(a, age, s).map_or(0.0, |(r, x, y)| r.abs() * 4.0 + x.abs() + y.abs());
        let big: f32 = (0..20).map(|i| mag(1.0, i as f32 * 0.5)).fold(0.0, f32::max);
        let small: f32 = (0..20).map(|i| mag(0.3, i as f32 * 0.5)).fold(0.0, f32::max);
        assert!(big > small * 2.0, "{big} vs {small}");
        assert!(shake_for(1.0, shake_duration(1.0), s).is_none());
        assert!(shake_for(0.0, 1.0, s).is_none());
        assert!(shake_for(1.0, 1.0, 0.0).is_none(), "escala 0 desliga");
        // Golpe leve acaba antes do pisao.
        assert!(shake_duration(0.2) < shake_duration(1.0));
        // Decai: no fim e bem menor que no comeco.
        let late = (0..20).map(|i| mag(1.0, 20.0 + i as f32 * 0.2)).fold(0.0, f32::max);
        assert!(late < big * 0.25, "{late} vs {big}");
    }

    #[test]
    fn camera_do_gigante_fica_perto_de_20_blocos() {
        assert!((camera_distance() - 19.8).abs() < 0.01);
        assert!((shoulder(19.8) - 29.9).abs() < 0.01);
    }

    #[test]
    fn visor_parado_fica_100_por_cento_fixo() {
        // Parado: o relogio e sempre o mesmo, nao importa quanto tempo passe.
        for live in [0.0f32, 1.0, 7.0, 123.4, 99999.0] {
            assert_eq!(clock_for(0.0, live), (0.0, true), "live={live}");
            assert_eq!(clock_for(STILL_SPEED, live), (0.0, true), "no limite conta como parado");
        }
        // Andando: o relogio anda.
        assert_eq!(clock_for(0.2, 40.0).0, 40.0);
        assert_ne!(clock_for(0.2, 5.0).1, clock_for(0.2, 8.0).1, "o piscar deveria alternar");
        // Sem balanco parado, com qualquer intensidade.
        for t in 0..200 {
            assert_eq!(sway_for(0.0, 1.0, t as f32, 5.0), None);
        }
    }

    #[test]
    fn balanco_andando_e_calmo_e_some_com_intensidade_zero() {
        let mut max_roll = 0.0f32;
        let mut max_dy = 0.0f32;
        for t in 0..2000 {
            let (r, dy) = sway_for(1.0, 1.0, t as f32 * 0.37, 1.0).unwrap();
            max_roll = max_roll.max(r.abs());
            max_dy = max_dy.max(dy.abs());
        }
        // No maximo ~0,25 grau de rolagem e ~3,5 cm de subida: calmo.
        assert!(max_roll <= 0.0041 && max_roll > 0.002, "{max_roll}");
        assert!(max_dy <= 0.0351 && max_dy > 0.02, "{max_dy}");
        assert_eq!(sway_for(1.0, 1.0, 3.0, 0.0), None);
        // Mais devagar, balanca menos.
        let slow = sway_for(0.25, 1.0, 5.0, 1.0).unwrap();
        let fast = sway_for(1.0, 1.0, 5.0, 1.0).unwrap();
        assert!(slow.1.abs() < fast.1.abs());
    }

    #[test]
    fn mira_fica_no_centro_exato_e_simetrica() {
        for (w, h) in [(427.0f32, 240.0f32), (640.0, 360.0), (853.0, 480.0), (301.0, 199.0)] {
            let r = crosshair_rects(w, h, 6.0);
            let (cx, cy) = ((w / 2.0).floor(), (h / 2.0).floor());
            let (left, right, up, down, dot) = (r[0], r[1], r[2], r[3], r[4]);
            assert_eq!((dot.0, dot.1), (cx, cy));
            // Tracos do mesmo tamanho dos dois lados, a mesma distancia do centro.
            assert_eq!(left.2 - left.0, right.2 - right.0);
            assert_eq!(up.3 - up.1, down.3 - down.1);
            assert_eq!(cx - left.2, right.0 - (cx + 1.0));
            assert_eq!(cy - up.3, down.1 - (cy + 1.0));
            // Tudo dentro da tela.
            for (x0, y0, x1, y1) in r {
                assert!(x0 >= 1.0 && y0 >= 1.0 && x1 <= w - 1.0 && y1 <= h - 1.0);
            }
        }
        // O tamanho da config muda o comprimento dos tracos.
        let small = crosshair_rects(400.0, 240.0, 4.0)[0];
        let big = crosshair_rects(400.0, 240.0, 10.0)[0];
        assert!(big.2 - big.0 > small.2 - small.0);
    }
}

/// `bracket`: meio colchete (traco vertical com dois bracos virados para `dir`).
fn bracket(d: &mut dyn DrawContext, x: f32, cy: f32, dir: f32, c: u32) {
    fill(d, x, cy - 7.0, x + 1.0, cy + 8.0, c);
    let arm = if dir > 0.0 { x } else { x - 3.0 };
    fill(d, arm, cy - 7.0, arm + 4.0, cy - 6.0, c);
    fill(d, arm, cy + 7.0, arm + 4.0, cy + 8.0, c);
}

/// `renderParry`: golpe a caminho = dois colchetes que fecham sobre a mira ate o impacto, com
/// "PARRY [tecla da defesa]" (ciano com a defesa levantada, vermelho nos 3 ultimos ticks, ambar
/// antes) ou "BEHIND YOU!" se vem de tras. Depois do parry: "PARRIED!" e a barra do contra-ataque.
fn render_parry(host: &dyn ClientHost, d: &mut dyn DrawContext, data: &HudData, cx: f32, cy: f32, text_y: f32, counter_window: i32) {
    let length = data.warn_len.max(1) as f32;
    if data.warn > 0 {
        let since = length - data.warn as f32;
        let left = (1.0 - since / length).clamp(0.0, 1.0);
        let gap = 7.0 + (left * 34.0).round();
        if data.behind {
            bracket(d, cx - gap, cy, 1.0, RED);
            bracket(d, cx + gap, cy, -1.0, RED);
            plated(d, "BEHIND YOU!", cx, text_y, RED);
        } else {
            let c = if data.bracing {
                CYAN
            } else if since >= length - 3.0 {
                RED
            } else {
                AMBER
            };
            bracket(d, cx - gap, cy, 1.0, c);
            bracket(d, cx + gap, cy, -1.0, c);
            let key = key_label(host, "brace", "C");
            plated(d, &format!("PARRY  [{key}]"), cx, text_y, c);
        }
    } else if data.counter > 0 {
        let fresh = data.parried > 0;
        plated(d, if fresh { "PARRIED!" } else { "COUNTER" }, cx, text_y, if fresh { WHITE } else { CYAN });
        let half = 24.0;
        let fill_w = (half * 2.0 * (data.counter as f32 / counter_window.max(1) as f32).min(1.0)).round();
        fill(d, cx - half, text_y + 10.0, cx + half, text_y + 12.0, TRACK);
        fill(d, cx - half, text_y + 10.0, cx - half + fill_w, text_y + 12.0, CYAN);
    }
}

/// FOV da ultima camera (graus, o `compute_fov` final).
static FOV: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn note_fov(degrees: f32) {
    FOV.store(degrees.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// `aimMark`: o ponto onde o olhar do piloto bate (blocos, ate 320) projetado na tela da camera
/// de ombro; quatro tracos na cor do reator com ponto branco. Fora da tela, nada.
fn aim_mark(host: &dyn ClientHost, d: &mut dyn DrawContext, w: f32, h: f32, reactor: u32) {
    let Some((cam, yaw, pitch)) = crate::pilot::camera_now() else { return };
    let Some(p) = host.local_player() else { return };
    let e = p.entity();
    let (Some(eye), Some(rot), Some(level)) = (e.eye_position(host), e.rotation(host), e.level(host)) else { return };
    let dir = crate::jserver::look_dir(rot[0], rot[1]);
    let end = [eye[0] + dir[0] * 320.0, eye[1] + dir[1] * 320.0, eye[2] + dir[2] * 320.0];
    let hit = match level.clip(host, eye, end, mod_api::ClipBlock::Outline, mod_api::ClipFluid::None, mod_api::CollisionContext::Entity(e)) {
        Ok(mod_api::ClipOutcome::Hit(h)) if !h.miss => h.location,
        _ => end,
    };
    let fov = f32::from_bits(FOV.load(std::sync::atomic::Ordering::Relaxed));
    let fov = if fov > 1.0 && fov < 179.0 { fov } else { 70.0 };
    let Some((sx, sy)) = project(cam, yaw, pitch, fov, w, h, hit) else { return };
    let c = 0xE000_0000 | (reactor & 0xFF_FFFF);
    fill(d, sx - 6.0, sy, sx - 2.0, sy + 1.0, c);
    fill(d, sx + 2.0, sy, sx + 6.0, sy + 1.0, c);
    fill(d, sx, sy - 6.0, sx + 1.0, sy - 2.0, c);
    fill(d, sx, sy + 2.0, sx + 1.0, sy + 6.0, c);
    fill(d, sx, sy, sx + 1.0, sy + 1.0, WHITE);
}

/// Projeta `at` na tela de uma camera em `cam` olhando para (yaw, pitch), FOV vertical `fov`.
pub(crate) fn project(cam: [f64; 3], yaw: f32, pitch: f32, fov: f32, w: f32, h: f32, at: [f64; 3]) -> Option<(f32, f32)> {
    let look = crate::jserver::look_dir(yaw, pitch);
    // `right = look x (0,1,0)`, `up = right x look`.
    let mut right = [-look[2], 0.0, look[0]];
    let rl = (right[0] * right[0] + right[2] * right[2]).sqrt();
    if rl < 1e-6 {
        return None;
    }
    right = [right[0] / rl, 0.0, right[2] / rl];
    let up = [right[1] * look[2] - right[2] * look[1], right[2] * look[0] - right[0] * look[2], right[0] * look[1] - right[1] * look[0]];
    let dv = [at[0] - cam[0], at[1] - cam[1], at[2] - cam[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let z = dot(dv, look);
    if z < 1.0 {
        return None;
    }
    let (x, y) = (dot(dv, right), dot(dv, up));
    let f = h as f64 / 2.0 / ((fov as f64).to_radians() / 2.0).tan();
    let sx = (w as f64 / 2.0 + x / z * f).round() as f32;
    let sy = (h as f64 / 2.0 - y / z * f).round() as f32;
    (sx >= 0.0 && sy >= 0.0 && sx <= w && sy <= h).then_some((sx, sy))
}
