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

/// Run condition: simulation systems tick only while in-game and not paused.
pub fn sim_active(state: Res<State<AppState>>, paused: Res<Paused>) -> bool {
    *state.get() == AppState::InGame && !paused.0
}
