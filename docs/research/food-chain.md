# Who feeds the ocean

In our ocean animals drink their food. Most of what they eat is `nutrients`, the food dissolved in each water tile, and plants and cells live on the same supply. This page measures that and tests what happens without it.

## What is real

- **Animals barely live on dissolved food.** Sponges do, and many get [56 to 97% of their carbon](https://pmc.ncbi.nlm.nih.gov/articles/PMC6939258) that way. [No other many-celled animal of the sea is known to](https://pmc.ncbi.nlm.nih.gov/articles/PMC7490408).
- **Small life is eaten fast.** Single cells eat [59 to 74% of what algae make in a day](https://typeset.io/pdf/phytoplankton-growth-microzooplankton-grazing-and-carbon-4we9j3gjyq.pdf). Reviews give animals of the plankton 12 to 35%. Some authors think the first figure is too high.

Read as search excerpts, not in full.

## An ocean without plants

Should the sea be full of plants before life begins? No. [Seaweeds came long after cells](history-of-life.md). So seeds 1901 to 1904 ran for 40 minutes with and without plants at the start (`BARE=1`), a look with no bar set beforehand. [Rows](../../experiments/food/plantless.csv), means of the last five minutes.

| | With plants | Without |
|---|---:|---:|
| Animals, four oceans together | 1,414 | 1,072 |
| Food from dissolved nutrients | 73 to 78% | 71 to 82% |
| Food from plants | 0 to 5% | 0 |

Animals do nearly as well without plants, because plants feed almost nobody. They could be left out at the start, but as things stand their arrival would hardly matter.

## Less dissolved food

`RealEnergy.barred` is the share that animals can no longer take up. It stays in the water for plants and cells. Zero by default. `DISSOLVED=0.25` in `life_trial` leaves a quarter. Pilot of four oceans of 15 minutes, seeds 2001 to 2004, [rows](../../experiments/food/dissolved.csv).

| Dissolved food left | All | Half | Quarter | None |
|---|---:|---:|---:|---:|
| Animals per ocean, last five minutes | 156 | 131 | 79 | 52 |
| Young per animal that lived | 0.80 | 0.74 | 0.51 | 0.26 |
| Animals grown from cells, all oceans | 333 | 373 | 471 | 577 |
| Share of what cells make that animals eat | 9.0% | 8.6% | 4.4% | 5.7% |

Expected beforehand: fewer animals, more cells and plants, and extinction somewhere below a quarter. Animals fell and cells rose. Plants did not change. Animals did not vanish, but **with none they only last because cells keep growing into new ones.** Those leave a quarter of a child each.

**More cells do not help.** With [cells of many sizes](../origins.md#cells-of-many-sizes) an ocean holds 1,500 cells, again the most allowed. Animals had food in reach 11% of the time, not 3%, and still numbered 27 an ocean, not 52, because most cells are tiny.

## Why living food is not enough

The ocean may hold 500 cells, a limit for speed. That is roughly one for each 30,000 square pixels of water. A mouth 10 wide on an animal moving 20 a second then meets one in two or three minutes. A whole cell of 30 energy pays for about that long. These are estimates by hand, but they say why a good hunter only just breaks even. The dissolved pool holds roughly ten times as much energy as all cells together.

A real sea holds millions of cells for each animal. Drawing each one is out of reach, so the cells too many and too small to draw are missing. Dissolved food stands in for them today, wrongly: it needs no light or gas, and grows back where nothing lives.
