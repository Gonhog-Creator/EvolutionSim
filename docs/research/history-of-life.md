# Our ocean beside the history of life

What did the big steps of early life need, which of those needs does EvolutionSim have, and what is failing? The aim is to repair causes. Nothing here asks for a rule that makes a Cambrian explosion happen.

## The short answer

1. **Hunting cannot pay.** In 12 half-hour oceans the median number of animals killed by another animal was 0, and the highest was 1. Predation is a leading explanation for both early multicelled life and the Cambrian arms race.
2. **Our cells cannot become animals.** A microbe that turns into an animal gets a random genome. Nothing a cell evolved carries over, so the steps from cell to complex cell to body are skipped, not taken.
3. **Staying together protects nobody.** An animal eats a cell in a colony as easily as a single cell, so clumping only costs.
4. **We run few animals for few generations.** About 55 at a time and 11 generations in half an hour.

## Step by step

| Step on Earth | What it seems to have needed | What we have | Verdict |
|---|---|---|---|
| **Complex cells.** Estimates of when range from [2.2 to 1.5 billion years ago](https://pmc.ncbi.nlm.nih.gov/articles/PMC10505794/) to later, and whether oxygen drove it [is disputed](https://www.nature.com/articles/s41559-022-01733-y). | Cells that take in other cells, as prey or as partners. One view holds that the complex cell [came out of predation among simple cells](https://www.cambridge.org/core/journals/the-paleontological-society-papers/article/origins-and-early-evolution-of-predation/54E8168EC25E08AFCAEF69C63A49C491). | Six genes per cell. No cell can eat or take in another. | **Missing** |
| **Many-celled bodies.** Arose many times. | A reason to be big. Under a predator that swallows small cells, single-celled algae [became multicellular in 2 of 5 lines within about 750 generations](https://www.nature.com/articles/s41598-019-39558-8), and in none without it. | Cells can stay attached. Selection [reduced attachment](../origins.md#colonies) in 15 of 16 chambers. No size is safe from a mouth. | **Blocked by a rule** |
| **Better food for larger life.** Algae [rose 659 to 645 million years ago](https://www.nature.com/articles/nature23457), which may have passed more energy up the food web. | Producers that feed grazers, which feed hunters. | Plants reproduce since today. Animals still take 75% of their food as dissolved matter straight from the water, 15% from microbes, 7% from plants and 2% from flesh. | **Bottom rung only** |
| **The Cambrian explosion,** from about 540 million years ago. | A genetic toolkit that [existed tens of millions of years earlier](https://repository.si.edu/items/95cca09e-65e7-4489-b50f-059f89d9bc2b), a permissive environment, and new ecological ties. [Oxygen and carnivory](https://pmc.ncbi.nlm.nih.gov/articles/PMC3746845/) may be linked: hunting takes oxygen. | The toolkit is there: links, fins, limbs, eyes and brains are all inherited. The ecological ties are not. | **Toolkit without a reason** |
| **Growth in size.** The largest living thing grew by [16 orders of magnitude, mostly in two jumps](https://pmc.ncbi.nlm.nih.gov/articles/PMC2607246/), at complex cells and at animals. | Each jump followed a new kind of organization. | Living adults differ about 5 times in the size gene. The range is fixed by the genome. | **Capped** |
| **Pace.** Arthropods evolved [about 4 to 5.5 times faster](https://www.adelaide.edu.au/news/news64664.html) in the Cambrian than later. Still fast only by geological standards. | Large populations and time. | 25 generations an hour. The algae above needed about 750, and [yeast reached millimeters after about 3,000](https://www.nature.com/articles/s41586-023-06052-1). | **Too short to judge** |

Order matters more than dates. Causes on Earth are debated, and most scientists expect several to have worked together.

## What was measured

Twelve oceans, 30 minutes each, seeds 801 to 812, with jointed bodies, real energy, heritable microbes, currents and tides. This is a description, so there are no p-values. [Script](../../experiments/reef/ocean_life/milestones.py), [rows](../../experiments/reef/ocean_life/milestones.csv).

| Median of 12 oceans (lowest to highest) | Before plants reproduced | Now |
|---|---:|---:|
| Animals at the end | 42 (25 to 115) | 55 (27 to 108) |
| Share of food from dissolved matter | 78% | 75% |
| From microbes | 19% | 15% |
| From plants | 1% | 7% |
| From flesh | 1.5% | 1.6% |
| Animals killed by animals | 0 (0 to 1) | 0 (0 to 1) |
| Died of hunger, of age | 65%, 35% | 62%, 38% |
| Flesh of the dead that gets eaten | 3.5% | 4.3% |
| Newcomers among all animals that lived | 37% | 39% |
| Energy newcomers bring, compared with all food eaten | 25% | 22% |
| Deepest generation | 11.5 | 11 |

The two columns also differ in tides, vents and seeps, so they do not measure plants alone.

## Why hunting fails

`budget::tests::hunt_survey` pairs random adults. The prey never flees and the hunter never misses, which is the best case.

| Hunter's size against prey | Pairs | Can kill at all | Seconds | Strikes | Energy spent | Flesh gained |
|---|---:|---:|---:|---:|---:|---:|
| Under half | 5,621 | 74% | 80 | 69 | 288 | 30 |
| Half to equal | 9,348 | 89% | 50 | 41 | 541 | 29 |
| Up to twice | 9,295 | 98% | 29 | 22 | 431 | 22 |
| Up to 4 times | 4,288 | 100% | 20 | 15 | 320 | 13 |
| Over 4 times | 1,295 | 100% | 18 | 14 | 342 | 9 |

**Not one of 29,847 pairs pays.** Medians are for pairs that can kill. Three rules cause it.

- **Health ignores size.** Every animal has 80 to 200, so a speck is as hard to kill as a giant.
- **Prey cannot be swallowed.** Many real hunters take small prey whole. In plankton the best prey is [about equal in length for some hunters and 8, 18 or 50 times shorter for others](https://2021-phyto-phys.readthedocs.io/en/latest/_static/hansen1994.pdf).
- **A lunge is priced on another clock.** It costs 8.8 energy at size 1, or 32 seconds of upkeep, as for a real pike of that weight. But a body holds only 73 seconds of upkeep. At a rough 4 kJ per gram, a real one holds months. Lives here are compressed and the lunge was not.

So meat eaters lose energy by the rule that makes them strike. They spent a median of 3,000 energy an ocean on strikes and ate 310 of flesh, nearly all from animals that had died of something else.

This may also be why [speed does not pay](body-plans.md#why-do-longer-bodies-win). Nobody has to flee and nobody can hunt. That is a guess until hunting works.

## What to repair, in order

**Update, 27 December.** PRED-1 is done: [hunting lasts, but does not shape the animals yet](hunting.md#what-it-did-to-the-ocean). MICROBE-3 was dropped, because the mouth of a 4 cm animal cannot tell a cell from a clump of cells. In the algae experiments the hunter was itself a cell, so CELL-1 took its place.

Each step changes a law, never a result. Each gets a control and a measure fixed beforehand.

1. **PRED-1, hunting by physics.** Health follows from the flesh a body has. A mouth swallows what fits and otherwise tears off flesh by its own size and muscle. A lunge is priced on the same clock as the body. Then ask whether hunters persist, and whether prey gain speed, size or eyes against a world without hunting.
2. **MICROBE-3, mouths and colonies.** The same gape decides which cells can be eaten. Repeat the colony trial with and without grazers, as the algae experiment did.
3. **ORIGIN-1, animals from their cells.** A newcomer inherits what its cell or colony evolved, so there is a real line from cell to body. Also stops random newcomers from diluting what evolved. Done on 27 December: [from cells to animals](../origins.md#from-cells-to-animals).
4. **CELL-1, cells that take in cells.** Predators, and partners that stay, among the microbes.
5. **Time.** Only then long runs. Selection cannot see an advantage much smaller than [one in the number of breeding animals](https://cellularevolution.asu.edu/wp-content/uploads/sites/15/2021/11/PopulationGenetics.pdf), so with about 50 animals anything below 1 or 2% is luck.

**Not a goal.** Real multicelled life took billions of years and simple cells still dominate. An ocean where cells stay single because that works is a correct result.

## How far to trust this

- The papers above were read as abstracts and search excerpts, not in full.
- A share of food energy says who is fed by what, not what would happen without it.
- The hunting table draws genomes at random. Evolved animals could differ, but the 12 oceans had no kills either.
- We start in oxygenated water by choice. An ocean that gains oxygen over time would be its own scenario.
