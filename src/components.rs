use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::RngExt;

use crate::creature_ai::{BehaviorWeights, SensorArray, SteeringOutput};
use crate::genome::{derive_diet, BodyPlan, FoodType, Genome, Phenotype};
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

/// Neural network brain component.
#[derive(Component, Debug, Clone)]
pub struct CreatureBrain(pub Brain);

#[derive(Component, Debug, Clone, Copy)]
pub struct Creature;

/// Marker for microbe organisms — simple nutrient-absorbing food sources.
#[derive(Component, Debug, Clone, Copy)]
pub struct Microbe;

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

/// Plant entity marker.
#[derive(Component, Debug, Clone, Copy)]
pub struct Plant;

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
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantSpecies {
    Kelp,
    Stalactite,
    Algae,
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
    pub energy_value: f32,
    pub consumed: bool,
    pub is_meat: bool,
}

/// Decay timer for meat buds so they auto-despawn if not eaten.
#[derive(Component, Debug, Clone, Copy)]
pub struct MeatDecay {
    pub elapsed: f32,
}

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
    pub behavior_weights: BehaviorWeights,
    pub steering: SteeringOutput,
    pub neural_actions: crate::creature_ai::NeuralActions,
    pub bounding_box: BoundingBox,
    pub sprite: Sprite,
    pub transform: Transform,
    pub health: Health,
    pub attack_state: AttackState,
    pub species_id: crate::genome::SpeciesId,
    pub body_plan: CreatureBodyPlan,
}

impl CreatureBundle {
    pub fn new(position: Vec2, genome: Genome, rng: &mut StdRng, opt_species_id: Option<crate::genome::SpeciesId>) -> Self {
        let phenotype = genome.decode();
        let brain = Brain::seed_survival();
        let size = 8.0 * phenotype.size;
        let clamped_size = size.clamp(4.0, 24.0);
        let color = Color::srgb(phenotype.color[0], phenotype.color[1], phenotype.color[2]);
        // Energy scales with creature size so deaths are staggered.
        let max_energy = 60.0 + 40.0 * phenotype.size;
        let start_energy = max_energy * rng.random_range(0.7f32..1.0f32);
        let species_id = opt_species_id.unwrap_or_else(|| crate::genome::SpeciesId::from_genome(&genome));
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
            energy: Energy { current: start_energy, max: max_energy },
            age: Age(0.0),
            genome: CreatureGenome(genome),
            phenotype: CreaturePhenotype(phenotype),
            body_plan: CreatureBodyPlan(body_plan),
            dietary_lock: DietaryLock {
                specialization,
                dominant_type,
            },
            brain: CreatureBrain(brain),
            sensors: SensorArray::default(),
            behavior_weights: BehaviorWeights::default(),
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
            transform: Transform::from_translation(position.extend(1.0)),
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
        }
    }
}
