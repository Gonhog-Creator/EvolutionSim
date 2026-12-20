# How many creatures can the ocean sustain?

Set the first scale target at **5,000 active swimmers**, then 10,000. Measure a separate **100,000 visible items** scene containing bodies, stems, food, microbes and individual moving parts. A sprite, a joint, a neural network and a full organism are different workloads. A claim of 100,000 active swimmers needs a run with that many independently simulated brains, bodies and resource budgets.

## What the existing benchmark misses

[The current benchmark](../benches/sim_step.rs) uses a nutrient-rich grid and a reduced update schedule. Its [5,000-creature median](../benches/baseline/sim_step/update/5000/estimates.json) is about 8.64 ms. Several details limit what we can infer.

- The [default cap](../src/config.rs) is 500. The fixture sets the seed but leaves that cap unchanged. At or above the cap, [reproduction](../src/sim.rs) exits before its spatial checks. The large cases therefore cannot demonstrate the cost of a growing population.
- It starts from evenly spaced, random founder genomes in a square 1,800 world units wide. The default world spans 2,400 units. Clustering around a food patch changes neighbor cost sharply.
- It uses simplified nutrient regeneration, omits ordinary plant growth and rendering, and measures a tick after 60 warm-up steps. It does not represent an aged world with complex evolved brains. The fixture takes ownership of the app during the timed closure, so destruction can also affect timing. Use a borrowed fixture or return it for disposal outside the measured interval.
- A 60 Hz simulation has 16.67 ms per tick at normal speed and 1.67 ms per tick at true 10× speed. A quick headless tick alone cannot establish smooth interactive performance.

## First change and how to check it

A creature ready to reproduce used to scan all candidate positions until finding a blocker. When space is abundant, 10,000 potential parents could inspect almost 100 million other positions per tick. The new `ReproductionSnapshot` indexes the same pre-payment positions in 64-unit cells. The normal personal-space range of 10–60 units needs at most nine buckets. The exact strict distance test is unchanged. Each cell stores the current position because the perception grid can predate movement. The existing mate-selection query and its tie ordering are unchanged.

The following figures count possible directed neighbors before early exits or exact distance checks. They come from an independent arithmetic model, with all creatures eligible and spare population capacity. For reproduction, lay out the first N row-major points of a square grid with ceil(sqrt(N)) columns. Start at (−width/2, −width/2), use spacing width/columns, and count other points in each 3 × 3 cell neighborhood after flooring both coordinates divided by 64.

| Creatures | Square width | All other candidates per parent | Mean candidates in nine cells |
|---:|---:|---:|---:|
| 5,000 | 2,400 | 4,999 | 30.29 |
| 10,000 | 2,400 | 9,999 | 60.47 |
| 10,000 | 9,600 | 9,999 | 3.00 |

These numbers measure candidate counts only. Rebuilding buckets costs time even with no eligible parents. Dense aggregations can still produce quadratic worst cases. Compare against the parent revision at the same population, density and birth activity before declaring a speedup.

Run `cargo test --locked --lib personal_space_` for boundary, self-exclusion, relocation and randomized comparisons to a full scan. Run `cargo test --locked --lib golden_snapshot_regression` without regenerating fixtures. An optimization that changes descendants needs investigation.

## Proposed measurement protocol

1. **Preserve the legacy baseline.** Add separately named cases for 500 / 2,000 / 5,000 / 10,000 creatures. Use fixed-density and fixed-area series, then a clustered feeding patch. Include saturated, low-energy and actively reproductive fixtures. For active births, set the cap to twice the initial count and verify positive attempts and completed births. Record living count before and after each sample. Time setup and teardown separately.
2. **Use production systems.** Run the same seed, fixed ticks and command log in headless and desktop modes. Include full fields, contact solving, growth, decay, founder generation and histories. Also benchmark a saved mature world with its brain and body complexity recorded. Verify the checkpoint can resume before relying on results.
3. **Declare the machine and load.** Record revision, Rust version, release flags, CPU, worker count, GPU, resolution and camera zoom. Measure at least three runs per case after warm-up. Report median and p95 tick duration, achieved updates/s, p95 frame time, peak and steady resident memory, save duration and bytes, and any missed deadlines. Log active links, contact pairs, neighbor counts, brain connections evaluated, plants, buds and draw calls. Track pauses and periodic saves separately.
4. **Test the overnight experience.** Run a fixed seed for a full night on reference hardware. Record simulated age and wall time separately. Check for runaway memory, permanently saturated populations, extinction hidden by new founders and loss of family data. Compare to an uninterrupted control after restart at matching ticks. Surface a short list of genuinely unusual events with supporting measurements and replayable checkpoints.

## Where to spend the next millisecond

- **Physics and perception.** Keep compact link arrays and one coarse body bound. Resolve exact contacts on nearby pairs. Keep crowded-cell and maximum contact counts visible. Refresh moved candidates before physical interaction.
- **Brains.** Measure work as active connections × evaluations. Group similar layouts when profiling supports it. If reducing controller frequency, make the rate part of the rules and test the impact on behavior and learning. Camera position must never affect an animal's intelligence.
- **Plants.** [The current sway pass](../src/plants.rs) scans every bud for each plant. Index attached buds by plant and update edible positions at fixed ticks. Interpolate only the displayed pose.
- **Rendering.** Batch repeated parts and shade distant bodies as compact silhouettes. Test with the entire world in view. Preserve the same biology when zoomed out or minimized.
- **History.** Keep birth and death records compact, aggregate routine observations and capture short motion traces for selected animals. Measure retained bytes per simulated day. Avoid copying every neuron, joint and field into an unbounded timeline.
