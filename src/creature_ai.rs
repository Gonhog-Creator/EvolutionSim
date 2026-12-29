use bevy::prelude::*;

use crate::budget::Budget;
use crate::components::*;
use crate::config::Settings;
use crate::genome::{FoodType, Genome, SpeciesId};
use crate::jointed::JointedBody;
use crate::ledger::{Meter, Pool::*};
use crate::neural::{N_INPUTS, N_OUTPUTS};
use crate::spatial::SpatialHash;
use crate::state::SystemTimings;
use crate::world::{LightGrid, SignalGrid, WorldGrid};

// ============================================================================
// SENSOR SYSTEM — Per-creature perception of the world
// ============================================================================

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

/// Sensor layout (34 inputs, fixed maximum, unused eye slots zeroed):
/// 0-7:   Proprioception
///   0: energy, 1: health, 2: age, 3: hunger, 4: temperature_delta,
///   5: momentum, 6: angular_velocity, 7: oscillator
/// 8-11:  Tactile (contact_forward, contact_left, contact_right, contact_rear)
/// 12-16: Chemoreception (food_scent_forward, food_scent_lr,
///         pheromone_forward, pheromone_lr, nutrient_here)
/// 17-26: Vision (2 eyes x 5: intensity, hue, movement, creature, food)
/// 27-28: Vibration (sound_direction, sound_intensity)
/// 29-31: Social (kin_density_forward, kin_density_lr, nearest_genetic_similarity)
/// 32-33: World (pressure, ambient_light)
impl SensorArray {
    fn sense_tile_nutrients(&mut self, nutrients: f32) {
        // WorldGrid already stores a fraction, not a percentage.
        self.data[16] = nutrients.clamp(0.0, 1.0);
    }
}

/// Dissolved food ahead of the mouth against behind it, and on its left
/// against its right. Only animals with a jointed body smell in stereo. The
/// slots were reserved for eye motion and are zero in every other animal.
const SCENT_AHEAD: usize = 19;
const SCENT_LEFT: usize = 24;
/// Difference between two places, as a share of their mean, that gives half
/// of the strongest response. An assumption: it only has to be small, because
/// noses compare concentrations by ratio and adapt to the level around them.
const SCENT_HALF: f32 = 0.05;

fn scent_contrast(a: f32, b: f32) -> f32 {
    let ratio = 2.0 * (a - b) / (a + b).max(1e-3);
    ratio / (SCENT_HALF + ratio.abs())
}

/// What the right half of a paired nervous system senses, in its own terms:
/// its own side where the left half has the left.
pub(crate) fn mirrored(seen: &[f32; NUM_SENSORS], eyes: usize) -> [f32; NUM_SENSORS] {
    let mut data = *seen;
    if eyes == 2 {
        for i in 17..22 {
            data.swap(i, i + 5);
        }
    }
    data[SCENT_AHEAD] = seen[SCENT_AHEAD];
    data.swap(9, 10);
    // Turning, stroke, food side, pheromone side, neighbour side.
    for i in [6, 7, 13, 15, 27] {
        data[i] = -seen[i];
    }
    data[SCENT_LEFT] = -seen[SCENT_LEFT];
    data
}

/// Eyes of a body with two sides come as a pair, or as one on the midline.
fn paired_eyes(eyes: usize, angles: [f32; 2]) -> [f32; 2] {
    let side = angles[0].abs();
    match eyes {
        2 => [side, -side],
        _ if side > std::f32::consts::FRAC_PI_2 => [std::f32::consts::PI, 0.0],
        _ => [0.0; 2],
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
    for (i, &intensity) in spectrum.bands.iter().enumerate() {
        let b = i as f32;
        let r = band_response(b, peak, half_width);
        num += intensity * r;
        den += r;
    }
    if den < 0.001 {
        return 0.0;
    }
    num / den
}

/// Energy held by microbes and plankton in each tile, in units of dissolved food. A mouth
/// cannot tell a cloud of cells from the food leaking out of them, so the two
/// smell as one. Refilled before every use and never saved. Empty in worlds
/// without jointed animals.
#[derive(Resource, Default)]
pub struct MicrobeScent(Vec<f32>);

pub fn scent_microbes(
    jointed: Option<Res<crate::jointed::JointedWorld>>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    microbes: Query<(&Position, &Energy), With<Microbe>>,
    mut scent: ResMut<MicrobeScent>,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    scent.0.clear();
    if !jointed.is_some_and(|j| j.0) {
        return;
    }
    let sim = &settings.simulation;
    scent.0.resize(grid.width * grid.height, 0.0);
    for (pos, energy) in &microbes {
        let (x, y) = grid.world_to_tile(pos.0, sim.world_width, sim.world_height);
        // Steps of 1/1024 add up exactly, so the order of the microbes, which a
        // load changes, cannot change the sum.
        let units = energy.current / crate::sim::TILE_FORAGE_RATE;
        scent.0[y * grid.width + x] += (units * 1024.0).round() / 1024.0;
    }
    if let Some(plankton) = &grid.plankton {
        for (i, smell) in scent.0.iter_mut().enumerate() {
            *smell += plankton.amount(i);
        }
    }
    timings.record("microbe scent", _start.elapsed());
}

/// Populate sensor arrays for every creature. Runs before neural AI.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sensor_system(
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    light_grid: Res<LightGrid>,
    signal_grid: Res<SignalGrid>,
    sensor_spatial: Res<crate::spatial::SensorSpatialHash>,
    (microbes, budget): (Option<Res<MicrobeScent>>, crate::budget::Budget),
    stats: Res<crate::state::SimStats>,
    mut timings: ResMut<SystemTimings>,
    mut creature_query: Query<
        (
            Entity,
            &Position,
            &Velocity,
            &Energy,
            &Health,
            &Age,
            &BoundingBox,
            &CreaturePhenotype,
            &CreatureGenome,
            &SpeciesId,
            &SteeringOutput,
            &mut SensorArray,
            Option<&JointedBody>,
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
) {
    let _start = std::time::Instant::now();
    let w = grid.width;
    let h = grid.height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let max_depth = (h as f32 * 0.5).max(1.0);
    let grid = &*grid;
    let light_grid = &*light_grid;
    let signal_grid = &*signal_grid;
    let sensor_spatial = &*sensor_spatial;
    let elapsed_secs = stats.elapsed;
    let microbes = microbes.as_ref().map_or(&[][..], |m| &m.0);
    // Food that an animal cannot take up does not smell like food.
    let dissolved = budget.dissolved();

    // Each creature writes only its own SensorArray — safe to parallelize.
    creature_query.par_iter_mut().for_each(
        |(
            entity,
            pos,
            vel,
            energy,
            health,
            age,
            _bbox,
            phenotype,
            genome,
            _species_id,
            steering,
            mut sensor,
            jointed,
        )| {
            let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
            let tile = grid.tile(tx, ty);

            let facing = if let Some(jointed) = jointed {
                jointed.facing()
            } else if vel.0.length_squared() > 0.001 {
                vel.0.normalize()
            } else {
                Vec2::Y
            };
            let facing_angle = facing.y.atan2(facing.x);
            let left_vec = Vec2::new(-facing.y, facing.x);

            let eye_count = phenotype.0.eye_count.min(2);
            let eye_fov = phenotype.0.eye_fov;
            let eye_angles = match jointed {
                Some(_) => paired_eyes(eye_count, phenotype.0.eye_angles),
                None => phenotype.0.eye_angles,
            };
            let vision_range = phenotype.0.vision_range;
            let vision_range_sq = vision_range * vision_range;
            let probe_range = vision_range.max(80.0);
            let my_color = phenotype.0.color;

            // Per-eye tracking: max 2 eyes, unused slots stay zero.
            let mut eye_creature_dist = [f32::INFINITY; 2];
            let mut eye_creature_entity: [Option<Entity>; 2] = [None; 2];
            let mut eye_food_dist = [f32::INFINITY; 2];
            let mut eye_creature_color = [1.0f32; 2];
            let mut eye_creature_contrast = [1.0f32; 2];

            let mut nearest_creature_dist = f32::INFINITY;
            let mut nearest_creature_dir = Vec2::ZERO;
            let mut nearest_creature_entity: Option<Entity> = None;
            let mut nearest_food_dist = f32::INFINITY;
            let mut nearest_food_dir = Vec2::ZERO;
            let mut nearest_meat_dist = f32::INFINITY;
            let mut nearest_meat_dir = Vec2::ZERO;

            let mut pop_fwd = 0u32;
            let mut pop_lr = 0u32;

            let can_eat_meat = phenotype.0.food_mask & FoodType::Meat.mask() != 0;
            let can_eat_plants = phenotype.0.food_mask & FoodType::Plant.mask() != 0;

            let density_radius = 80.0;
            let density_radius_sq = density_radius * density_radius;

            for entry in sensor_spatial.nearby_buckets(pos.0, probe_range).flatten() {
                if entry.entity == entity {
                    continue;
                }
                let delta = entry.pos - pos.0;
                let dist_sq = delta.length_squared();
                if dist_sq < 0.01 {
                    continue;
                }

                // Population density (all creatures within radius).
                if entry.is_creature && dist_sq < density_radius_sq {
                    let dot_fwd = delta.dot(facing);
                    let dot_lr = delta.dot(left_vec);
                    if dot_fwd > 0.0 {
                        pop_fwd += 1;
                    }
                    if dot_lr.abs() > dot_fwd.abs() {
                        pop_lr += 1;
                    }
                }

                if dist_sq > vision_range_sq {
                    continue;
                }
                let dist = dist_sq.sqrt();
                // Skip what cannot change a reading, before working out its angle:
                // food this animal does not eat, and anything farther than what
                // every eye already sees. An eye never sees nearer than `nearest`.
                let edible = entry.food_fraction > 0.0
                    && if entry.is_meat {
                        can_eat_meat
                    } else {
                        can_eat_plants
                    };
                let eyes = 0..eye_count;
                let beyond = |seen: &[f32; 2]| eyes.clone().all(|i| dist >= seen[i]);
                let matters = if entry.is_creature {
                    !beyond(&eye_creature_dist) || can_eat_meat && !beyond(&eye_food_dist)
                } else {
                    edible && (!beyond(&eye_food_dist) || entry.is_meat && dist < nearest_meat_dist)
                };
                if !matters {
                    continue;
                }
                let angle = delta.y.atan2(delta.x);
                let rel_angle = wrap_angle(angle - facing_angle);

                // Assign to nearest eye cone.
                let mut best_eye = 0usize;
                let mut best_diff = f32::INFINITY;
                let eyes = &eye_angles[..eye_count];
                for (i, &direction) in eyes.iter().enumerate() {
                    let diff = angle_diff(rel_angle, direction);
                    if diff < best_diff {
                        best_diff = diff;
                        best_eye = i;
                    }
                }
                if best_diff > eye_fov {
                    continue;
                }

                if entry.is_creature {
                    if dist < nearest_creature_dist {
                        nearest_creature_dist = dist;
                        nearest_creature_dir = delta / dist;
                        nearest_creature_entity = Some(entry.entity);
                    }
                    if dist < eye_creature_dist[best_eye] {
                        eye_creature_dist[best_eye] = dist;
                        eye_creature_entity[best_eye] = Some(entry.entity);
                    }
                    if can_eat_meat {
                        if dist < nearest_food_dist {
                            nearest_food_dist = dist;
                            nearest_food_dir = delta / dist;
                        }
                        if dist < eye_food_dist[best_eye] {
                            eye_food_dist[best_eye] = dist;
                        }
                    }
                } else if can_eat_meat && entry.is_meat && entry.food_fraction > 0.0 {
                    if dist < nearest_meat_dist {
                        nearest_meat_dist = dist;
                        nearest_meat_dir = delta / dist;
                    }
                    if dist < nearest_food_dist {
                        nearest_food_dist = dist;
                        nearest_food_dir = delta / dist;
                    }
                    if dist < eye_food_dist[best_eye] {
                        eye_food_dist[best_eye] = dist;
                    }
                } else if can_eat_plants && !entry.is_meat && entry.food_fraction > 0.0 {
                    if dist < nearest_food_dist {
                        nearest_food_dist = dist;
                        nearest_food_dir = delta / dist;
                    }
                    if dist < eye_food_dist[best_eye] {
                        eye_food_dist[best_eye] = dist;
                    }
                }
            }

            // Resolve creature details for nearest neighbor and per-eye targets.
            let mut nearest_creature_genome: Option<&Genome> = None;
            if let Some(other_entity) = nearest_creature_entity
                && let Ok((_, _, _, other_genome, _)) = all_creature_query.get(other_entity)
            {
                nearest_creature_genome = Some(&other_genome.0);
            }

            for i in 0..eye_count {
                if let Some(other_entity) = eye_creature_entity[i]
                    && let Ok((_, other_pos, other_pheno, _, _)) =
                        all_creature_query.get(other_entity)
                {
                    eye_creature_color[i] = rgb_dist(my_color, other_pheno.0.color);
                    let (otx, oty) = grid.world_to_tile(other_pos.0, world_width, world_height);
                    let other_tile = grid.tile(otx, oty);
                    let tile_color = other_tile.kind.color().to_linear();
                    let tile_rgb = [tile_color.red, tile_color.green, tile_color.blue];
                    eye_creature_contrast[i] = rgb_dist(other_pheno.0.color, tile_rgb);
                }
            }

            // Reset all sensors so unused slots are zero.
            sensor.data = [0.0; NUM_SENSORS];

            // === Proprioception (0-7) ===
            sensor.data[0] = (energy.current / energy.max).clamp(0.0, 1.0);
            sensor.data[1] = (health.current / health.max).clamp(0.0, 1.0);
            sensor.data[2] = (age.0 / 120.0).clamp(0.0, 1.0);
            sensor.data[3] = 1.0 - (energy.current / energy.max).clamp(0.0, 1.0);
            sensor.data[4] =
                ((tile.temperature - phenotype.0.thermal_pref) / 40.0).clamp(-1.0, 1.0);
            sensor.data[5] = (vel.0.length() / swim_limit(&phenotype.0)).clamp(0.0, 1.0);
            sensor.data[6] = steering.turn;
            sensor.data[7] = if let Some(jointed) = jointed {
                // A jointed body feels its own stroke instead of a clock.
                jointed.phase.sin() as f32
            } else {
                let osc_period = phenotype.0.oscillator_period.max(0.1);
                (elapsed_secs * std::f32::consts::TAU / osc_period).sin()
            };

            // === Tactile (8-11) ===
            // Body-relative ray casts to the nearest solid tile.
            const RAY_STEPS: usize = 8;
            const RAY_STEP: f32 = 8.0;
            let ray_solid = |dir: Vec2| -> f32 {
                for i in 1..=RAY_STEPS {
                    let p = pos.0 + dir * (i as f32 * RAY_STEP);
                    if grid.is_solid_at(p, world_width, world_height) {
                        return (i as f32) / (RAY_STEPS as f32);
                    }
                }
                1.0
            };
            sensor.data[8] = ray_solid(facing);
            sensor.data[9] = ray_solid(left_vec);
            sensor.data[10] = ray_solid(-left_vec);
            sensor.data[11] = ray_solid(-facing);

            // === Chemoreception (12-16) ===
            // Meat scent is boosted so it dominates the chemoreception channels when
            // nearby, making it easier for predators to track down ephemeral corpses.
            const MEAT_SCENT_MULTIPLIER: f32 = 3.0;
            if nearest_food_dist.is_finite() || nearest_meat_dist.is_finite() {
                let food_intensity = if nearest_food_dist.is_finite() {
                    (1.0 / (1.0 + nearest_food_dist / 100.0)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let meat_intensity = if nearest_meat_dist.is_finite() {
                    (MEAT_SCENT_MULTIPLIER / (1.0 + nearest_meat_dist / 100.0)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if meat_intensity > food_intensity {
                    sensor.data[12] =
                        (nearest_meat_dir.dot(facing) * meat_intensity).clamp(-1.0, 1.0);
                    sensor.data[13] =
                        (nearest_meat_dir.dot(left_vec) * meat_intensity).clamp(-1.0, 1.0);
                } else {
                    sensor.data[12] =
                        (nearest_food_dir.dot(facing) * food_intensity).clamp(-1.0, 1.0);
                    sensor.data[13] =
                        (nearest_food_dir.dot(left_vec) * food_intensity).clamp(-1.0, 1.0);
                }
            }
            let sig_here = signal_grid.get(tx, ty);
            let sig_fwd = {
                let dx = facing.x.round() as i32;
                let dy = facing.y.round() as i32;
                let sx = (tx as i32 + dx).clamp(0, w as i32 - 1) as usize;
                let sy = (ty as i32 + dy).clamp(0, h as i32 - 1) as usize;
                signal_grid.get(sx, sy)
            };
            let sig_lr = {
                let dx = (-facing.y).round() as i32;
                let dy = facing.x.round() as i32;
                let sx = (tx as i32 + dx).clamp(0, w as i32 - 1) as usize;
                let sy = (ty as i32 + dy).clamp(0, h as i32 - 1) as usize;
                signal_grid.get(sx, sy)
            };
            sensor.data[14] = ((sig_fwd - sig_here) / 255.0).clamp(-1.0, 1.0);
            sensor.data[15] = ((sig_lr - sig_here) / 255.0).clamp(-1.0, 1.0);
            let plankton = grid.plankton.as_ref();
            let plankton = plankton.map_or(0.0, |p| p.amount(ty * w + tx));
            sensor.sense_tile_nutrients(grid.edible(tx, ty) * dissolved + plankton);

            // === Vision (17-26) ===
            for i in 0..eye_count {
                let base = 17 + i * 5;
                let creature_dist = eye_creature_dist[i];
                let food_dist = eye_food_dist[i];
                let object_dist = creature_dist.min(food_dist);
                sensor.data[base] = if object_dist.is_finite() {
                    (1.0 / (1.0 + object_dist / 100.0)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                sensor.data[base + 1] = eye_creature_color[i].clamp(0.0, 1.0);
                // Movement channel not tracked yet; reserved for future optic-flow.
                sensor.data[base + 2] = 0.0;
                sensor.data[base + 3] = if creature_dist.is_finite() {
                    (1.0 / (1.0 + creature_dist / 100.0)).clamp(0.0, 1.0)
                        * eye_creature_contrast[i].clamp(0.0, 1.0)
                } else {
                    0.0
                };
                sensor.data[base + 4] = if food_dist.is_finite() {
                    (1.0 / (1.0 + food_dist / 100.0)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }

            if let Some(jointed) = jointed {
                let mouth = pos.0 + jointed.mouth();
                let apart = 8.0 * phenotype.0.size;
                let smell = |d: Vec2| {
                    grid.dissolved(
                        mouth + d * apart,
                        world_width,
                        world_height,
                        microbes,
                        dissolved,
                    )
                };
                // Beside rock only one side smells anything, so there is nothing
                // to compare.
                let compare = |d: Vec2| match (smell(d), smell(-d)) {
                    (Some(a), Some(b)) => scent_contrast(a, b),
                    _ => 0.0,
                };
                sensor.data[SCENT_AHEAD] = compare(facing);
                sensor.data[SCENT_LEFT] = compare(left_vec);
                // One pheromone reading on each side, like the noses above.
                let side = |d: Vec2| {
                    let (x, y) = grid.world_to_tile(pos.0 + d * 20.0, world_width, world_height);
                    signal_grid.get(x, y)
                };
                sensor.data[15] = ((side(left_vec) - side(-left_vec)) / 510.0).clamp(-1.0, 1.0);
            }

            // === Vibration (27-28) ===
            if nearest_creature_dist.is_finite() {
                let sound_angle = nearest_creature_dir.y.atan2(nearest_creature_dir.x);
                sensor.data[27] = (wrap_angle(sound_angle - facing_angle) / std::f32::consts::PI)
                    .clamp(-1.0, 1.0);
                sensor.data[28] = (1.0 / (1.0 + nearest_creature_dist / 100.0)).clamp(0.0, 1.0);
            }

            // === Social (29-31) ===
            sensor.data[29] = (pop_fwd as f32 / 10.0).clamp(0.0, 1.0);
            sensor.data[30] = (pop_lr as f32 / 10.0).clamp(0.0, 1.0);
            sensor.data[31] = if let Some(other_g) = nearest_creature_genome {
                let dist = SpeciesId::genome_distance(&genome.0, other_g) as f32;
                1.0 - (dist / 32.0).clamp(0.0, 1.0)
            } else {
                0.0
            };

            // === World (32-33) ===
            sensor.data[32] = (tile.depth / max_depth).clamp(0.0, 1.0);
            let tile_light = light_grid.light(tx, ty);
            sensor.data[33] = (spectral_signal(
                &tile_light.spectrum,
                phenotype.0.sens_peak,
                phenotype.0.sens_width,
            ) * phenotype.0.sens_strength)
                .clamp(0.0, 1.0);
        },
    );
    timings.record("sensor", _start.elapsed());
}

// ============================================================================
// MOTOR SYSTEM — Differential drive + organ-scaled actions
// ============================================================================

/// Neural output indices. The network always produces 5 scalars; the motor
/// outputs are bilateral muscle activations and the action outputs are scaled
/// by the corresponding body organ before they affect the world.
pub mod motor {
    pub const LEFT: usize = 0;
    pub const RIGHT: usize = 1;
    pub const EAT: usize = 2;
    pub const ATTACK: usize = 3;
    pub const EMIT: usize = 4;
}

// One standard founder spans eight world units. Express the inherited
// speed in half-body lengths per second, in both sensing and actuation.
fn swim_limit(ph: &crate::genome::Phenotype) -> f32 {
    4. * ph.speed * ph.size.powf(-0.42)
}

// Opposite stroke phases cancel. A coordinated return stroke can still
// propel the animal instead of being discarded by the nonnegative speed cap.
fn stroke(left: f32, right: f32) -> f32 {
    (left + right).abs() * 0.5
}

/// Steering output produced by the motor system (kept for debug/visualization).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct SteeringOutput {
    pub force: Vec2,
    /// Normalized neural turn command, in [-1, 1].
    pub turn: f32,
}

/// Raw neural outputs. [-1, 1] for motor channels, [0, 1] for action channels.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct NeuralOutputs {
    pub values: [f32; N_OUTPUTS],
}

/// Non-steering neural actions extracted from raw outputs and scaled by organ size.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct NeuralActions {
    pub eat: f32,
    pub attack: f32,
    pub emit_signal: f32,
}

/// Convert bilateral muscle outputs into velocity and turn rate. The only
/// hard-coded physics here is how two motor channels produce forward motion and
/// rotation; everything else (food seeking, fleeing, hunting) is learned.
#[allow(clippy::type_complexity)]
pub fn motor_system(
    time: Res<Time>,
    living: Option<Res<crate::microbes::LivingMicrobes>>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<
        (
            &NeuralOutputs,
            &CreaturePhenotype,
            &CreatureBodyPlan,
            &Position,
            &MemoryTarget,
            &mut Velocity,
            &mut SteeringOutput,
            &mut NeuralActions,
            Option<&JointedBody>,
        ),
        With<Creature>,
    >,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let swallow = living.is_some_and(|l| l.swallow);

    for (
        outputs,
        phenotype,
        body_plan,
        pos,
        memory_target,
        mut vel,
        mut steering,
        mut actions,
        jointed,
    ) in query.iter_mut()
    {
        // Scale action outputs by organ presence so a creature without a jaw
        // cannot bite, and one without a gland cannot emit pheromones.
        let mouth = body_plan.0.mouth_size;
        let jaw = body_plan.0.jaw_size;
        let gland = body_plan.0.gland_size;
        actions.eat = outputs.values[motor::EAT].max(0.0) * mouth;
        actions.attack = outputs.values[motor::ATTACK].max(0.0)
            * if swallow && crate::hunting::jawless(&body_plan.0) {
                mouth
            } else {
                jaw
            };
        actions.emit_signal = outputs.values[motor::EMIT].max(0.0) * gland;

        // `swim_system` drives jointed muscles. No target speed or remembered
        // steering applies to them. The brain feels how fast its head turns.
        if let Some(jointed) = jointed {
            steering.turn = jointed.turning();
            steering.force = Vec2::ZERO;
            continue;
        }

        // Size-based speed cap: larger creatures are slower (drag-limited)
        // max_speed ∝ size^(-0.42) from balancing drag power with metabolic power
        let size_speed_cap = swim_limit(&phenotype.0);
        let max_speed = size_speed_cap;
        let max_turn = phenotype.0.turn_rate * (1.0 + body_plan.0.fin_size * 0.5);
        let tail_boost = 1.0 + body_plan.0.tail_len * 0.5;

        let left = outputs.values[motor::LEFT].clamp(-1.0, 1.0);
        let right = outputs.values[motor::RIGHT].clamp(-1.0, 1.0);

        // Differential drive: average = forward thrust, difference = rotation.
        let mut target_speed = stroke(left, right) * max_speed * tail_boost;
        let mut target_turn = (right - left) * 0.5 * max_turn;

        // Blend in a small memory-based steering bias. The neural network keeps
        // primary control; memory only nudles the creature toward remembered
        // food, mates, or away from predators.
        const MEMORY_STEERING_GAIN: f32 = 0.25;
        if let Some(target) = memory_target.target {
            let to_target = target.position - pos.0;
            let target_angle = to_target.y.atan2(to_target.x);
            let speed = vel.0.length();
            let current_angle = if speed > 0.001 {
                vel.0.y.atan2(vel.0.x)
            } else {
                std::f32::consts::FRAC_PI_2
            };
            let mut angle_diff = wrap_angle(target_angle - current_angle);
            if target.memory_type == MemoryType::Predator {
                // Flee: turn away from the predator.
                angle_diff = wrap_angle(angle_diff + std::f32::consts::PI);
                target_speed = target_speed.max(max_speed * 0.6);
            }
            target_turn += angle_diff.clamp(-max_turn, max_turn) * MEMORY_STEERING_GAIN;
        }

        steering.turn = (target_turn / max_turn).clamp(-1.0, 1.0);

        let speed = vel.0.length();
        let current_angle = if speed > 0.001 {
            vel.0.y.atan2(vel.0.x)
        } else {
            std::f32::consts::FRAC_PI_2
        };

        // Smoothly accelerate toward the target speed and turn rate.
        let accel = (target_speed - speed) * 3.0;
        let new_speed = (speed + accel * dt).clamp(0.0, max_speed);
        let new_angle = current_angle + target_turn * dt;

        vel.0 = Vec2::new(new_angle.cos(), new_angle.sin()) * new_speed;
        steering.force = Vec2::new(new_angle.cos(), new_angle.sin()) * (new_speed - speed);
    }
    timings.record("motor", _start.elapsed());
}

/// Creatures emit pheromone signals based on their neural EMIT_SIGNAL output.
pub fn signal_emission_system(
    (mut meter, budget, time): (Meter, Budget, Res<Time>),
    settings: Res<Settings>,
    mut signal_grid: ResMut<SignalGrid>,
    grid: Res<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<(&Position, &NeuralActions, &CreaturePhenotype, &mut Energy), With<Creature>>,
) {
    let _start = std::time::Instant::now();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    const SIGNAL_ENERGY_COST: f32 = 0.5;
    for (pos, actions, body, mut energy) in query.iter_mut() {
        if actions.emit_signal < 0.1 {
            continue;
        }
        if energy.current < 5.0 {
            continue;
        }
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let amount = actions.emit_signal * 20.0;
        signal_grid.emit(tx, ty, amount);
        let before = energy.current;
        energy.current -= budget.signal(
            body.0.size,
            actions.emit_signal,
            time.delta_secs(),
            SIGNAL_ENERGY_COST,
        );
        meter.change(Animal, "signal", before, energy.current);
    }
    timings.record("signal", _start.elapsed());
}

/// Neural-driven attack: creatures with high ATTACK output damage nearby creatures.
/// Older worlds strike and pay on every tick. Under the real energy budget
/// `hunting_system` does this instead.
#[allow(clippy::type_complexity)]
pub fn neural_attack_system(
    (mut meter, budget): (Meter, Budget),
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
            Option<&JointedBody>,
        ),
        With<Creature>,
    >,
    mut victim_query: Query<(&mut Health, &JuvenileState, &Position), With<Creature>>,
    mut attacker_energy: Query<&mut Energy, With<Creature>>,
    mut nearby_buf: Local<Vec<Entity>>,
) {
    if budget.real() {
        return;
    }
    let _start = std::time::Instant::now();
    const NEURAL_ATTACK_RANGE: f32 = 25.0;
    const NEURAL_ATTACK_COST: f32 = 5.0;

    for (entity, pos, phenotype, actions, _species_id, juv, jointed) in query.iter() {
        let pos = &Position(jointed.map_or(pos.0, |j| pos.0 + j.mouth()));
        if actions.attack < 0.3 {
            continue;
        }

        let Ok(mut energy) = attacker_energy.get_mut(entity) else {
            continue;
        };
        if energy.current < NEURAL_ATTACK_COST {
            continue;
        }

        spatial.query_reach_to_vec(pos.0, NEURAL_ATTACK_RANGE, &mut nearby_buf);

        let mut attacked = false;
        for &other in nearby_buf.iter() {
            if other == entity {
                continue;
            }
            let Ok((mut victim_health, victim_juv, victim_pos)) = victim_query.get_mut(other)
            else {
                continue;
            };
            // The spatial hash returns whole buckets, including targets beyond reach.
            if victim_health.current <= 0.0
                || pos.0.distance_squared(victim_pos.0) > NEURAL_ATTACK_RANGE * NEURAL_ATTACK_RANGE
            {
                continue;
            }

            // Raw damage scales with attack_power and neural output, then
            // juvenile modifiers reduce what actually reaches the body.
            let raw = phenotype.0.attack_power * actions.attack * 3.0;
            let body = apply_attack_modifiers(raw, juv.mature_factor(), victim_juv.mature_factor());
            victim_health.current -= body;
            attacked = true;
            break; // One target per tick
        }

        if attacked {
            let before = energy.current;
            energy.current -= NEURAL_ATTACK_COST;
            meter.change(Animal, "neural attack", before, energy.current);
        }
    }
    timings.record("neural_attack", _start.elapsed());
}

// ============================================================================
// NEURAL AI — Feed sensor array into brain, produce behavior weights
// ============================================================================

#[allow(clippy::type_complexity)]
pub fn neural_ai_system(
    mut timings: ResMut<SystemTimings>,
    mut query: Query<
        (
            &SensorArray,
            &mut CreatureBrain,
            &mut NeuralOutputs,
            &CreaturePhenotype,
            Has<JointedBody>,
        ),
        With<Creature>,
    >,
) {
    let _start = std::time::Instant::now();
    let fixed_nanos = std::sync::atomic::AtomicU64::new(0);
    let neat_nanos = std::sync::atomic::AtomicU64::new(0);
    query
        .par_iter_mut()
        .for_each(|(sensor, mut brain, mut outputs, body, two_sided)| {
            let is_fixed = matches!(&*brain, CreatureBrain::Fixed(_));
            let t0 = std::time::Instant::now();
            outputs.values = match &mut *brain {
                CreatureBrain::Fixed(b) if two_sided => b.forward_paired(
                    &sensor.data,
                    &mirrored(&sensor.data, body.0.eye_count.min(2)),
                ),
                brain => brain.forward(&sensor.data),
            };
            let elapsed = t0.elapsed();
            if is_fixed {
                fixed_nanos.fetch_add(
                    elapsed.as_nanos() as u64,
                    std::sync::atomic::Ordering::Relaxed,
                );
            } else {
                neat_nanos.fetch_add(
                    elapsed.as_nanos() as u64,
                    std::sync::atomic::Ordering::Relaxed,
                );
            }
        });
    let fixed_time =
        std::time::Duration::from_nanos(fixed_nanos.load(std::sync::atomic::Ordering::Relaxed));
    let neat_time =
        std::time::Duration::from_nanos(neat_nanos.load(std::sync::atomic::Ordering::Relaxed));
    timings.record("neural_ai_fixed", fixed_time);
    timings.record("neural_ai_neat", neat_time);
    timings.record("neural_ai", _start.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nutrient_sensor_preserves_the_grid_fraction() {
        let mut sensor = SensorArray::default();
        for (store, expected) in [
            (-0.1, 0.0),
            (0.0, 0.0),
            (0.65, 0.65),
            (1.0, 1.0),
            (1.1, 1.0),
        ] {
            sensor.sense_tile_nutrients(store);
            assert_eq!(sensor.data[16], expected);
        }
    }

    /// Swapping left and right in the world swaps the muscles and nothing else,
    /// through every kind of neuron and with memory.
    #[test]
    fn a_mirrored_world_gives_mirrored_movement() {
        for eyes in 0..=2 {
            for seed in 0..50 {
                let [mut here, mut there] = [0; 2].map(|_| crate::neural::Brain::from_seed(seed));
                let mut turned = 0.0;
                for tick in 0..20 {
                    let seen =
                        std::array::from_fn(|i| ((i * 7 + tick * 13 + 3) as f32 * 0.71).sin());
                    let swapped = mirrored(&seen, eyes);
                    assert_eq!(mirrored(&swapped, eyes), seen);
                    let a = here.forward_paired(&seen, &swapped);
                    let b = there.forward_paired(&swapped, &seen);
                    assert_eq!([a[0], a[1]], [b[1], b[0]]);
                    assert_eq!(a[2..], b[2..]);
                    turned += (a[0] - a[1]).abs();
                }
                assert!(turned > 0.0);
            }
        }
    }

    /// Microbes add to the smell of their own tile, in any order, and only in
    /// worlds with jointed animals.
    #[test]
    fn microbes_smell_like_the_food_they_hold() {
        let smell = |jointed: bool, order: [f32; 3]| {
            let mut app = App::new();
            let settings = Settings::default();
            let sim = &settings.simulation;
            let grid = WorldGrid::new(sim.world_tiles_width, sim.world_tiles_height);
            let (x, y) = grid.world_to_tile(Vec2::ZERO, sim.world_width, sim.world_height);
            let here = y * grid.width + x;
            app.insert_resource(settings)
                .insert_resource(grid)
                .insert_resource(crate::jointed::JointedWorld(jointed))
                .init_resource::<MicrobeScent>()
                .init_resource::<SystemTimings>()
                .add_systems(Update, scent_microbes);
            for current in order {
                app.world_mut().spawn((
                    Microbe,
                    Position(Vec2::ZERO),
                    Energy { current, max: 60.0 },
                ));
            }
            app.update();
            app.update();
            let scent = &app.world().resource::<MicrobeScent>().0;
            (scent.get(here).copied(), scent.iter().sum::<f32>())
        };
        let (here, total) = smell(true, [7.3, 31.1, 59.9]);
        assert!((here.unwrap() - 98.3 / 12.0).abs() < 0.01);
        assert_eq!(here.unwrap(), total);
        assert_eq!(smell(true, [59.9, 7.3, 31.1]).0, here);
        assert_eq!(smell(false, [7.3, 31.1, 59.9]).0, None);
    }

    #[test]
    fn eyes_and_noses_have_two_equal_sides() {
        assert_eq!(paired_eyes(2, [-0.7, 2.0]), [0.7, -0.7]);
        assert_eq!(paired_eyes(1, [-0.7, 2.0])[0], 0.0);
        assert_eq!(scent_contrast(0.0, 0.0), 0.0);
        assert_eq!(scent_contrast(0.3, 0.2), -scent_contrast(0.2, 0.3));
        // The ratio counts, not the level, and it saturates.
        assert!((scent_contrast(0.3, 0.2) - scent_contrast(0.6, 0.4)).abs() < 1e-6);
        assert!(scent_contrast(1.0, 0.0) < 1.0);
    }

    #[test]
    fn sensor_array_matches_neural_input_count() {
        assert_eq!(NUM_SENSORS, crate::neural::N_INPUTS);
    }

    #[test]
    fn motor_indices_cover_neural_outputs() {
        // Differential drive + three action outputs must exactly fill the 5 outputs.
        const { assert!(motor::LEFT < crate::neural::N_OUTPUTS) };
        const { assert!(motor::RIGHT < crate::neural::N_OUTPUTS) };
        const { assert!(motor::EAT < crate::neural::N_OUTPUTS) };
        const { assert!(motor::ATTACK < crate::neural::N_OUTPUTS) };
        const { assert!(motor::EMIT < crate::neural::N_OUTPUTS) };
        assert_eq!(crate::neural::N_OUTPUTS, 5);
    }

    #[test]
    fn neural_outputs_default_is_zero() {
        let outputs = NeuralOutputs::default();
        assert!(outputs.values.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn neural_actions_default_is_zero() {
        let actions = NeuralActions::default();
        assert_eq!(actions.eat, 0.0);
        assert_eq!(actions.attack, 0.0);
        assert_eq!(actions.emit_signal, 0.0);
    }

    #[test]
    fn steering_output_default_is_zero() {
        let steering = SteeringOutput::default();
        assert_eq!(steering.force, Vec2::ZERO);
        assert_eq!(steering.turn, 0.0);
    }

    #[test]
    fn differential_drive_math_is_symmetric() {
        // Equal left/right motor outputs produce forward motion and zero turn.
        let left = 0.8_f32;
        let right = 0.8_f32;
        let target_speed = stroke(left, right);
        let target_turn = (right - left) * 0.5;
        assert!((target_speed - 0.8).abs() < 1e-6);
        assert!(target_turn.abs() < 1e-6);

        assert_eq!(stroke(-0.8, -0.8), stroke(0.8, 0.8));
        // Opposite motor outputs produce rotation and zero forward thrust.
        let left = -0.5_f32;
        let right = 0.5_f32;
        let target_speed = stroke(left, right);
        let target_turn = (right - left) * 0.5;
        assert!(target_speed.abs() < 1e-6);
        assert!((target_turn - 0.5).abs() < 1e-6);
    }

    #[test]
    fn rgb_distance_is_zero_for_identical_colors() {
        let color = [0.5_f32, 0.3, 0.2];
        assert!(rgb_dist(color, color).abs() < 1e-6);
    }

    #[test]
    fn rgb_distance_is_symmetric() {
        let a = [0.2_f32, 0.4, 0.6];
        let b = [0.8_f32, 0.1, 0.3];
        assert!((rgb_dist(a, b) - rgb_dist(b, a)).abs() < 1e-6);
    }

    // === ECO-10A: food perception against edible resources ===

    const CELL: f32 = 100.0;
    /// Chemoreception direction channels (body-relative food bearing).
    const FOOD_FWD: usize = 12;
    const FOOD_LEFT: usize = 13;
    /// Eye 0 food proximity channel.
    const EYE_FOOD: usize = 17 + 4;

    fn perception_app() -> App {
        let mut app = App::new();
        app.insert_resource(Settings::default())
            .insert_resource(WorldGrid::new(120, 120))
            .insert_resource(LightGrid::new(120, 120))
            .insert_resource(SignalGrid::new(120, 120))
            .insert_resource(crate::state::SimStats::default())
            .insert_resource(SystemTimings::default())
            .insert_resource(SpatialHash::new(CELL))
            .insert_resource(crate::spatial::SensorSpatialHash::new(CELL))
            .insert_resource(Time::<()>::default())
            .add_systems(
                Update,
                (
                    crate::spatial::rebuild_spatial_hash,
                    sensor_system,
                    crate::sim::memory_formation_system,
                )
                    .chain(),
            );
        app
    }

    fn spawn_animal(app: &mut App, food_mask: u8, energy: f32) -> Entity {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(11);
        let genome = Genome::from_rng(&mut rng);
        let entity = app
            .world_mut()
            .spawn(CreatureBundle::new(
                Vec2::ZERO,
                genome,
                &mut rng,
                None,
                energy,
            ))
            .id();
        {
            let mut phenotype = app
                .world_mut()
                .get_mut::<CreaturePhenotype>(entity)
                .unwrap();
            phenotype.0.food_mask = food_mask;
            phenotype.0.eye_count = 1;
            phenotype.0.eye_angles = [0.0, 0.0];
            phenotype.0.eye_fov = std::f32::consts::PI;
            phenotype.0.vision_range = 200.0;
        }
        entity
    }

    #[test]
    fn neural_attack_skips_distant_bucket_entries_before_charging() {
        let mut app = App::new();
        app.init_resource::<SystemTimings>()
            .insert_resource(SpatialHash::new(100.0))
            .add_systems(Update, neural_attack_system);
        let attacker = spawn_animal(&mut app, FoodType::Meat.mask(), 100.0);
        let far = spawn_animal(&mut app, 0, 100.0);
        let near = spawn_animal(&mut app, 0, 100.0);
        let world = app.world_mut();
        world.entity_mut(attacker).insert(NeuralActions {
            attack: 1.0,
            ..default()
        });
        world
            .get_mut::<CreaturePhenotype>(attacker)
            .unwrap()
            .0
            .attack_power = 2.0;
        let outside = Vec2::new(24.0, 8.0);
        world.get_mut::<Position>(far).unwrap().0 = outside;
        world.resource_mut::<SpatialHash>().insert(far, outside);
        let energy = world.get::<Energy>(attacker).unwrap().current;
        let health = world.get::<Health>(far).unwrap().current;
        app.update();
        assert_eq!(app.world().get::<Health>(far).unwrap().current, health);
        assert_eq!(app.world().get::<Energy>(attacker).unwrap().current, energy);

        let world = app.world_mut();
        let boundary = Vec2::new(24.0, 7.0);
        world.get_mut::<Position>(near).unwrap().0 = boundary;
        world.resource_mut::<SpatialHash>().insert(near, boundary);
        let before = world.get::<Health>(near).unwrap().current;
        app.update();
        assert!(app.world().get::<Health>(near).unwrap().current < before);
        assert_eq!(app.world().get::<Health>(far).unwrap().current, health);
        assert_eq!(
            app.world().get::<Energy>(attacker).unwrap().current,
            energy - 5.0
        );
    }

    fn spawn_bud(app: &mut App, y: f32, remaining: f32, is_meat: bool, inedible: bool) -> Entity {
        let entity = app
            .world_mut()
            .spawn((
                Position(Vec2::new(0.0, y)),
                FoodBud {
                    remaining,
                    max_energy: 10.0,
                    base_size: 1.0,
                    is_meat,
                    growth_rate: 0.0,
                    plant: None,
                    attached_node: None,
                    offset_along: 0.0,
                },
            ))
            .id();
        if inedible {
            app.world_mut().entity_mut(entity).insert(Inedible);
        }
        entity
    }

    fn food_bearing(app: &mut App, animal: Entity) -> (f32, f32, f32) {
        let sensor = app.world().get::<SensorArray>(animal).unwrap();
        (
            sensor.data[FOOD_FWD],
            sensor.data[FOOD_LEFT],
            sensor.data[EYE_FOOD],
        )
    }

    /// Intensity the chemoreception channel reports for a food item straight
    /// ahead at `dist`: 1 / (1 + dist / 100).
    fn expected_bearing(dist: f32) -> f32 {
        1.0 / (1.0 + dist / 100.0)
    }

    fn cached_targets(app: &App, entity: Entity) -> usize {
        let mut entries = Vec::new();
        app.world()
            .resource::<crate::spatial::SensorSpatialHash>()
            .query_nearby(Vec2::ZERO, 250.0, &mut entries);
        entries.iter().filter(|e| e.entity == entity).count()
    }

    #[test]
    fn sensor_cache_evicts_a_corpse_before_position_removal() {
        let mut app = perception_app();
        let animal = spawn_animal(&mut app, FoodType::Plant.mask(), 50.0);
        app.update();
        assert_eq!(cached_targets(&app, animal), 1);
        app.world_mut()
            .entity_mut(animal)
            .remove::<Creature>()
            .insert(Corpse {
                elapsed: 0.0,
                creature_size: 6.0,
                meat_energy: 15.0,
            });
        app.world_mut().get_mut::<Position>(animal).unwrap().0.y = 120.0;
        app.update();
        assert_eq!(cached_targets(&app, animal), 0);
        let mut nearby = Vec::new();
        app.world().resource::<SpatialHash>().query_nearby_to_vec(
            Vec2::new(0.0, 120.0),
            5.0,
            &mut nearby,
        );
        assert!(nearby.contains(&animal));
        app.world_mut().despawn(animal);
        let meat = spawn_bud(&mut app, 120.0, 10.0, true, false);
        app.update();
        assert_eq!(cached_targets(&app, animal), 0);
        assert_eq!(cached_targets(&app, meat), 1);
    }

    #[test]
    fn sensor_cache_tracks_food_role_changes_without_position_changes() {
        let mut app = perception_app();
        let bud = spawn_bud(&mut app, 50.0, 10.0, false, false);
        app.update();
        assert_eq!(cached_targets(&app, bud), 1);
        app.world_mut().entity_mut(bud).insert(Inedible);
        app.update();
        assert_eq!(cached_targets(&app, bud), 0);
        app.world_mut().entity_mut(bud).remove::<Inedible>();
        app.update();
        assert_eq!(cached_targets(&app, bud), 1);
        app.world_mut().entity_mut(bud).remove::<FoodBud>();
        app.update();
        assert_eq!(cached_targets(&app, bud), 0);
    }

    #[test]
    fn plant_eater_targets_the_funded_bud_past_leaf_empty_and_meat() {
        let mut app = perception_app();
        let animal = spawn_animal(&mut app, crate::genome::FOOD_PLANT, 50.0);
        spawn_bud(&mut app, 30.0, 10.0, false, true); // decorative leaf, nearest
        spawn_bud(&mut app, 40.0, 0.0, false, false); // exhausted bud
        spawn_bud(&mut app, 50.0, 10.0, true, false); // meat
        let funded = spawn_bud(&mut app, 80.0, 10.0, false, false);
        app.update();

        let (fwd, left, eye) = food_bearing(&mut app, animal);
        let expected = expected_bearing(80.0);
        assert!(
            (fwd - expected).abs() < 1e-3 && left.abs() < 1e-3 && (eye - expected).abs() < 1e-3,
            "perception must point at the funded bud at 80 (entity {funded:?}), got fwd={fwd} left={left} eye={eye}"
        );
    }

    #[test]
    fn plant_eater_ignores_meat_in_the_food_direction() {
        let mut app = perception_app();
        let animal = spawn_animal(&mut app, crate::genome::FOOD_PLANT, 50.0);
        spawn_bud(&mut app, 30.0, 10.0, true, false); // meat, nearest
        spawn_bud(&mut app, 80.0, 10.0, false, false); // plant, farther
        app.update();

        let (fwd, left, _) = food_bearing(&mut app, animal);
        let expected = expected_bearing(80.0);
        assert!(
            (fwd - expected).abs() < 1e-3 && left.abs() < 1e-3,
            "a plant-only animal must not steer toward meat, got fwd={fwd}"
        );
    }

    #[test]
    fn meat_eater_targets_meat_not_plants() {
        let mut app = perception_app();
        let animal = spawn_animal(&mut app, crate::genome::FOOD_MEAT, 50.0);
        spawn_bud(&mut app, 30.0, 10.0, false, false); // plant, nearest
        spawn_bud(&mut app, 80.0, 10.0, true, false); // meat, farther
        app.update();

        let (fwd, _, _) = food_bearing(&mut app, animal);
        // Meat scent is boosted 3x and clamps at 1.0.
        assert!(
            (fwd - 1.0).abs() < 1e-3,
            "a meat-only animal must track the meat, got fwd={fwd}"
        );
    }

    #[test]
    fn omnivore_chemoreception_prefers_the_meat_scent() {
        let mut app = perception_app();
        let mask = crate::genome::FOOD_PLANT | crate::genome::FOOD_MEAT;
        let animal = spawn_animal(&mut app, mask, 50.0);
        spawn_bud(&mut app, 30.0, 10.0, true, false);
        spawn_bud(&mut app, 80.0, 10.0, false, false);
        app.update();

        let (fwd, _, _) = food_bearing(&mut app, animal);
        assert!(
            (fwd - 1.0).abs() < 1e-3,
            "meat scent dominates the mixed channel by design, got fwd={fwd}"
        );
    }

    #[test]
    fn decorative_leaf_never_becomes_a_food_memory() {
        let mut app = perception_app();
        let animal = spawn_animal(&mut app, crate::genome::FOOD_PLANT, 50.0);
        let leaf = spawn_bud(&mut app, 30.0, 10.0, false, true);
        let funded = spawn_bud(&mut app, 80.0, 10.0, false, false);
        app.update();

        let memory = app.world().get::<CreatureMemory>(animal).unwrap();
        let remembered: Vec<_> = memory.food.iter().map(|e| e.entity).collect();
        assert_eq!(
            remembered,
            vec![funded],
            "only the edible bud may be remembered; leaf entity {leaf:?}"
        );
    }

    #[test]
    fn perception_tracks_depletion_and_refill() {
        let mut app = perception_app();
        let animal = spawn_animal(&mut app, crate::genome::FOOD_PLANT, 50.0);
        let bud = spawn_bud(&mut app, 80.0, 10.0, false, false);
        app.update();
        let (fwd, _, _) = food_bearing(&mut app, animal);
        assert!((fwd - expected_bearing(80.0)).abs() < 1e-3);

        app.world_mut().get_mut::<FoodBud>(bud).unwrap().remaining = 0.0;
        app.update();
        let (fwd, _, eye) = food_bearing(&mut app, animal);
        assert!(
            fwd == 0.0 && eye == 0.0,
            "an exhausted bud is not a food target, got fwd={fwd} eye={eye}"
        );

        app.world_mut().get_mut::<FoodBud>(bud).unwrap().remaining = 10.0;
        app.update();
        let (fwd, _, eye) = food_bearing(&mut app, animal);
        assert!(
            (fwd - expected_bearing(80.0)).abs() < 1e-3
                && (eye - expected_bearing(80.0)).abs() < 1e-3
        );
    }

    #[test]
    fn emergency_hunger_does_not_change_perception() {
        let mut app = perception_app();
        let animal = spawn_animal(&mut app, crate::genome::FOOD_PLANT, 5.0);
        spawn_bud(&mut app, 80.0, 10.0, false, false);
        app.update();

        let (fwd, left, eye) = food_bearing(&mut app, animal);
        let expected = expected_bearing(80.0);
        assert!(
            (fwd - expected).abs() < 1e-3 && left.abs() < 1e-3 && (eye - expected).abs() < 1e-3,
            "sensors report the same food target regardless of emergency feeding state"
        );
    }
}
