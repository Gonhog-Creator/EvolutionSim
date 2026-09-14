#![allow(clippy::type_complexity, clippy::too_many_arguments, dead_code)]
use std::fs;
use std::time::Instant;

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::biomes::{Biome, generate_world_biomes};
use crate::config::Settings;
use crate::state::AppState;
use crate::world::{TileKind, WorldGrid};

// ── Resources ────────────────────────────────────────────────────────────────

#[derive(Resource)]
pub struct WorldGenState {
    pub seed: u64,
    pub seed_str: String,
    pub preview_seed: u64,
    pub cursor_blink: bool,
    pub last_blink: Instant,
}

impl Default for WorldGenState {
    fn default() -> Self {
        let seed = random_seed();
        Self {
            seed,
            seed_str: seed.to_string(),
            preview_seed: u64::MAX,
            cursor_blink: true,
            last_blink: Instant::now(),
        }
    }
}

#[derive(Resource, Default)]
pub struct SaveFileList {
    pub files: Vec<SaveFileInfo>,
}

#[derive(Clone)]
pub struct SaveFileInfo {
    pub name: String,
    pub path: String,
    pub modified: std::time::SystemTime,
}

// ── Plugin ───────────────────────────────────────────────────────────────────

pub struct WorldGenPlugin;

impl Plugin for WorldGenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldGenState>()
            .init_resource::<SaveFileList>()
            .add_systems(OnEnter(AppState::LoadSave), refresh_save_file_list);
    }
}

fn biome_water_color(biome: Biome) -> (u8, u8, u8) {
    match biome {
        Biome::SunlitShallows => (40, 100, 150),
        Biome::OpenOcean => (20, 50, 90),
        Biome::KelpForest => (25, 60, 80),
        Biome::CoralReef => (35, 90, 120),
        Biome::AbyssalPlain => (10, 20, 40),
        Biome::HydrothermalVent => (15, 25, 35),
        Biome::FrozenSea => (60, 100, 130),
        Biome::SlimeBiome => (20, 30, 50),
        Biome::SaltFlats => (40, 70, 80),
        Biome::FossilCave => (50, 80, 90),
    }
}

pub fn random_seed() -> u64 {
    // Use a mix of time with bit mixing (splitmix64) to avoid common prefixes
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    let mut z = nanos ^ 0x9E37_79B9_7F4A_7C15;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_115E);
    z ^ (z >> 31)
}

pub fn create_preview_image(seed: u64, settings: &Settings) -> Image {
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let mut grid = WorldGrid::new(w, h);
    let mut rng = StdRng::seed_from_u64(seed ^ 0xB10E_5EED);
    generate_world_biomes(&mut grid, &mut rng, seed);
    let mut border_rng = StdRng::seed_from_u64(seed ^ 0x5701_4E20);
    grid.generate_stone_border(&mut border_rng);
    let mut pixels = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x, y);
            let (r, g, b) = tile_color(&tile.kind, tile.biome);
            let idx = (y * w + x) * 4;
            pixels[idx] = r;
            pixels[idx + 1] = g;
            pixels[idx + 2] = b;
            pixels[idx + 3] = 255;
        }
    }
    Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    )
}

fn tile_color(kind: &TileKind, biome: Biome) -> (u8, u8, u8) {
    match kind {
        TileKind::Air => (10, 10, 15),
        TileKind::Water => biome_water_color(biome),
        TileKind::Stone => (90, 90, 95),
        TileKind::Dirt => (80, 60, 40),
        TileKind::Sand => (200, 180, 130),
        TileKind::Coral => (220, 140, 120),
        TileKind::Ice => (180, 210, 230),
        TileKind::Basalt => (50, 45, 50),
        TileKind::Slime => (100, 160, 80),
        TileKind::Salt => (230, 230, 220),
        TileKind::Glowstone => (140, 200, 255),
        TileKind::Magma => (240, 100, 30),
        TileKind::PollutedWater => (50, 70, 40),
        TileKind::BrineWater => (70, 120, 130),
        TileKind::Insulation => (55, 50, 48),
        TileKind::HeatSource => (240, 65, 15),
        TileKind::HeatSink => (15, 115, 220),
    }
}

// ── Load Save Screen ─────────────────────────────────────────────────────────

/// Scan the `saves/` directory for `.ron` files, sorted newest-first.
pub fn scan_save_files() -> Vec<SaveFileInfo> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir("saves") {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "ron") {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();
                let path_str = path.to_string_lossy().to_string();
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                files.push(SaveFileInfo {
                    name,
                    path: path_str,
                    modified,
                });
            }
        }
        files.sort_by_key(|b| std::cmp::Reverse(b.modified));
    }
    files
}

/// Populate `SaveFileList` when entering the LoadSave state.
fn refresh_save_file_list(mut save_list: ResMut<SaveFileList>) {
    save_list.files = scan_save_files();
}

pub fn format_datetime(time: std::time::SystemTime) -> String {
    let secs = time
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let year = 1970 + (days / 365);
    let day_of_year = days % 365;
    let month = (day_of_year / 30) + 1;
    let day = (day_of_year % 30) + 1;
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        year, month, day, hours, minutes
    )
}
