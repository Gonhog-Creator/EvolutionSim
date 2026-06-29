# EvolutionSim 2.0 Execution Checklist (Polish-First)

This checklist turns `game_2.0_goals.md` into a practical execution plan focused on shipping a polished, stable game.

## 0) Baseline (Current State)

- [x] Buoyancy trait used in movement.
- [x] Pressure tolerance used in metabolism.
- [x] Neural mutation wired into reproduction.
- [x] Neural metabolic cost added.
- [x] Depth/angle light attenuation implemented.
- [ ] Spatial hash incremental updates (still full rebuild each tick).
- [x] CI quality gates (`fmt`, `clippy`, `test`) -> `.github/workflows/ci.yml`.
- [x] Benchmark/property-test tooling (`criterion`, `proptest`) wired as dev-deps; first bench `benches/spatial_hash.rs`.
- [ ] Replay/snapshot system.

---

## 1) Workstream A — Deterministic Test Platform (Start Here)

Goal: reproducible, seed-based simulation checks for long-term stability and known outcomes.

### A1. Test Harness Skeleton

- [x] Seed-configurable test app (`test_app_with_seed`) in `src/sim.rs` tests.
- [x] Helper to run app for `N` fixed steps with specific seed/settings (`step`).
- [x] Helper to capture compact outcome snapshots (`capture_snapshot` -> `DeterministicSnapshot`):
  - population (counted from live `Creature` entities)
  - births/deaths breakdown (starvation/age/combat)
  - food/meat/nutrient consumed (quantized to milli-units)
  - living species count
  - key trait aggregates (avg speed/size/metabolism)
- [ ] (Optional) Promote harness to a shared `tests/` integration target if reused outside `sim.rs`.

### A2. Scenario-Based Assertions (Specific Outcomes)

- [x] Scenario 1: nutrient-rich spawn tile -> creature survives, nutrient-poor control dies (`deterministic_nutrient_survival_control`).
- [x] Scenario 2: high-energy creature reproduces within bounded step window (`deterministic_reproduction_window_high_vs_low_energy`).
- [x] Scenario 3: low-energy creature does not reproduce in same window (same test).
- [x] Scenario 4: same seed + same steps -> identical summary snapshot (`deterministic_snapshot_matches_for_same_seed_and_steps`).
- [x] Scenario 5: save/load at step K -> final snapshot matches no-save control at step N (`save_load_roundtrip_preserves_continuation`).
  - Switched `SimRng` from non-clonable `StdRng` to `ChaCha8Rng` so its state can be captured and restored.
  - Added `save_world`/`load_world` in-memory helpers in `src/save.rs`.
  - Production file-system save/load now serializes/restores `SimRng` via `SaveData.rng` (enabled `ron` `integer128` feature for `ChaCha8Rng` state).
- [x] World generation: stone border no longer seals the water surface; the air/liquid interface is open while the sides and bottom remain confined.
- [x] Scenario 6: long-run soak (fixed seed, scaled 200s; full 1h via `STEPS=216_000`) -> no panic, no NaN/inf, population stays under cap (`soak_long_run_stays_stable_and_finite`).

### A3. Golden Snapshot Regression

- [ ] Commit one or more golden snapshots for canonical seeds.
- [ ] Add strict-mode comparison for critical metrics and tolerance-mode for noisy metrics.
- [ ] Add update workflow for intentional gameplay changes (explicit snapshot refresh step).

### A4. Stability Gates

- [ ] Define release gate: deterministic suite must pass 100% on CI.
- [ ] Define release gate: soak test must pass X consecutive runs.

---

## 2) Workstream B — Quality Gates + Tooling

Goal: prevent regressions while feature work continues.

- [x] Add CI workflow (`.github/workflows/ci.yml`):
  - `cargo fmt --all -- --check`
  - `cargo clippy --all-targets --all-features -- -D warnings`
  - `cargo test --lib --tests`
- [x] Add `dev-dependencies` for `proptest` and `criterion`.
- [x] Add a small benchmark target for hot systems (spatial hash rebuild + query: `cargo bench --bench spatial_hash`).
- [x] Library facade (`src/lib.rs`) exposes modules so benches/integration tests can link without code duplication.
- [x] Swap spatial hash backing store to `bevy::platform::collections::HashMap` (foldhash) for faster cell lookups; all deterministic tests still pass.
- [ ] Add deterministic test command(s) documented in repo.

---

## 3) Workstream C — Performance for 2.0 Polish

Goal: measurable UPS headroom before adding heavy new systems.

- [ ] Replace full spatial hash rebuild with incremental updates for moved entities.
- [ ] Profile before/after using in-game timings and benchmark harness.
- [ ] Add regression check for UPS at representative populations.
- [ ] Set and track performance target milestones (3k -> 5k -> 8k+ creatures).

---

## 4) Workstream D — Reliability and Replayability

Goal: long-session confidence and reproducibility for debugging.

- [ ] Implement periodic snapshot recording.
- [ ] Add replay load/scrub MVP (state jump by snapshot index).
- [ ] Verify save version compatibility path and clear failure behavior.
- [ ] Add replay parity test against deterministic suite.

---

## 5) Workstream E — Player-Facing Polish

Goal: users understand the simulation quickly.

- [ ] Add basic onboarding/tooltips for HUD and chart panels.
- [ ] Add quick guide doc for controls + interpreting analytics.
- [ ] Add one guided “what to watch first” flow for first 5 minutes.

---

## 6) Suggested Order (Execution)

1. [ ] Workstream A (deterministic platform) MVP
2. [ ] Workstream B (CI + tooling)
3. [ ] Workstream C (spatial hash incremental updates)
4. [ ] Workstream D (replay MVP)
5. [ ] Workstream E (onboarding/documentation)

---

## 7) Definition of Done for “Polished 2.0 Candidate”

- [ ] Deterministic scenario suite passes on CI.
- [ ] Long-run soak passes release threshold.
- [ ] No clippy warnings in CI.
- [ ] Performance milestone achieved and documented.
- [ ] Replay/debug path available for investigating emergent runs.
- [ ] New users can understand core simulation flow within ~5 minutes.
