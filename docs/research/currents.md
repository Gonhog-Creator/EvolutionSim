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

The solver takes about 0.2 ms every sixth tick on a 120 by 120 basin. Drift takes about 0.08 ms a tick with 500 animals. See PERF-1 in [the roadmap](../../roadmap.md).

```sh
SEED=42 cargo test --locked --release --lib basin_report -- --ignored --nocapture
```

## Why it matters for life

Hydrothermal plumes move larvae between vents. A study at the Juan de Fuca Ridge found vent snail and clam larvae concentrated in the spreading plume, hundreds of metres above the sea floor. A [review of larval dispersal at vents](https://tos.org/oceanography/assets/docs/25-1_adams.pdf) covers this. Read: search excerpts only. Check the originals before using a number from them.

Questions worth a paired trial: do spores and microbes settle further from their parents, do families near vents mix more, and does swimming against the flow start to pay?

## First ecology trial

Eight generated 120 by 120 oceans, each run for ten simulated minutes with currents off and on. Jointed swimmers and the real energy budget were on in both. The oceans are filled the way the game fills them. Every tick closed the matter ledger. Rows: [results.csv](../../experiments/reef/currents/results.csv).

**No effect on life was large enough to separate from chance.**

| Mean of 8 seeds | Off | On | Difference, 95% interval |
|---|---:|---:|---:|
| Animals alive | 51.5 | 49.8 | -1.8 ± 5.4 |
| Births | 57.8 | 53.0 | -4.8 ± 9.0 |
| Energy eaten from nutrients | 5,609 | 6,265 | +656 ± 678 |
| Animal distance from first sighting | 72.4 | 78.6 | +6.2 ± 13.9 |
| Spore distance from first sighting | 3.75 | 4.28 | +0.5 ± 0.8 |

Distances are in world units, for animals seen for at least 60 seconds and spores for 5. Income from nutrients is the first thing to test again, with more seeds. The water around an average animal moves only 0.22 units per second, which may explain the weak effects.

Two results do not depend on currents:

- **Most animals are not born, they are founded.** With currents off, about 413 animals died per ocean, 391 of them from hunger, against 58 births. Microbes turning into new animals made up the rest. The deepest family reached 2 to 4 generations. A steady head count therefore hides lineages that keep dying out.
- **Nutrients are scarce here, unlike in the test reef.** The tile ceiling rejected 0 to 6% of regeneration with currents off, under 1% on average, and at most 0.06% with them on. The test reef loses about 95%. Conclusions about food in that tank do not carry over to a generated ocean.

```sh
SEED=42 CURRENTS=1 JOINTED=1 ENERGY=1 MINUTES=10 cargo test --locked --release --lib currents_trial -- --ignored --nocapture
```

## Limits

- No wind, waves, tides or salt. Heat is the only thing that moves water.
- Animals and plants do not push the water, and kelp does not slow it.
- The flow carries a body but does not turn or bend it.
- Transport also blurs sharp edges a little, as any first-order scheme does.
- Basins warm slightly, because vents add heat faster than rock removes it. The longest check was 30 minutes.
- The ecology trial is only ten minutes long, too short for selection.
