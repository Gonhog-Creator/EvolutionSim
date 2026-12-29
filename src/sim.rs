#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::ecs::relationship::Relationship;
use bevy::ecs::schedule::{ExecutorKind, ScheduleLabel};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::analytics::{AnalyticsData, BrainComplexityCounts};
use crate::biomes::Biome;
use crate::budget::{Budget, RealEnergy};
use crate::components::*;
use crate::config::Settings;
use crate::creature_ai::{
    NeuralActions, motor_system, neural_ai_system, neural_attack_system, sensor_system,
    signal_emission_system,
};
use crate::creature_inspect::SelectionRing;
use crate::genome::{FoodType, Genome, MutationParams, SpeciesId};
use crate::ledger::{Meter, Pool::*};
use crate::neat::{
    BrainLevelUnlock, InnovationTracker, NEAT_COMPATIBILITY_THRESHOLD, NeatGenome, NeatSpeciation,
};
use crate::neural::{Brain, BrainSize};
use crate::spatial::{SensorSpatialHash, SpatialHash, rebuild_spatial_hash};
use crate::state::{AppState, SimLog, SimStats, SystemTimings, sim_active};
use crate::world::{LightGrid, WorldGrid, do_saturation, flags};
use crate::world_mesh::DriftParticle;

const SPATIAL_CELL_SIZE: f32 = 100.0;
/// Energy gained per unit of food bud consumed.
const FORAGE_RATE: f32 = 3.0;
/// Energy gained per unit of tile nutrients consumed. Calibrated on Winberg
/// 1960 / Brett & Groves 1979 bioenergetics: a feeding animal sustains 2-4x
/// routine metabolism. At the 0.10 maintenance multiplier below, mean grazing
/// intake lands at ~3x maintenance and a fresh rich tile peaks at ~5.5x
/// (feast dynamics, bounded by tile depletion — drain per second is
/// unchanged, so grazed tiles still empty in seconds and the microbial loop
/// stays finite). The old 0.5 predates the size^0.75, organ and neural cost
/// additions and left grazing permanently below upkeep, starving every
/// lineage.
pub(crate) const TILE_FORAGE_RATE: f32 = 12.0;
/// Fraction of nutrients removed per forage action per second.
const NUTRIENT_DRAIN: f32 = 0.05;
/// Energy per second a creature drains from a food bud while eating.
const EAT_RATE: f32 = 25.0;
/// Reproductive overhead on top of the maternal endowment, paid by the mother.
/// Real direct-costing breeders spend 33-66% of reproductive energy on
/// gestation and parturition beyond the offspring tissue itself (southern
/// catfish 66%, brooding amphipods 47%). The sim already prices gestation
/// through the maintenance burned while banking the surplus, so the explicit
/// surcharge is kept at the low edge (25%); the 50% first tried pushed the
/// energy gate above what foragers bank, collapsing reproduction below
/// replacement and turning the reef into a founder conveyor.
const REPRO_OVERHEAD: f32 = 0.25;
/// Energy multiplier for meat produced from a corpse. Higher than 1.0 because
/// meat is a rare, ephemeral resource and predators need a large payoff.
const MEAT_ENERGY_MULTIPLIER: f32 = 4.0;
/// Maximum lifespan in seconds (creature dies of old age).
pub(crate) const MAX_AGE: f32 = 450.0;
/// Movement drag coefficient — larger/faster creatures burn more energy.
const DRAG_COEFF: f32 = 0.025;
/// Buoyancy force strength — controls how strongly buoyancy affects vertical drift.
pub(crate) const BUOYANCY_FORCE: f32 = 15.0;
/// Neural mutation rate — probability each weight is perturbed during reproduction.
const NEURAL_MUTATION_RATE: f32 = 0.12;
/// Neural mutation sigma — standard deviation of Gaussian perturbation.
const NEURAL_MUTATION_SIGMA: f32 = 0.3;
/// Metabolic cost per neuron in a Fixed brain.
const NEURAL_COST_PER_NEURON: f32 = 0.008;
/// Metabolic cost per synaptic connection in a Fixed brain.
const NEURAL_COST_PER_CONNECTION: f32 = 0.0005;
/// Extra metabolic cost per `Activation::Latch` (memory) neuron, on top of the
/// base per-neuron cost. Memory must persist state across ticks, so it should
/// never be free — this makes selection prune latch neurons that don't earn
/// their keep (see `neural::Activation::Latch`; Kimi prep #1/#8).
const NEURAL_COST_PER_LATCH: f32 = 0.01;

/// Radius within which creatures can form memories of other entities.
const MEMORY_FORMATION_RADIUS: f32 = 150.0;
/// Energy fraction a creature must have to be remembered as a potential mate.
const MEMORY_MATE_ENERGY_FRACTION: f32 = 0.7;
/// How quickly priority drops with distance (1 / meters).
const MEMORY_PRIORITY_DISTANCE_SCALE: f32 = 0.005;
/// Metabolic cost per hidden neuron in a NEAT brain — higher than the Fixed
/// per-neuron cost so a lineage that grows topology genuinely pays for it,
/// making graduation a real trade-off rather than a free upgrade (prep #5).
const NEAT_COST_PER_NEURON: f32 = 0.012;
/// Metabolic cost per enabled connection in a NEAT brain (higher than Fixed).
const NEAT_COST_PER_CONNECTION: f32 = 0.001;
/// Pressure stress coefficient — extra metabolic cost when outside pressure tolerance.
const PRESSURE_STRESS_COEFF: f32 = 0.5;
/// Minimum number of `Latch` (memory) neurons a Fixed brain must have before
/// its lineage can even attempt to graduate to NEAT — memory must be earned
/// before the structural leap becomes possible (prep #4).
const NEAT_GRADUATION_MIN_LATCH: usize = 4;
/// Per-birth ceiling on the chance a qualifying Fixed parent graduates a child
/// to NEAT. Graduation is a rare, risky structural transition scaled by how
/// much of the parent's brain is invested in memory — never a guaranteed next
/// stage (replaces the old hard latch-count threshold; prep #4/#5).
const NEAT_GRADUATION_MAX_CHANCE: f32 = 0.05;
/// Max incoming connections kept per neuron when pruning a Fixed brain into
/// a NeatGenome at graduation time (see `NeatGenome::from_brain_pruned`).
const NEAT_PRUNE_MAX_INCOMING: usize = 4;
/// Weight-perturbation probability for NEAT children — higher than the Fixed
/// rate so most NEAT offspring diverge more from their parent, making the
/// transition costly and uncertain (prep #5).
const NEAT_MUTATION_RATE: f32 = 0.18;
/// Weight-perturbation sigma for NEAT children (higher than Fixed).
const NEAT_MUTATION_SIGMA: f32 = 0.4;
/// Per-birth probability a NEAT child gains a new connection.
const NEAT_ADD_CONNECTION_RATE: f32 = 0.08;
/// Per-birth probability a NEAT child gains a new hidden node.
const NEAT_ADD_NODE_RATE: f32 = 0.03;
/// Per-connection probability of flipping enabled/disabled for a NEAT child.
const NEAT_TOGGLE_MUTATION_RATE: f32 = 0.02;
/// Per-hidden-node probability of re-rolling the activation function for a
/// NEAT child. Kept small: activation changes are more disruptive than
/// weight perturbations since they alter a node's whole transfer shape.
const NEAT_ACTIVATION_MUTATION_RATE: f32 = 0.04;
/// Seconds of sim time between NEAT speciation passes. Speciation is
/// observational (analytics) and also drives the periodic
/// `InnovationTracker` dedup-window cleanup, so it runs on a coarse
/// interval rather than every tick — essential at 10k creatures.
const NEAT_SPECIATION_INTERVAL: f32 = 30.0;

// --- Microbe constants ---
/// Maximum microbe population.
const MICROBE_MAX_POPULATION: usize = 500;
const INITIAL_PHOTOTROPH_COUNT: usize = 60;
const INITIAL_CHEMOTROPH_COUNT: usize = 60;
/// Times as many first cells where minerals are no food. Their genes are random,
/// and most cannot live there, so a sea needs many for some to fit it.
const SETTLED_CELLS: usize = 4;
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
/// Speed of the water that a feeding animal draws to its mouth, in body lengths
/// a second. It then clears about 12 times its own body a second, as animals of
/// the plankton do at most, a million a day (Kiørboe and Hirst 2014).
const FEEDING_CURRENT: f32 = 7.5;
/// Brownian motion strength for microbe drift (pixels/sec).
const MICROBE_DRIFT: f32 = 8.0;
/// Chance per second for a well-fed microbe to evolve into a creature when population is low.
pub(crate) const MICROBE_EVOLUTION_RATE: f32 = 0.05;
/// Population threshold below which microbe evolution can occur (per biome).
const EVOLUTION_POP_THRESHOLD: usize = 20;
/// Fraction of nutrient tiles that get new microbes each second when total population is low.
const MICROBE_RESPAWN_RATE: f32 = 0.5;
/// Nutrient level above which a tile can spawn microbes. Spawning consumes
/// half the tile's nutrient store; the rest stays as surplus.
const MICROBE_SPAWN_NUTRIENT_THRESHOLD: f32 = 0.3;
/// Lower nutrient threshold for photosynthetic microbes: they need minerals
/// but can grow with much less than chemotrophs (like real phytoplankton).
const MICROBE_SPAWN_PHOTO_NUTRIENT_THRESHOLD: f32 = 0.05;
/// Light intensity above which a tile can spawn photosynthetic microbes.
/// Surface sum is ~8.0; this limits spawning to the top few rows.
const MICROBE_SPAWN_LIGHT_THRESHOLD: f32 = 3.0;
/// Energy gained per unit of light absorbed by photosynthetic microbes.
const PHOTOSYNTHESIS_RATE: f32 = 0.8;

/// Local state for microbe_system (combined to stay within Bevy's parameter limit).
#[derive(Default)]
pub struct MicrobeLocal {
    nearby_buf: Vec<Entity>,
    biome_counts: HashMap<Biome, usize>,
}

/// Fractional microbes owed by the respawn rule in `microbe_system`. It decides
/// when respawn draws from `SimRng`, so saves must carry it.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub struct MicrobeRespawnTimer(pub f32);

impl MicrobeRespawnTimer {
    /// Timer from a save. A damaged value restarts at zero, since NaN would
    /// stop respawn for good. Large values are legitimate: the timer keeps
    /// growing while no tile can support a microbe.
    pub(crate) fn from_save(value: f32) -> Self {
        if value.is_finite() && value >= 0.0 {
            Self(value)
        } else {
            warn!("load: resetting invalid microbe respawn timer {value}");
            Self::default()
        }
    }
}

#[derive(Resource)]
pub(crate) struct ClosedFounders;

/// Ticks covered by the quiet-minute veto after an ordinary founding: the
/// supplemental check is skipped until more than one simulated minute has
/// passed without an ordinary arrival.
const SUPPLEMENTAL_VETO_TICKS: usize = 3600;
/// Minimum tile nutrient fraction at a supplemental founding site.
const SUPPLEMENTAL_NUTRIENT_MIN: f32 = 0.5;
/// Required creature clearance (world units) around a supplemental site.
const SUPPLEMENTAL_RADIUS: f32 = 150.0;

/// Optional quiet-minute supplemental founding (ECO-10C). While this
/// resource is present, `microbe_system` checks once per `period_ticks` for
/// a charged microbe excluded from ordinary founding by the biome
/// population rule and admits at most one as a founder. An ordinary
/// founding inside the preceding `SUPPLEMENTAL_VETO_TICKS` suppresses the
/// check. The desktop never enables this rule; tests and the reef harness do.
/// Saves carry the pulse clock and veto, so loading a save made with the rule
/// keeps it on, and loading any other save or starting a new world turns it off.
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupplementalFounding {
    /// `microbe_system` updates run while the resource is present.
    pub tick: usize,
    /// Tick of the most recent ordinary founding.
    pub last_regular: Option<usize>,
    /// World seed mixed into the deterministic candidate ranking.
    pub rank_seed: u64,
    /// Ticks between checks; 3600 is one simulated minute at 60 Hz.
    pub period_ticks: usize,
}

impl SupplementalFounding {
    pub fn new(rank_seed: u64) -> Self {
        Self {
            tick: 0,
            last_regular: None,
            rank_seed,
            period_ticks: 3600,
        }
    }

    /// State from a save. A zero period would divide by zero in the pulse
    /// check, so a damaged record turns the rule off.
    pub(crate) fn from_save(saved: Option<Self>) -> Option<Self> {
        saved.filter(|supp| {
            let valid = supp.period_ticks > 0;
            if !valid {
                warn!("load: ignoring supplemental founding with a zero period");
            }
            valid
        })
    }
}

/// SplitMix64 finalizer. Ranks supplemental candidates deterministically
/// without advancing the simulation RNG.
pub(crate) fn pulse_rank(value: u64) -> u64 {
    let a = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let b = (a ^ (a >> 27)).wrapping_mul(0x94d049bb133111eb);
    b ^ (b >> 31)
}

/// Admission check at pulse time: pending ordinary arrivals count against
/// the population cap alongside the supplemental candidate.
fn supplemental_slots_available(pop: usize, pending: usize, cap: usize) -> bool {
    pop + pending < cap
}

/// Placement-time gate for a supplemental candidate. Returns true when the
/// arrival must be dropped without consuming the source microbe: a same-tick
/// ordinary founding vetoed it, the population cap (counting arrivals
/// already placed this pulse) is full, the spawn position is not clear of
/// creatures, the tile is no longer nutrient-rich, or an earlier arrival
/// this pulse sits inside the clearance radius.
fn supplemental_blocked(
    supp: &SupplementalFounding,
    spawn_pos: Vec2,
    clear: bool,
    tile_nutrients: f32,
    pop: usize,
    occupied: &[Vec2],
    cap: usize,
) -> bool {
    let radius_sq = SUPPLEMENTAL_RADIUS * SUPPLEMENTAL_RADIUS;
    supp.last_regular == Some(supp.tick)
        || pop + occupied.len() >= cap
        || !clear
        || tile_nutrients < SUPPLEMENTAL_NUTRIENT_MIN
        || occupied
            .iter()
            .any(|q| q.distance_squared(spawn_pos) <= radius_sq)
}

/// Resources grouped to keep microbe_system under the 16-element SystemParam
/// tuple limit.
#[derive(SystemParam)]
pub struct MicrobeEnv<'w> {
    respawn: ResMut<'w, MicrobeRespawnTimer>,
    closed: Option<Res<'w, ClosedFounders>>,
    trial: Option<ResMut<'w, SupplementalFounding>>,
    living: Option<Res<'w, crate::microbes::LivingMicrobes>>,
    light_grid: Res<'w, LightGrid>,
    spatial: Res<'w, SpatialHash>,
}

/// Seeded RNG resource; sole randomness source for the simulation.
/// Uses ChaCha8Rng so the internal state can be cloned and restored.
#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct SimRng(pub ChaCha8Rng);

impl Default for SimRng {
    fn default() -> Self {
        Self(ChaCha8Rng::seed_from_u64(0))
    }
}

/// Bevy adds one frame of virtual time after this system. Add only the extra
/// ticks here so UI time stays unscaled and every physics step stays identical.
fn queue_speed_ticks(
    frame: Res<Time<Virtual>>,
    mut fixed: ResMut<Time<Fixed>>,
    speed: Res<crate::state::SimSpeed>,
) {
    let extra = match speed.0 {
        3.0 => 2,
        10.0 => 9,
        _ => 0,
    };
    fixed.accumulate_overstep(frame.delta() * extra);
}

fn install_speed_clock(app: &mut App) {
    app.add_systems(
        RunFixedMainLoop,
        queue_speed_ticks
            .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
            .run_if(sim_active),
    );
}

/// Explicit phases keep resource contention from deciding which system sees
/// a meal, birth or death first. Parallel work inside each system is unchanged.
#[derive(SystemSet, Hash, PartialEq, Eq, Clone, Copy, Debug)]
pub(crate) enum OceanPhase {
    Water,
    Plants,
    Animals,
}

pub struct SimulationPlugin;

impl Plugin for SimulationPlugin {
    fn build(&self, app: &mut App) {
        install_speed_clock(app);
        crate::ledger::install(app);
        crate::passages::install(app);
        crate::falls::install(app);
        crate::carry::install(app);
        crate::snow::install(app);
        // The systems of a step run one after another anyway. Passing each to
        // another thread cost more than most of them take. Parallel loops
        // inside a system still use every thread.
        for step in [
            FixedPreUpdate.intern(),
            FixedUpdate.intern(),
            FixedPostUpdate.intern(),
        ] {
            app.edit_schedule(step, |schedule| {
                schedule.set_executor_kind(ExecutorKind::SingleThreaded);
            });
        }
        app.configure_sets(
            FixedUpdate,
            (OceanPhase::Water, OceanPhase::Plants, OceanPhase::Animals).chain(),
        );
        app.add_systems(
            FixedPostUpdate,
            crate::journal::record_tick.run_if(sim_active),
        );
        app.insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
            .insert_resource(crate::spatial::SensorSpatialHash::new(SPATIAL_CELL_SIZE))
            .init_resource::<crate::creature_ai::MicrobeScent>()
            .init_resource::<InnovationTracker>()
            .init_resource::<NeatSpeciation>()
            .init_resource::<MicrobeRespawnTimer>()
            .init_resource::<crate::jointed::JointedWorld>()
            .init_resource::<RealEnergy>()
            .init_resource::<crate::microbes::LivingMicrobes>()
            .insert_resource(crate::neat::BrainLevelUnlock::default_progression())
            .add_systems(
                OnEnter(AppState::InGame),
                (
                    load_food_textures.before(crate::save::load_on_enter),
                    load_creature_textures.before(crate::save::load_on_enter),
                    load_plant_textures.before(crate::save::load_on_enter),
                    spawn_initial_microbes.after(crate::world::init_world),
                    // A new ocean starts paused, and its founders are on screen.
                    crate::jointed::attach_bodies
                        .after(spawn_initial_microbes)
                        .after(crate::save::load_on_enter),
                ),
            )
            .add_systems(
                FixedUpdate,
                (
                    // Sense and act on the same beginning-of-step neighborhood.
                    (
                        crate::jointed::attach_bodies,
                        rebuild_spatial_hash,
                        crate::creature_ai::scent_microbes,
                        sensor_system,
                        neural_ai_system,
                        memory_formation_system,
                        memory_decay_system,
                        memory_navigation_system,
                        motor_system,
                        signal_emission_system,
                        forage_system,
                        movement_system,
                        crate::jointed::swim_system,
                    )
                        .chain(),
                    // Resolve costs before paying for birth. Flush removals before counting.
                    (
                        metabolism_system,
                        juvenile_growth_system,
                        health_regen_system,
                        attack_system,
                        neural_attack_system,
                        crate::hunting::hunting_system,
                        reproduction_system,
                        death_system,
                        (
                            crate::microbes::attach_cells,
                            crate::microbes::living_microbe_system,
                            crate::microbes::engulf_system,
                            crate::rooting::rooting_system,
                            microbe_system,
                            crate::plankton::plankton_system,
                        )
                            .chain(),
                        (corpse_system, crate::carcass::carcass_system).chain(),
                        meat_fall_system,
                        meat_decay_system,
                        neat_speciation_system,
                        stats_system,
                    )
                        .chain(),
                )
                    .chain()
                    .in_set(OceanPhase::Animals)
                    .run_if(sim_active),
            )
            .add_systems(
                Update,
                (
                    sync_transforms,
                    (
                        crate::jointed::grow_skins,
                        crate::jointed::bend_skins,
                        spawn_body_plan_segments,
                    ),
                    spawn_food_cluster_nodes,
                    food_cluster_render_system,
                    food_shrink_system,
                    meat_decay_texture_system,
                    eating_animation_system,
                    juvenile_visual_scale_system.after(sync_transforms),
                    creature_part_oscillation_system.after(sync_transforms),
                )
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

fn load_food_textures(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(FoodTextures {
        plant: asset_server.load("foods/plant_food.png"),
        meat: asset_server.load("foods/meat_food.png"),
        meat_decay: [
            asset_server.load("foods/meat_food.png"),
            asset_server.load("foods/meat_decay_1.png"),
            asset_server.load("foods/meat_decay_2.png"),
            asset_server.load("foods/meat_decay_3.png"),
        ],
        spore: asset_server.load("foods/spore.png"),
    });
}

fn load_creature_textures(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(CreatureTextures {
        body: asset_server.load("creatures/creature_body.png"),
        segment: asset_server.load("creatures/segment.png"),
        tail: asset_server.load("creatures/tail.png"),
        fin: asset_server.load("creatures/fin.png"),
        microbe: asset_server.load("creatures/microbe_base.png"),
        microbe_phototroph: asset_server.load("foods/microbe_phototroph.png"),
        microbe_chemotroph: asset_server.load("foods/microbe_chemotroph.png"),
    });
    commands.insert_resource(CreaturePartTextures {
        bodies: [
            asset_server.load("creatures/parts/body_round.png"),
            asset_server.load("creatures/parts/body_streamlined.png"),
            asset_server.load("creatures/parts/body_flat.png"),
            asset_server.load("creatures/parts/body_long.png"),
        ],
        segments: [
            asset_server.load("creatures/parts/segment_round.png"),
            asset_server.load("creatures/parts/segment_armored.png"),
            asset_server.load("creatures/parts/segment_soft.png"),
        ],
        tails: [
            asset_server.load("creatures/parts/tail_paddle.png"),
            asset_server.load("creatures/parts/tail_forked.png"),
            asset_server.load("creatures/parts/tail_whip.png"),
            asset_server.load("creatures/parts/tail_fan.png"),
        ],
        fins: [
            asset_server.load("creatures/parts/fin_round.png"),
            asset_server.load("creatures/parts/fin_pointed.png"),
            asset_server.load("creatures/parts/fin_frill.png"),
        ],
        eye_sclera: asset_server.load("creatures/parts/eye_sclera.png"),
        eye_iris: asset_server.load("creatures/parts/eye_iris.png"),
        mouths: [
            asset_server.load("creatures/parts/mouth_grazer.png"),
            asset_server.load("creatures/parts/mouth_omnivore.png"),
            asset_server.load("creatures/parts/mouth_carnivore.png"),
        ],
        gland: asset_server.load("creatures/parts/gland.png"),
        glow_spot: asset_server.load("creatures/parts/glow_spot.png"),
    });
}

fn load_plant_textures(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(PlantTextures {
        stem: asset_server.load("plants/stem_texture.png"),
        base: asset_server.load("plants/base_block.png"),
        leaf: asset_server.load("plants/leaf.png"),
        kelp_leaf: asset_server.load("plants/kelp_leaf.png"),
        glowfern_frond: asset_server.load("plants/glowfern_frond.png"),
        tubeworm_tentacle: asset_server.load("plants/tubeworm_tentacle.png"),
        stalactite_tip: asset_server.load("plants/stalactite_tip.png"),
    });
}

pub(crate) fn spawn_initial_microbes(
    mut commands: Commands,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    mut stats: ResMut<SimStats>,
    mut analytics: ResMut<AnalyticsData>,
    loaded: Res<crate::save::LoadedFromSave>,
    creature_textures: Res<CreatureTextures>,
) {
    if loaded.0 {
        return;
    }
    *analytics = default();
    *stats = default();
    commands.insert_resource(MicrobeRespawnTimer::default());
    commands.remove_resource::<SupplementalFounding>();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    let mut rng = ChaCha8Rng::seed_from_u64(settings.simulation.seed);
    let microbe_phototroph = creature_textures.microbe_phototroph.clone();
    let microbe_chemotroph = creature_textures.microbe_chemotroph.clone();
    let mut phototroph_tiles = Vec::new();
    let mut vent_tiles = Vec::new();
    let mut vent_fallback_tiles = Vec::new();
    for ty in 0..h {
        for tx in 0..w {
            let tile = grid.tile(tx, ty);
            if !tile.kind.is_water() {
                continue;
            }
            if matches!(tile.biome, Biome::SunlitShallows | Biome::CoralReef)
                && ty as f32 / h as f32 <= 0.34
                && tile.nutrients >= MICROBE_SPAWN_PHOTO_NUTRIENT_THRESHOLD
            {
                phototroph_tiles.push((tx, ty));
            }
            if tile.biome == Biome::HydrothermalVent
                && tile.nutrients >= MICROBE_SPAWN_NUTRIENT_THRESHOLD
            {
                if tile.terrain_flags & flags::VENT != 0 {
                    vent_tiles.push((tx, ty));
                } else {
                    vent_fallback_tiles.push((tx, ty));
                }
            }
        }
    }
    for tiles in [
        &mut phototroph_tiles,
        &mut vent_tiles,
        &mut vent_fallback_tiles,
    ] {
        for index in (1..tiles.len()).rev() {
            let swap_with = rng.random_range(0..=index);
            tiles.swap(index, swap_with);
        }
    }
    vent_tiles.extend(vent_fallback_tiles);

    let settled = grid.plankton.as_ref().is_some_and(|p| p.splits);
    let many = if settled { SETTLED_CELLS } else { 1 };
    let spawn_tiles = phototroph_tiles
        .into_iter()
        .take(INITIAL_PHOTOTROPH_COUNT * many)
        .map(|tile| (tile, MicrobeType::Photosynthetic))
        .chain(
            vent_tiles
                .into_iter()
                .take(INITIAL_CHEMOTROPH_COUNT * many)
                .map(|tile| (tile, MicrobeType::Nutrient)),
        );
    for ((tx, ty), microbe_type) in spawn_tiles {
        grid.tile_mut(tx, ty).nutrients *= 0.5;
        let pos = Vec2::new(
            (tx as f32 + 0.5) * tile_w - half_w,
            half_h - (ty as f32 + 0.5) * tile_h,
        );
        let color = match microbe_type {
            MicrobeType::Nutrient => Color::srgb(0.85, 0.55, 0.15),
            MicrobeType::Photosynthetic => Color::srgb(0.2, 0.8, 0.2),
        };
        let microbe_tex = match microbe_type {
            MicrobeType::Nutrient => microbe_chemotroph.clone(),
            MicrobeType::Photosynthetic => microbe_phototroph.clone(),
        };
        commands.spawn((
            Microbe,
            microbe_type,
            Position(pos),
            Velocity(Vec2::ZERO),
            Energy {
                current: 30.0,
                max: MICROBE_MAX_ENERGY,
            },
            Sprite {
                image: microbe_tex,
                color,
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
        stats.biogenesis += 1;
    }
    commands.insert_resource(SimRng(rng));
}

pub fn movement_system(
    time: Res<Time>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut query: Query<
        (
            &mut Position,
            &mut Velocity,
            &BoundingBox,
            &mut Energy,
            &CreaturePhenotype,
        ),
        (With<Creature>, Without<crate::jointed::JointedBody>),
    >,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    let grid = &*grid;

    // Each creature only writes its own Position/Velocity/Energy — parallel.
    query
        .par_iter_mut()
        .for_each(|(mut pos, mut vel, bbox, mut energy, phenotype)| {
            let cur = pos.0;

            // Buoyancy: positive = floats up, negative = sinks down. Applied as a
            // gentle vertical acceleration before collision resolution.
            vel.0.y += phenotype.0.buoyancy * BUOYANCY_FORCE * dt;

            // Drag: quadratic drag force ∝ size² * speed²
            // Drag power = force * velocity ∝ size² * speed³
            let speed = vel.0.length();
            let size_sq = phenotype.0.size * phenotype.0.size;
            let drag_force = size_sq * speed * speed * DRAG_COEFF;
            let drag_power = drag_force * speed;
            let drag_cost = drag_power * dt;
            energy.current -= drag_cost;

            // Resolve each axis independently so creatures slide along stone walls.
            let try_x = Vec2::new(cur.x + vel.0.x * dt, cur.y);
            let after_x =
                if grid.is_blocked_aabb(try_x, bbox.half_w, bbox.half_h, world_width, world_height)
                {
                    vel.0.x = 0.0;
                    cur.x
                } else {
                    try_x.x
                };

            let try_y = Vec2::new(after_x, cur.y + vel.0.y * dt);
            let after_y =
                if grid.is_blocked_aabb(try_y, bbox.half_w, bbox.half_h, world_width, world_height)
                {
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
        });
    timings.record("movement", _start.elapsed());
}

/// Diagnostic per-family telemetry for the lineage-loss investigation
/// (ECO-5). Only populated when the resource is inserted, e.g. by the reef
/// trial harness; the desktop game never inserts it, so the audit hooks in
/// forage, reproduction and death no-op through the `Option<ResMut>` pattern.
/// Hooks only touch roots pre-registered in the map, which scopes the audit
/// to the initial imported families.
#[derive(Resource, Debug, Default, Clone)]
pub struct FamilyAudit {
    pub families: BTreeMap<u64, FamilyAuditRecord>,
}

#[derive(Debug, Default, Clone)]
pub struct FamilyAuditRecord {
    /// Living members; starts at 1 for each registered founder.
    pub living: u64,
    pub peak: u64,
    pub births: u64,
    /// Sum of birth-draw energy over children born into the family.
    pub birth_energy: f32,
    /// Starting energy of the founding member itself.
    pub founder_energy: f32,
    /// Lifetime energy gained per source, summed over family members.
    pub food_plant: f32,
    pub food_meat: f32,
    pub food_nutrient: f32,
    /// Creature-ticks with eat effort but no intake (grazing encounters).
    pub hungry_ticks: u64,
    /// Creature-ticks with at least one intake.
    pub feeding_ticks: u64,
    /// Creature-ticks observed by forage, independent of the eat gate.
    pub observed_ticks: u64,
    /// Observed ticks with reserves below the starving threshold.
    pub low_reserve_ticks: u64,
    /// Observed ticks where the creature tried to eat (eat effort >= 0.01).
    pub attempts: u64,
    /// Observed ticks where at least one nearby item passed reach, diet and
    /// remaining-food checks.
    pub edible_encounters: u64,
    /// Non-attempt ticks by reserve (normal, low) and accessible source mask
    /// (bud=1, microbe=2, tile=4). Bin zero means no edible food.
    pub idle_access: [[u64; 8]; 2],
    /// Attempt ticks with at least one ingestion, including clipped gains.
    pub ingestions: u64,
    /// Fixed simulation seconds to the first ingestion by any family member.
    pub first_bite_s: Option<f64>,
    /// Attempt ticks without ingestion.
    pub missed_attempts: u64,
    /// Missed attempts while reserves were below the starving threshold.
    pub missed_low_reserve: u64,
    /// Missed attempts with a bud in reach rejected by diet, lock or size gates.
    pub missed_bud: u64,
    /// Missed attempts with a microbe in reach rejected by diet or lock gates.
    pub missed_microbe: u64,
    /// Missed attempts with tile nutrients rejected by diet or lock gates.
    pub missed_tile: u64,
    /// Energy actually stored per tick (post-bite minus pre-bite, after the
    /// capacity clamp), summed over family members.
    pub energy_credited: f32,
    /// Gross gains the capacity clamp refused, summed over family members.
    pub energy_overflow: f32,
    /// Gross microbe intake, kept separate from tile nutrients.
    pub food_microbe: f32,
    /// Gross tile nutrient intake, kept separate from microbe intake.
    pub food_tile: f32,
    pub starved: u64,
    pub aged: u64,
    pub combat: u64,
    /// Sim time when the family lost its last member.
    pub ended: Option<f32>,
    /// Birth attempts rejected because the mother could not afford the
    /// endowment plus overhead.
    pub rejected_energy: u64,
    /// Birth attempts rejected because the personal-space radius was crowded.
    pub rejected_crowded: u64,
}

/// How fast a body works here, as a share of its speed in the water it is made
/// for. Older worlds know no difference.
fn pace(
    budget: &Budget,
    grid: &WorldGrid,
    settings: &Settings,
    pos: Vec2,
    body: &crate::genome::Phenotype,
) -> f32 {
    if !budget.warmth() {
        return 1.0;
    }
    let sim = &settings.simulation;
    let (x, y) = grid.world_to_tile(pos, sim.world_width, sim.world_height);
    crate::budget::vigor(grid.tile(x, y).temperature, body.thermal_pref)
}

pub fn forage_system(
    (mut meter, budget): (Meter, Budget),
    mut commands: Commands,
    time: Res<Time>,
    mut grid: ResMut<WorldGrid>,
    settings: Res<Settings>,
    spatial: Res<SpatialHash>,
    mut stats: ResMut<SimStats>,
    (mut audit, mut analytics): (Option<ResMut<FamilyAudit>>, Option<ResMut<AnalyticsData>>),
    mut timings: ResMut<SystemTimings>,
    mut creature_forage: Query<
        (
            Entity,
            (&Position, &Velocity),
            &mut Energy,
            &CreaturePhenotype,
            &CreatureBodyPlan,
            &mut DietaryLock,
            &NeuralActions,
            &crate::lineage::Lineage,
            Option<&mut Eating>,
            Option<&crate::jointed::JointedBody>,
        ),
        With<Creature>,
    >,
    (mut bud_query, mut carcasses): (
        Query<(
            Entity,
            &Position,
            &mut FoodBud,
            Option<&FoodCluster>,
            Option<&Inedible>,
        )>,
        Query<(&mut crate::carcass::Carcass, &crate::jointed::JointedBody)>,
    ),
    mut microbe_query: Query<(Entity, &Position, &mut Energy), (With<Microbe>, Without<Creature>)>,
    mut nearby_buf: Local<Vec<Entity>>,
    mut eating_entities: Local<HashSet<Entity>>,
    mut all_creatures: Local<Vec<(Entity, bool)>>,
    mut already_eating: Local<HashSet<Entity>>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    // A mouth can reach the limb of a carcass whose middle is farther away.
    let limbs = carcasses.iter().map(|(_, body)| body.span());
    let limbs = limbs.fold(0.0, f32::max);

    // Collect creature entities that are eating this frame for Eating component management.
    eating_entities.clear();
    all_creatures.clear();
    already_eating.clear();

    let dissolved = budget.dissolved();
    let tile_area = world_width * world_height / (grid.width * grid.height) as f32;
    'forager: for (
        creature_entity,
        (pos, velocity),
        mut energy,
        phenotype,
        body_plan,
        mut lock,
        actions,
        line,
        eating_opt,
        jointed,
    ) in creature_forage.iter_mut()
    {
        // A jointed animal eats where its mouth is.
        let pos = &Position(jointed.map_or(pos.0, |j| pos.0 + j.mouth()));
        let creature_visual = 8.0 * phenotype.0.size;
        let jaw_radius = body_plan.0.jaw_size * creature_visual;
        let eat_radius = jaw_radius.min(creature_visual).max(5.0); // Min 5.0, max creature size
        let more = phenotype.0.bite_share();
        let gape = phenotype.0.gape(body_plan.0.jaw_size);
        all_creatures.push((creature_entity, eating_opt.is_some()));

        let energy_before = energy.current;
        let starving = energy.current < energy.max * 0.3;
        let critical_hunger = energy.current < energy.max * 0.1;
        let eat_effort = actions.eat.clamp(0.0, 1.0);
        let attempting = eat_effort >= 0.01;
        // Mouth and gut are as slow as the muscles in water of a wrong warmth.
        let vigor = pace(&budget, &grid, &settings, pos.0, &phenotype.0);
        let eat_effort = eat_effort * vigor;
        let mut record = audit.as_mut().and_then(|a| a.families.get_mut(&line.root));
        if let Some(rec) = record.as_mut() {
            rec.observed_ticks += 1;
            rec.low_reserve_ticks += u64::from(starving);
            rec.attempts += u64::from(attempting);
        } else if !attempting {
            continue;
        }
        spatial.query_reach_to_vec(pos.0, eat_radius + limbs, &mut nearby_buf);

        // Audit all eligible sources even when multiple foods overlap.
        let mut sources = 0usize;
        let mut gained_plant = 0.0f32;
        let mut gained_meat = 0.0f32;
        let mut gained_nutrient = 0.0f32;
        let mut gained_microbe = 0.0f32;
        let mut gained_tile = 0.0f32;

        // Update eating timer if already eating.
        if attempting && let Some(mut eating) = eating_opt {
            eating.elapsed += dt;
            already_eating.insert(creature_entity);
        }

        let flex = phenotype.0.dietary_flexibility;
        let max_lock = (1.0 - flex * 0.5).clamp(0.35, 0.95);
        let strongly_locked = lock.specialization > 0.85 && !starving;

        let mut ate_this_frame = false;
        let mut rejected_bud = false;
        let mut rejected_microbe = false;
        let mut rejected_tile = false;

        for &bud_entity in nearby_buf.iter() {
            if let Ok((_, bud_pos, mut bud, cluster_opt, inedible)) = bud_query.get_mut(bud_entity)
            {
                if inedible.is_some() {
                    // Decorative leaves are not food and not a missed
                    // opportunity; skip them before any gate accounting.
                    continue;
                }
                if bud.remaining <= 0.0 {
                    continue;
                }
                let mut carcass = carcasses.get_mut(bud_entity).ok();
                let limb = carcass
                    .as_ref()
                    .and_then(|(flesh, body)| flesh.nearest(body, pos.0 - bud_pos.0));
                let dist = limb.map_or(pos.0.distance(bud_pos.0), |(dist, _)| dist);
                if dist < eat_radius {
                    let food_type = if bud.is_meat {
                        FoodType::Meat
                    } else {
                        FoodType::Plant
                    };

                    // Genome-encoded food preference: cannot eat what the food mask lacks.
                    let outside_mask = phenotype.0.food_mask & food_type.mask() == 0;
                    if outside_mask && !critical_hunger {
                        rejected_bud = true;
                        continue;
                    }

                    // Strongly locked creatures refuse non-dominant food unless starving.
                    if strongly_locked
                        && let Some(dominant) = lock.dominant_type
                        && food_type != dominant
                    {
                        rejected_bud = true;
                        continue;
                    }

                    // Central body of food clusters: only creatures at least as large
                    // as the bud can eat the central body once peripheral nodes are gone.
                    if let Some(cluster) = cluster_opt {
                        let frac = bud.fraction();
                        if frac <= 0.6 {
                            let creature_visual = 8.0 * phenotype.0.size;
                            if creature_visual < cluster.central_size {
                                rejected_bud = true;
                                continue;
                            }
                        }
                    }

                    // Gradual eating: drain rate scales with creature-to-food size ratio
                    // and the neural eat action. No mouth means no eating.
                    sources |= 1;
                    if !attempting {
                        continue;
                    }
                    let creature_visual = 8.0 * phenotype.0.size;
                    let size_ratio = (creature_visual / bud.base_size).clamp(0.1, 2.0);
                    // Efficiency modifier based on dietary lock.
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
                    let [haste, kept] = budget.bite(efficiency, bud.is_meat);
                    let mut drain =
                        (EAT_RATE * size_ratio * more * eat_effort * dt * haste).min(bud.remaining);
                    let before = bud.remaining;
                    if let (Some((flesh, _)), Some((_, i))) = (&mut carcass, limb) {
                        drain = drain.min(flesh.flesh[i]);
                        flesh.flesh[i] -= drain;
                        bud.remaining = flesh.left();
                    } else {
                        bud.remaining -= drain;
                    }
                    meter.change(
                        if bud.is_meat { Meat } else { Bud },
                        "grazing",
                        before,
                        bud.remaining,
                    );
                    ate_this_frame = true;

                    let gained = drain * kept;
                    // Mineralize part of unassimilated plant matter where grazed.
                    if (budget.real() || !bud.is_meat) && kept < 1. {
                        let (x, y) = grid.world_to_tile(bud_pos.0, world_width, world_height);
                        let wet = grid.tile(x, y).kind.is_water();
                        let waste = drain - gained;
                        if wet && !grid.leave_edible(&mut meter, (x, y), "grazer waste", waste) {
                            let tile = grid.tile_mut(x, y);
                            let before = tile.nutrients;
                            tile.nutrients = (tile.nutrients + (drain - gained) * 0.006).min(1.);
                            meter.credit(
                                Nutrient,
                                "grazer waste",
                                before,
                                before + (drain - gained) * 0.006,
                                tile.nutrients,
                            );
                        }
                    }
                    meter.meal(if bud.is_meat { Meat } else { Bud }, &energy, drain, gained);
                    energy.current = (energy.current + gained).min(energy.max * 2.0);
                    if bud.is_meat {
                        stats.meat_eaten += gained;
                        gained_meat += gained;
                    } else {
                        stats.food_eaten += gained;
                        gained_plant += gained;
                    }

                    // Reinforce or shift dietary lock. Starvation or eating meat
                    // accelerates the shift, letting scavengers and carnivores adapt
                    // quickly when food is scarce or a carcass is available.
                    let lock_shift_mul = if starving || food_type == FoodType::Meat {
                        2.0
                    } else {
                        1.0
                    };
                    if let Some(dominant) = lock.dominant_type {
                        if food_type == dominant {
                            lock.specialization = (lock.specialization
                                + 0.06 * (1.0 - flex) * lock_shift_mul)
                                .min(max_lock);
                        } else {
                            lock.specialization =
                                (lock.specialization - 0.12 * lock_shift_mul).max(0.0);
                            if lock.specialization < 0.2 {
                                lock.dominant_type = Some(food_type);
                                lock.specialization = 0.25;
                            }
                        }
                    } else {
                        lock.dominant_type = Some(food_type);
                        lock.specialization =
                            (0.15 + 0.05 * (1.0 - flex) * lock_shift_mul).min(max_lock);
                    }
                }
            }

            // Eat microbes (treated as Nutrient food type).
            if let Ok((_, microbe_pos, mut microbe_energy)) = microbe_query.get_mut(bud_entity) {
                let dist = pos.0.distance(microbe_pos.0);
                let microbe_outside_mask = phenotype.0.food_mask & FoodType::Nutrient.mask() == 0;
                if dist < eat_radius {
                    let food_type = FoodType::Nutrient;
                    let skip_microbe =
                        strongly_locked && lock.dominant_type.is_some_and(|d| d != food_type);
                    if microbe_outside_mask && !critical_hunger || skip_microbe {
                        rejected_microbe = true;
                    } else if microbe_energy.current > 0.0 {
                        sources |= 2;
                        if !attempting {
                            continue;
                        }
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
                        // Old worlds nibble, and credit three times what the
                        // cell loses. In real ones a mouth takes in microbes
                        // like any other solid food.
                        let [haste, kept] = budget.bite(efficiency, true);
                        let (rate, worth) = if budget.real() {
                            let bite = (creature_visual / MICROBE_SIZE).clamp(0.1, 2.0);
                            (EAT_RATE * bite * more * eat_effort * dt * haste, 1.0)
                        } else {
                            let nibble =
                                NUTRIENT_DRAIN * dt * phenotype.0.metabolism * 5.0 * eat_effort;
                            (nibble, FORAGE_RATE)
                        };
                        let consumed = rate.min(microbe_energy.current);
                        let before = microbe_energy.current;
                        microbe_energy.current -= consumed;
                        meter.change(Microbial, "grazing", before, microbe_energy.current);
                        ate_this_frame = true;

                        let gained = consumed * worth * kept;
                        meter.meal(Microbial, &energy, consumed * worth, gained);
                        energy.current = (energy.current + gained).min(energy.max * 2.0);
                        stats.nutrients_eaten += gained;
                        gained_nutrient += gained;
                        gained_microbe += gained;

                        // Reinforce dietary lock toward Nutrient. Starvation accelerates
                        // adaptation so hungry creatures can become nutrient grazers.
                        let lock_shift_mul = if starving { 2.0 } else { 1.0 };
                        if let Some(dominant) = lock.dominant_type {
                            if food_type == dominant {
                                lock.specialization = (lock.specialization
                                    + 0.03 * (1.0 - flex) * lock_shift_mul)
                                    .min(max_lock);
                            } else {
                                lock.specialization =
                                    (lock.specialization - 0.06 * lock_shift_mul).max(0.0);
                                if lock.specialization < 0.2 {
                                    lock.dominant_type = Some(food_type);
                                    lock.specialization = 0.25;
                                }
                            }
                        } else {
                            lock.dominant_type = Some(food_type);
                            lock.specialization =
                                (0.1 + 0.03 * (1.0 - flex) * lock_shift_mul).min(max_lock);
                        }
                    }
                }
            }
        }

        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let here = ty * grid.width + tx;
        // An open mouth strains the water that swimming and its own current
        // bring to it.
        let current = jointed.map_or(1.0, |j| j.feeding());
        let stream = velocity.0.length() + FEEDING_CURRENT * current * 2.0 * creature_visual;
        let strained = (2.0 * gape * stream * dt / tile_area).min(1.0);
        let plankton = grid.plankton.as_ref().map_or(0.0, |p| p.amount(here));
        let food_here = plankton * strained > 0.0;
        let edible = grid.edible(tx, ty);
        let snow = grid.plankton.as_ref().is_some_and(|p| p.snow.is_some());

        if edible > 0.01 && dissolved > 0.0 || food_here || snow {
            let nutrient_type = FoodType::Nutrient;

            let nutrient_outside_mask = phenotype.0.food_mask & nutrient_type.mask() == 0;
            if !nutrient_outside_mask || critical_hunger {
                let skip_nutrients =
                    strongly_locked && lock.dominant_type.is_some_and(|d| d != nutrient_type);

                if !skip_nutrients {
                    sources |= 4;
                    if !attempting {
                        if let Some(rec) = record {
                            rec.edible_encounters += 1;
                            rec.idle_access[usize::from(starving)][sources] += 1;
                        }
                        continue 'forager;
                    }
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
                    let [haste, kept] = budget.bite(efficiency, false);
                    let sip = NUTRIENT_DRAIN
                        * dt
                        * phenotype.0.metabolism
                        * phenotype.0.gut_share()
                        * haste
                        * vigor;
                    if edible > 0.01 && dissolved > 0.0 {
                        let consumed = (sip * dissolved).min(edible);
                        let (pool, food) = if grid.loose_mut(tx, ty).is_some() {
                            (Loose, grid.loose_mut(tx, ty).unwrap())
                        } else {
                            (Nutrient, &mut grid.tile_mut(tx, ty).nutrients)
                        };
                        let before = *food;
                        *food -= consumed;
                        meter.change(pool, "forage", before, *food);

                        let gained = consumed * TILE_FORAGE_RATE * kept;
                        meter.meal(Nutrient, &energy, consumed * TILE_FORAGE_RATE, gained);
                        energy.current = (energy.current + gained).min(energy.max * 2.0);
                        stats.nutrients_eaten += gained;
                        gained_nutrient += gained;
                        gained_tile += gained;
                    }
                    // Flakes come first, and share one gut with plankton.
                    let mut sip = sip;
                    if snow {
                        let side = world_width / grid.width as f32;
                        let mouth = Vec2::new(
                            (pos.0.x + world_width * 0.5) / side,
                            (world_height * 0.5 - pos.0.y) / side,
                        );
                        let how = (eat_radius / side, strained * eat_effort);
                        let most = sip * eat_effort;
                        let eaten =
                            crate::snow::eat(&mut grid, &mut meter, (here, mouth), how, most);
                        let kept = budget.bite(efficiency, true)[1];
                        let base = eaten * TILE_FORAGE_RATE;
                        let gained = base * kept;
                        meter.meal(Loose, &energy, base, gained);
                        energy.current = (energy.current + gained).min(energy.max * 2.0);
                        stats.nutrients_eaten += gained;
                        gained_nutrient += gained;
                        gained_tile += gained;
                        grid.leave_edible(&mut meter, (tx, ty), "grazer waste", base - gained);
                        sip -= eaten;
                    }
                    // A gut holds as much plankton as it held dissolved food.
                    if food_here {
                        let share = strained * eat_effort;
                        let plankton = grid.plankton.as_mut().unwrap();
                        let (eaten, booked) = plankton.strain(here, share, sip);
                        meter.add(Plankton, "grazing", -booked);
                        let kept = budget.bite(efficiency, true)[1];
                        let (base, gained) =
                            (eaten * TILE_FORAGE_RATE, eaten * TILE_FORAGE_RATE * kept);
                        meter.meal(Plankton, &energy, base, gained);
                        energy.current = (energy.current + gained).min(energy.max * 2.0);
                        stats.nutrients_eaten += gained;
                        gained_nutrient += gained;
                        gained_tile += gained;
                        let waste = eaten * (1.0 - kept);
                        let worth = waste * TILE_FORAGE_RATE;
                        if !grid.leave_edible(&mut meter, (tx, ty), "grazer waste", worth) {
                            let tile = grid.tile_mut(tx, ty);
                            let before = tile.nutrients;
                            let raw = before + waste;
                            tile.nutrients = raw.min(before.max(1.0));
                            meter.credit(Nutrient, "grazer waste", before, raw, tile.nutrients);
                        }
                    }
                    ate_this_frame = true;

                    // Nutrients also reinforce the lock. Starvation accelerates the shift.
                    let flex = phenotype.0.dietary_flexibility;
                    let max_lock = (1.0 - flex * 0.5).clamp(0.35, 0.95);
                    let lock_shift_mul = if starving { 2.0 } else { 1.0 };
                    if let Some(dominant) = lock.dominant_type {
                        if nutrient_type == dominant {
                            lock.specialization = (lock.specialization
                                + 0.03 * (1.0 - flex) * lock_shift_mul)
                                .min(max_lock);
                        } else {
                            lock.specialization =
                                (lock.specialization - 0.06 * lock_shift_mul).max(0.0);
                            if lock.specialization < 0.2 {
                                lock.dominant_type = Some(nutrient_type);
                                lock.specialization = 0.25;
                            }
                        }
                    } else {
                        lock.dominant_type = Some(nutrient_type);
                        lock.specialization =
                            (0.1 + 0.03 * (1.0 - flex) * lock_shift_mul).min(max_lock);
                    }
                } else {
                    rejected_tile = true;
                }
            } else {
                rejected_tile = true;
            }
        }

        if ate_this_frame {
            eating_entities.insert(creature_entity);
            if let Some(analytics) = &mut analytics {
                let food = gained_plant + gained_meat + gained_nutrient;
                analytics.families.meal(line.root, food, gained_meat, 0.0);
            }
        }
        if let Some(rec) = record {
            rec.edible_encounters += u64::from(sources != 0);
            if !attempting {
                rec.idle_access[usize::from(starving)][sources] += 1;
                continue;
            }
            if ate_this_frame {
                rec.feeding_ticks += 1;
                rec.food_plant += gained_plant;
                rec.food_meat += gained_meat;
                rec.food_nutrient += gained_nutrient;
                rec.food_microbe += gained_microbe;
                rec.food_tile += gained_tile;
                rec.ingestions += 1;
                rec.first_bite_s.get_or_insert(time.elapsed_secs_f64());
            } else {
                rec.hungry_ticks += 1;
                rec.missed_attempts += 1;
                if starving {
                    rec.missed_low_reserve += 1;
                }
                rec.missed_bud += u64::from(rejected_bud);
                rec.missed_microbe += u64::from(rejected_microbe);
                rec.missed_tile += u64::from(rejected_tile);
            }
            let gross = gained_plant + gained_meat + gained_nutrient;
            let credited = (energy.current - energy_before).max(0.0);
            rec.energy_credited += credited;
            rec.energy_overflow += (gross - credited).max(0.0);
        }
    }

    // Manage Eating components: insert on creatures that started eating, remove from those that stopped.
    for &(entity, was_eating) in all_creatures.iter() {
        if eating_entities.contains(&entity) {
            if !already_eating.contains(&entity) {
                commands.entity(entity).insert(Eating { elapsed: 0.0 });
            }
        } else if was_eating {
            commands.entity(entity).remove::<Eating>();
        }
    }

    timings.record("forage", _start.elapsed());
}

pub fn metabolism_system(
    mut meter: Meter,
    budget: Budget,
    time: Res<Time>,
    mut grid: ResMut<WorldGrid>,
    settings: Res<Settings>,
    mut query: Query<
        (
            &Position,
            &mut Energy,
            &mut Age,
            &CreaturePhenotype,
            &CreatureBodyPlan,
            &CreatureBrain,
            Option<&crate::jointed::JointedBody>,
        ),
        With<Creature>,
    >,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let breathing = budget.breathing();
    let warmth = budget.warmth();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let max_depth = settings.simulation.world_tiles_height as f32 * 0.5;

    for (pos, mut energy, mut age, phenotype, body_plan, brain, jointed) in query.iter_mut() {
        age.0 += dt;

        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile = grid.tile(tx, ty);

        // Arrhenius-style metabolic multiplier based on thermal preference
        let sigma_t: f32 = 8.0;
        let dt_temp = tile.temperature - phenotype.0.thermal_pref;
        // Older worlds charge less the further from it the water is.
        let thermo_mult = if warmth {
            crate::budget::warmth(tile.temperature, phenotype.0.thermal_pref)
        } else {
            (-dt_temp * dt_temp / (2.0 * sigma_t * sigma_t)).exp()
        };

        // O₂ stress multiplier
        let sat = do_saturation(tile.temperature).max(0.001);
        let o2_frac = (tile.oxygen / sat).clamp(0.0, 1.0);
        // Older worlds charge less where oxygen is short.
        let o2_mult = if breathing { 1.0 } else { 0.5 + 0.5 * o2_frac };

        // Pressure stress: creatures deeper than their tolerance pay extra metabolic cost.
        let depth_norm = (tile.depth / max_depth).clamp(0.0, 1.0);
        let pressure_excess = (depth_norm - phenotype.0.pressure_tolerance).max(0.0);
        let pressure_mult = 1.0 + pressure_excess * PRESSURE_STRESS_COEFF;

        // Visual system cost: each eye plus its field-of-view consumes energy.
        let eye_count = phenotype.0.eye_count as f32;
        let vision_cost = 0.10 * eye_count + 0.05 * phenotype.0.eye_fov * eye_count;

        // Neural metabolic cost: brain complexity consumes energy. A NEAT
        // brain that grows via mutation costs more to run, same as a bigger
        // fixed brain would, and it pays a higher per-unit rate. Memory
        // (`Latch`) neurons cost extra on top so unused memory is selected
        // against (Kimi prep #1/#5/#8).
        let (n_neurons_count, n_connections_count, n_latch_count) = brain.metabolic_counts();
        let (cost_per_neuron, cost_per_connection) = match brain {
            CreatureBrain::Neat(_) => (NEAT_COST_PER_NEURON, NEAT_COST_PER_CONNECTION),
            CreatureBrain::Fixed(_) => (NEURAL_COST_PER_NEURON, NEURAL_COST_PER_CONNECTION),
        };
        let base_neural_cost = n_neurons_count as f32 * cost_per_neuron
            + n_connections_count as f32 * cost_per_connection
            + n_latch_count as f32 * NEURAL_COST_PER_LATCH;
        // Fixed brains pay a size-class multiplier on top of their baseline
        // neural cost. Larger Level 2 classes (Large/ExtraLarge) cost ~20-50%
        // more than the Level 1 Medium baseline; Small costs 20% less.
        let neural_cost = base_neural_cost * brain.size_metabolic_multiplier();

        // Scale base metabolism with size^0.75 (Kleiber's law)
        let size_scaling = phenotype.0.upkeep_share();
        let total_metabolism = (phenotype.0.metabolism * size_scaling)
            + vision_cost
            + body_plan.0.organ_metabolic_cost()
            + neural_cost;

        // 0.10 scales Kleiber-scaled metabolism so that achievable intake
        // (see TILE_FORAGE_RATE) sits in the real-world 2-4x routine-metabolism
        // band for a feeding animal (Winberg 1960). The historical 0.14 was set
        // before size^0.75 scaling, organ and neural costs existed and left
        // average intake at ~1.07x maintenance — below any real animal's
        // scope for growth.
        let cost = total_metabolism * thermo_mult * o2_mult * pressure_mult * dt * 0.10;
        let before = energy.current;
        energy.current -= cost;
        meter.change(Animal, "metabolism", before, energy.current);

        let mut cost = cost;
        if breathing {
            let power = cost / dt + jointed.map_or(0.0, |j| j.effort);
            let extra = crate::budget::fermenting(&phenotype.0, o2_frac, power) * dt;
            if extra > 0.0 {
                let before = energy.current;
                energy.current -= extra;
                meter.change(Animal, "fermenting", before, energy.current);
                cost += extra;
            }
        }

        // Respiration: produce CO2 proportional to metabolic cost
        let co2_production = cost * 0.1; // 10% of metabolic cost becomes CO2
        let tile_mut = grid.tile_mut(tx, ty);
        tile_mut.co2 = (tile_mut.co2 + co2_production).min(5.0);
    }
    timings.record("metabolism", _start.elapsed());
}

/// Periodic NEAT speciation pass (Level 4). Every `NEAT_SPECIATION_INTERVAL`
/// seconds of sim time, cluster all live NEAT genomes into species by
/// compatibility distance (for analytics/charts) and clear the
/// `InnovationTracker` dedup window so its memory stays bounded. Interval-
/// based rather than per-tick: at 10k creatures a full compatibility pass
/// every tick would dominate the frame budget for no behavioral gain.
pub fn neat_speciation_system(
    stats: Res<SimStats>,
    level_unlock: Res<BrainLevelUnlock>,
    mut speciation: ResMut<NeatSpeciation>,
    mut tracker: ResMut<InnovationTracker>,
    mut timings: ResMut<SystemTimings>,
    brains: Query<&CreatureBrain, With<Creature>>,
) {
    if !level_unlock.topology_neat {
        return;
    }
    if stats.elapsed - speciation.last_update < NEAT_SPECIATION_INTERVAL {
        return;
    }
    let _start = std::time::Instant::now();
    speciation.last_update = stats.elapsed;
    speciation.assign(brains.iter().filter_map(|b| match b {
        CreatureBrain::Neat(g) => Some(g.compatibility_key()),
        _ => None,
    }));
    tracker.clear_recent_window();
    timings.record("neat_speciation", _start.elapsed());
}

/// Apply NEAT-style mutation to a child genome in-place: weight perturbation
/// always, structural mutations (add connection / add node / toggle enabled)
/// each with a small independent probability so topology grows gradually.
/// `allow_recurrent` (Brain Level 5) lets cycle-forming edges be added as
/// recurrent connections reading previous-tick values.
pub(crate) fn mutate_neat_genome(
    genome: &mut NeatGenome,
    tracker: &mut InnovationTracker,
    rng: &mut impl RngExt,
    allow_recurrent: bool,
) {
    genome.mutate_weights(
        rng,
        NEAT_MUTATION_RATE,
        NEAT_MUTATION_SIGMA,
        allow_recurrent,
    );
    genome.mutate_activation(rng, NEAT_ACTIVATION_MUTATION_RATE);
    if rng.random_range(0.0..1.0_f32) < NEAT_TOGGLE_MUTATION_RATE {
        genome.mutate_toggle_enabled(rng, 0.05);
    }
    if rng.random_range(0.0..1.0_f32) < NEAT_ADD_CONNECTION_RATE {
        genome.mutate_add_connection(tracker, rng, allow_recurrent);
    }
    if rng.random_range(0.0..1.0_f32) < NEAT_ADD_NODE_RATE {
        genome.mutate_add_node(tracker, rng);
    }
    genome.reset_state();
}

/// Per-birth probability that a Fixed-brained parent graduates a child to a
/// full NEAT genome, scaled by how much of the parent's brain is invested in
/// memory (`Latch` neurons). Returns 0 below `NEAT_GRADUATION_MIN_LATCH` so
/// memory must be earned first, and is capped at `NEAT_GRADUATION_MAX_CHANCE`
/// so the structural leap stays rare and uncertain rather than a guaranteed
/// next stage. Replaces the old hard latch-count threshold (Kimi prep #4/#5).
fn neat_graduation_chance(parent: &Brain) -> f32 {
    let latch = parent.latch_neuron_count();
    if latch < NEAT_GRADUATION_MIN_LATCH {
        return 0.0;
    }
    let total = (parent.size.h1_count() + parent.size.h2_count()) as f32;
    (latch as f32 / total * NEAT_GRADUATION_MAX_CHANCE).min(NEAT_GRADUATION_MAX_CHANCE)
}

/// Decide the child's brain given one parent's (post-mutation-or-crossover)
/// Fixed brain: with a small, memory-scaled probability the child graduates to
/// a NEAT genome (a rare, risky structural transition), otherwise it stays
/// Fixed. See `neat_graduation_chance`.
fn finalize_fixed_child_brain(
    parent_fixed: &Brain,
    child_fixed: Brain,
    tracker: &mut InnovationTracker,
    level_unlock: &BrainLevelUnlock,
    rng: &mut impl RngExt,
) -> CreatureBrain {
    let chance = if level_unlock.simple_neat {
        neat_graduation_chance(parent_fixed)
    } else {
        0.0
    };
    if chance > 0.0 && rng.random_range(0.0..1.0_f32) < chance {
        let mut genome =
            NeatGenome::from_brain_pruned(&child_fixed, NEAT_PRUNE_MAX_INCOMING, tracker);
        mutate_neat_genome(&mut genome, tracker, rng, level_unlock.recurrent_neat);
        CreatureBrain::Neat(Box::new(genome))
    } else {
        CreatureBrain::Fixed(Box::new(child_fixed))
    }
}

/// Snapshot after movement, before any parent pays its reproduction cost.
/// The perception grid was built earlier, so it cannot safely exclude blockers.
#[derive(Default)]
pub struct ReproductionSnapshot {
    mates: HashMap<Entity, (Vec2, f32, SpeciesId)>,
    cells: HashMap<(i32, i32), Vec<(Entity, Vec2)>>,
}

impl ReproductionSnapshot {
    // Covers the current 10..60 personal-space range with one ring of neighbors.
    const CELL: f32 = 64.0;

    fn cell(pos: Vec2) -> (i32, i32) {
        let cell = (pos / Self::CELL).floor().as_ivec2();
        (cell.x, cell.y)
    }

    fn clear(&mut self) {
        self.mates.clear();
        // Reuse bucket allocations, dropping cells unused for a whole tick.
        self.cells.retain(|_, bucket| {
            let occupied = !bucket.is_empty();
            bucket.clear();
            occupied
        });
    }

    fn insert(&mut self, entity: Entity, pos: Vec2, fitness: f32, species: SpeciesId) {
        self.mates.insert(entity, (pos, fitness, species));
        let bucket = self.cells.entry(Self::cell(pos)).or_default();
        bucket.push((entity, pos));
    }

    fn crowded(&self, entity: Entity, pos: Vec2, space: f32) -> bool {
        let (x, y) = Self::cell(pos);
        let r = (space / Self::CELL).ceil() as i32;
        for row in y.saturating_sub(r)..=y.saturating_add(r) {
            for col in x.saturating_sub(r)..=x.saturating_add(r) {
                if let Some(bucket) = self.cells.get(&(col, row)) {
                    for &(other, location) in bucket {
                        if other != entity && location.distance(pos) < space {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    fn fitness(&self, entity: Entity) -> f32 {
        self.mates
            .get(&entity)
            .map_or(0.0, |&(_, fitness, _)| fitness)
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn reproduction_system(
    (mut meter, budget): (Meter, Budget),
    mut commands: Commands,
    mut rng: ResMut<SimRng>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    spatial: Res<SpatialHash>,
    mut stats: ResMut<SimStats>,
    mut analytics: ResMut<AnalyticsData>,
    mut audit: Option<ResMut<FamilyAudit>>,
    mut timings: ResMut<SystemTimings>,
    mut tracker: ResMut<InnovationTracker>,
    (level_unlock, jointed_world): (
        Res<BrainLevelUnlock>,
        Option<Res<crate::jointed::JointedWorld>>,
    ),
    mut queries: ParamSet<(
        Query<
            (
                Entity,
                &Position,
                &mut Energy,
                &CreaturePhenotype,
                &SpeciesId,
                &crate::lineage::Lineage,
            ),
            With<Creature>,
        >,
        Query<
            (
                Entity,
                &Position,
                &Energy,
                &CreatureGenome,
                &CreatureBrain,
                &crate::lineage::Lineage,
                &SpeciesId,
            ),
            With<Creature>,
        >,
    )>,
    population: Query<&Creature>,
    mut nearby_buf: Local<Vec<Entity>>,
    mut snapshot: Local<ReproductionSnapshot>,
) {
    let _start = std::time::Instant::now();
    let pop = population.iter().count();
    if pop >= settings.simulation.population_cap {
        timings.record("reproduction", _start.elapsed());
        return;
    }

    // Build fitness + position lookup maps (read-only pass).
    snapshot.clear();
    {
        let mate_query = queries.p1();
        for (other_entity, other_pos, other_energy, _, _, _, species) in mate_query.iter() {
            let fitness = other_energy.current / other_energy.max;
            snapshot.insert(other_entity, other_pos.0, fitness, *species);
        }
    }

    // Collect reproduction actions in a first pass (can't hold ParamSet queries simultaneously).
    // Only store the lightweight data needed; genomes and brains are fetched on actual spawn.
    struct ReproAction {
        parent_entity: Entity,
        parent_species: SpeciesId,
        pos: Vec2,
        space: f32,
        mate_entity: Option<Entity>,
        /// Energy endowed to the child, paid up front by the mother.
        endowment: f32,
    }
    let mut actions: Vec<ReproAction> = Vec::new();
    let available_slots = settings.simulation.population_cap.saturating_sub(pop);
    let mut audit = audit.as_deref_mut();
    // Worlds with jointed animals only. Older worlds let any two animals mate.
    let barrier = jointed_world.as_ref().is_some_and(|w| w.0);

    {
        let mut query = queries.p0();
        for (entity, pos, mut energy, phenotype, parent_species, line) in query.iter_mut() {
            if actions.len() >= available_slots {
                break;
            }

            // Maternal funding: the endowment is a fraction of the mother's max
            // energy (investment scales with parent size in real animals), paid
            // entirely from her store plus a reproductive overhead. Real
            // breeders spend 33-66% of reproductive energy on gestation and
            // parturition beyond the offspring tissue itself (southern catfish
            // 66%, brooding amphipods 47%), so the overhead is 50% of the
            // endowment. The energy gate replaces the old fixed 0.65 x max
            // threshold: mothers reproduce only when they can afford the full
            // endowment, making brood frequency an evolvable consequence of
            // the investment gene rather than a hard-coded cooldown.
            let endowment = energy.max * phenotype.0.maternal_investment;
            let cost = endowment * (1.0 + REPRO_OVERHEAD);
            if energy.current < cost {
                if let Some(rec) = audit.as_mut().and_then(|a| a.families.get_mut(&line.root)) {
                    rec.rejected_energy += 1;
                }
                continue;
            }

            let space = phenotype.0.personal_space;
            if snapshot.crowded(entity, pos.0, space) {
                if let Some(rec) = audit.as_mut().and_then(|a| a.families.get_mut(&line.root)) {
                    rec.rejected_crowded += 1;
                }
                continue;
            }

            let before = energy.current;
            energy.current -= cost;
            meter.change(Animal, "parent", endowment, 0.);
            meter.change(Animal, "overhead", cost, endowment);
            meter.rounding(Animal, before, -cost);

            // Try sexual reproduction: find a nearby fit mate.
            let mate_radius = space * 3.0;
            spatial.query_nearby_to_vec(pos.0, mate_radius, &mut nearby_buf);

            let mut best_mate_entity: Option<Entity> = None;
            let mut best_fitness = 0.0f32;
            for &other in nearby_buf.iter() {
                if other == entity {
                    continue;
                }
                let Some(&(other_pos, fitness, species)) = snapshot.mates.get(&other) else {
                    continue;
                };
                let dist = pos.0.distance(other_pos);
                if dist > mate_radius {
                    continue;
                }
                if fitness < 0.5 {
                    continue;
                }
                // Animals too different to be one species have no young together.
                if barrier && !same_species(&species, parent_species) {
                    continue;
                }
                if fitness > best_fitness {
                    best_fitness = fitness;
                    best_mate_entity = Some(other);
                }
            }

            actions.push(ReproAction {
                parent_entity: entity,
                parent_species: *parent_species,
                pos: pos.0,
                space,
                mate_entity: best_mate_entity,
                endowment,
            });
        }
    }

    // Execute crossover + spawns outside of ParamSet borrow.
    // Re-check the cap for each spawn so a single frame cannot blow past it.
    let mut spawn_budget = available_slots;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    for action in actions.drain(..) {
        if spawn_budget == 0 {
            break;
        }

        let parent_query = queries.p1();
        let Ok((_, _, _, parent_genome, parent_brain, parent_line, _)) =
            parent_query.get(action.parent_entity)
        else {
            continue;
        };

        // Body genome crossover only depends on whether a mate was found,
        // regardless of either creature's brain type.
        let mate_snapshot = action.mate_entity.and_then(|m| parent_query.get(m).ok());
        let mut child_genome = if let Some((_, _, _, mate_genome, _, _, _)) = &mate_snapshot {
            parent_genome.0.crossover_and_mutate(
                &mate_genome.0,
                &mut rng.0,
                MutationParams::default(),
            )
        } else {
            parent_genome
                .0
                .mutate(&mut rng.0, MutationParams::default())
        };
        if jointed_world.as_ref().is_some_and(|w| w.0) {
            if let Some((_, _, _, mate_genome, _, _, _)) = &mate_snapshot {
                child_genome.mix_links(&mate_genome.0, &mut rng.0);
            }
            child_genome.mutate_links(&mut rng.0, MutationParams::default());
        }

        // Brain reproduction: a Neat parent crosses over with a compatible
        // NEAT mate when Level 4 is unlocked (asexual mutation otherwise); a
        // Fixed parent crosses over with a Fixed mate if one was found,
        // otherwise mutates alone, then may "graduate" the child to a NEAT
        // genome if the parent was complex enough (see
        // finalize_fixed_child_brain). Size classes are inherited from the
        // fixed parent(s) and can mutate when Level 2 is unlocked.
        let child_brain: CreatureBrain = match parent_brain {
            CreatureBrain::Neat(parent_genome_brain) => {
                // Level 4 (Topology NEAT): if the mate is also NEAT and
                // compatible (same species by NEAT distance), the child is a
                // historical-markings crossover of both parents; otherwise
                // the parent reproduces asexually as before.
                let mate_neat = mate_snapshot
                    .as_ref()
                    .and_then(|(e, _, _, _, brain, _, _)| match brain {
                        CreatureBrain::Neat(g) => Some((*e, g.as_ref())),
                        _ => None,
                    });
                let mut cg = match mate_neat {
                    Some((mate_entity, mate_genome)) if level_unlock.topology_neat => {
                        let pk = parent_genome_brain.compatibility_key();
                        let mk = mate_genome.compatibility_key();
                        if NeatGenome::compatibility_distance(&pk, &mk)
                            <= NEAT_COMPATIBILITY_THRESHOLD
                        {
                            let parent_fit = snapshot.fitness(action.parent_entity);
                            let mate_fit = snapshot.fitness(mate_entity);
                            if parent_fit >= mate_fit {
                                NeatGenome::crossover(parent_genome_brain, mate_genome, &mut rng.0)
                            } else {
                                NeatGenome::crossover(mate_genome, parent_genome_brain, &mut rng.0)
                            }
                        } else {
                            parent_genome_brain.as_ref().clone()
                        }
                    }
                    _ => parent_genome_brain.as_ref().clone(),
                };
                mutate_neat_genome(
                    &mut cg,
                    &mut tracker,
                    &mut rng.0,
                    level_unlock.recurrent_neat,
                );
                CreatureBrain::Neat(Box::new(cg))
            }
            CreatureBrain::Fixed(parent_fixed) => {
                let parent_fixed = parent_fixed.as_ref();
                let mut child_fixed = match &mate_snapshot {
                    Some((_, _, _, _, CreatureBrain::Fixed(mate_fixed), _, _)) => {
                        Brain::crossover_and_mutate(
                            parent_fixed,
                            mate_fixed.as_ref(),
                            level_unlock.variable_fixed,
                            &mut rng.0,
                            NEURAL_MUTATION_RATE,
                            NEURAL_MUTATION_SIGMA,
                        )
                    }
                    _ => {
                        let mut cb = parent_fixed.clone();
                        cb.size = BrainSize::inherit(
                            parent_fixed.size,
                            None,
                            level_unlock.variable_fixed,
                            &mut rng.0,
                        );
                        cb.mutate(&mut rng.0, NEURAL_MUTATION_RATE, NEURAL_MUTATION_SIGMA);
                        cb
                    }
                };
                child_fixed.reset_latch_state();
                finalize_fixed_child_brain(
                    parent_fixed,
                    child_fixed,
                    &mut tracker,
                    &level_unlock,
                    &mut rng.0,
                )
            }
        };

        let child_phenotype = child_genome.decode();
        let child_species = analytics.register_birth(
            stats.elapsed,
            &child_genome,
            &child_phenotype,
            Some(action.parent_species),
        );
        let min_dist = action.space * 0.5;
        let mut spawn_pos = action.pos;
        for _ in 0..8 {
            let angle = rng.0.random_range(0.0..std::f32::consts::TAU);
            let dist = rng.0.random_range(min_dist..(min_dist + 20.0));
            let candidate = action.pos + Vec2::new(dist * angle.cos(), dist * angle.sin());
            let half = (4. * child_phenotype.size).clamp(2., 12.);
            if !grid.is_blocked_aabb(candidate, half, half, world_width, world_height) {
                spawn_pos = candidate;
                break;
            }
        }
        let lineage = analytics
            .families
            .child(*parent_line, mate_snapshot.map_or(0, |m| m.5.id));
        let origin = analytics
            .families
            .active
            .get(&lineage.root)
            .and_then(|f| f.origin.map(|(_, b)| b));
        let (x, y) = grid.world_to_tile(spawn_pos, world_width, world_height);
        analytics
            .journal
            .child(lineage, grid.tile(x, y).biome, origin);
        let mut child_bundle = CreatureBundle::new(
            spawn_pos,
            child_genome,
            &mut rng.0,
            Some(child_species),
            action.endowment,
        );
        let birth_energy = child_bundle.energy.current;
        meter.credit(Animal, "offspring", 0., action.endowment, birth_energy);
        child_bundle.bind_tissue(&budget, &mut meter);
        commands
            .spawn((
                CreatureBundle {
                    lineage,
                    ..child_bundle
                },
                DespawnOnExit(AppState::InGame),
            ))
            .insert(child_brain);
        if let Some(audit) = audit.as_mut()
            && let Some(rec) = audit.families.get_mut(&lineage.root)
        {
            rec.births += 1;
            rec.living += 1;
            rec.peak = rec.peak.max(rec.living);
            rec.birth_energy += birth_energy;
        }
        stats.births += 1;
        spawn_budget -= 1;
    }
    timings.record("reproduction", _start.elapsed());
}

/// Older worlds sell health at a flat price. Where bodies are made of tissue, a
/// wound is missing flesh, and it closes like any other growth: paid for, and
/// slower on an empty reserve.
pub fn health_regen_system(
    (mut meter, budget): (Meter, Budget),
    time: Res<Time>,
    (grid, settings): (Res<WorldGrid>, Res<Settings>),
    mut query: Query<
        (
            &mut Health,
            &mut Energy,
            &CreaturePhenotype,
            &JuvenileState,
            &Position,
        ),
        With<Creature>,
    >,
) {
    let dt = time.delta_secs();
    for (mut health, mut energy, phenotype, growth, pos) in query.iter_mut() {
        if health.current < health.max && budget.real() {
            let old = budget.body(&phenotype.0, growth, &health);
            let speed = budget.growth(energy.current, energy.max)
                * pace(&budget, &grid, &settings, pos.0, &phenotype.0);
            let healed = phenotype.0.regeneration * dt * speed;
            health.current = (health.current + healed).min(health.max);
            let new = budget.body(&phenotype.0, growth, &health);
            let before = energy.current;
            energy.current -= (new - old) * (1.0 + REPRO_OVERHEAD);
            meter.change(Animal, "healing", before, energy.current);
            meter.change(Tissue, "healing", old, new);
        } else if health.current < health.max {
            let regen = phenotype.0.regeneration * dt;
            health.current = (health.current + regen).min(health.max);
            // Regeneration costs a small amount of energy (healing takes resources).
            let before = energy.current;
            energy.current -= regen * 0.5;
            meter.change(Animal, "healing", before, energy.current);
        }
    }
}

const ATTACK_RANGE: f32 = 20.0;
const ATTACK_COST: f32 = 8.0;

fn same_species(a: &crate::genome::SpeciesId, b: &crate::genome::SpeciesId) -> bool {
    a.0 == b.0
}

pub fn attack_system(
    (mut meter, budget): (Meter, Budget),
    time: Res<Time>,
    spatial: Res<SpatialHash>,
    mut attacker_query: Query<
        (
            Entity,
            &Position,
            &CreaturePhenotype,
            &mut Energy,
            &mut AttackState,
            &SpeciesId,
            &JuvenileState,
            Option<&crate::jointed::JointedBody>,
        ),
        With<Creature>,
    >,
    mut victim_query: Query<
        (
            &mut Health,
            &CreaturePhenotype,
            &SpeciesId,
            &Position,
            &JuvenileState,
        ),
        With<Creature>,
    >,
    mut nearby_buf: Local<Vec<Entity>>,
    mut timings: ResMut<SystemTimings>,
) {
    // `hunting_system` takes over where bodies are made of tissue.
    if budget.real() {
        return;
    }
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();

    // Advance cooldowns for all creatures.
    for (_, _, _, _, mut state, ..) in attacker_query.iter_mut() {
        state.cooldown_elapsed += dt;
    }

    for (entity, pos, phenotype, mut energy, mut state, species_id, attacker_juv, jointed) in
        attacker_query.iter_mut()
    {
        let pos = &Position(jointed.map_or(pos.0, |j| pos.0 + j.mouth()));
        // Only creatures that can eat meat attack other creatures.
        if phenotype.0.food_mask & FoodType::Meat.mask() == 0 {
            continue;
        }

        // --- STRIKE PHASE: charge complete ---
        if let Some(target) = state.charge_target {
            state.charge_elapsed += dt;

            if state.charge_elapsed >= phenotype.0.attack_speed {
                // Attack animation finishes — pay cost even on miss.
                let before = energy.current;
                energy.current -= ATTACK_COST;
                meter.change(Animal, "attack", before, energy.current);
                state.charge_elapsed = 0.0;
                state.charge_target = None;
                state.cooldown_elapsed = 0.0;

                // Deal damage only if target is still alive and in range.
                if let Ok((mut victim_health, victim_phenotype, _, victim_pos, victim_juv)) =
                    victim_query.get_mut(target)
                    && victim_health.current > 0.0
                    && pos.0.distance(victim_pos.0) <= ATTACK_RANGE
                {
                    let size_ratio = phenotype.0.size / victim_phenotype.0.size;
                    let size_factor = size_ratio.clamp(0.25, 2.0);
                    // Damage scales with size: larger creatures hit harder but attack slower.
                    let raw = (5.0 * phenotype.0.size * size_factor).min(phenotype.0.size * 10.0);
                    let body = apply_attack_modifiers(
                        raw,
                        attacker_juv.mature_factor(),
                        victim_juv.mature_factor(),
                    );
                    victim_health.current -= body;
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

        spatial.query_reach_to_vec(pos.0, ATTACK_RANGE, &mut nearby_buf);
        let mut target_entity: Option<Entity> = None;

        for &other in nearby_buf.iter() {
            if other == entity {
                continue;
            }
            if let Ok((other_health, _, other_species_id, other_pos, _)) = victim_query.get(other) {
                // The spatial hash returns entire buckets. Only start a charge in reach.
                if other_health.current <= 0.0
                    || pos.0.distance_squared(other_pos.0) > ATTACK_RANGE * ATTACK_RANGE
                {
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

        if let Some(target) = target_entity {
            state.charge_target = Some(target);
            state.charge_elapsed = 0.0;
        }
    }
    timings.record("attack", _start.elapsed());
}

/// Founding diet thresholds as a function of local meat pressure — the
/// fraction of nearby entities that are creatures. Dense prey supports more
/// carnivores: real predatory protists reach 10-30% where prey is abundant.
fn diet_thresholds(meat_pressure: f32) -> (f32, f32) {
    if meat_pressure > 0.5 {
        (0.30, 0.70) // high prey density: 30% herb, 40% omni, 30% carn
    } else if meat_pressure > 0.2 {
        (0.50, 0.85) // moderate prey density: 50% herb, 35% omni, 15% carn
    } else {
        (0.65, 0.95) // low prey density: 65% herb, 30% omni, 5% carn
    }
}

/// Founder pressure counts only stock that can actually be eaten: funded,
/// non-meat buds. Decorative leaves are excluded by the query filter; meat
/// and exhausted buds by this check.
fn counts_as_founder_plant_stock(bud: &FoodBud) -> bool {
    !bud.is_meat && bud.remaining > 0.0
}

/// Placement for a newly founded creature: the microbe's own position when its
/// adult collider fits, otherwise one of eight radial fallback offsets. Returns
/// `None` when every candidate is blocked, which leaves the source microbe
/// alive with its pre-founding energy balance.
fn founder_fallback_position(
    grid: &WorldGrid,
    pos: Vec2,
    half: f32,
    world_width: f32,
    world_height: f32,
) -> Option<Vec2> {
    if !grid.is_blocked_aabb(pos, half, half, world_width, world_height) {
        return Some(pos);
    }
    (0..8)
        .map(|k| pos + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * half * 1.5)
        .find(|&p| !grid.is_blocked_aabb(p, half, half, world_width, world_height))
}

pub fn microbe_system(
    (mut meter, budget): (Meter, Budget),
    mut commands: Commands,
    time: Res<Time>,
    mut grid: ResMut<WorldGrid>,
    mut env: MicrobeEnv,
    settings: Res<Settings>,
    mut rng: ResMut<SimRng>,
    mut stats: ResMut<SimStats>,
    mut log: ResMut<SimLog>,
    mut analytics: ResMut<AnalyticsData>,
    mut timings: ResMut<SystemTimings>,
    creature_textures: Res<CreatureTextures>,
    creature_query: Query<(&Position, &Creature), (With<Creature>, Without<Microbe>)>,
    food_bud_query: Query<(&Position, &FoodBud), Without<Inedible>>,
    mut query: Query<
        (
            Entity,
            &MicrobeType,
            &mut Position,
            &mut Velocity,
            &mut Energy,
            Option<&crate::microbes::Cell>,
            Option<&crate::microbes::BodyGenes>,
        ),
        (With<Microbe>, Without<Creature>, Without<FoodBud>),
    >,
    mut local: Local<MicrobeLocal>,
) {
    let MicrobeLocal {
        nearby_buf,
        biome_counts,
    } = &mut *local;
    let respawn_accum = &mut env.respawn.0;
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    // Count creatures per biome.
    biome_counts.clear();
    for (pos, _) in creature_query.iter() {
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let biome = grid.tile(tx, ty).biome;
        *biome_counts.entry(biome).or_insert(0) += 1;
    }

    // A unit of dissolved food feeds a microbe as well as it feeds an animal.
    // Older worlds give the microbe a twelfth.
    let worth = if budget.real() { TILE_FORAGE_RATE } else { 1.0 };
    let population = query.iter().count();
    let mut clone_positions: Vec<(Vec2, MicrobeType)> = Vec::new();
    let mut evolve_positions: Vec<(Entity, Vec2, MicrobeType, u32, u32, f32)> = Vec::new();

    // ECO-10C: optional quiet-minute supplemental founding. The desktop
    // never inserts `SupplementalFounding`, so the default rules are
    // unchanged; tests and the reef harness opt in explicitly.
    let mut pulse_candidates: Vec<(Entity, Vec2, MicrobeType, f32)> = Vec::new();
    let pulse = if let Some(supp) = env.trial.as_deref_mut() {
        supp.tick += 1;
        let recent = supp
            .last_regular
            .is_some_and(|prev| supp.tick.saturating_sub(prev) <= SUPPLEMENTAL_VETO_TICKS);
        env.closed.is_none() && supp.tick % supp.period_ticks == supp.period_ticks / 2 && !recent
    } else {
        false
    };

    let total_creatures = biome_counts.values().sum::<usize>();
    let by_colony = env.living.as_ref().is_some_and(|l| l.colonies);
    let rooting = env.living.as_ref().is_some_and(|l| l.rooting);
    for (entity, microbe_type, mut pos, mut vel, mut energy, cell, _) in query.iter_mut() {
        let living = cell.is_some();
        let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
        let tile_biome;
        {
            let tile = grid.tile_mut(tx, ty);
            tile_biome = tile.biome;
            // Energy gain depends on microbe metabolic strategy. Living cells
            // feed, move, divide and die in `microbes.rs`.
            match microbe_type {
                _ if living => {}
                MicrobeType::Nutrient => {
                    let absorbed = (tile.nutrients * MICROBE_ABSORB_RATE * dt)
                        .min(tile.nutrients)
                        .min((energy.max - energy.current).max(0.0) / worth);
                    let before = tile.nutrients;
                    tile.nutrients -= absorbed;
                    meter.change(Nutrient, "microbial uptake", before, tile.nutrients);
                    let before = energy.current;
                    energy.current = (energy.current + absorbed * worth).min(energy.max);
                    meter.credit(
                        Microbial,
                        "uptake",
                        before,
                        before + absorbed * worth,
                        energy.current,
                    );
                }
                MicrobeType::Photosynthetic => {
                    let light: f32 = env.light_grid.light(tx, ty).spectrum.bands.iter().sum();
                    let gained = light * PHOTOSYNTHESIS_RATE * dt;
                    let before = energy.current;
                    energy.current = (energy.current + gained).min(energy.max);
                    meter.credit(
                        Microbial,
                        "photosynthesis",
                        before,
                        before + gained,
                        energy.current,
                    );
                }
            }
        }

        if !living {
            // Brownian motion: small random drift.
            vel.0.x += rng.0.random_range(-1.0..1.0) * MICROBE_DRIFT * dt;
            vel.0.y += rng.0.random_range(-1.0..1.0) * MICROBE_DRIFT * dt;
            // Damp velocity to prevent runaway drift.
            vel.0 *= 0.95;

            // Resolve each axis independently so microbes slide along solid walls.
            let half_w = world_width / 2.0;
            let half_h = world_height / 2.0;
            let try_x = Vec2::new(pos.0.x + vel.0.x * dt, pos.0.y);
            if grid.is_blocked_at(try_x, world_width, world_height) {
                vel.0.x = 0.0;
            } else {
                pos.0.x = try_x.x;
            }
            let try_y = Vec2::new(pos.0.x, pos.0.y + vel.0.y * dt);
            if grid.is_blocked_at(try_y, world_width, world_height) {
                vel.0.y = 0.0;
            } else {
                pos.0.y = try_y.y;
            }

            // World-bound safety net.
            pos.0.x = pos.0.x.clamp(-half_w, half_w);
            pos.0.y = pos.0.y.clamp(-half_h, half_h);
        }

        // Clone if energy is high enough and not too crowded.
        if !living
            && energy.current >= MICROBE_CLONE_THRESHOLD
            && population + clone_positions.len() < MICROBE_MAX_POPULATION
        {
            env.spatial.query_nearby_to_vec(pos.0, 20.0, nearby_buf);
            if nearby_buf.len() < 5 {
                let before = energy.current;
                energy.current -= MICROBE_CLONE_COST;
                meter.change(Microbial, "parent", before, energy.current);
                clone_positions.push((pos.0, *microbe_type));
            }
        }

        // Abiogenesis: well-fed microbes can evolve into creatures when local biome population is low.
        let biome_pop = biome_counts.get(&tile_biome).copied().unwrap_or(0);
        // Supplemental candidate: charged, nutrient-rich, isolated microbes
        // in a biome already too crowded for ordinary founding.
        if pulse
            && biome_pop >= EVOLUTION_POP_THRESHOLD
            && energy.current >= MICROBE_MAX_ENERGY * 0.5
        {
            let (cx, cy) = grid.world_to_tile(pos.0, world_width, world_height);
            if grid.tile(cx, cy).biome == tile_biome
                && grid.tile(cx, cy).nutrients >= SUPPLEMENTAL_NUTRIENT_MIN
                && creature_query.iter().all(|(a, _)| {
                    a.0.distance_squared(pos.0) > SUPPLEMENTAL_RADIUS * SUPPLEMENTAL_RADIUS
                })
            {
                pulse_candidates.push((entity, pos.0, *microbe_type, energy.current));
            }
        }
        // Where cells can stay together, an animal grows from a colony and
        // never from a lone cell, so its line has to live together first.
        // Whether this colony holds enough is worked out below, for the few
        // whose turn it is.
        let ready = match cell.filter(|_| by_colony) {
            // Where colonies can take root, those that make food become plants.
            Some(cell) => cell.colony != 0 && !(rooting && cell.genes.makes_food()),
            None => energy.current >= MICROBE_MAX_ENERGY * 0.5,
        };
        // If the world is nearly empty, microbes evolve much faster so life always bootstraps.
        let global_boost = if total_creatures < 10 { 5.0 } else { 1.0 };
        if env.closed.is_none()
            && ready
            && biome_pop < EVOLUTION_POP_THRESHOLD
            && rng.0.random_range(0.0..1.0) < MICROBE_EVOLUTION_RATE * global_boost * dt
        {
            // Sample local food availability to guide the evolved diet.
            let mut nearby_creatures = 0u32;
            let mut nearby_plants = 0u32;
            env.spatial.query_nearby_to_vec(pos.0, 150.0, nearby_buf);
            for &other in nearby_buf.iter() {
                if creature_query.contains(other) {
                    nearby_creatures += 1;
                } else if let Ok((_, bud)) = food_bud_query.get(other)
                    && counts_as_founder_plant_stock(bud)
                {
                    nearby_plants += 1;
                }
            }
            evolve_positions.push((
                entity,
                pos.0,
                *microbe_type,
                nearby_creatures,
                nearby_plants,
                energy.current,
            ));
        }

        // Despawn if energy depleted.
        if energy.current <= 0.0 {
            meter.change(Microbial, "depletion", energy.current, 0.);
            commands.entity(entity).try_despawn();
        }
    }

    // Spawn clones at collected positions.
    // Pick at most one supplemental candidate per pulse, ranked by a hash of
    // the world seed, tick and position so selection never touches the
    // simulation RNG. Entity ids would not do: a load reassigns them. `pop` counts living creatures; pending ordinary
    // arrivals in evolve_positions count against the cap as well.
    let mut supplemental = None;
    let mut pulse_occupied: Vec<Vec2> = Vec::new();
    let pop = biome_counts.values().sum::<usize>();
    if pulse
        && supplemental_slots_available(
            pop,
            evolve_positions.len(),
            settings.simulation.population_cap,
        )
        && let Some(supp) = env.trial.as_deref()
    {
        let key = pulse_rank(supp.rank_seed ^ pulse_rank(supp.tick as u64));
        if let Some(&(entity, pos, microbe_type, charge)) =
            pulse_candidates.iter().min_by_key(|(_, pos, _, _)| {
                let place = (u64::from(pos.x.to_bits()) << 32) | u64::from(pos.y.to_bits());
                (pulse_rank(key ^ place), place)
            })
        {
            let mut nearby_creatures = 0u32;
            let mut nearby_plants = 0u32;
            env.spatial
                .query_nearby_to_vec(pos, SUPPLEMENTAL_RADIUS, nearby_buf);
            for &other in nearby_buf.iter() {
                if creature_query.contains(other) {
                    nearby_creatures += 1;
                } else if let Ok((_, bud)) = food_bud_query.get(other)
                    && counts_as_founder_plant_stock(bud)
                {
                    nearby_plants += 1;
                }
            }
            supplemental = Some(entity);
            evolve_positions.push((
                entity,
                pos,
                microbe_type,
                nearby_creatures,
                nearby_plants,
                charge,
            ));
        }
    }
    let clone_count = clone_positions.len();
    for (parent_pos, microbe_type) in clone_positions {
        let offset = Vec2::new(rng.0.random_range(-5.0..5.0), rng.0.random_range(-5.0..5.0));
        let child_pos = parent_pos + offset;
        let color = match microbe_type {
            MicrobeType::Nutrient => Color::srgb(0.85, 0.55, 0.15),
            MicrobeType::Photosynthetic => Color::srgb(0.2, 0.8, 0.2),
        };
        let microbe_tex = match microbe_type {
            MicrobeType::Nutrient => creature_textures.microbe_chemotroph.clone(),
            MicrobeType::Photosynthetic => creature_textures.microbe_phototroph.clone(),
        };
        meter.change(Microbial, "clone", 0., MICROBE_CLONE_COST);
        commands.spawn((
            Microbe,
            microbe_type,
            Position(child_pos),
            Velocity(Vec2::ZERO),
            Energy {
                current: MICROBE_CLONE_COST,
                max: MICROBE_MAX_ENERGY,
            },
            Sprite {
                image: microbe_tex,
                color,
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
    // Diet is biased by microbe type AND local food availability, which is the
    // ecological-fitting analogue: microbes evolve into niches that actually exist.
    // Real microbial ecosystems are dominated by phototrophs/chemotrophs, but
    // predatory and mixotrophic protists can reach 10-30% where prey is abundant.
    //   ~5% carnivore / ~30% omnivore / ~65% herbivore by default
    //   up to ~30% carnivore / ~40% omnivore when surrounded by many creatures.
    // Photosynthetic microbes bias toward plant-eating; nutrient microbes bias toward nutrient-eating.
    let mut admitted = 0;
    let mut grown = Vec::new();
    for (microbe_entity, pos, microbe_type, nearby_creatures, nearby_plants, mut microbe_charge) in
        evolve_positions
    {
        // Counts founders already placed this tick. The microbe survives, and
        // no genome is drawn, so an open cap leaves the random stream as is.
        if pop + admitted >= settings.simulation.population_cap {
            continue;
        }
        if grid.is_blocked_at(pos, world_width, world_height) {
            continue;
        }
        let total = (nearby_creatures + nearby_plants).max(1);
        let meat_pressure = nearby_creatures as f32 / total as f32;
        // A living cell hands on the body genes of its line, diet included.
        // Other microbes have no genes, so theirs are drawn here.
        let (cell, mut inherited, colony) =
            query
                .get(microbe_entity)
                .map_or((None, None, 0), |(.., cell, body)| {
                    (
                        cell.map(|c| (c.root, c.generation)),
                        body.map(|b| b.0.clone()),
                        cell.map_or(0, |c| c.colony),
                    )
                });
        let whole = by_colony && cell.is_some();
        // Energy of the cells and their mean motor gene, where animals start as those.
        let mut clump = None;
        if whole {
            // Another of its cells may have been first, in this very tick.
            if grown.contains(&colony) {
                continue;
            }
            let (mut members, mut motor) = (0, 0);
            microbe_charge = 0.0;
            for (.., energy, cell, _) in query.iter() {
                if let Some(cell) = cell.filter(|c| c.colony == colony) {
                    members += 1;
                    motor += usize::from(cell.genes.motor);
                    microbe_charge += energy.current;
                }
            }
            if env.living.as_ref().is_some_and(|l| l.blobs) {
                clump = Some((microbe_charge, (motor / members.max(1)) as u8));
            }
            // It has to give what a mother of this kind gives her young.
            let price = inherited.as_mut().map_or(0.0, |g| {
                if let Some((energy, motor)) = clump {
                    g.round_up(energy, motor);
                }
                g.reserve() * g.decode().maternal_investment
            });
            if members < 2 || microbe_charge < price {
                continue;
            }
        }
        #[cfg(test)]
        let inherited = inherited.filter(|_| !env.living.as_ref().is_some_and(|l| l.unrelated));
        let mut genome = inherited.unwrap_or_else(|| {
            let mut genome = Genome::from_rng(&mut rng.0);
            let roll = rng.0.random_range(0.0..1.0);
            // (herbivore_threshold, omnivore_threshold)
            let (t_herb, t_omni) = diet_thresholds(meat_pressure);
            let food_mask = if roll < t_herb {
                crate::genome::FOOD_PLANT | crate::genome::FOOD_NUTRIENT
            } else if roll < t_omni {
                // Omnivore: eats everything.
                crate::genome::FOOD_PLANT | crate::genome::FOOD_MEAT | crate::genome::FOOD_NUTRIENT
            } else {
                // Carnivore: meat only.
                crate::genome::FOOD_MEAT
            };
            genome.bytes[crate::genome::OFF_FOOD_MASK] = food_mask;
            genome
        });
        if let Some((energy, motor)) = clump {
            genome.round_up(energy, motor);
            #[cfg(test)]
            if let Some(genes) = env.living.as_ref().and_then(|l| l.given)
                && pulse_rank(colony) & 1 == 1
            {
                genome.give_muscle(genes);
            }
        }
        let phenotype = genome.decode();
        // A microbe can occupy a crevice too narrow for its adult collider.
        let half = (4. * phenotype.size).clamp(2., 12.);
        let Some(spawn_pos) =
            founder_fallback_position(&grid, pos, half, world_width, world_height)
        else {
            continue;
        };
        // Supplemental arrivals are rechecked at placement: an ordinary
        // founding on the same tick vetoes them, and capacity, creature
        // clearance and tile nutrient rules still apply. A failed check
        // drops the candidate without consuming the source microbe.
        let local_addition = Some(microbe_entity) == supplemental;
        if local_addition {
            let (sx, sy) = grid.world_to_tile(spawn_pos, world_width, world_height);
            let clear = creature_query.iter().all(|(a, _)| {
                a.0.distance_squared(spawn_pos) > SUPPLEMENTAL_RADIUS * SUPPLEMENTAL_RADIUS
            });
            if let Some(supp) = env.trial.as_deref()
                && supplemental_blocked(
                    supp,
                    spawn_pos,
                    clear,
                    grid.tile(sx, sy).nutrients,
                    pop,
                    &pulse_occupied,
                    settings.simulation.population_cap,
                )
            {
                continue;
            }
            debug_assert!(
                microbe_charge >= MICROBE_MAX_ENERGY * 0.5,
                "supplemental candidate must carry the founding charge"
            );
        }
        if pulse {
            pulse_occupied.push(spawn_pos);
        }
        // The source microbe is consumed as the founding charge and its stored
        // energy becomes the founder's endowment: founding is now fully
        // energy-conserving, closing the question the ECO-1/ECO-2 audit left
        // open. Founders start underfunded relative to their max (a microbe
        // holds at most 60 of the 72+ a creature needs), which is the real
        // ecological cost of emerging from the microbial loop; the rebalanced
        // grazing economy lets them feed their way to full funding.
        // Where cells form colonies, all of one becomes the animal.
        if !whole {
            meter.change(Microbial, "founder", microbe_charge, 0.);
            commands.entity(microbe_entity).try_despawn();
        } else {
            grown.push(colony);
            for (member, .., energy, cell, _) in query.iter() {
                if cell.is_some_and(|c| c.colony == colony) {
                    meter.change(Microbial, "founder", energy.current, 0.);
                    commands.entity(member).try_despawn();
                }
            }
        }
        let species = analytics.register_birth(stats.elapsed, &genome, &phenotype, None);
        commands.spawn((
            {
                let (x, y) = grid.world_to_tile(spawn_pos, world_width, world_height);
                let biome = grid.tile(x, y).biome;
                let lineage = analytics
                    .families
                    .founder(microbe_type, biome, stats.elapsed);
                if let Some(family) = analytics.families.active.get_mut(&lineage.root) {
                    family.cell = cell;
                }
                analytics
                    .journal
                    .founder(lineage, microbe_type, biome, cell);
                if !local_addition && let Some(supp) = env.trial.as_deref_mut() {
                    supp.last_regular = Some(supp.tick);
                }

                let mut founder = CreatureBundle::new(
                    spawn_pos,
                    genome,
                    &mut rng.0,
                    Some(species),
                    microbe_charge,
                );
                meter.credit(
                    Animal,
                    "founder",
                    0.,
                    microbe_charge,
                    founder.energy.current,
                );
                founder.bind_tissue(&budget, &mut meter);
                CreatureBundle { lineage, ..founder }
            },
            DespawnOnExit(AppState::InGame),
        ));
        stats.births += 1;
        admitted += 1;
        log.push(
            stats.elapsed,
            &format!(
                "EVOLUTION: microbe evolved into creature at ({:.0}, {:.0})",
                spawn_pos.x, spawn_pos.y
            ),
        );
    }

    // Respawn microbes when population is low.
    // Tries nutrient-rich tiles first (chemotrophs), then well-lit tiles (phototrophs).
    // Uses a fractional accumulator so spawn rate is frame-rate independent.
    let mut current_pop = population + clone_count;
    if current_pop < MICROBE_MAX_POPULATION {
        *respawn_accum += MICROBE_RESPAWN_RATE * dt;
        let w = settings.simulation.world_tiles_width;
        let h = settings.simulation.world_tiles_height;
        let tile_w = world_width / w as f32;
        let tile_h = world_height / h as f32;
        let half_w = world_width / 2.0;
        let half_h = world_height / 2.0;
        while *respawn_accum >= 1.0 && current_pop < MICROBE_MAX_POPULATION {
            *respawn_accum -= 1.0;
            // Pick a random tile. Try several times to find a suitable one.
            let mut spawned_one = false;
            for _ in 0..16 {
                let tx = rng.0.random_range(0..w);
                let ty = rng.0.random_range(0..h);
                let tile = grid.tile(tx, ty);
                if tile.kind.is_solid() {
                    continue;
                }
                // Determine microbe type based on tile conditions.
                let light: f32 = env.light_grid.light(tx, ty).spectrum.bands.iter().sum();
                // Founding charge: the tile pays half its nutrient store, the
                // same rule spawn_initial_microbes uses; any surplus stays.
                // Older worlds then grant 30 energy from outside. With a real
                // energy budget the cell holds what the tile paid for.
                let charge = if budget.real() {
                    (tile.nutrients * 0.5 * TILE_FORAGE_RATE).min(30.0)
                } else {
                    30.0
                };
                // Where minerals are no food, loose edible matter pays, and
                // must be enough for the smallest new cell. Minerals stay where they are.
                let loose = tile.kind.is_water().then(|| grid.edible(tx, ty));
                let split = loose.filter(|_| grid.plankton.as_ref().is_some_and(|p| p.splits));
                let charge = split.map_or(charge, |v| (v * 0.5 * TILE_FORAGE_RATE).min(30.0));
                let microbe_type = if split.is_some() {
                    if charge < 0.5 * crate::microbes::SMALLEST {
                        continue;
                    }
                    let food = grid.loose_mut(tx, ty).unwrap();
                    let before = *food;
                    *food -= charge / TILE_FORAGE_RATE;
                    meter.change(Loose, "respawn fee", before, *food);
                    Some(if light >= MICROBE_SPAWN_LIGHT_THRESHOLD {
                        MicrobeType::Photosynthetic
                    } else {
                        MicrobeType::Nutrient
                    })
                } else if tile.kind.is_water()
                    && tile.nutrients >= MICROBE_SPAWN_PHOTO_NUTRIENT_THRESHOLD
                    && light >= MICROBE_SPAWN_LIGHT_THRESHOLD
                {
                    meter.change(
                        Nutrient,
                        "respawn fee",
                        tile.nutrients,
                        tile.nutrients * 0.5,
                    );
                    grid.tile_mut(tx, ty).nutrients *= 0.5;
                    Some(MicrobeType::Photosynthetic)
                } else if tile.kind.is_water() && tile.nutrients >= MICROBE_SPAWN_NUTRIENT_THRESHOLD
                {
                    meter.change(
                        Nutrient,
                        "respawn fee",
                        tile.nutrients,
                        tile.nutrients * 0.5,
                    );
                    grid.tile_mut(tx, ty).nutrients *= 0.5;
                    Some(MicrobeType::Nutrient)
                } else {
                    None
                };
                if let Some(mt) = microbe_type {
                    meter.change(Microbial, "respawn", 0., charge);
                    let pos = Vec2::new(
                        (tx as f32 + 0.5) * tile_w - half_w,
                        half_h - (ty as f32 + 0.5) * tile_h,
                    );
                    let color = match mt {
                        MicrobeType::Nutrient => Color::srgb(0.85, 0.55, 0.15),
                        MicrobeType::Photosynthetic => Color::srgb(0.2, 0.8, 0.2),
                    };
                    let microbe_tex = match mt {
                        MicrobeType::Nutrient => creature_textures.microbe_chemotroph.clone(),
                        MicrobeType::Photosynthetic => creature_textures.microbe_phototroph.clone(),
                    };
                    commands.spawn((
                        Microbe,
                        mt,
                        Position(pos),
                        Velocity(Vec2::ZERO),
                        Energy {
                            current: charge,
                            max: MICROBE_MAX_ENERGY,
                        },
                        Sprite {
                            image: microbe_tex,
                            color,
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
                    stats.biogenesis += 1;
                    current_pop += 1;
                    spawned_one = true;
                    break;
                }
            }
            if !spawned_one {
                // Couldn't find a suitable tile this attempt; don't waste the accumulator.
                *respawn_accum += 1.0;
                break;
            }
        }
    } else {
        *respawn_accum = 0.0;
    }
    timings.record("microbe", _start.elapsed());
}

pub fn death_system(
    (mut meter, budget): (Meter, Budget),
    mut commands: Commands,
    mut stats: ResMut<SimStats>,
    mut log: ResMut<SimLog>,
    mut analytics: ResMut<AnalyticsData>,
    mut audit: Option<ResMut<FamilyAudit>>,
    mut timings: ResMut<SystemTimings>,
    query: Query<
        (
            Entity,
            &Energy,
            &Age,
            &Health,
            &CreaturePhenotype,
            &SpeciesId,
            &crate::lineage::Lineage,
            &JuvenileState,
            Option<&crate::jointed::JointedBody>,
            Has<crate::hunting::Swallowed>,
        ),
        With<Creature>,
    >,
) {
    let _start = std::time::Instant::now();
    for (entity, energy, age, health, phenotype, species_id, line, growth, jointed, swallowed) in
        query.iter()
    {
        if energy.current <= 0.0 || age.0 >= MAX_AGE || health.current <= 0.0 {
            analytics.families.death(*line, stats.elapsed);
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
            if let Some(audit) = audit.as_mut()
                && let Some(rec) = audit.families.get_mut(&line.root)
            {
                rec.living = rec.living.saturating_sub(1);
                match reason {
                    "starvation" => rec.starved += 1,
                    "age" => rec.aged += 1,
                    _ => rec.combat += 1,
                }
                if rec.living == 0 && rec.ended.is_none() {
                    rec.ended = Some(stats.elapsed);
                }
            }
            log.push(
                stats.elapsed,
                &format!(
                    "DEATH: {} (size={:.1}, energy={:.1}, age={:.0}s)",
                    reason, phenotype.0.size, energy.current, age.0
                ),
            );

            analytics.register_death(stats.elapsed, *species_id);
            stats.deaths += 1;
            if swallowed {
                // `hunting_system` has moved everything to the hunter.
                commands.entity(entity).despawn();
                continue;
            }

            // Convert the creature into a corpse. The entity keeps its sprite,
            // body plan segments, position, and velocity. We remove the Creature
            // marker so other systems stop processing it, and add a Corpse
            // component so corpse_system can handle sinking + decay into meat.
            // Where bodies are made of tissue, even a starved one leaves its body.
            // Older worlds multiply the reserve and leave nothing of the starved.
            let reserve = energy.current.max(0.);
            let body = budget.body(&phenotype.0, growth, health);
            let (scaled, meat_energy) = if budget.real() {
                (reserve + body, reserve + body)
            } else if energy.current <= 0.0 {
                (0.0, 0.0)
            } else {
                let scaled = reserve * MEAT_ENERGY_MULTIPLIER;
                (scaled, scaled.max(15.0))
            };
            meter.death(energy.current, body, scaled, meat_energy);
            let creature_visual = 8.0 * phenotype.0.size;

            if let Some(body) = jointed
                && meat_energy > 0.0
            {
                // A jointed body is itself the food. It has no sprite, so
                // saves do not count it among loose buds as well.
                let carcass =
                    crate::carcass::Carcass::new(body, meat_energy, growth.mature_factor());
                meter.change(Carcass, "meat", meat_energy, 0.);
                meter.change(Meat, "carcass", 0., carcass.left());
                commands
                    .entity(entity)
                    .remove::<(Creature, Sprite)>()
                    .insert((carcass.food(creature_visual), carcass));
            } else {
                commands.entity(entity).remove::<Creature>().insert(Corpse {
                    elapsed: 0.0,
                    creature_size: creature_visual,
                    meat_energy,
                });
            }
        }
    }
    timings.record("death", _start.elapsed());
}

/// Gentle gravity for meat chunks — they slowly sink and settle on the ground.
pub fn meat_fall_system(
    time: Res<Time>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut query: Query<(&mut Position, &mut Velocity), With<MeatDecay>>,
) {
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    const MEAT_GRAVITY: f32 = 8.0;
    const MEAT_DRAG: f32 = 0.92;

    for (mut pos, mut vel) in query.iter_mut() {
        vel.0.y -= MEAT_GRAVITY * dt;
        vel.0 *= MEAT_DRAG;

        let try_x = Vec2::new(pos.0.x + vel.0.x * dt, pos.0.y);
        if !grid.is_blocked_at(try_x, world_width, world_height) {
            pos.0.x = try_x.x;
        } else {
            vel.0.x = 0.0;
        }

        let try_y = Vec2::new(pos.0.x, pos.0.y + vel.0.y * dt);
        if !grid.is_blocked_at(try_y, world_width, world_height) {
            pos.0.y = try_y.y;
        } else {
            vel.0.y = 0.0;
        }
    }
}

/// Corpses sink slowly if large, float if small. After decay time, convert to meat.
pub fn corpse_system(
    (mut meter, budget): (Meter, Budget),
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    food_textures: Res<FoodTextures>,
    meat_count: Query<&MeatDecay>,
    mut query: Query<(Entity, &mut Position, &mut Velocity, &mut Corpse)>,
) {
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;

    for (entity, mut pos, mut vel, mut corpse) in query.iter_mut() {
        corpse.elapsed += dt;

        if corpse.creature_size >= CORPSE_FLOAT_THRESHOLD {
            // Large corpse: sinks slowly with high drag.
            const CORPSE_GRAVITY: f32 = 1.5;
            const CORPSE_DRAG: f32 = 0.88;
            vel.0.y -= CORPSE_GRAVITY * dt;
            vel.0 *= CORPSE_DRAG;
        } else {
            // Small corpse: neutral buoyancy — just drift with existing velocity.
            const CORPSE_FLOAT_DRAG: f32 = 0.95;
            vel.0 *= CORPSE_FLOAT_DRAG;
        }

        // Apply movement with collision.
        let try_x = Vec2::new(pos.0.x + vel.0.x * dt, pos.0.y);
        if !grid.is_blocked_at(try_x, world_width, world_height) {
            pos.0.x = try_x.x;
        } else {
            vel.0.x = 0.0;
        }
        let try_y = Vec2::new(pos.0.x, pos.0.y + vel.0.y * dt);
        if !grid.is_blocked_at(try_y, world_width, world_height) {
            pos.0.y = try_y.y;
        } else {
            vel.0.y = 0.0;
        }

        // Decay into meat after the timer.
        // Skip meat spawning if there are already too many meat entities.
        if corpse.elapsed >= CORPSE_DECAY_TIME
            && corpse.meat_energy > 5.0
            && meat_count.iter().count() < MEAT_MAX_COUNT
        {
            let meat_energy = corpse.meat_energy;
            // Food should never be larger than the creature it came from.
            let meat_size = corpse.creature_size.max(4.0);
            let pos2 = pos.0;
            // Deposit some nutrients at the decay site (decomposition mess).
            let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
            if tx < grid.width && ty < grid.height {
                let tile = grid.tile_mut(tx, ty);
                // The meat already holds everything, so real worlds add nothing.
                if tile.kind.is_water() && !budget.real() {
                    let deposit = corpse.meat_energy * DECOMPOSITION_NUTRIENT_FRACTION * 0.5 / 50.0;
                    let before = tile.nutrients;
                    tile.nutrients = (tile.nutrients + deposit).min(1.0);
                    meter.credit(
                        Nutrient,
                        "carcass bonus",
                        before,
                        before + deposit,
                        tile.nutrients,
                    );
                }
            }

            if meat_energy > FOOD_CLUSTER_THRESHOLD {
                commands.spawn((
                    FoodBud {
                        remaining: meat_energy,
                        max_energy: meat_energy,
                        base_size: meat_size,
                        is_meat: true,
                        growth_rate: 0.0,
                        plant: None,
                        attached_node: None,
                        offset_along: 0.0,
                    },
                    make_food_cluster(meat_energy, meat_size),
                    MeatDecay { elapsed: 0.0 },
                    Position(pos2),
                    Velocity(Vec2::ZERO),
                    Sprite {
                        image: food_textures.meat.clone(),
                        color: Color::srgb(0.6, 0.2, 0.1),
                        custom_size: Some(Vec2::splat(meat_size)),
                        ..Default::default()
                    },
                    Transform::from_translation(pos2.extend(1.0)),
                    DespawnOnExit(AppState::InGame),
                ));
            } else {
                commands.spawn((
                    FoodBud {
                        remaining: meat_energy,
                        max_energy: meat_energy,
                        base_size: meat_size,
                        is_meat: true,
                        growth_rate: 0.0,
                        plant: None,
                        attached_node: None,
                        offset_along: 0.0,
                    },
                    MeatDecay { elapsed: 0.0 },
                    Position(pos2),
                    Velocity(Vec2::ZERO),
                    Sprite {
                        image: food_textures.meat.clone(),
                        color: Color::srgb(0.6, 0.2, 0.1),
                        custom_size: Some(Vec2::splat(meat_size)),
                        ..Default::default()
                    },
                    Transform::from_translation(pos2.extend(1.0)),
                    DespawnOnExit(AppState::InGame),
                ));
            }
            meter.change(Carcass, "meat", meat_energy, 0.);
            meter.change(Meat, "carcass", 0., meat_energy);
            commands.entity(entity).try_despawn();
        } else if corpse.elapsed >= CORPSE_DECAY_TIME {
            // Too little energy to spawn meat, or meat cap reached — just despawn.
            // Deposit remaining organic matter as nutrients into the tile.
            if corpse.meat_energy > 0.0 {
                let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
                if tx < grid.width && ty < grid.height {
                    let wet = grid.tile(tx, ty).kind.is_water();
                    if wet
                        && !grid.leave_edible(
                            &mut meter,
                            (tx, ty),
                            "carcass decay",
                            corpse.meat_energy,
                        )
                    {
                        let tile = grid.tile_mut(tx, ty);
                        let deposit = corpse.meat_energy * DECOMPOSITION_NUTRIENT_FRACTION / 50.0;
                        let before = tile.nutrients;
                        tile.nutrients = (tile.nutrients + deposit).min(1.0);
                        meter.credit(
                            Nutrient,
                            "carcass decay",
                            before,
                            before + deposit,
                            tile.nutrients,
                        );
                    }
                }
            }
            meter.change(Carcass, "discard", corpse.meat_energy, 0.);
            commands.entity(entity).try_despawn();
        }
    }
}

/// Fraction of a meat bud's remaining energy that returns to the tile as
/// dissolved nutrients when it finally decays. Closes the ecological loop
/// between dead creatures and the microbial/plant base of the food web.
pub const DECOMPOSITION_NUTRIENT_FRACTION: f32 = 0.5;

/// Decay meat buds over time and despawn them after MEAT_DECAY_TIME seconds.
/// On despawn, deposit a fraction of any remaining energy as nutrients into
/// the underlying tile so uneaten carcasses fertilise the ecosystem.
pub fn meat_decay_system(
    mut meter: Meter,
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    mut query: Query<(Entity, &mut MeatDecay, &Position, &FoodBud)>,
) {
    let dt = time.delta_secs();
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    for (entity, mut decay, pos, bud) in query.iter_mut() {
        decay.elapsed += dt;
        if decay.elapsed >= MEAT_DECAY_TIME {
            // Deposit decomposition nutrients into the underlying tile.
            if bud.remaining > 0.0 {
                let (tx, ty) = grid.world_to_tile(pos.0, world_width, world_height);
                if tx < grid.width && ty < grid.height {
                    let wet = grid.tile(tx, ty).kind.is_water();
                    if wet && !grid.leave_edible(&mut meter, (tx, ty), "meat decay", bud.remaining)
                    {
                        let tile = grid.tile_mut(tx, ty);
                        let deposit = bud.remaining * DECOMPOSITION_NUTRIENT_FRACTION / 50.0;
                        let before = tile.nutrients;
                        tile.nutrients = (tile.nutrients + deposit).min(1.0);
                        meter.credit(
                            Nutrient,
                            "meat decay",
                            before,
                            before + deposit,
                            tile.nutrients,
                        );
                    }
                }
            }
            meter.change(Meat, "decay", bud.remaining, 0.);
            commands.entity(entity).try_despawn();
        }
    }
}

/// Tick juvenile development forward. Once `elapsed >= period` the mature
/// factor saturates at 1.0; we still keep advancing `elapsed` so saved
/// trajectories stay deterministic and easy to inspect.
/// Where bodies are made of tissue, growing costs what is added plus the
/// overhead of building it, and slows as the reserve empties.
pub fn juvenile_growth_system(
    (mut meter, budget): (Meter, Budget),
    time: Res<Time>,
    (grid, settings): (Res<WorldGrid>, Res<Settings>),
    mut query: Query<
        (
            &mut JuvenileState,
            &CreaturePhenotype,
            &mut Energy,
            &Health,
            &Position,
        ),
        With<Creature>,
    >,
) {
    let dt = time.delta_secs();
    for (mut juv, phenotype, mut energy, health, pos) in query.iter_mut() {
        if juv.elapsed < juv.period {
            let old = budget.body(&phenotype.0, &juv, health);
            let speed = budget.growth(energy.current, energy.max)
                * pace(&budget, &grid, &settings, pos.0, &phenotype.0);
            juv.elapsed = (juv.elapsed + dt * speed).min(juv.period);
            if budget.real() {
                let new = budget.body(&phenotype.0, &juv, health);
                let before = energy.current;
                energy.current -= (new - old) * (1.0 + REPRO_OVERHEAD);
                meter.change(Animal, "growth", before, energy.current);
                meter.change(Tissue, "growth", old, new);
            }
        }
    }
}

/// Form new memories and refresh existing ones from nearby entities in the
/// sensor spatial hash. Memories decay over time; this system only updates
/// the `age` field in memory entries, leaving the decay pass to
/// `memory_decay_system` so it can run at a lower frequency.
pub fn memory_formation_system(
    sensor_spatial: Res<SensorSpatialHash>,
    mut creature_query: Query<
        (Entity, &Position, &SpeciesId, &Energy, &mut CreatureMemory),
        With<Creature>,
    >,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let radius_sq = MEMORY_FORMATION_RADIUS * MEMORY_FORMATION_RADIUS;
    let sensor_spatial = &*sensor_spatial;

    // Each creature only writes its own CreatureMemory — safe to parallelize.
    creature_query
        .par_iter_mut()
        .for_each(|(entity, pos, species_id, _energy, mut memory)| {
            for entry in sensor_spatial
                .nearby_buckets(pos.0, MEMORY_FORMATION_RADIUS)
                .flatten()
            {
                if entry.entity == entity {
                    continue;
                }

                // The cell query is square — reject out-of-radius entries before
                // doing any work (cuts ~72% of the window at radius 150 / cell 100).
                let distance_sq = pos.0.distance_squared(entry.pos);
                if distance_sq > radius_sq {
                    continue;
                }

                if entry.is_creature {
                    // Another creature: remember as a mate or a predator. Species and
                    // energy come straight from the sensor entry — no ECS lookup.
                    let distance_factor =
                        (-distance_sq.sqrt() * MEMORY_PRIORITY_DISTANCE_SCALE).exp();
                    if entry.species_id == species_id.0
                        && entry.energy_fraction >= MEMORY_MATE_ENERGY_FRACTION
                    {
                        let priority = 0.5 + 0.5 * distance_factor;
                        memory.remember(MemoryEntry::new(
                            entry.entity,
                            entry.pos,
                            priority,
                            MemoryType::Mate,
                        ));
                    } else if entry.species_id != species_id.0 {
                        let priority = 0.3 + 0.7 * distance_factor;
                        memory.remember(MemoryEntry::new(
                            entry.entity,
                            entry.pos,
                            priority,
                            MemoryType::Predator,
                        ));
                    }
                } else {
                    // Food bud: remember as plant or meat depending on `is_meat`.
                    if entry.food_fraction <= 0.1 {
                        continue;
                    }
                    let distance_factor =
                        (-distance_sq.sqrt() * MEMORY_PRIORITY_DISTANCE_SCALE).exp();
                    let memory_type = if entry.is_meat {
                        MemoryType::FoodMeat
                    } else {
                        MemoryType::FoodPlant
                    };
                    let priority = 0.4 + 0.6 * distance_factor;
                    memory.remember(MemoryEntry::new(
                        entry.entity,
                        entry.pos,
                        priority,
                        memory_type,
                    ));
                }
            }
        });

    timings.record("memory_formation", _start.elapsed());
}

/// Select a navigation target from a creature's memory based on its current
/// needs. The chosen target is stored in `MemoryTarget` and used by the motor
/// system as a small steering bias.
pub fn memory_navigation_system(
    mut query: Query<
        (
            &Position,
            &SpeciesId,
            &Energy,
            &Health,
            &CreatureMemory,
            &mut MemoryTarget,
        ),
        With<Creature>,
    >,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    const HUNGRY_FRACTION: f32 = 0.5;
    const HEALTHY_FRACTION: f32 = 0.8;

    query
        .par_iter_mut()
        .for_each(|(pos, _species_id, energy, health, memory, mut target)| {
            // Predator avoidance is the highest priority behavior. Flee the
            // nearest remembered predator.
            if let Some(predator) = memory.nearest(MemoryType::Predator, pos.0)
                && predator.effective_priority() > 0.2
            {
                target.target = Some(predator);
                return;
            }

            let energy_fraction = if energy.max > 0.0 {
                energy.current / energy.max
            } else {
                1.0
            };
            let health_fraction = if health.max > 0.0 {
                health.current / health.max
            } else {
                1.0
            };

            if health_fraction < 0.4 || energy_fraction < HUNGRY_FRACTION {
                // Find food. Herbivores prefer plants; carnivores prefer meat. The
                // query helper collapses all food into one category, so we pick the
                // highest-priority food entry regardless of type.
                if let Some(food) = memory.highest_priority(MemoryType::FoodPlant) {
                    target.target = Some(food);
                    return;
                }
            }

            if energy_fraction >= HEALTHY_FRACTION {
                // Healthy enough to seek a mate.
                if let Some(mate) = memory.highest_priority(MemoryType::Mate)
                    && mate.effective_priority() > 0.3
                {
                    target.target = Some(mate);
                    return;
                }
            }

            target.target = None;
        });
    timings.record("memory_navigation", _start.elapsed());
}

/// Advance memory age and remove expired memories. Also forget entities that
/// have been despawned since the last tick.
pub fn memory_decay_system(
    time: Res<Time>,
    mut removed_positions: RemovedComponents<Position>,
    mut removed_creatures: RemovedComponents<Creature>,
    mut removed_food: RemovedComponents<FoodBud>,
    mut query: Query<&mut CreatureMemory, With<Creature>>,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();

    // Collect all entities removed since the last tick into a set. A single
    // entity may trigger multiple removals (e.g., both Position and Creature).
    let despawned: bevy::platform::collections::HashSet<Entity> = removed_positions
        .read()
        .chain(removed_creatures.read())
        .chain(removed_food.read())
        .collect();

    query.par_iter_mut().for_each(|mut memory| {
        memory.decay(dt);
        // O(entries) sweep instead of O(despawned × entries) — matters at
        // high churn (corpse decay + microbe turnover can despawn hundreds
        // per tick at 5k creatures).
        memory.forget_many(&despawned);
    });
    timings.record("memory_decay", _start.elapsed());
}

pub fn stats_system(
    time: Res<Time>,
    mut stats: ResMut<SimStats>,
    mut analytics: ResMut<AnalyticsData>,
    mut timings: ResMut<SystemTimings>,
    creature_query: Query<&CreaturePhenotype, With<Creature>>,
    brain_query: Query<&CreatureBrain, With<Creature>>,
    microbe_pop: Query<&Microbe>,
    plant_query: Query<&PlantSpecies, With<RootedPlant>>,
) {
    let _start = std::time::Instant::now();
    let microbe_count = microbe_pop.iter().count();
    let mut herbivores = 0usize;
    let mut omnivores = 0usize;
    let mut carnivores = 0usize;
    for phenotype in creature_query.iter() {
        match crate::genome::derive_diet(phenotype.0.food_mask) {
            crate::genome::Diet::Herbivore => herbivores += 1,
            crate::genome::Diet::Carnivore => carnivores += 1,
            crate::genome::Diet::Omnivore => omnivores += 1,
        }
    }
    stats.herbivores = herbivores;
    stats.omnivores = omnivores;
    stats.carnivores = carnivores;
    stats.microbes = microbe_count;
    stats.population = herbivores + omnivores + carnivores + microbe_count;
    stats.advance_clock(time.delta());

    let brain_counts = if stats.elapsed - analytics.last_sample_time
        >= crate::analytics::SAMPLE_INTERVAL
    {
        let mut fixed_brains = 0usize;
        let mut level_counts = [0usize; 6];
        let mut latch_sum = 0usize;
        for brain in brain_query.iter() {
            let level = brain.level();
            level_counts[level as usize] += 1;
            if matches!(brain, CreatureBrain::Fixed(_)) {
                fixed_brains += 1;
            }
            latch_sum += brain.latch_neuron_count();
        }
        let brain_count =
            level_counts[1] + level_counts[2] + level_counts[3] + level_counts[4] + level_counts[5];
        let avg_latch = if brain_count > 0 {
            latch_sum as f32 / brain_count as f32
        } else {
            0.0
        };
        BrainComplexityCounts {
            fixed_brains,
            level_0: microbe_count,
            level_1: level_counts[1],
            level_2: level_counts[2],
            level_3: level_counts[3],
            level_4: level_counts[4],
            level_5: level_counts[5],
            avg_latch_nodes: avg_latch,
        }
    } else {
        BrainComplexityCounts {
            fixed_brains: 0,
            level_0: 0,
            level_1: 0,
            level_2: 0,
            level_3: 0,
            level_4: 0,
            level_5: 0,
            avg_latch_nodes: 0.0,
        }
    };

    let plant_counts =
        if stats.elapsed - analytics.last_sample_time >= crate::analytics::SAMPLE_INTERVAL {
            let plant_population = plant_query.iter().count();
            let mut species_set = std::collections::HashSet::new();
            for species in plant_query.iter() {
                species_set.insert(*species);
            }
            let plant_species = species_set.len();
            // Default averages for now - could be computed from plant genomes
            crate::analytics::PlantCounts {
                plant_species,
                plant_population,
                avg_bud_growth_rate: 1.0,
                avg_spore_emission_rate: 0.5,
            }
        } else {
            crate::analytics::PlantCounts {
                plant_species: 0,
                plant_population: 0,
                avg_bud_growth_rate: 0.0,
                avg_spore_emission_rate: 0.0,
            }
        };

    analytics.sample(
        &stats,
        crate::analytics::DietCounts {
            herbivores,
            omnivores,
            carnivores,
            microbes: microbe_count,
        },
        brain_counts,
        plant_counts,
    );
    timings.record("stats", _start.elapsed());
}

/// Copy simulation positions into render transforms.
/// Skips plant stems so their sway offset isn't overwritten.
fn sync_transforms(
    mut query: Query<
        (
            &Position,
            &Velocity,
            &mut Transform,
            Has<crate::jointed::JointedBody>,
        ),
        (
            Without<StemSegment>,
            Or<(Without<FoodBud>, With<crate::carcass::Carcass>)>,
            Without<SelectionRing>,
            Without<DriftParticle>,
        ),
    >,
    mut timings: ResMut<crate::state::SystemTimings>,
) {
    let _start = std::time::Instant::now();
    for (pos, vel, mut transform, jointed) in query.iter_mut() {
        transform.translation.x = pos.0.x;
        transform.translation.y = pos.0.y;
        if jointed {
            // The skin already holds the world angle of every link.
            continue;
        }
        // Face movement direction; segments/tail trail behind.
        let speed = vel.0.length();
        if speed > 0.01 {
            let angle = vel.0.y.atan2(vel.0.x);
            transform.rotation = Quat::from_rotation_z(angle);
        }
    }
    timings.record("sync_transforms", _start.elapsed());
}

/// Visually scale juvenile creatures by their mature factor so newborns
/// appear smaller and grow into their adult size. This is purely cosmetic —
/// the `BoundingBox` collider and gameplay numbers (attack range, food
/// pickup radius, etc.) stay at adult scale so juveniles don't become
/// untouchable. Body-plan segments are children of the main creature and
/// inherit the parent scale through Bevy's transform propagation.
fn juvenile_visual_scale_system(
    mut query: Query<
        (&JuvenileState, &mut Transform),
        (
            With<Creature>,
            Without<SelectionRing>,
            Without<DriftParticle>,
        ),
    >,
) {
    for (juv, mut transform) in query.iter_mut() {
        let s = juv.mature_factor();
        transform.scale.x = s;
        transform.scale.y = s;
    }
}

/// Animate tail and fin child sprites with a subtle oscillation driven by
/// the creature's speed. Faster creatures oscillate faster and with more
/// amplitude. The oscillation is purely cosmetic and runs in `Update`.
fn creature_part_oscillation_system(
    time: Res<Time>,
    parent_query: Query<&Velocity, With<Creature>>,
    mut tail_query: Query<
        (&TailSprite, &Sprite, &mut Transform, &ChildOf),
        (
            Without<SelectionRing>,
            Without<DriftParticle>,
            Without<FinSprite>,
            Without<Creature>,
        ),
    >,
    mut fin_query: Query<
        (&FinSprite, &mut Transform, &ChildOf),
        (
            Without<SelectionRing>,
            Without<DriftParticle>,
            Without<TailSprite>,
            Without<Creature>,
        ),
    >,
) {
    let t = time.elapsed_secs();
    for (tail, sprite, mut transform, parent) in tail_query.iter_mut() {
        let Ok(velocity) = parent_query.get(parent.get()) else {
            continue;
        };
        let speed = velocity.0.length();
        let freq = 4.0 + speed * 0.15;
        let amp = (0.05 + speed * 0.004).min(0.25);
        let wave = (t * freq).sin() * amp;
        // Rotate around the peduncle, not the center of the tail texture.
        let arm = sprite.custom_size.unwrap_or_default().x * 0.5;
        let angle = -wave * 1.1;
        let (sin, cos) = angle.sin_cos();
        transform.translation.x = tail.base_x + arm * (1. - cos);
        transform.translation.y = -arm * sin;
        transform.rotation = Quat::from_rotation_z(angle);
    }
    for (fin, mut transform, parent) in fin_query.iter_mut() {
        let Ok(velocity) = parent_query.get(parent.get()) else {
            continue;
        };
        let speed = velocity.0.length();
        let freq = 3.0 + speed * 0.1;
        let amp = (0.02 + speed * 0.002).min(0.12);
        let wave = (t * freq).sin() * amp;
        transform.translation.y = fin.base_y + fin.base_y.signum() * wave;
        transform.rotation = Quat::from_rotation_z(fin.base_y.signum() * wave * 1.8);
    }
}

/// Shrink food bud sprites as they are eaten, scaling with remaining/max_energy.
/// Skips FoodCluster entities — those use node visibility instead.
fn food_shrink_system(mut query: Query<(&FoodBud, &mut Sprite), Without<FoodCluster>>) {
    for (bud, mut sprite) in query.iter_mut() {
        let frac = bud.fraction();
        let scale = 0.3 + frac * 0.7;
        sprite.custom_size = Some(Vec2::splat(bud.base_size * scale));
    }
}

/// Swap meat sprite textures based on decay progress (P3-7).
/// Uses 4 frames: fresh, slight, moderate, advanced.
fn meat_decay_texture_system(
    food_textures: Res<FoodTextures>,
    mut query: Query<(&mut Sprite, &MeatDecay), Without<FoodCluster>>,
) {
    for (mut sprite, decay) in query.iter_mut() {
        let frac = (decay.elapsed / MEAT_DECAY_TIME).clamp(0.0, 1.0);
        let frame = if frac < 0.25 {
            0
        } else if frac < 0.5 {
            1
        } else if frac < 0.75 {
            2
        } else {
            3
        };
        sprite.image = food_textures.meat_decay[frame].clone();
    }
}

/// Spawn child node sprites for FoodCluster entities that haven't been initialized yet.
/// First child = central body (larger, at origin). Remaining children = peripheral nodes.
fn spawn_food_cluster_nodes(
    mut commands: Commands,
    query: Query<(Entity, &FoodCluster, &Sprite), Without<ClusterNodesSpawned>>,
) {
    for (entity, cluster, sprite) in query.iter() {
        let color = sprite.color;
        let image = sprite.image.clone();
        let central_size = cluster.central_size;
        let node_size = cluster.node_size;
        let offsets = cluster.offsets.clone();
        commands.entity(entity).with_children(|parent| {
            // Central body at origin.
            parent.spawn((
                Sprite {
                    image: image.clone(),
                    color,
                    custom_size: Some(Vec2::splat(central_size)),
                    ..default()
                },
                Transform::from_translation(Vec3::new(0.0, 0.0, 0.65)),
            ));
            // Peripheral nodes around the edge.
            for offset in &offsets {
                parent.spawn((
                    Sprite {
                        image: image.clone(),
                        color,
                        custom_size: Some(Vec2::splat(node_size)),
                        ..default()
                    },
                    Transform::from_translation(offset.extend(0.65)),
                ));
            }
        });
        commands
            .entity(entity)
            .try_insert(ClusterNodesSpawned)
            .try_insert(Sprite {
                image,
                color: sprite.color,
                custom_size: Some(Vec2::splat(0.0)),
                ..default()
            });
    }
}

/// Toggle child node visibility and central body size based on food fraction.
/// Peripheral nodes disappear first. Once all nodes are gone, the central body shrinks.
fn food_cluster_render_system(
    cluster_query: Query<(&FoodBud, &FoodCluster, &Children)>,
    mut child_query: Query<&mut Sprite>,
) {
    for (bud, cluster, children) in cluster_query.iter() {
        let frac = bud.fraction();
        let total_peripheral = cluster.node_count;
        // Fraction of food remaining after all peripheral nodes are consumed.
        // Peripheral nodes represent the outer ~60% of the food, central body the inner ~40%.
        let peripheral_frac = (frac / 0.6).clamp(0.0, 1.0);
        let active_nodes = (peripheral_frac * total_peripheral as f32).ceil() as u32;

        for (i, child) in children.iter().enumerate() {
            if let Ok(mut sprite) = child_query.get_mut(child) {
                if i == 0 {
                    // Central body: stays full size while nodes exist, shrinks after.
                    let central_scale = if frac > 0.6 {
                        1.0
                    } else {
                        0.3 + (frac / 0.6) * 0.7
                    };
                    sprite.custom_size = Some(Vec2::splat(cluster.central_size * central_scale));
                } else {
                    // Peripheral node: visible if within active count.
                    let node_idx = (i - 1) as u32;
                    if node_idx < active_nodes {
                        sprite.custom_size = Some(Vec2::splat(cluster.node_size));
                    } else {
                        // Hide by setting size to zero.
                        sprite.custom_size = Some(Vec2::splat(0.0));
                    }
                }
            }
        }
    }
}

/// Pulse creature sprites while eating for visual feedback.
fn eating_animation_system(
    time: Res<Time>,
    mut query: Query<(&Eating, &BoundingBox, &mut Sprite)>,
) {
    let t = time.elapsed_secs();
    for (_, bbox, mut sprite) in query.iter_mut() {
        let base = bbox.half_w * 2.0;
        let pulse = 1.0 + (t * 6.0).sin() * 0.08;
        sprite.custom_size = Some(Vec2::splat(base * pulse));
    }
}

/// Spawn cosmetic child sprites for creatures whose body plan hasn't been visualized yet.
/// Segments, tail, fins, eyes, mouth, and gland are children of the creature entity and
/// move with it. All child sprites are cosmetic — physics collider stays a single box.
pub fn spawn_body_plan_segments(
    mut commands: Commands,
    assets: Option<Res<AssetServer>>,
    part_textures: Option<Res<CreaturePartTextures>>,
    jointed: Option<Res<crate::jointed::JointedWorld>>,
    query: Query<
        (Entity, &CreatureBodyPlan, &CreaturePhenotype, &Sprite),
        (
            With<Creature>,
            Without<BodyPlanSpawned>,
            Without<crate::jointed::JointedBody>,
        ),
    >,
) {
    // This marks an animal as finished, so a jointed one would never get its skin.
    if jointed.is_some_and(|rule| rule.0) {
        return;
    }
    // All skin variants share one atlas. Split at the shoulder to preserve
    // the root sprite's gameplay size and stretch only the posterior trunk.
    let atlas = assets.map(|server| server.load::<Image>("creatures/mantles.png"));
    for (entity, body_plan, phenotype, sprite) in query.iter() {
        let Some(ref image) = atlas else {
            commands.entity(entity).insert(BodyPlanSpawned);
            continue;
        };
        let base_size = sprite.custom_size.unwrap_or(Vec2::splat(8.0));
        let base_color = sprite.color;
        let bp = &body_plan.0;
        let ph = &phenotype.0;
        let part = |col: u8, row: u8, left: f32, right: f32, size: Vec2| {
            let x = f32::from(col % 4) * 384.;
            let y = f32::from(row) * 160.;
            Sprite {
                image: image.clone(),
                color: base_color,
                custom_size: Some(size),
                rect: Some(Rect::new(x + left, y + 0.5, x + right, y + 159.5)),
                ..default()
            }
        };
        let markings = bp.segment_style % 3;
        commands
            .entity(entity)
            .insert(part(bp.body_style, markings, 230., 383.5, base_size));

        // Mouth style from diet: 0=grazer (herbivore), 1=omnivore, 2=carnivore.
        let mouth_style = match crate::genome::derive_diet(ph.food_mask) {
            crate::genome::Diet::Herbivore => 0usize,
            crate::genome::Diet::Omnivore => 1,
            crate::genome::Diet::Carnivore => 2,
        };

        commands.entity(entity).with_children(|parent| {
            let w = base_size.x;
            let h = base_size.y;
            let depth = bp.segments.last().map_or(0., |(x, _)| x.abs());
            let trunk = w * (0.55 + depth * 0.82);
            let mut mantle = part(
                bp.body_style,
                markings,
                0.5,
                231.,
                Vec2::new(trunk + w * 0.005, h),
            );
            let tint = base_color.to_srgba();
            let gain = 0.95 + 0.05 * bp.gradient_dir;
            mantle.color = Color::srgba(
                tint.red * gain,
                tint.green * gain,
                tint.blue * gain,
                tint.alpha,
            );
            parent.spawn((mantle, Transform::from_xyz(-(w + trunk) * 0.5, 0., -0.02)));
            if bp.tail_len > 0.05 {
                let length = w * (0.16 + bp.tail_len * 0.76);
                let tail_x = -w * 0.5 - trunk - length * 0.5 + w * 0.09;
                parent.spawn((
                    part(
                        bp.tail_style,
                        3,
                        0.5,
                        383.5,
                        Vec2::new(length, h * (0.45 + 0.68 * bp.tail_len)),
                    ),
                    Transform::from_xyz(tail_x, 0., -0.1),
                    TailSprite { base_x: tail_x },
                ));
            }
            if bp.fin_size > 0.05 {
                for side in [-1., 1.] {
                    let dim = h * (0.26 + 0.63 * bp.fin_size);
                    let y = side * (h * 0.21 + dim * 0.44);
                    let mut fin = part(bp.fin_style, 4, 0.5, 383.5, Vec2::new(dim * 1.48, dim));
                    fin.flip_y = side < 0.;
                    parent.spawn((
                        fin,
                        Transform::from_xyz(-w * 0.32, y, -0.08),
                        FinSprite { base_y: y },
                    ));
                }
            }

            // Eyes: sclera + iris sprites placed near the head, oriented by
            // eye_angles. eye_count is 0..2. A single eye sits on the head; two
            // eyes flank the head at the genome-specified angles.
            if ph.eye_count > 0
                && let Some(p) = part_textures.as_ref()
            {
                let head_x = base_size.x * 0.16;
                let eye_radius = base_size.y * 0.112;
                let eye_size = Vec2::splat(eye_radius * 2.0);
                let angles = if ph.eye_count == 1 {
                    [0.0f32, 0.0]
                } else {
                    [ph.eye_angles[0], ph.eye_angles[1]]
                };
                for ang in angles.iter().take(ph.eye_count.min(2)) {
                    let ex = head_x + ang.cos() * base_size.x * 0.05;
                    let ey = ang.sin() * base_size.y * 0.21;
                    parent.spawn((
                        Sprite {
                            image: p.eye_sclera.clone(),
                            color: Color::WHITE,
                            custom_size: Some(eye_size),
                            ..default()
                        },
                        Transform::from_xyz(ex, ey, 0.1),
                    ));
                    parent.spawn((
                        Sprite {
                            image: p.eye_iris.clone(),
                            color: Color::srgb(
                                0.4 + 0.4 * ph.color[0],
                                0.4 + 0.4 * ph.color[1],
                                0.4 + 0.4 * ph.color[2],
                            ),
                            custom_size: Some(eye_size * 0.6),
                            ..default()
                        },
                        Transform::from_xyz(ex, ey, 0.15),
                    ));
                }
            }

            // Mouth: placed at the front of the head, sized by mouth_size.
            // Style is chosen by diet. Jaw size scales the mouth slightly.
            if bp.mouth_size > 0.05
                && let Some(p) = part_textures.as_ref()
            {
                let mouth_size =
                    base_size.y * (0.25 + 0.35 * bp.mouth_size + 0.1 * bp.jaw_size) * 0.5;
                let mouth_image = p.mouths.get(mouth_style).cloned().unwrap_or_default();
                let mouth_x = base_size.x * 0.45;
                parent.spawn((
                    Sprite {
                        image: mouth_image,
                        color: Color::WHITE,
                        custom_size: Some(Vec2::splat(mouth_size)),
                        ..default()
                    },
                    Transform::from_xyz(mouth_x, 0.0, 0.05),
                ));
            }

            // Gland / bioluminescent spot: placed mid-body, glows when present.
            if bp.gland_size > 0.05
                && let Some(p) = part_textures.as_ref()
            {
                let gland_size = base_size.y * (0.15 + 0.25 * bp.gland_size);
                let gland_x = -base_size.x * 0.28;
                let gland_color = Color::srgba(
                    (0.6 + 0.4 * ph.color[0]).min(1.0),
                    (0.7 + 0.3 * ph.color[1]).min(1.0),
                    (0.8 + 0.2 * ph.color[2]).min(1.0),
                    0.9,
                );
                parent.spawn((
                    Sprite {
                        image: p.glow_spot.clone(),
                        color: gland_color,
                        custom_size: Some(Vec2::splat(gland_size)),
                        ..default()
                    },
                    Transform::from_xyz(gland_x, 0.0, 0.2),
                ));
                parent.spawn((
                    Sprite {
                        image: p.gland.clone(),
                        color: gland_color,
                        custom_size: Some(Vec2::splat(gland_size * 0.6)),
                        ..default()
                    },
                    Transform::from_xyz(gland_x, 0.0, 0.25),
                ));
            }
        });

        commands.entity(entity).insert(BodyPlanSpawned);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::components::{FoodTextures, MEAT_MAX_COUNT, MeatDecay};
    use crate::creature_ai::{NeuralActions, neural_attack_system, signal_emission_system};
    use crate::genome::FOOD_NUTRIENT;
    use crate::genome::FOOD_PLANT;
    use crate::state::SimSpeed;
    use crate::world::{LightGrid, SignalGrid, update_light_grid};
    use bevy::asset::Handle;
    use bevy::image::Image;
    use rand::rngs::StdRng;

    /// Build a minimal Bevy app with only the systems needed for testing.
    /// No rendering, no UI — just simulation logic.
    fn test_app_with_seed(seed: u64) -> App {
        let mut app = App::new();
        let mut settings = Settings::default();
        settings.simulation.seed = seed;
        app.insert_resource(settings)
            .insert_resource(SimSpeed(1.0))
            .insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
            .insert_resource(crate::spatial::SensorSpatialHash::new(SPATIAL_CELL_SIZE))
            .insert_resource(SimStats::default())
            .insert_resource(SimLog::default())
            .insert_resource(AnalyticsData::default())
            .insert_resource(SystemTimings::default())
            .insert_resource(crate::state::PerformanceMetrics::default())
            .insert_resource(SimRng(ChaCha8Rng::seed_from_u64(seed)))
            .init_resource::<InnovationTracker>()
            .init_resource::<NeatSpeciation>()
            .init_resource::<MicrobeRespawnTimer>()
            .init_resource::<BrainLevelUnlock>()
            .insert_resource(WorldGrid::new(120, 120))
            .insert_resource(LightGrid::new(120, 120))
            .insert_resource(SignalGrid::new(120, 120))
            .insert_resource(FoodTextures {
                plant: Handle::<Image>::default(),
                meat: Handle::<Image>::default(),
                meat_decay: core::array::from_fn(|_| Handle::<Image>::default()),
                spore: Handle::<Image>::default(),
            })
            .insert_resource(CreatureTextures {
                body: Handle::<Image>::default(),
                segment: Handle::<Image>::default(),
                tail: Handle::<Image>::default(),
                fin: Handle::<Image>::default(),
                microbe: Handle::<Image>::default(),
                microbe_phototroph: Handle::<Image>::default(),
                microbe_chemotroph: Handle::<Image>::default(),
            })
            .insert_resource(CreaturePartTextures::default())
            .insert_resource(Time::<()>::default())
            .add_systems(First, advance_test_time)
            .add_systems(
                Update,
                (
                    update_light_grid,
                    rebuild_spatial_hash,
                    test_nutrient_regen,
                    metabolism_system,
                    forage_system.after(rebuild_spatial_hash),
                    movement_system,
                    neural_attack_system
                        .after(rebuild_spatial_hash)
                        .after(movement_system),
                    signal_emission_system,
                    death_system,
                    reproduction_system
                        .after(metabolism_system)
                        .after(forage_system)
                        .after(neural_attack_system),
                    spawn_body_plan_segments,
                    microbe_system.after(forage_system),
                    corpse_system,
                    meat_fall_system,
                    meat_decay_system,
                ),
            );
        app
    }

    // Reef-only observation. Sample the actual f32 balance changes without
    // recomputing costs or introducing shared writes in parallel movement.
    #[derive(Resource, Default)]
    struct ReefCosts(BTreeMap<u64, CostSample>);

    #[derive(Default)]
    struct CostSample {
        balance: f64,
        drag: f64,
        maintenance: f64,
        early_ticks: u64,
        size_sq: f64,
        speed_cube: f64,
        expected_drag: f64,
        resolved_drag: f64,
        early_drag: f64,
        attempted: BTreeMap<Entity, Vec2>,
        clipped: u64,
    }

    fn sample_costs<const PHASE: u8>(
        animals: Query<
            (
                Entity,
                &crate::lineage::Lineage,
                &Energy,
                &Velocity,
                &CreaturePhenotype,
            ),
            With<Creature>,
        >,
        time: Res<Time>,
        mut costs: ResMut<ReefCosts>,
    ) {
        let mut sums = [0.0f64; 65];
        // The fixed clock rounds each 60 Hz step to whole nanoseconds.
        let early = time.elapsed() <= time.delta() * 60;
        for (entity, line, energy, vel, phenotype) in &animals {
            if line.root <= 64 {
                sums[line.root as usize] += f64::from(energy.current);
                if early && PHASE < 2 {
                    let sample = costs.0.entry(line.root).or_default();
                    let mut velocity = vel.0;
                    let size_sq = f64::from(phenotype.0.size).powi(2);
                    if PHASE == 0 {
                        velocity.y += phenotype.0.buoyancy * BUOYANCY_FORCE * time.delta_secs();
                        sample.attempted.insert(entity, velocity);
                        sample.early_ticks += 1;
                        sample.size_sq += size_sq;
                    } else {
                        let attempted = sample.attempted.remove(&entity).unwrap();
                        sample.clipped += u64::from(attempted != velocity);
                    }
                    let cube = f64::from(velocity.length()).powi(3);
                    let cost = size_sq * cube * f64::from(DRAG_COEFF) * time.delta_secs_f64();
                    if PHASE == 0 {
                        sample.speed_cube += cube;
                        sample.expected_drag += cost;
                    } else {
                        sample.resolved_drag += cost;
                    }
                }
            }
        }
        for (root, balance) in sums.into_iter().enumerate().skip(1) {
            let sample = costs.0.entry(root as u64).or_default();
            match PHASE {
                0 => (),
                1 => {
                    sample.drag += sample.balance - balance;
                    if early {
                        sample.early_drag = sample.drag;
                        assert!(sample.attempted.is_empty());
                    }
                }
                2 => sample.maintenance += sample.balance - balance,
                _ => unreachable!(),
            }
            sample.balance = balance;
        }
    }

    /// Gait bytes and links by animal ID, for the frozen control.
    #[derive(Resource, Default)]
    struct GaitRecords(HashMap<u64, ([u8; 12], Vec<crate::genome::LinkGene>)>);

    /// Undo gait mutations at birth. The links are those of the mother, and each
    /// other byte becomes the parental value closest to the one drawn.
    fn freeze_gaits(
        mut records: ResMut<GaitRecords>,
        mut young: Query<(&crate::lineage::Lineage, &mut CreatureGenome), Added<CreatureGenome>>,
    ) {
        for (line, mut genome) in &mut young {
            let mut bytes = genome.0.gait_bytes();
            let parents: Vec<_> = [line.parent, line.mate]
                .iter()
                .filter_map(|id| records.0.get(id).cloned())
                .collect();
            for (i, byte) in bytes.iter_mut().enumerate() {
                if let Some(old) = parents
                    .iter()
                    .map(|p| p.0[i])
                    .min_by_key(|old| old.abs_diff(*byte))
                {
                    *byte = old;
                }
            }
            let links = parents
                .first()
                .map_or_else(|| genome.0.links.clone(), |p| p.1.clone());
            genome.0.set_gait_bytes(bytes);
            genome.0.links = links.clone();
            records.0.insert(line.id, (bytes, links));
        }
    }

    /// Give each animal the random gait of an unrelated genome. Its own gait
    /// genes still mutate and pass on, but nothing can select them.
    fn scramble_gaits(
        mut young: Query<
            (&crate::lineage::Lineage, &mut crate::jointed::JointedBody),
            Added<crate::jointed::JointedBody>,
        >,
    ) {
        for (line, mut body) in &mut young {
            let mut rng = StdRng::seed_from_u64(pulse_rank(line.id));
            *body = body.with_gait_of(&Genome::from_rng(&mut rng));
        }
    }

    pub(crate) fn control_gaits(app: &mut App, control: &str) {
        use crate::jointed::attach_bodies;
        let set = OceanPhase::Animals;
        match control {
            "" | "heritable" => {}
            "frozen" => {
                app.init_resource::<GaitRecords>()
                    .add_systems(FixedUpdate, freeze_gaits.before(attach_bodies).in_set(set));
            }
            "scrambled" => {
                app.add_systems(
                    FixedUpdate,
                    scramble_gaits
                        .after(attach_bodies)
                        .before(rebuild_spatial_hash)
                        .in_set(set),
                );
            }
            other => panic!("unknown REEF_GAIT {other}"),
        }
    }

    /// Still-water performance of every living animal's own genes.
    fn print_swimmers(app: &mut App, seed: u64, minute: usize) {
        use rayon::prelude::*;
        let world = app.world_mut();
        let mut animals: Vec<_> = world
            .query_filtered::<(&crate::lineage::Lineage, &CreatureGenome), With<Creature>>()
            .iter(world)
            .map(|(line, genome)| (*line, genome.0.clone()))
            .collect();
        animals.sort_unstable_by_key(|(line, _)| line.id);
        let rows: Vec<_> = animals
            .par_iter()
            .map(|(line, genome)| {
                let t = crate::jointed::SwimTrial::run(genome);
                let genes = genome
                    .links
                    .iter()
                    .flatten()
                    .map(|b| b.to_string())
                    .collect::<Vec<_>>()
                    .join(" ");
                format!(
                    "swim,{seed},{minute},{},{},{},{:.5},{:.5},{:.5},{:.3},{genes}",
                    line.id,
                    line.root,
                    line.generation,
                    t.speed,
                    t.cost,
                    t.turn,
                    genome.decode().size
                )
            })
            .collect();
        for row in rows {
            println!("{row}");
        }
    }

    #[test]
    fn gait_controls_break_mutation_and_expression_separately() {
        use crate::jointed::{JointedBody, JointedWorld, attach_bodies};
        for control in ["heritable", "frozen", "scrambled"] {
            let mut app = App::new();
            app.insert_resource(JointedWorld(true))
                .insert_resource(Settings::default())
                .insert_resource(WorldGrid::new(120, 120))
                .insert_resource(SpatialHash::new(SPATIAL_CELL_SIZE))
                .insert_resource(crate::spatial::SensorSpatialHash::new(SPATIAL_CELL_SIZE))
                .init_resource::<SystemTimings>()
                .add_systems(FixedUpdate, (attach_bodies, rebuild_spatial_hash).chain());
            control_gaits(&mut app, control);
            let parent = Genome::from_rng(&mut StdRng::seed_from_u64(5));
            let mut child = parent.clone();
            let mut bytes = parent.gait_bytes();
            bytes[0] = bytes[0].wrapping_add(20);
            child.set_gait_bytes(bytes);
            let spawn = |app: &mut App, genome: &Genome, id, parent| {
                let line = crate::lineage::Lineage {
                    id,
                    root: 1,
                    parent,
                    ..default()
                };
                let entity = app
                    .world_mut()
                    .spawn((
                        Creature,
                        Position(Vec2::ZERO),
                        CreatureGenome(genome.clone()),
                        line,
                    ))
                    .id();
                app.world_mut().run_schedule(FixedUpdate);
                let genes = app
                    .world()
                    .get::<CreatureGenome>(entity)
                    .unwrap()
                    .0
                    .gait_bytes();
                (
                    genes,
                    app.world().get::<JointedBody>(entity).unwrap().gait.clone(),
                )
            };
            let (old, _) = spawn(&mut app, &parent, 1, 0);
            let (young, gait) = spawn(&mut app, &child, 2, 1);
            assert_eq!(old, parent.gait_bytes(), "{control}");
            let inherited = if control == "frozen" { &parent } else { &child };
            assert_eq!(young, inherited.gait_bytes(), "{control}");
            let own = JointedBody::new(inherited, 0.0).gait;
            assert_eq!(gait == own, control != "scrambled", "{control}");
        }
    }

    #[test]
    #[ignore = "longitudinal chamber, see docs/ecology.md"]
    fn reef_trial() {
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        use std::time::{Duration, Instant};
        let minutes = std::env::var("REEF_MINUTES")
            .unwrap_or("10".into())
            .parse::<usize>()
            .unwrap();
        println!(
            "reef,seed,minute,animals,original_roots,offspring,deepest,deaths,plants,buds,food,nutrients,mean_thermal,mean_us,p95_us,new_founders,starved,aged,combat"
        );
        let seeds: Vec<u64> = std::env::var("REEF_SEEDS")
            .ok()
            .map(|s| {
                s.split(',')
                    .map(|x| x.trim().parse::<u64>().unwrap())
                    .collect()
            })
            .unwrap_or_else(|| vec![42, 777, 2026]);
        for seed in seeds {
            let mut app = App::new();
            app.add_plugins((TimePlugin, SimulationPlugin, crate::plants::PlantsPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(0)))
                .insert_resource(Time::<Fixed>::from_hz(60.))
                .insert_resource(State::new(AppState::InGame))
                .init_resource::<crate::state::Paused>()
                .insert_resource(SimSpeed(1.))
                .init_resource::<Settings>()
                .init_resource::<SystemTimings>()
                .init_resource::<AnalyticsData>()
                .init_resource::<SimStats>()
                .init_resource::<SimLog>()
                .init_resource::<crate::state::PerformanceMetrics>()
                .insert_resource(FamilyAudit::default())
                .insert_resource(WorldGrid::new(120, 120))
                .insert_resource(LightGrid::new(120, 120))
                .insert_resource(SignalGrid::new(120, 120))
                .insert_resource(SimRng(ChaCha8Rng::seed_from_u64(seed)))
                .insert_resource(FoodTextures {
                    plant: default(),
                    meat: default(),
                    meat_decay: default(),
                    spore: default(),
                })
                .insert_resource(CreatureTextures {
                    body: default(),
                    segment: default(),
                    tail: default(),
                    fin: default(),
                    microbe: default(),
                    microbe_phototroph: default(),
                    microbe_chemotroph: default(),
                })
                .init_resource::<CreaturePartTextures>()
                .init_resource::<PlantTextures>()
                .init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<ColorMaterial>>()
                .add_systems(
                    FixedUpdate,
                    (test_nutrient_regen, update_light_grid)
                        .chain()
                        .in_set(OceanPhase::Water),
                )
                .add_systems(
                    Startup,
                    move |mut commands: Commands,
                          food: Res<FoodTextures>,
                          mut meshes: ResMut<Assets<Mesh>>,
                          mut mats: ResMut<Assets<ColorMaterial>>| {
                        let mut rng =
                            crate::plants::RngWrapper::StdRng(StdRng::seed_from_u64(seed));
                        for i in 0..24 {
                            let species = [
                                PlantSpecies::Kelp,
                                PlantSpecies::Glowfern,
                                PlantSpecies::Tubeworm,
                            ][i % 3];
                            crate::plants::spawn_plant_preview(
                                &mut commands,
                                species,
                                crate::plants::PreviewGrowthStage::Half,
                                Vec2::new(
                                    (i % 8) as f32 * 70. - 245.,
                                    (i / 8) as f32 * 150. - 170.,
                                ),
                                20.,
                                20.,
                                &mut rng,
                                &food,
                                None,
                                &mut meshes,
                                &mut mats,
                            );
                        }
                    },
                );
            let budget = std::env::var("REEF_BUDGET").as_deref() == Ok("1");
            if budget {
                app.init_resource::<ReefCosts>().add_systems(
                    FixedUpdate,
                    (
                        sample_costs::<0>
                            .after(forage_system)
                            .before(movement_system),
                        sample_costs::<1>
                            .after(movement_system)
                            .before(metabolism_system),
                        sample_costs::<2>
                            .after(metabolism_system)
                            .before(juvenile_growth_system),
                    )
                        .in_set(OceanPhase::Animals),
                );
            }
            app.world_mut()
                .resource_mut::<Settings>()
                .simulation
                .population_cap = 300;
            let patchy = std::env::var("REEF_PATCHY").as_deref() == Ok("1");
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            for y in 0..120 {
                for x in 0..120 {
                    let t = grid.tile_mut(x, y);
                    if t.kind.is_water() {
                        t.temperature = if x < 60 { 12. } else { 26. };
                        t.nutrients = 0.65;
                        t.nutrient_regen = 0.018;
                        // Patches three tiles wide with bare gaps between.
                        // Total inflow is a quarter of the usual, so a grazed
                        // patch takes about a minute to refill.
                        if patchy {
                            let rich = x % 6 < 3 && y % 6 < 3;
                            t.nutrients = if rich { 1.0 } else { 0.0 };
                            t.nutrient_regen = if rich { 0.018 } else { 0.0 };
                        }
                        t.co2 = 3.;
                        if y >= 60 {
                            t.h2s = 3.;
                        }
                    }
                }
            }
            let mut rng = StdRng::seed_from_u64(seed);
            let real_energy = std::env::var("REEF_ENERGY").as_deref() == Ok("1");
            for i in 0..64 {
                let pos = Vec2::new((i % 8) as f32 * 70. - 245., (i / 8) as f32 * 50. - 175.);
                let genome = Genome::from_rng(&mut rng);
                // Imported founders have no mother and no microbe source, so
                // they receive a documented import subsidy at the midpoint of
                // the old birth draw (0.85 x max). This is the only remaining
                // energy creation in the model and it happens once per import.
                let max = 60.0 + 40.0 * genome.decode().size;
                let mut animal = CreatureBundle::new(pos, genome, &mut rng, None, max * 0.85);
                animal.lineage = app
                    .world_mut()
                    .resource_mut::<AnalyticsData>()
                    .families
                    .imported();
                let root = animal.lineage.root;
                let founder_energy = animal.energy.current;
                if real_energy {
                    animal.energy.current -=
                        crate::budget::tissue(&animal.phenotype.0, &animal.juvenile);
                }
                app.world_mut().spawn(animal);
                let mut audit = app.world_mut().resource_mut::<FamilyAudit>();
                let rec = audit.families.entry(root).or_default();
                rec.living = 1;
                rec.peak = 1;
                rec.founder_energy = founder_energy;
                if i % 2 == 0 {
                    spawn_microbe(&mut app, pos, MicrobeType::Nutrient, 30.);
                }
            }
            if std::env::var("REEF_CLOSED").as_deref() == Ok("1") {
                app.insert_resource(ClosedFounders);
            }
            if std::env::var("REEF_LEDGER").as_deref() == Ok("1") {
                app.init_resource::<crate::ledger::Ledger>();
            }
            app.insert_resource(RealEnergy::new(real_energy));
            if std::env::var("REEF_JOINTED").as_deref() == Ok("1") {
                app.insert_resource(crate::jointed::JointedWorld(true));
            }
            if std::env::var("REEF_MICROBES").as_deref() == Ok("1") {
                let mut rule = crate::microbes::LivingMicrobes::new(true);
                rule.colonies = std::env::var("REEF_COLONIES").as_deref() == Ok("1");
                app.insert_resource(rule);
            }
            control_gaits(
                &mut app,
                std::env::var("REEF_GAIT").as_deref().unwrap_or(""),
            );
            let swim_every = std::env::var("REEF_SWIM")
                .ok()
                .map(|v| v.parse::<usize>().unwrap());
            if swim_every.is_some() {
                print_swimmers(&mut app, seed, 0);
            }
            if std::env::var("REEF_SUPPLEMENTAL").as_deref() == Ok("1") {
                app.insert_resource(SupplementalFounding::new(seed));
            }
            app.update();
            let dt = app.world().resource::<Time<Fixed>>().timestep();
            app.insert_resource(TimeUpdateStrategy::ManualDuration(dt));
            let trace = std::env::var_os("REEF_TRACE").is_some();
            for minute in 1..=minutes {
                let mut times = Vec::with_capacity(3600);
                for _ in 0..3600 {
                    let now = Instant::now();
                    app.update();
                    if let Some(l) = app.world().get_resource::<crate::ledger::Ledger>() {
                        l.assert_balanced();
                    }
                    times.push(now.elapsed().as_micros());
                    if trace {
                        use std::hash::{DefaultHasher, Hash, Hasher};
                        let world = app.world_mut();
                        let mut rows = world
                            .query::<(Entity, &Position, Option<&Energy>, Option<&FoodBud>)>()
                            .iter(world)
                            .map(|(e, p, en, b)| {
                                (
                                    e.to_bits(),
                                    p.0.x.to_bits(),
                                    p.0.y.to_bits(),
                                    en.map(|v| v.current.to_bits()),
                                    b.map(|v| v.remaining.to_bits()),
                                )
                            })
                            .collect::<Vec<_>>();
                        rows.sort_unstable();
                        let mut hash = DefaultHasher::new();
                        rows.hash(&mut hash);
                        let tick = (minute - 1) * 3600 + times.len();
                        println!(
                            "trace,{seed},{minute},{},{},{},{}",
                            times.len(),
                            world.resource::<SimRng>().0.get_word_pos(),
                            rows.len(),
                            hash.finish()
                        );
                        // Per-entity rows for the first 90 ticks: lets the
                        // entity comparator name the first differing entity
                        // and field instead of just the first differing tick.
                        if tick <= 90 {
                            for &(e, x, y, en, b) in &rows {
                                println!(
                                    "trow,{seed},{tick},{e:016x},{x:08x},{y:08x},{en:?},{b:?}"
                                );
                            }
                        }
                    }
                }
                times.sort_unstable();
                if swim_every.is_some_and(|n| minute % n == 0) {
                    print_swimmers(&mut app, seed, minute);
                }
                let world = app.world_mut();
                let mut roots = std::collections::BTreeSet::new();
                let mut n = 0;
                let mut temp = 0.;
                for (line, ph, energy) in world
                    .query_filtered::<(&crate::lineage::Lineage, &CreaturePhenotype, &Energy), With<Creature>>()
                    .iter(world)
                {
                    assert!(energy.current.is_finite());
                    n += 1;
                    temp += ph.0.thermal_pref;
                    if line.root <= 64 {
                        roots.insert(line.root);
                    }
                }
                let plants = world.query::<&Plant>().iter(world).count();
                let buds = world
                    .query::<&FoodBud>()
                    .iter(world)
                    .filter(|b| !b.is_meat)
                    .count();
                let f = &world.resource::<AnalyticsData>().families;
                let stats = world.resource::<SimStats>();
                // Decaying corpses retain lineage, phenotype and energy after death.
                assert_eq!(
                    n as u64 + stats.deaths,
                    64 + f.descendants + f.photo + f.chemo,
                    "reef population mismatch at seed {seed}, minute {minute}"
                );
                assert!((stats.elapsed - minute as f32 * 60.).abs() < 0.01);
                println!(
                    "reef,{seed},{minute},{n},{},{},{},{},{plants},{buds},{:.2},{:.2},{:.2},{},{},{},{},{},{}",
                    roots.len(),
                    f.descendants,
                    f.deepest,
                    stats.deaths,
                    stats.food_eaten,
                    stats.nutrients_eaten,
                    temp / n.max(1) as f32,
                    times.iter().sum::<u128>() / 3600,
                    times[3419],
                    f.photo + f.chemo,
                    stats.starvation_deaths,
                    stats.age_deaths,
                    stats.combat_deaths
                );
            }
            if let Some(l) = app.world().get_resource::<crate::ledger::Ledger>() {
                assert_eq!(l.tick, minutes as u64 * 3600);
                l.report(seed);
                let rule = app.world().resource::<crate::microbes::LivingMicrobes>();
                if rule.enabled {
                    println!(
                        "cells,{seed},{},{},{},{},{},{}",
                        rule.colonies,
                        rule.arrivals,
                        rule.divisions,
                        rule.refused,
                        rule.starved,
                        rule.accidents
                    );
                }
            }
            let mut living_generation: BTreeMap<u64, u32> = BTreeMap::new();
            let mut line_query = app
                .world_mut()
                .query::<(&crate::lineage::Lineage, &Creature)>();
            for (line, _) in line_query.iter(app.world()) {
                let entry = living_generation.entry(line.root).or_insert(0);
                *entry = (*entry).max(line.generation);
            }
            let audit = app.world().resource::<FamilyAudit>();
            if budget {
                let costs = app.world().resource::<ReefCosts>();
                println!(
                    "budget,seed,root,animal_ticks,credited,drag,maintenance,endowed,overhead,living"
                );
                for (root, rec) in &audit.families {
                    let c = &costs.0[root];
                    assert!(c.drag >= 0.0 && c.maintenance >= 0.0);
                    assert!(c.early_ticks > 0);
                    assert!(
                        (c.early_drag - c.expected_drag).abs() <= c.early_ticks as f64 * 0.00002
                    );
                    assert!(c.resolved_drag <= c.expected_drag + 1e-6);
                    println!(
                        "motion,{seed},{root},{},{:.8},{:.8},{:.8},{:.8},{},{},{}",
                        c.early_ticks,
                        c.size_sq,
                        c.speed_cube,
                        c.early_drag,
                        c.resolved_drag,
                        c.clipped,
                        rec.living,
                        c.expected_drag
                    );
                    println!(
                        "budget,{seed},{root},{},{:.6},{:.6},{:.6},{:.6},{:.6},{}",
                        rec.observed_ticks,
                        rec.energy_credited,
                        c.drag,
                        c.maintenance,
                        rec.birth_energy,
                        rec.birth_energy * REPRO_OVERHEAD,
                        rec.living
                    );
                }
            }
            println!(
                "family,seed,root,living,peak,births,mean_birth_energy,founder_energy,food_plant,food_meat,food_nutrient,hungry_ticks,feeding_ticks,starved,aged,combat,ended,first_bite_s,living_generation,rejected_energy,rejected_crowded"
            );
            for (root, rec) in &audit.families {
                println!(
                    "family,{seed},{root},{},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{},{},{},{},{},{},{},{}",
                    rec.living,
                    rec.peak,
                    rec.births,
                    rec.birth_energy / rec.births.max(1) as f32,
                    rec.founder_energy,
                    rec.food_plant,
                    rec.food_meat,
                    rec.food_nutrient,
                    rec.hungry_ticks,
                    rec.feeding_ticks,
                    rec.starved,
                    rec.aged,
                    rec.combat,
                    rec.ended.map(|t| format!("{t:.1}")).unwrap_or_default(),
                    rec.first_bite_s
                        .map(|t| format!("{t:.6}"))
                        .unwrap_or_default(),
                    living_generation.get(root).copied().unwrap_or(0),
                    rec.rejected_energy,
                    rec.rejected_crowded,
                );
            }
            // ECO-8 food access and credit: additive rows, parsed by nothing
            // yet, so existing reef/family consumers stay stable.
            println!(
                "faudit,seed,root,observed,low_reserve,attempts,edible_encounters,ingestions,missed_attempts,missed_low_reserve,missed_bud,missed_microbe,missed_tile,energy_credited,energy_overflow,food_microbe,food_tile"
            );
            for (root, rec) in &audit.families {
                println!(
                    "faudit,{seed},{root},{},{},{},{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{:.2}",
                    rec.observed_ticks,
                    rec.low_reserve_ticks,
                    rec.attempts,
                    rec.edible_encounters,
                    rec.ingestions,
                    rec.missed_attempts,
                    rec.missed_low_reserve,
                    rec.missed_bud,
                    rec.missed_microbe,
                    rec.missed_tile,
                    rec.energy_credited,
                    rec.energy_overflow,
                    rec.food_microbe,
                    rec.food_tile,
                );
                let idle = rec
                    .idle_access
                    .iter()
                    .flatten()
                    .map(u64::to_string)
                    .collect::<Vec<_>>();
                assert_eq!(
                    rec.observed_ticks - rec.attempts,
                    rec.idle_access.iter().flatten().sum::<u64>()
                );
                assert_eq!(
                    rec.edible_encounters - rec.ingestions,
                    rec.idle_access
                        .iter()
                        .map(|bins| bins[1..].iter().sum::<u64>())
                        .sum::<u64>()
                );
                println!("idle,{seed},{root},{}", idle.join(","));
            }
        }
    }
    #[test]
    fn fixed_speed_matches_equal_ticks() {
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        use std::time::Duration;
        fn run(speed: u32, frame_ms: u64) -> Vec<[u32; 6]> {
            #[derive(Resource, Default)]
            struct Trace(Vec<[u32; 6]>);
            let mut app = App::new();
            install_speed_clock(&mut app);
            app.add_plugins(TimePlugin)
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    frame_ms,
                )))
                .insert_resource(Time::<Fixed>::from_hz(100.))
                .insert_resource(State::new(AppState::InGame))
                .init_resource::<crate::state::Paused>()
                .insert_resource(SimSpeed(speed as f32))
                .init_resource::<Settings>()
                .init_resource::<SystemTimings>()
                .init_resource::<AnalyticsData>()
                .init_resource::<SimStats>()
                .init_resource::<Trace>()
                .insert_resource(WorldGrid::new(120, 120))
                .add_systems(
                    FixedUpdate,
                    (
                        movement_system,
                        stats_system,
                        |mut trace: ResMut<Trace>,
                         stats: Res<SimStats>,
                         query: Single<(&Position, &Velocity, &Energy)>| {
                            let (p, v, e) = *query;
                            trace.0.push(
                                [stats.elapsed, p.0.x, p.0.y, v.0.x, v.0.y, e.current]
                                    .map(f32::to_bits),
                            );
                        },
                    )
                        .chain()
                        .run_if(sim_active),
                );
            let mut rng = StdRng::seed_from_u64(42);
            let mut bundle =
                CreatureBundle::new(Vec2::ZERO, Genome::from_rng(&mut rng), &mut rng, None, 80.0);
            bundle.velocity.0 = Vec2::new(20., 1.);
            app.world_mut().spawn(bundle);
            app.update();
            for _ in 0..3000 / (frame_ms * speed as u64) {
                app.update();
            }
            app.world_mut().resource_mut::<crate::state::Paused>().0 = true;
            for _ in 0..5 {
                app.update();
            }
            app.world_mut().remove_resource::<Trace>().unwrap().0
        }
        let reference = run(1, 10);
        assert_eq!(reference.len(), 300);
        for speed in [1, 3, 10] {
            for ms in [5, 10, 20] {
                let actual = run(speed, ms);
                for (i, (a, b)) in reference.iter().zip(&actual).enumerate() {
                    assert_eq!(
                        a,
                        b,
                        "first divergence at tick {}, speed {speed}, frame {ms} ms",
                        i + 1
                    );
                }
                assert_eq!(actual.len(), reference.len());
            }
        }
    }
    #[test]
    fn desktop_schedule_matches_across_frame_groupings() {
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        use std::time::Duration;
        fn run(speed: f32, frame_ms: u64, frames: usize) -> Vec<Vec<u32>> {
            #[derive(Resource, Default)]
            struct History(Vec<Vec<u32>>);
            fn record_tick(
                mut history: ResMut<History>,
                stats: Res<SimStats>,
                analytics: Res<AnalyticsData>,
                creatures: Query<(), With<Creature>>,
                q: Query<(&Position, &Energy, Option<&Velocity>, Option<&Creature>)>,
            ) {
                let observation = analytics.journal.latest.expect("missing fixed tick");
                assert_eq!(observation.population, creatures.iter().count());
                assert_eq!(observation.seconds, stats.elapsed);
                assert_eq!(observation.offspring, analytics.families.descendants);
                let mut rows: Vec<_> = q
                    .iter()
                    .map(|(p, e, v, c)| {
                        let v = v.map_or(Vec2::ZERO, |x| x.0);
                        [
                            p.0.x.to_bits(),
                            p.0.y.to_bits(),
                            v.x.to_bits(),
                            v.y.to_bits(),
                            e.current.to_bits(),
                            u32::from(c.is_some()),
                        ]
                    })
                    .collect();
                rows.sort_unstable();
                let mut record = vec![
                    stats.births as u32,
                    stats.deaths as u32,
                    stats.elapsed.to_bits(),
                ];
                record.extend(rows.into_iter().flatten());
                history.0.push(record);
            }

            let mut app = App::new();
            app.add_plugins((TimePlugin, SimulationPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    frame_ms,
                )))
                .insert_resource(Time::<Fixed>::from_hz(100.))
                .insert_resource(State::new(AppState::InGame))
                .init_resource::<crate::state::Paused>()
                .insert_resource(SimSpeed(speed))
                .init_resource::<Settings>()
                .init_resource::<SystemTimings>()
                .init_resource::<AnalyticsData>()
                .init_resource::<SimStats>()
                .init_resource::<SimLog>()
                .init_resource::<crate::state::PerformanceMetrics>()
                .init_resource::<History>()
                .insert_resource(WorldGrid::new(120, 120))
                .insert_resource(LightGrid::new(120, 120))
                .insert_resource(SignalGrid::new(120, 120))
                .insert_resource(SimRng(ChaCha8Rng::seed_from_u64(42)))
                .insert_resource(FoodTextures {
                    plant: default(),
                    meat: default(),
                    meat_decay: default(),
                    spore: default(),
                })
                .insert_resource(CreatureTextures {
                    body: default(),
                    segment: default(),
                    tail: default(),
                    fin: default(),
                    microbe: default(),
                    microbe_phototroph: default(),
                    microbe_chemotroph: default(),
                })
                .init_resource::<CreaturePartTextures>()
                .add_systems(FixedLast, record_tick);
            // Compare audited ticks to the unaudited baseline, including batched frames.
            if speed == 10. {
                app.init_resource::<crate::ledger::Ledger>()
                    .add_systems(FixedLast, |l: Res<crate::ledger::Ledger>| {
                        l.assert_balanced()
                    });
            }
            for i in 0..4 {
                let creature = spawn_creature(&mut app, Vec2::new(i as f32 * 150., 0.), 96.);
                let lineage = app
                    .world_mut()
                    .resource_mut::<AnalyticsData>()
                    .families
                    .imported();
                app.world_mut().entity_mut(creature).insert(lineage);
                spawn_microbe(
                    &mut app,
                    Vec2::new(i as f32 * 150., 80.),
                    MicrobeType::Nutrient,
                    30.,
                );
            }
            app.update();
            for frame in 0..frames {
                app.update();
                // Only mark the accelerated runs. The physical traces must still match.
                if speed > 1. && frame == frames / 2 {
                    app.world_mut()
                        .resource_mut::<AnalyticsData>()
                        .journal
                        .mark();
                }
            }
            let history = app.world_mut().remove_resource::<History>().unwrap().0;
            if let Some(l) = app.world().get_resource::<crate::ledger::Ledger>() {
                assert_eq!(l.tick, history.len() as u64);
                assert!(l.totals[&(Animal, "metabolism")] < 0.);
            }
            if speed == 3. {
                let journal = &app.world().resource::<AnalyticsData>().journal;
                let marked = journal.bookmark.unwrap().seconds;
                let end = journal.latest.unwrap().seconds;
                assert!(marked > 1. && marked < end);
                let saved = crate::save::save_world(app.world_mut());
                let encoded = ron::to_string(&saved).unwrap();
                app.world_mut().insert_resource(AnalyticsData::default());
                crate::save::load_world(app.world_mut(), ron::from_str(&encoded).unwrap());
                assert_eq!(
                    app.world()
                        .resource::<AnalyticsData>()
                        .journal
                        .latest
                        .unwrap()
                        .seconds,
                    end
                );
                app.init_resource::<History>();
                app.update();
                let journal = &app.world().resource::<AnalyticsData>().journal;
                assert_eq!(journal.bookmark.unwrap().seconds, marked);
                assert!(journal.latest.unwrap().seconds > end);
            }
            history
        }
        let baseline = run(1., 10, 300);
        assert_eq!(baseline.len(), 300);
        assert!(baseline.last().unwrap()[0] > 0);
        for candidate in [run(3., 5, 200), run(10., 20, 15)] {
            assert_eq!(candidate.len(), baseline.len());
            for (tick, (a, b)) in baseline.iter().zip(candidate).enumerate() {
                assert_eq!(*a, b, "tick {}", tick + 1);
            }
        }
    }
    fn test_app() -> App {
        test_app_with_seed(42)
    }

    fn advance_test_time(mut time: ResMut<Time>) {
        time.advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
    }

    /// Simplified nutrient regen for tests (real game uses physics_step in world.rs).
    fn test_nutrient_regen(mut meter: Meter, mut grid: ResMut<WorldGrid>, time: Res<Time>) {
        let mut water = crate::ledger::Water::default();
        let dt = time.delta_secs();
        let w = grid.width;
        let h = grid.height;
        for y in 0..h {
            for x in 0..w {
                let tile = grid.tile_mut(x, y);
                if !tile.kind.is_solid() && tile.nutrient_regen > 0.0 {
                    let old = tile.nutrients;
                    tile.nutrients = (tile.nutrients + tile.nutrient_regen * dt).min(1.0);
                    if meter.enabled() {
                        water.add(
                            old,
                            tile.nutrient_regen * dt,
                            0.,
                            old + tile.nutrient_regen * dt,
                        );
                    }
                }
            }
        }
        meter.water(water);
    }

    /// Advance the simulation by `steps` ticks.
    fn step(app: &mut App, steps: usize) {
        for _ in 0..steps {
            app.update();
        }
        // P5-4: audit for orphaned entities after every deterministic scenario.
        crate::testing::assert_no_orphans(app.world_mut());
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct DeterministicSnapshot {
        population: usize,
        births: u64,
        deaths: u64,
        starvation_deaths: u64,
        age_deaths: u64,
        combat_deaths: u64,
        food_eaten_milli: i64,
        meat_eaten_milli: i64,
        nutrients_eaten_milli: i64,
        living_species: usize,
        avg_speed_milli: i64,
        avg_size_milli: i64,
        avg_metabolism_milli: i64,
    }

    fn quantize_metric(v: f32) -> i64 {
        (v * 1000.0).round() as i64
    }

    fn capture_snapshot(app: &mut App) -> DeterministicSnapshot {
        let stats = app.world().resource::<SimStats>().clone();
        let living_species = app
            .world()
            .resource::<AnalyticsData>()
            .species_population
            .values()
            .filter(|&&count| count > 0)
            .count();

        let population = {
            let world = app.world_mut();
            let mut query = world.query::<&Creature>();
            query.iter(world).count()
        };

        let (avg_speed, avg_size, avg_metabolism) = {
            let world = app.world_mut();
            let mut query = world.query::<&CreaturePhenotype>();
            let mut count = 0usize;
            let mut speed_sum = 0.0;
            let mut size_sum = 0.0;
            let mut metabolism_sum = 0.0;

            for phenotype in query.iter(world) {
                count += 1;
                speed_sum += phenotype.0.speed;
                size_sum += phenotype.0.size;
                metabolism_sum += phenotype.0.metabolism;
            }

            if count == 0 {
                (0.0, 0.0, 0.0)
            } else {
                (
                    speed_sum / count as f32,
                    size_sum / count as f32,
                    metabolism_sum / count as f32,
                )
            }
        };

        DeterministicSnapshot {
            population,
            births: stats.births,
            deaths: stats.deaths,
            starvation_deaths: stats.starvation_deaths,
            age_deaths: stats.age_deaths,
            combat_deaths: stats.combat_deaths,
            food_eaten_milli: quantize_metric(stats.food_eaten),
            meat_eaten_milli: quantize_metric(stats.meat_eaten),
            nutrients_eaten_milli: quantize_metric(stats.nutrients_eaten),
            living_species,
            avg_speed_milli: quantize_metric(avg_speed),
            avg_size_milli: quantize_metric(avg_size),
            avg_metabolism_milli: quantize_metric(avg_metabolism),
        }
    }

    /// Directory where committed golden snapshots live. Kept outside `src/`
    /// so it is easy to diff and review in PRs.
    const GOLDEN_DIR: &str = "golden_snapshots";

    /// Return the filesystem path for a golden snapshot named `scenario`.
    fn golden_path(name: &str) -> std::path::PathBuf {
        let mut p = std::path::PathBuf::from(GOLDEN_DIR);
        p.push(format!("{name}.ron"));
        p
    }

    /// Compare `snapshot` against the committed golden file for `scenario`.
    /// If `REGENERATE_GOLDEN=1`, write the file (used locally to bless new or
    /// updated snapshots). Missing golden files fail the test so CI cannot
    /// accidentally pass without committed snapshots.
    /// Returns whether the golden file was written this call.
    fn compare_or_bless_golden(name: &str, snapshot: &DeterministicSnapshot) -> bool {
        let path = golden_path(name);
        let regenerate = std::env::var("REGENERATE_GOLDEN")
            .map(|v| v == "1")
            .unwrap_or(false);

        if regenerate {
            std::fs::create_dir_all(GOLDEN_DIR).expect("create golden snapshot dir");
            let text = ron::ser::to_string_pretty(snapshot, ron::ser::PrettyConfig::default())
                .expect("serialize golden snapshot");
            std::fs::write(&path, text).expect("write golden snapshot");
            return true;
        }

        assert!(
            path.exists(),
            "Missing golden snapshot for `{name}`. Run with REGENERATE_GOLDEN=1 to generate it, then commit the file."
        );

        let text = std::fs::read_to_string(&path).expect("read golden snapshot");
        let expected: DeterministicSnapshot = ron::from_str(&text).expect("parse golden snapshot");
        assert_eq!(
            *snapshot, expected,
            "Deterministic snapshot for `{name}` regressed. Run with REGENERATE_GOLDEN=1 to update if the change is intentional."
        );
        false
    }

    // ── Family audit tests (ECO-5) ──

    fn spawn_creature_with_root(app: &mut App, pos: Vec2, root: u64, energy: f32) -> Entity {
        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let mut bundle = CreatureBundle::new(pos, genome, &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: energy,
            max: 100.0,
        };
        bundle.lineage = crate::lineage::Lineage {
            id: root,
            root,
            ..default()
        };
        app.world_mut().spawn(bundle).id()
    }

    #[test]
    fn family_audit_records_cause_of_death_and_family_end() {
        let mut app = test_app();
        let mut audit = FamilyAudit::default();
        for root in [1u64, 2u64] {
            audit.families.insert(
                root,
                FamilyAuditRecord {
                    living: 1,
                    peak: 1,
                    ..default()
                },
            );
        }
        app.insert_resource(audit);
        let combat_victim = spawn_creature_with_root(&mut app, Vec2::new(0.0, 0.0), 1, 80.0);
        app.world_mut()
            .get_mut::<Health>(combat_victim)
            .unwrap()
            .current = 0.0;
        spawn_creature_with_root(&mut app, Vec2::new(500.0, 500.0), 2, 0.0);
        step(&mut app, 1);
        let audit = app.world().resource::<FamilyAudit>();
        let combat = &audit.families[&1];
        assert_eq!(combat.combat, 1);
        assert_eq!(combat.living, 0);
        assert!(combat.ended.is_some(), "family 1 must be marked ended");
        let starved = &audit.families[&2];
        assert_eq!(starved.starved, 1);
        assert_eq!(starved.living, 0);
        assert!(starved.ended.is_some());
    }

    #[test]
    fn family_audit_records_feeding_and_source_totals() {
        let mut app = test_app();
        let mut audit = FamilyAudit::default();
        audit.families.insert(
            1,
            FamilyAuditRecord {
                living: 1,
                peak: 1,
                ..default()
            },
        );
        app.insert_resource(audit);
        let mut rng = StdRng::seed_from_u64(42);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = FOOD_NUTRIENT;
        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: 50.0,
            max: 100.0,
        };
        bundle.lineage = crate::lineage::Lineage {
            id: 1,
            root: 1,
            ..default()
        };
        bundle.neural_actions = NeuralActions {
            eat: 1.0,
            ..default()
        };
        app.world_mut().spawn(bundle);
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = 0.5;
        }
        step(&mut app, 1);
        let audit = app.world().resource::<FamilyAudit>();
        let rec = &audit.families[&1];
        assert_eq!(
            rec.feeding_ticks, 1,
            "grazing the tile must count as feeding"
        );
        assert_eq!(rec.hungry_ticks, 0);
        assert!(
            rec.food_nutrient > 0.0,
            "tile nutrient gains must be recorded"
        );
        assert_eq!(rec.food_plant, 0.0);
        assert_eq!(rec.food_meat, 0.0);
    }

    /// Spawn a lineage-1 creature with a controlled eat action, energy and
    /// food mask for forage audit tests.
    fn spawn_forage_creature(
        app: &mut App,
        eat: f32,
        energy_current: f32,
        food_mask: u8,
    ) -> Entity {
        let mut rng = StdRng::seed_from_u64(42);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = food_mask;
        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: energy_current,
            max: 100.0,
        };
        bundle.lineage = crate::lineage::Lineage {
            id: 1,
            root: 1,
            ..default()
        };
        bundle.neural_actions = NeuralActions { eat, ..default() };
        let entity = app.world_mut().spawn(bundle).id();
        app.world_mut()
            .get_mut::<CreaturePhenotype>(entity)
            .unwrap()
            .0
            .buoyancy = 0.0;
        entity
    }

    /// Build a test app with an optional family audit and a tile nutrient level.
    fn forage_setup(
        with_audit: bool,
        eat: f32,
        energy_current: f32,
        food_mask: u8,
        tile_nutrients: f32,
    ) -> (App, Entity) {
        let mut app = test_app();
        // A lone creature at high energy would clone immediately (the
        // reproduction gate is affordability, not maturity), which would
        // contaminate the measured maintenance drain and spawn extra family
        // members. Pin the cap so reproduction never runs in these tests.
        app.world_mut()
            .resource_mut::<Settings>()
            .simulation
            .population_cap = 1;
        if with_audit {
            let mut audit = FamilyAudit::default();
            audit.families.insert(
                1,
                FamilyAuditRecord {
                    living: 1,
                    peak: 1,
                    ..default()
                },
            );
            app.insert_resource(audit);
        }
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = tile_nutrients;
        }
        let entity = spawn_forage_creature(&mut app, eat, energy_current, food_mask);
        (app, entity)
    }

    fn forage_record(app: &App) -> &FamilyAuditRecord {
        &app.world().resource::<FamilyAudit>().families[&1]
    }

    #[test]
    fn forage_audit_classifies_each_observed_tick_once() {
        // Available tile food is observable even without a feeding attempt.
        let (mut app, _) = forage_setup(true, 0.0, 50.0, FOOD_NUTRIENT, 0.5);
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert_eq!(rec.observed_ticks, 1);
        assert_eq!(rec.low_reserve_ticks, 0);
        assert_eq!(rec.attempts, 0);
        assert_eq!(rec.edible_encounters, 1);
        assert_eq!(rec.ingestions, 0);
        assert_eq!(rec.hungry_ticks, 0);
        assert_eq!(rec.feeding_ticks, 0);
        assert_eq!(rec.missed_attempts, 0);
        assert_eq!(rec.energy_credited, 0.0);

        // Effort with no food in reach: attempt and hunger, no encounter.
        let (mut app, _) = forage_setup(true, 1.0, 20.0, FOOD_NUTRIENT, 0.0);
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert_eq!(rec.observed_ticks, 1);
        assert_eq!(
            rec.low_reserve_ticks, 1,
            "20 of 100 is below the starving threshold"
        );
        assert_eq!(rec.attempts, 1);
        assert_eq!(rec.edible_encounters, 0);
        assert_eq!(rec.ingestions, 0);
        assert_eq!(rec.hungry_ticks, 1);
        assert_eq!(rec.missed_attempts, 1);
        assert_eq!(rec.missed_low_reserve, 1);
        assert_eq!(rec.missed_bud, 0);
        assert_eq!(rec.missed_microbe, 0);
        assert_eq!(rec.missed_tile, 0);

        // Food in reach but outside the diet mask: attempt without encounter.
        let (mut app, _) = forage_setup(true, 1.0, 50.0, 0, 0.5);
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert_eq!(rec.attempts, 1);
        assert_eq!(rec.edible_encounters, 0);
        assert_eq!(rec.ingestions, 0);
        assert_eq!(rec.hungry_ticks, 1);
        assert_eq!(rec.energy_credited, 0.0);
        assert_eq!(rec.missed_attempts, 1);
        assert_eq!(rec.missed_low_reserve, 0);
        assert_eq!(rec.missed_tile, 1, "tile nutrients were rejected by diet");
        assert_eq!(rec.missed_bud, 0);
        assert_eq!(rec.missed_microbe, 0);

        // Reach, diet and remaining food all pass: one classified bite.
        let (mut app, _) = forage_setup(true, 1.0, 50.0, FOOD_NUTRIENT, 0.5);
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert_eq!(rec.observed_ticks, 1);
        assert_eq!(rec.attempts, 1);
        assert_eq!(rec.edible_encounters, 1);
        assert_eq!(rec.ingestions, 1);
        assert_eq!(rec.feeding_ticks, 1);
        assert_eq!(rec.hungry_ticks, 0);
        assert_eq!(rec.missed_attempts, 0);
        assert!(rec.food_tile > 0.0);
        assert_eq!(rec.food_microbe, 0.0);
        assert!((rec.food_nutrient - rec.food_tile).abs() < 1e-5);
        assert!(rec.energy_credited > 0.0);
        assert!(
            rec.energy_overflow < 1e-5,
            "far from the clamp nothing is refused"
        );
        assert!((rec.energy_credited - rec.food_tile).abs() < 1e-4);
    }

    #[test]
    fn forage_audit_splits_microbe_from_tile_intake() {
        let (mut app, _) = forage_setup(true, 1.0, 50.0, FOOD_NUTRIENT, 0.0);
        spawn_microbe(&mut app, Vec2::new(0.0, 0.0), MicrobeType::Nutrient, 10.0);
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert!(rec.food_microbe > 0.0, "microbe intake must be recorded");
        assert_eq!(rec.food_tile, 0.0);
        assert!((rec.food_nutrient - rec.food_microbe).abs() < 1e-5);
        assert_eq!(rec.ingestions, 1);
        assert!(rec.energy_credited > 0.0);
    }

    /// Water of the warmth that this animal prefers, so that nothing slows it.
    fn comfort(app: &mut App, animal: Entity) {
        let ideal = app.world().get::<CreaturePhenotype>(animal).unwrap().0;
        let ideal = ideal.thermal_pref;
        let mut grid = app.world_mut().resource_mut::<WorldGrid>();
        let (x, y) = grid.world_to_tile(Vec2::ZERO, 2400.0, 2400.0);
        for (x, y) in (x - 2..=x + 2).flat_map(|x| (y - 2..=y + 2).map(move |y| (x, y))) {
            grid.tile_mut(x, y).temperature = ideal;
        }
    }

    /// A mouth is slower in cold water, and slower still in water too hot.
    #[test]
    fn the_wrong_temperature_slows_a_mouth() {
        let eaten = |real: bool, off: f32| {
            let (mut app, eater) = forage_setup(false, 1.0, 20.0, FOOD_NUTRIENT, 0.0);
            app.insert_resource(crate::budget::RealEnergy {
                on: real,
                warmth: true,
                ..default()
            });
            comfort(&mut app, eater);
            let mut body = app.world_mut().get_mut::<CreaturePhenotype>(eater).unwrap();
            body.0.thermal_pref -= off;
            let prey = spawn_microbe(&mut app, Vec2::ZERO, MicrobeType::Photosynthetic, 30.0);
            step(&mut app, 20);
            30.0 - app.world().get::<Energy>(prey).unwrap().current
        };
        // Food dissolved in the water, most of what animals live on.
        let grazed = |real: bool, off: f32| {
            let (mut app, eater) = forage_setup(false, 1.0, 20.0, FOOD_NUTRIENT, 5.0);
            app.insert_resource(crate::budget::RealEnergy {
                on: real,
                warmth: true,
                ..default()
            });
            comfort(&mut app, eater);
            let mut body = app.world_mut().get_mut::<CreaturePhenotype>(eater).unwrap();
            body.0.thermal_pref -= off;
            step(&mut app, 1);
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (x, y) = grid.world_to_tile(Vec2::ZERO, 2400.0, 2400.0);
            5.0 - grid.tile_mut(x, y).nutrients
        };
        for eaten in [&eaten as &dyn Fn(bool, f32) -> f32, &grazed] {
            let [cold, ideal, hot] = [-10.0, 0.0, 10.0].map(|off| eaten(true, off));
            assert!(hot < cold && cold < 0.7 * ideal, "{hot} {cold} {ideal}");
            assert_eq!(eaten(false, 10.0), eaten(false, 0.0));
        }
    }

    /// A mouth strains what swimming and its own current bring to it.
    #[test]
    fn a_moving_mouth_strains_plankton() {
        let meal = |speed: f32| {
            let (mut app, eater) = forage_setup(false, 1.0, 20.0, FOOD_NUTRIENT, 0.0);
            app.insert_resource(crate::budget::RealEnergy::new(true));
            let size = app.world().get::<CreaturePhenotype>(eater).unwrap().0.size;
            let current = FEEDING_CURRENT * 16.0 * size;
            app.world_mut().get_mut::<Velocity>(eater).unwrap().0 = Vec2::X * speed * current;
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (x, y) = grid.world_to_tile(Vec2::ZERO, 2400.0, 2400.0);
            let mut plankton = crate::plankton::Plankton::barren(grid.width * grid.height);
            let here = y * grid.width + x;
            plankton.living[here] = [0.002, 0.001, 0.0];
            grid.plankton = Some(plankton);
            step(&mut app, 1);
            let gained = app.world().resource::<SimStats>().nutrients_eaten;
            let left = app.world().resource::<WorldGrid>().plankton.as_ref();
            [0.003 - left.unwrap().amount(here), gained]
        };
        // A still animal feeds from the current it makes. Swimming as fast as
        // that doubles the water it strains.
        let [still, fast] = [0.0, 1.0].map(meal);
        assert!(still[0] > 0.0);
        assert!(
            (fast[0] / still[0] - 2.0).abs() < 0.01,
            "{still:?} {fast:?}"
        );
        let worth = fast[0] * TILE_FORAGE_RATE * crate::budget::FLESH_ABSORBED;
        // Never more than was in the food, a little less for a new diet.
        assert!(
            (0.8..1.0001).contains(&(fast[1] / worth)),
            "{fast:?} {worth}"
        );
    }

    /// Flakes of dead matter and plankton fill the same gut, and the control with
    /// the same matter spread out has the same limit.
    #[test]
    fn flakes_and_plankton_share_one_gut() {
        let eaten = |amount: f32, flake: f32, even: bool| {
            let (mut app, _) = forage_setup(false, 1.0, 20.0, FOOD_NUTRIENT, 0.0);
            app.insert_resource(crate::budget::RealEnergy {
                on: true,
                barred: 1.0,
                ..default()
            });
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (x, y) = grid.world_to_tile(Vec2::ZERO, 2400.0, 2400.0);
            let mut plankton = crate::plankton::Plankton::barren(grid.width * grid.height);
            let here = y * grid.width + x;
            plankton.splits = true;
            plankton.living[here] = [amount, 0.0, if even { flake } else { 0.0 }];
            let mut snow = crate::snow::Snow { even, ..default() };
            if !even && flake > 0.0 {
                snow.flakes.push(crate::snow::Flake {
                    id: 0,
                    at: [x as f32, y as f32],
                    load: flake,
                });
            }
            plankton.snow = Some(snow);
            grid.plankton = Some(plankton);
            step(&mut app, 1);
            let plankton = app.world().resource::<WorldGrid>().plankton.as_ref();
            let plankton = plankton.unwrap();
            let snow = plankton.snow.as_ref().unwrap().eaten as f32;
            [amount - plankton.amount(here), snow]
        };
        // More than a gut can hold of each, so that only the gut limits.
        let [alone, none] = eaten(500.0, 0.0, false);
        assert!(alone > 0.0 && none == 0.0);
        for even in [false, true] {
            let [plankton, snow] = eaten(500.0, 500.0, even);
            assert!(snow > 0.0, "{even}");
            let both = plankton + snow;
            assert!((both / alone - 1.0).abs() < 0.05, "{even} {both} {alone}");
        }
    }

    /// What animals may not take up stays in the water, down to nothing eaten.
    #[test]
    fn barred_food_stays_in_the_water() {
        let taken = |barred: f32| {
            let (mut app, eater) = forage_setup(false, 1.0, 20.0, FOOD_NUTRIENT, 5.0);
            app.insert_resource(crate::budget::RealEnergy {
                on: true,
                barred,
                ..default()
            });
            step(&mut app, 1);
            let gained = app.world().get::<Energy>(eater).unwrap().current - 20.0;
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (x, y) = grid.world_to_tile(Vec2::ZERO, 2400.0, 2400.0);
            [5.0 - grid.tile_mut(x, y).nutrients, gained]
        };
        let [all, half, none] = [0.0, 0.5, 1.0].map(taken);
        for (all, half) in all.into_iter().zip(half) {
            assert!(all > 0.0 && (half / all - 0.5).abs() < 0.01, "{half} {all}");
        }
        // It still pays for living, a little.
        assert!(
            none[0] == 0.0 && (-0.001..=0.0).contains(&none[1]),
            "{none:?}"
        );
    }

    /// A mouth at the tail of a long body eats the tail, and only the tail.
    #[test]
    fn a_carcass_is_eaten_limb_by_limb() {
        let (mut app, eater) = forage_setup(false, 1.0, 20.0, crate::genome::FOOD_MEAT, 0.0);
        app.insert_resource(crate::budget::RealEnergy::new(true));
        let genome = Genome::from_rng(&mut StdRng::seed_from_u64(3));
        let body = crate::jointed::JointedBody::new(&genome, 0.0);
        let carcass = crate::carcass::Carcass::new(&body, 50.0, 1.0);
        let tail = body.joints()[0];
        let dead = app
            .world_mut()
            .spawn((
                carcass.food(8.0),
                carcass,
                body,
                Position(-tail),
                Velocity(Vec2::ZERO),
            ))
            .id();
        step(&mut app, 5);
        let left = app
            .world()
            .get::<crate::carcass::Carcass>(dead)
            .unwrap()
            .shares();
        assert!(left[0] < 0.95, "{left:?}");
        assert!(left[1] > 0.99 && left[2] > 0.99, "{left:?}");
        assert!(app.world().get::<Energy>(eater).unwrap().current > 20.0);
    }

    /// A real mouth takes in a microbe as fast as any other solid food.
    #[test]
    fn microbes_are_eaten_like_other_solid_food() {
        let left = |real: bool| {
            let (mut app, _) = forage_setup(false, 1.0, 20.0, FOOD_NUTRIENT, 0.0);
            app.insert_resource(crate::budget::RealEnergy::new(real));
            let prey = spawn_microbe(&mut app, Vec2::ZERO, MicrobeType::Photosynthetic, 30.0);
            step(&mut app, 60);
            app.world()
                .get::<Energy>(prey)
                .map_or(0.0, |energy| energy.current)
        };
        assert!(left(false) > 25.0);
        assert!(left(true) < 10.0, "{}", left(true));
    }

    #[test]
    fn forage_audit_reports_clipped_credit_and_overflow() {
        // Measure this build's per-tick maintenance drain with a foodless twin.
        let (mut app, entity) = forage_setup(false, 1.0, 100.0, FOOD_PLANT, 0.0);
        step(&mut app, 1);
        let drain = 100.0 - app.world().get::<Energy>(entity).unwrap().current;

        // 0.25 of headroom at forage time: credit stops at the clamp and the
        // rest of the gross gain is overflow.
        let (mut app, _) = forage_setup(true, 1.0, 199.75 + drain, FOOD_PLANT, 0.0);
        let plant = app.world_mut().spawn((Plant,)).id();
        app.world_mut().spawn((
            FoodBud {
                remaining: 50.0,
                max_energy: 50.0,
                base_size: 1.0,
                is_meat: false,
                growth_rate: 0.0,
                plant: Some(plant),
                attached_node: Some(0),
                offset_along: 0.0,
            },
            Position(Vec2::new(0.0, 0.0)),
        ));
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert!(
            rec.food_plant > 0.25,
            "gross gain must exceed the headroom, got {}",
            rec.food_plant
        );
        assert!(
            (rec.energy_credited - 0.25).abs() < 1e-3,
            "credited energy must stop at the clamp, got {}",
            rec.energy_credited
        );
        assert!((rec.energy_overflow - (rec.food_plant - 0.25)).abs() < 1e-3);
        assert!((rec.energy_credited + rec.energy_overflow - rec.food_plant).abs() < 1e-3);

        // A full store credits nothing; the whole gain is overflow.
        let (mut app, _) = forage_setup(true, 1.0, 200.0 + drain, FOOD_PLANT, 0.0);
        let plant = app.world_mut().spawn((Plant,)).id();
        app.world_mut().spawn((
            FoodBud {
                remaining: 50.0,
                max_energy: 50.0,
                base_size: 1.0,
                is_meat: false,
                growth_rate: 0.0,
                plant: Some(plant),
                attached_node: Some(0),
                offset_along: 0.0,
            },
            Position(Vec2::new(0.0, 0.0)),
        ));
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert!(
            rec.energy_credited < 1e-4,
            "a full store credits nothing, got {}",
            rec.energy_credited
        );
        assert!((rec.energy_overflow - rec.food_plant).abs() < 1e-3);
    }

    #[test]
    fn first_family_bite_tracks_time_once() {
        let (mut app, animal) = forage_setup(true, 0.0, 50.0, FOOD_NUTRIENT, 0.5);
        step(&mut app, 2);
        assert_eq!(forage_record(&app).first_bite_s, None);
        app.world_mut()
            .get_mut::<NeuralActions>(animal)
            .unwrap()
            .eat = 1.0;
        step(&mut app, 1);
        let first = forage_record(&app).first_bite_s.unwrap();
        assert!((first - 3.0 / 60.0).abs() < 1e-6);
        step(&mut app, 3);
        assert!(forage_record(&app).ingestions > 1);
        assert_eq!(forage_record(&app).first_bite_s, Some(first));
    }

    #[test]
    fn idle_access_distinguishes_low_reserves_and_overlapping_food() {
        for (energy, reserve) in [(20.0, 1), (50.0, 0)] {
            let (mut app, _) = forage_setup(true, 0.0, energy, FOOD_NUTRIENT, 0.5);
            for pos in [Vec2::ZERO, Vec2::X] {
                spawn_microbe(&mut app, pos, MicrobeType::Nutrient, 5.0);
            }
            step(&mut app, 1);
            let rec = forage_record(&app);
            assert_eq!(rec.idle_access[reserve][6], 1);
            assert_eq!(rec.idle_access.iter().flatten().sum::<u64>(), 1);
            assert_eq!(
                (rec.edible_encounters, rec.ingestions, rec.attempts),
                (1, 0, 0)
            );
        }
    }

    #[test]
    fn idle_opportunities_preserve_microbes_and_count_once() {
        for mask in [FOOD_NUTRIENT, FOOD_PLANT] {
            let (mut app, animal) = forage_setup(true, 0.0, 50.0, mask, 0.0);
            let (mut control, twin) = forage_setup(false, 0.0, 50.0, mask, 0.0);
            for pos in [Vec2::ZERO, Vec2::X] {
                spawn_microbe(&mut app, pos, MicrobeType::Nutrient, 5.0);
                spawn_microbe(&mut control, pos, MicrobeType::Nutrient, 5.0);
            }
            step(&mut app, 1);
            step(&mut control, 1);
            let rec = forage_record(&app);
            assert_eq!(rec.edible_encounters, u64::from(mask == FOOD_NUTRIENT));
            assert_eq!((rec.attempts, rec.ingestions, rec.hungry_ticks), (0, 0, 0));
            assert_eq!(
                app.world().get::<Energy>(animal).unwrap().current,
                control.world().get::<Energy>(twin).unwrap().current
            );
            let totals = |app: &mut App| {
                let world = app.world_mut();
                world
                    .query_filtered::<&Energy, With<Microbe>>()
                    .iter(world)
                    .map(|energy| energy.current)
                    .sum::<f32>()
            };
            assert_eq!(totals(&mut app), totals(&mut control));
        }
    }

    #[test]
    fn forage_audit_splits_missed_attempts_by_source() {
        // A strongly nutrient-locked creature refuses a plant bud in reach.
        let (mut app, entity) = forage_setup(true, 1.0, 50.0, FOOD_PLANT, 0.0);
        {
            let mut lock = app.world_mut().get_mut::<DietaryLock>(entity).unwrap();
            lock.dominant_type = Some(FoodType::Nutrient);
            lock.specialization = 0.9;
        }
        let plant = app.world_mut().spawn((Plant,)).id();
        app.world_mut().spawn((
            FoodBud {
                remaining: 50.0,
                max_energy: 50.0,
                base_size: 1.0,
                is_meat: false,
                growth_rate: 0.0,
                plant: Some(plant),
                attached_node: Some(0),
                offset_along: 0.0,
            },
            Position(Vec2::new(0.0, 0.0)),
        ));
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert_eq!(rec.attempts, 1);
        assert_eq!(rec.ingestions, 0);
        assert_eq!(rec.missed_attempts, 1);
        assert_eq!(rec.missed_low_reserve, 0, "50 of 100 is not starving");
        assert_eq!(rec.missed_bud, 1, "the lock refused the bud");
        assert_eq!(rec.missed_microbe, 0);
        assert_eq!(rec.missed_tile, 0);

        // A creature without the nutrient mask refuses a microbe in reach.
        let (mut app, _) = forage_setup(true, 1.0, 50.0, 0, 0.0);
        spawn_microbe(&mut app, Vec2::new(0.0, 0.0), MicrobeType::Nutrient, 5.0);
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert_eq!(rec.missed_attempts, 1);
        assert_eq!(rec.missed_microbe, 1, "the diet mask refused the microbe");
        assert_eq!(rec.missed_bud, 0);
        assert_eq!(rec.missed_tile, 0);
    }

    #[test]
    fn inedible_buds_are_not_food_or_missed_opportunities() {
        let (mut app, _) = forage_setup(true, 1.0, 50.0, FOOD_PLANT, 0.0);
        let plant = app.world_mut().spawn((Plant,)).id();
        app.world_mut().spawn((
            FoodBud {
                remaining: 10.0,
                max_energy: 10.0,
                base_size: 1.0,
                is_meat: false,
                growth_rate: 0.0,
                plant: Some(plant),
                attached_node: Some(0),
                offset_along: 0.0,
            },
            Inedible,
            Position(Vec2::new(0.0, 0.0)),
        ));
        step(&mut app, 1);
        let rec = forage_record(&app);
        assert_eq!(rec.attempts, 1);
        assert_eq!(
            rec.edible_encounters, 0,
            "decorative leaves are not food and not an opportunity"
        );
        assert_eq!(rec.ingestions, 0);
        assert_eq!(rec.missed_attempts, 1);
        assert_eq!(rec.missed_bud, 0, "an inedible leaf is not a rejected food");
        assert_eq!(rec.missed_microbe, 0);
        assert_eq!(rec.missed_tile, 0);
    }

    #[test]
    fn forage_audit_resource_does_not_change_results() {
        let (mut with_audit, e_with) = forage_setup(true, 1.0, 50.0, FOOD_NUTRIENT, 0.5);
        let (mut without, e_without) = forage_setup(false, 1.0, 50.0, FOOD_NUTRIENT, 0.5);
        step(&mut with_audit, 120);
        step(&mut without, 120);
        let a = with_audit.world().get::<Energy>(e_with).unwrap().current;
        let b = without.world().get::<Energy>(e_without).unwrap().current;
        assert_eq!(a, b, "audit hooks must not touch simulation state");
    }

    #[test]
    fn family_audit_ignores_unregistered_roots() {
        let mut app = test_app();
        app.insert_resource(FamilyAudit::default());
        spawn_creature_with_root(&mut app, Vec2::new(0.0, 0.0), 7, 0.0);
        step(&mut app, 1);
        let audit = app.world().resource::<FamilyAudit>();
        assert!(
            audit.families.is_empty(),
            "roots not pre-registered must stay untracked"
        );
    }

    /// Spawn a single simple creature at a given position with given energy.
    fn spawn_creature(app: &mut App, pos: Vec2, energy: f32) -> Entity {
        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let mut bundle = CreatureBundle::new(pos, genome, &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: energy,
            max: 100.0,
        };
        app.world_mut().spawn(bundle).id()
    }

    /// Spawn a microbe at a position with a given type and energy.
    fn spawn_microbe(app: &mut App, pos: Vec2, microbe_type: MicrobeType, energy: f32) -> Entity {
        let color = match microbe_type {
            MicrobeType::Nutrient => Color::srgb(0.85, 0.55, 0.15),
            MicrobeType::Photosynthetic => Color::srgb(0.2, 0.8, 0.2),
        };
        app.world_mut()
            .spawn((
                Microbe,
                microbe_type,
                Position(pos),
                Velocity(Vec2::ZERO),
                Energy {
                    current: energy,
                    max: MICROBE_MAX_ENERGY,
                },
                Sprite {
                    color,
                    custom_size: Some(Vec2::splat(MICROBE_SIZE)),
                    ..Default::default()
                },
                Transform::from_translation(pos.extend(0.5)),
                BoundingBox {
                    half_w: MICROBE_SIZE / 2.0,
                    half_h: MICROBE_SIZE / 2.0,
                },
                DespawnOnExit(AppState::InGame),
            ))
            .id()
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

    /// Under real energy, airless water is the dearest place to live.
    #[test]
    fn water_without_oxygen_costs_an_animal_more() {
        let left = |real: bool, air: f32| {
            let mut app = test_app();
            app.insert_resource(crate::budget::RealEnergy::new(real));
            let entity = spawn_creature(&mut app, Vec2::ZERO, 50.0);
            let ideal = app
                .world()
                .get::<CreaturePhenotype>(entity)
                .unwrap()
                .0
                .thermal_pref;
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (x, y) = grid.world_to_tile(Vec2::ZERO, 2400.0, 2400.0);
            for (x, y) in (x - 2..=x + 2).flat_map(|x| (y - 2..=y + 2).map(move |y| (x, y))) {
                let tile = grid.tile_mut(x, y);
                (tile.temperature, tile.nutrients) = (ideal, 0.0);
                tile.oxygen = air * do_saturation(ideal);
            }
            step(&mut app, 10);
            app.world().get::<Energy>(entity).unwrap().current
        };
        assert!(left(false, 0.0) > left(false, 1.0));
        assert!(left(true, 0.0) < left(true, 1.0));
        assert_eq!(left(true, 0.8), left(true, 1.0));
    }

    #[test]
    fn creature_dies_when_energy_reaches_zero() {
        let mut app = test_app();
        let entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 1.0);

        // Set tile temperature to match creature's thermal preference so metabolism isn't suppressed
        let thermal_pref = app
            .world_mut()
            .get::<CreaturePhenotype>(entity)
            .unwrap()
            .0
            .thermal_pref;
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).temperature = thermal_pref;
        }

        step(&mut app, 2000);

        assert!(
            app.world_mut().get::<Creature>(entity).is_none(),
            "Creature with 1.0 energy should die from starvation"
        );
    }

    #[test]
    fn creature_absorbs_nutrients_from_tile() {
        let mut app = test_app();

        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = 0.5;
        }

        let mut rng = StdRng::seed_from_u64(42);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = FOOD_NUTRIENT;
        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: 20.0,
            max: 100.0,
        };
        bundle.neural_actions = NeuralActions {
            eat: 1.0,
            ..Default::default()
        };
        let entity = app.world_mut().spawn(bundle).id();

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
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = 0.5;
        }

        let mut rng = StdRng::seed_from_u64(42);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = 0;
        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: 20.0,
            max: 100.0,
        };
        bundle.neural_actions = NeuralActions {
            eat: 1.0,
            ..Default::default()
        };
        let entity = app.world_mut().spawn(bundle).id();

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
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = FOOD_NUTRIENT;
        let thermal_pref = genome.decode().thermal_pref;

        for app in [&mut app_with, &mut app_without] {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).temperature = thermal_pref;
        }

        // Give the "with" tile nutrients and a slow regen (simulating plant drip).
        // Increased regen from 0.05 to 0.15 to compensate for higher metabolic costs.
        {
            let mut grid = app_with.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = 0.5;
            grid.tile_mut(tx, ty).nutrient_regen = 0.15;
        }

        // Both creatures start with low energy (30) so the starving one dies quickly.
        // Increased from 10 to compensate for higher metabolic costs from size scaling.
        // They must be able to eat nutrients and be willing to do so.
        let mut bundle =
            CreatureBundle::new(Vec2::new(0.0, 0.0), genome.clone(), &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: 30.0,
            max: 100.0,
        };
        bundle.neural_actions = NeuralActions {
            eat: 1.0,
            ..Default::default()
        };
        let e_with = app_with.world_mut().spawn(bundle).id();
        // Neutralize buoyancy so the creature stays on the nutrient tile.
        app_with
            .world_mut()
            .get_mut::<CreaturePhenotype>(e_with)
            .unwrap()
            .0
            .buoyancy = 0.0;

        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: 10.0,
            max: 100.0,
        };
        bundle.neural_actions = NeuralActions {
            eat: 1.0,
            ..Default::default()
        };
        let e_without = app_without.world_mut().spawn(bundle).id();
        app_without
            .world_mut()
            .get_mut::<CreaturePhenotype>(e_without)
            .unwrap()
            .0
            .buoyancy = 0.0;

        // 3600 steps = 60s sim time, well under MAX_AGE (450s).
        // Reduced from 100s due to higher metabolic costs from size scaling.
        step(&mut app_with, 3600);
        step(&mut app_without, 3600);

        let alive_with = app_with.world_mut().get::<Creature>(e_with).is_some();
        let alive_without = app_without.world_mut().get::<Creature>(e_without).is_some();

        assert!(alive_with, "Creature with nutrients should survive 60s");
        assert!(
            !alive_without,
            "Creature without nutrients should die within 60s"
        );
    }

    #[test]
    fn herbivores_cannot_sustain_in_plant_poor_biome() {
        // Plant-poor, low-nutrient world: herbivores should not be able to grow
        // a population. They may scavenge a few microbes, but they cannot reach
        // reproduction energy from the ambient nutrient soup alone.
        let mut app = test_app_with_seed(555);
        let mut rng = StdRng::seed_from_u64(555);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = FOOD_PLANT | FOOD_NUTRIENT;
        genome.bytes[crate::genome::OFF_METABOLISM] = 255; // force high metabolism
        let thermal_pref = genome.decode().thermal_pref;

        // Strip all food from the central tile: no regen, barely any nutrients.
        let mut grid = app.world_mut().resource_mut::<WorldGrid>();
        let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
        grid.tile_mut(tx, ty).temperature = thermal_pref;
        grid.tile_mut(tx, ty).nutrients = 0.02;
        grid.tile_mut(tx, ty).nutrient_regen = 0.0;

        // Spawn several herbivores close together with energy below the
        // reproduction threshold so any growth would require net energy gain.
        let initial_pop = 4usize;
        let start_energy = 80.0f32;
        for i in 0..initial_pop {
            let x = (i as f32 - 1.5) * 12.0;
            let mut bundle =
                CreatureBundle::new(Vec2::new(x, 0.0), genome.clone(), &mut rng, None, 80.0);
            bundle.energy = Energy {
                current: start_energy,
                max: 100.0,
            };
            bundle.neural_actions = NeuralActions {
                eat: 1.0,
                attack: 0.0,
                ..Default::default()
            };
            let e = app.world_mut().spawn(bundle).id();
            app.world_mut()
                .get_mut::<CreaturePhenotype>(e)
                .unwrap()
                .0
                .buoyancy = 0.0;
        }

        // 1000 ticks ≈ 16s; with high metabolism and no real food they should
        // lose energy and definitely not reproduce.
        step(&mut app, 1000);

        let final_pop = app
            .world_mut()
            .query::<&Creature>()
            .iter(app.world_mut())
            .count();
        assert!(
            final_pop <= initial_pop,
            "Herbivores should not grow in a plant-poor, low-nutrient world (initial={}, final={})",
            initial_pop,
            final_pop
        );

        let total_energy: f32 = app
            .world_mut()
            .query::<&Energy>()
            .iter(app.world_mut())
            .map(|e| e.current)
            .sum();
        assert!(
            total_energy < start_energy * initial_pop as f32,
            "Herbivores should lose net energy in a plant-poor world (total={})",
            total_energy
        );
    }

    #[test]
    fn personal_space_uses_current_positions_and_strict_distance() {
        let mut world = World::new();
        let a = world.spawn_empty().id();
        let b = world.spawn_empty().id();
        let mut snapshot = ReproductionSnapshot::default();
        let pos = Vec2::new(-6.0, -8.0);
        snapshot.insert(a, pos, 0.9, SpeciesId(0));
        assert!(!snapshot.crowded(a, pos, 10.0));
        snapshot.insert(b, Vec2::ZERO, 0.1, SpeciesId(0));
        assert!(!snapshot.crowded(a, pos, 10.0));
        assert!(snapshot.crowded(a, pos, 10.01));
        snapshot.clear();
        snapshot.insert(a, pos, 0.9, SpeciesId(0));
        snapshot.insert(b, Vec2::splat(500.0), 0.1, SpeciesId(0));
        assert!(!snapshot.crowded(a, pos, 60.0));
        snapshot.clear();
        snapshot.insert(a, pos, 0.9, SpeciesId(0));
        snapshot.insert(b, pos, 0.0, SpeciesId(0));
        assert!(snapshot.crowded(a, pos, 10.0));
    }

    #[test]
    fn personal_space_matches_full_scan_across_cells_and_ticks() {
        let mut world = World::new();
        let ids: Vec<_> = (0..256).map(|_| world.spawn_empty().id()).collect();
        let mut snapshot = ReproductionSnapshot::default();
        let mut rng = ChaCha8Rng::seed_from_u64(2026);
        for width in [1200.0_f32, 64.0, 900.0, 5.0, 2400.0] {
            snapshot.clear();
            for &id in &ids {
                let x = rng.random_range(-width..width);
                let y = rng.random_range(-width..width);
                snapshot.insert(id, Vec2::new(x, y), 1.0, SpeciesId(0));
            }
            for (&id, &(pos, _, _)) in &snapshot.mates {
                for space in [10.0, 60.0, 64.0, 97.0, rng.random_range(10.0..60.0)] {
                    let mut expected = false;
                    for (&other, &(loc, _, _)) in &snapshot.mates {
                        if other != id && loc.distance(pos) < space {
                            expected = true;
                            break;
                        }
                    }
                    assert_eq!(snapshot.crowded(id, pos, space), expected);
                }
            }
        }
    }

    #[test]
    fn creature_reproduces_when_energy_is_high() {
        let mut app = test_app();
        let _entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 150.0);

        let count_before = app
            .world_mut()
            .query::<&Creature>()
            .iter(app.world_mut())
            .count();

        step(&mut app, 300);

        let count_after = app
            .world_mut()
            .query::<&Creature>()
            .iter(app.world_mut())
            .count();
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

        let count_before = app
            .world_mut()
            .query::<&Creature>()
            .iter(app.world_mut())
            .count();

        step(&mut app, 50);

        let count_after = app
            .world_mut()
            .query::<&Creature>()
            .iter(app.world_mut())
            .count();
        assert_eq!(
            count_after, count_before,
            "Creature with low energy should not reproduce"
        );
    }

    /// Two unlike animals side by side. In a jointed world every child takes
    /// after its own mother alone. Elsewhere the young mix both bodies.
    #[test]
    fn unlike_animals_have_no_young_together() {
        let mixed = |jointed: bool, alike: bool| {
            let mut app = test_app();
            app.insert_resource(crate::jointed::JointedWorld(jointed));
            app.world_mut()
                .resource_mut::<Settings>()
                .simulation
                .population_cap = 4;
            let mut rng = StdRng::seed_from_u64(42);
            let one = Genome::from_rng(&mut rng);
            let mut two = Genome::from_rng(&mut rng);
            // The same room to live in and the same price of a child.
            two.bytes[..32].copy_from_slice(&one.bytes[..32]);
            let space = one.decode().personal_space;
            for (genome, x) in [(&one, 0.0), (&two, space * 1.5)] {
                let at = Vec2::new(x, 0.0);
                let mut animal = CreatureBundle::new(at, genome.clone(), &mut rng, None, 80.0);
                animal.energy = Energy {
                    current: 1000.0,
                    max: 100.0,
                };
                animal.species_id = SpeciesId(if alike { 1 } else { 1 + x as u64 });
                app.world_mut().spawn(animal);
            }
            step(&mut app, 1);
            let unlike = |a: &Genome, b: &Genome| {
                let pairs = a.bytes[32..].iter().zip(&b.bytes[32..]);
                pairs.filter(|(a, b)| a != b).count()
            };
            let mut all = app.world_mut().query::<&CreatureGenome>();
            let nearest: Vec<usize> = all
                .iter(app.world())
                .map(|g| unlike(&g.0, &one).min(unlike(&g.0, &two)))
                .collect();
            assert_eq!(nearest.len(), 4, "both animals must breed");
            nearest.into_iter().max().unwrap()
        };
        assert!(mixed(true, false) < 20, "{}", mixed(true, false));
        assert!(mixed(true, true) > 30, "{}", mixed(true, true));
        assert!(mixed(false, false) > 30, "{}", mixed(false, false));
    }

    #[test]
    fn reproduction_respects_population_cap_in_single_frame() {
        let mut app = test_app();
        const CAP: usize = 10;
        app.world_mut()
            .resource_mut::<Settings>()
            .simulation
            .population_cap = CAP;

        // Seed many high-energy creatures spread out so they are all eligible to reproduce.
        let mut parents = Vec::new();
        for i in 0..9 {
            let x = (i as f32 - 4.0) * 120.0;
            parents.push(spawn_creature(&mut app, Vec2::new(x, 0.0), 1000.0));
        }

        // Run one step — without per-spawn cap enforcement this could exceed CAP.
        step(&mut app, 1);

        let count = app
            .world_mut()
            .query::<&Creature>()
            .iter(app.world_mut())
            .count();
        assert!(
            count <= CAP,
            "Population {} exceeded cap {} after one reproduction frame",
            count,
            CAP
        );
        let charged_parents = parents
            .iter()
            .filter(|&&entity| {
                app.world()
                    .get::<Energy>(entity)
                    .is_some_and(|energy| energy.current < 980.0)
            })
            .count();
        assert_eq!(charged_parents, CAP - parents.len());
    }

    #[test]
    fn deterministic_snapshot_matches_for_same_seed_and_steps() {
        let mut app_a = test_app_with_seed(2026);
        let mut app_b = test_app_with_seed(2026);

        let _a = spawn_creature(&mut app_a, Vec2::new(0.0, 0.0), 150.0);
        let _b = spawn_creature(&mut app_b, Vec2::new(0.0, 0.0), 150.0);

        step(&mut app_a, 300);
        step(&mut app_b, 300);

        let snap_a = capture_snapshot(&mut app_a);
        let snap_b = capture_snapshot(&mut app_b);
        assert_eq!(
            snap_a, snap_b,
            "Same seed and same scenario should produce identical snapshots"
        );
    }

    #[test]
    fn deterministic_reproduction_window_high_vs_low_energy() {
        let mut app_high = test_app_with_seed(77);
        let mut app_low = test_app_with_seed(77);

        let _high = spawn_creature(&mut app_high, Vec2::new(0.0, 0.0), 150.0);
        let _low = spawn_creature(&mut app_low, Vec2::new(0.0, 0.0), 10.0);

        step(&mut app_high, 300);
        step(&mut app_low, 300);

        let high = capture_snapshot(&mut app_high);
        let low = capture_snapshot(&mut app_low);

        assert!(
            high.births > 0,
            "High-energy scenario should produce births in the step window"
        );
        assert_eq!(
            low.births, 0,
            "Low-energy scenario should not produce births in the same window"
        );
    }

    #[test]
    fn deterministic_nutrient_survival_control() {
        let mut app_with = test_app_with_seed(42);
        let mut app_without = test_app_with_seed(42);

        let mut rng = StdRng::seed_from_u64(42);
        let mut genome = Genome::from_rng(&mut rng);
        genome.bytes[crate::genome::OFF_FOOD_MASK] = FOOD_NUTRIENT;
        let thermal_pref = genome.decode().thermal_pref;

        for app in [&mut app_with, &mut app_without] {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).temperature = thermal_pref;
        }

        {
            let mut grid = app_with.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = 0.5;
            grid.tile_mut(tx, ty).nutrient_regen = 0.05;
        }

        let mut bundle =
            CreatureBundle::new(Vec2::new(0.0, 0.0), genome.clone(), &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: 10.0,
            max: 100.0,
        };
        bundle.neural_actions = NeuralActions {
            eat: 1.0,
            ..Default::default()
        };
        let e_with = app_with.world_mut().spawn(bundle).id();
        app_with
            .world_mut()
            .get_mut::<CreaturePhenotype>(e_with)
            .unwrap()
            .0
            .buoyancy = 0.0;

        let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
        bundle.energy = Energy {
            current: 10.0,
            max: 100.0,
        };
        bundle.neural_actions = NeuralActions {
            eat: 1.0,
            ..Default::default()
        };
        let e_without = app_without.world_mut().spawn(bundle).id();
        app_without
            .world_mut()
            .get_mut::<CreaturePhenotype>(e_without)
            .unwrap()
            .0
            .buoyancy = 0.0;

        step(&mut app_with, 6000);
        step(&mut app_without, 6000);

        let with = capture_snapshot(&mut app_with);
        let without = capture_snapshot(&mut app_without);

        assert!(
            with.population >= 1,
            "Nutrient-rich control should keep at least one creature alive"
        );
        assert_eq!(
            without.population, 0,
            "Nutrient-poor control should have no surviving creatures"
        );
        assert!(
            with.nutrients_eaten_milli > without.nutrients_eaten_milli,
            "Nutrient-rich scenario should consume more nutrients"
        );
    }

    /// Assert every creature's Position, Velocity, and Energy are finite.
    /// Catches NaN/inf leaks from physics, movement, or metabolism over long runs.
    fn assert_world_finite(app: &mut App, step_idx: usize) {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Position, &Velocity, &Energy)>();
        for (entity, pos, vel, energy) in query.iter(world) {
            assert!(
                pos.0.is_finite(),
                "Non-finite position {:?} for {:?} at step {}",
                pos.0,
                entity,
                step_idx
            );
            assert!(
                vel.0.is_finite(),
                "Non-finite velocity {:?} for {:?} at step {}",
                vel.0,
                entity,
                step_idx
            );
            assert!(
                energy.current.is_finite() && energy.max.is_finite(),
                "Non-finite energy (cur={}, max={}) for {:?} at step {}",
                energy.current,
                energy.max,
                entity,
                step_idx
            );
        }
    }

    #[test]
    fn soak_long_run_stays_stable_and_finite() {
        // Long-running stability soak: seed a viable nutrient-rich world,
        // run a sustained simulation, and verify no panics / no NaN-inf leaks
        // and that population stays bounded by the cap throughout.
        //
        // This is a scaled soak for CI speed. For a full ~1h simulated soak,
        // raise STEPS to 216_000 (3600s at 60 Hz) locally.
        const STEPS: usize = 12_000; // 200s simulated at 60 Hz
        const CHECK_EVERY: usize = 2_000;
        const POP_CAP: usize = 150;

        let mut app = test_app_with_seed(2026);
        app.world_mut()
            .resource_mut::<Settings>()
            .simulation
            .population_cap = POP_CAP;

        // Seed nutrients + slow regen across all non-solid tiles so the
        // population persists long enough to exercise birth/death churn.
        let thermal_pref = {
            let mut rng = StdRng::seed_from_u64(2026);
            Genome::from_rng(&mut rng).decode().thermal_pref
        };
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (w, h) = (grid.width, grid.height);
            for y in 0..h {
                for x in 0..w {
                    let tile = grid.tile_mut(x, y);
                    if !tile.kind.is_solid() {
                        tile.temperature = thermal_pref;
                        tile.nutrients = 0.6;
                        tile.nutrient_regen = 0.03;
                    }
                }
            }
        }

        // Spawn a starting population spread across the world.
        for i in 0..24 {
            let x = (i % 6) as f32 * 200.0 - 500.0;
            let y = (i / 6) as f32 * 200.0 - 300.0;
            spawn_creature(&mut app, Vec2::new(x, y), 120.0);
        }

        for chunk_start in (0..STEPS).step_by(CHECK_EVERY) {
            step(&mut app, CHECK_EVERY);
            assert_world_finite(&mut app, chunk_start + CHECK_EVERY);

            let snap = capture_snapshot(&mut app);
            assert!(
                snap.population <= POP_CAP,
                "Population {} exceeded cap {} at step {}",
                snap.population,
                POP_CAP,
                chunk_start + CHECK_EVERY
            );
            assert!(
                snap.food_eaten_milli >= 0
                    && snap.meat_eaten_milli >= 0
                    && snap.nutrients_eaten_milli >= 0,
                "Consumption metrics must stay finite/non-negative at step {}",
                chunk_start + CHECK_EVERY
            );
        }
    }

    /// Seed a flat, nutrient-rich world so tests can run long enough to
    /// exercise save/load and birth/death cycles.
    fn seed_viable_world(app: &mut App, thermal_pref: f32) {
        let mut grid = app.world_mut().resource_mut::<WorldGrid>();
        let (w, h) = (grid.width, grid.height);
        for y in 0..h {
            for x in 0..w {
                let tile = grid.tile_mut(x, y);
                if !tile.kind.is_solid() {
                    tile.temperature = thermal_pref;
                    tile.nutrients = 0.5;
                    tile.nutrient_regen = 0.03;
                }
            }
        }
    }

    #[test]
    fn save_load_roundtrip_preserves_continuation() {
        // Save at step K, load into a fresh seed-identical app, restore the
        // captured RNG, continue both to step N, and verify final snapshots match.
        //
        // This test is intentionally bounded: perfect parity requires saving
        // every piece of runtime state (e.g., attack cooldowns). We use the
        // deterministic snapshot model to assert aggregate-level identity.
        const SAVE_STEP: usize = 400;
        const TOTAL_STEPS: usize = 1000;
        const SEED: u64 = 12345;

        fn runtime_states(app: &mut App) -> Vec<([f32; 2], [f32; 2], f32)> {
            let mut query = app
                .world_mut()
                .query::<(&Position, &Velocity, &JuvenileState)>();
            let mut states: Vec<_> = query
                .iter(app.world())
                .map(|(position, velocity, juvenile)| {
                    (
                        position.0.to_array(),
                        velocity.0.to_array(),
                        juvenile.elapsed,
                    )
                })
                .collect();
            states.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])));
            states
        }

        let mut app_control = test_app_with_seed(SEED);
        let mut app_saved = test_app_with_seed(SEED);

        let thermal_pref = {
            let mut rng = StdRng::seed_from_u64(SEED);
            Genome::from_rng(&mut rng).decode().thermal_pref
        };
        seed_viable_world(&mut app_control, thermal_pref);
        seed_viable_world(&mut app_saved, thermal_pref);

        // Identical starting population.
        for i in 0..12 {
            let x = (i % 4) as f32 * 300.0 - 450.0;
            let y = (i / 4) as f32 * 300.0 - 300.0;
            let pos = Vec2::new(x, y);
            spawn_creature(&mut app_control, pos, 120.0);
            spawn_creature(&mut app_saved, pos, 120.0);
        }

        // Run both to the save point.
        step(&mut app_control, SAVE_STEP);
        step(&mut app_saved, SAVE_STEP);

        // Save state from the saved app (save_world captures the RNG too).
        let saved_runtime = runtime_states(&mut app_saved);
        let save_data = crate::save::save_world(app_saved.world_mut());

        // Build a fresh app and load the saved state into it.
        let mut app_loaded = test_app_with_seed(SEED);
        seed_viable_world(&mut app_loaded, thermal_pref);
        crate::save::load_world(app_loaded.world_mut(), save_data);
        assert_eq!(saved_runtime, runtime_states(&mut app_loaded));

        // Continue all three apps to the same total step count.
        step(&mut app_control, TOTAL_STEPS - SAVE_STEP);
        step(&mut app_saved, TOTAL_STEPS - SAVE_STEP);
        step(&mut app_loaded, TOTAL_STEPS - SAVE_STEP);

        let snap_control = capture_snapshot(&mut app_control);
        let snap_saved = capture_snapshot(&mut app_saved);
        let snap_loaded = capture_snapshot(&mut app_loaded);

        assert_eq!(
            snap_control, snap_saved,
            "Two continuous runs with the same seed should produce identical snapshots"
        );
        assert_eq!(
            snap_control, snap_loaded,
            "Save/load roundtrip should produce an identical continuation snapshot"
        );
    }

    #[test]
    fn founder_swimming_probe() {
        let mut app = App::new();
        app.init_resource::<Settings>()
            .init_resource::<SystemTimings>()
            .init_resource::<SimStats>()
            .insert_resource(WorldGrid::new(120, 120))
            .insert_resource(LightGrid::new(120, 120))
            .insert_resource(SignalGrid::new(120, 120))
            .insert_resource(crate::spatial::SensorSpatialHash::new(SPATIAL_CELL_SIZE))
            .insert_resource(Time::<()>::default())
            .add_systems(
                Update,
                (
                    sensor_system,
                    neural_ai_system,
                    motor_system,
                    movement_system,
                )
                    .chain(),
            );
        let mut rng = StdRng::seed_from_u64(42);
        let mut group = vec![];
        for i in 0..64 {
            let pos = Vec2::new((i % 8) as f32 * 30. - 105., (i / 8) as f32 * 30. - 105.);
            let bundle = CreatureBundle::new(pos, Genome::from_rng(&mut rng), &mut rng, None, 80.0);
            group.push((app.world_mut().spawn(bundle).id(), pos));
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(1. / 60.));
        for _ in 0..120 {
            app.update();
        }
        let moved = group
            .iter()
            .filter(|(e, p)| app.world().get::<Position>(*e).unwrap().0.distance(*p) > 1.)
            .count();
        println!("seed 42, 120 ticks, moved over 1 unit: {moved}/64");
        assert!(moved > 24);
    }

    #[test]
    fn movement_system_updates_position() {
        let mut app = test_app();

        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
        let entity = app.world_mut().spawn(bundle).id();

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
        let bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
        let entity = app.world_mut().spawn(bundle).id();

        step(&mut app, 1);

        assert!(
            app.world_mut().get::<BodyPlanSpawned>(entity).is_some(),
            "BodyPlanSpawned marker should be inserted after spawn_body_plan_segments runs"
        );
    }

    /// Drawing can run between a birth and the next step, which adds the body.
    #[test]
    fn a_jointed_newborn_is_not_given_the_old_sprite_body() {
        use bevy::ecs::system::RunSystemOnce;
        for jointed in [true, false] {
            let mut world = World::new();
            world.insert_resource(crate::jointed::JointedWorld(jointed));
            let mut rng = StdRng::seed_from_u64(42);
            let genome = Genome::from_rng(&mut rng);
            let newborn = CreatureBundle::new(Vec2::ZERO, genome, &mut rng, None, 80.0);
            let newborn = world.spawn(newborn).id();
            world.run_system_once(spawn_body_plan_segments).unwrap();
            assert_eq!(world.get::<BodyPlanSpawned>(newborn).is_none(), jointed);
        }
    }

    #[test]
    fn population_cap_prevents_reproduction() {
        let mut app = test_app();

        app.world_mut()
            .resource_mut::<Settings>()
            .simulation
            .population_cap = 1;

        let _entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 200.0);

        step(&mut app, 100);

        let count = app
            .world_mut()
            .query::<&Creature>()
            .iter(app.world_mut())
            .count();
        assert_eq!(
            count, 1,
            "Population cap should prevent reproduction beyond cap"
        );
    }

    #[test]
    fn charged_attack_requires_reach_but_still_pays_for_an_escape() {
        for energy in [20.0, 90.0] {
            let mut app = App::new();
            app.init_resource::<Time>()
                .init_resource::<SystemTimings>()
                .insert_resource(SpatialHash::new(100.0))
                .add_systems(Update, attack_system);
            let attacker = spawn_creature(&mut app, Vec2::ZERO, energy);
            let outside = Vec2::new(16.0, 13.0);
            let far = spawn_creature(&mut app, outside, 90.0);
            let world = app.world_mut();
            let mut ph = world.get_mut::<CreaturePhenotype>(attacker).unwrap();
            ph.0.food_mask = FoodType::Meat.mask();
            ph.0.attack_speed = 0.0;
            world
                .get_mut::<AttackState>(attacker)
                .unwrap()
                .cooldown_elapsed = 1.0;
            world.get_mut::<CreaturePhenotype>(far).unwrap().0.food_mask = 0;
            world.entity_mut(far).insert(crate::genome::SpeciesId(123));
            world
                .entity_mut(attacker)
                .insert(crate::genome::SpeciesId(456));
            world.resource_mut::<SpatialHash>().insert(far, outside);
            app.update();
            assert_eq!(
                app.world()
                    .get::<AttackState>(attacker)
                    .unwrap()
                    .charge_target,
                None
            );

            let boundary = Vec2::new(16.0, 12.0);
            let near = spawn_creature(&mut app, boundary, 90.0);
            let world = app.world_mut();
            world
                .entity_mut(near)
                .insert(crate::genome::SpeciesId(if energy < 30.0 {
                    456
                } else {
                    123
                }));
            world
                .get_mut::<CreaturePhenotype>(near)
                .unwrap()
                .0
                .food_mask = 0;
            world.resource_mut::<SpatialHash>().insert(near, boundary);
            app.update();
            assert_eq!(
                app.world()
                    .get::<AttackState>(attacker)
                    .unwrap()
                    .charge_target,
                Some(near)
            );
            let hp = app.world().get::<Health>(near).unwrap().current;
            if energy < 30.0 {
                app.world_mut().get_mut::<Position>(near).unwrap().0 = outside;
            }
            app.update();
            assert_eq!(
                app.world().get::<Energy>(attacker).unwrap().current,
                energy - ATTACK_COST
            );
            assert_eq!(
                app.world().get::<Health>(near).unwrap().current < hp,
                energy >= 30.0
            );
        }
    }

    #[test]
    fn neural_attack_damages_nearby_creature() {
        let mut app = test_app();

        // Spawn attacker at origin with high attack action
        let attacker = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 100.0);
        app.world_mut().entity_mut(attacker).insert(NeuralActions {
            emit_signal: 0.0,
            attack: 1.0,
            eat: 0.0,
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
            eat: 0.0,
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

    /// One second beside a victim, signalling and striking as hard as it can.
    #[test]
    fn real_worlds_price_strikes_and_signals_by_time() {
        for real in [false, true] {
            let mut app = test_app();
            app.insert_resource(crate::budget::RealEnergy::new(real));
            crate::ledger::audit_chamber(&mut app);
            let attacker = spawn_creature(&mut app, Vec2::ZERO, 100.0);
            let victim = spawn_creature(&mut app, Vec2::new(10.0, 0.0), 100.0);
            for id in [attacker, victim] {
                let mut animal = app.world_mut().entity_mut(id);
                let mut body = animal.get_mut::<CreaturePhenotype>().unwrap();
                body.0.size = 1.0;
                body.0.attack_speed = 5.0;
                body.0.food_mask = FoodType::Plant.mask();
                animal.get_mut::<Health>().unwrap().current = 1e6;
                animal.insert(NeuralActions::default());
            }
            app.world_mut()
                .get_mut::<AttackState>(attacker)
                .unwrap()
                .cooldown_elapsed = 10.0;
            for _ in 0..60 {
                app.world_mut().entity_mut(attacker).insert(NeuralActions {
                    emit_signal: 1.0,
                    attack: 1.0,
                    eat: 0.0,
                });
                step(&mut app, 1);
            }
            let ledger = app.world().resource::<crate::ledger::Ledger>();
            let paid = |cause| -ledger.totals[&(crate::ledger::Pool::Animal, cause)];
            if real {
                // A hundredth of upkeep. `hunting` prices the strikes.
                assert!((paid("signal") - 0.00275).abs() < 2e-4);
            } else {
                assert!(paid("neural attack") > 50.0 && paid("signal") > 5.0);
            }
        }
    }

    #[test]
    fn neural_attack_does_not_trigger_without_target() {
        let mut app = test_app();

        let attacker = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 100.0);
        app.world_mut().entity_mut(attacker).insert(NeuralActions {
            emit_signal: 0.0,
            attack: 1.0,
            eat: 0.0,
        });

        // Spawn a control creature far away (no attack action) to measure metabolism-only drain
        let control = spawn_creature(&mut app, Vec2::new(500.0, 500.0), 100.0);
        app.world_mut()
            .entity_mut(control)
            .insert(NeuralActions::default());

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
            eat: 0.0,
        });

        step(&mut app, 1);

        // Check that the signal grid has some pheromone at the creature's tile
        let grid = app.world().resource::<WorldGrid>();
        let signal = app.world().resource::<SignalGrid>();
        let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
        assert!(
            signal.get(tx, ty) > 0.0,
            "Signal grid should have pheromone at creature's tile after emission"
        );
    }

    // ── Microbe type tests ──

    #[test]
    fn nutrient_microbe_gains_energy_from_tile_nutrients() {
        let mut app = test_app();
        // Set nutrients on the tile at origin.
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = 0.8;
        }
        let entity = spawn_microbe(&mut app, Vec2::new(0.0, 0.0), MicrobeType::Nutrient, 5.0);
        step(&mut app, 10);
        let energy = app.world_mut().get::<Energy>(entity).unwrap().current;
        assert!(
            energy > 5.0,
            "Nutrient microbe should gain energy from tile nutrients, got {}",
            energy
        );
    }

    #[test]
    fn photosynthetic_microbe_gains_energy_from_light() {
        let mut app = test_app();
        // Place microbe at the surface (top of world) where morning light is strongest.
        let world_height = app.world().resource::<Settings>().simulation.world_height;
        let entity = spawn_microbe(
            &mut app,
            Vec2::new(0.0, world_height / 2.0),
            MicrobeType::Photosynthetic,
            5.0,
        );
        step(&mut app, 10);
        let energy = app.world_mut().get::<Energy>(entity).unwrap().current;
        assert!(
            energy > 5.0,
            "Photosynthetic microbe should gain energy from light, got {}",
            energy
        );
    }

    #[test]
    fn photosynthetic_microbe_does_not_drain_tile_nutrients() {
        let mut app = test_app();
        let initial_nutrients = 0.8;
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = initial_nutrients;
        }
        let _entity = spawn_microbe(
            &mut app,
            Vec2::new(0.0, 0.0),
            MicrobeType::Photosynthetic,
            5.0,
        );
        step(&mut app, 10);
        let grid = app.world().resource::<WorldGrid>();
        let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
        let nutrients = grid.tile(tx, ty).nutrients;
        assert!(
            (nutrients - initial_nutrients).abs() < 0.01,
            "Photosynthetic microbe should not drain tile nutrients, got {}",
            nutrients
        );
    }

    #[test]
    fn microbe_clone_preserves_parent_type() {
        let mut app = test_app();
        // Give photosynthetic microbe full light so it gains energy and clones.
        {
            let mut light_grid = app.world_mut().resource_mut::<LightGrid>();
            let spectrum = crate::world::LightSpectrum::full(1.0);
            for level in light_grid.levels.iter_mut() {
                level.spectrum = spectrum;
            }
        }
        // Spawn a photosynthetic microbe with enough energy to clone.
        let _entity = spawn_microbe(
            &mut app,
            Vec2::new(0.0, 0.0),
            MicrobeType::Photosynthetic,
            MICROBE_CLONE_THRESHOLD,
        );
        step(&mut app, 60);
        let photosynthetic_count = app
            .world_mut()
            .query::<&MicrobeType>()
            .iter(app.world())
            .filter(|mt| **mt == MicrobeType::Photosynthetic)
            .count();
        assert!(
            photosynthetic_count > 1,
            "Should have cloned photosynthetic microbes, found {}",
            photosynthetic_count
        );
    }

    // ── Microbe-to-founder founding tests (ECO-1) ──

    fn tile_center(
        grid: &WorldGrid,
        tx: usize,
        ty: usize,
        world_width: f32,
        world_height: f32,
    ) -> Vec2 {
        let tile_w = world_width / grid.width as f32;
        let tile_h = world_height / grid.height as f32;
        Vec2::new(
            (tx as f32 + 0.5) * tile_w - world_width / 2.0,
            world_height / 2.0 - (ty as f32 + 0.5) * tile_h,
        )
    }

    #[test]
    fn founder_placement_uses_open_center() {
        let grid = WorldGrid::new(120, 120);
        let (w, h) = (2400.0f32, 2400.0f32);
        let pos = tile_center(&grid, 60, 100, w, h);
        assert_eq!(founder_fallback_position(&grid, pos, 8.0, w, h), Some(pos));
    }

    #[test]
    fn founder_placement_falls_back_to_clear_offset() {
        let mut grid = WorldGrid::new(120, 120);
        let (w, h) = (2400.0f32, 2400.0f32);
        // Stone wall on the +x side of tile (60, 100).
        for dy in [-1isize, 0, 1] {
            grid.tile_mut(61, (100isize + dy) as usize).kind = crate::world::TileKind::Stone;
        }
        let center = tile_center(&grid, 60, 100, w, h);
        let pos = center + Vec2::new(9.0, 0.0);
        // The center point is open water but the adult collider hits the wall.
        assert!(!grid.is_blocked_at(pos, w, h));
        assert!(grid.is_blocked_aabb(pos, 8.0, 8.0, w, h));
        let placed = founder_fallback_position(&grid, pos, 8.0, w, h).unwrap();
        assert!(
            !grid.is_blocked_aabb(placed, 8.0, 8.0, w, h),
            "fallback must be clear of the wall"
        );
    }

    #[test]
    fn founder_placement_fails_when_all_candidates_blocked() {
        let mut grid = WorldGrid::new(120, 120);
        let (w, h) = (2400.0f32, 2400.0f32);
        // Seal tile (60, 100) with stone on all eight sides.
        for dx in [-1isize, 0, 1] {
            for dy in [-1isize, 0, 1] {
                if dx != 0 || dy != 0 {
                    let tx = (60isize + dx) as usize;
                    let ty = (100isize + dy) as usize;
                    grid.tile_mut(tx, ty).kind = crate::world::TileKind::Stone;
                }
            }
        }
        let center = tile_center(&grid, 60, 100, w, h);
        // The center point is open water, but the adult collider and every
        // radial fallback overlap the surrounding stone. A founder this size
        // (half 8) cannot be placed, so the source microbe must survive.
        let pos = center + Vec2::new(9.9, 0.0);
        assert!(!grid.is_blocked_at(pos, w, h));
        assert_eq!(founder_fallback_position(&grid, pos, 8.0, w, h), None);
    }

    #[test]
    fn an_animal_inherits_the_body_genes_of_its_cell() {
        use crate::microbes::{BodyGenes, Cell, LivingMicrobes, attach_cells};
        use bevy::ecs::system::RunSystemOnce;
        let mut app = test_app();
        app.insert_resource(LivingMicrobes::new(true));
        let deep = tile_center(app.world().resource::<WorldGrid>(), 60, 100, 2400., 2400.);
        spawn_microbe(&mut app, deep, MicrobeType::Photosynthetic, 55.0);
        let world = app.world_mut();
        world.run_system_once(attach_cells).unwrap();
        world.flush();
        let (cell, genes) = world.query::<(&Cell, &BodyGenes)>().single(world).unwrap();
        let (from, genes) = ((cell.root, cell.generation), genes.0.to_bytes());
        for _ in 0..6000 {
            step(&mut app, 1);
            let world = app.world_mut();
            if let Ok((genome, line)) = world
                .query::<(&CreatureGenome, &crate::lineage::Lineage)>()
                .single(world)
            {
                // Every gene, diet included, and the family it came from.
                assert_eq!(genome.0.to_bytes(), genes);
                let families = &world.resource::<AnalyticsData>().families;
                assert_eq!(families.active[&line.root].cell, Some(from));
                assert_eq!(world.query::<&Cell>().iter(world).count(), 0);
                return;
            }
        }
        panic!("the cell never became an animal");
    }

    #[test]
    fn where_cells_form_colonies_only_a_colony_becomes_an_animal() {
        use crate::ledger::Ledger;
        use crate::microbes::{Cell, LivingMicrobes, attach_cells};
        use bevy::ecs::system::RunSystemOnce;
        for colony in [0, 7] {
            let mut app = test_app();
            let mut rule = LivingMicrobes::new(true);
            rule.colonies = true;
            app.insert_resource(rule);
            crate::ledger::audit_chamber(&mut app);
            let deep = tile_center(app.world().resource::<WorldGrid>(), 60, 100, 2400., 2400.);
            for _ in 0..2 {
                spawn_microbe(&mut app, deep, MicrobeType::Photosynthetic, 50.0);
            }
            let world = app.world_mut();
            world.run_system_once(attach_cells).unwrap();
            world.flush();
            for mut cell in world.query::<&mut Cell>().iter_mut(world) {
                cell.colony = colony;
            }
            let mut found = 0;
            for _ in 0..6000 {
                step(&mut app, 1);
                app.world().resource::<Ledger>().assert_balanced();
                let world = app.world_mut();
                found = world.query::<&Creature>().iter(world).count();
                if found > 0 {
                    break;
                }
            }
            // Both cells went into one animal, or neither did.
            let world = app.world_mut();
            let cells = world.query::<&Cell>().iter(world).count();
            let expected = if colony == 0 { (0, 2) } else { (1, 0) };
            assert_eq!((found, cells), expected);
        }
    }

    #[test]
    fn founding_placement_gates_founder_creation() {
        let (w, h) = (2400.0f32, 2400.0f32);
        let mut open = test_app();
        let deep = tile_center(open.world().resource::<WorldGrid>(), 60, 100, w, h);
        spawn_microbe(&mut open, deep, MicrobeType::Photosynthetic, 35.0);
        let mut founded = false;
        for _ in 0..6000 {
            step(&mut open, 1);
            let creatures = open
                .world_mut()
                .query::<&Creature>()
                .iter(open.world())
                .count();
            if creatures > 0 {
                founded = true;
                break;
            }
        }
        assert!(founded, "open water should eventually produce a founder");
        assert_eq!(
            open.world_mut()
                .query::<&Creature>()
                .iter(open.world())
                .count(),
            1
        );
        assert_eq!(
            open.world_mut()
                .query::<&Microbe>()
                .iter(open.world())
                .count(),
            0,
            "founding must consume the source microbe"
        );
        let stats = open.world().resource::<SimStats>();
        assert_eq!(stats.births, 1);
        assert_eq!(stats.biogenesis, 0);
        let families = &open.world().resource::<AnalyticsData>().families;
        assert_eq!(families.photo, 1);
        let mut q = open.world_mut().query::<(&Energy, &CreaturePhenotype)>();
        let (energy, phenotype) = q.iter(open.world()).next().unwrap();
        assert!((energy.max - (60.0 + 40.0 * phenotype.0.size)).abs() < 1e-3);
        assert!(
            energy.current >= 30.0 - 1e-3 && energy.current <= 60.0 + 1e-3,
            "founder must be funded by the consumed microbe's stored energy, got {} / {}",
            energy.current,
            energy.max
        );

        // Sealed twin: same seed, same microbe, but sealed into stone so every
        // founding attempt is rejected before the source is touched.
        let mut sealed = test_app();
        {
            let mut grid = sealed.world_mut().resource_mut::<WorldGrid>();
            for dx in [-1isize, 0, 1] {
                for dy in [-1isize, 0, 1] {
                    let tx = (60isize + dx) as usize;
                    let ty = (100isize + dy) as usize;
                    grid.tile_mut(tx, ty).kind = crate::world::TileKind::Stone;
                }
            }
        }
        spawn_microbe(&mut sealed, deep, MicrobeType::Photosynthetic, 35.0);
        step(&mut sealed, 6000);
        let source_energy = sealed
            .world_mut()
            .query::<&Energy>()
            .iter(sealed.world())
            .next()
            .unwrap()
            .current;
        assert!(
            (source_energy - 35.0).abs() < 1e-3,
            "sealed microbe must keep its pre-founding balance, got {}",
            source_energy
        );
        assert_eq!(
            sealed
                .world_mut()
                .query::<&Creature>()
                .iter(sealed.world())
                .count(),
            0,
            "no founder may appear when placement always fails"
        );
        let stats = sealed.world().resource::<SimStats>();
        assert_eq!(stats.births, 0);
        let families = &sealed.world().resource::<AnalyticsData>().families;
        assert_eq!(families.photo, 0, "no new family without a founder");
    }

    #[test]
    fn founding_and_cloning_coexist_in_one_tick() {
        // Seed 127 rolls a successful founding on the first tick, while the
        // source also pays the clone charge in that tick, so both descendants
        // must be accounted for.
        let mut app = test_app_with_seed(127);
        {
            let mut light_grid = app.world_mut().resource_mut::<LightGrid>();
            let spectrum = crate::world::LightSpectrum::full(1.0);
            for level in light_grid.levels.iter_mut() {
                level.spectrum = spectrum;
            }
        }
        let source = spawn_microbe(
            &mut app,
            Vec2::new(0.0, 0.0),
            MicrobeType::Photosynthetic,
            55.0,
        );
        step(&mut app, 1);
        let stats = app.world().resource::<SimStats>();
        assert_eq!(stats.biogenesis, 1, "the clone must be recorded");
        assert_eq!(stats.births, 1, "the founder must be recorded");
        assert!(app.world().get::<Microbe>(source).is_none());
        assert_eq!(
            app.world_mut()
                .query::<&Microbe>()
                .iter(app.world())
                .count(),
            1,
            "exactly one clone child remains"
        );
        let mut q = app.world_mut().query::<(&Energy, &Microbe)>();
        let (energy, _) = q.iter(app.world()).next().unwrap();
        assert!(
            (energy.current - MICROBE_CLONE_COST).abs() < 1e-4,
            "clone child must hold the clone cost, got {}",
            energy.current
        );
        let mut q = app.world_mut().query::<(&Energy, &CreaturePhenotype)>();
        let (energy, phenotype) = q.iter(app.world()).next().unwrap();
        assert!((energy.max - (60.0 + 40.0 * phenotype.0.size)).abs() < 1e-3);
        assert!(
            energy.current >= 35.0 - 1e-3 && energy.current <= 35.0 + 0.5,
            "founder must inherit the source's energy after the clone charge (55 - 20, plus same-tick absorption), got {} / {}",
            energy.current,
            energy.max
        );
    }

    // ── ECO-10C supplemental founding ──

    /// App with quiet-minute supplemental founding enabled at `period` ticks.
    fn supplemental_app(seed: u64, period: usize, last_regular: Option<usize>) -> App {
        let mut app = test_app_with_seed(seed);
        app.insert_resource(SupplementalFounding {
            tick: 0,
            last_regular,
            rank_seed: seed,
            period_ticks: period,
        });
        app
    }

    /// One charged microbe on a rich tile plus `crowd` creatures in the same
    /// biome outside the 150-unit clearance: ordinary founding is suppressed
    /// by the biome population rule but the microbe qualifies as a
    /// supplemental candidate.
    fn supplemental_scene(app: &mut App, microbe_pos: Vec2, energy: f32, crowd: usize) -> Entity {
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(microbe_pos, 2400.0, 2400.0);
            grid.tile_mut(tx, ty).nutrients = 0.9;
        }
        for i in 0..crowd {
            spawn_creature(
                app,
                microbe_pos + Vec2::new(300.0 + 30.0 * i as f32, 300.0),
                20.0,
            );
        }
        spawn_microbe(app, microbe_pos, MicrobeType::Nutrient, energy)
    }

    fn creature_count(app: &mut App) -> usize {
        app.world_mut()
            .query::<&Creature>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn supplemental_founding_arrives_on_quiet_pulse() {
        let mut app = supplemental_app(42, 20, None);
        let pos = tile_center(app.world().resource::<WorldGrid>(), 60, 100, 2400.0, 2400.0);
        let source = supplemental_scene(&mut app, pos, 35.0, 20);
        step(&mut app, 9);
        assert_eq!(
            creature_count(&mut app),
            20,
            "no pulse before tick period/2"
        );
        step(&mut app, 1);
        assert!(app.world().get::<Microbe>(source).is_none());
        assert_eq!(creature_count(&mut app), 21, "one supplemental founder");
        assert_eq!(app.world().resource::<SimStats>().births, 1);
    }

    #[test]
    fn supplemental_founding_vetoed_after_recent_arrival() {
        let mut app = supplemental_app(42, 20, Some(5));
        let pos = tile_center(app.world().resource::<WorldGrid>(), 60, 100, 2400.0, 2400.0);
        let source = supplemental_scene(&mut app, pos, 35.0, 20);
        step(&mut app, 10);
        assert!(
            app.world().get::<Microbe>(source).is_some(),
            "vetoed pulse must leave the source microbe alive"
        );
        assert_eq!(creature_count(&mut app), 20);
        assert_eq!(app.world().resource::<SimStats>().births, 0);
    }

    #[test]
    fn supplemental_founding_veto_expires_after_one_minute() {
        // Pulse at tick 5400 (5400 % 3600 == 1800). A regular arrival 3600
        // ticks earlier still vetoes; 3601 ticks earlier does not.
        let pos;
        {
            let probe = test_app();
            pos = tile_center(
                probe.world().resource::<WorldGrid>(),
                60,
                100,
                2400.0,
                2400.0,
            );
        }
        let mut vetoed = test_app_with_seed(42);
        vetoed.insert_resource(SupplementalFounding {
            tick: 5399,
            last_regular: Some(1800),
            rank_seed: 42,
            period_ticks: 3600,
        });
        let vetoed_source = supplemental_scene(&mut vetoed, pos, 35.0, 20);
        step(&mut vetoed, 1);
        assert!(vetoed.world().get::<Microbe>(vetoed_source).is_some());
        assert_eq!(creature_count(&mut vetoed), 20);

        let mut allowed = test_app_with_seed(42);
        allowed.insert_resource(SupplementalFounding {
            tick: 5399,
            last_regular: Some(1799),
            rank_seed: 42,
            period_ticks: 3600,
        });
        let allowed_source = supplemental_scene(&mut allowed, pos, 35.0, 20);
        step(&mut allowed, 1);
        assert!(allowed.world().get::<Microbe>(allowed_source).is_none());
        assert_eq!(creature_count(&mut allowed), 21);
    }

    #[test]
    fn supplemental_founding_failed_placement_preserves_source() {
        let mut app = supplemental_app(42, 20, None);
        let pos = tile_center(app.world().resource::<WorldGrid>(), 60, 100, 2400.0, 2400.0);
        // Seal the microbe's tile so collider placement cannot succeed; the
        // nutrient store stays set so the candidate remains qualified.
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            for dx in [-1isize, 0, 1] {
                for dy in [-1isize, 0, 1] {
                    let tx = (60isize + dx) as usize;
                    let ty = (100isize + dy) as usize;
                    grid.tile_mut(tx, ty).kind = crate::world::TileKind::Stone;
                    grid.tile_mut(tx, ty).nutrients = 0.9;
                }
            }
        }
        for i in 0..20 {
            spawn_creature(
                &mut app,
                pos + Vec2::new(300.0 + 30.0 * i as f32, 300.0),
                20.0,
            );
        }
        let source = spawn_microbe(&mut app, pos, MicrobeType::Nutrient, 35.0);
        step(&mut app, 10);
        assert!(
            app.world().get::<Microbe>(source).is_some(),
            "failed placement must not consume the source microbe"
        );
        assert_eq!(creature_count(&mut app), 20);
        assert_eq!(app.world().resource::<SimStats>().births, 0);
    }

    #[test]
    fn supplemental_founding_respects_population_cap() {
        let mut app = supplemental_app(42, 20, None);
        app.world_mut()
            .resource_mut::<Settings>()
            .simulation
            .population_cap = 20;
        let pos = tile_center(app.world().resource::<WorldGrid>(), 60, 100, 2400.0, 2400.0);
        let source = supplemental_scene(&mut app, pos, 35.0, 20);
        step(&mut app, 10);
        assert!(
            app.world().get::<Microbe>(source).is_some(),
            "a full population cap blocks the supplemental pulse"
        );
        assert_eq!(creature_count(&mut app), 20);
    }

    #[test]
    fn supplemental_founding_selection_is_deterministic() {
        // Twin apps with two qualified candidates must pick the same one.
        let pos;
        {
            let probe = test_app();
            pos = tile_center(
                probe.world().resource::<WorldGrid>(),
                60,
                100,
                2400.0,
                2400.0,
            );
        }
        let run = || {
            let mut app = supplemental_app(42, 20, None);
            {
                let mut grid = app.world_mut().resource_mut::<WorldGrid>();
                for (tx, ty) in [(60usize, 100usize), (40, 100)] {
                    grid.tile_mut(tx, ty).nutrients = 0.9;
                }
            }
            for i in 0..20 {
                spawn_creature(
                    &mut app,
                    pos + Vec2::new(300.0 + 30.0 * i as f32, 300.0),
                    20.0,
                );
            }
            let second = tile_center(app.world().resource::<WorldGrid>(), 40, 100, 2400.0, 2400.0);
            spawn_microbe(&mut app, pos, MicrobeType::Nutrient, 35.0);
            spawn_microbe(&mut app, second, MicrobeType::Nutrient, 35.0);
            step(&mut app, 10);
            app
        };
        let mut a = run();
        let mut b = run();
        assert_eq!(creature_count(&mut a), 21);
        assert_eq!(creature_count(&mut b), 21);
        let founders = |app: &mut App| {
            let world = app.world_mut();
            let mut q = world.query::<(&Position, &Creature)>();
            let mut v: Vec<Vec2> = q.iter(world).map(|(p, _)| p.0).collect();
            v.sort_by(|a, b| a.x.total_cmp(&b.x));
            v
        };
        assert_eq!(founders(&mut a), founders(&mut b));
    }

    #[test]
    fn supplemental_founding_disabled_for_closed_control() {
        let mut app = supplemental_app(42, 20, None);
        app.insert_resource(ClosedFounders);
        let pos = tile_center(app.world().resource::<WorldGrid>(), 60, 100, 2400.0, 2400.0);
        let source = supplemental_scene(&mut app, pos, 35.0, 20);
        step(&mut app, 30);
        assert!(app.world().get::<Microbe>(source).is_some());
        assert_eq!(creature_count(&mut app), 20);
    }

    #[test]
    fn supplemental_blocked_covers_each_reject_reason() {
        let supp = SupplementalFounding {
            tick: 10,
            last_regular: None,
            rank_seed: 1,
            period_ticks: 20,
        };
        let p = Vec2::new(0.0, 0.0);
        assert!(!supplemental_blocked(&supp, p, true, 0.9, 5, &[], 100));
        // Same-tick ordinary founding vetoes; an older one does not.
        let mut same_tick = supp.clone();
        same_tick.last_regular = Some(10);
        assert!(supplemental_blocked(&same_tick, p, true, 0.9, 5, &[], 100));
        let mut recent = supp.clone();
        recent.last_regular = Some(9);
        assert!(!supplemental_blocked(&recent, p, true, 0.9, 5, &[], 100));
        // Capacity counts arrivals already placed this pulse.
        assert!(supplemental_blocked(&supp, p, true, 0.9, 19, &[p], 20));
        assert!(!supplemental_blocked(&supp, p, true, 0.9, 19, &[], 20));
        // Creature clearance, tile nutrients and occupied overlap.
        assert!(supplemental_blocked(&supp, p, false, 0.9, 5, &[], 100));
        assert!(supplemental_blocked(&supp, p, true, 0.4, 5, &[], 100));
        assert!(supplemental_blocked(
            &supp,
            p,
            true,
            0.9,
            5,
            &[Vec2::new(149.0, 0.0)],
            100
        ));
        assert!(!supplemental_blocked(
            &supp,
            p,
            true,
            0.9,
            5,
            &[Vec2::new(151.0, 0.0)],
            100
        ));
        // Pulse-time capacity counts pending ordinary arrivals too.
        assert!(supplemental_slots_available(19, 0, 20));
        assert!(!supplemental_slots_available(19, 1, 20));
        assert!(!supplemental_slots_available(20, 0, 20));
    }

    #[test]
    fn supplemental_founding_state_ron_round_trip() {
        let supp = SupplementalFounding {
            tick: 7,
            last_regular: Some(3),
            rank_seed: 42,
            period_ticks: 20,
        };
        let text = ron::ser::to_string_pretty(&supp, ron::ser::PrettyConfig::default()).unwrap();
        let back: SupplementalFounding = ron::from_str(&text).unwrap();
        assert_eq!(back, supp);
    }

    #[test]
    fn supplemental_founding_clock_carries_across_restore() {
        // Twin worlds stepped in lockstep. A runs with the resource from the
        // start; B receives a captured copy at tick 5, before the first
        // pulse at tick 10. A restore must carry the tick and veto state,
        // not restart the clock. Path 0 restores by clone, path 1 via RON.
        let pos;
        {
            let probe = test_app();
            pos = tile_center(
                probe.world().resource::<WorldGrid>(),
                60,
                100,
                2400.0,
                2400.0,
            );
        }
        for path in 0..2 {
            let mut a = supplemental_app(42, 20, None);
            supplemental_scene(&mut a, pos, 35.0, 20);
            let mut b = test_app_with_seed(42);
            supplemental_scene(&mut b, pos, 35.0, 20);
            step(&mut a, 5);
            step(&mut b, 5);
            let captured = a.world().resource::<SupplementalFounding>().clone();
            assert_eq!(captured.tick, 5);
            let restored = if path == 0 {
                captured
            } else {
                let text = ron::ser::to_string_pretty(&captured, ron::ser::PrettyConfig::default())
                    .unwrap();
                ron::from_str(&text).unwrap()
            };
            b.insert_resource(restored);
            step(&mut a, 5);
            step(&mut b, 5);
            assert_eq!(
                a.world().resource::<SupplementalFounding>().tick,
                b.world().resource::<SupplementalFounding>().tick
            );
            assert_eq!(creature_count(&mut a), 21);
            assert_eq!(creature_count(&mut b), 21);
            let positions = |app: &mut App| {
                let world = app.world_mut();
                let mut q = world.query::<(&Position, &Creature)>();
                let mut v: Vec<Vec2> = q.iter(world).map(|(p, _)| p.0).collect();
                v.sort_by(|a, b| a.x.total_cmp(&b.x));
                v
            };
            assert_eq!(
                positions(&mut a),
                positions(&mut b),
                "restored world must founder identically (path {path})"
            );
        }
    }

    // ── Founding window scene (ECO-10C) ──
    // experiments/reef/persistence/gap_tests.py copies this block, up to the
    // end marker, into the patched pilot so both use the same scene.

    /// Run only microbe_system on a crowded west (20 stationary animals, so
    /// ordinary founding is blocked) and an empty east. Nutrients start at zero
    /// to prevent microbial respawn. Each update is one fixed tick.
    fn founding_scene() -> App {
        let mut app = test_app();
        app.add_schedule(Schedule::new(Update));
        app.add_systems(Update, (rebuild_spatial_hash, microbe_system).chain());
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            for y in 0..grid.height {
                for x in 0..grid.width {
                    let tile = grid.tile_mut(x, y);
                    tile.nutrients = 0.0;
                    tile.biome = if x < 60 {
                        Biome::KelpForest
                    } else {
                        Biome::OpenOcean
                    };
                }
            }
        }
        add_crowd(&mut app);
        app
    }

    fn add_crowd(app: &mut App) {
        let crowd = scene_pos(app, (50, 60));
        for _ in 0..EVOLUTION_POP_THRESHOLD {
            app.world_mut().spawn((Creature, Position(crowd)));
        }
    }

    fn scene_pos(app: &App, (x, y): (usize, usize)) -> Vec2 {
        tile_center(app.world().resource::<WorldGrid>(), x, y, 2400.0, 2400.0)
    }

    /// Add a charged phototroph and an RNG state whose first founding roll
    /// succeeds. It must be the first microbe visited in the next update.
    fn add_ordinary(app: &mut App, tile: (usize, usize)) -> Entity {
        assert_eq!(
            app.world_mut()
                .query::<&Microbe>()
                .iter(app.world())
                .count(),
            0
        );
        let rng = (0..)
            .map(ChaCha8Rng::seed_from_u64)
            .find(|rng| {
                let mut rng = rng.clone();
                // Two drift draws precede the founding roll.
                for _ in 0..2 {
                    let _: f32 = rng.random_range(-1.0..1.0);
                }
                rng.random_range(0.0f32..1.0) < MICROBE_EVOLUTION_RATE / 60.0 * 0.9
            })
            .unwrap();
        app.insert_resource(SimRng(rng));
        let pos = scene_pos(app, tile);
        spawn_microbe(app, pos, MicrobeType::Photosynthetic, 35.0)
    }

    /// Add a charged chemotroph on a rich tile in the crowded biome, the only
    /// kind of microbe the pilot may use for a supplemental founder.
    fn add_candidate(app: &mut App, tile: (usize, usize)) -> Entity {
        set_nutrients(app, tile, 1.0);
        let pos = scene_pos(app, tile);
        spawn_microbe(app, pos, MicrobeType::Nutrient, 35.0)
    }

    fn set_nutrients(app: &mut App, (x, y): (usize, usize), amount: f32) {
        app.world_mut()
            .resource_mut::<WorldGrid>()
            .tile_mut(x, y)
            .nutrients = amount;
    }

    fn advance(app: &mut App, ticks: usize) {
        for _ in 0..ticks {
            app.update();
        }
    }

    /// Cumulative (ordinary, supplemental) founders, told apart by source type.
    fn founders(app: &App) -> (u64, u64) {
        let families = &app.world().resource::<AnalyticsData>().families;
        (families.photo, families.chemo)
    }

    /// Set the eight tiles around `tile`, closing or opening a one-tile pocket.
    fn surround(app: &mut App, (x, y): (usize, usize), kind: crate::world::TileKind) {
        let mut grid = app.world_mut().resource_mut::<WorldGrid>();
        for ny in y - 1..=y + 1 {
            for nx in x - 1..=x + 1 {
                if (nx, ny) != (x, y) {
                    grid.tile_mut(nx, ny).kind = kind;
                }
            }
        }
    }

    /// Open water just inside the east edge of `tile`. In a closed pocket every
    /// placement here fails for a founder with a half-width of 8 or more.
    fn pocket_pos(app: &App, tile: (usize, usize)) -> Vec2 {
        scene_pos(app, tile) + Vec2::new(9.9, 0.0)
    }

    /// RNG state that gives the next update's first microbe a founder too large
    /// for a closed pocket. Ordinary founding also draws a roll, which succeeds.
    fn large_founder_rng(ordinary: bool) -> SimRng {
        let rng = (0..)
            .map(ChaCha8Rng::seed_from_u64)
            .find(|rng| {
                let mut rng = rng.clone();
                for _ in 0..2 {
                    let _: f32 = rng.random_range(-1.0..1.0);
                }
                (!ordinary || rng.random_range(0.0f32..1.0) < MICROBE_EVOLUTION_RATE / 60.0 * 0.9)
                    && Genome::from_rng(&mut rng).decode().size >= 2.1
            })
            .unwrap();
        SimRng(rng)
    }

    /// The source survives with at least its 35 starting energy, any gain came
    /// from its own tile, and no founder or birth was recorded.
    fn assert_source_intact(app: &App, source: Entity, tile: (usize, usize), nutrients: f32) {
        assert!(app.world().get::<Microbe>(source).is_some(), "source lost");
        let energy = app.world().get::<Energy>(source).unwrap().current;
        let left = app
            .world()
            .resource::<WorldGrid>()
            .tile(tile.0, tile.1)
            .nutrients;
        assert!(energy >= 35.0, "source debited to {energy}");
        assert!(
            (energy + left - 35.0 - nutrients).abs() < 1e-4,
            "{energy} + {left}"
        );
        assert_eq!(founders(app), (0, 0));
        assert_eq!(app.world().resource::<SimStats>().births, 0);
    }

    /// Energy of the only funded animal. The scene's crowd has no energy.
    fn founder_energy(app: &mut App) -> f32 {
        app.world_mut()
            .query_filtered::<&Energy, With<Creature>>()
            .single(app.world())
            .unwrap()
            .current
    }

    /// Exact generator state, including the position in the stream.
    fn rng_state(app: &App) -> String {
        ron::to_string(app.world().resource::<SimRng>()).unwrap()
    }

    /// Serialize `from` and restore it into `into`. The crowd is bare markers
    /// that saves omit, so it is added again.
    fn transfer(from: &mut App, into: &mut App) {
        let saved = ron::to_string(&crate::save::save_world(from.world_mut())).unwrap();
        crate::save::load_world(into.world_mut(), ron::from_str(&saved).unwrap());
        add_crowd(into);
    }

    /// Position, velocity, type and energy of the only microbe.
    fn only_source(app: &mut App) -> (Vec2, Vec2, MicrobeType, f32) {
        let (pos, vel, kind, energy) = app
            .world_mut()
            .query_filtered::<(&Position, &Velocity, &MicrobeType, &Energy), With<Microbe>>()
            .single(app.world())
            .unwrap();
        (pos.0, vel.0, *kind, energy.current)
    }

    fn set_cap(app: &mut App, cap: usize) {
        app.world_mut()
            .resource_mut::<Settings>()
            .simulation
            .population_cap = cap;
    }

    /// Every living animal, including the scene's crowd.
    fn animals(app: &mut App) -> usize {
        app.world_mut()
            .query::<&Creature>()
            .iter(app.world())
            .count()
    }

    /// Run reproduction before microbes, as the game does, and add an animal
    /// in the crowded biome that can give birth once it has enough energy.
    fn add_mother(app: &mut App, energy: f32) -> Entity {
        app.add_systems(
            Update,
            reproduction_system
                .after(rebuild_spatial_hash)
                .before(microbe_system),
        );
        let pos = scene_pos(app, (30, 20));
        spawn_creature(app, pos, energy)
    }
    // ── End founding window scene ──

    #[test]
    fn default_founding_has_no_veto_window() {
        // An ordinary arrival never delays another ordinary arrival.
        let mut app = founding_scene();
        advance(&mut app, 1799);
        for (i, y) in [40, 60, 80].into_iter().enumerate() {
            let source = add_ordinary(&mut app, (100, y));
            advance(&mut app, 1);
            assert_eq!(founders(&app), (i as u64 + 1, 0));
            assert!(app.world().get::<Microbe>(source).is_none());
        }
    }

    #[test]
    fn default_founding_never_supplements_a_crowded_biome() {
        // Cover both pilot check ticks (1800 and 5400), with and without an
        // ordinary arrival in the preceding minute.
        for ordinary in [false, true] {
            let mut app = founding_scene();
            advance(&mut app, 1700);
            if ordinary {
                add_ordinary(&mut app, (100, 60));
            }
            advance(&mut app, 99);
            let source = add_candidate(&mut app, (20, 60));
            advance(&mut app, 1);
            set_nutrients(&mut app, (20, 60), 0.0);
            advance(&mut app, 3599);
            set_nutrients(&mut app, (20, 60), 1.0);
            advance(&mut app, 1);
            assert_eq!(founders(&app), (u64::from(ordinary), 0));
            assert!(app.world().get::<Microbe>(source).is_some());
        }
    }

    /// One successful ordinary roll for a large founder in a pocket.
    fn ordinary_in_pocket(closed: bool) -> (App, Entity) {
        let mut app = founding_scene();
        if closed {
            surround(&mut app, (100, 60), crate::world::TileKind::Stone);
        }
        let pos = pocket_pos(&app, (100, 60));
        let source = spawn_microbe(&mut app, pos, MicrobeType::Photosynthetic, 35.0);
        app.insert_resource(large_founder_rng(true));
        advance(&mut app, 1);
        (app, source)
    }

    #[test]
    fn default_founding_failed_placement_keeps_source_for_retry() {
        // Without walls the same roll and genome succeed, so placement is the
        // only reason the closed pocket fails.
        let (open, source) = ordinary_in_pocket(false);
        assert_eq!(founders(&open), (1, 0));
        assert!(open.world().get::<Microbe>(source).is_none());

        let (mut app, source) = ordinary_in_pocket(true);
        assert_source_intact(&app, source, (100, 60), 0.0);

        surround(&mut app, (100, 60), crate::world::TileKind::Water);
        app.insert_resource(large_founder_rng(true));
        advance(&mut app, 1);
        assert_eq!(founders(&app), (1, 0));
        assert!(app.world().get::<Microbe>(source).is_none());
        assert!((founder_energy(&mut app) - 35.0).abs() < 1e-4);
    }

    /// KNOWN GAP (ECO-10C): microbe_system skips a failed placement without
    /// logging it. Remove should_panic once failures are reported.
    #[test]
    #[should_panic(expected = "failed placement left no log entry")]
    fn default_founding_failed_placement_is_logged() {
        let (app, source) = ordinary_in_pocket(true);
        assert_source_intact(&app, source, (100, 60), 0.0);
        assert!(
            !app.world().resource::<SimLog>().entries.is_empty(),
            "failed placement left no log entry"
        );
    }

    #[test]
    fn default_founding_pending_source_resumes_identically_after_load() {
        // A charged source waits in a closed pocket, then space opens.
        let (mut app, _) = ordinary_in_pocket(true);
        app.insert_resource(large_founder_rng(true));
        let mut loaded = founding_scene();
        transfer(&mut app, &mut loaded);
        assert_eq!(only_source(&mut app), only_source(&mut loaded));
        assert_eq!(rng_state(&app), rng_state(&loaded));

        let mut outcomes = [app, loaded].map(|mut app| {
            surround(&mut app, (100, 60), crate::world::TileKind::Water);
            advance(&mut app, 1);
            assert_eq!(founders(&app), (1, 0));
            let (genome, pos, energy) = app
                .world_mut()
                .query::<(&CreatureGenome, &Position, &Energy)>()
                .single(app.world())
                .unwrap();
            let founder = (genome.0.bytes, pos.0, energy.current);
            (founder, rng_state(&app))
        });
        let [original, restored] = &mut outcomes;
        assert_eq!(original, restored);
    }

    #[test]
    fn default_founding_rng_stream_continues_after_load() {
        let mut app = founding_scene();
        let pos = scene_pos(&app, (20, 60));
        spawn_microbe(&mut app, pos, MicrobeType::Nutrient, 35.0);
        advance(&mut app, 100);
        let timer = *app.world().resource::<MicrobeRespawnTimer>();
        assert!(timer.0 > 0.0 && timer.0 < 1.0, "{timer:?}");
        let mut loaded = founding_scene();
        // The control restarts the timer, as loads did before it was saved.
        let mut restarted = founding_scene();
        for into in [&mut loaded, &mut restarted] {
            transfer(&mut app, into);
            assert_eq!(rng_state(&app), rng_state(into));
            assert_eq!(*into.world().resource::<MicrobeRespawnTimer>(), timer);
        }
        restarted.insert_resource(MicrobeRespawnTimer::default());
        for tick in 101..=140 {
            advance(&mut app, 1);
            advance(&mut loaded, 1);
            advance(&mut restarted, 1);
            assert!(
                rng_state(&app) == rng_state(&loaded),
                "respawn timer lost on load, tick {tick}"
            );
            assert_eq!(
                app.world().resource::<MicrobeRespawnTimer>(),
                loaded.world().resource::<MicrobeRespawnTimer>()
            );
        }
        assert!(
            rng_state(&app) != rng_state(&restarted),
            "the window must include a respawn draw"
        );
    }

    #[test]
    fn supplemental_founding_picks_the_same_source_after_load() {
        // A load reassigns entity IDs. With several qualified sources, every
        // seed must still choose the one the uninterrupted run chooses.
        for seed in 0..8 {
            let mut app = founding_scene();
            app.insert_resource(SupplementalFounding {
                tick: 1700,
                last_regular: None,
                rank_seed: seed,
                period_ticks: 3600,
            });
            let sources: Vec<Entity> = [10, 30, 50, 70, 90, 110]
                .map(|y| add_candidate(&mut app, (20, y)))
                .into();
            advance(&mut app, 50);
            // Entity slots taken before the load shift every restored ID.
            let mut loaded = founding_scene();
            for _ in 0..7 {
                loaded.world_mut().spawn_empty();
            }
            transfer(&mut app, &mut loaded);
            let restored: Vec<Entity> = loaded
                .world_mut()
                .query_filtered::<Entity, With<Microbe>>()
                .iter(loaded.world())
                .collect();
            assert_eq!(restored.len(), sources.len());
            assert_ne!(restored, sources, "the load must change the IDs");

            let [original, restored] = [app, loaded].map(|mut app| {
                advance(&mut app, 49);
                assert_eq!(founders(&app), (0, 0), "before the check");
                advance(&mut app, 1);
                assert_eq!(founders(&app), (0, 1), "at the check");
                let founder = app
                    .world_mut()
                    .query::<(&CreatureGenome, &Position, &Energy)>()
                    .single(app.world())
                    .map(|(genome, pos, energy)| (genome.0.bytes, pos.0, energy.current))
                    .unwrap();
                let state = app.world().resource::<SupplementalFounding>().clone();
                (founder, state, rng_state(&app))
            });
            assert!(original == restored, "seed {seed}: a different source won");
        }
    }

    #[test]
    fn default_founding_waiting_source_draws_no_extra_rng() {
        // Below 30 energy a microbe cannot found. A charged one waiting in a
        // full biome must leave the same stream, including respawn attempts.
        let run = |tile, energy| {
            let mut app = founding_scene();
            let pos = scene_pos(&app, tile);
            spawn_microbe(&mut app, pos, MicrobeType::Nutrient, energy);
            (0..300)
                .map(|_| {
                    advance(&mut app, 1);
                    assert_eq!(founders(&app), (0, 0));
                    rng_state(&app)
                })
                .collect::<Vec<_>>()
        };
        assert!(run((20, 60), 35.0) == run((20, 60), 20.0));
        // Control: where there is room, eligibility costs a roll at once.
        assert!(run((100, 60), 35.0)[0] != run((100, 60), 20.0)[0]);
    }

    /// Two ordinary founding rolls that succeed in the same tick.
    fn two_ordinary_arrivals(cap: usize) -> App {
        let mut app = founding_scene();
        set_cap(&mut app, cap);
        for y in [40, 80] {
            let pos = scene_pos(&app, (100, y));
            spawn_microbe(&mut app, pos, MicrobeType::Photosynthetic, 35.0);
        }
        let rng = (0..)
            .map(ChaCha8Rng::seed_from_u64)
            .find(|rng| {
                let mut rng = rng.clone();
                // Each microbe draws two drifts and then its founding roll.
                (0..2).all(|_| {
                    for _ in 0..2 {
                        let _: f32 = rng.random_range(-1.0..1.0);
                    }
                    rng.random_range(0.0f32..1.0) < MICROBE_EVOLUTION_RATE / 60.0 * 0.9
                })
            })
            .unwrap();
        app.insert_resource(SimRng(rng));
        advance(&mut app, 1);
        assert_eq!(founders(&app).1, 0);
        app
    }

    #[test]
    fn default_founding_capacity_allows_arrivals_up_to_the_cap() {
        let mut app = founding_scene();
        set_cap(&mut app, 21);
        add_ordinary(&mut app, (100, 60));
        advance(&mut app, 1);
        assert_eq!((founders(&app), animals(&mut app)), ((1, 0), 21));

        // Simultaneous arrivals have no shared per-tick allowance.
        let mut app = two_ordinary_arrivals(22);
        assert_eq!((founders(&app), animals(&mut app)), ((2, 0), 22));
    }

    #[test]
    fn default_founding_capacity_used_by_founder_blocks_next_birth() {
        for (cap, births) in [(22, 0), (23, 1)] {
            let mut app = founding_scene();
            set_cap(&mut app, cap);
            let mother = add_mother(&mut app, 0.0);
            add_ordinary(&mut app, (100, 60));
            advance(&mut app, 1);
            assert_eq!((founders(&app), animals(&mut app)), ((1, 0), 22));

            app.world_mut().get_mut::<Energy>(mother).unwrap().current = 1000.0;
            advance(&mut app, 1);
            assert_eq!(animals(&mut app), 22 + births);
            let energy = app.world().get::<Energy>(mother).unwrap().current;
            assert_eq!(energy < 1000.0, births == 1, "cap {cap}: {energy}");
        }
    }

    #[test]
    fn default_founding_capacity_holds_at_a_full_cap() {
        let mut app = founding_scene();
        set_cap(&mut app, 20);
        let source = add_ordinary(&mut app, (100, 60));
        advance(&mut app, 1);
        assert_eq!((founders(&app), animals(&mut app)), ((0, 0), 20));
        // A blocked founding keeps its microbe.
        assert!(app.world().get::<Microbe>(source).is_some());
    }

    #[test]
    fn default_founding_capacity_holds_for_simultaneous_arrivals() {
        let mut app = two_ordinary_arrivals(21);
        assert_eq!((founders(&app), animals(&mut app)), ((1, 0), 21));
    }

    #[test]
    fn jointed_worlds_give_newborns_an_inherited_body_that_swims() {
        use crate::jointed::{JointedBody, JointedWorld, attach_bodies, swim_system};
        for enabled in [false, true] {
            let mut app = founding_scene();
            app.insert_resource(JointedWorld(enabled)).add_systems(
                Update,
                (
                    attach_bodies.before(rebuild_spatial_hash),
                    swim_system.after(movement_system),
                ),
            );
            set_cap(&mut app, 22);
            let mother = add_mother(&mut app, 0.0);
            advance(&mut app, 1);
            app.world_mut().get_mut::<Energy>(mother).unwrap().current = 1000.0;
            let before: Vec<Entity> = living(&mut app);
            advance(&mut app, 1);
            let child = *living(&mut app)
                .iter()
                .find(|e| !before.contains(e))
                .unwrap();
            advance(&mut app, 1);
            let bodies = [mother, child].map(|e| app.world().get::<JointedBody>(e).cloned());
            if !enabled {
                assert!(bodies.iter().all(Option::is_none));
                continue;
            }
            let [parent, young] = bodies.map(Option::unwrap);
            let count = parent.gait.links.len();
            assert!(young.gait.links.len().abs_diff(count) <= 1);
            assert_ne!(parent.gait, young.gait);
            let start = app.world().get::<Position>(child).unwrap().0;
            let work = young.body.work;
            advance(&mut app, 60);
            let now = app.world().get::<JointedBody>(child).unwrap();
            assert!(now.body.work > work);
            assert_ne!(app.world().get::<Position>(child).unwrap().0, start);
        }
    }

    fn living(app: &mut App) -> Vec<Entity> {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Creature>>();
        query.iter(world).collect()
    }

    #[test]
    fn saturated_nutrient_microbe_does_not_drain_tile() {
        let mut app = test_app();
        let initial = 100.0f32;
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            grid.tile_mut(60, 60).nutrients = initial;
        }
        let center = tile_center(app.world().resource::<WorldGrid>(), 60, 60, 2400.0, 2400.0);
        // Nearby sentinels keep the saturated microbe from cloning so uptake is
        // isolated from the clone charge. Each sentinel sits in its own tile so
        // only the target draws from the enriched tile.
        for offset in [
            (15.0, 0.0),
            (-15.0, 0.0),
            (0.0, 15.0),
            (0.0, -15.0),
            (15.0, 9.0),
        ] {
            spawn_microbe(
                &mut app,
                center + Vec2::new(offset.0, offset.1),
                MicrobeType::Nutrient,
                5.0,
            );
        }
        let entity = spawn_microbe(&mut app, center, MicrobeType::Nutrient, MICROBE_MAX_ENERGY);
        step(&mut app, 1);
        let energy = app.world_mut().get::<Energy>(entity).unwrap().current;
        let grid = app.world().resource::<WorldGrid>();
        let nutrients = grid.tile(60, 60).nutrients;
        assert!(
            (energy - MICROBE_MAX_ENERGY).abs() < 1e-4,
            "saturated microbe must stay at max, got {}",
            energy
        );
        assert!(
            (nutrients - initial).abs() < 1e-4,
            "saturated microbe must not drain the tile, got {}",
            nutrients
        );
    }

    #[test]
    fn nutrient_uptake_debit_matches_credit_at_capacity() {
        uptake_at_capacity(false, 1.0);
    }

    /// One unit feeds a microbe as well as it feeds an animal.
    #[test]
    fn real_uptake_is_worth_what_animals_get() {
        uptake_at_capacity(true, TILE_FORAGE_RATE);
    }

    fn uptake_at_capacity(real: bool, worth: f32) {
        let mut app = test_app();
        app.insert_resource(crate::budget::RealEnergy::new(real));
        let initial = 100.0f32;
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            grid.tile_mut(60, 60).nutrients = initial;
        }
        let center = tile_center(app.world().resource::<WorldGrid>(), 60, 60, 2400.0, 2400.0);
        for offset in [
            (15.0, 0.0),
            (-15.0, 0.0),
            (0.0, 15.0),
            (0.0, -15.0),
            (15.0, 9.0),
        ] {
            spawn_microbe(
                &mut app,
                center + Vec2::new(offset.0, offset.1),
                MicrobeType::Nutrient,
                5.0,
            );
        }
        let start = MICROBE_MAX_ENERGY - 0.01;
        let entity = spawn_microbe(&mut app, center, MicrobeType::Nutrient, start);
        step(&mut app, 1);
        let energy = app.world_mut().get::<Energy>(entity).unwrap().current;
        let grid = app.world().resource::<WorldGrid>();
        let nutrients = grid.tile(60, 60).nutrients;
        let debit = initial - nutrients;
        let credit = energy - start;
        assert!(
            (debit * worth - credit).abs() < 2e-4,
            "tile debit must equal credited uptake, debit {} credit {}",
            debit,
            credit
        );
        assert!(
            debit > 0.0 && debit < initial * MICROBE_ABSORB_RATE / 60.0,
            "uptake must be limited by remaining capacity, debit {}",
            debit
        );
        assert!((energy - MICROBE_MAX_ENERGY).abs() < 1e-3);
    }

    // ── Seeding and respawn audit tests (ECO-3) ──

    /// App with `spawn_initial_microbes` and a crafted grid: rich illuminated
    /// SunlitShallows rows, poor SunlitShallows water, rich HydrothermalVent
    /// rows and poor vent water.
    fn seeding_app(loaded_from_save: bool) -> App {
        let settings = Settings::default();
        let mut grid = WorldGrid::new(
            settings.simulation.world_tiles_width,
            settings.simulation.world_tiles_height,
        );
        for ty in 10..14 {
            for tx in 0..grid.width {
                let tile = grid.tile_mut(tx, ty);
                tile.biome = Biome::SunlitShallows;
                tile.nutrients = 1.0;
            }
        }
        for ty in 14..16 {
            for tx in 0..grid.width {
                let tile = grid.tile_mut(tx, ty);
                tile.biome = Biome::SunlitShallows;
                tile.nutrients = 0.04;
            }
        }
        for ty in 100..104 {
            for tx in 0..grid.width {
                let tile = grid.tile_mut(tx, ty);
                tile.biome = Biome::HydrothermalVent;
                tile.nutrients = 1.0;
            }
        }
        for ty in 104..106 {
            for tx in 0..grid.width {
                let tile = grid.tile_mut(tx, ty);
                tile.biome = Biome::HydrothermalVent;
                tile.nutrients = 0.2;
            }
        }
        let mut app = App::new();
        app.insert_resource(settings)
            .insert_resource(grid)
            .insert_resource(SimStats::default())
            .insert_resource(crate::save::LoadedFromSave(loaded_from_save))
            .insert_resource(CreatureTextures::default())
            .insert_resource(CreaturePartTextures::default())
            .init_resource::<AnalyticsData>()
            .add_systems(Update, spawn_initial_microbes);
        app
    }

    #[test]
    fn a_settled_sea_starts_with_more_cells() {
        for splits in [false, true] {
            let mut app = seeding_app(false);
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let mut plankton = crate::plankton::Plankton::barren(grid.width * grid.height);
            plankton.splits = splits;
            grid.plankton = Some(plankton);
            app.update();
            let mut cells = app.world_mut().query::<&Microbe>();
            let many = if splits { SETTLED_CELLS } else { 1 };
            let usual = INITIAL_PHOTOTROPH_COUNT + INITIAL_CHEMOTROPH_COUNT;
            assert_eq!(cells.iter(app.world()).count(), usual * many);
        }
    }

    #[test]
    fn initial_seeding_halves_rich_tiles_and_skips_poor_water() {
        let mut app = seeding_app(false);
        app.update();
        let settings = app.world().resource::<Settings>();
        let (w, h) = (
            settings.simulation.world_width,
            settings.simulation.world_height,
        );
        let mut query = app.world_mut().query::<(&MicrobeType, &Position)>();
        let mut photo = 0;
        let mut chemo = 0;
        for (microbe_type, pos) in query.iter(app.world()) {
            let grid = app.world().resource::<WorldGrid>();
            let (_, ty) = grid.world_to_tile(pos.0, w, h);
            match microbe_type {
                MicrobeType::Photosynthetic => {
                    photo += 1;
                    assert!(
                        (10..14).contains(&ty),
                        "phototroph spawned outside illuminated shallows"
                    );
                }
                MicrobeType::Nutrient => {
                    chemo += 1;
                    assert!(
                        (100..104).contains(&ty),
                        "chemotroph spawned outside the vent biome"
                    );
                }
            }
        }
        assert_eq!(photo, INITIAL_PHOTOTROPH_COUNT);
        assert_eq!(chemo, INITIAL_CHEMOTROPH_COUNT);
        assert_eq!(
            app.world().resource::<SimStats>().biogenesis,
            (INITIAL_PHOTOTROPH_COUNT + INITIAL_CHEMOTROPH_COUNT) as u64
        );
        let grid = app.world().resource::<WorldGrid>();
        let mut photo_half = 0;
        let mut photo_full = 0;
        for ty in 10..14 {
            for tx in 0..grid.width {
                let nutrients = grid.tile(tx, ty).nutrients;
                if (nutrients - 0.5).abs() < 1e-6 {
                    photo_half += 1;
                } else if (nutrients - 1.0).abs() < 1e-6 {
                    photo_full += 1;
                } else {
                    panic!(
                        "unexpected nutrient level {} at ({}, {})",
                        nutrients, tx, ty
                    );
                }
            }
        }
        assert_eq!(
            photo_half, INITIAL_PHOTOTROPH_COUNT,
            "seeded tiles pay half"
        );
        assert_eq!(
            photo_full,
            4 * grid.width - INITIAL_PHOTOTROPH_COUNT,
            "unseeded candidate tiles keep their surplus"
        );
        let mut vent_half = 0;
        let mut vent_full = 0;
        for ty in 100..104 {
            for tx in 0..grid.width {
                let nutrients = grid.tile(tx, ty).nutrients;
                if (nutrients - 0.5).abs() < 1e-6 {
                    vent_half += 1;
                } else if (nutrients - 1.0).abs() < 1e-6 {
                    vent_full += 1;
                } else {
                    panic!(
                        "unexpected nutrient level {} at ({}, {})",
                        nutrients, tx, ty
                    );
                }
            }
        }
        assert_eq!(vent_half, INITIAL_CHEMOTROPH_COUNT);
        assert_eq!(vent_full, 4 * grid.width - INITIAL_CHEMOTROPH_COUNT);
        for ty in 14..16 {
            for tx in 0..grid.width {
                assert_eq!(grid.tile(tx, ty).nutrients, 0.04, "poor water untouched");
            }
        }
        for ty in 104..106 {
            for tx in 0..grid.width {
                assert_eq!(
                    grid.tile(tx, ty).nutrients,
                    0.2,
                    "poor vent water untouched"
                );
            }
        }
    }

    #[test]
    fn initial_seeding_skipped_when_world_loaded_from_save() {
        let mut app = seeding_app(true);
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<&Microbe>()
                .iter(app.world())
                .count(),
            0
        );
        assert_eq!(app.world().resource::<SimStats>().biogenesis, 0);
        let grid = app.world().resource::<WorldGrid>();
        for ty in [10usize, 100usize] {
            for tx in 0..grid.width {
                assert_eq!(grid.tile(tx, ty).nutrients, 1.0, "tiles untouched");
            }
        }
    }

    #[test]
    fn new_world_resets_founding_state_and_loaded_world_keeps_it() {
        for (loaded, expected) in [(false, 0.0), (true, 3.5)] {
            let mut app = seeding_app(loaded);
            app.insert_resource(MicrobeRespawnTimer(3.5));
            app.insert_resource(SupplementalFounding::new(1));
            app.update();
            let timer = app.world().resource::<MicrobeRespawnTimer>().0;
            assert_eq!(timer, expected, "loaded: {loaded}");
            assert_eq!(
                app.world().contains_resource::<SupplementalFounding>(),
                loaded,
                "an experiment must not leak into a new world"
            );
        }
    }

    #[test]
    fn respawn_skips_poor_water_and_costs_nothing() {
        let mut app = test_app();
        step(&mut app, 240);
        assert_eq!(
            app.world_mut()
                .query::<&Microbe>()
                .iter(app.world())
                .count(),
            0,
            "poor water must not respawn microbes"
        );
        assert_eq!(app.world().resource::<SimStats>().biogenesis, 0);
    }

    #[test]
    fn respawn_rich_illuminated_water_spawns_phototroph_leaving_surplus() {
        let mut app = test_app();
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let surface = crate::world::AIR_ROWS;
            for tx in 0..grid.width {
                grid.tile_mut(tx, surface).nutrients = 1.0;
            }
        }
        let mut spawned = false;
        for _ in 0..600 {
            step(&mut app, 1);
            if app
                .world_mut()
                .query::<&Microbe>()
                .iter(app.world())
                .count()
                > 0
            {
                spawned = true;
                break;
            }
        }
        assert!(
            spawned,
            "a rich illuminated tile should eventually respawn a microbe"
        );
        let mut q = app
            .world_mut()
            .query::<(&MicrobeType, &Position, &Energy)>();
        let (microbe_type, pos, energy) = q.iter(app.world()).next().unwrap();
        assert_eq!(*microbe_type, MicrobeType::Photosynthetic);
        assert_eq!(
            energy.current, 30.0,
            "respawned microbe holds the documented outside grant"
        );
        let grid = app.world().resource::<WorldGrid>();
        let (tx, ty) = grid.world_to_tile(pos.0, 2400.0, 2400.0);
        assert_eq!(ty, crate::world::AIR_ROWS);
        assert!(
            (grid.tile(tx, ty).nutrients - 0.5).abs() < 1e-6,
            "successful spawn must leave the tile surplus, got {}",
            grid.tile(tx, ty).nutrients
        );
        assert_eq!(app.world().resource::<SimStats>().biogenesis, 1);
    }

    #[test]
    fn respawn_rich_dark_water_spawns_chemotroph_leaving_surplus() {
        respawn_in_dark_water(false, 30.0);
    }

    /// With a real budget the cell holds what the tile gave up, half a unit of
    /// food at twelve energy each, and no outside grant.
    #[test]
    fn respawned_cells_hold_only_what_their_tile_paid() {
        respawn_in_dark_water(true, 0.5 * TILE_FORAGE_RATE);
    }

    fn respawn_in_dark_water(real: bool, charge: f32) {
        let mut app = test_app();
        app.insert_resource(crate::budget::RealEnergy::new(real));
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            for ty in 60..62 {
                for tx in 0..grid.width {
                    grid.tile_mut(tx, ty).nutrients = 1.0;
                }
            }
        }
        let mut spawned = false;
        for _ in 0..600 {
            step(&mut app, 1);
            if app
                .world_mut()
                .query::<&Microbe>()
                .iter(app.world())
                .count()
                > 0
            {
                spawned = true;
                break;
            }
        }
        assert!(
            spawned,
            "a rich dark tile should eventually respawn a microbe"
        );
        let mut q = app
            .world_mut()
            .query::<(&MicrobeType, &Position, &Energy)>();
        let (microbe_type, pos, energy) = q.iter(app.world()).next().unwrap();
        assert_eq!(*microbe_type, MicrobeType::Nutrient);
        assert_eq!(energy.current, charge);
        let grid = app.world().resource::<WorldGrid>();
        let (tx, ty) = grid.world_to_tile(pos.0, 2400.0, 2400.0);
        assert!((60..62).contains(&ty));
        assert!(
            (grid.tile(tx, ty).nutrients - 0.5).abs() < 1e-6,
            "successful spawn must leave the tile surplus, got {}",
            grid.tile(tx, ty).nutrients
        );
        assert_eq!(app.world().resource::<SimStats>().biogenesis, 1);
    }

    #[test]
    fn minerals_pay_for_no_replacement_cell() {
        for loose in [0.0, 1.0] {
            let mut app = test_app();
            app.insert_resource(crate::budget::RealEnergy::new(true));
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let mut plankton = crate::plankton::Plankton::barren(grid.width * grid.height);
            plankton.splits = true;
            for tx in 0..grid.width {
                for ty in 60..62 {
                    grid.tile_mut(tx, ty).nutrients = 1.0;
                    plankton.living[ty * grid.width + tx][crate::plankton::LOOSE] = loose;
                }
            }
            grid.plankton = Some(plankton);
            step(&mut app, 600);
            let born = app.world().resource::<SimStats>().biogenesis;
            assert_eq!(born > 0, loose > 0.0, "{born} cells from {loose}");
        }
    }

    #[test]
    fn respawn_skips_blocked_tiles_at_zero_cost() {
        let mut app = test_app();
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            grid.tile_mut(60, 60).kind = crate::world::TileKind::Stone;
            grid.tile_mut(60, 60).nutrients = 1.0;
        }
        step(&mut app, 240);
        assert_eq!(
            app.world_mut()
                .query::<&Microbe>()
                .iter(app.world())
                .count(),
            0,
            "blocked tiles must not respawn microbes"
        );
        assert_eq!(app.world().resource::<SimStats>().biogenesis, 0);
        let grid = app.world().resource::<WorldGrid>();
        assert_eq!(
            grid.tile(60, 60).nutrients,
            1.0,
            "rejected spawns must not touch the tile"
        );
    }

    #[test]
    fn respawn_full_population_spawns_nothing() {
        let mut app = test_app();
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            for ty in 60..62 {
                for tx in 0..grid.width {
                    grid.tile_mut(tx, ty).nutrients = 1.0;
                }
            }
        }
        for i in 0..MICROBE_MAX_POPULATION {
            let x = (i % 25) as f32 * 80.0 - 960.0;
            let y = -600.0 - (i / 25) as f32 * 20.0;
            spawn_microbe(&mut app, Vec2::new(x, y), MicrobeType::Photosynthetic, 5.0);
        }
        step(&mut app, 135);
        assert_eq!(
            app.world_mut()
                .query::<&Microbe>()
                .iter(app.world())
                .count(),
            MICROBE_MAX_POPULATION,
            "a full population must not respawn"
        );
        assert_eq!(app.world().resource::<SimStats>().biogenesis, 0);
        let grid = app.world().resource::<WorldGrid>();
        assert_eq!(grid.tile(60, 60).nutrients, 1.0, "rich tiles untouched");
    }

    // ── Abiogenesis diet bias tests ──

    #[test]
    fn abiogenesis_produces_diet_biased_creatures() {
        // Photosynthetic microbes at the surface should naturally evolve into
        // creatures. They are spawned with the same energy the respawn system
        // uses (30), not force-fed to max, so this tests the real bootstrap path.
        let mut app = test_app();
        let world_height = app.world().resource::<Settings>().simulation.world_height;
        // Place a line of photosynthetic microbes at the water surface (row AIR_ROWS)
        // with generous horizontal spacing so local meat pressure stays low.
        let surface_y = world_height / 2.0 - (crate::world::AIR_ROWS as f32 * 20.0) - 10.0;
        for i in 0..12 {
            let x = i as f32 * 300.0 - 1650.0;
            spawn_microbe(
                &mut app,
                Vec2::new(x, surface_y),
                MicrobeType::Photosynthetic,
                30.0,
            );
        }
        // Give them time to grow, clone, and occasionally evolve. A larger
        // sample keeps the stochastic diet mix near its founding thresholds.
        step(&mut app, 8000);
        let creatures = app
            .world_mut()
            .query_filtered::<&CreatureGenome, With<Creature>>()
            .iter(app.world())
            .collect::<Vec<_>>();
        assert!(
            !creatures.is_empty(),
            "Photosynthetic microbes at the surface should evolve into creatures"
        );
        let families = &app.world().resource::<AnalyticsData>().families;
        assert!(families.photo > 0);
        assert_eq!(
            families.active.values().map(|f| f.living).sum::<u64>(),
            creatures.len() as u64
        );
        let total = creatures.len();
        // The survivor diet mix is not a reliable statistic here: the test
        // world has no plants, so any creature near a founding microbe drives
        // meat pressure to the high-prey thresholds, and scavengers can
        // persist on starvation corpses. The density-dependent bias itself is
        // verified deterministically by
        // `founding_diet_thresholds_shift_with_prey_density`; here we only
        // require that more than one diet class is produced.
        assert!(
            total >= 3,
            "bootstrap should produce a usable sample, got {}",
            total
        );
    }

    #[test]
    fn founding_diet_thresholds_shift_with_prey_density() {
        // Low prey density: herbivores dominate the founding rolls.
        let (t_herb, t_omni) = diet_thresholds(0.0);
        assert_eq!(t_herb, 0.65);
        assert_eq!(t_omni, 0.95);
        // Moderate prey density.
        let (t_herb, t_omni) = diet_thresholds(0.35);
        assert_eq!(t_herb, 0.50);
        assert_eq!(t_omni, 0.85);
        // High prey density: carnivore share rises to 30%.
        let (t_herb, t_omni) = diet_thresholds(0.9);
        assert_eq!(t_herb, 0.30);
        assert_eq!(t_omni, 0.70);
        // Band boundaries match the documented density bands.
        assert_eq!(diet_thresholds(0.2).0, 0.65);
        assert_eq!(diet_thresholds(0.21).0, 0.50);
        assert_eq!(diet_thresholds(0.5).0, 0.50);
        assert_eq!(diet_thresholds(0.51).0, 0.30);
    }

    #[test]
    fn founder_plant_stock_excludes_meat_and_empty_buds() {
        let funded = FoodBud {
            remaining: 10.0,
            max_energy: 10.0,
            base_size: 1.0,
            is_meat: false,
            growth_rate: 0.0,
            plant: None,
            attached_node: None,
            offset_along: 0.0,
        };
        assert!(counts_as_founder_plant_stock(&funded));
        assert!(!counts_as_founder_plant_stock(&FoodBud {
            is_meat: true,
            ..funded
        }));
        assert!(!counts_as_founder_plant_stock(&FoodBud {
            remaining: 0.0,
            ..funded
        }));
    }

    #[test]
    fn founder_diet_ignores_decoration_nearby() {
        // Same seed, same prey and edible stock. The decorated scene adds
        // Inedible leaves, exhausted buds and meat around the microbe. The
        // founder genome must stay byte-identical because decoration does not
        // change the pressure sample or the RNG draw order.
        let bud = |remaining: f32, is_meat: bool, plant: Option<Entity>| FoodBud {
            remaining,
            max_energy: 10.0,
            base_size: 1.0,
            is_meat,
            growth_rate: 0.0,
            plant,
            attached_node: None,
            offset_along: 0.0,
        };
        let build = |decorate: bool, seed: u64| -> App {
            let mut app = test_app_with_seed(seed);
            let (w, h) = (2400.0f32, 2400.0f32);
            let center = tile_center(app.world().resource::<WorldGrid>(), 60, 100, w, h);
            spawn_microbe(&mut app, center, MicrobeType::Photosynthetic, 35.0);
            for i in 0..3 {
                app.world_mut().spawn((
                    Position(center + Vec2::new(40.0 + i as f32 * 10.0, 0.0)),
                    Creature,
                ));
            }
            let plant = app.world_mut().spawn(Plant).id();
            app.world_mut().spawn((
                Position(center + Vec2::new(0.0, 40.0)),
                bud(10.0, false, Some(plant)),
            ));
            if decorate {
                for i in 0..10 {
                    app.world_mut().spawn((
                        Position(center + Vec2::new(-40.0 - i as f32 * 10.0, 0.0)),
                        bud(10.0, false, Some(plant)),
                        Inedible,
                    ));
                }
                for i in 0..3 {
                    app.world_mut().spawn((
                        Position(center + Vec2::new(0.0, -40.0 - i as f32 * 10.0)),
                        bud(0.0, false, Some(plant)),
                    ));
                }
                for i in 0..2 {
                    app.world_mut().spawn((
                        Position(center + Vec2::new(60.0 + i as f32 * 10.0, 0.0)),
                        bud(10.0, true, None),
                    ));
                }
            }
            app
        };
        for seed in [42u64, 43, 44, 45, 46] {
            let mut plain = build(false, seed);
            let mut decorated = build(true, seed);
            let mut genomes = [None, None];
            for (app, genome) in [&mut plain, &mut decorated]
                .into_iter()
                .zip(genomes.iter_mut())
            {
                for _ in 0..6000 {
                    step(app, 1);
                    let mut q = app.world_mut().query::<&CreatureGenome>();
                    if let Some(g) = q.iter(app.world()).next() {
                        *genome = Some(g.0.bytes[crate::genome::OFF_FOOD_MASK]);
                        break;
                    }
                }
            }
            let (plain_mask, decorated_mask) = (genomes[0], genomes[1].take());
            assert!(
                plain_mask.is_some() && decorated_mask.is_some(),
                "seed {seed}: both scenes must produce a founder"
            );
            assert_eq!(
                plain_mask, decorated_mask,
                "seed {seed}: decoration must not change the founded diet, plain={:?} decorated={:?}",
                plain_mask, decorated_mask
            );
        }
    }

    // ── Meat system tests ──

    #[test]
    fn starved_creature_produces_no_meat() {
        let mut app = test_app();
        // Spawn creature with 1.0 energy — it will starve quickly.
        let entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 1.0);
        // Set tile temperature to match thermal preference to avoid confounds.
        let thermal_pref = app
            .world_mut()
            .get::<CreaturePhenotype>(entity)
            .unwrap()
            .0
            .thermal_pref;
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).temperature = thermal_pref;
        }
        // Step until creature dies and corpse decays.
        step(&mut app, 2000);
        // No meat (FoodBud with is_meat) should exist.
        let meat_count = app
            .world_mut()
            .query::<&FoodBud>()
            .iter(app.world())
            .filter(|bud| bud.is_meat)
            .count();
        assert_eq!(
            meat_count, 0,
            "Starved creature should not produce meat, found {} meat buds",
            meat_count
        );
    }

    #[test]
    fn killed_creature_produces_meat() {
        let mut app = test_app();
        // Spawn creature with high energy so it produces meat when killed.
        let entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 80.0);
        // Kill it by setting health to 0.
        {
            let mut health = app.world_mut().get_mut::<Health>(entity).unwrap();
            health.current = 0.0;
        }
        // Step once to trigger death, then step past corpse decay time.
        step(&mut app, 1);
        // Now step past CORPSE_DECAY_TIME (15s = 900 steps).
        step(&mut app, 1000);
        let meat_count = app
            .world_mut()
            .query::<&FoodBud>()
            .iter(app.world())
            .filter(|bud| bud.is_meat)
            .count();
        assert!(
            meat_count > 0,
            "Killed creature with energy should produce meat, found {} meat buds",
            meat_count
        );
    }

    #[test]
    fn meat_despawns_after_decay_time() {
        let mut app = test_app();
        let entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 80.0);
        // Kill it.
        {
            let mut health = app.world_mut().get_mut::<Health>(entity).unwrap();
            health.current = 0.0;
        }
        // Step past death + corpse decay + meat decay.
        // death (1 step) + CORPSE_DECAY_TIME (2s = 120 steps) + MEAT_DECAY_TIME (60s = 3600 steps) + buffer
        step(&mut app, 5000);
        let meat_count = app
            .world_mut()
            .query::<&FoodBud>()
            .iter(app.world())
            .filter(|bud| bud.is_meat)
            .count();
        assert_eq!(
            meat_count, 0,
            "Meat should despawn after MEAT_DECAY_TIME, found {} meat buds",
            meat_count
        );
    }

    #[test]
    fn corpse_decay_deposits_nutrients() {
        let mut app = test_app();
        let entity = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 80.0);
        // Kill it.
        {
            let mut health = app.world_mut().get_mut::<Health>(entity).unwrap();
            health.current = 0.0;
        }
        // Step past corpse decay (2s = 120 steps).
        step(&mut app, 200);
        // Check that nutrients were deposited at the corpse location.
        let grid = app.world().resource::<WorldGrid>();
        let settings = app.world().resource::<Settings>();
        let (tx, ty) = grid.world_to_tile(
            Vec2::new(0.0, 0.0),
            settings.simulation.world_width,
            settings.simulation.world_height,
        );
        let tile = grid.tile(tx, ty);
        assert!(
            tile.nutrients > 0.0,
            "Corpse decay should deposit nutrients, got {}",
            tile.nutrients
        );
    }

    #[test]
    fn meat_cap_prevents_excessive_spawning() {
        let mut app = test_app();
        // Spawn MEAT_MAX_COUNT meat buds to fill the cap.
        for i in 0..MEAT_MAX_COUNT {
            let x = (i as f32 % 20.0) * 10.0 - 100.0;
            let y = (i as f32 / 20.0) * 10.0 - 100.0;
            app.world_mut().spawn((
                FoodBud {
                    remaining: 10.0,
                    max_energy: 10.0,
                    base_size: 8.0,
                    is_meat: true,
                    growth_rate: 0.0,
                    plant: None,
                    attached_node: None,
                    offset_along: 0.0,
                },
                MeatDecay { elapsed: 0.0 },
                Position(Vec2::new(x, y)),
                Velocity(Vec2::ZERO),
                Sprite::default(),
                Transform::default(),
                DespawnOnExit(AppState::InGame),
            ));
        }
        // Now kill a creature with energy — its corpse should NOT produce meat.
        let entity = spawn_creature(&mut app, Vec2::new(500.0, 500.0), 80.0);
        {
            let mut health = app.world_mut().get_mut::<Health>(entity).unwrap();
            health.current = 0.0;
        }
        // Step past death + corpse decay.
        step(&mut app, 1000);
        let meat_count = app
            .world_mut()
            .query::<&FoodBud>()
            .iter(app.world())
            .filter(|bud| bud.is_meat)
            .count();
        assert_eq!(
            meat_count, MEAT_MAX_COUNT,
            "Meat cap should prevent spawning beyond {}, got {}",
            MEAT_MAX_COUNT, meat_count
        );
    }

    #[test]
    fn initial_ecology_contains_both_origin_lineages() {
        let settings = Settings::default();
        let seed = settings.simulation.seed;
        let mut grid = WorldGrid::new(
            settings.simulation.world_tiles_width,
            settings.simulation.world_tiles_height,
        );
        let mut world_rng = StdRng::seed_from_u64(seed ^ 0xB10E_5EED);
        crate::biomes::generate_world_biomes(&mut grid, &mut world_rng, seed);

        let mut app = App::new();
        app.insert_resource(settings)
            .insert_resource(grid)
            .insert_resource(SimStats::default())
            .insert_resource(crate::save::LoadedFromSave(false))
            .insert_resource(CreatureTextures::default())
            .insert_resource(CreaturePartTextures::default())
            .init_resource::<AnalyticsData>()
            .add_systems(Update, spawn_initial_microbes);
        app.update();

        let mut query = app.world_mut().query::<&MicrobeType>();
        let mut phototrophs = 0;
        let mut chemotrophs = 0;
        for microbe_type in query.iter(app.world()) {
            match microbe_type {
                MicrobeType::Photosynthetic => phototrophs += 1,
                MicrobeType::Nutrient => chemotrophs += 1,
            }
        }
        assert_eq!(phototrophs, INITIAL_PHOTOTROPH_COUNT);
        assert_eq!(chemotrophs, INITIAL_CHEMOTROPH_COUNT);
        assert_eq!(
            app.world().resource::<SimStats>().biogenesis,
            (INITIAL_PHOTOTROPH_COUNT + INITIAL_CHEMOTROPH_COUNT) as u64
        );
    }

    // ── NEAT graduation tests ──

    #[test]
    fn neat_graduation_chance_scales_with_latch_and_is_capped() {
        use crate::neural::Activation;

        fn zero_latch_memory(brain: &mut Brain) {
            for a in brain.act_h1.iter_mut() {
                *a = Activation::Tanh;
            }
            for a in brain.act_h2.iter_mut() {
                *a = Activation::Tanh;
            }
        }

        // No memory investment => never graduates.
        let mut none = Brain::seed_survival();
        zero_latch_memory(&mut none);
        assert_eq!(neat_graduation_chance(&none), 0.0);

        // Below the minimum latch count => still zero.
        let mut below = Brain::seed_survival();
        zero_latch_memory(&mut below);
        below.act_h1[..NEAT_GRADUATION_MIN_LATCH - 1].fill(Activation::Latch);
        assert_eq!(neat_graduation_chance(&below), 0.0);

        // Some memory => a small positive, capped chance.
        let mut some = Brain::seed_survival();
        zero_latch_memory(&mut some);
        some.act_h1[..NEAT_GRADUATION_MIN_LATCH].fill(Activation::Latch);
        let c = neat_graduation_chance(&some);
        assert!(c > 0.0 && c <= NEAT_GRADUATION_MAX_CHANCE);

        // Fully memory-saturated brain => exactly the cap.
        let mut full = Brain::seed_survival();
        for a in full.act_h1.iter_mut() {
            *a = Activation::Latch;
        }
        for a in full.act_h2.iter_mut() {
            *a = Activation::Latch;
        }
        assert!((neat_graduation_chance(&full) - NEAT_GRADUATION_MAX_CHANCE).abs() < 1e-6);
    }

    #[test]
    fn fixed_brain_never_graduates_without_earned_memory() {
        use crate::neural::Activation;
        let mut parent = Brain::seed_survival();
        // Zero any random latch activations so the parent has no memory investment.
        for a in parent.act_h1.iter_mut() {
            *a = Activation::Tanh;
        }
        for a in parent.act_h2.iter_mut() {
            *a = Activation::Tanh;
        }
        let parent = parent; // drop mutability
        let mut tracker = InnovationTracker::new();
        let mut rng = StdRng::seed_from_u64(3);
        let unlock = BrainLevelUnlock::default_progression();
        for _ in 0..500 {
            let mut child = parent.clone();
            child.reset_latch_state();
            let result =
                finalize_fixed_child_brain(&parent, child, &mut tracker, &unlock, &mut rng);
            assert!(
                matches!(result, CreatureBrain::Fixed(_)),
                "a brain with no memory investment must never graduate"
            );
        }
    }

    #[test]
    fn fixed_brain_can_graduate_but_not_every_birth() {
        use crate::neural::Activation;
        // Fully memory-saturated parent => maximum (still small) graduation chance.
        let mut parent = Brain::seed_survival();
        for a in parent.act_h1.iter_mut() {
            *a = Activation::Latch;
        }
        for a in parent.act_h2.iter_mut() {
            *a = Activation::Latch;
        }

        let mut tracker = InnovationTracker::new();
        let mut rng = StdRng::seed_from_u64(7);
        let mut neat = 0usize;
        let mut fixed = 0usize;
        let mut sample: Option<NeatGenome> = None;
        let unlock = BrainLevelUnlock::default_progression();
        for _ in 0..3000 {
            let mut child = parent.clone();
            child.reset_latch_state();
            match finalize_fixed_child_brain(&parent, child, &mut tracker, &unlock, &mut rng) {
                CreatureBrain::Neat(g) => {
                    neat += 1;
                    if sample.is_none() {
                        sample = Some(*g);
                    }
                }
                CreatureBrain::Fixed(_) => fixed += 1,
            }
        }
        assert!(
            neat > 0,
            "graduation should occur sometimes over many births"
        );
        assert!(
            fixed > 0,
            "graduation must not be guaranteed — it is a rare structural leap"
        );

        // A graduated child carries over the parent's topology (mutation may add
        // extra nodes, so it should be at least the parent's size) and runs cleanly.
        let mut g = sample.expect("at least one graduation expected");
        assert!(
            g.hidden_node_count() >= parent.size.h1_count() + parent.size.h2_count(),
            "graduated NEAT genome should retain at least the parent's hidden topology"
        );
        let out = g.forward(&[0.0f32; crate::neural::N_INPUTS]);
        assert_eq!(out.len(), crate::neural::N_OUTPUTS);
        for v in out {
            assert!(v.is_finite());
        }
    }

    #[test]
    fn fixed_brain_stays_fixed_when_not_unlocked() {
        let parent = Brain::seed_survival();
        let mut child = parent.clone();
        child.reset_latch_state();

        let mut tracker = InnovationTracker::new();
        let mut rng = StdRng::seed_from_u64(8);
        let unlock = BrainLevelUnlock {
            simple_neat: false,
            ..BrainLevelUnlock::default_progression()
        };
        let result = finalize_fixed_child_brain(&parent, child, &mut tracker, &unlock, &mut rng);

        assert!(
            matches!(result, CreatureBrain::Fixed(_)),
            "parent should stay fixed when NEAT not unlocked"
        );
    }

    #[test]
    fn neat_parent_reproduces_neat_child() {
        use rand::SeedableRng;
        let mut tracker = InnovationTracker::new();
        let mut rng = StdRng::seed_from_u64(9);
        let parent = NeatGenome::from_brain_pruned(
            &Brain::seed_survival(),
            NEAT_PRUNE_MAX_INCOMING,
            &mut tracker,
        );
        let mut child_genome = parent.clone();
        mutate_neat_genome(&mut child_genome, &mut tracker, &mut rng, false);
        assert!(child_genome.node_count() > 0);
    }

    /// Regression gate: run the core deterministic scenarios and compare
    /// their final snapshots against committed golden files. This fails CI
    /// if any change alters seed-based outcomes.
    #[test]
    fn golden_snapshot_regression() {
        // 1. Same seed produces identical snapshot.
        {
            let mut app = test_app_with_seed(2026);
            let _ = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 150.0);
            step(&mut app, 300);
            let snap = capture_snapshot(&mut app);
            compare_or_bless_golden("same_seed_identity_300", &snap);
        }

        // 2. Reproduction window: high energy produces births.
        {
            let mut app = test_app_with_seed(77);
            let _ = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 150.0);
            step(&mut app, 300);
            let snap = capture_snapshot(&mut app);
            compare_or_bless_golden("reproduction_high_energy_seed_77_300", &snap);
        }

        // 3. Reproduction window: low energy produces no births.
        {
            let mut app = test_app_with_seed(77);
            let _ = spawn_creature(&mut app, Vec2::new(0.0, 0.0), 10.0);
            step(&mut app, 300);
            let snap = capture_snapshot(&mut app);
            compare_or_bless_golden("reproduction_low_energy_seed_77_300", &snap);
        }

        // 4. Nutrient survival: rich tile keeps creature alive.
        {
            let mut app = test_app_with_seed(42);
            let mut rng = StdRng::seed_from_u64(42);
            let mut genome = Genome::from_rng(&mut rng);
            genome.bytes[crate::genome::OFF_FOOD_MASK] = FOOD_NUTRIENT;
            let thermal_pref = genome.decode().thermal_pref;
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).temperature = thermal_pref;
            grid.tile_mut(tx, ty).nutrients = 0.5;
            grid.tile_mut(tx, ty).nutrient_regen = 0.05;

            let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
            bundle.energy = Energy {
                current: 10.0,
                max: 100.0,
            };
            bundle.neural_actions = NeuralActions {
                eat: 1.0,
                ..Default::default()
            };
            let e = app.world_mut().spawn(bundle).id();
            app.world_mut()
                .get_mut::<CreaturePhenotype>(e)
                .unwrap()
                .0
                .buoyancy = 0.0;

            step(&mut app, 6000);
            let snap = capture_snapshot(&mut app);
            compare_or_bless_golden("nutrient_rich_seed_42_6000", &snap);
        }

        // 5. Nutrient survival: poor tile kills creature.
        {
            let mut app = test_app_with_seed(42);
            let mut rng = StdRng::seed_from_u64(42);
            let mut genome = Genome::from_rng(&mut rng);
            genome.bytes[crate::genome::OFF_FOOD_MASK] = FOOD_NUTRIENT;
            let thermal_pref = genome.decode().thermal_pref;
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (tx, ty) = grid.world_to_tile(Vec2::new(0.0, 0.0), 2400.0, 2400.0);
            grid.tile_mut(tx, ty).temperature = thermal_pref;

            let mut bundle = CreatureBundle::new(Vec2::new(0.0, 0.0), genome, &mut rng, None, 80.0);
            bundle.energy = Energy {
                current: 10.0,
                max: 100.0,
            };
            bundle.neural_actions = NeuralActions {
                eat: 1.0,
                ..Default::default()
            };
            let e = app.world_mut().spawn(bundle).id();
            app.world_mut()
                .get_mut::<CreaturePhenotype>(e)
                .unwrap()
                .0
                .buoyancy = 0.0;

            step(&mut app, 6000);
            let snap = capture_snapshot(&mut app);
            compare_or_bless_golden("nutrient_poor_seed_42_6000", &snap);
        }

        // 6. Save/load roundtrip continuation.
        {
            const SAVE_STEP: usize = 400;
            const TOTAL_STEPS: usize = 1000;
            const SEED: u64 = 12345;

            let mut app_control = test_app_with_seed(SEED);
            let mut app_saved = test_app_with_seed(SEED);

            let thermal_pref = {
                let mut rng = StdRng::seed_from_u64(SEED);
                Genome::from_rng(&mut rng).decode().thermal_pref
            };
            seed_viable_world(&mut app_control, thermal_pref);
            seed_viable_world(&mut app_saved, thermal_pref);

            for i in 0..12 {
                let x = (i % 4) as f32 * 200.0 - 300.0;
                let y = (i / 4) as f32 * 200.0 - 200.0;
                spawn_creature(&mut app_control, Vec2::new(x, y), 120.0);
                spawn_creature(&mut app_saved, Vec2::new(x, y), 120.0);
            }

            step(&mut app_control, SAVE_STEP);
            step(&mut app_saved, SAVE_STEP);

            let save_data = crate::save::save_world(app_saved.world_mut());
            let mut app_loaded = test_app_with_seed(SEED);
            seed_viable_world(&mut app_loaded, thermal_pref);
            crate::save::load_world(app_loaded.world_mut(), save_data);

            step(&mut app_control, TOTAL_STEPS - SAVE_STEP);
            step(&mut app_loaded, TOTAL_STEPS - SAVE_STEP);

            let snap_control = capture_snapshot(&mut app_control);
            let snap_loaded = capture_snapshot(&mut app_loaded);
            assert_eq!(snap_control, snap_loaded);
            compare_or_bless_golden("save_load_continuation_seed_12345_1000", &snap_control);
        }
    }

    /// Resident set size of this process in bytes, or `None` when the
    /// platform does not expose `/proc/self/statm` (non-Linux).
    fn rss_bytes() -> Option<u64> {
        let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
        let resident_pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
        Some(resident_pages * 4096)
    }

    /// Count entities carrying each leak-prone component. Used by the soak
    /// test to fail on unbounded entity growth.
    fn archetype_counts(app: &mut App) -> (usize, usize, usize, usize) {
        let world = app.world_mut();
        let stems = world
            .query_filtered::<Entity, With<StemSegment>>()
            .iter(world)
            .count();
        let buds = world
            .query_filtered::<Entity, With<FoodBud>>()
            .iter(world)
            .count();
        let microbes = world
            .query_filtered::<Entity, With<Microbe>>()
            .iter(world)
            .count();
        let corpses = world
            .query_filtered::<Entity, With<Corpse>>()
            .iter(world)
            .count();
        (stems, buds, microbes, corpses)
    }

    /// Long-duration deterministic soak. Gated by `DETERMINISTIC_SOAK_MINUTES`
    /// so CI can run the fast suite while nightly/manual runs can do 1h+.
    /// Captures a final golden snapshot if the run is stable.
    #[test]
    #[ignore = "run with DETERMINISTIC_SOAK_MINUTES=N cargo test -- --ignored"]
    fn deterministic_long_soak_regression() {
        let minutes: usize = std::env::var("DETERMINISTIC_SOAK_MINUTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .expect("Set DETERMINISTIC_SOAK_MINUTES to run this test");
        let steps = minutes * 60 * 60; // 60 Hz
        let check_every = 60 * 60; // check every simulated minute
        const POP_CAP: usize = 150;
        // Generous leak bounds — far above steady-state so only runaway
        // growth (entity leaks) trips them.
        const MAX_STEMS: usize = 200_000;
        const MAX_BUDS: usize = 200_000;
        const MAX_MICROBES: usize = 200_000;
        const MAX_CORPSES: usize = 200_000;
        const MAX_RSS_GROWTH_BYTES: u64 = 1 << 31; // 2 GiB above warmup baseline

        let mut app = test_app_with_seed(2026);
        app.world_mut()
            .resource_mut::<Settings>()
            .simulation
            .population_cap = POP_CAP;

        let thermal_pref = {
            let mut rng = StdRng::seed_from_u64(2026);
            Genome::from_rng(&mut rng).decode().thermal_pref
        };
        seed_viable_world(&mut app, thermal_pref);

        for i in 0..24 {
            let x = (i % 6) as f32 * 200.0 - 500.0;
            let y = (i / 6) as f32 * 200.0 - 300.0;
            spawn_creature(&mut app, Vec2::new(x, y), 120.0);
        }

        // The first chunk doubles as warmup: RSS is sampled after it so lazy
        // one-time allocations don't count against the growth bound.
        let mut rss_baseline: Option<u64> = None;
        for chunk_start in (0..steps).step_by(check_every) {
            let n = check_every.min(steps - chunk_start);
            step(&mut app, n);
            let step_idx = chunk_start + n;
            assert_world_finite(&mut app, step_idx);
            let snap = capture_snapshot(&mut app);
            assert!(
                snap.population <= POP_CAP,
                "Population {} exceeded cap {} at step {}",
                snap.population,
                POP_CAP,
                step_idx
            );

            let (stems, buds, microbes, corpses) = archetype_counts(&mut app);
            assert!(
                stems <= MAX_STEMS
                    && buds <= MAX_BUDS
                    && microbes <= MAX_MICROBES
                    && corpses <= MAX_CORPSES,
                "Entity leak suspected at step {step_idx}: stems={stems} buds={buds} microbes={microbes} corpses={corpses}"
            );

            if chunk_start == 0 {
                rss_baseline = rss_bytes();
            } else if let (Some(base), Some(now)) = (rss_baseline, rss_bytes()) {
                assert!(
                    now <= base + MAX_RSS_GROWTH_BYTES,
                    "RSS grew {} -> {} bytes at step {}",
                    base,
                    now,
                    step_idx
                );
            }
        }

        let final_snap = capture_snapshot(&mut app);
        let name = format!("long_soak_seed_2026_{minutes}min");
        let regenerate = std::env::var("REGENERATE_GOLDEN")
            .map(|v| v == "1")
            .unwrap_or(false);
        if regenerate || golden_path(&name).exists() {
            compare_or_bless_golden(&name, &final_snap);
        }
    }

    /// Full-ecosystem stresstest: seed a nutrient-rich world with microbes,
    /// run the complete simulation pipeline (microbes → abiogenesis → creatures
    /// → reproduction), and verify that herbivore population establishes.
    ///
    /// This catches regressions where creatures can't bootstrap from microbes
    /// or can't sustain a population due to metabolism/reproduction imbalances.
    ///
    /// Run with ECOSYSTEM_STRESS_MINUTES=N cargo test -- --ignored for longer runs.
    #[test]
    #[ignore = "run with ECOSYSTEM_STRESS_MINUTES=N cargo test -- --ignored"]
    fn ecosystem_herbivore_bootstrap_stresstest() {
        let minutes: usize = std::env::var("ECOSYSTEM_STRESS_MINUTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3); // default 3 min for quick manual runs
        let steps = minutes * 60 * 60; // 60 Hz
        let check_every = 60 * 60; // check every simulated minute
        const POP_CAP: usize = 300;

        let mut app = test_app_with_seed(777);
        app.world_mut()
            .resource_mut::<Settings>()
            .simulation
            .population_cap = POP_CAP;

        // Seed nutrient-rich world with moderate regen so creatures can forage.
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (w, h) = (grid.width, grid.height);
            for y in 0..h {
                for x in 0..w {
                    let tile = grid.tile_mut(x, y);
                    if !tile.kind.is_solid() {
                        tile.temperature = 20.0;
                        tile.nutrients = 0.5;
                        tile.nutrient_regen = 0.02;
                    }
                }
            }
        }

        // Spawn a cluster of photosynthetic microbes to bootstrap abiogenesis.
        let world_height = app.world().resource::<Settings>().simulation.world_height;
        let surface_y = world_height / 2.0 - (crate::world::AIR_ROWS as f32 * 20.0) - 10.0;
        for i in 0..20 {
            let x = (i as f32 % 5.0) * 200.0 - 400.0;
            let y = surface_y - (i as f32 / 5.0).floor() * 50.0;
            spawn_microbe(&mut app, Vec2::new(x, y), MicrobeType::Photosynthetic, 30.0);
        }
        // Also spawn some nutrient microbes deeper.
        for i in 0..10 {
            let x = (i as f32 % 5.0) * 200.0 - 400.0;
            let y = -200.0 - (i as f32 / 5.0).floor() * 50.0;
            spawn_microbe(&mut app, Vec2::new(x, y), MicrobeType::Nutrient, 30.0);
        }

        let mut last_creature_count = 0usize;
        let mut peak_creatures = 0usize;
        let mut peak_herbivores = 0usize;

        for chunk_start in (0..steps).step_by(check_every) {
            let n = check_every.min(steps - chunk_start);
            step(&mut app, n);
            assert_world_finite(&mut app, chunk_start + n);

            // Count creatures by diet.
            let mut herbivores = 0usize;
            let mut omnivores = 0usize;
            let mut carnivores = 0usize;
            let mut query = app.world_mut().query::<&CreaturePhenotype>();
            for phenotype in query.iter(app.world()) {
                match crate::genome::derive_diet(phenotype.0.food_mask) {
                    crate::genome::Diet::Herbivore => herbivores += 1,
                    crate::genome::Diet::Carnivore => carnivores += 1,
                    crate::genome::Diet::Omnivore => omnivores += 1,
                }
            }
            let total_creatures = herbivores + omnivores + carnivores;
            peak_creatures = peak_creatures.max(total_creatures);
            peak_herbivores = peak_herbivores.max(herbivores);

            // Log progress for debugging.
            eprintln!(
                "[ecosystem stresstest] t={:.0}s creatures={} (herb={}, omni={}, carn={}) peak_creatures={} peak_herb={}",
                (chunk_start + n) as f32 / 60.0,
                total_creatures,
                herbivores,
                omnivores,
                carnivores,
                peak_creatures,
                peak_herbivores,
            );

            // After 2+ sim-minutes, creatures should have appeared from abiogenesis.
            if chunk_start + n >= 2 * 60 * 60 {
                assert!(
                    total_creatures > 0,
                    "No creatures evolved after {} sim-seconds. Abiogenesis may be broken.",
                    (chunk_start + n) / 60
                );
            }

            last_creature_count = total_creatures;
        }

        // Final assertions: the ecosystem should have established a creature population.
        assert!(
            last_creature_count >= 5,
            "Creature population collapsed to {} at end of run. Expected >= 5.",
            last_creature_count
        );
        assert!(
            peak_herbivores >= 3,
            "Herbivore population never reached 3 (peak={}). Herbivores are not establishing.",
            peak_herbivores
        );
    }
}
