# EvolutionSim

Leave a desktop ocean running. Pick a founder, follow its descendants and find out what changed while you were away.

## Explore a family

Run `cargo run --locked --release` from a full checkout with Rust and the Bevy platform dependencies installed. Select a creature in the tank and click **Pin family**. Press **G** and open **Families** to revisit the pinned lineage or find a living member of another large family. The camera targets the living member with the highest generation and breaks ties by latest ID. Click again when the target dies.

Individual numbers last for one world. Both body parents are shown when available. Each offspring counts once in the family of the parent that funded birth. That family may end while genes survive through mates. Species classification is separate. The panel keeps live families and at most one pinned extinct family, plus all-time counters. It does not store every historical relationship.

This branch writes v10 saves. Keep a copy of v9 saves before opening them. Imported creatures start separate roots of unknown ancestry. Older builds cannot read v10 saves.

## Leave an ocean running

Once life is established, pin a creature and open **Journal → Bookmark now**. Press F2 to watch. Return to compare living families, new founders, population extremes and recoveries. The [journal guide](docs/journal.md) explains how to interpret these records and how to retain a checkpoint.

## Try the separate research model

With Rust and rustfmt installed, run `bash scripts/check_ocean.sh`. Add `--overnight` to run the 15 long trials. The [experiment report](docs/experiment.md) includes Windows commands, measurements and caveats. The desktop game still uses its existing locomotion, feeding and chemistry.

## Development

[Simulation timing](docs/timing.md) explains fast-forward behavior, the speed tooltip and the replay checks.

Start with the [implementation plan](docs/ocean.md). The supporting notes cover [origins and microbial motion](docs/origins.md), [development and intelligence](docs/anatomy.md), [nutrient accounting](docs/cycles.md) and [scale](docs/scale.md). The [existing backlog](roadmap.md) records earlier work.

See the [game design proposal](docs/game-design.md) for discovery chapters, map exploration, checkpoints and the overnight recap.
