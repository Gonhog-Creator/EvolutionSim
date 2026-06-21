use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use std::collections::{HashMap, HashSet};

use crate::analytics::AnalyticsData;
use crate::biomes::Biome;
use crate::components::*;
use crate::config::Settings;
use crate::creature_ai::{sensor_system, behavior_mixer_system, neural_ai_system, signal_emission_system, neural_attack_system};
use crate::genome::{FoodType, Genome, MutationParams, SpeciesId};
use crate::neural::Brain;
use crate::spatial::{rebuild_spatial_hash, SpatialHash};
use crate::state::{sim_active, AppState, SimLog, SimSpeed, SimStats, SystemTimings};
use crate::world::{WorldGrid, do_saturation};

const SPATIAL_CELL_SIZE: f32 = 50.0;
/// Energy gained per unit of nutrients consumed.
const FORAGE_RATE: f32 = 30.0;
/// Fraction of nutrients removed per forage action per second.
const NUTRIENT_DRAIN: f32 = 0.05;
/// Maximum lifespan in seconds (creature dies of old age).
const MAX_AGE: f32 = 210.0;
/// Movement drag coefficient — larger/faster creatures burn more energy.
const DRAG_COEFF: f32 = 0.025;
/// Buoyancy force strength — controls how strongly buoyancy affects vertical drift.
const BUOYANCY_FORCE: f32 = 15.0;
/// Neural mutation rate — probability each weight is perturbed during reproduction.
const NEURAL_MUTATION_RATE: f32 = 0.12;
/// Neural mutation sigma — standard deviation of Gaussian perturbation.
const NEURAL_MUTATION_SIGMA: f32 = 0.3;
/// Metabolic cost per neuron in the brain.
const NEURAL_COST_PER_NEURON: f32 = 0.008;
/// Metabolic cost per synaptic connection in the brain.
const NEURAL_COST_PER_CONNECTION: f32 = 0.0005;
/// Pressure stress coefficient — extra metabolic cost when outside pressure tolerance.
const PRESSURE_STRESS_COEFF: f32 = 0.5;

// --- Microbe constants ---
/// Maximum microbe population.
const MICROBE_MAX_POPULATION: usize = 500;
/// Fraction of tile nutrients a microbe absorbs per second.
const MICROBE_ABSORB_RATE: f32 = 0.03;
/// Energy at which a microbe will split into two.
const MICROBE_CLONE_THRESHOLD: f32 = 40.0;
/// Energy cost of cloning (given to offspring).
const MICROBE_CLONE_COST: f32 = 20.0;
/// Maximum microbe energy.
const MICROBE_MAX_ENERGY: f32 = 60.0;
/// Visual size of microbes.
const MICROBE_SIZE: f32 = 3.0;
/// Brownian motion strength for microbe drift (pixels/sec).
const MICROBE_DRIFT: f32 = 8.0;
/// Chance per second for a well-fed microbe to evolve into a creature when population is low.
const MICROBE_EVOLUTION_RATE: f32 = 0.002;
/// Population threshold below which microbe evolution can occur (per biome).
const EVOLUTION_POP_THRESHOLD: usize = 20;
/// Fraction of nutrient tiles that get new microbes each second when total population is low.
const MICROBE_RESPAWN_RATE: f32 = 0.5;

/// Seeded RNG resource; sole randomness source for the simulation.
#[derive(Resource)]
pub struct SimRng(pub StdRng);

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
            .add_systems(OnEnter(AppState::InGame), spawn_initial_creatures.after(crate::world::init_world))
            .add_systems(OnEnter(AppState::InGame), spawn_initial_microbes.after(crate::world::init_world).after(spawn_initial_creatures))
            .add_systems(
                FixedUpdate,
                (
                    rebuild_spatial_hash,
                    sensor_system
                        .after(rebuild_spatial_hash),
                    neural_ai_system
                        .after(sensor_system),
                    behavior_mixer_system
                        .after(neural_ai_system),
                    signal_emission_system
                        .after(behavior_mixer_system),
                    movement_system
                        .after(behavior_mixer_system),
                    forage_system
                        .after(rebuild_spatial_hash),
                    metabolism_system,
                    health_regen_system,
                    attack_system
                        .after(movement_system),
                    neural_attack_system
                        .after(movement_system),
                    reproduction_system
                        .after(metabolism_system)
                        .after(forage_system)
                        .after(attack_system)
                        .after(neural_attack_system),
                    microbe_system
                        .after(forage_system),
                    death_system,
                    meat_decay_system,
                    stats_system,
                )
                    .run_if(sim_active),
            )
            .add_systems(Update, (sync_transforms, spawn_body_plan_segments));
    }
}

fn spawn_initial_creatures(mut commands: Commands, settings: Res<Settings>, grid: Res<WorldGrid>, mut analytics: ResMut<AnalyticsData>) {
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed);
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;

    // Keep spawns inside the solid-free interior (border thickness <= 5 tiles).
    let margin = 5usize.min(w.min(h) / 2);
    let lo_x = margin;
    let hi_x = (w - margin).max(margin + 1);
    let lo_y = margin;
    let hi_y = (h - margin).max(margin + 1);

    // Determine which biomes have non-solid spawn tiles.
    let mut present_biomes: HashSet<Biome> = HashSet::new();
    for y in lo_y..hi_y {
        for x in lo_x..hi_x {
            if !grid.tile(x, y).kind.is_solid() {
                present_biomes.insert(grid.tile(x, y).biome);
            }
        }
    }

    // Create up to 3 species per present biome; each species is bound to one biome.
    const MAX_SPECIES_PER_BIOME: usize = 3;
    let mut species_by_biome: HashMap<Biome, Vec<(SpeciesId, Genome)>> = HashMap::new();
    for &biome in &present_biomes {
        let count = rng.random_range(1..=MAX_SPECIES_PER_BIOME);
        for _ in 0..count {
            let genome = Genome::from_rng(&mut rng);
            let phenotype = genome.decode();
            let sid = analytics.register_birth(0.0, &genome, &phenotype, None);
            species_by_biome.entry(biome).or_default().push((sid, genome));
        }
    }

    let mut spawned = 0;
    let max_attempts = settings.simulation.initial_creatures * 20;

    for _ in 0..max_attempts {
        if spawned >= settings.simulation.initial_creatures {
            break;
        }

        let tx = rng.random_range(lo_x..hi_x);
        let ty = rng.random_range(lo_y..hi_y);
        let pos = Vec2::new(
            (tx as f32 + 0.5) * tile_w - half_w,
            (ty as f32 + 0.5) * tile_h - half_h,
        );

        // Check if this tile is solid (stone or dirt).
        if grid.is_solid_at(pos, world_width, world_height) {
            continue;
        }

        // Only spawn a species that belongs to this tile's biome.
        let biome = grid.tile(tx, ty).biome;
        let pool = match species_by_biome.get(&biome) {
            Some(p) => p,
            None => continue,
        };
        let (sid, genome) = pool[rng.random_range(0..pool.len())].clone();

        commands.spawn((
            CreatureBundle::new(pos, genome, &mut rng, Some(sid)),
            DespawnOnExit(AppState::InGame),
        ));
        spawned += 1;
    }

    commands.insert_resource(SimRng(rng));
    commands.insert_resource(SimStats::default());
}

fn movement_system(
    time: Res<Time>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    mut query: Query<(&mut Position, &mut Velocity, &BoundingBox, &mut Energy, &CreaturePhenotype), With<Creature>>,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    for (mut pos, mut vel, bbox, mut energy, phenotype) in query.iter_mut() {
        let cur = pos.0;

        // Buoyancy: positive = floats up, negative = sinks down. Applied as a
        // gentle vertical acceleration before collision resolution.
        vel.0.y += phenotype.0.buoyancy * BUOYANCY_FORCE * dt;

        // Drag: moving through water costs energy proportional to speed * body size.
        let speed = vel.0.length();
        let drag_cost = speed * phenotype.0.size * DRAG_COEFF * dt;
        energy.current -= drag_cost;

        // Resolve each axis independently so creatures slide along stone walls.
        let try_x = Vec2::new(cur.x + vel.0.x * dt, cur.y);
        let after_x = if grid.is_solid_aabb(try_x, bbox.half_w, bbox.half_h, world_width, world_height) {
            vel.0.x = 0.0;
            cur.x
        } else {
            try_x.x
        };

        let try_y = Vec2::new(after_x, cur.y + vel.0.y * dt);
        let after_y = if grid.is_solid_aabb(try_y, bbox.half_w, bbox.half_h, world_width, world_height) {
            vel.0.y = 0.0;
            cur.y
        } else {
            try_y.y
        };

        pos.0 = Vec2::new(after_x, after_y);

        // World-bound safety net (stone border normally blocks first).
        if pos.0.x.abs() > half_w {
            pos.0.x = pos.0.x.clamp(-half_w, half_w);
            vel.0.x = 0.0;
        }
        if pos.0.y.abs() > half_h {
            pos.0.y = pos.0.y.clamp(-half_h, half_h);
            vel.0.y = 0.0;
        }
    }
    timings.record("movement", _start.elapsed());
}

fn forage_system(
    time: Res<Time>,
    mut grid: ResMut<WorldGrid>,
    settings: Res<Settings>,
    spatial: Res<SpatialHash>,
    sim_speed: Res<SimSpeed>,
    mut stats: ResMut<SimStats>,
    mut timings: ResMut<SystemTimings>,
    mut creature_query: Query<(&Position, &mut Energy, &CreaturePhenotype, &mut DietaryLock), With<Creature>>,
    mut bud_query: Query<(Entity, &Position, &mut FoodBud)>,
    mut microbe_query: Query<(Entity, &Position, &mut Energy), (With<Microbe>, Without<Creature>)>,
    mut nearby_buf: Local<Vec<Entity>>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (pos, mut energy, phenotype, mut lock) in creature_query.iter_mut() {
        let eat_radius = 15.0;
        spatial.query_nearby_to_vec(pos.0, eat_radius, &mut nearby_buf);

        let starving = energy.current < energy.max * 0.3;
        let critical_hunger = energy.current < energy.max * 0.1;
        let flex = phenotype.0.dietary_flexibility;
        let max_lock = (1.0 - flex * 0.5).clamp(0.35, 0.95);
        let strongly_locked = lock.specialization > 0.85 && !starving;

        for &bud_entity in nearby_buf.iter() {
            if let Ok((_, bud_pos, mut bud)) = bud_query.get_mut(bud_entity) {
                if bud.consumed {
                    continue;
                }
                let dist = pos.0.distance(bud_pos.0);
                if dist < eat_radius {
                    let food_type = if bud.is_meat {
                        FoodType::Meat
                    } else {
                        FoodType::Plant
                    };

                    // Genome-encoded food preference: cannot eat what the food mask lacks.
                    // Critical hunger override: starving creatures can eat outside their
                    // mask at low efficiency, enabling rare diet expansion.
                    let outside_mask = phenotype.0.food_mask & food_type.mask() == 0;
                    if outside_mask && !critical_hunger {
                        continue;
                    }

                    // Strongly locked creatures refuse non-dominant food unless starving.
                    if strongly_locked {
                        if let Some(dominant) = lock.dominant_type {
                            if food_type != dominant {
                                continue;
                            }
                        }
                    }

                    bud.consumed = true;

                    // Efficiency modifier based on dietary lock.
                    // Eating outside food mask at critical hunger is very inefficient.
                    let efficiency = if outside_mask {
                        0.1
                    } else if let Some(dominant) = lock.dominant_type {
                        if food_type == dominant {
                            1.0 + lock.specialization * 0.4
                        } else {
                            (1.0 - lock.specialization * 0.6).max(0.15)
                        }
                    } else {
                        1.0
                    };

                    let gained = bud.energy_value * efficiency;
                    energy.current = (energy.current + gained).min(energy.max * 2.0);
                    if bud.is_meat {
                        stats.meat_eaten += gained;
                    } else {
                        stats.food_eaten += gained;
                    }

                    // Reinforce or shift dietary lock.
                    if let Some(dominant) = lock.dominant_type {
                        if food_type == dominant {
                            lock.specialization = (lock.specialization + 0.06 * (1.0 - flex))
                                .min(max_lock);
                        } else {
                            // Eating different food erodes specialization rapidly.
                            lock.specialization = (lock.specialization - 0.12).max(0.0);
                            if lock.specialization < 0.2 {
                                // Lock broken — creature is adapting.
                                lock.dominant_type = Some(food_type);
                                lock.specialization = 0.25;
                            }
                        }
                    } else {
                        // No lock yet — start building one toward this food.
                        lock.dominant_type = Some(food_type);
                        lock.specialization = (0.15 + 0.05 * (1.0 - flex)).min(max_lock);
                    }
                }
            }

            // Eat microbes (treated as Nutrient food type).
            if let Ok((_, microbe_pos, mut microbe_energy)) = microbe_query.get_mut(bud_entity) {
                let dist = pos.0.distance(microbe_pos.0);
                let microbe_outside_mask = phenotype.0.food_mask & FoodType::Nutrient.mask() == 0;
                if dist < eat_radius && (!microbe_outside_mask || critical_hunger) {
                    let food_type = FoodType::Nutrient;
                    let skip_microbe = strongly_locked
                        && lock.dominant_type.map_or(false, |d| d != food_type);
                    if !skip_microbe && microbe_energy.current > 0.0 {
                        let consumed = (NUTRIENT_DRAIN * dt * phenotype.0.metabolism * 5.0)
                            .min(microbe_energy.current);
                        microbe_energy.current -= consumed;

                        let efficiency = if microbe_outside_mask {
                            0.1
                        } else if let Some(dominant) = lock.dominant_type {
                            if food_type == dominant {
                                1.0 + lock.specialization * 0.4
                            } else {
                                (1.0 - lock.specialization * 0.6).max(0.15)
                            }
                        } else {
                            1.0
                        };

                        let gained = consumed * FORAGE_RATE * efficiency;
                        energy.current = (energy.current + gained).min(energy.max * 2.0);
                        stats.nutrients_eaten += gained;

                        // Reinforce dietary lock toward Nutrient.
                        if let Some(dominant) = lock.dominant_type {
                            if food_type == dominant {
                                lock.specialization = (lock.specialization + 0.03 * (1.0 - flex))
                                    .min(max_lock);
                            } else {
                                lock.specialization = (lock.specialization - 0.06).max(0.0);
                                if lock.specialization < 0.2 {
                                    lock.dominant_type = Some(food_type);
                                    lock.specialization = 0.25;
                                }
                            }
                        } else {
                            lock.dominant_type = Some(food_type);
                            lock.specialization = (0.1 + 0.03 * (1.0 - flex)).min(max_lock);
                        }
                    }
                }
            }
        }

        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile_mut(tx, ty);

        if tile.nutrients > 0.01 {
            let nutrient_type = FoodType::Nutrient;

            // Cannot eat nutrients if the genome lacks the nutrient bit.
            // Critical hunger override allows desperate eating.
            let nutrient_outside_mask = phenotype.0.food_mask & nutrient_type.mask() == 0;
            if nutrient_outside_mask && !critical_hunger {
                continue;
            }

            // Same lock logic for nutrients.
            let skip_nutrients = strongly_locked
                && lock.dominant_type.map_or(false, |d| d != nutrient_type);

            if !skip_nutrients {
                let consumed = (NUTRIENT_DRAIN * dt * phenotype.0.metabolism).min(tile.nutrients);
                tile.nutrients -= consumed;

                let efficiency = if nutrient_outside_mask {
                    0.1
                } else if let Some(dominant) = lock.dominant_type {
                    if nutrient_type == dominant {
                        1.0 + lock.specialization * 0.4
                    } else {
                        (1.0 - lock.specialization * 0.6).max(0.15)
                    }
                } else {
                    1.0
                };

                let gained = consumed * FORAGE_RATE * efficiency;
                energy.current = (energy.current + gained).min(energy.max * 2.0);
                stats.nutrients_eaten += gained;

                // Nutrients also reinforce the lock.
                let flex = phenotype.0.dietary_flexibility;
                let max_lock = (1.0 - flex * 0.5).clamp(0.35, 0.95);
                if let Some(dominant) = lock.dominant_type {
                    if nutrient_type == dominant {
                        lock.specialization = (lock.specialization + 0.03 * (1.0 - flex))
                            .min(max_lock);
                    } else {
                        lock.specialization = (lock.specialization - 0.06).max(0.0);
                        if lock.specialization < 0.2 {
                            lock.dominant_type = Some(nutrient_type);
                            lock.specialization = 0.25;
                        }
                    }
                } else {
                    lock.dominant_type = Some(nutrient_type);
                    lock.specialization = (0.1 + 0.03 * (1.0 - flex)).min(max_lock);
                }
            }
        }
    }
    timings.record("forage", _start.elapsed());
}

fn metabolism_system(
    time: Res<Time>,
    grid: Res<WorldGrid>,
    settings: Res<Settings>,
    sim_speed: Res<SimSpeed>,
    mut query: Query<(&Position, &mut Energy, &mut Age, &CreaturePhenotype, &CreatureBodyPlan), With<Creature>>,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let max_depth = settings.simulation.world_tiles_height as f32 * 0.5;

    for (pos, mut energy, mut age, phenotype, body_plan) in query.iter_mut() {
        age.0 += dt;

        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile(tx, ty);

        // Arrhenius-style metabolic multiplier based on thermal preference
        let sigma_t: f32 = 8.0;
        let dt_temp = tile.temperature - phenotype.0.thermal_pref;
        let thermo_mult = (-dt_temp * dt_temp / (2.0 * sigma_t * sigma_t)).exp();

        // O₂ stress multiplier
        let sat = do_saturation(tile.temperature).max(0.001);
        let o2_frac = (tile.oxygen / sat).clamp(0.0, 1.0);
        let o2_mult = 0.5 + 0.5 * o2_frac;

        // Pressure stress: creatures deeper than their tolerance pay extra metabolic cost.
        let depth_norm = (tile.depth / max_depth).clamp(0.0, 1.0);
        let pressure_excess = (depth_norm - phenotype.0.pressure_tolerance).max(0.0);
        let pressure_mult = 1.0 + pressure_excess * PRESSURE_STRESS_COEFF;

        // Visual system cost: each eye plus its field-of-view consumes energy.
        let eye_count = phenotype.0.eye_count as f32;
        let vision_cost = 0.10 * eye_count + 0.05 * phenotype.0.eye_fov * eye_count;

        // Neural metabolic cost: brain complexity consumes energy.
        // N_H1 + N_H2 neurons, plus all connections between layers.
        let n_neurons = crate::neural::N_H1 as f32 + crate::neural::N_H2 as f32;
        let n_connections = (crate::neural::N_H1 * crate::neural::N_INPUTS
            + crate::neural::N_H2 * crate::neural::N_H1
            + crate::neural::N_OUTPUTS * crate::neural::N_H2) as f32;
        let neural_cost = n_neurons * NEURAL_COST_PER_NEURON + n_connections * NEURAL_COST_PER_CONNECTION;

        let total_metabolism = phenotype.0.metabolism + vision_cost + body_plan.0.segment_metabolic_cost + neural_cost;

        let cost = total_metabolism * thermo_mult * o2_mult * pressure_mult * dt * 0.14;
        energy.current -= cost;
    }
    timings.record("metabolism", _start.elapsed());
}

fn reproduction_system(
    mut commands: Commands,
    mut rng: ResMut<SimRng>,
    settings: Res<Settings>,
    spatial: Res<SpatialHash>,
    mut stats: ResMut<SimStats>,
    mut analytics: ResMut<AnalyticsData>,
    mut timings: ResMut<SystemTimings>,
    mut queries: ParamSet<(
        Query<(Entity, &Position, &mut Energy, &CreatureGenome, &CreaturePhenotype, &SpeciesId, &CreatureBrain), With<Creature>>,
        Query<(Entity, &Position, &Energy, &CreatureGenome, &CreatureBrain), With<Creature>>,
    )>,
    population: Query<&Creature>,
    mut nearby_buf: Local<Vec<Entity>>,
    mut mate_fitness: Local<HashMap<Entity, f32>>,
    mut mate_brains: Local<HashMap<Entity, Brain>>,
) {
    let _start = std::time::Instant::now();
    let pop = population.iter().count();
    if pop >= settings.simulation.population_cap {
        timings.record("reproduction", _start.elapsed());
        return;
    }

    // Build fitness + position lookup maps (read-only pass).
    // Genomes are queried on-demand to avoid cloning all genomes upfront.
    mate_fitness.clear();
    mate_brains.clear();
    let mut mate_positions: HashMap<Entity, Vec2> = HashMap::new();
    {
        let mate_query = queries.p1();
        for (other_entity, other_pos, other_energy, _, other_brain) in mate_query.iter() {
            mate_fitness.insert(other_entity, other_energy.current / other_energy.max);
            mate_positions.insert(other_entity, other_pos.0);
            mate_brains.insert(other_entity, other_brain.0.clone());
        }
    }

    // Collect reproduction actions in a first pass (can't hold ParamSet queries simultaneously).
    struct ReproAction {
        pos: Vec2,
        space: f32,
        parent_genome: Genome,
        parent_species: SpeciesId,
        parent_brain: Brain,
        mate_entity: Option<Entity>,
    }
    let mut actions: Vec<ReproAction> = Vec::new();

    {
        let mut query = queries.p0();
        for (entity, pos, mut energy, genome, phenotype, parent_species, brain) in query.iter_mut() {
            if energy.current < energy.max * 0.85 {
                continue;
            }

            let space = phenotype.0.personal_space;
            // Personal-space check using pre-collected positions.
            let mut crowded = false;
            for (&other_entity, &other_pos) in mate_positions.iter() {
                if other_entity != entity && other_pos.distance(pos.0) < space {
                    crowded = true;
                    break;
                }
            }
            if crowded {
                continue;
            }

            energy.current -= energy.max * 0.5;

            // Try sexual reproduction: find a nearby fit mate.
            let mate_radius = space * 3.0;
            spatial.query_nearby_to_vec(pos.0, mate_radius, &mut nearby_buf);

            let mut best_mate_entity: Option<Entity> = None;
            let mut best_fitness = 0.0f32;
            for &other in nearby_buf.iter() {
                if other == entity { continue; }
                let Some(&fitness) = mate_fitness.get(&other) else { continue; };
                let Some(&other_pos) = mate_positions.get(&other) else { continue; };
                let dist = pos.0.distance(other_pos);
                if dist > mate_radius { continue; }
                if fitness < 0.5 { continue; }
                if fitness > best_fitness {
                    best_fitness = fitness;
                    best_mate_entity = Some(other);
                }
            }

            actions.push(ReproAction {
                pos: pos.0,
                space,
                parent_genome: genome.0.clone(),
                parent_species: *parent_species,
                parent_brain: brain.0.clone(),
                mate_entity: best_mate_entity,
            });
        }
    }

    // Execute crossover + spawns outside of ParamSet borrow.
    for action in actions.drain(..) {
        let (child_genome, child_brain) = if let Some(mate_entity) = action.mate_entity {
            let mate_query = queries.p1();
            if let Ok((_, _, _, mate_genome, mate_brain)) = mate_query.get(mate_entity) {
                let cg = action.parent_genome.crossover_and_mutate(&mate_genome.0, &mut rng.0, MutationParams::default());
                let cb = Brain::crossover_and_mutate(&action.parent_brain, &mate_brain.0, &mut rng.0, NEURAL_MUTATION_RATE, NEURAL_MUTATION_SIGMA);
                (cg, cb)
            } else {
                let cg = action.parent_genome.mutate(&mut rng.0, MutationParams::default());
                let mut cb = action.parent_brain.clone();
                cb.mutate(&mut rng.0, NEURAL_MUTATION_RATE, NEURAL_MUTATION_SIGMA);
                (cg, cb)
            }
        } else {
            let cg = action.parent_genome.mutate(&mut rng.0, MutationParams::default());
            let mut cb = action.parent_brain.clone();
            cb.mutate(&mut rng.0, NEURAL_MUTATION_RATE, NEURAL_MUTATION_SIGMA);
            (cg, cb)
        };

        let child_phenotype = child_genome.decode();
        let child_species = analytics.register_birth(
            stats.elapsed,
            &child_genome,
            &child_phenotype,
            Some(action.parent_species),
        );
        let min_dist = action.space * 0.5;
        let angle = rng.0.random_range(0.0..std::f32::consts::TAU);
        let dist = rng.0.random_range(min_dist..(min_dist + 20.0));
        let offset = Vec2::new(dist * angle.cos(), dist * angle.sin());
        commands.spawn((
            CreatureBundle::new(action.pos + offset, child_genome, &mut rng.0, Some(child_species)),
            DespawnOnExit(AppState::InGame),
        ))
        .insert(CreatureBrain(child_brain));
        stats.births += 1;
    }
    timings.record("reproduction", _start.elapsed());
}

fn health_regen_system(
    time: Res<Time>,
    sim_speed: Res<SimSpeed>,
    mut query: Query<(&mut Health, &mut Energy, &CreaturePhenotype), With<Creature>>,
) {
    let dt = time.delta_secs() * sim_speed.0;
    for (mut health, mut energy, phenotype) in query.iter_mut() {
        if health.current < health.max {
            let regen = phenotype.0.regeneration * dt;
            health.current = (health.current + regen).min(health.max);
            // Regeneration costs a small amount of energy (healing takes resources).
            energy.current -= regen * 0.5;
        }
    }
}

const ATTACK_RANGE: f32 = 20.0;
const ATTACK_COST: f32 = 8.0;

fn same_species(a: &crate::genome::SpeciesId, b: &crate::genome::SpeciesId) -> bool {
    a.0 == b.0
}

fn attack_system(
    time: Res<Time>,
    sim_speed: Res<SimSpeed>,
    spatial: Res<SpatialHash>,
    mut attacker_query: Query<(Entity, &Position, &CreaturePhenotype, &mut Energy, &mut AttackState, &SpeciesId), With<Creature>>,
    mut victim_query: Query<(&mut Health, &CreaturePhenotype, &SpeciesId, &Position), With<Creature>>,
    mut nearby_buf: Local<Vec<Entity>>,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;

    // Advance cooldowns for all creatures.
    for (_, _, _, _, mut state, _) in attacker_query.iter_mut() {
        state.cooldown_elapsed += dt;
    }

    for (entity, pos, phenotype, mut energy, mut state, species_id) in attacker_query.iter_mut() {
        // Only creatures that can eat meat attack other creatures.
        if phenotype.0.food_mask & FoodType::Meat.mask() == 0 {
            continue;
        }

        // --- STRIKE PHASE: charge complete ---
        if let Some(target) = state.charge_target {
            state.charge_elapsed += dt;

            if state.charge_elapsed >= phenotype.0.attack_speed {
                // Attack animation finishes — pay cost even on miss.
                energy.current -= ATTACK_COST;
                state.charge_elapsed = 0.0;
                state.charge_target = None;
                state.cooldown_elapsed = 0.0;

                // Deal damage only if target is still alive and in range.
                if let Ok((mut victim_health, victim_phenotype, _, victim_pos)) = victim_query.get_mut(target) {
                    if victim_health.current > 0.0 && pos.0.distance(victim_pos.0) <= ATTACK_RANGE {
                        let size_ratio = phenotype.0.size / victim_phenotype.0.size;
                        let size_factor = size_ratio.clamp(0.25, 2.0);
                        // Damage scales with size: larger creatures hit harder but attack slower.
                        let damage = (5.0 * phenotype.0.size * size_factor)
                            .min(phenotype.0.size * 10.0);
                        victim_health.current -= damage;
                    }
                }
            }
            // Still charging — target may flee; we do not interrupt.
            continue;
        }

        // --- ACQUISITION PHASE: pick a target and begin charging ---
        if state.cooldown_elapsed < 0.2 || energy.current < ATTACK_COST {
            continue;
        }

        let critical = energy.current < energy.max * 0.3;

        spatial.query_nearby_to_vec(pos.0, ATTACK_RANGE, &mut nearby_buf);
        let mut target_entity: Option<Entity> = None;

        for &other in nearby_buf.iter() {
            if other == entity {
                continue;
            }
            if let Ok((other_health, _, other_species_id, _)) = victim_query.get(other) {
                if other_health.current <= 0.0 {
                    continue;
                }
                let is_same = same_species(species_id, other_species_id);
                if is_same && !critical {
                    continue;
                }
                target_entity = Some(other);
                break;
            }
        }

        // Second pass: desperate cannibalism.
        if target_entity.is_none() && critical {
            for &other in nearby_buf.iter() {
                if other == entity {
                    continue;
                }
                if let Ok((other_health, _, _, _)) = victim_query.get(other) {
                    if other_health.current <= 0.0 {
                        continue;
                    }
                    target_entity = Some(other);
                    break;
                }
            }
        }

        if let Some(target) = target_entity {
            state.charge_target = Some(target);
            state.charge_elapsed = 0.0;
        }
    }
    timings.record("attack", _start.elapsed());
}

fn spawn_initial_microbes(
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut stats: ResMut<SimStats>,
) {
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    let mut spawned = 0;
    for ty in 0..h {
        for tx in 0..w {
            let tile = grid.tile(tx, ty);
            if tile.nutrient_regen > 0.0 && !tile.kind.is_solid() {
                let pos = Vec2::new(
                    (tx as f32 + 0.5) * tile_w - half_w,
                    half_h - (ty as f32 + 0.5) * tile_h,
                );
                commands.spawn((
                    Microbe,
                    Position(pos),
                    Velocity(Vec2::ZERO),
                    Energy { current: 30.0, max: MICROBE_MAX_ENERGY },
                    Sprite {
                        color: Color::srgb(0.3, 0.8, 0.2),
                        custom_size: Some(Vec2::splat(MICROBE_SIZE)),
                        ..Default::default()
                    },
                    Transform::from_translation(pos.extend(0.5)),
                    BoundingBox {
                        half_w: MICROBE_SIZE / 2.0,
                        half_h: MICROBE_SIZE / 2.0,
                    },
                    DespawnOnExit(AppState::InGame),
                ));
                spawned += 1;
                stats.biogenesis += 1;
                if spawned >= MICROBE_MAX_POPULATION {
                    return;
                }
            }
        }
    }
}

fn microbe_system(
    mut commands: Commands,
    time: Res<Time>,
    mut grid: ResMut<WorldGrid>,
    settings: Res<Settings>,
    sim_speed: Res<SimSpeed>,
    mut rng: ResMut<SimRng>,
    spatial: Res<SpatialHash>,
    mut stats: ResMut<SimStats>,
    mut log: ResMut<SimLog>,
    mut analytics: ResMut<AnalyticsData>,
    mut timings: ResMut<SystemTimings>,
    creature_query: Query<(&Position, &Creature), (With<Creature>, Without<Microbe>)>,
    mut query: Query<(Entity, &mut Position, &mut Velocity, &mut Energy), (With<Microbe>, Without<Creature>)>,
    mut nearby_buf: Local<Vec<Entity>>,
    mut biome_counts: Local<HashMap<Biome, usize>>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    // Count creatures per biome.
    biome_counts.clear();
    for (pos, _) in creature_query.iter() {
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let biome = grid.tile(tx, ty).biome;
        *biome_counts.entry(biome).or_insert(0) += 1;
    }

    let population = query.iter().count();
    let mut clone_positions: Vec<Vec2> = Vec::new();
    let mut evolve_positions: Vec<Vec2> = Vec::new();

    for (entity, mut pos, mut vel, mut energy) in query.iter_mut() {
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile_mut(tx, ty);

        // Absorb nutrients from the tile.
        let absorbed = (tile.nutrients * MICROBE_ABSORB_RATE * dt).min(tile.nutrients);
        tile.nutrients -= absorbed;
        energy.current = (energy.current + absorbed * 30.0).min(energy.max);

        // Brownian motion: small random drift.
        vel.0.x += rng.0.random_range(-1.0..1.0) * MICROBE_DRIFT * dt;
        vel.0.y += rng.0.random_range(-1.0..1.0) * MICROBE_DRIFT * dt;
        // Damp velocity to prevent runaway drift.
        vel.0 *= 0.95;
        // Apply velocity to position.
        pos.0 += vel.0 * dt;

        // Clone if energy is high enough and not too crowded.
        if energy.current >= MICROBE_CLONE_THRESHOLD
            && population + clone_positions.len() < MICROBE_MAX_POPULATION
        {
            spatial.query_nearby_to_vec(pos.0, 20.0, &mut nearby_buf);
            if nearby_buf.len() < 5 {
                energy.current -= MICROBE_CLONE_COST;
                clone_positions.push(pos.0);
            }
        }

        // Abiogenesis: well-fed microbes can evolve into creatures when local biome population is low.
        let biome_pop = biome_counts.get(&tile.biome).copied().unwrap_or(0);
        if energy.current >= MICROBE_MAX_ENERGY * 0.9 && biome_pop < EVOLUTION_POP_THRESHOLD {
            if rng.0.random_range(0.0..1.0) < MICROBE_EVOLUTION_RATE * dt {
                energy.current = 0.0; // Consume the microbe.
                evolve_positions.push(pos.0);
            }
        }

        // Despawn if energy depleted.
        if energy.current <= 0.0 {
            commands.entity(entity).despawn();
        }
    }

    // Spawn clones at collected positions.
    let clone_count = clone_positions.len();
    for parent_pos in clone_positions {
        let offset = Vec2::new(
            rng.0.random_range(-5.0..5.0),
            rng.0.random_range(-5.0..5.0),
        );
        let child_pos = parent_pos + offset;
        commands.spawn((
            Microbe,
            Position(child_pos),
            Velocity(Vec2::ZERO),
            Energy {
                current: MICROBE_CLONE_COST,
                max: MICROBE_MAX_ENERGY,
            },
            Sprite {
                color: Color::srgb(0.3, 0.8, 0.2),
                custom_size: Some(Vec2::splat(MICROBE_SIZE)),
                ..Default::default()
            },
            Transform::from_translation(child_pos.extend(0.5)),
            BoundingBox {
                half_w: MICROBE_SIZE / 2.0,
                half_h: MICROBE_SIZE / 2.0,
            },
            DespawnOnExit(AppState::InGame),
        ));
        stats.biogenesis += 1;
    }

    // Abiogenesis: evolve microbes into creatures.
    for pos in evolve_positions {
        let genome = Genome::from_rng(&mut rng.0);
        let phenotype = genome.decode();
        let species = analytics.register_birth(stats.elapsed, &genome, &phenotype, None);
        commands.spawn((
            CreatureBundle::new(pos, genome, &mut rng.0, Some(species)),
            DespawnOnExit(AppState::InGame),
        ));
        stats.births += 1;
        log.push(stats.elapsed, &format!(
            "EVOLUTION: microbe evolved into creature at ({:.0}, {:.0})",
            pos.x, pos.y
        ));
    }

    // Respawn microbes on nutrient-rich tiles when population is low.
    // This prevents biomes from permanently losing all microbes.
    let current_pop = population + clone_count;
    if current_pop < MICROBE_MAX_POPULATION {
        let w = settings.simulation.world_tiles_width;
        let h = settings.simulation.world_tiles_height;
        let tile_w = world_width / w as f32;
        let tile_h = world_height / h as f32;
        let half_w = world_width / 2.0;
        let half_h = world_height / 2.0;
        let respawn_budget = ((MICROBE_RESPAWN_RATE * dt) as usize)
            .min(MICROBE_MAX_POPULATION - current_pop);
        let mut spawned = 0;
        while spawned < respawn_budget {
            let tx = rng.0.random_range(0..w);
            let ty = rng.0.random_range(0..h);
            let tile = grid.tile(tx, ty);
            if tile.nutrient_regen > 0.0 && !tile.kind.is_solid() {
                let pos = Vec2::new(
                    (tx as f32 + 0.5) * tile_w - half_w,
                    half_h - (ty as f32 + 0.5) * tile_h,
                );
                commands.spawn((
                    Microbe,
                    Position(pos),
                    Velocity(Vec2::ZERO),
                    Energy { current: 30.0, max: MICROBE_MAX_ENERGY },
                    Sprite {
                        color: Color::srgb(0.3, 0.8, 0.2),
                        custom_size: Some(Vec2::splat(MICROBE_SIZE)),
                        ..Default::default()
                    },
                    Transform::from_translation(pos.extend(0.5)),
                    BoundingBox {
                        half_w: MICROBE_SIZE / 2.0,
                        half_h: MICROBE_SIZE / 2.0,
                    },
                    DespawnOnExit(AppState::InGame),
                ));
                spawned += 1;
            }
        }
    }
    timings.record("microbe", _start.elapsed());
}

fn death_system(
    mut commands: Commands,
    mut stats: ResMut<SimStats>,
    mut log: ResMut<SimLog>,
    mut analytics: ResMut<AnalyticsData>,
    mut timings: ResMut<SystemTimings>,
    query: Query<(Entity, &Position, &Energy, &Age, &Health, &CreaturePhenotype, &SpeciesId), With<Creature>>,
) {
    let _start = std::time::Instant::now();
    for (entity, pos, energy, age, health, phenotype, species_id) in query.iter() {
        if energy.current <= 0.0 || age.0 >= MAX_AGE || health.current <= 0.0 {
            let reason = if health.current <= 0.0 {
                stats.combat_deaths += 1;
                "combat"
            } else if energy.current <= 0.0 {
                stats.starvation_deaths += 1;
                "starvation"
            } else {
                stats.age_deaths += 1;
                "age"
            };
            log.push(
                stats.elapsed,
                &format!(
                    "DEATH: {} (size={:.1}, energy={:.1}, age={:.0}s)",
                    reason, phenotype.0.size, energy.current, age.0
                ),
            );

            // Drop meat when a creature dies — energy equals what the creature had.
            let meat_energy = energy.current.max(5.0);
            if meat_energy > 5.0 {
                commands.spawn((
                    FoodBud {
                        energy_value: meat_energy,
                        consumed: false,
                        is_meat: true,
                    },
                    MeatDecay { elapsed: 0.0 },
                    Position(pos.0),
                    Sprite {
                        color: Color::srgb(0.6, 0.2, 0.1),
                        custom_size: Some(Vec2::splat(6.0)),
                        ..Default::default()
                    },
                    Transform::from_translation(pos.0.extend(1.0)),
                    DespawnOnExit(AppState::InGame),
                ));
            }
            analytics.register_death(stats.elapsed, *species_id);
            commands.entity(entity).despawn();
            stats.deaths += 1;
        }
    }
    timings.record("death", _start.elapsed());
}

/// Decay meat buds over time and despawn them after 60 seconds.
fn meat_decay_system(
    mut commands: Commands,
    time: Res<Time>,
    sim_speed: Res<SimSpeed>,
    mut query: Query<(Entity, &mut MeatDecay)>,
) {
    let dt = time.delta_secs() * sim_speed.0;
    for (entity, mut decay) in query.iter_mut() {
        decay.elapsed += dt;
        if decay.elapsed >= 60.0 {
            commands.entity(entity).despawn();
        }
    }
}

fn stats_system(
    time: Res<Time>,
    mut stats: ResMut<SimStats>,
    sim_speed: Res<SimSpeed>,
    mut analytics: ResMut<AnalyticsData>,
    mut timings: ResMut<SystemTimings>,
    population: Query<&Creature>,
) {
    let _start = std::time::Instant::now();
    stats.population = population.iter().count();
    stats.elapsed += time.delta_secs() * sim_speed.0;
    analytics.sample(&stats);
    timings.record("stats", _start.elapsed());
}

/// Copy simulation positions into render transforms.
/// Skips plant stems so their sway offset isn't overwritten.
fn sync_transforms(mut query: Query<(&Position, &Velocity, &mut Transform), Without<StemSegment>>) {
    for (pos, vel, mut transform) in query.iter_mut() {
        transform.translation.x = pos.0.x;
        transform.translation.y = pos.0.y;
        // Face movement direction; segments/tail trail behind.
        let speed = vel.0.length();
        if speed > 1.0 {
            let angle = vel.0.y.atan2(vel.0.x);
            transform.rotation = Quat::from_rotation_z(angle);
        }
    }
}

/// Spawn cosmetic child sprites for creatures whose body plan hasn't been visualized yet.
/// Segments, tail, and fins are children of the creature entity and move with it.
fn spawn_body_plan_segments(
    mut commands: Commands,
    query: Query<(Entity, &CreatureBodyPlan, &Sprite), (With<Creature>, Without<BodyPlanSpawned>)>,
) {
    for (entity, body_plan, sprite) in query.iter() {
        let base_size = sprite.custom_size.unwrap_or(Vec2::splat(8.0));
        let base_color = sprite.color;
        let bp = &body_plan.0;
        let n_segs = bp.segments.len();

        commands.entity(entity).with_children(|parent| {
            // Body segments behind the main body
            for (i, &(offset_x, scale)) in bp.segments.iter().enumerate() {
                let seg_size = base_size * scale;
                let c = base_color.to_srgba();
                let seg_color = if bp.gradient_dir > 0.5 {
                    // Tail bright: segments get progressively brighter
                    let t = (i + 1) as f32 / n_segs.max(1) as f32;
                    Color::srgba(
                        (c.red * (0.6 + 0.4 * t)).min(1.0),
                        (c.green * (0.6 + 0.4 * t)).min(1.0),
                        (c.blue * (0.6 + 0.4 * t)).min(1.0),
                        1.0,
                    )
                } else {
                    // Head bright: segments get progressively darker
                    let t = (i + 1) as f32 / n_segs.max(1) as f32;
                    Color::srgba(
                        c.red * (1.0 - 0.4 * t),
                        c.green * (1.0 - 0.4 * t),
                        c.blue * (1.0 - 0.4 * t),
                        1.0,
                    )
                };

                parent.spawn((
                    Sprite {
                        color: seg_color,
                        custom_size: Some(seg_size),
                        ..default()
                    },
                    Transform::from_xyz(offset_x * base_size.x, 0.0, -0.1),
                ));
            }

            // Tail: thin rectangle extending behind the last segment
            if bp.tail_len > 0.05 {
                let tail_len = bp.tail_len * base_size.x;
                let tail_thickness = base_size.y * 0.3;
                let tail_x = if n_segs > 0 {
                    bp.segments.last().unwrap().0 * base_size.x - tail_len * 0.5
                } else {
                    -base_size.x * 0.5 - tail_len * 0.5
                };
                parent.spawn((
                    Sprite {
                        color: base_color,
                        custom_size: Some(Vec2::new(tail_len, tail_thickness)),
                        ..default()
                    },
                    Transform::from_xyz(tail_x, 0.0, -0.2),
                ));
            }

            // Lateral fins: two thin rectangles on the sides of the main body
            if bp.fin_size > 0.05 {
                let fin_len = bp.fin_size * base_size.x * 0.8;
                let fin_thickness = base_size.y * 0.2;
                let fin_y = base_size.y * 0.5;
                parent.spawn((
                    Sprite {
                        color: base_color,
                        custom_size: Some(Vec2::new(fin_len, fin_thickness)),
                        ..default()
                    },
                    Transform::from_xyz(0.0, fin_y, -0.15),
                ));
                parent.spawn((
                    Sprite {
                        color: base_color,
                        custom_size: Some(Vec2::new(fin_len, fin_thickness)),
                        ..default()
                    },
                    Transform::from_xyz(0.0, -fin_y, -0.15),
                ));
            }
        });

        commands.entity(entity).insert(BodyPlanSpawned);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genome::FOOD_NUTRIENT;
    use crate::creature_ai::{NeuralActions, signal_emission_system, neural_attack_system};
    use crate::world::{SignalGrid, LightGrid};

    /// Build a minimal Bevy app with only the systems needed for testing.
    /// No rendering, no UI — just simulation logic.
    fn test_app() -> App {
        let mut app = App::new();
        app.insert_resource(Settings::default())
            .insert_resource(SimSpeed(1.0))
            .insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
            .insert_resource(SimStats::default())
            .insert_resource(SimLog::default())
            .insert_resource(AnalyticsData::default())
            .insert_resource(SimRng(StdRng::seed_from_u64(42)))
            .insert_resource(WorldGrid::new(160, 90))
            .insert_resource(LightGrid::new(160, 90))
            .insert_resource(SignalGrid::new(160, 90))
            .insert_resource(Time::<()>::default())
            .add_systems(First, advance_test_time)
            .add_systems(
                Update,
                (
                    rebuild_spatial_hash,
                    test_nutrient_regen,
                    metabolism_system,
                    forage_system.after(rebuild_spatial_hash),
                    movement_system,
                    neural_attack_system.after(movement_system),
                    signal_emission_system,
                    death_system,
                    reproduction_system
                        .after(metabolism_system)
                        .after(forage_system)
                        .after(neural_attack_system),
                    spawn_body_plan_segments,
                ),
            );
        app
    }

    fn advance_test_time(mut time: ResMut<Time>) {
        time.advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
    }

    /// Simplified nutrient regen for tests (real game uses physics_step in world.rs).
    fn test_nutrient_regen(mut grid: ResMut<WorldGrid>, time: Res<Time>) {
        let dt = time.delta_secs();
        let w = grid.width;
        let h = grid.height;
        for y in 0..h {
            for x in 0..w {
                let tile = grid.tile_mut(x, y);
                if !tile.kind.is_solid() && tile.nutrient_regen > 0.0 {
                    tile.nutrients = (tile.nutrients + tile.nutrient_regen * dt).min(1.0);
                }
            }
        }
    }

    /// Advance the simulation by `steps` ticks.
    fn step(app: &mut App, steps: usize) {
        for _ in 0..steps {
            app.update();
        }
    }

    /// Spawn a single simple creature at a given position with given energy.
    fn spawn_creature(app: &mut App, pos: Vec2, energy: f32) -> Entity {
        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let mut bundle = CreatureBundle::new(pos, genome, &mut rng, None);
        bundle.energy = Energy { current: energy, max: 100.0 };
        app.world_mut().spawn(bundle ).id()
    }

    #[test]
    fn creature_metabolism_drains_energy() {
        let mut app = test_app();
        let entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 50.0);

        step(&mut app, 10);

        let energy = app.world_mut().get::<Energy>(entity).unwrap();
        assert!(
            energy.current < 50.0,
            "Energy should decrease over time due to metabolism, got {}",
            energy.current
        );
    }

    #[test]
    fn creature_dies_when_energy_reaches_zero() {
        let mut app = test_app();
        let entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 1.0);

        // Set tile temperature to match creature's thermal preference so metabolism isn't suppressed
        let thermal_pref = app.world_mut().get::<CreaturePhenotype>(entity).unwrap().0.thermal_pref;
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 3200.0, 1800.0);
            grid.tile_mut(tx, ty).temperature = thermal_pref;
        }

        step(&mut app, 2000);

        assert!(
            app.world_mut().get_entity(entity).is_err(),
            "Creature with 1.0 energy should die from starvation"
        );
    }

    #[test]
    fn creature_absorbs_nutrients_from_tile() {
        let mut app = test_app();

        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 3200.0, 1800.0);
            grid.tile_mut(tx, ty).nutrients = 0.5;
        }

        let mut rng = StdRng::seed_from_u64(42);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = FOOD_NUTRIENT;
        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None);
        bundle.energy = Energy { current: 20.0, max: 100.0 };
        let entity = app.world_mut().spawn(bundle ).id();

        step(&mut app, 10);

        let energy = app.world_mut().get::<Energy>(entity).unwrap();
        assert!(
            energy.current > 20.0,
            "Creature should gain energy from nutrients, got {}",
            energy.current
        );
    }

    #[test]
    fn creature_cannot_eat_without_food_mask() {
        let mut app = test_app();

        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 3200.0, 1800.0);
            grid.tile_mut(tx, ty).nutrients = 0.5;
        }

        let mut rng = StdRng::seed_from_u64(42);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = 0;
        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None);
        bundle.energy = Energy { current: 20.0, max: 100.0 };
        let entity = app.world_mut().spawn(bundle ).id();

        step(&mut app, 10);

        let energy = app.world_mut().get::<Energy>(entity).unwrap();
        assert!(
            energy.current <= 20.0,
            "Creature with no food mask should not gain energy from nutrients, got {}",
            energy.current
        );
    }

    #[test]
    fn creature_sustained_by_nutrients_survives_longer() {
        // A creature on a nutrient-rich tile should survive much longer
        // than one on a barren tile, proving forage outpaces metabolism.
        let mut app_with = test_app();
        let mut app_without = test_app();

        // Set tile temperature to match creature thermal preference in both.
        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let thermal_pref = genome.decode().thermal_pref;

        for app in [&mut app_with, &mut app_without] {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 3200.0, 1800.0);
            grid.tile_mut(tx, ty).temperature = thermal_pref;
        }

        // Give the "with" tile nutrients and a slow regen (simulating plant drip).
        {
            let mut grid = app_with.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 3200.0, 1800.0);
            grid.tile_mut(tx, ty).nutrients = 0.5;
            grid.tile_mut(tx, ty).nutrient_regen = 0.05;
        }

        // Both creatures start with low energy (10) so the starving one dies quickly.
        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None);
        bundle.energy = Energy { current: 10.0, max: 100.0 };
        let e_with = app_with.world_mut().spawn(bundle).id();

        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None);
        bundle.energy = Energy { current: 10.0, max: 100.0 };
        let e_without = app_without.world_mut().spawn(bundle).id();

        // 6000 steps = 100s sim time, well under MAX_AGE (210s).
        step(&mut app_with, 6000);
        step(&mut app_without, 6000);

        let alive_with = app_with.world_mut().get::<Energy>(e_with).is_some();
        let alive_without = app_without.world_mut().get::<Energy>(e_without).is_some();

        assert!(alive_with, "Creature with nutrients should survive 100s");
        assert!(!alive_without, "Creature without nutrients should die within 100s");
    }

    #[test]
    fn creature_reproduces_when_energy_is_high() {
        let mut app = test_app();
        let _entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 150.0);

        let count_before = app.world_mut().query::<&Creature>().iter(&app.world_mut()).count();

        step(&mut app, 300);

        let count_after = app.world_mut().query::<&Creature>().iter(&app.world_mut()).count();
        assert!(
            count_after > count_before,
            "Creature with high energy should reproduce, count before={} after={}",
            count_before,
            count_after
        );
    }

    #[test]
    fn creature_does_not_reproduce_with_low_energy() {
        let mut app = test_app();
        let _entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 10.0);

        let count_before = app.world_mut().query::<&Creature>().iter(&app.world_mut()).count();

        step(&mut app, 50);

        let count_after = app.world_mut().query::<&Creature>().iter(&app.world_mut()).count();
        assert_eq!(
            count_after, count_before,
            "Creature with low energy should not reproduce"
        );
    }

    #[test]
    fn movement_system_updates_position() {
        let mut app = test_app();

        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None);
        let entity = app.world_mut().spawn(bundle ).id();

        let mut vel = app.world_mut().get_mut::<Velocity>(entity).unwrap();
        vel.0 = Vec2::new(50.0, 0.0);

        let pos_before = app.world_mut().get::<Position>(entity).unwrap().0;

        step(&mut app, 5);

        let pos_after = app.world_mut().get::<Position>(entity).unwrap().0;
        assert!(
            pos_after.x > pos_before.x,
            "Creature with positive x velocity should move in +x direction, before={} after={}",
            pos_before.x,
            pos_after.x
        );
    }

    #[test]
    fn body_plan_segments_spawn_for_creature() {
        let mut app = test_app();

        let mut rng = StdRng::seed_from_u64(42);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_BP_SEGMENT_COUNT] = 3;
        genome.bytes[crate::genome::OFF_BP_FUSION] = 0;
        let bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None);
        let entity = app.world_mut().spawn(bundle ).id();

        step(&mut app, 1);

        assert!(
            app.world_mut().get::<BodyPlanSpawned>(entity).is_some(),
            "BodyPlanSpawned marker should be inserted after spawn_body_plan_segments runs"
        );
    }

    #[test]
    fn population_cap_prevents_reproduction() {
        let mut app = test_app();

        app.world_mut().resource_mut::<Settings>().simulation.population_cap = 1;

        let _entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 200.0);

        step(&mut app, 100);

        let count = app.world_mut().query::<&Creature>().iter(&app.world_mut()).count();
        assert_eq!(
            count, 1,
            "Population cap should prevent reproduction beyond cap"
        );
    }

    #[test]
    fn neural_attack_damages_nearby_creature() {
        let mut app = test_app();

        // Spawn attacker at origin with high attack action
        let attacker = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 100.0);
        app.world_mut().entity_mut(attacker).insert(NeuralActions {
            emit_signal: 0.0,
            attack: 1.0,
        });

        // Spawn victim nearby within attack range (25.0)
        let victim = spawn_creature(&mut app, Vec2::new(10.0, 0.0), 100.0);
        let health_before = app.world_mut().get::<Health>(victim).unwrap().current;

        step(&mut app, 1);

        let health_after = app.world_mut().get::<Health>(victim).unwrap().current;
        assert!(
            health_after < health_before,
            "Victim health should decrease after being attacked: before={}, after={}",
            health_before,
            health_after
        );
    }

    #[test]
    fn neural_attack_costs_attacker_energy() {
        let mut app = test_app();

        let attacker = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 100.0);
        app.world_mut().entity_mut(attacker).insert(NeuralActions {
            emit_signal: 0.0,
            attack: 1.0,
        });

        // Spawn victim nearby
        let _victim = spawn_creature(&mut app, Vec2::new(10.0, 0.0), 100.0);

        let energy_before = app.world_mut().get::<Energy>(attacker).unwrap().current;
        step(&mut app, 1);
        let energy_after = app.world_mut().get::<Energy>(attacker).unwrap().current;

        assert!(
            energy_after < energy_before,
            "Attacker should lose energy from attacking: before={}, after={}",
            energy_before,
            energy_after
        );
    }

    #[test]
    fn neural_attack_does_not_trigger_without_target() {
        let mut app = test_app();

        let attacker = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 100.0);
        app.world_mut().entity_mut(attacker).insert(NeuralActions {
            emit_signal: 0.0,
            attack: 1.0,
        });

        // Spawn a control creature far away (no attack action) to measure metabolism-only drain
        let control = spawn_creature(&mut app, Vec2::new(500.0, 500.0), 100.0);
        app.world_mut().entity_mut(control).insert(NeuralActions::default());

        step(&mut app, 1);
        let energy_attacker = app.world_mut().get::<Energy>(attacker).unwrap().current;
        let energy_control = app.world_mut().get::<Energy>(control).unwrap().current;

        // Attacker should have the same energy as control (only metabolism drain, no attack cost)
        assert!(
            (energy_attacker - energy_control).abs() < 0.1,
            "Attacker without target should only lose metabolism energy, not attack cost: attacker={}, control={}",
            energy_attacker,
            energy_control
        );
    }

    #[test]
    fn signal_emission_deposits_pheromone() {
        let mut app = test_app();

        let creature = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 100.0);
        app.world_mut().entity_mut(creature).insert(NeuralActions {
            emit_signal: 1.0,
            attack: 0.0,
        });

        step(&mut app, 1);

        // Check that the signal grid has some pheromone at the creature's tile
        let grid = app.world().resource::<WorldGrid>();
        let signal = app.world().resource::<SignalGrid>();
        let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 3200.0, 1800.0);
        assert!(
            signal.get(tx, ty) > 0.0,
            "Signal grid should have pheromone at creature's tile after emission"
        );
    }
}
