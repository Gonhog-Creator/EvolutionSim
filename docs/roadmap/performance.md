# More life per second, with the same ocean

[Roadmap](../../roadmap.md#resume-desktop-development) · [Overnight protocol](overnight.md) · [Rendering brief](art.md) · [Earlier scale plan](../scale.md)

The reference product is a saved desktop ocean with the full ecology and observer tools. Preserve three independent numbers in every performance claim. **How many animals the food web sustains**, **how many full animals the machine can step**, and **how many things it can draw**. Never turn a cap, a refill test or a cell count into an ecology result.

## PERF-4 · Make the speed label true

At 60 fixed updates per simulated second, a wall second has to cover all simulation work, render submission, UI, saving and idle time. Proposed targets, before profiling on a named reference desktop:

| Requested speed | Required updates/s | Maximum mean ms/tick with nothing else running | Target with 25% of wall time reserved |
|---|---:|---:|---:|
| 1× | 60 | 16.67 | 12.50 |
| 3× | 180 | 5.56 | 4.17 |
| 5× proposed | 300 | 3.33 | 2.50 |
| 10× | 600 | 1.67 | 1.25 |

These are throughput budgets. A single slow frame can still ruin a close-up. Begin with the existing 500-animal stress case at 1× and 3×. Add 5× as a **measured target**. A new label alone is a bug. [queue_speed_ticks](../../src/sim.rs) only assigns extra time to 3 and 10. Passing `PREVIEW_SPEED=5` now will not test a real 5× mode. Replace the duplicated speed choices in the accumulator, hotkeys, buttons, HUD, preview and tests with one enumeration. Preserve 10× for comparison while it remains useful.

**A hidden ceiling.** [main.rs](../../src/main.rs) limits virtual delta to two fixed steps before scaling. At 60 Hz, that is about 33.3 ms. A renderer throttled to 10 updates of the app per second can therefore deliver only about 20 base ticks/s, or 100 ticks/s at a future 5×, if the simulation is still driven by that frame loop. A low-frame-rate overnight mode must keep the simulation pump running independently. Verify on the shipped OS. Bevy [v0.18.1 WinitSettings](https://github.com/bevyengine/bevy/blob/v0.18.1/crates/bevy_winit/src/winit_config.rs) and [virtual time](https://github.com/bevyengine/bevy/blob/v0.18.1/crates/bevy_time/src/virt.rs) describe scheduling preferences. They cannot guarantee delivery during minimization or sleep.

- Show requested speed, achieved simulated seconds / active wall second, completed ticks, rendered frames and discarded or deferred time. Record rolling 10-second and per-hour values. Pause, sleep and loss of focus are different events. Never skip metabolism, motion or births to make the number look better.
- First run the desktop with presentation disabled but the same fixed schedule. Then try an explicit tick driver in a separate runner. If needed, a single simulation owner can publish bounded immutable display snapshots. The renderer can drop an obsolete view. Only the simulation owner applies ordered player commands at a recorded tick. Keep the old path until identical endpoints are shown.
- Proposed acceptance for a supported speed on the declared configuration is ≥95% of requested ticks over each active ten-minute interval and <1% discarded active time. At 1080p and 1× aim for 60 displayed frames/s, p95 frame time ≤20 ms, p99 ≤33 ms. At 5× aim for ≥30 displayed frames/s and p95 ≤40 ms. Report worst pauses, autosave p99 and missed windows separately.

## Workloads that expose different costs

1. **Natural.** Medium Volcano at first light, first animal, minute 40, hour 2 and a mature checkpoint. Repeat with Terraces. Preserve actual animal, plant, cell, stem, fruit, carcass and spore counts. Record solved links, limbs, joint substeps, active neural edges and visible meshes. Include both booming and dying worlds.
2. **Controlled.** Use [crowd_trial](../../src/crowd_trial.rs) at floors 0, 100, 250, 500, 1,000 and 2,000. Graduate to 5,000 then 10,000 **full agents** only after measuring the preceding tier. Record inserted and achieved counts, density, body distribution, time outside `app.update` and cap overrides. Refills with freshly drawn bodies understate a mature world's long-link and recurrent work.
3. **Worst situations.** Match population while alternating dispersed versus clumped at one food fall, one large mat, a crowded passage, a carcass pile, tide reversal, many active species and 1/3/6/7/12/24-link bodies with and without limbs. Vary map area at fixed density and density at fixed area. Test 50, 200 and 600 plants separately. A 100,000-item draw test is a different label.
4. **Rendered.** Same saved tick and camera paths across full-map, habitat, close-up and a crowded close-up. Repeat with Charts, brain, one field layer, recap and no panels. Measure native release builds, VSync off for profiling and on for the player trial. Include unfocused and minimized wall time. Vary the display rate without changing the simulation.
5. **Long history.** Pair an old and a new ocean with comparable living counts. Capture resident memory, bytes written per simulated hour, snapshot size and peak load memory. Plot time per tick against both current and cumulative lives. Use a no-render control, a no-recording control and the production run.

Start from [the short recipe](overnight.md#reproduce-the-short-baseline) and [the scene commands](art.md#capture-the-real-scenes). Reuse [the performance export](../../src/save.rs). Log CPU model, OS, GPU, drivers, compiler, profile, worker count, resolution, speed, seed, settings and SHA. Warm up, reuse a checkpoint, alternate builds A/B/B/A then B/A/A/B. Compare the same tick spans. Instrument CPU elapsed time, GPU timing if available, p50/p95/p99, worst frames, high-water memory and ticks/s. Include the actual per-run distribution. A timing difference smaller than run-to-run variation stays inconclusive.

### Why the old numbers seem to disagree

- [PERF-1](../../roadmap.md#progress-and-reasoning) recorded a typical 3.6 ms **frame** in a particular 500-animal trial and showed scheduling overhead mattered. [Previous baselines](../scale.md) include an 8.64 ms **reduced update** at 5,000. Neither is a current production guarantee.
- [Many forms](../research/first-forms.md) measured 1.66 versus 2.01 ms per update despite fewer animals. With no other work that is about 602 versus 498 updates/s. The first number leaves almost no slack at 10×. Both are inside the proposed 5× mean budget for those specific trials. Recheck with full rendering and saves.
- A mean step time excludes frame grouping and OS scheduling. The desktop [preview](../../src/bin/render_game.rs) can report 600 frame samples after five simulated seconds when `PREVIEW_CROWD` is on. Use it for quick regression checks. Measure all-night percentiles separately.

## Profile in this order

| Where to measure | Hypothesis and first change if confirmed | Regression to catch |
|---|---|---|
| [Life trial](../../src/life_trial.rs), [analytics](../../src/analytics.rs), [history](../../src/lineage.rs) | Remove full-history scans in the observer. TimeSeries compresses above 108,000 points. Species histories append independently. Keep hierarchical buckets with count, sum, min, max, first and last. Archive immutable events separately. | Extinction followed by recolonization within one bucket must still appear. A sample average can hide a zero. |
| [Save](../../src/save.rs) | Split snapshot capture, serialization, write, flush and index timings. If synchronous stalls dominate, freeze one complete tick and serialize that owned snapshot on a bounded worker. Coalesce obsolete autosaves only. | Preserve manual saves, last verified snapshot, action order, disk errors and consistency across both restore paths. Bound simultaneous copies and memory spikes. |
| [Spatial search](../../src/spatial.rs), [sensing](../../src/creature_ai.rs), [foraging](../../src/sim.rs) | Count neighbors visited, candidates rejected by type, cache misses and allocation bytes, especially at dense food patches. Reuse buffers, separate hot columns and broad-phase on edible extents before exact mouth contact. | Equal-distance ties, dead but edible limbs, a just-depleted fruit and a moved target. Preserve visibility and deterministic ordering. |
| [Chains](../../src/chain.rs), [swimming](../../src/jointed.rs) | Measure cost per link-count bucket across the compact solver boundary. Shape already caches static terms. If long bodies dominate, prototype an articulated or banded solve beside the dense reference only when the equations permit it. | Momentum and work, contact, mirror symmetry, a passive hinge and double-substep convergence. A changed trajectory is a model change. |
| [Water](../../src/world.rs), [currents](../../src/currents.rs), [plankton](../../src/plankton.rs) | Profile field passes by tile, wet fraction and solver iterations. Flow solves every six ticks and carrying has its own cadence. Reuse topology masks, face lists, stencil buffers and light lookup data. Invalidate after a passage opens. | Never freeze a dark or offscreen basin. Check shared boundary flux, mixing across a newly opened wall and oxygen minima. |
| [Brains](../../src/neural.rs), [NEAT](../../src/neat.rs) | Group identical layouts, reuse scratch storage, cache compiled topologies and only evaluate enabled edges. Measure the crossover where parallel overhead exceeds savings. | Preserve per-animal latch and recurrent state, bilateral sensing, mutation order and exact ties. Brain display must never advance state. |
| [Draw paths](art.md) | Count meshes touched, vertices uploaded, material switches, transparent overdraw and UI copying. Prioritize the largest measured cost on a real scene. | Camera changes must leave physical traces identical. Compare picking at every level of detail. |

[Factorio's belt optimization](https://www.factorio.com/blog/post/fff-176) is a useful case of storing the quantities that change. Apply it to stable mesh topology, rigid tile boundaries and event histories. The positions of independently swimming animals and the chemistry of unseen water still evolve.

### Stop conditions

- For a performance-only patch, compare identical fixed-tick traces, ecosystem totals and a representative save/reload. If arithmetic moves, isolate it as an explicit numerical experiment and test both convergence and ecological distributions. Avoid changing algorithms and balance together.
- Seek a repeatable saving larger than noise on the targeted bottleneck. Investigate a >5% sustained throughput loss or >10% p95 increase on an unchanged workload. Publish failed comparisons too. These are suggested review thresholds alongside the existing CI policy.
- For a long run, require bounded queues, no growing orphan counts, no unbounded hot history, and successful recovery under pressure. Start with a target of <5% resident-memory growth from hour two to hour eight at comparable live load, with explicit allowance for measured bounded caches. Report peak and disk rate separately. Do not hide telemetry loss to meet the target.
- Grow natural populations by increasing independently productive area or improving credible energy transfer, then test whether selection and spatial variety change. Raising a rarely reached cap cannot by itself feed the ocean. Do not lower solver quality for successful lineages or simplify distant organisms based on camera position.
