//! From far away animals are too small to see, so each gets a marker in the
//! colour of its family. It reads the ocean and never changes it.
use super::walls::WallTool;
use crate::{
    analytics::AnalyticsData,
    components::{Creature, Position},
    config::Settings,
    lineage::{Lineage, name},
    state::AppState,
    world::WorldGrid,
};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

/// Camera scales between which markers appear.
const NEAR: f32 = 1.1;
const FAR: f32 = 1.8;
/// Points on screen from the middle of a marker to its edge.
const RADIUS: f32 = 3.5;
/// Points between the pointer and a marker that it names.
const TOUCH: f32 = 9.0;

pub(super) fn install(app: &mut App) {
    app.add_systems(
        EguiPrimaryContextPass,
        mark.run_if(in_state(AppState::InGame)),
    );
}

/// How strongly markers show at this camera scale, from 0 to 1.
fn strength(scale: f32) -> f32 {
    ((scale - NEAR) / (FAR - NEAR)).clamp(0.0, 1.0)
}

/// The colour of a family. Like its name it follows from its number, and
/// families that began one after another look different.
pub fn color(root: u64) -> egui::Color32 {
    let turn = |step: f64| (root as f64 * step).fract() as f32;
    // Steps by the golden ratio spread hues evenly, however many there are.
    let (hue, pale) = (turn(0.618_033_988_749_895), turn(0.754_877_666_246_693));
    egui::ecolor::Hsva::new(hue, 0.95 - 0.35 * pale, 1.0, 1.0).into()
}

#[allow(clippy::type_complexity)]
fn mark(
    mut contexts: EguiContexts,
    cameras: Query<(&Camera, &GlobalTransform, &Projection), With<Camera2d>>,
    animals: Query<(&Position, &Lineage), With<Creature>>,
    (grid, settings, analytics): (Res<WorldGrid>, Res<Settings>, Res<AnalyticsData>),
    (walls, shown): (Res<WallTool>, Res<super::layers::Shown>),
) {
    let Ok((camera, place, Projection::Orthographic(lens))) = cameras.single() else {
        return;
    };
    // A layer covers the animals, so it shows their markers from any height.
    let strength = if shown.0.is_some() {
        1.0
    } else {
        strength(lens.scale)
    };
    let Ok(ctx) = contexts.ctx_mut() else { return };
    if strength == 0.0 {
        return;
    }
    let sim = &settings.simulation;
    let hidden = |at: Vec2| {
        let (x, y) = grid.world_to_tile(at, sim.world_width, sim.world_height);
        !walls.reveal && walls.shut(y * grid.width + x)
    };
    // Above the ocean and below every panel.
    let painter = ctx.layer_painter(egui::LayerId::background());
    let pointer = ctx
        .pointer_hover_pos()
        .filter(|_| !ctx.wants_pointer_input());
    let pinned = analytics.families.pinned;
    let mut named: Option<(f32, u64)> = None;
    let view = ctx.content_rect().expand(RADIUS);
    for (at, line) in &animals {
        let Ok(p) = camera.world_to_viewport(place, at.0.extend(0.0)) else {
            continue;
        };
        let p = egui::pos2(p.x, p.y);
        if !view.contains(p) || hidden(at.0) {
            continue;
        }
        let ours = pinned == Some(line.root);
        let radius = if ours { RADIUS + 1.5 } else { RADIUS };
        let edge = if ours {
            egui::Color32::WHITE
        } else {
            egui::Color32::from_black_alpha(200)
        };
        painter.circle(
            p,
            radius,
            color(line.root).gamma_multiply(strength),
            egui::Stroke::new(1.2_f32, edge.gamma_multiply(strength)),
        );
        if let Some(away) = pointer.map(|q| q.distance(p))
            && away < TOUCH
            && named.is_none_or(|(best, _)| away < best)
        {
            named = Some((away, line.root));
        }
    }
    let (Some((_, root)), Some(at)) = (named, pointer) else {
        return;
    };
    let living = analytics.families.active.get(&root).map_or(1, |f| f.living);
    egui::Area::new(egui::Id::new("family_marker"))
        .order(egui::Order::Tooltip)
        .fixed_pos(at + egui::vec2(14.0, 12.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let text = format!("{} family   ·   {living} alive", name(root));
                ui.add(egui::Label::new(text).extend());
            });
        });
}

/// A dot in the colour of a family, to stand before its name in a list.
pub fn dot(ui: &mut egui::Ui, root: u64) {
    let (space, response) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
    ui.painter()
        .circle_filled(space.center(), RADIUS + 0.5, color(root));
    response.on_hover_text("The colour of this family on the map when you zoom out");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_show_only_from_afar() {
        assert_eq!([0.5, 1.0, NEAR].map(strength), [0.0; 3]);
        assert_eq!([FAR, 3.0].map(strength), [1.0; 2]);
    }

    #[test]
    fn families_near_in_number_differ_in_colour() {
        for start in [1u64, 500, 1_000_000] {
            for a in start..start + 8 {
                for b in a + 1..start + 8 {
                    let (x, y) = (color(a).to_array(), color(b).to_array());
                    let apart: u32 = (0..3).map(|i| u32::from(x[i].abs_diff(y[i]))).sum();
                    assert!(apart > 40, "{a} {b}: {x:?} {y:?}");
                }
            }
        }
    }
}
