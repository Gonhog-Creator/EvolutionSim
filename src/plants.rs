use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::components::*;
use crate::config::Settings;
use crate::genome::PlantGenome;
use crate::state::{sim_active, AppState, SimSpeed};
use crate::world::WorldGrid;

const MAX_ATTRACTION_POINTS: usize = 60;

/// Timer tracking when each plant should spawn new buds.
#[derive(Component, Debug, Clone, Copy)]
pub struct BudTimer {
    pub elapsed: f32,
    pub next_interval: f32,
    pub min_interval: f32,
    pub max_interval: f32,
    pub max_active_buds: usize,
}

impl BudTimer {
    pub fn new(min_interval: f32, max_interval: f32, max_active_buds: usize) -> Self {
        Self {
            elapsed: 0.0,
            next_interval: min_interval,
            min_interval,
            max_interval,
            max_active_buds,
        }
    }

    pub fn roll_next(&mut self, rng: &mut rand::rngs::StdRng) {
        self.next_interval = rng.random_range(self.min_interval..=self.max_interval);
        self.elapsed = 0.0;
    }
}

impl Default for BudTimer {
    fn default() -> Self {
        Self::new(3.0, 8.0, 8)
    }
}

pub struct PlantsPlugin;

impl Plugin for PlantsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_plants.after(crate::world::init_world))
            .add_systems(FixedUpdate, (grow_plants, grow_stalactites, grow_l_systems, continuous_budding, despawn_consumed_buds).run_if(sim_active));
    }
}

// ─── L-System helpers ────────────────────────────────────────────────────────

fn expand_l_system(axiom: &str, rules: &[(char, &str)], iterations: usize) -> String {
    let mut current = axiom.to_string();
    for _ in 0..iterations {
        let mut next = String::new();
        for ch in current.chars() {
            match rules.iter().find(|(k, _)| *k == ch) {
                Some((_, replacement)) => next.push_str(replacement),
                None => next.push(ch),
            }
        }
        current = next;
    }
    current
}

fn interpret_l_system(
    commands: &str,
    start_pos: Vec2,
    start_angle: f32,
    segment_length: f32,
    angle_delta: f32,
    base_thickness: f32,
) -> Vec<LSystemSegment> {
    let mut segments = Vec::new();
    let mut pos = start_pos;
    let mut angle = start_angle;
    let mut stack: Vec<(Vec2, f32, usize)> = Vec::new();
    let mut depth = 0usize;

    for ch in commands.chars() {
        match ch {
            'F' => {
                let end = pos + Vec2::new(segment_length * angle.cos(), segment_length * angle.sin());
                let thickness = (base_thickness / (depth as f32).max(1.0)).max(1.0);
                segments.push(LSystemSegment { start: pos, end, angle, thickness });
                pos = end;
            }
            '+' => angle += angle_delta,
            '-' => angle -= angle_delta,
            '[' => {
                stack.push((pos, angle, depth));
                depth += 1;
            }
            ']' => {
                if let Some((p, a, d)) = stack.pop() {
                    pos = p;
                    angle = a;
                    depth = d;
                }
            }
            _ => {}
        }
    }
    segments
}

fn build_fan_l_system(phenotype: &crate::genome::PlantPhenotype, start_pos: Vec2) -> LSystem {
    let iterations = phenotype.max_depth.clamp(3, 6);
    let angle_deg = 20.0 + phenotype.branch_spread * 15.0;
    let angle_rad = angle_deg.to_radians();
    let seg_len = phenotype.segment_length * 0.7;

    let axiom = "A";
    let rules: &[(char, &str)] = &[
        ('A', "F[+A][-A]FA"),
        ('F', "FF"),
    ];
    let expanded = expand_l_system(axiom, rules, iterations);
    let segments = interpret_l_system(&expanded, start_pos, std::f32::consts::FRAC_PI_2, seg_len, angle_rad, phenotype.base_thickness);

    LSystem {
        segments,
        spawned_count: 0,
    }
}

fn spawn_plants(mut commands: Commands, settings: Res<Settings>, grid: Res<WorldGrid>) {
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;

    let margin = 5usize.min(w.min(h) / 2);
    let kelp_count = 20;
    let stalactite_count = 12;

    // Collect zone tiles.
    let mut kelp_zones: Vec<(usize, usize)> = Vec::new();
    let mut stalactite_zones: Vec<(usize, usize)> = Vec::new();
    for y in margin..h - margin {
        for x in margin..w - margin {
            let tile = grid.tile(x, y);
            if tile.terrain_flags & crate::world::flags::PLANT_ZONE != 0 {
                kelp_zones.push((x, y));
            }
            if tile.terrain_flags & crate::world::flags::STALACTITE_ZONE != 0 {
                stalactite_zones.push((x, y));
            }
        }
    }

    // Shuffle both lists, seeded for determinism.
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0xB0D1_4E20);
    for i in (1..kelp_zones.len()).rev() {
        let j = rng.random_range(0..=i);
        kelp_zones.swap(i, j);
    }
    let mut rng2 = StdRng::seed_from_u64(settings.simulation.seed ^ 0xCA1A_717E);
    for i in (1..stalactite_zones.len()).rev() {
        let j = rng2.random_range(0..=i);
        stalactite_zones.swap(i, j);
    }

    // Spawn Kelp.
    let mut spawned = 0;
    for (tx, ty) in kelp_zones.iter() {
        if spawned >= kelp_count {
            break;
        }
        let pos = Vec2::new(
            (*tx as f32 + 0.5) * tile_w - half_w,
            half_h - (*ty as f32 + 0.5) * tile_h,
        );

        // Genome-driven traits.
        let genome = PlantGenome::from_rng(&mut rng);
        let phenotype = genome.decode();
        let p = &phenotype;

        let interval = p.bud_interval;
        let max_buds = (p.max_stems / 4).max(3).min(15);
        let mut timer = BudTimer::new(interval * 0.5, interval, max_buds);
        timer.next_interval = rng.random_range(interval * 0.5..=interval);
        timer.elapsed = rng.random_range(0.0..timer.next_interval);

        let root = commands.spawn((
            Plant,
            PlantSpecies::Kelp,
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_age: p.max_age,
                growth_rate: p.growth_rate,
                max_depth: p.max_depth,
                current_depth: 0,
                max_stems: p.max_stems,
                stem_count: 1,
            },
            crate::components::PlantGenome(genome.clone()),
            crate::components::PlantPhenotype(phenotype.clone()),
            timer,
            DespawnOnExit(AppState::InGame),
        )).id();

        // Visual base block at the root (90% of a tile).
        let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
        let j = |v: f32| (v - 0.5) * 0.06;
        let stem_color = Color::srgb(
            (0.12 + j(p.color[0])).clamp(0.0, 1.0),
            (0.45 + j(p.color[1])).clamp(0.0, 1.0),
            (0.10 + j(p.color[2])).clamp(0.0, 1.0),
        );
        commands.spawn((
            Sprite {
                color: stem_color,
                custom_size: Some(base_size),
                ..default()
            },
            Transform::from_translation(pos.extend(0.55)),
            DespawnOnExit(AppState::InGame),
        ));

        match p.growth_mode {
            crate::genome::PlantGrowthMode::Bush => {
                let sector_center: f32 = rng.random_range(0.0..std::f32::consts::PI * 2.0);
                let sector_width = p.branch_spread * std::f32::consts::PI;
                let num_points: usize = rng.random_range(30..=MAX_ATTRACTION_POINTS);
                let min_dist: f32 = p.segment_length * 0.8;
                let max_dist: f32 = p.segment_length * 2.5;

                for _ in 0..num_points {
                    let angle = sector_center + rng.random_range(-sector_width / 2.0..sector_width / 2.0);
                    let distance = rng.random_range(min_dist..max_dist);
                    let point_pos = pos + Vec2::new(
                        distance * angle.cos(),
                        distance * angle.sin(),
                    );
                    commands.spawn((
                        AttractionPoint { assigned: false },
                        Position(point_pos),
                        DespawnOnExit(AppState::InGame),
                    ));
                }

                let initial_angle = sector_center + rng.random_range(-0.3..0.3);
                let seg_len = p.segment_length;
                let stem_end = pos + Vec2::new(
                    seg_len * initial_angle.cos(),
                    seg_len * initial_angle.sin(),
                );
                let thick = p.base_thickness;
                commands.spawn((
                    StemSegment {
                        plant: root,
                        parent: Some(root),
                        length: seg_len,
                        angle: initial_angle,
                        thickness: thick,
                    },
                    Position(stem_end),
                    Sprite {
                        color: stem_color,
                        custom_size: Some(Vec2::new(thick, seg_len)),
                        ..default()
                    },
                    Transform::from_translation(stem_end.extend(0.5))
                        .with_rotation(Quat::from_rotation_z(initial_angle - std::f32::consts::FRAC_PI_2)),
                    DespawnOnExit(AppState::InGame),
                ));
            }
            crate::genome::PlantGrowthMode::FanLSystem => {
                let lsys = build_fan_l_system(p, pos);
                commands.entity(root).insert(lsys);
            }
            _ => {}
        }

        // Spawn initial food bud at root for all kelp-zone plants.
        commands.spawn((
            FoodBud {
                energy_value: p.bud_energy,
                consumed: false,
                is_glow: false,
            },
            Position(pos),
            Sprite {
                color: Color::srgb(
                    (0.55 + j(p.color[0])).clamp(0.0, 1.0),
                    (0.25 + j(p.color[1])).clamp(0.0, 1.0),
                    (0.15 + j(p.color[2])).clamp(0.0, 1.0),
                ),
                custom_size: Some(Vec2::splat(p.base_thickness + 7.0)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6)),
            DespawnOnExit(AppState::InGame),
        ));
        spawned += 1;
    }

    // Spawn Stalactites.
    spawned = 0;
    for (tx, ty) in stalactite_zones.iter() {
        if spawned >= stalactite_count {
            break;
        }
        let pos = Vec2::new(
            (*tx as f32 + 0.5) * tile_w - half_w,
            half_h - (*ty as f32 + 0.5) * tile_h,
        );

        // Genome-driven traits.
        let genome = PlantGenome::from_rng(&mut rng2);
        let phenotype = genome.decode();
        let p = &phenotype;

        let interval = p.bud_interval * 1.5; // stalactites bud slower
        let max_buds = (p.max_stems / 2).max(2).min(8);
        let mut timer = BudTimer::new(interval * 0.6, interval, max_buds);
        timer.next_interval = rng2.random_range(interval * 0.6..=interval);
        timer.elapsed = rng2.random_range(0.0..timer.next_interval);

        let root = commands.spawn((
            Plant,
            PlantSpecies::Stalactite,
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_age: p.max_age * 1.5,
                growth_rate: p.growth_rate * 0.6,
                max_depth: p.max_depth,
                current_depth: 0,
                max_stems: p.max_stems.min(12),
                stem_count: 0,
            },
            crate::components::PlantGenome(genome.clone()),
            crate::components::PlantPhenotype(phenotype.clone()),
            timer,
            DespawnOnExit(AppState::InGame),
        )).id();

        // Visual base block at the root (90% of a tile).
        let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
        let j = |v: f32| (v - 0.5) * 0.06;
        let stem_color = Color::srgb(
            (0.48 + j(p.color[0])).clamp(0.0, 1.0),
            (0.42 + j(p.color[1])).clamp(0.0, 1.0),
            (0.37 + j(p.color[2])).clamp(0.0, 1.0),
        );
        commands.spawn((
            Sprite {
                color: stem_color,
                custom_size: Some(base_size),
                ..default()
            },
            Transform::from_translation(pos.extend(0.55)),
            DespawnOnExit(AppState::InGame),
        ));

        spawned += 1;
    }
}

fn grow_plants(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    mut plant_query: Query<(Entity, &mut PlantGrowth, &Position, &PlantSpecies, &PlantPhenotype)>,
    mut stem_query: Query<(Entity, &StemSegment, &Position)>,
    mut attraction_query: Query<(Entity, &mut AttractionPoint, &Position)>,
) {
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (_plant_entity, mut growth, _root_pos, _species, phenotype) in plant_query.iter_mut() {
        if phenotype.0.growth_mode != crate::genome::PlantGrowthMode::Bush {
            continue;
        }
        growth.age += dt;

        if growth.stem_count >= growth.max_stems || growth.current_depth >= growth.max_depth {
            continue;
        }

        let p = &phenotype.0;
        let growth_interval = 1.5 / p.growth_rate.max(0.1);
        let last_growth = (growth.age / growth_interval).floor() as i32;
        let current_growth = ((growth.age + dt) / growth_interval).floor() as i32;

        if current_growth > last_growth {
            growth.current_depth += 1;

            // Find terminal stems.
            let mut stems_with_children: std::collections::HashSet<Entity> = std::collections::HashSet::new();
            for (_stem_entity, stem, _) in stem_query.iter() {
                if let Some(parent) = stem.parent {
                    stems_with_children.insert(parent);
                }
            }

            let mut terminal_stems: Vec<(Entity, Vec2)> = Vec::new();
            for (stem_entity, _stem, stem_pos) in stem_query.iter() {
                if !stems_with_children.contains(&stem_entity) {
                    terminal_stems.push((stem_entity, stem_pos.0));
                }
            }

            let mut rng = StdRng::seed_from_u64((growth.age as u64).wrapping_mul(0x9E3779B9));
            let mut new_stems_this_round = 0;
            let j = |v: f32| (v - 0.5) * 0.06;
            let stem_color = Color::srgb(
                (0.12 + j(p.color[0])).clamp(0.0, 1.0),
                (0.45 + j(p.color[1])).clamp(0.0, 1.0),
                (0.10 + j(p.color[2])).clamp(0.0, 1.0),
            );

            // Each terminal stem finds its nearest unclaimed attraction point and grows toward it.
            for (stem_entity, stem_pos) in terminal_stems.iter() {
                if growth.stem_count + new_stems_this_round >= growth.max_stems {
                    break;
                }

                // Find nearest unassigned attraction point.
                let mut nearest: Option<(Entity, Vec2, f32)> = None;
                for (point_entity, point, point_pos) in attraction_query.iter() {
                    if point.assigned {
                        continue;
                    }
                    let dist = stem_pos.distance(point_pos.0);
                    if dist < p.attraction_radius {
                        match nearest {
                            None => nearest = Some((point_entity, point_pos.0, dist)),
                            Some((_, _, best_dist)) if dist < best_dist => {
                                nearest = Some((point_entity, point_pos.0, dist));
                            }
                            _ => {}
                        }
                    }
                }

                if let Some((point_entity, point_pos, _dist)) = nearest {
                    let direction = (point_pos - *stem_pos).normalize_or_zero();
                    let new_angle = direction.y.atan2(direction.x);
                    let length = p.segment_length + rng.random_range(-7.0..7.0);
                    let thickness = p.base_thickness / (growth.current_depth as f32).max(1.0);

                    let end_pos = *stem_pos + Vec2::new(
                        length * new_angle.cos(),
                        length * new_angle.sin(),
                    );

                    // Prevent growing into dirt or stone.
                    let (tx, ty) = grid.world_to_tile(end_pos, world_width, world_height);
                    if grid.tile(tx, ty).kind.is_solid() {
                        // Kill this attraction point so we don't keep trying.
                        if let Ok((_, mut point, _)) = attraction_query.get_mut(point_entity) {
                            point.assigned = true;
                        }
                        continue;
                    }

                    // Spawn stem with correct rotation.
                    let _new_stem = commands.spawn((
                        StemSegment {
                            plant: _plant_entity,
                            parent: Some(*stem_entity),
                            length,
                            angle: new_angle,
                            thickness,
                        },
                        Position(end_pos),
                        Sprite {
                            color: stem_color,
                            custom_size: Some(Vec2::new(thickness, length)),
                            ..default()
                        },
                        Transform::from_translation(end_pos.extend(0.5))
                            .with_rotation(Quat::from_rotation_z(new_angle - std::f32::consts::FRAC_PI_2)),
                        DespawnOnExit(AppState::InGame),
                    )).id();

                    commands.spawn((
                        FoodBud {
                            energy_value: p.bud_energy / growth.current_depth as f32,
                            consumed: false,
                            is_glow: false,
                        },
                        Position(end_pos),
                        Sprite {
                            color: Color::srgb(
                                (0.55 + j(p.color[0])).clamp(0.0, 1.0),
                                (0.25 + j(p.color[1])).clamp(0.0, 1.0),
                                (0.15 + j(p.color[2])).clamp(0.0, 1.0),
                            ),
                            custom_size: Some(Vec2::splat(thickness + 7.0)),
                            ..default()
                        },
                        Transform::from_translation(end_pos.extend(0.6)),
                        DespawnOnExit(AppState::InGame),
                    ));

                    new_stems_this_round += 1;

                    // Mark point as assigned if reached or just claimed.
                    if let Ok((_, mut point, _)) = attraction_query.get_mut(point_entity) {
                        point.assigned = true;
                    }
                }
            }

            growth.stem_count += new_stems_this_round;

            // Remove assigned attraction points.
            for (point_entity, point, _) in attraction_query.iter() {
                if point.assigned {
                    commands.entity(point_entity).despawn();
                }
            }
        }
    }
}

/// Stalactites grow straight down from their root, getting thinner every 2 segments.
fn grow_stalactites(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    mut plant_query: Query<(Entity, &mut PlantGrowth, &Position, &PlantSpecies, &PlantPhenotype)>,
    stem_query: Query<(Entity, &StemSegment, &Position)>,
) {
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (plant_entity, mut growth, root_pos, _species, phenotype) in plant_query.iter_mut() {
        if phenotype.0.growth_mode != crate::genome::PlantGrowthMode::Stalactite {
            continue;
        }
        growth.age += dt;

        if growth.stem_count >= growth.max_stems || growth.current_depth >= growth.max_depth {
            continue;
        }

        let p = &phenotype.0;
        let growth_interval = 3.0 / p.growth_rate.max(0.1);
        let last_growth = (growth.age / growth_interval).floor() as i32;
        let current_growth = ((growth.age + dt) / growth_interval).floor() as i32;

        if current_growth > last_growth {
            growth.current_depth += 1;
            let depth = growth.current_depth;

            // Find the lowest stem of this stalactite to grow from.
            let mut lowest_pos = root_pos.0;
            let mut lowest_entity = plant_entity;
            for (stem_entity, stem, stem_pos) in stem_query.iter() {
                if stem.plant == plant_entity && stem_pos.0.y < lowest_pos.y {
                    lowest_pos = stem_pos.0;
                    lowest_entity = stem_entity;
                }
            }

            // Downward angle, straight.
            let angle = -std::f32::consts::FRAC_PI_2;
            let length = p.segment_length * 0.8;

            // Thinner every 2 blocks: base thickness, minus 0.8 per pair.
            let thickness = (p.base_thickness * 1.3 - ((depth as f32 - 1.0) / 2.0).floor() * 0.8).max(1.5);

            let end_pos = lowest_pos + Vec2::new(length * angle.cos(), length * angle.sin());

            // Stop if we'd grow into solid ground.
            let (tx, ty) = grid.world_to_tile(end_pos, world_width, world_height);
            if grid.tile(tx, ty).kind.is_solid() {
                continue;
            }

            let j = |v: f32| (v - 0.5) * 0.06;
            let stem_color = Color::srgb(
                (0.48 + j(p.color[0])).clamp(0.0, 1.0),
                (0.42 + j(p.color[1])).clamp(0.0, 1.0),
                (0.37 + j(p.color[2])).clamp(0.0, 1.0),
            );
            commands.spawn((
                StemSegment {
                    plant: plant_entity,
                    parent: Some(lowest_entity),
                    length,
                    angle,
                    thickness,
                },
                Position(end_pos),
                Sprite {
                    color: stem_color,
                    custom_size: Some(Vec2::new(thickness, length)),
                    ..default()
                },
                Transform::from_translation(end_pos.extend(0.5))
                    .with_rotation(Quat::from_rotation_z(angle - std::f32::consts::FRAC_PI_2)),
                DespawnOnExit(AppState::InGame),
            ));

            // Spawn a small glow food bud at the tip.
            commands.spawn((
                FoodBud {
                    energy_value: p.bud_energy,
                    consumed: false,
                    is_glow: true,
                },
                Position(end_pos),
                Sprite {
                    color: Color::srgb(0.6, 0.9, 1.0),
                    custom_size: Some(Vec2::splat(thickness + 2.0)),
                    ..default()
                },
                Transform::from_translation(end_pos.extend(0.6)),
                DespawnOnExit(AppState::InGame),
            ));

            growth.stem_count += 1;
        }
    }
}

/// Spawn pre-computed L-system segments as ECS entities over time.
fn grow_l_systems(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    sim_speed: Res<SimSpeed>,
    mut plant_query: Query<(Entity, &mut PlantGrowth, &mut LSystem, &PlantPhenotype)>,
) {
    let dt = time.delta_secs() * sim_speed.0;
    for (plant_entity, mut growth, mut lsys, phenotype) in plant_query.iter_mut() {
        if phenotype.0.growth_mode != crate::genome::PlantGrowthMode::FanLSystem {
            continue;
        }
        growth.age += dt;

        if lsys.spawned_count >= lsys.segments.len() {
            continue;
        }

        let batch_size = (phenotype.0.growth_rate * 3.0).ceil().max(1.0) as usize;
        let end = (lsys.spawned_count + batch_size).min(lsys.segments.len());
        let j = |v: f32| (v - 0.5) * 0.06;
        let stem_color = Color::srgb(
            (0.12 + j(phenotype.0.color[0])).clamp(0.0, 1.0),
            (0.45 + j(phenotype.0.color[1])).clamp(0.0, 1.0),
            (0.10 + j(phenotype.0.color[2])).clamp(0.0, 1.0),
        );

        for seg in &lsys.segments[lsys.spawned_count..end] {
            let length = seg.start.distance(seg.end);
            commands.spawn((
                StemSegment {
                    plant: plant_entity,
                    parent: Some(plant_entity),
                    length,
                    angle: seg.angle,
                    thickness: seg.thickness,
                },
                Position(seg.end),
                Sprite {
                    color: stem_color,
                    custom_size: Some(Vec2::new(seg.thickness, length)),
                    ..default()
                },
                Transform::from_translation(seg.end.extend(0.5))
                    .with_rotation(Quat::from_rotation_z(seg.angle - std::f32::consts::FRAC_PI_2)),
                DespawnOnExit(AppState::InGame),
            ));
        }

        lsys.spawned_count = end;
        growth.stem_count = lsys.spawned_count;
    }
}

fn despawn_consumed_buds(
    mut commands: Commands,
    query: Query<(Entity, &FoodBud)>,
) {
    for (entity, bud) in query.iter() {
        if bud.consumed {
            commands.entity(entity).despawn();
        }
    }
}

/// Continuously spawn new food buds on all stems of mature plants.
/// Kelp gets regular red buds; stalactites get glow buds + nutrient drip.
fn continuous_budding(
    time: Res<Time>,
    mut commands: Commands,
    sim_speed: Res<SimSpeed>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    mut plant_query: Query<(Entity, &mut BudTimer, &PlantSpecies, &PlantPhenotype), With<Plant>>,
    stem_query: Query<(Entity, &StemSegment, &Position)>,
    bud_query: Query<(Entity, &FoodBud, &Position)>,
) {
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    // Collect all bud positions once for distance checks.
    let buds: Vec<(Entity, Vec2)> = bud_query
        .iter()
        .map(|(e, _, pos)| (e, pos.0))
        .collect();

    for (plant_entity, mut timer, species, phenotype) in plant_query.iter_mut() {
        timer.elapsed += dt;
        if timer.elapsed < timer.next_interval {
            continue;
        }

        let p = &phenotype.0;

        // Collect every stem that belongs to this plant.
        let plant_stems: Vec<Vec2> = stem_query
            .iter()
            .filter(|(_, stem, _)| stem.plant == plant_entity)
            .map(|(_, _, pos)| pos.0)
            .collect();

        if plant_stems.is_empty() {
            timer.roll_next(&mut rand::rngs::StdRng::seed_from_u64(
                plant_entity.to_bits().wrapping_add(time.elapsed_secs() as u64)
            ));
            continue;
        }

        // Count active unconsumed buds near any stem of this plant.
        let mut active_bud_count = 0usize;
        for (_, bud_pos) in &buds {
            for stem_pos in &plant_stems {
                if bud_pos.distance(*stem_pos) < 14.0 {
                    active_bud_count += 1;
                    break;
                }
            }
        }

        if active_bud_count >= timer.max_active_buds {
            timer.roll_next(&mut rand::rngs::StdRng::seed_from_u64(
                plant_entity.to_bits().wrapping_add(time.elapsed_secs() as u64)
            ));
            continue;
        }

        let mut rng = rand::rngs::StdRng::seed_from_u64(
            plant_entity.to_bits().wrapping_add(timer.elapsed.to_bits() as u64)
        );
        let mut stem_positions = plant_stems.clone();
        for i in (1..stem_positions.len()).rev() {
            let k = rng.random_range(0..=i);
            stem_positions.swap(i, k);
        }

        let j = |v: f32| (v - 0.5) * 0.06;
        match species {
            PlantSpecies::Kelp => {
                let bud_color = Color::srgb(
                    (0.55 + j(p.color[0])).clamp(0.0, 1.0),
                    (0.25 + j(p.color[1])).clamp(0.0, 1.0),
                    (0.15 + j(p.color[2])).clamp(0.0, 1.0),
                );
                for stem_pos in &stem_positions {
                    if active_bud_count >= timer.max_active_buds {
                        break;
                    }
                    let has_bud = buds.iter().any(|(_, bud_pos)| {
                        bud_pos.distance(*stem_pos) < 10.0
                    });
                    if !has_bud {
                        commands.spawn((
                            FoodBud {
                                energy_value: p.bud_energy * 0.8,
                                consumed: false,
                                is_glow: false,
                            },
                            Position(*stem_pos),
                            Sprite {
                                color: bud_color,
                                custom_size: Some(Vec2::splat(p.base_thickness + 2.0)),
                                ..default()
                            },
                            Transform::from_translation(stem_pos.extend(0.6)),
                            DespawnOnExit(AppState::InGame),
                        ));
                        active_bud_count += 1;
                    }
                }
            }
            PlantSpecies::Stalactite => {
                // Stalactites drip nutrients into nearby water tiles.
                for stem_pos in &stem_positions {
                    let (tx, ty) = grid.world_to_tile(*stem_pos, world_width, world_height);
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let nx = (tx as i32 + dx).max(0) as usize;
                            let ny = (ty as i32 + dy).max(0) as usize;
                            if nx < grid.width && ny < grid.height {
                                let tile = grid.tile_mut(nx, ny);
                                if tile.kind == crate::world::TileKind::Water {
                                    tile.nutrients = (tile.nutrients + p.nutrient_drip * dt).min(1.0);
                                }
                            }
                        }
                    }
                }
                // Spawn small glowing buds on stems.
                for stem_pos in &stem_positions {
                    if active_bud_count >= timer.max_active_buds {
                        break;
                    }
                    let has_bud = buds.iter().any(|(_, bud_pos)| {
                        bud_pos.distance(*stem_pos) < 10.0
                    });
                    if !has_bud {
                        commands.spawn((
                            FoodBud {
                                energy_value: p.bud_energy * 0.7,
                                consumed: false,
                                is_glow: true,
                            },
                            Position(*stem_pos),
                            Sprite {
                                color: Color::srgb(0.6, 0.9, 1.0),
                                custom_size: Some(Vec2::splat(p.base_thickness)),
                                ..default()
                            },
                            Transform::from_translation(stem_pos.extend(0.6)),
                            DespawnOnExit(AppState::InGame),
                        ));
                        active_bud_count += 1;
                    }
                }
            }
        }

        timer.roll_next(&mut rand::rngs::StdRng::seed_from_u64(
            plant_entity.to_bits().wrapping_add(time.elapsed_secs() as u64)
        ));
    }
}
