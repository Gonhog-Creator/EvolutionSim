//! Does moving, steering or opening the mouth pay in a generated ocean?
//! Compiled only for tests.
//!
//! Every animal draws a movement rule and a mouth rule from its own ID, so all
//! of them live side by side in one ocean and share its food. An animal that
//! steers for food knows the answer, so its gain is the most that better senses
//! and brains could earn with these bodies.
use bevy::prelude::*;
use rand::{SeedableRng, rngs::StdRng};
use std::collections::BTreeMap;

use crate::components::*;
use crate::config::Settings;
use crate::creature_ai::{NeuralOutputs, SensorArray, motor, motor_system, neural_ai_system};
use crate::genome::{FoodType, Genome};
use crate::jointed::{JointedBody, SwimTrial, swim_system};
use crate::lineage::Lineage;
use crate::sim::{OceanPhase, forage_system, pulse_rank};
use crate::world::WorldGrid;

const MOVES: [&str; 7] = ["own", "limp", "food", "scent", "smell", "flesh", "oracle"];
/// World units within which the `oracle` knows of a carcass, eyes or not.
const KNOWN: f32 = 200.0;
/// Weakest smell to one side, and weakest pull to one side, that count when
/// asking whether a brain turns toward what it smells.
const CLEAR: f32 = 0.05;
const GAITS: [&str; 2] = ["own", "good"];
/// Links that the `LINKS` trial adds to an animal's own body.
const EXTRA: [i32; 4] = [-1, 0, 1, 3];
const MOUTHS: [&str; 2] = ["own", "open"];

#[derive(Component, Clone, Default)]
struct Arm {
    steer: usize,
    mouth: usize,
    gait: usize,
    speed: f32,
    cost: f32,
    /// Which way the head turns when the left side pulls, and which end leads.
    turn: f32,
    ahead: f32,
    extra: usize,
    before: f32,
    eaten: f64,
    ticks: u32,
    gain: [f32; 2],
    from: Vec2,
    travel: f32,
    /// Ticks with a clear smell to one side and a clear pull, and those in
    /// which the pull turns the animal toward the smell.
    turns: [u32; 2],
}

/// Leave every animal its own brain, mouth and stroke.
#[derive(Resource)]
struct Natural(bool);

/// Give every animal its own body with a link more or less, drawn from its ID.
/// Copies sit beside the middle link, as a mutation would put them.
#[derive(Resource)]
struct Lengths(bool);

/// `TARGET=smell`, `flesh` or `oracle`: half of the families steer that way, all
/// others keep their brains. Both live in one ocean, and all keep their own
/// strokes and mouths. `smell` follows the two noses. `flesh` goes where the
/// eyes show meat. `oracle` knows of every carcass nearby, which no sense
/// tells it, and is the upper limit. Without a target the brain decides.
#[derive(Resource)]
struct Target(Option<usize>);

/// Mixed into every draw. IDs start at one in each ocean, so without it the
/// same founders would get the same rules in all of them.
#[derive(Resource)]
struct Draw(u64);

fn lengthen(genome: &Genome, extra: i32) -> Genome {
    let mut genome = genome.clone();
    genome.list_links();
    let middle = genome.links.len() / 2;
    if extra < 0 {
        if genome.links.len() > 1 {
            genome.links.remove(middle);
        }
    } else {
        for _ in 0..extra {
            if genome.links.len() < crate::chain::MOST {
                genome.links.insert(middle, genome.links[middle]);
            }
        }
    }
    genome
}

/// The fastest head-first swimmer among 2,000 random genomes.
#[derive(Resource)]
struct GoodStroke(Genome);

fn good_stroke() -> GoodStroke {
    use rayon::prelude::*;
    let best = (0..2000u64)
        .into_par_iter()
        .map(|i| Genome::from_rng(&mut StdRng::seed_from_u64(i)))
        .map(|g| (SwimTrial::run(&g).speed, g))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();
    GoodStroke(best.1)
}

#[allow(clippy::type_complexity)]
fn assign(
    mut commands: Commands,
    mut animals: Query<
        (
            Entity,
            &Lineage,
            &CreatureGenome,
            &CreatureBrain,
            &CreaturePhenotype,
            &Position,
            &mut JointedBody,
        ),
        (With<Creature>, Without<Arm>),
    >,
    good: Res<GoodStroke>,
    natural: Res<Natural>,
    (lengths, target): (Res<Lengths>, Res<Target>),
    ocean: Res<Draw>,
) {
    for (entity, line, genome, brain, plan, pos, mut body) in &mut animals {
        let draw = if natural.0 {
            0
        } else {
            pulse_rank(line.id ^ ocean.0)
        };
        // With a target, families differ in steering alone.
        let plain = target.0.is_some();
        let gait = if plain { 0 } else { (draw / 8 % 2) as usize };
        let mut swim = SwimTrial::run(&genome.0);
        let mut extra = 1;
        if lengths.0 {
            extra = (pulse_rank(line.id ^ ocean.0) % 4) as usize;
            let other = lengthen(&genome.0, EXTRA[extra]);
            *body = body.with_gait_of(&other);
            swim = SwimTrial::run(&other);
        }
        if gait == 1 {
            *body = body.with_gait_of(&good.0);
            swim = SwimTrial::run(&good.0);
        }
        commands.entity(entity).insert(Arm {
            steer: match target.0 {
                Some(target) if pulse_rank(line.root ^ ocean.0) & 1 == 1 => target,
                Some(_) => 0,
                None => (draw % 4) as usize,
            },
            mouth: if plain { 0 } else { (draw / 4 % 2) as usize },
            gait,
            extra,
            speed: swim.speed as f32,
            cost: swim.cost as f32,
            turn: (swim.turn as f32).signum(),
            ahead: (swim.speed as f32).signum(),
            from: pos.0,
            gain: [13, 24].map(|sensor| {
                steering(brain, sensor, plan.0.eye_count.min(2))
                    * (swim.turn as f32).signum()
                    * (swim.speed as f32).signum()
            }),
            ..default()
        });
    }
}

/// How hard a brain pulls to the left when a sense reports food on the left,
/// averaged over 32 fixed situations.
pub(crate) fn steering(brain: &CreatureBrain, sensor: usize, eyes: usize) -> f32 {
    let CreatureBrain::Fixed(brain) = brain else {
        return 0.0;
    };
    let mut total = 0.0;
    for case in 0..32u64 {
        let mut seen = std::array::from_fn(|i| {
            (pulse_rank(case * 64 + i as u64) as f64 / u64::MAX as f64) as f32
        });
        for i in [6, 7, 12, 13, 14, 15, 19, 24, 27] {
            seen[i] = seen[i] * 2.0 - 1.0;
        }
        for (side, sign) in [(0.5, 1.0), (-0.5, -1.0)] {
            seen[sensor] = side;
            let mut fresh = brain.clone();
            fresh.reset_latch_state();
            let out = fresh.forward_paired(&seen, &crate::creature_ai::mirrored(&seen, eyes));
            total += sign * (out[motor::LEFT] - out[motor::RIGHT]);
        }
    }
    total / 64.0
}

#[allow(clippy::type_complexity)]
fn steer(
    grid: Res<WorldGrid>,
    settings: Res<Settings>,
    // The dead keep their brains and senses, but are no longer creatures.
    mut animals: Query<
        (
            &Position,
            &JointedBody,
            &SensorArray,
            &mut NeuralOutputs,
            &mut Arm,
            &CreaturePhenotype,
        ),
        With<Creature>,
    >,
    dead: Query<(&Position, &FoodBud), With<crate::carcass::Carcass>>,
) {
    let sim = &settings.simulation;
    let (w, h) = (sim.world_width, sim.world_height);
    for (pos, body, senses, mut out, mut arm, plan) in &mut animals {
        arm.ticks += 1;
        if arm.ticks.is_multiple_of(60) {
            arm.travel += arm.from.distance(pos.0);
            arm.from = pos.0;
        }
        let facing = body.facing();
        let left = Vec2::new(-facing.y, facing.x);
        let smell = Vec2::new(
            senses.data[crate::creature_ai::SCENT_AHEAD],
            senses.data[crate::creature_ai::SCENT_LEFT],
        );
        // Asked before anything overrules the brain.
        let pull = (out.values[motor::LEFT] - out.values[motor::RIGHT]) * arm.turn * arm.ahead;
        if smell.y.abs() > CLEAR && pull.abs() > CLEAR {
            arm.turns[0] += 1;
            arm.turns[1] += u32::from(smell.y * pull > 0.0);
        }
        let eats_flesh = plan.0.food_mask & FoodType::Meat.mask() != 0;
        let side = match arm.steer {
            1 => {
                out.values[motor::LEFT] = -1.0;
                out.values[motor::RIGHT] = -1.0;
                None
            }
            2 => Some(Vec2::new(senses.data[12], senses.data[13])),
            3 => {
                let at = |p: Vec2| {
                    let (x, y) = grid.world_to_tile(p, w, h);
                    grid.tile(x, y).nutrients
                };
                let mouth = pos.0 + body.mouth();
                let slope = Vec2::new(
                    at(mouth + Vec2::X * 30.0) - at(mouth - Vec2::X * 30.0),
                    at(mouth + Vec2::Y * 30.0) - at(mouth - Vec2::Y * 30.0),
                );
                Some(Vec2::new(slope.dot(facing), slope.dot(left)))
            }
            4 => Some(smell).filter(|s| *s != Vec2::ZERO),
            5 if eats_flesh => {
                Some(Vec2::new(senses.data[12], senses.data[13])).filter(|s| *s != Vec2::ZERO)
            }
            6 if eats_flesh => {
                let mouth = pos.0 + body.mouth();
                let near = dead.iter().filter(|(_, flesh)| flesh.remaining > 1.0);
                let near = near.map(|(at, _)| at.0 - mouth);
                near.min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
                    .filter(|way| way.length() < KNOWN)
                    .map(|way| Vec2::new(way.dot(facing), way.dot(left)))
            }
            _ => None,
        };
        if let Some(goal) = side {
            let goal = (goal * arm.ahead).normalize_or_zero();
            let bend = if goal.x < 0.0 {
                goal.y.signum()
            } else {
                goal.y
            } * arm.turn;
            out.values[motor::LEFT] = bend.clamp(-1.0, 1.0);
            out.values[motor::RIGHT] = -bend.clamp(-1.0, 1.0);
        }
        if arm.mouth == 1 {
            out.values[motor::EAT] = 1.0;
        }
    }
}

fn hungry(mut animals: Query<(&Energy, &mut Arm), With<Creature>>) {
    for (energy, mut arm) in &mut animals {
        arm.before = energy.current;
    }
}

fn fed(mut animals: Query<(&Energy, &mut Arm), With<Creature>>) {
    for (energy, mut arm) in &mut animals {
        arm.eaten += f64::from(energy.current - arm.before);
    }
}

/// SEED and MINUTES, plus the rules of `testing::generated_ocean`.
#[test]
#[ignore = "measurement"]
fn steer_trial() {
    let number =
        |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap());
    let (seed, minutes) = (number("SEED", 42), number("MINUTES", 10));
    let mut app = crate::testing::generated_ocean(seed);
    app.insert_resource(good_stroke());
    let lengths = std::env::var("LINKS").is_ok();
    app.insert_resource(Natural(lengths || std::env::var("NATURAL").is_ok()));
    app.insert_resource(Lengths(lengths));
    let target = std::env::var("TARGET").ok();
    let target = target.map(|t| MOVES.iter().position(|m| *m == t).unwrap());
    app.insert_resource(Target(target));
    app.insert_resource(Draw(pulse_rank(seed ^ 0x5eed)));
    app.add_systems(
        FixedUpdate,
        (
            (assign, steer)
                .chain()
                .after(neural_ai_system)
                .before(motor_system),
            hungry.after(motor_system).before(forage_system),
            fed.after(forage_system).before(swim_system),
        )
            .in_set(OceanPhase::Animals),
    );
    let mut lives = BTreeMap::<u64, (Lineage, u8, f32, Arm, u32, bool, Genome, u32)>::new();
    for tick in 0..minutes as u32 * 3600 {
        app.update();
        let world = app.world_mut();
        let mut query = world.query_filtered::<(&Lineage, &CreaturePhenotype, &Arm, &CreatureGenome), With<Creature>>();
        lives.values_mut().for_each(|l| l.5 = false);
        let mut mothers = Vec::new();
        for (line, body, arm, genome) in query.iter(world) {
            let life = lives.entry(line.id).or_insert_with(|| {
                mothers.push(line.parent);
                (
                    *line,
                    body.0.food_mask,
                    body.0.size,
                    default(),
                    0,
                    true,
                    genome.0.clone(),
                    tick,
                )
            });
            life.3.clone_from(arm);
            life.5 = true;
        }
        for mother in mothers {
            if let Some(life) = lives.get_mut(&mother) {
                life.4 += 1;
            }
        }
    }
    println!(
        "steer,seed,id,generation,diet,size,move,mouth,seconds,eaten,travel,children,alive,food_gain,scent_gain,ahead,gait,speed,cost,parent,mate,mate_gap,root,mate_root,turn,extra,eyes,born,clear,toward"
    );
    for (id, (line, diet, size, arm, children, alive, genome, born)) in &lives {
        let (parent, mate) = (lives.get(&line.parent), lives.get(&line.mate));
        let gap = match (parent, mate) {
            (Some(a), Some(b)) => crate::genome::SpeciesId::genome_distance(&a.6, &b.6) as i32,
            _ => -1,
        };
        println!(
            "steer,{seed},{id},{},{},{size:.3},{},{},{:.2},{:.3},{:.1},{children},{},{:.4},{:.4},{},{},{:.4},{:.5},{},{},{gap},{},{},{},{},{},{:.2},{},{}",
            line.generation,
            diet & (FoodType::Plant.mask() | FoodType::Meat.mask() | FoodType::Nutrient.mask()),
            MOVES[arm.steer],
            MOUTHS[arm.mouth],
            f64::from(arm.ticks) / 60.0,
            arm.eaten,
            arm.travel,
            u8::from(*alive),
            arm.gain[0],
            arm.gain[1],
            arm.ahead,
            GAITS[arm.gait],
            arm.speed,
            arm.cost,
            line.parent,
            line.mate,
            line.root,
            mate.map_or(0, |m| m.0.root),
            arm.turn,
            EXTRA[arm.extra],
            genome.decode().eye_count,
            f64::from(*born) / 3600.0,
            arm.turns[0],
            arm.turns[1],
        );
    }
}
