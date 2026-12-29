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

## LEDGER-1 · Desktop energy and nutrients

This audit covers the desktop rules at `1bf3755` with measurement hooks. Locations below refer to the instrumented sources under `src/`. The standalone patch above has different units and equations.

### What a balance means

Insert `Ledger::default()` with `SimulationPlugin` to observe active fixed ticks. Read `flows`, `start`, `end` and `residual` after FixedPostUpdate. `totals` and `peak` retain cumulative signed postings and maximum absolute tick errors in constant space. There is no saved ledger or RNG draw. Startup, restores and out-of-tick edits set opening stock. They are outside the tick equation.

For each pool, residual = measured end − (measured start + inputs − losses). Sum stored f32 values in f64 and require **|residual| ≤ 0.0000001 game units per pool per tick**. This allows summation noise on stocks of tens of thousands. The runner fails on nonfinite values or larger errors with tick, pool, stocks and postings. It never posts the residual. Changes use actual f32 debits and credits. Where an expression is split, record its local rounding separately. Parallel drag and muscle charges use three live-reserve sums around the two ordered systems. Water uses row totals merged in grid order.

The seven stocks are live creatures, microbes, edible plant buds, meat, corpses, spore values and tile nutrients. Root and stem growth has no energy account. Spores carry a lifetime parameter labelled energy, tracked separately from harvestable food. Ignore decorative leaves and the stale Energy component on corpses. A transfer can cross units. Since December 2026 spores are paid for out of fruit, see [how plants live](plants.md#how-plants-live-breed-and-die-december-2026). The tables below are older. Closing these accounts does **not** imply conservation of energy or elements. In particular, unexplained credits below are measured even when the residual is zero.

### Source inventory

**Opening stocks and boundaries**

| Location | Classification and effect |
|---|---|
| world.rs:290,310,516 · biomes.rs:472,613,740,813,909 | Loss when clearing terrain, otherwise zero initialization. |
| biomes.rs:148,642–643,980–981,1013,1041 · test_scenarios.rs:92–152,192–193 | External input. Biome stock, enrichment to at least 0.85 and regeneration settings, or scenario presets. |
| sim.rs:578,597 | Loss of half the selected tile's nutrients and external input of 30 per initial desktop microbe. |
| sim.rs:3859–3860,3877,3892 · plants.rs:1913 | External input in the reef fixture. Water starts at 0.65, 64 imported animals get 85% of capacity, 32 microbes get 30 each, and preview buds start full. |
| plants.rs:663,1721–1730,2100 | External input of the minimum bud reserve on kelp creation. Decorative 1 is inedible. Test buds start empty. |
| save.rs:601,638–645,665,722,958,997,1822–1829,1878,1912,2063,2103 | Transfer across restore boundaries for tiles, animals, buds including meat, microbes and spores. Loss risk for in-flight corpses, cleared without a corresponding corpse record. No reload in these trials. |

**Production and water**

| Location | Classification and effect |
|---|---|
| world.rs:774–785,824–827,1557–1564 | External input from regeneration, transfer by diffusion and advection, loss above 1 and on nonwater reset, unexplained gain at the zero floor. Any net transport imbalance remains visible. |
| sim.rs:4363–4385 | External input in reef_trial replaces desktop transport. Add regen × dt and lose excess over 1. |
| plants.rs:2770–2803,2845–2864 | External input from light and chemical energy into buds. Transfer of 0.02 nutrients per growth unit, also limited by CO₂, donors, room and demand. Glow reduces demand. Only the light share supplies oxygen. |
| plants.rs:2491,2761–2762,2943,3156,3180 | New buds and depleted removals carry zero. Stress death loses attached bud stock. Drip is an external nutrient input without a plant debit, capped at 1. |
| plants.rs:3447,3495,3508,3549–3598,3744 | Unexplained spore endowment without a parent debit. Loss on expiry, collision or settlement. Germinated kelp gets a new minimum bud grant. Drift removes expired spores before the chained germination age test. |
| sim.rs:2050–2077,2115,2172–2173,2243 | Transfer from tile to microbe at 1 for 1 up to room. Photosynthesis is external input, excess over 60 is lost. Cloning transfers 20 from parent to clone. Depleted removal normally carries zero. |
| sim.rs:2344–2373,2426,2436,2442–2461 | Transfer of the source microbe's charge on successful founding, subject to newborn capacity. Respawn separately loses half a tile and grants **30 external energy** per success. |

**Consumption, costs and death**

| Location | Classification and effect |
|---|---|
| sim.rs:938–978,1035–1053,1107–1125,32,42 | Transfers from buds/meat at 1×, microbes at 3× and tiles at 12× before diet. The extra 2× microbial energy is unexplained. Tile units have no unique energy conversion. Plant waste returns 0.006 nutrients per unassimilated unit in water. |
| sim.rs:948–957,1039–1049,1111–1121,978,1053,1125 | Unexplained gain from preferred diet efficiency 1 + 0.4 × specialization. Loss for rejected fractions and overflow at twice capacity. Intake statistics precede the cap. |
| sim.rs:659,1291,1806,1873 · creature_ai.rs:644,718 | Losses from ordinary drag, metabolism, healing, charged attacks even on a miss, signals and neural attacks. |
| jointed.rs:40–41,205–211,311 | Loss from substep work plus absolute torque integrated over time, scaled by size squared. Replaces drag. |
| sim.rs:1552–1573,1762–1770 · components.rs:1014,1029 | Transfer of maternal endowment and loss of 25% overhead. Newborns lose excess above their own maximum. Count payments and births independently. |
| sim.rs:58,2556–2571 | Transfer of positive reserve to corpse. Unexplained extra from MEAT_ENERGY_MULTIPLIER = 4 and a minimum of 15. Starvation yields zero. Removing negative balances cancels debt, an unexplained positive adjustment. |
| sim.rs:2661–2689,2714,2736–2760,2769,2788–2808 | Transfer of full corpse reserve to meat plus unexplained extra 0.005 nutrients per unit. If ≤5 or meat cap binds, lose corpse stock. Discard and meat expiry each return 0.01 nutrients per remaining unit in water. Excess deposits over 1 are lost. |

The reef animal ceiling is 300. Other gates are 500 microbes (sim.rs:129), 200 meat entities (components.rs:943) and 600 plants (plants.rs:3353). These gates check population counts and can affect admissions. No mutation or rate changes were made.

### Paired ten-minute reefs

Run from the repository root in PowerShell with the optional trial modes (closed, supplemental, trace and budget) unset. Use the same release target for both runs.

```powershell
$env:REEF_LEDGER = '1'
$env:REEF_SEEDS = '42,777,2026'
$env:REEF_MINUTES = '10'
Remove-Item Env:REEF_JOINTED -ErrorAction SilentlyContinue
cargo test --release --locked --lib reef_trial -- --ignored --nocapture
$env:REEF_JOINTED = '1'
cargo test --release --locked --lib reef_trial -- --ignored --nocapture
```

Each run advances 36,000 ticks at 60 Hz. The trial emits `flow,seed,pool,cause,amount` and `balance,seed,pool,open,close,peak`. Existing reef food and nutrients columns are cumulative animal intake statistics. They cannot serve as closing inventories.

All **216,000 ticks** passed all seven balances, with maximum absolute residual **3.64 × 10⁻¹²** from f64 summation order. Every final row matched [the paired baseline](../experiments/reef/jointed/results.csv) outside mean and p95 timing. No golden files were regenerated.

- **Tile feeding dominated animal income.** Across the three ordinary reefs it supplied 131,784 energy before diet, versus 24,791 jointed. Diet bonuses added 41,412 and 7,680 respectively across all meals. The matched endowments paid to offspring are internal turnover.
- **Largest animal costs.** Ordinary drag took 44,699, followed by both attacks combined at 36,295. Jointed attacks took 11,846 combined, signals 11,714, metabolism 9,058 and muscles 6,898. Populations and exposure times differ. These totals cannot establish the relative efficiency of movement models.
- **Water saturation dominated nutrient accounting.** Each run requested 142,560 units of regeneration. The ceiling rejected 93.2% across ordinary reefs and 95.0% across jointed reefs. The largest actual withdrawals were animal grazing in ordinary reefs and microbial uptake in jointed reefs.
- **Respawn supplied more stored microbial energy than light.** Every run received 299 grants × 30 = 8,970. Across three runs per mode, light supplied about 4,374 ordinary and 3,405 jointed after capacity loss. The tile fee was only 442 and 443 nutrient units respectively across three seeds. A respawn is distinct from the subsequent conversion of a microbe to an animal founder.
- **Small debits accumulate rounding differences.** Ordinary microbial uptake credited 9.60 more than the corresponding tile withdrawals, jointed 10.85 more. The same f32 amount is added and subtracted at different magnitudes. Rounded field additions contributed another 65.03 and 66.48 nutrient units. These are measured changes to stored stocks, separate from unexplained per-tick residuals.

The first table shows living animals, surviving original roots and cumulative microbial founders, then animal energy magnitudes. Attack costs combine both paths. Motion means ordinary drag or jointed muscle charges. Animal cap is overflow lost.

| Run | Alive | Roots | New founders | Base tile | Diet bonus | Attack costs | Signals | Metabolism | Motion | Animal cap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary 42 | 300 | 8 | 0 | 86,216.4 | 28,459.9 | 24,127.0 | 7,432.5 | 19,560.1 | 27,625.5 | 6,306.8 |
| Ordinary 777 | 34 | 2 | 16 | 7,312.4 | 2,146.4 | 2,336.0 | 3,532.0 | 1,832.6 | 4,982.9 | 51.4 |
| Ordinary 2026 | 300 | 1 | 3 | 38,255.7 | 10,805.2 | 9,832.0 | 4,481.5 | 2,184.4 | 12,090.3 | 328.3 |
| Jointed 42 | 25 | 9 | 1 | 6,309.2 | 1,838.5 | 3,412.0 | 4,223.5 | 2,499.4 | 1,472.4 | 48.3 |
| Jointed 777 | 24 | 6 | 9 | 5,898.0 | 1,594.1 | 2,748.0 | 3,406.5 | 3,321.4 | 1,535.9 | 0.0 |
| Jointed 2026 | 51 | 7 | 0 | 12,583.6 | 4,247.3 | 5,686.0 | 4,084.0 | 3,237.2 | 3,889.5 | 0.0 |

The first three amounts below are nutrient units. The remaining columns are microbial and bud energy, spore values and excess corpse energy above the transferred reserve. The ceiling and cap columns show rejected amounts.

| Run | Water ceiling | Tile forage | Microbial uptake (tile) | Microbial light | Microbial cap | Bud light | Bud chemical | Spore grants | Corpse extra |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary 42 | 129,696.3 | 7,184.7 | 1,797.1 | 25,821.9 | 24,119.2 | 81.0 | 343.1 | 10,269.0 | 2,010.6 |
| Ordinary 777 | 135,595.5 | 609.4 | 1,748.7 | 10,655.6 | 9,392.4 | 150.8 | 986.8 | 10,842.8 | 904.0 |
| Ordinary 2026 | 133,315.0 | 3,188.0 | 1,787.1 | 14,415.7 | 13,008.1 | 135.5 | 721.2 | 8,327.1 | 1,570.0 |
| Jointed 42 | 135,612.1 | 525.8 | 1,832.2 | 27,151.6 | 25,537.0 | 79.1 | 317.9 | 7,831.0 | 2,185.4 |
| Jointed 777 | 135,618.3 | 491.5 | 1,842.2 | 4,469.9 | 3,869.9 | 143.0 | 856.4 | 10,743.3 | 2,240.1 |
| Jointed 2026 | 135,118.2 | 1,048.6 | 1,851.1 | 12,648.5 | 11,458.1 | 149.9 | 596.7 | 7,473.2 | 2,525.7 |

**Three-seed totals by pathway** in each mode. Positive inputs and negative debits retain their signs. Gross animal meals precede diet adjustments. The microbe cap mostly rejects potential light income. Paired internal transfers appear on both sides of their respective pools. Rows below 0.05 in both modes are omitted here and included in reconciliation.

| Pool and cause | Ordinary | Jointed |
| --- | ---: | ---: |
| Animal attack | -15,680.0 | -5,976.0 |
| Animal buds | 1,539.0 | 998.5 |
| Animal capacity | -6,686.4 | -48.3 |
| Animal death | -1,494.9 | -2,309.4 |
| Animal debt removed | 930.4 | 360.7 |
| Animal diet bonus | 41,411.5 | 7,679.9 |
| Animal diet penalty | -2,026.3 | -2,035.3 |
| Animal drag | -44,698.7 | 0.0 |
| Animal founder | 634.3 | 344.5 |
| Animal healing | -5,861.2 | -2,176.2 |
| Animal meal rounding | 0.1 | 0.1 |
| Animal meat | 145.4 | 99.2 |
| Animal metabolism | -23,577.1 | -9,057.9 |
| Animal microbes | 1,495.4 | 964.6 |
| Animal muscles | 0.0 | -6,897.8 |
| Animal neural attack | -20,615.0 | -5,870.0 |
| Animal offspring | 43,234.6 | 19,479.0 |
| Animal overhead | -10,808.6 | -4,869.8 |
| Animal parent | -43,234.6 | -19,479.0 |
| Animal signal | -15,446.0 | -11,714.0 |
| Animal tiles | 131,784.5 | 24,790.8 |
| Bud chemical growth | 2,051.1 | 1,771.0 |
| Bud grazing | -1,539.0 | -998.5 |
| Bud photosynthesis | 367.3 | 372.0 |
| Carcass meat | -5,979.4 | -9,260.6 |
| Carcass minimum | 0.0 | 23.1 |
| Carcass multiplier | 4,484.6 | 6,928.1 |
| Carcass reserve | 1,494.9 | 2,309.4 |
| Meat carcass | 5,979.4 | 9,260.6 |
| Meat decay | -2,916.6 | -8,933.9 |
| Meat grazing | -145.4 | -99.2 |
| Microbial capacity | -46,519.6 | -40,865.1 |
| Microbial clone | 1,420.0 | 1,200.0 |
| Microbial founder | -634.3 | -344.5 |
| Microbial grazing | -498.5 | -321.5 |
| Microbial parent | -1,420.0 | -1,200.0 |
| Microbial photosynthesis | 50,893.2 | 44,270.1 |
| Microbial respawn | 26,910.0 | 26,910.0 |
| Microbial uptake | 5,342.5 | 5,536.4 |
| Nutrient capacity | -49.2 | -119.0 |
| Nutrient carcass bonus | 29.9 | 46.3 |
| Nutrient forage | -10,982.0 | -2,065.9 |
| Nutrient grazer waste | 3.1 | 1.8 |
| Nutrient meat decay | 29.2 | 89.3 |
| Nutrient microbial uptake | -5,332.9 | -5,525.5 |
| Nutrient plant drip | 7.7 | 8.2 |
| Nutrient plant uptake | -48.4 | -42.9 |
| Nutrient regeneration | 427,680.0 | 427,680.0 |
| Nutrient respawn fee | -442.2 | -443.1 |
| Nutrient water ceiling | -398,606.8 | -406,348.6 |
| Nutrient water rounding | 65.0 | 66.5 |
| Spores emission | 29,438.9 | 26,047.5 |
| Spores expiry | -29,407.2 | -26,047.5 |

**Reconciliation** across all six runs. Opening and closing columns sum the six inventories. The last column is the worst absolute residual on any single tick. Sums below are displayed to two decimal places.

| Pool | Open | Credits | Debits | Close | Max error |
| --- | ---: | ---: | ---: | ---: | ---: |
| Animal | 37,864.16 | 275,892.64 | 260,562.53 | 53,194.27 | 3.64e-12 |
| Microbial | 5,760.00 | 162,482.14 | 91,803.51 | 76,438.64 | 3.64e-12 |
| Bud | 4,096.63 | 4,561.51 | 2,537.56 | 6,120.58 | 2.27e-13 |
| Meat | 0.00 | 15,240.00 | 12,095.07 | 3,144.94 | 0 |
| Carcass | 0.00 | 15,240.00 | 15,240.00 | 0.00 | 0 |
| Spores | 0.00 | 55,486.43 | 55,454.69 | 31.75 | 0 |
| Nutrient | 51,480.00 | 855,707.05 | 830,006.51 | 77,180.54 | 0 |

### Verification

The Windows release checks used one temporary Cargo target. Formatting, locked all-target/all-feature Clippy with warnings denied, 285 library tests, the integration test, all five ignored tests (both soak settings at three minutes) and the 12 standalone ocean tests passed. The golden regression read the existing fixtures. The desktop schedule test compared audited 10× playback against unaudited fixed ticks. A separate desktop water check compared every nutrient value bit for bit with observation disabled. The reef fixture exercises simplified regeneration only. These headless measurements do not cover interactive edits or save continuity across a pending corpse.

### Owner decisions in priority order

1. **Define the nutrient unit and its food value.** Separate dissolved building material from edible organic food. Decide how much regeneration can reach consumers before tuning movement costs.
2. **Budget diet and microbial conversions.** Fund specialization benefits from the ingested amount and specify a consistent conversion for 3× microbe intake. Compare with an efficiency ceiling of 1.
3. **Fund microbial arrivals explicitly.** Keep recruitment visible, compare a finite local charge with the fixed grant, and report lineage persistence separately from immigration.
4. **Settle death once.** Decide whether tissue should fund the 4× multiplier and minimum. Allocate one reserve among meat, dissolved returns and loss, handle overspending, and carry pending corpses through restore.
5. **Resolve spore semantics.** Separate lifetime from calories or charge a parent reserve. Test the expiry and germination boundary before assigning energy to new buds.
6. **Reduce numerical drift.** Test higher-precision storage or a stored remainder for small exchanges and measure drift again before changing tolerances.

## LEDGER-2 · Heritable microbes and colonies

The desktop reef on `agent/integration` at `72340b8` failed on seed 42 at tick 1. Microbial stock went from 960 to 960.1622714996338. Grazing accounted for −0.04215240478515625. The missing **+0.2044239044189453** was cell production less costs. The same update withdrew nutrients without recording the debit.

### What changed

- **Income and costs** (`src/microbes.rs:480–490`, `src/ledger.rs:115–142`). Debit the actual tile change. Credit the cell's share of light and 12 energy per unit taken. Charge upkeep, motor and glue separately. Compute the rounding of the combined f32 rates and the reserve addition independently of closing stock. A tile subtraction and a cell credit round at different magnitudes.
- **Sharing and capacity** (`src/microbes.rs:493–506`). Record the observed gains and losses separately using the same opening colony mean as the simulation. Their signed sum shows storage drift. Record clipping at 60 after sharing.
- **Death and division** (`src/microbes.rs:507–515,567–569,600–608`). Accidents lose the remaining reserve. Removing an overdrawn cell cancels the negative balance. A zero balance needs no posting. Only an admitted division debits the parent and credits the new daughter. Attaching genes preserves the existing stock. Grazing, respawn and conversion to an animal founder still post once through `sim.rs`.
- **Reproduction of the audit** (`src/sim.rs:4076–4080,4197–4212`). The colony switch applies when heritable microbes are enabled. **Cells** uses heritable microbes alone. **Colonies** adds attachment. **Jointed** enables all three rules. No gait override, patch, supplemental founding or closure. The last three columns of the new `cells` output are rejected division attempts, starvation deaths and accidental deaths.

```powershell
$env:REEF_LEDGER = '1'
$env:REEF_MICROBES = '1'
$env:REEF_SEEDS = '42,777,2026'
$env:REEF_MINUTES = '10'
$env:REEF_COLONIES = '0'
$env:REEF_JOINTED = '0'
cargo test --release --locked --lib reef_trial -- --ignored --nocapture
$env:REEF_COLONIES = '1'
cargo test --release --locked --lib reef_trial -- --ignored --nocapture
$env:REEF_JOINTED = '1'
cargo test --release --locked --lib reef_trial -- --ignored --nocapture
```

### Nine ten-minute desktop reefs

Each row covers 36,000 fixed ticks at 60 Hz. For every pool the table gives the largest |end − (start + credits − debits)| on any tick in stored game units. The LEDGER-1 tolerance remains **1e-7**. All 2,268,000 pool checks across 324,000 ticks passed. The worst absolute residual was **7.28e-12**, consistent with f64 summation order.

Across nine runs, **nutrient uptake** supplied 1,527,054.2 microbial energy. Cells drew 127,254.5 stored nutrient units. Gross uptake differed from 12 times the observed debit by +0.07 energy because the yield uses the requested f32 withdrawal while each tile stores the rounded subtraction. Capacity rejected 776,163.2 energy from all sources. Accidents removed 290,759.6. Division transferred 206,073.4 to daughters with an equal parent debit. Sharing moved 22,483.2 into recipient cells with a net stored change of +0.000915. Both sides include the effects of rounding the colony mean, transfers and stored reserves. It is distinct from the per-tick accounting error.

| Mode and seed | Animal | Microbial | Bud | Meat | Carcass | Spores | Nutrient |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cells 42 | 4.55e-13 | 7.28e-12 | 1.14e-13 | 0 | 0 | 0 | 0 |
| Cells 777 | 2.27e-13 | 3.64e-12 | 1.14e-13 | 0 | 0 | 0 | 0 |
| Cells 2026 | 1.14e-13 | 3.64e-12 | 1.14e-13 | 0 | 0 | 0 | 0 |
| Colonies 42 | 3.64e-12 | 7.28e-12 | 1.14e-13 | 0 | 0 | 0 | 0 |
| Colonies 777 | 2.27e-13 | 7.28e-12 | 1.14e-13 | 0 | 0 | 0 | 0 |
| Colonies 2026 | 4.55e-13 | 7.28e-12 | 1.14e-13 | 0 | 0 | 0 | 0 |
| Jointed 42 | 9.09e-13 | 7.28e-12 | 1.14e-13 | 0 | 0 | 0 | 0 |
| Jointed 777 | 4.55e-13 | 7.28e-12 | 2.27e-13 | 0 | 0 | 0 | 0 |
| Jointed 2026 | 0 | 7.28e-12 | 2.27e-13 | 0 | 0 | 0 | 0 |

**Cell energy by run.** Costs, overflow and accident losses are positive magnitudes. Uptake is the energy credited before costs. The last column is the signed sum of both sharing directions after f32 storage. A zero here can mean active redistribution.

| Mode and seed | Light | Uptake | Upkeep | Motor | Glue | Cap | Accidents | Share in | Net share |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cells 42 | 757.32 | 169,936.25 | 13,290.73 | 10,184.85 | 0.00 | 89,071.12 | 32,575.10 | 0.00 | 0.000000 |
| Cells 777 | 650.06 | 175,350.15 | 13,314.62 | 11,877.25 | 0.00 | 92,424.71 | 32,389.76 | 0.00 | 0.000000 |
| Cells 2026 | 657.68 | 172,856.12 | 13,407.74 | 10,516.79 | 0.00 | 90,094.90 | 32,575.82 | 0.00 | 0.000000 |
| Colonies 42 | 381.41 | 161,980.12 | 13,156.01 | 11,246.89 | 1,073.35 | 79,238.12 | 31,786.53 | 3,683.52 | -0.001393 |
| Colonies 777 | 640.84 | 164,627.90 | 13,296.47 | 11,870.15 | 931.56 | 79,870.39 | 31,983.97 | 3,391.65 | 0.002469 |
| Colonies 2026 | 565.31 | 162,186.83 | 13,205.88 | 12,844.16 | 1,002.83 | 78,144.65 | 32,086.25 | 4,201.30 | 0.001811 |
| Jointed 42 | 709.62 | 174,652.89 | 13,330.07 | 12,158.23 | 1,105.91 | 90,233.75 | 32,410.75 | 3,680.47 | -0.002568 |
| Jointed 777 | 750.20 | 170,119.54 | 13,344.41 | 10,736.60 | 898.13 | 86,990.47 | 32,172.03 | 3,618.63 | -0.001165 |
| Jointed 2026 | 421.87 | 175,344.43 | 13,298.42 | 12,610.98 | 1,048.19 | 90,095.13 | 32,779.43 | 3,907.65 | 0.001761 |

**Cell events and outcomes.** Arrivals count cells given genes, including the starting microbes. Refusals count attempts at the 500-cell gate, potentially many by the same cell. A refusal never moves energy or enters the mutation path. Roots count original animal families left out of 64. Founders are new animals from microbes.

| Mode and seed | Arrivals | Divisions | Refused | Starved | Accidents | Animals | Roots | Founders |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cells 42 | 85 | 1,062 | 13,393,950 | 0 | 647 | 73 | 7 | 0 |
| Cells 777 | 84 | 1,080 | 13,526,625 | 0 | 651 | 33 | 3 | 13 |
| Cells 2026 | 81 | 1,095 | 13,702,693 | 0 | 652 | 24 | 3 | 24 |
| Colonies 42 | 91 | 1,051 | 13,059,917 | 0 | 642 | 300 | 5 | 0 |
| Colonies 777 | 86 | 1,092 | 13,531,483 | 0 | 644 | 41 | 3 | 34 |
| Colonies 2026 | 88 | 1,057 | 13,538,351 | 0 | 645 | 206 | 2 | 0 |
| Jointed 42 | 84 | 1,056 | 13,735,678 | 0 | 640 | 29 | 10 | 0 |
| Jointed 777 | 84 | 1,068 | 13,534,523 | 0 | 644 | 22 | 8 | 8 |
| Jointed 2026 | 85 | 1,066 | 13,526,857 | 0 | 651 | 28 | 11 | 0 |

**Signed microbial totals** over three seeds per mode. No starvation debt was cancelled in these runs. The rounding rows describe the cell calculation and its storage. Totals use unrounded tick amounts.

| Microbial energy | Cells | Colonies | Jointed |
| --- | ---: | ---: | ---: |
| Opening stock | 2,880.00 | 2,880.00 | 2,880.00 |
| Accident | -97,540.68 | -95,856.74 | -97,362.22 |
| Capacity | -271,590.73 | -237,253.16 | -267,319.35 |
| Division daughter | 69,974.79 | 67,626.43 | 68,472.19 |
| Division parent | -69,974.79 | -67,626.43 | -68,472.19 |
| Founder | -1,903.75 | -1,503.04 | -429.92 |
| Glue | 0.000000 | -3,007.74 | -3,052.23 |
| Grazing | -259.49 | -560.51 | -412.41 |
| Motor | -32,578.89 | -35,961.20 | -35,505.81 |
| Photosynthesis | 2,065.06 | 1,587.55 | 1,881.69 |
| Rate rounding | -0.007192 | -0.005808 | -0.004019 |
| Respawn | 4,620.00 | 5,070.00 | 4,710.00 |
| Rounding | -0.003465 | -0.066173 | -0.018354 |
| Share in | 0.000000 | 11,276.47 | 11,206.75 |
| Share out | 0.000000 | -11,276.46 | -11,206.75 |
| Upkeep | -40,013.08 | -39,658.36 | -39,972.90 |
| Uptake | 518,142.52 | 488,794.85 | 520,116.87 |
| Closing stock | 83,820.96 | 84,531.58 | 85,533.69 |

### Checks and scope

On Windows the locked release checks passed with formatting, all-target/all-feature Clippy with warnings denied, 301 library tests, one integration test, all six ignored tests with both soak settings at three minutes, and 12 tests in the separate ocean script. Golden fixtures were unchanged. The standalone chemistry model was not part of the reef matrix.

For seed 42 with heritable cells, 3,600 tick traces and 30,628 early entity rows matched the pre-change executable exactly with the ledger both on and off. This includes the SimRng position. The 120-update chamber in `src/microbes.rs` separately compares cell states and rule counters with observation on and off. It forces a cap, both signs of sharing, division, starvation and an accident. Only the chamber exercised starvation. Colony mode also enables glue inheritance and the corresponding random choices, so population differences across modes cannot isolate the effect of sharing alone.

### Two decisions for the owner

Decision 4 is settled in favor of option B, funded by the mother and by growth, as the optional [real energy budget](research/energetics.md). Decision 1 is settled by the owner in favor of keeping both apart, as the optional rule [minerals are not food](research/food-chain.md#minerals-are-not-food).

These are proposals only. The estimates hold the observed events fixed. Changing prices would change survival, subsequent feeding and the number of deaths.

#### 1. What is one tile nutrient worth?

**A. Edible organic food worth 12 energy per unit.** Keep the current base price for animals and heritable microbes. Debit the food stock once and distinguish it from mineral nutrients used by plants. Record regeneration of edible stock as external energy, with overflow rejected at the original boundary. A successful withdrawal of 0.25 buys 3 energy before diet, storage and rounding. Leave any specialization bonus visible as an additional source until decision 2. At this price the simple microbe's current 1-for-1 uptake would leave 11 energy per unit unassimilated. This preserves the largest measured intake paths while making their outside funding explicit.

**B. Dissolved mineral worth zero direct energy.** Keep one nutrient unit as building material, with the current plant requirement of 0.02 units per growth unit as a starting point. Light or a separately metered donor funds fixation. Animals would have to eat organic matter. A 0.25 withdrawal could supply material for up to 12.5 growth units, but supplies no energy itself. Remove direct animal tile income and microbial uptake income unless a donor is charged. Regeneration, uptake and saturation remain nutrient flows. Across these nine runs that puts 220,533.2 base animal energy and 1,527,054.2 gross cell energy at stake, before diet or overflow. Expect stronger dependence on light, donor supply and edible biomass. Check founder survival before adopting this option.

#### 4. What does a dead animal become?

**A. Return only the positive reserve.** For reserve R = max(energy, 0), credit R to the corpse and transfer that stock once to meat or decomposition. Eliminate both the 4× multiplier and the minimum of 15. A starving animal yields zero. A reserve of 2 yields 2 in the corpse and would fall below the existing meat threshold. For these deaths, corpse credits would fall from 19,285.2 to 4,800.6 energy. Expect less scavenger food, especially after low-reserve deaths.

**B. Return reserve plus prepaid tissue.** Track a separate tissue stock T built by debiting parental investment or later growth. A corpse receives R + T. For example, R = 2 and T = 13 can fund a 15-unit corpse. Starvation may leave tissue. Existing multiplier and minimum credits disappear, replaced by earlier tissue investment and a matched tissue debit at death. Matching these same corpse credits would require 14,484.7 additional energy already stored in the animals that died. This preserves a route to scavenging at the cost of lower spendable reserves and a new saved stock.

Under either death option, settle any negative reserve separately, save pending corpses and split a single stock among meat, recovery and unrecovered loss. Remove the immediate nutrient bonus when all energy goes to meat (93.94 gross units here before tile caps). With option 1A, recovering one nutrient requires surrendering 12 energy. With 1B, recover only bound material. Record rejected deposits separately at saturation.
