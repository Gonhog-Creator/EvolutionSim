# EvolutionSim · From a drop of water to an ocean

## The promise

Start with one illuminated drop. Leave the tank running while you sleep. When you return, find the strangest surviving family, reconstruct its history and try an experiment that could change its future.

Keep **one continuous world**. Present discoveries as chapters in the history of an ocean. Each family can take a different path. A motionless filter feeder, a drifting colony and an active hunter can all thrive at the same time.

## Current design decisions

The player is an observer with a full view of the ocean. Choose starting conditions before play. Keep geology fixed, allow chemistry and populations to change, and keep all current habitats aquatic. The old tile painter is available only with the developer environment variable `EVOLUTIONSIM_DEV_TERRAIN=1`. A future exception for intervention is introducing a preserved specimen into an experimental copy with explicit provenance.

Prefer planar biology for now. Evaluate rendered depth and a separate specimen viewer before considering volumetric movement. Compare both designs at equal population and habitat density, including sensing, joints, environmental fields and save times. Treat the chapters below as observations. Map locks, live geological edits and land animals are outside the active plan.

## What is on this branch

The desktop has Continue, New Ocean, Ocean Archive, a shared map generator and survey, direct speed controls, a panel dock and F2 Watch mode. The player can pin a family and select a descendant. The archive filters and searches existing files, with recovery and autosave categories based on filenames. Continue selects the newest file by modification time. It can be an autosave.

Saves now use temporary files in the destination directory, flush the new data and replace the old file after successful writing. The save dialog shows the normalized filename, reserves recovery names and requests confirmation for an existing target. New saves record seed and physical bounds. Old saves lack that metadata. Their original seed cannot be inferred and the loader assumes the historical default physical extent for older standard maps. Files missing terrain cannot be opened as playable worlds. Use the archive when switching map sizes. Loading and writing remain synchronous.

The [per-ocean journal](journal.md) records a bookmark comparison, significant events and a persistent field guide. The remaining ideas below are proposals. The mechanical swimmer model still runs separately.

## Three approaches to progression

| Approach | What feels good | What breaks |
|---|---|---|
| Mandatory stages | A strong introduction and clear short-term goals | One lineage can advance the whole ocean. Extinction, specialization and repeated independent origins become awkward. |
| Reveal the map by body size | A satisfying sense of growing into a larger world | Rewards size even when a smaller body is fitter. Fast growth can reveal terrain an animal has never visited. |
| Discovery chapters and habitat exploration | The player sees places through actual ecological events. Independent lineages retain their own histories. | Needs good event selection, camera transitions and an escape from slow starts. |

If optional exploration is revisited, evaluate the third. Provide **Free observation** with the entire map visible from the start and **Expedition** with an initially narrow view. Both should run identical simulation rules. Begin with free observation as the default for an overnight world.

### How Expedition works

Generate the initial basin before play. Divide it into persistent survey regions. An observed visit reveals a trail. A local birth marks a foothold. Offspring surviving to reproduce establish a resident population. Show first visit, first birth, resident status and last sighting as separate facts. A colony carried by currents can discover a distant shelf without evolving a large body. A giant trapped in a pool learns nothing about the caves.

Keep the explored map after extinction. Let players track all families or restrict the overlay to one family. Show a fogged region as unobserved. Keep its chemistry and ecology running. Never grant a family higher fitness for reaching a chapter.

Avoid generating fresh resources at camera boundaries. Start with a finite map. If the world grows later, connect neighboring basins through real passages. Measure flux through every opening and test whether a sealed area could exist independently before assigning it a lower simulation rate.

## An evening in the game

| Moment | Player experience | Evidence the game needs |
|---|---|---|
| First minute | Pick a seed, inspect a bright shelf and a dark vent, start paused and choose a drop. | Preview and playable terrain agree. |
| First movement | Compare drifting particles with a swimmer. Toggle trails and switch its motors off in a copy of the world. | Separate current, random displacement and powered movement. |
| First family | Pin a successful founder. Compare its stroke and feeding costs with a descendant. | Stable ancestry, birth records, work and intake. |
| First expansion | A family enters a cold trench. Follow the first arrival or jump to the first successful birth. | Region crossings and residency criteria. |
| Before sleep | Mark the current time, choose the family to watch, select a checkpoint interval and enter Watch mode. | An explicit bookmark and disk estimate. |
| Next morning | Review three changes since the bookmark. Inspect a survivor and branch a checkpoint to test a theory. | A bounded event journal, checkpoint index and comparison tools. |

### A morning worth coming back to

Illustrative recap, using invented numbers to show the intended presentation.

> **The western shelf went dark.** Oxygen fell from 7.2 to 1.4 mg/L during the night. Of 86 tracked grazers, 11 survived to sunrise.
>
> **Family 37 crossed the sill.** Three adults entered the cooler basin. Their offspring produced a second generation there.
>
> **Your pinned family disappeared.** The last member died 18 minutes before sunrise. A different family still carries a contribution from one of its mates.

Each entry needs **Show location**, **Inspect evidence** and, when a checkpoint exists, **Try another outcome**. Separate observed changes from hypotheses. A drop in oxygen followed by deaths is a lead to investigate. A specific cause needs a recorded mechanism or a comparison experiment.

## Interface architecture

- **Home.** Continue should eventually show the last played world, its thumbnail and the age of its latest successful checkpoint. Recovery should show the exact surviving file and timestamp.
- **Map studio.** Start with a handful of authored scenarios. Keep the seed and environmental layers visible. Introduce depth, shelf width, vent activity and water exchange one at a time. Show a difference overlay against the previous draft. Treat manual edits as reproducible operations with undo, redo and export.
- **Tank.** Preserve open water at the center. Put time and population above, tools below, the selected subject on the left and one analysis surface on the right. Click empty water for a chemistry sample. F2 should preserve camera, speed and selected family.
- **Inspector.** Default to a readable summary with diet, current action, last meal, energy balance, cause of injury and ancestry. Offer separate anatomy, senses, controller and inheritance views. Highlight what the animal could actually detect.
- **Field guide.** Add an explanation beside each measurement, including units, a real-world mechanism, the game's approximation and a way to test it. Keep the simulation usable with all explanations closed.
- **Timeline.** Combine a population graph, environmental events, family history and player interventions on one time axis. Distinguish a recorded snapshot from a reconstructed interval.
- **Settings.** Separate display and accessibility preferences from world rules. Provide text scaling, reduced motion, color-independent patterns, key rebinding and an optional frame cap for overnight runs.

## Map studio scenarios

| Scenario | Interesting decision | First experiment |
|---|---|---|
| Sunlit lagoon | Warm shallows and abundant light, with periodic nighttime oxygen stress | Reduce daylight and compare which families persist. |
| Volcanic rift | Chemical energy concentrated around vents, with thermal gradients | Trace whether newcomers arrive from the shelf or emerge locally. |
| Twin basins | Two connected habitats with different nutrient supply | Close the passage in a branch and compare divergence. |
| Beneath the ice | Narrow light windows and sparse food | Compare stationary feeding with active search. |

Build Twin basins first. Let the player configure the passage before starting a run. Both sides should remain viable before interaction. Check connectivity, usable water, resource supply and whether the selected starting conditions are possible. Warn about hostile worlds without automatically removing them.

## Save architecture

A world needs an immutable ID, a display name, a generation recipe and a ruleset version. Each checkpoint needs its own ID, parent ID, tick, checksum, thumbnail, population summary and schema version. Label autosaves, manual bookmarks, recovery files and experiments. Keep autosave rotation local to each world. The current global rotation can overwrite another world's autosaves.

Write and verify the snapshot before publishing a small manifest. Recover an interrupted index from valid snapshots. Keep the last verified snapshot until its replacement loads. A branch inherits the exact state at the fork, records the player intervention and writes to a separate history. Opening an old world should offer a migrated copy. No automatic deletion of named checkpoints.

### What to build next

1. **World identity and checkpoint isolation.** Alternate saves between two worlds, exhaust each rotation and prove both retain a recoverable history. Interrupt writes and verify the previous file survives.
2. **Continuity.** Compare the same seed at equal tick counts across live play, a restored checkpoint and a branch before intervention. Include RNG, neural state, plant attachments, chemical fields and pending actions.
3. **Since you left.** Extend the existing bookmark and timeline with three ranked changes. An empty night should say so. Test an extinction, a recovery and an uneventful run.
4. **Twin basins.** Support one edit, opening or closing a passage. Verify deterministic regeneration and undo, then compare a pair of checkpoints.
5. **Expedition.** Add regional discovery and family-specific trails. Run paired seeds with exploration enabled and disabled. The physical histories must match.
6. **Microscope.** Introduce the movement experiment into an opt-in tank. Keep realistic scale changes and separate microbial propulsion from the articulated toy swimmer.

## Review before release

Test 1280×720 and 1920×1080, high DPI, low vision contrast, keyboard entry in modal dialogs, long names, unreadable files, full disk, a future-version save, a different map size, recovery after interruption, and the full pause → save → exit → continue path. Exercise the native desktop renderer and a genuinely minimized window overnight. The headless survey test covers all twelve size and layer combinations but cannot establish visual quality or OS background execution.
