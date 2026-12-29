# First animals with many forms

A trial rule (`FORMS=1` in life trials): the first animals of an ocean do not all start with three links. Written before any ocean ran with it.

**The owner's worry, 29 December 2026.** Everything starts as a fish with three segments. Shapes must not be written by hand either, see [body plans](body-plans.md).

## Rule

- **Drift.** The body genes of each first cell pass through 300 generations of the game's own mutation, without selection. Links are copied and lost, and genes wander. No shape is written down.
- **Where.** In the first cells and new arrivals, not in each animal, so that animals from sister cells stay alike and ancestry holds.
- **Dice of its own**, seeded from the cell. Oceans without the rule draw the same numbers as before.
- **This is chance, not evolution.** It says what mutation can make. What counts is which forms are left after selection.

## How many generations

2,000 bodies each, `genome::tests::drift_survey`. Shares of bodies by number of links, then the mean number, the shares with limbs and with fins, and the share of genes stuck at an end of their range.

| Generations | 1 | 2 | 3 | 4 to 6 | 7 to 12 | 13 to 23 | 24 | Mean | Limbs | Fins | Stuck |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 0 | 0 | 1.00 | 0 | 0 | 0 | 0 | 3.0 | 0 | 0.94 | 0 |
| 30 | 0.12 | 0.21 | 0.35 | 0.33 | 0.00 | 0 | 0 | 3.0 | 0.36 | 0.82 | 0.01 |
| 100 | 0.20 | 0.18 | 0.19 | 0.37 | 0.07 | 0.00 | 0 | 3.4 | 0.54 | 0.75 | 0.02 |
| **300** | 0.15 | 0.14 | 0.15 | 0.32 | 0.23 | 0.01 | 0 | 4.5 | 0.63 | 0.73 | 0.05 |
| 1000 | 0.10 | 0.10 | 0.08 | 0.25 | 0.33 | 0.13 | 0.00 | 7.0 | 0.78 | 0.81 | 0.05 |

300 is a choice. It spreads bodies widely before the technical limit of 24 links matters.

## Test, written down before any run

Large sea, seeds 4101 to 4108, 40 minutes, founders go on, today's founders against these.

- **Form.** Number of links (1, 2, 3, 4 to 6, 7 or more), with or without limbs. Ten in all.
- **Passes if** at 40 minutes at least 3 forms hold 10% or more of the animals each, in at least 5 of 8 seas, and there are not fewer animals than today by more than a fifth.
- **Also reported.** The same for animals born in the ocean alone, since founders that keep coming could hold variety up by themselves. Young per founder by form. A second run without new founders after 20 minutes.

## Result, founders go on

Seeds 4101 to 4108, code as in b39a7d7, 40 minutes. [All rows](../../experiments/reef/jointed/first-forms.csv).

| | Today's founders | Many forms |
|---|---|---|
| Seas with at least 3 forms of 10% or more, bar 5 of 8 | 1 | **4, missed** |
| The same among animals born in the ocean | 1 | 3 |
| Animals alive, bar at least 80% of today's | 598 | 524, 88%, met |
| Living animals with limbs | 12% | 60% |
| Living animals with 7 links or more | 0% | 31% |
| Time per tick, mean of 8 | 1.66 ms | 2.01 ms |

- **The bar was missed by one sea.** Within an ocean one or two families still take over, whatever they look like.
- **Between oceans the forms differ**, which was not a goal written down. The commonest form was 3 or 4 to 6 links in every sea today, with limbs in one. With many forms it was 3 links, 4 to 6 (twice), 2 with limbs, 4 to 6 with limbs, and 7 or more with limbs (three times).
- **No form is hopeless.** Young per founder lay between 0.29 (7 links or more, no limbs) and 0.76 (one link with limbs), and three links without limbs left 0.42. Founders of one family are not independent, so these are rough.
- **Slower by a fifth**, with fewer animals. Longer bodies and limbs cost more to move.

## Result, no founders after 20 minutes

Fresh seeds 4111 to 4118, 40 minutes, in the same file.

| | Today's founders | Many forms |
|---|---|---|
| Animals alive | 694 | **457**, 66% |
| Emptiest sea | 40 | 4 |
| Seas with at least 3 forms of 10% or more | 5 | 1 |

- **Worse without new founders.** Fewer animals, and less variety within a sea than today's founders end up with. In 5 of 8 seas a single family was left, against 3 of 8 today.
- **So it is an option and not the default.** In the game founders do keep coming, which is the first test above. To make it the default, several families have to last side by side, whatever they look like.
