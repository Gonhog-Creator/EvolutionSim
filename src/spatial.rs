use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::components::{Position, Creature, FoodBud};
use crate::state::SystemTimings;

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

/// Entry in the sensor spatial hash — stores everything the sensor system needs
/// without requiring an ECS lookup per neighbor.
#[derive(Clone, Copy)]
pub struct SensorEntry {
    pub entity: Entity,
    pub pos: Vec2,
    pub is_creature: bool,
}

/// Typed spatial hash for the sensor system. Stores positions inline so the
/// sensor loop avoids ECS random-access lookups. Only contains creatures and
/// food buds (not microbes), reducing iteration count.
#[derive(Resource)]
pub struct SensorSpatialHash {
    cell_size: f32,
    buckets: HashMap<(i32, i32), Vec<SensorEntry>>,
}

impl SensorSpatialHash {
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
        for bucket in self.buckets.values_mut() {
            bucket.clear();
        }
    }

    pub fn insert(&mut self, entry: SensorEntry) {
        let cell = self.world_to_cell(entry.pos);
        self.buckets.entry(cell).or_default().push(entry);
    }

    /// Query nearby entries into a reusable buffer.
    pub fn query_nearby(&self, pos: Vec2, radius: f32, out: &mut Vec<SensorEntry>) {
        out.clear();
        let center = self.world_to_cell(pos);
        let r = (radius / self.cell_size).ceil() as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                if let Some(entries) = self.buckets.get(&(center.0 + dx, center.1 + dy)) {
                    out.extend(entries.iter().copied());
                }
            }
        }
    }
}

pub fn rebuild_spatial_hash(
    mut spatial: ResMut<SpatialHash>,
    mut sensor_spatial: ResMut<SensorSpatialHash>,
    mut timings: ResMut<SystemTimings>,
    query: Query<(Entity, &Position)>,
    creature_query: Query<(Entity, &Position), With<Creature>>,
    food_query: Query<(Entity, &Position), With<FoodBud>>,
) {
    let _start = std::time::Instant::now();
    spatial.clear();
    for (entity, pos) in query.iter() {
        spatial.insert(entity, pos.0);
    }
    // Periodically remove empty buckets to prevent unbounded HashMap growth.
    if spatial.buckets.len() > spatial.buckets.values().filter(|b| !b.is_empty()).count() * 2 {
        spatial.buckets.retain(|_, b| !b.is_empty());
    }

    // Rebuild sensor-only spatial hash with inline positions.
    sensor_spatial.clear();
    for (entity, pos) in creature_query.iter() {
        sensor_spatial.insert(SensorEntry {
            entity,
            pos: pos.0,
            is_creature: true,
        });
    }
    for (entity, pos) in food_query.iter() {
        sensor_spatial.insert(SensorEntry {
            entity,
            pos: pos.0,
            is_creature: false,
        });
    }
    if sensor_spatial.buckets.len() > sensor_spatial.buckets.values().filter(|b| !b.is_empty()).count() * 2 {
        sensor_spatial.buckets.retain(|_, b| !b.is_empty());
    }
    timings.record("spatial_hash", _start.elapsed());
}
