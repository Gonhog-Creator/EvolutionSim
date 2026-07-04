#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::components::*;
use crate::config::Settings;
use crate::genome::PlantGenome;
use crate::state::{AppState, SimLog, SimSpeed, SimStats, SystemTimings, sim_active};
use crate::world::{TileKind, WorldGrid};

/// Cap of plants per biome to bound entity count.
const MAX_PLANTS_PER_BIOME: usize = 7777755;

/// Visual style group: how a species grows.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum PlantStyle {
    /// Branching L-system (Kelp, Glowfern, Tubeworm).
    Kelp,
    /// Downward-growing stalactite.
    Stalactite,
    /// Static rooted plant with no stems (CoralPolyp, IcePlant, SlimeMold, etc.).
    Static,
}

fn plant_style(species: PlantSpecies) -> PlantStyle {
    match species {
        PlantSpecies::Kelp | PlantSpecies::Glowfern | PlantSpecies::Tubeworm => PlantStyle::Kelp,
        PlantSpecies::Stalactite => PlantStyle::Stalactite,
        PlantSpecies::SlimeMold
        | PlantSpecies::IcePlant
        | PlantSpecies::Saltbush
        | PlantSpecies::CoralPolyp => PlantStyle::Static,
    }
}

/// Stem (and root base block) color for a species.
pub fn species_stem_color(species: PlantSpecies, p: &crate::genome::PlantPhenotype) -> Color {
    let j = |v: f32| (v - 0.5) * 0.06;
    match species {
        PlantSpecies::Kelp => Color::srgb(
            (0.12 + j(p.color[0])).clamp(0.0, 1.0),
            (0.45 + j(p.color[1])).clamp(0.0, 1.0),
            (0.10 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Glowfern => Color::srgb(
            (0.18 + j(p.color[0])).clamp(0.0, 1.0),
            (0.55 + j(p.color[1])).clamp(0.0, 1.0),
            (0.62 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Tubeworm => Color::srgb(
            (0.45 + j(p.color[0])).clamp(0.0, 1.0),
            (0.18 + j(p.color[1])).clamp(0.0, 1.0),
            (0.18 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Stalactite => Color::srgb(
            (0.48 + j(p.color[0])).clamp(0.0, 1.0),
            (0.42 + j(p.color[1])).clamp(0.0, 1.0),
            (0.37 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::SlimeMold => Color::srgb(0.55, 0.62, 0.20),
        PlantSpecies::IcePlant => Color::srgb(0.78, 0.92, 0.96),
        PlantSpecies::Saltbush => Color::srgb(0.85, 0.85, 0.78),
        PlantSpecies::CoralPolyp => Color::srgb(0.92, 0.55, 0.62),
    }
}

/// Bud (food blob) color for a species.
fn species_bud_color(species: PlantSpecies, p: &crate::genome::PlantPhenotype) -> Color {
    let j = |v: f32| (v - 0.5) * 0.06;
    match species {
        PlantSpecies::Kelp => Color::srgb(
            (0.55 + j(p.color[0])).clamp(0.0, 1.0),
            (0.25 + j(p.color[1])).clamp(0.0, 1.0),
            (0.15 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Glowfern => Color::srgb(0.82, 0.95, 1.00),
        PlantSpecies::Tubeworm => Color::srgb(1.00, 0.55, 0.35),
        PlantSpecies::Stalactite => Color::srgb(0.6, 0.9, 1.0),
        PlantSpecies::SlimeMold => Color::srgb(0.70, 0.85, 0.30),
        PlantSpecies::IcePlant => Color::srgb(0.90, 0.96, 1.00),
        PlantSpecies::Saltbush => Color::srgb(0.95, 0.95, 0.90),
        PlantSpecies::CoralPolyp => Color::srgb(1.00, 0.70, 0.78),
    }
}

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
        app.add_systems(
            OnEnter(AppState::InGame),
            spawn_plants.after(crate::world::init_world),
        )
        .add_systems(
            FixedUpdate,
            (
                grow_stalactites,
                grow_l_systems,
                continuous_budding,
                despawn_depleted_buds,
                bud_growth_system,
                plant_spore_reproduction,
            )
                .run_if(sim_active),
        )
        .add_systems(Update, sway_stems);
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
                let end =
                    pos + Vec2::new(segment_length * angle.cos(), segment_length * angle.sin());
                let thickness = (base_thickness / (depth as f32).max(1.0)).max(1.0);
                segments.push(LSystemSegment {
                    start: pos,
                    end,
                    angle,
                    thickness,
                    depth,
                });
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

pub fn build_fan_l_system(phenotype: &crate::genome::PlantPhenotype, start_pos: Vec2) -> LSystem {
    let iterations = phenotype.max_depth.clamp(3, 5);
    let angle_deg = 22.0 + phenotype.branch_spread * 14.0;
    let angle_rad = angle_deg.to_radians();
    let seg_len = phenotype.segment_length * 0.65;

    let axiom = "A";
    let rules: &[(char, &str)] = &[('A', "F[+A][-A]")];
    let expanded = expand_l_system(axiom, rules, iterations);
    let segments = interpret_l_system(
        &expanded,
        start_pos,
        std::f32::consts::FRAC_PI_2,
        seg_len,
        angle_rad,
        phenotype.base_thickness,
    );

    LSystem {
        segments,
        spawned_count: 0,
    }
}

/// Biome-driven plant spawning.
///
/// For every biome, gathers the tiles flagged `BIOME_PLANT_ZONE` and spawns
/// up to `MAX_PLANTS_PER_BIOME` plants — picking species randomly from
/// `biome.plants()` with `biome.plant_density()` probability per zone tile.
fn spawn_plants(
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    food_textures: Res<FoodTextures>,
    loaded: Res<crate::save::LoadedFromSave>,
) {
    if loaded.0 {
        return;
    }
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;

    let mut rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0xB10E_C0DE);
    let margin = 3usize.min(w.min(h) / 2);

    // Group plant-zone tiles by biome.
    use std::collections::HashMap;
    let mut tiles_by_biome: HashMap<crate::biomes::Biome, Vec<(usize, usize)>> = HashMap::new();
    for y in margin..h.saturating_sub(margin) {
        for x in margin..w.saturating_sub(margin) {
            let t = grid.tile(x, y);
            if t.terrain_flags & crate::world::flags::BIOME_PLANT_ZONE != 0 {
                tiles_by_biome.entry(t.biome).or_default().push((x, y));
            }
        }
    }

    // Deterministic biome iteration order.
    let mut biomes_sorted: Vec<crate::biomes::Biome> = tiles_by_biome.keys().copied().collect();
    biomes_sorted.sort_by_key(|b| *b as i32);

    for biome in biomes_sorted {
        let mut tiles = tiles_by_biome.remove(&biome).unwrap_or_default();
        let species_pool = biome.plants();
        if species_pool.is_empty() || tiles.is_empty() {
            continue;
        }
        // Shuffle for varied positions.
        for i in (1..tiles.len()).rev() {
            let j = rng.random_range(0..=i);
            tiles.swap(i, j);
        }
        let target =
            ((tiles.len() as f32 * biome.plant_density()) as usize).min(MAX_PLANTS_PER_BIOME);

        for (idx, (tx, ty)) in tiles.iter().enumerate() {
            if idx >= target {
                break;
            }
            let species = species_pool[rng.random_range(0..species_pool.len())];
            let pos = Vec2::new(
                (*tx as f32 + 0.5) * tile_w - half_w,
                half_h - (*ty as f32 + 0.5) * tile_h,
            );
            spawn_plant(
                &mut commands,
                species,
                pos,
                tile_w,
                tile_h,
                &mut rng,
                &food_textures.plant,
            );
        }
    }
}

/// Dispatch plant spawning to the right style helper.
fn spawn_plant(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut StdRng,
    plant_texture: &Handle<Image>,
) {
    match plant_style(species) {
        PlantStyle::Kelp => {
            spawn_kelp_style(commands, species, pos, tile_w, tile_h, rng, plant_texture)
        }
        PlantStyle::Stalactite => spawn_stalactite_style(commands, pos, tile_w, tile_h, rng),
        PlantStyle::Static => spawn_static_style(commands, species, pos, tile_w, tile_h, rng),
    }
}

/// Spawn an L-system kelp-style plant (Kelp, Glowfern, Tubeworm).
fn spawn_kelp_style(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut StdRng,
    plant_texture: &Handle<Image>,
) {
    let genome = PlantGenome::from_rng(rng);
    let phenotype = genome.decode();
    let p = &phenotype;

    let interval = p.bud_interval * 1.5;
    let max_buds = (p.max_stems / 6).clamp(2, 8);
    let mut timer = BudTimer::new(interval * 0.6, interval, max_buds);
    timer.next_interval = rng.random_range(interval * 0.6..=interval);
    timer.elapsed = rng.random_range(0.0..timer.next_interval);

    let root = commands
        .spawn((
            Plant,
            species,
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_depth: p.max_depth,
                current_depth: 0,
                max_stems: p.max_stems,
                stem_count: 1,
            },
            crate::components::PlantGenome(genome.clone()),
            crate::components::PlantPhenotype(phenotype.clone()),
            timer,
            DespawnOnExit(AppState::InGame),
        ))
        .id();

    // Visual base block at the root (90% of a tile).
    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(species, p);
    commands.spawn((
        PlantBase,
        Sprite {
            color: stem_color,
            custom_size: Some(base_size),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55)),
        DespawnOnExit(AppState::InGame),
    ));

    // Kelp-style plants grow via an L-system.
    let lsys = build_fan_l_system(p, pos);
    commands.entity(root).insert(lsys);

    // Initial food bud at the root.
    let bud_color = species_bud_color(species, p);
    let bud_size = p.base_thickness + 10.0;
    let bud_entity = commands
        .spawn((
            FoodBud {
                remaining: p.bud_energy_min,
                max_energy: p.bud_energy_max,
                base_size: bud_size,
                is_meat: false,
                growth_rate: p.bud_growth_rate,
            },
            Position(pos),
            Sprite {
                image: plant_texture.clone(),
                color: bud_color,
                custom_size: Some(Vec2::splat(bud_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6)),
            DespawnOnExit(AppState::InGame),
        ))
        .id();
    if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
        commands
            .entity(bud_entity)
            .insert(make_food_cluster(p.bud_energy_max, bud_size));
    }
}

/// Spawn a downward-growing stalactite (FossilCave / AbyssalPlain).
fn spawn_stalactite_style(
    commands: &mut Commands,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut StdRng,
) {
    let genome = PlantGenome::from_rng(rng);
    let phenotype = genome.decode();
    let p = &phenotype;

    let interval = p.bud_interval * 2.0;
    let max_buds = (p.max_stems / 3).clamp(2, 5);
    let mut timer = BudTimer::new(interval * 0.7, interval, max_buds);
    timer.next_interval = rng.random_range(interval * 0.7..=interval);
    timer.elapsed = rng.random_range(0.0..timer.next_interval);

    commands.spawn((
        Plant,
        PlantSpecies::Stalactite,
        Position(pos),
        PlantGrowth {
            age: 0.0,
            max_depth: p.max_depth,
            current_depth: 0,
            max_stems: p.max_stems.min(12),
            stem_count: 0,
        },
        crate::components::PlantGenome(genome.clone()),
        crate::components::PlantPhenotype(phenotype.clone()),
        timer,
        DespawnOnExit(AppState::InGame),
    ));

    // Visual base block at the root.
    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(PlantSpecies::Stalactite, p);
    commands.spawn((
        PlantBase,
        Sprite {
            color: stem_color,
            custom_size: Some(base_size),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55)),
        DespawnOnExit(AppState::InGame),
    ));
}

/// Spawn a small static plant (CoralPolyp, IcePlant, SlimeMold, Saltbush).
fn spawn_static_style(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut StdRng,
) {
    let genome = PlantGenome::from_rng(rng);
    let phenotype = genome.decode();
    let p = &phenotype;

    let mut timer = BudTimer::new(3.0, 7.0, 3);
    timer.next_interval = rng.random_range(3.0..=7.0);
    timer.elapsed = rng.random_range(0.0..timer.next_interval);

    let stem_color = species_stem_color(species, p);
    let (size_w, size_h) = match species {
        PlantSpecies::CoralPolyp => (tile_w * 0.85, tile_h * 0.55),
        PlantSpecies::SlimeMold => (tile_w * 0.95, tile_h * 0.40),
        PlantSpecies::IcePlant => (tile_w * 0.70, tile_h * 0.55),
        PlantSpecies::Saltbush => (tile_w * 0.65, tile_h * 0.45),
        _ => (tile_w * 0.95, tile_h * 0.45),
    };

    commands.spawn((
        Plant,
        species,
        Position(pos),
        PlantGrowth {
            age: 0.0,
            max_depth: 0,
            current_depth: 0,
            max_stems: 0,
            stem_count: 0,
        },
        crate::components::PlantGenome(genome.clone()),
        crate::components::PlantPhenotype(phenotype.clone()),
        timer,
        Sprite {
            color: stem_color,
            custom_size: Some(Vec2::new(size_w, size_h)),
            ..default()
        },
        Transform::from_translation(pos.extend(0.52)),
        DespawnOnExit(AppState::InGame),
    ));
}

/// Stalactites grow straight down from their root, getting thinner every 2 segments.
fn grow_stalactites(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    food_textures: Res<FoodTextures>,
    mut timings: ResMut<SystemTimings>,
    mut plant_query: Query<(
        Entity,
        &mut PlantGrowth,
        &Position,
        &PlantSpecies,
        &PlantPhenotype,
    )>,
    stem_query: Query<(Entity, &StemSegment, &Position)>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (plant_entity, mut growth, root_pos, species, phenotype) in plant_query.iter_mut() {
        if *species != PlantSpecies::Stalactite {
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
            for (_, _, stem_pos) in stem_query.iter() {
                if stem_pos.0.y < lowest_pos.y {
                    lowest_pos = stem_pos.0;
                }
            }

            // Downward angle, straight.
            let angle = -std::f32::consts::FRAC_PI_2;
            let length = p.segment_length * 0.8;

            // Thinner every 2 blocks: base thickness, minus 0.8 per pair.
            let thickness =
                (p.base_thickness * 1.3 - ((depth as f32 - 1.0) / 2.0).floor() * 0.8).max(1.5);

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
                    length,
                    angle,
                    depth: growth.current_depth,
                },
                Position(end_pos),
                Sprite {
                    color: stem_color,
                    custom_size: Some(Vec2::new(thickness, length * 1.4)),
                    ..default()
                },
                Transform::from_translation(end_pos.extend(0.5))
                    .with_rotation(Quat::from_rotation_z(angle - std::f32::consts::FRAC_PI_2)),
                DespawnOnExit(AppState::InGame),
            ));

            // Spawn a small glow food bud at the tip.
            let glow_bud_size = thickness + 4.0;
            let glow_bud_entity = commands
                .spawn((
                    FoodBud {
                        remaining: p.bud_energy_min,
                        max_energy: p.bud_energy_max,
                        base_size: glow_bud_size,
                        is_meat: false,
                        growth_rate: p.bud_growth_rate,
                    },
                    Position(end_pos),
                    Sprite {
                        image: food_textures.plant.clone(),
                        color: Color::srgb(0.6, 0.9, 1.0),
                        custom_size: Some(Vec2::splat(glow_bud_size)),
                        ..default()
                    },
                    Transform::from_translation(end_pos.extend(0.6)),
                    DespawnOnExit(AppState::InGame),
                ))
                .id();
            if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
                commands
                    .entity(glow_bud_entity)
                    .insert(make_food_cluster(p.bud_energy_max, glow_bud_size));
            }

            growth.stem_count += 1;
        }
    }
    timings.record("plant_grow_stalactites", _start.elapsed());
}

/// Spawn pre-computed L-system segments as ECS entities over time.
fn grow_l_systems(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    mut timings: ResMut<SystemTimings>,
    mut plant_query: Query<(
        Entity,
        &mut PlantGrowth,
        &mut LSystem,
        &PlantSpecies,
        &PlantPhenotype,
    )>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    for (plant_entity, mut growth, mut lsys, species, phenotype) in plant_query.iter_mut() {
        if plant_style(*species) != PlantStyle::Kelp {
            continue;
        }
        growth.age += dt;

        if lsys.spawned_count >= lsys.segments.len() {
            continue;
        }

        let batch_size = (phenotype.0.growth_rate * 1.0).ceil().max(1.0) as usize;
        let end = (lsys.spawned_count + batch_size).min(lsys.segments.len());
        let stem_color = species_stem_color(*species, &phenotype.0);

        let mut i = lsys.spawned_count;
        while i < end {
            let seg = &lsys.segments[i];
            // Stop growth if the next segment would enter solid ground or air.
            let (tx, ty) = grid.world_to_tile(seg.end, world_width, world_height);
            let kind = grid.tile(tx, ty).kind;
            if kind.is_solid() || kind == TileKind::Air {
                i += 1;
                continue;
            }
            let length = seg.start.distance(seg.end);
            commands.spawn((
                StemSegment {
                    plant: plant_entity,
                    length,
                    angle: seg.angle,
                    depth: seg.depth,
                },
                Position(seg.end),
                Sprite {
                    color: stem_color,
                    custom_size: Some(Vec2::new(seg.thickness, length * 1.4)),
                    ..default()
                },
                Transform::from_translation(seg.end.extend(0.5)).with_rotation(
                    Quat::from_rotation_z(seg.angle - std::f32::consts::FRAC_PI_2),
                ),
                DespawnOnExit(AppState::InGame),
            ));
            i += 1;
        }

        lsys.spawned_count = i;
        growth.stem_count = lsys.spawned_count;
    }
    timings.record("plant_grow_l_systems", _start.elapsed());
}

fn despawn_depleted_buds(
    mut commands: Commands,
    mut timings: ResMut<SystemTimings>,
    query: Query<(Entity, &FoodBud)>,
) {
    let _start = std::time::Instant::now();
    for (entity, bud) in query.iter() {
        if bud.remaining <= 0.0 && bud.growth_rate == 0.0 {
            commands.entity(entity).try_despawn();
        }
    }
    timings.record("plant_despawn_buds", _start.elapsed());
}

/// Grow food buds every frame based on their growth_rate.
/// This is decoupled from the spawn timer so buds regrow smoothly.
fn bud_growth_system(
    time: Res<Time>,
    sim_speed: Res<SimSpeed>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<&mut FoodBud>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    for mut bud in query.iter_mut() {
        if bud.growth_rate > 0.0 && bud.remaining < bud.max_energy {
            bud.remaining = (bud.remaining + bud.growth_rate * dt).min(bud.max_energy);
        }
    }
    timings.record("plant_bud_growth", _start.elapsed());
}

/// Continuously spawn new food buds on all stems of mature plants.
/// Kelp gets regular red buds; stalactites get glow buds + nutrient drip.
fn continuous_budding(
    time: Res<Time>,
    mut commands: Commands,
    sim_speed: Res<SimSpeed>,
    settings: Res<Settings>,
    food_textures: Res<FoodTextures>,
    mut grid: ResMut<WorldGrid>,
    mut stats: ResMut<SimStats>,
    mut log: ResMut<SimLog>,
    mut timings: ResMut<SystemTimings>,
    mut plant_query: Query<
        (
            Entity,
            &mut BudTimer,
            &PlantSpecies,
            &PlantPhenotype,
            &Position,
        ),
        With<Plant>,
    >,
    stem_query: Query<(Entity, &StemSegment, &Position)>,
    bud_query: Query<(Entity, &FoodBud, &Position)>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    // Collect all bud positions once for distance checks.
    let buds: Vec<(Entity, Vec2)> = bud_query.iter().map(|(e, _, pos)| (e, pos.0)).collect();

    for (plant_entity, mut timer, species, phenotype, _plant_pos) in plant_query.iter_mut() {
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

        // Static-style plants have no stems — buds spawn directly at the plant position.
        let stem_positions = if plant_stems.is_empty() {
            timer.roll_next(&mut rand::rngs::StdRng::seed_from_u64(
                plant_entity
                    .to_bits()
                    .wrapping_add(time.elapsed_secs() as u64),
            ));
            continue;
        } else {
            plant_stems
        };

        // Count active unconsumed buds near any stem of this plant.
        let mut active_bud_count = 0usize;
        for (_, bud_pos) in &buds {
            for stem_pos in &stem_positions {
                if bud_pos.distance(*stem_pos) < 14.0 {
                    active_bud_count += 1;
                    break;
                }
            }
        }

        if active_bud_count >= timer.max_active_buds {
            timer.roll_next(&mut rand::rngs::StdRng::seed_from_u64(
                plant_entity
                    .to_bits()
                    .wrapping_add(time.elapsed_secs() as u64),
            ));
            continue;
        }

        let mut rng = rand::rngs::StdRng::seed_from_u64(
            plant_entity
                .to_bits()
                .wrapping_add(timer.elapsed.to_bits() as u64),
        );
        let mut stem_positions = stem_positions.clone();
        for i in (1..stem_positions.len()).rev() {
            let k = rng.random_range(0..=i);
            stem_positions.swap(i, k);
        }

        let mut new_buds = 0usize;
        match species {
            PlantSpecies::Kelp | PlantSpecies::Glowfern | PlantSpecies::Tubeworm => {
                // Kelp-style plants leach nutrients into nearby water tiles.
                for stem_pos in &stem_positions {
                    let (tx, ty) = grid.world_to_tile(*stem_pos, world_width, world_height);
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let nx = (tx as i32 + dx).max(0) as usize;
                            let ny = (ty as i32 + dy).max(0) as usize;
                            if nx < grid.width && ny < grid.height {
                                let tile = grid.tile_mut(nx, ny);
                                if tile.kind.is_water() {
                                    tile.nutrients =
                                        (tile.nutrients + p.nutrient_drip * dt).min(1.0);
                                }
                            }
                        }
                    }
                }
                let bud_color = species_bud_color(*species, p);
                for stem_pos in &stem_positions {
                    let existing = buds
                        .iter()
                        .find(|(_, bud_pos)| bud_pos.distance(*stem_pos) < 10.0);
                    if existing.is_none() && active_bud_count < timer.max_active_buds {
                        // Spawn new bud at min energy.
                        let kelp_bud_size = p.base_thickness + 5.0;
                        let kelp_bud_entity = commands
                            .spawn((
                                FoodBud {
                                    remaining: p.bud_energy_min,
                                    max_energy: p.bud_energy_max,
                                    base_size: kelp_bud_size,
                                    is_meat: false,
                                    growth_rate: p.bud_growth_rate,
                                },
                                Position(*stem_pos),
                                Sprite {
                                    image: food_textures.plant.clone(),
                                    color: bud_color,
                                    custom_size: Some(Vec2::splat(kelp_bud_size)),
                                    ..default()
                                },
                                Transform::from_translation(stem_pos.extend(0.6)),
                                DespawnOnExit(AppState::InGame),
                            ))
                            .id();
                        if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
                            commands
                                .entity(kelp_bud_entity)
                                .insert(make_food_cluster(p.bud_energy_max, kelp_bud_size));
                        }
                        active_bud_count += 1;
                        new_buds += 1;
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
                                if tile.kind.is_water() {
                                    tile.nutrients =
                                        (tile.nutrients + p.nutrient_drip * dt).min(1.0);
                                }
                            }
                        }
                    }
                }
                // Spawn glowing buds on stems.
                for stem_pos in &stem_positions {
                    let existing = buds
                        .iter()
                        .find(|(_, bud_pos)| bud_pos.distance(*stem_pos) < 10.0);
                    if existing.is_none() && active_bud_count < timer.max_active_buds {
                        let stal_bud_size = p.base_thickness + 3.0;
                        let stal_bud_entity = commands
                            .spawn((
                                FoodBud {
                                    remaining: p.bud_energy_min,
                                    max_energy: p.bud_energy_max,
                                    base_size: stal_bud_size,
                                    is_meat: false,
                                    growth_rate: p.bud_growth_rate,
                                },
                                Position(*stem_pos),
                                Sprite {
                                    image: food_textures.plant.clone(),
                                    color: Color::srgb(0.6, 0.9, 1.0),
                                    custom_size: Some(Vec2::splat(stal_bud_size)),
                                    ..default()
                                },
                                Transform::from_translation(stem_pos.extend(0.6)),
                                DespawnOnExit(AppState::InGame),
                            ))
                            .id();
                        if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
                            commands
                                .entity(stal_bud_entity)
                                .insert(make_food_cluster(p.bud_energy_max, stal_bud_size));
                        }
                        active_bud_count += 1;
                        new_buds += 1;
                    }
                }
            }
            PlantSpecies::CoralPolyp
            | PlantSpecies::IcePlant
            | PlantSpecies::SlimeMold
            | PlantSpecies::Saltbush => {
                // Static-style plants spawn small static buds at their position.
                let bud_color = species_bud_color(*species, p);
                let bud_size = match species {
                    PlantSpecies::CoralPolyp => 9.0,
                    PlantSpecies::SlimeMold => 10.0,
                    _ => 8.0,
                };
                for stem_pos in &stem_positions {
                    let existing = buds
                        .iter()
                        .find(|(_, bud_pos)| bud_pos.distance(*stem_pos) < 10.0);
                    if existing.is_none() && active_bud_count < timer.max_active_buds {
                        commands.spawn((
                            FoodBud {
                                remaining: 15.0,
                                max_energy: 15.0,
                                base_size: bud_size,
                                is_meat: false,
                                growth_rate: 0.5,
                            },
                            Position(*stem_pos),
                            Sprite {
                                image: food_textures.plant.clone(),
                                color: bud_color,
                                custom_size: Some(Vec2::splat(bud_size)),
                                ..default()
                            },
                            Transform::from_translation(stem_pos.extend(0.6)),
                            DespawnOnExit(AppState::InGame),
                        ));
                        active_bud_count += 1;
                        new_buds += 1;
                    }
                }
            }
        }

        if new_buds > 0 {
            stats.buds_grown += new_buds as u64;
            log.push(
                stats.elapsed,
                &format!(
                    "BUDS: grew {} buds ({})",
                    new_buds,
                    match species {
                        PlantSpecies::Kelp => "kelp",
                        PlantSpecies::Stalactite => "stalactite",
                        PlantSpecies::CoralPolyp => "coral polyp",
                        PlantSpecies::Tubeworm => "tubeworm",
                        PlantSpecies::IcePlant => "ice plant",
                        PlantSpecies::SlimeMold => "slime mold",
                        PlantSpecies::Glowfern => "glowfern",
                        PlantSpecies::Saltbush => "saltbush",
                    }
                ),
            );
        }

        timer.roll_next(&mut rand::rngs::StdRng::seed_from_u64(
            plant_entity
                .to_bits()
                .wrapping_add(time.elapsed_secs() as u64),
        ));
    }
    timings.record("plant_continuous_budding", _start.elapsed());
}

/// Gentle underwater sway for all plant stems.
/// Instead of spinning each segment around its centre, we shift the tip
/// position in an arc and apply a small rotation so the plant bends as
/// one connected unit.
fn sway_stems(
    time: Res<Time>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<(&StemSegment, &Position, &mut Transform)>,
) {
    let _start = std::time::Instant::now();
    let t = time.elapsed_secs();
    for (stem, pos, mut transform) in query.iter_mut() {
        let phase = t * 1.2 + pos.0.x * 0.008;
        let sway = phase.sin();

        // Bend factor grows with depth — tips move more than bases.
        let depth_factor = stem.depth as f32 + 1.0;
        let bend = sway * 0.04 * depth_factor;

        // Shift position perpendicular to the stem for arc-like motion.
        let perp = Vec2::new(-stem.angle.sin(), stem.angle.cos());
        let offset = perp * bend * stem.length * 0.6;
        transform.translation.x = pos.0.x + offset.x;
        transform.translation.y = pos.0.y + offset.y;

        // Gentle rotation keeps segments aligned without obvious spinning.
        let base_angle = stem.angle - std::f32::consts::FRAC_PI_2;
        transform.rotation = Quat::from_rotation_z(base_angle + bend * 0.4);
    }
    timings.record("plant_sway", _start.elapsed());
}

/// Soft cap on simultaneous plant entities to keep spore reproduction bounded.
/// Above this count, no new offspring spawn until existing plants are removed.
pub const PLANT_POPULATION_CAP: usize = 600;
/// Mean expected seconds between spore attempts per plant (at 60 UPS the
/// per-tick probability is 1/(SPORE_MEAN_INTERVAL * 60)). Mature plants try
/// roughly every 30s; most attempts fail validity checks so realised spawning
/// is much rarer.
pub const SPORE_MEAN_INTERVAL: f32 = 30.0;
/// Spore offset in tiles from the parent.
const SPORE_MAX_DIST_TILES: i32 = 4;

/// Plant evolution MVP: each plant occasionally drops a mutated spore into a
/// nearby plant-zone tile, spawning a new plant of the same species with a
/// mutated genome. Plant populations co-evolve with creatures over time.
fn plant_spore_reproduction(
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    food_textures: Res<FoodTextures>,
    mut rng: ResMut<crate::sim::SimRng>,
    mut timings: ResMut<SystemTimings>,
    plant_query: Query<(
        &Position,
        &PlantSpecies,
        &crate::components::PlantGenome,
        &PlantGrowth,
    )>,
    existing_plants: Query<&Plant>,
) {
    let _start = std::time::Instant::now();
    let total = existing_plants.iter().count();
    if total >= PLANT_POPULATION_CAP {
        timings.record("plant_spore", _start.elapsed());
        return;
    }
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;

    // Per-tick spore probability per plant. Assumes 60 UPS.
    let per_tick_prob = 1.0 / (SPORE_MEAN_INTERVAL * 60.0);
    let mut budget = (PLANT_POPULATION_CAP - total).min(8);

    for (pos, species, parent_genome, growth) in plant_query.iter() {
        if budget == 0 {
            break;
        }
        // Only mature plants (some stem growth) reproduce. Static-style plants
        // have max_depth==0 and reproduce as soon as they exist.
        if growth.max_depth > 0 && growth.current_depth < 1 {
            continue;
        }
        if rng.0.random_range(0.0..1.0_f32) > per_tick_prob {
            continue;
        }

        // Pick a tile offset within +/- SPORE_MAX_DIST_TILES of the parent.
        let (px, py) = grid.world_to_tile(pos.0, world_width, world_height);
        let dx = rng
            .0
            .random_range(-SPORE_MAX_DIST_TILES..=SPORE_MAX_DIST_TILES);
        let dy = rng
            .0
            .random_range(-SPORE_MAX_DIST_TILES..=SPORE_MAX_DIST_TILES);
        let nx = px as i32 + dx;
        let ny = py as i32 + dy;
        if nx < 1 || ny < 1 || nx >= w as i32 - 1 || ny >= h as i32 - 1 {
            continue;
        }
        let (nxu, nyu) = (nx as usize, ny as usize);
        let tile = grid.tile(nxu, nyu);
        if tile.terrain_flags & crate::world::flags::BIOME_PLANT_ZONE == 0 {
            continue;
        }
        // Only allow the spore to take if the destination biome's plant pool
        // includes the parent species.
        if !tile.biome.plants().contains(species) {
            continue;
        }

        let child_pos = Vec2::new(
            (nxu as f32 + 0.5) * tile_w - half_w,
            half_h - (nyu as f32 + 0.5) * tile_h,
        );

        // Mutate the parent genome and respawn the same plant style at the child position.
        let child_genome = parent_genome.0.mutate(&mut rng.0, 8.0, 0.35);
        // Reuse the existing spawn pathway by constructing a temporary StdRng
        // seeded from the SimRng's stream so all spawn-time randomness stays
        // deterministic and isolated.
        let mut child_rng = StdRng::seed_from_u64(rng.0.random::<u64>());
        spawn_plant_with_genome(
            &mut commands,
            *species,
            child_pos,
            tile_w,
            tile_h,
            &mut child_rng,
            &food_textures.plant,
            child_genome,
        );
        budget -= 1;
    }
    timings.record("plant_spore", _start.elapsed());
}

/// Like `spawn_plant` but uses an externally supplied (mutated) genome rather
/// than rolling a fresh one. Used by `plant_spore_reproduction`.
fn spawn_plant_with_genome(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut StdRng,
    plant_texture: &Handle<Image>,
    genome: PlantGenome,
) {
    match plant_style(species) {
        PlantStyle::Kelp => spawn_kelp_style_with_genome(
            commands,
            species,
            pos,
            tile_w,
            tile_h,
            rng,
            plant_texture,
            genome,
        ),
        PlantStyle::Stalactite => {
            spawn_stalactite_style_with_genome(commands, pos, tile_w, tile_h, rng, genome)
        }
        PlantStyle::Static => {
            spawn_static_style_with_genome(commands, species, pos, tile_w, tile_h, rng, genome)
        }
    }
}

fn spawn_kelp_style_with_genome(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut StdRng,
    plant_texture: &Handle<Image>,
    genome: PlantGenome,
) {
    let phenotype = genome.decode();
    let p = &phenotype;
    let interval = p.bud_interval * 1.5;
    let max_buds = (p.max_stems / 6).clamp(2, 8);
    let mut timer = BudTimer::new(interval * 0.6, interval, max_buds);
    timer.next_interval = rng.random_range(interval * 0.6..=interval);
    timer.elapsed = rng.random_range(0.0..timer.next_interval);

    let root = commands
        .spawn((
            Plant,
            species,
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_depth: p.max_depth,
                current_depth: 0,
                max_stems: p.max_stems,
                stem_count: 1,
            },
            crate::components::PlantGenome(genome.clone()),
            crate::components::PlantPhenotype(phenotype.clone()),
            timer,
            DespawnOnExit(AppState::InGame),
        ))
        .id();

    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(species, p);
    commands.spawn((
        PlantBase,
        Sprite {
            color: stem_color,
            custom_size: Some(base_size),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55)),
        DespawnOnExit(AppState::InGame),
    ));

    let lsys = build_fan_l_system(p, pos);
    commands.entity(root).insert(lsys);

    let bud_color = species_bud_color(species, p);
    let bud_size = p.base_thickness + 10.0;
    let bud_entity = commands
        .spawn((
            FoodBud {
                remaining: p.bud_energy_min,
                max_energy: p.bud_energy_max,
                base_size: bud_size,
                is_meat: false,
                growth_rate: p.bud_growth_rate,
            },
            Position(pos),
            Sprite {
                image: plant_texture.clone(),
                color: bud_color,
                custom_size: Some(Vec2::splat(bud_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6)),
            DespawnOnExit(AppState::InGame),
        ))
        .id();
    if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
        commands
            .entity(bud_entity)
            .insert(make_food_cluster(p.bud_energy_max, bud_size));
    }
}

fn spawn_stalactite_style_with_genome(
    commands: &mut Commands,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut StdRng,
    genome: PlantGenome,
) {
    let phenotype = genome.decode();
    let p = &phenotype;
    let interval = p.bud_interval * 2.0;
    let max_buds = (p.max_stems / 3).clamp(2, 5);
    let mut timer = BudTimer::new(interval * 0.7, interval, max_buds);
    timer.next_interval = rng.random_range(interval * 0.7..=interval);
    timer.elapsed = rng.random_range(0.0..timer.next_interval);

    commands.spawn((
        Plant,
        PlantSpecies::Stalactite,
        Position(pos),
        PlantGrowth {
            age: 0.0,
            max_depth: p.max_depth,
            current_depth: 0,
            max_stems: p.max_stems.min(12),
            stem_count: 0,
        },
        crate::components::PlantGenome(genome.clone()),
        crate::components::PlantPhenotype(phenotype.clone()),
        timer,
        DespawnOnExit(AppState::InGame),
    ));

    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(PlantSpecies::Stalactite, p);
    commands.spawn((
        PlantBase,
        Sprite {
            color: stem_color,
            custom_size: Some(base_size),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55)),
        DespawnOnExit(AppState::InGame),
    ));
}

fn spawn_static_style_with_genome(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut StdRng,
    genome: PlantGenome,
) {
    let phenotype = genome.decode();
    let p = &phenotype;
    let mut timer = BudTimer::new(3.0, 7.0, 3);
    timer.next_interval = rng.random_range(3.0..=7.0);
    timer.elapsed = rng.random_range(0.0..timer.next_interval);

    let stem_color = species_stem_color(species, p);
    let (size_w, size_h) = match species {
        PlantSpecies::CoralPolyp => (tile_w * 0.85, tile_h * 0.55),
        PlantSpecies::SlimeMold => (tile_w * 0.95, tile_h * 0.40),
        PlantSpecies::IcePlant => (tile_w * 0.70, tile_h * 0.55),
        PlantSpecies::Saltbush => (tile_w * 0.65, tile_h * 0.45),
        _ => (tile_w * 0.95, tile_h * 0.45),
    };

    commands.spawn((
        Plant,
        species,
        Position(pos),
        PlantGrowth {
            age: 0.0,
            max_depth: 0,
            current_depth: 0,
            max_stems: 0,
            stem_count: 0,
        },
        crate::components::PlantGenome(genome.clone()),
        crate::components::PlantPhenotype(phenotype.clone()),
        timer,
        Sprite {
            color: stem_color,
            custom_size: Some(Vec2::new(size_w, size_h)),
            ..default()
        },
        Transform::from_translation(pos.extend(0.52)),
        DespawnOnExit(AppState::InGame),
    ));
}
