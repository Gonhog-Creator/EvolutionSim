use bevy::camera::Viewport;
use bevy::prelude::*;
use evolution_sim::biomes::{Biome, generate_world_biomes};
use evolution_sim::config::Settings;
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::world::{WorldGrid, spawn_sky_and_border};
use evolution_sim::world_mesh::spawn_terrain_meshes;
use rand::SeedableRng;
use rand::rngs::StdRng;

fn main() {
    let mut settings = Settings::default();
    settings.simulation.seed = 42;
    settings.simulation.world_width = 900.0;
    settings.simulation.world_height = 900.0;

    let mut app = preview_app(
        "World Contact Sheet",
        1200,
        1000,
        Color::srgb(0.01, 0.025, 0.05),
    );
    // PREVIEW_ELAPSED picks the time of day in simulated seconds.
    let elapsed = std::env::var("PREVIEW_ELAPSED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    app.insert_resource(evolution_sim::state::SimStats {
        elapsed,
        ..default()
    });
    app.insert_resource(settings)
        .insert_resource(capture_after(90, "test_output/world.png"))
        .add_systems(
            Startup,
            (
                setup_grid,
                setup_cameras,
                spawn_sky_and_border,
                spawn_terrain_meshes,
            )
                .chain(),
        )
        .run();
}

fn setup_grid(mut commands: Commands, settings: Res<Settings>) {
    let width = settings.simulation.world_tiles_width;
    let height = settings.simulation.world_tiles_height;
    let seed = settings.simulation.seed;
    let mut grid = WorldGrid::new(width, height);
    let mut biome_rng = StdRng::seed_from_u64(seed ^ 0xB10E_5EED);
    generate_world_biomes(&mut grid, &mut biome_rng, seed);
    let mut border_rng = StdRng::seed_from_u64(seed ^ 0x5701_4E20);
    grid.generate_stone_border(&mut border_rng);
    commands.insert_resource(grid);
}

fn setup_cameras(
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut primary: Query<(&mut Camera, &mut Transform, &mut Projection), With<Camera2d>>,
) {
    let targets = [
        (Biome::SunlitShallows, 0.44),
        (Biome::CoralReef, 0.26),
        (Biome::HydrothermalVent, 0.38),
        (Biome::AbyssalPlain, 0.55),
    ];
    let mut views = targets.map(|(biome, scale)| {
        let limit = Vec2::new(
            settings.simulation.world_width,
            settings.simulation.world_height,
        ) * 0.5
            - Vec2::new(300., 250.) * scale;
        let center = biome_center(&grid, &settings, biome).unwrap_or(Vec2::ZERO);
        // Exclude empty sky above the shallow shelf.
        let upper = if biome == Biome::SunlitShallows {
            limit - Vec2::Y * settings.simulation.world_height * 0.08
        } else {
            limit
        };
        (center.clamp(-limit, upper), scale)
    });

    if let Ok((mut camera, mut transform, mut projection)) = primary.single_mut() {
        camera.viewport = Some(Viewport {
            physical_position: UVec2::new(0, 0),
            physical_size: UVec2::new(600, 500),
            ..default()
        });
        transform.translation = views[0].0.extend(transform.translation.z);
        if let Projection::Orthographic(orthographic) = &mut *projection {
            orthographic.scale = views[0].1;
        }
    }

    for (index, (center, scale)) in views.iter_mut().enumerate().skip(1) {
        commands.spawn((
            Camera2d,
            Camera {
                order: index as isize,
                viewport: Some(Viewport {
                    physical_position: UVec2::new(index as u32 % 2 * 600, index as u32 / 2 * 500),
                    physical_size: UVec2::new(600, 500),
                    ..default()
                }),
                ..default()
            },
            Projection::Orthographic(OrthographicProjection {
                scale: *scale,
                ..OrthographicProjection::default_2d()
            }),
            Transform::from_translation(center.extend(0.0)),
        ));
    }
}

fn biome_center(grid: &WorldGrid, settings: &Settings, biome: Biome) -> Option<Vec2> {
    let mut total = Vec2::ZERO;
    let mut count = 0usize;
    let tile_width = settings.simulation.world_width / grid.width as f32;
    let tile_height = settings.simulation.world_height / grid.height as f32;
    for y in 0..grid.height {
        for x in 0..grid.width {
            if grid.tile(x, y).biome == biome {
                total += Vec2::new(
                    (x as f32 + 0.5) * tile_width - settings.simulation.world_width * 0.5,
                    settings.simulation.world_height * 0.5 - (y as f32 + 0.5) * tile_height,
                );
                count += 1;
            }
        }
    }
    (count > 0).then_some(total / count as f32)
}
