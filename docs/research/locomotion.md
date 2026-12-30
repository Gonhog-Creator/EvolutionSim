# Swimming from single cells to fish

Written 25 December 2026 for JOINT-3. It sets the water, muscle and price in [stroke.rs](../../src/stroke.rs) and [jointed.rs](../../src/jointed.rs). None of these numbers was adjusted after seeing how animals swam or survived.

**With water and muscle from published measurements, the best jointed animals swim like slow eels.** A typical random founder is about four times better than before, and still poor. The three-part skeleton is now the main limit.

## Result

A body of size 1 stands for a 4 cm animal in water at 20 °C, about the length of an average *Pikaia*. "Best" is the best of three searches per goal, not a proven limit. Run `cargo test --release --locked --lib stroke_survey -- --ignored --nocapture`.

| At size 1 | Old rule | New rule | Real animals |
|---|---:|---:|---|
| Body lengths per stroke, median of 1,536 random founders | 0.023 | 0.10 | |
| Body lengths per stroke, best found | 0.28 | 0.42 to 0.44 | 0.47 for a catfish at 2 lengths/s, about 0.54 for a hagfish |
| Speed that covers most distance per energy, body lengths/s | | 0.94 to 0.98 | 0.5 to 2 for eels, lampreys and leeches |
| Swimming power at that speed, over upkeep | | 0.52 to 0.60 | 0.71 expected from fish |
| Net cost at that speed, J per meter per kg | | about 8 | 1 to 8 published for elongated fish, about 9 for the catfish scaled to this mass |

Half of random founders still swim tail first. Nothing in the rules favors the head, so that is left to selection.

## What was wrong

1. **Muscle was too weak for its own rhythm.** The old limit of 8 torque units cannot swing the hinges at 1 to 2 strokes per second. Real muscle in a 4 cm animal could pull thousands of times harder. The new limit is 200, set by what the solver resolves at 120 steps per second.
2. **Work cost about 48 times too much.** The old price kept the lab's arbitrary ratio. The new one converts joules.
3. **Water itself was a small part.** With the old muscle, real drag alone left the best stroke at 0.2 to 0.3.
4. **The time step was too coarse.** In thin water the lab's method underestimates fast strokes by up to 62% at 120 steps per second. A midpoint step at the same rate is within 2%.

## Values used

| Quantity | Value | Basis |
|---|---|---|
| Body length at size 1 | 4 cm | Mean of *Pikaia* specimens, 1.5 to 6 cm long |
| Body diameter | 0.3 of a link | The drawn body. Not from a source |
| Viscosity of water | 1.0e-6 m²/s | Standard value at 20 °C |
| Drag across the body | coefficient 1.1, with the square of speed | Usual value for a cylinder. Taylor 1952 was not read |
| Friction along the body | 1.328 / √Re | Laminar flat plate, textbook |
| Slow-flow drag | slender rod, 1.4 across to along | Between the 1.4 and 2 reported for *C. elegans* |
| Water carried sideways | the body's own volume | Ideal flow around a cylinder, textbook |
| Fastest muscle | 5 fiber lengths/s | Carp red muscle works near 2 at 0.17 to 0.38 of its limit. Larval zebrafish reach far more |
| Fuel turned into work | 20% | Common textbook figure. No source read |
| Fuel used at rest, 0.50 g fish | 2.9e-4 W | See the price below |
| Stroke rate | 0.5 to 4 per second | The 7.4 cm catfish reaches 4.2 |

**Price.** A fish swimming at its best speed uses about 1 W per kg in total. Swimming power rises as speed to the 2.4, which puts swimming at 1/1.4 of upkeep at that speed. A 0.50 g animal then rests on 2.9e-4 W. The game charges 0.275 energy per second for the same upkeep, so one joule is 940 energy. One unit of model work is 2.98e-8 J, and muscle needs five times that in fuel.

**Size.** Model work in joules grows as length to the fifth power. The price is divided by how real upkeep grows (length to the 2.25) and multiplied by how the game's upkeep grows (size to the 0.75), so the ratio of swimming to living stays real at every size.

## Real animals to compare with

| Animal | Size | Speed | Body lengths/s |
|---|---:|---:|---:|
| Bacteria and archaea, mean of 104 | 7.8 µm | 47 µm/s | about 6 |
| Flagellated eukaryotes, mean of 116 | 39 µm | 187 µm/s | about 5 |
| Ciliates, mean of 81 | 195 µm | 1.15 mm/s | about 6 |
| *C. elegans* | 1.2 mm | 0.35 mm/s | about 0.3 |
| Zebrafish larvae | a few mm | | up to 38 in escapes |
| *Pikaia* | 4 cm | not known | described as slow |
| *Metaspriggina* | 6 cm | not known | described as an efficient cruiser |
| Coral catfish, eel-shaped | 7.4 cm | 0.15 m/s | 0.2 to 2.0 |
| *Anomalocaris* | see paper | 0.4 to 0.9 m/s, chosen for flow tests | not measured |

No fossil gives a speed. Cambrian numbers here are body sizes and assumptions, so living animals of similar shape and size carry the comparison.

The means in the first three rows hide a wide spread, with standard deviations as large as the mean. The game's [heritable microbes](../origins.md) reach at most 60 world units per second at full motor, 20 cell widths. That is three to four times the mean. Beside a 4 cm animal they are also drawn as 8 mm wide, hundreds of times too large.

Across fish, amphibians, larvae, reptiles, mammals and birds, speed follows two laws. With Re = UL/ν and Sw = ωAL/ν, Re grows as Sw to the 4/3 below about Re 10,000 and in proportion to Sw above it. Below Re 10 the relation is close to proportional again. The jointed animals sit in the middle band.

## Limits

- **Three stiff links cannot carry a full body wave.** Eels pass most of a wavelength along the body. This probably explains the remaining gap, and more links would test it. Since JOINT-7 [animals can evolve them](body-plans.md).
- No wake is modeled, so animals gain nothing from vortices or from each other.
- Skin friction uses a still plate. Bending bodies thin that layer and feel more.
- The body is a cylinder. Width genes change drag and carried water, but not mass.
- Below a tenth of size 1 the game's step is too coarse. The smallest animal is half of size 1.
- Gravity and buoyancy remain game values.

## Sources

- **Tack, Du Clos and Gemmell 2021.** Anguilliform locomotion across a natural range of swimming speeds. *Fluids* 6, 127. [doi:10.3390/fluids6030127](https://doi.org/10.3390/fluids6030127), [copy](papers/tack-2021-anguilliform-speeds.pdf), CC BY 4.0. Read: main results and methods. Coral catfish of 7.4 cm and 1.51 g, 0.2 to 2.0 lengths/s, beat rate = 1.366 U + 1.509, net cost 6.47 J per meter per kg at 2.0. Distance per beat here is U divided by that rate. Scaling to 0.50 g uses mass to the −0.28.
- **Hein and Keirsted 2012.** The rising cost of warming waters. *Biology Letters* 8, 266. [PMC3297402](https://pmc.ncbi.nlm.nih.gov/articles/PMC3297402). Read: text without equations. Mean speed exponent 2.4 in 22 fish species.
- **Videler and Nolet 1990.** Costs of swimming measured at optimum speed. *Comp. Biochem. Physiol. A* 97, 91. [doi:10.1016/0300-9629(90)90155-L](https://doi.org/10.1016/0300-9629(90)90155-L). Read: search excerpt of the abstract. Watts at best speed about equal body mass in kg, for fish and turtles.
- **Radhakrishnan 1998.** Locomotion: dealing with friction. *PNAS* 95, 5448. [PMC20397](https://pmc.ncbi.nlm.nih.gov/articles/PMC20397/). Read: in part. Fish cost per mass and distance falls as mass to the −5/18.
- **Battista 2020.** Diving into a simple anguilliform swimmer's sensitivity. [arXiv:2007.15169](https://arxiv.org/abs/2007.15169). Read: selected passages. Quotes steady speeds of 0.5 to 2 lengths/s for American eels, 1.6 to 1.75 for larval lampreys and 1.8 to 2 for leeches.
- **Eloy 2012.** Optimal Strouhal number for swimming animals. *J. Fluids Struct.* 30, 205. [arXiv:1102.0223](https://arxiv.org/abs/1102.0223). Read: abstract and tables. Swimming speed is 0.48 to 0.80 of body wave speed in elongated fish, a tadpole and a leech.
- **Hagfish, 0.52 lengths/s at 0.97 beats/s.** Search excerpt only, original not identified.
- **Gazzola, Argentina and Mahadevan 2014.** Scaling macroscopic aquatic locomotion. *Nature Physics* 10, 758. [doi:10.1038/nphys3078](https://doi.org/10.1038/nphys3078). Read: abstract. The exponents and limits above are from a later paper that reuses its data, [arXiv:2407.04511](https://arxiv.org/abs/2407.04511), read in part.
- **Velho Rodrigues, Lisicki and Lauga 2021.** The bank of swimming organisms at the micron scale. [arXiv:2105.11503](https://arxiv.org/abs/2105.11503). Read: group summaries. All single-cell rows above.
- **Lacalli 2012.** The Middle Cambrian fossil *Pikaia* and the evolution of chordate swimming. *EvoDevo* 3, 12. [PMC3390900](https://pmc.ncbi.nlm.nih.gov/articles/PMC3390900/), CC BY 2.0. Read: in part. Length 1.5 to 6 cm, probably only slow muscle.
- **Bicknell et al. 2023.** Raptorial appendages of the Cambrian apex predator *Anomalocaris canadensis* are built for soft prey and speed. *Proc. R. Soc. B* 290, 20230638. [doi:10.1098/rspb.2023.0638](https://doi.org/10.1098/rspb.2023.0638), [copy](papers/bicknell-2023-anomalocaris.pdf), CC BY 4.0. Read: flow methods. Tests an appendage at 0.4, 0.7 and 0.9 m/s. Those speeds are inputs.
- ***Metaspriggina* length and swimming.** [Wikipedia](https://en.wikipedia.org/wiki/Metaspriggina), citing Conway Morris and Caron 2014.
- ***C. elegans*.** See [stroke limits](stroke-limits.md). Drag ratios of 1.4 to 2 are from [arXiv:2210.11015](https://arxiv.org/abs/2210.11015), search excerpt.
- **Zebrafish larvae and carp red muscle.** Search excerpts only.

## Resting on the ground that is drawn

The terrain is drawn as a curve with a small ripple, while bodies stopped at square tiles. So they floated over the seabed or sank into it, as the owner saw. `ground_at` in `src/ground.rs` is the drawn curve for the simulation. `PREVIEW_GROUND=1` draws it over a picture of the game, and it lies on the edge of the rock.

**What follows it.** Swimming, drifting and sinking bodies with links. Where the curve cuts the corner of a tile, a body feels and strains the nearest water. Cells, plants, spores and newborn placement still go by tiles.

**Bars, written before the run.** Seeds 4501 to 4508, first sea, all present rules, 40 minutes, both ways from one build (`GROUND=tiles` is the old way).

1. Animals at minute 40, all seas together: at least 85% of before.
2. Animals that moved less than half a unit in ten seconds, as a share of all looks: at most 1.25 times before, or under 2%.
3. Ticks with a stroke faster than 20 mm/s, as a share: at most 1.25 times before, or under 0.1%. Such speeds came from walls once.
4. Time per tick at most 5% more in a crowd of 200 animals or more.

**First run: bar 2 missed.** 688 animals against 546, stroke bar met, 2.3% more time. But 3.13% of looks found an animal where it was, against 2.06%. The jammed ones were not in rock. They were mostly limp, lay in small dips, and touched the slope with more than one point. Drift could only slide sideways or up and down, which suits square tiles. Now each touching point takes away the part of the step that leads into the ground. In ten minutes on the same seeds that brought 2.01% down to 1.16%, against 1.08% on tiles.

**Second run, written before it.** Same four bars, fresh seeds 4511 to 4518, both ways, because the change was made while looking at the first seeds.

**Second run: bar 1 missed.** 768 animals at minute 40 against 950, 81% where 85% was needed. Still animals 2.03% against 1.78% (met), fast strokes 5.4% against 4.8% (met), 2.6% more time (met). So it is not merged.

**The two runs contradict each other.** Mean animals over minutes 21 to 40, looked up afterwards: 1.40 times before in the first run (t 2.1), 0.80 times in the second (t -2.2). Either the mend costs animals, or eight seas are too few for this question. One sea holds 31 to 228 animals.

**Third run, written before it.** Seeds 4521 to 4536, 16 seas, both ways, nothing changed in the rules. The measure is the mean number of animals over minutes 21 to 40, which a single minute sways less. It is merged if the total is at least 85% of before and the paired t is above -2.13, with bars 2 and 3 as they were. If it fails, the old ground stays for living animals, and only the dead rest on the drawn one.
