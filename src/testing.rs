//! Shared test helpers — compiled only under `cfg(test)` via `lib.rs`.
//!
//! `assert_no_orphans` is the P5-4 entity-leak audit: run it at the end of
//! every deterministic scenario to catch entities that reference despawned
//! parents/owners.

#![allow(dead_code)]

use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::*;

use crate::components::{FoodBud, Plant, PlantBase, StemNodeEntities, StemSegment};

/// Assert the world has no orphaned entities:
///
/// - every `StemSegment.plant` resolves to a live `Plant`
/// - every `PlantBase` sprite points at a live `Plant`
/// - every `FoodBud.plant`, when set, resolves to a live `Plant`; when unset
///   the bud must be meat
/// - every `StemNodeEntities` entry is a live `StemSegment`
/// - every `ChildOf` points at a live parent
///
/// Panics with a descriptive message listing the offending entities.
pub fn assert_no_orphans(world: &mut World) {
    let mut problems: Vec<String> = Vec::new();

    // StemSegments must reference a live plant.
    let mut stem_q = world.query::<(Entity, &StemSegment)>();
    for (entity, seg) in stem_q.iter(world) {
        if world.get::<Plant>(seg.plant).is_none() {
            problems.push(format!(
                "StemSegment {entity:?} references missing/non-plant {:?}",
                seg.plant
            ));
        }
    }

    // PlantBase sprites must point at a live plant.
    let mut base_q = world.query::<(Entity, &PlantBase)>();
    for (entity, base) in base_q.iter(world) {
        if world.get::<Plant>(base.0).is_none() {
            problems.push(format!(
                "PlantBase {entity:?} references missing/non-plant {:?}",
                base.0
            ));
        }
    }

    // Food buds: `plant: Some` must resolve to a live Plant; `None` must be meat.
    let mut bud_q = world.query::<(Entity, &FoodBud)>();
    for (entity, bud) in bud_q.iter(world) {
        match bud.plant {
            Some(plant) if world.get::<Plant>(plant).is_none() => problems.push(format!(
                "FoodBud {entity:?} references missing/non-plant {plant:?}"
            )),
            None if !bud.is_meat => {
                problems.push(format!("FoodBud {entity:?} has no plant but is not meat"))
            }
            _ => {}
        }
    }

    // StemNodeEntities entries must be live stem segments.
    let mut nodes_q = world.query::<(Entity, &StemNodeEntities)>();
    for (entity, nodes) in nodes_q.iter(world) {
        for &child in &nodes.0 {
            if child == Entity::PLACEHOLDER {
                problems.push(format!(
                    "StemNodeEntities on {entity:?} contains a placeholder entry"
                ));
            } else if world.get::<StemSegment>(child).is_none() && world.get_entity(child).is_err()
            {
                problems.push(format!(
                    "StemNodeEntities on {entity:?} references despawned stem {child:?}"
                ));
            }
        }
    }

    // Every ChildOf must point at a live parent.
    let mut child_q = world.query::<(Entity, &ChildOf)>();
    for (entity, child_of) in child_q.iter(world) {
        if world.get_entity(child_of.parent()).is_err() {
            problems.push(format!(
                "Entity {entity:?} has ChildOf pointing at despawned parent {:?}",
                child_of.parent()
            ));
        }
    }

    assert!(
        problems.is_empty(),
        "orphaned entities detected:\n  {}",
        problems.join("\n  ")
    );
}

/// A generated ocean filled the way the game fills it, with its real water and
/// an energy ledger. CURRENTS, TIDES, JOINTED, ENERGY and MICROBES set to 1 turn on
/// rules. FIRST_SEA=1 takes the open sea with a volcano, and YOUNG=1 begins
/// without oxygen. One update is one fixed tick.
pub fn generated_ocean(seed: u64) -> App {
    use crate::analytics::AnalyticsData;
    use crate::components::{CreaturePartTextures, CreatureTextures, FoodTextures};
    use crate::config::Settings;
    use crate::ledger::Ledger;
    use crate::sim::{OceanPhase, SimRng, SimulationPlugin};
    use crate::state::{AppState, Paused, SimLog, SimSpeed, SimStats, SystemTimings};
    use crate::world::{LightGrid, SignalGrid};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;
    use std::time::Duration;
    let on = |name: &str| std::env::var(name).as_deref() == Ok("1");
    let mut settings = Settings::default();
    settings.simulation.seed = seed;
    let sim = &mut settings.simulation;
    if on("FIRST_SEA") {
        sim.map = crate::world_gen::Map::FirstSea(crate::first_sea::Shape::Volcano);
        sim.world_tiles_width = sim.map.width(sim.world_tiles_height);
        sim.world_width = sim.world_tiles_width as f32 * 20.0;
    }
    let (w, h) = (sim.world_tiles_width, sim.world_tiles_height);
    let mut grid = sim.map.generate(seed, w, h);
    if on("YOUNG") {
        grid.make_young();
    }
    let mut app = App::new();
    app.add_plugins((TimePlugin, SimulationPlugin, crate::plants::PlantsPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .insert_resource(State::new(AppState::InGame))
        .insert_resource(grid)
        .insert_resource(LightGrid::new(w, h))
        .insert_resource(SignalGrid::new(w, h))
        .insert_resource(SimRng(ChaCha8Rng::seed_from_u64(seed)))
        .insert_resource(settings)
        .insert_resource(SimSpeed(1.0))
        .insert_resource(crate::currents::Currents::new(on("CURRENTS")).with_tide(on("TIDES")))
        .insert_resource(crate::jointed::JointedWorld(on("JOINTED")))
        .insert_resource(crate::budget::RealEnergy(on("ENERGY")))
        .insert_resource({
            let mut living = crate::microbes::LivingMicrobes::new(on("MICROBES"));
            living.colonies = on("COLONIES");
            living.engulfing = on("ENGULF");
            living
        })
        .insert_resource(FoodTextures {
            plant: default(),
            meat: default(),
            meat_decay: default(),
            spore: default(),
        })
        .insert_resource(CreatureTextures {
            body: default(),
            segment: default(),
            tail: default(),
            fin: default(),
            microbe: default(),
            microbe_phototroph: default(),
            microbe_chemotroph: default(),
        })
        .init_resource::<CreaturePartTextures>()
        .init_resource::<crate::components::PlantTextures>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<ColorMaterial>>()
        .init_resource::<Paused>()
        .init_resource::<SystemTimings>()
        .init_resource::<AnalyticsData>()
        .init_resource::<SimStats>()
        .init_resource::<SimLog>()
        .init_resource::<Ledger>()
        .init_resource::<crate::state::PerformanceMetrics>()
        .init_resource::<crate::state::TestScenarioMode>()
        .init_resource::<crate::save::LoadedFromSave>()
        .add_systems(
            FixedUpdate,
            (
                crate::plants::stand_in_currents,
                crate::world::step_world_physics,
                crate::currents::drift_system,
                crate::world::update_light_grid,
                crate::world::step_signals,
            )
                .chain()
                .in_set(OceanPhase::Water),
        );
    app.world_mut()
        .run_system_once(crate::sim::spawn_initial_microbes)
        .unwrap();
    app.world_mut()
        .run_system_once(crate::plants::spawn_plants)
        .unwrap();
    app.update();
    let tick = app.world().resource::<Time<Fixed>>().timestep();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(tick));
    app
}
