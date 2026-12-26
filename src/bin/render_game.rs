//! The complete game with its interface after a stretch of live simulation.
//!
//! Run with: `cargo run --release --bin render_game -- <seconds> <out.png>`
//! PREVIEW_JOINTED, PREVIEW_ENERGY, PREVIEW_MICROBES and PREVIEW_COLONIES set to 1 turn on the experimental rules.
//! PREVIEW_ZOOM=0.2 selects the most central animal and shows it at that camera scale.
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
        .insert_resource(jointed::JointedWorld(on("PREVIEW_JOINTED")))
        .insert_resource(budget::RealEnergy(on("PREVIEW_ENERGY")))
        .insert_resource({
            let mut r = microbes::LivingMicrobes::new(on("PREVIEW_MICROBES"));
            r.colonies = on("PREVIEW_COLONIES");
            r
        })
        .add_systems(
            PostUpdate,
            close_up.before(bevy::transform::TransformSystems::Propagate),
        )
        .add_systems(Update, (run, preview::capture_preview.run_if(ready)))
        .run();
}

fn on(name: &str) -> bool {
    std::env::var(name).as_deref() == Ok("1")
}

/// Simulated seconds to reach before the screenshot.
#[derive(Resource)]
struct Until(f32);

fn ready(until: Res<Until>, stats: Res<SimStats>) -> bool {
    stats.elapsed >= until.0
}

fn close_up(
    mut selected: ResMut<creature_inspect::SelectedCreature>,
    animals: Query<(Entity, &components::Position), With<components::Creature>>,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Some(zoom) = std::env::var("PREVIEW_ZOOM")
        .ok()
        .and_then(|v| v.parse().ok())
    else {
        return;
    };
    if !selected.0.is_some_and(|e| animals.contains(e)) {
        selected.0 = animals
            .iter()
            .min_by(|a, b| a.1.0.length().total_cmp(&b.1.0.length()))
            .map(|(e, _)| e);
    }
    if let Some((_, at)) = selected.0.and_then(|e| animals.get(e).ok()) {
        camera.0.translation = at.0.extend(camera.0.translation.z);
    }
    if let Projection::Orthographic(o) = &mut *camera.1 {
        o.scale = zoom;
    }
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
