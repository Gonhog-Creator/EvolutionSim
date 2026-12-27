//! Multi-biome world generation, inspired by Oxygen Not Included.
//!
//! Each biome is a region with its own dominant solid material(s), ambient
//! fluid (water, brine, polluted water, magma), temperature range, oxygen
//! baseline, and characteristic plants/features.
//!
//! Generation pipeline (`generate_world_biomes`):
//!   1. Voronoi-style biome map: drop strategic seeds, assign each tile the
//!      biome of its nearest seed (with a touch of per-tile noise for organic
//!      boundaries).
//!   2. Apply ambient: fluid kind, base temperature, oxygen baseline.
//!   3. Place biome solids: clumps of biome-specific floor materials.
//!   4. Place features: magma pockets, hot/cold vents, nutrient seeps.
//!   5. Mark `BIOME_PLANT_ZONE` flags on fluid tiles adjacent to a solid.

use bevy::prelude::*;
use rand::RngExt;
use rand::SeedableRng;
use rand::rngs::StdRng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

use crate::components::PlantSpecies;
use crate::world::{TileKind, WorldGrid, do_saturation, flags};

/// All biome variants in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[allow(clippy::enum_variant_names)]
pub enum Biome {
    /// Top of the map: bright, warm water with sandy/coral floor.
    SunlitShallows,
    /// Default mid-water filler biome.
    #[default]
    OpenOcean,
    /// Cool, oxygen-rich water with dirt floor and dense kelp.
    KelpForest,
    /// Warm, biodiverse coral pillars and sandy reef floor.
    CoralReef,
    /// Hot deep biome with basalt walls and magma pockets.
    HydrothermalVent,
    /// Cold dark deep biome with stone and bioluminescent glowstone.
    AbyssalPlain,
    /// Freezing water with ice walls and brine pools.
    FrozenSea,
    /// Toxic biome with slime tiles and polluted water.
    SlimeBiome,
    /// Briny biome with salt walls and dense brine.
    SaltFlats,
    /// Stone-bounded cave biome with stalactites and ancient ruins.
    FossilCave,
}

impl Biome {
    /// Iterate every biome variant.
    #[allow(dead_code)]
    pub const ALL: [Biome; 10] = [
        Biome::SunlitShallows,
        Biome::OpenOcean,
        Biome::KelpForest,
        Biome::CoralReef,
        Biome::HydrothermalVent,
        Biome::AbyssalPlain,
        Biome::FrozenSea,
        Biome::SlimeBiome,
        Biome::SaltFlats,
        Biome::FossilCave,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Biome::SunlitShallows => "Sunlit Shallows",
            Biome::OpenOcean => "Open Ocean",
            Biome::KelpForest => "Kelp Forest",
            Biome::CoralReef => "Coral Reef",
            Biome::HydrothermalVent => "Hydrothermal Vent",
            Biome::AbyssalPlain => "Abyssal Plain",
            Biome::FrozenSea => "Frozen Sea",
            Biome::SlimeBiome => "Slime Biome",
            Biome::SaltFlats => "Salt Flats",
            Biome::FossilCave => "Fossil Cave",
        }
    }

    /// Default ambient fluid that fills empty (non-solid) tiles in this biome.
    pub fn fluid_kind(self) -> TileKind {
        match self {
            Biome::SunlitShallows
            | Biome::OpenOcean
            | Biome::KelpForest
            | Biome::CoralReef
            | Biome::AbyssalPlain
            | Biome::FossilCave
            | Biome::HydrothermalVent => TileKind::Water,
            Biome::FrozenSea => TileKind::BrineWater,
            Biome::SlimeBiome => TileKind::PollutedWater,
            Biome::SaltFlats => TileKind::BrineWater,
        }
    }

    /// `(temp_at_top_of_map, temp_at_bottom_of_map)` for this biome.
    /// Temperature inside a tile is interpolated by global y.
    pub fn ambient_temp(self) -> (f32, f32) {
        match self {
            Biome::SunlitShallows => (24.0, 22.0),
            Biome::OpenOcean => (12.0, 8.0),
            Biome::KelpForest => (14.0, 11.0),
            Biome::CoralReef => (26.0, 24.0),
            Biome::HydrothermalVent => (35.0, 55.0),
            Biome::AbyssalPlain => (3.0, 1.0),
            Biome::FrozenSea => (-1.5, 0.5),
            Biome::SlimeBiome => (18.0, 22.0),
            Biome::SaltFlats => (10.0, 8.0),
            Biome::FossilCave => (6.0, 4.0),
        }
    }

    /// Multiplier on dissolved-oxygen saturation. < 1.0 means oxygen-poor.
    pub fn oxygen_factor(self) -> f32 {
        match self {
            Biome::SunlitShallows => 1.20,
            Biome::OpenOcean => 1.00,
            Biome::KelpForest => 1.15,
            Biome::CoralReef => 1.10,
            Biome::HydrothermalVent => 0.40,
            Biome::AbyssalPlain => 0.60,
            Biome::FrozenSea => 1.05,
            Biome::SlimeBiome => 0.30,
            Biome::SaltFlats => 0.70,
            Biome::FossilCave => 0.80,
        }
    }

    /// Baseline CO2 concentration in mg/L. Higher in oxygen-poor biomes.
    pub fn co2_baseline(self) -> f32 {
        match self {
            Biome::SunlitShallows => 0.4,
            Biome::OpenOcean => 0.5,
            Biome::KelpForest => 0.45,
            Biome::CoralReef => 0.4,
            Biome::HydrothermalVent => 1.2,
            Biome::AbyssalPlain => 0.8,
            Biome::FrozenSea => 0.5,
            Biome::SlimeBiome => 1.5,
            Biome::SaltFlats => 0.7,
            Biome::FossilCave => 0.9,
        }
    }

    pub fn initial_nutrients(self) -> f32 {
        match self {
            Biome::SunlitShallows => 0.12,
            Biome::CoralReef => 0.10,
            Biome::KelpForest => 0.18,
            Biome::OpenOcean => 0.04,
            Biome::HydrothermalVent => 0.35,
            Biome::AbyssalPlain => 0.02,
            Biome::FrozenSea => 0.03,
            Biome::SlimeBiome => 0.45,
            Biome::SaltFlats => 0.08,
            Biome::FossilCave => 0.32,
        }
    }

    pub fn nutrient_regen(self) -> f32 {
        match self {
            Biome::SunlitShallows => 0.0008,
            Biome::CoralReef => 0.0006,
            Biome::KelpForest => 0.0015,
            Biome::OpenOcean => 0.0002,
            Biome::HydrothermalVent => 0.001,
            Biome::AbyssalPlain => 0.0001,
            Biome::FrozenSea => 0.0002,
            Biome::SlimeBiome => 0.002,
            Biome::SaltFlats => 0.0003,
            Biome::FossilCave => 0.0012,
        }
    }

    pub fn h2s_baseline(self) -> f32 {
        match self {
            Biome::HydrothermalVent => 0.6,
            Biome::SlimeBiome => 0.08,
            _ => 0.0,
        }
    }

    pub fn ch4_baseline(self) -> f32 {
        match self {
            Biome::FossilCave => 0.25,
            Biome::AbyssalPlain => 0.08,
            _ => 0.0,
        }
    }

    /// Solid materials that may appear inside this biome (random pick per clump).
    pub fn floor_tiles(self) -> &'static [TileKind] {
        match self {
            Biome::SunlitShallows => &[TileKind::Sand, TileKind::Sand, TileKind::Coral],
            Biome::OpenOcean => &[TileKind::Sand, TileKind::Stone],
            Biome::KelpForest => &[TileKind::Dirt, TileKind::Dirt, TileKind::Sand],
            Biome::CoralReef => &[TileKind::Coral, TileKind::Coral, TileKind::Sand],
            Biome::HydrothermalVent => &[TileKind::Basalt, TileKind::Basalt, TileKind::Stone],
            Biome::AbyssalPlain => &[TileKind::Stone, TileKind::Stone, TileKind::Glowstone],
            Biome::FrozenSea => &[TileKind::Ice, TileKind::Ice, TileKind::Stone],
            Biome::SlimeBiome => &[TileKind::Slime, TileKind::Slime, TileKind::Dirt],
            Biome::SaltFlats => &[TileKind::Salt, TileKind::Salt, TileKind::Stone],
            Biome::FossilCave => &[TileKind::Stone, TileKind::Stone, TileKind::Dirt],
        }
    }

    /// Solid materials used for the geode rim and interior clumps, excluding
    /// Stone. Stone is reserved for the insulation/abyssalite borders.
    pub fn wall_tiles(self) -> Vec<TileKind> {
        self.floor_tiles()
            .iter()
            .copied()
            .filter(|k| *k != TileKind::Stone)
            .collect()
    }

    /// Geode wall thickness: (min, max) tiles of solid material that should
    /// cling to the biome boundary. The actual thickness is varied smoothly
    /// with noise so the rim is organic but still contiguous. Most biomes now
    /// produce 4-7 tile thick sections (roughly the original target).
    pub fn geode_thickness(self) -> (i32, i32) {
        match self {
            Biome::SunlitShallows => (3, 5),
            Biome::OpenOcean => (2, 3),
            Biome::KelpForest => (4, 6),
            Biome::CoralReef => (5, 7),
            Biome::HydrothermalVent => (5, 7),
            Biome::AbyssalPlain => (4, 6),
            Biome::FrozenSea => (5, 7),
            Biome::SlimeBiome => (4, 6),
            Biome::SaltFlats => (5, 7),
            Biome::FossilCave => (4, 6),
        }
    }

    /// Approximate fraction of tiles in this biome that should be solid.
    pub fn solid_density(self) -> f32 {
        match self {
            Biome::SunlitShallows => 0.06,
            Biome::OpenOcean => 0.03,
            Biome::KelpForest => 0.16,
            Biome::CoralReef => 0.20,
            Biome::HydrothermalVent => 0.18,
            Biome::AbyssalPlain => 0.12,
            Biome::FrozenSea => 0.22,
            Biome::SlimeBiome => 0.18,
            Biome::SaltFlats => 0.25,
            Biome::FossilCave => 0.14,
        }
    }

    /// Plant species native to this biome (sampled with replacement when spawning).
    pub fn plants(self) -> &'static [PlantSpecies] {
        match self {
            Biome::SunlitShallows => &[PlantSpecies::Kelp, PlantSpecies::Kelp],
            Biome::OpenOcean => &[PlantSpecies::Kelp, PlantSpecies::Kelp],
            Biome::KelpForest => &[
                PlantSpecies::Kelp,
                PlantSpecies::Kelp,
                PlantSpecies::Glowfern,
            ],
            Biome::CoralReef => &[
                PlantSpecies::Kelp,
                PlantSpecies::Kelp,
                PlantSpecies::Glowfern,
            ],
            Biome::HydrothermalVent => &[
                PlantSpecies::Tubeworm,
                PlantSpecies::Tubeworm,
                PlantSpecies::Kelp,
            ],
            Biome::AbyssalPlain => &[
                PlantSpecies::Glowfern,
                PlantSpecies::Stalactite,
                PlantSpecies::Kelp,
            ],
            Biome::FrozenSea => &[PlantSpecies::Kelp, PlantSpecies::Glowfern],
            Biome::SlimeBiome => &[PlantSpecies::Kelp, PlantSpecies::Glowfern],
            Biome::SaltFlats => &[PlantSpecies::Kelp, PlantSpecies::Glowfern],
            Biome::FossilCave => &[
                PlantSpecies::Stalactite,
                PlantSpecies::Stalactite,
                PlantSpecies::Glowfern,
                PlantSpecies::Kelp,
            ],
        }
    }

    /// Per-tile probability of placing a plant in this biome's PLANT_ZONE tiles.
    /// Lowered from earlier values to create patchier cover and real food deserts.
    pub fn plant_density(self) -> f32 {
        match self {
            Biome::SunlitShallows => 0.04,
            Biome::OpenOcean => 0.015,
            Biome::KelpForest => 0.07,
            Biome::CoralReef => 0.08,
            Biome::HydrothermalVent => 0.05,
            Biome::AbyssalPlain => 0.025,
            Biome::FrozenSea => 0.025,
            Biome::SlimeBiome => 0.05,
            Biome::SaltFlats => 0.025,
            Biome::FossilCave => 0.05,
        }
    }

    /// Water tint color for this biome. Currently unused by the renderer
    /// after removing opaque per-biome water blobs; retained for future
    /// terrain-aware depth shading (P3-4).
    #[allow(dead_code)]
    pub fn water_tint(self) -> Color {
        match self {
            Biome::SunlitShallows => Color::srgb(0.18, 0.45, 0.62),
            Biome::OpenOcean => Color::srgb(0.10, 0.28, 0.45),
            Biome::KelpForest => Color::srgb(0.10, 0.32, 0.34),
            Biome::CoralReef => Color::srgb(0.20, 0.50, 0.55),
            Biome::HydrothermalVent => Color::srgb(0.22, 0.18, 0.18),
            Biome::AbyssalPlain => Color::srgb(0.04, 0.10, 0.18),
            Biome::FrozenSea => Color::srgb(0.42, 0.62, 0.72),
            Biome::SlimeBiome => Color::srgb(0.22, 0.32, 0.18),
            Biome::SaltFlats => Color::srgb(0.32, 0.48, 0.50),
            Biome::FossilCave => Color::srgb(0.10, 0.18, 0.22),
        }
    }

    /// Solid color for the biome label / overlay UI.
    #[allow(dead_code)]
    pub fn label_color(self) -> Color {
        match self {
            Biome::SunlitShallows => Color::srgb(0.95, 0.85, 0.50),
            Biome::OpenOcean => Color::srgb(0.40, 0.60, 0.85),
            Biome::KelpForest => Color::srgb(0.30, 0.65, 0.35),
            Biome::CoralReef => Color::srgb(0.95, 0.55, 0.65),
            Biome::HydrothermalVent => Color::srgb(0.95, 0.40, 0.20),
            Biome::AbyssalPlain => Color::srgb(0.40, 0.40, 0.65),
            Biome::FrozenSea => Color::srgb(0.70, 0.85, 0.95),
            Biome::SlimeBiome => Color::srgb(0.55, 0.75, 0.25),
            Biome::SaltFlats => Color::srgb(0.85, 0.85, 0.75),
            Biome::FossilCave => Color::srgb(0.65, 0.55, 0.45),
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Voronoi-style seed layout  (3-4 large biomes per world)
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct BiomeSeed {
    /// Normalized x in [0, 1].
    nx: f32,
    /// Normalized y in [0, 1] (0 = top of map = surface).
    ny: f32,
    biome: Biome,
    /// Distance bias subtracted from this seed's distance. Higher = larger region.
    weight: f32,
    /// Horizontal stretch factor.  >1 = wide oval, <1 = tall oval.
    stretch_x: f32,
    /// Vertical stretch factor.
    stretch_y: f32,
    /// Rotation angle (radians) for the oval orientation.
    angle: f32,
    min_y: f32,
    max_y: f32,
}

/// Build a depth-ordered ecology with two guaranteed origin zones: a bright
/// phototrophic shelf and deep hydrothermal valleys for chemotrophs.
fn build_seeds(rng: &mut StdRng) -> Vec<BiomeSeed> {
    let mut create = |nx: f32,
                      ny: f32,
                      biome: Biome,
                      weight: f32,
                      stretch_x: f32,
                      stretch_y: f32,
                      min_y: f32,
                      max_y: f32| BiomeSeed {
        nx: (nx + rng.random_range(-0.025..0.025)).clamp(0.04, 0.96),
        ny: (ny + rng.random_range(-0.015..0.015)).clamp(0.04, 0.96),
        biome,
        weight,
        stretch_x,
        stretch_y,
        angle: rng.random_range(-0.16..0.16),
        min_y,
        max_y,
    };

    vec![
        create(
            0.22,
            0.16,
            Biome::SunlitShallows,
            0.12,
            2.2,
            0.65,
            0.0,
            0.34,
        ),
        create(0.76, 0.20, Biome::CoralReef, 0.10, 1.55, 0.70, 0.07, 0.40),
        create(0.48, 0.34, Biome::KelpForest, 0.07, 1.25, 0.85, 0.18, 0.52),
        create(0.50, 0.49, Biome::OpenOcean, 0.08, 1.8, 0.85, 0.28, 0.68),
        create(0.12, 0.52, Biome::FrozenSea, 0.03, 0.75, 0.90, 0.38, 0.70),
        create(0.88, 0.54, Biome::SlimeBiome, 0.04, 0.75, 0.90, 0.38, 0.72),
        create(0.18, 0.69, Biome::SaltFlats, 0.05, 0.90, 0.82, 0.54, 0.84),
        create(0.80, 0.70, Biome::FossilCave, 0.05, 0.95, 0.82, 0.54, 0.86),
        create(
            0.34,
            0.84,
            Biome::HydrothermalVent,
            0.11,
            1.25,
            0.58,
            0.68,
            1.0,
        ),
        create(
            0.72,
            0.87,
            Biome::HydrothermalVent,
            0.11,
            1.35,
            0.55,
            0.70,
            1.0,
        ),
        create(0.51, 0.96, Biome::AbyssalPlain, 0.13, 2.1, 0.52, 0.76, 1.0),
    ]
}

/// Quick deterministic 2D hash → float in [0, 1).
fn hash_noise(x: i32, y: i32, seed: u64) -> f32 {
    let mut h = (x as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((y as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(seed);
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    (h as f64 / u64::MAX as f64) as f32
}

// ────────────────────────────────────────────────────────────────────────────
// Generation pipeline
// ────────────────────────────────────────────────────────────────────────────

/// Top-level: generate the entire biome layer of the world.
pub fn generate_world_biomes(grid: &mut WorldGrid, rng: &mut StdRng, seed: u64) {
    assign_biomes(grid, rng, seed);
    smooth_biome_boundaries(grid);
    smooth_biome_boundaries(grid);
    place_insulation_borders(grid, rng);
    apply_biome_ambient(grid);
    place_biome_solids(grid, rng, seed);
    place_oval_blobs(grid, rng);
    place_biome_features(grid, rng, seed);
    open_kelp_forest(grid, seed);
    mark_biome_plant_zones(grid);

    // Bottom smoothing: ensure the bottom 2 rows are uniformly Stone
    // so biome solids/features don't create a spotty edge.
    let w = grid.width;
    let h = grid.height;
    for y in (h.saturating_sub(2))..h {
        for x in 0..w {
            let tile = grid.tile_mut(x, y);
            tile.kind = TileKind::Stone;
            tile.terrain_flags = flags::OBSTACLE;
            tile.nutrients = 0.0;
            tile.nutrient_regen = 0.0;
            tile.heat_source = 0.0;
            tile.temperature = 0.0;
        }
    }
}

/// Assign every tile a biome via Voronoi-with-noise nearest-seed search.
/// Uses anisotropic (stretched) distance so regions can be oval.
fn assign_biomes(grid: &mut WorldGrid, rng: &mut StdRng, seed: u64) {
    let seeds = build_seeds(rng);
    let w = grid.width;
    let h = grid.height;
    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;

    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 + 0.5) * inv_w;
            let ny = (y as f32 + 0.5) * inv_h;

            // Small position perturbation → smoother boundaries with organic waviness.
            let jitter_x = (hash_noise(x as i32, y as i32, seed) - 0.5) * 0.04;
            let jitter_y = (hash_noise(x as i32, y as i32, seed.wrapping_add(7)) - 0.5) * 0.04;
            let nx_p = nx + jitter_x;
            let ny_p = ny + jitter_y;

            let mut best_dist = f32::INFINITY;
            let mut best_biome = Biome::OpenOcean;
            for s in &seeds {
                let dx = nx_p - s.nx;
                let dy = ny_p - s.ny;
                // Rotate point into the seed's local frame, then stretch.
                let cos_a = s.angle.cos();
                let sin_a = s.angle.sin();
                let lx = cos_a * dx + sin_a * dy;
                let ly = -sin_a * dx + cos_a * dy;
                let depth_distance = if ny_p < s.min_y {
                    s.min_y - ny_p
                } else if ny_p > s.max_y {
                    ny_p - s.max_y
                } else {
                    0.0
                };
                let d = ((lx / s.stretch_x).powi(2) + (ly / s.stretch_y).powi(2)).sqrt() - s.weight
                    + depth_distance * 4.0;
                if d < best_dist {
                    best_dist = d;
                    best_biome = s.biome;
                }
            }
            grid.tile_mut(x, y).biome = best_biome;
        }
    }
}

/// Smooth biome boundaries by majority-vote: any tile surrounded by
/// mostly a different biome flips to that biome.  This rounds off small
/// fingers and pockets, greatly reducing total boundary length.
fn smooth_biome_boundaries(grid: &mut WorldGrid) {
    let w = grid.width as i32;
    let h = grid.height as i32;
    let mut changes = Vec::new();

    for y in 0..h {
        for x in 0..w {
            let current = grid.tile(x as usize, y as usize).biome;
            let mut counts: HashMap<Biome, usize> = HashMap::new();
            for (dx, dy) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                let nx = x + dx;
                let ny = y + dy;
                if nx >= 0 && nx < w && ny >= 0 && ny < h {
                    let b = grid.tile(nx as usize, ny as usize).biome;
                    *counts.entry(b).or_insert(0) += 1;
                }
            }
            // If a different biome has a strict majority (>= 5 of 8), flip.
            if let Some((&best, &cnt)) = counts.iter().max_by_key(|&(_, c)| c)
                && best != current
                && cnt >= 5
            {
                changes.push((x as usize, y as usize, best));
            }
        }
    }

    for (x, y, biome) in changes {
        grid.tile_mut(x, y).biome = biome;
    }
}

/// Place a thin stone border along biome boundaries.
/// Tiles that directly touch a different biome are converted to Stone,
/// creating a ~2-tile visible separator (one tile from each side).
fn place_insulation_borders(grid: &mut WorldGrid, _rng: &mut StdRng) {
    let w = grid.width as i32;
    let h = grid.height as i32;
    // Convert every tile that directly touches a different biome into Stone.
    // This creates a solid ~2-tile thick border (1 tile from each side of the
    // boundary).  Diagonal corner touches make it up to 3 tiles locally.
    for y in 0..h {
        for x in 0..w {
            let biome = grid.tile(x as usize, y as usize).biome;
            let mut is_border = false;
            for (dx, dy) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                let nx = x + dx;
                let ny = y + dy;
                if nx >= 0
                    && nx < w
                    && ny >= 0
                    && ny < h
                    && grid.tile(nx as usize, ny as usize).biome != biome
                {
                    is_border = true;
                    break;
                }
            }
            if is_border {
                let tile = grid.tile_mut(x as usize, y as usize);
                if !tile.kind.is_solid() && tile.kind != TileKind::Air {
                    tile.kind = TileKind::Stone;
                    tile.terrain_flags |= flags::OBSTACLE;
                    tile.nutrients = 0.0;
                    tile.nutrient_regen = 0.0;
                }
            }
        }
    }
}

/// Apply biome ambient: fluid kind, temperature, oxygen baseline, CO2 baseline.
fn apply_biome_ambient(grid: &mut WorldGrid) {
    let w = grid.width;
    let h = grid.height;
    let h_minus_one = (h.max(1) - 1) as f32;

    for y in 0..h {
        let frac = y as f32 / h_minus_one.max(1.0);
        for x in 0..w {
            let biome = grid.tile(x, y).biome;
            let fluid = biome.fluid_kind();
            let (top_t, bot_t) = biome.ambient_temp();
            let temp = top_t + frac * (bot_t - top_t);

            let oxygen_baseline = (do_saturation(temp).max(0.0)) * biome.oxygen_factor();
            let co2_baseline = biome.co2_baseline();

            let tile = grid.tile_mut(x, y);
            // Don't overwrite solid tiles or air tiles.
            if !tile.kind.is_solid() && tile.kind != TileKind::Air {
                tile.kind = fluid;
                tile.nutrients = biome.initial_nutrients();
                tile.nutrient_regen = biome.nutrient_regen();
                tile.h2s = biome.h2s_baseline();
                tile.ch4 = biome.ch4_baseline();
            }
            if tile.kind != TileKind::Air {
                tile.temperature = temp;
                tile.oxygen = oxygen_baseline;
                tile.co2 = co2_baseline;
            }
        }
    }
}

/// Place solid floor tiles in each biome as a geode-like rim + interior clumps.
///
/// 1. Compute every tile's distance from the nearest biome boundary.
/// 2. Build a contiguous geode rim: a solid band of biome-specific material whose
///    thickness varies smoothly with noise along the wall. Combined with the
///    stone insulation border, this produces 4-7 tile thick sections.
/// 3. Scatter a few very large interior clumps biased to seed near walls.
fn place_biome_solids(grid: &mut WorldGrid, rng: &mut StdRng, seed: u64) {
    let w = grid.width as i32;
    let h = grid.height as i32;

    // 1. Manhattan distance from the nearest biome boundary.
    let mut boundary_dist: Vec<i32> = vec![-1; (w * h) as usize];
    let mut queue: VecDeque<(i32, i32)> = VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            let biome = grid.tile(x as usize, y as usize).biome;
            let mut is_border = false;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = x + dx;
                let ny = y + dy;
                if nx >= 0
                    && nx < w
                    && ny >= 0
                    && ny < h
                    && grid.tile(nx as usize, ny as usize).biome != biome
                {
                    is_border = true;
                    break;
                }
            }
            if is_border {
                boundary_dist[(y * w + x) as usize] = 0;
                queue.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        let d = boundary_dist[(y * w + x) as usize];
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let nx = x + dx;
            let ny = y + dy;
            if nx >= 0 && nx < w && ny >= 0 && ny < h {
                let idx = (ny * w + nx) as usize;
                if boundary_dist[idx] == -1 {
                    boundary_dist[idx] = d + 1;
                    queue.push_back((nx, ny));
                }
            }
        }
    }

    // 2. Contiguous geode rim: fill every tile inside a noise-varying thickness.
    // Distance 0 is the stone insulation border; distance 1+ is the biome's
    // own material against the wall. The thickness is low-frequency noise so
    // the rim width varies organically while staying solid.
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let d = boundary_dist[idx];
            if d < 1 {
                continue;
            }
            let tile = grid.tile(x as usize, y as usize);
            if tile.kind.is_solid() || tile.kind == TileKind::Air {
                continue;
            }
            let biome = tile.biome;
            let wall_options = biome.wall_tiles();
            if wall_options.is_empty() {
                continue;
            }
            let (min_thickness, max_thickness) = biome.geode_thickness();
            if min_thickness <= 0 {
                continue;
            }
            let noise = hash_noise(x / 4, y / 4, seed.wrapping_add(biome as u64 * 7919));
            let thickness = min_thickness + (noise * (max_thickness - min_thickness) as f32) as i32;

            if d <= thickness {
                let kind = wall_options[rng.random_range(0..wall_options.len())];
                let tile = grid.tile_mut(x as usize, y as usize);
                tile.kind = kind;
                tile.terrain_flags |= flags::OBSTACLE;
                tile.nutrients = 0.0;
                tile.nutrient_regen = 0.0;
            }
        }
    }

    // 3. Interior clumps: very large, very few, and biased toward walls.
    // These add pillars/masses inside the biome without making the rim spotty.
    let mut biome_tiles: HashMap<Biome, Vec<(usize, usize)>> = HashMap::new();
    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x as usize, y as usize);
            if tile.kind.is_solid() || tile.kind == TileKind::Air {
                continue;
            }
            biome_tiles
                .entry(tile.biome)
                .or_default()
                .push((x as usize, y as usize));
        }
    }

    // Hash order differs per map. Sort before drawing random numbers.
    let mut biome_tiles: Vec<_> = biome_tiles.into_iter().collect();
    biome_tiles.sort_by_key(|(biome, _)| *biome as i32);
    for &(biome, ref tiles) in &biome_tiles {
        let wall_options = biome.wall_tiles();
        if wall_options.is_empty() || tiles.is_empty() {
            continue;
        }
        // The rim already provides the bulk of solids; add only a couple of
        // large internal clumps.
        let target_solids = (tiles.len() as f32 * biome.solid_density() * 0.12) as usize;
        let blob_size = rng.random_range(20_usize..=40);
        let target_clumps = (target_solids / blob_size).clamp(1, 2);

        for _ in 0..target_clumps {
            let (cx, cy) = if rng.random::<f32>() < 0.75 {
                let near_wall: Vec<&(usize, usize)> = tiles
                    .iter()
                    .filter(|&&(x, y)| boundary_dist[(y as i32 * w + x as i32) as usize] <= 4)
                    .collect();
                if near_wall.is_empty() {
                    tiles[rng.random_range(0..tiles.len())]
                } else {
                    *near_wall[rng.random_range(0..near_wall.len())]
                }
            } else {
                tiles[rng.random_range(0..tiles.len())]
            };
            let kind = wall_options[rng.random_range(0..wall_options.len())];
            let size = rng.random_range(20_usize..=40);

            let mut filled = 0_usize;
            let mut visited = HashSet::new();
            let mut frontier = Vec::new();
            frontier.push((cx as i32, cy as i32));
            visited.insert((cx as i32, cy as i32));

            while !frontier.is_empty() && filled < size {
                let idx = rng.random_range(0..frontier.len());
                let (fx, fy) = frontier.swap_remove(idx);

                if fx < 0 || fx >= w || fy < 0 || fy >= h {
                    continue;
                }
                let tile = grid.tile_mut(fx as usize, fy as usize);
                if tile.kind.is_solid() || tile.kind == TileKind::Air || tile.biome != biome {
                    continue;
                }

                tile.kind = kind;
                tile.terrain_flags |= flags::OBSTACLE;
                tile.nutrients = 0.0;
                tile.nutrient_regen = 0.0;
                filled += 1;

                for (dx, dy) in [
                    (-1, 0),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (1, -1),
                    (-1, 1),
                    (1, 1),
                ] {
                    let nx = fx + dx;
                    let ny = fy + dy;
                    if nx >= 0 && nx < w && ny >= 0 && ny < h && visited.insert((nx, ny)) {
                        frontier.push((nx, ny));
                    }
                }
            }
        }
    }
}

/// Place large oval-shaped solid blobs inside each biome. These mimic geode
/// crystal chambers or subsurface rock masses and are distinct from the wall
/// clinging rim.
fn place_oval_blobs(grid: &mut WorldGrid, rng: &mut StdRng) {
    let w = grid.width as i32;
    let h = grid.height as i32;

    let mut biome_tiles: HashMap<Biome, Vec<(usize, usize)>> = HashMap::new();
    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x as usize, y as usize);
            if tile.kind.is_solid() || tile.kind == TileKind::Air {
                continue;
            }
            biome_tiles
                .entry(tile.biome)
                .or_default()
                .push((x as usize, y as usize));
        }
    }

    // Hash order differs per map. Sort before drawing random numbers.
    let mut biome_tiles: Vec<_> = biome_tiles.into_iter().collect();
    biome_tiles.sort_by_key(|(biome, _)| *biome as i32);
    for &(biome, ref tiles) in &biome_tiles {
        let wall_options = biome.wall_tiles();
        if wall_options.is_empty() || tiles.is_empty() {
            continue;
        }
        // 1-2 smaller oval blobs per biome.
        let blob_count = rng.random_range(1_usize..=2);
        for _ in 0..blob_count {
            let (cx, cy) = tiles[rng.random_range(0..tiles.len())];
            let kind = wall_options[rng.random_range(0..wall_options.len())];
            let radius_x = rng.random_range(4_usize..=10) as f32;
            let radius_y = rng.random_range(4_usize..=10) as f32;
            let aspect = rng.random_range(0.5_f32..=2.0);
            let (rx, ry) = if rng.random::<f32>() < 0.5 {
                (radius_x * aspect, radius_y)
            } else {
                (radius_x, radius_y * aspect)
            };
            let angle = rng.random::<f32>() * std::f32::consts::TAU;
            let cos_a = angle.cos();
            let sin_a = angle.sin();

            let cx_f = cx as f32;
            let cy_f = cy as f32;
            let bbox_x = (rx + ry).ceil() as i32;
            let bbox_y = (rx + ry).ceil() as i32;

            for dy in -bbox_y..=bbox_y {
                for dx in -bbox_x..=bbox_x {
                    let x_f = cx_f + dx as f32;
                    let y_f = cy_f + dy as f32;
                    let lx = cos_a * (x_f - cx_f) + sin_a * (y_f - cy_f);
                    let ly = -sin_a * (x_f - cx_f) + cos_a * (y_f - cy_f);
                    if (lx / rx).powi(2) + (ly / ry).powi(2) > 1.0 {
                        continue;
                    }
                    let nx = x_f as i32;
                    let ny = y_f as i32;
                    if nx < 0 || nx >= w || ny < 0 || ny >= h {
                        continue;
                    }
                    let tile = grid.tile_mut(nx as usize, ny as usize);
                    if tile.kind.is_solid() || tile.kind == TileKind::Air || tile.biome != biome {
                        continue;
                    }
                    tile.kind = kind;
                    tile.terrain_flags |= flags::OBSTACLE;
                    tile.nutrients = 0.0;
                    tile.nutrient_regen = 0.0;
                }
            }
        }
    }
}

/// One floor tile in this many is a cold seep in the caverns that have them.
const SEEP_SPACING: u32 = 6;

/// Place biome-specific point features: magma pockets, vents, nutrient seeps.
fn place_biome_features(grid: &mut WorldGrid, rng: &mut StdRng, seed: u64) {
    let w = grid.width;
    let h = grid.height;

    // ── Hydrothermal vent biome: magma pockets + heat vents on basalt edges ──
    let mut hydro_tiles: Vec<(usize, usize)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if grid.tile(x, y).biome == Biome::HydrothermalVent {
                hydro_tiles.push((x, y));
            }
        }
    }
    if !hydro_tiles.is_empty() {
        let magma_clumps = (hydro_tiles.len() / 80).max(3);
        for _ in 0..magma_clumps {
            let (cx, cy) = hydro_tiles[rng.random_range(0..hydro_tiles.len())];
            let radius = rng.random_range(1..=2);
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx < 0 || nx >= w as i32 || ny < 0 || ny >= h as i32 {
                        continue;
                    }
                    let tile = grid.tile_mut(nx as usize, ny as usize);
                    if !tile.kind.is_solid() && tile.kind != TileKind::Air {
                        tile.kind = TileKind::Magma;
                        tile.temperature = 100.0;
                        tile.heat_source = 0.5;
                        tile.terrain_flags |= flags::HOT_VENT;
                    }
                }
            }
        }
        // Heat vents on water tiles adjacent to basalt.
        for y in 0..h {
            for x in 0..w {
                let t = grid.tile(x, y);
                if t.biome != Biome::HydrothermalVent || t.kind.is_solid() {
                    continue;
                }
                let mut adjacent_basalt = false;
                for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || nx >= w as i32 || ny < 0 || ny >= h as i32 {
                        continue;
                    }
                    if grid.tile(nx as usize, ny as usize).kind == TileKind::Basalt {
                        adjacent_basalt = true;
                        break;
                    }
                }
                if adjacent_basalt && rng.random_range(0..8) == 0 {
                    let tile = grid.tile_mut(x, y);
                    tile.terrain_flags |= flags::HOT_VENT | flags::VENT;
                    tile.heat_source = 0.12;
                    if tile.kind.is_water() {
                        tile.nutrients = tile.nutrients.max(0.85);
                        tile.nutrient_regen = tile.nutrient_regen.max(0.02);
                        tile.h2s = tile.h2s.max(2.5);
                    }
                }
            }
        }
    }

    // ── Frozen sea: cold vents ──
    for y in 0..h {
        for x in 0..w {
            let t = grid.tile(x, y);
            if t.biome != Biome::FrozenSea || t.kind.is_solid() {
                continue;
            }
            if rng.random_range(0..200) == 0 {
                let tile = grid.tile_mut(x, y);
                tile.terrain_flags |= flags::COLD_VENT | flags::VENT;
                tile.heat_source = -0.05;
            }
        }
    }

    // ── Cold seeps on the floors of deep caverns ──
    // Methane feeds whole communities there in real oceans. A random stream of
    // their own leaves the rest of the world as it was.
    let mut seep_rng = StdRng::seed_from_u64(seed ^ 0xC01D_5EE9);
    for y in 0..h.saturating_sub(1) {
        for x in 0..w {
            let t = grid.tile(x, y);
            if matches!(
                t.biome,
                Biome::AbyssalPlain | Biome::FossilCave | Biome::FrozenSea
            ) && t.kind.is_water()
                && grid.tile(x, y + 1).kind.is_solid()
                && seep_rng.random_range(0..SEEP_SPACING) == 0
            {
                let tile = grid.tile_mut(x, y);
                tile.terrain_flags |= flags::COLD_VENT;
                tile.nutrient_regen = tile.nutrient_regen.max(0.006);
                tile.ch4 = tile.ch4.max(2.5);
            }
        }
    }

    // ── Fossil cave: nutrient seeps ──
    for y in 0..h {
        for x in 0..w {
            let t = grid.tile(x, y);
            if t.biome != Biome::FossilCave || !t.kind.is_water() {
                continue;
            }
            if rng.random_range(0..120) == 0 {
                let tile = grid.tile_mut(x, y);
                tile.nutrient_regen = 0.006;
                tile.heat_source = 0.005;
            }
        }
    }

    // ── Sunlit shallows: gentle solar heat (top 5 rows) ──
    let surface_band = (h / 20).max(1);
    for y in 0..surface_band {
        for x in 0..w {
            let t = grid.tile(x, y);
            if t.biome == Biome::SunlitShallows && !t.kind.is_solid() && t.kind != TileKind::Air {
                let tile = grid.tile_mut(x, y);
                tile.heat_source = (tile.heat_source + 0.01).max(0.005);
                tile.terrain_flags |= flags::SURFACE;
            }
        }
    }

    // ── Slime biome: nutrient blooms (slime drips) ──
    for y in 0..h {
        for x in 0..w {
            let t = grid.tile(x, y);
            if t.biome != Biome::SlimeBiome || !t.kind.is_water() {
                continue;
            }
            if rng.random_range(0..40) == 0 {
                let tile = grid.tile_mut(x, y);
                tile.nutrient_regen = 0.012;
            }
        }
    }
}

/// Skylights over a kelp forest, their width in tiles, and how far apart their
/// middles are at least.
const SKYLIGHTS: usize = 3;
const SKYLIGHT_WIDTH: usize = 9;
const SKYLIGHT_SPACING: usize = 13;

/// Open the rock above the kelp forest where it is thinnest. Kelp lives on
/// sunlight, and the forest lies in a chamber with a roof.
fn open_kelp_forest(grid: &mut WorldGrid, seed: u64) {
    let half = SKYLIGHT_WIDTH / 2;
    // For each column, the first row of water in the forest and the rock above.
    let roofs: Vec<Option<(usize, usize)>> = (0..grid.width)
        .map(|x| {
            let top = (0..grid.height).find(|y| {
                let tile = grid.tile(x, *y);
                tile.biome == Biome::KelpForest && tile.kind.is_water()
            })?;
            let rock = (0..top).filter(|y| grid.tile(x, *y).kind.is_solid());
            Some((top, rock.count()))
        })
        .collect();
    let mut places: Vec<(usize, usize)> = (half..grid.width.saturating_sub(half))
        .filter_map(|x| {
            let above = roofs[x - half..=x + half].iter();
            let rock = above.map(|roof| roof.map(|r| r.1)).sum::<Option<usize>>()?;
            Some((rock, x))
        })
        .collect();
    places.sort_unstable();
    let mut opened: Vec<usize> = Vec::new();
    for (_, x) in places {
        if opened.len() == SKYLIGHTS {
            break;
        }
        if opened.iter().any(|o| o.abs_diff(x) < SKYLIGHT_SPACING) {
            continue;
        }
        opened.push(x);
        for column in x.saturating_sub(half + 2)..(x + half + 3).min(grid.width) {
            // Beyond the end of the chamber, as deep as its last column.
            let Some((top, _)) = roofs[column].or(roofs[column.clamp(x - half, x + half)]) else {
                continue;
            };
            for y in 0..top {
                // The sides are ragged, up to two tiles further out.
                let side = column.abs_diff(x);
                let rim = hash_noise((column > x) as i32, y as i32 / 2, seed ^ x as u64) * 3.;
                if !grid.tile(column, y).kind.is_solid() || side > half + rim as usize {
                    continue;
                }
                let tile = grid.tile_mut(column, y);
                let biome = tile.biome;
                tile.kind = biome.fluid_kind();
                tile.terrain_flags = 0;
                tile.nutrients = biome.initial_nutrients();
                tile.nutrient_regen = biome.nutrient_regen();
                tile.heat_source = 0.0;
                tile.h2s = biome.h2s_baseline();
                tile.ch4 = biome.ch4_baseline();
            }
        }
    }
}

/// Mark every fluid tile that touches a solid as eligible for a biome plant.
fn mark_biome_plant_zones(grid: &mut WorldGrid) {
    let w = grid.width;
    let h = grid.height;

    for y in 0..h {
        for x in 0..w {
            let t = grid.tile(x, y);
            if t.kind.is_solid() || t.kind == TileKind::Air {
                continue;
            }
            let mut has_solid_neighbor = false;
            for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx >= 0
                    && nx < w as i32
                    && ny >= 0
                    && ny < h as i32
                    && grid.tile(nx as usize, ny as usize).kind.is_solid()
                {
                    has_solid_neighbor = true;
                    break;
                }
            }
            if has_solid_neighbor {
                grid.tile_mut(x, y).terrain_flags |= flags::BIOME_PLANT_ZONE;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn generated_world(seed: u64) -> WorldGrid {
        let mut grid = WorldGrid::new(120, 120);
        let mut rng = StdRng::seed_from_u64(seed ^ 0xB10E_5EED);
        generate_world_biomes(&mut grid, &mut rng, seed);
        grid
    }

    fn mean_depth(grid: &WorldGrid, biome: Biome) -> f32 {
        let mut total = 0usize;
        let mut count = 0usize;
        for y in 0..grid.height {
            for x in 0..grid.width {
                if grid.tile(x, y).biome == biome {
                    total += y;
                    count += 1;
                }
            }
        }
        assert!(count > 0, "missing biome {biome:?}");
        total as f32 / count as f32 / grid.height as f32
    }

    #[test]
    fn a_seed_always_generates_the_same_world() {
        let tiles = |seed| {
            let grid = generated_world(seed);
            (0..grid.width * grid.height)
                .map(|i| {
                    let tile = grid.tile(i % grid.width, i / grid.width);
                    (tile.kind, tile.biome, tile.terrain_flags)
                })
                .collect::<Vec<_>>()
        };
        for seed in [42, 777] {
            let first = tiles(seed);
            for _ in 0..4 {
                assert!(first == tiles(seed), "seed {seed} changed between runs");
            }
        }
    }

    #[test]
    fn sunlight_reaches_the_floor_of_the_kelp_forest() {
        for seed in [42, 7, 314, 5, 99, 777] {
            let grid = generated_world(seed);
            let all = (0..grid.width).flat_map(|x| (0..grid.height - 1).map(move |y| (x, y)));
            let floor: Vec<f32> = all
                .filter(|(x, y)| {
                    let tile = grid.tile(*x, *y);
                    tile.biome == Biome::KelpForest
                        && tile.kind.is_water()
                        && grid.tile(*x, y + 1).kind.is_solid()
                })
                .map(|(x, y)| crate::world::noon_light(&grid, x, y))
                .collect();
            let lit = floor.iter().filter(|light| **light > 0.4).count();
            assert!(
                lit * 4 > floor.len(),
                "seed {seed}: {lit} of {}",
                floor.len()
            );
        }
    }

    #[test]
    fn deep_caverns_have_cold_seeps_on_their_floors() {
        for seed in [42, 7, 314] {
            let grid = generated_world(seed);
            let all = (0..grid.width).flat_map(|x| (0..grid.height).map(move |y| (x, y)));
            let seeps: Vec<_> = all
                .filter(|(x, y)| {
                    let tile = grid.tile(*x, *y);
                    tile.ch4 >= 2.5 && tile.terrain_flags & flags::COLD_VENT != 0
                })
                .collect();
            assert!((3..60).contains(&seeps.len()), "{} seeps", seeps.len());
            assert!(
                seeps
                    .iter()
                    .all(|(x, y)| grid.tile(*x, y + 1).kind.is_solid())
            );
        }
    }

    #[test]
    fn generated_biomes_follow_depth_progression() {
        let grid = generated_world(42);
        let shallow = mean_depth(&grid, Biome::SunlitShallows);
        let coral = mean_depth(&grid, Biome::CoralReef);
        let open = mean_depth(&grid, Biome::OpenOcean);
        let vent = mean_depth(&grid, Biome::HydrothermalVent);
        let abyss = mean_depth(&grid, Biome::AbyssalPlain);
        assert!(shallow < open && coral < open);
        assert!(open < vent && vent < abyss);
        for biome in Biome::ALL {
            mean_depth(&grid, biome);
        }
    }

    #[test]
    fn both_origin_ecologies_have_viable_tiles() {
        let grid = generated_world(42);
        let mut phototroph_tiles = 0;
        let mut chemotroph_tiles = 0;
        let mut hot_vent_tiles = 0;
        for y in 0..grid.height {
            for x in 0..grid.width {
                let tile = grid.tile(x, y);
                if matches!(tile.biome, Biome::SunlitShallows | Biome::CoralReef)
                    && tile.kind.is_water()
                    && y as f32 / grid.height as f32 <= 0.34
                    && tile.nutrients >= 0.05
                {
                    phototroph_tiles += 1;
                }
                if tile.biome == Biome::HydrothermalVent
                    && tile.kind.is_water()
                    && tile.nutrients >= 0.3
                {
                    chemotroph_tiles += 1;
                    if tile.terrain_flags & flags::VENT != 0
                        && tile.nutrients >= 0.8
                        && tile.h2s >= 2.0
                        && tile.heat_source > 0.0
                    {
                        hot_vent_tiles += 1;
                    }
                }
            }
        }
        assert!(
            phototroph_tiles >= 60,
            "only {phototroph_tiles} phototroph tiles"
        );
        assert!(
            chemotroph_tiles >= 60,
            "only {chemotroph_tiles} chemotroph tiles"
        );
        assert!(hot_vent_tiles > 0, "thermal valleys have no viable vents");
    }
}
