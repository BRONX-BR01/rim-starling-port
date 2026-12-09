//! `Fx`/`ClientFx` do original: o servidor manda `(tipo, posicao, tamanho, direcao, flags)` aos
//! jogadores ate 320 blocos (`Fx.send`) e o cliente desenha o efeito (`ClientFx.play`), linha por
//! linha como no Java, com as particulas de `fxp`.

use crate::fxp::{self, Kind as P, Look};
use mod_api::{ClientHost, EntityRef, IPayloadContext, IPayloadHandler, LevelRef, PayloadBytes, PayloadHandleError, PayloadId, ServerHost};
use std::ops::ControlFlow;
use std::sync::Mutex;

pub const CHANNEL: &str = "rim:fx";

/// `FxKind` (a ordem do enum e o byte do pacote).
#[allow(dead_code)]
pub mod kind {
    pub const IMPACT: u8 = 0;
    pub const SLAM: u8 = 1;
    pub const STEP: u8 = 2;
    pub const BLAST: u8 = 3;
    pub const PLASMA_BLAST: u8 = 4;
    pub const ACID_SPLASH: u8 = 5;
    pub const ROAR: u8 = 6;
    pub const ARC: u8 = 7;
    pub const BLOOD: u8 = 8;
    pub const COLLAPSE: u8 = 9;
    pub const SONIC_BOOM: u8 = 10;
    pub const BEAM: u8 = 11;
    pub const THRUST: u8 = 12;
    pub const WAKE: u8 = 13;
    pub const FLAME_JET: u8 = 14;
    pub const DETONATION: u8 = 15;
    pub const TELL: u8 = 16;
    pub const EMP_WAVE: u8 = 17;
    pub const GIANT_STEP: u8 = 18;
    pub const GIANT_BLOW: u8 = 19;
    pub const GIANT_SHOT: u8 = 20;
    pub const GIANT_RING: u8 = 21;
    pub const GIANT_WADE: u8 = 22;
    pub const GIANT_CHARGE: u8 = 23;
    pub const GIANT_BLOOD: u8 = 24;
    pub const GIANT_IMPACT: u8 = 25;
    pub const COUNT: u8 = 26;
}

pub const FLAG_METAL: u8 = 1;
pub const FLAG_STEADY: u8 = 2;

/// Um `Fx.send`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Msg {
    pub kind: u8,
    pub pos: [f64; 3],
    pub size: f32,
    pub dir: [f32; 3],
    pub flags: u8,
}

const LEN: usize = 1 + 24 + 4 + 12 + 1;

impl Msg {
    pub fn new(kind: u8, pos: [f64; 3], size: f32, dir: [f64; 3], flags: u8) -> Msg {
        Msg { kind, pos, size, dir: [dir[0] as f32, dir[1] as f32, dir[2] as f32], flags }
    }

    /// O mesmo layout do `Fx.Payload` (big-endian).
    fn put(&self, out: &mut Vec<u8>) {
        out.push(self.kind);
        for v in self.pos {
            out.extend_from_slice(&v.to_be_bytes());
        }
        out.extend_from_slice(&self.size.to_be_bytes());
        for v in self.dir {
            out.extend_from_slice(&v.to_be_bytes());
        }
        out.push(self.flags);
    }

    fn get(b: &[u8]) -> Option<Msg> {
        if b.len() < LEN || b[0] >= kind::COUNT {
            return None;
        }
        let d = |i: usize| f64::from_be_bytes(b[i..i + 8].try_into().unwrap());
        let f = |i: usize| f32::from_be_bytes(b[i..i + 4].try_into().unwrap());
        let m = Msg { kind: b[0], pos: [d(1), d(9), d(17)], size: f(25), dir: [f(29), f(33), f(37)], flags: b[41] };
        let ok = m.pos.iter().all(|v| v.is_finite()) && m.size.is_finite() && m.dir.iter().all(|v| v.is_finite());
        ok.then_some(m)
    }

    /// Marca de texto que passa pelas listas de comandos (`fx::show` a reconhece e manda o pacote).
    pub fn marker(&self) -> String {
        format!(
            "#fx {} {} {} {} {} {} {} {} {}",
            self.kind, self.pos[0], self.pos[1], self.pos[2], self.size, self.dir[0], self.dir[1], self.dir[2], self.flags
        )
    }

    pub fn from_marker(s: &str) -> Option<Msg> {
        let mut it = s.strip_prefix("#fx ")?.split(' ');
        let mut num = || it.next()?.parse::<f64>().ok();
        let kind = num()? as u8;
        let pos = [num()?, num()?, num()?];
        let size = num()? as f32;
        let dir = [num()? as f32, num()? as f32, num()? as f32];
        let flags = num()? as u8;
        Some(Msg { kind, pos, size, dir, flags })
    }
}

pub fn encode(msgs: &[Msg]) -> Vec<u8> {
    let mut out = Vec::with_capacity(msgs.len() * LEN);
    for m in msgs {
        m.put(&mut out);
    }
    out
}

pub fn decode(b: &[u8]) -> Vec<Msg> {
    b.chunks_exact(LEN).filter_map(Msg::get).collect()
}

/// `Fx.send`: aos jogadores do nivel de `who` a ate 320 blocos de cada efeito.
pub fn send(host: &mut dyn ServerHost, who: EntityRef, msgs: &[Msg]) {
    if msgs.is_empty() {
        return;
    }
    let Some(level) = who.level(&*host) else { return };
    let mut players = Vec::new();
    let _ = level.visit_online_players(&*host, &mut |p| {
        players.push(p);
        ControlFlow::Continue(())
    });
    for p in players {
        let Some(at) = p.entity().position(&*host) else { continue };
        let near: Vec<Msg> = msgs
            .iter()
            .filter(|m| (0..3).map(|i| (m.pos[i] - at[i]).powi(2)).sum::<f64>() < 320.0 * 320.0)
            .copied()
            .collect();
        if !near.is_empty() {
            let _ = p.send_payload(host, &PayloadId(CHANNEL.into()), PayloadBytes(encode(&near)));
        }
    }
}

// ---- jatos presos ao corpo ------------------------------------------------------------------

/// Os jatos das costas (`Fx.local(THRUST, modelPoint(+-3, -29, 11))` do `clientTick`): o servidor
/// diz de quem e qual bocal; o cliente poe a chama no bocal do modelo desenhado (`nozzle`).
pub const JET_CHANNEL: &str = "rim:jet";
const JET_LEN: usize = 4 + 1 + 24 + 4 + 12 + 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jet {
    pub id: u32,
    /// 0 = bocal esquerdo das costas, 1 = direito.
    pub slot: u8,
    /// O ponto do original (se o cliente ainda nao desenhou este Jaeger).
    pub pos: [f64; 3],
    pub size: f32,
    pub dir: [f32; 3],
    pub steady: bool,
}

impl Jet {
    pub fn marker(&self) -> String {
        format!(
            "#jet {} {} {:.4} {:.4} {:.4} {:.4} {:.5} {:.5} {:.5} {}",
            self.id, self.slot, self.pos[0], self.pos[1], self.pos[2], self.size, self.dir[0], self.dir[1], self.dir[2], u8::from(self.steady)
        )
    }

    pub fn from_marker(s: &str) -> Option<Jet> {
        let mut it = s.strip_prefix("#jet ")?.split(' ');
        let mut num = || it.next()?.parse::<f64>().ok();
        let id = num()? as u32;
        let slot = num()? as u8;
        let pos = [num()?, num()?, num()?];
        let size = num()? as f32;
        let dir = [num()? as f32, num()? as f32, num()? as f32];
        let steady = num()? != 0.0;
        Some(Jet { id, slot, pos, size, dir, steady })
    }

    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.id.to_be_bytes());
        out.push(self.slot);
        for v in self.pos {
            out.extend_from_slice(&v.to_be_bytes());
        }
        out.extend_from_slice(&self.size.to_be_bytes());
        for v in self.dir {
            out.extend_from_slice(&v.to_be_bytes());
        }
        out.push(u8::from(self.steady));
    }

    fn get(b: &[u8]) -> Option<Jet> {
        if b.len() < JET_LEN {
            return None;
        }
        let f64_at = |i: usize| f64::from_be_bytes(b[i..i + 8].try_into().unwrap());
        let f32_at = |i: usize| f32::from_be_bytes(b[i..i + 4].try_into().unwrap());
        Some(Jet {
            id: u32::from_be_bytes(b[0..4].try_into().unwrap()),
            slot: b[4],
            pos: [f64_at(5), f64_at(13), f64_at(21)],
            size: f32_at(29),
            dir: [f32_at(33), f32_at(37), f32_at(41)],
            steady: b[45] != 0,
        })
    }
}

pub fn encode_jets(jets: &[Jet]) -> Vec<u8> {
    let mut out = Vec::with_capacity(jets.len() * JET_LEN);
    for j in jets {
        j.put(&mut out);
    }
    out
}

pub fn decode_jets(b: &[u8]) -> Vec<Jet> {
    b.chunks_exact(JET_LEN).filter_map(Jet::get).collect()
}

/// Como `send`, para os jatos.
pub fn send_jets(host: &mut dyn ServerHost, who: EntityRef, jets: &[Jet]) {
    if jets.is_empty() {
        return;
    }
    let Some(level) = who.level(&*host) else { return };
    let mut players = Vec::new();
    let _ = level.visit_online_players(&*host, &mut |p| {
        players.push(p);
        ControlFlow::Continue(())
    });
    for p in players {
        let Some(at) = p.entity().position(&*host) else { continue };
        let near: Vec<Jet> = jets.iter().filter(|m| (0..3).map(|i| (m.pos[i] - at[i]).powi(2)).sum::<f64>() < 320.0 * 320.0).copied().collect();
        if !near.is_empty() {
            let _ = p.send_payload(host, &PayloadId(JET_CHANNEL.into()), PayloadBytes(encode_jets(&near)));
        }
    }
}

static JETS: Mutex<Vec<Jet>> = Mutex::new(Vec::new());
/// Bocais de cada Jaeger desenhado e o tick do cliente em que foram medidos.
static NOZZLES: Mutex<Option<std::collections::HashMap<u32, (crate::nozzle::Nozzles, u64)>>> = Mutex::new(None);
static CLIENT_TICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Do `JaegerRenderer`: onde estao os bocais deste Jaeger neste quadro.
pub fn set_nozzles(id: u32, n: crate::nozzle::Nozzles) {
    let now = CLIENT_TICKS.load(std::sync::atomic::Ordering::Relaxed);
    let mut m = NOZZLES.lock().unwrap();
    let m = m.get_or_insert_with(Default::default);
    if m.len() > 64 {
        m.retain(|_, (_, t)| now.saturating_sub(*t) < 40);
    }
    m.insert(id, (n, now));
}

pub struct JetHandler;

impl IPayloadHandler for JetHandler {
    fn handle(&self, payload: PayloadBytes, _ctx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let jets = decode_jets(&payload.0);
        let mut q = JETS.lock().unwrap();
        if q.len() < 1024 {
            q.extend(jets);
        }
        Ok(())
    }
}

/// Cada jato vira um `THRUST` no bocal do modelo desenhado (posicao do Jaeger agora + bocal),
/// com o jato girado junto com o tronco; sem medida recente, o ponto do original.
fn resolve_jets(host: &dyn ClientHost) -> Vec<Msg> {
    let jets = std::mem::take(&mut *JETS.lock().unwrap());
    if jets.is_empty() {
        return Vec::new();
    }
    let now = CLIENT_TICKS.load(std::sync::atomic::Ordering::Relaxed);
    let m = NOZZLES.lock().unwrap();
    jets.into_iter()
        .map(|j| {
            let flags = if j.steady { FLAG_STEADY } else { 0 };
            let dir = [j.dir[0] as f64, j.dir[1] as f64, j.dir[2] as f64];
            let fresh = m.as_ref().and_then(|m| m.get(&j.id)).filter(|(_, t)| now.saturating_sub(*t) <= 10).map(|(n, _)| *n);
            let at = host.entity(j.id).and_then(|e| e.position(host));
            match (fresh, at) {
                (Some(n), Some(at)) if (j.slot as usize) < 2 => {
                    let o = n.off[j.slot as usize];
                    let d = crate::nozzle::apply(&n.tilt, dir);
                    Msg::new(kind::THRUST, [at[0] + o[0], at[1] + o[1], at[2] + o[2]], j.size, d, flags)
                }
                _ => Msg::new(kind::THRUST, j.pos, j.size, dir, flags),
            }
        })
        .collect()
}

// ---- cliente ---------------------------------------------------------------------------------

static QUEUE: Mutex<Vec<Msg>> = Mutex::new(Vec::new());

pub struct FxHandler;

impl IPayloadHandler for FxHandler {
    fn handle(&self, payload: PayloadBytes, _ctx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let msgs = decode(&payload.0);
        let mut q = QUEUE.lock().unwrap();
        if q.len() < 4096 {
            q.extend(msgs);
        }
        Ok(())
    }
}

/// `HugeExplosionSeedParticle` (`EXPLOSION_EMITTER`): 6 explosoes por tick durante 8 ticks.
struct Emitter {
    at: [f64; 3],
    age: i32,
}

static EMITTERS: Mutex<Vec<Emitter>> = Mutex::new(Vec::new());
static SEED: Mutex<u64> = Mutex::new(0x2545_F491_4F6C_DD1D);

/// Fim de cada tick do cliente: desenha o que chegou.
pub fn client_tick(host: &mut dyn ClientHost) {
    CLIENT_TICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut msgs = std::mem::take(&mut *QUEUE.lock().unwrap());
    msgs.extend(resolve_jets(&*host));
    let Some(cam) = host.camera_entity() else {
        EMITTERS.lock().unwrap().clear();
        return;
    };
    let Some(level) = cam.level(&*host) else { return };
    let eye = host.camera().map(|c| c.position).or_else(|| cam.position(&*host)).unwrap_or([0.0; 3]);
    let particles = host.graphics_options().particles;
    let density = crate::config::get().effects_intensity as f64
        * match particles {
            0 => 1.0,
            1 => 0.5,
            _ => 0.2,
        };
    let seed = {
        let mut s = SEED.lock().unwrap();
        *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *s
    };
    let mut fx = Play { host, level, r: R::new(seed), density, eye, emit: Vec::new() };
    // Emissores de explosao em andamento.
    let mut em = std::mem::take(&mut *EMITTERS.lock().unwrap());
    for e in em.iter_mut() {
        for _ in 0..6 {
            let p = [
                e.at[0] + (fx.r.d() - fx.r.d()) * 4.0,
                e.at[1] + (fx.r.d() - fx.r.d()) * 4.0,
                e.at[2] + (fx.r.d() - fx.r.d()) * 4.0,
            ];
            fxp::spawn(fx.host, P::Explosion, p, [0.0; 3], Look::default().aux(e.age as f32 / 8.0));
        }
        e.age += 1;
    }
    em.retain(|e| e.age < 8);
    if density > 0.0 {
        for m in msgs {
            fx.play(&m);
        }
    }
    em.extend(fx.emit.drain(..).map(|at| Emitter { at, age: 0 }));
    let mut keep = EMITTERS.lock().unwrap();
    keep.extend(em);
    if keep.len() > 64 {
        let n = keep.len() - 64;
        keep.drain(..n);
    }
}

type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn normalize(a: V) -> V {
    let l = len(a);
    if l < 1e-4 { [0.0; 3] } else { mul(a, 1.0 / l) }
}
fn unit(a: V) -> V {
    let l = len(a);
    if l < 1e-4 { [0.0, 1.0, 0.0] } else { mul(a, 1.0 / l) }
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn up(a: V, y: f64) -> V {
    [a[0], a[1] + y, a[2]]
}
fn dist2(a: V, b: V) -> f64 {
    let d = sub(a, b);
    dot(d, d)
}
fn basis(d: V) -> [V; 2] {
    let r = if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = normalize(cross(d, r));
    let v = normalize(cross(d, u));
    [u, v]
}
fn ring(a: f64) -> V {
    [a.cos(), 0.0, a.sin()]
}

/// `RandomSource` do cliente (o Java usa `level.getRandom()`).
struct R(u64);

impl R {
    fn new(seed: u64) -> R {
        R(seed | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn d(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn int(&mut self, bound: i32) -> i32 {
        if bound <= 0 { 0 } else { (self.d() * bound as f64) as i32 }
    }
    fn bool(&mut self) -> bool {
        self.next() & 1 == 1
    }
    fn gauss(&mut self) -> f64 {
        let u = self.d().max(1e-12);
        let v = self.d();
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

const TAU: f64 = std::f64::consts::TAU;
/// `(float)Math.PI * 2F` do Java.
const TAU_F: f64 = (std::f32::consts::PI * 2.0) as f64;

#[derive(Clone, Copy)]
enum Ground {
    /// Bloco do chao e sua cor (a do mapa), para os torroes e a poeira.
    Block([f32; 3]),
}

struct Play<'a> {
    host: &'a mut dyn ClientHost,
    level: LevelRef,
    r: R,
    density: f64,
    eye: V,
    emit: Vec<V>,
}

impl Play<'_> {
    // ---- ajudantes do `ClientFx` -------------------------------------------------------------

    fn n(&mut self, count: f64) -> usize {
        let c = count * self.density;
        let whole = c as i64;
        (whole + i64::from(self.r.d() < c - whole as f64)).max(0) as usize
    }
    fn g(&mut self, scale: f64) -> f64 {
        self.r.gauss() * scale * 0.5
    }
    fn rr(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.r.d() * (hi - lo)
    }
    fn sphere(&mut self) -> V {
        let v = [self.r.gauss(), self.r.gauss(), self.r.gauss()];
        let l = len(v);
        if l < 1e-4 { [0.0, 1.0, 0.0] } else { mul(v, 1.0 / l) }
    }
    fn hemi(&mut self) -> V {
        let v = self.sphere();
        normalize([v[0], v[1].abs() * 0.8 + 0.2, v[2]])
    }
    fn cone(&mut self, d: V, spread: f64) -> V {
        let s = self.sphere();
        normalize(add(d, mul(s, spread)))
    }
    fn at_the_eye(&self, p: V) -> bool {
        dist2(p, self.eye) < 1600.0
    }

    /// `put`: cria com `spread` gaussiano e a velocidade exata.
    fn put(&mut self, k: P, at: V, spread: f64, v: V, look: Look) {
        let p = [at[0] + self.g(spread), at[1] + self.g(spread), at[2] + self.g(spread)];
        fxp::spawn(self.host, k, p, v, look);
    }
    /// `raw`: a particula vanilla sem mudar nada (`aux` = primeiro auxiliar).
    fn raw(&mut self, k: P, p: V, aux: f32) {
        fxp::spawn(self.host, k, p, [0.0; 3], Look::default().aux(aux));
    }
    fn flash(&mut self, p: V) {
        self.raw(P::Flash, p, 0.0);
    }
    fn emitter(&mut self, p: V) {
        if self.emit.len() < 16 {
            self.emit.push(p);
        }
    }
    /// `ASH`/`WHITE_ASH` (vanilla, sem escala).
    fn ash(&mut self, white: bool, p: V) {
        let id = if white { "minecraft:white_ash" } else { "minecraft:ash" };
        if let Some(key) = ash_key(id) {
            self.host.add_particle(&mod_api::ParticleOptions::simple(key), p, [0.0; 3]);
        }
    }
    /// `puff`: fumaca de fogueira grande e colorida, menos perto dos olhos (22 blocos).
    #[allow(clippy::too_many_arguments)]
    fn puff(&mut self, at: V, spread: f64, v: V, size: f64, life: i32, r: f32, g: f32, b: f32) {
        if dist2(at, self.eye) < 484.0 {
            return;
        }
        self.put(P::Cosy, at, spread, v, Look::s(size as f32).life(life).rgb(r, g, b));
    }
    /// `block(ground)`: torrao do bloco do chao.
    fn clod(&mut self, ground: Ground, at: V, spread: f64, v: V, scale: f32, life: i32) {
        let Ground::Block(c) = ground;
        let look = Look::s(scale).life(life).rgb(c[0] * 0.6, c[1] * 0.6, c[2] * 0.6);
        self.put(P::Clod, at, spread, v, look);
    }
    /// `FALLING_DUST` do bloco do chao.
    fn falling_dust(&mut self, ground: Ground, p: V) {
        let Ground::Block(c) = ground;
        fxp::spawn(self.host, P::FallingDust, p, [0.0; 3], Look::default().rgb(c[0], c[1], c[2]));
    }
    /// `METAL_CHIPS` (pepita de ferro).
    fn metal_chip(&mut self, at: V, spread: f64, v: V, scale: f32) {
        self.put(P::Clod, at, spread, v, Look::s(scale).rgb(0.82, 0.82, 0.86));
    }
    /// `BLUE_GLOBS` (concreto azul-claro, `TerrainParticle`).
    fn blue_glob(&mut self, at: V, spread: f64, v: V, scale: f32, life: i32) {
        self.put(P::Clod, at, spread, v, Look::s(scale).life(life).rgb(0.14 * 0.6, 0.54 * 0.6, 0.78 * 0.6));
    }
    fn dust(&mut self, rgb: [f32; 3], k: f32, at: V, spread: f64, v: V, look: Look) {
        let look = Look { rgb, tint: true, aux: k, ..look };
        self.put(P::Dust, at, spread, v, look);
    }

    fn state(&self, p: [i32; 3]) -> Option<mod_api::BlockState> {
        self.level.block_state(&*self.host, p)
    }
    fn is_air(&self, s: mod_api::BlockState) -> bool {
        use mod_api::HostBlockStates;
        self.host.block_states().is_air(s).unwrap_or(true)
    }
    fn fluid(&self, p: [i32; 3]) -> bool {
        self.level.fluid_height(&*self.host, p).is_some_and(|h| h > 0.0)
    }
    fn solid(&self, p: [i32; 3]) -> bool {
        self.level.block_floor_height(&*self.host, p).is_some_and(|h| h.is_finite())
    }

    /// `groundPoint`: o topo do primeiro bloco solido (ou liquido) abaixo, ate `depth`.
    fn ground_point(&self, p: V, depth: i32) -> V {
        let (x, z) = (p[0].floor() as i32, p[2].floor() as i32);
        let mut y = (p[1] + 0.5).floor() as i32;
        for _ in 0..depth {
            if let Some(s) = self.state([x, y, z]) {
                if !self.is_air(s) && (self.solid([x, y, z]) || self.fluid([x, y, z])) {
                    return [p[0], y as f64 + 1.0, p[2]];
                }
            }
            y -= 1;
        }
        p
    }
    /// `groundState`: o bloco sob o ponto (nao ar, nao liquido) e sua cor.
    fn ground_state(&self, g: V) -> Option<Ground> {
        use mod_api::HostBlockStates;
        let pos = [g[0].floor() as i32, (g[1] - 0.5).floor() as i32, g[2].floor() as i32];
        let s = self.state(pos)?;
        if self.is_air(s) || self.fluid(pos) {
            return None;
        }
        let states = self.host.block_states();
        let rgba = states.map_color(s).and_then(|m| states.map_color_rgba(m)).filter(|c| c[0] as u32 + c[1] as u32 + c[2] as u32 > 0);
        let c = rgba.map_or([0.55, 0.45, 0.33], |c| [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]);
        Some(Ground::Block(c))
    }
    fn is_water(&self, p: V) -> bool {
        self.fluid([p[0].floor() as i32, (p[1] - 0.5).floor() as i32, p[2].floor() as i32])
    }
    fn surface(&self, p: V) -> V {
        let (x, z) = (p[0].floor() as i32, p[2].floor() as i32);
        let mut y = (p[1] + 0.1).floor() as i32;
        for _ in 0..48 {
            if !self.fluid([x, y, z]) {
                break;
            }
            y += 1;
        }
        [p[0], y as f64, p[2]]
    }
    fn water_at(&self, p: V) -> Option<V> {
        if self.is_water(up(p, 0.6)) {
            return Some(self.surface(p));
        }
        let (x, z) = (p[0].floor() as i32, p[2].floor() as i32);
        let mut y = p[1].floor() as i32;
        for _ in 0..30 {
            if self.fluid([x, y, z]) {
                return Some([p[0], y as f64 + 1.0, p[2]]);
            }
            match self.state([x, y, z]) {
                Some(s) if self.is_air(s) => {}
                _ => return None,
            }
            y -= 1;
        }
        None
    }

    // ---- `ClientFx.play` ---------------------------------------------------------------------

    fn play(&mut self, m: &Msg) {
        use kind::*;
        let pos = m.pos;
        let size = m.size;
        let dir = [m.dir[0] as f64, m.dir[1] as f64, m.dir[2] as f64];
        let metal = m.flags & FLAG_METAL != 0;
        match m.kind {
            IMPACT => self.impact(pos, size, unit(dir), metal),
            SLAM => self.slam(pos, size),
            STEP => self.step(pos, size),
            BLAST => self.blast(pos, size),
            PLASMA_BLAST => {
                let s = if size >= 2.5 && self.at_the_eye(pos) { size * 0.33 } else { size };
                self.plasma(pos, s)
            }
            ACID_SPLASH => self.acid(pos, size),
            ROAR => self.roar(pos, unit(dir), size),
            ARC => self.arc(pos, add(pos, dir), size),
            BLOOD => self.blood(pos, unit(dir), size),
            COLLAPSE => self.collapse(pos, size),
            SONIC_BOOM => self.boom(pos, unit(dir), size),
            BEAM => {
                let s = if size >= 3.0 && self.at_the_eye(pos) { size * 0.45 } else { size };
                self.beam(pos, dir, s)
            }
            THRUST => {
                if m.flags & FLAG_STEADY != 0 {
                    self.steady_thrust(pos, unit(dir), size)
                } else {
                    self.thrust(pos, unit(dir), size)
                }
            }
            WAKE => self.run_wake(pos, dir, size as f64, m.flags as f64),
            FLAME_JET => self.flame_jet(pos, dir, size),
            DETONATION => self.detonation(pos, size),
            TELL => self.tell(pos, size),
            EMP_WAVE => self.emp_wave(pos, size),
            GIANT_STEP => self.giant_step(pos, size),
            GIANT_BLOW => self.giant_blow(pos, size, unit(dir), metal),
            GIANT_SHOT => self.giant_shot(pos, size, dir),
            GIANT_RING => self.giant_ring(pos, size),
            GIANT_WADE => self.giant_wade(pos, size, unit(dir)),
            GIANT_CHARGE => self.giant_charge(pos, size),
            GIANT_BLOOD => self.giant_blood(pos, unit(dir), size),
            GIANT_IMPACT => self.giant_impact(pos, size, dir[0] as f32),
            _ => {}
        }
    }

    fn giant_impact(&mut self, c: V, r: f32, k: f32) {
        let g = self.ground_point(c, 10);
        let ground = self.ground_state(g);
        let wet = self.is_water(g) || self.is_water(up(c, 0.5));
        let hard = (0.5 + 0.5 * k).clamp(0.5, 1.5);
        let rf = r as f64;
        for i in 0..3 {
            let p = [g[0] + self.g(2.0), g[1] + 1.5 + i as f64 * 3.0, g[2] + self.g(2.0)];
            self.flash(p);
        }
        for _ in 0..(2 + (3.0 * hard) as i32) {
            let p = [g[0] + self.g(0.08 * rf), g[1] + 1.0 + self.r.d() * 3.0, g[2] + self.g(0.08 * rf)];
            self.emitter(p);
        }
        for ring_i in 0..2 {
            let n = self.n((160.0 * hard) as f64);
            for i in 0..n {
                let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
                let o = ring(a);
                let at = up(add(g, mul(o, 2.0 + ring_i as f64)), 0.6 + ring_i as f64 * 1.2);
                let v = up(mul(o, rf * (0.052 - ring_i as f64 * 0.008)), 0.01);
                let sc = self.rr(5.0, 8.0) as f32 * if r > 20.0 { 1.5 } else { 1.0 };
                let life = 22 + self.r.int(6);
                self.put(P::Cloud, at, 0.3, v, Look::s(sc).life(life));
            }
        }
        let n = self.n((120.0 * hard) as f64);
        for i in 0..n {
            let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
            let o = ring(a);
            let life = 50 + self.r.int(30);
            let (d0, h0) = (self.rr(1.0, 4.0), self.rr(1.5, 4.0));
            let at = up(add(g, mul(o, d0)), h0);
            let v = up(mul(o, rf * self.rr(0.75, 1.0) / life as f64), self.rr(0.0, 0.025));
            if wet {
                let s = self.rr(10.0, 16.0);
                self.puff(at, 0.8, v, s, life + 20, 0.9, 0.95, 1.0);
            } else {
                let s = self.rr(10.0, 18.0);
                self.puff(at, 0.8, v, s, life + 30, 0.68, 0.6, 0.48);
            }
        }
        for _ in 0..self.n((60.0 * hard) as f64) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let v = up(mul(o, rf * self.rr(0.2, 0.4) / 70.0), self.rr(0.0, 0.015));
            let at = up(add(g, mul(o, self.rr(2.0, 0.25 * rf))), self.rr(2.0, 6.0));
            let (s, life) = (self.rr(12.0, 20.0), 90 + self.r.int(50));
            self.puff(at, 1.0, v, s, life, 0.62, 0.56, 0.46);
        }
        for _ in 0..self.n((70.0 * hard) as f64) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let at = up(add(g, mul(o, self.rr(0.5, 0.2 * rf))), 0.6);
            let sh = (hard as f64).sqrt();
            let v = up(mul(o, self.rr(0.2, 0.7) * sh), self.rr(0.6, 1.5) * sh);
            if wet {
                self.put(P::FallingWater, at, 0.5, v, Look::s(8.0));
                self.put(P::Splash, at, 0.5, v, Look::s(10.0));
            } else if let Some(gr) = ground {
                let (s, life) = (self.rr(10.0, 24.0) as f32, 40 + self.r.int(30));
                self.clod(gr, at, 0.5, v, s, life);
            }
        }
        let n = 6 + (6.0 * hard) as i32;
        for i in 0..n {
            let a = (i as f64 + self.r.d() * 0.5) * TAU_F / n as f64;
            let d = self.rr(0.15, 0.45) * rf;
            let p = [g[0] + a.cos() * d, g[1] + self.rr(1.0, 4.0), g[2] + a.sin() * d];
            self.raw(P::SonicBoom, p, 0.0);
        }
        for _ in 0..self.n((26.0 * hard) as f64) {
            let at = [g[0] + self.g(0.06 * rf), g[1] + self.rr(1.0, 4.0), g[2] + self.g(0.06 * rf)];
            let v = [self.g(0.02), self.rr(0.08, 0.22) * hard as f64, self.g(0.02)];
            let (s, life) = (self.rr(12.0, 22.0), 100 + self.r.int(60));
            self.puff(at, 1.2, v, s, life, 0.58, 0.53, 0.45);
        }
    }

    fn giant_blood(&mut self, p: V, d: V, a: f32) {
        let to_eye = sub(self.eye, p);
        let near = len(to_eye);
        if near < 22.0 {
            return;
        }
        let eye_way = mul(to_eye, 1.0 / near);
        let close = near < 40.0;
        let af = a as f64;
        for _ in 0..self.n((36.0 * a) as f64) {
            let v = self.cone(d, 0.75);
            let w = if close { away(v, eye_way) } else { v };
            let v = mul(w, self.rr(0.5, 1.5));
            let (s, life) = (self.rr(6.0, 12.0) as f32, 60 + self.r.int(40));
            self.blue_glob(p, 1.5 * af, v, s, life);
        }
        for _ in 0..self.n((12.0 * a) as f64) {
            let v = mul(self.cone(d, 0.7), self.rr(0.15, 0.5));
            self.put(P::Ink, p, 1.8 * af, v, Look::s(5.0));
        }
        for _ in 0..self.n((16.0 * a) as f64) {
            let v = mul(self.cone(d, 0.8), self.rr(0.05, 0.25));
            let life = 20 + self.r.int(15);
            self.dust(BLUE, 3.0, p, 1.6 * af, v, Look::s(3.0).life(life));
        }
        for _ in 0..self.n((30.0 * a) as f64) {
            let q = [p[0] + self.g(5.0 * af), p[1] + self.g(3.0 * af), p[2] + self.g(5.0 * af)];
            self.raw(P::FallingWater, q, 0.0);
        }
    }

    fn giant_ring(&mut self, c: V, r: f32) {
        let n = self.n(1.0 + r as f64 * 0.15);
        for i in 0..n {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let from = up(add(c, mul(o, r as f64)), 4.0);
            let mut wet = self.is_water(from);
            let g = if wet { self.surface(from) } else { self.ground_point(from, 12) };
            wet = wet || self.is_water(g);
            let v = up(mul(o, self.rr(0.05, 0.16)), self.rr(0.0, 0.03));
            let (s, life) = (self.rr(8.0, 13.0), 30 + self.r.int(18));
            let (cr, cg, cb) = if wet { (0.78, 0.88, 1.0) } else { (0.66, 0.58, 0.46) };
            self.puff(up(g, if wet { 0.6 } else { 2.0 }), 0.5, v, s, life, cr, cg, cb);
            if let Some(gr) = self.ground_state(g) {
                if i % 3 == 0 {
                    let v = up(mul(o, self.rr(0.1, 0.3)), self.rr(0.35, 0.7));
                    let (s, life) = (self.rr(8.0, 16.0) as f32, 20 + self.r.int(20));
                    self.clod(gr, up(g, 0.6), 0.5, v, s, life);
                }
            }
        }
    }

    fn giant_step(&mut self, c: V, s: f32) {
        if let Some(sea) = self.water_at(c) {
            self.water_step(sea, s);
            return;
        }
        let g = self.ground_point(c, 8);
        let ground = self.ground_state(g);
        let wet = self.is_water(up(c, 0.3)) || self.is_water(g);
        let sf = s as f64;
        let sp = sf.sqrt();
        let n = self.n(2.4 * sf);
        for i in 0..n {
            let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
            let o = ring(a);
            let at = up(add(g, mul(o, self.rr(0.8, 1.6) * sf)), 2.5);
            let v = up(mul(o, self.rr(0.08, 0.2) * sp), self.rr(0.0, 0.03));
            if wet {
                let (sz, life) = (self.rr(9.0, 15.0), 45 + self.r.int(30));
                self.puff(at, 0.6, v, sz, life, 0.9, 0.95, 1.0);
            } else {
                let (sz, life) = (self.rr(7.0, 12.0), 45 + self.r.int(35));
                self.puff(at, 0.6, v, sz, life, 0.66, 0.58, 0.46);
            }
        }
        for _ in 0..self.n((4.0 * s) as f64) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let at = up(add(g, mul(o, self.rr(0.2, 1.2) * sf)), 0.5);
            let v = up(mul(o, self.rr(0.1, 0.3) * sp), self.rr(0.35, 0.7) * sp);
            if wet {
                self.put(P::FallingWater, at, 0.4, v, Look::s(6.0));
                self.put(P::Splash, at, 0.4, v, Look::s(8.0));
            } else if let Some(gr) = ground {
                let (sz, life) = (self.rr(10.0, 22.0) as f32, 24 + self.r.int(26));
                self.clod(gr, at, 0.4, v, sz, life);
            }
        }
    }

    fn water_step(&mut self, w: V, s: f32) {
        let sf = s as f64;
        let sp = sf.sqrt();
        let n = self.n((3.0 * s) as f64);
        for i in 0..n {
            let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
            let o = ring(a);
            let at = up(add(w, mul(o, self.rr(1.5, 2.5) * sf)), 0.6);
            let v = up(mul(o, self.rr(0.1, 0.22) * sp), self.rr(0.0, 0.02));
            let (sz, life) = (self.rr(5.0, 9.0), 30 + self.r.int(20));
            self.puff(at, 0.4, v, sz, life, 0.78, 0.88, 1.0);
        }
        for _ in 0..self.n((2.0 * s) as f64) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let at = up(add(w, mul(o, self.rr(0.4, 1.4) * sf)), 1.5);
            let v = up(mul(o, self.rr(0.02, 0.06)), self.rr(0.1, 0.2) * sp);
            let (sz, life) = (self.rr(6.0, 11.0), 22 + self.r.int(16));
            self.puff(at, 0.5, v, sz, life, 0.78, 0.88, 1.0);
        }
        for _ in 0..self.n((8.0 * s) as f64) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let at = up(add(w, mul(o, self.rr(0.2, 1.4) * sf)), 0.5);
            if !self.at_the_eye(at) {
                let v = up(mul(o, self.rr(0.1, 0.35) * sp), self.rr(0.5, 0.95) * sp);
                let (sz, life) = (self.rr(4.0, 8.0) as f32, 25 + self.r.int(15));
                self.put(P::Splash, at, 0.5, v, Look::s(sz).life(life));
            }
        }
    }

    fn giant_wade(&mut self, w: V, speed: f32, d: V) {
        let side = [-d[2], 0.0, d[0]];
        for _ in 0..self.n(1.5 + (3.0 * speed) as f64) {
            let sgn = if self.r.bool() { 1.0 } else { -1.0 };
            let o = normalize(add(mul(side, sgn), mul(d, self.rr(0.0, 0.8))));
            let at = up(add(w, mul(o, self.rr(1.5, 4.0))), 0.5);
            let v = up(mul(o, self.rr(0.05, 0.12)), 0.01);
            let (sz, life) = (self.rr(3.0, 6.0), 20 + self.r.int(15));
            self.puff(at, 0.4, v, sz, life, 0.78, 0.88, 1.0);
            let v = up(mul(o, self.rr(0.1, 0.25)), self.rr(0.15, 0.35));
            let sz = self.rr(5.0, 9.0) as f32;
            self.put(P::Splash, at, 0.4, v, Look::s(sz));
        }
    }

    fn giant_charge(&mut self, p: V, c: f32) {
        let r = 0.6 + 3.0 * c as f64;
        for _ in 0..self.n((2.0 + 5.0 * c) as f64) {
            let v = mul(self.sphere(), 0.01);
            let (sz, life) = ((self.rr(6.0, 10.0) + 14.0 * c as f64) as f32, 5 + self.r.int(4));
            self.put(P::SoulFlame, p, r * 0.6, v, Look::s(sz).life(life));
        }
        for _ in 0..self.n((3.0 + 4.0 * c) as f64) {
            let o = self.sphere();
            let at = add(p, mul(o, r + self.rr(6.0, 12.0)));
            let v = mul(o, -self.rr(0.5, 1.0));
            self.put(P::EndRod, at, 0.0, v, Look::s(2.5).life(10));
        }
        if c > 0.5 && self.r.int(3) == 0 {
            let a = add(p, mul(self.sphere(), r));
            let k = r + self.rr(3.0, 7.0);
            let b = add(p, mul(self.sphere(), k));
            self.bolt(a, b, 0.8, 2);
        }
    }

    fn giant_blow(&mut self, p: V, s: f32, d: V, metal: bool) {
        let sf = s as f64;
        let sp = sf.sqrt();
        let back = mul(d, -0.6);
        if s > 2.5 {
            for _ in 0..3 {
                let q = [p[0] + self.g(sf), p[1] + self.g(sf), p[2] + self.g(sf)];
                self.flash(q);
            }
            for _ in 0..(3 + (2.0 * s) as i32) {
                let q = [p[0] + self.g(1.6 * sf), p[1] + self.g(1.6 * sf), p[2] + self.g(1.6 * sf)];
                self.raw(P::Explosion, q, -2.5 * s);
            }
            for _ in 0..self.n(2.4 * sf) {
                let v = mul(normalize(add(self.sphere(), back)), self.rr(0.05, 0.25) * sp);
                let (sz, life) = (self.rr(24.0, 40.0) as f32, 10 + self.r.int(12));
                self.put(P::Flame, p, 0.6 * sf, v, Look::s(sz).life(life));
            }
        }
        for i in 0..3 {
            let at = sub(p, mul(d, i as f64 * sf * 0.5));
            self.put(P::SonicBoom, at, 0.0, [0.0; 3], Look::s((1.4 * sp) as f32));
        }
        let bs = basis(d);
        for ring_i in 0..2 {
            let n = self.n((4.0 * s) as f64);
            for i in 0..n {
                let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
                let o = add(mul(bs[0], a.cos()), mul(bs[1], a.sin()));
                let (sz, life) = (self.rr(8.0, 13.0), 50 + self.r.int(14));
                self.puff(add(p, mul(o, 0.5 * sf)), 0.3, mul(o, (0.42 - ring_i as f64 * 0.14) * sp), sz, life, 0.92, 0.92, 0.92);
            }
        }
        for _ in 0..self.n(if metal { 30.0 } else { 12.0 } * sf) {
            let v = mul(normalize(add(self.sphere(), back)), self.rr(1.5, 4.0) * sp);
            self.put(P::Spark, p, 0.3 * sf, v, Look::s(5.0));
        }
        for _ in 0..self.n(if metal { 16.0 } else { 8.0 } * sf) {
            let v = mul(normalize(add(self.sphere(), back)), self.rr(0.35, 0.9) * sp);
            self.put(P::Firework, p, 0.3 * sf, v, Look::s(3.0));
        }
        if metal {
            for _ in 0..self.n(10.0 * sf) {
                let v = up(mul(normalize(add(self.sphere(), back)), self.rr(0.3, 0.75) * sp), 0.3);
                let sz = self.rr(4.0, 7.0) as f32;
                self.metal_chip(p, 0.4 * sf, v, sz);
            }
        }
        for _ in 0..self.n(4.0 * sf) {
            let q = [p[0] + self.g(sf), p[1] + self.g(sf), p[2] + self.g(sf)];
            self.raw(P::Lava, q, 0.0);
        }
        for _ in 0..self.n(2.5 * sf) {
            let v = up(mul(self.sphere(), self.rr(0.02, 0.07)), 0.015);
            let (sz, life) = (self.rr(14.0, 24.0), 70 + self.r.int(50));
            self.puff(p, sf, v, sz, life, 0.42, 0.42, 0.44);
        }
        let gp = self.ground_point(p, (16.0 * s) as i32);
        if gp[1] < p[1] {
            let ground = self.ground_state(gp);
            let wet = self.is_water(gp);
            let n = self.n(4.0 * sf);
            for i in 0..n {
                let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
                let o = ring(a);
                let at = up(add(gp, mul(o, 1.2 * sf)), 1.5);
                let v = up(mul(o, self.rr(0.14, 0.3) * sp), self.rr(0.0, 0.03));
                let (sz, life) = (self.rr(9.0, 15.0), 50 + self.r.int(25));
                let (cr, cg, cb) = if wet { (0.78, 0.88, 1.0) } else { (0.66, 0.58, 0.46) };
                self.puff(at, 0.5, v, sz, life, cr, cg, cb);
                if let Some(gr) = ground {
                    let v = up(mul(o, self.rr(0.1, 0.3) * sp), self.rr(0.2, 0.5));
                    let sz = self.rr(10.0, 18.0) as f32;
                    self.clod(gr, at, 0.4, v, sz, 0);
                }
            }
        }
    }

    fn giant_shot(&mut self, p: V, s: f32, span: V) {
        let d = unit(span);
        let sf = s as f64;
        let sp = sf.sqrt();
        let pilot = self.at_the_eye(p);
        if !pilot {
            for _ in 0..3 {
                let q = [p[0] + self.g(sf), p[1] + self.g(sf), p[2] + self.g(sf)];
                self.flash(q);
            }
        }
        for _ in 0..self.n(7.0 * sf) {
            let at = add(p, mul(d, self.rr(0.0, 4.0 * sf)));
            let v = mul(self.cone(d, 0.2), self.rr(0.5, 1.4) * sp);
            let sz = (self.rr(10.0, 18.0) * if pilot { 0.33 } else { 1.0 }) as f32;
            let life = 8 + self.r.int(8);
            self.put(P::SoulFlame, at, 0.4 * sf, v, Look::s(sz).life(life));
        }
        for _ in 0..self.n(2.4 * sf) {
            let v = mul(self.cone(d, 0.5), self.rr(0.5, 1.2) * sp);
            let life = 14 + self.r.int(12);
            self.put(P::EndRod, p, 0.4 * sf, v, Look::s(4.0).life(life));
        }
        let bs = basis(d);
        let n = self.n(4.0 * sf);
        for i in 0..n {
            let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
            let o = add(mul(bs[0], a.cos()), mul(bs[1], a.sin()));
            let v = sub(mul(o, self.rr(0.2, 0.42) * sp), mul(d, 0.08 * sp));
            let (sz, life) = (self.rr(5.0, 8.0), 50 + self.r.int(25));
            self.puff(add(p, mul(o, 0.6 * sf)), 0.3, v, sz, life, 0.85, 0.9, 1.0);
        }
        let gp = self.ground_point(p, (16.0 * s) as i32);
        if gp[1] < p[1] {
            let ground = self.ground_state(gp);
            let n = self.n(3.0 * sf);
            for i in 0..n {
                let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
                let o = ring(a);
                let at = up(add(gp, mul(o, 1.2 * sf)), 1.5);
                let v = up(mul(o, self.rr(0.14, 0.3) * sp), self.rr(0.0, 0.03));
                let (sz, life) = (self.rr(6.0, 10.0), 50 + self.r.int(20));
                self.puff(at, 0.5, v, sz, life, 0.66, 0.58, 0.46);
                if let Some(gr) = ground {
                    let v = up(mul(o, self.rr(0.1, 0.25) * sp), self.rr(0.15, 0.4));
                    let sz = self.rr(10.0, 16.0) as f32;
                    self.clod(gr, at, 0.4, v, sz, 0);
                }
            }
        }
    }

    fn emp_wave(&mut self, c: V, reach: f32) {
        let g = up(self.ground_point(c, 12), 0.7);
        let rf = reach as f64;
        self.flash(up(c, 4.0));
        self.flash(up(g, 1.0));
        for ring_i in 0..3 {
            let k = 0.82 + 0.12 * ring_i as f64;
            let n = self.n(110.0);
            for i in 0..n {
                let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
                let o = ring(a);
                let at = add(g, mul(o, 2.5));
                let v = up(mul(o, k * rf / 10.0), self.rr(0.0, 0.04));
                let life = 22 + self.r.int(5);
                self.put(P::EndRod, at, 0.3, v, Look::s(3.5).life(life));
                let v = up(mul(o, k * rf / 15.5), self.rr(0.0, 0.08));
                let life = 22 + self.r.int(5);
                self.put(P::Spark, at, 0.5, v, Look::s(5.0).life(life));
                if i % 2 == 0 {
                    let v = up(mul(o, k * rf / 15.5), self.rr(0.0, 0.03));
                    let (life, sz) = (20 + self.r.int(6), self.rr(6.0, 10.0) as f32);
                    self.put(P::SoulFlame, at, 0.4, v, Look::s(sz).life(life));
                }
                if i % 3 == 0 {
                    let v = up(mul(o, k * rf / 15.5), self.rr(0.05, 0.15));
                    self.dust(BLUE, 3.0, at, 0.6, v, Look::default().life(24));
                }
            }
        }
        for _ in 0..self.n(70.0) {
            let v = self.sphere();
            let v = normalize([v[0], v[1].abs() * 0.8 + 0.1, v[2]]);
            let life = 14 + self.r.int(6);
            self.put(P::EndRod, up(c, 3.0), 0.5, mul(v, rf / 12.0), Look::s(3.0).life(life));
        }
        let n = self.n(8.0).max(3);
        for i in 0..n {
            let a = (i as f64 + self.r.d() * 0.6) * TAU_F / n as f64;
            let o = ring(a);
            let to = up(add(g, mul(o, self.rr(0.22, 0.4) * rf)), self.rr(0.0, 1.5));
            self.bolt(up(g, 1.5), to, 1.6, 3);
        }
    }

    fn tell(&mut self, p: V, cat: f32) {
        self.flash(p);
        let r = 0.7 + 0.25 * cat as f64;
        for _ in 0..self.n((14.0 + 3.0 * cat) as f64) {
            let v = mul(self.sphere(), self.rr(0.25, 0.5) * r);
            let life = 6 + self.r.int(5);
            self.put(P::EndRod, p, 0.2 * r, v, Look::s(2.5).life(life));
        }
        for _ in 0..self.n((10.0 + 2.0 * cat) as f64) {
            let v = mul(self.sphere(), self.rr(0.6, 1.2) * r);
            self.put(P::Spark, p, 0.3 * r, v, Look::s(2.5));
        }
    }

    fn detonation(&mut self, p: V, s: f32) {
        let sf = s as f64;
        for i in 0..3 {
            let q = [p[0] + self.g(sf), p[1] + self.g(sf) + i as f64 * sf, p[2] + self.g(sf)];
            self.flash(q);
        }
        for _ in 0..(3 + s as i32) {
            let q = [p[0] + self.g(1.2 * sf), p[1] + self.rr(0.0, 1.5 * sf), p[2] + self.g(1.2 * sf)];
            self.emitter(q);
        }
        for _ in 0..self.n(70.0 * sf) {
            let v = self.sphere();
            let at = up(add(p, mul(v, self.rr(0.2, 1.0) * sf)), sf * 0.6);
            let vel = up(mul(v, self.rr(0.03, 0.12) * sf), 0.04);
            let (sz, life) = (self.rr(12.0, 22.0) as f32, 18 + self.r.int(22));
            self.put(P::Flame, at, 0.2, vel, Look::s(sz).life(life));
        }
        for _ in 0..self.n(24.0 * sf) {
            let v = mul(self.sphere(), self.rr(0.02, 0.08) * sf);
            let (sz, life) = (self.rr(8.0, 14.0) as f32, 10 + self.r.int(8));
            self.put(P::SoulFlame, up(p, sf * 0.6), 0.4 * sf, v, Look::s(sz).life(life));
        }
        for _ in 0..self.n(16.0 * sf) {
            let v = mul(self.sphere(), self.rr(0.2, 0.6) * sf.sqrt());
            let life = 20 + self.r.int(20);
            self.put(P::EndRod, up(p, sf * 0.6), 0.3 * sf, v, Look::s(2.5).life(life));
        }
        for _ in 0..self.n(40.0 * sf) {
            let v = mul(normalize(up(self.sphere(), 0.4)), self.rr(0.6, 1.6) * sf.sqrt());
            self.put(P::Firework, p, 0.4 * sf, v, Look::s(2.0));
        }
        for _ in 0..self.n(12.0 * sf) {
            let q = [p[0] + self.g(sf), p[1] + self.g(sf), p[2] + self.g(sf)];
            self.raw(P::Lava, q, 0.0);
        }
        let gp = self.ground_point(p, 8);
        let ground = self.ground_state(gp);
        let n = self.n(90.0);
        for i in 0..n {
            let a = (i as f32 * std::f32::consts::TAU / n as f32) as f64;
            let o = ring(a);
            let at = up(add(gp, mul(o, sf * 0.6)), 0.4);
            let v = up(mul(o, self.rr(1.0, 1.5)), 0.02);
            let sz = self.rr(4.0, 6.5) as f32;
            self.put(P::Cloud, at, 0.2, v, Look::s(sz));
            if let Some(gr) = ground {
                if i % 3 == 0 {
                    let v = up(mul(o, self.rr(0.6, 1.1)), self.rr(0.3, 0.7));
                    self.clod(gr, at, 0.3, v, 3.0, 0);
                }
            }
        }
        for _ in 0..self.n((10.0 + 2.0 * s) as f64) {
            let at = up(p, self.rr(0.0, 2.0 * sf));
            let v = [self.g(0.02), self.rr(0.18, 0.32), self.g(0.02)];
            self.put(P::Signal, at, 0.5 * sf, v, Look::s(2.2));
        }
        let n = self.n(30.0);
        for i in 0..n {
            let a = (i as f32 * std::f32::consts::TAU / n as f32) as f64;
            let o = ring(a);
            let v = up(mul(o, self.rr(0.15, 0.3)), 0.12);
            let life = 60 + self.r.int(30);
            self.put(P::LargeSmoke, up(p, 3.0 * sf), 0.3 * sf, v, Look::s(5.0).life(life));
        }
        for _ in 0..self.n(30.0 * sf) {
            let v = up(mul(self.sphere(), self.rr(0.05, 0.2)), 0.08);
            let sz = self.rr(3.5, 5.0) as f32;
            self.put(P::LargeSmoke, p, 0.8 * sf, v, Look::s(sz));
        }
        for i in 0..self.n(50.0 * sf) {
            let q = [p[0] + self.g(4.0 * sf), p[1] + self.rr(0.0, 4.0 * sf), p[2] + self.g(4.0 * sf)];
            self.ash(i % 3 == 0, q);
        }
    }

    fn flame_jet(&mut self, p: V, span: V, s: f32) {
        let reach = len(span).max(4.0);
        let d = unit(span);
        let close = dist2(self.eye, p) < 16.0 * 16.0;
        let start = if close { add(p, mul(d, 4.0)) } else { p };
        let sf = s as f64;
        for i in 0..self.n(if close { 10.0 } else { 30.0 } * sf) {
            let k = if i % 4 == 0 { P::SoulFlame } else { P::Flame };
            let v = mul(self.cone(d, 0.18), self.rr(0.9, 1.6) * reach / 15.0);
            let sz = if close { self.rr(5.0, 8.0) } else { self.rr(9.0, 15.0) } as f32;
            let life = 13 + self.r.int(6);
            self.put(k, start, 0.3, v, Look::s(sz).life(life));
        }
        for _ in 0..self.n(if close { 2.0 } else { 6.0 } * sf) {
            let at = add(p, mul(d, self.rr(2.0, reach * 0.8)));
            let v = up(mul(self.cone(d, 0.4), 0.15), 0.06);
            self.put(P::LargeSmoke, at, 0.8, v, Look::s(3.5));
        }
        for _ in 0..self.n(2.0 * sf) {
            let at = add(p, mul(d, self.rr(1.0, reach)));
            self.raw(P::Lava, at, 0.0);
        }
    }

    fn impact(&mut self, p: V, s: f32, d: V, metal: bool) {
        let sf = s as f64;
        self.flash(p);
        for _ in 0..(1 + s as i32) {
            let q = [p[0] + self.g(0.5 * sf), p[1] + self.g(0.5 * sf), p[2] + self.g(0.5 * sf)];
            self.raw(P::Explosion, q, (-0.6 * sf) as f32);
        }
        if s >= 1.8 {
            self.raw(P::SonicBoom, p, 0.0);
        }
        let sp = sf.max(0.5).sqrt();
        let back = mul(d, -0.6);
        for _ in 0..self.n(if metal { 46.0 } else { 16.0 } * sf) {
            let v = normalize(add(self.sphere(), back));
            let v = mul(v, self.rr(0.25, 0.7) * sp);
            self.put(P::Firework, p, 0.3 * sf, v, Look::s(2.0));
        }
        for _ in 0..self.n(if metal { 34.0 } else { 10.0 } * sf) {
            let v = mul(normalize(add(self.sphere(), back)), self.rr(1.5, 4.0) * sp);
            self.put(P::Spark, p, 0.2 * sf, v, Look::s(3.5));
        }
        for _ in 0..self.n(14.0 * sf) {
            let v = mul(normalize(add(self.sphere(), back)), self.rr(0.5, 1.2) * sp);
            self.put(P::Crit, p, 0.3 * sf, v, Look::s(3.5));
        }
        if metal {
            for _ in 0..self.n(12.0 * sf) {
                let v = up(mul(normalize(add(self.sphere(), back)), self.rr(0.3, 0.7) * sp), 0.25);
                self.metal_chip(p, 0.3 * sf, v, 1.8);
            }
        }
        for _ in 0..self.n(if metal { 5.0 } else { 3.0 } * sf) {
            let q = [p[0] + self.g(0.4 * sf), p[1] + self.g(0.4 * sf), p[2] + self.g(0.4 * sf)];
            self.raw(P::Lava, q, 0.0);
        }
        let bs = basis(d);
        let n = self.n(22.0 + 10.0 * sf);
        for i in 0..n {
            let a = (i as f32 * std::f32::consts::TAU / n as f32) as f64;
            let o = add(mul(bs[0], a.cos()), mul(bs[1], a.sin()));
            self.put(P::Poof, add(p, mul(o, 0.5)), 0.05, mul(o, 0.35 * sp), Look::s(2.0));
        }
        for _ in 0..self.n(8.0 * sf) {
            let v = mul(self.sphere(), self.rr(0.04, 0.14));
            let sz = self.rr(2.0, 3.2) as f32;
            self.put(P::LargeSmoke, p, 0.5 * sf, v, Look::s(sz));
        }
        for _ in 0..self.n(1.5 * sf) {
            let v = up(mul(self.sphere(), 0.02), 0.03);
            self.put(P::Cosy, p, 0.6 * sf, v, Look::default());
        }
    }

    fn slam(&mut self, c: V, r: f32) {
        let g = self.ground_point(c, 6);
        let ground = self.ground_state(g);
        let wet = self.is_water(g);
        let rf = r as f64;
        self.flash(up(g, 1.0));
        for _ in 0..(3 + (r / 2.0) as i32) {
            let q = [g[0] + self.g(0.35 * rf), g[1] + 0.5 + self.r.d() * 2.0, g[2] + self.g(0.35 * rf)];
            self.raw(P::Explosion, q, -1.6);
        }
        for i in 0..3 {
            let q = [g[0] + self.g(0.6), g[1] + 0.8 + i as f64 * 1.2, g[2] + self.g(0.6)];
            self.raw(P::SonicBoom, q, 0.0);
        }
        let scale = (rf / 6.0).sqrt();
        for ring_i in 0..3 {
            let speed = (0.5 + 0.28 * ring_i as f64) * scale;
            let n = self.n(36.0 + 5.0 * rf);
            for i in 0..n {
                let a = (i as f32 * std::f32::consts::TAU / n as f32) as f64 + self.r.d() * 0.2;
                let o = ring(a);
                let at = up(add(g, mul(o, 1.0 + ring_i as f64 * 0.7)), 0.3);
                if wet {
                    let v = up(mul(o, speed), self.rr(0.3, 0.7));
                    self.put(P::Splash, at, 0.2, v, Look::s(2.5));
                    self.put(P::Bubble, at, 0.4, mul(o, speed * 0.4), Look::default());
                } else if let Some(gr) = ground {
                    let v = up(mul(o, speed * self.rr(0.8, 1.2)), self.rr(0.15, 0.45));
                    let sz = self.rr(2.0, 3.6) as f32;
                    self.clod(gr, at, 0.3, v, sz, 0);
                }
                let sz = self.rr(2.5, 4.2) as f32;
                self.put(P::Cloud, at, 0.2, up(mul(o, speed * 0.9), 0.04), Look::s(sz));
                if i % 2 == 0 {
                    self.put(P::LargeSmoke, at, 0.2, up(mul(o, speed * 0.45), 0.02), Look::s(3.0));
                }
            }
        }
        for _ in 0..self.n(26.0 + 3.0 * rf) {
            let at = [g[0] + self.g(0.3 * rf), g[1] + 0.4, g[2] + self.g(0.3 * rf)];
            let v = [self.g(0.25), self.rr(0.6, 1.35), self.g(0.25)];
            if wet {
                self.put(P::FallingWater, at, 0.2, v, Look::s(2.5));
                self.put(P::Splash, at, 0.2, v, Look::s(3.0));
            } else if let Some(gr) = ground {
                let sz = self.rr(2.2, 4.2) as f32;
                self.clod(gr, at, 0.2, v, sz, 0);
            }
        }
        if let (Some(gr), false) = (ground, wet) {
            for _ in 0..self.n(20.0 + 2.0 * rf) {
                let q = [g[0] + self.g(rf * 0.6), g[1] + self.rr(1.0, 6.0), g[2] + self.g(rf * 0.6)];
                self.falling_dust(gr, q);
            }
        }
        for _ in 0..self.n(2.0 + rf / 4.0) {
            let at = [g[0] + self.g(0.4 * rf), g[1] + 0.5, g[2] + self.g(0.4 * rf)];
            let v = [self.g(0.01), self.rr(0.08, 0.14), self.g(0.01)];
            self.put(P::Signal, at, 0.2, v, Look::s(1.4));
        }
        for _ in 0..self.n(8.0 + rf) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            self.put(P::Cosy, up(add(g, mul(o, rf * 0.5)), 0.4), 0.5, up(mul(o, 0.04), 0.01), Look::s(1.8));
        }
        for _ in 0..self.n(rf) {
            let q = [g[0] + self.g(0.4 * rf), g[1] + 0.5, g[2] + self.g(0.4 * rf)];
            self.raw(P::Lava, q, 0.0);
        }
    }

    fn step(&mut self, c: V, w: f32) {
        let g = self.ground_point(c, 3);
        let ground = self.ground_state(g);
        let wet = self.is_water(up(c, 0.3)) || self.is_water(g);
        let wf = w as f64;
        for _ in 0..self.n(10.0 + 10.0 * wf) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let at = up(add(g, mul(o, self.rr(0.6, 1.4) * wf)), 0.2);
            let v = up(mul(o, self.rr(0.12, 0.32) * wf), 0.02);
            self.put(P::Cloud, at, 0.1, v, Look::s((1.5 + wf) as f32));
            if wet {
                let v = up(mul(o, 0.2 * wf), self.rr(0.2, 0.5));
                self.put(P::Splash, at, 0.2, v, Look::s(2.0));
            } else if let Some(gr) = ground {
                let v = up(mul(o, self.rr(0.1, 0.25) * wf), self.rr(0.15, 0.4));
                self.clod(gr, at, 0.2, v, (1.4 + 0.7 * wf) as f32, 0);
            }
        }
        if let (true, Some(gr), false) = (w >= 1.4, ground, wet) {
            for _ in 0..self.n(4.0 * wf) {
                let v = [self.g(0.15), self.rr(0.4, 0.8), self.g(0.15)];
                self.clod(gr, up(g, 0.3), 0.4 * wf, v, 2.2, 0);
            }
        }
        if let (Some(gr), false) = (ground, wet) {
            for _ in 0..self.n(3.0 * wf) {
                let q = [g[0] + self.g(wf), g[1] + self.rr(0.5, 2.5), g[2] + self.g(wf)];
                self.falling_dust(gr, q);
            }
        }
        if w >= 2.0 {
            let v = [self.g(0.02), 0.015, self.g(0.02)];
            self.put(P::Cosy, up(g, 0.4), wf * 0.6, v, Look::s(1.4));
        }
    }

    fn blast(&mut self, p: V, s: f32) {
        let sf = s as f64;
        self.flash(p);
        if s > 2.0 {
            self.flash(up(p, sf * 0.5));
        }
        for _ in 0..(2 + (2.0 * s) as i32) {
            let q = [p[0] + self.g(0.6 * sf), p[1] + self.g(0.5 * sf), p[2] + self.g(0.6 * sf)];
            self.raw(P::Explosion, q, -0.5 * s);
        }
        if s >= 2.0 {
            self.raw(P::SonicBoom, p, 0.0);
        }
        let sp = sf.max(0.5).powf(0.7);
        for _ in 0..self.n(30.0 * sf) {
            let v = mul(self.sphere(), self.rr(0.06, 0.3) * sp);
            let sz = self.rr(6.0, 11.0) as f32;
            self.put(P::Flame, p, 0.3 * sf, v, Look::s(sz));
        }
        for _ in 0..self.n(20.0 * sf) {
            let v = mul(normalize(up(self.sphere(), 0.3)), self.rr(0.3, 0.8) * sp);
            self.put(P::Firework, p, 0.2 * sf, v, Look::default());
        }
        for _ in 0..self.n(2.4 * sf) {
            let q = [p[0] + self.g(0.5 * sf), p[1] + self.g(0.5 * sf), p[2] + self.g(0.5 * sf)];
            self.raw(P::Lava, q, 0.0);
        }
        for _ in 0..self.n(16.0 * sf) {
            let v = up(mul(self.sphere(), self.rr(0.05, 0.16)), 0.03);
            self.put(P::LargeSmoke, p, 0.5 * sf, v, Look::s(3.0));
        }
        for i in 0..self.n(2.0 * sf) {
            let v = [self.g(0.01), self.rr(0.05, 0.09), self.g(0.01)];
            self.put(P::Cosy, up(p, i as f64 * 0.6), 0.4 * sf, v, Look::s(1.6));
        }
        for _ in 0..self.n(1.0 + sf / 2.0) {
            let v = [self.g(0.01), self.rr(0.09, 0.13), self.g(0.01)];
            self.put(P::Signal, p, 0.3 * sf, v, Look::default());
        }
        let n = self.n(16.0);
        for i in 0..n {
            let a = (i as f32 * std::f32::consts::TAU / n as f32) as f64;
            let o = ring(a);
            self.put(P::LargeSmoke, up(p, 1.2 * sf), 0.1, up(mul(o, 0.14 * sp), 0.04), Look::s(3.4));
        }
        for i in 0..self.n(30.0 * sf) {
            let q = [p[0] + self.g(2.5 * sf), p[1] + self.g(1.5 * sf), p[2] + self.g(2.5 * sf)];
            self.ash(i % 3 == 0, q);
        }
        let g = self.ground_point(p, 4);
        if g[1] < p[1] + 0.01 && p[1] - g[1] < 4.0 {
            self.step(g, (s * 1.2).min(3.0));
        }
    }

    fn plasma(&mut self, p: V, s: f32) {
        let sf = s as f64;
        if s < 2.5 || !self.at_the_eye(p) {
            self.flash(p);
        }
        for _ in 0..(1 + s as i32) {
            let q = [p[0] + self.g(0.4 * sf), p[1] + self.g(0.4 * sf), p[2] + self.g(0.4 * sf)];
            self.raw(P::Explosion, q, (-0.4 * sf) as f32);
        }
        if s >= 2.0 {
            self.raw(P::SonicBoom, p, 0.0);
        }
        let sp = sf.max(0.4).powf(0.7);
        let many = sf.min(4.0);
        for _ in 0..self.n(35.0 * many) {
            let v = mul(self.sphere(), self.rr(0.08, 0.32) * sp);
            let sz = self.rr(5.0, 9.0) as f32;
            self.put(P::SoulFlame, p, 0.25 * sf, v, Look::s(sz));
        }
        for _ in 0..self.n(14.0 * many) {
            let v = mul(self.sphere(), self.rr(0.15, 0.42) * sp);
            let life = 18 + self.r.int(14);
            self.put(P::EndRod, p, 0.2 * sf, v, Look::s(2.0).life(life));
        }
        for _ in 0..self.n(30.0 * many) {
            let v = mul(self.sphere(), self.rr(1.2, 3.0) * sp);
            self.put(P::Spark, p, 0.3 * sf, v, Look::s(3.5));
        }
        for _ in 0..self.n(20.0 * many) {
            let v = mul(self.sphere(), self.rr(0.08, 0.3) * sp);
            self.dust(PLASMA, 2.5, p, 0.4 * sf, v, Look::default());
        }
        for _ in 0..self.n(8.0 * sf) {
            let v = mul(self.sphere(), 0.15);
            self.put(P::Glow, p, 0.5 * sf, v, Look::default());
        }
        for _ in 0..self.n(4.0 * sf) {
            let v = [self.g(0.03), self.rr(0.04, 0.1), self.g(0.03)];
            self.put(P::Soul, p, 0.4 * sf, v, Look::s(1.5));
        }
        // O anel de onda de choque do Plasmacaster: 24 `POOF` saindo em circulo.
        let n = self.n(24.0);
        for i in 0..n {
            let a = (i as f32 * std::f32::consts::TAU / n as f32) as f64;
            let o = ring(a);
            self.put(P::Poof, p, 0.05, mul(o, 0.35 * sp), Look::s(2.0));
        }
        for _ in 0..self.n(6.0 * sf) {
            let v = up(mul(self.sphere(), 0.06), 0.03);
            self.put(P::LargeSmoke, p, 0.5 * sf, v, Look::s(2.5));
        }
        let g = self.ground_point(p, 4);
        if g[1] < p[1] + 0.01 && p[1] - g[1] < 3.0 {
            self.step(g, s.min(2.5));
        }
    }

    fn acid(&mut self, p: V, s: f32) {
        let sf = s as f64;
        for _ in 0..self.n(40.0 * sf) {
            let v = mul(self.hemi(), self.rr(0.1, 0.35));
            self.dust(ACID, 2.5, p, 0.4 * sf, v, Look::default());
        }
        for _ in 0..self.n(25.0 * sf) {
            let v = mul(self.hemi(), self.rr(0.2, 0.5));
            self.put(P::Clod, p, 0.4 * sf, v, Look::s(1.8).rgb(0.45, 0.85, 0.35));
        }
        for _ in 0..self.n(12.0 * sf) {
            let v = mul(self.hemi(), self.rr(0.04, 0.14));
            self.put(P::Sneeze, p, 0.8 * sf, v, Look::s(2.5));
        }
        for _ in 0..self.n(8.0 * sf) {
            let v = [self.g(0.02), self.rr(0.03, 0.08), self.g(0.02)];
            self.put(P::LargeSmoke, p, 0.8 * sf, v, Look::s(3.0));
        }
        for _ in 0..self.n(15.0 * sf) {
            self.put(P::BubblePop, p, sf, [0.0, 0.05, 0.0], Look::s(2.0));
        }
    }

    fn roar(&mut self, mouth: V, d: V, cat: f32) {
        for i in 0..(5 + (cat * 2.0) as i32) {
            let at = add(mouth, mul(d, 1.5 + i as f64 * 2.2));
            let q = [at[0] + self.g(0.3), at[1] + self.g(0.3), at[2] + self.g(0.3)];
            self.raw(P::SonicBoom, q, 0.0);
        }
        for _ in 0..self.n((40.0 + 20.0 * cat) as f64) {
            let v = mul(self.cone(d, 0.35), self.rr(0.6, 1.4));
            let sz = self.rr(2.5, 4.0) as f32;
            self.put(P::Cloud, mouth, 0.6, v, Look::s(sz));
        }
        for _ in 0..self.n(30.0) {
            let v = mul(self.cone(d, 0.5), self.rr(0.4, 0.9));
            self.put(P::Poof, mouth, 0.5, v, Look::s(2.0));
        }
        for _ in 0..self.n(20.0) {
            let v = mul(self.cone(d, 0.4), self.rr(0.3, 0.6));
            self.dust(BLUE, 3.0, mouth, 0.4, v, Look::default());
        }
        for _ in 0..self.n(10.0) {
            let v = mul(self.cone(d, 0.5), 0.3);
            self.put(P::Glow, mouth, 0.5, v, Look::default());
        }
        let g = self.ground_point(mouth, 40);
        let ground = self.ground_state(g);
        let ahead = [g[0] + d[0] * 6.0, g[1], g[2] + d[2] * 6.0];
        let n = self.n(48.0);
        for i in 0..n {
            let a = (i as f32 * std::f32::consts::TAU / n as f32) as f64;
            let o = ring(a);
            let at = up(add(ahead, mul(o, 2.0)), 0.3);
            let v = up(mul(o, self.rr(0.6, 1.0)), 0.03);
            self.put(P::Cloud, at, 0.3, v, Look::s(3.0));
            if let Some(gr) = ground {
                if i % 2 == 0 {
                    let v = up(mul(o, self.rr(0.4, 0.8)), self.rr(0.1, 0.3));
                    self.clod(gr, at, 0.3, v, 2.2, 0);
                }
            }
        }
    }

    fn arc(&mut self, a: V, b: V, s: f32) {
        self.bolt(a, b, s, 2);
        for _ in 0..self.n((16.0 * s) as f64) {
            let v = mul(self.sphere(), self.rr(1.5, 3.5));
            self.put(P::Spark, b, 0.2, v, Look::s(2.0));
        }
        if dist2(a, b) > 16.0 {
            self.flash(b);
        }
    }

    fn bolt(&mut self, a: V, b: V, s: f32, mut branches: i32) {
        let span = sub(b, a);
        let l = len(span);
        if l < 0.1 {
            return;
        }
        let d = mul(span, 1.0 / l);
        let bs = basis(d);
        let steps = ((l / 0.45) as i32).max(2);
        let jitter = (0.12 * l).min(1.6);
        let mut off = [0.0; 3];
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let j0 = self.g(jitter * 0.5);
            let j1 = self.g(jitter * 0.5);
            off = mul(add(add(off, mul(bs[0], j0)), mul(bs[1], j1)), 1.0 - t * t);
            let at = add(add(a, mul(span, t)), off);
            let k = s.max(0.6);
            self.put(P::Spark, at, 0.02, [0.0; 3], Look::s(3.5 * k));
            let v = mul(self.sphere(), 0.005);
            let life = 4 + self.r.int(4);
            self.put(P::EndRod, at, 0.02, v, Look::s(2.5 * k).life(life));
            if branches > 0 && i > 1 && i < steps - 1 && self.r.int(steps) < 2 {
                branches -= 1;
                let fork = add(at, mul(normalize(add(self.sphere(), d)), self.rr(1.5, 3.5)));
                self.bolt(at, fork, s * 0.6, 0);
            }
        }
    }

    fn blood(&mut self, p: V, d: V, a: f32) {
        let af = a as f64;
        for _ in 0..self.n(16.0 * af) {
            let v = mul(self.cone(d, 0.5), self.rr(0.25, 0.75));
            let (sz, life) = (self.rr(1.8, 3.2) as f32, 30 + self.r.int(20));
            self.blue_glob(p, 0.3 * af, v, sz, life);
        }
        for _ in 0..self.n(6.0 * af) {
            let v = mul(self.cone(d, 0.6), self.rr(0.1, 0.3));
            self.put(P::Ink, p, 0.4 * af, v, Look::s(1.8));
        }
        for _ in 0..self.n(8.0 * af) {
            let v = mul(self.cone(d, 0.6), self.rr(0.05, 0.2));
            let life = 8 + self.r.int(8);
            self.dust(BLUE, 3.0, p, 0.3 * af, v, Look::default().life(life));
        }
        for _ in 0..self.n(3.0 * af) {
            let v = mul(self.cone(d, 0.8), 0.15);
            self.put(P::Glow, p, 0.5 * af, v, Look::default());
        }
        for _ in 0..self.n(12.0 * af) {
            let q = [p[0] + self.g(0.8 * af), p[1] + self.g(0.6 * af), p[2] + self.g(0.8 * af)];
            self.raw(P::FallingWater, q, 0.0);
        }
    }

    fn collapse(&mut self, c: V, r: f32) {
        let g = self.ground_point(c, 8);
        let ground = self.ground_state(g);
        let rf = r as f64;
        for _ in 0..self.n(6.0 + 2.0 * rf) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let at = up(add(g, mul(o, self.r.d() * rf * 0.5)), 0.5);
            let v = up(mul(o, self.rr(0.03, 0.06)), 0.008);
            let sz = self.rr(1.5, 2.6) as f32;
            self.put(P::Cosy, at, 0.4, v, Look::s(sz));
        }
        for _ in 0..self.n(20.0 + 4.0 * rf) {
            let a = self.r.d() * TAU_F;
            let o = ring(a);
            let at = up(add(g, mul(o, self.r.d() * rf * 0.6)), 0.4);
            if let Some(gr) = ground {
                let v = up(mul(o, self.rr(0.3, 0.7)), self.rr(0.2, 0.5));
                let sz = self.rr(2.0, 3.2) as f32;
                self.clod(gr, at, 0.3, v, sz, 0);
            }
            let v = up(mul(o, self.rr(0.1, 0.25)), 0.02);
            self.put(P::LargeSmoke, at, 0.3, v, Look::s(3.0));
        }
        if let Some(gr) = ground {
            for _ in 0..self.n(20.0 + 2.0 * rf) {
                let q = [g[0] + self.g(rf * 0.6), g[1] + self.rr(1.0, 5.0), g[2] + self.g(rf * 0.6)];
                self.falling_dust(gr, q);
            }
        }
        for _ in 0..self.n(20.0) {
            let v = mul(self.sphere(), 0.2);
            self.put(P::Poof, up(g, 0.5), rf * 0.4, v, Look::s(2.0));
        }
    }

    fn boom(&mut self, p: V, d: V, s: f32) {
        let bs = basis(d);
        let sf = s as f64;
        if s >= 6.0 {
            let n = self.n(2.4 * sf);
            for i in 0..n {
                let a = (i as f64 + self.r.d()) * TAU_F / n.max(1) as f64;
                let o = add(mul(bs[0], a.cos()), mul(bs[1], a.sin()));
                let v = sub(mul(o, self.rr(0.25, 0.4)), mul(d, 0.12));
                let (sz, life) = (self.rr(6.0, 10.0), 48 + self.r.int(14));
                self.puff(add(p, mul(o, sf * 0.7)), 0.3, v, sz, life, 0.95, 0.95, 0.95);
            }
            return;
        }
        for ring_i in 0..2 {
            let at = sub(p, mul(d, ring_i as f64 * 2.5));
            let n = self.n(56.0);
            for i in 0..n {
                let a = (i as f32 * std::f32::consts::TAU / n as f32) as f64;
                let o = add(mul(bs[0], a.cos()), mul(bs[1], a.sin()));
                let v = sub(mul(o, 0.45 - ring_i as f64 * 0.15), mul(d, 0.35));
                self.put(P::Cloud, add(at, mul(o, sf)), 0.1, v, Look::s(3.0));
            }
        }
        for i in 0..3 {
            let at = sub(p, mul(d, 1.5 + i as f64 * 2.0));
            self.raw(P::SonicBoom, at, 0.0);
        }
        for _ in 0..self.n(20.0) {
            self.put(P::Poof, p, sf * 0.6, mul(d, -0.3), Look::s(2.0));
        }
    }

    fn beam(&mut self, a: V, span: V, s: f32) {
        let l = len(span);
        if l < 0.5 {
            return;
        }
        let d = mul(span, 1.0 / l);
        let bs = basis(d);
        let sf = s as f64;
        let phase = self.r.d() * TAU_F;
        let step = 0.4 * (sf * 0.5).max(1.0) / self.density.min(1.0).max(0.05);
        let mut t = 0.0;
        let mut guard = 0;
        while t < l && guard < 2000 {
            guard += 1;
            let at = add(a, mul(d, t));
            let life = 3 + self.r.int(2);
            self.put(P::EndRod, at, 0.05 * sf, [0.0; 3], Look::s(3.0 * s).life(life));
            let ang = t * 1.4 + phase;
            let o = mul(add(mul(bs[0], ang.cos()), mul(bs[1], ang.sin())), 0.7 * sf);
            self.put(P::SoulFlame, add(at, o), 0.02, mul(o, 0.05), Look::s(4.0));
            if self.r.int(3) == 0 {
                let v = mul(self.sphere(), 0.8);
                self.put(P::Spark, at, 0.3 * sf, v, Look::s(1.8));
            }
            t += step;
        }
        let end = add(a, span);
        self.raw(P::Explosion, end, -0.8);
        for _ in 0..self.n(12.0) {
            let v = mul(self.sphere(), self.rr(1.5, 3.0));
            self.put(P::Spark, end, 0.4, v, Look::s(2.0));
        }
        self.raw(P::Lava, end, 0.0);
    }

    fn steady_thrust(&mut self, p: V, d: V, s: f32) {
        let sf = s as f64;
        for _ in 0..self.n(4.0 * sf) {
            let v = mul(self.cone(d, 0.15), self.rr(0.35, 0.7));
            let (sz, life) = (self.rr(4.0, 7.0) as f32, 4 + self.r.int(4));
            self.put(P::Flame, p, 0.12 * sf, v, Look::s(sz).life(life));
        }
        if self.r.int(3) == 0 {
            let v = mul(d, self.rr(0.1, 0.2));
            self.put(P::LargeSmoke, p, 0.2 * sf, v, Look::s(2.0));
        }
    }

    fn thrust(&mut self, p: V, d: V, s: f32) {
        let sf = s as f64;
        for _ in 0..self.n(14.0 * sf) {
            let v = mul(self.cone(d, 0.25), self.rr(0.35, 0.8));
            let (sz, life) = (self.rr(6.0, 10.0) as f32, 6 + self.r.int(5));
            self.put(P::Flame, p, 0.2 * sf, v, Look::s(sz).life(life));
        }
        for _ in 0..self.n(2.4 * sf) {
            let v = mul(self.cone(d, 0.4), self.rr(0.15, 0.3));
            self.put(P::LargeSmoke, p, 0.3 * sf, v, Look::s(2.5));
        }
        for _ in 0..self.n(4.0 * sf) {
            let v = mul(self.cone(d, 0.5), self.rr(0.3, 0.6));
            self.put(P::Firework, p, 0.2, v, Look::default());
        }
        if s >= 2.0 {
            self.flash(p);
        }
    }

    fn run_wake(&mut self, feet: V, motion: V, width: f64, height: f64) {
        let speed = (motion[0] * motion[0] + motion[2] * motion[2]).sqrt();
        if speed < 0.45 {
            return;
        }
        let d = [motion[0] / speed, 0.0, motion[2] / speed];
        let side = [-d[2], 0.0, d[0]];
        let g = self.ground_point(up(feet, 1.0), 4);
        let ground = self.ground_state(g);
        let wet = self.is_water(up(feet, 0.5));
        for _ in 0..self.n(1.0 + speed * 3.0) {
            let at = up(sub(add(g, mul(side, self.g(width * 0.5))), mul(d, self.rr(0.0, width * 0.5))), 0.3);
            let kick = up(add(mul(d, -self.rr(0.1, 0.3) * speed), mul(side, self.g(0.1))), self.rr(0.15, 0.4));
            if wet {
                self.put(P::Splash, at, 0.3, up(kick, 0.2), Look::s(2.5));
            } else if let Some(gr) = ground {
                let sz = self.rr(1.8, 3.0) as f32;
                self.clod(gr, at, 0.3, kick, sz, 0);
            }
            let sz = self.rr(2.0, 3.2) as f32;
            self.put(P::Cloud, at, 0.3, mul(kick, 0.5), Look::s(sz));
        }
        if speed > 1.1 {
            for _ in 0..self.n(2.0) {
                let at = add(up(add(feet, mul(side, self.g(width))), self.rr(height * 0.3, height * 0.9)), mul(d, width));
                self.put(P::Cloud, at, 0.2, mul(d, -speed * 0.9), Look::s(1.5).life(6));
            }
            if !wet && self.r.int(2) == 0 {
                let at = up(add(g, mul(side, self.g(width * 0.4))), 0.2);
                self.put(P::Firework, at, 0.1, up(mul(d, -0.3), 0.2), Look::default());
            }
        }
    }
}

/// `away`: o jato que iria nos olhos do piloto desvia para o lado.
fn away(v: V, way: V) -> V {
    let at = dot(v, way);
    if at > 0.0 { unit(up(sub(v, mul(way, at)), 0.3)) } else { v }
}

const PLASMA: [f32; 3] = [0.55, 0.85, 1.0];
const ACID: [f32; 3] = [0.55, 1.0, 0.25];
const BLUE: [f32; 3] = [0.18, 0.72, 1.0];

static ASH: Mutex<Option<(mod_api::ParticleKey, mod_api::ParticleKey)>> = Mutex::new(None);

pub fn register(r: &mut dyn mod_api::Registrar) {
    *ASH.lock().unwrap() = Some((r.particle_key("minecraft:ash"), r.particle_key("minecraft:white_ash")));
}

fn ash_key(id: &str) -> Option<mod_api::ParticleKey> {
    let k = (*ASH.lock().unwrap())?;
    Some(if id.ends_with("white_ash") { k.1 } else { k.0 })
}

#[allow(dead_code)]
fn _tau() -> f64 {
    TAU
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pacote_igual_ao_do_java() {
        let m = Msg::new(kind::GIANT_IMPACT, [1.5, 64.0, -3.25], 30.0, [0.4, 0.0, 0.0], FLAG_METAL);
        let b = encode(&[m, m]);
        assert_eq!(b.len(), 2 * 42);
        assert_eq!(b[0], 25);
        assert_eq!(&b[1..9], &1.5f64.to_be_bytes());
        assert_eq!(decode(&b), vec![m, m]);
        assert_eq!(Msg::from_marker(&m.marker()), Some(m));
        assert!(decode(&[99; 42]).is_empty());
    }

    #[test]
    fn base_ortonormal() {
        for d in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], unit([0.3, -0.2, 0.9])] {
            let [u, v] = basis(d);
            assert!(dot(u, d).abs() < 1e-9 && dot(v, d).abs() < 1e-9 && dot(u, v).abs() < 1e-9);
            assert!((len(u) - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn densidade_arredonda_como_o_java() {
        let mut r = R::new(7);
        let mut total = 0usize;
        for _ in 0..1000 {
            let c = 2.5 * 0.5;
            let whole = c as i64;
            total += (whole + i64::from(r.d() < c - whole as f64)) as usize;
        }
        assert!((1150..1350).contains(&total), "{total}");
    }
}
