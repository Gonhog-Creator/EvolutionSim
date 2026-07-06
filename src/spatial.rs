use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::components::{Creature, FoodBud, Position};
use crate::state::SystemTimings;

/// Spatial hash grid for O(1) neighbor queries.
/// Incrementally maintained: `insert` tracks each entity's current cell and
/// only mutates buckets when an entity actually crosses into a new cell,
/// instead of clearing and re-inserting every entity every tick.
#[derive(Resource)]
pub struct SpatialHash {
    cell_size: f32,
    buckets: HashMap<(i32, i32), Vec<Entity>>,
    /// Tracks where each currently-known entity lives: its cell and its index
    /// within that cell's bucket Vec (kept valid across `swap_remove`s).
    locations: HashMap<Entity, ((i32, i32), usize)>,
}

impl SpatialHash {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size,
            buckets: HashMap::new(),
            locations: HashMap::new(),
        }
    }

    fn world_to_cell(&self, pos: Vec2) -> (i32, i32) {
        (
            (pos.x / self.cell_size).floor() as i32,
            (pos.y / self.cell_size).floor() as i32,
        )
    }

    #[allow(dead_code)]
    pub fn clear(&mut self) {
        for bucket in self.buckets.values_mut() {
            bucket.clear();
        }
        self.locations.clear();
    }

    /// Insert a new entity or update an existing one's position. If the
    /// entity's cell hasn't changed since the last call, this is a no-op —
    /// the common case each tick since per-frame displacement is usually much
    /// smaller than `cell_size`.
    pub fn insert(&mut self, entity: Entity, pos: Vec2) {
        let new_cell = self.world_to_cell(pos);
        if let Some(&(old_cell, idx)) = self.locations.get(&entity) {
            if old_cell == new_cell {
                return;
            }
            self.remove_from_bucket(old_cell, idx);
        }
        let bucket = self.buckets.entry(new_cell).or_default();
        let new_idx = bucket.len();
        bucket.push(entity);
        self.locations.insert(entity, (new_cell, new_idx));
    }

    /// Remove an entity entirely (e.g. on despawn).
    pub fn remove(&mut self, entity: Entity) {
        if let Some((cell, idx)) = self.locations.remove(&entity) {
            self.remove_from_bucket(cell, idx);
        }
    }

    /// Swap-remove `idx` from `cell`'s bucket and fix up the location entry of
    /// whichever entity got swapped into that slot.
    fn remove_from_bucket(&mut self, cell: (i32, i32), idx: usize) {
        if let Some(bucket) = self.buckets.get_mut(&cell) {
            bucket.swap_remove(idx);
            if idx < bucket.len() {
                let moved_entity = bucket[idx];
                if let Some(loc) = self.locations.get_mut(&moved_entity) {
                    loc.1 = idx;
                }
            }
        }
    }

    /// Drop bucket entries left empty by removals so the HashMap doesn't grow
    /// unbounded as entities wander across a large world.
    pub fn prune_empty_buckets(&mut self) {
        if self.buckets.len() > self.buckets.values().filter(|b| !b.is_empty()).count() * 2 {
            self.buckets.retain(|_, b| !b.is_empty());
        }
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
    /// True for meat food buds, false for plants and creatures. Used to boost
    /// chemoreception so predators can find meat from farther away.
    pub is_meat: bool,
}

/// Typed spatial hash for the sensor system. Stores positions inline so the
/// sensor loop avoids ECS random-access lookups. Only contains creatures and
/// food buds (not microbes), reducing iteration count.
///
/// Incrementally maintained like `SpatialHash`: an entity that stays in the
/// same cell gets its cached position updated in place (O(1) index write)
/// instead of the whole hash being cleared and rebuilt every tick.
#[derive(Resource)]
pub struct SensorSpatialHash {
    cell_size: f32,
    buckets: HashMap<(i32, i32), Vec<SensorEntry>>,
    locations: HashMap<Entity, ((i32, i32), usize)>,
}

impl SensorSpatialHash {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size,
            buckets: HashMap::new(),
            locations: HashMap::new(),
        }
    }

    fn world_to_cell(&self, pos: Vec2) -> (i32, i32) {
        (
            (pos.x / self.cell_size).floor() as i32,
            (pos.y / self.cell_size).floor() as i32,
        )
    }

    #[allow(dead_code)]
    pub fn clear(&mut self) {
        for bucket in self.buckets.values_mut() {
            bucket.clear();
        }
        self.locations.clear();
    }

    /// Insert a new entity or refresh an existing one's cached position.
    pub fn insert(&mut self, entry: SensorEntry) {
        let new_cell = self.world_to_cell(entry.pos);
        if let Some(&(old_cell, idx)) = self.locations.get(&entry.entity) {
            if old_cell == new_cell {
                if let Some(bucket) = self.buckets.get_mut(&old_cell) {
                    bucket[idx] = entry;
                }
                return;
            }
            self.remove_from_bucket(old_cell, idx);
        }
        let bucket = self.buckets.entry(new_cell).or_default();
        let new_idx = bucket.len();
        let entity = entry.entity;
        bucket.push(entry);
        self.locations.insert(entity, (new_cell, new_idx));
    }

    /// Remove an entity entirely (e.g. on despawn).
    pub fn remove(&mut self, entity: Entity) {
        if let Some((cell, idx)) = self.locations.remove(&entity) {
            self.remove_from_bucket(cell, idx);
        }
    }

    fn remove_from_bucket(&mut self, cell: (i32, i32), idx: usize) {
        if let Some(bucket) = self.buckets.get_mut(&cell) {
            bucket.swap_remove(idx);
            if idx < bucket.len() {
                let moved_entity = bucket[idx].entity;
                if let Some(loc) = self.locations.get_mut(&moved_entity) {
                    loc.1 = idx;
                }
            }
        }
    }

    /// Drop bucket entries left empty by removals so the HashMap doesn't grow
    /// unbounded as entities wander across a large world.
    pub fn prune_empty_buckets(&mut self) {
        if self.buckets.len() > self.buckets.values().filter(|b| !b.is_empty()).count() * 2 {
            self.buckets.retain(|_, b| !b.is_empty());
        }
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

/// Incrementally update both spatial hashes for the current tick. Entities
/// that stayed in the same grid cell since last tick cost O(1) (a no-op for
/// `SpatialHash`, a single in-place write for `SensorSpatialHash`); only
/// entities that crossed a cell boundary trigger a bucket mutation.
/// Despawned entities are cleaned up via `RemovedComponents<Position>`.
pub fn rebuild_spatial_hash(
    mut spatial: ResMut<SpatialHash>,
    mut sensor_spatial: ResMut<SensorSpatialHash>,
    mut timings: ResMut<SystemTimings>,
    mut removed_positions: RemovedComponents<Position>,
    query: Query<(Entity, &Position)>,
    creature_query: Query<(Entity, &Position), With<Creature>>,
    food_query: Query<(Entity, &Position, &FoodBud)>,
) {
    let _start = std::time::Instant::now();

    for entity in removed_positions.read() {
        spatial.remove(entity);
        sensor_spatial.remove(entity);
    }

    for (entity, pos) in query.iter() {
        spatial.insert(entity, pos.0);
    }
    spatial.prune_empty_buckets();

    for (entity, pos) in creature_query.iter() {
        sensor_spatial.insert(SensorEntry {
            entity,
            pos: pos.0,
            is_creature: true,
            is_meat: false,
        });
    }
    for (entity, pos, bud) in food_query.iter() {
        sensor_spatial.insert(SensorEntry {
            entity,
            pos: pos.0,
            is_creature: false,
            is_meat: bud.is_meat,
        });
    }
    sensor_spatial.prune_empty_buckets();

    timings.record("spatial_hash", _start.elapsed());
}
