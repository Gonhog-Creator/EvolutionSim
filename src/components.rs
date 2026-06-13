use bevy::prelude::*;

use crate::genome::{Genome, Phenotype};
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

/// Neural network brain component.
#[derive(Component, Debug, Clone)]
pub struct CreatureBrain(pub Brain);

#[derive(Component, Debug, Clone, Copy)]
pub struct Creature;

/// Axis-aligned bounding box half-extents for collision detection.
#[derive(Component, Debug, Clone, Copy)]
pub struct BoundingBox {
    pub half_w: f32,
    pub half_h: f32,
}

/// Plant entity marker.
#[derive(Component, Debug, Clone, Copy)]
pub struct Plant;

/// A stem segment of a plant.
#[derive(Component, Debug, Clone, Copy)]
pub struct StemSegment {
    pub parent: Option<Entity>,
    pub length: f32,
    pub angle: f32,
    pub thickness: f32,
}

/// A food bud at the end of a stem.
#[derive(Component, Debug, Clone, Copy)]
pub struct FoodBud {
    pub energy_value: f32,
    pub consumed: bool,
}

/// Plant growth state.
#[derive(Component, Debug, Clone, Copy)]
pub struct PlantGrowth {
    pub age: f32,
    pub max_age: f32,
    pub growth_rate: f32,
    pub max_depth: usize,
    pub current_depth: usize,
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
    pub brain: CreatureBrain,
    pub bounding_box: BoundingBox,
    pub sprite: Sprite,
    pub transform: Transform,
}

impl CreatureBundle {
    pub fn new(position: Vec2, genome: Genome) -> Self {
        let phenotype = genome.decode();
        let brain = Brain::from_seed(phenotype.neural_seed);
        let size = 8.0 * phenotype.size;
        let clamped_size = size.clamp(4.0, 24.0);
        let color = Color::srgb(phenotype.color[0], phenotype.color[1], phenotype.color[2]);
        Self {
            creature: Creature,
            position: Position(position),
            velocity: Velocity(Vec2::ZERO),
            energy: Energy { current: 100.0, max: 100.0 },
            age: Age(0.0),
            genome: CreatureGenome(genome),
            phenotype: CreaturePhenotype(phenotype),
            brain: CreatureBrain(brain),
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
        }
    }
}
