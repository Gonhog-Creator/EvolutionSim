use std::fs;
use std::io::Write;

use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serde::{Deserialize, Serialize};

use crate::analytics::AnalyticsData;
use crate::components::*;
use crate::genome::Genome;
use crate::state::{sim_active, AppState, SimStats};

const SAVE_PATH: &str = "saves/save.ron";
const LOG_PATH: &str = "logs/stats.csv";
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
            Ok(_) => info!("save: wrote {count} creatures to {SAVE_PATH}"),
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

    info!(
        "[stats] t={:.0}s pop={} births={} deaths={}",
        stats.elapsed, stats.population, stats.births, stats.deaths
    );
}
