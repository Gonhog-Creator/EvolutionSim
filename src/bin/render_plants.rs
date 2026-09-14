use bevy::prelude::*;
use evolution_sim::components::{FoodTextures, PlantSpecies, PlantTextures};
use evolution_sim::config::Settings;
use evolution_sim::plants::{PreviewGrowthStage, RngWrapper, spawn_plant_preview};
use evolution_sim::preview::{capture_after, preview_app};
use rand::SeedableRng;
use rand::rngs::StdRng;

fn main() {
    let settings = Settings::default();
    let mut app = preview_app("Plant Preview", 1920, 1080, Color::srgb(0.02, 0.05, 0.10));
    app.insert_resource(settings)
        .insert_resource(capture_after(5, "test_output/plants.png"))
        .add_systems(Startup, spawn_plants)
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

    let spacing_x = tile_w * 10.0;
    let spacing_y = tile_h * 8.0;
    let start_x = -spacing_x * 1.5;

    for (species_index, &species) in species_list.iter().enumerate() {
        let seed = 42 + species_index as u64;
        let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(seed));
        for (genome_index, stage) in [
            PreviewGrowthStage::Seedling,
            PreviewGrowthStage::Half,
            PreviewGrowthStage::Mature,
        ]
        .into_iter()
        .enumerate()
        {
            let pos = Vec2::new(
                start_x + species_index as f32 * spacing_x,
                tile_h * 8.0 - genome_index as f32 * spacing_y,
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
