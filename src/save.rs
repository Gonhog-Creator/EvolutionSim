use std::collections::HashMap;
use std::fs;
use std::io::Write;

use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serde::{Deserialize, Serialize};

use crate::analytics::{AnalyticsData, SpeciesNode};
use crate::biomes::Biome;
use crate::components::*;
use crate::config::Settings;
use crate::genome::Genome;
use crate::state::{sim_active, AppState, SimStats};
use crate::world::{TileKind, WorldGrid};

const SAVE_PATH: &str = "saves/save.ron";
const LOG_PATH: &str = "logs/stats.csv";
const COMBINED_LOG_PATH: &str = "logs/sim_combined.txt";
/// Simulated seconds between stat-log rows.
const LOG_INTERVAL: f32 = 5.0;

#[derive(Serialize, Deserialize)]
struct CreatureRecord {
    genome: Vec<u8>,
    x: f32,
    y: f32,
    energy: f32,
    age: f32,
}

#[derive(Serialize, Deserialize)]
struct SaveData {
    elapsed: f32,
    creatures: Vec<CreatureRecord>,
    analytics: AnalyticsData,
}

/// Tracks the last elapsed time a stats row was written.
#[derive(Resource, Default)]
struct LogTimer {
    last: f32,
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LogTimer>()
            .add_systems(OnEnter(AppState::InGame), init_log)
            .add_systems(
                Update,
                (save_system, load_system).run_if(in_state(AppState::InGame)),
            )
            .add_systems(Update, log_system.run_if(sim_active));
    }
}

fn save_system(
    keys: Res<ButtonInput<KeyCode>>,
    stats: Res<SimStats>,
    analytics: Res<AnalyticsData>,
    query: Query<(&CreatureGenome, &Position, &Energy, &Age), With<Creature>>,
) {
    if !keys.just_pressed(KeyCode::F5) {
        return;
    }

    let creatures: Vec<CreatureRecord> = query
        .iter()
        .map(|(genome, pos, energy, age)| CreatureRecord {
            genome: genome.0.bytes.to_vec(),
            x: pos.0.x,
            y: pos.0.y,
            energy: energy.current,
            age: age.0,
        })
        .collect();

    let count = creatures.len();
    let data = SaveData {
        elapsed: stats.elapsed,
        creatures,
        analytics: analytics.clone(),
    };

    if let Err(e) = fs::create_dir_all("saves") {
        error!("save: failed to create saves dir: {e}");
        return;
    }
    match ron::ser::to_string(&data) {
        Ok(text) => match fs::write(SAVE_PATH, text) {
            Ok(_) => {
                info!("save: wrote {count} creatures to {SAVE_PATH}");
                write_genealogy_log(&data.analytics, stats.elapsed);
            }
            Err(e) => error!("save: write failed: {e}"),
        },
        Err(e) => error!("save: serialize failed: {e}"),
    }
}

fn load_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut stats: ResMut<SimStats>,
    mut analytics: ResMut<AnalyticsData>,
    existing: Query<Entity, With<Creature>>,
) {
    if !keys.just_pressed(KeyCode::F9) {
        return;
    }

    let text = match fs::read_to_string(SAVE_PATH) {
        Ok(t) => t,
        Err(e) => {
            error!("load: cannot read {SAVE_PATH}: {e}");
            return;
        }
    };
    let data: SaveData = match ron::from_str(&text) {
        Ok(d) => d,
        Err(e) => {
            error!("load: parse failed: {e}");
            return;
        }
    };

    // Clear current population before restoring.
    for entity in existing.iter() {
        commands.entity(entity).despawn();
    }

    let count = data.creatures.len();
    let mut load_rng = StdRng::seed_from_u64(0);
    for rec in data.creatures {
        if rec.genome.len() != 128 {
            warn!("load: skipping record with invalid genome length");
            continue;
        }
        let mut bytes = [0u8; 128];
        bytes.copy_from_slice(&rec.genome);
        let genome = Genome { bytes };

        let id = commands
            .spawn((
                CreatureBundle::new(Vec2::new(rec.x, rec.y), genome, &mut load_rng, None),
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        commands.entity(id).insert((
            Energy {
                current: rec.energy,
                max: 100.0,
            },
            Age(rec.age),
        ));
    }

    stats.elapsed = data.elapsed;
    *analytics = data.analytics;
    info!("load: restored {count} creatures from {SAVE_PATH}");
}

fn init_log(mut timer: ResMut<LogTimer>) {
    timer.last = 0.0;
    if let Err(e) = fs::create_dir_all("logs") {
        error!("log: failed to create logs dir: {e}");
        return;
    }
    if let Err(e) = fs::write(LOG_PATH, "elapsed,population,births,deaths\n") {
        error!("log: failed to init {LOG_PATH}: {e}");
    }
    if let Err(e) = fs::write(COMBINED_LOG_PATH, "=== Simulation Log ===\n\n") {
        error!("log: failed to init {COMBINED_LOG_PATH}: {e}");
    }
}

fn log_system(stats: Res<SimStats>, mut timer: ResMut<LogTimer>) {
    if stats.elapsed - timer.last < LOG_INTERVAL {
        return;
    }
    timer.last = stats.elapsed;

    let row = format!(
        "{:.1},{},{},{}\n",
        stats.elapsed, stats.population, stats.births, stats.deaths
    );

    match fs::OpenOptions::new().append(true).open(LOG_PATH) {
        Ok(mut file) => {
            if let Err(e) = file.write_all(row.as_bytes()) {
                error!("log: append failed: {e}");
            }
        }
        Err(e) => error!("log: open failed: {e}"),
    }

    // Append human-readable stats to the combined log.
    let combined_row = format!(
        "[t={:.1}s] Population: {} | Births: {} | Deaths: {} | Biogenesis: {}\n",
        stats.elapsed, stats.population, stats.births, stats.deaths, stats.biogenesis
    );
    match fs::OpenOptions::new().append(true).open(COMBINED_LOG_PATH) {
        Ok(mut file) => {
            if let Err(e) = file.write_all(combined_row.as_bytes()) {
                error!("log: combined append failed: {e}");
            }
        }
        Err(e) => error!("log: combined open failed: {e}"),
    }

    info!(
        "[stats] t={:.0}s pop={} births={} deaths={}",
        stats.elapsed, stats.population, stats.births, stats.deaths
    );
}

/// Write a human-readable log of the world creation to `logs/world_creation.txt`.
/// Includes seed, dimensions, biome list, tile counts, and boundary stats.
#[allow(dead_code)]
pub fn write_world_log(grid: &WorldGrid, settings: &Settings) {
    let w = grid.width;
    let h = grid.height;
    let seed = settings.simulation.seed;

    // Gather stats.
    let mut biome_counts: HashMap<Biome, usize> = HashMap::new();
    let mut kind_counts: HashMap<TileKind, usize> = HashMap::new();

    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x, y);
            *biome_counts.entry(tile.biome).or_insert(0) += 1;
            *kind_counts.entry(tile.kind).or_insert(0) += 1;
        }
    }

    let mut contents = String::new();
    contents.push_str("=== World Creation Log ===\n\n");
    contents.push_str(&format!("Seed: {}\n", seed));
    contents.push_str(&format!("Dimensions: {} x {} tiles\n", w, h));
    contents.push_str(&format!("World size: {} x {} units\n\n", settings.simulation.world_width, settings.simulation.world_height));

    contents.push_str("--- Biomes ---\n");
    let mut biome_vec: Vec<_> = biome_counts.iter().collect();
    biome_vec.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    for (biome, count) in biome_vec {
        let pct = *count as f32 / (w * h) as f32 * 100.0;
        contents.push_str(&format!("  {}: {} tiles ({:.1}%)\n", biome.name(), count, pct));
    }
    contents.push('\n');

    contents.push_str("--- Tile Types ---\n");
    let mut kind_vec: Vec<_> = kind_counts.iter().collect();
    kind_vec.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    for (kind, count) in kind_vec {
        let pct = *count as f32 / (w * h) as f32 * 100.0;
        let label = format!("{:?}", kind);
        contents.push_str(&format!("  {}: {} tiles ({:.1}%)\n", label, count, pct));
    }
    contents.push('\n');

    contents.push_str("--- Plant Zones ---\n");
    let plant_zone_count = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|(x, y)| grid.tile(*x, *y).terrain_flags & crate::world::flags::BIOME_PLANT_ZONE != 0)
        .count();
    contents.push_str(&format!("  BIOME_PLANT_ZONE tiles: {}\n", plant_zone_count));
    contents.push('\n');

    contents.push_str("--- Cell Dump (x,y -> kind) ---\n");
    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x, y);
            contents.push_str(&format!("  ({},{}) -> {:?}\n", x, y, tile.kind));
        }
    }
    contents.push('\n');

    contents.push_str("=== End World Log ===\n");

    if let Err(e) = fs::create_dir_all("logs") {
        bevy::log::error!("write_world_log: failed to create logs dir: {e}");
        return;
    }
    let path = format!("logs/world_creation_{}.txt", seed);
    match fs::write(&path, &contents) {
        Ok(_) => bevy::log::info!("write_world_log: wrote world creation log to {path}"),
        Err(e) => bevy::log::error!("write_world_log: write failed: {e}"),
    }

    // Also write to the combined simulation log.
    match fs::write(COMBINED_LOG_PATH, &contents) {
        Ok(_) => bevy::log::info!("write_world_log: wrote world creation log to {COMBINED_LOG_PATH}"),
        Err(e) => bevy::log::error!("write_world_log: combined log write failed: {e}"),
    }
}

/// Write a human-readable genealogy report to `logs/genealogy_{timestamp}.txt`.
/// Includes every species with lineage, stats, and population.
pub fn write_genealogy_log(analytics: &AnalyticsData, elapsed: f32) {
    let mut contents = String::new();
    contents.push_str("=== Genealogy Report ===\n\n");
    contents.push_str(&format!("Simulation time: {:.1}s\n", elapsed));
    contents.push_str(&format!("Total species observed: {}\n", analytics.genealogy.nodes.len()));
    contents.push_str(&format!("Living species: {}\n", analytics.species_population.values().filter(|&&v| v > 0).count()));
    contents.push_str(&format!("Root species: {}\n\n", analytics.genealogy.root_species.len()));

    // Sort species by first_seen time.
    let mut species_vec: Vec<&SpeciesNode> = analytics.genealogy.nodes.values().collect();
    species_vec.sort_by(|a, b| a.first_seen.partial_cmp(&b.first_seen).unwrap());

    for node in species_vec {
        let pop = analytics.species_population.get(&node.id).copied().unwrap_or(0);
        let status = if pop > 0 { "ALIVE" } else { "EXTINCT" };
        contents.push_str("---\n");
        contents.push_str(&format!("Species: {} ({}))\n", node.latin_name, status));
        contents.push_str(&format!("  ID: {}\n", node.id.0));
        contents.push_str(&format!("  Population: {}\n", pop));
        contents.push_str(&format!("  Peak population: {}\n", node.peak_population));
        contents.push_str(&format!("  Total births: {}\n", node.total_births));
        contents.push_str(&format!("  Total deaths: {}\n", node.total_deaths));
        contents.push_str(&format!("  First seen: {:.1}s\n", node.first_seen));
        contents.push_str(&format!("  Last seen: {:.1}s\n", node.last_seen));
        contents.push_str(&format!("  Children: {}\n", node.children.len()));

        if let Some(parent_id) = node.parent_id {
            if let Some(pnode) = analytics.genealogy.get(parent_id) {
                contents.push_str(&format!("  Parent: {} (ID: {})\n", pnode.latin_name, parent_id.0));
            }
        } else {
            contents.push_str("  Parent: (root)\n");
        }

        // Latest stats snapshot.
        if let Some((t, stats)) = node.stats_history.last() {
            contents.push_str(&format!("  Latest stats ({:.1}s):\n", t));
            contents.push_str(&format!("    Count: {}\n", stats.count));
            contents.push_str(&format!("    Avg Speed: {:.1}\n", stats.avg_speed));
            contents.push_str(&format!("    Avg Size: {:.1}\n", stats.avg_size));
            contents.push_str(&format!("    Avg Metabolism: {:.1}\n", stats.avg_metabolism));
            contents.push_str(&format!("    Avg Thermal Pref: {:.0}C\n", stats.avg_thermal_pref));
            contents.push_str(&format!("    Dominant Diet: {}\n", stats.dominant_diet));
        }
        contents.push('\n');
    }

    contents.push_str("=== End Genealogy Report ===\n");

    if let Err(e) = fs::create_dir_all("logs") {
        bevy::log::error!("write_genealogy_log: failed to create logs dir: {e}");
        return;
    }
    let path = format!("logs/genealogy_{:.0}.txt", elapsed);
    match fs::write(&path, contents) {
        Ok(_) => bevy::log::info!("write_genealogy_log: wrote genealogy report to {path}"),
        Err(e) => bevy::log::error!("write_genealogy_log: write failed: {e}"),
    }
}
