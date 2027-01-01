# FEED-2 · From a meal to a family

[Desktop roadmap](../../roadmap.md#resume-desktop-development) · [Measured results](../../experiments/niches/results.md) · [Run or watch](../../experiments/niches/README.md) · [Existing UI plan](play.md)

## A four-second story for Opus 5.6

Build the guide with `python3 scripts/niche_guide.py`. Watch **Lorilen #1967** on cells. Drag to the end, then switch to **Belene #1983**. Both are real descendants from minute 70 placed in an equal-energy test. The individual was chosen by the middle ID in each family, before seeing the clip.

| What the player can see | Lorilen #1967 | Belene #1983 |
|---|---:|---:|
| Food absorbed and kept from cells | +4.015 | +5.436 |
| Movement | −1.854 | −3.075 |
| Upkeep and signals | −1.707 | −3.885 |
| Reserve change over four seconds | **+0.454** | **−1.523** |
| Same start, switch to plankton | −1.414 | −1.868 |

The bigger eater ran a deficit. Let a player discover that by flipping the food, watching the last successful bite and finding the two costs. Figures round independently. Source positions and reserve paths are in [frames.csv](../../experiments/niches/data/frames.csv). Use the full census for population comparisons.

### The next playable change

1. **Follow a mouth.** When following one animal, pin a small marker to the head in world coordinates and draw its recent path. Use the last observed bite position as the inspection point. The creature center can be in a different tile. Preserve the actual pose at contact before swimming. Put the credit, cost and elapsed time next to the marker on pause. Show “No contact recorded” if the observation is missing. Do not draw a speculative meal.
2. **Ask one question.** Offer “What did it keep?” The compact answer is “Caught 1.50 · Kept 1.36 · Spent 0.91” with actual numbers in play. Expand to the source, resource removed, absorption loss, reserve overflow, motion, resting cost and signal cost. Add tissue growth, attacks, birth payments or other transfers if present in the interval. Separate a single bite from total costs since the previous sample. Label gross and net explicitly.
3. **Make the water explain the difference.** In a split ocean, minerals support production. Loose organics, living plankton and individual cells are distinct things. Follow a tile from mineral uptake to living stock to a bite. Only connect transfers the simulation recorded. Stock changing at two timestamps cannot identify who ate or made it. If matter moved across the tile, show the incoming and outgoing flux or leave that part unknown. For older combined worlds label the combined pool.
4. **Pull back to the family.** Switch the same quantity between diet share, energy per animal-second and paid births. In the minute ending at 60, Lorilen got a larger share from cells (41% vs 30%). Belene got more cell energy per animal-second (0.355 vs 0.193). At minute 70, Belene led on both measures. Try the [recorded census](../../experiments/niches/data/history.csv) before writing the hint. The Families tab in the guide lets the player test both readings. Put the denominator and interval beside the number. When there were zero animal-seconds, display “No animals observed.”
5. **Return later.** A journal entry should read “Belene led with 68 of 94 at minute 70. Two remained at minute 120.” Offer the last paid birth, the steepest decline and the contrary example. Keep the evidence level at “observed” until a controlled contrast is available. Separate animal founding, paying-parent descent, any-parent descent and mates. Never label a familiar color a species or a feeding strategy.

The guide uses recorded joint coordinates, physical widths and energy accounts. It renders a schematic trunk. The ecology owner should instrument authoritative contact and publish an immutable sample first. The UI owner can render a fixture meanwhile. Do not change the default ocean, rescale a jaw, or introduce a scripted specialist to make an example easier to see.

## Why a higher bill might help

All expressions below are for this desktop ruleset. They use stored game quantities. They do not convert the ocean to SI units. See [forage and metabolism](../../src/sim.rs), [genome decoding](../../src/genome.rs), [heat response and absorption](../../src/budget.rs), [swimming](../../src/jointed.rs) and [the ledger](../../src/ledger.rs).

| Quantity | Computation in the measured path | What can go wrong in the display |
|---|---|---|
| Initial energy per tile | `E = cell.current + 12 × (light + gas)` | Adding loose matter or minerals overstates what these test animals can eat. |
| Cell encounter | Mouth distance is checked against `max(5, min(8s, jaw × 8s))` where `s` is decoded size. Bite rate then depends on relative size, bite share, effective effort and dietary efficiency. | Drawing the cell at the body center or showing a preference label as proof of contact. |
| Filtered stock | `fraction = min(1, 2 × gape × stream × dt / tile_area)` where `stream = speed + 7.5 × pump × 2 × 8s`. Strain that fraction times effective eating effort, limited by the gut. | Reporting all stock in a touched tile as a meal. |
| Gut ceiling per step | `0.05 × dt × metabolism × gut_share × haste × vigor` in plankton units | Treating a higher encoded metabolism as pure cost. A bigger ceiling helps only if the mouth can present enough food. |
| Net reserves | Base raw food × absorption, then subtract clipping, motion, upkeep and signals in a four-second solo test. Flesh absorption is at most 0.906. Upkeep includes body scale, eyes, organs, neural costs, temperature and pressure terms. | Showing pre-cap credit or diet composition as surplus. The plotted score uses the change in the actual stored reserve. |
| Birth threshold | `1.25 × nominal reserve × investment` plus a crowding gate. The constant `REPRO_OVERHEAD = 0.25` is authoritative. An older inline description inside reproduction still says 50%. | Confusing a high birth cost with a large brood. The parent transfers part of that cost as endowment. Spacing can veto an affordable birth. |

The acute tests can examine the cost of the actual encoded bundle. Individual cells and plankton both use `FoodType::Nutrient`, but they enter through different operations. Their common input to scent is equal at the start of a matched pair. This does not make the entire sensor vector identical. The mouth, brain and moving body change exposure together. The [cost intervention](../../src/forage_trial/niches/chamber/metabolism.rs) is the check on a single parameter.

## Implementation budget

- For a watched animal only, keep four seconds of poses at 10 Hz with exact bite events, first and last ticks, stable ID and bounded memory. A full mesh per sample is unnecessary. Bound the spine array by the existing link maximum. Store stock and age in a separate low-rate census. The diagnostic raw rows are a test fixture, never an instruction to retain full oceans or thousands of controllers each minute in play.
- Draw from read-only samples. Never call simulation randomness, accelerate creation or give an animal free motion for the camera. Preserve control direction and actual work. A culled creature still pays for its behavior. On a dropped frame keep the tick and true elapsed time. On overflow count dropped observations.
- Capture identical seeds with no observer, one followed body and one open detail panel. Require identical trace and exact food and birth histories. Report median and p95 fixed step, presented frame time, peak memory and ring drops. At 5× the budget is 300 ticks per second. A **proposal** for this observer is below 2% median step overhead with the panel open and zero extra per-animal work when closed. Verify on the target desktop before accepting the budget.
- Build a single pooled spine or strip from the existing joints. Reuse draw buffers, batch by material and keep the mouth and silhouette across detail levels. Skip expensive fringe and appendage detail at distance. No per-genome Blender exports. Use the [art brief](art.md) for the actual game look, scale and shot matching.

## Next ecology experiment

**The question.** At the richer supply, changing one parameter of the same animal gives two profitable options in 321 of 378 cases. In every mixed tank one family still disappears. Can a resident change the food left for its competitor in a way that favors a rare arrival? Distinguish three possibilities before editing the default rules.

1. **Food disappears before a mouth can use it.** Start from the [paired refill results](../../experiments/niches/results.md#put-two-against-ten-then-swap-them). Compare 6 per tile every 15 s with 1.5 every 3.75 s. Both deliver 90 energy/s. On the same schedule, add a separate treatment carrying leftovers forward with measured outflow. Track initial inventory, additions, exports, depletion and final stock in each 15 s block. Report concentration through time, occupied tiles and animal-seconds. Equal delivery alone leaves standing stock and exposure unconstrained.
2. **A mouth cannot convert the opportunity.** In the test harness, sample just before feeding and record mouth coordinates, cell distance, edible stock, requested effort, gut limit and reserve headroom. Record actual resource debit, clipping and paid costs after feeding. For a contested item record availability before the first consumer and immediately before this animal. Keep attempted, reachable, processed, retained and surplus separate. Include one animal alone and matched groups held at fixed density for the first block. Rotate starting slots and iteration order in paired test copies. A large order effect deserves investigation before a new trait.
3. **Each can live alone, but one wins even when common.** Run each resident by itself through full turnover. Before introducing any donors, require several consecutive turnover windows with persistent paid births and bounded, approximately stationary abundance and consumption. Freeze the windows and drift tolerance before examining introductions. Preserve any resident failures. Branch the same state into a resident-only control, two marked relatives and two marked outsiders, matching entry geometry, tissue and reserve cost. Record all imports. Exchange resident and outsider. Start with inherited copies and mutation off, then repeat with ordinary mutation and mating. Track both parents and follow admixed offspring separately.

### Decision and return to the ocean

- Score change in absolute abundance, change in frequency and births paid by descendants over predeclared windows. Plot every introduction beside its marked-relative control. Count extinctions explicitly, including zeros before first reproduction. Estimate growth while rare over whole refill cycles. Keep any log growth estimate conditional on survival separate from extinction probability. If residents cycle, vary introduction phase. Report paired uncertainty across independently seeded residents, keeping repeated windows and both directions together.
- Require repeated gains above the marked-relative comparison in both directions, resident turnover, no cap contact and persistence beyond the early gain. Reverse the food contrast, shuffle donors and check whether the proposed advantage disappears. A single positive pair advances no rule. Retain failed draws. Do not award fitness for family identity or location.
- In development oceans, substitute local production, nutrient transport and grazing for the dispenser. Compare the same fluxes and costs with the full lifecycle, currents, predation, decay and accounting enabled. Try independent origins before locking the [overnight criteria](overnight.md#night-2--evidence-for-increasingly-strong-claims). Keep 62001–62016 unseen for confirmation. Report survival and family loss even if energetic evidence fails.

**Player payoff.** In Comeback choose draw 3, mixed food, supply 6. After eight minutes ask “Would you bet on the smaller family now?” Reveal its loss at 27 min 23 s, then swap the rare family and show its loss at 37 min 23 s. The first view gives the player a reason to care. The next view should show where the last successful meal occurred, what was left there and when a descendant last reproduced. Show unknowns until those events are recorded.

## Research behind the decisions

- [Østman, Lin and Adami, *Trade-offs drive resource specialization and the gradual establishment of ecotypes*](https://arxiv.org/abs/1310.8634) vary supply and trade-off strength in a model. That motivates changing the rate and placement of food separately from the inherited setting. Their fitness formulation differs from these moving, paying animals.
- [*A practical guide to characterising ecological coexistence*](https://doi.org/10.1111/brv.70079) explains the resident-state assumption behind invasion growth rates. These short simultaneous starts are a screening test. A gain at low initial frequency can be transient.
- [Thrive’s Patch Map](https://wiki.revolutionarygamesstudio.com/wiki/The_Patch_Map) makes a world navigable through connected places. Here, save a pair of places and return to them at matched ticks. Keep the numerical simulation continuous across those labels. The player never has to leave the scene to inspect the water.
