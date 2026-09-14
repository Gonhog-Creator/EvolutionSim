//! Headless benchmark for the creature body-plan composer (P3-10).
//!
//! Run with: `cargo bench --bench creature_composer`
//!
//! Measures the cost of running `spawn_body_plan_segments` over a world
//! populated with N creatures. This is the system that creates child sprite
//! entities for each creature's body, segments, tail, fins, eyes, mouth,
//! and gland. The benchmark is headless (no rendering) so it isolates the
//! ECS/composer cost from GPU draw time.

use bevy::prelude::*;
use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};
use evolution_sim::components::{
    Creature, CreatureBodyPlan, CreaturePhenotype, CreatureTextures, Energy, Position, Velocity,
};
use evolution_sim::genome::Genome;
use evolution_sim::sim::spawn_body_plan_segments;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

fn spawn_creatures(world: &mut World, count: usize) {
    let mut rng = ChaCha8Rng::seed_from_u64(42);
    for i in 0..count {
        let genome = Genome::from_rng(&mut rng);
        let phenotype = genome.decode();
        let body_plan = genome.build_body_plan();
        let pos = Vec2::new(
            (i as f32 % 100.0) * 10.0 - 500.0,
            (i as f32 / 100.0) * 10.0 - 500.0,
        );
        world.spawn((
            Creature,
            CreatureBodyPlan(body_plan),
            CreaturePhenotype(phenotype),
            Position(pos),
            Velocity(Vec2::ZERO),
            Energy {
                current: 100.0,
                max: 100.0,
            },
            Sprite {
                color: Color::WHITE,
                custom_size: Some(Vec2::splat(8.0)),
                ..default()
            },
            Transform::from_translation(pos.extend(1.0)),
        ));
    }
}

fn bench_composer(c: &mut Criterion) {
    let mut group = c.benchmark_group("creature_composer");
    for &count in &[1000usize, 3000, 5000] {
        group.bench_with_input(
            BenchmarkId::new("spawn_body_plan_segments", count),
            &count,
            |b, &count| {
                b.iter_batched(
                    || {
                        let mut app = App::new();
                        app.add_plugins(MinimalPlugins);
                        app.insert_resource(CreatureTextures::default());
                        spawn_creatures(app.world_mut(), count);
                        app
                    },
                    |mut app| {
                        app.add_systems(Update, spawn_body_plan_segments);
                        app.update();
                        black_box(app.world().entities().len());
                    },
                    criterion::BatchSize::LargeInput,
                );
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_composer);
criterion_main!(benches);
