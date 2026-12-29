# Carcasses

Rules for dead animals in worlds with jointed bodies. Code in `src/carcass.rs`. Ordinary worlds still turn a corpse into a piece of meat after two seconds.

## What happens to a body

1. **It stays itself.** The links keep their shape and pose. The energy left in the body is shared between them by volume.
2. **It sinks.** The same water drag as in life, without muscles. Fresh flesh is taken as 3% heavier than sea water. As it rots it gets lighter and sinks more slowly.
3. **It is eaten limb by limb.** A mouth takes flesh from the nearest link that still has some. An eaten link thins to a thread.
4. **It rots into the water.** Each link loses a fixed share of its flesh per second, into the water around that link. At 5% left the body falls apart.

## Numbers

| Rule | Value | Basis |
|---|---|---|
| Temperature | 2.4 times faster per 10 °C | Published estimate for lake copepods and cladocerans |
| Mean time flesh lasts at 20 °C | 60 s | Game time. Meat used to stay whole for 60 s and then vanish, so this offers the same food for as long |
| Extra weight of flesh | 3% | Assumption, typical of animals without a swim bladder |
| Nutrients returned | 0.01 per unit of energy | Unchanged from the older rule. The rest counts as burned by decomposers |

A 4 cm animal falls a few body lengths per second when fresh.

## Why almost nobody eats them

Three oceans of 10 minutes, seeds 7, 42 and 314, sampled every second after the first minute. Share of all flesh, weighted by the energy in it. Repeat with `carcass::tests::scavenger_trial`, `JOINTED=1 ENERGY=1`.

| Flesh that is | Share |
|---|---:|
| Lying still | 82 to 84% |
| In sight range of an animal that can digest meat | 41 to 65% |
| At such an animal's mouth | 0.6 to 1.1% |
| And that animal bites | 0.1 to 0.3% |

Food, sight and appetite are not what is missing. The animals do not swim to what they see. That is behavior, and it has to evolve. No rule here steers them.

## Effect on the ocean

The same comparison as [the food web trial](energetics.md#do-animals-reach-the-food-that-is-there): seeds 401 to 412, 30 minutes, newcomers stopped after five, measure fixed before the run. [Rows](../../experiments/reef/ocean_life/carcasses.csv).

| Median of 12 oceans | Piece of meat | Lasting body | Oceans with more |
|---|---:|---:|---|
| Animals, minutes 16 to 30 | 69 | 81 | 8 of 12, p 0.39 |
| Births | 395 | 370 | 9 of 12, p 0.15 |
| Energy eaten from the dead | 466 | 727 | |

No harm found, and no proven benefit. Currents were off.

## Limits

- **The ground stores nothing.** Solid tiles hold no nutrients in this game. A body on the seabed feeds the water just above it, which is where plants take up food. Real sediment would hold and release them slowly.
- **No smell of its own.** Seeping nutrients add to the smell of dissolved food. Real carcasses also release strong attractants such as amino acids.
- **No gas.** Real bodies can bloat and float up.
- **No tearing.** Links thin out but never come apart.
- A young animal is eaten at the reach of an adult, as in life.

## Sources

- **Cladoceran and copepod carcasses in lakes, 2009.** *Aquatic Microbial Ecology* 57, 89-100. [Abstract](https://int-res.com/abstracts/ame/v57/n1/p89-100). Read: a search excerpt only. Q10 of 2.4, and bacteria peaking within 1.5 days at 20 °C.
- **Elliott and Tang, Chesapeake Bay copepods.** [ScienceDaily, 2011](https://www.sciencedaily.com/releases/2011/04/110413101918.htm). Read: a search excerpt only. Carcasses get less dense as they decompose and can become neutrally buoyant.

## Food falls

A player can pay discovery points to let one large dead animal sink. In the real deep sea, [a whale shark and three rays](https://pmc.ncbi.nlm.nih.gov/articles/PMC4013046) lay on the floor off Angola with up to 50 scavenging fish at each, and may have fed them for weeks to months.

- **Size.** Six times as long as an animal of the same genes, so about 24 cm where ours have 4. The first sea is about 9 m wide, too small for a whale.
- **Shape.** Random genes like those of a founder, drawn from the seed and the number of the fall. No body is designed by hand.
- **Flesh.** Grows with length squared, because the ocean is one body deep: `20 × size^0.75 × 36`.
- **Rot.** Six times slower, in proportion to length. This is an assumption: rot works from the outside. [One comparison](https://www.ojp.gov/ncjrs/virtual-library/abstracts/debugging-decomposition-data-comparative-taphonomic-studies-and) found no effect of size for bodies under water.
- **Price.** 10 points, then 15, 20 and so on.

**First trial.** Eight oceans with the rules that new oceans had before their water settled first, seeds 5001 to 5008, each with and without one fall after minute 5. The bar, written before the run, was more animals three minutes later in 6 of 8.

| | With a fall | Without |
|---|---|---|
| Animals at minute 8 | 31.9 | 28.0 |
| Animals at minute 13 | 49.6 | 37.3 |
| Oceans with more animals at minute 8 | 6 | 2 |
| Oceans with more births, minutes 5 to 10 | 6 | 0, and 2 the same |

The bar was just met. Eight oceans are few, and two copies of an ocean drift apart by chance after any change. Three falls were gone by minute 13, with 46, 66 and 87% eaten. The others were still there. 

**Second trial, missed.** New oceans now start with [settled water](food-chain.md) and many more animals. Seeds 5101 to 5108, one fall after minute 12, with the same bar. Three minutes later 5 of 8 oceans had more animals, where 6 were needed: 88.4 against 87.6 on average. Births over five minutes did not rise. At minute 18, which was not the measure chosen beforehand, 6 had more and none fewer, 86.1 against 72.0. So a fall is a feast for the animals near it and at most a small help to the ocean. Its size was not changed to pass.

Rows of both are in [food-fall.csv](../../experiments/food/food-fall.csv).

```sh
FIRST_SEA=1 CURRENTS=1 TIDES=1 JOINTED=1 ENERGY=1 MICROBES=1 COLONIES=1 ENGULF=1 PLANKTON=1 MINERALS=1 ROOTS=1 CLING=1 DISSOLVED=0 MINUTES=13 SEED=5001 FALL=5 cargo test --locked --lib fall_trial -- --ignored --nocapture
```
