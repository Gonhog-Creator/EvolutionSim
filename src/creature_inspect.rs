#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::camera::{CameraDragState, drag_camera};
use crate::components::*;
use crate::creature_ai::SensorArray;
use crate::genome::SpeciesId;
use crate::neat::NeatGenome;
use crate::neural::{Brain, BrainActivations};
use crate::state::AppState;

/// Currently selected creature entity (if any).
#[derive(Resource, Default)]
pub struct SelectedCreature(pub Option<Entity>);

/// Currently selected food entity (if any). Used by the food inspector panel.
#[derive(Resource, Default)]
pub struct SelectedFood(pub Option<Entity>);

/// Marker for the selection ring sprite entity.
#[derive(Component)]
pub struct SelectionRing;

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
            .init_resource::<FollowSelected>()
            .init_resource::<NeuralNetData>()
            .add_systems(
                Update,
                (
                    (
                        creature_click_system,
                        food_click_system,
                        food_hover_system,
                        creature_hover_system,
                        camera_follow_system,
                    )
                        .run_if(crate::ui::hotkeys::world_input_enabled),
                    collect_nn_data,
                    selection_ring_system,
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

/// Toggle for camera follow mode (toggled with F key).
#[derive(Resource, Default)]
pub struct FollowSelected(pub bool);

/// Smoothly move the camera to follow the selected creature.
#[allow(clippy::type_complexity)]
fn camera_follow_system(
    keys: Res<ButtonInput<KeyCode>>,
    selected: Res<SelectedCreature>,
    pos_query: Query<&Position, Or<(With<Creature>, With<Microbe>)>>,
    mut camera_query: Query<&mut Transform, With<Camera2d>>,
    time: Res<Time>,
    mut follow: ResMut<FollowSelected>,
) {
    // Toggle follow mode with F key.
    if keys.just_pressed(KeyCode::KeyF) {
        follow.0 = !follow.0;
    }

    if !follow.0 {
        return;
    }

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

/// Spawn/move/despawn a selection ring around the selected creature (P3-8).
/// The ring is a simple outlined circle that follows the selected entity.
fn selection_ring_system(
    mut commands: Commands,
    selected: Res<SelectedCreature>,
    pos_query: Query<&Position, Or<(With<Creature>, With<Microbe>)>>,
    bbox_query: Query<&BoundingBox, Or<(With<Creature>, With<Microbe>)>>,
    mut ring_query: Query<(Entity, &mut Transform, &mut Sprite), With<SelectionRing>>,
    time: Res<Time>,
    asset_server: Res<AssetServer>,
) {
    let target_entity = selected.0;

    // If nothing is selected, despawn any existing ring.
    if target_entity.is_none() {
        for (entity, _, _) in ring_query.iter_mut() {
            commands.entity(entity).despawn();
        }
        return;
    }

    let target_entity = target_entity.unwrap();

    // Get target position and bounding box.
    let Ok(target_pos) = pos_query.get(target_entity) else {
        // Entity no longer exists; despawn ring.
        for (entity, _, _) in ring_query.iter_mut() {
            commands.entity(entity).despawn();
        }
        return;
    };

    let ring_size = if let Ok(bbox) = bbox_query.get(target_entity) {
        (bbox.half_w.max(bbox.half_h) * 2.0 + 6.0).max(8.0)
    } else {
        12.0
    };

    // Pulse animation factor.
    let pulse = 1.0 + 0.08 * (time.elapsed_secs() * 4.0).sin();
    let ring_size = ring_size * pulse;

    // Update or spawn the ring.
    if let Some((_, mut transform, mut sprite)) = ring_query.iter_mut().next() {
        transform.translation = target_pos.0.extend(1.5);
        transform.scale = Vec2::splat(ring_size / 12.0).extend(1.0);
        sprite.color = Color::srgba(1.0, 0.85, 0.2, 0.9);
    } else {
        // Spawn a new ring using the edge_transition texture as a simple ring.
        let texture: Handle<Image> = asset_server.load("tiles/edge_transition.png");
        commands.spawn((
            SelectionRing,
            Sprite {
                image: texture,
                color: Color::srgba(1.0, 0.85, 0.2, 0.9),
                custom_size: Some(Vec2::splat(ring_size)),
                ..default()
            },
            Transform::from_translation(target_pos.0.extend(1.5)),
            DespawnOnExit(AppState::InGame),
        ));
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
    if ctx.wants_pointer_input() {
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

/// Show a small hover card for creatures under the cursor (P4-9).
fn creature_hover_system(
    mut egui_ctx: EguiContexts,
    windows: Query<&Window>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    creature_query: Query<
        (
            Entity,
            &Position,
            &BoundingBox,
            &Energy,
            &Health,
            &SpeciesId,
        ),
        Or<(With<Creature>, With<Microbe>)>,
    >,
    analytics: Res<crate::analytics::AnalyticsData>,
    selected: Res<SelectedCreature>,
) {
    let Ok(ctx) = egui_ctx.ctx_mut() else {
        return;
    };
    if ctx.wants_pointer_input() {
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

    // Find closest creature under cursor.
    let mut hovered: Option<(Entity, f32)> = None;
    for (entity, pos, bbox, _, _, _) in creature_query.iter() {
        // Skip the selected creature — the inspector already shows it.
        if selected.0 == Some(entity) {
            continue;
        }
        let dx = (world_pos.x - pos.0.x).abs();
        let dy = (world_pos.y - pos.0.y).abs();
        if dx <= bbox.half_w + 4.0 && dy <= bbox.half_h + 4.0 {
            let dist = dx * dx + dy * dy;
            if hovered.is_none_or(|(_, d)| dist < d) {
                hovered = Some((entity, dist));
            }
        }
    }

    let Some((entity, _)) = hovered else {
        return;
    };
    let Ok((_, pos, _, energy, health, species_id)) = creature_query.get(entity) else {
        return;
    };

    let species_name = analytics
        .genealogy
        .get(*species_id)
        .map(|n| n.latin_name.as_str())
        .unwrap_or("Unknown");

    #[allow(deprecated)]
    egui::show_tooltip_at_pointer(
        ctx,
        egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("creature_hover")),
        egui::Id::new("creature_hover_tip"),
        |ui| {
            ui.label(egui::RichText::new(species_name).strong());
            ui.label(format!("Energy: {:.0}", energy.current));
            ui.label(format!("Health: {:.0}/{:.0}", health.current, health.max));
            ui.label(
                egui::RichText::new(format!("({:.0}, {:.0})", pos.0.x, pos.0.y))
                    .size(10.0)
                    .weak(),
            );
        },
    );
}
