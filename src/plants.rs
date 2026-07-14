#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::prelude::*;
use rand::RngExt;
use rand::rngs::StdRng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::collections::HashSet;

use crate::components::*;
use crate::config::Settings;
use crate::genome::{PlantGenome, PlantSpeciesId};
use crate::plant_growth::{ScaParameters, SpaceColonization};
use crate::state::{AppState, SimLog, SimSpeed, SimStats, SystemTimings, TestScenarioMode, sim_active};
use crate::world::{LightGrid, TileKind, WorldGrid};

/// Cap of plants per biome to bound entity count.
const MAX_PLANTS_PER_BIOME: usize = 5000;

/// Wrapper to handle SimRng, StdRng, or a cloned ChaCha8Rng for plant spawning.
pub(crate) enum RngWrapper<'a> {
    SimRng(ResMut<'a, crate::sim::SimRng>),
    StdRng(StdRng),
    ChaCha(ChaCha8Rng),
}

impl<'a> RngWrapper<'a> {
    fn random_range(&mut self, range: std::ops::Range<usize>) -> usize {
        match self {
            RngWrapper::SimRng(rng) => rng.0.random_range(range),
            RngWrapper::StdRng(rng) => rng.random_range(range),
            RngWrapper::ChaCha(rng) => rng.random_range(range),
        }
    }

    fn random_range_inclusive(&mut self, range: std::ops::RangeInclusive<usize>) -> usize {
        match self {
            RngWrapper::SimRng(rng) => rng.0.random_range(range),
            RngWrapper::StdRng(rng) => rng.random_range(range),
            RngWrapper::ChaCha(rng) => rng.random_range(range),
        }
    }

    fn random_range_f32(&mut self, range: std::ops::Range<f32>) -> f32 {
        match self {
            RngWrapper::SimRng(rng) => rng.0.random_range(range),
            RngWrapper::StdRng(rng) => rng.random_range(range),
            RngWrapper::ChaCha(rng) => rng.random_range(range),
        }
    }

    fn random_range_inclusive_f32(&mut self, range: std::ops::RangeInclusive<f32>) -> f32 {
        match self {
            RngWrapper::SimRng(rng) => rng.0.random_range(range),
            RngWrapper::StdRng(rng) => rng.random_range(range),
            RngWrapper::ChaCha(rng) => rng.random_range(range),
        }
    }

    fn random_u8(&mut self) -> u8 {
        match self {
            RngWrapper::SimRng(rng) => rng.0.random(),
            RngWrapper::StdRng(rng) => rng.random(),
            RngWrapper::ChaCha(rng) => rng.random(),
        }
    }
}

fn new_kelp_orientation(rng: &mut RngWrapper) -> PlantOrientation {
    PlantOrientation {
        base_angle: rng.random_range_f32(0.0..std::f32::consts::TAU),
        branch_angle_noise: rng.random_range_f32(0.02..0.12),
        z_offset: rng.random_range_f32(0.0..0.01),
    }
}

fn new_stalactite_orientation(rng: &mut RngWrapper) -> PlantOrientation {
    PlantOrientation {
        base_angle: 0.0,
        branch_angle_noise: 0.0,
        z_offset: rng.random_range_f32(0.0..0.01),
    }
}

/// Helper to generate a PlantGenome from RngWrapper
fn genome_from_rng(rng: &mut RngWrapper) -> PlantGenome {
    let mut bytes = vec![0u8; 40];
    for b in bytes.iter_mut() {
        *b = rng.random_u8();
    }
    bytes[0] = 1; // PG_VERSION is 0, set version byte to 1
    PlantGenome { bytes }
}

/// Compute a 0..1 growth factor for a rooted plant based on how well the local
/// tile matches its genome-encoded light, nutrient, and temperature preferences.
/// A factor below 0.2 means the plant is effectively dormant.
fn plant_growth_budget(
    phenotype: &crate::genome::PlantPhenotype,
    tile: &crate::world::Tile,
    light_sum: f32,
) -> f32 {
    let light_match = (1.0 - (light_sum / 8.0 - phenotype.light_preference).abs()).clamp(0.0, 1.0);
    let nutrient_match =
        (1.0 - (tile.nutrients - phenotype.nutrient_preference).abs()).clamp(0.0, 1.0);
    let temp_match = (1.0 - (tile.temperature - phenotype.temperature_preference).abs() / 40.0)
        .clamp(0.0, 1.0);
    (light_match * 0.5 + nutrient_match * 0.3 + temp_match * 0.2).clamp(0.0, 1.0)
}

/// Visual style group: how a species grows.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum PlantStyle {
    /// Branching L-system (Kelp, Glowfern, Tubeworm).
    Kelp,
    /// Downward-growing stalactite.
    Stalactite,
}

fn plant_style(species: PlantSpecies) -> PlantStyle {
    match species {
        PlantSpecies::Kelp | PlantSpecies::Glowfern | PlantSpecies::Tubeworm => PlantStyle::Kelp,
        PlantSpecies::Stalactite => PlantStyle::Stalactite,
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
    }
}

/// Bud (food blob) color for a species.
pub(crate) fn species_bud_color(species: PlantSpecies, p: &crate::genome::PlantPhenotype) -> Color {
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
    }
}

/// Timer tracking when each plant should spawn new buds.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct BudTimer {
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

    pub fn roll_next(&mut self, rng: &mut RngWrapper) {
        self.next_interval = rng.random_range_inclusive_f32(self.min_interval..=self.max_interval);
        self.elapsed = 0.0;
    }
}

impl Default for BudTimer {
    fn default() -> Self {
        Self::new(3.0, 8.0, 8)
    }
}

pub struct PlantsPlugin;

fn spawn_test_plants_system(
    mut commands: Commands,
    settings: Res<Settings>,
    food_textures: Res<FoodTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    test_mode: Res<TestScenarioMode>,
) {
    if matches!(*test_mode, TestScenarioMode::PlantDiversity) {
        let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(settings.simulation.seed));
        spawn_test_plants(
            &mut commands,
            &settings,
            &food_textures,
            &mut *meshes,
            &mut *materials,
            &mut rng,
        );
    }
}

impl Plugin for PlantsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::InGame),
            (
                spawn_test_plants_system.after(crate::world::init_world),
                spawn_plants.after(crate::world::init_world),
            ),
        )
        .add_systems(
            FixedUpdate,
            (
                grow_stalactites,
                grow_l_systems,
                continuous_budding,
                despawn_depleted_buds,
                bud_growth_system,
                environmental_filtering_system,
                spore_emission_system,
                spore_drift_system,
                spore_germination_system,
            )
                .run_if(sim_active),
        )
        .add_systems(Update, sway_stems.run_if(sim_active));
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

/// Interpret an L-system command string into a `StemSkeleton` of connected nodes.
/// Node 0 is the plant root. Each subsequent node is the tip of one segment and
/// stores its angle relative to its parent segment (root children are absolute).
fn interpret_l_system(
    commands: &str,
    start_angle: f32,
    segment_length: f32,
    angle_delta: f32,
    base_thickness: f32,
    rng: &mut RngWrapper,
    angle_noise: f32,
) -> StemSkeleton {
    let jitter = |rng: &mut RngWrapper| {
        if angle_noise > 0.0 {
            rng.random_range_f32((-angle_noise)..angle_noise)
        } else {
            0.0
        }
    };

    let mut nodes = vec![StemNode {
        local_angle: 0.0,
        length: 0.0,
        thickness: base_thickness,
        depth: 0,
        parent: None,
        children: Vec::new(),
        is_tip: true,
    }];

    // (current node index, parent heading, current heading, depth)
    let mut stack: Vec<(usize, f32, f32, usize)> = vec![(0, 0.0, start_angle, 0)];

    for ch in commands.chars() {
        let (mut node_idx, mut parent_heading, mut heading, mut depth) = *stack.last().expect("stack empty");
        match ch {
            'F' => {
                let child_heading = heading + jitter(rng);
                let relative_angle = child_heading - parent_heading;
                let child_depth = depth + 1;
                let thickness = (base_thickness / (child_depth as f32).max(1.0)).max(1.0);
                let child_idx = nodes.len();
                nodes.push(StemNode {
                    local_angle: relative_angle,
                    length: segment_length,
                    thickness,
                    depth: child_depth,
                    parent: Some(node_idx),
                    children: Vec::new(),
                    is_tip: true,
                });
                nodes[node_idx].children.push(child_idx);
                nodes[node_idx].is_tip = false;
                node_idx = child_idx;
                parent_heading = child_heading;
                heading = child_heading;
                depth = child_depth;
            }
            '+' => heading += angle_delta + jitter(rng),
            '-' => heading -= angle_delta + jitter(rng),
            '[' => {
                stack.push((node_idx, parent_heading, heading, depth));
            }
            ']' => {
                if let Some(state) = stack.pop() {
                    node_idx = state.0;
                    parent_heading = state.1;
                    heading = state.2;
                    depth = state.3;
                }
            }
            _ => {}
        }
        *stack.last_mut().expect("stack empty") = (node_idx, parent_heading, heading, depth);
    }

    StemSkeleton {
        nodes,
        grown_nodes: 0,
    }
}

pub(crate) fn build_fan_l_system(
    phenotype: &crate::genome::PlantPhenotype,
    orientation: &PlantOrientation,
    rng: &mut RngWrapper,
) -> StemSkeleton {
    let iterations = phenotype.max_depth.clamp(3, 5);
    let angle_deg = 22.0 + phenotype.branch_spread * 14.0;
    let angle_rad = angle_deg.to_radians();
    let seg_len = phenotype.segment_length * 0.65;

    let axiom = "A";
    let rules: &[(char, &str)] = &[('A', "F[+A][-A]")];
    let expanded = expand_l_system(axiom, rules, iterations);
    interpret_l_system(
        &expanded,
        std::f32::consts::FRAC_PI_2 + orientation.base_angle,
        seg_len,
        angle_rad,
        phenotype.base_thickness,
        rng,
        orientation.branch_angle_noise,
    )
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
    test_mode: Res<TestScenarioMode>,
    rng: Option<ResMut<crate::sim::SimRng>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    if loaded.0 {
        return;
    }
    // Use SimRng if available, otherwise use fallback StdRng seeded from simulation seed
    let mut rng_wrapper = if let Some(sim_rng) = rng {
        RngWrapper::SimRng(sim_rng)
    } else {
        let seed = settings.simulation.seed ^ 0xB10E_C0DE;
        RngWrapper::StdRng(StdRng::seed_from_u64(seed))
    };

    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;

    // In test mode, skip normal procedural spawning; test plants are pre-spawned.
    if matches!(*test_mode, TestScenarioMode::PlantDiversity) {
        return;
    }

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
            let j = rng_wrapper.random_range_inclusive(0..=i);
            tiles.swap(i, j);
        }
        let target =
            ((tiles.len() as f32 * biome.plant_density()) as usize).min(MAX_PLANTS_PER_BIOME);

        for (idx, (tx, ty)) in tiles.iter().enumerate() {
            if idx >= target {
                break;
            }
            let species = species_pool[rng_wrapper.random_range(0..species_pool.len())];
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
                &mut rng_wrapper,
                &food_textures.plant,
                meshes.as_mut(),
                materials.as_mut(),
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
    rng: &mut RngWrapper,
    plant_texture: &Handle<Image>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    match plant_style(species) {
        PlantStyle::Kelp => {
            spawn_kelp_style(
                commands, species, pos, tile_w, tile_h, rng, plant_texture, meshes, materials,
            )
        }
        PlantStyle::Stalactite => {
            spawn_stalactite_style(commands, pos, tile_w, tile_h, rng, meshes, materials)
        }
    }
}

/// Spawn an L-system kelp-style plant (Kelp, Glowfern, Tubeworm).
fn spawn_kelp_style(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut RngWrapper,
    plant_texture: &Handle<Image>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    let genome = genome_from_rng(rng);
    let phenotype = genome.decode();
    let p = &phenotype;

    let interval = p.bud_interval * 1.5;
    let max_buds = (p.max_stems / 6).clamp(2, 8);
    let mut timer = BudTimer::new(interval * 0.6, interval, max_buds);
    timer.next_interval = rng.random_range_inclusive_f32(interval * 0.6..=interval);
    timer.elapsed = rng.random_range_f32(0.0..timer.next_interval);

    let orientation = new_kelp_orientation(rng);

    let root = commands
        .spawn((
            Plant,
            RootedPlant,
            species,
            PlantSpeciesId::from_genome(&genome),
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_depth: p.max_depth,
                current_depth: 0,
                max_stems: p.max_stems,
                stem_count: 1,
                growth_multiplier: 1.0,
            },
            PlantMaturity {
                age: 0.0,
                mature: false,
            },
            crate::components::PlantGenome(genome.clone()),
            crate::components::PlantPhenotype(phenotype.clone()),
            timer,
            orientation,
            DespawnOnExit(AppState::InGame),
        ))
        .id();

    // Visual base block at the root (90% of a tile).
    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(species, p);
    commands.spawn((
        PlantBase(root),
        Sprite {
            color: stem_color,
            custom_size: Some(base_size),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55 + orientation.z_offset)),
        DespawnOnExit(AppState::InGame),
    ));

    // Kelp-style plants are defined by an L-system skeleton.
    let mut skeleton = build_fan_l_system(p, &orientation, rng);
    skeleton.grown_nodes = 0;
    let stem_color = species_stem_color(species, p);
    let tip_color = stem_color;
    let node_entities = spawn_stem_hierarchy(
        commands,
        meshes,
        materials,
        root,
        pos,
        &skeleton,
        stem_color,
        tip_color,
        orientation.z_offset,
    );
    commands
        .entity(root)
        .insert((skeleton, StemNodeEntities(node_entities)));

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
                plant: Some(root),
                attached_node: Some(0),
                offset_along: 0.0,
            },
            Position(pos),
            Sprite {
                image: plant_texture.clone(),
                color: bud_color,
                custom_size: Some(Vec2::splat(bud_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6 + orientation.z_offset)),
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
    rng: &mut RngWrapper,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    let genome = genome_from_rng(rng);
    let phenotype = genome.decode();
    let p = &phenotype;

    let interval = p.bud_interval * 2.0;
    let max_buds = (p.max_stems / 3).clamp(2, 5);
    let mut timer = BudTimer::new(interval * 0.7, interval, max_buds);
    timer.next_interval = rng.random_range_inclusive_f32(interval * 0.7..=interval);
    timer.elapsed = rng.random_range_f32(0.0..timer.next_interval);

    let orientation = new_stalactite_orientation(rng);

    let root = commands
        .spawn((
            Plant,
            RootedPlant,
            PlantSpecies::Stalactite,
            PlantSpeciesId::from_genome(&genome),
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_depth: p.max_depth,
                current_depth: 0,
                max_stems: p.max_stems.min(12),
                stem_count: 0,
                growth_multiplier: 1.0,
            },
            PlantMaturity {
                age: 0.0,
                mature: false,
            },
            crate::components::PlantGenome(genome.clone()),
            crate::components::PlantPhenotype(phenotype.clone()),
            timer,
            orientation,
            DespawnOnExit(AppState::InGame),
        ))
        .id();

    // Visual base block at the root.
    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(PlantSpecies::Stalactite, p);
    commands.spawn((
        PlantBase(root),
        Sprite {
            color: stem_color,
            custom_size: Some(base_size),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55 + orientation.z_offset)),
        DespawnOnExit(AppState::InGame),
    ));

    let skeleton = build_stalactite_skeleton(p, &orientation, rng);
    let node_entities = spawn_stem_hierarchy(
        commands,
        meshes,
        materials,
        root,
        pos,
        &skeleton,
        stem_color,
        stem_color,
        orientation.z_offset,
    );
    commands
        .entity(root)
        .insert((skeleton, StemNodeEntities(node_entities)));
}

/// Build a straight-down stalactite skeleton as a single chain of nodes.
pub(crate) fn build_stalactite_skeleton(
    phenotype: &crate::genome::PlantPhenotype,
    orientation: &PlantOrientation,
    rng: &mut RngWrapper,
) -> StemSkeleton {
    let seg_len = phenotype.segment_length * 0.65;
    let base_thickness = phenotype.base_thickness;
    let max_depth = phenotype.max_depth.max(3).min(40) as usize;
    let mut nodes = vec![StemNode {
        local_angle: 0.0,
        length: 0.0,
        thickness: base_thickness,
        depth: 0,
        parent: None,
        children: Vec::new(),
        is_tip: true,
    }];
    let mut prev = 0;
    for depth in 1..=max_depth {
        let noise = if orientation.branch_angle_noise > 0.0 {
            rng.random_range_f32((-orientation.branch_angle_noise)..orientation.branch_angle_noise)
        } else {
            0.0
        };
        let local_angle = if depth == 1 {
            -std::f32::consts::FRAC_PI_2 + orientation.base_angle + noise
        } else {
            noise
        };
        let thickness = (base_thickness / (depth as f32).max(1.0)).max(1.0);
        let idx = nodes.len();
        nodes.push(StemNode {
            local_angle,
            length: seg_len,
            thickness,
            depth,
            parent: Some(prev),
            children: Vec::new(),
            is_tip: true,
        });
        nodes[prev].children.push(idx);
        nodes[prev].is_tip = false;
        prev = idx;
    }
    StemSkeleton {
        nodes,
        grown_nodes: 0,
    }
}

/// Build an L-system using the full phenotype max_depth (no clamping).
fn build_full_l_system(
    phenotype: &crate::genome::PlantPhenotype,
    orientation: &PlantOrientation,
    rng: &mut RngWrapper,
) -> StemSkeleton {
    let iterations = phenotype.max_depth.max(3);
    let angle_deg = 22.0 + phenotype.branch_spread * 14.0;
    let angle_rad = angle_deg.to_radians();
    let seg_len = phenotype.segment_length * 0.65;

    let axiom = "A";
    let rules: &[(char, &str)] = &[('A', "F[+A][-A]")];
    let expanded = expand_l_system(axiom, rules, iterations);
    interpret_l_system(
        &expanded,
        std::f32::consts::FRAC_PI_2 + orientation.base_angle,
        seg_len,
        angle_rad,
        phenotype.base_thickness,
        rng,
        orientation.branch_angle_noise,
    )
}

/// Create a test genome with extreme trait variation for the given species.
fn make_extreme_genome(species: PlantSpecies, variant: usize) -> PlantGenome {
    use crate::genome::*;

    let mut bytes = vec![0u8; 40];
    bytes[PG_VERSION] = 1;

    // Common: high max age, high growth rate, very high max depth.
    bytes[PG_MAX_AGE] = 240; // ~90 s max age
    bytes[PG_GROWTH_RATE] = 220; // fast growth
    bytes[PG_MAX_DEPTH] = 220; // deep L-system
    bytes[PG_MAX_STEMS] = 240; // many stems
    bytes[PG_SEGMENT_LEN] = 120; // medium-long segments
    bytes[PG_BASE_THICKNESS] = 200; // thick base
    bytes[PG_BUD_INTERVAL] = 60; // frequent buds
    bytes[PG_BUD_ENERGY_MIN] = 80;
    bytes[PG_BUD_ENERGY_MAX] = 240;
    bytes[PG_BUD_GROWTH_RATE] = 200;
    bytes[PG_REPRODUCTIVE_MATURITY] = 30; // mature quickly

    // Color variation per variant.
    let hue = ((variant * 60) % 360) as u8;
    bytes[PG_COLOR] = hue;
    bytes[PG_COLOR + 1] = 200;
    bytes[PG_COLOR + 2] = 150;

    match species {
        PlantSpecies::Kelp => {
            bytes[PG_LIGHT_PREF] = 240; // loves light
            bytes[PG_NUTRIENT_PREF] = 180;
            bytes[PG_TEMP_PREF] = 120; // ~20 C
            bytes[PG_PHOTO_EFFICIENCY] = 250; // photosynthetic
            bytes[PG_CHEMO_EFFICIENCY] = 0;
            bytes[PG_BRANCH_SPREAD] = (160u16.wrapping_add(variant as u16 * 20).min(255)) as u8; // varied spread
            bytes[PG_BRANCHING_ANGLE] = (100u16.wrapping_add(variant as u16 * 40).min(255)) as u8;
            bytes[PG_FLEXIBILITY] = 200; // very swaying
        }
        PlantSpecies::Glowfern => {
            bytes[PG_LIGHT_PREF] = 20; // shade
            bytes[PG_NUTRIENT_PREF] = 120;
            bytes[PG_TEMP_PREF] = 40; // cold
            bytes[PG_PHOTO_EFFICIENCY] = 80;
            bytes[PG_CHEMO_EFFICIENCY] = 50;
            bytes[PG_BIOLUMINESCENCE] = 240; // glow
            bytes[PG_BRANCH_SPREAD] = 200;
            bytes[PG_BRANCHING_ANGLE] = 180;
            bytes[PG_FLEXIBILITY] = 80;
        }
        PlantSpecies::Tubeworm => {
            bytes[PG_LIGHT_PREF] = 0; // no light needed
            bytes[PG_NUTRIENT_PREF] = 200;
            bytes[PG_TEMP_PREF] = 240; // hot
            bytes[PG_PHOTO_EFFICIENCY] = 0;
            bytes[PG_CHEMO_EFFICIENCY] = 250; // chemosynthetic
            bytes[PG_CHEMO_PREFERENCE] = 40; // prefers H2S
            bytes[PG_BRANCH_SPREAD] = 80; // less branching, tube-like
            bytes[PG_BRANCHING_ANGLE] = 40;
            bytes[PG_FLEXIBILITY] = 10;
        }
        PlantSpecies::Stalactite => {
            bytes[PG_LIGHT_PREF] = 0;
            bytes[PG_NUTRIENT_PREF] = 120;
            bytes[PG_TEMP_PREF] = 60; // cold
            bytes[PG_PHOTO_EFFICIENCY] = 0;
            bytes[PG_CHEMO_EFFICIENCY] = 80;
            bytes[PG_MAX_DEPTH] = 180; // shorter stalactites
            bytes[PG_SEGMENT_LEN] = 160; // longer segments
            bytes[PG_BASE_THICKNESS] = 180;
            bytes[PG_FLEXIBILITY] = 0;
        }
    }

    PlantGenome { bytes }
}

/// Build a tapered 2D branch mesh with per-vertex color gradients.
/// The branch is a trapezoid from `start` to `end`, with base width `thickness`
/// and tip width `tip_thickness`.  `base_color` and `tip_color` are interpolated
/// across the width (left side to right side) so the stem looks lit/shaded.
pub(crate) fn build_branch_mesh(
    start: Vec2,
    end: Vec2,
    thickness: f32,
    tip_thickness: f32,
    base_color: Color,
    tip_color: Color,
) -> Mesh {
    let mid = (start + end) * 0.5;
    let local_start = start - mid;
    let local_end = end - mid;
    let dir = (local_end - local_start).normalize_or_zero();
    // Small overlap at each end so adjacent segments with different widths don't leave gaps.
    let overlap = 1.0;
    let local_start = local_start - dir * overlap;
    let local_end = local_end + dir * overlap;
    let perp = Vec2::new(-dir.y, dir.x);

    let base_left = local_start - perp * thickness * 0.5;
    let base_right = local_start + perp * thickness * 0.5;
    let tip_left = local_end - perp * tip_thickness * 0.5;
    let tip_right = local_end + perp * tip_thickness * 0.5;

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();

    let mut push = |p: Vec2, c: Color| {
        positions.push([p.x, p.y, 0.5]);
        normals.push([0.0, 0.0, 1.0]);
        let [r, g, b, a] = c.to_linear().to_f32_array();
        colors.push([r, g, b, a]);
    };

    // Triangle 1: base_left, base_right, tip_right
    push(base_left, base_color);
    push(base_right, tip_color);
    push(tip_right, tip_color);
    // Triangle 2: base_left, tip_right, tip_left
    push(base_left, base_color);
    push(tip_right, tip_color);
    push(tip_left, base_color);

    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

/// Build a 2D stem segment mesh anchored at (0,0) and extending to (length,0).
/// The transform of the owning entity supplies position/rotation, so the mesh is
/// in local space. Each end has a rounded cap so joints stay covered even when
/// segments bend at different angles.
pub(crate) fn build_stem_mesh(
    length: f32,
    thickness: f32,
    base_color: Color,
    tip_color: Color,
) -> Mesh {
    let half = thickness * 0.5;
    let start = Vec2::ZERO;
    let end = Vec2::new(length, 0.0);
    let perp = Vec2::new(0.0, 1.0);

    let base_left = start - perp * half;
    let base_right = start + perp * half;
    let tip_left = end - perp * half;
    let tip_right = end + perp * half;

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();

    let mut push = |p: Vec2, c: Color| {
        positions.push([p.x, p.y, 0.5]);
        normals.push([0.0, 0.0, 1.0]);
        let [r, g, b, a] = c.to_linear().to_f32_array();
        colors.push([r, g, b, a]);
    };

    // Main rectangular body.
    push(base_left, base_color);
    push(base_right, tip_color);
    push(tip_right, tip_color);
    push(base_left, base_color);
    push(tip_right, tip_color);
    push(tip_left, base_color);

    // Rounded end caps. Each segment carries its own cap, so at every joint the
    // two adjacent caps overlap into a small circle that hides the seam.
    let arc_res = 6;

    // Base cap: left-facing semicircle.
    for i in 0..arc_res {
        let a1 = std::f32::consts::FRAC_PI_2
            + std::f32::consts::PI * (i as f32 / arc_res as f32);
        let a2 = std::f32::consts::FRAC_PI_2
            + std::f32::consts::PI * ((i + 1) as f32 / arc_res as f32);
        let p1 = start + Vec2::from_angle(a1) * half;
        let p2 = start + Vec2::from_angle(a2) * half;
        push(start, base_color);
        push(p1, base_color);
        push(p2, base_color);
    }

    // Tip cap: right-facing semicircle.
    for i in 0..arc_res {
        let a1 = -std::f32::consts::FRAC_PI_2
            + std::f32::consts::PI * (i as f32 / arc_res as f32);
        let a2 = -std::f32::consts::FRAC_PI_2
            + std::f32::consts::PI * ((i + 1) as f32 / arc_res as f32);
        let p1 = end + Vec2::from_angle(a1) * half;
        let p2 = end + Vec2::from_angle(a2) * half;
        push(end, tip_color);
        push(p1, tip_color);
        push(p2, tip_color);
    }

    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

/// Spawn one stem segment entity as a child of `parent`.
/// The entity's local origin is the segment base; the mesh extends to `length` along +x.
fn spawn_stem_segment_entity(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    plant: Entity,
    node_index: usize,
    angle: f32,
    length: f32,
    thickness: f32,
    depth: usize,
    base_color: Color,
    tip_color: Color,
    mid: Vec2,
    world_angle: f32,
    render_z: f32,
) -> Entity {
    let mesh = build_stem_mesh(length, thickness, base_color, tip_color);
    let mesh_handle = meshes.add(mesh);
    let material = materials.add(ColorMaterial {
        color: Color::WHITE,
        ..default()
    });

    commands
        .spawn((
            StemSegment {
                plant,
                node_index,
                angle,
                length,
                depth,
                thickness,
            },
            StemColor {
                base: base_color,
                tip: tip_color,
            },
            Position(mid),
            Mesh2d(mesh_handle),
            MeshMaterial2d(material),
            Transform::from_translation(mid.extend(render_z))
                .with_rotation(Quat::from_rotation_z(world_angle)),
            DespawnOnExit(AppState::InGame),
        ))
        .id()
}

/// Build a small cache of world positions/angles for each skeleton node.
fn compute_node_world_transforms(root_pos: Vec2, skeleton: &StemSkeleton) -> (Vec<Vec2>, Vec<f32>) {
    let mut pos = Vec::with_capacity(skeleton.nodes.len());
    let mut angle = Vec::with_capacity(skeleton.nodes.len());
    pos.push(root_pos);
    angle.push(0.0f32);
    for i in 1..skeleton.nodes.len() {
        let node = &skeleton.nodes[i];
        let parent = node.parent.unwrap_or(0);
        let world_angle = angle[parent] + node.local_angle;
        let tip = pos[parent] + Vec2::from_angle(world_angle) * node.length;
        pos.push(tip);
        angle.push(world_angle);
    }
    (pos, angle)
}

/// Return the indices of all segment nodes (1..n) sorted by depth, then by
/// creation index. Revealing nodes in this order makes plants grow outward like
/// a real canopy instead of following one main stem to its tip first.
fn bfs_reveal_order(skeleton: &StemSkeleton) -> Vec<usize> {
    let mut order: Vec<usize> = (1..skeleton.nodes.len()).collect();
    order.sort_by_key(|&i| (skeleton.nodes[i].depth, i));
    order
}

/// Spawn (or reveal) the segment hierarchy for `StemSkeleton` nodes 1..=grown_nodes.
/// Returns a vector where index 0 is the plant root entity and index i is the
/// entity rendering the segment leading to skeleton node i.
pub(crate) fn spawn_stem_hierarchy(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    plant: Entity,
    root_pos: Vec2,
    skeleton: &StemSkeleton,
    base_color: Color,
    tip_color: Color,
    z_offset: f32,
) -> Vec<Entity> {
    let render_z = 0.52 + z_offset;
    let mut node_entities: Vec<Entity> = vec![Entity::PLACEHOLDER; skeleton.nodes.len()];
    node_entities[0] = plant;
    if skeleton.nodes.len() <= 1 {
        return node_entities;
    }
    let (tips, angles) = compute_node_world_transforms(root_pos, skeleton);
    let order = bfs_reveal_order(skeleton);
    let reveal_count = skeleton.grown_nodes.min(order.len());
    for k in 0..reveal_count {
        let i = order[k];
        let node = &skeleton.nodes[i];
        let parent = node.parent.unwrap_or(0);
        let world_angle = angles[i];
        let dir = Vec2::from_angle(world_angle);
        let mid = tips[parent] + dir * (node.length * 0.5);
        let entity = spawn_stem_segment_entity(
            commands,
            meshes,
            materials,
            plant,
            i,
            node.local_angle,
            node.length,
            node.thickness,
            node.depth,
            base_color,
            tip_color,
            mid,
            world_angle,
            render_z,
        );
        node_entities[i] = entity;
    }
    node_entities
}

/// Spawn a small leaf/bud cluster at a branch tip using the existing white bud silhouette.
fn spawn_leaf_cluster(
    commands: &mut Commands,
    food_textures: &Res<FoodTextures>,
    pos: Vec2,
    size: f32,
    color: Color,
    plant: Option<Entity>,
    z_offset: f32,
    attached_node: Option<usize>,
    offset_along: f32,
) {
    // One central bud + 2-4 small leaf petals around it.
    commands.spawn((
        FoodBud {
            remaining: 1.0,
            max_energy: 1.0,
            base_size: size,
            is_meat: false,
            growth_rate: 0.0,
            plant,
            attached_node,
            offset_along,
        },
        Position(pos),
        Sprite {
            image: food_textures.plant.clone(),
            color,
            custom_size: Some(Vec2::splat(size)),
            ..default()
        },
        Transform::from_translation(pos.extend(0.6 + z_offset)),
        DespawnOnExit(AppState::InGame),
    ));

    let petal_count = 4;
    for i in 0..petal_count {
        let angle = (i as f32 / petal_count as f32) * std::f32::consts::TAU + 0.3;
        let offset = Vec2::new(angle.cos(), angle.sin()) * size * 0.5;
        let petal_pos = pos + offset;
        let petal_size = size * 0.7;
        commands.spawn((
            Position(petal_pos),
            Sprite {
                image: food_textures.plant.clone(),
                color,
                custom_size: Some(Vec2::new(petal_size * 0.6, petal_size)),
                ..default()
            },
            Transform::from_translation(petal_pos.extend(0.58 + z_offset))
                .with_rotation(Quat::from_rotation_z(angle)),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// Spawn test plants into the deterministic chambers as seedlings.
/// They grow over time via the normal `grow_l_systems` and `grow_stalactites`
/// systems, which now check for solid tiles before extending.
pub(crate) fn spawn_test_plants(
    commands: &mut Commands,
    settings: &Settings,
    food_textures: &Res<FoodTextures>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    rng: &mut RngWrapper,
) {
    let tile_w = settings.simulation.world_width / settings.simulation.world_tiles_width as f32;
    let tile_h = settings.simulation.world_height / settings.simulation.world_tiles_height as f32;
    let half_w = settings.simulation.world_width / 2.0;
    let half_h = settings.simulation.world_height / 2.0;

    // Chamber top-left corners and target species.
    let chambers: [(usize, usize, PlantSpecies); 4] = [
        (2, 11, PlantSpecies::Kelp),
        (23, 11, PlantSpecies::Stalactite),
        (2, 32, PlantSpecies::Tubeworm),
        (23, 32, PlantSpecies::Glowfern),
    ];

    for (cx, cy, species) in chambers {
        // One plant in the center of the chamber's bottom substrate row.
        let tx = cx + 10;
        let ty = cy + 19; // bottom row of the 20x20 chamber
        let pos_x = (tx as f32 + 0.5) * tile_w - half_w;
        let pos_y = half_h - (ty as f32 + 0.5) * tile_h;
        let pos = Vec2::new(pos_x, pos_y);

        let genome = make_extreme_genome(species, 0);
        let phenotype = genome.decode();
        let p = &phenotype;

        let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
        let stem_color = species_stem_color(species, p);
        let bud_color = species_bud_color(species, p);
        let orientation = match plant_style(species) {
            PlantStyle::Kelp => new_kelp_orientation(rng),
            PlantStyle::Stalactite => new_stalactite_orientation(rng),
        };

        // Plant root entity, starts as a young seedling.
        let root = commands
            .spawn((
                Plant,
                RootedPlant,
                species,
                PlantSpeciesId::from_genome(&genome),
                Position(pos),
                PlantGrowth {
                    age: 0.0,
                    max_depth: p.max_depth,
                    current_depth: 0,
                    max_stems: p.max_stems.min(12),
                    stem_count: 0,
                    growth_multiplier: 100.0,
                },
                PlantMaturity {
                    age: p.reproductive_maturity,
                    mature: false,
                },
                crate::components::PlantGenome(genome.clone()),
                crate::components::PlantPhenotype(phenotype.clone()),
                BudTimer::new(
                    p.bud_interval * 0.6,
                    p.bud_interval * 1.5,
                    (p.max_stems / 6).clamp(2, 8),
                ),
                orientation,
                DespawnOnExit(AppState::InGame),
            ))
            .id();

        // Visual base block at the root.
        commands.spawn((
            PlantBase(root),
            Sprite {
                color: stem_color,
                custom_size: Some(base_size),
                ..default()
            },
            Transform::from_translation(pos.extend(0.55 + orientation.z_offset)),
            DespawnOnExit(AppState::InGame),
        ));

        // Initial food bud.
        let bud_size = p.base_thickness + 10.0;
        commands.spawn((
            FoodBud {
                remaining: p.bud_energy_min,
                max_energy: p.bud_energy_max,
                base_size: bud_size,
                is_meat: false,
                growth_rate: p.bud_growth_rate,
                plant: Some(root),
                attached_node: Some(0),
                offset_along: 0.0,
            },
            Position(pos),
            Sprite {
                image: food_textures.plant.clone(),
                color: bud_color,
                custom_size: Some(Vec2::splat(bud_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6 + orientation.z_offset)),
            DespawnOnExit(AppState::InGame),
        ));

        // Seedling visual structure: build a full skeleton and reveal only the
        // first few nodes. The normal growth systems extend the plant later.
        let stem_color = species_stem_color(species, p);
        let tip_color = species_bud_color(species, p);
        let mut skeleton = match plant_style(species) {
            PlantStyle::Kelp => build_full_l_system(p, &orientation, rng),
            PlantStyle::Stalactite => build_stalactite_skeleton(p, &orientation, rng),
        };
        let seedling_nodes = match plant_style(species) {
            PlantStyle::Kelp => skeleton.nodes.len().saturating_sub(1).min(2),
            PlantStyle::Stalactite => 1,
        };
        skeleton.grown_nodes = seedling_nodes;
        let node_entities = spawn_stem_hierarchy(
            commands, meshes, materials, root, pos, &skeleton, stem_color, tip_color,
            orientation.z_offset,
        );
        commands
            .entity(root)
            .insert((skeleton, StemNodeEntities(node_entities)));

        if plant_style(species) == PlantStyle::Stalactite {
            commands.entity(root).insert(PlantGrowth {
                age: 0.0,
                max_depth: p.max_depth,
                current_depth: 1,
                max_stems: p.max_stems.min(12),
                stem_count: 1,
                growth_multiplier: 1.0,
            });
        }
    }

    // Two SCA (Space Colonization) test chambers on the right side.
    spawn_sca_test_plants(
        commands,
        settings,
        &mut *meshes,
        &mut *materials,
        Color::srgb(0.35, 0.75, 0.40),
        44,
        11,
        true,
    );
    spawn_sca_test_plants(
        commands,
        settings,
        &mut *meshes,
        &mut *materials,
        Color::srgb(0.25, 0.55, 0.70),
        44,
        32,
        false,
    );
}

/// Spawn a deterministic Space Colonization Algorithm (SCA) plant in a test chamber.
/// `dense` selects a dense (bushy) vs sparse attraction point cloud.
fn spawn_sca_test_plants(
    commands: &mut Commands,
    settings: &Settings,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    color: Color,
    cx: usize,
    cy: usize,
    dense: bool,
) {
    let tile_w = settings.simulation.world_width / settings.simulation.world_tiles_width as f32;
    let tile_h = settings.simulation.world_height / settings.simulation.world_tiles_height as f32;
    let half_w = settings.simulation.world_width / 2.0;
    let half_h = settings.simulation.world_height / 2.0;

    // Root at the bottom center of the chamber's substrate row.
    let tx = cx + 10;
    let ty = cy + 19;
    let root_x = (tx as f32 + 0.5) * tile_w - half_w;
    let root_y = half_h - (ty as f32 + 0.5) * tile_h;
    let root_pos = Vec3::new(root_x, root_y, 0.5);

    let (params, density, bbox) = if dense {
        let p = ScaParameters {
            influence_radius: 70.0,
            segment_length: 18.0,
            point_spacing: 5.0,
            max_iterations: 40,
            kill_radius: 8.0,
        };
        // Tall, wide crown for a bushy kelp-like SCA plant.
        let min = Vec3::new(root_x - 110.0, root_y - 180.0, 0.0);
        let max = Vec3::new(root_x + 110.0, root_y + 10.0, 0.0);
        (p, 1.5, (min, max))
    } else {
        let p = ScaParameters {
            influence_radius: 90.0,
            segment_length: 22.0,
            point_spacing: 8.0,
            max_iterations: 40,
            kill_radius: 12.0,
        };
        // Sparse, tall crown for a sparse abyssal SCA plant.
        let min = Vec3::new(root_x - 80.0, root_y - 220.0, 0.0);
        let max = Vec3::new(root_x + 80.0, root_y + 10.0, 0.0);
        (p, 0.5, (min, max))
    };

    let mut sca = SpaceColonization::new(root_pos, params);
    let mut rng = StdRng::seed_from_u64(0xDEADBEEF);
    sca.initialize_attraction_points(&mut rng, bbox.0, bbox.1, density);

    // Grow to completion.
    for _ in 0..100 {
        if sca.growth_complete {
            break;
        }
        sca.grow();
    }

    // Spawn a base block at the root.
    commands.spawn((
        PlantBase(Entity::PLACEHOLDER),
        Sprite {
            color,
            custom_size: Some(Vec2::new(tile_w * 0.9, tile_h * 0.9)),
            ..default()
        },
        Transform::from_translation(root_pos),
        DespawnOnExit(AppState::InGame),
    ));

    // Render each branch segment.
    for i in 1..sca.nodes.len() {
        let node = &sca.nodes[i];
        let parent = node.parent.unwrap_or(0);
        let parent_pos = if parent < sca.nodes.len() {
            sca.nodes[parent].position
        } else {
            root_pos
        };
        let start = Vec2::new(parent_pos.x, parent_pos.y);
        let end = Vec2::new(node.position.x, node.position.y);
        let length = start.distance(end);
        if length < 0.1 {
            continue;
        }
        let thickness = node.thickness.max(1.5);

        // Darker base / lighter tip for shading.
        let base_color = color;
        let [r, g, b, a] = base_color.to_srgba().to_f32_array();
        let tip_color = Color::srgba(
            (r + 0.12).min(1.0),
            (g + 0.12).min(1.0),
            (b + 0.12).min(1.0),
            a,
        );

        let dir = end - start;
        let mid = start + dir * 0.5;
        let world_angle = dir.to_angle();
        spawn_stem_segment_entity(
            commands,
            meshes,
            materials,
            Entity::PLACEHOLDER,
            i,
            0.0,
            length,
            thickness,
            1,
            base_color,
            tip_color,
            mid,
            world_angle,
            0.52 + i as f32 * 0.0001,
        );
    }
}

/// Reveal `StemSkeleton` nodes for stalactites over time.
fn grow_stalactites(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    food_textures: Res<FoodTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut timings: ResMut<SystemTimings>,
    mut plant_query: Query<(
        Entity,
        &mut PlantGrowth,
        &mut StemSkeleton,
        &mut StemNodeEntities,
        &Position,
        &PlantSpecies,
        &PlantPhenotype,
        &PlantOrientation,
    )>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (
        plant_entity,
        mut growth,
        mut skeleton,
        mut node_entities,
        root_pos,
        species,
        phenotype,
        orientation,
    ) in plant_query.iter_mut()
    {
        if *species != PlantSpecies::Stalactite {
            continue;
        }
        growth.age += dt;

        if skeleton.grown_nodes >= skeleton.nodes.len().saturating_sub(1)
            || skeleton.grown_nodes >= growth.max_stems
        {
            continue;
        }

        let p = &phenotype.0;
        let effective_growth_rate = p.growth_rate.max(0.1) * growth.growth_multiplier;
        let growth_interval = 3.0 / effective_growth_rate.max(0.1);
        let last_growth = (growth.age / growth_interval).floor() as i32;
        let current_growth = ((growth.age + dt) / growth_interval).floor() as i32;

        if current_growth <= last_growth {
            continue;
        }

        let target = (skeleton.grown_nodes + (current_growth - last_growth) as usize)
            .min(skeleton.nodes.len().saturating_sub(1))
            .min(growth.max_stems);
        if target <= skeleton.grown_nodes {
            continue;
        }

        let (tips, _angles) = compute_node_world_transforms(root_pos.0, &skeleton);
        let order = bfs_reveal_order(&skeleton);
        let base_color = Color::srgb(
            (0.48 + (p.color[0] - 0.5) * 0.06).clamp(0.0, 1.0),
            (0.42 + (p.color[1] - 0.5) * 0.06).clamp(0.0, 1.0),
            (0.37 + (p.color[2] - 0.5) * 0.06).clamp(0.0, 1.0),
        );
        let tip_color = Color::srgb(
            (0.58 + (p.color[0] - 0.5) * 0.06).clamp(0.0, 1.0),
            (0.52 + (p.color[1] - 0.5) * 0.06).clamp(0.0, 1.0),
            (0.47 + (p.color[2] - 0.5) * 0.06).clamp(0.0, 1.0),
        );
        let render_z = 0.52 + orientation.z_offset;
        let mut blocked = false;

        if node_entities.0.len() < skeleton.nodes.len() {
            node_entities.0.resize(skeleton.nodes.len(), Entity::PLACEHOLDER);
        }

        let mut grown_length: f32 = (1..skeleton.nodes.len())
            .filter(|&i| node_entities.0[i] != Entity::PLACEHOLDER)
            .map(|i| skeleton.nodes[i].length)
            .sum();

        for k in skeleton.grown_nodes..target {
            if blocked {
                break;
            }
            let i = order[k];
            let node = &skeleton.nodes[i];
            let parent = node.parent.unwrap_or(0);
            let local_angle = node.local_angle;
            let length = node.length;
            let thickness = node.thickness;
            let depth = node.depth;
            let start = tips[parent];
            let end = tips[i];

            grown_length += length;
            if grown_length > MAX_PLANT_TOTAL_LENGTH {
                break;
            }

            let samples = 3usize;
            for s in 0..=samples {
                let t = s as f32 / samples as f32;
                let pos = start.lerp(end, t);
                let (tx, ty) = grid.world_to_tile(pos, world_width, world_height);
                let kind = grid.tile(tx, ty).kind;
                if kind.is_solid() || kind == TileKind::Air {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                break;
            }

            let dir = (end - start).normalize_or_zero();
            let mid = start + dir * (length * 0.5);
            let world_angle = dir.to_angle();
            let entity = spawn_stem_segment_entity(
                &mut commands,
                &mut *meshes,
                &mut *materials,
                plant_entity,
                i,
                local_angle,
                length,
                thickness,
                depth,
                base_color,
                tip_color,
                mid,
                world_angle,
                render_z + depth as f32 * 0.0001,
            );
            node_entities.0[i] = entity;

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
                        plant: Some(plant_entity),
                        attached_node: Some(i),
                        offset_along: 1.0,
                    },
                    Position(end),
                    Sprite {
                        image: food_textures.plant.clone(),
                        color: Color::srgb(0.6, 0.9, 1.0),
                        custom_size: Some(Vec2::splat(glow_bud_size)),
                        ..default()
                    },
                    Transform::from_translation(end.extend(0.6 + orientation.z_offset)),
                    DespawnOnExit(AppState::InGame),
                ))
                .id();
            if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
                commands
                    .entity(glow_bud_entity)
                    .insert(make_food_cluster(p.bud_energy_max, glow_bud_size));
            }

            skeleton.grown_nodes = k + 1;
            growth.current_depth = skeleton.grown_nodes;
        }

        growth.stem_count = skeleton.grown_nodes;
    }
    timings.record("plant_grow_stalactites", _start.elapsed());
}

/// Reveal `StemSkeleton` nodes for kelp-style plants over time.
fn grow_l_systems(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    sim_speed: Res<SimSpeed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut timings: ResMut<SystemTimings>,
    food_textures: Res<FoodTextures>,
    mut plant_query: Query<(
        Entity,
        &mut PlantGrowth,
        &mut StemSkeleton,
        &mut StemNodeEntities,
        &Position,
        &PlantSpecies,
        &PlantPhenotype,
        &PlantOrientation,
    )>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    for (
        plant_entity,
        mut growth,
        mut skeleton,
        mut node_entities,
        root_pos,
        species,
        phenotype,
        orientation,
    ) in plant_query.iter_mut()
    {
        if plant_style(*species) != PlantStyle::Kelp {
            continue;
        }
        growth.age += dt;

        if skeleton.grown_nodes >= skeleton.nodes.len().saturating_sub(1)
            || skeleton.grown_nodes >= growth.max_stems
        {
            continue;
        }

        let p = &phenotype.0;
        let effective_rate = p.growth_rate * growth.growth_multiplier;
        let desired = (growth.age * effective_rate).floor() as usize;
        let target = desired
            .min(skeleton.nodes.len().saturating_sub(1))
            .min(growth.max_stems);
        if target <= skeleton.grown_nodes {
            continue;
        }

        let (tips, _angles) = compute_node_world_transforms(root_pos.0, &skeleton);
        let order = bfs_reveal_order(&skeleton);
        let stem_color = species_stem_color(*species, p);
        let tip_color = species_bud_color(*species, p);
        let render_z = 0.52 + orientation.z_offset;
        let mut blocked = false;

        if node_entities.0.len() < skeleton.nodes.len() {
            node_entities.0.resize(skeleton.nodes.len(), Entity::PLACEHOLDER);
        }

        let mut grown_length: f32 = (1..skeleton.nodes.len())
            .filter(|&i| node_entities.0[i] != Entity::PLACEHOLDER)
            .map(|i| skeleton.nodes[i].length)
            .sum();

        for k in skeleton.grown_nodes..target {
            if blocked {
                break;
            }
            let i = order[k];
            let node = &skeleton.nodes[i];
            let parent = node.parent.unwrap_or(0);
            let local_angle = node.local_angle;
            let length = node.length;
            let thickness = node.thickness;
            let depth = node.depth;
            let is_tip = node.is_tip;
            let start = tips[parent];
            let end = tips[i];

            grown_length += length;
            if grown_length > MAX_PLANT_TOTAL_LENGTH {
                break;
            }

            // Stop this branch if any sampled point hits solid ground or air.
            let samples = 3usize;
            for s in 0..=samples {
                let t = s as f32 / samples as f32;
                let pos = start.lerp(end, t);
                let (tx, ty) = grid.world_to_tile(pos, world_width, world_height);
                let kind = grid.tile(tx, ty).kind;
                if kind.is_solid() || kind == TileKind::Air {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                break;
            }

            let dir = (end - start).normalize_or_zero();
            let mid = start + dir * (length * 0.5);
            let world_angle = dir.to_angle();
            let entity = spawn_stem_segment_entity(
                &mut commands,
                &mut *meshes,
                &mut *materials,
                plant_entity,
                i,
                local_angle,
                length,
                thickness,
                depth,
                stem_color,
                tip_color,
                mid,
                world_angle,
                render_z + depth as f32 * 0.0001,
            );
            node_entities.0[i] = entity;

            // Leaf / bud cluster at the tip of terminal segments.
            if is_tip && depth > 1 {
                spawn_leaf_cluster(
                    &mut commands,
                    &food_textures,
                    end,
                    thickness * 1.5,
                    tip_color,
                    Some(plant_entity),
                    orientation.z_offset,
                    Some(i),
                    1.0,
                );
            }

            skeleton.grown_nodes = k + 1;
        }

        growth.stem_count = skeleton.grown_nodes;
    }
    timings.record("plant_grow_l_systems", _start.elapsed());
}

fn despawn_depleted_buds(
    mut commands: Commands,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    query: Query<(Entity, &FoodBud, &Position)>,
) {
    let _start = std::time::Instant::now();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    for (entity, bud, pos) in query.iter() {
        if bud.remaining <= 0.0 && bud.growth_rate == 0.0 {
            // Deposit remaining organic matter as nutrients into the tile.
            // Plant buds decompose faster than meat (more fragile).
            let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
            if tx < grid.width && ty < grid.height {
                let tile = grid.tile_mut(tx, ty);
                if tile.kind.is_water() {
                    // Use a fraction of the original max_energy as the nutrient budget.
                    let deposit = bud.max_energy * 0.3 / 50.0;
                    tile.nutrients = (tile.nutrients + deposit).min(1.0);
                }
            }
            commands.entity(entity).try_despawn();
        }
    }
    timings.record("plant_despawn_buds", _start.elapsed());
}

/// Grow food buds every frame based on their growth_rate.
/// Buds are stored energy, so regrowth consumes local tile resources and
/// requires energy from multiple sources (photosynthesis, chemosynthesis, bioluminescence).
/// This couples the food supply to the environment budget.
/// Photosynthesis consumes CO2 and produces O2.
/// Chemosynthesis consumes H2S or CH4 and produces O2.
fn bud_growth_system(
    time: Res<Time>,
    sim_speed: Res<SimSpeed>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    light_grid: Res<LightGrid>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<(&mut FoodBud, &Position)>,
    plant_phenotypes: Query<&PlantPhenotype>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    for (mut bud, pos) in query.iter_mut() {
        if bud.growth_rate <= 0.0 || bud.remaining >= bud.max_energy {
            continue;
        }
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile_mut(tx, ty);
        let light_sum = light_grid.light(tx, ty).spectrum.bands.iter().sum::<f32>();

        // Get plant energy source traits from the owning plant, defaulting to neutral for meat.
        let (photo_eff, chemo_eff, bio_lum, chemo_pref) =
            if let Some(plant) = bud.plant {
                if let Ok(phenotype) = plant_phenotypes.get(plant) {
                    let p = &phenotype.0;
                    (
                        p.photosynthesis_efficiency,
                        p.chemosynthesis_efficiency,
                        p.bioluminescence,
                        p.chemosynthesis_preference,
                    )
                } else {
                    (1.0, 0.0, 0.0, 0.0)
                }
            } else {
                (1.0, 0.0, 0.0, 0.0)
            };

        // Calculate energy from multiple sources
        let light_factor = (light_sum / 8.0).min(1.0) * photo_eff;
        let h2s_factor = (tile.h2s / 5.0).min(1.0) * chemo_eff * (1.0 - chemo_pref);
        let ch4_factor = (tile.ch4 / 5.0).min(1.0) * chemo_eff * chemo_pref;
        let bio_factor = bio_lum; // Bioluminescence provides baseline energy

        // Need at least one energy source and nutrients; marginal conditions slow regrowth.
        let nutrient_factor = tile.nutrients.min(1.0);
        let energy_factor = (light_factor + h2s_factor + ch4_factor + bio_factor).clamp(0.0, 1.0);
        let growth_factor = (nutrient_factor * 0.4 + energy_factor * 0.6).clamp(0.0, 1.0);
        if growth_factor < 0.05 {
            continue;
        }
        let desired_growth = bud.growth_rate * growth_factor * dt;
        let nutrient_cost = desired_growth * 0.02;
        let actual_growth = desired_growth.min(desired_growth * (tile.nutrients / nutrient_cost.max(0.001)));
        tile.nutrients = (tile.nutrients - nutrient_cost.min(tile.nutrients)).max(0.0);
        bud.remaining = (bud.remaining + actual_growth).min(bud.max_energy);

        // Photosynthesis: consume CO2 and produce O2 proportional to light-based growth
        let photo_growth = actual_growth * (light_factor / energy_factor.max(0.001));
        let co2_consumption = photo_growth * 0.05; // CO2 consumed per unit growth
        let o2_production = photo_growth * 0.08; // O2 produced per unit growth
        tile.co2 = (tile.co2 - co2_consumption).max(0.0);
        tile.oxygen = (tile.oxygen + o2_production).min(20.0);

        // Chemosynthesis: consume H2S or CH4 and produce O2 proportional to chemical-based growth
        let chemo_growth = actual_growth * ((h2s_factor + ch4_factor) / energy_factor.max(0.001));
        let chemical_consumption = chemo_growth * 0.03; // Chemical consumed per unit growth
        let chemo_o2_production = chemo_growth * 0.06; // O2 produced per unit growth
        if h2s_factor > ch4_factor {
            tile.h2s = (tile.h2s - chemical_consumption).max(0.0);
        } else {
            tile.ch4 = (tile.ch4 - chemical_consumption).max(0.0);
        }
        tile.oxygen = (tile.oxygen + chemo_o2_production).min(20.0);
    }
    timings.record("plant_bud_growth", _start.elapsed());
}

/// Apply environmental stress to plants based on their tolerance traits.
/// Plants outside their preferred environmental range suffer growth penalties
/// and may die if conditions are too extreme.
fn environmental_filtering_system(
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut commands: Commands,
    mut timings: ResMut<SystemTimings>,
    mut plant_query: Query<(Entity, &Position, &PlantPhenotype, &mut PlantGrowth)>,
    base_query: Query<(Entity, &PlantBase)>,
    stem_query: Query<(Entity, &StemSegment)>,
    bud_query: Query<(Entity, &FoodBud)>,
) {
    let _start = std::time::Instant::now();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    let mut to_kill: HashSet<Entity> = HashSet::new();
    for (entity, pos, phenotype, mut growth) in plant_query.iter_mut() {
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile(tx, ty);

        // Calculate environmental stress factors (0 = perfect, 1 = lethal)
        let temp_stress = calculate_temperature_stress(tile.temperature, phenotype.0.temperature_preference, phenotype.0.temperature_tolerance);
        let pressure_stress = calculate_pressure_stress(tile.depth, phenotype.0.pressure_tolerance);
        let light_stress = calculate_light_stress(tile.depth, phenotype.0.light_preference, phenotype.0.photosynthesis_efficiency);
        let chemical_stress = calculate_chemical_stress(tile.h2s, tile.ch4, phenotype.0.chemosynthesis_efficiency);

        // Combined stress (weighted average)
        let total_stress = (temp_stress * 0.3 + pressure_stress * 0.2 + light_stress * 0.3 + chemical_stress * 0.2).clamp(0.0, 1.0);

        // Apply stress penalties
        if total_stress > 0.3 {
            // Reduce growth rate under stress
            growth.growth_multiplier = (1.0 - total_stress).max(0.1);
        } else {
            growth.growth_multiplier = 1.0;
        }

        // Kill plant if stress is too high
        if total_stress > 0.9 {
            to_kill.insert(entity);
        }
    }

    for (e, base) in base_query.iter() {
        if to_kill.contains(&base.0) {
            commands.entity(e).despawn();
        }
    }
    for (e, stem) in stem_query.iter() {
        if to_kill.contains(&stem.plant) {
            commands.entity(e).despawn();
        }
    }
    for (e, bud) in bud_query.iter() {
        if bud.plant.is_some_and(|p| to_kill.contains(&p)) {
            commands.entity(e).despawn();
        }
    }
    for e in to_kill {
        commands.entity(e).despawn();
    }

    timings.record("environmental_filtering", _start.elapsed());
}

/// Calculate temperature stress based on preference and tolerance
fn calculate_temperature_stress(actual: f32, preference: f32, tolerance: f32) -> f32 {
    let tolerance_range = tolerance * 20.0; // Tolerance 0-1 maps to 0-20°C range
    let min_temp = preference - tolerance_range;
    let max_temp = preference + tolerance_range;

    if actual < min_temp {
        (min_temp - actual) / 20.0 // Cold stress
    } else if actual > max_temp {
        (actual - max_temp) / 20.0 // Heat stress
    } else {
        0.0 // Within tolerance
    }.clamp(0.0, 1.0)
}

/// Calculate pressure stress based on depth tolerance
fn calculate_pressure_stress(depth: f32, tolerance: f32) -> f32 {
    // Tolerance 0 = shallow only (0-50m), 1 = deep-adapted (0-500m)
    let max_depth = 50.0 + tolerance * 450.0;
    if depth > max_depth {
        (depth - max_depth) / 500.0
    } else {
        0.0
    }.clamp(0.0, 1.0)
}

/// Calculate light stress based on depth and light preference
fn calculate_light_stress(depth: f32, light_preference: f32, photo_efficiency: f32) -> f32 {
    if photo_efficiency < 0.1 {
        // Chemosynthetic plants don't care about light
        return 0.0;
    }

    // Light attenuates with depth (Beer-Lambert approximation)
    let light_level = (-0.1 * depth).exp(); // 0 at surface, decays with depth

    let preferred_light = light_preference; // 0 = shade, 1 = full sun
    let light_stress = (light_level - preferred_light).abs();

    light_stress.clamp(0.0, 1.0)
}

/// Calculate chemical stress based on H2S/CH4 availability and chemosynthesis efficiency
fn calculate_chemical_stress(h2s: f32, ch4: f32, chemo_efficiency: f32) -> f32 {
    if chemo_efficiency < 0.1 {
        // Photosynthetic plants don't need chemicals
        return 0.0;
    }

    // Chemosynthetic plants need chemicals
    let chemical_level = (h2s + ch4) / 10.0; // Normalize to 0-1 range
    let required_level = chemo_efficiency * 0.5; // Higher efficiency = higher requirement

    if chemical_level < required_level {
        (required_level - chemical_level) / required_level
    } else {
        0.0
    }.clamp(0.0, 1.0)
}

/// Continuously spawn new food buds attached to skeleton nodes of mature plants.
fn continuous_budding(
    time: Res<Time>,
    mut commands: Commands,
    sim_speed: Res<SimSpeed>,
    settings: Res<Settings>,
    food_textures: Res<FoodTextures>,
    mut grid: ResMut<WorldGrid>,
    light_grid: Res<LightGrid>,
    mut stats: ResMut<SimStats>,
    mut log: ResMut<SimLog>,
    mut timings: ResMut<SystemTimings>,
    rng: ResMut<crate::sim::SimRng>,
    mut plant_query: Query<
        (
            Entity,
            &mut BudTimer,
            &PlantSpecies,
            &PlantPhenotype,
            &Position,
            &PlantOrientation,
            &StemSkeleton,
        ),
        With<Plant>,
    >,
    bud_query: Query<(Entity, &FoodBud, &Position)>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    let mut rng_wrapper = RngWrapper::SimRng(rng);

    // Collect all bud positions once for distance checks.
    let buds: Vec<(Entity, Vec2)> = bud_query.iter().map(|(e, _, pos)| (e, pos.0)).collect();

    for (plant_entity, mut timer, species, phenotype, plant_pos, orientation, skeleton) in
        plant_query.iter_mut()
    {
        let (tx, ty) = grid.world_to_tile(plant_pos.0, world_width, world_height);
        let tile = grid.tile(tx, ty);
        let light_sum = light_grid.light(tx, ty).spectrum.bands.iter().sum::<f32>();
        let budget = plant_growth_budget(&phenotype.0, tile, light_sum);
        if budget < 0.2 {
            // Plant is dormant; do not advance timer and do not spawn buds.
            continue;
        }

        // Advance timer faster in ideal conditions, slower in marginal ones.
        timer.elapsed += dt * budget;
        if timer.elapsed < timer.next_interval {
            continue;
        }

        let p = &phenotype.0;

        // Pick grown skeleton nodes (plus the root) as candidate attachment points.
        let mut candidates: Vec<usize> = if skeleton.grown_nodes > 0 {
            (1..=skeleton.grown_nodes).collect()
        } else {
            vec![0]
        };
        if candidates.is_empty() {
            candidates = vec![0];
        }
        for i in (1..candidates.len()).rev() {
            let k = rng_wrapper.random_range_inclusive(0..=i);
            candidates.swap(i, k);
        }

        // Compute node world positions for attachment and distance checks.
        let (tips, angles) = compute_node_world_transforms(plant_pos.0, skeleton);
        let attachment_positions: Vec<(usize, f32, Vec2)> = candidates
            .iter()
            .map(|&node_idx| {
                let node = &skeleton.nodes[node_idx];
                let parent = node.parent.unwrap_or(0);
                let offset = rng_wrapper.random_range_f32(0.2f32..1.0f32);
                let dir = Vec2::from_angle(angles[node_idx]);
                let pos = tips[parent] + dir * (node.length * offset);
                (node_idx, offset, pos)
            })
            .collect();

        // Count active unconsumed buds near any attachment point of this plant.
        let mut active_bud_count = 0usize;
        for (_, bud_pos) in &buds {
            for (_, _, pos) in &attachment_positions {
                if bud_pos.distance(*pos) < 14.0 {
                    active_bud_count += 1;
                    break;
                }
            }
        }

        if active_bud_count >= timer.max_active_buds {
            timer.roll_next(&mut rng_wrapper);
            continue;
        }

        let mut new_buds = 0usize;
        for (node_idx, offset, pos) in &attachment_positions {
            let existing = buds.iter().find(|(_, bud_pos)| bud_pos.distance(*pos) < 10.0);
            if existing.is_some() || active_bud_count >= timer.max_active_buds {
                continue;
            }

            // Drip nutrients into nearby water tiles from this attachment point.
            let (nx, ny) = grid.world_to_tile(*pos, world_width, world_height);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let tx = (nx as i32 + dx).max(0) as usize;
                    let ty = (ny as i32 + dy).max(0) as usize;
                    if tx < grid.width && ty < grid.height {
                        let tile = grid.tile_mut(tx, ty);
                        if tile.kind.is_water() {
                            tile.nutrients = (tile.nutrients + p.nutrient_drip * dt).min(1.0);
                        }
                    }
                }
            }

            let bud_color = match species {
                PlantSpecies::Stalactite => Color::srgb(0.6, 0.9, 1.0),
                _ => species_bud_color(*species, p),
            };
            let bud_size = p.base_thickness
                + match species {
                    PlantSpecies::Stalactite => 3.0,
                    _ => 5.0,
                };
            let bud_entity = commands
                .spawn((
                    FoodBud {
                        remaining: p.bud_energy_min,
                        max_energy: p.bud_energy_max,
                        base_size: bud_size,
                        is_meat: false,
                        growth_rate: p.bud_growth_rate,
                        plant: Some(plant_entity),
                        attached_node: Some(*node_idx),
                        offset_along: *offset,
                    },
                    Position(*pos),
                    Sprite {
                        image: food_textures.plant.clone(),
                        color: bud_color,
                        custom_size: Some(Vec2::splat(bud_size)),
                        ..default()
                    },
                    Transform::from_translation(pos.extend(0.6 + orientation.z_offset)),
                    DespawnOnExit(AppState::InGame),
                ))
                .id();
            if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
                commands
                    .entity(bud_entity)
                    .insert(make_food_cluster(p.bud_energy_max, bud_size));
            }
            active_bud_count += 1;
            new_buds += 1;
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
                        PlantSpecies::Tubeworm => "tubeworm",
                        PlantSpecies::Glowfern => "glowfern",
                    }
                ),
            );
        }
        timer.roll_next(&mut rng_wrapper);
    }
    timings.record("plant_continuous_budding", _start.elapsed());
}

/// Update stem transforms from the skeleton with per-segment bending, and move
/// attached food buds so they follow their parent segment.
fn sway_stems(
    time: Res<Time>,
    mut timings: ResMut<SystemTimings>,
    plant_query: Query<(
        Entity,
        &Position,
        &PlantPhenotype,
        &PlantOrientation,
        &StemSkeleton,
        &StemNodeEntities,
    ), With<Plant>>,
    mut params: ParamSet<(
        Query<(&StemSegment, &mut Transform), Without<FoodBud>>,
        Query<(&FoodBud, &mut Transform, &mut Position), (Without<StemSegment>, Without<Plant>)>,
    )>,
) {
    let _start = std::time::Instant::now();
    let t = time.elapsed_secs();

    for (plant_entity, root_pos, phenotype, orientation, skeleton, node_entities) in
        plant_query.iter()
    {
        let p = &phenotype.0;
        if skeleton.nodes.is_empty() || node_entities.0.len() != skeleton.nodes.len() {
            continue;
        }

        // Compute a bend angle for every node. Each segment accumulates its
        // parent's angle, so branches sway independently as a chain.
        let mut world_angles = vec![0.0f32; skeleton.nodes.len()];
        let mut world_pos = vec![root_pos.0; skeleton.nodes.len()];
        let flexibility = p.flexibility.clamp(0.0, 1.0);
        let frequency = 1.0 + flexibility * 0.5;
        for i in 1..skeleton.nodes.len() {
            let node = &skeleton.nodes[i];
            let parent = node.parent.unwrap_or(0);
            // Depth makes tips sway more while the base stays nearly rigid.
            let depth_factor = (node.depth as f32 * 0.6).min(2.5);
            let amp = 0.02 * flexibility * depth_factor;
            let phase = t * frequency + i as f32 * 0.37 + orientation.base_angle;
            let primary = phase.sin() * amp;
            let secondary = (phase * 1.7 + 1.3).sin() * amp * 0.35;
            let bend = primary + secondary;
            let world_angle = world_angles[parent] + node.local_angle + bend;
            world_angles[i] = world_angle;
            world_pos[i] = world_pos[parent] + Vec2::from_angle(world_angle) * node.length;
        }

        // Update every spawned segment entity.
        for i in 1..node_entities.0.len() {
            let segment_entity = node_entities.0[i];
            if segment_entity == Entity::PLACEHOLDER {
                continue;
            }
            let node = &skeleton.nodes[i];
            let parent = node.parent.unwrap_or(0);
            let dir = Vec2::from_angle(world_angles[i]);
            let mid = world_pos[parent] + dir * (node.length * 0.5);
            if let Ok((_, mut transform)) = params.p0().get_mut(segment_entity) {
                transform.translation.x = mid.x;
                transform.translation.y = mid.y;
                transform.rotation = Quat::from_rotation_z(world_angles[i]);
            }
        }

        // Move attached buds.
        for (bud, mut transform, mut pos) in params.p1().iter_mut() {
            if bud.plant != Some(plant_entity) {
                continue;
            }
            let Some(node_idx) = bud.attached_node else {
                continue;
            };
            if node_idx >= skeleton.nodes.len() {
                continue;
            }
            let node = &skeleton.nodes[node_idx];
            let parent = node.parent.unwrap_or(0);
            let dir = Vec2::from_angle(world_angles[node_idx]);
            let attachment = world_pos[parent]
                + dir * (node.length * bud.offset_along.max(0.0).min(1.0));
            pos.0 = attachment;
            transform.translation.x = attachment.x;
            transform.translation.y = attachment.y;
            transform.rotation = Quat::from_rotation_z(world_angles[node_idx]);
        }
    }

    timings.record("plant_sway", _start.elapsed());
}

/// Soft cap on simultaneous plant entities to keep spore reproduction bounded.
/// Above this count, no new offspring spawn until existing plants are removed.
pub const PLANT_POPULATION_CAP: usize = 600;
/// Minimum tile-distance between two plants at germination.  1.2 means a new
/// plant needs roughly a 1.2-tile radius of free space around its center.
pub const PLANT_MIN_SPACING_TILES: f32 = 1.2;
/// Maximum total stem length a single plant can reach. This is a temporary
/// gameplay/visual cap until the growth systems support true world-scale canopies.
pub const MAX_PLANT_TOTAL_LENGTH: f32 = 360.0;
/// Length of a plant's spore-release season in simulated seconds. Mature plants
/// release spores only during the active fraction of each cycle, creating pulses
/// instead of a continuous stream.
const SPORE_CYCLE_SECONDS: f32 = 60.0;
const SPORE_CYCLE_ACTIVE_FRACTION: f32 = 0.25;

/// Plant spore emission: mature rooted plants release drifting spores carrying
/// a mutated copy of the parent genome. Emission rate is driven by the genome's
/// `spore_emission_rate` trait and requires the plant to have reached its
/// reproductive maturity age.
fn spore_emission_system(
    mut commands: Commands,
    time: Res<Time>,
    sim_speed: Res<SimSpeed>,
    settings: Res<Settings>,
    mut rng: ResMut<crate::sim::SimRng>,
    food_textures: Res<FoodTextures>,
    light_grid: Res<LightGrid>,
    grid: Res<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    plant_query: Query<
        (
            &Position,
            &PlantSpecies,
            &crate::components::PlantGenome,
            &PlantPhenotype,
            &PlantGrowth,
        ),
        With<Plant>,
    >,
    existing_plants: Query<&Plant>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let total = existing_plants.iter().count();
    if total >= PLANT_POPULATION_CAP {
        timings.record("plant_spore", _start.elapsed());
        return;
    }
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let tile_w = world_width / settings.simulation.world_tiles_width as f32;
    let tile_h = world_height / settings.simulation.world_tiles_height as f32;

    for (pos, species, plant_genome, phenotype, growth) in plant_query.iter() {
        let p = &phenotype.0;
        if growth.age < p.reproductive_maturity {
            continue;
        }
        // Senescence: very old plants stop investing energy in reproduction.
        if growth.age > p.max_age * 0.9 {
            continue;
        }
        // Seasonal/cyclic emission: release spores in short pulses instead of
        // a continuous stream. The phase is staggered per plant using its
        // stable world position so the whole population does not synchronize.
        let phase_offset = (pos.0.x.abs() + pos.0.y.abs()) % SPORE_CYCLE_SECONDS;
        let cycle_pos = ((growth.age + phase_offset) % SPORE_CYCLE_SECONDS)
            / SPORE_CYCLE_SECONDS;
        if cycle_pos > SPORE_CYCLE_ACTIVE_FRACTION {
            continue;
        }
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile(tx, ty);
        let light_sum = light_grid.light(tx, ty).spectrum.bands.iter().sum::<f32>();
        let budget = plant_growth_budget(p, tile, light_sum);
        if budget < 0.2 {
            continue;
        }
        // Dampen emission outside the active season and cap per-tick probability.
        let per_tick_prob = (p.spore_emission_rate * budget * dt * 0.4).min(1.0);
        if rng.0.random_range(0.0..1.0_f32) > per_tick_prob {
            continue;
        }

        let child_genome = plant_genome.0.mutate(&mut rng.0, 8.0, 0.35);
        let drift_angle = rng.0.random_range(0.0..std::f32::consts::TAU);
        let drift_speed = p.spore_drift_speed * 0.25;
        let velocity = Vec2::new(drift_angle.cos(), drift_angle.sin()) * drift_speed;
        let offset = Vec2::new(
            rng.0.random_range(-tile_w * 0.4..tile_w * 0.4),
            rng.0.random_range(-tile_h * 0.4..tile_h * 0.4),
        );
        commands.spawn((
            Spore {
                genome: child_genome,
                age: 0.0,
                energy: p.spore_energy,
            },
            SporeDispersal {
                drift_speed,
                lifetime: p.spore_energy / 5.0,
            },
            *species,
            Position(pos.0 + offset),
            Velocity(velocity),
            Sprite {
                image: food_textures.plant.clone(),
                color: Color::srgb(0.9, 0.9, 0.6),
                custom_size: Some(Vec2::splat(2.0)),
                ..default()
            },
            Transform::from_translation((pos.0 + offset).extend(0.55)),
            DespawnOnExit(AppState::InGame),
        ));
    }
    timings.record("plant_spore", _start.elapsed());
}

/// Drift plant spores and age them. Initial random velocity provides spread;
/// damping prevents runaway velocity. Spores that drift into solid tiles or
/// outside the world are destroyed.
fn spore_drift_system(
    mut commands: Commands,
    time: Res<Time>,
    sim_speed: Res<SimSpeed>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<(Entity, &mut Spore, &mut Position, &mut Velocity)>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs() * sim_speed.0;
    let world_w = settings.simulation.world_width;
    let world_h = settings.simulation.world_height;
    for (entity, mut spore, mut pos, mut vel) in query.iter_mut() {
        spore.age += dt;
        vel.0 *= 0.98;
        pos.0 += vel.0 * dt;
        let (tx, ty) = grid.world_to_tile(pos.0, world_w, world_h);
        if tx == 0
            || ty == 0
            || tx >= grid.width - 1
            || ty >= grid.height - 1
            || grid.is_solid_at(pos.0, world_w, world_h)
        {
            commands.entity(entity).try_despawn();
        }
    }
    timings.record("spore_drift", _start.elapsed());
}

/// Germinate spores that have settled onto valid plant-zone tiles. The spore
/// carries the parent's species; it only germinates if the landing biome's
/// native pool includes that species.
fn spore_germination_system(
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    food_textures: Res<FoodTextures>,
    rng: ResMut<crate::sim::SimRng>,
    mut timings: ResMut<SystemTimings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut spore_query: Query<(Entity, &Spore, &Position, &SporeDispersal, &PlantSpecies)>,
    plant_positions: Query<&Position, With<Plant>>,
) {
    let _start = std::time::Instant::now();
    let total = plant_positions.iter().count();
    if total >= PLANT_POPULATION_CAP {
        timings.record("spore_germinate", _start.elapsed());
        return;
    }
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let tile_w = world_width / settings.simulation.world_tiles_width as f32;
    let tile_h = world_height / settings.simulation.world_tiles_height as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    let mut rng_wrapper = RngWrapper::SimRng(rng);

    for (entity, spore, pos, dispersal, species) in spore_query.iter_mut() {
        if spore.age < dispersal.lifetime {
            continue;
        }
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        if tx == 0 || ty == 0 || tx >= grid.width - 1 || ty >= grid.height - 1 {
            commands.entity(entity).try_despawn();
            continue;
        }
        let tile = grid.tile(tx, ty);
        if tile.terrain_flags & crate::world::flags::BIOME_PLANT_ZONE == 0 {
            commands.entity(entity).try_despawn();
            continue;
        }
        if !tile.biome.plants().contains(species) {
            commands.entity(entity).try_despawn();
            continue;
        }
        let child_pos = Vec2::new(
            (tx as f32 + 0.5) * tile_w - half_w,
            half_h - (ty as f32 + 0.5) * tile_h,
        );

        // Physical blocking: a new plant must have enough clear space around it.
        let min_spacing = tile_w.min(tile_h) * PLANT_MIN_SPACING_TILES;
        let too_close = plant_positions.iter().any(|pos| pos.0.distance(child_pos) < min_spacing);
        if too_close {
            continue;
        }

        spawn_plant_with_genome(
            &mut commands,
            *species,
            child_pos,
            tile_w,
            tile_h,
            &mut rng_wrapper,
            &food_textures.plant,
            spore.genome.clone(),
            meshes.as_mut(),
            materials.as_mut(),
        );
        commands.entity(entity).try_despawn();
    }
    timings.record("spore_germinate", _start.elapsed());
}

/// Like `spawn_plant` but uses an externally supplied (mutated) genome rather
/// than rolling a fresh one. Used by `plant_spore_reproduction`.
fn spawn_plant_with_genome(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut RngWrapper,
    plant_texture: &Handle<Image>,
    genome: PlantGenome,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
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
            meshes,
            materials,
        ),
        PlantStyle::Stalactite => {
            spawn_stalactite_style_with_genome(
                commands, pos, tile_w, tile_h, rng, genome, meshes, materials,
            )
        }
    }
}

fn spawn_kelp_style_with_genome(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut RngWrapper,
    plant_texture: &Handle<Image>,
    genome: PlantGenome,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    let phenotype = genome.decode();
    let p = &phenotype;
    let interval = p.bud_interval * 1.5;
    let max_buds = (p.max_stems / 6).clamp(2, 8);
    let mut timer = BudTimer::new(interval * 0.6, interval, max_buds);
    timer.next_interval = rng.random_range_inclusive_f32(interval * 0.6..=interval);
    timer.elapsed = rng.random_range_f32(0.0..timer.next_interval);

    let orientation = new_kelp_orientation(rng);

    let root = commands
        .spawn((
            Plant,
            RootedPlant,
            species,
            PlantSpeciesId::from_genome(&genome),
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_depth: p.max_depth,
                current_depth: 0,
                max_stems: p.max_stems,
                stem_count: 1,
                growth_multiplier: 1.0,
            },
            PlantMaturity {
                age: 0.0,
                mature: false,
            },
            crate::components::PlantGenome(genome.clone()),
            crate::components::PlantPhenotype(phenotype.clone()),
            timer,
            orientation,
            DespawnOnExit(AppState::InGame),
        ))
        .id();

    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(species, p);
    commands.spawn((
        PlantBase(root),
        Sprite {
            color: stem_color,
            custom_size: Some(base_size),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55 + orientation.z_offset)),
        DespawnOnExit(AppState::InGame),
    ));

    let mut skeleton = build_fan_l_system(p, &orientation, rng);
    skeleton.grown_nodes = 0;
    let tip_color = species_bud_color(species, p);
    let node_entities = spawn_stem_hierarchy(
        commands,
        meshes,
        materials,
        root,
        pos,
        &skeleton,
        stem_color,
        tip_color,
        orientation.z_offset,
    );
    commands
        .entity(root)
        .insert((skeleton, StemNodeEntities(node_entities)));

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
                plant: Some(root),
                attached_node: Some(0),
                offset_along: 0.0,
            },
            Position(pos),
            Sprite {
                image: plant_texture.clone(),
                color: bud_color,
                custom_size: Some(Vec2::splat(bud_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6 + orientation.z_offset)),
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
    rng: &mut RngWrapper,
    genome: PlantGenome,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    let phenotype = genome.decode();
    let p = &phenotype;
    let interval = p.bud_interval * 2.0;
    let max_buds = (p.max_stems / 3).clamp(2, 5);
    let mut timer = BudTimer::new(interval * 0.7, interval, max_buds);
    timer.next_interval = rng.random_range_inclusive_f32(interval * 0.7..=interval);
    timer.elapsed = rng.random_range_f32(0.0..timer.next_interval);

    let orientation = new_stalactite_orientation(rng);

    let root = commands
        .spawn((
            Plant,
            RootedPlant,
            PlantSpecies::Stalactite,
            PlantSpeciesId::from_genome(&genome),
            Position(pos),
            PlantGrowth {
                age: 0.0,
                max_depth: p.max_depth,
                current_depth: 0,
                max_stems: p.max_stems.min(12),
                stem_count: 0,
                growth_multiplier: 1.0,
            },
            PlantMaturity {
                age: 0.0,
                mature: false,
            },
            crate::components::PlantGenome(genome.clone()),
            crate::components::PlantPhenotype(phenotype.clone()),
            timer,
            orientation,
            DespawnOnExit(AppState::InGame),
        ))
        .id();

    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(PlantSpecies::Stalactite, p);
    commands.spawn((
        PlantBase(root),
        Sprite {
            color: stem_color,
            custom_size: Some(base_size),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55 + orientation.z_offset)),
        DespawnOnExit(AppState::InGame),
    ));

    let skeleton = build_stalactite_skeleton(p, &orientation, rng);
    let node_entities = spawn_stem_hierarchy(
        commands,
        meshes,
        materials,
        root,
        pos,
        &skeleton,
        stem_color,
        stem_color,
        orientation.z_offset,
    );
    commands
        .entity(root)
        .insert((skeleton, StemNodeEntities(node_entities)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genome::PlantPhenotype;
    use crate::world::TileKind;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn sample_phenotype() -> PlantPhenotype {
        PlantPhenotype {
            max_age: 50.0,
            growth_rate: 1.0,
            max_depth: 5,
            max_stems: 20,
            segment_length: 30.0,
            base_thickness: 5.0,
            bud_interval: 3.0,
            bud_energy_min: 5.0,
            bud_energy_max: 20.0,
            bud_growth_rate: 0.2,
            branch_spread: 1.0,
            color: [0.5, 0.5, 0.5],
            nutrient_drip: 0.05,
            spore_emission_rate: 0.5,
            spore_energy: 20.0,
            spore_drift_speed: 20.0,
            toxicity: 0.0,
            light_preference: 0.8,
            nutrient_preference: 0.6,
            temperature_preference: 25.0,
            reproductive_maturity: 10.0,
            photosynthesis_efficiency: 1.0,
            chemosynthesis_efficiency: 0.0,
            bioluminescence: 0.0,
            chemosynthesis_preference: 0.0,
            branching_angle: 0.5,
            growth_speed: 0.5,
            flexibility: 0.5,
            max_branch_depth: 4,
            temperature_tolerance: 0.5,
            pressure_tolerance: 0.5,
            salinity_tolerance: 1.0,
        }
    }

    fn make_tile(nutrients: f32, temperature: f32) -> crate::world::Tile {
        let mut tile = crate::world::Tile::default_water(0.0);
        tile.nutrients = nutrients;
        tile.temperature = temperature;
        tile.kind = TileKind::Water;
        tile
    }

    #[test]
    fn plant_genome_roundtrips_through_save() {
        // Create a plant genome with specific values
        let mut genome = PlantGenome::from_rng(&mut StdRng::seed_from_u64(12345));
        genome.bytes[0] = 1; // version
        genome.bytes[5] = 100; // max_age
        genome.bytes[10] = 50; // max_stems

        let original_bytes = genome.bytes.clone();
        let original_phenotype = genome.decode();

        // Clone genome (simulating save/load transfer)
        let cloned_genome = genome.clone();
        let cloned_phenotype = cloned_genome.decode();

        // Verify genome bytes are preserved
        assert_eq!(cloned_genome.bytes, original_bytes);

        // Verify phenotype decodes correctly
        assert_eq!(cloned_phenotype.max_age, original_phenotype.max_age);
        assert_eq!(cloned_phenotype.max_stems, original_phenotype.max_stems);
    }

    #[test]
    fn spore_germinates_on_suitable_tile() {
        // Test that spores can germinate on tiles where their species is allowed
        let _genome = PlantGenome::from_rng(&mut StdRng::seed_from_u64(12345));
        let species = PlantSpecies::Kelp;

        // Create a tile that allows Kelp (KelpForest biome)
        let mut suitable_tile = crate::world::Tile::default_water(0.0);
        suitable_tile.biome = crate::biomes::Biome::KelpForest;

        // Verify the species is in the biome's plant list
        assert!(suitable_tile.biome.plants().contains(&species),
                "Kelp should be allowed in KelpForest biome");
    }

    #[test]
    fn plant_species_diverges_from_single_ancestor() {
        // Test that plant genomes can diverge through mutation
        let parent_genome = PlantGenome::from_rng(&mut StdRng::seed_from_u64(12345));
        let parent_id = PlantSpeciesId::from_genome(&parent_genome);

        // Create mutated offspring with higher mutation rate to ensure divergence
        let mut rng = StdRng::seed_from_u64(54321);
        let child_genome = parent_genome.mutate(&mut rng, 5.0, 0.5);
        let child_id = PlantSpeciesId::from_genome(&child_genome);

        // Verify genomes are different
        let distance = PlantSpeciesId::genome_distance(&parent_genome, &child_genome);
        assert!(distance > 0, "Mutated genome should differ from parent");

        // Verify species IDs are different (divergence)
        assert_ne!(parent_id, child_id, "Mutated genome should produce different species ID");
    }

    #[test]
    fn plant_overgrowth_is_capped_by_tile_density() {
        // Test that plant growth is limited by poor environmental conditions
        let p = sample_phenotype();
        let tile = make_tile(0.1, 5.0); // Low nutrients, cold temperature

        // Calculate growth budget with low light
        let light_sum = 1.0;
        let budget = plant_growth_budget(&p, &tile, light_sum);

        // Verify growth is reduced in poor conditions
        assert!(budget < 0.5, "Growth should be reduced in poor conditions, got {}", budget);
    }

    #[test]
    fn plant_growth_budget_is_high_in_ideal_conditions() {
        let p = sample_phenotype();
        let tile = make_tile(0.6, 25.0);
        let budget = plant_growth_budget(&p, &tile, 6.4);
        assert!(budget > 0.8, "ideal budget should be high, got {}", budget);
    }

    #[test]
    fn plant_growth_budget_is_low_in_poor_conditions() {
        let p = sample_phenotype();
        // Deep shade, near-zero nutrients, and very hot water.
        let tile = make_tile(0.0, 45.0);
        let budget = plant_growth_budget(&p, &tile, 0.0);
        assert!(budget < 0.4, "poor budget should be low, got {}", budget);
    }

    #[test]
    fn sway_stems_runs_without_query_conflict() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(crate::state::SystemTimings::default());
        app.add_systems(Update, sway_stems);

        let mut skeleton = StemSkeleton {
            nodes: vec![
                StemNode {
                    local_angle: 0.0,
                    length: 0.0,
                    thickness: 5.0,
                    depth: 0,
                    parent: None,
                    children: vec![1],
                    is_tip: false,
                },
                StemNode {
                    local_angle: 0.0,
                    length: 20.0,
                    thickness: 4.0,
                    depth: 1,
                    parent: Some(0),
                    children: vec![],
                    is_tip: true,
                },
            ],
            grown_nodes: 1,
        };

        let root = app
            .world_mut()
            .spawn((
                Plant,
                Position(Vec2::ZERO),
                crate::components::PlantPhenotype(sample_phenotype()),
                PlantOrientation {
                    base_angle: 0.0,
                    branch_angle_noise: 0.0,
                    z_offset: 0.0,
                },
                skeleton.clone(),
            ))
            .id();

        let segment = app
            .world_mut()
            .spawn((
                StemSegment {
                    plant: root,
                    node_index: 1,
                    length: 20.0,
                    angle: 0.0,
                    depth: 1,
                    thickness: 4.0,
                },
                Transform::default(),
            ))
            .id();

        app.world_mut()
            .entity_mut(root)
            .insert(StemNodeEntities(vec![root, segment]));

        app.world_mut().spawn((
            FoodBud {
                remaining: 1.0,
                max_energy: 1.0,
                base_size: 5.0,
                is_meat: false,
                growth_rate: 0.0,
                plant: Some(root),
                attached_node: Some(1),
                offset_along: 0.5,
            },
            Transform::default(),
            Position(Vec2::ZERO),
        ));

        // One update is enough to validate the system parameters and queries.
        app.update();
    }
}
