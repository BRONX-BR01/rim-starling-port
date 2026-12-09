//! Renderizador animado dos Jaegers: `JModel` (jaeger.rs) + estado por entidade (so o resumo
//! `JSync` vem do servidor; marcha, tempo da acao e morte o cliente calcula).

use crate::anim::Skel;
use crate::client::apply;
use crate::jaeger::{self, JModel, JState};
use crate::rig::{JaegerStats, Rig};
use crate::sync::JSync;
use mod_api::{AttachmentKey, BlockEntityDrawContext, EntityRenderState, EntityRenderer, ModelPart};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
struct Track {
    fresh: bool,
    last_age: f32,
    last_pos: [f64; 3],
    limb_pos: f32,
    limb_amp: f32,
    speed: f32,
    action: i32,
    seq: i32,
    seq_age: f32,
    dead_age: Option<f32>,
    freeze: crate::combat::Freeze,
    /// Passada gigante (`GAIT_KEY`) posta na idade do cliente.
    offset: Option<i32>,
    gait: Option<Box<crate::gait::GiantGait>>,
    motion: crate::jgiant::JMotion,
    vy: f32,
}

pub struct JaegerRenderer {
    model: Mutex<JModel>,
    baked: Mutex<ModelPart>,
    tracks: Mutex<HashMap<u32, Track>>,
    key: AttachmentKey<JSync>,
    texture: String,
    glow: String,
    scale: f32,
    variant: usize,
    stats: &'static JaegerStats,
    rig: &'static Rig,
}

impl JaegerRenderer {
    pub fn new(mod_id: &str, stats: &'static JaegerStats, rig: &'static Rig, key: AttachmentKey<JSync>) -> Self {
        Self {
            model: Mutex::new(JModel::new(rig)),
            baked: Mutex::new(rig.bake()),
            tracks: Mutex::new(HashMap::new()),
            key,
            texture: format!("{mod_id}:entity/jaeger/{}", stats.id),
            glow: format!("{mod_id}:entity/jaeger/{}_glow", stats.id),
            scale: stats.model_scale / rig.detail,
            variant: jaeger::variant_index(stats.id),
            stats,
            rig,
        }
    }

    fn state(&self, entity: &EntityRenderState, tr: &mut Track) -> JState {
        let age = entity.age;
        let sync = entity
            .attachments
            .as_ref()
            .and_then(|a| a.get(&self.key).ok().flatten())
            .copied()
            .unwrap_or_default();
        let dead = sync.flags & 16 != 0;
        let dt = age - tr.last_age;
        let was_fresh = tr.fresh;
        tr.freeze.update(sync.stop, if was_fresh { dt.clamp(0.0, 6.0) } else { 0.0 });
        if !tr.fresh || !(0.0..=6.0).contains(&dt) {
            tr.fresh = true;
            tr.last_pos = entity.position;
            tr.last_age = age;
            tr.action = sync.action;
            tr.seq = sync.seq;
            tr.seq_age = age;
            tr.limb_amp = 0.0;
            tr.speed = 0.0;
            tr.dead_age = if dead { Some(age - 200.0) } else { None };
            // Um Jaeger que ja estava montando quando o jogador chegou: continua do meio.
            if sync.action == jaeger::ASSEMBLE {
                tr.seq_age = age;
            }
        } else if dt > 0.0 {
            let dx = (entity.position[0] - tr.last_pos[0]) as f32;
            let dz = (entity.position[2] - tr.last_pos[2]) as f32;
            let per_tick = (dx * dx + dz * dz).sqrt() / dt;
            let k = 1.0 - 0.7_f32.powf(dt);
            tr.speed += (per_tick - tr.speed) * k;
            // Passada ligada a distancia andada (sem patinar): ~10,8 blocos por ciclo, como o
            // original ao andar. A amplitude chega ao maximo ja em passo de marcha.
            let target = (per_tick * 6.0).min(1.4);
            tr.limb_amp += (target - tr.limb_amp) * (1.0 - 0.6_f32.powf(dt));
            tr.limb_pos += per_tick * 0.873 * dt;
            let vy = ((entity.position[1] - tr.last_pos[1]) as f32) / dt;
            tr.vy += (vy - tr.vy) * (1.0 - 0.3_f32.powf(dt));
            tr.last_pos = entity.position;
            tr.last_age = age;
        }
        if sync.seq != tr.seq {
            tr.action = sync.action;
            tr.seq = sync.seq;
            tr.seq_age = age;
            tr.freeze.restart();
        }
        if dead && tr.dead_age.is_none() {
            tr.dead_age = Some(age);
        }
        let flags = sync.flags;
        let assembling = flags & 8 != 0;
        JState {
            id: entity.id,
            variant: self.variant,
            age: age / crate::config::get().pace,
            tick_count: (age / crate::config::get().pace).floor(),
            limb_swing: tr.limb_pos,
            limb_amp: tr.limb_amp,
            run: ((tr.speed / (crate::config::get().pace * crate::config::get().speed_scale as f32) - 0.45) / 0.85).clamp(0.0, 1.0),
            action: if assembling { jaeger::ASSEMBLE } else { tr.action },
            // Hitstop: a animacao da acao para enquanto o golpe "pesa".
            action_t: ((age - tr.seq_age) - tr.freeze.paused).max(0.0) / crate::config::get().pace,
            refire: flags & 32 != 0,
            bracing: flags & 1 != 0,
            emp: flags & 2 != 0,
            powered: flags & 4 != 0,
            wreck: flags & 512 != 0,
            assembling,
            dead,
            death_time: tr.dead_age.map_or(0.0, |d| (age - d) / crate::config::get().pace),
            dodge: sync.dodge,
            head_yaw: 0.0,
            head_pitch: entity.pitch.clamp(-60.0, 60.0),
        }
    }
}

impl JaegerRenderer {
    /// `GiantGipsyModel` le a passada do `Jaeger3xEntity`: a mesma do servidor, na idade do cliente.
    fn giant_in(&self, entity: &EntityRenderState, tr: &mut Track, st: &JState) -> Option<crate::jgiant::JGiantIn> {
        let key = crate::sync::GAIT_KEY.get()?;
        let gs = entity.attachments.as_ref().and_then(|a| a.get(key).ok().flatten())?;
        let js = entity.attachments.as_ref().and_then(|a| a.get(&self.key).ok().flatten()).copied().unwrap_or_default();
        let server_tick = *gs.gait.first()? as i32;
        let tick = entity.age.floor() as i32;
        let offset = match tr.offset {
            Some(o) if (tick - server_tick - o).abs() <= 2 => o,
            _ => tick - server_tick,
        };
        tr.offset = Some(offset);
        let mut gait = match tr.gait.take() {
            Some(g) => *g,
            None => crate::gait::GiantGait::new(crate::jgiant::jaeger_build(self.stats.id).0),
        };
        if !gait.restore(&gs.gait, offset) {
            return None;
        }
        let yaw = entity.yaw;
        let body_in_reach = gs.flags & 4 != 0;
        let g = crate::giant_rig::GiantIn {
            gait,
            motion: Default::default(),
            struck_at: (gs.struck_at + offset) as f32,
            struck_power: gs.struck_power,
            lost: 0,
            aggressive: false,
            foe_near: body_in_reach,
            partial: entity.age - entity.age.floor(),
            at: crate::gait::Body { x: entity.position[0], y: entity.position[1], z: entity.position[2], yaw, tick },
            yaw_now: yaw,
            model_scale: self.stats.model_scale,
        };
        Some(crate::jgiant::JGiantIn {
            g,
            m: std::mem::take(&mut tr.motion),
            raw: entity.age,
            pace: crate::config::get().pace,
            seized: js.flags & 128 != 0,
            armless: js.flags & 64 != 0,
            body_in_reach,
            on_ground: gs.flags & 1 != 0,
            vy: tr.vy,
            clearance: gs.lost as f32 / 10.0,
            powered: st.powered,
            wreck: st.wreck,
            burning: js.flags & 256 != 0,
            emp: st.emp,
            emp_immune: jaeger::VARIANTS[self.variant.min(jaeger::VARIANTS.len() - 1)].emp_immune,
            dead: st.dead,
            id: entity.id,
            variant: self.variant,
        })
    }

    fn armless(&self, entity: &EntityRenderState) -> bool {
        entity
            .attachments
            .as_ref()
            .and_then(|a| a.get(&self.key).ok().flatten())
            .is_some_and(|s| s.flags & 64 != 0)
    }
}

impl EntityRenderer for JaegerRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let mut model = self.model.lock().map_err(|_| "modelo travado".to_string())?;
        let mut baked = self.baked.lock().map_err(|_| "modelo travado".to_string())?;
        let mut tracks = self.tracks.lock().map_err(|_| "estado travado".to_string())?;
        if tracks.len() > 64 {
            tracks.retain(|_, t| (entity.age - t.last_age).abs() < 40.0);
        }
        let tr = tracks.entry(entity.id).or_default();
        let st = self.state(entity, tr);
        let mut giant = self.giant_in(entity, tr, &st);
        model.animate_with(&st, giant.as_mut());
        if let Some(j) = giant {
            tr.motion = j.m;
            tr.gait = Some(Box::new(j.g.gait));
        }
        // Braco esquerdo arrancado por um Kaiju (flag 64 do servidor).
        if self.armless(entity) {
            model.hide_left_arm();
        }
        if crate::pilot::FIRST_PERSON_PILOT.load(std::sync::atomic::Ordering::Relaxed) == entity.id {
            model.hide_head();
        }
        apply(&model.s, &mut baked);
        // Os bocais das costas na pose deste quadro (os jatos do pos-combustor e da esquiva).
        if let Some(n) = crate::nozzle::world(self.rig, &model.s, entity.yaw, self.scale) {
            crate::fxc::set_nozzles(entity.id, n);
        }

        let glow = if st.dead {
            (1.0 - (st.death_time / 60.0)).clamp(0.1, 1.0)
        } else if st.assembling {
            (st.action_t / 100.0).clamp(0.0, 1.0) * 0.6
        } else if st.powered {
            0.85 + 0.15 * (st.age * 0.1).sin()
        } else {
            0.18
        };
        let c = (glow.clamp(0.0, 1.0) * 255.0) as u32;
        let tint = (c << 16) | (c << 8) | c;

        let light = draw.light();
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], -entity.yaw, [0.0; 3]);
        draw.scale([self.scale, -self.scale, -self.scale]);
        draw.translate([0.0, -1.501, 0.0]);
        draw.model_part(&baked, &self.texture, 0xFFFFFF);
        draw.set_light(0x00F0_00F0);
        draw.model_part(&baked, &self.glow, tint);
        draw.set_light(light);
        draw.pop();
        Ok(())
    }
}

#[allow(dead_code)]
fn _skel_marker(_: &Skel) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jaeger::*;
    use crate::rigs;

    fn rigs_all() -> Vec<(&'static str, &'static Rig)> {
        vec![
            ("gipsy_danger", &rigs::GIPSY_DANGER),
            ("striker_eureka", &rigs::STRIKER_EUREKA),
            ("crimson_typhoon", &rigs::CRIMSON_TYPHOON),
            ("cherno_alpha", &rigs::CHERNO_ALPHA),
            ("coyote_tango", &rigs::COYOTE_TANGO),
            ("horizon_brave", &rigs::HORIZON_BRAVE),
        ]
    }

    fn finite(m: &JModel, what: &str) {
        for (i, p) in m.s.cur.iter().enumerate() {
            for v in [p.x, p.y, p.z, p.rx, p.ry, p.rz] {
                assert!(v.is_finite(), "{what}: parte {} nao finita", m.s.names[i]);
                assert!(v.abs() < 400.0, "{what}: parte {} fora de escala ({v})", m.s.names[i]);
            }
        }
    }

    #[test]
    fn cabeca_some_so_na_visao_do_piloto() {
        for (vi, (_, rig)) in rigs_all().into_iter().enumerate() {
            let head = m_head(rig);
            let mut m = JModel::new(rig);
            let st = JState { variant: vi, powered: true, ..JState::default() };
            m.animate(&st);
            assert!(m.s.cur[head].visible, "cabeca deveria aparecer por padrao");
            m.hide_head();
            assert!(!m.s.cur[head].visible, "cabeca deveria sumir na visao do piloto");
            // O proximo quadro (sem pedir para esconder) volta a mostrar.
            m.animate(&st);
            assert!(m.s.cur[head].visible, "cabeca nao voltou para os outros jogadores");
        }
    }

    fn m_head(rig: &'static Rig) -> usize {
        JModel::new(rig).s.names.iter().position(|n| *n == "head").unwrap()
    }

    #[test]
    fn todas_as_acoes_dos_jaegers_sao_finitas() {
        for (vi, (name, rig)) in rigs_all().into_iter().enumerate() {
            let mut m = JModel::new(rig);
            let v = variant(name);
            let actions = [NONE, PUNCH_LEFT, PUNCH_RIGHT, UPPERCUT, SLAM, WEAPON, SPECIAL, SPECIAL_ALT, DASH, HORN, STAGGER, ASSEMBLE, POWER_UP];
            for a in actions {
                let (dur, _) = action_timing(v, a, false);
                for step in 0..=(dur + 10) {
                    for dodge in 0..4 {
                        let st = JState {
                            id: 7 + vi as u32,
                            variant: variant_index(name),
                            age: 100.0 + step as f32,
                            limb_swing: step as f32 * 0.7,
                            limb_amp: 0.8,
                            run: 0.5,
                            action: a,
                            action_t: step as f32,
                            powered: true,
                            assembling: a == ASSEMBLE,
                            dodge,
                            head_pitch: 20.0,
                            head_yaw: 10.0,
                            ..Default::default()
                        };
                        m.animate(&st);
                        finite(&m, &format!("{name} acao {a} t {step}"));
                    }
                }
            }
            // desligado, EMP, frenagem, morte
            for (powered, emp, bracing) in [(false, false, false), (true, true, false), (true, false, true)] {
                let st = JState { id: 1, variant: variant_index(name), age: 50.0, powered, emp, bracing, ..Default::default() };
                m.animate(&st);
                finite(&m, &format!("{name} estado"));
            }
            for t in 0..180 {
                let st = JState { id: 2, variant: variant_index(name), age: 10.0 + t as f32, dead: true, death_time: t as f32, ..Default::default() };
                m.animate(&st);
                finite(&m, &format!("{name} morte {t}"));
            }
        }
    }

    #[test]
    fn jaeger_andando_mexe_as_pernas() {
        let mut m = JModel::new(&rigs::GIPSY_DANGER);
        let leg = m.s.get("left_leg");
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for i in 0..80 {
            let st = JState { id: 3, variant: 0, age: i as f32, limb_swing: i as f32, limb_amp: 1.0, powered: true, ..Default::default() };
            m.animate(&st);
            lo = lo.min(m.s.cur[leg].rx);
            hi = hi.max(m.s.cur[leg].rx);
        }
        assert!(hi - lo > 0.5, "perna quase parada: {lo}..{hi}");
    }

    #[test]
    fn soco_move_o_braco_direito() {
        let mut m = JModel::new(&rigs::GIPSY_DANGER);
        let arm = m.s.get("right_arm");
        let mut min = f32::MAX;
        for t in 0..22 {
            let st = JState { id: 4, variant: 0, age: t as f32, powered: true, action: PUNCH_RIGHT, action_t: t as f32, ..Default::default() };
            m.animate(&st);
            min = min.min(m.s.cur[arm].rx);
        }
        assert!(min < -1.0, "braco nao subiu no soco: {min}");
    }

    struct Flat;
    impl crate::gait::Terrain for Flat {
        fn ground_at(&mut self, _x: f64, _z: f64, _from: f64) -> f64 {
            64.0
        }
        fn ground_within(&mut self, _x: f64, y: f64, _z: f64) -> bool {
            y < 64.0
        }
    }

    /// `GiantGipsyModel`: passada de verdade do servidor, restaurada no cliente, em cada acao,
    /// montagem, morte, preso e no ar. Tudo finito e as pernas capturadas.
    #[test]
    fn camada_gigante_dos_jaegers() {
        use crate::gait::{Body, GiantGait};
        use crate::giant_rig::GiantIn;
        use crate::jgiant::{jaeger_build, JGiantIn, JMotion};
        for (vi, (name, rig)) in rigs_all().into_iter().enumerate() {
            let stats = crate::stats::JAEGERS.iter().find(|s| s.id == name).expect("stats");
            let mut m = JModel::new(rig);
            let v = variant(name);
            let mut server = GiantGait::new(jaeger_build(name).0);
            let mut client = GiantGait::new(jaeger_build(name).0);
            let mut motion = JMotion::default();
            let mut body = Body { x: 0.0, y: 64.0, z: 0.0, yaw: 0.0, tick: 0 };
            let mut tick = 0;
            let mut steps = 0;
            let actions = [NONE, PUNCH_LEFT, PUNCH_RIGHT, UPPERCUT, SLAM, WEAPON, SPECIAL, SPECIAL_ALT, DASH, HORN, STAGGER, POWER_UP, ASSEMBLE];
            for (n, a) in actions.into_iter().enumerate() {
                let (dur, _) = action_timing(v, a, false);
                for step in 0..(dur + 10) {
                    tick += 1;
                    if a == NONE {
                        body.z += 0.5;
                        body.yaw = (tick as f32 * 0.2).sin() * 15.0;
                    }
                    body.tick = tick;
                    server.tick(&body, true, a == NONE, &mut Flat, &mut |_, _, _| steps += 1);
                    let snap = server.snapshot(tick);
                    assert!(client.restore(&snap, 100));
                    for half in [0.0f32, 0.5] {
                        let age = (tick + 100) as f32 + half;
                        let st = JState {
                            id: 7 + vi as u32,
                            variant: variant_index(name),
                            age,
                            action: a,
                            action_t: step as f32 + half,
                            powered: a != POWER_UP || step > 30,
                            assembling: a == ASSEMBLE,
                            dodge: (step % 4) as i32,
                            head_pitch: 15.0,
                            dead: n == actions.len() - 1 && step > dur,
                            death_time: (step - dur).max(0) as f32,
                            ..Default::default()
                        };
                        let mut j = JGiantIn {
                            g: GiantIn {
                                gait: client.clone(),
                                motion: Default::default(),
                                struck_at: if step == 5 { age - 1.0 } else { -1000.0 },
                                struck_power: 1.0,
                                lost: 0,
                                aggressive: false,
                                foe_near: step % 2 == 0,
                                partial: half,
                                at: Body { tick: tick + 100, ..body },
                                yaw_now: body.yaw,
                                model_scale: stats.model_scale,
                            },
                            m: std::mem::take(&mut motion),
                            raw: age,
                            pace: crate::config::get().pace,
                            seized: a == HORN,
                            armless: a == SLAM,
                            body_in_reach: step % 3 == 0,
                            on_ground: a != DASH,
                            vy: if a == DASH { -0.8 } else { 0.0 },
                            clearance: if a == DASH { 20.0 - step as f32 * 0.5 } else { 0.0 },
                            powered: st.powered,
                            wreck: false,
                            burning: a == DASH,
                            emp: a == STAGGER,
                            emp_immune: v.emp_immune,
                            dead: st.dead,
                            id: st.id,
                            variant: st.variant,
                        };
                        m.animate_with(&st, Some(&mut j));
                        motion = j.m;
                        finite(&m, &format!("{name} gigante acao {a} t {step}"));
                    }
                }
            }
            assert!(steps > 0, "{name}: a passada nunca pisou");
        }
    }
}
