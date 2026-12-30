# Life on vent gas, and then on light

**CELL-2, a fourth rule for microbes.** Cells live on what the water really holds: gas from vents, light with that gas, or light with water. Only the last makes oxygen. No ocean in the menu uses it yet. It is the cell half of an ocean that starts without oxygen and has to make its own.

## What cells can do

| Way of life | Needs | Leaves | Energy, and where the number comes from |
|---|---|---|---|
| Vent gas in the dark, no oxygen | Hydrogen sulfide | Less sulfide | 74 kJ/mol. A culture that lives on sulfide, iron sulfide and carbon dioxide gets [295 kJ for four sulfides](https://pmc.ncbi.nlm.nih.gov/articles/PMC6452648/). |
| Vent gas with oxygen | Sulfide, oxygen | Sulfate | [829 kJ/mol](https://pmc.ncbi.nlm.nih.gov/articles/PMC4440400), 11 times more. A vent bacterium fixed 0.35 carbon and used 1.65 oxygen for each sulfide. |
| Hydrogen, no oxygen | Hydrogen | Less hydrogen | 32.75 kJ/mol, a quarter of the 131 kJ in the same paper's step from hydrogen to methane. With oxygen 237 kJ/mol, a textbook value that I did not look up. |
| Light with vent gas | Light, sulfide or hydrogen | Less sulfide | 1.8 times what the same light gives with water. A bacterium that can do both fixed [0.059 and 0.033 carbon for each photon](https://scilit.com/publications/dc8cd05346ee73b62c781d1d11a89ba7). |
| Light with water | Light | Oxygen | As light in today's oceans. 0.08 mg/L of oxygen in a tile for each unit of energy, as for our plants. |

- **Two new genes.** One builds the parts that live on gas and takes its share of the budget like the others. The other sets how much of the light machinery uses water instead of gas.
- **The first cells use no light.** They arrive with random genes for everything else and zeros for both light genes, so both have to evolve. That is a choice about the start, taken from [the order in which life appeared](https://pmc.ncbi.nlm.nih.gov/articles/PMC5972617).
- **Breathing.** A cell burns what it spends, if there is oxygen. Without it, food is broken down at a fifteenth of the pace, about 2 ATP instead of 30. Half of the full pace is reached at 0.1 mg/L, about 1% of today's oxygen.
- **Accounts.** Oxygen made, oxygen used and sulfide used are counted, and the energy ledger has a line for vent gas.
- **The journal** notes the first cell to divide on gas, on light with gas and on light with water, the first to swallow another, and generation records. A cell counts only once it divides, because that proves it can make a living.

## What happened

A slope of open sea, 60 by 60 tiles, with 20 vents in the light and 20 in the dark. Real currents, no oxygen, no arrivals after the first 120 cells. These are pilots to learn how the rule behaves. Nothing was fixed beforehand, so there are no significance tests. [Rows](../../experiments/microbes/vent-life.csv) every 30 minutes.

**Today's vents are too weak for a dark start.** By arithmetic, 0.1 mg/L a second from 40 vents feeds about 11 cells without oxygen. After an hour 0 to 4 cells were left in every chamber, with or without gas in the water at the start (seeds 1 and 2).

**With seven times the food, life in the dark lasts.** All six chambers kept 71 to 98 cells for five hours and about 100 generations. The share of the budget in vent parts rose from 0.22 to 0.46. Seven is not a free choice. Vents in iron-rich rock give [10 to 26 mmol/kg of hydrogen and under 1 of sulfide](https://ui.adsabs.harvard.edu/abs/2010GMS...188..265C/abstract), and hydrogen with carbon dioxide gives 131 kJ for four molecules. At 13 hydrogen for each sulfide that adds up to about seven times the energy. The chambers used more sulfide in its place.

**Light users did not evolve, and more light was not enough.** I expected them once vents stood in brighter water. That was wrong.

| First cells | Shallowest vent | Minutes | Budget for light, start and end | Living mainly on light, start and end |
|---|---|---:|---:|---:|
| No light genes | 4 m deep | 300 | 0, 0.03 | 0, 0 |
| No light genes | 1 m deep | 180 | 0, 0.02 | 0, 0 |
| Random light genes | 4 m deep | 90 | 0.18, 0.12 | 50%, 2% |
| Random light genes | 1 m deep | 90 | 0.18, 0.18 | 50%, 8% |

Means of six seeds each. Cells that have light genes keep them as a side income where it is bright, and specialists die out.

**The likely reason is gas everywhere.** The closed box holds 1 to 5 mg/L at every depth. At 2.5 mg/L a part that lives on gas earns 0.18 a second. A light part earns 0.13 four meters down, averaged over a day, and 0.37 at the surface, but cells drift through all depths. Light should win where it is bright and gas is scarce, because it needs 64 times less gas for the same energy. A closed box has no such place. A real sea does.

Raising the yield of light until it wins would prove nothing. The next step was a whole sea.

```sh
GAS_TOP=12 GAS_FLOW=7 GAS_ARM=mixed GAS_MINUTES=90 GAS_SEEDS=1,2,3,4,5,6 \
  cargo test --release --lib gas_trial -- --ignored --nocapture
```

## In the first sea

The whole volcano map, begun without oxygen, with hydrogen from its vents and nothing else to eat. No plants, animals or later arrivals. Seeds 1001 to 1008. The measure was fixed after a look at seeds 42 and 7: at least 5% of the cells live mainly on light after three hours. [Rows](../../experiments/microbes/first-sea.csv).

**The dark start works.** All eight seas held 57 to 94 cells after three hours and some 55 generations, at today's vent strength plus hydrogen.

**Light users did not evolve in any of the eight.** The largest share was 0%.

**They can live there, though.** The same seeds, with random light genes in the first cells:

| After 90 minutes, means of eight seas | No light genes at first | Random light genes at first |
|---|---:|---:|
| Budget for light | 0.01 | 0.18 |
| Cells living mainly on light | 0% | 16% |

The budget for light began at 0.18 in the second group, so it held. In four of its eight seas 12 to 43% of the cells still lived mainly on light. So light pays its way, and what is missing is the path from nothing. A first small light part earns next to nothing where the cells live, beside the vents, and there are only about 70 cells to try it.

**The first step is a loss where the cells live.** A new part takes its share from all the others. It pays only if light earns more for each share than the whole body earns now. Measured in the same eight seas after 40 minutes, over one full day, for the 359 cells that lived through it (`GAS_STEP=1`):

| Energy a second | |
|---|---:|
| Light, for a whole budget spent on it | 0.035 |
| What the body earns now | 0.126 |
| Change from a first mutation of average size | -0.002 |
| Cells for which that mutation would pay | 35 of 359 |

So the starting value is not too small. Its sign is wrong for nine cells in ten, because most live in the dark. Water without any gas does not help either, since this light needs gas. By the rules it pays best at the sunny edge of the gas: with 0.1 mg/L of each, a whole budget of light would earn about 1.1 at noon and 0.27 over a day at the surface.

**The sea filled with gas.** Sunny tiles with under 0.1 mg/L of gas fell from about 2,100 to about 500 in three hours. The rest are probably in the sealed waters. A real sea loses sulfide to the air and to dissolved iron.

## With a way out for sulfide

Sulfide now escapes to the air and binds to iron. Same map without oxygen, closed to arrivals. [Rows](../../experiments/microbes/first-light.csv). Only the first line had its measure fixed beforehand. The others are short looks at four seeds or fewer.

| First cells | Seas, time | What happened |
|---|---|---|
| No light genes | 8, 3 hours | **No light users in any,** the same bar as before. Budget for light 0.025 at the end, against 0.017 without the way out. |
| No light genes, weak seeps on the sunny floor | 2 seeds at two strengths, 1 hour | No light users. Cells did not stay at the seeps. |
| Random light genes | 4, 5 hours | Light users were 77%, 2%, 0% and 0% of the cells at the end. Water splitting did not evolve. |
| Random genes for light and water | 4, 1 hour | Cells that split water were 8% in one sea and gone in three. |
| The same, spread through the water | 4, 1 hour | They were 25%, 11%, 6% and 0%. |
| The same, spread out and without a motor | 4, 1 hour | 0%, 38%, 2% and 35%. |
| Nothing but light and water splitting, large cells | 4, 1 hour | 0, 33, 27 and 7 cells left. |
| Nothing but light and water splitting, **small cells** | 4, 1 hour | **500 cells in all four, the cap, and oxygen builds up.** |
| The same small cells, carried by the currents | 4, 1 hour | 500 cells in all four, with 0.07 to 0.15 mg/L of oxygen. |

- **Each new way of life starts behind a dip.** A little of it costs more than it earns, for light and again for water.
- **The open sunlit water can feed cells, and light pays enough.** Small cells made only for light and water filled it within 40 minutes. Large ones barely replaced their losses: they take about 250 seconds to double, and an accident takes a cell after 400 on average. Small ones at the surface take about 90, or 1.3 doublings a day.
- **An idea of mine that was wrong.** I had guessed that cells cannot stay in the light. The small ones stay there without any help. That holds when the currents carry them too, as in the game, though less oxygen builds up. In the rows above the last one the currents did not carry cells.
- **Oxygen.** With the small cells the water held 0.17 to 0.22 mg/L after an hour, still rising, against about 10 in today's sea. The cap of 500 cells limited how fast. In the seas where cells had to evolve or began at random, at most 90 mg/L times tiles was made, and nothing built up.
- **So only the path is missing:** from a cell that lives on gas to a small one that lives on light and water. Three things have to come together, and half of each earns less than none.
- **Genes passed between cells** would spread an ability and not create the first one, so they are no answer here.

## Parts that are only built where they feed

Tried and dropped. The code stays on the local branch `trial/gene-switches`.

**Why.** A part costs room in the dark too. Real purple bacteria [switch their light machinery with light and oxygen](https://pmc.ncbi.nlm.nih.gov/articles/PMC101986) (search excerpt). A heritable switch let cells build what feeds on light, dissolved food or vent gas only where that is. All cells started without it.

**On paper it helped.** Eight young seas of 40 minutes, seeds 1001 to 1008, income of 393 cells over one day:

| | Without switches | With full switches |
|---|---:|---:|
| Seas where a first bit of light pays on average | 0 of 8 | 7 of 8 |
| Cells for which it pays | 43 | 93 |
| Cells for which the switches pay | | 311 |

**In the sea it did not.** Eight more seas of three hours, seeds 1101 to 1108, expectations written down first. [Rows](../../experiments/microbes/switches.csv).

| | With switches | Without | Expected | Met |
|---|---:|---:|---|---|
| Seas where a tenth of the cells live on light | 0 of 8 | 0 of 8 | 4 of 8, against 0 or 1 | **No** |
| Seas where the switch gene passes 0.2 | 0 of 8 | | 7 of 8 | **No**, it reached 0.02 to 0.11 |

**Probably too few cells.** A sea holds 50 to 110 of them. A first mutation of the switch is worth under 1% of a cell's income, and in so small a population chance outweighs that. If so, small steps cannot carry any new way of life here, however it is wired. That was not tested by itself. A sea with more and smaller cells, or rare large mutations, would.

**Next:** a path that evolution can walk. How the first ones arise is a choice for the owner.

## Could animals live at vents?

Animals of the first sea spend 3% of their time in the vent region ([one way of life](families.md#one-way-of-life)). Is it poisonous, too hot, too poor or too small? `plankton::tests::larder_report` lets water and plankton settle, without cells or animals, and adds up one day. Seeds 4101 to 4108. [Regions](../../experiments/food/larder.csv), [gas](../../experiments/food/vent-gas.csv).

| Region | Tiles | Plankton per tile | Animals fed per tile | Animals fed in all |
|---|---:|---:|---:|---:|
| Vents | 387 | 0.163 | 0.115 | 45 |
| Sunlit shallows | 1,975 | 0.210 | 0.172 | 340 |
| Kelp forest | 689 | 0.215 | 0.262 | 180 |
| Open ocean | 2,813 | 0.045 | 0.008 | 23 |

Fed means animals of size 1 at rest, at home in that water, if they got all that plankton makes. Unseen hunters take about half, and moving costs more. So these are upper limits.

- **Not poisonous.** No rule for animals reads the gas. Real sulfide harms most animals.
- **Not hot.** The region has 15.4 °C on average. Of the water within nine tiles of a hot vent, 53% is under 15 °C, 47% has 15 to 25 °C, and almost none more.
- **Not poor.** A tile offers two thirds of what one in the shallows does, and 83% of that comes from gas.
- **Small.** The region makes 7% of the food of the sea.
- **Not a living of its own.** Its food is plankton, as in the light, so the same sieve wins there.

**Little gas is left over.** Vents give off sulfide worth 12 to 18 energy a second in each sea, if burnt with oxygen. Plankton already makes 72 to 84% of that. Cells inside an animal, as real tubeworms have, would thus take gas from plankton and not find it unused. They could still gain, because unseen hunters eat half of the plankton and would not reach them. All the gas of a sea is worth the resting upkeep of about 70 animals of size 1. So partners could feed a small second kind of animal, tens at most. This is an estimate, not a test.

## Limits

- Every first sea on this page is the map from before the kelp shelf joined it (commit 4a2ff78). The same seeds give another sea today.
- Oxygen has built up only where every first cell was made for light and water. It has never followed from evolution.

- Water splitting is a slope here: a cell can be 10% good at it. In reality it needed two linked light reactions and a new enzyme, and may have been a rare accident.
- Cells that swallow others do not use oxygen for it yet. Oxygen harms no one yet. Animals do not breathe by these rules.
- Plants use less sulfide for each unit of energy than cells do, 0.03 against 0.0425 mg/L.
- The affinity for sulfide and hydrogen is an assumption. The papers on photons and on hydrogen were read as search excerpts. The two papers on sulfide were read in part.
