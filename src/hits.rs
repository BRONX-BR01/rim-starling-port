//! Alvos e formas de golpe do Rim original (`CombatUtil`): esfera, leque, feixe e raio contra as
//! caixas do corpo (as partes dos gigantes, ou a caixa comum dos outros bichos).

use crate::giant::{self, Aabb};
use crate::jserver::{Jaegers, Kinds};
use crate::rig::{JaegerStats, KaijuStats};
use crate::server::Mobs;
use crate::stats;
use mod_api::{EntityRef, ServerHost};
use std::ops::ControlFlow;

/// Quem e o alvo.
#[derive(Clone, Copy)]
pub enum Who {
    Kaiju(&'static KaijuStats),
    Jaeger(&'static JaegerStats),
    Player,
    Other,
}

/// Um alvo possivel, com as caixas do corpo no mundo (`boxesOf`).
#[derive(Clone)]
pub struct Target {
    pub ent: EntityRef,
    pub who: Who,
    pub pos: [f64; 3],
    pub yaw: f32,
    pub w: f64,
    pub h: f64,
    pub boxes: Vec<Aabb>,
}

impl Target {
    pub fn id(&self) -> u32 {
        self.ent.id()
    }

    pub fn is_kaiju(&self) -> bool {
        matches!(self.who, Who::Kaiju(_))
    }

    pub fn center(&self) -> [f64; 3] {
        [self.pos[0], self.pos[1] + self.h * 0.5, self.pos[2]]
    }

    pub fn in_sphere(&self, c: [f64; 3], r: f64) -> bool {
        in_sphere(&self.boxes, c, r)
    }

    pub fn in_beam(&self, from: [f64; 3], to: [f64; 3], radius: f64) -> bool {
        in_beam(&self.boxes, from, to, radius)
    }

    pub fn in_arc(&self, origin: [f64; 3], yaw: f32, range: f64, half_angle: f32, min_y: f64, max_y: f64) -> bool {
        in_arc(&self.boxes, origin, yaw, range, half_angle, min_y, max_y)
    }

    pub fn clip(&self, from: [f64; 3], to: [f64; 3], grow: f64) -> Option<[f64; 3]> {
        clip(&self.boxes, from, to, grow)
    }

    /// `touches`: alguma caixa encosta em `area`.
    pub fn touches(&self, area: &Aabb) -> bool {
        self.boxes.iter().any(|b| b.intersects(area))
    }

    /// Ponto do corpo mais perto de `at` (onde sai o sangue).
    pub fn nearest_point(&self, at: [f64; 3]) -> [f64; 3] {
        let mut best = self.center();
        let mut bd = f64::MAX;
        for b in &self.boxes {
            let p = [at[0].clamp(b.min[0], b.max[0]), at[1].clamp(b.min[1], b.max[1]), at[2].clamp(b.min[2], b.max[2])];
            let d = dist2(p, at);
            if d < bd {
                bd = d;
                best = p;
            }
        }
        best
    }
}

/// `targetsInSphere`: alguma caixa encosta na esfera.
pub fn in_sphere(boxes: &[Aabb], c: [f64; 3], r: f64) -> bool {
    boxes.iter().any(|b| b.dist2(c) <= r * r)
}

/// `targetsAlongBeam`: alguma caixa (inflada pelo raio) contem a origem ou cruza o feixe.
pub fn in_beam(boxes: &[Aabb], from: [f64; 3], to: [f64; 3], radius: f64) -> bool {
    boxes.iter().any(|b| {
        let bb = b.inflate(radius);
        bb.contains(from) || bb.clip(from, to).is_some()
    })
}

/// `targetsInArc`: alguma caixa dentro do alcance e do angulo (com folga pelo tamanho).
pub fn in_arc(boxes: &[Aabb], origin: [f64; 3], yaw: f32, range: f64, half_angle: f32, min_y: f64, max_y: f64) -> bool {
        for b in boxes {
            if b.max[1] < min_y || b.min[1] > max_y {
                continue;
            }
            let (px, pz) = ((b.min[0] + b.max[0]) * 0.5, (b.min[2] + b.max[2]) * 0.5);
            let half = (b.max[0] - b.min[0]) * 0.5;
            let (dx, dz) = (px - origin[0], pz - origin[2]);
            let dist = (dx * dx + dz * dz).sqrt() - half;
            if dist > range {
                continue;
            }
            if dist > 1.0 {
                let toward = yaw_towards(origin, [px, 0.0, pz]);
                let slack = half.atan2(dist.max(1.0)).to_degrees() as f32;
                if yaw_delta(yaw, toward) > half_angle + slack {
                    continue;
                }
            }
            return true;
        }
        false
    }

/// `clipBody`: o ponto mais perto onde o segmento entra numa caixa (inflada por `grow`).
pub fn clip(boxes: &[Aabb], from: [f64; 3], to: [f64; 3], grow: f64) -> Option<[f64; 3]> {
    let mut best: Option<([f64; 3], f64)> = None;
    for b in boxes {
        if let Some(p) = b.inflate(grow).clip(from, to) {
            let d = dist2(from, p);
            if best.map_or(true, |(_, bd)| d < bd) {
                best = Some((p, d));
            }
        }
    }
    best.map(|b| b.0)
}

pub fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// `RimMath.yawTowards` (graus do Minecraft).
pub fn yaw_towards(from: [f64; 3], to: [f64; 3]) -> f32 {
    (-(to[0] - from[0]).atan2(to[2] - from[2])).to_degrees() as f32
}

/// `RimMath.yawDelta`: diferenca absoluta de angulos.
pub fn yaw_delta(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    d.abs()
}

/// O que conhece os Kaiju e os Jaegers vivos (para montar as caixas).
pub struct World<'a> {
    pub kaiju: &'a Mobs,
    pub jaegers: &'a Jaegers,
    pub kinds: &'a Kinds,
}

/// Tudo perto de `center` que pode apanhar, menos `exclude` (`giantSearch` + `entitiesTouching`).
pub fn gather(host: &mut dyn ServerHost, world: &World, level: mod_api::LevelRef, exclude: &[u32], center: [f64; 3], range: f64) -> Vec<Target> {
    let mut players: Vec<u32> = Vec::new();
    let _ = level.visit_online_players(&*host, &mut |p| {
        players.push(p.entity().id());
        ControlFlow::Continue(())
    });
    // A busca dos gigantes alarga 66 blocos para os lados e 56 para baixo (`giantSearch`).
    let min = [center[0] - range - 66.0, center[1] - range - 56.0, center[2] - range - 66.0];
    let max = [center[0] + range + 66.0, center[1] + range, center[2] + range + 66.0];
    let mut found: Vec<(EntityRef, [f64; 3])> = Vec::new();
    let _ = level.visit_entities_in(&*host, min, max, &mut |e| {
        if !exclude.contains(&e.id()) {
            if let Some(p) = e.position(&*host) {
                found.push((e, p));
            }
        }
        ControlFlow::Continue(())
    });
    let mut out = Vec::new();
    for (e, p) in found {
        if e.is_alive(&*host) == Some(false) {
            continue;
        }
        let yaw = e.rotation(&*host).map_or(0.0, |r| r[0]);
        let kind = e.kind(&*host).and_then(|k| world.kinds.lock().unwrap().get(&k).cloned()).unwrap_or_default();
        let name = kind.strip_prefix("rim:").unwrap_or("");
        let (who, boxes, w, h) = if let Some(ks) = stats::KAIJU.iter().find(|s| s.id == name) {
            // `hitBoxes`: sem as caixas dos membros perdidos.
            let (lost, dead) = world.kaiju.try_lock().ok().and_then(|m| m.get(&e.id()).map(|s| (s.gm.lost, s.is_dead()))).unwrap_or((0, false));
            // A carcaca (Kaiju morto) nao apanha.
            if dead {
                continue;
            }
            let parts = crate::giant_ai::standing_parts(ks.id, lost);
            (Who::Kaiju(ks), giant::place(&parts, p, yaw), ks.width as f64, ks.height as f64)
        } else if let Some(js) = stats::JAEGERS.iter().find(|s| s.id == name) {
            let armless = world.jaegers.lock().unwrap().get(&e.id()).is_some_and(|j| j.armless);
            (Who::Jaeger(js), giant::jaeger_boxes(js.id, p, yaw, armless), js.width as f64, js.height as f64)
        } else if !name.is_empty() {
            // Outras entidades do mod (projeteis, destrocos): nao apanham.
            continue;
        } else {
            let bb = e.bounding_box(&*host).map(|b| Aabb::new(b[0], b[1]));
            let Some(bb) = bb else { continue };
            // So seres vivos apanham (os que tem vida).
            if host.living(e).and_then(|l| l.max_health(&*host)).is_none() {
                continue;
            }
            let who = if players.contains(&e.id()) { Who::Player } else { Who::Other };
            (who, vec![bb], bb.max[0] - bb.min[0], bb.max[1] - bb.min[1])
        };
        out.push(Target { ent: e, who, pos: p, yaw, w, h, boxes });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formas_de_golpe_contra_caixas() {
        let tg = vec![Aabb::new([10.0, 0.0, -1.0], [12.0, 4.0, 1.0])];
        assert!(in_sphere(&tg, [8.5, 1.0, 0.0], 1.6));
        assert!(!in_sphere(&tg, [7.0, 1.0, 0.0], 2.0));
        assert!(in_beam(&tg, [0.0, 1.0, 0.0], [20.0, 1.0, 0.0], 0.5));
        assert!(!in_beam(&tg, [0.0, 9.0, 0.0], [20.0, 9.0, 0.0], 0.5));
        // Leque olhando para -x (yaw 90) nao pega o alvo em +x; olhando para +x (yaw -90) pega.
        assert!(!in_arc(&tg, [0.0; 3], 90.0, 30.0, 45.0, -1.0, 5.0));
        assert!(in_arc(&tg, [0.0; 3], -90.0, 30.0, 45.0, -1.0, 5.0));
        assert!(!in_arc(&tg, [0.0; 3], -90.0, 5.0, 45.0, -1.0, 5.0), "fora do alcance");
        let hit = clip(&tg, [0.0, 1.0, 0.0], [20.0, 1.0, 0.0], 0.0).unwrap();
        assert!((hit[0] - 10.0).abs() < 1e-9);
    }

    #[test]
    fn angulos() {
        assert!((yaw_towards([0.0; 3], [0.0, 0.0, 5.0])).abs() < 1e-4, "sul = 0");
        assert!((yaw_towards([0.0; 3], [-5.0, 0.0, 0.0]) - 90.0).abs() < 1e-4, "oeste = 90");
        assert!((yaw_delta(170.0, -170.0) - 20.0).abs() < 1e-4);
    }
}
