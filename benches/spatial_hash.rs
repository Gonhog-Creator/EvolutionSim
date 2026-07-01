//! Microbenchmark for the spatial hash rebuild + query loop.
//!
//! Run with: `cargo bench --bench spatial_hash`
//!
//! This benchmark stresses the two hot paths used by the simulation:
//!   1. Inserting N entities into the spatial hash (rebuild path).
//!   2. Performing M radius queries (sensor/forage path).
//!
//! Entity counts roughly mirror the 2.0 performance milestones (3k -> 5k -> 8k).

use bevy::prelude::{Entity, Vec2};
use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};
use evolution_sim::spatial::SpatialHash;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

const CELL_SIZE: f32 = 50.0;
const WORLD_EXTENT: f32 = 2000.0;
const QUERY_RADIUS: f32 = 60.0;

fn make_positions(n: usize, seed: u64) -> Vec<Vec2> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    (0..n)
        .map(|_| {
            Vec2::new(
                rng.random_range(0.0..WORLD_EXTENT),
                rng.random_range(0.0..WORLD_EXTENT),
            )
        })
        .collect()
}

fn bench_rebuild(c: &mut Criterion) {
    let mut group = c.benchmark_group("rebuild");
    for &n in &[1_000usize, 3_000, 5_000, 8_000] {
        let positions = make_positions(n, 0xC0FFEE);
        group.bench_with_input(BenchmarkId::from_parameter(n), &positions, |b, ps| {
            b.iter(|| {
                let mut hash = SpatialHash::new(CELL_SIZE);
                for (i, p) in ps.iter().enumerate() {
                    hash.insert(Entity::from_raw_u32(i as u32).unwrap(), *p);
                }
                black_box(&hash);
            });
        });
    }
    group.finish();
}

fn bench_query(c: &mut Criterion) {
    let mut group = c.benchmark_group("query");
    for &n in &[1_000usize, 3_000, 5_000, 8_000] {
        let positions = make_positions(n, 0xC0FFEE);
        let mut hash = SpatialHash::new(CELL_SIZE);
        for (i, p) in positions.iter().enumerate() {
            hash.insert(Entity::from_raw_u32(i as u32).unwrap(), *p);
        }
        let mut buf: Vec<Entity> = Vec::with_capacity(64);
        group.bench_with_input(BenchmarkId::from_parameter(n), &positions, |b, ps| {
            b.iter(|| {
                for p in ps.iter() {
                    hash.query_nearby_to_vec(*p, QUERY_RADIUS, &mut buf);
                    black_box(buf.len());
                }
            });
        });
    }
    group.finish();
}

criterion_group!(benches, bench_rebuild, bench_query);
criterion_main!(benches);
