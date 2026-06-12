use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};

mod camera;
mod components;
mod config;
mod sim;
mod spatial;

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
        .insert_resource(settings)
        .add_plugins((camera::CameraPlugin, sim::SimulationPlugin))
        .run();
}
