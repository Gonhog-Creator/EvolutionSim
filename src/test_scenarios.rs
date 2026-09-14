//! Fixed deterministic test scenarios for stable platforms.

use crate::biomes::Biome;
use crate::components::PlantSpecies;
use crate::world::{TileKind, WorldGrid, do_saturation, flags};

/// Fixed map dimensions for the plant diversity test scenario.
/// Six 20x20 stone-walled chambers arranged in a 3x2 grid below AIR_ROWS.
/// The first four use the existing L-system/aged-plant species; the last two
/// are dedicated to the new Space Colonization Algorithm (SCA) growth tests.
pub const TEST_MAP_WIDTH: usize = 66;
pub const TEST_MAP_HEIGHT: usize = 54;

/// Generate the plant diversity test world grid.
///
/// Layout (tile coords):
///   3x2 grid of 20x20 stone-walled chambers. Each chamber has an 18x18 inner area;
///   the bottom two rows are nutrient-rich substrate tiles, the rest is water.
///   Each chamber gets its own biome/environment tuned to its plant species.
pub fn generate_plant_diversity_grid() -> WorldGrid {
    let mut grid = WorldGrid::new(TEST_MAP_WIDTH, TEST_MAP_HEIGHT);

    // Chamber top-left corners (placed below AIR_ROWS so they are fully submerged).
    let chambers: [(usize, usize, Biome, PlantSpecies, SectionEnv); 4] = [
        (2, 11, Biome::KelpForest, PlantSpecies::Kelp, kelp_env()),
        (
            23,
            11,
            Biome::FossilCave,
            PlantSpecies::Stalactite,
            cave_env(),
        ),
        (
            2,
            32,
            Biome::HydrothermalVent,
            PlantSpecies::Tubeworm,
            vent_env(),
        ),
        (
            23,
            32,
            Biome::AbyssalPlain,
            PlantSpecies::Glowfern,
            abyss_env(),
        ),
    ];

    for (cx, cy, biome, species, env) in chambers {
        build_chamber(&mut grid, cx, cy, biome, species, env);
    }

    // Two additional SCA test chambers on the right side.
    build_chamber(
        &mut grid,
        44,
        11,
        Biome::KelpForest,
        PlantSpecies::Kelp,
        sca_dense_env(),
    );
    build_chamber(
        &mut grid,
        44,
        32,
        Biome::AbyssalPlain,
        PlantSpecies::Glowfern,
        sca_sparse_env(),
    );

    grid
}

#[derive(Clone, Copy)]
struct SectionEnv {
    temperature: f32,
    oxygen_factor: f32,
    co2: f32,
    h2s: f32,
    ch4: f32,
    nutrients: f32,
    nutrient_regen: f32,
}

fn kelp_env() -> SectionEnv {
    SectionEnv {
        temperature: 18.0,
        oxygen_factor: 1.1,
        co2: 0.6,
        h2s: 0.0,
        ch4: 0.0,
        nutrients: 0.6,
        nutrient_regen: 0.05,
    }
}

fn cave_env() -> SectionEnv {
    SectionEnv {
        temperature: 8.0,
        oxygen_factor: 0.6,
        co2: 0.8,
        h2s: 0.05,
        ch4: 0.0,
        nutrients: 0.4,
        nutrient_regen: 0.02,
    }
}

fn vent_env() -> SectionEnv {
    SectionEnv {
        temperature: 45.0,
        oxygen_factor: 0.3,
        co2: 0.4,
        h2s: 2.5,
        ch4: 0.3,
        nutrients: 0.7,
        nutrient_regen: 0.08,
    }
}

fn abyss_env() -> SectionEnv {
    SectionEnv {
        temperature: 2.0,
        oxygen_factor: 0.9,
        co2: 0.5,
        h2s: 0.0,
        ch4: 0.1,
        nutrients: 0.3,
        nutrient_regen: 0.01,
    }
}

fn sca_dense_env() -> SectionEnv {
    SectionEnv {
        temperature: 18.0,
        oxygen_factor: 1.0,
        co2: 0.6,
        h2s: 0.0,
        ch4: 0.0,
        nutrients: 0.8,
        nutrient_regen: 0.05,
    }
}

fn sca_sparse_env() -> SectionEnv {
    SectionEnv {
        temperature: 8.0,
        oxygen_factor: 0.8,
        co2: 0.4,
        h2s: 0.0,
        ch4: 0.0,
        nutrients: 0.3,
        nutrient_regen: 0.02,
    }
}

fn build_chamber(
    grid: &mut WorldGrid,
    cx: usize,
    cy: usize,
    biome: Biome,
    _species: PlantSpecies,
    env: SectionEnv,
) {
    let depth = ((cy + 20).saturating_sub(crate::world::AIR_ROWS)) as f32 * 0.5;
    let pressure = crate::world::P_ATM + crate::world::RHO_WATER * crate::world::G * depth;

    // 20x20 outer ring of stone.
    for y in cy..cy + 20 {
        for x in cx..cx + 20 {
            let tile = grid.tile_mut(x, y);
            tile.kind = TileKind::Stone;
            tile.biome = biome;
            tile.terrain_flags = 0;
        }
    }

    // 18x18 inner area: water in top 16 rows, nutrient substrate in bottom 2.
    for dy in 0..18 {
        for dx in 0..18 {
            let x = cx + 1 + dx;
            let y = cy + 1 + dy;
            let tile = grid.tile_mut(x, y);

            tile.biome = biome;
            tile.temperature = env.temperature;
            tile.pressure = pressure;
            tile.depth = depth;
            tile.co2 = env.co2;
            tile.h2s = env.h2s;
            tile.ch4 = env.ch4;
            tile.nutrients = env.nutrients;
            tile.nutrient_regen = env.nutrient_regen;

            if dy >= 16 {
                // Bottom 2 rows = plant substrate.
                tile.kind = TileKind::Dirt;
                tile.oxygen = do_saturation(env.temperature) * env.oxygen_factor;
                tile.terrain_flags = flags::BIOME_PLANT_ZONE;
            } else {
                // Top 16 rows = water.
                tile.kind = TileKind::Water;
                tile.oxygen = do_saturation(env.temperature) * env.oxygen_factor;
                tile.terrain_flags = flags::BIOME_PLANT_ZONE;
            }
        }
    }
}
