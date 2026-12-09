//! `GiantGait` do original: a passada dos gigantes, pe por pe, com os pes plantados no mundo.
//!
//! O servidor roda o `tick` (ele ve o terreno) e manda o estado inteiro para o cliente num anexo
//! (`snapshot` / `restore`). O cliente so le: `foot`, `ride`, `ease_drop`, `since_plant`, `cycle`.
//! A matematica e a do Java, linha a linha (floats onde o Java usa float, doubles onde usa double).

/// O que a passada precisa do terreno: `ground_at` e `GiantGait.groundAt` (o topo do primeiro bloco
/// com colisao, sem folhas nem troncos, de `from + 10` ate 22 abaixo; senao `from`) e `ground_within`
/// e `groundWithin` (algum bloco solido nos 8 abaixo de `y`).
pub trait Terrain {
    fn ground_at(&mut self, x: f64, z: f64, from: f64) -> f64;
    fn ground_within(&mut self, x: f64, y: f64, z: f64) -> bool;
}

/// O corpo visto pela passada: posicao, `yBodyRot` e `tickCount`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Body {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub tick: i32,
}

pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;
const LANDS: [f64; 4] = [0.0, 0.5, 0.25, 0.75];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    pub side: f64,
    pub ahead: f64,
    pub walk_step: f64,
    pub run_step: f64,
    pub walk_speed: f64,
    pub run_speed: f64,
    pub walk_stance: f32,
    pub run_stance: f32,
    pub turn_radius: f64,
    pub clearance: f64,
    pub fore_side: f64,
    pub fore_ahead: f64,
}

impl Build {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(side: f64, ahead: f64, walk_step: f64, run_step: f64, walk_speed: f64, run_speed: f64, walk_stance: f32, run_stance: f32, turn_radius: f64, clearance: f64) -> Build {
        Build { side, ahead, walk_step, run_step, walk_speed, run_speed, walk_stance, run_stance, turn_radius, clearance, fore_side: 0.0, fore_ahead: 0.0 }
    }
    pub const fn fore(self, fore_side: f64, fore_ahead: f64) -> Build {
        Build { fore_side, fore_ahead, ..self }
    }
    pub fn quadruped(&self) -> bool {
        self.fore_ahead != 0.0 || self.fore_side != 0.0
    }
}

/// `Spec.gait(...)` de cada gigante: a passada e o peso do golpe (`struckWeight`).
pub fn kaiju_build(id: &str) -> Option<(Build, f32)> {
    Some(match id {
        "leatherback" => (Build::new(9.0, -5.0, 12.0, 22.0, 0.4, 1.0, 0.68, 0.48, 9.0, 3.0).fore(17.0, 13.9), 30.0),
        "slattern" => (Build::new(13.7, -3.0, 22.0, 38.0, 0.42, 1.0, 0.66, 0.46, 14.0, 5.5).fore(16.9, 29.3), 40.0),
        "karloff" => (Build::new(4.7, -1.0, 12.5, 24.0, 0.46, 1.1, 0.62, 0.42, 7.0, 3.0), 20.0),
        "otachi" => (Build::new(6.7, -7.0, 10.0, 22.0, 0.42, 1.1, 0.66, 0.46, 8.0, 2.6).fore(15.7, 3.8), 22.0),
        "spineback" => (Build::new(6.4, -1.0, 12.0, 23.0, 0.42, 1.0, 0.64, 0.44, 7.0, 3.0), 22.0),
        "raiju" => (Build::new(8.6, -8.9, 11.0, 24.0, 0.48, 1.3, 0.64, 0.44, 9.0, 2.4).fore(10.2, 15.4), 26.0),
        "knifehead" => (Build::new(5.9, 0.0, 13.5, 26.0, 0.44, 1.05, 0.64, 0.44, 8.0, 3.4), 24.0),
        "scunner" => (Build::new(6.4, -1.0, 13.0, 25.0, 0.42, 1.0, 0.64, 0.44, 8.0, 3.2), 30.0),
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub pitch: f32,
    pub yaw: f32,
    pub swing: f32,
}

#[derive(Clone, Debug)]
pub struct GiantGait {
    build: Build,
    feet: usize,
    phase: f64,
    phase_o: f64,
    planted: [[f64; 3]; 4],
    lifted: [[f64; 3]; 4],
    plant_yaw: [f32; 4],
    swinging: [bool; 4],
    plant_tick: [i32; 4],
    plant_power: [f32; 4],
    started: bool,
    last_x: f64,
    last_z: f64,
    last_yaw: f32,
    vx: f64,
    vz: f64,
    speed: f64,
    speed_o: f64,
    standing: i32,
    airborne: i32,
    step_ticks: [i32; 4],
    step_left: [i32; 4],
    step_to: [[f64; 3]; 4],
    step_power: [f32; 4],
    aim_y: [f64; 4],
    aim_y_o: [f64; 4],
    // so do cliente (o `ride` roda no desenho)
    ride_base: f64,
    ride_started: bool,
    ride_x: f32,
    ride_v: f32,
    ride_time: f32,
    ride_weight: f32,
    ride_drop: f32,
    drop_time: f32,
}

// ---- Mth ------------------------------------------------------------------------------------

pub fn wrap_degrees(v: f32) -> f32 {
    let mut f = v % 360.0;
    if f >= 180.0 {
        f -= 360.0;
    }
    if f < -180.0 {
        f += 360.0;
    }
    f
}

pub fn rot_lerp(a: f32, from: f32, to: f32) -> f32 {
    from + a * wrap_degrees(to - from)
}

pub fn approach(from: f32, to: f32, by: f32) -> f32 {
    let by = by.abs();
    if from < to { (from + by).min(to) } else { (from - by).max(to) }
}

fn lerp(a: f64, from: f64, to: f64) -> f64 {
    from + a * (to - from)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// `Mth.sin` usa uma tabela de 65536 entradas; o desvio e menor que 1e-4, entao usa-se `sin`.
fn msin(x: f32) -> f32 {
    x.sin()
}

fn deg(r: f32) -> f32 {
    r * (std::f32::consts::PI / 180.0)
}

/// `RimMath.forward` / `right` (vetores no plano).
pub fn forward(yaw: f32) -> [f64; 2] {
    let r = deg(yaw);
    [-(msin(r) as f64), r.cos() as f64]
}

pub fn right(yaw: f32) -> [f64; 2] {
    let r = deg(yaw);
    [-(r.cos() as f64), -(msin(r) as f64)]
}

/// Ate 4 pes x 17 valores + cabecalho.
const HEAD: usize = 10;
const PER_FOOT: usize = 18;

impl GiantGait {
    pub fn new(build: Build) -> GiantGait {
        GiantGait {
            build,
            feet: if build.quadruped() { 4 } else { 2 },
            phase: 0.0,
            phase_o: 0.0,
            planted: [[0.0; 3]; 4],
            lifted: [[0.0; 3]; 4],
            plant_yaw: [0.0; 4],
            swinging: [false; 4],
            plant_tick: [-1000; 4],
            plant_power: [0.0; 4],
            started: false,
            last_x: 0.0,
            last_z: 0.0,
            last_yaw: 0.0,
            vx: 0.0,
            vz: 0.0,
            speed: 0.0,
            speed_o: 0.0,
            standing: 0,
            airborne: 0,
            step_ticks: [0; 4],
            step_left: [0; 4],
            step_to: [[0.0; 3]; 4],
            step_power: [0.0; 4],
            aim_y: [0.0; 4],
            aim_y_o: [0.0; 4],
            ride_base: 0.0,
            ride_started: false,
            ride_x: 0.0,
            ride_v: 0.0,
            ride_time: 0.0,
            ride_weight: 0.0,
            ride_drop: 0.0,
            drop_time: 0.0,
        }
    }

    pub fn feet(&self) -> usize {
        self.feet
    }

    pub fn build(&self) -> &Build {
        &self.build
    }

    pub fn started(&self) -> bool {
        self.started
    }

    /// Um tick do servidor. `steps(pe, onde, forca)` e o `Steps.down` do original.
    pub fn tick(&mut self, e: &Body, grounded: bool, free: bool, w: &mut dyn Terrain, steps: &mut dyn FnMut(usize, [f64; 3], f32)) {
        let yaw = e.yaw;
        self.speed_o = self.speed;
        self.phase_o = self.phase;
        let (mdx, mdz) = (e.x - self.last_x, e.z - self.last_z);
        if !self.started || mdx * mdx + mdz * mdz > 144.0 {
            self.home(e, w);
            self.started = true;
            self.last_x = e.x;
            self.last_z = e.z;
            self.last_yaw = yaw;
            return;
        }
        let dx = e.x - self.last_x;
        let dz = e.z - self.last_z;
        self.last_x = e.x;
        self.last_z = e.z;
        let moved = (dx * dx + dz * dz).sqrt();
        let turned = (wrap_degrees(yaw - self.last_yaw).abs() * (std::f32::consts::PI / 180.0)) as f64 * self.build.turn_radius;
        self.last_yaw = yaw;
        self.vx += (dx - self.vx) * 0.25;
        self.vz += (dz - self.vz) * 0.25;
        self.speed = (self.vx * self.vx + self.vz * self.vz).sqrt();
        self.airborne = if grounded || w.ground_within(e.x, e.y, e.z) { 0 } else { self.airborne + 1 };
        if self.airborne > 4 {
            self.home(e, w);
            return;
        }
        let step = self.step_length();
        let mut advance = (moved + 0.6 * turned) / (2.0 * step);
        let mut in_air = false;
        let mut stepping = false;
        for f in 0..self.feet {
            in_air |= self.swinging[f];
            stepping |= self.step_left[f] > 0;
        }
        if in_air {
            advance = advance.max(0.020833333333333332);
            self.standing = 0;
        } else if moved + turned < 0.02 {
            self.standing = if free { self.standing + 1 } else { 0 };
            if self.standing > 30 && !stepping {
                let mut f = 0;
                for g in 1..self.feet {
                    if self.misplacement(g, e) > self.misplacement(f, e) {
                        f = g;
                    }
                }
                if self.misplacement(f, e) > 6.25 || wrap_degrees(yaw - self.plant_yaw[f]).abs() > 26.0 {
                    self.take_step(f, e, w, 0.0, 0.0, 34, 0.7);
                    self.standing = 22;
                }
            }
        } else {
            self.standing = 0;
        }
        self.phase += advance;
        if self.phase > 1000.0 {
            self.phase -= 1000.0;
            self.phase_o -= 1000.0;
        }
        let stance = self.stance();
        for f in 0..self.feet {
            if self.step_left[f] > 0 {
                self.step_left[f] -= 1;
                if self.step_left[f] != 0 {
                    continue;
                }
                self.planted[f] = self.step_to[f];
                self.plant_yaw[f] = yaw;
                self.plant_tick[f] = e.tick;
                self.plant_power[f] = self.step_power[f];
                steps(f, self.step_to[f], self.step_power[f]);
                continue;
            }
            let u0 = cyc(self.phase_o, f);
            let u1 = cyc(self.phase, f);
            if self.swinging[f] {
                if u1 < u0 {
                    self.swinging[f] = false;
                    let t = self.target(f, e.x, e.z, e.y, yaw, 1.0, Some(&mut *w));
                    self.planted[f] = t;
                    self.plant_yaw[f] = yaw;
                    self.plant_tick[f] = e.tick;
                    self.plant_power[f] = 1.0 + 0.6 * self.run();
                    steps(f, t, 1.0);
                    continue;
                }
                self.aim_y_o[f] = self.aim_y[f];
                let aim = self.target(f, e.x, e.z, e.y, yaw, u1, Some(&mut *w))[1];
                self.aim_y[f] += (aim - self.aim_y[f]).clamp(-1.6, 1.6);
                continue;
            }
            if !(u1 >= stance as f64) || !(u1 > u0) {
                continue;
            }
            self.swinging[f] = true;
            self.lifted[f] = self.planted[f];
            self.aim_y[f] = self.planted[f][1];
            self.aim_y_o[f] = self.planted[f][1];
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn take_step(&mut self, f: usize, e: &Body, w: &mut dyn Terrain, ahead: f64, out: f64, ticks: i32, strength: f32) {
        if f >= self.feet || self.step_left[f] > 0 || self.swinging[f] || !self.started {
            return;
        }
        let fw = forward(e.yaw);
        let rt = right(e.yaw);
        let s = self.side(f);
        let side = if s < 0.0 { s - out } else { s + out };
        let px = e.x + rt[0] * side + fw[0] * (self.ahead_of(f) + ahead);
        let pz = e.z + rt[1] * side + fw[1] * (self.ahead_of(f) + ahead);
        self.step_to[f] = [px, ground_firm(w, px, pz, e.y), pz];
        self.lifted[f] = self.planted[f];
        self.step_ticks[f] = ticks.max(1);
        self.step_left[f] = self.step_ticks[f];
        self.step_power[f] = strength;
    }

    pub fn land(&mut self, e: &Body, w: &mut dyn Terrain) {
        if self.started {
            self.home(e, w);
            self.last_x = e.x;
            self.last_z = e.z;
            self.last_yaw = e.yaw;
        }
    }

    /// Quanto o pe `f` esta a frente do seu lugar (`ahead(f, e)`).
    pub fn ahead(&self, f: usize, e: &Body) -> f64 {
        let fw = forward(e.yaw);
        (self.planted[f][0] - e.x) * fw[0] + (self.planted[f][2] - e.z) * fw[1] - self.ahead_of(f)
    }

    fn side(&self, f: usize) -> f64 {
        let s = if f >= 2 { self.build.fore_side } else { self.build.side };
        if f == 0 || f == 2 { -s } else { s }
    }

    fn ahead_of(&self, f: usize) -> f64 {
        if f >= 2 { self.build.fore_ahead } else { self.build.ahead }
    }

    /// `foot(f, e, partial)`. `at` e o corpo interpolado (posicao e `yBodyRot` no `partial`);
    /// `yaw_now` e o `yBodyRot` do tick.
    pub fn foot(&self, f: usize, at: &Body, yaw_now: f32, partial: f32) -> Foot {
        if self.step_left[f] > 0 {
            let s = (1.0 - (self.step_left[f] as f32 - partial) / self.step_ticks[f] as f32).clamp(0.0, 1.0);
            let across = smooth(s) * 0.5 + s * s * 0.5;
            let rise = msin(std::f32::consts::PI * s.powf(0.75));
            let x = lerp(across as f64, self.lifted[f][0], self.step_to[f][0]);
            let y = lerp(across as f64, self.lifted[f][1], self.step_to[f][1]) + self.build.clearance * 0.75 * rise as f64;
            let z = lerp(across as f64, self.lifted[f][2], self.step_to[f][2]);
            let pitch = 0.4 * (1.0 - smooth(s / 0.4)) - 0.14 * smooth((s - 0.45) / 0.3) * (1.0 - smooth((s - 0.82) / 0.18));
            let yaw = self.plant_yaw[f] + wrap_degrees(yaw_now - self.plant_yaw[f]) * across;
            return Foot { x, y, z, pitch, yaw, swing: s.max(0.01) };
        }
        let u = cyc(lerp(partial as f64, self.phase_o, self.phase), f);
        let stance = self.stance();
        let body_yaw = at.yaw;
        if !self.swinging[f] {
            let k = u / stance.max(0.01) as f64;
            let peel = 0.5 * self.moving() * smooth(((k - 0.72) / 0.28) as f32);
            return Foot { x: self.planted[f][0], y: self.planted[f][1], z: self.planted[f][2], pitch: peel, yaw: self.plant_yaw[f], swing: 0.0 };
        }
        let s = (((u - stance as f64) / (1.0 - stance).max(0.01) as f64) as f32).clamp(0.0, 1.0);
        let t = self.target(f, at.x, at.z, at.y, body_yaw, u, None);
        let across = smooth(s) * 0.55 + s * s * 0.45;
        let rise = msin(std::f32::consts::PI * s.powf(0.8));
        let clearance = self.build.clearance * (0.45 + 0.55 * self.moving()) as f64 * (1.0 + 0.6 * self.run() as f64);
        let x = lerp(across as f64, self.lifted[f][0], t[0]);
        let y = lerp(across as f64, self.lifted[f][1], lerp(partial as f64, self.aim_y_o[f], self.aim_y[f])) + clearance * rise as f64;
        let z = lerp(across as f64, self.lifted[f][2], t[2]);
        let pitch = 0.5 * self.moving() * (1.0 - smooth(s / 0.5)) - 0.16 * smooth((s - 0.45) / 0.3) * (1.0 - smooth((s - 0.82) / 0.18));
        let yaw = self.plant_yaw[f] + wrap_degrees(body_yaw - self.plant_yaw[f]) * across;
        Foot { x, y, z, pitch, yaw, swing: s }
    }

    /// `ride(e, partial, grounded)`: a altura em que o corpo "monta" nos pes, com mola.
    /// `raw` = `tickCount + partial`.
    pub fn ride(&mut self, at: &Body, yaw_now: f32, partial: f32, raw: f32, grounded: bool) -> f64 {
        let dt = (raw - self.ride_time).clamp(0.0, 8.0);
        self.ride_time = raw;
        self.ride_weight = approach(self.ride_weight, if grounded { 1.0 } else { 0.0 }, 0.08 * dt);
        let mut on = 0.0;
        let mut sum = 0.0;
        for f in 0..self.feet {
            let foot = self.foot(f, at, yaw_now, partial);
            let w = if foot.swing > 0.0 { 0.2 } else { 1.0 };
            on += foot.y * w;
            sum += w;
        }
        on /= sum;
        if !self.ride_started || (on - self.ride_base - self.ride_x as f64).abs() > 24.0 {
            self.ride_base = on;
            self.ride_x = 0.0;
            self.ride_v = 0.0;
            self.ride_started = true;
        }
        let mut left = dt;
        while left > 0.0 {
            let h = left.min(0.5);
            self.ride_v += (0.09 * ((on - self.ride_base) as f32 - self.ride_x) - 0.57 * self.ride_v) * h;
            self.ride_x += self.ride_v * h;
            left -= 0.5;
        }
        self.ride_base + self.ride_x as f64
    }

    pub fn ride_weight(&self) -> f32 {
        self.ride_weight
    }

    pub fn ease_drop(&mut self, need: f32, raw: f32, k: f32) -> f32 {
        let dt = (raw - self.drop_time).clamp(0.0, 8.0);
        self.drop_time = raw;
        self.ride_drop = if need >= self.ride_drop {
            need.min(self.ride_drop + 1.0 / k * dt)
        } else {
            need + (self.ride_drop - need) * (-dt / 5.0).exp()
        };
        self.ride_drop
    }

    pub fn since_plant(&self, f: usize, age: f32) -> f32 {
        age - self.plant_tick[f] as f32
    }

    pub fn plant_power(&self, f: usize) -> f32 {
        self.plant_power[f]
    }

    pub fn cycle(&self, partial: f32) -> f32 {
        let p = lerp(partial as f64, self.phase_o, self.phase);
        (p - p.floor()) as f32
    }

    pub fn moving(&self) -> f32 {
        ((self.speed / 0.2) as f32).clamp(0.0, 1.0)
    }

    pub fn run(&self) -> f32 {
        (((self.speed - self.build.walk_speed) / (self.build.run_speed - self.build.walk_speed)) as f32).clamp(0.0, 1.0)
    }

    pub fn speed(&self, partial: f32) -> f32 {
        lerp(partial as f64, self.speed_o, self.speed) as f32
    }

    pub fn acceleration(&self) -> f32 {
        (self.speed - self.speed_o) as f32
    }

    pub fn stance(&self) -> f32 {
        let r = self.run();
        self.build.walk_stance + r * (self.build.run_stance - self.build.walk_stance)
    }

    pub fn in_air(&self) -> bool {
        self.airborne > 4
    }

    fn step_length(&self) -> f64 {
        lerp(self.run() as f64, self.build.walk_step, self.build.run_step)
    }

    fn misplacement(&self, f: usize, e: &Body) -> f64 {
        let t = self.target(f, e.x, e.z, e.y, e.yaw, 1.0, None);
        let dx = self.planted[f][0] - t[0];
        let dz = self.planted[f][2] - t[2];
        dx * dx + dz * dz
    }

    fn home(&mut self, e: &Body, w: &mut dyn Terrain) {
        for f in 0..self.feet {
            let t = self.target(f, e.x, e.z, e.y, e.yaw, 1.0, Some(&mut *w));
            self.planted[f] = t;
            self.plant_yaw[f] = e.yaw;
            self.swinging[f] = false;
            self.step_left[f] = 0;
        }
        self.phase = self.phase.floor();
        self.phase_o = self.phase;
        self.speed_o = 0.0;
        self.speed = 0.0;
        self.vz = 0.0;
        self.vx = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    fn target(&self, f: usize, x: f64, z: f64, y: f64, yaw: f32, u: f64, exact: Option<&mut dyn Terrain>) -> [f64; 3] {
        let fw = forward(yaw);
        let rt = right(yaw);
        let side = self.side(f);
        let dir_x = if self.speed > 0.001 { self.vx / self.speed } else { fw[0] };
        let dir_z = if self.speed > 0.001 { self.vz / self.speed } else { fw[1] };
        let m = self.moving() as f64;
        let step = self.step_length();
        let ahead = ((1.0 - u) * 2.0 * step + self.stance() as f64 * step) * m;
        let px = x + rt[0] * side + fw[0] * self.ahead_of(f) + dir_x * ahead;
        let pz = z + rt[1] * side + fw[1] * self.ahead_of(f) + dir_z * ahead;
        let py = match exact {
            Some(w) => ground_firm(w, px, pz, y),
            None => 0.0,
        };
        [px, py, pz]
    }

    // ---- sincronizacao ------------------------------------------------------------------------

    /// O estado que o cliente precisa, em doubles (o `tick` vai junto para o cliente alinhar os
    /// `plantTick` com a idade que ele ve).
    pub fn snapshot(&self, tick: i32) -> Vec<f64> {
        let mut v = Vec::with_capacity(HEAD + PER_FOOT * self.feet);
        v.extend_from_slice(&[
            tick as f64,
            self.phase,
            self.phase_o,
            self.speed,
            self.speed_o,
            self.vx,
            self.vz,
            self.airborne as f64,
            self.started as i32 as f64,
            self.feet as f64,
        ]);
        for f in 0..self.feet {
            v.extend_from_slice(&self.planted[f]);
            v.extend_from_slice(&self.lifted[f]);
            v.extend_from_slice(&self.step_to[f]);
            v.extend_from_slice(&[
                self.plant_yaw[f] as f64,
                self.swinging[f] as i32 as f64,
                self.step_left[f] as f64,
                self.step_ticks[f] as f64,
                self.aim_y[f],
                self.aim_y_o[f],
                self.plant_tick[f] as f64,
                self.plant_power[f] as f64,
                self.step_power[f] as f64,
            ]);
        }
        v
    }

    /// Le o `snapshot`. `offset` soma-se aos ticks do servidor para virar idade do cliente.
    /// Guarda o que so o cliente usa (`ride`).
    pub fn restore(&mut self, v: &[f64], offset: i32) -> bool {
        if v.len() < HEAD {
            return false;
        }
        let feet = v[9] as usize;
        if feet != self.feet || v.len() < HEAD + PER_FOOT * feet {
            return false;
        }
        self.phase = v[1];
        self.phase_o = v[2];
        self.speed = v[3];
        self.speed_o = v[4];
        self.vx = v[5];
        self.vz = v[6];
        self.airborne = v[7] as i32;
        self.started = v[8] != 0.0;
        for f in 0..feet {
            let b = HEAD + PER_FOOT * f;
            self.planted[f] = [v[b], v[b + 1], v[b + 2]];
            self.lifted[f] = [v[b + 3], v[b + 4], v[b + 5]];
            self.step_to[f] = [v[b + 6], v[b + 7], v[b + 8]];
            self.plant_yaw[f] = v[b + 9] as f32;
            self.swinging[f] = v[b + 10] != 0.0;
            self.step_left[f] = v[b + 11] as i32;
            self.step_ticks[f] = v[b + 12] as i32;
            self.aim_y[f] = v[b + 13];
            self.aim_y_o[f] = v[b + 14];
            self.plant_tick[f] = v[b + 15] as i32 + offset;
            self.plant_power[f] = v[b + 16] as f32;
            self.step_power[f] = v[b + 17] as f32;
        }
        true
    }
}

fn cyc(phase: f64, f: usize) -> f64 {
    let p = phase + LANDS[f];
    p - p.floor()
}

/// `groundFirm`: media de 9 pontos (grade de 4 blocos), cada um preso a +-6 de `from`.
fn ground_firm(w: &mut dyn Terrain, x: f64, z: f64, from: f64) -> f64 {
    let mut sum = 0.0;
    let mut dx = -4;
    while dx <= 4 {
        let mut dz = -4;
        while dz <= 4 {
            sum += w.ground_at(x + dx as f64, z + dz as f64, from).clamp(from - 6.0, from + 6.0);
            dz += 4;
        }
        dx += 4;
    }
    sum / 9.0
}

// ---- GiantLeg: as funcoes de tempo (usadas pelo modelo e pelos scripts) ---------------------

pub fn ease(x: f32) -> f32 {
    smooth(x)
}

/// `GiantLeg.knock`: tremor de cada pe plantado.
pub fn knock(g: &GiantGait, age: f32, delay: f32, quick: f32, fade: f32) -> f32 {
    let mut sum = 0.0;
    for f in 0..g.feet() {
        let t = g.since_plant(f, age) - delay;
        if !(t > 0.0) || !(t < fade * 4.0) {
            continue;
        }
        sum += g.plant_power(f) * msin(t * quick) * (-t / fade).exp();
    }
    sum
}

/// `GiantLeg.thud`: o baque de cada pisada.
pub fn thud(g: &GiantGait, age: f32, delay: f32) -> f32 {
    let mut sum = 0.0;
    for f in 0..g.feet() {
        let t = g.since_plant(f, age) - delay;
        if !(t > 0.0) || !(t < 26.0) {
            continue;
        }
        sum += g.plant_power(f) * if t < 2.0 { t / 2.0 * (2.0 - t * 0.5) } else { (-(t - 2.0) / 6.0).exp() };
    }
    sum
}

pub fn coil(t: f32, release: f32, impact: f32) -> f32 {
    if t <= 0.0 || t >= impact {
        return 0.0;
    }
    if t < release {
        let reach = release * 0.75;
        return if t < reach { 0.94 * ease(t / reach) } else { 0.94 + 0.06 * ease((t - reach) / (release - reach).max(0.5)) };
    }
    let x = (t - release) / (impact - release).max(0.5);
    1.0 - x * x
}

pub fn drive(t: f32, release: f32, impact: f32, duration: f32, carry: f32) -> f32 {
    if t <= release {
        return 0.0;
    }
    let span = (impact - release).max(0.5);
    if t < impact {
        let x = (t - release) / span;
        return x * x * (0.6 + 0.4 * x);
    }
    let ticks = (span * 1.25).clamp(5.0, 12.0);
    if t < impact + ticks {
        let s = (t - impact) / ticks;
        let c = if s < 0.35 { 1.0 - (1.0 - s / 0.35) * (1.0 - s / 0.35) } else { 1.0 - ease((s - 0.35) / 0.65) };
        return 1.0 + carry * c;
    }
    let hold = (impact + ticks + 2.0).min(duration - 1.0);
    if t < hold { 1.0 } else { 1.0 - ease((t - hold) / (duration - hold).max(1.0)) }
}

pub fn kick(t: f32, at: f32, len: f32) -> f32 {
    let u = (t - at) / len;
    if u <= 0.0 || u >= 1.0 { 0.0 } else { msin(u * std::f32::consts::PI) * (1.0 - u) * 1.6 }
}

pub fn hit_stop(t: f32, impact: f32, hold: f32, catch_up: f32) -> f32 {
    let a = t - impact;
    if a <= 0.0 {
        return t;
    }
    if a < hold {
        return impact;
    }
    if a < hold + catch_up {
        return impact + (a - hold) * (hold + catch_up) / catch_up;
    }
    t
}

/// `GiantLeg.Spring`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub fn to(&mut self, target: f32, w: f32, z: f32, dt: f32) -> f32 {
        let mut left = dt;
        while left > 0.0 {
            let h = left.min(0.5);
            self.v += (w * w * (target - self.x) - 2.0 * z * w * self.v) * h;
            self.x += self.v * h;
            left -= 0.5;
        }
        self.x
    }
}

/// `GiantStruck`: o tranco de uma pancada forte (vista pelo modelo).
#[derive(Clone, Copy, Debug)]
pub struct Struck {
    full: f32,
    health: f32,
    pub at: i32,
    pub power: f32,
}

impl Struck {
    pub fn new(full: f32) -> Struck {
        Struck { full, health: -1.0, at: -1000, power: 0.0 }
    }

    /// Um tick do servidor; `true` = pancada pesada (45% do peso).
    pub fn tick(&mut self, health: f32, tick: i32) -> bool {
        let lost = if self.health < 0.0 { 0.0 } else { self.health - health };
        self.health = health;
        if lost < self.full * 0.08 {
            return false;
        }
        self.at = tick;
        self.power = (lost / self.full).clamp(0.25, 1.4);
        lost >= self.full * 0.45
    }

    pub fn since(&self, age: f32) -> f32 {
        age - self.at as f32
    }

    pub fn side(&self) -> f32 {
        if self.at & 1 == 0 { 1.0 } else { -1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat(f64);
    impl Terrain for Flat {
        fn ground_at(&mut self, _x: f64, _z: f64, _from: f64) -> f64 {
            self.0
        }
        fn ground_within(&mut self, _x: f64, y: f64, _z: f64) -> bool {
            y - self.0 < 8.0
        }
    }

    #[test]
    fn anda_e_planta_os_pes_alternados() {
        for id in ["knifehead", "leatherback", "slattern"] {
            let (b, _) = kaiju_build(id).unwrap();
            let mut g = GiantGait::new(b);
            let mut w = Flat(64.0);
            let mut downs = Vec::new();
            let mut e = Body { x: 0.0, y: 64.0, z: 0.0, yaw: 0.0, tick: 0 };
            for t in 0..400 {
                e.tick = t;
                e.z += 0.6; // anda para o sul
                g.tick(&e, true, true, &mut w, &mut |f, at, _| downs.push((t, f, at)));
                for f in 0..g.feet() {
                    let ft = g.foot(f, &e, e.yaw, 0.5);
                    assert!(ft.x.is_finite() && ft.y.is_finite() && ft.z.is_finite());
                    assert!(ft.y >= 63.9 && ft.y < 64.0 + b.clearance * 2.0, "{id}: pe {f} y {}", ft.y);
                }
            }
            assert!(downs.len() > 10, "{id}: poucas pisadas {}", downs.len());
            assert!(downs.iter().any(|d| d.1 == LEFT) && downs.iter().any(|d| d.1 == RIGHT));
            // pe plantado fica a frente do corpo
            let last = downs.last().unwrap();
            assert!(last.2[2] > e.z - 40.0);
            assert!(g.moving() > 0.9);
        }
    }

    #[test]
    fn parado_arruma_o_pe_fora_do_lugar() {
        let (b, _) = kaiju_build("karloff").unwrap();
        let mut g = GiantGait::new(b);
        let mut w = Flat(10.0);
        let mut e = Body { x: 0.0, y: 10.0, z: 0.0, yaw: 0.0, tick: 0 };
        g.tick(&e, true, true, &mut w, &mut |_, _, _| {});
        // gira 40 graus parado: depois de 30 ticks parado o pe mais torto da um passo
        e.yaw = 40.0;
        let mut downs = 0;
        for t in 1..200 {
            e.tick = t;
            g.tick(&e, true, true, &mut w, &mut |_, _, _| downs += 1);
        }
        assert!(downs >= 1);
    }

    #[test]
    fn snapshot_ida_e_volta() {
        let (b, _) = kaiju_build("raiju").unwrap();
        let mut g = GiantGait::new(b);
        let mut w = Flat(5.0);
        let mut e = Body { x: 3.0, y: 5.0, z: 0.0, yaw: 30.0, tick: 0 };
        for t in 0..50 {
            e.tick = t;
            e.x += 0.4;
            g.tick(&e, true, true, &mut w, &mut |_, _, _| {});
        }
        let snap = g.snapshot(49);
        let mut c = GiantGait::new(b);
        assert!(c.restore(&snap, 100));
        for f in 0..4 {
            assert_eq!(c.foot(f, &e, 30.0, 0.3), g.foot(f, &e, 30.0, 0.3));
            assert_eq!(c.since_plant(f, 200.0), g.since_plant(f, 100.0));
        }
    }

    #[test]
    fn funcoes_de_tempo() {
        assert_eq!(hit_stop(5.0, 10.0, 1.6, 6.0), 5.0);
        assert_eq!(hit_stop(11.0, 10.0, 1.6, 6.0), 10.0);
        assert!((hit_stop(17.6, 10.0, 1.6, 6.0) - 17.6).abs() < 1e-4);
        assert_eq!(kick(0.0, 0.0, 10.0), 0.0);
        assert!(kick(3.0, 0.0, 10.0) > 0.5);
        assert!((coil(9.99, 8.0, 10.0)).abs() < 0.01);
        assert!((drive(30.0, 5.0, 10.0, 30.0, 0.2)).abs() < 1e-6);
        let mut s = Spring::default();
        for _ in 0..200 {
            s.to(1.0, 0.5, 0.7, 1.0);
        }
        assert!((s.x - 1.0).abs() < 1e-3);
    }
}
