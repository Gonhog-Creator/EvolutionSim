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

## Is it too complicated?

**Simulating organelles inside animals is.** An animal stands for thousands of cells. Organelles belong to the cells, which already share their budget between swimming, light, food, sensing and swallowing.

**One new force is enough.** Cilia push with the surface of a body, and weight grows with its volume. Small bodies then do well with cilia, and growing ones gain from muscle. Nobody has to write down when muscles appear.

## Proposal, not decided

1. **The first body is the colony it grew from.** One round link, as large as its cells. No fin, rhythm or muscle.
2. **It moves by cilia,** as strongly as its cells swam. The brain can beat one side harder.
3. **The first muscle must pay by itself.** One link has no hinge, so muscle has nothing to bend, and a second link without muscle gains nothing. Chance would have to bring both at once. So a single link can squeeze, as jellyfish do, and a first hinge can bend a ciliated body to steer it.
4. **Everything else starts at nothing.** Muscle, fins, limbs and eyes are genes at zero that have to grow. Links are copied as now.
5. **It starts small,** a few millimetres, with a size that follows from the cells that went in. Ours are about 2 cm, where cilia fail.
6. **Cilia cost food.** The current that a mouth makes to feed is free today. Both should share one budget.

**Risks.** Slow blobs strain less water, so oceans may start with fewer animals. And it takes time: animals go through about 25 to 35 generations an hour, so oceans may hold only blobs for hours. If muscle never appears, that is a result and no reason for a hidden push. A second start with today's bodies can stay for players who want fish at once.

**Still to look up.** Measured speeds of ciliated animals against their length, and the size at which muscle takes over. They set the numbers.

**A fair test, before it becomes the default.** Eight oceans for two hours. Bars: animals alive in all eight, muscles above zero in at least four, and more length over width in own bodies than in bodies swapped between strangers, as in the [earlier trial](body-plans.md#does-shape-evolve).
