use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::components::*;
use crate::config::Settings;
use crate::state::{sim_active, AppState};

/// Maximum branching factor for plant growth.
const MAX_BRANCHES: usize = 3;
/// Minimum segment length.
const MIN_SEGMENT_LENGTH: f32 = 10.0;
/// Maximum segment length.
const MAX_SEGMENT_LENGTH: f32 = 30.0;
/// Branch angle spread (radians).
const BRANCH_ANGLE_SPREAD: f32 = std::f32::consts::PI / 3.0;

pub struct PlantsPlugin;

impl Plugin for PlantsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_plants)
            .add_systems(FixedUpdate, grow_plants.run_if(sim_active))
            .add_systems(Update, update_consumed_buds);
    }
}

fn spawn_plants(mut commands: Commands, settings: Res<Settings>) {
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0xB0D1_4E20);
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;

    // Spawn plants in random water tiles, avoiding stone border.
    let margin = 5usize.min(w.min(h) / 2);
    let plant_count = 20;

    for _ in 0..plant_count {
        let tx = rng.random_range(margin..w - margin);
        let ty = rng.random_range(margin..h - margin);
        let pos = Vec2::new(
            (tx as f32 + 0.5) * tile_w - half_w,
            (ty as f32 + 0.5) * tile_h - half_h,
        );

        let root = commands.spawn((
            Plant,
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_age: 30.0,
                growth_rate: 1.0,
                max_depth: 4,
                current_depth: 0,
            },
            DespawnOnExit(AppState::InGame),
        )).id();

        // Initial stem segment pointing upward.
        let stem_end = pos + Vec2::new(0.0, 15.0);
        let stem = commands.spawn((
            StemSegment {
                parent: Some(root),
                length: 15.0,
                angle: std::f32::consts::PI / 2.0,
                thickness: 2.0,
            },
            Position(stem_end),
            Sprite {
                color: Color::srgb(0.2, 0.5, 0.2),
                custom_size: Some(Vec2::new(2.0, 15.0)),
                ..default()
            },
            Transform::from_translation(stem_end.extend(0.5)),
            DespawnOnExit(AppState::InGame),
        )).id();

        // Initial food bud.
        commands.spawn((
            FoodBud {
                energy_value: 30.0,
                consumed: false,
            },
            Position(stem_end),
            Sprite {
                color: Color::srgb(0.8, 0.4, 0.2),
                custom_size: Some(Vec2::splat(6.0)),
                ..default()
            },
            Transform::from_translation(stem_end.extend(0.6)),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

fn grow_plants(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    mut plant_query: Query<(Entity, &mut PlantGrowth, &Position)>,
    stem_query: Query<(Entity, &StemSegment, &Position)>,
) {
    let dt = time.delta_secs();

    for (plant_entity, mut growth, root_pos) in plant_query.iter_mut() {
        growth.age += dt;

        // Grow new branches periodically based on age and depth.
        if growth.current_depth < growth.max_depth {
            let growth_threshold = growth.current_depth as f32 * 5.0;
            if growth.age > growth_threshold {
                growth.current_depth += 1;

                // Find terminal stems (those without children) to branch from.
                let mut terminal_stems: Vec<(Entity, Vec2, f32)> = Vec::new();
                for (stem_entity, stem, stem_pos) in stem_query.iter() {
                    if stem.parent == Some(plant_entity) || stem.parent.is_some() {
                        // Check if this stem has children (simplified: assume no children if not tracked).
                        // For now, branch from all stems at current depth.
                        terminal_stems.push((stem_entity, stem_pos.0, stem.angle));
                    }
                }

                // Branch from a subset of terminal stems.
                let mut rng = StdRng::seed_from_u64((growth.age as u64).wrapping_mul(0x9E3779B9));
                for (parent_stem, parent_pos, parent_angle) in terminal_stems.iter() {
                    if terminal_stems.len() > 5 && rng.random_bool(0.5) {
                        continue; // Skip some stems to control density.
                    }

                    let num_branches = rng.random_range(1..=MAX_BRANCHES.min(3));
                    for i in 0..num_branches {
                        let angle_offset = (i as f32 - (num_branches as f32 - 1.0) / 2.0)
                            * (BRANCH_ANGLE_SPREAD / (num_branches as f32).max(1.0));
                        let new_angle = parent_angle + angle_offset + rng.random_range(-0.2..0.2);
                        let length = rng.random_range(MIN_SEGMENT_LENGTH..MAX_SEGMENT_LENGTH);
                        let thickness = 2.0 / (growth.current_depth as f32).max(1.0);

                        let end_pos = parent_pos + Vec2::new(
                            length * new_angle.cos(),
                            length * new_angle.sin(),
                        );

                        let stem = commands.spawn((
                            StemSegment {
                                parent: Some(*parent_stem),
                                length,
                                angle: new_angle,
                                thickness,
                            },
                            Position(end_pos),
                            Sprite {
                                color: Color::srgb(0.2, 0.5, 0.2),
                                custom_size: Some(Vec2::new(thickness, length)),
                                ..default()
                            },
                            Transform::from_translation(end_pos.extend(0.5)),
                            DespawnOnExit(AppState::InGame),
                        )).id();

                        // Add food bud at the end.
                        commands.spawn((
                            FoodBud {
                                energy_value: 20.0 / growth.current_depth as f32,
                                consumed: false,
                            },
                            Position(end_pos),
                            Sprite {
                                color: Color::srgb(0.8, 0.4, 0.2),
                                custom_size: Some(Vec2::splat(4.0)),
                                ..default()
                            },
                            Transform::from_translation(end_pos.extend(0.6)),
                            DespawnOnExit(AppState::InGame),
                        ));
                    }
                }
            }
        }
    }
}

fn update_consumed_buds(
    mut query: Query<(&FoodBud, &mut Visibility)>,
) {
    for (bud, mut visibility) in query.iter_mut() {
        if bud.consumed {
            *visibility = Visibility::Hidden;
        }
    }
}
