#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::prelude::*;
use rand::RngExt;
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand_chacha::ChaCha8Rng;
use std::collections::{HashSet, VecDeque};

use crate::components::*;
use crate::config::Settings;
use crate::currents::Currents;
use crate::genome::{PlantGenome, PlantSpeciesId};
use crate::ledger::{Meter, Pool::*};
use crate::plant_growth::{ScaParameters, SpaceColonization};
use crate::state::{AppState, SimLog, SimStats, SystemTimings, TestScenarioMode, sim_active};
use crate::terrain::Rock;
use crate::world::{LightGrid, TileKind, WorldGrid};

/// Cap of plants per biome to bound entity count.
const MAX_PLANTS_PER_BIOME: usize = 5000;

/// Wrapper to handle SimRng, StdRng, or a cloned ChaCha8Rng for plant spawning.
pub enum RngWrapper<'a> {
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

/// How far a stalactite turns from hanging straight down. Under rock, or beside
/// it, it hangs. On the floor it stands up like the chimney of a seep, because
/// it can only grow away from the rock it is rooted in.
fn stalactite_turn(grid: &WorldGrid, x: usize, y: usize) -> f32 {
    let above = y > 0 && grid.tile(x, y - 1).kind.is_solid();
    let below = y + 1 < grid.height && grid.tile(x, y + 1).kind.is_solid();
    if below && !above {
        std::f32::consts::PI
    } else {
        0.0
    }
}

fn new_stalactite_orientation(rng: &mut RngWrapper, turn: f32) -> PlantOrientation {
    PlantOrientation {
        base_angle: turn,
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
    let temp_match =
        (1.0 - (tile.temperature - phenotype.temperature_preference).abs() / 40.0).clamp(0.0, 1.0);
    (light_match * 0.5 + nutrient_match * 0.3 + temp_match * 0.2).clamp(0.0, 1.0)
}

/// Light at which photosynthesis nears its limit. Giant kelp gets there at 200
/// to 300 of the 2,000 µmol photons of full sun, which is 8 here.
const ENOUGH_LIGHT: f32 = 1.0;
/// Light that only pays for the leaf's own breathing. Moonlight is below it.
const LEAST_LIGHT: f32 = 0.1;
/// Sulfide or methane, in mg/L, at which chemosynthesis nears its limit. An
/// assumption: vent water here holds up to 10.
const ENOUGH_GAS: f32 = 2.5;

/// How fast a plant can make food from light, sulfide and methane, each from 0
/// to 1. The same tissue cannot do both jobs, so being good at light and at
/// chemicals at once costs some of each.
fn energy_sources(p: &crate::genome::PlantPhenotype, light: f32, h2s: f32, ch4: f32) -> [f32; 3] {
    let (photo, chemo) = (p.photosynthesis_efficiency, p.chemosynthesis_efficiency);
    let room = 1. / (photo + chemo).max(1.);
    let near = |amount: f32, enough: f32| 1. - (-amount.max(0.) / enough).exp();
    [
        room * photo * near(light - LEAST_LIGHT, ENOUGH_LIGHT),
        room * chemo * (1. - p.chemosynthesis_preference) * near(h2s, ENOUGH_GAS),
        room * chemo * p.chemosynthesis_preference * near(ch4, ENOUGH_GAS),
    ]
}

/// The tile that a root takes gas from: the one richest in what the plant
/// prefers, among its own and those around it. Tubeworms at seeps have roots about
/// as long as their bodies and live on gas that never reaches their plumes.
fn gas_source(p: &crate::genome::PlantPhenotype, grid: &WorldGrid, x: usize, y: usize) -> usize {
    let (w, tiles) = (grid.width, &grid.export_tiles().2);
    let mut best = y * w + x;
    if p.chemosynthesis_efficiency <= 0. {
        return best;
    }
    let taste = p.chemosynthesis_preference;
    let use_of = |i: usize| tiles[i].h2s * (1. - taste) + tiles[i].ch4 * taste;
    let mut most = use_of(best);
    for row in y.saturating_sub(1)..=(y + 1).min(grid.height - 1) {
        for i in row * w + x.saturating_sub(1)..=row * w + (x + 1).min(w - 1) {
            let here = use_of(i);
            if here > most && tiles[i].kind.is_water() {
                (best, most) = (i, here);
            }
        }
    }
    best
}

/// How fast a plant rooted in a tile makes food at noon from light, sulfide and
/// methane, with the gas there now.
pub(crate) fn means(
    p: &crate::genome::PlantPhenotype,
    grid: &WorldGrid,
    x: usize,
    y: usize,
) -> [f32; 3] {
    let source = &grid.export_tiles().2[gas_source(p, grid, x, y)];
    let light = crate::world::noon_light(grid, x, y);
    energy_sources(p, light, source.h2s, source.ch4)
}

/// The best a plant can do in a tile.
pub(crate) fn livelihood(
    p: &crate::genome::PlantPhenotype,
    grid: &WorldGrid,
    x: usize,
    y: usize,
) -> f32 {
    means(p, grid, x, y).iter().sum()
}

/// Least livelihood that keeps a plant alive.
pub(crate) const LEAST_LIVELIHOOD: f32 = 0.03;
/// How long a sprout lives on its reserve, in seconds.
const RESERVE: f32 = 60.;
/// Seconds between looks at whether a plant starves.
const HUNGER_CHECK: f32 = 10.;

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
    let j = |v: f32| (v - 0.5) * 0.30;
    match species {
        PlantSpecies::Kelp => Color::srgb(
            (0.30 + j(p.color[0])).clamp(0.0, 1.0),
            (0.70 + j(p.color[1])).clamp(0.0, 1.0),
            (0.20 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Glowfern => Color::srgb(
            (0.25 + j(p.color[0])).clamp(0.0, 1.0),
            (0.65 + j(p.color[1])).clamp(0.0, 1.0),
            (0.75 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Tubeworm => Color::srgb(
            (0.65 + j(p.color[0])).clamp(0.0, 1.0),
            (0.25 + j(p.color[1])).clamp(0.0, 1.0),
            (0.25 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Stalactite => Color::srgb(
            (0.55 + j(p.color[0])).clamp(0.0, 1.0),
            (0.50 + j(p.color[1])).clamp(0.0, 1.0),
            (0.45 + j(p.color[2])).clamp(0.0, 1.0),
        ),
    }
}

/// Bud (food blob) color for a species.
pub fn species_bud_color(species: PlantSpecies, p: &crate::genome::PlantPhenotype) -> Color {
    let j = |v: f32| (v - 0.5) * 0.30;
    match species {
        PlantSpecies::Kelp => Color::srgb(
            (0.75 + j(p.color[0])).clamp(0.0, 1.0),
            (0.55 + j(p.color[1])).clamp(0.0, 1.0),
            (0.20 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Glowfern => Color::srgb(
            (0.70 + j(p.color[0])).clamp(0.0, 1.0),
            (0.90 + j(p.color[1])).clamp(0.0, 1.0),
            (1.00 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Tubeworm => Color::srgb(
            (1.00 + j(p.color[0])).clamp(0.0, 1.0),
            (0.45 + j(p.color[1])).clamp(0.0, 1.0),
            (0.25 + j(p.color[2])).clamp(0.0, 1.0),
        ),
        PlantSpecies::Stalactite => Color::srgb(
            (0.55 + j(p.color[0])).clamp(0.0, 1.0),
            (0.85 + j(p.color[1])).clamp(0.0, 1.0),
            (1.00 + j(p.color[2])).clamp(0.0, 1.0),
        ),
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
            &mut meshes,
            &mut materials,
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
                spawn_plants
                    .after(crate::world::init_world)
                    .after(crate::sim::spawn_initial_microbes),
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
                .chain()
                .in_set(crate::sim::OceanPhase::Plants)
                .run_if(sim_active),
        )
        .add_systems(Update, (dress_stems, dress_bases))
        .add_systems(FixedPreUpdate, sway_stems.run_if(sim_active));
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
    let (mut node_idx, mut parent_heading, mut heading, mut depth) = (0, 0.0, start_angle, 0);
    let mut stack: Vec<(usize, f32, f32, usize)> = Vec::new();

    for ch in commands.chars() {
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
            '[' => stack.push((node_idx, parent_heading, heading, depth)),
            ']' => {
                if let Some(saved) = stack.pop() {
                    (node_idx, parent_heading, heading, depth) = saved;
                }
            }
            _ => {}
        }
    }

    let blocked_nodes = vec![false; nodes.len()];
    StemSkeleton {
        nodes,
        grown_nodes: 0,
        blocked_nodes,
    }
}

pub(crate) fn build_fan_l_system(
    species: PlantSpecies,
    phenotype: &crate::genome::PlantPhenotype,
    orientation: &PlantOrientation,
    rng: &mut RngWrapper,
) -> StemSkeleton {
    // Build a bounded axis first. Side organs are produced with their
    // internode, so increasing depth does not expand a four-way grammar.
    let depth = phenotype.max_depth.min(phenotype.max_stems).clamp(1, 24);
    let mut plan = String::from("F");
    let mut remaining = phenotype.max_stems.saturating_sub(depth);
    for i in 1..depth {
        let branch = match species {
            PlantSpecies::Glowfern if i > 1 => "[+F][-F]",
            PlantSpecies::Tubeworm if i + 1 == depth => "[++F][+F][-F][--F]",
            PlantSpecies::Kelp if i > 1 && i % 3 == 0 => {
                if i % 2 == 0 {
                    "[+F]"
                } else {
                    "[-F]"
                }
            }
            _ => "",
        };
        let cost = branch.matches('F').count();
        if cost <= remaining && i <= phenotype.max_branch_depth {
            plan.push_str(branch);
            remaining -= cost;
        }
        plan.push('F');
    }
    let angle =
        (0.42 + phenotype.branch_spread * 0.25 + phenotype.branching_angle * 0.26).clamp(0.38, 1.);
    let mut tree = interpret_l_system(
        &plan,
        std::f32::consts::FRAC_PI_2 + orientation.base_angle.sin() * 0.34,
        phenotype.segment_length * 0.74,
        angle,
        phenotype.base_thickness,
        rng,
        orientation.branch_angle_noise * 0.55,
    );
    for node in tree.nodes.iter_mut().skip(1) {
        let along = node.depth as f32 / depth as f32;
        node.thickness = (phenotype.base_thickness * (1. - 0.76 * along)).max(1.1);
        if node.is_tip && node.depth < depth {
            node.length *= 0.64;
        }
    }
    tree
}

/// Livelihood that founding plants look for, and how many kinds are tried.
const GOOD_LIVELIHOOD: f32 = 0.1;
const KINDS_PER_BED: usize = 12;
/// Plants only stand where they can live, so they stand closer there.
const STANDS: f32 = 2.;

/// Biome-driven plant spawning.
///
/// For every biome, gathers the tiles flagged `BIOME_PLANT_ZONE` and spawns
/// up to `MAX_PLANTS_PER_BIOME` plants — picking species randomly from
/// `biome.plants()` with `biome.plant_density()` probability per zone tile.
pub(crate) fn spawn_plants(
    mut commands: Commands,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    food_textures: Res<FoodTextures>,
    loaded: Res<crate::save::LoadedFromSave>,
    test_mode: Res<TestScenarioMode>,
    cells: Option<Res<crate::microbes::LivingMicrobes>>,
    rng: Option<ResMut<crate::sim::SimRng>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    // Where colonies can take root, plants have to come from them.
    if loaded.0 || cells.is_some_and(|c| c.enabled && c.rooting) {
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
            if t.terrain_flags & crate::world::flags::BIOME_PLANT_ZONE != 0
                && !t.kind.is_solid()
                && t.kind != TileKind::Air
            {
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
        let target = ((tiles.len() as f32 * biome.plant_density() * STANDS) as usize)
            .min(MAX_PLANTS_PER_BIOME);

        let mut founded = 0;
        for (tx, ty) in &tiles {
            if founded >= target {
                break;
            }
            // Many kinds of spores fall on a place. One that can live there grows.
            let Some(genome) = (0..KINDS_PER_BED)
                .map(|_| genome_from_rng(&mut rng_wrapper))
                .find(|g| livelihood(&g.decode(), &grid, *tx, *ty) >= GOOD_LIVELIHOOD)
            else {
                continue;
            };
            founded += 1;
            let species = species_pool[rng_wrapper.random_range(0..species_pool.len())];
            let pos = Vec2::new(
                (*tx as f32 + 0.5) * tile_w - half_w,
                half_h - (*ty as f32 + 0.5) * tile_h,
            );
            spawn_plant(
                &mut commands,
                species,
                (pos, stalactite_turn(&grid, *tx, *ty)),
                tile_w,
                tile_h,
                &mut rng_wrapper,
                &food_textures.plant,
                genome,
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
    (pos, turn): (Vec2, f32),
    tile_w: f32,
    tile_h: f32,
    rng: &mut RngWrapper,
    plant_texture: &Handle<Image>,
    genome: PlantGenome,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    match plant_style(species) {
        PlantStyle::Kelp => spawn_kelp_style(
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
        PlantStyle::Stalactite => spawn_stalactite_style(
            commands,
            (pos, turn),
            tile_w,
            tile_h,
            rng,
            genome,
            meshes,
            materials,
        ),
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
    _plant_texture: &Handle<Image>,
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

    // Visual base block at the root (90% of a tile).
    let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
    let stem_color = species_stem_color(species, p);
    spawn_base_block(
        commands,
        meshes,
        materials,
        root,
        pos,
        base_size,
        stem_color,
        0.55 + orientation.z_offset,
    );

    // P3-6: Bioluminescent glow sprite for plants with high bioluminescence.
    // Glowfern species always gets a glow; other plants get one if their
    // bioluminescence trait is above 0.5.
    let glow_strength = if species == PlantSpecies::Glowfern {
        0.8
    } else {
        p.bioluminescence
    };
    if glow_strength > 0.3 {
        let glow_color = Color::srgba(0.4, 0.9, 0.7, (glow_strength * 0.4).min(0.5));
        let glow_size = tile_w.max(tile_h) * (1.5 + glow_strength);
        commands.spawn((
            Sprite {
                color: glow_color,
                custom_size: Some(Vec2::splat(glow_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6 + orientation.z_offset)),
            crate::components::PlantGlow { plant: root },
            DespawnOnExit(AppState::InGame),
        ));
    }

    // Kelp-style plants are defined by an L-system skeleton.
    let mut skeleton = build_fan_l_system(species, p, &orientation, rng);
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
        &counted_stems(&skeleton, 0.),
        stem_color,
        tip_color,
        orientation.z_offset,
    );
    commands
        .entity(root)
        .insert((skeleton, StemNodeEntities(node_entities)));

    // Initial food bud at the root.
    let bud_color = species_bud_color(species, p);
    let bud_size = p.base_thickness * 0.5 + 1.5;
    let bud_entity = spawn_bud(
        commands,
        meshes,
        materials,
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
        pos,
        bud_size,
        bud_color,
        0.6 + orientation.z_offset,
    );
    if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
        commands
            .entity(bud_entity)
            .insert(make_food_cluster(p.bud_energy_max, bud_size));
    }
}

/// Spawn a downward-growing stalactite (FossilCave / AbyssalPlain).
fn spawn_stalactite_style(
    commands: &mut Commands,
    (pos, turn): (Vec2, f32),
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

    let orientation = new_stalactite_orientation(rng, turn);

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
    spawn_base_block(
        commands,
        meshes,
        materials,
        root,
        pos,
        base_size,
        stem_color,
        0.55 + orientation.z_offset,
    );

    // P3-6: Bioluminescent glow for stalactites with high bioluminescence.
    if p.bioluminescence > 0.3 {
        let glow_color = Color::srgba(0.4, 0.9, 0.7, (p.bioluminescence * 0.4).min(0.5));
        let glow_size = tile_w.max(tile_h) * (1.5 + p.bioluminescence);
        commands.spawn((
            Sprite {
                color: glow_color,
                custom_size: Some(Vec2::splat(glow_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6 + orientation.z_offset)),
            crate::components::PlantGlow { plant: root },
            DespawnOnExit(AppState::InGame),
        ));
    }

    let skeleton = build_stalactite_skeleton(p, &orientation, rng);
    let node_entities = spawn_stem_hierarchy(
        commands,
        meshes,
        materials,
        root,
        pos,
        &skeleton,
        &counted_stems(&skeleton, 0.),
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
    let max_depth = phenotype.max_depth.clamp(3, 40);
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
    let blocked_nodes = vec![false; nodes.len()];
    StemSkeleton {
        nodes,
        grown_nodes: 0,
        blocked_nodes,
    }
}

/// Build an L-system using the full phenotype max_depth (no clamping).
fn build_full_l_system(
    species: PlantSpecies,
    phenotype: &crate::genome::PlantPhenotype,
    orientation: &PlantOrientation,
    rng: &mut RngWrapper,
) -> StemSkeleton {
    let iterations = phenotype.max_depth.max(3);
    let angle_deg = 22.0 + phenotype.branch_spread * 14.0;
    let angle_rad = angle_deg.to_radians();
    let seg_len = phenotype.segment_length * 0.65;

    let axiom = "A";
    let rule = match species {
        PlantSpecies::Kelp => "F[+A][-A]",
        PlantSpecies::Glowfern => "F[+A][-A]F[++A][--A]",
        PlantSpecies::Tubeworm => "F[+A]F[-A]",
        PlantSpecies::Stalactite => "F[+A][-A]",
    };
    let rules: &[(char, &str)] = &[('A', rule)];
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
    // Energy pathways: without these the chamber plants could never fund
    // bud growth from the tile.
    bytes[PG_PHOTO_EFFICIENCY] = 200;
    bytes[PG_CHEMO_EFFICIENCY] = 120;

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

/// Build a 2D stem segment mesh centered at (0,0) and extending along the x axis.
/// The transform of the owning entity supplies position/rotation, so the mesh is
/// in local space. Each end has a rounded cap so joints stay covered even when
/// segments bend at different angles.
///
/// Aesthetic (Oxygen Not Included inspired): wavy organic edges, dark outline
/// strips, subtle segmentation rings, and slightly bulbous caps.
pub(crate) fn build_stem_mesh(
    length: f32,
    thickness: f32,
    base_color: Color,
    tip_color: Color,
) -> Mesh {
    let half = thickness * 0.5;
    let start_x = -length * 0.5;
    let end_x = length * 0.5;

    // Taper: tip is 75% of base thickness.
    let tip_half = half * 0.75;

    // Color helpers.
    let darken = |c: Color, factor: f32| -> Color {
        let [r, g, b, _] = c.to_linear().to_f32_array();
        Color::linear_rgb(r * factor, g * factor, b * factor)
    };
    let highlight = |c: Color| -> Color {
        let [r, g, b, _] = c.to_linear().to_f32_array();
        Color::linear_rgb(
            (r * 1.12).min(1.0),
            (g * 1.12).min(1.0),
            (b * 1.12).min(1.0),
        )
    };
    let lerp_color = |a: Color, b: Color, t: f32| -> Color {
        let [ar, ag, ab, _] = a.to_linear().to_f32_array();
        let [br, bg, bb, _] = b.to_linear().to_f32_array();
        Color::linear_rgb(ar + (br - ar) * t, ag + (bg - ag) * t, ab + (bb - ab) * t)
    };

    let outline_color_base = darken(base_color, 0.55);
    let outline_color_tip = darken(tip_color, 0.55);
    let ring_color_base = darken(base_color, 0.70);
    let ring_color_tip = darken(tip_color, 0.70);

    // Wave phase derived from length/thickness so each segment looks unique.
    let seed = (length * 100.0) as u32 ^ (thickness * 100.0) as u32;
    let phase_top = (seed.wrapping_mul(0x9E37_79B9) as f32) * 0.001;
    let phase_bot = (seed.wrapping_mul(0x7F4A_7C13) as f32) * 0.001;

    // Number of body subdivisions along the length.
    let body_segs = ((length / 6.0).ceil() as usize).clamp(3, 16);

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();

    let mut push = |p: Vec2, c: Color| {
        positions.push([p.x, p.y, 0.5]);
        normals.push([0.0, 0.0, 1.0]);
        let [r, g, b, a] = c.to_linear().to_f32_array();
        colors.push([r, g, b, a]);
    };
    let mut tri = |a: Vec2, ca: Color, b: Vec2, cb: Color, c: Vec2, cc: Color| {
        push(a, ca);
        push(b, cb);
        push(c, cc);
    };

    // --- Body: triangle strip with wavy edges ---
    // For each subdivision, compute top-edge and bottom-edge points with
    // sinusoidal perturbation, taper, and color interpolation.
    let outline_w = half * 0.14; // width of the dark outline strip

    for i in 0..body_segs {
        let t0 = i as f32 / body_segs as f32;
        let t1 = (i + 1) as f32 / body_segs as f32;
        let x0 = start_x + (end_x - start_x) * t0;
        let x1 = start_x + (end_x - start_x) * t1;

        // Tapered half-width at these x positions.
        let h0 = half + (tip_half - half) * t0;
        let h1 = half + (tip_half - half) * t1;

        // Wave offset (stronger near the middle, zero at ends).
        let wave_env = |t: f32| -> f32 { (t * std::f32::consts::PI).sin() * half * 0.10 };
        let w_top0 = (x0 * 0.4 + phase_top).sin() * wave_env(t0);
        let w_top1 = (x1 * 0.4 + phase_top).sin() * wave_env(t1);
        let w_bot0 = (x0 * 0.37 + phase_bot).sin() * wave_env(t0);
        let w_bot1 = (x1 * 0.37 + phase_bot).sin() * wave_env(t1);

        // Edge positions.
        let top_outer0 = Vec2::new(x0, h0 + w_top0);
        let top_outer1 = Vec2::new(x1, h1 + w_top1);
        let bot_outer0 = Vec2::new(x0, -h0 + w_bot0);
        let bot_outer1 = Vec2::new(x1, -h1 + w_bot1);

        // Inner edge (after outline strip).
        let top_inner0 = Vec2::new(x0, h0 - outline_w + w_top0 * 0.5);
        let top_inner1 = Vec2::new(x1, h1 - outline_w + w_top1 * 0.5);
        let bot_inner0 = Vec2::new(x0, -h0 + outline_w + w_bot0 * 0.5);
        let bot_inner1 = Vec2::new(x1, -h1 + outline_w + w_bot1 * 0.5);

        // Center highlight strip.
        let hl_w = h0 * 0.22;
        let hl0_top = Vec2::new(x0, hl_w);
        let hl1_top = Vec2::new(x1, hl_w * (h1 / h0.max(0.01)));
        let hl0_bot = Vec2::new(x0, -hl_w);
        let hl1_bot = Vec2::new(x1, -hl_w * (h1 / h0.max(0.01)));

        // Interpolated colors.
        let c0 = lerp_color(base_color, tip_color, t0);
        let c1 = lerp_color(base_color, tip_color, t1);
        let oc0 = lerp_color(outline_color_base, outline_color_tip, t0);
        let oc1 = lerp_color(outline_color_base, outline_color_tip, t1);
        let hl0 = highlight(c0);
        let hl1 = highlight(c1);

        // Top outline strip.
        tri(top_outer0, oc0, top_outer1, oc1, top_inner1, c1);
        tri(top_outer0, oc0, top_inner1, c1, top_inner0, c0);

        // Bottom outline strip.
        tri(bot_outer0, oc0, bot_inner0, c0, bot_inner1, c1);
        tri(bot_outer0, oc0, bot_inner1, c1, bot_outer1, oc1);

        // Main body: top half.
        tri(top_inner0, c0, top_inner1, c1, hl1_top, hl1);
        tri(top_inner0, c0, hl1_top, hl1, hl0_top, hl0);

        // Main body: bottom half.
        tri(bot_inner0, c0, hl0_bot, hl0, hl1_bot, hl1);
        tri(bot_inner0, c0, hl1_bot, hl1, bot_inner1, c1);

        // Center highlight.
        tri(hl0_top, hl0, hl1_top, hl1, hl1_bot, hl1);
        tri(hl0_top, hl0, hl1_bot, hl1, hl0_bot, hl0);

        // Segmentation ring at this slice (every ~18 world units).
        let ring_spacing = 18.0;
        let dist_from_start = x0 - start_x;
        let ring_idx = (dist_from_start / ring_spacing).round();
        let ring_center = start_x + ring_idx * ring_spacing;
        if (x0 - ring_center).abs() < 2.0 && ring_idx > 0.0 && ring_idx < (length / ring_spacing) {
            let rc0 = lerp_color(ring_color_base, ring_color_tip, t0);
            let ring_w = 1.5;
            let r_top0 = Vec2::new(x0, h0 - outline_w + w_top0 * 0.5);
            let r_bot0 = Vec2::new(x0, -h0 + outline_w + w_bot0 * 0.5);
            let r_top1 = Vec2::new(x0, h0 - outline_w - ring_w + w_top0 * 0.5);
            let r_bot1 = Vec2::new(x0, -h0 + outline_w + ring_w + w_bot0 * 0.5);
            tri(r_top0, rc0, r_top1, rc0, r_bot1, rc0);
            tri(r_top0, rc0, r_bot1, rc0, r_bot0, rc0);
        }
    }

    // --- Caps: slightly bulbous (wider than stem) ---
    let arc_res = 10;
    let bulb = 1.12; // cap is 12% wider than stem

    // Base cap: left-facing semicircle.
    let base_center = Vec2::new(start_x, 0.0);
    let base_hl = highlight(base_color);
    let base_outline = darken(base_color, 0.55);
    for i in 0..arc_res {
        let a1 = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / arc_res as f32);
        let a2 =
            std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * ((i + 1) as f32 / arc_res as f32);
        let p1 = base_center + Vec2::from_angle(a1) * half * bulb;
        let p2 = base_center + Vec2::from_angle(a2) * half * bulb;
        // Outer ring (outline).
        let p1_out = base_center + Vec2::from_angle(a1) * half * (bulb + 0.06);
        let p2_out = base_center + Vec2::from_angle(a2) * half * (bulb + 0.06);
        tri(p1_out, base_outline, p2_out, base_outline, p2, base_color);
        tri(p1_out, base_outline, p2, base_color, p1, base_color);
        // Inner fill.
        tri(base_center, base_hl, p1, base_color, p2, base_color);
    }

    // Tip cap: right-facing semicircle.
    let tip_center = Vec2::new(end_x, 0.0);
    let tip_hl = highlight(tip_color);
    let tip_outline = darken(tip_color, 0.55);
    for i in 0..arc_res {
        let a1 = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / arc_res as f32);
        let a2 =
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * ((i + 1) as f32 / arc_res as f32);
        let p1 = tip_center + Vec2::from_angle(a1) * tip_half * bulb;
        let p2 = tip_center + Vec2::from_angle(a2) * tip_half * bulb;
        // Outer ring (outline).
        let p1_out = tip_center + Vec2::from_angle(a1) * tip_half * (bulb + 0.06);
        let p2_out = tip_center + Vec2::from_angle(a2) * tip_half * (bulb + 0.06);
        tri(p1_out, tip_outline, p2_out, tip_outline, p2, tip_color);
        tri(p1_out, tip_outline, p2, tip_color, p1, tip_color);
        // Inner fill.
        tri(tip_center, tip_hl, p1, tip_color, p2, tip_color);
    }

    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        tissue_uvs(&positions, Tissue::Stem, Vec2::new(length * 0.5, half)),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

/// Plant tissue ids read by `plant.wgsl`. The horizontal UV holds
/// `2 * tissue + position along the organ`, the vertical UV runs across it from
/// -1 to 1. Meshes without UVs are drawn with their plain vertex colours.
#[derive(Clone, Copy)]
enum Tissue {
    Blade = 1,
    Frond = 2,
    Tube = 3,
    Plume = 4,
    Crystal = 5,
    Stem = 6,
    Holdfast = 7,
    Fruit = 8,
    Root = 9,
}

impl Tissue {
    fn uv(self, along: f32, across: f32) -> [f32; 2] {
        // Stay clear of the next id.
        [
            self as u8 as f32 * 2. + along.clamp(0., 1.),
            across.clamp(-1., 1.),
        ]
    }

    /// Half-width profile along the organ.
    fn profile(self, t: f32) -> f32 {
        let bell = (std::f32::consts::PI * t).sin().max(0.);
        match self {
            // Long blade: quick shoulder, slow taper.
            Tissue::Blade => 0.10 + bell.sqrt() * (1.15 - 0.62 * t),
            Tissue::Frond => 0.12 + bell.powf(0.7) * (1.1 - 0.5 * t),
            Tissue::Plume => (0.55 + 0.45 * bell) * (1. - 0.86 * t * t),
            Tissue::Crystal => {
                if t < 0.68 {
                    0.55 + 0.66 * t
                } else {
                    (1. - t) * 3.12
                }
            }
            Tissue::Fruit => bell.sqrt(),
            Tissue::Root => 1. - 0.82 * t,
            _ => 1.,
        }
    }
}

/// UVs for a finished mesh, taken from vertex positions within `half`.
fn tissue_uvs(positions: &[[f32; 3]], tissue: Tissue, half: Vec2) -> Vec<[f32; 2]> {
    let half = half.max(Vec2::splat(1e-4));
    positions
        .iter()
        .map(|p| match tissue {
            Tissue::Stem => tissue.uv(0.5 + 0.5 * p[0] / half.x, p[1] / half.y),
            // Round organs keep both axes.
            _ => tissue.uv(0.5 + 0.5 * p[1] / half.y, p[0] / half.x),
        })
        .collect()
}

#[derive(Default)]
struct OrganMesh {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
}

impl OrganMesh {
    /// Sweep one organ from `start` along `axis`, bowed sideways by `bend`.
    /// `ripple` waves the margins.
    fn organ(
        &mut self,
        tissue: Tissue,
        start: Vec2,
        axis: Vec2,
        bend: f32,
        width: f32,
        ripple: f32,
        steps: usize,
        tint: [[f32; 4]; 2],
    ) {
        let normal = axis.normalize_or_zero().perp();
        let row = |k: usize| {
            let t = k as f32 / steps as f32;
            let slope = normal * (bend * 4. * (1. - 2. * t));
            let across = (axis + slope).normalize_or_zero().perp();
            let center = start + axis * t + normal * (bend * 4. * t * (1. - t));
            let half = width * tissue.profile(t);
            let wave = |phase: f32| 1. + ripple * (t * 21. + phase).sin();
            (
                t,
                [
                    center - across * half * wave(0.),
                    center,
                    center + across * half * wave(2.1),
                ],
            )
        };
        let mut last = row(0);
        for k in 1..=steps {
            let next = row(k);
            for j in 0..2 {
                for (r, i) in [
                    (&last, j),
                    (&next, j),
                    (&next, j + 1),
                    (&last, j),
                    (&next, j + 1),
                    (&last, j + 1),
                ] {
                    let pt = r.1[i];
                    self.positions.push([pt.x, pt.y, 0.501]);
                    self.uvs.push(tissue.uv(r.0, i as f32 - 1.));
                    self.colors.push(std::array::from_fn(|c| {
                        tint[0][c] + (tint[1][c] - tint[0][c]) * r.0
                    }));
                }
            }
            last = next;
        }
    }
}

fn mix_color(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Fasten each new plant to the rock beside it. A plant stands in the middle of
/// its tile, so without this it floats next to the rock it lives on. Roots, or
/// the crystal foot of a stalactite, reach over to every solid neighbour.
/// Restored plants, saved without a mesh, get theirs here as well.
#[allow(clippy::type_complexity)]
pub fn dress_bases(
    mut commands: Commands,
    bases: Query<(Entity, &PlantBase, &Transform), Added<PlantBase>>,
    roots: Query<(&PlantSpecies, &PlantPhenotype)>,
    (grid, settings): (Option<Res<WorldGrid>>, Res<Settings>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let Some(grid) = grid else {
        return;
    };
    let world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let tile = world / Vec2::new(grid.width as f32, grid.height as f32);
    for (entity, plant, at) in &bases {
        let Ok((species, traits)) = roots.get(plant.0) else {
            continue;
        };
        let pos = at.translation.truncate();
        let solid = |x: i32, y: i32| {
            let there = pos + Vec2::new(x as f32, y as f32) * tile;
            let (x, y) = grid.world_to_tile(there, world.x, world.y);
            grid.tile(x, y).kind.is_solid()
        };
        let color = species_stem_color(*species, &traits.0);
        let mut mesh = build_base_mesh(tile * 0.9, color);
        let feet = foot_mesh(*species, color, tile, pos, solid);
        if !feet.positions.is_empty() {
            let mut organ = Mesh::new(
                bevy::render::render_resource::PrimitiveTopology::TriangleList,
                default(),
            );
            organ.insert_attribute(
                Mesh::ATTRIBUTE_NORMAL,
                vec![[0., 0., 1.]; feet.positions.len()],
            );
            organ.insert_attribute(Mesh::ATTRIBUTE_POSITION, feet.positions);
            organ.insert_attribute(Mesh::ATTRIBUTE_COLOR, feet.colors);
            organ.insert_attribute(Mesh::ATTRIBUTE_UV_0, feet.uvs);
            // Roots first, so that the holdfast covers where they begin.
            if *species != PlantSpecies::Stalactite {
                organ.merge(&mesh).expect("matching root attributes");
            }
            mesh = organ;
        }
        commands.entity(entity).try_remove::<Sprite>().try_insert((
            Mesh2d(meshes.add(mesh)),
            MeshMaterial2d(materials.add(ColorMaterial::default())),
        ));
    }
}

/// What holds a plant in the middle of a tile to the solid tiles around it.
fn foot_mesh(
    species: PlantSpecies,
    color: Color,
    tile: Vec2,
    pos: Vec2,
    solid: impl Fn(i32, i32) -> bool,
) -> OrganMesh {
    let sides = [(0, -1), (0, 1), (-1, 0), (1, 0)];
    let corners = [(-1, -1), (1, -1), (-1, 1), (1, 1)];
    let mut held: Vec<_> = sides.into_iter().filter(|s| solid(s.0, s.1)).collect();
    if held.is_empty() {
        held.extend(corners.into_iter().filter(|s| solid(s.0, s.1)));
    }
    let lanes = if species == PlantSpecies::Stalactite {
        // One crystal grows one way, so it has one foot.
        held.truncate(1);
        5
    } else if held.len() > 1 {
        3
    } else {
        4
    };
    let stem = color.to_linear().to_f32_array();
    let earth = mix_color(stem, [0.10, 0.07, 0.045, 1.], 0.8);
    // Differs between plants, and stays the same for one.
    let place = pos.x.to_bits().rotate_left(13) ^ pos.y.to_bits();
    let vary = |k: usize| {
        let n = (place ^ k as u32).wrapping_mul(0x9E37_79B9);
        ((n ^ (n >> 15)).wrapping_mul(0x85EB_CA6B) >> 16) as f32 / 65535.
    };
    let mut out = OrganMesh::default();
    for (n, (x, y)) in held.into_iter().enumerate() {
        let way = Vec2::new(x as f32, y as f32) * tile;
        let across = way.perp();
        for k in 0..lanes {
            let r = |i: usize| vary(n * 64 + k * 8 + i);
            let lane = k as f32 * 2. / (lanes - 1) as f32 - 1.;
            if species == PlantSpecies::Stalactite {
                // Crystals that grew out of the rock around the first one.
                let from = way * 1.02 + across * lane * 0.42;
                let tall = way * -(1.25 - 0.6 * lane.abs() - 0.2 * r(0));
                let lean = across * lane * 0.16;
                out.organ(
                    Tissue::Crystal,
                    from,
                    tall + lean,
                    0.,
                    tile.x * (0.20 - 0.05 * lane.abs()),
                    0.,
                    8,
                    [mix_color(stem, [0.2, 0.2, 0.2, 1.], 0.4), stem],
                );
            } else {
                let reach = 0.92 + 0.22 * r(0) - 0.14 * lane.abs();
                let to = way * reach + across * (lane * 0.62 + (r(1) - 0.5) * 0.22);
                out.organ(
                    Tissue::Root,
                    Vec2::ZERO,
                    to,
                    tile.x * (0.10 * lane + (r(2) - 0.5) * 0.14),
                    tile.x * (0.06 + 0.035 * r(3)),
                    0.12,
                    8,
                    [mix_color(stem, earth, 0.6), earth],
                );
            }
        }
    }
    // Where an organ enters the rock it fades, so that no cut end shows.
    for (tint, uv) in out.colors.iter_mut().zip(&out.uvs) {
        let along = uv[0] % 2.;
        let from_rock = match species {
            PlantSpecies::Stalactite => along,
            _ => 1. - along,
        };
        tint[3] = (from_rock / 0.4).clamp(0., 1.);
    }
    out
}

/// Bake blades, feeding crowns and crystals into a segment once. No leaf
/// entities, extra materials or per-frame geometry uploads.
/// Width of a segment as drawn. Tubes and stone are stouter than their stems.
fn stem_width(species: PlantSpecies, length: f32, thickness: f32) -> f32 {
    thickness.max(match species {
        PlantSpecies::Tubeworm => length * 0.14,
        PlantSpecies::Stalactite => length * 0.24,
        _ => 0.,
    })
}

pub fn dress_stems(
    stems: Query<(&StemSegment, &Mesh2d), Added<StemSegment>>,
    roots: Query<(&PlantSpecies, &PlantPhenotype, &StemSkeleton)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (stem, handle) in &stems {
        let Ok((species, traits, tree)) = roots.get(stem.plant) else {
            continue;
        };
        let Some(node) = tree.nodes.get(stem.node_index) else {
            continue;
        };
        let Some(mesh) = meshes.get_mut(&handle.0) else {
            continue;
        };
        let l = stem.length;
        let spread = 0.74 + traits.0.branch_spread.clamp(0., 1.) * 0.54;
        let w = stem_width(*species, l, stem.thickness);
        let base = species_stem_color(*species, &traits.0)
            .to_linear()
            .to_f32_array();
        let bud = species_bud_color(*species, &traits.0)
            .to_linear()
            .to_f32_array();
        // Stable variation between the organs of one plant.
        let vary = |k: usize| {
            let n = (stem.node_index * 7 + k).wrapping_mul(0x9E37_79B9) >> 7;
            (n % 1000) as f32 / 1000.
        };
        let sign = if stem.node_index.is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        let mut out = OrganMesh::default();
        match species {
            PlantSpecies::Kelp => {
                let tip = mix_color(base, bud, 0.60);
                for (k, side) in [-1.0f32, 1.].into_iter().enumerate() {
                    let at = Vec2::new(l * (-0.30 + 0.22 * side * sign), 0.);
                    let reach = 0.88 + 0.34 * vary(k);
                    let axis = Vec2::new(
                        l * 1.05 * reach,
                        side * l * (0.62 + 0.2 * vary(k + 3)) * spread,
                    );
                    // Gas bladder at the root of each blade.
                    let float = axis * 0.17;
                    out.organ(
                        Tissue::Blade,
                        at + float * 0.7,
                        axis,
                        side * l * (0.16 + 0.12 * vary(k + 5)),
                        l * 0.18,
                        0.13,
                        9,
                        [base, tip],
                    );
                    out.organ(
                        Tissue::Fruit,
                        at,
                        float,
                        0.,
                        l * 0.062,
                        0.,
                        5,
                        [mix_color(base, bud, 0.35), bud],
                    );
                }
                if node.is_tip {
                    out.organ(
                        Tissue::Blade,
                        Vec2::new(l * 0.36, 0.),
                        Vec2::new(l * 1.05, 0.),
                        sign * l * 0.16,
                        l * 0.17,
                        0.13,
                        9,
                        [base, tip],
                    );
                }
            }
            PlantSpecies::Glowfern => {
                let tip = mix_color(base, bud, 0.75);
                for i in 0..4 {
                    let u = i as f32 / 4.;
                    for (k, side) in [-1.0f32, 1.].into_iter().enumerate() {
                        let reach = 0.92 + 0.22 * vary(i * 2 + k);
                        out.organ(
                            Tissue::Frond,
                            Vec2::new(l * (-0.44 + u * 0.94), 0.),
                            Vec2::new(l * 0.42, side * l * spread * 0.66) * reach,
                            side * l * 0.10,
                            l * 0.078,
                            0.,
                            5,
                            [base, tip],
                        );
                    }
                }
                if node.is_tip {
                    out.organ(
                        Tissue::Frond,
                        Vec2::new(l * 0.40, 0.),
                        Vec2::new(l * 0.62, 0.),
                        sign * l * 0.07,
                        l * 0.075,
                        0.,
                        5,
                        [base, tip],
                    );
                }
            }
            PlantSpecies::Tubeworm => {
                // Pale mineral tubes carry the coloured plume.
                let ivory = mix_color(base, [0.62, 0.55, 0.44, 1.], 0.72);
                out.organ(
                    Tissue::Tube,
                    Vec2::new(-l * 0.53, 0.),
                    Vec2::new(l * 1.06, 0.),
                    0.,
                    w * 0.52,
                    0.,
                    2,
                    [ivory, ivory],
                );
                if node.is_tip {
                    let deep = mix_color(base, [0.30, 0.01, 0.02, 1.], 0.45);
                    // Outer filaments first; the bright centre lies on top.
                    for i in (0..=7).rev() {
                        for side in [-1.0f32, 1.] {
                            if i == 0 && side < 0. {
                                continue;
                            }
                            let a = side * i as f32 * 0.165;
                            let reach = 1.62 - 0.42 * a.abs() + 0.22 * vary(i);
                            out.organ(
                                Tissue::Plume,
                                Vec2::new(l * 0.46, side * w * 0.05 * i as f32),
                                Vec2::from_angle(a) * l * reach,
                                a * l * 0.24,
                                l * 0.070,
                                0.,
                                6,
                                [deep, mix_color(base, bud, 0.8)],
                            );
                        }
                    }
                    // Collar around the opening.
                    out.organ(
                        Tissue::Tube,
                        Vec2::new(l * 0.40, 0.),
                        Vec2::new(l * 0.15, 0.),
                        0.,
                        w * 0.64,
                        0.,
                        1,
                        [ivory, ivory],
                    );
                }
            }
            PlantSpecies::Stalactite => {
                let pale = mix_color(base, bud, 0.7);
                for (k, side) in [-1.0f32, 1., -1., 1.].into_iter().enumerate() {
                    let long = if k < 2 { 1.0 } else { 0.62 };
                    out.organ(
                        Tissue::Crystal,
                        Vec2::new(l * (-0.47 + 0.10 * k as f32), 0.),
                        Vec2::new(l * long, w * side * (0.5 + 0.35 * vary(k)) * long),
                        0.,
                        w * 0.27 * (0.55 + 0.45 * long),
                        0.,
                        8,
                        [base, pale],
                    );
                }
                out.organ(
                    Tissue::Crystal,
                    Vec2::new(-l * 0.5, 0.),
                    Vec2::new(l * if node.is_tip { 1.45 } else { 1.12 }, 0.),
                    0.,
                    w * 0.34,
                    0.,
                    8,
                    [base, pale],
                );
            }
        }
        let mut organ = Mesh::new(
            bevy::render::render_resource::PrimitiveTopology::TriangleList,
            default(),
        );
        organ.insert_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0., 0., 1.]; out.positions.len()],
        );
        organ.insert_attribute(Mesh::ATTRIBUTE_POSITION, out.positions);
        organ.insert_attribute(Mesh::ATTRIBUTE_COLOR, out.colors);
        organ.insert_attribute(Mesh::ATTRIBUTE_UV_0, out.uvs);
        mesh.merge(&organ)
            .expect("matching stem and organ attributes");
    }
}

/// Build a root-like base block mesh (ONI-inspired holdfast).
/// Wider at the bottom, narrower at the top, with wavy edges and dark outline.
pub(crate) fn build_base_mesh(size: Vec2, color: Color) -> Mesh {
    let hw = size.x * 0.5;
    let hh = size.y * 0.5;

    let darken = |c: Color, f: f32| -> Color {
        let [r, g, b, _] = c.to_linear().to_f32_array();
        Color::linear_rgb(r * f, g * f, b * f)
    };
    let highlight = |c: Color| -> Color {
        let [r, g, b, _] = c.to_linear().to_f32_array();
        Color::linear_rgb(
            (r * 1.10).min(1.0),
            (g * 1.10).min(1.0),
            (b * 1.10).min(1.0),
        )
    };

    let outline = darken(color, 0.50);
    let hl = highlight(color);

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();

    let mut push = |p: Vec2, c: Color| {
        positions.push([p.x, p.y, 0.5]);
        normals.push([0.0, 0.0, 1.0]);
        let [r, g, b, a] = c.to_linear().to_f32_array();
        colors.push([r, g, b, a]);
    };
    let mut tri = |a: Vec2, ca: Color, b: Vec2, cb: Color, c: Vec2, cc: Color| {
        push(a, ca);
        push(b, cb);
        push(c, cc);
    };

    // A lobed holdfast with tapered radial rhizoids.
    let root = |a: f32| Vec2::new(hw * a.cos(), hh * a.sin()) * (0.44 + 0.095 * (a * 7.).sin());
    for i in 0..42 {
        let a = i as f32 * std::f32::consts::TAU / 42.;
        let b = (i + 1) as f32 * std::f32::consts::TAU / 42.;
        tri(Vec2::ZERO, hl, root(a), outline, root(b), color);
        if i % 3 == 0 {
            let tip = Vec2::new(hw * (a + 0.23).cos(), hh * (a + 0.23).sin())
                * (0.78 + 0.2 * (a * 3.).cos());
            tri(root(a) * 0.65, color, tip, outline, root(b) * 0.85, hl);
        }
    }
    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        tissue_uvs(&positions, Tissue::Holdfast, size * 0.5),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

/// Spawn a base block entity with an organic root-like mesh.
fn spawn_base_block(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    root: Entity,
    pos: Vec2,
    size: Vec2,
    color: Color,
    z: f32,
) -> Entity {
    let mesh = build_base_mesh(size, color);
    let mesh_handle = meshes.add(mesh);
    let material = materials.add(ColorMaterial {
        color: Color::WHITE,
        ..default()
    });
    commands
        .spawn((
            PlantBase(root),
            Mesh2d(mesh_handle),
            MeshMaterial2d(material),
            Transform::from_translation(pos.extend(z)),
            DespawnOnExit(AppState::InGame),
        ))
        .id()
}

/// Build an organic blob bud mesh (ONI-inspired).
/// Irregular circle with wavy edges, dark outline, and brighter center.
pub(crate) fn build_bud_mesh(size: f32, color: Color) -> Mesh {
    let radius = size * 0.5;
    let outline_w = radius * 0.10;

    let darken = |c: Color, f: f32| -> Color {
        let [r, g, b, _] = c.to_linear().to_f32_array();
        Color::linear_rgb(r * f, g * f, b * f)
    };
    let highlight = |c: Color| -> Color {
        let [r, g, b, _] = c.to_linear().to_f32_array();
        Color::linear_rgb(
            (r * 1.18).min(1.0),
            (g * 1.18).min(1.0),
            (b * 1.18).min(1.0),
        )
    };

    let outline = darken(color, 0.45);
    let hl = highlight(color);
    let center = Vec2::ZERO;

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();

    let mut push = |p: Vec2, c: Color| {
        positions.push([p.x, p.y, 0.5]);
        normals.push([0.0, 0.0, 1.0]);
        let [r, g, b, a] = c.to_linear().to_f32_array();
        colors.push([r, g, b, a]);
    };
    let mut tri = |a: Vec2, ca: Color, b: Vec2, cb: Color, c: Vec2, cc: Color| {
        push(a, ca);
        push(b, cb);
        push(c, cc);
    };

    let segs = 16;
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;

        // Wavy radius: each segment has a slightly different radius.
        let wave = |a: f32| -> f32 { 1.0 + (a * 3.7).sin() * 0.08 + (a * 7.1).cos() * 0.05 };
        let r0 = radius * wave(a0);
        let r1 = radius * wave(a1);

        let p0 = center + Vec2::from_angle(a0) * r0;
        let p1 = center + Vec2::from_angle(a1) * r1;

        // Outer outline ring.
        let p0_out = center + Vec2::from_angle(a0) * (r0 + outline_w);
        let p1_out = center + Vec2::from_angle(a1) * (r1 + outline_w);
        tri(p0_out, outline, p1_out, outline, p1, color);
        tri(p0_out, outline, p1, color, p0, color);

        // Inner fill with highlight center.
        tri(center, hl, p0, color, p1, color);
    }

    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        tissue_uvs(&positions, Tissue::Fruit, Vec2::splat(radius * 1.2)),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

/// Spawn a food bud entity with an organic blob mesh.
pub(crate) fn spawn_bud(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    bud: FoodBud,
    pos: Vec2,
    size: f32,
    color: Color,
    z: f32,
) -> Entity {
    let mesh = build_bud_mesh(size, color);
    let mesh_handle = meshes.add(mesh);
    let material = materials.add(ColorMaterial {
        color: Color::WHITE,
        ..default()
    });
    commands
        .spawn((
            bud,
            Position(pos),
            Mesh2d(mesh_handle),
            MeshMaterial2d(material),
            Transform::from_translation(pos.extend(z)),
            DespawnOnExit(AppState::InGame),
        ))
        .id()
}

/// Spawn one stem segment entity as a child of `parent`.
/// The entity's local origin is the segment midpoint; the mesh extends along the x axis.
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

    let dir = Vec2::from_angle(world_angle);
    let start = mid - dir * (length * 0.5);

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
            StemGrowth { progress: 0.0 },
            Position(mid),
            Mesh2d(mesh_handle),
            MeshMaterial2d(material),
            Transform::from_translation(start.extend(render_z))
                .with_rotation(Quat::from_rotation_z(world_angle))
                .with_scale(Vec3::new(0.01, 1.0, 1.0)),
            DespawnOnExit(AppState::InGame),
        ))
        .id()
}

/// Build a small cache of world positions/angles for each skeleton node.
pub(crate) fn compute_node_world_transforms(
    root_pos: Vec2,
    skeleton: &StemSkeleton,
) -> (Vec<Vec2>, Vec<f32>) {
    let mut pos = Vec::with_capacity(skeleton.nodes.len());
    let mut angle = Vec::with_capacity(skeleton.nodes.len());
    pos.push(root_pos);
    angle.push(0.0f32);
    for node in skeleton.nodes.iter().skip(1) {
        let parent = node.parent.unwrap_or(0);
        let world_angle = angle[parent] + node.local_angle;
        let tip = pos[parent] + Vec2::from_angle(world_angle) * node.length;
        pos.push(tip);
        angle.push(world_angle);
    }
    (pos, angle)
}

/// Segments in breadth-first order. Saves from before stems kept their own
/// record count revealed segments this way.
fn bfs_reveal_order(skeleton: &StemSkeleton) -> Vec<usize> {
    let mut order = Vec::with_capacity(skeleton.nodes.len().saturating_sub(1));
    let mut queue = VecDeque::from([0usize]);
    while let Some(parent) = queue.pop_front() {
        for &child in &skeleton.nodes[parent].children {
            if child < skeleton.nodes.len() {
                order.push(child);
                queue.push_back(child);
            }
        }
    }
    order
}

/// The first `grown_nodes` segments of a plant that keeps no other record.
pub(crate) fn counted_stems(skeleton: &StemSkeleton, progress: f32) -> Vec<(usize, f32)> {
    let mut order = bfs_reveal_order(skeleton);
    order.truncate(skeleton.grown_nodes);
    order.into_iter().map(|i| (i, progress)).collect()
}

/// How many segments the leading shoot stays ahead of its side branches.
const APICAL_LEAD: f32 = 1.5;

/// Segments in the order a living shoot makes them. The tip adds one segment
/// after another, and a side branch starts only once the tip has moved on.
/// Branches near the base are therefore the oldest.
fn emergence_order(skeleton: &StemSkeleton) -> Vec<usize> {
    let nodes = &skeleton.nodes;
    // Children always follow their parents in the list.
    let mut height = vec![0usize; nodes.len()];
    for i in (1..nodes.len()).rev() {
        let parent = nodes[i].parent.unwrap_or(0);
        height[parent] = height[parent].max(height[i] + 1);
    }
    let mut age = vec![0f32; nodes.len()];
    for i in 1..nodes.len() {
        let parent = nodes[i].parent.unwrap_or(0);
        // The last of the tallest children carries the shoot on.
        let leader = nodes[parent]
            .children
            .iter()
            .copied()
            .max_by_key(|&c| height[c]);
        let wait = if leader == Some(i) { 0. } else { APICAL_LEAD };
        age[i] = age[parent] + 1. + wait;
    }
    let mut order: Vec<usize> = (1..nodes.len()).collect();
    order.sort_by(|&a, &b| age[a].total_cmp(&age[b]).then(a.cmp(&b)));
    order
}

/// The next segment to grow, if any can.
fn next_stem(skeleton: &StemSkeleton, stems: &[Entity]) -> Option<usize> {
    let grown = |i: usize| i == 0 || stems.get(i).is_some_and(|e| *e != Entity::PLACEHOLDER);
    emergence_order(skeleton).into_iter().find(|&i| {
        !grown(i)
            && !skeleton.blocked_nodes.get(i).copied().unwrap_or(false)
            && grown(skeleton.nodes[i].parent.unwrap_or(0))
    })
}

/// How far the leaves of a segment reach past its tip and to its side, as a
/// share of its length. These follow the organs drawn by `dress_stems`.
fn leaf_reach(species: PlantSpecies, spread: f32, is_tip: bool) -> (f32, f32) {
    let spread = 0.74 + spread.clamp(0., 1.) * 0.54;
    let (ahead, side) = match species {
        PlantSpecies::Kelp => (0.91, 0.82 * spread),
        PlantSpecies::Glowfern => (0.52, 0.75 * spread),
        PlantSpecies::Tubeworm if is_tip => (1.4, 1.2),
        PlantSpecies::Tubeworm => (0., 0.1),
        PlantSpecies::Stalactite => (0.45, 0.2),
    };
    (if is_tip { ahead } else { 0. }, side)
}

/// Whether a segment and the leaf at its tip fit in the water.
fn stem_fits(rock: &Rock, base: Vec2, angle: f32, length: f32, thickness: f32, ahead: f32) -> bool {
    let along = Vec2::from_angle(angle) * length;
    let radius = (thickness * 0.5).max(1.);
    rock.clears(base, along, radius)
        && (ahead <= 0. || {
            let leaf = base + along * (1. + ahead);
            rock.open(leaf, 1.) || rock.gap(leaf, 1.) >= 1.
        })
}

/// Mark a node and all of its descendants as blocked so growth stops on this
/// branch without halting the rest of the plant.
fn mark_node_blocked(skeleton: &mut StemSkeleton, node_index: usize) {
    let node_count = skeleton.nodes.len();
    if node_index >= node_count {
        return;
    }
    if skeleton.blocked_nodes.len() < node_count {
        skeleton.blocked_nodes.resize(node_count, false);
    }
    skeleton.blocked_nodes[node_index] = true;
    let mut stack: Vec<usize> = skeleton.nodes[node_index].children.clone();
    while let Some(child) = stack.pop() {
        if child < skeleton.nodes.len() {
            skeleton.blocked_nodes[child] = true;
            stack.extend_from_slice(&skeleton.nodes[child].children);
        }
    }
}

/// Spawn the given segments of a skeleton, each at its growth progress.
/// Returns a vector where index 0 is the plant root entity and index i is the
/// entity rendering the segment leading to skeleton node i.
pub(crate) fn spawn_stem_hierarchy(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    plant: Entity,
    root_pos: Vec2,
    skeleton: &StemSkeleton,
    revealed: &[(usize, f32)],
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
    let max_depth = skeleton
        .nodes
        .iter()
        .map(|n| n.depth)
        .max()
        .unwrap_or(1)
        .max(1);
    for &(i, progress) in revealed {
        let node = &skeleton.nodes[i];
        let parent = node.parent.unwrap_or(0);
        let world_angle = angles[i];
        let dir = Vec2::from_angle(world_angle);
        let mid = tips[parent] + dir * (node.length * 0.5);
        // Color based on depth: root = base_color, tips = tip_color.
        let t = node.depth as f32 / max_depth as f32;
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let [br, bg, bb, _] = base_color.to_linear().to_f32_array();
        let [tr, tg, tb, _] = tip_color.to_linear().to_f32_array();
        let mid_c = Color::linear_rgb(lerp(br, tr), lerp(bg, tg), lerp(bb, tb));
        // Subtle per-segment gradient for 3D look.
        let seg_base = {
            let [r, g, b, _] = mid_c.to_linear().to_f32_array();
            Color::linear_rgb(
                (r * 0.92).min(1.0),
                (g * 0.92).min(1.0),
                (b * 0.92).min(1.0),
            )
        };
        let seg_tip = {
            let [r, g, b, _] = mid_c.to_linear().to_f32_array();
            Color::linear_rgb(
                (r * 1.06).min(1.0),
                (g * 1.06).min(1.0),
                (b * 1.06).min(1.0),
            )
        };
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
            seg_base,
            seg_tip,
            mid,
            world_angle,
            render_z,
        );
        commands.entity(entity).insert(StemGrowth { progress });
        node_entities[i] = entity;
    }
    node_entities
}

fn finish_stem_growth(
    commands: &mut Commands,
    root_pos: Vec2,
    skeleton: &StemSkeleton,
    node_entities: &[Entity],
    render_z: f32,
) {
    let (tips, angles) = compute_node_world_transforms(root_pos, skeleton);
    for (i, &entity) in node_entities.iter().enumerate().skip(1) {
        if entity == Entity::PLACEHOLDER {
            continue;
        }
        let node = &skeleton.nodes[i];
        let parent = node.parent.unwrap_or(0);
        let direction = Vec2::from_angle(angles[i]);
        let midpoint = tips[parent] + direction * (node.length * 0.5);
        commands.entity(entity).insert((
            StemGrowth {
                progress: StemGrowth::MATURE,
            },
            Transform::from_translation(midpoint.extend(render_z))
                .with_rotation(Quat::from_rotation_z(angles[i])),
        ));
    }
}

/// Spawn a small leaf/bud cluster at a branch tip using the existing white bud silhouette.
fn species_leaf_texture(species: PlantSpecies, plant_textures: &PlantTextures) -> &Handle<Image> {
    match species {
        PlantSpecies::Kelp => &plant_textures.kelp_leaf,
        PlantSpecies::Glowfern => &plant_textures.glowfern_frond,
        PlantSpecies::Tubeworm => &plant_textures.tubeworm_tentacle,
        PlantSpecies::Stalactite => &plant_textures.stalactite_tip,
    }
}

fn spawn_leaf_cluster(
    commands: &mut Commands,
    food_textures: &Res<FoodTextures>,
    leaf_texture: Option<&Handle<Image>>,
    pos: Vec2,
    size: f32,
    color: Color,
    plant: Option<Entity>,
    z_offset: f32,
    attached_node: Option<usize>,
    offset_along: f32,
) {
    let leaf_tex = leaf_texture
        .cloned()
        .unwrap_or_else(|| food_textures.plant.clone());
    // One central bud + 2-4 small leaf petals around it. The central entity
    // keeps the FoodBud attachment and save path, but decorative leaves carry
    // no harvestable calories.
    let bud = commands
        .spawn((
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
            Inedible,
            Position(pos),
            Sprite {
                image: leaf_tex.clone(),
                color,
                custom_size: Some(Vec2::splat(size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6 + z_offset)),
            DespawnOnExit(AppState::InGame),
        ))
        .id();

    let petal_count = 4;
    for i in 0..petal_count {
        let angle = (i as f32 / petal_count as f32) * std::f32::consts::TAU + 0.3;
        let offset = Vec2::new(angle.cos(), angle.sin()) * size * 0.5;

        let petal_size = size * 0.7;
        commands.spawn((
            ChildOf(bud),
            Sprite {
                image: leaf_tex.clone(),
                color,
                custom_size: Some(Vec2::new(petal_size * 0.6, petal_size)),
                ..default()
            },
            Transform::from_translation(offset.extend(-0.02))
                .with_rotation(Quat::from_rotation_z(angle)),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum PreviewGrowthStage {
    Seedling,
    Half,
    Mature,
}

impl PreviewGrowthStage {
    fn fraction(self) -> f32 {
        match self {
            Self::Seedling => 0.1,
            Self::Half => 0.5,
            Self::Mature => 1.0,
        }
    }
}

/// Spawn a plant at a fixed growth stage for preview/headless rendering.
/// Revealed stem segments and leaf clusters are spawned immediately at full size.
#[allow(dead_code)]
pub fn spawn_plant_preview(
    commands: &mut Commands,
    species: PlantSpecies,
    stage: PreviewGrowthStage,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut RngWrapper,
    food_textures: &Res<FoodTextures>,
    plant_textures: Option<&Res<PlantTextures>>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    let growth_fraction = stage.fraction();
    match plant_style(species) {
        PlantStyle::Kelp => {
            let genome = genome_from_rng(rng);
            let phenotype = genome.decode();
            let p = &phenotype;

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
                        current_depth: ((p.max_depth as f32 * growth_fraction).ceil() as usize)
                            .max(1),
                        max_stems: p.max_stems,
                        stem_count: ((p.max_stems as f32 * growth_fraction).ceil() as usize).max(1),
                        growth_multiplier: 1.0,
                    },
                    PlantMaturity {
                        age: growth_fraction,
                        mature: growth_fraction >= 1.0,
                    },
                    crate::components::PlantGenome(genome.clone()),
                    crate::components::PlantPhenotype(phenotype.clone()),
                    BudTimer::default(),
                    orientation,
                ))
                .id();

            let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
            let stem_color = species_stem_color(species, p);
            spawn_base_block(
                commands,
                meshes,
                materials,
                root,
                pos,
                base_size,
                stem_color,
                0.55 + orientation.z_offset,
            );

            let mut skeleton = build_fan_l_system(species, p, &orientation, rng);
            let total_nodes = skeleton.nodes.len().saturating_sub(1);
            skeleton.grown_nodes = ((total_nodes as f32 * growth_fraction).ceil() as usize).max(1);
            let bud_color = species_bud_color(species, p);

            // Compute tips before moving skeleton into the entity.
            let (tips, _angles) = compute_node_world_transforms(pos, &skeleton);
            let visible_nodes: HashSet<usize> = bfs_reveal_order(&skeleton)
                .into_iter()
                .take(skeleton.grown_nodes)
                .collect();
            let tip_nodes: Vec<(usize, f32)> = (1..skeleton.nodes.len())
                .filter(|&i| {
                    visible_nodes.contains(&i)
                        && skeleton.nodes[i].is_tip
                        && skeleton.nodes[i].depth > 1
                })
                .map(|i| (i, skeleton.nodes[i].thickness))
                .collect();

            let node_entities = spawn_stem_hierarchy(
                commands,
                meshes,
                materials,
                root,
                pos,
                &skeleton,
                &counted_stems(&skeleton, 0.),
                stem_color,
                bud_color,
                orientation.z_offset,
            );
            finish_stem_growth(
                commands,
                pos,
                &skeleton,
                &node_entities,
                0.52 + orientation.z_offset,
            );
            commands
                .entity(root)
                .insert((skeleton, StemNodeEntities(node_entities)));

            let leaf_tex =
                plant_textures.map(|pt| species_leaf_texture(species, pt) as &Handle<Image>);
            for (i, thickness) in tip_nodes {
                spawn_leaf_cluster(
                    commands,
                    food_textures,
                    leaf_tex,
                    tips[i],
                    thickness * 1.5,
                    bud_color,
                    Some(root),
                    orientation.z_offset,
                    Some(i),
                    1.0,
                );
            }

            // Food bud at root.
            let bud_size = p.base_thickness * 0.5 + 1.5;
            spawn_bud(
                commands,
                meshes,
                materials,
                FoodBud {
                    remaining: p.bud_energy_max,
                    max_energy: p.bud_energy_max,
                    base_size: bud_size,
                    is_meat: false,
                    growth_rate: p.bud_growth_rate,
                    plant: Some(root),
                    attached_node: Some(0),
                    offset_along: 0.0,
                },
                pos,
                bud_size,
                bud_color,
                0.6 + orientation.z_offset,
            );
        }
        PlantStyle::Stalactite => {
            let genome = genome_from_rng(rng);
            let phenotype = genome.decode();
            let p = &phenotype;

            let orientation = new_stalactite_orientation(rng, 0.0);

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
                        current_depth: ((p.max_depth as f32 * growth_fraction).ceil() as usize)
                            .max(1),
                        max_stems: p.max_stems.min(12),
                        stem_count: ((p.max_stems.min(12) as f32 * growth_fraction).ceil()
                            as usize)
                            .max(1),
                        growth_multiplier: 1.0,
                    },
                    PlantMaturity {
                        age: growth_fraction,
                        mature: growth_fraction >= 1.0,
                    },
                    crate::components::PlantGenome(genome.clone()),
                    crate::components::PlantPhenotype(phenotype.clone()),
                    BudTimer::default(),
                    orientation,
                ))
                .id();

            let base_size = Vec2::new(tile_w * 0.9, tile_h * 0.9);
            let stem_color = species_stem_color(PlantSpecies::Stalactite, p);
            spawn_base_block(
                commands,
                meshes,
                materials,
                root,
                pos,
                base_size,
                stem_color,
                0.55 + orientation.z_offset,
            );

            let mut skeleton = build_stalactite_skeleton(p, &orientation, rng);
            let total_nodes = skeleton.nodes.len().saturating_sub(1);
            skeleton.grown_nodes = ((total_nodes as f32 * growth_fraction).ceil() as usize).max(1);
            let node_entities = spawn_stem_hierarchy(
                commands,
                meshes,
                materials,
                root,
                pos,
                &skeleton,
                &counted_stems(&skeleton, 0.),
                stem_color,
                stem_color,
                orientation.z_offset,
            );
            finish_stem_growth(
                commands,
                pos,
                &skeleton,
                &node_entities,
                0.52 + orientation.z_offset,
            );
            commands
                .entity(root)
                .insert((skeleton, StemNodeEntities(node_entities)));
        }
    }
}

/// Spawn test plants into the deterministic chambers as seedlings.
/// They grow over time via the normal `grow_l_systems` and `grow_stalactites`
/// systems, which now check for solid tiles before extending.
pub(crate) fn spawn_test_plants(
    commands: &mut Commands,
    settings: &Settings,
    _food_textures: &Res<FoodTextures>,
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
            PlantStyle::Stalactite => new_stalactite_orientation(rng, 0.0),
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
        spawn_base_block(
            commands,
            meshes,
            materials,
            root,
            pos,
            base_size,
            stem_color,
            0.55 + orientation.z_offset,
        );

        // Initial food bud.
        let bud_size = p.base_thickness * 0.5 + 1.5;
        spawn_bud(
            commands,
            meshes,
            materials,
            FoodBud {
                remaining: 0.0,
                max_energy: p.bud_energy_max,
                base_size: bud_size,
                is_meat: false,
                growth_rate: p.bud_growth_rate,
                plant: Some(root),
                attached_node: Some(0),
                offset_along: 0.0,
            },
            pos,
            bud_size,
            bud_color,
            0.6 + orientation.z_offset,
        );

        // Seedling visual structure: build a full skeleton and reveal only the
        // first few nodes. The normal growth systems extend the plant later.
        let stem_color = species_stem_color(species, p);
        let tip_color = species_bud_color(species, p);
        let mut skeleton = match plant_style(species) {
            PlantStyle::Kelp => build_full_l_system(species, p, &orientation, rng),
            PlantStyle::Stalactite => build_stalactite_skeleton(p, &orientation, rng),
        };
        let seedling_nodes = match plant_style(species) {
            PlantStyle::Kelp => skeleton.nodes.len().saturating_sub(1).min(2),
            PlantStyle::Stalactite => 1,
        };
        skeleton.grown_nodes = seedling_nodes;
        let node_entities = spawn_stem_hierarchy(
            commands,
            meshes,
            materials,
            root,
            pos,
            &skeleton,
            &counted_stems(&skeleton, 0.),
            stem_color,
            tip_color,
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
        meshes,
        materials,
        Color::srgb(0.35, 0.75, 0.40),
        44,
        11,
        true,
    );
    spawn_sca_test_plants(
        commands,
        settings,
        meshes,
        materials,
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
    spawn_base_block(
        commands,
        meshes,
        materials,
        Entity::PLACEHOLDER,
        root_pos.truncate(),
        Vec2::new(tile_w * 0.9, tile_h * 0.9),
        color,
        root_pos.z,
    );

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
    _food_textures: Res<FoodTextures>,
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
    let dt = time.delta_secs();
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
        let base_color = species_stem_color(*species, p);
        let tip_color = species_bud_color(*species, p);
        let render_z = 0.52 + orientation.z_offset;

        let node_count = skeleton.nodes.len();
        if skeleton.blocked_nodes.len() < node_count {
            skeleton.blocked_nodes.resize(node_count, false);
        }

        if node_entities.0.len() < node_count {
            node_entities.0.resize(node_count, Entity::PLACEHOLDER);
        }

        let mut grown_length: f32 = (1..skeleton.nodes.len())
            .filter(|&i| node_entities.0[i] != Entity::PLACEHOLDER)
            .map(|i| skeleton.nodes[i].length)
            .sum();

        while skeleton.grown_nodes < target {
            let Some(i) = next_stem(&skeleton, &node_entities.0) else {
                skeleton.grown_nodes = node_count - 1;
                break;
            };
            let node = &skeleton.nodes[i];
            let parent = node.parent.unwrap_or(0);
            let local_angle = node.local_angle;
            let length = node.length;
            let thickness = node.thickness;
            let depth = node.depth;
            let start = tips[parent];
            let end = tips[i];

            let proposed_length = grown_length + length;
            if proposed_length > MAX_PLANT_TOTAL_LENGTH {
                mark_node_blocked(&mut skeleton, i);
                continue;
            }
            grown_length = proposed_length;

            let samples = 3usize;
            let mut hit = false;
            for s in 0..=samples {
                let t = s as f32 / samples as f32;
                let pos = start.lerp(end, t);
                let (tx, ty) = grid.world_to_tile(pos, world_width, world_height);
                let kind = grid.tile(tx, ty).kind;
                if kind.is_solid() || kind == TileKind::Air {
                    hit = true;
                    break;
                }
            }
            if hit {
                mark_node_blocked(&mut skeleton, i);
                continue;
            }

            let dir = (end - start).normalize_or_zero();
            let mid = start + dir * (length * 0.5);
            let world_angle = dir.to_angle();
            // Depth-based color: root = base_color, tips = tip_color.
            let max_d = skeleton
                .nodes
                .iter()
                .map(|n| n.depth)
                .max()
                .unwrap_or(1)
                .max(1);
            let t = depth as f32 / max_d as f32;
            let lerp = |a: f32, b: f32| a + (b - a) * t;
            let [br, bg, bb, _] = base_color.to_linear().to_f32_array();
            let [tr, tg, tb, _] = tip_color.to_linear().to_f32_array();
            let mid_c = Color::linear_rgb(lerp(br, tr), lerp(bg, tg), lerp(bb, tb));
            let seg_base = {
                let [r, g, b, _] = mid_c.to_linear().to_f32_array();
                Color::linear_rgb(
                    (r * 0.92).min(1.0),
                    (g * 0.92).min(1.0),
                    (b * 0.92).min(1.0),
                )
            };
            let seg_tip = {
                let [r, g, b, _] = mid_c.to_linear().to_f32_array();
                Color::linear_rgb(
                    (r * 1.06).min(1.0),
                    (g * 1.06).min(1.0),
                    (b * 1.06).min(1.0),
                )
            };
            let entity = spawn_stem_segment_entity(
                &mut commands,
                &mut meshes,
                &mut materials,
                plant_entity,
                i,
                local_angle,
                length,
                thickness,
                depth,
                seg_base,
                seg_tip,
                mid,
                world_angle,
                render_z + depth as f32 * 0.0001,
            );
            node_entities.0[i] = entity;

            // Spawn a small glow food bud at the tip.
            let glow_bud_size = thickness * 0.5 + 1.0;
            let glow_bud_entity = spawn_bud(
                &mut commands,
                &mut meshes,
                &mut materials,
                FoodBud {
                    remaining: 0.0,
                    max_energy: p.bud_energy_max,
                    base_size: glow_bud_size,
                    is_meat: false,
                    growth_rate: p.bud_growth_rate,
                    plant: Some(plant_entity),
                    attached_node: Some(i),
                    offset_along: 1.0,
                },
                end,
                glow_bud_size,
                tip_color,
                0.6 + orientation.z_offset,
            );
            if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
                commands
                    .entity(glow_bud_entity)
                    .insert(make_food_cluster(p.bud_energy_max, glow_bud_size));
            }

            skeleton.grown_nodes += 1;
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
    light: Res<LightGrid>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut timings: ResMut<SystemTimings>,
    food_textures: Res<FoodTextures>,
    plant_textures: Option<Res<PlantTextures>>,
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
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let rock = Rock::new(&grid, Vec2::new(world_width, world_height));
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

        let (mut tips, mut angles) = compute_node_world_transforms(root_pos.0, &skeleton);
        let stem_color = species_stem_color(*species, p);
        let tip_color = species_bud_color(*species, p);
        let render_z = 0.52 + orientation.z_offset;

        let node_count = skeleton.nodes.len();
        if skeleton.blocked_nodes.len() < node_count {
            skeleton.blocked_nodes.resize(node_count, false);
        }

        if node_entities.0.len() < node_count {
            node_entities.0.resize(node_count, Entity::PLACEHOLDER);
        }

        let mut grown_length: f32 = (1..skeleton.nodes.len())
            .filter(|&i| node_entities.0[i] != Entity::PLACEHOLDER)
            .map(|i| skeleton.nodes[i].length)
            .sum();

        while skeleton.grown_nodes < target {
            let Some(i) = next_stem(&skeleton, &node_entities.0) else {
                skeleton.grown_nodes = node_count - 1;
                break;
            };
            let node = &skeleton.nodes[i];
            let parent = node.parent.unwrap_or(0);
            let start = tips[parent];
            let mut length = node.length;
            let thickness = node.thickness;
            let depth = node.depth;
            let is_tip = node.is_tip;
            // Probe both sides only when a new segment is due. Prefer the
            // inherited heading, then bend around occupied tiles.
            let heading = angles[parent] + node.local_angle;
            let (ahead, _) = leaf_reach(*species, p.branch_spread, is_tip);
            let clear = |angle: f32, length: f32| {
                let step = Vec2::from_angle(angle) * length;
                stem_fits(&rock, start, angle, length, thickness, ahead)
                    && (1..=4).all(|k| {
                        let (x, y) = grid.world_to_tile(
                            start + step * (k as f32 / 4.),
                            world_width,
                            world_height,
                        );
                        grid.tile(x, y).kind.is_water()
                    })
            };
            // Evaluate only on emergence. Directional plasticity uses inherited
            // preferences, with a small penalty for departing from the axis.
            let mut best = None;
            // In a tight place the segment stays short, leaves and all.
            for share in [1., 0.6, 0.35] {
                if best.is_some() {
                    break;
                }
                length = node.length * share;
                for delta in [0., 0.32, -0.32, 0.68, -0.68, 1.12, -1.12] {
                    let angle = heading + delta;
                    if !clear(angle, length) {
                        continue;
                    }
                    let tip = start + Vec2::from_angle(angle) * length;
                    let (x, y) = grid.world_to_tile(tip, world_width, world_height);
                    let tile = grid.tile(x, y);
                    let irradiance = light.light(x, y).spectrum.bands.iter().sum::<f32>();
                    let chemical = (tile.h2s * (1. - p.chemosynthesis_preference)
                        + tile.ch4 * p.chemosynthesis_preference)
                        .clamp(0., 5.)
                        / 5.;
                    let score = plant_growth_budget(p, tile, irradiance)
                        + 0.3 * p.chemosynthesis_efficiency * chemical
                        - 0.06 * delta.abs();
                    if best.is_none_or(|(old, _)| score > old) {
                        best = Some((score, angle));
                    }
                }
            }
            let Some((_, angle)) = best else {
                mark_node_blocked(&mut skeleton, i);
                continue;
            };
            angles[i] = angle;
            let local_angle = angle - angles[parent];
            skeleton.nodes[i].local_angle = local_angle;
            skeleton.nodes[i].length = length;
            let end = start + Vec2::from_angle(angle) * length;
            tips[i] = end;

            let proposed_length = grown_length + length;
            if proposed_length > MAX_PLANT_TOTAL_LENGTH {
                mark_node_blocked(&mut skeleton, i);
                continue;
            }
            grown_length = proposed_length;

            let dir = (end - start).normalize_or_zero();
            let mid = start + dir * (length * 0.5);
            let world_angle = dir.to_angle();
            // Depth-based color: root = stem_color, tips = tip_color.
            let max_d = skeleton
                .nodes
                .iter()
                .map(|n| n.depth)
                .max()
                .unwrap_or(1)
                .max(1);
            let t = depth as f32 / max_d as f32;
            let lerp = |a: f32, b: f32| a + (b - a) * t;
            let [sr, sg, sb, _] = stem_color.to_linear().to_f32_array();
            let [tr, tg, tb, _] = tip_color.to_linear().to_f32_array();
            let mid_c = Color::linear_rgb(lerp(sr, tr), lerp(sg, tg), lerp(sb, tb));
            let seg_base = {
                let [r, g, b, _] = mid_c.to_linear().to_f32_array();
                Color::linear_rgb(
                    (r * 0.92).min(1.0),
                    (g * 0.92).min(1.0),
                    (b * 0.92).min(1.0),
                )
            };
            let seg_tip = {
                let [r, g, b, _] = mid_c.to_linear().to_f32_array();
                Color::linear_rgb(
                    (r * 1.06).min(1.0),
                    (g * 1.06).min(1.0),
                    (b * 1.06).min(1.0),
                )
            };
            let entity = spawn_stem_segment_entity(
                &mut commands,
                &mut meshes,
                &mut materials,
                plant_entity,
                i,
                local_angle,
                length,
                thickness,
                depth,
                seg_base,
                seg_tip,
                mid,
                world_angle,
                render_z + depth as f32 * 0.0001,
            );
            node_entities.0[i] = entity;

            // Leaf / bud cluster at the tip of terminal segments (skip if blocked by wall).
            if is_tip && depth > 1 {
                let leaf_tex = plant_textures
                    .as_ref()
                    .map(|pt| species_leaf_texture(*species, pt) as &Handle<Image>);
                spawn_leaf_cluster(
                    &mut commands,
                    &food_textures,
                    leaf_tex,
                    end,
                    thickness * 1.5,
                    tip_color,
                    Some(plant_entity),
                    orientation.z_offset,
                    Some(i),
                    1.0,
                );
            }

            skeleton.grown_nodes += 1;
            growth.current_depth = skeleton.grown_nodes;
        }

        growth.stem_count = skeleton.grown_nodes;
    }
    timings.record("plant_grow_l_systems", _start.elapsed());
}

fn despawn_depleted_buds(
    mut commands: Commands,
    mut timings: ResMut<SystemTimings>,
    query: Query<(Entity, &FoodBud)>,
) {
    let start = std::time::Instant::now();
    for (entity, bud) in &query {
        if bud.remaining <= 0. && bud.growth_rate == 0. {
            commands.entity(entity).try_despawn();
        }
    }
    timings.record("plant_despawn_buds", start.elapsed());
}

// Model units. Light and chemical uptake compete for the same local pool.
// A glow incurs a cost. It cannot power growth in a dark, depleted tile.
fn assimilate(
    meter: &mut Meter,
    tile: &mut crate::world::Tile,
    [h2s, ch4]: &mut [f32; 2],
    (demand, room): (f32, f32),
    rates: [f32; 3],
) -> f32 {
    let [photo, sulfur, methane] = rates;
    let supply = photo + sulfur + methane;
    if supply <= 0. || demand <= 0. || room <= 0. {
        return 0.;
    }
    let request = demand * supply.min(1.) / supply;
    let photo = photo * request;
    let sulfur = (sulfur * request).min(h2s.max(0.) / 0.03);
    let methane = (methane * request).min(ch4.max(0.) / 0.03);
    let total = photo + sulfur + methane;
    if total <= 0. {
        return 0.;
    }
    let actual = total
        .min(room)
        .min(tile.nutrients.max(0.) / NUTRIENT_COST)
        .min(tile.co2.max(0.) / CARBON_COST);
    let fraction = actual / total;
    let before = tile.nutrients;
    tile.nutrients = (tile.nutrients - actual * NUTRIENT_COST).max(0.);
    meter.change(Nutrient, "plant uptake", before, tile.nutrients);
    tile.co2 = (tile.co2 - actual * CARBON_COST).max(0.);
    *h2s = (*h2s - sulfur * fraction * 0.03).max(0.);
    *ch4 = (*ch4 - methane * fraction * 0.03).max(0.);
    meter.change(Bud, "photosynthesis", 0., photo * fraction);
    meter.change(Bud, "chemical growth", photo * fraction, actual);
    tile.oxygen = (tile.oxygen + photo * fraction * 0.08).min(20.);
    actual
}

/// Nutrients that one unit of a plant's energy was made from.
const NUTRIENT_COST: f32 = 0.02;

/// Carbon dioxide taken up for it, in mg/L.
const CARBON_COST: f32 = 0.05;

/// Give the nutrients and carbon in `energy` back to the water. Rock takes none,
/// and what a full tile cannot hold is lost.
fn dissolve(meter: &mut Meter, grid: &mut WorldGrid, (x, y): (usize, usize), energy: f32) {
    if energy > 0. && grid.tile(x, y).kind.is_water() {
        // A plant holds less matter for its energy than other life.
        let matter = energy * NUTRIENT_COST;
        let worth = matter * crate::microbes::NUTRIENT_YIELD;
        let eaten = grid.leave_edible(meter, (x, y), "plant remains", worth);
        let tile = grid.tile_mut(x, y);
        tile.co2 = (tile.co2 + energy * CARBON_COST).min(5.);
        if eaten {
            return;
        }
        let before = tile.nutrients;
        let raw = before + energy * NUTRIENT_COST;
        tile.nutrients = raw.min(before.max(1.));
        meter.credit(Nutrient, "plant remains", before, raw, tile.nutrients);
    }
}

fn bud_growth_system(
    mut meter: Meter,
    time: Res<Time>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    light_grid: Res<LightGrid>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<(&mut FoodBud, &Position)>,
    plants: Query<(&PlantPhenotype, &Position), Without<FoodBud>>,
    // Where each plant takes gas from on this tick.
    mut roots: Local<bevy::ecs::entity::EntityHashMap<usize>>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let width = grid.width;
    roots.clear();
    for (mut bud, pos) in query.iter_mut() {
        if bud.growth_rate <= 0.0 || bud.remaining >= bud.max_energy {
            continue;
        }
        let Some((plant, (phenotype, at))) = bud.plant.and_then(|e| Some((e, plants.get(e).ok()?)))
        else {
            continue;
        };
        let root = *roots.entry(plant).or_insert_with(|| {
            let (x, y) = grid.world_to_tile(at.0, world_width, world_height);
            gas_source(&phenotype.0, &grid, x, y)
        });
        let source = grid.tile(root % width, root / width);
        let mut gas = [source.h2s, source.ch4];
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile_mut(tx, ty);
        let light_sum = light_grid.light(tx, ty).spectrum.bands.iter().sum::<f32>();

        let p = &phenotype.0;
        let sources = energy_sources(p, light_sum, gas[0], gas[1]);
        let fit = plant_growth_budget(p, tile, light_sum);
        let demand = bud.growth_rate * dt * fit * (1. - 0.15 * p.bioluminescence);
        let growth = assimilate(
            &mut meter,
            tile,
            &mut gas,
            (demand, bud.max_energy - bud.remaining),
            sources,
        );
        let source = grid.tile_mut(root % width, root / width);
        [source.h2s, source.ch4] = gas;
        let before = bud.remaining;
        bud.remaining += growth;
        meter.rounding(Bud, before, growth);
    }
    timings.record("plant_bud_growth", _start.elapsed());
}

/// Apply environmental stress to plants based on their tolerance traits.
/// Plants outside their preferred environmental range suffer growth penalties
/// and may die if conditions are too extreme. Every plant dies at its greatest
/// age, which makes room for the young. One that finds neither light nor
/// chemicals starves once its reserve is gone. The fruit it leaves dissolves.
fn environmental_filtering_system(
    mut meter: Meter,
    time: Res<Time>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    mut commands: Commands,
    mut timings: ResMut<SystemTimings>,
    mut plant_query: Query<(
        Entity,
        &Position,
        &PlantPhenotype,
        &mut PlantGrowth,
        Has<crate::passages::Uprooted>,
    )>,
    base_query: Query<(Entity, &PlantBase)>,
    stem_query: Query<(Entity, &StemSegment)>,
    bud_query: Query<(Entity, &FoodBud, &Position, Has<Inedible>)>,
    glow_query: Query<(Entity, &PlantGlow)>,
) {
    let _start = std::time::Instant::now();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    // A `HashSet` would despawn in random order. Freed ids are given out again, so
    // two runs of one seed would part when two plants die in one tick.
    let mut to_kill = bevy::ecs::entity::EntityHashSet::default();
    for (entity, pos, phenotype, mut growth, uprooted) in plant_query.iter_mut() {
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile(tx, ty);

        // Calculate environmental stress factors (0 = perfect, 1 = lethal)
        let temp_stress = calculate_temperature_stress(
            tile.temperature,
            phenotype.0.temperature_preference,
            phenotype.0.temperature_tolerance,
        );
        let pressure_stress = calculate_pressure_stress(tile.depth, phenotype.0.pressure_tolerance);
        let light_stress = calculate_light_stress(
            tile.depth,
            phenotype.0.light_preference,
            phenotype.0.photosynthesis_efficiency,
        );
        let chemical_stress =
            calculate_chemical_stress(tile.h2s, tile.ch4, phenotype.0.chemosynthesis_efficiency);

        // Combined stress (weighted average)
        let total_stress = (temp_stress * 0.3
            + pressure_stress * 0.2
            + light_stress * 0.3
            + chemical_stress * 0.2)
            .clamp(0.0, 1.0);

        // Apply stress penalties
        if total_stress > 0.3 {
            // Reduce growth rate under stress
            growth.growth_multiplier = (1.0 - total_stress).max(0.1);
        } else {
            growth.growth_multiplier = 1.0;
        }

        // Kill plant if stress is too high
        let age = growth.age;
        let look = age % HUNGER_CHECK < time.delta_secs();
        let starved =
            look && age >= RESERVE && livelihood(&phenotype.0, &grid, tx, ty) < LEAST_LIVELIHOOD;
        if uprooted || total_stress > 0.9 || starved || age >= phenotype.0.max_age {
            to_kill.insert(entity);
        }
    }
    if to_kill.is_empty() {
        timings.record("environmental_filtering", _start.elapsed());
        return;
    }

    for (e, glow) in &glow_query {
        if to_kill.contains(&glow.plant) {
            commands.entity(e).despawn();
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
    for (e, bud, pos, decorative) in bud_query.iter() {
        if bud.plant.is_some_and(|p| to_kill.contains(&p)) {
            if !decorative {
                meter.change(Bud, "plant death", bud.remaining, 0.);
                let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
                dissolve(&mut meter, &mut grid, (tx, ty), bud.remaining);
            }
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
    }
    .clamp(0.0, 1.0)
}

/// Calculate pressure stress based on depth tolerance
fn calculate_pressure_stress(depth: f32, tolerance: f32) -> f32 {
    // Tolerance 0 = shallow only (0-50m), 1 = deep-adapted (0-500m)
    let max_depth = 50.0 + tolerance * 450.0;
    if depth > max_depth {
        (depth - max_depth) / 500.0
    } else {
        0.0
    }
    .clamp(0.0, 1.0)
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
    }
    .clamp(0.0, 1.0)
}

/// Joints that carry buds, oldest first. They are spread evenly along the
/// order of growth, so fruiting follows the shoot from its base to its tip.
/// Joints not grown yet, or that never will, are left out.
fn bud_sites(skeleton: &StemSkeleton, stems: &StemNodeEntities, count: usize) -> Vec<usize> {
    let open = |i: &usize| {
        stems.0.get(*i).is_some_and(|e| *e != Entity::PLACEHOLDER)
            && !skeleton.blocked_nodes.get(*i).copied().unwrap_or(false)
    };
    let order = emergence_order(skeleton);
    let stride = order.len().div_ceil(count.max(1)).max(1);
    let sites: Vec<_> = order
        .iter()
        .skip(stride / 2)
        .step_by(stride)
        .copied()
        .filter(open)
        .collect();
    // A plant hemmed in by rock may never reach its first joint.
    if sites.is_empty() && skeleton.grown_nodes + 1 >= skeleton.nodes.len() {
        return vec![order.into_iter().find(|i| open(i)).unwrap_or(0)];
    }
    sites
}

/// Open the next bud of each plant. A joint bears one bud at a time, and the
/// oldest empty joint goes first.
fn continuous_budding(
    mut meter: Meter,
    time: Res<Time>,
    mut commands: Commands,
    settings: Res<Settings>,
    _food_textures: Res<FoodTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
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
            &StemNodeEntities,
        ),
        With<Plant>,
    >,
    bud_query: Query<&FoodBud, Without<Inedible>>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    let mut rng_wrapper = RngWrapper::SimRng(rng);

    // Joints in use. Filled only on ticks when some plant is due.
    let mut taken: Option<std::collections::HashSet<(Entity, usize)>> = None;

    for (plant_entity, mut timer, species, phenotype, plant_pos, orientation, skeleton, stems) in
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

        if skeleton.nodes.is_empty() || stems.0.len() != skeleton.nodes.len() {
            continue;
        }
        let taken = taken.get_or_insert_with(|| {
            bud_query
                .iter()
                .filter_map(|bud| Some((bud.plant?, bud.attached_node?)))
                .collect()
        });
        let site = bud_sites(skeleton, stems, timer.max_active_buds)
            .into_iter()
            .find(|&i| !taken.contains(&(plant_entity, i)));

        let mut new_buds = 0usize;
        if let Some(node_idx) = site {
            let (tips, _) = compute_node_world_transforms(plant_pos.0, skeleton);
            let (offset, pos) = (1.0, tips[node_idx]);

            // Skip if the attachment position is inside a solid tile.
            if grid.is_solid_at(pos, world_width, world_height) {
                timer.roll_next(&mut rng_wrapper);
                continue;
            }

            // Drip nutrients into nearby water tiles from this attachment point.
            let (nx, ny) = grid.world_to_tile(pos, world_width, world_height);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let tx = (nx as i32 + dx).max(0) as usize;
                    let ty = (ny as i32 + dy).max(0) as usize;
                    if tx < grid.width && ty < grid.height {
                        let tile = grid.tile_mut(tx, ty);
                        if tile.kind.is_water() {
                            let before = tile.nutrients;
                            tile.nutrients = (tile.nutrients + p.nutrient_drip * dt).min(1.0);
                            meter.credit(
                                Nutrient,
                                "plant drip",
                                before,
                                before + p.nutrient_drip * dt,
                                tile.nutrients,
                            );
                        }
                    }
                }
            }

            let bud_color = species_bud_color(*species, p);
            let bud_size = p.base_thickness * 0.5
                + match species {
                    PlantSpecies::Stalactite => 0.5,
                    _ => 1.0,
                };
            let bud_entity = spawn_bud(
                &mut commands,
                &mut meshes,
                &mut materials,
                FoodBud {
                    remaining: 0.0,
                    max_energy: p.bud_energy_max,
                    base_size: bud_size,
                    is_meat: false,
                    growth_rate: p.bud_growth_rate,
                    plant: Some(plant_entity),
                    attached_node: Some(node_idx),
                    offset_along: offset,
                },
                pos,
                bud_size,
                bud_color,
                0.6 + orientation.z_offset,
            );
            if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
                commands
                    .entity(bud_entity)
                    .insert(make_food_cluster(p.bud_energy_max, bud_size));
            }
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

/// Turn from an angle that meets rock toward the one the stem grew at, and stop
/// where it first fits. It moves smoothly as the target does. Where the stem it
/// grows on has moved too far for that, take the nearest angle that fits.
fn lean_back(wanted: f32, home: f32, fits: impl Fn(f32) -> bool) -> Option<f32> {
    use std::f32::consts::{PI, TAU};
    let mut turn = (home - wanted + PI).rem_euclid(TAU) - PI;
    if !fits(wanted + turn) {
        let near = (1..=20)
            .flat_map(|k| [0.1, -0.1].map(|step| step * k as f32 * turn.signum()))
            .find(|t| fits(wanted + t));
        turn = near?;
    }
    let (mut blocked, mut free) = (0., 1.);
    for _ in 0..6 {
        let middle = 0.5 * (blocked + free);
        if fits(wanted + turn * middle) {
            free = middle;
        } else {
            blocked = middle;
        }
    }
    Some(wanted + turn * free)
}

/// What one segment asks for this tick.
#[derive(Default, Clone, Copy)]
struct Reach {
    bend: f32,
    /// How easily it bends, 0 for a rigid one.
    give: f32,
    length: f32,
    /// How far leaves stick out past the tip and to the side, in lengths.
    ahead: f32,
    side: f32,
}

/// Angle and tip of every segment of one plant.
#[derive(Default)]
struct Pose {
    reach: Vec<Reach>,
    angles: Vec<f32>,
    tips: Vec<Vec2>,
}

impl Pose {
    /// Ask every segment to follow the swell and the current.
    fn ask(&mut self, skeleton: &StemSkeleton, swell: f32, lean: f32) {
        for (i, node) in skeleton.nodes.iter().enumerate().skip(1) {
            let reach = &mut self.reach[i];
            // Depth makes tips sway more while the base stays nearly rigid.
            let depth_factor = (node.depth as f32 * 0.6).min(2.5);
            let amp = 0.042 * reach.give * depth_factor;
            let phase = swell - node.depth as f32 * 0.45 + (i % 3) as f32 * 0.2;
            let primary = phase.sin() * amp;
            let secondary = (phase * 1.7 + 1.3).sin() * amp * 0.35;
            // Joints share the lean and children inherit it, so it cannot pile up.
            let share = if node.depth <= LEAN_JOINTS { 1. } else { 0. };
            reach.bend = primary + secondary + lean * reach.give * share / LEAN_JOINTS as f32;
        }
    }

    /// Bend a plant by `share` of what its segments ask for. A segment that
    /// meets rock leans back toward the place it grew at. Where its stem has
    /// carried it so far that there is no room even there, `look` returns false.
    /// Otherwise it takes the nearest angle that fits.
    fn walk(
        &mut self,
        root: Vec2,
        skeleton: &StemSkeleton,
        rock: Option<&Rock>,
        grown: &mut Option<Vec<Vec2>>,
        share: f32,
        look: bool,
    ) -> bool {
        self.angles[0] = 0.;
        self.tips[0] = root;
        for (i, node) in skeleton.nodes.iter().enumerate().skip(1) {
            let parent = node.parent.unwrap_or(0);
            let (reach, base) = (self.reach[i], self.tips[parent]);
            let mut angle = self.angles[parent] + node.local_angle + reach.bend * share;
            let room = reach.length * (1. + reach.ahead.max(reach.side)) + node.thickness;
            if let Some(rock) = rock
                && reach.length > 0.
                && !rock.open(base, room)
            {
                let fits = |base, angle, bare| {
                    let (wide, ahead) = if bare {
                        (0., 0.)
                    } else {
                        (node.thickness, reach.ahead)
                    };
                    stem_fits(rock, base, angle, reach.length, wide, ahead)
                };
                if !fits(base, angle, false) {
                    let grown = grown
                        .get_or_insert_with(|| compute_node_world_transforms(root, skeleton).0);
                    let first = (grown[i] - grown[parent]).to_angle();
                    let home = (grown[i] - base).to_angle();
                    // Where it grew squeezed, it is enough that the bare stem fits.
                    let bare = !fits(grown[parent], first, false);
                    if bare && fits(base, angle, true) {
                        // Nothing to do.
                    } else if look && !fits(base, home, bare) {
                        if fits(grown[parent], first, bare) {
                            return false;
                        }
                        angle = home;
                    } else {
                        angle = lean_back(angle, home, |angle| fits(base, angle, bare))
                            .or_else(|| lean_back(angle, home, |angle| fits(base, angle, true)))
                            .unwrap_or(home);
                    }
                }
            }
            self.angles[i] = angle;
            self.tips[i] = base + Vec2::from_angle(angle) * reach.length;
        }
        true
    }

    /// Largest share of its full movement that a plant can make without any part
    /// getting stuck beside rock. Found by trying swells and currents once it is
    /// full grown. Were stuck segments to look for room on their own at each
    /// moment, they would jump from one gap to another.
    fn room_to_sway(
        &mut self,
        root: Vec2,
        skeleton: &StemSkeleton,
        rock: &Rock,
        flows: bool,
    ) -> f32 {
        let mut grown = None;
        for (reach, node) in self.reach.iter_mut().zip(&skeleton.nodes) {
            reach.length = node.length;
        }
        let leans: &[f32] = if flows {
            &[0., -1., 1., -0.5, 0.5]
        } else {
            &[0.]
        };
        let mut share = 1.;
        for lean in leans {
            for k in 0..24 {
                self.ask(skeleton, k as f32 * 0.83, lean * MOST_LEAN);
                while !self.walk(root, skeleton, Some(rock), &mut grown, share, true) {
                    share -= 0.125;
                    if share <= 0. {
                        return 0.;
                    }
                }
            }
        }
        share
    }
}

#[derive(Default)]
struct Room {
    /// Stands for the lengths and angles of all segments.
    shape: u64,
    root: Vec2,
    reach: f32,
    share: f32,
}

/// How far each plant can move, kept until rock near it changes. It follows from
/// saved things only, so a loaded ocean finds the same.
#[derive(Default)]
struct Rooms {
    share: bevy::ecs::entity::EntityHashMap<Room>,
    rings: Vec<u8>,
}

impl Rooms {
    fn forget_where_rock_changed(&mut self, rock: &Rock) {
        if self.rings == rock.rings() {
            return;
        }
        if self.rings.len() == rock.rings().len() {
            let changed = (0..self.rings.len()).filter(|i| self.rings[*i] != rock.rings()[*i]);
            let changed: Vec<Vec2> = changed.map(|i| rock.middle(i)).collect();
            self.share.retain(|_, room| {
                // Leaves stick out a little past the last tip.
                let far = room.reach * 1.5 + 40.;
                changed.iter().all(|at| at.distance(room.root) > far)
            });
        } else {
            self.share.clear();
        }
        self.rings.clear();
        self.rings.extend_from_slice(rock.rings());
    }
}

/// Joints from the root that share the lean of a plant in a current.
const LEAN_JOINTS: usize = 5;
/// Most a fully flexible plant leans, in radians. Beyond this it lies flat and
/// the water passes over it.
const MOST_LEAN: f32 = 1.1;
/// Water speed that gives half of it, in world units per second. It stands for
/// about 1 cm/s. An assumption: no measurement was found for plants this small.
const HALF_LEAN: f32 = 4.0;

/// Turn of a plant growing along `up` in water moving at `flow`. Drag grows with
/// the square of the speed, and only the part across the stem bends it.
fn current_lean(up: Vec2, flow: Vec2) -> f32 {
    let across = up.perp_dot(flow);
    let drag = across * across.abs() / (HALF_LEAN * HALF_LEAN);
    MOST_LEAN * drag / (1. + drag.abs())
}

/// Share of its area that a leaf turns to the water. An assumption: a leaf
/// facing every way equally shows half, and one that trails in the flow less.
const LEAF_FACING: f32 = 0.25;

/// Tell the water where plants stand, so that they slow it. Counts segments that
/// have sprouted, at full size and upright. Their sway would change it little,
/// and leaving it out means a loaded ocean finds the same.
pub(crate) fn stand_in_currents(
    currents: Option<ResMut<Currents>>,
    grid: Res<WorldGrid>,
    settings: Res<Settings>,
    plants: Query<(
        &Position,
        &StemSkeleton,
        &StemNodeEntities,
        Option<&PlantSpecies>,
    )>,
    mut spots: Local<(Vec<Vec2>, Vec<f32>)>,
    mut timings: ResMut<SystemTimings>,
) {
    let start = std::time::Instant::now();
    let Some(mut currents) = currents.filter(|c| c.turns_next()) else {
        return;
    };
    let world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let tile = world / Vec2::new(grid.width as f32, grid.height as f32);
    let stand = currents.stand();
    stand.clear(grid.width * grid.height);
    let mut add = |at: Vec2, area: Vec2| {
        let area = area / (tile.x * tile.y);
        if at.abs().cmplt(world * 0.5).all() {
            let (x, y) = grid.world_to_tile(at, world.x, world.y);
            stand.add(y * grid.width + x, area.to_array());
        }
    };
    let (tips, angles) = &mut *spots;
    for (root, skeleton, stems, species) in &plants {
        let species = species.copied().unwrap_or(PlantSpecies::Kelp);
        tips.clear();
        tips.push(root.0);
        angles.clear();
        angles.push(0.);
        for (i, node) in skeleton.nodes.iter().enumerate().skip(1) {
            let parent = node.parent.unwrap_or(0);
            let angle = angles[parent] + node.local_angle;
            let along = Vec2::from_angle(angle) * node.length;
            let (base, tip) = (tips[parent], tips[parent] + along);
            tips.push(tip);
            angles.push(angle);
            if stems.0.get(i).is_none_or(|e| *e == Entity::PLACEHOLDER) {
                continue;
            }
            // Leaf area as drawn, in squares of the segment's length.
            let leaves = match species {
                PlantSpecies::Kelp | PlantSpecies::Glowfern => 0.7,
                PlantSpecies::Tubeworm if node.is_tip => 1.,
                PlantSpecies::Tubeworm | PlantSpecies::Stalactite => 0.,
            } * LEAF_FACING
                * node.length
                * node.length;
            // Sideways flow meets the height of a stem, rising flow its breadth.
            let stem = along.abs().yx() * stem_width(species, node.length, node.thickness);
            for (at, part) in [(0.25, 0.5), (0.75, 0.5)] {
                add(base.lerp(tip, at), stem * part);
            }
            if leaves > 0. {
                let aside = along.perp() * 0.4;
                for (at, part) in [(Vec2::ZERO, 0.5), (aside, 0.25), (-aside, 0.25)] {
                    add(base.lerp(tip, 0.6) + at, Vec2::splat(leaves * part));
                }
            }
        }
    }
    timings.record("plant_drag", start.elapsed());
}

/// Turns between looks at the room a resting leaf has. Only drawing uses it.
const LEAF_REST: usize = 6;

/// Share of its life in which a plant wilts.
const WILTING: f32 = 0.08;

/// How far a plant is open, from 1 down to a fifth at the end of its life.
fn wilt(age: f32, most: f32) -> f32 {
    ((1. - age / most) / WILTING).clamp(0.2, 1.)
}

/// Update stem transforms from the skeleton with per-segment bending, and move
/// attached food buds so they follow their parent segment. Stems stop at rock
/// and lean back toward the place they grew in.
fn sway_stems(
    (stats, grid, settings, currents): (
        Res<SimStats>,
        Option<Res<WorldGrid>>,
        Option<Res<Settings>>,
        Option<Res<Currents>>,
    ),
    (mut pose, mut rooms): (Local<Pose>, Local<Rooms>),
    mut attached: Local<bevy::ecs::entity::EntityHashMap<Vec<Entity>>>,
    time: Res<Time>,
    mut timings: ResMut<SystemTimings>,
    plant_query: Query<
        (
            Entity,
            &Position,
            &PlantPhenotype,
            &PlantOrientation,
            &StemSkeleton,
            &StemNodeEntities,
            Option<&PlantSpecies>,
            Option<&PlantGrowth>,
        ),
        With<Plant>,
    >,
    mut params: ParamSet<(
        Query<(&StemSegment, &mut Transform, Option<&mut StemGrowth>), Without<FoodBud>>,
        Query<
            (Entity, &FoodBud, &mut Transform, &mut Position),
            (Without<StemSegment>, Without<Plant>),
        >,
    )>,
) {
    let _start = std::time::Instant::now();
    let t = stats.elapsed;
    // Reuse per-plant buckets. Only attached buds are visited during each bend.
    attached.retain(|plant, buds| {
        buds.clear();
        plant_query.contains(*plant)
    });
    for (entity, bud, _, _) in params.p1().iter() {
        if let Some(plant) = bud.plant
            && bud.attached_node.is_some()
        {
            attached.entry(plant).or_default().push(entity);
        }
    }
    let dt = time.delta_secs();
    let beat = (t * 60.) as usize;
    let rock = grid
        .as_ref()
        .zip(settings.as_ref())
        .map(|(grid, settings)| {
            let sim = &settings.simulation;
            Rock::new(grid, Vec2::new(sim.world_width, sim.world_height))
        });
    let flow = currents
        .as_ref()
        .filter(|currents| currents.enabled)
        .zip(settings.as_ref());
    rooms.share.retain(|plant, _| plant_query.contains(*plant));
    if let Some(rock) = &rock {
        rooms.forget_where_rock_changed(rock);
    }

    for (
        plant_entity,
        root_pos,
        phenotype,
        orientation,
        skeleton,
        node_entities,
        species,
        growth,
    ) in plant_query.iter()
    {
        let open = growth.map_or(1., |g| wilt(g.age, phenotype.0.max_age));
        // A full-grown plant moves slowly enough for every second tick.
        let still = skeleton.grown_nodes + 1 >= skeleton.nodes.len();
        if still && !(beat + root_pos.0.x.abs() as usize).is_multiple_of(2) {
            continue;
        }
        let dt = if still { 2. * dt } else { dt };
        let species = species.copied().unwrap_or(PlantSpecies::Kelp);
        let p = &phenotype.0;
        if skeleton.nodes.is_empty() || node_entities.0.len() != skeleton.nodes.len() {
            continue;
        }

        // Compute a bend angle for every node. Each segment accumulates its
        // parent's angle, so branches sway independently as a chain.
        // Reuse capacity across plants and ticks.
        let count = skeleton.nodes.len();
        pose.reach.clear();
        pose.reach.resize(count, Reach::default());
        pose.angles.resize(count, 0.);
        pose.tips.resize(count, Vec2::ZERO);
        let flexibility = p.flexibility.clamp(0.0, 1.0);
        // A swell moves neighbours together and reaches the tips last.
        let swell = t * 1.1 - root_pos.0.x * 0.012 + orientation.base_angle * 0.5;
        let lean = flow.map_or(0., |(currents, settings)| {
            let up = Vec2::from_angle(skeleton.nodes.get(1).map_or(0., |n| n.local_angle));
            let sim = &settings.simulation;
            let world = Vec2::new(sim.world_width, sim.world_height);
            // Fixed places beside the stem, so its own sway cannot feed back.
            let at = |height: f32| currents.at(root_pos.0 + up * height, world);
            current_lean(up, 0.5 * (at(40.) + at(100.)))
        });
        for (reach, node) in pose.reach.iter_mut().zip(&skeleton.nodes) {
            reach.give = match species {
                PlantSpecies::Stalactite => 0.,
                PlantSpecies::Tubeworm if !node.is_tip => 0.,
                _ => flexibility,
            };
            (reach.ahead, reach.side) = leaf_reach(species, p.branch_spread, node.is_tip);
        }
        let share = rock.as_ref().map_or(1., |rock| {
            // Segments shorten and turn while they grow around rock.
            let shape = skeleton.nodes.iter().fold(0_u64, |shape, node| {
                let node =
                    u64::from(node.length.to_bits()) << 32 | u64::from(node.local_angle.to_bits());
                (shape.rotate_left(5) ^ node).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            });
            let room = rooms.share.entry(plant_entity).or_default();
            if room.shape != shape {
                *room = Room {
                    shape,
                    root: root_pos.0,
                    reach: skeleton.nodes.iter().map(|n| n.length).sum(),
                    share: pose.room_to_sway(root_pos.0, skeleton, rock, flow.is_some()),
                };
            }
            room.share
        });
        pose.ask(skeleton, swell, lean);
        let mut stems = params.p0();
        for (i, node) in skeleton.nodes.iter().enumerate().skip(1) {
            pose.reach[i].length = 0.;
            if node_entities.0[i] == Entity::PLACEHOLDER {
                continue;
            }
            let Ok((_, mut transform, mut growth)) = stems.get_mut(node_entities.0[i]) else {
                pose.reach[i].length = node.length;
                continue;
            };
            let mut progress = StemGrowth::MATURE;
            if let Some(growth) = &mut growth {
                if growth.progress < StemGrowth::MATURE {
                    // One segment lengthens in the time the next takes to start.
                    growth.progress =
                        (growth.progress + dt * p.growth_rate).min(StemGrowth::MATURE);
                }
                progress = growth.progress;
            }
            let grown_share = progress.min(1.);
            pose.reach[i].length = node.length * grown_share;
            transform.scale.x = grown_share.max(0.01);
        }
        let rock = rock.as_ref();
        pose.walk(root_pos.0, skeleton, rock, &mut None, share, false);
        for (i, node) in skeleton.nodes.iter().enumerate().skip(1) {
            let Ok((_, mut transform, growth)) = stems.get_mut(node_entities.0[i]) else {
                continue;
            };
            let (base, tip) = (pose.tips[node.parent.unwrap_or(0)], pose.tips[i]);
            let Reach { length, side, .. } = pose.reach[i];
            transform.translation.x = 0.5 * (base.x + tip.x);
            transform.translation.y = 0.5 * (base.y + tip.y);
            transform.rotation = Quat::from_rotation_z(pose.angles[i]);
            let mature = growth.map_or(1., |g| g.progress / StemGrowth::MATURE);
            if (beat / 2 + i).is_multiple_of(LEAF_REST) || mature < 1. {
                // Leaves press against the stem where rock is in the way.
                let room = (side * length).max(0.1);
                let gap = rock.map_or(room, |rock| {
                    if rock.open(base, length + room) {
                        return room;
                    }
                    let middle = base.lerp(tip, 0.5);
                    rock.gap(middle, room).min(rock.gap(tip, room))
                });
                transform.scale.y = open * (0.25 + 0.75 * mature) * (gap / room).clamp(0.15, 1.);
            }
        }

        // Move attached buds.
        let Some(ids) = attached.get(&plant_entity) else {
            continue;
        };
        let mut buds = params.p1();
        for &id in ids {
            let Ok((_, bud, mut transform, mut pos)) = buds.get_mut(id) else {
                continue;
            };
            let Some(node_idx) = bud.attached_node else {
                continue;
            };
            if node_idx >= skeleton.nodes.len() {
                continue;
            }
            let node = &skeleton.nodes[node_idx];
            let parent = node.parent.unwrap_or(0);
            // Sample the same growing, bent span as the mesh, including its ancestors.
            let attachment =
                pose.tips[parent].lerp(pose.tips[node_idx], bud.offset_along.clamp(0., 1.));
            pos.0 = attachment;
            transform.translation.x = attachment.x;
            transform.translation.y = attachment.y;
            transform.rotation = Quat::from_rotation_z(pose.angles[node_idx]);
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
/// Seconds a spore swims on one unit of energy. The longest-lived swim for 48
/// seconds, which is ten hours of the day here. Then it sinks.
const SPORE_ENDURANCE: f32 = 8.;
/// Seconds more that it can sink, or lie and wait for room and food, on one unit
/// of energy, at most three minutes. Kelp waits at least seven months in the field, about a
/// quarter of its life. Plants here live for about 450 seconds on average.
const SPORE_REST: f32 = 30.;
/// A spore costs a plant at most this share of its fruit. One that is grazed
/// nearly bare has no young.
const SHARED: f32 = 0.25;

/// Plant spore emission: mature rooted plants release drifting spores carrying
/// a mutated copy of the parent genome. Emission rate is driven by the genome's
/// `spore_emission_rate` trait and requires the plant to have reached its
/// reproductive maturity age. The energy of a spore comes out of its fruit.
fn spore_emission_system(
    mut meter: Meter,
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    mut rng: ResMut<crate::sim::SimRng>,
    food_textures: Res<FoodTextures>,
    light_grid: Res<LightGrid>,
    grid: Res<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    plant_query: Query<
        (
            Entity,
            &Position,
            &PlantSpecies,
            &crate::components::PlantGenome,
            &PlantPhenotype,
            &PlantGrowth,
        ),
        With<Plant>,
    >,
    existing_plants: Query<&Plant>,
    mut fruit: Query<(Entity, &mut FoodBud), Without<Inedible>>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let total = existing_plants.iter().count();
    if total >= PLANT_POPULATION_CAP {
        timings.record("plant_spore", _start.elapsed());
        return;
    }
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let tile_w = world_width / settings.simulation.world_tiles_width as f32;
    let tile_h = world_height / settings.simulation.world_tiles_height as f32;

    for (plant, pos, species, plant_genome, phenotype, growth) in plant_query.iter() {
        let p = &phenotype.0;
        if growth.age < p.reproductive_maturity {
            continue;
        }
        // Senescence: very old plants stop investing energy in reproduction.
        if growth.age > p.max_age * 0.9 {
            continue;
        }
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile(tx, ty);
        let light_sum = light_grid.light(tx, ty).spectrum.bands.iter().sum::<f32>();
        let budget = plant_growth_budget(p, tile, light_sum);
        if budget < 0.2 {
            continue;
        }
        let per_tick_prob = (p.spore_emission_rate * budget * dt * 0.4).min(1.0);
        if rng.0.random_range(0.0..1.0_f32) > per_tick_prob {
            continue;
        }

        // Fullest fruit first. Equal ones go by their place on the plant, so the
        // order is the same after a reload.
        let mut own: Vec<(usize, Entity, f32)> = fruit
            .iter()
            .filter(|(_, bud)| bud.plant == Some(plant))
            .map(|(e, bud)| (bud.attached_node.unwrap_or(0), e, bud.remaining))
            .collect();
        if own.iter().map(|r| r.2).sum::<f32>() * SHARED < p.spore_energy {
            continue;
        }
        own.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        let mut due = p.spore_energy;
        for (_, e, _) in own {
            if let Ok((_, mut bud)) = fruit.get_mut(e) {
                let paid = due.min(bud.remaining);
                let before = bud.remaining;
                bud.remaining -= paid;
                meter.change(Bud, "spores", before, bud.remaining);
                due -= paid;
            }
            if due <= 0. {
                break;
            }
        }

        let child_genome = plant_genome.0.mutate(&mut rng.0, 8.0, 0.35);
        let drift_angle = rng.0.random_range(0.0..std::f32::consts::TAU);
        let drift_speed = p.spore_drift_speed * 0.25;
        let velocity = Vec2::new(drift_angle.cos(), drift_angle.sin()) * drift_speed;
        let offset = Vec2::new(
            rng.0.random_range(-tile_w * 0.4..tile_w * 0.4),
            rng.0.random_range(-tile_h * 0.4..tile_h * 0.4),
        );
        meter.change(Spores, "emission", 0., p.spore_energy);
        commands.spawn((
            Spore {
                genome: child_genome,
                age: 0.0,
                energy: p.spore_energy,
            },
            SporeDispersal {
                drift_speed,
                lifetime: p.spore_energy * (SPORE_ENDURANCE + SPORE_REST),
            },
            *species,
            Position(pos.0 + offset),
            Velocity(velocity),
            Sprite {
                image: food_textures.spore.clone(),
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

/// Drift plant spores and age them. A spore keeps its heading for a while and
/// then sinks. It settles where it touches rock, or when its energy is spent.
/// `spore_germination_system` decides what becomes of it.
fn spore_drift_system(
    time: Res<Time>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    mut query: Query<(&mut Spore, &mut SporeDispersal, &mut Position, &Velocity)>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let world_w = settings.simulation.world_width;
    let world_h = settings.simulation.world_height;
    for (mut spore, mut dispersal, mut pos, vel) in query.iter_mut() {
        spore.age += dt;
        // One that lay still before this tick stays where it is.
        if spore.age - dt >= dispersal.lifetime {
            continue;
        }
        let sinks = spore.age > spore.energy * SPORE_ENDURANCE;
        let heading = if sinks {
            Vec2::NEG_Y * vel.0.length()
        } else {
            vel.0
        };
        let next = pos.0 + heading * dt;
        let (tx, ty) = grid.world_to_tile(next, world_w, world_h);
        if tx == 0
            || ty == 0
            || tx >= grid.width - 1
            || ty >= grid.height - 1
            || !grid.tile(tx, ty).kind.is_water()
        {
            dispersal.lifetime = dispersal.lifetime.min(spore.age);
        } else {
            pos.0 = next;
        }
    }
    timings.record("spore_drift", _start.elapsed());
}

/// Sprout spores that have settled. The spore carries the parent's species and
/// needs a tile beside rock, in a biome native to that species, with room around
/// it and enough to live on. Its energy becomes the first fruit.
///
/// On ground that suits its species, a spore waits for room and food until its
/// energy is spent, one to a tile. So a plant that dies leaves young behind.
/// Everything in a spore that fails dissolves.
fn spore_germination_system(
    mut meter: Meter,
    mut commands: Commands,
    (time, settings): (Res<Time>, Res<Settings>),
    mut grid: ResMut<WorldGrid>,
    food_textures: Res<FoodTextures>,
    rng: ResMut<crate::sim::SimRng>,
    (stats, mut log, mut was_full): (Res<SimStats>, ResMut<SimLog>, Local<bool>),
    mut timings: ResMut<SystemTimings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    spore_query: Query<(Entity, &Spore, &Position, &SporeDispersal, &PlantSpecies)>,
    plant_positions: Query<&Position, With<Plant>>,
) {
    let _start = std::time::Instant::now();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let tile_w = world_width / settings.simulation.world_tiles_width as f32;
    let tile_h = world_height / settings.simulation.world_tiles_height as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let min_spacing = tile_w.min(tile_h) * PLANT_MIN_SPACING_TILES;

    let mut rng_wrapper = RngWrapper::SimRng(rng);
    // Filled only on ticks when a spore settles. Sprouts of this tick count too.
    let mut taken: Option<Vec<Vec2>> = None;
    // Tiles in which a spore rests. Filled only on ticks when one more settles.
    let mut beds: Option<std::collections::HashSet<(usize, usize)>> = None;
    let dt = time.delta_secs();
    // Not known yet for one that touched ground on this tick.
    let rested = |spore: &Spore, way: &SporeDispersal| spore.age - way.lifetime;

    for (entity, spore, pos, dispersal, species) in &spore_query {
        // A resting spore looks around once a second.
        let waited = rested(spore, dispersal);
        if waited < 0. || waited % 1. >= dt {
            continue;
        }
        let taken = taken.get_or_insert_with(|| plant_positions.iter().map(|pos| pos.0).collect());
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let child_pos = Vec2::new(
            (tx as f32 + 0.5) * tile_w - half_w,
            half_h - (ty as f32 + 0.5) * tile_h,
        );
        let tile = grid.tile(tx, ty);
        let ground =
            tile.terrain_flags & crate::world::flags::BIOME_PLANT_ZONE != 0 && tile.kind.is_water();
        let native = tile.biome.plants().contains(species);
        let room = taken.iter().all(|at| at.distance(child_pos) >= min_spacing);
        let fits = ground
            && native
            && room
            && livelihood(&spore.genome.decode(), &grid, tx, ty) >= LEAST_LIVELIHOOD;
        let full = taken.len() >= PLANT_POPULATION_CAP;
        if fits && full && !*was_full {
            log.push(
                stats.elapsed,
                &format!("PLANTS: {PLANT_POPULATION_CAP}, the most allowed; spores wait"),
            );
        }
        *was_full = full;
        if ground
            && native
            && (!fits || full)
            && spore.age < spore.energy * (SPORE_ENDURANCE + SPORE_REST)
        {
            let beds = beds.get_or_insert_with(|| {
                let resting = spore_query.iter().filter(|s| rested(s.1, s.3) >= dt);
                resting
                    .map(|s| grid.world_to_tile(s.2.0, world_width, world_height))
                    .collect()
            });
            // The first to lie on a tile keeps it.
            if waited >= dt || beds.insert((tx, ty)) {
                continue;
            }
        }
        commands.entity(entity).try_despawn();
        let cause = match () {
            _ if fits && !full => "settlement",
            _ if fits => "plant cap",
            _ if !ground => "no ground",
            _ if !native => "wrong biome",
            _ if !room => "no room",
            _ => "no food",
        };
        meter.change(Spores, cause, spore.energy, 0.);
        let mut spare = spore.energy;
        if fits && !full {
            // Stalactites open their first bud later.
            let fruit = match plant_style(*species) {
                PlantStyle::Kelp => spore.energy.min(spore.genome.decode().bud_energy_max),
                PlantStyle::Stalactite => 0.,
            };
            spare -= fruit;
            meter.change(Bud, "germination", 0., fruit);
            taken.push(child_pos);
            spawn_plant_with_genome(
                &mut commands,
                *species,
                (child_pos, stalactite_turn(&grid, tx, ty)),
                tile_w,
                tile_h,
                &mut rng_wrapper,
                &food_textures.plant,
                spore.genome.clone(),
                fruit,
                meshes.as_mut(),
                materials.as_mut(),
            );
        }
        dissolve(&mut meter, &mut grid, (tx, ty), spare);
    }
    timings.record("spore_germinate", _start.elapsed());
}

/// Like `spawn_plant` but uses an externally supplied (mutated) genome rather
/// than rolling a fresh one. `fruit` is the energy in its first bud.
fn spawn_plant_with_genome(
    commands: &mut Commands,
    species: PlantSpecies,
    (pos, turn): (Vec2, f32),
    tile_w: f32,
    tile_h: f32,
    rng: &mut RngWrapper,
    plant_texture: &Handle<Image>,
    genome: PlantGenome,
    fruit: f32,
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
            fruit,
            meshes,
            materials,
        ),
        PlantStyle::Stalactite => spawn_stalactite_style_with_genome(
            commands,
            (pos, turn),
            tile_w,
            tile_h,
            rng,
            genome,
            meshes,
            materials,
        ),
    }
}

fn spawn_kelp_style_with_genome(
    commands: &mut Commands,
    species: PlantSpecies,
    pos: Vec2,
    tile_w: f32,
    tile_h: f32,
    rng: &mut RngWrapper,
    _plant_texture: &Handle<Image>,
    genome: PlantGenome,
    fruit: f32,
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
    spawn_base_block(
        commands,
        meshes,
        materials,
        root,
        pos,
        base_size,
        stem_color,
        0.55 + orientation.z_offset,
    );

    // P3-6: Bioluminescent glow sprite.
    let glow_strength = if species == PlantSpecies::Glowfern {
        0.8
    } else {
        p.bioluminescence
    };
    if glow_strength > 0.3 {
        let glow_color = Color::srgba(0.4, 0.9, 0.7, (glow_strength * 0.4).min(0.5));
        let glow_size = tile_w.max(tile_h) * (1.5 + glow_strength);
        commands.spawn((
            Sprite {
                color: glow_color,
                custom_size: Some(Vec2::splat(glow_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6 + orientation.z_offset)),
            crate::components::PlantGlow { plant: root },
            DespawnOnExit(AppState::InGame),
        ));
    }

    let mut skeleton = build_fan_l_system(species, p, &orientation, rng);
    skeleton.grown_nodes = 0;
    let tip_color = species_bud_color(species, p);
    let node_entities = spawn_stem_hierarchy(
        commands,
        meshes,
        materials,
        root,
        pos,
        &skeleton,
        &counted_stems(&skeleton, 0.),
        stem_color,
        tip_color,
        orientation.z_offset,
    );
    commands
        .entity(root)
        .insert((skeleton, StemNodeEntities(node_entities)));

    let bud_color = species_bud_color(species, p);
    let bud_size = p.base_thickness * 0.5 + 1.5;
    let bud_entity = spawn_bud(
        commands,
        meshes,
        materials,
        FoodBud {
            remaining: fruit,
            max_energy: p.bud_energy_max,
            base_size: bud_size,
            is_meat: false,
            growth_rate: p.bud_growth_rate,
            plant: Some(root),
            attached_node: Some(0),
            offset_along: 0.0,
        },
        pos,
        bud_size,
        bud_color,
        0.6 + orientation.z_offset,
    );
    if p.bud_energy_max > FOOD_CLUSTER_THRESHOLD {
        commands
            .entity(bud_entity)
            .insert(make_food_cluster(p.bud_energy_max, bud_size));
    }
}

fn spawn_stalactite_style_with_genome(
    commands: &mut Commands,
    (pos, turn): (Vec2, f32),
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

    let orientation = new_stalactite_orientation(rng, turn);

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
    spawn_base_block(
        commands,
        meshes,
        materials,
        root,
        pos,
        base_size,
        stem_color,
        0.55 + orientation.z_offset,
    );

    // P3-6: Bioluminescent glow sprite.
    if p.bioluminescence > 0.3 {
        let glow_color = Color::srgba(0.4, 0.9, 0.7, (p.bioluminescence * 0.4).min(0.5));
        let glow_size = tile_w.max(tile_h) * (1.5 + p.bioluminescence);
        commands.spawn((
            Sprite {
                color: glow_color,
                custom_size: Some(Vec2::splat(glow_size)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.6 + orientation.z_offset)),
            crate::components::PlantGlow { plant: root },
            DespawnOnExit(AppState::InGame),
        ));
    }

    let skeleton = build_stalactite_skeleton(p, &orientation, rng);
    let node_entities = spawn_stem_hierarchy(
        commands,
        meshes,
        materials,
        root,
        pos,
        &skeleton,
        &counted_stems(&skeleton, 0.),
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
    use bevy::ecs::system::RunSystemOnce;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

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

    /// Drop a kelp spore that settles at once.
    fn drop_spore(world: &mut World, at: Vec2, energy: f32) {
        world.spawn((
            Spore {
                genome: PlantGenome::from_rng(&mut StdRng::seed_from_u64(9)),
                age: 0.,
                energy,
            },
            SporeDispersal {
                drift_speed: 0.,
                lifetime: 0.01,
            },
            PlantSpecies::Kelp,
            Position(at),
            Velocity(Vec2::ZERO),
            Transform::default(),
        ));
    }

    fn plants_at(world: &mut World) -> Vec<(Entity, Vec2)> {
        let mut plants = world.query_filtered::<(Entity, &Position), With<Plant>>();
        plants.iter(world).map(|(e, at)| (e, at.0)).collect()
    }

    /// Middles of tiles where kelp could sprout, and of open water.
    fn beds(world: &mut World) -> [Vec<Vec2>; 2] {
        let grid = world.resource::<WorldGrid>();
        let mut found = [Vec::new(), Vec::new()];
        for (y, x) in (3..grid.height - 3).flat_map(|y| (3..grid.width - 3).map(move |x| (y, x))) {
            let tile = grid.tile(x, y);
            let kelp = tile.biome.plants().contains(&PlantSpecies::Kelp);
            let edge = tile.terrain_flags & crate::world::flags::BIOME_PLANT_ZONE != 0;
            if kelp && tile.kind.is_water() {
                let at = Vec2::new(x as f32 + 0.5, grid.height as f32 - y as f32 - 0.5);
                let half = Vec2::new(grid.width as f32, grid.height as f32) * 0.5;
                found[usize::from(!edge)].push((at - half) * 20.);
            }
        }
        found
    }

    #[test]
    fn plants_hold_on_to_the_rock_beside_them() {
        let tile = Vec2::splat(20.);
        let feet = |species, solid: &dyn Fn(i32, i32) -> bool| {
            foot_mesh(species, Color::WHITE, tile, Vec2::new(30., 50.), solid)
        };
        for (x, y) in [(0, -1), (0, 1), (-1, 0), (1, 0), (1, -1)] {
            let way = Vec2::new(x as f32, y as f32);
            for species in [PlantSpecies::Kelp, PlantSpecies::Stalactite] {
                let out = feet(species, &|a, b| (a, b) == (x, y));
                // In tiles.
                let along =
                    |p: &[f32; 3]| Vec2::new(p[0], p[1]).dot(way) / way.length_squared() / tile.x;
                let far = out.positions.iter().map(along).fold(0., f32::max);
                let near = out.positions.iter().map(along).fold(1., f32::min);
                // From the plant to well inside the rock, whose edge is at a half.
                assert!((0.75..1.3).contains(&far), "{species:?} {way} {far}");
                assert!(near < 0.1, "{species:?} {way} {near}");
                assert!(out.positions.len() < 600);
            }
        }
        assert!(feet(PlantSpecies::Kelp, &|_, _| false).positions.is_empty());
    }

    #[test]
    fn a_restored_base_is_drawn_like_a_new_one() {
        let mut app = crate::testing::generated_ocean(42);
        app.add_systems(Update, dress_bases);
        app.update();
        let world = app.world_mut();
        let mut plants = world.query_filtered::<(Entity, &Position), With<Plant>>();
        let (plant, at) = plants.iter(world).next().map(|p| (p.0, p.1.0)).unwrap();
        // What loading a save leaves behind.
        let base = world.spawn((
            PlantBase(plant),
            Sprite::from_color(Color::WHITE, Vec2::splat(20.)),
            Transform::from_translation(at.extend(0.55)),
        ));
        let base = base.id();
        app.update();
        let world = app.world();
        assert!(world.get::<Sprite>(base).is_none());
        let mesh = world.get::<Mesh2d>(base).unwrap();
        let meshes = world.resource::<Assets<Mesh>>();
        assert!(meshes.get(&mesh.0).unwrap().count_vertices() > 200);
    }

    /// One that has swum its time lives on, and settles where it lands.
    #[test]
    fn a_tired_spore_sinks_until_it_touches_rock_or_is_spent() {
        let mut app = crate::testing::generated_ocean(42);
        app.update();
        let world = app.world_mut();
        let [_, open] = beds(world);
        let start = {
            let grid = world.resource::<WorldGrid>();
            let size = Vec2::new(grid.width as f32, grid.height as f32) * 20.;
            let rock = |at: Vec2| grid.is_blocked_at(at, size.x, size.y);
            let lands = |at: &&Vec2| (3..9).any(|n| rock(**at - Vec2::Y * 20. * n as f32));
            *open.iter().find(lands).expect("rock below open water")
        };
        for (energy, lands) in [(10., true), (0.5, false)] {
            let world = app.world_mut();
            let swum = energy * SPORE_ENDURANCE;
            let all = energy * (SPORE_ENDURANCE + SPORE_REST);
            drop_spore(world, start, energy);
            let mut spores = world.query::<(&mut Spore, &mut SporeDispersal, &mut Velocity)>();
            for (mut spore, mut way, mut vel) in spores.iter_mut(world) {
                if way.drift_speed == 0. {
                    (spore.age, way.lifetime, vel.0) = (swum, all, Vec2::X * 5.);
                }
            }
            let mut last = None;
            for _ in 0..60 * 60 {
                app.update();
                let world = app.world_mut();
                let mut spores = world.query::<(&Spore, &SporeDispersal, &Position)>();
                let mine = spores.iter(world).find(|s| s.1.drift_speed == 0.);
                let Some((spore, way, at)) = mine else { break };
                assert_eq!(at.0.x, start.x);
                last = Some((spore.age, at.0.y));
                if spore.settled(way) {
                    break;
                }
            }
            let (age, y) = last.expect("it lived on");
            assert!(y < start.y - if lands { 30. } else { 5. }, "{y}");
            assert_eq!(age < all - 1., lands, "{age} of {all}");
            let world = app.world_mut();
            world.resource::<crate::ledger::Ledger>().assert_balanced();
            let mut spores = world.query::<(Entity, &SporeDispersal)>();
            let mine: Vec<_> = spores
                .iter(world)
                .filter(|s| s.1.drift_speed == 0.)
                .collect();
            let mine: Vec<_> = mine.into_iter().map(|s| s.0).collect();
            mine.into_iter().for_each(|e| _ = world.despawn(e));
        }
    }

    #[test]
    fn spores_sprout_beside_rock_wait_for_room_and_dissolve_elsewhere() {
        let mut app = crate::testing::generated_ocean(42);
        app.insert_resource(Currents::new(true).with_tide(true));
        app.update();
        let world = app.world_mut();
        let before = plants_at(world);
        let [edge, open] = beds(world);
        let free = |at: &&Vec2| before.iter().all(|(_, p)| p.distance(**at) > 60.);
        let bed = *edge.iter().find(free).expect("room for a plant");
        // Three on one spot: one grows, one waits, one finds the bed taken.
        for _ in 0..3 {
            drop_spore(world, bed, 12.);
        }
        drop_spore(world, open[0], 12.);
        app.update();
        let world = app.world_mut();
        world.resource::<crate::ledger::Ledger>().assert_balanced();
        let after = plants_at(world);
        let young: Vec<_> = after.iter().filter(|p| !before.contains(p)).collect();
        assert_eq!(young.len(), 1);
        assert_eq!(young[0].1, bed);
        // What the spore carried is all that the first fruit holds.
        let mut fruit = world.query::<&FoodBud>();
        let held: f32 = fruit
            .iter(world)
            .filter(|bud| bud.plant == Some(young[0].0))
            .map(|bud| bud.remaining)
            .sum();
        assert!((held - 12.).abs() < 0.1, "{held}");
        let waiting = |world: &mut World| -> Vec<Vec2> {
            let mut spores = world.query_filtered::<&Position, With<Spore>>();
            let all = spores.iter(world).map(|at| at.0);
            // Plants elsewhere have spores of their own.
            all.filter(|at| at.distance(bed) < 5.).collect()
        };
        let place = waiting(world);
        assert!(place.len() == 1 && place[0].distance(bed) < 0.1);

        // It lies still beside the plant, and grows once that is gone.
        (0..300).for_each(|_| app.update());
        let world = app.world_mut();
        assert_eq!(waiting(world), place);
        assert!(plants_at(world).contains(young[0]));
        world.despawn(young[0].0);
        (0..61).for_each(|_| app.update());
        let world = app.world_mut();
        world.resource::<crate::ledger::Ledger>().assert_balanced();
        assert!(waiting(world).is_empty());
        assert!(plants_at(world).iter().any(|p| p.1 == bed && p != young[0]));

        // Another waits in vain until its energy is spent.
        drop_spore(world, bed, 0.1);
        app.update();
        assert_eq!(waiting(app.world_mut()).len(), 1);
        (0..300).for_each(|_| app.update());
        assert!(waiting(app.world_mut()).is_empty());
        app.world()
            .resource::<crate::ledger::Ledger>()
            .assert_balanced();
    }

    #[test]
    fn plants_live_on_light_or_on_chemicals() {
        let made = |photo: f32, chemo: f32, light: f32, h2s: f32| -> f32 {
            let mut p = sample_phenotype();
            p.photosynthesis_efficiency = photo;
            p.chemosynthesis_efficiency = chemo;
            p.chemosynthesis_preference = 0.;
            energy_sources(&p, light, h2s, 0.).iter().sum()
        };
        assert!(made(1., 0., 8., 0.) > 0.99);
        assert!(made(0., 1., 0., 10.) > 0.95);
        // Neither can do the work of the other, and moonlight feeds nobody.
        assert_eq!(made(1., 0., 0., 10.), 0.);
        assert_eq!(made(0., 1., 8., 0.), 0.);
        assert_eq!(made(1., 1., 0.08, 0.), 0.);
        // One that does both does each half as well.
        assert!((made(1., 1., 8., 0.) - 0.5 * made(1., 0., 8., 0.)).abs() < 1e-6);
    }

    #[test]
    fn founding_plants_can_live_where_they_stand_and_others_starve() {
        let mut app = crate::testing::generated_ocean(42);
        app.update();
        let world = app.world_mut();
        let lives = |world: &mut World| -> Vec<(Entity, f32)> {
            let mut plants =
                world.query::<(Entity, &Position, &crate::components::PlantPhenotype)>();
            let grid = world.resource::<WorldGrid>();
            let found = plants.iter(world).map(|(e, at, p)| {
                let (x, y) = grid.world_to_tile(at.0, 2400., 2400.);
                (e, livelihood(&p.0, grid, x, y))
            });
            found.collect()
        };
        let first = lives(world);
        assert!(first.len() > 20, "{} plants", first.len());
        assert!(first.iter().all(|p| p.1 >= GOOD_LIVELIHOOD));
        // Take both ways of life from one plant. Its reserve lasts a while.
        let poor = first[0].0;
        let mut traits = world
            .get_mut::<crate::components::PlantPhenotype>(poor)
            .unwrap();
        traits.0.photosynthesis_efficiency = 0.;
        traits.0.chemosynthesis_efficiency = 0.;
        for (seconds, alive) in [(50, true), (25, false)] {
            (0..seconds * 60).for_each(|_| app.update());
            assert_eq!(app.world().get_entity(poor).is_ok(), alive);
        }
    }

    #[test]
    fn an_old_plant_dies_and_leaves_nothing_behind() {
        let mut app = crate::testing::generated_ocean(42);
        (0..600).for_each(|_| app.update());
        let world = app.world_mut();
        let (old, _) = plants_at(world)[0];
        world.get_mut::<PlantGrowth>(old).unwrap().age = 1e4;
        app.update();
        let world = app.world_mut();
        world.resource::<crate::ledger::Ledger>().assert_balanced();
        assert!(world.get_entity(old).is_err());
        let mut all = world.query::<&StemSegment>();
        let left = all.iter(world);
        assert_eq!(left.filter(|s| s.plant == old).count(), 0);
        let mut all = world.query::<&FoodBud>();
        let left = all.iter(world);
        assert_eq!(left.filter(|b| b.plant == Some(old)).count(), 0);
        let mut all = world.query::<&PlantBase>();
        let left = all.iter(world);
        assert_eq!(left.filter(|b| b.0 == old).count(), 0);
        let mut all = world.query::<&PlantGlow>();
        let left = all.iter(world);
        assert_eq!(left.filter(|g| g.plant == old).count(), 0);
    }

    #[test]
    fn a_plant_grazed_bare_has_no_young() {
        for full in [false, true] {
            let mut app = crate::testing::generated_ocean(42);
            app.update();
            for _ in 0..600 {
                let world = app.world_mut();
                let mut plants = world.query::<&mut PlantGrowth>();
                for mut growth in plants.iter_mut(world) {
                    growth.age = 30.;
                }
                let mut fruit = world.query::<&mut FoodBud>();
                for mut bud in fruit.iter_mut(world) {
                    let share = if full { 1. } else { 0. };
                    bud.remaining = bud.max_energy * share;
                }
                app.update();
                app.world()
                    .resource::<crate::ledger::Ledger>()
                    .assert_balanced();
            }
            let flows = &app.world().resource::<crate::ledger::Ledger>().totals;
            let made = flows.contains_key(&(Spores, "emission"));
            assert_eq!(made, full);
        }
    }

    /// Plants, animals and cost by the minute. SEED, MINUTES and the rules of
    /// `generated_ocean`.
    #[test]
    #[ignore = "measurement"]
    fn forest_report() {
        use crate::ledger::Ledger;
        let number =
            |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse().unwrap());
        let seed = number("SEED", 42);
        let mut app = crate::testing::generated_ocean(seed);
        println!(
            "forest,seed,minute,kelp,stalactite,tubeworm,glowfern,spores,fruit,animals,microbes,ms"
        );
        for minute in 1..=number("MINUTES", 10) {
            let start = std::time::Instant::now();
            for _ in 0..3600 {
                app.update();
                app.world().resource::<Ledger>().assert_balanced();
            }
            let spent = start.elapsed().as_secs_f32() / 3.6;
            let world = app.world_mut();
            let mut n = [0; 4];
            for species in world
                .query_filtered::<&PlantSpecies, With<Plant>>()
                .iter(world)
            {
                n[*species as usize] += 1;
            }
            let spores = world.query::<&Spore>().iter(world).count();
            let fruit: f32 = world
                .query_filtered::<&FoodBud, Without<Inedible>>()
                .iter(world)
                .map(|b| b.remaining)
                .sum();
            let animals = world.query::<&Creature>().iter(world).count();
            let microbes = world.query::<&Microbe>().iter(world).count();
            println!(
                "forest,{seed},{minute},{},{},{},{},{spores},{fruit:.0},{animals},{microbes},{spent:.3}",
                n[0], n[1], n[2], n[3]
            );
            let s = world.resource::<crate::state::SimStats>();
            println!(
                "lives,{seed},{minute},born {},arrived {},starved {},old {},killed {},ate food {:.0} meat {:.0} microbes {:.0}",
                s.births,
                s.biogenesis,
                s.starvation_deaths,
                s.age_deaths,
                s.combat_deaths,
                s.food_eaten,
                s.meat_eaten,
                s.nutrients_eaten
            );
        }
        for ((pool, cause), sum) in &app.world().resource::<Ledger>().totals {
            if matches!(pool, Spores | Bud) || *cause == "plant remains" {
                println!("flow,{seed},{pool:?},{cause},{sum:.1}");
            }
        }
    }

    /// How each kind of plant dies, how often a grown one can pay for a spore, and
    /// what becomes of the spores. SEED and MINUTES.
    #[test]
    #[ignore = "measurement"]
    fn life_table() {
        use crate::world::flags::BIOME_PLANT_ZONE;
        use std::collections::{BTreeMap, HashMap};
        #[derive(Default)]
        struct Life {
            first: u32,
            deaths: BTreeMap<&'static str, (u32, f32)>,
            spores: BTreeMap<&'static str, u32>,
            /// Seconds of grown plants, and in how many a spore was affordable.
            grown: [f32; 2],
            fruit: f32,
            joints: f32,
        }
        let number =
            |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse().unwrap());
        let seed = number("SEED", 42);
        let mut app = crate::testing::generated_ocean(seed);
        let size = {
            let sim = &app.world().resource::<Settings>().simulation;
            (sim.world_width, sim.world_height)
        };
        let mut lives: BTreeMap<String, Life> = BTreeMap::new();
        let mut plants: HashMap<Entity, (String, f32, f32, bool)> = HashMap::new();
        let mut spores: HashMap<Entity, (PlantSpecies, Vec2)> = HashMap::new();
        for tick in 0..number("MINUTES", 20) * 3600 {
            app.update();
            let world = app.world_mut();
            let mut now = HashMap::new();
            let mut query = world.query_filtered::<(
                Entity,
                &PlantSpecies,
                &PlantGrowth,
                &crate::components::PlantPhenotype,
                &Position,
            ), With<Plant>>();
            let grid = world.resource::<WorldGrid>();
            for (e, kind, growth, p, at) in query.iter(world) {
                let (x, y) = grid.world_to_tile(at.0, size.0, size.1);
                let poor = tick % 60 == 0 && livelihood(&p.0, grid, x, y) < LEAST_LIVELIHOOD;
                let poor = poor || tick % 60 != 0 && plants.get(&e).is_some_and(|l| l.3);
                now.insert(e, (format!("{kind:?}"), growth.age, p.0.max_age, poor));
            }
            for (e, (kind, age, most, poor)) in &plants {
                if !now.contains_key(e) {
                    let cause = match () {
                        _ if age + 0.1 >= *most => "old",
                        _ if *poor => "starved",
                        _ => "stress",
                    };
                    let row = lives.get_mut(kind).unwrap();
                    let sum = row.deaths.entry(cause).or_default();
                    *sum = (sum.0 + 1, sum.1 + age);
                }
            }
            for (kind, ..) in now.values().filter(|_| tick == 0) {
                lives.entry(kind.clone()).or_default().first += 1;
            }
            let drifting: HashMap<_, _> = world
                .query_filtered::<(Entity, &PlantSpecies, &Position), With<Spore>>()
                .iter(world)
                .map(|(e, kind, at)| (e, (*kind, at.0)))
                .collect();
            let grid = world.resource::<WorldGrid>();
            for (_, (kind, at)) in spores.iter().filter(|(e, _)| !drifting.contains_key(*e)) {
                let (x, y) = grid.world_to_tile(*at, size.0, size.1);
                let tile = grid.tile(x, y);
                let end = match () {
                    _ if tile.terrain_flags & BIOME_PLANT_ZONE == 0 => "no ground",
                    _ if !tile.biome.plants().contains(kind) => "wrong biome",
                    _ => "room or not",
                };
                let row = lives.entry(format!("{kind:?}")).or_default();
                *row.spores.entry(end).or_default() += 1;
            }
            for e in now.keys().filter(|e| tick > 0 && !plants.contains_key(*e)) {
                let row = lives.entry(now[e].0.clone()).or_default();
                *row.spores.entry("sprouted").or_default() += 1;
            }
            if tick % 60 == 0 {
                let mut fruit: HashMap<Entity, [f32; 2]> = HashMap::new();
                for bud in world
                    .query_filtered::<&FoodBud, Without<Inedible>>()
                    .iter(world)
                {
                    let sum = fruit
                        .entry(bud.plant.unwrap_or(Entity::PLACEHOLDER))
                        .or_default();
                    *sum = [sum[0] + bud.remaining, sum[1] + 1.0];
                }
                for (e, kind, growth, p) in world
                    .query::<(
                        Entity,
                        &PlantSpecies,
                        &PlantGrowth,
                        &crate::components::PlantPhenotype,
                    )>()
                    .iter(world)
                    .filter(|(_, _, g, p)| g.age >= p.0.reproductive_maturity)
                {
                    let row = lives.entry(format!("{kind:?}")).or_default();
                    let [food, joints] = fruit.get(&e).copied().unwrap_or_default();
                    let _ = growth;
                    row.grown[0] += 1.0;
                    row.grown[1] += f32::from(u8::from(food * SHARED >= p.0.spore_energy));
                    row.fruit += food;
                    row.joints += joints;
                }
            }
            plants = now;
            spores = drifting;
        }
        for (kind, l) in lives {
            let left = plants.values().filter(|p| p.0 == kind).count();
            let deaths: Vec<_> = l
                .deaths
                .iter()
                .map(|(c, (n, age))| format!("{c} {n} at {:.0}s", age / *n as f32))
                .collect();
            println!(
                "table,{seed},{kind},first {},left {left},deaths {deaths:?},spores {:?},payable {:.2},fruit {:.1},buds {:.1}",
                l.first,
                l.spores,
                l.grown[1] / l.grown[0],
                l.fruit / l.grown[0],
                l.joints / l.grown[0]
            );
        }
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
        assert_ne!(
            parent_id, child_id,
            "Mutated genome should produce different species ID"
        );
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
        assert!(
            budget < 0.5,
            "Growth should be reduced in poor conditions, got {}",
            budget
        );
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
    fn l_system_branches_restore_the_saved_parent() {
        let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(7));
        let skeleton = interpret_l_system("F[+F][-F]", 0.0, 10.0, 0.5, 4.0, &mut rng, 0.0);

        assert_eq!(skeleton.nodes.len(), 4);
        assert_eq!(skeleton.nodes[1].parent, Some(0));
        assert_eq!(skeleton.nodes[2].parent, Some(1));
        assert_eq!(skeleton.nodes[3].parent, Some(1));
        assert_eq!(skeleton.nodes[1].children, vec![2, 3]);
    }

    #[test]
    fn bfs_reveal_order_places_every_parent_before_its_children() {
        let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(11));
        let skeleton = interpret_l_system(
            "F[+F[+F][-F]][-F[+F][-F]]",
            0.0,
            10.0,
            0.5,
            4.0,
            &mut rng,
            0.0,
        );
        let order = bfs_reveal_order(&skeleton);
        let mut reveal_position = vec![0usize; skeleton.nodes.len()];
        for (position, &node_index) in order.iter().enumerate() {
            reveal_position[node_index] = position;
        }

        for &node_index in &order {
            let node = &skeleton.nodes[node_index];
            if let Some(parent) = node.parent
                && parent != 0
            {
                assert!(reveal_position[parent] < reveal_position[node_index]);
            }
        }
        assert!(
            order
                .windows(2)
                .all(|pair| { skeleton.nodes[pair[0]].depth <= skeleton.nodes[pair[1]].depth })
        );
    }

    #[test]
    fn fan_skeleton_respects_phenotype_max_depth() {
        let mut phenotype = sample_phenotype();
        phenotype.max_depth = 2;
        phenotype.max_branch_depth = 8;
        let orientation = PlantOrientation {
            base_angle: 0.0,
            branch_angle_noise: 0.0,
            z_offset: 0.0,
        };
        let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(13));
        let skeleton = build_fan_l_system(PlantSpecies::Kelp, &phenotype, &orientation, &mut rng);

        assert_eq!(
            skeleton.nodes.iter().map(|node| node.depth).max(),
            Some(phenotype.max_depth)
        );
    }

    /// Grow one fruit for ten seconds, two tiles above a root in water with gas.
    #[test]
    fn fruit_lives_on_gas_at_the_root() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(Settings::default())
            .insert_resource(WorldGrid::new(120, 120))
            .insert_resource(LightGrid::new(120, 120))
            .insert_resource(SystemTimings::default())
            .add_systems(Update, bud_growth_system);
        let [root, high] = [10., 50.].map(|y| Vec2::new(10., y));
        let tile = |app: &App, at: Vec2| {
            let grid = app.world().resource::<WorldGrid>();
            grid.world_to_tile(at, 2400., 2400.)
        };
        let [(x, low), (_, up)] = [tile(&app, root), tile(&app, high)];
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            for y in [low, up] {
                let tile = grid.tile_mut(x, y);
                (tile.nutrients, tile.co2, tile.ch4) = (0.6, 1., 0.);
            }
            grid.tile_mut(x, low).ch4 = 8.;
        }
        let mut p = sample_phenotype();
        (p.photosynthesis_efficiency, p.chemosynthesis_efficiency) = (0., 1.);
        p.chemosynthesis_preference = 1.;
        let plant = (Plant, Position(root), crate::components::PlantPhenotype(p));
        let plant = app.world_mut().spawn(plant).id();
        let fruit = FoodBud {
            remaining: 0.,
            max_energy: 20.,
            base_size: 4.,
            is_meat: false,
            growth_rate: 0.2,
            plant: Some(plant),
            attached_node: Some(1),
            offset_along: 0.,
        };
        let fruit = app.world_mut().spawn((fruit, Position(high))).id();
        let step = std::time::Duration::from_secs(10);
        app.world_mut().resource_mut::<Time>().advance_by(step);
        app.update();
        let made = app.world().get::<FoodBud>(fruit).unwrap().remaining;
        assert!(made > 0.5, "{made}");
        let grid = app.world().resource::<WorldGrid>();
        // Gas leaves the water at the root, food and carbon that at the fruit.
        assert!((8. - grid.tile(x, low).ch4 - made * 0.03).abs() < 1e-5);
        assert_eq!(grid.tile(x, up).ch4, 0.);
        assert!(grid.tile(x, up).nutrients < 0.6 && grid.tile(x, low).nutrients == 0.6);
    }

    #[test]
    fn stalactites_grow_away_from_their_rock() {
        let mut app = crate::testing::generated_ocean(42);
        app.update();
        let world = app.world_mut();
        let old: Vec<_> = plants_at(world).into_iter().map(|p| p.0).collect();
        old.into_iter().for_each(|e| _ = world.despawn(e));
        // One under a roof and one on a floor, each with open water ahead.
        let grid = world.resource::<WorldGrid>();
        let wet = |x: usize, y: usize| grid.tile(x, y).kind.is_water();
        let find = |ahead: i32| {
            let mut spots =
                (9..grid.height - 9).flat_map(|y| (9..grid.width - 9).map(move |x| (x, y)));
            spots
                .find(|&(x, y)| {
                    let at = |k: i32| (y as i32 + k * ahead) as usize;
                    grid.tile(x, at(-1)).kind.is_solid() && (0..6).all(|k| wet(x, at(k)))
                })
                .unwrap()
        };
        let spots = [find(1), find(-1)];
        let turns = spots.map(|(x, y)| stalactite_turn(grid, x, y));
        assert_eq!(turns, [0., std::f32::consts::PI]);
        let half = Vec2::new(grid.width as f32, grid.height as f32) * 0.5;
        let height = grid.height as f32;
        for ((x, y), turn) in spots.into_iter().zip(turns) {
            let at = Vec2::new(x as f32 + 0.5, height - y as f32 - 0.5);
            let at = (at - half) * 20.;
            let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(3));
            let genome = genome_from_rng(&mut rng);
            let grown = world.run_system_once(
                move |mut commands: Commands,
                      mut meshes: ResMut<Assets<Mesh>>,
                      mut materials: ResMut<Assets<ColorMaterial>>| {
                    spawn_stalactite_style(
                        &mut commands,
                        (at, turn),
                        20.,
                        20.,
                        &mut RngWrapper::StdRng(StdRng::seed_from_u64(3)),
                        genome.clone(),
                        &mut meshes,
                        &mut materials,
                    );
                },
            );
            grown.unwrap();
        }
        (0..1200).for_each(|_| app.update());
        let world = app.world_mut();
        let mut plants = world.query::<(&PlantSpecies, &PlantOrientation, &StemSkeleton)>();
        let mut seen = 0;
        for (_, way, skeleton) in plants
            .iter(world)
            .filter(|p| *p.0 == PlantSpecies::Stalactite)
        {
            seen += 1;
            assert!(!skeleton.blocked_nodes[1] && skeleton.grown_nodes > 0);
            let (tips, _) = compute_node_world_transforms(Vec2::ZERO, skeleton);
            assert_eq!(tips[1].y > 0., way.base_angle > 1.);
        }
        assert_eq!(seen, 2);
    }

    #[test]
    fn bud_growth_respects_local_supply() {
        let mut t = make_tile(0.02, 20.);
        t.co2 = 1.;
        let mut gas = [0.03, 0.];
        let oxygen = t.oxygen;
        let mut meter = Meter::default();
        assert_eq!(
            assimilate(&mut meter, &mut t, &mut gas, (10., 10.), [0.; 3]),
            0.
        );
        assert_eq!(
            assimilate(&mut meter, &mut t, &mut gas, (10., 10.), [0., 1., 0.]),
            1.
        );
        assert_eq!(t.oxygen, oxygen);
        assert_eq!(
            assimilate(&mut meter, &mut t, &mut gas, (10., 10.), [1., 0., 0.]),
            0.
        );
        t.nutrients = 1.;
        assert_eq!(
            assimilate(&mut meter, &mut t, &mut gas, (10., 0.25), [1., 0., 0.]),
            0.25
        );
        assert!((t.nutrients - 0.995).abs() < 1e-6);
        t.co2 = 0.;
        assert_eq!(
            assimilate(&mut meter, &mut t, &mut gas, (10., 10.), [1., 0., 0.]),
            0.
        );
    }

    #[test]
    fn bud_growth_needs_light_and_chemicals_and_never_grows_full_buds() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        let settings = Settings::default();
        let (tw, th) = (
            settings.simulation.world_tiles_width,
            settings.simulation.world_tiles_height,
        );
        app.insert_resource(settings);
        app.insert_resource(WorldGrid::new(tw, th));
        app.insert_resource(LightGrid::new(tw, th));
        app.insert_resource(crate::state::SystemTimings::default());
        app.add_systems(Update, bud_growth_system);

        // Center of a tile in the default 2400x2400 world, mapped through
        // world_to_tile (y is flipped) so the system reads the tile we set up.
        let pos = Position(Vec2::new(10.0, 10.0));
        let (tx, ty) = {
            let grid = app.world().resource::<WorldGrid>();
            grid.world_to_tile(
                pos.0,
                app.world().resource::<Settings>().simulation.world_width,
                app.world().resource::<Settings>().simulation.world_height,
            )
        };
        let plant = app
            .world_mut()
            .spawn((
                Plant,
                pos,
                crate::components::PlantPhenotype(sample_phenotype()),
            ))
            .id();
        let spawn_bud_at = |app: &mut App, remaining: f32, max: f32, rate: f32, node: usize| {
            app.world_mut()
                .spawn((
                    FoodBud {
                        remaining,
                        max_energy: max,
                        base_size: 4.0,
                        is_meat: false,
                        growth_rate: rate,
                        plant: Some(plant),
                        attached_node: Some(node),
                        offset_along: 0.0,
                    },
                    pos,
                ))
                .id()
        };
        let hungry = spawn_bud_at(&mut app, 5.0, 20.0, 0.2, 0);
        let leaf = spawn_bud_at(&mut app, 1.0, 1.0, 0.0, 1);
        let full = spawn_bud_at(&mut app, 20.0, 20.0, 0.2, 2);
        let read = |app: &App, id: Entity| app.world().get::<FoodBud>(id).unwrap().remaining;

        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(1.0));
        app.update();

        // Darkness and empty tile reserves: no growth and no debit.
        {
            let grid = app.world().resource::<WorldGrid>();
            let tile = grid.tile(tx, ty);
            assert!((tile.co2 - 0.5).abs() < 1e-6);
            assert_eq!(tile.nutrients, 0.0);
        }
        assert_eq!(read(&app, hungry), 5.0);
        assert_eq!(read(&app, leaf), 1.0);
        assert_eq!(read(&app, full), 20.0);

        // Sunlit, nutrient-rich tile: only the unfilled bud grows, paid in CO2
        // and nutrients. Decorative and full buds never gain energy.
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let tile = grid.tile_mut(tx, ty);
            tile.temperature = 25.0;
            tile.co2 = 1.0;
            tile.nutrients = 1.0;
        }
        {
            let mut light = app.world_mut().resource_mut::<LightGrid>();
            let index = ty * light.width + tx;
            let bands = &mut light.levels[index].spectrum.bands;
            let fill = 8.0 / bands.len() as f32;
            bands.iter_mut().for_each(|band| *band = fill);
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(1.0));
        app.update();

        let grown = read(&app, hungry);
        assert!(grown > 5.0, "bud should grow in a lit, rich tile");
        assert!(grown < 20.0);
        assert_eq!(read(&app, leaf), 1.0, "decorative leaf buds never grow");
        assert_eq!(
            read(&app, full),
            20.0,
            "full buds are never topped up again"
        );
        {
            let grid = app.world().resource::<WorldGrid>();
            let tile = grid.tile(tx, ty);
            assert!(
                tile.nutrients < 1.0 && tile.co2 < 1.0,
                "growth is paid from the tile"
            );
        }
    }

    #[test]
    fn initial_buds_spawn_empty_and_leaves_are_inedible() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        let settings = Settings::default();
        let (tw, th) = (
            settings.simulation.world_tiles_width,
            settings.simulation.world_tiles_height,
        );
        app.insert_resource(settings);
        app.insert_resource(WorldGrid::new(tw, th));
        app.insert_resource(LightGrid::new(tw, th));
        app.insert_resource(crate::state::SystemTimings::default());
        let mut images = Assets::<Image>::default();
        let handle = images.add(Image::default());
        app.insert_resource(FoodTextures {
            plant: handle.clone(),
            meat: handle.clone(),
            meat_decay: [handle.clone(), handle.clone(), handle.clone(), handle],
            spore: images.add(Image::default()),
        });
        app.insert_resource(Assets::<Mesh>::default());
        app.insert_resource(Assets::<ColorMaterial>::default());
        app.insert_resource(crate::sim::SimRng::default());

        fn seed_once(
            mut commands: Commands,
            settings: Res<Settings>,
            food: Res<FoodTextures>,
            mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<ColorMaterial>>,
            rng: ResMut<crate::sim::SimRng>,
            mut done: Local<bool>,
        ) {
            if *done {
                return;
            }
            *done = true;
            let mut wrapper = RngWrapper::SimRng(rng);
            spawn_test_plants(
                &mut commands,
                &settings,
                &food,
                &mut meshes,
                &mut materials,
                &mut wrapper,
            );
            spawn_leaf_cluster(
                &mut commands,
                &food,
                None,
                Vec2::new(10.0, 10.0),
                4.0,
                Color::WHITE,
                None,
                0.0,
                Some(0),
                0.0,
            );
        }
        app.add_systems(Update, (seed_once, bud_growth_system));
        app.update();

        // Every live constructor starts the bud empty; the decorative leaf
        // keeps its marker and is not part of the food budget.
        let mut live_buds = 0;
        let mut leaves = 0;
        let mut first_bud: Option<(Entity, Vec2)> = None;
        for (entity, bud, pos, inedible) in app
            .world_mut()
            .query::<(Entity, &FoodBud, &Position, Option<&Inedible>)>()
            .iter(app.world())
        {
            if inedible.is_some() {
                leaves += 1;
                assert!((bud.remaining - 1.0).abs() < 1e-6);
            } else {
                live_buds += 1;
                assert_eq!(
                    bud.remaining, 0.0,
                    "initial buds must be funded by growth, not spawned full"
                );
                assert!(bud.growth_rate > 0.0, "live buds must be able to grow");
                if first_bud.is_none() {
                    first_bud = Some((entity, pos.0));
                }
            }
        }
        assert!(live_buds >= 3, "the chamber spawner must create live buds");
        assert_eq!(leaves, 1, "leaf clusters keep exactly one decorative bud");

        // Lit, nutrient-rich tiles fund growth from the tile stores.
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            for x in 0..tw {
                for y in 0..th {
                    let tile = grid.tile_mut(x, y);
                    tile.temperature = 25.0;
                    tile.co2 = 1.0;
                    tile.nutrients = 1.0;
                    tile.h2s = 5.0;
                    tile.ch4 = 5.0;
                }
            }
        }
        {
            let mut light = app.world_mut().resource_mut::<LightGrid>();
            for level in light.levels.iter_mut() {
                let bands = &mut level.spectrum.bands;
                let fill = 8.0 / bands.len() as f32;
                bands.iter_mut().for_each(|band| *band = fill);
            }
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(1.0));
        app.update();

        let mut grown = 0;
        for (bud, inedible) in app
            .world_mut()
            .query::<(&FoodBud, Option<&Inedible>)>()
            .iter(app.world())
        {
            if inedible.is_some() {
                continue;
            }
            assert!(
                bud.remaining > 0.0,
                "an empty bud must grow only through funded assimilation"
            );
            grown += 1;
        }
        assert_eq!(grown, live_buds);
        if let Some((_, pos)) = first_bud {
            let grid = app.world().resource::<WorldGrid>();
            let (tx, ty) = {
                let settings = app.world().resource::<Settings>();
                grid.world_to_tile(
                    pos,
                    settings.simulation.world_width,
                    settings.simulation.world_height,
                )
            };
            let tile = grid.tile(tx, ty);
            assert!(
                tile.nutrients < 1.0 && tile.co2 < 1.0,
                "growth is paid from the tile"
            );
        }
    }

    fn shoot(plan: &str) -> StemSkeleton {
        let mut rng = RngWrapper::StdRng(StdRng::seed_from_u64(1));
        interpret_l_system(plan, 1.5, 20., 0.6, 4., &mut rng, 0.)
    }

    #[test]
    fn side_branches_follow_behind_the_leading_tip() {
        // Stem 1, 2, 4, 6 and 8 with a branch at each joint from 2 on.
        let shoot = shoot("FF[+F]F[-F]F[+F]F");
        let order = emergence_order(&shoot);
        let rank = |i: usize| order.iter().position(|&n| n == i).unwrap();
        assert_eq!(order.len(), 8);
        for (i, node) in shoot.nodes.iter().enumerate().skip(1) {
            let parent = node.parent.unwrap();
            assert!(parent == 0 || rank(parent) < rank(i));
        }
        // The tip is two joints ahead before a branch opens, and branches open
        // from the base up.
        assert!(rank(3) > rank(6) && rank(5) > rank(8));
        assert!(rank(3) < rank(5) && rank(5) < rank(7));
    }

    #[test]
    fn buds_open_from_the_oldest_joint_to_the_youngest() {
        let mut world = World::new();
        let shoot = shoot("FFFFFFFF");
        let mut stems = StemNodeEntities(vec![Entity::PLACEHOLDER; 9]);
        let sites = |stems: &StemNodeEntities, s: &StemSkeleton| bud_sites(s, stems, 4);
        assert!(sites(&stems, &shoot).is_empty(), "nothing has grown");
        let mut seen = Vec::new();
        for i in 1..9 {
            stems.0[i] = world.spawn_empty().id();
            let now = sites(&stems, &shoot);
            assert!(now.starts_with(&seen), "a joint keeps its place");
            seen = now;
        }
        assert_eq!(seen, vec![2, 4, 6, 8]);
        // Cut off by rock after one segment, it still fruits.
        let mut hemmed = shoot.clone();
        mark_node_blocked(&mut hemmed, 2);
        hemmed.grown_nodes = 8;
        for e in &mut stems.0[2..] {
            *e = Entity::PLACEHOLDER;
        }
        assert_eq!(sites(&stems, &hemmed), vec![1]);
    }

    #[test]
    fn a_stem_leans_away_from_rock_without_jumping() {
        let wall = 0.3;
        let fits = |a: f32| a <= wall;
        let mut last = lean_back(0.301, -0.5, fits).unwrap();
        for i in 0..200 {
            let a = lean_back(0.301 + i as f32 * 0.005, -0.5, fits).unwrap();
            assert!(fits(a) && a > wall - 0.03, "{a}");
            assert!((a - last).abs() < 0.03);
            last = a;
        }
        // No room where it grew: the nearest angle that has some.
        let a = lean_back(1., 0.4, |a| a > 1.45).unwrap();
        assert!(a > 1.45 && a < 1.51, "{a}");
        assert!(lean_back(1., 0.4, |_| false).is_none());
    }

    /// No stem of a living ocean enters rock, however it sways.
    #[test]
    fn swaying_plants_stay_out_of_rock() {
        assert_stems_stay_out_of_rock(crate::testing::generated_ocean(42));
    }

    /// A tide presses stems against rock far more steadily than a swell does.
    #[test]
    fn plants_leaning_in_a_tide_stay_out_of_rock() {
        let mut app = crate::testing::generated_ocean(42);
        app.insert_resource(Currents::new(true).with_tide(true));
        assert_stems_stay_out_of_rock(app);
    }

    #[test]
    fn a_current_leans_plants_downstream_up_to_a_limit() {
        // A plant growing up in water moving right turns clockwise, to the right.
        let lean = |flow: Vec2| current_lean(Vec2::Y, flow);
        assert!(lean(Vec2::X) < 0. && lean(Vec2::X) == -lean(-Vec2::X));
        assert_eq!(lean(Vec2::Y * 9.), 0.);
        assert!((lean(-Vec2::X * HALF_LEAN) - MOST_LEAN / 2.).abs() < 1e-6);
        assert!(lean(-Vec2::X * 1e3) <= MOST_LEAN);
        // The same holds for a plant that hangs.
        assert!(
            Vec2::from_angle(current_lean(-Vec2::Y, Vec2::X))
                .rotate(-Vec2::Y)
                .x
                > 0.
        );
    }

    fn assert_stems_stay_out_of_rock(mut app: App) {
        let sim = &app.world().resource::<Settings>().simulation;
        let world_size = Vec2::new(sim.world_width, sim.world_height);
        let (mut looks, mut inside) = (0, 0);
        let mut jumps = std::collections::HashSet::new();
        let mut last = bevy::ecs::entity::EntityHashMap::default();
        for tick in 0..1800 {
            app.update();
            // A full-grown segment beside rock must not flick to another gap.
            let world = app.world_mut();
            let mut stems = world.query::<(Entity, &StemSegment, &Transform, &StemGrowth)>();
            for (stem, segment, pose, growth) in stems.iter(world) {
                if growth.progress >= StemGrowth::MATURE {
                    let old = last.insert(stem, pose.rotation).unwrap_or(pose.rotation);
                    // A stem that turns takes all above it along: one jump.
                    if old.angle_between(pose.rotation) > 0.1 {
                        jumps.insert((segment.plant, tick));
                    }
                }
            }
            if tick % 60 != 0 {
                continue;
            }
            let world = app.world_mut();
            let mut stems = world.query::<(&StemSegment, &Transform, &StemGrowth)>();
            let rock = Rock::new(world.resource::<WorldGrid>(), world_size);
            for (stem, pose, growth) in stems.iter(world) {
                let at = pose.translation.truncate();
                let along = Vec2::from_angle(pose.rotation.to_euler(EulerRot::ZYX).0);
                let half = stem.length * growth.progress.min(1.) * 0.5;
                // From the middle on. Its foot may stand on the ground.
                for point in [at, at + along * half * 0.99] {
                    inside += usize::from(rock.gap(point, 1.) <= 0.);
                    looks += 1;
                }
            }
        }
        assert!(looks > 5_000 && inside == 0, "{inside} of {looks}");
        assert!(last.len() > 100 && jumps.len() < 5, "{jumps:?}");
    }

    #[test]
    fn sway_stems_runs_without_query_conflict() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.init_resource::<SimStats>();
        app.insert_resource(crate::state::SystemTimings::default());
        app.add_systems(FixedPreUpdate, sway_stems);

        let skeleton = StemSkeleton {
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
            blocked_nodes: vec![false; 2],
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

        let bud = app
            .world_mut()
            .spawn((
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
            ))
            .id();

        app.world_mut().run_schedule(FixedPreUpdate);
        app.world_mut()
            .entity_mut(segment)
            .insert(StemGrowth { progress: 0.4 });
        app.world_mut().run_schedule(FixedPreUpdate);
        let mid = app
            .world()
            .get::<Transform>(segment)
            .unwrap()
            .translation
            .truncate();
        assert!((mid.length() - 4.).abs() < 1e-5);
        assert_eq!(app.world().get::<Position>(bud).unwrap().0, mid);
        app.world_mut().entity_mut(segment).remove::<StemGrowth>();
        app.world_mut().run_schedule(FixedPreUpdate);
        let first = app.world().get::<Position>(bud).unwrap().0;
        assert!((first.length() - 10.).abs() < 1e-5);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(10));
        app.world_mut().run_schedule(FixedPreUpdate);
        assert_eq!(app.world().get::<Position>(bud).unwrap().0, first);
        app.world_mut().get_mut::<FoodBud>(bud).unwrap().plant = None;
        app.world_mut().get_mut::<Position>(bud).unwrap().0 = Vec2::ZERO;
        app.world_mut().run_schedule(FixedPreUpdate);
        assert_eq!(app.world().get::<Position>(bud).unwrap().0, Vec2::ZERO);
    }

    #[test]
    fn organ_uvs_keep_their_tissue_id_and_merge_with_stems() {
        let mut out = OrganMesh::default();
        let tint = [[0.2, 0.4, 0.1, 1.0]; 2];
        let kinds = [
            Tissue::Blade,
            Tissue::Frond,
            Tissue::Tube,
            Tissue::Plume,
            Tissue::Crystal,
            Tissue::Fruit,
        ];
        for tissue in kinds {
            let first = out.uvs.len();
            out.organ(tissue, Vec2::ZERO, Vec2::X * 9.0, 1.0, 2.0, 0.1, 5, tint);
            for uv in &out.uvs[first..] {
                // Mirrors the decoding in plant.wgsl.
                assert_eq!((uv[0] * 0.5 + 0.001).floor() as u8, tissue as u8);
                assert!(uv[1].abs() <= 1.0);
            }
        }
        assert!(out.positions.iter().flatten().all(|v| v.is_finite()));
        assert_eq!(out.positions.len(), out.uvs.len());
        assert_eq!(out.positions.len(), out.colors.len());
        for mesh in [
            build_stem_mesh(20.0, 4.0, Color::WHITE, Color::WHITE),
            build_base_mesh(Vec2::splat(8.0), Color::WHITE),
            build_bud_mesh(4.0, Color::WHITE),
        ] {
            let uvs = mesh.attribute(Mesh::ATTRIBUTE_UV_0).expect("tissue uvs");
            assert_eq!(uvs.len(), mesh.count_vertices());
        }
    }

    #[test]
    fn build_stem_mesh_is_centered_at_origin() {
        let mesh = build_stem_mesh(20.0, 4.0, Color::WHITE, Color::WHITE);
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let vals = positions.as_float3().expect("expected Float32x3 positions");
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        for v in vals {
            let p = Vec2::new(v[0], v[1]);
            min = min.min(p);
            max = max.max(p);
        }
        let center = (min + max) * 0.5;
        // X-centering is not expected: the base cap is wider than the tip cap
        // due to the intentional taper. Only check y-centering.
        assert!(
            center.y.abs() < 0.01,
            "stem mesh should be centered on y-axis, got center {:?}",
            center
        );
    }

    #[test]
    fn mark_node_blocked_propagates_to_descendants() {
        let mut skeleton = StemSkeleton {
            nodes: vec![
                StemNode {
                    local_angle: 0.0,
                    length: 0.0,
                    thickness: 1.0,
                    depth: 0,
                    parent: None,
                    children: vec![1, 2],
                    is_tip: false,
                },
                StemNode {
                    local_angle: 0.0,
                    length: 10.0,
                    thickness: 1.0,
                    depth: 1,
                    parent: Some(0),
                    children: vec![3],
                    is_tip: false,
                },
                StemNode {
                    local_angle: 0.0,
                    length: 10.0,
                    thickness: 1.0,
                    depth: 1,
                    parent: Some(0),
                    children: vec![],
                    is_tip: true,
                },
                StemNode {
                    local_angle: 0.0,
                    length: 10.0,
                    thickness: 1.0,
                    depth: 2,
                    parent: Some(1),
                    children: vec![],
                    is_tip: true,
                },
            ],
            grown_nodes: 0,
            blocked_nodes: vec![false; 4],
        };
        mark_node_blocked(&mut skeleton, 1);
        assert!(skeleton.blocked_nodes[1]);
        assert!(skeleton.blocked_nodes[3]);
        assert!(!skeleton.blocked_nodes[2]);
    }
}
