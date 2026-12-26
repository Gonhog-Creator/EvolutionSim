//! The complete game with its interface after a stretch of live simulation.
//!
//! Run with: `cargo run --release --bin render_game -- <seconds> <out.png>`
use bevy::prelude::*;
use bevy::window::WindowResolution;
use evolution_sim::state::{AppState, Paused, SimSpeed, SimStats};
use evolution_sim::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds: f32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(20.0);
    let out = args
        .next()
        .unwrap_or_else(|| "test_output/game.png".to_string());
    let mut settings = config::Settings::default();
    settings.simulation.seed = 42;
    let hz = settings.simulation.target_ups;
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Game Preview".into(),
                resolution: WindowResolution::new(1600, 900),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(Time::<Fixed>::from_hz(hz))
        .insert_resource(settings)
        .init_state::<AppState>()
        .insert_state(AppState::InGame)
        .init_resource::<Paused>()
        .init_resource::<SimStats>()
        .init_resource::<state::SimLog>()
        .init_resource::<state::SystemTimings>()
        .init_resource::<state::PerformanceMetrics>()
        .init_resource::<analytics::AnalyticsData>()
        .insert_resource(preview::capture_after(90, out))
        .insert_resource(Until(seconds))
        .add_plugins((
            camera::CameraPlugin,
            world::WorldPlugin,
            sim::SimulationPlugin,
            plants::PlantsPlugin,
            ui::UiPlugin,
            save::SavePlugin,
            charts::ChartsPlugin,
            creature_inspect::CreatureInspectPlugin,
            world_gen::WorldGenPlugin,
            bevy::sprite_render::Material2dPlugin::<world_mesh::TerrainMaterial>::default(),
            lighting::EntityLightPlugin,
        ))
        .add_systems(Update, (run, preview::capture_preview.run_if(ready)))
        .run();
}

/// Simulated seconds to reach before the screenshot.
#[derive(Resource)]
struct Until(f32);

fn ready(until: Res<Until>, stats: Res<SimStats>) -> bool {
    stats.elapsed >= until.0
}

fn run(
    mut paused: ResMut<Paused>,
    mut speed: ResMut<SimSpeed>,
    mut welcome: ResMut<ui::onboarding::OnboardingState>,
) {
    welcome.show_onboarding = false;
    paused.0 = false;
    speed.0 = 10.0;
}
