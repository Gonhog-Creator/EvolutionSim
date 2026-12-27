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

use crate::components::JuvenileState;

/// Energy rule of the current world. Saved, and off in older saves.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RealEnergy(pub bool);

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
/// Energy of one lunge at size 1. A pike's S-start costs 18.6 J/kg (Harper &
/// Blake 1991), and muscle does about the same work per kilogram in one
/// contraction at any size.
const STRIKE: f32 = 18.6 * 0.50e-3 * (UPKEEP / 2.9e-4);
/// Share of upkeep that a full chemical signal costs. Copepod pheromones are
/// modelled as a small fraction of metabolism (Bagoien & Kiorboe 2005). The
/// value itself is an assumption.
const SIGNAL_SHARE: f32 = 0.01;

/// Energy bound in the body of an animal at this stage of growth. It follows
/// adult size the way lifetime upkeep does.
pub fn tissue(size: f32, growth: &JuvenileState) -> f32 {
    ADULT_TISSUE * size.powf(0.75) * growth.mature_factor()
}

/// The rule as systems read it.
#[derive(SystemParam)]
pub struct Budget<'w>(Option<Res<'w, RealEnergy>>);

impl Budget<'_> {
    pub fn real(&self) -> bool {
        self.0.as_ref().is_some_and(|r| r.0)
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

    /// Energy for one strike. Joules grow with mass, as length cubed, and the
    /// desktop's upkeep grows slower than real upkeep by a power of 1.5.
    /// Older worlds pay the flat price.
    pub fn strike(&self, size: f32, flat: f32) -> f32 {
        if self.real() {
            STRIKE * size.powf(1.5)
        } else {
            flat
        }
    }

    /// Energy for signalling at this strength for one tick. Older worlds pay
    /// the flat price on every tick, about 30 energy per second.
    pub fn signal(&self, size: f32, strength: f32, dt: f32, flat: f32) -> f32 {
        if self.real() {
            SIGNAL_SHARE * UPKEEP * size.powf(0.75) * strength * dt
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

    /// Tissue in this body, or nothing where the rule is off.
    pub fn body(&self, size: f32, growth: &JuvenileState) -> f32 {
        if self.real() {
            tissue(size, growth)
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

    /// Can a hunt pay? Random adult pairs, a prey that never flees and a hunter
    /// that never misses. Both kinds of strike land as often as they can.
    #[test]
    #[ignore = "measurement"]
    fn hunt_survey() {
        use crate::genome::{FoodType, Genome};
        use rand::{SeedableRng, rngs::StdRng};
        let animal = |i: u64| Genome::from_rng(&mut StdRng::seed_from_u64(i)).decode();
        println!("hunt,size_ratio,pairs,can_kill,seconds,strikes,energy_spent,flesh,pays");
        let mut groups = std::collections::BTreeMap::<u32, Vec<[f32; 5]>>::new();
        for i in 0..40_000 {
            let (hunter, prey) = (animal(2 * i), animal(2 * i + 1));
            if hunter.food_mask & FoodType::Meat.mask() == 0 {
                continue;
            }
            let ratio = hunter.size / prey.size;
            let bite = (5.0 * hunter.size * ratio.clamp(0.25, 2.0)).min(10.0 * hunter.size);
            // The rule in `attack_system` and the one driven by the brain.
            let rates = [1.0 / (hunter.attack_speed + 0.2), 1.0 / hunter.attack_speed];
            let harm = bite * rates[0] + 3.0 * hunter.attack_power * rates[1];
            let net = harm - prey.regeneration;
            let time = prey.max_health / net;
            let strikes = (rates[0] + rates[1]) * time;
            let group = [0.5, 1.0, 2.0, 4.0].iter().filter(|r| ratio >= **r).count();
            groups.entry(group as u32).or_default().push([
                f32::from(u8::from(net > 0.0)),
                time,
                strikes,
                strikes * STRIKE * hunter.size.powf(1.5),
                ADULT_TISSUE * prey.size.powf(0.75) * FLESH_ABSORBED,
            ]);
        }
        for (group, pairs) in groups {
            let kills: Vec<_> = pairs.iter().filter(|p| p[0] > 0.0).collect();
            let middle = |k: usize| {
                let mut all: Vec<f32> = kills.iter().map(|p| p[k]).collect();
                all.sort_by(f32::total_cmp);
                all.get(all.len() / 2).copied().unwrap_or(f32::NAN)
            };
            let name = ["under 0.5", "0.5 to 1", "1 to 2", "2 to 4", "over 4"][group as usize];
            let paid = kills.iter().filter(|p| p[4] > p[3]).count();
            println!(
                "hunt,{name},{},{:.2},{:.0},{:.0},{:.0},{:.1},{paid}",
                pairs.len(),
                kills.len() as f32 / pairs.len() as f32,
                middle(1),
                middle(2),
                middle(3),
                middle(4)
            );
        }
    }
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    /// One animal that has grown for `elapsed` of 10 seconds.
    fn chamber(real: bool, reserve: f32, elapsed: f32) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(RealEnergy(real))
            .insert_resource(crate::world::WorldGrid::new(120, 120))
            .insert_resource(Time::<()>::default())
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
        app.world_mut().get_mut::<Health>(id).unwrap().current = 0.0;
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
        app.world_mut().get_mut::<Health>(id).unwrap().current = 0.0;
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
        world.insert_resource(RealEnergy(true));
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
}
