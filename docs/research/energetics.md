# Where an animal's energy goes

Written 25 December 2026. It sets the optional [real energy budget](../../src/budget.rs). The [ledger](../cycles.md) had shown that older worlds create energy when animals die and eat.

**Energy cannot be created, so a corpse may only hold what the animal was made of.** Real bodies are tissue built from food, and starving animals still leave one. The rule follows that.

## Rules

| Event | Older worlds | Real energy budget | Basis |
|---|---|---|---|
| Birth | The young get the mother's gift as reserve | Part of the gift becomes the newborn's body | Conservation |
| Growth | Free | Paid from reserve, plus 25% for building | Conservation. The 25% is the game's existing birth overhead |
| Death with reserve | Four times the reserve, at least 15 | Body plus reserve | Conservation |
| Death by starvation | Nothing | Body | Conservation |
| Rot | Nutrients added even when all energy became meat | Only from what is left uneaten | Conservation |
| Specialist diet | Keeps up to 140% of a bite | Eats up to 40% faster, keeps at most 100% | Conservation |
| Eating meat or microbes | 100% kept, and microbes counted three times | 90.6% kept, and the microbe loses three times as much | Lang et al. 2017 |
| Growth when hungry | Fixed speed, to the point of starving | Slows as the reserve empties | Dynamic energy budget theory |
| Air short of oxygen | Upkeep falls, to half in airless water | Power that oxygen cannot carry costs 15 times the food | [Breathing](#breathing) |
| Water of a wrong warmth | Upkeep falls, whether too cold or too warm | Upkeep follows the warmth. Muscles and mouth weaken. On in new oceans | [Temperature](#temperature) |
| Signalling | 0.5 on every tick, about 30 per second | 1% of upkeep at full strength | Bagøien and Kiørboe 2005 for "small". The 1% is an assumption |
| Striking | 8, or 5 on every tick when the brain drives it | Five millionths of the body, one strike per attack time | [Hunting by physics](hunting.md) |
| Water beside rock | Rock absorbs nutrients and gases | Nothing crosses | Conservation |
| Microbe eating dissolved food | 1 energy per unit, while an animal gets 12 | 12 for both | Conservation |
| New microbe arriving in open water | 30 energy, the tile pays about 4 | What the tile paid | Conservation |

Stored energy means usable energy, like the number on a food label. Plants and dissolved food are priced after digestion, so only animal and microbial tissue pays the 90.6%.

**How much is a body worth?** An adult of size 1 holds 20 energy. Fish turn about 10% of what they absorb into new tissue, and invertebrates other than insects 21 to 27%. Upkeep over a full life in the game is 124, so 20 is 14% of the two together. A newborn holds 35% of its adult body, the size at which it is drawn. Body energy grows as size to the 0.75, like upkeep.

**What a strike costs.** A pike's lunge costs 18.6 J/kg, which is 32 seconds of its resting metabolism. That was the price here until [hunting was rebuilt](hunting.md). It made every hunt a loss, because a body here holds only 73 seconds of upkeep.

## What this did to generated oceans

Six oceans of 30 minutes with jointed bodies and real energy, before and after the last four rows. Medians. [Rows](../../experiments/reef/ocean_life/results.csv).

| | Before | After | After, with currents and heritable microbes |
|---|---:|---:|---:|
| Animals at the end | 60 | 140 | 69 |
| Births | 174 | 413 | 140 |
| Founders from microbes | 1,004 | 580 | 472 |
| Life of an animal born in the ocean, seconds | 40 | 288 | 414 |
| Deepest generation | 6 | 16 | 9 |

An earlier note blamed scarcity for the starvation. Much of it was these faults. A signalling founder spent its whole reserve in under a second, then grew itself to death. Rock absorbed 58% of all nutrients. Real scarcity remains: animals find food in their tile about 40% of the time. The last column changes two rules at once. Heritable microbes took more nutrients than animals did there, which probably explains the smaller populations.

`life_trial` in `src/life_trial.rs` prints each animal's life and the ledger. SEED, MINUTES, JOINTED, ENERGY, CURRENTS and MICROBES select the run.

### Newcomers hide how few families last

About two thirds of the animals that ever live in these oceans are newcomers from microbes, not descendants. Each new microbe came with 30 free energy, exactly enough to become an animal at once. In 30 minutes that was about 27,000 energy from nowhere. Animals foraged 37,000 to 46,000 in the same time.

The last two table rows above fix this. Three oceans of 30 minutes, with newcomers always allowed or only in the first five minutes, seeds 7, 42 and 314. [Rows](../../experiments/reef/ocean_life/newcomers.csv).

| | Before | After |
|---|---:|---:|
| Energy from nowhere | 26,940 to 26,970 | 0 |
| Newcomers, always allowed | 582, 720, 552 | 377, 532, 437 |
| Animals at the end, always allowed | 141, 147, 158 | 141, 111, 160 |
| Families at the end, always allowed | 70, 81, 71 | 37, 64, 33 |
| Animals at the end, newcomers stopped | 40, 2, 49 | 30, 55, 65 |
| Families at the end, newcomers stopped | 2, 1, 2 | 3, 2, 4 |

Without newcomers an ocean holds 30 to 65 animals from two to four families. That is the real carrying capacity today, and three seeds are too few to say the fix raised it. Food is not short. Animals eat 10 to 32% of the dissolved food the water makes in these closed oceans, and microbes take 28 to 59%. Of the energy in carcasses, 89 to 99% rots uneaten.

`CLOSE=5` with `life_trial` stops newcomers after five minutes.

### Do animals reach the food that is there?

Animals could not sense microbes, and a mouth took over a minute to empty one. Three rules were added one after another. Twelve new oceans each, seeds 401 to 412, 30 minutes, newcomers stopped after five. The measure was fixed before the run: mean number of animals over minutes 16 to 30. [Script](../../experiments/reef/ocean_life/residents.py), [rows](../../experiments/reef/ocean_life/residents.csv).

| Rules, each added to the one above | Animals, median | Births, median | Energy from microbes, median | Oceans with more animals than the row above |
|---|---:|---:|---:|---|
| Before | 21 | 129 | 464 | |
| A mouth takes in microbes as fast as other solid food | 55 | 300 | 6,759 | 10 of 12, p 0.04 |
| Animals smell microbes together with dissolved food | 75 | 325 | 9,505 | 7 of 12, p 0.77 |
| Only one species has young together | 69 | 395 | 8,417 | 6 of 12, p 1.0 |

- **Only the first rule has evidence behind it, and it is modest.** With four comparisons, p 0.04 does not survive a correction for looking more than once. All three rules together against none: 8 of 12, p 0.39.
- **The other two are kept because real animals work that way**, not because they were shown to help. Neither showed clear harm. Fewer families were left with the species barrier in 8 of 10 oceans that differed (p 0.11), which is worth watching.
- **Oceans differ enormously.** With all rules, single oceans held from 8 to 197 animals. Some still nearly die out.
- **Not measured here:** what share of carcass energy still rots, and whether steering now evolves.

## Breathing

Older worlds called it oxygen stress, and yet halved upkeep in airless water. Sealed caverns were the cheapest place to live.

- **What oxygen can carry.** Four times the resting need of the 0.50 g reference fish in saturated water, and less in proportion to the oxygen. So rest is safe down to a quarter of saturation. Fish keep a routine rate down to 5.15 ± 2.21 kPa on average, and saturated water holds about 21.
- **What it cannot carry** is fermented. A glucose then yields 2 ATP, not about 30, so the same power takes 15 times the food.
- **Muscles** count with their mean over the last 10 seconds, which stands for oxygen stored in blood and muscle. The 10 seconds are an assumption.
- **Left out.** Lactate that is burnt later, oxygen used up by the animals themselves, and the gill gene, which nothing reads yet.

Six oceans of 12 minutes, seeds 1201 to 1206, with the old and the new rule. `AIR=old` in `life_trial`, [rows](../../experiments/breathing/oceans.csv). Both expectations were written down first.

| | Old | New | Expected | Met |
|---|---:|---:|---|---|
| Animal time in water above half saturation, s | 256,927 | 231,391 | Within 25% | Yes, 10% less |
| Share of time spent below half saturation | 30% | 23% | Lower in at least 5 of 6 oceans | **No, in 3 of 6** |

- Single oceans vary far more than this. In seed 1205 the well-aired time halved. Two runs of 12 minutes also differ by chance once anything in them differs.
- All the low-oxygen time is in the slime cavern, at 30% of saturation. Animals still live there. Fermenting took 3% of what all animals spent on living and swimming.
- **Why so mild:** upkeep there is already far below that of a well-placed animal, see [Temperature](#temperature).
- Hunted food was 2.1% against 2.7% of the diet, killed animals 173 against 348. Two oceans make up most of that, so it shows nothing yet about hunters and oxygen.
- The step took no measurable time.

## Temperature

**On in new oceans** since [the sea is fertile enough for it](food-chain.md#as-fertile-as-a-coast), except in the chambers. Untick *Temperature matters* to leave it out. `WARMTH=1` sets it in `life_trial`. It needs the real energy budget. The rows below were made when real energy switched it on by itself. `TEMPER=old` then is `WARMTH` left out today.

Every animal inherits a temperature it prefers. Older worlds charge less upkeep the further the water is from it, too cold or too warm alike. In four oceans of 8 minutes (seeds 1201, 1203, 1204, 1205) animals spent 88% of their time more than 5 °C away and paid 39% of full upkeep on average. Nothing else charged for a wrong temperature.

- **Upkeep** grows 2.4 times with 10 °C above the preferred temperature and falls as much below it, the median within fish species. A kind made for warm water pays 1.83 times more in its own water than one made for water 10 °C colder, the mean between species. The reference animal lives at 20 °C.
- **Muscles and mouth** are strongest at the preferred temperature. In colder water they weaken along 0.52 eV, the slope of freely chosen speed, and stop [15 °C below](#numb-in-the-cold). In warmer water along 1.15 eV, to 0.22 at 10 °C above, the mean of measured falls.
- **No limit is set** for deadly heat. In hot water upkeep outgrows what oxygen can carry, and the animal ferments its reserve away.
- **Assumed.** Mouth, gut, growth, healing and a muscle's pull all slow like speed does. The rhythm of the stroke does not depend on temperature yet.

Six oceans of 15 minutes, seeds 1301 to 1306. `TEMPER=old` in `life_trial`, [rows](../../experiments/breathing/temperature.csv). Both expectations were written down first.

| | Old | New | Expected | Met |
|---|---:|---:|---|---|
| Animals born there live closer to their preference | 16.2 °C off | 11.5 °C off | In at least 5 of 6 oceans | Yes, 5 |
| Oceans with animals born there alive at the end | 6 | 6 | At least 5 | Yes |
| Animals at the end, all six | 1,075 | 380 | Not set | |

- **The price is high.** A third as many animals, and swimming takes an eighth of the energy.
- **Why, in part.** Founders are still 13 °C away from their preference on average. They inherit it from cells, and no cell paid for a wrong one.

### Cells feel it too

A cell already carried the preference as one of the body genes it hands on. Now its upkeep, feeding, light and swimming follow the same law, so cells in the wrong water starve or divide late, and animals grow from the others. Real plankton species also broadly match their home waters. The slopes are those of animals, an assumption. Swallowing does not slow yet.

Six oceans of 15 minutes, seeds 1401 to 1406. `CELLS=old` in `life_trial` keeps cells as they were, [rows](../../experiments/breathing/cell-temperature.csv). Both expectations were written down first.

| | Only animals feel it | Cells too | Expected | Met |
|---|---:|---:|---|---|
| Founders' distance from their preference | 11.7 °C | 5.8 °C | Closer in at least 5 of 6 oceans | Yes, all 6 |
| Animals at the end, all six | 362 | 469 | More in at least 5 of 6 oceans | **No, in 4 of 6** |
| Animals born there, distance | 10.6 °C | 6.2 °C | Not set | |

- Numbers were still rising at 15 minutes with the new rule and level without it, so longer runs may differ more.
- Still fewer than the 1,075 of the old discount, on other seeds. That world let animals live on 39% of upkeep.
- **Not shown:** that families adapt within an ocean. Sorting of arriving cells explains this result alone.
- The whole tick took 863 against 903 µs, with more animals and fewer cells.

### Forty minutes

Four oceans, seeds 1501 to 1504, with `AIR`, `TEMPER` and `CELLS` all old or all new. A look, with no bar set beforehand. [Counts](../../experiments/breathing/long.csv), [families](../../experiments/breathing/long-families.csv).

| At 40 minutes, all four | Old rules | New rules |
|---|---:|---:|
| Animals | 1,406 | 462 |
| Living families of 3 or more generations | 28 | 11 |
| Share of animals in the largest family, by ocean | 32, 51, 43, 30% | 78, 99, 93, 29% |
| Kelp | 91 | 95 |
| Tubeworms | 109 | 141 |

- **A few families win.** Life goes on for 15 to 30 generations, but with little variety. Kelp gains nothing from fewer grazers.
- **No adaptation within families.** Animals live 5.4 °C from their preference in the second generation and 8.0 °C from the fifth on.
- **Where the energy goes.** An animal pays 0.27 upkeep a second, not 0.07, and eats 0.52, not 0.29. The whole ocean yields a third less food to them. So most of the loss is the end of the discount: the old numbers rested on animals that paid a quarter of their upkeep.
- **Still open:** why one family wins, and why families drift away from their preference.

### Grazing had been left out

- **The fault.** Food dissolved in the water is most of what animals eat, and they took it up at full speed in any temperature. Those living 6 to 9 °C from their preference had 1.03 young, those within 3 °C had 0.81. Almost none lived too warm. Families evolved to prefer water warmer than their own, since that lowers upkeep.
- **Changed.** Grazing, growth and healing now slow like the muscles. Digestion in real fish slows more steeply still, 2.9 to 6.6 times with 10 °C, so this is the mild end.

Four oceans of 40 minutes, seeds 1601 to 1604, [rows](../../experiments/breathing/grazing.csv). Both expectations were written down first.

| | Result | Expected | Met |
|---|---|---|---|
| Animals from the fifth generation on live closer to their preference than the first two born | In 2 of 4 oceans | At least 3 | **No** |
| Young of animals within 3 °C, against those 6 to 9 °C away | 0.75 against 0.82 | More | **No** |
| Animals at the end, old and new rule | 848 and 352 | Not set | |
| Largest family's share of the animals, new rule | 28, 33, 60, 28% | Not set | |

- **Why it still pays.** Of the time that animals try to graze, the water is already empty 47 to 57%. A slow eater then gets nearly as much as a fast one, and low upkeep helps always. A body made for warm water lives thriftily in cold water.
- **What was missing.** Real animals chilled far below their range stop moving and die.

### Numb in the cold

Strength now fades to nothing 15 °C below the preferred temperature. Minnows used to days that reach 30 °C lose control at 14.8 °C, and tuna larvae fail after fewer degrees, so this is the generous end. The curve on the way down is assumed. Nothing kills a numb animal except hunger.

Four more oceans of 40 minutes, seeds 1701 to 1704, with the same two expectations, [rows](../../experiments/breathing/numb.csv). It was settled beforehand that this would be the last change to the rule.

| | Result | Expected | Met |
|---|---|---|---|
| Animals from the fifth generation on live closer to their preference than the first two born | In 0 of 4 oceans, 3.0 to 4.6 °C against 3.0 to 4.5 | At least 3 | **No** |
| Young of animals within 3 °C, against those 6 to 9 °C away | 0.87 against 0.83 | More | Yes, narrowly |
| Animals at the end, old and new rule | 1,287 and 348 | Not set | |
| Kelp | 96 and 68 | Not set | |

- **What it does.** Animals keep near the water they are made for, on average 2.3 °C on the cold side. 29% of their time is more than 5 °C off. The drift toward warm bodies is gone. There is no sign of families moving closer with time, but they start close.
- **What it costs.** A quarter of the animals of the old discount. Kelp loses rather than gains.
- **Not from this rule:** one family holds about 80% of the animals in 3 of 4 oceans under either rule.

## Still not physical


- **Upkeep of the young.** A newborn pays an adult's upkeep.

- **What a nutrient unit is.** Animals and microbes get 12 energy from one unit, and plants use the same unit as building material. Real water separates dissolved minerals from edible organic matter. This is the largest open question.
- **Arrivals.** A new microbe is paid for, but the animal it can turn into still has a random genome. It stands for history the game does not record.
- **Spores** start with energy no parent paid.
- **Starving animals** do not burn their own body first. Real ones lose much of it.
- A corpse waiting to become meat is lost if the world is saved in those two seconds.
- Heat lost while digesting is not charged separately.

## Sources

- **Jochum et al. 2021.** For flux's sake. *Ecology and Evolution* 11, 12948. [PMC8495806](https://pmc.ncbi.nlm.nih.gov/articles/PMC8495806/), CC BY 4.0. Read: the passage on efficiency. Absorbed shares at 20 °C of 0.158 for detritus, 0.545 for plants and 0.906 for animals, quoted from Lang et al. 2017, which was not read.
- **McGarvey, Dowling and Cohen 2016.** Longer food chains in pelagic ecosystems. *American Naturalist*. [PDF](https://lab.rockefeller.edu/cohenje/assets/file/414McGarveyDowlingCohenPelagicTerrestrialFoodWebsAmNat2016.pdf). Read: the passage quoting Humphreys 1979, table 7. New tissue as a share of absorbed food: fish about 10%, invertebrate herbivores other than insects 20.8%, carnivores 27.2%, birds and mammals 1.3 to 3.1%.
- **FAO, food energy conversion factors.** [Chapter 3](https://www.fao.org/4/y5022e/y5022e04.htm). Read: in part. Usable energy of 17 kJ/g for protein and carbohydrate and 37 kJ/g for fat, after losses in digestion and urine.
- **Ecological efficiency.** [Wikipedia](https://en.wikipedia.org/wiki/Ecological_efficiency). About 10% passes between feeding levels, with a wide range. Not used to set a rule. A check for later.
- **Harper and Blake 1991.** Energetics of piscivorous predator–prey interactions. [UBC library](https://open.library.ubc.ca/collections/831/items/1.0100459). Read: the abstract only. Pike fast starts cost 26.5 J/kg for escapes and 18.6 J/kg for lunges.
- **Bagøien and Kiørboe 2005.** Blind dating: mate finding in planktonic copepods I. *Marine Ecology Progress Series* 300. [PDF](https://imr.brage.unit.no/imr-xmlui/bitstream/handle/11250/108713/Blind%20dating%E2%80%94mate%20finding%20in%20planktonic%20copepods.%20I.%20Tracking%20the%20pheromone%20trail%20of%20Centropages%20typicus.pdf?sequence=1). Read: the abstract as quoted by a search. The download failed. Pheromone costs "only a small fraction of the females' ingestion and metabolic rate".
- **Rogers et al. 2016.** Critical oxygen levels in fishes. *Conservation Physiology* 4, cow012. [PMC4849809](https://pmc.ncbi.nlm.nih.gov/articles/PMC4849809). Read: the mean of 5.15 ± 2.21 kPa over 151 species, and that uptake falls in proportion below it. Larger bodies and other animals differ widely.
- **Clarke and Johnston 1999.** Scaling of metabolic rate with body mass and temperature in teleost fish. *Journal of Animal Ecology* 68, 893. [Abstract](https://nora.nerc.ac.uk/id/eprint/503085). Read: search excerpts. Q10 of 1.83 between 69 species over 0 to 30 °C, median 2.40 within species.
- **Plankton at home.** A [review](https://pmc.ncbi.nlm.nih.gov/articles/PMC8571312) says that the thermal physiology of phytoplankton species broadly matches the mean temperature of their climate zone. Read: a search excerpt, which cites Thomas et al. 2012.
- **Cold limits.** A cyprinid kept in cycling water lost control at 14.8 °C when used to the daily maximum of 30 °C, and at 12.4 °C when used to 20 °C. Bluefin tuna larvae have limits of 17.9 and 31.7 °C. Read: search excerpts only, from studies found with "critical thermal minimum".
- **Digestion in the cold.** Stomach emptying changes 6.55 times with 10 °C in [pointhead flounder](https://www.maxapress.com/data/article/jai/preview/pdf/10.1155-2024-1803613.pdf) and 3.65 times in juvenile Pacific halibut. Read: search excerpts.
- **Dell, Pawar and Savage 2011.** Systematic variation in the temperature dependence of physiological and ecological traits. *PNAS*. [PMC3127911](https://pmc.ncbi.nlm.nih.gov/articles/PMC3127911). Read: the results. Freely chosen speed rises along 0.52 ± 0.09 eV. Falls have a mean of 1.15 ± 0.39 eV and a median of 0.65 eV.
- **Sperling et al. 2013.** Oxygen, ecology, and the Cambrian radiation of animals. *PNAS*. [PMC3746845](https://pmc.ncbi.nlm.nih.gov/articles/PMC3746845). Read: in part. Hunting worms are missing only below 0.34 mL/L. A comparison for later, not used to set a rule.
- **Dynamic energy budgets.** [Ledder, a basic model](https://math.unl.edu/faculty/Ledder/DEB_LIB.pdf). Read: a search excerpt. Upkeep is paid first and growth gets the rest. A *Daphnia* experiment in the same search saw growth continue under starvation, so slowing rather than stopping growth is the cautious choice.
