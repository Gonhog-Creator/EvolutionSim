use bevy::prelude::*;
use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::budget::Budget;
use crate::creature_ai::{NeuralOutputs, SensorArray, SteeringOutput};
use crate::genome::{BodyPlan, FoodType, Genome, Phenotype, derive_diet};
use crate::ledger::{Meter, Pool};
use crate::neat::NeatGenome;
use crate::neural::Brain;

/// Simulation-space position, separate from render Transform for determinism.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Position(pub Vec2);

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Velocity(pub Vec2);

#[derive(Component, Debug, Clone, Copy)]
pub struct Energy {
    pub current: f32,
    pub max: f32,
}

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Age(pub f32);

/// Wraps the 128-byte genome as a component.
#[derive(Component, Debug, Clone)]
pub struct CreatureGenome(pub Genome);

/// Cached decoded phenotype — recomputed after mutation.
#[derive(Component, Debug, Clone)]
pub struct CreaturePhenotype(pub Phenotype);

/// Decoded body plan — pseudo-segmented visual layout.
#[derive(Component, Debug, Clone)]
pub struct CreatureBodyPlan(pub BodyPlan);

/// Marker: visual segment children have been spawned for this creature.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct BodyPlanSpawned;

/// Marker: this child sprite is a tail that should oscillate with movement.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct TailSprite {
    /// Base x offset from the creature center, set at spawn time.
    pub base_x: f32,
}

/// Marker: this child sprite is a fin that should oscillate with movement.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct FinSprite {
    /// Base y offset from the creature center, set at spawn time.
    pub base_y: f32,
}

/// Neural network brain component. `Fixed` is the baseline Level 1/2 MLP
/// (`neural::Brain`); `Neat` is a fully evolvable NEAT genome (Level 3),
/// reached when a `Fixed`-brained parent "graduates" a child (see
/// `neat::BrainLevelUnlock` and `sim::reproduction_system`).
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub enum CreatureBrain {
    Fixed(Box<Brain>),
    Neat(Box<NeatGenome>),
}

impl CreatureBrain {
    /// Forward pass. Dispatches to whichever brain type this creature has.
    /// Returns a fixed-size array to avoid per-tick heap allocation for the
    /// common fixed-brain case (the old `Brain::forward` already returns an
    /// array).
    pub fn forward(
        &mut self,
        inputs: &[f32; crate::neural::N_INPUTS],
    ) -> [f32; crate::neural::N_OUTPUTS] {
        match self {
            CreatureBrain::Fixed(b) => b.forward(inputs),
            CreatureBrain::Neat(g) => g.forward(inputs),
        }
    }

    /// (neuron_count, connection_count, latch_neuron_count), used to scale
    /// metabolic cost by brain complexity — a NEAT genome that grows via
    /// mutation should cost more energy to run, the same way a bigger fixed
    /// brain would, and memory (`Latch`) neurons cost extra on top. Fixed
    /// brains use their active `size` counts so a Small brain costs less than
    /// an ExtraLarge one.
    pub fn metabolic_counts(&self) -> (usize, usize, usize) {
        match self {
            CreatureBrain::Fixed(b) => {
                let h1 = b.size.h1_count();
                let h2 = b.size.h2_count();
                (
                    h1 + h2,
                    h1 * crate::neural::N_INPUTS
                        + h2 * crate::neural::MAX_H1
                        + crate::neural::N_OUTPUTS * h2,
                    b.latch_neuron_count(),
                )
            }
            CreatureBrain::Neat(g) => g.metabolic_stats(),
        }
    }

    /// Size-class metabolic cost multiplier for fixed brains. NEAT brains are
    /// charged at a flat rate and do not use this multiplier.
    pub fn size_metabolic_multiplier(&self) -> f32 {
        match self {
            CreatureBrain::Fixed(b) => b.size.metabolic_multiplier(),
            CreatureBrain::Neat(_) => 1.0,
        }
    }

    /// Evolutionary level of this brain. For fixed brains, the level depends
    /// on whether the creature is using the default Level 1 `Medium` size or a
    /// Level 2 size class. NEAT brains are Level 3.
    pub fn level(&self) -> crate::neural::BrainLevel {
        match self {
            CreatureBrain::Fixed(b) => b.level(),
            CreatureBrain::Neat(_) => crate::neural::BrainLevel::SimpleNeat,
        }
    }

    /// Total number of latch/memory neurons across the whole brain.
    pub fn latch_neuron_count(&self) -> usize {
        match self {
            CreatureBrain::Fixed(b) => b.latch_neuron_count(),
            CreatureBrain::Neat(g) => g.latch_node_count(),
        }
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Creature;

/// Marker for microbe organisms — simple single-celled food sources.
#[derive(Component, Debug, Clone, Copy)]
pub struct Microbe;

/// Metabolic strategy of a microbe, determining how it gains energy.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MicrobeType {
    /// Chemotroph — absorbs dissolved nutrients from the tile (like early Earth chemotrophs).
    Nutrient,
    /// Phototroph — gains energy from light via photosynthesis (like early cyanobacteria).
    Photosynthetic,
}

/// Runtime dietary specialization of a creature.
/// `specialization` in [0,1] — how locked the creature is toward `dominant_type`.
/// Max specialization is capped by genome `dietary_flexibility`.
#[derive(Component, Debug, Clone, Copy)]
pub struct DietaryLock {
    pub specialization: f32,
    pub dominant_type: Option<FoodType>,
}

impl DietaryLock {
    /// Haste and absorption of this food, before `Budget::bite` splits them.
    pub fn efficiency(&self, food: FoodType, outside_mask: bool) -> f32 {
        match self.dominant_type {
            _ if outside_mask => 0.1,
            Some(usual) if usual == food => 1.0 + self.specialization * 0.4,
            Some(_) => (1.0 - self.specialization * 0.6).max(0.15),
            None => 1.0,
        }
    }
}

/// Axis-aligned bounding box half-extents for collision detection.
#[derive(Component, Debug, Clone, Copy)]
pub struct BoundingBox {
    pub half_w: f32,
    pub half_h: f32,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct AttackState {
    pub charge_elapsed: f32,
    pub charge_target: Option<Entity>,
    pub cooldown_elapsed: f32,
}

/// Tracks a creature's juvenile development. `elapsed` ticks up each fixed
/// step; the mature factor `elapsed / period` is clamped to 1.0. Juveniles
/// deal less damage and take more damage until they finish maturing.
/// The component is preserved for the creature's lifetime so saves/replays
/// can reproduce growth curves exactly.
#[derive(Component, Debug, Clone, Copy)]
pub struct JuvenileState {
    pub elapsed: f32,
    pub period: f32,
}

impl JuvenileState {
    /// Mature factor in [`JUVENILE_FLOOR`, 1.0]. 1.0 means fully adult.
    pub fn mature_factor(&self) -> f32 {
        if self.period <= 0.0 {
            return 1.0;
        }
        let raw = (self.elapsed / self.period).clamp(0.0, 1.0);
        JUVENILE_FLOOR + (1.0 - JUVENILE_FLOOR) * raw
    }
}

/// Newborns start at this fraction of their adult capability. Predation
/// pressure during early life is the main evolutionary lever this exposes.
pub const JUVENILE_FLOOR: f32 = 0.35;

/// Categories of memory a creature can retain about its environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryType {
    FoodPlant,
    FoodMeat,
    FoodNutrient,
    Mate,
    Predator,
}

/// A single remembered entity: its position, priority, and freshness.
#[derive(Debug, Clone, Copy)]
pub struct MemoryEntry {
    /// Entity being remembered. On save/load this must be resolved against the
    /// new world because entities are not stable across sessions.
    pub entity: Entity,
    /// Last known position in simulation space.
    pub position: Vec2,
    /// Priority in [0, 1]. Used to decide which memories to keep when the
    /// creature's memory is full.
    pub priority: f32,
    /// Seconds since this memory was last refreshed by direct observation.
    pub age: f32,
    /// How many seconds this memory should persist before decaying away.
    pub lifetime: f32,
    /// Category of the remembered thing.
    pub memory_type: MemoryType,
}

impl MemoryEntry {
    /// Construct a fresh memory entry with zero age.
    pub fn new(entity: Entity, position: Vec2, priority: f32, memory_type: MemoryType) -> Self {
        let lifetime = match memory_type {
            MemoryType::FoodPlant | MemoryType::FoodNutrient => 45.0,
            MemoryType::FoodMeat => 90.0,
            MemoryType::Mate => 90.0,
            MemoryType::Predator => 180.0,
        };
        Self {
            entity,
            position,
            priority: priority.clamp(0.0, 1.0),
            age: 0.0,
            lifetime,
            memory_type,
        }
    }

    /// Update a memory when the entity is observed again.
    pub fn refresh(&mut self, position: Vec2, priority: f32) {
        self.position = position;
        self.priority = priority.clamp(0.0, 1.0);
        self.age = 0.0;
    }

    /// True when this memory has expired and should be removed.
    pub fn expired(&self) -> bool {
        self.age >= self.lifetime
    }

    /// Effective priority accounting for age decay. Older memories are less
    /// trustworthy, so their priority drops toward zero.
    pub fn effective_priority(&self) -> f32 {
        let t = (self.age / self.lifetime).clamp(0.0, 1.0);
        self.priority * (1.0 - t)
    }
}

/// Stores what a creature remembers about its environment. Food, mates, and
/// predators are kept in separate lists so that AI queries can select the
/// most relevant category quickly.
#[derive(Component, Debug, Clone)]
pub struct CreatureMemory {
    pub food: Vec<MemoryEntry>,
    pub mates: Vec<MemoryEntry>,
    pub predators: Vec<MemoryEntry>,
    /// Maximum entries per category. When full, the lowest-priority entry is
    /// evicted before a new one is inserted.
    pub max_per_category: usize,
}

impl Default for CreatureMemory {
    fn default() -> Self {
        Self::new(8)
    }
}

impl CreatureMemory {
    /// Create an empty memory store.
    pub fn new(max_per_category: usize) -> Self {
        Self {
            food: Vec::new(),
            mates: Vec::new(),
            predators: Vec::new(),
            max_per_category: max_per_category.max(1),
        }
    }

    fn category_mut(&mut self, memory_type: MemoryType) -> &mut Vec<MemoryEntry> {
        match memory_type {
            MemoryType::FoodPlant | MemoryType::FoodMeat | MemoryType::FoodNutrient => {
                &mut self.food
            }
            MemoryType::Mate => &mut self.mates,
            MemoryType::Predator => &mut self.predators,
        }
    }

    /// Insert or refresh a memory entry. If the entity is already remembered
    /// in the same category, its position and priority are refreshed. If not,
    /// it is inserted, possibly evicting the lowest-priority entry when the
    /// category is full.
    pub fn remember(&mut self, entry: MemoryEntry) {
        let max_per_category = self.max_per_category;
        let category = self.category_mut(entry.memory_type);
        if let Some(existing) = category.iter_mut().find(|e| e.entity == entry.entity) {
            existing.refresh(entry.position, entry.priority);
            return;
        }
        if category.len() >= max_per_category {
            // Evict the first entry with the lowest effective priority.
            let (mut weakest, mut least) = (0, f32::INFINITY);
            for (i, kept) in category.iter().enumerate() {
                let priority = kept.effective_priority();
                if priority < least {
                    (weakest, least) = (i, priority);
                }
            }
            category.swap_remove(weakest);
        }
        category.push(entry);
    }

    /// Remove a specific entity from all categories (e.g., when it despawns).
    /// `memory_decay` uses the batched `forget_many`; this is retained for
    /// single-entity removals and tests.
    #[allow(dead_code)]
    pub fn forget(&mut self, entity: Entity) {
        for category in [&mut self.food, &mut self.mates, &mut self.predators] {
            if let Some(idx) = category.iter().position(|e| e.entity == entity) {
                category.swap_remove(idx);
            }
        }
    }

    /// Remove all entities in `dead` from every category in a single pass —
    /// O(entries) instead of O(dead × entries). Used when many entities
    /// despawned in one tick (corpse decay, microbe churn).
    pub fn forget_many(&mut self, dead: &bevy::platform::collections::HashSet<Entity>) {
        if dead.is_empty() {
            return;
        }
        for category in [&mut self.food, &mut self.mates, &mut self.predators] {
            category.retain(|e| !dead.contains(&e.entity));
        }
    }

    /// Advance all memories by `dt` seconds and remove expired ones.
    pub fn decay(&mut self, dt: f32) {
        for category in [&mut self.food, &mut self.mates, &mut self.predators] {
            for entry in category.iter_mut() {
                entry.age += dt;
            }
            category.retain(|entry| !entry.expired());
        }
    }

    /// Rebuild a memory store from saved records. Entity IDs are not stable
    /// across sessions, so each record gets a fresh placeholder entity that is
    /// replaced the next time the remembered object is observed.
    pub fn from_records(records: &[crate::save::MemoryRecord], placeholder: &mut u64) -> Self {
        let mut memory = Self::default();
        for rec in records {
            let entity = Entity::from_bits(*placeholder);
            *placeholder += 1;
            let entry = MemoryEntry {
                entity,
                position: Vec2::new(rec.x, rec.y),
                priority: rec.priority.clamp(0.0, 1.0),
                age: rec.age.max(0.0),
                lifetime: rec.lifetime.max(0.0),
                memory_type: rec.memory_type,
            };
            memory.remember(entry);
        }
        memory
    }

    /// Find the nearest remembered entry in a given category to `position`.
    /// Returns `None` if the category is empty.
    #[allow(dead_code)] // used by AI/navigation systems in follow-up work
    pub fn nearest(&self, memory_type: MemoryType, position: Vec2) -> Option<MemoryEntry> {
        let category: &Vec<MemoryEntry> = match memory_type {
            MemoryType::FoodPlant | MemoryType::FoodMeat | MemoryType::FoodNutrient => &self.food,
            MemoryType::Mate => &self.mates,
            MemoryType::Predator => &self.predators,
        };
        category
            .iter()
            .min_by(|a, b| {
                a.position
                    .distance_squared(position)
                    .partial_cmp(&b.position.distance_squared(position))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .copied()
    }

    /// Find the highest-priority entry in a given category.
    #[allow(dead_code)] // used by AI/navigation systems in follow-up work
    pub fn highest_priority(&self, memory_type: MemoryType) -> Option<MemoryEntry> {
        let category: &Vec<MemoryEntry> = match memory_type {
            MemoryType::FoodPlant | MemoryType::FoodMeat | MemoryType::FoodNutrient => &self.food,
            MemoryType::Mate => &self.mates,
            MemoryType::Predator => &self.predators,
        };
        category
            .iter()
            .max_by(|a, b| {
                a.effective_priority()
                    .partial_cmp(&b.effective_priority())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .copied()
    }
}

/// Navigation target derived from a creature's memory. If set, the motor system
/// applies a small steering bias toward the remembered position.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct MemoryTarget {
    pub target: Option<MemoryEntry>,
}

/// Apply juvenile modifier to a raw `damage` value and return the
/// body damage that should be subtracted from the victim's `Health.current`.
pub fn apply_attack_modifiers(raw_damage: f32, attacker_mature: f32, victim_mature: f32) -> f32 {
    // Juvenile attacker hits softer.
    let outgoing = raw_damage * attacker_mature;
    // Juvenile victims take more damage (inverse of their mature factor).
    if victim_mature > 0.0 {
        outgoing / victim_mature
    } else {
        outgoing
    }
}

/// Plant entity marker (rooted, mature plant).
#[derive(Component, Debug, Clone, Copy)]
pub struct Plant;

/// Marker for rooted plants that are anchored to a tile and produce buds/spores.
/// Distinct from `Plant` so future systems can distinguish rooted plants from
/// floating plant fragments or spores.
#[derive(Component, Debug, Clone, Copy)]
pub struct RootedPlant;

/// Marker for plant base block sprites, with a reference to the owning plant.
#[derive(Component, Debug, Clone, Copy)]
pub struct PlantBase(pub Entity);

/// 32-byte plant genome component.
#[derive(Component, Debug, Clone)]
#[allow(dead_code)]
pub struct PlantGenome(pub crate::genome::PlantGenome);

/// Cached decoded plant phenotype.
#[derive(Component, Debug, Clone)]
pub struct PlantPhenotype(pub crate::genome::PlantPhenotype);

/// Plant maturity: age and whether the plant has reached reproductive age.
#[derive(Component, Debug, Clone, Copy)]
#[allow(dead_code)] // fields read by Phase 3 maturity system
pub struct PlantMaturity {
    pub age: f32,
    pub mature: bool,
}

/// Per-plant visual orientation offsets so each plant looks unique.
#[derive(Component, Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PlantOrientation {
    /// Initial whole-plant rotation around the root (radians).
    pub base_angle: f32,
    /// Amplitude of random angle perturbation applied to each branch split (radians).
    pub branch_angle_noise: f32,
    /// Tiny per-plant z offset that keeps overlapping plants from clipping.
    pub z_offset: f32,
}

/// Marker for a bioluminescent glow sprite attached to a plant (P3-6).
#[derive(Component, Debug, Clone, Copy)]
pub struct PlantGlow {
    /// The parent plant entity.
    #[allow(dead_code)]
    pub plant: Entity,
}

/// A drifting plant spore. Carries the parent genome and a maturity timer.
/// When it lands on a suitable tile it germinates into a young rooted plant.
#[derive(Component, Debug, Clone)]
pub struct Spore {
    pub genome: crate::genome::PlantGenome,
    pub age: f32,
    #[allow(dead_code)] // reserved for future spore competition/energy mechanics
    pub energy: f32,
}

/// Spore dispersal parameters inherited from the parent plant genome.
#[derive(Component, Debug, Clone, Copy)]
pub struct SporeDispersal {
    #[allow(dead_code)] // reserved for future drift scaling
    pub drift_speed: f32,
    pub lifetime: f32,
}

impl Spore {
    /// Whether it has stopped drifting and lies where it settled.
    pub fn settled(&self, dispersal: &SporeDispersal) -> bool {
        self.age >= dispersal.lifetime
    }
}

/// One node in a plant's stem skeleton. A node is a joint where segments meet,
/// branches split, and food buds can attach. The segment leading *to* this node
/// is stored implicitly through the parent/child links in `StemSkeleton`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StemNode {
    /// Angle of the segment leading to this node, relative to the parent segment.
    pub local_angle: f32,
    /// Length of the segment leading to this node.
    pub length: f32,
    pub thickness: f32,
    pub depth: usize,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub is_tip: bool,
}

/// Full stem structure for a plant. Nodes are stored in pre-order so parents
/// always appear before their children. `grown_nodes` controls how many nodes
/// have actually been spawned/revealed for growing plants.
#[derive(Component, Debug, Clone, Serialize, Deserialize)]
pub struct StemSkeleton {
    pub nodes: Vec<StemNode>,
    pub grown_nodes: usize,
    /// Per-node growth blocking. A blocked node (and its descendants) will never
    /// be revealed, so a rejected branch does not halt the rest of the plant.
    #[serde(default)]
    pub blocked_nodes: Vec<bool>,
}

/// Species of a plant (determines growth pattern and food type).
/// Each species is associated with one or more biomes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlantSpecies {
    Kelp,
    Stalactite,
    /// Tubeworms that thrive at hydrothermal vents.
    Tubeworm,
    /// Bioluminescent fern of the abyssal plains and fossil caves.
    Glowfern,
}

/// Runtime marker for an entity that represents one segment (internode) of a
/// plant stem. The segment is parented to its parent segment in the Bevy
/// hierarchy so branches can bend and sway as a chain.
#[derive(Component, Debug, Clone, Copy)]
pub struct StemSegment {
    pub plant: Entity,
    /// Index of the child node at the tip of this segment in `StemSkeleton`.
    pub node_index: usize,
    /// Base local angle of this segment (before sway/bending).
    pub angle: f32,
    pub length: f32,
    pub depth: usize,
    pub thickness: f32,
}

/// Render colors for a stem segment, used for save/load and regrowth.
#[derive(Component, Debug, Clone, Copy)]
pub struct StemColor {
    pub base: Color,
    pub tip: Color,
}

/// Growth of a stem segment. It lengthens while progress goes from 0 to 1, then
/// thickens and unfolds its leaves until `StemGrowth::MATURE`.
#[derive(Component, Debug)]
pub struct StemGrowth {
    pub progress: f32,
}

impl StemGrowth {
    pub const MATURE: f32 = 2.0;
}

/// Runtime mapping from `StemSkeleton` node index to the entity that renders
/// the segment leading to that node. Index 0 is the plant root entity itself.
#[derive(Component, Debug)]
pub struct StemNodeEntities(pub Vec<Entity>);

/// A food bud attached to a stem node or floating freely (meat).
#[derive(Component, Debug, Clone, Copy)]
pub struct FoodBud {
    /// Current remaining energy in this bud.
    pub remaining: f32,
    /// Initial energy — used for visual size scaling.
    pub max_energy: f32,
    /// Base sprite size (pixels) — used for shrink animation.
    pub base_size: f32,
    pub is_meat: bool,
    /// Energy per second added back to remaining (0 = no regrowth).
    pub growth_rate: f32,
    /// Owning plant, if this bud is a plant (meat has none).
    pub plant: Option<Entity>,
    /// Stem skeleton node this bud is attached to, for plants.
    pub attached_node: Option<usize>,
    /// Normalized position along the segment leading to `attached_node`
    /// (0.0 = base/node, 1.0 = tip/child node).
    pub offset_along: f32,
}

impl FoodBud {
    /// Fraction of food remaining [0, 1].
    pub fn fraction(&self) -> f32 {
        if self.max_energy > 0.0 {
            (self.remaining / self.max_energy).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// Marker for decorative buds that carry no harvestable calories. Tip leaf
/// clusters keep their attachment, rendering and save path but are skipped by
/// the forage system.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Inedible;

/// Marker that a creature is currently eating. Timer tracks eating animation.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Eating {
    pub elapsed: f32,
}

/// Multi-node food cluster for large food items. Renders as a central body
/// with small peripheral nodes around the edge. Peripheral nodes get eaten
/// first, then the central body shrinks.
#[derive(Component, Debug, Clone)]
pub struct FoodCluster {
    /// Number of peripheral nodes around the edge.
    pub node_count: u32,
    /// Local offsets of each peripheral node relative to the food entity.
    pub offsets: Vec<Vec2>,
    /// Peripheral node sprite size in pixels.
    pub node_size: f32,
    /// Central body sprite size in pixels.
    pub central_size: f32,
}

/// Marker that child node sprites have been spawned for a FoodCluster.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct ClusterNodesSpawned;

/// Loaded texture handles for food bud sprites (white silhouettes tinted by sprite color).
#[derive(Resource)]
pub struct FoodTextures {
    pub plant: Handle<Image>,
    pub meat: Handle<Image>,
    /// Meat decay frame textures (fresh, slight, moderate, advanced).
    pub meat_decay: [Handle<Image>; 4],
    /// Spore texture with soft glow.
    pub spore: Handle<Image>,
}

/// Loaded texture handles for creature sprites (white silhouettes tinted by sprite color).
#[derive(Resource, Clone, Default)]
pub struct CreatureTextures {
    pub body: Handle<Image>,
    pub segment: Handle<Image>,
    pub tail: Handle<Image>,
    pub fin: Handle<Image>,
    /// Generic microbe texture (used by render_food preview). Runtime uses
    /// type-specific textures below.
    #[allow(dead_code)]
    pub microbe: Handle<Image>,
    /// Type-specific microbe sprites (P3-7).
    pub microbe_phototroph: Handle<Image>,
    pub microbe_chemotroph: Handle<Image>,
}

#[derive(Resource, Clone, Default)]
pub struct CreaturePartTextures {
    pub bodies: [Handle<Image>; 4],
    pub segments: [Handle<Image>; 3],
    pub tails: [Handle<Image>; 4],
    pub fins: [Handle<Image>; 3],
    pub eye_sclera: Handle<Image>,
    pub eye_iris: Handle<Image>,
    pub mouths: [Handle<Image>; 3],
    pub gland: Handle<Image>,
    pub glow_spot: Handle<Image>,
}

/// Loaded texture handles for plant sprites (white silhouettes tinted by sprite color).
#[allow(dead_code)]
#[derive(Resource, Clone, Default)]
pub struct PlantTextures {
    pub stem: Handle<Image>,
    pub base: Handle<Image>,
    pub leaf: Handle<Image>,
    pub kelp_leaf: Handle<Image>,
    pub glowfern_frond: Handle<Image>,
    pub tubeworm_tentacle: Handle<Image>,
    pub stalactite_tip: Handle<Image>,
}

/// Threshold above which food gets multi-node cluster visuals.
pub const FOOD_CLUSTER_THRESHOLD: f32 = 25.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn juvenile_mature_factor_grows_from_floor_to_one() {
        let mut j = JuvenileState {
            elapsed: 0.0,
            period: 10.0,
        };
        assert!((j.mature_factor() - JUVENILE_FLOOR).abs() < 1e-5);
        j.elapsed = 10.0;
        assert!((j.mature_factor() - 1.0).abs() < 1e-5);
        j.elapsed = 100.0;
        assert!(
            (j.mature_factor() - 1.0).abs() < 1e-5,
            "mature factor must clamp to 1.0"
        );
    }

    #[test]
    fn juvenile_zero_period_skips_growth() {
        let j = JuvenileState {
            elapsed: 0.0,
            period: 0.0,
        };
        assert_eq!(j.mature_factor(), 1.0);
    }

    #[test]
    fn juvenile_attacker_does_less_damage() {
        let baseline = apply_attack_modifiers(10.0, 1.0, 1.0);
        let juvenile = apply_attack_modifiers(10.0, JUVENILE_FLOOR, 1.0);
        assert!(juvenile < baseline);
    }

    #[test]
    fn juvenile_victim_takes_more_damage() {
        let baseline = apply_attack_modifiers(10.0, 1.0, 1.0);
        let to_juvenile = apply_attack_modifiers(10.0, 1.0, JUVENILE_FLOOR);
        assert!(to_juvenile > baseline);
    }

    #[test]
    fn memory_entry_refresh_resets_age() {
        let mut entry = MemoryEntry::new(
            Entity::from_bits(1),
            Vec2::new(10.0, 0.0),
            0.5,
            MemoryType::FoodPlant,
        );
        entry.age = 10.0;
        entry.refresh(Vec2::new(20.0, 0.0), 0.9);
        assert_eq!(entry.age, 0.0);
        assert_eq!(entry.position, Vec2::new(20.0, 0.0));
        assert!((entry.priority - 0.9).abs() < 1e-5);
    }

    #[test]
    fn memory_expires_after_lifetime() {
        let mut entry =
            MemoryEntry::new(Entity::from_bits(1), Vec2::ZERO, 0.5, MemoryType::FoodPlant);
        entry.age = entry.lifetime - 0.1;
        assert!(!entry.expired());
        entry.age = entry.lifetime;
        assert!(entry.expired());
    }

    #[test]
    fn memory_remembers_and_refreshes() {
        let mut memory = CreatureMemory::new(2);
        let e1 = Entity::from_bits(1);
        let e2 = Entity::from_bits(2);
        memory.remember(MemoryEntry::new(
            e1,
            Vec2::new(10.0, 0.0),
            0.5,
            MemoryType::FoodPlant,
        ));
        memory.remember(MemoryEntry::new(
            e2,
            Vec2::new(20.0, 0.0),
            0.6,
            MemoryType::FoodPlant,
        ));
        assert_eq!(memory.food.len(), 2);
        memory.remember(MemoryEntry::new(
            e1,
            Vec2::new(11.0, 0.0),
            0.7,
            MemoryType::FoodPlant,
        ));
        assert_eq!(memory.food.len(), 2);
        let entry = memory.food.iter().find(|e| e.entity == e1).unwrap();
        assert_eq!(entry.position, Vec2::new(11.0, 0.0));
        assert!((entry.priority - 0.7).abs() < 1e-5);
    }

    #[test]
    fn memory_prunes_lowest_priority_when_full() {
        let mut memory = CreatureMemory::new(2);
        let e1 = Entity::from_bits(1);
        let e2 = Entity::from_bits(2);
        let e3 = Entity::from_bits(3);
        memory.remember(MemoryEntry::new(
            e1,
            Vec2::new(10.0, 0.0),
            0.9,
            MemoryType::FoodPlant,
        ));
        memory.remember(MemoryEntry::new(
            e2,
            Vec2::new(20.0, 0.0),
            0.1,
            MemoryType::FoodPlant,
        ));
        // Insert a higher-priority entry; the low-priority one should be evicted.
        memory.remember(MemoryEntry::new(
            e3,
            Vec2::new(30.0, 0.0),
            0.95,
            MemoryType::FoodPlant,
        ));
        assert_eq!(memory.food.len(), 2);
        assert!(memory.food.iter().any(|e| e.entity == e1));
        assert!(memory.food.iter().any(|e| e.entity == e3));
        assert!(!memory.food.iter().any(|e| e.entity == e2));
    }

    #[test]
    fn memory_decay_removes_expired_entries() {
        let mut memory = CreatureMemory::new(4);
        let e1 = Entity::from_bits(1);
        let e2 = Entity::from_bits(2);
        memory.remember(MemoryEntry::new(e1, Vec2::ZERO, 0.5, MemoryType::FoodPlant));
        memory.remember(MemoryEntry::new(e2, Vec2::ZERO, 0.5, MemoryType::Predator));
        // Expire the food memory but leave the predator memory intact.
        for entry in memory.food.iter_mut() {
            entry.age = entry.lifetime;
        }
        memory.decay(0.0);
        assert!(memory.food.is_empty());
        assert_eq!(memory.predators.len(), 1);
    }

    #[test]
    fn memory_forget_removes_entity_from_all_categories() {
        let mut memory = CreatureMemory::new(4);
        let e1 = Entity::from_bits(1);
        memory.remember(MemoryEntry::new(e1, Vec2::ZERO, 0.5, MemoryType::FoodPlant));
        memory.remember(MemoryEntry::new(e1, Vec2::ZERO, 0.5, MemoryType::Mate));
        memory.remember(MemoryEntry::new(e1, Vec2::ZERO, 0.5, MemoryType::Predator));
        memory.forget(e1);
        assert!(memory.food.is_empty());
        assert!(memory.mates.is_empty());
        assert!(memory.predators.is_empty());
    }

    #[test]
    fn memory_nearest_finds_closest_entry() {
        let mut memory = CreatureMemory::new(4);
        let e1 = Entity::from_bits(1);
        let e2 = Entity::from_bits(2);
        memory.remember(MemoryEntry::new(
            e1,
            Vec2::new(10.0, 0.0),
            0.5,
            MemoryType::FoodPlant,
        ));
        memory.remember(MemoryEntry::new(
            e2,
            Vec2::new(20.0, 0.0),
            0.5,
            MemoryType::FoodPlant,
        ));
        let nearest = memory.nearest(MemoryType::FoodPlant, Vec2::new(12.0, 0.0));
        assert_eq!(nearest.unwrap().entity, e1);
    }
}

/// Create a FoodCluster component for large food items.
/// A central body sits at the origin with small nodes around the edge.
pub fn make_food_cluster(max_energy: f32, base_size: f32) -> FoodCluster {
    let node_count = ((max_energy / 8.0).round() as u32).clamp(3, 12);
    // Keep the cluster no larger than the base food size (which is the source creature's size).
    let central_size = (base_size * 1.3).min(base_size);
    let node_size = (base_size / 2.5).max(3.0).min(base_size * 0.4);
    let radius = base_size * 0.5;
    let mut offsets = Vec::with_capacity(node_count as usize);
    let angle_step = std::f32::consts::TAU / node_count as f32;
    for i in 0..node_count {
        let angle = angle_step * i as f32;
        let r = radius * (0.85 + 0.15 * ((angle * 3.0).sin() * 0.5 + 0.5));
        offsets.push(Vec2::new(angle.cos() * r, angle.sin() * r));
    }
    FoodCluster {
        node_count,
        offsets,
        node_size,
        central_size,
    }
}

/// Decay timer for meat buds so they auto-despawn if not eaten.
#[derive(Component, Debug, Clone, Copy)]
pub struct MeatDecay {
    pub elapsed: f32,
}

/// Marker for a dead creature that is sinking/decaying before becoming meat.
#[derive(Component, Debug, Clone, Copy)]
pub struct Corpse {
    /// Seconds since death.
    pub elapsed: f32,
    /// Creature visual size (8.0 * phenotype.size) — determines buoyancy.
    pub creature_size: f32,
    /// Meat energy to spawn when decay completes.
    pub meat_energy: f32,
}

/// Size threshold below which corpses float instead of sinking.
pub const CORPSE_FLOAT_THRESHOLD: f32 = 8.0;
/// Seconds before a corpse decays into meat. Short so scavengers can find food quickly.
pub const CORPSE_DECAY_TIME: f32 = 2.0;
/// Seconds before uneaten meat despawns.
pub const MEAT_DECAY_TIME: f32 = 60.0;
/// Maximum number of meat entities allowed at once.
pub const MEAT_MAX_COUNT: usize = 200;

/// Plant growth state.
#[derive(Component, Debug, Clone, Copy)]
pub struct PlantGrowth {
    pub age: f32,
    pub max_depth: usize,
    pub current_depth: usize,
    pub max_stems: usize,
    pub stem_count: usize,
    /// Growth multiplier from environmental stress (0.1-1.0)
    pub growth_multiplier: f32,
}

#[derive(Bundle)]
pub struct CreatureBundle {
    pub lineage: crate::lineage::Lineage,
    pub creature: Creature,
    pub position: Position,
    pub velocity: Velocity,
    pub energy: Energy,
    pub age: Age,
    pub genome: CreatureGenome,
    pub phenotype: CreaturePhenotype,
    pub dietary_lock: DietaryLock,
    pub brain: CreatureBrain,
    pub sensors: SensorArray,
    pub neural_outputs: NeuralOutputs,
    pub steering: SteeringOutput,
    pub neural_actions: crate::creature_ai::NeuralActions,
    pub bounding_box: BoundingBox,
    pub sprite: Sprite,
    pub transform: Transform,
    pub health: Health,
    pub attack_state: AttackState,
    pub species_id: crate::genome::SpeciesId,
    pub body_plan: CreatureBodyPlan,
    pub juvenile: JuvenileState,
    pub memory: CreatureMemory,
    pub memory_target: MemoryTarget,
}

/// Display model only. Existing inherited channels control pigment coverage.
pub fn pigment([dark, warm, mirror]: [f32; 3]) -> Color {
    let sand = Vec3::new(0.92, 0.83, 0.67);
    let amber = Vec3::new(0.91, 0.40, 0.18);
    let silver = Vec3::new(0.49, 0.79, 0.84);
    let tissue = sand
        .lerp(amber, warm * warm)
        .lerp(silver, mirror * (1. - 0.5 * warm));
    let c = tissue.lerp(Vec3::new(0.15, 0.18, 0.21), dark * 0.83);
    Color::srgb(c.x, c.y, c.z)
}
impl CreatureBundle {
    /// Turn part of the starting energy into the newborn's body, where the
    /// world's energy rule asks for one.
    pub(crate) fn bind_tissue(&mut self, budget: &Budget, meter: &mut Meter) {
        if budget.real() {
            let body = budget.body(self.phenotype.0.size, &self.juvenile, &self.health);
            let before = self.energy.current;
            self.energy.current -= body;
            meter.change(Pool::Animal, "newborn body", before, self.energy.current);
            meter.change(Pool::Tissue, "newborn body", 0., body);
        }
    }

    pub fn new(
        position: Vec2,
        genome: Genome,
        _rng: &mut impl RngExt,
        opt_species_id: Option<crate::genome::SpeciesId>,
        initial_energy: f32,
    ) -> Self {
        let phenotype = genome.decode();
        let brain = Brain::from_seed(phenotype.neural_seed);
        let size = 8.0 * phenotype.size;
        let clamped_size = size.clamp(4.0, 24.0);
        let color = pigment(phenotype.color);
        // Energy scales with creature size so deaths are staggered.
        let max_energy = 60.0 + 40.0 * phenotype.size;
        // Birth energy is no longer drawn from nothing: every caller funds the
        // newborn explicitly (maternal endowment, founding microbe charge or a
        // documented import subsidy), so energy is conserved across births.
        let start_energy = initial_energy.min(max_energy);
        let species_id =
            opt_species_id.unwrap_or_else(|| crate::genome::SpeciesId::from_genome(&genome));
        let (dominant_type, specialization) = match derive_diet(phenotype.food_mask) {
            crate::genome::Diet::Herbivore => (Some(FoodType::Plant), 0.2),
            crate::genome::Diet::Carnivore => (Some(FoodType::Meat), 0.2),
            crate::genome::Diet::Omnivore => (None, 0.0),
        };
        let body_plan = genome.build_body_plan();
        Self {
            creature: Creature,
            lineage: default(),
            position: Position(position),
            velocity: Velocity(Vec2::ZERO),
            energy: Energy {
                current: start_energy,
                max: max_energy,
            },
            age: Age(0.0),
            genome: CreatureGenome(genome),
            phenotype: CreaturePhenotype(phenotype),
            body_plan: CreatureBodyPlan(body_plan),
            dietary_lock: DietaryLock {
                specialization,
                dominant_type,
            },
            brain: CreatureBrain::Fixed(Box::new(brain)),
            sensors: SensorArray::default(),
            neural_outputs: NeuralOutputs::default(),
            steering: SteeringOutput::default(),
            neural_actions: crate::creature_ai::NeuralActions::default(),
            bounding_box: BoundingBox {
                half_w: clamped_size / 2.0,
                half_h: clamped_size / 2.0,
            },
            sprite: Sprite {
                color,
                custom_size: Some(Vec2::splat(clamped_size)),
                ..Default::default()
            },
            transform: Transform::from_translation(position.extend(1.5)),
            health: Health {
                current: phenotype.max_health,
                max: phenotype.max_health,
            },
            attack_state: AttackState {
                charge_elapsed: 0.0,
                charge_target: None,
                cooldown_elapsed: 1.0,
            },
            species_id,
            juvenile: JuvenileState {
                elapsed: 0.0,
                period: phenotype.maturation_period,
            },
            memory: CreatureMemory::default(),
            memory_target: MemoryTarget::default(),
        }
    }
}
