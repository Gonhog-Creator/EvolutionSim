//! Menu screen renderer — captures the egui menu/world-gen/load screens
//! for visual verification.
//!
//! Run with: `cargo run --release --bin render_menu -- <state> <out.png>`
//! where <state> is menu | worldgen | loadsave (default: menu).

use std::time::Duration;

use bevy::prelude::*;

use evolution_sim::analytics::AnalyticsData;
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::state::AppState;

fn main() {
    let mut args = std::env::args().skip(1);
    let which = args.next().unwrap_or_else(|| "menu".to_string());
    let out = args
        .next()
        .unwrap_or_else(|| "test_output/menu.png".to_string());
    let state = match which.as_str() {
        "worldgen" => AppState::WorldGen,
        "loadsave" => AppState::LoadSave,
        _ => AppState::Menu,
    };

    let settings = evolution_sim::config::load_settings();
    let mut app = preview_app("Menu Preview", 1280, 720, Color::BLACK);
    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(settings)
        .init_state::<AppState>()
        .insert_state(state)
        .init_resource::<evolution_sim::state::Paused>()
        .init_resource::<evolution_sim::state::SimStats>()
        .init_resource::<evolution_sim::state::SimLog>()
        .init_resource::<evolution_sim::state::SystemTimings>()
        .init_resource::<evolution_sim::state::PerformanceMetrics>()
        .init_resource::<AnalyticsData>()
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .insert_resource({
            let mut vt = Time::<bevy::time::Virtual>::default();
            vt.set_max_delta(Duration::from_secs_f32(1.0 / 30.0));
            vt
        })
        .add_plugins((
            evolution_sim::ui::UiPlugin,
            evolution_sim::save::SavePlugin,
            evolution_sim::charts::ChartsPlugin,
            evolution_sim::world_gen::WorldGenPlugin,
        ))
        .insert_resource(capture_after(30, out));
    app.run();
}
