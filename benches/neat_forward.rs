use criterion::{Criterion, criterion_group, criterion_main};
use evolution_sim::neat::{InnovationTracker, NeatGenome};
use evolution_sim::neural::{N_INPUTS, N_OUTPUTS};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Build a large feed-forward NEAT genome by repeatedly adding connections and
/// splitting existing ones. This is the shape of brain the simulation will run
/// once the later evolutionary levels are unlocked, so it is the relevant
/// workload for forward-pass optimization.
fn build_large_genome(target_hidden: usize, target_connections: usize) -> NeatGenome {
    let mut tracker = InnovationTracker::new();
    let mut rng = ChaCha8Rng::seed_from_u64(0xCAFE);
    let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut rng);

    // Add hidden topology by splitting connections until we have enough hidden nodes.
    while genome.node_count() < N_INPUTS + 1 + target_hidden + N_OUTPUTS {
        if !genome.mutate_add_node(&mut tracker, &mut rng) {
            break;
        }
    }

    // Add extra connections to reach the target density.
    for _ in 0..target_connections {
        let _ = genome.mutate_add_connection(&mut tracker, &mut rng, false);
    }

    genome
}

fn bench_forward_pass(c: &mut Criterion) {
    let mut group = c.benchmark_group("neat_forward");
    group.sample_size(100);

    let inputs = [0.5_f32; N_INPUTS];

    let small = build_large_genome(10, 50);
    let medium = build_large_genome(50, 300);
    let large = build_large_genome(150, 1000);

    group.bench_function("small_10h_50c", |b| {
        b.iter_batched(
            || small.clone(),
            |mut g| {
                let out = g.forward(&inputs);
                criterion::black_box(out);
            },
            criterion::BatchSize::SmallInput,
        );
    });

    group.bench_function("medium_50h_300c", |b| {
        b.iter_batched(
            || medium.clone(),
            |mut g| {
                let out = g.forward(&inputs);
                criterion::black_box(out);
            },
            criterion::BatchSize::SmallInput,
        );
    });

    group.bench_function("large_150h_1000c", |b| {
        b.iter_batched(
            || large.clone(),
            |mut g| {
                let out = g.forward(&inputs);
                criterion::black_box(out);
            },
            criterion::BatchSize::SmallInput,
        );
    });

    group.finish();
}

criterion_group!(benches, bench_forward_pass);
criterion_main!(benches);
