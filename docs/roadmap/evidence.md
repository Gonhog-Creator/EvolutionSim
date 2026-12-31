# How far has evolution got?

[Roadmap](../../roadmap.md#resume-desktop-development) · [Recomputed results](results.md) · [Test plan](overnight.md)

**31 December 2026.** Code inspected at [3cdbfc6](https://github.com/Gonhog-Creator/EvolutionSim/tree/3cdbfc62cb549b5b5e9c05adda8624231bc9a962). The CSVs span several revisions. The figures below come from **existing runs**, including new calculations on their raw tables. This review adds no desktop benchmark, eight-hour desktop run or playtest. The distinction matters whenever a claim is used in the game.

**The short answer.** This is already a selective environment. Predation can change the distribution of cell traits. Inherited animal bodies and, with weaker evidence, brains affect which families take over. The strongest result about adult ecology is also the game's biggest problem. Most survivors win the same contest for tiny food near the surface. Waiting longer could amplify that pattern. The next breakthrough would be a second profitable way of feeding that descendants can maintain after new founders stop arriving.

## How complex is the actual game?

The desktop tree has 96 Rust source files under `src`, about 68,500 lines including tests and previews, four project shaders and a substantial experiment history. The consequential complexity is the number of feedback loops that can change reproductive success.

| System | Working on the inspected revision | Limit on the claim |
|---|---|---|
| Space and time | Rust 2024, Bevy 0.18.1, egui. Default Volcano Bay is a 160 × 120 grid with continuous animal coordinates. Nominal 60 fixed ticks/s and 120 model seconds per light cycle. | A planar section with biological, terrain and optical scales. The [clock and units](science.md#one-clock-and-one-explicit-conversion-table) still need reconciliation. |
| Water | Light in eight spectral bands, shadowing, heat through rock, moving water, tides, vent sources, oxygen, CO₂, sulfide, methane, hydrogen pathways and nutrients. | A reduced grid model. Several rates are accelerated. A stored chemical field may be passive for a particular organism. A young, oxygen-poor sea is a separate experiment. |
| Primary production | Light and gas plankton, loose matter, mineral cycling and a settling pass. Explicit heritable cells can feed, divide, move, engulf and stick. | The two aggregate producer pools have assigned metabolisms and a background loss term. A bloom alone demonstrates population dynamics, with no heritable change required. |
| Origins | Cells carry body information through colonies. Eligible groups can fund a new animal or root as a plant. Plants grow, make edible parts, disperse spores and die. | Organism classes and transitions are supplied by the program. A roll can turn a colony into an articulated animal. The colony did not invent a nervous system. [Rooting](../../src/rooting.rs) also chooses among compatible plant kinds. |
| Bodies | A 128-byte genome plus variable 14-byte link records and optional cilia. The usual fallback is three links. Duplication, deletion, stiffness, width, delay, muscle, fins and paired limbs feed the articulated solver. | 1–24 trunk links. An inherited chain with paired appendages constrains the space of possible animals. Wall contacts, 2D motion, approximate drag and age scaling need tests before claims about real swimming. |
| Control | 34 sensor inputs, five outputs, paired sensing, rhythmic actuation, variable fixed networks with latch state, NEAT and delayed edges. The progression flags in `default_progression` are enabled. | Two muscle outputs modulate an inherited gait. Eating, attack and signalling are the other outputs. A signal channel, memory or eight possible recurrent edges give capacity. Their adaptive use must be measured. |
| Competition | Reach, feeding effort, thermal performance, tissue and reserve costs, specialization, attacks, scavenging, space and parental investment can all affect descent. | Some choices are assisted. Diet masks, a critical-hunger exception, feeding currents, density gates and founder rules can outweigh the behavior being tested. |
| History and play | Named and pinned families, two body parents where applicable, then/now, obituaries, discovery points, walls, food falls, moving groups, layers, charts, Watch, a bookmark and a return recap. | The paying parent determines the recorded root. The species distance uses the first 32 bytes and ignores link records and the controller. The summary of a family mixes generations and lumps several foods into grazing. |

Read [New Ocean](../../src/ui/menu.rs), [settings](../../assets/config/settings.ron), [fixed order](../../src/sim.rs), [bodies](../../src/genome.rs), [controller](../../src/creature_ai.rs), [neural code](../../src/neural.rs), [NEAT](../../src/neat.rs), [lineage](../../src/lineage.rs) and [analytics](../../src/analytics.rs) before using an older plan as a specification.

For a closer look at the origin of an adult body, mate choice, controller inheritance and learning, see [what can evolve](evolution.md). The [first-body data](results.md#when-a-part-exists-but-barely-works) show why the distinction between a gene and a useful trait changes the verdict.

## Which ocean did the result come from?

| Path | Useful evidence | What to hold out |
|---|---|---|
| New Ocean → Volcano → Bay | Product reference. Jointed, real budget, temperature, plankton, mineral split, currents, tide, hereditary cells, colonies, engulfing, rooting and clinging start on. | Sizes, sinking, many forms, clumps and squeezing start off. Other maps can change defaults. A raw `Settings::default()` starts with Chambers. |
| [Generated ocean](../../src/testing.rs) and [life trial](../../src/life_trial.rs) | Desktop systems, explicit flags, one update per tick, pool assertions and detailed records. | A clean shell needs [the full recipe](overnight.md#reproduce-the-short-baseline). Setting `FIRST_SEA` alone leaves most systems off. Rendering, application state and save scheduling differ. |
| [Crowd trial](../../src/crowd_trial.rs) | Controlled load, system timing and a partial fingerprint. | Removes the ledger, sets the animal cap to `usize::MAX` and refills with strangers below the requested number. Even `CROWD=0` changes the cap. Its fingerprint samples a subset and includes transient entity bits. |
| [Swimmer Lab](../../src/lab.rs), [vision experiment](../vision.md) and [CLI ocean](../../experiments/ocean/model.rs) | Mechanics, controller comparisons and fast stress tests under their own assumptions. | Lab population options and CLI generation counts carry no guarantee for the persistent desktop ocean. A lab optics result does not establish camouflage in the main game. |
| [CI](../../.github/workflows/ci.yml) | Format, compiler checks, tests and goldens on push. The scheduled/manual soak guards against gross failures. | The soak starts a seed-2026 fixture with 24 inserted animals and a cap of 150. Ordinary push CI skips this job. Neither is an overnight player session. |

## Findings that should change the next build

### Selection is measurable

- In the [cell chambers](../origins.md#cells-that-eat-cells), working mouths versus equally costly disabled mouths left a higher attachment gene in **19/24** pairs and higher division energy in **21/24**. Mean attachment gene still fell from 0.498 to 0.420. Predators weakened selection against adhesion. Describing this as the spontaneous origin of multicellular animals would mislead.
- In [16 matched no-mate trials](results.md#what-changes-when-inheritance-is-broken), breaking body inheritance lowered excess dominance by **22.1 percentage points**. Breaking brain inheritance lowered it by **11.9 points**. The latter interval nearly touches zero. This supports a role for inherited control but identifies no particular behavior. Fostering can also break well-matched body and controller combinations.
- In eight [full-upkeep Volcano trials](results.md#animals-in-the-volcano), the living population at 60 minutes ranged from **39 to 121**, mean **70.6**, median **3 paying-parent families**. In a different open cohort at 40 minutes, one family held an average **84.8%** versus **51.1%** in the shuffle. These are separate experiments. A large family can contain multiple branches and inherit genes from outside it.

### The diversity problem has a mechanism worth testing

The [family study](../research/families.md#one-way-of-life) reports 90–93% of animal food from cells and plankton and 86–90% of animal time in shallows and kelp across four groups of trials. These energy and occupancy shares come from the study's analysis of logs, beyond the columns in the committed family tables. [Our independent water calculation](results.md#what-the-water-display-would-count) finds 84.2% of production in those two biomes in an animal-free survey. The agreement suggests supply is important. It cannot establish preference without controlling for accessibility and time at risk.

1. **Different fuel can produce the same food.** At vents, 83.2% of new plankton production uses gas, yet both producer pools enter `Plankton::strain` in proportion to abundance. One mouth works in both habitats. A new compound can enrich the map without creating a new feeding strategy.
2. **Stationary filtering has a built-in advantage to investigate.** In [foraging](../../src/sim.rs), relative motion and a size-scaled feeding current both deliver water. [JointedBody::feeding](../../src/jointed.rs) returns 1 without a cilia gene. The [genome](../../src/genome.rs) explicitly describes free mouth flow in that case. Bodies still pay upkeep and feeding is gated. Measure the contribution and marginal cost before assigning a pump price.
3. **More intelligence alone may earn nothing.** Steering by smell met the original bar in 6/8 oceans, then 5/8. Even being told where carcasses were passed in 1/8. [The trial](../research/going-to-food.md) records young and cannot locate the failure between pursuit, arrival, bite and return. Earlier per-second estimates mixed in carcasses. Require `With<Creature>` for living exposure.
4. **More initial variety can be temporary.** The many-forms option raises median effective body bins from **1.77 to 2.61** with ongoing founding. In the independent cutoff cohort it drops from **2.80 to 1.72** against the paired normal starts. One many-forms sea ends with four animals. Compare within each cohort. Seeds differ between cohorts, so the effect of closing recruitment itself is unresolved.
5. **The subsidy is also demographic.** The animal founding roll accelerates fivefold below ten animals, operates below twenty in a biome and draws on an ongoing supply of cells. The configured animal cap is 500. The ordinary cell cap is also 500, with a different allowance for the size experiment. A paid arrival is still a new origin. `CLOSE` suppresses animal founding and new rooting, while cell respawn can continue. It cannot isolate animal recruitment by itself.

### The display and the simulation are telling different stories

![The measured gap between living stock and the formula used by the Plankton overlay](water.svg)

On a kelp tile represented by the survey mean, a player could read 1.269 model units of “plankton” against 0.216 living units. This is a ratio of regional means before color mapping. It is neither a live screenshot nor a 5.88× increase in food consumed. [Inspect the data](water.html) locally or read the [numbers](results.md#what-the-water-display-would-count).

| Readout | Trace in code | First correction |
|---|---|---|
| Food on key 3 | [Layer::value](../../src/ui/layers.rs) reads `tile.nutrients × 100`. In split mode this is the mineral pool. | Label by active rule. Show which organism can use it. |
| Plankton on key 4 | Sums all three entries in `living`. [amount and strain](../../src/plankton.rs) use LIGHT + GAS only. LOOSE may exceed 1. | Route through `amount`, show loose matter separately and define the denominator. |
| Vent gas | Displays sulfide plus methane. Gas-powered plankton can use sulfide and hydrogen. | Keep compounds distinct, show flux only for organisms that actually use each. |
| Brain “Nutrients” | [Channel 16](../../src/creature_ai.rs) samples permitted dissolved food plus living plankton at body position. The [brain panel](../../src/ui/brain.rs) labels it generically. | Show raw input, place, clipping and mouth sample separately. Check slots 19 and 24 for stereo scent. |
| “Grazed” | [Family::diet](../../src/lineage.rs) derives the complement of carrion and hunted food. | Track settled food transfers by source and time. Report a residual for unclassified history. |

### Eight hours remains an open question

The standalone model actually has [15 eight-hour records](results.md#separate-eight-hour-model). At refuge 8 with no new founders, two of three oceans retain descendants, each with one family left, and one goes extinct. With arrivals every ten seconds all three have animals and **none** retains its starting cohort. The best peak generation in the former set is 385. A deep lineage and a complex food web are different achievements.

In the desktop, the required next evidence is simultaneous survival of established branches, distinct net sources of income, reproduction by their offspring, and behavior that still helps after controlling for current, place and ancestry. Count a quiet or extinct world in the denominator. [The overnight protocol](overnight.md) separates those questions from uptime and speed.

## Reproduce this review

Run `python docs/roadmap/recount.py --check`. To inspect the arithmetic use `python docs/roadmap/recount.py`. The source tables are immutable evidence for these conclusions. Archive a new cohort separately and preserve failed attempts. A different checkout may have changed the rules since these measurements.

Earlier design notes remain useful history. In particular [ocean.md](../ocean.md) predates some default changes, [game-design.md](../game-design.md) predates the current wall tools and recap, and the README's v10 paragraph trails [save.rs](../../src/save.rs) at v11. The ground experiment [8e6615b](https://github.com/Gonhog-Creator/EvolutionSim/commit/8e6615b6ab4fa250e8d7e4d5b58bad4514baee58) and [marine snow](../research/marine-snow.md) are outside the inspected main tree. Check ancestry before starting overlapping work.
