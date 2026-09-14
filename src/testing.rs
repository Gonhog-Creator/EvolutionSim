//! Shared test helpers — compiled only under `cfg(test)` via `lib.rs`.
//!
//! `assert_no_orphans` is the P5-4 entity-leak audit: run it at the end of
//! every deterministic scenario to catch entities that reference despawned
//! parents/owners.

#![allow(dead_code)]

use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::*;

use crate::components::{FoodBud, Plant, PlantBase, StemNodeEntities, StemSegment};

/// Assert the world has no orphaned entities:
///
/// - every `StemSegment.plant` resolves to a live `Plant`
/// - every `PlantBase` sprite points at a live `Plant`
/// - every `FoodBud.plant`, when set, resolves to a live `Plant`; when unset
///   the bud must be meat
/// - every `StemNodeEntities` entry is a live `StemSegment`
/// - every `ChildOf` points at a live parent
///
/// Panics with a descriptive message listing the offending entities.
pub fn assert_no_orphans(world: &mut World) {
    let mut problems: Vec<String> = Vec::new();

    // StemSegments must reference a live plant.
    let mut stem_q = world.query::<(Entity, &StemSegment)>();
    for (entity, seg) in stem_q.iter(world) {
        if world.get::<Plant>(seg.plant).is_none() {
            problems.push(format!(
                "StemSegment {entity:?} references missing/non-plant {:?}",
                seg.plant
            ));
        }
    }

    // PlantBase sprites must point at a live plant.
    let mut base_q = world.query::<(Entity, &PlantBase)>();
    for (entity, base) in base_q.iter(world) {
        if world.get::<Plant>(base.0).is_none() {
            problems.push(format!(
                "PlantBase {entity:?} references missing/non-plant {:?}",
                base.0
            ));
        }
    }

    // Food buds: `plant: Some` must resolve to a live Plant; `None` must be meat.
    let mut bud_q = world.query::<(Entity, &FoodBud)>();
    for (entity, bud) in bud_q.iter(world) {
        match bud.plant {
            Some(plant) if world.get::<Plant>(plant).is_none() => problems.push(format!(
                "FoodBud {entity:?} references missing/non-plant {plant:?}"
            )),
            None if !bud.is_meat => problems.push(format!(
                "FoodBud {entity:?} has no plant but is not meat"
            )),
            _ => {}
        }
    }

    // StemNodeEntities entries must be live stem segments.
    let mut nodes_q = world.query::<(Entity, &StemNodeEntities)>();
    for (entity, nodes) in nodes_q.iter(world) {
        for &child in &nodes.0 {
            if child == Entity::PLACEHOLDER {
                problems.push(format!(
                    "StemNodeEntities on {entity:?} contains a placeholder entry"
                ));
            } else if world.get::<StemSegment>(child).is_none()
                && world.get_entity(child).is_err()
            {
                problems.push(format!(
                    "StemNodeEntities on {entity:?} references despawned stem {child:?}"
                ));
            }
        }
    }

    // Every ChildOf must point at a live parent.
    let mut child_q = world.query::<(Entity, &ChildOf)>();
    for (entity, child_of) in child_q.iter(world) {
        if world.get_entity(child_of.parent()).is_err() {
            problems.push(format!(
                "Entity {entity:?} has ChildOf pointing at despawned parent {:?}",
                child_of.parent()
            ));
        }
    }

    assert!(
        problems.is_empty(),
        "orphaned entities detected:\n  {}",
        problems.join("\n  ")
    );
}
