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
use rand::rngs::StdRng;
use rand::RngExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::components::PlantSpecies;
use crate::world::{do_saturation, flags, TileKind, WorldGrid};

/// All biome variants in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Biome {
    /// Top of the map: bright, warm water with sandy/coral floor.
    SunlitShallows,
    /// Default mid-water filler biome.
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

impl Default for Biome {
    fn default() -> Self {
        Biome::OpenOcean
    }
}

impl Biome {
    /// Iterate every biome variant.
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
            Biome::SunlitShallows => &[PlantSpecies::Kelp, PlantSpecies::Kelp, PlantSpecies::CoralPolyp],
            Biome::OpenOcean => &[PlantSpecies::Kelp, PlantSpecies::Kelp],
            Biome::KelpForest => &[PlantSpecies::Kelp, PlantSpecies::Kelp, PlantSpecies::Glowfern],
            Biome::CoralReef => &[PlantSpecies::CoralPolyp, PlantSpecies::CoralPolyp, PlantSpecies::Kelp, PlantSpecies::Glowfern],
            Biome::HydrothermalVent => &[PlantSpecies::Tubeworm, PlantSpecies::Tubeworm, PlantSpecies::Kelp],
            Biome::AbyssalPlain => &[PlantSpecies::Glowfern, PlantSpecies::Stalactite, PlantSpecies::Kelp],
            Biome::FrozenSea => &[PlantSpecies::IcePlant, PlantSpecies::Kelp],
            Biome::SlimeBiome => &[PlantSpecies::SlimeMold, PlantSpecies::SlimeMold, PlantSpecies::Kelp],
            Biome::SaltFlats => &[PlantSpecies::Saltbush, PlantSpecies::Kelp],
            Biome::FossilCave => &[PlantSpecies::Stalactite, PlantSpecies::Stalactite, PlantSpecies::Glowfern, PlantSpecies::Kelp],
        }
    }

    /// Per-tile probability of placing a plant in this biome's PLANT_ZONE tiles.
    pub fn plant_density(self) -> f32 {
        match self {
            Biome::SunlitShallows => 0.06,
            Biome::OpenOcean => 0.02,
            Biome::KelpForest => 0.10,
            Biome::CoralReef => 0.12,
            Biome::HydrothermalVent => 0.08,
            Biome::AbyssalPlain => 0.04,
            Biome::FrozenSea => 0.04,
            Biome::SlimeBiome => 0.08,
            Biome::SaltFlats => 0.04,
            Biome::FossilCave => 0.08,
        }
    }

    /// Tint applied to `Water` tiles inside this biome (the water sprite color).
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
}

/// Pick 3-4 biomes and scatter large, possibly-oval seeds.
/// Weights are much higher than the old 10-biome layout so each region is huge.
fn build_seeds(rng: &mut StdRng) -> Vec<BiomeSeed> {
    let mut pool = Biome::ALL.to_vec();
    // Remove OpenOcean from the pool — it is too generic; keep it as a fallback.
    pool.retain(|b| *b != Biome::OpenOcean);

    // Shuffle with Fisher-Yates using the rng.
    for i in (1..pool.len()).rev() {
        let j = rng.random_range(0..=i);
        pool.swap(i, j);
    }

    let count = rng.random_range(3..=4);
    let chosen: Vec<Biome> = pool.into_iter().take(count).collect();

    let mut seeds = Vec::new();

    for biome in chosen {
        // Exactly 1 seed per biome → one large contiguous region.
        for _ in 0..1 {
            let nx = rng.random::<f32>() * 0.86 + 0.07; // keep away from extreme edges
            let ny = rng.random::<f32>() * 0.86 + 0.07;
            // Large weight → huge region.
            let weight = rng.random_range(0.06_f32..0.14);
            // Oval distortion: random orientation and aspect ratio.
            let angle = rng.random::<f32>() * std::f32::consts::TAU;
            let aspect = rng.random_range(0.4_f32..2.5);
            let (stretch_x, stretch_y) = if rng.random::<f32>() < 0.5 {
                (aspect, 1.0)
            } else {
                (1.0, aspect)
            };

            seeds.push(BiomeSeed {
                nx,
                ny,
                biome,
                weight,
                stretch_x,
                stretch_y,
                angle,
            });
        }
    }

    // Always add one central OpenOcean seed so there is guaranteed filler.
    seeds.push(BiomeSeed {
        nx: 0.50,
        ny: 0.50,
        biome: Biome::OpenOcean,
        weight: 0.10,
        stretch_x: 1.0,
        stretch_y: 1.0,
        angle: 0.0,
    });

    seeds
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
    place_biome_solids(grid, rng);
    place_biome_features(grid, rng);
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
                let d = ((lx / s.stretch_x).powi(2) + (ly / s.stretch_y).powi(2)).sqrt() - s.weight;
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
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let nx = x + dx;
                let ny = y + dy;
                if nx >= 0 && nx < w && ny >= 0 && ny < h {
                    let b = grid.tile(nx as usize, ny as usize).biome;
                    *counts.entry(b).or_insert(0) += 1;
                }
            }
            // If a different biome has a strict majority (>= 5 of 8), flip.
            if let Some((&best, &cnt)) = counts.iter().max_by_key(|&(_, c)| c) {
                if best != current && cnt >= 5 {
                    changes.push((x as usize, y as usize, best));
                }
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
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let nx = x + dx;
                let ny = y + dy;
                if nx >= 0 && nx < w && ny >= 0 && ny < h {
                    if grid.tile(nx as usize, ny as usize).biome != biome {
                        is_border = true;
                        break;
                    }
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

/// Apply biome ambient: fluid kind, temperature, oxygen baseline.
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

            let tile = grid.tile_mut(x, y);
            // Don't overwrite solid tiles or air tiles.
            if !tile.kind.is_solid() && tile.kind != TileKind::Air {
                tile.kind = fluid;
            }
            if tile.kind != TileKind::Air {
                tile.temperature = temp;
                tile.oxygen = oxygen_baseline;
            }
        }
    }
}

/// Scatter solid clumps of biome-appropriate floor tiles.
/// Clumps are large organic blobs (random-walk) rather than small circles.
fn place_biome_solids(grid: &mut WorldGrid, rng: &mut StdRng) {
    let w = grid.width as i32;
    let h = grid.height as i32;

    // Collect tiles per biome for clump placement.
    let mut biome_tiles: HashMap<Biome, Vec<(usize, usize)>> = HashMap::new();
    for y in 0..h {
        for x in 0..w {
            let b = grid.tile(x as usize, y as usize).biome;
            biome_tiles.entry(b).or_default().push((x as usize, y as usize));
        }
    }

    for (&biome, tiles) in &biome_tiles {
        let floor_options = biome.floor_tiles();
        if floor_options.is_empty() || tiles.is_empty() {
            continue;
        }
        let target_solids = (tiles.len() as f32 * biome.solid_density()) as usize;
        // Average ~30 tiles per blob → fewer, larger clumps.
        let blob_size = rng.random_range(20_usize..=50);
        let target_clumps = (target_solids / blob_size).max(1);

        for _ in 0..target_clumps {
            let (cx, cy) = tiles[rng.random_range(0..tiles.len())];
            let kind = floor_options[rng.random_range(0..floor_options.len())];
            let size = rng.random_range(20_usize..=55);

            // Random-walk blob: start at centre, repeatedly step to a random
            // neighbour and mark it solid.  This creates jagged, polygon-like
            // clumps instead of perfect circles.
            let mut filled = Vec::new();
            let mut frontier = Vec::new();
            frontier.push((cx as i32, cy as i32));

            while !frontier.is_empty() && filled.len() < size {
                let idx = rng.random_range(0..frontier.len());
                let (fx, fy) = frontier.swap_remove(idx);

                if fx < 0 || fx >= w || fy < 0 || fy >= h {
                    continue;
                }
                let tile = grid.tile_mut(fx as usize, fy as usize);
                if tile.kind.is_solid() || tile.kind == TileKind::Air {
                    continue;
                }
                // Only fill tiles that belong to this biome (keeps blobs coherent).
                if tile.biome != biome {
                    continue;
                }

                tile.kind = kind;
                tile.terrain_flags |= flags::OBSTACLE;
                tile.nutrients = 0.0;
                tile.nutrient_regen = 0.0;
                filled.push((fx, fy));

                // Add neighbours as candidates (8-way for organic blobs).
                for (dx, dy) in [(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)] {
                    let nx = fx + dx;
                    let ny = fy + dy;
                    if nx >= 0 && nx < w && ny >= 0 && ny < h {
                        frontier.push((nx, ny));
                    }
                }
            }
        }
    }

    // ── Floor pass: thicken solids near the bottom and biome boundaries ──
    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x as usize, y as usize);
            if tile.kind.is_solid() {
                continue;
            }
            let biome = tile.biome;
            let floor_options = biome.floor_tiles();
            if floor_options.is_empty() {
                continue;
            }
            let bottom_chance: f32 = 0.0;

            let mut neighbor_diff = false;
            for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx >= 0 && nx < w && ny >= 0 && ny < h {
                    if grid.tile(nx as usize, ny as usize).biome != biome {
                        neighbor_diff = true;
                        break;
                    }
                }
            }
            // Skip if this tile is already a stone border.
            if tile.kind == TileKind::Stone {
                continue;
            }
            let wall_chance: f32 = if neighbor_diff {
                0.08_f32 * biome.solid_density().sqrt()
            } else {
                0.0
            };
            let chance = bottom_chance.max(wall_chance);
            if chance > 0.0 && rng.random::<f32>() < chance {
                let kind = floor_options[rng.random_range(0..floor_options.len())];
                let tile = grid.tile_mut(x as usize, y as usize);
                tile.kind = kind;
                tile.terrain_flags |= flags::OBSTACLE;
                tile.nutrients = 0.0;
                tile.nutrient_regen = 0.0;
            }
        }
    }
}

/// Place biome-specific point features: magma pockets, vents, nutrient seeps.
fn place_biome_features(grid: &mut WorldGrid, rng: &mut StdRng) {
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
            let radius = rng.random_range(1..=2) as i32;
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
                    tile.heat_source = 0.08;
                    if tile.kind.is_water() {
                        tile.nutrient_regen = 0.008;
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
                if nx >= 0 && nx < w as i32 && ny >= 0 && ny < h as i32 {
                    if grid.tile(nx as usize, ny as usize).kind.is_solid() {
                        has_solid_neighbor = true;
                        break;
                    }
                }
            }
            if has_solid_neighbor {
                grid.tile_mut(x, y).terrain_flags |= flags::BIOME_PLANT_ZONE;
            }
        }
    }
}
