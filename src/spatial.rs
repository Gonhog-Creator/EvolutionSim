use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::components::{Creature, Energy, FoodBud, Position};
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

    /// Everything that may lie within `reach` of a point, in the same order as
    /// `query_nearby_to_vec`, from as few cells as possible. Callers must check
    /// the distance, because whole cells are returned. Animals move up to one
    /// step after the cells are filled, which `SLACK` allows for.
    pub fn query_reach_to_vec(&self, pos: Vec2, reach: f32, out: &mut Vec<Entity>) {
        /// Far more than anything moves in one step.
        const SLACK: f32 = 10.0;
        out.clear();
        let extent = Vec2::splat(reach + SLACK);
        let (left, top) = self.world_to_cell(pos - extent);
        let (right, bottom) = self.world_to_cell(pos + extent);
        for y in top..=bottom {
            for x in left..=right {
                if let Some(entities) = self.buckets.get(&(x, y)) {
                    out.extend_from_slice(entities);
                }
            }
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
    /// Species hash for creatures (`SpeciesId.0`); 0 for food buds. Lets
    /// memory formation classify neighbors without an ECS lookup.
    pub species_id: u64,
    /// Creature `energy.current / energy.max`; 0 for food buds.
    pub energy_fraction: f32,
    /// FoodBud `remaining / max_energy` (`FoodBud::fraction`); 0 for creatures.
    pub food_fraction: f32,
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

    /// Visit only cells overlapping the probe square, in row-major order.
    /// Borrow whole buckets so sensing can skip copying every candidate.
    /// Callers still check squared distance to reject the corners.
    pub(crate) fn nearby_buckets(
        &self,
        pos: Vec2,
        radius: f32,
    ) -> impl Iterator<Item = &[SensorEntry]> {
        // Round outward so a point on the range boundary is never lost to
        // floating-point subtraction when computing the exact distance.
        let extent = Vec2::splat(radius.next_up());
        let (left, top) = self.world_to_cell(pos - extent);
        let (right, bottom) = self.world_to_cell(pos + extent);
        (top..=bottom).flat_map(move |y| {
            (left..=right).filter_map(move |x| self.buckets.get(&(x, y)).map(Vec::as_slice))
        })
    }

    /// Query nearby entries into a reusable buffer.
    pub fn query_nearby(&self, pos: Vec2, radius: f32, out: &mut Vec<SensorEntry>) {
        out.clear();
        for entries in self.nearby_buckets(pos, radius) {
            out.extend_from_slice(entries);
        }
    }
}

/// Incrementally update both spatial hashes for the current tick. Entities
/// that stayed in the same grid cell since last tick cost O(1) (a no-op for
/// `SpatialHash`, a single in-place write for `SensorSpatialHash`); only
/// entities that crossed a cell boundary trigger a bucket mutation.
/// Despawned entities are cleaned up via `RemovedComponents<Position>`.
#[allow(clippy::too_many_arguments)]
pub fn rebuild_spatial_hash(
    mut spatial: ResMut<SpatialHash>,
    mut sensor_spatial: ResMut<SensorSpatialHash>,
    mut timings: ResMut<SystemTimings>,
    mut removed_positions: RemovedComponents<Position>,
    mut removed_creatures: RemovedComponents<Creature>,
    mut removed_food: RemovedComponents<FoodBud>,
    newly_inedible: Query<Entity, Added<crate::components::Inedible>>,
    query: Query<(Entity, &Position)>,
    creature_query: Query<(Entity, &Position, &crate::genome::SpeciesId, &Energy), With<Creature>>,
    food_query: Query<(Entity, &Position, &FoodBud), Without<crate::components::Inedible>>,
) {
    let _start = std::time::Instant::now();

    for entity in removed_positions.read() {
        spatial.remove(entity);
        sensor_spatial.remove(entity);
    }

    // Roles can change without losing Position (notably during corpse decay).
    // Evict before inserting so same-tick replacements get their current role.
    for entity in removed_creatures
        .read()
        .chain(removed_food.read())
        .chain(newly_inedible.iter())
    {
        sensor_spatial.remove(entity);
    }

    for (entity, pos) in query.iter() {
        spatial.insert(entity, pos.0);
    }
    spatial.prune_empty_buckets();

    for (entity, pos, species, energy) in creature_query.iter() {
        sensor_spatial.insert(SensorEntry {
            entity,
            pos: pos.0,
            is_creature: true,
            is_meat: false,
            species_id: species.0,
            energy_fraction: if energy.max > 0.0 {
                energy.current / energy.max
            } else {
                0.0
            },
            food_fraction: 0.0,
        });
    }
    for (entity, pos, bud) in food_query.iter() {
        sensor_spatial.insert(SensorEntry {
            entity,
            pos: pos.0,
            is_creature: false,
            is_meat: bud.is_meat,
            species_id: 0,
            energy_fraction: 0.0,
            food_fraction: bud.fraction(),
        });
    }
    sensor_spatial.prune_empty_buckets();

    timings.record("spatial_hash", _start.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// The narrow search finds what the wide one does, in the same order,
        /// even when everything has moved a little since the cells were filled.
        #[test]
        fn reach_search_matches_the_wide_one(
            things in proptest::collection::vec(
                ((-300.0f32..300.0, -300.0f32..300.0), (-7.0f32..7.0, -7.0f32..7.0)),
                1..80,
            ),
            at in (-300.0f32..300.0, -300.0f32..300.0),
            reach in 5.0f32..25.0,
        ) {
            let mut hash = SpatialHash::new(100.0);
            let mut now = HashMap::new();
            for (i, (p, step)) in things.iter().enumerate() {
                let entity = Entity::from_raw_u32(i as u32).unwrap();
                hash.insert(entity, Vec2::from(*p));
                now.insert(entity, Vec2::from(*p) + Vec2::from(*step));
            }
            let at = Vec2::from(at);
            let (mut wide, mut narrow) = (Vec::new(), Vec::new());
            hash.query_nearby_to_vec(at, reach, &mut wide);
            hash.query_reach_to_vec(at, reach, &mut narrow);
            wide.retain(|e| now[e].distance(at) <= reach);
            narrow.retain(|e| now[e].distance(at) <= reach);
            prop_assert_eq!(wide, narrow);
        }
    }

    proptest! {
        /// Entities inserted at random positions are all returned by a query
        /// that covers the whole area; after remove() they are gone; after a
        /// position update they appear at the new cell, not the old one.
        #[test]
        fn insert_remove_query_consistency(
            positions in proptest::collection::vec(
                (-200.0f32..200.0, -200.0f32..200.0),
                1..32,
            ),
            remove_mask in proptest::collection::vec(proptest::bool::ANY, 32),
        ) {
            let mut hash = SpatialHash::new(16.0);
            let entities: Vec<Entity> = (0..positions.len())
                .map(|i| Entity::from_raw_u32((i + 1) as u32).unwrap())
                .collect();
            for (e, &(x, y)) in entities.iter().zip(positions.iter()) {
                hash.insert(*e, Vec2::new(x, y));
            }

            // A query covering the whole area returns every inserted entity.
            let mut found = Vec::new();
            hash.query_nearby_to_vec(Vec2::ZERO, 500.0, &mut found);
            prop_assert_eq!(found.len(), positions.len());

            // Remove half the entities; they must no longer appear.
            for (i, e) in entities.iter().enumerate() {
                if remove_mask[i] {
                    hash.remove(*e);
                }
            }
            hash.query_nearby_to_vec(Vec2::ZERO, 500.0, &mut found);
            let expected = positions.len() - remove_mask[..positions.len()].iter().filter(|b| **b).count();
            prop_assert_eq!(found.len(), expected);

            // Move a kept entity to a distinct cell and verify it is queryable
            // there and not at its old cell.
            if let Some((i, e)) = entities
                .iter()
                .enumerate()
                .find(|(i, _)| !remove_mask[*i])
            {
                let new_pos = Vec2::new(10_000.0, 10_000.0);
                hash.insert(*e, new_pos);
                let mut near_old = Vec::new();
                hash.query_nearby_to_vec(
                    Vec2::new(positions[i].0, positions[i].1),
                    1.0,
                    &mut near_old,
                );
                prop_assert!(!near_old.contains(e));
                let mut near_new = Vec::new();
                hash.query_nearby_to_vec(new_pos, 1.0, &mut near_new);
                prop_assert!(near_new.contains(e));
            }
        }
    }
}
