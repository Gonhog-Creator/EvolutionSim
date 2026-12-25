//! Headless per-step benchmark for the full simulation pipeline (P5-6).
//!
//! Run with: `cargo bench --bench sim_step`
//!
//! Builds a minimal headless App mirroring the deterministic test harness
//! (no rendering, no egui, no audio) populated with N creatures on a
//! nutrient-rich world, then measures the cost of one `app.update()` tick.
//! This is the P5-7 baseline: `sim_step_5000` must stay under 16 ms for
//! the sim to reach 60 UPS at 5k creatures.

use bevy::prelude::*;
use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};
use evolution_sim::analytics::AnalyticsData;
use evolution_sim::components::CreatureBundle;
use evolution_sim::components::{CreaturePartTextures, CreatureTextures, FoodTextures};
use evolution_sim::config::Settings;
use evolution_sim::creature_ai::{
    motor_system, neural_ai_system, neural_attack_system, sensor_system, signal_emission_system,
};
use evolution_sim::genome::Genome;
use evolution_sim::neat::{BrainLevelUnlock, InnovationTracker, NeatSpeciation};
use evolution_sim::sim::{
    MicrobeRespawnTimer, SimRng, attack_system, corpse_system, death_system, forage_system,
    health_regen_system, juvenile_growth_system, meat_decay_system, meat_fall_system,
    memory_decay_system, memory_formation_system, memory_navigation_system, metabolism_system,
    microbe_system, movement_system, neat_speciation_system, reproduction_system,
    spawn_body_plan_segments, stats_system,
};
use evolution_sim::spatial::{SensorSpatialHash, SpatialHash, rebuild_spatial_hash};
use evolution_sim::state::{PerformanceMetrics, SimLog, SimSpeed, SimStats, SystemTimings};
use evolution_sim::world::{LightGrid, SignalGrid, WorldGrid, update_light_grid};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Matches `sim.rs` — spatial hash cell size used by the game and test app.
const SPATIAL_CELL_SIZE: f32 = 100.0;
/// Fixed timestep used by the deterministic harness.
const DT: f32 = 1.0 / 60.0;
/// World size in tiles (matches the test app's 120x120 grid).
const WORLD_TILES: usize = 120;

fn advance_time(mut time: ResMut<Time>) {
    time.advance_by(std::time::Duration::from_secs_f32(DT));
}

/// Simplified nutrient regen matching the test app (real game runs the
/// heavier `WorldGrid::physics_step`; benching creature systems instead).
fn nutrient_regen(mut grid: ResMut<WorldGrid>, time: Res<Time>) {
    let dt = time.delta_secs();
    let (w, h) = (grid.width, grid.height);
    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile_mut(x, y);
            if !tile.kind.is_solid() && tile.nutrient_regen > 0.0 {
                tile.nutrients = (tile.nutrients + tile.nutrient_regen * dt).min(1.0);
            }
        }
    }
}

fn build_app(seed: u64, n_creatures: usize, with_pipeline: bool) -> App {
    let mut app = App::new();
    let mut settings = Settings::default();
    settings.simulation.seed = seed;
    app.insert_resource(settings)
        .insert_resource(SimSpeed(1.0))
        .insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
        .insert_resource(SensorSpatialHash::new(SPATIAL_CELL_SIZE))
        .insert_resource(SimStats::default())
        .insert_resource(SimLog::default())
        .insert_resource(AnalyticsData::default())
        .insert_resource(SystemTimings::default())
        .insert_resource(PerformanceMetrics::default())
        .insert_resource(SimRng(ChaCha8Rng::seed_from_u64(seed)))
        .init_resource::<InnovationTracker>()
        .init_resource::<NeatSpeciation>()
        .init_resource::<MicrobeRespawnTimer>()
        .init_resource::<BrainLevelUnlock>()
        .insert_resource(WorldGrid::new(WORLD_TILES, WORLD_TILES))
        .insert_resource(LightGrid::new(WORLD_TILES, WORLD_TILES))
        .insert_resource(SignalGrid::new(WORLD_TILES, WORLD_TILES))
        .insert_resource(FoodTextures {
            plant: Handle::<Image>::default(),
            meat: Handle::<Image>::default(),
            meat_decay: core::array::from_fn(|_| Handle::<Image>::default()),
            spore: Handle::<Image>::default(),
        })
        .insert_resource(CreatureTextures::default())
        .insert_resource(CreaturePartTextures::default())
        .insert_resource(Time::<()>::default())
        .add_systems(First, advance_time);

    if with_pipeline {
        // Mirrors the real SimulationPlugin FixedUpdate chain (minus the
        // `sim_active` run_if, which needs AppState) so the bench measures the
        // actual P5-7 hot path: sensors -> neural -> motor -> combat -> repro.
        app.add_systems(
            Update,
            (
                update_light_grid,
                nutrient_regen,
                rebuild_spatial_hash,
                sensor_system.after(rebuild_spatial_hash),
                neural_ai_system.after(sensor_system),
                motor_system.after(neural_ai_system),
                signal_emission_system.after(motor_system),
                movement_system.after(motor_system),
                forage_system
                    .after(rebuild_spatial_hash)
                    .before(death_system),
                metabolism_system,
                health_regen_system,
                attack_system.after(movement_system),
                neural_attack_system.after(movement_system),
                reproduction_system
                    .after(metabolism_system)
                    .after(forage_system)
                    .after(attack_system)
                    .after(neural_attack_system),
                microbe_system.after(forage_system),
                death_system,
            ),
        )
        .add_systems(
            Update,
            (
                corpse_system,
                meat_fall_system,
                meat_decay_system,
                neat_speciation_system.after(reproduction_system),
                stats_system,
                memory_formation_system.after(sensor_system),
                memory_decay_system.after(memory_formation_system),
                memory_navigation_system.after(memory_decay_system),
                juvenile_growth_system,
                spawn_body_plan_segments,
            ),
        );
    } else {
        // Breakdown benches: sensors need the spatial hashes populated.
        app.add_systems(Update, rebuild_spatial_hash);
    }

    // Nutrient-rich world so the population persists across iterations.
    {
        let mut grid = app.world_mut().resource_mut::<WorldGrid>();
        let (w, h) = (grid.width, grid.height);
        for y in 0..h {
            for x in 0..w {
                let tile = grid.tile_mut(x, y);
                if !tile.kind.is_solid() {
                    tile.nutrients = 0.6;
                    tile.nutrient_regen = 0.03;
                }
            }
        }
    }

    // Spawn creatures spread across the world.
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let world_w = WORLD_TILES as f32 * 15.0; // DX = 15
    let cols = (n_creatures as f32).sqrt().ceil() as usize;
    for i in 0..n_creatures {
        let genome = Genome::from_rng(&mut rng);
        let x = (i % cols) as f32 * (world_w / cols as f32) - world_w / 2.0;
        let y = (i / cols) as f32 * (world_w / cols as f32) - world_w / 2.0;
        let max = 60.0 + 40.0 * genome.decode().size;
        app.world_mut().spawn(CreatureBundle::new(
            Vec2::new(x, y),
            genome,
            &mut rng,
            None,
            max * 0.85,
        ));
    }
    app
}

fn bench_sim_step(c: &mut Criterion) {
    let mut group = c.benchmark_group("sim_step");
    for &count in &[500usize, 2000, 5000] {
        group.bench_with_input(BenchmarkId::new("update", count), &count, |b, &count| {
            b.iter_batched(
                || {
                    let mut app = build_app(2026, count, true);
                    // Warm up: first ticks pay one-time costs (system init,
                    // body-plan segment spawning for every creature,
                    // microbe seeding). Steady state is the P5-7 baseline.
                    for _ in 0..60 {
                        app.update();
                    }
                    app
                },
                |mut app| {
                    app.update();
                    black_box(app.world().entities().len());
                },
                criterion::BatchSize::LargeInput,
            );
        });
    }
    group.finish();
}

/// P5-7: per-system breakdown at 5000 creatures to locate the hot spots.
/// Each sub-bench runs a single system over a pre-populated world.
fn bench_system_breakdown(c: &mut Criterion) {
    let mut group = c.benchmark_group("sim_step_5000_breakdown");
    type AddSystem = fn(&mut App);
    let systems: Vec<(&str, AddSystem)> = vec![
        ("sensor", |app| {
            app.add_systems(Update, sensor_system);
        }),
        ("neural_ai", |app| {
            app.add_systems(Update, neural_ai_system);
        }),
        ("motor", |app| {
            app.add_systems(Update, motor_system);
        }),
        ("attack", |app| {
            app.add_systems(Update, attack_system);
        }),
        ("forage", |app| {
            app.add_systems(Update, forage_system);
        }),
        ("metabolism", |app| {
            app.add_systems(Update, metabolism_system);
        }),
        ("movement", |app| {
            app.add_systems(Update, movement_system);
        }),
        ("reproduction", |app| {
            app.add_systems(Update, reproduction_system);
        }),
        ("rebuild_spatial", |app| {
            app.add_systems(Update, rebuild_spatial_hash);
        }),
        ("microbe", |app| {
            app.add_systems(Update, microbe_system);
        }),
        ("death", |app| {
            app.add_systems(Update, death_system);
        }),
        ("speciation", |app| {
            app.add_systems(Update, neat_speciation_system);
        }),
        ("stats", |app| {
            app.add_systems(Update, stats_system);
        }),
        ("body_plan", |app| {
            app.add_systems(Update, spawn_body_plan_segments);
        }),
        ("signal_emit", |app| {
            app.add_systems(Update, signal_emission_system);
        }),
        ("light_grid", |app| {
            app.add_systems(Update, update_light_grid);
        }),
        ("juvenile_growth", |app| {
            app.add_systems(Update, juvenile_growth_system);
        }),
        ("memory_formation", |app| {
            app.add_systems(Update, memory_formation_system);
        }),
        ("memory_decay", |app| {
            app.add_systems(Update, memory_decay_system);
        }),
        ("memory_navigation", |app| {
            app.add_systems(Update, memory_navigation_system);
        }),
    ];
    for (name, add) in systems {
        group.bench_function(name, |b| {
            b.iter_batched(
                || {
                    let mut app = build_app(2026, 5000, false);
                    add(&mut app);
                    for _ in 0..60 {
                        app.update();
                    }
                    app
                },
                |mut app| {
                    app.update();
                    black_box(app.world().entities().len());
                },
                criterion::BatchSize::LargeInput,
            );
        });
    }
    group.finish();
}

/// P5-7 helper: runs the full pipeline once outside timing and dumps the
/// accumulated per-system averages from `SystemTimings` to stderr. Invoke as
/// `cargo bench --bench sim_step -- profile` (it runs a single iteration).
fn bench_profile_dump(c: &mut Criterion) {
    let mut group = c.benchmark_group("sim_step_5000_profile");
    group.bench_function("full_pipeline", |b| {
        let mut app = build_app(2026, 5000, true);
        // Warm up so steady-state populations (microbes etc.) are present.
        for _ in 0..60 {
            app.update();
        }
        app.world_mut()
            .resource_mut::<SystemTimings>()
            .take_accumulated();
        b.iter(|| {
            app.update();
        });
        let acc = app
            .world_mut()
            .resource_mut::<SystemTimings>()
            .take_accumulated();
        eprintln!("\n=== per-system mean ms/step (5k creatures) ===");
        let mut rows: Vec<_> = acc.iter().collect();
        rows.sort_by_key(|(_, t)| std::cmp::Reverse(t.sum));
        for (name, t) in rows {
            let mean_ms = t.sum.as_secs_f64() * 1000.0 / t.count.max(1) as f64;
            eprintln!("  {name:<24} {mean_ms:.3} ms");
        }
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_sim_step,
    bench_system_breakdown,
    bench_profile_dump
);
criterion_main!(benches);
