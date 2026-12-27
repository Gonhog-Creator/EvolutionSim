# An ocean that makes its own oxygen

**Design proposal, OXYGEN-1.** The owner's idea: life starts on chemical energy, and richer life becomes possible only once the ocean has the building blocks for it. The limits come from the ecosystem and never from a cap. This page checks the idea against the history of Earth, measures what our oceans could do, and proposes how to build it.

## What the evidence says

The order the owner proposed holds, with one step turned around. **Life on light did not wait for oxygen. It made the oxygen.** What waited was large and active life, above all hunters.

| Step on Earth | Evidence | Read |
|---|---|---|
| 1. Chemical energy | Reconstructions of the last common ancestor describe a cell that lived without oxygen on [hydrogen and carbon dioxide](https://doi.org/10.1038/nmicrobiol.2016.116). Widely held, not settled. | Search excerpt of the abstract |
| 2. Light, without making oxygen | The oldest light users are thought to have made none. They took part in [mats 3.3 to 3.5 billion years ago](https://pmc.ncbi.nlm.nih.gov/articles/PMC11194577/), about a billion years before oxygen built up. Light can draw on water, hydrogen sulfide or dissolved iron. | Introduction and abstract |
| 3. Light, splitting water | Proposed starts range from [3.8 to shortly before 2.4 billion years ago](https://pmc.ncbi.nlm.nih.gov/articles/PMC5857716/). | First part |
| 4. Oxygen is soaked up first | Iron, sulfur, hydrogen sulfide and methane [used it up for most of a billion years](https://en.wikipedia.org/wiki/Great_Oxidation_Event). Then it rose, 2.46 to 2.43 billion years ago, to somewhere between under 1% and 10% of today's level. | Encyclopedia, introduction |
| 5. Small animals | A living sponge got by on [0.5 to 4% of today's oxygen](https://pmc.ncbi.nlm.nih.gov/articles/PMC3964089/). | Abstract |
| 6. Hunters | Where oxygen is low in today's seas, there are [few carnivores and few kinds of them](https://pmc.ncbi.nlm.nih.gov/articles/PMC3746845/). | Abstract |

## What our oceans do today

- **Oxygen changes little.** Nothing uses it up. Low oxygen even makes life cheaper, because it lowers the upkeep of an animal and not the power it can get (`sim.rs`, metabolism).
- **The sea could not breathe.** Water was meant to trade gas with the air, but no generated ocean ever did, because the marked rows were all air. Fixed on `agent/open-surface`.
- **Microbes that live on light make no oxygen,** and the ones drawn as chemotrophs eat dissolved nutrients and use no vent gas.

**Can life outpace the vents?** Not yet. Rates over 15 minutes in seeds 42, 7 and 314, in mg/L times tiles:

| | 42 | 7 | 314 |
|---|---:|---:|---:|
| Oxygen if plants and light microbes made 0.08 per unit of energy they keep | 480 | 500 | 650 |
| Oxygen that vent sulfide and seep methane could use up, at full emission in water | 6,800 | 8,400 | 10,500 |
| Oxygen now held by the water | 45,600 | 49,700 | 52,200 |

Vents could use 14 to 17 times what life could make. The need is an upper bound, because a vent tile that is full emits nothing. Without any vents, filling the water would take about a day of play. So the pace is ours to choose, and choosing it is a balance decision, not a fact about Earth.

**Vents and sunlight never meet.** In seeds 42, 7, 314, 5, 99, 777, 1001 and 2026 the open sea reaches 25 to 49% of the water, and not one of 182 hot vents or 93 seeps (`young_ocean::tests::reach_report`). Rock seals them off. So oxygen made in the light cannot meet vent gas, and cells cannot spread from a vent to the light. Steps 2 and 4 below cannot happen on today's maps.

## How it plays

A new kind of ocean, chosen in the menu. The present ocean stays the default.

1. **The dark start.** No oxygen. Life gathers around vents and seeps. The player looks for the first living patches.
2. **First light.** Cells near vents or seeps learn to use light with hydrogen sulfide. They cannot leave the gas behind, so green water hugs the vents.
3. **Splitting water.** A lineage evolves to use water itself. It can live anywhere sunlit, and spreads. Oxygen appears around it and vanishes again.
4. **The slow fight.** Vent gases and dissolved iron take up the oxygen. Iron turns to rust and sinks, so the seafloor turns red, as it did on Earth. The iron is a finite store, and the player can watch it run down.
5. **The turn.** Once the stores are spent and life makes more than vents take, oxygen stays, first in sunlit water, later at depth. Old lineages that oxygen harms retreat to the dark.
6. **Room for more.** With oxygen a body gets more power from the same food. Larger, faster bodies and hunters become worth their cost. Nothing switches them on.

### Why this is guided and not scripted

- **No step is unlocked.** Each needs a chemical that something alive or volcanic must supply. If the supplier dies out, the step is undone. An ocean can stall, or lose its oxygen again.
- **Checkpoints observe.** The journal records what happened, with place and lineage: first cell that splits water, last iron, first tile that keeps oxygen through a night, first animal in open water. It triggers nothing.
- **The player sees the limit.** A panel shows oxygen made and used and by what, so a stalled ocean explains itself.
- **The player acts on causes.** Choose vent activity and iron at the start. Later tools could open a vent or a skylight. They change water and rock, never genes.

### What could go wrong

- **Life on light may not evolve.** So far it has not. In eight seas of three hours on the volcano map, before sulfide had a way out, the food web agent saw 57 to 94 cells live on vent gas in all eight, and none turn to light. Cells given light genes at the start keep some of them. So light pays there, and what is missing is the path from nothing. The same agent then measured why: a cell that builds a little pigment builds less of what eats gas, and near the vents gas pays about 3.5 times as much. The first step would pay for 35 of 359 cells, those at the sunny edge of the gas. Clear water alone does not help, because the first kind of light use needs some gas. With the way out for sulfide, eight more seas of three hours still had no light users, though more sunny water stayed poor in gas.
- **Life on light may not evolve.** So far it has not. In eight seas of three hours on the volcano map, before sulfide had a way out, the food web agent saw 57 to 94 cells live on vent gas in all eight, and none turn to light. Cells given light genes at the start keep some of them. So light pays there, and what is missing is the path from nothing. The same agent then measured why: a cell that builds a little pigment builds less of what eats gas, and near the vents gas pays about 3.5 times as much. The first step would pay for 35 of 359 cells, those at the sunny edge of the gas. Clear water alone does not help, because the first kind of light use needs some gas.
- **Nothing happens for hours.** Splitting water may never evolve in one evening. Then a rarer mutation or a larger population is an honest fix, and a guaranteed date is not.
- **It always happens the same way.** If every seed turns within the same few minutes, it is a script in disguise. Measure how far turning times spread.
- **The start is dull.** Before the turn the ocean holds cells only, so this rests on the microscope view and on vents worth looking at.

## The map

The owner chose a map of its own, which is also the map for beginners. It is built, with vents from the dark up into sunlight in one connected sea: [a first sea, and waters to open](first-sea.md).

## The rules to build

The first five rules are built in `src/young_ocean.rs`, off, with no way yet to turn them on in the game. Every bit of oxygen and hydrogen is accounted for. Iron does not drift with the water yet, and rust is counted but not shown.

**Why hydrogen.** Trials by the food web agent in closed chambers found that vent sulfide alone keeps almost no cells alive without oxygen. With hydrogen the food at a vent is about seven times as much.

**Gas at the vents of the volcano map** in mg/L, without any life, from a new ocean to ten minutes later (`young_ocean::tests::vent_gas_report`):

| Seed | Sulfide, all vents | Sulfide, sunlit vents | Hydrogen, sunlit vents |
|---|---:|---:|---:|
| 42 | 2.3 to 3.3 | 2.5 to 4.0 | 1.9 to 3.0 |
| 7 | 2.4 to 4.3 | 2.5 to 5.8 | 1.9 to 4.5 |
| 314 | 2.3 to 4.1 | 2.5 to 5.2 | 1.9 to 4.0 |

Cells need about 2 mg/L of sulfide to break even without hydrogen, so gas and light overlap from the first minute. Measured before sulfide had a way out. With it, sunlit vents hold 3.2 and 4.0 mg/L in seeds 42 and 7 after ten minutes.

**Clear water in the light.** Life on light should win where gas is scarce but not absent, so the gas must not fill everything. Before sulfide had a way out, vents filled it. Sunlit tiles with less than 0.5 mg/L of sulfide after an hour without life, of about 3,100:

| Seed | At the start | After an hour, no way out | After an hour, with it | Iron left |
|---|---:|---:|---:|---:|
| 42 | 3,052 | 1,160 | 2,391 | 72% |
| 7 | 3,014 | 1,043 | 2,293 | 69% |

Sulfide still spreads, only slower, and it uses iron that oxygen would otherwise have to use up.

| Part | Rule | Who |
|---|---|---|
| Air | A finite store of oxygen shared by all open water. Today's oceans keep unlimited air. | Water and visuals |
| Vent gases | Hydrogen sulfide and methane react with oxygen where they meet, about 1.9 and 4 mg of oxygen for each mg. | Water and visuals |
| Sulfide | Escapes where the sea meets the air, and binds to dissolved iron, 1.64 mg of iron for each mg. Both happen without oxygen. | Water and visuals |
| Hydrogen | Each hot vent gives 0.077 mg/L a second, 13 molecules for each of hydrogen sulfide, as at vents in iron-rich rock. It drifts, and escapes where the sea meets the air. | Water and visuals |
| Iron | A finite store in the water that takes up oxygen and leaves rust on the floor. | Water and visuals |
| Cells | Genes for living on vent gases, on light with hydrogen sulfide, and on light with water, which makes oxygen. | Evolution and food web |
| Breathing | Animals and rot use oxygen, and low oxygen limits power. | Evolution and food web |
| Harm | Oxygen hurts lineages without defenses against it. | Evolution and food web |
| Journal, panel, menu | Record and show the above. | Water and visuals |

Cells that take in other cells, a separate project, also belong to this story: partners that stayed inside are how complex cells came to use oxygen.

**Built last:** the menu entry, once an ocean can go through the steps by itself.

**Accepted when,** over at least 16 seeds: oxygen, hydrogen sulfide, methane and iron balance on every tick, some oceans turn and some do not, turning times spread, and a control without cells that split water never turns.

## Limits

- Most sources above were read in part, as marked.
- Real steps took hundreds of millions of years. Only their order and causes are meant to carry over.
- Hydrogen does not react with oxygen in the water by itself. Its amount at the vents rests on a search excerpt of a review, not on the full text.
