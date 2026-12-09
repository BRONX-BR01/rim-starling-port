//! Colisao entre gigantes.
//!
//! Do original:
//! - `Jaeger3xEntity.keepOut`: o Jaeger gigante nao entra nas caixas solidas do Kaiju gigante
//!   (`GiantKaiju.solidBoxes`, as partes listadas em `Spec.body(PARTS, ...)`): a parte do movimento
//!   que vai para dentro de uma caixa e tirada.
//! - `KaijuEntity.separateFromJaegers`: Jaeger dentro da caixa do Kaiju (inflada 0,2) e empurrado
//!   0,12 para fora por tick e o Kaiju recua 0,04.
//!
//! Extra (`collision.giants_solid`, nao existe no original, onde Jaeger pilotado nao e empurrado e
//! Kaiju tem `isPushable = false`): Jaeger x Jaeger e Kaiju x Kaiju fazem o mesmo `keepOut` com a
//! caixa do outro e, se ja estiverem um dentro do outro, se afastam.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::giant::{self, Aabb};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Jaeger,
    Kaiju(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub kind: Kind,
    pub pos: [f64; 3],
    pub yaw: f32,
    pub half: f64,
    pub height: f64,
    /// Voando (Otachi): fora da colisao do chao.
    pub flying: bool,
    seen: u64,
}

impl Body {
    pub fn new(kind: Kind, pos: [f64; 3], yaw: f32, half: f64, height: f64, flying: bool) -> Body {
        Body { kind, pos, yaw, half, height, flying, seen: 0 }
    }

    /// A caixa da entidade (`getBoundingBox`).
    pub fn aabb(&self) -> Aabb {
        Aabb { min: [self.pos[0] - self.half, self.pos[1], self.pos[2] - self.half], max: [self.pos[0] + self.half, self.pos[1] + self.height, self.pos[2] + self.half] }
    }
}

struct Registry {
    clock: u64,
    bodies: BTreeMap<u32, Body>,
}

static REG: Mutex<Registry> = Mutex::new(Registry { clock: 0, bodies: BTreeMap::new() });

/// Um tick do servidor: quem nao se atualizou ha 3 ticks sai (morto, descarregado).
pub fn advance() {
    let mut r = REG.lock().unwrap();
    r.clock += 1;
    let now = r.clock;
    r.bodies.retain(|_, b| now - b.seen <= 3);
}

pub fn update(id: u32, mut body: Body) {
    let mut r = REG.lock().unwrap();
    body.seen = r.clock;
    r.bodies.insert(id, body);
}

pub fn forget(id: u32) {
    REG.lock().unwrap().bodies.remove(&id);
}

fn others(me: u32, at: [f64; 3], reach: f64) -> Vec<(u32, Body)> {
    let r = REG.lock().unwrap();
    r.bodies
        .iter()
        .filter(|(id, b)| **id != me && (b.pos[0] - at[0]).abs() < reach && (b.pos[2] - at[2]).abs() < reach)
        .map(|(id, b)| (*id, *b))
        .collect()
}

/// Indices das partes solidas de cada Kaiju gigante (`Spec.body(PARTS, ...)`).
pub fn solid_parts(species: &str) -> &'static [usize] {
    match species {
        "slattern" => &[0, 1, 2, 3, 4, 5, 6],
        "scunner" => &[0, 1, 2, 3, 4],
        "leatherback" => &[0, 1, 2, 3, 4, 5, 6, 7, 8],
        "knifehead" => &[0, 1, 2, 3, 4, 9, 10],
        // raiju, spineback, karloff, otachi
        _ => &[0, 1, 2, 3, 4, 5],
    }
}

/// `GiantKaiju.solidBoxes`.
pub fn solid_boxes(species: &str, pos: [f64; 3], yaw: f32) -> Vec<Aabb> {
    let parts = giant::kaiju_parts(species);
    let solid: Vec<giant::Part> = solid_parts(species).iter().filter_map(|i| parts.get(*i).copied()).collect();
    giant::place(&solid, pos, yaw)
}

/// `keepOut(delta)`: tira de `delta` (horizontal) o que entraria em cada caixa que a caixa movida
/// tocaria, na direcao do centro dela.
pub fn keep_out(me: &Aabb, at: [f64; 3], delta: [f64; 2], boxes: &[Aabb]) -> [f64; 2] {
    if delta[0] * delta[0] + delta[1] * delta[1] < 1.0e-6 {
        return delta;
    }
    let next = Aabb { min: [me.min[0] + delta[0], me.min[1], me.min[2] + delta[1]], max: [me.max[0] + delta[0], me.max[1], me.max[2] + delta[1]] };
    let mut out = delta;
    for part in boxes {
        if next.intersects(part) {
            let c = part.center();
            let (dx, dz) = (c[0] - at[0], c[2] - at[2]);
            let d = (dx * dx + dz * dz).sqrt();
            let into = if d < 0.01 { 0.0 } else { (out[0] * dx + out[1] * dz) / d };
            if into > 0.0 {
                out = [out[0] - dx / d * into, out[1] - dz / d * into];
            }
        }
    }
    out
}

/// Para onde fica `to` visto de `from` (horizontal, unitario); colados, para a frente de `yaw`.
pub fn away(from: [f64; 3], to: [f64; 3], yaw: f32) -> [f64; 2] {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let l2 = dx * dx + dz * dz;
    if l2 < 0.001 {
        let r = (yaw as f64).to_radians();
        return [-r.sin(), r.cos()];
    }
    let l = l2.sqrt();
    [dx / l, dz / l]
}

/// O que um Jaeger evita neste tick: as caixas solidas dos Kaiju gigantes a ate 110 blocos e, com
/// `giants_solid`, as caixas dos outros Jaegers. Devolve as caixas e para onde se afastar dos
/// Jaegers em que ja esta dentro.
pub fn jaeger_obstacles(me: u32, body: &Body, extra: bool) -> (Vec<Aabb>, [f64; 2]) {
    let mut boxes = Vec::new();
    let mut push = [0.0; 2];
    let mine = body.aabb();
    for (_, o) in others(me, body.pos, 110.0 + body.half) {
        match o.kind {
            Kind::Kaiju(species) if !o.flying => boxes.extend(solid_boxes(species, o.pos, o.yaw)),
            Kind::Jaeger if extra => {
                let b = o.aabb();
                if mine.intersects(&b) {
                    let a = away(o.pos, body.pos, body.yaw);
                    push = [push[0] + a[0] * 0.12, push[1] + a[1] * 0.12];
                }
                boxes.push(b);
            }
            _ => {}
        }
    }
    (boxes, push)
}

/// `separateFromJaegers`: os Jaegers dentro da caixa do Kaiju (inflada 0,2) e a direcao para fora.
pub fn jaegers_inside(me: u32, body: &Body) -> Vec<(u32, [f64; 2])> {
    let mine = body.aabb().inflate(0.2);
    others(me, body.pos, body.half + 40.0)
        .into_iter()
        .filter(|(_, o)| o.kind == Kind::Jaeger && mine.intersects(&o.aabb()))
        .map(|(id, o)| (id, away(body.pos, o.pos, body.yaw)))
        .collect()
}

/// Extra: as caixas dos outros Kaiju (para o `keepOut`) e o afastamento dos que ja se sobrepoem.
pub fn kaiju_obstacles(me: u32, body: &Body) -> (Vec<Aabb>, [f64; 2]) {
    let mut boxes = Vec::new();
    let mut push = [0.0; 2];
    let mine = body.aabb();
    for (_, o) in others(me, body.pos, body.half + 60.0) {
        if matches!(o.kind, Kind::Kaiju(_)) && !o.flying {
            let b = o.aabb();
            if mine.intersects(&b) {
                let a = away(o.pos, body.pos, body.yaw);
                push = [push[0] + a[0] * 0.06, push[1] + a[1] * 0.06];
            }
            boxes.push(b);
        }
    }
    (boxes, push)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_out_tira_so_o_que_entra() {
        let me = Body::new(Kind::Jaeger, [0.0, 64.0, 0.0], 0.0, 3.0, 30.0, false);
        let wall = Aabb { min: [4.0, 60.0, -10.0], max: [14.0, 100.0, 10.0] };
        // Andando para +x (para dentro): para.
        let out = keep_out(&me.aabb(), me.pos, [2.0, 0.0], &[wall]);
        assert!(out[0].abs() < 1e-9 && out[1].abs() < 1e-9);
        // Andando para -x (para fora): livre.
        assert_eq!(keep_out(&me.aabb(), me.pos, [-2.0, 0.0], &[wall]), [-2.0, 0.0]);
        // Longe: livre.
        assert_eq!(keep_out(&me.aabb(), me.pos, [0.5, 0.0], &[wall]), [0.5, 0.0]);
    }

    #[test]
    fn partes_solidas_do_original() {
        assert_eq!(solid_parts("knifehead"), &[0, 1, 2, 3, 4, 9, 10]);
        assert_eq!(solid_boxes("karloff", [0.0; 3], 0.0).len(), 6);
        assert_eq!(solid_boxes("leatherback", [0.0; 3], 0.0).len(), 9);
    }

    #[test]
    fn afasta_para_fora() {
        let a = away([0.0; 3], [3.0, 0.0, 4.0], 0.0);
        assert!((a[0] - 0.6).abs() < 1e-9 && (a[1] - 0.8).abs() < 1e-9);
    }
}
