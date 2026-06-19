# Genome Map — EvolutionSim

This file documents the binary layout of the two genomes in the simulation, what each byte/field does, and every place in the codebase that depends on the layout or size. Keep this in sync when adding traits or changing genome length (e.g. 128 → 256 bytes).

## 1. Overview

| Genome | File | Size | Hash region | Purpose |
|--------|------|------|-------------|---------|
| Creature genome | `src/genome.rs` | 128 bytes | First 32 bytes | Creature traits, neural seed, color, species ID |
| Plant genome | `src/genome.rs` | 32 bytes | All 32 bytes | Plant growth, color, food traits |

The creature genome is treated as the "canonical hash" for a species: the simulation derives the species ID (`SpeciesId`) and computes Hamming distance from the **first 32 bytes only**. If you expand the genome to 256 bytes, decide whether the species/hash region stays 32 bytes or grows.

---

## 2. Creature Genome Layout (`Genome`)

Source: `src/genome.rs:36` (`pub struct Genome { pub bytes: [u8; 128] }`)

| Offset | Size | Constant | Field / Trait | Decode range | Used in |
|--------|------|----------|---------------|--------------|---------|
| 0 | 1 | `OFF_VERSION` | format version | always `1` | `Genome::from_rng` sets it; mutations skip it |
| 1 | 1 | `OFF_SPEED` | speed | 10.0 – 120.0 (m/s) | `movement_system`, `creature_ai` |
| 2 | 1 | `OFF_SIZE` | size | 0.3 – 2.5 (multiplier) | `CreatureBundle::new`, `attack_system`, `movement_system` |
| 3 | 1 | `OFF_METABOLISM` | metabolism | 0.5 – 5.0 | `metabolism_system`, `forage_system` |
| 4 | 1 | `OFF_GILL_EFF` | gill efficiency | 0.5 – 3.0 | `metabolism_system` (O₂ multiplier) |
| 5 | 1 | `OFF_BUOYANCY` | buoyancy | -1.0 – 1.0 | decoded but currently unused in movement |
| 6 | 1 | `OFF_THERMAL_PREF` | thermal preference | 0.0 – 40.0 °C | `metabolism_system`, `creature_ai` |
| 7 | 1 | `OFF_PRESSURE_TOL` | pressure tolerance | 0.0 – 1.0 | decoded but currently unused |
| 8–11 | 4 | `OFF_NEURAL_SEED` | neural seed (u32 LE) | any u32 | `Brain::from_seed` in `src/neural.rs` |
| 12–14 | 3 | `OFF_COLOR` | RGB color | [0,1] per channel | `CreatureBundle::new`, `charts.rs`, `analytics.rs` |
| 15 | 1 | `OFF_PERSONAL_SPACE` | personal space | 10.0 – 60.0 | `reproduction_system`, `creature_ai` |
| 16 | 1 | `OFF_FORAGE_THRESHOLD` | forage threshold | 0.1 – 0.9 | `creature_ai` |
| 17 | 1 | `OFF_MAX_HEALTH` | max health | 80.0 – 200.0 | `CreatureBundle::new`, `attack_system` |
| 18 | 1 | `OFF_REGENERATION` | regeneration | 0.0 – 3.0 | `health_regen_system` |
| 19 | 1 | `OFF_ATTACK_SPEED` | attack speed | 0.5 – 5.0 s | `attack_system` |
| 20 | 1 | `OFF_FOOD_MASK` | edible food mask | bit flags | `derive_diet`, `mutate`, `forage_system` |
| 21 | 1 | `OFF_DIETARY_FLEX` | dietary flexibility | 0.0 – 1.0 | `mutate`, `forage_system`, `CreatureBundle::new` |
| 22 | 1 | `OFF_EYE_COUNT` | eye count | 0..3 | `creature_ai`, `metabolism_system` |
| 23 | 1 | `OFF_EYE_ANGLE_1` | eye 1 angle | -π – π rad | `creature_ai` |
| 24 | 1 | `OFF_EYE_ANGLE_2` | eye 2 angle | -π – π rad | `creature_ai` |
| 25 | 1 | `OFF_EYE_ANGLE_3` | eye 3 angle | -π – π rad | `creature_ai` |
| 26 | 1 | `OFF_VISION_RANGE` | vision range | 50.0 – 200.0 | `creature_ai` |
| 27 | 1 | `OFF_COLOR_SENS` | color sensitivity | 0.1 – 0.5 | `creature_ai` |
| 28 | 1 | `OFF_SENS_PEAK` | spectral sensitivity peak | 0..8 (300–1100 nm) | `creature_ai` (sensor system) |
| 29 | 1 | `OFF_SENS_WIDTH` | spectral sensitivity width | 0.5..8 (bands) | `creature_ai` (sensor system) |
| 30 | 1 | `OFF_SENS_STRENGTH` | spectral sensitivity strength | 0.0 – 1.0 | `creature_ai` (sensor system) |
| 31 | 1 | `OFF_MARK_PEAK` | spectral marking peak | 0..8 (300–1100 nm) | `creature_ai` (sensor system) |
| 32 | 1 | `OFF_MARK_WIDTH` | spectral marking width | 0.5..8 (bands) | `creature_ai` (sensor system) |
| 33 | 1 | `OFF_MARK_STRENGTH` | spectral marking strength | 0.0 – 1.0 | `creature_ai` (sensor system) |
| 34 | 1 | `OFF_EYE_FOV` | per-eye field of view | 0.2 – 2.0 rad | `creature_ai` |
| 35–127 | 93 | — | reserved / free | — | safe for future traits; mutations currently skip byte 0 only |

### Creature mapping helpers
- `map_byte(b, lo, hi)` → `src/genome.rs:133`
- `read_u32(bytes, off)` → `src/genome.rs:137`
- `Genome::decode()` → `src/genome.rs:157`
- `Genome::mutate()` → `src/genome.rs:197`
- `Genome::from_rng()` → `src/genome.rs:142`
- `Genome::canonical_id()` → `src/genome.rs:191` (SHA-256 of all 128 bytes)
- `SpeciesId::from_genome()` → `src/genome.rs:13` (SHA-256 of first 32 bytes, keeps first 8)
- `SpeciesId::genome_distance()` → `src/genome.rs:23` (Hamming distance of first 32 bytes)
- `genome_from_seed()` → `src/genome.rs:266`

---

## 3. Plant Genome Layout (`PlantGenome`)

Source: `src/genome.rs:276` (`pub struct PlantGenome { pub bytes: [u8; 32] }`)

| Offset | Size | Constant | Field | Decode range | Used in |
|--------|------|----------|-------|--------------|---------|
| 0 | 1 | `PG_VERSION` | version | always `1` | `PlantGenome::from_rng` |
| 1 | 1 | `PG_MAX_AGE` | max age | 10.0 – 100.0 | `plants.rs` growth |
| 2 | 1 | `PG_GROWTH_RATE` | growth rate | 0.3 – 2.0 | `plants.rs` |
| 3 | 1 | `PG_MAX_DEPTH` | max depth | 2 – 10 | `plants.rs` |
| 4 | 1 | `PG_MAX_STEMS` | max stems | 5 – 80 | `plants.rs` |
| 5 | 1 | `PG_SEGMENT_LEN` | segment length | 20.0 – 60.0 | `plants.rs` |
| 6 | 1 | `PG_BASE_THICKNESS` | base thickness | 2.0 – 12.0 | `plants.rs` |
| 7 | 1 | `PG_BUD_INTERVAL` | bud interval | 1.0 – 10.0 | `plants.rs` |
| 8 | 1 | `PG_BUD_ENERGY` | bud energy | 5.0 – 40.0 | `plants.rs` |
| 9 | 1 | `PG_ATTRACTION` | attraction radius | 20.0 – 80.0 | unused in current code |
| 10 | 1 | `PG_BRANCH_SPREAD` | branch spread | 0.3 – 2.0 | `plants.rs` |
| 11–13 | 3 | `PG_COLOR` | RGB color | [0,1] | `plants.rs` |
| 14 | 1 | `PG_NUTRIENT_DRIP` | nutrient drip | 0.01 – 0.05 | `plants.rs` |
| 15 | 1 | `PG_LSYSTEM_ANGLE` | L-system angle | — | defined but unused in `decode()` |
| 16 | 1 | `PG_BUD_ENERGY_MIN` | bud energy min | 2.0 – 20.0 | `plants.rs` |
| 17 | 1 | `PG_BUD_ENERGY_MAX` | bud energy max | 10.0 – 80.0 | `plants.rs` |
| 18 | 1 | `PG_BUD_GROWTH_RATE` | bud growth rate | 0.05 – 0.5 | `plants.rs` |
| 19–31 | 13 | — | reserved | — | free for future traits |

Plant helpers:
- `PlantGenome::from_rng()` → `src/genome.rs:325`
- `PlantGenome::decode()` → `src/genome.rs:334`
- `PlantGenome::mutate()` → `src/genome.rs:358`

---

## 4. Cross-Reference: Every Location That Depends on the Genome

### `src/genome.rs` — source of truth
- `Genome` struct size: `[u8; 128]` at line 36
- `PlantGenome` struct size: `[u8; 32]` at line 276
- All `OFF_*` constants (including `OFF_FOOD_MASK`, `OFF_UV_SENS`, `OFF_UV_REFLECT`)
- All `PG_*` constants at lines 306–322
- `from_genome` hashes `&genome.bytes[..32]` at line 15
- `genome_distance` compares `a.bytes[..32]` at line 24
- `mutate` bit-flip range covers 128 bytes × 8 bits
- `canonical_id` hashes all 128 bytes
- `FoodType`, `FoodMask`, `derive_diet`, and UV constants are defined here

### `src/analytics.rs` — species node only stores first 32 bytes
- `SpeciesNode.representative_genome: [u8; 32]` at line 74
- Reconstructs a `Genome` from only the first 32 bytes
- This means **only the first 32 bytes of a creature genome are persisted** in species/genealogy saves. If you add traits beyond byte 31, the species representative will not preserve them unless you increase this array and update every reconstruction site.
- Uses `derive_diet(p.food_mask)` for dominant-diet stats

### `src/charts.rs` — genealogy UI reads color bytes
- Uses `OFF_COLOR` (`species_color`)
- Reads `node.representative_genome` bytes 0–31 to reconstruct `Genome`
- Border color uses `derive_diet(genome.decode().food_mask)`
- Detail panel shows food mask, UV sensitivity, and UV reflectance

### `src/components.rs` — ECS component wrappers
- `CreatureGenome(pub Genome)` at line 27
- `PlantGenome(pub crate::genome::PlantGenome)` at line 75
- `CreatureBundle::new()` decodes the genome and creates the creature
- `DietaryLock` is initialized from `derive_diet(phenotype.food_mask)`

### `src/sim.rs` — spawning and reproduction
- `Genome::from_rng` (initial species creation) now sets a classic food mask
- `genome.0.mutate(...)` (reproduction) flips food bits and mutates UV traits
- `forage_system` checks `food_mask` before eating any food type
- `attack_system` only allows meat-eaters to attack

### `src/neural.rs` — brain seeded from genome
- `Brain::from_seed(phenotype.neural_seed)` at line 24
- `neural_seed` comes from `OFF_NEURAL_SEED` (bytes 8–11)
- `N_INPUTS` increased to 27 to include `light_level` and `uv_diff`

### `src/save.rs` — save/load enforces 128-byte length
- `CreatureRecord.genome: Vec<u8>` at line 26
- `rec.genome.len() != 128` check at line 138
- `let mut bytes = [0u8; 128]` at line 142
- `Genome { bytes }` at line 144

### `src/plants.rs` — plant genome usage
- `PlantGenome::from_rng` at lines 305, 376, 424
- `genome.decode()` at lines 306, 377, 425
- Uses `PlantPhenotype` fields throughout growth/budding

### `src/creature_ai.rs` — reads decoded phenotype
- Uses `phenotype.0.*` everywhere (speed, size, eye angles, color, food_mask, uv_sensitivity, etc.)
- New sensors: `light_level` (tile visible light) and `uv_diff` (nearest creature UV similarity)
- Does not touch raw bytes directly; safe from layout changes as long as `Phenotype` is updated

### `src/world.rs` — light system
- `LightSpectrum`, `LightLevel`, and `LightGrid` resources
- `init_world` fills `LightGrid` with full-spectrum light for development
- Future ray-casting day/night system will replace the fill

### `src/main.rs`
- Imports / registers plugins only; no direct genome layout dependency found.

---

## 5. Changing Genome Size (e.g. 128 → 256 bytes)

If you expand the creature genome, update these locations in order:

1. **`src/genome.rs:36`** — change `[u8; 128]` to `[u8; 256]`.
2. **`src/genome.rs:142`** — `Genome::from_rng` creates `[0u8; 256]` and fills all bytes.
3. **`src/genome.rs:202`** — bit-flip mutation range `8u32..1024` should become `8u32..2048` (or use `genome.bytes.len() * 8`).
4. **`src/genome.rs:15` / `src/genome.rs:24`** — decide whether species hash/compare stays at first 32 bytes or grows. If you change it, old saves will produce different `SpeciesId`s.
5. **`src/save.rs:138`** — change `rec.genome.len() != 128` to `!= 256`.
6. **`src/save.rs:142`** — change `[0u8; 128]` to `[0u8; 256]`.
7. **`src/analytics.rs:74`** — decide whether `representative_genome` grows. If you keep it `[u8; 32]`, new bytes 32–255 are lost on save/load.
8. **`src/analytics.rs`** — all six `b[..32].copy_from_slice(&node.representative_genome)` reconstructions must be updated if you store more bytes.
9. **`src/charts.rs`** — color reconstruction uses only first 32 bytes; no change needed unless `OFF_COLOR` moves or the representative array grows.
10. **`src/components.rs`** — no change; `CreatureGenome` wraps `Genome` generically.
11. **New trait offsets** — add new `OFF_*` constants in the 34–255 range and update `Genome::decode()` and `mutate()` field lists.

### For plant genome (32 → 64 bytes)
1. `src/genome.rs:276` — change `[u8; 32]` to `[u8; 64]`.
2. `src/genome.rs:325` — `PlantGenome::from_rng` creates `[0u8; 64]`.
3. `src/genome.rs:362` — bit-flip range `8u32..256` should become `8u32..512`.
4. Add new `PG_*` offsets and decode them in `PlantGenome::decode()`.

---

## 6. Save Compatibility Notes

- Save files store the full creature genome as a `Vec<u8>` and the species representative as `[u8; 32]`.
- Changing `Genome` size breaks loading old saves unless you add a migration: pad short genomes with zeros, or reject old saves with a version check.
- `SpeciesId` is derived from the first 32 bytes. If you keep the first 32 bytes layout unchanged, species IDs remain stable across genome size changes.
- Plant genomes are regenerated on each world creation; they are not currently saved/loaded as part of creature save data, so plant size changes are less risky.

---

## 7. Future-Proofing Checklist

Before adding a new trait:
- [ ] Pick a free offset in the layout table above.
- [ ] Add a new `OFF_*` constant in `src/genome.rs`.
- [ ] Add the field to `Phenotype` in `src/genome.rs`.
- [ ] Add the decode line in `Genome::decode()`.
- [ ] Add the offset to `Genome::mutate()` field list if it should mutate.
- [ ] Update `CreatureBundle::new` or systems if the trait needs initialization.
- [ ] Update this file with the new offset and usages.
