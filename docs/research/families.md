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
