# Brain Level 5: Recurrent NEAT (Plasticity & Indirect Encoding)

## Goal

Extend the Level 4 NEAT system from feedforward topology evolution to recurrent, plastic, and indirectly encoded brains. This enables creatures to remember temporal patterns, learn from experience during their lifetime, and evolve much larger neural architectures from compact genomes.

## Prerequisite

Level 4 (topology evolution, speciation, crossover, metabolic cost) must be implemented and stable. The documents assume `NeatGenome` already supports dynamic nodes/connections, speciation, and historical-markings crossover.

## What Level 5 Adds

1. **Recurrent NEAT connections** — connections that feed back into earlier nodes or into the same node, enabling memory.
2. **Expanded activation function set** — move beyond Tanh/Latch to Sigmoid, Linear, ReLU, Sine, Gaussian, Absolute, SoftSign, Differential, Multiply, Integrator.
3. **Lifetime learning** — Hebbian plasticity or neuromodulated weight updates during a creature's life.
4. **rtNEAT (real-time NEAT)** — replace the slowest-performing creatures with mutated children in real time, instead of waiting for generational reproduction.
5. **HyperNEAT / CPPN** — evolve a small Compositional Pattern Producing Network that generates the full brain weights from geometric relationships.
6. **Performance & UX polish** — batch neural evaluation, better topology visualizer for recurrent networks, analytics for plasticity.

---

## Step-by-Step Implementation Plan

### 1. Recurrent NEAT Connections

**Purpose:** Feedforward NEAT cannot remember state except via `Activation::Latch`. True recurrent connections allow arbitrary memory loops.

**Changes in `src/neat.rs`:**

- Add a `recurrent: bool` flag to `ConnectionGene`.
- Update the topological sort to fall back to a stable evaluation order when recurrent connections are present.
- Implement a recurrent forward pass:
  - For each node, gather enabled incoming connections (including recurrent ones).
  - Evaluate nodes in the static order (or in cycles if using an iterative relaxation solver).
  - Store the current node value into a circular buffer so recurrent connections can read the previous tick's value.
- Add `mutate_add_recurrent_connection`:
  - Pick a source node.
  - Pick a target node that is at or before the source in the base order (or any node if using a generic recurrent evaluator).
  - Ensure no duplicate connections (same source, target, and direction).

**Verification:**

- Unit test: a recurrent network with a self-loop can sustain a value across ticks.
- Unit test: `forward` produces finite outputs for 100 consecutive ticks.
- Unit test: a simple oscillator circuit (Sine + self-loop) produces periodic output.

### 2. Expanded Activation Functions

**Purpose:** Different computations require different activation shapes. The Bibites uses 12 activations; EvolutionSim currently has a subset.

**Changes in `src/neural.rs`:**

- Extend the `Activation` enum:
  - Add `Differential` — outputs the change in input from the last tick.
  - Add `Multiply` — accumulates by multiplying inputs.
  - Add `Integrator` — accumulates by summing inputs over time.
  - Add `Inhibitory` — negates and dampens input.
- Ensure `Activation::apply` handles per-node state.
- Update `NeatGenome` to allow hidden nodes to use any of these activations, not just Tanh/Latch.

**Verification:**

- Unit test: each new activation produces finite output for random inputs.
- Deterministic test: a population with expanded activations survives a 5-minute run.
- Visual test: the brain panel shows the activation type for each hidden node (e.g., in a tooltip or outline).

### 3. Lifetime Learning (Hebbian Plasticity)

**Purpose:** Let creatures adapt during their lifetime, not just across generations.

**Changes:**

- Add `learning_rate` to the creature phenotype (or to each connection's weight).
- Add `plasticity: f32` to `ConnectionGene` (genome-encoded per connection).
- Implement a Hebbian update rule during the forward pass or in a separate `neural_learning_system`:
  - `delta_w = learning_rate * plasticity * (pre_activation * post_activation)`.
  - Clamp weights to a fixed range.
- Separate "evolved" baseline weights from "learned" plastic weights so reproduction only inherits the baseline.

**Verification:**

- Unit test: a Hebbian connection strengthens when pre and post fire together.
- Unit test: learned weights reset at birth and only the baseline weights are inherited.

### 4. rtNEAT — Real-Time NEAT

**Purpose:** Replace the current generational-only NEAT evolution with continuous evolution. Low-fitness creatures are periodically removed and replaced with mutated children of high-performing ones.

**Changes in `src/sim.rs`:**

- Add `rtneat_system`:
  - Every `RTNEAT_INTERVAL` fixed steps, evaluate all NEAT creatures' recent fitness (e.g., energy gained, age, reproduction count).
  - Identify the bottom `RTNEAT_REPLACE_FRACTION` of creatures.
  - For each removed creature, select a parent from the top performers (within the same species, if possible), produce a mutated child, and spawn it at the parent's position with energy.
- Add a `fitness_window` per creature to track recent performance.
- Ensure rtNEAT does not interfere with normal reproduction.

**Verification:**

- Deterministic test: rtNEAT population remains stable over 2 minutes.
- Deterministic test: average fitness increases over time.

### 5. HyperNEAT / CPPN Encoding

**Purpose:** Evolve large, geometrically regular brains from a compact genome. A CPPN generates weights based on the (x,y) positions of source and target nodes.

**Changes:**

- Add a new `Cppn` struct in `src/neat_hyper.rs`:
  - Input: `(x1, y1, x2, y2)` plus a bias.
  - Hidden layers: small NEAT or fixed topology.
  - Output: connection weight and presence.
- Add `HyperNeatGenome`:
  - Contains a `Cppn` and a substrate layout (input/bias/hidden/output positions).
  - Generates the full `NeatGenome` on demand by querying the CPPN for every pair of substrate nodes.
- Add a `NeatGenome::from_cppn` builder.
- Wire into reproduction: crossover happens at the CPPN level, not the substrate level.

**Verification:**

- Unit test: a CPPN can generate a structured weight pattern (e.g., symmetry).
- Unit test: a HyperNEAT genome expands to a valid feedforward `NeatGenome`.

### 6. Batch Neural Evaluation

**Purpose:** Improve performance when many creatures share the same or similar topology.

**Changes:**

- Add `NeatGenome::forward_batch(inputs: &[&[f32]]) -> Vec<Vec<f32>>`.
- Group creatures by topological hash and evaluate each group in a single batch.
- Use this in the movement AI system when processing many NEAT creatures.

**Verification:**

- Benchmark: batch evaluation is faster than one-by-one for 100+ creatures.
- Deterministic test: batch outputs match individual outputs.

### 7. Visualizer & Analytics Upgrades

**Changes in `src/charts.rs`:**

- For recurrent connections, draw a curved line or arrow indicating the feedback direction.
- Show node activation type in a tooltip or small label.
- Show "plastic" connections with a dashed outline.
- Add analytics charts:
  - Average recurrent connection count.
  - Activation function distribution.
  - Average learning rate.
  - rtNEAT replacement rate.

**Verification:**

- Manual: select a recurrent NEAT creature and observe the recurrent connection arrows.
- Deterministic test: analytics series match the live population.

### 8. Performance & Stability

**Changes:**

- Add a maximum recurrent depth or fixed number of recurrent evaluation steps.
- Add a maximum connection cap for CPPN-generated substrates.
- Add a `NEAT_MAX_NODES` hard cap to prevent memory blow-up.

**Verification:**

- Long soak test (1 hour) with recurrent NEAT and rtNEAT enabled.
- Memory profile: no unbounded growth.

---

## Files to Modify

- `src/neural.rs` — expand activation functions.
- `src/neat.rs` — add recurrent connections, plasticity, batch evaluation.
- `src/neat_hyper.rs` (new file) — HyperNEAT/CPPN encoding.
- `src/sim.rs` — add rtNEAT, lifetime learning system.
- `src/analytics.rs` — add Level 5 metrics.
- `src/charts.rs` — recurrent arrows, plasticity indicators, new charts.
- `src/settings.rs` — add Level 5 settings.
- `assets/config/settings.ron` — add new toggles.

## Suggested Execution Order

1. **Expanded activations** — lowest risk, improves expressiveness immediately.
2. **Recurrent connections** — extends memory, can be gated behind a feature flag.
3. **Lifetime learning** — high impact, but requires careful tuning to avoid runaway plasticity.
4. **rtNEAT** — high impact on evolution dynamics, test determinism carefully.
5. **HyperNEAT** — most complex, best saved for after the rest is stable.

## Success Criteria

- Recurrent NEAT creatures outperform feedforward creatures in tasks requiring memory (e.g., tracking periodic food, predator patrol routes).
- Plasticity produces measurable behavioral adaptation within a single lifetime.
- rtNEAT maintains population stability while driving continuous improvement.
- HyperNEAT can generate 100+ node substrates from a compact CPPN.
- All deterministic tests pass with Level 5 features enabled.
- No regressions in frame time or memory usage.
