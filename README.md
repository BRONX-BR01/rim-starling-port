<p align="center"><img src="icon.png" width="96" alt="Rim"></p>

<h1 align="center">Rim, ported to Starling v0.9.1</h1>

<p align="center"><b>Jaegers and Kaiju in Starling, running as a native mod.</b><br>
Port by <b><a href="https://github.com/BRONX-BR01">Igor (BRONX-BR01)</a></b> · version <b>1.0 beta</b> · personal use</p>

![Cherno Alpha burning a Kaiju with its Incinerators](fotos/01-incinerator.jpg)

---

## About the mod

Giant monsters rise from the sea and attack your coastline, and each attack is worse than the last. To fight back you build giant robots, the **Jaegers**, climb into the conn-pod and pilot them.

- **Giant scale.** Jaegers and Kaiju are roughly the size they are in the films. They wade through the surf, leave footprints, open craters and can lose limbs. Every body part has its own hitbox.
- **Pilotable Jaegers.** Gipsy Danger, Cherno Alpha, Striker Eureka, Crimson Typhoon, Coyote Tango and Horizon Brave, each with its own weapon and signature moves. Movement is heavy and slow to start and stop, like a real machine.
- **Kaiju.** Eight monsters from Category I to V: Knifehead, Leatherback, Otachi, Raiju, Scunner, Slattern, Karloff and Spineback. Each has its own attacks, combos and defenses. Heavy hits make a Kaiju stagger, and a badly hurt Kaiju becomes enraged.
- **Attacks and alerts.** Kaiju come in from the sea or burrow up inland. An alert warns you before landfall, the sirens go off, and later on Double Events bring stronger Kaiju.
- **Kaiju Blue.** A toxic fluid that spreads across the ground and poisons anyone standing in it. You'll need hazmat gear.
- **Carcasses and the Kaiju interior.** A dead Kaiju stays in the world as a carcass. Go in through the mouth to reach the inside of the body and harvest hide, bone, teeth, Kaiju Blue and sometimes Brain Fragments, which you need for the stronger Jaegers and for upgrades. Watch out for parasites.
- **Bases and progression.** Jaeger Cores that assemble themselves, the Jaeger Bay to repair and recharge, Jaeger wrecks around the world, the Kaiju parts dealer in villages, upgrades, the Kaiju scanner, the field manual and advancements.
- **The Breach.** The rift on the ocean floor is where the Kaiju come from. In this port it works as the event system: alerts, landfall, Kaiju emerging, swimming and retreating.

## Screenshots

| | |
|---|---|
| ![Karloff coming in from the sea](fotos/02-karloff-handshake.jpg) | ![Pilot next to Cherno Alpha](fotos/03-cherno-piloto.jpg) |
| ![Cherno Alpha at sunset](fotos/04-por-do-sol.jpg) | ![A Jaeger at night](fotos/05-noite.jpg) |

## How my port works

The original Rim is a Java mod. Starling v0.9.1 doesn't load Java mods, so I rewrote the mod in **Rust** as a native mod (`.smod`) on top of Starling's mod API. The goal is to stay faithful to the original: the Kaiju AI, the attacks, the giant gait, the effects and the numbers all come from the original mod's classes, translated one by one.

### Installing

1. Download `Rim-1.0.0-beta.smod` from the [smod/](smod/) folder.
2. Put the file in Starling's mods folder.
3. Open the game and tap **Compile**. Starling compiles the mod on the spot, using the SDK at commit `ff93d2095e`, the same one I test against.
4. Create or open a world. You get the field manual the first time you join.

### Controls (touch)

Starling has no virtual buttons of its own for mods, so the Jaeger controls use the game's regular buttons:

| Action | Button |
|---|---|
| Punch / combo | Attack (sword) |
| Main weapon | Use |
| Signature move and Ground Slam | R, Z and X |
| Dodge | Jump (tap) |
| Afterburner (back jets) | Jump (hold) |
| Brace / Parry | **Sneak (hold)** or C |
| Leave the Jaeger | **Double tap sneak** |

The screen shows the Jaeger panel (hull, reactor and speed), the move list, the Drift status, the Kaiju health bar at the top and the **PARRY** alert when a blow can be parried.

### Commands (op)

- `/rim breach status` shows the Breach status and when the next attack is due.
- `/rim breach trigger [category]` starts a Kaiju attack right now (category 1 to 5).

### Configuration

Everything lives in `config/rim.json`, created the first time the game starts. Some useful options:

- `movement.sneak_braces`: sneaking braces the Jaeger (on, for touch play).
- `movement.afterburner_always_lift`: the afterburner always lifts the Jaeger off the ground.
- `hud.kaiju_boss_bars`: Kaiju health bar at the top of the screen.
- `hud.aim_from_camera`: aim from the center of the camera in third person.
- `destruction.level`, `destruction.debris`, `destruction.impact_fires`: how much the giants wreck the world.
- `collision.giants_solid`: Jaegers and Kaiju can't pass through each other.
- `events.enabled`, `events.first_event_delay_days`, `events.min_interval_days`, `events.max_interval_days`: the attack schedule.
- `bodies.kaiju_carcasses`, `bodies.kaiju_interiors`, `bodies.carcass_rot_days`: carcasses and the interior.
- `combat.pace`, `effects.intensity`: combat speed and amount of effects.

### Not ported yet

The physical Breach structure (with its guardian and the charge to seal it), village defense, the damage report and the Kaiju egg are not ported yet. Everything else follows the original.

## Building from source

The source is in this repository (`src/`, `assets/`, `data/`). `Cargo.toml` expects the Starling SDK at `.sunrise/sdk/api`, at commit `ff93d2095e`. Run the tests with `cargo test --offline`. To build the `.smod`:

```
zip -0 -r Rim.smod Cargo.lock Cargo.toml assets data icon.png src sunrise-mod.toml
```

Version 1.0 beta is the new version number of the port (the earlier builds went up to 1.8.5). More technical details (in Portuguese) are in [NOTAS-DO-PORT.md](NOTAS-DO-PORT.md).

## Credits

- **Original mod:** [Rim](https://www.curseforge.com/minecraft/mc-mods/rim) by **ThePoupyBuTers**. The whole idea, the models, textures, sounds and design are theirs. This port is only an adaptation for Starling.
- **Starling v0.9.1 port:** Port by Igor, [github.com/BRONX-BR01](https://github.com/BRONX-BR01).
- Rim is a fan-made mod, not affiliated with the owners of Pacific Rim.

> **Personal use only.** The original mod is "All Rights Reserved". This repository is private and only exists so I can keep my port. Do not redistribute the `.smod` or the code.
