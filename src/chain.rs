//! Water and muscle for a body with any number of links.
//!
//! The same forces as `stroke`, which knows three links of equal mass. Here a
//! link weighs what its volume weighs, and a hinge stands for the tissue
//! between two link centers. Cutting a body into more links therefore adds no
//! mass, muscle or stiffness. It only lets the body bend in more places. That
//! must hold before evolution may choose the number, or it would be choosing
//! a loophole.
//!
//! Limbs are rods with a blade, in pairs, hinged to the side of a link. They
//! weigh what they hold and obey the same laws of water, muscle and tissue as
//! the trunk, as branches of the chain. See `docs/research/body-plans.md`.
use crate::genome::{Limb, Link};
use crate::stroke::{DAMPING, FASTEST, FULL_BEND, GAUSS, SPRING, STOP, STRETCH, Water};

/// Most links one body may have. A limit of the computer, not of nature: the
/// cost of a step grows between the square and the cube of the number.
pub const MOST: usize = 24;
/// Unknowns of the longest body, and of the short ones that make up nearly the
/// whole ocean. Those take a copy of the solver with small tables.
const SIZE: usize = MOST + 2;
const SMALL: usize = 8;
/// Farthest a link may turn in one step, in radians.
const FARTHEST: f64 = 0.2;
/// How much finer that is for limbs.
const LIGHT: f64 = 2.0;
/// Turning, in radians per second, that only a failed step can produce.
const RUNAWAY: f64 = 600.0;
/// Farthest a limb reaches from straight out, in radians.
const REACH: f64 = 1.4;
/// Half the thickness of a link of width 1, in links.
const HALF: f64 = 0.15;

/// Muscle pull per area at every trunk hinge and at the left and right limb of
/// every link. The sign picks the side, or for limbs the direction: positive
/// moves them towards the head.
#[derive(Debug, Clone, Copy)]
pub struct Effort {
    pub hinge: [f64; MOST],
    pub limb: [[f64; 2]; MOST],
    /// Speed at which cilia on the left and right skin beat water backwards.
    /// `None` for bodies that never had any.
    pub cilia: Option<[f64; 2]>,
    /// Push and torque of water that the last link squeezes out behind it.
    pub jet: [f64; 2],
}

impl Effort {
    pub const NONE: Self = Self {
        hinge: [0.0; MOST],
        limb: [[0.0; 2]; MOST],
        cilia: None,
        jet: [0.0; 2],
    };
}

/// What does not change in a body: its links, tail first.
#[derive(Debug, Clone)]
struct Shape {
    count: usize,
    lengths: [f64; MOST],
    widths: [f64; MOST],
    /// Width with fins, which is what the water feels.
    spans: [f64; MOST],
    masses: [f64; MOST],
    /// Inherited stiffness of the tissue, relative to the average.
    stiffness: [f64; MOST],
    /// Middle of each link from the center of mass, as shares of the link vectors.
    middle: [[f64; MOST]; MOST],
    limbs: [Option<Limb>; MOST],
}

/// Position, angles and their speeds.
#[derive(Debug, Clone, Copy)]
pub struct Motion {
    /// Center of mass.
    pub at: [f64; 2],
    pub speed: [f64; 2],
    pub angles: [f64; MOST],
    pub omega: [f64; MOST],
    /// Angle of the left and right limb from straight out, positive to the head.
    pub limbs: [[f64; 2]; MOST],
    /// How fast the limbs turn, in the frame of the water like `omega`.
    pub swing: [[f64; 2]; MOST],
}

/// A chain of links. Lengths and widths as in `stroke`: a link of length 1 and
/// width 1 has mass 1.
#[derive(Debug, Clone)]
pub struct Chain {
    shape: Box<Shape>,
    pub now: Motion,
    pub work: f64,
}

impl Chain {
    /// A straight body at rest.
    pub fn new(links: &[Link]) -> Self {
        let masses: Vec<f64> = links.iter().map(Link::trunk).collect();
        Self::with_masses(links, &masses)
    }

    fn with_masses(links: &[Link], weights: &[f64]) -> Self {
        let count = links.len();
        assert!((1..=MOST).contains(&count));
        let mut shape = Shape {
            count,
            lengths: [0.0; MOST],
            widths: [0.0; MOST],
            spans: [0.0; MOST],
            masses: [0.0; MOST],
            stiffness: [0.0; MOST],
            middle: [[0.0; MOST]; MOST],
            limbs: [None; MOST],
        };
        for (i, link) in links.iter().enumerate() {
            shape.lengths[i] = link.length;
            shape.widths[i] = link.width;
            shape.spans[i] = link.width + link.fin;
            shape.stiffness[i] = link.stiffness;
            shape.masses[i] = weights[i];
            shape.limbs[i] = link.limb;
        }
        let total: f64 = weights.iter().sum();
        // Middle of link `i` from the tail tip, in link vectors.
        let from_tail = |i: usize, j: usize| match j.cmp(&i) {
            std::cmp::Ordering::Less => 1.0,
            std::cmp::Ordering::Equal => 0.5,
            std::cmp::Ordering::Greater => 0.0,
        };
        for j in 0..count {
            let center: f64 = (0..count)
                .map(|k| weights[k] / total * from_tail(k, j))
                .sum();
            for (i, row) in shape.middle[..count].iter_mut().enumerate() {
                row[j] = from_tail(i, j) - center;
            }
        }
        Self {
            shape: Box::new(shape),
            now: Motion {
                at: [0.0; 2],
                speed: [0.0; 2],
                angles: [0.0; MOST],
                omega: [0.0; MOST],
                limbs: std::array::from_fn(|i| {
                    let limb = links.get(i).and_then(|l| l.limb);
                    [limb.map_or(0.0, |l| l.rest); 2]
                }),
                swing: [[0.0; 2]; MOST],
            },
            work: 0.0,
        }
    }

    /// Tail tip, every hinge and mouth, from the center of mass.
    pub fn joints(&self) -> ([[f64; 2]; MOST + 1], usize) {
        self.joints_in(&self.now)
    }

    /// The same for another pose of this body.
    pub fn joints_in(&self, pose: &Motion) -> ([[f64; 2]; MOST + 1], usize) {
        let shape = &*self.shape;
        let mut points = [[0.0; 2]; MOST + 1];
        let last = shape.count - 1;
        let vector = |j: usize| {
            let (s, c) = pose.angles[j].sin_cos();
            [c * shape.lengths[j], s * shape.lengths[j]]
        };
        // From the middle of the last link to the mouth, then back to the tail.
        let mut at = [0.0; 2];
        for (j, share) in shape.middle[last][..shape.count].iter().enumerate() {
            let share = share + if j == last { 0.5 } else { 0.0 };
            at = std::array::from_fn(|k| at[k] + share * vector(j)[k]);
        }
        points[shape.count] = at;
        for j in (0..shape.count).rev() {
            at = std::array::from_fn(|k| at[k] - vector(j)[k]);
            points[j] = at;
        }
        (points, shape.count + 1)
    }

    pub fn count(&self) -> usize {
        self.shape.count
    }

    pub fn mass(&self) -> f64 {
        let limbs = self.shape.limbs.iter().flatten().map(Limb::volume);
        self.shape.masses[..self.count()].iter().sum::<f64>() + limbs.sum::<f64>()
    }

    pub fn length(&self) -> f64 {
        self.shape.lengths[..self.count()].iter().sum()
    }

    /// Advance by the midpoint rule. `effort` is muscle pull per area at each
    /// hinge, at the start and in the middle of the step. Its sign picks the
    /// side. Returns work done and torque held.
    pub fn step(&mut self, water: &Water, effort: [&Effort; 2], dt: f64) -> [f64; 2] {
        // A short link between two heavy ones can whip around, and limbs are
        // lighter than the trunk. They get finer steps for as long as they do,
        // or they would turn too far in one.
        let parts = (self.now.turning(self.count()) * dt / FARTHEST).ceil();
        let parts = parts.clamp(1.0, 16.0);
        let (start, work) = (self.now, self.work);
        for finer in [1.0, 8.0, 64.0] {
            let parts = parts * finer;
            let mut spent = [0.0; 2];
            for _ in 0..parts as usize {
                let [work, held] = self.part(water, effort, dt / parts);
                spent = [spent[0] + work, spent[1] + held];
            }
            if self.now.turning(self.count()) < RUNAWAY && self.now.at[0].is_finite() {
                return spent;
            }
            // No flesh moves like that. The step was too coarse.
            (self.now, self.work) = (start, work);
        }
        self.now.omega = [0.0; MOST];
        self.now.swing = [[0.0; 2]; MOST];
        [0.0; 2]
    }

    fn part(&mut self, water: &Water, effort: [&Effort; 2], dt: f64) -> [f64; 2] {
        if self.count() + 2 <= SMALL {
            self.part_sized::<SMALL>(water, effort, dt)
        } else {
            self.part_sized::<SIZE>(water, effort, dt)
        }
    }

    fn part_sized<const S: usize>(
        &mut self,
        water: &Water,
        effort: [&Effort; 2],
        dt: f64,
    ) -> [f64; 2] {
        let shape = &*self.shape;
        let (first, swing, _) = shape.accelerate::<S>(&self.now, water, effort[0], dt / 2.0);
        let mut middle = self.now;
        middle.advance(&first, &swing, &self.now, shape.count, dt / 2.0);
        let (second, swing, [power, held]) =
            shape.accelerate::<S>(&middle, water, effort[1], dt / 2.0);
        self.now.advance(&second, &swing, &middle, shape.count, dt);
        self.work += power * dt;
        [power * dt, held * dt]
    }
}

/// Which way the left and the right limb point.
const SIDES: [f64; 2] = [1.0, -1.0];

/// Angular acceleration of every limb.
type Swing = [[f64; 2]; MOST];

impl Motion {
    /// Fastest turn of any part, limbs counted `LIGHT` times. Never NaN.
    fn turning(&self, count: usize) -> f64 {
        let limbs = self.swing[..count].iter().flatten().map(|w| LIGHT * w);
        let all = self.omega[..count].iter().copied().chain(limbs);
        all.fold(0.0, |most, w| {
            if w.is_nan() {
                f64::INFINITY
            } else {
                most.max(w.abs())
            }
        })
    }

    fn advance(&mut self, a: &[f64], swing: &Swing, moving: &Self, count: usize, dt: f64) {
        for k in 0..2 {
            self.at[k] += moving.speed[k] * dt;
            self.speed[k] += a[k] * dt;
        }
        for i in 0..count {
            self.angles[i] += moving.omega[i] * dt;
            self.omega[i] += a[2 + i] * dt;
            for side in 0..2 {
                let rate = SIDES[side] * (moving.omega[i] - moving.swing[i][side]);
                self.limbs[i][side] += rate * dt;
                self.swing[i][side] += swing[i][side] * dt;
            }
        }
    }
}

impl Shape {
    /// Length, mean width, and their ratio, of the tissue one hinge stands for.
    fn hinge(&self, i: usize) -> [f64; 3] {
        let length = 0.5 * (self.lengths[i] + self.lengths[i + 1]);
        let width = 0.5 * (self.widths[i] + self.widths[i + 1]);
        [length, width, length / width]
    }

    /// Acceleration, then muscle power and torque. Hinges are solved as they
    /// will be `ahead` seconds from now. Short links are stiff and light, and
    /// a rule that looks only at the present would make them shake apart.
    fn accelerate<const S: usize>(
        &self,
        now: &Motion,
        water: &Water,
        effort: &Effort,
        ahead: f64,
    ) -> ([f64; S], Swing, [f64; 2]) {
        let n = self.count;
        let size = n + 2;
        let mut turned = [(0.0, 1.0); S];
        for (turned, angle) in turned.iter_mut().zip(&now.angles[..n]) {
            *turned = angle.sin_cos();
        }
        let mut mass = [[0.0; S]; S];
        let mut force = [0.0; S];
        let mut swing = [[0.0; 2]; MOST];
        // Only bodies with limbs pay for this table.
        let limbed = self.limbs[..n].iter().any(Option::is_some);
        let mut joined = limbed.then_some([[[0.0; S]; 2]; MOST]);
        let (mut power, mut held) = (0.0, 0.0);
        for i in 0..n {
            let (s, c) = turned[i];
            let (length, width) = (self.lengths[i], self.spans[i]);
            let (mut along, mut across) = ([0.0; S], [0.0; S]);
            [along[0], along[1]] = [c, s];
            [across[0], across[1]] = [-s, c];
            let (mut turn_along, mut turn_across) = (0.0, 0.0);
            let mut vt = c * now.speed[0] + s * now.speed[1];
            let mut vn = c * now.speed[1] - s * now.speed[0];
            for j in 0..n {
                let arm = self.middle[i][j] * self.lengths[j];
                let (sj, cj) = turned[j];
                let (cos, sin) = (c * cj + s * sj, c * sj - s * cj);
                let w = now.omega[j];
                along[2 + j] = -arm * sin;
                across[2 + j] = arm * cos;
                vt -= arm * sin * w;
                vn += arm * cos * w;
                turn_along -= arm * cos * w * w;
                turn_across -= arm * sin * w * w;
            }
            let spin = now.omega[i];
            let own = self.masses[i];
            let carried = water.added * width * width * length;
            let part = Part {
                along,
                across,
                turn: [turn_along, turn_across],
                speed: [vt, vn],
                spin,
                length,
                own,
                carried,
            };
            let mut load = part.load(water, width, |_| width, ahead);
            if let Some(beat) = effort.cilia {
                // Skin drags on the water next to it, and cilia make that water
                // slide. So a body can swim about as fast as they beat, at any
                // size, and turns when one side beats faster.
                load.tangent += water.lengthways(width, vt) * length;
                for side in 0..2 {
                    let arm = SIDES[side] * HALF * self.widths[i];
                    let slip = vt - arm * spin - beat[side];
                    let drag = -0.5 * water.lengthways(width, slip) * length;
                    load.tangent += drag;
                    load.torque -= arm * drag;
                }
            }
            if i == 0 {
                load.tangent += effort.jet[0];
                load.torque += effort.jet[1];
            }
            part.add(&load, &mut mass, &mut force, size);
            force[2 + i] += load.torque;
            mass[2 + i][2 + i] += (load.heavy + load.grip) * length * length / 12.0;

            let Some(limb) = &self.limbs[i] else {
                continue;
            };
            for side in 0..2 {
                let (sign, angle) = (SIDES[side], now.limbs[i][side]);
                // Direction of the limb in the frame of its link.
                let (cos, sin) = (angle.sin(), sign * angle.cos());
                let root = sign * HALF * self.widths[i];
                let half = 0.5 * limb.length;
                let turning = now.swing[i][side];
                let frame = |t: f64, n: f64| [cos * t + sin * n, cos * n - sin * t];
                let mut part = Part {
                    along: [0.0; S],
                    across: [0.0; S],
                    turn: frame(turn_along, turn_across - root * spin * spin),
                    speed: frame(vt - root * spin, vn),
                    spin: turning,
                    length: limb.length,
                    own: 0.5 * limb.volume(),
                    carried: water.added
                        * (limb.width + limb.blade * (1.0 - 0.5 * limb.give)).powi(2)
                        * limb.length,
                };
                part.turn[0] -= half * turning * turning;
                part.speed[1] += half * turning;
                for j in 0..size {
                    let lever = if j == 2 + i { root } else { 0.0 };
                    [part.along[j], part.across[j]] = frame(along[j] - lever, across[j]);
                }
                let full = limb.width + limb.blade;
                // The blade folds when it moves towards the head.
                let span = |v: f64| {
                    full - if sign * v < 0.0 {
                        limb.blade * limb.give
                    } else {
                        0.0
                    }
                };
                let load = part.load(water, full, span, ahead);
                part.add(&load, &mut mass, &mut force, size);

                // The limb's own turn, linked to the rest by its middle and hinge.
                let weight = load.heavy + load.grip;
                let mut turn = weight * limb.length * limb.length / 3.0;
                let mut push = load.normal * half + load.torque;
                let mut link = part.across.map(|a| weight * half * a);
                let bend = angle - limb.rest;
                let hinge = Hinge::new(
                    [limb.length, limb.width, limb.stiffness],
                    effort.limb[i][side],
                    [bend, sign * (spin - turning)],
                    angle - angle.clamp(-REACH, REACH),
                    ahead,
                );
                turn += hinge.soon;
                mass[2 + i][2 + i] += hinge.soon;
                link[2 + i] -= hinge.soon;
                push -= sign * hinge.moment;
                force[2 + i] += sign * hinge.moment;
                power += hinge.power;
                held += hinge.held;
                // Solve for it here, which leaves the system as small as it was.
                for j in 0..size {
                    let share = link[j] / turn;
                    force[j] -= share * push;
                    for k in j..size {
                        mass[j][k] -= share * link[k];
                    }
                }
                swing[i][side] = push / turn;
                if let Some(joined) = &mut joined {
                    joined[i][side] = link.map(|l| l / turn);
                }
            }
        }

        let effort = &effort.hinge;
        for i in 0..n.saturating_sub(1) {
            let [length, width, slender] = self.hinge(i);
            let bend = now.angles[i + 1] - now.angles[i];
            let rate = now.omega[i + 1] - now.omega[i];
            let limit = FULL_BEND * slender;
            let Hinge {
                moment,
                soon,
                power: work,
                held: pull,
            } = Hinge::new(
                [length, width, self.stiffness[i]],
                effort[i],
                [bend, rate],
                bend - bend.clamp(-limit, limit),
                ahead,
            );
            mass[2 + i][2 + i] += soon;
            mass[3 + i][3 + i] += soon;
            mass[2 + i][3 + i] -= soon;
            force[2 + i] -= moment;
            force[3 + i] += moment;
            power += work;
            held += pull;
        }
        solve(&mut mass, &mut force, size);
        for (swing, joined) in swing[..n].iter_mut().zip(joined.iter().flatten()) {
            for (rate, joined) in swing.iter_mut().zip(joined) {
                *rate -= (0..size).map(|j| joined[j] * force[j]).sum::<f64>();
            }
        }
        (force, swing, [power, held])
    }
}

/// A rod in the water, link or limb: how its middle moves with the body.
struct Part<const S: usize> {
    /// Share of each unknown in its motion along and across itself.
    along: [f64; S],
    across: [f64; S],
    /// Acceleration that comes from turning alone.
    turn: [f64; 2],
    speed: [f64; 2],
    spin: f64,
    length: f64,
    own: f64,
    /// Water that moves along when it goes sideways.
    carried: f64,
}

/// Forces on a part, and its mass with drag that has to be taken ahead of time.
struct Load {
    tangent: f64,
    normal: f64,
    torque: f64,
    heavy: f64,
    grip: f64,
    slide: f64,
}

impl<const S: usize> Part<S> {
    /// `width` is what the water feels, `span` the same for a given speed.
    fn load(&self, water: &Water, width: f64, span: impl Fn(f64) -> f64, ahead: f64) -> Load {
        let ([vt, vn], spin, length) = (self.speed, self.spin, self.length);
        let (mut normal, mut torque) = (0.0, 0.0);
        for (x, weight) in GAUSS {
            let v = vn + spin * x * length;
            let drag = -water.sideways(span(v), v);
            normal += drag * weight * length;
            torque += drag * weight * length * x * length;
        }
        let mut tangent = -water.lengthways(width, vt) * length;
        normal += self.carried * spin * vt;
        tangent += self.carried * spin * vn;
        torque -= self.carried * vt * vn;

        let heavy = self.own + self.carried;
        // Drag that would stop a light part within a step has to be taken
        // as it will be `ahead` seconds from now. Zero for most bodies.
        let [grip, slide] = water.slopes(width, vn.abs() + spin.abs() * length / 2.0, vt);
        Load {
            tangent: tangent - self.own * self.turn[0],
            normal: normal - heavy * self.turn[1],
            torque,
            heavy,
            grip: (grip * length * ahead - 0.5 * heavy).max(0.0),
            slide: (slide * length * ahead - 0.5 * self.own).max(0.0),
        }
    }

    fn add(&self, load: &Load, mass: &mut [[f64; S]; S], force: &mut [f64; S], size: usize) {
        let (own, heavy) = (self.own + load.slide, load.heavy + load.grip);
        for j in 0..size {
            force[j] += self.along[j] * load.tangent + self.across[j] * load.normal;
            let (a, b) = (own * self.along[j], heavy * self.across[j]);
            // Symmetric, and the solver reads only this half.
            for k in j..size {
                mass[j][k] += a * self.along[k] + b * self.across[k];
            }
        }
    }
}

/// Muscle and tissue between two parts.
struct Hinge {
    /// Torque that opens the bend.
    moment: f64,
    /// Resistance to a faster bend, now and within the step.
    soon: f64,
    power: f64,
    held: f64,
}

impl Hinge {
    /// `beyond` is how far the hinge is past its stop.
    fn new(
        [length, width, stiffness]: [f64; 3],
        effort: f64,
        [bend, rate]: [f64; 2],
        beyond: f64,
        ahead: f64,
    ) -> Self {
        let slender = length / width;
        // Muscle pulls with its cross-section on an arm of half a width,
        // and shortens by bend times that arm over the length it spans.
        let side = effort.signum();
        let short = (1.0 - side * bend / (FULL_BEND * slender)).clamp(0.0, 1.0);
        let quick = (1.0 - side * rate / (FASTEST * slender)).clamp(0.0, STRETCH);
        let muscle = effort * width.powi(3) * short * quick;
        // A beam's stiffness: width to the fourth over length.
        let beam = stiffness * width.powi(4) / length;
        let spring = beam * (SPRING + if beyond == 0.0 { 0.0 } else { STOP });
        // How much a faster bend slows the hinge, muscle included.
        let mut damping = DAMPING * beam;
        if quick > 0.0 && quick < STRETCH {
            damping += effort.abs() * width.powi(3) * short / (FASTEST * slender);
        }
        Self {
            moment: muscle
                - SPRING * beam * bend
                - STOP * beam * beyond
                - DAMPING * beam * rate
                - spring * ahead * rate,
            soon: ahead * (damping + ahead * spring),
            power: (muscle * rate).abs(),
            held: muscle.abs(),
        }
    }
}

/// Solve a symmetric positive definite system in place, from the upper half.
fn solve<const S: usize>(m: &mut [[f64; S]; S], b: &mut [f64; S], size: usize) {
    for i in 0..size {
        let row = m[i];
        for j in i + 1..size {
            let f = row[j] / row[i];
            for k in j..size {
                m[j][k] -= f * row[k];
            }
            b[j] -= f * b[i];
        }
    }
    for i in (0..size).rev() {
        for j in i + 1..size {
            b[i] -= m[i][j] * b[j];
        }
        b[i] /= m[i][i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::Swimmer;
    use std::f64::consts::TAU;

    /// Swim with a wave of muscle pull that runs from head to tail. `waves` is
    /// how much of a wavelength fits the body.
    fn swim(body: &mut Chain, waves: f64, pull: f64, hz: f64, rate: u32, seconds: u32) {
        let water = Water::around(1.0);
        let dt = 1.0 / f64::from(rate);
        let total = body.length();
        let mut place = [0.0; MOST];
        let mut here = 0.0;
        for i in 0..body.count() - 1 {
            here += body.shape.lengths[i];
            place[i] = here / total;
        }
        for k in 0..seconds * rate {
            let effort = [0.0, 0.5].map(|half| {
                let phase = TAU * hz * (f64::from(k) + half) * dt;
                Effort {
                    hinge: place.map(|p| (phase + TAU * waves * p).sin() * pull),
                    ..Effort::NONE
                }
            });
            body.step(&water, [&effort[0], &effort[1]], dt);
        }
    }

    fn link(length: f64, width: f64) -> Link {
        Link {
            length,
            width,
            fin: 0.0,
            stiffness: 1.0,
            strength: 0.0,
            lag: 0.0,
            limb: None,
        }
    }

    fn cut(length: f64, width: f64, count: usize) -> Chain {
        Chain::new(&vec![link(length / count as f64, width); count])
    }

    #[test]
    fn three_equal_links_move_as_before() {
        let start = Swimmer {
            angles: [0.3, -0.2, 0.5],
            omega: [2.0, -1.0, 1.5],
            vx: 1.0,
            vy: -0.7,
            ..Swimmer::default()
        };
        let mut old = start;
        let mut new = Chain::with_masses(&[link(1.0, 1.0); 3], &[1.0; 3]);
        new.now.angles[..3].copy_from_slice(&start.angles);
        new.now.omega[..3].copy_from_slice(&start.omega);
        new.now.speed = [start.vx, start.vy];
        let water = Water::around(1.0);
        let dt = 1.0 / 7680.0;
        for k in 0..8 * 7680 {
            let effort = [0.0, 0.5].map(|half| {
                let phase = TAU * 1.5 * (f64::from(k) + half) * dt;
                [phase.sin() * 60.0, (phase + 1.0).sin() * 60.0]
            });
            crate::stroke::step(&mut old, &water, effort, dt);
            let same = effort.map(|e| {
                let mut all = Effort::NONE;
                all.hinge[..2].copy_from_slice(&e);
                all
            });
            new.step(&water, [&same[0], &same[1]], dt);
        }
        // The two rules look at hinges at different moments, so they agree
        // only as the step shrinks.
        let way = old.x.hypot(old.y);
        let gap = (old.x - new.now.at[0]).hypot(old.y - new.now.at[1]);
        assert!(gap < 0.005 * way, "{gap} of {way}");
        assert!((old.work / new.work - 1.0).abs() < 0.005);
    }

    /// The heart of the matter: cutting the same animal finer changes neither
    /// its weight nor, once the links are short enough, how it swims.
    #[test]
    fn more_cuts_are_not_more_animal() {
        let run = |count| {
            let mut body = cut(4.0, 1.0, count);
            assert!((body.mass() - 4.0).abs() < 1e-9);
            swim(&mut body, 0.8, 40.0, 1.5, 1920, 4);
            (body.now.at[0].hypot(body.now.at[1]), body.work)
        };
        let runs = [6, 12, 24].map(run);
        println!("{runs:?}");
        let [some, many, most] = runs;
        assert!(most.0 > 1.0, "it must swim: {}", most.0);
        // Each doubling matters less than the one before.
        let gap = |a: (f64, f64), b: (f64, f64)| (a.0 / b.0 - 1.0).abs();
        assert!(gap(many, most) < 0.5 * gap(some, many) + 0.02, "{runs:?}");
        assert!(gap(many, most) < 0.12, "{runs:?}");
        assert!((many.1 / most.1 - 1.0).abs() < 0.05, "{runs:?}");
    }

    /// The game steps 120 times a second. No body may shake apart at that.
    #[test]
    fn every_body_stays_whole_at_the_speed_of_the_game() {
        for count in [2, 3, 6, 12, MOST] {
            for (length, width) in [(2.0, 1.4), (3.0, 1.0), (6.0, 0.7), (9.0, 0.6)] {
                let run = |rate| {
                    let mut body = cut(length, width, count);
                    swim(&mut body, 1.0, 200.0, 4.0, rate, 4);
                    body.now.at[0].hypot(body.now.at[1]) / 4.0
                };
                let speed = run(120);
                assert!(speed < 12.0, "{count} links, {length} by {width}: {speed}");
            }
        }
    }

    /// Fins grip the water without weighing much, and joints meet the center
    /// of mass where the weights say.
    #[test]
    fn fins_grip_and_joints_balance() {
        let mut finned = [link(1.0, 0.6); 3];
        for link in &mut finned {
            link.fin = 0.8;
        }
        let plain = Chain::new(&[link(1.0, 0.6); 3]);
        let mut chain = Chain::new(&finned);
        assert!(chain.mass() < 1.3 * plain.mass());
        chain.now.angles[..3].copy_from_slice(&[0.3, -0.5, 1.1]);
        let (points, count) = chain.joints();
        assert_eq!(count, 4);
        let mut center = [0.0; 2];
        for (i, m) in chain.shape.masses[..3].iter().enumerate() {
            for k in 0..2 {
                center[k] += m * 0.5 * (points[i][k] + points[i + 1][k]);
            }
        }
        assert!(center.iter().all(|c| c.abs() < 1e-9), "{center:?}");
    }

    /// Where fins pay, for the research note: each at its best rhythm.
    #[test]
    #[ignore = "measurement"]
    fn fin_survey() {
        println!("fin,none,tail,middle,head,all");
        for size in [0.2, 0.4, 0.8, 1.5] {
            let best = [vec![], vec![0], vec![3], vec![5], (0..6).collect()].map(|on| {
                let mut links = [link(0.5, 0.7); 6];
                for i in on {
                    links[i].fin = size;
                }
                let mut top = [0.0f64; 2];
                for waves in [0.5, 0.75, 1.0] {
                    for pull in [20.0, 60.0, 120.0] {
                        for hz in [1.0, 2.0, 3.0] {
                            let mut body = Chain::new(&links);
                            swim(&mut body, waves, pull, hz, 240, 5);
                            let way = body.now.at[0].hypot(body.now.at[1]);
                            top[0] = top[0].max(way / 5.0);
                            top[1] = top[1].max(way * way / body.work);
                        }
                    }
                }
                top.map(|v| (v * 1000.0).round() / 1000.0)
            });
            println!("{size},{best:?}");
        }
    }

    fn oar() -> Limb {
        Limb {
            length: 0.6,
            width: 0.4,
            blade: 1.0,
            stiffness: 1.0,
            strength: 120.0,
            lag: [0.0; 2],
            rest: 0.0,
            give: 0.8,
        }
    }

    /// Row a stiff body with one pair of limbs on its middle link.
    fn row(limb: Limb, sides: [f64; 2], hz: f64, rate: u32, seconds: u32) -> Chain {
        let mut links = [link(1.0, 1.0); 3];
        links[1].limb = Some(limb);
        let mut body = Chain::new(&links);
        let water = Water::around(1.0);
        let dt = 1.0 / f64::from(rate);
        for k in 0..seconds * rate {
            let effort = [0.0, 0.5].map(|half| {
                let phase = TAU * hz * (f64::from(k) + half) * dt;
                let mut all = Effort::NONE;
                all.limb[1] = sides.map(|s| s * limb.strength * phase.sin());
                all
            });
            body.step(&water, [&effort[0], &effort[1]], dt);
        }
        body
    }

    /// Every rod of the body: mass, middle, angle and length.
    fn rods(body: &Chain) -> Vec<(f64, [f64; 2], f64, f64)> {
        let shape = &body.shape;
        let (points, _) = body.joints();
        let mut all = Vec::new();
        for i in 0..body.count() {
            let middle: [f64; 2] =
                std::array::from_fn(|k| body.now.at[k] + 0.5 * (points[i][k] + points[i + 1][k]));
            let turned = body.now.angles[i];
            all.push((shape.masses[i], middle, turned, shape.lengths[i]));
            let Some(limb) = &shape.limbs[i] else {
                continue;
            };
            let (s, c) = turned.sin_cos();
            for side in 0..2 {
                let sign = SIDES[side];
                let angle = turned + sign * (TAU / 4.0 - body.now.limbs[i][side]);
                let root = sign * HALF * shape.widths[i];
                let half = 0.5 * limb.length;
                let at = [
                    middle[0] - s * root + half * angle.cos(),
                    middle[1] + c * root + half * angle.sin(),
                ];
                all.push((0.5 * limb.volume(), at, angle, limb.length));
            }
        }
        all
    }

    /// Without water, muscles cannot move or turn the animal as a whole. The
    /// momentum here comes from positions alone and knows nothing of the solver.
    #[test]
    fn muscles_push_on_nothing_in_empty_space() {
        let mut links = [
            link(1.0, 0.9),
            link(0.6, 0.7),
            link(1.2, 1.0),
            link(0.8, 0.8),
        ];
        links[1].limb = Some(oar());
        links[2].limb = Some(Limb {
            rest: 0.5,
            width: 0.7,
            ..oar()
        });
        let mut body = Chain::new(&links);
        let dt = 1.0 / 20_000.0;
        let mut most = 0.0f64;
        for k in 0..20_000 {
            let phase = TAU * 2.0 * f64::from(k) * dt;
            let mut effort = Effort::NONE;
            for i in 0..4 {
                effort.hinge[i] = 60.0 * (phase + i as f64).sin();
                effort.limb[i] = [90.0 * phase.sin(), 50.0 * (phase + 1.0).sin()];
            }
            let before = rods(&body);
            body.step(&Water::none(), [&effort; 2], dt);
            let (mut push, mut turn, mut size) = ([0.0; 2], 0.0, 0.0);
            for (a, b) in before.iter().zip(rods(&body)) {
                let v: [f64; 2] = std::array::from_fn(|k| (b.1[k] - a.1[k]) / dt);
                let mid: [f64; 2] = std::array::from_fn(|k| 0.5 * (b.1[k] + a.1[k]));
                push = [push[0] + a.0 * v[0], push[1] + a.0 * v[1]];
                turn += a.0 * (mid[0] * v[1] - mid[1] * v[0]);
                turn += a.0 * a.3 * a.3 / 12.0 * (b.2 - a.2) / dt;
                size += a.0 * v[0].hypot(v[1]);
            }
            most = most.max(size);
            let off = push[0].abs().max(push[1].abs()).max(turn.abs());
            assert!(off < 2e-3 * most.max(1.0), "{k}: {push:?} {turn} {size}");
        }
        assert!(most > 1.0, "{most}");
    }

    /// Short bodies use small tables. That may change the speed, not the swim.
    #[test]
    fn both_solver_sizes_agree() {
        let mut links = vec![link(1.0, 0.9); SMALL - 2];
        links[1].limb = Some(oar());
        let mut small = Chain::new(&links);
        let mut large = Chain::new(&links);
        let water = Water::around(1.0);
        for k in 0..600 {
            let phase = f64::from(k) * 0.1;
            let mut effort = Effort::NONE;
            for i in 0..links.len() {
                effort.hinge[i] = 40.0 * (phase + i as f64).sin();
                effort.limb[i] = [60.0 * phase.sin(), 30.0 * phase.cos()];
            }
            let a = small.part_sized::<SMALL>(&water, [&effort; 2], 1.0 / 240.0);
            let b = large.part_sized::<SIZE>(&water, [&effort; 2], 1.0 / 240.0);
            assert_eq!(a, b, "{k}");
        }
        assert_eq!(small.now.at, large.now.at);
        assert_eq!(small.now.angles, large.now.angles);
        assert_eq!(small.now.limbs, large.now.limbs);
        assert!(small.now.at[0].hypot(small.now.at[1]) > 0.01);
    }

    /// Blades that fold on the way forward row ahead. The mirror image of the
    /// same limb rows backwards, equal sides go straight, and one side turns.
    #[test]
    fn limbs_row_and_steer() {
        let ahead = row(oar(), [1.0; 2], 2.0, 480, 6);
        assert!(ahead.now.at[0] > 1.0, "{:?}", ahead.now.at);
        assert!(ahead.now.at[1].abs() < 1e-6 && ahead.work > 0.0);
        // Without folding, there and back cancel almost completely.
        let stiff = row(Limb { give: 0.0, ..oar() }, [1.0; 2], 2.0, 480, 6);
        assert!(stiff.now.at[0].abs() < 0.2 * ahead.now.at[0]);
        let [left, right] = [[1.0, 0.0], [0.0, 1.0]].map(|s| row(oar(), s, 2.0, 480, 6));
        assert!(left.now.angles[1] < -0.2, "{}", left.now.angles[1]);
        assert!((left.now.angles[1] + right.now.angles[1]).abs() < 1e-6);
    }

    /// Nothing gets pushed for free: idle limbs only brake, and the step of the
    /// game gives what fine steps give.
    #[test]
    fn limbs_brake_when_idle_and_settle_with_finer_steps() {
        let glide = |limb| {
            let mut links = [link(1.0, 1.0); 3];
            links[1].limb = limb;
            let mut body = Chain::new(&links);
            body.now.speed = [1.0, 0.3];
            for _ in 0..240 {
                body.step(&Water::around(1.0), [&Effort::NONE; 2], 1.0 / 120.0);
            }
            assert!(body.work == 0.0);
            body.now.at[0]
        };
        let (free, held) = (glide(None), glide(Some(oar())));
        assert!(held < 0.95 * free && held > 0.0, "{held} {free}");
        let [coarse, fine] = [120, 1920].map(|rate| row(oar(), [1.0; 2], 2.0, rate, 6));
        let ratio = coarse.now.at[0] / fine.now.at[0];
        assert!((ratio - 1.0).abs() < 0.1, "{ratio}");
        assert!((coarse.work / fine.work - 1.0).abs() < 0.1);
    }

    #[test]
    fn limp_bodies_only_slow_down() {
        for count in [1, 2, 5, 12, MOST] {
            let mut body = cut(count as f64 * 0.8, 0.9, count);
            body.now.speed = [1.0, -0.7];
            for i in 0..count {
                body.now.angles[i] = 0.3 * (i as f64).sin();
                body.now.omega[i] = (i as f64 * 1.7).cos();
            }
            let water = Water::around(1.0);
            let still = Effort::NONE;
            for _ in 0..2400 {
                body.step(&water, [&still, &still], 1.0 / 240.0);
            }
            let left = body.now.speed[0].hypot(body.now.speed[1]);
            assert!(left < 0.6 && body.work == 0.0, "{count}: {left}");
            assert!(body.now.omega.iter().all(|w| w.abs() < 0.2), "{count}");
        }
    }

    /// Speed, cost and time of different bodies, for the research note.
    #[test]
    #[ignore = "measurement"]
    fn chain_survey() {
        use rayon::prelude::*;
        println!("shape,links,rate,speed,work_per_mass_and_length,us_per_tick");
        for (shape, length, width) in [("fish", 3.0, 1.0), ("eel", 6.0, 0.7), ("snake", 9.0, 0.6)] {
            for count in [2, 3, 4, 6, 9, 12, 18, 24] {
                for rate in [120, 960] {
                    // The best of many rhythms, as evolution could find.
                    let best = [0.25, 0.5, 0.75, 1.0, 1.25]
                        .into_par_iter()
                        .flat_map_iter(|w| [20.0, 60.0, 120.0].map(|p| (w, p)))
                        .flat_map_iter(|(w, p)| [1.0, 2.0, 3.0].map(|f| (w, p, f)))
                        .map(|(waves, pull, hz)| {
                            let mut body = cut(length, width, count);
                            swim(&mut body, waves, pull, hz, rate, 4);
                            let way = body.now.at[0].hypot(body.now.at[1]);
                            (way / 4.0, body.work / body.mass() / way, waves, pull, hz)
                        })
                        .filter(|b| b.0.is_finite() && b.0 < 100.0)
                        .max_by(|a, b| a.0.total_cmp(&b.0));
                    let start = std::time::Instant::now();
                    swim(&mut cut(length, width, count), 0.5, 40.0, 2.0, 120, 10);
                    let cost = start.elapsed().as_secs_f64() * 1e6 / 600.0;
                    println!("{shape},{count},{rate},{best:.2?},{cost:.2}");
                }
            }
        }
    }
}
