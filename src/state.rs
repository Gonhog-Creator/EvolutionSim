use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::collections::HashMap;
use std::time::Duration;

/// Top-level application flow.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, States)]
pub enum AppState {
    #[default]
    Menu,
    WorldGen,
    LoadSave,
    InGame,
}

/// Pause flag, only meaningful while `InGame`.
#[derive(Resource, Default)]
pub struct Paused(pub bool);

/// Whether the full pause menu overlay is open. Separate from `Paused` so the
/// game can be paused (e.g. with Space) without showing the menu.
#[derive(Resource, Default)]
pub struct PauseMenuOpen(pub bool);

/// Live simulation statistics, surfaced by the HUD and the save logger.
#[derive(Resource, Default, Clone, Serialize, Deserialize)]
pub struct SimStats {
    pub population: usize,
    pub elapsed: f32,
    pub births: u64,
    pub deaths: u64,
    pub starvation_deaths: u64,
    pub age_deaths: u64,
    pub combat_deaths: u64,
    pub food_eaten: f32,
    pub meat_eaten: f32,
    pub nutrients_eaten: f32,
    pub buds_grown: u64,
    pub biogenesis: u64,
}

/// Ring-buffer event log for debug analysis.
#[derive(Resource)]
pub struct SimLog {
    pub entries: VecDeque<String>,
    pub max_entries: usize,
}

impl Default for SimLog {
    fn default() -> Self {
        Self {
            entries: VecDeque::with_capacity(4096),
            max_entries: 4096,
        }
    }
}

impl SimLog {
    pub fn push(&mut self, elapsed: f32, msg: &str) {
        let line = format!("[t={:.1}s] {}", elapsed, msg);
        if self.entries.len() >= self.max_entries {
            self.entries.pop_front();
        }
        self.entries.push_back(line);
    }
}

/// Debug zone visibility toggles.
#[derive(Resource, Default)]
pub struct DebugZones {
    pub show_plant_zones: bool,
    pub show_nutrients: bool,
    pub show_temperature: bool,
    pub show_light: bool,
}

/// Debug menu open state.
#[derive(Resource, Default)]
pub struct DebugMenuOpen(pub bool);

/// Real-time UPS tracker based on actual frame delta times (like Factorio).
/// Measures the simulation's ability to keep up, not just FixedUpdate step count.
#[derive(Resource)]
pub struct UpsTracker {
    pub current: f32,
    pub history: [f32; 60],
    pub history_idx: usize,
    pub accumulated_time: f32,
    pub frame_count: u32,
}

impl Default for UpsTracker {
    fn default() -> Self {
        Self {
            current: 60.0,
            history: [60.0; 60],
            history_idx: 0,
            accumulated_time: 0.0,
            frame_count: 0,
        }
    }
}

/// Simulation speed multiplier. Normal=1.0, Fast=3.0, Ultrafast=10.0.
#[derive(Resource, Default)]
pub struct SimSpeed(pub f32);

/// Run condition: simulation systems tick only while in-game and not paused.
pub fn sim_active(state: Res<State<AppState>>, paused: Res<Paused>) -> bool {
    *state.get() == AppState::InGame && !paused.0
}

/// Per-system execution times for the debug profiler display.
#[derive(Resource, Default)]
pub struct SystemTimings(pub HashMap<String, Duration>);

impl SystemTimings {
    pub fn record(&mut self, name: &str, duration: Duration) {
        self.0.insert(name.to_string(), duration);
    }
}
