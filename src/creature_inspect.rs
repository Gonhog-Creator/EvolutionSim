use bevy::prelude::*;
use bevy_egui::EguiContexts;

use crate::components::*;
use crate::creature_ai::SensorArray;
use crate::neural::BrainActivations;
use crate::state::AppState;

/// Currently selected creature entity (if any).
#[derive(Resource, Default)]
pub struct SelectedCreature(pub Option<Entity>);

/// Latest neural-network activations for the selected creature.
#[derive(Resource, Default)]
pub struct NeuralNetData {
    pub activations: BrainActivations,
    pub valid: bool,
}

pub struct CreatureInspectPlugin;

impl Plugin for CreatureInspectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedCreature>()
            .init_resource::<NeuralNetData>()
            .add_systems(
                Update,
                (
                    creature_click_system,
                    camera_follow_system,
                    collect_nn_data,
                )
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Handle mouse clicks on creatures. Left-click selects, right-click deselects.
fn creature_click_system(
    mouse_input: Res<ButtonInput<MouseButton>>,
    mut egui_ctx: EguiContexts,
    windows: Query<&Window>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    creature_query: Query<(Entity, &Position, &BoundingBox), Or<(With<Creature>, With<Microbe>)>>,
    mut selected: ResMut<SelectedCreature>,
) {
    // Don't pick when egui is using the pointer.
    if let Ok(ctx) = egui_ctx.ctx_mut() {
        if ctx.is_pointer_over_area() {
            return;
        }
    }

    let Ok(window) = windows.single() else { return; };
    let Some(cursor_pos) = window.cursor_position() else { return; };

    // Left-click: select; right-click: deselect.
    if mouse_input.just_pressed(MouseButton::Left) {
        let Ok((camera, cam_transform)) = camera_query.single() else { return; };

        // Convert screen cursor to world position.
        let Ok(world_pos) = camera.viewport_to_world_2d(cam_transform, cursor_pos) else {
            return;
        };

        // Find the closest creature within its bounding box.
        let mut best: Option<(Entity, f32)> = None;
        for (entity, pos, bbox) in creature_query.iter() {
            let dx = (world_pos.x - pos.0.x).abs();
            let dy = (world_pos.y - pos.0.y).abs();
            if dx <= bbox.half_w + 4.0 && dy <= bbox.half_h + 4.0 {
                let dist = dx * dx + dy * dy;
                if best.map_or(true, |(_, d)| dist < d) {
                    best = Some((entity, dist));
                }
            }
        }

        selected.0 = best.map(|(e, _)| e);
    } else if mouse_input.just_pressed(MouseButton::Right) {
        selected.0 = None;
    }
}

/// Smoothly move the camera to follow the selected creature.
fn camera_follow_system(
    selected: Res<SelectedCreature>,
    pos_query: Query<&Position, Or<(With<Creature>, With<Microbe>)>>,
    mut camera_query: Query<&mut Transform, With<Camera2d>>,
    time: Res<Time>,
) {
    let Some(entity) = selected.0 else { return; };
    let Ok(target_pos) = pos_query.get(entity) else { return; };

    let lerp_speed = 5.0; // higher = snappier
    let dt = time.delta_secs().min(0.05);

    for mut transform in camera_query.iter_mut() {
        let target = target_pos.0.extend(transform.translation.z);
        let t = 1.0 - (-lerp_speed * dt).exp();
        transform.translation = transform.translation.lerp(target, t);
    }
}

/// Collect neural network activations from the selected creature each frame.
fn collect_nn_data(
    selected: Res<SelectedCreature>,
    creature_query: Query<(&SensorArray, &CreatureBrain), With<Creature>>,
    mut nn_data: ResMut<NeuralNetData>,
) {
    let Some(entity) = selected.0 else {
        nn_data.valid = false;
        return;
    };

    let Ok((sensor, brain)) = creature_query.get(entity) else {
        nn_data.valid = false;
        return;
    };

    nn_data.activations = brain.0.forward_with_activations(&sensor.data);
    nn_data.valid = true;
}
