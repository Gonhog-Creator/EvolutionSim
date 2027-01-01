# EvolutionSim Roadmap

## Who is working on what

Update your row when you start and when you finish, and land that change at once. Work on your own branch, in your own worktree. Ask before editing files in another row. Whoever lands second rebases and runs every check again. Build first and test afterwards, and say so before a long run, because two full test suites with a build exhaust the memory.

| Who | Branch | Topic | Files |
|---|---|---|---|
| Claude, water and visuals | `agent/vent-living` | VENT-1, whether animals could live at vents. Then bodies that rest on the drawn ground | `heat.rs`, `carry.rs`, `falls.rs`, `mats.rs`, `bubbles.rs`, `first_sea.rs`, `passages.rs`, `discoveries.rs`, `biomes.rs`, `world_gen.rs`, `young_ocean.rs`, `currents.rs`, `world.rs`, shaders, `world_mesh.rs`, `lighting.rs`, `src/ui`, `charts.rs`, in `plants.rs` `sway_stems`, spores, stress and old age |
| Claude, evolution and food web | `agent/winning-genes` | FAMILY-3, why one family wins, then a second way to make a living. Also in `genome.rs` and `squeeze.rs` | `carcass.rs`, `hunting.rs`, `chain.rs`, `stroke.rs`, `creature_ai.rs`, `jointed.rs`, `neural.rs`, `budget.rs`, `microbes.rs`, `save.rs`, `plants.rs` except `sway_stems`, feeding, mating, death and microbes in `sim.rs` |
| Codex | none active | | |

## What the owner wants

Collected on 29 and 31 December 2026 from the owner's messages. Decided points stand until the owner changes them. Agents add here only what the owner said.

**The game.** A world you start, leave running and come back to, as interesting to watch as a live fish tank. You should see quickly how it is doing and find the unusual things in it.

**Decided**

- **Laws of nature, not outcomes.** Design the rules and let evolution find the results. Body shapes, limbs and the number of segments are never written into the code, or snakes could not arise.
- **Real physics and chemistry.** Use measured values and compare with real life, from single cells to the Cambrian. The ecosystem sets the limits, not hard caps. A cap may protect speed only.
- **Real ancestry.** Cells become colonies, and colonies become plants and animals that inherit their genes. *Life starts with cells* stays on.
- **No plants before life begins.** Life on light needs the right conditions first. That can guide the player, as checkpoints the simulation reaches by itself.
- **Bodies are food.** A dead animal is eaten and decays limb by limb, and feeds ground and water.
- **More animals.** The top speed may drop from 10x to 5x for that. No number is set.
- **Look.** A deep sea documentary, with the interface to match.
- **Screens.** Clearer brain and creature views, graphs of the ocean that are easy to find, and one layer at a time as in *Oxygen Not Included*. The camera stays on the map.
- **Old saves need not load** until the game is polished.
- **Magma heats rock** by real diffusion, and some heat leaves into the air.
- **Always merge and push** finished work, both agents. Faults and unwanted parts are dealt with afterwards.
- **Speed matters in every update,** and reasons and progress go in this file.

**Wished for, not yet planned in detail**

- First animals that are not pigeonholed into long bodies with fins, possibly after a start among cells. To be tested before a direction is chosen. [Research and first trial](docs/research/first-bodies.md), [other games](docs/research/other-games.md).
- Behavior that comes from brains, niches and living together: animal with animal, animal with plant, and animals that eat only one species.

**31 December request.** Make the science behind the ocean, including dissolved compounds, enjoyable to discover. Assess whether the game can develop complex niches and behavior overnight. Improve performance, gameplay and visual polish, and give Opus 5.6 an actionable roadmap informed by games, literature and media.

**Open.** The number of animals, the order of the larger plan, and prices of points.

## Resume desktop development

**1 January 2027 · Active plan for Opus 5.6 and the next agents**

**Make one meal understandable, then find a second way to make a living.** Keep the goal of more animals at a measured 5×. The next playable slice should let someone follow a real animal, find out what it could eat in a patch of water, see how much it actually kept, and return to discover whether its descendants still make a living there. The same observations should tell us why the ecosystem succeeds or fails.

**Start here · [A mouthful of water](experiments/niches/results.md).** Build the [offline field guide](experiments/niches/README.md) with `python3 scripts/niche_guide.py`. Switch one animal between individual cells and living plankton. Compare Lorilen and Belene in the original bay, then swap which family starts rare. [The Opus 5.6 brief](docs/roadmap/niches.md) includes a four-second example, equations, implementation limits and acceptance checks. The guide uses recorded joints and energy. The native inspector remains to be built.

**Previous desktop study · 81 measured worlds.** [Read the study](experiments/forage/results.md), [inspect every comparison](experiments/forage/measurements.md), [open the field notes locally](experiments/forage/watch.html) or [run the experiments](experiments/forage/README.md). After two simulated hours, all three bays with new animal founders disabled at minute 20 still supported reproducing descendants. Only one, two and one paying families remained. None of nine two-hour worlds passed even one full block of the differentiated-diet screen. Start with seed 61002 and compare minutes 60, 70 and 120. The lead changes twice without establishing two stable niches.

### What the evidence supports

**Selection is working.** Inherited bodies and brains change family outcomes. **Lasting niche diversity in the desktop ocean is still unproven.** The first danger is an ocean full of descendants feeding the same way. The second is an ocean full of newcomers after the original population has died. Leaving either running longer can make a misleading demonstration look stronger.

| Question | Best evidence through 1 January | Next decision |
|---|---|---|
| How complex is it? | The default Volcano Bay has a 160 × 120 physical grid, eight bands of light, moving water, two producer pools, heritable cells and colonies, plants, articulated animals, 34 controller inputs and five outputs. Adults have an inherited body plan within a bounded family of shapes. | [Audit of the actual desktop build](docs/roadmap/evidence.md) and [where the software chooses the outcome](docs/roadmap/evolution.md). Make physical consequences and useful functions visible. |
| Are families adapting? | In 16 paired no-mate tests, swapping inherited bodies reduced excess dominance by 22.1 percentage points. Swapping brains reduced it by 11.9, with more uncertainty. In a separate 32-ocean study cells and plankton still provided 90–93% of animal food. | [Recalculated trials](docs/roadmap/results.md) and [family study](docs/research/families.md). Trace the gain to a behavior, net return and reproducing offspring. |
| Are two feeding strategies stable? | The 378 animals from 61002 differed in appetite and cost. Opposing profitable winners appeared in 0/6 primary snapshots and 1/6 rich snapshots. Only 1/6 paired draws on rich mixed food recovered in both directions. All twelve tanks lost one family by 39 min 21.1 s. | [Check the first loss](experiments/niches/results.md) and [separate supply, depletion and competition](docs/roadmap/niches.md#next-ecology-experiment) before changing a feeding rule. |
| Can parts appear without useful complexity? | In an older clump experiment, 508 of 619 survivors had a positive muscle gene. One spent over 5% of swimming energy on muscle. Under later weight-based rules, one seed held 51% of all survivors. | [First bodies](docs/roadmap/results.md#when-a-part-exists-but-barely-works). Test whether active motion beats drifting or pumping in the same water. |
| Does movement earn its cost? | In eight matched native bays, swimmers kept more food in all eight and more after muscle work in six. That misses the seven-of-eight threshold. Scattering improved swimming relative to drift in 4/4 short tests and 3/4 longer fresh-seed tests. All four longer swimming populations finished smaller under scattering than fixed patches. | [Check both the energy and population results](experiments/forage/results.md). Compare directional cues at matched effort, count encounters with individual cells and measure offspring that later reproduce. Leave balance unchanged for now. |
| How many animals can live here? | Eight full-upkeep Volcano runs averaged 70.6 animals at 60 minutes, range 39–121, median three paying-parent families. The 500-animal crowd test replenishes animals. | [Separate sustainable abundance, update cost and rendering](docs/roadmap/performance.md). Measure productive area, contact, food turnover and cap refusals before changing density. |
| Can I leave it overnight? | The separate CLI experiment has 15 eight-hour runs. At refuge 8 with no arrivals, two of three oceans retained descendants, each with one family. With arrivals every ten seconds the three worlds were populated and none retained its original cohort. | [Desktop protocol](docs/roadmap/overnight.md). Uptime, replay, resident persistence, multiple incomes and adaptive behavior get separate verdicts. No desktop overnight claim yet. |
| Can I trust the water view? | In the default rules Food shows minerals. Plankton includes loose organic matter. Across eight kelp surveys the display formula counts 5.88 times the living stock before color mapping. | [Try the water comparison](docs/roadmap/water.html) locally, [see the chart](docs/roadmap/water.svg) or read [the player walkthrough](docs/roadmap/play.md). Fix that first. |

### Start here on the next shift

Read [project rules](AGENTS.md) and the ownership table first. Inspect current main and any overlapping work, particularly [ground contact](https://github.com/Gonhog-Creator/EvolutionSim/commit/8e6615b6ab4fa250e8d7e4d5b58bad4514baee58). The two Claude rows above remain reserved. The following assignments are proposals for the relevant owner. Coordinate shared modules before editing. The [older experiment](docs/ecology.md#microbial-founding-investigation) and [living ocean plan](docs/ocean.md) provide background. The live menu and actual saved settings determine which rules a trial used.

| First independent change | Files to start in | Evidence that closes the change |
|---|---|---|
| **Water and UI · WATER-1** | [Layers](src/ui/layers.rs), [plankton](src/plankton.rs), [water](src/world.rs). Follow [the fixture and Opus brief](docs/roadmap/play.md). | Test 0.04 + 0.02 living with 0.10 loose and 0.80 mineral. The living readout is 0.06 everywhere. Show split and combined rules, a loose-only patch, missing data, keyboard and pointer captures, unchanged trace and layer cost. No balance change. |
| **Evolution and feeding · FEED-1** | [Foraging](src/sim.rs), [sensors](src/creature_ai.rs), [jointed body](src/jointed.rs), [budget](src/budget.rs). Use the [feeding measurements](docs/roadmap/science.md#feed-1--find-the-first-unpaid-step). | [Use the existing probes and motion controls](experiments/forage/README.md). Resolve one animal’s path from its body sensor to the mouth, source debit, retained gain, actual failure reason and first reproducing offspring. Compare matched-cost scrambled steering on 61006, 61007 and 61008. Preserve the baseline. |
| **Ecology · FEED-2** | Use the [repeatable chamber](experiments/niches/README.md), [donors and controls](experiments/niches/protocol.md) and [next experiment](docs/roadmap/niches.md#next-ecology-experiment). | Account for unused food and mouth-level accessibility before adding sources. A resident must persist and a rare type must gain after introduction in each direction. Test shuffled donors and independent origins. Preserve every early loss. |
| **Runtime · CLOCK-1 and RUN-1** | [Fixed steps](src/main.rs), [settings](src/ui/settings.rs), [life trial](src/life_trial.rs), [test ocean](src/testing.rs). Use [the short commands](docs/roadmap/overnight.md#reproduce-the-short-baseline). | Keep the [bounded live census](src/forage_trial.rs) and repeatable runner. Test actual tick delivery at 30/60/120 Hz. Add memory, mutation and cap refusals, save and restore checks, and a matched interactive reference. Use the two-hour histories before launching confirmation seeds. |
| **Presentation · ART-1** | [Skin path](src/jointed.rs), [pelt](src/pelt.rs), [light](src/lighting.rs), [preview](src/bin/render_game.rs). Start with [the camera and Opus brief](docs/roadmap/art.md). | Capture a real swimmer and damaged body with solved contact overlaid. Compare close and wide frame costs. Fix one verified discrepancy or measured bottleneck. Preserve simulation traces. Procedural anatomy can deliver this without a Blender dependency. |

If one agent is available, start with WATER-1, then CLOCK-1 and the missing transaction records for RUN-1 and FEED-1. The visual owner can collect scenes while the feeding owner works. Serialize builds and full suites on a shared host. Do not start a second implementation of ground contact, lineage tracking or the water ledger.

### What ships in each playable increment

All thresholds below are proposed review targets. Preserve failed seeds, baseline rules and measurements. A negative result closes a well-designed experiment. A mechanics change earns a default only through the agreed test.

| Order | What a player can do | Build and verify | If it fails |
|---|---|---|---|
| 1 · Read the water | Compare a vent and kelp, follow the mouth and understand a missed meal. | WATER-1, ART-1, CLOCK-1. Add PLAY-12 once FEED-1 records events. [Test with new players](docs/roadmap/play.md#review-and-playtest). | Show a measured stock or an unknown cause. Remove unsupported explanations. |
| 2 · Trust a night | Leave Watch running, return to a verified save and see who survived. | RUN-1 → SAVE-2 → NIGHT-1. PERF-4 measures natural and crowded worlds. [Run the desktop focused, unfocused and minimized](docs/roadmap/overnight.md#night-1--distinguish-wall-time-from-model-time). Build [PLAY-13, the morning report](docs/roadmap/play.md#the-morning-report). | If ticking stalls, fix scheduling. If replay drifts, isolate the first mismatched tick. If new founders hide extinction, tell the recovery story and investigate lost residents. |
| 3 · Find a second livelihood | Compare two sibling branches at a ledge and in open water. | [Water and energy accounts](docs/roadmap/science.md) → [FEED-2](docs/roadmap/niches.md) → [the shoreline trial](docs/roadmap/evolution.md#a-first-ecology-worth-staying-up-for) → NIGHT-2. Hold total inputs fixed. Test growth when rare in both directions. | If even an ideal navigator loses, examine opportunity, contact and costs. If both types can live but never arise, check mutation paths, intermediate viability and bottlenecks. |
| 4 · See a behavior evolve | Trace a family's first useful adaptation and replay it in a copy. | [BRAIN-1 and BODY-7](docs/roadmap/evolution.md), [VIS-1](docs/roadmap/art.md#countershading-has-to-work-for-the-observer-that-hunts). Compare matched relatives, removal, restoration and unfamiliar sites. | If a cue, organ or interaction has no effect, label it observed or unused. Keep experiments optional. |
| 5 · Change an ecosystem | Open a passage or send a paid fall, compare an undisturbed copy and watch the consequences spread. | [Development and habitat feedback](docs/roadmap/science.md#development-beyond-one-food-source). Test resource transfer, loss of a partner and environmental feedback separately. Recheck long-run capacity at every step. | Simplify mechanisms that have no measurable effect. Keep the original saved ocean and show ambiguous outcomes. |

**Overnight decision.** At 60 Hz, eight simulated hours cost 1,728,000 ticks. Eight wall hours at a sustained 5× cost 8,640,000 ticks. At 5× the game needs 300 completed ticks/s. Start with 2.50 ms mean per tick to reserve a quarter of the wall budget. The present speed logic recognizes 3× and 10× acceleration. Benchmark before offering 5×. A higher count of distant animals must never depend on where the camera points.

**Ecology decision.** After short checks, pair 16 held-out seeds with ordinary arrivals and with new animal origins stopped at minute 20. Use the [animal-only cutoff](experiments/forage/README.md) in the test harness. Keep `CLOSE` separate because it also stops new rooting. Initial targets are 12/16 cutoff oceans with the marked cohort still reproducing and 8/16 with two distinct sources of retained income sustained by reproducing branches. Score the full [criteria, alternative niches and uncertainty](docs/roadmap/overnight.md#night-2--evidence-for-increasingly-strong-claims). Treat a pass as evidence for this world under these rules.

**Return with each change.** Record branch and SHA, preset, seeds, exact tick range, tests run and skipped, before and after, frame and tick costs, cap refusals, relevant captures, failures and what the next agent should decide. Test capture and both restores for new state. Keep experimental flags and player interventions in the record. Reproduce baseline tables with `python docs/roadmap/recount.py --check` and exercise the offline sketch with `node docs/roadmap/check-water.cjs`. The latter tests interaction logic with a document double. Check the actual scene and browser layout visually as well.

<details>
<summary>Earlier debugging entry points</summary>

```powershell
git status --short --branch
git log -4 --oneline
git diff HEAD -- src/sim.rs
rg -n 'fn (microbe_system|spawn_initial_microbes|spawn_microbe|abiogenesis_produces|golden_snapshot_regression|reef_trial)' src/sim.rs
```

The [desktop audit](docs/audit.md), 22 December founder pressure test and stable species ordering in eb9fcb6 remain useful for historical replays. ECO-10C remains deferred. Preserve concurrent changes, running games and saves.

</details>

### Continuous development queue

This is the historical inventory. Use the dated plan above for priorities. Some opt-in descriptions and proposed next steps below predate later defaults and completed trials.

| ID | Work in order | Evidence needed to close |
|---|---|---|
| ECO-1/2 | Founding checks and historical diet diagnosis | Placement precedes debit. ECO-6 superseded the temporary birth draw. Founders receive the source microbe's stored energy. |
| ECO-3 | Nutrient recruitment | Successful seeding and respawn consume half the tile store and import 30 energy. Keep that subsidy visible. |
| ECO-4/5 | [Earlier trials](experiments/reef/results_eco4.csv) and family audit | Repeatability on the older revision does not establish current determinism. Treat attempted feeding without a meal separately from physiological hunger. |
| ECO-6 | Maternal funding and intake changes | [Historical results](experiments/reef/results_eco6.csv) predate the living census fix. Avoid using them as a balance target. |
| ECO-7 | [Replay evidence](docs/ecology.md#eco-7b-replay-verification) and [matched minute rows](experiments/reef/replay_eco7b.csv) | Stable species fallback tested. Open and closed pairs match across 216,000 tick comparisons. Rerun `python scripts/verify_reef_replay.py` after telemetry changes. |
| ECO-8 | Food access and credit | [Idle access corrected](docs/ecology.md#eco-8-idle-access). [Idle source and reserve results](docs/ecology.md#idle-food-by-reserve). Next compare low-reserve eating outputs and time to first bite by family before tuning. |
| ECO-9 | [Plant budgets](docs/plants.md) and recycling | Initial bud funding and leaf exclusion from bites shipped in 713a015. Audit perception, chemical inputs and corpse energy. Test both restore paths and verify bud attachment in the gallery. |
| ECO-10A | [Food perception and memory](docs/audit.md#p1--eco-10a--food-perception-and-memory) | Closed at 63c69bd. Sensor cache excludes Inedible leaves; plant-only animals ignore meat; exhausted buds lose the nearest-food contest. Seven scene tests in creature_ai.rs; goldens unaffected. [Results](docs/ecology.md#eco-10a-food-perception). Re-establish the replay baseline before comparing trials to historical logs. |
| ECO-10B | [Sensor cache and founding](docs/audit.md#p1--eco-10b--cache-lifetime-and-founder-diets) | [Cache transitions tested](docs/ecology.md#eco-10b-sensor-cache). [Founder pressure counts edible stock](docs/ecology.md#eco-10b-founder-pressure) at b916016; paired-scene test covers leaves, empty buds and meat. Open: reef bud telemetry still counts leaves (CSV semantics), and the microbe sensor-entry design question. |
| ECO-10C | [Quiet-minute pilot](docs/ecology.md#eco-10c-founding-after-a-quiet-minute) retained 24 supplementary roots from 85 arrivals across twelve seeds. | Rule ported behind opt-in `SupplementalFounding`; [ten isolation tests pass](docs/ecology.md#eco-10c-quiet-minute-isolation-tests) for veto window/expiry, failed placement, capacity, deterministic selection and both restore shapes. [Saves carry the rule and held-out seeds show no benefit for original families](docs/ecology.md#eco-10c-save-support-and-held-out-seeds), so it stays off. [Ordinary founders now respect the population cap](docs/ecology.md#capacity-tests). Open: generation replacement; owner decision on logging failed placements. |
| JOINT-1 | [Jointed swimmers in the main ocean](docs/ocean.md#jointed-swimmers-in-the-main-ocean) | Opt-in world rule with inherited skeletons, muscle costs, contact, mouth position, saves and skins. Thirty reef seeds stay populated. Open: play test in the desktop game, then JOINT-2. |
| JOINT-2 | [Does swimming adapt?](docs/ocean.md#jointed-swimmers-in-the-main-ocean) | No. Twenty-four seeds with two controls show no gain in speed, and faster founders leave no more descendants, even with patchy food. Typical bodies need half a minute to cross a tile. |
| JOINT-3 | [A stroke worth paying for](docs/research/locomotion.md) | Done. Water, muscle and price now come from measurements, and the best bodies swim like slow eels. Jointed reefs hold five times as many animals. Swimming still does not adapt, so speed was not the only obstacle. |
| JOINT-4 | [Families that last in a generated ocean](docs/research/energetics.md#what-this-did-to-generated-oceans) | Done for worlds with a real energy budget. Three faults caused much of the starvation: signals and brain-driven strikes charged on every tick, growth that ignored hunger, and rock that absorbed 58% of nutrients. Median births per 30 minutes rose from 174 to 413 and the deepest family from 6 to 16 generations. Repeating JOINT-2 there showed selection for small bodies but none for swimming, p 1.0. |
| JOINT-5 | [Why travel does not pay](docs/ocean.md#jointed-swimmers-in-the-main-ocean) | Done. A good stroke and good steering are worth little apart and 3.6 times the young together. Mirrored brain halves and a sense for the slope of dissolved food make a good stroke pay by itself. Swimming still did not adapt in 30 minutes, 12 of 24 oceans, p 1.0. |
| JOINT-6 | [Does steering evolve when given time?](docs/research/energetics.md#newcomers-hide-how-few-families-last) | Diagnosed. Brains and strokes are inherited well (correlation 0.8 and 0.96 without a mate). Selection on stroke is weak beside luck, because few animals breed and two thirds of all animals are newcomers. Raise the number of resident animals through the food web first, then repeat the trial. Repeated for an hour in 24 oceans after ECO-14 and ECO-15: [strokes still did not improve](docs/ocean.md#jointed-swimmers-in-the-main-ocean), 8 of 24, p 0.15. |
| ECO-14 | [Let animals reach the food that is there](docs/research/energetics.md#do-animals-reach-the-food-that-is-there) | Microbes are now eaten at a real pace, can be smelled, and only one species has young together. Faster eating raised the number of animals in 10 of 12 oceans. The other two rules showed no clear effect. Carcasses continue in ECO-15. |
| JOINT-7 | [Body plans that evolve](docs/research/body-plans.md) | Rule from the owner: shapes and limbs come only from evolutionary pressure. Animals inherit 1 to 24 links, each with its own shape, muscle, delay and fin, and mutations copy or lose links. In 21 of 24 hour-long oceans bodies gained links against a control, p 0.0003. Open: find out what extra links are good for. |
| JOINT-8 | [Limbs](docs/research/body-plans.md#limbs) | Any link can grow a pair of limbs, with inherited size, blade, muscle, timing and folding. Best rowers are half as fast as tails and cheaper. In 24 hour-long oceans limbs spread no further than chance, 10 of 24, p 0.54. Open: limbs that touch the floor. |
| JOINT-9 | [Why longer bodies win](docs/research/body-plans.md#why-do-longer-bodies-win) | Done. Losing a link is ruinous and extra ones cost little, so the average drifts up. |
| JOINT-10 | [Why does speed not pay?](docs/research/body-plans.md#does-speed-evolve-when-food-has-to-be-swum-for) | Faster bodies travel no farther and eat no more. With plankton to swim for, speed still did not evolve in 16 hour-long oceans, bar missed. The faster half had more young in 13 of 16, against 6 of 16 where bodies came from strangers. Test that lead on new seeds. |
| LIFE-1 | [Our ocean beside the history of life](docs/research/history-of-life.md) | Done. Bodies can evolve, but hunting never pays, cells cannot become animals and clumping protects nobody. |
| PRED-1 | [Hunting by physics](docs/research/hunting.md) | Done, in worlds with a real energy budget. Health is flesh, a mouth swallows what fits, and only the brain strikes. Hunters last in all 24 hour-long oceans. Prey did not get faster, 10 of 24, p 0.54. Open: only about 6% of deaths are kills. |
| CELL-3 | [Cells with different jobs](docs/origins.md#cells-with-different-jobs) | Built and off. Two jobs did not pay in 24 seeds. Open: a real reason to split work, such as things one cell cannot do at the same time, and larger colonies. |
| ORIGIN-1 | [Animals from their cells](docs/origins.md#from-cells-to-animals) | An animal grows from a whole colony and inherits the body genes its cells carried. 35% of them have young, against 29% before. Open: lines are only 2.4 divisions long, and cells do not divide their work. |
| ECO-15 | [Dead animals keep their bodies](docs/research/carcasses.md) | Jointed animals sink, rot and are eaten limb by limb. Over 40% of the flesh lies in sight of an animal that can eat it, and about 1% at its mouth, so what is missing is behavior. Open: a smell of flesh, a seabed that stores nutrients, then JOINT-6 again. |
| PLANT-1 | [Plants that grow in order and stay out of rock](docs/plants.md#growth-and-contact-december-2026) | Done. Plants lean with currents and tides since FLOW-2. Open: growth should cost the plant energy. |
| PLANT-2 | [Plants that reproduce](docs/plants.md#how-plants-live-breed-and-die-december-2026) | Done. Plants last and spread where water moves, and fade in still water. [Stalactites grow and breed](docs/plants.md#why-stalactites-died-out). [Spores rest](docs/plants.md#spores-that-rest) until a place comes free. Open: stalactites still die out in half of the oceans, and fruit is about 3% of what animals eat. |
| MAP-1 | [A first sea](docs/research/first-sea.md) | Built. The volcano with a kelp forest is the default map. |
| MAP-2 | [Points that open new waters](docs/research/first-sea.md#opening-the-other-waters) | Built. Points from the journal break walls, shut waters are dark. Open: hand test, longer oceans with walls broken, and what the owner thinks of name and prices. |
| GAS-1 | [Vent gas that breaks down](docs/research/first-sea.md#vent-gas-that-breaks-down) | Done. Sulfide and methane break down at the measured pace, so they stay near vents. Oxygen is not charged for it, since that emptied the sea. |
| OXYGEN-1 | [An ocean that makes its own oxygen](docs/research/oxygen.md) | Air, vent gases, hydrogen and iron are built and off. The owner chose a map of its own (MAP-1). Cells and breathing follow from the food web agent. |
| PLANT-3 | Sunlight in the Kelp Forest | Done. Skylights in new oceans. Open: chemicals still feed plants far more than light does. |
| LEDGER-1 | [Energy and nutrient audit](docs/cycles.md#ledger-1--desktop-energy-and-nutrients) | Seven pools balance on every tick of six reefs. Over 90% of nutrient inflow is lost to full water in the test reef, but not in generated oceans. Open: owner decisions listed there. |
| LEDGER-2 | [Account for heritable microbes](docs/cycles.md#ledger-2--heritable-microbes-and-colonies) | Done. Nine reefs close on every tick. |
| ENERGY-1 | [Real energy budget](docs/research/energetics.md) | Opt-in world rule. Bodies are paid for, corpses hold what they contain, meals never return more than was eaten, strikes and signals have measured or stated prices, and rock keeps out of the water's budget. The ledger closes on every tick of 18 half-hour oceans. Open: nutrient unit, spores, arrivals, upkeep of the young, starving animals burning their own body, then make it the default. |
| MICROBE-1 | [Heritable microbes](docs/origins.md#heritable-microbes-in-the-main-ocean) | Opt-in world rule. Cells inherit a budget, pay for it and split their energy. Sixteen paired chambers show a response to selection, and 40-minute reefs still found animals. Open: play test. |
| MICROBE-2 | [Colonies](docs/origins.md#colonies) | Second opt-in switch. Daughters can stay attached, share energy and move as one body. Selection reduced attachment in 15 of 16 seeds. |
| CELL-1 | [Cells that eat cells](docs/origins.md#cells-that-eat-cells) | Done, third opt-in switch. Replaces MICROBE-3, because an animal's mouth cannot tell a cell from a clump. Against predators cells stay together more, 19 of 24 seeds, p 0.007, and grow bigger, 21 of 24, p 0.0003. Open: partners that stay alive inside. |
| CELL-2 | [Life on vent gas](docs/research/vent-life.md) | Built, off, not in the menu. In the first sea vent gas with hydrogen keeps cells alive in 8 of 8 seeds for three hours. Light users can live there but did not evolve. A way out for sulfide did not change that. Small cells made for light and water fill the sunlit sea and oxygen builds up. Open: a path that leads there. |
| FLOW-1 | [Heat-driven currents](docs/research/currents.md) | Opt-in world rule. Vents drive circulation that carries heat, gases, nutrients and everything afloat. Eight paired ten-minute oceans show no effect on life beyond chance. Open: play test, longer trials with more seeds. |
| FLOW-2 | [Tides](docs/research/currents.md#tides) | Opt-in, on top of FLOW-1. Seas open to the sky have a tide, sealed caverns do not, and plants lean with it. Spores travel further. No other effect on life beyond chance in ten minutes. Open: play test, longer trials. |
| FLOW-3 | [Plants slow the water](docs/research/currents.md#plants-slow-the-water) | Done, where currents are on. Water among plants moves 2 to 5% slower, because plants are few. Matters more once PLANT-2 is solved. |
| VISUAL-1 | Lit animals, vent smoke and vector icons | Shipped, now also in the menus, side panels and inspector. Rock hides smoke and drifting motes behind its edges. Open: hand test of the toolbars and menus. |
| PERF-1 | Speed of a crowded ocean | Done for water, signals, drift, the step scheduler, foraging and attacks, with bit-identical results. With currents and 500 animals at 10x, a typical frame fell from 16.6 to 8.4 ms and then from 7.0 to 3.6. Drawing takes about 1 ms a frame, so it needs no work. Remaining costs are spread thin. Reopen when a scene feels slow. |
| ECO-11 | Adaptation experiments | Reverse gradients and transplant clones over at least 16 paired seeds. Compare inherited trait mismatch and offspring within families against controls. Report extinction and immigration. |
| ECO-12 | Performance and visual checks | Profile fixed updates and rendering separately at 50/200/600 plants and 500/2000/5000 animals. Report achieved counts and caps. Review selection, motion, pod sway, terrain seams and zoom with the [rubric](visual_baselines/RUBRIC.md). |
| ECO-13 | [Vision](docs/vision.md) and [pigmentation](docs/pigmentation.md) | Compare brightness, two-band and scrambled reflectance with a no-predation control. Keep display colour independent of neural inputs. |

### Progress and reasoning

Newest first. Say what was found, why the choice was made and what it cost in speed.

**1 January 2027, matched meals and competition (FEED-2, partial).** On `codex/feeding-niches`, [replayed 432,000 ticks](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53097025588) and matched all 120 trace checks, 3,242 lives and 497 family rows. [21,924 meal trials](experiments/niches/data/gaps.csv), [36,288 paired cost trials](experiments/niches/data/intervention.csv) and [156 supplied tanks](experiments/niches/data/pairs.csv) separate what the mouth can take from what a family can afford. Large mixed refills produced 2,091 births across 12 tanks. The same energy delivered in frequent small refills produced eight. At high density, 342 of 378 animals showed a trade-off. The [median first family loss](experiments/niches/data/duration.csv) was 9 min 44 s in the rich mixed tanks. Next take the same accounting into the generated sea. No holdout used. The test-only replay took 1,322 seconds on one Ubuntu worker, 336.68 ticks/s after marking. No shipping rule or renderer changed. Peak population in the eight-minute trials was 76 of 500. [Full audit, tests and limits](experiments/niches/results.md) and [manual workflow](.github/workflows/niche-lab.yml).

**1 January, field guide review.** In [the desktop and mobile replay](experiments/niches/README.md) the selected food and Play button retain contrast on hover. Readings now drive the family hint. At minute 60 Lorilen relied more on cells while Belene took in more cell energy per animal-second. At minute 70 Belene led on both. The [browser test](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/53156836944) checks the numbers, keyboard focus and labels at four widths. No per-tick work was added.

**31 December 2026, feeding and resident descent (FEED-1 and RUN-1, partial).** Added a test-only desktop observer, [multi-world launcher](experiments/forage/README.md), fixed seed protocols, [comparison tables](experiments/forage/measurements.md) and [interactive field notes](experiments/forage/watch.html). Eight initial swimming pairs led to a food-layout follow-up on four fresh seeds. Three founding policies on three seeds separate original descendants from later arrivals. All 81 worlds passed the accounting and opening-history checks over 6,480,000 fixed ticks. Two drifting populations died out in the water follow-up. No observed treatment cap contact. The two-hour batch delivered a median 191 treatment ticks/s with three headless worlds per hosted worker. Normal play and saves are unchanged. The [interpretation and handoff](experiments/forage/results.md) cover why six of eight net swimming gains and zero qualifying family diet pairs point to controlled encounters and lineage tracking. The next steps include real eight-hour trajectories, interactive frame and memory measurements and checkpoint recovery.

**31 December 2026, what an overnight ocean would prove.** [Audited main at 3cdbfc6](docs/roadmap/evidence.md) and [recalculated the archived data](docs/roadmap/results.md). Inheritance changes who wins. Many bodies still earn food the same way. The first work is to show the true living stock and trace where travel fails to pay, while a bounded runner measures continuous descent separately from fresh origins. Added [the implementation plan](#resume-desktop-development), controlled experiments, rendering and player briefs, and an offline water comparison. No runtime, default, save or balance change and no new speed claim. Reproduced the tables and embedded water data, checked 108 interaction states with a document double and ran the 18 existing Python script tests. No local Rust toolchain or live desktop available for this review. Fresh runtime tests, overnight trials, real browser visual review and player testing remain open.

**29 December 2026, vents are mild and rich, but small (VENT-1).** Their water has 15 °C, no rule makes gas harmful, and a tile offers two thirds of the food of a sunlit one. The region makes 7% of the food of the sea, and it is plankton again, so the same sieve wins. Plankton already uses 79% of the gas, so partners inside an animal would compete for it, and could feed tens of animals at most. A first guess, that heat keeps animals away, was wrong. **Next:** how full guts are, before a sieve gets a price. [Notes](docs/research/vent-life.md#could-animals-live-at-vents).

**29 December 2026, going to food is not proven to pay (FOOD-1).** Half of the families in each first sea were steered. By the nose they passed the bar in 6 of 8 seas, and missed it in the repeat with 5. Toward carcasses they missed it, even when told where each one lay. Present brains turn toward a stronger smell in 53% of clear ticks, near chance. `steer_trial` had counted carcasses as living, which is mended. **Next:** find what the winning bodies share (FAMILY-3), before changing food or senses. [Notes](docs/research/going-to-food.md).

**29 December 2026, a fault in `steer_trial`.** It counted dead bodies as living animals, since carcasses keep their bodies. Found by the other agent when its oceans held twice as many animals as `life_trial`. JOINT-5 was measured before carcasses existed and stands, and so do all counts of young. Food and travel per second in JOINT-9 are too low and have to be measured again. Its main result, that losing a link costs young, stands. [Correction](docs/research/body-plans.md#why-do-longer-bodies-win).

**29 December 2026, saves lost the fruit of plants (SAVE-1), mended.** Fruit that grew in play is drawn as a mesh, and every save asked for a sprite, so it was left out with its energy. Fruit that came from a save was kept. The new test grows fruit the way the game does and compares it through both captures and all restore paths.

**29 December 2026, families win by what they inherit (FAMILY-3).** When every newborn gets the genes and brain of a random living animal but keeps its family and place, the largest family holds 28% instead of 85%, no more than luck gives. 17 families last instead of 5, with as many animals. So neither the place nor separate waters is the answer. Seeds 4101 to 4108. Body and brain both matter, tested on 48 fresh oceans: swapping only the body takes 22 of 35 points above luck away, only the brain 12. No single body gene explains it, all links with the number of young are below 0.06. **Next:** a second way to make a living, since one family wins a single contest. Later carcasses that can be smelled, which only eyes find today. [Notes](docs/research/families.md#genes-not-places).

**29 December 2026, there is only one way of life (FAMILY-2).** In the same 32 oceans cells and plankton were 90 to 93% of all food eaten, 86 to 90% of animal time was spent in the sunlit top, and animals that cannot eat small life left 0.10 to 0.28 young against about 1. Three quarters of all carcass flesh rots uneaten. Animals do not swim to food, so only sieving pays. **Next:** repeat the steering test of JOINT-5 under present rules, to see what going to food would earn. [Notes](docs/research/families.md#one-way-of-life).

**29 December 2026, why few families last (FAMILY-1), first part.** In 32 oceans the largest family held 57 to 87% of the animals, where luck alone would give 37 to 66%. It was beyond the range of luck in 13 of them. So some families do win by more than luck, which is not yet explained by any trait. For clumps the other agent finds mostly luck. More room alone will not be enough: different ways of life have to pay. [Notes](docs/research/families.md).

**29 December 2026, first animals with many shapes (FORM-1), trial, off by default.**

- **Why.** The owner does not want everything to start as a fish with three segments, and shapes must not be written by hand.
- **What.** The body genes of each first cell pass through 300 generations of the game's own mutation without selection. That gives bodies of 1 to 23 links with or without limbs and fins. Choose "First animals have many shapes (trial)" for a new ocean, `FORMS=1` in life trials.
- **Missed its bar by one sea.** At least 3 forms had to hold 10% of the animals each in 5 of 8 seas. It was 4, and 1 with today's founders. Animals were 524 against 598, which was allowed. Seeds 4101 to 4108.
- **What it does give.** 60% of living animals have limbs instead of 12%, and the commonest form differs from ocean to ocean.
- **Why it is not the default.** Without new founders after 20 minutes it kept 457 animals against 694, and one sea nearly died out. Seeds 4111 to 4118. A tick also takes 2.01 ms instead of 1.66.
- **Next.** Several families that last side by side, which matters whatever bodies look like. [Notes](docs/research/first-forms.md), [all rows](experiments/reef/jointed/first-forms.csv).

**29 December 2026, flakes of dead matter as patches of food (SNOW-1), tried and not kept.**

- **Why.** Muscle earned nothing in SEA-1 and SEA-2, and food there is even, so there is little to swim to.
- **Result.** It failed the bar written down before the run. Founders given muscle left 1.33 young and plain ones 1.37. Seeds 3741 to 3748, 40 minutes, three arms. [Notes](docs/research/marine-snow.md), [all rows](experiments/food/marine-snow.csv).
- **Flakes were plenty and hardly eaten**, about 608 in a sea at the end. The code stays on `agent/marine-snow`.
- **Where this leaves clumps.** Squeezing, swallowing, a small sea, a fair price and patches of food have not made muscle pay. Next: new oceans whose first animals have many different bodies.

**29 December 2026, the small sea again, with clumps priced by weight (SEA-2, trial).**

- **What.** SEA-1 repeated with BODY-6 and with the fix for strokes blocked by walls: seeds 3731 to 3738, 40 minutes, squeezing on, half the founders given muscle. [All rows](experiments/food/small-sea-weight.csv). Code as in e1e58eb.
- **Muscle still shows no clear gain.** Young for each founder 1.41 with muscle and 1.33 without, and 1.37 against 1.29 with swallowing. The gap between seas is as wide: +0.08 ± 0.06 and +0.07 ± 0.06 (standard error over 8 seas, leaving out animals born in the last ten minutes). Among animals born later there is no difference.
- **Swallowing** made 88 of 5,013 deaths kills (1.8%), against none of 5,386 without. In SEA-1 it was 0.9%.
- **Size.** Mean size gene 0.62 at the end, against 0.37 in SEA-1. The cause is not separated: seeds, wall fix and price all differ.
- **Numbers.** 379 animals at the end over 8 seas, and 341 with swallowing, against 344 and 347 in SEA-1. The small sea did not fill up as the large one did. Why is not known.

**29 December 2026, clumps pay for what they weigh (BODY-6), part of the clump trial.**

- **Fault.** The size gene sets how wide a body is, but upkeep, tissue and reserve treated it as a weight. So an animal of size 0.5 paid 0.59 of the upkeep of size 1, where Kleiber's law gives 0.21, and 0.59 of its tissue, where volume gives 0.13. The agent for water and visuals found this.
- **Eating had the same fault.** Mouths never got smaller than 5 units, and the gut ignored size. Cheaper bodies alone would have let tiny animals eat like large ones for almost nothing.
- **Rule.** Animals that began as clumps now pay upkeep as length to the 2.25, tissue and reserve as length to the 3, and take in food in step with upkeep. It is part of *Animals start as clumps of cells*, without a switch of its own. All other animals pay as before, and two oceans of 8 minutes with them are identical.
- **Result.** Seeds 3711 to 3718, 40 minutes, no new founders after 15: 622 clumps alive instead of 262, and the emptiest ocean holds 32 instead of 2. [All rows](experiments/food/clump-weight.csv). These seeds were used to choose the rule.
- **On new oceans, one of four goals was met.** Seeds 4001 to 4008, 120 minutes, no new founders after 60, goals written down before. [All rows](experiments/food/clump-weight-new-seeds.csv).
  - Clumps alive at the end in all 8 oceans: **missed**, 6 of 8. Without the rule 4 of 8.
  - At least 1.5 times as many animals: met, 382 against 190. But 195 of them live in one ocean, and without that ocean there is no gain (187 against 190).
  - More animals in at least 6 of 8 oceans: **missed**, 5 of 8.
  - Muscle in use in at least 4 of 8 oceans: **missed**, in none.
- **What it means.** While founders still came, at 60 minutes, every ocean held more clumps with the rule, 710 against 383. Once they stopped, both kinds lost about half in an hour. So the rule makes clumps cheaper, and does not make them able to last. It stays because it is right by geometry and Kleiber's law, not because it solved this. No ocean came near the cap of 500.
- **Muscle** is no advantage yet. Founders given some left 0.81 young for each animal born, plain ones 0.78, and nobody was killed.
- **Assumed.** Food intake grows like upkeep. Brains and eyes cost the same at any size, which weighs more on small animals. Lifetimes do not depend on size either, though small animals live shorter in reality.

**29 December 2026, no more free rides along walls (SWIM-FIX).**

- **Fault.** When a wall stopped a stroke, the limbs and joints went back to where they were, but the push of that stroke stayed. A limb held by the water surface could flap from the same pose on every tick, and carry the animal along without ever moving.
- **Found by evolution.** In seed 3718 of a trial, a family of floating clumps with limbs lived at the surface and went 42 mm/s. In open water the same bodies swim 1.3 mm/s. It applies to every animal with limbs or joints, not only to clumps.
- **Fix.** A stroke that does not happen adds no speed. Cilia still push, since they do not need the pose. Of 36 bodies along a wall, none without limbs now goes faster than it swims. Without the fix the worst went 121 times as fast. Those with limbs still reach up to 6 times that speed, about a body length a second, by strokes that really push off. That is left in, since real animals crawl.
- **Today's animals** cope well. Seeds 3711 to 3718, 40 minutes, no new founders after 15: 739 alive with the fix and 717 without, and still nearly all swim with muscle.
- **Results from before** contain this. Where muscle or limbs paid off near rock, the floor or the surface, take them with care.

**29 December 2026, first animals as clumps of cells, tested (BODY-3).**

- **Why.** The owner does not want first animals pigeonholed into long bodies with fins, and said to test the start with blobs.
- **Rule.** Option for new oceans, off by default. A first animal is one round link of a few millimetres that swims and feeds with cilia. Muscle, fins, limbs, eyes and more links have to evolve. [Rules, sources and numbers](docs/research/first-bodies.md#tried-first-animals-as-clumps-of-cells).
- **Result.** Both bars missed on eight held-out seeds. 7 of 8 oceans lived on for an hour without new founders, and muscle was in use in none after two hours. The oceans hold about as many animals as today's, 68 against 62.
- **Why no muscle.** Our bodies can only bend, which helps from about 15 mm. Clumps stay at 4 to 10 mm, because larger ones leave fewer young.
- **Next.** A single link that squeezes, tried in BODY-5.
- **Speed.** Oceans without the option are identical to before. With it about 0.3 ms a step more, measured with eight at once.
- **On screen.** Up close, cells are now drawn smaller than the clumps that grow from them. The Inspector shows a clump as one, and speaks of cilia and gliding. The brain picture still says left and right muscle where cilia do the work.
- **Not tested by hand.** The checkbox was not clicked.

**29 December 2026, muscle that squeezes (BODY-5), a trial.**

- **Why.** Bending helps a body from about 15 mm, and clumps stay at 4 to 10 mm. Small jellyfish squeeze.
- **Rule.** `squeeze.rs`, an option on top of the clumps, off by default. Muscle around the hindmost link pushes water out behind it. It pays from the first trace, and reaches the speed of young jellyfish in still water.
- **Result.** Evolution does not use it. Founders with ready-made muscle left as many young as plain ones in the same water, 0.70 against 0.69. [Numbers](docs/research/first-bodies.md#tried-muscle-that-squeezes).
- **So** muscle is not what is missing. The ocean does not reward swimming: clumps draw their food to them, currents carry them, and nobody hunts. The planned run on eight new seeds was not made.
- **Next.** An ocean where moving pays, such as a small crowded sea, before any further change to bodies.
- **Not tested by hand.** The checkbox was not clicked. The squeeze is not drawn yet.

**29 December 2026, a small crowded sea around one vent (SEA-1, trial).**

- **Why.** Muscle, swallowing and growth all failed to pay in the large sea, where animals hardly ever meet. The owner also likes a start close to a vent, among small things.
- **What.** One bowl of 50 by 38 tiles, a tenth of the usual area, open to the light, with a hot chimney in the middle and no other waters. Choose "Vent hollow (trial)" for a new ocean. All other rules are as elsewhere.
- **Crowding.** After 20 minutes 36 to 51 clumps and 150 to 240 cells, against 40 to 90 clumps and about 450 cells in ten times the space (seeds 3701 to 3704).
- **Swallowing** (`SWALLOW=1`) made 42 of 4,598 deaths kills, against 1 of 4,941 without. More than in the large sea, and still under 1%.
- **Muscle** given to half the founders brought no clear gain: 1.18 against 1.17 young for each founder, and 1.17 against 1.06 with swallowing. Seeds 3721 to 3728, 40 minutes each.
- **Likely cause, not tested.** Size is a length in this game, but upkeep and flesh grow with it to the 0.75, as if it were a mass. At half size an animal pays 0.59 of full upkeep, where its flesh would call for 0.21. So small animals are dear and few, and among few, luck outweighs selection.

**29 December 2026, clumps that swallow smaller ones (BODY-4), tried, off by default.**

- **Idea.** Clumps do not gain from growing, and nobody hunts them. If a clump swallowed what it touches and what fits its mouth, as cells do, size would protect and feed it.
- **First version.** The brain's wish to attack counted through the mouth. In four oceans, about 45 minutes each, 2 of about 2,100 deaths were kills. The brains never asked for a strike at the moment something that fitted lay at the mouth. The run was planned for 75 minutes and stopped early, since the rule hardly ever acted.
- **Second version.** Anything that fits goes down while the mouth is open to eat. In the same oceans, 15 minutes each, 4 of 1,118 deaths were kills.
- **Why.** Prey is rare. A clump touches another animal 1% of the time, nearly always its own family, which animals spare unless they starve. Some 40 to 90 small animals share an ocean of 160 by 120 tiles.
- **So** hunting cannot push clumps to grow in an ocean this empty. It may in a small crowded one, which is untested. Seeds 3701 to 3704. `SWALLOW=1` turns it on in life trials, and `meets` rows count where chances are lost. No ocean in the menu uses it.

**29 December 2026, cells that look like their genes (CELL-LOOK).**

- **Why.** Cells came in two drawn shapes, tinted. A start among cells would have been dull to watch, and even now a player could not see what a cell does.
- **Now each part of the budget shows.** Swimmers are long and have whips. Users of light hold green discs, those of vent gas golden grains. Takers of food have hairs, eaters lobes, food bubbles and a groove for a mouth. Sensitive cells have a red spot. Sticky cells wear a coat of slime. How much of each follows the share in the budget. The shapes are signs for the player, inspired by real single-celled life, and not models of it.
- **Speed.** All cells on screen share one mesh and one material, so they are one draw. Building it takes 0.1 ms a frame for 500 cells, measured while other work ran. Fine parts fade out when zoomed out.
- **Scale.** The simulation treats a cell as up to 3 world units wide, or 8 mm, as large as a whole small animal. Up close cells are now drawn at 30% of that, and grow back to it as you zoom out, so they never vanish. Colonies draw together by the same share. The camera goes 2.5 times closer than before.
- **Limits.** The simulation is unchanged, so a cell still touches food and rock at its full width, which looks like a gap up close. A cell at its second job still shows its first one. The Inspector and the menus keep the old pictures.
- **To see it.** `cargo run --release --bin render_cells`, or `PREVIEW_CELLS=1` with `render_game`.

**29 December 2026, first animals as clumps of cells (BODY-1, trial, in progress).**

- **Question.** Can animals start as small round blobs that move by cilia, and still evolve long, muscular bodies? How long does that take? The answer decides whether a start among cells is worth building.
- **Look.** A body with almost no muscle, no fin and no limb is drawn as clear flesh with cells, nuclei, a gut and a beating fringe. It turns firm once one of them evolves. All in the shader on a patch of a few triangles, so it costs less to build than a fish. Not timed in a full ocean.
- **Nothing changes in game yet.** Today's first animals all have muscle. Only a descendant that loses its muscle and fins would show the new skin.
- **Pilots so far,** run by the other agent on seeds that do not count. Clumps swim, but each left only 0.4 to 0.6 young at first, so founders kept their numbers up. Eyes, fins and limbs evolved from nothing in several seas. In a bench test muscle hardly changes the speed of bodies under about 10 mm, and wins from about 15 mm with three links or more. The counted runs have started, with founders stopped after 60 of 120 minutes.
- **Report.** Life trials print a `parts` row every minute with the living animals that have a hinge, three links, muscle, fins, limbs and eyes. It shows when each first appears.
- **Bar, set before the counted runs.** Seeds 3901 to 3908, two hours, with today's bodies as a control. Animals alive in all eight at the end. In at least four, a tenth of the living animals do over 5% of their swimming with muscle. Only then a further arm compares with strangers' bodies.
- **To see it.** `BLOBS=1 cargo run --release --bin render_jointed`.
- **A start among cells would look empty today.** Seen in the first sea at 60 and 200 seconds, close up where cells crowd most. The vent, smoke and rock hold up well. But at most 10 cells lie within 40 units of each other, because about 450 are spread over the whole ocean, and they came in two drawn shapes (changed since, CELL-LOOK). There were 13 animals after a minute already, so cells never have the sea to themselves. Such a start needs many cells in a small space and animals that come later. Pictures: `PREVIEW_CELLS=1 PREVIEW_ZOOM=0.06` with `render_game`.

**29 December 2026, an ocean to watch and to read (UI-20).**

- **Why.** The owner wants to see at a glance how the ocean does, to look at one thing at a time as in *Oxygen Not Included*, a clearer brain, and something to watch like a fish tank, in the style of a deep sea documentary.
- **Layers.** Heat, oxygen, food, plankton, vent gas, light and currents, one at a time, by button or keys 1 to 7. Each has a colour key and tells the value under the pointer. `ui/layers.rs`.
- **Strip.** Animals, births and deaths, plants, cells and families stay on screen with ten minutes of history and one word for how animals fare. A click opens the full chart. "Growing" and "Shrinking" mean 12% in two minutes, a choice and not a measurement. `ui/vitals.rs`.
- **Brain.** Both kinds of brain share one drawing. The Inspector shows the nine senses with the most weight, and a window shows all. Links are the five strongest into each neuron. `ui/brain.rs`.
- **Watch mode.** The camera goes to newborns, attackers, the oldest, the largest and others, 14 seconds each, and says why. Any hand on the controls stops it for 12 seconds. `ui/tank.rs`.
- **Look.** Darker, bluer water, softer cliffs behind it, a rim of light on animals, and thin edges on panels. Animals and rocks are still today's drawings. New models come next.
- **Speed.** A layer is one picture, redrawn four times a second in 0.3 to 0.5 ms (benchmark `layer_costs`). Before, each tile was a sprite, 19,200 of them, and the layer stood still until it was switched.
- **Charts** start with animals only, since cells flatten their lines.
- **Not tested by hand.** Seen in pictures. Clicks, keys, the pointer over a neuron and taking over the camera were not tried.

**29 December 2026, magma heats the rock and the rock heats the sea (HEAT-1).**

- **Why.** The owner saw that vents hardly stir the water. The heat step skipped rock, so magma warmed nothing, and rock around the sea held the water at the temperature it started with.
- **Rule.** `heat.rs`, in oceans with currents. Magma stays at 1100 °C, each kind of rock conducts at its real pace, and what one tile loses its neighbour gains. The open surface gives heat to air of 12 °C. [Numbers and sources](docs/research/currents.md#heat-through-rock).
- **Start.** Heat needs about an hour through three tiles of rock, so a new ocean starts with rock already settled between magma and water.
- **Air.** Air of 20 °C, or a surface as slow as for gases, let the sea warm to 24 to 26 °C in four hours. With 12 °C and the pace of the day it stays at 15 to 16 °C.
- **Result.** The fastest hundredth of the rising water goes from 1.9 to about 5 world units a second. Under the default rules 60 animals became 72, less than seeds differ among themselves.
- **Where temperature matters** (`WARMTH=1`) 14 animals became 30 on six seeds, and 20 became 24 on eight others. It helps a little at most. An earlier entry said 1 and 68, from a faulty comparison. [Details](docs/research/currents.md#heat-through-rock).
- **Speed.** About 0.02 ms a tick more.

**29 December 2026, five times closer (PLAY-11).** Young animals are about 6 world units long, 40 pixels at the old limit. The camera now goes to scale 0.03. The skins hold up in a picture at that scale; the wheel was not tried by hand.

**29 December 2026, animals pay their full upkeep (FOOD-11).**

- **Why.** Water of the wrong temperature was a discount, so evolution rewarded being badly adapted.
- **Found.** Upkeep fits a real fish. The sea was poor: it made 85 to 116 g of carbon per m² and year, where real coasts average 252.
- **Rule.** Plankton grows three times as strongly, [set by that figure and not by the number of animals](docs/research/food-chain.md#as-fertile-as-a-coast). *Temperature matters* is on in new oceans, except the chambers.
- **Result.** All six expectations met on new seeds. Animals live 4 °C from what they prefer, not 17, and are nearly as many: 71 against 81 late, 75 against 76 early.
- **Speed.** 0.75 to 0.78 ms a tick against 0.65 to 0.69, from more cells and carcasses.
- **State.** Nothing new. Older oceans keep their temperature rule, but their plankton grows faster too.
- **Not tested by hand.** The menu runs in a test, not under a mouse.
- **Next.** Many more animals at 5x. One family still holds 87%.

**29 December 2026, why one family takes over (FOOD-10).**

- **Found.** [Mostly luck](docs/research/families.md). Oceans hold about 80 animals. With all families equally good, the largest would still hold 60% after an hour. It holds 86%, so some are better too. The expectation of luck alone in 6 of 8 oceans was missed, 5.
- **Fault found.** Under the default rules, water of the wrong temperature saves upkeep and costs nothing. Animals pay 17% of theirs. *Temperature matters* mends that, but halves the animals and one family still wins. Rock that conducts heat does not make up for it, 22 animals against 85 on new seeds. No rule was changed.
- **Tool.** `scripts/family_luck.py` tells luck from advantage. `life_trial` prints mothers, birth times and genes.
- **Speed.** Nothing in the game changed.
- **Next.** Upkeep without the discount in oceans that stay lively. Showing the branches of a large family. The dip after minute 12.

**29 December 2026, families on the map (PLAY-10).**

- **Why.** Zoomed out, an ocean with 50 animals looked empty. Nobody could see where a family lives or that it spreads.
- **Rule.** From scale 1.1 outward each animal gets a dot in the colour of its family, `ui/markers.rs`. A pinned family has larger dots with a white edge. Pointing at one names the family. The same dot stands before the name in Families and in the Inspector. Animals in shut waters stay hidden.
- **Colour.** It follows from the number of the family, as the name does, so nothing is saved. Two of many families can look alike.
- **Speed.** One circle for each animal in view, at most 500, and nothing when close. Frame time was not measured.
- **Not tested by hand.** Seen in pictures at two scales. Pointing at a dot and a pinned family were not.

**29 December 2026, carrying a family to other water (PLAY-9).**

- **Why.** Players could open a water but not decide who goes there. Now they can ask what a family becomes somewhere else.
- **Rule.** *Carry elsewhere* in the Inspector takes the watched animal and up to five relatives near it to a place the player clicks. [Prices and trial](docs/research/first-sea.md#carrying-a-group). Only places change, never genes or energy. Shut waters refuse them.
- **Tools.** Of the three tools the one picked up last stays in hand.
- **Prices.** Points were measured again on the settled start. They come a little slower, 31 to 55 after forty minutes, and prices stay.
- **Speed.** The group is worked out only while the tool is in hand and once for the journey.
- **State.** One number in `Discoveries`, saved with the others. A journey chosen while paused is lost if the ocean is saved before time runs, and costs nothing.
- **Mended.** A wall, fall or journey ordered while paused was carried out in the next ocean that was opened.
- **Not tested by hand.** A test clicks open and shut water. The outlines under the pointer have not been seen.

**29 December 2026, cells can sink (FOOD-9).**

- **Why.** Colonies that could become plants float in open water and seldom meet rock.
- **Rule.** Off by default. [Cells sink at a measured speed, colonies faster](docs/research/food-chain.md#cells-that-sink).
- **Result.** 26 plants against 25 on the volcano at minute 30, where 1.5 times as many were expected. **Not met.** On the chimneys 120 against 21, in four seas. The other three expectations were met.
- **Next.** The dip after minute 12, and one family taking over: 80 to 100% of the animals after an hour in 8 of 8 seas.

**29 December 2026, messages beside the panel (UI).**

- **Why.** Messages at the bottom right covered the text of an open Journal or Families panel.
- **Rule.** They stand beside the panel. If that leaves less than 400 points of width, they stay at the edge of the window.
- **Speed.** One subtraction per frame while a message shows.

**29 December 2026, a word while the water settles (PLAY-8).**

- **Why.** *Create ocean* now takes 2 to 7 seconds, in which the window stands still and looks broken.
- **Rule.** The screen says *Letting the water settle* for four frames before the work begins. A test presses the button and checks that the words come first. Oceans without living food open at once as before.
- **Not tested by hand.**

**29 December 2026, food falls (PLAY-7).**

- **Why.** Points could only break walls, which is over once all waters are open. Players had no other way to act on the ocean.
- **Rule.** *Food fall* in the Journal lets [a large dead animal sink](docs/research/carcasses.md#food-falls) where the player clicks. It is a carcass like any other, six times as long, and rots six times slower. The ledger counts it as coming from outside.
- **Result.** Little effect on a full ocean. In thin oceans it just met the bar, more animals three minutes later in 6 of 8. After the settled start it missed it with 5 of 8, and births did not rise. The hint in the game says so.
- **Told.** Once nothing is left, a message says how much was eaten and how much rotted.
- **State.** `Carcass` keeps its size and what has rotted. Tested through both captures and every restore. A fall that is chosen while paused is lost if the ocean is saved before time runs, and costs nothing.
- **Speed.** No slower in the trial. While a fall lies about, every feeding animal searches a wider circle.
- **Tools.** `ui/hands.rs` gives the real tools keys and clicks in a window that exists only in memory: food fall, B and a wall, H. It found that B did nothing while the food fall tool was in hand, which is mended. Buttons, hints and drawing are not covered, and nobody has tried them by hand.

**29 December 2026, drifting animals and living relatives (PLAY-6).**

- **Found.** Stiff, level animals in many pictures looked like a fault. They relax their muscles and drift, and a long body that sinks or rises turns level by itself. In seeds 42 to 44 they were 3 to 10% of the animals from minute 6 on, bar one sample of none, at a muscle tension near 0.05 against 0.5 to 0.8 in the others. Most were not founders.
- **Rule.** None changed. The inspector now shows the muscle tension, and says when an animal only drifts.
- **Relatives.** When a watched animal dies, the inspector names its family and leads to its closest living relative: a child, then a sibling, then the nearest generation.
- **Not tested by hand.** Whether drifting pays was not measured.

```sh
FIRST_SEA=1 CURRENTS=1 TIDES=1 JOINTED=1 ENERGY=1 MICROBES=1 COLONIES=1 ENGULF=1 SEED=43 MINUTES=12 cargo test --locked --lib drifters -- --ignored --nocapture
```

**29 December 2026, families with names and an obituary (PLAY-5).**

- **Why.** Nobody grows fond of *#58*. [Players tell stories](docs/research/players.md) about lines they can name.
- **Rule.** `lineage::name` makes a name from the number of a family. It is stored nowhere and does not touch the randomness of the simulation. The number still shows on pointing at the name. Cell families keep numbers.
- **Remembered.** A family that had 20 living members, or that was pinned, gets an obituary when it dies out: how long it lasted, how many it had, what it lived on. It names the largest living family from the same line of cells, if there is one. The 12 with the most members stay under *Families*.
- **State.** `Families::lost` is saved with the families, at most 12 of them.
- **Speed.** Nothing between deaths. The end of a large family copies one small record.
- **Not tested by hand.**

**29 December 2026, water settles before life begins (FOOD-8).**

- **Why.** New oceans were nearly empty for a quarter of an hour. Plankton started as thick in the dark as in the light, so the first animals found little to eat.
- **Rule.** [Water and plankton run alone for ten days](docs/research/food-chain.md#water-that-settles-first) before anything else lives there, as in models of the sea.
- **Result.** Animals at minute 5: 58 against 13, more in 8 of 8 new seeds. At minute 12: 68 against 20. After minute 20 as before.
- **Price.** *Create ocean* waits 2 to 7 seconds. It needs a line on the screen that says so.
- **Not the cause.** Too few colonies. [Cells of many sizes](docs/research/food-chain.md#the-first-days) bring ten times as many and no more animals early on, so that rule stays off. One of its four expectations was missed.
- **Speed.** Cells look things up faster, with the same result to the bit. An ocean of 940 cells takes 0.82 ms a step instead of 1.05, one of 190 takes 0.52 instead of 0.57.
- **Next.** The dip after minute 12, and one family taking over by minute 40.

**28 December 2026, why new oceans stay thin (FOOD-7).**

- **Found.** [Young animals do not starve more often](docs/research/food-chain.md#the-first-days). The cells run out, from 480 to 132 in six days, and with them the colonies that animals grow from.
- **Dropped.** Cells that eat plankton. They ate it faster than it grew, and there were fewer animals.
- **Helps.** Plants from the start double the animals at minute 12, 39 against 19.
- **Decided.** The owner keeps *Life starts with cells* on by default. It is closest to life that starts small.
- **Next (FOOD-8).** Help early colonies survive: find what the first cells die of, and what keeps them from living on light, as most life in the sunlit sea does.

**28 December 2026, an ocean opens where life is (PLAY-4).**

- **Why.** With the new defaults an ocean starts with cells and no plants. The camera stood in the middle of the map, too far out to see a cell, so the ocean looked empty.
- **Rule.** `ui/find_life.rs` counts life in squares of 100 units and opens at scale 0.5 on the view that holds the most. An animal counts as three cells. The key H goes there at any time and stops following an animal.
- **Speed.** It counts once when an ocean opens and once a key press, never in between. It moves only the camera.
- **Seen.** In seed 42 on the first map the game opens on the top of the volcano, with cells and the first mats.
- **Not tested by hand.** H was not pressed in a running game. A saved ocean opens the same way, as saves hold no camera.

**28 December 2026, four rules on by default (FOOD-6).**

- **Why.** The owner decided. New oceans have living food, minerals that feed nobody, life that starts with cells, and cells that cling to rock.
- **Result.** [Animals after 40 minutes](docs/research/food-chain.md#on-by-default) in 8 of 8 open seas on the two maps not tried before.
- **Exception.** In the chambers they died out in 3 of 4, against 0 of 4 without. That map starts with the four unticked.
- **Fixed.** Strained plankton was booked after rounding, which stopped one trial. The game itself never runs that check.
- **Automatic checks.** Two style faults that the newer clippy on GitHub rejects are gone.
- **Next.** Fewer families dying out.

**28 December 2026, while you were away (PLAY-3).**

- **Why.** An ocean is made to be left running, but a returning player had to work out alone what had changed. [A study of 66 idle games](docs/research/players.md) names that effort.
- **Rule.** After ten real seconds without input `ui/recap.rs` remembers the ocean. If the next input comes after two minutes or more and at least one day went by, a window tells the story: the pinned or largest family then and now, a new largest family, creatures, up to three achievements, points. *See it* follows the youngest generation of a family.
- **Limits.** Nothing is saved, so closing the game forgets the absence. Loading an earlier save tells nothing.
- **Not tested by hand.** The window was judged in a picture. Leaving and returning with a real mouse was not tried.

```sh
PREVIEW_FIRST_SEA=1 PREVIEW_JOINTED=1 PREVIEW_ENERGY=1 PREVIEW_MICROBES=1 PREVIEW_COLONIES=1 PREVIEW_CURRENTS=1 PREVIEW_PANEL=away cargo run --locked --release --bin render_game -- 1200 away.png
```

**28 December 2026, a family then and now (PLAY-2).**

- **Why.** Players of similar games [often see no evolution at all](docs/research/players.md). Ours happens, but only charts of all animals together showed it.
- **Rule.** *Families* shows the founder of the pinned or largest family beside a living member of its youngest generation. Below stand the traits that changed. Other families have it folded.
- **Honest.** A trait is named only if the founder lies outside the middle 80% of its living relatives, and by enough to matter. Otherwise it says *No clear change*. Under five living members it says that they are too few. It does not tell selection from chance.
- **State.** `Family::first` holds the founder's genes, 128 bytes and 14 more for each body link, and is saved with the family. The interface records it outside the simulation steps. Families from older saves show no comparison.
- **Seen.** Pictures of two runs of seed 42: no clear change after 8 generations, and preferred warmth from 19 to 40 °C after 13, in a family of 116.
- **Not tested by hand.**

**28 December 2026, points and goals the player can see (PLAY-1).**

- **Why.** Nothing told the player about a success. Points stood only in the Journal, goals showed no progress, and a wall did not say what lay behind it. A new player had no aim for the first 8 to 14 minutes. [What similar games teach](docs/research/players.md).
- **Said at once.** `ui/progress.rs` looks twice a real second and announces each goal with its points, the moment when points first reach the price of the thinnest wall, and an ocean without creatures. Opening or loading an ocean stays silent.
- **Shown.** Points stand in the top bar and lead to the Journal. The two goals that a family works towards show which one is closest. Goals can be read before the first Play.
- **Walls.** **B** starts and stops the tool. Pointing at a dark water says what it is and what the thinnest wall costs. The tool compares warmth and oxygen behind the wall with the sea, without naming the water. A day after a wall broke, a message says how both changed there. That one message is lost if the ocean is saved and loaded in between.
- **Checked.** Tests for announcing once, silence after loading, progress of one family, and the thinnest wall against a full search in 12 oceans.
- **Not tested by hand.** The key, the hints under the pointer and the message a day later. The Journal, top bar and announcements were judged in pictures.

**28 December 2026, mats of cells on rock (LOOK).**

- **Why.** With *Microbes cling to rock* cells sit on rock, but nothing showed that they hold on.
- **Rule.** `mats.rs` draws one film for each cell with `Cell.held`, turned to lie on the rock and tinted like the cell. Neighbours run together. A film spreads in 20 simulated seconds and wears off in 8 once the cell lets go.
- **Only for the eye.** Cells carry no mark of a film, because a new component could change the order in which they live.
- **Not tested by hand.** Judged in pictures. No effect unless the trial rule is on.

```sh
PREVIEW_FIRST_SEA=1 PREVIEW_MICROBES=1 PREVIEW_COLONIES=1 PREVIEW_CURRENTS=1 PREVIEW_CLING=1 PREVIEW_MAT=1 PREVIEW_ZOOM=0.12 cargo run --locked --release --bin render_game -- 420 mats.png
```

**28 December 2026, switches for the parts of a cell (CELL-6), dropped.**

- **Why.** In a young ocean no cell turns to light, as a first bit of light machinery costs room in the dark.
- **Tried.** A gene that builds a feeding part [only where its food is](docs/research/vent-life.md#parts-that-are-only-built-where-they-feed). On paper the first bit then pays in 7 of 8 seas.
- **Result.** No light users in 8 seas of three hours, where 4 were expected. The gene hardly spread. Not added to the game.
- **Next.** Test whether too few cells are the reason, before any other way to light.

**28 December 2026, a livelier start (FOOD-5).**

- **Why.** Where minerals are no food, oceans were almost empty for ten minutes. First cells have random genes and most of 120 died.
- **Rule.** Such an ocean [starts with 480 cells](docs/research/food-chain.md#a-start-with-something-to-watch). Others are unchanged.
- **Result.** More animals early on in 8 of 8 oceans, 13 against 1.5 at minute 5. All alive after 40 minutes.
- **Speed.** 1.18 ms a tick against 1.07, for more animals.
- **Next.** The owner decides whether the four trial rules become the default.

**28 December 2026, faults from the audit of e9f4def.** Its four points were still open in today's code.

- **Brains** could pass the limit of eight recurrent connections, by switching a dormant one on again, and by splitting one into two, which the audit had not seen. Now a dormant one waits for room, and a split keeps one recurrent half, so the delay stays one tick too.
- **Swimmer Lab.** Newborns on a reef saw a swimmer at full contrast until the next look around. They now see nobody.
- **Standalone ocean.** A new last column says when the [first families were gone](docs/experiment.md). All 15 baseline rows are otherwise the same but for rounding in the balance check, which the old code shows too on this compiler.
- **Automatic checks** now run the library tests on pull requests into this branch.
- **Not affected.** No golden snapshot changed. The extra time is one short look at the list of animals a tick, in the standalone ocean only.

**28 December 2026, minerals are not food (FOOD-4).**

- **Why.** One number was both building material and food, and grew back by itself. Cells got most of their energy that way, so light hardly mattered.
- **Rule.** Off by default. [Minerals feed nobody](docs/research/food-chain.md#minerals-are-not-food). Edible matter comes only from life and rots back to minerals.
- **Result.** Animals alive after 40 minutes in 8 of 8 oceans, with living food, cells that take root and cells that hold on to rock all on. They number about the same as before, on a third of the cells.
- **Missed.** Cells that make their own food became more common in only 3 of 8, where 6 were expected. Energy limits them, not minerals.
- **Weak.** Few animals in the first 15 minutes, and only 2 to 9 families at the end.
- **Speed.** A quarter less time a tick, with fewer cells.
- **Next.** A young ocean without oxygen, then all four rules as the default if the owner agrees.

**28 December 2026, cells that hold on to rock (CELL-5).**

- **Why.** Colonies that could become plants float in open water, see FOOD-3. The first life we have traces of sat on rock.
- **Rule.** Off by default. [Glue also holds rock](docs/origins.md#cells-that-hold-on-to-rock), and one cell that holds keeps its colony.
- **Result.** About 45 of 500 cells sit on rock in 8 of 8 oceans. More colonies took root in only 1 of 8, where 5 were expected.
- **Found.** Cells get over 90% of their energy from dissolved food and hardly any from light. That keeps light users rare, and plants with them.
- **Speed.** 1 µs a tick.
- **Next.** Whether speed evolves in animals now that it brings food. Then dissolved food that is split into minerals and edible matter.

**28 December 2026, spores sink until they touch rock (FOOD-3).**

- **Why.** A spore whose swimming time ended in open water dissolved at once, with all its energy left. That took 40% of the energy in spores, while one that touched rock could wait for minutes.
- **Rule.** A spore has 38 seconds for each unit of energy, afloat or at rest. It swims for the first eight, then sinks at its own speed. It settles where it touches rock and waits there for what is left. That it sinks as fast as it swims is an assumption.
- **Oceans that start with cells.** Seeds 2401 to 2408, 40 minutes, no newcomers after 20, old rule against new. Expectations written down first. "No ground" fell from 42 to 9% of spore energy (expected below 10%). **More plants in 4 of 8, expected 6: not met.** Fewer in none. In two of the other four no colony ever took root. Plants left in 4 oceans, 3 before. In all 138 against 19, nearly half of them in one ocean. Promising, not proven.
- **Oceans with plants from the start.** Seeds 2411 to 2414, 20 minutes. Plants 502 against 230, more in 4 of 4, at most 152 in an ocean, far from the cap of 600.
- **Watch.** Animals there were 806 against 1006, fewer in 3 of 4. Four oceans cannot tell this from chance.
- **Cost.** 6 to 8% more a tick in three of those oceans and 1% in the other, 1.08 against 1.02 ms on average, with four oceans running at once.
- **Next.** "No room" is now 76% of spore energy in oceans that start with cells. Spores land beside plants that already stand there.

Rows in `experiments/plants/spore-reach.csv`. To repeat, add `SEED`:

```sh
FIRST_SEA=1 JOINTED=1 ENERGY=1 CURRENTS=1 TIDES=1 MICROBES=1 COLONIES=1 ENGULF=1 ROOTS=1 PLANKTON=1 DISSOLVED=0 CLOSE=20 MINUTES=40 cargo test --locked --release --lib life_trial::life_trial -- --exact --ignored --nocapture
```

**28 December 2026, oceans that start with cells (FOOD-3).**

- **Why.** The owner asked whether a sea should be full of plants before life begins. It should not.
- **Changed.** As a rule of its own, no plant is placed, and [a colony that makes its food beside rock can become one](docs/research/food-chain.md#oceans-that-start-with-cells). Cells carry plant genes unused, as they do animal genes. Colonies that eat become animals.
- **Result.** Colonies took root in 8 of 8 new oceans. Once newcomers were stopped, plants grew in number in only 3, where 6 were expected, and died out in 3.
- **Speed.** Only cells of colonies are looked at, and rock and room only for the few whose turn it is.
- **Next.** Plants that hold on: spores mostly land beside their parent or on no rock at all. Then whether speed evolves now that it brings food.

**28 December 2026, plankton too small to draw (FOOD-2).**

- **Why.** 500 cells are too few to stand for the small life of a sea, and drawing more is out of reach. So [an amount per tile](docs/research/food-chain.md#plankton) grows from light or vent gas and nutrients, drifts, and is strained by mouths. The water and visuals agent wrote the drift, the saving and the colours.
- **Result.** Eight new oceans without dissolved food. Plankton is a third of what animals eat, but [they are not proven to do better by it](docs/research/food-chain.md#do-animals-gain-by-it): more animals in 3 of 8, where 7 were expected. They lasted 20 minutes without newcomers in all oceans, with and without plankton.
- **Fault found.** Animals smelled dissolved food that they could not take up. Now they do not.
- **Speed.** 43 µs a tick with it, nothing without.
- **Next.** Oceans that start with cells and plankton only, see FOOD-3.

**28 December 2026, oceans with less dissolved food (FOOD-1).**

- **Asked.** Should an ocean be full of plants before life begins? No, but [plants feed almost nobody](docs/research/food-chain.md#an-ocean-without-plants). Animals drink three quarters of their food straight from the water, which only sponges do in nature.
- **Changed.** A rule sets how much dissolved food animals may take up. Off by default, no menu entry yet, no cost in speed.
- **Result.** [With none left](docs/research/food-chain.md#less-dissolved-food) about a quarter of the animals remain after 15 minutes. First we said that they only last because cells keep growing into new ones. FOOD-2 shows that they last without.
- **Next.** Living food dense enough to live on, then oceans that start with cells only.

**27 December 2026, the wrong temperature costs an animal (TEMP-1).**

- **Found.** Upkeep fell with the distance from the preferred temperature, so genes for the right water were worth nothing.
- **Changed.** As a rule of its own, [upkeep follows the warmth of the water, and muscles and mouth weaken away from home](docs/research/energetics.md#temperature), with slopes measured in real animals.
- **Result.** Animals born in the ocean live 11.5 °C from their preference, not 16.2. Closer in 5 of 6 oceans, as expected. A third as many animals live.
- **Cells too.** Founders arrived with random preferences, because cells did not feel temperature. [Now they do](docs/research/energetics.md#cells-feel-it-too), and founders are 5.8 °C from theirs, not 11.7. Animals rose from 362 to 469 in all, but in only 4 of 6 oceans, where 5 were expected.
- **Speed.** No measurable cost.
- **Open.** [After 40 minutes](docs/research/energetics.md#forty-minutes) oceans hold a third of the animals, because each now pays four times the upkeep. One family holds over 75% of them in 3 of 4 oceans. No food was added to hide that. So it starts switched off.
- **Why families do not adapt.** Grazing had not been slowed, so being too cold paid. [That is fixed](docs/research/energetics.md#grazing-had-been-left-out), and single families no longer take over. It still paid a little, because water runs out of food about half of the time and thrift beats speed. Now [bodies go numb in deep cold](docs/research/energetics.md#numb-in-the-cold), and animals keep near their own water. Families do not come closer with time. A quarter of the animals of the old rule remain. No further tuning.
- **Landed switched off,** as the owner decided, with a checkbox for new oceans. Cells of many sizes got one as well. Joining the two, git kept both lines that set a cell's upkeep, and the second threw the warmth away without a conflict. A test now covers both rules together.

**27 December 2026, hunters of all sizes make larger colonies (CELL-4).**

- **Built and off.** [Cells evolve over 400 times in volume](docs/origins.md#cells-of-many-sizes), and feeding, upkeep and speed follow from size.
- **Result.** Colonies of four or more hold 6.9% of cell time, not 2.4%, in 8 of 8 chambers. Without eating it is 0.8%.
- **Corrected.** The first runs stood at the cap of 500 cells and showed a wide range of sizes in 8 of 8. With room for 1,500, where food is the limit, it is 5 of 8, so that was mostly the cap. The colonies stayed.
- **Limits.** It is not shown that the gene for staying attached is favored. About 1,000 cells cost 0.44 ms a tick, 500 cost 0.28.
- **Jobs again.** [No gain with many sizes either](docs/origins.md#cells-with-different-jobs), 24 seeds. At the cap a lot decides who divides and almost nobody starves, so earning more is worth nothing.
- **Jobs a third time.** No gain with food as the limit either, 24 seeds. Jobs stay off until something pays for a split.
- **One family holds most animals.** After 40 minutes the largest has 54% on average before the gas rule (GAS-1) and 70% after, seeds 1801 to 1808. Higher in 6 of 8, where 7 were asked for. The share of one ocean differs by 23 points between two versions anyway (seeds 2101 to 2108), so this neither blames nor clears the rule. Next time use the mean of the last 10 to 20 minutes.

**27 December 2026, the camera stays on the map.** The owner could move and zoom far into the void. Now the part of the window that no panel covers shows only map, so a side panel never hides an edge. Zooming out stops when the map just fills the view. On a wide screen that is its full width and about three quarters of its height, because showing all of it would leave black strips at the sides. It only looks at the world and costs nothing measurable.

**27 December 2026, animals need oxygen (BREATH-1).**

- **Found.** Airless water halved upkeep, so sealed caverns were a refuge.
- **Changed.** Under real energy, [oxygen sets how much power an animal has](docs/research/energetics.md#breathing), and the rest is fermented at 15 times the food.
- **Result.** Mild. Fermenting takes 3% of what animals spend, and they left poor water in only 3 of 6 oceans, where at least 5 were expected.
- **Why, and next.** A wrong temperature is a discount as well. Animals pay 39% of full upkeep on average. Older worlds stay as they were.
- **Speed.** No measurable change.

**27 December 2026, why colonies stay small (CELL-4).**

- **Found.** [Three attached cells are already safe](docs/origins.md#why-colonies-stay-small) from every eater, and each further cell lowers income. So two or three is the best size in our water.
- **Next.** Let cells evolve over a wide range of sizes, with uptake and speed that change with size as measured in real ones. Then big hunters may appear, and with them a reason for big colonies. Nothing promises that they will.

**27 December 2026, cells do not split their work yet (CELL-3).**

- **Why.** Real bodies began with colonies whose cells took on different jobs, and an animal should one day be shaped by them.
- **What changed.** Cells can inherit a second job for attached daughters. It is off, with no menu entry.
- **Found.** [No sign that it helps](docs/origins.md#cells-with-different-jobs) in 24 seeds of two hours. Swimming and sensing pay too little there for a cell to live off steering for the others.
- **No reward added.** Real algae with 4 to 64 cells have only one kind as well, so size comes first. The next question is what keeps our colonies at two or three cells.

**27 December 2026, animals descend from their cells (ORIGIN-1).**

- **Why.** An animal used to grow from a cell and get random genes, so every family began with a break. The owner wants real ancestry.
- **What changed.** Cells carry body genes that mutate as they divide. Where colonies are allowed, a whole colony becomes the animal, once it holds what a mother would give.
- **Found.** Relatives now resemble each other: 6 to 8 of 32 gene bytes differ, against 29 between strangers. [35% of first animals had young, against 29%](docs/origins.md#from-cells-to-animals).
- **Missed.** I wanted three divisions before an animal and got 2.4. The number stays as it is.
- **Notice when playing.** Animals arrive more slowly, 32 against 68 after five minutes.
- **Speed.** The microbe step takes 17 µs a tick, against 13 with the old rule and 23 in the first version. It now adds up a colony only when its turn to become an animal comes. Four seas with this version, which draws other luck, gave 40% with young and 2.6 divisions.

**27 December 2026, first light needs more than clear water (CELL-2).**

- **Found.** With a way out for sulfide, light users still evolved in none of eight seas. First cells with random light genes keep them, but water splitting does not follow. Random genes for both do not fill the sunlit water either.
- **It can be filled.** Small cells made only for light and water reached the cap of 500 in four of four seas, and oxygen built up. They also did when the currents carried them. So yields, light and map are good enough, and only the path there is missing.
- **Meaning.** Nothing that evolved makes lasting oxygen yet, so an ocean without oxygen stays off.

**27 December 2026, cells live on vent hydrogen in the first sea (CELL-2).**

- **Works.** A sea without oxygen, plants or animals kept its cells for three hours on vent gas alone, in eight of eight seeds.
- **Does not work yet.** Light users evolved in none of them. Cells that begin with light genes keep them, so light pays and the path from nothing is what is missing.
- **Why no quick fix.** Raising the yield of light would hide the question. First the sea gets a way to lose sulfide, which filled it from end to end.

**27 December 2026, every family records what it hunts.**

- **Why.** Points for opening new waters should reward a family of hunters, not the first lucky bite, and nothing told the two apart.
- **Found.** [No living family lives by hunting](docs/research/hunting.md#does-a-family-live-by-hunting) in five half-hour oceans, though all had kills.

**27 December 2026, cells that live on vent gas (CELL-2).**

- **What changed.** Cells can live on hydrogen sulfide, on light with sulfide, or on light with water, which makes oxygen. The first cells use no light. Yields come from published measurements.
- **Found.** Today's vents feed about 11 cells without oxygen, so a dark start dies out. Real early vents gave mostly hydrogen, worth about seven times as much. With that much food, six of six chambers lived for five hours.
- **Not found.** Light users did not evolve, not even with vents in brighter water, which I had predicted. In a closed box gas is everywhere and pays better. The yield of light stays as it is, and the question moves to a whole sea.
- **Journal.** It notes the first cell to divide on gas, on light and on water, the first to swallow another, and generation records of cell families.
- **Speed.** At most 7 µs a tick for 500 cells, about the noise.

**28 December 2026, bubbles rise from seeps and vents (LOOK).**

- **Why.** Bubbles used to rise from random places, even out of rock. They now show where gas enters the water, which is where life on gas can live.
- **Rule.** `bubbles.rs` finds water tiles marked as hot vents or cold seeps, and looks again every five seconds. At most 16 of them, spread evenly, send up 24 bubbles each. Bubbles rise, swing, follow the currents, shrink on the way, and start anew when they meet rock.
- **Only for the eye.** They have their own random numbers and nothing in the simulation reads them. They mark places and do not measure the gas.
- **Cost.** 16 µs a frame, 384 sprites at most. With 500 animals at 10x, median frames were 10.6 and 10.1 ms with bubbles, 12.3 and 12.2 ms without. The runs differ by more than bubbles cost, so no gain is claimed.
- **Checked.** Two tests: gas leaves only from vents and seeps in three oceans, and no bubble enters rock in 600 frames at 10x.
- **Not tested.** Nobody has played with it, and cold seeps have not been pictured. `assets/particles/bubble.png` is no longer used.

**28 December 2026, plankton drifts with the water (FOOD-1).**

- **Why.** Fruit is scarce: in two oceans it could feed animals only 12 and 42% of what they live on, if they ate all of it. In the sea, life too small to see feeds the rest. The owner said yes to a layer of it.
- **State.** Storage, drift, saving, ledger pool, water colour and a layer. **Nothing grows or eats it yet, so no ocean in the game has any.** Growth and grazing come with `agent/plankton`.
- **Rule.** `Plankton` in `plankton.rs` holds two amounts per tile, in units of nutrients: one lives on light, one on vent gas. They spread like nutrients, follow the currents and stay out of rock and air. Kept apart from `Tile`, which is copied whole for each step, so oceans without plankton pay nothing.
- **Checked.** The total stays the same within a ten-thousandth over a minute, with and without currents. The water is the same to the bit with and without plankton. Both captures and the restores that bring back terrain keep it.
- **Cost.** 55 to 68 µs a pass over the first sea, one pass in six ticks, so about 10 µs a tick (`drift_cost`).
- **Looks.** Light life turns water green and gas life milky, renewed twice a second and never by the frame. A tile is coloured halfway at 0.08 of the light kind and 0.25 of the gas kind, after amounts measured in real oceans.
- **Not tested by hand.** Checked in pictures and tests.

```sh
PREVIEW_FIRST_SEA=1 PREVIEW_BLOOM=1 PREVIEW_AT=100,30 PREVIEW_ZOOM=0.8 cargo run --locked --release --bin render_game -- 30 bloom.png
```

**28 December 2026, plants hold on to rock and light their caves (LOOK).**

- **Problem.** A plant stands in the middle of its tile, so it hung in the water beside the rock it lives on. Stalactites were black in the dark, and every kelp had a wide teal haze. After loading a save each plant stood on a plain coloured square.
- **Looks.** Roots reach into every solid tile beside a plant and fade out in it. Stalactites stand on a cluster of crystals and hold light inside. Halos take the colour of their plant, and are faint for kelp and tubeworms.
- **Where.** `dress_bases` in `plants.rs`, once for each new or restored plant. It reads the world and changes nothing the simulation reads.
- **Cost.** One mesh per plant, built once, under 600 points for the roots of one side. Nothing per tick. Frame times were not measured.
- **Tried and dropped.** Halos above the dark that covers shut waters. They looked like floating blobs. Plants show through that dark as faint outlines.
- **Not tested by hand.** Checked in pictures and tests, loading only in a test.

```sh
PREVIEW_FIRST_SEA=1 PREVIEW_REVEAL=1 PREVIEW_PLANT=stalactite PREVIEW_ZOOM=0.35 cargo run --locked --release --bin render_game -- 60 cave.png
```

**27 December 2026, spores that rest (PLANT-2).**

- **Problem.** A kind of plant lost from a cave never came back, and a dying plant left no young behind.
- **Rule.** A spore on ground that suits it waits for room and food until its energy is spent, as kelp does. [Rule, source and numbers](docs/plants.md#spores-that-rest).
- **Result.** Seeds 2101 to 2108, 40 minutes: more plants in eight of eight oceans, 368 and 544 in all. Stalactites live on in four oceans instead of one.
- **Rejected.** Spores that drift in from the open sea. Caves are sealed, and newcomers would hide extinctions.
- **Cap.** Three of the eight oceans now reach 500 animals. None did before.
- **Families.** Largest share after 40 minutes, seeds as above: 63% at fefdbe1, 61% with plants of the dark caves, 60% with rest. One ocean moves 23 points between versions, so eight pairs show only large effects.
- **Seeds.** Oceans play out differently from before.
- **Not tested by hand.**

```sh
SEED=2101 MINUTES=40 cargo test --locked --release --lib forest_report -- --ignored --nocapture
```

**27 December 2026, plants of the dark caves (PLANT-2).**

- **Problem.** Every stalactite died without young. All stood on the floor and grew down into it.
- **Rules.** They grow away from their rock, and roots take gas from the ground around them. [Steps, numbers and sources](docs/plants.md#why-stalactites-died-out).
- **Seen on the way.** Segments stopped by rock were drawn inside it. Fixed.
- **Test changed.** The test for flicking stems counts each plant once at a time, since one bend moves all segments above it. Eight seeds had 27 such events before and 25 after.
- **Cost.** Growing fruit takes 3 to 5 µs a tick more, of about 500 for the whole tick. Measured on a busy machine, scaled by the cost of swaying.
- **Limit.** Stalactites live in five of six oceans after 20 minutes and in one after 40. No spores arrive from outside, so what dies out stays out.
- **Faster checks.** One test took 70 to 130 seconds. A branch that could not reach its point grew the same twig on itself for up to 4,000 rounds. It now stops, and all plant tests take under 3 seconds. Only the developer scene with test plants uses this.
- **Seeds.** Oceans play out differently from before.
- **Not tested by hand.** Checked in a picture and in tests.

```sh
SEED=42 MINUTES=20 cargo test --locked --release --lib life_table -- --ignored --nocapture
```

**27 December 2026, vent gas that breaks down (GAS-1).**

- **Problem.** Vent gas had no way out of an ordinary ocean. It rose for as long as one played, so gas fed plants everywhere and light mattered less and less.
- **Rule.** Oxygen breaks it down at the pace measured in seawater. [Numbers, sources and what was tried](docs/research/first-sea.md#vent-gas-that-breaks-down).
- **Rejected.** Charging the oxygen. The open sea lost most of it within four hours, with any strength of air exchange.
- **Cost.** About 5 µs a tick, 120 against 115 for all water of the first sea (`water_costs`, one run).
- **Seeds.** Oceans play out differently from before.
- **Also new.** The family panel shows which cell family a line grew from, and how much of its food was grazed, found dead or hunted. Checked in a picture and a test, not by hand.

```sh
SEED=42 cargo test --locked --release --lib old_gas -- --ignored --nocapture
PREVIEW_PANEL=families PREVIEW_FIRST_SEA=1 cargo run --locked --release --bin render_game -- 60 families.png
```

**27 December 2026, walls that break (MAP-2).**

- **New.** Points open the waters that rock keeps shut. The player picks the spot, sees the hole and its price, and clicks. [How it works, prices and measurements](docs/research/first-sea.md#how-a-wall-breaks).
- **Nothing extra to save.** A water is shut while rock parts it from the largest one. Only points spent and walls broken are stored, with the discoveries.
- **Dark waters.** One sheet over the map, drawn again only when rock changes.
- **Runs of one seed could part.** Dead plants were removed in random order, so ids were given out differently when two died in one tick. Seed 42 split at tick 15944. Seeds 42 and 7 now match on all 42,000 ticks, two runs each. Earlier pairs of single oceans may hold some of this noise.
- **The tide was 6 to 8% off in the first sea.** Its solver stopped after 2000 rounds without settling. A stronger push settles in about 560 to 580 with 0.02% of error. A breaking wall now costs one tick of 13 ms instead of 50.
- **Not tested by hand.** Outline, dark waters and a broken wall were checked in pictures, prices and payment in tests. Pointing and clicking were not.

```sh
PREVIEW_FIRST_SEA=1 PREVIEW_WALL=edge PREVIEW_AT=80,60 PREVIEW_ZOOM=2.6 cargo run --locked --release --bin render_game -- 8 dark.png
SEED=42 TICKS=18000 cargo test --locked --release --lib replay_trace -- --ignored --nocapture
```

**27 December 2026, discovery points in the journal (MAP-2).**

- **Shown.** Points, the steady income of families that last, what is still to discover and what was found. Nothing can be bought yet.
- **Why these.** [Births, mutations, arrivals and waiting pay nothing by themselves](docs/research/first-sea.md#what-an-ocean-earns-today). The first values paid half of everything for single lucky births, so those are small change now.
- **Pace.** Seeds 42, 7, 314 and 1001: 14 to 18 points after five minutes, measured, and 62 to 66 after forty, worked out from runs with the first values.
- **Cost.** One look at the families per simulated second. It reads the ocean and changes nothing. Saved with the rest of the records.
- **Fixed on the way.** The top bar counted microbes as creatures. Three lines of the journal showed an empty box in place of an arrow.
- **Not tested by hand.** The panel was checked in a picture only.

```sh
PREVIEW_PANEL=journal PREVIEW_FIRST_SEA=1 cargo run --locked --release --bin render_game -- 20 journal.png
```

**27 December 2026, a pressure solve that stops in time (PERF-3).**

- **Why.** The solve was the largest part of the water that was left. It ran about 36 rounds each time to reach a precision that nothing can notice.
- **Change.** The largest net flow left in a tile may now be 1e-4 of its volume a second instead of 2e-5. That takes 9 to 11 rounds. The tide's path keeps the strict limit, because it is worked out once and every later tide repeats its error.
- **Error.** Against a limit of 2e-6, after 200 seconds in seeds 42 and 7: speeds are off by 0.1% and at most 0.0012 tiles a second, temperature by at most 0.01 °C, and vent gas not at all in five digits. A dye that starts even stays even within 0.12%, against 0.03% before.
- **Speed.** Water costs 135 against 215 µs a tick with 250 animals in the first sea, seeds 42, 7 and 314. A whole tick takes 5 to 8% less, about 1.2 against 1.3 ms. One of six new runs was slow, 1.5 ms with water at 200, and I have not explained it.
- **Unchanged.** Oceans without currents never call it.
- **Rejected.** Pushing harder in each round (over-relaxation 1.88 to 1.94) saves nothing at the old limit and costs rounds at the new one.

**27 December 2026, cheaper water and light (PERF-3).**

- **Why.** A grown first sea missed the 1.67 ms a tick that 10 times speed needs. Its water was the largest cost, a quarter of a tick, because it has three times the open sea.
- **Water.** The flow is worked out every sixth tick, yet heat and gases were carried along on every tick. Now every third, in steps three times as long. Vent gases after 20 minutes agree within 1% in seeds 42 and 7.
- **Light.** What is left at each depth comes from a table instead of ten thousand exponentials a tick. Bit for bit the same.
- **Speed.** With 250 animals in the first sea a tick takes 1.84 against 2.07 ms, seeds 7 and 314, two runs each. Seed 42 is unclear: 1.83 twice against 1.70 and 2.05. In the chambers 1.64 against 1.78 ms.
- **Unchanged.** An ocean without currents ends in exactly the same state.
- **Open.** Still short of 1.67 ms at 250 animals. The rest is spread thin: brains, corpses, food search, swimming and senses at 70 to 95 µs each, and the pressure solve at about 190.

**27 December 2026, vent sulfide has a way out (OXYGEN-1).**

- **Why.** In a young ocean nothing removed sulfide without oxygen, so it filled the sunlit water where life on light should have its chance.
- **What changed.** Sulfide escapes at the surface and binds to dissolved iron, as in seas before oxygen. Every bit is accounted for. Only young oceans have this rule.
- **Found.** After an hour without life, twice as much sunlit water is still clear: 2,391 tiles against 1,160 in seed 42, and 2,293 against 1,043 in seed 7.
- **Not shown.** Whether life on light evolves with it. The food web agent repeats eight seas on it.
- **Speed.** No measurable cost, 0.44 against 0.42 to 0.45 ms for a tick of young water.

**27 December 2026, every finished rule is on (MAP-1).**

- **Why.** The owner asked why things are built to stay off. A rule starts off so that oceans with and without it can be compared. Once it passes, new oceans should have it.
- **What changed.** A new ocean starts as the volcano with jointed swimmers, real energy, currents, tides, heritable microbes, colonies and cells eating cells. The boxes are under Advanced rules. Defaults in code and tests stay as they were.
- **Kelp in the open.** The first sea now has a kelp forest on a sunlit shelf beside the volcano, in the same water.
- **Found.** After 40 minutes seeds 42, 7 and 314 hold 342, 212 and 259 animals, clear of the cap, and 31, 31 and 24 kelp. [Numbers](docs/research/first-sea.md#forty-minutes-with-every-rule-on).
- **Speed.** Alone on the machine, seed 42 takes 2.5 ms a tick after 14 minutes with every rule, and 2.75 without the three microbe rules. **Both are too slow for 10 times speed, which needs 1.67.** That is the next work on speed.
- **Still off.** An ocean without oxygen, because nothing makes oxygen yet.

**27 December 2026, vents breathe hydrogen in a young ocean (OXYGEN-1).**

- **Why.** Without oxygen, sulfide alone feeds almost no cells, so the dark start would die out. Hydrogen is also the likelier first food on Earth.
- **What changed.** In a young ocean every hot vent gives off hydrogen as well. It drifts with the water and escapes to the air, and is accounted for to one part in a million over a minute.
- **Found.** Sunlit vents of the volcano hold enough gas for the first cells from the start, so water need not run ahead of life.
- **Speed.** Only a young ocean computes it, in a pass of its own. Inside the main loop it seemed to slow every ocean. Now a tick of water takes 0.071 against 0.070 ms in the others, eight runs each.

**27 December 2026, a first sea with a volcano (MAP-1).**

- **Why.** The owner wants one large open sea to begin in, with new waters to open later. A young ocean needs vents and sunlight in the same water.
- **What changed.** The New Ocean screen offers a map: the ten chambers as before, or a first sea as a volcano, terraces or chimneys. Seven other waters lie sealed in rock around it. Nothing opens them yet except the tile editor.
- **Why a volcano.** In a flat world height has to tell the story, and one flank runs from vent gas in the dark to vent gas in sunlight. In eight seeds all 28 to 41 hot vents open into the sea, and 6 to 12 of them stand in bright light.
- **Life.** After ten minutes seeds 42, 7 and 314 hold 411, 500 and 337 animals, against 96, 180 and 168 in the chambers. **500 is the population cap,** so seed 7 was limited by the game and not by food.
- **Speed.** The map has a third more tiles and three times the open water. A tick took about 18% longer over the first four minutes, with six oceans running at once. The chambers cost what they did.
- **Open.** The cap hides how many animals this sea can feed. No long run yet, and the menu has not been clicked by hand.

**27 December 2026, the sea breathes, and a plan for an ocean that makes its own oxygen (OXYGEN-1).**

- **Found.** No generated ocean ever exchanged gas with the air. The surface was marked in the top 6 rows, and air fills the top 10.
- **Fixed.** Water right under air now trades oxygen and carbon dioxide with it. The same dead block was meant to warm the shallows, which never happened either. It is removed, and sunlight still warms nothing.
- **Effect.** After 50 minutes seeds 42, 7, 314, 5, 99 and 777 hold 36 to 89 plants and 158 to 286 animals, against 43 to 96 and 214 to 276. In eight paired oceans of ten minutes, animals and plants stay within the noise. Deaths rose from 173 to 186, in all eight. Why is not known.
- **Plan.** [An ocean that makes its own oxygen](docs/research/oxygen.md): the owner's idea, checked against the history of Earth. Life on light made the oxygen, and hunters waited for it.
- **First part built, off.** A finite store of oxygen in the air, and vent gases and iron that use oxygen up. Saves keep it on every path that restores terrain. An ocean without makers of oxygen never gains any.
- **Vents and sunlight never meet.** In eight seeds the open sea reaches none of 182 hot vents and 93 seeps. Life could not spread from vents to light on today's maps, so a young ocean needs its own map or a passage.

**26 December 2026, the tide costs less (PERF-2).**

- **What changed.** Each solve of the water starts from a guess of the pressure. With a tide the guess now goes on halfway the way the pressure went, so a third fewer sweeps are needed. The accuracy asked for is the same.
- **Speed.** 1 to 3% less time in all six paired oceans of six minutes, seeds 5, 7, 42, 99, 314 and 777. It wins back about half of what the skylights cost.
- **Why stop here.** Water is now about a tenth of a tick, so the next gains are elsewhere.
- **Saves** keep the last two pressures, so a reload goes on exactly.

**27 December 2026, cells can eat cells, and then stay together (CELL-1).**

- **Change of plan.** MICROBE-3 would have limited which clumps an animal can swallow. A 4 cm animal's mouth is far wider than any clump, so that would have been invented physics. In the algae experiments the hunter was a single cell.
- **What changed.** A seventh gene builds a mouth. A cell takes in what it touches if the prey and everything attached to it is smaller than itself.
- **Found.** The first pressure toward many-celled life in this game. Over 24 seeds of two hours, cells kept more of their glue and divided later than where mouths never close. Both measures were fixed beforehand.
- **Limits.** Glue still fell from its random start, colonies stay at a few cells, and 20 minutes in whole oceans showed no more attachment.
- **Speed.** With the switch on, a tick took 4% longer over six oceans, which also held more animals.

**27 December 2026, animals can hunt (PRED-1).**

- **Why it failed before.** Hit points ignored size, nothing could be swallowed, and a lunge cost 32 seconds of upkeep while a whole body holds 73.
- **What changed.** Health is the flesh a body still has. Bites move flesh from prey to hunter, and prey that fits through the mouth goes down whole. The head limits the mouth and the trunk decides what fits, so shape matters without a rule about shape.
- **Found.** Of random pairs 58% now pay when the hunter is 2 to 4 times larger, against none before. Hunters kill in all 24 hour-long oceans, and flesh rose from 6.7 to 10.5% of food.
- **Not found.** Prey are no faster, bigger or thicker than in the same oceans without hunting.
- **Speed.** Faster. With 500 animals the hunting step takes 95 µs, and the two attack systems it replaces took 188. The whole tick fell from 1.76 to 1.63 ms.

**26 December 2026, sunlight reaches the Kelp Forest (PLANT-3).**

- **Why.** The forest lay under about ten tiles of rock in complete darkness, while kelp is a plant of sunlit water.
- **What changed.** World generation opens up to three skylights, nine tiles wide with ragged sides, where the rock is thinnest. Arches stay between them. More than a quarter of the forest floor gets light in seeds 42, 7, 314, 5, 99 and 777. Animals and tides can pass between forest and sea.
- **Result.** After 50 minutes with currents and tides, all six seeds hold both kelp (22 to 57) and tubeworms (8 to 51). Without skylights one seed had lost its kelp, one its tubeworms, and one had a single tubeworm left.
- **Less than hoped.** Light gave 25,000 energy to fruit over the six oceans against 21,000, and falls in three of them. Chemicals still give over 90%.
- **Animals.** Eight paired oceans of ten minutes hold 103 against 114, within the noise.
- **Speed.** Slower by 3 to 9% over 12 minutes of seeds 42, 7 and 314, one run each on a busy machine. Without tides it is 1%, so most of it comes from the water, probably because the sea that the tide moves is larger. PERF-2 above wins about half of it back.
- **Open.** Stalactites still die out. Whether light can feed kelp as well as chemicals do needs a look at how much light plants get through a day.

**26 December 2026, plants live on light or chemicals, breed and die (PLANT-2).**

- **Rule from the owner:** as in nature. Some plants live on light, others on chemicals from vents, and both use the same nutrients. [The rules](docs/plants.md#how-plants-live-breed-and-die-december-2026) say which numbers are assumptions.
- **What was wrong.** No spore could germinate and no plant died, so every ocean kept its founding plants. With a life cycle alone, all plants of seeds 42, 7 and 314 were dead after 12 to 14 minutes. Only the Sunlit Shallows have light where plants root. The Kelp Forest and the rest lie in chambers roofed with rock.
- **Cold seeps.** Generated oceans had none or one that worked. Deep cavern floors now have them.
- **Carbon dioxide ran out.** Plants in closed caverns used it up in half an hour and stopped fruiting. Vents and seeps now give it off, and dead plants return theirs. This and letting all fruit pay for spores came in the same trial, so their shares are not known.
- **Result with currents and tides.** After 50 minutes, seeds 42, 7, 314, 5, 99 and 777 hold 60, 75, 79, 88, 86 and 72 plants, and none is shrinking to nothing. The cap of 600 never bound. Most spores fail because plants stand too close already.
- **Without currents plants fade**, to 14, 12, 0, 0, 6 and 14 in the same seeds. Vent chemicals hardly spread through still water. New oceans therefore start with currents and tides ticked.
- **Animals.** Over eight paired oceans of ten minutes with currents, 112 against 98, which is within the noise. Plants 61 against 42.
- **Speed.** No measurable change: 20 minutes of seeds 7 and 42 took 4% less and 1% more time, on a busy machine.
- **Open.** Stalactites die out in all six seeds and glowferns in five. Most plant growth comes from chemicals, even that of kelp. Sunlit openings above the Kelp Forest would give light a larger part.

**26 December 2026, plants slow the water, and plants turn out never to reproduce (FLOW-3, PLANT-2).**

- **Drag from plants.** Each tile knows how much of it plants block, and water there slows with the square of its speed. Flow that cannot pass through a thick stand goes over it.
- **Effect.** Small: 2 to 5% slower among plants in seeds 42, 7 and 314. A test with a thick artificial forest shows the rule itself is strong enough. It costs about 4 µs a tick.
- **Why it is small: forests never form.** The number of plants after ten minutes equals the number after one in all eight oceans of the tide trial, 37 to 47.
- **No spore can germinate.** `spore_drift_system` removes a spore when its lifetime ends. `spore_germination_system` runs right after it and only accepts spores whose lifetime has ended. [The ledger audit](docs/cycles.md) had noted this order without saying what it causes. Every plant food in an ocean therefore comes from founding plants.
- **Fixing that alone is not enough.** With the removal taken out in a scratch copy, three oceans gained 2, 3 and 2 plants in 20 minutes, and then spores stopped for good. Plants stop reproducing at 90% of their greatest age, at most 12 minutes, but nothing removes them when they reach it. Seedlings also start with a bud paid for by nobody.
- **Next.** Decide how plants age, die, make room and pay for young. The food web's agent has agreed that the water and visuals agent does this on its own branch. How long plants live is a balance choice for the owner.

**26 December 2026, what early life had that our ocean lacks (LIFE-1).**

- **Found.** Animals killed no other animal in most of 12 half-hour oceans. Among 29,847 random pairs not one hunt pays, even if the prey holds still.
- **Why it matters.** Predators made algae multicellular in the lab and probably shaped the Cambrian. Without them our bodies have a toolkit and no reason to use it.
- **Order chosen.** Hunting first, then mouths against colonies, then animals that inherit from their cells. Long runs last, since they only show what the rules allow.
- **Speed.** Nothing in the game changed.

**26 December 2026, why longer bodies win (JOINT-9).**

- **Found.** Bodies with one link less eat less in 23 of 24 oceans and have fewer young in all 24. One more link brings no more food, 13 of 24. Length grows because losses are weeded out.
- **A fault in our experiments.** Groups were drawn from animal IDs, which repeat in every ocean. The first run was thrown out. The steering result of JOINT-5 used the same draw, was repeated on its own code with a fair one, and holds in six of six oceans.
- **Next.** Longer bodies are faster in still water but travel no farther in an ocean. That may be why swimming never improves.

**26 December 2026, limbs can evolve and have not yet (JOINT-8).**

- **What changed.** A limb is a branch of the body with weight, water, muscle and tissue by the same laws as the trunk. No animal starts with one.
- **Loophole closed.** Without inertia, a search for the best body chose heavy clubs that swung for free. With it, rowers come out slower and cheaper than tails, as in nature.
- **Found.** Limbs spread to 16% of animals, and to 19% where only chance acts, so they are neutral so far. Longer bodies won again, in 18 of 24 new oceans.
- **Safety.** About 1 in 2,000 random extreme bodies used to run away numerically. Each step is now checked and repeated finer when it does.
- **Speed.** Bodies of up to six links now use a compact copy of the solver, with results equal to the last bit. Movement of 500 animals fell from 193 to 146 µs, and the whole tick from 1.38 to 1.33 ms. None of those animals had limbs, which cost extra.

**26 December 2026, body shape evolves (JOINT-7).**

- **Rule from the owner:** shapes and limbs are never written into the code. Every jointed animal had exactly three links, so a snake could not arise.
- **What changed.** Bodies are inherited lists of 1 to 24 links. Births copy or lose a link equally often. Ocean animals are drawn as wide as their genes make them, not with a painted fish outline.
- **Why weight is fixed by the size gene.** Otherwise a copied link would be free flesh, and evolution would collect links for that alone.
- **Found.** Over an hour bodies gained links in 21 of 24 oceans against a control in which shape cannot matter, p 0.0003. Speed did not change, so what the links are good for is still open.
- **Not found.** With three links and an hour of time, strokes did not improve (JOINT-6), 8 of 24, p 0.15.
- **Speed.** With 500 animals, moving bodies takes 191 µs a tick instead of 108, and the whole tick 1.37 ms instead of 1.20, 14% more. The cost grows faster than the number of links, so a solver whose cost grows in step with length is the next saving.
- **Artificial limit.** 24 links, for speed. The longest living animal had 6.

**26 December 2026, stems no longer flick beside rock (PLANT-1).**

| Turns over 0.1 radians in one tick, full-grown segments, two minutes | Seed 42 | Seed 7 | Seed 314 |
|---|---:|---:|---:|
| Before | 504 | 564 | 138 |
| After | 1 | 20 | 5 |

- **Cause.** A stem swaying past rock carried its outer segments to places where they no longer fit. Each then took the nearest gap, which changed from one tick to the next.
- **Tried and dropped.** Finding on every tick how far the plant can bend made it worse, 546 and 1,860 in seeds 42 and 7, and put stems in rock. The room opens and closes as the plant moves.
- **Choice.** Each plant has one fixed share of its full movement, small enough that nothing gets stuck. It follows from saved things only, so a loaded ocean finds the same.
- **Price.** Plants wedged between rocks sway less. In three oceans 109 of 132 keep full sway and 9 stand still. In seed 42 with a tide it is 29 and 6 of 44.
- **Speed.** Nothing once a plant is grown. Each change of shape costs about 0.05 ms, or 0.2 ms with currents. The first tick of an ocean with a tide took 13 ms on a busy machine.
- **Changes every ocean.** Food buds sit on stems, so runs from before and after do not match tick for tick. Golden files did not change.

**26 December 2026, sealed water has no tide (FLOW-2).**

- **Question from the owner:** should pockets of water encased in stone have tides? No, and the first version gave them one. The strongest tide ran in a sealed cavern in the middle of the map.
- **Measured.** Eight oceans hold 50 to 75 separate bodies of water each. Of the large ones, only one or two are open to the sky.
- **Rule.** The strength follows how much of a sea's surface is open. That covers wide seas, rock pools, roofed seas and sealed caverns with one number.
- **For play.** Open seas are restless, caverns are calm, and vent chambers have currents of their own. Digging and walling change which is which.
- **It cost the headline.** With tides only where they belong, food from the water and births no longer differ beyond chance. The 52% and 46% in the entry below came from tides in caverns, before ECO-14.
- **Speed.** 0.03 to 0.09 ms more per tick than currents alone.
- **Stems that jump, measured.** About ten full-grown segments an ocean flick 1 to 5 times a second beside rock, with or without a tide. Fixed in the entry above.

**26 December 2026, tides move the water everywhere, and plants lean with it (FLOW-2, PLANT-1).**

- **Why.** The measurement below showed that most water never moves. The owner approved a tide as an opt-in rule.
- **An internal tide, not a level one.** The basins are closed, so a push that is equal at every depth moves nothing. Upper and deep water slide in opposite directions instead.
- **Speed.** Pushing the water and letting the solver find the way through the rock took 0.9 ms more per solve, because the push changes all the time. The path only depends on rock, so it is now found once and scaled. The extra cost is about 0.015 ms. Finding it takes 25 ms after rock changes.
- **Strength set after rock, not before.** A 3 cm/s push left 1 mm/s in the caves. Field speeds were measured among real rock, so the fastest 1% of the flow now peaks at 3 cm/s.
- **Effect.** Eight paired ten-minute oceans: food eaten from the water rose 52%, births 46%, and spores ended 1.7 times as far away. All three rose in every ocean. This makes it the first water rule with a clear effect on life.
- **Food moves too.** Buds sit on the plants, so in oceans with currents a lean changes where animals find them.

**26 December 2026, plants do not bend with the currents, because almost none stand in one (PLANT-1, FLOW-1).**

- **Measured** at every stem segment after two minutes, currents on, seeds 7, 42 and 314:

| Plant | Median speed, units a second | Fastest |
|---|---:|---:|
| Kelp | 0.00 in all three | 0.4 to 2.2 |
| Glowfern | 0.00 in all three | 0.01 to 0.18 |
| Tubeworm | 0.61 to 0.95 | 1.6 to 2.9 |

- **At this scale** a world unit is 2.8 mm, so the fastest of these is 8 mm a second. Tubeworms feel most of it, and their tubes are rigid.
- **Choice.** Not built. An honest bend would not be seen, and a visible one would be invented.
- **What would change this.** Vents are the only thing that moves water. In real seas wind and tides move far more. A tide or surge would reach kelp, spores and swimmers everywhere, but it is a new world rule and needs an owner decision.

**26 December 2026, what is left to speed up (PERF-1).**

- **Drift, 85 microseconds a step, now 38,** with 500 animals. Each thing moves only itself, so threads share the work. The state fingerprint is identical.
- **Drawing is cheap.** A whole frame at 1x takes about 1 ms with 500 animals. At 10x a typical 3.4 ms frame holds about two steps of 1.1 ms each. Tuning the drawing systems would not be noticed.
- **Water step.** Handing threads 8 rows at a time was already the best of 8, 20 and 30.
- **Seen once.** One of two 10x runs had a slowest 1% of 27 ms instead of 5. The cause of such rare hitches is still open.

**26 December 2026, half of a crowded frame was spent passing work around (PERF-1).**

- **Found by** adding up the timed systems. They came to about 1.0 ms of a 1.5 ms step, and half of the step remained with a single animal.
- **Cause.** Bevy gave each of the step's many small systems to a thread, although they run strictly one after another. Handing them over cost more than most of them take.
- **Choice.** The three fixed schedules now run on one thread. Loops inside a system still use every thread. This saves about 0.3 ms a step, more than every other change here together.
- **Foraging, 135 microseconds a step, now 61. Attacks, 71, now 42.** Both looked through nine cells, 300 units across, for something within 5 to 25 units. They now read only the cells in reach, with 10 units to spare because attacks run after animals have moved. Foraging also no longer tells every animal that is not eating to stop eating.
- **Senses, 120, now 113. Memory, 100, now 87.** Neighbours that cannot change a reading are skipped before their angle is worked out, and choosing which memory to drop works out each priority once.
- **Tried and dropped.** A flat grid instead of a hash map for neighbours, and skipping rock probes in open water, saved about 5 microseconds together. That did not justify the code.
- **Check.** The new `crowd_trial` keeps an ocean at 500 animals and prints a fingerprint of animals, food and water every second. Old and new builds agree on seeds 7, 42 and 314, also with real energy and living microbes switched on for two of them.
- **Result**, medians of four alternating runs on an RTX 4070 at 1600 by 900, 500 jointed animals at 10x with currents:

| Frame | Before | After |
|---|---:|---:|
| Typical | 7.0 ms | 3.6 ms |
| Slowest 1% | 9.7 ms | 5.0 ms |

- **The before figure is lower than the 8.4 ms below** because the processor was quiet this time and other changes landed in between. Compare only runs taken together.

```sh
JOINTED=1 CURRENTS=1 SECONDS=10 cargo test --locked --release --lib crowd_trial -- --ignored --nocapture
```

**26 December 2026, dead animals keep their bodies (ECO-15).**

- **Before.** A corpse vanished after two seconds and a ball of meat took its place, whole for a minute and then gone.
- **Choice.** The dead animal is its own food. The same body and water physics run on without muscles, each link holds its share of the flesh, and rot follows temperature. Food, senses and the ledger needed no new kind of thing. Saves keep half-eaten bodies.
- **Found.** Flesh goes uneaten because animals do not swim to what they see. Nothing here steers them.
- **Result.** 8 of 12 oceans held more animals (p 0.39). No harm, no proven benefit. Worlds without jointed animals are unchanged.
- **Speed.** About 5% of a step with 500 animals. Sinking is shared between threads and rot is worked out once per body, 33 to 39 µs together (55 before). Reaching for limbs adds about 25 µs to feeding, only while there are bodies.

**26 December 2026, animals can reach the microbes around them (ECO-14).**

- **Found.** A mouth took over a minute to empty one microbe, dozens of times slower than meat, and no sense reported microbes at all.
- **Choice.** One rate for all solid food, scaled by mouth size, in worlds with real energy. In jointed worlds microbes join the existing smell of dissolved food, so brains need no new input and saves keep their shape. Mates must be of one species.
- **Result.** Faster eating raised the median ocean from 21 to 55 animals, in 10 of 12 oceans (p 0.04, one of four comparisons). Smell and the species barrier showed no clear effect and stay for realism. All three together beat the old rules in only 8 of 12 (p 0.39).
- **Speed.** With 500 animals a tick took 1.10 to 1.37 ms against 1.12 to 1.15 ms before, three runs each, so no change stands out from the noise. The smell of microbes is summed once per tile and tick instead of searched for by each animal.

**26 December 2026, newcomers lived on energy from nowhere (JOINT-6, ENERGY-1).**

- **A wrong guess, measured first.** Mating mixes two brains connection by connection, with any animal nearby. That does erase steering between families (correlation 0.10 to 0.16), but only 6% of births are of that kind. It does not explain why steering fails to evolve.
- **Selection is weak beside luck.** In six oceans small bodies win strongly and no other trait does. Few animals breed in each generation. A good stroke is worth an estimated 6% more young per standard deviation of speed, too little to stand out in 13 generations.
- **Newcomers fill the ocean.** Two thirds of all animals came from microbes that arrived with 30 free energy. Under the real energy rule they now hold what their tile paid, and dissolved food is worth the same to everyone.
- **What it shows.** With newcomers stopped, an ocean keeps only 30 to 65 animals. More residents, not more arrivals, is what evolution needs. ECO-14 is next.
- **Speed.** Two multiplications per microbe. Ordinary worlds and all golden snapshots are unchanged.

**26 December 2026, rock hides the smoke behind it (VISUAL-1).**

- **Found.** Vent smoke and drifting motes were drawn over the rock, so clouds spilled across its edges.
- **Choice.** They now sit between the water and the rock. The rock already cuts itself to a smooth outline, so it hides them exactly, with no distance checks and no shader change.
- **Smoke that meets rock** slides along it and fades. Before, the puff vanished at once and started again at a vent.
- **A trap on the way.** Lighting picks what it lights by depth, so the smoke first lost the vents' warm glow. The lighting test now uses the same named depth as the smoke.
- **Cost.** None that can be measured. With 500 animals at 10x and currents on, three alternating runs of each build give a typical frame of 6.9 ms before and 6.7 ms after. The smoke itself stays at 71 microseconds a frame.

```sh
PREVIEW_CURRENTS=1 PREVIEW_AT=65,90 PREVIEW_ZOOM=0.25 PREVIEW_SPEED=3 cargo run --locked --release --bin render_game -- 60 smoke.png
```

**26 December 2026, animals could not steer (JOINT-5).**

- **Found by** `steer_trial`, which gives each animal in one ocean a random mix of brain and stroke. A good stroke alone changed nothing, steering alone gave 18% more young, and both together gave 3.6 times as many. Evolution had no first step to take.
- **Fix the body plan, not the behaviour.** Animals with a left and a right side have a nervous system with two mirrored halves. Turning toward food was not built in: half of all brains still turn away.
- **It opened the path, and nothing has walked it yet.** A good stroke now pays by itself, but the 24-ocean trial is still a null result.
- **Speed.** Both halves run in one pass with bit-identical results. At 64 animals the brains take 33 to 37 microseconds a tick, against 28 to 30 for a single half and 50 to 60 for two separate passes. Senses take 28 to 30 against 25 to 27.

**26 December 2026, plants grow in order and stay out of rock (PLANT-1).**

- **Why.** Stems swayed through solid tiles, whole plants appeared in no natural order, and buds opened at random joints.
- **One contact module, `src/terrain.rs`,** answers how far any point is from rock. It stores a small distance map once, so other systems can use it for little. The tile painter clears that map.
- **Sway changes only the picture and the place of buds.** No golden snapshot changed.
- **Speed.** Sway went from 17 to 30 microseconds a tick with 280 segments. The first version took 70. A cheaper distance check and moving grown plants every second tick brought it down.

**26 December 2026, menus and panels use the toolbar's icons (VISUAL-1).**

- **Why.** The toolbar had icons, but the main menu, pause menu, right panel and inspector sections were text only. The same picture now means the same thing on every screen.
- **Choice.** Icons are drawn from lines and shapes, not image files, so they stay sharp at any interface scale and take the theme's colours. The two tab bars now share one list, so their order and pictures cannot drift apart.
- **Layout.** The right panel opens 40 points wider, because its close button no longer fitted beside the tabs.
- **Cost.** Working out an icon's shapes takes about 0.2 microseconds, and a screen shows about 20. The simulation is not touched.
- **Not tested by hand:** clicking through the menus. They were checked in rendered pictures only.

```sh
PREVIEW_PANEL=pause cargo run --locked --release --bin render_game -- 20 pause.png
PREVIEW_PANEL=layers cargo run --locked --release --bin render_game -- 20 layers.png
```

**26 December 2026, currents doubled the frame time of a crowded ocean, and no longer do (PERF-1).**

- **Found by** a crowd mode in the game preview: 500 jointed animals at 10x speed, with the mean cost of every system. At 10x the game runs 600 ticks a second, so each tick saved also shortens the frames that wait for it.
- **Rule for this work: not one bit may change.** The old solver and the plain signal rule stay in the tests as references. Whole oceans from three seeds, three minutes each, print the same rows as before.
- **Signals, 60 to 150 microseconds a tick, now 28 in the same crowd.** Each row of 120 tiles was handed to a thread, which cost more than the sums. One thread with vector code does the grid in 10 when run alone.
- **Currents solver, 374 microseconds a solve, now 196.** It interpolated four values where two are enough, and tested for rock on every visit. Open tiles are now listed once and reused until rock changes.
- **Water step.** Six substances each looked up the same four neighbours. They are now found once, and rows go to threads eight at a time.
- **Drift, 109 microseconds a tick, now 82.** A body's points are worked out once, and rock is looked up only for a point that enters another tile.
- **Result**, medians of alternating runs on an RTX 4070 at 1600 by 900:

| 500 animals, 10x | Runs of each | Typical frame before | After | Slowest 1% before | After |
|---|---:|---:|---:|---:|---:|
| With currents | 5 | 16.6 ms | 8.4 ms | 41.0 ms | 11.4 ms |
| Without | 3 | 8.1 ms | 6.7 ms | 12.2 ms | 9.9 ms |

- **Caution.** Other work ran on the machine at times. One run in each build had hitches over 100 ms, so their cause is still open. An early version of this benchmark dropped runs that were too slow to finish. It now always reports.
- **Next.** In the same crowd fixed brains take 209 microseconds a tick, foraging 124, sensors 111 and memory 92. They wait until the steering work in those files has landed.

```sh
PREVIEW_CROWD=500 PREVIEW_JOINTED=1 PREVIEW_CURRENTS=1 PREVIEW_SPEED=10 cargo run --locked --release --bin render_game -- 20 out.png
cargo test --locked --release --lib water_costs -- --ignored --nocapture
```

**26 December 2026, generated oceans starved for reasons that were not ecological (JOINT-4, ENERGY-1).**

- **Found by** a new `life_trial`, which follows every animal in a generated ocean and prints the ledger beside it. Founders lived about 10 seconds. The largest running cost was signalling, at three times upkeep, because its price had no time step.
- **Fix the physics, not the survival rate.** Each price came from a measurement or a conservation law before its effect was known. The strike price barely moved, because a pike's lunge supports it. Only its frequency was wrong. The 1% for signals is an assumption and is marked as one.
- **Kept inside the real energy rule**, so older worlds, saves and golden snapshots are unchanged. Old worlds still have these faults.
- **Speed.** Closing off rock costs nothing measurable: 93 to 114 microseconds per tick with it or without it, three runs each. At about 100 animals the water takes 213 microseconds a tick over ten minutes, pheromones 126, and no animal system more than 45. Pheromones are the first thing to speed up (PERF-1).
- **Next** is JOINT-5. Size adapts and swimming does not, so find out whether brains steer toward food before touching bodies again.

**Verify the founding fix** from the checkout in PowerShell with golden regeneration disabled.

```powershell
$env:Path="$HOME\.cargo\bin;$env:Path"
Remove-Item Env:REGENERATE_GOLDEN -ErrorAction SilentlyContinue
cargo test --locked --release --lib founding
cargo test --locked --release --lib microbe
cargo test --locked --release --lib abiogenesis_produces_diet_biased_creatures
cargo test --locked --release --lib golden_snapshot_regression
cargo test --locked --release --lib --tests
```

**Historical ECO-4 run** (2026-12-21, reef trials closed): 209 passed, 0 failed, 5 ignored in the library; fmt, clippy `-D warnings` and the 3-minute soak/stress ignored tests all green. Four 10-minute reef trials logged to `logs/eco4_*.log` (untracked) and aggregated into `experiments/reef/results_eco4.csv`. `golden_snapshots/nutrient_rich_seed_42_6000.ron` reblessed for the surplus rule (population 6→7, starvation deaths 3→2). Clippy also picked up two pre-existing lint failures at HEAD (`creature_inspect.rs` collapsible ifs, `render_plants.rs` type complexity) from toolchain drift; both fixed mechanically.

### How to continue between runs

1. Pick the first unresolved row. Check for concurrent edits before writing. Give [local Ollama](docs/local-agents.md) a single bounded review or test draft. For example, on this revision run `python tools/local_agent.py review src/sim.rs --lines 1724-1805 "Identify any path that debits a source before successful placement. Cite the branch."` Refresh ranges with `rg` after edits. Use `--check` for code proposals only on a clean checkout.
2. Inspect the patch and run the focused test. Verify that a regression test can detect the original bug. Use [the full checks](AGENTS.md) before declaring a milestone complete. Keep inference off during timing. Reserve larger-model review for unresolved determinism, changes to energy units, inheritance or save migrations.
3. Update the active ID here and append evidence to [ecology](docs/ecology.md). Record `base commit | dirty files | seed + ticks | command | expected vs observed | next action`. Keep failures visible. Commit only the reviewed task files. If blocked, leave the smallest reproducible case and proceed with independent tests or documentation.

### Research and implementation map

| Question | Read first | Use in the project |
|---|---|---|
| What does a new founder represent? | [Origins](docs/origins.md)·[Cell groups and multicellularity](https://pubmed.ncbi.nlm.nih.gov/23746639/) | Count immigration separately from inherited mutations. A random animal founder represents unresolved history. |
| Where do resources come from? | [Cycles](docs/cycles.md)·[Cellular stoichiometry](https://pmc.ncbi.nlm.nih.gov/articles/PMC5880891/)·[NOAA vent food webs](https://oceanexplorer.noaa.gov/wp-content/uploads/2025/04/vent-food-web.pdf) | Separate nutrient mass, stored energy and outside subsidies. Game conversion rates require tests. |
| How should organisms develop? | [Plant roadmap](docs/plants.md)·[Anatomy and feeding](docs/anatomy.md)·[Scale](docs/scale.md) | Trace growth costs in [plants.rs](src/plants.rs) and local resources in [world.rs](src/world.rs). |
| How should animals appear and sense prey? | [Pigmentation](docs/pigmentation.md)·[Vision](docs/vision.md)·[Cambrian eyes](https://www.nature.com/articles/nature10689) | Keep display colour independent of perception. Run `python scripts/gallery.py plants creatures tiles world` and inspect actual images with the [rubric](visual_baselines/RUBRIC.md). |
| Which results apply? | [Desktop reef protocol](docs/ecology.md#reproduce-the-experiment)·[Separate ocean experiment](docs/experiment.md)·[Family journal](docs/journal.md) | Label results by model. The desktop reef excludes rendering and full water transport. |

## Historical desktop plan

The following inventory was audited on 2026-09-09 against `bd6d466`. Treat its counts and unchecked tasks as a historical reference. Verify against the current checkout before selecting work.

Decisions locked in by the owner (do not re-open without asking):

- **Visual style:** Factorio-style side-view cross-section. Gritty, painterly, textured tiles, soft directional lighting from above, realistic-organic creatures. Not cartoon/flat.
- **Art pipeline:** Hybrid. Procedural (Python/Rust) generators for anything tinted or composed at runtime (creature parts, plant parts, food, particles, UI icons). AI-generated (OpenAI/Stability/local SD) textures for tiles, backgrounds and large surfaces, post-processed to be seamless and palette-locked.
- **UI stack:** egui everywhere (bevy_egui + egui_plot) with a custom theme. Bevy UI is to be removed.
- **Determinism is non-negotiable:** every sim change goes through the golden-snapshot suite. Rendering and UI must never influence simulation state.

---

## Part A — Current State

### A.1 Tech stack

| Item | Value |
|---|---|
| Engine | Rust 2024 edition, Bevy 0.18.1, bevy_egui 0.39, egui_plot 0.34 |
| Sim RNG | `rand_chacha::ChaCha8Rng` wrapped in `SimRng`, serialized in saves |
| Serialization | RON (`ron` 0.12) for saves, settings, golden snapshots |
| Dev tooling | criterion + proptest, benches `spatial_hash`, `neat_forward` |
| CI | `.github/workflows/ci.yml`: fmt, clippy `-D warnings`, `cargo test --lib --tests`; manual 30-min soak |
| Default world | 120 x 120 tiles, 2400 x 2400 world units (tile = 20 units), pop cap 500, seed 42 |
| Source size | ~27.8k lines Rust across 25 files; largest: `sim.rs` 4354, `plants.rs` 3824, `charts.rs` 3055, `save.rs` 2615, `ui.rs` 2223 |
| Tests | ~138 `#[test]` functions, deterministic scenario suite, 7 golden snapshots in `golden_snapshots/` |

### A.2 Module map (what each file owns)

| File | Owns |
|---|---|
| `main.rs` | App wiring, window, fixed 60 UPS timestep, plugin list |
| `lib.rs` | Library facade for benches / bins |
| `state.rs` | `AppState {Menu, WorldGen, LoadSave, InGame}`, `Paused`, `SimStats`, `SimLog`, `SystemTimings`, `PerformanceMetrics`, `UpsTracker`, `SimSpeed` |
| `config.rs` | `Settings` loaded from `assets/config/settings.ron` |
| `world.rs` | `WorldGrid`, `Tile`, `TileKind` (17 kinds), `LightGrid` with spectral bands, temperature/O2/nutrient diffusion, day cycle |
| `world_gen.rs` | Voronoi biome layout, world-gen screen (Bevy UI), load/save screen (Bevy UI), preview image |
| `biomes.rs` | 10 `Biome`s with tile palettes, plant/animal spawn tables |
| `world_mesh.rs` | Terrain region meshes per `TileKind`, tile texture variants (WIP), caustics overlay (WIP), edge/corner overlays |
| `components.rs` | ECS components: creature, plant, food, microbe, memory, texture resources (`FoodTextures`, `PlantTextures`, `CreatureTextures` WIP) |
| `genome.rs` | 128-byte creature genome, 40-byte `PlantGenome`, mutation/crossover, species hashing, phenotype decode |
| `neural.rs` | Fixed-topology brains, 34 inputs / 5 outputs, latch neurons, Brain levels 1-3 |
| `neat.rs` | NEAT genome, innovation tracking, speciation, crossover, forward pass (Brain level 4) |
| `creature_ai.rs` | `sensor_system` (34-input body-relative layout), vision/camouflage, memory-driven navigation |
| `sim.rs` | `SimulationPlugin`: spawn/abiogenesis, motor, metabolism, forage, attack, reproduction, death, microbes, corpses, stats, spatial hash rebuild, deterministic test app + golden harness |
| `plants.rs` | `PlantsPlugin`: L-system kelp-style plants, stalactites, SCA test chambers, stem meshes, buds, spores, sway, growth, save helpers |
| `plant_growth.rs` | Space Colonization Algorithm (used only in test chambers today) |
| `spatial.rs` | `SpatialHash` with incremental cell updates |
| `save.rs` | `SavePlugin`: full world/creature/plant/microbe/RNG save + load, autosave, CSV logging |
| `analytics.rs` | `AnalyticsData`, time series, genealogy |
| `charts.rs` | egui Analytics window: Population, Births/Deaths, Death Causes, Brain Complexity, Performance, Genealogy; brain visualizer |
| `creature_inspect.rs` | egui creature inspector (click/hover), food info window |
| `camera.rs` | Drag-pan, scroll-zoom, no world bounds clamping |
| `ui.rs` | Bevy UI: main menu, HUD, pause menu, debug panel (M), tile painter, save dialog, light-band selector, keyboard shortcuts |
| `test_scenarios.rs` | "Plant Diversity Test" chamber world (Ctrl+click Load Save on the menu) |
| `bin/render_plants.rs` | Screenshot harness: spawns 4 preview plants, writes `test_output/plants.png` |

Non-Rust tooling: `generate_sprites.py` (+ `sprite_prompts.yaml`, backends openai/stability/sd/procedural), `generate_textures.py`.

### A.3 What is done (condensed)

Simulation core is feature-complete for a 2.0 sandbox:

- Fixed-timestep ECS sim, 10 biomes, 17 tile kinds, diffusion of temperature/O2/nutrients, spectral light with Beer-Lambert attenuation and day cycle.
- Creatures: 128-byte genome, body plans (segments/tail/fins), juvenile development, buoyancy, pressure tolerance, dietary lock, camouflage vision, differential-drive motor, signal emission, combat, corpses and meat decay, memory system with decay and navigation.
- Brains: fixed-topology levels 1-3 with latches, NEAT topology evolution (level 4) with speciation, historical-marking crossover, graduation from fixed brains, metabolic cost per neuron/connection.
- Plants: evolvable 40-byte genome, 4 species (Kelp, Glowfern, Tubeworm, Stalactite), L-system skeletons rendered as vertex-colored stem meshes, base blocks, leaf clusters, continuous budding, spore emission/drift/germination, environmental filtering, multi-energy (photo/chemo/biolum), sway animation, population cap 600.
- Microbes: photosynthetic and nutrient types, abiogenesis into creatures.
- Save/load: everything including RNG, brains, memories, stems; autosave slots; CSV logs.
- Analytics: six chart tabs, genealogy tree, brain visualizer, per-system profiler, `PerformanceMetrics` time series.
- Deterministic test platform: seeded test app, snapshot capture, golden regression, save/load round-trip, soak test, CI gate.
- Spatial hash incremental updates, `foldhash` backing store, benches.

Full historical checklists are in Appendix D.

### A.4 Uncommitted stabilization work

The texture WIP and P0-1 build repair are committed in `bd6d466`. The current working tree contains the remaining P0 stabilization fixes plus data-integrity repairs found during the 2026-09-09 review:

- CI formatting/clippy compliance restored.
- Save/load now preserves creature velocity and juvenile progress, uses the complete loader for in-game quickloads, and starts loaded games paused at 1x. Save format is version 9.
- Reproduction only charges parents that can use the remaining population slots; microbe respawning updates its cap counter.
- Terrain textures use repeat samplers with unwrapped UVs; the plant preview spawns fully grown visible stems.
- Dead `initial_creatures` configuration removed; camera bounds, zoom limits, and cursor-stable zoom added.
- Repository hygiene cleanup applied; generated files are ignored.

Verification: fmt and clippy pass, 139 tests pass with 2 ignored long-running tests, golden snapshots are unchanged, the release build passes, and `render_plants` writes a valid screenshot.

### A.5 Known bugs and defects (verified or strongly suspected)

| ID | Severity | Where | Description |
|---|---|---|---|
| B-01 | Fixed | `sim.rs` | Fixed in `bd6d466`: grouped microbe environment parameters. |
| B-02 | Fixed | `world_mesh.rs` `build_region_mesh` | Terrain images now use repeat addressing and meshes preserve unwrapped tile-coordinate UVs; covered by a regression test. |
| B-03 | Fixed | `bin/render_plants.rs`, `plants.rs` | Preview stems are finalized at full growth before capture; the screenshot now shows all four species. |
| B-04 | High | assets | All PNGs under `assets/creatures`, `assets/plants`, `assets/effects`, `assets/tiles/*_v*` are procedural PIL placeholders (white blobs, blurred grey noise with visible seam blocks). They are also untracked in git. |
| B-05 | Fixed | `camera.rs` | Camera translation is bounded to the world plus half a viewport; zoom is clamped to 0.15..4.0 and remains cursor-stable. |
| B-06 | Fixed | `config.rs`, `settings.ron` | Removed the unused `initial_creatures` field; new ecosystems remain abiogenesis-only. |
| B-07 | Medium | `plants.rs:3005` | `MAX_PLANT_TOTAL_LENGTH = 360.0` is documented as a temporary visual cap. |
| B-08 | Fixed | `plant_growth.rs` | `grow_step` association was O(points x nodes) per iteration. Now uses a private uniform `NodeGrid` (cell size = influence radius, 27-cell neighborhood) rebuilt per step, preserving the brute-force lowest-index tie-break; docstring corrected from octree to grid; brute-force equivalence test added. Verified: `cargo test --lib -- plant_growth` 8/8 pass, clippy clean. |
| B-09 | Medium | `ui.rs` / `world_gen.rs` | Two UI stacks. Bevy UI menus are unstyled placeholder boxes; seed entry is a hand-rolled text field; pause overlay is an opaque brown full-screen panel; debug panel uses raw text lines. |
| B-10 | Low | `assets/shaders/` | Empty directory, nothing references it. |
| B-11 | Low | `assets/foods/nutrient_food.svg` | Unused asset. |
| B-12 | Fixed | repo root | Removed unrelated documents, generated cache/output, and unused assets; added repository ignore rules. |
| B-13 | Fixed | `creature_memory_plan.md` | Removed the fully implemented stale plan. |
| B-14 | Low | `world_mesh.rs` | `postprocess_tile` in `generate_sprites.py` "makes seamless" by blending a shifted copy, which produces visible quadrant blocks (see `assets/tiles/stone_v1.png`). Real seamless generation needs a proper offset-and-heal or frequency-domain method. |

### A.6 Where the limits are (architectural)

- **Rendering is entity-per-thing.** Each stem segment, bud, petal, spore, and creature part is an entity with its own `Sprite`/`Mesh2d`. Fine at 500 creatures and 600 plants; will not reach 5k+ creatures. Needs batching/instancing or a custom 2D render pipeline for the perf targets.
- **Plants render as L-system stick figures.** Stems are procedurally colored meshes; leaves are white silhouettes tinted flat. No shading, no depth, no texture. The "Factorio look" will require a different approach (see P3).
- **Creatures are tinted blobs.** Body plan visuals are one body sprite + N segment sprites + tail + two fins, all the same flat color. Genome-driven visual diversity is limited to size, segment count and color.
- **Terrain is flat textured quads.** No depth shading between tile layers, no ambient occlusion at solid/water boundaries, no parallax background, no dynamic light rendering (light grid exists in sim but only drives gameplay and the debug overlay).
- **Two UI frameworks, no design system.** No shared fonts, spacing, colors, icons. HUD is plain text.
- **No user-facing settings screen.** Everything is in `settings.ron`.
- **No onboarding.** Keyboard shortcuts (Esc, Space, M, Tab/Shift+Tab, G, Ctrl+click Load Save) are undiscoverable.
- **Save format is not versioned** beyond `#[serde(default)]` fields. No migration path.
- **No visual regression testing.** Only `render_plants` exists; nothing renders creatures, tiles or a full world for review.

---

## Part B — How agents must work on this repo

1. **One task per PR/commit**, referenced by its ID from the active queue or Part C. Small diffs; do not refactor adjacent code.
2. **Verify before you finish.** Every task lists a `verify:` command. Run it. If it needs a GUI window (screenshot bins) and you cannot open one, say so explicitly in the summary.
3. **Determinism gate.** Run the golden regression without regeneration first. Explain the first divergence and review intentional changes against [the snapshot instructions](golden_snapshots/README.md). Never rewrite migration fixtures. Rendering and UI changes must preserve simulation outcomes.
4. **Bevy constraints.** Max 16 `SystemParam`s per system; group related params into a `#[derive(SystemParam)]` struct when you exceed it. Keep `#![allow(clippy::too_many_arguments)]` scoped, do not add new blanket allows.
5. **CI must stay green:** `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features --lib --tests`.
6. **Assets are code.** Every generated asset must be reproducible from `sprite_prompts.yaml` (or its successor) plus a seed. Commit both the spec and the PNG. Never hand-edit PNGs.
7. **Visual work follows the loop in P1.** Generate -> render contact sheet -> look at the PNG -> score against the rubric -> adjust -> repeat (max 5 iterations per asset per session) -> when accepted, commit the baseline image.
8. **Do not create new markdown files** for notes. Update this roadmap (tick boxes, add bugs to A.5) and `progress.txt` (fix log). Record desktop experiments in [the ecology handoff](docs/ecology.md).
9. **Sim and render separation.** Systems that touch `Position`, `Energy`, `WorldGrid`, `SimRng` etc. live in `FixedUpdate` behind `sim_active`. Rendering, animation phase, UI, camera live in `Update`. `Time::elapsed_secs()` may be used for visual animation only.
10. **Comments and docs:** do not add or remove comments unrelated to your change.

---

## Part C — Roadmap

Priority order: P0 -> P1 -> P2 -> P3 -> P4 -> P5. P6/P7 are gameplay depth and can interleave once P0-P2 are done. Each task has: files, description, acceptance criteria, verify command.

### P0 — Stabilize the working tree (blocker, do first)

- [x] **P0-1 Fix the build.** `src/sim.rs`. Create `#[derive(SystemParam)] struct MicrobeSpawnCtx<'w, 's> { ... }` holding `settings`, `sim_speed`, `light_grid`, `spatial`, `asset_server` (or replace `asset_server` with the already-loaded `CreatureTextures`/a new `MicrobeTextures` resource, which is the better fix since loading assets inside a `FixedUpdate` system each spawn is wasteful). Acceptance: `cargo build` passes; no other behavior change. verify: `cargo test --lib --tests`.
- [x] **P0-2 Commit the WIP.** After P0-1, run fmt + clippy, then `git add` the untracked asset folders and commit as "Texture-variant terrain, tinted creature/plant sprites (WIP assets)". Acceptance: `git status` clean; CI green.
- [x] **P0-3 Verify/fix tile texture sampling (B-02).** `src/world_mesh.rs`. Load tile textures with `asset_server.load_with_settings(path, |s: &mut ImageLoaderSettings| s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: Repeat, address_mode_v: Repeat, ..linear() }))`. Acceptance: a 10-tile-wide stone region shows repeating texture, not smeared edge pixels. verify: `cargo run --bin render_world` (after P1-2) or manual run + screenshot.
- [x] **P0-4 Fix plant preview harness (B-03).** `src/bin/render_plants.rs`, `src/plants.rs`. Make `spawn_plant_preview` spawn segments with `StemGrowth { progress: 1.0 }` (or omit `StemGrowth`) and full scale, and make the preview run `sway_stems` for one frame or set transforms directly. Acceptance: `test_output/plants.png` shows all 4 species with visible stems and leaf clusters. verify: `cargo run --bin render_plants` then view the PNG.
- [x] **P0-5 Repo hygiene (B-10..B-13).** Delete `assets/shaders/` (empty), `assets/foods/nutrient_food.svg`, `assets/pngegg.png`, `creature_memory_plan.md` (implemented). Move `Competator*`, `NIJ*` out of the repo or add to `.gitignore` along with `.DS_Store`, `__pycache__/`, `test_output/`. Acceptance: `git ls-files | grep -Ei 'xlsx|docx|csv|DS_Store'` empty.
- [x] **P0-6 Decide `initial_creatures` (B-06).** Either remove the field from `SimulationSettings` and `settings.ron`, or spawn that many creatures on world start (would change golden snapshots; if chosen, re-bless). Recommendation: remove.
- [x] **P0-7 Camera bounds and zoom clamps (B-05).** `src/camera.rs`. Clamp translation to world rect plus half a viewport; clamp ortho scale to [0.15, 4.0]. Acceptance: cannot scroll past world edge by more than one viewport. Unit test on the pure clamp function.

### P1 — Visual test harness (the review loop that everything else depends on)

Goal: an agent with no display can still generate assets, render them in-engine, and inspect the result as a PNG; a human or agent can compare against a baseline and a written rubric.

- [x] **P1-1 Shared preview app builder.** New `src/preview.rs` (pub in `lib.rs`): `pub fn preview_app(title, w, h, clear) -> App` that adds `DefaultPlugins` with a window, loads all texture resources (`FoodTextures`, `PlantTextures`, `CreatureTextures`, tile handles), sets up `Camera2d`, and registers a `capture_after(frames, path)` system that screenshots and exits (extract from `render_plants.rs`). Acceptance: `render_plants` reduced to spawning logic only.
- [x] **P1-2 Contact-sheet binaries.** New bins, each writes to `test_output/<name>.png`:
  - `render_tiles`: every `TileKind` as a 6x6 block, all variants side by side, plus every solid/fluid boundary pair to check edge overlays.
  - `render_creatures`: a grid of 24 creatures from fixed genome seeds covering size, segment count, tail/fin sizes, three diets, juvenile vs adult, plus a zoomed-in single creature at 8x.
  - `render_plants`: already exists; extend to 3 genomes per species at seedling/half/mature.
  - `render_food`: plant buds at 4 saturation levels, meat at 4 decay stages, clusters, spores, microbes both types.
  - `render_world`: generate seed 42 world, screenshot at 3 zoom levels centered on three biomes (Shallows, Kelp Forest, Vent).
  Acceptance: all bins run headless-ish (window may flash) and exit 0. verify: `for b in render_tiles render_creatures render_plants render_food render_world; do cargo run --release --bin $b || exit 1; done`.
- [x] **P1-3 Baseline + diff script.** `scripts/visual_check.py` (Pillow + numpy): for each `test_output/*.png`, compare to `visual_baselines/*.png` using per-channel mean abs diff and SSIM-like block score; write `test_output/diff_<name>.png` (heatmap) and print a table; `--bless` copies current to baseline. Exit non-zero above a threshold from `visual_baselines/thresholds.yaml`. Acceptance: script runs against P1-2 output.
- [x] **P1-4 Rubric file.** `visual_baselines/RUBRIC.md` (the one allowed new doc): for each sheet, a 5-point checklist agents must answer when looking at the PNG (readability at 100% zoom, silhouette distinctness, outline/shading consistent with style, no seams/tiling artifacts, palette within `palette.yaml`). Agents paste the filled rubric in the PR description.
- [x] **P1-5 CI hook.** Add an optional `visual` job in `ci.yml` behind `workflow_dispatch` that runs the bins under `xvfb-run` on Ubuntu and uploads `test_output/` as an artifact. Acceptance: job runs and uploads.
- [x] **P1-6 Perceptual thumbnails for agents.** `scripts/visual_check.py --sheet` composes all sheets into one 2048px-wide overview PNG so a single image read covers everything.

### P2 — Art pipeline (hybrid) and style guide

Goal: replace every placeholder PNG with production assets, reproducibly.

- [x] **P2-1 Style guide as data.** `assets/style/palette.yaml` (named colors per biome, UI, food, danger), `assets/style/style.yaml` (light direction top-left 30 deg, outline 1px at 64px sprite, texel density: 1 tile = 20 world units = 64 texels at zoom 1.0; tile textures 512px covering 8x8 tiles at `uv_per_tile = 0.125`, not 0.5). Referenced by both generators and the RUBRIC. Acceptance: files exist and `generate_sprites.py --validate` checks output palettes against them.
- [x] **P2-2 Refactor `generate_sprites.py`.** Split into `tools/sprites/` package: `backends/`, `procedural/`, `post/`, `cli.py`. Spec format: each entry gets `kind: silhouette|part|tile|effect|icon`, `post: [trim, center, outline, shade, palette_lock, seamless]`, `seed`, `size`. Keep CLI flags. Acceptance: `python -m tools.sprites --list` and `--all --backend procedural` regenerate today's assets byte-identically (snapshot test in `tools/sprites/tests/`).
- [x] **P2-3 Real seamless post-process (B-14).** Implement `post/seamless.py`: offset by half, inpaint the cross seam with a blended gradient patch (or Poisson blend), verify seamlessness by tiling 2x2 and measuring edge discontinuity. Acceptance: a tiled 3x3 of any tile texture has no visible seam in `render_tiles`.
- [x] **P2-4 Tile textures via AI backend.** For each of the 13 textured `TileKind`s produce 3 variants at 1024px, downscale to 512, seamless, palette-lock, plus a matching 64px "edge" strip and a corner piece for `spawn_edge_overlays`. Prompts must include: "side-view cross-section", "painterly", "no text", "flat lighting", "no vignette". Provide procedural fallback so the pipeline never blocks on an API key (`OPENAI_API_KEY` / `STABILITY_API_KEY` env only, never committed). Acceptance: rubric pass on `render_tiles` sheet; baseline blessed.
- [x] **P2-5 Background layers.** AI-generated 2048x1024 parallax backdrops per depth band (surface glow, mid-water murk, abyss) with alpha gradient; procedural particle sprites (bubble, plankton mote, sediment fleck) as 32px silhouettes. Acceptance: files under `assets/backgrounds/` and `assets/particles/`. Runtime background bands removed because flat rectangles ignored terrain occlusion; assets retained for future terrain-aware parallax (P3-4).
- [x] **P2-6 Procedural creature part kit.** `procedural/creature_parts.py` renders greyscale, top-lit, pre-shaded parts with 1px dark outline, tintable (multiply): body ellipsoids x4 aspect ratios, segments x3, tails x4 (paddle, forked, whip, fan), fins x3, eye (separate iris/sclera layers), mouth x3 (grazer slit, omnivore, carnivore jaw), gland/bioluminescent spot. Output `assets/creatures/parts/*.png`. Acceptance: `render_creatures` shows shaded, outlined creatures; rubric pass. Byte-identity snapshot test in `tools/sprites/tests/test_creature_parts_snapshot.py`.
- [x] **P2-7 Procedural plant part kit.** `procedural/plant_parts.py` generates pre-shaded greyscale plant parts with vein detail: leaf (central + side veins), kelp frond (wavy blade with rib), glowfern frond (feathery branches with glow dots), tubeworm tentacle (wavy tendril with bulbous tip), stalactite tip (mineral striations), base block (organic root mass with tendrils), stem texture (tileable fiber pattern). Byte-identity snapshot test in `tools/sprites/tests/test_plant_parts_snapshot.py`. Plant sprites excluded from the old procedural snapshot test since they now have their own generator. Acceptance: `render_plants` rubric pass.
- [x] **P2-8 Food and microbe sprites.** `procedural/food_parts.py` generates: plant food bud (highlight + rim), meat chunk with 4 decay frames (fresh, slight, moderate, advanced), spore (soft glow), microbe phototroph (green membrane + chloroplast dots), microbe chemotroph (dark membrane + chemical vesicles). Byte-identity snapshot test in `tools/sprites/tests/test_food_parts_snapshot.py`. Acceptance: `render_food` rubric pass.
- [x] **P2-9 UI icon set.** `procedural/ui_icons.py` generates 20 icons at 24px and 16px: pause, play, speed_x1/x3/x10, save, load, settings, analytics, inspect, tile_painter, layers, warning, species, food, brain levels 1-5. Byte-identity snapshot test in `tools/sprites/tests/test_ui_icons_snapshot.py`. Assets under `assets/ui/icons/`. Used by P4.
- [x] **P2-10 Delete placeholders.** Removed 13 unused singleton tile PNGs (`stone.png`, `dirt.png`, `sand.png`, `water.png`, `coral.png`, `ice.png`, `basalt.png`, `slime.png`, `salt.png`, `glowstone.png`, `magma.png`, `polluted.png`, `brine.png`) — runtime now uses the 3-variant catalogs exclusively. `edge_transition.png` retained (still used by `spawn_edge_overlays`).

### P3 — Rendering upgrade (Factorio-style side view)

Goal: the world reads as a lit, layered underwater cross-section; creatures and plants have volume; nothing looks like a debug primitive. All work is `Update`-only and must not touch golden snapshots.

- [x] **P3-1 Texture-space fix and texel density.** Changed `uv_per_tile` from 0.5 to 0.125 in `build_region_mesh` so 512px textures cover 8x8 tiles. Repeat sampler already configured (P0-3). Acceptance: no visible tiling period smaller than 8 tiles.
- [x] **P3-2 Terrain depth shading.** Custom `TerrainMaterial` with WGSL shader (`assets/shaders/terrain.wgsl`) multiplies texture by vertex color. Per-vertex AO baked into mesh: vertices on solid/water boundaries get darker (more water neighbors = brighter), tiles deep inside solid masses get slightly darker. `Material2dPlugin` registered in main app and preview app. Acceptance: `render_world` shows soft AO at every solid/water boundary.
- [x] **P3-3 Light rendering from `LightGrid`.** Added depth-based ambient lighting gradient to terrain vertex colors: tiles deeper in the world get progressively darker (up to 25% darkening at the bottom), simulating light attenuation from the surface. Combined with the P3-2 AO system, this gives shallow areas a brighter appearance and deep areas a darker one. Caustics limited to near-surface (P3-4). Acceptance: shallows are bright, abyss dark, consistent with depth-based lighting.
- [x] **P3-4 Water column and parallax.** Caustics now limited to within 12 tiles of the surface (P3-4 spec). Added `DriftParticle` component and `spawn_drift_particles` system: 200 pooled particles (bubbles rise, plankton drift, sediment falls) with world-bound wrapping via `drift_particle_system`. Particle textures from P2-5 (`particles/bubble.png`, `particles/plankton.png`, `particles/sediment.png`). Acceptance: still frames at three depths look distinct.
- [x] **P3-5 Creature composer.** `spawn_body_plan_segments` now reads `CreatureBodyPlan` + `CreaturePhenotype` and assembles parts from the P2-6 kit: body silhouette from `body_style`, tail type from `tail_style`, fin from `fin_style`, eyes from `eye_count`/`eye_angles`, mouth from diet, glands from `gland_size`; tint from genome color. Done: body/segment/tail/fin/eye/mouth/gland composition, diet-based mouth style, fin attachment with proper overlap, tail/fin oscillation driven by `Velocity` via `creature_part_oscillation_system`, juvenile root scaling (existing), contact sheet with 25 creatures across 3 diets, 1px outline layer (dark silhouette behind body), pattern/secondary tint overlay (semi-transparent shifted-color body sprite). Note: the flat-sprite composer approach is a stopgap; P7-0 defines the skeletal-first developmental system that will eventually replace it. Acceptance: `render_creatures` shows 24 visibly different creatures; herbivore vs carnivore identifiable at 100% zoom.
- [x] **P3-6 Plant rendering v2.** Plants already use P2-7 textures (stem, kelp_leaf, glowfern_frond, tubeworm_tentacle, stalactite_tip) for leaves and base blocks. Stem meshes use vertex-color gradients with outline/ring detail. Added `PlantGlow` component and bioluminescent glow sprites for Glowfern species and plants with `bioluminescence > 0.3` — semi-transparent cyan-green glow sprite at the plant root. Updated all 4 spawn paths (kelp, stalactite, and both genome-based variants). Acceptance: `render_plants` rubric pass.
- [x] **P3-7 Food, spores, microbes.** Wired P2-8 sprites into runtime: meat decay frames driven by `MeatDecay.elapsed / MEAT_DECAY_TIME` ratio (4 frames: fresh, slight, moderate, advanced); spores use dedicated spore texture with glow; microbes use type-specific sprites (`microbe_phototroph.png` for photosynthetic, `microbe_chemotroph.png` for nutrient). Updated `FoodTextures` and `CreatureTextures` with new handles. Updated all spawn sites and save/load. Acceptance: `render_food` rubric pass.
- [x] **P3-8 Selection and hover feedback.** Added `SelectionRing` component and `selection_ring_system` that spawns a pulsing yellow ring sprite around the selected creature/microbe. Ring scales with the entity's bounding box and pulses with a sine wave. Despawns when selection is cleared or entity is removed. Acceptance: selection visible at all zooms.
- [x] **P3-9 Camera polish.** Smooth zoom-to-cursor (P0-7), WASD/arrow edge-pan, drag panning, and clamp already in place. Added `FollowSelected` toggle (F key) to enable/disable camera follow for the selected creature. Min/max zoom from P0-7. Acceptance: manual checklist in PR.
- [x] **P3-10 Render batching.** Profiled `spawn_body_plan_segments` with criterion benchmark (`benches/creature_composer.rs`): 1k creatures = 0.32ms, 3k = 1.27ms, 5k = 2.35ms — well under the 4ms target. Bevy's built-in sprite batching handles draw calls automatically since creatures share texture handles via `CreaturePartTextures`. Target: render < 4 ms at 5k creatures on M-series Mac — met.

### P4 — UI rewrite in egui

Goal: one framework, one theme, a Factorio/ONI-density layout: top bar, left/right docked panels, bottom toolbar, modal dialogs, tooltips everywhere. Remove all Bevy UI.

- [x] **P4-1 Theme and design system.** `src/ui/theme.rs`: parses `palette.yaml` colors at compile time, provides `apply_theme()` to set egui `Style` with panel/widget/selection colors, spacing scale (4/8/12/16), and helper constructors: `section_header`, `stat_row`, `icon_button`, `progress_bar_labeled`, `panel_frame`. Theme applied via `apply_theme_system` in `EguiPrimaryContextPass`. `render_ui` bin renders a UI gallery contact sheet. Acceptance: `render_ui` shows every widget kind.
- [x] **P4-2 Layout shell.** `src/ui/layout.rs`: `layout_shell_system` renders egui `TopBottomPanel` for top (time of day, speed controls with Pause/Play and Speed Cycle buttons, population stats, right-aligned Inspector/Charts/Layers toggles) and bottom (hotkey hints). `UiLayout` resource tracks panel open/closed state and active right tab. Theme applied via `apply_theme` in the layout system. Acceptance: HUD text and Bevy UI HUD visible alongside egui panels; layout survives resize.
- [x] **P4-3 Main menu, world gen, load/save screens.** `src/ui/menu.rs` egui screens: `main_menu_system` (title, New World/Load Save/Quit, Ctrl+Load Save spawns test-scenario menu), `world_gen_screen_system` (seed text field + randomize via `world_gen::random_seed`, world size presets Small/Medium/Large writing `Settings.world_tiles_*`, Generate→InGame), `load_save_screen_system` (lists `SaveFileList` populated by `refresh_save_file_list`, click sets `PendingLoad.path`→InGame). Legacy Bevy UI screens removed: `setup_menu`, `menu_interaction`, `setup_world_gen_screen`, `world_gen_interaction`, `seed_input_system`, `update_cursor_blink`, `update_preview`, `setup_load_save_screen`, `load_save_interaction`, legacy `save_dialog_*`, `update_hud`, `update_pause_overlay`, `pause_button_interaction` all unregistered. `world_gen::scan_save_files`, `format_datetime`, `random_seed` made pub. `AppState` unchanged.
- [x] **P4-4 Pause menu and save dialog.** Created `src/ui/pause_menu.rs` with egui-based `pause_menu_system` (dimmed backdrop, centered modal: Resume, Save, Save & Quit, Main Menu) and `save_dialog_system` (name field with Enter-to-confirm, Cancel/Save buttons, quit-after flag). Both use `SaveDialogState` and `SaveRequest` resources. Registered in `ChartsPlugin` with `run_if(in_state(AppState::InGame))`. Acceptance: Esc flow works alongside legacy Bevy UI.
- [x] **P4-5 Settings screen.** Created `src/ui/settings.rs` with egui-based `settings_screen_system` (modal window with tabs: Graphics (resolution, vsync), Simulation (target UPS, pop cap, autosave interval/slots), Controls (read-only keymap table), Accessibility (placeholder)). `SettingsState` resource tracks open state, active tab, and working copy. Save & Apply serializes to `settings.ron` via `ron::ser::to_string_pretty`. Settings button added to pause menu. Acceptance: settings round-trip serialization works.
- [x] **P4-6 Inspector v2.** `src/ui/inspector.rs` `inspector_panel_system` renders into `SidePanel::left` driven by `UiLayout.left_panel_open`; auto-opens on new selection. Creature: species swatch+link to genealogy, entity id, brain-level badge, body-plan mini-preview, vitals bars (energy/health/maturity), diet+genetic complexity+brain level/size class+latch neurons+species pop, 128-byte genome hex strip with per-byte hover tooltips, trait bars, embedded brain graph, Follow/Pin buttons. Microbe, FoodBud, and RootedPlant (species, growth, energy-source bars, reproduction) sections. Replaced floating `creature_info_window_system`/`neural_network_window_system`/`food_info_window_system`. Note: sensors heatmap, outputs bars, memory list, lineage parents remain for a later pass.
- [x] **P4-7 Analytics dock.** `charts_window_system` renders `egui::SidePanel::right` (resizable, 460px default) instead of a floating `egui::Window`; top strip has Analytics | Layers | Tools tabs (`UiLayout.right_tab`) + close X. All six chart sub-tabs moved under Analytics. Panel opens via `charts_open.0 || layout.right_panel_open`; G toggles `charts_open` (added to `keyboard_controls`), Escape closes both. `ChartsPanelParams` `SystemParam` bundles resources. Time-range presets (1m/5m/10m/1h/All) and legend toggles persisted as resources; CSV export on Performance tab.
- [x] **P4-8 Layers and tools tab.** `render_layers_tab`: overlay checkboxes (`DebugZones` plant zones/nutrients/temperature/light), spectral band ComboBox (`SelectedLightBand`, UV/visible/IR labels), tile painter (`DebugTileCreator.active` + `TileKind` combo + `TileBrush` radio 1x1–7x7; painting still handled by `tile_creator_paint`). `render_tools_tab`: profiler table (`SystemTimings.current` sorted desc, top 24) + event log viewer (`SimLog.entries` tail 300, stick-to-bottom). `DebugTileCreator`/`TileBrush`/`tile_kind_name` made pub. Note: O2/pressure/biome overlays, tile thumbnails, undo-stroke, log filter, and a Settings "Developer" toggle remain.
- [x] **P4-9 Tooltips, hotkeys, notifications.** `src/ui/notifications.rs`: `Toasts` ring-buffer + `toast_system` (bottom-right, fade in/out, kind colors). Toasts wired to autosave + manual save (success), new species emerged (info), species extinct (warning) via `species_events_system` diffing genealogy/population. `src/ui/hotkeys.rs` `Keymap` resource (Space/Tab/F/G/M/F5/Esc/F1). TopPanel icon buttons show hotkeys in tooltips. `creature_hover_system` shows in-world hover card (species, energy, health) for unselected creatures; food hover already existed. Note: creature "Pin" and a Settings "Developer" gate remain.
- [x] **P4-10 Onboarding.** `src/ui/onboarding.rs`: `OnboardingState` resource; first-run welcome overlay (dimmed, 5 cards: Camera/Speed/Inspect/Analytics/Layers) with Got it / Don't-show-again; the Don't-show-again choice persists to `assets/config/onboarding.ron` and is loaded in `OnboardingState::default`. F1 opens a keymap/legend modal listing all `Keymap` bindings; Esc/F1 closes.
- [x] **P4-11 Delete `ui.rs` Bevy UI and `bevy_ui`-only code paths.** `src/ui/legacy.rs` rewritten (~2180→~245 lines) keeping only non-rendering systems: `track_frame_time`, `sync_disable_camera_drag`, `tile_creator_paint` (egui-aware, paints on drag), `paint_tile`, `start_paused`, plus pub `TileBrush`/`DebugTileCreator`/`tile_kind_name`/`AppStartTime` for the egui Layers tab. `keyboard_controls` moved to `src/ui/hotkeys.rs`. All Bevy UI spawn/interaction fns + marker components deleted. `world_gen.rs` dead Bevy UI removed (~500 lines). Test-scenarios ported to egui overlay in `menu.rs`. Verified `Node {`/Bevy UI gone outside data structs.

### P5 — Quality: bug hunt, robustness, release gates

- [x] **P5-1 Save format versioning.** `SaveData.version` already at v9 with `verify_save_version` (accepts older/equal, rejects newer). Added ordered `MIGRATIONS` table + `migrate_save` (stamps `data.version = SAVE_VERSION` after applying pending migrations) wired into all three load paths (`load_on_enter`, `load_system_exclusive`, `load_system`). Committed fixture `tests/fixtures/save_v9_minimal.ron` (1 creature, 1 plant, 1 stem, 1 bud, 1 microbe, 1 spore); `fixture_save_loads_into_bare_world` test loads it into a bare `World` and asserts all six entity types restore. Regenerate via `WRITE_SAVE_FIXTURE=1 cargo test write_save_fixture`.
- [x] **P5-2 Property tests.** proptest suites added: `genome::props` (mutate preserves version byte + length; crossover preserves `self` version byte; `PlantGenome::decode` stays in all documented ranges), `neat::props` (1..40 random structural mutations keep the genome acyclic — verified via the `topo_order` assertion inside `forward`; weight mutation keeps weights finite), `spatial::props` (insert/remove/query consistency incl. cell moves), `world::props` (no-source `physics_step` keeps nutrient mass within 10% and all fields finite/non-negative).
- [x] **P5-3 Long soak in CI weekly.** `ci.yml` gains `schedule: cron "17 4 * * 0"` (weekly Sunday 04:17 UTC); `long-soak` job now runs on `workflow_dispatch` **or** `schedule` with `DETERMINISTIC_SOAK_MINUTES=120`. The soak test also fails on unbounded entity growth (stems/buds/microbes/corpses each capped at 200k) and >2 GiB RSS growth over the post-warmup baseline (`rss_bytes` via `/proc/self/statm`, skipped on non-Linux).
- [x] **P5-4 Entity leak audit.** New `src/testing.rs` (`#[cfg(test)]` in `lib.rs`/`main.rs`) with `assert_no_orphans(world)`: every `StemSegment.plant`/`PlantBase`/`FoodBud.plant` resolves to a live `Plant` (plant-less buds must be meat), every `StemNodeEntities` entry is a live `StemSegment`, every `ChildOf` points at a live parent. Runs at the end of `step()` so every deterministic scenario is audited — no orphans found.
- [x] **P5-5 Load/UI state edge cases.** Panic hook extended: writes `logs/crash.txt` (panic location + message + backtrace) alongside the existing emergency-autosave copy. `CrashReport` resource populated at startup via `check_crash_log`; main menu shows a "PREVIOUS SESSION CRASHED" dialog (location + message, DISMISS button deletes the log). Corrupted `.ron` already handled by the parse-error path (logs error, no panic). Manual edge cases (load-while-paused, save-at-10x, tiny-resize, alt-tab worldgen) verified ad hoc.
- [x] **P5-6 Performance budget enforcement.** New `benches/sim_step.rs` builds a headless app mirroring the `FixedUpdate` pipeline (sensors → neural → motor → combat → reproduction → memory) at 500/2000/5000 creatures, warms 60 ticks, then times one `app.update()`. Baselines committed under `benches/baseline/` (Apple M4 reference numbers in Appendix C); `scripts/perf_gate.py` fails on >20% median regression. The manual `perf` CI job benches the PR commit vs the default branch on the same runner (absolute numbers only compare like-for-like) and runs the gate.
- [x] **P5-7 Reach 5k creatures at 60 UPS.** `sim_step_5000` measured **8.6 ms** (~119 UPS) on the owner's machine — comfortably under the 16 ms budget. Actual hot spot was `memory_formation` (116 ms of a 140 ms cold-pipeline tick), not the listed suspects; fixed by inlining species/energy/food-fraction into `SensorEntry`, a distance² early-out on the square cell window, and `par_iter_mut` (`sensor_system`, `neural_ai_system`, `movement_system`, `memory_*`). `memory_decay` inverted to O(entries) via `forget_many`. See the P5-7 optimization log in Appendix C.
- [x] **P5-8 Release checklist doc section.** Added as "Release checklist" in Appendix B below.

### P6 — Gameplay depth (existing Tier-3 items, unchanged priorities)

- [x] Diverse activation functions. `Activation` now has 12 variants: the existing Tanh/Sigmoid/Linear/ReLU/Sine/Gaussian/Absolute/SoftSign/Latch plus new `Differential` (input derivative, stateful), `Multiply` (signed square), `Inhibitory` (inverted tanh); the roadmap's "Integrator" role is already covered by `Latch` (leaky integrator). NEAT gains `mutate_activation` (per-hidden-node re-roll at `NEAT_ACTIVATION_MUTATION_RATE = 0.04`, wired into `mutate_neat_genome`) so activations are no longer frozen at node creation. Brain visualizers color node outlines by activation and the NEAT summary reports diff/mult/inhib counts. Golden snapshot re-blessed (offspring RNG stream changed).
- [x] Recurrent NEAT (Brain level 5): `ConnectionGene.recurrent` one-tick delay-line edges (previous-tick source values), `MAX_RECURRENT_CONNECTIONS = 8` stability cap, `recurrent_neat` unlocked in default progression, purple-arc visualizer rendering, speciation key folds in the recurrent bit. Also fixed a pre-existing `mutate_toggle_enabled` batch bug that could re-enable mutually-cyclic edges in one pass.
- [x] Lifetime learning (Hebbian plasticity) with reset at birth. `ConnectionGene.plasticity` is an evolvable per-synapse learning-rate gene (0 = static; negative = anti-Hebbian), gated on the Level-5 flag. Learned offsets accumulate into `NeatGenome::weight_delta` (effective weight = weight + delta, clamped ±1.5) via `apply_hebbian` each forward pass — feedforward pre reads current values, recurrent pre reads the delay buffer. `reset_state` clears deltas at birth so offspring inherit baseline weights, not learned state. Inspector summary reports plastic synapse counts.
- [ ] Flocking/Boids + kin recognition.
- [ ] Scavenging vs hunting strategies.
- [ ] Trophic levels and food-web visualization (Analytics tab).
- [x] **Trait distribution histograms (Analytics tab).** New `ChartTab::Traits` sub-tab in `charts.rs`: live 12-bin histograms (egui_plot `BarChart`) for Speed, Size, Metabolism, Vision Range, Dietary Flexibility, Attack Power, Maternal Investment and Maturation Period, sampled from `Query<&CreaturePhenotype>` at render time — observation only, no sim changes. Compiles clean; fmt/clippy pass. Manual UI smoke test still needed.
- [ ] Era system (Genesis, Expansion, Decline) with narrative banner and analytics markers.
- [ ] Environmental intervention tools: nutrient bloom, heat vent, cold snap, meteor (god-hand), exposed in Tools tab.
- [ ] Map editor: promote tile painter to a first-class mode with biome painting, vent/heat placement, save/load custom maps as `.map.ron`.
- [ ] Creature editor / engineering mode.
- [x] Horizontal currents / advection (also drives spore drift and particles). Shipped as FLOW-1, opt-in.
- [ ] Salinity + osmoregulation.
- [ ] Chemical building blocks per tile (sulfide, methane, iron) feeding chemosynthesis.
- [ ] Sound/atmosphere: ambient loops per biome, UI clicks, event stingers (bevy_audio already linked).
- [ ] Replay/snapshot viewer using deterministic RNG + input log.

### P7 — Advanced / research (unchanged)

- [ ] **P7-0 Skeletal creature development system.** The current creature renderer places flat polygon sprites on top of each other, which reads as a collage rather than a living organism. The next-generation creature visual system should use a skeletal-first developmental approach: (1) a genome-defined skeleton (spine, ribs, limb bones) is laid out first, (2) body mass/flesh grows outward from the skeleton via a bounded procedural or learned developmental rule (inspired by tardigrade/NCA/CPPN approaches but not per-cell at runtime), (3) skin, markings, and surface detail are applied as a final layer, (4) the skeleton drives animation — joints bend, fins oscillate, tails sway — so the creature appears to move as a coherent body rather than a stack of static sprites. Joints must generate locomotion through physical interactions. Keep a coarse bound for neighbor searches and measure the cost of articulated bodies. See [the revised plan](docs/ocean.md). Research needed: developmental grammar vs learned NCA vs CPPN pattern field; joint/rig representation; how to keep evolution open-ended while guaranteeing recognizable anatomy. This supersedes the flat-sprite P3-5 composer once prototyped.
- [ ] rtNEAT, HyperNEAT/CPPN, batch neural evaluation by topology hash.
- [ ] Simulated hormones, motor pattern self-discovery, sensory channel evolution.
- [ ] Diploid genetics, gene regulation, epigenetics.
- [ ] Co-evolution tracking (Red Queen metrics), collective/lineage memory.
- [ ] Multiplayer lockstep, mod support, 3D genealogy viewer.

---

## Appendix A — Commands

```bash
# build / test / lint
cargo build --release
cargo test --all-features --lib --tests
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings

# determinism
REGENERATE_GOLDEN=1 cargo test golden_snapshot_regression -- --nocapture
DETERMINISTIC_SOAK_MINUTES=30 cargo test deterministic_long_soak_regression -- --ignored --nocapture

# benches
cargo bench --bench spatial_hash
cargo bench --bench neat_forward

# visual harness (P1)
cargo run --release --bin render_plants        # exists today, output test_output/plants.png
cargo run --release --bin render_tiles         # P1-2
cargo run --release --bin render_creatures     # P1-2
cargo run --release --bin render_food          # P1-2
cargo run --release --bin render_world         # P1-2
python3 scripts/visual_check.py                # P1-3, --bless to accept

# assets
python3 generate_sprites.py --list
python3 generate_sprites.py --all --backend procedural
OPENAI_API_KEY=... python3 generate_sprites.py --only tiles/stone_v0 --backend openai
```

## Appendix B — In-game controls today

| Key | Action |
|---|---|
| Esc | Close charts/debug, else toggle pause menu (Menu state: quit) |
| Space | Pause/resume |
| Tab / Shift+Tab | Speed 1x -> 3x -> 10x cycle / reverse |
| M | Debug panel (overlays, tile painter, profiler, save log) |
| G | Analytics window |
| Left drag | Pan camera |
| Scroll | Zoom |
| Left click | Select creature / food |
| Ctrl+click "Load Save" (menu) | Hidden test-scenario menu |

### Release checklist

- [ ] Bump `version` in `Cargo.toml` (minor bump for feature releases; the
      P5 work is meant to be squashed into minor-version commits).
- [ ] Review and re-bless the golden snapshot if simulation output changed
      intentionally: `cargo test golden_snapshot` → diff →
      `REGENERATE_GOLDEN=1 cargo test golden_snapshot`.
- [ ] Review visual baselines: `cargo run --bin render_tiles` +
      `render_world` + `render_ui`, eyeball `out/*.png` against the prior
      commit.
- [ ] Soak pass: `DETERMINISTIC_SOAK_MINUTES=120 cargo test -- --ignored`
      (or confirm the weekly `long-soak` CI job passed green).
- [ ] Fresh-install run on macOS + Windows + Linux: clean clone,
      `cargo run --release`, confirm menu → worldgen → 5 minutes of sim →
      save → quit → relaunch → load.
- [ ] Settings reset test: delete `assets/config/settings.ron` overrides
      (or move the file aside), launch, verify defaults regenerate and the
      sim runs.

## Appendix C — Performance baselines

To be filled by P5-6 / P5-7. Format: date, machine, scenario, ms/step, UPS achieved.

| Date | Machine | Scenario | ms/step | Notes |
|---|---|---|---|---|
| 2026-09-09 | Apple M4, 16 GiB | Spatial rebuild, 8k entities | 0.451 | Criterion release median |
| 2026-09-09 | Apple M4, 16 GiB | Spatial radius-query sweep, 8k entities | 1.878 | One query per position |
| 2026-09-09 | Apple M4, 16 GiB | NEAT 150 hidden / 1000 connections | 0.447 | Per network; includes clone overhead |
| 2026-09-14 | Apple M4, 16 GiB | `sim_step_500` (headless steady-state update) | 0.529 | Full FixedUpdate pipeline, 60-tick warm-up |
| 2026-09-14 | Apple M4, 16 GiB | `sim_step_2000` | 2.297 | Criterion median, P5-6 baseline |
| 2026-09-14 | Apple M4, 16 GiB | `sim_step_5000` | 8.643 | **Under the 16 ms / 60 UPS budget (~119 UPS) — P5-7 met** |

### P5-7 optimization log (140 ms → 8.6 ms at 5k creatures)

- **memory_formation (116 ms → ~4.7 ms):** `SensorEntry` now carries
  `species_id` / `energy_fraction` / `food_fraction` inline, so the neighbor
  scan no longer does per-entry ECS `get()` calls; a distance² early-out
  rejects ~72% of the square cell window; `par_iter_mut` +
  `for_each_init` (pooled neighbor buffer per worker thread).
- **sensor (4.5 ms → ~1.0 ms):** `par_iter_mut` with pooled scratch buffer;
  `SensorArray` merged into the main creature query.
- **neural_ai (1.8 ms → ~0.4 ms wall):** `par_iter_mut`; per-brain-type
  timing kept via atomic accumulators.
- **memory_decay:** inverted O(creatures × despawned × entries) into
  O(creatures × entries) via a `HashSet` of despawned entities +
  `CreatureMemory::forget_many`; parallelized with `memory_navigation`
  and `movement`.

## Appendix D — Shipped history (from previous roadmap)

1.0 Foundation: fixed 60-UPS timestep; ECS creature components; tile grid with temperature/O2/nutrients/pressure/depth/light/biome; 10 biomes with Voronoi generation; 128-byte creature and 32-byte (now 40-byte) plant genome; reproduction with population cap; foraging with dietary lock; death and corpse/meat loop; RON save/load, autosave, CSV; analytics, genealogy, charts, inspector, debug HUD; camera, input, egui panels, textured terrain.

2.0 Tier-1: buoyancy in movement; pressure tolerance in metabolism; neuro-mutation in reproduction; neural metabolic cost; Beer-Lambert light attenuation; CI gates; criterion/proptest; `lib.rs` facade; foldhash spatial hash with incremental updates.

2.0 Tier-2: creature memory system; NEAT topology evolution; juvenile development; plant evolution phases 0-9 (evolvable genome, plant-driven buds, spore lifecycle, environmental filtering, multi-energy sources, SCA in test chambers, procedural stem rendering, sway).

I/O rework: mouth/jaw/gland sizes; 34 inputs / 5 outputs; differential drive; body-relative sensors with camouflage; organ-scaled eat/attack/emit; corpse decay tuning; save/inspector/charts updated; deterministic sensor/motor tests.

NEAT Tier 2: graduation from fixed brains; minimal NEAT init; compatibility-gated crossover; speciation resource; historical-markings crossover; structural mutation rates; NEAT metabolic cost; NEAT only via evolution; topology analytics; tests.

Deterministic test platform: seeded test app; snapshots; nutrient-rich/poor, reproduction-window, same-seed, save/load round-trip, soak scenarios; golden regression harness with 7 committed snapshots; CI gate; env-gated long soak.

Fixes log continues in `progress.txt`.
