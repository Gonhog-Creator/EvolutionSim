//! What is left of a jointed animal after death: its own body.
//!
//! The links keep their shape, each with its share of the flesh. They
//! sink limp through the water, are eaten where a mouth reaches them, and rot
//! into the water around each link. `FoodBud::remaining` is always the sum of
//! the links, so senses, inspectors and the ledger read a carcass like any meat.
//! Sources and limits are in `docs/research/carcasses.md`.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::components::*;
use crate::config::Settings;
use crate::genome::{Genome, Link};
use crate::jointed::{JointedBody, Pose, list};
use crate::ledger::{
    Meter,
    Pool::{Meat, Nutrient},
};
use crate::sim::DECOMPOSITION_NUTRIENT_FRACTION;
use crate::state::{AppState, SystemTimings};
use crate::world::WorldGrid;

/// Mean time that flesh lasts at 20 °C, in seconds. Meat used to stay whole for
/// 60 s and then vanish. This leaves the same food in the water for as long.
const LASTS: f32 = 60.0;
/// Rotting speeds up this much for every 10 °C (lake copepods and cladocerans).
const Q10: f32 = 2.4;
/// Share of its flesh below which a carcass falls apart.
const SCRAPS: f32 = 0.05;
/// World units per second squared. A 4 cm animal is 14.4 units long.
const GRAVITY: f32 = 9.81 * 14.4 / 0.04;
/// How much heavier fresh flesh is than sea water. An assumption, typical of
/// animals without a swim bladder.
const EXCESS: f32 = 0.03;
/// Water dragged along by a body that sinks sideways doubles its inertia.
const INERTIA: f32 = 2.0;

/// Flesh of each link from tail to head, in energy.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Carcass {
    pub flesh: Vec<f32>,
    whole: Vec<f32>,
    /// Drawn size of a young animal, relative to an adult.
    scale: f32,
    /// Length compared with a body of the same genes that lived here. Above 1
    /// only for food falls.
    pub larger: f32,
    /// Energy that has rotted into the water so far.
    pub rotted: f32,
}

impl Carcass {
    /// Share the flesh out by the volume of each link.
    pub fn new(body: &JointedBody, energy: f32, scale: f32) -> Self {
        let links = &body.gait.links;
        let total: f64 = links.iter().map(Link::volume).sum();
        let whole: Vec<f32> = links
            .iter()
            .map(|link| energy * (link.volume() / total) as f32)
            .collect();
        Self {
            flesh: whole.clone(),
            whole,
            scale,
            larger: 1.0,
            rotted: 0.0,
        }
    }

    /// A body that `JointedBody::enlarge` has made this many times as long.
    pub fn enlarged(body: &JointedBody, energy: f32, larger: f32) -> Self {
        Self {
            larger,
            ..Self::new(body, energy, 1.0)
        }
    }

    /// Share of the flesh that something ate, once this much is left.
    pub fn eaten(&self) -> f32 {
        let whole: f32 = self.whole.iter().sum();
        ((whole - self.left() - self.rotted) / whole).clamp(0.0, 1.0)
    }

    pub fn left(&self) -> f32 {
        self.flesh.iter().sum()
    }

    /// Share of each link that is left.
    pub fn shares(&self) -> Vec<f32> {
        let share = |(left, whole): (&f32, &f32)| {
            if *whole > 0.0 {
                (left / whole).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        self.flesh.iter().zip(&self.whole).map(share).collect()
    }

    /// Distance from a mouth to the nearest link with flesh on it, and which.
    pub fn nearest(&self, body: &JointedBody, mouth: Vec2) -> Option<(f32, usize)> {
        body.link_distances(mouth)
            .zip(0..)
            .filter(|(_, i)| self.flesh[*i] > 0.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The food record that goes with this carcass.
    pub fn food(&self, base_size: f32) -> FoodBud {
        FoodBud {
            remaining: self.left(),
            max_energy: self.whole.iter().sum(),
            base_size,
            is_meat: true,
            growth_rate: 0.0,
            plant: None,
            attached_node: None,
            offset_along: 0.0,
        }
    }
}

/// Sink, rot and fall apart.
#[allow(clippy::type_complexity)]
pub(crate) fn carcass_system(
    mut meter: Meter,
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    (mut timings, mut gone): (
        Option<ResMut<SystemTimings>>,
        Option<ResMut<crate::falls::Gone>>,
    ),
    mut carcasses: Query<(
        Entity,
        &mut Position,
        &mut Velocity,
        &mut JointedBody,
        &mut Carcass,
        &mut FoodBud,
    )>,
) {
    if carcasses.is_empty() {
        return;
    }
    let begun = std::time::Instant::now();
    let dt = time.delta_secs();
    let sim = &settings.simulation;
    let (w, h) = (sim.world_width, sim.world_height);
    let half = Vec2::new(w, h) * 0.5;
    // Each body moves only itself, so threads can share the work.
    let rock = &*grid;
    carcasses
        .par_iter_mut()
        .for_each(|(_, mut pos, mut vel, mut body, carcass, bud)| {
            // Rotting flesh gets lighter, until what is left barely sinks.
            let share = carcass.left() / bud.max_energy;
            let sink = GRAVITY * EXCESS / INERTIA * share * dt;
            vel.0 = body.fall(&mut pos.0, sink, |p| rock.is_closed_at(p, w, h));
            pos.0 = pos.0.clamp(-half, half);
        });
    // They seep into shared water, so this part keeps its order.
    for (entity, pos, _, body, mut carcass, mut bud) in &mut carcasses {
        let share = carcass.left() / bud.max_energy;

        let (x, y) = grid.world_to_tile(pos.0, w, h);
        let warmth = grid.tile(x, y).temperature.clamp(0.0, 35.0);
        // Decay works from the outside, and a larger body has less of it.
        let rate = Q10.powf((warmth - 20.0) / 10.0) / (LASTS * carcass.larger);
        let rotten = 1.0 - (-rate * dt).exp();

        let before = bud.remaining;
        let joints = body.joints();
        for i in 0..carcass.flesh.len() {
            let middle = pos.0 + (joints[i] + joints[i + 1]) * 0.5;
            // A link pressed into a wall seeps out beside the body.
            let wet = [middle, pos.0]
                .map(|p| grid.water_by(p, w, h))
                .into_iter()
                .find(|&(x, y)| grid.tile(x, y).kind.is_water());
            let lost = if share < SCRAPS {
                carcass.flesh[i]
            } else {
                carcass.flesh[i] * rotten
            };
            carcass.flesh[i] -= lost;
            carcass.rotted += lost;
            if let Some((x, y)) = wet
                && !grid.leave_edible(&mut meter, (x, y), "carcass seepage", lost)
            {
                let tile = grid.tile_mut(x, y);
                let held = tile.nutrients;
                let more = held + lost * DECOMPOSITION_NUTRIENT_FRACTION / 50.0;
                tile.nutrients = more.min(1.0);
                meter.credit(Nutrient, "carcass seepage", held, more, tile.nutrients);
            }
        }
        bud.remaining = carcass.left();
        meter.change(Meat, "decay", before, bud.remaining);
        if bud.remaining <= 0.0 {
            if carcass.larger > 1.0
                && let Some(gone) = &mut gone
            {
                gone.0.push(carcass.eaten());
            }
            commands.entity(entity).try_despawn();
        }
    }
    if let Some(timings) = &mut timings {
        timings.record("carcasses", begun.elapsed());
    }
}

/// Everything about a carcass that its genome does not say.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct CarcassRecord {
    genome: Vec<u8>,
    at: [f32; 2],
    #[serde(deserialize_with = "list")]
    flesh: Vec<f32>,
    #[serde(deserialize_with = "list")]
    whole: Vec<f32>,
    base_size: f32,
    scale: f32,
    pose: Pose,
    #[serde(default = "one")]
    larger: f32,
    #[serde(default)]
    rotted: f32,
}

fn one() -> f32 {
    1.0
}

pub(crate) type Remains = (
    &'static CreatureGenome,
    &'static Position,
    &'static Carcass,
    &'static FoodBud,
    &'static JointedBody,
);

impl CarcassRecord {
    pub fn new(
        (genome, pos, carcass, bud, body): (
            &CreatureGenome,
            &Position,
            &Carcass,
            &FoodBud,
            &JointedBody,
        ),
    ) -> Self {
        Self {
            genome: genome.0.to_bytes(),
            at: pos.0.to_array(),
            flesh: carcass.flesh.clone(),
            whole: carcass.whole.clone(),
            base_size: bud.base_size,
            scale: carcass.scale,
            pose: body.pose(),
            larger: carcass.larger,
            rotted: carcass.rotted,
        }
    }

    /// The entity to spawn. A damaged record is dropped.
    pub fn bundle(&self) -> Option<impl Bundle + use<>> {
        let genome = Genome::from_bytes(&self.genome)?;
        let mut body = JointedBody::from_save(&genome, &self.pose)?;
        if self.larger != 1.0 {
            body.enlarge(self.larger);
        }
        let count = body.gait.links.len();
        if self.flesh.len() != count || self.whole.len() != count {
            return None;
        }
        let energies = self.flesh.iter().chain(&self.whole);
        if !energies
            .chain(&self.at)
            .chain([&self.larger, &self.rotted])
            .all(|v| v.is_finite())
            || self.larger <= 0.0
        {
            return None;
        }
        let carcass = Carcass {
            flesh: self.flesh.clone(),
            whole: self.whole.clone(),
            scale: self.scale,
            larger: self.larger,
            rotted: self.rotted,
        };
        let at = Vec2::from_array(self.at);
        Some((
            carcass.food(self.base_size),
            carcass,
            CreaturePhenotype(genome.decode()),
            CreatureGenome(genome),
            body,
            Position(at),
            Velocity(Vec2::ZERO),
            Transform::from_translation(at.extend(1.0))
                .with_scale(Vec3::new(self.scale, self.scale, 1.0)),
            DespawnOnExit(AppState::InGame),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{Ledger, audit_chamber};
    use crate::world::TileKind;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn genome() -> Genome {
        Genome::from_rng(&mut StdRng::seed_from_u64(3))
    }

    /// One fresh carcass of 20 energy in still water at this temperature.
    fn chamber(celsius: f32) -> (App, Entity) {
        let mut app = App::new();
        let mut grid = WorldGrid::new(120, 120);
        for y in 0..120 {
            for x in 0..120 {
                let tile = grid.tile_mut(x, y);
                tile.kind = crate::world::TileKind::Water;
                tile.temperature = celsius;
                tile.nutrients = 0.0;
            }
        }
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f64(1.0 / 60.0));
        app.insert_resource(grid)
            .insert_resource(time)
            .insert_resource(Settings::default())
            .add_systems(Update, carcass_system);
        audit_chamber(&mut app);
        let genome = genome();
        let body = JointedBody::new(&genome, 0.0);
        let carcass = Carcass::new(&body, 20.0, 1.0);
        let id = app
            .world_mut()
            .spawn((
                carcass.food(8.0),
                carcass,
                CreaturePhenotype(genome.decode()),
                CreatureGenome(genome),
                body,
                Position(Vec2::new(0.0, 600.0)),
                Velocity(Vec2::ZERO),
            ))
            .id();
        (app, id)
    }

    #[test]
    fn flesh_rots_into_the_water_faster_when_warm() {
        let left = |celsius| {
            let (mut app, id) = chamber(celsius);
            for _ in 0..600 {
                app.update();
            }
            let bud = app.world().get::<FoodBud>(id).unwrap().remaining;
            let carcass = app.world().get::<Carcass>(id).unwrap();
            assert_eq!(bud, carcass.left());
            let tiles = app.world().resource::<WorldGrid>().export_tiles().2;
            let seeped: f32 = tiles.iter().map(|t| t.nutrients).sum();
            let due = (20.0 - bud) * DECOMPOSITION_NUTRIENT_FRACTION / 50.0;
            assert!((seeped - due).abs() < 0.02 * due, "{seeped} {due}");
            bud
        };
        // Ten seconds of a mean life of sixty.
        assert!((left(20.0) - 20.0 * (-10.0f32 / 60.0).exp()).abs() < 0.01);
        let [cold, warm] = [left(10.0), left(20.0)].map(|l| (20.0 / l).ln());
        assert!((warm / cold - Q10).abs() < 0.02, "{}", warm / cold);
    }

    #[test]
    fn a_body_sinks_and_falls_apart_in_the_end() {
        let (mut app, id) = chamber(20.0);
        let start = app.world().get::<Position>(id).unwrap().0;
        let length = app.world().get::<JointedBody>(id).unwrap().span() * 2.0;
        for _ in 0..300 {
            app.update();
        }
        let fell = start.y - app.world().get::<Position>(id).unwrap().0.y;
        // About one body length per second, as for a small dead fish.
        assert!((1.0..12.0).contains(&(fell / length)), "{}", fell / length);
        for _ in 0..12_000 {
            app.update();
        }
        assert!(app.world().get_entity(id).is_err(), "nothing may be left");
        app.world().resource::<Ledger>().assert_balanced();
    }

    #[test]
    fn a_body_falls_on_when_the_floor_breaks() {
        let (mut app, id) = chamber(20.0);
        let height = |app: &App| app.world().get::<Position>(id).unwrap().0.y;
        let set = |app: &mut App, kind| {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (w, y) = (grid.width, grid.height / 2);
            for x in 0..w {
                crate::ui::legacy::paint_tile(&mut grid, x, y, kind);
            }
        };
        set(&mut app, TileKind::Stone);
        app.world_mut().get_mut::<Position>(id).unwrap().0.y = 60.0;
        (0..900).for_each(|_| app.update());
        let resting = height(&app);
        (0..60).for_each(|_| app.update());
        assert!((height(&app) - resting).abs() < 1.0, "not at rest yet");
        // The drawn ground ripples by less than a quarter of a tile.
        assert!(resting > -5.0, "fell through the floor: {resting}");
        set(&mut app, TileKind::Water);
        (0..300).for_each(|_| app.update());
        assert!(resting - height(&app) > 30.0, "hangs in the water");
        app.world().resource::<Ledger>().assert_balanced();
    }

    #[test]
    fn a_mouth_finds_the_nearest_link_that_still_has_flesh() {
        let body = JointedBody::new(&genome(), 0.0);
        let mut carcass = Carcass::new(&body, 20.0, 1.0);
        assert!((carcass.left() - 20.0).abs() < 1e-4);
        let tail = body.joints()[0] - Vec2::X;
        assert_eq!(carcass.nearest(&body, tail).unwrap().1, 0);
        assert_eq!(carcass.nearest(&body, body.mouth()).unwrap().1, 2);
        carcass.flesh[0] = 0.0;
        assert_eq!(carcass.nearest(&body, tail).unwrap().1, 1);
        carcass.flesh = vec![0.0; 3];
        assert_eq!(carcass.nearest(&body, tail), None);
    }

    #[test]
    fn a_body_standing_on_its_nose_topples() {
        let mut body = JointedBody::new(&genome(), -1.4);
        let mut pos = Vec2::new(0.0, body.span() + 1.0);
        for _ in 0..1200 {
            body.fall(&mut pos, 0.8, |p| p.y < 0.0);
        }
        let ends = body.joints();
        let slope = (ends[3] - ends[0]).normalize().y;
        assert!(slope.abs() < 0.2, "{slope}");
        assert!(ends.iter().all(|p| pos.y + p.y >= 0.0));
    }

    /// Why is flesh left uneaten? Each second, how much of all flesh lies
    /// within reach and sight of animals that can digest it.
    #[test]
    #[ignore = "measurement"]
    fn scavenger_trial() {
        let number = |name: &str, other: u64| {
            std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap())
        };
        let (seed, minutes) = (number("SEED", 42), number("MINUTES", 8));
        let mut app = crate::testing::generated_ocean(seed);
        let mut sums = [0.0f64; 10];
        for second in 0..minutes * 60 {
            for _ in 0..60 {
                app.update();
            }
            if second < 60 {
                continue;
            }
            let world = app.world_mut();
            let mut eaters = Vec::new();
            let mut all = 0.0;
            for (pos, body, ph, plan, lock, act, energy) in world
                .query_filtered::<(
                    &Position,
                    &JointedBody,
                    &CreaturePhenotype,
                    &CreatureBodyPlan,
                    &DietaryLock,
                    &crate::creature_ai::NeuralActions,
                    &Energy,
                ), With<Creature>>()
                .iter(world)
            {
                all += 1.0;
                let size = 8.0 * ph.0.size;
                let bite = (plan.0.jaw_size * size).min(size).max(5.0);
                let picky = lock.specialization > 0.85
                    && energy.current >= energy.max * 0.3
                    && lock.dominant_type != Some(crate::genome::FoodType::Meat);
                if ph.0.food_mask & crate::genome::FOOD_MEAT != 0 {
                    eaters.push((
                        pos.0,
                        pos.0 + body.mouth(),
                        bite,
                        ph.0.vision_range,
                        picky,
                        act.eat,
                    ));
                }
            }
            sums[0] += all;
            sums[1] += eaters.len() as f64;
            for (pos, vel, body, flesh) in world
                .query::<(&Position, &Velocity, &JointedBody, &Carcass)>()
                .iter(world)
            {
                let left = f64::from(flesh.left());
                sums[2] += 1.0;
                sums[3] += left;
                sums[4] += left * f64::from(u8::from(vel.0.length() < 0.5));
                let reach = |e: &&(Vec2, Vec2, f32, f32, bool, f32)| {
                    flesh
                        .nearest(body, e.1 - pos.0)
                        .is_some_and(|(d, _)| d < e.2)
                };
                let near: Vec<_> = eaters.iter().filter(reach).collect();
                sums[5] +=
                    left * f64::from(u8::from(eaters.iter().any(|e| e.0.distance(pos.0) < e.3)));
                sums[6] += left * f64::from(u8::from(!near.is_empty()));
                sums[7] += left * f64::from(u8::from(near.iter().any(|e| !e.4)));
                sums[8] += left * f64::from(u8::from(near.iter().any(|e| !e.4 && e.5 > 0.1)));
            }
        }
        let n = (minutes * 60 - 60) as f64;
        println!(
            "seed {seed}: animals {:.0}, meat eaters {:.0}, carcasses {:.0}",
            sums[0] / n,
            sums[1] / n,
            sums[2] / n
        );
        for (name, i) in [
            ("at rest", 4),
            ("in sight of an eater", 5),
            ("at an eater's mouth", 6),
            ("and it is not too picky", 7),
            ("and it bites", 8),
        ] {
            println!("  {name}: {:.1}% of flesh", 100.0 * sums[i] / sums[3]);
        }
    }
}
