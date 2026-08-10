# EvolutionSim Roadmap

Single consolidated roadmap merging the 1.0 specification, 2.0 goals, 2.0 execution checklist, I/O rework, and NEAT tiers 2-4.

---

## 1.0 Foundation — Shipped

The original native spec (Rust + Bevy). All of these are already in place.

- [x] Fixed 60-UPS timestep with Bevy `Time<Fixed>`.
- [x] ECS architecture with Position, Velocity, Energy, Health, Age, Genome, Phenotype, Brain, BodyPlan, DietaryLock, SensorArray, NeuralOutputs.
- [x] Tile-based world grid (160x90 default) with temperature, O2, nutrients, pressure, depth, light, biome, terrain flags.
- [x] 10 biomes with Voronoi generation and biome-specific plant/animal spawning.
- [x] 128-byte creature genome + 32-byte plant genome with mutation, crossover, species hashing.
- [x] Reproduction (sexual/asexual), population cap, personal-space checks.
- [x] Foraging on food buds, microbes, and tile nutrients with dietary lock.
- [x] Death from starvation, old age, combat; corpse + meat decay loop.
- [x] Save/load with RON, autosave, CSV logging, stats export.
- [x] Analytics, species genealogy, charts, creature inspector, debug HUD.
- [x] Camera, input, egui panels, textured terrain rendering.

---

## 2.0 Tier-1 Core Improvements — Mostly Done

From `game_2.0_goals.md` and `game_2.0_execution_checklist.md`.

- [x] **Buoyancy used in movement** — `sim.rs` applies buoyancy-driven vertical forces and drift cost.
- [x] **Pressure tolerance used in metabolism** — deep pressure affects metabolic efficiency in `sim.rs`.
- [x] **Neuro-mutation in reproduction** — `Brain::mutate` and crossover are wired into reproduction (`sim.rs`, `neural.rs`).
- [x] **Neural metabolic cost** — energy drain per hidden neuron and connection for NEAT/fixed brains (`sim.rs`).
- [x] **Depth/angle light attenuation** — Beer-Lambert-style light attenuation in `world.rs`.
- [x] **CI quality gates** — `.github/workflows/ci.yml` runs fmt, clippy, and tests.
- [x] **Benchmark tooling** — `criterion` + `proptest` dev-deps, first benchmark `benches/spatial_hash.rs`.
- [x] **Library facade** — `src/lib.rs` exposes modules for benches and integration tests.
- [x] **Spatial hash backing store** — switched to `bevy::platform::collections::HashMap` (foldhash) for faster cell lookups.
- [x] **Spatial hash incremental updates** — already implemented: entities that stay in same cell are O(1) no-op, only cell-crossing triggers bucket mutation.
- [ ] **Replay / snapshot system** — deterministic RNG and fixed timestep are ready, but no replay viewer yet.

---

## 2.0 Tier-2 Major Features

- [x] **Creature memory system** — `CreatureMemory`, `MemoryEntry`, `MemoryType` components; formation, decay, and navigation systems wired into motor output; save/load roundtrip with placeholder entity resolution; unit tests.
- [x] **NEAT topology evolution** — innovation numbers, speciation, historical-markings crossover (see NEAT Tier 2 section below).
- [ ] **Diverse activation functions** — Latch exists; still missing Sine, Gaussian, Differential, Multiply, Integrator, Inhibitory for general nodes.
- [ ] **Plant evolution / spore reproduction** — plants have genomes but do not mutate or evolve via spores yet.
- [x] **Juvenile development** — newborns develop over childhood rather than being tiny adults.
- [ ] **Map builder / editor** — paint tile kinds, biomes, vents, nutrients; save/load custom maps.
- [ ] **Chemical building-blocks system** — per-tile sulfide, methane, iron, etc., chemically directed abiogenesis.

---

## Plant Evolution / Food Economy Rework — Build Plan

### Goal
Make plants the foundation of the food web and fix the current "invisible food" problem where herbivores survive on microbes and tile nutrients even when a biome looks empty. Plants should become first-class evolutionary actors with mutable genomes, spore reproduction, and speciation, while herbivores must adapt to graze plants or specialize as filter-feeders. This creates real co-evolutionary pressure and makes the ecosystem less "creature-centric".

### Phase 0 — Food-economy audit and emergency balance patch (`src/sim.rs`)
Fix the immediate population explosion before the larger plant rework lands.
- Audit all energy sources: `FoodBud`, microbes, tile nutrients, and light.
- Reduce direct tile-nutrient grazing: drop `TILE_FORAGE_RATE` from `5.0` to ~`0.5` so it is no longer a default free lunch.
- Reduce microbe-to-creature energy multiplication: drop `FORAGE_RATE` from `30.0` to ~`3.0` so microbes are food, not energy bombs.
- Reduce nutrient-microbe internal amplification: drop the `30.0` multiplier on absorbed nutrients to ~`1.0`.
- Leave photosynthetic microbes unchanged; they stay as a secondary, light-based food source.
- Add a deterministic regression test that proves herbivores cannot sustain a population in a plant-poor, low-nutrient world.

### Phase 1 — Plant data model (`src/genome.rs` + `src/components.rs`)
- Promote plant genome from a static 32-byte blob to a full evolvable `PlantGenome`.
- Define evolvable traits: growth rate, bud growth rate, bud energy, bud size, bud color, spore emission rate, spore energy, spore drift speed, toxicity, light/nutrient/temperature preference, lifespan, and reproductive maturity.
- Add mutation and crossover operators for plant genomes with rates tuned to plant-generation time (much slower than creature reproduction).
- Add `PlantSpeciesId` derived from plant genome hash.
- Add ECS components: `PlantGenome`, `Spore`, `SporeDispersal`, `PlantMaturity`, and a marker for rooted plants.

### Phase 2 — Plants as the primary food source (`src/world.rs` + `src/plants.rs`)
- Move `FoodBud` generation from procedural world gen to plant-driven logic.
- Rooted plants spawn buds deterministically based on their genome, light, and tile nutrients.
- Buds consume tile nutrients and light to grow back after being eaten; regrowth rate is genome-determined.
- Enforce a per-tile plant density cap so plants do not smother the world.
- Extend `Tile` with plant-rooting metadata: rooted-plant density and dominant species on the tile.

### Phase 3 — Spore lifecycle (`src/sim.rs`)
- `plant_spore_system`: mature rooted plants emit `Spore` entities with probability scaled by light, tile nutrients, and plant genome spore rate.
- `spore_drift_system`: spores drift with water currents (initially simple Brownian + local current vector), have finite lifetime, and are affected by light/nutrient gradients.
- `spore_germination_system`: a spore that lands on a suitable tile (sufficient nutrients, light, temperature, and free density slot) germinates into a young rooted plant after a genome-determined delay.
- Wire all new systems into the test app so plant evolution is covered by deterministic tests.

### Phase 4 — Microbes as decomposers, not primary food (`src/sim.rs`)
- Refactor nutrient microbes: they no longer absorb live tile nutrients directly. Instead they consume dead plant matter, corpses, and meat chunks, returning nutrients to the tile.
- Keep photosynthetic microbes as-is for this phase; revisit tuning later.
- Microbes become food for detritivores and filter-feeders, not the default diet of general herbivores.
- `plant_death_system` and `corpse_system` feed dead biomass into the microbe/decomposer loop.

### Phase 5 — Herbivore feeding adaptations (`src/genome.rs` + `src/sim.rs`)
- Add a `filter_feeding` trait to the creature genome/phenotype (slim chance to mutate, low initial value).
- Default creatures get almost nothing from direct tile-nutrient grazing.
- Filter-feeders can extract tile nutrients efficiently; **no hard-coded trade-off**. The evolutionary pressure itself creates the trade-off: filter-feeding only works in nutrient-rich areas, which tends to favor slower, larger creatures, but the genome is free to find its own body plan around that niche.
- This creates two herbivore niches: **grazers** (eat plant buds) and **filter-feeders** (eat nutrients/microbes).

### Phase 6 — Rendering (`src/world_mesh.rs` + assets)
- Tint plant food buds by the parent plant species color.
- Render spores as small drifting sprites (can reuse existing microbe-style rendering).
- Optional rooted-plant visualization on tiles; if too noisy, keep plants abstract and only show their buds/spores.

### Phase 7 — Analytics & charts (`src/analytics.rs` + `src/charts.rs`)
- Track plant species count, total plant population, average plant traits, and plant/creature biomass ratio.
- Track trophic split: grazers vs. filter-feeders vs. carnivores.
- Add charts: plant species over time, plant population, trait histograms, biomass ratio.

### Phase 9 — Plant System Redesign (Scientific Growth & Multi-Energy Sources)
**Research completed:**
- Marine plant diversity: kelp forests (30 species, canopy structure, 10x phytoplankton productivity), seagrasses (72 species, meadow formation, high light requirements), chemosynthetic organisms (H2S/CH4 energy), bioluminescent organisms, geothermal phototrophs
- Growth algorithms: Space Colonization Algorithm (branch competition, environmental adaptation), L-systems (genetic control of branching), Functional-Structural Models (physiology + structure)
- Scientific principles: environmental filtering, trait-based frameworks, habitat creation, multiple energy sources

**Implementation plan:**
1. **Multi-energy source system** - Photosynthesis (sunlight), Chemosynthesis (H2S/CH4 at vents), Geothermal photosynthesis (vent light), Bioluminescence (self-generated light)
2. **Growth pattern archetypes** (genetically encoded): Kelp-type (vertical, flexible, canopy), Seagrass-type (horizontal rhizomes, meadows), Branching-type (coral-like), Vent-type (rapid, heat-tolerant), Deep-type (bioluminescent, efficient)
3. **Genetic traits** (evolveable): Energy source genes, growth pattern genes, environmental tolerance, morphological traits, reproductive traits
4. **Biome-specific selection pressures**: Shallow/sunlit (photosynthesis, green), Deep/abyssal (bioluminescence, chemosynthesis), Vent zones (chemosynthesis, heat tolerance), Current-heavy (flexibility), Nutrient-poor (efficiency)
5. **Universal growth algorithm**: Space Colonization + L-systems with phototropic/chemotropic growth bias
6. **Procedural rendering**: Color generation (genetics + environment), texture generation, swaying animation, bioluminescence glow

**Sub-phases:**
- [x] Research plant growth algorithms and marine plant diversity
- [x] Implement multi-energy source system (photosynthesis, chemosynthesis, bioluminescence)
- [x] Implement Space Colonization growth algorithm with genetic parameters
- [x] Add plant genetic traits for energy sources, growth patterns, environmental tolerance
- [x] Implement environmental filtering and biome-specific selection pressures
- [x] Implement procedural rendering (color, texture, glow, swaying)

### Phase 8 — Balancing, determinism, and tests
- Use `SimRng` for every random decision in plant/spore systems so outcomes are seed-reproducible.
- Tune spore rates, bud growth, and creature costs so herbivore populations track plant biomass rather than exploding independently.
- Add tests:
  - `plant_genome_roundtrips_through_save` ✅
  - `spore_germinates_on_suitable_tile` ✅
  - `plant_species_diverges_from_single_ancestor` ✅
  - `plant_overgrowth_is_capped_by_tile_density` ✅
  - `plant_creature_coevolution_changes_trait_histograms`
  - `herbivores_cannot_sustain_in_plant_poor_biome`
  - `filter_feeders_outcompete_grazers_in_low_nutrient_world` (optional future test)

### Open questions / decisions
- **Entity model:** Should rooted plants be ECS entities or tile-attached state?
  - Recommendation: ECS entities for consistency with the rest of the simulation; tile stores only density/competition metadata.
- **Herbivore sensing:** Reuse `SensorSpatialHash` / `memory_formation_system` once plants are spatial entities with `Position`.
- **Microbe-to-plant transition:** Keep photosynthetic microbes and plants as separate systems for this phase to limit scope.
- **Filter-feeding implementation:** Should it be a simple binary trait or a continuous efficiency value? Keep it simple for Phase 5.
- **Bud regrowth model:** Do buds regrow on the same entity, or do plants spawn new buds continuously? (Continuous budding is easier to couple with plant density caps.)

### Dependencies and ordering
- Phase 0 can land independently and immediately improves the current simulation.
- Phase 1 must be merged before Phase 3.
- Phase 2 and Phase 4 should land together so plants and microbes form a coherent food web.
- Rendering (Phase 6) can lag behind simulation logic.
- Save/load in `src/save.rs` must be updated before any Phase 3 or 5 merge.
- Estimated risk: medium-high; touches energy balance, which affects golden snapshots. Every constants change will require re-blessing snapshots.

---

## 2.0 Tier-3 Depth & Polish

- [ ] **Lifetime learning (Hebbian plasticity) — real-time weight adaptation via Food/Pain reinforcement.
- [ ] **Flocking / Boids + kin recognition** — separation, alignment, cohesion for same-species groups.
- [ ] **Scavenging vs. hunting** — distinct meat-eating strategies with evolutionary pathway from scavenger to predator.
- [ ] **Trophic levels and food-web visualization**.
- [ ] **Trait distribution histograms** in analytics.
- [ ] **Era system** — narrative epochs (Genesis, Expansion, Decline).
- [ ] **Environmental intervention tools** — disasters, food manipulation, god-hand mechanic.
- [ ] **Creature editor / engineering mode** — design genomes and brains, challenge mode.
- [ ] **Horizontal currents / advection**.
- [ ] **Salinity field + osmoregulation**.
- [ ] **Onboarding / tooltips / quick guide** for new users.

---

## 2.0 Tier-4 Advanced / Future

- [ ] **rtNEAT** — real-time replacement of low-fitness creatures.
- [ ] **HyperNEAT / CPPN** — indirect encoding for large regular brains.
- [ ] **Simulated hormones** — cortisol/stress, dopamine/boredom, sleep/dream cycle.
- [ ] **Motor pattern self-discovery** — compound actions become heritable.
- [ ] **Sensory channel evolution** — new senses discovered through mutation.
- [ ] **Diploid genetics** — chromosome pairs, sex chromosomes, dominant/recessive traits.
- [ ] **Multiplayer lockstep**.
- [ ] **Mod support**.
- [ ] **Sound / atmosphere**.
- [ ] **3D genealogy viewer**.
- [ ] **Gene regulation + epigenetics**.
- [ ] **Co-evolution tracking** — arms-race metrics, Red Queen detection.
- [ ] **Collective / lineage memory**.

---

## I/O Rework — Done

Detailed plan from `io_rework_plan.md`. All phases completed in the latest work pass.

- [x] **Phase 1** — `mouth_size`, `jaw_size`, `gland_size` mapped to phenotype/body plan and metabolic cost.
- [x] **Phase 2** — `N_OUTPUTS` = 5, `N_INPUTS` = 34, `BehaviorWeights` renamed to `NeuralOutputs`, third eye removed.
- [x] **Phase 3** — `motor_system` uses differential drive (`left_motor`, `right_motor`) scaled by tail/fins; old steering mixer removed.
- [x] **Phase 4** — `sensor_system` populates the new body-relative 34-input layout; unused eye slots zeroed; vision uses tile-background camouflage detection.
- [x] **Phase 5** — `forage_system`, `neural_attack_system`, and `signal_emission_system` use `eat`/`attack`/`emit` outputs scaled by organ size.
- [x] **Phase 6** — corpse decay time 15s → 2s, meat energy doubled, plants patchier/denser food deserts, dietary lock shifts faster when starving or eating meat.
- [x] **Phase 7** — `save.rs`, `creature_inspect.rs`, and `charts.rs` updated for the new `SensorArray` / `NeuralOutputs` layout.
- [x] **Phase 8** — deterministic and sensor/motor correctness tests added; all 98 tests pass.

---

## NEAT Tier 2 (Brain Level 4 — Topology NEAT) — Done

From `neat-tier2.md`.

- [x] **Simple NEAT graduation** — fixed-brain creatures can graduate to a pruned NEAT brain based on latch count and graduation chance (`sim.rs`).
- [x] **Minimal NEAT initialization** — `NeatGenome::new_minimal` (inputs + bias + outputs, no hidden nodes).
- [x] **NEAT-specific reproduction** — compatibility-gated crossover + structural mutation for NEAT parents (`reproduction_system`).
- [x] **NEAT speciation** — `NeatSpeciation` resource, compatibility distance, periodic `neat_speciation_system` pass.
- [x] **Historical-markings crossover** — `NeatGenome::crossover` aligns genes by innovation number.
- [x] **Structural mutation rates** — `NEAT_ADD_CONNECTION_RATE`, `NEAT_ADD_NODE_RATE`, `NEAT_TOGGLE_MUTATION_RATE`.
- [x] **NEAT metabolic cost** — topology-specific `NEAT_COST_PER_NEURON` / `NEAT_COST_PER_CONNECTION` (`sim.rs`).
- [x] **NEAT brains only via evolution** — NEAT brains emerge exclusively through graduation from Fixed-brained parents during reproduction and NEAT parent reproduction. Abiogenesis (microbe-to-creature) always produces Fixed-brain creatures; the `start_with_neat_brains` config was removed.
- [x] **NEAT topology analytics** — brain-level counts, avg NEAT connections, NEAT species count charts (`charts.rs`).
- [x] **Tests** — speciation, crossover, structural mutation, acyclicity, graduation tests; CI-scale soak test (1-hour manual soak still open under Tier 3).

---

## NEAT Tier 3 (Brain Level 5 — Recurrent NEAT) — Not Started

From `neat-tier3.md`.

- [ ] **Recurrent connections** — feedback loops, self-connections, circular buffers across ticks.
- [ ] **Expanded activations** — Sigmoid, Linear, ReLU, Sine, Gaussian, Absolute, SoftSign, Differential, Multiply, Integrator.
- [ ] **Lifetime learning / Hebbian plasticity** — per-connection plasticity, learned weights reset at birth.
- [ ] **rtNEAT** — continuous real-time replacement of low-fitness creatures.
- [ ] **HyperNEAT / CPPN** — `src/neat_hyper.rs`, substrate generation from compact CPPN.
- [ ] **Batch neural evaluation** — group by topology hash and evaluate in one pass.
- [ ] **Recurrent visualizer + analytics** — feedback arrows, activation labels, plasticity indicators.
- [ ] **Stability caps** — max recurrent depth, max nodes, max connections.
- [ ] **Tests** — oscillator, memory tasks, plasticity, 1-hour soak, batch parity.

---

## 2.0 Deterministic Test Platform — Mostly Done

From `game_2.0_execution_checklist.md`.

- [x] Seed-configurable test app (`test_app_with_seed`) and `step` helper.
- [x] Compact outcome snapshots (`capture_snapshot` → `DeterministicSnapshot`).
- [x] Scenario: nutrient-rich vs. nutrient-poor survival (`deterministic_nutrient_survival_control`).
- [x] Scenario: high-energy reproduction window (`deterministic_reproduction_window_high_vs_low_energy`).
- [x] Scenario: same seed + same steps → identical snapshot (`deterministic_snapshot_matches_for_same_seed_and_steps`).
- [x] Scenario: save/load at step K → final snapshot matches (`save_load_roundtrip_preserves_continuation`).
  - Switched `SimRng` to `ChaCha8Rng` for cloneable state.
  - Save/load serializes/restores `SimRng` via `SaveData.rng`.
- [x] Scenario: long-run soak stable and finite (`soak_long_run_stays_stable_and_finite`).
- [x] Golden snapshot regression harness (`golden_snapshot_regression`, `compare_or_bless_golden`, `REGENERATE_GOLDEN=1`).
- [x] Strict release gate requiring deterministic suite to pass 100% on CI (`.github/workflows/ci.yml`).
- [x] Env-gated long soak test (`deterministic_long_soak_regression` via `DETERMINISTIC_SOAK_MINUTES`).
- [x] Golden snapshot regression files committed to repo (`golden_snapshots/*.ron`).
- [ ] Performance milestones (3k → 5k → 8k+ creatures) benchmarked and tracked in `benches/`.

---

## Performance Targets

- [ ] 2.0 interim: **5,000+ creatures at 60 UPS** on consumer hardware (currently capped at 2,000).
- [ ] 2.0 stretch: **10,000+ creatures at 60 UPS**.
- [ ] 1.0 original spec: **50,000+ entities at 60 UPS** (requires spatial-hash incremental updates, object pooling, SIMD diffusion, update culling, and rendering LOD).

---

## Success Metrics for 2.0

From `game_2.0_goals.md`.

- 10,000+ creatures at 60 UPS on consumer hardware.
- 3+ distinct survival strategies emerge naturally per run.
- 5+ species diverge from a single ancestor within 10 minutes.
- Predator-prey arms races visible in trait time-series.
- No two runs produce the same outcome.
- New user understands the core flow within 5 minutes.
- 24-hour long runs without crashes or instability.
- Every creature's behavior traceable through neural activations and genetic traits.

---

## Source Files

- `game_1.0_goals.md` — original 20-week native implementation spec.
- `game_2.0_goals.md` — audit of 1.0, expansion areas, and feature roadmap.
- `game_2.0_execution_checklist.md` — practical polish-first execution plan.
- `io_rework_plan.md` — sensorimotor I/O redesign.
- `neat-tier2.md` — Brain Level 4 (Topology NEAT) plan.
- `neat-tier3.md` — Brain Level 5 (Recurrent NEAT) plan.
