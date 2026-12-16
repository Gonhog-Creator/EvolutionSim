# Simulation timing

The original speed control multiplied the time used by individual physics systems. Reproduction and other per-tick decisions still ran once. In a seed 42 movement trial at 100 Hz with 5 ms render frames, 3× diverged from 1× on tick one. The x coordinate was about 0.60 instead of 0.20.

## Clock rules

- Bevy contributes one frame of virtual time to the fixed accumulator. Before that happens, the speed control contributes zero, two or nine additional copies of that duration while the simulation is active. UI and camera time keep their original rate.
- A 60 Hz tank requests 60, 180 or 600 steps per wall second. Each step costs the same amount of simulated time. A slow computer can fall short. The desktop retains its two-step frame delta limit before speed scaling, so a long stall can discard time and a 10× frame can still run up to about 20 steps. A suspended process cannot advance.
- Hover over the speed label for measured active steps per second, milliseconds per rendered frame and clipped wall seconds. Frame time includes idle and paused frames. The counters sample approximately twice per second. Historical UPS data from older builds used frame rate.
- The saved clock accumulates integer nanoseconds. Older saves initialize it from their existing elapsed seconds. Older time-series displays still use single precision. That limits timestamp resolution in very long runs.
- Edible attachments follow their plant in FixedPreUpdate before the spatial index rebuild. Per-plant buckets avoid a full bud scan for each plant. The brain oscillator and stem bend use simulation time, independent of menu duration.

## Repeatable checks

Run `cargo test --locked --lib` to include these cases.

| Test | Coverage |
|---|---|
| fixed_speed_matches_equal_ticks | Position, velocity, energy and time at every tick across 1×, 3× and 10× with 5, 10 and 20 ms frames. Paused frames must add no samples. |
| desktop_schedule_matches_across_frame_groupings | Production SimulationPlugin, four creatures, four microbes, seed 42 and 300 ticks. Compare sorted physical state, creature flags, births, deaths and elapsed time. |
| sway_stems_runs_without_query_conflict | Check attachment distance, independence from render time and releasing an attached bud. |
| clock_advances_even_after_many_days | Migrate a clock after 524,288 seconds and verify subsecond carry through serialization. |
| throughput_counts_ticks_separately_from_render_frames | Simulate 20 frames/s with 60 updates/s and 200 ms discarded wall time. |

The scheduled trial uses fixed test terrain and placeholder textures. It does not exercise GPU rendering, an OS-minimized window, full plant ecology or the entire save graph. Remaining review should include an interactive 60 Hz tank, minimize and resume, then compare an uninterrupted run with a checkpoint restart at the same tick. Compare stable individual IDs and controller state in addition to the existing physical observations.

## Journal and system ordering

The journal test exposed an intermittent third-tick difference when running the full suite. Several systems that update shared state had no specified relative order. The desktop now steps water, plants and animals in sequence. Within the animal phase, sensing precedes action, costs precede reproduction, and population accounting follows births and deaths. Initial plant spawning follows microbial initialization so plants get a consistent random stream. Work within a system, including parallel brain evaluation, can still use multiple workers.

This ordering can change an old world's future trajectory. It also limits opportunities for concurrent execution between systems. Recheck throughput with a full rendered ecosystem before raising the population cap. The numerical swimmer benchmark does not include this schedule.

The desktop schedule test now tracks journal observations against the actual live population on every tick. It bookmarks the accelerated runs, compares their physical traces with an unmarked run, serializes the 3× world and verifies the bookmark and clock after restoring it. The test does not claim bit-for-bit equivalence of every field after a restart.
