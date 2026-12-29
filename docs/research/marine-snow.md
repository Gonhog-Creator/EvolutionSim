# Marine snow

A trial rule (`SNOW=1` in life trials, not in the menu yet): loose dead matter sticks together into sinking flakes that animals can find and eat. Code in `src/snow.rs`.

## Why

- **Food limits the small sea, probably.** In eight small seas (seeds 3731 to 3738, 40 minutes, no swallowing) light plankton fell from 0.215 to 0.136 per tile while animals stayed near 50 a sea, and 84% of deaths were starvation. This fits a food limit and does not prove one.
- **Food is even.** The richest 1% of tiles held about 2.2 times the median, so there was little to swim to.
- **Dead matter lies unused.** Loose matter was 0.25 per tile, more than plankton. Where food has to be alive, animals cannot eat it.

## What is known

| Fact | Used as |
|---|---|
| Undisturbed flakes sank at 74 ± 39 m a day off California ([Alldredge & Gotschalk 1988](https://openpolar.no/Record/ftdtic:ADA219077), mean as cited by [Ploug 1999](https://pure.mpg.de/pubman/item/item_3154203_1/component/file_3179910/Ploug_1999.pdf)) | 0.86 mm/s for every flake |
| A sinking flake leaks a long, thin trail of scent that a cruising copepod may notice ([Kiørboe & Thygesen 2001](https://folk.uib.no/nfiof/NMA/Reading%20list/Visser%20Jackson%20MarEcolProgSer%202004.pdf), as cited there, up to about 1 m) | Flakes smell. Here the scent is a round cloud |
| Copepods follow such trails to the flake ([Lombard et al. 2013](https://backend.orbit.dtu.dk/ws/files/53238583/Lombard_et_al_final_for_print.pdf)) | Two noses can lead there |

These come from abstracts, summaries and citing papers. The full papers were not read. No measured rate was found for how fast flakes begin.

## Rule

- **Begin.** Per second and tile 0.005 times loose matter squared, because two pieces must meet. Half of the tile's loose matter goes in. **Chosen**, not measured.
- **Grow and leak.** A flake gathers 1.4% of its tile's loose matter a second (chosen) and leaks 1/360 of itself, as slowly as loose matter rots.
- **Move.** It sinks and goes with the current. On the ground it breaks up into loose matter, so that sitting on the floor pays nothing.
- **Eat.** Animals that eat dissolved food bite it on contact, before plankton, out of the same gut. Of each bite 90.6% is absorbed, as from flesh, and the rest stays in the water.
- **Smell.** A flake of 0.5 units is noticed 69 mm away in water with 0.15 units of plankton, about a minute of swimming at 1.2 mm/s.
- **Limit.** At most 1,000 flakes. `refused` counts how often that mattered.

All of it is matter that was in the water before. Chance comes from the tile and the time, not from the ocean's own stream.

## Test, written down before any run

Three arms on the same seeds, half the founders given muscle (`GIVEN=51,160`), squeezing on, 40 minutes, eight small seas and eight large ones:

1. No snow.
2. Even food (`EVEN=1`): no flakes, and mouths strain loose matter from the water with the same gut.
3. Snow.

**Passes if** founders with muscle leave more young than plain ones by at least two standard errors over seas in arm 3, and by more than in arm 2. More animals alone prove nothing, because arms 2 and 3 both add food. Cells and plankton are reported too, since cells live on the same matter.
