# What the first animals should look like

The owner asked on 29 December 2026 whether first animals should start with fins and long bodies, or as almost formless blobs with many kinds of organelle movement. **Blobs are closer to life.** Our first animals skip the steps that made a worm.

## What our first animals are

Read from `Genome::body_links` and `Genome::from_rng`, and drawn 200,000 times at random.

| Trait | Every first animal | Follows from |
|---|---|---|
| Links | Exactly 3 | Written in the code |
| Length over width | 2.8 to 4.2 in the genes, median 3.5. They are drawn about three times thinner | Ranges in the code |
| Fins | 95% have at least one | A gene range where 62% of each link's values mean a fin |
| Muscles and swimming rhythm | All | Written in the code |
| Limbs, eyes | None | They have to evolve |

After an hour in eight oceans (seeds 3801 to 3808, full upkeep and heat through rock), 275 of 669 animals still had 3 links. The range was 1 to 7. So the start still shows.

This also bends the owner's rule that only evolution defines shapes. Three links and a fin were meant as a starting point, but nothing had to earn them.

## What the record says

| Stage | Body | How it moves |
|---|---|---|
| Colonies of our closest single-celled relatives | A cup-shaped sheet of cells. [It turns inside out within 30 seconds](https://par.nsf.gov/biblio/10140236) when the light falls | Flagella, and cells that contract together. No muscle |
| Placozoans, alive today | A disc [without symmetry](https://link.springer.com/10.1007/s00441-019-03057-z), about a millimetre wide and 20 µm thick, with [six types of cell](https://pmc.ncbi.nlm.nih.gov/articles/PMC4128346) | [Glides on cilia](https://pmc.ncbi.nlm.nih.gov/articles/PMC4558020), without neurons or muscles. Digests algae under its belly |
| *Ikaria*, [likely 551 to 560 million years old](https://pmc.ncbi.nlm.nih.gov/articles/PMC7149385) | A grain 1.9 to 6.7 mm long and 1.1 to 2.4 mm wide, with a front and a back | Its trails suggest muscles. No fins |

- **Cilia only serve small bodies.** They are ["limited to small-sized organisms of a few millimeters"](https://pmc.ncbi.nlm.nih.gov/articles/PMC6803425/), comb jellies aside. Contraction carries on to centimetres and metres.
- **Size pushes the change.** In a swimming snail without a shell, flapping takes over from cilia [at a Reynolds number of 5 to 20](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/abs/transition-from-ciliary-to-flapping-mode-in-a-swimming-mollusc-flapping-flight-as-a-bifurcation-in-hboxit-reomega/BB55803F49C8F6A51513698C66E29B1E).
- **Splitting up the work pays with size.** In green algae related to *Volvox*, [cells that only beat](https://pmc.ncbi.nlm.nih.gov/articles/PMC1360517) keep a growing colony moving.
- **Not settled.** Placozoans may be simplified and not primitive. Whether the first animal was more like a sponge or a comb jelly is still argued. No fossil shows the first animal.

Read: the pages on contraction, *Ikaria* and *Trichoplax* in part, the snail as an abstract, the others as search excerpts.

## How fast cilia are

Among similar animals, speed hardly depends on length. Across groups it rises to about 2 to 4 mm/s and stays there.

| Animal | Length, mm | Speed, mm/s |
|---|---|---|
| [*Trichoplax*](https://pmc.ncbi.nlm.nih.gov/articles/PMC10089153/), crawling | 0.2 to 2 | 0.005 |
| [A rotifer, *Brachionus*](https://arxiv.org/pdf/2407.00439) | 0.21 | 0.2 to 0.4 |
| [Coral larva, *Acropora*](https://www.biorxiv.org/content/10.1101/2022.09.19.508546.full.pdf) | 0.79 | 0.86 |
| [Coral larva, *Pocillopora*](https://pmc.ncbi.nlm.nih.gov/articles/PMC5440398/) | 1.18 | 2.0 |
| [Comb jelly, *Pleurobrachia*](https://erddap.bco-dmo.org/erddap/tabledap/bcodmo_dataset_894939_v1.csv), 16 animals | 4.6 to 13 | 1.7 to 8.0, mean 3.6 |
| [Young jellyfish](https://link.springer.com/10.1038/s41598-023-34927-w), with muscle | under 10 | 5 or 8, by order |

**A rule for the trial, fitted by hand and not from a paper.** With length L in mm, speed in mm/s is 3.6 L / (L + 1.6). It lies within a factor of two of the free swimmers above. [*Bugula* larvae](https://archive.org/stream/biostor-10993/biostor-10993_djvu.txt) are at least ten times faster than it says, and crawling is a hundred times slower. Above 5 mm it rests on comb jellies, whose cilia are fused into plates.

| Length, mm | Speed, mm/s | World units per second |
|---|---|---|
| 1 | 1.4 | 0.5 |
| 3 | 2.3 | 0.8 |
| 10 | 3.1 | 1.1 |
| 20 | 3.3 | 1.2 |

**Where muscle takes over.** With this rule, the Reynolds numbers of 5 to 20 fall at lengths of about 2 to 7 mm. That fits squeezing and flapping. Bending works in smaller bodies too: [a 1 mm roundworm swims at 0.45 mm/s](https://pmc.ncbi.nlm.nih.gov/articles/PMC2820645).

**What cilia cost.** Little is measured. Swimming takes [about 62% of a rotifer's metabolism](https://link.springer.com/article/10.1007/BF00379624), from a search excerpt, and [71% of that of *Paramecium*](https://bionumbers.hms.harvard.edu/bionumber.aspx?id=110788), a single cell. So cilia are dear for small bodies. The cost should grow with surface, and weigh less as bodies grow.

## Is it too complicated?

**Simulating organelles inside animals is.** An animal stands for thousands of cells. Organelles belong to the cells, which already share their budget between swimming, light, food, sensing and swallowing.

**One new force is enough.** Cilia push with the surface of a body, and weight grows with its volume. Small bodies then do well with cilia, and growing ones gain from muscle. Nobody has to write down when muscles appear.

## Proposal

1. **The first body is the colony it grew from.** One round link, as large as its cells. No fin, rhythm or muscle.
2. **It moves by cilia,** as strongly as its cells swam. The brain can beat one side harder.
3. **The first muscle must pay by itself.** One link has no hinge, so muscle has nothing to bend, and a second link without muscle gains nothing. Chance would have to bring both at once. So a single link can squeeze, as jellyfish do, and a first hinge can bend a ciliated body to steer it.
4. **Everything else starts at nothing.** Muscle, fins, limbs and eyes are genes at zero that have to grow. Links are copied as now.
5. **It starts small,** a few millimetres, with a size that follows from the cells that went in. Ours are about 2 cm, where cilia fail.
6. **Cilia cost food.** The current that a mouth makes to feed is free today. Both should share one budget.

**Risks.** Slow blobs strain less water, so oceans may start with fewer animals. And it takes time: animals go through about 25 to 35 generations an hour, so oceans may hold only blobs for hours. If muscle never appears, that is a result and no reason for a hidden push. A second start with today's bodies can stay for players who want fish at once.

**A fair test, before it becomes the default.** Eight oceans for two hours. Bars: animals alive in all eight, muscles above zero in at least four, and more length over width in own bodies than in bodies swapped between strangers, as in the [earlier trial](body-plans.md#does-shape-evolve).

## Tried: first animals as clumps of cells

An option for new oceans, off by default (BODY-3): "Animals start as clumps of cells (trial)". A colony that becomes an animal turns into one round link, as large as the energy in its cells can fill. It has a mouth and cilia, and no fin, limb, muscle, rhythm, eye, jaw or gland. All of those can evolve.

- **Cilia** make water slide along the skin at the speed of the rule above, times a gene that starts as the mean motor gene of the cells. The brain beats the left and the right side. A test holds a 4 mm clump to 2.5 mm/s.
- **The same beat feeds.** In larvae of snails and worms, [one band of cilia drives the current for swimming and feeding](https://sicb.org/?p=32328) (summary only).
- **Price.** 0.43 of resting upkeep at 4 cm and full beat, more for smaller bodies. It is stretched from a rotifer of 0.2 mm, so it is a guess.
- **Energy store.** It follows size to the 0.75, as body tissue does. Before, an animal of size 0.3 stored and passed on 72% of what one of size 1 did.

**Result: both bars missed.** Seeds 3901 to 3908, two hours, no new founders in the second hour. [All rows](../../experiments/food/first-bodies.csv).

| | Clumps | Today's bodies | Bar |
|---|---|---|---|
| Oceans alive at the end | 7 of 8 | 8 of 8 | 8 of 8 |
| Oceans where a tenth of the animals swim with muscle | 0 of 8 | 8 of 8 | 4 of 8 |
| Animals per ocean, first hour and second | 75 and 68 | 82 and 62 | none |
| Length at the end, mm | 4 to 10 | 69 to 121 | none |

"With muscle" means over 5% of the energy spent on swimming. Both misses were expected beforehand. The number of animals was not: 40 to 70 were expected in the first hour. The comparison with strangers' bodies was not run, since it needed the second bar.

- **Parts do appear.** At the end 82% of the clumps have a muscle gene above zero, 34% a hinge, 53% eyes and 32% limbs. Nearly all are still too small to gain from muscle.
- **Growing does not pay.** Clumps under size 0.45 leave 0.82 to 0.89 young, those of size 0.6 to 1 leave 0.76, and larger ones 0.62.
- **Nobody hunts.** 5 of about 17,900 deaths were kills, since jaws have to evolve too. So size protects clumps from nothing, which may be one reason why growing does not pay.
- **Founders hide weakness.** With them, every trial ocean looked healthy. Only stopping them showed which families last.

**Where muscle starts to help** (`first_muscle_trial` in `jointed.rs`). Below about 10 mm it changes speed by less than a tenth and costs almost nothing. From about 15 mm and three links it wins.

| Body | Cilia alone, mm/s | With muscle of strength 40, mm/s |
|---|---|---|
| 2 links, 6.5 mm | 1.1 | 1.1 |
| 3 links, 12.9 mm | 1.3 | 1.3 |
| 3 links, 16.5 mm | 1.3 | 1.8 |
| 5 links, 36 mm | 1.3 | 8.4 |

In nature muscle takes over at about 2 to 7 mm. Those animals squeeze or flap, and ours can only bend. So the next step is a single link that can squeeze, as small jellyfish do.

**What was tried before**, on seeds 3701 to 3708, which do not count:

| Version | Change | Outcome |
|---|---|---|
| 1 | Cilia either swim or feed | 0.2 to 0.5 young per clump born. New founders kept the oceans going |
| 2 | The same beat does both | 0.2 to 0.6 |
| 3 | No eyes, jaws, glands or segments to pay for | 0.4 to 0.6 |
| 4 | Energy store follows size | 0.4 to 0.7. An hour after founders stopped: 0, 83, 30 and 2 animals |
| 5 | A clump is as large as its cells can fill. Before, 9 to 14% of all energy was lost | 20, 43, 38 and 3 on the same seeds, and 24, 4, 60 and 9 on four more. Then tested above |

With the option off, two oceans of eight minutes came out identical to those of the version before. A clump ocean takes about 1.7 ms a step with eight at once, against 1.4.

## Would a squeeze fill the gap?

**On paper, yes.** `scripts/squeeze_bench.py` calculates a ball that pushes 30% of its volume through an opening of half its cross-section, then refills. This came before the trial below and stands beside the game.

| Length, mm | Cilia, mm/s | Squeeze at 2 beats a second | At 4 beats a second |
|---|---|---|---|
| 2 | 2.0 | 0.1 | 0.7 |
| 4 | 2.6 | 1.5 | 4.9 |
| 6 | 2.8 | 4.0 | 11 |
| 8 | 3.0 | 7.1 | 18 |
| 15 | 3.3 | 20 | 48 |

- **Where it wins.** From 9 mm at one beat a second, 5 mm at two, 4 mm at three and 3 mm at four. Bending needs about 15 mm. Clumps are 4 to 10 mm long.
- **Against nature.** Young jellyfish under 10 mm swim at 5 or 8 mm/s, by order. They [pulse more than three times a second](https://link.springer.com/10.1038/s41598-023-34927-w) (search excerpt). At 6 mm and 3 beats the calculation gives 7 mm/s. For larger bodies that beat fast it is probably too high.
- **Cost.** 1 to 7% of resting upkeep at 6 mm, against 69% for cilia. Do not lean on this: the price of cilia is a guess, and tissue that resists the squeeze is left out.
- **Assumptions.** The share and the opening are chosen, not measured. Below a Reynolds number of about 10 a jet loses half or more of its push to the refill, a rule of thumb. Without that loss, or with three times the limit, the crossing moves by up to a millimetre.
- **What it does not solve.** Size still protects a clump from nothing while nobody hunts.

## Tried: muscle that squeezes

An option on top of the clumps, off by default (BODY-5): "Muscle can squeeze (trial)". The squeeze is no longer only a calculation. `src/squeeze.rs` narrows the hindmost link and pushes water out behind it.

- **Same muscle, same tissue.** Pull and resistance are the ones that bend a hinge, laid around the link. The same gene and the same price for work apply.
- **Shape.** Half a ball, open at the back like a bell, that can push out at most half of its water. These are assumptions. A first try with a narrow opening and no pressure drag swam about ten times too fast.
- **No step at the start.** The first trace of muscle already helps a little. A 6 mm clump at 2.7 beats a second swims at 0.9 mm/s with cilia, 2.7 with strength 15 and 5.5 with strength 40. Young jellyfish do 5 to 8.

**Evolution does not use it.** Seeds 3701 to 3708, 75 minutes, no new founders after 15: muscle does 5% of the swimming in no ocean, and two of the eight die out. Without the squeeze all eight lived, some with very few animals.

**Muscle earns a clump nothing here.** Every other founder began with strength 40 and 2.7 beats a second, in the same water as plain ones. Seeds 3711 to 3718, 40 minutes, no new founders after 15. [All rows](../../experiments/food/given-muscle.csv).

| | Founders | Young of each | Born | Young of each | Alive at the end |
|---|---|---|---|---|---|
| Given muscle | 526 | 1.20 | 2,090 | 0.70 | 184 |
| Plain | 506 | 1.21 | 1,974 | 0.69 | 180 |
| Given muscle, squeezing switched off | 512 | 1.12 | 1,511 | 0.62 | 130 |
| Plain, squeezing switched off | 499 | 1.22 | 1,473 | 0.59 | 86 |

Oceans differ far more among each other than the two starts do. So neither time nor stronger muscle is missing. **The ocean does not reward swimming.** Likely reasons, not tested one by one:

- A clump feeds by drawing water to its mouth. At full beat that is 7.5 body lengths a second, and swimming adds less than one.
- Water carries animals about eight times faster than they swim in it, so swimming hardly decides where they are.
- There is nobody to catch or to flee. None of 3,741 deaths was a kill. [Swallowing did not change that](../../roadmap.md), because clumps rarely meet (BODY-4).

A counted run was planned and not made, since this answers its question. In the record, too, large muscular animals come with hunting and with life on the sea floor. So the next thing to try is an ocean in which moving pays, not another muscle.

## Weight, not length

The runs above priced clumps as if their length were a weight, which made small ones far too dear. They also contain a fault that let limbs push a body along walls for free. Both are mended ([BODY-6 and SWIM-FIX](../../roadmap.md)). With weight, the same eight oceans hold 622 clumps instead of 262 after 40 minutes. On eight new oceans the gain did not last: an hour after the last founder, clumps lived in 6 of 8 oceans instead of 4, and half of them in a single one. Muscle given to founders still brings no clear gain, 0.81 against 0.78 young for each animal born, so the conclusion above stands.
