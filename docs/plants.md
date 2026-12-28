# Growing an underwater forest

**Goal** • Follow a spore into a recognizable adult, see a grazer strip a fruiting branch, and discover which descendants survive when light or current changes. A close-up should explain the organism's history. At map scale its outline should still identify its growth strategy.

## What the desktop simulation has today

| Evidence in the checkout | Existing behavior and consequence |
|---|---|
| `src/genome.rs`, `src/components.rs` | The 40-byte genome encodes shape, metabolism and reproduction. Plant species, inherited traits, plant entity and individual organs have different jobs. Persist stable node indices rather than Bevy entity IDs. |
| `src/plants.rs` • build_full_l_system, grow_l_systems, grow_stalactites | Kelp, glowfern and tubeworm expand different grammars. Stalactites use another builder. The full skeleton can be much larger than its visible subset. A four-way expansion can exhaust a frame budget before the first stem appears. |
| `src/plant_growth.rs`, spawn_sca_test_plants | The space-colonization experiment provides an alternative branch planner. Compare it in a controlled chamber before moving any of its 3D search machinery into the 2D ocean. |
| `src/plants.rs` • sway_stems, continuous_budding, bud_growth_system | Sway updates positions in FixedPreUpdate. These coordinates affect feeding and growth. Treat changes as simulation changes. Check actual tip positions against the rest positions used to choose new sites. |
| `src/sim.rs`, `src/save.rs` | Mesh buds exist, while food cluster initialization and both save capture queries expect sprites. Test actual mesh buds in a round trip. Do not infer coverage from the existing sprite fixture. |
| `tools/sprites/procedural`, `src/preview.rs`, `src/bin/render_plants.rs` | The part kit, live stem mesh and growth preview are separate paths. Preview stages bypass time, grazing and competition. A good still does not prove a live plant works. |
| `src/world.rs`, `src/biomes.rs`, `src/ui.rs` | Tiles carry environmental information. Use existing light and nutrient overlays to explain where each branch grows. |
| `src/plants.rs` • spore systems | Mutated spores drift and germinate. Record rejections at the 600-plant cap, 1.2-tile spacing and 360-length limit. Plants release spores at any time of year. These limits can dominate apparent selection. |

## Growth and contact, December 2026

- **The tip leads.** A shoot adds one segment at a time. A side branch starts only after the tip is one or two joints ahead, so branches near the base are the oldest. A segment lengthens first, then thickens while its leaves unfold.
- **Buds open in order**, one at a time, at fixed joints from the base to the tip. A joint bears one bud. A plant hemmed in by rock fruits at its first joint.
- **Stems cannot enter rock.** `src/terrain.rs` answers how far a point is from rock, magma or air. A swaying stem that meets rock leans back toward the angle it grew at. Leaves fold against the stem where there is no room. In tight places a segment stays short, at 60% or 35% of its length.
- **One swell moves all plants**, and it reaches the tips last. Mineral tubes and stalactites are rigid. The tubeworm's plume still moves.
- **Plants lean downstream** in oceans with currents, more in faster water and never past a limit. See [tides](research/currents.md#tides).
- **A plant sways only as far as all of it fits.** Its room beside rock is worked out from its shape by trying swells and currents, and again when it grows or rock near it changes. About four in five plants have full room, and 7% have none and stand still.
- **Saves** keep how far each segment has grown. Loading during play (F9) used to rebuild a plant's shape from its genes and could push it into rock. It now keeps the saved shape.

In a generated ocean, seed 42, 30 seconds: 192 of 9,102 points sampled on stems lay in rock without the contact rule, and none with it. Leaf tips can still brush rock, because leaves are part of the stem's drawing and only fold sideways. Sway costs 30 microseconds a tick with 280 segments, against 17 before. Full-grown plants move every second tick to keep it there.

Not modelled: growth does not cost the plant energy, plants do not slow the water, and plants do not touch each other or animals.

## Milestone 1 • One position for every organ

The first pass parents decorative petals to the bud, uses the visible growing span for downstream joints and buds, selects spawned, unblocked branches for new buds and adds partial-growth and branch-selection regressions. Thin stems now carry folded blades in the same mesh. These are visual leaves with no extra harvestable calories.

1. Add a live chamber with a root, two bent ancestors, a bud halfway along the last segment, tip petals and a detached food item. Record seed 42 at ticks 0, 1, 10, 20, 120, 600 and one frame after harvest. Capture at normal speed, paused and accelerated.
2. Define the attachment by plant identity, node, fractional arc distance and lateral offset. Compute the pose once in parent order. Use it for food position, picking, render transform and debug markers. Reject blocked and unrevealed sites. Keep detached food independent. Children should disappear with their owner.
3. Make both save paths capture food independently of render type. Restore mesh and sprite buds, clusters, remaining energy, stem progress and leaf decorations. Preserve historical fixtures. Test save during partial emergence and after harvest.
4. Check the fixed-step time resource used by growth. Verify that grouping identical ticks into different display frames leaves the same bud coordinates and energy. Keep optional interpolation out of simulation state.

**Exit** • At 4× zoom the largest visible gap is below one pixel. World-space attachment error is below 0.001 units. No orphan petals after 100 harvests. Each load path restores counts, energy and the same next tick.

## Milestone 2 • Four readable growth strategies

| Form | Silhouette and motion | Biological question |
|---|---|---|
| Kelp | Holdfast gripping rock, long buoyant ribbon, alternating blades and amber floats. The tip lags the stipe as current reverses. | Does a flexible canopy survive surge and reach light cheaply? |
| Glowfern | Flat fan, paired pinnules, sparse luminous tips. Light moves along veins as a fruit fills. | Can a shaded understory pay for light production? |
| Tubeworm | Mineral tube with growth rings and a retractile feeding crown. Keep the tube rigid. | Does a costly withdrawal response reduce grazing losses near vents? |
| Stalactite | Ceiling anchor, layered mineral ridges and pendant reservoirs. Restrict sway to soft tissue. | Can slow mineral-fed colonies persist in darkness? |

Create a silhouette sheet in grayscale at 12, 32 and 128 pixels. Compare seedlings, juveniles, adults, injured and senescent examples across four genotypes each. Replace the square base with a tile-facing holdfast. Make edible organs recognizable by contour and ripeness even with glow disabled. Preserve readable negative space between branches. Reject silhouettes that become solid disks or reveal the tile grid through disconnected joints.

**Exit** • A reviewer can distinguish at least three of four families at map scale with hue hidden and identify the ripe organ in each close-up. Verify on light sand, dark rock and bright vents.

## Milestone 3 • Grow from decisions at the tips

Keep the grammar as an inherited branch preference. Give each active tip a small set of legal actions per growth interval. Try extending, branching, thickening, fruiting, waiting or shedding. Evaluate a handful of nearby tiles for light gain, dissolved nutrients, chemical energy, drag, wall clearance and self-shading. Use a 2D occupancy grid shared by nearby tips. Resolve ties in stable plant and node order. Limit work per tick with a persisted round-robin cursor.

Prototype three planners side by side with the same initial genomes and resource budgets.

- **Control** uses the current grammar and breadth-first reveal.
- **Guided grammar** lets the same grammar choose local angles and defer branches when crowded.
- **Space colonization** assigns nearby resource samples to the closest eligible tip. Expire samples when consumed. Compare results with the existing chamber implementation.

Test a narrow overhead opening, one-sided illumination, a vent in darkness, a rock overhang and a dense grove. Mirror the environment with the same genomes. Measure turns toward resources, occupied area, branch mortality, offspring reaching maturity and CPU time. Reject any planner that wins by receiving extra energy or free initial branches.

## Milestone 4 • Make plant shape matter to evolution

Keep a ledger of absorbed light and chemicals, tissue investment, respiration, fruit, spores, grazing, detritus and stored reserves. Debit maintenance by living tissue and exposed surface. Charge for bioluminescence. Prevent a colony from harvesting its own emitted photons for net gain. Check whether nutrient releases depend on successful budding. Report residuals before tuning rewards.

Add local damage and repair. Grazers should remove a specific organ and leave a visible scar. Starvation should shed low-return branches first. Compare grazed and ungrazed clones in identical chambers. Then transplant offspring into the opposite environment to distinguish plastic responses from inherited change. Record each founding family separately from later introductions.

**Exit** • No negative stores or unexplained creation of food. Population comparisons report extinct families, rejected germinations, replacement founders and cap hits. Run paired trials across at least 16 seeds and report variation, including failed populations.

## Milestone 5 • Bound the cost of a forest

Measure 50, 200 and 600 plants at several visible node counts. Include a dense glowfern stress scene. Report median and p95 for plant sway, growth, bud searches, render preparation, GPU frame time and memory. Compare the same camera and seed with local inference unloaded. At 60 updates per second the whole simulation has 16.67 ms per tick. Start by targeting 2 ms p95 for plant simulation on the development PC and revise after measurement.

- Store parent indices, rest geometry and poses in reusable contiguous buffers. Replace repeated allocations and whole-world bud scans only after profiling.
- Share materials, cache blade geometry and batch static stems by chunk. Rebuild only changed branches. Use near meshes, mid-distance ribbons and distant canopy coverage. Never cull biological activity based on the camera.
- Run the gallery after each art change. Keep a frozen map, a living chamber and a save/restore scene. Compare silhouettes, movement and attachment overlays. Keep threshold changes separate from the implementation.

## How plants live, breed and die, December 2026

- **Energy comes from light or from chemicals.** Sulfide and methane feed plants beside vents and seeps, light feeds the rest. A plant with genes for both does each less well. Both kinds take the same nutrients and carbon dioxide from the water.
- **Light.** Growth nears its limit at about an eighth of full noon light. Moonlight is below the least that a plant can use. [Giant kelp](https://doi.org/10.3389/fpls.2021.622150) saturates at about 200 to 300 of 2,000 µmol photons, which the numbers here follow.
- **Chemicals.** How fast growth levels off with more sulfide or methane is an assumption. No measured uptake curve was found.
- **Roots take the gas.** Sulfide and methane enter at the root, from the richest of its own tile and the eight around it, and feed every fruit. Light, nutrients and carbon dioxide are taken where the fruit hangs. Tubeworms at seeps live this way: sulfide is below 1 µmol/L around their gills and above 1.5 mmol/L at 10 to 25 cm in the ground, where their roots are ([Julian and others 1999](https://cob.silverchair.com/jeb/article/202/17/2245/8142/Roots-as-a-site-of-hydrogen-sulfide-uptake-in-the), [Freytag and others 2001](https://pmc.ncbi.nlm.nih.gov/articles/PMC60884), both from search extracts). How far a root reaches here is an assumption.
- **Stalactites grow away from their rock.** They hang from a roof and stand up on a floor, like the chimney of a seep.
- **Where plants begin.** A new ocean only places a plant where it can feed itself. Dark caverns without a vent or seep have none.
- **Starving.** A plant that has nothing to live on dies after about a minute. The length of that reserve is an assumption.
- **Spores are paid for in fruit.** A spore takes its energy from the fruit of its parent, at most a quarter of all it has. It drifts until it touches rock, and sprouts if the ground suits its species, feeds it, and no plant stands too close. What it has left becomes the first fruit. A spore that fails gives its nutrients back.
- **Spores rest.** On ground of its own biome a spore waits for room and food until its energy is spent, at most three minutes, one spore to a tile. [Why](#spores-that-rest).
- **Death.** A plant dies at its greatest age and thins shortly before. Its fruit dissolves into the water.
- **Carbon.** Vents and seeps give off carbon dioxide, and dead plants return theirs. Without that, plants in closed caverns used it up within half an hour.
- **The cap** of 600 plants stands, and the log says when it first turns a spore away.
- **Older saves.** Plants did not die of age before version 11. Loading an older save gives each an age in the first half of its life. Those in the dark still starve.

### Why stalactites died out

A life table by kind of plant (`plants::tests::life_table`, first sea with every rule, seeds 42, 7, 314, 1001, 23 and 77) found three faults, one behind the other. The table shows stalactites after 20 minutes, 22 to 32 at the start.

| Step | Young | Alive at the end |
|---|---|---|
| As it was: all stood on the floor and grew down into it, with one fruit each | 6 | 0 |
| They grow away from their rock | 1 | 0 |
| Gas enters at the root: the seep tile held 7 to 10 mg/L of methane, the water at the fruit 0.02 to 0.2 | 108 | 4 |
| A root reaches the tiles around it, so a seep feeds more than one plant | 172 | 31 |

With all three, stalactites live in five of the six oceans after 20 minutes and in one after 40, with 10 plants. Before, none lived in any after 20.

| Alive in six oceans, final rules | Start | 20 minutes | 40 minutes |
|---|---|---|---|
| Kelp | 188 | 141 | 134 |
| Glowfern | 65 | 43 | 36, in two oceans |
| Tubeworm | 59 | 80 | 95, in five |
| Stalactite | 32 | 31 | 10, in one |

What is left is chance. A cave has a few seeps, a handful of plants, and nothing drifts in from outside, so a kind that is lost once stays lost. Most young starve because their spore settled where nothing feeds them.

A segment that rock stopped was also still drawn, inside the rock. In four of eight oceans the test for stems in rock would have found it, but it looked at seed 42 alone.

Not modelled: roots, stems and leaves cost no energy.

### Spores that rest

A spore that finds no rock while it swims sinks until it touches some or its energy is spent. [Rows of the test](../experiments/plants/spore-reach.csv), results in the roadmap.

A kind of plant lost from a sealed cave stayed lost, because a spore that found no room died at once. Now it lies where it settled and looks around once a second. Kelp does the same: resting stages were still there [at least seven months](https://biology.sdsu.edu/pub/andy/Carney2013.pdf) after the parents had gone. Only kinds that already live in an ocean return this way. Nothing arrives from outside, so no loss is hidden.

Eight new oceans, seeds 2101 to 2108, first sea with every rule, without and with rest:

| Alive in all eight | 20 minutes | 40 minutes | Oceans that still have it after 40 |
|---|---|---|---|
| Kelp | 175, 205 | 198, 195 | 8, 8 |
| Glowfern | 84, 142 | 82, 165 | 5, 8 |
| Tubeworm | 65, 131 | 85, 159 | 6, 7 |
| Stalactite | 8, 31 | 3, 25 | 1, 4 |
| Animals | 1843, 2507 | 2288, 3220 | 8, 8 |

- **Plants after 40 minutes were more in all eight oceans**, 368 and 544 together. Kinds per ocean rose in six and fell in none.
- **Animals: read with care.** Three of the oceans with rest reached the cap of 500, one of them for 16 minutes, and none of the others did. The gain could be larger or partly chance.
- **Cost.** A tick took 2.41 ms without and 2.59 ms with rest, on a busy machine, with 41% more animals. Not measured apart.
- **Assumed.** How long a unit of energy lasts a spore. No measured rate was found that fits a plant that lives for minutes.

## ECO-9 • Bud constructor inventory (2026-12-21, `ec66e4c`)

Every `FoodBud` construction site and its funding status. Growth after spawn is funded by `bud_growth_system` through `assimilate`, which debits tile nutrients, CO2, H2S and CH4 and returns nothing in a dark or depleted tile.

| Site | Path | Initial `remaining` | Funded? |
|---|---|---|---|
| `spawn_kelp_style` | world spawn | `bud_energy_min` | No — free import at plant creation |
| `spawn_stalactite_style` | world spawn | none — stalactites start budless | — |
| `grow_stalactites` | live growth | `bud_energy_min` per revealed tip | No — free import per node |
| `grow_l_systems` → `spawn_leaf_cluster` | live growth | `1.0` per terminal tip | No — free import per node |
| `continuous_budding` | live growth | `bud_energy_min` per new bud | No — free import per bud |
| `spawn_plant_preview` | preview (`#[allow(dead_code)]`) | `bud_energy_max` | No — and inconsistent with live spawn |
| `spawn_test_plants` | deterministic chambers | `bud_energy_min` | No |
| `spawn_kelp_style_with_genome` | spore reproduction | `bud_energy_min` | No |
| `sim.rs` corpse meat | death | `meat_energy` | Funded from the corpse's energy |
| `save.rs` (both restore paths) | load | recorded `remaining` | Restored, not created — no double charge |

Test fixtures in `sim.rs` and `plants.rs` tests also construct buds; they are not simulation paths.

Findings:

1. **Leaf clusters are edible food.** `spawn_leaf_cluster` creates a real `FoodBud` with 1.0 energy at every terminal tip of growing kelp-style plants, and the eating system consumes it as `FoodType::Plant`. This contradicts the Milestone 1 note that decorative leaves carry "no extra harvestable calories". Every revealed tip is an unfunded 1.0-energy import.
2. **Initial and continuous buds are unfunded imports.** Root buds, stalactite tip buds and `continuous_budding` buds all start at `bud_energy_min` without debiting any store. Only later growth is funded.
3. **Preview inconsistency.** `spawn_plant_preview` funds the root bud to `bud_energy_max` while every live path starts at `bud_energy_min`.
4. **Restore is clean.** Both save paths rebuild buds from recorded `remaining`; `bud_growth_system` skips buds already at `max_energy`, so a restored full bud is never topped up. Covered by `bud_growth_needs_light_and_chemicals_and_never_grows_full_buds` in `plants.rs`, which also proves no growth in darkness or empty tile reserves and that funded growth debits the tile.

Rule decisions (resolved 2026-12-21 at `713a015`, after the ECO-7 replay baseline landed):

1. **Tip leaves are no longer edible.** `spawn_leaf_cluster` keeps the central `FoodBud` entity for attachment, rendering and the save path, but marks it `Inedible`. The forage system skips marked buds before any gate accounting, so a leaf is neither food nor a missed opportunity. The flag persists in `FoodBudRecord` with a serde default of `false`, so older saves load as edible and the v9 fixture stays valid.
2. **Initial and continuous buds are tile-funded.** Every live constructor (`spawn_kelp_style`, `grow_stalactites` tip buds, `continuous_budding`, `spawn_kelp_style_with_genome`, `spawn_test_plants`) now spawns the bud at `remaining: 0.0`; all bud energy must come from `bud_growth_system`'s funded `assimilate`, which debits tile nutrients, CO2, H2S and CH4. There is no parent-plant energy store, so the tile is the only honest funding source. The preview path still starts full; it is dead code and not a simulation path.
3. **Chamber genomes needed energy pathways.** `make_extreme_genome` left both efficiency bytes at zero, so chamber plants could never fund bud growth — a latent bug the funding rule exposed. The fixture genome now sets photo 200 and chemo 120.

Tests: `initial_buds_spawn_empty_and_leaves_are_inedible` (plants.rs) proves empty spawn, funded growth, tile debit and the leaf marker; `inedible_buds_are_not_food_or_missed_opportunities` (sim.rs) proves forage ignores leaves without counting a missed opportunity; `inedible_bud_flag_roundtrips_through_restore` (save.rs) proves the flag survives `load_world` and that flag-less records restore as edible. A one-minute reef trial after the change shows identical attempt and ingestion counts with small credited-energy shifts; longer-run balance comparison is pending the ECO-10 matrix.

## Recommended next change

Start with the mesh-bud save test and the two-ancestor chamber. They expose the highest-risk mismatch between the rendered organism and edible simulation state. Then build the kelp silhouette as a complete vertical slice before expanding the other families. Defer a new engine until the profiling shows which existing systems fail.
