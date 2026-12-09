//! Pacific Rim: The Breach (Rim) para o Starling. Port pessoal, lote 1.
//!
//! Lote 1: blocos, itens, receitas, texturas e sons (dados), mais os 8 Kaiju e os 6 Jaegers como
//! entidades gerais desenhadas a partir dos rigs originais. Os Kaiju andam ate o jogador mais
//! proximo, atacam, tomam dano e morrem com loot. Os Jaegers ficam parados (pilotagem vem depois).
//!
//! O estado "andando" vai para o cliente pelo pitch da entidade (1.0 andando, 0.0 parado): o
//! renderizador nao ve a posicao, so yaw, pitch e idade.
mod anim;
mod attacks;
mod client;
mod jaeger;
mod jclient;
mod cockpit;
mod combat;
mod config;
mod fx;
mod gait;
mod giant_server;
mod giant_rig;
mod giant_attacks;
mod giant_models;
mod giant_ai;
mod giant_strike;
mod giant_limb;
mod hud;
mod jserver;
mod jgiant;
mod jfx;
mod cfx;
mod collide;
mod breach;
mod destruction;
mod dismount;
mod items;
mod cores;
mod wreck;
mod advance;
mod manual;
mod upgrades;
mod gterrain;
mod interior_gen;
mod interior;
mod bossbar;
mod carcass;
mod parasite_rig;
mod nozzle;
mod fxc;
mod fxp;
mod phys;
mod pilot;
mod rig;
mod rigs;
mod server;
mod species;
mod stats;
mod bay;
mod giant;
mod kstrike;
mod hits;
mod projectile;
mod sync;
mod weapons;

use mod_api::{
    self, AttachmentKey, AttackEntityEvent, BuildCreativeModeTabContentsEvent, CreativeTabVisibility, ItemKey, BlockEntityDrawContext, EntityPart, EntityRef, EntityRenderState,
    EntityInteractEvent, EntityRenderer, EntitySpawn, Hand, Flow, GeneralEntityCategory, GeneralEntityTickEvent,
    GeneralSavePolicy, Hooks, HostSide, InteractionResult, ItemPart, ModelPart, PermissionLevel,
    RegisterEntityRenderersEvent, Registrar, RegistrationContext, ServerHost, SpawnBody,
    UseOnEvent,
};
use rig::{JaegerStats, KaijuStats, Rig};
use server::{MobState, Mobs};
use std::sync::{Arc, Mutex};
use sync::{JSync, KSync};

const MOD_ID: &str = "rim";

#[derive(Default)]
struct Mod {
    mobs: Mobs,
    jaegers: jserver::Jaegers,
    kinds: jserver::Kinds,
    key: Mutex<Option<AttachmentKey<KSync>>>,
    jkey: Mutex<Option<AttachmentKey<JSync>>>,
    inputs: pilot::Inputs,
    /// Item so do icone animado da aba: fica fora de todas as listas do criativo.
    hidden: Mutex<Option<ItemKey>>,
    /// Itens de reparo: kit de reparo do Jaeger e bloco de ferro.
    repair: Mutex<Option<(ItemKey, ItemKey)>>,
    /// Bloco Jaeger Bay (Shatterdome): conserta o Jaeger que fica perto.
    bay: Mutex<Option<mod_api::BlockKey>>,
    /// Estado dos projeteis (plasma, missil, cuspe de Kaiju).
    proj: Mutex<Option<AttachmentKey<projectile::Proj>>>,
    /// Itens que os projeteis mostram: foguete, bola de slime, dente de Kaiju.
    proj_items: Mutex<[Option<ItemKey>; 3]>,
    /// Estado do pedaco cortado do gigante (`GiantLimbEntity`).
    limb: Mutex<Option<AttachmentKey<giant_limb::Limb>>>,
}

/// Comportamento de um Kaiju (uma instancia por especie), ligado ao tipo com `entity_part`.
struct KaijuPart {
    name: &'static str,
    stats: &'static KaijuStats,
    mobs: Mobs,
    jaegers: jserver::Jaegers,
    kinds: jserver::Kinds,
    key: Option<AttachmentKey<KSync>>,
}

#[mod_api::sunrise_part]
impl EntityPart for KaijuPart {
    fn general_entity_tick(&self, event: &mut GeneralEntityTickEvent<'_>) {
        let Some(entity) = event.subject.with_view(|view| view.handle()) else {
            return;
        };
        server::tick(
            &self.mobs,
            &self.jaegers,
            &self.kinds,
            event.subject.host(),
            self.name,
            self.stats,
            entity,
            self.key.as_ref(),
            &|h, level, x, z, y| ground_y(h, level, x, z, y),
        );
    }
}

/// Comportamento de um Jaeger (uma instancia por variante).
struct JaegerPart {
    stats: &'static JaegerStats,
    jaegers: jserver::Jaegers,
    kinds: jserver::Kinds,
    mobs: Mobs,
    inputs: pilot::Inputs,
    key: Option<AttachmentKey<JSync>>,
    bay: Option<mod_api::BlockKey>,
}

#[mod_api::sunrise_part]
impl EntityPart for JaegerPart {
    fn general_entity_tick(&self, event: &mut GeneralEntityTickEvent<'_>) {
        let Some(entity) = event.subject.with_view(|view| view.handle()) else {
            return;
        };
        jserver::tick(
            &self.jaegers,
            &self.mobs,
            &self.kinds,
            event.subject.host(),
            self.stats,
            entity,
            self.key.as_ref(),
            &|h, level, x, z, y| ground_y(h, level, x, z, y),
            &self.inputs,
            self.bay,
        );
    }
}

/// Ovo de Kaiju / nucleo de Jaeger: clique direito num bloco invoca a entidade.
struct SpawnerPart {
    kind: String,
}

#[mod_api::sunrise_part]
impl ItemPart for SpawnerPart {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            // Cliente: so preve o balanco da mao.
            return Some(InteractionResult::Success);
        };
        let Some(player) = host.player(event.player) else {
            return Some(InteractionResult::Success);
        };
        let pe = player.entity();
        let Some(level) = pe.level(&*host) else {
            return Some(InteractionResult::Success);
        };
        let pos = [
            event.pos[0] as f64 + 0.5 + event.face[0] as f64,
            event.pos[1] as f64 + event.face[1].max(0) as f64,
            event.pos[2] as f64 + 0.5 + event.face[2] as f64,
        ];
        let mut spawn = EntitySpawn::new(SpawnBody::General);
        spawn.rotation = Some([0.0, 0.0]);
        if level.spawn_entity(host, &self.kind, pos, &spawn).is_none() {
            return Some(InteractionResult::Fail);
        }
        // Ovo gasto fora do criativo (`SpawnEggItem.useOn`).
        if !player.is_creative(&*host).unwrap_or(false) {
            let slot = if event.hand == Hand::Off { "weapon.offhand" } else { "weapon.mainhand" };
            pe.run_command(host, &format!("item modify entity @s {slot} {{\"function\":\"minecraft:set_count\",\"count\":-1,\"add\":true}}"), PermissionLevel::Gamemasters, true);
        }
        Some(InteractionResult::Success)
    }
}

fn jaeger_rig(id: &str) -> Option<&'static Rig> {
    Some(match id {
        "gipsy_danger" => &rigs::GIPSY_DANGER,
        "striker_eureka" => &rigs::STRIKER_EUREKA,
        "crimson_typhoon" => &rigs::CRIMSON_TYPHOON,
        "cherno_alpha" => &rigs::CHERNO_ALPHA,
        "coyote_tango" => &rigs::COYOTE_TANGO,
        "horizon_brave" => &rigs::HORIZON_BRAVE,
        _ => return None,
    })
}

impl Mod {
    /// Clique direito no Kaiju morto (frasco de vidro, sem interior) ou no parasita (frasco de amonia).
    fn carcass_interact(&self, host: HostSide<'_>, event: &mut EntityInteractEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        if event.hand != Hand::Main {
            return None;
        }
        let id = event.entity as u32;
        let pe = host.players().acting_player()?.entity();
        let holds = |host: &mut dyn ServerHost, item: &str| {
            pe.run_command(host, &format!("execute if items entity @s weapon.mainhand {item}"), PermissionLevel::Gamemasters, true)
        };
        if event.kind == carcass::PARASITE {
            if holds(host, "rim:ammonia_bottle") && carcass::bottle_parasite(host, id) {
                return Some(InteractionResult::Success);
            }
            return None;
        }
        let dead = self.mobs.lock().unwrap().get(&id).is_some_and(|s| s.is_dead());
        if !dead {
            return None;
        }
        let e = host.entity(id)?;
        let bottle = holds(host, "minecraft:glass_bottle");
        carcass::bottle(host, e, bottle).then_some(InteractionResult::Success)
    }
}

fn kaiju_stats(id: &str) -> Option<&'static KaijuStats> {
    stats::KAIJU.iter().find(|s| s.id == id)
}

fn jaeger_stats(id: &str) -> Option<&'static JaegerStats> {
    stats::JAEGERS.iter().find(|s| s.id == id)
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, cx: &RegistrationContext) {
        *self.repair.lock().unwrap() = Some((r.item_key(&format!("{MOD_ID}:jaeger_repair_kit")), r.item_key("minecraft:iron_block")));
        *self.bay.lock().unwrap() = Some(r.block_key(&format!("{MOD_ID}:jaeger_bay")));
        // Jaeger Bay com estoque (`JaegerBayBlockEntity`): tipo de bloco-entidade proprio.
        // Os dados das invasoes (`RimWorldData`): proximo evento, eventos vencidos, a Fenda.
        if let Ok(k) = r.register_attachment_type(mod_api::AttachmentDescriptor::new("rim:breach", breach::Saved::default).serialize(breach::saved_codec())) {
            breach::set_key(k);
        }
        if let Ok(stock) = r.register_attachment_type(mod_api::AttachmentDescriptor::new("rim:bay_stock", || 0i32).serialize(bay::stock_codec())) {
            let items = bay::BayItems {
                kit: Some(r.item_key(&format!("{MOD_ID}:jaeger_repair_kit"))),
                plating: Some(r.item_key(&format!("{MOD_ID}:hull_plating"))),
                iron_block: Some(r.item_key("minecraft:iron_block")),
                iron_ingot: Some(r.item_key("minecraft:iron_ingot")),
            };
            let kind = r.block_entity_type("jaeger_bay").blocks(&["jaeger_bay"]).build();
            let spark = Some(r.particle_key("minecraft:electric_spark"));
            let part = bay::BayPart { stock, spark, items, jaegers: self.jaegers.clone(), kinds: self.kinds.clone() };
            let _ = r.block_entity_part_with_state(&kind, part);
        }
        // config/rim.json: le o que ja existe (a hitbox e fixada agora) e registra o arquivo, que
        // e criado com os padroes se faltar e relido sozinho quando voce salva.
        if let Some(dir) = cx.instance_dir().and_then(|d| d.to_path_buf()) {
            if let Ok(text) = std::fs::read_to_string(dir.join("config").join("rim.json")) {
                let _ = config::apply_text(&text);
            }
        }
        let listener: Arc<mod_api::ConfigListener> = Arc::new(|_event, snap| config::apply_text(&snap.text).map(|_| ()));
        let _ = r.register_config(
            mod_api::ConfigSpec::new(mod_api::ConfigKind::Common, config::DEFAULT_JSON).file("rim.json"),
            Some(listener),
        );
        {
            let id = || mod_api::PayloadId(pilot::CHANNEL.into());
            r.payload_handlers().registrar("1").play_bidirectional(
                id(),
                Arc::new(pilot::ServerHandler { inputs: self.inputs.clone() }),
                Some(Arc::new(pilot::ClientHandler)),
            );
        }
        {
            let id = mod_api::PayloadId(hud::CHANNEL.into());
            r.payload_handlers().registrar("1").play_to_client(id, Some(Arc::new(hud::HudHandler)));
        }
        {
            // `Fx.send`: os efeitos do `ClientFx`, desenhados no cliente com particulas proprias.
            let id = mod_api::PayloadId(fxc::CHANNEL.into());
            r.payload_handlers().registrar("1").play_to_client(id, Some(Arc::new(fxc::FxHandler)));
            let jet = mod_api::PayloadId(fxc::JET_CHANNEL.into());
            r.payload_handlers().registrar("1").play_to_client(jet, Some(Arc::new(fxc::JetHandler)));
        }
        fxp::register(r);
        fxc::register(r);
        destruction::register(r);
        wreck::register(r);
        interior::register(r);
        for (id, key) in pilot::KEYS {
            r.register_key_mapping(mod_api::KeyRegistration::new(id, key).label(&format!("Rim: {id}")));
        }
        let key = sync::register(r);
        sync::register_gait(r);
        let jkey = sync::register_jaeger(r);
        *self.jkey.lock().unwrap() = jkey.clone();
        *self.hidden.lock().unwrap() = Some(r.item_key(&format!("{MOD_ID}:tab_icon")));
        *self.key.lock().unwrap() = key.clone();
        // Projeteis de verdade (`ModEntities`: plasma_bolt 0,6, missile 0,5, kaiju_projectile 0,8).
        *self.proj.lock().unwrap() = projectile::register(r);
        *self.proj_items.lock().unwrap() = [
            Some(r.item_key("minecraft:firework_rocket")),
            Some(r.item_key("minecraft:slime_ball")),
            Some(r.item_key(&format!("{MOD_ID}:kaiju_tooth"))),
        ];
        // O pedaco que o gigante perde (`giant_limb`: 8 x 4, sem salvar, imune a fogo).
        *self.limb.lock().unwrap() = giant_limb::register(r);
        if let Ok(k) = r.declare_general_entity("giant_limb", GeneralEntityCategory::Misc, 8.0, 4.0, None, GeneralSavePolicy::NoSave, true, false, true, None, 16, 2, 1, &[]) {
            self.kinds.lock().unwrap().insert(k, format!("{MOD_ID}:giant_limb"));
        }
        r.entity_part(&format!("{MOD_ID}:giant_limb"), giant_limb::LimbPart { jaegers: self.jaegers.clone() });
        for (id, size) in [("plasma_bolt", 0.6), ("missile", 0.5), ("kaiju_projectile", 0.8)] {
            let declared = r.declare_general_entity(
                id,
                GeneralEntityCategory::Misc,
                size,
                size,
                None,
                GeneralSavePolicy::Save,
                true,
                false,
                false,
                None,
                12,
                1,
                1,
                &[],
            );
            if let Ok(k) = declared {
                self.kinds.lock().unwrap().insert(k, format!("{MOD_ID}:{id}"));
            }
            r.entity_part(
                &format!("{MOD_ID}:{id}"),
                projectile::ProjPart { kaiju: self.mobs.clone(), jaegers: self.jaegers.clone(), kinds: self.kinds.clone() },
            );
        }
        // Itens com uso proprio (`rim.modid.item`).
        { let k = r.item_key(&format!("{MOD_ID}:kaiju_scanner")); r.item_part(k, items::ScannerPart { mobs: self.mobs.clone(), kinds: self.kinds.clone() }); }
        { let k = r.item_key(&format!("{MOD_ID}:drift_rig")); r.item_part(k, items::DriftRigPart); }
        { let k = r.item_key(&format!("{MOD_ID}:breach_charge")); r.item_part(k, items::ChargePart); }
        { let k = r.item_key(&format!("{MOD_ID}:kaiju_fertilizer")); r.item_part(k, items::FertilizerPart); }
        { let k = r.item_key(&format!("{MOD_ID}:field_manual")); r.item_part(k, items::ManualPart); }
        for s in stats::KAIJU {
            let egg = r.item_key(&format!("{MOD_ID}:{}_spawn_egg", s.id));
            r.item_part(
                egg,
                SpawnerPart {
                    kind: format!("{MOD_ID}:{}", s.id),
                },
            );
            let (hw, hh) = config::hitbox(s.width, s.height);
            let declared = r.declare_general_entity(
                s.id,
                GeneralEntityCategory::Misc,
                hw as f64,
                hh as f64,
                None,
                GeneralSavePolicy::Save,
                true,
                true,
                false,
                None,
                16,
                1,
                1,
                &[],
            );
            if let Ok(k) = declared {
                self.kinds.lock().unwrap().insert(k, format!("{MOD_ID}:{}", s.id));
            }
            r.entity_part(
                &format!("{MOD_ID}:{}", s.id),
                KaijuPart {
                    name: s.id,
                    stats: s,
                    mobs: self.mobs.clone(),
                    jaegers: self.jaegers.clone(),
                    kinds: self.kinds.clone(),
                    key: key.clone(),
                },
            );
        }
        for s in stats::JAEGERS {
            let core = r.item_key(&format!("{MOD_ID}:{}_core", s.id));
            r.item_part(
                core,
                cores::CorePart {
                    kind: format!("{MOD_ID}:{}", s.id),
                    stats: s,
                    jaegers: self.jaegers.clone(),
                },
            );
            // Cockpit do original (ver cockpit.rs).
            let attach = cockpit::attach(s.model_scale);
            let (hw, hh) = config::hitbox(s.width, s.height);
            let declared = r.declare_general_entity(
                s.id,
                GeneralEntityCategory::Misc,
                hw as f64,
                hh as f64,
                Some(attach),
                GeneralSavePolicy::Save,
                true,
                true,
                false,
                None,
                16,
                1,
                1,
                &[],
            );
            if let Ok(k) = declared {
                self.kinds.lock().unwrap().insert(k, format!("{MOD_ID}:{}", s.id));
            }
            r.entity_part(
                &format!("{MOD_ID}:{}", s.id),
                JaegerPart {
                    stats: s,
                    kinds: self.kinds.clone(),
                    jaegers: self.jaegers.clone(),
                    mobs: self.mobs.clone(),
                    inputs: self.inputs.clone(),
                    key: jkey.clone(),
                    bay: *self.bay.lock().unwrap(),
                },
            );
        }
    }

    fn register_entity_renderers(
        &self,
        _context: &RegistrationContext,
        event: &mut RegisterEntityRenderersEvent<'_>,
    ) {
        let key = self.key.lock().unwrap().clone();
        for s in stats::KAIJU {
            let animated = key
                .clone()
                .and_then(|k| client::KaijuRenderer::new(MOD_ID, s, k));
            if let Some(r) = animated {
                event.renderers.register(format!("{MOD_ID}:{}", s.id), Arc::new(r));
            } else if let Some(rig) = client::kaiju_rig(s.id) {
                event.renderers.register(
                    format!("{MOD_ID}:{}", s.id),
                    Arc::new(RigRenderer::new(rig, "kaiju", s.id, s.model_scale, false)),
                );
            }
        }
        // `KaijuParasiteRenderer`: o modelo do parasita (rig do original, sem animar as pernas).
        event.renderers.register(
            carcass::PARASITE.to_string(),
            Arc::new(RigRenderer::new(&parasite_rig::KAIJU_PARASITE, "kaiju", "kaiju_parasite", 1.0, false)),
        );
        if let Some(pk) = self.proj.lock().unwrap().clone() {
            let ik = *self.proj_items.lock().unwrap();
            let items = ik.map(|k| k.and_then(|k| mod_api::ItemStack::new(k, 1)));
            for id in ["plasma_bolt", "missile", "kaiju_projectile"] {
                event.renderers.register(
                    format!("{MOD_ID}:{id}"),
                    Arc::new(projectile::ProjRenderer { items: items.clone(), key: pk.clone() }),
                );
            }
        }
        if let Some(lk) = self.limb.lock().unwrap().clone() {
            event.renderers.register(format!("{MOD_ID}:giant_limb"), Arc::new(giant_limb::LimbRenderer::new(MOD_ID, lk)));
        }
        let jkey = self.jkey.lock().unwrap().clone();
        for s in stats::JAEGERS {
            if let Some(rig) = jaeger_rig(s.id) {
                if let Some(k) = jkey.clone() {
                    event.renderers.register(
                        format!("{MOD_ID}:{}", s.id),
                        Arc::new(jclient::JaegerRenderer::new(MOD_ID, s, rig, k)),
                    );
                } else {
                    event.renderers.register(
                        format!("{MOD_ID}:{}", s.id),
                        Arc::new(RigRenderer::new(rig, "jaeger", s.id, s.model_scale, true)),
                    );
                }
            }
        }
    }

    /// `Rim.playerJoined`: o Manual de Campo na primeira entrada (`manualGiven`, aqui uma tag do jogador).
    /// `ModVillagers`: o negociante de Kaiju trabalha na mesa de especimes (todos os estados),
    /// som de trabalho do acougueiro, trocas `rim:kaiju_dealer/level_1..5`.
    fn register_villager_professions(&self, _context: &RegistrationContext, event: &mut mod_api::RegisterVillagerProfessionsEvent<'_>) {
        use mod_api::{Identifier, PoiKey, ProfessionDefinition, ProfessionKey, ProfessionWorkstation, TradeSetKey};
        let id = |s: &str| Identifier::parse(s).expect("id");
        let poi = PoiKey(id("rim:kaiju_dealer"));
        event.professions.register(ProfessionDefinition {
            key: ProfessionKey(id("rim:kaiju_dealer")),
            workstations: vec![ProfessionWorkstation { poi: poi.clone(), block: id("rim:kaiju_specimen_table"), properties: Vec::new() }],
            held_poi: vec![poi.clone()],
            acquirable_poi: vec![poi],
            requested_items: Vec::new(),
            secondary_blocks: Vec::new(),
            work_sound: Some(id("minecraft:entity.villager.work_butcher")),
            trades: (1..=5u8).map(|n| (n, TradeSetKey(id(&format!("rim:kaiju_dealer/level_{n}"))))).collect(),
        });
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut mod_api::PlayerLoggedInEvent<'_>) {
        let Some(p) = host.player(event.player) else { return };
        let e = p.entity();
        if e.tags(&*host).is_some_and(|t| t.contains("rim_manual_given")) {
            return;
        }
        e.add_tag(host, "rim_manual_given");
        e.run_command(host, "give @s rim:field_manual", PermissionLevel::Gamemasters, true);
    }

    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut mod_api::RegisterCommandsEvent<'_>) {
        // `/rim breach status` e `/rim breach trigger [categoria]` (como o `RimCommands`).
        event.commands.extend([
            mod_api::Command::op("rim breach status", 2).executes(|host, _, _| {
                let s = breach::status(host);
                let _ = host.commands().feedback(mod_api::Text::literal(s), false);
                Ok(1)
            }),
            mod_api::Command::op("rim breach trigger [category:integer(1,5)]", 2).executes(|host, _, cmd| {
                let cat = match cmd.argument("category") {
                    Some(mod_api::CommandArgumentValue::Integer(n)) => *n,
                    _ => 0,
                };
                match breach::trigger(host, cat) {
                    Ok(s) => {
                        let _ = host.commands().feedback(mod_api::Text::literal(s), true);
                        Ok(1)
                    }
                    Err(e) => Err(Box::new(mod_api::Text::literal(e))),
                }
            }),
        ]);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut mod_api::ServerTickEvent<'_>) {
        if matches!(event.phase, mod_api::ServerTickPhase::ServerTickStart { .. }) {
            server::tick_poison(host);
            breach::tick(host);
            destruction::tick(host);
            interior::tick(host);
            bossbar::tick(host);
            collide::advance();
        }
    }

    fn entity_tick_post(&self, host: HostSide<'_>, event: &mut mod_api::EntityTickPostEvent<'_>) {
        if event.kind != carcass::PARASITE {
            return;
        }
        if let HostSide::Server(host) = host {
            carcass::parasite_tick(host, event.entity);
        }
    }

    fn build_creative_mode_tab_contents(
        &self,
        _host: HostSide<'_>,
        event: &mut BuildCreativeModeTabContentsEvent<'_>,
    ) {
        let Some(hidden) = *self.hidden.lock().unwrap() else {
            return;
        };
        let _ = event
            .output
            .remove_if(CreativeTabVisibility::Both, &mut |entry| entry.item() == hidden);
    }

    /// `KAIJU_REMEDY`: `removeEffect(KAIJU_BLUE_TOXICITY)` ao terminar de beber (os efeitos e o frasco
    /// vazio vem do componente `consumable` do item).
    fn living_entity_use_item_finish(&self, host: HostSide<'_>, event: &mut mod_api::LivingEntityUseItemFinishEvent<'_>) {
        let HostSide::Server(host) = host else { return };
        let Some(id) = event.entity else { return };
        if event.stack.item().id(&*host) == Some("rim:kaiju_remedy") {
            server::cure(id as u32);
        }
    }

    fn entity_interact(
        &self,
        host: HostSide<'_>,
        event: &mut EntityInteractEvent<'_>,
    ) -> Option<InteractionResult> {
        let name = event.kind.strip_prefix("rim:")?;
        if event.kind == carcass::PARASITE || kaiju_stats(name).is_some() {
            return self.carcass_interact(host, event);
        }
        jaeger_stats(name)?;
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Success);
        };
        if event.hand != Hand::Main {
            return None;
        }
        let player = host.players().acting_player()?;
        let pe = player.entity();
        let jaeger = host.entity(event.entity as u32)?;
        let id = jaeger.id();
        // `mobInteract`: montando (`isAssembling`), nada funciona (nem entrar nem consertar).
        if jserver::is_assembling(&self.jaegers, id) {
            return Some(InteractionResult::Pass);
        }
        // `mobInteract`: agachado e de mao vazia, sem piloto, guarda o Jaeger no nucleo (`recall`).
        if event.stack.is_none_or(|st| st.count() == 0) && pe.is_shift_key_down(&*host).unwrap_or(false) {
            let ridden = self.jaegers.lock().unwrap().get(&id).is_some_and(|st| st.pilot.is_some() || st.health <= 0.0);
            if ridden {
                return Some(InteractionResult::Pass);
            }
            let stats = jaeger_stats(name)?;
            return Some(cores::recall(host, &self.jaegers, jaeger, stats, player));
        }
        // Melhoria ou Implante Precursor na mao (`JaegerUpgradeItem.applyTo`): instala em vez de entrar.
        if let Some(stack) = event.stack {
            let item = stack.item().id(&*host).map(|s| s.to_string());
            if let Some(item) = item.filter(|i| i.starts_with("rim:upgrade_") || i == "rim:precursor_implant") {
                let stats = jaeger_stats(name)?;
                if let upgrades::Applied::Installed(u) = upgrades::apply(host, jaeger, pe, &item, stats.height, stats.width) {
                    if let Some(st) = self.jaegers.lock().unwrap().get_mut(&id) {
                        // Casco novo: a vida acompanha o maximo maior (`setBase(MAX_HEALTH)` mantem a atual).
                        st.ups = u;
                        st.ups_read = true;
                    }
                }
                return Some(InteractionResult::Success);
            }
        }
        // Kit de reparo (+120) ou bloco de ferro (+25) na mao: conserta em vez de entrar.
        let kit = *self.repair.lock().unwrap();
        if let (Some(stack), Some((kit, iron))) = (event.stack, kit) {
            let item = stack.item();
            if item == kit || item == iron {
                let cfg = config::get();
                let stats = jserver::stats_of(&self.jaegers, id).unwrap_or(jaeger_stats(name)?);
                let amount = if item == kit { cfg.repair_kit } else { cfg.repair_iron };
                let done = {
                    let mut jm = self.jaegers.lock().unwrap();
                    let st = jm.entry(id).or_insert_with(|| jserver::JMob::new(stats.health));
                    jserver::repair(st, stats, amount).then(|| st.health)
                };
                if let Some(hp) = done {
                    let id_str = if item == kit { format!("{MOD_ID}:jaeger_repair_kit") } else { "minecraft:iron_block".to_string() };
                    pe.run_command(host, &format!("clear @s[gamemode=!creative] {id_str} 1"), PermissionLevel::Gamemasters, true);
                    if let Some(p) = jaeger.position(&*host) {
                        let at = [p[0], p[1] + stats.height as f64 * 0.4, p[2]];
                        fx::show(host, jaeger, &fx::sparks_cmds(at, 2.0));
                        fx::play(host, jaeger, fx::ev::JAEGER_ASSEMBLE, at, 2.0, 1.0);
                    }
                    let line = format!("title @s actionbar {{\"translate\":\"message.rim.repaired\",\"with\":[\"{}\",\"{}\"]}}", hp.ceil() as i32, stats.health.ceil() as i32);
                    pe.run_command(host, &line, PermissionLevel::Gamemasters, true);
                }
                return Some(InteractionResult::Success);
            }
        }
        {
            let jm = self.jaegers.lock().unwrap();
            if let Some(st) = jm.get(&id) {
                if st.pilot.is_some() || st.health <= 0.0 {
                    return Some(InteractionResult::Success);
                }
            }
        }
        let msg = match pe.start_riding(host, jaeger, true) {
            Ok(()) => {
                // Sem dono (destroco ou Jaeger antigo): quem entra vira o dono.
                if let Some(me) = pe.uuid(host) {
                    cores::set_owner(host, jaeger, me);
                }
                let mut jm = self.jaegers.lock().unwrap();
                let hp = jaeger_stats(name).map_or(100.0, |s| s.health);
                let st = jm.entry(id).or_insert_with(|| jserver::JMob::new(hp));
                st.pilot = Some(pe.id());
                let _ = player.send_payload(host, &mod_api::PayloadId(pilot::CHANNEL.into()), mod_api::PayloadBytes(vec![1]));
                format!("title @s actionbar {{\"text\":\"{}\"}}", jserver::CONTROLS)
            }
            Err(_) => "tellraw @s {\"text\":\"Rim: nao consegui entrar no Jaeger\"}".to_string(),
        };
        pe.run_command(host, &msg, PermissionLevel::Gamemasters, true);
        Some(InteractionResult::Success)
    }

    fn register_gui_layers(&self, _context: &RegistrationContext, event: &mut mod_api::RegisterGuiLayersEvent<'_>) {
        event.layers.register(
            "rim:pilot_hud".into(),
            mod_api::GuiLayerPlacement::AboveAll,
            Box::new(|host, draw| hud::draw(host, draw)),
        );
    }

    fn camera_distance(&self, _host: &dyn mod_api::ClientHost, event: &mut mod_api::CameraDistanceEvent<'_>) {
        event.distance = pilot::camera_distance_for(pilot::is_piloting(), event.distance);
    }

    fn screen_init_post(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::ScreenInitPostEvent<'_>) {
        manual::init(host, event);
    }

    fn screen_render_background(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::ScreenRenderBackgroundEvent<'_>) {
        manual::background(host, event);
    }

    fn compute_fov(&self, _host: &dyn mod_api::ClientHost, event: &mut mod_api::ComputeFovEvent) {
        hud::note_fov(event.degrees);
    }

    fn compute_camera_angles(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::ComputeCameraAnglesEvent) {
        event.yaw = pilot::camera_yaw_for(pilot::is_piloting(), host.camera_type().is_first_person(), event.yaw);
        pilot::note_camera_rot(event.yaw, event.pitch);
    }

    fn camera_position(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::CameraPositionEvent<'_>) {
        if !pilot::is_piloting() {
            return;
        }
        if host.camera_type().is_first_person() {
            // Olho do original fica dentro do torso: avanca para a frente do corpo do Jaeger.
            let yaw = host
                .local_player()
                .and_then(|p| p.entity().vehicle(host))
                .and_then(|v| v.rotation(host))
                .map(|r| r[0] as f64);
            if let Some(yaw) = yaw {
                let p = event.position.coordinates();
                let a = yaw.to_radians();
                let push = pilot::first_person_push();
                event.position.set([Some(p[0] - a.sin() * push), Some(p[1]), Some(p[2] + a.cos() * push)]);
            }
        } else {
            let p = pilot::camera_pos_for(true, false, event.position.coordinates());
            event.position.set([Some(p[0]), Some(p[1]), Some(p[2])]);
            pilot::note_camera_pos(p);
        }
    }

    fn movement_input_update(&self, _host: &dyn mod_api::ClientHost, event: &mut mod_api::MovementInputUpdateEvent<'_>) {
        pilot::on_movement(&mut event.input);
    }

    fn key_mapping_pre(&self, _host: &mut dyn mod_api::ClientHost, event: &mut mod_api::KeyMappingPreEvent) -> Flow {
        if pilot::on_key(&event.mapping, event.pressed) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn client_tick_post(&self, host: &mut dyn mod_api::ClientHost, _event: &mut mod_api::ClientTickPostEvent) {
        pilot::on_tick(host);
        fxc::client_tick(host);
    }

    fn register_particle_providers(&self, _context: &RegistrationContext, event: &mut mod_api::RegisterParticleProvidersEvent<'_>) {
        fxp::providers(event);
    }

    /// O piloto some: dentro do Jaeger o modelo do jogador nao e desenhado (so vale para o seu
    /// proprio personagem, e so enquanto voce pilota).
    fn render_player_pre(&self, _host: &dyn mod_api::ClientHost, event: &mut mod_api::RenderPlayerPreEvent<'_>) -> Flow {
        if pilot::hide_local_model(event.who.local, pilot::is_piloting()) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// Em 1a pessoa nao aparece mao nem braco do jogador: a vista e a do visor.
    fn render_hand(&self, _host: &dyn mod_api::ClientHost, _event: &mut mod_api::RenderHandEvent<'_, '_>) -> Flow {
        if pilot::hide_first_person_hand(pilot::is_piloting()) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn render_arm(&self, _host: &dyn mod_api::ClientHost, _event: &mut mod_api::RenderArmEvent<'_>) -> Flow {
        if pilot::hide_first_person_hand(pilot::is_piloting()) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// Balanco calmo do visor enquanto o Jaeger anda (zero com ele parado ou fora do Jaeger).
    fn render_view_transform(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::RenderViewTransformEvent<'_, '_>) {
        if !pilot::is_piloting() || !host.camera_type().is_first_person() {
            return;
        }
        if let Some((roll, dy)) = hud::sway(event.partial) {
            event.transform.rotate_z(roll);
            event.transform.translate(0.0, dy, 0.0);
        }
        // Tremor dos impactos: soma ao balanco, so existe por alguns ticks depois de um golpe.
        if let Some((roll, dx, dy)) = hud::shake() {
            event.transform.rotate_z(roll);
            event.transform.translate(dx, dy, 0.0);
        }
    }

    fn attack_entity(&self, _host: &mut dyn ServerHost, event: &mut AttackEntityEvent<'_>) -> Flow {
        let Some(name) = event.kind.strip_prefix("rim:") else {
            return Flow::Continue;
        };
        if let Some(js) = jaeger_stats(name) {
            let id = event.entity as u32;
            let mut jm = self.jaegers.lock().unwrap();
            let st = jm.entry(id).or_insert_with(|| jserver::JMob::new(js.health));
            jserver::on_hurt(st, js, 12.0);
            return Flow::Continue;
        }
        if let Some(stats) = kaiju_stats(name) {
            // O evento nao diz quem bateu nem com o que: dano fixo.
            let id = event.entity as u32;
            let dead = self.mobs.lock().unwrap().get(&id).is_some_and(|s| s.is_dead());
            if dead {
                if let Some(e) = _host.entity(id) {
                    carcass::attacked(_host, e);
                }
                return Flow::Cancel;
            }
            let mut mobs = self.mobs.lock().unwrap();
            let st = mobs
                .entry(id)
                .or_insert_with(|| MobState::new(stats.health, id));
            server::on_hurt(st, stats, 12.0);
        }
        Flow::Continue
    }
}

/// Altura do chao em (x, z): procura de cima para baixo o primeiro bloco com piso.
fn ground_y(
    host: &dyn mod_api::Host,
    level: mod_api::LevelRef,
    x: f64,
    z: f64,
    from_y: f64,
) -> Option<f64> {
    // `from_y` ja e o teto da busca (pos.y + degrau + 1): o que fica acima dele nao conta.
    let top = from_y.floor() as i32;
    let bottom = top - 64;
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let mut y = top;
    while y >= bottom {
        if let Some(h) = level.block_floor_height(host, [bx, y, bz]) {
            if h.is_finite() {
                return Some(y as f64 + h);
            }
        }
        y -= 1;
    }
    None
}

// ----------------------------------------------------------------------------------------------
// Desenho
// ----------------------------------------------------------------------------------------------

struct RigRenderer {
    model: Mutex<ModelPart>,
    texture: String,
    glow: String,
    /// Unidades do rig -> blocos: modelScale / detail (como o Java), com o 1/16 do texel vindo
    /// do proprio `model_part`.
    scale: f32,
    jaeger: bool,
}

impl RigRenderer {
    fn new(rig: &'static Rig, folder: &str, name: &str, model_scale: f32, jaeger: bool) -> Self {
        Self {
            model: Mutex::new(rig.bake()),
            texture: format!("{MOD_ID}:entity/{folder}/{name}"),
            glow: format!("{MOD_ID}:entity/{folder}/{name}_glow"),
            scale: model_scale / rig.detail,
            jaeger,
        }
    }
}

impl EntityRenderer for RigRenderer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        let mut model = self
            .model
            .lock()
            .map_err(|_| "modelo travado".to_string())?;
        model.reset_all_poses();

        // O servidor poe o pitch em 1.0 enquanto anda: o passo de marcha so avanca entao.
        let walking = entity.pitch.clamp(0.0, 1.0);
        let swing = (entity.age * if self.jaeger { 0.16 } else { 0.22 }).sin() * walking;
        let leg = 0.55 * swing;
        let arm = 0.35 * swing;
        if let Some(p) = rig::find_mut(&mut model, "left_leg") {
            p.x_rot += leg;
        }
        if let Some(p) = rig::find_mut(&mut model, "right_leg") {
            p.x_rot -= leg;
        }
        if let Some(p) = rig::find_mut(&mut model, "left_arm") {
            p.x_rot -= arm;
        }
        if let Some(p) = rig::find_mut(&mut model, "right_arm") {
            p.x_rot += arm;
        }

        let light = draw.light();
        draw.push();
        // Pose inicial: na posicao da entidade, sem giro. Gira pelo yaw, vira o modelo (+y para
        // baixo, frente em -z) e escala.
        draw.rotate_about([0.0, 1.0, 0.0], -entity.yaw, [0.0; 3]);
        draw.scale([self.scale, -self.scale, -self.scale]);
        draw.translate([0.0, -1.501, 0.0]);
        draw.model_part(&model, &self.texture, 0xFFFFFF);
        // Camada emissiva (olhos, luzes do reator): luz maxima.
        draw.set_light(0x00F0_00F0);
        draw.model_part(&model, &self.glow, 0xFFFFFF);
        draw.set_light(light);
        draw.pop();
        Ok(())
    }
}
