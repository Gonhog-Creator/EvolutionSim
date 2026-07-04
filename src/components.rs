use bevy::prelude::*;
use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::creature_ai::{NeuralOutputs, SensorArray, SteeringOutput};
use crate::genome::{BodyPlan, FoodType, Genome, Phenotype, derive_diet};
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
            CreatureBrain::Neat(g) => {
                let values = g.forward(inputs);
                let mut out = [0.0f32; crate::neural::N_OUTPUTS];
                let n = crate::neural::N_OUTPUTS.min(values.len());
                out[..n].copy_from_slice(&values[..n]);
                out
            }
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
/// Influences the diet of creatures that emerge from it via abiogenesis.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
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

/// Damageable armor that absorbs incoming attacks before any body damage is
/// dealt. Slowly repairs while the creature is well-fed (see `shell_repair`
/// system in `sim.rs`). A `max == 0` creature has effectively no shell.
#[derive(Component, Debug, Clone, Copy)]
pub struct Shell {
    pub current: f32,
    pub max: f32,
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

/// Fraction of incoming damage absorbed by the shell before reaching the body.
/// The remaining `1.0 - SHELL_ABSORB_FRACTION` always leaks to body damage so
/// shells are damage mitigation rather than a hard wall.
pub const SHELL_ABSORB_FRACTION: f32 = 0.7;

/// Apply juvenile and shell modifiers to a raw `damage` value and return the
/// body damage that should be subtracted from the victim's `Health.current`.
/// Mutates the victim's `Shell` in place when armor absorbs part of the hit.
pub fn apply_attack_modifiers(
    raw_damage: f32,
    attacker_mature: f32,
    victim_shell: &mut Shell,
    victim_mature: f32,
) -> f32 {
    // Juvenile attacker hits softer.
    let mut outgoing = raw_damage * attacker_mature;
    // Shell absorbs up to its remaining integrity, capped at the absorb fraction.
    if victim_shell.current > 0.0 && outgoing > 0.0 {
        let absorbable = (outgoing * SHELL_ABSORB_FRACTION).min(victim_shell.current);
        victim_shell.current -= absorbable;
        outgoing -= absorbable;
    }
    // Juvenile victims take more damage (inverse of their mature factor).
    if victim_mature > 0.0 {
        outgoing / victim_mature
    } else {
        outgoing
    }
}

/// Plant entity marker.
#[derive(Component, Debug, Clone, Copy)]
pub struct Plant;

/// Marker for plant base block sprites (despawned on load).
#[derive(Component, Debug, Clone, Copy)]
pub struct PlantBase;

/// 32-byte plant genome component.
#[derive(Component, Debug, Clone)]
#[allow(dead_code)]
pub struct PlantGenome(pub crate::genome::PlantGenome);

/// Cached decoded plant phenotype.
#[derive(Component, Debug, Clone)]
pub struct PlantPhenotype(pub crate::genome::PlantPhenotype);

/// Pre-computed L-system segment (start/end positions, angle, thickness).
#[derive(Clone, Debug)]
pub struct LSystemSegment {
    pub start: Vec2,
    pub end: Vec2,
    pub angle: f32,
    pub thickness: f32,
    pub depth: usize,
}

/// L-system growth plan — expanded string interpreted into segments.
#[derive(Component, Debug, Clone)]
pub struct LSystem {
    pub segments: Vec<LSystemSegment>,
    pub spawned_count: usize,
}

/// Species of a plant (determines growth pattern and food type).
/// Each species is associated with one or more biomes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlantSpecies {
    Kelp,
    Stalactite,
    /// Coral polyp clusters that grow in coral reef biomes.
    CoralPolyp,
    /// Tubeworms that thrive at hydrothermal vents.
    Tubeworm,
    /// Cold-resistant ice plant in the frozen sea.
    IcePlant,
    /// Toxic slime mold growing in the slime biome.
    SlimeMold,
    /// Bioluminescent fern of the abyssal plains and fossil caves.
    Glowfern,
    /// Salt-tolerant bush in the salt flats.
    Saltbush,
}

/// A stem segment of a plant.
#[derive(Component, Debug, Clone, Copy)]
pub struct StemSegment {
    pub plant: Entity,
    pub length: f32,
    pub angle: f32,
    pub depth: usize,
}

/// A food bud at the end of a stem.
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
    fn shell_absorbs_damage_before_body() {
        let mut shell = Shell {
            current: 20.0,
            max: 20.0,
        };
        // Adult attacker hitting adult victim for 10 damage.
        let body = apply_attack_modifiers(10.0, 1.0, &mut shell, 1.0);
        // 70% (7.0) absorbed by shell, 30% (3.0) reaches body.
        assert!((shell.current - 13.0).abs() < 1e-5);
        assert!((body - 3.0).abs() < 1e-5);
    }

    #[test]
    fn juvenile_attacker_does_less_damage() {
        let mut adult_shell = Shell {
            current: 0.0,
            max: 0.0,
        };
        let baseline = apply_attack_modifiers(10.0, 1.0, &mut adult_shell, 1.0);
        let mut adult_shell2 = Shell {
            current: 0.0,
            max: 0.0,
        };
        let juvenile = apply_attack_modifiers(10.0, JUVENILE_FLOOR, &mut adult_shell2, 1.0);
        assert!(juvenile < baseline);
    }

    #[test]
    fn juvenile_victim_takes_more_damage() {
        let mut s = Shell {
            current: 0.0,
            max: 0.0,
        };
        let baseline = apply_attack_modifiers(10.0, 1.0, &mut s, 1.0);
        let mut s2 = Shell {
            current: 0.0,
            max: 0.0,
        };
        let to_juvenile = apply_attack_modifiers(10.0, 1.0, &mut s2, JUVENILE_FLOOR);
        assert!(to_juvenile > baseline);
    }

    #[test]
    fn depleted_shell_lets_full_damage_through() {
        let mut shell = Shell {
            current: 0.0,
            max: 20.0,
        };
        let body = apply_attack_modifiers(10.0, 1.0, &mut shell, 1.0);
        assert!((body - 10.0).abs() < 1e-5);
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
pub const MEAT_DECAY_TIME: f32 = 30.0;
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
}

#[derive(Bundle)]
pub struct CreatureBundle {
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
    pub shell: Shell,
    pub juvenile: JuvenileState,
}

impl CreatureBundle {
    pub fn new(
        position: Vec2,
        genome: Genome,
        rng: &mut impl RngExt,
        opt_species_id: Option<crate::genome::SpeciesId>,
    ) -> Self {
        let phenotype = genome.decode();
        let brain = Brain::from_seed(phenotype.neural_seed);
        let size = 8.0 * phenotype.size;
        let clamped_size = size.clamp(4.0, 24.0);
        let color = Color::srgb(phenotype.color[0], phenotype.color[1], phenotype.color[2]);
        // Energy scales with creature size so deaths are staggered.
        let max_energy = 60.0 + 40.0 * phenotype.size;
        let start_energy = max_energy * rng.random_range(0.7f32..1.0f32);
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
            shell: Shell {
                current: phenotype.shell_strength,
                max: phenotype.shell_strength,
            },
            juvenile: JuvenileState {
                elapsed: 0.0,
                period: phenotype.maturation_period,
            },
        }
    }
}
