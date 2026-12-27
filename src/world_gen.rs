#![allow(clippy::type_complexity, clippy::too_many_arguments, dead_code)]
use std::fs;

use bevy::prelude::*;

use crate::biomes::{Biome, generate_world_biomes};

use crate::state::AppState;
use crate::world::{TileKind, WorldGrid};

// ── Resources ────────────────────────────────────────────────────────────────

#[derive(Resource)]
pub struct WorldGenState {
    pub seed: u64,
    pub seed_str: String,
}

impl Default for WorldGenState {
    fn default() -> Self {
        let seed = random_seed();
        Self {
            seed,
            seed_str: seed.to_string(),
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
    pub bytes: u64,
    pub modified: std::time::SystemTime,
}

// ── Plugin ───────────────────────────────────────────────────────────────────

pub struct WorldGenPlugin;

impl Plugin for WorldGenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldGenState>()
            .init_resource::<crate::jointed::JointedWorld>()
            .init_resource::<crate::budget::RealEnergy>()
            .init_resource::<crate::currents::Currents>()
            .init_resource::<crate::microbes::LivingMicrobes>()
            .init_resource::<SaveFileList>()
            .add_systems(
                OnEnter(AppState::Menu),
                (
                    refresh_save_file_list,
                    |mut mode: ResMut<crate::state::TestScenarioMode>,
                     mut rule: ResMut<crate::jointed::JointedWorld>,
                     mut energy: ResMut<crate::budget::RealEnergy>,
                     mut currents: ResMut<crate::currents::Currents>,
                     mut living: ResMut<crate::microbes::LivingMicrobes>| {
                        *mode = default();
                        *rule = default();
                        *energy = default();
                        *currents = default();
                        *living = default();
                    },
                ),
            )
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

pub fn generate_basin(seed: u64, w: usize, h: usize) -> WorldGrid {
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    let mut grid = WorldGrid::new(w, h);
    let mut rng = StdRng::seed_from_u64(seed ^ 0xB10E_5EED);
    generate_world_biomes(&mut grid, &mut rng, seed);
    finish(grid, seed, false)
}

/// What kind of place a new ocean is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub enum Map {
    /// Ten habitats in chambers of rock.
    #[default]
    Chambers,
    /// One large open sea, with other waters behind rock.
    FirstSea(crate::first_sea::Shape),
}

impl Map {
    /// Tiles across for a map this many tiles high.
    pub fn width(self, height: usize) -> usize {
        match self {
            Map::Chambers => height,
            Map::FirstSea(_) => height * 4 / 3,
        }
    }

    pub fn generate(self, seed: u64, w: usize, h: usize) -> WorldGrid {
        match self {
            Map::Chambers => generate_basin(seed, w, h),
            Map::FirstSea(shape) => {
                let mut grid = WorldGrid::new(w, h);
                crate::first_sea::generate(&mut grid, shape, seed);
                finish(grid, seed, true)
            }
        }
    }
}

fn finish(mut grid: WorldGrid, seed: u64, open_sea: bool) -> WorldGrid {
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    let mut border_rng = StdRng::seed_from_u64(seed ^ 0x5701_4E20);
    grid.generate_stone_border(&mut border_rng);
    if open_sea {
        // The border can cut slivers off a water at the edge.
        crate::first_sea::fill_puddles(&mut grid);
    }
    grid.detect_plant_zones();
    grid.detect_stalactite_zones();
    grid
}

pub(crate) fn tile_color(kind: &TileKind, biome: Biome) -> (u8, u8, u8) {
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
            if path.is_file() && path.extension().is_some_and(|ext| ext == "ron") {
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
                    bytes: entry.metadata().map_or(0, |m| m.len()),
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
    // Gregorian 400-year cycles, with March at the start of each year.
    let z = days + 719468;
    let era = z / 146097;
    let d = z % 146097;
    let y = (d - d / 1460 + d / 36524 - d / 146096) / 365;
    let doy = d - (365 * y + y / 4 - y / 100);
    let m = (5 * doy + 2) / 153;
    let day = doy - (153 * m + 2) / 5 + 1;
    let month = (m + 2) % 12 + 1;
    let year = era * 400 + y + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}  {hours:02}:{minutes:02} UTC")
}

#[test]
fn archive_dates_include_leap_days() {
    use std::time::{Duration, SystemTime};
    assert_eq!(
        format_datetime(SystemTime::UNIX_EPOCH),
        "1970-01-01  00:00 UTC"
    );
    assert_eq!(
        format_datetime(SystemTime::UNIX_EPOCH + Duration::from_secs(1709164800)),
        "2024-02-29  00:00 UTC"
    );
}
