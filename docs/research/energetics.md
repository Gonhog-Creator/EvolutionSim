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
| Signalling | 0.5 on every tick, about 30 per second | 1% of upkeep at full strength | Bagøien and Kiørboe 2005 for "small". The 1% is an assumption |
| Striking | 8, or 5 on every tick when the brain drives it | 8.8 at size 1, one strike per attack time | Harper and Blake 1991 |
| Water beside rock | Rock absorbs nutrients and gases | Nothing crosses | Conservation |
| Microbe eating dissolved food | 1 energy per unit, while an animal gets 12 | 12 for both | Conservation |
| New microbe arriving in open water | 30 energy, the tile pays about 4 | What the tile paid | Conservation |

Stored energy means usable energy, like the number on a food label. Plants and dissolved food are priced after digestion, so only animal and microbial tissue pays the 90.6%.

**How much is a body worth?** An adult of size 1 holds 20 energy. Fish turn about 10% of what they absorb into new tissue, and invertebrates other than insects 21 to 27%. Upkeep over a full life in the game is 124, so 20 is 14% of the two together. A newborn holds 35% of its adult body, the size at which it is drawn. Body energy grows as size to the 0.75, like upkeep.

**What a strike costs.** A pike's lunge at prey costs 18.6 J/kg, or about 9.3 mJ for the 0.50 g reference animal. That is 32 seconds of its resting metabolism, which is 8.8 game energy. A muscle does about the same work per kilogram in one contraction at any size, so the price grows with mass. The old price of 8 was close. Charging it 60 times a second was the error.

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

## Still not physical

- **Upkeep of the young.** A newborn pays an adult's upkeep.
- **Automatic attacks.** Meat eaters strike any other species in reach, hungry or not.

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
- **Dynamic energy budgets.** [Ledder, a basic model](https://math.unl.edu/faculty/Ledder/DEB_LIB.pdf). Read: a search excerpt. Upkeep is paid first and growth gets the rest. A *Daphnia* experiment in the same search saw growth continue under starvation, so slowing rather than stopping growth is the cautious choice.
