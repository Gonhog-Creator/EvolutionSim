//! One equal-volume, well-mixed game patch. See docs/cycles.md for assumptions.
//! All pools are amounts, not display concentrations. No random draws or I/O.

/// Fixed C:P for all organic matter in this prototype.
pub const C_PER_P: f64 = 106.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Patch {
    /// Dissolved inorganic carbon (C).
    pub dic: f64,
    /// Dissolved molecular oxygen (O2).
    pub oxygen: f64,
    /// Dissolved phosphate (P).
    pub phosphate: f64,
    /// Oxygenic producers (organic C).
    pub photo: f64,
    /// Aerobic chemical producers (organic C).
    pub chemo: f64,
    /// Dead organic matter (organic C).
    pub detritus: f64,
    /// Reducing capacity, measured as C that can be fixed. Supplied separately.
    pub donor: f64,
}

/// Integrated amounts for one step. Gas imports are positive, exports negative.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flux {
    pub fixed_photo: f64,
    pub fixed_chemo: f64,
    pub respiration: f64,
    pub decay: f64,
    pub mortality: f64,
    pub gas_o2: f64,
    pub gas_c: f64,
}

/// Share one limited resource without favoring the first consumer in a loop.
fn fraction(available: f64, demand: f64) -> f64 {
    if demand > available {
        available / demand
    } else {
        1.0
    }
}

impl Patch {
    /// Dimensionless test fixture for a 120-second game day.
    pub fn example() -> Self {
        Self {
            dic: 80.0,
            oxygen: 20.0,
            phosphate: 0.3,
            photo: 8.0,
            chemo: 4.0,
            detritus: 3.0,
            donor: 15.0,
        }
    }

    pub fn carbon(&self) -> f64 {
        self.dic + self.photo + self.chemo + self.detritus
    }

    pub fn phosphorus(&self) -> f64 {
        self.phosphate + (self.photo + self.chemo + self.detritus) / C_PER_P
    }

    pub fn valid(&self) -> bool {
        [
            self.dic,
            self.oxygen,
            self.phosphate,
            self.photo,
            self.chemo,
            self.detritus,
            self.donor,
            self.carbon(),
            self.phosphorus(),
        ]
        .into_iter()
        .all(|x| x.is_finite() && x >= 0.0)
    }

    /// Advance 0..=1 simulated seconds with normalized light in 0..=1.
    /// Panics on invalid inputs. Use repeated fixed ticks for fast-forward.
    pub fn step(&mut self, dt: f64, light: f64, surface: bool) -> Flux {
        assert!(self.valid() && (0.0..=1.0).contains(&dt) && (0.0..=1.0).contains(&light));

        // Both guilds request the same C and P supply. Resource allocation uses
        // starting inventories. New oxygen and recycled nutrients wait one tick.
        let budget = self.dic.min(self.phosphate * C_PER_P);
        let want_photo = self.photo * 0.012 * light * dt;
        let want_chemo = (self.chemo * 0.006 * dt).min(self.donor);
        let share = fraction(budget, want_photo + want_chemo);
        let reserved = want_chemo * share;

        // The chosen chemo route consumes oxygen, as do both guilds' maintenance
        // and the implicit aerobic decomposers. Anoxia stops these processes.
        let living = self.photo + self.chemo;
        let maintenance = 0.002 * dt;
        let want_decay = self.detritus * 0.007 * dt;
        let aerobic = fraction(self.oxygen, reserved + living * maintenance + want_decay);
        let fixed_chemo = reserved * aerobic;
        // Unused chemo allocation is still available for light-driven growth.
        let fixed_photo = want_photo.min((budget - fixed_chemo).max(0.0));
        let fixed = fixed_photo + fixed_chemo;
        let resp_fraction = maintenance * aerobic;
        let respiration = living * resp_fraction;
        let decay = want_decay * aerobic;
        let recycled = respiration + decay;
        let loss_fraction = 0.001 * dt;
        let mortality = living * loss_fraction;

        // Bounds above enforce availability. max(0) removes subtraction roundoff.
        self.photo += fixed_photo - self.photo * (resp_fraction + loss_fraction);
        self.chemo += fixed_chemo - self.chemo * (resp_fraction + loss_fraction);
        self.detritus += mortality - decay;
        self.dic = (self.dic - fixed).max(0.0) + recycled;
        self.phosphate = (self.phosphate - fixed / C_PER_P).max(0.0) + recycled / C_PER_P;
        self.oxygen = (self.oxygen - fixed_chemo - recycled).max(0.0) + fixed_photo;
        self.donor = (self.donor - fixed_chemo).max(0.0);

        // Surface exchanges with an external reservoir. DIC relaxation is a
        // carbonate-system shortcut. Both transfers are explicit in the ledger.
        let exchange = if surface { 0.01 * dt } else { 0.0 };
        let gas_o2 = exchange * (20.0 - self.oxygen);
        let gas_c = exchange * (80.0 - self.dic);
        self.oxygen += gas_o2;
        self.dic += gas_c;
        debug_assert!(self.valid());
        Flux {
            fixed_photo,
            fixed_chemo,
            respiration,
            decay,
            mortality,
            gas_o2,
            gas_c,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!(
            (a - b).abs() <= 1e-10 * (1.0 + a.abs() + b.abs()),
            "{a} != {b}"
        );
    }

    #[test]
    fn closed_and_open_ledgers_over_many_days() {
        for surface in [false, true] {
            let initial = Patch::example();
            let mut patch = initial;
            let mut carbon = initial.carbon();
            let mut oxygen = initial.oxygen;
            let mut donor = initial.donor;
            for tick in 0..120_000 {
                let light = if tick % 1200 < 600 { 1.0 } else { 0.0 };
                let before = patch;
                let f = patch.step(0.1, light, surface);
                assert!(patch.valid());
                if !surface {
                    assert_eq!((f.gas_c, f.gas_o2), (0.0, 0.0));
                }
                carbon += f.gas_c;
                oxygen += f.gas_o2 + f.fixed_photo - f.fixed_chemo - f.respiration - f.decay;
                donor -= f.fixed_chemo;
                close(patch.carbon(), carbon);
                close(patch.phosphorus(), initial.phosphorus());
                close(patch.oxygen, oxygen);
                close(patch.donor, donor);
                close(patch.detritus, before.detritus + f.mortality - f.decay);
            }
        }
    }

    #[test]
    fn first_closed_day_matches_independent_reference() {
        let mut p = Patch::example();
        for _ in 0..600 {
            p.step(0.1, 1.0, false);
        }
        close(p.oxygen, 23.07476535940927);
        for _ in 0..600 {
            p.step(0.1, 0.0, false);
        }
        close(p.oxygen, 17.919442639185597);
        close(p.dic, 75.14852484341688);
        close(p.phosphate, 0.25423136644732774);
    }

    #[test]
    fn nothing_from_nothing_and_no_free_phosphate() {
        let mut empty = Patch::default();
        assert_eq!(empty.step(1.0, 1.0, false), Flux::default());
        let mut patch = Patch::example();
        let start = patch;
        assert_eq!(patch.step(0.0, 1.0, true), Flux::default());
        assert_eq!(patch, start);
        for (dic, phosphate) in [(0.0, 1.0), (10.0, 0.0)] {
            let mut limited = Patch {
                dic,
                phosphate,
                ..start
            };
            let f = limited.step(1.0, 1.0, false);
            assert_eq!(f.fixed_photo + f.fixed_chemo, 0.0);
            assert!(limited.phosphate > phosphate && limited.dic > dic);
        }
    }

    #[test]
    fn shared_supply_and_finite_donor() {
        let mut patch = Patch::example();
        patch.dic = 0.06;
        let f = patch.step(1.0, 1.0, false);
        close(f.fixed_photo, 0.048);
        close(f.fixed_chemo, 0.012);
        patch.donor = 0.001;
        let f = patch.step(1.0, 0.0, false);
        close(f.fixed_chemo, 0.001);
        assert_eq!(f.fixed_photo, 0.0);
        assert_eq!(patch.step(1.0, 0.0, false).fixed_chemo, 0.0);
    }

    #[test]
    fn light_recovers_oxygen_and_anoxia_preserves_detritus() {
        let mut patch = Patch::example();
        patch.oxygen = 0.0;
        let f = patch.step(1.0, 0.0, false);
        assert_eq!(f.fixed_chemo + f.decay + f.respiration, 0.0);
        assert!(f.mortality > 0.0);
        let f = patch.step(1.0, 1.0, false);
        assert!(patch.oxygen > 0.0);
        close(patch.oxygen, f.fixed_photo);
        patch.oxygen = 0.001;
        let f = patch.step(1.0, 0.0, false);
        assert!(f.fixed_chemo > 0.0 && f.decay > 0.0 && f.respiration > 0.0);
        close(f.fixed_chemo + f.decay + f.respiration, 0.001);
        close(patch.oxygen, 0.0);
    }

    #[test]
    fn surface_transfer_has_both_signs() {
        let mut p = Patch {
            dic: 90.0,
            ..Patch::default()
        };
        let f = p.step(1.0, 0.0, true);
        close(f.gas_c, -0.1);
        close(f.gas_o2, 0.2);
        close(p.dic, 89.9);
        close(p.oxygen, 0.2);
    }

    #[test]
    #[should_panic]
    fn refuses_nonfinite_inputs() {
        Patch::example().step(0.1, f64::NAN, false);
    }
}
