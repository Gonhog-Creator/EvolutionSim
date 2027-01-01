//! Experiments on the desktop fixed schedule. Only compiled for tests.
//! See experiments/forage/README.md. No changes to the production feeding rule.
use crate::analytics::AnalyticsData;
use crate::components::{
    Creature, CreatureBodyPlan, CreaturePhenotype, Energy, Position, Velocity,
};
use crate::config::Settings;
use crate::creature_ai::{
    NeuralActions, NeuralOutputs, SensorArray, motor, signal_emission_system,
};
use crate::jointed::{JointedBody, swim_system};
use crate::ledger::{Ledger, Pool};
use crate::lineage::Lineage;
use crate::plankton::{GAS, LIGHT};
use crate::sim::{self, ClosedFounders, OceanPhase};
use crate::state::SimStats;
use crate::world::WorldGrid;
use bevy::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

const HZ: u64 = 60;

mod niches;

#[derive(Resource, Clone)]
struct Run {
    seed: u64,
    warm: u64,
    end: u64,
    arm: String,
    layout: String,
    cutoff: String,
    lives: bool,
}

impl Run {
    fn read() -> Self {
        let arg = |key: &str| std::env::var(key).unwrap_or_else(|_| panic!("missing {key}"));
        let n = |key: &str| arg(key).parse::<u64>().expect("integer");
        let warm = n("LAB_WARM") * HZ;
        let run = Self {
            seed: n("LAB_SEED"),
            warm,
            end: warm + n("LAB_SPAN") * HZ,
            arm: arg("LAB_ARM"),
            layout: arg("LAB_LAYOUT"),
            cutoff: arg("LAB_CUTOFF"),
            lives: arg("LAB_LIVES") == "1",
        };
        assert!(warm > 0 && run.end > warm);
        assert!(matches!(
            run.arm.as_str(),
            "own" | "drift" | "no_ram" | "bare"
        ));
        assert!(matches!(
            run.layout.as_str(),
            "native" | "patch" | "scatter" | "pulse"
        ));
        assert!(matches!(run.cutoff.as_str(), "open" | "animal" | "both"));
        run
    }
}

// Suppress animal founding after the plant decision has already happened.
// The driver removes the marker after each such tick. "both" inserts it
// before the whole tick, as in life_trial. Cell respawn remains on in both.
fn close_animals(mut commands: Commands, run: Res<Run>, ledger: Res<Ledger>) {
    if ledger.tick >= run.warm {
        commands.insert_resource(ClosedFounders);
    }
}

#[derive(Default)]
struct Contact {
    at: Vec2,
    velocity: Vec2,
    motor: [f32; 2],
    before: f32,
    fed: f32,
    work: f32,
    distance: f32,
}

#[derive(Resource, Default)]
struct Probe {
    // Only this tick, reused even if millions of animals have lived.
    actors: HashMap<u64, Contact>,
    samples: u64,
    attempts: u64,
    exposed: u64,
    attempts_here: u64,
    positive: u64,
    cross_tile: u64,
    mouth: f64,
    body: f64,
    sense: f64,
    pump_only: f64,
    both: f64,
    at_limit: u64,
    clipped: f64,
    meat: f64,
    // (before this tick's hunt, cumulative gain this window).
    hunts: BTreeMap<u64, (f64, f64)>,
}

impl Probe {
    fn reset(&mut self) {
        let mut actors = std::mem::take(&mut self.actors);
        actors.clear();
        *self = Self {
            actors,
            ..default()
        };
    }
}

#[allow(clippy::type_complexity)]
fn before_meal(
    run: Res<Run>,
    ledger: Res<Ledger>,
    time: Res<Time>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    (mut probe, mut audit, analytics): (
        ResMut<Probe>,
        ResMut<sim::FamilyAudit>,
        Res<AnalyticsData>,
    ),
    mut animals: Query<
        (
            &Lineage,
            &Position,
            &mut Velocity,
            &Energy,
            &JointedBody,
            &CreatureBodyPlan,
            &CreaturePhenotype,
            &SensorArray,
            &NeuralActions,
        ),
        With<Creature>,
    >,
) {
    let p = &mut *probe;
    p.actors.clear();
    for (&id, family) in &analytics.families.active {
        audit.families.entry(id).or_default();
        p.hunts.entry(id).or_default().0 = family.prey;
    }
    let sim = &settings.simulation;
    let tile = |at| grid.world_to_tile(at, sim.world_width, sim.world_height);
    let area = sim.world_width * sim.world_height / (grid.width * grid.height) as f32;
    let stock = |(x, y)| grid.plankton.as_ref().unwrap().amount(y * grid.width + x);
    for (line, pos, mut vel, energy, body, plan, ph, sense, actions) in &mut animals {
        let start = Contact {
            at: pos.0,
            velocity: vel.0,
            before: energy.current,
            ..default()
        };
        assert!(p.actors.insert(line.id, start).is_none());
        if ledger.tick >= run.warm && run.arm == "no_ram" {
            // Only the speed term of the mouth's water flux reads this.
            // Give it back before any body moves.
            vel.bypass_change_detection().0 = Vec2::ZERO;
        }
        let centre = tile(pos.0);
        let mouth = tile(pos.0 + body.mouth());
        let food = stock(mouth);
        p.samples += 1;
        p.cross_tile += u64::from(centre != mouth);
        p.exposed += u64::from(food > 0.0);
        p.mouth += f64::from(food);
        p.body += f64::from(stock(centre));
        p.sense += f64::from(sense.data[16]);
        let eat = actions.eat.clamp(0.0, 1.0);
        if eat < 0.01 {
            continue;
        }
        p.attempts += 1;
        p.attempts_here += u64::from(food > 0.0);
        // Opportunity only, prior to locks, other mouths and reserve limits.
        // Mirror the reference coefficients in sim::forage_system. A paired
        // no_ram world measures realized returns separately from this estimate.
        let vigor =
            crate::budget::vigor(grid.tile(mouth.0, mouth.1).temperature, ph.0.thermal_pref);
        let gape = ph.0.gape(plan.0.jaw_size);
        let pump = 7.5 * body.feeding() * 2.0 * (8.0 * ph.0.size);
        let offer = |v: f32| {
            let fraction = (2.0 * gape * v * time.delta_secs() / area).min(1.0);
            food * fraction * (eat * vigor)
        };
        let with_speed = offer(pump + vel.0.length());
        p.pump_only += f64::from(offer(pump));
        p.both += f64::from(with_speed);
        let nominal = 0.05 * time.delta_secs() * ph.0.metabolism * ph.0.gut_share() * vigor;
        p.at_limit += u64::from(nominal > 0.0 && with_speed >= nominal);
    }
}

fn posting(ledger: &Ledger, pool: Pool, cause: &'static str) -> f64 {
    ledger.flows.get(&(pool, cause)).copied().unwrap_or(0.0)
}

fn after_hunt(mut probe: ResMut<Probe>, analytics: Res<AnalyticsData>) {
    for (&id, family) in &analytics.families.active {
        let (before, gained) = probe.hunts.get_mut(&id).unwrap();
        *gained += family.prey - *before;
    }
}

fn after_meal(
    run: Res<Run>,
    ledger: Res<Ledger>,
    mut probe: ResMut<Probe>,
    mut animals: Query<(&Lineage, &mut Velocity, &Energy), With<Creature>>,
) {
    let p = &mut *probe;
    for (line, mut vel, energy) in &mut animals {
        let row = p.actors.get_mut(&line.id).unwrap();
        if ledger.tick >= run.warm && run.arm == "no_ram" {
            vel.bypass_change_detection().0 = row.velocity;
        }
        row.fed = energy.current - row.before;
        row.before = energy.current;
        p.positive += u64::from(row.fed > 0.0);
    }
    // Attacks come later. Read the meal portion of these postings here.
    p.clipped -= posting(&ledger, Pool::Animal, "capacity");
    p.meat += posting(&ledger, Pool::Animal, "meat");
}

fn relax(
    run: Res<Run>,
    ledger: Res<Ledger>,
    mut probe: ResMut<Probe>,
    mut animals: Query<(&Lineage, &mut NeuralOutputs), With<Creature>>,
) {
    if ledger.tick >= run.warm && run.arm == "drift" {
        for (line, mut outputs) in &mut animals {
            let row = probe.actors.get_mut(&line.id).unwrap();
            let values = &mut outputs.bypass_change_detection().values;
            for (slot, index) in row.motor.iter_mut().zip([motor::LEFT, motor::RIGHT]) {
                *slot = std::mem::replace(&mut values[index], -1.0);
            }
        }
    }
}

fn after_swim(
    run: Res<Run>,
    ledger: Res<Ledger>,
    mut probe: ResMut<Probe>,
    mut animals: Query<(&Lineage, &Position, &Energy, &mut NeuralOutputs), With<Creature>>,
) {
    for (line, pos, energy, mut outputs) in &mut animals {
        let row = probe.actors.get_mut(&line.id).unwrap();
        if ledger.tick >= run.warm && run.arm == "drift" {
            let values = &mut outputs.bypass_change_detection().values;
            [values[motor::LEFT], values[motor::RIGHT]] = row.motor;
        }
        row.distance = row.at.distance(pos.0);
        row.work = row.before - energy.current;
    }
}

// Move producer pairs as indivisible parcels along a run of eight wet tiles
// of one biome at one depth. No new material and no simulation random draws.
fn arrange(row: &mut [[f32; 3]], order: [usize; 8], shift: usize) -> f64 {
    let mut food: [[f32; 2]; 8] = std::array::from_fn(|i| [row[i][LIGHT], row[i][GAS]]);
    food.sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
    for (to, pair) in order.into_iter().zip(food) {
        let tile = &mut row[(to + shift) % 8];
        [tile[LIGHT], tile[GAS]] = pair;
    }
    row.windows(2)
        .map(|p| {
            let sum = |i: usize| f64::from(p[i][LIGHT]) + f64::from(p[i][GAS]);
            (sum(0) - sum(1)).abs()
        })
        .sum()
}

const PATCH: [usize; 8] = [0, 7, 1, 6, 2, 5, 3, 4];
const SCATTER: [usize; 8] = [0, 2, 4, 6, 7, 5, 3, 1];

fn redistribute(grid: &mut WorldGrid, run: &Run, phase: u64) -> (u64, f64) {
    let width = grid.width;
    let (plankton, tiles) = grid.plankton_and_tiles().unwrap();
    let mut blocks = 0;
    let mut change = 0.0;
    let order = if run.layout == "scatter" {
        SCATTER
    } else {
        PATCH
    };
    for (i, (tile, row)) in tiles
        .chunks_exact(width)
        .zip(plankton.living.chunks_exact_mut(width))
        .enumerate()
    {
        for (j, (t, water)) in tile
            .as_chunks::<8>()
            .0
            .iter()
            .zip(row.as_chunks_mut::<8>().0)
            .enumerate()
        {
            if t.iter().all(|x| x.kind.is_water() && x.biome == t[0].biome) {
                let start = sim::pulse_rank(run.seed ^ ((i * width + j * 8) as u64)) as usize;
                let offset = if run.layout == "pulse" {
                    4 * (phase as usize % 2)
                } else {
                    0
                };
                change += arrange(water, order, (start % 8 + offset) % 8);
                blocks += 1;
            }
        }
    }
    (blocks, change)
}

#[derive(Default)]
struct Life {
    line: Lineage,
    birth: u64,
    seen: u64,
    marked: bool,
    either: bool,
    young: u64,
    fed: f64,
    work: f64,
    travel: f64,
}

impl Life {
    fn emit(&self, alive: bool) {
        let l = self.line;
        println!(
            "life,{},{},{},{},{},{},{},{},{},{},{},{},{}",
            l.id,
            l.root,
            l.parent,
            l.mate,
            l.generation,
            self.birth,
            self.seen,
            u8::from(alive),
            u8::from(self.marked),
            self.young,
            self.fed,
            self.work,
            self.travel
        );
    }
}

#[derive(Default)]
struct Window {
    ticks: u64,
    new: u64,
    born: u64,
    breeders: u64,
    died: u64,
    empty: u64,
    capped: u64,
    blocks: u64,
    roughness: f64,
    feed: f64,
    travel: f64,
    work: f64,
    animal_ticks: u64,
    plankton: f64,
    cells: f64,
    plants: f64,
    meat: f64,
    muscles: f64,
    upkeep: f64,
    made: f64,
    eaten: f64,
    step_us: u128,
}

impl Window {
    fn account(&mut self, ledger: &Ledger) {
        use Pool::{Animal, Plankton};
        ledger.assert_balanced();
        let food = |key| posting(ledger, Animal, key);
        self.ticks += 1;
        self.plankton += food("plankton");
        self.cells += food("microbes");
        self.plants += food("buds");
        self.meat += food("meat");
        self.muscles -= food("muscles");
        self.upkeep -= food("metabolism");
        self.made += posting(ledger, Plankton, "photosynthesis")
            + posting(ledger, Plankton, "chemosynthesis");
        self.eaten -= posting(ledger, Plankton, "grazing");
    }
}

#[derive(Default)]
struct Census {
    live: BTreeMap<u64, Life>,
    trace: DefaultHasher,
    window: Window,
    counted: u64,
}

impl Census {
    fn newcomer(&mut self, run: &Run, tick: u64, line: Lineage) {
        let (mut marked, mut either) = (false, false);
        if line.parent == 0 {
            assert!(run.cutoff == "open" || tick <= run.warm, "late founder");
            self.window.new += 1;
        } else {
            let parent = self
                .live
                .get_mut(&line.parent)
                .expect("absent paying parent");
            parent.young += 1;
            self.window.born += 1;
            marked = parent.marked;
            either = parent.either;
            if parent.marked && parent.birth > run.warm && parent.young == 1 {
                self.window.breeders += 1;
            }
            if line.mate != 0 {
                either |= self.live[&line.mate].either;
            }
        }
        self.counted += 1;
        let life = Life {
            line,
            birth: tick,
            marked,
            either,
            ..default()
        };
        assert!(self.live.insert(line.id, life).is_none());
    }

    fn step(&mut self, world: &mut World, run: &Run, tick: u64) {
        let ledger = world.resource::<Ledger>();
        assert_eq!(tick, ledger.tick);
        self.window.account(ledger);
        for v in ledger.end {
            v.to_bits().hash(&mut self.trace);
        }
        let probe = world.resource::<Probe>();
        self.window.animal_ticks += self.live.len() as u64;
        if run.arm != "bare" {
            assert_eq!(self.live.len(), probe.actors.len(), "unobserved animal");
            // Count the last meal and stroke even if the animal died this tick.
            for (id, l) in &mut self.live {
                let row = &probe.actors[id];
                l.fed += f64::from(row.fed);
                l.work += f64::from(row.work);
                l.travel += f64::from(row.distance);
                self.window.feed += f64::from(row.fed);
                self.window.work += f64::from(row.work);
                self.window.travel += f64::from(row.distance);
            }
        }
        let mut animals = world.query_filtered::<(&Lineage, &Position, &Energy), With<Creature>>();
        for (line, pos, energy) in animals.iter(world) {
            assert!(pos.0.is_finite() && energy.current.is_finite());
            line.id.hash(&mut self.trace);
            line.parent.hash(&mut self.trace);
            line.mate.hash(&mut self.trace);
            for v in [pos.0.x, pos.0.y, energy.current] {
                v.to_bits().hash(&mut self.trace);
            }
            if !self.live.contains_key(&line.id) {
                self.newcomer(run, tick, *line);
            }
            let life = self.live.get_mut(&line.id).unwrap();
            assert_ne!(life.seen, tick);
            life.seen = tick;
            if tick == run.warm {
                life.marked = true;
                life.either = true;
            }
        }
        self.live.retain(|_, life| {
            if life.seen == tick {
                return true;
            }
            if run.lives {
                life.emit(false);
            }
            self.window.died += 1;
            false
        });
        let stats = world.resource::<SimStats>();
        assert_eq!(self.counted, stats.births, "missed a birth at tick {tick}");
        assert_eq!(self.counted, stats.deaths + self.live.len() as u64);
        self.window.empty += u64::from(self.live.is_empty());
        let limit = world.resource::<Settings>().simulation.population_cap;
        self.window.capped += u64::from(self.live.len() >= limit);
    }

    fn flush(&mut self, world: &mut World, run: &Run, tick: u64, elapsed: u128) {
        use std::fmt::Write;
        let w = std::mem::take(&mut self.window);
        let ledger = world.resource::<Ledger>();
        let stats = world.resource::<SimStats>();
        let p = world.resource::<Probe>();
        let mut roots = BTreeMap::new();
        for life in self.live.values() {
            *roots.entry(life.line.root).or_insert(0_u64) += 1;
        }
        let (mut energy_reject, mut space_reject, mut missed, mut low) =
            (0_u64, 0_u64, 0_u64, 0_u64);
        if let Some(audit) = world.get_resource::<sim::FamilyAudit>() {
            let mut observed = 0_u64;
            for (id, a) in &audit.families {
                energy_reject += a.rejected_energy;
                space_reject += a.rejected_crowded;
                missed += a.missed_attempts;
                low += a.low_reserve_ticks;
                observed += a.observed_ticks;
                if run.lives {
                    let count = roots.get(id).copied().unwrap_or(0);
                    println!(
                        "family,{tick},{id},{count},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                        a.observed_ticks,
                        a.births,
                        a.attempts,
                        a.edible_encounters,
                        a.missed_attempts,
                        a.energy_credited,
                        a.energy_overflow,
                        a.food_tile,
                        a.food_microbe,
                        a.food_plant,
                        a.food_meat,
                        p.hunts[id].1,
                        a.rejected_energy,
                        a.rejected_crowded
                    );
                }
            }
            assert_eq!(observed, p.samples);
        }
        let mut row = format!(
            "lab,seed={},arm={},layout={},cutoff={},tick={}",
            run.seed, run.arm, run.layout, run.cutoff, tick
        );
        macro_rules! fields {
            ($($name:ident = $value:expr),+ $(,)?) => {
                $(write!(row, ",{}={}", stringify!($name), $value).unwrap();)+
            };
        }
        fields!(
            ticks = w.ticks,
            energy_reject = energy_reject,
            space_reject = space_reject,
            missed = missed,
            low = low,
            animals = self.live.len(),
            roots = roots.len(),
            largest = roots.values().max().copied().unwrap_or(0),
            marked = self.live.values().filter(|l| l.marked).count(),
            either = self.live.values().filter(|l| l.either).count(),
            origins = w.new,
            born = w.born,
            breeders = w.breeders,
            died = w.died,
            empty = w.empty,
            capped = w.capped,
            animal_ticks = w.animal_ticks,
            cap = world.resource::<Settings>().simulation.population_cap,
            total_births = stats.births,
            total_deaths = stats.deaths,
            samples = p.samples,
            attempts = p.attempts,
            exposed = p.exposed,
            attempts_here = p.attempts_here,
            positive = p.positive,
            cross_tile = p.cross_tile,
            mouth = p.mouth,
            body = p.body,
            sense = p.sense,
            pump_offer = p.pump_only,
            full_offer = p.both,
            at_limit = p.at_limit,
            intake = w.feed,
            clipped = p.clipped,
            plankton = w.plankton,
            cells = w.cells,
            plants = w.plants,
            carrion = p.meat,
            meat = w.meat,
            upkeep = w.upkeep,
            muscles = w.muscles,
            travel = w.travel,
            made = w.made,
            eaten = w.eaten,
            stock = ledger.end[Pool::Plankton as usize],
            blocks = w.blocks,
            roughness = w.roughness,
            residual = ledger.peak.iter().copied().fold(0.0, f64::max),
            trace = self.trace.finish(),
            step_us = w.step_us,
            elapsed_us = elapsed,
        );
        if run.arm != "bare" {
            assert_eq!(p.samples, w.animal_ticks);
            assert!((w.work - w.muscles).abs() < 1e-4 + w.muscles.abs() * 1e-5);
        }
        println!("{row}");
        if let Some(mut audit) = world.get_resource_mut::<sim::FamilyAudit>() {
            audit.families.clear();
        }
        world.resource_mut::<Probe>().reset();
    }
}

#[test]
#[ignore = "headless paired foraging experiment, run via scripts/forage_lab.py"]
fn measure() {
    if std::env::var_os("LAB_SEED").is_none() {
        eprintln!("Use scripts/forage_lab.py to set the experiment parameters.");
        return;
    }
    let start = Instant::now();
    let run = Run::read();
    let mut app = crate::testing::generated_ocean(run.seed);
    let world = app.world();
    let grid = world.resource::<WorldGrid>();
    assert!(grid.plankton.as_ref().unwrap().splits);
    assert_eq!(world.resource::<Ledger>().tick, 0);
    assert_eq!(
        world.resource::<Time<Fixed>>().timestep().as_nanos(),
        16_666_667
    );
    assert!(world.resource::<crate::jointed::JointedWorld>().0);
    let energy = world.resource::<crate::budget::RealEnergy>();
    assert!(energy.on && energy.warmth && energy.barred == 1.0);
    println!(
        "ocean,{},{},{}",
        grid.width,
        grid.height,
        start.elapsed().as_micros()
    );
    app.init_resource::<Probe>().insert_resource(run.clone());
    if run.arm != "bare" {
        app.init_resource::<sim::FamilyAudit>();
        app.add_systems(
            FixedUpdate,
            (
                before_meal
                    .after(signal_emission_system)
                    .before(sim::forage_system),
                after_meal
                    .after(sim::forage_system)
                    .before(sim::movement_system),
                relax.after(sim::movement_system).before(swim_system),
                after_swim.after(swim_system).before(sim::metabolism_system),
                after_hunt
                    .after(crate::hunting::hunting_system)
                    .before(sim::reproduction_system),
            )
                .in_set(OceanPhase::Animals),
        );
    }
    if run.cutoff == "animal" {
        app.add_systems(
            FixedUpdate,
            close_animals
                .after(crate::rooting::rooting_system)
                .before(sim::microbe_system)
                .in_set(OceanPhase::Animals),
        );
    }
    let mut census = Census::default();
    let archive = std::env::var_os("LAB_ARCHIVE").map(std::path::PathBuf::from);
    let mut window_start = Instant::now();
    for tick in 1..=run.end {
        if tick > run.warm {
            if tick == run.warm + 1 && run.cutoff == "both" {
                app.insert_resource(ClosedFounders);
            }
            let since = tick - run.warm - 1;
            if run.layout != "native" && since.is_multiple_of(15 * HZ) {
                let mut grid = app.world_mut().resource_mut::<WorldGrid>();
                let (n, contrast) = redistribute(&mut grid, &run, since / (15 * HZ));
                assert!(n > 0);
                census.window.blocks += n;
                census.window.roughness += contrast;
            }
        }
        let now = Instant::now();
        app.update();
        census.window.step_us += now.elapsed().as_micros();
        let world = app.world_mut();
        if tick > run.warm && run.cutoff == "animal" {
            assert!(world.remove_resource::<ClosedFounders>().is_some());
        }
        census.step(world, &run, tick);
        if tick == run.warm || tick == run.end || census.window.ticks == 60 * HZ {
            census.flush(world, &run, tick, window_start.elapsed().as_micros());
            if let Some(folder) = &archive
                && tick >= run.warm
                && tick.is_multiple_of(600 * HZ)
            {
                niches::record(world, folder, tick);
            }
            window_start = Instant::now();
        }
    }
    if run.lives {
        for l in census.live.values() {
            l.emit(true);
        }
    }
    println!("done,{},{}", run.end, start.elapsed().as_micros());
}

#[test]
fn parcel_layouts_preserve_both_stocks_and_leave_waste_in_place() {
    let original: [[f32; 3]; 8] =
        std::array::from_fn(|i| [i as f32, i as f32 * 0.5, 10.0 - i as f32]);
    for shift in 0..8 {
        let mut a = original;
        let mut b = original;
        let clustered = arrange(&mut a, PATCH, shift);
        let scattered = arrange(&mut b, SCATTER, shift);
        assert!(scattered > clustered);
        for row in [a, b] {
            let mut seen = Vec::new();
            for (tile, was) in row.into_iter().zip(original) {
                assert_eq!(tile[2], was[2]);
                assert_eq!(tile[1], tile[0] * 0.5);
                seen.push(tile[0] as u32);
            }
            seen.sort();
            assert_eq!(seen, (0..8).collect::<Vec<_>>());
        }
    }
}
