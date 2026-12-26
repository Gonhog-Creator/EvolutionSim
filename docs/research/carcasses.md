# Carcasses

Rules for dead animals in worlds with jointed bodies. Code in `src/carcass.rs`. Ordinary worlds still turn a corpse into a piece of meat after two seconds.

## What happens to a body

1. **It stays itself.** The three links keep their shape and pose. The energy left in the body is shared between them by volume.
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
