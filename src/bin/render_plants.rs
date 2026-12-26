use bevy::prelude::*;
use evolution_sim::components::{FoodBud, Plant, PlantBase, Position, StemSegment};
use evolution_sim::components::{FoodTextures, PlantSpecies, PlantTextures};
use evolution_sim::config::Settings;
use evolution_sim::plants::{PreviewGrowthStage, RngWrapper, spawn_plant_preview};
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::world_mesh::TerrainMaps;
use rand::SeedableRng;
use rand::rngs::StdRng;

fn main() {
    let settings = Settings::default();
    let mut app = preview_app("Plant Preview", 1920, 1080, Color::srgb(0.02, 0.05, 0.10));
    let light = TerrainMaps::even(&mut app.world_mut().resource_mut::<Assets<Image>>());
    app.insert_resource(settings)
        .insert_resource(light)
        .insert_resource(capture_after(50, "test_output/plants.png"))
        .add_systems(Update, evolution_sim::plants::dress_stems)
        .add_systems(Startup, (spawn_plants, frame_plants).chain())
        .run();
}

fn spawn_plants(
    mut commands: Commands,
    settings: Res<Settings>,
    food_textures: Res<FoodTextures>,
    plant_textures: Res<PlantTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let tile_w = settings.simulation.world_width / settings.simulation.world_tiles_width as f32;
    let tile_h = settings.simulation.world_height / settings.simulation.world_tiles_height as f32;

    let species_list = [
        PlantSpecies::Kelp,
        PlantSpecies::Glowfern,
        PlantSpecies::Tubeworm,
        PlantSpecies::Stalactite,
    ];

    let spacing_x = 450.0;
    let spacing_y = 335.0;
    let start_x = -spacing_x * 1.5;

    for (species_index, &species) in species_list.iter().enumerate() {
        let seed = [47_u64, 43, 44, 45][species_index];

        for (genome_index, stage) in [
            PreviewGrowthStage::Seedling,
            PreviewGrowthStage::Half,
            PreviewGrowthStage::Mature,
        ]
        .into_iter()
        .enumerate()
        {
            let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(seed));
            let pos = Vec2::new(
                start_x + species_index as f32 * spacing_x,
                335.0 - genome_index as f32 * spacing_y,
            );
            spawn_plant_preview(
                &mut commands,
                species,
                stage,
                pos,
                tile_w,
                tile_h,
                &mut rng,
                &food_textures,
                Some(&plant_textures),
                &mut meshes,
                &mut materials,
            );
        }
    }
}

// Use one scale per genotype so that seedling and adult remain comparable.
type FramePartsData = (
    &'static mut Transform,
    Option<&'static PlantBase>,
    Option<&'static StemSegment>,
    Option<&'static FoodBud>,
);

fn frame_plants(roots: Query<(Entity, &Position), With<Plant>>, mut parts: Query<FramePartsData>) {
    for (root, pos) in &roots {
        let center = pos.0;
        let mut extent = Vec2::splat(14.);
        for (tr, _, stem, _) in &parts {
            if let Some(stem) = stem
                && let Ok((_, owner)) = roots.get(stem.plant)
                && owner.0.x == center.x
            {
                extent = extent.max(
                    (tr.translation.truncate() - owner.0).abs() + Vec2::splat(stem.length * 0.6),
                );
            }
        }
        let scale = (185. / extent.x).min(205. / extent.y).min(4.);
        let offset = if center.x > 500. { 70. } else { -70. };
        for (mut tr, base, stem, bud) in &mut parts {
            if base
                .map(|b| b.0)
                .or_else(|| stem.map(|s| s.plant))
                .or_else(|| bud.and_then(|b| b.plant))
                == Some(root)
            {
                let xy = center + Vec2::Y * offset + (tr.translation.truncate() - center) * scale;
                tr.translation.x = xy.x;
                tr.translation.y = xy.y;
                tr.scale.x *= scale;
                tr.scale.y *= scale;
            }
        }
    }
}
