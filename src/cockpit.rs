//! Cabine do piloto, como no original (`cockpitPosition` = `modelToWorld(0, -43, -4)`): o olho
//! fica 67 unidades do modelo acima do chao (24 dos pes + 43) e 4 a frente, na escala do modelo.

use crate::rig::{Part, Rig};

/// Olho do piloto acima do chao, em unidades do modelo (24 + 43).
pub const EYE_UP: f64 = 67.0;
/// Olho do piloto a frente do centro, em unidades do modelo.
pub const EYE_FWD: f64 = 4.0;
/// O jogador montado fica com o pe 0,6 abaixo do ponto de encaixe (vanilla).
pub const RIDER_SEAT: f64 = 0.6;
/// Altura do olho do jogador (vanilla).
pub const PLAYER_EYE: f64 = 1.62;

/// Olho do piloto em blocos, relativo aos pes do Jaeger: [lado, cima, frente].
pub fn eye_blocks(model_scale: f32) -> [f64; 3] {
    let k = model_scale as f64 / 16.0;
    [0.0, EYE_UP * k, EYE_FWD * k]
}

/// Ponto de encaixe do passageiro (relativo aos pes do Jaeger) que deixa o olho em `eye_blocks`.
pub fn attach(model_scale: f32) -> [f64; 3] {
    let e = eye_blocks(model_scale);
    [e[0], e[1] - PLAYER_EYE + RIDER_SEAT, e[2]]
}

/// Olho em coordenadas do rig (+y para baixo, frente = -z): `detail` texels por unidade.
pub fn eye_in_rig(detail: f32) -> [f32; 3] {
    [0.0, -43.0 * detail, -4.0 * detail]
}

fn rot(v: [f32; 3], r: [f32; 3]) -> [f32; 3] {
    let (r0, r1, r2) = (r[0].to_radians(), r[1].to_radians(), r[2].to_radians());
    let (s, c) = (r0.sin(), r0.cos());
    let v = [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c];
    let (s, c) = (r1.sin(), r1.cos());
    let v = [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c];
    let (s, c) = (r2.sin(), r2.cos());
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

/// Ponto de uma parte para o rig inteiro, na pose de repouso.
pub(crate) fn to_root(rig: &Rig, part: &Part, p: [f32; 3]) -> [f32; 3] {
    let mut v = p;
    let mut cur = part;
    loop {
        v = rot(v, cur.rotation);
        v = [v[0] + cur.pivot[0], v[1] + cur.pivot[1], v[2] + cur.pivot[2]];
        match rig.parts.iter().find(|q| q.name == cur.parent) {
            Some(q) => cur = q,
            None => return v,
        }
    }
}

pub(crate) fn descends(rig: &Rig, part: &Part, ancestor: &str) -> bool {
    let mut cur = part;
    loop {
        if cur.name == ancestor {
            return true;
        }
        match rig.parts.iter().find(|q| q.name == cur.parent) {
            Some(q) => cur = q,
            None => return false,
        }
    }
}

/// Caixa (min, max) de um cubo no rig, em repouso.
pub(crate) fn cube_box(rig: &Rig, part: &Part, c: &crate::rig::Cube) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for i in 0..8 {
        let corner = [
            c.origin[0] + if i & 1 != 0 { c.size[0] } else { 0.0 },
            c.origin[1] + if i & 2 != 0 { c.size[1] } else { 0.0 },
            c.origin[2] + if i & 4 != 0 { c.size[2] } else { 0.0 },
        ];
        let w = to_root(rig, part, corner);
        for k in 0..3 {
            lo[k] = lo[k].min(w[k]);
            hi[k] = hi[k].max(w[k]);
        }
    }
    (lo, hi)
}

/// Z (rig) da frente do que o olho precisaria ultrapassar: a frente da cabeca e a de qualquer
/// cubo de fora da cabeca que cruze a janela do olho (x, y), em repouso.
pub fn front_to_clear(rig: &Rig, model_scale: f32) -> f32 {
    let unit = model_scale / (16.0 * rig.detail); // bloco por unidade do rig
    let win = 0.8 / unit; // janela de 0,8 bloco ao redor do olho
    let eye = eye_in_rig(rig.detail);
    let mut front = f32::MAX;
    for part in rig.parts {
        let is_head = descends(rig, part, "head");
        for c in part.cubes {
            let (lo, hi) = cube_box(rig, part, c);
            let crosses = hi[0] > eye[0] - win && lo[0] < eye[0] + win && hi[1] > eye[1] - win && lo[1] < eye[1] + win;
            if is_head || crosses {
                front = front.min(lo[2]);
            }
        }
    }
    front.min(eye[2])
}

/// Quanto (em blocos, para frente) a camera de 1a pessoa avanca a partir do olho do original para
/// ficar a frente de toda a malha do corpo e da cabeca.
pub fn first_person_push(rig: &Rig, model_scale: f32) -> f64 {
    let unit = model_scale / (16.0 * rig.detail);
    let target = front_to_clear(rig, model_scale) - crate::config::get().first_person_clearance / unit;
    let eye = eye_in_rig(rig.detail);
    ((eye[2] - target) * unit).max(0.0) as f64
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats;

    #[test]
    fn encaixe_deixa_o_olho_a_67_unidades() {
        for s in stats::JAEGERS {
            let k = s.model_scale as f64 / 16.0;
            let a = attach(s.model_scale);
            // pe = encaixe - 0,6; olho = pe + 1,62
            let eye_y = a[1] - RIDER_SEAT + PLAYER_EYE;
            assert!((eye_y - 67.0 * k).abs() < 1e-9, "{}: olho em {eye_y}, esperado {}", s.id, 67.0 * k);
            assert!((a[2] - 4.0 * k).abs() < 1e-9);
        }
    }

    #[test]
    fn camera_de_primeira_pessoa_fica_a_frente_da_malha() {
        for s in stats::JAEGERS {
            let rig = crate::jaeger_rig(s.id).unwrap();
            let unit = s.model_scale / (16.0 * rig.detail);
            let push = first_person_push(rig, s.model_scale);
            // Camera no rig: o original + o avanco (frente = -z).
            let eye = eye_in_rig(rig.detail);
            let z_cam = eye[2] - (push as f32) / unit;
            let (mut head_front, mut body_front) = (f32::MAX, f32::MAX);
            let win = 0.8 / unit;
            for part in rig.parts {
                let is_head = descends(rig, part, "head");
                for c in part.cubes {
                    let (lo, hi) = cube_box(rig, part, c);
                    if is_head {
                        head_front = head_front.min(lo[2]);
                    } else if hi[0] > eye[0] - win && lo[0] < eye[0] + win && hi[1] > eye[1] - win && lo[1] < eye[1] + win {
                        body_front = body_front.min(lo[2]);
                    }
                    // Nenhum cubo fora da cabeca contem o ponto da camera.
                    if !is_head {
                        let inside = (0..3).all(|k| [0.0, eye[1], z_cam][k] > lo[k] && [0.0, eye[1], z_cam][k] < hi[k]);
                        assert!(!inside, "{}: camera dentro de {}", s.id, part.name);
                    }
                }
            }
            assert!(z_cam < head_front, "{}: z_cam {z_cam} nao esta a frente da cabeca {head_front}", s.id);
            assert!(z_cam < body_front, "{}: z_cam {z_cam} nao esta a frente do corpo {body_front}", s.id);
            // Folga real em blocos (maior que o plano de corte de 0,05).
            assert!((body_front - z_cam) * unit >= 0.5, "{}: folga pequena", s.id);
            // E o avanco continua razoavel (menos de meio Jaeger).
            assert!(push > 0.0 && push < s.height as f64 * 0.25, "{}: avanco {push} estranho", s.id);
            println!("{}: avanco {:.2} blocos, z_cam {:.1} < cabeca {:.1}, corpo {:.1}", s.id, push, z_cam, head_front, body_front);
        }
    }

    /// Sem avanco, o olho do original cai DENTRO do torso: e por isso o avanco existe.
    #[test]
    fn olho_do_original_esta_dentro_do_torso() {
        for s in stats::JAEGERS {
            let rig = crate::jaeger_rig(s.id).unwrap();
            let eye = eye_in_rig(rig.detail);
            let mut hits = 0;
            for part in rig.parts.iter().filter(|p| !descends(rig, p, "head")) {
                for c in part.cubes {
                    let (lo, hi) = cube_box(rig, part, c);
                    if (0..3).all(|k| eye[k] > lo[k] && eye[k] < hi[k]) {
                        hits += 1;
                    }
                }
            }
            assert!(hits > 0, "{}", s.id);
        }
    }
}
