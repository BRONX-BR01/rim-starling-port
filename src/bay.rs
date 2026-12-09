//! Jaeger Bay como no Rim original (`JaegerBayBlock` + `JaegerBayBlockEntity`): o bloco guarda um
//! estoque de casco (ate 4000) que o jogador carrega com kits de reparo (120), placas de casco
//! (60), blocos de ferro (25) ou lingotes de ferro (3) — um por clique, a pilha inteira agachado.
//! A cada segundo ele atende os Jaegers estacionados em volta (sem piloto): +6 de energia e ate 12
//! de casco tirados do estoque. Sem estoque, nao conserta. Quebrado, devolve o estoque em placas
//! (1 a cada 60). Acende (`active`) enquanto trabalha, com o som do farol.

use crate::fx;
use crate::jserver::{self, Jaegers, Kinds};
use crate::stats;
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentKey, BlockEntityPart, BlockEntityPartState, BlockEntityTickEvent, BlockPart,
    HostSide, InteractionResult, ItemKey, ItemStack, LevelRef, PermissionLevel, PreRemoveSideEffectsEvent, ServerHost, Tag,
    UseItemOnEvent, UseWithoutItemEvent,
};
use std::ops::ControlFlow;

pub const MAX_STOCK: i32 = 4000;

pub fn stock_codec() -> AttachmentCodec<i32> {
    AttachmentCodec {
        encode: |n, _| Ok(Some([("Stock".into(), Tag::Int(*n))].into())),
        decode: |saved, _| match saved.get(&"Stock".into()) {
            Some(Tag::Int(n)) => Ok((*n).clamp(0, MAX_STOCK)),
            _ => Err(AttachmentError::Decode),
        },
    }
}

/// Itens que carregam a baia, na ordem do `valueOf`.
#[derive(Clone, Copy, Default)]
pub struct BayItems {
    pub kit: Option<ItemKey>,
    pub plating: Option<ItemKey>,
    pub iron_block: Option<ItemKey>,
    pub iron_ingot: Option<ItemKey>,
}

impl BayItems {
    /// `valueOf`: quanto casco cada item vale.
    pub fn value_of(&self, item: ItemKey) -> i32 {
        let is = |k: Option<ItemKey>| k == Some(item);
        if is(self.kit) {
            120
        } else if is(self.plating) {
            60
        } else if is(self.iron_block) {
            25
        } else if is(self.iron_ingot) {
            3
        } else {
            0
        }
    }
}

/// `load`: quantos itens cabem (um, ou a pilha toda agachado) e o novo estoque.
pub fn load(stock: i32, value: i32, count: u32, whole: bool) -> (u32, i32) {
    if value <= 0 {
        return (0, stock);
    }
    let room = ((MAX_STOCK - stock) / value).max(0) as u32;
    let n = room.min(if whole { count } else { 1 });
    (n, stock + n as i32 * value)
}

/// Placas de casco devolvidas ao quebrar (`dropStock`): 1 a cada 60.
pub fn plates_for(stock: i32) -> u32 {
    (stock / 60).max(0) as u32
}

/// Cor da mensagem do estoque: vermelho vazio, ouro abaixo de 500, ciano o resto.
pub fn stock_color(stock: i32) -> &'static str {
    if stock <= 0 {
        "red"
    } else if stock < 500 {
        "gold"
    } else {
        "aqua"
    }
}

/// `BlockPos.asLong` (para espalhar os segundos das baias: `gameTime % 20 == floorMod(pos, 20)`).
pub fn pos_long(p: [i32; 3]) -> i64 {
    ((p[0] as i64 & 0x3FF_FFFF) << 38) | ((p[2] as i64 & 0x3FF_FFFF) << 12) | (p[1] as i64 & 0xFFF)
}

/// O Jaeger (caixa `bb`, tamanho `size`) esta na area da baia em `pos`: dentro de
/// `inflate(36, 12, 36).expandTowards(0, 20, 0)` e de `inflate(12s, 4s, 12s).expandTowards(0, 20s, 0)`.
pub fn covers(pos: [i32; 3], bb: [[f64; 3]; 2], size: f64) -> bool {
    let p = [pos[0] as f64, pos[1] as f64, pos[2] as f64];
    let area = |h: f64, v: f64, up: f64| ([p[0] - h, p[1] - v, p[2] - h], [p[0] + 1.0 + h, p[1] + 1.0 + v + up, p[2] + 1.0 + h]);
    let hits = |(lo, hi): ([f64; 3], [f64; 3])| (0..3).all(|i| bb[0][i] < hi[i] && bb[1][i] > lo[i]);
    hits(area(36.0, 12.0, 20.0)) && hits(area(12.0 * size, 4.0 * size, 20.0 * size))
}

pub struct BayPart {
    pub stock: AttachmentKey<i32>,
    /// `minecraft:electric_spark` (as faiscas do bloco aceso, no cliente).
    pub spark: Option<mod_api::ParticleKey>,
    pub items: BayItems,
    pub jaegers: Jaegers,
    pub kinds: Kinds,
}

impl BlockEntityPartState for BayPart {
    type Data = i32;
    fn state_key(&self) -> &AttachmentKey<i32> {
        &self.stock
    }
}

impl BayPart {
    /// `status`: "Jaeger Bay repair stock: N / 4000 hull" na barra de acao.
    fn status(&self, host: &mut dyn ServerHost, player: mod_api::EntityRef, stock: i32) {
        let line = format!(
            "title @s actionbar {{\"translate\":\"message.rim.bay_stock\",\"with\":[\"{stock}\",\"{MAX_STOCK}\"],\"color\":\"{}\"}}",
            stock_color(stock)
        );
        player.run_command(host, &line, PermissionLevel::Gamemasters, true);
    }

    fn entity_at(&self, host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<mod_api::BlockEntityRef> {
        host.block_entity(level, pos)
    }
}

#[mod_api::sunrise_part]
impl BlockPart for BayPart {
    fn use_item_on(&self, host: HostSide, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let value = click.stack.map_or(0, |s| self.items.value_of(s.item()));
        if value <= 0 {
            // `PASS` vira `TRY_WITH_EMPTY_HAND`: a mao vazia mostra o estoque.
            return Some(InteractionResult::TryWithEmptyHand);
        }
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let Some(player) = host.player(click.player) else { return Some(InteractionResult::Success) };
        let pe = player.entity();
        let Some(level) = pe.level(&*host) else { return Some(InteractionResult::Success) };
        let Some(be) = self.entity_at(host, level, click.pos) else { return Some(InteractionResult::Success) };
        let Some(stack) = click.stack.cloned() else { return Some(InteractionResult::Success) };
        let whole = pe.is_shift_key_down(&*host).unwrap_or(false);
        let mut used = 0;
        let stock = self
            .edit_state(host, be, |_, _tx, stock| {
                let (n, next) = load(*stock, value, stack.count(), whole);
                *stock = next;
                used = n;
                next
            })
            .unwrap_or(0);
        if used > 0 {
            if !player.is_creative(&*host).unwrap_or(false) {
                let slot = match click.hand {
                    mod_api::Hand::Main => player.selected_slot(&*host).unwrap_or(0) as u32,
                    _ => 40,
                };
                let _ = player.set_inventory_slot(host, slot, stack.shrink(used));
            }
            let at = [click.pos[0] as f64 + 0.5, click.pos[1] as f64 + 0.5, click.pos[2] as f64 + 0.5];
            fx::play_vanilla(host, pe, "minecraft:item.armor.equip_iron", at, 1.0, 0.8);
            let _ = be.set_changed(host);
        }
        self.status(host, pe, stock);
        Some(InteractionResult::Success)
    }

    fn use_without_item(&self, host: HostSide, event: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        if click.hand != mod_api::Hand::Main || click.stack.is_some_and(|s| s.count() > 0) {
            return Some(InteractionResult::Pass);
        }
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let Some(player) = host.player(click.player) else { return Some(InteractionResult::Success) };
        let pe = player.entity();
        let Some(level) = pe.level(&*host) else { return Some(InteractionResult::Success) };
        let stock = self.entity_at(host, level, click.pos).and_then(|be| self.state(&*host, be, |v| *v).ok()).unwrap_or(0);
        self.status(host, pe, stock);
        Some(InteractionResult::Success)
    }

    fn has_analog_output(&self, _level: &dyn mod_api::LevelHost, event: &mut mod_api::HasAnalogOutputEvent) {
        event.output = true;
    }

    /// `getAnalogOutputSignal`: `ceil(15 x estoque / 4000)`.
    fn analog_output(&self, level: &mut dyn mod_api::LevelRandomHost, event: &mut mod_api::AnalogOutputEvent) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let stock = self.stock.get_in(level, mod_api::Holder::BlockEntity(pos), |v| *v).unwrap_or(0);
        event.output = analog(stock);
    }

    /// `animateTick`: aceso, 1 em 3 ticks solta uma faisca em cima do bloco.
    fn animate_tick(&self, host: &mut dyn mod_api::ClientHost, event: &mut mod_api::AnimateTickEvent<'_>) {
        let Some(spark) = self.spark else { return };
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        if event.level.block_property(&*host, pos, "active") != Some("true") || event.random.next_int_bound(3) != 0 {
            return;
        }
        let at = [pos[0] as f64 + event.random.next_double(), pos[1] as f64 + 1.05, pos[2] as f64 + event.random.next_double()];
        host.add_particle(&mod_api::ParticleOptions::simple(spark), at, [0.0, 0.05, 0.0]);
    }
}

/// Sinal do comparador da baia.
pub fn analog(stock: i32) -> i32 {
    (15.0 * stock.max(0) as f64 / MAX_STOCK as f64).ceil() as i32
}

#[mod_api::sunrise_part]
impl BlockEntityPart for BayPart {
    fn block_entity_tick(&self, event: &mut BlockEntityTickEvent<'_>) {
        let Some(be) = event.subject.with_view(|view| view.handle()) else { return };
        let host = event.subject.host();
        let (Some(pos), Some(level)) = (be.position(&*host), be.level(&*host)) else { return };
        let Some(time) = level.game_time(&*host) else { return };
        if time.rem_euclid(20) != pos_long(pos).rem_euclid(20) {
            return;
        }
        let mut stock = self.state(&*host, be, |v| *v).unwrap_or(0);
        let p = [pos[0] as f64, pos[1] as f64, pos[2] as f64];
        let min = [p[0] - 36.0, p[1] - 12.0, p[2] - 36.0];
        let max = [p[0] + 37.0, p[1] + 33.0, p[2] + 37.0];
        let mut near: Vec<mod_api::EntityRef> = Vec::new();
        let _ = level.visit_entities_in(&*host, min, max, &mut |e| {
            near.push(e);
            ControlFlow::Continue(())
        });
        let mut working = false;
        let mut changed = false;
        for e in near {
            let Some(kind) = e.kind(&*host).and_then(|k| self.kinds.lock().unwrap().get(&k).cloned()) else { continue };
            let name = kind.trim_start_matches("rim:");
            let Some(js) = stats::JAEGERS.iter().find(|s| s.id == name) else { continue };
            let Some(bb) = e.bounding_box(&*host) else { continue };
            if !covers(pos, bb, crate::giant::SIZE) {
                continue;
            }
            let Some((healed, worked)) = jserver::bay_service(&self.jaegers, e.id(), stock) else { continue };
            working |= worked;
            if healed > 0 {
                stock -= healed;
                changed = true;
                let Some(jp) = e.position(&*host) else { continue };
                let h = js.height as f64;
                let (w, k) = (js.width as f64, (time as f64 * 0.37).sin() * 0.5 + 0.5);
                let at = [jp[0] + (k - 0.5) * w, jp[1] + k * h, jp[2] + (0.5 - k) * w];
                let cmds = [
                    format!("particle minecraft:electric_spark {:.2} {:.2} {:.2} 0.3 0.3 0.3 0.25 12 force", at[0], at[1], at[2]),
                    format!("particle minecraft:lava {:.2} {:.2} {:.2} 0.2 0.2 0.2 0 2 force", at[0], at[1] * 0.8 + jp[1] * 0.2, at[2]),
                ];
                fx::show(host, e, &cmds);
                if (time / 20 + e.id() as i64) % 3 == 0 {
                    let pitch = 1.3 + ((time / 20) % 10) as f32 * 0.03;
                    fx::play(host, e, fx::ev::JAEGER_ASSEMBLE, [jp[0], jp[1] + h * 0.5, jp[2]], 1.2, pitch);
                }
            }
        }
        if changed {
            let left = stock.max(0);
            let _ = self.edit_state(host, be, |_, _tx, s| *s = left);
            let _ = be.set_changed(host);
        }
        // `idleSeconds`: fica aceso ate 2 segundos depois de trabalhar.
        let idle = self.idle(host, pos, working);
        let active = working || idle < 2;
        let on = level.block_property(&*host, pos, "active") == Some("true");
        if on != active {
            let flags = mod_api::BlockUpdateFlags::NEIGHBORS | mod_api::BlockUpdateFlags::CLIENTS;
            let _ = level.set_block_property(host, pos, "active", if active { "true" } else { "false" }, flags);
            if active {
                let c = format!("playsound minecraft:block.beacon.activate block @a {:.1} {:.1} {:.1} 0.8 0.7", p[0] + 0.5, p[1] + 0.5, p[2] + 0.5);
                let _ = host.commands().run_command(&c);
            }
        }
    }

    fn pre_remove_side_effects(&self, level: &mut dyn mod_api::LevelRandomHost, event: &mut PreRemoveSideEffectsEvent<'_>) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let stock = self.stock.get_in(level, mod_api::Holder::BlockEntity(pos), |v| *v).unwrap_or(0);
        let Some(plating) = self.items.plating else { return };
        let mut plates = plates_for(stock);
        // `Containers.dropItemStack` no centro do bloco, pilhas de ate 64.
        while plates > 0 {
            let n = plates.min(64);
            if let Some(stack) = ItemStack::new(plating, n) {
                let _ = event.effects.drop_slot(Some(stack));
            }
            plates -= n;
        }
    }
}

impl BayPart {
    /// Segundos parados de cada baia (`idleSeconds`, comeca em 2).
    fn idle(&self, _host: &mut dyn ServerHost, pos: [i32; 3], working: bool) -> i32 {
        use std::collections::HashMap;
        use std::sync::Mutex;
        static IDLE: Mutex<Option<HashMap<[i32; 3], i32>>> = Mutex::new(None);
        let mut g = IDLE.lock().unwrap();
        let m = g.get_or_insert_with(HashMap::new);
        let e = m.entry(pos).or_insert(2);
        *e = if working { 0 } else { (*e + 1).min(1000) };
        *e
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carrega_como_o_original() {
        assert_eq!(load(0, 120, 16, false), (1, 120));
        assert_eq!(load(0, 120, 16, true), (16, 1920));
        assert_eq!(load(3950, 60, 10, true), (0, 3950), "nao cabe nem uma placa");
        assert_eq!(load(3900, 25, 64, true), (4, 4000));
        assert_eq!(load(10, 0, 5, true), (0, 10));
        assert_eq!(plates_for(4000), 66);
        assert_eq!(plates_for(59), 0);
        assert_eq!((stock_color(0), stock_color(499), stock_color(500)), ("red", "gold", "aqua"));
        assert_eq!((analog(0), analog(1), analog(4000)), (0, 1, 15));
    }

    #[test]
    fn area_da_baia() {
        let bay = [0, 64, 0];
        // Jaeger gigante (largura 20, altura 60) parado ao lado: dentro.
        let near = [[10.0, 64.0, -10.0], [30.0, 124.0, 10.0]];
        assert!(covers(bay, near, 3.0));
        // Longe demais (mais de 36 blocos).
        let far = [[60.0, 64.0, -10.0], [80.0, 124.0, 10.0]];
        assert!(!covers(bay, far, 3.0));
        assert_eq!(pos_long([0, 0, 0]), 0);
        assert_eq!(pos_long([0, 1, 0]), 1);
    }
}
