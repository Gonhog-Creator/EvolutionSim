#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::camera::{CameraDragState, drag_camera};
use crate::components::*;
use crate::creature_ai::{NeuralOutputs, SensorArray};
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

// Compare distances to the oriented body axis, extending behind the
// collider for the rendered mantle and tail. Padding is in screen pixels.
fn pick_distance(
    delta: Vec2,
    bbox: &BoundingBox,
    transform: &Transform,
    plan: Option<&CreatureBodyPlan>,
    pad: f32,
) -> Option<f32> {
    let local = (transform.rotation.inverse() * delta.extend(0.)).truncate();
    let w = bbox.half_w * transform.scale.x;
    let h = bbox.half_h * transform.scale.y;
    let back = plan.map_or(0., |bp| {
        let depth = bp.0.segments.last().map_or(0., |(x, _)| x.abs());
        let tail = if bp.0.tail_len > 0.05 {
            0.07 + bp.0.tail_len * 0.76
        } else {
            0.
        };
        2. * w * (0.55 + 0.82 * depth + tail)
    });
    let nearest = local.x.clamp(-back, 0.);
    let dist = Vec2::new(local.x - nearest, local.y).length_squared();
    let radius = w.max(h) + pad;
    (dist <= radius * radius).then_some(dist + 0.01 * nearest * nearest)
}

#[test]
fn selection_tracks_rotation_and_juvenile_scale() {
    let bbox = BoundingBox {
        half_w: 5.,
        half_h: 5.,
    };
    let tr = Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
        .with_scale(Vec3::splat(0.5));
    let mut genome = crate::genome::Genome {
        bytes: [0; 128],
        links: Vec::new(),
        cilia: None,
    };
    genome.bytes[crate::genome::OFF_BP_SEGMENT_COUNT] = 3;
    let plan = CreatureBodyPlan(genome.build_body_plan());
    let hit = |p| pick_distance(p, &bbox, &tr, Some(&plan), 0.5).is_some();
    assert!(hit(Vec2::new(0., -5.)));
    assert!(!hit(Vec2::new(0., 5.)));
    assert!(!hit(Vec2::new(4., 0.)));
}

/// Handle mouse clicks on creatures. Left-click selects, right-click deselects.
#[allow(clippy::type_complexity)]
fn creature_click_system(
    mouse_input: Res<ButtonInput<MouseButton>>,
    drag_state: Res<CameraDragState>,
    mut egui_ctx: EguiContexts,
    windows: Query<&Window>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    projection: Query<&Projection, With<Camera2d>>,
    creature_query: Query<
        (
            Entity,
            &Position,
            &BoundingBox,
            &Transform,
            Option<&CreatureBodyPlan>,
            Option<&crate::jointed::JointedBody>,
        ),
        Or<(With<Creature>, With<Microbe>)>,
    >,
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

        let pad = match projection.single() {
            Ok(Projection::Orthographic(o)) => o.scale * 5.,
            _ => 4.,
        };
        // Find the closest creature within its bounding box.
        let mut best: Option<(Entity, f32)> = None;
        for (entity, pos, bbox, tr, plan, jointed) in creature_query.iter() {
            let delta = world_pos - pos.0;
            let hit = match jointed {
                Some(body) => body.pick_distance(delta / tr.scale.x, pad / tr.scale.x),
                None => pick_distance(delta, bbox, tr, plan, pad),
            };
            if let Some(dist) = hit
                && best.is_none_or(|(_, d)| dist < d)
            {
                best = Some((entity, dist));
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

/// Screen-width strokes leave the selected creature visible at all zooms.
pub fn selection_ring_system(
    mut gizmos: Gizmos,
    selected: Res<SelectedCreature>,
    targets: Query<(&Position, &BoundingBox)>,
    cameras: Query<&Projection, With<Camera2d>>,
) {
    let Some((pos, bbox)) = selected.0.and_then(|e| targets.get(e).ok()) else {
        return;
    };
    let Ok(Projection::Orthographic(cam)) = cameras.single() else {
        return;
    };
    let r = bbox.half_w.max(bbox.half_h) * 1.16 + cam.scale * 5.;
    for side in [-1., 1.] {
        for up in [-1., 1.] {
            let mut prev = Vec2::ZERO;
            for i in 0..=12 {
                let a = 0.24 + i as f32 * 0.091;
                let pt = pos.0 + Vec2::new(side * a.cos(), up * a.sin()) * r;
                if i > 0 {
                    gizmos.line_2d(prev, pt, Color::srgb(1., 0.86, 0.34));
                }
                prev = pt;
            }
        }
    }
}

/// Collect neural network activations from the selected creature each frame.
fn collect_nn_data(
    selected: Res<SelectedCreature>,
    creature_query: Query<
        (
            &SensorArray,
            &CreatureBrain,
            &NeuralOutputs,
            Has<crate::jointed::JointedBody>,
        ),
        With<Creature>,
    >,
    mut nn_data: ResMut<NeuralNetData>,
) {
    let Some(entity) = selected.0 else {
        nn_data.valid = false;
        return;
    };

    let Ok((sensor, brain, outputs, two_sided)) = creature_query.get(entity) else {
        nn_data.valid = false;
        return;
    };

    match brain {
        CreatureBrain::Fixed(b) => {
            nn_data.activations = b.forward_with_activations(&sensor.data);
            if two_sided {
                // The picture is the left half. Its outputs join the right's.
                nn_data.activations.outputs = outputs.values;
            }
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
    projection: Query<&Projection, With<Camera2d>>,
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
            &Transform,
            Option<&CreatureBodyPlan>,
            Option<&crate::jointed::JointedBody>,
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

    let pad = match projection.single() {
        Ok(Projection::Orthographic(o)) => o.scale * 5.,
        _ => 4.,
    };
    // Find closest creature under cursor.
    let mut hovered: Option<(Entity, f32)> = None;
    for (entity, pos, bbox, _, _, _, tr, plan, jointed) in creature_query.iter() {
        // Skip the selected creature — the inspector already shows it.
        if selected.0 == Some(entity) {
            continue;
        }
        let delta = world_pos - pos.0;
        let hit = match jointed {
            Some(body) => body.pick_distance(delta / tr.scale.x, pad / tr.scale.x),
            None => pick_distance(delta, bbox, tr, plan, pad),
        };
        if let Some(dist) = hit
            && hovered.is_none_or(|(_, d)| dist < d)
        {
            hovered = Some((entity, dist));
        }
    }

    let Some((entity, _)) = hovered else {
        return;
    };
    let Ok((_, pos, _, energy, health, species_id, ..)) = creature_query.get(entity) else {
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
