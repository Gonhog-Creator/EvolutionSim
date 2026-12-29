//! The tool that sinks a food fall where the player clicks.
use crate::{
    analytics::AnalyticsData,
    camera::CameraDragState,
    config::Settings,
    falls::{Falling, body, fits},
    jointed::{JointedBody, JointedWorld},
    state::AppState,
    world::WorldGrid,
};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

#[derive(Resource, Default)]
pub struct FallTool {
    pub on: bool,
    /// Whether this ocean has animals with jointed bodies.
    pub possible: bool,
    /// The next body, by its number, and whether it fits under the pointer.
    next: Option<(u32, JointedBody)>,
    aim: Option<(Vec2, bool)>,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<FallTool>()
        .add_systems(OnEnter(AppState::InGame), |mut tool: ResMut<FallTool>| {
            *tool = default();
        })
        .add_systems(
            Update,
            (one_tool, aim).chain().run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            EguiPrimaryContextPass,
            tell.run_if(in_state(AppState::InGame)),
        );
}

/// Whichever tool was picked up last puts the other away.
fn one_tool(
    mut fall: ResMut<FallTool>,
    mut wall: ResMut<super::walls::WallTool>,
    mut held: Local<bool>,
) {
    if fall.on && wall.on {
        // `held` says whether the fall tool was in hand before.
        if *held {
            fall.on = false;
        } else {
            wall.on = false;
        }
    }
    *held = fall.on;
}

#[allow(clippy::too_many_arguments)]
fn aim(
    (mut tool, mut falling): (ResMut<FallTool>, ResMut<Falling>),
    jointed: Option<Res<JointedWorld>>,
    (grid, settings, analytics): (Res<WorldGrid>, Res<Settings>, Res<AnalyticsData>),
    (mouse, drag): (Res<ButtonInput<MouseButton>>, Res<CameraDragState>),
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut contexts: EguiContexts,
    mut gizmos: Gizmos,
) {
    let possible = jointed.is_some_and(|j| j.0);
    if tool.possible != possible {
        tool.possible = possible;
    }
    if !tool.on {
        return;
    }
    if mouse.just_pressed(MouseButton::Right) || !possible {
        tool.on = false;
        return;
    }
    tool.aim = None;
    let busy = contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.wants_pointer_input());
    let (Ok(window), Ok((camera, place))) = (windows.single(), cameras.single()) else {
        return;
    };
    let at = window
        .cursor_position()
        .filter(|_| !busy)
        .and_then(|p| camera.viewport_to_world_2d(place, p).ok());
    let Some(at) = at else { return };
    let sim = &settings.simulation;
    let found = &analytics.discoveries;
    let count = found.falls();
    if tool.next.as_ref().is_none_or(|n| n.0 != count) {
        tool.next = Some((count, body(sim.seed, count).1));
    }
    let Some((_, body)) = &tool.next else { return };
    let good = fits(body, at, &grid, (sim.world_width, sim.world_height));
    let enough = found.left(&analytics.journal) >= found.fall_price();
    let color = if good && enough {
        Color::srgb(0.36, 0.92, 0.78)
    } else {
        Color::srgb(0.95, 0.45, 0.35)
    };
    for link in body.joints().windows(2) {
        gizmos.line_2d(at + link[0], at + link[1], color);
    }
    tool.aim = Some((at, good));
    let click = mouse.just_released(MouseButton::Left) && !drag.dragging;
    if click && good && enough && falling.0.is_empty() {
        falling.0.push((at, found.fall_price()));
        tool.on = false;
    }
}

fn tell(
    tool: Res<FallTool>,
    analytics: Res<AnalyticsData>,
    falling: Res<Falling>,
    mut contexts: EguiContexts,
) {
    let waiting = !falling.0.is_empty();
    if !tool.on && !waiting {
        return;
    }
    let found = &analytics.discoveries;
    let (price, left) = (found.fall_price(), found.left(&analytics.journal));
    let text = match tool.aim {
        _ if waiting => "It sinks as soon as time runs.".to_string(),
        _ if left < price => format!(
            "Food fall   ·   {price} points\n{} points short",
            price - left
        ),
        Some((_, false)) => "No room here. The whole body needs open water.".into(),
        _ => format!(
            "Food fall   ·   {price} points\nClick to let a large dead animal sink from here. Right click to stop."
        ),
    };
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let Some(at) = ctx.pointer_hover_pos() else {
        return;
    };
    egui::Area::new(egui::Id::new("fall_tool"))
        .order(egui::Order::Tooltip)
        .fixed_pos(at + egui::vec2(18.0, 14.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.add(egui::Label::new(text).extend());
            });
        });
}
