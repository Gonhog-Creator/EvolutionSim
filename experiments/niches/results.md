# A large meal can still cost more than it pays

**Volcano Bay 61002 · Desktop study · 1 January 2027**  
[Open the field guide from a checkout](README.md) · [Decision rules](protocol.md) · [Agent brief](../../docs/roadmap/niches.md) · [Roadmap](../../roadmap.md#resume-desktop-development)

**The game can produce inherited animals with very different ways of earning and spending energy. This bay has yet to demonstrate stable specialization.** Lorilen led on both foods at the primary dose. Only one snapshot at a higher dose split the advantage. A single metabolic setting showed a strong trade-off in rich water. In all twelve extended mixed tanks at least one family disappeared by 39 min 21.1 s.

## The apparent specialist

The original [two-hour desktop run](../forage/results.md) stopped new animal origins at minute 20. At minute 60 Lorilen held 23 of 39 places. At minute 70 Belene held 68 of 94. At minute 120 Lorilen held 58 of 60. The labels follow the parent paying for each birth. Of 3,242 recorded lives, 136 had a second parent and none of those crossed paying roots. Establishing reproductive isolation would require a separate test.

In the 70 minutes after minute 50, the [same observations](data/rates.csv) give two different answers to “Who was better at catching cells?”

| Field measure | Lorilen · 19 | Belene · 629 |
|---|---:|---:|
| Cell share of all absorbed energy | **53.79%** | 38.32% |
| Cell energy per animal-second | 0.363 | **0.442** |
| Plankton energy per animal-second | 0.261 | **0.671** |
| Time attempting to feed | 86.31% | 94.92% |
| Paid births per 1,000 animal-seconds | 8.04 | 7.75 |

Lorilen relied more heavily on cells in 61 of 70 minute windows, yet took in more cell energy per animal-second in just 32. Belene took in more plankton per animal-second in 66. Diet shares alone hide the cost of making a living.

## Give each mouth the same opportunity

The replay matched the archived trace at all 120 minute boundaries. Its **3,242 individual records and 497 family-minute records** matched the original log exactly. We took all 378 distinct animals alive at the six specified censuses and tested 58 conditions per animal. Each four-second trial started with a fresh environment. Eight starting poses kept the mouth at the same offsets on both forms of food. Per-animal results were averaged within families and then over the six censuses with equal weight.

![At the standard dose Lorilen leads for cells and plankton at all six censuses. At a higher dose only minute 100 shows opposite winners.](comparison.svg)

The [primary screen](data/gaps.csv) required opposing profitable winners at four of six censuses. The count was **0/6** at 1.5 energy per tile, **0/6** at 0.375 and **1/6** at 6. The held-open diagnostic at 1.5 also gave zero. Using absolute net energy instead of the fraction of nominal reserves gave the same decisions. None of the 21,924 trials exhausted its initial half reserve or hit the storage ceiling. All empty plates yielded zero food credit.

| 1.5 energy per tile · 4 s | Food kept | Muscles | Upkeep and signals | Net energy | Animals with mean gain |
|---|---:|---:|---:|---:|---:|
| Lorilen · cells | 2.473 | 0.884 | 1.513 | **+0.076** | 116/220 |
| Belene · cells | 3.361 | 1.579 | 3.667 | **−1.885** | 9/158 |
| Lorilen · plankton | 1.942 | 0.887 | 1.513 | **−0.458** | 43/220 |
| Belene · plankton | 3.260 | 1.573 | 3.667 | **−1.980** | 4/158 |

Components round independently. Counts pool donors, while the energy columns give each census equal weight. Inspect [all scores](data/meals.csv) or [individuals](data/individuals.csv).

**The pooled result at 6 is particularly easy to misread.** On cells the equal-census mean change was +5.19% of capacity for Lorilen and +3.89% for Belene. On plankton it was +0.68% and +1.46% respectively. Those averages look like two specialists. At minutes 50, 60 and 70 Belene won on both. At 80 and 90 Lorilen won on both. Only minute 100 split the result, with Lorilen ahead by 2.76 percentage points on cells and Belene ahead by 1.30 on plankton. A player should be able to open this history from the summary.

## What was inherited?

Across the 378 [decoded donors](data/traits.csv), 343 had three mechanical links and 375 used a fixed-layout controller. Three Belene animals at minute 70 used the evolving-topology controller. Fixed networks can have inherited and mutated weights. Counts of links and neurons give no measure of behavioral advantage.

| Pooled trait | Lorilen | Belene |
|---|---:|---:|
| Mean straight length, world units | 25.36 | 34.37 |
| Mean cell reach, world units | 10.03 | 8.03 |
| Mean encoded metabolism | 1.697 | 4.287 |
| Mean thermal preference, °C | 20.81 | 18.31 |
| Mean fraction invested per birth | 22.9% | 33.3% |
| Median required reserve at a birth, including overhead | 36.44 | 55.84 |

The last row uses the median of individual costs. The birth test can still reject a sufficiently funded parent for crowding. Differences in size, control, body and temperature response travel together in these families. The [mechanics](../../docs/roadmap/niches.md#why-a-higher-bill-might-help) explain why metabolism deserves a separate test.

### Change one setting, keep the same animal

We changed one byte in copies of each donor to test rates 1.70 and 4.29, close to the observed group means. Each copy kept the same body apart from that setting, inherited controller, reserve fraction and starting poses. The stored parameter increases the gut ceiling for straining plankton and raises the recurring energy bill. The desktop rule for biting a discrete cell has no corresponding multiplier.

| Initial energy per tile | Effect of higher metabolism on net energy from cells | Effect on net energy from plankton | Lower wins on cells and higher wins on plankton | Both winning settings also profitable |
|---|---:|---:|---:|---:|
| 0.375 | −1.675 | −1.654 | 0/378 | 0/378 |
| 1.5 | −1.676 | −1.048 | 23/378 | 6/378 |
| 6 | −1.683 | **+2.044** | **342/378** | **321/378** |

Across [36,288 additional four-second trials](data/intervention.csv) the higher setting lost on cells for every donor at every dose. On rich plankton it added 3.706 absorbed energy on average while upkeep rose by 1.678. Movement and signaling account for the small remainder. At the primary dose extra uptake was only 0.615, too little to cover the bill on average. These are paired differences in game energy, one vote per animal after averaging starts. No intervention exhausted the animal.

**There is a real trade-off in the equations.** It is accessible to both families. This controlled change asks whether the same animal could benefit. It does not explain the origin of the family difference, prove independent discovery or show that conditions remain profitable under competition.

## Put two against ten, then swap them

Take the minute-70 donor pool and start twelve adults at 20% reserves. No animal arrives later. Six paired draws give twelve tanks per condition. Every 15 seconds remove leftovers and supply a known quantity. Each rare group must gain both count and share and its locally born descendants must breed, with the other group still living. The same draw has to pass with **either** group rare. A lead requires four of six such pairs. See [every decision](data/pairs.csv).

**All 72 original tanks went extinct with no births.** At 1.5 energy per tile stocking geometry alone could not sustain these animals. They continued trying to feed. There was no successful replacement to compare. We kept these failures and tested richer supplies separately. The next rows all deliver **43,200 units per tank over eight minutes**. The first six replace 6 units per tile every 15 seconds. The last replaces 1.5 every 3.75 seconds.

| Supplied food | Mean amount removed per tank | Births across 12 tanks | Births paid by locally born animals | Both groups left | Neither left | Reciprocal pairs |
|---|---:|---:|---:|---:|---:|---:|
| Both in each tile | 23,765 | 2,091 | 1,945 | **6/12** | 0/12 | **1/6** |
| Cells | 6,211 | 723 | 633 | 1/12 | 4/12 | 0/6 |
| Plankton | 8,402 | 464 | 345 | 4/12 | 0/12 | 0/6 |
| Opposite sides | 3,838 | 315 | 215 | 1/12 | 1/12 | 0/6 |
| Stripes | 6,139 | 553 | 445 | 0/12 | 0/12 | 0/6 |
| Alternating in time | 7,554 | 702 | 585 | 2/12 | 2/12 | 0/6 |
| Both, frequent small refills | 1,189 | 8 | 0 | 0/12 | 9/12 | 0/6 |

**Supply and accessible food are different.** The rich mixed tanks removed 55.0% of deliveries. With frequent small refills they removed just 2.75%. Replacing food also discards what remains. New offspring change the number of mouths available to consume later refills. The difference measures the full response of the tank, including that feedback. It cannot tell how much was caused by handling, crowding, where animals swam or the concentration threshold for a single mouth.

The paired exception is **61103**. Lorilen went from 2 to 9 against 32 Belene. In the reverse start Belene rose from 2 to 7 against 25 Lorilen. In the other five draws at least one direction failed. There was no population-cap contact in any eight-minute trial. The peak was 76 against a limit of 500. No recorded second parent crossed the two groups in these contests. This does not identify a mating barrier.

## Would the comeback last overnight?

We extended **all twelve** rich mixed starts to the first loss of a paying family or eight simulated hours. Every field of the first eight one-minute censuses matched its earlier run. None reached the eight-hour horizon with both groups present.

| Time to first loss | Result |
|---|---|
| Earliest | 48.22 s, draw 2 with Belene rare |
| Median across 12 | **9 min 44.2 s** |
| Draw 3 with Lorilen rare | Lorilen disappeared at 27 min 22.9 s |
| Draw 3 with Belene rare | Belene disappeared at 37 min 23.3 s |
| Longest together | **39 min 21.1 s**, draw 6 with Belene rare |

Lorilen disappeared first in nine runs, Belene in three. At the stopping census each tank still had animals. A dashboard that counted only population would have missed all twelve losses. Peak population reached 107 in the follow-up. The [first-loss table](data/duration.csv) stores the exact ticks, and [later censuses](data/follow.csv) stop at the next whole minute, with at least eight minutes recorded in each tank. These are extensions of the same draws. No eight-hour trajectory or later fate of the surviving family is inferred.

**Next experiment.** Distinguish whether feeding stops because local stock is stripped, the current mouth cannot process what surrounds it or a competitor gets there first. Measure each resident alone, introduce a rare group after resident turnover, include a labeled same-family control and track paid descendants. See [the implementation order and decision criteria](../../docs/roadmap/niches.md#next-ecology-experiment).

## How far the evidence reaches

The generated bay is the desktop simulation. The controlled comparisons use desktop systems inside smaller, unlit, oxygenated test tanks. Cells are stationary, supply is imposed, there are no attacks and dead bodies leave the tank. The field and tank samples share ancestors. Six draws quantify sensitivity to sampling and starts in **one** chosen history. They do not estimate how often evolution independently discovers either strategy. The held-out 62001–62016 worlds remain unused.

The test-only additions change no shipping rule or draw path. On the hosted Ubuntu worker the single 432,000-step replay took **1,322 s** including setup. After marking, its observed speed was **336.68 ticks/s**, or 5.61× model time. The previous study shared workers among three simultaneous jobs. These timings measure one headless workload. Establish a speedup or a rendering budget separately on the target PC. The replay's largest accounting residual was 1.14 × 10⁻¹¹. The [protocol and reproduction instructions](README.md) describe the explicit boundary flows.

### Verification record

- [Matched meals and primary contests](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53098022426) · [spatial and temporal arrangements](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53099524304) · [refill controls](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53100112016) · [follow-up](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53100865906) · [paired cost](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53099770721) · [filmed trials](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53098592257). Each run records its source revision. [File fingerprints](checksums.sha256) cover the raw CSV artifacts. The chart and guide rebuild from the checked-in data.
- Every in-step pool was checked. Maximum absolute residual was 1.42 × 10⁻¹⁴ in the primary meals and 2.28 × 10⁻¹³ or less in the contests and follow-up. All replacements reconcile against removed and exported food. Each filmed clip matches its scored endpoint and depletion.
- [Short desktop soaks and separate CLI](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53099097067) passed. The [first byte comparison](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53098403773) flagged the standalone model’s floating-point balance error in 13 of 15 rows. Every other endpoint field matched. The largest residual difference was about 10⁻¹⁴. The repeat compares every other field exactly and checks the model’s existing 10⁻⁸ bound. No baseline changed.
- [Offline guide tests](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53101473591) covered the recorded clips, controls and layout at 320, 390, 768 and 1360 pixels. The [hover regression check](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53156663158) caught the original low-contrast button. [Final browser checks](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53156836944) also tested keyboard focus and compared both labels and values for minutes 60 and 70. All 41 Python tests passed. The manual workflow combines the separately exercised research stages for future runs.
- The GitHub checks cover ordinary tests, formatting, lint and the opt-in trials listed here. Other unrelated ignored measurement jobs, live desktop graphics, sleep or minimize behavior, eight wall hours of runtime and checkpoint recovery remain unverified by this study.
