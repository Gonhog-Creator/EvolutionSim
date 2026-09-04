use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use evolution_sim::components::{FoodTextures, PlantSpecies, PlantTextures};
use evolution_sim::config::Settings;
use evolution_sim::plants::{spawn_plant_preview, RngWrapper};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::fs;

fn main() {
    fs::create_dir_all("test_output").expect("create test_output dir");

    let settings = Settings::default();

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Plant Preview".into(),
                resolution: (1920, 1080).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.02, 0.05, 0.10)))
        .insert_resource(settings.clone())
        .add_systems(Startup, (load_assets, spawn_plants).chain())
        .add_systems(Update, capture_and_exit)
        .run();
}

fn load_assets(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.insert_resource(FoodTextures {
        plant: asset_server.load("foods/plant_food.png"),
        meat: asset_server.load("foods/meat_food.png"),
    });
    commands.insert_resource(PlantTextures {
        stem: asset_server.load("plants/stem_texture.png"),
        base: asset_server.load("plants/base_block.png"),
        leaf: asset_server.load("plants/leaf.png"),
        kelp_leaf: asset_server.load("plants/kelp_leaf.png"),
        glowfern_frond: asset_server.load("plants/glowfern_frond.png"),
        tubeworm_tentacle: asset_server.load("plants/tubeworm_tentacle.png"),
        stalactite_tip: asset_server.load("plants/stalactite_tip.png"),
    });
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
    let tile_h =
        settings.simulation.world_height / settings.simulation.world_tiles_height as f32;

    let species_list = [
        PlantSpecies::Kelp,
        PlantSpecies::Glowfern,
        PlantSpecies::Tubeworm,
        PlantSpecies::Stalactite,
    ];

    let spacing = tile_w * 10.0;
    let start_x = -spacing * 1.5;

    for (i, &species) in species_list.iter().enumerate() {
        let pos = Vec2::new(start_x + i as f32 * spacing, tile_h * 2.0);
        let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(42 + i as u64));
        spawn_plant_preview(
            &mut commands,
            species,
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

fn capture_and_exit(
    mut commands: Commands,
    mut frame: Local<usize>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    if *frame == 60 {
        info!("Capturing screenshot to test_output/plants.png");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("test_output/plants.png"));
    }
    if *frame > 120 {
        exit.write(AppExit::Success);
    }
}
