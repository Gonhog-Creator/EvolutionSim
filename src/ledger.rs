//! Optional fixed-step audit. Insert Ledger::default() with SimulationPlugin.
//! All amounts are in stored game units. A positive posting is a pool input.
use crate::{budget::Budget, components::*, sim, state::sim_active, world::WorldGrid};
use bevy::{ecs::system::SystemParam, prelude::*};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pool {
    Animal,
    Microbial,
    Bud,
    Meat,
    Carcass,
    Spores,
    Nutrient,
    /// Bound in living bodies. Empty unless `RealEnergy` is on.
    Tissue,
    /// Life too small to draw, in units of `Nutrient`.
    Plankton,
    /// Edible matter in the water, in units of `Nutrient`. Empty unless
    /// dissolved food is split.
    Loose,
}
use Pool::*;
pub const POOLS: [Pool; 10] = [
    Animal, Microbial, Bud, Meat, Carcass, Spores, Nutrient, Tissue, Plankton, Loose,
];
pub const TOLERANCE: f64 = 1e-7;
pub type Inventory = [f64; POOLS.len()];
pub type Flows = BTreeMap<(Pool, &'static str), f64>;

#[derive(Resource, Default)]
pub struct Ledger {
    pub tick: u64,
    pub start: Inventory,
    pub end: Inventory,
    pub flows: Flows,
    pub totals: Flows,
    pub residual: Inventory,
    pub peak: Inventory,
    pub opening: Inventory,
    motion_start: f64,
}

impl Ledger {
    fn post(&mut self, pool: Pool, cause: &'static str, amount: f64) {
        if amount != 0. {
            *self.flows.entry((pool, cause)).or_default() += amount;
        }
    }

    fn close(&mut self, end: Inventory) {
        self.end = end;
        self.tick += 1;
        let mut expected = self.start;
        for (&key, &amount) in &self.flows {
            expected[key.0 as usize] += amount;
            *self.totals.entry(key).or_default() += amount;
        }
        for pool in POOLS {
            let i = pool as usize;
            let r = end[i] - expected[i];
            self.residual[i] = r;
            if !r.is_finite() || r.abs() > self.peak[i] {
                self.peak[i] = r.abs();
            }
        }
    }

    /// Call after a fixed tick in an audit run. Never adjust a pool to close it.
    pub fn assert_balanced(&self) {
        for pool in POOLS {
            let i = pool as usize;
            assert!(
                self.residual[i].abs() <= TOLERANCE,
                "tick {} {pool:?} unaccounted change {}, start {}, end {}, postings {:?}",
                self.tick,
                self.residual[i],
                self.start[i],
                self.end[i],
                self.flows
            );
        }
    }

    #[cfg(test)]
    pub(crate) fn report(&self, seed: u64) {
        for ((pool, cause), amount) in &self.totals {
            println!("flow,{seed},{pool:?},{cause},{amount:.8}");
        }
        for pool in POOLS {
            let i = pool as usize;
            println!(
                "balance,{seed},{pool:?},{},{},{:e}",
                self.opening[i], self.end[i], self.peak[i]
            );
        }
    }
}

// Keep the optional borrow and all diagnostic arithmetic outside the rules.
#[derive(SystemParam, Default)]
pub struct Meter<'w>(Option<ResMut<'w, Ledger>>);

impl Meter<'_> {
    pub(crate) fn change(&mut self, pool: Pool, cause: &'static str, before: f32, after: f32) {
        if let Some(l) = &mut self.0 {
            l.post(pool, cause, after as f64 - before as f64);
        }
    }

    /// Any amount, already summed.
    pub(crate) fn add(&mut self, pool: Pool, cause: &'static str, amount: f64) {
        if let Some(l) = &mut self.0 {
            l.post(pool, cause, amount);
        }
    }

    pub(crate) fn credit(
        &mut self,
        pool: Pool,
        cause: &'static str,
        before: f32,
        raw: f32,
        after: f32,
    ) {
        self.change(pool, cause, before, raw);
        self.change(pool, "capacity", raw, after);
    }

    /// The cell combines income and three charges before touching its f32 reserve.
    /// Replay only that arithmetic to price rounding, never use closing stock.
    pub(crate) fn cell_budget(
        &mut self,
        start: f32,
        dt: f32,
        [light_rate, uptake, gas_rate]: [f32; 3],
        costs: [f32; 3],
    ) {
        let Some(l) = &mut self.0 else { return };
        let [upkeep, motor, glue] = costs;
        let income = light_rate + uptake / dt + gas_rate;
        let delta = (income - upkeep - motor - glue) * dt;
        let seconds = f64::from(dt);
        let light = f64::from(light_rate) * seconds;
        let food = f64::from(uptake);
        let gas = f64::from(gas_rate) * seconds;
        let [base, swim, stick] = costs.map(|cost| f64::from(cost) * seconds);
        l.post(Microbial, "photosynthesis", light);
        l.post(Microbial, "uptake", food);
        l.post(Microbial, "chemosynthesis", gas);
        l.post(Microbial, "upkeep", -base);
        l.post(Microbial, "motor", -swim);
        l.post(Microbial, "glue", -stick);
        let exact = light + food + gas - base - swim - stick;
        l.post(Microbial, "rate rounding", f64::from(delta) - exact);
        self.rounding(Microbial, start, delta);
    }

    pub(crate) fn meal(&mut self, source: Pool, energy: &Energy, base: f32, gained: f32) {
        if let Some(l) = &mut self.0 {
            let cause = match source {
                Bud => "buds",
                Meat => "meat",
                Microbial => "microbes",
                Nutrient => "tiles",
                Plankton => "plankton",
                Loose => "tiles",
                _ => unreachable!(),
            };
            let raw = energy.current + gained;
            l.post(Animal, cause, base as f64);
            l.post(
                Animal,
                if gained > base {
                    "diet bonus"
                } else {
                    "diet penalty"
                },
                gained as f64 - base as f64,
            );
            l.post(
                Animal,
                "meal rounding",
                raw as f64 - energy.current as f64 - gained as f64,
            );
            l.post(
                Animal,
                "capacity",
                raw.min(energy.max * 2.) as f64 - raw as f64,
            );
        }
    }

    pub(crate) fn death(&mut self, current: f32, tissue: f32, scaled: f32, meat: f32) {
        self.change(
            Animal,
            if current < 0. {
                "debt removed"
            } else {
                "death"
            },
            current,
            0.,
        );
        self.change(Carcass, "reserve", 0., current.max(0.));
        self.change(Tissue, "death", tissue, 0.);
        self.change(Carcass, "tissue", 0., tissue);
        self.rounding(Carcass, current.max(0.), tissue);
        self.change(Carcass, "multiplier", current.max(0.) + tissue, scaled);
        self.change(Carcass, "minimum", scaled, meat);
    }

    pub(crate) fn enabled(&self) -> bool {
        self.0.is_some()
    }
    pub(crate) fn rounding(&mut self, pool: Pool, before: f32, delta: f32) {
        if let Some(l) = &mut self.0 {
            l.post(
                pool,
                "rounding",
                (before + delta) as f64 - before as f64 - delta as f64,
            );
        }
    }
    /// Drifting only moves plankton and loose matter, so what changes is the
    /// rounding.
    pub(crate) fn drifted(&mut self, before: [f64; 2], after: [f64; 2]) {
        if let Some(l) = &mut self.0 {
            l.post(Plankton, "drift rounding", after[0] - before[0]);
            l.post(Loose, "drift rounding", after[1] - before[1]);
        }
    }
    pub(crate) fn water(&mut self, w: Water) {
        if let Some(l) = &mut self.0 {
            l.post(Nutrient, "regeneration", w.regen);
            l.post(Nutrient, "transport in", w.inflow);
            l.post(Nutrient, "transport out", w.outflow);
            l.post(Nutrient, "water ceiling", w.ceiling);
            l.post(Nutrient, "water floor", w.floor);
            l.post(Nutrient, "nonwater reset", w.reset);
            l.post(Nutrient, "water rounding", w.rounding);
        }
    }
}

// Accumulate independently per parallel row, then merge in grid order.
#[derive(Default)]
pub(crate) struct Water {
    regen: f64,
    inflow: f64,
    outflow: f64,
    ceiling: f64,
    floor: f64,
    rounding: f64,
    pub reset: f64,
}
impl Water {
    pub fn add(&mut self, old: f32, regen: f32, transport: f32, raw: f32) {
        self.regen += regen as f64;
        self.inflow += transport.max(0.) as f64;
        self.outflow += transport.min(0.) as f64;
        self.ceiling -= (raw as f64 - 1.).max(0.);
        self.floor -= (raw as f64).min(0.);
        self.rounding += raw as f64 - old as f64 - regen as f64 - transport as f64;
    }
}
#[allow(clippy::type_complexity)]
#[derive(SystemParam)]
struct Stocks<'w, 's> {
    animals: Query<
        'w,
        's,
        (
            &'static Energy,
            Option<&'static CreaturePhenotype>,
            Option<&'static JuvenileState>,
            Option<&'static Health>,
        ),
        With<Creature>,
    >,
    budget: Budget<'w>,
    microbes: Query<'w, 's, &'static Energy, With<Microbe>>,
    food: Query<'w, 's, &'static FoodBud, Without<Inedible>>,
    corpses: Query<'w, 's, &'static Corpse>,
    spores: Query<'w, 's, &'static Spore>,
    grid: Res<'w, WorldGrid>,
}
impl Stocks<'_, '_> {
    fn read(&self) -> Inventory {
        let mut a = [0.; POOLS.len()];
        for (energy, body, growth, health) in &self.animals {
            a[Animal as usize] += energy.current as f64;
            if let (Some(body), Some(growth), Some(health)) = (body, growth, health) {
                a[Tissue as usize] += self.budget.body(&body.0, growth, health) as f64;
            }
        }
        a[Microbial as usize] = self.microbes.iter().map(|x| x.current as f64).sum();
        for b in &self.food {
            a[if b.is_meat { Meat } else { Bud } as usize] += b.remaining as f64;
        }
        a[Carcass as usize] = self.corpses.iter().map(|x| x.meat_energy as f64).sum();
        a[Spores as usize] = self.spores.iter().map(|x| x.energy as f64).sum();
        a[Nutrient as usize] = self
            .grid
            .export_tiles()
            .2
            .iter()
            .map(|x| x.nutrients as f64)
            .sum();
        if let Some(plankton) = &self.grid.plankton {
            a[Plankton as usize] = plankton.total();
            a[Loose as usize] = plankton.loose() + plankton.snow.as_ref().map_or(0.0, |s| s.load());
        }
        a
    }
}
// Small test chambers step once per Update rather than running the desktop schedule.
#[cfg(test)]
pub(crate) fn audit_chamber(app: &mut App) {
    app.init_resource::<Ledger>()
        .add_systems(PreUpdate, open)
        .add_systems(PostUpdate, close);
}

fn open(mut l: ResMut<Ledger>, stocks: Stocks) {
    l.start = stocks.read();
    if l.tick == 0 {
        l.opening = l.start;
    }
    l.flows.clear();
}
fn close(mut l: ResMut<Ledger>, stocks: Stocks) {
    l.close(stocks.read());
}

// Bracket the parallel movement systems. Neither can spawn, feed or kill.
fn motion<const STEP: u8>(mut l: ResMut<Ledger>, animals: Query<&Energy, With<Creature>>) {
    let now = animals.iter().map(|x| x.current as f64).sum::<f64>();
    let delta = now - l.motion_start;
    if STEP != 0 {
        l.post(Animal, if STEP == 1 { "drag" } else { "muscles" }, delta);
    }
    l.motion_start = now;
}

pub(crate) fn install(app: &mut App) {
    use crate::jointed::swim_system;
    app.add_systems(
        FixedFirst,
        open.run_if(resource_exists::<Ledger>).run_if(sim_active),
    )
    .add_systems(
        FixedPostUpdate,
        close.run_if(resource_exists::<Ledger>).run_if(sim_active),
    )
    .add_systems(
        FixedUpdate,
        (
            motion::<0>
                .after(sim::forage_system)
                .before(sim::movement_system),
            motion::<1>.after(sim::movement_system).before(swim_system),
            motion::<2>
                .after(swim_system)
                .before(sim::metabolism_system),
        )
            .in_set(sim::OceanPhase::Animals)
            .run_if(resource_exists::<Ledger>)
            .run_if(sim_active),
    );
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decay_balances_every_pool_and_excludes_stale_energy() {
        let mut app = App::new();
        app.init_resource::<Ledger>()
            .insert_resource(WorldGrid::new(120, 120))
            .init_resource::<Time>()
            .init_resource::<crate::config::Settings>()
            .insert_resource(FoodTextures {
                plant: default(),
                meat: default(),
                meat_decay: default(),
                spore: default(),
            })
            .add_systems(
                Update,
                (open, sim::corpse_system, sim::meat_decay_system, close).chain(),
            );
        let w = app.world_mut();
        let energy = Energy {
            current: 12.,
            max: 60.,
        };
        w.spawn((Creature, energy));
        w.spawn((Microbe, energy));
        w.spawn((
            Position::default(),
            Velocity::default(),
            energy,
            Corpse {
                elapsed: CORPSE_DECAY_TIME,
                creature_size: 8.,
                meat_energy: 20.,
            },
        ));
        let bud = FoodBud {
            remaining: 4.,
            max_energy: 4.,
            base_size: 1.,
            is_meat: false,
            growth_rate: 0.,
            plant: None,
            attached_node: None,
            offset_along: 0.,
        };
        w.spawn(bud);
        w.spawn((bud, Inedible));
        w.spawn((
            FoodBud {
                is_meat: true,
                ..bud
            },
            Position::default(),
            MeatDecay {
                elapsed: MEAT_DECAY_TIME,
            },
        ));
        w.spawn(Spore {
            genome: crate::genome::PlantGenome { bytes: vec![0; 40] },
            age: 0.,
            energy: 8.,
        });
        w.resource_mut::<WorldGrid>().tile_mut(60, 60).nutrients = 0.99;
        app.update();
        let l = app.world().resource::<Ledger>();
        l.assert_balanced();
        assert_eq!(
            l.start,
            [12., 12., 4., 4., 20., 8., 0.99_f32 as f64, 0., 0., 0.]
        );
        assert_eq!(l.end, [12., 12., 4., 20., 0., 8., 1., 0., 0., 0.]);
        assert!(l.flows[&(Nutrient, "capacity")] < 0.);
    }

    #[test]
    fn desktop_water_closes_and_matches_unobserved_tiles() {
        let mut grid = WorldGrid::new(32, 32);
        grid.tile_mut(12, 20).nutrients = 1.;
        grid.tile_mut(12, 20).nutrient_regen = 5.;
        grid.tile_mut(10, 0).nutrients = 0.25;
        let mut control = WorldGrid::from_tiles(32, 32, grid.export_tiles().2.to_vec());
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f32(1. / 60.));
        control.physics_step(time.delta_secs());
        let mut app = App::new();
        app.init_resource::<Ledger>()
            .init_resource::<crate::state::SystemTimings>()
            .insert_resource(grid)
            .insert_resource(time)
            .add_systems(
                Update,
                (open, crate::world::step_world_physics, close).chain(),
            );
        app.update();
        let l = app.world().resource::<Ledger>();
        l.assert_balanced();
        assert!(l.flows[&(Nutrient, "transport in")] > 0.);
        assert!(l.flows[&(Nutrient, "water ceiling")] < 0.);
        let measured = app.world().resource::<WorldGrid>();
        for (a, b) in measured
            .export_tiles()
            .2
            .iter()
            .zip(control.export_tiles().2)
        {
            assert_eq!(a.nutrients.to_bits(), b.nutrients.to_bits());
        }
    }

    #[test]
    fn flowing_water_closes_too() {
        let mut grid = WorldGrid::new(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                *grid.tile_mut(x, y) = crate::world::Tile::default_water(0.);
                grid.tile_mut(x, y).nutrients = if x < 16 { 0.6 } else { 0.1 };
            }
        }
        grid.tile_mut(15, 28).heat_source = 2.;
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f32(1. / 60.));
        let mut app = App::new();
        app.init_resource::<Ledger>()
            .init_resource::<crate::state::SystemTimings>()
            .insert_resource(grid)
            .insert_resource(crate::currents::Currents::new(true))
            .insert_resource(time)
            .add_systems(
                Update,
                (open, crate::world::step_world_physics, close).chain(),
            );
        for _ in 0..1200 {
            app.update();
            app.world().resource::<Ledger>().assert_balanced();
        }
        let flow = app.world().resource::<crate::currents::Currents>();
        assert!(flow.rise(15, 24) > 0.005);
    }

    #[test]
    fn a_missing_posting_is_visible_in_each_pool() {
        for pool in POOLS {
            let mut l = Ledger::default();
            let mut end = l.start;
            end[pool as usize] = 0.25;
            l.close(end);
            assert_eq!(l.residual[pool as usize], 0.25);
            assert!(l.flows.is_empty());
        }
    }
}
