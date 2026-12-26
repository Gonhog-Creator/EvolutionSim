//! Articulated animals in the main ocean, built like the Swimmer Lab body.
//!
//! A world picks one movement rule when it is created. Under `JointedWorld`
//! every animal is a three-link body. Its brain sets the tension of the left
//! and right muscles, an inherited rhythm alternates them, and water resistance
//! on each link decides where the body goes. `stroke` holds the water and muscle. Nothing here assigns a velocity
//! from a brain output. Muscle work and tension are billed to stored energy.
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use bevy_egui::egui::{self, Color32};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

use crate::carcass::Carcass;
use crate::components::{
    BodyPlanSpawned, Creature, CreatureGenome, CreaturePhenotype, Energy, Position, Velocity,
    pigment,
};
use crate::config::Settings;
use crate::creature_ai::{NeuralOutputs, motor};
use crate::genome::{Genome, Phenotype};
use crate::lab::Swimmer;
use crate::lineage::Lineage;
use crate::state::SystemTimings;
use crate::stroke::{self, Water};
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
/// Sliding friction between skin and rock.
const FRICTION: f64 = 0.5;
/// Head rotation, in radians per second, reported to the brain as a full turn.
const FULL_TURN: f64 = 3.0;

/// Inherited skeleton and muscle rhythm, tail first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gait {
    pub lengths: [f64; 3],
    pub widths: [f64; 3],
    pub stiffness: [f64; 2],
    pub strength: [f64; 2],
    pub lag: f64,
    pub frequency: f64,
}

impl Gait {
    fn decode(genome: &Genome) -> Self {
        let g = genome.gait_bytes().map(|b| f64::from(b) / 255.0);
        let map = |v: f64, lo: f64, hi: f64| lo + v * (hi - lo);
        Self {
            lengths: [g[0], g[1], g[2]].map(|v| map(v, 0.72, 1.35)),
            widths: [g[3], g[4], g[5]].map(|v| map(v, 0.65, 1.45)),
            stiffness: [g[6], g[7]].map(|v| map(v, 0.75, 1.30)),
            strength: [g[8], g[9]].map(|v| v * 200.0),
            // 256 steps around the circle, so mutation can wrap.
            lag: g[10] * 255.0 / 256.0 * TAU,
            frequency: map(g[11], 0.5, 4.0),
        }
    }

    /// Effort at each hinge. The rhythm pulls the left muscle on one half of
    /// the stroke and the right muscle on the other.
    fn effort(&self, phase: f64, left: f64, right: f64) -> [f64; 2] {
        let pull = |angle: f64| {
            let wave = angle.sin();
            wave * if wave > 0.0 { left } else { right }
        };
        [
            self.strength[0] * pull(phase),
            self.strength[1] * pull(phase + self.lag),
        ]
    }
}

/// A resting output keeps half tension, so a newborn swims with its inherited
/// rhythm. The brain can relax either side completely or double it.
fn tension(output: f32) -> f64 {
    f64::from((output.clamp(-1.0, 1.0) + 1.0) * 0.5)
}

/// Physical state of one animal. `body.x` and `body.y` hold only the
/// displacement of the current tick; `Position` is the center of mass.
#[derive(Component, Debug, Clone)]
pub struct JointedBody {
    pub gait: Gait,
    pub body: Swimmer,
    pub phase: f64,
    /// World units per reference link.
    pub unit: f32,
    water: Water,
    /// Energy per unit of work for this body size.
    price: f64,
}

/// Saved state. The skeleton is decoded again from the genome.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    angles: [f64; 3],
    omega: [f64; 3],
    velocity: [f64; 2],
    phase: f64,
    work: f64,
}

impl JointedBody {
    pub fn new(genome: &Genome, heading: f64) -> Self {
        let gait = Gait::decode(genome);
        let width = (8.0 * genome.decode().size).clamp(4.0, 24.0);
        let size = f64::from(width / REFERENCE);
        Self {
            water: Water::around(size),
            price: size.powf(WORK_SCALE),
            body: Swimmer {
                angles: [heading; 3],
                lengths: gait.lengths,
                widths: gait.widths,
                stiffness: gait.stiffness,
                ..Swimmer::default()
            },
            gait,
            phase: 0.0,
            unit: width * LINK,
        }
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
        let mut body = Self::new(genome, self.body.angles[2]);
        (body.unit, body.water, body.price) = (self.unit, self.water, self.price);
        body
    }

    pub fn pose(&self) -> Pose {
        Pose {
            angles: self.body.angles,
            omega: self.body.omega,
            velocity: [self.body.vx, self.body.vy],
            phase: self.phase,
            work: self.body.work,
        }
    }

    /// A damaged pose returns `None`, and the animal gets a new one next tick.
    pub fn from_save(genome: &Genome, pose: Pose) -> Option<Self> {
        let finite = pose
            .angles
            .iter()
            .chain(&pose.omega)
            .chain(&pose.velocity)
            .chain([&pose.phase, &pose.work])
            .all(|v| v.is_finite());
        if !finite {
            return None;
        }
        let mut jointed = Self::new(genome, 0.0);
        jointed.body.angles = pose.angles;
        jointed.body.omega = pose.omega;
        [jointed.body.vx, jointed.body.vy] = pose.velocity;
        jointed.body.work = pose.work;
        jointed.phase = pose.phase;
        Some(jointed)
    }

    /// Tail tip, two hinges and mouth, relative to the center of mass.
    pub(crate) fn joints(&self) -> [Vec2; 4] {
        points(&self.body, self.unit)
    }

    pub fn mouth(&self) -> Vec2 {
        self.joints()[3]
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
    pub fn link_distances(&self, point: Vec2) -> [f32; 3] {
        let joints = self.joints();
        std::array::from_fn(|i| {
            let along = joints[i + 1] - joints[i];
            let t = (point - joints[i]).dot(along) / along.length_squared();
            let axis = point.distance(joints[i] + along * t.clamp(0.0, 1.0));
            // The lab draws and drags a link of width 1 as 0.3 links thick.
            (axis - self.gait.widths[i] as f32 * 0.15 * self.unit).max(0.0)
        })
    }

    /// Farthest point of the skeleton from the center of mass.
    pub fn span(&self) -> f32 {
        self.joints()
            .into_iter()
            .map(Vec2::length)
            .fold(0.0, f32::max)
    }

    /// Move for one tick without muscles, pulled down by `sink` in world units
    /// per second. Returns the speed.
    pub(crate) fn fall(
        &mut self,
        pos: &mut Vec2,
        sink: f32,
        blocked: impl Fn(Vec2) -> bool,
    ) -> Vec2 {
        swim(pos, self, [-1.0; 2], -sink, blocked);
        if self.body.vy == 0.0 {
            // Held up from below, a leaning rod topples: 3g/2L times the cosine
            // of its angle, with L = 3 links. Walls stop links as usual.
            let pull = f64::from(sink / self.unit) * 0.5;
            for i in 0..3 {
                let (sin, cos) = self.body.angles[i].sin_cos();
                self.body.omega[i] -= pull * cos * sin.signum();
            }
        }
        Vec2::new(self.body.vx as f32, self.body.vy as f32) * self.unit
    }

    pub fn facing(&self) -> Vec2 {
        Vec2::from_angle(self.body.angles[2] as f32)
    }

    /// Head rotation as a share of a full-speed turn, positive to the left.
    pub fn turning(&self) -> f32 {
        (self.body.omega[2] / FULL_TURN).clamp(-1.0, 1.0) as f32
    }

    /// Run the muscles for one tick. Returns the energy spent.
    fn stroke(&mut self, left: f64, right: f64) -> f64 {
        let mut cost = 0.0;
        let turn = TAU * self.gait.frequency * DT;
        for _ in 0..SUBSTEPS {
            let effort =
                [0.0, 0.5].map(|part| self.gait.effort(self.phase + part * turn, left, right));
            let [work, held] = stroke::step(&mut self.body, &self.water, effort, DT);
            self.phase = (self.phase + turn) % TAU;
            cost += WORK_COST * work + TENSION_COST * held;
        }
        cost * self.price
    }
}

fn points(body: &Swimmer, unit: f32) -> [Vec2; 4] {
    let centered = Swimmer {
        x: 0.0,
        y: 0.0,
        ..*body
    };
    centered
        .joints()
        .map(|[x, y]| Vec2::new(x as f32, y as f32) * unit)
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
            for _ in 0..300 {
                body.stroke(left, right);
            }
            let (x, y, angle) = (body.body.x, body.body.y, body.body.angles[2]);
            let (mut cost, mut facing) = (0.0, [0.0; 2]);
            for _ in 0..1200 {
                cost += body.stroke(left, right);
                let (sin, cos) = body.body.angles[2].sin_cos();
                facing = [facing[0] + cos, facing[1] + sin];
            }
            let length = facing[0].hypot(facing[1]).max(1e-9);
            let ahead = ((body.body.x - x) * facing[0] + (body.body.y - y) * facing[1]) / length;
            [
                ahead / 20.0,
                cost / 20.0,
                (body.body.angles[2] - angle) / 20.0,
            ]
        };
        let [speed, cost, _] = measure(1.0, 1.0);
        let [_, _, turn] = measure(1.0, 0.0);
        Self { speed, cost, turn }
    }
}

/// One bit per body point inside rock or air.
fn contacts(points: &[Vec2; 4], center: Vec2, blocked: impl Fn(Vec2) -> bool) -> u8 {
    points
        .iter()
        .enumerate()
        .fold(0, |mask, (i, p)| mask | u8::from(blocked(center + *p)) << i)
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
            jointed.body.angles = [start + TAU * f64::from(turn) / 8.0; 3];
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
    // Each animal writes only its own state.
    animals
        .par_iter_mut()
        .for_each(|(mut pos, mut vel, mut energy, ph, outputs, mut jointed)| {
            let lift = ph.0.buoyancy * crate::sim::BUOYANCY_FORCE * dt;
            let cost = swim(
                &mut pos.0,
                &mut jointed,
                [outputs.values[motor::LEFT], outputs.values[motor::RIGHT]],
                lift,
                |p| grid.is_blocked_at(p, w, h),
            );
            energy.current -= cost as f32;
            pos.0 = pos.0.clamp(Vec2::new(-w, -h) * 0.5, Vec2::new(w, h) * 0.5);
            vel.0 = Vec2::new(jointed.body.vx as f32, jointed.body.vy as f32) * jointed.unit;
        });
    timings.record("movement", start.elapsed());
}

/// Advance one body. A wall can only stop motion, never add any.
fn swim(
    pos: &mut Vec2,
    jointed: &mut JointedBody,
    muscles: [f32; 2],
    lift: f32,
    blocked: impl Fn(Vec2) -> bool,
) -> f64 {
    let unit = jointed.unit;
    let old = jointed.body;
    jointed.body.x = 0.0;
    jointed.body.y = 0.0;
    jointed.body.vy += f64::from(lift / unit);
    let cost = jointed.stroke(tension(muscles[0]), tension(muscles[1]));
    let step = Vec2::new(jointed.body.x as f32, jointed.body.y as f32) * unit;
    let bent = jointed.joints();
    if contacts(&bent, *pos + step, &blocked) == 0 {
        *pos += step;
        return cost;
    }

    // Points already in rock at birth may stay there, but no other may enter.
    let straight = points(&old, unit);
    let buried = contacts(&straight, *pos, &blocked);
    let slides = [step, step.with_y(0.0), step.with_x(0.0), Vec2::ZERO];
    let clear = |points: &[Vec2; 4]| {
        slides
            .into_iter()
            .find(|s| contacts(points, *pos + *s, &blocked) & !buried == 0)
    };
    let slide = clear(&bent).unwrap_or_else(|| {
        // The bend itself hits the wall. Keep the previous pose.
        jointed.body.angles = old.angles;
        jointed.body.omega = [0.0; 3];
        clear(&straight).unwrap_or(Vec2::ZERO)
    });
    // Friction limits sliding by how hard the body met the wall. Without it,
    // angled links turn a steady push against the floor into free travel.
    let body = &mut jointed.body;
    let (stopped_x, stopped_y) = (slide.x != step.x, slide.y != step.y);
    let grip = match (stopped_x, stopped_y) {
        (true, false) => hold(body.vx, &mut body.vy),
        (false, true) => hold(body.vy, &mut body.vx),
        _ => 1.0,
    };
    if stopped_x {
        body.vx = 0.0;
    }
    if stopped_y {
        body.vy = 0.0;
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

/// The visible fins are the extra drag of each link.
fn fins(gait: &Gait) -> [f64; 3] {
    gait.widths.map(|w| ((w - 0.9) / 0.55).max(0.0))
}

/// A carcass thins to a frail thread where its flesh is gone, and fades.
fn skin(jointed: &JointedBody, ph: &Phenotype, carcass: Option<&Carcass>) -> Mesh {
    let left = carcass.map_or([1.0; 3], Carcass::shares);
    let fresh = left.iter().sum::<f32>() / 3.0;
    let mut fins = fins(&jointed.gait);
    let mut widths = jointed.gait.widths;
    for i in 0..3 {
        fins[i] *= f64::from(left[i]);
        widths[i] *= f64::from(left[i].sqrt().max(0.2));
    }
    crate::pelt::mesh(
        jointed.joints(),
        jointed.unit,
        &crate::pelt::Look {
            pigments: ph.color.map(|c| c * (0.3 + 0.7 * fresh)),
            widths,
            fins,
            pattern: ph.mark_strength * fresh,
            eyes: if left[2] > 0.5 {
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
    let level = Vec2::from_angle(-body.body.angles[1] as f32);
    // Screen coordinates grow downwards.
    let joints = body
        .joints()
        .map(|p| level.rotate(p) / body.unit * Vec2::new(1.0, -1.0));
    let (low, high) = joints.iter().fold((joints[0], joints[0]), |(lo, hi), p| {
        (lo.min(*p), hi.max(*p))
    });
    // Room for fins and snout around the joints.
    let size = high - low + Vec2::new(1.9, 1.7);
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    let middle = (low + high) * 0.5;
    let [r, g, b, _] = pigment(ph.color).to_srgba().to_u8_array();
    crate::skin::draw(
        &painter.with_clip_rect(rect),
        joints.map(|p| {
            let p = (p - middle) * scale;
            rect.center() + egui::vec2(p.x, p.y)
        }),
        scale,
        Color32::from_rgb(r, g, b),
        body.gait.widths,
        fins(&body.gait),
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
                    Vec3::splat(-3.0 * jointed.unit).with_z(0.0),
                    Vec3::splat(3.0 * jointed.unit).with_z(0.0),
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

    fn run(jointed: &mut JointedBody, muscles: [f32; 2], ticks: usize) -> (Vec2, f64) {
        let mut pos = Vec2::ZERO;
        let mut cost = 0.0;
        for _ in 0..ticks {
            cost += swim(&mut pos, jointed, muscles, 0.0, |_| false);
        }
        (pos, cost)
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
        let mut speed = moving.body.vx.hypot(moving.body.vy);
        assert!(speed > 0.01);
        for _ in 0..4 {
            assert_eq!(run(&mut moving, RELAXED, 1200).1, 0.0);
            let now = moving.body.vx.hypot(moving.body.vy);
            assert!(now < 0.8 * speed, "{speed} to {now}");
            speed = now;
        }
    }

    #[test]
    fn still_water_trial_separates_good_reversed_and_absent_strokes() {
        let ahead = SwimTrial::run(&genome());
        assert!(ahead.speed > 0.1 && ahead.cost > 0.0 && ahead.turn > 0.0);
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
            jointed.body.angles[2]
        };
        assert!(turn([1.0, -0.5]) > 0.3, "{}", turn([1.0, -0.5]));
        assert!(turn([-0.5, 1.0]) < -0.3, "{}", turn([-0.5, 1.0]));
    }

    #[test]
    fn walls_stop_every_body_point_and_add_no_motion() {
        // A closed 60 by 60 basin, and random skeletons that keep hitting it.
        let rock = |p: Vec2| p.x.abs() > 30.0 || p.y.abs() > 30.0;
        for seed in 0..40 {
            let genome = Genome::from_rng(&mut StdRng::seed_from_u64(seed));
            let mut jointed = JointedBody::new(&genome, seed as f64);
            jointed.unit = 8.0;
            let mut pos = Vec2::ZERO;
            for tick in 0..3600 {
                let lift = [0.3, -0.3][tick / 1800];
                swim(&mut pos, &mut jointed, [1.0, 0.2], lift, rock);
                assert_eq!(contacts(&jointed.joints(), pos, rock), 0, "{seed} {tick}");
            }
            // Resting on the floor, a relaxed body comes to a stop.
            for _ in 0..3600 {
                swim(&mut pos, &mut jointed, RELAXED, -0.3, rock);
            }
            let before = pos;
            for _ in 0..600 {
                swim(&mut pos, &mut jointed, RELAXED, -0.3, rock);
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
            swim(&mut pos, &mut jointed, [1.0; 2], 0.0, rock);
            let now = contacts(&jointed.joints(), pos, rock);
            assert_eq!(now & !buried, 0);
            buried = now;
        }
        assert_eq!(buried, 0, "never swam free: {pos}");
    }

    #[test]
    fn clicks_hit_the_bent_body() {
        let mut jointed = JointedBody::new(&genome(), 0.0);
        jointed.body.angles = [0.0, 0.8, 1.6];
        for joint in jointed.joints() {
            assert!(jointed.pick_distance(joint, 0.0).is_some());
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
        let mut b = JointedBody::from_save(&genome(), ron::from_str(&text).unwrap()).unwrap();
        assert_eq!(run(&mut a, [0.2, 0.7], 200), run(&mut b, [0.2, 0.7], 200));
        assert_eq!(a.pose(), b.pose());
        let mut damaged = a.pose();
        damaged.omega[1] = f64::NAN;
        assert!(JointedBody::from_save(&genome(), damaged).is_none());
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
            let speed = trial.speed / gait.lengths.iter().sum::<f64>();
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
