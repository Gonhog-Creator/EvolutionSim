# Body plans that evolve

**The rule, set by the owner on 26 December 2026.** Shapes and limbs are never written into the code. The only thing that defines them is evolutionary pressure.

## Why three links were not enough

Every jointed animal used to have three links. Lengths, widths, stiffness and rhythm were inherited, the number was not. So a snake could not arise. Even if one had, three stiff links could not swim like one:

| Same body, best of 45 rhythms | 3 links | 6 links | 12 links | 24 links |
|---|---:|---:|---:|---:|
| Fish, 3 long and 1.0 wide | 1.43 | 1.67 | 1.82 | 1.86 |
| Eel, 6 long and 0.7 wide | 0.55 | 1.81 | 2.53 | 2.58 |
| Snake, 9 long and 0.6 wide | 0.12 | 0.75 | 1.56 | 1.61 |

Speed in link lengths per second at the game's 120 steps per second. [Rows](../../experiments/reef/jointed/chain_survey.csv), `chain::tests::chain_survey`. The rhythm is a wave of muscle pull along the body, picked by hand from a short list. Nothing here has evolved yet.

## Physics for any number of links

`src/chain.rs`, used by every jointed animal in the ocean. The Swimmer Lab keeps its own three-link body.

- **A cut is not more animal.** A link weighs what its volume weighs. Each hinge stands for the tissue between two link centers: stiffness goes with width to the fourth over length, muscle with width cubed. Cutting a body finer adds no mass, muscle or stiffness. Without this, evolution would collect links because they are free.
- **It settles.** The same animal cut into 6, 12 and 24 links swims 1.46, 1.97 and 2.18 lengths in 4 seconds. Each doubling matters less.
- **It stays whole.** Short links are light and stiff and shook apart at the game's step. Hinges are solved one half step ahead, so is drag on very light links, and a link that whips around gets finer steps while it does. 400 random bodies with 1 to 24 links hold together at full effort.
- **It steers more evenly.** Of 300 random founders, 83% of the good swimmers turn the same way for every bias of their muscles, against 71% before. Median speed is lower, 0.53 against 0.69 links per second, because wide links now weigh more.
- **Same forces.** Three equal links match the present rule within 0.5% at a fine step.
- **Cost of one animal per tick:** 1.64 µs with 3 links, 3.17 with 6, 6.52 with 12 and 21.12 with 24, on one thread. The limit of 24 is the computer's, not nature's, and must be reported as one. A method whose cost grows in step with the number would lift it.

## How bodies are inherited

Real animals change number and kind of segments with small changes. In snakes a faster segmentation clock makes many more and smaller segments. Repeated parts then drift apart.

1. **A list of link genes, not a count.** Each link has its own length, width, stiffness, muscle, delay and fin. The rhythm runs along the body and each link adds its delay.
2. **Mutations copy or lose a link.** 3% of births each, so chance alone favors neither. A copy starts identical beside the original and then drifts. The 3% is an assumption.
3. **Fins are genes on a link.** Half of the gene's range means no fin. A fin adds width for the water only, and tissue for a tenth of what a body that wide would hold. The tenth is an assumption.
4. **Weight belongs to the size gene alone.** The links say how that flesh is laid out. A copied link makes a body longer and thinner, never heavier, so there is no free flesh, food store or muscle to collect.
5. **Two parents.** The child has as many links as the parent that bears it. Each gene may come from the other parent, from the same relative place on the body.
6. **Founders still arrive with three links.** That is a starting point, not a limit. Descendants may have 1 to 24.

Fins are a real trade-off in this water, each at its best of 27 rhythms, on a body of six links (`chain::tests::fin_survey`):

| Fin width | None | Tail | Middle | Head | All six |
|---|---:|---:|---:|---:|---:|
| 0.2 | 1.72 | 1.79 | 1.73 | 1.80 | 2.00 |
| 0.8 | 1.72 | 1.89 | 1.72 | 2.07 | 1.33 |
| 1.5 | 1.72 | 1.77 | 1.68 | 2.23 | 0.98 |

Speed in lengths of a standard link per second. Distance per unit of work is lower with nearly every fin, so fins buy speed and not economy.

## Does shape evolve?

**Yes, bodies get longer.** 24 generated oceans ran for an hour, each twice. In one arm animals swim with their own links. In the other each animal gets the body of a stranger with three links, while its own genes still mutate and pass on, so only chance can change them. The main test was fixed before the run: the mean number of links of living animals born in the ocean.

| | Own body | A stranger's body | Own is higher in |
|---|---:|---:|---|
| Mean number of links | 3.33 | 2.92 | 21 of 24, p 0.0003 |
| Range seen among the living | 1 to 6 | 1 to 6 | |
| Length for the same weight | 2.37 | 2.22 | 17 of 24, p 0.06 |
| Births, median | 1593 | 1367 | 18 of 24, p 0.02 |
| Swimming speed | 0.011 | 0.020 | 12 of 24, p 1.0 |

[Rows](../../experiments/reef/jointed/body_plans_hour.csv). This is the first inherited trait of the jointed body that responds to selection. All rows but the first are secondary.

**What it does not show.** Swimming speed did not change, so extra links are not favored for speed in still water. What they are good for is unknown. A longer body holds its mouth farther out and sweeps more water, which would be a real advantage, but a fault in the rules that rewards length is just as possible until tested. Nothing as long as a snake appeared: no living animal had more than 6 links, so the limit of 24 played no part. The smell result of the earlier trial did not repeat, 15 of 24, p 0.31.

**Next test.** Give one brain and stroke bodies of 2, 3, 4 and 6 links, and count meals, reach, collisions and swimming cost.

## Limits

- All links are straight rods and lie in one plane.
- Muscle is a single band on each side. Its strength per area is inherited and not yet charged as tissue.
- A body does not collide with itself.
- Fins are fixed to their link. They cannot flap on their own, so legs and paddles cannot arise yet.
- Eyes, mouth and brain sit on the last link.
- Species are still told apart by the older genes, so a snake and its three-link cousin may count as one species.

## Sources

- **Gomez et al. 2008.** Control of segment number in vertebrate embryos. *Nature* 454, 335-339. [Record](https://einstein.elsevierpure.com/en/publications/control-of-segment-number-in-vertebrate-embryos-2/). Read: the abstract as quoted by a search. In the corn snake the segmentation clock runs much faster relative to growth, which gives many more and smaller segments.
