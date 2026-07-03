# Input/Output Rework Plan

**Goal:** Replace the current behavior-menu output layer with a biologically grounded sensorimotor system, add evolvable body organs, and enable carnivory/camouflage arms races. All changes are designed to scale to 10,000 creatures.

---

## 1. New I/O Design

### Movement outputs (always present)

- `left_motor`
- `right_motor`

These are the only two outputs that directly move the body. Every behavior emerges from asymmetric activation.

### Action outputs (3, scaled by organs)

- `eat` — effectiveness = `output * mouth_size`
- `attack` — effectiveness = `output * jaw_size`
- `emit` — effectiveness = `output * gland_size`

A creature can have an `attack` output but deal zero damage if it has no jaw. A creature can have an `emit` output but release nothing if it has no gland.

### Input layout (fixed count, variable activity)

| Group | Count | Notes |
|---|---|---|
| Proprioception | 8 | energy, health, age, hunger, temperature delta, forward momentum, angular velocity, internal oscillator |
| Tactile | 4 | forward, left, right, rear contact |
| Chemoreception | 5 | food scent forward, food scent LR gradient, pheromone forward, pheromone LR gradient, tile nutrients |
| Vision | 5 or 10 | 1–2 eyes × 5 (intensity, hue, movement, creature, food); zeroed if eye missing |
| Vibration | 2 | sound direction, sound intensity |
| Social | 3 | kin density forward, kin density LR, nearest genetic similarity |
| World | 2 | pressure, ambient light |

**Total inputs:** 29 (1 eye) or 34 (2 eyes). We keep a fixed maximum so the fixed MLP and future NEAT I/O layers are stable, but unused eye slots are zeroed.

---

## 2. Organs

Organs are derived from the genome/body plan. They determine which inputs and outputs are effective, not which outputs exist.

| Organ | Effect | Genome traits |
|---|---|---|
| `eyes` | enables vision inputs | `eye_count` (0–2), `eye_angles`, `eye_fov`, `vision_range`, `sens_peak/width/strength` |
| `chemoreceptors` | enables scent inputs | existing nutrient/pheromone sensors |
| `mouth` | enables `eat` | `mouth_size` |
| `jaw` | enables `attack` | `jaw_size`, `attack_power`, `attack_speed` |
| `gland` | enables `emit` | `gland_size` |
| `tail` | scales forward thrust | `tail_len` |
| `fins` | scales turning | `fin_size` |
| `shell` | passive defense | `shell_strength`, `shell_repair` |

Each organ has a metabolic cost proportional to its size. A creature with no jaw pays no jaw cost.

---

## 3. Implementation Phases

### Phase 1: Genome and body plan

- Add `mouth_size`, `jaw_size`, `gland_size` to `Phenotype` and `BodyPlan`.
- Map these to new genome byte offsets.
- Add metabolic cost functions for each organ.

### Phase 2: Neural constants and data structures

- Change `N_OUTPUTS` from 10 to 5.
- Change `N_INPUTS` from 39 to a fixed maximum of 34 (or 29 if we drop the 2nd-eye option for the first pass).
- Remove the 3rd eye.
- Rewrite `SensorArray` with named getters and a clean index layout.
- Replace `BehaviorWeights` with `MotorOutput` + `NeuralActions`.

### Phase 3: Motor system

- Remove `behavior_mixer_system`.
- Add `motor_system`:
  - `left_motor` / `right_motor` produce differential thrust.
  - `tail_size` scales forward thrust.
  - `fin_size` scales turn rate.
  - Enforce max speed and turn rate from phenotype.
- Remove hard-coded steering behaviors (seek food, flee, wander, etc.). All behavior is learned.

### Phase 4: Sensor system

- Rewrite `sensor_system` to populate the new body-relative inputs.
- Use the tile background color for camouflage detection.
- Zero visual inputs for creatures with `eye_count == 0`.
- Make scent and pheromone gradients body-relative.

### Phase 5: Action system

- Rewrite `forage_system` to use `eat` output + `mouth_size`.
- Rewrite `neural_attack_system` to use `attack` output + `jaw_size`.
- Rewrite `signal_emission_system` to use `emit` output + `gland_size`.
- Keep passive collision damage for creatures with shell/spines.

### Phase 6: Carnivore and camouflage tuning

- Spawn meat immediately on death (or after 1–2s) instead of 15s.
- Increase meat energy value.
- Make plants patchier / lower density to create food deserts.
- Add background-color camouflage to vision.
- Speed up dietary lock shift when starving or when first eating meat.

### Phase 7: Save and NEAT compatibility

- Bump `SAVE_VERSION`.
- Update `save.rs` for new `SensorArray` / `NeuralActions`.
- Update NEAT input/output layer to match the fixed 34/5 layout.
- Update `creature_inspect.rs` and `charts.rs` neural visualizer.

### Phase 8: Testing and performance

- Determinism tests with fixed seed.
- Sensor/motor correctness tests.
- Profile with 1k, 5k, 10k creatures.
- Optimize spatial queries, sensor system, and neural evaluation.

---

## 4. Performance Rules for 10k Creatures

- **No heap allocation per creature per tick.** `SensorArray` stays a fixed-size array on the stack.
- **No per-creature branching on I/O topology.** Eye count is still a fixed max; we only zero slots.
- **Spatial queries once per tick.** The sensor system already uses a dedicated `SensorSpatialHash`; keep it and avoid double queries.
- **Batch neural evaluation.** Evaluate all fixed brains of the same size in one pass where possible.
- **Avoid per-creature ECS component lookups.** Use `Query` iteration and keep data hot.
- **No per-creature allocations in motor or action systems.** All state is components, not temporary `Vec`s.
- **Use `f32` everywhere.** No `f64` conversions.
- **Profile before micro-optimizing.** Use `SystemTimings` to find the actual bottleneck.

---

## 5. Predicted Evolution

1. **Herbivores and floaters** dominate early: small mouths, no jaws, low metabolism.
2. **Scavengers** appear once meat is available quickly: large mouth, no jaw, slow movement.
3. **Predators** evolve: jaw + tail + fins + good eyes. They chase smaller prey.
4. **Arms race**:
   - Prey evolve camouflage (match tile color), speed, or schooling.
   - Predators evolve better spectral vision and larger jaws.
5. **Niche partitioning**:
   - Floaters in low-food zones.
   - Grazers in plant-rich zones.
   - Scavengers near death zones.
   - Predators at zone boundaries.

---

## 6. Future: Full NEAT Organs

After this rework, the next step is to let the genome encode 0–3 custom organs. Each organ:

- Has a type (sensor, actuator, internal).
- Adds a fixed number of input or output neurons.
- Has a size and metabolic cost.
- Can be duplicated, lost, or repurposed by mutation.

This requires a modular NEAT genome where the input/output layer is part of the evolvable topology. It is out of scope for this pass but the fixed-maximum I/O layout we are building now is the stepping stone.

---

## 7. Immediate Next Steps

1. Implement Phase 1: genome/body-plan organs.
2. Implement Phase 2: new neural constants and data structures.
3. Implement Phase 3: motor system.
4. Then iterate on sensors, actions, and tuning.
