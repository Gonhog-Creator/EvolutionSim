//! The tool that carries the watched animal and its nearest relatives to other
//! water.
use super::{falls::FallTool, walls::WallTool};
use crate::{
    analytics::AnalyticsData,
    camera::CameraDragState,
    carry::{Carrying, Journey, group, places},
    components::{Creature, Position},
    config::Settings,
    creature_inspect::{FollowSelected, SelectedCreature},
    jointed::JointedBody,
    lineage::Lineage,
    state::AppState,
    world::WorldGrid,
};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

#[derive(Resource, Default)]
pub struct CarryTool {
    /// The animal that leads the group, while the player looks for a place.
    pub leader: Option<Entity>,
    /// Who to watch again after the click, which selects nothing.
    back: Option<Entity>,
    /// Animals in the group, how many have room under the pointer, and whether
    /// that water is shut.
    aim: Option<(usize, usize, bool)>,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<CarryTool>()
        .add_systems(
            OnEnter(AppState::InGame),
            |mut tool: ResMut<CarryTool>, mut carrying: ResMut<Carrying>| {
                *tool = default();
                carrying.0 = None;
            },
        )
        .add_systems(
            Update,
            (one_tool, aim).chain().run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            EguiPrimaryContextPass,
            tell.run_if(in_state(AppState::InGame)),
        );
}

/// Whichever tool was picked up last puts the others away.
fn one_tool(
    mut wall: ResMut<WallTool>,
    mut fall: ResMut<FallTool>,
    mut carry: ResMut<CarryTool>,
    mut held: Local<[bool; 3]>,
) {
    let on = |w: &WallTool, f: &FallTool, c: &CarryTool| [w.on, f.on, c.leader.is_some()];
    let now = on(&wall, &fall, &carry);
    if now.iter().filter(|on| **on).count() > 1 {
        if held[0] {
            wall.on = false;
        }
        if held[1] {
            fall.on = false;
        }
        if held[2] {
            carry.leader = None;
        }
    }
    *held = on(&wall, &fall, &carry);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn aim(
    (mut tool, mut carrying): (ResMut<CarryTool>, ResMut<Carrying>),
    walls: Res<WallTool>,
    (mut selected, mut follow): (ResMut<SelectedCreature>, ResMut<FollowSelected>),
    (grid, settings, analytics): (Res<WorldGrid>, Res<Settings>, Res<AnalyticsData>),
    (mouse, drag): (Res<ButtonInput<MouseButton>>, Res<CameraDragState>),
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    animals: Query<(Entity, &Lineage, &Position, &JointedBody), With<Creature>>,
    mut contexts: EguiContexts,
    mut gizmos: Gizmos,
) {
    if let Some(leader) = tool.back.take() {
        selected.0 = Some(leader);
        follow.0 = true;
    }
    let Some(leader) = tool.leader else { return };
    let members = group(leader, animals.iter());
    if mouse.just_pressed(MouseButton::Right) || members.is_empty() {
        tool.leader = None;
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
    let size = (sim.world_width, sim.world_height);
    let (x, y) = grid.world_to_tile(at, size.0, size.1);
    let shut = walls.shut(y * grid.width + x);
    let found = &analytics.discoveries;
    let enough = found.left(&analytics.journal) >= found.journey_price();
    let color = if enough && !shut {
        Color::srgb(0.36, 0.92, 0.78)
    } else {
        Color::srgb(0.95, 0.45, 0.35)
    };
    let mut room = 0;
    let spots = places(members.iter().map(|m| m.3), at, &grid, size);
    for ((_, _, from, body), spot) in members.iter().zip(spots) {
        gizmos.circle_2d(from.0, body.length() * 0.7, color.with_alpha(0.6));
        let Some(spot) = spot else { continue };
        room += 1;
        for link in body.joints().windows(2) {
            gizmos.line_2d(spot + link[0], spot + link[1], color);
        }
    }
    tool.aim = Some((members.len(), room, shut));
    let click = mouse.just_released(MouseButton::Left) && !drag.dragging;
    if click && room > 0 && enough && !shut && carrying.0.is_none() {
        carrying.0 = Some(Journey {
            leader,
            to: at,
            price: found.journey_price(),
        });
        (tool.leader, tool.back) = (None, Some(leader));
    }
}

fn tell(
    tool: Res<CarryTool>,
    analytics: Res<AnalyticsData>,
    carrying: Res<Carrying>,
    mut contexts: EguiContexts,
) {
    let waiting = carrying.0.is_some();
    if tool.leader.is_none() && !waiting {
        return;
    }
    let found = &analytics.discoveries;
    let (price, left) = (found.journey_price(), found.left(&analytics.journal));
    let text = match tool.aim {
        _ if waiting => "They go as soon as time runs.".to_string(),
        _ if left < price => format!("Carry   ·   {price} points\n{} points short", price - left),
        Some((_, _, true)) => "This water is shut. Break its wall first.".into(),
        Some((_, 0, _)) => "No room here.".into(),
        Some((all, room, _)) => {
            let who = if all == 1 {
                "this animal".to_string()
            } else {
                format!("{room} of {all} animals")
            };
            format!(
                "Carry {who}   ·   {price} points\nClick to set them down here. Right click to stop."
            )
        }
        None => return,
    };
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let Some(at) = ctx.pointer_hover_pos() else {
        return;
    };
    egui::Area::new(egui::Id::new("carry_tool"))
        .order(egui::Order::Tooltip)
        .fixed_pos(at + egui::vec2(18.0, 14.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.add(egui::Label::new(text).extend());
            });
        });
}
