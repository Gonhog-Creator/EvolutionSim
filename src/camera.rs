use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy_egui::EguiContexts;

const PAN_SPEED: f32 = 500.0; // world units per second at scale 1.0
const ZOOM_STEP: f32 = 0.03;  // lowered for trackpad smoothness
const KEY_ZOOM_STEP: f32 = 0.1;
const MIN_SCALE: f32 = 0.1;
const MAX_SCALE: f32 = 10.0;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera)
            .add_systems(Update, (pan_camera, zoom_camera));
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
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

fn zoom_camera(
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    mut egui_ctx: EguiContexts,
    mut query: Query<&mut Projection, With<Camera2d>>,
) {
    // Don't zoom the game map when the pointer is over an egui window (e.g. charts).
    if let Ok(ctx) = egui_ctx.ctx_mut() {
        if ctx.is_pointer_over_area() {
            return;
        }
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

    for mut projection in query.iter_mut() {
        if let Projection::Orthographic(ortho) = &mut *projection {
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
            ortho.scale = (ortho.scale * scroll_factor * key_factor).clamp(MIN_SCALE, MAX_SCALE);
        }
    }
}
