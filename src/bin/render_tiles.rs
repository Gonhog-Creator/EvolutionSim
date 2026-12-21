use bevy::prelude::*;
use evolution_sim::biomes::Biome;
use evolution_sim::config::Settings;
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::world::{TileKind, WorldGrid};
use evolution_sim::world_mesh::{TEXTURED_TILE_KINDS, spawn_terrain_meshes};

fn main() {
    let mut app = preview_app(
        "Tile Contact Sheet",
        1920,
        1080,
        Color::srgb(0.025, 0.055, 0.08),
    );
    let mut settings = Settings::default();
    settings.simulation.world_width = 1920.;
    settings.simulation.world_height = 1080.;
    settings.simulation.world_tiles_width = 64;
    settings.simulation.world_tiles_height = 36;
    app.insert_resource(settings)
        .insert_resource(capture_after(90, "test_output/tiles.png"))
        .add_systems(Startup, (samples, spawn_terrain_meshes).chain())
        .run();
}

// Render actual neighboring tiles so changes to adjacency, lighting, or material
// pipelines show up here, including convex and concave corners on every sample.
fn samples(mut commands: Commands) {
    let mut grid = WorldGrid::new(64, 36);
    for y in 0..36 {
        for x in 0..64 {
            grid.tile_mut(x, y).kind = TileKind::Air;
        }
    }
    for (index, kind) in TEXTURED_TILE_KINDS.into_iter().enumerate() {
        let left = (index % 4) * 16;
        let top = (index / 4) * 9;
        for y in 0..6 {
            for x in 0..14 {
                let tile = grid.tile_mut(left + x + 1, top + y + 2);
                tile.biome = match kind {
                    TileKind::BrineWater => Biome::FrozenSea,
                    TileKind::PollutedWater => Biome::SlimeBiome,
                    _ => Biome::OpenOcean,
                };
                let surround = if kind.is_water() {
                    TileKind::Stone
                } else {
                    TileKind::Water
                };
                tile.kind = if (x < 2 && y < 2)
                    || (x > 10 && y > 3)
                    || (x == 7 && y == 0)
                    || (x == 13 && y == 0)
                {
                    surround
                } else {
                    kind
                };
            }
        }
        commands.spawn((
            Text2d::new(format!("{kind:?}")),
            TextFont {
                font_size: 22.0,
                ..default()
            },
            TextColor(Color::srgb(0.81, 0.89, 0.91)),
            Transform::from_xyz(left as f32 * 30.0 - 720., 506. - top as f32 * 30., 5.),
        ));
    }
    commands.insert_resource(grid);
}
