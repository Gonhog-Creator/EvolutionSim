use bevy::prelude::*;
use serde::Deserialize;
use std::fs;

#[derive(Resource, Deserialize, Debug, Clone)]
pub struct Settings {
    pub simulation: SimulationSettings,
    pub graphics: GraphicsSettings,
}

#[derive(Deserialize, Debug, Clone)]
pub struct SimulationSettings {
    pub target_ups: f64,
    pub seed: u64,
    #[allow(dead_code)]
    pub initial_creatures: u32,
    pub world_width: f32,
    pub world_height: f32,
    pub world_tiles_width: usize,
    pub world_tiles_height: usize,
    pub population_cap: usize,
}

#[derive(Deserialize, Debug, Clone)]
pub struct GraphicsSettings {
    pub width: f32,
    pub height: f32,
    pub vsync: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            simulation: SimulationSettings {
                target_ups: 60.0,
                seed: 42,
                initial_creatures: 200,
                world_width: 2400.0,
                world_height: 2400.0,
                world_tiles_width: 120,
                world_tiles_height: 120,
                population_cap: 2000,
            },
            graphics: GraphicsSettings {
                width: 1280.0,
                height: 720.0,
                vsync: true,
            },
        }
    }
}

pub const SETTINGS_PATH: &str = "assets/config/settings.ron";

/// Load settings from RON file, falling back to defaults on any error.
pub fn load_settings() -> Settings {
    match fs::read_to_string(SETTINGS_PATH) {
        Ok(text) => match ron::from_str(&text) {
            Ok(settings) => settings,
            Err(e) => {
                eprintln!("Failed to parse {SETTINGS_PATH}: {e}. Using defaults.");
                Settings::default()
            }
        },
        Err(e) => {
            eprintln!("Failed to read {SETTINGS_PATH}: {e}. Using defaults.");
            Settings::default()
        }
    }
}
