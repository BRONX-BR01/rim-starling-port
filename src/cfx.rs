//! `Fx.send` do original no servidor: cada efeito dos Jaegers (`IMPACT`, `GIANT_BLOW`, `SLAM`,
//! `STEP`, `BLAST`, `PLASMA_BLAST`, `ARC`, `SONIC_BOOM`, `BEAM`, `FLAME_JET`, `DETONATION`,
//! `GIANT_SHOT`, `GIANT_STEP`, `GIANT_RING`, `GIANT_IMPACT`, `THRUST`, `WAKE`...) vira um pacote
//! `rim:fx` com o mesmo tamanho e direcao do Java. O desenho e o `ClientFx` portado em `fxc`.
//!
//! Os metodos guardam a assinatura antiga (o chao achado no servidor e ignorado: o cliente acha o
//! chao e o bloco, como o original). `make` devolve marcas `#fx` que `fx::show` manda como pacote.

use crate::fx::enabled;
use crate::fxc::{kind, Msg, FLAG_METAL, FLAG_STEADY};

type V = [f64; 3];

/// Junta os `Fx.send` de um momento.
pub struct Fx {
    pub out: Vec<Msg>,
}

impl Fx {
    pub fn new() -> Fx {
        Fx { out: Vec::new() }
    }

    fn send(&mut self, k: u8, p: V, size: f32, dir: V, flags: u8) {
        if p.iter().chain(dir.iter()).all(|v| v.is_finite()) && size.is_finite() {
            self.out.push(Msg::new(k, p, size, dir, flags));
        }
    }

    pub fn impact(&mut self, p: V, s: f32, d: V, metal: bool) {
        self.send(kind::IMPACT, p, s, d, if metal { FLAG_METAL } else { 0 });
    }

    pub fn giant_blow(&mut self, p: V, s: f32, d: V, metal: bool, _ground: Option<(f64, &str)>) {
        self.send(kind::GIANT_BLOW, p, s, d, if metal { FLAG_METAL } else { 0 });
    }

    #[allow(dead_code)]
    pub fn slam(&mut self, g: V, r: f32, _block: &str) {
        self.send(kind::SLAM, g, r, [0.0; 3], 0);
    }

    #[allow(dead_code)]
    pub fn step(&mut self, g: V, w: f32, _block: &str) {
        self.send(kind::STEP, g, w, [0.0; 3], 0);
    }

    pub fn giant_step(&mut self, g: V, s: f32, _block: &str) {
        self.send(kind::GIANT_STEP, g, s, [0.0; 3], 0);
    }

    pub fn giant_ring(&mut self, c: V, r: f32, _block: &str) {
        self.send(kind::GIANT_RING, c, r, [0.0; 3], 0);
    }

    pub fn blast(&mut self, p: V, s: f32, _ground: Option<(f64, &str)>) {
        self.send(kind::BLAST, p, s, [0.0; 3], 0);
    }

    pub fn plasma(&mut self, p: V, s: f32, _ground: Option<(f64, &str)>) {
        self.send(kind::PLASMA_BLAST, p, s, [0.0; 3], 0);
    }

    /// `ARC`: de `a` ate `b` (`dir = b - a`).
    pub fn arc(&mut self, a: V, b: V, s: f32) {
        self.send(kind::ARC, a, s, [b[0] - a[0], b[1] - a[1], b[2] - a[2]], 0);
    }

    pub fn boom(&mut self, p: V, d: V, s: f32) {
        self.send(kind::SONIC_BOOM, p, s, d, 0);
    }

    pub fn beam(&mut self, a: V, span: V, s: f32) {
        self.send(kind::BEAM, a, s, span, 0);
    }

    pub fn flame_jet(&mut self, p: V, span: V, s: f32) {
        self.send(kind::FLAME_JET, p, s, span, 0);
    }

    pub fn giant_shot(&mut self, p: V, s: f32, span: V, _ground: Option<(f64, &str)>) {
        self.send(kind::GIANT_SHOT, p, s, span, 0);
    }

    #[allow(dead_code)]
    pub fn detonation(&mut self, p: V, s: f32, _ground: Option<(f64, &str)>) {
        self.send(kind::DETONATION, p, s, [0.0; 3], 0);
    }

    /// `THRUST`: jato de propulsor; `steady` e o pos-combustor continuo (flag 2).
    pub fn thrust(&mut self, p: V, d: V, s: f32, steady: bool) {
        self.send(kind::THRUST, p, s, d, if steady { FLAG_STEADY } else { 0 });
    }

    /// `WAKE`: o rastro da corrida (`size` = largura, `flags` = altura).
    #[allow(dead_code)]
    pub fn wake(&mut self, feet: V, width: f32, motion: V, height: i32) {
        self.send(kind::WAKE, feet, width, motion, height.clamp(0, 255) as u8);
    }

    /// `GIANT_IMPACT`: a aterrissagem (`dir.x` = forca `k`).
    pub fn giant_impact(&mut self, feet: V, radius: f32, k: f32) {
        self.send(kind::GIANT_IMPACT, feet, radius, [k as f64, 0.0, 0.0], 0);
    }

    /// `GIANT_CHARGE`: o brilho de carga.
    pub fn giant_charge(&mut self, p: V, c: f32) {
        self.send(kind::GIANT_CHARGE, p, c, [0.0; 3], 0);
    }

    pub fn other(&mut self, k: u8, p: V, s: f32, d: V, flags: u8) {
        self.send(k, p, s, d, flags);
    }
}

/// O sangue azul do Kaiju gigante (`GiantKaiju`: `GIANT_BLOOD` com o jorro para fora e 0,8 para
/// cima; na morte e no golpe final, para cima). `size` e o `gush`/tamanho do original.
pub fn blue(at: V, size: f32, k: crate::fx::Blue) -> Vec<String> {
    let h = ((at[0] * 12.9898 + at[2] * 78.233).sin() * 43758.5453).fract() * std::f64::consts::TAU;
    let (size, dir) = match k {
        crate::fx::Blue::Hit => (size.clamp(1.0, 4.0), [h.cos(), 0.8, h.sin()]),
        crate::fx::Blue::Crit => ((size * 1.5).clamp(1.0, 6.0), [h.cos(), 0.8, h.sin()]),
        crate::fx::Blue::Death => (size.max(1.0), [0.0, 1.0, 0.0]),
    };
    make(0, |f| f.other(kind::GIANT_BLOOD, at, size, dir, 0))
}

/// Gera os efeitos e devolve as marcas (vazio sem particulas na config).
pub fn make(_seed: u64, f: impl FnOnce(&mut Fx)) -> Vec<String> {
    if !enabled() {
        return Vec::new();
    }
    let mut fx = Fx::new();
    f(&mut fx);
    fx.out.iter().map(Msg::marker).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn efeitos_viram_fx_send() {
        let _g = crate::config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let p = [0.0, 70.0, 0.0];
        let all = [
            make(1, |f| f.impact(p, 1.9, [0.0, 0.0, 1.0], true)),
            make(2, |f| f.giant_blow(p, 3.0, [0.0, 0.0, 1.0], true, Some((64.0, "stone")))),
            make(4, |f| f.blast(p, 3.6, None)),
            make(6, |f| f.arc(p, [10.0, 72.0, 3.0], 1.2)),
            make(8, |f| f.beam(p, [0.0, 0.0, 120.0], 7.2)),
            make(12, |f| f.thrust(p, [0.0, -1.0, 0.0], 3.0, true)),
        ];
        for cmds in &all {
            assert_eq!(cmds.len(), 1);
            let m = Msg::from_marker(&cmds[0]).unwrap();
            assert!(m.kind < kind::COUNT);
        }
        let m = Msg::from_marker(&all[0][0]).unwrap();
        assert_eq!((m.kind, m.flags, m.size), (kind::IMPACT, FLAG_METAL, 1.9));
        let a = Msg::from_marker(&all[3][0]).unwrap();
        assert_eq!(a.dir, [10.0, 2.0, 3.0]);
        let t = Msg::from_marker(&all[5][0]).unwrap();
        assert_eq!((t.kind, t.flags), (kind::THRUST, FLAG_STEADY));
    }
}
