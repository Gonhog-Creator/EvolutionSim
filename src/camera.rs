use crate::config::Settings;
use crate::state::DisableCameraDrag;
use crate::ui::hotkeys::world_input_enabled;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass};

const PAN_SPEED: f32 = 500.0; // world units per second at scale 1.0
const MAX_SCALE: f32 = 4.0;
const MIN_SCALE: f32 = 0.012;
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

/// Part of the window that no panel covers, from 0 to 1 across and down.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub(crate) struct ClearView(pub(crate) Rect);

impl Default for ClearView {
    fn default() -> Self {
        Self(Rect::new(0.0, 0.0, 1.0, 1.0))
    }
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraDragState>()
            .init_resource::<ClearView>()
            .add_systems(Startup, spawn_camera)
            .add_systems(
                EguiPrimaryContextPass,
                measure_clear_view
                    .after(crate::ui::onboarding::onboarding_system)
                    .run_if(in_state(crate::state::AppState::InGame)),
            )
            // Last, so that following an animal cannot leave the map either.
            .add_systems(
                PostUpdate,
                keep_camera_on_map.before(bevy::transform::TransformSystems::Propagate),
            )
            .add_systems(
                Update,
                (
                    (pan_camera, zoom_camera, drag_camera).run_if(world_input_enabled),
                    cancel_drag.run_if(not(world_input_enabled)),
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

/// Read what the panels left free, once they are all drawn.
fn measure_clear_view(mut egui_ctx: EguiContexts, mut clear: ResMut<ClearView>) {
    let Ok(ctx) = egui_ctx.ctx_mut() else {
        return;
    };
    let (all, free) = (ctx.content_rect(), ctx.available_rect());
    if !(all.width() > 0.0 && all.height() > 0.0 && free.width() > 0.0 && free.height() > 0.0) {
        return;
    }
    let part = |x: f32, y: f32| {
        Vec2::new(
            (x - all.min.x) / all.width(),
            (y - all.min.y) / all.height(),
        )
        .clamp(Vec2::ZERO, Vec2::ONE)
    };
    let now = ClearView(Rect {
        min: part(free.min.x, free.min.y),
        max: part(free.max.x, free.max.y),
    });
    clear.set_if_neq(now);
}

/// The scale at which the map just fills the view. Further out, void would show.
fn widest_scale(world: Vec2, window: Vec2, clear: Rect) -> f32 {
    let room = (window * clear.size()).max(Vec2::ONE);
    (world / room).min_element().clamp(MIN_SCALE, MAX_SCALE)
}

/// Move the camera so that the clear part of the window shows only map. Where the
/// map is smaller than that, it goes in the middle.
fn on_map(at: Vec2, world: Vec2, window: Vec2, clear: Rect, scale: f32) -> Vec2 {
    let view = window * scale;
    // Edges of the clear part, seen from the camera. The screen counts down and
    // the world counts up.
    let near = Vec2::new(clear.min.x - 0.5, 0.5 - clear.max.y) * view;
    let far = Vec2::new(clear.max.x - 0.5, 0.5 - clear.min.y) * view;
    let (low, high) = (-world * 0.5 - near, world * 0.5 - far);
    let middle = (low + high) * 0.5;
    at.clamp(low.min(middle), high.max(middle))
}

/// Where the camera stands to have a point in the middle of the clear part.
pub(crate) fn look_at(point: Vec2, window: Vec2, clear: Rect, scale: f32) -> Vec2 {
    let middle = clear.center();
    point - Vec2::new(middle.x - 0.5, 0.5 - middle.y) * window * scale
}

fn keep_camera_on_map(
    settings: Res<Settings>,
    clear: Res<ClearView>,
    windows: Query<&Window>,
    mut query: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let window = Vec2::new(window.width(), window.height());
    let sim = &settings.simulation;
    let world = Vec2::new(sim.world_width, sim.world_height);
    for (mut transform, mut projection) in query.iter_mut() {
        let Projection::Orthographic(ortho) = &*projection else {
            continue;
        };
        let scale = ortho.scale.min(widest_scale(world, window, clear.0));
        if scale < ortho.scale
            && let Projection::Orthographic(ortho) = &mut *projection
        {
            ortho.scale = scale;
        }
        let at = transform.translation.truncate();
        let to = on_map(at, world, window, clear.0, scale);
        if to != at {
            transform.translation = to.extend(transform.translation.z);
        }
    }
}

fn wheel_scale(scale: f32, lines: f32, widest: f32) -> f32 {
    (scale * 1.24_f32.powf(-lines)).clamp(MIN_SCALE, widest)
}

fn zoom_camera(
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    (settings, clear): (Res<Settings>, Res<ClearView>),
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
    let sim = &settings.simulation;
    let widest = widest_scale(
        Vec2::new(sim.world_width, sim.world_height),
        Vec2::new(viewport_w, viewport_h),
        clear.0,
    );

    for (mut transform, mut projection) in query.iter_mut() {
        if let Projection::Orthographic(ortho) = &mut *projection {
            let old_scale = ortho.scale;
            let lines = match scroll.unit {
                bevy::input::mouse::MouseScrollUnit::Line => scroll_delta,
                bevy::input::mouse::MouseScrollUnit::Pixel => scroll_delta / 48.,
            };
            let new_scale = wheel_scale(old_scale, lines + key_zoom, widest);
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
        assert!((wheel_scale(wheel_scale(1., 4., 4.), -4., 4.) - 1.).abs() < 0.00001);
        assert_eq!(wheel_scale(MAX_SCALE, 30., 4.), MIN_SCALE);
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

    const WORLD: Vec2 = Vec2::new(3200.0, 2400.0);
    const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);

    /// World rectangle in the clear part of the window.
    fn seen(at: Vec2, clear: Rect, scale: f32) -> Rect {
        let point = |p: Vec2| at + Vec2::new(p.x - 0.5, 0.5 - p.y) * WINDOW * scale;
        Rect::from_corners(point(clear.min), point(clear.max))
    }

    #[test]
    fn the_clear_view_never_leaves_the_map_and_reaches_every_edge() {
        // Nothing open, and a side panel with bars above and below.
        for clear in [
            Rect::new(0.0, 0.0, 1.0, 1.0),
            Rect::new(0.25, 0.06, 1.0, 0.94),
        ] {
            for scale in [MIN_SCALE, 1.0, 2.0] {
                for corner in [Vec2::ONE, -Vec2::ONE, Vec2::new(1.0, -1.0)] {
                    let at = on_map(corner * 1e5, WORLD, WINDOW, clear, scale);
                    let view = seen(at, clear, scale);
                    assert!(view.min.x >= -1600.01 && view.max.x <= 1600.01, "{view:?}");
                    assert!(view.min.y >= -1200.01 && view.max.y <= 1200.01, "{view:?}");
                    let edge = if corner.x > 0.0 {
                        view.max.x
                    } else {
                        view.min.x
                    };
                    assert!((edge - corner.x * 1600.0).abs() < 0.01, "{view:?}");
                    let edge = if corner.y > 0.0 {
                        view.max.y
                    } else {
                        view.min.y
                    };
                    assert!((edge - corner.y * 1200.0).abs() < 0.01, "{view:?}");
                }
                let inside = Vec2::new(10.0, -20.0);
                assert_eq!(on_map(inside, WORLD, WINDOW, clear, scale), inside);
            }
        }
    }

    #[test]
    fn zooming_out_stops_when_the_map_just_fills_the_view() {
        let clear = Rect::new(0.25, 0.0, 1.0, 1.0);
        let widest = widest_scale(WORLD, WINDOW, clear);
        assert_eq!(wheel_scale(1.0, -50.0, widest), widest);
        let view = seen(
            on_map(Vec2::splat(9e4), WORLD, WINDOW, clear, widest),
            clear,
            widest,
        );
        assert!(
            view.width() < 3200.01 && view.height() < 2400.01,
            "{view:?}"
        );
        assert!(view.width() > 3199.9 || view.height() > 2399.9, "{view:?}");
        assert!((view.max - WORLD * 0.5).length() < 0.01, "{view:?}");
    }
}
