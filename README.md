# EvolutionSim

Leave a desktop ocean running. Pick a founder, follow its descendants and find out what changed while you were away.

## Play

On Windows, install [Rust](https://rustup.rs), download this repository and double-click `Play EvolutionSim.cmd`. The first start builds the game, which takes several minutes. On other systems run `cargo run --locked --release`.

Choose **New Ocean**. The first sea has a volcano that feeds life on vent gas and sunny shallows. It begins with single cells and no plants. The ocean starts paused, so press play at the top. Other waters stay shut until your ocean has earned the points to open them. Rules marked *trial* are still being tested and start switched off.

## Inspect the artwork

Run `python scripts/gallery.py` from the checkout with Pillow installed. The script opens and closes Bevy previews, checks their logs and rejects missing or blank frames. Inspect `target/gallery/overview.png` and zoom into the originals under `target/gallery/test_output`. Run `python scripts/gallery.py creatures swimmers` to limit a pass to two scenes. The world seed is fixed but layouts and animation phase can vary. These are visual review aids. They do not certify simulation results or change approved baselines.

Rebuild the desktop creature atlas with `python tools/organisms.py` using NumPy and Pillow. The game loads the committed texture directly. The [plant roadmap](docs/plants.md) tracks live attachment checks, growth experiments and performance targets.

## Download a desktop playtest

Sign in to GitHub and open the [Desktop playtest runs](https://github.com/Gonhog-Creator/EvolutionSim/actions?query=workflow%3A%22Desktop+playtest%22). Choose a recent successful run for this branch. Under **Artifacts**, download the ZIP for your computer. The workflow keeps artifacts for 30 days.

- **Windows x64** — Extract the whole folder to a writable location and launch EvolutionSim.exe. Keep assets beside the executable. Preserve the old folder when updating so you keep your settings and saves.
- **Mac with Apple silicon** — Unzip and open EvolutionSim.app. The app uses ~/Library/Application Support/EvolutionSim for writable data.

These developer builds lack publisher certification. The Mac app is ad hoc signed and has no Apple notarization. If your operating system blocks a build, you can build the branch locally using the command below.

For the new vision experiment, choose **Swimmer Lab → Size / restart… → Reef vision and contact bites → Start experiment**. The [vision guide](docs/vision.md) explains what each eye sees, how to compare descendants and how to run the separate browser experiment.

## Explore a family

Run `cargo run --locked --release` from a full checkout with Rust and the Bevy platform dependencies installed. Select a creature in the tank and click **Pin family**. Press **G** and open **Families** to revisit the pinned lineage or find a living member of another large family. The camera targets the living member with the highest generation and breaks ties by latest ID. Click again when the target dies.

Individual numbers last for one world. Both body parents are shown when available. Each offspring counts once in the family of the parent that funded birth. That family may end while genes survive through mates. Species classification is separate. The panel keeps live families and at most one pinned extinct family, plus all-time counters. It does not store every historical relationship.

This branch writes v10 saves. Keep a copy of v9 saves before opening them. Imported creatures start separate roots of unknown ancestry. Older builds cannot read v10 saves.

## Leave an ocean running

Once life is established, pin a creature and open **Journal → Bookmark now**. Press F2 to watch. Return to compare living families, new founders, population extremes and recoveries. The [journal guide](docs/journal.md) explains how to interpret these records and how to retain a checkpoint.

## Swimmer Lab

Open **Swimmer Lab** from Home. The mouth at the front of each swimmer takes in food. Select one and enable **Zoom & follow** to watch the joints bend and the reserve change. Families share colors, but colors repeat. Check the family number to confirm ancestry. When a swimmer dies, look for a living relative in its inspector.

Choose **Size / restart…** to start with 36, 64, 576, 5,000 or 10,000 swimmers. For an experiment, start 64 swimmers with seed 91. Compare new founders off and every five minutes. Watch how many survivors still belong to the original families. An empty tank can recover only if new founders are enabled and enough microbes remain.

Use **Deepest lineage** to follow a living swimmer with the most generations since founding. Open **Anatomy and ancestry** to compare it with its founder. **Show only this family** hides other swimmers without removing their competition. **Skeleton** exposes the moving joints. **Senses and muscle commands** shows the food signal and neural outputs.

Mixed mode alternates fixed and NEAT founders. Fixed, NEAT and Rhythm only let you replay the same starting bodies with one controller type. Mutations can change the number of eyes and paired fins, body proportions, joint stiffness and neural wiring.

Home suspends the lab for this session. Restarting the experiment or closing the application discards it. Use **New Ocean** for persistent worlds and the journal.

## Run experiments from the terminal

With Rust and rustfmt installed, run `bash scripts/check_ocean.sh`. Add `--overnight` to run the 15 long trials. The [experiment report](docs/experiment.md) includes Windows commands, measurements and caveats. The main ocean still uses its existing locomotion, feeding and chemistry.

## Development

[Simulation timing](docs/timing.md) explains fast-forward behavior, the speed tooltip and the replay checks.

Start with the [implementation plan](docs/ocean.md). The supporting notes cover [origins and microbial motion](docs/origins.md), [development and intelligence](docs/anatomy.md), [nutrient accounting](docs/cycles.md) and [scale](docs/scale.md). The [existing backlog](roadmap.md) records earlier work.

Papers, the research dossier and calibration runs live in the [research folder](docs/research/README.md).

See the [game design proposal](docs/game-design.md) for discovery chapters, map exploration, checkpoints and the overnight recap.
