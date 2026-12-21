use crate::config::Settings;
use crate::state::DisableCameraDrag;
use crate::ui::hotkeys::world_input_enabled;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy_egui::EguiContexts;

const PAN_SPEED: f32 = 500.0; // world units per second at scale 1.0
const MAX_SCALE: f32 = 4.0;
const MIN_SCALE: f32 = 0.15;
/// Screen-space pixel distance the mouse must travel while held down before
/// a left-click is treated as a drag instead of a click (Factorio-style).
const DRAG_THRESHOLD_PX: f32 = 6.0;
/// Distance from the window edge where a left-click is ignored as a drag start.
/// This prevents dragging the map when grabbing the OS window-resize handles.
const WINDOW_RESIZE_MARGIN_PX: f32 = 8.0;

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
            .add_systems(
                Update,
                (
                    (pan_camera, zoom_camera, drag_camera).run_if(world_input_enabled),
                    cancel_drag.run_if(not(world_input_enabled)),
                    clamp_camera_position
                        .after(pan_camera)
                        .after(zoom_camera)
                        .after(drag_camera),
                ),
            );
    }
}

// Prevent a held mouse button from resuming an old drag after a modal closes.
fn cancel_drag(mut drag: ResMut<CameraDragState>) {
    if drag.press_pos.is_some() || drag.dragging {
        *drag = default();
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

    for (mut transform, projection) in query.iter_mut() {
        let scale = match projection {
            Projection::Orthographic(ortho) => ortho.scale,
            _ => 1.0,
        };
        let delta = dir.normalize() * PAN_SPEED * scale * time.delta_secs();
        transform.translation += delta.extend(0.0);
    }
}

fn zoom_translation_shift(
    cursor: Vec2,
    viewport_size: Vec2,
    old_scale: f32,
    new_scale: f32,
) -> Vec2 {
    let offset = Vec2::new(
        cursor.x - viewport_size.x * 0.5,
        viewport_size.y * 0.5 - cursor.y,
    );
    offset * (old_scale - new_scale)
}

fn clamp_camera_translation(
    translation: Vec2,
    world_size: Vec2,
    viewport_size: Vec2,
    scale: f32,
) -> Vec2 {
    let limit = world_size * 0.5 + viewport_size * scale * 0.5;
    translation.clamp(-limit, limit)
}

fn clamp_camera_position(
    settings: Res<Settings>,
    windows: Query<&Window>,
    mut query: Query<(&mut Transform, &Projection), With<Camera2d>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let viewport_size = Vec2::new(window.width(), window.height());
    let world_size = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    for (mut transform, projection) in query.iter_mut() {
        let Projection::Orthographic(ortho) = projection else {
            continue;
        };
        let clamped = clamp_camera_translation(
            transform.translation.truncate(),
            world_size,
            viewport_size,
            ortho.scale,
        );
        transform.translation.x = clamped.x;
        transform.translation.y = clamped.y;
    }
}

fn wheel_scale(scale: f32, lines: f32) -> f32 {
    (scale * 1.24_f32.powf(-lines)).clamp(MIN_SCALE, MAX_SCALE)
}

fn zoom_camera(
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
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
        1.0
    } else if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        -1.0
    } else {
        0.0
    };

    if scroll_delta == 0.0 && key_zoom == 0.0 {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let viewport_w = window.width();
    let viewport_h = window.height();
    let cursor_pos = window.cursor_position();

    for (mut transform, mut projection) in query.iter_mut() {
        if let Projection::Orthographic(ortho) = &mut *projection {
            let old_scale = ortho.scale;
            let lines = match scroll.unit {
                bevy::input::mouse::MouseScrollUnit::Line => scroll_delta,
                bevy::input::mouse::MouseScrollUnit::Pixel => scroll_delta / 48.,
            };
            let new_scale = wheel_scale(old_scale, lines + key_zoom);
            // Shift the camera so the world point under the cursor stays fixed
            // as the scale changes, instead of zooming into the screen center.
            // world_x = camera_center + screen_offset * scale, so the shift to
            // keep world_x fixed is screen_offset * (old_scale - new_scale).
            if let Some(cursor) = cursor_pos {
                let shift = zoom_translation_shift(
                    cursor,
                    Vec2::new(viewport_w, viewport_h),
                    old_scale,
                    new_scale,
                );
                transform.translation.x += shift.x;
                transform.translation.y += shift.y;
            }

            ortho.scale = new_scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reciprocal_zoom() {
        assert!((wheel_scale(wheel_scale(1., 4.), -4.) - 1.).abs() < 0.00001);
        assert_eq!(wheel_scale(MAX_SCALE, 16.), MIN_SCALE);
    }
    #[test]
    fn zoom_shift_preserves_world_point_under_cursor() {
        let cursor = Vec2::new(700.0, 200.0);
        let viewport = Vec2::new(1000.0, 600.0);
        let camera_before = Vec2::new(50.0, -25.0);
        let old_scale = 2.0;
        let new_scale = 0.5;
        let screen_offset = Vec2::new(cursor.x - viewport.x * 0.5, viewport.y * 0.5 - cursor.y);
        let world_before = camera_before + screen_offset * old_scale;
        let camera_after =
            camera_before + zoom_translation_shift(cursor, viewport, old_scale, new_scale);
        let world_after = camera_after + screen_offset * new_scale;
        assert!(world_before.abs_diff_eq(world_after, 1e-5));
    }

    #[test]
    fn camera_translation_is_limited_to_world_plus_half_viewport() {
        let clamped = clamp_camera_translation(
            Vec2::new(10_000.0, -10_000.0),
            Vec2::new(2400.0, 2400.0),
            Vec2::new(1280.0, 720.0),
            1.0,
        );
        assert_eq!(clamped, Vec2::new(1840.0, -1560.0));
    }
}
