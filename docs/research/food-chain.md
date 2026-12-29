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
| Animals per ocean, last five minutes | 156 | 131 | 130 | 43 |
| Young per animal that lived | 0.80 | 0.74 | 0.68 | 0.27 |

Expected beforehand: fewer animals, more cells and plants, and extinction somewhere below a quarter. Animals fell and cells rose. Plants did not change, and nothing died out.

**Two corrections.** At first animals still smelled the food they could no longer take up, which misled them. The table holds the repeat without that fault. And the pilot was too short: this page said that with no dissolved food animals only last because cells keep growing into new ones. [Longer oceans](#plankton) show that to be wrong. They live on cells, and settle after some 20 minutes.

**More cells did not help** in the pilot. With [cells of many sizes](../origins.md#cells-of-many-sizes) an ocean holds 1,500 cells, again the most allowed, and animals numbered 27, not 52, because most cells are tiny. That comparison had the misleading smell on both sides.

## Why living food is thin

The ocean may hold 500 cells, a limit for speed. That is roughly one for each 30,000 square pixels of water. A mouth 10 wide on an animal moving 20 a second then meets one in two or three minutes. A whole cell of 30 energy pays for about that long. These are estimates by hand, but they say why life without dissolved food is lean. The dissolved pool holds roughly ten times as much energy as all cells together.

A real sea holds millions of cells for each animal. Drawing each one is out of reach, so the cells too many and too small to draw are missing. Dissolved food stands in for them today, wrongly: it needs no light or gas, and grows back where nothing lives.

## Plankton

`WorldGrid::plankton` holds that unseen life as an amount per tile, [one kind on light and one on vent gas](../../src/plankton.rs). It has no genes and does not evolve. In a new ocean *Animals need living food* turns it on and bars animals from dissolved food. New oceans have it unless you untick it. In `life_trial`: `PLANKTON=1 DISSOLVED=0`.

- **Growth** takes matter from nutrients, at the pace of the smallest cell that ours can evolve into. Vent gas needs oxygen to burn. Light pays the upkeep at 1% of the light at the surface, [the common limit of the sunlit sea](https://www.frontiersin.org/articles/10.3389/fmars.2023.1052307). Full light gives 30 times the upkeep, [so that the sea is as fertile as a coast](#as-fertile-as-a-coast). It was ten in the trials before that.
- **Loss.** It burns its upkeep, and unseen hunters clear more where it is thick. Matter goes back to the nutrients, as its energy came from light or gas.
- **Eating.** An open mouth strains the water that swimming and its own current bring. That clears up to 12 times the body a second, a million a day, [the measured value for animals of the plankton](https://www.journals.uchicago.edu/doi/reader/10.1086/675241). The current costs nothing yet, which is generous.
- **It moves** with the water, and never enters rock or air.

Light plankton fills the upper 40 tiles and gas plankton lies around vents and below. Nobody drew that.

### Do animals gain by it?

Eight oceans of 40 minutes, seeds 2201 to 2208, no dissolved food. From minute 20 on no cell could become an animal. Expectations written down first. [Animals](../../experiments/food/plankton-animals.csv), [diet](../../experiments/food/plankton-diet.csv).

| | With plankton | Without | Expected | Met |
|---|---:|---:|---|---|
| Animals at minute 20, mean | 86 | 70 | More in 7 of 8 | No, 3 of 8 |
| Plankton in the food | 21 to 39% | 0 | A quarter in 7 of 8 | Yes, 7 of 8 |
| Oceans with animals at minute 40 | 8 | 8 | 6 of 8 | Yes, but the control as well |
| Animals at minute 40, mean | 78 | 66 | none set | |

**Plankton is a third of the diet and no proven gain.** Animals live without dissolved food either way. The means lean toward plankton, but single oceans differ far more than the two rules do.

| Share of what plankton makes | Here | Real seas |
|---|---:|---:|
| Eaten by unseen hunters | 52% | 59 to 74% |
| Eaten by animals | 14% | 12 to 35% |

**What limits them.** Animals swim 1 to 3 pixels a second, under a fifth of their length. They empty their tile and stay in it. A current seven times stronger brought only 1.7 times the plankton. So a faster swimmer should eat more here, which our ocean never offered before. Whether speed evolves for it has not been tested.

**Cost.** 33 µs a tick for growth and 10 for the drift, of about 1,400 with eight oceans running at once.

**Not physical yet.** Plankton does not shade the water below, feels no temperature, and is not eaten by the cells we can see. At night the light model leaves some light at every depth, which plankton ignores.

## Oceans that start with cells

*Life starts with cells* in a new ocean sets `LivingMicrobes::rooting`, on unless you untick it. Then no plant is placed. In `life_trial`: `ROOTS=1`.

**Why.** Seaweeds descend from cells that stayed together. The oldest known one, a billion years old, already had [a foot that held it to the ground](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/S0094837300021485) and stood up into the light. Read as a search excerpt.

[**How a plant begins.**](../../src/rooting.rs)

- A colony of two or more cells has to touch rock, make more food than it eats, and be able to live there as a plant. There must be room.
- Then it may settle, with the chance per second that also founds animals. All its energy goes into the spore. From there it is a plant like any other.
- Every cell carries the genes of a plant, unused, beside those of an animal. They mutate as rarely. The plant keeps the light machinery of its cells, which was tested in them.
- **Makers become plants and eaters become animals.** Under this rule a colony that makes its own food no longer turns into an animal.

**Test.** Eight oceans of 40 minutes, seeds 2301 to 2308, with plankton and no dissolved food for animals. From minute 20 on no colony could become a plant or an animal. Expectations written down first. [Rows](../../experiments/food/first-plants.csv).

| | Result | Expected | Met |
|---|---|---|---|
| A colony took root by minute 20 | 8 of 8, first after 1 to 15 minutes | 7 of 8 | Yes |
| More plants at minute 40 than at 20 | 3 of 8, and none left in 3 | 6 of 8 | **No** |
| Animals alive at minute 40 | 8 of 8 | 7 of 8 | Yes |

**Plants arise, but stay rare.** One to 14 colonies took root in an ocean. Afterwards 0 to 21 plants stood there, too few to be safe from chance. Of all the energy in spores, 43% fell where another plant already stood, and 40% where there is no rock.

**With newcomers all the way**, as in the game, 6 of the 8 oceans have 2 to 26 plants at minute 40, and two have none.

**With dissolved food** in place of plankton, animals number 144 to 500 at minute 40, the most allowed. Plants took root in 7 of 8 and were left in 3.

**Open.** Which of the plant kinds of its region a colony becomes is drawn at random. Animals still arrive before plants, within the first minute, as they need only a colony that eats.

**Why some oceans get no plants.** Seeds 2401 to 2408, 20 minutes, counted once a minute. Of 50 to 86 attached cells only 1 to 7 make their own food, and about one in thirty of those is beside rock. Most that touch rock could live there. So the two hurdles are that few colonies live on light, and that they float in open water, as nothing holds a sticky cell to rock.

## Minerals are not food

Until now one number per tile was both. Plants built with it, and cells lived on it, in full darkness too. It came back out of the ground by itself, so most energy in our ocean came from nowhere. *Minerals are not food* in a new ocean keeps the two apart. It is ticked from the start, and works only together with plankton and heritable microbes. In `life_trial`: `MINERALS=1`.

**What is real.** Bacteria may channel [up to 50% of what the sea produces](https://academic.oup.com/nsr/article/5/4/481/5053813), as dissolved matter from other life. The part that is easy to eat has [a half-life of hours to days](https://pmc.ncbi.nlm.nih.gov/articles/PMC7400608).

[**The rule.**](../../src/plankton.rs)

- **Minerals** build plants, plankton, and cells that live on light or gas. They feed nobody. They still seep out of the ground, but bring no energy.
- **Edible matter** is the third amount beside the two kinds of plankton. It comes only from life: what unseen hunters spill, dead cells, plants and animals, waste, and leftovers. It drifts with the water, and cells take it up.
- **It rots** to minerals over three of our days, the slow end of the real range.
- **What is burnt** gives its minerals back. In a sealed chamber the matter in minerals, edible matter, plankton and cells stays the same.
- **Newcomers** among the cells are paid for with edible matter. In the first pilot minerals still paid, which gave cells as much energy as light did.
- **A new ocean** starts with the plankton and edible matter that hour-long pilots settled at. From a mere trace there were almost no animals for 15 minutes. Since then [the water also settles first](#water-that-settles-first).

So energy enters by light and vent gas alone, besides what an ocean starts with and new founders bring.

**Test.** Eight oceans of 40 minutes, seeds 2701 to 2708, with plankton, cells that take root and cells that hold on to rock. Newcomers arrive as in the game. Goals written down first. [Oceans](../../experiments/food/minerals.csv), [diet](../../experiments/food/minerals-diet.csv).

| | Minerals apart | As before | Goal | Met |
|---|---:|---:|---|---|
| Oceans with animals at minute 40 | 8 | 8 | 8 of 8 | Yes |
| Dissolved matter in the food of animals | 0 | 0 | Under 25% | Yes, but the control as well |
| More cells that make their own food | 3 of 8 | | 6 of 8 | **No** |
| Animals at minute 15, mean | 18 | 59 | none set | |
| Animals at minute 40, mean | 68 | 73 | none set | |
| Families at minute 40 | 2 to 9 | 7 to 18 | none set | |
| Cells at minute 40, mean | 194 | 497 | none set | |

- **As many animals in the end, on a third of the cells.** They eat more plankton, 49 to 70% of their food against 29 to 41%.
- **Food limits cells now, not our cap.** Before, 6 of 8 oceans held 500 cells, the most allowed. Now none does.
- **Slow start and few families.** Cells first fall to about half, and animals follow them late. Then hunters and prey rise and crash together, and few families come through.
- **Minerals are plenty**, 0.95 per tile at the end, where 1 is full. So they are not what holds back cells that live on light. Eaters live better, on what the plankton leaves behind, and plankton does not shade the cells below it yet.

| Share of what plankton makes | Here | Real seas |
|---|---:|---:|
| Eaten by unseen hunters | 61% | 59 to 74% |
| Eaten by animals | 11% | 12 to 35% |
| Taken up by cells as edible matter | 38% | up to 50% |

**Cost.** None. A tick takes 1.16 ms against 1.57, as there are fewer cells.

### A start with something to watch

First cells have random genes, and most cannot live where minerals are no food. With 120 of them, about half were gone after eight minutes and animals came late. A sea long full of small life has far more to choose from, so such an ocean now starts with 480 cells. It needs no further rule.

**Test.** Eight oceans of 40 minutes, seeds 2801 to 2808, all four trial rules on. Expectations written down first. [Rows](../../experiments/food/lively-start.csv).

| | 480 cells | 120 cells | Expected | Met |
|---|---:|---:|---|---|
| More animals over minutes 5, 10 and 15 | 8 of 8 | | 7 of 8 | Yes |
| Oceans without animals at one of these | 0 | 2 | 0 | Yes |
| Oceans with animals at minute 40 | 8 | 8 | 8 | Yes |
| Animals at minute 5, mean | 13 | 1.5 | none set | |
| Animals at minute 15, mean | 22 | 9 | none set | |
| Animals at minute 40, mean | 63 | 53 | none set | |
| Families at minute 40, mean | 6 | 4 | none set | |

It is still quieter than an ocean where minerals feed cells, which [had 59 animals at minute 15](#minerals-are-not-food) on other seeds. One ocean fell to three animals at minute 30 and came back.

## On by default

The owner chose living food, minerals, life that starts with cells and cells that cling to rock as the default for new oceans. All trials above ran on the volcano, so the other maps were tried too. 40 minutes, no newcomers after 20, seeds 2901 to 2904. [Rows](../../experiments/food/new-defaults.csv).

| Animals at minute 40 | 2901 | 2902 | 2903 | 2904 |
|---|---:|---:|---:|---:|
| Terraces | 84 | 107 | 40 | 38 |
| Chimneys | 187 | 13 | 43 | 66 |
| Chambers | 15 | 0 | 0 | 0 |
| Chambers, all four off | 97 | 25 | 230 | 196 |

At least 7 of the 8 open seas were expected to keep animals, and all 8 did. The chambers lost theirs in 3 of 4, so choosing that map unticks the four rules. Why was not tested. Each chamber is small and closed, so its few animals may have nowhere to go when food runs short.

**A trial stopped on the way.** Terraces 2903 failed the matter check at minute 18, by 0.0000001 of 928. What an animal strains from thick plankton was booked after rounding. It is now booked exactly, and the same seed runs through. The row above is from that run.

## The first days

Why does a new ocean have far fewer animals than one with the old rules? Seeds 3001 to 3008, the first 12 minutes, six days. A look at causes, with no expectation written down first. [Rows](../../experiments/food/early-days.csv).

| Mean of eight oceans | Old rules | New defaults | New, with plants from the start |
|---|---:|---:|---:|
| Animals at minute 5 | 28 | 23 | 28 |
| Animals at minute 12 | 163 | 19 | 39 |
| Animals that grew from colonies | 69 | 25 | 30 |
| Young for each of those | 0.51 | 0.58 | 0.62 |
| Dead young that died within a minute | 28% | 22% | 24% |
| Food per animal and second | 0.33 | 0.28 | 0.25 |
| Cells at minute 12 | 366 | 132 | 124 |
| Colonies at minute 12 | 27 | 4 | 5 |

- **The young do not starve more often.** An animal of the new oceans lives as long as before and its founders have as many young.
- **The cells run out.** The 480 first cells shrink to 132 and 40 colonies to 4. Animals only come from colonies, so few arrive after the third day.
- **Born animals have fewer young,** 0.68 each against 0.82. With fewer arrivals too, the numbers stand still instead of growing.

**Tried and dropped: cells that eat plankton.** Unseen hunters take 146,000 of energy in plankton, more than the 85,000 that cells get from dissolved food. In the sea most of those hunters are single cells. So a mouth also caught plankton, at two speeds, a quarter and a half of a tile a second for a cell that is all mouth. Animals at minute 12 fell from 19 to 11 and 7, cells from 132 to 95 and 91. Plankton was eaten faster than it grew back, so it made 34 and 54% less from light. Code on the local branch `trial/cells-eat-plankton`.

**Tried and left off: cells of many sizes.** A large cell that lives on light takes about 250 seconds to double, and an accident takes one after 400 on average. Small ones [need 90](vent-life.md#with-a-way-out-for-sulfide). So the rule for [many sizes](../origins.md#cells-of-many-sizes) might have saved the first cells. A pilot on the seeds above looked good. Then 40 minutes on seeds 3101 to 3108, no newcomers after 20, expectations written down first. [Rows](../../experiments/food/cell-sizes.csv).

| | Many sizes | One range | Expected | Met |
|---|---:|---:|---|---|
| Cells at minute 12, mean | 641 | 142 | More in 8 of 8 | Yes |
| Colonies at minute 12, mean | 70 | 6 | none set | |
| Seas with more plants at minute 20 | 4 of 8 | | 7 of 8 | **No** |
| Seas with animals at minute 40 | 8 of 8 | 8 of 8 | 7 of 8 | Yes |
| Animals at minute 5, mean | 19 | 21 | none set | |
| Animals at minute 40, mean | 115 | 90 | At least 68 | Yes |

- **Cells and colonies thrive, but no more animals come early.** So a lack of colonies is not what holds animals back. Most of these are tiny and hold too little to become an animal.
- **On the chimneys** 36 animals at minute 40 against 77 before, on the same seeds. One of the four seas was down to 2.
- **Artificial cap.** 9 of 16 seas end at the 1,500 cells allowed.

## Water that settles first

**Why.** A new ocean held the same amount of plankton at every depth. In the light that is 40% of what is there after 12 minutes, and in the deep it is up to ten times too much. Minerals had yet to well up. Animals live just under the food they need to multiply, so a thin start holds them back. Models of the sea run the water until it is steady before they add anything else.

**The rule.** Before a new ocean with plankton opens, `plankton::settle` runs water, light and plankton alone for ten of our days. No drawn cell, plant or animal is there yet. Nobody sets where plankton ends up. It follows from light, minerals and currents. Then the same first cells arrive as before.

**Test.** Eight oceans of 40 minutes, seeds 3201 to 3208, no newcomers after 20, expectations written down first. [Rows](../../experiments/food/settled.csv).

| | Settled | Spread evenly | Expected | Met |
|---|---:|---:|---|---|
| Animals at minute 2, mean | 42 | 15 | none set | |
| Animals at minute 5, mean | 58 | 13 | More in 7 of 8 | Yes, 8 of 8 |
| Animals at minute 12, mean | 68 | 20 | More in 7 of 8, twice as many | Yes, 7 of 8 |
| Animals at minute 20, mean | 40 | 39 | none set | |
| Animals at minute 40, mean | 48 | 49 | At least 37 | Yes |
| Seas with animals at minute 40 | 8 of 8 | 8 of 8 | 7 of 8 | Yes |
| Cells at minute 12, mean | 286 | 135 | none set | |

- **The quiet first quarter of an hour is gone.** What comes after 20 minutes is as before.
- **Boom and dip.** Edible matter had piled up in the light with nobody there to eat it. The first animals live well on that and fall by 40% until minute 20. Then they recover.
- **Terraces and chimneys** keep their animals in 8 of 8, with 79 and 91 at minute 40 against 67 and 77 before.
- **The chambers stay poor.** With the four rules they end with 15, 8, 1 and 0 animals. So that map still starts with the rules off.
- **How long.** In a pilot on seeds 3001 to 3008, 5, 10 and 20 minutes of settling gave 56, 54 and 68 animals at minute 12, against 19.
- **Cost.** The water takes steps five times as long as in the game, which changes the rows of the map by less than 5%, or by 0.001 where there is next to nothing (`settling_report`). *Create ocean* waits 2, 4 or 7 seconds for a cove, a bay or a sea. Nothing is slower afterwards.

## As fertile as a coast

**Why.** Under the old default, animals [paid 15 to 17% of their upkeep](families.md#a-fault-found-on-the-way). *Temperature matters* charges it in full, and then only a quarter of them could live. Either upkeep was too high or the sea too poor, so both were compared with real ones.

- **Upkeep fits.** At full price an animal pays about 0.27 energy a second, the 0.275 of a [resting fish of 0.5 g](../../src/budget.rs).
- **The sea was poor.** It made 116 g of carbon per m² and year with *Temperature matters*, 74 without. [Real coasts make 252 on average and 185 in the median, over 131 places](https://bg.copernicus.org/articles/11/2477/2014/), and the [middle of an open ocean under 100](https://courses.washington.edu/ocean101/Lex/Lecture27.pdf). Both read as search excerpts. Ours is shallow, sunlit and has vents.
- **How it is counted.** Everything plankton builds in an hour, 12 energy a unit. 0.275 energy a second stands for 2.9e-4 W, a gram of carbon for 39 kJ, and the sea is 160 tiles long and one tile wide, 0.49 m².

**The rule.** `VIGOR`, growth in full light over upkeep, was an assumption of 10. It is now 30, the closest of four values to 252. The number of animals did not choose it. Pilot, seeds 3701 to 3704, 40 minutes, *Temperature matters* on:

| `VIGOR` | 10 | 15 | 20 | 30 |
|---|---:|---:|---:|---:|
| g of carbon per m² and year | 125 | 184 | 220 | 225 |
| Animals, minutes 20 to 40 | 25 | 38 | 38 | 82 |

**Test.** Expectations written down first. New is 30 with *Temperature matters*, old is what new oceans had. Seeds 3801 to 3808 for an hour, terraces and chimneys 3801 to 3804 for 40 minutes. [Rows](../../experiments/food/full-upkeep.csv).

| | New | Old | Expected | Met |
|---|---:|---:|---|---|
| Animals, minutes 30 to 60 | 71 | 81 | At least 80% of old | Yes, 88% |
| Animals, minutes 5 to 15 | 75 | 76 | At least 60% of old | Yes |
| Seas with animals at the end | 8 of 8 | 8 of 8 | All | Yes |
| The same on the other two maps | 8 of 8 | | 7 of 8 | Yes |
| g of carbon per m² and year | 199 | 85 | 185 to 320 | Yes |
| Distance from the preferred temperature | 4.3 °C | 17.1 °C | Under 5 °C | Yes |
| Seas with rooted plants at the end | 7 | 7 | At least 6 | Yes |

- **One family still wins,** 87% of the animals against 91%. Nothing here was meant to change that.
- **Lives are shorter.** Most animals starve, and fewer reach old age.
- **Cost.** 0.75 to 0.78 ms a tick against 0.65 to 0.69 in two seas, as there are more cells and carcasses.
- **Chambers** keep the old temperature rule, as they keep the other old rules.

**Not physical yet.** Real algae seldom grow more than two or three times a day over. In full light ours can do about twice that by the day of the game, which lasts two minutes. Animals live far faster than that day, so plankton has to as well. No single clock fits both.

## Cells that sink

**Why.** Colonies that live on light hardly ever meet rock. A sea has about eight cells in them during the first half hour, and one of them is beside rock in 7% of the minutes counted. Our cells weighed nothing, while real ones are a little heavier than water.

**The rule.** *Microbes sink* in a new ocean, off unless you tick it. In `life_trial`: `SINK=1`. A single cell sinks 0.18 metres a day, [measured in a small flagellate while it grows](https://bionumbers.hms.harvard.edu/bionumber.aspx?id=105172) (search excerpt). Small cells mostly stay [below one metre a day, and large diatoms can pass ten](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC12837670/) (search excerpt). A colony sinks faster, by the square of its radius (Stokes). For large diatoms the measured power is lower, 1.2 to 1.6. A cell can swim against it.

**Test.** 40 minutes with newcomers all the way, as in the game, on water that has settled. Volcano seeds 3401 to 3408, the other maps 3401 to 3404. Expectations written down first. [Rows](../../experiments/food/sinking.csv).

| | Sinking | Weightless | Expected | Met |
|---|---:|---:|---|---|
| Volcano: seas with plants at minute 40 | 7 of 8 | 7 of 8 | 7 of 8, no fewer than without | Yes |
| Volcano: plants at minute 30, mean | 26 | 25 | 1.5 times as many | **No** |
| Volcano: animals at minute 40, mean | 90 | 65 | At least 49 | Yes |
| Terraces and chimneys: seas with plants at minute 40 | 7 of 8 | 5 of 8 | 7 of 8, no fewer than without | Yes |
| Terraces: plants at minute 30, mean | 34 | 17 | none set | |
| Chimneys: plants at minute 30, mean | 120 | 21 | none set | |

- **On the volcano it does nothing for plants.** Pilots at 0.1 and 0.33 metres a day had them in 7 and 8 of 8 seas against 5, and about twice as many. On new seeds that was gone, so it was mostly chance.
- **On the chimneys** there were more in 4 of 4 seas. Four are few, and nobody set a bar for it.
- **So it stays off**, as a trial. It harms nothing, and it is how real cells behave.
- **A slip.** The pilots were meant to run at 1 and 3 metres a day. A tile is 5.6 cm wide, not 56, which a test brought to light.
