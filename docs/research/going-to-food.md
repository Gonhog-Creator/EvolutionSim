# What would going to food earn?

Written before any run, 29 December 2026. All animals sieve small life in the sunlit top ([one way of life](families.md#one-way-of-life)). Either going to food pays little, or brains do not do it. JOINT-5 asked this under older rules, before the first sea and before strokes blocked by walls stopped pushing animals along.

## Most animals cannot notice a carcass

Read in the code and counted from the 32 oceans of 29 December. A carcass has no smell where food has to be alive, so only eyes find it. First animals are blind. At minute 40, 266 of 598 animals had eyes (seeds 4101 to 4108), and 254 of 694 (4111 to 4118).

## Test

`steer_trial` with `TARGET`, first sea, all present rules, today's founders all the time, 40 minutes, seeds 4201 to 4208. In each ocean half of the families, drawn by lot, steer. The others keep their brains. All keep their own strokes, mouths and genes, and pay for swimming as usual.

| Arm | Steers by |
|---|---|
| `smell` | The two noses, toward cells and plankton |
| `flesh` | Eyes, toward meat, dead or alive. Only animals that can eat it |
| `oracle` | Knowing every carcass within 200 units, about 56 cm. No sense tells an animal that. The upper limit |

- **Measure.** Young per animal, founders included, of animals that appeared before minute 30. Steering families over the others in the same ocean.
- **Going to food pays if** the ratio is at least 1.3 in at least 6 of 8 seas. Asked for each arm by itself.
- **Also reported.** The same for flesh eaters alone, and how often present brains turn toward the stronger smell. Chance is 50%.

**The repeat, written before it ended.** `smell` passed on seeds 4201 to 4208, just. It is repeated on 4211 to 4218 with the same bar, 1.3 in 6 of 8, by itself and not pooled with the first eight.

## Results

[Rows](../../experiments/reef/jointed/going-to-food.csv). Luck: the steering half of the families drawn again 1,000 times from the same oceans.

| Arm | Seas at 1.3 or more | Bar | As many by luck |
|---|---|---|---:|
| `smell` | 6 of 8 | Met | 2.6% |
| `smell`, repeated | 5 of 8 | **Missed** | 6.3% |
| `flesh` | 2 of 8 | Missed | 71% |
| `oracle` | 1 of 8 | Missed | 97% |

- **Following the nose is not proven to pay.** Perhaps it gives a small gain. It did not pass twice.
- **Carcasses do not pay today**, even for animals that know where they are. Among flesh eaters the oracle passed in 0 of 8. The rows do not say whether its animals failed to reach them, failed to bite, or gained too little.
- **A weak bar.** One family often takes a whole ocean, so a single ocean passes by luck in 28 to 38% of draws. A new test should compare food per second of living animals.

## Do present brains turn toward food?

Eight oceans without steering, seeds 4101 to 4108, 40 minutes. A clear tick has a smell to one side and a pull of the brain to one side. This counts the command, not the turn of the body.

| Animals | Median share of clear ticks toward the smell | Above 80% |
|---|---:|---:|
| First animals | 50% | 19% |
| Generations 1 to 4 | 49% | 16% |
| Generation 5 and later | 57% | 25% |

By ocean 46 to 67%, median 53%. Chance is 50%. Animals that turned toward the smell in more than 80% of ticks left 1.06 young, those below 20% left 0.93. Members of a family are not independent, so that is a hint only.

## A fault found on the way

`steer_trial` counted carcasses as living, because it did not ask for `Creature`. Its numbers of living animals, seconds lived, food per second and turns were wrong in the 24 first runs and the repeat, and are not given here. Young per animal does not use them. Mended: the living at minute 6 and minute 40 now equal those of `life_trial` on seeds 4101 to 4104.
