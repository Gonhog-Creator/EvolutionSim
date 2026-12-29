//! A link that squeezes water out behind it, as small jellyfish do.
//!
//! Muscle around the hindmost link narrows it, and its tissue widens it again.
//! Both are the muscle and tissue that `chain` bends with, laid around the link
//! instead of along it, so a gene for strength means the same in both. Water
//! leaves through an opening at the back, and its momentum pushes the body. In
//! thick water the refill takes that push back. Lengths are in links, and a
//! link of length 1 and width 1 weighs 1. See `docs/research/first-bodies.md`.
use crate::genome::Link;
use crate::stroke::{DAMPING, DENSITY, DIAMETER, SPRING};
use std::f64::consts::PI;

/// Largest share of the water inside that a link can push out. An assumption.
const DEEPEST: f64 = 0.5;
/// The water inside, as a share of the link's volume, and the opening, as a
/// share of its cross-section: half a ball, open at the back like a bell.
const HOLLOW: f64 = 0.5;
const OPENING: f64 = 1.0;
/// Pressure drag of a ball on its cross-section in fast water. A slender body
/// has less, in proportion to width over length.
const BLUNT: f64 = 0.44;
/// Reynolds number of the jet at which the refill takes back half of the push.
/// Jets are known to collapse below about 10.
const THICK: f64 = 10.0;
/// Muscle shortens by at most five times its length a second, as in `stroke`,
/// and a third of the volume's share is the share of the muscle's length.
const FASTEST: f64 = 3.0 * 5.0;

/// Pull of a squeeze for each unit of strength and mass. The torque
/// `strength * width^3` of a hinge comes from half the cross-section on an arm
/// of half a width. The same half pulls around the link here.
const PULL: f64 = 16.0 / (PI * DIAMETER * DIAMETER * DIAMETER) / DENSITY / 3.0 * 0.5;
/// Tissue that resists, for each unit of stiffness and mass, from the hinge's
/// `SPRING * width^4 / length` in the same way.
const RESIST: f64 =
    SPRING * 64.0 / (PI * DIAMETER * DIAMETER * DIAMETER * DIAMETER) / DENSITY / 9.0;

/// What one step of squeezing gave: push along the link, muscle work, and
/// the pull held times its duration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Squeeze {
    pub push: f64,
    pub work: f64,
    pub held: f64,
}

/// Move `share`, the part of the water inside that is pushed out, by one step.
/// `effort` is the pull of its muscle, never negative. `viscosity` is in links
/// squared a second.
pub fn squeeze(share: &mut f64, link: &Link, effort: f64, viscosity: f64, dt: f64) -> Squeeze {
    let mass = link.trunk();
    let hole = DIAMETER * link.width * OPENING.sqrt();
    // Speed of the water for each unit of the share's own speed.
    let gear = HOLLOW * link.length / OPENING;
    let water = HOLLOW * mass;
    let muscle = PULL * mass * effort * (1.0 - *share / DEEPEST).clamp(0.0, 1.0);
    let tissue = RESIST * mass * link.stiffness;
    let pull = muscle - tissue * *share;
    // Water has to be sped up, and rubs in the opening (Sampson's law for a
    // hole in a thin wall). Tissue and muscle resist faster motion too.
    let drive = 0.5 * water * gear * gear;
    let drag =
        tissue * DAMPING / SPRING + muscle / FASTEST + 6.0 * PI * viscosity * water * gear / hole;
    let speed = 2.0 * pull / (drag + (drag * drag + 4.0 * drive * pull.abs()).sqrt());
    let before = *share;
    *share = (before + speed * dt).clamp(0.0, DEEPEST);
    let speed = (*share - before) / dt;

    let jet = gear * speed;
    let strongest = water / gear * jet * jet;
    let lost = THICK / (jet.abs() * hole / viscosity + THICK);
    Squeeze {
        push: if jet > 0.0 {
            strongest
        } else {
            -lost * strongest
        },
        work: (muscle * speed * dt).max(0.0),
        held: muscle * dt,
    }
}

/// Pressure drag along a body of this length and width that moves at `speed`.
/// `chain` knows only the friction on skin, which is enough for slender bodies.
pub fn blunt_drag(length: f64, width: f64, speed: f64) -> f64 {
    let thick = DIAMETER * width;
    let face = PI / 4.0 * thick * thick;
    -0.5 * DENSITY * BLUNT * (thick / length).min(1.0) * face * speed * speed.abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball() -> Link {
        Link {
            length: 0.6,
            width: 2.0,
            fin: 0.0,
            stiffness: 1.0,
            strength: 0.0,
            lag: 0.0,
            limb: None,
        }
    }

    /// Mean push, work, and jet energy over beats of one second.
    fn beat(viscosity: f64, effort: f64) -> [f64; 3] {
        let (mut share, dt) = (0.0, 1.0 / 120.0);
        let (mut push, mut work, mut jet) = (0.0, 0.0, 0.0);
        for k in 0..1200 {
            let on = if k % 120 < 60 { effort } else { 0.0 };
            let before = share;
            let got = squeeze(&mut share, &ball(), on, viscosity, dt);
            assert!((0.0..=DEEPEST).contains(&share));
            let speed = HOLLOW * ball().length / OPENING * (share - before) / dt;
            jet += 0.5 * HOLLOW * ball().trunk() * (share - before) * speed * speed;
            push += got.push * dt;
            work += got.work;
        }
        [push / 10.0, work / 10.0, jet / 10.0]
    }

    #[test]
    fn a_squeeze_pushes_only_with_muscle_and_in_thin_water() {
        assert_eq!(beat(0.01, 0.0), [0.0; 3]);
        let [thin, work, jet] = beat(0.001, 20.0);
        assert!(thin > 0.0 && work > jet && jet > 0.0, "{thin} {work} {jet}");
        // In honey the refill takes nearly all of it back.
        let [thick, ..] = beat(10.0, 20.0);
        assert!(thick.abs() < 0.05 * thin, "{thick} {thin}");
        // Stronger muscle pushes harder and costs more.
        let more = beat(0.001, 60.0);
        assert!(more[0] > thin && more[1] > work, "{more:?}");
    }
}
