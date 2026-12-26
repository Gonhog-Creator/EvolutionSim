use bevy::prelude::*;
use evolution_sim::components::{CreatureTextures, FoodTextures};
use evolution_sim::preview::{capture_after, preview_app};

fn main() {
    let mut app = preview_app(
        "Food Contact Sheet",
        1600,
        900,
        Color::srgb(0.015, 0.025, 0.045),
    );
    app.insert_resource(capture_after(60, "test_output/food.png"))
        .add_systems(Startup, spawn_food)
        .run();
}

fn spawn_food(mut commands: Commands, food: Res<FoodTextures>, creatures: Res<CreatureTextures>) {
    let levels = [0.25, 0.5, 0.75, 1.0];
    for (index, level) in levels.into_iter().enumerate() {
        let x = -600.0 + index as f32 * 170.0;
        spawn_sprite(
            &mut commands,
            food.plant.clone(),
            Vec2::new(x, 260.0),
            48.0 + 72.0 * level,
            Color::srgb(0.25 + 0.25 * level, 0.65 + 0.3 * level, 0.2),
        );
        spawn_sprite(
            &mut commands,
            food.meat_decay[index].clone(),
            Vec2::new(x, 40.0),
            120.0,
            Color::srgb(0.95, 0.40, 0.32),
        );
    }

    for cluster in 0..4 {
        let center = Vec2::new(160.0 + cluster as f32 * 190.0, 260.0);
        spawn_cluster(&mut commands, &food, center, cluster + 3);
    }

    for index in 0..12 {
        let angle = index as f32 * std::f32::consts::TAU / 12.0;
        let position = Vec2::new(-510.0, -250.0) + Vec2::from_angle(angle) * 115.0;
        spawn_sprite(
            &mut commands,
            food.spore.clone(),
            position,
            26.0,
            Color::srgba(0.5, 0.95, 0.7, 0.8),
        );
    }

    for (index, (texture, color)) in [
        (&creatures.microbe_chemotroph, Color::srgb(0.85, 0.55, 0.15)),
        (&creatures.microbe_phototroph, Color::srgb(0.2, 0.8, 0.2)),
    ]
    .into_iter()
    .enumerate()
    {
        spawn_sprite(
            &mut commands,
            texture.clone(),
            Vec2::new(100.0 + index as f32 * 320.0, -250.0),
            150.0,
            color,
        );
    }
}

fn spawn_cluster(commands: &mut Commands, textures: &FoodTextures, center: Vec2, count: usize) {
    spawn_sprite(
        commands,
        textures.plant.clone(),
        center,
        82.0,
        Color::srgb(0.35, 0.9, 0.25),
    );
    for index in 0..count {
        let angle = index as f32 * std::f32::consts::TAU / count as f32;
        spawn_sprite(
            commands,
            textures.plant.clone(),
            center + Vec2::from_angle(angle) * 62.0,
            42.0,
            Color::srgb(0.45, 0.95, 0.3),
        );
    }
}

fn spawn_sprite(
    commands: &mut Commands,
    image: Handle<Image>,
    position: Vec2,
    size: f32,
    color: Color,
) {
    commands.spawn((
        Sprite {
            image,
            color,
            custom_size: Some(Vec2::splat(size)),
            ..default()
        },
        Transform::from_translation(position.extend(0.0)),
    ));
}
