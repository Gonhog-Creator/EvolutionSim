use bevy::prelude::*;

/// Top-level application flow.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, States)]
pub enum AppState {
    #[default]
    Menu,
    InGame,
}

/// Pause flag, only meaningful while `InGame`.
#[derive(Resource, Default)]
pub struct Paused(pub bool);

/// Live simulation statistics, surfaced by the HUD and the save logger.
#[derive(Resource, Default)]
pub struct SimStats {
    pub population: usize,
    pub elapsed: f32,
    pub births: u64,
    pub deaths: u64,
}

/// Debug zone visibility toggles.
#[derive(Resource, Default)]
pub struct DebugZones {
    pub show_plant_zones: bool,
    pub show_nutrients: bool,
    pub show_temperature: bool,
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
