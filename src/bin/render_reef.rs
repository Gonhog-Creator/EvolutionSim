//! Animals and plants inside a generated ocean, to review shared lighting.
use bevy::camera::Viewport;
use bevy::prelude::*;
use evolution_sim::biomes::Biome;
use evolution_sim::components::{
    Creature, CreatureBodyPlan, CreaturePhenotype, FoodTextures, PlantSpecies, PlantTextures,
};
use evolution_sim::config::Settings;
use evolution_sim::genome::Genome;
use evolution_sim::jointed::{JointedBody, bend_skins, grow_skins};
use evolution_sim::plants::{PreviewGrowthStage, RngWrapper, dress_stems, spawn_plant_preview};
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::sim::spawn_body_plan_segments;
use evolution_sim::world::{WorldGrid, spawn_sky_and_border};
use evolution_sim::world_gen::generate_basin;
use evolution_sim::world_mesh::spawn_terrain_meshes;
use rand::SeedableRng;
use rand::rngs::StdRng;

const VIEWS: [(Biome, PlantSpecies); 4] = [
    (Biome::SunlitShallows, PlantSpecies::Kelp),
    (Biome::KelpForest, PlantSpecies::Kelp),
    (Biome::HydrothermalVent, PlantSpecies::Tubeworm),
    (Biome::AbyssalPlain, PlantSpecies::Glowfern),
];

fn main() {
    let mut app = preview_app("Reef", 1200, 1000, Color::srgb(0.45, 0.65, 0.85));
    let mut settings = Settings::default();
    settings.simulation.seed = 42;
    let sim = &settings.simulation;
    app.insert_resource(generate_basin(
        sim.seed,
        sim.world_tiles_width,
        sim.world_tiles_height,
    ));
    // PREVIEW_ELAPSED picks the time of day in simulated seconds.
    app.insert_resource(evolution_sim::state::SimStats {
        elapsed: std::env::var("PREVIEW_ELAPSED")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10.0),
        ..default()
    });
    app.insert_resource(settings)
        .insert_resource(capture_after(90, "test_output/reef.png"))
        .add_systems(
            Startup,
            (spawn_terrain_meshes, spawn_sky_and_border, populate).chain(),
        )
        .add_systems(
            Update,
            (
                spawn_body_plan_segments,
                grow_skins,
                bend_skins,
                dress_stems,
            ),
        )
        .run();
}

#[allow(clippy::too_many_arguments)]
fn populate(
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    food: Res<FoodTextures>,
    textures: Res<PlantTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut camera: Single<(&mut Camera, &mut Transform, &mut Projection), With<Camera2d>>,
) {
    let tile = settings.simulation.world_width / grid.width as f32;
    let to_world = |x: usize, y: usize| {
        Vec2::new(
            (x as f32 + 0.5) * tile - settings.simulation.world_width * 0.5,
            settings.simulation.world_height * 0.5 - (y as f32 + 0.5) * tile,
        )
    };
    // PREVIEW_JOINTED=1 shows articulated animals instead.
    let jointed = std::env::var_os("PREVIEW_JOINTED").is_some();
    let mut rng = StdRng::seed_from_u64(9);
    for (index, (biome, species)) in VIEWS.into_iter().enumerate() {
        let open = |x: usize, y: usize| {
            let t = grid.tile(x, y);
            t.biome == biome && t.kind.is_water()
        };
        // Floor tiles with open water above, nearest to the middle of the biome.
        let mut floors: Vec<(usize, usize)> = (6..grid.height - 1)
            .flat_map(|y| (8..grid.width - 8).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                grid.tile(x, y + 1).kind.is_solid() && (0..5).all(|up| open(x, y - up))
            })
            .collect();
        assert!(!floors.is_empty(), "no floor in {biome:?}");
        floors.sort_by_key(|&(x, y)| (x.abs_diff(grid.width / 2), y));
        let anchor = floors[0];
        let center = to_world(anchor.0, anchor.1) + Vec2::Y * tile * 3.0;
        for &(x, y) in floors
            .iter()
            .filter(|f| f.0.abs_diff(anchor.0) < 11 && f.1.abs_diff(anchor.1) < 9)
            .step_by(3)
        {
            spawn_plant_preview(
                &mut commands,
                species,
                PreviewGrowthStage::Mature,
                to_world(x, y),
                tile,
                tile,
                &mut RngWrapper::StdRng(StdRng::seed_from_u64(43 + x as u64)),
                &food,
                Some(&textures),
                &mut meshes,
                &mut materials,
            );
        }
        for i in 0..9 {
            let (x, y) = (
                (anchor.0 + i * 2).saturating_sub(8),
                anchor.1.saturating_sub(2 + i * 5 % 6),
            );
            if x >= grid.width || !open(x, y) {
                continue;
            }
            let genome = Genome::from_rng(&mut rng);
            let phenotype = genome.decode();
            if jointed {
                let mut body = JointedBody::new(&genome, i as f64 * 0.7 - 1.0);
                body.swim_in_place(40 + i * 7);
                commands.spawn((
                    Creature,
                    body,
                    CreaturePhenotype(phenotype),
                    Transform::from_translation(to_world(x, y).extend(1.5)),
                ));
                continue;
            }
            let [r, g, b] = phenotype.color;
            commands.spawn((
                Creature,
                CreatureBodyPlan(genome.build_body_plan()),
                CreaturePhenotype(phenotype),
                Sprite {
                    color: Color::srgb(r, g, b),
                    custom_size: Some(Vec2::splat(13.0 + (i % 3) as f32 * 3.0)),
                    ..default()
                },
                Transform::from_translation(to_world(x, y).extend(0.5))
                    .with_rotation(Quat::from_rotation_z(i as f32 * 0.7 - 1.0)),
            ));
        }
        let view = Viewport {
            physical_position: UVec2::new(index as u32 % 2 * 600, index as u32 / 2 * 500),
            physical_size: UVec2::new(600, 500),
            ..default()
        };
        let scale = 0.7;
        if index == 0 {
            camera.0.viewport = Some(view);
            camera.1.translation = center.extend(camera.1.translation.z);
            if let Projection::Orthographic(o) = &mut *camera.2 {
                o.scale = scale;
            }
        } else {
            commands.spawn((
                Camera2d,
                Camera {
                    order: index as isize,
                    viewport: Some(view),
                    ..default()
                },
                Projection::Orthographic(OrthographicProjection {
                    scale,
                    ..OrthographicProjection::default_2d()
                }),
                Transform::from_translation(center.extend(0.0)),
            ));
        }
    }
}
