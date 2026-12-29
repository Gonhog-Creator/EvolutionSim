//! Legacy (non-egui) gameplay systems and shared resources.
//!
//! The Bevy UI implementation was removed in P4-11. This file retains only the
//! non-rendering systems still needed: frame-time tracking, the tile painter's
//! world mutation, camera-drag gating while painting, and game-start pause.

#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use bevy::prelude::*;
use bevy_egui::EguiContexts;

use crate::config::Settings;
use crate::state::{
    AppState, DisableCameraDrag, PauseMenuOpen, Paused, SimSpeed, TerrainMeshDirty, UpsTracker,
};
use crate::world::{TileKind, WorldGrid};

/// Brush sizes for the debug tile painter.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TileBrush {
    #[default]
    Single,
    Small,
    Medium,
    Large,
}

impl TileBrush {
    pub fn radius(self) -> i32 {
        match self {
            TileBrush::Single => 0,
            TileBrush::Small => 1,
            TileBrush::Medium => 2,
            TileBrush::Large => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TileBrush::Single => "1x1",
            TileBrush::Small => "3x3",
            TileBrush::Medium => "5x5",
            TileBrush::Large => "7x7",
        }
    }
}

/// State for the debug tile painter (configured in the egui Layers tab).
#[derive(Resource)]
pub struct DebugTileCreator {
    pub active: bool,
    pub selected_tile: TileKind,
    pub selected_brush: TileBrush,
}

impl Default for DebugTileCreator {
    fn default() -> Self {
        Self {
            active: false,
            selected_tile: TileKind::Water,
            selected_brush: TileBrush::default(),
        }
    }
}

/// Wall-clock time when the application started. Used for performance exports.
#[derive(Resource)]
pub struct AppStartTime(pub std::time::Instant);

impl Default for AppStartTime {
    fn default() -> Self {
        Self(std::time::Instant::now())
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        super::walls::install(app);
        super::progress::install(app);
        super::recap::install(app);
        super::find_life::install(app);
        super::falls::install(app);
        super::carry::install(app);
        super::markers::install(app);
        super::ancestry::install(app);
        super::layers::install(app);
        super::tank::install(app);
        app.init_resource::<AppStartTime>()
            .init_resource::<crate::state::DebugMenuOpen>()
            .init_resource::<DisableCameraDrag>()
            .init_resource::<TerrainMeshDirty>()
            .init_resource::<UpsTracker>()
            .init_resource::<SimSpeed>()
            .init_resource::<PauseMenuOpen>()
            .init_resource::<DebugTileCreator>()
            .init_resource::<crate::state::TestScenarioMode>()
            .add_systems(OnEnter(AppState::InGame), start_paused)
            .add_systems(FixedLast, count_update.run_if(crate::state::sim_active))
            .add_systems(
                Update,
                (
                    track_frame_time,
                    (
                        sync_disable_camera_drag,
                        tile_creator_paint,
                        crate::world_mesh::rebuild_terrain_meshes.after(tile_creator_paint),
                    )
                        .run_if(in_state(AppState::InGame)),
                    crate::ui::hotkeys::keyboard_controls,
                ),
            );
    }
}

/// Pause the sim and reset speed when entering the game state.
fn start_paused(
    mut paused: ResMut<Paused>,
    mut menu_open: ResMut<PauseMenuOpen>,
    mut sim_speed: ResMut<SimSpeed>,
) {
    menu_open.0 = false;
    paused.0 = true;
    sim_speed.0 = 1.0;
}

fn count_update(mut tracker: ResMut<UpsTracker>) {
    tracker.updates += 1;
}

fn track_frame_time(
    time: Res<Time<Real>>,
    frame: Res<Time<Virtual>>,
    mut tracker: ResMut<UpsTracker>,
    state: Res<State<AppState>>,
    paused: Res<Paused>,
) {
    if *state.get() != AppState::InGame {
        *tracker = default();
        return;
    }
    if !paused.0 {
        tracker.clipped_seconds += time.delta().saturating_sub(frame.delta()).as_secs_f64();
    }
    tracker.accumulated_time += time.delta_secs();
    tracker.frame_count += 1;
    if tracker.accumulated_time >= 0.5 {
        tracker.frame_ms = 1000. * tracker.accumulated_time / tracker.frame_count as f32;
        let ups = tracker.updates as f32 / tracker.accumulated_time;
        let idx = tracker.history_idx;
        tracker.current = ups;
        tracker.history[idx] = ups;
        tracker.history_idx = (idx + 1) % tracker.history.len();
        tracker.accumulated_time = 0.;
        tracker.frame_count = 0;
        tracker.updates = 0;
    }
}

/// Keep `DisableCameraDrag` in sync with the tile painter's active flag so
/// left-drag paints tiles instead of panning the camera.
fn sync_disable_camera_drag(
    tile_creator: Res<DebugTileCreator>,
    mut disable_drag: ResMut<DisableCameraDrag>,
) {
    disable_drag.0 = developer_terrain_enabled() && tile_creator.active;
}

// ── Tile Painter ─────────────────────────────────────────────────────────────

/// Short display names for each tile kind, used by the egui Layers combo.
pub fn tile_kind_name(kind: TileKind) -> &'static str {
    match kind {
        TileKind::Air => "Air",
        TileKind::Water => "Water",
        TileKind::Stone => "Stone",
        TileKind::Dirt => "Dirt",
        TileKind::Sand => "Sand",
        TileKind::Coral => "Coral",
        TileKind::Ice => "Ice",
        TileKind::Basalt => "Basalt",
        TileKind::Slime => "Slime",
        TileKind::Salt => "Salt",
        TileKind::Glowstone => "Glow",
        TileKind::Magma => "Magma",
        TileKind::PollutedWater => "Polluted",
        TileKind::BrineWater => "Brine",
        TileKind::Insulation => "Insul",
        TileKind::HeatSource => "Heater",
        TileKind::HeatSink => "Cooler",
    }
}

/// Paint tiles with the selected kind + brush on left-click while the painter
/// is enabled in the egui Layers tab.
fn tile_creator_paint(
    mouse_input: Res<ButtonInput<MouseButton>>,
    mut egui_ctx: EguiContexts,
    windows: Query<&Window>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    tile_creator: Res<DebugTileCreator>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    mut dirty: ResMut<TerrainMeshDirty>,
) {
    if !developer_terrain_enabled()
        || !tile_creator.active
        || !mouse_input.pressed(MouseButton::Left)
    {
        return;
    }
    // Don't paint when the pointer is over an egui panel.
    if let Ok(ctx) = egui_ctx.ctx_mut()
        && ctx.wants_pointer_input()
    {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    let Ok((camera, cam_transform)) = camera_query.single() else {
        return;
    };
    let Ok(world_pos) = camera.viewport_to_world_2d(cam_transform, cursor_pos) else {
        return;
    };

    let (tx, ty) = grid.world_to_tile(
        world_pos,
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let radius = tile_creator.selected_brush.radius();

    let mut changed = false;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let nx = tx as i32 + dx;
            let ny = ty as i32 + dy;
            if nx < 0 || nx >= grid.width as i32 || ny < 0 || ny >= grid.height as i32 {
                continue;
            }
            paint_tile(
                &mut grid,
                nx as usize,
                ny as usize,
                tile_creator.selected_tile,
            );
            changed = true;
        }
    }

    if changed {
        dirty.0 = true;
    }
}

pub(crate) fn paint_tile(grid: &mut WorldGrid, x: usize, y: usize, kind: TileKind) {
    grid.kinds_changed();
    let tile = grid.tile_mut(x, y);
    tile.kind = kind;
    tile.heat_source = kind.heat_source_value();
    match kind {
        TileKind::HeatSource => tile.temperature = 80.0,
        TileKind::HeatSink => tile.temperature = -2.0,
        _ => {}
    }
}

#[test]
fn throughput_counts_ticks_separately_from_render_frames() {
    let mut app = App::new();
    app.insert_resource(Time::<Real>::default())
        .insert_resource(Time::<Virtual>::default())
        .insert_resource(State::new(AppState::InGame))
        .init_resource::<Paused>()
        .init_resource::<UpsTracker>()
        .add_systems(FixedLast, count_update)
        .add_systems(Update, track_frame_time);
    let w = app.world_mut();
    w.resource_mut::<Time<Real>>()
        .advance_by(std::time::Duration::from_millis(50));
    w.resource_mut::<Time<Virtual>>()
        .advance_by(std::time::Duration::from_millis(30));
    for _ in 0..10 {
        for _ in 0..3 {
            w.run_schedule(FixedLast);
        }
        w.run_schedule(Update);
    }
    let t = w.resource::<UpsTracker>();
    assert!((t.current - 60.).abs() < 0.001);
    assert!((t.frame_ms - 50.).abs() < 0.001);
    assert!((t.clipped_seconds - 0.2).abs() < 0.0001);
}

/// Keep terrain immutable in ordinary play. Development sessions opt in at startup.
pub(crate) fn developer_terrain_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("EVOLUTIONSIM_DEV_TERRAIN").as_deref() == Ok("1"))
}
