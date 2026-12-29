//! Jointed ocean animals in even light: random genomes, then one across a stroke.
use bevy::prelude::*;
use evolution_sim::components::{Creature, CreaturePhenotype};
use evolution_sim::config::Settings;
use evolution_sim::genome::Genome;
use evolution_sim::jointed::{JointedBody, bend_skins, grow_skins};
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::world_mesh::TerrainMaps;
use rand::SeedableRng;
use rand::rngs::StdRng;

fn main() {
    let mut app = preview_app("Jointed", 1400, 800, Color::srgb(0.05, 0.30, 0.38));
    let light = TerrainMaps::even(&mut app.world_mut().resource_mut::<Assets<Image>>());
    app.insert_resource(Settings::default())
        .insert_resource(light)
        .insert_resource(capture_after(60, "test_output/jointed.png"))
        .add_systems(Startup, populate)
        .add_systems(Update, (grow_skins, bend_skins))
        .run();
}

fn populate(mut commands: Commands) {
    let mut rng = StdRng::seed_from_u64(11);
    let mut genomes: Vec<Genome> = (0..21).map(|_| Genome::from_rng(&mut rng)).collect();
    // The third and fourth row show what copied links can lead to.
    for (i, genome) in genomes.iter_mut().enumerate().skip(10).take(10) {
        genome.list_links();
        for k in 0..[1, 3, 6, 12, 21][i % 5] {
            genome.links.insert(1, genome.links[k % 3]);
        }
        // Limbs on the fourth row, more of them on the longer bodies.
        if i >= 15 {
            for (k, link) in genome.links.iter_mut().enumerate().skip(1).step_by(2) {
                let beat = [40 * k as u8 % 255, 128 * (i % 2) as u8, 128, 200];
                link[6..10].copy_from_slice(&[255 - 5 * k as u8, 90, 60 * (i % 4) as u8, 220]);
                link[10..].copy_from_slice(&beat);
            }
        }
    }
    // FORMS=1 shows first animals shaped by mutation alone.
    if std::env::var_os("FORMS").is_some() {
        for genome in &mut genomes {
            *genome = Genome::from_rng(&mut rng);
            genome.drift(&mut rng, evolution_sim::genome::FORMING);
        }
    }
    // BLOBS=1 shows bodies without muscle, as first animals may have them.
    let blobs = std::env::var_os("BLOBS").is_some();
    if blobs {
        for (i, genome) in genomes.iter_mut().enumerate() {
            genome.list_links();
            genome.links.truncate([1, 1, 1, 2, 4][i % 5]);
            for link in &mut genome.links {
                // Length, width, stiffness, strength, delay, fin.
                (link[0], link[1]) = ([70, 100, 140, 80, 60][i % 5], 255 - 18 * (i % 7) as u8);
                (link[3], link[5]) = (0, 0);
            }
        }
    }
    for i in 0..30 {
        // The last row repeats one animal at five moments, then shows game size.
        let (genome, ticks) = match i {
            0..20 => (&genomes[i], 40 + i * 7),
            20..25 => (&genomes[1], 200 + (i - 20) * 8),
            _ => (&genomes[i - 25], 90),
        };
        let mut body = JointedBody::new(genome, 0.35);
        body.swim_in_place(ticks);
        let size = if i < 25 { 68.0 } else { 14.0 };
        let scale = size / body.unit;
        let (column, row) = (i % 5, (i / 5).min(4));
        let mut at = Vec2::new((column as f32 - 2.0) * 270.0, (2.0 - row as f32) * 155.0);
        if i >= 25 {
            at += Vec2::new(110.0, -45.0);
        }
        // Founders are blind. Show the eyes that descendants can evolve.
        let mut phenotype = genome.decode();
        phenotype.eye_count = if blobs { 0 } else { i % 3 };
        commands.spawn((
            Creature,
            body,
            CreaturePhenotype(phenotype),
            Transform::from_translation(at.extend(1.5)).with_scale(Vec3::splat(scale)),
        ));
    }
}
