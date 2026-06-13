use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::components::*;
use crate::config::Settings;
use crate::genome::{Genome, MutationParams};
use crate::neural::{Brain, NeuralInputs};
use crate::spatial::{rebuild_spatial_hash, SpatialHash};
use crate::state::{sim_active, AppState, SimStats};
use crate::world::{WorldGrid, do_saturation};

const SPATIAL_CELL_SIZE: f32 = 50.0;
/// Energy gained per unit of nutrients consumed.
const FORAGE_RATE: f32 = 30.0;
/// Fraction of nutrients removed per forage action per second.
const NUTRIENT_DRAIN: f32 = 0.3;
/// Energy threshold to trigger reproduction.
const REPRODUCE_THRESHOLD: f32 = 160.0;
/// Energy cost of spawning an offspring.
const REPRODUCE_COST: f32 = 80.0;
/// Maximum lifespan in seconds (creature dies of old age).
const MAX_AGE: f32 = 120.0;

/// Seeded RNG resource; sole randomness source for the simulation.
#[derive(Resource)]
pub struct SimRng(pub StdRng);

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
            .add_systems(OnEnter(AppState::InGame), spawn_initial_creatures)
            .add_systems(
                FixedUpdate,
                (
                    rebuild_spatial_hash,
                    neural_ai_system,
                    movement_system,
                    forage_system,
                    metabolism_system,
                    reproduction_system,
                    death_system,
                    stats_system,
                )
                    .chain()
                    .run_if(sim_active),
            )
            .add_systems(Update, sync_transforms);
    }
}

fn spawn_initial_creatures(mut commands: Commands, settings: Res<Settings>) {
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed);
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;

    // Keep spawns inside the stone-free interior (border thickness <= 5 tiles).
    let margin = 5usize.min(w.min(h) / 2);
    let lo_x = margin;
    let hi_x = (w - margin).max(margin + 1);
    let lo_y = margin;
    let hi_y = (h - margin).max(margin + 1);

    for _ in 0..settings.simulation.initial_creatures {
        let tx = rng.random_range(lo_x..hi_x);
        let ty = rng.random_range(lo_y..hi_y);
        let pos = Vec2::new(
            (tx as f32 + 0.5) * tile_w - half_w,
            (ty as f32 + 0.5) * tile_h - half_h,
        );
        let genome = Genome::from_rng(&mut rng);
        commands.spawn((
            CreatureBundle::new(pos, genome),
            DespawnOnExit(AppState::InGame),
        ));
    }

    commands.insert_resource(SimRng(rng));
    commands.insert_resource(SimStats::default());
}

fn neural_ai_system(
    mut rng: ResMut<SimRng>,
    grid: Res<WorldGrid>,
    settings: Res<Settings>,
    mut query: Query<(&mut Velocity, &Position, &Energy, &Age, &CreatureBrain, &CreaturePhenotype), With<Creature>>,
) {
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (mut vel, pos, energy, age, brain, phenotype) in query.iter_mut() {
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile(tx, ty);

        let sat = do_saturation(tile.temperature).max(0.001);
        let inputs = NeuralInputs {
            temperature_norm: (tile.temperature / 40.0).clamp(0.0, 1.0),
            oxygen_norm: (tile.oxygen / sat).clamp(0.0, 1.0),
            pressure_norm: ((tile.pressure - 101_325.0) / 500_000.0).clamp(0.0, 1.0),
            food_density: tile.nutrients.clamp(0.0, 1.0),
            energy_norm: (energy.current / energy.max).clamp(0.0, 1.0),
            thermal_pref_delta: ((tile.temperature - phenotype.0.thermal_pref) / 40.0).clamp(-1.0, 1.0),
            noise: rng.0.random_range(-0.1..0.1_f32),
            age_norm: (age.0 / MAX_AGE).clamp(0.0, 1.0),
        };

        let outputs = brain.0.forward(&inputs.to_array());
        // outputs: [dx, dy, forage_intent (unused here), mate_intent (unused here)]
        let dir = Vec2::new(outputs[0], outputs[1]);
        vel.0 = if dir.length() > 0.001 {
            dir.normalize() * phenotype.0.speed
        } else {
            Vec2::ZERO
        };
    }
}

fn movement_system(
    time: Res<Time>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut query: Query<(&mut Position, &mut Velocity, &BoundingBox)>,
) {
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    for (mut pos, mut vel, bbox) in query.iter_mut() {
        let cur = pos.0;

        // Resolve each axis independently so creatures slide along stone walls
        // instead of sticking. A blocked axis cancels that movement and bounces.
        let try_x = Vec2::new(cur.x + vel.0.x * dt, cur.y);
        let after_x = if grid.is_solid_aabb(try_x, bbox.half_w, bbox.half_h, world_width, world_height) {
            vel.0.x = -vel.0.x;
            cur.x
        } else {
            try_x.x
        };

        let try_y = Vec2::new(after_x, cur.y + vel.0.y * dt);
        let after_y = if grid.is_solid_aabb(try_y, bbox.half_w, bbox.half_h, world_width, world_height) {
            vel.0.y = -vel.0.y;
            cur.y
        } else {
            try_y.y
        };

        pos.0 = Vec2::new(after_x, after_y);

        // World-bound safety net (stone border normally blocks first).
        if pos.0.x.abs() > half_w {
            pos.0.x = pos.0.x.clamp(-half_w, half_w);
            vel.0.x = -vel.0.x;
        }
        if pos.0.y.abs() > half_h {
            pos.0.y = pos.0.y.clamp(-half_h, half_h);
            vel.0.y = -vel.0.y;
        }
    }
}

fn forage_system(
    time: Res<Time>,
    mut grid: ResMut<WorldGrid>,
    settings: Res<Settings>,
    mut creature_query: Query<(&Position, &mut Energy, &CreaturePhenotype, &BoundingBox), With<Creature>>,
    mut bud_query: Query<(Entity, &Position, &mut FoodBud)>,
) {
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (pos, mut energy, phenotype, bbox) in creature_query.iter_mut() {
        // First, check for nearby food buds (prioritize over tile nutrients).
        let eat_radius = 15.0;
        for (bud_entity, bud_pos, mut bud) in bud_query.iter_mut() {
            if bud.consumed {
                continue;
            }
            let dist = pos.0.distance(bud_pos.0);
            if dist < eat_radius {
                // Consume the bud.
                bud.consumed = true;
                energy.current = (energy.current + bud.energy_value).min(energy.max * 2.0);
            }
        }

        // Then, fall back to tile nutrients.
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile_mut(tx, ty);

        if tile.nutrients > 0.01 {
            let consumed = (NUTRIENT_DRAIN * dt * phenotype.0.metabolism).min(tile.nutrients);
            tile.nutrients -= consumed;
            energy.current = (energy.current + consumed * FORAGE_RATE).min(energy.max * 2.0);
        }
    }
}

fn metabolism_system(
    time: Res<Time>,
    mut grid: ResMut<WorldGrid>,
    settings: Res<Settings>,
    mut query: Query<(&Position, &mut Energy, &mut Age, &CreaturePhenotype), With<Creature>>,
) {
    let dt = time.delta_secs();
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

        let cost = phenotype.0.metabolism * thermo_mult * o2_mult * dt;
        energy.current -= cost;
    }
}

fn reproduction_system(
    mut commands: Commands,
    mut rng: ResMut<SimRng>,
    settings: Res<Settings>,
    mut stats: ResMut<SimStats>,
    mut query: Query<(&Position, &mut Energy, &CreatureGenome), With<Creature>>,
    population: Query<&Creature>,
) {
    let pop = population.iter().count();
    if pop >= settings.simulation.population_cap {
        return;
    }

    for (pos, mut energy, genome) in query.iter_mut() {
        if energy.current < REPRODUCE_THRESHOLD {
            continue;
        }

        energy.current -= REPRODUCE_COST;

        let child_genome = genome.0.mutate(&mut rng.0, MutationParams::default());
        let offset = Vec2::new(
            rng.0.random_range(-20.0..20.0_f32),
            rng.0.random_range(-20.0..20.0_f32),
        );
        commands.spawn((
            CreatureBundle::new(pos.0 + offset, child_genome),
            DespawnOnExit(AppState::InGame),
        ));
        stats.births += 1;
    }
}

fn death_system(
    mut commands: Commands,
    mut stats: ResMut<SimStats>,
    query: Query<(Entity, &Energy, &Age), With<Creature>>,
) {
    for (entity, energy, age) in query.iter() {
        if energy.current <= 0.0 || age.0 >= MAX_AGE {
            commands.entity(entity).despawn();
            stats.deaths += 1;
        }
    }
}

fn stats_system(
    time: Res<Time>,
    mut stats: ResMut<SimStats>,
    population: Query<&Creature>,
) {
    stats.population = population.iter().count();
    stats.elapsed += time.delta_secs();
}

/// Copy simulation positions into render transforms.
fn sync_transforms(mut query: Query<(&Position, &mut Transform)>) {
    for (pos, mut transform) in query.iter_mut() {
        transform.translation.x = pos.0.x;
        transform.translation.y = pos.0.y;
    }
}
