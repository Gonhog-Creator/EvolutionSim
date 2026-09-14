use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use std::time::Duration;

mod analytics;
mod biomes;
mod camera;
mod charts;
mod components;
mod config;
mod creature_ai;
mod creature_inspect;
mod genome;
mod neat;
mod neural;
mod plant_growth;
mod plants;
mod save;
mod sim;
mod spatial;
mod state;
mod test_scenarios;
#[cfg(test)]
mod testing;
mod ui;
mod world;
mod world_gen;
mod world_mesh;

fn main() {
    let settings = config::load_settings();

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Evolution Sim".into(),
                resolution: WindowResolution::new(
                    settings.graphics.width as u32,
                    settings.graphics.height as u32,
                ),
                present_mode: if settings.graphics.vsync {
                    PresentMode::AutoVsync
                } else {
                    PresentMode::AutoNoVsync
                },
                ..default()
            }),
            ..default()
        }))
        .insert_resource(Time::<Fixed>::from_hz(settings.simulation.target_ups))
        .insert_resource({
            let mut virtual_time = Time::<bevy::time::Virtual>::default();
            virtual_time.set_max_delta(Duration::from_secs_f32(
                2.0 / settings.simulation.target_ups as f32,
            ));
            virtual_time
        })
        .insert_resource(settings)
        .init_state::<state::AppState>()
        .init_resource::<state::Paused>()
        .init_resource::<state::SimStats>()
        .init_resource::<state::SimLog>()
        .init_resource::<state::SystemTimings>()
        .init_resource::<state::PerformanceMetrics>()
        .init_resource::<analytics::AnalyticsData>()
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
        ))
        .run();
}
