//! Headless grazing experiment. Build and run instructions in docs/experiment.md.
mod cycles;
mod swimmer;

use cycles::{C_PER_P, Patch};
use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::time::Instant;
use swimmer::{DT, Swimmer};

const HZ: usize = 60;
const DAY: usize = HZ * 120;
const WIDTH: f64 = 8.0;
const ENDOWMENT: f64 = 0.6;
const MATURE: usize = HZ * 20;
const LIFESPAN: usize = HZ * 160;

// SplitMix64. The origin stream does not consume mutation draws.
struct Rng(u64);
impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone, Copy)]
struct Rhythm {
    strength: [f64; 2],
    lag: f64,
    frequency: f64,
}

impl Rhythm {
    fn random(rng: &mut Rng) -> Self {
        Self {
            strength: [8.0 * rng.unit(), 8.0 * rng.unit()],
            lag: TAU * rng.unit(),
            frequency: 0.5 + rng.unit(),
        }
    }

    fn child(self, rng: &mut Rng) -> Self {
        let mut noise = || rng.unit() - rng.unit();
        Self {
            strength: self.strength.map(|a| (a + noise()).clamp(0.0, 8.0)),
            lag: (self.lag + noise() * 0.5).rem_euclid(TAU),
            frequency: (self.frequency + noise() * 0.15).clamp(0.5, 1.5),
        }
    }
}

struct Grazer {
    body: Swimmer,
    genes: Rhythm,
    phase: f64,
    reserve: f64,
    age: usize,
    root: u64,
    generation: usize,
}

impl Grazer {
    fn new(x: f64, y: f64, genes: Rhythm, root: u64, generation: usize, rng: &mut Rng) -> Self {
        Self {
            body: Swimmer {
                x,
                y,
                angles: [TAU * rng.unit(); 3],
                ..Swimmer::default()
            },
            genes,
            root,
            generation,
            phase: TAU * rng.unit(),
            age: 0,
            reserve: ENDOWMENT,
        }
    }

    fn swim(&mut self, span: f64) -> f64 {
        self.age += 1;
        let mut cost = 0.007 / HZ as f64;
        for _ in 0..2 {
            let drive = [
                self.genes.strength[0] * self.phase.sin(),
                self.genes.strength[1] * (self.phase + self.genes.lag).sin(),
            ];
            self.phase = (self.phase + TAU * self.genes.frequency * DT) % TAU;
            let work = self.body.step(drive);
            cost += 0.00017 * work + 0.0002 * DT * (drive[0].abs() + drive[1].abs());
        }
        self.body.x = self.body.x.rem_euclid(span);
        self.body.y = self.body.y.rem_euclid(span);
        cost
    }
}

#[derive(Default)]
struct Counts {
    founders: u64,
    births: u64,
    deaths: u64,
    consumed: f64,
    respired: f64,
    peak_generation: usize,
}

struct Ocean {
    refuge: f64,
    side: usize,
    patches: Vec<Patch>,
    animals: Vec<Grazer>,
    newborns: Vec<Grazer>,
    capacity: usize,
    seed_count: u64,
    counts: Counts,
    origins: Rng,
    mutation: Rng,
    tick: usize,
    carbon: f64,
    oxygen: f64,
    phosphorus: f64,
}

fn harvest(patch: &mut Patch, request: f64, refuge: f64) -> f64 {
    // Leave a microbial refuge. Both food sources contribute proportionally.
    let live = patch.photo + patch.chemo;
    let amount = request.min((live - refuge).max(0.0));
    if amount > 0.0 {
        let photo = amount * patch.photo / live;
        patch.photo -= photo;
        patch.chemo -= amount - photo;
    }
    amount
}

impl Ocean {
    fn new(seed: u64, n: usize, refuge: f64) -> Self {
        let side = (n as f64 / 4.0).sqrt().ceil() as usize;
        let p = Patch::example();
        let size = (side * side) as f64;
        let mut tank = Self {
            side,
            refuge,
            patches: vec![p; side * side],
            animals: Vec::with_capacity(2 * n),
            newborns: Vec::new(),
            capacity: 2 * n,
            seed_count: n as u64,
            counts: Counts::default(),
            origins: Rng(seed),
            mutation: Rng(!seed),
            tick: 0,
            carbon: p.carbon() * size,
            phosphorus: p.phosphorus() * size,
            oxygen: p.oxygen * size,
        };
        for i in 0..n {
            tank.found(i % tank.patches.len());
        }
        tank
    }

    fn found(&mut self, i: usize) {
        let p = &mut self.patches[i];
        if self.animals.len() >= self.capacity || p.photo + p.chemo < self.refuge + ENDOWMENT {
            return;
        }
        let paid = harvest(p, ENDOWMENT, self.refuge);
        assert_eq!(paid, ENDOWMENT);
        let r = &mut self.origins;
        let x = ((i % self.side) as f64 + r.unit()) * WIDTH;
        let y = ((i / self.side) as f64 + r.unit()) * WIDTH;
        self.counts.founders += 1;
        let founder = Grazer::new(x, y, Rhythm::random(r), self.counts.founders, 0, r);
        self.animals.push(founder);
    }

    fn advance(&mut self, founder_interval: usize) {
        let daylight = self.tick % DAY < DAY / 2;
        if self.tick.is_multiple_of(HZ) {
            for p in &mut self.patches {
                p.donor += 0.02;
                let f = p.step(1.0, if daylight { 1.0 } else { 0.0 }, true);
                self.carbon += f.gas_c;
                self.oxygen += f.gas_o2 + f.fixed_photo - f.fixed_chemo - f.respiration - f.decay;
            }
        }
        let span = self.side as f64 * WIDTH;
        let slots = self.capacity - self.animals.len();
        for a in &mut self.animals {
            let cost = a.swim(span);
            let [x, y] = a.body.joints()[3].map(|z| z.rem_euclid(span));
            let col = ((x / WIDTH) as usize).min(self.side - 1);
            let row = ((y / WIDTH) as usize).min(self.side - 1);
            let p = &mut self.patches[row * self.side + col];
            // A feeding zone shifts every 30 s. The mouth must overlap it.
            let offset = if (self.tick / (30 * HZ) + row + col).is_multiple_of(2) {
                2.0
            } else {
                6.0
            };
            let dx = x % WIDTH - offset;
            let dy = y % WIDTH - 4.0;
            if dx * dx + dy * dy < 4.0 {
                let meal = harvest(p, (0.09 / HZ as f64).min(2.0 - a.reserve), self.refuge);
                a.reserve += meal;
                self.counts.consumed += meal;
            }
            let paid = cost.min(a.reserve).min(p.oxygen);
            p.oxygen -= paid;
            self.oxygen -= paid;
            a.reserve -= paid;
            p.dic += paid;
            p.phosphate += paid / C_PER_P;
            self.counts.respired += paid;
            if paid < cost || a.age >= LIFESPAN || a.reserve <= 0.0 {
                p.detritus += a.reserve;
                a.reserve = 0.0;
                self.counts.deaths += 1;
            } else if a.age >= MATURE && a.reserve >= 1.3 && self.newborns.len() < slots {
                a.reserve -= ENDOWMENT;
                let genes = a.genes.child(&mut self.mutation);
                let child = Grazer::new(
                    a.body.x,
                    a.body.y,
                    genes,
                    a.root,
                    a.generation + 1,
                    &mut self.mutation,
                );
                self.counts.births += 1;
                self.counts.peak_generation = self.counts.peak_generation.max(child.generation);
                self.newborns.push(child);
            }
        }
        self.animals.retain(|a| a.reserve > 0.0);
        self.animals.append(&mut self.newborns);
        self.tick += 1;
        if founder_interval > 0 && self.tick.is_multiple_of(founder_interval) {
            let i = (self.origins.unit() * self.patches.len() as f64) as usize;
            self.found(i);
        }
    }

    fn check(&self) -> f64 {
        let mut c = 0.0;
        let mut p = 0.0;
        let mut o = 0.0;
        for patch in &self.patches {
            assert!(patch.valid());
            c += patch.carbon();
            p += patch.phosphorus();
            o += patch.oxygen;
        }
        for a in &self.animals {
            assert!(
                a.reserve > 0.0
                    && a.body.work.is_finite()
                    && a.body.x.is_finite()
                    && a.body.y.is_finite()
            );
            c += a.reserve;
            p += a.reserve / C_PER_P;
        }
        let n = &self.counts;
        assert_eq!(n.founders + n.births, self.animals.len() as u64 + n.deaths);
        let errors = [
            (c - self.carbon).abs() / self.carbon,
            (p - self.phosphorus).abs() / self.phosphorus,
            (o - self.oxygen).abs() / (self.oxygen.abs() + 1.0),
        ];
        let worst = errors.into_iter().fold(0.0, f64::max);
        assert!(worst < 1e-8, "balance drift {worst}");
        worst
    }

    fn row(&self) -> String {
        let mut roots = BTreeSet::new();
        let mut descended = 0;
        let mut strength = 0.0;
        for a in &self.animals {
            roots.insert(a.root);
            descended += usize::from(a.root <= self.seed_count);
            strength += a.genes.strength.iter().sum::<f64>() / 2.0;
        }
        let n = &self.counts;
        let live = self.animals.len();
        let mean = strength / live.max(1) as f64;
        format!(
            "{},{live},{},{},{},{},{descended},{},{:.6},{:.6},{mean:.6},{:.3e}",
            self.tick / HZ,
            n.founders,
            n.births,
            n.deaths,
            roots.len(),
            n.peak_generation,
            n.consumed,
            n.respired,
            self.check()
        )
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "bench <population> <ticks> | run <seed> <days> <population> [closed]";
    let (bench, seed, count, population, recurring) = match args.as_slice() {
        [cmd, n, t] if cmd == "bench" => (true, 42, t, n, false),
        [cmd, s, d, n] if cmd == "run" => (false, s.parse().expect(usage), d, n, true),
        [cmd, s, d, n, mode] if cmd == "run" && mode == "closed" => {
            (false, s.parse().expect(usage), d, n, false)
        }
        _ => panic!("{usage}"),
    };
    let n: usize = population.parse().expect(usage);
    let count: usize = count.parse().expect(usage);
    assert!((1..=1_000_000).contains(&n) && count > 0);
    let ticks = count.checked_mul(if bench { 1 } else { DAY }).expect(usage);
    let refuge =
        std::env::var("OCEAN_REFUGE").map_or(1., |v| v.parse::<f64>().expect("numeric refuge"));
    assert!((0.0..=8.).contains(&refuge));
    let interval = if recurring {
        std::env::var("OCEAN_INTERVAL")
            .map_or(10, |v| {
                v.parse::<usize>().expect("seconds between attempts")
            })
            .checked_mul(HZ)
            .expect("interval overflow")
    } else {
        0
    };
    let mut tank = Ocean::new(seed, n, refuge);
    assert_eq!(tank.animals.len(), n);
    println!(
        "seconds,live,founders,births,deaths,live_families,live_from_initial,peak_generation,eaten,respired,mean_strength,balance_error"
    );
    println!("{}", tank.row());
    let start = Instant::now();
    let mut steps = 0u64;
    for tick in 1..=ticks {
        steps += tank.animals.len() as u64;
        tank.advance(interval);
        if !bench && tick.is_multiple_of(DAY) {
            println!("{}", tank.row());
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    if bench {
        println!("{}", tank.row());
    }
    eprintln!(
        "{steps} individual ticks in {elapsed:.3} s, {:.3} ms/tick, {:.1} UPS",
        1000.0 * elapsed / ticks as f64,
        ticks as f64 / elapsed
    );
}

#[test]
fn repeated_run_preserves_accounts_and_pedigrees() {
    let mut first = Ocean::new(42, 16, 8.);
    let mut second = Ocean::new(42, 16, 8.);
    for _ in 0..2 * DAY {
        first.advance(10 * HZ);
        second.advance(10 * HZ);
    }
    assert_eq!(first.row(), second.row());
    assert!(first.counts.births > 0 && first.counts.deaths > 0);
    assert!(first.counts.founders > 16);
    assert!(
        first
            .animals
            .iter()
            .all(|a| (1..=first.counts.founders).contains(&a.root))
    );
}

#[test]
fn inaccessible_biomass_cannot_fund_food_or_birth() {
    let mut tank = Ocean::new(1, 4, 8.);
    let patch = &mut tank.patches[0];
    let meal = harvest(patch, 100., 8.);
    assert!(meal > 0.);
    assert!((patch.photo + patch.chemo - 8.).abs() < 1e-10);
    tank.found(0);
    assert_eq!(tank.counts.founders, 4);
}
