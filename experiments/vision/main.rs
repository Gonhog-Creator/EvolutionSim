//! Run the independent selection study. No changes to the main ocean.
mod optics;
use optics::*;
fn main() {
    for (name, sky, bed, pressure) in [
        ("surface", 0.9, 0.12, 1.),
        ("reversed", 0.12, 0.9, 1.),
        ("even", 0.5, 0.5, 1.),
        ("neutral", 0.9, 0.12, 0.),
    ] {
        let mut totals = [0.; 2];
        let mut positive = 0;
        let scene = Scene {
            sky,
            bed,
            pressure,
            ..Scene::default()
        };
        for seed in 1..=32 {
            let mut study = Study::new(seed);
            for _ in 0..150 {
                study.step(scene);
            }
            let f = study.mean();
            let v = scene.observe(f, 1., 1.);
            assert!(v.body.is_finite() && v.background.is_finite());
            totals[0] += f.back / 32.;
            totals[1] += f.belly / 32.;
            positive += usize::from(f.belly > f.back);
        }
        println!(
            "{name}: back {:.3}, belly {:.3}, lighter belly {positive}/32",
            totals[0], totals[1]
        );
    }
}
