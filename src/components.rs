use bevy::prelude::*;

/// Simulation-space position, separate from render Transform for determinism.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Position(pub Vec2);

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Velocity(pub Vec2);

#[derive(Component, Debug, Clone, Copy)]
pub struct Energy {
    pub current: f32,
    pub max: f32,
    pub decay_rate: f32,
}

/// Minimal genome for Phase 2; expanded with mutation in Phase 3.
#[derive(Component, Debug, Clone)]
pub struct Dna {
    pub speed: f32,
    pub size: f32,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Creature;

#[derive(Bundle)]
pub struct CreatureBundle {
    pub creature: Creature,
    pub position: Position,
    pub velocity: Velocity,
    pub energy: Energy,
    pub dna: Dna,
    pub sprite: Sprite,
    pub transform: Transform,
}

impl CreatureBundle {
    pub fn new(position: Vec2, dna: Dna) -> Self {
        let size = 10.0 * dna.size;
        Self {
            creature: Creature,
            position: Position(position),
            velocity: Velocity(Vec2::ZERO),
            energy: Energy {
                current: 100.0,
                max: 100.0,
                decay_rate: 1.0,
            },
            sprite: Sprite {
                color: Color::srgb(0.2, 0.8, 0.3),
                custom_size: Some(Vec2::splat(size)),
                ..Default::default()
            },
            transform: Transform::from_translation(position.extend(1.0)),
            dna,
        }
    }
}
