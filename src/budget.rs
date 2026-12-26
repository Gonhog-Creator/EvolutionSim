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

    #[test]
    fn growing_up_is_paid_from_the_reserve() {
        for real in [false, true] {
            let (mut app, id) = chamber(real, 60.0, 0.0);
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
