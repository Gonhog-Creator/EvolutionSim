//! A generated ocean kept at a fixed number of animals: what each system costs,
//! and a fingerprint of the whole state to compare two builds. Compiled only
//! for tests.
use bevy::prelude::*;
use rand::{RngExt, SeedableRng, rngs::StdRng};
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::components::*;
use crate::config::Settings;
use crate::creature_ai::{NeuralActions, SensorArray};
use crate::state::SystemTimings;
use crate::world::WorldGrid;

/// Replace the dead with well-fed strangers in random open water.
fn refill(world: &mut World, crowd: usize, rng: &mut StdRng) {
    let sim = &world.resource::<Settings>().simulation;
    let size = Vec2::new(sim.world_width, sim.world_height);
    let mut animals = world.query_filtered::<(), With<Creature>>();
    let mut missing = crowd.saturating_sub(animals.iter(world).count());
    while missing > 0 {
        let at = Vec2::new(rng.random::<f32>(), rng.random::<f32>()) * size - size * 0.5;
        if world
            .resource::<WorldGrid>()
            .is_blocked_at(at, size.x, size.y)
        {
            continue;
        }
        let genome = crate::genome::Genome::from_rng(rng);
        let mut animal = CreatureBundle::new(at, genome, rng, None, 80.0);
        let mut data = world.resource_mut::<crate::analytics::AnalyticsData>();
        animal.lineage = data.families.imported();
        world.spawn(animal);
        missing -= 1;
    }
}

/// Every number that the animals, their food and the water hold.
fn fingerprint(world: &mut World) -> u64 {
    let mut hash = DefaultHasher::new();
    let mut add = |values: &[f32]| values.iter().for_each(|v| v.to_bits().hash(&mut hash));
    let mut animals = world.query_filtered::<(
        (&Position, &Velocity, &Energy, &Health, &DietaryLock),
        (&SensorArray, &NeuralActions, &AttackState, Has<Eating>),
        &CreatureMemory,
    ), With<Creature>>();
    for ((pos, vel, energy, health, lock), (sense, act, attack, eats), memory) in
        animals.iter(world)
    {
        add(&[pos.0.x, pos.0.y, vel.0.x, vel.0.y]);
        add(&[energy.current, health.current, lock.specialization]);
        add(&[
            act.eat,
            act.attack,
            act.emit_signal,
            f32::from(u8::from(eats)),
        ]);
        add(&[attack.cooldown_elapsed, attack.charge_elapsed]);
        add(&sense.data);
        for m in memory
            .food
            .iter()
            .chain(&memory.mates)
            .chain(&memory.predators)
        {
            add(&[m.position.x, m.position.y, m.priority, m.age]);
            add(&[f32::from_bits(m.entity.to_bits() as u32)]);
        }
    }
    for bud in world.query::<&FoodBud>().iter(world) {
        add(&[bud.remaining]);
    }
    for tile in world.resource::<WorldGrid>().export_tiles().2 {
        add(&[tile.nutrients, tile.oxygen, tile.temperature]);
    }
    hash.finish()
}

/// CROWD, SEED and SECONDS, plus the rules of `testing::generated_ocean`.
#[test]
#[ignore = "measurement"]
fn crowd_trial() {
    let number =
        |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap());
    let (seed, seconds) = (number("SEED", 42), number("SECONDS", 20));
    let crowd = number("CROWD", 500) as usize;
    let mut app = crate::testing::generated_ocean(seed);
    // The game keeps no books, so their cost is left out.
    app.world_mut().remove_resource::<crate::ledger::Ledger>();
    app.world_mut()
        .resource_mut::<Settings>()
        .simulation
        .population_cap = usize::MAX;
    // An ocean that has grown for WARM minutes is another load than a new one.
    // With CROWD=0 nobody is added, so it shows an ocean as it is played.
    for _ in 0..number("WARM", 0) * 3600 {
        app.update();
    }
    app.world_mut()
        .resource_mut::<SystemTimings>()
        .take_accumulated();
    // The step alone, without the drawing systems that run once a frame.
    #[derive(Resource)]
    struct Begun(std::time::Instant);
    app.insert_resource(Begun(std::time::Instant::now()));
    app.add_systems(FixedFirst, |mut begun: ResMut<Begun>| {
        begun.0 = std::time::Instant::now();
    });
    app.add_systems(
        FixedLast,
        |begun: Res<Begun>, mut timings: ResMut<SystemTimings>| {
            timings.record("fixed step", begun.0.elapsed());
        },
    );
    let mut rng = StdRng::seed_from_u64(seed);
    let mut clock = std::time::Duration::ZERO;
    for second in 1..=seconds {
        for _ in 0..60 {
            refill(app.world_mut(), crowd, &mut rng);
            let begun = std::time::Instant::now();
            app.update();
            clock += begun.elapsed();
        }
        println!(
            "state,{seed},{second},{:016x}",
            fingerprint(app.world_mut())
        );
    }
    let ticks = (seconds * 60) as f64;
    let world = app.world_mut();
    let n = world.query::<&Creature>().iter(world).count();
    println!("count,animals,{n}");
    let n = world.query::<&Microbe>().iter(world).count();
    println!("count,microbes,{n}");
    let n = world.query::<&Plant>().iter(world).count();
    println!("count,plants,{n}");
    let n = world.query::<&StemSegment>().iter(world).count();
    println!("count,stem pieces,{n}");
    let n = world.query::<&FoodBud>().iter(world).count();
    println!("count,fruit,{n}");
    let mut timings = app.world_mut().resource_mut::<SystemTimings>();
    let mut costs: Vec<_> = timings.take_accumulated().into_iter().collect();
    costs.sort_by_key(|(_, t)| std::cmp::Reverse(t.sum));
    println!(
        "cost,whole tick,{:.1} us",
        clock.as_secs_f64() * 1e6 / ticks
    );
    for (name, t) in costs.iter().take(16) {
        println!("cost,{name},{:.1} us", t.sum.as_secs_f64() * 1e6 / ticks);
    }
}
