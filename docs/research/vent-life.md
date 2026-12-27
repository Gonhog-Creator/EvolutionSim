# Life on vent gas, and then on light

**CELL-2, a fourth rule for microbes.** Cells live on what the water really holds: gas from vents, light with that gas, or light with water. Only the last makes oxygen. No ocean in the menu uses it yet. It is the cell half of an ocean that starts without oxygen and has to make its own.

## What cells can do

| Way of life | Needs | Leaves | Energy, and where the number comes from |
|---|---|---|---|
| Vent gas in the dark, no oxygen | Hydrogen sulfide | Less sulfide | 74 kJ/mol. A culture that lives on sulfide, iron sulfide and carbon dioxide gets [295 kJ for four sulfides](https://pmc.ncbi.nlm.nih.gov/articles/PMC6452648/). |
| Vent gas with oxygen | Sulfide, oxygen | Sulfate | [829 kJ/mol](https://pmc.ncbi.nlm.nih.gov/articles/PMC4440400), 11 times more. A vent bacterium fixed 0.35 carbon and used 1.65 oxygen for each sulfide. |
| Light with vent gas | Light, sulfide | Less sulfide | 1.8 times what the same light gives with water. A bacterium that can do both fixed [0.059 and 0.033 carbon for each photon](https://scilit.com/publications/dc8cd05346ee73b62c781d1d11a89ba7). |
| Light with water | Light | Oxygen | As light in today's oceans. 0.08 mg/L of oxygen in a tile for each unit of energy, as for our plants. |

- **Two new genes.** One builds the parts that live on gas and takes its share of the budget like the others. The other sets how much of the light machinery uses water instead of gas.
- **The first cells use no light.** They arrive with random genes for everything else and zeros for both light genes, so both have to evolve. That is a choice about the start, taken from [the order in which life appeared](https://pmc.ncbi.nlm.nih.gov/articles/PMC5972617).
- **Breathing.** A cell burns what it spends, if there is oxygen. Without it, food is broken down at a fifteenth of the pace, about 2 ATP instead of 30. Half of the full pace is reached at 0.1 mg/L, about 1% of today's oxygen.
- **Accounts.** Oxygen made, oxygen used and sulfide used are counted, and the energy ledger has a line for vent gas.
- **The journal** notes the first cell to divide on gas, on light with gas and on light with water, the first to swallow another, and generation records. A cell counts only once it divides, because that proves it can make a living.

## What happened

A slope of open sea, 60 by 60 tiles, with 20 vents in the light and 20 in the dark. Real currents, no oxygen, no arrivals after the first 120 cells. These are pilots to learn how the rule behaves. Nothing was fixed beforehand, so there are no significance tests. [Rows](../../experiments/microbes/vent-life.csv) every 30 minutes.

**Today's vents are too weak for a dark start.** By arithmetic, 0.1 mg/L a second from 40 vents feeds about 11 cells without oxygen. After an hour 0 to 4 cells were left in every chamber, with or without gas in the water at the start (seeds 1 and 2).

**With seven times the food, life in the dark lasts.** All six chambers kept 71 to 98 cells for five hours and about 100 generations. The share of the budget in vent parts rose from 0.22 to 0.46. Seven is not a free choice. Vents in iron-rich rock give [10 to 26 mmol/kg of hydrogen and under 1 of sulfide](https://ui.adsabs.harvard.edu/abs/2010GMS...188..265C/abstract), and hydrogen with carbon dioxide gives 131 kJ for four molecules. At 13 hydrogen for each sulfide that adds up to about seven times the energy. The chambers used more sulfide in its place.

**Light users did not evolve, and more light was not enough.** I expected them once vents stood in brighter water. That was wrong.

| First cells | Shallowest vent | Minutes | Budget for light, start and end | Living mainly on light, start and end |
|---|---|---:|---:|---:|
| No light genes | 4 m deep | 300 | 0, 0.03 | 0, 0 |
| No light genes | 1 m deep | 180 | 0, 0.02 | 0, 0 |
| Random light genes | 4 m deep | 90 | 0.18, 0.12 | 50%, 2% |
| Random light genes | 1 m deep | 90 | 0.18, 0.18 | 50%, 8% |

Means of six seeds each. Cells that have light genes keep them as a side income where it is bright, and specialists die out.

**The likely reason is gas everywhere.** The closed box holds 1 to 5 mg/L at every depth. At 2.5 mg/L a part that lives on gas earns 0.18 a second. A light part earns 0.13 four meters down, averaged over a day, and 0.37 at the surface, but cells drift through all depths. Light should win where it is bright and gas is scarce, because it needs 64 times less gas for the same energy. A closed box has no such place. A real sea does.

**Next:** hydrogen for cells, and the same question in a whole sea with vents that climb into the light. Raising the yield of light until it wins would prove nothing.

```sh
GAS_TOP=12 GAS_FLOW=7 GAS_ARM=mixed GAS_MINUTES=90 GAS_SEEDS=1,2,3,4,5,6 \
  cargo test --release --lib gas_trial -- --ignored --nocapture
```

**Speed.** 500 cells take 38 to 61 µs a tick without the rule and 45 to 60 µs with it. Nothing changes where it is off.

## Limits

- Splitting water has only been tested in a single tile. No trial ocean has kept any oxygen yet.

- Water splitting is a slope here: a cell can be 10% good at it. In reality it needed two linked light reactions and a new enzyme, and may have been a rare accident.
- Cells that swallow others do not use oxygen for it yet. Oxygen harms no one yet. Animals do not breathe by these rules.
- Plants use less sulfide for each unit of energy than cells do, 0.03 against 0.0425 mg/L.
- The affinity for sulfide is an assumption. The papers on photons and on hydrogen were read as search excerpts. The two papers on sulfide were read in part.
