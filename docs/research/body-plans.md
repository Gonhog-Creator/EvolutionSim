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

## Limbs

Any link can carry a pair of limbs. No animal starts with them.

- **Genes.** Eight per link: length, thickness, blade, muscle, delay behind the link, delay of the right limb behind the left, resting angle, and how far the blade folds. Half of the length gene's range means no limb, so one has to appear as a bump before it can grow. A copied link copies its limbs.
- **Rowing alike or in turn.** The delay between left and right is inherited, so limbs may beat together or alternate.
- **Physics.** A limb is a branch of the body with weight, carried water, drag, muscle and tissue, by the same laws as the trunk. Its flesh counts towards the animal's fixed weight, and its work is billed at the same price.
- **Steering.** The brain tenses each side, as it does for the trunk. Rowing harder on one side turns the body.
- **Relatives in nature.** In the largest early arthropods the swimming flaps on the belly side [are the same organ as walking legs](https://doi.org/10.1038/nature14256) (abstract read). Muskrats [reshape the foot on the way back](https://math.wcupa.edu/sciences-mathematics/biology/fFish/documents/1984JEBMuskratMechanics.pdf) to lose less to drag, with an efficiency of up to 0.33 (search excerpt read).

**A loophole found before evolution did.** The first version left out the inertia of limbs. A search for the best body then chose clubs as thick as the genes allow, with no blade, that held over half of the animal's flesh and moved it as fast as a tail at a quarter of the cost. With inertia the same search finds this:

| Best of a search, same weight | Speed, world units per second | Work compared with upkeep |
|---|---:|---:|
| Trunk only, for speed | 24.7 to 27.9 | 2.2 to 2.4 |
| Limbs only, for speed | 10.6 to 14.4 | 0.7 to 1.0 |
| Trunk only, for economy | 16.1 to 20.3 | 0.4 to 0.8 |
| Limbs only, for economy | 8.6 to 9.4 | 0.2 to 0.3 |

Rowers are slower and cheaper, and the search gives them large blades that fold on the way forward, as real rowers have. When both are allowed, the best bodies use the trunk alone. [Rows](../../experiments/reef/jointed/limb_survey.csv), `jointed::tests::limb_survey`.

**Checks.** Without water no muscle can move or turn the animal as a whole, measured from positions alone. 6000 random bodies with limbs stay whole for 15 seconds at full effort. A step that runs away is repeated with finer steps, and if that fails the body keeps its pose and stops turning.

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

**It happened again.** In 24 new oceans, now with limbs allowed, own bodies had more links in 18, p 0.02. Together that is 39 of 48.

**Turning toward smells is probably real too.** Brains that drive their own bodies turn toward food they smell more than brains in strangers' bodies: 19 of 24 oceans in the first hour-long trial, then 15 and 19 of 24 in the next two. The first raised the question, so only the next two count as a test: 34 of 48, p 0.006.

**Limbs are neutral so far.** In the same 24 new oceans limbs appeared by mutation and spread to 16% of the living animals born there. Among animals in strangers' bodies, where only chance acts, it was 19%. Own bodies had more pairs in 10 of 24, p 0.54. That was the main test, fixed beforehand. So nothing favors or removes limbs clearly yet. A small stub does little, a good oar needs several genes to fit, and 25 generations are few. [Rows](../../experiments/reef/jointed/limbs_hour.csv).

**The food in these oceans.** Most plant beds get no light, and spores never sprout, both found on the same day. Animals lived mainly on microbes, carcasses and dissolved food. What pays may change when plants grow.

## Why do longer bodies win?

Mostly because shorter ones fail. In 24 oceans every animal got its own body with one link less, unchanged, with one link copied or with three copied, at the same weight. The main test, fixed beforehand, was food per second with one more link.

| Median of 24 oceans | One less | Unchanged | One more | Three more |
|---|---:|---:|---:|---:|
| Speed in still water, links per second | 0.07 | 0.63 | 0.78 | 1.01 |
| Travel, units per second | 0.58 | 0.98 | 0.98 | 0.92 |
| Food per second | 0.096 | 0.138 | 0.142 | 0.142 |
| Young per animal | 0.24 | 0.49 | 0.48 | 0.50 |

- **One more link brings no more food,** 13 of 24 oceans, p 0.84. It brings no clear gain in young either, 15 of 24.
- **One less is a disaster.** Food fell in 23 of 24 oceans and young in all 24. Most animals have three links, and two links share a single hinge. Such a body can only open and close, which [barely moves a small swimmer](https://doi.org/10.1119/1.10903).
- **So the average drifts up.** Losses are removed, copies cost little and stay. A wall on one side is enough, and no gain from length is needed.
- **Extra speed does not pay.** Longer bodies are faster in still water in 21 to 24 of 24 oceans and still eat no more. Why is open.

[Rows](../../experiments/reef/jointed/extra_links.csv), [script](../../experiments/reef/jointed/extra_links.py).

**Corrected on 29 December 2026.** `steer_trial` also counted the time that dead bodies drifted, since carcasses keep their bodies. Speed in still water and young per animal are not touched, so one link less still costs young in all 24 oceans. Food and travel per second are too low, by more where animals die sooner. That a longer body brings no more food, and that extra speed does not pay, is therefore **open until measured again**. The 13 and 23 of 24 oceans above rest on these figures.

**A void first run.** Bodies were drawn from animal IDs, which start at one in every ocean, so the same founders got the same body in all 24. The draw now depends on the ocean too.

## Does speed evolve when food has to be swum for?

Not within an hour. Sixteen oceans of 60 minutes, seeds 2601 to 2616, with [plankton](food-chain.md#plankton) and no dissolved food for animals, and no new founders after minute 20. In one arm young got their parents' body and stroke. In the other they got a stranger's, while their own genes still passed on.

| | Own genes | A stranger's body | Fixed beforehand |
|---|---:|---:|---|
| Oceans where the coded speed ends higher | 9 of 16 | 7 of 16 | 13 of 16, **missed** |
| Coded speed at the end, links per second | 0.54 | 0.40 | |
| Coded speed of the founders | 0.62 | 0.60 | |
| Oceans where the faster half has more young | 13 of 16 | 6 of 16 | no bar |

- **No gain.** With their own genes, lines ended slower than their founders in 11 of 16 oceans, after about 22 generations.
- **A lead, not a finding.** The last row says that speed may bring more young where it is really used. Nobody set a bar for it, so it needs its own test on new seeds. If it holds, something else removes the gain, such as chance in families that shrink to a few.

One ocean of the second arm died out and counts against the first. [Rows](../../experiments/reef/jointed/swim_plankton.csv).

## Limits

- All links are straight rods and lie in one plane.
- Muscle is a single band on each side. Its strength per area is inherited and not yet charged as tissue.
- A body does not collide with itself.
- Limbs do not feel the floor. Only the trunk stops at rock, so walking cannot arise yet.
- A limb has one hinge. It cannot fold at a knee or grip.
- Eyes, mouth and brain sit on the last link.
- Species are still told apart by the older genes, so a snake and its three-link cousin may count as one species.

## Sources

- **Gomez et al. 2008.** Control of segment number in vertebrate embryos. *Nature* 454, 335-339. [Record](https://einstein.elsevierpure.com/en/publications/control-of-segment-number-in-vertebrate-embryos-2/). Read: the abstract as quoted by a search. In the corn snake the segmentation clock runs much faster relative to growth, which gives many more and smaller segments.
