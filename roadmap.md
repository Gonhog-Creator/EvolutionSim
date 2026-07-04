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
- [ ] **Spatial hash incremental updates** — still a full rebuild every tick; pending in `spatial.rs`.
- [ ] **Replay / snapshot system** — deterministic RNG and fixed timestep are ready, but no replay viewer yet.

---

## 2.0 Tier-2 Major Features

- [ ] **Creature memory system** — remember food, mates, predators with position, priority, and decay.
- [ ] **NEAT topology evolution** — innovation numbers, speciation, historical-markings crossover. Partially started with Level 3 NEAT graduation.
- [ ] **Diverse activation functions** — Latch exists; still missing Sine, Gaussian, Differential, Multiply, Integrator, Inhibitory for general nodes.
- [ ] **Plant evolution / spore reproduction** — plants have genomes but do not mutate or evolve via spores yet.
- [ ] **Shell / armor defense system** — damageable integrity, repair at energy cost, blocks weak jaws.
- [ ] **Juvenile development** — newborns develop over childhood rather than being tiny adults.
- [ ] **Map builder / editor** — paint tile kinds, biomes, vents, nutrients; save/load custom maps.
- [ ] **Chemical building-blocks system** — per-tile sulfide, methane, iron, etc., chemically directed abiogenesis.

---

## 2.0 Tier-3 Depth & Polish

- [ ] **Lifetime learning (Hebbian plasticity)** — real-time weight adaptation via Food/Pain reinforcement.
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

## NEAT Tier 2 (Brain Level 4 — Topology NEAT) — In Progress / Partial

From `neat-tier2.md`.

- [x] **Simple NEAT graduation** — fixed-brain creatures can graduate to a pruned NEAT brain based on latch count and graduation chance (`sim.rs`).
- [ ] **Minimal NEAT initialization** — start from inputs + bias + outputs with no hidden nodes.
- [ ] **NEAT-specific reproduction** — crossover + structural mutation for NEAT parents.
- [ ] **NEAT speciation** — compatibility distance, species assignment, protected innovation.
- [ ] **Historical-markings crossover** — align genes by innovation number.
- [ ] **Structural mutation rates** — add node/add connection/toggle connection probabilities.
- [ ] **NEAT metabolic cost** — per-node and per-connection energy cost (partially present via general neural cost; not topology-specific yet).
- [ ] **Optional start-with-NEAT config** — `START_WITH_NEAT_BRAINS` flag.
- [ ] **NEAT topology analytics** — node/connection/species charts.
- [ ] **Tests** — speciation, crossover, structural mutation, 1-hour soak.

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
- [ ] Golden snapshot regression files committed to repo.
- [ ] Strict release gate requiring deterministic suite to pass 100% on CI.
- [ ] Performance milestones (3k → 5k → 8k+ creatures) documented and tracked.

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
