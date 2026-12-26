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

Stored energy means usable energy, like the number on a food label. Plants and dissolved food are priced after digestion, so only animal and microbial tissue pays the 90.6%.

**How much is a body worth?** An adult of size 1 holds 20 energy. Fish turn about 10% of what they absorb into new tissue, and invertebrates other than insects 21 to 27%. Upkeep over a full life in the game is 124, so 20 is 14% of the two together. A newborn holds 35% of its adult body, the size at which it is drawn. Body energy grows as size to the 0.75, like upkeep.

## Still not physical

- **What a nutrient unit is.** Animals and microbes get 12 energy from one unit, and plants use the same unit as building material. Real water separates dissolved minerals from edible organic matter. This is the largest open question.
- **Arrivals.** A respawned microbe brings 30 energy from outside.
- **Spores** start with energy no parent paid.
- **Starving animals** do not burn their own body first. Real ones lose much of it.
- A corpse waiting to become meat is lost if the world is saved in those two seconds.
- Heat lost while digesting is not charged separately.

## Sources

- **Jochum et al. 2021.** For flux's sake. *Ecology and Evolution* 11, 12948. [PMC8495806](https://pmc.ncbi.nlm.nih.gov/articles/PMC8495806/), CC BY 4.0. Read: the passage on efficiency. Absorbed shares at 20 °C of 0.158 for detritus, 0.545 for plants and 0.906 for animals, quoted from Lang et al. 2017, which was not read.
- **McGarvey, Dowling and Cohen 2016.** Longer food chains in pelagic ecosystems. *American Naturalist*. [PDF](https://lab.rockefeller.edu/cohenje/assets/file/414McGarveyDowlingCohenPelagicTerrestrialFoodWebsAmNat2016.pdf). Read: the passage quoting Humphreys 1979, table 7. New tissue as a share of absorbed food: fish about 10%, invertebrate herbivores other than insects 20.8%, carnivores 27.2%, birds and mammals 1.3 to 3.1%.
- **FAO, food energy conversion factors.** [Chapter 3](https://www.fao.org/4/y5022e/y5022e04.htm). Read: in part. Usable energy of 17 kJ/g for protein and carbohydrate and 37 kJ/g for fat, after losses in digestion and urine.
- **Ecological efficiency.** [Wikipedia](https://en.wikipedia.org/wiki/Ecological_efficiency). About 10% passes between feeding levels, with a wide range. Not used to set a rule. A check for later.
