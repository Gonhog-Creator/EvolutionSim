//! Optional rule: no exchange between living things may create energy.
//!
//! Older worlds let a corpse hold four times the energy the animal had, paid
//! specialists for more food than they ate and credited microbes threefold.
//! Under `RealEnergy` a body is made of tissue. The mother pays for the
//! newborn's, the animal pays for the rest as it grows, and a corpse holds
//! exactly that tissue plus any unspent reserve. Stored energy means usable
//! energy, as on a food label. Sources are in `docs/research/energetics.md`.
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::components::{Health, JuvenileState};
use crate::genome::Phenotype;
use crate::hunting::LETHAL;

/// Energy rule of the current world. Saved, and off in older saves.
#[derive(
    Resource, Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize,
)]
#[serde(default)]
pub struct RealEnergy {
    pub on: bool,
    /// Water of the wrong temperature slows bodies and changes their upkeep.
    /// A rule of its own, because it leaves far fewer animals.
    pub warmth: bool,
    /// Share of the food dissolved in water that animals can no longer take up.
    /// Zero in older worlds, where they live on it like plants do.
    pub barred: f32,
}

impl RealEnergy {
    pub fn new(on: bool) -> Self {
        Self { on, ..default() }
    }
}

/// Energy bound in an adult body of size 1. Fish and invertebrates turn about
/// 10 to 27% of what they assimilate into new tissue. Upkeep over a full life
/// of 450 s is 124, so 20 is 14% of the two together.
pub const ADULT_TISSUE: f32 = 20.0;
/// Share of eaten animal or microbial tissue that is absorbed (Lang et al.
/// 2017, consumers of heterotrophs at 20 °C).
pub const FLESH_ABSORBED: f32 = 0.906;

/// Upkeep per second of an animal of size 1. Its real counterpart is a 0.50 g
/// fish resting on 2.9e-4 W.
const UPKEEP: f32 = 0.275;
/// Most oxygen an animal can take up in saturated water, over what it needs at
/// rest. Fish need 5.15 kPa on average to keep up a routine rate, a quarter of
/// what saturated water holds, and take up less in proportion below that
/// (Rogers et al. 2016).
const REACH: f32 = 4.0;
/// Fuel for the same power without oxygen: 2 ATP from a glucose, not about 30.
const FERMENTED: f32 = 15.0;
/// Seconds over which stores in blood and muscle even out the need for oxygen.
/// An assumption, of the order of a sprint.
const STORES: f32 = 10.0;

/// Growth of resting upkeep with 10 °C, between fish species of cold and warm
/// waters (Clarke & Johnston 1999), and within a species away from home.
const SPECIES_Q10: f32 = 1.83;
const OWN_Q10: f32 = 2.4;
/// Water that the reference animal lives in.
const HOME: f32 = 20.0;
/// How speed rises toward the best temperature and falls beyond it, as
/// activation energy over Boltzmann's constant, in kelvin. 0.52 eV for freely
/// chosen speed, 1.15 eV for falls (Dell et al. 2011).
const RISE: f32 = 0.52 / 8.617e-5;
const FALL: f32 = 1.15 / 8.617e-5;

/// Degrees below the preferred temperature at which a body stops working. Minnows
/// used to days that reach 30 °C lose control at 14.8 °C, tuna larvae fail after
/// fewer degrees. Other animals differ, so this is the generous end.
const NUMB: f32 = 15.0;

/// Resting upkeep in this water, over that of the reference animal at home.
pub fn warmth(water: f32, liking: f32) -> f32 {
    SPECIES_Q10.powf((liking - HOME) * 0.1) * OWN_Q10.powf((water - liking) * 0.1)
}

/// Share of their full strength that muscles and mouth have in this water.
pub fn vigor(water: f32, liking: f32) -> f32 {
    let off = 1.0 / (liking + 273.15) - 1.0 / (water + 273.15);
    if off >= 0.0 {
        return (-FALL * off).exp();
    }
    // The last strength fades on the way to numbness. The shape is assumed.
    let chill = ((liking - water) / NUMB).min(1.0);
    (RISE * off).exp() * (1.0 - chill * chill)
}

/// Share of the last seconds' muscle power that this tick replaces.
pub fn recent(old: f32, spent: f32, dt: f32) -> f32 {
    old + (spent / dt - old) * (dt / STORES).min(1.0)
}

/// Extra fuel a second for power that oxygen cannot carry. `air` is oxygen as a
/// share of saturation, `power` is upkeep and muscles together.
pub fn fermenting(body: &Phenotype, air: f32, power: f32) -> f32 {
    let carried = REACH * UPKEEP * body.upkeep_share() * air.clamp(0.0, 1.0);
    (power - carried).max(0.0) * (FERMENTED - 1.0)
}

/// Share of upkeep that a full chemical signal costs. Copepod pheromones are
/// modelled as a small fraction of metabolism (Bagoien & Kiorboe 2005). The
/// value itself is an assumption.
const SIGNAL_SHARE: f32 = 0.01;

/// Energy bound in the body of an animal at this stage of growth.
pub fn tissue(body: &Phenotype, growth: &JuvenileState) -> f32 {
    ADULT_TISSUE * body.tissue_share() * growth.mature_factor()
}

/// The rule as systems read it.
#[derive(SystemParam)]
pub struct Budget<'w>(
    Option<Res<'w, RealEnergy>>,
    #[cfg(test)] Option<Res<'w, OldRules>>,
);

/// Controls for experiments.
#[cfg(test)]
#[derive(Resource, Default)]
pub struct OldRules {
    /// Water without oxygen makes life cheaper, as in older worlds.
    pub air: bool,
    /// Cells do not feel the temperature that animals feel.
    pub cells: bool,
    /// Newborns get the body genes, or the brain, of any animal of the ocean,
    /// but stay in the family and at the place of their mother.
    /// The third choice leaves both alone and only takes away the mate.
    pub foster: [bool; 3],
}

impl Budget<'_> {
    pub fn real(&self) -> bool {
        self.0.as_ref().is_some_and(|r| r.on)
    }

    /// Which of body and brain a fostered newborn gets from elsewhere.
    #[cfg(test)]
    pub fn fostered(&self) -> [bool; 3] {
        self.1.as_ref().map_or([false; 3], |old| old.foster)
    }

    /// For experiments: whose genes the child of this mother gets, among all
    /// animals alive. The dice are its own.
    #[cfg(test)]
    pub fn foster<T: Copy>(&self, mother: u64, births: u64, mut all: Vec<(u64, T)>) -> Option<T> {
        use rand::{RngExt, SeedableRng};
        if self.fostered() == [false; 3] || all.is_empty() {
            return None;
        }
        all.sort_by_key(|a| a.0);
        let seed = mother.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ births;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        Some(all[rng.random_range(0..all.len())].1)
    }

    /// Whether animals pay for power that oxygen cannot carry.
    pub fn breathing(&self) -> bool {
        #[cfg(test)]
        if self.1.as_ref().is_some_and(|old| old.air) {
            return false;
        }
        self.real()
    }

    /// Whether the wrong warmth costs a cell.
    pub fn cell_warmth(&self) -> bool {
        #[cfg(test)]
        if self.1.as_ref().is_some_and(|old| old.cells) {
            return false;
        }
        self.warmth()
    }

    /// Whether the wrong warmth costs an animal.
    pub fn warmth(&self) -> bool {
        self.0.as_ref().is_some_and(|r| r.on && r.warmth)
    }

    /// Share of its old speed at which an animal takes up dissolved food. What
    /// it leaves stays in the water for plants and cells.
    pub fn dissolved(&self) -> f32 {
        self.0.as_ref().map_or(1.0, |r| {
            1.0 - if r.on { r.barred.clamp(0.0, 1.0) } else { 0.0 }
        })
    }

    /// How fast an animal bites and how much of the bite it keeps, from its
    /// diet efficiency. A specialist used to keep up to 140%. Here it eats that
    /// much faster and keeps no more than it took.
    pub fn bite(&self, efficiency: f32, flesh: bool) -> [f32; 2] {
        if !self.real() {
            return [1.0, efficiency];
        }
        let absorbed = if flesh { FLESH_ABSORBED } else { 1.0 };
        [efficiency.max(1.0), efficiency.min(1.0) * absorbed]
    }

    /// Energy for signalling at this strength for one tick. Older worlds pay
    /// the flat price on every tick, about 30 energy per second.
    pub fn signal(&self, body: &Phenotype, strength: f32, dt: f32, flat: f32) -> f32 {
        if self.real() {
            SIGNAL_SHARE * UPKEEP * body.upkeep_share() * strength * dt
        } else {
            flat
        }
    }

    /// How fast a body grows, as a share of the speed its genes set. In dynamic
    /// energy budget theory the flow out of the reserve is proportional to how
    /// full it is, so a hungry animal grows slowly and growth alone cannot
    /// empty the reserve.
    pub fn growth(&self, reserve: f32, full: f32) -> f32 {
        if self.real() {
            (reserve / full).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Tissue in this body, or nothing where the rule is off. Wounds are
    /// missing flesh, and health is what is left above the deadly share.
    pub fn body(&self, body: &Phenotype, growth: &JuvenileState, health: &Health) -> f32 {
        if self.real() {
            let wounds = 1.0 - (health.current / health.max).clamp(0.0, 1.0);
            tissue(body, growth) * (1.0 - LETHAL * wounds)
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::*;
    use crate::ledger::{Ledger, Pool, audit_chamber};
    use crate::sim;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    /// One animal that has grown for `elapsed` of 10 seconds.
    fn chamber(real: bool, reserve: f32, elapsed: f32) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(RealEnergy::new(real))
            .insert_resource(crate::world::WorldGrid::new(120, 120))
            .insert_resource(Time::<()>::default())
            .init_resource::<crate::config::Settings>()
            .init_resource::<crate::state::SimStats>()
            .init_resource::<crate::state::SimLog>()
            .init_resource::<crate::analytics::AnalyticsData>()
            .init_resource::<crate::state::SystemTimings>()
            .add_systems(
                Update,
                (sim::juvenile_growth_system, sim::death_system).chain(),
            );
        audit_chamber(&mut app);
        let mut rng = StdRng::seed_from_u64(3);
        let genome = crate::genome::Genome::from_rng(&mut rng);
        let mut animal = CreatureBundle::new(Vec2::ZERO, genome, &mut rng, None, reserve);
        animal.phenotype.0.size = 1.0;
        animal.juvenile = JuvenileState {
            elapsed,
            period: 10.0,
        };
        let id = app.world_mut().spawn(animal).id();
        (app, id)
    }

    fn corpse(real: bool, reserve: f32, elapsed: f32) -> f32 {
        let (mut app, id) = chamber(real, reserve, elapsed);
        app.world_mut().get_mut::<Age>(id).unwrap().0 = sim::MAX_AGE;
        app.update();
        app.world().resource::<Ledger>().assert_balanced();
        app.world().get::<Corpse>(id).unwrap().meat_energy
    }

    #[test]
    fn a_corpse_holds_the_body_and_the_reserve() {
        assert_eq!(corpse(true, 30.0, 10.0), 50.0);
        // Starved, and still a newborn.
        assert_eq!(corpse(true, 0.0, 0.0), ADULT_TISSUE * JUVENILE_FLOOR);
        assert_eq!(corpse(false, 30.0, 10.0), 120.0);
        assert_eq!(corpse(false, 1.0, 10.0), 15.0);
        assert_eq!(corpse(false, 0.0, 10.0), 0.0);
    }

    /// A jointed animal leaves its own body, and all of its energy, as food.
    #[test]
    fn a_jointed_body_becomes_its_own_carcass() {
        let (mut app, id) = chamber(true, 30.0, 10.0);
        let genome = app.world().get::<CreatureGenome>(id).unwrap().0.clone();
        let body = crate::jointed::JointedBody::new(&genome, 0.4);
        app.world_mut().entity_mut(id).insert(body.clone());
        app.world_mut().get_mut::<Age>(id).unwrap().0 = sim::MAX_AGE;
        app.update();
        app.world().resource::<Ledger>().assert_balanced();
        let dead = app.world().entity(id);
        assert!(!dead.contains::<Creature>() && !dead.contains::<Corpse>());
        let bud = dead.get::<FoodBud>().unwrap();
        assert!(bud.is_meat && (bud.remaining - 50.0).abs() < 1e-4);
        let same = dead.get::<crate::jointed::JointedBody>().unwrap();
        assert_eq!(same.pose(), body.pose());
    }

    #[test]
    fn growing_up_is_paid_from_the_reserve() {
        for real in [false, true] {
            let (mut app, id) = chamber(real, 60.0, 0.0);
            // A reserve that counts as full, so growth runs at full speed.
            app.world_mut().get_mut::<Energy>(id).unwrap().max = 40.0;
            app.update();
            for _ in 0..1000 {
                app.world_mut()
                    .resource_mut::<Time>()
                    .advance_by(std::time::Duration::from_millis(16));
                app.update();
                app.world().resource::<Ledger>().assert_balanced();
            }
            let spent = 60.0 - app.world().get::<Energy>(id).unwrap().current;
            let built = ADULT_TISSUE * (1.0 - JUVENILE_FLOOR);
            let expected = if real { built * 1.25 } else { 0.0 };
            assert!((spent - expected).abs() < 1e-3, "{spent} {expected}");
            let end = app.world().resource::<Ledger>().end[Pool::Tissue as usize];
            assert_eq!(end, if real { 20.0 } else { 0.0 });
        }
    }

    /// A youngster that never eats slows down instead of growing to death.
    #[test]
    fn growth_alone_cannot_empty_the_reserve() {
        for real in [false, true] {
            let (mut app, id) = chamber(real, 5.0, 0.0);
            for _ in 0..3600 {
                app.world_mut()
                    .resource_mut::<Time>()
                    .advance_by(std::time::Duration::from_millis(16));
                app.update();
                app.world().resource::<Ledger>().assert_balanced();
            }
            let left = app.world().get::<Energy>(id).unwrap().current;
            let grown = app.world().get::<JuvenileState>(id).unwrap().elapsed;
            assert_eq!(left > 0.0 && left < 5.0, real, "{left}");
            assert_eq!(grown < 10.0, real, "{grown}");
        }
    }

    #[test]
    fn no_diet_returns_more_than_was_eaten() {
        let mut world = World::new();
        let mut state = bevy::ecs::system::SystemState::<Budget>::new(&mut world);
        // Missing rule: the old arithmetic, untouched.
        let budget = state.get(&world);
        assert_eq!(budget.bite(1.4, true), [1.0, 1.4]);
        world.insert_resource(RealEnergy::new(true));
        let budget = state.get(&world);
        for efficiency in [0.1, 0.55, 1.0, 1.2, 1.4] {
            for flesh in [false, true] {
                let [haste, kept] = budget.bite(efficiency, flesh);
                assert!(kept <= if flesh { FLESH_ABSORBED } else { 1.0 });
                let full = if flesh { FLESH_ABSORBED } else { 1.0 };
                assert!((haste * kept - efficiency * full).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn rest_needs_a_quarter_of_the_oxygen_and_effort_needs_more() {
        let mut one = crate::genome::Genome::from_rng(
            &mut <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(1),
        )
        .decode();
        one.size = 1.0;
        let two = Phenotype { size: 2.0, ..one };
        assert_eq!(fermenting(&one, 0.25, UPKEEP), 0.0);
        assert!(fermenting(&one, 0.2, UPKEEP) > 0.0);
        // Swimming at the cost of rest doubles the need.
        assert_eq!(fermenting(&one, 0.5, 2.0 * UPKEEP), 0.0);
        assert!(fermenting(&one, 0.45, 2.0 * UPKEEP) > 0.0);
        // Without any oxygen the same life takes fifteen times the food.
        let whole = UPKEEP + fermenting(&one, 0.0, UPKEEP);
        assert!((whole / UPKEEP - FERMENTED).abs() < 1e-4);
        // Large animals need more, and take up more, in proportion.
        let large = UPKEEP * 2.0_f32.powf(0.75);
        assert!(fermenting(&two, 0.25, large) < 1e-6);
    }

    #[test]
    fn a_short_sprint_is_evened_out() {
        let (dt, mut mean) = (1.0 / 60.0, 0.0);
        for _ in 0..60 {
            mean = recent(mean, 2.0 * dt, dt);
        }
        assert!((0.15..0.25).contains(&mean), "{mean}");
        for _ in 0..6000 {
            mean = recent(mean, 2.0 * dt, dt);
        }
        assert!((mean - 2.0).abs() < 0.01, "{mean}");
    }

    #[test]
    fn the_wrong_temperature_costs_an_animal() {
        assert_eq!((warmth(20.0, 20.0), vigor(12.0, 12.0)), (1.0, 1.0));
        // Warm water always costs more, and animals made for it pay less there.
        assert!((warmth(30.0, 20.0) - OWN_Q10).abs() < 1e-5);
        assert!((warmth(30.0, 30.0) - SPECIES_Q10).abs() < 1e-5);
        // Too cold is slow. Too warm is slower still.
        let (cold, warm) = (vigor(10.0, 20.0), vigor(30.0, 20.0));
        assert!((0.2..0.35).contains(&cold), "{cold}");
        assert_eq!((vigor(5.0, 20.0), vigor(0.0, 30.0)), (0.0, 0.0));
        assert!(vigor(17.0, 20.0) > 0.7);
        assert!((0.15..0.3).contains(&warm), "{warm}");
    }
}
