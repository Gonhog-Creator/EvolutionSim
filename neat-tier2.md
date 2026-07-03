# Brain Level 4: Topology NEAT (Speciation & Crossover)

## Goal

Level 4 extends Level 3 (Simple NEAT) into a true NeuroEvolution of Augmenting Topologies system where topology itself evolves across generations through speciation, historical-markings crossover, and structural mutation.

## Current State (Level 3 — Simple NEAT)

- `NeatGenome` stores a variable list of `NodeGene`s and `ConnectionGene`s.
- `InnovationTracker` allocates global node IDs and connection innovation numbers.
- Fixed `neural::Brain` creatures may graduate to NEAT with a small, memory-scaled per-birth probability (`neat_graduation_chance` in `sim.rs`), gated by `NEAT_GRADUATION_MIN_LATCH` and capped by `NEAT_GRADUATION_MAX_CHANCE`.
- Mutations exist: `mutate_weights`, `mutate_add_node`, `mutate_add_connection`.
- Reproduction only mutates the genome of the same brain type; there is no NEAT-specific crossover or speciation yet.

## What Level 4 Adds

1. **Minimal initial NEAT genome** (input + bias + output, no hidden nodes).
2. **NEAT structural mutations** integrated into the reproduction pipeline.
3. **NEAT speciation** to protect new topological innovations.
4. **Historical-markings crossover** for NEAT genomes.
5. **NEAT metabolic cost** per node and per connection.
6. **Creature reproduction can produce a NEAT child from NEAT parents** or a minimal NEAT child from the initial population.
7. **Analytics** to track topology complexity over time.

---

## Step-by-Step Implementation Plan

### 1. Minimal NEAT Initialization

**Purpose:** Level 3 NEAT is created from a pruned fixed brain. Level 4 should also support creatures that start with a minimal NEAT brain.

**Changes:**

- Add `NeatGenome::new_minimal(n_inputs: usize, n_outputs: usize, tracker: &mut InnovationTracker, rng: &mut SimRng) -> Self`.
- Create a fully connected bias + every input -> every output graph (no hidden nodes).
- Assign random weights to the initial connections using the same weight range as the fixed brain.

**Verification:**

- Unit test: `new_minimal_has_expected_topology` (already exists, expand to assert no hidden nodes and full input->output fan-out).
- `forward` on a minimal genome produces 10 bounded outputs.

### 2. NEAT-Specific Reproduction

**Purpose:** Currently `reproduce_creature` in `src/sim.rs` only mutates the genome of a fixed-brain creature. NEAT parents must produce a NEAT child via crossover and structural mutation.

**Changes in `src/sim.rs`:**

- Locate the `CreatureBrain::Neat(g)` branch in `reproduce_creature`.
- Instead of `g.mutate(...)`, create the child via a new `NeatGenome::crossover(a, b, rng)` method when two parents are available.
- For asexual reproduction (single parent), use `g.mutate(...)` with the structural mutation rates.
- Always run `mutate_weights` on the child.

**Verification:**

- Deterministic test: `neat_parent_reproduces_neat_child` (already exists, update it to assert structural change probability over many runs).

### 3. NEAT Speciation

**Purpose:** New topological structures (new nodes/connections) often reduce fitness initially before their weights can be optimized. Speciation protects these innovations by only comparing fitness within a species.

**Changes:**

- Add a `NeatSpecies` struct to `src/analytics.rs` (or a new `src/neat_species.rs` module):
  - `representative: NeatGenome` (or a compact compatibility vector).
  - `members: Vec<Entity>` or `Vec<GenomeId>`.
  - `adjusted_fitness_sum: f32`.
  - `age: u32`.
- Add `NeatCompatibility` metric:
  - `c1 * E / N + c2 * D / N + c3 * W` where:
    - `E` = excess genes count.
    - `D` = disjoint genes count.
    - `W` = average weight difference of matching genes.
    - `N` = number of genes in the larger genome (or 1 if both small).
  - Suggested constants: `c1 = 1.0`, `c2 = 1.0`, `c3 = 0.4`.
- Add a `NeatSpeciation` resource:
  - `species: Vec<NeatSpecies>`.
  - `next_species_id: u32`.
- Implement `assign_neat_species` system:
  - Run every `NEAT_SPECIATION_INTERVAL` fixed steps (e.g., 30s).
  - For each NEAT creature, compare its genome to each existing species representative.
  - If compatibility <= `NEAT_COMPATIBILITY_THRESHOLD`, add to that species; otherwise create a new species with this genome as the representative.
  - Update representatives (e.g., first member or a randomly sampled member).

**Verification:**

- Unit test: two minimal NEAT genomes with identical topology and similar weights are in the same species.
- Unit test: adding one node and splitting a connection creates a genome that is placed in a new species at a strict threshold.
- Deterministic test: speciation count is stable for a given seed after 1 minute of simulation.

### 4. Historical-Markings Crossover

**Purpose:** NEAT crossover aligns genes by innovation number so topological additions from both parents are inherited without guessing which genes match.

**Changes in `src/neat.rs`:**

- Add `NeatGenome::crossover(a: &NeatGenome, b: &NeatGenome, rng: &mut SimRng) -> NeatGenome`:
  - Determine the more fit parent (or pick randomly if equal fitness).
  - Iterate all innovation numbers present in either parent.
  - For matching genes: randomly choose one parent's version.
  - For disjoint/excess genes: inherit from the more fit parent.
  - Rebuild `id_to_index` and `output_indices` in the child.
  - Clone the more fit parent's `node_state` as a starting point (or reset to zero for fairness).
  - Clear `topo_cache` so it is recomputed on the next forward pass.

**Verification:**

- Unit test: crossover of two genomes with identical structure produces a child with the same structure.
- Unit test: crossover of genomes with disjoint innovations preserves both disjoint sets when the fitter parent has them.
- Property test: crossover child has no cycles (topological order exists).

### 5. Structural Mutation Rates

**Purpose:** Control the pace of topology growth and avoid runaway network expansion.

**Changes:**

- Add settings to `assets/config/settings.ron` (or internal constants):
  - `NEAT_ADD_NODE_RATE`: probability of adding a node per child.
  - `NEAT_ADD_CONNECTION_RATE`: probability of adding a connection per child.
  - `NEAT_WEIGHT_PERTURB_RATE`: probability of perturbing weights.
  - `NEAT_TOGGLE_CONNECTION_RATE`: probability of enabling/disabling a connection.
- Add `NeatGenome::mutate_structural(&mut self, rates: &NeatMutationRates, tracker: &mut InnovationTracker, rng: &mut SimRng)`.
  - Call `mutate_add_node`, `mutate_add_connection`, `mutate_weights`, and `mutate_toggle_connection` with the given probabilities.
- Wire into `reproduce_creature` so NEAT children go through this pipeline.

**Verification:**

- Deterministic test: with high mutation rates, average hidden node count increases over 100 births.
- Clamping test: total connections never exceed a reasonable cap (e.g., 500) or a per-creature metabolic limit.

### 6. NEAT Metabolic Cost

**Purpose:** Reward efficient brains. Without cost, evolution will add neurons and connections indefinitely.

**Changes in `src/sim.rs`:**

- In the metabolism calculation, when the creature has a `CreatureBrain::Neat`, compute:
  - `node_cost = node_count * NEAT_NODE_METABOLIC_COST`.
  - `connection_cost = enabled_connection_count * NEAT_CONNECTION_METABOLIC_COST`.
- Add this to the creature's `base_metabolism`.
- Suggested constants (from Primordium): `0.02` per node, `0.005` per connection.

**Verification:**

- Deterministic test: creatures with bloated NEAT topologies have lower net energy gain.
- Test: minimal NEAT creatures survive better than randomly expanded NEAT creatures in the same environment.

### 7. Replace Fixed-to-NEAT Graduation with Optional Unlock

**Purpose:** Level 3 forces all sufficiently complex fixed brains to become NEAT. Level 4 makes NEAT a first-class citizen from birth, so the population can be initialized directly with NEAT creatures.

**Changes:**

- Keep `from_brain_pruned` for compatibility, but add a config flag `START_WITH_NEAT_BRAINS`.
- When `true`, `abiogenesis` and `spawn_initial_creatures` create creatures with `CreatureBrain::Neat(Box::new(minimal_neat_genome))`.
- When `false`, retain the current fixed-brain graduation behavior.

**Verification:**

- Deterministic test: `start_with_neat_brains` produces a viable population that survives at least 60s.

### 8. Analytics for NEAT Complexity

**Purpose:** Observe whether evolution actually finds useful topologies.

**Changes in `src/analytics.rs`:**

- Add per-frame tracking:
  - `neat_creature_count`.
  - `avg_neat_nodes`.
  - `avg_neat_connections`.
  - `avg_neat_enabled_connections`.
  - `avg_neat_hidden_nodes`.
  - `neat_species_count`.
- Add a new `ChartTab::NeatTopology` or extend the analytics chart panel to show these series.

**Verification:**

- Manual: open the analytics window and confirm NEAT topology series are present.
- Deterministic test: metrics are collected and match the sum of live NEAT brains.

### 9. UI/UX Adjustments

**Changes in `src/charts.rs` and `src/creature_inspect.rs`:**

- The NEAT brain visualizer from Level 3 already handles arbitrary topology.
- Add a small label in the brain panel showing the creature's species ID or NEAT complexity.
- Ensure the visualizer still works for minimal NEAT brains (no hidden nodes).

**Verification:**

- Select a creature with a minimal NEAT brain: input/bias/output nodes are visible with all connections.

### 10. Testing & Stability

**Required tests:**

- Unit tests for speciation, crossover, and structural mutation.
- Deterministic tests for NEAT-only populations (survival, reproduction, no NaN/inf).
- Soak test variant with `START_WITH_NEAT_BRAINS=true` for 1 hour.

---

## Files to Modify

- `src/neat.rs` — add crossover, minimal init, structural mutation rates.
- `src/sim.rs` — add NEAT reproduction, metabolic cost, NEAT initial spawn.
- `src/components.rs` — add any new NEAT-related components (if needed).
- `src/analytics.rs` — add NEAT topology metrics.
- `src/charts.rs` — add analytics chart.
- `assets/config/settings.ron` — add NEAT settings.
- `src/settings.rs` — parse NEAT settings.

## Success Criteria

- A population started with minimal NEAT brains survives and reproduces.
- Average hidden node count increases over the first 5 minutes of simulation.
- Speciation keeps distinct topological families stable.
- NEAT metabolic cost prevents unbounded topology growth.
- All deterministic tests pass.
