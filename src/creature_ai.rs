use std::collections::BinaryHeap;
use std::cmp::Ordering;

use bevy::prelude::*;

use crate::components::*;
use crate::config::Settings;
use crate::neural::{N_INPUTS, N_OUTPUTS};
use crate::spatial::SpatialHash;
use crate::state::SimSpeed;
use crate::world::{WorldGrid, flags, TileKind};

// ============================================================================
// SENSOR SYSTEM — Per-creature perception of the world
// ============================================================================

/// Maximum distance a creature can "see" or sense.
const SENSOR_RANGE: f32 = 150.0;
const WALL_SENSE_RANGE_TILES: usize = 8;
const NUM_SENSORS: usize = N_INPUTS;

/// Fixed-size sensor array populated each tick before the neural step.
/// Index layout is stable; adding new sensors appends at the end.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct SensorArray {
    pub data: [f32; NUM_SENSORS],
}

impl SensorArray {
    pub fn wall_left(&self) -> f32 { self.data[0] }
    pub fn wall_right(&self) -> f32 { self.data[1] }
    pub fn wall_up(&self) -> f32 { self.data[2] }
    pub fn wall_down(&self) -> f32 { self.data[3] }
    pub fn food_dir_x(&self) -> f32 { self.data[4] }
    pub fn food_dir_y(&self) -> f32 { self.data[5] }
    pub fn food_dist_inv(&self) -> f32 { self.data[6] }
    pub fn creature_dir_x(&self) -> f32 { self.data[7] }
    pub fn creature_dir_y(&self) -> f32 { self.data[8] }
    pub fn creature_dist_inv(&self) -> f32 { self.data[9] }
    pub fn creature_count_near(&self) -> f32 { self.data[10] }
    pub fn nutrient_grad_x(&self) -> f32 { self.data[11] }
    pub fn nutrient_grad_y(&self) -> f32 { self.data[12] }
    pub fn temperature_norm(&self) -> f32 { self.data[13] }
    pub fn oxygen_norm(&self) -> f32 { self.data[14] }
    pub fn energy_norm(&self) -> f32 { self.data[15] }
    pub fn thermal_delta(&self) -> f32 { self.data[16] }
    pub fn age_norm(&self) -> f32 { self.data[17] }
    pub fn depth_norm(&self) -> f32 { self.data[18] }
    pub fn noise(&self) -> f32 { self.data[19] }
}

/// Populate sensor arrays for every creature. Runs before neural AI.
pub fn sensor_system(
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    spatial: Res<SpatialHash>,
    creature_query: Query<(Entity, &Position, &Energy, &Age, &BoundingBox, &CreaturePhenotype), With<Creature>>,
    food_query: Query<(Entity, &Position), With<FoodBud>>,
    all_creature_query: Query<(Entity, &Position), With<Creature>>,
    mut sensor_query: Query<&mut SensorArray>,
    mut nearby_buf: Local<Vec<Entity>>,
) {
    let w = grid.width;
    let h = grid.height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (entity, pos, energy, age, _bbox, phenotype) in creature_query.iter() {
        let Ok(mut sensor) = sensor_query.get_mut(entity) else { continue };
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);

        // --- Wall sensors (distance to solid in 4 directions) ---
        let max_f = WALL_SENSE_RANGE_TILES as f32;
        let mut left_steps = WALL_SENSE_RANGE_TILES;
        for i in 1..=WALL_SENSE_RANGE_TILES {
            if tx < i || grid.tile(tx - i, ty).kind.is_solid() {
                left_steps = i - 1;
                break;
            }
        }
        let mut right_steps = WALL_SENSE_RANGE_TILES;
        for i in 1..=WALL_SENSE_RANGE_TILES {
            if tx + i >= w || grid.tile(tx + i, ty).kind.is_solid() {
                right_steps = i - 1;
                break;
            }
        }
        let mut down_steps = WALL_SENSE_RANGE_TILES;
        for i in 1..=WALL_SENSE_RANGE_TILES {
            if ty < i || grid.tile(tx, ty - i).kind.is_solid() {
                down_steps = i - 1;
                break;
            }
        }
        let mut up_steps = WALL_SENSE_RANGE_TILES;
        for i in 1..=WALL_SENSE_RANGE_TILES {
            if ty + i >= h || grid.tile(tx, ty + i).kind.is_solid() {
                up_steps = i - 1;
                break;
            }
        }
        sensor.data[0] = (left_steps as f32 / max_f).clamp(0.0, 1.0);
        sensor.data[1] = (right_steps as f32 / max_f).clamp(0.0, 1.0);
        sensor.data[2] = (up_steps as f32 / max_f).clamp(0.0, 1.0);
        sensor.data[3] = (down_steps as f32 / max_f).clamp(0.0, 1.0);

        // --- Food sensors (nearest food bud or creature, depending on diet) ---
        spatial.query_nearby_to_vec(pos.0, SENSOR_RANGE, &mut nearby_buf);
        let mut nearest_food_dir = Vec2::ZERO;
        let mut nearest_food_dist = f32::INFINITY;

        let is_carnivore = phenotype.0.diet == crate::genome::Diet::Carnivore;
        let is_omnivore = phenotype.0.diet == crate::genome::Diet::Omnivore;

        for &bud_entity in nearby_buf.iter() {
            if bud_entity == entity { continue; }

            if is_carnivore {
                // Carnivores: creatures are food.
                if let Ok((_, other_pos)) = all_creature_query.get(bud_entity) {
                    let d = pos.0.distance(other_pos.0);
                    if d < nearest_food_dist {
                        nearest_food_dist = d;
                        nearest_food_dir = (other_pos.0 - pos.0).normalize_or_zero();
                    }
                }
            } else if is_omnivore {
                // Omnivores: nearest of food bud or creature.
                if let Ok((_, bud_pos)) = food_query.get(bud_entity) {
                    let d = pos.0.distance(bud_pos.0);
                    if d < nearest_food_dist {
                        nearest_food_dist = d;
                        nearest_food_dir = (bud_pos.0 - pos.0).normalize_or_zero();
                    }
                }
                if let Ok((_, other_pos)) = all_creature_query.get(bud_entity) {
                    let d = pos.0.distance(other_pos.0);
                    if d < nearest_food_dist {
                        nearest_food_dist = d;
                        nearest_food_dir = (other_pos.0 - pos.0).normalize_or_zero();
                    }
                }
            } else {
                // Herbivores: only food buds.
                if let Ok((_, bud_pos)) = food_query.get(bud_entity) {
                    let d = pos.0.distance(bud_pos.0);
                    if d < nearest_food_dist {
                        nearest_food_dist = d;
                        nearest_food_dir = (bud_pos.0 - pos.0).normalize_or_zero();
                    }
                }
            }
        }
        sensor.data[4] = nearest_food_dir.x;
        sensor.data[5] = nearest_food_dir.y;
        sensor.data[6] = if nearest_food_dist.is_finite() {
            (1.0 / (1.0 + nearest_food_dist / 100.0)).clamp(0.0, 1.0)
        } else { 0.0 };

        // --- Creature sensors (nearest other creature) ---
        let mut nearest_creature_dir = Vec2::ZERO;
        let mut nearest_creature_dist = f32::INFINITY;
        let mut nearby_count = 0usize;
        for &other in nearby_buf.iter() {
            if other == entity { continue; }
            if let Ok((_, other_pos)) = all_creature_query.get(other) {
                let d = pos.0.distance(other_pos.0);
                if d < SENSOR_RANGE {
                    nearby_count += 1;
                    if d < nearest_creature_dist {
                        nearest_creature_dist = d;
                        nearest_creature_dir = (other_pos.0 - pos.0).normalize_or_zero();
                    }
                }
            }
        }
        sensor.data[7] = nearest_creature_dir.x;
        sensor.data[8] = nearest_creature_dir.y;
        sensor.data[9] = if nearest_creature_dist.is_finite() {
            (1.0 / (1.0 + nearest_creature_dist / 100.0)).clamp(0.0, 1.0)
        } else { 0.0 };
        sensor.data[10] = (nearby_count as f32 / 10.0).clamp(0.0, 1.0);

        // --- Nutrient gradient ---
        let nutrient_left = if tx > 0 { grid.tile(tx - 1, ty).nutrients } else { 0.0 };
        let nutrient_right = if tx + 1 < w { grid.tile(tx + 1, ty).nutrients } else { 0.0 };
        let nutrient_down = if ty > 0 { grid.tile(tx, ty - 1).nutrients } else { 0.0 };
        let nutrient_up = if ty + 1 < h { grid.tile(tx, ty + 1).nutrients } else { 0.0 };
        sensor.data[11] = ((nutrient_right - nutrient_left) * 0.5).clamp(-1.0, 1.0);
        sensor.data[12] = ((nutrient_up - nutrient_down) * 0.5).clamp(-1.0, 1.0);

        // --- Tile state ---
        let tile = grid.tile(tx, ty);
        sensor.data[13] = (tile.temperature / 40.0).clamp(0.0, 1.0);
        let sat = crate::world::do_saturation(tile.temperature).max(0.001);
        sensor.data[14] = (tile.oxygen / sat).clamp(0.0, 1.0);
        sensor.data[15] = (energy.current / energy.max).clamp(0.0, 1.0);
        sensor.data[16] = ((tile.temperature - phenotype.0.thermal_pref) / 40.0).clamp(-1.0, 1.0);
        sensor.data[17] = (age.0 / 120.0).clamp(0.0, 1.0);
        sensor.data[18] = (tile.depth / 100.0).clamp(0.0, 1.0);

        // --- Noise (deterministic per creature based on entity id) ---
        sensor.data[19] = ((entity.to_bits() as f32 * 0.1).sin() * 0.2).clamp(-0.2, 0.2);
    }
}

// ============================================================================
// BEHAVIOR SYSTEM — Steering behaviors mixed by neural weights
// ============================================================================

/// Number of behavior outputs from the neural network.
pub const N_BEHAVIORS: usize = N_OUTPUTS;

/// Behavior index mapping (stable — append new behaviors at the end).
pub mod behavior {
    pub const SEEK_FOOD: usize = 0;
    pub const FLEE_CREATURES: usize = 1;
    pub const WANDER: usize = 2;
    pub const AVOID_WALLS: usize = 3;
    pub const SEEK_NUTRIENTS: usize = 4;
    pub const SEEK_THERMAL: usize = 5;
}

/// Steering force produced by a behavior.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct SteeringOutput {
    pub force: Vec2,
}

/// Behavior weights from the neural network. [-1, 1] each.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct BehaviorWeights {
    pub weights: [f32; N_BEHAVIORS],
}

/// Mix all behaviors into a final steering force, then apply to velocity.
pub fn behavior_mixer_system(
    time: Res<Time>,
    settings: Res<Settings>,
    _grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    mut query: Query<(&SensorArray, &BehaviorWeights, &CreaturePhenotype, &Energy, &mut Velocity, &mut SteeringOutput), With<Creature>>,
) {
    let dt = time.delta_secs() * sim_speed.0;

    for (sensor, weights, phenotype, energy, mut vel, mut steering) in query.iter_mut() {
        let mut total_force = Vec2::ZERO;
        let max_speed = phenotype.0.speed;
        let energy_norm = energy.current / energy.max;

        // 0: Seek food (modulated by forage_threshold and hunger)
        if weights.weights[behavior::SEEK_FOOD] > 0.0 && sensor.food_dist_inv() > 0.001 {
            let threshold = phenotype.0.forage_threshold.clamp(0.1, 0.9);
            // Hunger ramps from 0.25 baseline (well-fed) to 1.0 (starving).
            // Creatures always have some food-seeking drive, but ramp up
            // sharply once they drop below their personal threshold.
            let below_threshold = (threshold - energy_norm).max(0.0);
            let hunger = 0.25 + 0.75 * (below_threshold / threshold).min(1.0);
            let seek_strength = weights.weights[behavior::SEEK_FOOD] * hunger;
            if seek_strength > 0.001 {
                let desired = Vec2::new(sensor.food_dir_x(), sensor.food_dir_y()) * max_speed;
                total_force += (desired - vel.0) * seek_strength;
            }
        }

        // 1: Flee creatures (repulsion scaled by personal space)
        if weights.weights[behavior::FLEE_CREATURES] > 0.0 && sensor.creature_dist_inv() > 0.001 {
            // Recover approximate distance from the inverse-distance sensor.
            let dist = (1.0 / sensor.creature_dist_inv() - 1.0) * 100.0;
            let space = phenotype.0.personal_space.clamp(10.0, 60.0);
            // Proximity factor: 1.0 when intruder is right on top,
            // fading to 0.0 at the personal_space boundary.
            let proximity = (1.0 - dist / space).clamp(0.0, 1.0);
            // Personal-space multiplier: creatures with larger space
            // react more aggressively to intrusions.
            let space_mult = (space / 30.0).clamp(0.5, 2.0);
            let flee_strength = weights.weights[behavior::FLEE_CREATURES] * proximity * space_mult;

            let flee_dir = Vec2::new(-sensor.creature_dir_x(), -sensor.creature_dir_y());
            let desired = flee_dir * max_speed;
            total_force += (desired - vel.0) * flee_strength;
        }

        // 2: Wander (randomish walk with bias)
        if weights.weights[behavior::WANDER] > 0.0 {
            let wander_angle = time.elapsed_secs() * 2.0 + (vel.0.x + vel.0.y) * 10.0;
            let wander_dir = Vec2::new(wander_angle.cos(), wander_angle.sin());
            let desired = wander_dir * max_speed * 0.5;
            total_force += (desired - vel.0) * weights.weights[behavior::WANDER];
        }

        // 3: Avoid walls (strong repulsion from nearby walls)
        if weights.weights[behavior::AVOID_WALLS] > 0.0 {
            let mut wall_force = Vec2::ZERO;
            if sensor.wall_left() < 0.3 { wall_force.x += 1.0; }
            if sensor.wall_right() < 0.3 { wall_force.x -= 1.0; }
            if sensor.wall_down() < 0.3 { wall_force.y += 1.0; }
            if sensor.wall_up() < 0.3 { wall_force.y -= 1.0; }
            if wall_force != Vec2::ZERO {
                let desired = wall_force.normalize_or_zero() * max_speed * 2.0;
                total_force += (desired - vel.0) * weights.weights[behavior::AVOID_WALLS];
            }
        }

        // 4: Seek nutrients (follow nutrient gradient)
        if weights.weights[behavior::SEEK_NUTRIENTS] > 0.0 {
            let grad = Vec2::new(sensor.nutrient_grad_x(), sensor.nutrient_grad_y());
            if grad.length_squared() > 0.0001 {
                let desired = grad.normalize_or_zero() * max_speed;
                total_force += (desired - vel.0) * weights.weights[behavior::SEEK_NUTRIENTS];
            }
        }

        // 5: Seek thermal preference (move toward preferred temp)
        if weights.weights[behavior::SEEK_THERMAL] > 0.0 {
            let delta = sensor.thermal_delta();
            if delta.abs() > 0.05 {
                // If too cold, seek deeper (warmer = lower in flipped world).
                // If too hot, seek shallower (cooler = higher in flipped world).
                let desired = Vec2::new(0.0, if delta < 0.0 { -1.0 } else { 1.0 }) * max_speed * 0.5;
                total_force += (desired - vel.0) * weights.weights[behavior::SEEK_THERMAL];
            }
        }

        // Apply acceleration with max force limit
        let max_force = max_speed * 3.0;
        let clamped_force = total_force.clamp_length_max(max_force);
        vel.0 += clamped_force * dt;
        vel.0 = vel.0.clamp_length_max(max_speed);

        steering.force = clamped_force;
    }
}

// ============================================================================
// PATHFINDING — A* on the tile grid for long-range navigation
// ============================================================================

/// A* node for the priority queue.
#[derive(Clone, Copy)]
struct AStarNode {
    x: usize,
    y: usize,
    f: f32, // g + h
    g: f32,
}

impl PartialEq for AStarNode {
    fn eq(&self, other: &Self) -> bool { self.f == other.f }
}

impl Eq for AStarNode {}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f.partial_cmp(&self.f).unwrap_or(Ordering::Equal)
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Result of a path query.
#[derive(Clone, Debug)]
pub struct Path {
    pub waypoints: Vec<(usize, usize)>,
}

/// Simple A* pathfinder operating on the tile grid.
/// Returns the next tile step toward the target, or None if blocked.
impl WorldGrid {
    pub fn find_path_step(&self, start: (usize, usize), goal: (usize, usize)) -> Option<(usize, usize)> {
        let w = self.width;
        let h = self.height;

        if start == goal { return Some(goal); }
        if self.tile(goal.0, goal.1).kind.is_solid() { return None; }

        let mut open = BinaryHeap::new();
        let mut g_scores = vec![f32::INFINITY; w * h];
        let mut came_from = vec![None; w * h];
        let mut closed = vec![false; w * h];

        let start_idx = start.1 * w + start.0;
        g_scores[start_idx] = 0.0;
        open.push(AStarNode { x: start.0, y: start.1, f: 0.0, g: 0.0 });

        while let Some(node) = open.pop() {
            if node.x == goal.0 && node.y == goal.1 {
                // Reconstruct first step
                let mut current = (node.x, node.y);
                let mut prev = came_from[node.y * w + node.x];
                while let Some(p) = prev {
                    if p == start { break; }
                    current = p;
                    prev = came_from[p.1 * w + p.0];
                }
                return Some(current);
            }

            let idx = node.y * w + node.x;
            if closed[idx] { continue; }
            closed[idx] = true;

            let dirs = [(0, 1), (0, -1), (1, 0), (-1, 0)];
            for (dx, dy) in dirs.iter() {
                let nx = node.x as i32 + dx;
                let ny = node.y as i32 + dy;
                if nx < 0 || nx >= w as i32 || ny < 0 || ny >= h as i32 { continue; }

                let nx = nx as usize;
                let ny = ny as usize;
                if self.tile(nx, ny).kind.is_solid() { continue; }

                let nidx = ny * w + nx;
                let tentative_g = node.g + 1.0;
                if tentative_g < g_scores[nidx] {
                    g_scores[nidx] = tentative_g;
                    let h = ((nx as f32 - goal.0 as f32).abs() + (ny as f32 - goal.1 as f32).abs()) * 1.0;
                    open.push(AStarNode { x: nx, y: ny, f: tentative_g + h, g: tentative_g });
                    came_from[nidx] = Some((node.x, node.y));
                }
            }
        }

        None
    }

    /// Find a path step toward the nearest tile matching a predicate.
    pub fn find_path_to_nearest<F>(
        &self,
        start: (usize, usize),
        max_range: usize,
        predicate: F,
    ) -> Option<(usize, usize)>
    where
        F: Fn(&crate::world::Tile) -> bool,
    {
        let w = self.width;
        let h = self.height;
        let mut visited = vec![false; w * h];
        let mut queue = std::collections::VecDeque::new();
        queue.push_back(start);
        visited[start.1 * w + start.0] = true;

        while let Some((cx, cy)) = queue.pop_front() {
            if predicate(self.tile(cx, cy)) {
                return self.find_path_step(start, (cx, cy));
            }

            let dirs = [(0, 1), (0, -1), (1, 0), (-1, 0)];
            for (dx, dy) in dirs.iter() {
                let nx = cx as i32 + dx;
                let ny = cy as i32 + dy;
                if nx < 0 || nx >= w as i32 || ny < 0 || ny >= h as i32 { continue; }
                let nx = nx as usize;
                let ny = ny as usize;
                let nidx = ny * w + nx;
                if visited[nidx] || self.tile(nx, ny).kind.is_solid() { continue; }
                // Check range
                let dist = (nx as i32 - start.0 as i32).abs() + (ny as i32 - start.1 as i32).abs();
                if dist as usize > max_range { continue; }
                visited[nidx] = true;
                queue.push_back((nx, ny));
            }
        }
        None
    }
}

// ============================================================================
// NEURAL AI — Feed sensor array into brain, produce behavior weights
// ============================================================================

pub fn neural_ai_system(
    mut query: Query<(&SensorArray, &mut CreatureBrain, &mut BehaviorWeights), With<Creature>>,
) {
    for (sensor, mut brain, mut weights) in query.iter_mut() {
        let outputs = brain.0.forward(&sensor.data);
        for i in 0..N_BEHAVIORS.min(outputs.len()) {
            weights.weights[i] = outputs[i];
        }
    }
}
