use bevy::prelude::*;

use crate::components::*;
use crate::config::Settings;
use crate::genome::{FoodType, Genome, SpeciesId};
use crate::neural::{N_INPUTS, N_OUTPUTS};
use crate::spatial::SpatialHash;
use crate::state::{SimSpeed, SystemTimings};
use crate::world::{LightGrid, SignalGrid, WorldGrid};

// ============================================================================
// SENSOR SYSTEM — Per-creature perception of the world
// ============================================================================

const WALL_SENSE_RANGE_TILES: usize = 8;
const NUM_SENSORS: usize = N_INPUTS;

/// Fixed-size sensor array populated each tick before the neural step.
/// Index layout is stable; adding new sensors appends at the end.
#[derive(Component, Debug, Clone, Copy)]
pub struct SensorArray {
    pub data: [f32; NUM_SENSORS],
}

impl Default for SensorArray {
    fn default() -> Self {
        Self {
            data: [0.0; NUM_SENSORS],
        }
    }
}

/// Sensor layout (39 inputs):
/// 0-3: walls, 4-6: food_dir/distance, 7-8: nearest_creature_dist/color,
/// 9: aggregate_food_dist, 10-18: eye_0/1/2 (creature, color, food),
/// 19-20: nutrient_grad, 21: energy, 22: thermal_delta, 23: age, 24: noise,
/// 25: light_in_sens_band, 26: nearest_creature_spectral_match,
/// 27: genetic_similarity, 28: population_density, 29: population_fwd,
/// 30: population_lr, 31: oscillator, 32: long_probe_creature,
/// 33: long_probe_barrier, 34: last_move_x, 35: last_move_y,
/// 36: signal_local, 37: signal_fwd, 38: signal_lr.
impl SensorArray {
    pub fn wall_left(&self) -> f32 {
        self.data[0]
    }
    pub fn wall_right(&self) -> f32 {
        self.data[1]
    }
    pub fn wall_up(&self) -> f32 {
        self.data[2]
    }
    pub fn wall_down(&self) -> f32 {
        self.data[3]
    }
    pub fn food_dir_x(&self) -> f32 {
        self.data[4]
    }
    pub fn food_dir_y(&self) -> f32 {
        self.data[5]
    }
    pub fn food_dist_inv(&self) -> f32 {
        self.data[6]
    }
    pub fn nearest_creature_dist_inv(&self) -> f32 {
        self.data[7]
    }
    #[allow(dead_code)]
    pub fn nearest_creature_color_diff(&self) -> f32 {
        self.data[8]
    }
    #[allow(dead_code)]
    pub fn aggregate_food_dist_inv(&self) -> f32 {
        self.data[9]
    }
    pub fn eye_creature(&self, i: usize) -> f32 {
        self.data[10 + i * 3]
    }
    pub fn eye_color(&self, i: usize) -> f32 {
        self.data[11 + i * 3]
    }
    #[allow(dead_code)]
    pub fn eye_food(&self, i: usize) -> f32 {
        self.data[12 + i * 3]
    }
    pub fn nutrient_grad_x(&self) -> f32 {
        self.data[19]
    }
    pub fn nutrient_grad_y(&self) -> f32 {
        self.data[20]
    }
    #[allow(dead_code)]
    pub fn energy_norm(&self) -> f32 {
        self.data[21]
    }
    #[allow(dead_code)]
    pub fn thermal_delta(&self) -> f32 {
        self.data[22]
    }
    #[allow(dead_code)]
    pub fn age_norm(&self) -> f32 {
        self.data[23]
    }
    #[allow(dead_code)]
    pub fn noise(&self) -> f32 {
        self.data[24]
    }
    #[allow(dead_code)]
    pub fn light_level(&self) -> f32 {
        self.data[25]
    }
    #[allow(dead_code)]
    pub fn spectral_match(&self) -> f32 {
        self.data[26]
    }
    #[allow(dead_code)]
    pub fn genetic_similarity(&self) -> f32 {
        self.data[27]
    }
    #[allow(dead_code)]
    pub fn population_density(&self) -> f32 {
        self.data[28]
    }
    #[allow(dead_code)]
    pub fn population_fwd(&self) -> f32 {
        self.data[29]
    }
    #[allow(dead_code)]
    pub fn population_lr(&self) -> f32 {
        self.data[30]
    }
    #[allow(dead_code)]
    pub fn oscillator(&self) -> f32 {
        self.data[31]
    }
    #[allow(dead_code)]
    pub fn long_probe_creature(&self) -> f32 {
        self.data[32]
    }
    #[allow(dead_code)]
    pub fn long_probe_barrier(&self) -> f32 {
        self.data[33]
    }
    #[allow(dead_code)]
    pub fn last_move_x(&self) -> f32 {
        self.data[34]
    }
    #[allow(dead_code)]
    pub fn last_move_y(&self) -> f32 {
        self.data[35]
    }
    #[allow(dead_code)]
    pub fn signal_local(&self) -> f32 {
        self.data[36]
    }
    #[allow(dead_code)]
    pub fn signal_fwd(&self) -> f32 {
        self.data[37]
    }
    #[allow(dead_code)]
    pub fn signal_lr(&self) -> f32 {
        self.data[38]
    }
}

fn wrap_angle(a: f32) -> f32 {
    let mut a = a;
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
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
    if den < 0.001 {
        return 0.0;
    }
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
    if den < 0.001 {
        return 0.0;
    }
    (num / den).min(1.0)
}

/// Populate sensor arrays for every creature. Runs before neural AI.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sensor_system(
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    light_grid: Res<LightGrid>,
    signal_grid: Res<SignalGrid>,
    sensor_spatial: Res<crate::spatial::SensorSpatialHash>,
    time: Res<Time>,
    mut timings: ResMut<SystemTimings>,
    creature_query: Query<
        (
            Entity,
            &Position,
            &Velocity,
            &Energy,
            &Age,
            &BoundingBox,
            &CreaturePhenotype,
            &CreatureGenome,
            &SpeciesId,
        ),
        With<Creature>,
    >,
    all_creature_query: Query<
        (
            Entity,
            &Position,
            &CreaturePhenotype,
            &CreatureGenome,
            &SpeciesId,
        ),
        With<Creature>,
    >,
    mut sensor_query: Query<&mut SensorArray>,
    mut nearby_buf: Local<Vec<crate::spatial::SensorEntry>>,
) {
    let _start = std::time::Instant::now();
    let w = grid.width;
    let h = grid.height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (entity, pos, vel, energy, age, _bbox, phenotype, genome, _species_id) in
        creature_query.iter()
    {
        let Ok(mut sensor) = sensor_query.get_mut(entity) else {
            continue;
        };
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

        // Single spatial query covering the full probe range (which is >= vision_range).
        let probe_range = (vision_range * 2.0).min(300.0);
        sensor_spatial.query_nearby(pos.0, probe_range, &mut nearby_buf);

        // Per-eye tracking: [dist, color_diff, food_dist] for each of 3 eyes
        let mut eye_creature_dist = [f32::INFINITY; 3];
        let mut eye_creature_entity: [Option<Entity>; 3] = [None; 3];
        let mut eye_food_dist = [f32::INFINITY; 3];

        let mut nearest_food_dir = Vec2::ZERO;
        let mut nearest_food_dist = f32::INFINITY;

        let mut nearest_creature_dist = f32::INFINITY;
        let mut nearest_creature_entity: Option<Entity> = None;

        // Population density tracking
        let density_radius = 80.0;
        let density_radius_sq = density_radius * density_radius;
        let mut pop_count = 0u32;
        let mut pop_fwd = 0u32; // creatures in forward direction
        let mut pop_lr = 0u32; // creatures in left-right direction

        let can_eat_meat = phenotype.0.food_mask & FoodType::Meat.mask() != 0;
        let can_eat_plants = phenotype.0.food_mask & FoodType::Plant.mask() != 0;

        // Probe tracking: nearest creature along the forward ray.
        let mut nearest_creature_probe = probe_range;
        let vision_range_sq = vision_range * vision_range;

        for &entry in nearby_buf.iter() {
            if entry.entity == entity {
                continue;
            }

            let other_pos = entry.pos;
            let delta = other_pos - pos.0;
            let dist_sq = delta.length_squared();
            if dist_sq < 0.01 {
                continue;
            }

            // Probe ray check: creature is on the forward ray.
            if entry.is_creature {
                let proj = delta.dot(facing);
                if proj > 0.0 && proj <= probe_range {
                    let perp_sq = (delta - facing * proj).length_squared();
                    if perp_sq < 64.0 {
                        nearest_creature_probe = nearest_creature_probe.min(proj);
                    }
                }
            }

            // Vision range check for eye-based sensors (squared distance).
            if dist_sq > vision_range_sq {
                continue;
            }

            let dist = dist_sq.sqrt();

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

            if entry.is_creature {
                // Population density (squared distance check) — only needs position.
                if dist_sq < density_radius_sq {
                    pop_count += 1;
                    let dot_fwd = delta.dot(facing);
                    let dot_lr = delta.dot(Vec2::new(-facing.y, facing.x));
                    if dot_fwd > 0.0 {
                        pop_fwd += 1;
                    }
                    if dot_lr.abs() > dot_fwd.abs() {
                        pop_lr += 1;
                    }
                }
                // Track nearest creature without an ECS lookup; resolve phenotype/genome once below.
                if dist < nearest_creature_dist {
                    nearest_creature_dist = dist;
                    nearest_creature_entity = Some(entry.entity);
                }
                if dist < eye_creature_dist[best_eye] {
                    eye_creature_dist[best_eye] = dist;
                    eye_creature_entity[best_eye] = Some(entry.entity);
                }
                // Meat-eaters: creatures are also food
                if can_eat_meat {
                    if dist < nearest_food_dist {
                        nearest_food_dist = dist;
                        nearest_food_dir = delta / dist;
                    }
                    if dist < eye_food_dist[best_eye] {
                        eye_food_dist[best_eye] = dist;
                    }
                }
            } else {
                // Food bud (plant matter)
                if can_eat_plants {
                    if dist < nearest_food_dist {
                        nearest_food_dist = dist;
                        nearest_food_dir = delta / dist;
                    }
                    if dist < eye_food_dist[best_eye] {
                        eye_food_dist[best_eye] = dist;
                    }
                }
            }
        }

        // Resolve nearest creature color / spectral / genetic data with a single ECS lookup.
        let mut nearest_creature_color_diff = 1.0f32;
        let mut nearest_creature_spectral_match = 0.0f32;
        let mut nearest_creature_genome: Option<&Genome> = None;
        if let Some(other_entity) = nearest_creature_entity
            && let Ok((_, _, other_pheno, other_genome, _)) = all_creature_query.get(other_entity)
        {
            nearest_creature_color_diff = rgb_dist(my_color, other_pheno.0.color);
            nearest_creature_spectral_match = spectral_overlap(
                phenotype.0.sens_peak,
                phenotype.0.sens_width,
                other_pheno.0.mark_peak,
                other_pheno.0.mark_width,
            ) * other_pheno.0.mark_strength;
            nearest_creature_genome = Some(&other_genome.0);
        }

        // Resolve per-eye creature colors.
        let mut eye_creature_color = [1.0f32; 3];
        for i in 0..3 {
            if let Some(other_entity) = eye_creature_entity[i]
                && let Ok((_, _, other_pheno, _, _)) = all_creature_query.get(other_entity)
            {
                eye_creature_color[i] = rgb_dist(my_color, other_pheno.0.color);
            }
        }

        // Write sensors
        sensor.data[4] = nearest_food_dir.x;
        sensor.data[5] = nearest_food_dir.y;
        sensor.data[6] = if nearest_food_dist.is_finite() {
            (1.0 / (1.0 + nearest_food_dist / 100.0)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        sensor.data[7] = if nearest_creature_dist.is_finite() {
            (1.0 / (1.0 + nearest_creature_dist / 100.0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        sensor.data[8] = nearest_creature_color_diff.clamp(0.0, 1.0);

        sensor.data[9] = sensor.data[6]; // aggregate food dist

        for i in 0..3 {
            sensor.data[10 + i * 3] = if eye_creature_dist[i].is_finite() {
                (1.0 / (1.0 + eye_creature_dist[i] / 100.0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            sensor.data[11 + i * 3] = eye_creature_color[i].clamp(0.0, 1.0);
            sensor.data[12 + i * 3] = if eye_food_dist[i].is_finite() {
                (1.0 / (1.0 + eye_food_dist[i] / 100.0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }

        // --- Nutrient gradient ---
        let nutrient_left = if tx > 0 {
            grid.tile(tx - 1, ty).nutrients
        } else {
            0.0
        };
        let nutrient_right = if tx + 1 < w {
            grid.tile(tx + 1, ty).nutrients
        } else {
            0.0
        };
        let nutrient_down = if ty > 0 {
            grid.tile(tx, ty - 1).nutrients
        } else {
            0.0
        };
        let nutrient_up = if ty + 1 < h {
            grid.tile(tx, ty + 1).nutrients
        } else {
            0.0
        };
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
        let tile_light = light_grid.light(tx, ty);
        // Light intensity as seen by this creature's sensitivity band.
        sensor.data[25] = (spectral_signal(
            &tile_light.spectrum,
            phenotype.0.sens_peak,
            phenotype.0.sens_width,
        ) * phenotype.0.sens_strength)
            .clamp(0.0, 1.0);
        // Spectral match: how much the nearest creature's markings reflect in the
        // viewer's sensitive band. Strong when both creatures share a spectral niche.
        sensor.data[26] =
            (nearest_creature_spectral_match * phenotype.0.sens_strength).clamp(0.0, 1.0);

        // --- Genetic similarity to nearest creature ---
        sensor.data[27] = if let Some(other_g) = nearest_creature_genome {
            let dist = SpeciesId::genome_distance(&genome.0, other_g) as f32;
            1.0 - (dist / 32.0).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // --- Population density ---
        sensor.data[28] = (pop_count as f32 / 20.0).clamp(0.0, 1.0);
        sensor.data[29] = (pop_fwd as f32 / 10.0).clamp(0.0, 1.0);
        sensor.data[30] = (pop_lr as f32 / 10.0).clamp(0.0, 1.0);

        // --- Oscillator (internal clock) ---
        let osc_period = phenotype.0.oscillator_period.max(0.1);
        sensor.data[31] = (time.elapsed_secs() * std::f32::consts::TAU / osc_period).sin();

        // --- Long probe: barrier detection via ray march (creature probe already done above) ---
        // Skip probe entirely for eyeless creatures — they don't use directional vision.
        if eye_count > 0 {
            let probe_step = 8.0;
            let num_steps = (probe_range / probe_step) as usize;
            let mut probe_barrier_dist = probe_range;
            let mut probe_pos = pos.0;
            for _ in 0..num_steps {
                probe_pos += facing * probe_step;
                if grid.is_solid_at(probe_pos, world_width, world_height) {
                    probe_barrier_dist = (probe_pos - pos.0).length();
                    break;
                }
            }
            sensor.data[32] = (1.0 / (1.0 + nearest_creature_probe / 100.0)).clamp(0.0, 1.0);
            sensor.data[33] = (1.0 / (1.0 + probe_barrier_dist / 100.0)).clamp(0.0, 1.0);
        } else {
            sensor.data[32] = 0.0;
            sensor.data[33] = 0.0;
        }

        // --- Last move direction ---
        sensor.data[34] = vel.0.x.clamp(-1.0, 1.0);
        sensor.data[35] = vel.0.y.clamp(-1.0, 1.0);

        // --- Pheromone signal sensors ---
        let sig_here = signal_grid.get(tx, ty);
        sensor.data[36] = (sig_here / 255.0).clamp(0.0, 1.0);
        // Signal gradient (forward-reverse and left-right axes)
        let sig_fwd_tile = {
            let dx = facing.x.round() as i32;
            let dy = facing.y.round() as i32;
            let sx = (tx as i32 + dx).clamp(0, w as i32 - 1) as usize;
            let sy = (ty as i32 + dy).clamp(0, h as i32 - 1) as usize;
            signal_grid.get(sx, sy)
        };
        let sig_lr_tile = {
            let dx = (-facing.y).round() as i32;
            let dy = facing.x.round() as i32;
            let sx = (tx as i32 + dx).clamp(0, w as i32 - 1) as usize;
            let sy = (ty as i32 + dy).clamp(0, h as i32 - 1) as usize;
            signal_grid.get(sx, sy)
        };
        sensor.data[37] = ((sig_fwd_tile - sig_here) / 255.0).clamp(-1.0, 1.0);
        sensor.data[38] = ((sig_lr_tile - sig_here) / 255.0).clamp(-1.0, 1.0);
    }
    timings.record("sensor", _start.elapsed());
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
    pub const EMIT_SIGNAL: usize = 8;
    pub const ATTACK: usize = 9;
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

/// Non-steering neural actions extracted from behavior weights.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct NeuralActions {
    pub emit_signal: f32,
    pub attack: f32,
}

fn eye_direction(facing_angle: f32, eye_angle: f32) -> Vec2 {
    let a = facing_angle + eye_angle;
    Vec2::new(a.cos(), a.sin())
}

/// Mix all behaviors into a final steering force, then apply to velocity.
#[allow(clippy::type_complexity)]
pub fn behavior_mixer_system(
    time: Res<Time>,
    _settings: Res<Settings>,
    _grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<
        (
            &SensorArray,
            &BehaviorWeights,
            &CreaturePhenotype,
            &CreatureBodyPlan,
            &Energy,
            &mut Velocity,
            &mut SteeringOutput,
            &mut NeuralActions,
        ),
        With<Creature>,
    >,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;

    for (sensor, weights, phenotype, body_plan, energy, mut vel, mut steering, mut actions) in
        query.iter_mut()
    {
        let mut total_force = Vec2::ZERO;
        let max_speed = phenotype.0.speed;
        let energy_norm = energy.current / energy.max;
        // Effective turn rate: base from size, boosted by fins and tail (more maneuverable).
        let turn_rate =
            phenotype.0.turn_rate * (1.0 + body_plan.0.fin_size * 0.5 + body_plan.0.tail_len * 0.3);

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
        if weights.weights[behavior::FLEE_CREATURES] > 0.0
            && sensor.nearest_creature_dist_inv() > 0.001
        {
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
                let flee_strength =
                    weights.weights[behavior::FLEE_CREATURES] * proximity * space_mult;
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
            if sensor.wall_left() < 0.3 {
                wall_force.x += 1.0;
            }
            if sensor.wall_right() < 0.3 {
                wall_force.x -= 1.0;
            }
            if sensor.wall_down() < 0.3 {
                wall_force.y += 1.0;
            }
            if sensor.wall_up() < 0.3 {
                wall_force.y -= 1.0;
            }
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
                let desired =
                    Vec2::new(0.0, if delta < 0.0 { -1.0 } else { 1.0 }) * max_speed * 0.5;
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

        // Extract non-steering neural actions
        actions.emit_signal = weights.weights[behavior::EMIT_SIGNAL].max(0.0);
        actions.attack = weights.weights[behavior::ATTACK].max(0.0);

        // Apply acceleration with max force limit, then clamp angular change
        // to respect the creature's turn rate. This prevents instant direction
        // flips and creates a natural turning radius (radius = speed / turn_rate).
        let max_force = max_speed * 3.0;
        let clamped_force = total_force.clamp_length_max(max_force);
        let new_vel = vel.0 + clamped_force * dt;
        let new_speed = new_vel.length().min(max_speed);

        if new_speed > 0.001 && speed > 0.001 {
            let current_angle = vel.0.y.atan2(vel.0.x);
            let desired_angle = new_vel.y.atan2(new_vel.x);
            let angle_diff = (desired_angle - current_angle + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            let max_turn = turn_rate * dt;
            let clamped_diff = angle_diff.clamp(-max_turn, max_turn);
            let final_angle = current_angle + clamped_diff;
            vel.0 = Vec2::new(final_angle.cos(), final_angle.sin()) * new_speed;
        } else {
            vel.0 = new_vel.clamp_length_max(max_speed);
        }

        steering.force = clamped_force;
    }
    timings.record("behavior", _start.elapsed());
}

/// Creatures emit pheromone signals based on their neural EMIT_SIGNAL output.
pub fn signal_emission_system(
    settings: Res<Settings>,
    mut signal_grid: ResMut<SignalGrid>,
    grid: Res<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<(&Position, &NeuralActions, &mut Energy), With<Creature>>,
) {
    let _start = std::time::Instant::now();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    const SIGNAL_ENERGY_COST: f32 = 0.5;
    for (pos, actions, mut energy) in query.iter_mut() {
        if actions.emit_signal < 0.1 {
            continue;
        }
        if energy.current < 5.0 {
            continue;
        }
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let amount = actions.emit_signal * 20.0;
        signal_grid.emit(tx, ty, amount);
        energy.current -= SIGNAL_ENERGY_COST;
    }
    timings.record("signal", _start.elapsed());
}

/// Neural-driven attack: creatures with high ATTACK output damage nearby creatures.
#[allow(clippy::type_complexity)]
pub fn neural_attack_system(
    spatial: Res<SpatialHash>,
    mut timings: ResMut<SystemTimings>,
    query: Query<
        (
            Entity,
            &Position,
            &CreaturePhenotype,
            &NeuralActions,
            &SpeciesId,
            &JuvenileState,
        ),
        With<Creature>,
    >,
    mut victim_query: Query<(&mut Health, &mut Shell, &JuvenileState), With<Creature>>,
    mut attacker_energy: Query<&mut Energy, With<Creature>>,
    mut nearby_buf: Local<Vec<Entity>>,
) {
    let _start = std::time::Instant::now();
    const NEURAL_ATTACK_RANGE: f32 = 25.0;
    const NEURAL_ATTACK_COST: f32 = 5.0;

    for (entity, pos, phenotype, actions, _species_id, juv) in query.iter() {
        if actions.attack < 0.3 {
            continue;
        }

        let Ok(mut energy) = attacker_energy.get_mut(entity) else {
            continue;
        };
        if energy.current < NEURAL_ATTACK_COST {
            continue;
        }

        spatial.query_nearby_to_vec(pos.0, NEURAL_ATTACK_RANGE, &mut nearby_buf);

        let mut attacked = false;
        for &other in nearby_buf.iter() {
            if other == entity {
                continue;
            }
            let Ok((mut victim_health, mut victim_shell, victim_juv)) = victim_query.get_mut(other)
            else {
                continue;
            };
            if victim_health.current <= 0.0 {
                continue;
            }

            // Raw damage scales with attack_power and neural output, then
            // juvenile/shell modifiers reduce what actually reaches the body.
            let raw = phenotype.0.attack_power * actions.attack * 3.0;
            let body = apply_attack_modifiers(
                raw,
                juv.mature_factor(),
                &mut victim_shell,
                victim_juv.mature_factor(),
            );
            victim_health.current -= body;
            attacked = true;
            break; // One target per tick
        }

        if attacked {
            energy.current -= NEURAL_ATTACK_COST;
        }
    }
    timings.record("neural_attack", _start.elapsed());
}

// ============================================================================
// NEURAL AI — Feed sensor array into brain, produce behavior weights
// ============================================================================

pub fn neural_ai_system(
    mut timings: ResMut<SystemTimings>,
    mut query: Query<(&SensorArray, &mut CreatureBrain, &mut BehaviorWeights), With<Creature>>,
) {
    let _start = std::time::Instant::now();
    let mut fixed_time = std::time::Duration::ZERO;
    let mut neat_time = std::time::Duration::ZERO;
    for (sensor, mut brain, mut weights) in query.iter_mut() {
        let is_fixed = matches!(&*brain, CreatureBrain::Fixed(_));
        let t0 = std::time::Instant::now();
        weights.weights = brain.forward(&sensor.data);
        let elapsed = t0.elapsed();
        if is_fixed {
            fixed_time += elapsed;
        } else {
            neat_time += elapsed;
        }
    }
    timings.record("neural_ai_fixed", fixed_time);
    timings.record("neural_ai_neat", neat_time);
    timings.record("neural_ai", _start.elapsed());
}
