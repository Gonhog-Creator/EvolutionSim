# EvolutionSim • ecology handoff

Read this first, then AGENTS.md. The Windows checkout is C:\Users\josem\PycharmProjects\EvolutionSim on codex/living-ocean-foundations. Check git status and git log before work. Keep the user's active session and saves intact. The desktop simulation, Swimmer Lab and experiments/ocean are different models. This page concerns the desktop.

## Progress

| Checkpoint | Working features | Limit |
|---|---|---|
| e9f4def | Family journal, two brain types, articulated Swimmer Lab and reef optics trials | Countershading in the swimming tank remains unproven. |
| a53a73a and 32f90e1 | Windows launcher, local Ollama workers and compile checks | Read docs/local-agents.md. Local answers require verification. |
| 9161f7a | Generated creature atlas, terrain material, hanging buds and eight-scene visual gallery | Compare actual renders. Never approve new baselines automatically. |
| b045628 | Bounded plant growth, folded leaf meshes, rotated picking, reciprocal zoom, pigment display and swimming changes | Open water probe reached 43/64 moving over one unit in 120 ticks, previously 5/64. Display colours are separate from neural vision. |
| b997ff8 | Headless chamber for matched seeds, per-minute ecology and timing | This is the pre-change control commit. |
| Current | New growth directions score inherited local light, nutrient and temperature fit plus chemical availability. Bud refill shares local nutrients and CO2. Only light-driven growth adds oxygen. Glow costs production. Grazing returns part of unassimilated plant food. | Model units, no calibrated ocean chemistry. Newly spawned buds still contain initial energy. Nutrient drip, external regeneration and founder supply remain subsidies. |

## Reproduce the experiment

In PowerShell at the repository root, run each condition separately. For the legacy control use b997ff8 in a separate checkout. Only the current code supports closed founders.

```powershell
$env:Path="$HOME\.cargo\bin;$env:Path"
$env:REEF_MINUTES="10"
$env:REEF_CLOSED="0"
cargo test --locked --release --lib reef_trial -- --ignored --nocapture
$env:REEF_CLOSED="1"
cargo test --locked --release --lib reef_trial -- --ignored --nocapture
cargo test --locked --release --lib --tests
```

Read rows starting with `reef,`. Metrics are sampled every 3,600 fixed ticks. For each seed (42, 777, 2026), 64 random founder genomes, 32 nutrient microbes and 24 half-grown plants start in a 120 × 120 chamber. Two temperature zones (12 and 26), deeper sulfide, starting CO2 of 3 and external nutrient regeneration of 0.018 per second. Population setting 300. Original roots track the paying parent's family, not every genetic contributor. The closed condition suppresses new animal founders only. Microbes still live and reproduce.

The harness runs desktop animal and plant plugins, light updates and simplified nutrient regeneration. It omits rendering, natural map generation and full water transport. One timed app update advances one 60 Hz tick. Mean and nearest-rank p95 are in microseconds per minute window. This measures CPU update cost at the observed populations, not graphics FPS or capacity at 5,000 animals. Thermal preference is an average across living animals including introductions. Interpret zero when empty as missing. Offspring, deaths, deepest generation and food totals are cumulative. Older control rows omit cause and introduction counters.

## Latest evidence • eda45e1

Four 10-minute trials (each condition run twice), 432,000 ticks. [Minute records](../experiments/reef/results_eco4.csv); the older 19f8fd1 rows stay in [results.csv](../experiments/reef/results.csv). Numbers within a cell follow seeds 42 / 777 / 2026. Baseline rows use 19f8fd1; current rows use eda45e1 (founding model plus surplus rule from ECO-1/2/3).

| Condition | Animals at minute 10 | Initial families left | Deepest generation | Offspring | Introductions | Mean update |
|---|---|---|---|---|---|---|
| Baseline open | 23 / 22 / 23 | 0 / 0 / 0 | 7 / 14 / 16 | 433 / 358 / 418 | 178 / 145 / 157 | 396 µs |
| Current open | 22 / 24 / 22 | 0 / 0 / 0 | 11 / 15 / 16 | 284 / 316 / 370 | 73 / 90 / 146 | 388 µs |
| Baseline closed | 0 / 4 / 0 | 0 / 1 / 0 | 7 / 6 / 16 | 112 / 113 / 123 | 0 | 314 µs |
| Current closed | 0 / 6 / 0 | 0 / 1 / 0 | 7 / 6 / 16 | 114 / 116 / 123 | 0 | 444 µs |

**Repeatability resolved.** Both conditions were run twice; zero non-timing differences on repeat for every seed, including 2026. The earlier 306-vs-418 offspring discrepancy for seed 2026 was a cross-code-state difference, not RNG nondeterminism. Timing columns vary about 10% between repeats and stay excluded from comparisons.

**Decision** • The founding changes cut open introductions by roughly half for seeds 42 and 777 (178→73, 145→90) while final animal counts stayed at 22–24 and all initial families were still lost. The uptake clamp slows microbe population growth and the placement check rejects some attempts, so fewer rolls fire; fewer introductions also means fewer births and deaths (654→399 deaths on seed 42). The closed condition is nearly unchanged in ecology (0 / 6 / 0 animals, seed 777 keeps its one root with 6 animals instead of 4), which supports the surplus rule not destabilizing the closed loop. Closed mean update cost rose from 314 to 444 µs — above the ~10% repeat noise; the likely cause is larger microbe populations under the surplus rule, but microbe counts are not recorded in these rows, so treat the cause as unmeasured. Plant counts stayed at 24 throughout. Original-family loss in open runs remains the open problem; proceed to the family-loss investigation in the task list below.

Capture each trial with PowerShell redirection `*> logs/open.log` etc. Aggregate with `python scripts/reef_report.py logs/control.log logs/open.log logs/closed.log experiments/reef/results.csv`. Keep new trials in a separate file until reviewed.

## Next tasks in order

1. **Explain lineage loss.** In src/sim.rs log birth energy, lifetime food by source, offspring, grazing encounters and cause of death for each initial family. Confirm death classification before adjusting rates. Rerun closed founders with a matched maintenance-cost control. Report failed seeds. Target persistence across multiple reproductive cycles without replenishment.
2. **Close resource accounting.** In src/plants.rs charge initial bud tissue to reserves, separate microbial nutrient input from recycling and measure carbon returned by respiration. Test darkness, zero nutrients, pure sulfide, clipped uptake and grazing. Check both save paths for mesh buds before adding persistent reserves. See docs/plants.md.
3. **Test adaptation.** Swap warm and cool sides, reverse the chemical gradient, compare directed growth against straight growth, transplant clones and repeat across at least 16 seeds. Measure local trait mismatch, offspring and persistence. A changing population mean alone cannot distinguish immigration, plasticity or selection.
4. **Scale.** Repeat with 50/200/600 plants and 500/2,000/5,000 creatures. Profile plant sway, spatial lookup, birth spikes and GPU time separately. Freeze the map and camera for visual comparisons. Keep Ollama unloaded while measuring.
5. **Connect vision to ecology.** See docs/pigmentation.md and docs/vision.md. Compare brightness, two-band vision and scrambled reflectance. Keep physiological costs separate. Retain a no-predation control.

## Low-cost workflow

Use scripts for runs, aggregation and checks. For small changes use `python tools/local_agent.py code src/plants.rs --lines FIRST-LAST "one specific change" --check` after replacing the range. Review diffs manually. Use `python scripts/gallery.py plants creatures tiles world` for rendering. Spend hosted context on the first failing tick, high-risk migrations or model design. Append the exact commit, seed, ticks, failed checks and next experiment here after each milestone.

## Microbial founding investigation

The user's design calls for continuing microbial recruitment in nutrient-rich tiles, including food for grazers and new animal families. Keep both open-founder and closed-founder trials. A closed trial is a diagnostic, not the proposed default.

Current microbe respawn samples tiles and consumes their nutrients. Existing microbes absorb nutrients, split, drift, and can be eaten. Animal founding creates a fresh random genome and assigns a new lineage. This is a deliberate abstraction of ecological recruitment, rather than observed direct conversion of an individual microbe into a complex animal.

Prioritize a resource audit before tuning rates. In microbe_system the microbe is depleted before the prospective animal's full-body clearance is checked. A failed clearance can therefore consume a microbe without producing a founder. CreatureBundle::new also gives each founder starting energy independently of the microbe's remaining energy. Measure both effects and the external nutrient regeneration subsidy. Preserve microbes when a candidate cannot be placed, and use explicit energy transfer with documented units when the model is revised. Compare founding, grazing, population and original-family survival across paired seeds, including a closed-founder control. Keep genome inheritance and founder immigration separately visible.

### Working copy at handoff·2026-12-21

See [the active queue](../roadmap.md#continuous-development-queue). The paragraph above describes the committed code at `302cf97`. The working copy now keeps the placement-before-debit check and the uptake clamp from that patch, drops the energy transfer (see the diagnosis below) and adds the founding regression tests. No golden snapshots changed.

**Diagnosis·2026-12-21·ECO-2 closed.** The queued energy transfer was the sole cause of both failures. A microbe holds at most 60 energy while the standard birth draw funds 0.7–1.0 × the founder's max (≥ 70 for the smallest body), so transfer-only founders started underfed, could not reach the 0.65 × max reproduction threshold and starved. That collapsed `nutrient_rich_seed_42_6000` (6 animals / 8 births → 1 / 2) and shifted the diet test's survivor mix through differential survival, not birth bias. An isolation run with the transfer removed passed both tests.

**Revised founding model.** Placement is checked before the source is touched (`founder_fallback_position`: own position when the adult collider fits, otherwise eight radial fallbacks, else no founding). On success the source microbe is consumed as the founding charge. Under ECO-6 the founder is funded by the microbe's stored energy, so founding is fully energy-conserving and the open design question below is resolved. Nutrient uptake is clamped to remaining capacity so tile debit equals credited energy.

**Test coverage (ECO-1).** `founder_fallback_position` unit tests force the open-center, fallback and all-blocked attempts deterministically (no RNG). `founding_placement_gates_founder_creation` pairs open and sealed worlds on one seed: the open twin founds (proving the roll fires), the sealed twin keeps the source at its pre-founding balance with no birth, family or founder. `founding_and_cloning_coexist_in_one_tick` (seed 127) accounts for both descendants when the clone charge and a successful roll land on the same tick. `saturated_nutrient_microbe_does_not_drain_tile` and `nutrient_uptake_debit_matches_credit_at_capacity` cover full and nearly full stores. Suite green: 202 passed, 5 ignored, goldens unchanged.

**Family-loss diagnosis·2026-12-21·ECO-5 first milestone.** New `FamilyAudit` telemetry (diagnostic resource, inserted only by the reef trial; desktop systems no-op when absent) tracks per-initial-family living, peak, births, birth energy, founder energy, food by source, hungry/feeding ticks and cause of death; rows print as `family,...` after each seed in `logs/eco5_open.log` and `logs/eco5_closed.log` (untracked). Findings, seeds 42/777/2026, both conditions:

- All 64 initial families go extinct, median 6–11 s (p25–p75 ≈ 3–33 s), confirmed independently by `original_roots` falling 64→6→1 within three minutes. 49–56 of 64 families reproduced at least once; median peak is 2.
- Death classification confirmed: starvation dominates (168/176/176 deaths per seed; combat ≤ 8; age ≈ 0).
- Creatures feed most of the time they try (feeding ticks 30–60k vs hungry 20–75k per seed) but gains are tiny: ~0.005 energy per feeding tick ≈ 0.31/s, below the ~0.4–0.5/s maintenance burn (`(metabolism × size^0.75 + organs + neural) × 0.14`). Nobody recovers; every lineage burns its endowment.
- The endowment is converted into offspring within seconds: reproduction has no cooldown or maturity gate, the threshold is 0.65 × max while the birth draw is 0.7–1.0 × max, so every newborn is immediately eligible and each birth charges the parent 0.5 × max. Seed 42 open recorded 122 offspring and 170 deaths in the first 60 s. Each birth also nets new energy into the world (child draw 0.7–1.0 × max vs parental charge 0.5 × max), so the population runs on birth-draw churn, not food.
- Consequence: minute-10 animals in open runs are sustained by continual founder introductions (each importing a fresh birth draw), not by initial lineages; closed runs collapse to zero except seed 777's single surviving root.

Owner decisions this raises (no rates changed): a reproduction refractory period or maturity gate, an intake/maintenance rebalance so feeding can exceed upkeep, and whether birth draws should be funded rather than created. Next sub-task in the longer plan: close plant resource accounting.

**Seeding and respawn audit·2026-12-21·ECO-3 closed.** Measured subsidy per successful spawn, both paths: the tile pays half its nutrient store (initial seeding already did this; ongoing respawn used to zero the whole store, destroying surplus — now it halves too) and the microbe receives 30 energy from outside the tile, an explicit external subsidy of 30 energy units per spawn with no conversion rule yet. Rejected spawns cost zero: the tile is untouched and the respawn accumulator is preserved for the next attempt. A tile at the 0.3 threshold keeps 0.15 after spawning, so it cannot immediately re-qualify; a rich tile decays geometrically across repeated picks. Covered by `initial_seeding_halves_rich_tiles_and_skips_poor_water`, `initial_seeding_skipped_when_world_loaded_from_save`, `respawn_skips_poor_water_and_costs_nothing`, `respawn_rich_illuminated_water_spawns_phototroph_leaving_surplus`, `respawn_rich_dark_water_spawns_chemotroph_leaving_surplus`, `respawn_skips_blocked_tiles_at_zero_cost` and `respawn_full_population_spawns_nothing` (209 passed, 5 ignored). One golden reblessed with the rule change: `nutrient_rich_seed_42_6000` moved to population 7 / 2 starvation deaths (from 6 / 3) because leaving surplus lets respawned microbes persist and one more reaches tick 6,000. The save/load parity golden is unchanged. A nutrient-to-energy conversion rule for the 30-energy grant remains an owner decision.

**ECO-1 test design.** Use `test_app_with_seed`, `spawn_microbe` and `step` near the existing microbial tests. Isolate the placement decision or record an actual queued attempt so a missed random roll cannot pass the blocked test. Compare at the transfer boundary after ordinary uptake, maintenance and any clone charge.

- Blocked placement preserves the source and adds no birth, family or founder. Allowing placement removes exactly one source and creates one founder with the same current energy. Check capacity and require a policy for any overflow.
- Account for both descendants if a clone and a founder occur in the same tick. Check full, nearly full and empty nutrient stores with maintenance isolated. Tile debit must equal credited uptake under the current one-to-one rule.
- For ECO-2 count diet masks at founding separately from the 4,000-tick survivors. Track time to first meal and starvation by starting energy. Compare one change at a time. Avoid changing the majority threshold to fit the sample or refreshing snapshots to bypass the failure.
- For ECO-3 the ongoing respawn branch sets tile nutrients to zero and grants 30 energy at either threshold. Measure the subsidy before choosing a conversion rule. A funded reserve or explicit external input would each need its own control. Keep food availability for grazers observable.

Local logs `logs/microbe-suite.log` and `logs/microbe-reef.log` are untracked. The [roadmap](../roadmap.md) records both failing checks. The three-minute open diagnostic for seed 42 ended at 10,800 ticks with 22 animals, one original family, 118 offspring, 102 introductions and 257 starvation deaths. Compare only matching durations and conditions.

**ECO-6·2026-12-21·funded reproduction and intake rebalance.** Owner decisions: offspring energy may come only from the mother, investment is an evolvable trait with a floor, intake/maintenance rebalanced on real-world values, and birth draws are funded. Implemented in one pass:

- **Maternal funding.** New genome byte 47 (`OFF_MATERNAL`) decodes to `maternal_investment`, the fraction of the mother's max energy endowed per offspring, expressible in 0.2–0.6 (floor bounds the r-strategy edge; ceiling reflects that the sim has no post-birth provisioning — real independent-at-birth breeders invest a few percent (fish) to ~30% per litter (mammals); Charnov/PNAS 2019). `reproduction_system` gates on affordability (`energy ≥ 1.25 × endowment`, `REPRO_OVERHEAD = 0.25` from the 33–66% reproductive-overhead literature, southern catfish 66%, brooding amphipods 47%) and pays the full cost; the child receives the endowment. The old 0.65 × max gate and 0.5 × max charge are gone; no newborn is instantly eligible. `CreatureBundle::new` takes explicit `initial_energy`; the RNG birth draw is removed.
- **Founding conservation.** The founder inherits the consumed microbe's stored energy (30–60), closing the ECO-2 open question. Founders start underfunded relative to their max — the real cost of emerging from the microbial loop. Reef trial imports get a documented one-time 0.85 × max subsidy (the only remaining energy creation).
- **Intake rebalance.** `TILE_FORAGE_RATE` 0.5 → 12 and the maintenance multiplier 0.14 → 0.10, calibrated so mean grazing intake ≈ 3× maintenance and a fresh rich tile peaks ≈ 5.5× — the Winberg 1960 / Brett & Groves 1979 2–4× routine-metabolism band for feeding animals. The old rates predated size^0.75, organ and neural costs and left intake at ~1.07× maintenance (ECO-5 audit). Tile drain per second is unchanged, so the microbial loop stays finite.
- **Calibration history (recorded honestly).** Overhead 0.5 first collapsed reproduction below replacement (offspring 13/16/12 per 10 min vs baseline 433/358/418): the gate exceeded what foragers bank. Overhead 0.25 with the original 0.4–1.0 investment range still gave a founder conveyor (21–37 offspring). The endowment scale itself was the problem — 0.7 × max per offspring is far above real per-litter investment — so the range moved to 0.2–0.6.
- **Result (10-min open trials, seeds 42/777/2026, `test_output/reef_trial_v3.csv`):** offspring 98/117/134, lineage depth 4/4/6, real nutrient intake 7.3k/8.7k/9.3k energy per seed (baseline subsidy churn: 0.5k/0.9k/0.6k), introductions 97/111/23. Seed 2026 grows 20→42 animals. Original roots still thin to 1–2 living lines per seed — a founder-quality bottleneck, not a conveyor; watch across longer runs.
- **Tests.** Founding tests now assert microbe-energy conservation (`founding_placement_gates_founder_creation`, `founding_and_cloning_coexist_in_one_tick`); new `founding_diet_thresholds_shift_with_prey_density` tests the extracted `diet_thresholds` deterministically (the old survivor-mix assertions were statistically invalid: the test world has no plants, so meat pressure saturates high near any creature). Both goldens reblessed after diff review (nutrients 1.2→67.9, births 8→5, no starvation spike). Suite: 213 passed, 5 ignored; soak/stress green; clippy/fmt clean. The ten-minute table above predates this patch.

## ECO-6 closed control and ECO-7 handoff

At a498a37 the ten-minute closed reef command above passed for 42 / 777 / 2026. [Minute data](../experiments/reef/results_eco6.csv) combines the prior open reef_trial_v3 run with logs/a498a37_closed_1051.log.

Closed populations finished at 0 / 0 / 12 with 0 / 0 / 2 original families, versus open 20 / 21 / 42 with 1 / 1 / 2. Closed starvation accounted for 422 of 433 deaths. First empty samples were minutes 10 and 9 respectively. Final closed p95 update times were 326 / 348 / 381 microseconds at these low populations. The conditions consume randomness differently.

Death causes sum correctly throughout. Five samples show one more animal than 64 + offspring + introductions - deaths (open 777 minutes 4, 5, 10 and closed 42 minute 1, 777 minute 8). Trace entity creation, removal and counter timing on closed 42 before interpreting small differences. Then compare hungry ticks with accessible buds and credited bites by diet against 2026. Keep open recruitment as default.

## ECO-7 living census and repeatability

Correction to ECO-6: three samples overcounted by one and two by two. Death removes Creature immediately but retains lineage, phenotype, energy and genome through decay. Filter both the reef census and the 8000-tick founding test by Creature. The latter previously counted 20 genomes against 19 living family members. No runtime rules or fixtures changed.

[New measurements](../experiments/reef/results_eco7.csv) pass the new balance assertion at all 60 minute samples. At ten minutes open populations were 300 / 300 / 20 and closed were 1 / 0 / 300. The ceiling is 300. Large changes from ECO-6 cannot be explained by corpse counts. Do not infer a balance improvement.

Repeat the closed command with REEF_MINUTES=1. First minute counts in logs/eco7_counts_1.log were 7 / 9 / 18 versus 8 / 10 / 16 in logs/eco7_repeat.log, same code and seeds. Next compare two fresh runs at identical duration, tracing the first differing tick with sorted entity observations. Inspect fixed system ordering, random streams and plant updates before changing intake or drawing conclusions about persistence. Keep open founder recruitment.

## ECO-7 tick trace

Two independent closed one-minute runs on c758621 plus diagnostic code passed all population checks. The release suite passed 213 tests with 5 ignored. Compare only runs built with the same compiler and code. Trace mode hashes sorted entity IDs, positions, optional energy and remaining food for entities with Position. It also records their count and the SimRng word offset. Equal offsets do not prove identical draws. Avoid trace mode during performance measurements.

```powershell
$env:REEF_TRACE="1"
$env:REEF_CLOSED="1"
$env:REEF_MINUTES="1"
foreach ($i in 1,2) {
    cargo test --release --locked --lib reef_trial -- --ignored --nocapture *> "logs/trace7_$i.log"
}
Remove-Item Env:REEF_TRACE
python scripts/compare_reef_trace.py logs/trace7_1.log logs/trace7_2.log
```

The comparator returned 1 for different traces and 0 for 10,800 matching self-comparison rows. First differences in this pair follow. A dash means no difference observed through tick 3,600.

| Seed | State digest | Positioned entity count | RNG word offset |
|---|---|---|---|
| 42 | 51 | 387 | 556 |
| 777 | 71 | - | - |
| 2026 | 2 | 38 | 38 |

Start with seed 2026. Inspect sorted rows around the first difference to distinguish ID order from physical changes. Compare individual systems only after identifying the affected component. These ticks describe this pair and may change on rerun. No balance changes.

## ECO-7b replay verification

The local species patch integrated in eb9fcb6 makes register_birth inspect fallback representatives in ascending species ID order. A qualifying parent still wins. The [regression test](../tests/reef_species.rs) covers two equally eligible species in opposite insertion orders, parent priority and exclusion after extinction. Different IDs can affect mate and predator memories. We did not trace every intermediate write leading to the historical position discrepancy.

Run `python scripts/verify_reef_replay.py` from the repository root for a one-minute check or append `--minutes 10` for a longer run. The [runner](../scripts/verify_reef_replay.py) compiles once and copies the library test binary for independent processes. It keeps unique logs under logs/replay-*. Exit codes are 0 for agreement, 1 for divergence and 2 for invalid evidence or build failure. Test the tooling with `python -B -m unittest discover -s scripts -p 'test_*reef*.py'`.

[Ten-minute rows](../experiments/reef/replay_eco7b.csv) omit timings because traces and concurrent work affect performance. Two runs per mode, seeds 42 / 777 / 2026, matched on all 108,000 sampled ticks and 222 non-timing summaries per mode. The isolated release executable included the species patch and pending first-90-tick entity printing. Short runs also matched. This covers the observed fields on this build, not every internal component or platform.

| Mode | Animals | Original roots | New founders | Starvation deaths |
|---|---|---|---|---|
| Open | 20 / 300 / 106 | 0 / 0 / 2 | 84 / 34 / 0 | 229 / 268 / 158 |
| Closed | 1 / 0 / 106 | 1 / 0 / 2 | 0 / 0 / 0 | 140 / 136 / 158 |

The open 777 tank hit the cap after losing all original families. Closed 777 went extinct. Both 2026 runs retained two roots without introductions. For ECO-8 compare 777 and 2026 on opportunities, voluntary attempts, successful bites and credited energy by diet. Keep open recruitment enabled by default. Test observation with identical seeds and avoid treating gross intake as stored energy.

## ECO-8 idle access

At d0a252f the effort gate still skipped opportunity checks for non-eaters. Registered families now use the same reach, diet, lock and food gates while idle, stopping before consumption. Untracked idle animals retain the early exit. Each animal counts at most one encounter per tick. The local review confirmed the gate. Tests cover tile access without effort, two reachable microbes, incompatible diet and unchanged energy against a control.

Missed attempts (an eat attempt without ingestion) are split by reserve level and rejected source in `faudit,` rows, and the replay verifier compares those rows between repeated runs. First one-minute runs (seeds 42/777/2026, 64 founding families each) show 15k-25k missed attempts per seed, with 67-93% of them below the starving threshold. Most misses had no rejected source in reach, so the animal tried to eat with nothing edible within reach. Where a source was in reach but refused, tile nutrients rejected by the diet mask dominate (3.4k-8.5k per seed), with lock-rejected buds and mask-rejected microbes far behind. Storage overflow stayed at zero for every family.

Closed one-minute trial with REEF_TRACE enabled, 64 original families per seed. The release suite passed 219 library tests with 5 ignored plus the species integration test. Compared with the isolated ECO-7b closed run, all 10,800 trace rows and 195 existing summaries matched. New faudit rows were checked separately.

| Seed | Animal ticks | Attempts | Edible encounters | Ingestions | Idle opportunities |
|---|---|---|---|---|---|
| 42 | 97557 | 56891 | 75950 | 41618 | 34332 |
| 777 | 93333 | 63923 | 63418 | 39288 | 24130 |
| 2026 | 120439 | 79414 | 98263 | 60953 | 37310 |

Idle opportunities equal encounters minus ingestion ticks under the current gates. This includes animals with adequate reserves. It does not establish why a family starved. Cross-tabulate with low reserve and food source next. A missed opportunity can coexist with an incompatible food nearby.

## Idle food by reserve

The ECO-8 missed-attempt counters describe animals trying to feed. The new idle rows cover the complementary ticks with eat effort below 0.01. [One-minute data](../experiments/reef/idle_access.csv) pools the original 64 families per seed. Columns are exclusive combinations of eligible food after reach, diet, lock and size gates. Bud includes meat. Low means below 30% of capacity. A single animal can contribute many ticks.

Closed trials recorded 83,459 low-reserve idle animal-ticks with accessible food out of 92,707 low-reserve idle ticks. Of the 83,459, 67,620 had only tile nutrients available. This points to a question about controller behavior. Compare eat output, sensor inputs and first bite by surviving versus lost family on 777 and 2026. Measure actual obtainable energy before attributing starvation to a missed opportunity. Preserve open recruitment.

The one-minute verifier matched 10,800 ticks and 579 summaries per mode across processes. Both modes also matched all sampled tick fields against a separate build of 2e4c7b7. Release tests passed (224 library tests, five ignored, plus species integration). All 13 Python reef tests passed. New idle rows carry eight normal followed by eight low-reserve counts in CSV column order. Earlier logs lack these rows and require the earlier verifier.

## ECO-10 nutrient sensor

WorldGrid stores nutrients as a fraction clamped to 0 through 1. Neural input 16 previously divided this by 100, so a reef starting at 0.65 produced 0.0065. Send the bounded fraction directly. Input layout and genome format stay unchanged. Existing brains can respond differently when running old saves. No intake, reproduction or founder thresholds changed.

[One-minute comparison](../experiments/reef/sensor_eco10.csv) uses the dd32092 control and corrected build (logs/replay-lkbd20j9 and logs/replay-ua7wbkim). Open and closed population columns include all animals. Forage columns sum the original families only. Gross energy is summed from rounded family rows. The same three seeds are paired by starting state. Their later random draws can diverge.

Closed original roots at minute one changed from 4 / 8 / 14 to 9 / 5 / 11 on seeds 42 / 777 / 2026. Total closed starvation deaths changed from 382 to 369. This does not establish improved persistence. Recheck 10 and 30 minutes with the corrected binary and measure time to first bite before tuning. Each reef_trial invocation runs all three seeds.

The corrected one-minute pairs matched all 10,800 trace rows and 579 summaries per mode. Release suite passed 225 library tests, five ignored and the species integration test. Formatting and goldens passed. No save fixtures changed.

## ECO-10 first family meal

[Matched seed results](../experiments/reef/first_bite_eco10.csv) compare dd32092 against 4f8bf55 with audit-only first ingestion timing. Each release binary ran once for 30 simulated minutes in each mode (108,000 ticks per seed, 1,296,000 total). Minute 10 is a checkpoint. Parallel runs make wall timing unsuitable for benchmarking. The cap column counts minute samples at 300 animals. Generate the table with python scripts/reef_persistence.py logs/firstmeal-nkzdki05 using the four local logs. The original build lacks first-bite telemetry. An initial suite invocation reused the archived control build and failed its asset lookup. Rebuilding the working checkout passed 226 library tests, five ignored, and species integration. Use separate Cargo targets for future control builds. Sixteen Python tests passed.

At minute 30 the corrected open runs had 300 / 300 / 47 animals, 29 / 51 / 82 new founders and zero surviving original families. The old open runs retained 0 / 1 / 1 families. Closed runs went extinct on 42 and 777 in both versions. Corrected closed 2026 had 144 living animals from root 62 versus 300 animals from two roots in the old run. These three seeds do not establish whether the sensor improves persistence.

First bite is the first ingestion by any member of an initial family, recorded in fixed simulation seconds. In each corrected mode 33 of 192 original families never fed. Among extinct families that fed, the median first bite was 0.033333 seconds in each seed. Closed 2026 root 62 first ate at 4 seconds and produced 309 offspring. Early feeding alone did not ensure survival. Compare per-animal-second gains and maintenance, movement and reproductive expenses over matched early windows. Keep immigration enabled in the default game.

## ECO-10 movement and maintenance

At 97f5bd8 plus the test observer, three closed one-minute runs (observer off, on, on) matched all 10,800 traces and 579 existing summary rows per comparison. Both observed runs returned identical [192 family budgets](../experiments/reef/first_minute_costs.csv). Formatting passed. Run the ignored release reef_trial with REEF_MINUTES=1, REEF_CLOSED=1 and REEF_BUDGET=1. Export with python scripts/reef_budget.py PATH_TO_LOG. Disable the observer for timing.

Rates below are total energy divided by pooled animal_ticks / 60. Loss and survival refer to the first minute only. Drag and maintenance are measured changes in family energy around movement and metabolism. Endowment transfers within a family, so only the 25% overhead counts as a reproductive expense here. The partial balance excludes signaling, attacks, regeneration and energy removed at death.

| Seed and cohort | Credited | Drag | Maintenance | Birth overhead | Partial balance |
|---|---:|---:|---:|---:|---:|
| 42 lost | 0.830 | 1.225 | 0.232 | 0.954 | -1.581 |
| 42 living | 0.739 | 0.368 | 0.076 | 0.140 | 0.156 |
| 777 lost | 0.780 | 1.233 | 0.250 | 0.725 | -1.428 |
| 777 living | 1.018 | 0.482 | 0.173 | 0.136 | 0.227 |
| 2026 lost | 0.690 | 1.433 | 0.271 | 0.784 | -1.798 |
| 2026 living | 0.910 | 0.464 | 0.208 | 0.169 | 0.069 |
| 2026 root 62 alone | 0.604 | 0.136 | 0.177 | 0.158 | 0.133 |

Root 62 received less than the lost cohort per animal-second but spent about a tenth as much on drag. Reproductive overhead is also lower. Exposure differs and the initial birth burst weighs heavily for short-lived families. Check the first second separately, compare size and speed cubed, and measure attempted movement against blocked tiles. Drag currently charges pre-collision velocity. Preserve current rates until those effects are separated.

## ECO-10 first-second motion

[Family rows](../experiments/reef/first_second_motion.csv) from 4d45b01 plus this test-only observer. Run the ignored release reef_trial with REEF_BUDGET=1, REEF_TRACE=1 and REEF_MINUTES=1 once per REEF_CLOSED setting. Both modes passed and each matched all 10,800 sampled ticks in the corresponding replay-ua7wbkim control. Formatting passed.

For ticks 1-60, count the original 64 families and their descendants. Sum size squared and speed cubed after buoyancy, before collision. Actual drag is the family energy difference across movement. Predicted drag sums the per-animal product times the coefficient and timestep. Resolved drag uses post-collision velocity. No velocity was clipped during this window in the chamber. This does not rule out collisions later or on natural maps.

Closed drag per animal-second, lost versus still living at 60 seconds, was 0.769 vs 0.341 on 42, 0.839 vs 0.213 on 777 and 1.013 vs 0.315 on 2026. Root 62 on 2026 spent 0.108 despite a larger mean squared size than the lost group. Its mean speed cubed was 1.50 versus 28.54. Attempted speed deserves closer study.

For each seed compare every living family against every lost family using actual_drag divided by ticks, weighting each pair equally and awarding half for ties. Living families had lower drag in 75.8%, 84.7% and 72.9% of closed pairs and 79.9%, 85.8% and 79.1% of open pairs. This is descriptive. Modes share starting animals. Reproduction changes age and size composition immediately. Record first-second reproduction and reserves before considering a drag intervention. Preserve open recruitment.

## ECO-10 family persistence matrix

Full matrix from scripts/run_eco10.ps1 on the pre-ECO-10A build (0d27ecf plus the trow observer): 10- and 30-minute open and closed trials, each run three times, all repeats identical after stripping per-process timing columns. Summarize with `python scripts/eco10_summary.py logs/eco10`. These rows extend the 30-minute [first family meal](#eco-10-first-family-meal) comparison with repeat evidence.

| Seed | Mode | Animals at 30 min | Original roots | Deepest generation | New founders |
|---|---|---:|---:|---:|---:|
| 42 | open | 300 | 0 | 21 | 90 |
| 777 | open | 300 | 0 | 23 | 34 |
| 2026 | open | 300 | 1 | 17 | 0 |
| 42 | closed | 0 | 0 | 5 | 0 |
| 777 | closed | 0 | 0 | 4 | 0 |
| 2026 | closed | 300 | 1 | 17 | 0 |

Open 42 and 777 lose every original family by minute 10 and the cap is carried by imports; closed 42 and 777 go extinct. Seed 2026 keeps one root to the cap in both modes with no introductions. At the 30-minute cap, seed 2026's families show 26,389 energy refused as overflow on 198,083 credited — the storage clamp finally bites at high density. Original maternal lineages still disappear in every open ecosystem; recruitment, not lineage survival, holds the population up.

## ECO-10A food perception

At 63c69bd the sensor cache and food perception were aligned with edible resources. `rebuild_spatial_hash` no longer indexes `Inedible` buds, so decorative leaves are invisible to perception and food memory while staying in the collision index. The plant branch of `sensor_system` now requires a non-meat entry with remaining food, and the meat branch requires remaining food, so plant-only animals no longer steer toward meat and exhausted buds no longer win the nearest-food contest. No intake, metabolism or balance rates changed.

Seven deterministic scene tests in creature_ai.rs cover a plant-only animal choosing the funded bud past a nearer leaf, an exhausted bud and meat; meat-as-plant rejection; meat-only and omnivore chemoreception (meat scent dominance is by design); leaf memory exclusion; depletion and refill tracking; and unchanged perception under emergency hunger. Before the fix the scenes reproduced every audit finding: the leaf won the food direction at 0.769, meat won it for a herbivore, the leaf entered food memory, and an exhausted bud still registered at full intensity. Golden snapshots are unaffected because the deterministic test app does not run the sensor system. The ECO-7b replay baseline predates this behavior change; re-establish it before comparing future trials to historical logs.

## ECO-10B sensor cache

Against 9644c0f both new scene tests first reproduced a stale entry after a creature became a corpse or a bud became inedible. Sensor refresh now removes entities losing Creature or FoodBud and entities gaining Inedible before refreshing eligible entries. The collision index still follows Position. Tests cover a moved corpse, despawn and replacement meat, an inedible bud becoming edible again, and removal of FoodBud while Position remains. This clears current targets. Existing learned memories still have their own decay rules.

Formatting passed, 235 library tests passed and five were ignored. One-minute process pairs in logs/replay-zf6aivq5 agreed on 10,800 tick records and 579 summaries per mode. For seeds 42, 777 and 2026, living animals were 21 / 19 / 20 open and 8 / 7 / 12 closed. Original roots were 6 / 5 / 8 in both modes. These short observations establish repeatability only. The founder pressure query still counts all FoodBud entities. Test it independently of the sensor cache and preserve continuing recruitment.

## ECO-10B founder pressure

At b916016 the founding pressure sample represents edible stock. `microbe_system` counts prey creatures against funded, non-meat, non-Inedible buds (`counts_as_founder_plant_stock`); decorative leaves, exhausted buds and meat no longer dilute the prey fraction that picks the diet threshold band. Classification consumes no randomness, so the founder RNG draw order is unchanged. Goldens pass; the deterministic world has no decoration near founding sites.

[Paired-scene evidence](../src/sim.rs): identical seeds with and without ten Inedible leaves, three exhausted buds and two meat buds around the founding microbe must produce the same diet mask. Under the old counting seed 43 founded an omnivore in the plain scene and a herbivore in the decorated scene; with the fix all five seeds 42-46 match. A unit test pins the stock classification. Reef bud telemetry still counts decorative leaves; changing it would shift CSV column semantics mid-stream, so it stays deferred. Remaining ECO-10B item: whether nutrient-eaters need a dedicated microbe sensor entry — a design decision, not a bug fix.

## ECO-10C drag recheck after the food fixes

Reran the one-minute budget observer on the post-fix build (b916016 plus a `REEF_SEEDS` override for `reef_trial`): open and closed trials on seeds 42 / 777 / 2026 with `REEF_TRACE=1`, plus seeds 7 / 99 / 31337 without trace. Export with `python scripts/eco10c_analysis.py logs/eco10c_open.log logs/eco10c_closed.log logs/eco10c_open_extra.log logs/eco10c_closed_extra.log`; family rows land in [eco10c_motion.csv](../experiments/reef/eco10c_motion.csv), [eco10c_budget.csv](../experiments/reef/eco10c_budget.csv) and [eco10c_family.csv](../experiments/reef/eco10c_family.csv) (768 rows each).

The pre-fix direction survives on all six seeds. Per-family first-second drag (60 × early_drag / early_ticks) was lower for living than lost families in 65.7%–87.9% of all living×lost pairs in every one of the 12 seed×mode comparisons (living n=5–11, lost n=53–59 per comparison). Open and closed rows agree closely because the modes share starting populations and diverge only after introductions begin.

Matching exposes the sample-size problem. Founder energy is continuous (63–135), so exact (energy, births) matching leaves 14 comparable groups and 738 unmatched families. Bucketing founder energy into 10-energy bins with exact birth counts gives 62 comparable groups: living mean drag lower in 50, higher in 12, with 451 families still unmatched — most groups contain only lost families because survival is 5–11 of 64 per seed×mode. Report the bin width with any matched figure.

Minute budgets point at intake, not drag, as the primary survival difference: living families credited 39–105 energy per family-minute versus 12–20 for lost families, with similar drag totals and higher maintenance (they grow larger). Endowed and overhead are similar across cohorts. Matching on credited intake (20-energy bins) instead of founder energy gives 39 comparable groups with living mean drag lower in 36 and higher in 3, so the drag association is not just an intake proxy. This remains descriptive: no causal claim, small living cohorts, and drag is measured over one second while survival spans a minute.

The family rows now also carry living generation and rejected-birth counters (`rejected_energy`, `rejected_crowded` — creature-ticks a family mother spent below the endowment gate or blocked by personal space; a mother below the gate counts every tick). Across all twelve seed×mode runs, energy-gated rejections dominate crowding roughly 10:1 (69k–107k versus 3k–14k creature-ticks per seed-minute), consistent with intake, not space, limiting reproduction. Maximum living generation after one minute is 1–3. These columns are additive; earlier logs simply lack them.

## Early exposure and intake rates

Correction to the preceding intake interpretation. Families that die early have fewer opportunities to feed. Minute totals confound intake rate with time alive, and matching on births accumulated through minute one also conditions on survival. Reanalysis at 5afc541 uses [the existing 768 family records](../experiments/reef/eco10c_budget.csv). Run python scripts/reef_early_matching.py to reproduce [the table](../experiments/reef/early_matching.csv). No runtime changes.

Within each seed and mode, compare initial families alive at 60 seconds against lost families with exactly the same first-second animal-ticks and the same founder energy bin. Lower first-second drag wins with half credit for ties. At bin width 10, living families had lower drag in 128/168 closed pairs and 120/145 open pairs. Unmatched families numbered 203/384 closed and 231/384 open. Widths 5 and 20 gave 64/87 and 249/328 closed, 62/75 and 233/289 open. Exposure is a proxy for family size, not a birth count. Pairs reuse families and the modes share initial conditions.

Across all families per cohort, divide credited intake by total animal-seconds. Living families received more per animal-second in only four of six closed and three of six open comparisons. In closed seed 31337 the rates were 0.524 living versus 1.046 lost. Evidence does not establish intake as the primary explanation. Next freeze reproductive charges, birth counts and reserves at tick 60 before matching. Keep rates unchanged and preserve open introductions.

## ECO-10C first-second reserves

On 7787cf3, six seeds ran for 3,600 fixed ticks each with introductions enabled and disabled. The isolated observer summed current energy across living family members after update 60. It recorded actual maternal debits at the payment site, promised energy before any newborn cap, and energy delivered to newborns. Only the overhead and any undelivered amount leave the family through this transaction. The code uses 25% overhead despite a stale 50% comment.

Compare a family still alive at 60 seconds with a lost family from the same seed and mode, matching exact births by tick 60 and founder energy in 10-unit bins. Half credit for ties. Families can appear in multiple pairs and modes share founders. Reserves include the effects of early deaths and feeding.

All 768 initial-family observations matched the archived motion table on exposure, drag within 1e-7 and final living count. No family had a promised-minus-delivered gap above 0.0001.

| Living family had | Closed (191 pairs) | Open (164 pairs) |
|---|---:|---:|
| Higher total reserves | 155 | 138 |
| Lower drag per animal-tick | 139 | 131 |
| More credited intake | 109.5 | 84.5 |
| Lower maternal debit | 103.5 | 83.5 |

182 of 384 closed and 215 of 384 open families lacked a match. With 5-unit bins, higher reserves scored 83/97 closed and 73/84 open. With 20-unit bins the scores were 293/383 and 267/340. Lower maternal spending alone showed little separation. Closed seed 42 root 1 retained 54.46 units versus 89.63 expected from founder energy plus credits less overhead, drag and maintenance. The 35.17 difference includes costs outside this observer.

Next reconcile the residual using actual attack, signal, regeneration and death costs. Start with closed seed 42 root 1, then check all seeds. Account for energy removed from the living population separately from energy transferred to carcasses. Keep founder arrivals and balance rates unchanged.

### Reproduction steps

Copy the scripts and Rust snippet from [the experiment folder](../experiments/reef/early/) into a fresh scratch directory. From the repository run `git archive --format=zip --output=<absolute-scratch-path>/source.zip 7787cf3`. In scratch run these PowerShell commands with Python 3.10+ and a separate Cargo target.

```powershell
python -m zipfile -e source.zip trial
python inject.py
Set-Location trial
$env:REEF_TRACE='1'
$env:REEF_MINUTES='1'
$env:REEF_BUDGET='1'
$env:REEF_SEEDS='42,777,2026,7,99,31337'
foreach ($mode in 1,0) {
    $env:REEF_CLOSED="$mode"
    cargo test --release --offline --locked --lib reef_trial -- --ignored --nocapture *> "../early_$mode.log"
    if ($LASTEXITCODE) { throw "Trial failed" }
}
Set-Location ..
python analyze.py
```

## ECO-10C living energy reconciliation

The missing 35.17 units in seed 42 root 1 came from seven neural hits costing 35 and regeneration costing 0.17353. All seven hits were in range. At tick 60 the largest absolute residual across 768 initial-family records was below 0.00035 units. All 43,200 per-tick trace rows matched the previous runs. This is a living-reserve check only.

For each family, start with founder energy plus credited food and newborn energy. Subtract maternal charges, drag, maintenance, signals, neural hits, charged strikes, regeneration and signed reserves removed at death. Compare with measured living reserves. Signed removal includes negative balances at starvation. Keep corpse potential separate because positive remaining energy becomes at least 15 or four times that energy, whichever is greater. Meat release has separate timing and population limits. This experiment does not measure subsequent consumption.

Each mode had the same first-second totals over six seeds. Neural attacks cost 8,870, signaling 5,599, charged strikes 272 and regeneration 59.51. Net reserves removed were 254.53 and corpse potential was 1,288.46. Using the previous 10-unit matches, surviving families spent less per animal-tick on neural hits in 97 of 191 closed comparisons (68 ties) and 88 of 164 open comparisons (63 ties). These associations cannot establish which behavior caused extinction.

Neural reach is the priority. Of 1,774 first-second neural hits in each mode, 1,763 exceeded the declared 25-unit radius. Counts by seed were 347/354 (42), 300/300 (777), 237/240 (2026), 231/231 (7), 267/267 (99) and 381/382 (31337). SpatialHash::query_nearby_to_vec returns entire buckets. The neural attack loop accepted the first living candidate without checking squared distance. A neural action threshold is independent of cooldown. Leave diet and cooldown changes for separate experiments.

To reproduce, follow the first-second reserves recipe through analyze.py. Keep both early logs and reserves.csv. Run ledger.py then distance.py from scratch using the same extracted trial. Repeat both release runs with ledger_ in place of early_ in the log names. Return to scratch and run reconcile.py with assertions enabled. The [ledger](../experiments/reef/early/ledger.csv) joins reserves.csv on mode, seed and root. The observer changes system access for measurement, so these timings are unsuitable for benchmarking.

## ECO-10C neural reach

Neural strikes now skip candidates beyond 25 units before dealing damage or charging energy. A regression test put a target at (24,8) in the same bucket. Before the fix health fell from 192 to 186. After the fix health and attacker energy stayed unchanged. A second target at (24,7) was hit at exactly 25 units and cost five energy. The isolated release library suite passed 238 tests with five ignored, including a passing golden regression. Both modes of the ignored reef trial then passed separately.

[Paired results](../experiments/reef/early/reach.csv) use the previous six seeds and one-minute recipe. Compare early (7787cf3 with the first-second observer) to fixed (same base with only the creature_ai.rs change, no observer). Use the reef rows and sum family rows for the 64 initial roots per seed. Family columns include descendants. No founder or feeding rules changed.

| Six-seed total | Closed before | Closed after | Open before | Open after |
|---|---:|---:|---:|---:|
| Initial roots still represented out of 384 | 46 | 60 | 42 | 60 |
| Living members of initial families | 59 | 76 | 48 | 75 |
| Starvation deaths in initial families | 744 | 743 | 751 | 744 |
| Combat deaths in initial families | 10 | 0 | 10 | 0 |
| New founders | 0 | 0 | 138 | 67 |

Closed seeds 7 and 99 lost ground. Open seed 7 was unchanged. Every fixed open run ended with 20 animals, masking variation in surviving roots. Check whether population feedback explains fewer arrivals. Next compare ten minutes per seed and mode, including starvation per animal-minute and time to first successful meal. Verify whether combat occurs over longer windows before tuning aggression.

## ECO-10C ten-minute persistence

On the desktop reef trial at 44873b0, only 8 of 384 original roots persisted for ten minutes with microbial founding enabled. Of 171 living animals, 23 belonged to these initial families. The other 148 came from later founders or their descendants. Seed 777 had 23 animals but no original roots. Keep both the arrival stream and the original-root counts visible.

| Across six seeds | Closed | Open |
|---|---:|---:|
| New microbial founders | 0 | 386 |
| Initial roots at minutes 1 / 7 / 8 / 10 | 60 / 26 / 6 / 6 | 60 / 22 / 8 / 8 |
| Living initial-family members at minute 10 | 141 | 23 |
| Initial-family starvation deaths per animal-minute in minute 1 | 3.828 | 3.834 |
| Same rate over minutes 2 through 10 | 0.187 | 0.299 |
| Initial-family births after minute 1 | 210 | 72 |
| Combat deaths across all animals | 0 | 0 |

Rates pool deaths over observed animal-ticks divided by 3,600. Multiple generations can die within one minute. Composition changes sharply over time. All twelve runs had a median first ingestion among feeding initial families of 0.017 to 0.033 seconds. In each mode 325 roots fed, including 274 by second one. This is the first ingestion by any family member. A bite can be tiny.

**The largest late loss coincides with the 450-second age limit.** All 20 closed and 13 of 14 open roots lost during minute eight ended at 450.1 seconds and recorded an age death. The remaining open case was seed 42 root 34 at 429 seconds. Every lost family fed during the first minute and again later. After minute one, the 20 closed families recorded 513,953 energy rejections and two births over 513,955 animal-ticks. The 14 open families recorded 361,740 energy rejections and one birth over 361,741 ticks. Neither group recorded a crowding rejection in this interval. Rejections are repeated gate checks, not independent mating attempts.

**Seed 2026 dominates the totals.** Closed root 62 reached 135 living animals at generation 15, with 17,895.11 units from tiles. In open mode it had one living animal at generation 2 and 379.50 units from tiles. These are cumulative family intakes, sensitive to family size. Closed seeds 42, 777 and 31337 went extinct. Opening introductions changes RNG consumption and competition. The divergence cannot isolate a causal effect of founders.

The chamber uses a 300-animal reproduction cap, nutrient regeneration of 0.018 per second, and an introduction gate below 20 creatures per biome with a fivefold boost below ten globally. This gate can mask losses. Mean update times per run ranged from 468 to 693 microseconds, with a worst minute p95 of 2,929 microseconds. These are instrumented headless runs on a shared machine. No renderer performance claims.

**Next experiment.** In a disposable archive, sample the mother's current energy, maximum, required payment, intake by source and realized expenses every 60 ticks at the reproduction gate. Track individual IDs within roots. Compare seed 42 roots 15 and 34 with seed 2026 root 62 across both modes. Measure time spent near the threshold versus persistent deficits, then check all six seeds. Test whether a family can replace aging adults before tuning lifespan, birth costs or food rates. Verify close-range combat separately.

### Repeating the ten-minute comparison

Use an isolated archive of 44873b0. Run from its root in PowerShell with a fresh logs directory. Copy [persistence.py](../experiments/reef/persistence/persistence.py) into that directory first. The original one-minute runs used REEF_TRACE=1. The ten-minute runs omitted tracing. The script checks matching first-minute outcomes except timings, plus family accounting, exposure and extinction counts. Run Python with assertions enabled.

```powershell
$env:REEF_SEEDS='42,777,2026,7,99,31337'
$env:REEF_BUDGET='1'
foreach ($minutes in 1,10) {
    $env:REEF_MINUTES="$minutes"
    if ($minutes -eq 1) { $env:REEF_TRACE='1'; $prefix='fixed' }
    else { $env:REEF_TRACE=$null; $prefix='ten' }
    foreach ($mode in 1,0) {
        $env:REEF_CLOSED="$mode"
        cargo test --release --offline --locked --lib reef_trial -- --ignored --nocapture *> "logs/${prefix}_$mode.log"
        if ($LASTEXITCODE) { throw "Reef trial failed" }
    }
}
python logs/persistence.py logs
```

[Seed totals](../experiments/reef/persistence/persistence.csv) use all animals for animals, arrivals and all_ fields. Other biological columns refer to initial families. [Living roots](../experiments/reef/persistence/living_roots.csv) give cumulative diet and maximum living generation. [Minute-eight losses](../experiments/reef/persistence/minute8_losses.csv) use later_ for differences from minute one to extinction. Family and budget totals use the precision of the printed logs.

## ECO-10C individual payment gaps

Across six seeds, 17 of 20 closed and 12 of 14 open families lost in minute eight never reached 90% of a birth payment in the measured windows. All six closed and eight open roots surviving ten minutes crossed 90%. These groups share starting conditions across modes. A small discount on reproduction would still leave most of the late losses short at their observed reserves.

| Minute-eight losses | Closed | Open |
|---|---:|---:|
| Individual windows | 28 | 19 |
| Reproduction checks | 475,740 | 335,760 |
| At least 90% funded | 1,883 | 458 |
| Fully funded | 2 | 1 |
| Credited food | 5,967.58 | 3,762.50 |
| Inferred non-birth expense | 5,871.80 | 3,744.10 |

Seed 42 root 34 began second 60 with 40.10 against a cost of 71.61 in both modes. Over the next 360 seconds it received 152.47 closed and 151.95 open, but spent 184.50 and 187.63 respectively. It reached second 420 with 8.07 and 4.42. Root 15 reached full funding once closed and four times open. Seed 2026 root 62 had 67 measured individuals closed versus four open. Counts reflect different exposure and can include repeated crowding checks.

All twelve ten-minute trials reproduced the previous biological summaries. No balance changes. Next measure eligible tile ticks, skipped meals, intake efficiency, and separate signal, movement and maintenance debits on the same individuals. Begin with seed 42 root 34. Check whether low reserves enable food outside the inherited diet that becomes inaccessible again as reserves recover. Compare root 15 and seed 2026 root 62 before considering changes.

The [individual windows](../experiments/reef/persistence/gate_windows.csv) span seconds 60 through 420 before the first founder age limit. Each row follows one entity within a seed, mode and initial root. Entity IDs are local to the run. Include animals with at least two consecutive one-second snapshots. Exclude partial seconds at birth or death. This favors longer-lived animals. The minute8 group contains roots ending during (420,480] seconds. The alive group still had members at second 600. These outcomes are retrospective.

The observer records reserves immediately before payment. Cost is maximum energy times maternal investment times 1.25. Near counts checks at or above 90% of cost, including affordable checks. These are per-tick counts between samples. Peak fraction uses only one-second snapshots and can miss a brief crossing. Credit measures intake after storage limits. Source columns are gross. Expense is inferred from opening reserves plus credits less maternal payments and closing reserves. The first endpoint includes its meal but precedes its payment, so credit covers (start,end] and payment covers [start,end). Repeated checks are correlated.

### Reproduce individual windows

Use a fresh scratch directory containing [gate_probe.py](../experiments/reef/persistence/gate_probe.py), [gate_windows.py](../experiments/reef/persistence/gate_windows.py) and an archive of 44873b0 named source.zip. Run the following in PowerShell. The script checks the baseline against the instrumented run for every printed family, budget, forage audit and minute summary except timings. No simulation settings changed between passes.

```powershell
python -m zipfile -e source.zip trial
$env:REEF_SEEDS='42,777,2026,7,99,31337'
$env:REEF_MINUTES='10'
$env:REEF_BUDGET='1'
$env:REEF_TRACE=$null
foreach ($prefix in 'ten','probe') {
    if ($prefix -eq 'probe') {
        python gate_probe.py
        if ($LASTEXITCODE) { throw "Instrumentation failed" }
    }
    foreach ($mode in 1,0) {
        $env:REEF_CLOSED="$mode"
        cargo test --manifest-path trial/Cargo.toml --release --offline --locked --lib reef_trial -- --ignored --nocapture *> "${prefix}_$mode.log"
        if ($LASTEXITCODE) { throw "Trial failed" }
    }
}
python gate_windows.py .
```

## ECO-10C tile access and expenses

All twelve ten-minute replays matched the previous biological summaries and 289 individual windows. For families lost during minute eight, the inherited nutrient restriction blocked only 346 stocked ticks closed and zero open. Emergency feeding occurred for 134 ticks closed and zero open. Diet specialization blocked none. A broad relaxation of dietary rules has little support here.

| Families lost in minute eight | Closed | Open |
|---|---:|---:|
| Eligible tile ticks | 284,998 | 219,450 |
| Eligible but idle | 76,793 | 75,873 |
| Gross tile energy per unit of neutral intake | 1.27 | 1.27 |
| Movement / maintenance | 1,379 / 1,033 | 874 / 569 |
| Signaling / all non-birth costs | 2,396 / 5,872 | 1,514 / 3,744 |
| Other costs | 1,064 | 788 |

Signaling was the largest expense category in 8 of 20 closed and 5 of 14 open roots lost in minute eight. Pooled costs reflect differing amounts of time alive. Individual cases show why one global change would be hard to interpret.

- Seed 42 root 34 had eligible tile nutrients on all 21,600 observed ticks per mode. It ate on 4,983 closed and 4,902 open ticks. Maintenance cost about 123.5 per mode, with zero signal cost. Inspect the neural eating output and mouth scaling before changing nutrient regeneration.
- Seed 42 root 15 ate on 15,358 of 17,017 eligible ticks closed and 25,290 of 28,487 open. Signal costs were 102.5 closed and 15 open over unequal exposure. Inspect signal frequency relative to intake.
- Seed 2026 root 62 ate on 104,534 of 183,319 eligible ticks closed and 4,191 of 15,991 open. The expanding closed family had 67 measured individuals versus four open. Changes in descendants and their locations confound the comparison.

**Next correctness check.** Both acquisition loops in sim.rs attack_system accept candidates from whole spatial buckets without confirming the 20-unit range. The strike checks distance after charging eight energy. This is separate from the corrected neural attack. Seed 42 root 45 had 344 units of residual expense in each mode, consistent with 43 charges but not proof. In an isolated archive count out-of-range starts, hits, misses and actual debits. Reproduce with a distant candidate before a reachable target, include the exact boundary and critical hunger, and keep the cost when a valid target escapes. Compare six seeds both ways before adjusting balance. Preserve ongoing edits in the shared sim.rs.

### How to read the measurements

Use [access_windows.csv](../experiments/reef/persistence/access_windows.csv) with gate_windows.csv on mode, seed, root and entity. Both cover complete one-second intervals between seconds 60 and 420. Only initial families are instrumented. A stocked tick means the current tile had more than 0.01 nutrients. Masked means the inherited diet excluded nutrients and reserves were at least 10% of maximum. Emergency means the diet excluded nutrients but reserves were below 10%, allowing uptake at 0.1 efficiency. Locked counts other diet specialization exclusions. Eligible ticks split between eating and idle ticks, where eating effort was below 0.01. An idle tick can reflect evolved behavior.

Neutral is the energy from actual tile drain at unit efficiency. Divide gross tile intake by neutral for the effective multiplier when positive. Idle_neutral values sum the possible single-tick drain on idle ticks at unit efficiency. They reuse unchanged stock and cannot be interpreted as recoverable energy. Drag and maintenance measure actual energy changes around movement and metabolism. Signal sums the 0.5 cost of emissions. Other_cost subtracts these from inferred non-birth expense, leaving attacks, healing and rounding.

To repeat, complete the individual windows recipe on the disposable archive. Keep gate_windows.csv and the ten logs. From scratch run [access_probe.py](../experiments/reef/persistence/access_probe.py) once on the instrumented trial, then rerun both modes with the same budget, minutes and seeds and prefix access. Run [access_windows.py](../experiments/reef/persistence/access_windows.py) with argument . beside gate_windows.py. Leave Python assertions enabled. The comparison checks biological summaries against the unmodified trial and exposure and cumulative changes against the individual windows. Timing is excluded.

## ECO-10C charged attack reach

The charged attack used a whole spatial bucket for acquisition and checked reach only at impact. Of 4,164 starts across both modes, 4,073 began outside 20 units. Nine distant starts eventually hit. The fix checks distance before charging, keeps the eight-unit payment when prey escapes, and removes a redundant search. The first pass already allows same-species targets during critical hunger. The regression failed before the change at distance 20.6155. It now covers that case, a later candidate exactly 20 units away, critical hunger, a hit and a paid miss.

[Six paired seeds](../experiments/reef/persistence/charged_reach.csv) ran for ten minutes each in both modes. Starts can outnumber debits because charges can be interrupted by death or the run ending. Hits count successful strike events, not kills.

| Totals | Closed before | Closed fixed | Open before | Open fixed |
|---|---:|---:|---:|---:|
| Out-of-range starts / starts | 1758/1775 | 0/2206 | 2315/2389 | 0/3026 |
| Energy paid on distant starts | 13384 | 0 | 17712 | 0 |
| Hits / paid misses | 13/1676 | 1476/674 | 55/2229 | 2131/839 |
| Original roots at minute ten out of 384 | 6 | 30 | 8 | 25 |
| Initial-family starvation deaths | 863 | 1764 | 846 | 1758 |
| Same deaths per animal-minute | 1.032 | 0.480 | 1.581 | 0.489 |
| Microbial founders | 0 | 0 | 386 | 61 |
| Minute samples at or above 300 animals out of 60 | 0 | 6 | 0 | 8 |

Population and total deaths rose. Exposure-normalized starvation fell in 11 of 12 comparisons, with closed seed 2026 the exception. Open seeds 42 and 7 each ended with 300 animals and zero new founders. Open seed 2026 also reached 300, but only one living animal belonged to the original families. The 20-per-biome introduction threshold and 300-animal reproduction cap remain unchanged. The new data supersede earlier balance estimates. Avoid extrapolating the old signal burden to these populations.

Next measure time blocked by the biome threshold, nutrient-qualified microbes, attempted and successful arrivals, and reproduction cap occupancy. Compare open seeds 42, 7 and 2026 to 31337. Separate later founders and their descendants from initial roots. Check whether occupied regions suppress colonization of empty patches before changing founding policy. Recheck eating and signaling on the corrected baseline.

### Repeat the charged attack trials

Use two disposable archives, e6b96bc and the commit introducing this section. For each, put the extracted tree under trial beside [charge_probe.py](../experiments/reef/persistence/charge_probe.py). Use the individual windows recipe with REEF_BUDGET=1 and tracing off. Run the baseline without instrumentation for ten_1.log and ten_0.log on e6b96bc. Apply charge_probe.py once to each fresh archive and run the same two modes with prefixes before_charge and after_charge respectively. Collect all six logs alongside [charged_reach.py](../experiments/reef/persistence/charged_reach.py), gate_windows.py and persistence.py. Run python charged_reach.py . with assertions enabled. Pre-fix biological summaries must match the uninstrumented runs. Post-fix starts must all be in range. These headless timings include event logging and are unsuitable for performance comparisons.

## ECO-10C microbial founding opportunities

In six open ten-minute replays the biome threshold excluded 39,576,464 of 39,630,482 energy-qualified microbe-ticks (99.86%). At least one microbe was eligible on just 484 of 216,000 simulation ticks. All 61 successful rolls produced founders. The reproduction cap was active on 24,421 ticks, so it cannot explain the scarcity of founding opportunities. Biological summaries matched the previous charged-attack runs for all twelve trials. No rules changed.

| Open seed | Eligible ticks | Reproduction cap ticks | Founders | Initial-family animals at end | Later-family animals at end |
|---|---:|---:|---:|---:|---:|
| 42 | 0 | 10539 | 0 | 300 | 0 |
| 777 | 95 | 0 | 16 | 9 | 25 |
| 2026 | 38 | 6403 | 3 | 1 | 299 |
| 7 | 0 | 7479 | 0 | 300 | 0 |
| 99 | 19 | 0 | 2 | 42 | 0 |
| 31337 | 332 | 0 | 40 | 6 | 14 |

Even below 300 animals, 19,308,151 blocked microbe-ticks occurred in empty 24 by 24 squares. At least 18,897,028 of those also had tile nutrients at or above 0.5. This lower bound sums max(0, rich + empty24 - room) separately by seed, patch and type. The counts include repeated observations. Removing the gate outright could release a large burst. Seed 2026 shows how just three arrivals can dominate.

**Next experiment.** On a disposable copy, preserve normal founding and test a supplemental, rate-limited path only for charged microbes excluded by the biome threshold. Start with one candidate per simulated minute per world from nutrient-rich locations with no nearby animal. Verify actual distance before placement, use deterministic selection, recheck space and available population slots including pending arrivals, and consume the source only on successful placement. Keep the closed control identical. Compare the six seeds against d4b24b0 for original-root survival, newcomer descendants, regional occupancy, starvation per animal-minute, cap pressure and update time. Treat radius and frequency as experimental choices. Recheck feeding and signaling after choosing the founding policy.

### Reading the founding counts

The [seed table](../experiments/reef/persistence/supply.csv) and [patch table](../experiments/reef/persistence/supply_patches.csv) count exposure, not unique microbes. One microbe can contribute every tick. The 120 by 120 reef is partitioned into aligned squares. Coordinates x and y are zero-based 12-tile block indices. nutrient_type distinguishes nutrient consumers from photosynthetic microbes. A charged microbe has at least 30 stored energy after any clone payment. The tile is the pre-movement origin used by the existing biome test.

Blocked means at least 20 animals across the entire biome. Eligible counts the remaining charged microbe-ticks even in the closed control where introductions are disabled. Room counts blocked microbe-ticks with fewer than 300 animals at the microbial phase. Empty12 and empty24 are subsets of room with no animal in the corresponding aligned square. Rich is a separate subset of room with at least 0.5 tile nutrients after uptake. Square boundaries ignore neighbors just across an edge. Empty squares do not guarantee valid collider placement.

Draws are successful random rolls before placement. Solid and no_fit count placement failures. Arrived counts consumed microbes that became animals. Later_living includes arrivals and their descendants. The ticks_with columns count simulation ticks with at least one such microbe and can overlap. Cap_ticks measures actual early returns at the reproduction phase, before deaths and founding. Closed eligibility is descriptive only. These runs leave microbial replenishment and the nutrient debit unchanged.

### Repeating the supply audit

Follow the charged reach recipe on d4b24b0 to obtain after_charge_1.log and after_charge_0.log. On another clean copy of that commit under trial run [supply_probe.py](../experiments/reef/persistence/supply_probe.py) from the parent. Use only the 120 by 120 reef_trial with REEF_BUDGET=1, ten minutes, the same six seeds and modes, and prefix supply. Run python supply.py . with [supply.py](../experiments/reef/persistence/supply.py), gate_windows.py and persistence.py beside all four logs. Leave assertions enabled. This is a diagnostic archive only. Counters use fixed arrays sized for this chamber.

## ECO-10C local founding pilot

In six ten-minute open runs, the pilot added 52 founders across all six seeds. Seeds 42 and 7 previously had no arrivals. They gained seven and six respectively. At minute ten, one supplementary family remained in each of those two seeds, with 52 animals in seed 42 and one in seed 7. The default game is unchanged.

| Across six seeds | Normal open | Local pilot | Closed |
|---|---:|---:|---:|
| Ordinary / supplementary founders | 61 / 0 | 93 / 52 | 0 / 0 |
| Initial roots at minute ten | 25 | 25 | 30 |
| Animals from initial roots | 658 | 590 | 685 |
| Animals from later roots | 338 | 132 | 0 |
| Occupied regions at minute ten, summed | 159 | 198 | 121 |
| Reproduction cap ticks out of 216,000 | 24,421 | 26,076 | 18,018 |
| Initial-family starvation deaths per animal-minute | 0.489 | 0.512 | 0.480 |
| Mean update time in microseconds | 483 | 460 | 451 |

Fifteen supplementary families had 93 living animals at minute ten. Comparing at equal ages, 33/52 were represented after 30 seconds, 21/48 after 90, 16/43 after 150 and 10/35 after 270. Denominators count only arrivals with enough follow-up. Final regional coverage increased in five seeds. Initial roots rose from one to three in 2026 but fell from six to four in 99. Seed 2026 went from 299 ordinary-founder animals to 14, explaining much of the population swing. Added genome draws change the subsequent random sequence. The runs do not isolate competition from randomness or establish a speedup. All six control and six closed runs reproduced the earlier biological summaries.

**Decision.** Keep the pilot experimental. Compare 60 and 120 second intervals on at least twelve paired seeds, including the existing six. Report equal-age persistence, territory, starvation, cap time and per-seed variation. Replace low-ID selection with deterministic ranked sampling keyed by seed and pulse. Check placement failure, simultaneous ordinary arrivals and save/restore before any desktop integration. The experimental clock is not saved.

The probe runs at seconds 30, 90 and every 60 seconds thereafter. It considers only microbes already excluded by the 20-animal biome rule, with at least 30 stored energy after clone costs, a nutrient fraction of at least 0.5, and no animal within 150 world units. It uses actual distances at both the source and the final candidate position. It checks the usual collider placement, accounts for pending normal founders and consumes the microbe only on successful placement. It retains the existing diet and genome draws. It chooses at most one candidate by sorting entity IDs and indexing by elapsed whole minutes modulo candidate count. This deterministic choice can favor low IDs. The scan is intended for isolated measurement only.

[Per-seed results](../experiments/reef/persistence/local_founding.csv) separate initial imports, ordinary founders and supplementary founders by lineage root. Animals include descendants. The [arrival table](../experiments/reef/persistence/local_arrivals.csv) gives the live family count at each minute boundary. Zero before arrival is expected. Earlier arrivals face more time at risk. Occupied samples sum the number of distinct 12 by 12 tile regions containing animals at each minute boundary. Cap ticks count reproduction returning early at 300 animals. Timing covers instrumented headless updates, excludes the minute-end census and can vary with background load.

### Repeat the local pilot

In a fresh scratch directory extract d4b24b0 into trial. Copy [local_probe.py](../experiments/reef/persistence/local_probe.py), [local_founding.py](../experiments/reef/persistence/local_founding.py), persistence.py and gate_windows.py beside trial. Include the two after_charge logs from the charged reach recipe. Run the following from scratch in PowerShell. Assertions check the open baseline and closed control against prior biological summaries, the arrival ceiling and the final population split.

```powershell
python local_probe.py
if ($LASTEXITCODE) { throw "Probe insertion failed" }
$env:REEF_SEEDS='42,777,2026,7,99,31337'
$env:REEF_MINUTES='10'
$env:REEF_BUDGET='1'
$env:REEF_TRACE=$null
foreach ($v in 'control','local','closed') {
    $env:REEF_LOCAL=if ($v -eq 'control') {'0'} else {'1'}
    $env:REEF_CLOSED=if ($v -eq 'closed') {'1'} else {'0'}
    cargo test --manifest-path trial/Cargo.toml --release --offline --locked --lib reef_trial -- --ignored --nocapture *> "patch_$v.log"
    if ($LASTEXITCODE) { throw "Trial failed" }
}
python local_founding.py .
```

## ECO-10C founding intervals

**Keep both intervals experimental.** The 60-second variant retained 87 total roots versus 70 in normal open runs, but fewer original roots survived in seven of twelve seeds. The 120-second variant retained 75 total roots and spent less time at the population cap. Neither consistently improved persistence of original families.

| Twelve ten-minute runs per condition | Normal open | 60 s | 120 s | Closed |
|---|---:|---:|---:|---:|
| Ordinary founders / additional founders | 153 / 0 | 131 / 108 | 125 / 57 | 0 / 0 |
| Original roots of 768 still represented | 39 | 36 | 32 | 45 |
| Surviving ordinary / additional roots | 31 / 0 | 27 / 24 | 26 / 17 | 0 / 0 |
| Final occupied 12 by 12 regions, summed | 291 | 389 | 252 | 209 |
| Reproduction cap ticks of 432,000 | 41,626 | 40,950 | 23,228 | 30,569 |
| Initial-family starvation deaths per animal-minute | 0.441 | 0.460 | 0.424 | 0.428 |
| Mean update microseconds | 626 | 620 | 600 | 597 |

At 90 seconds after arrival, 46/101 extra roots persisted at the faster interval and 26/57 at the slower interval. At 270 seconds the counts were 24/71 and 14/36. Only arrivals with sufficient follow-up enter each denominator. Seed 42 accounts for 147 of the 169 animals from extra roots in the slower variant. At the faster interval, seeds 1024 and 4099 account for 83 of the 98 additional occupied regions versus normal open. Seed 1024 had no surviving extra roots. Coverage alone cannot establish colonization by newcomers. Changes to shared random draws affect later evolution.

The faster interval reduced the initial-family starvation rate in eight seeds even though its pooled rate rose. Pooled rates weight by animal-ticks. The median paired change was -0.063 deaths per animal-minute. Four concurrent headless runs shared one machine, so these timings do not establish a speedup.

**Next experiment.** Compare the ranked 60-second variant against a version that skips a pulse if an ordinary founder arrived in the preceding minute. Keep a normal open baseline and closed control. Attribute region occupancy to initial, ordinary and supplementary roots, including overlap. Measure the original-family tradeoff and equal-age survival across the same seeds. Test simultaneous arrivals, failed placement and save/restore before changing desktop rules.

### Repeating the interval comparison

The [seed results](../experiments/reef/persistence/interval_results.csv) and [arrival follow-up](../experiments/reef/persistence/interval_arrivals.csv) come from d4b24b0. Blank age cells indicate insufficient follow-up. Base is normal open, fast is 60 seconds, slow is 120 seconds. Both start at second 30 and use the same ranked choice at common pulses. Ranking depends on world seed, tick and entity ID. It does not advance the simulation RNG. Unlike the earlier pilot this avoids always selecting a low ID. Actual successful founding still uses normal genome draws.

Extract the clean archive into trial under scratch. Copy the Python files from the persistence experiment directory into scratch along with patch_control.log and patch_closed.log from the earlier local pilot. Run the following in order with assertions enabled.

```powershell
python local_probe.py
python interval_probe.py
python interval_run.py
python interval_analysis.py .
```

The runner builds a release test executable offline and launches four copies with different environment settings. The analysis checks the earlier six seeds in both controls, equal first-minute biological summaries between intervals for all twelve seeds, no supplementary arrivals in controls, scheduled arrival times, slot counts at admission, and reconciliation of living family counts. No desktop files or saves are needed for the experiment.

## ECO-10C founding after a quiet minute

**Advance the quiet-minute rule to integration testing.** Across twelve ten-minute seeds it retained 24 supplementary families, the same as the unrestricted 60-second pilot, with 85 introductions instead of 108. The game still uses its original rules. This experiment does not establish a reliable improvement in original-family survival.

Each world checks once a minute starting at second 30. The gap variant skips a check if an ordinary microbial founder succeeded during the preceding 3,600 fixed ticks. A same-tick ordinary success also vetoes the supplement before consumption. The first check sees only 30 seconds of history. The rule is global. It uses the previous experiment's ranked candidate selection, nutrient requirement, placement and 150-unit clearance. The closed control admits no founders.

| Across twelve seeds | Normal open | Every minute | Quiet minute | Closed |
|---|---:|---:|---:|---:|
| Ordinary / supplemental arrivals | 153 / 0 | 131 / 108 | 143 / 85 | 0 / 0 |
| Original roots still represented out of 768 | 39 | 36 | 40 | 45 |
| Ordinary / supplemental roots still represented | 31 / 0 | 27 / 24 | 26 / 24 | 0 / 0 |
| All surviving roots | 70 | 87 | 90 | 45 |
| Occupied regions at minute ten | 291 | 389 | 336 | 209 |
| Regions occupied only by supplemental families | 0 | 36 | 33 | 0 |
| Initial-family starvation deaths per animal-minute | 0.441 | 0.460 | 0.458 | 0.428 |
| Reproduction cap ticks | 41626 | 40950 | 32992 | 30569 |
| Mean update microseconds | 625 | 617 | 608 | 595 |

Relative to normal open runs, the gap variant increased total surviving roots in eight seeds and decreased them in two. Original roots increased in four and decreased in five. The starvation rate increased in six and fell in six. Only one seed accounted for the reduction in cap time relative to unrestricted pulses. Concurrent headless runs share hardware and include diagnostic work. Timing differences do not establish a speedup.

At minute ten, supplemental families occupied 39 regions in the gap runs. They shared six with initial families and none with ordinary newcomers. A region is a 12 by 12 tile square. One snapshot does not demonstrate continuous occupation or show whether the same square would have been empty without intervention. Seed 42 contributed 37 of 64 living supplemental animals. Changes to shared simulation RNG after successful founding can alter other families.

At age 90 seconds, 36/78 gap and 46/101 unrestricted supplemental families remained. At age 270 seconds the counts were 17/49 and 24/71. Only cohorts with sufficient follow-up enter each denominator. Additional arrivals are aligned with minute censuses at those ages. Ordinary arrivals use the next whole-minute census at or after the indicated age.

**Next step.** In an isolated branch test simultaneous ordinary arrivals, failed placement without source consumption, capacity with pending births, and exact 3,600-tick expiry. Verify deterministic selection and persistence of the cooldown and pulse phase across capture and both restore paths. Check paused and accelerated play. Keep the desktop default unchanged pending those checks. Then repeat on longer, held-out seeds and revisit feeding and signal costs.

### Veto window tests

This section and the next three describe the archived pilot and the default game. The opt-in port in sim.rs now saves its clock and veto and ranks sources by position. See [save support and held-out seeds](#eco-10c-save-support-and-held-out-seeds).

The desktop game has no veto window. Two `default_founding` tests in [sim.rs](../src/sim.rs) pin that: ordinary arrivals on consecutive ticks all proceed, and a crowded biome never receives a supplement. The veto exists only in the pilot patch, so [gap_tests.py](../experiments/reef/persistence/gap_tests.py) rebuilds the pilot from d4b24b0 in a new scratch directory and tests that code directly.

```sh
python experiments/reef/persistence/gap_tests.py path/to/new/scratch
```

The tests record current pilot behavior where the description above leaves room for interpretation:

- **Boundary.** The window is inclusive. For a check at tick 5400, an ordinary arrival at 1800 (exactly 3,600 ticks earlier) vetoes and one at 1799 does not.
- **Suppressed, not queued.** A vetoed check is dropped. The source microbe survives, but nothing happens when the window expires. The next chance is the next scheduled check.
- **What is vetoed.** Only supplements. Ordinary founders always proceed, whatever the window says.
- **What starts the window.** Only a successful ordinary founder. Supplements and ordinary rolls that fail placement do not.

Decide whether these are the intended rules before desktop integration. [Pending arrival tests](#pending-arrival-tests) cover save continuity and [capacity tests](#capacity-tests) cover the population cap.

### Failed placement tests

**Failed placement costs nothing, but it is silent.** The source microbe keeps its energy and can found later. Neither the desktop game nor the pilot counts or logs the failure, so a blocked arrival looks the same as no arrival.

The same script covers the pilot with `founding_failure` tests. Two `default_founding_failed_placement` tests in [sim.rs](../src/sim.rs) cover ordinary founders in the desktop game.

- **Rejections covered.** The pilot tests cover a source inside stone, a founder too large for every candidate position, and a fallback position on a nutrient-poor tile. The last two have a control in which the same genome succeeds. The desktop tests cover the oversized founder.
- **Retry.** After the space opens, the same source can still found. A failed supplement waits for the next scheduled check.
- **Known gap.** One test in each suite asserts that the failure is logged and is marked `should_panic`. It will start failing once logging is added. Remove the marker then.

[Capacity tests](#capacity-tests) cover rejections at the population cap. Rejections because another animal is too close to the final position remain untested. Add a failure count or log entry before desktop integration.

### Pending arrival tests

**The waiting microbe survives a save, but the pilot's schedule does not.** Neither the desktop game nor the pilot has an arrival queue. A pending arrival is a charged source microbe waiting for a founding roll or a scheduled check. The pilot also depends on its check clock and the time of the last ordinary arrival.

The pilot tests are named `founding_pending` in the same script. The desktop tests are in [sim.rs](../src/sim.rs) and [save.rs](../src/save.rs).

- **Source and RNG.** Position, velocity, type, energy, tile nutrients and exact RNG state survive the disk capture and both restore paths. In the desktop game a blocked source that gets space right after a load produces the same founder as the uninterrupted run.
- **Respawn timer.** The desktop game saves the microbial respawn timer, so the RNG stream continues unchanged after a load. In the test scene, saved at tick 100, every tick through 140 matches the uninterrupted run. Restarting the timer makes the streams differ. Saves without the timer load with zero, as do negative or non-finite values. A new world also starts at zero.
- **Waiting costs no supplement draws.** Until placement, the pilot's RNG stream matches a run with checks disabled. This includes a vetoed check and a source inside stone. An ordinary source with room in its biome does use one founding roll per tick.

Four behaviors fail the requirement, all in the pilot. Each has a `should_panic` test. Remove the marker when the behavior is fixed.

| Known gap | Where | Effect |
|---|---|---|
| Check clock is not saved | Pilot | After loading into a new session, the next check comes 1,800 ticks later whatever the saved phase |
| Check clock is not rewound | Pilot | Loading into a running session keeps the later clock |
| Last ordinary arrival is not saved | Pilot | A supplement that should be vetoed proceeds |
| A founder too large for the space draws its genome before rejection | Pilot | An unplaced arrival advances the RNG. The desktop game uses the same order for ordinary founders |

Before desktop integration, move the clock and veto time out of system-local state and save them. Candidate ranking uses entity IDs, which a load reassigns, so the choice among several candidates may also change. That case is untested.

### Capacity tests

**Both kinds of founder respect the population cap in the desktop game.** The owner chose this to limit the cost of large populations. An ordinary founder also needs fewer than 20 animals in its biome. The archived pilot still lets ordinary founders pass the cap.

Neither version has a stored budget of supplementary roots. The pilot's limit is one supplement per scheduled check, with no lifetime total. The pilot tests are named `founding_capacity` in the same script. The desktop tests are named `default_founding_capacity` in [sim.rs](../src/sim.rs).

- **One per check.** With three qualified sources, each check places one. The others keep their energy and wait for a later check.
- **At or above the cap.** The check is dropped, the source survives and no RNG is drawn. A slot that opens later is used at the next check.
- **Last slot.** An ordinary founder or a birth in the same tick takes it before the supplement.
- **Failed ordinary placement.** An ordinary arrival counts toward the cap before it is placed. If it is then blocked, the supplement is still dropped and the last slot stays empty.
- **Births.** In the desktop game, a founder that fills the last slot blocks the next birth, and the mother is not charged.

`microbe_system` checks the cap as it places each founder and counts those already placed in the tick. The check comes after the founding roll and before any genome draw. A blocked microbe survives and can try again. The random stream therefore changes only when the cap blocks a founder. Goldens are unchanged. Thirty ten-minute reef runs (the six reference and 24 held-out seeds) kept their living and founder counts. None sampled more than 300 animals at a minute mark, before or after the change.

### Repeat the quiet-minute comparison

Use a fresh d4b24b0 archive under trial. Put local_probe.py, interval_probe.py, gate_windows.py and persistence.py from the persistence experiment directory beside [gap_probe.py](../experiments/reef/persistence/gap_probe.py), [gap_run.py](../experiments/reef/persistence/gap_run.py) and [gap_analysis.py](../experiments/reef/persistence/gap_analysis.py). Include interval_base.log, interval_fast.log and interval_closed.log from the previous comparison. Run the following from scratch with Python assertions enabled, checking each command succeeds.

```powershell
python local_probe.py
python interval_probe.py
python gap_probe.py
python gap_run.py
python gap_analysis.py .
```

All three unchanged arms reproduced prior biological summaries. The analysis checks founder timestamps, the veto interval, admission counts and per-minute population reconciliation. See [seed results](../experiments/reef/persistence/gap_results.csv), [mutually exclusive region categories](../experiments/reef/persistence/gap_coverage.csv) and [arrival outcomes](../experiments/reef/persistence/gap_arrivals.csv). The recent column counts scheduled checks with an ordinary arrival in the preceding minute. Blank age fields indicate incomplete follow-up.

## ECO-10C quiet-minute isolation tests

The quiet-minute rule is now ported into src/sim.rs behind the optional `SupplementalFounding` resource, replacing the injected archive probes. The desktop never inserts it, so the default game is unchanged; the reef harness opts in with `REEF_SUPPLEMENTAL=1`. While present, `microbe_system` checks once per `period_ticks` for a charged microbe excluded by the 20-animal biome rule, ranks candidates by a SplitMix64 hash of seed, tick and entity id (no simulation RNG consumed), and admits at most one through the ordinary founding path. An ordinary arrival inside the preceding 3,600 ticks vetoes the check; a same-tick ordinary success vetoes the candidate at placement. Candidate and placement gates preserve the archive semantics: energy at least 30 after clone payment, tile nutrients at least 0.5, 150-unit creature clearance, capacity counting pending and same-pulse arrivals, and the source is consumed only on successful placement.

Ten tests cover the boundaries in isolation. `supplemental_founding_arrives_on_quiet_pulse` admits one founder at the pulse tick and none before. `supplemental_founding_vetoed_after_recent_arrival` and `supplemental_founding_veto_expires_after_one_minute` pin the veto window: an arrival 3,600 ticks earlier still vetoes, 3,601 does not. `supplemental_founding_failed_placement_preserves_source` seals the site in stone and keeps the source alive. `supplemental_founding_respects_population_cap` blocks admission at the cap. `supplemental_founding_selection_is_deterministic` requires twin apps to pick the same candidate. `supplemental_founding_disabled_for_closed_control` keeps the closed control free of arrivals. `supplemental_blocked_covers_each_reject_reason` and `supplemental_slots_available` cover same-tick veto, cap, clearance, nutrient, occupied-overlap and pending-arrival branches directly. `supplemental_founding_state_ron_round_trip` and `supplemental_founding_clock_carries_across_restore` carry the pulse clock and veto across capture and both restore shapes (resource clone and RON round-trip) and verify a restored world founders identically at the correct tick.

Verification: `cargo test --locked --release --lib --tests` 249 passed, 5 ignored; golden snapshots unchanged; fmt and clippy `-D warnings` clean. Not covered yet: accelerated play changes tick accounting only through the fixed-update schedule (the resource counts `microbe_system` runs, so pause and speed are already consistent), and longer runs. Save support and held-out seeds follow below.

## ECO-10C save support and held-out seeds

**Keep the quiet-minute rule off by default.** On 24 seeds not used before, it added newcomers but showed no benefit for the original families.

**Saves.** `SaveData` now carries the optional `SupplementalFounding` state through both captures and all three restore paths. Loading a save without it, or starting a new world, turns the rule off, so an experiment cannot leak into an ordinary game. A zero period, which would divide by zero, also turns it off. The save version stays at 10 because the field is optional. The microbial respawn timer from the overnight branch is merged as well.

**Bug fixed.** Candidates were ranked by entity ID, and a load reassigns IDs. With six qualified sources, seed 0 founded from a different microbe after a load. Ranking now uses the position, which saves preserve. `supplemental_founding_picks_the_same_source_after_load` failed before the change and passes on eight ranking seeds. The earlier restore test had only one candidate. The archived pilot still ranks by ID, so its rows are not directly comparable with new runs.

**Default unchanged.** With the rule off, seeds 42 / 777 / 2026 / 7 / 99 / 31337 reproduce the founder and living counts in [supply.csv](../experiments/reef/persistence/supply.csv) exactly. Goldens are unchanged.

| Ten minutes, seeds 201 to 224 | Off | On | Seeds up / down | Sign test p |
|---|---:|---:|---:|---:|
| New founders | 363 | 590 | 20 / 1 | < 0.001 |
| Living animals from new founders | 703 | 538 | 16 / 4 | 0.012 |
| Original roots left of 1,536 | 76 | 63 | 6 / 9 | 0.61 |
| Living animals from original roots | 3,683 | 3,663 | 6 / 13 | 0.17 |
| All living animals | 4,386 | 4,201 | 7 / 9 | 0.80 |
| Minute samples at the 300 cap, of 240 | 38 | 42 | 6 / 2 | 0.29 |

Newcomer animals rose in most seeds although their total fell, because a few large families dominate the total. The p values are not corrected for testing several measures. Ten minutes covers little more than one 450-second lifespan, so this says nothing about longer persistence.

Repeat with the command below. It takes about three minutes with ten jobs and writes [these rows](../experiments/reef/persistence/heldout.csv). One trial runs twice and must match apart from timing.

```sh
python experiments/reef/persistence/heldout.py experiments/reef/persistence/heldout.csv
```

**Checks.** In a clean worktree on Rust 1.100.1: 273 library tests plus the species integration test passed, and the five ignored trials passed in release mode with three-minute soak and stress runs. Formatting, clippy with warnings denied and the ocean script passed. The 22 archived pilot tests still pass. No desktop UI changed, so there was no manual smoke test.

**Next.** Return to why original families fail to replace aging adults. Ordinary founders now [respect the population cap](#capacity-tests). The owner still needs to decide whether failed placements should be logged.
