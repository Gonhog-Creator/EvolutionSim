//! The complete game with its interface after a stretch of live simulation.
//!
//! Run with: `cargo run --release --bin render_game -- <seconds> <out.png>`
//! PREVIEW_JOINTED, PREVIEW_ENERGY, PREVIEW_MICROBES and PREVIEW_COLONIES set to 1 turn on the experimental rules.
//! PREVIEW_CURRENTS=1 adds heat-driven currents, and PREVIEW_CURRENTS=lines also draws them.
//! PREVIEW_FIRST_SEA=1 begins in the open sea with a volcano instead of the chambers.
//! PREVIEW_TIDE=1 adds a tide to those currents.
//! PREVIEW_AT=x,y holds the camera on a tile at the scale in PREVIEW_ZOOM.
//! PREVIEW_HOLLOW=1 with it begins in a small bowl around one hot chimney.
//! PREVIEW_CELLS=1 holds it where cells crowd together most.
//! PREVIEW_ZOOM=0.2 alone selects the most central animal and shows it at that camera scale.
//! PREVIEW_PLANT=glowfern shows the largest plant of that kind, and prints its tile.
//! PREVIEW_DEEP=1 with it shows the deepest one instead.
//! PREVIEW_CARCASS=0.5 follows the dead body with nearest that share of its flesh left.
//! PREVIEW_CROWD=500 keeps that many animals alive and prints frame times without vsync.
//! PREVIEW_PANEL=pause opens the pause menu, and PREVIEW_PANEL=layers, journal, families or charts the right panel.
//! PREVIEW_PANEL=watch hides the panels and lets the camera find animals.
//! PREVIEW_PANEL=brain opens the brain of the animal that PREVIEW_ZOOM picks.
//! PREVIEW_PANEL=away tells what happened in the second half of the run.
//! PREVIEW_PANEL=toggle pauses, opens both panels, closes them, and saves a picture of each step.
//! PREVIEW_GROUND=1 marks the ground that bodies are to rest on, to compare it with the drawn one.
//! PREVIEW_FALL=30 lets a food fall sink into the middle of the view that many seconds before the end.
//! PREVIEW_WALL=edge outlines the thinnest wall of a shut water, and PREVIEW_WALL=open breaks it.
//! PREVIEW_BLOOM=1 puts made-up plankton into the water, to judge its colours.
//! PREVIEW_ROOTS=1 starts without plants, which then grow out of colonies.
//! PREVIEW_MINERALS=1 keeps minerals and edible matter apart, with plankton.
//! PREVIEW_CLING=1 lets sticky microbes hold on to rock, and PREVIEW_MAT=1 follows the largest mat.
//! PREVIEW_FORMS=1 lets mutation alone shape the first animals.
//! PREVIEW_BLOBS=1 lets animals start as round clumps of cells with cilia.
//! PREVIEW_SQUEEZE=1 lets their muscle push water out behind them.
//! PREVIEW_SINK=1 makes microbes heavier than water.
//! PREVIEW_SIZES=1 lets cells evolve from tiny to large.
//! PREVIEW_PLANKTON=1 grows real plankton, and animals live on it.
//! PREVIEW_LAYER=Heat shows that layer, by the name on its button.
//! PREVIEW_WARMTH=1 lets the wrong temperature slow bodies.
//! PREVIEW_REVEAL=1 lifts the dark from waters that are still shut.
//! PREVIEW_SPEED=1 sets the simulation speed, 10 by default.
use bevy::prelude::*;
use bevy::window::WindowResolution;
use evolution_sim::state::{AppState, Paused, SimSpeed, SimStats};
use evolution_sim::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds: f32 = args.next().and_then(|v| v.parse().ok()).unwrap_or(20.0);
    let out = args
        .next()
        .unwrap_or_else(|| "test_output/game.png".to_string());
    let mut settings = config::Settings::default();
    settings.simulation.seed = 42;
    settings.simulation.plankton = on("PREVIEW_PLANKTON");
    settings.simulation.minerals = on("PREVIEW_MINERALS");
    if on("PREVIEW_FIRST_SEA") {
        let sim = &mut settings.simulation;
        sim.map = world_gen::Map::FirstSea(first_sea::Shape::Volcano);
        if on("PREVIEW_HOLLOW") {
            sim.map = world_gen::Map::FirstSea(first_sea::Shape::Hollow);
            sim.world_tiles_height = first_sea::Shape::HOLLOW;
            sim.world_height = sim.world_tiles_height as f32 * 20.0;
        }
        sim.world_tiles_width = sim.map.width(sim.world_tiles_height);
        sim.world_width = sim.world_tiles_width as f32 * 20.0;
    }
    let hz = settings.simulation.target_ups;
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Game Preview".into(),
                resolution: WindowResolution::new(1600, 900),
                present_mode: if crowd() > 0 {
                    bevy::window::PresentMode::AutoNoVsync
                } else {
                    default()
                },
                ..default()
            }),
            ..default()
        }))
        .insert_resource(Time::<Fixed>::from_hz(hz))
        .insert_resource(settings)
        .init_state::<AppState>()
        .insert_state(AppState::InGame)
        .init_resource::<Paused>()
        .init_resource::<SimStats>()
        .init_resource::<state::SimLog>()
        .init_resource::<state::SystemTimings>()
        .init_resource::<state::PerformanceMetrics>()
        .init_resource::<analytics::AnalyticsData>()
        .insert_resource(preview::capture_after(90, out))
        .insert_resource(Until(seconds))
        .init_resource::<Timed>()
        .add_plugins((
            camera::CameraPlugin,
            world::WorldPlugin,
            sim::SimulationPlugin,
            plants::PlantsPlugin,
            ui::UiPlugin,
            save::SavePlugin,
            charts::ChartsPlugin,
            creature_inspect::CreatureInspectPlugin,
            world_gen::WorldGenPlugin,
            bevy::sprite_render::Material2dPlugin::<world_mesh::TerrainMaterial>::default(),
            lighting::EntityLightPlugin,
        ))
        .insert_resource(
            currents::Currents::new(std::env::var_os("PREVIEW_CURRENTS").is_some())
                .with_tide(on("PREVIEW_TIDE")),
        )
        .insert_resource(jointed::JointedWorld(on("PREVIEW_JOINTED")))
        .insert_resource(budget::RealEnergy {
            on: on("PREVIEW_ENERGY"),
            warmth: on("PREVIEW_WARMTH"),
            barred: f32::from(on("PREVIEW_PLANKTON")),
        })
        .insert_resource({
            let mut r = microbes::LivingMicrobes::new(on("PREVIEW_MICROBES"));
            r.colonies = on("PREVIEW_COLONIES");
            r.engulfing = on("PREVIEW_ENGULF");
            r.rooting = on("PREVIEW_ROOTS");
            r.clinging = on("PREVIEW_CLING");
            r.sinking = on("PREVIEW_SINK");
            r.blobs = on("PREVIEW_BLOBS");
            r.forms = on("PREVIEW_FORMS");
            r.squeeze = on("PREVIEW_SQUEEZE");
            r.sizes = on("PREVIEW_SIZES");
            r
        })
        .add_systems(
            PostUpdate,
            (close_up, follow_mat)
                .chain()
                .before(bevy::transform::TransformSystems::Propagate),
        )
        .add_systems(Update, (run, bloom, preview::capture_preview.run_if(ready)))
        .add_systems(
            Update,
            wall.run_if(
                in_state(AppState::InGame).and(|| std::env::var_os("PREVIEW_WALL").is_some()),
            ),
        )
        .add_systems(
            Update,
            (away, food_fall, open_brain, toggle.after(run)).run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            Update,
            ground_line.run_if(in_state(AppState::InGame).and(|| on("PREVIEW_GROUND"))),
        )
        .add_systems(Update, (keep_crowd, time_frames).run_if(|| crowd() > 0))
        .run();
}

/// A line where `WorldGrid::ground_at` changes sign, in the middle of the view.
fn ground_line(
    (grid, settings): (Res<world::WorldGrid>, Res<config::Settings>),
    camera: Single<&Transform, With<Camera2d>>,
    mut gizmos: Gizmos,
) {
    let sim = &settings.simulation;
    let depth = |at: Vec2| grid.ground_at(at, sim.world_width, sim.world_height).depth;
    let middle = camera.translation.truncate();
    for i in 0..160 * 160 {
        let at = middle + Vec2::new((i % 160) as f32 - 80.0, (i / 160) as f32 - 80.0);
        for side in [Vec2::X, Vec2::Y] {
            if (depth(at) > 0.0) != (depth(at + side) > 0.0) {
                let across = side.perp() * 0.5;
                let edge = at + side * 0.5;
                gizmos.line_2d(edge - across, edge + across, Color::srgb(1.0, 0.1, 0.9));
            }
        }
    }
}

/// Outline or break the thinnest wall there is at the start.
fn wall(
    grid: Res<world::WorldGrid>,
    settings: Res<config::Settings>,
    mut breaking: ResMut<passages::Breaking>,
    mut gizmos: Gizmos,
    mut way: Local<Option<passages::Passage>>,
) {
    let first = way.is_none();
    let way = way.get_or_insert_with(|| {
        let walls = passages::Walls::survey(&grid);
        (0..grid.width * grid.height)
            .filter_map(|i| walls.passage(&grid, i))
            .min_by_key(|p| p.thickness)
            .expect("no wall to break")
    });
    let sim = &settings.simulation;
    if std::env::var("PREVIEW_WALL").as_deref() == Ok("edge") {
        let size = (sim.world_width, sim.world_height);
        ui::walls::outline(&mut gizmos, &grid, size, way, true);
    } else if first {
        breaking.0.push((way.clone(), 0));
    }
    if first {
        let i = way.tiles[way.tiles.len() / 2];
        println!("wall at {},{}", i % grid.width, i / grid.width);
    }
}

/// Whether the frame times have been printed.
#[derive(Resource, Default)]
struct Timed(bool);

fn crowd() -> usize {
    std::env::var("PREVIEW_CROWD").map_or(0, |v| v.parse().unwrap())
}

/// Replace the dead with well-fed strangers in random open water.
fn keep_crowd(
    mut commands: Commands,
    settings: Res<config::Settings>,
    grid: Res<world::WorldGrid>,
    mut families: ResMut<analytics::AnalyticsData>,
    animals: Query<(), With<components::Creature>>,
    mut random: Local<Option<StdRng>>,
) {
    let rng = random.get_or_insert_with(|| StdRng::seed_from_u64(7));
    let sim = &settings.simulation;
    let half = Vec2::new(sim.world_width, sim.world_height) * 0.5;
    let mut missing = crowd().saturating_sub(animals.iter().len());
    for _ in 0..missing * 20 {
        let at = Vec2::new(
            rng.random_range(-half.x..half.x),
            rng.random_range(-half.y..half.y),
        );
        if missing == 0 {
            break;
        }
        if grid.is_blocked_at(at, sim.world_width, sim.world_height) {
            continue;
        }
        let genome = genome::Genome::from_rng(rng);
        let mut animal = components::CreatureBundle::new(at, genome, rng, None, 80.0);
        animal.lineage = families.families.imported();
        commands.spawn((animal, DespawnOnExit(AppState::InGame)));
        missing -= 1;
    }
}

/// Frame times once the ocean has settled, in milliseconds.
fn time_frames(
    time: Res<Time<Real>>,
    stats: Res<SimStats>,
    animals: Query<&ViewVisibility, With<components::Creature>>,
    skins: Query<&ViewVisibility, With<jointed::JointedSkin>>,
    mut timings: ResMut<state::SystemTimings>,
    mut frames: Local<Vec<f32>>,
    mut timed: ResMut<Timed>,
) {
    if stats.elapsed < 5.0 || frames.len() == 600 {
        return;
    }
    if frames.is_empty() {
        timings.take_accumulated();
    }
    frames.push(time.delta_secs() * 1000.0);
    if frames.len() == 600 {
        timed.0 = true;
        frames.sort_by(f32::total_cmp);
        println!(
            "frames,{} animals,{} skins on screen,median {:.2} ms,p95 {:.2} ms,p99 {:.2} ms",
            animals.iter().len(),
            skins.iter().filter(|v| v.get()).count(),
            frames[300],
            frames[570],
            frames[594]
        );
        // Mean cost of each system per run, dearest first.
        let mut costs: Vec<_> = timings.take_accumulated().into_iter().collect();
        costs.sort_by_key(|(_, cost)| std::cmp::Reverse(cost.sum / cost.count.max(1)));
        for (name, cost) in costs.iter().take(20) {
            let mean = cost.sum.as_secs_f64() * 1e6 / f64::from(cost.count);
            println!("cost,{name},{mean:.1} us");
        }
    }
}

fn on(name: &str) -> bool {
    std::env::var(name).as_deref() == Ok("1")
}

/// Simulated seconds to reach before the screenshot.
#[derive(Resource)]
struct Until(f32);

fn ready(until: Res<Until>, stats: Res<SimStats>, timed: Res<Timed>) -> bool {
    // A slow run must still report, or only the fast ones would be seen.
    stats.elapsed >= until.0 && (timed.0 || crowd() == 0)
}

/// Pay for a food fall where the camera looks, or as near above as it fits.
fn food_fall(
    (until, stats): (Res<Until>, Res<SimStats>),
    settings: Res<config::Settings>,
    grid: Res<world::WorldGrid>,
    mut analytics: ResMut<analytics::AnalyticsData>,
    mut falling: ResMut<falls::Falling>,
    camera: Single<&Transform, With<Camera2d>>,
    mut done: Local<bool>,
) {
    let Some(before) = std::env::var("PREVIEW_FALL")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    else {
        return;
    };
    if *done || stats.elapsed < until.0 - before {
        return;
    }
    *done = true;
    let sim = &settings.simulation;
    let (_, body) = falls::body(sim.seed, 0);
    let size = (sim.world_width, sim.world_height);
    let middle = camera.translation.truncate();
    let spots = (0..60)
        .flat_map(|i| [-1.0, 1.0].map(|side| middle + Vec2::new(side * i as f32 * 10.0, 80.0)));
    if let Some(at) = spots
        .into_iter()
        .find(|p| falls::fits(&body, *p, &grid, size))
    {
        analytics.discoveries.steady += 1000.0;
        let price = analytics.discoveries.fall_price();
        falling.0.push((at, price));
    }
}

/// Leave the ocean halfway and come back just before the picture.
fn away(
    until: Res<Until>,
    stats: Res<SimStats>,
    analytics: Res<analytics::AnalyticsData>,
    mut recap: ResMut<ui::recap::Recap>,
    mut step: Local<u8>,
) {
    if std::env::var("PREVIEW_PANEL").as_deref() != Ok("away") {
        return;
    }
    if *step == 0 && stats.elapsed >= until.0 * 0.5 {
        recap.leave(&analytics);
        *step = 1;
    } else if *step == 1 && stats.elapsed >= until.0 - 5.0 {
        recap.come_back(&analytics);
        *step = 2;
    }
}

/// Show the whole brain of the animal in view.
fn open_brain(mut contexts: bevy_egui::EguiContexts, mut done: Local<bool>) {
    if !*done
        && std::env::var("PREVIEW_PANEL").as_deref() == Ok("brain")
        && let Ok(ctx) = contexts.ctx_mut()
    {
        ui::brain::open(ctx);
        *done = true;
    }
}

/// Open and close the panels in a still ocean, to see what they leave behind.
fn toggle(
    (stats, until): (Res<SimStats>, Res<Until>),
    mut paused: ResMut<Paused>,
    mut layout: ResMut<ui::layout::UiLayout>,
    mut commands: Commands,
    mut frame: Local<u32>,
) {
    if std::env::var("PREVIEW_PANEL").as_deref() != Ok("toggle") || stats.elapsed < until.0 - 2.0 {
        return;
    }
    paused.0 = *frame < 330;
    *frame += 1;
    let open = (60..180).contains(&*frame);
    (layout.left_panel_open, layout.right_panel_open) = (open, open);
    let name = match *frame {
        50 => "before",
        170 => "open",
        182 => "closed",
        320 => "later",
        _ => return,
    };
    let out = std::env::args().nth(2).unwrap_or_default();
    commands
        .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
        .observe(bevy::render::view::screenshot::save_to_disk(format!(
            "{out}.{name}.png"
        )));
}

/// Hold the camera on the cell with the most others that hold on to rock near it.
fn follow_mat(
    cells: Query<(&components::Position, &microbes::Cell)>,
    (grid, settings): (Res<world::WorldGrid>, Res<config::Settings>),
    mut camera: Single<&mut Transform, With<Camera2d>>,
) {
    if !on("PREVIEW_MAT") {
        return;
    }
    // The middle of the map is open from the start, and lit.
    let sim = &settings.simulation;
    let open = |at: Vec2| {
        let (x, y) = grid.world_to_tile(at, sim.world_width, sim.world_height);
        x.abs_diff(grid.width / 2) < grid.width / 5 && y < grid.height * 3 / 4
    };
    let held = cells.iter().filter(|c| c.1.held && open(c.0.0));
    let held: Vec<Vec2> = held.map(|c| c.0.0).collect();
    let near = |at: &&Vec2| held.iter().filter(|o| o.distance(**at) < 40.).count();
    if let Some(at) = held.iter().max_by_key(near) {
        camera.translation = at.extend(camera.translation.z);
    }
}

type Place = &'static components::Position;
type Dead = (Place, &'static components::FoodBud);

fn close_up(
    settings: Res<config::Settings>,
    mut selected: ResMut<creature_inspect::SelectedCreature>,
    animals: Query<(Entity, &components::Position), With<components::Creature>>,
    (dead, cells): (
        Query<Dead, With<carcass::Carcass>>,
        Query<Place, With<microbes::Cell>>,
    ),
    plants: Query<(
        &components::Position,
        &components::PlantSpecies,
        &components::StemSkeleton,
    )>,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
    grid: Res<world::WorldGrid>,
) {
    let Some(zoom) = std::env::var("PREVIEW_ZOOM")
        .ok()
        .and_then(|v| v.parse().ok())
    else {
        return;
    };
    if let Projection::Orthographic(o) = &mut *camera.1 {
        o.scale = zoom;
    }
    let tile: Option<Vec<f32>> = std::env::var("PREVIEW_AT")
        .ok()
        .map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect());
    if let Some([x, y]) = tile.as_deref() {
        let sim = &settings.simulation;
        camera.0.translation.x = (x + 0.5) * 20.0 - sim.world_width * 0.5;
        camera.0.translation.y = sim.world_height * 0.5 - (y + 0.5) * 20.0;
        return;
    }
    if on("PREVIEW_CELLS") {
        let all: Vec<Vec2> = cells.iter().map(|at| at.0).collect();
        let near = |at: &Vec2| all.iter().filter(|b| b.distance(*at) < 40.0).count();
        if let Some(at) = all.iter().max_by_key(|at| near(at)) {
            println!("cells,{},{} near {at}", all.len(), near(at));
            camera.0.translation = at.extend(camera.0.translation.z);
        }
        return;
    }
    if let Ok(kind) = std::env::var("PREVIEW_PLANT") {
        let of_kind = |k: &components::PlantSpecies| format!("{k:?}").eq_ignore_ascii_case(&kind);
        if let Some((at, ..)) = plants.iter().filter(|p| of_kind(p.1)).max_by_key(|p| {
            let sim = &settings.simulation;
            let (_, y) = grid.world_to_tile(p.0.0, sim.world_width, sim.world_height);
            let deep = if on("PREVIEW_DEEP") { y } else { 0 };
            (deep, p.2.grown_nodes)
        }) {
            let sim = &settings.simulation;
            let tile = (at.0 * Vec2::new(1., -1.)
                + Vec2::new(sim.world_width, sim.world_height) * 0.5)
                / 20.0;
            println!("{kind},{},{}", tile.x as usize, tile.y as usize);
            camera.0.translation = at.0.extend(camera.0.translation.z);
        }
        return;
    }
    let share = std::env::var("PREVIEW_CARCASS").ok();
    if let Some(share) = share.and_then(|v| v.parse::<f32>().ok()) {
        let off = |bud: &components::FoodBud| (bud.fraction() - share).abs();
        if let Some((at, bud)) = dead.iter().min_by(|a, b| off(a.1).total_cmp(&off(b.1))) {
            camera.0.translation = at.0.extend(camera.0.translation.z);
            println!("carcass,{:.2},{}", bud.fraction(), at.0);
        }
        return;
    }
    if !selected.0.is_some_and(|e| animals.contains(e)) {
        selected.0 = animals
            .iter()
            .min_by(|a, b| a.1.0.length().total_cmp(&b.1.0.length()))
            .map(|(e, _)| e);
    }
    if let Some((_, at)) = selected.0.and_then(|e| animals.get(e).ok()) {
        camera.0.translation = at.0.extend(camera.0.translation.z);
    }
}

/// Made-up plankton, green patches near the surface and pale ones at vents.
fn bloom(mut grid: ResMut<world::WorldGrid>) {
    if on("PREVIEW_BLOOM") && grid.plankton.is_none() {
        let (w, h, tiles) = grid.export_tiles();
        let mut plankton = plankton::Plankton::barren(w * h);
        for (i, tile) in tiles.iter().enumerate().filter(|t| t.1.kind.is_water()) {
            let deep = (i / w) as f32 / h as f32;
            let patch = 0.5 + 0.5 * ((i % w) as f32 * 0.13).sin();
            plankton.living[i] = [
                0.5 * patch * (1.0 - deep * 3.0).max(0.0),
                tile.h2s.min(0.5),
                0.0,
            ];
        }
        grid.plankton = Some(plankton);
    }
}

fn run(
    mut paused: ResMut<Paused>,
    mut speed: ResMut<SimSpeed>,
    mut shown: ResMut<ui::layers::Shown>,
    mut welcome: ResMut<ui::onboarding::OnboardingState>,
    mut layout: ResMut<ui::layout::UiLayout>,
    mut menu: ResMut<state::PauseMenuOpen>,
    mut walls: ResMut<ui::walls::WallTool>,
) {
    walls.reveal = on("PREVIEW_REVEAL");
    let panel = std::env::var("PREVIEW_PANEL").unwrap_or_default();
    menu.0 = panel == "pause";
    let tab = match panel.as_str() {
        "layers" => Some(ui::layout::RightTab::Layers),
        "journal" => Some(ui::layout::RightTab::Journal),
        "families" => Some(ui::layout::RightTab::Families),
        "charts" => Some(ui::layout::RightTab::Analytics),
        _ => None,
    };
    if panel == "watch" {
        layout.watch = true;
    }
    if let Some(tab) = tab {
        layout.right_panel_open = true;
        layout.right_tab = tab;
    }
    welcome.show_onboarding = false;
    paused.0 = false;
    speed.0 = std::env::var("PREVIEW_SPEED").map_or(10.0, |v| v.parse().unwrap());
    let layer = std::env::var("PREVIEW_LAYER").ok().and_then(|name| {
        ui::layers::Layer::ALL
            .into_iter()
            .find(|l| l.label() == name)
    });
    if shown.0 != layer {
        shown.0 = layer;
    }
}
