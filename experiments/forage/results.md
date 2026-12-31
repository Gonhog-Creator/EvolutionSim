# What swimming bought in Volcano Bay

31 December 2026 · Desktop, headless · [Recorded bays](watch.html) · [Reproduce](README.md) · [All comparisons](measurements.md) · [Roadmap](../../roadmap.md#resume-desktop-development)

**Swimming can pay. The return varies sharply across worlds.** With an identical opening, swimmers kept more food than drifters in all eight native-water comparisons. They finished ahead on food less muscle cost in six. That misses our [predeclared seven-of-eight threshold](protocol.md). Keep the current movement and energy rules. The next useful test is whether choosing a direction helps when the cost and amount of movement are matched.

![Extra food and muscle cost for each native-water seed. Six food gains exceed the cost and two fall short.](swimming.svg)

## What changed the answer

Measured over the two minutes after marking. Each value below is a median of eight paired differences, with one vote per seed. The margin accounts for work by the muscles. It excludes metabolism, other upkeep, growth, parent payments and later strike income. A positive margin alone cannot demonstrate a viable life.

| Swimmers minus drifters | Median difference | Worlds above zero |
|---|---:|---:|
| Ordinary food kept per living animal-second | +0.08170 | 8/8 |
| Extra muscle cost per living animal-second | +0.03031 | 8/8 |
| Margin after muscle work | +0.05139 | 6/8 |
| Young per 1,000 living animal-seconds | +1.007 | 7/8 |
| Marked descendants born after cutoff who then bred | +1 | 5/8, one tie |

The median of differences can differ from the difference of medians. The [world table](data/short.csv) preserves the components. In seed **61007** swimming added 41 young and 19 first-time breeders. In **61008** the margin increased by 0.06394, yet there was one fewer birth and two fewer new breeders. In **61006** and **61009** the cost outweighed the extra food. That distinction belongs in the player’s story. A successful meal and a successful lineage answer different questions.

### What a mouth can collect

1. **Travel and filtration have different effects.** The estimated share of the pre-limit plankton offer contributed by speed was only 1.27% in the median swimming world. Holding motion available while removing speed from filtration reduced gross plankton income on 7/8 seeds, by a paired median of 0.01056 energy per animal-second. The reproductive rate improved with speed in just 3/8 comparisons against this control. A small first change can alter later competitors, positions and family composition.
2. **Individual cells are worth tracking.** In the broader swim-versus-drift comparison, gross cell energy increased in 7/8, with median improvement 0.04560. The corresponding median for living plankton was 0.03756. Source values are before diet and storage adjustments. The difference in these medians cannot allocate the exact reserve advantage to one source. Distinguish moving into new contacts, generating useful thrust, and steering toward a cue.
3. **A body can sense one tile and eat from another.** Their tiles differed on a median 36.4% of observed animal ticks among swimmers. The median fraction of ticks with some plankton at the mouth was 100%. Mere presence tells a player little. Show how much passed the feeding apparatus, how much was debited, and what reached the reserve. The ledger recorded zero capacity overflow in every short world. The approximate unit-haste throughput comparison flagged 24.3% of attempts over living plankton. This estimate precedes diet locks, other mouths and actual uptake limits.
4. **Low reserves remain common.** Median exposure below 30% of nominal reserves was about 80% for both swimmers and drifters. A count of low-reserve ticks cannot tell whether a particular animal recovered. Follow individual transitions before displaying a starvation rescue.

## Does placing the food differently matter?

The [short comparison](measurements.md#rearranging-the-same-stock) moved existing pairs of producer stocks within rows of wet tiles. The exposed material stayed paired at each move. Drifters and swimmers could then deplete or regrow that material differently.

- Interleaving rich and poor parcels raised swimming's relative margin compared with fixed patches in **4/4** seeds, by a median **0.04166**. Shifting a patch every 15 seconds raised it in **3/4**, by **0.01803**. Both reached the exploratory trigger.
- This can happen because drifters do worse. In seed 61002 the swimmers’ margin fell by 0.0033 when food was scattered. The drifters’ margin fell by 0.0644. Swimming became comparatively more valuable even though the swimmers earned a little less. In 61005 swimming lost to drifting under every manipulated layout.
- The scattered treatment roughly doubled the adjacent-stock difference. Median producer growth for swimmers was 1,579.0 in fixed patches and 1,579.8 under scattering. The comparison preserves stock at each rearrangement. Subsequent integrated resources were not held equal. The stricter question about divergence under identical external supply remains open.

### A longer run on four fresh seeds

The [20-minute follow-up](measurements.md#ten-times-the-treatment-duration) repeated the direction for **scattering in 3/4** under the [same scoring rule fixed for this follow-up](replication.md). The median improvement in swimming relative to drift was 0.06595. The differences ranged from −0.06430 to +0.48544. The shifting treatment was mixed at 2/4, with median −0.01089. All 24 worlds are included.

**The best energy margin did not consistently predict the most animals.** In all four seeds with active swimming, the scattered world ended smaller than its fixed-patch counterpart. For instance, 61010 produced 589 young under scattering versus 370 in a fixed patch, but finished with 32 animals versus 66. Check turnover, competition and age structure before balancing to a single rate. The full-interval difference uses observed animal time, so a short-lived population can score highly before vanishing.

- Drifting animals disappeared in 61010 with a shifting patch and 61012 with a fixed patch, leaving 120.20 and 94.17 empty seconds respectively. The last two-minute shifting comparison for 61010 is unmeasured. No zeros were substituted for missing rates.
- By the last two minutes, only two of four scattered-versus-fixed differences remained positive. This result warrants a matched encounter experiment. It cannot establish stable ecological divergence. The median integrated production in swimming worlds differed substantially by layout, about 13,887 for scattered food versus 14,791 for fixed patches. A future equal-supply treatment needs a common imposed production history and explicit accounting of any unclaimed supply.

## Can the original families keep going?

**Yes for two simulated hours on these three seeds.** We marked residents at minute 20. Within each seed the three histories matched through marking. By minute 120 every marked individual had died. Their descendants continued breeding in every world, including all six with animal founding closed. No two-hour world spent any treatment tick empty. Cell respawn remained enabled.

| Seed | Marked animals | Animal founding closed, final population | Paying roots at mark → end | New breeders in the last hour | Deepest living generation |
|---|---:|---:|---:|---:|---:|
| 61001 | 115 | 67 | 6 → 1 | 772 | 82 |
| 61002 | 92 | 60 | 7 → 2 | 690 | 73 |
| 61003 | 124 | 125 | 11 → 1 | 1,129 | 76 |

Breeders count first payments made during the hour by marked-line descendants born after marking. Generation counts follow individual parents back to their founders. They can increase several times during a single animal's life. Closing plant founding as well gave endpoints of 47, 46 and 87 animals. With both types of founding open, resident paying lines accounted for 52 of 52, 58 of 68 and 77 of 78 animals respectively, despite 52, 229 and 82 new animal origins after marking.

**None of the nine worlds had two paying families that met the diet screen in even one complete block.** The [repeated-screen requirement](README.md#files-in-a-run) is stricter still. This test groups light and gas producers, uses assimilated income before storage limits and can miss strategies inside a family. Lineage takeover is clear. The possibility of other specialized behaviors remains open.

### Watch 61002 change hands

Open [the field notes](watch.html), choose seed **61002**, select **Close animal founding**, and compare minutes **60, 70 and 120**. Family 19 leads at minute 60 with 23 of 39 animals. Family 629 takes the lead at minute 70 with 68 of 94. At minute 120 family 19 has 58 of 60. This is a real change of leadership. A single endpoint hides it.

During minutes 50–80, the two families each accounted for about half the living animal time. Family 19 drew slightly more energy from cells and family 629 led with plankton. Both produced young that went on to breed. Yet their food shares overlapped by **83.3%**, then **78.7%** in minutes 80–110. The candidate ceiling was 60%. Family 19 accounted for **95.0%** of the final ten minutes of animal time. Reuse this [recorded contest](data/diets.csv) to test a family inspector and as a starting point for a transplant. A player should be able to see a rival rise and fall without being told that new species have appeared.

## Checks and provenance

[The original observer](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53028179179) reported 15 animals and 12 families at minute one and 21 animals and 15 families at minute two on 61001 with founding open. The [commissioning trial](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53029477423) reproduced both counts. The cumulative measured trace with and without the new within-tick probes matched through 7,200 ticks. The bare arm retains the ledger and end-of-tick census. This comparison does not certify complete physical state equivalence.

| Study | Frozen plan | Build and jobs | Records |
|---|---|---|---|
| Native and three water treatments | [61002–61009](protocol.md) | [c902d7a](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53030467891) | [Manifest and log hashes](data/short.json) · [48 endpoints](data/short.csv) |
| New seeds and longer water exposure | [61010–61013](replication.md) | [5684767](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53032110057) | [Manifest and log hashes](data/repeat.json) · [24 endpoints](data/repeat.csv) |
| Turnover under three founding rules | [61001–61003](founding.md) | [a700b9f](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53030617365) | [Manifest and log hashes](data/long.json) · [Nine endpoints](data/long.csv) · [History](data/history.csv) · [Leaders](data/leaders.csv) · [Diets](data/diets.csv) |

**81 measured worlds, 6,480,000 fixed updates, 30 simulated hours in aggregate.** No measured treatment reached the 500-animal cap. All measured opening traces matched within seed and study. The largest observed absolute per-pool residual was 1.26 × 10⁻¹¹ or less against the 10⁻⁷ limit. [Diagnostics](measurements.md#diagnostics) include the repeated energy and crowding rejection checks, which are not counts of unique rejected animals. Mutation refusals and exact cap refusals still need instrumentation. Two ecological extinctions are included as results. There were no failed measured worlds.

For the nine two-hour jobs the median driver time was about **39 minutes** per world including initialization. Median observed treatment speed was **191 ticks/s**, about **3.18×** model time on shared Ubuntu workers running three worlds concurrently. Differences from the serial short runs include workload, population and hardware. They do not isolate the cost of any one system. The reader is offline. No probes run during ordinary play.

**Overnight status remains open.** Each long trajectory covers two simulated hours, with no in-game save, suspension or rendering. The [next stage](../../docs/roadmap/overnight.md#night-1--distinguish-wall-time-from-model-time) needs checkpoint and replay parity, memory measurements, further independent seeds, eight-hour per-world trials and a real unattended Watch session. No assumption of continuous 5× speed enters this conclusion.

### Verification

- [Desktop regression and launcher](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53032464884) passed formatting, Clippy with warnings denied, the locked all-features library and integration suite, 33 Python checks and eight smoke worlds. The library reported 504 passed and 45 ignored. The Cargo integration target added another passing test.
- [The short study](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53030467891) also ran the three-minute deterministic soak, three-minute ecosystem bootstrap stress test and the standalone ocean check. The long, environment-dependent ignored tests were selected by name. The separate ocean's results do not enter any of the desktop tables.
- [Reader check](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53051370129) regenerated the archive in memory and exercised the controls in Chrome at widths of 1,280, 390 and 320 pixels. The reader changes only the view of recorded data. No game UI or live desktop playtest was involved.

### Next experiments for the agents

1. **FEED-1.** At the authoritative contact site, log the mouth tile, nearby cells, attempted effort, diet rejection, competitor removal, effective throughput, debit, waste, overflow and credit for a selected animal. Keep a bounded ring around failed and successful incidents. Start with seeds 61006, 61007 and 61008. The [existing logger](../../src/forage_trial.rs) provides population context and the cost of the stroke.
2. **Behavior.** Compare swimmers with real cues against matched siblings receiving shuffled or reversed directional cues. Preserve motor cost, pumping, current and available food. Test the sign of progress relative to water and the time to the next paid birth. The [earlier steering experiments](../../docs/research/going-to-food.md) asked whether a supplied heading helped. The present experiment tests whether motion helps at all. The two can give different answers.
3. **Niches.** Before claiming divergence, record retained diet by sub-branch, track habitat and hour, compare inherited strategies under identical offered histories and transplant siblings across habitats. Require successful descendants and persistence under rare reintroduction. Repeat on independent seeds. Keep the [confirmation set](../../docs/roadmap/overnight.md#night-1--distinguish-wall-time-from-model-time) unused until those decisions are frozen.
4. **PLAY-12 and PLAY-13.** Let players follow a feeding mouth, then a paying lineage. Include both successes and failed opportunities. Translate the two-hour reader into a pinned-family history with an explicit unknown state where the transaction is missing. Retain a separate marker for contributions through a mate. Avoid claiming that the animal intended to forage or that the player witnessed adaptation from a single trace.
