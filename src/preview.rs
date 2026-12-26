use crate::components::{CreaturePartTextures, CreatureTextures, FoodTextures, PlantTextures};
use crate::world::TileKind;
use crate::world_mesh::{
    TEXTURED_TILE_KINDS, tile_corner_texture_path, tile_edge_texture_path, tile_texture_paths,
};
use bevy::app::AppExit;
use bevy::image::ImageLoaderSettings;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Resource, Clone, Default)]
pub struct PreviewTileTextures {
    pub by_kind: HashMap<TileKind, Vec<Handle<Image>>>,
    pub edges: HashMap<TileKind, Handle<Image>>,
    pub corners: HashMap<TileKind, Handle<Image>>,
}

#[derive(Resource)]
pub struct PreviewCapture {
    frame: usize,
    capture_frame: usize,
    path: PathBuf,
    captured: bool,
}

pub fn preview_app(title: impl Into<String>, width: u32, height: u32, clear: Color) -> App {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: title.into(),
            resolution: WindowResolution::new(width, height),
            present_mode: if std::env::var_os("PREVIEW_UNCAPPED").is_some() {
                bevy::window::PresentMode::AutoNoVsync
            } else {
                default()
            },
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(clear))
    .add_plugins(bevy::sprite_render::Material2dPlugin::<
        crate::world_mesh::TerrainMaterial,
    >::default())
    .add_plugins(crate::lighting::EntityLightPlugin)
    .add_systems(PreStartup, load_preview_assets)
    .add_systems(
        Update,
        (capture_preview, crate::world_mesh::update_terrain_light),
    );
    app
}

pub fn capture_after(frames: usize, path: impl AsRef<Path>) -> PreviewCapture {
    let path = path.as_ref().to_owned();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create preview output directory");
    }
    PreviewCapture {
        frame: 0,
        capture_frame: frames,
        path,
        captured: false,
    }
}

fn load_preview_assets(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.insert_resource(FoodTextures {
        plant: asset_server.load("foods/plant_food.png"),
        meat: asset_server.load("foods/meat_food.png"),
        meat_decay: [
            asset_server.load("foods/meat_food.png"),
            asset_server.load("foods/meat_decay_1.png"),
            asset_server.load("foods/meat_decay_2.png"),
            asset_server.load("foods/meat_decay_3.png"),
        ],
        spore: asset_server.load("foods/spore.png"),
    });
    commands.insert_resource(CreatureTextures {
        body: asset_server.load("creatures/creature_body.png"),
        segment: asset_server.load("creatures/segment.png"),
        tail: asset_server.load("creatures/tail.png"),
        fin: asset_server.load("creatures/fin.png"),
        microbe: asset_server.load("creatures/microbe_base.png"),
        microbe_phototroph: asset_server.load("foods/microbe_phototroph.png"),
        microbe_chemotroph: asset_server.load("foods/microbe_chemotroph.png"),
    });
    commands.insert_resource(CreaturePartTextures {
        bodies: [
            asset_server.load("creatures/parts/body_round.png"),
            asset_server.load("creatures/parts/body_streamlined.png"),
            asset_server.load("creatures/parts/body_flat.png"),
            asset_server.load("creatures/parts/body_long.png"),
        ],
        segments: [
            asset_server.load("creatures/parts/segment_round.png"),
            asset_server.load("creatures/parts/segment_armored.png"),
            asset_server.load("creatures/parts/segment_soft.png"),
        ],
        tails: [
            asset_server.load("creatures/parts/tail_paddle.png"),
            asset_server.load("creatures/parts/tail_forked.png"),
            asset_server.load("creatures/parts/tail_whip.png"),
            asset_server.load("creatures/parts/tail_fan.png"),
        ],
        fins: [
            asset_server.load("creatures/parts/fin_round.png"),
            asset_server.load("creatures/parts/fin_pointed.png"),
            asset_server.load("creatures/parts/fin_frill.png"),
        ],
        eye_sclera: asset_server.load("creatures/parts/eye_sclera.png"),
        eye_iris: asset_server.load("creatures/parts/eye_iris.png"),
        mouths: [
            asset_server.load("creatures/parts/mouth_grazer.png"),
            asset_server.load("creatures/parts/mouth_omnivore.png"),
            asset_server.load("creatures/parts/mouth_carnivore.png"),
        ],
        gland: asset_server.load("creatures/parts/gland.png"),
        glow_spot: asset_server.load("creatures/parts/glow_spot.png"),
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

    let by_kind = TEXTURED_TILE_KINDS
        .into_iter()
        .map(|kind| {
            let handles = tile_texture_paths(kind)
                .iter()
                .map(|path| {
                    asset_server.load_with_settings::<Image, ImageLoaderSettings>(
                        *path,
                        |settings| {
                            settings
                                .sampler
                                .get_or_init_descriptor()
                                .set_address_mode(bevy::image::ImageAddressMode::Repeat);
                        },
                    )
                })
                .collect();
            (kind, handles)
        })
        .collect();
    let edges = TEXTURED_TILE_KINDS
        .into_iter()
        .map(|kind| (kind, asset_server.load(tile_edge_texture_path(kind))))
        .collect();
    let corners = TEXTURED_TILE_KINDS
        .into_iter()
        .map(|kind| (kind, asset_server.load(tile_corner_texture_path(kind))))
        .collect();
    commands.insert_resource(PreviewTileTextures {
        by_kind,
        edges,
        corners,
    });
}

pub fn capture_preview(
    mut commands: Commands,
    time: Res<Time<Real>>,
    capture: Option<ResMut<PreviewCapture>>,
) {
    let Some(mut capture) = capture else {
        return;
    };
    capture.frame += 1;
    // Uncapped frames can finish before a cold shader pipeline has compiled.
    if !capture.captured && capture.frame >= capture.capture_frame && time.elapsed_secs() >= 3.0 {
        if std::env::var_os("PREVIEW_UNCAPPED").is_some() {
            let mean = time.elapsed_secs() * 1000.0 / capture.frame as f32;
            println!("mean frame including startup: {mean:.3} ms");
        }
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_preview_and_exit);
        capture.captured = true;
    }
}

fn save_preview_and_exit(
    screenshot: On<ScreenshotCaptured>,
    capture: Res<PreviewCapture>,
    mut exit: MessageWriter<AppExit>,
) {
    match screenshot.image.clone().try_into_dynamic() {
        Ok(image) => match image.to_rgb8().save(&capture.path) {
            Ok(()) => {
                info!("Screenshot saved to {}", capture.path.display());
                exit.write(AppExit::Success);
            }
            Err(error) => {
                error!("Cannot save screenshot, IO error: {error}");
                exit.write(AppExit::error());
            }
        },
        Err(error) => {
            error!("Cannot save screenshot, screen format cannot be understood: {error}");
            exit.write(AppExit::error());
        }
    }
}
