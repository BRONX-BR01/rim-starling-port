//! `JaegerEntity.getDismountLocationForPassenger`: o piloto desce ao lado do pe do Jaeger, no
//! chao. O Starling nao deixa o mod trocar o ponto de desembarque do vanilla (que larga o jogador
//! em cima da caixa, la no alto), entao o servidor procura o ponto como o original e teleporta o
//! piloto para la assim que ele sai.

use mod_api::{EntityRef, LevelRef, ServerHost};

/// Caixa do jogador em pe (`Pose.STANDING`): 0,6 x 1,8.
const HALF_W: f64 = 0.3;
const TALL: f64 = 1.8;

/// O mundo que a busca le. Separado do host para dar para testar.
pub trait World {
    /// `getBlockFloorHeight` (relativo ao bloco; `None` ou infinito negativo = sem chao).
    fn floor(&self, p: [i32; 3]) -> Option<f64>;
    /// Caixas de colisao do bloco, locais ao bloco.
    fn boxes(&self, p: [i32; 3]) -> Vec<[f64; 6]>;
    fn wet(&self, p: [i32; 3]) -> bool;
    /// `getHeight(MOTION_BLOCKING, x, z)`.
    fn surface(&self, x: i32, z: i32) -> Option<i32>;
}

/// `DismountHelper.isBlockFloorValid`.
fn floor_valid(f: f64) -> bool {
    f.is_finite() && f < 1.0
}

/// `DismountHelper.canDismountTo`: a caixa em pe nao bate em bloco nenhum.
fn fits<W: World>(w: &W, at: [f64; 3]) -> bool {
    let lo = [at[0] - HALF_W, at[1], at[2] - HALF_W];
    let hi = [at[0] + HALF_W, at[1] + TALL, at[2] + HALF_W];
    for x in lo[0].floor() as i32..=(hi[0] - 1e-7).floor() as i32 {
        for y in (lo[1] - 1.0).floor() as i32..=(hi[1] - 1e-7).floor() as i32 {
            for z in lo[2].floor() as i32..=(hi[2] - 1e-7).floor() as i32 {
                for b in w.boxes([x, y, z]) {
                    let (bx0, by0, bz0) = (x as f64 + b[0], y as f64 + b[1], z as f64 + b[2]);
                    let (bx1, by1, bz1) = (x as f64 + b[3], y as f64 + b[4], z as f64 + b[5]);
                    if bx0 < hi[0] - 1e-7 && bx1 > lo[0] + 1e-7 && by0 < hi[1] - 1e-7 && by1 > lo[1] + 1e-7 && bz0 < hi[2] - 1e-7 && bz1 > lo[2] + 1e-7 {
                        return false;
                    }
                }
            }
        }
    }
    true
}

fn norm(v: [f64; 2]) -> [f64; 2] {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-9);
    [v[0] / l, v[1] / l]
}

/// A busca do original: 8 direcoes (frente, lados, diagonais, tras) a 1,2 / 3 / 6 / 10 blocos da
/// borda do casco, descendo de `min(altura, 8)` ate 32 abaixo dos pes. Chao seco ganha; agua so
/// vale se nada seco aparecer (o piloto sai nadando na superficie). Sem nada: a superficie em
/// frente ao pe.
pub fn spot<W: World>(w: &W, pos: [f64; 3], yaw: f32, width: f64, height: f64) -> [f64; 3] {
    let f = crate::gait::forward(yaw);
    let r = crate::gait::right(yaw);
    let dirs = [
        f,
        r,
        [-r[0], -r[1]],
        norm([f[0] + r[0], f[1] + r[1]]),
        norm([f[0] - r[0], f[1] - r[1]]),
        [-f[0], -f[1]],
        norm([-f[0] + r[0], -f[1] + r[1]]),
        norm([-f[0] - r[0], -f[1] - r[1]]),
    ];
    let half = width * 0.5;
    let top = (pos[1] + height.min(8.0)).floor() as i32;
    let bottom = pos[1].floor() as i32 - 32;
    let mut swim: Option<[f64; 3]> = None;
    for out in [1.2, 3.0, 6.0, 10.0] {
        for d in dirs {
            let x = pos[0] + d[0] * (half + out);
            let z = pos[2] + d[1] * (half + out);
            let (bx, bz) = (x.floor() as i32, z.floor() as i32);
            let mut y = top;
            while y >= bottom {
                let fl = w.floor([bx, y, bz]).unwrap_or(f64::NEG_INFINITY);
                if floor_valid(fl) {
                    let loc = [x, y as f64 + fl, z];
                    if fits(w, loc) {
                        if !w.wet([bx, (loc[1] + 0.5).floor() as i32, bz]) {
                            return loc;
                        }
                        if swim.is_some() {
                            break;
                        }
                        let mut s = loc[1].floor() as i32;
                        while s < top + 48 && w.wet([bx, s, bz]) {
                            s += 1;
                        }
                        swim = Some([x, s as f64 - 0.6, z]);
                        break;
                    }
                }
                y -= 1;
            }
        }
    }
    if let Some(s) = swim {
        return s;
    }
    let x = (pos[0] + f[0] * (half + 1.5)).floor() as i32;
    let z = (pos[2] + f[1] * (half + 1.5)).floor() as i32;
    let y = w.surface(x, z).map(|y| y as f64).unwrap_or(pos[1]);
    [x as f64 + 0.5, y, z as f64 + 0.5]
}

struct Live<'a> {
    host: &'a dyn mod_api::Host,
    level: LevelRef,
}

impl World for Live<'_> {
    fn floor(&self, p: [i32; 3]) -> Option<f64> {
        self.level.block_floor_height(self.host, p)
    }
    fn boxes(&self, p: [i32; 3]) -> Vec<[f64; 6]> {
        let mut v = Vec::new();
        let _ = self.level.visit_block_collision(self.host, p, &mut |b| {
            v.push(b);
            std::ops::ControlFlow::Continue(())
        });
        v
    }
    fn wet(&self, p: [i32; 3]) -> bool {
        self.level.fluid_state(self.host, p).is_some_and(|f| !f.is_empty())
    }
    fn surface(&self, x: i32, z: i32) -> Option<i32> {
        crate::breach::height(self.host, self.level, x, z, mod_api::Heightmap::MotionBlocking)
    }
}

/// Poe o (ex-)piloto no pe do Jaeger, olhando para onde olhava.
pub fn place(host: &mut dyn ServerHost, level: LevelRef, jaeger_pos: [f64; 3], yaw: f32, width: f32, height: f32, player: EntityRef) {
    let at = spot(&Live { host: &*host, level }, jaeger_pos, yaw, width as f64, height as f64);
    let rot = player.rotation(&*host).map(|r| [r[0], r[1]]);
    player.teleport_to(host, at, rot);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chao plano: blocos solidos ate `ground` (inclusive), agua de `ground+1` ate `water` em x < 0.
    struct Flat {
        ground: i32,
        water: i32,
    }

    impl World for Flat {
        fn floor(&self, p: [i32; 3]) -> Option<f64> {
            Some(if p[1] <= self.ground { 1.0 } else if p[1] == self.ground + 1 { 0.0 } else { f64::NEG_INFINITY })
        }
        fn boxes(&self, p: [i32; 3]) -> Vec<[f64; 6]> {
            if p[1] <= self.ground { vec![[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]] } else { vec![] }
        }
        fn wet(&self, p: [i32; 3]) -> bool {
            p[0] < 0 && p[1] > self.ground && p[1] <= self.water
        }
        fn surface(&self, _: i32, _: i32) -> Option<i32> {
            Some(self.ground + 1)
        }
    }

    #[test]
    fn piloto_desce_no_chao_ao_lado_do_pe() {
        // Jaeger de 6 de largura e 24 de altura em pe no chao (y=64), olhando para +z (yaw 0).
        let w = Flat { ground: 63, water: 0 };
        let p = spot(&w, [0.5, 64.0, 0.5], 0.0, 6.0, 24.0);
        assert_eq!(p[1], 64.0, "no chao, nao na cabine: {p:?}");
        // Na frente do pe, logo depois da borda do casco (3 + 1,2).
        assert!((p[2] - (0.5 + 4.2)).abs() < 1e-6 && (p[0] - 0.5).abs() < 1e-6, "{p:?}");
    }

    #[test]
    fn jaeger_no_ar_ainda_poe_o_piloto_no_chao() {
        // Jaeger a 20 blocos do chao (afterburner): a busca desce ate 32 abaixo.
        let w = Flat { ground: 63, water: 0 };
        let p = spot(&w, [0.5, 84.0, 0.5], 0.0, 6.0, 24.0);
        assert_eq!(p[1], 64.0);
    }

    #[test]
    fn agua_so_se_nao_houver_chao_seco() {
        // Agua ate y=70 so do lado x<0; a frente (yaw 90 = -x) esta molhada, outro lado seco.
        let w = Flat { ground: 63, water: 70 };
        let p = spot(&w, [0.5, 64.0, 0.5], 90.0, 6.0, 24.0);
        assert_eq!(p[1], 64.0);
        assert!(p[0] >= 0.0, "foi para o lado seco: {p:?}");
    }
}
