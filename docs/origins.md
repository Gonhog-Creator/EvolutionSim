# Before the first swimmer

**Design proposal for EvolutionSim.** Keep microbial production alive throughout a run. Give the player a microscope, a colony view and the full ocean. All three look into the same history. A new family can emerge at a vent while a very old family hunts near the surface.

A good first observation is a speck that keeps leaving a patch of food. Switch on its trail. Is the surrounding water moving, is it jostling randomly, or is it spending energy to move? Show those three contributions separately. Then follow its descendants to find out whether motion actually paid for itself.

## What Earth suggests

| Observation | Design decision |
|---|---|
| A [2024 reconstruction of the last universal common ancestor](https://pubmed.ncbi.nlm.nih.gov/38997462/) infers an anaerobic organism with a substantial genome in an existing ecosystem. The first life and its energy source remain uncertain. | Start after the origin of life. The simple microbial background represents unresolved diversity. A founder is the first individual the game records in detail. Calling that event *abiogenesis* would imply life arose from nonliving matter. |
| [Light capture predates the documented buildup of atmospheric oxygen](https://pmc.ncbi.nlm.nih.gov/articles/PMC11194577/). Some phototrophs produce no oxygen. [Modern vent communities](https://oceanexplorer.noaa.gov/ocean-fact/photochemo/) can instead use chemical energy, including reactions that consume oxygen. | Begin with a modern-like teaching tank supplied by light and vents. Label the actual pathways shown. A low-oxygen early-ocean scenario needs a separately accounted anaerobic source before it can sustain production in the dark. |
| [Bacterial flagella, archaeal archaella and eukaryotic cilia evolved independently](https://doi.org/10.1093/femsre/fuaa006). The first two rotate, while motile cilia bend. The eukaryotic structures commonly called flagella belong to the cilium family. | Offer selectable physical functions such as rotary propulsion and a traveling bend. Avoid a mandatory evolutionary ladder from bacterial flagellum to animal tail. |
| Comparative work suggests [stepwise elaboration of the bacterial motor](https://pubmed.ncbi.nlm.nih.gov/17438286/). A [2026 preprint](https://pubmed.ncbi.nlm.nih.gov/42327108/) infers considerable complexity before major bacterial diversification. These reconstructions cannot supply a film of the first successful stroke. | Compress the unresolved history of each propulsive organ into a heritable ability with construction and operating costs. Let efficiency, placement, sensing and control change subsequently. Label this compression in the inspector. |
| [Cell groups can arise through aggregation or daughters remaining together](https://pubmed.ncbi.nlm.nih.gov/23746639/). [The origins of animal cell differentiation](https://pmc.ncbi.nlm.nih.gov/articles/PMC6089241/) remain an active research problem. | Begin with daughters remaining attached. It makes the cost of supporting a larger body and the history of each branch easy to trace. Allow breakup and a return to solitary life. |

## Three views, one world

1. **Patch.** Track two cheap sources of microbial biomass per habitat, initially without individual genomes or brains. Production requires resources and creates a measurable local pool. The player sees light, dissolved inorganic carbon, oxygen, one limiting nutrient and a vent resource. Keep a ledger of transfers to detritus and grazers. Treat temperature as a modifier of rates. A hot tile cannot supply unlimited food just because it is hot.
2. **Microscope.** Occasionally reserve part of a patch's actual biomass for an explicitly tracked family. Its first member has an ID and a small set of heritable traits, including radius, attachment tendency, surface allocated to propulsion and sensitivity to recent change. A zero-propulsion state is valid. A family that never swims can persist by feeding in place. This is the smallest change that makes it possible to watch motility evolve while retaining a cheap microbial background.
3. **Colony and ocean.** Let daughters stay attached and share a bounded resource pool. Represent the colony by a small set of connected regions with exposed area and internal transport costs. An outer surface can gather material or generate force. Interior biomass still consumes resources. Once a body needs articulated motion, instantiate a bounded mechanical skeleton with the same mass, reserve, identity and parent history. Retain the simpler forms alongside it. The transition must work unattended.

Each view can be unlocked by a recorded first occurrence. Let the player revisit any view. Zoom, camera position and opening an inspector must leave all future outcomes unchanged. If microscopic activity is represented by samples drawn from a population, mark the samples as illustrations. Only real tracked individuals can be pinned as ancestors.

### A fair start for movement

Allow a newly expressed propulsive organ to generate a weak, repeatable stroke. Its bearer can still spend more than it earns, point the wrong way, lose the organ or become stationary. A simple temporal sensor can change how long it continues in a direction, an abstraction of [temporal comparisons in chemotaxis](https://pmc.ncbi.nlm.nih.gov/articles/PMC1166586/). It measures the concentration where the organism is now and compares it with its recent measurements. It never reads the location of the nearest resource.

For larger bodies, give the controller local time, joint angle, load and sensory signals. Inherit each actuator's baseline rhythm and allow its amplitude to be zero. The controller changes timing, force and coordination. Forces and contacts determine travel. Compare this starter against an otherwise identical world with no starter rhythm. Keep both viable as experiments until the time to an established family is measured.

## Motion at two scales

At the reviewed [desktop snapshot](https://github.com/Gonhog-Creator/EvolutionSim/blob/f465a04b997467718c91a3c7d860ec59ed1de2bf/src/sim.rs#L1475-L1515), microbial drift adds random velocity proportional to the timestep, applies fixed damping each update and then integrates velocity. This gives visible wandering with timestep-dependent statistics. The [environment grid](https://github.com/Gonhog-Creator/EvolutionSim/blob/f465a04b997467718c91a3c7d860ec59ed1de2bf/src/world.rs#L129) assumes meter-scale tiles. Literal microscopic motion would be nearly invisible there.

**Microscope reference.** For a dilute suspension of spherical particles in an unbounded simple fluid, use the [translational](https://doi.org/10.1039/D4SM00422A) and [rotational](https://pubmed.ncbi.nlm.nih.gov/38995242/) Stokes–Einstein relations as a baseline. Let `a` be radius in meters, `η` dynamic viscosity in Pa·s, `T` absolute temperature in kelvin and `kB` the Boltzmann constant. Constrain the game's heading to a plane. With independent standard normal draws per component and step,

~~~text
D  = kB T / (6 π η a)
Dr = kB T / (8 π η a³)
Δx = (water velocity + active velocity) Δt + √(2 D Δt) (ξx, ξy)
Δθ = active angular rate Δt + √(2 Dr Δt) ξθ
~~~

For this small-body approximation, active velocity relative to the water comes from balancing propulsive force against resistance. For a sphere it is force divided by `6 π η a`. Charge for the actuator even if an obstacle prevents motion. Brownian displacement and passive transport carry no muscle cost. The model ignores wall effects and changes of drag due to shape. Never convert random displacement divided by a tiny timestep into an apparent muscular power bill.

For a passive sphere of radius 0.5 μm, with `T = 293.15 K` and `η = 0.001 Pa·s`, the benchmark is `D ≈ 0.429 μm²/s`, `Dr ≈ 1.288 rad²/s` and a two-dimensional root-mean-square displacement of about **1.31 μm in one second**. Doubling radius halves translational diffusivity and cuts rotational diffusivity eightfold. This gives the player a reason to care about size before any brain appears.

Store microscopic positions as local offsets inside a patch. Adding micrometer steps to large world coordinates in single precision can lose them entirely. Convert units explicitly at patch boundaries. For the ocean view, draw a concentration overlay and magnified representative marks. One meter of water and one micrometer of movement cannot both occupy an honest pixel at the same zoom.

**Physical regime.** Use Reynolds number `Re = ρ U L / η` as a diagnostic, with density `ρ`, reference speed relative to the water `U` and characteristic length `L`. In water at the example viscosity and density 1,000 kg/m³, a 2 μm body moving at 20 μm/s has Re ≈ 0.00004. A 1 cm body at 10 cm/s has Re ≈ 1,000. At the first scale, a perfectly reciprocal stroke in an ideal Newtonian fluid at negligible inertia produces no net translation over its cycle, as [Purcell explained](https://doi.org/10.1119/1.10903). A rotating helix or a sequence of differently timed bends can break that symmetry.

Use a dissipative, force-balanced approximation at microscopic scale. For an articulated swimmer, test inertial links with directional fluid resistance and joint torques. Both leave out important fluid dynamics. Compare overlapping trials before choosing a transition. Do not switch models every time a moving creature slows to a stop. Base the decision on body development and a reference speed, record it in the save, and test for discontinuities in work and displacement.

## Keep a tank alive without faking a successful lineage

The [existing origin check](https://github.com/Gonhog-Creator/EvolutionSim/blob/f465a04b997467718c91a3c7d860ec59ed1de2bf/src/sim.rs#L1527-L1549) encourages new arrivals when the population is low. Keep the recovery option. Charge the source patch only after an origin has successfully reserved a population slot. A new origin receives its own root ID and records patch, inputs, tick and assistance status. A change of body representation never creates another root.

For a rate `λ` per simulated second, the chance of at least one event in an interval is `1 − exp(−λ Δt)`. A one-event check undercounts births over long intervals. Use fixed ticks or scheduled event times, especially at fast-forward. One near-empty patch should not steal the whole world's birth budget through iteration order.

On return, show **new arrivals**, **families with surviving grandchildren**, **extinct branches** and **first observed changes** separately. Mark censored families that appeared too late to assess. Keep a short trail around each first occurrence and the conditions preceding it. Calling a phenotype successful requires survival or reproduction evidence beyond its first appearance.

## Heritable microbes in the main ocean

**Choose "Heritable microbes (experimental)" when creating an ocean.** It is off by default, fixed for that world and stored in its save. The simple microbes have no upkeep and no genes, so nothing about them can be selected. Under this rule every microbe carries five genes. Code is in [microbes.rs](../src/microbes.rs).

| Topic | Rule |
|---|---|
| Budget | Four genes divide one budget between catching light, absorbing nutrients, swimming and sensing. A fixed part pays for housekeeping, so more of one means less of the others. |
| Income | Cells in a tile share its light. Nutrients are taken out of the tile and yield 12 energy per unit, the same as for grazing animals. |
| Costs | Upkeep is 0.05 energy per second. An all-motor cell would pay 0.2 more. A cell with no energy dies. |
| Division | The fifth gene sets the energy at which a cell splits in half. Both halves keep half the energy and can mutate. |
| Movement | Passive drift, plus swimming in a straight line with random turns. |
| Sensing | A cell compares its income now with its income over the last two seconds, and turns sooner when it falls. It never reads where food is. |
| Accidents | Every cell has a fixed 1 in 400 chance per second of dying. This stands in for causes the model leaves out. |
| Chance | Luck comes from the world seed, the cell's ID and its age. Who divides when places are short does not depend on entity order, and a loaded ocean continues exactly. |

**Do they respond to selection?** Sixteen closed chambers with lit water over two nutrient vents ran for an hour each. In the control, cells live on the genes of an unrelated random cell while their own genes mutate and pass on. The primary measure, the share of the budget spent on absorbing nutrients, was fixed after two pilot seeds and before these seeds ran. [Runner](../experiments/microbes/selection.py), [rows](../experiments/microbes/selection.csv).

| Mean after 60 minutes | Start | Heritable | Control | Seeds up / down against control |
|---|---:|---:|---:|---:|
| **Absorbing share** | 0.217 | 0.462 | 0.279 | 16 / 0 |
| Light share | 0.222 | 0.144 | 0.152 | 8 / 8 |
| Swimming share | 0.219 | 0.166 | 0.210 | 3 / 13 |
| Sensing share | 0.222 | 0.075 | 0.243 | 0 / 16 |
| Energy at division | 35.0 | 23.9 | 36.3 | 0 / 16 |
| Living cells | 153 | 338 | 274 | 14 / 2 |
| Deaths from lack of energy | 0 | 21 | 364 | 0 / 16 |

The primary difference has a sign-test p of 0.00003. The population settled below the cap of 500, and no division was refused. So inherited differences changed which lineages survived, and in the same direction every time. Smaller division is partly built in, because the model has no minimum cost for a daughter. The control's own absorbing share also rose. Its first cells were given genes that suit their site, so good sites carried those genes along.

**Sensing lost ground.** It works in a steady gradient, as `sensing_its_own_income_carries_a_cell_uphill` shows. In this chamber it did not repay its share of the budget. This result covers one habitat and one set of prices.

**In a full reef.** Three ten-minute seeds stayed populated with either kind of microbe, and new animals were still founded. Three seeds are too few to compare the two. Four more seeds of each kind ran for 40 minutes, and all eight stayed populated. Lineages that divide early did not stop animals from being founded: arrivals ended at 29, 0, 7 and 1, against 23, 10, 21 and 53 with simple microbes.

**Limits.** In these runs an animal founded by a microbe still got random genes. [That has changed](#from-cells-to-animals). New random cells keep arriving in the game, with 30 energy each from outside the model. Light growth needs no nutrients. Dead cells leave nothing behind.

### Colonies

**"Microbes can form colonies" is a second switch on the same screen.** It adds a sixth gene, glue, which sets how often daughters stay attached. Attached cells share energy and move as one body. Its push is the sum of its members' pushes, so members that disagree cancel out. Its drag grows with its radius. Glue costs up to 0.01 energy per second, and cells with little glue sometimes let go.

**Here, selection worked against attachment.** The same chambers ran with 16 new seeds. In the control only attachment was scrambled, and every other gene worked as inherited. The primary measure, the mean glue gene, was fixed before these seeds ran. [Rows](../experiments/microbes/colonies.csv).

| Mean after 60 minutes | Start | Inherited glue | Control | Seeds up / down against control |
|---|---:|---:|---:|---:|
| **Glue gene** | 0.498 | 0.263 | 0.475 | 1 / 15 |
| Share of cells attached | 0.226 | 0.124 | 0.260 | 2 / 14 |
| Largest colony, cells | 2.0 | 2.3 | 2.6 | 2 / 8 |

The primary difference has a sign-test p of 0.0005. Attached cells compete for the same tile and pay for glue. Nothing in the chamber hunts single cells, so staying together bought too little. This matches the plan to let simple forms remain successful. A rate was changed once, after pilots: cells first let go so quickly that pairs broke up long before their next division.

Cells in a colony may overlap, because only the distance to the mother is set at birth. In the main ocean, animals still eat attached and single cells alike. That is right for their size: the mouth of a 4 cm animal is far wider than any small colony. The hunter that matters here is another cell.

### Cells that hold on to rock

*Microbes cling to rock* sets `LivingMicrobes::clinging`, on unless you untick it. In `life_trial`: `CLING=1`.

**Why.** The oldest widely accepted traces of life are [layers that microbes built on the sea floor, 3.43 billion years old](https://www.nhm.ac.uk/discover/news/2022/november/oldest-evidence-life-earth-could-help-discover-ancient-life-mars.html). Our cells only bounced off rock. The hope was also that colonies held in the light would [become plants more often](research/food-chain.md#oceans-that-start-with-cells).

**Rule.** The glue that joins cells also holds rock. A cell that touches rock takes hold with up to 0.2 chances a second, in proportion to its glue. It lets go as rarely as cells let go of each other. One cell that holds keeps its whole colony, against swimming and current. Real bacteria [hold more firmly after some minutes](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC5491521/). The rate of taking hold is our choice, no measured one was found. Sources read as search excerpts.

**Test.** Seeds 2501 to 2508, 40 minutes, oceans that start with cells and plankton, with and without. Expectations written down first. [Rows](../experiments/origins/clinging.csv).

| | Clinging | Without | Expected | Met |
|---|---:|---:|---|---|
| Cells kept in place, mean of an ocean | 37 to 55 | 0 | 20 in 8 of 8 | Yes |
| Oceans where a colony took root | 7 of 8 | 7 of 8 | 7 of 8 | Yes, no gain |
| Colonies that took root, all oceans | 22 | 30 | More in 5 of 8 | **No, 1 of 8** |
| Plants at minute 40, all oceans | 237 | 275 | none set | |

A first run let a colony drift for one tick after one of its cells took hold. It gave more in 4 of 8, also a miss. The table holds the repeat without that fault.

**It makes mats and no more plants.** About one in 60 cells on rock lives on light. In these oceans cells take 156,000 units of energy from dissolved food and 9,000 from light. A cell gets up to 12 energy for each unit of dissolved food, minerals included, which [real water keeps apart from edible matter](research/energetics.md). While that lasts, living on light does not pay, wherever a cell sits.

**Cost.** 1 µs a tick.

### Cells that eat cells

**"Microbes can eat each other" is a third switch.** It adds a seventh gene, a mouth, which takes its share of the budget like the other parts.

- **What fits.** A cell takes in a neighbor it touches if the prey, with everything attached to it, holds less energy than the eater. Nothing says that colonies are safe. They are simply more to swallow.
- **Reach** grows with the share of the budget that is mouth.
- **What it gives.** The eater keeps 40%, a value [plankton models have used](https://typeset.io/pdf/gross-growth-efficiencies-of-protozoan-and-metazoan-1eyw0ks53k.pdf) for single-celled eaters. 9.4% feeds the water and the rest is respired. A meal of 25 energy occupies a cell that is one third mouth for about 40 seconds.
- **Its own kind.** A cell spares any other whose genes differ by no more than one mutation. Without that it would eat its daughters.

**With predators, cells stay together more and grow bigger.** 24 new seeds, two hours each. In the control, mouths are inherited and paid for but never close. The two measures in bold were fixed after two pilots and before these seeds ran, each tested at 0.025. `python experiments/microbes/selection.py TEST_BINARY OUTPUT.csv --colonies --engulf --minutes 120 --seeds 301-324`, [rows](../experiments/microbes/engulfing.csv).

| Mean after 120 minutes | Start | Mouths work | Control | Seeds up / down | p |
|---|---:|---:|---:|---:|---:|
| **Glue gene** | 0.498 | 0.420 | 0.282 | 19 / 5 | 0.007 |
| **Energy at division** | 34.9 | 34.7 | 24.8 | 21 / 3 | 0.0003 |
| Share of cells attached | 0.217 | 0.337 | 0.138 | 22 / 2 | |
| Largest colony, cells | 2.0 | 3.8 | 2.2 | 18 / 0 | |
| Share of the budget in the mouth | 0.179 | 0.141 | 0.088 | 19 / 5 | |
| Living cells | 154 | 254 | 317 | 3 / 20 | |

- **It agrees with the lab.** Algae kept with a cell that swallows them [became multicellular](research/history-of-life.md#step-by-step), and only then.
- **The glue gene still fell,** from 0.50 to 0.42. Predators make up for much of what attachment costs, not all of it. Colonies stay small.
- **Few cells live by hunting.** About 1% put more into the mouth than into light or nutrients. Most eaters are omnivores.
- **Whole oceans.** Six pairs of 20 minutes, seeds 801 to 806. Cells swallowed 139 to 241 others. Attachment did not rise, 38 attached cells against 49 in the median, which may be too short a time. All six had more animals, 125 against 82 in the median. Nobody predicted that, so it needs its own test.

### Why colonies stay small

Eight chambers of an hour with predators, seeds 1 to 8. A look, with no bar set beforehand. `MICROBE_COLONIES=1 MICROBE_ENGULF=1 MICROBE_MINUTES=60` in `microbe_trial`, [rows](../experiments/microbes/colony-size.csv).

| Cells in the colony | Time lived, cell-hours | Swallowed, per cell-hour | Income a second |
|---|---:|---:|---:|
| 1 | 1,248 | 8.7 | 0.175 |
| 2 | 484 | 2.6 | 0.161 |
| 3 | 118 | 0.13 | 0.154 |
| 4 or more | 65 | 0 | 0.141 |

- **Three cells are already safe.** No eater holds more than 60 energy, and prey counts with all that is attached to it. A fourth cell only costs income, because neighbors share the same water.
- **The gain and the cost are close.** Being swallowed 6 to 9 times less often is worth about as much as what a lower income costs in growth, by a rough estimate.
- **Not shown:** that attached cells grow more slowly than their income says. They divide a third as often as single ones, but pairs are newborn and tend to part before they divide.
- **What nature has and we do not.** Cells of very different sizes. Ours divide between 20 and 55 energy, less than a threefold range, so no hunter is ever big enough to make a colony of ten worth it.

### Cells of many sizes

An optional rule, `sizes`, off by default. In a new ocean *Cells of many sizes* turns it on, and [no more animals](research/food-chain.md#the-first-days) follow. Cells are then drawn as wide as they are. The gene for the size at which a cell splits then spans 5 to 2,000 energy, 400 times the volume, where it spanned 20 to 55. Size changes what a cell can do, with a cell of 30 energy as the unit:

| | Grows with volume to the power | Basis |
|---|---:|---|
| Food and gas taken up | 1/3 | Diffusion to a ball arrives in proportion to its radius |
| Light caught, price of glue | 2/3 | Outline and surface |
| Upkeep, digestion, motor power | 0.77 | What plankton eat for their volume falls as volume to the −0.23 (Hansen et al. 1997, read as a search excerpt) |
| Speed | 0.22 | That motor power against the drag on a small ball |

Eight chambers of an hour with mouths and colonies, seeds 501 to 508. `MICROBE_SIZES=1` in `microbe_trial`, [rows](../experiments/microbes/cell-sizes.csv). Both expectations were written down after a pilot on seeds 1 and 2 and before these runs.

| | One range | Many sizes | Expected | Met |
|---|---:|---:|---|---|
| Largest tenth of cells against the smallest, by energy | 1.8 to 3.7 times | 4.2 to 6.3 times | Wider in at least 6 of 8 | Yes, all 8 |
| Share of cell time in colonies of four or more | 2.4% | 8.1% | More in at least 6 of 8 | Yes, all 8 |
| Largest colony at the end | 2 to 5 cells | 3 to 11 cells | Not set | |
| Colonies of four or more swallowed, per cell-hour | 0 | 2.5 | Not set | |

- **Large colonies are no longer safe, and there are more of them.** A lone cell is swallowed 6.5 times an hour, one in a colony of four or more 2.5 times. So each further cell now helps.
- **Eating is what does it.** With mouths that never close the share is 2.5%, lower in all 8 chambers, [rows](../experiments/microbes/cell-sizes-toothless.csv). This control was added after the first result.
- **Not shown: that glue is favored.** The glue gene is higher with mouths in only 5 of 8. Swallowed cells also free places under the cap, and the others divide 1.3 to 2 times as often, which builds colonies too.
- **Artificial cap.** All these chambers stand at the limit of 500 cells and refuse divisions, so they were run again without that.

**Again, with food as the limit.** With `sizes` the cap is now 1,500. Same seeds, so this is a check on the result above and not a new test. [Rows](../experiments/microbes/cell-sizes-free.csv).

| | One range | Many sizes | Many sizes, no mouths | Many sizes ahead |
|---|---:|---:|---:|---|
| Cell time in colonies of four or more | 2.4% | 6.9% | 0.8% | 8 of 8 against both |
| Largest tenth against the smallest, by energy | 1.8 to 3.7 times | 2.0 to 4.4 times | | 5 of 8, **no longer met** |
| Cells at the end | 187 to 297 | 766 to 1,365 | 1,403 to 1,500 | |

- **Colonies hold up.** Seed 501 is a near tie, the others are clear.
- **The wide range of sizes does not.** Much of it was cells waiting at the old cap and swelling to 60 energy. Free to split, they do so early, and most become tiny.
- **Food holds the hunted cells.** They never reached 1,500, and in two chambers a cap of 6,000 gave the same cells. Without mouths, 5 of 8 chambers do reach it, so there the cap still acts.
- **Speed.** About 1,000 cells cost 0.44 ms a tick in the chamber, where 500 cost 0.28 ms.

### Cells with different jobs

**A rule that exists and stays off.** Each cell inherits a second way to split its budget, and a gene for how often an attached daughter uses it. A cell on its own always uses the first. Nothing rewards two kinds of cell. I hoped one cell would steer while the others feed, because attached swimmers that disagree cancel out.

**It did not pay.** 24 new seeds, two hours each. In the control, jobs are inherited and given out, but every cell builds its first budget. The two measures in bold were fixed after two pilots and before these seeds ran, each tested at 0.025. `python experiments/microbes/selection.py TEST_BINARY OUTPUT.csv --colonies --engulf --jobs-rule --minutes 120 --seeds 401-424`, [rows](../experiments/microbes/jobs.csv).

| Mean after 120 minutes | Start | Jobs work | Control | Seeds up / down | p |
|---|---:|---:|---:|---:|---:|
| **Use of two jobs:** chance of the second, times how much the two differ | 0.142 | 0.142 | 0.162 | 9 / 15 | 0.31 |
| **Glue gene** | 0.498 | 0.284 | 0.361 | 7 / 17 | 0.06 |
| Largest colony, cells | 2.0 | 3.0 | 3.3 | 6 / 10 | |
| Swimming share, first job | 0.180 | 0.140 | 0.157 | 5 / 19 | |
| Sensing share, first job | 0.181 | 0.052 | 0.049 | 10 / 14 | |

- **Likely reasons, not tested.** Swimming and sensing lose ground in this chamber, so a cell that steers has nothing to sell. Colonies of two or three cells lose a third of their income or more when one stops feeding. And every part pays in proportion to its share, so a specialist earns no more for each share than a generalist.
- **Real algae agree.** In the family of Volvox a cell cannot swim through its whole division, because the wall holds its flagella in place. That [hurts colonies of more than 32 cells](https://pmc.ncbi.nlm.nih.gov/articles/PMC1360517), and relatives with 4 to 64 cells have only one kind. Ours have two or three cells and can swim while they divide, so one kind is what to expect.
- **Shape may matter too.** In one model, [limits on which cells can share](https://elifesciences.org/articles/54348) make it much easier for cells to specialize. Ours share with the whole colony. Both papers were read as search excerpts, not in full.
- **Not a proof.** One chamber, with steady vents. A sea with drifting food could differ.

**Again with cells of many sizes.** The same test, measures and bar, with `MICROBE_SIZES=1` and seeds 701 to 724, [rows](../experiments/microbes/jobs-sizes.csv). Still no gain.

| Mean after 120 minutes | Jobs work | Control | Seeds up / down | p |
|---|---:|---:|---:|---:|
| **Use of two jobs** | 0.126 | 0.153 | 8 / 16 | 0.15 |
| **Glue gene** | 0.355 | 0.339 | 15 / 9 | 0.31 |
| Largest colony, cells | 5.6 | 6.4 | 5 / 15 | |

- **The cap spoils this test.** Every chamber stood at 500 cells. One or two cells starved in two hours, and 8,900 died by accident. When a place falls free, a lot decides which of the many waiting cells divides. A cell that earns more then gains almost nothing, so no way of life that pays in food can be favored, jobs included.

**A third time, with food as the limit.** Same measures and bar, cap of 1,500, seeds 725 to 748, [rows](../experiments/microbes/jobs-food.csv). About 1,040 cells lived in each chamber and almost no division was refused. No gain again.

| Mean after 120 minutes | Jobs work | Control | Seeds up / down | p |
|---|---:|---:|---:|---:|
| **Use of two jobs** | 0.153 | 0.171 | 11 / 13 | 0.84 |
| **Glue gene** | 0.360 | 0.426 | 8 / 16 | 0.15 |
| Share of cells at a second job | 0.111 | 0.187 | 5 / 19 | 0.007, not a measure set beforehand |

- **The cap was not the reason.** Where a second job really changes a cell, fewer cells hold one. In these chambers it seems to cost more than it brings.
- **Settled for now.** Three tests of 24 seeds say the same. Jobs stay off. Try again only when something pays for a split, such as a cell that cannot feed and swim at once, or colonies far above 10 cells.

### From cells to animals

**An animal inherits its genes from the cells it grows from.** Every heritable cell carries a full set of body genes that it never uses. They copy and mutate at each division, as rarely as the genes the cell does use. The animal takes them over whole, diet and number of body links included. Its family remembers which cell family it came from and after how many divisions.

**Where cells can form colonies, only a colony becomes an animal.** All of its cells go into it. Together they must hold what a mother of that kind would give one of her young. Without colonies a single cell with 30 energy still can. [Colonies can become plants as well](research/food-chain.md#oceans-that-start-with-cells), under a rule that starts off.

Four seas, seeds 1101 to 1104, 20 minutes, every rule on. The bars were set before each arm ran. [Animals](../experiments/origins/founders.csv), [seas](../experiments/origins/oceans.csv).

| | Lone cell, random genes | Lone cell, inherited | **Colony, inherited** | Bar |
|---|---:|---:|---:|---:|
| First animals that had young | 138 of 482, 28.6% | 117 of 563, 20.8% | **110 of 312, 35.3%** | 28.6%, met |
| Divisions before the animal | 0.3 | 0.5 | **2.4** | 3, missed |
| Gene bytes that differ, same cell family, of 32 | 28 | 3 to 9 | **6 to 8** | below strangers, met |
| Gene bytes that differ, strangers | 28 to 29 | 29 | 29 | |
| Animals after 5 minutes, mean | 68 | 56 | 32 | |
| Animals after 20 minutes, mean | 191 | 312 | 228 | alive in 4 of 4, met |

- **Inheriting alone made things worse.** The old rule picked a diet that suited the place. Inherited diets are blind, and animals that cannot take dissolved food mostly fail.
- **Colonies helped, and the reason is open.** A colony gives more energy to start with, so its better record may be food and not descent.
- **Compare totals, not single seeds.** In these runs two plants dying in one tick could be cleared in a random order, so a seed did not always repeat exactly. The fix came later.
- **The line is still short.** Most cells that turned into animals under the old rule had never divided at all. Two divisions are a start and not a long history.
- **The body genes are not tested in the cells.** They drift until an animal is born. What a colony does well does not yet shape the animal it becomes.
- **The jump is still one step.** Real bodies came from colonies whose cells first took on different jobs. Ours do not divide their work.

## Acceptance experiments

| Setup | Expected evidence |
|---|---|
| 10,000 independent passive tracers in unbounded still water for one second, then repeat at half the timestep | Near-zero mean displacement. Mean squared distance within 5% of `4 D t` at both resolutions. For planar headings, mean `cos(Δθ)` approaches `exp(−Dr t)`. |
| Passive tracers in uniform flow, Brownian noise disabled | Travel equals flow times duration. No actuator work. |
| Reciprocal bend versus traveling bend in the ideal low-Re fixture | Reciprocal displacement tends to zero under refinement. A coordinated stroke can translate. Reversing a full stroke in time reverses the displacement under the same ideal assumptions. |
| A dark patch with no external inflow or chemical source | Reserves can be recycled or depleted. No spontaneous increase in the tracked carbon total. |
| One family changes representation while pinned | Same ID, ancestry and inventories before and after, with all remodeling loss explicitly charged. |
| Matched runs with and without recurring founders after the first wave | Show births and surviving descendant counts independently of immigration. An extinct branch stays extinct. |
| Same seed and commands, microscope open versus closed | Identical authoritative state at every sampled tick. Compare identical tick counts at each display speed. |

**Formula check independent of the game.** A NumPy reference calculation for the 0.5 μm example gave mean squared distances of 1.700 and 1.717 μm² at 60 and 120 steps per simulated second, against a prediction of 1.718 μm². These are reference results for an ideal passive sphere. The desktop simulation needs its own test.

```python
import numpy as np

for hz in (60, 120):
    rng = np.random.default_rng(42)
    state = np.zeros((3, 10_000))  # x, y in micrometers and heading in radians
    D = np.array([0.42943956455, 0.42943956455, 1.28831869366])[:, None]
    for _ in range(hz):
        state += rng.standard_normal(state.shape) * np.sqrt(2 * D / hz)
    msd = (state[:2] ** 2).sum(axis=0).mean()
    assert abs(msd / (4 * D[0, 0]) - 1) < 0.05
    print(hz, msd)
```

For the first playable milestone, build one bright shelf and one dark vent pocket. Ask whether a player can explain how a family reached the second patch, what it spent getting there, and how its descendants survived the night. Delay more metabolic pathways until the simple budget closes.
