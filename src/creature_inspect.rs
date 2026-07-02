use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::camera::{CameraDragState, drag_camera};
use crate::components::*;
use crate::creature_ai::SensorArray;
use crate::neat::NeatGenome;
use crate::neural::{Brain, BrainActivations};
use crate::state::AppState;

/// Currently selected creature entity (if any).
#[derive(Resource, Default)]
pub struct SelectedCreature(pub Option<Entity>);

/// Currently selected food entity (if any). Used by the food inspector panel.
#[derive(Resource, Default)]
pub struct SelectedFood(pub Option<Entity>);

/// Latest neural-network activations for the selected creature.
#[derive(Resource, Default)]
pub struct NeuralNetData {
    pub activations: BrainActivations,
    /// Snapshot of the selected creature's brain (weights + per-neuron
    /// activation types), used by the visualizer to draw connection
    /// strength and highlight `Latch` neurons. `None` when nothing valid is
    /// selected, or the selected creature has a NEAT brain instead.
    pub brain: Option<Brain>,
    /// Snapshot of the selected creature's NEAT genome. The UI uses this to
    /// draw the arbitrary topology and connection weights.
    pub neat_genome: Option<NeatGenome>,
    /// Current per-node activation values for the NEAT snapshot, parallel to
    /// `neat_genome.nodes()`.
    pub neat_values: Option<Vec<f32>>,
    pub valid: bool,
}

pub struct CreatureInspectPlugin;

impl Plugin for CreatureInspectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedCreature>()
            .init_resource::<SelectedFood>()
            .init_resource::<NeuralNetData>()
            .add_systems(
                Update,
                (
                    creature_click_system,
                    food_click_system,
                    food_hover_system,
                    camera_follow_system,
                    collect_nn_data,
                    food_info_window_system,
                )
                    .after(drag_camera)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Handle mouse clicks on creatures. Left-click selects, right-click deselects.
#[allow(clippy::type_complexity)]
fn creature_click_system(
    mouse_input: Res<ButtonInput<MouseButton>>,
    drag_state: Res<CameraDragState>,
    mut egui_ctx: EguiContexts,
    windows: Query<&Window>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    creature_query: Query<(Entity, &Position, &BoundingBox), Or<(With<Creature>, With<Microbe>)>>,
    mut selected: ResMut<SelectedCreature>,
) {
    // Don't pick when egui is using the pointer.
    if let Ok(ctx) = egui_ctx.ctx_mut()
        && ctx.is_pointer_over_area()
    {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    // Left-click (release without a drag): select; right-click: deselect.
    if mouse_input.just_released(MouseButton::Left) && !drag_state.dragging {
        let Ok((camera, cam_transform)) = camera_query.single() else {
            return;
        };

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
                if best.is_none_or(|(_, d)| dist < d) {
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
#[allow(clippy::type_complexity)]
fn camera_follow_system(
    selected: Res<SelectedCreature>,
    pos_query: Query<&Position, Or<(With<Creature>, With<Microbe>)>>,
    mut camera_query: Query<&mut Transform, With<Camera2d>>,
    time: Res<Time>,
) {
    let Some(entity) = selected.0 else {
        return;
    };
    let Ok(target_pos) = pos_query.get(entity) else {
        return;
    };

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

    match brain {
        CreatureBrain::Fixed(b) => {
            nn_data.activations = b.forward_with_activations(&sensor.data);
            nn_data.brain = Some(b.as_ref().clone());
            nn_data.neat_genome = None;
            nn_data.neat_values = None;
        }
        CreatureBrain::Neat(g) => {
            nn_data.brain = None;
            let mut genome = g.as_ref().clone();
            let values = genome.forward_with_activations(sensor.data.as_ref());
            nn_data.neat_genome = Some(genome);
            nn_data.neat_values = Some(values);
        }
    }
    nn_data.valid = true;
}

/// Handle mouse clicks on food. Left-click selects the food entity; right-click
/// deselects. Food clicks take priority over creature clicks when the cursor is
/// directly over a food sprite so small buds are selectable.
fn food_click_system(
    mouse_input: Res<ButtonInput<MouseButton>>,
    drag_state: Res<CameraDragState>,
    mut egui_ctx: EguiContexts,
    windows: Query<&Window>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    food_query: Query<(Entity, &Position, &FoodBud), With<FoodBud>>,
    mut selected: ResMut<SelectedFood>,
) {
    if let Ok(ctx) = egui_ctx.ctx_mut()
        && ctx.is_pointer_over_area()
    {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    if mouse_input.just_released(MouseButton::Left) && !drag_state.dragging {
        let Ok((camera, cam_transform)) = camera_query.single() else {
            return;
        };
        let Ok(world_pos) = camera.viewport_to_world_2d(cam_transform, cursor_pos) else {
            return;
        };

        let mut best: Option<(Entity, f32)> = None;
        for (entity, pos, bud) in food_query.iter() {
            let half = bud.base_size * 0.5;
            let dx = (world_pos.x - pos.0.x).abs();
            let dy = (world_pos.y - pos.0.y).abs();
            if dx <= half + 4.0 && dy <= half + 4.0 {
                let dist = dx * dx + dy * dy;
                if best.is_none_or(|(_, d)| dist < d) {
                    best = Some((entity, dist));
                }
            }
        }
        selected.0 = best.map(|(e, _)| e);
    } else if mouse_input.just_pressed(MouseButton::Right) {
        selected.0 = None;
    }
}

/// Show a small tooltip while hovering over any food entity.
fn food_hover_system(
    mut egui_ctx: EguiContexts,
    windows: Query<&Window>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    food_query: Query<(Entity, &Position, &FoodBud), With<FoodBud>>,
) {
    let Ok(ctx) = egui_ctx.ctx_mut() else {
        return;
    };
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

    let mut hovered: Option<(Entity, f32)> = None;
    for (entity, pos, bud) in food_query.iter() {
        let half = bud.base_size * 0.5;
        let dx = (world_pos.x - pos.0.x).abs();
        let dy = (world_pos.y - pos.0.y).abs();
        if dx <= half + 4.0 && dy <= half + 4.0 {
            let dist = dx * dx + dy * dy;
            if hovered.is_none_or(|(_, d)| dist < d) {
                hovered = Some((entity, dist));
            }
        }
    }

    let Some((entity, _)) = hovered else {
        return;
    };
    let Ok((_, _, bud)) = food_query.get(entity) else {
        return;
    };

    let kind = if bud.is_meat { "Meat" } else { "Plant" };
    let decay_text = if bud.is_meat && bud.growth_rate == 0.0 {
        "Decaying"
    } else if bud.growth_rate > 0.0 {
        "Regrowing"
    } else {
        "Static"
    };

    let pct = (bud.remaining / bud.max_energy * 100.0).clamp(0.0, 100.0);
    #[allow(deprecated)]
    egui::show_tooltip_at_pointer(
        ctx,
        egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("food_hover")),
        egui::Id::new("food_hover_tip"),
        |ui| {
            ui.label(format!("{} food", kind));
            ui.label(format!(
                "{:.1} / {:.1} ({:.0}%)",
                bud.remaining, bud.max_energy, pct
            ));
            ui.label(decay_text);
        },
    );
}

/// Draw an egui info panel for the selected food entity.
fn food_info_window_system(
    mut contexts: EguiContexts,
    selected: Res<SelectedFood>,
    food_query: Query<(&FoodBud, &Position), With<FoodBud>>,
) {
    let Some(entity) = selected.0 else {
        return;
    };
    let Ok((bud, pos)) = food_query.get(entity) else {
        return;
    };
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    let kind = if bud.is_meat { "Meat" } else { "Plant" };
    let decay_text = if bud.is_meat && bud.growth_rate == 0.0 {
        "Decaying (will despawn)"
    } else if bud.growth_rate > 0.0 {
        "Regrowing"
    } else {
        "Static"
    };

    let pct = (bud.remaining / bud.max_energy * 100.0).clamp(0.0, 100.0);
    egui::Window::new("Food")
        .default_size([220.0, 140.0])
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        .resizable(true)
        .show(ctx, |ui| {
            ui.label(format!("Type: {}", kind));
            ui.label(format!("Position: {:.1}, {:.1}", pos.0.x, pos.0.y));
            ui.label(format!(
                "Remaining: {:.1} / {:.1}",
                bud.remaining, bud.max_energy
            ));
            ui.label(format!("Saturation: {:.0}%", pct));
            ui.label(format!("State: {}", decay_text));
            ui.label(format!("Base size: {:.1}", bud.base_size));
        });
}
