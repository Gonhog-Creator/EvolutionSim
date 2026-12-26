# Heat-driven currents

Written 25 December 2026 for FLOW-1. Code: [currents.rs](../../src/currents.rs). Off by default. Tick "Heat-driven currents" on the New ocean screen to use it. Saves keep the moving water.

**Hot vents now drive real circulation.** Warm water rises, cooler water flows in below, and the return flow sinks elsewhere in the basin. In a vent chamber of seed 42, water climbs beside two lava walls and sinks between them. Nobody placed that pattern.

## How it works

| Part | Rule |
|---|---|
| Motion | Two-dimensional incompressible flow on tile faces, solved every 6 ticks. What leaves one tile enters the next. |
| Drive | Buoyancy from the temperature difference along a level (Boussinesq approximation), with the thermal expansion of water already used in [world.rs](../../src/world.rs). |
| Drag | The existing 0.5 per second damping. It stands for friction with the walls in front and behind. |
| Boundaries | Rock, magma, air and the edge of the world are closed. |
| Carried by water | Heat, oxygen, carbon dioxide, sulfide, methane and nutrients. |
| Drifting | Animals, microbes, colonies as one raft, spores, corpses and loose food. Rooted plants and their buds stay. |

Two choices matter, and neither was tuned to a wanted speed.

- **One scale.** A size 1 swimmer is 14.4 world units long and stands for 4 cm, so a 20-unit tile is 5.6 cm. The old water code calls a tile one metre. With that size, the fastest vents moved under 1 unit per second.
- **No double mixing.** Heat used to diffuse 50 times faster than nutrients to stand in for missing currents. In flowing worlds it uses the nutrient rate.

## Measured

Ten samples over 30 simulated minutes, water and heat only, no life.

| Seed | 99th percentile speed | Fastest water | Mean temperature with / without |
|---|---:|---:|---:|
| 42 | 0.9 to 1.0 | 1.9 to 2.5 | 19.6 / 19.3 °C |
| 7 | 1.8 to 2.2 | 3.4 to 5.8 | 21.3 / 20.6 °C |
| 1001 | 1.3 to 1.4 | 2.7 to 2.9 | 19.6 / 19.0 °C |

Speeds are world units per second at the end of each three-minute interval. The cheapest stroke found for a size 1 jointed swimmer covers nearly one body length per second, about 14 units ([locomotion](locomotion.md)). Most random founders are far slower, so a plume can carry a weak swimmer and a strong one can leave it. Most water away from vents barely moves.

The rule adds about 0.2 ms per tick to a 0.1 ms water step on a 120 by 120 basin. At 10× speed that is about 12% of one core.

```sh
SEED=42 cargo test --locked --release --lib basin_report -- --ignored --nocapture
```

## Why it matters for life

Hydrothermal plumes move larvae between vents. A study at the Juan de Fuca Ridge found vent snail and clam larvae concentrated in the spreading plume, hundreds of metres above the sea floor. A [review of larval dispersal at vents](https://tos.org/oceanography/assets/docs/25-1_adams.pdf) covers this. Read: search excerpts only. Check the originals before using a number from them.

Questions worth a paired trial: do spores and microbes settle further from their parents, do families near vents mix more, and does swimming against the flow start to pay?

## Limits

- No wind, waves, tides or salt. Heat is the only thing that moves water.
- Animals and plants do not push the water, and kelp does not slow it.
- The flow carries a body but does not turn or bend it.
- Transport also blurs sharp edges a little, as any first-order scheme does.
- Basins warm slightly, because vents add heat faster than rock removes it. The longest check was 30 minutes.
- No ecology trial has been run yet.
