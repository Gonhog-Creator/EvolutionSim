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

The solver takes about 0.2 ms every sixth tick on a 120 by 120 basin. Drift takes about 0.04 ms a tick with 500 animals. See PERF-1 in [the roadmap](../../roadmap.md).

```sh
SEED=42 cargo test --locked --release --lib basin_report -- --ignored --nocapture
```

## Tides

Added 26 December 2026 for FLOW-2. Tick "Tides" under "Heat-driven currents" on the New ocean screen. Off by default.

**Without a tide, most water never moves.** Vents stir only their own chambers. The median tile stood still in all three basins measured.

- **Upper and deep water slide past each other, then turn around.** This is the shape of an internal tide. A basin with closed sides cannot have the ordinary kind: a push that is equal at every depth only raises the pressure at the far shore.
- **Rock steers it.** The path through the caves is solved once and reused until rock changes. Each step then scales it up and down.
- **Two tides a day**, so 60 seconds each. The pattern is part of the save.
- **Strength.** The fastest 1% of the water peaks at 3 cm/s, which is 10.7 world units per second. On [three reef flats in the Nansha Islands](https://www.frontiersin.org/articles/10.3389/fmars.2024.1375301/full) the mean tidal flow half a metre above the bed was 5 to 7 cm/s and the fastest 16 cm/s (Li, Wang and Gao 2024). Read: methods in full, speeds from an automatic summary of the page. So the tide here is a gentle one.

Speeds at peak tide after ten minutes, in world units per second:

| Seed | Median water, without / with | Fastest 1%, without / with |
|---|---:|---:|
| 42 | 0.00 / 1.9 | 0.9 / 11.1 |
| 7 | 0.00 / 2.0 | 1.8 / 11.1 |
| 314 | 0.00 / 2.1 | 1.6 / 10.9 |

**Plants lean with the water.** Drag grows with the square of the speed across the stem. A fully flexible plant leans at most 63 degrees, and half of that at 4 units per second, about 1 cm/s. That last number is an assumption, since no measurement was found for plants this small. At peak tide in seed 42, kelp in open water leans up to 27 degrees and glowferns up to 31. Food on the plants moves with them.

**Cost.** Measured on one 120 by 120 basin: 0.30 ms per solve with the tide and 0.28 without, every sixth tick. Finding the path takes about 25 ms and is repeated when rock changes, so painting rock in such an ocean can stutter. With 500 jointed animals a whole tick takes about 1.24 ms with currents, with or without the tide.

Plants also lean in oceans that have currents but no tide, so those play out differently from before. Oceans without currents do not change.

### What a tide does to life

**Animals eat half as much again from the water, and have more young.** Eight generated oceans ran ten simulated minutes with currents, with and without the tide. Jointed swimmers and the real energy budget were on. Every tick closed the matter ledger. Rows: [tides.csv](../../experiments/reef/currents/tides.csv).

| Mean of 8 seeds | No tide | Tide | Difference, 95% interval | Seeds that rose |
|---|---:|---:|---:|---:|
| Energy eaten from nutrients | 6,276 | 9,522 | +3,245 ± 1,740 | 8 |
| Births | 82.8 | 120.8 | +38.0 ± 28.8 | 8 |
| Deepest family, generations | 4.9 | 7.6 | +2.8 ± 2.3 | 8 |
| Animals alive | 74.6 | 99.4 | +24.8 ± 21.9 | 7 |
| Families alive | 45.4 | 38.6 | -6.8 ± 8.0 | 1 |
| Spore distance from first sighting | 4.1 | 7.2 | +3.1 ± 1.4 | 8 |
| Animal distance from first sighting | 113.6 | 121.9 | +8.3 ± 15.1 | 5 |

- **Likely reason.** An animal in still water empties the tile around it. Moving water brings the next meal, and carries the animal to it. The supply of nutrients was the same in both. This explanation was not tested on its own.
- **Read with care.** Seventeen figures were compared, so one near the edge of its interval, such as animals alive, may be chance. Food from water, births and spore distance rose in every ocean.
- **Next question.** Does the tide only feed animals, or does it also make steering and stroke pay? Ten minutes is too short to tell.

```sh
SEED=42 CURRENTS=1 TIDES=1 JOINTED=1 ENERGY=1 MINUTES=10 cargo test --locked --release --lib currents_trial -- --ignored --nocapture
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

- No wind, waves or salt. Heat and the optional tide are all that move water.
- Animals and plants do not push the water, and kelp does not slow it. Real kelp does: in [a forest off Baja California](https://par.nsf.gov/servlets/purl/10378031) tidal flow fell to between 0.1 and 0.65 of what it would be without drag, depending on how much kelp stood there (Monismith and others 2022).
- The flow carries a body but does not turn or bend it. Plants do bend.
- Transport also blurs sharp edges a little, as any first-order scheme does.
- Basins warm slightly, because vents add heat faster than rock removes it. The longest check was 30 minutes.
- The ecology trial is only ten minutes long, too short for selection.
