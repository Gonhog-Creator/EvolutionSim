use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use std::collections::{HashMap, HashSet};

use crate::analytics::AnalyticsData;
use crate::biomes::Biome;
use crate::components::*;
use crate::config::Settings;
use crate::creature_ai::{sensor_system, behavior_mixer_system, neural_ai_system};
use crate::genome::{FoodType, Genome, MutationParams, SpeciesId};
use crate::spatial::{rebuild_spatial_hash, SpatialHash};
use crate::state::{sim_active, AppState, SimLog, SimSpeed, SimStats};
use crate::world::{WorldGrid, do_saturation};

const SPATIAL_CELL_SIZE: f32 = 50.0;
/// Energy gained per unit of nutrients consumed.
const FORAGE_RATE: f32 = 30.0;
/// Fraction of nutrients removed per forage action per second.
const NUTRIENT_DRAIN: f32 = 0.3;
/// Energy threshold to trigger reproduction.
const REPRODUCE_THRESHOLD: f32 = 120.0;
/// Energy cost of spawning an offspring.
const REPRODUCE_COST: f32 = 80.0;
/// Maximum lifespan in seconds (creature dies of old age).
const MAX_AGE: f32 = 210.0;
/// Movement drag coefficient — larger/faster creatures burn more energy.
const DRAG_COEFF: f32 = 0.025;

/// Seeded RNG resource; sole randomness source for the simulation.
#[derive(Resource)]
pub struct SimRng(pub StdRng);

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
            .add_systems(OnEnter(AppState::InGame), spawn_initial_creatures.after(crate::world::init_world))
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
                    movement_system
                        .after(behavior_mixer_system),
                    forage_system
                        .after(rebuild_spatial_hash),
                    metabolism_system,
                    health_regen_system,
                    attack_system
                        .after(movement_system),
                    reproduction_system
                        .after(metabolism_system)
                        .after(forage_system)
                        .after(attack_system),
                    death_system,
                    stats_system,
                )
                    .run_if(sim_active),
            )
            .add_systems(Update, sync_transforms);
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
) {
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    for (mut pos, mut vel, bbox, mut energy, phenotype) in query.iter_mut() {
        let cur = pos.0;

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
}

fn forage_system(
    time: Res<Time>,
    mut grid: ResMut<WorldGrid>,
    settings: Res<Settings>,
    spatial: Res<SpatialHash>,
    sim_speed: Res<SimSpeed>,
    mut stats: ResMut<SimStats>,
    mut creature_query: Query<(&Position, &mut Energy, &CreaturePhenotype, &mut DietaryLock), With<Creature>>,
    mut bud_query: Query<(Entity, &Position, &mut FoodBud)>,
    mut nearby_buf: Local<Vec<Entity>>,
) {
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (pos, mut energy, phenotype, mut lock) in creature_query.iter_mut() {
        let eat_radius = 15.0;
        spatial.query_nearby_to_vec(pos.0, eat_radius, &mut nearby_buf);

        let starving = energy.current < energy.max * 0.3;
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
                    if phenotype.0.food_mask & food_type.mask() == 0 {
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
                    let efficiency = if let Some(dominant) = lock.dominant_type {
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
        }

        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile_mut(tx, ty);

        if tile.nutrients > 0.01 {
            let nutrient_type = FoodType::Nutrient;

            // Cannot eat nutrients if the genome lacks the nutrient bit.
            if phenotype.0.food_mask & nutrient_type.mask() == 0 {
                continue;
            }

            // Same lock logic for nutrients.
            let skip_nutrients = strongly_locked
                && lock.dominant_type.map_or(false, |d| d != nutrient_type);

            if !skip_nutrients {
                let consumed = (NUTRIENT_DRAIN * dt * phenotype.0.metabolism).min(tile.nutrients);
                tile.nutrients -= consumed;

                let efficiency = if let Some(dominant) = lock.dominant_type {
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
}

fn metabolism_system(
    time: Res<Time>,
    grid: Res<WorldGrid>,
    settings: Res<Settings>,
    sim_speed: Res<SimSpeed>,
    mut query: Query<(&Position, &mut Energy, &mut Age, &CreaturePhenotype), With<Creature>>,
) {
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (pos, mut energy, mut age, phenotype) in query.iter_mut() {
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

        // Visual system cost: each eye plus its field-of-view consumes energy.
        let eye_count = phenotype.0.eye_count as f32;
        let vision_cost = 0.10 * eye_count + 0.05 * phenotype.0.eye_fov * eye_count;
        let total_metabolism = phenotype.0.metabolism + vision_cost;

        let cost = total_metabolism * thermo_mult * o2_mult * dt * 0.14;
        energy.current -= cost;
    }
}

fn reproduction_system(
    mut commands: Commands,
    mut rng: ResMut<SimRng>,
    settings: Res<Settings>,
    mut stats: ResMut<SimStats>,
    mut analytics: ResMut<AnalyticsData>,
    mut query: Query<(&Position, &mut Energy, &CreatureGenome, &CreaturePhenotype, &SpeciesId), With<Creature>>,
    others: Query<(&Position,), With<Creature>>,
    population: Query<&Creature>,
) {
    let pop = population.iter().count();
    if pop >= settings.simulation.population_cap {
        return;
    }

    for (pos, mut energy, genome, phenotype, parent_species) in query.iter_mut() {
        if energy.current < REPRODUCE_THRESHOLD {
            continue;
        }

        // Personal-space check: some creatures refuse to reproduce
        // when others are inside their comfort zone.
        let space = phenotype.0.personal_space;
        let mut crowded = false;
        for (other_pos,) in others.iter() {
            if other_pos.0 != pos.0 && other_pos.0.distance(pos.0) < space {
                crowded = true;
                break;
            }
        }
        if crowded {
            continue;
        }

        energy.current -= REPRODUCE_COST;

        let child_genome = genome.0.mutate(&mut rng.0, MutationParams::default());
        let child_phenotype = child_genome.decode();

        // Track in analytics before moving the genome.
        let child_species = analytics.register_birth(
            stats.elapsed,
            &child_genome,
            &child_phenotype,
            Some(*parent_species),
        );

        // Spawn offspring at least half the personal-space radius away
        // so they don't immediately violate the parent's comfort zone.
        let min_dist = space * 0.5;
        let angle = rng.0.random_range(0.0..std::f32::consts::TAU);
        let dist = rng.0.random_range(min_dist..(min_dist + 20.0));
        let offset = Vec2::new(dist * angle.cos(), dist * angle.sin());
        commands.spawn((
            CreatureBundle::new(pos.0 + offset, child_genome, &mut rng.0, Some(child_species)),
            DespawnOnExit(AppState::InGame),
        ));
        stats.births += 1;
    }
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
) {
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
}

fn death_system(
    mut commands: Commands,
    mut stats: ResMut<SimStats>,
    mut log: ResMut<SimLog>,
    mut analytics: ResMut<AnalyticsData>,
    query: Query<(Entity, &Position, &Energy, &Age, &Health, &CreaturePhenotype, &SpeciesId), With<Creature>>,
) {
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
                        is_glow: false,
                        is_meat: true,
                    },
                    Position(pos.0),
                    Sprite {
                        color: Color::srgb(0.6, 0.2, 0.1),
                        custom_size: Some(Vec2::splat(6.0)),
                        ..Default::default()
                    },
                    Transform::from_translation(pos.0.extend(1.0)),
                ));
            }
            analytics.register_death(stats.elapsed, *species_id);
            commands.entity(entity).despawn();
            stats.deaths += 1;
        }
    }
}

fn stats_system(
    time: Res<Time>,
    mut stats: ResMut<SimStats>,
    sim_speed: Res<SimSpeed>,
    mut analytics: ResMut<AnalyticsData>,
    population: Query<&Creature>,
) {
    stats.population = population.iter().count();
    stats.elapsed += time.delta_secs() * sim_speed.0;
    analytics.sample(&stats);
}

/// Copy simulation positions into render transforms.
/// Skips plant stems so their sway offset isn't overwritten.
fn sync_transforms(mut query: Query<(&Position, &mut Transform), Without<StemSegment>>) {
    for (pos, mut transform) in query.iter_mut() {
        transform.translation.x = pos.0.x;
        transform.translation.y = pos.0.y;
    }
}
