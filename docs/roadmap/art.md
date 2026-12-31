# A documentary camera for an evolving ocean

[Roadmap](../../roadmap.md#resume-desktop-development) · [Performance](performance.md) · [Player experience](play.md) · [Existing visual rubric](../../visual_baselines/RUBRIC.md)

**Brief to Opus 5.6.** Keep the fast, side-on world. Give each creature a recognizable outline and a readable action at the scale where it matters. Let the light, joints, water and damage describe what happened. Start with one animal approaching a patch of food, accelerate time, then pan back to its whole habitat. The player should recognize the same animal through the entire shot.

## Build on the rig in the game

The ocean can support a deep, dimensional image using procedurally constructed surfaces. The animal's genome and pose are already better inputs for a changing population than a library of finished fish. **No Blender step is needed to do this work.** A mesh made by hand could be useful later for reference lighting, a static prop or a separate specimen exhibit. It should never define the list of animals evolution can produce. A true 3D ocean would require new contact, light, fluid, cost and camera models. Evaluate that as a separate project.

| Existing path | Keep | First inspection |
|---|---|---|
| [Jointed](../../src/jointed.rs) | The solved points, variable link widths, paired limbs, conservative bounds, shared material and visibility check. | `bend_skins` replaces an entire mesh when a visible animal's phase changes. Check whether appearance can change at the same phase. Try a bite, death, reload, growth and returning from offscreen. File a failing case before changing invalidation. |
| [Skin](../../src/skin.rs) and [pelt](../../src/pelt.rs) | The shared spine and distinct soft-body surface. Rows already vary with link count. The shader receives surface IDs, pattern, normals and pigment. | Count allocations and rebuilt positions, indices, colors and UVs. Instrument branches for soft bodies, fin pairs, paired limbs, damage and extremely folded poses. Never assume one topology per link count. |
| [Entity light](../../src/lighting.rs), [creature shader](../../assets/shaders/creature.wgsl) | Light from the same water that lights plants and rock. Rounded normals, patterned material, dark, warm and reflective pigment channels. | A bright reflection must travel coherently during a turn. Compare the same animal just inside and outside a kelp shadow. Keep the faintest background legible without a glowing outline on every animal. |
| [Cells](../../src/cell_skin.rs), [world](../../src/world_mesh.rs) | Cell batching, manual visibility and zoom handling already exist. Bloom tint uses the living producer pools. | A distant group reads as a group. Its members resolve at close range. No change in cell count or selected identity on zoom. Check that the water tool agrees in both views. |
| [Watch](../../src/ui/tank.rs) and [brain](../../src/ui/brain.rs) | A clean camera and a way to inspect one animal. | Distinguish preparing to attack, reaching a target, removing tissue, and gaining reserve. A high output is an intention. Cut to a meal only on actual transfer. |

### What makes a creature feel alive

1. **Silhouette first.** At one-color scale two close relatives should share proportions. A flexible ribbon, short limbless drifter and stiff paddler should separate by width, curvature and motion. Use body coordinates anchored to the actual mouth and tail. Draw inherited appendages only where a link supports them. Keep genuinely similar animals similar. Use a temporary external focus mark for individual identity.
2. **Anatomy must survive deformation.** Sweep the inherited half-width along the solved centerline. Use centered tangents with a previous valid normal at folded or coincident points. Clamp any smoothing to a tested envelope around the physical surfaces. Preserve fin insertion, occlusion order and the actual mouth location at bends. Test an asymmetric bite turning on the damaged side. Do not hide a collision error with a painted offset.
3. **Motion tells the story.** Interpolate two completed display poses in model time. Track angles through wraparound. Snap across a birth, split, teleport, reload or topological change. A ciliary fringe follows actual drive if present. A fish drifting with the current has little relative wake even if it crosses the screen fast. Show pump or bite motion only with measured effort. Passive membranes can flex a bounded amount from local flow. Freeze them on pause.
4. **Read the habitat.** Keep far rock low in contrast, vary background texture in world space, and reserve fine edge light for the living plane. A moving shadow should cross kelp, skin and suspended matter at the same place. Let the player's eyes adapt slowly when descending. Provide an immediate, reversible exposure lock for comparing patches. Leave the measurement legend independent of exposure.
5. **Death has continuity.** Preserve the individual's proportions, pattern and orientation through death. Let missing tissue expose the gap where mass was removed. Give decay and impacts different visual timing. A puff of drawn particles must never imply the creation of counted cells or a nutrient pulse. If the floor swallows a limb, send the exact pose to the contact workstream.
6. **Restraint makes the scene legible.** Keep the brightest small element on the chosen action, the horizon stable, the next food patch in view. Reduce particle density before sacrificing contour readability. No automatic motion in panels, camera shake or flash. Offer reduced camera motion and a still mode. Event sounds can be quiet cues tied to a verified event, with captions and a separate volume control.

### Three scales, one physical world

Proposed starting bands use projected longest body extent in physical screen pixels. Measure at 720p, 1080p and 4K. Use a conservative bound including appendages, then add roughly 20% hysteresis so repeated zooms do not churn. Tune thresholds with the actual camera.

| Size | Draw | Check |
|---|---|---|
| Under 8 px | A stable tapered mark carrying aspect, orientation and average pigment. Very small cells can share a density sample. | No flashing as the animal turns. Picking still queries physical bodies. An explicit selection indicator identifies specimens too small to resolve. |
| 8–48 px | Low-row spine with the mouth end, broad fins and important negative space. Suppress subpixel pattern and glints. | Movement, large limbs and visible damage still agree. Keep the narrower of adjacent strokes legible at the join between bands. |
| Over 48 px or close inspection | Detailed pelt, controlled silhouette smoothing, membrane transparency, one or two light responses and visible wounds. | Magnify the same pose in the inspector. Compare solved mouth and nearest food with drawn contact at 1× and in slow motion. |

Switch the representation **only in presentation**. Preserve full sensing, thermodynamics, digestion, joints, reproduction and death everywhere, including a minimized window. Picking, ancestry and analytics use stable simulation identities. A specimen card may magnify the animal without enlarging it in the world.

### ART-1 · One measured rendering improvement per patch

- Start with capture and counters only. Compare visible animals, changed skins, meshes created, bytes allocated, bytes uploaded, vertices submitted, draw calls, transparent overdraw and CPU/GPU milliseconds. Include 99th percentile frame time and achieved simulation speed. Measure the same scene without the profiler.
- If CPU rebuild dominates, cache immutable index patterns first. Key by the actual emitted topology including surface variants, row count, damage and detail. Reuse capacity for dynamic attributes. Check whether Bevy reuploads the entire asset anyway. A smaller CPU allocation count alone cannot establish a GPU gain.
- If submission dominates, prototype a combined dynamic mesh per visible spatial batch and shared material. Keep stable draw order across transparent overlaps. Compare against the current retained meshes when only a few move. If transfer dominates, test a shared parametric strip with per-instance joint poses on the GPU. Keep the CPU generator for reference, inspectors and fallback. Stop at the cheapest patch that clears the measured bottleneck.
- If fill rate dominates, trim empty translucent area, reduce overlapping particles and sample fine patterns only when resolved. Test a dense cell raft over kelp. Check distant habitat cost separately from the selected animal. Avoid one material or per-frame shader compilation per genome.
- Count caches over a turnover trial with many unique bodies. Set an eviction budget and release handles for dead owners. Apply the [speed and regression gates](performance.md#stop-conditions). If a faster path loses contact or causes visual popping, preserve the comparison as a failed experiment.

## Countershading has to work for the observer that hunts

The existing [animal eye](../../src/creature_ai.rs) uses phenotype RGB against a terrain color as part of detection. The player's material incorporates surface normals and additional pigment choices. A beautiful dark back and pale belly in a shader alone cannot establish evolved camouflage.

**VIS-1, after feeding and sight can affect reproduction.** First draw a diagnostic for each eye's actual target, sampled background, illumination, occlusion, contrast and final input. Confirm the mapping from the expressed pigment values to both views. Decide which side is dorsal in this planar animal. Many apparent left/right features are paired appendages. A belly must move with a body, even when it turns upside down. If the body has no defined dorsal axis, record that modeling gap.

Next test a deliberately simple observer. At a visible target sample a few actual surfaces. Estimate incident light with the water field in the relevant bands, multiply by surface reflectance and attenuate along the path to the eye. Compare against **the background along that sight line**, including open water. For a first scalar check use C = |Ltarget − Lbackground| / (Ltarget + Lbackground + ε) plus an absolute low-light threshold and angular resolution. Document assumptions about scattering, depth and spectral sensitivity. Calibrate against synthetic images before adding this work to a hot loop. A human display transform or UI highlight never enters the sensor.

Run matched equal-mean pigment animals under overhead, inverted and diffuse light, with predator approach from above, below and beside them. Compare uniform, correctly oriented and reversed gradients at fixed posture first. Then release posture and inheritance. Include predator-free and blinded-predator arms. Measure detections, bites and descendant success controlling for depth, motion and pigmentation cost. A directional advantage that disappears when light is diffuse is interesting even if no gradient evolves. Do not assign a fitness reward to the preferred pattern.

[Johnsen's review of open-water camouflage](https://opticsoflife.org/pdfs/pubs/johnsen%202013.pdf) motivates considering viewing direction, transparency and background. [A field experiment on countershading](https://pmc.ncbi.nlm.nih.gov/articles/PMC5135326/) concerns terrestrial prey models and illumination. Borrow the control design, and obtain aquatic measurements before assigning numerical coefficients.

## Capture the real scenes

Use a clean Bash environment from the project root on a graphics-capable host. Inspect [render_game](../../src/bin/render_game.rs) at the current revision before using these switches. The existing [gallery](../../scripts/gallery.py) and classic creature sheets are useful historical checks. A picture of an isolated classic sprite cannot sign off the current jointed ocean.

```bash
set -eu
mkdir -p target/review
export PREVIEW_FIRST_SEA=1 PREVIEW_JOINTED=1 PREVIEW_ENERGY=1 PREVIEW_WARMTH=1
export PREVIEW_PLANKTON=1 PREVIEW_MINERALS=1 PREVIEW_MICROBES=1 PREVIEW_COLONIES=1
export PREVIEW_ENGULF=1 PREVIEW_ROOTS=1 PREVIEW_CLING=1
export PREVIEW_CURRENTS=1 PREVIEW_TIDE=1 PREVIEW_SPEED=3
scene() { cargo run --locked --release --bin render_game -- 120 "target/review/$1.png"; }
scene ocean
PREVIEW_PANEL=watch scene watch
PREVIEW_PANEL=layers PREVIEW_LAYER=Plankton scene plankton
PREVIEW_CELLS=1 PREVIEW_ZOOM=0.06 scene cells
PREVIEW_PANEL=brain PREVIEW_ZOOM=0.2 scene brain
PREVIEW_PANEL=away scene away
PREVIEW_CROWD=500 scene crowd
```

The preview at review time hardcodes seed 42 and 1600 × 900. Its elapsed-time trigger and capture frames can move the final tick. Look for an empty selection and a missing animal before trusting any close-up. The crowd run is replenished. `PREVIEW_BLOOM` inserts invented plankton, `PREVIEW_REVEAL` lifts darkness, and `PREVIEW_FALL` adds food. Label those art fixtures. Keep them outside natural-run evidence. Add a fixed-tick, fixed-camera checkpoint capture to the gallery before requiring pixel comparisons.

**Review at least four short shots** alongside stills. First light on a mat. A swimmer feeding and drifting in the same shot. A corpse on a slope receiving a bite. A descent from sunlit kelp into vent water with the oxygen layer briefly toggled. Include a failed approach when it happens. If a natural seed lacks the scene, label an arranged fixture. Never edit several lives into one individual's story.

For each deliver the seed, revision, tick, camera, scale, animal ID, flags, a clean frame, a contact or field overlay and a 10–15 second clip at normal speed. Check one-pixel continuity at fin roots, stable seams, no temporal crawling in a paused view, soft-body folds, selected-body identity, readable action in grayscale and reduced motion. Target ≤2 px mouth landmark error in a 1080p close-up against a projected solver marker. Report separately if the actual simulation reaches beyond the landmark. Pair this with the same no-render trace and the performance table.

## Direction to borrow

- [Blue Planet II](https://www.bbcearth.com/shows/blue-planet-ii) moves between environmental scale and individual encounters. Open on a location, hold through the action, then pull back to reveal what fed it. Judge the cut by whether a viewer can describe the event with the HUD hidden.
- [Beyond Blue](https://store.steampowered.com/app/883360/Beyond_Blue/) suggests giving observation its own rhythm. On a deliberate inspection, settle the camera and keep an animal in its habitat. The player can dismiss every label without losing the framing.
- [Ecosystem](https://store.steampowered.com/app/1133120/Ecosystem/) makes the link between body, control and physical movement a reason to watch. In this game expose one stroke's effort, resulting displacement relative to the water, and any meal. Preserve the possibility that a strange body fails.

**First assignment to Opus 5.6**

> Reserve the draw files in the roadmap. Capture the existing full game with the settings above. Pick one real swimmer and one damaged carcass. In a test view draw the solver's mouth, joints and contact points over the current skin. Test pause, a bite without a phase advance, zoom, offscreen return and reload. Report which defects reproduce. Measure the 500-animal view at wide and close scales. Fix the most visible verified defect or largest measured presentation cost in a separate commit. Keep simulation state and playback identical. Send before/after clips, the fixed-tick comparison, CPU/GPU and frame measurements, any failed seeds and the next decision. Leave balance, ancestry and the physics solver alone in this patch.
