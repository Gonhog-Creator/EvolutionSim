# EvolutionSim desktop audit · 22 December 2026

Reviewed `45ba8a3` on `codex/living-ocean-foundations`. Start with [the active roadmap](../roadmap.md#continuous-development-queue) and [project rules](../AGENTS.md). The checkout also contained an unstaged first-90-tick trace in `src/sim.rs` and two untracked scripts. Preserve them. Check `git status -sb` and `git log -5 --oneline` before starting.

**Decision.** Test what an animal sees, remembers and can actually eat before changing drag, reproduction or food rates. Keep nutrient-driven recruitment enabled in normal play. Closed introductions remain an experimental control.

## Findings and acceptance tests

These are code-path findings. Their contribution to extinction has not been measured. Line numbers refer to the reviewed version and can shift. Search by symbol.

### P1 · ECO-10A · Food perception and memory — fixed at 63c69bd

- [Plant construction](../src/plants.rs#L1718) gives decorative leaves a full FoodBud plus Inedible. [Foraging](../src/sim.rs#L748) skips them. [Spatial indexing](../src/spatial.rs#L247) inserts every FoodBud into the sensor cache. [Food memory](../src/sim.rs#L2510) only checks food fraction before classifying plant or meat. A full decorative leaf therefore passes the memory threshold.
- [Sensor selection](../src/creature_ai.rs#L267) falls through to the plant branch when a meat item is visible to a plant-only animal. This branch also ignores remaining food. Empty buds can compete with funded buds for the nearest food target.
- **Status.** Both findings are fixed. The sensor cache insertion query now excludes `Inedible` buds (leaves stay in the collision index), and the food branches require `food_fraction > 0.0` with the plant branch also requiring `!entry.is_meat`. Seven deterministic scene tests in creature_ai.rs reproduce the original failures before the fix and pass after: funded-bud selection past leaf/empty/meat, meat rejection for herbivores, meat-only and omnivore channels, leaf memory exclusion, depletion/refill tracking and unchanged perception under emergency hunger (sensors do not reflect emergency feeding; that remains controller-side). Golden snapshots are unaffected — the deterministic test app does not run the sensor system. The ECO-7b replay baseline predates this behavior change; re-establish it before comparing future trials with historical logs.
- Still open from the original assignment: nothing. The remaining perception questions (microbe sensing, founding pressure) live under ECO-10B.

### P1 · ECO-10B · Cache lifetime and founder diets — cache and pressure fixed

- [Death](../src/sim.rs#L2220) removes Creature while retaining Position during decay. [Sensor cleanup](../src/spatial.rs#L253) removes entries when Position disappears. A previously indexed swimmer can persist as a live sensor target during that interval. Test a tracked animal across death, corpse motion, meat creation and despawn. Require zero live density and mate signals from the corpse by the next sensor refresh. Keep the corpse drawable.
- **Status (cache).** Fixed at 1988633. Sensor refresh evicts entities losing Creature or FoodBud and entities gaining Inedible before reinserting eligible entries. Scene tests cover a moved corpse, despawn with replacement meat, an inedible bud becoming edible again and FoodBud removal with Position retained. One-minute process pairs agreed on 10,800 ticks and 579 summaries per mode.
- [Microbial founding](../src/sim.rs#L1917) counts all FoodBud entities as nearby plants, including decorative leaves, meat and depleted buds. Ten creatures plus ten decorative leaves change the computed pressure from 1 to 0.5 without adding edible plants. [Reef bud telemetry](../src/sim.rs) excludes meat but includes decorative leaves. Separate structural counts from edible stock. Define whether pressure represents edible biomass or living plants, then compare the same patch with and without decoration. Preserve the founder RNG draw order during measurement.
- **Status (pressure).** Fixed at b916016. Pressure now represents edible stock: the sampling query drops Inedible buds and `counts_as_founder_plant_stock` rejects meat and exhausted buds, so pressure compares prey creatures against funded edible plant food. The RNG draw order is untouched (classification consumes no randomness). A paired-scene test runs identical seeds with and without decoration and asserts the founded diet mask matches across seeds 42-46; seed 43 diverged under the old counting (omnivore versus herbivore). Reef bud telemetry still counts decorative leaves — observation-only, deferred to avoid shifting CSV column semantics mid-stream.
- Microbes can be consumed but have no dedicated entry in the food sensor cache. Check whether the local dissolved-nutrient input is an adequate proxy by comparing nutrient-eaters beside live microbes on depleted tiles against an empty control. Treat an additional neural input as a separate design and migration decision.

### P2 · ECO-10C · Movement and reproduction

Recalculated from [384 first-second family rows](../experiments/reef/first_second_motion.csv). Values are medians of each family's drag per animal-second, computed as `60 * actual_drag / ticks`. Each family gets one vote. Survival means at least one member at 60 seconds. The [previous report](ecology.md#eco-10-first-second-motion) also gives pooled rates.

| Seed | Open lost | Open living | Closed lost | Closed living |
|---|---:|---:|---:|---:|
| 42 | 0.514 | 0.116 | 0.502 | 0.119 |
| 777 | 0.701 | 0.111 | 0.735 | 0.154 |
| 2026 | 0.750 | 0.156 | 0.704 | 0.205 |

All six comparisons point in the same direction. No sampled first-second velocity was clipped. The two modes share starting populations. The surviving groups contain only 4–11 families each. These data do not establish a causal effect of drag. Measure starting reserves, first-second maternal debits, child endowments, reproductive overhead and family size. Compare within matched starting-energy and birth-count groups. Report unmatched families. Recheck the result on additional seeds after the food fixes.
- **Status.** Rechecked at b916016 plus a `REEF_SEEDS` override on six seeds (42, 777, 2026, 7, 99, 31337), open and closed. The direction survives: living families had lower first-second drag in 65.7%–87.9% of living×lost pairs in all 12 seed×mode comparisons. Matched analysis (10-energy founder-reserve bins, exact birth counts): 62 comparable groups, living mean drag lower in 50, higher in 12, 451 unmatched families. Minute budgets show credited intake (39–105 vs 12–20 per family-minute) as the dominant survival difference, with similar drag totals. Descriptive only; see [the recheck section](ecology.md#eco-10c-drag-recheck-after-the-food-fixes). Remaining before any intervention: match on credited intake too, add living generation and rejected-birth counts.

## What changed since the previous audit

- Replay comparisons, idle feeding measurements, maternal funding, initial bud funding and the nutrient sensor correction are implemented. Existing brains now receive the full normalized nutrient signal. [Historical replay evidence](ecology.md#eco-7b-replay-verification) applies to the sampled fields and builds.
- [Thirty-minute results](../experiments/reef/first_bite_eco10.csv) show 300 / 300 / 47 animals in the corrected open runs but zero original maternal roots in each. Closed populations ended at 0 / 0 / 144 with one root remaining in 2026. The older sensor retained 0 / 1 / 1 roots in open runs. The sensor correction fixes units. Its effect on persistence remains uncertain.
- Maternal roots follow the paying parent. Losing every root does not rule out genetic contributions through mates. Reaching 300 is hitting a configured cap. Neither metric establishes adaptation.
- The [first-minute cost table](../experiments/reef/first_minute_costs.csv) measures partial balances. Signaling, attacks, regeneration and energy at death still require accounting. Spawn subsidies and nutrient regeneration remain active in closed trials.

## Verification and handoff

Run from the project root in PowerShell. Keep replay traces out of timing benchmarks. Check Git before applying any model's edits.

```powershell
cargo fmt --all -- --check
python -B -m unittest discover -s scripts -p 'test_*reef*.py'
cargo test --release --locked --lib --tests
python -B scripts/verify_reef_replay.py
```

Use [the replay runner](../scripts/verify_reef_replay.py) for short checks and repeat with `--minutes 10` before adopting a new experimental baseline. The untracked `scripts/run_eco10.ps1` invokes the whole three-seed trial for each seed label. Its filenames denote repeats, not independently selected seeds. Use the seed field in each row. A 30-minute run includes the 10-minute checkpoint. Keep build outputs separate when comparing different checkouts. Do not rebaseline goldens just to make a failure disappear.

**Review checks.** Formatting passed. The release suite passed 226 library tests and the species integration test, with five ignored. All 16 Python reef tests passed. This review recomputed statistics from existing experiment files. It did not run a new long trial or a graphical smoke test. The perception and cache findings require targeted runtime checks.

---

## Historical audit and research notes

The dated material below preserves prior observations and instructions for reproducing old failures. Follow the active queue above when priorities conflict.

### December 21 review

Reviewed 2026-12-21 at `37c7045` on `codex/living-ocean-foundations`. This is a dated review. [Roadmap](../roadmap.md#continuous-development-queue) owns current priority. [Project rules](../AGENTS.md) and [experiment notes](ecology.md#eco-7-tick-trace) supply constraints and evidence. Preserve saves and other agents' edits. Work on one ticket at a time and commit locally.

## Current status after eb9fcb6

The [replay verification](ecology.md#eco-7b-replay-verification) supersedes the initial diagnosis below. Species ordering and the regression test are committed. The replay requirement passed for the tested build. ECO-8 is implemented and its acceptance tests pass; one-minute real runs show zero storage overflow, so intake clipping is not currently distorting the credited-energy record. Retain the older trace procedure for debugging future failures.

## Start here

```powershell
git status -sb
git log -4 --oneline
git diff HEAD -- src/sim.rs
rg -n 'fn (reef_trial|forage_system|reproduction_system|microbe_system)|struct FamilyAudit|hungry_ticks|gained_nutrient' src/sim.rs
```

At review time another worker had added per-entity output in [sim.rs](../src/sim.rs) and an untracked `scripts/compare_reef_entities.py`. Check whether that work has landed. Avoid simultaneous edits to the same files. If replay work is occupied, draft ECO-8 test cases separately. The old `302cf97` worktree instructions are obsolete.

### Concurrent species-order change to verify

The working tree also changed [genealogy](../src/analytics.rs) to BTreeMap and added ordering to [SpeciesId](../src/genome.rs). In register_birth, a matching parent takes priority. Otherwise the first eligible living representative wins. Sorting makes that fallback stable, but lowest ID and nearest genetic match are different policies. Keep the change isolated. Test opposite insertion orders with two eligible representatives, parent priority and extinction exclusion. Check old saves and both restore paths. Repeat identical reef traces before attributing the position drift to classification. This patch was under active development during review.

## Findings by decision

1. **Do not tune starvation yet.** In [ECO-6](../experiments/reef/results_eco6.csv) closed populations at ten minutes were 0 / 0 / 12. In [ECO-7](../experiments/reef/results_eco7.csv) they were 1 / 0 / 300 for the same seed order 42 / 777 / 2026. The ceiling is 300. Counting corpses accounted for one or two animals in five samples. It cannot explain this spread. Treat the ECO-4 repeatability result as historical. The historical traces alone did not isolate the cause.
2. **Fix the meaning of hunger.** In `forage_system`, `eat_effort < 0.01` skips the audit entirely. `hungry_ticks` currently means an attempted tick without a recorded meal. It misses animals that never try and does not measure energy deficit. Keep separate counters for observed ticks, low reserves, attempts, edible encounters and successful ingestion. Measure opportunities independently of the action gate. Reuse the existing nearby query and apply actual reach, diet and remaining-food checks. Keep additional work behind the optional audit resource.
3. **Separate intake from stored energy.** Bud, meat, microbe and tile paths clamp stored energy at twice capacity but add nominal gains to counters. Measure actual credit as post-bite minus pre-bite energy. Keep gross intake for comparison, report overflow, and split microbes from tile nutrients. Do not silently change chart or save semantics. First measure whether clipping occurs in real runs.
4. **Trace external inputs.** ECO-6 funds offspring from the mother and transfers source energy to new founders. ECO-3 still imports 30 energy per successful microbe spawn while consuming half the tile nutrients. Reef imports, nutrient regeneration, initial bud reserves and the corpse meat floor also need separate entries. Closed founders suppress introductions of animals only. Never sum nutrient units and energy without a declared conversion. See [cycles](cycles.md), [origins](origins.md) and [plants](plants.md).
5. **Keep the evolutionary claim narrow.** An introduced founder is a new random family. Reproduction and inheritance are separate events. Track surviving original roots, living descendants by generation, time to first meal, and lifetime offspring. At the cap, report rejected reproduction attempts. Compare trait distributions within surviving families before claiming adaptation.

## ECO-7 replay procedure

Use the same binary, settings and duration twice. The existing trace switch tests whether the variable exists, so setting it to zero still enables tracing. Use fresh log names and keep Ollama unloaded during benchmarks.

```powershell
$env:Path="$HOME\.cargo\bin;$env:Path"
$env:REEF_MINUTES="1"
$env:REEF_CLOSED="1"
$run = [guid]::NewGuid().ToString("N")
New-Item -ItemType Directory -Force logs | Out-Null
$a = "logs/$run-a.log"
$b = "logs/$run-b.log"
try {
    foreach ($log in @($a,$b)) {
        $env:REEF_TRACE="1"
        cargo test --locked --release --lib reef_trial -- --ignored --nocapture *> $log
        if ($LASTEXITCODE -ne 0) { throw "Trial failed in $log" }
        if ((Select-String -Path $log -Pattern '^trace,' | Measure-Object).Count -ne 10800) { throw "Incomplete trace in $log" }
    }
} finally {
    Remove-Item Env:REEF_TRACE -ErrorAction SilentlyContinue
}
python scripts/compare_reef_trace.py $a $b
```

[Trace comparator](../scripts/compare_reef_trace.py) returns 0 for matching observations, 1 for divergence and 2 for input errors. Two passing Cargo tests alone prove neither complete traces nor repeatability. The refreshed local pair `trace7_ent1.log` and `trace7_ent2.log` showed one changed shared entity at each seed's first observed difference. Energy matched in each pair. IDs are local to these runs.

| Seed | Tick | Entity bits | First changed position bits (hex) |
|---|---|---|---|
| 2026 | 2 | 00000000fffffe47 | X c22afd66 vs c22afd65, Y equal |
| 42 | 51 | 00000000fffffe6b | X c35b286b vs c35b286c, Y 4329c11b vs 4329c11c |
| 777 | 71 | 00000000fffffe3e | X c38904e2 vs c38904e3, Y 433be3a0 vs 433be39f |

Each changed coordinate differed by one representable float step. Start by identifying the entity type, then compare velocity, acceleration or steering inputs and position before and after movement on ticks 1-2. Inspect iteration order in any floating-point sums. The trace does not capture all internal state, so earlier differences remain possible. Do not round coordinates to hide the symptom.

For the pending entity tool, check that both logs contain `trow,` before running `python scripts/compare_reef_entities.py $a $b`. Its reviewed version stops after the first differing seed/tick in sorted order and covers only ticks 1-90. Report the first difference per seed. Compare sorted physical values without entity IDs as a second check, then match by stable lineage where possible. If only IDs differ, inspect allocation order. If physical state differs, isolate position, energy or remaining food and sample before and after the responsible system. Equal RNG offsets do not prove identical random values. Avoid changing simulation order without a reproducer.

## Small assignments and acceptance tests

| Ticket | Smallest useful task | Pass condition |
|---|---|---|
| ECO-7a | Closed. Comparator failures are distinct: exit 2 with a message naming the offending file plus seed and tick for missing, duplicate, malformed and empty traces; a divergence still exits 1 naming seed, field and tick. Coverage in [test_compare_reef_trace.py](../scripts/test_compare_reef_trace.py) (9 tests, `python scripts/test_compare_reef_trace.py`). Real `trace7_ent` pair still reproduces 2026@2, 42@51, 777@71. | Invalid traces fail distinctly. A changed field names seed and tick. A complete self-comparison passes. |
| ECO-7b | Replay gate passed after stable species fallback. The precise path to the historical position change remains unproven. | Repeat one-minute open and closed runs twice each for all three seeds. Compare non-timing fields and traces. Confirm with ten-minute runs before promoting a baseline. |
| ECO-8a | Closed. `forage_system` records observed ticks, low-reserve ticks, attempts, edible encounters and ingestions per registered family behind the optional `FamilyAudit` resource, measured before and independently of the `eat_effort` gate; existing `hungry_ticks`/`feeding_ticks` semantics unchanged. Coverage in `forage_audit_classifies_each_observed_tick_once`, on/off equivalence in `forage_audit_resource_does_not_change_results`. Missed attempts are split by reserve level and rejected source (`missed_attempts`, `missed_low_reserve`, `missed_bud`, `missed_microbe`, `missed_tile`) with coverage in `forage_audit_splits_missed_attempts_by_source`. First one-minute runs: attempts equal ingestions for almost every family, but several families show attempts with zero encounters, so failed reach and diet rejection occur in real runs; 67-93% of missed attempts happen below the starving threshold and most misses have no edible source in reach at all. | Each observed animal tick is classified once. Attempts and opportunities remain independent. Audit on/off leaves simulation results unchanged. |
| ECO-8b | Closed. Credited energy is post-bite minus pre-bite clamped at zero; refused gain is reported as overflow; microbe and tile intake are split while `food_nutrient` keeps the combined gross. Unit coverage in `forage_audit_reports_clipped_credit_and_overflow` (0.25 headroom → 0.25 credited, remainder overflow; full store → zero credit) and `forage_audit_splits_microbe_from_tile_intake`. First one-minute real runs (seeds 42/777/2026, all 64 founding families) show zero overflow everywhere: the clamp never refuses energy in practice. `faudit,` rows in reef trial output carry the counters; existing reef/family consumers are unaffected. | With 0.25 headroom and 1 gross gain, record 0.25 credited and 0.75 overflow. No negative credit or invented resource. |
| ECO-9 | Closed. Constructor inventory in [plants.md](plants.md#eco-9--bud-constructor-inventory-2026-12-21-ec66e4c). Rule changes landed at `713a015` after the replay baseline: tip leaves are `Inedible` decorations (forage skips them, flag persists in saves with a serde default), and every live bud constructor spawns empty so all bud energy is tile-funded through `assimilate`. The chamber fixture genome gained energy pathways (a latent zero-efficiency bug the rule exposed). Tests: `initial_buds_spawn_empty_and_leaves_are_inedible`, `inedible_buds_are_not_food_or_missed_opportunities`, `inedible_bud_flag_roundtrips_through_restore`, plus the pre-existing funded-growth and no-double-charge tests. One-minute trial shows unchanged attempt/ingestion counts with small credited-energy shifts; compare longer runs against the ECO-10 matrix. | Establish a funded initial-bud rule, prove no double charging after restore, test darkness and empty reserves. |

## Draft ECO-8 test cases (prepared while replay work is occupied)

Implementation must stay behind the optional audit resource and reuse the existing nearby query with actual reach, diet and remaining-food checks. Audit on/off must leave simulation results unchanged. Do not change chart or save semantics.

ECO-8a — classify each observed animal tick exactly once; attempts and opportunities stay independent:

1. **No effort, accessible food.** `eat_effort < 0.01` beside an edible bud: opportunity counted, attempt not counted, no bite, no credit.
2. **Effort, unreachable food.** Food beyond actual reach: opportunity and attempt counted, ingestion not counted.
3. **Wrong diet.** Food in reach but diet mismatch: opportunity counted, edible-encounter not counted, attempt counted, no bite.
4. **Successful bite.** Reach plus diet plus remaining food: attempt, edible encounter and ingestion all counted once.
5. **Audit on/off equivalence.** Identical population and energy traces with the audit resource present and absent.

ECO-8b — for each source (bud, meat, microbe, tile nutrient), with 0.25 headroom and 1 gross gain:

1. **Empty reserves.** 1.0 credited, 0 overflow.
2. **Nearly full.** 0.25 credited, 0.75 overflow reported.
3. **Full.** 0 credited, 1.0 overflow; credit never negative.
4. **Source split.** Microbe intake reported separately from tile nutrients; gross intake kept alongside credited energy.
5. **No invented resource.** Credited energy equals post-bite minus pre-bite stored energy in every case.

## Handoff format

Record base commit, changed files, seed, mode, ticks, first difference, command, result, unresolved risk and next ticket. Use [local agent instructions](local-agents.md) for bounded excerpts. Escalate persistent-state migrations, conflicting energy units and unresolved scheduling dependencies with the smallest failing example. Avoid regenerating goldens to hide uncertainty. No changes to rendering or biology are needed for the first diagnostic tickets.
