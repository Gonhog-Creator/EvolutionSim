use bevy::prelude::*;
use std::collections::HashMap;

use crate::components::Position;

/// Spatial hash grid for O(1) neighbor queries.
/// Rebuilt every fixed update (incremental updates can come later if profiling demands).
#[derive(Resource)]
pub struct SpatialHash {
    cell_size: f32,
    buckets: HashMap<(i32, i32), Vec<Entity>>,
}

impl SpatialHash {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size,
            buckets: HashMap::new(),
        }
    }

    fn world_to_cell(&self, pos: Vec2) -> (i32, i32) {
        (
            (pos.x / self.cell_size).floor() as i32,
            (pos.y / self.cell_size).floor() as i32,
        )
    }

    pub fn clear(&mut self) {
        // Keep allocated bucket Vecs to avoid churn.
        for bucket in self.buckets.values_mut() {
            bucket.clear();
        }
    }

    pub fn insert(&mut self, entity: Entity, pos: Vec2) {
        let cell = self.world_to_cell(pos);
        self.buckets.entry(cell).or_default().push(entity);
    }

    /// All entities in cells overlapping a circle of `radius` around `pos`.
    /// Callers must still distance-check candidates.
    #[allow(dead_code)]
    pub fn query_nearby(&self, pos: Vec2, radius: f32) -> Vec<Entity> {
        let mut out = Vec::new();
        self.query_nearby_to_vec(pos, radius, &mut out);
        out
    }

    /// Same as `query_nearby` but writes into an existing buffer to avoid allocation.
    pub fn query_nearby_to_vec(&self, pos: Vec2, radius: f32, out: &mut Vec<Entity>) {
        out.clear();
        let center = self.world_to_cell(pos);
        let r = (radius / self.cell_size).ceil() as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                if let Some(entities) = self.buckets.get(&(center.0 + dx, center.1 + dy)) {
                    out.extend(entities.iter().copied());
                }
            }
        }
    }
}

pub fn rebuild_spatial_hash(
    mut spatial: ResMut<SpatialHash>,
    query: Query<(Entity, &Position)>,
) {
    spatial.clear();
    for (entity, pos) in query.iter() {
        spatial.insert(entity, pos.0);
    }
}

/// Query all entities within radius of a position using spatial hash.
#[allow(dead_code)]
pub fn query_entities_nearby(
    spatial: &SpatialHash,
    pos: Vec2,
    radius: f32,
) -> Vec<Entity> {
    spatial.query_nearby(pos, radius)
}
