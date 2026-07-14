use crate::config::Settings;
use crate::state::DisableCameraDrag;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy_egui::EguiContexts;

const PAN_SPEED: f32 = 500.0; // world units per second at scale 1.0
const ZOOM_STEP: f32 = 0.03; // lowered for trackpad smoothness
const KEY_ZOOM_STEP: f32 = 0.1;
const MAX_SCALE: f32 = 25.0;
/// How many tiles of margin beyond the world border the camera can show.
const VIEWPORT_MARGIN_TILES: f32 = 10.0;
/// Screen-space pixel distance the mouse must travel while held down before
/// a left-click is treated as a drag instead of a click (Factorio-style).
const DRAG_THRESHOLD_PX: f32 = 6.0;
/// Distance from the window edge where a left-click is ignored as a drag start.
/// This prevents dragging the map when grabbing the OS window-resize handles.
const WINDOW_RESIZE_MARGIN_PX: f32 = 8.0;

/// Clamp the camera center so the visible viewport stays within the world
/// bounds plus `VIEWPORT_MARGIN_TILES`. Keeps the "black box" border on screen
/// even when zoomed or panned.
fn clamp_camera_position(
    transform: &mut Transform,
    projection: &Projection,
    settings: &Settings,
    window: &Window,
) {
    let world_w = settings.simulation.world_width;
    let world_h = settings.simulation.world_height;
    let tile_w = world_w / settings.simulation.world_tiles_width as f32;
    let tile_h = world_h / settings.simulation.world_tiles_height as f32;
    let margin = VIEWPORT_MARGIN_TILES * tile_w.max(tile_h);

    let half_world_w = world_w / 2.0 + margin;
    let half_world_h = world_h / 2.0 + margin;

    let scale = match projection {
        Projection::Orthographic(ortho) => ortho.scale,
        _ => 1.0,
    };

    let viewport_w = window.width();
    let viewport_h = window.height();
    let half_view_w = viewport_w / (2.0 * scale);
    let half_view_h = viewport_h / (2.0 * scale);

    let min_x = -half_world_w + half_view_w;
    let max_x = half_world_w - half_view_w;
    let min_y = -half_world_h + half_view_h;
    let max_y = half_world_h - half_view_h;

    if min_x <= max_x {
        transform.translation.x = transform.translation.x.clamp(min_x, max_x);
    } else {
        transform.translation.x = 0.0;
    }
    if min_y <= max_y {
        transform.translation.y = transform.translation.y.clamp(min_y, max_y);
    } else {
        transform.translation.y = 0.0;
    }
}

/// Tracks whether the left mouse button is currently panning the camera.
/// Other systems (e.g. creature/food selection) read `dragging` on the
/// frame the button is released to decide whether to treat it as a click.
#[derive(Resource, Default)]
pub struct CameraDragState {
    press_pos: Option<Vec2>,
    last_pos: Option<Vec2>,
    pub dragging: bool,
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraDragState>()
            .add_systems(Startup, spawn_camera)
            .add_systems(Update, (pan_camera, zoom_camera, drag_camera));
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

/// Left-click-and-drag panning. Tracks cursor movement since the button was
/// pressed; only starts panning once it exceeds `DRAG_THRESHOLD_PX`, so a
/// simple click-and-release still passes through to selection systems.
pub fn drag_camera(
    mouse_input: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    settings: Res<Settings>,
    mut egui_ctx: EguiContexts,
    mut drag_state: ResMut<CameraDragState>,
    disable_drag: Res<DisableCameraDrag>,
    mut query: Query<(&mut Transform, &Projection), With<Camera2d>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };

    if disable_drag.0 {
        drag_state.dragging = false;
        drag_state.press_pos = None;
        drag_state.last_pos = None;
        return;
    }

    if mouse_input.just_pressed(MouseButton::Left) {
        let egui_wants_pointer = egui_ctx
            .ctx_mut()
            .map(|ctx| ctx.wants_pointer_input())
            .unwrap_or(false);
        drag_state.dragging = false;
        if egui_wants_pointer {
            drag_state.press_pos = None;
            drag_state.last_pos = None;
            return;
        }
        if let Some(pos) = window.cursor_position() {
            let w = window.width();
            let h = window.height();
            let margin = WINDOW_RESIZE_MARGIN_PX;
            if pos.x < margin || pos.x > w - margin || pos.y < margin || pos.y > h - margin {
                drag_state.press_pos = None;
                drag_state.last_pos = None;
                return;
            }
            drag_state.press_pos = Some(pos);
            drag_state.last_pos = Some(pos);
        }
        return;
    }

    if mouse_input.pressed(MouseButton::Left) {
        let (Some(press_pos), Some(last_pos)) = (drag_state.press_pos, drag_state.last_pos) else {
            return;
        };
        let Some(cursor_pos) = window.cursor_position() else {
            return;
        };

        if !drag_state.dragging {
            if (cursor_pos - press_pos).length() < DRAG_THRESHOLD_PX {
                return;
            }
            drag_state.dragging = true;
        }

        let delta_screen = cursor_pos - last_pos;
        drag_state.last_pos = Some(cursor_pos);

        for (mut transform, projection) in query.iter_mut() {
            let scale = match projection {
                Projection::Orthographic(ortho) => ortho.scale,
                _ => 1.0,
            };
            // Screen space is y-down; world space is y-up.
            transform.translation.x -= delta_screen.x * scale;
            transform.translation.y += delta_screen.y * scale;
            clamp_camera_position(&mut transform, projection, &settings, window);
        }
        return;
    }

    if mouse_input.just_released(MouseButton::Left) {
        drag_state.press_pos = None;
        drag_state.last_pos = None;
        // `dragging` is intentionally left as-is here: selection systems check
        // it on this same release frame to know whether to treat the release
        // as a click. It gets reset on the next `just_pressed`.
    }
}

fn pan_camera(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    settings: Res<Settings>,
    windows: Query<&Window>,
    mut query: Query<(&mut Transform, &Projection), With<Camera2d>>,
) {
    let mut dir = Vec2::ZERO;
    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        dir.y += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        dir.y -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        dir.x -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        dir.x += 1.0;
    }
    if dir == Vec2::ZERO {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };

    for (mut transform, projection) in query.iter_mut() {
        let scale = match projection {
            Projection::Orthographic(ortho) => ortho.scale,
            _ => 1.0,
        };
        let delta = dir.normalize() * PAN_SPEED * scale * time.delta_secs();
        transform.translation += delta.extend(0.0);
        clamp_camera_position(&mut transform, projection, &settings, window);
    }
}

fn zoom_camera(
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    windows: Query<&Window>,
    mut egui_ctx: EguiContexts,
    mut query: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    // Don't zoom the game map when egui is using the pointer (e.g. charts or resize handles).
    if let Ok(ctx) = egui_ctx.ctx_mut()
        && ctx.wants_pointer_input()
    {
        return;
    }

    let scroll_delta = scroll.delta.y;
    let key_zoom = if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
        -1.0
    } else if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        1.0
    } else {
        0.0
    };

    if scroll_delta == 0.0 && key_zoom == 0.0 {
        return;
    }

    // Compute min scale so the viewport can show at most VIEWPORT_MARGIN_TILES beyond the world border.
    let world_w = settings.simulation.world_width;
    let world_h = settings.simulation.world_height;
    let tile_w = world_w / settings.simulation.world_tiles_width as f32;
    let tile_h = world_h / settings.simulation.world_tiles_height as f32;
    let margin = VIEWPORT_MARGIN_TILES * tile_w.max(tile_h);
    let max_view_w = world_w + margin * 2.0;
    let max_view_h = world_h + margin * 2.0;

    let Ok(window) = windows.single() else {
        return;
    };
    let viewport_w = window.width();
    let viewport_h = window.height();
    let cursor_pos = window.cursor_position();

    // min_scale = smallest scale where the viewport still fits within max_view bounds.
    let min_scale = (viewport_w / max_view_w)
        .max(viewport_h / max_view_h)
        .max(0.05);

    for (mut transform, mut projection) in query.iter_mut() {
        if let Projection::Orthographic(ortho) = &mut *projection {
            let old_scale = ortho.scale;
            let scroll_factor = if scroll_delta != 0.0 {
                1.0 - scroll_delta * ZOOM_STEP
            } else {
                1.0
            };
            let key_factor = if key_zoom != 0.0 {
                1.0 - key_zoom * KEY_ZOOM_STEP
            } else {
                1.0
            };
            let new_scale = (old_scale * scroll_factor * key_factor).clamp(min_scale, MAX_SCALE);

            // Shift the camera so the world point under the cursor stays fixed
            // as the scale changes, instead of zooming into the screen center.
            if let Some(cursor) = cursor_pos {
                let offset = Vec2::new(cursor.x - viewport_w / 2.0, viewport_h / 2.0 - cursor.y);
                let shift = offset * (old_scale - new_scale);
                transform.translation.x += shift.x;
                transform.translation.y += shift.y;
            }

            ortho.scale = new_scale;
            clamp_camera_position(&mut transform, &projection, &settings, window);
        }
    }
}
