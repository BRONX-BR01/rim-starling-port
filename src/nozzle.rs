//! Onde ficam os bocais dos jatos das costas no modelo que esta na tela.
//!
//! O original poe as chamas em `modelPoint(+-3, -29, 11)` (`RimMath.modelToWorld`: so o yaw do
//! corpo, sem a inclinacao do tronco), em coordenadas do modelo simples; no modelo detalhado
//! (`detail` 2) esse ponto fica ~1,8 bloco atras da placa das costas. Aqui o ponto vai para o
//! espaco do `torso` do rig, encosta na face de tras dos cubos do proprio tronco (a saida do
//! propulsor) e segue a pose do tronco quadro a quadro (corrida, pulo, golpe). O jato tambem gira
//! com o tronco.

use crate::anim::Skel;
use crate::rig::Rig;

pub type M3 = [[f64; 3]; 3];

#[derive(Clone, Copy, Debug)]
pub struct Xf {
    pub r: M3,
    pub t: [f64; 3],
}

pub const ID: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

pub fn mul(a: &M3, b: &M3) -> M3 {
    let mut o = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            o[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    o
}

pub fn apply(a: &M3, v: [f64; 3]) -> [f64; 3] {
    [
        a[0][0] * v[0] + a[0][1] * v[1] + a[0][2] * v[2],
        a[1][0] * v[0] + a[1][1] * v[1] + a[1][2] * v[2],
        a[2][0] * v[0] + a[2][1] * v[1] + a[2][2] * v[2],
    ]
}

pub fn transpose(a: &M3) -> M3 {
    [[a[0][0], a[1][0], a[2][0]], [a[0][1], a[1][1], a[2][1]], [a[0][2], a[1][2], a[2][2]]]
}

fn rx(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
pub fn ry(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
fn rz(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

impl Xf {
    fn then(&self, child: &Xf) -> Xf {
        let t = apply(&self.r, child.t);
        Xf { r: mul(&self.r, &child.r), t: [self.t[0] + t[0], self.t[1] + t[1], self.t[2] + t[2]] }
    }
    pub fn point(&self, p: [f64; 3]) -> [f64; 3] {
        let q = apply(&self.r, p);
        [q[0] + self.t[0], q[1] + self.t[1], q[2] + self.t[2]]
    }
    /// Inversa de uma transformacao rigida.
    fn inverse(&self) -> Xf {
        let rt = transpose(&self.r);
        let t = apply(&rt, self.t);
        Xf { r: rt, t: [-t[0], -t[1], -t[2]] }
    }
}

/// `ModelPart.translateAndRotate` da raiz ate `part` (em texels): offset e depois
/// `rotationZYX(z, y, x)`.
pub fn chain(skel: &Skel, part: usize, posed: bool) -> Xf {
    let mut list = Vec::new();
    let mut i = part as i32;
    while i >= 0 {
        list.push(i as usize);
        i = skel.parent[i as usize];
    }
    let mut x = Xf { r: ID, t: [0.0; 3] };
    for &i in list.iter().rev() {
        let p = if posed { skel.cur[i] } else { skel.rest[i] };
        let r = mul(&mul(&rz(p.rz as f64), &ry(p.ry as f64)), &rx(p.rx as f64));
        x = x.then(&Xf { r, t: [p.x as f64, p.y as f64, p.z as f64] });
    }
    x
}

/// O bocal no espaco do `torso` (texels): o ponto do original levado ao rig detalhado e encostado
/// na face de tras do tronco.
pub fn torso_nozzle(rig: &Rig, skel: &Skel, side: f64) -> Option<[f64; 3]> {
    let ti = skel.find("torso")?;
    let part = rig.parts.iter().find(|p| p.name == "torso")?;
    let d = rig.detail as f64;
    let (mx, my, mz) = (side * 3.0, -29.0, 11.0);
    // `modelToWorld` (sobe (24 - y) x escala/16) = o desenho (sobe (24,016 - y) x escala/detail/16).
    let root = [mx * d, 24.016 - (24.0 - my) * d, mz * d];
    let local = chain(skel, ti, false).inverse().point(root);
    let (x, y) = (local[0] as f32, local[1] as f32);
    let back = part
        .cubes
        .iter()
        .filter(|c| x >= c.origin[0] && x <= c.origin[0] + c.size[0] && y >= c.origin[1] && y <= c.origin[1] + c.size[1])
        .map(|c| c.origin[2] + c.size[2])
        .fold(f32::NEG_INFINITY, f32::max);
    let z = if back.is_finite() { back as f64 + 0.5 } else { local[2] };
    Some([local[0], local[1], z])
}

/// O que o cliente guarda de cada Jaeger desenhado: os dois bocais (em blocos, a partir da posicao
/// da entidade) e a rotacao do tronco no mundo (posado x descanso^-1).
#[derive(Clone, Copy, Debug)]
pub struct Nozzles {
    pub off: [[f64; 3]; 2],
    pub tilt: M3,
}

/// `JaegerRenderer.submit`: yaw (graus, `rotate_about(-yaw)`), escala `[s, -s, -s]`, sobe 1,501.
pub fn world(rig: &Rig, skel: &Skel, yaw: f32, scale: f32) -> Option<Nozzles> {
    let ti = skel.find("torso")?;
    let posed = chain(skel, ti, true);
    let rest = chain(skel, ti, false);
    let yr = ry((-yaw as f64).to_radians());
    let s = scale as f64;
    let to_world = |p: [f64; 3]| {
        // texels -> blocos (/16), translate(0, -1,501, 0), scale(s, -s, -s), yaw.
        let q = [p[0] / 16.0, p[1] / 16.0 - 1.501, p[2] / 16.0];
        apply(&yr, [q[0] * s, -q[1] * s, -q[2] * s])
    };
    let mut off = [[0.0; 3]; 2];
    for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
        let local = torso_nozzle(rig, skel, side)?;
        off[k] = to_world(posed.point(local));
    }
    let flip: M3 = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]];
    let delta = mul(&posed.r, &transpose(&rest.r));
    let tilt = mul(&mul(&yr, &mul(&mul(&flip, &delta), &flip)), &transpose(&yr));
    Some(Nozzles { off, tilt })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rigs;

    /// Na pose de descanso, o bocal fica na mesma altura e lado do `modelPoint` do original, so
    /// que encostado nas costas (mais perto do corpo).
    #[test]
    fn bocal_em_descanso_bate_com_o_original_nas_costas() {
        for (rig, ms) in [(&rigs::GIPSY_DANGER, 3.29 * 3.0), (&rigs::STRIKER_EUREKA, 3.0 * 3.0), (&rigs::COYOTE_TANGO, 3.0 * 3.0)] {
            let skel = Skel::from_rig(rig);
            let scale = ms / rig.detail;
            let n = world(rig, &skel, 0.0, scale).unwrap();
            let k = ms as f64 / 16.0;
            for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
                // Original: yaw 0 -> frente +z, direita -x; lado = -mx k para a direita.
                let java = [side * 3.0 * k, (24.0 + 29.0) * k, -11.0 * k];
                let o = n.off[i];
                assert!((o[0] - java[0]).abs() < 1e-3, "x {o:?} {java:?}");
                assert!((o[1] - java[1]).abs() < 0.05, "y {o:?} {java:?}");
                assert!(o[2] > java[2] && o[2] < 0.0, "z {o:?} {java:?}");
            }
            for r in 0..3 {
                for c in 0..3 {
                    assert!((n.tilt[r][c] - ID[r][c]).abs() < 1e-9);
                }
            }
        }
    }

    #[test]
    fn bocal_segue_a_inclinacao_do_tronco() {
        let rig = &rigs::GIPSY_DANGER;
        let mut skel = Skel::from_rig(rig);
        let a = world(rig, &skel, 0.0, 5.0).unwrap();
        let ti = skel.find("torso").unwrap();
        skel.cur[ti].rx = 0.4;
        let b = world(rig, &skel, 0.0, 5.0).unwrap();
        assert!((a.off[0][1] - b.off[0][1]).abs() > 0.1 || (a.off[0][2] - b.off[0][2]).abs() > 0.1);
        let d = apply(&b.tilt, [0.0, -1.0, 0.0]);
        assert!((d[1] + 1.0).abs() > 0.01);
    }
}
