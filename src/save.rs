#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use std::collections::HashMap;
use std::fs;
use std::io::Write;

use bevy::prelude::*;
use rand::SeedableRng;
use rand::rngs::StdRng;
use serde::{Deserialize, Serialize};

use crate::analytics::{AnalyticsData, SpeciesNode};
use crate::biomes::Biome;
use crate::budget::RealEnergy;
use crate::carcass::{CarcassRecord, Remains};
use crate::components::*;
use crate::config::Settings;
use crate::currents::Currents;
use crate::genome::{Genome, PlantGenome, PlantSpeciesId};
use crate::jointed::{JointedBody, JointedWorld, Pose};
use crate::lineage::Lineage;
use crate::microbes::{BodyGenes, Cell, LivingMicrobes, cell_bundle};
use crate::neat::{BrainLevelUnlock, InnovationTracker, NeatSpeciation};
use crate::plants::{self, BudTimer};
use crate::sim::{MicrobeRespawnTimer, SupplementalFounding};
use crate::state::{
    AppState, Paused, PerformanceMetrics, SimLog, SimSpeed, SimStats, SystemTimings, UpsTracker,
    sim_active,
};
use crate::world::{Tile, TileKind, WorldGrid};

const SAVE_PATH: &str = "saves/save.ron";
const LOG_PATH: &str = "logs/stats.csv";
const PERFORMANCE_LOG_PATH: &str = "logs/performance.csv";
const COMBINED_LOG_PATH: &str = "logs/sim_combined.txt";
/// Simulated seconds between stat-log rows.
const LOG_INTERVAL: f32 = 5.0;
/// Simulated seconds between performance-log rows.
const PERFORMANCE_LOG_INTERVAL: f32 = 1.0;
/// Save format version for forward compatibility.
const SAVE_VERSION: u32 = 11;

const AUTOSAVE_DIR: &str = "saves";
const AUTOSAVE_PREFIX: &str = "autosave";
const AUTOSAVE_EXTENSION: &str = "ron";
const EMERGENCY_SAVE_PATH: &str = "saves/emergency-save.ron";

/// Check whether a save's format version is compatible with the current build.
/// Returns `true` if loading should proceed. Older versions are allowed to load
/// with a warning (so breaking changes can drop data without breaking the UX);
/// newer versions are rejected because we cannot safely parse unknown data.
fn verify_save_version(data: &SaveData, log: &mut SimLog, elapsed: f32) -> bool {
    if data.version == SAVE_VERSION {
        return true;
    }
    if data.version < SAVE_VERSION {
        let msg = format!(
            "Save version {} is older than current {}. Some data may be dropped or migrated.",
            data.version, SAVE_VERSION
        );
        warn!("load: {}", msg);
        log.push(elapsed, &msg);
        return true;
    }
    let msg = format!(
        "Save version {} is newer than current {}. Cannot load.",
        data.version, SAVE_VERSION
    );
    error!("load: {}", msg);
    log.push(elapsed, &msg);
    false
}

/// A migration upgrades a save written at version `n` to version `n + 1`.
type Migration = fn(&mut SaveData);

/// Ordered migration table. Each entry `(n, f)` runs `f` on any save whose
/// version is `<= n`, bringing it one version closer to [`SAVE_VERSION`].
/// Add an entry whenever the `SaveData` format changes.
static MIGRATIONS: &[(u32, Migration)] = &[(9, migrate_9_to_10), (10, migrate_10_to_11)];

fn migrate_9_to_10(data: &mut SaveData) {
    // Legacy saves never recorded parents. Give each viable survivor a distinct
    // imported root and leave species reconstruction to the original fallback.
    for rec in &mut data.creatures {
        if rec.genome.len() == 128 {
            rec.lineage = data.analytics.families.imported();
        }
    }
}

/// Plants did not die of age before, and may be older than any can now be. Give
/// each an age in the first half of its life, so they do not all die at once.
fn migrate_10_to_11(data: &mut SaveData) {
    for rec in &mut data.plants {
        let genome = crate::genome::PlantGenome {
            bytes: rec.genome_bytes.clone(),
        };
        rec.growth_age %= genome.decode().max_age * 0.5;
    }
}

/// Apply pending migrations to an accepted save and stamp it as current.
/// Must be called only after [`verify_save_version`] returns `true`.
fn migrate_save(data: &mut SaveData) {
    for (from_version, migrate) in MIGRATIONS {
        if data.version <= *from_version {
            migrate(data);
        }
    }
    data.version = SAVE_VERSION;
}

// ── Save record structs ─────────────────────────────────────────────────────

#[derive(Serialize, Deserialize)]
pub struct MemoryRecord {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) priority: f32,
    pub(crate) age: f32,
    pub(crate) lifetime: f32,
    pub(crate) memory_type: MemoryType,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct CreatureRecord {
    #[serde(default)]
    lineage: Lineage,
    #[serde(default)]
    species: Option<crate::genome::SpeciesId>,
    genome: Vec<u8>,
    x: f32,
    y: f32,
    #[serde(default)]
    vx: f32,
    #[serde(default)]
    vy: f32,
    energy: f32,
    energy_max: f32,
    age: f32,
    #[serde(default)]
    juvenile_elapsed: f32,
    health: f32,
    health_max: f32,
    diet_spec: f32,
    diet_dominant: Option<u8>,
    #[serde(default)]
    brain: Option<CreatureBrain>,
    #[serde(default)]
    memory: Vec<MemoryRecord>,
    /// Links and stroke of a jointed animal.
    #[serde(default)]
    pose: Option<Pose>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct PlantRecord {
    species: PlantSpecies,
    x: f32,
    y: f32,
    genome_bytes: Vec<u8>,
    growth_age: f32,
    growth_max_depth: usize,
    growth_current_depth: usize,
    growth_max_stems: usize,
    growth_multiplier: f32,
    growth_stem_count: usize,
    bud_timer_elapsed: f32,
    bud_timer_next_interval: f32,
    bud_timer_min_interval: f32,
    bud_timer_max_interval: f32,
    bud_timer_max_active_buds: usize,
    /// How many nodes of the plant's stem skeleton were revealed when saved.
    skeleton_grown_nodes: usize,
    /// Full stem skeleton so plants restore exactly as saved.
    #[serde(default)]
    skeleton: Option<StemSkeleton>,
    #[serde(default)]
    base_angle: f32,
    #[serde(default)]
    branch_angle_noise: f32,
    #[serde(default)]
    z_offset: f32,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct StemRecord {
    plant_index: usize,
    x: f32,
    y: f32,
    length: f32,
    angle: f32,
    depth: usize,
    color: [f32; 3],
    #[serde(default)]
    tip_color: Option<[f32; 3]>,
    thickness: f32,
    #[serde(default)]
    node_index: usize,
    /// Progress of `StemGrowth`. Older saves hold only finished segments.
    #[serde(default)]
    growth: Option<f32>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct FoodBudRecord {
    x: f32,
    y: f32,
    remaining: f32,
    max_energy: f32,
    base_size: f32,
    is_meat: bool,
    growth_rate: f32,
    color: [f32; 3],
    #[serde(default)]
    plant_index: Option<usize>,
    #[serde(default)]
    attached_node: Option<usize>,
    #[serde(default)]
    offset_along: f32,
    has_cluster: bool,
    /// Decorative leaves keep the bud record for attachment and rendering but
    /// are not edible. Defaults to false so older saves load as edible.
    #[serde(default)]
    inedible: bool,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct MicrobeRecord {
    x: f32,
    y: f32,
    #[serde(default)]
    vx: f32,
    #[serde(default)]
    vy: f32,
    energy: f32,
    /// Metabolic strategy. Defaults to Photosynthetic for saves that predate
    /// this field (they were rendered green, matching the phototroph color).
    #[serde(default = "default_microbe_type")]
    microbe_type: MicrobeType,
    /// Genes and memory of a living cell.
    #[serde(default)]
    cell: Option<Cell>,
    /// Genes that an animal grown from this cell would have.
    #[serde(default)]
    body: Option<Vec<u8>>,
    /// Genes that a plant grown from this cell would have.
    #[serde(default)]
    plant: Option<Vec<u8>>,
}

fn default_microbe_type() -> MicrobeType {
    MicrobeType::Photosynthetic
}

/// Display color for a microbe type — single source of truth for save/load.
fn microbe_color(microbe_type: MicrobeType) -> Color {
    match microbe_type {
        MicrobeType::Nutrient => Color::srgb(0.85, 0.55, 0.15),
        MicrobeType::Photosynthetic => Color::srgb(0.2, 0.8, 0.2),
    }
}

/// A drifting plant spore. Persisted so in-flight plant reproduction is not
/// silently lost across a save/load boundary.
#[derive(Serialize, Deserialize)]
pub(crate) struct SporeRecord {
    species: PlantSpecies,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    genome_bytes: Vec<u8>,
    age: f32,
    energy: f32,
    drift_speed: f32,
    lifetime: f32,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct WorldRecord {
    #[serde(default)]
    layout: Option<(u64, f32, f32)>,
    width: usize,
    height: usize,
    tiles: Vec<Tile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    young: Option<crate::young_ocean::YoungOcean>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plankton: Option<crate::plankton::Plankton>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct SaveData {
    version: u32,
    #[serde(default)]
    rng: crate::sim::SimRng,
    stats: SimStats,
    creatures: Vec<CreatureRecord>,
    plants: Vec<PlantRecord>,
    stems: Vec<StemRecord>,
    food_buds: Vec<FoodBudRecord>,
    microbes: Vec<MicrobeRecord>,
    #[serde(default)]
    spores: Vec<SporeRecord>,
    world: Option<WorldRecord>,
    analytics: AnalyticsData,
    #[serde(default)]
    performance_metrics: PerformanceMetrics,
    #[serde(default = "BrainLevelUnlock::default_progression")]
    brain_level_unlock: BrainLevelUnlock,
    /// Global NEAT node-ID/innovation allocator. Persisted so genomes loaded
    /// from a save never collide with freshly allocated IDs (required for
    /// historical-markings crossover to stay meaningful across sessions).
    #[serde(default)]
    innovation_tracker: InnovationTracker,
    #[serde(default)]
    neat_speciation: NeatSpeciation,
    /// Fractional microbial respawn. Older saves omit it and restart at zero.
    #[serde(default)]
    microbe_respawn_timer: f32,
    /// Clock and veto of the ECO-10C trial. Absent when the rule is off.
    #[serde(default)]
    supplemental_founding: Option<SupplementalFounding>,
    /// Movement rule of this world.
    #[serde(default)]
    jointed: bool,
    /// Energy rules of this world.
    #[serde(default)]
    real_energy: RealEnergy,
    /// Heritable microbe rule and its counters.
    #[serde(default)]
    living_microbes: LivingMicrobes,
    /// Heat-driven currents rule and the moving water.
    #[serde(default)]
    currents: Currents,
    /// Bodies of dead jointed animals. Left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    carcasses: Vec<CarcassRecord>,
}

/// Capture the full simulation state into a `SaveData` without writing to disk.
/// Useful for tests and replay systems.
#[allow(dead_code)]
pub(crate) fn save_world(world: &mut World) -> SaveData {
    let rng = (*world.resource::<crate::sim::SimRng>()).clone();
    let stats = (*world.resource::<SimStats>()).clone();
    let analytics = (*world.resource::<AnalyticsData>()).clone();
    let performance_metrics = (*world.resource::<PerformanceMetrics>()).clone();
    let brain_level_unlock = *world.resource::<BrainLevelUnlock>();
    let innovation_tracker = world.resource::<InnovationTracker>().clone();
    let neat_speciation = world.resource::<NeatSpeciation>().clone();
    let microbe_respawn_timer = world.resource::<MicrobeRespawnTimer>().0;
    let supplemental_founding = world.get_resource::<SupplementalFounding>().cloned();
    let jointed = world.get_resource::<JointedWorld>().is_some_and(|r| r.0);
    let real_energy = world.get_resource().copied().unwrap_or_default();
    let currents = world
        .get_resource::<Currents>()
        .cloned()
        .unwrap_or_default();
    let living_microbes = world
        .get_resource::<LivingMicrobes>()
        .cloned()
        .unwrap_or_default();
    let world_record = {
        let grid = world.resource::<WorldGrid>();
        let (w, h, tiles) = grid.export_tiles();
        WorldRecord {
            layout: world.get_resource::<Settings>().map(|s| {
                (
                    s.simulation.seed,
                    s.simulation.world_width,
                    s.simulation.world_height,
                )
            }),
            width: w,
            height: h,
            tiles: tiles.to_vec(),
            young: grid.young.clone(),
            plankton: grid.plankton.clone(),
        }
    };

    let mut creatures_query = world.query::<(
        &CreatureGenome,
        &Position,
        &Velocity,
        &Energy,
        &Age,
        &JuvenileState,
        &Health,
        &DietaryLock,
        &CreatureBrain,
        &CreatureMemory,
        &Lineage,
        &crate::genome::SpeciesId,
        Option<&JointedBody>,
    )>();
    let creatures: Vec<CreatureRecord> = creatures_query
        .iter(world)
        .map(
            |(
                genome,
                pos,
                velocity,
                energy,
                age,
                juvenile,
                health,
                diet,
                brain,
                memory,
                lineage,
                species,
                jointed,
            )| {
                CreatureRecord {
                    lineage: *lineage,
                    species: Some(*species),
                    genome: genome.0.to_bytes(),
                    x: pos.0.x,
                    y: pos.0.y,
                    vx: velocity.0.x,
                    vy: velocity.0.y,
                    energy: energy.current,
                    energy_max: energy.max,
                    age: age.0,
                    juvenile_elapsed: juvenile.elapsed,
                    health: health.current,
                    health_max: health.max,
                    diet_spec: diet.specialization,
                    diet_dominant: diet.dominant_type.map(|t| t as u8),
                    brain: Some(brain.clone()),
                    memory: memory
                        .food
                        .iter()
                        .chain(memory.mates.iter())
                        .chain(memory.predators.iter())
                        .map(|entry| MemoryRecord {
                            x: entry.position.x,
                            y: entry.position.y,
                            priority: entry.priority,
                            age: entry.age,
                            lifetime: entry.lifetime,
                            memory_type: entry.memory_type,
                        })
                        .collect(),
                    pose: jointed.map(JointedBody::pose),
                }
            },
        )
        .collect();
    drop(creatures_query);

    let mut plants_query = world.query::<(
        Entity,
        &PlantSpecies,
        &Position,
        &crate::components::PlantGenome,
        &PlantGrowth,
        &BudTimer,
        Option<&StemSkeleton>,
        Option<&PlantOrientation>,
    )>();
    let plant_entities: Vec<Entity> = plants_query.iter(world).map(|(e, ..)| e).collect();
    let plants: Vec<PlantRecord> = plants_query
        .iter(world)
        .map(
            |(_e, species, pos, pgenome, growth, timer, skeleton, orient)| PlantRecord {
                species: *species,
                x: pos.0.x,
                y: pos.0.y,
                genome_bytes: pgenome.0.bytes.clone(),
                growth_age: growth.age,
                growth_max_depth: growth.max_depth,
                growth_current_depth: growth.current_depth,
                growth_max_stems: growth.max_stems,
                growth_multiplier: growth.growth_multiplier,
                growth_stem_count: growth.stem_count,
                bud_timer_elapsed: timer.elapsed,
                bud_timer_next_interval: timer.next_interval,
                bud_timer_min_interval: timer.min_interval,
                bud_timer_max_interval: timer.max_interval,
                bud_timer_max_active_buds: timer.max_active_buds,
                skeleton_grown_nodes: skeleton.map(|s| s.grown_nodes).unwrap_or(0),
                skeleton: skeleton.cloned(),
                base_angle: orient.map(|o| o.base_angle).unwrap_or(0.0),
                branch_angle_noise: orient.map(|o| o.branch_angle_noise).unwrap_or(0.0),
                z_offset: orient.map(|o| o.z_offset).unwrap_or(0.0),
            },
        )
        .collect();
    drop(plants_query);

    let mut stems_query =
        world.query::<(&StemSegment, &Position, &StemColor, Option<&StemGrowth>)>();
    let stems: Vec<StemRecord> = stems_query
        .iter(world)
        .map(|(stem, pos, colors, growth)| {
            let plant_index = plant_entities
                .iter()
                .position(|&e| e == stem.plant)
                .unwrap_or(0);
            let base = colors.base.to_srgba();
            let tip = colors.tip.to_srgba();
            StemRecord {
                plant_index,
                x: pos.0.x,
                y: pos.0.y,
                length: stem.length,
                angle: stem.angle,
                depth: stem.depth,
                color: [base.red, base.green, base.blue],
                tip_color: Some([tip.red, tip.green, tip.blue]),
                thickness: stem.thickness,
                node_index: stem.node_index,
                growth: growth.map(|g| g.progress),
            }
        })
        .collect();
    drop(stems_query);

    let mut buds_query = world.query::<(
        &FoodBud,
        &Position,
        Option<&Sprite>,
        Option<&FoodCluster>,
        Option<&Inedible>,
    )>();
    let food_buds: Vec<FoodBudRecord> = buds_query
        .iter(world)
        .map(|(bud, pos, sprite, cluster, inedible)| {
            // Fruit that grew in this game is drawn as a mesh.
            let color = sprite.map_or(Color::WHITE, |s| s.color).to_srgba();
            let plant_index = bud
                .plant
                .and_then(|plant| plant_entities.iter().position(|&e| e == plant));
            FoodBudRecord {
                x: pos.0.x,
                y: pos.0.y,
                remaining: bud.remaining,
                max_energy: bud.max_energy,
                base_size: bud.base_size,
                is_meat: bud.is_meat,
                growth_rate: bud.growth_rate,
                color: [color.red, color.green, color.blue],
                plant_index,
                attached_node: bud.attached_node,
                offset_along: bud.offset_along,
                has_cluster: cluster.is_some(),
                inedible: inedible.is_some(),
            }
        })
        .collect();
    drop(buds_query);

    let mut microbes_query = world.query_filtered::<(
        &Position,
        &Velocity,
        &Energy,
        &MicrobeType,
        Option<(&Cell, &BodyGenes)>,
    ), With<Microbe>>();
    let microbes: Vec<MicrobeRecord> = microbes_query
        .iter(world)
        .map(|(pos, vel, energy, microbe_type, cell)| MicrobeRecord {
            x: pos.0.x,
            y: pos.0.y,
            vx: vel.0.x,
            vy: vel.0.y,
            energy: energy.current,
            microbe_type: *microbe_type,
            cell: cell.map(|c| *c.0),
            body: cell.map(|c| c.1.0.to_bytes()),
            plant: cell.map(|c| c.1.1.bytes.clone()),
        })
        .collect();

    let mut spores_query =
        world.query::<(&Spore, &SporeDispersal, &PlantSpecies, &Position, &Velocity)>();
    let spores: Vec<SporeRecord> = spores_query
        .iter(world)
        .map(|(spore, dispersal, species, pos, vel)| SporeRecord {
            species: *species,
            x: pos.0.x,
            y: pos.0.y,
            vx: vel.0.x,
            vy: vel.0.y,
            genome_bytes: spore.genome.bytes.clone(),
            age: spore.age,
            energy: spore.energy,
            drift_speed: dispersal.drift_speed,
            lifetime: dispersal.lifetime,
        })
        .collect();

    let carcasses = world
        .query::<Remains>()
        .iter(world)
        .map(CarcassRecord::new)
        .collect();

    SaveData {
        version: SAVE_VERSION,
        rng,
        stats,
        creatures,
        plants,
        stems,
        food_buds,
        microbes,
        spores,
        world: Some(world_record),
        analytics,
        performance_metrics,
        brain_level_unlock,
        innovation_tracker,
        neat_speciation,
        microbe_respawn_timer,
        supplemental_founding,
        jointed,
        real_energy,
        living_microbes,
        currents,
        carcasses,
    }
}

/// Build a stem segment bundle from a saved record.
fn build_stem_bundle(
    rec: &StemRecord,
    plant: Entity,
    base_color: Color,
    tip_color: Color,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    z_offset: f32,
    world_angle: f32,
) -> impl Bundle + use<> {
    let mid = Vec2::new(rec.x, rec.y);
    let mesh = crate::plants::build_stem_mesh(rec.length, rec.thickness, base_color, tip_color);
    let mesh_handle = meshes.add(mesh);
    let material_handle = materials.add(ColorMaterial::default());
    let render_z = 0.52 + z_offset + rec.depth as f32 * 0.0001;
    (
        StemSegment {
            plant,
            node_index: rec.node_index,
            length: rec.length,
            angle: rec.angle,
            depth: rec.depth,
            thickness: rec.thickness,
        },
        StemGrowth {
            progress: rec.growth.unwrap_or(StemGrowth::MATURE),
        },
        StemColor {
            base: base_color,
            tip: tip_color,
        },
        Position(mid),
        Mesh2d(mesh_handle),
        MeshMaterial2d(material_handle),
        Transform::from_translation(mid.extend(render_z))
            .with_rotation(Quat::from_rotation_z(world_angle)),
        DespawnOnExit(AppState::InGame),
    )
}

/// Build a drifting spore bundle from a saved record.
fn build_spore_bundle(rec: &SporeRecord, texture: Handle<Image>) -> impl Bundle + use<> {
    let pos = Vec2::new(rec.x, rec.y);
    (
        Spore {
            genome: crate::genome::PlantGenome {
                bytes: rec.genome_bytes.clone(),
            },
            age: rec.age,
            energy: rec.energy,
        },
        SporeDispersal {
            drift_speed: rec.drift_speed,
            lifetime: rec.lifetime,
        },
        rec.species,
        Position(pos),
        Velocity(Vec2::new(rec.vx, rec.vy)),
        Sprite {
            image: texture,
            color: Color::srgb(0.9, 0.9, 0.6),
            custom_size: Some(Vec2::splat(2.0)),
            ..default()
        },
        Transform::from_translation(pos.extend(0.55)),
        DespawnOnExit(AppState::InGame),
    )
}

/// Restore a `SaveData` into the world, clearing existing entities first.
/// Also restores the `SimRng` so continuation is deterministic.
pub(crate) fn load_world(world: &mut World, data: SaveData) {
    // Clear existing entities in categories we are about to restore.
    // `world.despawn` recursively removes child sprites.
    macro_rules! clear_category {
        ($filter:ty) => {{
            let entities: Vec<Entity> = world
                .query_filtered::<Entity, $filter>()
                .iter(world)
                .collect();
            for e in entities {
                world.despawn(e);
            }
        }};
    }

    clear_category!(With<Creature>);
    clear_category!(With<Plant>);
    clear_category!(With<StemSegment>);
    clear_category!(With<FoodBud>);
    clear_category!(With<Microbe>);
    clear_category!(With<Spore>);
    clear_category!(With<PlantBase>);
    clear_category!(With<Corpse>);
    clear_category!(With<ClusterNodesSpawned>);

    // Restore world grid.
    if let Some(world_rec) = &data.world {
        if let Some(mut settings) = world.get_resource_mut::<Settings>() {
            let cfg = &mut settings.simulation;
            cfg.world_tiles_width = world_rec.width;
            cfg.world_tiles_height = world_rec.height;
            if world_rec.layout.is_none() {
                // Previous builds used the default physical extents at all three tile counts.
                cfg.world_width = Settings::default().simulation.world_width;
                cfg.world_height = Settings::default().simulation.world_height;
            }
            if let Some((seed, width, height)) = world_rec.layout {
                cfg.seed = seed;
                cfg.world_width = width;
                cfg.world_height = height;
            }
        }
        let mut grid =
            WorldGrid::from_tiles(world_rec.width, world_rec.height, world_rec.tiles.clone());
        grid.young = world_rec.young.clone();
        grid.plankton = world_rec.plankton.clone();
        world.insert_resource(grid);
    }

    // Restore stats, analytics, performance metrics, the simulation RNG, and brain-level unlocks.
    world.insert_resource(data.stats.clone());
    world.insert_resource(data.analytics.clone());
    world.insert_resource(data.performance_metrics.clone());
    world.insert_resource(data.rng.clone());
    world.insert_resource(data.brain_level_unlock);
    world.insert_resource(data.innovation_tracker.clone());
    world.insert_resource(data.neat_speciation.clone());
    world.insert_resource(MicrobeRespawnTimer::from_save(data.microbe_respawn_timer));
    world.insert_resource(JointedWorld(data.jointed));
    world.insert_resource(data.real_energy);
    world.insert_resource(data.currents);
    world.insert_resource(data.living_microbes.clone());
    match SupplementalFounding::from_save(data.supplemental_founding) {
        Some(supp) => world.insert_resource(supp),
        None => {
            world.remove_resource::<SupplementalFounding>();
        }
    }

    // Restore creatures.
    let mut load_rng = StdRng::seed_from_u64(0);
    let mut memory_placeholder = 1u64;
    for rec in &data.creatures {
        let Some(genome) = Genome::from_bytes(&rec.genome) else {
            warn!("load_world: skipping creature with invalid genome length");
            continue;
        };
        let id = world
            .spawn((
                CreatureBundle::new(
                    Vec2::new(rec.x, rec.y),
                    genome.clone(),
                    &mut load_rng,
                    rec.species,
                    rec.energy,
                ),
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        let brain = rec.brain.clone().unwrap_or_else(|| {
            let phenotype = genome.decode();
            CreatureBrain::Fixed(Box::new(crate::neural::Brain::from_seed(
                phenotype.neural_seed,
            )))
        });
        world.entity_mut(id).insert((
            rec.lineage,
            Velocity(Vec2::new(rec.vx, rec.vy)),
            Energy {
                current: rec.energy,
                max: rec.energy_max,
            },
            Age(rec.age),
            JuvenileState {
                elapsed: rec.juvenile_elapsed,
                period: genome.decode().maturation_period,
            },
            Health {
                current: rec.health,
                max: rec.health_max,
            },
            DietaryLock {
                specialization: rec.diet_spec,
                dominant_type: rec.diet_dominant.and_then(|v| match v {
                    0 => Some(crate::genome::FoodType::Plant),
                    1 => Some(crate::genome::FoodType::Meat),
                    2 => Some(crate::genome::FoodType::Nutrient),
                    _ => None,
                }),
            },
            brain,
            CreatureMemory::from_records(&rec.memory, &mut memory_placeholder),
        ));
        if data.jointed
            && let Some(body) = rec
                .pose
                .as_ref()
                .and_then(|p| JointedBody::from_save(&genome, p))
        {
            world.entity_mut(id).insert(body);
        }
    }

    // Restore plants.
    let (meat_texture, plant_texture) = {
        let ft = world.resource::<FoodTextures>();
        (ft.meat.clone(), ft.plant.clone())
    };
    let (microbe_phototroph, microbe_chemotroph) = {
        let ct = world.resource::<crate::components::CreatureTextures>();
        (ct.microbe_phototroph.clone(), ct.microbe_chemotroph.clone())
    };
    let mut plant_entities: Vec<Entity> = Vec::with_capacity(data.plants.len());
    let mut plant_phenotypes: Vec<(PlantSpecies, crate::genome::PlantPhenotype)> =
        Vec::with_capacity(data.plants.len());
    let mut plant_z_offsets: Vec<f32> = Vec::with_capacity(data.plants.len());
    let mut plant_node_counts: Vec<usize> = Vec::with_capacity(data.plants.len());
    let mut plant_positions: Vec<Vec2> = Vec::with_capacity(data.plants.len());
    let mut plant_skeletons: Vec<StemSkeleton> = Vec::with_capacity(data.plants.len());
    let mut orientation_rng = crate::plants::RngWrapper::ChaCha(data.rng.0.clone());
    for rec in &data.plants {
        let pgenome = PlantGenome {
            bytes: rec.genome_bytes.clone(),
        };
        let phenotype = pgenome.decode();
        let pos = Vec2::new(rec.x, rec.y);
        let timer = BudTimer {
            elapsed: rec.bud_timer_elapsed,
            next_interval: rec.bud_timer_next_interval,
            min_interval: rec.bud_timer_min_interval,
            max_interval: rec.bud_timer_max_interval,
            max_active_buds: rec.bud_timer_max_active_buds,
        };
        let growth = PlantGrowth {
            age: rec.growth_age,
            max_depth: rec.growth_max_depth,
            current_depth: rec.growth_current_depth,
            max_stems: rec.growth_max_stems,
            stem_count: rec.growth_stem_count,
            growth_multiplier: rec.growth_multiplier,
        };
        let orientation = PlantOrientation {
            base_angle: rec.base_angle,
            branch_angle_noise: rec.branch_angle_noise,
            z_offset: rec.z_offset,
        };

        let mut entity_cmd = world.spawn((
            Plant,
            RootedPlant,
            rec.species,
            PlantSpeciesId::from_genome(&pgenome),
            Position(pos),
            growth,
            PlantMaturity {
                age: rec.growth_age,
                mature: rec.growth_age >= phenotype.reproductive_maturity,
            },
            crate::components::PlantGenome(pgenome.clone()),
            PlantPhenotype(phenotype.clone()),
            timer,
            orientation,
            DespawnOnExit(AppState::InGame),
        ));

        let id = entity_cmd.id();

        // Restore the saved skeleton if available; otherwise regenerate from the
        // phenotype and orientation. Resize blocked_nodes to match the node count
        // in case this save predates per-node blocking.
        let mut skeleton = rec.skeleton.clone().unwrap_or_else(|| match rec.species {
            PlantSpecies::Stalactite => crate::plants::build_stalactite_skeleton(
                &phenotype,
                &orientation,
                &mut orientation_rng,
            ),
            _ => crate::plants::build_fan_l_system(
                rec.species,
                &phenotype,
                &orientation,
                &mut orientation_rng,
            ),
        });
        skeleton.grown_nodes = rec
            .skeleton_grown_nodes
            .min(skeleton.nodes.len().saturating_sub(1));
        if skeleton.blocked_nodes.len() != skeleton.nodes.len() {
            skeleton.blocked_nodes.resize(skeleton.nodes.len(), false);
        }
        plant_node_counts.push(skeleton.nodes.len());
        plant_positions.push(pos);
        plant_skeletons.push(skeleton.clone());
        entity_cmd.insert((skeleton, StemNodeEntities(vec![id])));

        plant_entities.push(id);
        plant_phenotypes.push((rec.species, phenotype.clone()));
        plant_z_offsets.push(orientation.z_offset);

        let stem_color = plants::species_stem_color(rec.species, &phenotype);
        world.spawn((
            PlantBase(id),
            Sprite {
                color: stem_color,
                custom_size: Some(Vec2::new(20.0, 20.0)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.55 + orientation.z_offset)),
            DespawnOnExit(AppState::InGame),
        ));
    }

    // Restore stems. Ensure asset resources exist (tests run without AssetPlugin).
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<ColorMaterial>>();
    let mut restored_stem_entries: Vec<(usize, usize, Entity)> = Vec::new();
    world.resource_scope::<Assets<Mesh>, _>(|world, mut meshes| {
        world.resource_scope::<Assets<ColorMaterial>, _>(|world, mut materials| {
            for rec in &data.stems {
                let plant_entity = plant_entities.get(rec.plant_index).copied();
                let plant = plant_entity.unwrap_or(Entity::PLACEHOLDER);

                let base_color = Color::srgb(rec.color[0], rec.color[1], rec.color[2]);
                let tip_color = rec.tip_color.map_or_else(
                    || {
                        plant_phenotypes
                            .get(rec.plant_index)
                            .map(|(species, p)| crate::plants::species_bud_color(*species, p))
                            .unwrap_or(base_color)
                    },
                    |c| Color::srgb(c[0], c[1], c[2]),
                );

                let z_offset = plant_z_offsets.get(rec.plant_index).copied().unwrap_or(0.0);
                let world_angle = if let Some(skeleton) = plant_skeletons.get(rec.plant_index) {
                    if rec.node_index < skeleton.nodes.len() {
                        let root_pos = plant_positions
                            .get(rec.plant_index)
                            .copied()
                            .unwrap_or(Vec2::ZERO);
                        let (_, angles) =
                            crate::plants::compute_node_world_transforms(root_pos, skeleton);
                        angles.get(rec.node_index).copied().unwrap_or(rec.angle)
                    } else {
                        rec.angle
                    }
                } else {
                    rec.angle
                };
                let bundle = build_stem_bundle(
                    rec,
                    plant,
                    base_color,
                    tip_color,
                    &mut meshes,
                    &mut materials,
                    z_offset,
                    world_angle,
                );
                let entity = world.spawn(bundle).id();
                restored_stem_entries.push((rec.plant_index, rec.node_index, entity));
            }
        });
    });

    // Rebuild the per-plant node-to-entity mapping so sway and growth work on
    // loaded plants too.
    let mut node_entities_per_plant: Vec<Vec<Entity>> = plant_node_counts
        .iter()
        .enumerate()
        .map(|(i, &len)| {
            let mut v = vec![Entity::PLACEHOLDER; len];
            v[0] = plant_entities[i];
            v
        })
        .collect();
    for (plant_index, node_index, entity) in restored_stem_entries {
        if plant_index < node_entities_per_plant.len()
            && node_index < node_entities_per_plant[plant_index].len()
        {
            node_entities_per_plant[plant_index][node_index] = entity;
        }
    }
    for (i, mapping) in node_entities_per_plant.into_iter().enumerate() {
        if !mapping.is_empty() {
            world
                .entity_mut(plant_entities[i])
                .insert(StemNodeEntities(mapping));
        }
    }

    // Restore food buds.
    for rec in &data.food_buds {
        let pos = Vec2::new(rec.x, rec.y);
        let texture = if rec.is_meat {
            meat_texture.clone()
        } else {
            plant_texture.clone()
        };
        let plant = rec
            .plant_index
            .and_then(|idx| plant_entities.get(idx).copied());
        let z_offset = rec
            .plant_index
            .and_then(|idx| plant_z_offsets.get(idx).copied())
            .unwrap_or(0.0);
        let id = world
            .spawn((
                FoodBud {
                    remaining: rec.remaining,
                    max_energy: rec.max_energy,
                    base_size: rec.base_size,
                    is_meat: rec.is_meat,
                    growth_rate: rec.growth_rate,
                    plant,
                    attached_node: rec.attached_node,
                    offset_along: rec.offset_along,
                },
                Position(pos),
                Sprite {
                    image: texture,
                    color: Color::srgb(rec.color[0], rec.color[1], rec.color[2]),
                    custom_size: Some(Vec2::splat(rec.base_size)),
                    ..default()
                },
                Transform::from_translation(pos.extend(0.6 + z_offset)),
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        if rec.inedible {
            world.entity_mut(id).insert(Inedible);
        }
        if rec.has_cluster {
            world
                .entity_mut(id)
                .insert(make_food_cluster(rec.max_energy, rec.base_size));
        }
    }

    for body in data.carcasses.iter().filter_map(CarcassRecord::bundle) {
        world.spawn(body);
    }

    // Restore microbes.
    for rec in &data.microbes {
        let pos = Vec2::new(rec.x, rec.y);
        let mut entity = world.spawn((
            Microbe,
            rec.microbe_type,
            Position(pos),
            Velocity(Vec2::new(rec.vx, rec.vy)),
            Energy {
                current: rec.energy,
                max: 60.0,
            },
            Sprite {
                image: match rec.microbe_type {
                    MicrobeType::Nutrient => microbe_chemotroph.clone(),
                    MicrobeType::Photosynthetic => microbe_phototroph.clone(),
                },
                color: microbe_color(rec.microbe_type),
                custom_size: Some(Vec2::splat(3.0)),
                ..Default::default()
            },
            Transform::from_translation(pos.extend(0.5)),
            BoundingBox {
                half_w: 1.5,
                half_h: 1.5,
            },
            DespawnOnExit(AppState::InGame),
        ));
        if let Some(cell) = Cell::from_save(rec.cell) {
            let image = match rec.microbe_type {
                MicrobeType::Nutrient => microbe_chemotroph.clone(),
                MicrobeType::Photosynthetic => microbe_phototroph.clone(),
            };
            let vel = Vec2::new(rec.vx, rec.vy);
            let body = BodyGenes::from_save(rec.body.as_deref(), rec.plant.clone(), &cell);
            entity.insert(cell_bundle(cell, body, pos, vel, rec.energy, image));
        }
    }

    // Restore drifting spores.
    for rec in &data.spores {
        world.spawn(build_spore_bundle(rec, plant_texture.clone()));
    }
}

/// Tracks the last elapsed time a stats row was written.
#[derive(Resource, Default)]
struct LogTimer {
    last: f32,
}

/// Tracks the last elapsed time an autosave was written.
#[derive(Resource, Default)]
struct AutosaveTimer {
    last: f32,
}

/// Tracks the last elapsed time a performance row was written.
#[derive(Resource, Default)]
struct PerformanceLogTimer {
    last: f32,
}

/// Tracks the next rotating autosave slot index.
#[derive(Resource, Default)]
struct AutosaveSlot {
    index: usize,
}

use std::sync::OnceLock;
/// Global state for the crash hook: the directory where autosaves live and the
/// total slot count so the panic handler can copy the most recent slot.
use std::sync::atomic::{AtomicUsize, Ordering};

static AUTOSAVE_SLOT_COUNT: AtomicUsize = AtomicUsize::new(0);
static AUTOSAVE_DIR_GLOBAL: OnceLock<String> = OnceLock::new();

/// Resource for requesting a save from UI buttons (pause menu).
#[derive(Resource, Default)]
pub struct SaveRequest {
    pub requested: bool,
    pub quit_after: bool,
    pub name: Option<String>,
}

/// Resource controlling the save-name dialog overlay.
#[derive(Resource, Default)]
pub struct SaveDialogState {
    pub replace: bool,
    pub open: bool,
    pub quit_after: bool,
    pub name: String,
}

/// Resource for requesting a load from the LoadSave screen.
#[derive(Resource, Default)]
pub struct PendingLoad {
    pub path: Option<String>,
    prepared: Option<SaveData>,
    pub message: Option<String>,
}

fn read_snapshot(path: &str) -> Result<SaveData, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Cannot read this save. {e}"))?;
    let data: SaveData =
        ron::from_str(&text).map_err(|e| format!("Cannot decode this save. {e}"))?;
    if data.version > SAVE_VERSION {
        return Err(format!("Save version {} needs a newer game.", data.version));
    }
    let Some(grid) = &data.world else {
        return Err("The terrain is missing.".into());
    };
    if grid.width == 0
        || grid.height == 0
        || grid.width.checked_mul(grid.height) != Some(grid.tiles.len())
        || grid
            .layout
            .is_some_and(|(_, w, h)| !w.is_finite() || !h.is_finite() || w <= 0. || h <= 0.)
    {
        return Err("The terrain dimensions are damaged.".into());
    }
    Ok(data)
}

impl PendingLoad {
    pub fn prepare(&mut self, path: &str) -> bool {
        self.path = None;
        self.prepared = None;
        match read_snapshot(path) {
            Ok(data) => {
                self.message = None;
                self.path = Some(path.into());
                self.prepared = Some(data);
                true
            }
            Err(reason) => {
                self.message = Some(reason);
                false
            }
        }
    }
}

/// Set to true during an OnEnter load so world-generation systems can skip.
#[derive(Resource, Default, Debug)]
pub struct LoadedFromSave(pub bool);

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LogTimer>()
            .init_resource::<AutosaveTimer>()
            .init_resource::<PerformanceLogTimer>()
            .init_resource::<AutosaveSlot>()
            .init_resource::<SaveRequest>()
            .init_resource::<SaveDialogState>()
            .init_resource::<PendingLoad>()
            .init_resource::<LoadedFromSave>()
            .insert_resource(CrashReport {
                message: check_crash_log(),
            })
            .add_systems(
                OnEnter(AppState::InGame),
                (
                    load_on_enter.before(crate::world::init_world),
                    init_log,
                    init_performance_log,
                    init_autosave,
                ),
            )
            .add_systems(
                Update,
                (
                    // Explicit UI requests still work while a dialog owns the keyboard.
                    load_system_exclusive.run_if(
                        (|load: Res<PendingLoad>| load.path.is_some()).or(
                            bevy::input::common_conditions::input_just_pressed(KeyCode::F9)
                                .and(crate::ui::hotkeys::world_input_enabled),
                        ),
                    ),
                    handle_save_request.run_if(
                        (|save: Res<SaveRequest>| save.requested).or(
                            bevy::input::common_conditions::input_just_pressed(KeyCode::F5)
                                .and(crate::ui::hotkeys::world_input_enabled),
                        ),
                    ),
                    autosave_system,
                    handle_performance_export,
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                clear_loaded_from_save
                    .after(load_system_exclusive)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (log_system, performance_sampling_system).run_if(sim_active),
            );

        install_panic_hook();
    }
}

fn build_save_data(
    settings: &Settings,
    rng: &crate::sim::SimRng,
    respawn: &MicrobeRespawnTimer,
    supplemental: Option<&SupplementalFounding>,
    jointed: bool,
    real_energy: RealEnergy,
    living: Option<&LivingMicrobes>,
    currents: Option<&Currents>,
    stats: &SimStats,
    analytics: &AnalyticsData,
    performance_metrics: &PerformanceMetrics,
    brain_level_unlock: &BrainLevelUnlock,
    innovation_tracker: &InnovationTracker,
    neat_speciation: &NeatSpeciation,
    grid: &WorldGrid,
    creature_query: &Query<
        (
            &CreatureGenome,
            &Position,
            &Velocity,
            &Energy,
            &Age,
            &JuvenileState,
            &Health,
            &DietaryLock,
            &CreatureBrain,
            &CreatureMemory,
            &Lineage,
            &crate::genome::SpeciesId,
            Option<&JointedBody>,
        ),
        With<Creature>,
    >,
    plant_query: &Query<
        (
            Entity,
            &PlantSpecies,
            &Position,
            &crate::components::PlantGenome,
            &PlantGrowth,
            &BudTimer,
            Option<&StemSkeleton>,
            Option<&PlantOrientation>,
        ),
        With<Plant>,
    >,
    stem_query: &Query<(&StemSegment, &Position, &StemColor, Option<&StemGrowth>)>,
    bud_query: &Query<(
        &FoodBud,
        &Position,
        Option<&Sprite>,
        Option<&FoodCluster>,
        Option<&Inedible>,
    )>,
    microbe_query: &Query<
        (
            &Position,
            &Velocity,
            &Energy,
            &MicrobeType,
            Option<(&Cell, &BodyGenes)>,
        ),
        With<Microbe>,
    >,
    spore_query: &Query<(&Spore, &SporeDispersal, &PlantSpecies, &Position, &Velocity)>,
    remains: &Query<Remains>,
) -> SaveData {
    let creatures: Vec<CreatureRecord> = creature_query
        .iter()
        .map(
            |(
                genome,
                pos,
                velocity,
                energy,
                age,
                juvenile,
                health,
                diet,
                brain,
                memory,
                lineage,
                species,
                jointed,
            )| {
                CreatureRecord {
                    lineage: *lineage,
                    species: Some(*species),
                    genome: genome.0.to_bytes(),
                    x: pos.0.x,
                    y: pos.0.y,
                    vx: velocity.0.x,
                    vy: velocity.0.y,
                    energy: energy.current,
                    energy_max: energy.max,
                    age: age.0,
                    juvenile_elapsed: juvenile.elapsed,
                    health: health.current,
                    health_max: health.max,
                    diet_spec: diet.specialization,
                    diet_dominant: diet.dominant_type.map(|t| t as u8),
                    brain: Some(brain.clone()),
                    memory: memory
                        .food
                        .iter()
                        .chain(memory.mates.iter())
                        .chain(memory.predators.iter())
                        .map(|entry| MemoryRecord {
                            x: entry.position.x,
                            y: entry.position.y,
                            priority: entry.priority,
                            age: entry.age,
                            lifetime: entry.lifetime,
                            memory_type: entry.memory_type,
                        })
                        .collect(),
                    pose: jointed.map(JointedBody::pose),
                }
            },
        )
        .collect();

    let plant_entities: Vec<Entity> = plant_query.iter().map(|(e, ..)| e).collect();
    let plants: Vec<PlantRecord> = plant_query
        .iter()
        .map(
            |(_e, species, pos, pgenome, growth, timer, skeleton, orient)| PlantRecord {
                species: *species,
                x: pos.0.x,
                y: pos.0.y,
                genome_bytes: pgenome.0.bytes.clone(),
                growth_age: growth.age,
                growth_max_depth: growth.max_depth,
                growth_current_depth: growth.current_depth,
                growth_max_stems: growth.max_stems,
                growth_multiplier: growth.growth_multiplier,
                growth_stem_count: growth.stem_count,
                bud_timer_elapsed: timer.elapsed,
                bud_timer_next_interval: timer.next_interval,
                bud_timer_min_interval: timer.min_interval,
                bud_timer_max_interval: timer.max_interval,
                bud_timer_max_active_buds: timer.max_active_buds,
                skeleton_grown_nodes: skeleton.map(|s| s.grown_nodes).unwrap_or(0),
                skeleton: skeleton.cloned(),
                base_angle: orient.map(|o| o.base_angle).unwrap_or(0.0),
                branch_angle_noise: orient.map(|o| o.branch_angle_noise).unwrap_or(0.0),
                z_offset: orient.map(|o| o.z_offset).unwrap_or(0.0),
            },
        )
        .collect();

    let stems: Vec<StemRecord> = stem_query
        .iter()
        .map(|(stem, pos, colors, growth)| {
            let plant_index = plant_entities
                .iter()
                .position(|&e| e == stem.plant)
                .unwrap_or(0);
            let base = colors.base.to_srgba();
            let tip = colors.tip.to_srgba();
            StemRecord {
                plant_index,
                x: pos.0.x,
                y: pos.0.y,
                length: stem.length,
                angle: stem.angle,
                depth: stem.depth,
                color: [base.red, base.green, base.blue],
                tip_color: Some([tip.red, tip.green, tip.blue]),
                thickness: stem.thickness,
                node_index: stem.node_index,
                growth: growth.map(|g| g.progress),
            }
        })
        .collect();

    let food_buds: Vec<FoodBudRecord> = bud_query
        .iter()
        .map(|(bud, pos, sprite, cluster, inedible)| {
            // Fruit that grew in this game is drawn as a mesh.
            let color = sprite.map_or(Color::WHITE, |s| s.color).to_srgba();
            let plant_index = bud
                .plant
                .and_then(|plant| plant_entities.iter().position(|&e| e == plant));
            FoodBudRecord {
                x: pos.0.x,
                y: pos.0.y,
                remaining: bud.remaining,
                max_energy: bud.max_energy,
                base_size: bud.base_size,
                is_meat: bud.is_meat,
                growth_rate: bud.growth_rate,
                color: [color.red, color.green, color.blue],
                plant_index,
                attached_node: bud.attached_node,
                offset_along: bud.offset_along,
                has_cluster: cluster.is_some(),
                inedible: inedible.is_some(),
            }
        })
        .collect();

    let microbes: Vec<MicrobeRecord> = microbe_query
        .iter()
        .map(|(pos, vel, energy, microbe_type, cell)| MicrobeRecord {
            x: pos.0.x,
            y: pos.0.y,
            vx: vel.0.x,
            vy: vel.0.y,
            energy: energy.current,
            microbe_type: *microbe_type,
            cell: cell.map(|c| *c.0),
            body: cell.map(|c| c.1.0.to_bytes()),
            plant: cell.map(|c| c.1.1.bytes.clone()),
        })
        .collect();

    let spores: Vec<SporeRecord> = spore_query
        .iter()
        .map(|(spore, dispersal, species, pos, vel)| SporeRecord {
            species: *species,
            x: pos.0.x,
            y: pos.0.y,
            vx: vel.0.x,
            vy: vel.0.y,
            genome_bytes: spore.genome.bytes.clone(),
            age: spore.age,
            energy: spore.energy,
            drift_speed: dispersal.drift_speed,
            lifetime: dispersal.lifetime,
        })
        .collect();

    let (w, h, tiles_slice) = grid.export_tiles();
    let world = WorldRecord {
        layout: Some((
            settings.simulation.seed,
            settings.simulation.world_width,
            settings.simulation.world_height,
        )),
        width: w,
        height: h,
        tiles: tiles_slice.to_vec(),
        young: grid.young.clone(),
        plankton: grid.plankton.clone(),
    };

    SaveData {
        version: SAVE_VERSION,
        rng: rng.clone(),
        stats: stats.clone(),
        creatures,
        plants,
        stems,
        food_buds,
        microbes,
        spores,
        world: Some(world),
        analytics: analytics.clone(),
        performance_metrics: performance_metrics.clone(),
        brain_level_unlock: *brain_level_unlock,
        innovation_tracker: innovation_tracker.clone(),
        neat_speciation: neat_speciation.clone(),
        microbe_respawn_timer: respawn.0,
        supplemental_founding: supplemental.cloned(),
        jointed,
        real_energy,
        living_microbes: living.cloned().unwrap_or_default(),
        currents: currents.cloned().unwrap_or_default(),
        carcasses: remains.iter().map(CarcassRecord::new).collect(),
    }
}

/// Keep the last working file until the complete replacement has been flushed.
fn replace_snapshot(
    path: &std::path::Path,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    write(tmp.as_file_mut())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

fn write_save_data(data: &SaveData, path: &str, stats: &SimStats) -> Result<(), String> {
    let text = ron::ser::to_string_pretty(data, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())?;
    replace_snapshot(path.as_ref(), |out| out.write_all(text.as_bytes()))
        .map_err(|e| e.to_string())?;
    write_genealogy_log(&data.analytics, stats.elapsed, path);
    Ok(())
}

/// Computes the path for the given rotating autosave slot.
fn autosave_path(slot: usize) -> String {
    format!("{AUTOSAVE_DIR}/{AUTOSAVE_PREFIX}-{slot}.{AUTOSAVE_EXTENSION}")
}

/// Periodically writes a rotating autosave while the simulation is active.
fn autosave_system(
    settings: Res<Settings>,
    stats: Res<SimStats>,
    mut timer: ResMut<AutosaveTimer>,
    mut slot: ResMut<AutosaveSlot>,
    (rng, respawn, supplemental, jointed, real_energy, living, currents): (
        Res<crate::sim::SimRng>,
        Res<MicrobeRespawnTimer>,
        Option<Res<SupplementalFounding>>,
        Option<Res<JointedWorld>>,
        Option<Res<RealEnergy>>,
        Option<Res<LivingMicrobes>>,
        Option<Res<Currents>>,
    ),
    analytics: Res<AnalyticsData>,
    performance_metrics: Res<PerformanceMetrics>,
    brain_level_unlock: Res<BrainLevelUnlock>,
    innovation_tracker: Res<InnovationTracker>,
    neat_speciation: Res<NeatSpeciation>,
    grid: Res<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    mut toasts: ResMut<crate::ui::notifications::Toasts>,
    time: Res<Time>,
    queries: (
        Query<
            (
                &CreatureGenome,
                &Position,
                &Velocity,
                &Energy,
                &Age,
                &JuvenileState,
                &Health,
                &DietaryLock,
                &CreatureBrain,
                &CreatureMemory,
                &Lineage,
                &crate::genome::SpeciesId,
                Option<&JointedBody>,
            ),
            With<Creature>,
        >,
        Query<
            (
                Entity,
                &PlantSpecies,
                &Position,
                &crate::components::PlantGenome,
                &PlantGrowth,
                &BudTimer,
                Option<&StemSkeleton>,
                Option<&PlantOrientation>,
            ),
            With<Plant>,
        >,
        Query<(&StemSegment, &Position, &StemColor, Option<&StemGrowth>)>,
        Query<(
            &FoodBud,
            &Position,
            Option<&Sprite>,
            Option<&FoodCluster>,
            Option<&Inedible>,
        )>,
        Query<
            (
                &Position,
                &Velocity,
                &Energy,
                &MicrobeType,
                Option<(&Cell, &BodyGenes)>,
            ),
            With<Microbe>,
        >,
        Query<(&Spore, &SporeDispersal, &PlantSpecies, &Position, &Velocity)>,
        Query<Remains>,
    ),
) {
    let (creature_query, plant_query, stem_query, bud_query, microbe_query, spore_query, remains) =
        queries;
    if !settings.simulation.autosave_enabled {
        return;
    }
    let interval = settings.simulation.autosave_interval_seconds;
    if interval <= 0.0 {
        return;
    }
    let elapsed = stats.elapsed;
    if elapsed - timer.last < interval {
        return;
    }
    timer.last = elapsed;

    let _start = std::time::Instant::now();
    let data = build_save_data(
        &settings,
        &rng,
        &respawn,
        supplemental.as_deref(),
        jointed.is_some_and(|r| r.0),
        real_energy.as_deref().copied().unwrap_or_default(),
        living.as_deref(),
        currents.as_deref(),
        &stats,
        &analytics,
        &performance_metrics,
        &brain_level_unlock,
        &innovation_tracker,
        &neat_speciation,
        &grid,
        &creature_query,
        &plant_query,
        &stem_query,
        &bud_query,
        &microbe_query,
        &spore_query,
        &remains,
    );
    let slots = settings.simulation.autosave_slots.max(1);
    let path = autosave_path(slot.index);
    if let Err(err) = write_save_data(&data, &path, &stats) {
        timings.record("save", _start.elapsed());
        toasts.error(time.elapsed_secs(), format!("Autosave failed. {err}"));
        return;
    }
    slot.index = (slot.index + 1) % slots;
    timings.record("save", _start.elapsed());
    toasts.success(time.elapsed_secs(), format!("Autosaved to {}", path));

    // Update the global crash-hook state so a panic can copy the latest slot.
    AUTOSAVE_SLOT_COUNT.store(slots, Ordering::Relaxed);
    let _ = AUTOSAVE_DIR_GLOBAL.set(AUTOSAVE_DIR.to_string());
}

pub(crate) fn manual_stem(name: &str) -> String {
    name.trim()
        .replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '_', "_")
}

/// Handles save requests from the pause menu and quit-after-save.
fn handle_save_request(
    settings: Res<Settings>,
    mut save_request: ResMut<SaveRequest>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<AppState>>,
    // Paired to stay within Bevy's 16-parameter limit.
    (rng, respawn, supplemental, jointed, real_energy, living, currents): (
        Res<crate::sim::SimRng>,
        Res<MicrobeRespawnTimer>,
        Option<Res<SupplementalFounding>>,
        Option<Res<JointedWorld>>,
        Option<Res<RealEnergy>>,
        Option<Res<LivingMicrobes>>,
        Option<Res<Currents>>,
    ),
    stats: Res<SimStats>,
    analytics: Res<AnalyticsData>,
    performance_metrics: Res<PerformanceMetrics>,
    brain_level_unlock: Res<BrainLevelUnlock>,
    innovation_tracker: Res<InnovationTracker>,
    neat_speciation: Res<NeatSpeciation>,
    grid: Res<WorldGrid>,
    mut timings: ResMut<SystemTimings>,
    mut toasts: ResMut<crate::ui::notifications::Toasts>,
    time: Res<Time>,
    queries: (
        Query<
            (
                &CreatureGenome,
                &Position,
                &Velocity,
                &Energy,
                &Age,
                &JuvenileState,
                &Health,
                &DietaryLock,
                &CreatureBrain,
                &CreatureMemory,
                &Lineage,
                &crate::genome::SpeciesId,
                Option<&JointedBody>,
            ),
            With<Creature>,
        >,
        Query<
            (
                Entity,
                &PlantSpecies,
                &Position,
                &crate::components::PlantGenome,
                &PlantGrowth,
                &BudTimer,
                Option<&StemSkeleton>,
                Option<&PlantOrientation>,
            ),
            With<Plant>,
        >,
        Query<(&StemSegment, &Position, &StemColor, Option<&StemGrowth>)>,
        Query<(
            &FoodBud,
            &Position,
            Option<&Sprite>,
            Option<&FoodCluster>,
            Option<&Inedible>,
        )>,
        Query<
            (
                &Position,
                &Velocity,
                &Energy,
                &MicrobeType,
                Option<(&Cell, &BodyGenes)>,
            ),
            With<Microbe>,
        >,
        Query<(&Spore, &SporeDispersal, &PlantSpecies, &Position, &Velocity)>,
        Query<Remains>,
    ),
) {
    let (creature_query, plant_query, stem_query, bud_query, microbe_query, spore_query, remains) =
        queries;
    let triggered = save_request.requested || keys.just_pressed(KeyCode::F5);
    if !triggered {
        return;
    }

    let _start = std::time::Instant::now();
    let data = build_save_data(
        &settings,
        &rng,
        &respawn,
        supplemental.as_deref(),
        jointed.is_some_and(|r| r.0),
        real_energy.as_deref().copied().unwrap_or_default(),
        living.as_deref(),
        currents.as_deref(),
        &stats,
        &analytics,
        &performance_metrics,
        &brain_level_unlock,
        &innovation_tracker,
        &neat_speciation,
        &grid,
        &creature_query,
        &plant_query,
        &stem_query,
        &bud_query,
        &microbe_query,
        &spore_query,
        &remains,
    );

    let name = save_request
        .name
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("save");
    let safe_name = manual_stem(name);
    let path = format!("saves/{safe_name}.ron");
    if let Err(err) = write_save_data(&data, &path, &stats) {
        timings.record("save", _start.elapsed());
        toasts.error(time.elapsed_secs(), format!("Could not save {path}. {err}"));
        save_request.requested = false;
        save_request.quit_after = false;
        save_request.name = None;
        return;
    }
    timings.record("save", _start.elapsed());
    toasts.success(time.elapsed_secs(), format!("Saved to {}", path));

    save_request.requested = false;
    save_request.name = None;

    if save_request.quit_after {
        save_request.quit_after = false;
        next_state.set(AppState::Menu);
    }
}

/// Load a pending save before any OnEnter world-generation systems run.
/// This prevents `init_world` and initial spawners from overwriting the saved state.
pub(crate) fn load_on_enter(world: &mut World) {
    let path = {
        let mut pending = world.resource_mut::<PendingLoad>();
        match pending.path.take() {
            Some(p) => p,
            None => return,
        }
    };

    let mut data = match world.resource_mut::<PendingLoad>().prepared.take() {
        Some(data) => data,
        None => match read_snapshot(&path) {
            Ok(data) => data,
            Err(err) => {
                world.resource_mut::<PendingLoad>().message = Some(err);
                world
                    .resource_mut::<NextState<AppState>>()
                    .set(AppState::LoadSave);
                return;
            }
        },
    };
    let elapsed = world.resource::<SimStats>().elapsed;
    let mut log = world.resource_mut::<SimLog>();
    if !verify_save_version(&data, &mut log, elapsed) {
        return;
    }
    migrate_save(&mut data);

    load_world(world, data);
    world.resource_mut::<LoadedFromSave>().0 = true;
}

fn load_system_exclusive(world: &mut World) {
    let quickload = world
        .resource::<ButtonInput<KeyCode>>()
        .just_pressed(KeyCode::F9);
    let load_path = world
        .resource_mut::<PendingLoad>()
        .path
        .take()
        .or_else(|| quickload.then(|| SAVE_PATH.to_string()));
    let Some(load_path) = load_path else {
        return;
    };

    let mut data = match read_snapshot(&load_path) {
        Ok(data) => data,
        Err(err) => {
            let t = world.resource::<Time>().elapsed_secs();
            world
                .resource_mut::<crate::ui::notifications::Toasts>()
                .error(t, err);
            return;
        }
    };
    if let Some(grid) = &data.world {
        let cfg = &world.resource::<Settings>().simulation;
        if (cfg.world_tiles_width, cfg.world_tiles_height) != (grid.width, grid.height)
            || grid
                .layout
                .is_some_and(|(_, w, h)| (w, h) != (cfg.world_width, cfg.world_height))
        {
            let t = world.resource::<Time>().elapsed_secs();
            world
                .resource_mut::<crate::ui::notifications::Toasts>()
                .error(
                    t,
                    "Different map size. Open this save from the Ocean Archive.",
                );
            return;
        }
    }
    let elapsed = world.resource::<SimStats>().elapsed;
    if !verify_save_version(&data, &mut world.resource_mut::<SimLog>(), elapsed) {
        return;
    }
    migrate_save(&mut data);

    let creature_count = data.creatures.len();
    let plant_count = data.plants.len();
    let stem_count = data.stems.len();
    let bud_count = data.food_buds.len();
    let microbe_count = data.microbes.len();
    let spore_count = data.spores.len();
    load_world(world, data);
    world.resource_mut::<LoadedFromSave>().0 = true;
    world.resource_mut::<Paused>().0 = true;
    world.resource_mut::<SimSpeed>().0 = 1.0;
    info!(
        "load: restored {creature_count} creatures, {plant_count} plants, {stem_count} stems, {bud_count} buds, {microbe_count} microbes, {spore_count} spores from {load_path}"
    );
}

#[allow(dead_code)]
fn load_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut stats: ResMut<SimStats>,
    mut log: ResMut<SimLog>,
    mut analytics: ResMut<AnalyticsData>,
    mut rng: ResMut<crate::sim::SimRng>,
    mut respawn: ResMut<MicrobeRespawnTimer>,
    mut pending_load: ResMut<PendingLoad>,
    mut loaded: ResMut<LoadedFromSave>,
    food_textures: Res<FoodTextures>,
    creature_textures: Res<crate::components::CreatureTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    existing_buds: Query<(Entity, Option<&Children>), With<FoodBud>>,
    existing_entities: Query<
        Entity,
        Or<(
            With<Creature>,
            With<Plant>,
            With<StemSegment>,
            With<Microbe>,
            With<Spore>,
            With<PlantBase>,
            With<Corpse>,
            With<ClusterNodesSpawned>,
        )>,
    >,
) {
    // Trigger on F9 keypress or when a pending load is set from the LoadSave screen.
    let load_path = if let Some(path) = pending_load.path.take() {
        path
    } else if keys.just_pressed(KeyCode::F9) {
        SAVE_PATH.to_string()
    } else {
        return;
    };

    let text = match fs::read_to_string(&load_path) {
        Ok(t) => t,
        Err(e) => {
            error!("load: cannot read {load_path}: {e}");
            return;
        }
    };
    let mut data: SaveData = match ron::from_str(&text) {
        Ok(d) => d,
        Err(e) => {
            error!("load: parse failed: {e}");
            return;
        }
    };

    if !verify_save_version(&data, &mut log, stats.elapsed) {
        return;
    }
    migrate_save(&mut data);

    // ── Clear all existing entities ──
    for entity in existing_entities.iter() {
        commands.entity(entity).despawn();
    }
    for (entity, children) in existing_buds.iter() {
        if let Some(children) = children {
            for child in children.iter() {
                commands.entity(child).despawn();
            }
        }
        commands.entity(entity).despawn();
    }

    // ── Restore world grid ──
    if let Some(world_rec) = &data.world {
        let mut grid =
            WorldGrid::from_tiles(world_rec.width, world_rec.height, world_rec.tiles.clone());
        grid.young = world_rec.young.clone();
        grid.plankton = world_rec.plankton.clone();
        commands.insert_resource(grid);
    }

    // ── Restore performance metrics ──
    commands.insert_resource(data.performance_metrics.clone());

    // ── Restore creatures ──
    let creature_count = data.creatures.len();
    let mut load_rng = StdRng::seed_from_u64(0);
    for rec in &data.creatures {
        let Some(genome) = Genome::from_bytes(&rec.genome) else {
            warn!("load: skipping creature with invalid genome length");
            continue;
        };

        let id = commands
            .spawn((
                CreatureBundle::new(
                    Vec2::new(rec.x, rec.y),
                    genome.clone(),
                    &mut load_rng,
                    rec.species,
                    rec.energy,
                ),
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        commands.entity(id).insert((
            rec.lineage,
            Energy {
                current: rec.energy,
                max: rec.energy_max,
            },
            Age(rec.age),
            Health {
                current: rec.health,
                max: rec.health_max,
            },
            DietaryLock {
                specialization: rec.diet_spec,
                dominant_type: rec.diet_dominant.and_then(|v| match v {
                    0 => Some(crate::genome::FoodType::Plant),
                    1 => Some(crate::genome::FoodType::Meat),
                    2 => Some(crate::genome::FoodType::Nutrient),
                    _ => None,
                }),
            },
        ));
        if data.jointed
            && let Some(body) = rec
                .pose
                .as_ref()
                .and_then(|p| JointedBody::from_save(&genome, p))
        {
            commands.entity(id).insert(body);
        }
    }

    // ── Restore plants ──
    let plant_count = data.plants.len();
    let mut plant_entities: Vec<Entity> = Vec::with_capacity(plant_count);
    let mut plant_phenotypes: Vec<(PlantSpecies, crate::genome::PlantPhenotype)> =
        Vec::with_capacity(plant_count);
    let mut plant_z_offsets: Vec<f32> = Vec::with_capacity(plant_count);
    let mut orientation_rng = crate::plants::RngWrapper::ChaCha(rng.clone().0);
    for rec in &data.plants {
        let pgenome = PlantGenome {
            bytes: rec.genome_bytes.clone(),
        };
        let phenotype = pgenome.decode();
        let pos = Vec2::new(rec.x, rec.y);
        let timer = BudTimer {
            elapsed: rec.bud_timer_elapsed,
            next_interval: rec.bud_timer_next_interval,
            min_interval: rec.bud_timer_min_interval,
            max_interval: rec.bud_timer_max_interval,
            max_active_buds: rec.bud_timer_max_active_buds,
        };
        let growth = PlantGrowth {
            age: rec.growth_age,
            max_depth: rec.growth_max_depth,
            current_depth: rec.growth_current_depth,
            max_stems: rec.growth_max_stems,
            stem_count: rec.growth_stem_count,
            growth_multiplier: rec.growth_multiplier,
        };
        let orientation = PlantOrientation {
            base_angle: rec.base_angle,
            branch_angle_noise: rec.branch_angle_noise,
            z_offset: rec.z_offset,
        };

        let id = commands
            .spawn((
                Plant,
                RootedPlant,
                rec.species,
                PlantSpeciesId::from_genome(&pgenome),
                Position(pos),
                growth,
                PlantMaturity {
                    age: rec.growth_age,
                    mature: rec.growth_age >= phenotype.reproductive_maturity,
                },
                crate::components::PlantGenome(pgenome.clone()),
                PlantPhenotype(phenotype.clone()),
                timer,
                orientation,
                DespawnOnExit(AppState::InGame),
            ))
            .id();

        // Keep the shape the plant grew into. Only the oldest saves lack it.
        let mut skeleton = rec.skeleton.clone().unwrap_or_else(|| match rec.species {
            PlantSpecies::Stalactite => crate::plants::build_stalactite_skeleton(
                &phenotype,
                &orientation,
                &mut orientation_rng,
            ),
            _ => crate::plants::build_fan_l_system(
                rec.species,
                &phenotype,
                &orientation,
                &mut orientation_rng,
            ),
        });
        skeleton.grown_nodes = rec
            .skeleton_grown_nodes
            .min(skeleton.nodes.len().saturating_sub(1));
        skeleton.blocked_nodes.resize(skeleton.nodes.len(), false);
        let mut revealed: Vec<(usize, f32)> = data
            .stems
            .iter()
            .filter(|s| {
                s.plant_index == plant_entities.len()
                    && (1..skeleton.nodes.len()).contains(&s.node_index)
            })
            .map(|s| (s.node_index, s.growth.unwrap_or(StemGrowth::MATURE)))
            .collect();
        if revealed.is_empty() {
            revealed = crate::plants::counted_stems(&skeleton, StemGrowth::MATURE);
        }
        let stem_color = plants::species_stem_color(rec.species, &phenotype);
        let tip_color = plants::species_bud_color(rec.species, &phenotype);
        let node_entities = crate::plants::spawn_stem_hierarchy(
            &mut commands,
            &mut meshes,
            &mut materials,
            id,
            pos,
            &skeleton,
            &revealed,
            stem_color,
            tip_color,
            orientation.z_offset,
        );
        commands
            .entity(id)
            .insert((skeleton, StemNodeEntities(node_entities)));

        plant_entities.push(id);
        plant_phenotypes.push((rec.species, phenotype.clone()));
        plant_z_offsets.push(orientation.z_offset);

        // Spawn base block sprite.
        commands.spawn((
            PlantBase(id),
            Sprite {
                color: stem_color,
                custom_size: Some(Vec2::new(20.0, 20.0)),
                ..default()
            },
            Transform::from_translation(pos.extend(0.55 + orientation.z_offset)),
            DespawnOnExit(AppState::InGame),
        ));
    }

    // ── Restore food buds ──
    let bud_count = data.food_buds.len();
    for rec in &data.food_buds {
        let pos = Vec2::new(rec.x, rec.y);
        let texture = if rec.is_meat {
            food_textures.meat.clone()
        } else {
            food_textures.plant.clone()
        };
        let plant = rec
            .plant_index
            .and_then(|idx| plant_entities.get(idx).copied());
        let z_offset = rec
            .plant_index
            .and_then(|idx| plant_z_offsets.get(idx).copied())
            .unwrap_or(0.0);
        let bud_entity = commands
            .spawn((
                FoodBud {
                    remaining: rec.remaining,
                    max_energy: rec.max_energy,
                    base_size: rec.base_size,
                    is_meat: rec.is_meat,
                    growth_rate: rec.growth_rate,
                    plant,
                    attached_node: rec.attached_node,
                    offset_along: rec.offset_along,
                },
                Position(pos),
                Sprite {
                    image: texture,
                    color: Color::srgb(rec.color[0], rec.color[1], rec.color[2]),
                    custom_size: Some(Vec2::splat(rec.base_size)),
                    ..default()
                },
                Transform::from_translation(pos.extend(0.6 + z_offset)),
                DespawnOnExit(AppState::InGame),
            ))
            .id();
        if rec.inedible {
            commands.entity(bud_entity).insert(Inedible);
        }
        if rec.has_cluster {
            commands
                .entity(bud_entity)
                .insert(make_food_cluster(rec.max_energy, rec.base_size));
        }
    }

    for body in data.carcasses.iter().filter_map(CarcassRecord::bundle) {
        commands.spawn(body);
    }

    // ── Restore microbes ──
    let microbe_count = data.microbes.len();
    for rec in &data.microbes {
        let pos = Vec2::new(rec.x, rec.y);
        let mut entity = commands.spawn((
            Microbe,
            rec.microbe_type,
            Position(pos),
            Velocity(Vec2::new(rec.vx, rec.vy)),
            Energy {
                current: rec.energy,
                max: 60.0,
            },
            Sprite {
                image: match rec.microbe_type {
                    MicrobeType::Nutrient => creature_textures.microbe_chemotroph.clone(),
                    MicrobeType::Photosynthetic => creature_textures.microbe_phototroph.clone(),
                },
                color: microbe_color(rec.microbe_type),
                custom_size: Some(Vec2::splat(3.0)),
                ..Default::default()
            },
            Transform::from_translation(pos.extend(0.5)),
            BoundingBox {
                half_w: 1.5,
                half_h: 1.5,
            },
            DespawnOnExit(AppState::InGame),
        ));
        if let Some(cell) = Cell::from_save(rec.cell) {
            let image = match rec.microbe_type {
                MicrobeType::Nutrient => creature_textures.microbe_chemotroph.clone(),
                MicrobeType::Photosynthetic => creature_textures.microbe_phototroph.clone(),
            };
            let vel = Vec2::new(rec.vx, rec.vy);
            let body = BodyGenes::from_save(rec.body.as_deref(), rec.plant.clone(), &cell);
            entity.insert(cell_bundle(cell, body, pos, vel, rec.energy, image));
        }
    }

    // ── Restore drifting spores ──
    let spore_count = data.spores.len();
    for rec in &data.spores {
        commands.spawn(build_spore_bundle(rec, food_textures.spore.clone()));
    }

    // ── Restore stats, analytics, and simulation RNG ──
    *stats = data.stats.clone();
    *analytics = data.analytics.clone();
    *rng = data.rng.clone();
    *respawn = MicrobeRespawnTimer::from_save(data.microbe_respawn_timer);
    commands.insert_resource(JointedWorld(data.jointed));
    commands.insert_resource(data.real_energy);
    commands.insert_resource(data.currents);
    commands.insert_resource(data.living_microbes.clone());
    match SupplementalFounding::from_save(data.supplemental_founding.clone()) {
        Some(supp) => commands.insert_resource(supp),
        None => commands.remove_resource::<SupplementalFounding>(),
    }
    loaded.0 = true;
    let stem_count = data.stems.len();
    info!(
        "load: restored {creature_count} creatures, {plant_count} plants, {stem_count} stems, {bud_count} buds, {microbe_count} microbes, {spore_count} spores from {load_path}"
    );
}

fn clear_loaded_from_save(mut loaded: ResMut<LoadedFromSave>) {
    loaded.0 = false;
}

fn init_log(mut timer: ResMut<LogTimer>) {
    timer.last = 0.0;
    if let Err(e) = fs::create_dir_all("logs") {
        error!("log: failed to create logs dir: {e}");
        return;
    }
    if let Err(e) = fs::write(LOG_PATH, "elapsed,population,births,deaths,fixed,neat\n") {
        error!("log: failed to init {LOG_PATH}: {e}");
    }
    if let Err(e) = fs::write(COMBINED_LOG_PATH, "=== Simulation Log ===\n\n") {
        error!("log: failed to init {COMBINED_LOG_PATH}: {e}");
    }
}

fn init_performance_log(mut timer: ResMut<PerformanceLogTimer>) {
    timer.last = 0.0;
    if let Err(e) = fs::create_dir_all("logs") {
        error!("log: failed to create logs dir: {e}");
        return;
    }
    let header = concat!(
        "elapsed,ups,frame_time_ms,total_entities,creatures,plants,microbes,food_buds,stems,",
        "sensor_ms,motor_ms,neural_ai_ms,neural_ai_fixed_ms,neural_ai_neat_ms,",
        "movement_ms,forage_ms,metabolism_ms,signal_ms,neural_attack_ms,attack_ms,",
        "reproduction_ms,death_ms,microbe_ms,stats_ms,",
        "spatial_hash_ms,light_grid_ms,step_signals_ms,world_physics_ms,sync_transforms_ms,",
        "avg_neat_nodes,avg_neat_connections,neat_species_count,save_ms,plant_ms,ui_ms,",
        "memory_formation_ms,memory_decay_ms\n"
    );
    if let Err(e) = fs::write(PERFORMANCE_LOG_PATH, header) {
        error!("log: failed to init {PERFORMANCE_LOG_PATH}: {e}");
    }
}

fn init_autosave(mut timer: ResMut<AutosaveTimer>, settings: Res<Settings>) {
    timer.last = 0.0;
    AUTOSAVE_SLOT_COUNT.store(settings.simulation.autosave_slots.max(1), Ordering::Relaxed);
    let _ = AUTOSAVE_DIR_GLOBAL.set(AUTOSAVE_DIR.to_string());
}

fn log_system(
    stats: Res<SimStats>,
    mut timer: ResMut<LogTimer>,
    brain_query: Query<&CreatureBrain, With<Creature>>,
) {
    if stats.elapsed - timer.last < LOG_INTERVAL {
        return;
    }
    timer.last = stats.elapsed;

    let mut fixed = 0usize;
    let mut neat = 0usize;
    for brain in brain_query.iter() {
        match brain {
            CreatureBrain::Fixed(_) => fixed += 1,
            CreatureBrain::Neat(_) => neat += 1,
        }
    }

    let row = format!(
        "{:.1},{},{},{},{},{}\n",
        stats.elapsed, stats.population, stats.births, stats.deaths, fixed, neat
    );

    let _ = fs::create_dir_all("logs");
    match fs::OpenOptions::new().append(true).open(LOG_PATH) {
        Ok(mut file) => {
            if let Err(e) = file.write_all(row.as_bytes()) {
                error!("log: append failed: {e}");
            }
        }
        Err(e) => error!("log: open failed: {e}"),
    }

    // Append human-readable stats to the combined log.
    let _ = fs::create_dir_all("logs");
    let combined_row = format!(
        "[t={:.1}s] Population: {} | Births: {} | Deaths: {} | Biogenesis: {} | Fixed: {} | NEAT: {}\n",
        stats.elapsed, stats.population, stats.births, stats.deaths, stats.biogenesis, fixed, neat
    );
    match fs::OpenOptions::new().append(true).open(COMBINED_LOG_PATH) {
        Ok(mut file) => {
            if let Err(e) = file.write_all(combined_row.as_bytes()) {
                error!("log: combined append failed: {e}");
            }
        }
        Err(e) => error!("log: combined open failed: {e}"),
    }

    info!(
        "[stats] t={:.0}s pop={} microbes={} herb={} omni={} carn={} births={} deaths={} fixed={} neat={}",
        stats.elapsed,
        stats.population,
        stats.microbes,
        stats.herbivores,
        stats.omnivores,
        stats.carnivores,
        stats.births,
        stats.deaths,
        fixed,
        neat
    );
}

/// Samples accumulated system timings and entity counts every simulated
/// second, stores them in `PerformanceMetrics`, and appends to `performance.csv`.
#[allow(clippy::too_many_arguments)]
fn performance_sampling_system(
    stats: Res<SimStats>,
    ups: Res<UpsTracker>,
    mut timer: ResMut<PerformanceLogTimer>,
    mut timings: ResMut<SystemTimings>,
    mut metrics: ResMut<PerformanceMetrics>,
    speciation: Res<NeatSpeciation>,
    creature_query: Query<(), With<Creature>>,
    plant_query: Query<(), With<Plant>>,
    microbe_query: Query<(), With<Microbe>>,
    food_bud_query: Query<(), With<FoodBud>>,
    stem_query: Query<(), With<StemSegment>>,
    brain_query: Query<&CreatureBrain, With<Creature>>,
) {
    if stats.elapsed - timer.last < PERFORMANCE_LOG_INTERVAL {
        return;
    }
    timer.last = stats.elapsed;
    let t = stats.elapsed;

    let accumulated = timings.take_accumulated();
    let get_ms = |name: &str| -> f32 {
        accumulated
            .get(name)
            .map(|a| a.mean().as_secs_f32() * 1000.0)
            .unwrap_or(0.0)
    };
    // Save/autosave runs infrequently, so use the max duration within the window
    // to expose lag spikes rather than the mean over the whole second.
    let save_ms = accumulated
        .get("save")
        .map(|a| a.max.as_secs_f32() * 1000.0)
        .unwrap_or(0.0);

    let creatures = creature_query.iter().count();
    let plants = plant_query.iter().count();
    let microbes = microbe_query.iter().count();
    let food_buds = food_bud_query.iter().count();
    let stems = stem_query.iter().count();
    let total_entities = creatures + plants + microbes + food_buds + stems;

    let mut neat_nodes = 0usize;
    let mut neat_connections = 0usize;
    let mut neat_count = 0usize;
    for brain in brain_query.iter() {
        if let CreatureBrain::Neat(genome) = brain {
            neat_count += 1;
            neat_nodes += genome.node_count();
            neat_connections += genome.connection_count();
        }
    }
    let avg_neat_nodes = if neat_count > 0 {
        neat_nodes as f32 / neat_count as f32
    } else {
        0.0
    };
    let avg_neat_connections = if neat_count > 0 {
        neat_connections as f32 / neat_count as f32
    } else {
        0.0
    };

    // Push to in-memory time series.
    let frame_time_ms = ups.frame_ms;
    metrics.ups.push(t, ups.current);
    metrics.frame_time_ms.push(t, frame_time_ms);
    metrics.total_entities.push(t, total_entities as f32);
    metrics.creatures.push(t, creatures as f32);
    metrics.plants.push(t, plants as f32);
    metrics.microbes.push(t, microbes as f32);
    metrics.food_buds.push(t, food_buds as f32);
    metrics.stems.push(t, stems as f32);
    metrics.sensor_ms.push(t, get_ms("sensor"));
    metrics.motor_ms.push(t, get_ms("motor"));
    metrics.neural_ai_ms.push(t, get_ms("neural_ai"));
    metrics
        .neural_ai_fixed_ms
        .push(t, get_ms("neural_ai_fixed"));
    metrics.neural_ai_neat_ms.push(t, get_ms("neural_ai_neat"));
    metrics.movement_ms.push(t, get_ms("movement"));
    metrics.forage_ms.push(t, get_ms("forage"));
    metrics.metabolism_ms.push(t, get_ms("metabolism"));
    metrics.signal_ms.push(t, get_ms("signal"));
    metrics.neural_attack_ms.push(t, get_ms("neural_attack"));
    metrics.attack_ms.push(t, get_ms("attack"));
    metrics.reproduction_ms.push(t, get_ms("reproduction"));
    metrics.death_ms.push(t, get_ms("death"));
    metrics.microbe_ms.push(t, get_ms("microbe"));
    metrics.stats_ms.push(t, get_ms("stats"));
    metrics.spatial_hash_ms.push(t, get_ms("spatial_hash"));
    metrics.light_grid_ms.push(t, get_ms("light_grid"));
    metrics.step_signals_ms.push(t, get_ms("step_signals"));
    metrics.world_physics_ms.push(t, get_ms("world_physics"));
    metrics
        .sync_transforms_ms
        .push(t, get_ms("sync_transforms"));
    let species_count = speciation.species_count();
    metrics.avg_neat_nodes.push(t, avg_neat_nodes);
    metrics.avg_neat_connections.push(t, avg_neat_connections);
    metrics.neat_species_count.push(t, species_count as f32);
    metrics.save_ms.push(t, save_ms);
    let plant_ms = accumulated
        .iter()
        .filter(|(k, _)| k.starts_with("plant_"))
        .map(|(_, a)| a.mean().as_secs_f32() * 1000.0)
        .sum::<f32>();
    let ui_ms = accumulated
        .iter()
        .filter(|(k, _)| k.starts_with("ui_"))
        .map(|(_, a)| a.mean().as_secs_f32() * 1000.0)
        .sum::<f32>();
    metrics.plant_ms.push(t, plant_ms);
    metrics.ui_ms.push(t, ui_ms);
    let memory_formation_ms = get_ms("memory_formation");
    let memory_decay_ms = get_ms("memory_decay");
    metrics.memory_formation_ms.push(t, memory_formation_ms);
    metrics.memory_decay_ms.push(t, memory_decay_ms);

    let row = format!(
        "{:.1},{:.2},{:.3},{},{},{},{},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{:.3},{:.3}\n",
        t,
        ups.current,
        frame_time_ms,
        total_entities,
        creatures,
        plants,
        microbes,
        food_buds,
        stems,
        get_ms("sensor"),
        get_ms("motor"),
        get_ms("neural_ai"),
        get_ms("neural_ai_fixed"),
        get_ms("neural_ai_neat"),
        get_ms("movement"),
        get_ms("forage"),
        get_ms("metabolism"),
        get_ms("signal"),
        get_ms("neural_attack"),
        get_ms("attack"),
        get_ms("reproduction"),
        get_ms("death"),
        get_ms("microbe"),
        get_ms("stats"),
        get_ms("spatial_hash"),
        get_ms("light_grid"),
        get_ms("step_signals"),
        get_ms("world_physics"),
        get_ms("sync_transforms"),
        avg_neat_nodes,
        avg_neat_connections,
        species_count,
        save_ms,
        plant_ms,
        ui_ms,
        memory_formation_ms,
        memory_decay_ms
    );

    let _ = fs::create_dir_all("logs");
    match fs::OpenOptions::new()
        .append(true)
        .open(PERFORMANCE_LOG_PATH)
    {
        Ok(mut file) => {
            if let Err(e) = file.write_all(row.as_bytes()) {
                error!("performance: append failed: {e}");
            }
        }
        Err(e) => error!("performance: open failed: {e}"),
    }
}

/// Write a human-readable log of the world creation to `logs/world_creation.txt`.
/// Includes seed, dimensions, biome list, tile counts, and boundary stats.
#[allow(dead_code)]
pub fn write_world_log(grid: &WorldGrid, settings: &Settings) {
    let w = grid.width;
    let h = grid.height;
    let seed = settings.simulation.seed;

    // Gather stats.
    let mut biome_counts: HashMap<Biome, usize> = HashMap::new();
    let mut kind_counts: HashMap<TileKind, usize> = HashMap::new();

    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x, y);
            *biome_counts.entry(tile.biome).or_insert(0) += 1;
            *kind_counts.entry(tile.kind).or_insert(0) += 1;
        }
    }

    let mut contents = String::new();
    contents.push_str("=== World Creation Log ===\n\n");
    contents.push_str(&format!("Seed: {}\n", seed));
    contents.push_str(&format!("Dimensions: {} x {} tiles\n", w, h));
    contents.push_str(&format!(
        "World size: {} x {} units\n\n",
        settings.simulation.world_width, settings.simulation.world_height
    ));

    contents.push_str("--- Biomes ---\n");
    let mut biome_vec: Vec<_> = biome_counts.iter().collect();
    biome_vec.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    for (biome, count) in biome_vec {
        let pct = *count as f32 / (w * h) as f32 * 100.0;
        contents.push_str(&format!(
            "  {}: {} tiles ({:.1}%)\n",
            biome.name(),
            count,
            pct
        ));
    }
    contents.push('\n');

    contents.push_str("--- Tile Types ---\n");
    let mut kind_vec: Vec<_> = kind_counts.iter().collect();
    kind_vec.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    for (kind, count) in kind_vec {
        let pct = *count as f32 / (w * h) as f32 * 100.0;
        let label = format!("{:?}", kind);
        contents.push_str(&format!("  {}: {} tiles ({:.1}%)\n", label, count, pct));
    }
    contents.push('\n');

    contents.push_str("--- Plant Zones ---\n");
    let plant_zone_count = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|(x, y)| {
            grid.tile(*x, *y).terrain_flags & crate::world::flags::BIOME_PLANT_ZONE != 0
        })
        .count();
    contents.push_str(&format!("  BIOME_PLANT_ZONE tiles: {}\n", plant_zone_count));
    contents.push('\n');

    contents.push_str("--- Cell Dump (x,y -> kind) ---\n");
    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x, y);
            contents.push_str(&format!("  ({},{}) -> {:?}\n", x, y, tile.kind));
        }
    }
    contents.push('\n');

    contents.push_str("=== End World Log ===\n");

    if let Err(e) = fs::create_dir_all("logs") {
        bevy::log::error!("write_world_log: failed to create logs dir: {e}");
        return;
    }
    let path = format!("logs/world_creation_{}.txt", seed);
    match fs::write(&path, &contents) {
        Ok(_) => bevy::log::info!("write_world_log: wrote world creation log to {path}"),
        Err(e) => bevy::log::error!("write_world_log: write failed: {e}"),
    }

    // Also write to the combined simulation log.
    match fs::write(COMBINED_LOG_PATH, &contents) {
        Ok(_) => {
            bevy::log::info!("write_world_log: wrote world creation log to {COMBINED_LOG_PATH}")
        }
        Err(e) => bevy::log::error!("write_world_log: combined log write failed: {e}"),
    }
}

/// Directory for genealogy reports, grouped by the save file that produced them.
/// e.g. `saves/autosave-0.ron` -> `logs/genealogy/autosave-0`.
fn genealogy_log_dir(save_path: &str) -> String {
    let path = std::path::Path::new(save_path);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown");
    format!("logs/genealogy/{stem}")
}

/// Write a human-readable genealogy report into a folder derived from the
/// save file that triggered it. Includes every species with lineage, stats,
/// and population.
pub fn write_genealogy_log(analytics: &AnalyticsData, elapsed: f32, save_path: &str) {
    let dir = genealogy_log_dir(save_path);
    let mut contents = String::new();
    contents.push_str("=== Genealogy Report ===\n\n");
    contents.push_str(&format!("Simulation time: {:.1}s\n", elapsed));
    contents.push_str(&format!(
        "Total species observed: {}\n",
        analytics.genealogy.nodes.len()
    ));
    contents.push_str(&format!(
        "Living species: {}\n",
        analytics
            .species_population
            .values()
            .filter(|&&v| v > 0)
            .count()
    ));
    contents.push_str(&format!(
        "Root species: {}\n\n",
        analytics.genealogy.root_species.len()
    ));

    // Sort species by first_seen time.
    let mut species_vec: Vec<&SpeciesNode> = analytics.genealogy.nodes.values().collect();
    species_vec.sort_by(|a, b| a.first_seen.partial_cmp(&b.first_seen).unwrap());

    for node in species_vec {
        let pop = analytics
            .species_population
            .get(&node.id)
            .copied()
            .unwrap_or(0);
        let status = if pop > 0 { "ALIVE" } else { "EXTINCT" };
        contents.push_str("---\n");
        contents.push_str(&format!("Species: {} ({}))\n", node.latin_name, status));
        contents.push_str(&format!("  ID: {}\n", node.id.0));
        contents.push_str(&format!("  Population: {}\n", pop));
        contents.push_str(&format!("  Peak population: {}\n", node.peak_population));
        contents.push_str(&format!("  Total births: {}\n", node.total_births));
        contents.push_str(&format!("  Total deaths: {}\n", node.total_deaths));
        contents.push_str(&format!("  First seen: {:.1}s\n", node.first_seen));
        contents.push_str(&format!("  Last seen: {:.1}s\n", node.last_seen));
        contents.push_str(&format!("  Children: {}\n", node.children.len()));

        if let Some(parent_id) = node.parent_id {
            if let Some(pnode) = analytics.genealogy.get(parent_id) {
                contents.push_str(&format!(
                    "  Parent: {} (ID: {})\n",
                    pnode.latin_name, parent_id.0
                ));
            }
        } else {
            contents.push_str("  Parent: (root)\n");
        }

        // Latest stats snapshot.
        if let Some((t, stats)) = node.stats_history.last() {
            contents.push_str(&format!("  Latest stats ({:.1}s):\n", t));
            contents.push_str(&format!("    Count: {}\n", stats.count));
            contents.push_str(&format!("    Avg Speed: {:.1}\n", stats.avg_speed));
            contents.push_str(&format!("    Avg Size: {:.1}\n", stats.avg_size));
            contents.push_str(&format!(
                "    Avg Metabolism: {:.1}\n",
                stats.avg_metabolism
            ));
            contents.push_str(&format!(
                "    Avg Thermal Pref: {:.0}C\n",
                stats.avg_thermal_pref
            ));
            contents.push_str(&format!("    Dominant Diet: {}\n", stats.dominant_diet));
        }
        contents.push('\n');
    }

    contents.push_str("=== End Genealogy Report ===\n");

    if let Err(e) = fs::create_dir_all(&dir) {
        bevy::log::error!("write_genealogy_log: failed to create logs dir {dir}: {e}");
        return;
    }
    let path = format!("{dir}/genealogy_{:.0}.txt", elapsed);
    match fs::write(&path, contents) {
        Ok(_) => bevy::log::info!("write_genealogy_log: wrote genealogy report to {path}"),
        Err(e) => bevy::log::error!("write_genealogy_log: write failed: {e}"),
    }
}

/// Copy the current `performance.csv` to a timestamped export file with a
/// metadata header so you can share it for analysis.
fn format_export_timestamp() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let secs_per_day = 86_400u64;
    let days_since_epoch = now / secs_per_day;
    let sec_of_day = now % secs_per_day;
    let hour = sec_of_day / 3_600;
    let minute = (sec_of_day % 3_600) / 60;
    let second = sec_of_day % 60;
    let year = 1970 + days_since_epoch / 365;
    let day_of_year = days_since_epoch % 365;
    let month = (day_of_year / 30).clamp(1, 12);
    let day = (day_of_year % 30).clamp(1, 28);
    format!("{year:04}-{month:02}-{day:02}_{hour:02}-{minute:02}-{second:02}")
}

pub fn export_performance_metrics(
    settings: &Settings,
    start_time: std::time::Instant,
) -> Option<String> {
    if let Err(e) = fs::create_dir_all("exports") {
        error!("performance export: failed to create exports dir: {e}");
        return None;
    }
    let path = format!("exports/performance_{}.csv", format_export_timestamp());
    let contents = match fs::read_to_string(PERFORMANCE_LOG_PATH) {
        Ok(c) => c,
        Err(e) => {
            error!("performance export: failed to read {PERFORMANCE_LOG_PATH}: {e}");
            return None;
        }
    };
    let runtime = start_time.elapsed();
    let header = format!(
        "# EvolutionSim performance export\n# seed: {}\n# world: {}x{} tiles, {}x{} units\n# target_ups: {}\n# wall_runtime_s: {:.1}\n# save_version: {}\n",
        settings.simulation.seed,
        settings.simulation.world_tiles_width,
        settings.simulation.world_tiles_height,
        settings.simulation.world_width,
        settings.simulation.world_height,
        settings.simulation.target_ups,
        runtime.as_secs_f32(),
        SAVE_VERSION
    );
    match fs::write(&path, format!("{header}{contents}")) {
        Ok(_) => {
            info!("performance export: wrote {path}");
            Some(path)
        }
        Err(e) => {
            error!("performance export: failed to write {path}: {e}");
            None
        }
    }
}

fn handle_performance_export(
    mut lines: ResMut<crate::charts::PerformanceLines>,
    settings: Res<Settings>,
    start_time: Res<crate::ui::AppStartTime>,
) {
    if !lines.export_requested {
        return;
    }
    lines.export_requested = false;
    export_performance_metrics(&settings, start_time.0);
}

/// Install a global panic hook that copies the most recent autosave to an
/// emergency file and writes `logs/crash.txt` with the panic message and a
/// backtrace. This is best-effort: we cannot safely serialize the world
/// during a panic, so the next best thing is preserving the last rotating
/// autosave slot.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Write logs/crash.txt with the panic message + backtrace so the next
        // launch can report what happened.
        let crash_dir = std::path::Path::new("logs");
        let _ = fs::create_dir_all(crash_dir);
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("<unknown>");
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".to_string());
        let backtrace = std::backtrace::Backtrace::force_capture();
        let body = format!(
            "EvolutionSim panic\nlocation: {location}\nmessage: {payload}\n\n{backtrace}\n"
        );
        if let Err(e) = fs::write(crash_dir.join("crash.txt"), body) {
            eprintln!("panic hook: failed to write logs/crash.txt: {e}");
        }

        let dir = AUTOSAVE_DIR_GLOBAL
            .get()
            .map(String::as_str)
            .unwrap_or(AUTOSAVE_DIR);
        let slots = AUTOSAVE_SLOT_COUNT.load(Ordering::Relaxed).max(1);
        let mut latest: Option<(std::path::PathBuf, std::time::SystemTime)> = None;
        for i in 0..slots {
            let path = std::path::Path::new(dir)
                .join(format!("{AUTOSAVE_PREFIX}-{i}.{AUTOSAVE_EXTENSION}"));
            if let Ok(meta) = fs::metadata(&path)
                && let Ok(modified) = meta.modified()
                && latest.as_ref().map(|(_, t)| modified > *t).unwrap_or(true)
            {
                latest = Some((path, modified));
            }
        }
        if let Some((src, _)) = latest {
            if let Err(e) = fs::copy(&src, EMERGENCY_SAVE_PATH) {
                eprintln!("panic hook: failed to copy {src:?} to {EMERGENCY_SAVE_PATH}: {e}");
            } else {
                eprintln!(
                    "panic hook: emergency save copied from {src:?} to {EMERGENCY_SAVE_PATH}"
                );
            }
        }
        default_hook(info);
    }));
}

/// Path of the crash log written by the panic hook.
pub const CRASH_LOG_PATH: &str = "logs/crash.txt";

/// Details of a crash from the previous session, populated at startup when
/// `logs/crash.txt` exists. Shown once as a dialog on the main menu.
#[derive(Resource, Default)]
pub struct CrashReport {
    /// First line(s) of the crash message, or `None` if no crash was recorded.
    pub message: Option<String>,
}

/// Detect a `logs/crash.txt` left by the panic hook. Returns the panic
/// location + message if present.
pub fn check_crash_log() -> Option<String> {
    let text = fs::read_to_string(CRASH_LOG_PATH).ok()?;
    // Keep just the "location: ... / message: ..." lines for display.
    let mut summary = String::new();
    for line in text.lines() {
        if line.starts_with("location:") || line.starts_with("message:") {
            if !summary.is_empty() {
                summary.push('\n');
            }
            summary.push_str(line.trim());
        }
    }
    if summary.is_empty() {
        Some(text)
    } else {
        Some(summary)
    }
}

/// Dismiss the crash report dialog — deletes the crash log so it is not
/// shown again on the next launch.
pub fn dismiss_crash_log() {
    let _ = fs::remove_file(CRASH_LOG_PATH);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::RngExt;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn save_data_roundtrips_through_ron_with_rng() {
        // Verify the on-disk format preserves the SimRng state.
        let mut rng = crate::sim::SimRng(ChaCha8Rng::seed_from_u64(12345));
        rng.0.random::<u64>(); // advance the RNG

        let data = SaveData {
            version: SAVE_VERSION,
            rng: rng.clone(),
            stats: SimStats::default(),
            creatures: vec![],
            plants: vec![],
            stems: vec![],
            food_buds: vec![],
            microbes: vec![],
            spores: vec![],
            world: None,
            analytics: AnalyticsData::default(),
            performance_metrics: PerformanceMetrics::default(),
            brain_level_unlock: BrainLevelUnlock::default_progression(),
            innovation_tracker: InnovationTracker::default(),
            neat_speciation: NeatSpeciation::default(),
            microbe_respawn_timer: 0.0,
            supplemental_founding: None,
            jointed: false,
            real_energy: default(),
            living_microbes: LivingMicrobes::default(),
            currents: Currents::default(),
            carcasses: default(),
        };

        let text = ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default()).unwrap();
        let mut loaded: SaveData = ron::from_str(&text).unwrap();

        assert_eq!(loaded.version, SAVE_VERSION);
        let from_loaded = loaded.rng.0.random::<u64>();
        let from_original = rng.0.random::<u64>();
        assert_eq!(
            from_loaded, from_original,
            "Loaded RNG should resume from the same state"
        );
    }

    #[test]
    fn spores_roundtrip_through_ron() {
        let data = SaveData {
            version: SAVE_VERSION,
            rng: crate::sim::SimRng(ChaCha8Rng::seed_from_u64(0)),
            stats: SimStats::default(),
            creatures: vec![],
            plants: vec![],
            stems: vec![],
            food_buds: vec![],
            microbes: vec![],
            spores: vec![SporeRecord {
                species: PlantSpecies::Kelp,
                x: 12.0,
                y: -3.5,
                vx: 1.5,
                vy: -0.25,
                genome_bytes: vec![1, 2, 3, 4],
                age: 2.5,
                energy: 17.0,
                drift_speed: 8.0,
                lifetime: 3.4,
            }],
            world: None,
            analytics: AnalyticsData::default(),
            performance_metrics: PerformanceMetrics::default(),
            brain_level_unlock: BrainLevelUnlock::default_progression(),
            innovation_tracker: InnovationTracker::default(),
            neat_speciation: NeatSpeciation::default(),
            microbe_respawn_timer: 0.0,
            supplemental_founding: None,
            jointed: false,
            real_energy: default(),
            living_microbes: LivingMicrobes::default(),
            currents: Currents::default(),
            carcasses: default(),
        };

        let text = ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default()).unwrap();
        let loaded: SaveData = ron::from_str(&text).unwrap();

        assert_eq!(loaded.spores.len(), 1);
        let spore = &loaded.spores[0];
        assert_eq!(spore.species, PlantSpecies::Kelp);
        assert_eq!(spore.genome_bytes, vec![1, 2, 3, 4]);
        assert_eq!(spore.age, 2.5);
        assert_eq!(spore.energy, 17.0);
        assert_eq!(spore.lifetime, 3.4);
        assert_eq!(spore.vx, 1.5);
        assert_eq!(spore.vy, -0.25);
    }

    #[test]
    fn performance_metrics_roundtrips_through_ron() {
        let mut metrics = PerformanceMetrics::default();
        metrics.ups.push(1.0, 60.0);
        metrics.frame_time_ms.push(1.0, 16.5);
        metrics.creatures.push(1.0, 42.0);
        metrics.neat_species_count.push(1.0, 5.0);

        let data = SaveData {
            version: SAVE_VERSION,
            rng: crate::sim::SimRng(ChaCha8Rng::seed_from_u64(0)),
            stats: SimStats::default(),
            creatures: vec![],
            plants: vec![],
            stems: vec![],
            food_buds: vec![],
            microbes: vec![],
            spores: vec![],
            world: None,
            analytics: AnalyticsData::default(),
            performance_metrics: metrics.clone(),
            brain_level_unlock: BrainLevelUnlock::default_progression(),
            innovation_tracker: InnovationTracker::default(),
            neat_speciation: NeatSpeciation::default(),
            microbe_respawn_timer: 0.0,
            supplemental_founding: None,
            jointed: false,
            real_energy: default(),
            living_microbes: LivingMicrobes::default(),
            currents: Currents::default(),
            carcasses: default(),
        };

        let text = ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default()).unwrap();
        let loaded: SaveData = ron::from_str(&text).unwrap();

        assert_eq!(
            loaded.performance_metrics.ups.points, metrics.ups.points,
            "UPS time series should survive round-trip"
        );
        assert_eq!(
            loaded.performance_metrics.frame_time_ms.points, metrics.frame_time_ms.points,
            "frame time series should survive round-trip"
        );
        assert_eq!(
            loaded.performance_metrics.creatures.points, metrics.creatures.points,
            "creatures time series should survive round-trip"
        );
        assert_eq!(
            loaded.performance_metrics.neat_species_count.points, metrics.neat_species_count.points,
            "NEAT species count time series should survive round-trip"
        );
    }

    #[test]
    fn verify_save_version_accepts_matching_and_older_rejects_newer() {
        let mut log = SimLog::default();
        let make_data = |version: u32| SaveData {
            version,
            rng: crate::sim::SimRng(ChaCha8Rng::seed_from_u64(0)),
            stats: SimStats::default(),
            creatures: vec![],
            plants: vec![],
            stems: vec![],
            food_buds: vec![],
            microbes: vec![],
            spores: vec![],
            world: None,
            analytics: AnalyticsData::default(),
            performance_metrics: PerformanceMetrics::default(),
            brain_level_unlock: BrainLevelUnlock::default_progression(),
            innovation_tracker: InnovationTracker::default(),
            neat_speciation: NeatSpeciation::default(),
            microbe_respawn_timer: 0.0,
            supplemental_founding: None,
            jointed: false,
            real_energy: default(),
            living_microbes: LivingMicrobes::default(),
            currents: Currents::default(),
            carcasses: default(),
        };

        assert!(verify_save_version(&make_data(SAVE_VERSION), &mut log, 0.0));
        assert!(log.entries.is_empty());

        assert!(verify_save_version(
            &make_data(SAVE_VERSION - 1),
            &mut log,
            0.0
        ));
        assert!(
            log.entries.iter().any(|e| e.contains("older")),
            "older save should produce a warning in the log"
        );
        log.entries.clear();

        assert!(!verify_save_version(
            &make_data(SAVE_VERSION + 1),
            &mut log,
            0.0
        ));
        assert!(
            log.entries.iter().any(|e| e.contains("newer")),
            "newer save should produce an error in the log"
        );
    }

    #[test]
    fn creature_brain_roundtrips_through_ron() {
        use crate::neat::{InnovationTracker, NeatGenome};
        use crate::neural::{Brain, BrainSize};

        // Fixed brain (Level 2 size class).
        let mut fixed = Brain::from_seed(123);
        fixed.size = BrainSize::Large;
        let fixed_record = CreatureRecord {
            lineage: Lineage::default(),
            species: None,
            genome: vec![0u8; 128],
            x: 0.0,
            y: 0.0,
            vx: 1.5,
            vy: -2.5,
            energy: 50.0,
            energy_max: 100.0,
            age: 10.0,
            juvenile_elapsed: 4.0,
            health: 80.0,
            health_max: 100.0,
            diet_spec: 0.0,
            diet_dominant: None,
            brain: Some(crate::components::CreatureBrain::Fixed(Box::new(
                fixed.clone(),
            ))),
            memory: Vec::new(),
            pose: None,
        };
        let text =
            ron::ser::to_string_pretty(&fixed_record, ron::ser::PrettyConfig::default()).unwrap();
        let loaded: CreatureRecord = ron::from_str(&text).unwrap();
        assert_eq!(loaded.vx, 1.5);
        assert_eq!(loaded.vy, -2.5);
        assert_eq!(loaded.juvenile_elapsed, 4.0);
        assert!(loaded.brain.is_some());
        let inputs = [0.5f32; crate::neural::N_INPUTS];
        match loaded.brain.unwrap() {
            crate::components::CreatureBrain::Fixed(mut b) => {
                assert_eq!(b.size, BrainSize::Large);
                assert_eq!(b.forward(&inputs), fixed.forward(&inputs));
            }
            _ => panic!("expected fixed brain"),
        }

        // NEAT brain.
        let mut tracker = InnovationTracker::new();
        let neat = NeatGenome::from_brain_pruned(&fixed, 8, &mut tracker);
        let neat_record = CreatureRecord {
            lineage: Lineage::default(),
            species: None,
            genome: vec![0u8; 128],
            x: 0.0,
            y: 0.0,
            vx: 1.5,
            vy: -2.5,
            energy: 50.0,
            energy_max: 100.0,
            age: 10.0,
            juvenile_elapsed: 4.0,
            health: 80.0,
            health_max: 100.0,
            diet_spec: 0.0,
            diet_dominant: None,
            brain: Some(crate::components::CreatureBrain::Neat(Box::new(
                neat.clone(),
            ))),
            memory: Vec::new(),
            pose: None,
        };
        let text =
            ron::ser::to_string_pretty(&neat_record, ron::ser::PrettyConfig::default()).unwrap();
        let loaded: CreatureRecord = ron::from_str(&text).unwrap();
        assert!(loaded.brain.is_some());
        match loaded.brain.unwrap() {
            crate::components::CreatureBrain::Neat(g) => {
                assert_eq!(g.node_count(), neat.node_count());
                assert_eq!(g.connection_count(), neat.connection_count());
            }
            _ => panic!("expected neat brain"),
        }
    }

    #[test]
    fn prepared_snapshot_survives_file_change_and_rejects_bad_terrain() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("bay.ron");
        let file = path.to_str().unwrap();
        let mut data = minimal_fixture_data();
        let grid = WorldGrid::new(12, 13);
        data.world = Some(WorldRecord {
            width: 12,
            height: 13,
            layout: Some((4242, 240., 260.)),
            tiles: grid.export_tiles().2.to_vec(),
            young: None,
            plankton: None,
        });
        let mut pending = PendingLoad::default();
        let write = |data: &SaveData| {
            replace_snapshot(&path, |f| {
                f.write_all(ron::to_string(data).unwrap().as_bytes())
            })
            .unwrap()
        };
        write(&data);
        assert!(pending.prepare(file));
        data.world.as_mut().unwrap().tiles.pop();
        write(&data);
        let snapshot = pending.prepared.take().unwrap();
        assert_eq!(snapshot.world.as_ref().unwrap().tiles.len(), 156);
        assert!(!pending.prepare(file));
        assert!(pending.path.is_none());
        data.version = SAVE_VERSION + 1;
        write(&data);
        assert!(read_snapshot(file).err().unwrap().contains("newer"));
    }

    #[test]
    fn interrupted_write_preserves_previous_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("tank.ron");
        replace_snapshot(&p, |f| f.write_all(b"original")).unwrap();
        assert!(
            replace_snapshot(&p, |f| {
                f.write_all(b"incomplete")?;
                Err(std::io::Error::other("disk full"))
            })
            .is_err()
        );
        assert_eq!(fs::read(&p).unwrap(), b"original");
        replace_snapshot(&p, |f| f.write_all(b"replacement")).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"replacement");
        let mut pending = PendingLoad::default();
        assert!(!pending.prepare(p.to_str().unwrap()));
        assert!(pending.path.is_none() && pending.message.is_some());
    }
    #[test]
    fn autosave_path_uses_correct_format() {
        assert_eq!(autosave_path(0), "saves/autosave-0.ron");
        assert_eq!(autosave_path(2), "saves/autosave-2.ron");
    }

    #[test]
    fn autosave_slot_rotates_within_slot_count() {
        let mut slot = AutosaveSlot::default();
        let slots = 3;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..slots * 2 {
            seen.insert(slot.index);
            slot.index = (slot.index + 1) % slots;
        }
        assert_eq!(seen.len(), slots);
        assert_eq!(slot.index, 0);
    }

    #[test]
    fn panic_hook_copies_latest_autosave_to_emergency_path() {
        let dir = tempfile::tempdir().unwrap();
        let autosave_dir = dir.path().to_str().unwrap();
        let emergency_path = dir.path().join("emergency-save.ron");

        // Write two autosave slots with a delay so modified times differ.
        let slot0 = dir.path().join("autosave-0.ron");
        let slot1 = dir.path().join("autosave-1.ron");
        fs::write(&slot0, "slot0").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&slot1, "slot1").unwrap();

        // Use the panic hook logic directly: find the latest slot and copy it.
        let slots = 3;
        let mut latest: Option<(std::path::PathBuf, std::time::SystemTime)> = None;
        for i in 0..slots {
            let path = std::path::Path::new(autosave_dir).join(format!("autosave-{i}.ron"));
            if let Ok(meta) = fs::metadata(&path)
                && let Ok(modified) = meta.modified()
                && latest.as_ref().map(|(_, t)| modified > *t).unwrap_or(true)
            {
                latest = Some((path, modified));
            }
        }
        let src = latest.map(|(p, _)| p).expect("latest slot found");
        fs::copy(&src, &emergency_path).unwrap();

        assert_eq!(fs::read_to_string(&emergency_path).unwrap(), "slot1");
    }

    /// Current-format fixture generator. Preserve the committed v9 fixture as a
    /// permanent migration test.
    /// Regenerate with `WRITE_SAVE_FIXTURE=1 cargo test write_save_fixture`.
    fn minimal_fixture_data() -> SaveData {
        let mut rng = crate::sim::SimRng(ChaCha8Rng::seed_from_u64(0xF12A_0007));
        let _ = rng.0.random::<u64>(); // advance so the fixture isn't all-zero

        let genome = crate::genome::Genome::from_rng(&mut rng.0);
        let mut analytics = AnalyticsData::default();
        let creature = CreatureRecord {
            lineage: analytics.families.imported(),
            species: Some(crate::genome::SpeciesId::from_genome(&genome)),
            genome: genome.to_bytes(),
            x: 100.0,
            y: 50.0,
            vx: 0.5,
            vy: -0.25,
            energy: 120.0,
            energy_max: 200.0,
            age: 42.5,
            juvenile_elapsed: 0.0,
            health: 80.0,
            health_max: 100.0,
            diet_spec: 0.3,
            diet_dominant: Some(0),
            brain: None,
            memory: vec![],
            pose: None,
        };

        let plant = PlantRecord {
            species: crate::components::PlantSpecies::Kelp,
            x: -40.0,
            y: -60.0,
            genome_bytes: vec![0u8; 40],
            growth_age: 10.0,
            growth_max_depth: 6,
            growth_current_depth: 3,
            growth_max_stems: 8,
            growth_multiplier: 1.0,
            growth_stem_count: 3,
            bud_timer_elapsed: 0.5,
            bud_timer_next_interval: 4.0,
            bud_timer_min_interval: 2.0,
            bud_timer_max_interval: 8.0,
            bud_timer_max_active_buds: 3,
            skeleton_grown_nodes: 3,
            skeleton: None,
            base_angle: 0.0,
            branch_angle_noise: 0.0,
            z_offset: 0.0,
        };

        let stem = StemRecord {
            plant_index: 0,
            x: -40.0,
            y: -50.0,
            length: 12.0,
            angle: std::f32::consts::FRAC_PI_2,
            depth: 1,
            color: [0.2, 0.7, 0.3],
            tip_color: None,
            thickness: 0.8,
            node_index: 1,
            growth: Some(0.4),
        };

        let bud = FoodBudRecord {
            x: 30.0,
            y: -20.0,
            remaining: 25.0,
            max_energy: 40.0,
            base_size: 4.0,
            is_meat: true,
            growth_rate: 0.0,
            color: [0.7, 0.3, 0.25],
            plant_index: None,
            attached_node: None,
            offset_along: 0.0,
            has_cluster: false,
            inedible: false,
        };

        let microbe = MicrobeRecord {
            x: 10.0,
            y: 15.0,
            vx: 0.0,
            vy: 0.0,
            energy: 30.0,
            microbe_type: MicrobeType::Nutrient,
            cell: None,
            body: None,
            plant: None,
        };

        let spore = SporeRecord {
            species: crate::components::PlantSpecies::Kelp,
            x: 5.0,
            y: 5.0,
            vx: 1.0,
            vy: 0.5,
            genome_bytes: vec![0u8; 40],
            age: 0.0,
            energy: 8.0,
            drift_speed: 2.0,
            lifetime: 30.0,
        };

        SaveData {
            version: SAVE_VERSION,
            rng,
            stats: SimStats::default(),
            creatures: vec![creature],
            plants: vec![plant],
            stems: vec![stem],
            food_buds: vec![bud],
            microbes: vec![microbe],
            spores: vec![spore],
            world: None,
            analytics,
            performance_metrics: PerformanceMetrics::default(),
            brain_level_unlock: BrainLevelUnlock::default_progression(),
            innovation_tracker: InnovationTracker::default(),
            neat_speciation: NeatSpeciation::default(),
            microbe_respawn_timer: 0.0,
            supplemental_founding: None,
            jointed: false,
            real_energy: default(),
            living_microbes: LivingMicrobes::default(),
            currents: Currents::default(),
            carcasses: default(),
        }
    }

    /// Writes the fixture save to `tests/fixtures/`. Run explicitly:
    /// `WRITE_SAVE_FIXTURE=1 cargo test write_save_fixture`
    #[test]
    fn write_save_fixture() {
        if std::env::var("WRITE_SAVE_FIXTURE").is_err() {
            return;
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/save_v10_minimal.ron"
        );
        std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
        let text =
            ron::ser::to_string_pretty(&minimal_fixture_data(), ron::ser::PrettyConfig::default())
                .unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn inedible_bud_flag_roundtrips_through_restore() {
        let restore_world = || {
            let mut world = World::new();
            world.insert_resource(FoodTextures {
                plant: Handle::<Image>::default(),
                meat: Handle::<Image>::default(),
                meat_decay: core::array::from_fn(|_| Handle::<Image>::default()),
                spore: Handle::<Image>::default(),
            });
            world.insert_resource(crate::components::CreatureTextures {
                body: Handle::<Image>::default(),
                segment: Handle::<Image>::default(),
                tail: Handle::<Image>::default(),
                fin: Handle::<Image>::default(),
                microbe: Handle::<Image>::default(),
                microbe_phototroph: Handle::<Image>::default(),
                microbe_chemotroph: Handle::<Image>::default(),
            });
            world.init_resource::<crate::state::PerformanceMetrics>();
            world
        };

        // A decorative leaf keeps its marker after both directions of the
        // save path.
        let mut data = minimal_fixture_data();
        data.food_buds[0].inedible = true;
        let mut world = restore_world();
        load_world(&mut world, data);
        let (marked, remaining) = world
            .query::<(&FoodBud, Option<&Inedible>)>()
            .single(&world)
            .map(|(bud, inedible)| (inedible.is_some(), bud.remaining))
            .unwrap();
        assert!(marked, "restored decorative leaf must stay inedible");
        assert_eq!(remaining, 25.0, "energy is restored unchanged");

        // Records without the flag (older saves) restore as edible.
        let data = minimal_fixture_data();
        let mut world = restore_world();
        load_world(&mut world, data);
        let marked = world
            .query::<(&FoodBud, Option<&Inedible>)>()
            .single(&world)
            .map(|(_, inedible)| inedible.is_some())
            .unwrap();
        assert!(!marked, "records without the flag restore as edible");
    }

    /// Run the capture used by manual saves and autosaves.
    fn capture_for_disk(
        settings: Res<Settings>,
        (rng, respawn, supplemental, jointed, real_energy, living, currents): (
            Res<crate::sim::SimRng>,
            Res<MicrobeRespawnTimer>,
            Option<Res<SupplementalFounding>>,
            Option<Res<JointedWorld>>,
            Option<Res<RealEnergy>>,
            Option<Res<LivingMicrobes>>,
            Option<Res<Currents>>,
        ),
        stats: Res<SimStats>,
        analytics: Res<AnalyticsData>,
        metrics: Res<PerformanceMetrics>,
        unlock: Res<BrainLevelUnlock>,
        innovations: Res<InnovationTracker>,
        speciation: Res<NeatSpeciation>,
        grid: Res<WorldGrid>,
        creatures: Query<
            (
                &CreatureGenome,
                &Position,
                &Velocity,
                &Energy,
                &Age,
                &JuvenileState,
                &Health,
                &DietaryLock,
                &CreatureBrain,
                &CreatureMemory,
                &Lineage,
                &crate::genome::SpeciesId,
                Option<&JointedBody>,
            ),
            With<Creature>,
        >,
        plants: Query<
            (
                Entity,
                &PlantSpecies,
                &Position,
                &crate::components::PlantGenome,
                &PlantGrowth,
                &BudTimer,
                Option<&StemSkeleton>,
                Option<&PlantOrientation>,
            ),
            With<Plant>,
        >,
        stems: Query<(&StemSegment, &Position, &StemColor, Option<&StemGrowth>)>,
        buds: Query<(
            &FoodBud,
            &Position,
            Option<&Sprite>,
            Option<&FoodCluster>,
            Option<&Inedible>,
        )>,
        microbes: Query<
            (
                &Position,
                &Velocity,
                &Energy,
                &MicrobeType,
                Option<(&Cell, &BodyGenes)>,
            ),
            With<Microbe>,
        >,
        spores: Query<(&Spore, &SporeDispersal, &PlantSpecies, &Position, &Velocity)>,
        remains: Query<Remains>,
    ) -> SaveData {
        build_save_data(
            &settings,
            &rng,
            &respawn,
            supplemental.as_deref(),
            jointed.is_some_and(|r| r.0),
            real_energy.as_deref().copied().unwrap_or_default(),
            living.as_deref(),
            currents.as_deref(),
            &stats,
            &analytics,
            &metrics,
            &unlock,
            &innovations,
            &speciation,
            &grid,
            &creatures,
            &plants,
            &stems,
            &buds,
            &microbes,
            &spores,
            &remains,
        )
    }

    /// World with the resources needed by every restore path.
    fn bare_world() -> World {
        let mut world = World::new();
        world.insert_resource(Settings::default());
        world.insert_resource(FoodTextures {
            plant: default(),
            meat: default(),
            meat_decay: core::array::from_fn(|_| default()),
            spore: default(),
        });
        world.insert_resource(crate::components::CreatureTextures {
            body: default(),
            segment: default(),
            tail: default(),
            fin: default(),
            microbe: default(),
            microbe_phototroph: default(),
            microbe_chemotroph: default(),
        });
        world.insert_resource(SimSpeed(1.0));
        world.init_resource::<PerformanceMetrics>();
        world.init_resource::<SimStats>();
        world.init_resource::<SimLog>();
        world.init_resource::<PendingLoad>();
        world.init_resource::<LoadedFromSave>();
        world.init_resource::<Paused>();
        world.init_resource::<ButtonInput<KeyCode>>();
        world
    }

    /// ECO-10C: a microbe charged enough to found, but not yet placed, must
    /// survive the disk capture and both restore paths with the RNG untouched.
    #[test]
    fn pending_founding_source_survives_disk_and_both_restores() {
        use bevy::ecs::system::RunSystemOnce;

        let mut data = minimal_fixture_data();
        let cfg = Settings::default().simulation;
        let mut grid = WorldGrid::new(cfg.world_tiles_width, cfg.world_tiles_height);
        grid.tile_mut(20, 60).nutrients = 0.625;
        data.world = Some(WorldRecord {
            width: grid.width,
            height: grid.height,
            layout: Some((cfg.seed, cfg.world_width, cfg.world_height)),
            tiles: grid.export_tiles().2.to_vec(),
            young: None,
            plankton: None,
        });
        let source = |x, energy, microbe_type| MicrobeRecord {
            x,
            y: 12.5,
            vx: 0.25,
            vy: -0.75,
            energy,
            microbe_type,
            cell: None,
            body: None,
            plant: None,
        };
        data.microbes = vec![
            source(-300.25, 35.5, MicrobeType::Nutrient),
            source(300.25, 59.5, MicrobeType::Photosynthetic),
        ];
        let microbes = ron::to_string(&data.microbes).unwrap();
        let rng = ron::to_string(&data.rng).unwrap();
        let mut world = bare_world();
        load_world(&mut world, data);

        let captured = world.run_system_once(capture_for_disk).unwrap();
        assert_eq!(ron::to_string(&captured.microbes).unwrap(), microbes);
        assert_eq!(ron::to_string(&captured.rng).unwrap(), rng);
        assert_eq!(
            ron::to_string(world.resource::<crate::sim::SimRng>()).unwrap(),
            rng,
            "saving must not draw"
        );

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pending.ron");
        fs::write(&path, ron::to_string(&captured).unwrap()).unwrap();
        for (name, restore) in [
            ("menu", load_on_enter as fn(&mut World)),
            ("in game", load_system_exclusive),
        ] {
            let mut world = bare_world();
            world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
            restore(&mut world);
            assert!(world.resource::<LoadedFromSave>().0, "{name}");
            let restored = save_world(&mut world);
            assert_eq!(
                ron::to_string(&restored.microbes).unwrap(),
                microbes,
                "{name}"
            );
            assert_eq!(ron::to_string(&restored.rng).unwrap(), rng, "{name}");
            let grid = world.resource::<WorldGrid>();
            assert_eq!(grid.tile(20, 60).nutrients, 0.625, "{name}");
        }
    }

    /// Every restore path, each reading the save from `PendingLoad`.
    /// `load_system` is unused by the game but must not fall behind.
    const RESTORE_PATHS: [(&str, fn(&mut World)); 3] = [
        ("menu", load_on_enter),
        ("in game", load_system_exclusive),
        ("system", |world| {
            use bevy::ecs::system::RunSystemOnce;
            world.init_resource::<AnalyticsData>();
            world.init_resource::<crate::sim::SimRng>();
            world.init_resource::<Assets<Mesh>>();
            world.init_resource::<Assets<ColorMaterial>>();
            world.run_system_once(load_system).unwrap();
        }),
    ];

    /// Restore `text` from disk through every path, over a different live
    /// timer, and check the timer that results.
    fn assert_restored_timer(text: &str, expected: f32) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("timer.ron");
        fs::write(&path, text).unwrap();
        for (name, restore) in RESTORE_PATHS {
            let mut world = bare_world();
            world.insert_resource(MicrobeRespawnTimer(5.25));
            world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
            restore(&mut world);
            assert!(world.resource::<LoadedFromSave>().0, "{name}");
            let timer = world.resource::<MicrobeRespawnTimer>().0;
            assert_eq!(timer.to_bits(), expected.to_bits(), "{name}: {timer}");
        }
    }

    /// Fixture with the default map, which the restore paths require.
    fn mapped_fixture_data(timer: f32) -> SaveData {
        let mut data = minimal_fixture_data();
        let cfg = Settings::default().simulation;
        let grid = WorldGrid::new(cfg.world_tiles_width, cfg.world_tiles_height);
        data.world = Some(WorldRecord {
            width: grid.width,
            height: grid.height,
            layout: Some((cfg.seed, cfg.world_width, cfg.world_height)),
            tiles: grid.export_tiles().2.to_vec(),
            young: None,
            plankton: None,
        });
        data.microbe_respawn_timer = timer;
        data
    }

    #[test]
    fn respawn_timer_survives_both_captures_and_every_restore() {
        use bevy::ecs::system::RunSystemOnce;
        // A fraction without a short decimal form, and a backlog above one.
        for timer in [100.0 * (0.5f32 / 60.0), 7.1] {
            let mut world = bare_world();
            load_world(&mut world, mapped_fixture_data(timer));
            let disk = world.run_system_once(capture_for_disk).unwrap();
            let memory = save_world(&mut world);
            for data in [disk, memory] {
                let pretty = ron::ser::PrettyConfig::default();
                assert_restored_timer(&ron::ser::to_string_pretty(&data, pretty).unwrap(), timer);
            }
        }
    }

    /// Restore `text` through every path, over an unrelated live experiment,
    /// and check the founding state that results.
    fn assert_restored_supplemental(text: &str, expected: Option<&SupplementalFounding>) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("supplemental.ron");
        fs::write(&path, text).unwrap();
        for (name, restore) in RESTORE_PATHS {
            let mut world = bare_world();
            world.init_resource::<MicrobeRespawnTimer>();
            world.insert_resource(SupplementalFounding::new(99));
            world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
            restore(&mut world);
            assert!(world.resource::<LoadedFromSave>().0, "{name}");
            assert_eq!(
                world.get_resource::<SupplementalFounding>(),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn supplemental_founding_survives_both_captures_and_every_restore() {
        use bevy::ecs::system::RunSystemOnce;
        let mut running = SupplementalFounding::new(42);
        running.tick = 5399;
        running.last_regular = Some(1800);
        // `None` covers the default game: a load must clear a live experiment.
        for expected in [Some(running), None] {
            let mut data = mapped_fixture_data(0.0);
            data.supplemental_founding = expected.clone();
            let mut world = bare_world();
            load_world(&mut world, data);
            let disk = world.run_system_once(capture_for_disk).unwrap();
            let memory = save_world(&mut world);
            for data in [disk, memory] {
                let pretty = ron::ser::PrettyConfig::default();
                let text = ron::ser::to_string_pretty(&data, pretty).unwrap();
                assert_restored_supplemental(&text, expected.as_ref());
            }
        }
    }

    #[test]
    fn plants_of_older_saves_do_not_all_die_on_loading() {
        for (version, kept) in [(10, false), (SAVE_VERSION, true)] {
            let mut data = mapped_fixture_data(0.0);
            data.version = version;
            data.plants[0].growth_age = 5000.0;
            migrate_save(&mut data);
            assert_eq!(data.plants[0].growth_age == 5000.0, kept);
            assert!(kept || data.plants[0].growth_age < 400.0);
        }
    }

    /// A plant keeps the shape it bent into, the branches it has, and how far
    /// each has grown.
    #[test]
    fn plants_keep_their_shape_through_both_captures_and_every_restore() {
        use crate::currents::Stand;
        use bevy::ecs::system::RunSystemOnce;
        type Stem = (usize, f32, f32, f32);
        fn shape(world: &mut World) -> (Vec<(f32, f32)>, Vec<bool>, Vec<Stem>, Stand) {
            // What the plant blocks of the water also has to come back.
            world.insert_resource(Currents::new(true));
            world.init_resource::<crate::state::SystemTimings>();
            world
                .run_system_once(crate::plants::stand_in_currents)
                .unwrap();
            let stand = world.resource_mut::<Currents>().stand().clone();
            assert_ne!(stand, Stand::default());
            let tree = world.query::<&StemSkeleton>().single(world).unwrap();
            let nodes = tree
                .nodes
                .iter()
                .map(|n| (n.local_angle, n.length))
                .collect();
            let blocked = tree.blocked_nodes.clone();
            let mapped = world.query::<&StemNodeEntities>().single(world).unwrap();
            let mapped = mapped.0.clone();
            let mut stems: Vec<Stem> = world
                .query::<(Entity, &StemSegment, &StemGrowth)>()
                .iter(world)
                .map(|(e, s, g)| {
                    assert_eq!(mapped[s.node_index], e);
                    (s.node_index, s.length, s.angle, g.progress)
                })
                .collect();
            stems.sort_by_key(|s| s.0);
            (nodes, blocked, stems, stand)
        }
        let mut world = bare_world();
        load_world(&mut world, mapped_fixture_data(0.0));
        for e in world
            .query_filtered::<Entity, With<StemSegment>>()
            .iter(&world)
            .collect::<Vec<_>>()
        {
            world.despawn(e);
        }
        let plant = world
            .query_filtered::<Entity, With<Plant>>()
            .single(&world)
            .unwrap();
        let mut tree = world.get::<StemSkeleton>(plant).unwrap().clone();
        for _ in 0..3 {
            let (parent, depth) = (1, tree.nodes[1].depth + 1);
            let child = tree.nodes.len();
            tree.nodes[parent].children.push(child);
            tree.nodes.push(StemNode {
                local_angle: 0.0,
                length: 0.0,
                thickness: 2.0,
                depth,
                parent: Some(parent),
                children: Vec::new(),
                is_tip: true,
            });
        }
        let count = tree.nodes.len();
        for (i, node) in tree.nodes.iter_mut().enumerate().skip(1) {
            node.local_angle = 0.1 * i as f32;
            node.length = 5.0 + i as f32;
        }
        tree.blocked_nodes = vec![false; count];
        tree.blocked_nodes[count - 1] = true;
        tree.grown_nodes = 2;
        // The last segment is not among the first two in breadth-first order.
        let mut mapped = vec![Entity::PLACEHOLDER; count];
        mapped[0] = plant;
        for (i, progress) in [(1, StemGrowth::MATURE), (count - 2, 0.375)] {
            mapped[i] = world
                .spawn((
                    StemSegment {
                        plant,
                        node_index: i,
                        angle: tree.nodes[i].local_angle,
                        length: tree.nodes[i].length,
                        depth: tree.nodes[i].depth,
                        thickness: 3.0,
                    },
                    StemGrowth { progress },
                    StemColor {
                        base: Color::WHITE,
                        tip: Color::WHITE,
                    },
                    Position(Vec2::ZERO),
                ))
                .id();
        }
        world
            .entity_mut(plant)
            .insert((tree, StemNodeEntities(mapped)));
        let before = shape(&mut world);
        let disk = world.run_system_once(capture_for_disk).unwrap();
        let memory = save_world(&mut world);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.ron");
        for data in [&disk, &memory] {
            fs::write(&path, ron::to_string(data).unwrap()).unwrap();
            for (name, restore) in RESTORE_PATHS {
                let mut world = bare_world();
                world.init_resource::<MicrobeRespawnTimer>();
                world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
                restore(&mut world);
                assert_eq!(shape(&mut world), before, "{name}");
            }
        }
    }

    /// Fruit that grew in this game is drawn as a mesh and has no sprite. It was
    /// once left out of every save.
    #[test]
    fn fruit_grown_in_play_survives_both_captures_and_every_restore() {
        use bevy::ecs::system::RunSystemOnce;
        fn fruit(world: &mut World) -> Vec<(f32, Option<usize>, bool)> {
            let mut all: Vec<_> = world
                .query::<&FoodBud>()
                .iter(world)
                .map(|b| (b.remaining, b.attached_node, b.plant.is_some()))
                .collect();
            all.sort_by(|a, b| a.partial_cmp(b).unwrap());
            all
        }
        let mut world = bare_world();
        load_world(&mut world, mapped_fixture_data(0.0));
        let plant = world
            .query_filtered::<Entity, With<Plant>>()
            .single(&world)
            .unwrap();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<ColorMaterial>>();
        let grow = move |mut commands: Commands,
                         mut meshes: ResMut<Assets<Mesh>>,
                         mut materials: ResMut<Assets<ColorMaterial>>| {
            let bud = FoodBud {
                remaining: 3.25,
                max_energy: 40.0,
                base_size: 6.0,
                is_meat: false,
                growth_rate: 0.1,
                plant: Some(plant),
                attached_node: Some(1),
                offset_along: 1.0,
            };
            crate::plants::spawn_bud(
                &mut commands,
                &mut meshes,
                &mut materials,
                bud,
                Vec2::ZERO,
                6.0,
                Color::WHITE,
                0.6,
            );
        };
        world.run_system_once(grow).unwrap();
        let before = fruit(&mut world);
        assert!(before.contains(&(3.25, Some(1), true)));
        let disk = world.run_system_once(capture_for_disk).unwrap();
        let memory = save_world(&mut world);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fruit.ron");
        for data in [&disk, &memory] {
            fs::write(&path, ron::to_string(data).unwrap()).unwrap();
            for (name, restore) in RESTORE_PATHS {
                let mut world = bare_world();
                world.init_resource::<MicrobeRespawnTimer>();
                world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
                restore(&mut world);
                assert_eq!(fruit(&mut world), before, "{name}");
            }
        }
    }

    #[test]
    fn jointed_worlds_survive_both_captures_and_every_restore() {
        use bevy::ecs::system::RunSystemOnce;
        let mut genome = Genome::from_rng(&mut StdRng::seed_from_u64(3));
        // Five links, two of them copies.
        genome.list_links();
        genome.links.extend([genome.links[0], genome.links[2]]);
        genome.links[1][6..].copy_from_slice(&[255, 100, 170, 200, 0, 90, 128, 220]);
        genome.cilia = Some(200);
        let mut world = bare_world();
        load_world(&mut world, mapped_fixture_data(0.0));
        world.insert_resource(JointedWorld(true));
        let energy = RealEnergy {
            on: true,
            warmth: true,
            barred: 0.75,
        };
        world.insert_resource(energy);
        let mut body = JointedBody::new(&genome, 1.25);
        body.phase = 0.1 + 0.2;
        body.body.now.omega[..5].copy_from_slice(&[0.1, -1.0 / 3.0, 7e-9, 2.0, 0.3]);
        body.body.now.speed[0] = -0.7 / 3.0;
        body.body.work = 12.5;
        body.squeezed = 0.25;
        body.effort = 0.7 / 3.0;
        let animal = CreatureBundle::new(
            Vec2::ZERO,
            genome,
            &mut StdRng::seed_from_u64(4),
            None,
            50.0,
        );
        world.spawn((animal, body.clone()));
        let disk = world.run_system_once(capture_for_disk).unwrap();
        let memory = save_world(&mut world);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("jointed.ron");
        // An older save has neither field and loads as an ordinary world.
        for (data, old) in [(&disk, false), (&memory, false), (&memory, true)] {
            let mut text = ron::to_string(data).unwrap();
            if old {
                let rules = ",jointed:true,real_energy:(on:true,warmth:true,barred:0.75)";
                assert!(text.contains(rules));
                text = text.replace(rules, "");
                let start = text.find(",pose:Some(").unwrap();
                let end = start + text[start..].find("))").unwrap() + 2;
                text.replace_range(start..end, "");
            }
            fs::write(&path, text).unwrap();
            for (name, restore) in RESTORE_PATHS {
                let mut world = bare_world();
                world.init_resource::<MicrobeRespawnTimer>();
                world.insert_resource(JointedWorld(old));
                world.insert_resource(RealEnergy::new(old));
                world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
                restore(&mut world);
                assert!(world.resource::<LoadedFromSave>().0, "{name}");
                assert_eq!(
                    *world.resource::<JointedWorld>(),
                    JointedWorld(!old),
                    "{name}"
                );
                let expected = if old { default() } else { energy };
                assert_eq!(*world.resource::<RealEnergy>(), expected, "{name}");
                let bodies: Vec<_> = world
                    .query::<&JointedBody>()
                    .iter(&world)
                    .cloned()
                    .collect();
                assert_eq!(bodies.len(), usize::from(!old), "{name}");
                for restored in bodies {
                    assert_eq!(restored.pose(), body.pose(), "{name}");
                    assert_eq!((&restored.gait, restored.unit), (&body.gait, body.unit));
                }
            }
        }
    }

    /// A half-eaten body comes back in the same place, bend and state, once.
    #[test]
    fn carcasses_survive_both_captures_and_every_restore() {
        use crate::carcass::Carcass;
        use bevy::ecs::system::RunSystemOnce;
        let mut genome = Genome::from_rng(&mut StdRng::seed_from_u64(3));
        // Five links, two of them copies.
        genome.list_links();
        genome.links.extend([genome.links[0], genome.links[2]]);
        genome.links[1][6..].copy_from_slice(&[255, 100, 170, 200, 0, 90, 128, 220]);
        genome.cilia = Some(200);
        let mut world = bare_world();
        load_world(&mut world, mapped_fixture_data(0.0));
        world.insert_resource(JointedWorld(true));
        let mut body = JointedBody::new(&genome, 1.25);
        body.body.now.angles[..5].copy_from_slice(&[0.1, 0.9, -1.0 / 3.0, 0.4, 0.2]);
        let mut carcass = Carcass::new(&body, 20.0, 0.7);
        carcass.flesh[1] /= 3.0;
        // A food fall, larger than its genes say, and partly rotten.
        body.enlarge(4.0);
        (carcass.larger, carcass.rotted) = (4.0, 1.5);
        let span = body.span();
        world.spawn((
            carcass.food(9.0),
            carcass,
            CreaturePhenotype(genome.decode()),
            CreatureGenome(genome),
            Position(Vec2::new(12.5, -3.25)),
            body,
        ));
        let disk = world.run_system_once(capture_for_disk).unwrap();
        let memory = save_world(&mut world);
        assert_eq!(disk.carcasses.len(), 1);
        assert_eq!(disk.carcasses, memory.carcasses);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("carcass.ron");
        fs::write(&path, ron::to_string(&disk).unwrap()).unwrap();
        for (name, restore) in RESTORE_PATHS {
            let mut world = bare_world();
            world.init_resource::<MicrobeRespawnTimer>();
            world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
            restore(&mut world);
            let again: Vec<_> = world
                .query::<Remains>()
                .iter(&world)
                .map(CarcassRecord::new)
                .collect();
            assert_eq!(again, disk.carcasses, "{name}");
            let body = world.query::<&JointedBody>().single(&world).unwrap();
            assert_eq!(body.span(), span, "{name}");
            let food = world.query::<&FoodBud>().iter(&world).count();
            assert_eq!(food, disk.food_buds.len() + 1, "{name}");
        }
    }

    #[test]
    fn moving_water_survives_both_captures_and_every_restore() {
        use bevy::ecs::system::RunSystemOnce;
        let bits = |grid: &WorldGrid| -> Vec<[u32; 3]> {
            let tiles = grid.export_tiles().2.iter();
            tiles
                .map(|t| [t.temperature, t.oxygen, t.nutrients].map(f32::to_bits))
                .collect()
        };
        let mut world = bare_world();
        load_world(&mut world, mapped_fixture_data(0.0));
        let mut flow = Currents::new(true).with_tide(true);
        let mut grid = world.remove_resource::<WorldGrid>().unwrap();
        for x in 0..grid.width {
            for y in 0..grid.height {
                let tile = grid.tile_mut(x, y);
                *tile = crate::world::Tile::default_water(0.0);
                tile.temperature = 10.0 + x as f32 / 3.0;
            }
        }
        for _ in 0..100 {
            grid.flowing_step(1.0 / 60.0, &mut flow);
        }
        world.insert_resource(grid);
        world.insert_resource(flow);
        let disk = world.run_system_once(capture_for_disk).unwrap();
        let memory = save_world(&mut world);
        // What the ocean does next when it is never saved.
        let mut flow = world.remove_resource::<Currents>().unwrap();
        let mut grid = world.remove_resource::<WorldGrid>().unwrap();
        let saved = (flow.clone(), bits(&grid));
        for _ in 0..50 {
            grid.flowing_step(1.0 / 60.0, &mut flow);
        }
        assert_ne!(saved.0, flow);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("currents.ron");
        // An older save has no field and loads with still water.
        for (data, old) in [(&disk, false), (&memory, false), (&memory, true)] {
            let mut text = ron::to_string(data).unwrap();
            if old {
                let start = text.find(",currents:(").unwrap();
                let end = start + text[start..].find(')').unwrap() + 1;
                text.replace_range(start..end, "");
            }
            fs::write(&path, text).unwrap();
            for (name, restore) in RESTORE_PATHS {
                let mut world = bare_world();
                world.init_resource::<MicrobeRespawnTimer>();
                world.insert_resource(Currents::new(old));
                world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
                restore(&mut world);
                assert!(world.resource::<LoadedFromSave>().0, "{name}");
                let mut loaded = world.remove_resource::<Currents>().unwrap();
                if old {
                    assert_eq!(loaded, Currents::default(), "{name}");
                    continue;
                }
                let mut tiles = world.remove_resource::<WorldGrid>().unwrap();
                assert_eq!(
                    (&loaded, bits(&tiles)),
                    (&saved.0, saved.1.clone()),
                    "{name}"
                );
                for _ in 0..50 {
                    tiles.flowing_step(1.0 / 60.0, &mut loaded);
                }
                assert_eq!((&loaded, bits(&tiles)), (&flow, bits(&grid)), "{name}");
            }
        }
    }

    #[test]
    fn a_young_ocean_and_its_plankton_survive_both_captures_and_every_restore() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = bare_world();
        load_world(&mut world, mapped_fixture_data(0.0));
        let step = |grid: &mut WorldGrid| {
            for x in 20..80 {
                grid.tile_mut(x, 20).oxygen += 0.1;
            }
            grid.physics_step(1.0 / 60.0);
        };
        let state = |grid: &WorldGrid| {
            let tiles = grid.export_tiles().2.iter();
            let tiles: Vec<_> = tiles
                .map(|t| (t.oxygen.to_bits(), t.h2s.to_bits(), t.h2.to_bits()))
                .collect();
            let plankton = grid.plankton.as_ref().unwrap().living.clone();
            (grid.young.clone().unwrap(), plankton, tiles)
        };
        let mut grid = world.resource_mut::<WorldGrid>();
        grid.make_young();
        let mut plankton = crate::plankton::Plankton::barren(grid.width * grid.height);
        let wet = (0..grid.width * grid.height).find(|i| {
            let (x, y) = (i % grid.width, i / grid.width);
            y > 20 && grid.tile(x, y).kind.is_water()
        });
        plankton.living[wet.unwrap()] = [3.0, 0.7, 0.4];
        plankton.splits = true;
        grid.plankton = Some(plankton);
        (0..100).for_each(|_| step(&mut grid));
        assert!(grid.young.as_ref().unwrap().used.iron > 0.0);
        let now = state(&grid);
        let disk = world.run_system_once(capture_for_disk).unwrap();
        let memory = save_world(&mut world);
        let mut grid = world.resource_mut::<WorldGrid>();
        (0..100).for_each(|_| step(&mut grid));
        let later = state(&grid);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("young.ron");
        for data in [&disk, &memory] {
            fs::write(&path, ron::to_string(data).unwrap()).unwrap();
            // The unused system path does not restore the terrain.
            for (name, restore) in RESTORE_PATHS.into_iter().filter(|p| p.0 != "system") {
                let mut world = bare_world();
                world.init_resource::<MicrobeRespawnTimer>();
                world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
                restore(&mut world);
                let mut grid = world.resource_mut::<WorldGrid>();
                assert!(state(&grid) == now, "{name}");
                (0..100).for_each(|_| step(&mut grid));
                assert!(state(&grid) == later, "{name}");
            }
        }
    }

    #[test]
    fn living_microbes_survive_both_captures_and_every_restore() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = bare_world();
        load_world(&mut world, mapped_fixture_data(0.0));
        let mut rule = LivingMicrobes::new(true);
        rule.colonies = true;
        rule.engulfing = true;
        rule.chemistry = true;
        rule.jobs = true;
        rule.sizes = true;
        rule.clinging = true;
        rule.sinking = true;
        rule.blobs = true;
        rule.squeeze = true;
        rule.swallow = true;
        rule.forms = true;
        world.insert_resource(rule);
        world.insert_resource(crate::world::LightGrid::new(120, 120));
        world.init_resource::<Time>();
        let step = |world: &mut World| {
            world
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
            world
                .run_system_once(crate::microbes::attach_cells)
                .unwrap();
            world
                .run_system_once(crate::microbes::living_microbe_system)
                .unwrap();
            world
                .run_system_once(crate::microbes::engulf_system)
                .unwrap();
        };
        for _ in 0..30 {
            step(&mut world);
        }
        // Every cell is in the middle of a meal.
        for mut cell in world.query::<&mut Cell>().iter_mut(&mut world) {
            cell.busy = 0.25;
        }
        let record = |world: &mut World| {
            let mut cells: Vec<_> = world
                .query::<(
                    &Cell,
                    &Position,
                    &Velocity,
                    &Energy,
                    &MicrobeType,
                    &BodyGenes,
                )>()
                .iter(world)
                .map(|(c, p, v, e, kind, body)| {
                    let at = (p.0.to_array(), v.0.to_array());
                    let genes = (body.0.to_bytes(), body.1.bytes.clone());
                    (*c, at, e.current, *kind, genes)
                })
                .collect();
            cells.sort_by_key(|c| c.0.id);
            assert!(!cells.is_empty());
            let rule = world.resource::<LivingMicrobes>();
            ron::to_string(&(cells, rule)).unwrap()
        };
        let disk = world.run_system_once(capture_for_disk).unwrap();
        let memory = save_world(&mut world);
        let now = record(&mut world);
        for _ in 0..30 {
            step(&mut world);
        }
        let later = record(&mut world);
        assert_ne!(now, later);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cells.ron");
        for data in [&disk, &memory] {
            fs::write(&path, ron::to_string(data).unwrap()).unwrap();
            for (name, restore) in RESTORE_PATHS {
                let mut world = bare_world();
                world.init_resource::<MicrobeRespawnTimer>();
                world.insert_resource(crate::world::LightGrid::new(120, 120));
                world.init_resource::<Time>();
                world.resource_mut::<PendingLoad>().path = Some(path.to_str().unwrap().into());
                restore(&mut world);
                assert_eq!(record(&mut world), now, "{name}");
                // The unused system path does not restore the terrain.
                if name == "system" {
                    continue;
                }
                for _ in 0..30 {
                    step(&mut world);
                }
                assert_eq!(record(&mut world), later, "{name}");
            }
        }
        // An older save has neither field and loads with simple microbes.
        let mut old = ron::to_string(&memory).unwrap();
        while let Some(start) = old.find(",cell:Some(") {
            let end = start + old[start..].find("))").unwrap() + 2;
            old.replace_range(start..end, "");
        }
        let start = old.find(",living_microbes:(").unwrap();
        let end = start + old[start..].find("))").unwrap() + 2;
        old.replace_range(start..end, "");
        let old: SaveData = ron::from_str(&old).unwrap();
        assert!(!old.living_microbes.enabled);
        assert!(old.microbes.iter().all(|m| m.cell.is_none()));
    }

    #[test]
    fn save_without_valid_supplemental_founding_turns_the_rule_off() {
        for version in [9, SAVE_VERSION] {
            let mut data = mapped_fixture_data(0.0);
            data.version = version;
            let text = ron::to_string(&data).unwrap();
            let field = ",supplemental_founding:None";
            assert_eq!(text.matches(field).count(), 1);
            assert_restored_supplemental(&text.replace(field, ""), None);
        }
        let mut data = mapped_fixture_data(0.0);
        let mut damaged = SupplementalFounding::new(42);
        damaged.period_ticks = 0;
        data.supplemental_founding = Some(damaged);
        assert_restored_supplemental(&ron::to_string(&data).unwrap(), None);
    }

    #[test]
    fn save_without_respawn_timer_replaces_live_timer_with_zero() {
        for version in [9, SAVE_VERSION] {
            let mut data = mapped_fixture_data(0.625);
            data.version = version;
            let text = ron::to_string(&data).unwrap();
            let field = "microbe_respawn_timer:0.625";
            assert_eq!(text.matches(field).count(), 1);
            let old = text.replace(&format!(",{field}"), "");
            assert!(!old.contains("microbe_respawn_timer"));
            assert_restored_timer(&old, 0.0);
        }
    }

    #[test]
    fn invalid_respawn_timer_restarts_at_zero() {
        for timer in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.5] {
            assert_restored_timer(&ron::to_string(&mapped_fixture_data(timer)).unwrap(), 0.0);
        }
    }

    #[test]
    fn fixture_save_loads_into_bare_world() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/save_v9_minimal.ron"
        );
        let text = fs::read_to_string(path)
            .expect("restore the committed v9 fixture from version control");
        let mut data: SaveData = ron::from_str(&text)
            .expect("fixture save must deserialize at the current format version");
        let mut log = SimLog::default();
        assert!(verify_save_version(&data, &mut log, 0.0));
        migrate_save(&mut data);
        assert_eq!(data.version, SAVE_VERSION);
        let imported = data.creatures[0].lineage;
        assert_ne!(imported.id, 0);
        data.creatures[0].species = Some(crate::genome::SpeciesId(123456));
        let mut data: SaveData = ron::from_str(&ron::to_string(&data).unwrap()).unwrap();
        migrate_save(&mut data);
        assert_eq!(data.creatures[0].lineage, imported);

        let mut world = World::new();
        world.insert_resource(FoodTextures {
            plant: Handle::<Image>::default(),
            meat: Handle::<Image>::default(),
            meat_decay: core::array::from_fn(|_| Handle::<Image>::default()),
            spore: Handle::<Image>::default(),
        });
        world.insert_resource(crate::components::CreatureTextures {
            body: Handle::<Image>::default(),
            segment: Handle::<Image>::default(),
            tail: Handle::<Image>::default(),
            fin: Handle::<Image>::default(),
            microbe: Handle::<Image>::default(),
            microbe_phototroph: Handle::<Image>::default(),
            microbe_chemotroph: Handle::<Image>::default(),
        });
        world.init_resource::<crate::state::PerformanceMetrics>();
        world.insert_resource(MicrobeRespawnTimer(5.25));

        load_world(&mut world, data);
        assert_eq!(world.resource::<MicrobeRespawnTimer>().0, 0.0);
        let (lineage, species) = world
            .query::<(&Lineage, &crate::genome::SpeciesId)>()
            .single(&world)
            .unwrap();
        assert_eq!(*lineage, imported);
        assert_eq!(species.0, 123456);

        assert_eq!(
            world
                .query_filtered::<Entity, With<Creature>>()
                .iter(&world)
                .count(),
            1,
            "fixture creature should be restored"
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<Plant>>()
                .iter(&world)
                .count(),
            1,
            "fixture plant should be restored"
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<StemSegment>>()
                .iter(&world)
                .count(),
            1,
            "fixture stem segment should be restored"
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<FoodBud>>()
                .iter(&world)
                .count(),
            1,
            "fixture food bud should be restored"
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<Microbe>>()
                .iter(&world)
                .count(),
            1,
            "fixture microbe should be restored"
        );
        assert_eq!(
            world
                .query_filtered::<Entity, With<Spore>>()
                .iter(&world)
                .count(),
            1,
            "fixture spore should be restored"
        );
    }
}
