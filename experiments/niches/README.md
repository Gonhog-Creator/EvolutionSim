# Volcano Bay · Two ways to eat

[Findings](results.md) · [Design and stopping rules](protocol.md) · [Agent handoff](../../docs/roadmap/niches.md) · [Roadmap](../../roadmap.md#resume-desktop-development)

Reconstruct a complete desktop ocean. Take the animals that were alive, ask what they can do with identical food and see who can recover from a minority. The observation code and the small test tanks compile only under `cfg(test)`. They make no changes to play, saves, founding rates or the standalone CLI model.

## See the study without building Rust

From the repository root with Python 3.10 or newer, run

```sh
python3 scripts/niche_guide.py
```

Open `target/EvolutionSim-Bay61002.html` locally. No server, assets, network, browser storage or game save required. Switch foods at the same instant, use the time slider, follow both families in their original bay and swap the rare family in each of six settings. A separate optional browser smoke test uses Playwright for Python with local Chromium or Google Chrome.

```sh
python3 scripts/niche_smoke.py target/EvolutionSim-Bay61002.html --screens target/screens
python3 -m unittest discover -s scripts -p 'test_niche*.py'
```

## Reproduce from source

Use the committed Rust toolchain dependencies and Bevy system libraries as for [CI](../../.github/workflows/ci.yml). Run the manual [Actions workflow](../../.github/workflows/niche-lab.yml) or the commands below from a clean checkout on Linux. Keep the three target folders together and use a fresh location for a new experiment. A cached replay log alone lacks the archived animals. For a sustained comparison, use the supplied job with a full archive. The observation CSV files omit transient internal state. The manual workflow uploads the replay, donor files, full trial rows, reduced tables and offline guide for 14 days. The portable observations in this directory survive artifact expiry.

```sh
export LAB_ARCHIVE="$PWD/target/donors"
python3 scripts/forage_lab.py run --profile test --seeds 61002 --arms own \
  --cutoffs animal --warm 1200 --span 6000 --threads 1 --lives --out target/replay
PYTHONPATH=scripts python3 -c 'import niche_report as n; n.field(n.Path("target/replay"))'
export NICHE_SOURCE="$LAB_ARCHIVE"
unset LAB_ARCHIVE
RAYON_NUM_THREADS=1 cargo test --locked --lib --all-features forage_trial::niches:: \
  -- --ignored --test-threads=2 --nocapture
python3 scripts/niche_report.py
cp target/measure/{frames,traits}.csv target/niches/
python3 scripts/niche_guide.py --data target/niches --raw target/measure --summarize
```

The ignored Rust entry points are `matched_meals`, `contest::low_frequency`, `contest::arrangements`, `contest::rich_uniform`, `contest::rich_layouts`, `contest::fast_mixed`, `contest::follow_lorilen_rare`, `contest::follow_belene_rare`, `camera::field_guide` and `metabolism::paired_cost` inside `forage_trial::niches::chamber`. They write separate files. Missing `NICHE_SOURCE` skips these opt-in jobs. The Python checks require the complete matrix. Never treat a skipped or partial run as a zero score.

Run `python3 scripts/niche_plot.py` to render the comparison chart from the committed gap table.

The reference was cut from [the original log](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53030617365) at `a700b9f`. The [replay](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53097025588) is checked against [all 120 rows](reference.csv). The rolling trace includes the ten pool totals, lineage IDs and parentage, positions and reserves for each step. Inspect any mismatch before reuse. Rust hashing, iteration order and floating point can vary between builds. The replay trace covers the recorded state, never every bit of a controller. Retain any failed seed, compiler version and relevant logs for diagnosis.

## Read the files

| What the player sees | Data and interpretation |
|---|---|
| One mouth | [frames.csv](data/frames.csv) stores centerline vertices from tail to mouth in world coordinates, physical link widths, 25 remaining food values in row order, reserve, instantaneous eat output, cumulative food kept, muscles and other costs. Tick 0, tick 1 and then every six ticks. Shaded bodies are a diagram. No limb, eye or muscle motion is inferred. |
| The bay | [history.csv](data/history.csv) gives live counts at the end of each minute and flows during it. [rates.csv](data/rates.csv) divides total intake by total animal-seconds over (start, end]. `other` combines plants, carrion and hunting. Source shares use gross absorbed energy before capacity loss. |
| The donors | [traits.csv](data/traits.csv) includes decoded measurements for every donor. [bodies.csv](data/bodies.csv) contains arithmetic means by family and minute. `nodes`, `edges` and `latches` are the controller cost counters used by the game. `links` counts mechanical links. `reach` is a cell encounter radius, `gape` enters filtration. |
| Equal food | [individuals.csv](data/individuals.csv) gives reserve changes divided by capacity, averaged across starting poses for the primary dose and empty water. [meals.csv](data/meals.csv) includes all doses and the held condition. `positive` counts donors whose mean net change was positive. `exhausted` counts trials. `effort` is the fraction of observed ticks spent attempting to eat. |
| Winners | [gaps.csv](data/gaps.csv) gives Lorilen minus Belene, separately by food. The interaction is cell gap minus plankton gap. A large interaction can occur with the same winner on both. `screen` uses normalized changes. `absolute` applies the same rule in energy units. |
| A comeback | [census.csv](data/census.csv) and [layouts.csv](data/layouts.csv) include every minute of every contest. `rare` identifies the group starting with two. Counts are cumulative since stocking. `paid_by_children` counts births paid by tank-born parents. `extinct_tick` is zero if still present. `cells` and `plankton` are absorbed amounts. `peak` through `residual` refer to the whole tank and repeat across both family rows. Count them once. The same columns in [rich.csv](data/rich.csv), [rich_layouts.csv](data/rich_layouts.csv) and [fast.csv](data/fast.csv) cover the follow-up supplies. [pairs.csv](data/pairs.csv) scores both starting orders together. |
| Joint lifetime | [duration.csv](data/duration.csv) gives first loss ticks and last census. `lost` is the first lost root, −1 for simultaneous loss, 0 if still together at eight hours. [follow.csv](data/follow.csv) continues rich mixed histories after the fully matched first eight minutes. It ends at the first whole-minute observation of loss or the horizon. |
| A different cost | [intervention.csv](data/intervention.csv) gives paired means. Low and high are absolute net energy under the two settings. Other continuous differences are high minus low. Better, crossover, profitable and exhausted are counts. Rows with minute and root zero pool all donors, giving large censuses more weight. The twelve family-by-minute groups preserve the sampling structure. |

## What is controlled

- [Archive](../../src/forage_trial/niches.rs) body encoding and controller, clear transient state, then import them into the [chamber](../../src/forage_trial/niches/chamber.rs). Founders receive fresh local IDs. Their reserve and mature tissue are a declared initial stock. All of their young pay normal costs.
- In the chamber, all water is unlit and oxygenated. There are no currents, microbial dynamics, plant growth, temperature changes, attacks, scavenging or further founders. A cell is a stationary edible stock that uses the desktop cell route. Plankton lives in the grid. Reproduction, growth and death are enabled only for the population trials. See the [full rules](protocol.md).
- At the beginning of each 15-second supply interval (3.75 seconds under fast replacement), leftover test food leaves and fresh food enters. Bodies leave just after the audited death tick. These are explicit boundary exchanges. The stock check reconciles cumulative delivered food with leftovers at resets, current inventory and removed food. The in-step ledger independently validates every pool to 1e−7. A residual is numerical error, never food created to keep the run alive.
- Neither a controlled tank nor two families descended from one ocean count as independent examples of the evolution of ecological specialization.
