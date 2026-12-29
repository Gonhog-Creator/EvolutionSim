//! The tool that breaks a wall, and the dark over waters that are still shut.
use crate::{
    analytics::AnalyticsData,
    camera::CameraDragState,
    config::Settings,
    first_sea::waters,
    passages::{Breaking, Passage, Walls, conditions},
    state::AppState,
    world::WorldGrid,
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

/// Above every animal, plant and drifting speck.
const DARK_Z: f32 = 8.0;
/// Seconds between two looks for rock that changed.
const LOOK: f32 = 0.5;

#[derive(Resource, Default)]
pub struct WallTool {
    pub on: bool,
    /// Shows shut waters as if they were open.
    pub reveal: bool,
    walls: Option<Walls>,
    /// Tiles of rock in the thinnest wall that can break.
    pub(super) thinnest: Option<u32>,
    /// Whether the pointer is over a dark water, and whether any is drawn.
    over_dark: bool,
    dark: bool,
    /// The tile under the pointer and the passage through it.
    aim: Option<(usize, Option<Passage>)>,
    /// Which tiles were rock at the last look.
    rock: u64,
    fresh: bool,
}

/// The dark sheet over shut waters.
#[derive(Component)]
struct Dark;

impl WallTool {
    /// Whether this tile is water that the sea cannot reach.
    pub(super) fn shut(&self, tile: usize) -> bool {
        self.dark && self.walls.as_ref().is_some_and(|w| w.shut(tile))
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<WallTool>()
        .add_systems(
            OnEnter(AppState::InGame),
            |mut tool: ResMut<WallTool>, mut breaking: ResMut<Breaking>| {
                *tool = default();
                breaking.0.clear();
            },
        )
        .add_systems(
            Update,
            (
                look,
                darken,
                toggle.run_if(super::hotkeys::world_input_enabled),
                aim,
            )
                .chain()
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            EguiPrimaryContextPass,
            tell.run_if(in_state(AppState::InGame)),
        );
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut tool: ResMut<WallTool>, contexts: EguiContexts) {
    if keys.just_pressed(KeyCode::KeyB) && !typing(contexts) {
        tool.on = !tool.on;
    }
}

/// Whether a text field has the keyboard.
fn typing(mut contexts: EguiContexts) -> bool {
    contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.wants_keyboard_input())
}

/// Survey again whenever rock has changed, whoever changed it.
fn look(
    mut tool: ResMut<WallTool>,
    grid: Res<WorldGrid>,
    time: Res<Time<Real>>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 && tool.walls.is_some() {
        return;
    }
    *wait = LOOK;
    // FNV, over one bit a tile.
    let rock = grid
        .export_tiles()
        .2
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, tile| {
            (hash ^ u64::from(tile.kind.is_water())).wrapping_mul(0x100_0000_01b3)
        });
    if tool.walls.is_none() || rock != tool.rock {
        tool.rock = rock;
        let walls = Walls::survey(&grid);
        tool.thinnest = walls.thinnest(&grid);
        tool.walls = Some(walls);
        tool.aim = None;
        tool.fresh = true;
    }
}

/// How dark each tile is, from 0 to 255: shut water, and a little of its shore.
/// Empty where no single sea holds most of the water, as in the chambers.
fn darkness(grid: &WorldGrid, walls: &Walls) -> Vec<u8> {
    let (_, sizes) = waters(grid);
    if sizes.iter().max().copied().unwrap_or(0) * 2 <= sizes.iter().sum() {
        return Vec::new();
    }
    let (w, h) = (grid.width as i32, grid.height as i32);
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let shut = |x: i32, y: i32| {
                (0..w).contains(&x) && (0..h).contains(&y) && walls.shut((y * w + x) as usize)
            };
            let near = |r: i32| {
                (-r..=r)
                    .any(|dy| (-r..=r).any(|dx| dx * dx + dy * dy <= r * r && shut(x + dx, y + dy)))
            };
            match () {
                () if shut(x, y) => 250,
                // The sea and the sky stay clear up to the last tile.
                () if !grid.tile(x as usize, y as usize).kind.is_solid() => 0,
                () if near(1) => 235,
                () if near(2) => 130,
                () => 0,
            }
        })
        .collect()
}

fn darken(
    mut tool: ResMut<WallTool>,
    grid: Res<WorldGrid>,
    settings: Res<Settings>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut sheets: Query<(Entity, &mut Visibility), With<Dark>>,
) {
    for (_, mut seen) in &mut sheets {
        seen.set_if_neq(if tool.reveal {
            Visibility::Hidden
        } else {
            Visibility::Visible
        });
    }
    if !std::mem::take(&mut tool.fresh) {
        return;
    }
    for (sheet, _) in &sheets {
        commands.entity(sheet).despawn();
    }
    let Some(walls) = &tool.walls else { return };
    let dark = darkness(&grid, walls);
    tool.dark = !dark.is_empty();
    if dark.is_empty() {
        return;
    }
    let pixels = dark.iter().flat_map(|a| [3, 7, 12, *a]).collect();
    let mut image = Image::new(
        Extent3d {
            width: grid.width as u32,
            height: grid.height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = bevy::image::ImageSampler::linear();
    let sim = &settings.simulation;
    commands.spawn((
        Dark,
        Sprite {
            image: images.add(image),
            custom_size: Some(Vec2::new(sim.world_width, sim.world_height)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, DARK_Z),
        DespawnOnExit(AppState::InGame),
    ));
}

fn aim(
    (mut tool, mut breaking): (ResMut<WallTool>, ResMut<Breaking>),
    (grid, settings, analytics): (Res<WorldGrid>, Res<Settings>, Res<AnalyticsData>),
    (mouse, drag): (Res<ButtonInput<MouseButton>>, Res<CameraDragState>),
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut contexts: EguiContexts,
    mut gizmos: Gizmos,
) {
    if tool.on && mouse.just_pressed(MouseButton::Right) {
        tool.on = false;
    }
    tool.over_dark = false;
    if !tool.on {
        tool.aim = None;
    }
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
    let Some(at) = at else {
        tool.aim = None;
        return;
    };
    let size = (
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let (x, y) = grid.world_to_tile(at, size.0, size.1);
    let i = y * grid.width + x;
    if !tool.on {
        let shut = tool.walls.as_ref().is_some_and(|w| w.shut(i));
        tool.over_dark = tool.dark && !tool.reveal && shut;
        return;
    }
    if tool.aim.as_ref().is_none_or(|(old, _)| *old != i) {
        let way = tool.walls.as_ref().and_then(|w| w.passage(&grid, i));
        tool.aim = Some((i, way));
    }
    let Some((_, Some(way))) = &tool.aim else {
        return;
    };
    let found = &analytics.discoveries;
    let price = found.price(way.thickness);
    let enough = found.left(&analytics.journal) >= price;
    outline(&mut gizmos, &grid, size, way, enough);
    let click = mouse.just_released(MouseButton::Left) && !drag.dragging;
    if click && enough && breaking.0.is_empty() {
        breaking.0.push((way.clone(), price));
        tool.on = false;
    }
}

/// Draw the edge of the hole, tile by tile.
pub fn outline(
    gizmos: &mut Gizmos,
    grid: &WorldGrid,
    size: (f32, f32),
    way: &Passage,
    enough: bool,
) {
    let color = if enough {
        Color::srgb(0.36, 0.92, 0.78)
    } else {
        Color::srgb(0.95, 0.45, 0.35)
    };
    let (w, tile) = (
        grid.width,
        Vec2::new(size.0 / grid.width as f32, size.1 / grid.height as f32),
    );
    let corner = |x: usize, y: usize| {
        Vec2::new(
            x as f32 * tile.x - size.0 * 0.5,
            size.1 * 0.5 - y as f32 * tile.y,
        )
    };
    let hole = |i: usize| way.tiles.binary_search(&i).is_ok();
    for i in way.tiles.iter().copied() {
        let (x, y) = (i % w, i / w);
        for (next, a, b) in [
            (i - 1, corner(x, y), corner(x, y + 1)),
            (i + 1, corner(x + 1, y), corner(x + 1, y + 1)),
            (i - w, corner(x, y), corner(x + 1, y)),
            (i + w, corner(x, y + 1), corner(x + 1, y + 1)),
        ] {
            if !hole(next) {
                gizmos.line_2d(a, b, color);
            }
        }
    }
}

/// What the tool says about the rock under the pointer.
fn verdict(tool: &WallTool, grid: &WorldGrid, analytics: &AnalyticsData) -> Option<String> {
    let (at, way) = tool.aim.as_ref()?;
    let Some(way) = way else {
        let kind = grid.tile(at % grid.width, at / grid.width).kind;
        return kind.is_solid().then(|| {
            "Cannot break here. Too thick, too hot, or no shut water behind.".to_string()
        });
    };
    let found = &analytics.discoveries;
    let (price, left) = (found.price(way.thickness), found.left(&analytics.journal));
    let mut text = format!(
        "{} tiles of rock   ·   {price} points\n",
        way.thickness.max(1)
    );
    if let Some(walls) = &tool.walls {
        let [sea, behind] = walls.sides(way).map(|side| conditions(grid, &side));
        for (place, [warm, air]) in [("Behind it", behind), ("The sea", sea)] {
            text += &format!("{place}: {warm:.0} °C, {air:.1} mg/L oxygen\n");
        }
    }
    text += &if left >= price {
        "Click to break it. Right click to stop.".to_string()
    } else {
        format!("{} points short", price - left)
    };
    Some(text)
}

fn tell(
    tool: Res<WallTool>,
    grid: Res<WorldGrid>,
    analytics: Res<AnalyticsData>,
    breaking: Res<Breaking>,
    mut contexts: EguiContexts,
) {
    // Only a paused ocean keeps a wall waiting for longer than a frame.
    let waiting = !breaking.0.is_empty();
    if !tool.on && !waiting && !tool.over_dark {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let text = if waiting {
        "The wall breaks as soon as time runs.".into()
    } else if !tool.on {
        let found = &analytics.discoveries;
        let have = found.left(&analytics.journal);
        match tool.thinnest.map(|t| found.price(t)) {
            Some(price) => format!(
                "Dark water, shut in by rock.\nThe thinnest wall costs {price} points. You have {have}.\nPress B to choose a wall."
            ),
            None => "Dark water, shut in by rock too thick to break.".into(),
        }
    } else {
        verdict(&tool, &grid, &analytics)
            .unwrap_or_else(|| "Point at rock beside a dark water.".into())
    };
    let Some(at) = ctx.pointer_hover_pos() else {
        return;
    };
    egui::Area::new(egui::Id::new("wall_tool"))
        .order(egui::Order::Tooltip)
        .fixed_pos(at + egui::vec2(18.0, 14.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.add(egui::Label::new(text).extend());
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{first_sea::Shape, world_gen::Map};

    #[test]
    fn only_shut_waters_of_the_first_sea_are_dark() {
        let grid = Map::FirstSea(Shape::Volcano).generate(42, 160, 120);
        let walls = Walls::survey(&grid);
        let dark = darkness(&grid, &walls);
        let tiles = grid.export_tiles().2;
        for (i, tile) in tiles.iter().enumerate() {
            if tile.kind.is_water() {
                assert_eq!(dark[i] > 200, walls.shut(i));
                assert_eq!(dark[i] == 0, !walls.shut(i));
            }
        }
        for seed in [42, 7, 314] {
            let grid = Map::Chambers.generate(seed, 120, 120);
            assert!(darkness(&grid, &Walls::survey(&grid)).is_empty(), "{seed}");
        }
    }
}
