//! Living cells in even light: one part of the budget grown at a time, then
//! random genes, then game size.
use bevy::prelude::*;
use evolution_sim::components::CreatureTextures;
use evolution_sim::config::Settings;
use evolution_sim::microbes::{Cell, Genes};
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::world_mesh::TerrainMaps;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

const COLUMNS: usize = 8;

fn main() {
    let mut app = preview_app("Cells", 1400, 800, Color::srgb(0.04, 0.16, 0.22));
    let light = TerrainMaps::even(&mut app.world_mut().resource_mut::<Assets<Image>>());
    app.insert_resource(Settings::default())
        .insert_resource(light)
        .insert_resource(capture_after(60, "test_output/cells.png"))
        .add_systems(Startup, populate)
        .run();
}

/// Budget weights from light to vent gas, then stickiness.
fn genes([light, uptake, motor, sense, mouth, vent, stick]: [u8; 7]) -> Genes {
    Genes {
        light,
        uptake,
        motor,
        sense,
        divide: 128,
        stick,
        mouth,
        vent,
        split: 0,
        second: [0; 6],
        jobs: 0,
    }
}

fn populate(mut commands: Commands, textures: Res<CreatureTextures>) {
    let mut rng = StdRng::seed_from_u64(4);
    for i in 0..5 * COLUMNS {
        let (column, row) = (i % COLUMNS, i / COLUMNS);
        let mut weights: [u8; 7] = rng.random();
        if row == 0 {
            // Specialists: all of one part, then two at once.
            weights = [20; 7];
            weights[column.min(6)] = 250;
            if column == 7 {
                (weights[2], weights[4]) = (250, 250);
            }
        }
        // The last row repeats the first two at the size they have in game.
        let (size, spot) = if row == 4 {
            (18.0, Vec2::new(column as f32, 4.1))
        } else {
            (88.0, Vec2::new(column as f32, row as f32))
        };
        let genes = genes(weights);
        let cell = Cell::sample(i as u64 * 37 + 5, genes);
        let at = Vec2::new((spot.x - 3.5) * 168.0 + 20.0, (2.0 - spot.y) * 165.0 - 10.0);
        commands.spawn((
            cell,
            Transform::from_translation(at.extend(0.5)).with_rotation(Quat::from_rotation_z(0.35)),
            Sprite {
                // The stamp that the skin replaces.
                image: textures.microbe_chemotroph.clone(),
                color: genes.color(),
                custom_size: Some(Vec2::splat(size)),
                ..default()
            },
        ));
    }
}
