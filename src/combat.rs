//! Estado de combate do Jaeger (`CombatState`): uma acao por vez, como no original.
//!
//! Cada golpe tem preparo (do inicio ate o tick de impacto), duracao total e recarga. Enquanto uma
//! acao esta em curso, nenhum outro ataque comeca: o clique e descartado (ou, se
//! `combat.input_buffer_ticks` for maior que 0, guardado e tentado quando a acao acabar). O relogio
//! da acao anda 1/`pace` por tick: o gigante demora `pace` vezes mais para fazer o mesmo golpe.

use crate::config;

#[derive(Clone, Debug, Default)]
pub struct CombatState {
    /// Acao em curso (0 = livre).
    pub action: i32,
    /// Ticks de acao ja passados (0 ate a duracao).
    pub ticks: i32,
    /// Contador que muda a cada acao nova (o cliente usa para reiniciar a animacao).
    pub seq: i32,
    /// Tiro encadeado (recarga rapida).
    pub refire: bool,
    /// O golpe desta acao ja foi dado.
    pub hit_done: bool,
    /// Comando guardado (evento, ticks restantes) para depois da acao.
    pub buffered: Option<(u8, i32)>,
    /// Hitstop: ticks reais em que o relogio da acao fica parado (o golpe acertou).
    pub hitstop: i32,
    clock: f32,
    fresh: bool,
}

impl CombatState {
    pub fn busy(&self) -> bool {
        self.action != 0
    }

    /// Tenta comecar uma acao de jogador. Falha (false) se ja ha acao e a trava esta ligada.
    pub fn begin(&mut self, action: i32) -> bool {
        if self.busy() && config::get().lock_actions {
            return false;
        }
        self.force(action);
        true
    }

    /// Comeca uma acao do sistema (montagem, ligar, tropecar), sem olhar a trava.
    pub fn force(&mut self, action: i32) {
        self.action = action;
        self.ticks = 0;
        self.clock = 0.0;
        self.hit_done = false;
        self.hitstop = 0;
        self.fresh = true;
        self.seq += 1;
    }

    /// A acao que acabou de comecar (uma vez so): serve para tocar o som de preparo.
    pub fn take_started(&mut self) -> Option<i32> {
        if self.fresh && self.busy() {
            self.fresh = false;
            Some(self.action)
        } else {
            self.fresh = false;
            None
        }
    }

    /// Congela o relogio da acao por `ticks` ticks reais (nao empilha: vale o maior).
    pub fn freeze(&mut self, ticks: i32) {
        self.hitstop = self.hitstop.max(ticks.max(0));
    }

    /// Termina a acao.
    pub fn end(&mut self) {
        self.action = 0;
        self.seq += 1;
    }

    /// Um tick do jogo. Devolve true quando passa um tick de acao (1 a cada `pace` ticks).
    pub fn advance(&mut self) -> bool {
        if !self.busy() {
            return false;
        }
        if self.hitstop > 0 {
            self.hitstop -= 1;
            return false;
        }
        self.clock += 1.0 / config::get().pace;
        if self.clock >= 1.0 {
            self.clock -= 1.0;
            self.ticks += 1;
            true
        } else {
            false
        }
    }

    /// Comando que chegou com a acao em curso: descartado, ou guardado se houver buffer.
    pub fn offer(&mut self, ev: u8) {
        let keep = config::get().input_buffer_ticks;
        self.buffered = if keep > 0 { Some((ev, keep)) } else { None };
    }

    /// Preparo (wind-up) restante ate o impacto, em ticks reais.
    pub fn windup_left(&self, impact: i32) -> i32 {
        if self.hit_done || !self.busy() {
            return 0;
        }
        (((impact - self.ticks).max(0)) as f32 * config::get().pace).ceil() as i32
    }
}

/// Congelamento visto pelo cliente: o servidor manda `stop = contador << 5 | ticks`; quando o
/// contador muda, a animacao da acao para por esse tempo. `paused` e o tempo parado acumulado
/// (volta a zero quando comeca outra acao).
#[derive(Clone, Copy, Default, Debug)]
pub struct Freeze {
    last: i32,
    left: f32,
    init: bool,
    pub paused: f32,
}

impl Freeze {
    pub fn pack(counter: i32, ticks: i32) -> i32 {
        (counter << 5) | ticks.clamp(0, 31)
    }

    /// `stop` do servidor e `dt` em ticks desde o ultimo quadro.
    pub fn update(&mut self, stop: i32, dt: f32) {
        if !self.init {
            self.init = true;
            self.last = stop;
        }
        if stop != self.last {
            self.last = stop;
            self.left = (stop & 31) as f32;
        }
        if self.left > 0.0 {
            let used = dt.max(0.0).min(self.left);
            self.left -= used;
            self.paused += used;
        }
    }

    /// Nova acao: comeca do zero.
    pub fn restart(&mut self) {
        self.paused = 0.0;
        self.left = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real_ticks_for(action_ticks: i32) -> i32 {
        let mut s = CombatState::default();
        s.force(1);
        let mut real = 0;
        while s.ticks < action_ticks {
            s.advance();
            real += 1;
            assert!(real < 100_000);
        }
        real
    }

    #[test]
    fn so_uma_acao_por_vez() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = CombatState::default();
        assert!(s.begin(2));
        assert_eq!(s.seq, 1);
        for a in 1..=12 {
            assert!(!s.begin(a), "acao {a} passou durante outra");
        }
        assert_eq!((s.action, s.seq), (2, 1));
        s.end();
        assert!(s.begin(4));
    }

    #[test]
    fn trava_pode_ser_desligada_na_config() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let before = config::get();
        let mut c = before;
        c.lock_actions = false;
        config::set(c);
        let mut s = CombatState::default();
        assert!(s.begin(2));
        assert!(s.begin(4));
        config::set(before);
    }

    #[test]
    fn clique_durante_acao_e_descartado_sem_buffer() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = CombatState::default();
        s.force(2);
        s.offer(7);
        assert_eq!(s.buffered, None);
        let before = config::get();
        let mut c = before;
        c.input_buffer_ticks = 24;
        config::set(c);
        s.offer(7);
        assert_eq!(s.buffered, Some((7, 24)));
        config::set(before);
    }

    #[test]
    fn relogio_anda_um_pace_mais_devagar() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // 22 ticks de acao x 1,732 = 38 ticks reais (1,9 s); 72 x 1,732 = 125 (6,2 s).
        assert!((37..=40).contains(&real_ticks_for(22)));
        assert!((123..=127).contains(&real_ticks_for(72)));
    }

    #[test]
    fn preparo_ate_o_impacto_conta_em_ticks_reais() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = CombatState::default();
        s.force(2);
        // soco: impacto no tick de acao 11 => ~19 ticks reais (0,95 s) de preparo.
        let w = s.windup_left(11);
        assert!((18..=20).contains(&w), "{w}");
        s.hit_done = true;
        assert_eq!(s.windup_left(11), 0);
    }

    #[test]
    fn hitstop_congela_o_relogio_pelo_tempo_pedido() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = CombatState::default();
        s.force(2);
        while s.ticks < 5 {
            s.advance();
        }
        let at = s.ticks;
        s.freeze(3);
        for i in 0..3 {
            assert!(!s.advance(), "avancou durante o hitstop (tick {i})");
            assert_eq!(s.ticks, at);
        }
        // Depois volta ao ritmo normal.
        let mut real = 0;
        while s.ticks == at {
            s.advance();
            real += 1;
            assert!(real < 10);
        }
        assert_eq!(s.ticks, at + 1);
    }

    #[test]
    fn hitstop_alonga_a_acao_exatamente_o_tempo_congelado() {
        let _g = config::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Ticks reais ate a acao chegar ao tick 22, com um congelamento de `stop` ticks no 10.
        let run = |stop: i32| -> i32 {
            let mut s = CombatState::default();
            s.force(2);
            let (mut real, mut done) = (0, false);
            while s.ticks < 22 {
                s.advance();
                real += 1;
                if !done && s.ticks == 10 {
                    done = true;
                    s.freeze(stop);
                }
            }
            real
        };
        assert_eq!(run(2), run(0) + 2);
        assert_eq!(run(3), run(0) + 3);
        // Congelar de novo durante o congelamento nao empilha: vale o maior.
        let mut s = CombatState::default();
        s.force(2);
        s.freeze(3);
        s.freeze(2);
        assert_eq!(s.hitstop, 3);
    }

    #[test]
    fn acao_nova_avisa_uma_vez_so() {
        let mut s = CombatState::default();
        assert_eq!(s.take_started(), None);
        s.force(4);
        assert_eq!(s.take_started(), Some(4));
        assert_eq!(s.take_started(), None);
        s.end();
        assert_eq!(s.take_started(), None);
    }

    #[test]
    fn cliente_congela_a_animacao_quando_o_contador_muda() {
        let mut f = Freeze::default();
        // Primeiro quadro so aprende o contador, sem congelar.
        f.update(Freeze::pack(7, 0), 1.0);
        assert_eq!(f.paused, 0.0);
        // Contador mudou com 3 ticks de hitstop: para por 3 ticks, em quadros de 0,5 tick.
        let stop = Freeze::pack(8, 3);
        for _ in 0..4 {
            f.update(stop, 0.5);
        }
        assert!((f.paused - 2.0).abs() < 1e-6);
        for _ in 0..4 {
            f.update(stop, 0.5);
        }
        assert!((f.paused - 3.0).abs() < 1e-6, "parou {} ticks", f.paused);
        // Sem mudar o contador, nao congela mais.
        f.update(stop, 5.0);
        assert!((f.paused - 3.0).abs() < 1e-6);
        // Acao nova: zera.
        f.restart();
        assert_eq!(f.paused, 0.0);
        assert_eq!(Freeze::pack(2, 99) & 31, 31);
    }
}
