//! Lab-specific wiring between inherited anatomy, real ocean brains and muscle commands.
use super::model::{Controller, DAY, WIDTH, Water, food_x, swimmer::Swimmer};
use crate::{
    components::CreatureBrain,
    neat::{InnovationTracker, NeatGenome},
    neural::{Brain, BrainSize, N_INPUTS, N_OUTPUTS},
};
use rand::{RngExt, SeedableRng, rngs::StdRng};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Mixed,
    Fixed,
    Neat,
    Rhythm,
}
impl Mode {
    pub(super) const ALL: [Self; 4] = [Self::Mixed, Self::Fixed, Self::Neat, Self::Rhythm];
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Mixed => "Mixed",
            Self::Fixed => "Fixed",
            Self::Neat => "NEAT",
            Self::Rhythm => "Rhythm only",
        }
    }
}
pub(super) struct Pool {
    mode: Mode,
    founder: u64,
    seed: u64,
    mutations: StdRng,
    tracker: InnovationTracker,
    births: u64,
    /// Whether eyes look for other swimmers, as on a reef.
    pub reef: bool,
}
impl Pool {
    pub(super) fn new(seed: u64, mode: Mode) -> Self {
        Self {
            seed,
            mode,
            founder: 0,
            mutations: StdRng::seed_from_u64(!seed),
            tracker: InnovationTracker::new(),
            births: 0,
            reef: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Form {
    pub lengths: [f64; 3],
    pub widths: [f64; 3],
    pub stiffness: [f64; 2],
    pub eyes: usize,
    pub fins: [f64; 3],
    pub pattern: f64,
}
impl Form {
    fn founder(r: &mut StdRng) -> Self {
        Self {
            lengths: std::array::from_fn(|_| r.random_range(0.72..1.35)),
            widths: std::array::from_fn(|_| r.random_range(0.65..1.45)),
            stiffness: std::array::from_fn(|_| r.random_range(0.75..1.30)),
            eyes: r.random_range(1..=4),
            fins: std::array::from_fn(|_| {
                if r.random_bool(0.38) {
                    0.
                } else {
                    r.random_range(0.2..1.)
                }
            }),
            pattern: r.random(),
        }
    }
    fn child(self, r: &mut StdRng) -> Self {
        let mut fins = self.fins;
        for size in &mut fins {
            if r.random_bool(0.035) {
                *size = if *size > 0. {
                    0.
                } else {
                    r.random_range(0.2..0.45)
                };
            } else if *size > 0. {
                *size = (*size + r.random_range(-0.12..0.12)).clamp(0.1, 1.);
            }
        }
        let mut drift = || r.random::<f64>() - r.random::<f64>();
        Self {
            lengths: self.lengths.map(|a| (a + 0.10 * drift()).clamp(0.72, 1.35)),
            widths: self.widths.map(|a| (a + 0.12 * drift()).clamp(0.65, 1.45)),
            stiffness: self
                .stiffness
                .map(|a| (a + 0.09 * drift()).clamp(0.75, 1.30)),
            fins,
            pattern: (self.pattern + 0.13 * drift()).clamp(0., 1.),
            eyes: match r.random_range(0..20) {
                0 => (self.eyes - 1).max(1),
                1 => (self.eyes + 1).min(4),
                _ => self.eyes,
            },
        }
    }
}

pub(super) struct Pilot {
    pub pigment: super::vision::Pigment,
    pub neighbors: Option<[f32; 4]>,
    pub form: Form,
    pub original: Form,
    pub brain: Option<CreatureBrain>,
    pub drive: [f64; 5],
    pub light: [f32; 4],
    cost: f64,
}
impl Pilot {
    pub fn name(&self) -> &'static str {
        match self.brain {
            None => "Rhythm only",
            Some(CreatureBrain::Fixed(_)) => "Fixed",
            Some(CreatureBrain::Neat(_)) => "NEAT",
        }
    }
}
impl Controller for Pilot {
    type Pool = Pool;
    fn move_all(animals: &mut [super::Grazer], water: &Water<'_>) {
        use rayon::prelude::*;
        if animals.len() < 1024 || rayon::current_num_threads() == 1 {
            for a in animals {
                a.prepare(water);
            }
        } else {
            animals
                .par_iter_mut()
                .with_min_len(128)
                .for_each(|a| a.prepare(water));
        }
    }
    fn spawn(pool: &mut Pool, parent: Option<&Self>, body: &mut Swimmer) -> Self {
        pool.births += 1;
        if pool.births.is_multiple_of(256) {
            pool.tracker.clear_recent_window();
        }
        let (form, brain) = if let Some(parent) = parent {
            let r = &mut pool.mutations;
            let form = parent.form.child(r);
            let brain = parent.brain.as_ref().map(|brain| match brain {
                CreatureBrain::Fixed(b) => {
                    let mut child = b.clone();
                    child.size = BrainSize::inherit(b.size, None, true, r);
                    child.mutate(r, 0.12, 0.3);
                    child.reset_latch_state();
                    CreatureBrain::Fixed(child)
                }
                CreatureBrain::Neat(g) => {
                    let mut child = g.clone();
                    crate::sim::mutate_neat_genome(&mut child, &mut pool.tracker, r, true);
                    CreatureBrain::Neat(child)
                }
            });
            (form, brain)
        } else {
            pool.founder += 1;
            // Separate founder stream so changing the controller leaves the starting bodies identical.
            let mut r =
                StdRng::seed_from_u64(pool.seed ^ pool.founder.wrapping_mul(0x9e3779b97f4a7c15));
            let form = Form::founder(&mut r);
            let mode = if pool.mode == Mode::Mixed {
                if pool.founder.is_multiple_of(2) {
                    Mode::Neat
                } else {
                    Mode::Fixed
                }
            } else {
                pool.mode
            };
            let brain = match mode {
                Mode::Fixed => Some(CreatureBrain::Fixed(Box::new(Brain::from_seed(r.random())))),
                Mode::Neat => Some(CreatureBrain::Neat(Box::new(NeatGenome::new_minimal(
                    N_INPUTS,
                    N_OUTPUTS,
                    &mut pool.tracker,
                    &mut r,
                )))),
                _ => None,
            };
            (form, brain)
        };
        body.lengths = form.lengths;
        body.stiffness = form.stiffness;
        body.widths = form.widths;
        // Fold the projected area of passive fins into each link’s drag.
        for i in 0..3 {
            body.widths[i] = 0.76 * form.widths[i] + 0.24 * (0.65 + 0.8 * form.fins[i]);
        }
        let area: f64 = (0..3).map(|i| form.widths[i] * form.lengths[i]).sum();
        let mut cost =
            0.00022 * area + 0.00010 * form.eyes as f64 + 0.00012 * form.fins.iter().sum::<f64>();
        if let Some(b) = &brain {
            let (units, links, memory) = b.metabolic_counts();
            cost += 0.000012 * (units + memory) as f64 + 0.00000055 * links as f64;
        }
        Self {
            pigment: super::vision::Pigment::new(
                pool.seed ^ pool.births.wrapping_mul(0x517cc1b727220a95),
                parent.map(|p| p.pigment),
            ),
            // Until the next look around, a newborn on a reef sees nobody.
            neighbors: pool.reef.then_some([0.; 4]),
            form,
            original: parent.map_or(form, |p| p.original),
            brain,
            cost,
            drive: [0.; 5],
            light: [0.; 4],
        }
    }
    fn maintenance(&self) -> f64 {
        self.cost
    }
    fn output(&self) -> [f64; 5] {
        self.drive
    }
    fn update(&mut self, b: &Swimmer, reserve: f64, phase: f64, water: &Water<'_>) {
        let Some(brain) = &mut self.brain else { return };
        let mut inputs = [0f32; N_INPUTS];
        let [x, y] = b.joints()[3];
        let daylight = water.tick % DAY < DAY / 2;
        let (s, c) = b.angles[2].sin_cos();
        let (food, oxygen) = sample(water, x, y);
        inputs[..14].copy_from_slice(&[
            reserve as f32 - 1.,
            phase.sin() as f32,
            phase.cos() as f32,
            (b.angles[1] - b.angles[0]) as f32,
            (b.angles[2] - b.angles[1]) as f32,
            ((b.omega[1] - b.omega[0]) * 0.1) as f32,
            ((b.omega[2] - b.omega[1]) * 0.1) as f32,
            (b.vx * c + b.vy * s) as f32,
            (b.vy * c - b.vx * s) as f32,
            (b.omega[2] * 0.1) as f32,
            food,
            oxygen,
            f32::from(daylight),
            (self.form.fins.iter().sum::<f64>() / 3.) as f32,
        ]);
        // Each receptor samples a near and a far point in its own direction.
        // No global nearest-food query or steering assist.
        let bearings = super::vision::bearings(self.form.eyes);
        // The experimental last eye bank uses -1 for an absent eye and
        // 0..1 for another swimmer's visible contrast, preserving 34 inputs.
        if self.neighbors.is_some() {
            inputs[22..26].fill(-1.);
        }
        for (i, angle) in bearings.iter().enumerate() {
            let (dy, dx) = (b.angles[2] + angle).sin_cos();
            let brightness = if daylight { 1. } else { 0.18 };
            let near = sample(water, x + dx, y + dy).0 * brightness;
            let far = sample(water, x + 3. * dx, y + 3. * dy).0 * brightness;
            self.light[i] = near.max(far);
            inputs[14 + i] = near;
            inputs[18 + i] = far;
            inputs[22 + i] = self.neighbors.map_or(1., |signals| signals[i]);
        }
        for i in 0..3 {
            inputs[26 + i] = (b.lengths[i] - 1.) as f32;
            inputs[29 + i] = (b.widths[i] - 1.) as f32;
        }
        for i in 0..2 {
            inputs[32 + i] = (b.stiffness[i] - 1.) as f32;
        }
        self.drive = brain.forward(&inputs).map(|x| f64::from(x.clamp(-1., 1.)));
    }
}
fn sample(w: &Water<'_>, x: f64, y: f64) -> (f32, f32) {
    let span = w.side as f64 * WIDTH;
    let x = x.rem_euclid(span);
    let y = y.rem_euclid(span);
    let col = ((x / WIDTH) as usize).min(w.side - 1);
    let row = ((y / WIDTH) as usize).min(w.side - 1);
    let p = &w.patches[row * w.side + col];
    let dx = x % WIDTH - food_x(w.tick, row, col);
    let dy = y % WIDTH - 4.;
    let signal =
        (1. - (dx * dx + dy * dy) / 4.).max(0.) * (p.photo + p.chemo - w.refuge).clamp(0., 1.);
    (signal as f32, (p.oxygen / 10.).clamp(0., 1.) as f32)
}
