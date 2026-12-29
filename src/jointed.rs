//! Articulated animals in the main ocean, built like the Swimmer Lab body.
//!
//! A world picks one movement rule when it is created. Under `JointedWorld`
//! every animal is a chain of links that it inherits, as many as its genes list.
//! Its brain sets the tension of the left and right muscles, an inherited rhythm
//! alternates them, and water resistance on each link decides where the body
//! goes. `chain` holds the water and muscle. Nothing here assigns a velocity
//! from a brain output. Muscle work and tension are billed to stored energy.
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use bevy_egui::egui::{self, Color32};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

use crate::carcass::Carcass;
use crate::chain::{Chain, Effort, MOST, Motion};
use crate::components::{
    BodyPlanSpawned, Creature, CreatureGenome, CreaturePhenotype, Energy, Position, Velocity,
    pigment,
};
use crate::config::Settings;
use crate::creature_ai::{NeuralOutputs, motor};
use crate::genome::{Genome, Limb, Link, Phenotype};
use crate::lineage::Lineage;
use crate::state::SystemTimings;
use crate::stroke::Water;
use crate::world::WorldGrid;

/// Movement rule of the current world. Saved, and off in older saves.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct JointedWorld(pub bool);

const SUBSTEPS: usize = 2;
const DT: f64 = crate::lab::SWIMMER_DT;
/// World length of one reference link, as a share of the adult body width.
const LINK: f32 = 0.6;
/// Body width in world units of the 4 cm animal that `stroke` calls size 1.
const REFERENCE: f32 = 8.0;
/// Energy per unit of muscle work at size 1. The unit is 2.98e-8 J. Muscle
/// turns a fifth of its fuel into work. A resting fish of this mass, 0.50 g,
/// uses 2.9e-4 W, which stands for the desktop upkeep of 0.275 per second.
/// The full derivation is in `docs/research/locomotion.md`.
const WORK_COST: f64 = 2.98e-8 / 0.2 * (0.275 / 2.9e-4);
/// Energy per unit of torque held for a second, in the lab's ratio to work.
const TENSION_COST: f64 = WORK_COST * 0.0002 / 0.00017;
/// How the work price grows with body size. Joules grow as length to the
/// fifth power. Real upkeep grows as length to the 2.25 and desktop upkeep as
/// size to the 0.75, so this keeps swimming in proportion to upkeep.
const WORK_SCALE: f64 = 5.0 - 2.25 + 0.75;
/// What to add to both where upkeep goes by weight, as it does in reality.
const BY_WEIGHT: f64 = 2.25 - 0.75;
/// Sliding friction between skin and rock.
const FRICTION: f64 = 0.5;
/// Head rotation, in radians per second, reported to the brain as a full turn.
const FULL_TURN: f64 = 3.0;
/// Volume, in links of length 1 and width 1, that a body of any shape is scaled
/// to. The size gene alone decides what an animal weighs. The links decide how
/// that flesh is laid out, so a copied link makes a body longer and thinner and
/// never heavier for free. This is the mean of random founders.
const VOLUME: f64 = 2.6;
/// Speed of animals that swim with cilia, in metres a second, is `BEAT` times
/// L / (L + `BEAT_LENGTH`) for a body L metres long. A fit by hand, within a
/// factor of two of six free swimmers from 0.2 to 13 mm. Sources are in
/// `docs/research/first-bodies.md`.
const BEAT: f64 = 3.6e-3;
const BEAT_LENGTH: f64 = 1.6e-3;
/// Energy a second for cilia at full beat on a round body of size 1. A guess
/// for animals this large: swimming takes 62% of what a rotifer of 0.2 mm burns,
/// so 1.63 times the rest of its upkeep. Cilia grow with length to the 2 and
/// upkeep to the 2.25, which leaves 0.43 at 4 cm.
const BEAT_COST: f64 = 0.43 * 0.275;
/// How that price grows with body size, on the scale of `WORK_SCALE`.
const BEAT_SCALE: f64 = 2.0 - 2.25 + 0.75;
/// Length times width of that body, in links.
const BALL: f64 = 0.6 * 2.0;

/// Inherited skeleton and muscle rhythm, tail first.
#[derive(Debug, Clone, PartialEq)]
pub struct Gait {
    pub links: Vec<Link>,
    pub frequency: f64,
    /// Share of the fastest beat that the cilia reach. `None` without a gene.
    pub cilia: Option<f64>,
}

impl Gait {
    /// Correction to how prices grow with size, see `Phenotype::by_weight`.
    fn scale(&self) -> f64 {
        if self.cilia.is_some() { BY_WEIGHT } else { 0.0 }
    }

    fn decode(genome: &Genome) -> Self {
        Self {
            links: genome.body_links(),
            frequency: genome.stroke_rate(),
            cilia: genome.cilia.map(|gene| f64::from(gene) / 255.0),
        }
    }

    /// Effort at each hinge and limb. The rhythm pulls the left muscle on one
    /// half of the stroke and the right muscle on the other, and runs along the
    /// body with the delay that each link adds. Limbs keep to the rhythm of their
    /// link with a delay of their own, as hard as the brain tenses their side.
    fn effort(&self, phase: f64, left: f64, right: f64, firm: f64) -> Effort {
        let mut effort = Effort::NONE;
        let mut angle = phase;
        for (i, link) in self.links.iter().enumerate() {
            if i > 0 {
                angle += link.lag;
            }
            let wave = angle.sin();
            effort.hinge[i] = link.strength * firm * wave * if wave > 0.0 { left } else { right };
            if let Some(limb) = &link.limb {
                for (side, tension) in [left, right].into_iter().enumerate() {
                    effort.limb[i][side] =
                        limb.strength * firm * tension * (angle + limb.lag[side]).sin();
                }
            }
        }
        effort
    }
}

/// Points along a body, from tail tip to mouth, relative to the center of mass.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Points {
    all: [Vec2; MOST + 1],
    count: usize,
}

impl std::ops::Deref for Points {
    type Target = [Vec2];
    fn deref(&self) -> &[Vec2] {
        &self.all[..self.count]
    }
}

/// A resting output keeps half tension, so a newborn swims with its inherited
/// rhythm. The brain can relax either side completely or double it.
pub(crate) fn tension(output: f32) -> f64 {
    f64::from((output.clamp(-1.0, 1.0) + 1.0) * 0.5)
}

/// Physical state of one animal. `body.now.at` holds only the
/// displacement of the current tick; `Position` is the center of mass.
#[derive(Component, Debug, Clone)]
pub struct JointedBody {
    pub gait: Gait,
    pub body: Chain,
    pub phase: f64,
    /// World units per reference link.
    pub unit: f32,
    /// Flesh is equally firm and strong in every shape. Seen in links that are
    /// shorter than usual, it is so much firmer.
    firm: f64,
    water: Water,
    /// Energy per unit of work for this body size.
    price: f64,
    /// Muscle power of the last seconds, which the breath has to carry.
    pub effort: f32,
    /// Whether this ocean lets muscle squeeze the hindmost link. Set by the
    /// swim system, from the rule.
    pub(crate) squeezes: bool,
    /// Share of the water inside that link that is pushed out.
    pub squeezed: f64,
}

/// Saved state. The skeleton is decoded again from the genome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    #[serde(deserialize_with = "list")]
    angles: Vec<f64>,
    #[serde(deserialize_with = "list")]
    omega: Vec<f64>,
    velocity: [f64; 2],
    phase: f64,
    work: f64,
    /// Left and right limb of each link. Empty for animals without limbs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    limbs: Vec<(f64, f64)>,
    /// How fast they turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    swing: Vec<(f64, f64)>,
    /// Muscle power of the last seconds.
    #[serde(default)]
    effort: f32,
    #[serde(default)]
    squeezed: f64,
}

/// Read a list of numbers. Saves from when every body had three links hold a
/// tuple instead.
pub(crate) fn list<'de, D, T>(from: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Any<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Any<T> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list of numbers")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<T>, A::Error> {
            let mut all = Vec::new();
            while let Some(value) = seq.next_element()? {
                all.push(value);
            }
            Ok(all)
        }
    }
    from.deserialize_any(Any(std::marker::PhantomData))
}

impl JointedBody {
    pub fn new(genome: &Genome, heading: f64) -> Self {
        let gait = Gait::decode(genome);
        let width = (8.0 * genome.decode().size).clamp(4.0, 24.0);
        let size = f64::from(width / REFERENCE);
        let volume: f64 = gait.links.iter().map(Link::volume).sum();
        // Length of a link compared with one in a body of average shape.
        let shrink = (VOLUME / volume).cbrt();
        let firm = shrink.powi(-2);
        let links: Vec<Link> = gait
            .links
            .iter()
            .map(|link| Link {
                stiffness: link.stiffness * firm,
                limb: link.limb.map(|limb| Limb {
                    stiffness: limb.stiffness * firm,
                    ..limb
                }),
                ..*link
            })
            .collect();
        let mut body = Chain::new(&links);
        body.now.angles = [heading; MOST];
        Self {
            water: Water::around(size * shrink),
            price: size.powf(WORK_SCALE + gait.scale()) * shrink.powi(5),
            body,
            gait,
            firm,
            phase: 0.0,
            effort: 0.0,
            squeezes: false,
            squeezed: 0.0,
            unit: width * LINK * shrink as f32,
        }
    }

    /// The same shape, this many times as long. Water holds a larger body back
    /// less for its weight.
    pub fn enlarge(&mut self, times: f32) {
        self.unit *= times;
        self.water = Water::around(f64::from(self.unit / (LINK * REFERENCE)));
    }

    /// Bend into a mid-stroke pose for still previews.
    pub fn swim_in_place(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.stroke(1.0, 1.0);
        }
    }

    /// Swim with another animal's skeleton and rhythm. Used by experiments
    /// that separate what an animal inherits from what it does.
    #[cfg(test)]
    pub(crate) fn with_gait_of(&self, genome: &Genome) -> Self {
        let mut body = Self::new(genome, self.head());
        // Same animal, so the same weight, whatever its links.
        let weight = |b: &Self| f64::from(b.unit) * b.body.mass().cbrt();
        let size = weight(self) / weight(&body);
        body.unit *= size as f32;
        body.price *= size.powf(WORK_SCALE + body.gait.scale());
        body.water = Water::around(f64::from(body.unit / (REFERENCE * LINK)));
        body
    }

    /// Direction of the head, in radians.
    pub fn head(&self) -> f64 {
        self.body.now.angles[self.body.count() - 1]
    }

    pub fn pose(&self) -> Pose {
        let (now, count) = (&self.body.now, self.body.count());
        let limbs = self.gait.links.iter().any(|l| l.limb.is_some());
        let pairs = |all: &[[f64; 2]]| {
            let count = if limbs { count } else { 0 };
            all[..count].iter().map(|&[l, r]| (l, r)).collect()
        };
        Pose {
            angles: now.angles[..count].to_vec(),
            omega: now.omega[..count].to_vec(),
            velocity: now.speed,
            phase: self.phase,
            work: self.body.work,
            limbs: pairs(&now.limbs),
            swing: pairs(&now.swing),
            effort: self.effort,
            squeezed: self.squeezed,
        }
    }

    /// A damaged pose returns `None`, and the animal gets a new one next tick.
    pub fn from_save(genome: &Genome, pose: &Pose) -> Option<Self> {
        let finite = pose
            .angles
            .iter()
            .chain(&pose.omega)
            .chain(&pose.velocity)
            .chain([&pose.phase, &pose.work, &pose.squeezed])
            .chain(
                pose.limbs
                    .iter()
                    .chain(&pose.swing)
                    .flat_map(|(l, r)| [l, r]),
            )
            .all(|v| v.is_finite())
            && pose.effort.is_finite();
        let mut jointed = Self::new(genome, 0.0);
        let count = jointed.body.count();
        let fits = [pose.angles.len(), pose.omega.len()] == [count; 2]
            && [0, count].contains(&pose.limbs.len())
            && pose.swing.len() == pose.limbs.len();
        if !finite || !fits {
            return None;
        }
        jointed.body.now.angles[..count].copy_from_slice(&pose.angles);
        jointed.body.now.omega[..count].copy_from_slice(&pose.omega);
        jointed.body.now.speed = pose.velocity;
        jointed.effort = pose.effort;
        jointed.squeezed = pose.squeezed;
        let now = &mut jointed.body.now;
        for (own, saved) in [(&mut now.limbs, &pose.limbs), (&mut now.swing, &pose.swing)] {
            for (pair, &(l, r)) in own.iter_mut().zip(saved) {
                *pair = [l, r];
            }
        }
        jointed.body.work = pose.work;
        jointed.phase = pose.phase;
        Some(jointed)
    }

    /// Tail tip, hinges and mouth, relative to the center of mass.
    pub(crate) fn joints(&self) -> Points {
        self.points(&self.body.now)
    }

    fn points(&self, pose: &Motion) -> Points {
        let (all, count) = self.body.joints_in(pose);
        let all = all.map(|[x, y]| Vec2::new(x as f32, y as f32) * self.unit);
        Points { all, count }
    }

    pub fn mouth(&self) -> Vec2 {
        *self.joints().last().unwrap()
    }

    /// Longest reach between two points of the body, in world units.
    pub fn length(&self) -> f32 {
        self.body.length() as f32 * self.unit
    }

    /// Length, width of the head, greatest width and volume of the trunk of an
    /// adult, in world units.
    pub(crate) fn build(&self) -> [f32; 4] {
        // The lab draws and drags a link of width 1 as 0.3 links thick.
        const THICK: f64 = 0.3;
        let links = &self.gait.links;
        let widest = links.iter().map(|l| l.width).fold(0.0, f64::max);
        let volume: f64 = links.iter().map(Link::volume).sum();
        let unit = f64::from(self.unit);
        [
            self.body.length() * unit,
            links.last().unwrap().width * THICK * unit,
            widest * THICK * unit,
            volume * std::f64::consts::FRAC_PI_4 * THICK * THICK * unit.powi(3),
        ]
        .map(|v| v as f32)
    }

    /// Squared distance from the nearest link, if within reach of the skin.
    pub fn pick_distance(&self, delta: Vec2, pad: f32) -> Option<f32> {
        let joints = self.joints();
        let nearest = joints
            .windows(2)
            .map(|link| {
                let along = link[1] - link[0];
                let t = (delta - link[0]).dot(along) / along.length_squared();
                delta.distance_squared(link[0] + along * t.clamp(0.0, 1.0))
            })
            .fold(f32::INFINITY, f32::min);
        let reach = self.unit * 0.4 + pad;
        (nearest <= reach * reach).then_some(nearest)
    }

    /// Distance of a point, relative to the center of mass, from the skin of
    /// each link. Zero inside.
    pub fn link_distances(&self, point: Vec2) -> impl Iterator<Item = f32> {
        let joints = self.joints();
        self.gait.links.iter().enumerate().map(move |(i, link)| {
            let along = joints[i + 1] - joints[i];
            let t = (point - joints[i]).dot(along) / along.length_squared();
            let axis = point.distance(joints[i] + along * t.clamp(0.0, 1.0));
            // The lab draws and drags a link of width 1 as 0.3 links thick.
            (axis - link.width as f32 * 0.15 * self.unit).max(0.0)
        })
    }

    /// Farthest point of the skeleton from the center of mass.
    pub fn span(&self) -> f32 {
        self.joints().iter().map(|p| p.length()).fold(0.0, f32::max)
    }

    /// Move for one tick without muscles, pulled down by `sink` in world units
    /// per second. Returns the speed.
    pub(crate) fn fall(
        &mut self,
        pos: &mut Vec2,
        sink: f32,
        blocked: impl Fn(Vec2) -> bool,
    ) -> Vec2 {
        swim(pos, self, [-1.0; 2], 1.0, -sink, blocked);
        let (count, length) = (self.body.count(), self.body.length());
        let now = &mut self.body.now;
        if now.speed[1] == 0.0 {
            // Held up from below, a leaning rod topples: 3g/2L times the cosine
            // of its angle. Walls stop links as usual.
            let pull = f64::from(sink / self.unit) * 1.5 / length;
            for i in 0..count {
                let (sin, cos) = now.angles[i].sin_cos();
                now.omega[i] -= pull * cos * sin.signum();
            }
        }
        self.velocity()
    }

    fn velocity(&self) -> Vec2 {
        let [x, y] = self.body.now.speed;
        Vec2::new(x as f32, y as f32) * self.unit
    }

    pub fn facing(&self) -> Vec2 {
        Vec2::from_angle(self.head() as f32)
    }

    /// Head rotation as a share of a full-speed turn, positive to the left.
    pub fn turning(&self) -> f32 {
        (self.body.now.omega[self.body.count() - 1] / FULL_TURN).clamp(-1.0, 1.0) as f32
    }

    /// Energy a second for the cilia, which cover the skin.
    pub(crate) fn beating(&self) -> f64 {
        let skin: f64 = self.gait.links.iter().map(|l| l.length * l.width).sum();
        let link = f64::from(self.unit / (LINK * REFERENCE));
        // `firm` undoes the shape, which leaves the size that upkeep goes by.
        let size = link * self.firm.sqrt();
        let share = self.gait.cilia.unwrap_or(0.0);
        BEAT_COST * share * skin / BALL
            * (link / size).powi(2)
            * size.powf(BEAT_SCALE + self.gait.scale())
    }

    /// Energy its muscles have used so far.
    #[cfg(test)]
    pub(crate) fn muscled(&self) -> f64 {
        WORK_COST * self.body.work * self.price
    }

    /// Share of its swimming energy that comes from muscle, over `age` seconds.
    #[cfg(test)]
    pub(crate) fn muscle_share(&self, age: f64) -> f64 {
        let cilia = self.beating() * age;
        self.muscled() / (self.muscled() + cilia).max(1e-12)
    }

    /// How strongly this animal draws water to its mouth, from 0 to 1. Where
    /// there is a gene for cilia they do it, with the same beat that swims, as
    /// in the larvae of snails and worms.
    pub fn feeding(&self) -> f32 {
        self.gait.cilia.map_or(1.0, |share| share as f32)
    }

    /// Squeeze the hindmost link for one step of `DT`, on the half of the
    /// rhythm that pulls. The side that pulls harder turns the jet. `beat` is
    /// the speed that cilia give, in links a second. Returns
    /// push and torque, and the unpriced energy.
    fn squeeze(&mut self, left: f64, right: f64, beat: f64) -> ([f64; 2], f64) {
        let link = Link {
            stiffness: self.gait.links[0].stiffness * self.firm,
            ..self.gait.links[0]
        };
        let pull = 0.5 * (left + right);
        let effort = link.strength * self.firm * pull * self.phase.sin().max(0.0);
        let metres = f64::from(self.unit) / 20.0 * f64::from(crate::currents::TILE_METRES);
        let nu = crate::stroke::VISCOSITY / (metres * metres);
        let done = crate::squeeze::squeeze(&mut self.squeezed, &link, effort, nu, DT);
        self.body.work += done.work;
        let (sin, cos) = self.body.now.angles[0].sin_cos();
        let [x, y] = self.body.now.speed;
        let widest = self.gait.links.iter().map(|l| l.width).fold(0.0, f64::max);
        // Measured speeds of cilia hold this drag already, so only what goes
        // faster than they beat pays it.
        let blunt = |v| crate::squeeze::blunt_drag(self.body.length(), widest, v);
        let speed = x * cos + y * sin;
        let drag = if speed.abs() > beat.abs() {
            blunt(speed) - blunt(beat.copysign(speed))
        } else {
            0.0
        };
        let aside = if pull > 0.0 {
            0.5 * (right - left) / pull
        } else {
            0.0
        };
        // Half of the half width: where the push of one side lies.
        let arm = 0.25 * crate::stroke::DIAMETER * link.width;
        (
            [done.push + drag, aside * arm * done.push],
            WORK_COST * done.work + TENSION_COST * done.held,
        )
    }

    /// Speed at which cilia on both sides beat, in links a second.
    fn beat(&self, left: f64, right: f64) -> Option<[f64; 2]> {
        let share = self.gait.cilia?;
        let link = f64::from(self.unit) / 20.0 * f64::from(crate::currents::TILE_METRES);
        let long = self.body.length() * link;
        let fastest = BEAT * long / (long + BEAT_LENGTH);
        Some([left, right].map(|side| fastest * share * side / link))
    }

    /// Run muscles and cilia for one tick. Returns the energy spent.
    fn stroke(&mut self, left: f64, right: f64) -> f64 {
        let (mut cost, mut cilia) = (0.0, 0.0);
        let beat = self.beat(left, right);
        if beat.is_some() {
            cilia = self.beating() * DT * SUBSTEPS as f64;
        }
        let turn = TAU * self.gait.frequency * DT;
        for _ in 0..SUBSTEPS {
            let jet = if self.squeezes && self.gait.cilia.is_some() {
                let (jet, spent) =
                    self.squeeze(left, right, beat.map_or(0.0, |[l, r]| 0.5 * (l + r)));
                cost += spent;
                jet
            } else {
                [0.0; 2]
            };
            let effort = [0.0, 0.5].map(|part| {
                let muscles = self
                    .gait
                    .effort(self.phase + part * turn, left, right, self.firm);
                Effort {
                    cilia: beat,
                    jet,
                    ..muscles
                }
            });
            let [work, held] = self.body.step(&self.water, [&effort[0], &effort[1]], DT);
            self.phase = (self.phase + turn) % TAU;
            cost += WORK_COST * work + TENSION_COST * held;
        }
        cost * self.price + cilia
    }
}

/// How a genome swims alone in open, still water with no brain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwimTrial {
    /// Links per second toward the head. Negative means tail first.
    pub speed: f64,
    /// Energy per second at the body's own size.
    pub cost: f64,
    /// Head rotation in radians per second when only the left side pulls.
    pub turn: f64,
}

impl SwimTrial {
    /// Five seconds to settle, then twenty measured, for each test.
    pub fn run(genome: &Genome) -> Self {
        let measure = |left: f64, right: f64| {
            let mut body = JointedBody::new(genome, 0.0);
            #[cfg(test)]
            {
                body.squeezes = std::env::var("SQUEEZE").as_deref() == Ok("1");
            }
            for _ in 0..300 {
                body.stroke(left, right);
            }
            let ([x, y], angle) = (body.body.now.at, body.head());
            let (mut cost, mut facing) = (0.0, [0.0; 2]);
            for _ in 0..1200 {
                cost += body.stroke(left, right);
                let (sin, cos) = body.head().sin_cos();
                facing = [facing[0] + cos, facing[1] + sin];
            }
            let length = facing[0].hypot(facing[1]).max(1e-9);
            let ahead = ((body.body.now.at[0] - x) * facing[0]
                + (body.body.now.at[1] - y) * facing[1])
                / length;
            [ahead / 20.0, cost / 20.0, (body.head() - angle) / 20.0]
        };
        let [speed, cost, _] = measure(1.0, 1.0);
        let [_, _, turn] = measure(1.0, 0.0);
        Self { speed, cost, turn }
    }
}

/// One bit per body point inside rock or air.
fn contacts(points: &[Vec2], center: Vec2, blocked: impl Fn(Vec2) -> bool) -> u32 {
    points.iter().enumerate().fold(0, |mask, (i, p)| {
        mask | u32::from(blocked(center + *p)) << i
    })
}

/// Give animals born since the last tick a body. The heading comes from the
/// animal's own ID, so it needs no draw from the simulation's random stream.
#[allow(clippy::type_complexity)]
pub(crate) fn attach_bodies(
    mut commands: Commands,
    rule: Option<Res<JointedWorld>>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    animals: Query<
        (Entity, &Position, &CreatureGenome, &Lineage),
        (With<Creature>, Without<JointedBody>),
    >,
) {
    if !rule.is_some_and(|r| r.0) {
        return;
    }
    let (w, h) = (
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    for (entity, pos, genome, line) in &animals {
        let start = crate::sim::pulse_rank(line.id) as f64 / u64::MAX as f64 * TAU;
        let mut jointed = JointedBody::new(&genome.0, start);
        // Beside a wall, turn until the tail is in open water.
        for turn in 0..8 {
            jointed.body.now.angles = [start + TAU * f64::from(turn) / 8.0; MOST];
            if contacts(&jointed.joints(), pos.0, |p| grid.is_blocked_at(p, w, h)) == 0 {
                break;
            }
        }
        commands.entity(entity).insert(jointed);
    }
}

/// Muscles, water and walls for one tick.
#[allow(clippy::type_complexity)]
pub(crate) fn swim_system(
    time: Res<Time>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    budget: crate::budget::Budget,
    living: Option<Res<crate::microbes::LivingMicrobes>>,
    mut animals: Query<
        (
            &mut Position,
            &mut Velocity,
            &mut Energy,
            &CreaturePhenotype,
            &NeuralOutputs,
            &mut JointedBody,
        ),
        With<Creature>,
    >,
    mut timings: ResMut<SystemTimings>,
) {
    if animals.is_empty() {
        return;
    }
    let start = std::time::Instant::now();
    let dt = time.delta_secs();
    let (w, h) = (
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let grid = &*grid;
    let warmth = budget.warmth();
    let squeezes = living.is_some_and(|l| l.squeeze);
    // Each animal writes only its own state.
    animals
        .par_iter_mut()
        .for_each(|(mut pos, mut vel, mut energy, ph, outputs, mut jointed)| {
            jointed.squeezes = squeezes;
            let lift = ph.0.buoyancy * crate::sim::BUOYANCY_FORCE * dt;
            let vigor = if warmth {
                let (x, y) = grid.world_to_tile(pos.0, w, h);
                crate::budget::vigor(grid.tile(x, y).temperature, ph.0.thermal_pref)
            } else {
                1.0
            };
            let cost = swim(
                &mut pos.0,
                &mut jointed,
                [motor::LEFT, motor::RIGHT].map(|side| outputs.values[side]),
                f64::from(vigor),
                lift,
                |p| grid.is_blocked_at(p, w, h),
            );
            energy.current -= cost as f32;
            jointed.effort = crate::budget::recent(jointed.effort, cost as f32, dt);
            pos.0 = pos.0.clamp(Vec2::new(-w, -h) * 0.5, Vec2::new(w, h) * 0.5);
            vel.0 = jointed.velocity();
        });
    timings.record("movement", start.elapsed());
}

/// Advance one body. A wall can only stop motion, never add any.
fn swim(
    pos: &mut Vec2,
    jointed: &mut JointedBody,
    muscles: [f32; 2],
    vigor: f64,
    lift: f32,
    blocked: impl Fn(Vec2) -> bool,
) -> f64 {
    let unit = jointed.unit;
    let old = jointed.body.now;
    jointed.body.now.at = [0.0; 2];
    jointed.body.now.speed[1] += f64::from(lift / unit);
    let [left, right] = muscles.map(|m| tension(m) * vigor);
    let cost = jointed.stroke(left, right);
    let step = Vec2::from(jointed.body.now.at.map(|v| v as f32)) * unit;
    let bent = jointed.joints();
    if contacts(&bent, *pos + step, &blocked) == 0 {
        *pos += step;
        return cost;
    }

    // Points already in rock at birth may stay there, but no other may enter.
    let straight = jointed.points(&old);
    let buried = contacts(&straight, *pos, &blocked);
    let slides = [step, step.with_y(0.0), step.with_x(0.0), Vec2::ZERO];
    let clear = |points: &[Vec2]| {
        slides
            .into_iter()
            .find(|s| contacts(points, *pos + *s, &blocked) & !buried == 0)
    };
    let slide = clear(&bent).unwrap_or_else(|| {
        // The bend itself hits the wall. Keep the previous pose.
        jointed.body.now.angles = old.angles;
        jointed.body.now.omega = [0.0; MOST];
        jointed.body.now.limbs = old.limbs;
        jointed.body.now.swing = [[0.0; 2]; MOST];
        // So the stroke did not happen, and pushed nothing. Cilia still do.
        let most = jointed
            .beat(left, right)
            .map_or(0.0, |[l, r]| 0.5 * (l + r))
            .max(old.speed[0].hypot(old.speed[1]));
        let speed = &mut jointed.body.now.speed;
        let kept = (most / speed[0].hypot(speed[1]).max(1e-12)).min(1.0);
        *speed = speed.map(|v| v * kept);
        clear(&straight).unwrap_or(Vec2::ZERO)
    });
    // Friction limits sliding by how hard the body met the wall. Without it,
    // angled links turn a steady push against the floor into free travel.
    let [vx, vy] = &mut jointed.body.now.speed;
    let (stopped_x, stopped_y) = (slide.x != step.x, slide.y != step.y);
    let grip = match (stopped_x, stopped_y) {
        (true, false) => hold(*vx, vy),
        (false, true) => hold(*vy, vx),
        _ => 1.0,
    };
    if stopped_x {
        *vx = 0.0;
    }
    if stopped_y {
        *vy = 0.0;
    }
    let held = slide * grip;
    let shape = jointed.joints();
    *pos += if contacts(&shape, *pos + held, &blocked) & !buried == 0 {
        held
    } else {
        slide
    };
    cost
}

/// Coulomb friction. Slows `along` and returns the share that remains.
fn hold(into: f64, along: &mut f64) -> f32 {
    if *along == 0.0 {
        return 0.0;
    }
    let kept = (1.0 - FRICTION * into.abs() / along.abs()).max(0.0);
    *along *= kept;
    kept as f32
}

/// Marks the mesh drawn around an articulated animal.
#[derive(Component)]
pub struct JointedSkin {
    owner: Entity,
    /// Stroke phase of the pose last drawn.
    drawn: f64,
}

/// A carcass thins to a frail thread where its flesh is gone, and fades.
fn skin(jointed: &JointedBody, ph: &Phenotype, carcass: Option<&Carcass>) -> Mesh {
    let left = carcass.map_or_else(|| vec![1.0; jointed.gait.links.len()], Carcass::shares);
    let fresh = left.iter().sum::<f32>() / left.len() as f32;
    let mut links = jointed.gait.links.clone();
    for (link, left) in links.iter_mut().zip(&left) {
        link.fin *= f64::from(*left);
        link.width *= f64::from(left.sqrt().max(0.2));
        if let Some(limb) = &mut link.limb {
            limb.length *= f64::from(*left);
        }
    }
    crate::pelt::mesh(
        &jointed.joints(),
        jointed.unit,
        &crate::pelt::Look {
            pigments: ph.color.map(|c| c * (0.3 + 0.7 * fresh)),
            links: &links,
            limbs: &jointed.body.now.limbs,
            pattern: ph.mark_strength * fresh,
            eyes: if left.last().is_some_and(|l| *l > 0.5) {
                ph.eye_count.min(2)
            } else {
                0
            },
        },
    )
}

/// Paint the current pose into an interface panel, head to the right.
pub fn draw_portrait(
    painter: &egui::Painter,
    rect: egui::Rect,
    body: &JointedBody,
    ph: &Phenotype,
) {
    let joints = body.joints();
    let level = Vec2::from_angle(-(joints[joints.len() - 1] - joints[0]).to_angle());
    // Screen coordinates grow downwards.
    let joints: Vec<Vec2> = joints
        .iter()
        .map(|p| level.rotate(*p) / body.unit * Vec2::new(1.0, -1.0))
        .collect();
    let (low, high) = joints.iter().fold((joints[0], joints[0]), |(lo, hi), p| {
        (lo.min(*p), hi.max(*p))
    });
    // Room for fins and snout around the joints.
    let room = if crate::pelt::is_soft(&body.gait.links) {
        Vec2::new(0.6, 1.1)
    } else {
        Vec2::new(1.9, 1.7)
    };
    let size = high - low + room;
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    let middle = (low + high) * 0.5;
    let [r, g, b, _] = pigment(ph.color).to_srgba().to_u8_array();
    let joints: Vec<_> = joints
        .iter()
        .map(|p| {
            let p = (*p - middle) * scale;
            rect.center() + egui::vec2(p.x, p.y)
        })
        .collect();
    let (painter, color) = (painter.with_clip_rect(rect), Color32::from_rgb(r, g, b));
    let links = &body.gait.links;
    let spine = crate::skin::Spine::of(&joints, scale, links, &body.body.now.limbs, 1.0);
    if crate::pelt::is_soft(links) {
        let half = crate::skin::soft_width(links) * scale;
        crate::skin::draw_soft(&painter, &spine, half, color, ph.mark_strength);
        return;
    }
    crate::skin::draw_spine(
        &painter,
        spine,
        scale,
        color,
        f64::from(ph.mark_strength),
        ph.eye_count.min(2),
        false,
    );
}

/// Replace the sprite of a new articulated animal with a continuous skin.
#[allow(clippy::type_complexity)]
pub fn grow_skins(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<ColorMaterial>>>,
    mut material: Local<Option<Handle<ColorMaterial>>>,
    animals: Query<
        (Entity, &JointedBody, &CreaturePhenotype, Option<&Carcass>),
        (
            Or<(With<Creature>, With<Carcass>)>,
            Without<BodyPlanSpawned>,
        ),
    >,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    for (entity, jointed, ph, carcass) in &animals {
        let material = material.get_or_insert_with(|| materials.add(ColorMaterial::default()));
        commands
            .entity(entity)
            .remove::<Sprite>()
            .insert((BodyPlanSpawned, Visibility::default()))
            .with_child((
                JointedSkin {
                    owner: entity,
                    drawn: jointed.phase,
                },
                Mesh2d(meshes.add(skin(jointed, &ph.0, carcass))),
                MeshMaterial2d(material.clone()),
                // Covers every pose, so a stale one is never culled wrongly.
                Aabb::from_min_max(
                    Vec3::splat(-jointed.length() - jointed.unit).with_z(0.0),
                    Vec3::splat(jointed.length() + jointed.unit).with_z(0.0),
                ),
            ));
    }
}

/// Redraw the skins on screen from the simulated pose.
pub fn bend_skins(
    meshes: Option<ResMut<Assets<Mesh>>>,
    mut skins: Query<(&mut JointedSkin, &Mesh2d, &ViewVisibility)>,
    animals: Query<(&JointedBody, &CreaturePhenotype, Option<&Carcass>)>,
) {
    let Some(mut meshes) = meshes else { return };
    for (mut mark, mesh, seen) in &mut skins {
        if seen.get()
            && let Ok((jointed, ph, carcass)) = animals.get(mark.owner)
            && jointed.phase != mark.drawn
            && let Some(mesh) = meshes.get_mut(mesh)
        {
            *mesh = skin(jointed, &ph.0, carcass);
            mark.drawn = jointed.phase;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    const REST: [f32; 2] = [0.0; 2];
    const RELAXED: [f32; 2] = [-1.0; 2];

    /// Middle of every range, a quarter-turn lag and strong muscles.
    fn genome() -> Genome {
        let mut genome = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let gait = [114, 114, 114, 112, 112, 112, 116, 116, 255, 255, 64, 85];
        genome.set_gait_bytes(gait);
        genome
    }

    /// A clump of cells swims as fast as measured animals of its length, turns
    /// to the side that beats less, and pays for it. Without cilia it stays put.
    #[test]
    fn a_ball_of_cells_swims_and_steers_with_cilia() {
        let mut genome = genome();
        genome.round_up(12.5, 255);
        assert_eq!(genome.body_links().len(), 1);
        let body = JointedBody::new(&genome, 0.0);
        let metres = f64::from(crate::currents::TILE_METRES) / 20.0;
        let long = f64::from(body.length()) * metres;
        let trial = SwimTrial::run(&genome);
        let speed = trial.speed * f64::from(body.unit) * metres;
        let measured = 3.6e-3 * long / (long + 1.6e-3);
        println!("{long} m long, {speed} m/s, {trial:?}");
        assert!((speed / measured - 1.0).abs() < 0.1, "{speed} {measured}");
        assert!(trial.turn.abs() > 0.01, "{trial:?}");
        assert!((trial.cost - body.beating()).abs() < 1e-9);
        assert_eq!(body.muscled(), 0.0);

        genome.cilia = Some(0);
        let still = SwimTrial::run(&genome);
        assert!(still.speed.abs() < 1e-9 && still.cost == 0.0, "{still:?}");
        assert_eq!(JointedBody::new(&genome, 0.0).feeding(), 0.0);
    }

    /// What the first muscle does to speed and cost, against the same body
    /// without any, for bodies between a clump and a worm. SQUEEZE=1 lets it
    /// squeeze as well as bend.
    #[test]
    #[ignore = "prints a table"]
    fn first_muscle_trial() {
        println!("links,length,mm,cilia mm/s,cost,then mm/s and cost at each strength");
        let mm = f64::from(crate::currents::TILE_METRES) * 50.0;
        let bodies = [(1, 57), (2, 57), (3, 57), (3, 130), (5, 130)];
        for rate in [0u8, 60, 160] {
            println!("rhythm {rate}");
            for (size, (count, length)) in [0u8, 26, 50, 80, 160]
                .into_iter()
                .flat_map(|size| bodies.map(|body| (size, body)))
            {
                let trial = |strength: u8, lag: u8| {
                    let mut genome = genome();
                    genome.round_up(40.0, 100);
                    genome.bytes[2] = size;
                    genome.bytes[64 + 11] = rate;
                    let link = &mut genome.links[0];
                    (link[0], link[3], link[4]) = (length, strength, lag);
                    genome.links = vec![genome.links[0]; count];
                    let body = JointedBody::new(&genome, 0.0);
                    let trial = SwimTrial::run(&genome);
                    let speed = trial.speed * f64::from(body.unit) * mm;
                    (f64::from(body.length()) * mm, speed, trial.cost, trial.turn)
                };
                let (long, speed, cost, _) = trial(0, 0);
                print!("{count},{length},{long:.1},{speed:.2},{cost:.4}");
                for strength in [3, 6, 19, 51, 128] {
                    // The delay that suits this body best.
                    let best = (0..if count == 1 { 1 } else { 8 })
                        .map(|k| trial(strength, k * 32))
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                        .unwrap();
                    print!(" | {:.2} {:.4} {:.2}", best.1, best.2, best.3);
                }
                println!();
            }
        }
    }

    /// The first trace of muscle in a clump is no handicap, and more of it takes
    /// a clump of 6 to 8 mm to the 5 to 8 mm/s of young jellyfish.
    #[test]
    fn a_clump_that_squeezes_swims_like_a_small_jellyfish() {
        let swim = |strength: u8, squeezes: bool| {
            let mut genome = genome();
            genome.round_up(85.0, 100);
            genome.bytes[64 + 11] = 160;
            genome.links[0][3] = strength;
            let mut body = JointedBody::new(&genome, 0.0);
            body.squeezes = squeezes;
            for _ in 0..600 {
                body.stroke(1.0, 1.0);
            }
            let start = body.body.now.at[0];
            for _ in 0..600 {
                body.stroke(1.0, 1.0);
            }
            let mm = f64::from(body.unit * crate::currents::TILE_METRES) * 50.0;
            assert!((6.0..8.0).contains(
                &(f64::from(body.length()) * f64::from(crate::currents::TILE_METRES) * 50.0)
            ));
            (body.body.now.at[0] - start) / 10.0 * mm
        };
        let cilia = swim(0, true);
        assert!((cilia - swim(0, false)).abs() < 1e-9);
        assert_eq!(swim(51, false), swim(0, false));
        assert!(swim(2, true) > 0.999 * cilia);
        let strong = swim(51, true);
        assert!((4.0..9.0).contains(&strong), "{strong}");
    }

    /// A stroke that a wall stops does not push. Animals at the surface once
    /// flapped their limbs from the same pose on every tick, and evolution
    /// found that this carries them along at thirty times their real speed.
    /// Real strokes may still push off, which takes a body further than water.
    #[test]
    fn a_stroke_that_a_wall_stops_does_not_push() {
        let mut stopped = 0;
        for (size, cilia) in [(44, 228), (70, 0), (110, 228)] {
            let mut genome = genome();
            genome.round_up(75.0, cilia);
            genome.bytes[2] = size;
            let link = &mut genome.links[0];
            link[0] = 49;
            link[6..].copy_from_slice(&[159, 113, 159, 180, 18, 20, 194, 134]);
            let mut free = JointedBody::new(&genome, 0.0);
            assert!(free.gait.links[0].limb.is_some());
            let alone = run(&mut free, [1.0; 2], 1200).0.length() / 20.0;
            let cilia = free.beat(1.0, 1.0).map_or(0.0, |b| b[0] as f32 * free.unit);
            for heading in [6.117f64, 6.2, 0.1, 0.17, 3.0, 3.3] {
                let mut body = JointedBody::new(&genome, heading);
                // The body lies at the surface, and a limb sticks out of it.
                let half = body.joints()[..2]
                    .iter()
                    .map(|p| p.y.abs())
                    .fold(0.0, f32::max);
                let mut pos = Vec2::ZERO;
                for _ in 0..1200 {
                    let (old, before) = (body.body.now.limbs, body.velocity().length());
                    let surface = |p: Vec2| p.y > half + 0.001;
                    swim(&mut pos, &mut body, [1.0; 2], 1.0, 0.127, surface);
                    if body.body.now.limbs == old {
                        stopped += 1;
                        assert!(body.velocity().length() <= before.max(cilia) * 1.001 + 1e-6);
                    }
                }
                let along = pos.x.abs() / 20.0;
                assert!(along < 8.0 * alone, "{along} against {alone}");
            }
        }
        assert!(stopped > 5000, "{stopped}");
    }

    /// What an animal pays for follows the body it has, where it began as a
    /// clump. Upkeep, cilia and food keep their real proportions.
    #[test]
    fn clumps_are_priced_by_their_weight() {
        let clump = |energy: f32| {
            let mut genome = genome();
            genome.round_up(energy, 255);
            let body = JointedBody::new(&genome, 0.0);
            (genome.decode(), genome.reserve(), body)
        };
        let ((small, less, a), (large, more, b)) = (clump(15.0), clump(120.0));
        let times = f64::from(b.length() / a.length());
        assert!((1.9..2.1).contains(&times), "{times}");
        let near = |got: f64, power: f64| {
            let want = times.powf(power);
            assert!((got / want - 1.0).abs() < 0.02, "{got} for {want}");
        };
        near(f64::from(more / less), 3.0);
        near(f64::from(large.tissue_share() / small.tissue_share()), 3.0);
        near(f64::from(large.upkeep_share() / small.upkeep_share()), 2.25);
        near(f64::from(large.gape(0.0) / small.gape(0.0)), 1.25);
        near(b.beating() / a.beating(), 2.0);
        near(b.price / a.price, 5.0);
        // Below the smallest body, a smaller gene saves nothing.
        let tiny = crate::genome::Phenotype { size: 0.3, ..small };
        let least = crate::genome::Phenotype { size: 0.5, ..small };
        assert_eq!(tiny.upkeep_share(), least.upkeep_share());
        // Older animals pay as before.
        let old = genome().decode();
        assert_eq!(old.tissue_share(), old.size.powf(0.75));
        assert_eq!((old.bite_share(), old.gut_share()), (1.0, 1.0));
    }

    fn run(jointed: &mut JointedBody, muscles: [f32; 2], ticks: usize) -> (Vec2, f64) {
        let mut pos = Vec2::ZERO;
        let mut cost = 0.0;
        for _ in 0..ticks {
            cost += swim(&mut pos, jointed, muscles, 1.0, 0.0, |_| false);
        }
        (pos, cost)
    }

    /// A founder whose links were copied until it has up to 24.
    fn many(seed: u64) -> Genome {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut genome = Genome::from_rng(&mut rng);
        genome.list_links();
        while genome.links.len() < 1 + seed as usize * 7 % MOST {
            genome.links.push(rand::RngExt::random(&mut rng));
        }
        genome.links.truncate(1 + seed as usize * 7 % MOST);
        genome
    }

    /// Copied links change the shape and never the weight.
    #[test]
    fn a_longer_body_is_thinner_and_not_heavier() {
        let mut long = genome();
        long.list_links();
        let mut short = long.clone();
        short.links.truncate(2);
        let last = long.links[2];
        long.links.extend([last; 9]);
        let [short, normal, long] = [short, genome(), long].map(|g| JointedBody::new(&g, 0.0));
        let weight = |b: &JointedBody| b.body.mass() * f64::from(b.unit).powi(3);
        for body in [&short, &long] {
            assert!((weight(body) / weight(&normal) - 1.0).abs() < 1e-5);
        }
        assert!(short.length() < normal.length());
        assert!(long.length() > 2.0 * normal.length());
        assert!(long.unit < normal.unit);
    }

    /// A save from when every body had three links, written as tuples.
    #[test]
    fn three_link_poses_from_older_saves_still_load() {
        let old =
            "(angles:(0.1,0.2,-0.3),omega:(1.0,-2.0,0.5),velocity:(0.4,0.6),phase:1.5,work:2.5)";
        let pose: Pose = ron::from_str(old).unwrap();
        let body = JointedBody::from_save(&genome(), &pose).unwrap();
        assert_eq!(body.pose(), pose);
        assert_eq!((pose.angles[2], pose.omega[1]), (-0.3, -2.0));
        // A pose of another body does not fit.
        assert!(JointedBody::from_save(&many(7), &pose).is_none());
    }

    /// Speed, cost and steering of random founders.
    #[test]
    #[ignore = "measurement"]
    fn founder_survey() {
        println!("F,speed,cost,turn25,turn50,turn75");
        for seed in 0..300 {
            let genome = Genome::from_rng(&mut StdRng::seed_from_u64(seed));
            let trial = SwimTrial::run(&genome);
            let turns = [0.25, 0.5, 0.75].map(|right| {
                let mut b = JointedBody::new(&genome, 0.0);
                for _ in 0..300 {
                    b.stroke(1.0, right);
                }
                let from = b.head();
                for _ in 0..1200 {
                    b.stroke(1.0, right);
                }
                (b.head() - from) / 20.0
            });
            println!(
                "F,{:.4},{:.4},{:.4},{:.4},{:.4}",
                trial.speed, trial.cost, turns[0], turns[1], turns[2]
            );
        }
    }

    /// Any body that mutation can reach swims at the game's step.
    #[test]
    fn no_inherited_body_shakes_apart() {
        use rayon::prelude::*;
        (0..1500u64).into_par_iter().for_each(|seed| {
            let mut body = JointedBody::new(&many(seed), 0.0);
            let (pos, cost) = run(&mut body, [1.0; 2], 600);
            // Ten seconds. A fast fish covers ten body lengths in one.
            assert!(pos.length() < 100.0 * body.length(), "{seed}: {pos}");
            assert!(cost.is_finite(), "{seed}");
            let fastest = body
                .body
                .now
                .omega
                .iter()
                .fold(0.0f64, |a, w| a.max(w.abs()));
            assert!(fastest < 600.0, "{seed}: {fastest}");
        });
    }

    /// Limbs beat, are billed, and come back from a save exactly.
    #[test]
    fn limbs_beat_are_billed_and_saved() {
        let mut genome = genome();
        genome.list_links();
        for link in &mut genome.links {
            link[3] = 0; // no trunk muscle
        }
        let mut limp = JointedBody::new(&genome, 0.0);
        assert_eq!(run(&mut limp, [1.0; 2], 300).1, 0.0);
        assert!(!ron::to_string(&limp.pose()).unwrap().contains("limbs"));
        genome.links[1][6..].copy_from_slice(&[255, 100, 170, 200, 0, 0, 128, 220]);
        let mut a = JointedBody::new(&genome, 0.0);
        let (pos, cost) = run(&mut a, [1.0; 2], 300);
        assert!(pos.length() > 0.5 && cost > 0.0, "{pos} {cost}");
        let text = ron::to_string(&a.pose()).unwrap();
        let mut b = JointedBody::from_save(&genome, &ron::from_str(&text).unwrap()).unwrap();
        assert_eq!(run(&mut a, [0.2, 0.7], 200), run(&mut b, [0.2, 0.7], 200));
        assert_eq!(a.pose(), b.pose());
    }

    #[test]
    fn inherited_rhythm_swims_forward_and_is_billed() {
        let mut jointed = JointedBody::new(&genome(), 0.0);
        let (pos, cost) = run(&mut jointed, REST, 600);
        assert!(pos.x > jointed.unit, "{pos}");
        assert!(cost > 0.0 && jointed.body.work > 0.0);
        let mut hard = JointedBody::new(&genome(), 0.0);
        let (far, more) = run(&mut hard, [1.0; 2], 600);
        assert!(far.x > pos.x && more > cost, "{far} {pos}, {more} {cost}");
    }

    #[test]
    fn relaxed_muscles_cost_nothing_and_motion_decays() {
        let mut still = JointedBody::new(&genome(), 0.7);
        assert_eq!(run(&mut still, RELAXED, 600), (Vec2::ZERO, 0.0));
        let mut moving = JointedBody::new(&genome(), 0.7);
        run(&mut moving, [1.0; 2], 300);
        // Water this thin lets a body glide, so it slows for a long time.
        let mut speed = moving.velocity().length();
        assert!(speed > 0.1);
        for _ in 0..4 {
            assert_eq!(run(&mut moving, RELAXED, 1200).1, 0.0);
            let now = moving.velocity().length();
            assert!(now < 0.8 * speed, "{speed} to {now}");
            speed = now;
        }
    }

    #[test]
    fn still_water_trial_separates_good_reversed_and_absent_strokes() {
        let ahead = SwimTrial::run(&genome());
        assert!(
            ahead.speed > 0.1 && ahead.cost > 0.0 && ahead.turn != 0.0,
            "{ahead:?}"
        );
        // Three quarters of a turn of lag runs the same wave backwards.
        let mut reversed = genome();
        let mut bytes = reversed.gait_bytes();
        bytes[10] = 192;
        reversed.set_gait_bytes(bytes);
        assert!(SwimTrial::run(&reversed).speed < -0.1);
        // Muscles pulling together make no headway.
        bytes[10] = 0;
        reversed.set_gait_bytes(bytes);
        assert!(SwimTrial::run(&reversed).speed.abs() < 0.03);
        bytes[8] = 0;
        bytes[9] = 0;
        reversed.set_gait_bytes(bytes);
        let limp = SwimTrial::run(&reversed);
        assert_eq!((limp.speed, limp.cost, limp.turn), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_brain_steers_by_favoring_one_side() {
        let turn = |muscles| {
            let mut jointed = JointedBody::new(&genome(), 0.0);
            run(&mut jointed, muscles, 600);
            jointed.head()
        };
        assert!(turn([1.0, -0.5]) > 0.3, "{}", turn([1.0, -0.5]));
        assert!(turn([-0.5, 1.0]) < -0.3, "{}", turn([-0.5, 1.0]));
    }

    #[test]
    fn walls_stop_every_body_point_and_add_no_motion() {
        // A closed 60 by 60 basin, and random skeletons that keep hitting it.
        let rock = |p: Vec2| p.x.abs() > 30.0 || p.y.abs() > 30.0;
        for seed in 0..40 {
            let genome = many(seed);
            let mut jointed = JointedBody::new(&genome, seed as f64);
            jointed.unit = 25.0 / jointed.body.length() as f32;
            let mut pos = Vec2::ZERO;
            for tick in 0..3600 {
                let lift = [0.3, -0.3][tick / 1800];
                swim(&mut pos, &mut jointed, [1.0, 0.2], 1.0, lift, rock);
                assert_eq!(contacts(&jointed.joints(), pos, rock), 0, "{seed} {tick}");
            }
            // Resting on the floor, a relaxed body comes to a stop.
            for _ in 0..7200 {
                swim(&mut pos, &mut jointed, RELAXED, 1.0, -0.3, rock);
            }
            let before = pos;
            for _ in 0..600 {
                swim(&mut pos, &mut jointed, RELAXED, 1.0, -0.3, rock);
            }
            assert!(pos.distance(before) < 0.1, "{seed}: {before} to {pos}");
        }
    }

    #[test]
    fn a_tail_buried_at_birth_can_leave_but_the_body_cannot_enter() {
        let rock = |p: Vec2| p.x < 0.0;
        let mut jointed = JointedBody::new(&genome(), 0.0);
        let mut pos = Vec2::new(0.5, 0.0);
        let mut buried = contacts(&jointed.joints(), pos, rock);
        assert_ne!(buried, 0);
        for _ in 0..3600 {
            swim(&mut pos, &mut jointed, [1.0; 2], 1.0, 0.0, rock);
            let now = contacts(&jointed.joints(), pos, rock);
            assert_eq!(now & !buried, 0);
            buried = now;
        }
        assert_eq!(buried, 0, "never swam free: {pos}");
    }

    #[test]
    fn clicks_hit_the_bent_body() {
        let mut jointed = JointedBody::new(&genome(), 0.0);
        jointed.body.now.angles[..3].copy_from_slice(&[0.0, 0.8, 1.6]);
        for joint in jointed.joints().iter() {
            assert!(jointed.pick_distance(*joint, 0.0).is_some());
        }
        assert!(
            jointed
                .pick_distance(Vec2::new(0.0, jointed.unit * 2.0), 0.0)
                .is_none()
        );
    }

    #[test]
    fn a_saved_pose_continues_exactly() {
        let mut a = JointedBody::new(&genome(), 0.4);
        run(&mut a, [0.9, 0.1], 77);
        let text = ron::to_string(&a.pose()).unwrap();
        let mut b = JointedBody::from_save(&genome(), &ron::from_str(&text).unwrap()).unwrap();
        assert_eq!(run(&mut a, [0.2, 0.7], 200), run(&mut b, [0.2, 0.7], 200));
        assert_eq!(a.pose(), b.pose());
        let mut damaged = a.pose();
        damaged.omega[1] = f64::NAN;
        assert!(JointedBody::from_save(&genome(), &damaged).is_none());
    }

    /// What limbs are worth at one weight. Searches three-link bodies without
    /// limbs, with them, and with limbs alone (no trunk muscle) for speed and for
    /// speed per energy, upkeep included.
    #[test]
    #[ignore = "measurement"]
    fn limb_survey() {
        use rand::RngExt;
        use rayon::prelude::*;
        const GENES: usize = 3 * 14 + 1;
        let build = |genes: &[u8; GENES], arm: usize| {
            let mut genome = genome();
            genome.list_links();
            for (link, own) in genome.links.iter_mut().zip(genes.chunks(14)) {
                link.copy_from_slice(own);
                if arm == 0 {
                    link[6] = 0;
                }
                if arm == 2 {
                    link[3] = 0;
                }
            }
            genome.bytes[64 + 11] = genes[GENES - 1];
            genome
        };
        let measure = |genes: &[u8; GENES], arm: usize| {
            let mut body = JointedBody::new(&build(genes, arm), 0.0);
            for _ in 0..240 {
                body.stroke(1.0, 1.0);
            }
            let from = body.body.now.at;
            let cost: f64 = (0..480).map(|_| body.stroke(1.0, 1.0)).sum::<f64>() / 8.0;
            let to = body.body.now.at;
            // Same weight for all, so compare in world units.
            let speed = (to[0] - from[0]).hypot(to[1] - from[1]) / 8.0 * f64::from(body.unit);
            [speed, cost, f64::from(body.length())]
        };
        let jobs: Vec<_> = (0..3)
            .flat_map(|arm| (0..2).flat_map(move |goal| (0..4u64).map(move |s| (arm, goal, s))))
            .collect();
        let rows: Vec<String> = jobs
            .par_iter()
            .map(|&(arm, goal, seed)| {
                let upkeep = 0.275 * f64::from(genome().decode().size).powf(0.75);
                let score = |m: [f64; 3]| {
                    if goal == 0 {
                        m[0]
                    } else {
                        m[0] / (upkeep + m[1])
                    }
                };
                let mut rng = StdRng::seed_from_u64(seed);
                let mut pool: Vec<_> = (0..40)
                    .map(|_| {
                        let g: [u8; GENES] = std::array::from_fn(|_| rng.random());
                        (g, measure(&g, arm))
                    })
                    .collect();
                for _ in 0..80 {
                    for i in 0..pool.len() {
                        let [a, b, c] = [0; 3].map(|_| pool[rng.random_range(0..40)].0);
                        let mut g = pool[i].0;
                        for k in 0..GENES {
                            if rng.random_bool(0.7) {
                                let v = f64::from(a[k]) + 0.6 * (f64::from(b[k]) - f64::from(c[k]));
                                g[k] = v.clamp(0.0, 255.0) as u8;
                            }
                        }
                        let m = measure(&g, arm);
                        if score(m) > score(pool[i].1) {
                            pool[i] = (g, m);
                        }
                    }
                }
                let (g, m) = pool
                    .into_iter()
                    .max_by(|a, b| score(a.1).total_cmp(&score(b.1)))
                    .unwrap();
                let links = build(&g, arm).body_links();
                let limbs: Vec<_> = links
                    .iter()
                    .filter_map(|l| l.limb)
                    .map(|l| [l.length, l.width, l.blade, l.strength, l.rest, l.give])
                    .collect();
                format!(
                    "{},{},{seed},{:.2},{:.2},{:.3},{:.2},{:.1},{limbs:.2?}",
                    ["trunk", "both", "limbs"][arm],
                    ["speed", "economy"][goal],
                    m[0],
                    m[0] / m[2],
                    m[1] / upkeep,
                    m[2],
                    build(&g, arm).stroke_rate()
                )
            })
            .collect();
        println!("body,goal,seed,units_per_s,lengths_per_s,work_over_upkeep,length,hz,limbs");
        for row in rows {
            println!("{row}");
        }
    }

    /// What random founders do, and what the best body of this kind can do.
    /// Prints speed in body lengths per second and per stroke, and power as a
    /// multiple of upkeep. Run with `-- --ignored --nocapture stroke_survey`.
    #[test]
    #[ignore = "measurement"]
    fn stroke_survey() {
        use rand::RngExt;
        let measure = |g: [u8; 12]| {
            let mut genome = genome();
            genome.set_gait_bytes(g);
            let gait = Gait::decode(&genome);
            let mut trial = SwimTrial::run(&genome);
            let body = JointedBody::new(&genome, 0.0);
            trial.cost /= body.price;
            let speed = trial.speed / gait.links.iter().map(|l| l.length).sum::<f64>();
            [
                speed,
                speed / gait.frequency,
                trial.cost / 0.275,
                gait.frequency,
            ]
        };
        let mut rng = StdRng::seed_from_u64(9);
        println!("kind,speed,stride,power,hz");
        for _ in 0..1536 {
            let [v, s, p, f] = measure(rng.random());
            println!("founder,{v:.4},{s:.4},{p:.4},{f:.3}");
        }
        // Differential evolution, several goals, each in its own thread.
        let measure = &measure;
        std::thread::scope(|scope| {
            for (n, name) in ["stride", "speed", "transport"].into_iter().enumerate() {
                for seed in 0..3u64 {
                    scope.spawn(move || {
                        let score = |m: [f64; 4]| match n {
                            0 => m[1],
                            1 => m[0],
                            _ => m[0] / (1.0 + m[2]),
                        };
                        let mut rng = StdRng::seed_from_u64(seed);
                        let mut pool: Vec<([u8; 12], [f64; 4])> = (0..48)
                            .map(|_| {
                                let g = rng.random();
                                (g, measure(g))
                            })
                            .collect();
                        for _ in 0..60 {
                            for i in 0..pool.len() {
                                let [a, b, c] =
                                    [0; 3].map(|_| pool[rng.random_range(0..pool.len())].0);
                                let mut g = pool[i].0;
                                for k in 0..12 {
                                    if rng.random_bool(0.8) {
                                        let v = f64::from(a[k])
                                            + 0.6 * (f64::from(b[k]) - f64::from(c[k]));
                                        g[k] = if k == 10 {
                                            v.rem_euclid(256.0) as u8
                                        } else {
                                            v.clamp(0.0, 255.0) as u8
                                        };
                                    }
                                }
                                let m = measure(g);
                                if score(m) > score(pool[i].1) {
                                    pool[i] = (g, m);
                                }
                            }
                        }
                        let (g, [v, s, p, f]) = pool
                            .into_iter()
                            .max_by(|a, b| score(a.1).total_cmp(&score(b.1)))
                            .unwrap();
                        println!("best {name},{v:.4},{s:.4},{p:.4},{f:.3},{g:?}");
                    });
                }
            }
        });
    }
}
