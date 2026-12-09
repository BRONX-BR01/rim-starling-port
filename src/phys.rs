//! Fisica de gigantes: peso (gravidade forte), inercia horizontal, degraus e colisao com o terreno.
//!
//! Os Jaegers e Kaiju sao entidades gerais movidas por teleporte; este modulo decide, a cada tick,
//! para onde o corpo vai a partir do deslocamento que a IA/piloto quer. Nada aqui usa a logica de
//! mob comum: o corpo e uma caixa simetrica (9 pontos no chao: centro, 4 lados e 4 cantos), com
//! gravidade, arrasto, velocidade terminal e altura de degrau vindos de `config/rim.json`.

use crate::config;
use mod_api::{Host, LevelRef};

/// Altura de degrau do Jaeger (blocos), da config (`physics.step_height`, padrao 3,0).
pub fn jaeger_step() -> f64 {
    config::get().step_height
}
/// Fracao da velocidade desejada alcancada por tick (atrito do chao: 1 - 0,546).
const AGILITY: f64 = 0.45;

#[derive(Clone, Copy, Default, Debug)]
pub struct Body {
    /// Velocidade horizontal atual (blocos/tick).
    pub vel: [f64; 2],
    /// Velocidade de queda (positiva para baixo).
    pub fall: f64,
    /// Contador de ticks (o esmagamento roda a cada 4).
    pub clock: u32,
}

/// `ground(host, level, x, z, teto)`: altura do chao em (x, z), procurando de `teto` para baixo.
pub type Ground<'a> = &'a dyn Fn(&dyn Host, LevelRef, f64, f64, f64) -> Option<f64>;

/// Os 9 pontos da caixa (em unidades do raio): centro, lados e cantos.
const GRID: [(f64, f64); 9] = [
    (0.0, 0.0),
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (1.0, 1.0),
    (1.0, -1.0),
    (-1.0, 1.0),
    (-1.0, -1.0),
];

type Heights = [Option<f64>; 9];

/// Um tick. `want` e o deslocamento horizontal desejado. Retorna a nova posicao.
pub fn step(
    body: &mut Body,
    host: &dyn Host,
    level: LevelRef,
    ground: Ground<'_>,
    pos: [f64; 3],
    want: [f64; 2],
    half: f64,
    step_h: f64,
) -> [f64; 3] {
    step_core(body, &mut |x, z, y| ground(host, level, x, z, y), pos, want, half, step_h)
}

fn probe(ground: &mut dyn FnMut(f64, f64, f64) -> Option<f64>, x: f64, z: f64, ceiling: f64, r: f64) -> Heights {
    let mut h = [None; 9];
    for (i, (ox, oz)) in GRID.iter().enumerate() {
        h[i] = ground(x + ox * r, z + oz * r, ceiling);
    }
    h
}

/// Caminho livre: nenhum ponto a frente (ou o centro) sobe mais que o degrau.
fn clear(h: &Heights, dir: [f64; 2], y: f64, step_h: f64) -> bool {
    for (i, g) in h.iter().enumerate() {
        let (ox, oz) = GRID[i];
        let ahead = ox * dir[0] + oz * dir[1];
        if i == 0 || ahead > 1e-9 {
            if let Some(g) = g {
                if *g - y > step_h + 0.01 {
                    return false;
                }
            }
        }
    }
    true
}

/// Chao que sustenta o corpo: o ponto mais alto da caixa que cabe no degrau.
fn support(h: &Heights, y: f64, step_h: f64) -> Option<f64> {
    h.iter().flatten().copied().filter(|g| *g - y <= step_h + 0.01).fold(None, |m, g| Some(m.map_or(g, |m: f64| m.max(g))))
}

/// Nucleo da fisica, sem o jogo: `ground(x, z, teto)` devolve a altura do chao procurando do teto
/// (pos.y + degrau + 1) para baixo; assim o que passa do degrau conta como parede e o que fica
/// por cima (copa de arvore, laje) nao prende o corpo.
pub fn step_core(
    body: &mut Body,
    ground: &mut dyn FnMut(f64, f64, f64) -> Option<f64>,
    pos: [f64; 3],
    want: [f64; 2],
    half: f64,
    step_h: f64,
) -> [f64; 3] {
    let cfg = config::get();
    let r = (half * 0.85).clamp(0.5, 8.0);
    let ceiling = pos[1] + step_h + 1.0;
    // Inercia: a velocidade so persegue o desejado aos poucos (acelera e freia devagar).
    body.vel[0] += (want[0] - body.vel[0]) * AGILITY;
    body.vel[1] += (want[1] - body.vel[1]) * AGILITY;
    for v in body.vel.iter_mut() {
        if v.abs() < 1e-4 {
            *v = 0.0;
        }
    }
    let (mut x, mut z) = (pos[0], pos[2]);
    let mut here = probe(ground, x, z, ceiling, r);
    if body.vel != [0.0, 0.0] {
        let tries: [[f64; 2]; 3] = [body.vel, [body.vel[0], 0.0], [0.0, body.vel[1]]];
        for (n, mv) in tries.iter().enumerate() {
            let len = (mv[0] * mv[0] + mv[1] * mv[1]).sqrt();
            if len < 1e-6 {
                continue;
            }
            let (nx, nz) = (x + mv[0], z + mv[1]);
            let h = probe(ground, nx, nz, ceiling, r);
            if clear(&h, [mv[0] / len, mv[1] / len], pos[1], step_h) {
                x = nx;
                z = nz;
                here = h;
                // Deslizou numa parede: o eixo bloqueado perde a velocidade.
                match n {
                    1 => body.vel[1] = 0.0,
                    2 => body.vel[0] = 0.0,
                    _ => {}
                }
                break;
            }
            if n == 2 {
                body.vel = [0.0, 0.0];
            }
        }
        if (x, z) == (pos[0], pos[2]) {
            body.vel = [0.0, 0.0];
        }
    }
    let mut y = pos[1];
    if body.fall < 0.0 {
        // Levantado por um golpe (`knock` com `up`): sobe e a gravidade freia.
        y -= body.fall;
        body.fall = (body.fall + cfg.gravity) * cfg.drag;
        return [x, y, z];
    }
    if let Some(g) = support(&here, y, step_h) {
        if g > y + 1e-6 {
            // Degrau: sobe suave, `climb_per_tick` por tick.
            y = (y + cfg.climb_per_tick).min(g);
            body.fall = 0.0;
        } else if y - g > 0.05 {
            // Caindo: gravidade forte (config) ate o chao, com velocidade terminal.
            body.fall = ((body.fall + cfg.gravity) * cfg.drag).min(cfg.terminal_velocity);
            y = (y - body.fall).max(g);
            if y <= g {
                body.fall = 0.0;
            }
        } else {
            y = g;
            body.fall = 0.0;
        }
    }
    [x, y, z]
}

/// Esmaga o que estiver na frente (arvores, paredes, morros), como o `plowTerrain` do original.
/// Nao toca no chao dos pes. `height` = ate que altura (blocos acima dos pes). Retorna quantos
/// blocos quebrou.
pub fn plow(host: &mut dyn mod_api::ServerHost, level: LevelRef, pos: [f64; 3], dir: [f64; 2], half: f64, height: f64, limit: u32) -> u32 {
    let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
    if len < 1e-6 {
        return 0;
    }
    let (ux, uz) = (dir[0] / len, dir[1] / len);
    let (sx, sz) = (-uz, ux);
    let wide = (half * 0.8).min(7.0);
    let top = height.clamp(1.0, 32.0);
    let mut broken = 0;
    let mut f = half.min(6.0);
    while f <= half.min(6.0) + 3.0 {
        let mut w = -wide;
        while w <= wide {
            let x = (pos[0] + ux * f + sx * w).floor() as i32;
            let z = (pos[2] + uz * f + sz * w).floor() as i32;
            let mut dy = 0.1;
            while dy <= top {
                let y = (pos[1] + dy).floor() as i32;
                if broken >= limit {
                    return broken;
                }
                if let Ok(Some(_)) = level.destroy_block(host, [x, y, z], false, None, None, false) {
                    broken += 1;
                }
                dy += 1.0;
            }
            w += 1.0;
        }
        f += 1.0;
    }
    broken
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUND: f64 = 64.0;
    const HALF: f64 = 6.0;

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn step_h() -> f64 {
        jaeger_step()
    }

    /// Mundo de teste: chao plano em 64 e um degrau (altura `h`) a partir de x = 10.
    fn world(h: f64) -> impl FnMut(f64, f64, f64) -> Option<f64> {
        move |x, _z, _y| Some(if x >= 10.0 { GROUND + h } else { GROUND })
    }

    fn walk(h: f64, ticks: usize) -> (Body, Vec<[f64; 3]>) {
        let mut body = Body::default();
        let mut w = world(h);
        let mut pos = [0.0, GROUND, 0.0];
        let mut trail = vec![pos];
        for _ in 0..ticks {
            pos = step_core(&mut body, &mut w, pos, [0.4, 0.0], HALF, step_h());
            trail.push(pos);
        }
        (body, trail)
    }

    #[test]
    fn config_padrao_e_pesada_com_degrau_3() {
        let _g = lock();
        let c = config::get();
        assert_eq!(c.step_height, 3.0);
        assert!(c.gravity > 0.08, "gravidade {} nao e mais forte que a vanilla", c.gravity);
        assert!(c.terminal_velocity >= 2.0);
        assert!(c.climb_per_tick > 0.0 && c.climb_per_tick <= 1.0);
    }

    #[test]
    fn queda_segue_a_gravidade_da_config_sem_flutuar() {
        let _g = lock();
        let c = config::get();
        let mut body = Body::default();
        let mut w = world(0.0);
        let mut pos = [0.0, GROUND + 30.0, 0.0];
        let (mut v, mut expect) = (0.0f64, GROUND + 30.0);
        let mut landed_at = None;
        for t in 1..=120 {
            // O mundo esta 30 blocos abaixo: a busca (teto = y + degrau + 1) ainda tem que achar.
            let mut deep = |x: f64, z: f64, _y: f64| w(x, z, 0.0);
            pos = step_core(&mut body, &mut deep, pos, [0.0, 0.0], HALF, step_h());
            v = ((v + c.gravity) * c.drag).min(c.terminal_velocity);
            expect = (expect - v).max(GROUND);
            assert!((pos[1] - expect).abs() < 1e-9, "tick {t}: y {} esperado {expect}", pos[1]);
            if landed_at.is_none() && pos[1] == GROUND {
                landed_at = Some(t);
            }
        }
        let t = landed_at.expect("nunca pousou");
        // Mais pesado que o vanilla (0,08): 30 blocos em menos de ~30 ticks e nao instantaneo.
        let (mut vv, mut yy, mut vanilla_t) = (0.0f64, GROUND + 30.0, 0);
        while yy > GROUND {
            vv = (vv + 0.08) * 0.98;
            yy -= vv;
            vanilla_t += 1;
        }
        assert!(t < vanilla_t, "pousou no tick {t}, vanilla {vanilla_t}: nao ficou mais pesado");
        assert!(t >= 12, "caiu rapido demais (tick {t})");
        assert_eq!(pos[1], GROUND);
        assert_eq!(body.fall, 0.0);
    }

    #[test]
    fn velocidade_de_queda_respeita_o_limite_terminal() {
        let _g = lock();
        let c = config::get();
        let mut body = Body::default();
        let mut w = |_x: f64, _z: f64, _y: f64| Some(0.0);
        let mut pos = [0.0, 5000.0, 0.0];
        let mut maxfall = 0.0f64;
        for _ in 0..200 {
            let before = pos[1];
            pos = step_core(&mut body, &mut w, pos, [0.0, 0.0], HALF, step_h());
            maxfall = maxfall.max(before - pos[1]);
        }
        assert!(maxfall <= c.terminal_velocity + 1e-9, "caiu {maxfall} por tick");
        assert!(maxfall > c.terminal_velocity * 0.9, "nunca chegou perto do limite");
    }

    #[test]
    fn parado_no_chao_nao_quica() {
        let _g = lock();
        let mut body = Body::default();
        let mut w = world(0.0);
        let mut pos = [0.0, GROUND, 0.0];
        for _ in 0..200 {
            pos = step_core(&mut body, &mut w, pos, [0.0, 0.0], HALF, step_h());
            assert_eq!(pos, [0.0, GROUND, 0.0]);
        }
    }

    #[test]
    fn sobe_degraus_de_1_a_3_blocos_sem_prender() {
        let _g = lock();
        let climb = config::get().climb_per_tick;
        for h in [1.0, 2.0, 3.0] {
            let (_, trail) = walk(h, 200);
            let last = trail[trail.len() - 1];
            assert!(last[0] > 40.0, "h={h}: parou em x={}", last[0]);
            assert!((last[1] - (GROUND + h)).abs() < 1e-9, "h={h}: y final {}", last[1]);
            let mut stalled = 0;
            let mut prev_y = GROUND;
            for w in trail.windows(2) {
                // Nunca desce nem volta, e a subida por tick e limitada (sem tranco).
                assert!(w[1][1] >= w[0][1] - 1e-9, "h={h}: quicou ({} -> {})", w[0][1], w[1][1]);
                assert!(w[1][1] - w[0][1] <= climb + 1e-9, "h={h}: salto de {}", w[1][1] - w[0][1]);
                if w[1][0] - w[0][0] < 1e-6 && w[1][0] < 40.0 {
                    stalled += 1;
                    assert!(stalled < 3, "h={h}: travou em x={}", w[1][0]);
                } else {
                    stalled = 0;
                }
                prev_y = prev_y.max(w[1][1]);
            }
            assert!(prev_y <= GROUND + h + 1e-9);
        }
    }

    #[test]
    fn degrau_acima_do_limite_bloqueia_e_zera_a_velocidade() {
        let _g = lock();
        let wall = step_h() + 1.0;
        let (body, trail) = walk(wall, 200);
        let last = trail[trail.len() - 1];
        assert!(last[0] < 10.0, "atravessou parede de {wall} blocos: x={}", last[0]);
        assert_eq!(last[1], GROUND);
        assert_eq!(body.vel, [0.0, 0.0]);
    }

    #[test]
    fn caixa_nao_entra_na_parede_com_nenhum_canto() {
        let _g = lock();
        // Parede alta a partir de x = 10: a borda da frente (centro + raio) nunca passa dela.
        let (_, trail) = walk(step_h() + 2.0, 300);
        let r = (HALF * 0.85).clamp(0.5, 8.0);
        for p in &trail {
            assert!(p[0] + r < 10.0 + 1e-6, "borda da frente entrou na parede: x={}", p[0]);
        }
    }

    #[test]
    fn desliza_na_parede_em_vez_de_travar() {
        let _g = lock();
        // Parede alta em x >= 10; empurrando na diagonal (+x, +z), o corpo ainda anda em z.
        let mut body = Body::default();
        let mut w = |x: f64, _z: f64, _y: f64| Some(if x >= 10.0 { GROUND + 10.0 } else { GROUND });
        let mut pos = [0.0, GROUND, 0.0];
        for _ in 0..200 {
            pos = step_core(&mut body, &mut w, pos, [0.3, 0.3], HALF, step_h());
        }
        assert!(pos[0] < 10.0, "atravessou: x={}", pos[0]);
        assert!(pos[2] > 40.0, "prendeu na parede: z={}", pos[2]);
        assert_eq!(pos[1], GROUND);
    }

    #[test]
    fn borda_de_degrau_sustenta_a_caixa_sem_afundar() {
        let _g = lock();
        // Um degrau de 2 blocos so sob o canto da frente: o corpo sobe, nao fica enterrado.
        let mut body = Body::default();
        let mut w = world(2.0);
        let mut pos = [5.0, GROUND, 0.0]; // centro em 5, canto da frente em 5 + 0,85 x 6 = 10,1
        for _ in 0..30 {
            pos = step_core(&mut body, &mut w, pos, [0.0, 0.0], HALF, step_h());
        }
        assert!((pos[1] - (GROUND + 2.0)).abs() < 1e-9, "y = {}", pos[1]);
    }

    #[test]
    fn teto_alto_nao_prende_o_corpo() {
        let _g = lock();
        // Laje a 10 blocos acima: fica fora da busca (teto = y + degrau + 1) e nao vira parede.
        let mut body = Body::default();
        let mut w = |_x: f64, _z: f64, ceiling: f64| Some(if ceiling >= GROUND + 10.0 { GROUND + 10.0 } else { GROUND });
        let mut pos = [0.0, GROUND, 0.0];
        for _ in 0..100 {
            pos = step_core(&mut body, &mut w, pos, [0.3, 0.0], HALF, step_h());
        }
        assert!(pos[0] > 20.0, "prendeu embaixo da laje: x={}", pos[0]);
    }

    #[test]
    fn desce_degrau_caindo_com_a_gravidade() {
        let _g = lock();
        let c = config::get();
        // Anda de um degrau de 3 blocos para o chao: cai (nao desliza nem flutua).
        let mut body = Body::default();
        let mut w = |x: f64, _z: f64, _y: f64| Some(if x < 10.0 { GROUND + 3.0 } else { GROUND });
        let mut pos = [0.0, GROUND + 3.0, 0.0];
        let mut v = 0.0f64;
        let mut falling = false;
        for _ in 0..120 {
            let before = pos;
            pos = step_core(&mut body, &mut w, pos, [0.4, 0.0], HALF, step_h());
            if pos[1] < before[1] {
                v = if falling { ((v + c.gravity) * c.drag).min(c.terminal_velocity) } else { c.gravity * c.drag };
                falling = true;
                assert!(before[1] - pos[1] <= v + 1e-9 + (before[1] - GROUND).max(0.0), "caiu mais que a gravidade");
            }
        }
        assert!(falling, "nunca caiu");
        assert_eq!(pos[1], GROUND);
    }

    #[test]
    fn inercia_acelera_e_freia_aos_poucos() {
        let _g = lock();
        let mut body = Body::default();
        let mut w = world(0.0);
        let mut pos = [0.0, GROUND, 0.0];
        let mut speeds = vec![];
        for _ in 0..12 {
            let before = pos[0];
            pos = step_core(&mut body, &mut w, pos, [0.5, 0.0], HALF, step_h());
            speeds.push(pos[0] - before);
        }
        assert!(speeds[0] < 0.3, "arrancou de golpe: {}", speeds[0]);
        assert!(speeds.windows(2).all(|p| p[1] >= p[0] - 1e-12), "aceleracao nao e monotona");
        let top = pos[0];
        let mut stop = vec![];
        for _ in 0..30 {
            let before = pos[0];
            pos = step_core(&mut body, &mut w, pos, [0.0, 0.0], HALF, step_h());
            stop.push(pos[0] - before);
        }
        assert!(stop[0] > 0.0, "parou de repente");
        assert!(stop.windows(2).all(|p| p[1] <= p[0] + 1e-12), "frenagem nao e monotona");
        assert!(pos[0] - top < 2.0 && stop[29] < 1e-3);
    }
}
