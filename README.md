<p align="center"><img src="icon.png" width="96" alt="Rim"></p>

<h1 align="center">Rim, port para o Starling v0.9.1</h1>

<p align="center"><b>Jaegers e Kaiju no Starling, rodando como mod nativo.</b><br>
Port feito por <b>Igor</b> · versão <b>1.8.5</b> · uso pessoal</p>

![Cherno Alpha usando os Incineradores contra um Kaiju](fotos/01-incinerator.jpg)

---

## Sobre o mod

Monstros gigantes saem do mar e atacam a sua costa, e cada ataque é pior que o anterior. Para enfrentá-los você monta robôs gigantes, os **Jaegers**, entra no conn-pod e pilota.

- **Escala gigante.** Jaegers e Kaiju têm mais ou menos o tamanho dos filmes. Eles atravessam a arrebentação, deixam pegadas, abrem crateras e podem perder membros. Cada parte do corpo tem a sua própria caixa de acerto.
- **Jaegers pilotáveis.** Gipsy Danger, Cherno Alpha, Striker Eureka, Crimson Typhoon, Coyote Tango e Horizon Brave, cada um com a sua arma e os seus golpes especiais. O movimento é pesado e demora para arrancar e parar, como uma máquina de verdade.
- **Kaiju.** Oito monstros, de Categoria I a V: Knifehead, Leatherback, Otachi, Raiju, Scunner, Slattern, Karloff e Spineback. Cada um tem os seus ataques, combos e defesas. Golpes fortes fazem o Kaiju cambalear, e um Kaiju muito ferido entra em fúria.
- **Ataques e alertas.** Os Kaiju chegam pelo mar ou cavam a terra por dentro do continente. Um alerta avisa antes do desembarque, as sirenes tocam e, mais tarde, vêm os eventos duplos com Kaiju mais fortes.
- **Kaiju Blue.** Um fluido tóxico que se espalha pelo chão e envenena quem pisa nele. Você vai precisar de roupa hazmat.
- **Carcaças e o interior do Kaiju.** O Kaiju morto fica no mundo como carcaça. Entre pela boca para chegar ao interior do corpo e colha couro, ossos, dentes, Kaiju Blue e, às vezes, fragmentos de cérebro, que servem para os Jaegers mais fortes e para os upgrades. Cuidado com os parasitas.
- **Bases e progressão.** Núcleos de Jaeger que se montam sozinhos, Jaeger Bay para reparar e recarregar, destroços de Jaeger pelo mundo, o vendedor de partes de Kaiju na vila, upgrades, scanner de Kaiju, manual de campo e conquistas.
- **A Fenda (Breach).** A fenda no fundo do oceano é de onde os Kaiju vêm. No port ela funciona como sistema de eventos: alertas, desembarque, Kaiju emergindo, nadando e recuando.

## Fotos

| | |
|---|---|
| ![Karloff vindo pelo mar](fotos/02-karloff-handshake.jpg) | ![Piloto ao lado do Cherno Alpha](fotos/03-cherno-piloto.jpg) |
| ![Cherno Alpha no pôr do sol](fotos/04-por-do-sol.jpg) | ![Jaeger à noite](fotos/05-noite.jpg) |

## Como o meu port funciona

O Rim original é um mod Java. O Starling v0.9.1 não carrega mods Java, então eu reescrevi o mod em **Rust** como um mod nativo (`.smod`), em cima da API de mods do Starling. A meta é ser fiel ao original: a IA dos Kaiju, os golpes, a passada gigante, os efeitos e os números vêm das classes do mod original, traduzidas uma por uma.

### Instalar

1. Baixe [`smod/Rim-1.8.5.smod`](smod/Rim-1.8.5.smod).
2. Coloque o arquivo na pasta de mods do Starling.
3. Abra o jogo e toque em **Compile**. O Starling compila o mod na hora; ele usa o SDK do commit `ff93d2095e`, que é o mesmo que eu uso para testar.
4. Crie ou abra um mundo. Na primeira entrada você recebe o manual de campo.

### Controles (toque)

O Starling não tem botões virtuais próprios para mods, então os comandos do Jaeger usam os botões normais do jogo:

| Ação | Botão |
|---|---|
| Soco / combo | Atacar (espada) |
| Arma principal | Usar |
| Golpe especial e Ground Slam | R, Z e X |
| Esquiva | Pular (toque) |
| Afterburner (jatos das costas) | Pular (segurar) |
| Defesa / Parry | **Agachar (segurar)** ou C |
| Sair do Jaeger | **Dois toques em agachar** |

Na tela aparece o painel do Jaeger (casco, reator e velocidade), a lista de golpes, o estado do Drift, a barra de vida do Kaiju no topo e o aviso **PARRY** quando dá para aparar o golpe.

### Comandos (op)

- `/rim breach status` mostra o estado da Fenda e quando vem o próximo ataque.
- `/rim breach trigger [categoria]` chama um ataque de Kaiju agora (categoria de 1 a 5).

### Configuração

Tudo fica em `config/rim.json`, criado na primeira vez que o jogo abre. Algumas opções úteis:

- `movement.sneak_braces`: agachar vira defesa (ligado para jogar no toque).
- `movement.afterburner_always_lift`: o afterburner sempre tira o Jaeger do chão.
- `hud.kaiju_boss_bars`: barra de vida do Kaiju no topo.
- `hud.aim_from_camera`: mira pelo centro da câmera em terceira pessoa.
- `destruction.level`, `destruction.debris`, `destruction.impact_fires`: quanto os gigantes destroem o mundo.
- `collision.giants_solid`: Jaegers e Kaiju não atravessam uns aos outros.
- `events.enabled`, `events.first_event_delay_days`, `events.min_interval_days`, `events.max_interval_days`: o calendário dos ataques.
- `bodies.kaiju_carcasses`, `bodies.kaiju_interiors`, `bodies.carcass_rot_days`: carcaças e interior.
- `combat.pace`, `effects.intensity`: velocidade do combate e quantidade de efeitos.

### O que ainda não está no port

A estrutura física da Fenda (com guardião e a carga para selar), a defesa das vilas, o relatório de dano e o ovo de Kaiju ainda não foram portados. O resto segue o original.

## Para compilar o código

O código está neste repositório (`src/`, `assets/`, `data/`). O `Cargo.toml` espera o SDK do Starling em `.sunrise/sdk/api` no commit `ff93d2095e`. Os testes rodam com `cargo test --offline`. Para gerar o `.smod`:

```
zip -0 -r Rim.smod Cargo.lock Cargo.toml assets data icon.png src sunrise-mod.toml
```

Mais detalhes técnicos estão em [NOTAS-DO-PORT.md](NOTAS-DO-PORT.md).

## Créditos

- **Mod original:** [Rim](https://www.curseforge.com/minecraft/mc-mods/rim), por **ThePoupyBuTers**. Toda a ideia, os modelos, as texturas, os sons e o design são dele. Este port é só uma adaptação para o Starling.
- **Port para o Starling v0.9.1:** Igor.
- Rim é um mod feito por fã, sem ligação com os donos de Pacific Rim.

> **Uso pessoal.** O mod original é "All Rights Reserved". Este repositório é privado e serve só para eu guardar o meu port. Não redistribua o `.smod` nem o código.
