//! Local optics and opportunistic contact feeding. The camera is never an input.
use super::{
    DAY, Grazer, Ocean, WIDTH,
    optics::{Scene, Skin},
};
use rand::{RngExt, SeedableRng, rngs::StdRng};

#[derive(Clone, Copy)]
pub(super) struct Pigment {
    pub skin: Skin,
    pub founder: Skin,
    pub height: f32,
}
impl Pigment {
    pub fn new(seed: u64, parent: Option<Self>) -> Self {
        // Separate stream: no effect on founder anatomy or controller mutations.
        let mut rng = StdRng::seed_from_u64(seed ^ 0xd29ae7ab9873910d);
        let height = rng.random_range(-0.8..0.8);
        if let Some(p) = parent {
            let mut change =
                |v: f32| (v + 0.085 * (rng.random::<f32>() - rng.random::<f32>())).clamp(0., 1.);
            Self {
                skin: Skin {
                    back: change(p.skin.back),
                    belly: change(p.skin.belly),
                },
                founder: p.founder,
                height,
            }
        } else {
            let value = rng.random();
            let skin = Skin {
                back: value,
                belly: value,
            };
            Self {
                skin,
                founder: skin,
                height,
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum View {
    #[default]
    Family,
    Back,
    Belly,
}

pub(super) fn bearings(eyes: usize) -> &'static [f64] {
    match eyes {
        1 => &[0.],
        2 => &[-0.58, 0.58],
        3 => &[-0.91, 0.91, 0.],
        _ => &[-1.23, 1.23, -0.32, 0.32],
    }
}

#[derive(Default)]
pub(super) struct Reef {
    cells: Vec<Vec<usize>>,
    readings: Vec<Reading>,
    pub bites: u64,
    pub transferred: f64,
}
#[derive(Default, Clone, Copy)]
struct Reading {
    signal: [f32; 4],
    bite: Option<(usize, f32)>,
}
fn wrapped(value: f64, span: f64) -> f64 {
    value - span * (value / span).round()
}
fn cell(v: f64, side: usize) -> usize {
    (v.rem_euclid(side as f64 * WIDTH) / WIDTH) as usize % side
}
impl Reef {
    pub fn observe(&mut self, tank: &mut Ocean) {
        tank.pool.reef = true;
        let side = tank.side;
        let animals = &mut tank.animals;
        let scene = Scene::default();
        let daylight = if tank.tick % DAY < DAY / 2 { 1. } else { 0.18 };
        self.cells.resize_with(side * side, Vec::new);
        for c in &mut self.cells {
            c.clear();
        }
        for (i, a) in animals.iter().enumerate() {
            self.cells[cell(a.body.y, side) * side + cell(a.body.x, side)].push(i);
        }
        self.readings.clear();
        for (i, a) in animals.iter().enumerate() {
            self.readings
                .push(read(i, a, animals, &self.cells, side, scene, daylight));
        }
        // Resolve competing bites in stable population order. The reserve
        // transferred out is exactly the amount gained by the feeding animal.
        for (i, r) in self.readings.iter().enumerate() {
            animals[i].controller.neighbors = Some(r.signal);
            if let Some((j, signal)) = r.bite {
                let amount = (0.012 * f64::from(signal))
                    .min(animals[j].reserve * 0.5)
                    .min(2. - animals[i].reserve);
                if amount > 0. {
                    animals[j].reserve -= amount;
                    animals[i].reserve += amount;
                    self.bites += 1;
                    self.transferred += amount;
                }
            }
        }
    }
}

fn read(
    i: usize,
    a: &Grazer,
    animals: &[Grazer],
    cells: &[Vec<usize>],
    side: usize,
    scene: Scene,
    daylight: f32,
) -> Reading {
    let [x, y] = a.body.joints()[3];
    let span = side as f64 * WIDTH;
    let col = cell(x, side);
    let row = cell(y, side);
    let mut out = Reading::default();
    let mut directions = [(0., 0.); 4];
    let eyes = a.controller.form.eyes;
    for (dir, offset) in directions.iter_mut().zip(bearings(eyes)) {
        *dir = (a.body.angles[2] + offset).sin_cos();
    }
    // The reach is shorter than a cell. Small periodic tanks must not count a cell twice.
    for dy in 0..side.min(3) {
        for dx in 0..side.min(3) {
            let bin = ((row + side - 1 + dy) % side) * side + (col + side - 1 + dx) % side;
            for &j in &cells[bin] {
                if i == j {
                    continue;
                }
                let other = &animals[j];
                let vx = wrapped(other.body.x - x, span);
                let vy = wrapped(other.body.y - y, span);
                let planar_sq = vx * vx + vy * vy;
                if planar_sq > 25. {
                    continue;
                }
                let dz = a.controller.pigment.height - other.controller.pigment.height;
                let range = (planar_sq as f32 + dz * dz).sqrt().max(0.001);
                if range > 5. {
                    continue;
                }
                let sight = scene.observe(other.controller.pigment.skin, dz / range, range);
                let proximity = 1. - range / 5.;
                let mut best = 0f32;
                for ((sin, cos), slot) in directions[..eyes].iter().zip(&mut out.signal) {
                    let forward =
                        (vx * cos + vy * sin) as f32 / (planar_sq.sqrt() as f32).max(0.001);
                    let cone = ((forward - 0.67) / 0.33).clamp(0., 1.);
                    let strength = cone * daylight * proximity * sight.detection;
                    *slot = slot.max(strength);
                    best = best.max(strength);
                }
                // A bite requires a visible center close to the physical mouth.
                // A larger head can grasp narrower bodies. No automatic steering.
                let width = other.controller.form.widths[1];
                if best > 0.05
                    && range < (0.31 * width + 0.08) as f32
                    && a.controller.form.widths[2] > width * 1.05
                    && out.bite.is_none_or(|(_, score)| score < best)
                {
                    out.bite = Some((j, best));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::{Lab, Mode};

    #[test]
    fn visible_contact_transfers_reserve_but_looking_away_does_not() {
        let mut l = Lab::new(42, 2, 0, Mode::Mixed);
        let mut reef = Reef::default();
        let fish = &mut l.tank.animals;
        for a in fish.iter_mut() {
            a.body.x = 2.;
            a.body.y = 3.;
            a.body.angles = [0.; 3];
            a.controller.pigment.height = 0.;
            a.controller.form.eyes = 1;
        }
        let head = fish[0].body.joints()[3];
        fish[0].controller.form.widths[2] = 1.35;
        fish[1].controller.form.widths[1] = 0.8;
        fish[1].controller.pigment.skin = Skin {
            back: 0.1,
            belly: 0.1,
        };
        fish[1].body.x = head[0] + 0.2;
        let before = fish[0].reserve;
        reef.observe(&mut l.tank);
        assert_eq!(reef.bites, 1);
        assert!(l.tank.animals[0].reserve > before);
        assert!(
            (l.tank.animals.iter().map(|a| a.reserve).sum::<f64>() - 2. * before).abs() < 1e-10
        );
        l.tank.animals[1].body.x = head[0] - 0.2;
        reef.observe(&mut l.tank);
        assert_eq!(reef.bites, 1);
        assert_eq!(l.tank.animals[0].controller.neighbors, Some([0.; 4]));
    }

    #[test]
    fn a_newcomer_on_a_reef_sees_nobody_until_it_looks() {
        for reef in [false, true] {
            let mut l = Lab::new(42, 2, 1, Mode::Mixed);
            l.reef = reef.then(Reef::default);
            let mut seen = 0;
            for _ in 0..600 {
                let known = l.tank.animals.len();
                // The tank adds its founders after the reef has looked around.
                l.step();
                for a in l.tank.animals.iter().skip(known) {
                    assert_eq!(a.controller.neighbors, reef.then_some([0.; 4]));
                    seen += 1;
                }
            }
            assert!(seen > 0);
        }
    }

    #[test]
    #[ignore = "Longer live vision trials and timing"]
    fn reef_study() {
        for (n, seed, ticks) in [
            (64, 7, 72000),
            (64, 42, 72000),
            (64, 91, 72000),
            (5000, 42, 600),
            (10000, 42, 600),
        ] {
            let mut l = Lab::new(seed, n, 10, Mode::Mixed);
            l.reef = Some(Reef::default());
            let start = std::time::Instant::now();
            for _ in 0..ticks {
                l.step();
            }
            let ms = start.elapsed().as_secs_f64() * 1000. / ticks as f64;
            let r = l.reef.as_ref().unwrap();
            let mut pairs = 0;
            let mut lighter = 0;
            for a in &l.tank.animals {
                if a.generation > 0 {
                    pairs += 1;
                    let pigment = a.controller.pigment.skin;
                    lighter += usize::from(pigment.belly > pigment.back);
                }
            }
            println!(
                "reef {n} seed {seed}: {ms:.3} ms, {} bites, {:.3} transferred, lighter belly {lighter}/{pairs} descendants, {}",
                r.bites,
                r.transferred,
                l.tank.row()
            );
        }
    }
}
