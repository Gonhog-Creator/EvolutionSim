# EvolutionSim Roadmap

Audited 2026-09-04 against commit `c9b2f7d` ("WIP plants") plus uncommitted working-tree changes.
This file is the single source of truth for what is done, what is broken, and what to do next.
It is written so that autonomous coding agents can pick up any task in Part C without further context.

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

### A.4 Uncommitted WIP in the working tree (must be resolved first)

`git status` shows modified: `bin/render_plants.rs`, `components.rs`, `neat.rs`, `plant_growth.rs`, `plants.rs`, `save.rs`, `sim.rs`, `world_mesh.rs`; untracked: `assets/creatures/`, `assets/effects/`, `assets/plants/`, `assets/tiles/*_v*.png`.

What the WIP does:

- Adds `CreatureTextures` resource and applies textured tinted sprites to creature body/segments/tail/fins and microbes (`sim.rs`).
- Adds per-`TileKind` texture variant lists and random variant selection per region; makes water 65% alpha; adds `CausticsOverlay` (`world_mesh.rs`).
- Adds `PlantTextures` (stem, base, leaf, kelp_leaf, glowfern_frond, tubeworm_tentacle, stalactite_tip) and leaf-cluster sprites (`plants.rs`, `components.rs`).
- Save/load adjustments for stems; SCA parameter tweaks.

**The working tree does not compile.** `cargo test --lib --tests` fails:

```
error[E0599]: no method named `after` found for fn item ... {microbe_system}
  --> src/sim.rs:192:36
```

Root cause: `microbe_system` now has 17 system parameters (the WIP added `asset_server: Res<AssetServer>`); Bevy's `SystemParam` tuple limit is 16, so the function no longer implements `IntoSystem`. Fix in task **P0-1**.

### A.5 Known bugs and defects (verified or strongly suspected)

| ID | Severity | Where | Description |
|---|---|---|---|
| B-01 | Blocker | `sim.rs:1321` | `microbe_system` exceeds 16 params; build broken (see A.4). |
| B-02 | High | `world_mesh.rs` `build_region_mesh` | UVs are tile-coordinate based and exceed 0..1 (`uv_per_tile = 0.5`), but no `ImageSamplerDescriptor` with `ImageAddressMode::Repeat` is configured anywhere (grep for `address_mode`/`ImagePlugin` returns nothing). Bevy's default sampler clamps, so textures smear past the first two tiles. Verify visually; fix by loading tile textures with a repeat sampler (`asset_server.load_with_settings`) or `ImagePlugin::default()` override. |
| B-03 | High | `bin/render_plants.rs`, `plants.rs` | `test_output/plants.png` shows only the four base blocks and drifting spore dots; no stems or leaves are visible. Likely cause: `spawn_stem_segment_entity` inserts `StemGrowth { progress: 0.0 }` and the preview app does not run `sway_stems`, so `transform.scale.x` stays at 0.01. The preview must either run the plants systems or spawn segments fully grown. |
| B-04 | High | assets | All PNGs under `assets/creatures`, `assets/plants`, `assets/effects`, `assets/tiles/*_v*` are procedural PIL placeholders (white blobs, blurred grey noise with visible seam blocks). They are also untracked in git. |
| B-05 | Medium | `camera.rs` | No camera bounds or zoom limits; user can pan into the void (noted in `progress.txt`). |
| B-06 | Medium | `config.rs`, `settings.ron` | `initial_creatures` is dead config; creatures only arrive via abiogenesis. Either wire it or remove it. |
| B-07 | Medium | `plants.rs:3005` | `MAX_PLANT_TOTAL_LENGTH = 360.0` is documented as a temporary visual cap. |
| B-08 | Medium | `plant_growth.rs` | SCA is O(points x nodes) per step with no spatial index (docstring claims an octree that does not exist); only used in test chambers, so latent. |
| B-09 | Medium | `ui.rs` / `world_gen.rs` | Two UI stacks. Bevy UI menus are unstyled placeholder boxes; seed entry is a hand-rolled text field; pause overlay is an opaque brown full-screen panel; debug panel uses raw text lines. |
| B-10 | Low | `assets/shaders/` | Empty directory, nothing references it. |
| B-11 | Low | `assets/foods/nutrient_food.svg` | Unused asset. |
| B-12 | Low | repo root | Unrelated files tracked or lying around: `Competator Product Analysis*.xlsx/.csv`, `NIJ 0101.07 Certification Guide*.docx`, `.DS_Store`, `__pycache__/`, `assets/pngegg.png`. |
| B-13 | Low | `creature_memory_plan.md` | Plan is fully implemented; file is stale. |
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

1. **One task per PR/commit**, referenced by its ID from Part C. Small diffs; do not refactor adjacent code.
2. **Verify before you finish.** Every task lists a `verify:` command. Run it. If it needs a GUI window (screenshot bins) and you cannot open one, say so explicitly in the summary.
3. **Determinism gate.** If a change alters simulation outcomes, run `REGENERATE_GOLDEN=1 cargo test golden_snapshot_regression -- --nocapture`, inspect the diff of `golden_snapshots/*.ron`, and commit the new snapshots together with a one-line justification in the commit message. Rendering/UI changes must never require re-blessing; if they do, something leaked into sim state.
4. **Bevy constraints.** Max 16 `SystemParam`s per system; group related params into a `#[derive(SystemParam)]` struct when you exceed it. Keep `#![allow(clippy::too_many_arguments)]` scoped, do not add new blanket allows.
5. **CI must stay green:** `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features --lib --tests`.
6. **Assets are code.** Every generated asset must be reproducible from `sprite_prompts.yaml` (or its successor) plus a seed. Commit both the spec and the PNG. Never hand-edit PNGs.
7. **Visual work follows the loop in P1.** Generate -> render contact sheet -> look at the PNG -> score against the rubric -> adjust -> repeat (max 5 iterations per asset per session) -> when accepted, commit the baseline image.
8. **Do not create new markdown files** for notes. Update this roadmap (tick boxes, add bugs to A.5) and `progress.txt` (fix log) only.
9. **Sim and render separation.** Systems that touch `Position`, `Energy`, `WorldGrid`, `SimRng` etc. live in `FixedUpdate` behind `sim_active`. Rendering, animation phase, UI, camera live in `Update`. `Time::elapsed_secs()` may be used for visual animation only.
10. **Comments and docs:** do not add or remove comments unrelated to your change.

---

## Part C — Roadmap

Priority order: P0 -> P1 -> P2 -> P3 -> P4 -> P5. P6/P7 are gameplay depth and can interleave once P0-P2 are done. Each task has: files, description, acceptance criteria, verify command.

### P0 — Stabilize the working tree (blocker, do first)

- [x] **P0-1 Fix the build.** `src/sim.rs`. Create `#[derive(SystemParam)] struct MicrobeSpawnCtx<'w, 's> { ... }` holding `settings`, `sim_speed`, `light_grid`, `spatial`, `asset_server` (or replace `asset_server` with the already-loaded `CreatureTextures`/a new `MicrobeTextures` resource, which is the better fix since loading assets inside a `FixedUpdate` system each spawn is wasteful). Acceptance: `cargo build` passes; no other behavior change. verify: `cargo test --lib --tests`.
- [ ] **P0-2 Commit the WIP.** After P0-1, run fmt + clippy, then `git add` the untracked asset folders and commit as "Texture-variant terrain, tinted creature/plant sprites (WIP assets)". Acceptance: `git status` clean; CI green.
- [ ] **P0-3 Verify/fix tile texture sampling (B-02).** `src/world_mesh.rs`. Load tile textures with `asset_server.load_with_settings(path, |s: &mut ImageLoaderSettings| s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: Repeat, address_mode_v: Repeat, ..linear() }))`. Acceptance: a 10-tile-wide stone region shows repeating texture, not smeared edge pixels. verify: `cargo run --bin render_world` (after P1-2) or manual run + screenshot.
- [ ] **P0-4 Fix plant preview harness (B-03).** `src/bin/render_plants.rs`, `src/plants.rs`. Make `spawn_plant_preview` spawn segments with `StemGrowth { progress: 1.0 }` (or omit `StemGrowth`) and full scale, and make the preview run `sway_stems` for one frame or set transforms directly. Acceptance: `test_output/plants.png` shows all 4 species with visible stems and leaf clusters. verify: `cargo run --bin render_plants` then view the PNG.
- [ ] **P0-5 Repo hygiene (B-10..B-13).** Delete `assets/shaders/` (empty), `assets/foods/nutrient_food.svg`, `assets/pngegg.png`, `creature_memory_plan.md` (implemented). Move `Competator*`, `NIJ*` out of the repo or add to `.gitignore` along with `.DS_Store`, `__pycache__/`, `test_output/`. Acceptance: `git ls-files | grep -Ei 'xlsx|docx|csv|DS_Store'` empty.
- [ ] **P0-6 Decide `initial_creatures` (B-06).** Either remove the field from `SimulationSettings` and `settings.ron`, or spawn that many creatures on world start (would change golden snapshots; if chosen, re-bless). Recommendation: remove.
- [ ] **P0-7 Camera bounds and zoom clamps (B-05).** `src/camera.rs`. Clamp translation to world rect plus half a viewport; clamp ortho scale to [0.15, 4.0]. Acceptance: cannot scroll past world edge by more than one viewport. Unit test on the pure clamp function.

### P1 — Visual test harness (the review loop that everything else depends on)

Goal: an agent with no display can still generate assets, render them in-engine, and inspect the result as a PNG; a human or agent can compare against a baseline and a written rubric.

- [ ] **P1-1 Shared preview app builder.** New `src/preview.rs` (pub in `lib.rs`): `pub fn preview_app(title, w, h, clear) -> App` that adds `DefaultPlugins` with a window, loads all texture resources (`FoodTextures`, `PlantTextures`, `CreatureTextures`, tile handles), sets up `Camera2d`, and registers a `capture_after(frames, path)` system that screenshots and exits (extract from `render_plants.rs`). Acceptance: `render_plants` reduced to spawning logic only.
- [ ] **P1-2 Contact-sheet binaries.** New bins, each writes to `test_output/<name>.png`:
  - `render_tiles`: every `TileKind` as a 6x6 block, all variants side by side, plus every solid/fluid boundary pair to check edge overlays.
  - `render_creatures`: a grid of 24 creatures from fixed genome seeds covering size, segment count, tail/fin sizes, three diets, juvenile vs adult, plus a zoomed-in single creature at 8x.
  - `render_plants`: already exists; extend to 3 genomes per species at seedling/half/mature.
  - `render_food`: plant buds at 4 saturation levels, meat at 4 decay stages, clusters, spores, microbes both types.
  - `render_world`: generate seed 42 world, screenshot at 3 zoom levels centered on three biomes (Shallows, Kelp Forest, Vent).
  Acceptance: all bins run headless-ish (window may flash) and exit 0. verify: `for b in render_tiles render_creatures render_plants render_food render_world; do cargo run --release --bin $b || exit 1; done`.
- [ ] **P1-3 Baseline + diff script.** `scripts/visual_check.py` (Pillow + numpy): for each `test_output/*.png`, compare to `visual_baselines/*.png` using per-channel mean abs diff and SSIM-like block score; write `test_output/diff_<name>.png` (heatmap) and print a table; `--bless` copies current to baseline. Exit non-zero above a threshold from `visual_baselines/thresholds.yaml`. Acceptance: script runs against P1-2 output.
- [ ] **P1-4 Rubric file.** `visual_baselines/RUBRIC.md` (the one allowed new doc): for each sheet, a 5-point checklist agents must answer when looking at the PNG (readability at 100% zoom, silhouette distinctness, outline/shading consistent with style, no seams/tiling artifacts, palette within `palette.yaml`). Agents paste the filled rubric in the PR description.
- [ ] **P1-5 CI hook.** Add an optional `visual` job in `ci.yml` behind `workflow_dispatch` that runs the bins under `xvfb-run` on Ubuntu and uploads `test_output/` as an artifact. Acceptance: job runs and uploads.
- [ ] **P1-6 Perceptual thumbnails for agents.** `scripts/visual_check.py --sheet` composes all sheets into one 2048px-wide overview PNG so a single image read covers everything.

### P2 — Art pipeline (hybrid) and style guide

Goal: replace every placeholder PNG with production assets, reproducibly.

- [ ] **P2-1 Style guide as data.** `assets/style/palette.yaml` (named colors per biome, UI, food, danger), `assets/style/style.yaml` (light direction top-left 30 deg, outline 1px at 64px sprite, texel density: 1 tile = 20 world units = 64 texels at zoom 1.0; tile textures 512px covering 8x8 tiles at `uv_per_tile = 0.125`, not 0.5). Referenced by both generators and the RUBRIC. Acceptance: files exist and `generate_sprites.py --validate` checks output palettes against them.
- [ ] **P2-2 Refactor `generate_sprites.py`.** Split into `tools/sprites/` package: `backends/`, `procedural/`, `post/`, `cli.py`. Spec format: each entry gets `kind: silhouette|part|tile|effect|icon`, `post: [trim, center, outline, shade, palette_lock, seamless]`, `seed`, `size`. Keep CLI flags. Acceptance: `python -m tools.sprites --list` and `--all --backend procedural` regenerate today's assets byte-identically (snapshot test in `tools/sprites/tests/`).
- [ ] **P2-3 Real seamless post-process (B-14).** Implement `post/seamless.py`: offset by half, inpaint the cross seam with a blended gradient patch (or Poisson blend), verify seamlessness by tiling 2x2 and measuring edge discontinuity. Acceptance: a tiled 3x3 of any tile texture has no visible seam in `render_tiles`.
- [ ] **P2-4 Tile textures via AI backend.** For each of the 13 textured `TileKind`s produce 3 variants at 1024px, downscale to 512, seamless, palette-lock, plus a matching 64px "edge" strip and a corner piece for `spawn_edge_overlays`. Prompts must include: "side-view cross-section", "painterly", "no text", "flat lighting", "no vignette". Provide procedural fallback so the pipeline never blocks on an API key (`OPENAI_API_KEY` / `STABILITY_API_KEY` env only, never committed). Acceptance: rubric pass on `render_tiles` sheet; baseline blessed.
- [ ] **P2-5 Background layers.** AI-generated 2048x1024 parallax backdrops per depth band (surface glow, mid-water murk, abyss) with alpha gradient; procedural particle sprites (bubble, plankton mote, sediment fleck) as 32px silhouettes. Acceptance: files under `assets/backgrounds/` and `assets/particles/`.
- [ ] **P2-6 Procedural creature part kit.** `procedural/creature_parts.py` renders greyscale, top-lit, pre-shaded parts with 1px dark outline, tintable (multiply): body ellipsoids x4 aspect ratios, segments x3, tails x4 (paddle, forked, whip, fan), fins x3, eye (separate iris/sclera layers), mouth x3 (grazer slit, omnivore, carnivore jaw), gland/bioluminescent spot. Output `assets/creatures/parts/*.png` + `parts.ron` atlas metadata (pivot, attach points). Acceptance: `render_creatures` shows shaded, outlined creatures; rubric pass.
- [ ] **P2-7 Procedural plant part kit.** Leaves/fronds/tentacles/stalactite tips as pre-shaded greyscale with vein detail; stem texture strips (tileable along one axis) per style; base block textures that match the tile they sit on. Acceptance: `render_plants` rubric pass.
- [ ] **P2-8 Food and microbe sprites.** Bud with highlight and rim, meat chunk with 4 decay frames, spore with soft glow, microbe with membrane detail x2 types. Acceptance: `render_food` rubric pass.
- [ ] **P2-9 UI icon set.** 24px and 16px greyscale icons: pause, play, speed x1/x3/x10, save, load, settings, analytics, inspect, tile painter, layers (light/temp/nutrients/plant zones), warning, species, food types, brain levels 1-5. Procedural (vector-ish via PIL) so they stay consistent. Acceptance: `assets/ui/icons/` with atlas `.ron`; used by P4.
- [ ] **P2-10 Delete placeholders.** Remove old `assets/tiles/<kind>.png` singletons once variants cover them; update `world_mesh.rs` lists.

### P3 — Rendering upgrade (Factorio-style side view)

Goal: the world reads as a lit, layered underwater cross-section; creatures and plants have volume; nothing looks like a debug primitive. All work is `Update`-only and must not touch golden snapshots.

- [ ] **P3-1 Texture-space fix and texel density.** Apply P2-1 density: `uv_per_tile = 0.125` for 512px textures; repeat sampler (P0-3). Acceptance: no visible tiling period smaller than 8 tiles.
- [ ] **P3-2 Terrain depth shading.** Bake a per-tile "occlusion" value from neighbors (solid tiles bordering water get a darker rim on the water side; solids deeper inside a mass get slightly darker) into a second vertex color attribute; custom `Material2d` (WGSL in `assets/shaders/terrain.wgsl`) multiplies texture by vertex color and a vertical depth gradient. Acceptance: `render_world` shows soft AO at every solid/water boundary.
- [ ] **P3-3 Light rendering from `LightGrid`.** Upload the light grid (sum of bands, plus dominant hue) as a 120x120 `Image` each second; the terrain and water materials sample it for brightness/tint. Shafts near the surface via caustics overlay scrolling; abyssal tiles go near-black except glowstone/biolum plants. Acceptance: shallows are bright cyan, abyss dark blue, vents orange-lit, consistent with debug light overlay.
- [ ] **P3-4 Water column and parallax.** Layered backgrounds from P2-5 with parallax factors 0.2/0.5/0.8; per-depth-band tint; slow particle drift (bubbles rise, sediment falls) with 200-500 pooled particles; caustics only within N tiles of the surface. Acceptance: still frames at three depths look distinct.
- [ ] **P3-5 Creature composer.** Replace `spawn_body_plan_segments` with a composer that reads `CreatureBodyPlan` + phenotype and assembles parts from the P2-6 kit: body aspect from `size`/`buoyancy`, tail type from `tail_size`, fin count/size, eyes from vision genes, mouth from diet, glands from `gland_size`; tint layers (base, secondary, pattern) from genome color bytes; 1px outline layer; subtle tail/fin oscillation driven by `Velocity` magnitude in `Update`. Juveniles scale parts, not just the root. Acceptance: `render_creatures` shows 24 visibly different creatures; herbivore vs carnivore identifiable at 100% zoom.
- [ ] **P3-6 Plant rendering v2.** Keep skeleton data; render stems as textured ribbon meshes (UV along length, stem strip texture from P2-7, vertex AO darker at base), leaves as shaded sprites with per-leaf sway phase, bioluminescent plants with additive glow sprite. Remove `MAX_PLANT_TOTAL_LENGTH` once visual density is under control via genome. Acceptance: `render_plants` rubric pass; frame time for 600 plants within 2 ms in profiler.
- [ ] **P3-7 Food, spores, microbes.** Use P2-8 sprites; meat decay frames driven by `FoodBud.remaining` ratio; spores get additive glow. Acceptance: `render_food` rubric pass.
- [ ] **P3-8 Selection and hover feedback.** Outline shader or ring sprite for selected creature/food/plant; hover highlight; species-colored small marker when zoomed out below 0.4 scale (LOD: hide parts, show marker). Acceptance: selection visible at all zooms.
- [ ] **P3-9 Camera polish.** Smooth zoom to cursor, edge-pan with WASD/arrow keys, follow-selected toggle (F), zoom-dependent LOD switch points, min/max from P0-7. Acceptance: manual checklist in PR.
- [ ] **P3-10 Render batching.** Profile with `render_world` at 5k creatures (spawn via test scenario). If sprite batching is insufficient, move creature parts into a single instanced `Mesh2d` per part type using a custom pipeline. Target: render < 4 ms at 5k creatures on M-series Mac. Track in `benches/` as a headless measurement of composer cost.

### P4 — UI rewrite in egui

Goal: one framework, one theme, a Factorio/ONI-density layout: top bar, left/right docked panels, bottom toolbar, modal dialogs, tooltips everywhere. Remove all Bevy UI.

- [ ] **P4-1 Theme and design system.** `src/ui/theme.rs`: `egui::Style` with `palette.yaml` colors, two fonts (embed a UI font and a mono font under `assets/fonts/`, license file alongside), spacing scale (4/8/12/16), panel frame with 1px bevel and subtle texture (egui `Frame` fill + stroke), widget states. Helper constructors: `section_header`, `stat_row`, `icon_button(icon_id, tooltip)`, `progress_bar_labeled`. Acceptance: a `ui_gallery` bin renders every widget kind for the contact sheet (`render_ui`).
- [ ] **P4-2 Layout shell.** `src/ui/mod.rs` replaces `ui.rs`: `TopPanel` (time of day, sim clock, speed controls with icons, UPS/FPS, population, species count, quick toggles), `LeftPanel` (docked, collapsible: Inspector), `RightPanel` (Analytics / Layers / Tools tabs), `BottomBar` (tool palette: select, inspect, tile painter, layer overlays, camera follow), `CentralPanel` transparent to the world. Panels remember collapsed state in a `UiLayout` resource persisted in `assets/config/ui.ron`. Acceptance: HUD text and Bevy UI HUD removed; layout survives resize 800x600 to 3840x2160.
- [ ] **P4-3 Main menu, world gen, load/save screens.** Port `setup_menu`, `world_gen.rs` screen and `LoadSave` to egui with the theme: menu with background from P2-5, world gen with seed text field, randomize, live preview image (reuse `create_preview_image`), editable world size presets (Small 80x80, Medium 120x120, Large 160x160), biome mix sliders (future hooks, disabled), Generate/Cancel. Load screen: list saves with thumbnail, date, sim time, population; delete with confirm. Acceptance: all Bevy UI code in `world_gen.rs` removed; `AppState` unchanged.
- [ ] **P4-4 Pause menu and save dialog.** Semi-transparent dimmed backdrop, centered modal: Resume, Save (name field with validation, overwrite confirm), Save & Quit, Settings, Main Menu (confirm if unsaved changes since last save; track `dirty` in `SavePlugin`). Acceptance: Esc flow identical to today; Bevy save dialog removed.
- [ ] **P4-5 Settings screen.** Tabs: Graphics (resolution list, vsync, fullscreen, UI scale), Simulation (target UPS, autosave interval/slots, pop cap for new worlds), Controls (read-only keymap table for now), Accessibility (font scale, colorblind palette variant). Writes `settings.ron`; graphics changes apply live. Acceptance: round-trip test for settings serialization.
- [ ] **P4-6 Inspector v2.** Port `creature_inspect.rs` into `LeftPanel`: header (species swatch, name/id, age, brain level badge), vitals bars (energy, health, maturity), diet and dietary lock gauge, body plan mini-preview (reuse composer at fixed scale into an egui texture), sensors heatmap (34 inputs), outputs bars (5), brain graph (move from `charts.rs`), memory list, genome hex strip with hover tooltips per byte, lineage (parents, species, generation), "Follow" and "Pin" buttons. Food/plant inspector tabs for `FoodBud`, `RootedPlant` (genome, energy sources, buds, spores). Acceptance: every field shown today is still shown; screenshot in `render_ui`.
- [ ] **P4-7 Analytics dock.** Move charts window into the `RightPanel` Analytics tab with the same six sub-tabs; add time-range presets (1m/10m/1h/all), export CSV/PNG buttons, legend toggles persisted. Acceptance: `charts.rs` no longer opens a floating window; G toggles the panel.
- [ ] **P4-8 Layers and tools tab.** Port debug panel: overlay toggles (plant zones, nutrients, temperature, light + band selector, O2, pressure, biome), tile painter (kind grid with tile thumbnails, brush sizes, undo last stroke), profiler table (sortable), event log viewer with filter. Debug-only items behind a "Developer" toggle in Settings. Acceptance: `DebugMenuOpen`, `DebugTileCreator` moved into egui state; Bevy UI removed.
- [ ] **P4-9 Tooltips, hotkeys, notifications.** Every icon button has a tooltip with hotkey; `Keymap` resource single source for bindings; toast notifications (autosave done, species extinct, new species emerged, population cap hit) bottom-right with fade; in-world hover card for creatures/food under the cursor. Acceptance: no unlabeled icon.
- [ ] **P4-10 Onboarding.** First-run overlay (dismissable, "don't show again" in settings): 5 cards explaining camera, speed, inspect, analytics, layers. Help (F1) opens a keymap/legend modal. Acceptance: visible on fresh `ui.ron`.
- [ ] **P4-11 Delete `ui.rs` Bevy UI and `bevy_ui`-only code paths.** Keep `keyboard_controls` logic in `src/ui/hotkeys.rs`. Acceptance: `grep -rn "Node {" src` returns nothing outside egui integration.

### P5 — Quality: bug hunt, robustness, release gates

- [ ] **P5-1 Save format versioning.** `SaveData.version: u32`, migration table, refuse-with-message on unknown future versions, test that loads a committed fixture save from the current version. Acceptance: fixture under `tests/fixtures/`.
- [ ] **P5-2 Property tests.** proptest for `Genome::mutate`/`crossover` invariants, `PlantGenome::decode` ranges, `NeatGenome` acyclicity after N mutations, `SpatialHash` insert/move/remove consistency, `WorldGrid` diffusion conservation (mass stays within epsilon). Acceptance: each in the relevant module's `tests`.
- [ ] **P5-3 Long soak in CI weekly.** Schedule `long-soak` job with `DETERMINISTIC_SOAK_MINUTES=120` on `schedule: cron` weekly; fail on NaN/inf, entity leaks (count of each archetype must be bounded), memory growth (RSS sampled via `/proc/self/statm` in test). Acceptance: workflow file updated, first run green.
- [ ] **P5-4 Entity leak audit.** Add `assert_no_orphans` helper in the test app: every `StemSegment` has a live plant, every `FoodBud.plant` resolves or is meat, every child sprite has a parent. Run at end of every deterministic scenario. Fix whatever it finds; log in `progress.txt`.
- [ ] **P5-5 Load/UI state edge cases.** Manual + automated: load while paused, save during 10x speed, quit during autosave, resize to tiny window, alt-tab during world gen, load a corrupted `.ron` (must show error toast, not panic). Add `std::panic::set_hook` that writes `logs/crash.txt` with backtrace and shows a dialog on next launch.
- [ ] **P5-6 Performance budget enforcement.** `benches/` gains `sim_step_500`, `sim_step_2000` (headless test app, N creatures, 600 steps). Record baseline numbers in this file (Appendix C) and fail CI on >20% regression using criterion's `--baseline`.
- [ ] **P5-7 Reach 5k creatures at 60 UPS.** Profile with `PerformanceMetrics`; expected hot spots: `sensor_system` neighbor loops, `reproduction_system` allocations, per-frame `Vec` collections in `continuous_budding` (`buds` list is O(buds) per plant), `sway_stems` per-plant vectors. Use `rayon` for sensor/neural passes (already a dependency; today only `world.rs` diffusion uses it), pooled scratch buffers. Acceptance: `sim_step_5000` under 16 ms on the owner's machine; recorded in Appendix C.
- [ ] **P5-8 Release checklist doc section.** Append to Appendix B: version bump, golden re-bless review, visual baselines review, soak pass, fresh-install run on macOS + Windows + Linux, settings reset test.

### P6 — Gameplay depth (existing Tier-3 items, unchanged priorities)

- [ ] Diverse activation functions (Sine, Gaussian, Differential, Multiply, Integrator, Inhibitory) with per-node activation gene in NEAT.
- [ ] Recurrent NEAT (Brain level 5): recurrent connections, stability caps, visualizer support.
- [ ] Lifetime learning (Hebbian plasticity) with reset at birth.
- [ ] Flocking/Boids + kin recognition.
- [ ] Scavenging vs hunting strategies.
- [ ] Trophic levels and food-web visualization (Analytics tab).
- [ ] Trait distribution histograms (Analytics tab).
- [ ] Era system (Genesis, Expansion, Decline) with narrative banner and analytics markers.
- [ ] Environmental intervention tools: nutrient bloom, heat vent, cold snap, meteor (god-hand), exposed in Tools tab.
- [ ] Map editor: promote tile painter to a first-class mode with biome painting, vent/heat placement, save/load custom maps as `.map.ron`.
- [ ] Creature editor / engineering mode.
- [ ] Horizontal currents / advection (also drives spore drift and particles).
- [ ] Salinity + osmoregulation.
- [ ] Chemical building blocks per tile (sulfide, methane, iron) feeding chemosynthesis.
- [ ] Sound/atmosphere: ambient loops per biome, UI clicks, event stingers (bevy_audio already linked).
- [ ] Replay/snapshot viewer using deterministic RNG + input log.

### P7 — Advanced / research (unchanged)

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

## Appendix C — Performance baselines

To be filled by P5-6 / P5-7. Format: date, machine, scenario, ms/step, UPS achieved.

| Date | Machine | Scenario | ms/step | Notes |
|---|---|---|---|---|
| | | | | |

## Appendix D — Shipped history (from previous roadmap)

1.0 Foundation: fixed 60-UPS timestep; ECS creature components; tile grid with temperature/O2/nutrients/pressure/depth/light/biome; 10 biomes with Voronoi generation; 128-byte creature and 32-byte (now 40-byte) plant genome; reproduction with population cap; foraging with dietary lock; death and corpse/meat loop; RON save/load, autosave, CSV; analytics, genealogy, charts, inspector, debug HUD; camera, input, egui panels, textured terrain.

2.0 Tier-1: buoyancy in movement; pressure tolerance in metabolism; neuro-mutation in reproduction; neural metabolic cost; Beer-Lambert light attenuation; CI gates; criterion/proptest; `lib.rs` facade; foldhash spatial hash with incremental updates.

2.0 Tier-2: creature memory system; NEAT topology evolution; juvenile development; plant evolution phases 0-9 (evolvable genome, plant-driven buds, spore lifecycle, environmental filtering, multi-energy sources, SCA in test chambers, procedural stem rendering, sway).

I/O rework: mouth/jaw/gland sizes; 34 inputs / 5 outputs; differential drive; body-relative sensors with camouflage; organ-scaled eat/attack/emit; corpse decay tuning; save/inspector/charts updated; deterministic sensor/motor tests.

NEAT Tier 2: graduation from fixed brains; minimal NEAT init; compatibility-gated crossover; speciation resource; historical-markings crossover; structural mutation rates; NEAT metabolic cost; NEAT only via evolution; topology analytics; tests.

Deterministic test platform: seeded test app; snapshots; nutrient-rich/poor, reproduction-window, same-seed, save/load round-trip, soak scenarios; golden regression harness with 7 committed snapshots; CI gate; env-gated long soak.

Fixes log continues in `progress.txt`.
