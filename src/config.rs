//! Configuracao do Rim: `config/rim.json` (como o original). Todos os numeros que mudam o "peso"
//! do Jaeger ficam aqui: velocidade, gravidade, degrau, hitbox, tempos de combate e tremor.
//!
//! O arquivo e criado com os valores abaixo na primeira vez e relido sozinho quando voce salva
//! (a cada ~1 s). Hitbox so vale depois de reiniciar o jogo (e fixada ao registrar as entidades).

use std::collections::HashMap;
use std::sync::RwLock;

/// Texto gravado em `config/rim.json` se o arquivo nao existir.
pub const DEFAULT_JSON: &str = r#"{
  "movement": {
    "speed_scale": 0.3,
    "sprint_multiplier": 1.38,
    "momentum_scale": 1.0,
    "throttle_up": 0.055,
    "throttle_down": 0.08,
    "turn_scale": 1.0,
    "afterburner_always_lift": true,
    "sneak_braces": true
  },
  "physics": {
    "gravity": 0.16,
    "drag": 0.98,
    "terminal_velocity": 3.5,
    "step_height": 3.0,
    "climb_per_tick": 0.5,
    "plow_blocks": true,
    "plow_limit": 200,
    "plow_height": 16.0
  },
  "destruction": {
    "level": 2,
    "respect_mob_griefing": true,
    "max_blocks_per_tick": 48,
    "block_drop_chance": 0.08,
    "debris": true,
    "destroy_containers": false,
    "impact_fires": true
  },
  "collision": {
    "giants_solid": true
  },
  "events": {
    "enabled": true,
    "first_event_delay_days": 7.0,
    "max_interval_days": 2.5,
    "min_interval_days": 0.8,
    "alert_lead_seconds": 60,
    "allow_inland": true,
    "drift_draws_attack": true,
    "double_event_chance": 0.15,
    "triple_event_chance": 0.5,
    "triple_event_after": 8,
    "storms": true,
    "kaiju_retreat_seconds": 240,
    "siren_volume": 0.5
  },
  "bodies": {
    "kaiju_carcasses": true,
    "carcass_rot_days": 3.0,
    "kaiju_interiors": true,
    "interior_toxic_air": true,
    "kaiju_remains": true,
    "kaiju_blue_spills": true
  },
  "hitbox": {
    "width_scale": 1.0,
    "height_scale": 1.0
  },
  "combat": {
    "pace": 1.732,
    "lock_actions": true,
    "input_buffer_ticks": 0,
    "duration_scale": 1.0,
    "cooldown_scale": 1.0,
    "punch": [22, 11],
    "uppercut": [32, 16],
    "slam": [72, 52],
    "special": [30, 14],
    "dash": [12, 1],
    "horn": [40, 4],
    "slam_cooldown": 100,
    "dash_cooldown": 34,
    "horn_cooldown": 120,
    "slam_energy": 22.0,
    "dash_energy": 15.0,
    "hitstop_light": 2,
    "hitstop_heavy": 3,
    "knockback": 1.0,
    "parry_window": 10,
    "parry_stun": 46,
    "counter_window": 70,
    "crit_multiplier": 1.8,
    "block_reduction": 0.65,
    "block_energy": 8.0,
    "emp_ticks": 160,
    "jaeger_damage_scale": 1.0,
    "jaeger_vs_jaeger": 0.25,
    "grab_struggle": 12,
    "grab_struggle_arm": 20,
    "arm_loss": true,
    "critical_hull": 0.35
  },
  "repair": {
    "repair_kit": 120.0,
    "iron_block": 25.0,
    "bay_per_second": 12.0,
    "bay_range": 12
  },
  "kaiju": {
    "damage_scale": 1.0,
    "health_scale": 1.0,
    "rest": [25, 55],
    "reposition_chance": 35,
    "reposition_ticks": 36,
    "warn_ticks": 16
  },
  "effects": {
    "particles": true,
    "intensity": 1.0,
    "sounds": true,
    "sound_volume": 1.0,
    "screen_shake": 1.0
  },
  "camera": {
    "shake_intensity": 0.5,
    "first_person_clearance": 0.6
  },
  "hud": {
    "crosshair": true,
    "crosshair_size": 6.0,
    "aim_from_camera": false,
    "kaiju_boss_bars": true
  },
  "debug": false
}
"#;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    // movimento
    pub speed_scale: f64,
    pub sprint_multiplier: f64,
    pub momentum_scale: f64,
    pub throttle_up: f32,
    pub throttle_down: f32,
    pub turn_scale: f32,
    /// Pos-combustor sempre levanta o Jaeger (false = so olhando 30 graus para cima ou parado,
    /// a regra do `pushAfterburner` original).
    pub afterburner_always_lift: bool,
    // fisica
    pub gravity: f64,
    pub drag: f64,
    pub terminal_velocity: f64,
    pub step_height: f64,
    pub climb_per_tick: f64,
    pub plow_blocks: bool,
    pub plow_limit: u32,
    pub plow_height: f64,
    // destruicao (`RimConfig`: destructionLevel, respectMobGriefing, maxBlocksDestroyedPerTick...)
    pub destruction_level: u8,
    pub respect_mob_griefing: bool,
    pub max_blocks_per_tick: u32,
    pub block_drop_chance: f64,
    pub debris: bool,
    pub destroy_containers: bool,
    pub impact_fires: bool,
    /// Extra (nao existe no original): Jaeger x Jaeger e Kaiju x Kaiju se empurram como solidos.
    pub giants_solid: bool,
    // invasoes (`RimConfig`: kaijuEventsEnabled, firstEventDelayDays, ... sirenVolume)
    pub events: bool,
    pub first_event_days: f64,
    pub max_interval_days: f64,
    pub min_interval_days: f64,
    pub alert_lead_seconds: i32,
    pub allow_inland: bool,
    pub double_event_chance: f64,
    pub triple_event_chance: f64,
    pub triple_event_after: i32,
    pub storms: bool,
    pub retreat_seconds: i32,
    pub siren_volume: f64,
    // corpos (`kaijuCarcasses`, `kaijuInteriors`...)
    pub carcasses: bool,
    /// `kaijuBossBars`: barra de vida do Kaiju no topo da tela.
    pub boss_bars: bool,
    /// Agachar segurado levanta a defesa (botao de toque); dois toques saem do Jaeger.
    pub sneak_braces: bool,
    /// `driftDrawsAttack`: derivar com um cerebro puxa a proxima invasao para ate 5 minutos.
    pub drift_draws_attack: bool,
    /// Tiros pelo centro da tela em 3a pessoa (1.8.2). Falso = como o original: pelo olhar do
    /// piloto, com a marca de mira (`aimMark`) mostrando onde bate.
    pub aim_from_camera: bool,
    pub carcass_rot_days: f64,
    pub interiors: bool,
    pub interior_toxic_air: bool,
    pub remains: bool,
    pub blue_spills: bool,
    // hitbox
    pub hitbox_width_scale: f32,
    pub hitbox_height_scale: f32,
    // combate
    pub pace: f32,
    pub lock_actions: bool,
    pub input_buffer_ticks: i32,
    pub duration_scale: f32,
    pub cooldown_scale: f32,
    /// (duracao, tick do golpe) em ticks de acao.
    pub punch: (i32, i32),
    pub uppercut: (i32, i32),
    pub slam: (i32, i32),
    pub special: (i32, i32),
    pub dash: (i32, i32),
    pub horn: (i32, i32),
    pub slam_cooldown: i32,
    pub dash_cooldown: i32,
    pub horn_cooldown: i32,
    pub slam_energy: f32,
    pub dash_energy: f32,
    /// Congelamento da animacao no impacto (ticks): golpes leves e pesados.
    pub hitstop_light: i32,
    pub hitstop_heavy: i32,
    /// Multiplicador do empurrao que o golpe da no Kaiju.
    pub knockback: f32,
    /// Janela do parry: o freio precisa ter sido apertado ate N ticks antes do golpe.
    pub parry_window: i32,
    /// Atordoamento do Kaiju apos o parry (ticks) e tempo para o contra-ataque critico.
    pub parry_stun: i32,
    pub counter_window: i32,
    pub crit_multiplier: f32,
    /// Fracao do dano que o freio comum (sem parry) segura, e a energia que ele gasta.
    pub block_reduction: f32,
    pub block_energy: f32,
    /// Quanto tempo o pulso EMP desliga o HUD e a energia do Jaeger (ticks).
    pub emp_ticks: i32,
    /// Multiplicador do dano dos Jaegers (`jaegerDamageMultiplier` do original).
    pub jaeger_damage_scale: f32,
    /// Dano de Jaeger em Jaeger (`jaegerVersusJaegerDamage`).
    pub jaeger_vs_jaeger: f32,
    /// Socos para se soltar de um Kaiju (e com o braco em risco).
    pub grab_struggle: i32,
    pub grab_struggle_arm: i32,
    /// O Kaiju pode arrancar o braco esquerdo (casco abaixo de 60%).
    pub arm_loss: bool,
    /// Abaixo desta fracao do casco: fumaca, faiscas na cabine e alarme.
    pub critical_hull: f32,
    // reparo
    pub repair_kit: f32,
    pub repair_iron: f32,
    pub bay_per_second: f32,
    pub bay_range: i32,
    // kaiju
    pub kaiju_damage_scale: f32,
    /// Vida dos Kaiju (`kaijuHealthMultiplier`).
    pub kaiju_health_scale: f32,
    /// Pausa entre golpes do Kaiju (minimo, maximo) em ticks.
    pub kaiju_rest: (i32, i32),
    /// Chance (%) de recuar ou rondar depois de golpear, e quanto tempo.
    pub kaiju_reposition: i32,
    pub kaiju_reposition_ticks: i32,
    /// Aviso no HUD: quantos ticks antes do impacto do Kaiju.
    pub warn_ticks: i32,
    // efeitos
    pub particles: bool,
    /// `effectsIntensity` do original (0..3): quantidade de particulas dos efeitos do `ClientFx`.
    pub effects_intensity: f32,
    pub sounds: bool,
    pub sound_volume: f32,
    /// Forca do tremor de tela dos impactos (0 desliga; nao mexe no balanco de andar).
    pub screen_shake: f32,
    // camera / HUD
    pub shake_intensity: f32,
    pub first_person_clearance: f32,
    pub crosshair: bool,
    pub crosshair_size: f32,
    pub debug: bool,
}

impl Config {
    pub const DEFAULT: Config = Config {
            speed_scale: 0.3,
            sprint_multiplier: 1.38,
            momentum_scale: 1.0,
            throttle_up: 0.055,
            throttle_down: 0.08,
            turn_scale: 1.0,
            gravity: 0.16,
            drag: 0.98,
            terminal_velocity: 3.5,
            step_height: 3.0,
            climb_per_tick: 0.5,
            plow_blocks: true,
            afterburner_always_lift: true,
            plow_limit: 200,
            plow_height: 16.0,
            destruction_level: 2,
            respect_mob_griefing: true,
            max_blocks_per_tick: 48,
            block_drop_chance: 0.08,
            debris: true,
            destroy_containers: false,
            impact_fires: true,
            giants_solid: true,
            events: true,
            first_event_days: 7.0,
            max_interval_days: 2.5,
            min_interval_days: 0.8,
            alert_lead_seconds: 60,
            allow_inland: true,
            double_event_chance: 0.15,
            triple_event_chance: 0.5,
            triple_event_after: 8,
            storms: true,
            retreat_seconds: 240,
            siren_volume: 0.5,
            carcasses: true,
            boss_bars: true,
            sneak_braces: true,
            drift_draws_attack: true,
            aim_from_camera: false,
            carcass_rot_days: 3.0,
            interiors: true,
            interior_toxic_air: true,
            remains: true,
            blue_spills: true,
            hitbox_width_scale: 1.0,
            hitbox_height_scale: 1.0,
            pace: 1.732,
            lock_actions: true,
            input_buffer_ticks: 0,
            duration_scale: 1.0,
            cooldown_scale: 1.0,
            punch: (22, 11),
            uppercut: (32, 16),
            slam: (72, 52),
            special: (30, 14),
            dash: (12, 1),
            horn: (40, 4),
            slam_cooldown: 100,
            dash_cooldown: 34,
            horn_cooldown: 120,
            slam_energy: 22.0,
            dash_energy: 15.0,
            hitstop_light: 2,
            hitstop_heavy: 3,
            knockback: 1.0,
            parry_window: 10,
            parry_stun: 46,
            counter_window: 70,
            crit_multiplier: 1.8,
            block_reduction: 0.65,
            block_energy: 8.0,
            emp_ticks: 160,
            jaeger_damage_scale: 1.0,
            jaeger_vs_jaeger: 0.25,
            grab_struggle: 12,
            grab_struggle_arm: 20,
            arm_loss: true,
            critical_hull: 0.35,
            repair_kit: 120.0,
            repair_iron: 25.0,
            bay_per_second: 12.0,
            bay_range: 12,
            kaiju_damage_scale: 1.0,
            kaiju_health_scale: 1.0,
            kaiju_rest: (25, 55),
            kaiju_reposition: 35,
            kaiju_reposition_ticks: 36,
            warn_ticks: 16,
            particles: true,
            effects_intensity: 1.0,
            sounds: true,
            sound_volume: 1.0,
            screen_shake: 1.0,
            shake_intensity: 0.5,
            first_person_clearance: 0.6,
            crosshair: true,
            crosshair_size: 6.0,
            debug: false,
        };
}

impl Default for Config {
    fn default() -> Self {
        Config::DEFAULT
    }
}

static CURRENT: RwLock<Config> = RwLock::new(Config::DEFAULT);

/// Configuracao atual (copia barata).
pub fn get() -> Config {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Troca a configuracao atual.
pub fn set(c: Config) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = c;
}

/// Le o texto do JSON e aplica; devolve erro legivel se estiver quebrado (e nao muda nada).
pub fn apply_text(text: &str) -> Result<Config, String> {
    let c = parse(text)?;
    set(c);
    Ok(c)
}

// ---- leitura do JSON (so numeros, booleanos e listas de numeros; sem dependencias) -----------

#[derive(Debug, Clone, PartialEq)]
enum Val {
    Num(f64),
    Bool(bool),
    List(Vec<f64>),
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] as char).is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> Result<(), String> {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            Ok(())
        } else {
            Err(format!("esperava '{}' na posicao {}", c as char, self.i))
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }
    fn string(&mut self) -> Result<String, String> {
        self.eat(b'"')?;
        let start = self.i;
        while self.i < self.s.len() && self.s[self.i] != b'"' {
            if self.s[self.i] == b'\\' {
                self.i += 1;
            }
            self.i += 1;
        }
        let out = String::from_utf8_lossy(&self.s[start..self.i.min(self.s.len())]).into_owned();
        self.eat(b'"')?;
        Ok(out)
    }
    fn number(&mut self) -> Result<f64, String> {
        self.ws();
        let start = self.i;
        while self.i < self.s.len() && matches!(self.s[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i])
            .ok()
            .and_then(|t| t.parse::<f64>().ok())
            .ok_or_else(|| format!("numero invalido na posicao {start}"))
    }
    fn object(&mut self, prefix: &str, out: &mut HashMap<String, Val>) -> Result<(), String> {
        self.eat(b'{')?;
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(());
        }
        loop {
            let key = self.string()?;
            self.eat(b':')?;
            let path = if prefix.is_empty() { key } else { format!("{prefix}.{key}") };
            match self.peek() {
                Some(b'{') => self.object(&path, out)?,
                Some(b'[') => {
                    self.i += 1;
                    let mut v = vec![];
                    if self.peek() != Some(b']') {
                        loop {
                            v.push(self.number()?);
                            if self.peek() == Some(b',') {
                                self.i += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    self.eat(b']')?;
                    out.insert(path, Val::List(v));
                }
                Some(b'"') => {
                    self.string()?;
                }
                Some(b't') | Some(b'f') | Some(b'n') => {
                    let rest = &self.s[self.i..];
                    if rest.starts_with(b"true") {
                        self.i += 4;
                        out.insert(path, Val::Bool(true));
                    } else if rest.starts_with(b"false") {
                        self.i += 5;
                        out.insert(path, Val::Bool(false));
                    } else if rest.starts_with(b"null") {
                        self.i += 4;
                    } else {
                        return Err(format!("valor invalido na posicao {}", self.i));
                    }
                }
                _ => {
                    let n = self.number()?;
                    out.insert(path, Val::Num(n));
                }
            }
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(());
                }
                _ => return Err(format!("esperava ',' ou '}}' na posicao {}", self.i)),
            }
        }
    }
}

fn flatten(text: &str) -> Result<HashMap<String, Val>, String> {
    let mut p = P { s: text.as_bytes(), i: 0 };
    let mut out = HashMap::new();
    p.object("", &mut out)?;
    p.ws();
    if p.i != p.s.len() {
        return Err(format!("texto sobrando depois do JSON na posicao {}", p.i));
    }
    Ok(out)
}

/// Le o JSON por cima dos padroes: chave ausente = padrao; fora de faixa = limitada.
pub fn parse(text: &str) -> Result<Config, String> {
    let m = flatten(text)?;
    let mut c = Config::default();
    let num = |k: &str| match m.get(k) {
        Some(Val::Num(n)) if n.is_finite() => Some(*n),
        _ => None,
    };
    let flag = |k: &str| match m.get(k) {
        Some(Val::Bool(b)) => Some(*b),
        _ => None,
    };
    let pair = |k: &str| match m.get(k) {
        Some(Val::List(v)) if v.len() == 2 => Some((v[0].round() as i32, v[1].round() as i32)),
        _ => None,
    };
    macro_rules! f64k {
        ($f:ident, $k:expr, $lo:expr, $hi:expr) => {
            if let Some(n) = num($k) {
                c.$f = n.clamp($lo, $hi);
            }
        };
    }
    macro_rules! f32k {
        ($f:ident, $k:expr, $lo:expr, $hi:expr) => {
            if let Some(n) = num($k) {
                c.$f = (n as f32).clamp($lo, $hi);
            }
        };
    }
    macro_rules! i32k {
        ($f:ident, $k:expr, $lo:expr, $hi:expr) => {
            if let Some(n) = num($k) {
                c.$f = (n.round() as i32).clamp($lo, $hi);
            }
        };
    }
    f64k!(speed_scale, "movement.speed_scale", 0.0, 4.0);
    f64k!(sprint_multiplier, "movement.sprint_multiplier", 1.0, 4.0);
    f64k!(momentum_scale, "movement.momentum_scale", 0.0, 4.0);
    f32k!(throttle_up, "movement.throttle_up", 0.001, 1.0);
    f32k!(throttle_down, "movement.throttle_down", 0.001, 1.0);
    f32k!(turn_scale, "movement.turn_scale", 0.05, 4.0);
    f64k!(gravity, "physics.gravity", 0.01, 2.0);
    f64k!(drag, "physics.drag", 0.5, 1.0);
    f64k!(terminal_velocity, "physics.terminal_velocity", 0.5, 20.0);
    f64k!(step_height, "physics.step_height", 0.5, 16.0);
    f64k!(climb_per_tick, "physics.climb_per_tick", 0.05, 4.0);
    if let Some(b) = flag("physics.plow_blocks") {
        c.plow_blocks = b;
    }
    if let Some(b) = flag("movement.afterburner_always_lift") {
        c.afterburner_always_lift = b;
    }
    if let Some(n) = num("physics.plow_limit") {
        c.plow_limit = n.clamp(0.0, 2000.0) as u32;
    }
    f64k!(plow_height, "physics.plow_height", 1.0, 40.0);
    if let Some(n) = num("destruction.level") {
        c.destruction_level = n.clamp(0.0, 3.0) as u8;
    }
    if let Some(b) = flag("destruction.respect_mob_griefing") {
        c.respect_mob_griefing = b;
    }
    if let Some(n) = num("destruction.max_blocks_per_tick") {
        c.max_blocks_per_tick = n.clamp(1.0, 4000.0) as u32;
    }
    f64k!(block_drop_chance, "destruction.block_drop_chance", 0.0, 1.0);
    if let Some(b) = flag("destruction.debris") {
        c.debris = b;
    }
    if let Some(b) = flag("destruction.destroy_containers") {
        c.destroy_containers = b;
    }
    if let Some(b) = flag("destruction.impact_fires") {
        c.impact_fires = b;
    }
    if let Some(b) = flag("collision.giants_solid") {
        c.giants_solid = b;
    }
    if let Some(b) = flag("events.enabled") {
        c.events = b;
    }
    f64k!(first_event_days, "events.first_event_delay_days", 0.05, 365.0);
    f64k!(min_interval_days, "events.min_interval_days", 0.05, 365.0);
    f64k!(max_interval_days, "events.max_interval_days", 0.05, 365.0);
    c.max_interval_days = c.max_interval_days.max(c.min_interval_days);
    i32k!(alert_lead_seconds, "events.alert_lead_seconds", 5, 3600);
    if let Some(b) = flag("events.allow_inland") {
        c.allow_inland = b;
    }
    f64k!(double_event_chance, "events.double_event_chance", 0.0, 1.0);
    f64k!(triple_event_chance, "events.triple_event_chance", 0.0, 1.0);
    i32k!(triple_event_after, "events.triple_event_after", 0, 1000);
    if let Some(b) = flag("events.storms") {
        c.storms = b;
    }
    i32k!(retreat_seconds, "events.kaiju_retreat_seconds", 30, 36000);
    f64k!(siren_volume, "events.siren_volume", 0.0, 2.0);
    for (k, slot) in [
        ("bodies.kaiju_carcasses", &mut c.carcasses),
        ("hud.kaiju_boss_bars", &mut c.boss_bars),
        ("movement.sneak_braces", &mut c.sneak_braces),
        ("events.drift_draws_attack", &mut c.drift_draws_attack),
        ("hud.aim_from_camera", &mut c.aim_from_camera),
        ("bodies.kaiju_interiors", &mut c.interiors),
        ("bodies.interior_toxic_air", &mut c.interior_toxic_air),
        ("bodies.kaiju_remains", &mut c.remains),
        ("bodies.kaiju_blue_spills", &mut c.blue_spills),
    ] {
        if let Some(b) = flag(k) {
            *slot = b;
        }
    }
    f64k!(carcass_rot_days, "bodies.carcass_rot_days", 0.25, 365.0);
    f32k!(hitbox_width_scale, "hitbox.width_scale", 0.2, 4.0);
    f32k!(hitbox_height_scale, "hitbox.height_scale", 0.2, 4.0);
    f32k!(pace, "combat.pace", 0.5, 4.0);
    if let Some(b) = flag("combat.lock_actions") {
        c.lock_actions = b;
    }
    i32k!(input_buffer_ticks, "combat.input_buffer_ticks", 0, 100);
    f32k!(duration_scale, "combat.duration_scale", 0.2, 5.0);
    f32k!(cooldown_scale, "combat.cooldown_scale", 0.0, 5.0);
    for (k, slot) in [
        ("combat.punch", &mut c.punch),
        ("combat.uppercut", &mut c.uppercut),
        ("combat.slam", &mut c.slam),
        ("combat.special", &mut c.special),
        ("combat.dash", &mut c.dash),
        ("combat.horn", &mut c.horn),
    ] {
        if let Some((d, i)) = pair(k) {
            let d = d.clamp(2, 600);
            *slot = (d, i.clamp(1, d));
        }
    }
    i32k!(slam_cooldown, "combat.slam_cooldown", 0, 2000);
    i32k!(dash_cooldown, "combat.dash_cooldown", 0, 2000);
    i32k!(horn_cooldown, "combat.horn_cooldown", 0, 2000);
    f32k!(slam_energy, "combat.slam_energy", 0.0, 500.0);
    f32k!(dash_energy, "combat.dash_energy", 0.0, 500.0);
    i32k!(hitstop_light, "combat.hitstop_light", 0, 20);
    i32k!(hitstop_heavy, "combat.hitstop_heavy", 0, 20);
    f32k!(knockback, "combat.knockback", 0.0, 10.0);
    i32k!(parry_window, "combat.parry_window", 1, 60);
    i32k!(parry_stun, "combat.parry_stun", 0, 600);
    i32k!(counter_window, "combat.counter_window", 0, 600);
    f32k!(crit_multiplier, "combat.crit_multiplier", 1.0, 10.0);
    f32k!(block_reduction, "combat.block_reduction", 0.0, 1.0);
    f32k!(block_energy, "combat.block_energy", 0.0, 200.0);
    i32k!(emp_ticks, "combat.emp_ticks", 0, 2000);
    f32k!(jaeger_damage_scale, "combat.jaeger_damage_scale", 0.0, 20.0);
    f32k!(jaeger_vs_jaeger, "combat.jaeger_vs_jaeger", 0.0, 10.0);
    i32k!(grab_struggle, "combat.grab_struggle", 1, 200);
    i32k!(grab_struggle_arm, "combat.grab_struggle_arm", 1, 200);
    if let Some(b) = flag("combat.arm_loss") {
        c.arm_loss = b;
    }
    f32k!(critical_hull, "combat.critical_hull", 0.0, 1.0);
    f32k!(repair_kit, "repair.repair_kit", 0.0, 10000.0);
    f32k!(repair_iron, "repair.iron_block", 0.0, 10000.0);
    f32k!(bay_per_second, "repair.bay_per_second", 0.0, 1000.0);
    i32k!(bay_range, "repair.bay_range", 0, 48);
    f32k!(kaiju_damage_scale, "kaiju.damage_scale", 0.0, 20.0);
    f32k!(kaiju_health_scale, "kaiju.health_scale", 0.1, 20.0);
    if let Some((lo, hi)) = pair("kaiju.rest") {
        let lo = lo.clamp(0, 600);
        c.kaiju_rest = (lo, hi.clamp(lo, 600));
    }
    i32k!(kaiju_reposition, "kaiju.reposition_chance", 0, 100);
    i32k!(kaiju_reposition_ticks, "kaiju.reposition_ticks", 0, 400);
    i32k!(warn_ticks, "kaiju.warn_ticks", 0, 100);
    if let Some(b) = flag("effects.particles") {
        c.particles = b;
    }
    if let Some(b) = flag("effects.sounds") {
        c.sounds = b;
    }
    f32k!(effects_intensity, "effects.intensity", 0.0, 3.0);
    f32k!(sound_volume, "effects.sound_volume", 0.0, 4.0);
    f32k!(screen_shake, "effects.screen_shake", 0.0, 4.0);
    f32k!(shake_intensity, "camera.shake_intensity", 0.0, 4.0);
    f32k!(first_person_clearance, "camera.first_person_clearance", 0.3, 4.0);
    if let Some(b) = flag("hud.crosshair") {
        c.crosshair = b;
    }
    f32k!(crosshair_size, "hud.crosshair_size", 2.0, 40.0);
    if let Some(b) = flag("debug") {
        c.debug = b;
    }
    Ok(c)
}

/// Recarga em ticks reais: base x escala x peso (como o `setCooldown` do original).
pub fn cooldown(base: i32) -> i32 {
    let c = get();
    (base as f32 * c.cooldown_scale * c.pace) as i32
}

/// Hitbox (largura, altura) com a escala da config.
pub fn hitbox(width: f32, height: f32) -> (f32, f32) {
    let c = get();
    (width * c.hitbox_width_scale, height * c.hitbox_height_scale)
}

/// Os testes que mexem na config global rodam um de cada vez.
#[cfg(test)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_padrao_le_igual_aos_padroes_do_codigo() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(parse(DEFAULT_JSON).unwrap(), Config::default());
        assert_eq!(*CURRENT.read().unwrap(), Config::default());
    }

    #[test]
    fn chaves_mudam_so_o_que_foi_pedido() {
        let c = parse(r#"{"movement":{"speed_scale":0.25},"combat":{"slam":[90,60],"lock_actions":false},"debug":true}"#).unwrap();
        assert_eq!(c.speed_scale, 0.25);
        assert_eq!(c.slam, (90, 60));
        assert!(!c.lock_actions && c.debug);
        assert_eq!(c.step_height, 3.0);
        assert_eq!(c.punch, (22, 11));
    }

    #[test]
    fn valores_absurdos_sao_limitados() {
        let c = parse(r#"{"physics":{"gravity":-5,"step_height":9999},"movement":{"speed_scale":1e9},"combat":{"punch":[1,500]}}"#).unwrap();
        assert!(c.gravity >= 0.01 && c.step_height <= 16.0 && c.speed_scale <= 4.0);
        assert!(c.punch.0 >= 2 && c.punch.1 <= c.punch.0);
    }

    #[test]
    fn json_quebrado_da_erro_e_nao_aplica() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = get();
        assert!(apply_text("{ \"movement\": { \"speed_scale\": ").is_err());
        assert!(apply_text("nao e json").is_err());
        assert!(apply_text("{} lixo").is_err());
        assert_eq!(get(), before);
    }

    #[test]
    fn comentarios_de_texto_e_chaves_desconhecidas_sao_ignorados() {
        let c = parse(r#"{"_nota":"oi","extra":{"x":[1,2,3]},"hud":{"crosshair":false}}"#).unwrap();
        assert!(!c.crosshair);
    }

    #[test]
    fn recarga_usa_escala_e_peso() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = get();
        let mut c = before;
        c.cooldown_scale = 2.0;
        c.pace = 2.0;
        set(c);
        assert_eq!(cooldown(100), 400);
        set(before);
    }
}
