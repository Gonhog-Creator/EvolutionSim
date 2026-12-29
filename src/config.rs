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
    /// Kept only until the ocean is made. Saves hold the tiles themselves.
    #[serde(default)]
    pub map: crate::world_gen::Map,
    /// Seed the new ocean with life too small to draw. Kept only until then.
    #[serde(default)]
    pub plankton: bool,
    /// Keep minerals and edible matter apart, with plankton and heritable microbes only. Kept only
    /// until the ocean is made.
    #[serde(default)]
    pub minerals: bool,
    pub world_width: f32,
    pub world_height: f32,
    pub world_tiles_width: usize,
    pub world_tiles_height: usize,
    pub population_cap: usize,
    #[serde(default = "default_autosave_enabled")]
    pub autosave_enabled: bool,
    #[serde(default = "default_autosave_interval_seconds")]
    pub autosave_interval_seconds: f32,
    #[serde(default = "default_autosave_slots")]
    pub autosave_slots: usize,
}

fn default_autosave_enabled() -> bool {
    true
}

fn default_autosave_interval_seconds() -> f32 {
    300.0
}

fn default_autosave_slots() -> usize {
    3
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
                map: crate::world_gen::Map::Chambers,
                plankton: false,
                minerals: false,
                world_width: 2400.0,
                world_height: 2400.0,
                world_tiles_width: 120,
                world_tiles_height: 120,
                population_cap: 500,
                autosave_enabled: true,
                autosave_interval_seconds: 300.0,
                autosave_slots: 3,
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
