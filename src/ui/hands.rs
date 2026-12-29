//! A player without a screen: keys and clicks that reach the real tools.
use super::{falls::FallTool, walls::WallTool};
use crate::{
    analytics::AnalyticsData,
    camera::{CameraDragState, ClearView},
    components::{Microbe, Position},
    config::Settings,
    falls::{Falling, body, fits},
    first_sea::Shape,
    jointed::JointedWorld,
    passages::{Breaking, Walls},
    state::AppState,
    world::WorldGrid,
    world_gen::Map,
};
use bevy::{
    camera::{ComputedCameraValues, RenderTargetInfo},
    prelude::*,
    window::WindowResolution,
};

const WINDOW: UVec2 = UVec2::new(1200, 800);

/// The first sea of seed 42, with this many points to spend.
fn sea(points: f64) -> App {
    let mut settings = Settings::default();
    settings.simulation.seed = 42;
    let sim = &mut settings.simulation;
    sim.map = Map::FirstSea(Shape::Volcano);
    sim.world_tiles_width = sim.map.width(sim.world_tiles_height);
    sim.world_width = sim.world_tiles_width as f32 * 20.0;
    let grid = sim
        .map
        .generate(42, sim.world_tiles_width, sim.world_tiles_height);
    let mut analytics = AnalyticsData::default();
    analytics.discoveries.steady = points;
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        bevy::state::app::StatesPlugin,
        bevy::gizmos::GizmoPlugin,
    ))
    .init_asset::<Image>()
    .insert_resource(settings)
    .insert_resource(grid)
    .insert_resource(analytics)
    .insert_resource(JointedWorld(true))
    .init_resource::<Breaking>()
    .init_resource::<Falling>()
    .init_resource::<crate::carry::Carrying>()
    .init_resource::<crate::creature_inspect::SelectedCreature>()
    .init_resource::<crate::creature_inspect::FollowSelected>()
    .init_resource::<CameraDragState>()
    .init_resource::<ClearView>()
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<bevy_egui::EguiUserTextures>()
    .insert_state(AppState::InGame);
    super::walls::install(&mut app);
    super::falls::install(&mut app);
    super::carry::install(&mut app);
    super::find_life::install(&mut app);
    let mut window = Window {
        resolution: WindowResolution::new(WINDOW.x, WINDOW.y),
        ..default()
    };
    window.set_physical_cursor_position(Some(WINDOW.as_dvec2() * 0.5));
    app.world_mut().spawn(window);
    let half = WINDOW.as_vec2() * 0.5;
    app.world_mut().spawn((
        Camera2d,
        Camera {
            computed: ComputedCameraValues {
                clip_from_view: Mat4::orthographic_rh(
                    -half.x, half.x, -half.y, half.y, 0.0, 1000.0,
                ),
                target_info: Some(RenderTargetInfo {
                    physical_size: WINDOW,
                    scale_factor: 1.0,
                }),
                ..default()
            },
            ..default()
        },
    ));
    app.update();
    app
}

/// Bring this place under the pointer, which rests in the middle of the window.
fn point_at(app: &mut App, at: Vec2) {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&mut GlobalTransform, With<Camera2d>>();
    *cameras.single_mut(world).unwrap() = Transform::from_translation(at.extend(0.0)).into();
    app.update();
}

fn click(app: &mut App) {
    let mouse = |app: &mut App, down: bool| {
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        if down {
            mouse.press(MouseButton::Left);
        } else {
            mouse.release(MouseButton::Left);
        }
        app.update();
    };
    mouse(app, true);
    mouse(app, false);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
}

fn tap(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
}

/// Middles of all tiles, by index.
fn tiles(app: &App) -> Vec<Vec2> {
    let grid = app.world().resource::<WorldGrid>();
    let sim = &app.world().resource::<Settings>().simulation;
    let (w, h) = (grid.width, grid.height);
    (0..w * h)
        .map(|i| {
            Vec2::new(
                ((i % w) as f32 + 0.5) * 20.0 - sim.world_width * 0.5,
                sim.world_height * 0.5 - ((i / w) as f32 + 0.5) * 20.0,
            )
        })
        .collect()
}

#[test]
fn a_click_sinks_a_food_fall_only_where_it_fits_and_is_paid_for() {
    for (points, bought) in [(10.0, 1), (9.0, 0)] {
        let mut app = sea(points);
        let world = app.world();
        let grid = world.resource::<WorldGrid>();
        let sim = &world.resource::<Settings>().simulation;
        let (_, shape) = body(42, 0);
        let room = |p: &Vec2| fits(&shape, *p, grid, (sim.world_width, sim.world_height));
        let all = tiles(&app);
        let (open, tight) = (
            *all.iter().find(|p| room(p)).unwrap(),
            *all.iter().find(|p| !room(p)).unwrap(),
        );
        let ordered = |app: &App| app.world().resource::<Falling>().0.clone();
        // Without the tool a click does nothing.
        point_at(&mut app, open);
        click(&mut app);
        assert!(ordered(&app).is_empty());
        app.world_mut().resource_mut::<FallTool>().on = true;
        point_at(&mut app, tight);
        click(&mut app);
        assert!(ordered(&app).is_empty());
        point_at(&mut app, open);
        click(&mut app);
        let order = ordered(&app);
        assert_eq!(order.len(), bought, "{points}");
        if let Some((at, price)) = order.first() {
            assert!(at.distance(open) < 0.1 && *price == 10, "{at} {price}");
        }
        // The tool puts itself away once something is bought.
        assert_eq!(app.world().resource::<FallTool>().on, bought == 0);
    }
}

#[test]
fn b_picks_up_the_wall_tool_and_a_click_breaks_the_wall() {
    let mut app = sea(1000.0);
    let grid = app.world().resource::<WorldGrid>();
    let walls = Walls::survey(grid);
    let all = tiles(&app);
    let wall = (0..all.len())
        .find(|i| walls.passage(grid, *i).is_some())
        .unwrap();
    let on = |app: &App| app.world().resource::<WallTool>().on;
    tap(&mut app, KeyCode::KeyB);
    assert!(on(&app));
    tap(&mut app, KeyCode::KeyB);
    assert!(!on(&app));
    tap(&mut app, KeyCode::KeyB);
    point_at(&mut app, all[wall]);
    click(&mut app);
    assert_eq!(app.world().resource::<Breaking>().0.len(), 1);
    assert!(!on(&app));
}

#[test]
fn choosing_one_tool_puts_the_other_away() {
    let mut app = sea(1000.0);
    app.world_mut().resource_mut::<FallTool>().on = true;
    app.update();
    tap(&mut app, KeyCode::KeyB);
    app.update();
    let world = app.world();
    let held = [
        world.resource::<FallTool>().on,
        world.resource::<WallTool>().on,
    ];
    assert_eq!(held, [false, true]);
    app.world_mut().resource_mut::<FallTool>().on = true;
    app.update();
    let world = app.world();
    let held = [
        world.resource::<FallTool>().on,
        world.resource::<WallTool>().on,
    ];
    assert_eq!(held, [true, false]);
}

#[test]
fn h_goes_to_where_life_is() {
    let mut app = sea(0.0);
    let life = Vec2::new(300.0, 100.0);
    app.world_mut().spawn((Microbe, Position(life)));
    app.update();
    let place = |app: &mut App| {
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<&mut Transform, With<Camera2d>>();
        let mut camera = cameras.single_mut(world).unwrap();
        std::mem::replace(&mut camera.translation, Vec3::ZERO).truncate()
    };
    // It opened there, and does not go back by itself.
    assert_eq!(place(&mut app), life);
    app.update();
    assert_eq!(place(&mut app), Vec2::ZERO);
    tap(&mut app, KeyCode::KeyH);
    assert_eq!(place(&mut app), life);
}

#[test]
fn a_click_sends_a_group_to_open_water_but_not_to_shut_water() {
    use super::carry::CarryTool;
    use crate::{carry::Carrying, components::Creature, creature_inspect::SelectedCreature};
    let mut app = sea(10.0);
    let world = app.world();
    let grid = world.resource::<WorldGrid>();
    let sim = &world.resource::<Settings>().simulation;
    let size = (sim.world_width, sim.world_height);
    let (genome, _) = body(42, 0);
    let animal = crate::jointed::JointedBody::new(&genome, 0.0);
    let walls = Walls::survey(grid);
    let all = tiles(&app);
    let find = |shut: bool| {
        let good = |i: &usize| walls.shut(*i) == shut && fits(&animal, all[*i], grid, size);
        all[(0..all.len()).find(good).unwrap()]
    };
    let (open, shut) = (find(false), find(true));
    let line = crate::lineage::Lineage {
        id: 1,
        root: 1,
        parent: 0,
        mate: 0,
        generation: 0,
    };
    let leader = app
        .world_mut()
        .spawn((Creature, line, Position(open), animal))
        .id();
    app.world_mut().resource_mut::<CarryTool>().leader = Some(leader);
    point_at(&mut app, shut);
    click(&mut app);
    assert!(app.world().resource::<Carrying>().0.is_none());
    point_at(&mut app, open);
    click(&mut app);
    let journey = app.world().resource::<Carrying>().0.as_ref().unwrap();
    assert!(journey.leader == leader && journey.to.distance(open) < 0.1 && journey.price == 10);
    app.update();
    let world = app.world();
    assert_eq!(world.resource::<SelectedCreature>().0, Some(leader));
    assert!(world.resource::<CarryTool>().leader.is_none());
}

#[test]
fn orders_do_not_follow_the_player_into_another_ocean() {
    use crate::carry::{Carrying, Journey};
    let mut app = sea(100.0);
    let grid = app.world().resource::<WorldGrid>();
    let walls = Walls::survey(grid);
    let way = (0..grid.width * grid.height).find_map(|i| walls.passage(grid, i));
    app.world_mut()
        .resource_mut::<Breaking>()
        .0
        .push((way.unwrap(), 10));
    let leader = app.world_mut().spawn_empty().id();
    app.world_mut()
        .resource_mut::<Falling>()
        .0
        .push((Vec2::ZERO, 10));
    app.world_mut().resource_mut::<Carrying>().0 = Some(Journey {
        leader,
        to: Vec2::ZERO,
        price: 10,
    });
    for state in [AppState::Menu, AppState::InGame] {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        app.update();
    }
    let world = app.world();
    assert!(world.resource::<Falling>().0.is_empty());
    assert!(world.resource::<Breaking>().0.is_empty());
    assert!(world.resource::<Carrying>().0.is_none());
}
