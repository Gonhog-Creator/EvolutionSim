# Why one family takes over

After an hour, one family holds most animals in nearly every ocean. A family is everyone who descends from one founder through their mothers. Eight new oceans of an hour, seeds 3501 to 3508 with the rules a new ocean starts with, [rows](../../experiments/food/families.csv).

## Most of it is luck

Half of all animals leave no young, and an ocean holds about 80. In a group that small, lines die out by chance even when all are equally good. Models of real animals find the same: [lines of mothers can die out very fast by chance](https://doi.org/10.1007/bf02257369), and faster the more unequal the number of young (Avise, Neigel and Arnold 1984, abstract only).

**The test.** [family_luck.py](../../scripts/family_luck.py) keeps every birth and death as it was and shuffles which family each newborn belongs to, among 20 born one after another. No family can then be better than another. On invented populations it stays quiet when all are equal, and notices a family with 1.5 times the young in 19 of 20. An edge of 1.2 often goes unseen.

| Minute 60, mean of eight | Default rules | Temperature matters |
|---|---:|---:|
| Largest family | 86% | 80% |
| By luck alone | 60% | 62% |
| Oceans within the range of luck (95%) | 5 | 6 |
| Animals | 78 | 34 |

- **Expected beforehand, default rules only.** Within the range of luck in at least 6 of 8 oceans: **missed**, 5. Luck alone gives at least 60%: met, just.
- **So** luck explains most of it, and some families are better as well. Mothers with many young have daughters with slightly more (correlation 0.14).
- **Newcomers do not stop it.** Animals that grow from cells after the first ten minutes have a third to a half as many young as those born to animals.
- **Variety comes back inside the family.** Two members of the largest one differ in 22 of the first 32 genes after an hour, two animals of any family in 24. At minute 10 it was 18 and 26. These counts take any difference, however small.

## A fault found on the way

**Animals did better in water that is wrong for them.** The default rule charges less upkeep the further the water is from the temperature a body prefers, and nothing gets slower in return. Animals lived 17 °C from it on average and paid 17% of their upkeep. Those 20 to 24 °C off had 1.35 young, those within 4 °C had 0.22. Families came to prefer 31 to 38 °C in six oceans and 4 to 7 °C in two.

*Temperature matters* has no such discount. With it, on the same seeds:

- Animals live 3 °C from their preference and pay 89% of upkeep.
- Closeness no longer costs young: 1.13 within 4 °C, 0.99 at 4 to 8 °C.
- Half as many animals after an hour, 34 against 78, and 13 against 89 at minute 10. Three oceans end without rooted plants, against one.
- One family wins just as often. So the discount is a fault, but not the cause.

This was a look without expectations set beforehand. The rule was off when this was measured. [A more fertile sea](food-chain.md#as-fertile-as-a-coast) has since made it livable, and new oceans have it.

### Heat through rock does not make up for it

Magma used to warm nothing, because rock kept its heat. A change that lets rock conduct (`agent/heat-and-ground`, c7e7888, not merged when this was written) might have made the honest rule livable. Eight new oceans, seeds 3601 to 3608, [rows](../../experiments/food/warmth-heat.csv), expectations written down first:

| *Temperature matters* on, rock conducting | Result | Expected | Met |
|---|---|---|---|
| Animals in minutes 10 to 20, against rock that does not conduct | 24 against 20, more in 5 of 8 | More in 7 of 8 | **No** |
| Animals in minutes 30 to 60, against the default rule | 22 against 85 | At least 60% | **No** |
| Oceans with animals after an hour | 8 of 8 | 8 of 8 | Yes |

**Mind the setting.** Without `DISSOLVED=0` animals also live on food dissolved in the water, which a new ocean bars. On seeds 5401 to 5406 that gives 66 animals in minutes 11 to 20 instead of 30.

## What would help

- **More animals, and waters that are apart.** Luck needs longer in larger groups, and in closed waters each has its own winner. Neither is tested here.
- **Show branches.** All life on Earth is one family too. Once one has won, its branches are the story.

```sh
SEED=3501 MINUTES=60 cargo test --release --locked --lib life_trial::life_trial -- --exact --ignored --nocapture > run.txt
python scripts/family_luck.py run.txt
```

The rules are chosen with the variables of `testing::generated_ocean`: `FIRST_SEA JOINTED ENERGY CURRENTS TIDES MICROBES COLONIES ENGULF PLANKTON MINERALS ROOTS CLING`, all 1, `DISSOLVED=0`, and `WARMTH=1` for the second column.

## Later oceans: less of it is luck

29 December 2026, 32 oceans of the first sea with all present rules, 40 minutes each, the same shuffling. Seeds 4101 to 4108 with founders all the time, 4111 to 4118 without new ones after 20 minutes. [All rows](../../experiments/reef/jointed/first-forms-luck.csv). "Many forms" is the trial in [first forms](first-forms.md).

| Mean of 8 seas | Today, founders go on | Today, founders stop | Many forms, go on | Many forms, stop |
|---|---|---|---|---|
| Families left | 4.6 | 2.0 | 10.5 | 1.8 |
| By luck alone | 8.3 | 4.2 | 14.1 | 3.7 |
| Share of the largest family | 85% | 85% | 57% | 87% |
| By luck alone | 51% | 56% | 37% | 66% |
| Seas above the middle 95% of luck | 6 of 8 | 4 of 8 | 1 of 8 | 2 of 8 |

- **More than luck.** The largest family was above that range in 13 of 32 seas and below it in none. Luck alone would give about one.
- **Luck is still a large part.** Among equals the largest family would hold a third to two thirds as well. A sea with few animals left cannot show an edge, so 19 seas within the range do not mean that no family was better there.
- **"Better" could mean a place or genes.** Relatives are born near each other, and the shuffling cannot tell a good family from a good spot. [It is what they inherit](#genes-not-places).
- **No trait explains it so far.** In 24 seas where one family held 60% or more, its mean size, metabolism, preferred warmth, length and limbs were compared with those of its rivals. None leaned the same way in all four groups. Winners began early, on average between minute 2 and 9, but early families also had more time to grow, so this comparison says little.
- **Winners hunt little.** At most 11% of a winner's food was hunted.

## Genes, not places

29 December 2026. Relatives are born near each other, so a family could win through its place. In a control run (`FOSTER=1` in life trials) every newborn gets the genes and brain of a random living animal, with new mutations, but keeps its mother's family and place. Seeds 4101 to 4108, today's animals, founders go on, 40 minutes. [Rows](../../experiments/food/fostered.csv).

| Mean of 8 seas | Own genes | Fostered |
|---|---|---|
| Families left | 4.6 | 17.4 |
| By luck alone | 8.3 | 16.0 |
| Share of the largest family | 85% | 28% |
| By luck alone | 51% | 32% |
| Seas above the middle 95% of luck | 6 of 8 | 0 of 8 |
| Animals alive | 598 | 616 |

- **Written down before the run.** Less than half of the 34 points above luck left means genes, more means places. Nothing is left.
- **So families win by what they inherit.** Separate waters would not change that by themselves.
- **Winners take, they do not add.** Without inheritance there are as many animals.

### Body or brain

The same seeds with only one part from a random living animal, `FOSTER=body` or `FOSTER=brain`. Written down before the run: a part matters if swapping it alone brings the 34 points above luck below 17.

| Mean of 8 seas | Own genes | Other body | Other brain | Both |
|---|---|---|---|---|
| Families left | 4.6 | 10.6 | 10.0 | 17.4 |
| Share of the largest family | 85% | 49% | 60% | 28% |
| By luck alone | 51% | 38% | 42% | 32% |
| Points above luck | 34 | 10 | 18 | -4 |
| Seas above the middle 95% of luck | 6 | 1 | 2 | 0 |
| Animals alive | 598 | 838 | 603 | 616 |

- **First read as "the body matters", which was too early.** Fostered newborns have no second parent. A control with own genes and brain but no mates (`FOSTER=none`) gave 22 points, in between the bars set for it (25 and 17), so the question was open again.
- **Not simply the diet.** Shuffled only among mothers that can, or cannot, eat small life, luck gives the largest family 57%, against 56% without that split in the same simpler shuffle and 85% in truth. This was looked up afterwards.

**Settled on fresh seeds.** Seeds 4301 to 4316, 48 oceans, no mates in any of them. Written down before the run: a part matters if swapping it lowers the points above luck, paired by seed, with t of at least 2.13.

| Mean of 16 seas, no mates | Own genes and brain | Other body | Other brain |
|---|---|---|---|
| Families left | 6.6 | 12.5 | 10.0 |
| Share of the largest family | 79% | 49% | 67% |
| By luck alone | 44% | 36% | 45% |
| Points above luck | 35 | 13 | 23 |
| Lower than own by | | 22 (t 3.6) | 12 (t 2.2) |
| Animals alive, all seas | 1,244 | 1,335 | 1,271 |

- **Both matter.** The body clearly, the brain just.
- **No single gene explains it.** Of 44 body genes compared with the number of young inside each sea, none had a rank correlation above 0.06. The two strongest on old seeds were tested on these: a wide colour sense failed (+0.01, t 0.7), and low metabolism just missed (-0.04, t -2.0). The edge is many small things together, or a combination.

## One way of life

The same 32 oceans, from what they printed. Nothing new was run.

| Animals that can eat | Young per animal, by group of 8 seas | Living at minute 40, both groups with today's animals |
|---|---|---|
| Cells and plankton, with or without other food | 0.67 to 1.08 | 97 to 99% |
| Flesh, plants or both, but nothing small | 0.10 to 0.28 | 1 to 3% |

Animals born before minute 30.

- **Everyone sieves small life.** Cells and plankton were 90 to 93% of all food eaten, in all four groups. Flesh, hunted or found, was 7 to 8%, and plant buds 1% or less.
- **In the same place.** Animals spent 86 to 90% of their time in sunlit shallows and kelp forest, and 3% at vents. The winners of nearly every sea lived there too, on the same food.
- **So families are rivals for one living**, and one can push out all others.
- **Food for other ways of life lies unused.** Carcasses held 17 to 22% as much energy as animals ate in all. 16 to 20% of that was eaten and 76 to 80% rotted. It would not feed an ocean, but it could feed a second kind of animal.

**A likely common cause, not tested under present rules.** Animals hardly touch food that they would have to swim to: carcasses ([in sight for 41 to 65% of flesh, bitten for 0.3% at most](carcasses.md#why-almost-nobody-eats-them)) and [flakes](marine-snow.md). An earlier test with other rules (JOINT-5) found that a good stroke and good steering are worth little apart and 3.6 times the young together. Next: repeat it in the first sea.
