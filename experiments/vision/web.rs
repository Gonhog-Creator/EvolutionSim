//! Browser interface for the same model that runs the batch experiment.
mod optics;
#[path = "../ocean/swimmer.rs"]
mod swimmer;
use optics::*;
use std::cell::RefCell;
use swimmer::Swimmer;
thread_local! {
    static STUDY:RefCell<Study>=RefCell::new(Study::new(42));
    static SCENE:RefCell<Scene>=RefCell::new(Scene::default());
    static BODY:RefCell<Swimmer>=RefCell::new(Swimmer::default());
}
#[unsafe(no_mangle)]
pub fn reset(seed: u32) {
    STUDY.with_borrow_mut(|s| *s = Study::new(seed));
}
#[unsafe(no_mangle)]
pub fn scene(sky: f32, bed: f32, haze: f32, pressure: f32) {
    SCENE.with_borrow_mut(|s| {
        *s = Scene {
            sky,
            bed,
            haze,
            pressure,
        }
    });
}
#[unsafe(no_mangle)]
pub fn advance() {
    SCENE.with_borrow(|e| STUDY.with_borrow_mut(|s| s.step(*e)));
}
#[unsafe(no_mangle)]
pub fn value(i: usize) -> f32 {
    STUDY.with_borrow(|s| {
        if i == 2 {
            return s.generation as f32;
        }
        let skin = if i < 2 {
            s.mean()
        } else {
            s.population[(i - 3) / 2]
        };
        if i == 0 || i > 2 && i % 2 == 1 {
            skin.back
        } else {
            skin.belly
        }
    })
}
#[unsafe(no_mangle)]
pub fn see(i: u32, back: f32, belly: f32, above: f32, range: f32) -> f32 {
    SCENE.with_borrow(|s| {
        let v = s.observe(Skin { back, belly }, above, range);
        match i {
            0 => v.body,
            1 => v.background,
            _ => v.detection,
        }
    })
}
#[unsafe(no_mangle)]
pub fn swim(t: f64) {
    BODY.with_borrow_mut(|b| {
        b.step([5. * t.sin(), 6. * (t + 1.15).sin()]);
    });
}
#[unsafe(no_mangle)]
pub fn position(i: usize) -> f64 {
    BODY.with_borrow(|b| b.joints()[i / 2][i % 2] - if i.is_multiple_of(2) { b.x } else { b.y })
}
