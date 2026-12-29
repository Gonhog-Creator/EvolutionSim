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

The solver takes about 0.2 ms every sixth tick on a 120 by 120 basin, and about 0.4 ms with a tide. With a tide its first guess follows the last change of pressure halfway. Over six seeds that cut the sweeps from 25 to 17 on average at the same tolerance. Following it by 0.8 or more made the flow run away, and without a tide any trend costs sweeps. Drift takes about 0.04 ms a tick with 500 animals. See PERF-1 in [the roadmap](../../roadmap.md).

```sh
SEED=42 cargo test --locked --release --lib basin_report -- --ignored --nocapture
```

## Heat through rock

Added 29 December 2026 for HEAT-1, on wherever currents are on. Code: [heat.rs](../../src/heat.rs).

| Part | Rule |
|---|---|
| Rock | Conducts 1.9 (basalt) to 5.5 (salt) W/(m °C) and holds 2.5 MJ per m³ and °C. Typical handbook values, not looked up again for this. |
| Magma | Always 1100 °C, about where basalt melts. It stands for heat from below and never runs out. |
| Rock and water | Water is stirred, so only half a tile of rock slows the heat. |
| Surface | Loses 40 W for each m² and °C to air of 12 °C. This follows the day, which runs 720 times as fast as a real one. The 40 W and the 12 °C are assumptions. |
| Rock and air | Nothing. |

Water and rock run at real speed, because currents do. Heat then takes about an hour through three tiles, so rock starts settled.

Four hours of the default sea, seed 42, water and heat only, before the choice of air:

| Air | Share lost at the surface each second | Sea after 1 h | After 4 h | Coldest to warmest (5 to 95%) |
|---:|---:|---:|---:|---|
| 20 °C | 0.01 | 18.9 | 26.1 | 20 to 32 |
| 20 °C | 0.126 | 18.6 | 23.6 | 20 to 28 |
| 12 °C | 0.03 | 15.6 | 17.0 | 12 to 22 |
| **12 °C** | **0.126** | 15.2 | 16.0 | 12 to 20 |
| 8 °C | 0.126 | 12.6 | 12.0 | 8 to 16 |

The old rule kept 15.3 °C. Its fastest hundredth of rising water slowed from 2.1 to 1.9 world units a second within half an hour. The chosen one gives 4.8 after one hour and 5.2 after four.

**Life.** Six new oceans of 20 minutes, seeds 5401 to 5406, all rules of a new ocean with `DISSOLVED=0`. Mean animals over minutes 11 to 20:

| | Old heat | Heat through rock | Seeds that rose |
|---|---:|---:|---:|
| Default rules | 60 | 72 | 4 of 6 |
| Temperature matters (`WARMTH=1`) | 14 | 30 | 5 of 6 |

No bar was set beforehand, and seeds differ by more than the two columns do. [Eight other seeds](families.md) gave 20 and 24 animals where temperature matters, short of the bar set for them. So conducting rock is right for its own sake, and does not make that rule livable.

**Together with full upkeep** (`agent/honest-upkeep`, *Temperature matters* and `VIGOR` 30). Seeds 3801 to 3808 for an hour, with a bar set beforehand of 57 animals and life in all seas. Eight of eight seas kept animals. Minutes 30 to 60 had 93 animals, against 71 with the old heat step, and more in 6 of 8 seeds.

An earlier version of this table was wrong. Its old side already had part of the new rule, and animals could live on dissolved food, which a new ocean bars.

```sh
SEED=42 MINUTES=30 cargo test --locked --release --lib heat_report -- --ignored --nocapture
```

## Tides

Added 26 December 2026 for FLOW-2. Tick "Tides" under "Heat-driven currents" on the New ocean screen. Off by default.

**Without a tide, most water never moves.** Vents stir only their own chambers. The median tile stood still in all three basins measured.

- **Upper and deep water slide past each other, then turn around.** This is the shape of an internal tide. A basin with closed sides cannot have the ordinary kind: a push that is equal at every depth only raises the pressure at the far shore.
- **Only seas open to the sky have one.** A generated ocean is 50 to 75 separate bodies of water, and most are sealed in rock. A sealed cavern has no surface that can rise and fall, so it stays still unless a vent stirs it. The tide passes under floating ice.
- **More open surface, stronger tide.** Each sea has its own two layers. A rock pool, or a sea roofed with rock except for a hole, has a faint tide.
- **Digging counts.** Opening a cavern to the sea lets the tide in. Walling it off stops it.
- **Rock steers it.** The path is solved once and reused until the world is edited. Each step then scales it up and down.
- **Two tides a day**, so 60 seconds each. The pattern is part of the save.
- **Strength.** The fastest 1% of the moving water peaks at 3 cm/s, which is 10.7 world units per second. On [three reef flats in the Nansha Islands](https://www.frontiersin.org/articles/10.3389/fmars.2024.1375301/full) the mean tidal flow half a metre above the bed was 5 to 7 cm/s and the fastest 16 cm/s (Li, Wang and Gao 2024). Read: methods in full, speeds from an automatic summary of the page. So the tide here is a gentle one.

Tide alone at its peak, in world units per second:

| Seed | Main open sea, median | Its fastest water | Second sea, median | Large middle cavern |
|---|---:|---:|---:|---:|
| 42 | 3.8 | 28.6 | 0.3 | 0 |
| 7 | 4.5 | 16.6 | 0, sealed | 0 |
| 314 | 5.2 | 16.7 | 0.3 | 0 |
| 99 | 5.3 | 18.5 | 0, sealed | 0 |

**Plants lean with the water.** Drag grows with the square of the speed across the stem. A fully flexible plant leans at most 63 degrees, and half of that at 4 units per second, about 1 cm/s. That last number is an assumption, since no measurement was found for plants this small. Food on the plants moves with them.

**Cost.** The water step takes 0.03 to 0.09 ms more per tick, on top of 0.18 ms, in seeds 7, 314 and 42. The narrow strait of seed 42 costs most. Finding the path takes about 16 ms and is repeated when the world is edited, so painting rock in such an ocean can stutter.

Plants also lean in oceans that have currents but no tide, so those play out differently from before. Oceans without currents do not change.

### What a tide does to life

**Spores travel further. Nothing else changed beyond chance.** Eight generated oceans ran ten simulated minutes with currents, with and without the tide. Jointed swimmers and the real energy budget were on. Every tick closed the matter ledger. Rows: [tides.csv](../../experiments/reef/currents/tides.csv).

| Mean of 8 seeds | No tide | Tide | Difference, 95% interval | Seeds that rose |
|---|---:|---:|---:|---:|
| Spore distance from first sighting | 4.3 | 5.8 | +1.5 ± 1.0 | 8 |
| Energy eaten from nutrients | 9,209 | 9,625 | +416 ± 1,523 | 4 |
| Births | 118.1 | 131.1 | +13.0 ± 29.9 | 5 |
| Deepest family, generations | 6.9 | 7.6 | +0.8 ± 2.4 | 4 |
| Animals alive | 97.3 | 98.6 | +1.4 ± 22.3 | 5 |

**The first version gave sealed caverns a tide too, and there food from the water rose 52% and births 46%.** Those [rows](../../experiments/reef/currents/tides_everywhere.csv) are kept, but do not build on them. Two things changed between the trials: where the tide runs, and how animals find microbes (ECO-14), which raised food from the water even without a tide. Which of the two removed the gain was not tested.

```sh
SEED=42 CURRENTS=1 TIDES=1 JOINTED=1 ENERGY=1 MINUTES=10 cargo test --locked --release --lib currents_trial -- --ignored --nocapture
```

## Plants slow the water

Added 26 December 2026 for FLOW-3. Always on where currents are on.

**The rule works, but today's oceans have too few plants to show it.** Where plants stand, the water moves 2 to 5% slower. Elsewhere it changes by about 1%.

- **Drag is the area facing the flow times the square of the speed.** [Monismith and others 2022](https://par.nsf.gov/servlets/purl/10378031), equation 2, use this form for kelp and call its coefficient "O(1)". Here it is 1. Read: the drag equation, results and conclusions in full.
- **Area comes from the plant itself.** Stems count with the side they turn to the flow, so an upright stem hardly slows rising water. Leaves count a quarter of their drawn area. That quarter is an assumption: a leaf facing every way equally shows half, and one trailing in the flow shows less.
- **The ocean counts as one tile deep**, 5.6 cm. Also an assumption.
- **Water goes around a thick stand.** The pressure solve keeps every tile balanced, so what cannot pass through a forest passes over it.
- **Nothing new is saved.** The area follows from the plants just before each new flow. Whole numbers keep the order of the plants from mattering after a reload.

Root mean square speed over one tide, in world units per second. The same ocean ran on from one simulated minute with and without its plants. "Thin" tiles are blocked up to 30% and "middling" up to 80%. Only water faster than 1 unit per second counts.

| Seed | Tiles | Thin, without / with | Tiles | Middling, without / with |
|---|---:|---:|---:|---:|
| 42 | 53 | 4.29 / 4.16 | 14 | 3.16 / 3.02 |
| 7 | 60 | 3.62 / 3.49 | 39 | 3.68 / 3.48 |
| 314 | 54 | 2.25 / 2.20 | 26 | 3.29 / 3.16 |

**Why so little.** The tide is gentle, plants cover few tiles, and the drag that stands for everything else (half the speed per second, from FLOW-1) is stronger than the plants. Real forests, where tides fell to between 0.1 and 0.65 of their drag-free size, are hundreds of metres long. After 20 minutes the numbers are the same, because plants do not spread. See PLANT-2 in [the roadmap](../../roadmap.md).

**Cost.** Measuring the plants takes about 25 µs every sixth tick, so 4 µs a tick. The solve itself took -2 to +8% as long, which is within the noise of a busy machine.

No paired trial of life was run. A few percent of speed is far below what eight ten-minute oceans can tell apart.

```sh
SEED=42 MINUTES=1 cargo test --locked --release --lib kelp_report -- --ignored --nocapture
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
- Animals do not push the water. Plants slow it, but their own bending does not reduce their drag.
- The flow carries a body but does not turn or bend it. Plants do bend.
- Transport also blurs sharp edges a little, as any first-order scheme does.
- Basins warm slightly, because vents add heat faster than rock removes it. The longest check was 30 minutes.
- The ecology trial is only ten minutes long, too short for selection.
