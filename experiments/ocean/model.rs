//! Shared deterministic engine for the desktop lab and the headless CLI.
#[path = "cycles.rs"]
mod cycles;
#[path = "swimmer.rs"]
pub(crate) mod swimmer;

use cycles::{C_PER_P, Patch};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

use swimmer::{DT, Swimmer};

pub(crate) const HZ: usize = 60;
pub(crate) const DAY: usize = HZ * 120;
pub(crate) const WIDTH: f64 = 8.0;
const ENDOWMENT: f64 = 0.6;
pub(crate) const MATURE: usize = HZ * 20;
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
pub(crate) struct Rhythm {
    pub(crate) strength: [f64; 2],
    pub(crate) lag: f64,
    pub(crate) frequency: f64,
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

// A controller owns its inherited anatomy and its neural state. The unit
// implementation keeps the dependency-free rhythm experiment reproducible.
pub(crate) trait Controller: Sized {
    type Pool;
    fn move_all(animals: &mut [Grazer<Self>], water: &Water<'_>) {
        for animal in animals {
            animal.prepare(water);
        }
    }
    fn spawn(pool: &mut Self::Pool, parent: Option<&Self>, body: &mut Swimmer) -> Self;
    fn update(&mut self, _body: &Swimmer, _reserve: f64, _phase: f64, _water: &Water<'_>) {}
    // Tail bias, neck bias, tail gain, neck gain, rhythmic frequency adjustment.
    fn output(&self) -> [f64; 5] {
        [0.; 5]
    }
    fn maintenance(&self) -> f64 {
        0.
    }
}
impl Controller for () {
    type Pool = ();
    fn spawn(_: &mut (), _: Option<&Self>, _: &mut Swimmer) -> Self {}
}
#[allow(dead_code)]
pub(crate) struct Water<'a> {
    pub(crate) patches: &'a [Patch],
    pub(crate) side: usize,
    pub(crate) tick: usize,
    pub(crate) refuge: f64,
}

pub(crate) struct Grazer<C: Controller> {
    pub(crate) controller: C,
    bill: f64,
    mouth: [f64; 2],
    pub(crate) id: u64,
    pub(crate) body: Swimmer,
    pub(crate) genes: Rhythm,
    pub(crate) phase: f64,
    pub(crate) reserve: f64,
    pub(crate) age: usize,
    pub(crate) root: u64,
    pub(crate) generation: usize,
}

impl<C: Controller> Grazer<C> {
    fn new(
        x: f64,
        y: f64,
        genes: Rhythm,
        root: u64,
        generation: usize,
        rng: &mut Rng,
        inheritance: (&mut C::Pool, Option<&C>),
    ) -> Self {
        let mut body = Swimmer {
            x,
            y,
            angles: [TAU * rng.unit(); 3],
            ..Swimmer::default()
        };
        let controller = C::spawn(inheritance.0, inheritance.1, &mut body);
        Self {
            id: 0,
            body,
            controller,
            genes,
            root,
            generation,
            phase: TAU * rng.unit(),
            age: 0,
            reserve: ENDOWMENT,
            bill: 0.,
            mouth: [0.; 2],
        }
    }

    pub(crate) fn prepare(&mut self, water: &Water<'_>) {
        if (water.tick + self.id as usize).is_multiple_of(6) {
            self.controller
                .update(&self.body, self.reserve, self.phase, water);
        }
        let span = water.side as f64 * WIDTH;
        self.bill = self.swim(span);
        self.mouth = self.body.joints()[3].map(|v| v.rem_euclid(span));
    }
    fn swim(&mut self, span: f64) -> f64 {
        self.age += 1;
        let mut cost = (0.007 + self.controller.maintenance()) / HZ as f64;
        let [t, n, tg, ng, rate] = self.controller.output();
        for _ in 0..2 {
            let drive = [
                self.genes.strength[0] * ((1. + 0.45 * tg) * self.phase.sin() + 0.38 * t),
                self.genes.strength[1]
                    * ((1. + 0.45 * ng) * (self.phase + self.genes.lag).sin() + 0.38 * n),
            ];
            self.phase = (self.phase + TAU * self.genes.frequency * (1. + 0.35 * rate) * DT) % TAU;
            let work = self.body.step(drive);
            cost += 0.00017 * work + 0.0002 * DT * (drive[0].abs() + drive[1].abs());
        }
        self.body.x = self.body.x.rem_euclid(span);
        self.body.y = self.body.y.rem_euclid(span);
        cost
    }
}

#[derive(Default)]
pub(crate) struct Counts {
    pub(crate) founders: u64,
    pub(crate) births: u64,
    pub(crate) deaths: u64,
    pub(crate) consumed: f64,
    respired: f64,
    pub(crate) peak_generation: usize,
}

pub(crate) struct Ocean<C: Controller = ()> {
    pub(crate) pool: C::Pool,
    pub(crate) refuge: f64,
    pub(crate) side: usize,
    pub(crate) patches: Vec<Patch>,
    pub(crate) animals: Vec<Grazer<C>>,
    newborns: Vec<Grazer<C>>,
    pub(crate) capacity: usize,
    pub(crate) seed_count: u64,
    /// Second in which the last descendant of the first animals died. Newcomers
    /// can keep the tank full long after that.
    pub(crate) initial_lost: Option<usize>,
    pub(crate) counts: Counts,
    origins: Rng,
    mutation: Rng,
    pub(crate) tick: usize,
    carbon: f64,
    oxygen: f64,
    phosphorus: f64,
}

pub(crate) fn harvest(patch: &mut Patch, request: f64, refuge: f64) -> f64 {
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

impl Ocean<()> {
    pub(crate) fn new(seed: u64, n: usize, refuge: f64) -> Self {
        Self::with_pool(seed, n, refuge, ())
    }
}
impl<C: Controller> Ocean<C> {
    pub(crate) fn with_pool(seed: u64, n: usize, refuge: f64, pool: C::Pool) -> Self {
        let side = (n as f64 / 4.0).sqrt().ceil() as usize;
        let p = Patch::example();
        let size = (side * side) as f64;
        let mut tank = Self {
            pool,
            side,
            refuge,
            patches: vec![p; side * side],
            animals: Vec::with_capacity(2 * n),
            newborns: Vec::new(),
            capacity: 2 * n,
            seed_count: n as u64,
            initial_lost: None,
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

    pub(crate) fn found(&mut self, i: usize) {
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
        let mut founder = Grazer::<C>::new(
            x,
            y,
            Rhythm::random(r),
            self.counts.founders,
            0,
            r,
            (&mut self.pool, None),
        );
        founder.id = self.counts.births + self.counts.founders;
        self.animals.push(founder);
    }

    pub(crate) fn advance(&mut self, founder_interval: usize) {
        let daylight = self.tick % DAY < DAY / 2;
        if self.tick.is_multiple_of(HZ) {
            for p in &mut self.patches {
                p.donor += 0.02;
                let f = p.step(1.0, if daylight { 1.0 } else { 0.0 }, true);
                self.carbon += f.gas_c;
                self.oxygen += f.gas_o2 + f.fixed_photo - f.fixed_chemo - f.respiration - f.decay;
            }
        }
        let slots = self.capacity - self.animals.len();
        // Every sense samples the same pre-feeding snapshot. Only the independent
        // steps may run in parallel. Resolve contested meals and births in order.
        C::move_all(
            &mut self.animals,
            &Water {
                patches: &self.patches,
                side: self.side,
                tick: self.tick,
                refuge: self.refuge,
            },
        );
        for a in &mut self.animals {
            let cost = a.bill;
            let [x, y] = a.mouth;
            let col = ((x / WIDTH) as usize).min(self.side - 1);
            let row = ((y / WIDTH) as usize).min(self.side - 1);
            let p = &mut self.patches[row * self.side + col];
            // A feeding zone shifts every 30 s. The mouth must overlap it.
            let offset = food_x(self.tick, row, col);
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
                let mut child = Grazer::new(
                    a.body.x,
                    a.body.y,
                    genes,
                    a.root,
                    a.generation + 1,
                    &mut self.mutation,
                    (&mut self.pool, Some(&a.controller)),
                );
                self.counts.births += 1;
                child.id = self.counts.births + self.counts.founders;
                self.counts.peak_generation = self.counts.peak_generation.max(child.generation);
                self.newborns.push(child);
            }
        }
        self.animals.retain(|a| a.reserve > 0.0);
        self.animals.append(&mut self.newborns);
        self.tick += 1;
        if self.initial_lost.is_none() && !self.animals.iter().any(|a| a.root <= self.seed_count) {
            self.initial_lost = Some(self.tick / HZ);
        }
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

    pub(crate) fn row(&self) -> String {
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
            "{},{live},{},{},{},{},{descended},{},{:.6},{:.6},{mean:.6},{:.3e},{}",
            self.tick / HZ,
            n.founders,
            n.births,
            n.deaths,
            roots.len(),
            n.peak_generation,
            n.consumed,
            n.respired,
            self.check(),
            self.initial_lost.map_or(String::new(), |s| s.to_string())
        )
    }
}

pub(crate) fn food_x(tick: usize, row: usize, col: usize) -> f64 {
    if (tick / (30 * HZ) + row + col).is_multiple_of(2) {
        2.0
    } else {
        6.0
    }
}
