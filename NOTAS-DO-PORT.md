# Port do Rim para o Starling v0.9.1: estado do projeto (v1.8.5)

Uso pessoal. Nunca publicar nem compartilhar o .smod, porque a licença do Rim não está clara.

## O que é
É o port do mod "Rim" (Pacific Rim: The Breach, jar 1.4.5 do CurseForge) para o Starling v0.9.1, como um `.smod` nativo em Rust (`mod_api`). Todas as entidades estão na escala GIGANTE (3x). Por isso, a referência de fidelidade são as classes `*3xEntity`, `GiantKaiju`, `GiantEffects`, `GiantGait` e `Giant*Model` do original.

## Como compilar
- Pacote: `sunrise-mod.toml` (version 1.7.0), `src/`, `assets/`, `data/` e `icon.png`.
- `Cargo.toml` espera o SDK em `.sunrise/sdk/api/crates/sunrise-mod-api`. O jogo (Starling 0.9.1) compila os mods com o SDK do commit `ff93d2095e` do `sunrise-org/sunrise` (pai do `6efecd2609`, 1/dez/2026). Clone, faça checkout desse commit e ligue como `.sunrise/sdk/api`; rode `cargo fetch` uma vez. Não use o main mais novo (ex.: `074eb1d`): nele `BlockEntityRef::level()` não recebe host, e o mod deixa de compilar no jogo.
- Para testar: `cargo test --offline`. Hoje são 171 testes, todos passando.
- Para empacotar o .smod: `zip -0 -r Rim.smod Cargo.lock Cargo.toml assets data icon.png src sunrise-mod.toml`.

## Arquivos principais (src/)
- `lib.rs`: o registro de tudo. Cobre as entidades (Kaiju, Jaegers e projéteis `plasma_bolt` / `missile` / `kaiju_projectile`), os renderers, os anexos (attachments), o bloco-entidade da Jaeger Bay, o `server_tick`, que roda o veneno, e a interação de reparo direto no Jaeger.
- `server.rs`: a IA e o estado do Kaiju (`MobState`).
  - Relógio do ataque: anda 1/pace por tick.
  - Dano recebido no modo gigante: categoria → durabilidade → armadura.
  - Barra de cambaleio com a firmeza (poise) de cada espécie e `poiseTicks`.
  - Fúria em ciclos (`GiantKaiju.rage`): 600 ticks, depois volta após 900 a 1500 ticks; abaixo de 30% de vida fica enfurecido para sempre.
  - `grab_spec`: agarrões.
  - `attack_damage`: base × config × damageScale × 1,2 com fúria, depois × blow 1,125 × 1,08 com fúria.
- `kstrike.rs`: o `performAttack` de cada espécie, fiel ao original.
  - Ajudantes de golpe: `arcStrike`, `sphereStrike`, `rushAttack`, `shoot`, `groundSmash`.
  - Também: ondas de choque, `roar`, o EMP do Leatherback, o raio sônico da Slattern, os espinhos cravados, e `seize` (Raiju LUNGE, Scunner RAM, Otachi TAIL).
- `jserver.rs`: o Jaeger.
  - Pilotagem, ações, armas e especiais.
  - Defesa: parry (`parryArmed` + janela de 10 ticks ou o aviso do Kaiju), bloqueio de frente ×0,35 e esquiva.
  - Dano recebido: armadura com tenacidade 8; o ácido corta metade da armadura.
  - Mira por raycast a partir do olho do piloto, com `hit_targets` e `exec`.
  - Funções chamadas de fora: `shove` (knock), `stick_quills`, `on_the_blade` e `bay_service`.
- `hits.rs`: alvos pelas caixas do corpo (`gather`) e as formas de acerto: esfera, leque, feixe e raio.
- `giant.rs`: as caixas (PARTS) de cada gigante, a tabela de vida/armadura/escala e os ajudantes de armadura.
- `projectile.rs`: projéteis de verdade, com física, impacto, explosão e o respingo de ácido.
- `bay.rs`: a Jaeger Bay fiel ao original.
  - Estoque de até 4000, carregado com kit (120), placa de casco (60), bloco de ferro (25) ou lingote (3); agachado carrega a pilha inteira.
  - Atende a cada 20 ticks: +6 de energia e até 12 de casco.
  - Estado `active`, sinal de comparador, e ao quebrar devolve o estoque em placas (1 a cada 60).
- Camada gigante (lote 7):
  - `gait.rs`: `GiantGait` inteiro (pés plantados no mundo, fase, postura, mola do corpo), as funções de tempo do `GiantLeg` (`ease`, `knock`, `thud`, `coil`, `drive`, `kick`, `hitStop`) e o `GiantStruck`.
  - `giant_server.rs`: o `footsteps` / `scriptSteps` do `GiantKaiju` com o footwork de cada espécie. O servidor roda a passada (o chão vem do mundo) e manda um retrato no anexo `rim:kaiju_gait` (`sync::GSync`), com a pancada forte, as partes perdidas e as flags (1 = agressivo, 4 = Jaeger perto).
  - `giant_rig.rs`: `GiantLeg` (IK de dois ossos com quatérnios iguais ao JOML) e `GiantRig` (struck, hunting, stopped, stand, standFore, flesh).
  - `giant_models.rs`: os 8 `Giant*Model` (passada, poses dos ataques só do gigante, `stand`, partes perdidas). O Knifehead troca todas as animações de ataque, como no original.
  - `giant_attacks.rs`: os ataques só do gigante (SIGHT, FEINT, GORE, MAUL, FALLEN, RISE, CARRY, POUNCE, LIFT, CALL) e `giant_list`.
  - `client.rs`: restaura a passada do servidor por entidade, divide o tempo do ataque pelo pace (antes a animação corria 1,7x mais rápida) e desce o modelo 1,501 depois da escala, como o original.
- Lote 8 (ataques e membros do gigante):
  - `giant_ai.rs`: `GIANT_ATTACKS` de cada espécie (a GUARD saiu do sorteio e só sobe como defesa reativa, como o `defense()` do Java), `canUseAttack` com as regras de cada espécie, `attackPreference`, os membros (`Limb`, `needs`, `limbTakes` 90, `limbFrom` 0,6, lâmina conta x2) e o estado `GiantMob`.
  - `giant_strike.rs`: os scripts (`performAttack` das `*3xEntity`): SIGHT, POUNCE, MAUL, GORE, FEINT, FALLEN/RISE (desligados no original), o mergulho do Otachi, CARRY, LIFT e CALL, e o `loccent`.
  - `giant_limb.rs`: o membro arrancado (`GiantLimbEntity`), que voa, cai, sangra e some em 6000 ticks.
  - `server.rs`: o sorteio novo (rugido 1x por fúria, pesos com preferência, SIGHT forçado na caça), os membros, o voo do Otachi (`takeOff`, `land`, `flightTravel`, `flightGoal`), o `holdPoint`, o `cutAt`, o `footGone` e as pisadas (`footDown` + `GiantEffects.footfall`: dano e empurrão nos pequenos, tremor).
  - `jserver.rs`: Jaeger carregado (`carrier`, segue o `holdPoint`), queda com dano de 21 blocos para cima (`landFromDrop`) e o corte com lâmina de quem carrega.
- Lote 9 (Jaeger gigante):
  - `jgiant.rs`: `jaeger_build` (passada de cada variante, `walkingAs`, e o `struck`), `JFeet` (`detectFootsteps`, `scriptSteps`, `machinery` com os avisos do boot) e o `GiantGipsy` (o `GiantGipsyModel` inteiro: walkAndStand com o `Carriage` de cada variante, todas as ações, systems/boot/EMP, dying, assembling por estágios com `skipDraw`, finishPose com o `stand` das pernas, ar/aterrissagem, jank e louvers).
  - `jserver.rs`: a passada do servidor no lugar do passo por distância, o `footDown` (pisão em quem é pequeno) e o `onFootfall` com a bota, o `kneesDown` na morte e o anexo `rim:kaiju_gait` também para os Jaegers (flags 1 = no chão, 4 = Kaiju ao alcance; `lost` = altura no ar em décimos).
  - `jclient.rs` / `jaeger.rs`: restaura a passada e passa ao `JModel::animate_with`, que chama os ganchos gigantes.
- Lote 10 (propulsão e efeitos dos Jaegers):
  - Afterburner (`pushAfterburner`): segurar o pulo 6 ticks liga os jatos (`AFTERBURNER_START/STOP` = 11/12 em `pilot.rs`); toque curto continua sendo a esquiva. Combustível 60 + 40 x momentumBoost (sem upgrades no port), 1/tick, recarga depois de 60 ticks parado. Subida, empurrão no ar, som `JAEGER_THRUSTER` e a linha de combustível no HUD.
  - `jfx.rs`: os efeitos contínuos do cliente (jatos das costas, dash, foguete do cotovelo, dano/fumaça/fogo, feridas, toco do braço, EMP, brilho de carga).
  - `cfx.rs`: o `ClientFx` do original como comandos de partícula, com os tamanhos do `Fx.send` (impact, giantBlow, slam, step, giantStep, giantRing, blast, plasma, bolt/arc, boom, beam, flameJet, giantShot, detonation). `effects.intensity` na config = `effectsIntensity`.
  - `jserver.rs`: socos (`impactBurst` + `GiantEffects.blow`), pisão (`heavyBlow` + onda que anda + `impactBurst` 3,2), golpes pesados, Chain Sword, Sting-Blades, broca, Thundercloud, Tesla, `GIANT_SHOT` nas bocas (repetidor, morteiros, arpão, ion), fumaça do lançador, `plasmaBeam`, ion, `lance` no chão, lança-chamas (`FLAME_JET`), pisada da bota e joelhos (`GIANT_STEP`).
  - `projectile.rs` / `fx.rs`: explosões dos raios, morteiros e mísseis pelo `ClientFx`; rastro com faíscas e chama do motor.
  - (1.6.0 usava `/particle`; a 1.6.1 trocou pelo pacote `rim:fx`, abaixo.)
- 1.6.1 (pulo com impulso e efeitos do código-fonte):
  - `fxc.rs`: o `Fx`/`ClientFx` do original. O servidor manda `rim:fx` (o layout do `Fx.Payload`: tipo, posição, tamanho, direção, flags; vários por pacote) aos jogadores a até 320 blocos; o cliente enfileira e desenha no `client_tick_post`, linha por linha do `ClientFx.java` (os 26 `FxKind`), com `density = effects.intensity x (1 / 0,5 / 0,2 pelo ajuste de partículas)`. Acha o chão, a água e a cor do bloco no cliente, como o original.
  - `fxp.rs`: 26 tipos de partícula próprios (`rim:fx_*`, JSON em `assets/rim/particles`) com os sprites vanilla e o comportamento de cada classe vanilla, mais `scale`/`setLifetime`/`setColor`; ignoram o limite de 32 blocos (como o `createParticle`). Torrões de chão e lascas usam `assets/rim/textures/particle/clod_*.png` (cinza, tingido pela cor de mapa do bloco).
  - `cfx.rs` virou o `Fx.send` (marcas `#fx` que `fx::show` manda como pacote). `jfx.rs` manda `THRUST` (jatos das costas com flag 2, dash, Elbow Rocket) e `GIANT_CHARGE` (carga). Kaiju: `GIANT_BLOOD`, `GIANT_STEP` das pisadas, `TELL`, arcos/EMP do Leatherback, feixe do Slattern, ácido e impacto dos projéteis.
  - Pós-combustor: `movement.afterburner_always_lift` (padrão true) faz o jato sempre levantar; false = regra original (só olhando > 30° para cima ou sem direção). No ar o Jaeger conta como fora do chão (pose de pulo com jatos). `fall_dist` + `landing` do original ao tocar o chão (queda/size > max(7, degrau + 2)): onda com dano e empurrão (menos Jaegers), Kaiju cambaleando, `GIANT_IMPACT` + `BLAST`, sons, tremor, aviso IMPACT e a frente da onda andando.
- 1.6.2 (jatos presos, cratera e colisão):
  - `nozzle.rs`: o ponto do original `modelPoint(+-3, -29, 11)` levado ao rig detalhado (detail 2), no espaço do `torso`, encostado na face de trás dos cubos do tronco (+0,5 texel). O `JaegerRenderer` mede os dois bocais em cada quadro (pose real do tronco) e guarda em `fxc::set_nozzles`. `jfx.rs` manda os jatos das costas (pós-combustor e dash) como `#jet` (canal `rim:jet`: id, bocal 0/1, ponto do original, tamanho, direção, steady); o cliente põe o `THRUST` em posição atual do Jaeger + bocal e gira o jato junto com o tronco. Sem medida recente usa o ponto do original. O Elbow Rocket continua no `modelPoint` do original.
  - `destruction.rs`: o `DestructionManager` (destroySphere com a regra do `GiantBody`: esfera inteira sem terreno + terreno até min(r x 0,45, 4,5); canDestroy com as tags `kaiju_immune`/`shatterable`/`trampleable`/`kaiju_terrain` e dureza por força; fila por tick com `maxBlocksDestroyedPerTick` e gigante gastando 1/4; COLLAPSE com 30+ blocos; scorchGround; flingDebris/spawnDebris). O `DebrisEntity` é um bloco em queda sem item que a fila acompanha: fere quem acerta (`rim:debris`, menos rim:*) e se desfaz antes de pousar. Config `destruction.*` (level 2, respect_mob_griefing, max_blocks_per_tick 48, block_drop_chance 0,08, debris, destroy_containers). Containers: identificados pelo nome do bloco (o SDK não diz se o bloco-entidade é `Container`). A `landing` do Jaeger agora chama destroySphere(min(9, 2,5 + 3,5k) x 3, HEAVY), scorchGround (k >= 0,5) e flingDebris.
  - `collide.rs`: registro de corpos por tick. Do original: `Jaeger3xEntity.keepOut` (o Jaeger não entra nas `solidBoxes` do Kaiju gigante; partes sólidas de `Spec.body(PARTS, ...)`) e `separateFromJaegers` (Jaeger dentro da caixa do Kaiju inflada 0,2 sai 0,12/tick, Kaiju recua 0,04). Extra pedido pelo Igor, `collision.giants_solid` (padrão true): Jaeger x Jaeger e Kaiju x Kaiju fazem keepOut com a caixa do outro e se afastam se sobrepostos. No original esses pares se atravessam (Jaeger pilotado não é empurrado; Kaiju `isPushable` false).
- 1.6.3 (montagem e destruição nos ataques):
  - Montagem: `jserver::is_assembling` (sem estado, não nascido ou ação `ASSEMBLE`) faz o `entity_interact` devolver PASS para tudo, como o `mobInteract`/`canAddPassenger` do original. `tick_assembly` = `tickAssembly`: `JAEGER_ASSEMBLE` a cada 6 ticks (2,5, tom 0,7 a 1,1), faíscas/crit/fumaça subindo com a altura montada, e no fim `JAEGER_POWER_UP` (5, 0,8), nuvem e tremor. O original não tem .ogg próprios de montagem: `jaeger.assemble` = bigorna/corrente/pistão vanilla em tom baixo; `jaeger.power_up` = beacon/conduit.
  - Destruição (do `JaegerAbilities`/`GiantAbilities`/projéteis): soco (2,4 ou 2,8 x size, força 3, + escombros se bateu no chão), pisão (`heavyBlow` 4,4 x 0,85, onda `shatter` r 24, cratera 4,2 x size, chão queimado 15), `heavyBlow` dos especiais com o raio do original (Elbow Rocket 4,2, cruz da Sting-Blades 4,4, Tesla 3,8, broca final 4,0), broca (3, a cada golpe), Chain Sword (4 x size + 5 esferas de 2,8 x size), Thundercloud (min(r x 0,75, 10), força 2), Plasmacaster (3,2 x size x raiz(1,8) + 9 escombros), Ion (4 x raiz(3) + 10), Incinerator (`Ev::Scorch`: chão queimado, fogo e esfera macia a 8/14/20 x size), morteiro/raio/míssil (`explode` do original, com `scatterFire`), pisada da bota (1,7 x size, força 1) e a onda da aterrissagem com `shatter`. `destruction::scatter_fire` e `destruction::shockwave` novos; config `destruction.impact_fires`.
- `weapons.rs`, `fx.rs`, `config.rs`, `stats.rs`, `attacks.rs` (tabelas de ataques comuns), `species/*.rs` e `client.rs` / `jclient.rs` / `rig*.rs` / `anim.rs`: modelos e animações. Por enquanto são os modelos NORMAIS escalados.

## Pedido do Igor
Quer o mod 100% IDÊNTICO ao original, sem simplificações. As 6 correções pedidas foram:
1. Animações próprias de cada Kaiju.
2. Jaeger Bay com estoque.
3. Projéteis de verdade.
4. Mira por raycast.
5. Agarrões fiéis.
6. Vida e dano fiéis.

## Status
- FEITO: 2, 3, 4 e 6.
- PARCIAL: 5. Raiju, Scunner e a garra do rabo do Otachi estão fiéis. Os agarrões inventados (investida do Leatherback, estocada do Knifehead) foram removidos.
- FEITO no lote 7: a camada de animação gigante (`GiantGait`, `GiantLeg`, `GiantRig`, `Giant*Model`) dos 8 Kaiju.
- FEITO no lote 8:
  - `GIANT_ATTACKS` no lugar da GUARD no sorteio, com todos os scripts: POUNCE (Leatherback), MAUL, GORE, FEINT, FALLEN/RISE (Knifehead), CARRY e mergulho vertical (Otachi), LIFT, CALL e STOMP (Slattern), e o SIGHT de todos.
  - Perda de membros (limbs/needs) com o membro voando, e o Leatherback sem pisar com a mão perdida.
  - Otachi voa (decola abaixo de 55%, pousa depois de 640 ticks ou tonto), circula o alvo, mergulha e leva o Jaeger para o alto; solta a 75 blocos.
  - Jaeger carregado/erguido: soco luta para soltar, a lâmina corta (ferida 20%/15% ou golpe final abaixo de 20%), queda de 21+ blocos dá dano no casco.
  - Pisadas com peso: dano e empurrão nos pequenos, tremor nos pilotos.
- DIFERENÇAS QUE FICARAM (o port não tem o sistema):
  - (resolvido na 1.7.0) destruição dos Kaiju e água/nado/recuo.
  - O Otachi não pousa por estar na água e `fallenBack` fica falso.
  - A onda do Jaeger que cai do alto (`bodyFall`) é aplicada de uma vez, não anel a anel.
  - O CALL conta todos os jogadores online (o original ignora espectadores).
  - O braço do Jaeger arrancado ainda não é desenhado no chão.
- FEITO no lote 9: a passada gigante dos Jaegers e o `GiantGipsyModel` para todas as variantes; o corte de quem carrega agora vale para as 4 lâminas (`BLADES`: Chain Sword, Sting-Blades, Thundercloud, Elbow Rocket).
  - Ficou de fora do lote 9 e entrou no lote 10: o brilho de carga e os jatos (`isBurning`).
- FEITO no lote 10: afterburner (jatos nas costas) e os efeitos de golpes, tiros, mísseis e explosões pelo `ClientFx` do original.
- FEITO na 1.6.1: pulo com impulso que sai do chão + aterrissagem, e o `ClientFx` desenhado no cliente com tamanho, cor e vida de cada partícula.
- FEITO na 1.6.2: jatos presos aos bocais do tronco desenhado, `DestructionManager` na aterrissagem e colisão entre gigantes. As pisadas, `rake`, `tailSweep` e `breakThrough` ainda não chamam o `destruction.rs` (próximo passo natural).
- FEITO na 1.7.0 (os 8 Kaiju):
  - `gterrain.rs` = o chão do `GiantEffects`: pegada `CLAWS` em cada passo (`stamp`/`mark`/`scuff`), `rake` nas garradas, `skid` na freada do Knifehead, `tailSweep` nas caudas (Karloff, Slattern, Knifehead), parte de chão do `roar`, `breakThrough` e as rachaduras (`cracks`/`waveFront`) que correm nas ondas de `groundSmash`/`bodyFall`.
  - `destruction.rs`: `shatter` (urro quebra vidro/gelo) e `destroyBoxNow`. `plowForward` substituiu o antigo `phys::plow` (que quebrava tudo, até bedrock).
  - `kstrike.rs`: todos os `destroySphere` do `performAttack` de cada espécie, cratera e chão chamuscado do `groundSmash`, `shatter` nas ondas. Duplicata do `bodyFall` do SMASH do Leatherback removida (ficava em kstrike e giant_strike). `footDown` usa `category.level` (1 a 5), como o Java.
  - Projéteis dos Kaiju: ácido corrói (2,6, força 2, com terreno), espinho 1,2.
  - `breach.rs` = `BreachManager` sem a estrutura: eventos periódicos (config `events.*`), alerta com título/rumo/distância, alarme e sirene (pulso a cada 20 s), Kaiju no mar a 70-160 blocos (ou rompendo o chão), duplo/triplo, tempestade em cat. III+, "All clear"/próximo evento, aviso na barra de ação no lugar do HUD do original. Salvo como anexo de nível `rim:breach`. Comandos `/rim breach status` e `/rim breach trigger [1-5]`.
  - `server.rs`: `Sea` (casa, destino, surgir 70 ticks invulnerável e urro, recuo depois de `kaiju_retreat_seconds` sem jogador a 128, `roam` até a costa), nado (`GiantWater.depth` > metade da altura: flutua a 74%, velocidade `swimFaster`), vadear 70%, espuma.
  - Fora: estrutura da Fenda, guarnição, carga que sela, guardião, defesa das vilas, relatório de estragos.
- FEITO na 1.8.0 (carcaça e interior do Kaiju morto):
  - `carcass.rs` = `KaijuCarcassEntity` + `KaijuRemains` + parte do `KaijuParasiteEntity`. A carcaça é o próprio Kaiju morto parado no fim da pose de morte (no original vira outra entidade); dados no anexo de entidade `rim:carcass` (volta morto ao reabrir o mundo). `deathMouth`/`deathRestBounds` de cada espécie, raio da boca, puxão de 40 ticks para dentro, aura tóxica, poças a cada 400 ticks e fonte de Kaiju Blue a cada 1200, parasitas caindo (15 ticks, jogador a 64), interior preparado com jogador a 64 + comprimento/2, desaba quando saqueado e vazio (40 ticks) ou podre (`carcass_rot_days`), ossada (`KaijuRemains`: espinha, costelas, crânio, carne, tendão, poças). Sem interior: espada/machado/picareta/pá/enxada colhem e frasco de vidro tira Kaiju Blue.
  - `interior_gen.rs` = `InteriorGenerator` + `InteriorPlan` (Java `Random` igual, mesmo plano pela semente). `interior.rs` = `InteriorManager` + `InteriorCell`: dimensão `rim:kaiju_interior` (gerador vazio `rim:void`), célula a cada 512 blocos em x, plano numa thread e 6000 blocos por tick, baús com `rim:chests/kaiju_gut_N`, ar tóxico (capacete hazmat protege, pulmão limpa), válvulas, coração, raios do cérebro, tremor, gás, respiros com jato, nervos levando o sinal, troféu da espécie ao tirar o cérebro, saqueado com 80%, saída pelo bloco `kaiju_exit`. Salvo no anexo de nível `rim:interiors`.
  - Parasita: `data/rim/sunrise/entity_type/kaiju_parasite.json` (molde zumbi do SDK, que não tem aranha; 8 de vida, 3 de dano, 0,26, sem queimar no sol), desenhado com o rig do original (`parasite_rig.rs`), some depois de 3600 ticks, frasco de amônia vira `bottled_skin_parasite`.
  - Kaiju Blue: fluido `data/rim/sunrise/fluid/kaiju_blue.json`; poça e fluido dão toxicidade subindo de nível.
  - Não portado: ovo guardião, filhote e as abas das válvulas (o sinal do nervo termina em raios do cérebro); desgaste da ferramenta na colheita sem interior.
- FEITO na 1.8.1 (teste do Igor no Starling 0.9.1):
  - Interior vazio: no Starling só a dimensão "em uso" aceita `set_block`, e o tick do mod roda com o Overworld em uso, então a 1.8.0 não gravava nenhum bloco no interior. Agora tudo passa por `interior::write` (`LevelRef::edit_blocks`, que grava em dimensão estacionada), a montagem espera o chunk carregar, `intact()` confere o corpo ao entrar e a cada 2 s (sem blocos: tira o jogador e monta de novo) e quem cai no interior sem célula volta para fora. O original só tem a dimensão `rim:kaiju_interior` (vazia de propósito); não existe dimensão da Fenda/Anteverse no jar.
  - `bossbar.rs`: barra de vida do Kaiju (`bossEvent`): "Nome — Categoria N" na cor da categoria, cor da barra da categoria, 10 entalhes, escurece a tela, névoa em IV/V, para jogadores a 256 blocos; zera na morte e some na carcaça. Barras `/bossbar` com id `rim:kaiju_<id>` (o SDK não tem barra de mob); as que sobram de outra sessão são apagadas. Config `hud.kaiju_boss_bars`.
- FEITO na 1.8.2:
  - Mira em 3a pessoa: o cliente grava a câmera final (`camera_position` + `compute_camera_angles`) e manda no pacote `rim:pilot` (`FLAG_CAMERA`, 5 x f32, a cada 2 ticks em 3a pessoa); `jserver::aim_point` usa esse raio (centro da tela) em vez dos olhos do piloto. No original o raio sai dos olhos e a câmera de ombro gira para dentro (`turnIn`), cruzando a ~60 blocos. A retícula agora aparece também em 3a pessoa (`hud.crosshair`).
  - Defesa: já estava portada (`BRACE` segurado, 35% de dano de frente, parry com janela de 10 ticks/aviso, faíscas/flash/`jaeger.parry`, pose de guarda do `GiantGipsyModel`, contra-ataque 70 ticks, lâminas cortam quem carrega). O original não tem escudo do Cherno nem defesa própria por modelo. Novo (pedido do Igor, para o celular): `movement.sneak_braces` (padrão true): agachar segurado = defesa; dois toques rápidos (< 8 ticks) deixam o agachar passar e saem do Jaeger.
- FEITO na 1.8.3:
  - Mira: em 3a pessoa volta o raio dos olhos do original, com a marca de mira (`hud.rs::aim_mark`) projetada onde o raio bate (segue o alvo travado e o terreno). A mira pela câmera da 1.8.2 ficou como opção `hud.aim_from_camera` (padrão false). Alerta de parry: colchetes laranja fechando sobre o tempo do golpe, "PARRY [tecla da defesa]" (vermelho nos 3 últimos ticks, ciano defendendo), "BEHIND YOU!" quando o golpe vem por trás, "PARRIED!"/"COUNTER" depois.
  - Desembarque (`dismount.rs`): `getDismountLocationForPassenger` do original (8 direções a 1,2/3/6/10 blocos do casco, descendo até 32 abaixo, chão seco antes de água, senão a superfície à frente). O Starling não deixa trocar o ponto do vanilla, então o servidor teleporta o piloto para lá assim que ele sai (também quando o Jaeger cai morto). /tp para longe não é desfeito.
  - Itens (`items.rs`, `upgrades.rs` e os JSON dos itens): Scanner LOCCENT (Kaiju a 512 com categoria/distância/rumo/integridade, alerta em curso, próximo evento, ameaça, Fenda depois de derivar, raro mais perto dentro do corpo; agachado = farol de destroço, que não existe no port), Drift Rig (gasta Fragmento de Cérebro, durabilidade 16, efeitos, sons, revela a Fenda, puxa a próxima invasão: `events.drift_draws_attack`), Fertilizante (farinha de osso 2x em 7x3x7), melhorias + Implante Precursor (clique no Jaeger; salvas como tags `rim_up_<sistema>_<n>` na entidade; casco/blindagem/velocidade/energia/tanque/recarga/soco/armas como no original), tônicos que se bebem (efeitos do original + frasco vazio; o Remédio tira a toxicidade), hazmat com os valores do original (25% de proteção por peça contra a toxicidade), Manual de Campo como livro de 15 páginas, descrições (lore) e brilho de todos os itens, núcleos com a ficha do Jaeger.
  - Não funcionam por faltar a estrutura no port: Carga da Fenda (responde "sem fenda por perto") e o farol de destroços. O Ovo de Kaiju (ovo + filhote) não foi portado.
- FEITO na 1.8.4 (a 1.8.3 não abria: "block entity type rim:jaeger_bay: rim:jaeger_bay is not a block"): o Starling só aceita num item de mod componentes que algum item vanilla tenha; `written_book_content` do Manual não é, e uma recusa derruba todo o conteúdo do mod (blocos inclusive), daí o erro do jaeger_bay. O Manual voltou a ser item comum e mostra uma página por uso no chat (agachado volta). Teste `itens_so_usam_componentes_de_item_vanilla` barra isso.
- FALTA: estrutura da Fenda (para a Carga), destroços de Jaeger, ovo/filhote de Kaiju, conquistas, feridas que pingam e o `clearTheEye` do Knifehead.

## Próximo passo sugerido
1. Feridas que pingam e o `clearTheEye` do Knifehead.

Para continuar, é preciso o jar original descompilado (CFR), para ler o Java.
- FEITO na 1.8.5 (progressão Survival, lida do original): manual.rs = tela do Manual de Campo (textura vanilla de livro, 15 páginas `manual.rim.page.N`, setas e Concluído), dado uma vez no 1º login (tag `rim_manual_given`), receita original (livro + redstone). cores.rs = JaegerCoreItem: núcleo implanta o Jaeger (checa espaço, montagem, conquista deploy_jaeger); agachar com a mão vazia num Jaeger sem piloto o recolhe como núcleo com `custom_data.JaegerData` (casco, upgrades, dono); morte deixa o núcleo (15% casco) + chapas. Dono em tag `rim_owner_<uuid>`, casco em `rim_hp_<n>`. wreck.rs = JaegerWreckStructure/Piece (structure_set spacing 88/sep 44/salt 52866317, biomas do original): cratera, sulco, entulho, destroços, baú `chests/jaeger_wreck`, Mark-1 desligado com 12-32% do casco em pose de destroço (flag 512 no JSync). Scanner agachado acha o farol (24 células, 384 blocos). Negociante de Kaiju (register_villager_professions, POI na mesa de espécimes, trade_set/villager_trade do original). Conquistas copiadas; first_kill/category_*/on_foot via advance.rs (crédito: piloto do último Jaeger que acertou, senão jogador a pé mais perto, 32 blocos, pois o evento não diz o atacante). Não existe no original: minérios no overworld (precursor só dentro de Kaiju), Jaeger Bay como montadora (só conserta/recarrega), shatterdome natural (sem structure_set), conquistas seal_breach/village_hero (sistemas não portados).
