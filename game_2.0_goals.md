# Evolution Simulator 2.0 - Goals & Roadmap

## What This Is

A comprehensive audit of the current state of EvolutionSim, areas to expand, and new features to add for version 2.0. Researched by fetching live URLs and running web searches for current information on comparable projects: Tidepool.life, The Bibites, Species: ALRE, Framsticks, ANLIFE, Primordium, Werld, bio-brain, Dosidicus, DigitalOrganism, NEAT/HyperNEAT research, and coevolutionary GA projects. Also references the original `details.txt` spec.

---

## Table of Contents

1. [Completed Features (1.0 Audit)](#completed-features-10-audit)
2. [Points to Expand](#points-to-expand)
3. [New Features to Add](#new-features-to-add)
4. [Inspiration from Other Simulators](#inspiration-from-other-simulators)
5. [Implementation Priority](#implementation-priority)

---

## Completed Features (1.0 Audit)

### Technology Stack

- **Rust + Bevy 0.18** game engine with ECS architecture
- **egui** for debug panels, analytics charts, creature inspector
- **egui_plot** for time-series population graphs
- **RON** for configuration and save files
- **rayon** for parallel tile physics and signal grid processing
- **sha2** for genome hashing and species identification
- Fixed timestep simulation at 60 UPS via Bevy's `Time<Fixed>`
- macOS-primary development, cross-platform via wgpu

### World & Environment

- **Tile-based world grid** (160x90 default, configurable via `settings.ron`)
  - Per-tile: temperature, dissolved O2, pressure, depth, nutrients, heat source, nutrient regen, vertical velocity, dynamic pressure, biome tag, terrain flags
  - Double-buffered diffusion with rayon parallelism
- **10 biomes** with Voronoi-style generation (`src/biomes.rs`):
  - Sunlit Shallows, Open Ocean, Kelp Forest, Coral Reef, Hydrothermal Vent, Abyssal Plain, Frozen Sea, Slime Biome, Salt Flats, Fossil Cave
  - Each biome has unique fluid kind, temperature range, O2 baseline, solids, plants, and features
- **Physics simulation** (`src/world.rs`):
  - Temperature diffusion (finite-difference, explicit)
  - Oxygen diffusion + reaeration at surface tiles (Henry's law polynomial)
  - Nutrient diffusion + regen
  - Hydrostatic pressure (P = P_atm + rho * g * depth)
  - Dynamic pressure from convection
  - Buoyancy-driven convection (vertical velocity + advection)
  - Clamped to stability bounds
- **Spectral light system** (8 bands, 300nm-1100nm):
  - `LightGrid` resource with per-tile `LightSpectrum`
  - Day/night cycle (120s day length, sinusoidal sun arc)
  - UV/visible/IR band labels via `SpectralConfig`
  - Debug overlay for per-band light visualization
- **Pheromone signal grid** (`SignalGrid`):
  - Creatures emit signals that diffuse and decay
  - Signal sensors (local, forward, left-right gradient)
  - Blocked by solid tiles
- **Textured terrain rendering** (`src/world_mesh.rs`):
  - 14 tile types with PNG textures
  - Region-based mesh extraction per tile kind
  - Fluid tiles behind solids (z-ordering)
  - Water shimmer animation
- **Stone border generation** with smoothed random thickness
- **Debug overlays**: plant zones, stalactite zones, algae zones, nutrient heatmap, temperature heatmap, light band visualization

### Genome & Genetics

- **128-byte creature genome** (`src/genome.rs`):
  - 35 encoded traits across bytes 0-42
  - 93 bytes reserved for future expansion
  - SHA-256 species ID from first 32 bytes
  - Hamming distance for species comparison
  - Canonical ID from full 128 bytes
- **32-byte plant genome** with 19 encoded traits
- **Decoded phenotype** includes: speed, size, metabolism, gill efficiency, buoyancy, thermal preference, pressure tolerance, personal space, forage threshold, neural seed, RGB color, max health, regeneration, attack speed, food mask, dietary flexibility, eye count (0-3), eye angles, eye FOV, vision range, color sensitivity, spectral sensitivity (peak/width/strength), spectral markings (peak/width/strength), oscillator period, attack power
- **Body plan system**: pseudo-segmented visual layout (segment count, fusion, taper, tail length, fin size, color gradient) with metabolic cost
- **Mutation system**:
  - Bit-flip mutations (skips version byte)
  - Gaussian field perturbations on 31 trait bytes
  - Controlled food-preference mutation (flips food mask bits, preserves viability)
  - Crossover (single/multi-point) for sexual reproduction
- **Food system**: 3 food types (Plant, Meat, Nutrient) with bitmask encoding
- **Dietary lock system**: runtime specialization that reinforces toward dominant food type, erodes when eating non-dominant food, capped by genome flexibility

### Neural Network

- **Feedforward MLP** (`src/neural.rs`): 39 inputs -> 40 hidden -> 24 hidden -> 10 outputs
  - tanh activation throughout
  - Weights deterministically seeded from genome's neural_seed
  - `forward_with_activations` for visualization
  - `mutate` method for neuro-evolution (Gaussian weight perturbation)
- **39 sensor inputs** (`src/creature_ai.rs`):
  - Wall distance (4 directions, 8-tile range)
  - Food direction/distance (nearest + aggregate)
  - Nearest creature distance/color difference
  - 3 directional eyes (creature, color, food per eye)
  - Nutrient gradient (x, y)
  - Energy, thermal delta, age, noise
  - Light level in sensitivity band, spectral match
  - Genetic similarity to nearest creature
  - Population density (total, forward, left-right)
  - Internal oscillator
  - Long-probe (creature + barrier raycast)
  - Last move direction (x, y)
  - Pheromone signal (local, forward gradient, lateral gradient)
- **10 behavior outputs**:
  - Seek food, flee creatures, wander, avoid walls, seek nutrients, seek thermal, cohere (same-species), threat avoid (different-species), emit signal, attack
- **Steering behaviors** mixed by neural weights into final velocity

### Creature Systems

- **Movement** (`src/sim.rs`): velocity-based with drag cost, per-axis collision resolution against solid tiles, world boundary clamping
- **Foraging**: eats food buds and tile nutrients, respects food mask, dietary lock efficiency modifiers
- **Metabolism**: Arrhenius-style thermal multiplier, O2 stress multiplier, eye/vision cost, body plan segment cost
- **Reproduction**: sexual (crossover) and asexual (mutation only), energy threshold, personal space check, fitness-based mate selection, population cap
- **Health & combat**: health regen (costs energy), charge-based attack system, neural attack system, cannibalism when starving, meat drop on death
- **Death**: starvation, old age (210s max), combat; tracked separately in stats
- **Body plan rendering**: multi-segment creature sprites with tail and fins

### Plants

- **8 plant species** (`src/plants.rs`): Kelp, Stalactite, Algae, CoralPolyp, Tubeworm, IcePlant, SlimeMold, Glowfern, Saltbush
- **3 growth styles**: branching L-system, downward stalactite, static rooted
- **L-system growth** with segment spawning, budding, food generation
- **Plant genome** with growth rate, max age, depth, stems, segment length, thickness, bud interval/energy, branch spread, color, nutrient drip
- **Biome-specific plant spawning** via `BIOME_PLANT_ZONE` flags

### Analytics & Visualization

- **Species genealogy tree** (`src/analytics.rs`):
  - Species nodes with parent/child relationships
  - Speciation detection via Hamming distance threshold (18 bytes)
  - Per-species stats history (count, avg speed/size/metabolism/thermal pref, dominant diet)
  - Latin name generation
  - Peak population, total births/deaths tracking
  - Representative genome storage (first 32 bytes)
- **Time-series tracking**: population, births, deaths, starvation/combat/age deaths, food/meat/nutrient consumption, buds grown
- **Charts UI** (`src/charts.rs`):
  - Population over time graph
  - Genealogy tree viewer with zoom/pan
  - Species detail panel (genome, diet, stats history)
  - Time range selector (1m/5m/10m/1h/All)
  - Show/hide extinct species toggle
- **Creature inspector** (`src/creature_inspect.rs`):
  - Click to select creature
  - Neural network activation visualization
  - Camera follow
- **Debug HUD** (`src/ui.rs`):
  - Live stats (population, elapsed time, births, deaths)
  - UPS tracker with history
  - Simulation speed controls (1x/3x/10x)
  - Pause menu
  - Debug zone toggles
  - Light band selector
  - Save log button

### Save/Load

- **RON-based save system** (`src/save.rs`):
  - F5 to save, F9 to load
  - Saves creature genomes, positions, energy, age
  - Saves full analytics data (species tree, time series)
  - Stats CSV logging at 5s intervals
  - Combined text log
  - Genealogy log on save

### Camera & Input

- **2D camera** with WASD/arrow pan, scroll zoom, keyboard zoom
- **Egui-aware**: zoom disabled when pointer is over UI panels
- **Camera follow** for selected creature

### Configuration

- **RON settings file** (`assets/config/settings.ron`):
  - Simulation: target UPS, seed, initial creatures, world dimensions, tile count, population cap
  - Graphics: resolution, vsync
- **Graceful fallback** to defaults on parse error

---

## Points to Expand

### Genome & Genetics

- **Genome expansion to 256 bytes**: 93 bytes currently reserved (offsets 43-127). The `genome_map.md` documents the full migration path. High-value traits to add:
  - **Social behavior genes**: aggregation tendency, altruism threshold, kin recognition strength
  - **Reproduction genes**: gestation period, offspring count, parental investment, asexual reproduction probability
  - **Environmental adaptation**: salinity tolerance, pH tolerance, toxin resistance, pressure tolerance (currently decoded but unused)
  - **Morphological traits**: body shape, appendage types, camouflage effectiveness, bioluminescence control
  - **Learning rate**: how quickly neural weights adapt during lifetime (plasticity)
  - **Aging rate**: senescence speed, telomere-like degradation
- **Neural weight evolution**: Currently weights are seeded from genome and `Brain::mutate` exists but is unused. Wire neuro-mutation into the reproduction system so neural weights evolve alongside body genes.
- **Gene regulation**: Add a regulatory layer where some genes control expression levels of other genes (more biologically realistic, enables more complex phenotypes from same byte count).
- **Epigenetic markers**: Methylation-like tags that can be inherited but also modified by environment during lifetime.

### Neural Network

- **NEAT (NeuroEvolution of Augmenting Topologies)**: Currently the network topology is fixed (39->40->24->10). NEAT would allow the topology itself to evolve, adding neurons and connections over generations. Key NEAT innovations to adopt: innovation numbers for crossover compatibility (solves competing conventions problem), speciation to protect new topologies, and starting minimal (inputs + outputs only, grow complexity over time). This is the approach used by The Bibites, Primordium, and Werld. See also rtNEAT for real-time evolution that replaces generational reproduction.
- **Diverse node activation functions**: Currently all neurons use tanh. The Bibites uses 12 different activation functions (Sigmoid, Linear, TanH, Sine, ReLU, Gaussian, Latch, Differential, Absolute, Multiply, Integrator, Inhibitory). Latch nodes hold internal state (memory). Differential nodes output variation rate. Multiply nodes accumulate by multiplying. This diversity enables much richer computation from the same number of neurons.
- **Recurrent connections**: Add memory/lstm-like capability so creatures can track temporal patterns (e.g., periodic food availability, predator patrol routes). Latch nodes (The Bibites) provide a simple form of recurrent state without full recurrent wiring.
- **Batch evaluation**: The `details.txt` spec calls for batch neural evaluation with SIMD-friendly loops. Currently each creature evaluates independently. Batch processing all creatures of the same architecture would improve cache performance. Primordium achieves 10,000+ entities with a parallel "Proposal Unzipping" pipeline using Rayon.
- **Lifetime learning**: Implement Hebbian learning or simple plasticity so creatures adapt during their lifetime, not just across generations. bio-brain uses a three-factor learning rule (STDP + eligibility traces + neuromodulation with dopamine/serotonin). Primordium uses Hebbian plasticity with Food/Pain reinforcement signals. Dosidicus uses dual memory (short-term + long-term) with neurogenesis. DigitalOrganism uses synaptic bloom/pruning based on task difficulty and a sleep/dream cycle for memory consolidation.
- **Neural metabolic cost**: Primordium charges 0.02 energy per node + 0.005 per connection, preventing network bloat. Our metabolism system charges for vision and body segments but not for brain complexity. Adding neural metabolic cost would create evolutionary pressure for efficient brains.
- **Indirect encoding (CPPN/HyperNEAT)**: Our genome uses direct encoding (byte offset -> trait). HyperNEAT evolves a CPPN that generates network weights from geometric spatial relationships, enabling symmetry, repetition, and locality in large networks with compact genomes. Could allow much more complex neural architectures from fewer genome bytes.

### World Physics

- **Depth-based light attenuation**: The `update_light_grid` function currently applies uniform light to all tiles. The spec calls for ray-casting with depth attenuation so deep tiles receive less light. This would make the spectral system ecologically meaningful.
- **Currents and horizontal advection**: Currently only vertical convection is simulated. Add horizontal currents (driven by temperature gradients, biome boundaries, or user-defined sources) to create dynamic water flow.
- **Salinity**: Add a salinity field per tile (mentioned in `details.txt` as optional). Would interact with freezing point, density, and creature osmoregulation.
- **pH and chemistry**: Add pH field, CO2 dissolution, mineral content. Would enable more complex biochemical niches.
- **Pressure tolerance usage**: `pressure_tolerance` is decoded but unused. Wire it into metabolism or movement cost so deep-dwelling creatures need appropriate adaptations.
- **Buoyancy usage**: `buoyancy` is decoded but unused. Wire it into vertical movement so creatures have a natural depth preference.

### Creature Behavior

- **Flocking/Boids**: The cohere and threat-avoid behaviors exist but are simple. Expand into proper flocking with separation, alignment, and cohesion for same-species groups. Primordium's kin recognition (sensing relative centroid of lineage members) enables collective herding.
- **Territory formation**: Creatures could establish and defend territories based on resource quality, leading to spatial structure in populations.
- **Predator-prey arms race**: The attack system exists but is basic. Add defense traits (armor/shell with integrity that can be damaged and repaired, speed burst, toxin secretion), pursuit/evasion dynamics, and pack hunting. Tidepool.life's shell system is a model: strong shells block weak jaws completely, predator must damage shell before body bites land, well-fed creatures repair shells at energy cost. Track arms race metrics (predator speed vs prey speed over time) and detect Red Queen dynamics.
- **Mating displays**: Use the spectral marking system for sexual selection. Creatures could choose mates based on spectral display quality, not just fitness. Tidepool.life uses mate signaling (broadcast calls with radius and energy cost), physical contact mating, and mate preference filtering.
- **Cooperative behaviors**: Pack hunting, shared vigilance, collective defense. Would require the signal system to carry more complex information. Werld shows emergent communication evolution: agents learn to broadcast, some learn to be heard, others get overheard.
- **Diurnal/nocturnal behavior**: The day/night cycle exists. Wire light sensors into behavioral priorities so some creatures are active during day, others at night.
- **Creature memory**: Add gene-controlled memory capacity and retention. Creatures remember food, mates, and predators with position, priority (importance + recency + frequency), and confidence. Memories decay and feed back into brain as inputs. Metabolic cost through brain tissue demand. (Tidepool.life)
- **Juvenile development**: Newborns should not be tiny adults. Phenotype develops over childhood. Juveniles are smaller, weaker, less protected. Predation pressure is strongest during childhood. (Tidepool.life)
- **Scavenging vs hunting**: Two distinct meat-eating strategies. Scavenging starts with low-efficiency nibbles from carcasses. Hunting requires mouth type + jaw strength + bite cycles. This creates an evolutionary pathway from scavenger to predator. (Tidepool.life)
- **Simulated hormones**: Cortisol/stress increases reflex sensitivity and injects noise. Dopamine drops when bored. These create internal state modulation beyond simple energy/health. (DigitalOrganism)
- **Era system**: Population-driven narrative engine tracks world epochs (Genesis, Expansion, Decline). Gives players a story of their simulation. (Primordium)

### Plant Ecology

- **Plant evolution**: Plants currently have genomes but don't reproduce or evolve. Add plant reproduction (spore dispersal, budding) with mutation so plant populations co-evolve with creatures. The Bibites has this as a planned feature. Tidepool.life's food-colour ecology shows that plant properties (colour) drive creature adaptation.
- **Plant-creature mutualism**: Add pollination, seed dispersal, or shelter mechanisms where plants and creatures benefit each other.
- **Decomposition**: Dead creatures drop meat, but add a decomposition stage where dead matter becomes nutrients, closing the ecological loop. Tidepool.life has carcasses that can be scavenged, with freshness and competition mechanics.
- **Plant competition**: Plants of different species should compete for space, light, and nutrients, creating dynamic plant community structure.
- **Food-colour ecology**: Tidepool.life demonstrates that food colour specialisation drives creature colour evolution. If one food colour dominates, creatures drift toward that colour for better energy extraction. Changing food ratios mid-simulation causes rapid adaptation or mass extinction.

### Analytics & UI

- **Phylogenetic tree improvements**: The genealogy tree is functional but could show genetic distance, divergence timing, and trait evolution along branches.
- **Trait distribution histograms**: Show population-level trait distributions (speed, size, diet, etc.) that update in real time.
- **Replay system**: Record simulation state at intervals and allow scrubbing backward through time. The determinism infrastructure (seeded RNG, fixed timestep) is already in place.
- **3D genealogy viewer**: Render the tree in 3D with depth representing time, making large trees more navigable.
- **Export/share**: Export species data as JSON, export population graphs as images, share interesting evolutionary outcomes.

### Performance

- **Spatial hash incremental updates**: Currently rebuilt every tick. Track moved entities and update only their cells. Primordium uses lock-free spatial hashing for high-density populations.
- **Object pooling**: Pre-allocate creature entities to avoid runtime allocation. The 1.0 spec describes this but it's not implemented.
- **SIMD for diffusion**: The 1.0 spec describes SIMD optimization for temperature diffusion. The rayon parallelism helps but explicit SIMD would further improve throughput.
- **Update culling**: Skip AI/sensor computation for off-screen creatures. Camera viewport is available.
- **LOD for rendering**: Reduce detail for distant creatures (skip body plan segments, simpler sprites).
- **Benchmark suite**: The 1.0 spec calls for Criterion benchmarks. None exist yet. Primordium maintains 100% Clippy compliance and 40+ tests as quality gates.
- **Target 10,000+ entities**: Primordium achieves this with Rust + ECS + Rayon. Our population cap is 2,000. Profile and optimize to match.

---

## New Features to Add

### 1. Map Builder / Editor

The `details.txt` spec (section 8) describes a map builder with brush tools for painting depths, vents, temperature sources, and spawn regions. This is absent from the current implementation.

**How to implement**:
- Add a `MapEditor` AppState variant
- Brush tools: paint tile kind, paint biome, place vent/heat source, place nutrient seep, set depth
- Layer toggles: terrain, fluids, features, spawn regions
- Save/load maps as RON (tile grid + biome assignments + features)
- Procedural generators with presets: volcanic vent field, open ocean, cold abyss, mixed archipelago
- Integrate with existing `WorldGrid` and `biomes::generate_world_biomes`

### 2. Equation Registry System

The `details.txt` spec (section 6) describes a Java-like equation class system where physics/biology equations are swappable at runtime. This enables rapid iteration without recompilation.

**How to implement**:
- Define a trait `Equation` with `initialize`, `evaluate`, `get_parameters` methods
- Implement an `EquationRegistry` mapping string IDs to factories
- Initial equations: `TemperatureDiffusion`, `OxygenDiffusion`, `GillUptake`, `MovementCost`, `MetabolicRate`, `SpeciationClustering`
- Expose via egui panel for runtime swapping
- Could use Rhai scripting for hot-swappable equation implementations

### 3. Multi-species Ecosystem Dynamics

Currently all creatures are the same "type" with different genomes. Add distinct ecological roles:

**How to implement**:
- **Producer/Consumer/Decomposer tiers**: Formalize the food web. Plants = producers, creatures = consumers, add decomposer creatures that feed on dead matter and produce nutrients.
- **Trophic levels**: Track trophic level per creature based on what it eats. Visualize as a food web graph.
- **Carrying capacity**: Per-biome carrying capacity based on resource availability, not just a global population cap.
- **Invasive species dynamics**: When a species enters a new biome, track the ecological impact.

### 4. Advanced Speciation

**How to implement**:
- **Allopatric speciation**: Biome boundaries already exist. Track when populations in different biomes diverge enough to become separate species even without geographic barriers.
- **Adaptive radiation**: After extinction events, surviving species rapidly diversify into empty niches. Add event detection and visualization.
- **Co-evolution**: Track predator-prey and plant-creature co-evolutionary dynamics. Show arms race metrics (e.g., predator speed vs. prey speed over time).
- **Species interaction matrix**: Track which species interact (predation, competition, mutualism) and visualize as a network.

### 5. Replay & Deterministic Playback

**How to implement**:
- Record simulation state snapshots at regular intervals (e.g., every 60s)
- Record all RNG state at snapshot boundaries
- Implement a replay viewer that loads snapshots and replays from any point
- Add timeline scrubber UI
- The seeded RNG and fixed timestep infrastructure already support this

### 6. Sound & Atmosphere

**How to implement**:
- Ambient underwater sounds (filtered noise, bubbles)
- Biome-specific ambient layers (vent rumbling, ice cracking)
- Event sounds (birth chimes, death thuds, attack impacts)
- Use `bevy_audio` or `bevy_kira_audio`
- Audio cues for speciation events, population milestones

### 7. Multiplayer / Shared Worlds

**How to implement**:
- Lockstep deterministic simulation (all clients run same sim, only input is synced)
- The seeded RNG and fixed timestep already provide the foundation
- Add network protocol for syncing pause/resume/speed changes
- Spectator mode: multiple clients observe, one client controls
- Async turn-based: each player controls a species and takes actions

### 8. Mod Support

**How to implement**:
- Define a `ModPlugin` trait with `load`/`unload` methods
- Support custom biomes, tile types, plant species, creature traits
- RON-based mod manifests
- Hot-reload assets at runtime
- Workshop integration for sharing mods

### 9. Tutorial / Onboarding / Player Agency

**How to implement**:
- Interactive tutorial: spawn first creatures, watch them eat, see first reproduction, witness first speciation
- Tooltip system for UI elements
- Guided tour of analytics panels
- **Challenge mode** with specific goals (e.g., "evolve a creature that can survive in the Frozen Sea"). The Bibites has a challenge mode where players test engineered creatures.
- **Creature editor/engineering mode**: Let players design creatures with specific genes and brain configurations, then introduce them to the simulation. The Bibites has this as a core feature.
- **Environmental intervention tools**: Trigger disasters (ice ages, floods, meteor strikes), manipulate food supply, adjust temperature. Species: ALRE uses this as a primary interaction mechanic. ANLIFE lets players summon meteors and help creatures.
- **God-hand mechanic**: Reward or punish individual creatures to shape behavior. Black & White used this approach.
- **Documentation page**: Tidepool.life's info page is a model for communicating complex simulation mechanics to users. We need similar documentation.

### 10. Testing & Validation

**How to implement**:
- **Unit tests**: genome encode/decode roundtrip, mutation bounds, diffusion stability, pressure calculation
- **Integration tests**: full simulation step with small world, species clustering regression
- **Property-based tests** (proptest): random genomes produce valid phenotypes, mutations stay in bounds
- **Determinism tests**: same seed produces identical simulation
- **Golden snapshot tests**: run simulation for N steps, compare species composition to known-good state
- **Scientific validation**: O2 solubility vs. literature, temperature diffusion vs. analytical solution

### 11. Chemical Building Blocks System

A parallel to the existing nutrient system, but with distinct chemical compounds that serve as building blocks for specialised microbial life. Creates spatially varying chemical niches that drive the origin of life and shape early creature evolution.

**How to implement**:
- **Chemical fields**: Add per-tile chemical concentrations (similar to `nutrients` in `WorldGrid`). Candidate chemicals: sulfides (hydrothermal vents), methane (seeps), iron (vent plumes), silicates (weathering), nitrogen (surface runoff). Each chemical diffuses and regenerates like nutrients, but with biome-specific source rates (e.g., sulfides high near vents, methane high in sediment/slime biomes).
- **Chemically-specific biogenesis**: Microbes spawn in areas where chemical concentrations exceed a threshold (analogous to `MICROBE_SPAWN_NUTRIENT_THRESHOLD`). The dominant chemical at the spawn tile determines the microbe's chemical affinity — a microbe spawned in a sulfide-rich tile becomes a sulfide-specialist microbe.
- **Chemical energy metabolism**: Microbes convert their affiliated chemical building blocks into energy (analogous to nutrient absorption in `microbe_system`). Different chemical affinities have different conversion efficiencies, regen rates, and biome distributions, creating distinct metabolic niches.
- **Direction of first creature life**: When microbes undergo abiogenesis (evolve into creatures), the child creature inherits chemical affinity from the parent microbe. This affinity becomes a genome-encoded trait that influences dietary preferences, metabolic efficiency in biomes with matching chemistry, and potentially sensory capabilities (detecting chemical gradients). This creates a chemically-directed origin of life where the first creatures are shaped by the chemical environment they emerged from.
- **Chemical sensors**: Add neural sensor inputs for nearby chemical gradients (like the existing nutrient gradient sensors). Creatures can evolve to seek or avoid specific chemicals.
- **Visualisation**: Debug overlay showing chemical concentration heatmaps per chemical type. Microbe colour tinted by chemical affinity (e.g., sulfide microbes reddish, methane microbes bluish).

---

## Inspiration from Other Simulators

Researched by fetching live URLs and running web searches for current information on each project. Sources include Wikipedia, Steam store pages, project websites, GitHub repositories, and itch.io pages.

### Tier 1: Most Relevant Projects (Similar Architecture)

#### Tidepool.life (tidepool.life)

A real-time artificial life simulator running in the browser. The closest comparable project to EvolutionSim in scope and ambition.

**Architecture parallels and lessons:**
- **53 heritable genes** organised into categories: Sex, Body Core (size, muscle mass, structural tissue, organ tissue, fat stores, 3 muscle profiles), Body Shape (streamlining), Appendages (legs, tail), Armour (shell width + strength), Intelligence (brain capacity, memory, cognitive specialisation), Behaviour (fear, mate urgency, exploration, risk tolerance), Movement (preferred speed), Vision (far/close range), Diet (plant/meat digestion, mouth size, mouth type, jaw strength), Colour, and Breeding (maturation tempo, pregnancy, offspring count, parental investment, mate signaling)
- **Diploid chromosomes**: Real Mendelian inheritance with chromosome pairs, crossover during gamete formation, and sex chromosomes (XX/XY). Genes have inheritance types: 'blend' (average alleles) or 'dominant/recessive' (express higher value). This is more biologically realistic than our haploid 128-byte genome.
- **Neural brain with 20 hidden neurons** split into two tiers: 10 primitive (always active: food interest, thrust, wandering, steering, mate interest, barrier avoidance) and 10 advanced (grouped into foraging, threat, social, and memory specialisations). Brain capacity gene controls how many advanced units express. Cognition specialisation genes bias which groups activate first, so two creatures with similar brain size can specialise differently.
- **4 behavior drives**: Forage, Flee, Mate, Wander. Highest-scoring drive wins. Separate Rest drive can suppress movement. This is a simpler and more interpretable architecture than our 10-weight steering mixer.
- **Creature memory system**: Gene-controlled memory capacity and retention. Creatures remember food, mates, and predators with position, priority score (importance + recency + frequency), and confidence. Memories decay over time. Memory feeds back into brain as inputs. Metabolic cost through brain tissue demand.
- **Shell defense system**: Active defense with integrity that can be damaged and repaired. Strong shells block weak jaws completely. Predator must damage shell before body bites land. Well-fed creatures repair shells at energy cost.
- **Juvenile development**: Newborns are not tiny adults. Phenotype develops over childhood. Gestation, parental investment, and energy investment all shape starting development. Juveniles are smaller, weaker, less protected.
- **Sexual reproduction with pregnancy**: Mate signaling (broadcast calls with radius), physical contact mating, female pregnancy with gestation duration gene, male energy transfer to mate, brood-size gene, parental investment divided across offspring.
- **Speciation**: Weighted genetic distance metric blending chromosome structure + trait expression. Functional traits (diet, size, muscle) count more than cosmetic traits (colour). Hierarchical species naming (Alpha -> Alpha.1 -> Alpha.1.1). Species become established after 10+ adults with both sexes. Hybrid offspring can create hybrid-derived species.
- **Scavenging vs hunting**: Two distinct meat-eating strategies. Scavenging starts with low-efficiency nibbles. Hunting requires mouth type + jaw strength + bite cycles. Carcass ripping is slower than live hunting recovery.
- **Emergent evolutionary trajectories** they observe: movement efficiency, food colour specialisation, land vs water specialisation, predator-prey arms races, scavenging niches, shell evolution, brain sophistication, reproductive strategy divergence (quality vs quantity), food scarcity adaptations, speciation events.

**What to steal:** Diploid genetics, creature memory system, juvenile development, shell defense, mate signaling, weighted speciation metric, advanced neuron specialisation groups.

#### The Bibites (thebibites.com)

An artificial life simulation available on Steam and itch.io. Created by Leo Caussan in 2017, built in Unity.

**Architecture parallels and lessons:**
- **NEAT neural networks**: Creatures start with empty brains (no connections). Through random mutations, connections form linking input to output neurons, triggering behaviors like forward movement that lead to eating and reproduction. Complex behaviors emerge over time: following pheromone trails, hunting, food stockpiling.
- **12 node activation functions**: Sigmoid (default), Linear, TanH, Sine (periodic), ReLU, Gaussian (bell curve, default 1.0), Latch (internal state, non-linear), Differential (outputs variation rate), Absolute, Multiply (accumulates by multiplying instead of adding), Integrator, Inhibitory. This diversity of node types enables much richer neural computation than our uniform tanh.
- **Procedural sprites**: Creature appearance generated from genes, visualising evolutionary adaptation. Similar to our body plan system but more sophisticated.
- **Pheromone system**: Production and sensing, used for communication and coordination. Evolved behaviors include following pheromone trails to hunt.
- **Grabbing and throwing**: Physical manipulation of pellets and other creatures. Adds physical interaction beyond just movement.
- **Materials and digestion simulation**: Multiple material types with different digestion properties.
- **Internal organs**: Genetically weighted apportionment of internal body space to different organs.
- **Engineering tools**: In-game editor to create custom creatures with specific genes and brain configurations. Challenge mode to test engineered creatures.
- **Planned features** (from their roadmap): Seasons/cycles/events, DOTS-based parallel computing, sexual reproduction with polymorphism, module-based systems for unbounded evolution, biomes, evolving ecosystems (plants evolve too).

**What to steal:** NEAT-style topology evolution starting from empty brains, diverse node activation functions, creature editor/engineering mode, challenge mode, grabbing/throwing physics.

#### Primordium (github.com/pplmx/primordium)

A massive-scale biological simulation engine powered by Rust, ECS, and NEAT neural networks. Runs in the terminal. Closest tech stack to EvolutionSim.

**Architecture parallels and lessons:**
- **Rust + ECS + Rayon**: Same technology choices as EvolutionSim. Supports 10,000+ entities with zero-jitter performance using parallel "Proposal Unzipping" pipeline.
- **NEAT-lite brains**: Dynamic graph-based brains that grow new neurons and connections. Metabolic cost per node (0.02) and per connection (0.005) prevents network bloat.
- **Kin recognition**: Entities sense the relative centroid of their lineage members (KX, KY inputs), enabling collective herding behaviors.
- **Chemical signaling**: Active chemical signals (SA, SB) provide substrate for evolved social coordination. Similar to our pheromone system.
- **Collective memory**: Lineages share persistent memory. Environmental goals and threats are reinforced across the entire ancestry, influencing neural bias globally.
- **Lifetime learning**: Hebbian plasticity allows brains to adapt weights in real-time based on reinforcement signals (Food/Pain).
- **Era system**: Population-driven narrative engine tracks world epochs (Genesis, Expansion, Decline, etc.).
- **Tree of Life**: Real-time ancestry visualization using petgraph. Tracks branching history of top 5 dominant dynasties.
- **Spatial hashing**: Lock-free sensory lookups for high-density populations.
- **Hall of Fame**: Real-time leaderboard of top 3 fittest organisms.
- **100% Clippy compliance and 40+ tests**: Quality gate approach we should adopt.

**What to steal:** Metabolic cost per neural connection, kin recognition sensors, era system for narrative tracking, Hebbian plasticity for lifetime learning, Hall of Fame leaderboard.

### Tier 2: Established Evolution Simulators

#### Species: Artificial Life, Real Evolution (Steam)

Steam Early Access game (2018, ~16.79 EUR). Scientifically-grounded emergent simulation. Currently considered abandonware (no updates in 3+ years, website down).

**Architecture parallels and lessons:**
- **Three pillars**: Variation (every creature uniquely defined by genes), Mutation (children are slightly modified versions of parents), Natural Selection (environment affects survival). Clean conceptual framework.
- **Player as god**: Trigger ice ages, world-spanning floods, manipulate gene pool to decide who eats and who starves. Environmental intervention tools.
- **Planned features that were never delivered**: Alternate locomotion methods, new genes and body parts, in-game science/investigation progression, performance optimization. Cautionary tale about scope management.
- **Community feedback**: 716 positive / 958 total reviews (7.2 rating). Praise for the concept, criticism for instability, crashes, and abandonment. Long-running simulations become unstable. Lesson: stability and save system robustness are critical.

**What to steal:** Environmental intervention tools (trigger disasters, manipulate food), in-game science/investigation progression system.

#### Framsticks (framsticks.com)

3D life simulation project active since 1996. Both mechanical structures (bodies) and control systems (brains) are modeled. Created by Maciej Komosinski and Szymon Ulatowski.

**Architecture parallels and lessons:**
- **Diverse experiment types**: Simple optimization, coevolution, open-ended/spontaneous evolution, distinct gene pools and populations, diverse genotype-phenotype mappings, species and ecosystem modeling. The flexibility of experiment design is a key differentiator.
- **Research-grade**: Used in evolutionary computation, AI, neural networks, biology, robotics, cognitive science, neuroscience, medicine, philosophy, VR, graphics, and art. Validates that evolution sims can be serious research tools.
- **Genotype-phenotype mapping**: Multiple mapping schemes available. Our genome uses a simple direct mapping (byte offset -> trait). Framsticks shows the value of supporting multiple mapping strategies.
- **Active development**: Still receiving commits as of 2026 (29 years of development). Sustainability through research community engagement.

**What to steal:** Multiple genotype-phenotype mapping options, experiment design flexibility, research community engagement.

#### ANLIFE: Motion-Learning Life Evolution (Steam, Feb 2025)

A relaxing evolution simulator where block creatures learn to move through a physics engine. Developed by a Japanese company with roots in a 2009 university project.

**Architecture parallels and lessons:**
- **Physics-based movement learning**: Creatures don't just move at a set speed; they physically learn to propel themselves. Movement is an emergent property of body shape + neural control + physics.
- **God-mode player interaction**: Help creatures, summon meteors, shape the world. Minimal UI, maximum atmosphere.
- **No goals, no story**: Pure sandbox observation. Marketed as "tranquil" and "healing." Shows that evolution sims can target the relaxation market.
- **Tech tree progression**: Unlock upgrades and techniques over time. Some players found this too quick to complete.
- **Development history**: Started as a grad student project, gained attention through Niconico, was redeveloped with corporate backing. Shows multiple paths from hobby to commercial.

**What to steal:** Physics-based movement (vs. our abstract velocity system), atmospheric/relaxation mode, tech tree progression for player engagement.

### Tier 3: Neuroevolution Research & Techniques

#### NEAT (NeuroEvolution of Augmenting Topologies)

Developed by Kenneth Stanley and Risto Miikkulainen at UT Austin (2002). The foundational algorithm for evolving neural network topologies.

**Key innovations:**
- **Starts minimal**: Begins with a perceptron-like network (only input + output neurons). Topology grows incrementally by inserting new neurons into connection paths or creating new connections between unconnected neurons.
- **Historical marking**: Each structural change gets a unique innovation number. This enables meaningful crossover between different topologies by matching genes with shared innovation numbers. Solves the competing conventions problem.
- **Speciation**: New topologies are protected by placing them in their own species. Fitness sharing within species prevents new innovations from being eliminated before they can optimize. Species become extinct when they stagnate.
- **Direct encoding**: Every neuron and connection is explicitly represented in the genotype. Simple but scales poorly for large networks.

**NEAT Extensions:**
- **rtNEAT (Real-Time NEAT)**: Evolution occurs in real-time instead of generation-by-generation. Each individual has a lifetime timer; when it expires, low-fitness individuals are replaced with offspring of high-fitness parents. Used in the NERO video game where players train robots in a sandbox then battle them.
- **HyperNEAT**: Uses CPPNs (Compositional Pattern-Producing Networks) as an indirect encoding. NEAT evolves a CPPN that generates network weights based on geometric spatial relationships between neurons. Enables evolution of large-scale networks with biological regularities: symmetry, repetition, locality. Key insight: neuron positions in space matter.
- **cgNEAT (Content-Generating NEAT)**: Evolves custom game content based on user preferences. Used in Galactic Arms Race to evolve unique particle system weapons.
- **odNEAT (Online Decentralized NEAT)**: Runs onboard robots during task execution. Island model with migration when robots meet. Each robot is self-sufficient but benefits from exchanging controllers.
- **Phased pruning**: Periodic pruning of network topologies to address unbounded growth concern.

**What to steal:** Innovation numbers for crossover compatibility, rtNEAT for real-time evolution (replaces generational reproduction), speciation to protect neural innovations, phased pruning to prevent bloat.

#### Neuroevolution Field Overview (Wikipedia)

**Key distinctions:**
- **Conventional neuroevolution**: Evolves only connection weights for fixed topology (what we do now).
- **TWEANNs**: Evolve both topology and weights (what NEAT does).
- **Direct encoding**: Genotype directly maps to phenotype (every neuron/connection explicit). Our approach.
- **Indirect encoding**: Genotype specifies rules for network construction. Enables modularity, compression, regularities. HyperNEAT/CPPN approach.
- **Uber AI Labs finding (2017)**: Simple structural neuroevolution is competitive with sophisticated gradient-descent deep learning, partly because neuroevolution is less likely to get stuck in local minima. Increased compute power in the 2010s made this practical.

**What to steal:** Consider indirect encoding (CPPN-style) for more compact genome representation of complex neural architectures. The Uber finding validates neuroevolution as a legitimate approach vs. gradient descent.

#### Neuroevolution Pond (MaxBittker)

Browser-based neuroevolution simulation. Notable for its solution to the competing conventions problem.

**Key innovation:**
- **Tutoring instead of crossover**: Instead of recombining parent genomes (which breaks semantically similar but differently configured weight sets), children are created by cloning one parent, then trained via backpropagation using input-response pairs from the other parent. This transfers phenotypical properties rather than genetic ones.
- **Spatial hash visualization**: Renders the spatial hash grid with density mapped to hue. Both functional and aesthetic.

**What to steal:** Tutoring-based reproduction as an alternative to crossover for neural weights. Spatial hash visualization for debugging.

### Tier 4: Emerging & Experimental Projects

#### Werld (github.com/nocodemf/werld)

Python-based open-ended evolution sim with NEAT brains.

**Key innovations:**
- **Motor pattern self-discovery**: Repeated beneficial effector sequences get promoted to compound actions and become heritable. The capacity and max pattern length are evolvable traits. Movement patterns literally evolve.
- **Cortex as optional**: `cortex_reliance` is a genome trait (0-1). Agents can evolve to be pure NEAT-brain or keep a fast associative reflex system. Some lineages evolve out of the cortex entirely, actually improving brain capacity.
- **Sensory channel discovery**: Sensory channels unknown at inception get discovered through evolution. Evolution upregulates the gain and suddenly a lineage can sense things its ancestors couldn't.
- **Communication evolution**: Agents learn to communicate/broadcast. Some learn to have their message heard, others get overheard. Communication is fully emergent.
- **Sexual crossover with NEAT gene alignment**: Full NEAT-compatible crossover between two parents.

**What to steal:** Evolvable motor patterns (compound actions), sensory channel discovery through evolution, cortex_reliance gene for optional reflex system.

#### bio-brain (github.com/tomaszwi66/bio-brain)

Real-time simulation with spiking neural networks and biologically accurate learning.

**Key innovations:**
- **STDP (Spike-Timing Dependent Plasticity)**: Pre-before-post creates eligibility for potentiation (LTP). Post-before-pre creates eligibility for depression (LTD).
- **Eligibility traces**: Decaying memory of recent spike coincidences (~25ms tau). Synaptic tagging mechanism.
- **Three-factor learning rule**: Spike timing + eligibility trace + neuromodulation (dopamine for reward, serotonin for punishment). Learning only occurs when neuromodulator levels are elevated.
- **Dopamine spikes** when creature approaches food. **Serotonin spikes** on enemy/poison contact.

**What to steal:** Three-factor learning rule (STDP + eligibility + neuromodulation) for lifetime learning. Dopamine/serotonin as reward/punishment signals.

#### Dosidicus (github.com/ViciousSquid/Dosidicus)

Cognitive sandbox with explicit neuron-level simulation.

**Key innovations:**
- **Neurogenesis**: Brain grows new structure through neurogenesis. Starts with 8 neurons.
- **Dual memory system**: Short-term and long-term memory.
- **Hebbian plasticity**: Real-time weight adaptation based on correlation.
- **Structural sensitivity**: Structure + experience = behavior. Small differences amplify over time. Early experiences alter trajectory.
- **Interpretability**: Every save file is a record of accumulated experience. You can trace the neural path that led to any behavior.

**What to steal:** Dual memory system (short-term + long-term), neurogenesis during lifetime, interpretability focus for neural visualization.

#### DigitalOrganism (github.com/MingyuDingUNC/DigitalOrganism)

Biological simulation with Liquid State Machine (2,100+ neurons).

**Key innovations:**
- **Neuroplasticity**: Brain rewires based on difficulty. Hard tasks increase connection density (synaptic bloom). Easy tasks prune unused connections.
- **Simulated hormones**: Cortisol increases reflex sensitivity and injects noise (stress makes it jittery and error-prone). Dopamine drops when bored.
- **Sleep cycle**: Enters dream state where it replays memories and restructures neural pathways using Numba-accelerated plasticity.
- **Pain injection**: Mistakes inject noise into thinking process, making it temporarily stupider.

**What to steal:** Simulated hormones (cortisol/stress, dopamine/boredom), sleep/dream cycle for memory consolidation, synaptic bloom/pruning based on task difficulty.

### Coevolution Research

Multiple academic and hobby projects demonstrate competitive co-evolution:

- **Predator-Prey Simulator (bmt26)**: Java GA where cat and mouse co-evolve. Crossover rate 0.6, ~6.5 mutations/generation. Observed arms races: mouse learns to dodge, cat learns to swat, mouse learns to repel, cat adapts, mouse refines repel. Emergent strategies develop over hundreds of generations.
- **Neuro-Evolution (HeroicKrishna160905)**: Dual neural populations in direct evolutionary competition. Shared genome architecture with opposing fitness objectives. Roulette-wheel selection + uniform crossover. Tracks fitness, genetic diversity, and spatial behavior. Heatmaps show population density evolution.
- **Coevolving Cellular Automata research**: Coevolutionary GA coevolves two non-interbreeding populations that interact as predator and prey. Arms races characterized by inverse fitness interaction. Red Queen effect: both species must constantly adapt just to maintain their fitness relative to each other.

**What to steal:** Track arms race metrics (predator speed vs prey speed over time), Red Queen detection (both species evolving but neither gaining advantage), heatmap visualization of population density.

### Game Design Lessons (Synthesized)

- **Species: ALRE cautionary tale**: Long-running simulations become unstable. Save system robustness and memory management are critical. Abandonware perception kills community trust. Ship stable before shipping features.
- **ANLIFE market positioning**: Evolution sims can target relaxation/atmosphere market. Minimal UI + beautiful visuals = broader audience. No goals can be a feature, not a bug.
- **The Bibites community**: YouTube content creation drives engagement. Engineering tools (creature editor) give players agency beyond observation. Challenge mode adds structured gameplay.
- **Tidepool documentation**: Their info page is a masterclass in communicating complex simulation mechanics to users. We need similar documentation for EvolutionSim.
- **Primordium quality**: 100% Clippy compliance and 40+ tests. Rust-specific quality gates should be our standard.
- **Black & White's AI**: Player feedback shaping creature behavior (reward/punish). Consider a god-hand mechanic.
- **Spore's staged evolution**: Different stages of complexity. Consider starting creatures simpler and letting complexity emerge.

### Technical References

- **NEAT paper** (Stanley & Miikkulainen, 2002): Foundational algorithm for topology evolution. http://nn.cs.utexas.edu/downloads/papers/stanley.ec02.pdf
- **rtNEAT paper** (Stanley, 2005): Real-time neuroevolution for video games (NERO). http://nn.cs.utexas.edu/downloads/papers/stanley.ieeetec05.pdf
- **HyperNEAT** (Stanley, D'Ambrosio, Gauci): Indirect encoding via CPPNs for large-scale neural networks. Enables symmetry, repetition, and locality in evolved networks.
- **Uber AI Labs (2017)**: Simple structural neuroevolution competitive with gradient-descent deep learning. Neuroevolution less likely to get stuck in local minima.
- **Coevolutionary GA research**: Arms races drive complexity. Inverse fitness interaction between predator/prey populations. Red Queen effect.
- **Cellular automata**: Relevant for tile physics and pattern emergence in the world grid.
- **Evolutionary computation (Wikipedia)**: Broader field encompassing genetic algorithms, evolutionary programming, evolution strategies, genetic programming, and learning classifier systems.

---

## Implementation Priority

### Tier 1: Core Improvements (Highest Impact)

1. **Wire unused genome traits** (buoyancy, pressure tolerance) into simulation
2. **Neuro-mutation in reproduction** (connect `Brain::mutate` to the reproduction system)
3. **Neural metabolic cost** (charge energy per neuron/connection, prevents bloat, creates pressure for efficient brains)
4. **Depth-based light attenuation** (make spectral system ecologically meaningful)
5. **Unit tests** (genome roundtrip, mutation bounds, physics stability, Clippy compliance)
6. **Spatial hash incremental updates** (performance for larger populations, target 10,000+ entities)

### Tier 2: Major Features

7. **Creature memory system** (gene-controlled capacity/retention, remember food/mates/predators, feeds into brain)
8. **NEAT neural topology evolution** (innovation numbers, speciation to protect new topologies, start minimal)
9. **Diverse node activation functions** (Latch for memory, Sine for periodicity, Gaussian, Differential, Multiply)
10. **Plant evolution** (plants reproduce and mutate, food-colour ecology)
11. **Shell/armor defense system** (damageable integrity, repair at energy cost, blocks weak attacks)
12. **Juvenile development** (newborns develop over childhood, not tiny adults)
13. **Map builder** (paint biomes, features, save/load maps)
14. **Replay system** (deterministic playback from snapshots)
15. **Chemical building blocks system** (per-tile chemical fields, chemically-specific biogenesis, chemical energy metabolism, directs first creature life through inherited chemical affinity)

### Tier 3: Depth & Polish

16. **Lifetime learning** (Hebbian plasticity with food/pain reinforcement, or STDP + neuromodulation)
17. **Flocking dynamics** (proper Boids + kin recognition for same-species groups)
18. **Scavenging vs hunting** (two distinct meat-eating strategies, evolutionary pathway from scavenger to predator)
19. **Trophic levels and food web visualization**
20. **Trait distribution histograms** in analytics
21. **Era system** (narrative engine tracking world epochs: Genesis, Expansion, Decline)
22. **Environmental intervention tools** (trigger disasters, manipulate food, god-hand mechanic)
23. **Creature editor/engineering mode** (design creatures, challenge mode)
24. **Currents and horizontal advection** in world physics
25. **Salinity field** and osmoregulation

### Tier 4: Advanced / Future

26. **rtNEAT** (real-time evolution replacing generational reproduction)
27. **HyperNEAT / CPPN indirect encoding** (compact genomes for complex neural architectures)
28. **Simulated hormones** (cortisol/stress, dopamine/boredom, sleep/dream cycle)
29. **Motor pattern self-discovery** (repeated beneficial actions become heritable compound actions)
30. **Sensory channel evolution** (new senses discovered through evolution, gain upregulation)
31. **Diploid genetics** (chromosome pairs, crossover during gamete formation, sex chromosomes)
32. **Multiplayer lockstep**
33. **Mod support**
34. **Sound system**
35. **3D genealogy viewer**
36. **Gene regulation and epigenetics**
37. **Co-evolution tracking and visualization** (arms race metrics, Red Queen detection)
38. **Collective/lineage memory** (shared memory across ancestry, influences neural bias)

---

## Success Metrics for 2.0

- **Performance**: 10,000+ creatures at 60 UPS on consumer hardware (currently capped at 2,000; Primordium achieves this with same tech stack)
- **Emergence**: Observe at least 3 distinct survival strategies emerge naturally per simulation run (Tidepool.life observes 10+ common trajectories)
- **Speciation**: Average 5+ species diverge from a single ancestor within 10 minutes
- **Co-evolution**: Predator-prey arms races visible in trait time-series with Red Queen detection
- **Replayability**: No two simulation runs produce the same outcome
- **Engagement**: A new user can understand what's happening within 5 minutes of observation
- **Stability**: Simulations run for 24+ hours without crashes or instability (Species: ALRE's cautionary tale)
- **Interpretability**: Every creature's behavior can be traced through its neural activations and genetic traits
