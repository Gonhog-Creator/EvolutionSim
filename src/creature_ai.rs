use std::collections::BinaryHeap;
use std::cmp::Ordering;

use bevy::prelude::*;

use crate::components::*;
use crate::config::Settings;
use crate::genome::FoodType;
use crate::neural::{N_INPUTS, N_OUTPUTS};
use crate::spatial::SpatialHash;
use crate::state::SimSpeed;
use crate::world::{LightGrid, WorldGrid};

// ============================================================================
// SENSOR SYSTEM — Per-creature perception of the world
// ============================================================================

const WALL_SENSE_RANGE_TILES: usize = 8;
const NUM_SENSORS: usize = N_INPUTS;

/// Fixed-size sensor array populated each tick before the neural step.
/// Index layout is stable; adding new sensors appends at the end.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct SensorArray {
    pub data: [f32; NUM_SENSORS],
}

/// Sensor layout (27 inputs):
/// 0-3: walls, 4-6: food_dir/distance, 7-8: nearest_creature_dist/color,
/// 9: aggregate_food_dist, 10-18: eye_0/1/2 (creature, color, food),
/// 19-20: nutrient_grad, 21: energy, 22: thermal_delta, 23: age, 24: noise,
/// 25: light_in_sens_band, 26: nearest_creature_spectral_match.
impl SensorArray {
    pub fn wall_left(&self) -> f32 { self.data[0] }
    pub fn wall_right(&self) -> f32 { self.data[1] }
    pub fn wall_up(&self) -> f32 { self.data[2] }
    pub fn wall_down(&self) -> f32 { self.data[3] }
    pub fn food_dir_x(&self) -> f32 { self.data[4] }
    pub fn food_dir_y(&self) -> f32 { self.data[5] }
    pub fn food_dist_inv(&self) -> f32 { self.data[6] }
    pub fn nearest_creature_dist_inv(&self) -> f32 { self.data[7] }
    #[allow(dead_code)]
    pub fn nearest_creature_color_diff(&self) -> f32 { self.data[8] }
    #[allow(dead_code)]
    pub fn aggregate_food_dist_inv(&self) -> f32 { self.data[9] }
    pub fn eye_creature(&self, i: usize) -> f32 { self.data[10 + i * 3] }
    pub fn eye_color(&self, i: usize) -> f32 { self.data[11 + i * 3] }
    #[allow(dead_code)]
    pub fn eye_food(&self, i: usize) -> f32 { self.data[12 + i * 3] }
    pub fn nutrient_grad_x(&self) -> f32 { self.data[19] }
    pub fn nutrient_grad_y(&self) -> f32 { self.data[20] }
    #[allow(dead_code)]
    pub fn energy_norm(&self) -> f32 { self.data[21] }
    #[allow(dead_code)]
    pub fn thermal_delta(&self) -> f32 { self.data[22] }
    #[allow(dead_code)]
    pub fn age_norm(&self) -> f32 { self.data[23] }
    #[allow(dead_code)]
    pub fn noise(&self) -> f32 { self.data[24] }
    #[allow(dead_code)]
    pub fn light_level(&self) -> f32 { self.data[25] }
    #[allow(dead_code)]
    pub fn spectral_match(&self) -> f32 { self.data[26] }
}

fn wrap_angle(a: f32) -> f32 {
    let mut a = a;
    while a > std::f32::consts::PI { a -= std::f32::consts::TAU; }
    while a < -std::f32::consts::PI { a += std::f32::consts::TAU; }
    a
}

fn angle_diff(a: f32, b: f32) -> f32 {
    wrap_angle(a - b).abs()
}

fn rgb_dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    (dr * dr + dg * dg + db * db).sqrt() / 1.7320508
}

/// Response of a spectral filter (peak, half-width) at a given band index.
fn band_response(band: f32, peak: f32, half_width: f32) -> f32 {
    if half_width <= 0.01 {
        return if (band - peak).abs() < 0.5 { 1.0 } else { 0.0 };
    }
    (1.0 - ((band - peak) / half_width).abs()).max(0.0)
}

/// Integrate a spectrum through a sensitivity filter, normalized by filter area.
fn spectral_signal(spectrum: &crate::world::LightSpectrum, peak: f32, half_width: f32) -> f32 {
    let mut num = 0.0f32;
    let mut den = 0.0f32;
    for i in 0..crate::world::N_SPECTRAL_BANDS {
        let b = i as f32;
        let r = band_response(b, peak, half_width);
        num += spectrum.bands[i] * r;
        den += r;
    }
    if den < 0.001 { return 0.0; }
    num / den
}

/// Overlap between two spectral filters (peak + half-width), 0..1.
fn spectral_overlap(peak_a: f32, width_a: f32, peak_b: f32, width_b: f32) -> f32 {
    let mut num = 0.0f32;
    let mut den = 0.0f32;
    for i in 0..crate::world::N_SPECTRAL_BANDS {
        let b = i as f32;
        let ra = band_response(b, peak_a, width_a);
        let rb = band_response(b, peak_b, width_b);
        num += ra * rb;
        den += ra * ra;
    }
    if den < 0.001 { return 0.0; }
    (num / den).min(1.0)
}

/// Populate sensor arrays for every creature. Runs before neural AI.
pub fn sensor_system(
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    light_grid: Res<LightGrid>,
    spatial: Res<SpatialHash>,
    creature_query: Query<(Entity, &Position, &Velocity, &Energy, &Age, &BoundingBox, &CreaturePhenotype), With<Creature>>,
    food_query: Query<(Entity, &Position), With<FoodBud>>,
    all_creature_query: Query<(Entity, &Position, &CreaturePhenotype), With<Creature>>,
    mut sensor_query: Query<&mut SensorArray>,
    mut nearby_buf: Local<Vec<Entity>>,
) {
    let w = grid.width;
    let h = grid.height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (entity, pos, vel, energy, age, _bbox, phenotype) in creature_query.iter() {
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

        // --- Eye-based directional vision ---
        let facing = if vel.0.length_squared() > 0.001 {
            vel.0.normalize()
        } else {
            Vec2::Y
        };
        let facing_angle = facing.y.atan2(facing.x);

        let eye_count = phenotype.0.eye_count.min(3);
        let eye_fov = phenotype.0.eye_fov;
        let vision_range = phenotype.0.vision_range;
        let my_color = phenotype.0.color;

        spatial.query_nearby_to_vec(pos.0, vision_range, &mut nearby_buf);

        // Per-eye tracking: [dist, color_diff, food_dist] for each of 3 eyes
        let mut eye_creature_dist = [f32::INFINITY; 3];
        let mut eye_creature_color = [1.0f32; 3];
        let mut eye_food_dist = [f32::INFINITY; 3];

        let mut nearest_food_dir = Vec2::ZERO;
        let mut nearest_food_dist = f32::INFINITY;

        let mut nearest_creature_dist = f32::INFINITY;
        let mut nearest_creature_color_diff = 1.0f32;
        let mut nearest_creature_spectral_match = 0.0f32;

        let can_eat_meat = phenotype.0.food_mask & FoodType::Meat.mask() != 0;
        let can_eat_plants = phenotype.0.food_mask & FoodType::Plant.mask() != 0;

        for &other in nearby_buf.iter() {
            if other == entity { continue; }

            // Try to get position
            let other_pos = if let Ok((_, p, _)) = all_creature_query.get(other) {
                Some(p.0)
            } else if let Ok((_, p)) = food_query.get(other) {
                Some(p.0)
            } else {
                None
            };
            let Some(other_pos) = other_pos else { continue; };

            let delta = other_pos - pos.0;
            let dist = delta.length();
            if dist > vision_range || dist < 0.1 {
                continue;
            }

            // Compute relative angle and assign to nearest eye
            let angle = delta.y.atan2(delta.x);
            let rel_angle = wrap_angle(angle - facing_angle);
            let mut best_eye = 0usize;
            let mut best_diff = f32::INFINITY;
            for i in 0..eye_count {
                let diff = angle_diff(rel_angle, phenotype.0.eye_angles[i]);
                if diff < best_diff {
                    best_diff = diff;
                    best_eye = i;
                }
            }
            if best_diff > eye_fov {
                continue; // outside all eye cones
            }

            // Creature detection
            if let Ok((_, _, other_pheno)) = all_creature_query.get(other) {
                let cdiff = rgb_dist(my_color, other_pheno.0.color);
                let spectral_match = spectral_overlap(
                    phenotype.0.sens_peak, phenotype.0.sens_width,
                    other_pheno.0.mark_peak, other_pheno.0.mark_width,
                ) * other_pheno.0.mark_strength;
                if dist < nearest_creature_dist {
                    nearest_creature_dist = dist;
                    nearest_creature_color_diff = cdiff;
                    nearest_creature_spectral_match = spectral_match;
                }
                if dist < eye_creature_dist[best_eye] {
                    eye_creature_dist[best_eye] = dist;
                    eye_creature_color[best_eye] = cdiff;
                }
                // Meat-eaters: creatures are also food
                if can_eat_meat {
                    if dist < nearest_food_dist {
                        nearest_food_dist = dist;
                        nearest_food_dir = delta.normalize_or_zero();
                    }
                    if dist < eye_food_dist[best_eye] {
                        eye_food_dist[best_eye] = dist;
                    }
                }
            } else if let Ok((_, _)) = food_query.get(other) {
                // Food bud (plant matter)
                if can_eat_plants {
                    if dist < nearest_food_dist {
                        nearest_food_dist = dist;
                        nearest_food_dir = delta.normalize_or_zero();
                    }
                    if dist < eye_food_dist[best_eye] {
                        eye_food_dist[best_eye] = dist;
                    }
                }
            }
        }

        // Write sensors
        sensor.data[4] = nearest_food_dir.x;
        sensor.data[5] = nearest_food_dir.y;
        sensor.data[6] = if nearest_food_dist.is_finite() {
            (1.0 / (1.0 + nearest_food_dist / 100.0)).clamp(0.0, 1.0)
        } else { 0.0 };

        sensor.data[7] = if nearest_creature_dist.is_finite() {
            (1.0 / (1.0 + nearest_creature_dist / 100.0)).clamp(0.0, 1.0)
        } else { 0.0 };
        sensor.data[8] = nearest_creature_color_diff.clamp(0.0, 1.0);

        sensor.data[9] = sensor.data[6]; // aggregate food dist

        for i in 0..3 {
            sensor.data[10 + i * 3] = if eye_creature_dist[i].is_finite() {
                (1.0 / (1.0 + eye_creature_dist[i] / 100.0)).clamp(0.0, 1.0)
            } else { 0.0 };
            sensor.data[11 + i * 3] = eye_creature_color[i].clamp(0.0, 1.0);
            sensor.data[12 + i * 3] = if eye_food_dist[i].is_finite() {
                (1.0 / (1.0 + eye_food_dist[i] / 100.0)).clamp(0.0, 1.0)
            } else { 0.0 };
        }

        // --- Nutrient gradient ---
        let nutrient_left = if tx > 0 { grid.tile(tx - 1, ty).nutrients } else { 0.0 };
        let nutrient_right = if tx + 1 < w { grid.tile(tx + 1, ty).nutrients } else { 0.0 };
        let nutrient_down = if ty > 0 { grid.tile(tx, ty - 1).nutrients } else { 0.0 };
        let nutrient_up = if ty + 1 < h { grid.tile(tx, ty + 1).nutrients } else { 0.0 };
        sensor.data[19] = ((nutrient_right - nutrient_left) * 0.5).clamp(-1.0, 1.0);
        sensor.data[20] = ((nutrient_up - nutrient_down) * 0.5).clamp(-1.0, 1.0);

        // --- Tile state ---
        let tile = grid.tile(tx, ty);
        sensor.data[21] = (energy.current / energy.max).clamp(0.0, 1.0);
        sensor.data[22] = ((tile.temperature - phenotype.0.thermal_pref) / 40.0).clamp(-1.0, 1.0);
        sensor.data[23] = (age.0 / 120.0).clamp(0.0, 1.0);

        // --- Noise ---
        sensor.data[24] = ((entity.to_bits() as f32 * 0.1).sin() * 0.2).clamp(-0.2, 0.2);

        // --- Light & spectral markings ---
        let tile_light = light_grid.light(tx as usize, ty as usize);
        // Light intensity as seen by this creature's sensitivity band.
        sensor.data[25] = (spectral_signal(
            &tile_light.spectrum,
            phenotype.0.sens_peak,
            phenotype.0.sens_width,
        ) * phenotype.0.sens_strength).clamp(0.0, 1.0);
        // Spectral match: how much the nearest creature's markings reflect in the
        // viewer's sensitive band. Strong when both creatures share a spectral niche.
        sensor.data[26] = (nearest_creature_spectral_match * phenotype.0.sens_strength).clamp(0.0, 1.0);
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
    pub const COHERE: usize = 6;
    pub const THREAT_AVOID: usize = 7;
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

fn eye_direction(facing_angle: f32, eye_angle: f32) -> Vec2 {
    let a = facing_angle + eye_angle;
    Vec2::new(a.cos(), a.sin())
}

/// Mix all behaviors into a final steering force, then apply to velocity.
pub fn behavior_mixer_system(
    time: Res<Time>,
    _settings: Res<Settings>,
    _grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    mut query: Query<(&SensorArray, &BehaviorWeights, &CreaturePhenotype, &Energy, &mut Velocity, &mut SteeringOutput), With<Creature>>,
) {
    let dt = time.delta_secs() * sim_speed.0;

    for (sensor, weights, phenotype, energy, mut vel, mut steering) in query.iter_mut() {
        let mut total_force = Vec2::ZERO;
        let max_speed = phenotype.0.speed;
        let energy_norm = energy.current / energy.max;

        // Facing direction from current velocity (used for eye-based steering).
        let speed = vel.0.length();
        let facing_angle = if speed > 0.001 {
            vel.0.y.atan2(vel.0.x)
        } else {
            std::f32::consts::FRAC_PI_2
        };
        let eye_count = phenotype.0.eye_count.min(3);

        // 0: Seek food (modulated by forage_threshold and hunger)
        if weights.weights[behavior::SEEK_FOOD] > 0.0 && sensor.food_dist_inv() > 0.001 {
            let threshold = phenotype.0.forage_threshold.clamp(0.1, 0.9);
            let below_threshold = (threshold - energy_norm).max(0.0);
            let hunger = 0.25 + 0.75 * (below_threshold / threshold).min(1.0);
            let seek_strength = weights.weights[behavior::SEEK_FOOD] * hunger;
            if seek_strength > 0.001 {
                let desired = Vec2::new(sensor.food_dir_x(), sensor.food_dir_y()) * max_speed;
                total_force += (desired - vel.0) * seek_strength;
            }
        }

        // 1: Flee creatures (eye-based — flee nearest creature in any eye)
        if weights.weights[behavior::FLEE_CREATURES] > 0.0 && sensor.nearest_creature_dist_inv() > 0.001 {
            let mut best_eye = 0usize;
            let mut best_signal = 0.0f32;
            for i in 0..eye_count {
                let s = sensor.eye_creature(i);
                if s > best_signal {
                    best_signal = s;
                    best_eye = i;
                }
            }
            if best_signal > 0.001 {
                let dist = (1.0 / best_signal - 1.0) * 100.0;
                let space = phenotype.0.personal_space.clamp(10.0, 60.0);
                let proximity = (1.0 - dist / space).clamp(0.0, 1.0);
                let space_mult = (space / 30.0).clamp(0.5, 2.0);
                let flee_strength = weights.weights[behavior::FLEE_CREATURES] * proximity * space_mult;
                let dir = eye_direction(facing_angle, phenotype.0.eye_angles[best_eye]);
                let desired = -dir * max_speed;
                total_force += (desired - vel.0) * flee_strength;
            }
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
                let desired = Vec2::new(0.0, if delta < 0.0 { -1.0 } else { 1.0 }) * max_speed * 0.5;
                total_force += (desired - vel.0) * weights.weights[behavior::SEEK_THERMAL];
            }
        }

        // 6: Cohere — steer toward same-species creatures (low color diff)
        if weights.weights[behavior::COHERE] > 0.0 {
            let mut best_eye = None;
            let mut best_color = f32::INFINITY;
            for i in 0..eye_count {
                let cd = sensor.eye_color(i);
                let cr = sensor.eye_creature(i);
                if cr > 0.001 && cd < phenotype.0.color_sensitivity && cd < best_color {
                    best_color = cd;
                    best_eye = Some(i);
                }
            }
            if let Some(i) = best_eye {
                let dir = eye_direction(facing_angle, phenotype.0.eye_angles[i]);
                let desired = dir * max_speed;
                total_force += (desired - vel.0) * weights.weights[behavior::COHERE];
            }
        }

        // 7: Threat avoid — steer away from different-species creatures (high color diff)
        if weights.weights[behavior::THREAT_AVOID] > 0.0 {
            let mut best_eye = None;
            let mut best_color = 0.0f32;
            for i in 0..eye_count {
                let cd = sensor.eye_color(i);
                let cr = sensor.eye_creature(i);
                if cr > 0.001 && cd > phenotype.0.color_sensitivity && cd > best_color {
                    best_color = cd;
                    best_eye = Some(i);
                }
            }
            if let Some(i) = best_eye {
                let dir = eye_direction(facing_angle, phenotype.0.eye_angles[i]);
                let desired = -dir * max_speed;
                total_force += (desired - vel.0) * weights.weights[behavior::THREAT_AVOID];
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
// (WIP: not wired into creature AI yet.)
// ============================================================================

/// A* node for the priority queue.
#[allow(dead_code)]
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
#[allow(dead_code)]
pub struct Path {
    pub waypoints: Vec<(usize, usize)>,
}

/// Simple A* pathfinder operating on the tile grid.
/// Returns the next tile step toward the target, or None if blocked.
impl WorldGrid {
    #[allow(dead_code)]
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
    #[allow(dead_code)]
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
    mut query: Query<(&SensorArray, &CreatureBrain, &mut BehaviorWeights), With<Creature>>,
) {
    for (sensor, brain, mut weights) in query.iter_mut() {
        let outputs = brain.0.forward(&sensor.data);
        for i in 0..N_BEHAVIORS.min(outputs.len()) {
            weights.weights[i] = outputs[i];
        }
    }
}
