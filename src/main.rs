use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use evolution_sim::{
    analytics, camera, charts, config, creature_inspect, lighting, plants, save, sim, state, ui,
    world, world_gen, world_mesh,
};
use std::time::Duration;

// Keep saves and settings outside a read-only macOS application bundle.
// A checkout launched by cargo retains its normal working directory.
#[cfg(target_os = "macos")]
fn prepare_mac_app() -> std::io::Result<Option<String>> {
    let executable = std::env::current_exe()?;
    if !executable.ends_with("Contents/MacOS/EvolutionSim") {
        return Ok(None);
    }
    let assets = executable
        .ancestors()
        .nth(2)
        .unwrap()
        .join("Resources/assets");
    let home = std::env::var_os("HOME").ok_or_else(|| std::io::Error::other("Missing home"))?;
    let data = std::path::PathBuf::from(home).join("Library/Application Support/EvolutionSim");
    std::fs::create_dir_all(data.join("assets/config"))?;
    let settings = data.join(config::SETTINGS_PATH);
    if !settings.exists() {
        std::fs::copy(assets.join("config/settings.ron"), settings)?;
    }
    std::env::set_current_dir(data)?;
    Ok(Some(assets.to_string_lossy().into_owned()))
}

fn main() {
    #[cfg(target_os = "macos")]
    let bundled_assets = prepare_mac_app().expect("Could not open EvolutionSim data folder");
    #[cfg(target_os = "windows")]
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
        && dir.join(config::SETTINGS_PATH).is_file()
    {
        std::env::set_current_dir(dir).expect("Could not open EvolutionSim folder");
    }
    let plugins = DefaultPlugins;
    #[cfg(target_os = "macos")]
    let plugins = if let Some(file_path) = bundled_assets {
        plugins.set(AssetPlugin {
            file_path,
            ..default()
        })
    } else {
        plugins.build()
    };
    let settings = config::load_settings();

    App::new()
        .add_plugins(plugins.set(WindowPlugin {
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
            lighting::EntityLightPlugin,
        ))
        .run();
}
