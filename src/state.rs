use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::collections::VecDeque;
use std::time::Duration;

/// Top-level application flow.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, States)]
pub enum AppState {
    #[default]
    Menu,
    Lab,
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

/// Whether we're in test scenario mode and which scenario is active.
#[derive(Resource, Default, Clone, Copy)]
pub enum TestScenarioMode {
    #[default]
    None,
    PlantDiversity,
}

/// Live simulation statistics, surfaced by the HUD and the save logger.
#[derive(Resource, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SimStats {
    pub population: usize,
    pub herbivores: usize,
    pub omnivores: usize,
    pub carnivores: usize,
    pub microbes: usize,
    pub elapsed: f32,
    /// Exact accumulated fixed-step durations. Old saves seed this from elapsed.
    pub elapsed_ns: u64,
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

impl SimStats {
    pub fn advance_clock(&mut self, step: Duration) {
        if self.elapsed_ns == 0 && self.elapsed > 0. {
            self.elapsed_ns = (self.elapsed as f64 * 1e9).round() as u64;
        }
        self.elapsed_ns = self.elapsed_ns.saturating_add(step.as_nanos() as u64);
        self.elapsed = Duration::from_nanos(self.elapsed_ns).as_secs_f32();
    }
}

#[test]
fn clock_advances_even_after_many_days() {
    let mut stats = SimStats {
        elapsed: 524288.,
        ..default()
    };
    let step = Duration::from_nanos(16_666_667);
    for _ in 0..60 {
        stats.advance_clock(step);
    }
    assert_eq!(stats.elapsed, 524289.);
    let mut loaded: SimStats = ron::from_str(&ron::to_string(&stats).unwrap()).unwrap();
    loaded.advance_clock(step);
    assert_eq!(loaded.elapsed_ns, stats.elapsed_ns + 16_666_667);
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
    pub show_plankton: bool,
    pub show_temperature: bool,
    pub show_light: bool,
    pub show_currents: bool,
}

/// Debug menu open state.
#[derive(Resource, Default)]
pub struct DebugMenuOpen(pub bool);

/// Flag raised by the tile creator to request a terrain mesh rebuild.
#[derive(Resource, Default)]
pub struct TerrainMeshDirty(pub bool);

/// Set to true while the tile creator is active so left-drag pans the camera.
#[derive(Resource, Default)]
pub struct DisableCameraDrag(pub bool);

/// Fixed updates per wall second, with frame latency measured independently.
#[derive(Resource)]
pub struct UpsTracker {
    pub current: f32,
    pub history: [f32; 60],
    pub history_idx: usize,
    pub accumulated_time: f32,
    pub frame_count: u32,
    pub updates: u32,
    pub frame_ms: f32,
    pub clipped_seconds: f64,
}

impl Default for UpsTracker {
    fn default() -> Self {
        Self {
            current: 0.0,
            history: [60.0; 60],
            history_idx: 0,
            accumulated_time: 0.0,
            frame_count: 0,
            updates: 0,
            frame_ms: 0.,
            clipped_seconds: 0.,
        }
    }
}

/// Simulation speed multiplier. Normal=1.0, Fast=3.0, Ultrafast=10.0.
#[derive(Resource)]
pub struct SimSpeed(pub f32);

impl Default for SimSpeed {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Run condition: simulation systems tick only while in-game and not paused.
pub fn sim_active(state: Res<State<AppState>>, paused: Res<Paused>) -> bool {
    *state.get() == AppState::InGame && !paused.0
}

/// Accumulated timing statistics for a single system over one sampling window.
#[derive(Default, Clone, Copy)]
pub struct AccumulatedTiming {
    pub sum: Duration,
    pub count: u32,
    pub max: Duration,
    pub min: Duration,
}

impl AccumulatedTiming {
    pub fn add(&mut self, duration: Duration) {
        self.sum += duration;
        self.count += 1;
        if duration > self.max {
            self.max = duration;
        }
        if duration < self.min || self.count == 1 {
            self.min = duration;
        }
    }

    pub fn mean(&self) -> Duration {
        if self.count == 0 {
            Duration::ZERO
        } else {
            self.sum / self.count
        }
    }
}

/// Per-system execution times for the debug profiler display, plus an
/// accumulator used to build historical performance metrics.
#[derive(Resource, Default)]
pub struct SystemTimings {
    pub current: HashMap<String, Duration>,
    pub accumulated: HashMap<String, AccumulatedTiming>,
}

impl SystemTimings {
    pub fn record(&mut self, name: &str, duration: Duration) {
        self.current.insert(name.to_string(), duration);
        self.accumulated
            .entry(name.to_string())
            .or_default()
            .add(duration);
    }

    /// Drain the accumulated timings and return them, resetting the accumulator.
    pub fn take_accumulated(&mut self) -> HashMap<String, AccumulatedTiming> {
        std::mem::take(&mut self.accumulated)
    }
}

/// Historical performance metrics. Sampled once per simulated second and
/// written to `logs/performance.csv`. Each field is a TimeSeries so the data
/// can be graphed in the charts window.
#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceMetrics {
    pub ups: crate::analytics::TimeSeries,
    pub frame_time_ms: crate::analytics::TimeSeries,
    pub total_entities: crate::analytics::TimeSeries,
    pub creatures: crate::analytics::TimeSeries,
    pub plants: crate::analytics::TimeSeries,
    pub microbes: crate::analytics::TimeSeries,
    pub food_buds: crate::analytics::TimeSeries,
    pub stems: crate::analytics::TimeSeries,
    pub sensor_ms: crate::analytics::TimeSeries,
    pub motor_ms: crate::analytics::TimeSeries,
    pub neural_ai_ms: crate::analytics::TimeSeries,
    pub neural_ai_fixed_ms: crate::analytics::TimeSeries,
    pub neural_ai_neat_ms: crate::analytics::TimeSeries,
    pub movement_ms: crate::analytics::TimeSeries,
    pub forage_ms: crate::analytics::TimeSeries,
    pub metabolism_ms: crate::analytics::TimeSeries,
    pub signal_ms: crate::analytics::TimeSeries,
    pub neural_attack_ms: crate::analytics::TimeSeries,
    pub attack_ms: crate::analytics::TimeSeries,
    pub reproduction_ms: crate::analytics::TimeSeries,
    pub death_ms: crate::analytics::TimeSeries,
    pub microbe_ms: crate::analytics::TimeSeries,
    pub stats_ms: crate::analytics::TimeSeries,
    pub spatial_hash_ms: crate::analytics::TimeSeries,
    pub light_grid_ms: crate::analytics::TimeSeries,
    pub step_signals_ms: crate::analytics::TimeSeries,
    pub world_physics_ms: crate::analytics::TimeSeries,
    pub sync_transforms_ms: crate::analytics::TimeSeries,
    pub avg_neat_nodes: crate::analytics::TimeSeries,
    pub avg_neat_connections: crate::analytics::TimeSeries,
    pub neat_species_count: crate::analytics::TimeSeries,
    pub save_ms: crate::analytics::TimeSeries,
    pub plant_ms: crate::analytics::TimeSeries,
    pub ui_ms: crate::analytics::TimeSeries,
    pub memory_formation_ms: crate::analytics::TimeSeries,
    pub memory_decay_ms: crate::analytics::TimeSeries,
}
