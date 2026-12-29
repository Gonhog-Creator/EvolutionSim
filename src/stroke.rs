//! Water and muscle for articulated animals in the main ocean.
//!
//! The Swimmer Lab keeps its own simple linear water. Here a body of size 1
//! stands for a 4 cm animal in water at 20 °C, about as long as an average
//! *Pikaia*. Lengths are in links, time in seconds, and one link has unit mass.
//! Sources and limits are in `docs/research/locomotion.md`.
use std::f64::consts::PI;

use crate::lab::Swimmer;

/// Meters from tail to head at size 1.
const BODY_LENGTH: f64 = 0.04;
/// Kinematic viscosity of water at 20 °C, in square meters per second.
pub(crate) const VISCOSITY: f64 = 1.0e-6;
/// Body diameter in links, for a relative width of 1.
pub(crate) const DIAMETER: f64 = 0.3;
/// Water density that floats a link of unit mass.
pub(crate) const DENSITY: f64 = 4.0 / (PI * DIAMETER * DIAMETER);
/// Pressure drag of a cylinder moving sideways (Taylor 1952).
const CROSSFLOW: f64 = 1.1;
/// Laminar friction on a plate: 1.328 / sqrt(Re) (Blasius).
const FRICTION: f64 = 1.328;
/// Fastest hinge rate a muscle can still pull at, in radians per second.
/// Five fiber lengths per second, with the fibers a quarter diameter off axis.
pub(crate) const FASTEST: f64 = 5.0 / (DIAMETER / 4.0);
/// Bend at which the shortened side has no force left, in radians.
pub(crate) const FULL_BEND: f64 = 1.0;
/// Force of a muscle that is being stretched, relative to holding still.
pub(crate) const STRETCH: f64 = 1.3;
pub(crate) const SPRING: f64 = 5.0;
pub(crate) const DAMPING: f64 = 0.45;
pub(crate) const STOP: f64 = 400.0;

/// Five-point Gauss rule on a link of unit length.
pub(crate) const GAUSS: [(f64, f64); 5] = [
    (-0.453_089_922_969_332, 0.118_463_442_528_095),
    (-0.269_234_655_052_842, 0.239_314_335_249_683),
    (0.0, 0.284_444_444_444_444),
    (0.269_234_655_052_842, 0.239_314_335_249_683),
    (0.453_089_922_969_332, 0.118_463_442_528_095),
];
/// Middle of each link from the center of mass, as shares of the link vectors.
const MIDDLE: [[f64; 3]; 3] = [
    [-1.0 / 3.0, -0.5, -1.0 / 6.0],
    [1.0 / 6.0, 0.0, -1.0 / 6.0],
    [1.0 / 6.0, 0.5, 1.0 / 3.0],
];

/// Drag and inertia of the water around one animal.
#[derive(Debug, Clone, Copy)]
pub struct Water {
    /// Slow-flow drag per unit length, across and along the body.
    creep: [f64; 2],
    /// Skin friction factor per unit width.
    skin: f64,
    crossflow: f64,
    pub(crate) added: f64,
}

impl Water {
    /// Drag per unit length on a link that moves sideways at `v`.
    pub(crate) fn sideways(&self, width: f64, v: f64) -> f64 {
        self.creep[0] * v + self.crossflow * width * v.abs() * v
    }

    /// How fast sideways drag, and lengthways drag, grow with speed. A light
    /// link with a wide fin stops within one step, so solvers must look ahead.
    pub(crate) fn slopes(&self, width: f64, sideways: f64, lengthways: f64) -> [f64; 2] {
        [
            self.creep[0] + 2.0 * self.crossflow * width * sideways.abs(),
            self.creep[1] + 1.5 * self.skin * width * lengthways.abs().sqrt(),
        ]
    }

    /// Drag per unit length on a link that slides along itself at `v`.
    pub(crate) fn lengthways(&self, width: f64, v: f64) -> f64 {
        self.creep[1] * v + self.skin * width * v.abs().sqrt() * v
    }

    /// Empty space, for tests of what a body can do without water.
    #[cfg(test)]
    pub(crate) fn none() -> Self {
        Self {
            creep: [0.0; 2],
            skin: 0.0,
            crossflow: 0.0,
            added: 0.0,
        }
    }

    /// `size` is body length relative to a 4 cm animal. Water is thicker to a
    /// smaller body. Below a tenth of size 1 the game's step is too coarse.
    pub fn around(size: f64) -> Self {
        let link = BODY_LENGTH * size / 3.0;
        let nu = VISCOSITY / (link * link);
        let slender = (6.0 / DIAMETER).ln();
        Self {
            creep: [
                4.0 * PI * DENSITY * nu / (slender + 0.5),
                2.0 * PI * DENSITY * nu / (slender - 0.5),
            ],
            skin: 0.5 * DENSITY * PI * DIAMETER * FRICTION * (nu / 3.0).sqrt(),
            crossflow: 0.5 * DENSITY * DIAMETER * CROSSFLOW,
            added: 1.0,
        }
    }
}

/// Hinge torque from a muscle told to pull with `effort`, whose sign picks the
/// side. Force fades as the muscle shortens and as it shortens faster.
fn pull(effort: f64, bend: f64, rate: f64) -> f64 {
    let side = effort.signum();
    let length = (1.0 - side * bend / FULL_BEND).clamp(0.0, 1.0);
    let speed = (1.0 - side * rate / FASTEST).clamp(0.0, STRETCH);
    effort * length * speed
}

/// Advance one body by the midpoint rule. `effort` holds both hinges at the
/// start and at the middle of the step. Returns work done and torque held.
/// The lab's simpler rule needs far smaller steps in this water.
pub fn step(body: &mut Swimmer, water: &Water, effort: [[f64; 2]; 2], dt: f64) -> [f64; 2] {
    let (a, _) = accelerate(body, water, effort[0]);
    let mut middle = *body;
    advance(&mut middle, a, body, dt / 2.0);
    let (a, [power, held]) = accelerate(&middle, water, effort[1]);
    advance(body, a, &middle, dt);
    body.work += power * dt;
    [power * dt, held * dt]
}

/// Apply an acceleration, and the speeds of `moving`, for `dt`.
fn advance(body: &mut Swimmer, a: [f64; 5], moving: &Swimmer, dt: f64) {
    body.x += moving.vx * dt;
    body.y += moving.vy * dt;
    for i in 0..3 {
        body.angles[i] += moving.omega[i] * dt;
        body.omega[i] += a[2 + i] * dt;
    }
    body.vx += a[0] * dt;
    body.vy += a[1] * dt;
}

/// Acceleration of position and angles, then muscle power and torque.
fn accelerate(body: &Swimmer, water: &Water, effort: [f64; 2]) -> ([f64; 5], [f64; 2]) {
    let len = body.lengths;
    let sc = body.angles.map(f64::sin_cos);
    let w = body.omega;
    let u = [body.vx, body.vy, w[0], w[1], w[2]];
    let mut mass = [[0.0; 5]; 5];
    let mut rhs = [0.0; 5];
    for i in 0..3 {
        let (s, c) = sc[i];
        let width = body.widths[i];
        // Rows of the map from generalized to link velocities, resolved along
        // and across this link, and the acceleration from turning links.
        let (mut along, mut across) = ([c, s, 0.0, 0.0, 0.0], [-s, c, 0.0, 0.0, 0.0]);
        let (mut turn_along, mut turn_across) = (0.0, 0.0);
        for j in 0..3 {
            let arm = MIDDLE[i][j] * len[j];
            let (sj, cj) = sc[j];
            let (cos, sin) = (c * cj + s * sj, c * sj - s * cj);
            along[2 + j] = -arm * sin;
            across[2 + j] = arm * cos;
            turn_along -= arm * cos * w[j] * w[j];
            turn_across -= arm * sin * w[j] * w[j];
        }
        let dot = |row: &[f64; 5]| row.iter().zip(&u).map(|(a, b)| a * b).sum::<f64>();
        let (vt, vn) = (dot(&along), dot(&across));

        let (mut normal, mut torque) = (0.0, 0.0);
        for (x, weight) in GAUSS {
            let v = vn + w[i] * x * len[i];
            let drag = -water.sideways(width, v);
            normal += drag * weight * len[i];
            torque += drag * weight * len[i] * x * len[i];
        }
        let mut tangent = -water.lengthways(width, vt) * len[i];
        // Water carried sideways with the link. It has inertia across the link
        // only, so turning or sliding a link also pushes on that water.
        let added = water.added * width * width * len[i];
        normal += added * w[i] * vt;
        tangent += added * w[i] * vn;
        torque -= added * vt * vn;

        normal -= (1.0 + added) * turn_across;
        tangent -= turn_along;
        for j in 0..5 {
            rhs[j] += along[j] * tangent + across[j] * normal;
            for k in 0..5 {
                mass[j][k] += along[j] * along[k] + (1.0 + added) * across[j] * across[k];
            }
        }
        rhs[2 + i] += torque;
        mass[2 + i][2 + i] += (1.0 + added) * len[i] * len[i] / 12.0;
    }

    let (mut power, mut held) = (0.0, 0.0);
    for i in 0..2 {
        let bend = body.angles[i + 1] - body.angles[i];
        let rate = w[i + 1] - w[i];
        let muscle = pull(effort[i], bend, rate);
        let stop = STOP * (bend - bend.clamp(-FULL_BEND, FULL_BEND));
        let moment = muscle - SPRING * body.stiffness[i] * bend - DAMPING * rate - stop;
        rhs[2 + i] -= moment;
        rhs[3 + i] += moment;
        power += (muscle * rate).abs();
        held += muscle.abs();
    }
    (solve(mass, rhs), [power, held])
}

/// Solve a symmetric positive definite system. The mass matrix is a sum of
/// squares plus positive rotary inertia, so no pivoting is needed.
fn solve(mut m: [[f64; 5]; 5], mut b: [f64; 5]) -> [f64; 5] {
    for i in 0..5 {
        for j in i + 1..5 {
            let f = m[j][i] / m[i][i];
            let row = m[i];
            for (a, b) in m[j].iter_mut().zip(row).skip(i) {
                *a -= f * b;
            }
            b[j] -= f * b[i];
        }
    }
    for i in (0..5).rev() {
        for j in i + 1..5 {
            b[i] -= m[i][j] * b[j];
        }
        b[i] /= m[i][i];
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, TAU};

    fn swim(mut body: Swimmer, size: f64, lag: f64, strength: f64, hz: f64, rate: u32) -> Swimmer {
        let water = Water::around(size);
        let dt = 1.0 / f64::from(rate);
        for k in 0..8 * rate {
            let effort = [0.0, 0.5].map(|half| {
                let phase = TAU * hz * (f64::from(k) + half) * dt;
                [phase.sin() * strength, (phase + lag).sin() * strength]
            });
            step(&mut body, &water, effort, dt);
        }
        body
    }

    fn uneven() -> Swimmer {
        Swimmer {
            lengths: [1.3, 0.8, 1.1],
            widths: [0.7, 1.4, 1.2],
            ..Swimmer::default()
        }
    }

    #[test]
    fn matches_an_independent_dense_model() {
        // experiments/reef/jointed/water.py prints these numbers.
        for (body, size, lag, strength, hz, x) in [
            (Swimmer::default(), 1.0, FRAC_PI_2, 60.0, 1.5, 5.510),
            (uneven(), 0.25, 1.0, 60.0, 1.5, 1.494),
            (Swimmer::default(), 1.0, 1.2, 100.0, 3.0, 6.487),
        ] {
            let fine = swim(body, size, lag, strength, hz, 960);
            assert!((fine.x - x).abs() < 0.002, "{} {x}", fine.x);
            let game = swim(body, size, lag, strength, hz, 120);
            assert!((game.x / x - 1.0).abs() < 0.02, "{} {x}", game.x);
        }
    }

    #[test]
    fn passive_water_only_removes_energy() {
        // With slack hinges the motion of body and carried water can only fall.
        let energy = |b: &Swimmer| {
            let rest = Water {
                creep: [0.0; 2],
                skin: 0.0,
                crossflow: 0.0,
                added: 1.0,
            };
            let sc = b.angles.map(f64::sin_cos);
            let mut sum = 0.0;
            for i in 0..3 {
                let (mut x, mut y) = (b.vx, b.vy);
                for j in 0..3 {
                    x -= MIDDLE[i][j] * b.lengths[j] * sc[j].0 * b.omega[j];
                    y += MIDDLE[i][j] * b.lengths[j] * sc[j].1 * b.omega[j];
                }
                let across = y * sc[i].1 - x * sc[i].0;
                let added = rest.added * b.widths[i] * b.widths[i] * b.lengths[i];
                sum += x * x + y * y + added * across * across;
                sum += (1.0 + added) * (b.lengths[i] * b.omega[i]).powi(2) / 12.0;
            }
            for i in 0..2 {
                sum += SPRING * b.stiffness[i] * (b.angles[i + 1] - b.angles[i]).powi(2);
            }
            sum / 2.0
        };
        let start = Swimmer {
            vx: 1.0,
            vy: -0.7,
            angles: [0.3, -0.2, 0.5],
            omega: [2.0, -1.0, 1.5],
            ..uneven()
        };
        for size in [0.25, 1.0, 3.0] {
            let water = Water::around(size);
            let mut body = start;
            let mut last = energy(&body);
            for _ in 0..2400 {
                step(&mut body, &water, [[0.0; 2]; 2], 1.0 / 240.0);
                let now = energy(&body);
                assert!(now <= last * (1.0 + 1e-6), "{size}: {last} to {now}");
                last = now;
            }
            assert!(last < 0.2 * energy(&start), "{size}: {last}");
        }
        // Without drag, a model with the right forces keeps its energy.
        let ideal = Water {
            creep: [0.0; 2],
            skin: 0.0,
            crossflow: 0.0,
            added: 1.0,
        };
        let mut body = start;
        // Equal turning rates and straight hinges give the joints no work to do.
        body.angles = [0.4; 3];
        body.omega = [1.5; 3];
        let first = energy(&body);
        for _ in 0..4800 {
            step(&mut body, &ideal, [[0.0; 2]; 2], 1.0 / 960.0);
        }
        assert!(energy(&body) <= first * (1.0 + 1e-6));
        assert_eq!(body.work, 0.0);
    }

    #[test]
    fn small_bodies_stop_sooner() {
        let glide = |size| {
            let mut body = Swimmer {
                vx: 3.0,
                ..Swimmer::default()
            };
            for _ in 0..1200 {
                step(&mut body, &Water::around(size), [[0.0; 2]; 2], 1.0 / 120.0);
            }
            body.x / 3.0
        };
        let [tiny, small, adult] = [0.1, 0.5, 3.0].map(glide);
        assert!(
            tiny < 0.2 * small && small < 0.6 * adult,
            "{tiny} {small} {adult}"
        );
    }

    #[test]
    fn a_muscle_weakens_as_it_shortens_or_hurries() {
        assert_eq!(pull(10.0, 0.0, 0.0), 10.0);
        assert_eq!(pull(-10.0, -0.5, 0.0), -5.0);
        assert_eq!(pull(10.0, FULL_BEND, 0.0), 0.0);
        assert_eq!(pull(10.0, 0.0, FASTEST), 0.0);
        assert_eq!(pull(10.0, -2.0, -9.0 * FASTEST), 13.0);
        assert_eq!(pull(0.0, 0.3, 1.0), 0.0);
    }
}
