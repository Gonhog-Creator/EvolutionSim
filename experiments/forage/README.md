# Desktop foraging lab

[Findings](results.md) · [Tables](measurements.md) · [Interactive field notes](watch.html) · [Swimming design](protocol.md) · [Founding design](founding.md) · [Roadmap](../../roadmap.md#resume-desktop-development)

Use the desktop game's fixed schedule to ask two questions. Does motion earn its keep once the muscles have been paid? After new animal founders are switched off, which existing lines can still produce reproducing offspring?

**Open `watch.html` locally** to explore recorded runs without installing Rust, starting a simulation or contacting a service. On GitHub, download the raw file and open it in a browser. The history is sampled once per simulated minute. The scrubber and treatment controls change only the view. Energy rates use internal simulation units.

## Run a comparison

Use the repository root, Git, Python 3.10+ and the existing Rust desktop toolchain and system dependencies. These commands work in a shell or PowerShell with `python` on the path. On a machine with only `python3`, use that command. The runner has no Python package dependencies.

```sh
python scripts/forage_lab.py run --out target/meal-pilot --profile test --arms bare,own,no_ram,drift --lives
python scripts/forage_lab.py report --out target/meal-pilot
python -m unittest discover -s scripts -p "test_*.py"
python experiments/forage/analyze.py --check
```

The first command builds the locked test executable once and launches four isolated copies in sequence for the same seed. The second validates the logs and rebuilds the tables without Cargo. The last checks the archived studies and verifies that both the tables and offline viewer agree with them.

The [manual GitHub workflow](../../.github/workflows/forage-lab.yml) offers `smoke`, `swimming`, `water-repeat`, `founding` and a separate `eight-model-hours` pilot. Each saves a `desktop-study` artifact including partial logs. No scheduled runs. Retain important logs outside the temporary Actions artifact before it expires.

### Repeat the studies

```sh
python scripts/forage_lab.py run --profile test --out target/short/native --seeds 61002:61009 --warm 120 --span 120 --cutoffs animal --lives
python scripts/forage_lab.py run --profile test --out target/short/water --seeds 61002:61005 --warm 120 --span 120 --arms own,drift --layouts patch,scatter,pulse --cutoffs animal --lives
python experiments/forage/collect.py short target/short --out target/repeat/short
python scripts/forage_lab.py run --profile test --out target/layouts --seeds 61010:61013 --warm 120 --span 1200 --arms own,drift --layouts patch,scatter,pulse --cutoffs animal --threads 1 --jobs 3 --lives
python experiments/forage/collect.py repeat target/layouts --out target/repeat/layouts
python scripts/forage_lab.py run --profile test --out target/two-hours --seeds 61001:61003 --warm 1200 --span 6000 --arms own --cutoffs open,animal,both --lives --jobs 3 --threads 1
python experiments/forage/collect.py long target/two-hours --out target/repeat/long
```

Use `--jobs 1` for serial trials on a shared host. The original batches split seeds over separate workers. Each worker kept the same seed's treatments together. Each world starts with a new process. `--threads` sets `RAYON_NUM_THREADS` in that process. It does not impose an operating system CPU limit or control all Bevy worker pools. The default `release` profile is for local studies. The archived trials used the repository's optimized `test` profile. Compare within one build and platform.

For an eight-**simulated**-hour pilot, use a development seed and a fresh directory. This command requests 1,728,000 ticks per world. At 5× an eight-**wall**-hour Watch session would require 8,640,000 ticks plus the actual presentation and save workload.

```sh
python scripts/forage_lab.py run --out target/pilot-night --seeds 61001 --warm 1200 --span 27600 --arms own --cutoffs open,animal --lives
```

Before committing a machine overnight, time a short run in the same profile. Check available memory, disk space and sleep settings. Keep 62001–62016 for a separate [confirmation study](../../docs/roadmap/overnight.md#night-1--distinguish-wall-time-from-model-time). A successful headless job by itself says nothing about minimizing the game, loading a save or surviving a process failure.

### Resume and failure handling

Rerun the **same command** with the same build and output directory. A matching manifest and a complete checked `.log` let a world be skipped. An interrupted world starts from its seed. Its timestamped `.partial` file stays on disk. There is no mid-world save or restart. Do not run two launchers into one folder. A mismatched manifest, corrupt finished world or inconsistent starting trace is an error. Keep the folder for diagnosis. If a raw measurement file fails validation, treat previous derived files as stale until `report` exits successfully. Missing worlds are marked incomplete and suppress the grouped comparisons.

The manifest records the revision, executable digest, profile, compiler, platform, clock, explicit flags and planned cases. Version 2 adds the Python version, machine type, CPU count and a fingerprint of edits in the model and runner. Preserve uncommitted source changes yourself for reproductions. Version 1 archived jobs used clean Actions checkouts. The offline path reads both versions. A fresh directory is needed for a new executable or design.

## What actually changes

[The observer](../../src/forage_trial.rs) is compiled only under `cfg(test)`. It runs [the generated desktop ocean](../../src/testing.rs) under manual time at 60 fixed ticks per second. Each step checks that the ledger advanced once. The desktop plugin and real budget, jointed bodies, temperature, currents, tide, cells, colonies, engulfing, rooting, clinging, plankton and split mineral rules run together. The default shape is Volcano Bay. `--shape terraces` and `--shape chimneys` select other maps. The water and producers settle for the model default of ten light cycles before the animal clock starts. Animals have zero direct access to dissolved material in this preset. Minerals still matter to the food web. No changes to the normal game, assets, save format, inherited traits or balance.

| Control | Intervention after the common history |
|---|---|
| `own` | Leave the controller and feeding rules alone. Observe the exact phases. |
| `bare` | Retain the end-of-tick census and ledger. Omit the within-tick probes and family audit. Use alongside `own` with the same layout and founding policy to check the effect of observation. |
| `no_ram` | Temporarily zero the velocity read only by water filtration. Restore velocity before movement. The mouth's own current and the animal's actual motion continue. The worlds can diverge after the first different bite. |
| `drift` | Temporarily set both muscle outputs to their relaxed value for the jointed swim step. Restore the outputs afterward. Pumping, feeding, inertia, buoyancy, collisions and ambient currents remain. This removes muscle work too. |
| `native` | Leave the water as simulated. |
| `patch`, `scatter`, `pulse` | Rearrange paired living light and gas stocks within eligible eight-tile horizontal runs every 900 ticks. Each run is wet and in a single biome. A deterministic seed-dependent rotation varies the location. The last treatment shifts the patch by four places on alternate events. The waste slot stays put. |
| `open` | Allow further cell-to-animal and cell-to-plant transitions. |
| `animal` | Apply the existing closed-founding marker after the rooting decision and before animal founding on each treatment tick. Remove it before the next tick. |
| `both` | Apply the same marker before the first treatment tick and keep it. This closes both types of founding. Ordinary reproduction and cell respawn remain in all three policies. |

### What the measurements mean

- **Exposure** counts animals entering the feeding phase each tick, including their last tick. A newborn counts from its first feeding opportunity. Divide by 60 for living animal-seconds. Minute-end population measures a different instant. The first tick after marking is the first treatment tick.
- **Credit** sums actual reserve changes across ordinary foraging. `food_less_work_s = (sum(intake) − sum(muscles)) / animal_seconds`. Muscle work comes from ledger postings and is checked against the reserve change over the swim step. The margin excludes strike income, upkeep, growth, other expenses and reproduction. `basal_s` is the full metabolism posting. `travel_s` measures the body displacement from just before feeding through the swim phase. It is not a flow-corrected navigation score.
- **Sources** in `endpoints.csv` are ledger base energy before diet and capacity adjustments. `strain_base_s` comes from living plankton. `microbe_base_s` is cell income. Carrion is the meat posting before hunting. Subsequent meat is hunting. Production and grazing of plankton are in the plankton pool's own units. Family diet shares instead use the existing audit's assimilated food before the final storage limit, with attack gains separated. Do not add these two accounting stages together.
- **Availability** compares the mouth tile, body tile and controller input 16. Input 16 is clamped and centered on the body in this preset. `separate_tile` is the fraction in which the two positions occupy different tiles. `low_reserve` is the fraction of observed animal ticks below 30% of nominal reserve. It cannot identify recovery events.
- **Potential catch** estimates the speed-dependent fraction before diet locks, other mouths, uptake and capacity. It uses `min(1, 2 × gape × (pump + speed) × dt / tile area)`, multiplied by mouth stock, effort and thermal vigor. The comparison zeros only speed. `nominal_limit` uses the idealized unit-haste ceiling. Keep both coefficients aligned with [forage_system](../../src/sim.rs). Neither estimate measures an actual foregone bite.
- **Families** follow the paying parent. The cohort at the marking tick includes every live animal. Each child inherits both a paying-line flag and a separate union through either parent. These flags do not measure inherited DNA, controller ancestry or species. A new breeder here is a marked paying-line child born after marking who then funds a child of its own. First-time breeding counts once. New founders are excluded.
- **Checks** include per-tick pool residuals, born minus dead counts, one observation per living animal, paired warm histories, measurements with probes disabled, and lifetime and family totals. The trace hashes ledger pool totals, actor IDs and parents, positions and energy cumulatively in the current build. It can detect many changes but cannot verify full-state replay. The ledger checks transfers within each tick. The parcel permutation between ticks has its own conservation test. No automatic reseeding after ecological failure.

### Files in a run

| File | Purpose |
|---|---|
| `manifest.json` and one `.log` per case | Run identity and original records. `ocean` gives dimensions and startup microseconds. `lab` gives a window. `done` gives completed ticks and elapsed driver microseconds. |
| `windows.csv` | Sums or terminal counts at one-minute intervals, the marking time and the end. `empty` and `capped` are tick counts. `step_us` includes all scheduled probes. `elapsed_us` includes the outside census but excludes flushing that window. |
| `endpoints.csv`, `paired.csv`, `report.md` | Rates over treatment, signed differences between matched cases, group medians and ranges. Incomplete runs can have individual rows. Empty rates are missing. |
| `families.csv` and `diet_leads.csv` with `--lives` | Non-overlapping 30-minute blocks after marking. Partial blocks are visible. No candidate rows means an empty leads file. |

With `--lives` the live map drops an animal on death and streams its lifetime totals. Animals still present at the endpoint are marked censored. Records include warmup. `last_seen` is the last live census, one tick before death. Field orders are [LIFE](../../scripts/forage_lab.py) and [COLUMNS](../../scripts/forage_lab_diets.py). The individual work counters are zero placeholders in `bare`. The analysis uses only census and ledger measures for that arm.

For each diet screen, require at least 10% of animal time for each paying root, a different unique leading source, overlap `sum(min(a_i,b_i)) ≤ 0.60` and a child born in the block that reproduced by the endpoint for each line. Flag three consecutive complete blocks in the final two hours with the same roots and leading sources. Substantial differences can exist within one root. Late births have less follow-up. These screens supply leads for the [equal-opportunity transplant](../../docs/roadmap/overnight.md#3-adaptive-behavior), with food overflow, depth, light and encounter rates controlled.

## Recheck the archive

[collect.py](collect.py) reads original run folders, checks the complete design and starting histories, and reduces logs to CSV and manifest records including raw log hashes. [analyze.py](analyze.py) checks the archived aggregates and regenerates [measurements.md](measurements.md), [the native-water comparison](swimming.svg) and the data embedded in [watch.html](watch.html). The CSVs are sufficient to audit the published tables and replay the chart. To exercise the offline reader with local Chrome or Chromium, run `python experiments/forage/check_reader.py`. The checker also accepts `--browser` and an optional `--screenshots` directory. Full per-life logs are temporary CI artifacts. Preserve new data in a separate directory when testing future rules. Comparisons against this version should record the changed physical assumption and include every failed or empty seed.
