//! Equal food stocks, two ways of getting at them. Run only the relevant
//! desktop systems. No environmental production or free arrivals.
use super::*;
use crate::components::{CreatureBundle, Microbe};
use crate::genome::Genome;
use crate::world::{LightGrid, SignalGrid, Tile};
use bevy::ecs::schedule::ScheduleLabel;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::io::{BufWriter, Write};

mod camera;
mod contest;
mod metabolism;

const N: usize = 15;
const SIDE: f32 = N as f32 * 20.0;
const ROOTS: [u64; 2] = [19, 629];

fn read_donors(folder: &Path, minute: u64) -> Vec<Donor> {
    let path = folder.join(format!("donors-{}.ron", minute * 60 * HZ));
    let donors: Vec<Donor> = ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(
        ROOTS
            .iter()
            .all(|r| donors.iter().any(|d| d.line.root == *r))
    );
    assert!(donors.iter().all(|d| ROOTS.contains(&d.line.root)));
    assert!(donors.windows(2).all(|w| w[0].line.id < w[1].line.id));
    donors
}

fn output(name: &str, header: &str) -> BufWriter<std::fs::File> {
    std::fs::create_dir_all("target/measure").unwrap();
    let mut out =
        BufWriter::new(std::fs::File::create(format!("target/measure/{name}.csv")).unwrap());
    writeln!(out, "{header}").unwrap();
    out
}

#[derive(Resource, Default)]
struct Held(bool);

fn hold_open(held: Res<Held>, mut query: Query<&mut NeuralActions, With<Creature>>) {
    if held.0 {
        for mut actions in &mut query {
            actions.eat = 1.;
            actions.emit_signal = 0.;
        }
    }
}

fn tank() -> App {
    bevy::tasks::ComputeTaskPool::get_or_init(Default::default);
    let mut settings = Settings::default();
    let s = &mut settings.simulation;
    s.world_tiles_width = N;
    s.world_tiles_height = N;
    s.world_width = SIDE;
    s.world_height = SIDE;
    s.population_cap = 500;
    let mut app = App::new();
    app.insert_resource(settings)
        .insert_resource(State::new(crate::state::AppState::InGame))
        .insert_resource(LightGrid::new(N, N))
        .insert_resource(crate::jointed::JointedWorld(true))
        .insert_resource(crate::budget::RealEnergy {
            on: true,
            warmth: true,
            barred: 1.,
        })
        .init_resource::<Held>()
        .init_resource::<crate::state::Paused>()
        .init_resource::<crate::state::SystemTimings>()
        .init_resource::<crate::creature_ai::MicrobeScent>()
        .add_systems(
            FixedUpdate,
            (
                crate::world::step_signals,
                crate::jointed::attach_bodies,
                crate::spatial::rebuild_spatial_hash,
                crate::creature_ai::scent_microbes,
                crate::creature_ai::sensor_system,
                crate::creature_ai::neural_ai_system,
                sim::memory_formation_system,
                sim::memory_decay_system,
                sim::memory_navigation_system,
                crate::creature_ai::motor_system,
                hold_open,
                signal_emission_system,
                sim::forage_system,
                sim::movement_system,
                swim_system.run_if(|held: Res<Held>| !held.0),
                sim::metabolism_system,
            )
                .chain()
                .in_set(OceanPhase::Animals),
        );
    crate::ledger::install(&mut app);
    for label in [
        FixedFirst.intern(),
        FixedUpdate.intern(),
        FixedPostUpdate.intern(),
    ] {
        app.edit_schedule(label, |s| {
            s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
        });
    }
    app
}

fn reset(world: &mut World, held: bool) {
    world.insert_resource(Held(held));
    world.insert_resource(crate::spatial::SpatialHash::new(100.));
    world.insert_resource(crate::spatial::SensorSpatialHash::new(100.));
    world.insert_resource(SignalGrid::new(N, N));
    world.insert_resource(SimStats::default());
    world.insert_resource(Time::<()>::default());
    world.insert_resource(Ledger::default());
    world.insert_resource(sim::FamilyAudit::default());
    let mut grid = WorldGrid::new(N, N);
    for y in 0..N {
        for x in 0..N {
            let tile = grid.tile_mut(x, y);
            *tile = Tile::default_water(1.);
            tile.temperature = 20.;
            tile.oxygen = crate::world::do_saturation(20.);
        }
    }
    let mut p = crate::plankton::Plankton::barren(N * N);
    p.splits = true;
    grid.plankton = Some(p);
    world.insert_resource(grid);
}

fn step(world: &mut World, tick: u64) {
    world
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_nanos(16_666_667));
    world.resource_mut::<SimStats>().elapsed = 30. + tick as f32 / HZ as f32;
    world.run_schedule(FixedFirst);
    world.run_schedule(FixedUpdate);
    world.run_schedule(FixedPostUpdate);
    let ledger = world.resource::<Ledger>();
    assert_eq!(ledger.tick, tick);
    ledger.assert_balanced();
    world.clear_trackers();
}

// Supply exactly the stated amounts to each tile, in stored energy units.
fn stock(world: &mut World, width: usize, cells: f32, plankton: f32) -> Vec<Entity> {
    by_column(world, width, |_| [cells, plankton])
}

fn by_column(world: &mut World, width: usize, supply: impl Fn(usize) -> [f32; 2]) -> Vec<Entity> {
    let mut ids = Vec::new();
    let start = (N - width) / 2;
    let center = (N / 2) as f32;
    for y in start..start + width {
        for x in start..start + width {
            let [cells, plankton] = supply(x);
            if cells > 0. {
                let pos = Vec2::new(x as f32 - center, center - y as f32) * 20.;
                ids.push(
                    world
                        .spawn((
                            Microbe,
                            Position(pos),
                            Energy {
                                current: cells,
                                max: cells,
                            },
                        ))
                        .id(),
                );
            }
            world
                .resource_mut::<WorldGrid>()
                .plankton
                .as_mut()
                .unwrap()
                .living[y * N + x][LIGHT] = plankton / sim::TILE_FORAGE_RATE;
        }
    }
    ids
}

fn adult(d: &Donor, mouth: Vec2, heading: f64, fraction: f32) -> (CreatureBundle, JointedBody) {
    let genome = Genome::from_bytes(&d.genome).expect("archived genome");
    assert_eq!(genome.to_bytes(), d.genome);
    let body = JointedBody::new(&genome, heading);
    let start = fraction * genome.reserve();
    let mut bundle = CreatureBundle::new(
        mouth - body.mouth(),
        genome,
        &mut ChaCha8Rng::seed_from_u64(0),
        None,
        start,
    );
    bundle.lineage = d.line;
    bundle.brain = d.brain.clone();
    bundle.age.0 = 30.;
    bundle.juvenile.elapsed = bundle.juvenile.period;
    (bundle, body)
}

#[derive(Debug, PartialEq)]
struct Score {
    capacity: f32,
    net: f32,
    removed: f64,
    absorbed: f64,
    loss: f64,
    muscles: f64,
    signal: f64,
    upkeep: f64,
    attempts: u64,
    ticks: u64,
    peak: f64,
}

fn meal(world: &mut World, d: &Donor, held: bool, pose: usize, cells: f32, plankton: f32) -> Score {
    observe(world, d, held, pose, cells, plankton, |_, _, _, _| {})
}

fn observe(
    world: &mut World,
    d: &Donor,
    held: bool,
    pose: usize,
    cells: f32,
    plankton: f32,
    mut sample: impl FnMut(&World, Entity, &[Entity], u64),
) -> Score {
    reset(world, held);
    let ids = stock(world, 5, cells, plankton);
    let heading = if pose < 4 { 0. } else { std::f64::consts::PI };
    let offset = [0., 4., 7., 9.][pose % 4] * if pose < 4 { 1. } else { -1. };
    let (bundle, body) = adult(d, Vec2::new(0., offset), heading, 0.5);
    let capacity = bundle.energy.max;
    let start = bundle.energy.current;
    let animal = world.spawn((bundle, body)).id();
    world
        .resource_mut::<sim::FamilyAudit>()
        .families
        .entry(d.line.root)
        .or_default()
        .living = 1;
    sample(world, animal, &ids, 0);
    for tick in 1..=4 * HZ {
        step(world, tick);
        sample(world, animal, &ids, tick);
        if world.get::<Energy>(animal).unwrap().current <= 0. {
            break;
        }
    }
    let ledger = world.resource::<Ledger>();
    let credit = |label| {
        ledger
            .totals
            .get(&(Pool::Animal, label))
            .copied()
            .unwrap_or_default()
    };
    let food = |a: &crate::ledger::Inventory| {
        a[Pool::Microbial as usize] + a[Pool::Plankton as usize] * f64::from(sim::TILE_FORAGE_RATE)
    };
    let removed = food(&ledger.opening) - food(&ledger.end);
    assert_eq!(food(&ledger.opening), f64::from((cells + plankton) * 25.));
    let absorbed =
        credit("microbes") + credit("plankton") + credit("diet penalty") + credit("diet bonus");
    assert!(
        absorbed >= 0. && absorbed <= removed * f64::from(crate::budget::FLESH_ABSORBED) + 0.0001
    );
    let score = Score {
        capacity,
        net: world.get::<Energy>(animal).unwrap().current.max(0.) - start,
        removed,
        absorbed,
        loss: -credit("capacity"),
        muscles: -credit("muscles"),
        signal: -credit("signal"),
        upkeep: -credit("metabolism") - credit("fermenting"),
        attempts: world.resource::<sim::FamilyAudit>().families[&d.line.root].attempts,
        ticks: ledger.tick,
        peak: ledger.peak.iter().copied().fold(0., f64::max),
    };
    world.despawn(animal);
    for e in ids {
        world.despawn(e);
    }
    score
}

#[test]
#[ignore = "run after archiving the 61002 donors"]
fn matched_meals() {
    let Some(dir) = std::env::var_os("NICHE_SOURCE") else {
        return;
    };
    let mut out = output(
        "acute",
        "minute,root,id,mode,pose,dose,source,capacity,net,removed,absorbed,overflow,muscles,signal,upkeep,attempts,ticks,residual",
    );
    let mut app = tank();
    let start = Instant::now();
    for minute in [50, 60, 70, 80, 90, 100] {
        let donors = read_donors(Path::new(&dir), minute);
        for d in &donors {
            for (mode, poses, doses) in [
                ("free", 8, &[0., 0.375, 1.5, 6.][..]),
                ("held", 1, &[1.5][..]),
            ] {
                for pose in 0..poses {
                    for &dose in doses {
                        for (source, cell, p) in [("cells", dose, 0.), ("plankton", 0., dose)] {
                            if dose == 0. && source == "plankton" {
                                continue;
                            }
                            let label = if dose == 0. { "empty" } else { source };
                            let s = meal(app.world_mut(), d, mode == "held", pose, cell, p);
                            writeln!(out,"{minute},{},{},{mode},{pose},{dose},{label},{},{},{},{},{},{},{},{},{},{},{}",
                                d.line.root,d.line.id,s.capacity,s.net,s.removed,s.absorbed,s.loss,s.muscles,s.signal,s.upkeep,s.attempts,s.ticks,s.peak).unwrap();
                        }
                    }
                }
            }
        }
        out.flush().unwrap();
        println!(
            "minute {minute}, {} donors in {:?}",
            donors.len(),
            start.elapsed()
        );
    }
}

fn example(seed: u64) -> Donor {
    let mut g = Genome::from_rng(&mut ChaCha8Rng::seed_from_u64(seed));
    g.bytes[crate::genome::OFF_FOOD_MASK] = crate::genome::FOOD_NUTRIENT;
    Donor {
        line: Lineage {
            id: seed,
            root: seed,
            ..default()
        },
        genome: g.to_bytes(),
        brain: CreatureBrain::Fixed(Box::new(crate::neural::Brain::from_seed(
            g.decode().neural_seed,
        ))),
        position: [0., 0.],
        age: 0.,
        reserve: 0.,
    }
}

#[test]
fn both_forms_are_funded_and_reset() {
    let mut a = tank();
    let w = a.world_mut();
    let d = example(19);
    let cell = meal(w, &d, true, 0, 1.5, 0.);
    let p = meal(w, &d, true, 0, 0., 1.5);
    assert!(cell.absorbed > 0. && p.absorbed > 0.);
    assert_eq!(cell.muscles + p.muscles, 0.);
    let empty = meal(w, &d, false, 0, 0., 0.);
    assert_eq!(empty.absorbed, 0.);
    assert!(empty.net < 0.);
    assert_eq!(cell, meal(w, &d, true, 0, 1.5, 0.));
    assert_eq!(empty, meal(w, &d, false, 0, 0., 0.));
}
