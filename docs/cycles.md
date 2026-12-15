# A living ocean with an auditable budget

Why did the shelf fill with life at noon and empty by dawn? The player should be able to rewind, click the water, and trace an oxygen drop to a local process. That is a good first scientific milestone for a world left running overnight.

[The standalone reference](../experiments/ocean/cycles.rs) models one well-mixed patch. It can serve as a correctness check for a faster tiled implementation. The desktop integration below is proposed. The rates are illustrative, in game seconds, and have no calibration to a real ocean.

## What to model first

- **Dissolved inorganic carbon (DIC)** moves into living matter through fixation. Respiration and aerobic decomposition return it to the water. Dissolved CO₂ is only part of DIC, which also includes bicarbonate and carbonate. Reserve a separate CO₂ reading for a later carbonate model. [NOAA, Changing Ocean Chemistry](https://repository.library.noaa.gov/view/noaa/40601/noaa_40601_DS1.pdf#page=66)
- **Molecular oxygen** rises with oxygenic photosynthesis and falls with aerobic respiration, decomposition and certain chemical reactions. Water can gain or lose oxygen at the surface. This creates a measurable day and night cycle. [USGS, Dissolved oxygen](https://www.usgs.gov/publications/dissolved-oxygen-chapter-6) and [daily water quality variations](https://www.usgs.gov/centers/new-jersey-water-science-center/science/diurnal-variations-water-quality-surface-water)
- **Phosphorus** is the first limiting nutrient in this experiment. Every unit in organic matter is unavailable to producers until recycled. The familiar marine average of 106 carbon atoms per phosphorus atom is a starting simplification. Species, habitat, and nutritional condition all affect this ratio. [High variability in cellular stoichiometry](https://pmc.ncbi.nlm.nih.gov/articles/PMC5880891/)
- **A finite vent resource** supplies chemical energy. Choose one aerobic sulfide-like route first. This consumes oxygen, takes carbon from DIC and can work in darkness. Other forms of chemosynthesis can have different requirements. A planet with zero oxygen throughout needs a separately modeled anaerobic process or a source of oxygen. [NOAA, Chemosynthesis at Hydrothermal Vents](https://oceanexplorer.noaa.gov/wp-content/uploads/2025/04/vent-food-web.pdf#page=1)
- **Detritus** holds organic material after death. Its oxygen demand can outlast a bloom. A phosphate addition can therefore cause a later oxygen shortage even though daytime photosynthesis initially increased. [EPA, Hypoxia 101](https://www.epa.gov/ms-htf/hypoxia-101)

These roles let the player discover two kinds of productive habitat, a shallow shelf and a dark mixing zone near a vent. A vent rich in donor can still lack oxygen. A sunny shelf can still lack phosphorus. Let the resource limits create niches.

## Reference model

The seven pools are amounts in one equal-volume patch. Organic pools use carbon equivalents, dissolved phosphate uses phosphorus equivalents and oxygen uses O₂ equivalents. Donor is a capacity measured in units of carbon fixation. It is an abstract energy budget, with oxidation products outside this model. The model audits C and P, plus an O₂ flux ledger. It does not claim a full elemental, charge, or thermodynamic balance.

| Process | Where matter goes per unit of carbon |
|---|---|
| Light-driven fixation | Consume 1 DIC and 1/106 phosphate, add 1 photo biomass and 1 O₂ |
| Chemical fixation | Consume 1 DIC, 1/106 phosphate, 1 donor capacity and 1 O₂, add 1 chemo biomass |
| Producer respiration | Consume 1 living biomass and 1 O₂, return 1 DIC and 1/106 phosphate |
| Mortality | Transfer 1 living biomass to detritus with its bound phosphorus |
| Aerobic decomposition | Consume 1 detritus and 1 O₂, return 1 DIC and 1/106 phosphate |
| Surface exchange | Relax O₂ and DIC independently toward fixed reference amounts. Record imports and exports. |

Use a fixed interval of 0.1 game seconds for the fixture. Production requests use 0.012 times the photo pool times normalized light and 0.006 times the chemo pool per second. Maintenance, mortality and decay use 0.002, 0.001 and 0.007 of their source pools per second. Surface exchange moves 0.01 of the difference per second toward 20 O₂ and 80 DIC. This DIC shortcut omits carbonate buffering and real partial pressures.

Both producers claim the same finite carbon and phosphorus pool proportionally. Reserve no more chemical growth than the donor can pay for. Divide available oxygen proportionally among chemical production, respiration and decay. Return unused chemical fixation capacity to any outstanding light-driven demand. New products become available next tick. This prevents iteration order from letting a single early consumer take everything. Mortality continues in anoxia, while aerobic breakdown pauses. The current approximation cannot model anaerobic remineralization.

### Inspectable invariants

For one patch, let B = photo + chemo + detritus. Over each step, positive gas transfers denote imports.

- Change in (DIC + B) = gas C.
- Change in (phosphate + B / 106) = 0.
- Change in O₂ = photo fixation − chemical fixation − respiration − decay + gas O₂.
- Change in donor capacity = −chemical fixation, plus any separately recorded vent inputs.
- All amounts remain finite and nonnegative.

For a whole world include the carbon and phosphorus held by animals, plants, food, carcasses and pending transfers. Account for every outside input, including player edits, vent sources and any recovery assistance. A founder spends local biomass and carries the corresponding phosphorus. The material must leave its original pool exactly once.

## First reproducible experiment

Run from the project root with Rust supporting edition 2024.

```sh
rustc --edition 2024 --test experiments/ocean/cycles.rs -o /tmp/evolution-cycles
/tmp/evolution-cycles
```

A separate arithmetic check of the same equations gives the following expected values. Start at Patch::example(), close the surface, supply no new donor, use 600 ticks of full light followed by 600 ticks of darkness, each 0.1 seconds. This square-wave day is a fixture. The full game has a changing solar spectrum.

| Time | Dissolved O₂ | DIC | Phosphate |
|---|---:|---:|---:|
| Start | 20.000 | 80.000 | 0.3000 |
| Dusk | 23.075 | 73.770 | 0.2412 |
| Following dawn | 17.919 | 75.149 | 0.2542 |

A high daytime reading can hide a net oxygen loss across the day. The test suite also checks 100 days in both open and closed patches, depleted resources, anoxia, competing oxygen demands, gas flux signs, and invalid inputs.

## Desktop integration order

1. **Resolve units before wiring.** The current [tile](../src/world.rs) stores gases in mg/L and generic nutrients in game units. Introduce a versioned conversion layer with explicit tile volume. The current CO₂ field cannot uniquely recover total DIC. Mark legacy loads as approximated and document the initialization. Keep old saves intact.
2. **Use one owner for each transfer.** The current [plant code](../src/plants.rs) credits O₂ to chemical growth, and [animal metabolism](../src/sim.rs) credits CO₂ without a corresponding oxygen withdrawal. Replace those together when activating a new ruleset. Bioluminescence consumes energy. Do not count it as an independent source. A P nutrient is a building material, so split it from ingestible organic food before changing the existing tile-forage path.
3. **Make energy shortage observable.** Consumers request O₂ for actual aerobic work. If uptake is limited, reduce available work and report unmet demand. Preserve a separate maintenance requirement and track starvation. Avoid making oxygen deprivation a blanket discount on staying alive.
4. **Make transport conservative.** Use equal-and-opposite transfers per water face with a common donor limit over all outgoing requests. Exclude solid cells. Record gas exchange only once at the surface. Keep a source ledger for deep inputs. After moving water, recompute global residuals before accepting any material loss from clamps.
5. **Measure scaling.** Update fields at a fixed fraction of the simulation rate while accumulating organism requests each tick. At 120 × 120 patches, seven f64 scalar fields occupy about 788 KiB before buffers. Compare against a contiguous f32 implementation with f64 totals. Use a fixed reduction order. Check oxygen minima and depletion times at two field update rates. The camera must never select the simulated chemistry.
6. **Expand once the evidence demands it.** Add dissolved and organic nitrogen when independent N and P limits create a useful second niche. Add distinct oxidized and reduced pools before claiming a full nitrogen cycle. Add carbonate alkalinity and temperature dependence before showing pH. A dissolved chemical field by itself does not establish a complete cycle.

## What the player sees

At the cursor, show the strongest current limit and the last day's minimum oxygen. Expand to show actual additions, withdrawals, unmet requests and exchanged gases. A small timeline should connect the first local bloom, accumulation of dead matter and a later oxygen minimum. Mark that sequence as an observation. Let a player replay without the nutrient addition to test the proposed cause.

For an overnight report, save extrema and process totals per habitat, plus a few event snapshots. Retain minute-by-minute detail only for pinned locations. Include the model version, seed, edits and ledger drift alongside any claim about an emerging niche.
