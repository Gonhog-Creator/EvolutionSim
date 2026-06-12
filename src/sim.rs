use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use std::f32::consts::TAU;

use crate::components::*;
use crate::config::Settings;
use crate::spatial::{rebuild_spatial_hash, SpatialHash};

const SPATIAL_CELL_SIZE: f32 = 50.0;
/// Chance per fixed tick that a creature picks a new wander direction.
const WANDER_CHANCE: f32 = 0.02;

/// Seeded RNG resource; sole randomness source for the simulation.
#[derive(Resource)]
pub struct SimRng(pub StdRng);

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
            .add_systems(Startup, spawn_initial_creatures)
            .add_systems(
                FixedUpdate,
                (
                    rebuild_spatial_hash,
                    wander_system,
                    movement_system,
                    energy_decay_system,
                )
                    .chain(),
            )
            .add_systems(Update, sync_transforms);
    }
}

fn spawn_initial_creatures(mut commands: Commands, settings: Res<Settings>) {
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed);
    let half = settings.simulation.world_size / 2.0;

    for _ in 0..settings.simulation.initial_creatures {
        let pos = Vec2::new(rng.random_range(-half..half), rng.random_range(-half..half));
        let dna = Dna {
            speed: rng.random_range(20.0..80.0),
            size: rng.random_range(0.5..1.5),
        };
        commands.spawn(CreatureBundle::new(pos, dna));
    }

    commands.insert_resource(SimRng(rng));
}

fn wander_system(
    mut rng: ResMut<SimRng>,
    mut query: Query<(&mut Velocity, &Dna), With<Creature>>,
) {
    for (mut vel, dna) in query.iter_mut() {
        if rng.0.random_range(0.0..1.0_f32) < WANDER_CHANCE {
            let angle = rng.0.random_range(0.0..TAU);
            vel.0 = Vec2::from_angle(angle) * dna.speed;
        }
    }
}

fn movement_system(
    time: Res<Time>,
    settings: Res<Settings>,
    mut query: Query<(&mut Position, &mut Velocity)>,
) {
    let dt = time.delta_secs();
    let half = settings.simulation.world_size / 2.0;

    for (mut pos, mut vel) in query.iter_mut() {
        pos.0 += vel.0 * dt;
        // Bounce off world bounds.
        if pos.0.x.abs() > half {
            pos.0.x = pos.0.x.clamp(-half, half);
            vel.0.x = -vel.0.x;
        }
        if pos.0.y.abs() > half {
            pos.0.y = pos.0.y.clamp(-half, half);
            vel.0.y = -vel.0.y;
        }
    }
}

fn energy_decay_system(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut Energy), With<Creature>>,
) {
    let dt = time.delta_secs();
    for (entity, mut energy) in query.iter_mut() {
        energy.current -= energy.decay_rate * dt;
        if energy.current <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Copy simulation positions into render transforms.
fn sync_transforms(mut query: Query<(&Position, &mut Transform)>) {
    for (pos, mut transform) in query.iter_mut() {
        transform.translation.x = pos.0.x;
        transform.translation.y = pos.0.y;
    }
}
