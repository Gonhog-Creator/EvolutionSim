//! Archive a replay's inherited bodies and controllers outside the fixed schedule.
use super::*;
use crate::components::{Age, CreatureBrain, CreatureGenome};
use std::path::Path;

mod chamber;

#[derive(serde::Serialize, serde::Deserialize)]
struct Donor {
    line: Lineage,
    genome: Vec<u8>,
    brain: CreatureBrain,
    age: f32,
    reserve: f32,
    position: [f32; 2],
}

pub(super) fn record(world: &mut World, folder: &Path, tick: u64) {
    let mut q = world.query_filtered::<(
        &Lineage,
        &CreatureGenome,
        &CreatureBrain,
        &Age,
        &Energy,
        &Position,
    ), With<Creature>>();
    let mut donors = Vec::new();
    for (line, body, brain, age, energy, position) in q.iter(world) {
        let mut brain = brain.clone();
        match &mut brain {
            CreatureBrain::Fixed(b) => b.reset_latch_state(),
            CreatureBrain::Neat(b) => b.reset_state(),
        }
        donors.push(Donor {
            line: *line,
            genome: body.0.to_bytes(),
            brain,
            age: age.0,
            reserve: energy.current,
            position: position.0.to_array(),
        });
    }
    donors.sort_by_key(|d| d.line.id);
    std::fs::create_dir_all(folder).unwrap();
    let file = folder.join(format!("donors-{tick}.ron"));
    let data = ron::to_string(&donors).unwrap();
    let roundtrip: Vec<Donor> = ron::from_str(&data).unwrap();
    assert_eq!(donors.len(), roundtrip.len());
    std::fs::write(file, data).unwrap();
}
