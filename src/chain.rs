//! Water and muscle for a body with any number of links.
//!
//! The same forces as `stroke`, which knows three links of equal mass. Here a
//! link weighs what its volume weighs, and a hinge stands for the tissue
//! between two link centers. Cutting a body into more links therefore adds no
//! mass, muscle or stiffness. It only lets the body bend in more places. That
//! must hold before evolution may choose the number, or it would be choosing
//! a loophole. Not used by the game yet. See `docs/research/body-plans.md`.
use crate::genome::Link;
use crate::stroke::{DAMPING, FASTEST, FULL_BEND, GAUSS, SPRING, STOP, STRETCH, Water};

/// Most links one body may have. A limit of the computer, not of nature: the
/// cost of a step grows between the square and the cube of the number.
pub const MOST: usize = 24;
const SIZE: usize = MOST + 2;
/// Farthest a link may turn in one step, in radians.
const FARTHEST: f64 = 0.2;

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
}

/// Position, angles and their speeds.
#[derive(Debug, Clone, Copy)]
pub struct Motion {
    /// Center of mass.
    pub at: [f64; 2],
    pub speed: [f64; 2],
    pub angles: [f64; MOST],
    pub omega: [f64; MOST],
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
        let masses: Vec<f64> = links.iter().map(Link::volume).collect();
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
        };
        for (i, link) in links.iter().enumerate() {
            shape.lengths[i] = link.length;
            shape.widths[i] = link.width;
            shape.spans[i] = link.width + link.fin;
            shape.stiffness[i] = link.stiffness;
            shape.masses[i] = weights[i];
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
        self.shape.masses[..self.count()].iter().sum()
    }

    pub fn length(&self) -> f64 {
        self.shape.lengths[..self.count()].iter().sum()
    }

    /// Advance by the midpoint rule. `effort` is muscle pull per area at each
    /// hinge, at the start and in the middle of the step. Its sign picks the
    /// side. Returns work done and torque held.
    pub fn step(&mut self, water: &Water, effort: [&[f64]; 2], dt: f64) -> [f64; 2] {
        // A short link between two heavy ones can whip around. It gets finer
        // steps for as long as it does, or it would turn too far in one.
        let turning = self.now.omega[..self.count()]
            .iter()
            .fold(0.0f64, |most, w| most.max(w.abs()));
        let parts = (turning * dt / FARTHEST).ceil().clamp(1.0, 16.0);
        let mut spent = [0.0; 2];
        for _ in 0..parts as usize {
            let [work, held] = self.part(water, effort, dt / parts);
            spent = [spent[0] + work, spent[1] + held];
        }
        spent
    }

    fn part(&mut self, water: &Water, effort: [&[f64]; 2], dt: f64) -> [f64; 2] {
        let shape = &*self.shape;
        let (first, _) = shape.accelerate(&self.now, water, effort[0], dt / 2.0);
        let mut middle = self.now;
        middle.advance(&first, &self.now, shape.count, dt / 2.0);
        let (second, [power, held]) = shape.accelerate(&middle, water, effort[1], dt / 2.0);
        self.now.advance(&second, &middle, shape.count, dt);
        self.work += power * dt;
        [power * dt, held * dt]
    }
}

impl Motion {
    fn advance(&mut self, a: &[f64; SIZE], moving: &Self, count: usize, dt: f64) {
        for k in 0..2 {
            self.at[k] += moving.speed[k] * dt;
            self.speed[k] += a[k] * dt;
        }
        for i in 0..count {
            self.angles[i] += moving.omega[i] * dt;
            self.omega[i] += a[2 + i] * dt;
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
    fn accelerate(
        &self,
        now: &Motion,
        water: &Water,
        effort: &[f64],
        ahead: f64,
    ) -> ([f64; SIZE], [f64; 2]) {
        let n = self.count;
        let size = n + 2;
        let turned: [(f64, f64); MOST] = now.angles.map(f64::sin_cos);
        let mut mass = [[0.0; SIZE]; SIZE];
        let mut force = [0.0; SIZE];
        for i in 0..n {
            let (s, c) = turned[i];
            let (length, width) = (self.lengths[i], self.spans[i]);
            let (mut along, mut across) = ([0.0; SIZE], [0.0; SIZE]);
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
            let (mut normal, mut torque) = (0.0, 0.0);
            for (x, weight) in GAUSS {
                let v = vn + spin * x * length;
                let drag = -water.sideways(width, v);
                normal += drag * weight * length;
                torque += drag * weight * length * x * length;
            }
            let mut tangent = -water.lengthways(width, vt) * length;
            let carried = water.added * width * width * length;
            normal += carried * spin * vt;
            tangent += carried * spin * vn;
            torque -= carried * vt * vn;

            let own = self.masses[i];
            let heavy = own + carried;
            // Drag that would stop a light link within a step has to be taken
            // as it will be `ahead` seconds from now. Zero for most bodies.
            let [grip, slide] = water.slopes(width, vn.abs() + spin.abs() * length / 2.0, vt);
            let grip = (grip * length * ahead - 0.5 * heavy).max(0.0);
            let slide = (slide * length * ahead - 0.5 * own).max(0.0);
            normal -= heavy * turn_across;
            tangent -= own * turn_along;
            for j in 0..size {
                force[j] += along[j] * tangent + across[j] * normal;
                let (a, b) = ((own + slide) * along[j], (heavy + grip) * across[j]);
                // Symmetric, and the solver reads only this half.
                for k in j..size {
                    mass[j][k] += a * along[k] + b * across[k];
                }
            }
            force[2 + i] += torque;
            mass[2 + i][2 + i] += (heavy + grip) * length * length / 12.0;
        }

        let (mut power, mut held) = (0.0, 0.0);
        for i in 0..n.saturating_sub(1) {
            let [length, width, slender] = self.hinge(i);
            let bend = now.angles[i + 1] - now.angles[i];
            let rate = now.omega[i + 1] - now.omega[i];
            // Muscle pulls with its cross-section on an arm of half a width,
            // and shortens by bend times that arm over the length it spans.
            let side = effort[i].signum();
            let short = (1.0 - side * bend / (FULL_BEND * slender)).clamp(0.0, 1.0);
            let quick = (1.0 - side * rate / (FASTEST * slender)).clamp(0.0, STRETCH);
            let muscle = effort[i] * width.powi(3) * short * quick;
            // A beam's stiffness: width to the fourth over length.
            let beam = self.stiffness[i] * width.powi(4) / length;
            let limit = FULL_BEND * slender;
            let beyond = bend - bend.clamp(-limit, limit);
            let spring = beam * (SPRING + if beyond == 0.0 { 0.0 } else { STOP });
            // How much a faster bend slows the hinge, muscle included.
            let mut damping = DAMPING * beam;
            if quick > 0.0 && quick < STRETCH {
                damping += effort[i].abs() * width.powi(3) * short / (FASTEST * slender);
            }
            let soon = ahead * (damping + ahead * spring);
            mass[2 + i][2 + i] += soon;
            mass[3 + i][3 + i] += soon;
            mass[2 + i][3 + i] -= soon;
            let moment = muscle
                - SPRING * beam * bend
                - STOP * beam * beyond
                - DAMPING * beam * rate
                - spring * ahead * rate;
            force[2 + i] -= moment;
            force[3 + i] += moment;
            power += (muscle * rate).abs();
            held += muscle.abs();
        }
        solve(&mut mass, &mut force, size);
        (force, [power, held])
    }
}

/// Solve a symmetric positive definite system in place, from the upper half.
fn solve(m: &mut [[f64; SIZE]; SIZE], b: &mut [f64; SIZE], size: usize) {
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
                place.map(|p| (phase + TAU * waves * p).sin() * pull)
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
            new.step(&water, [&effort[0], &effort[1]], dt);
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
            let still = [0.0; MOST];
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
