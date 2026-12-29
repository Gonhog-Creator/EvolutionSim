use bevy::prelude::*;
use evolution_sim::components::{Creature, CreatureBodyPlan, CreaturePhenotype};
use evolution_sim::genome::{BodyPlan, FOOD_MEAT, FOOD_NUTRIENT, FOOD_PLANT, Phenotype};
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::sim::spawn_body_plan_segments;
use evolution_sim::{
    components::{BoundingBox, Position},
    creature_inspect::{SelectedCreature, selection_ring_system},
};

fn main() {
    let mut app = preview_app(
        "Creature Contact Sheet",
        1920,
        1080,
        Color::srgb(0.015, 0.025, 0.045),
    );
    app.insert_resource(capture_after(60, "test_output/creatures.png"))
        .add_systems(Startup, spawn_creatures)
        .add_systems(Update, (spawn_body_plan_segments, selection_ring_system))
        .run();
}

fn minimal_phenotype(color: [f32; 3], eye_count: usize, food_mask: u8) -> Phenotype {
    Phenotype {
        by_weight: false,
        speed: 20.0,
        size: 1.0,
        metabolism: 0.5,
        gill_efficiency: 1.0,
        buoyancy: 0.0,
        thermal_pref: 15.0,
        pressure_tolerance: 1.0,
        personal_space: 30.0,
        forage_threshold: 0.5,
        neural_seed: 42,
        color,
        max_health: 100.0,
        regeneration: 1.0,
        attack_speed: 2.0,
        food_mask,
        dietary_flexibility: 0.5,
        eye_count,
        eye_angles: [0.6, -0.6],
        eye_fov: 1.0,
        vision_range: 120.0,
        color_sensitivity: 0.3,
        sens_peak: 4.0,
        sens_width: 2.0,
        sens_strength: 0.8,
        mark_peak: 4.0,
        mark_width: 2.0,
        mark_strength: 0.5,
        oscillator_period: 10.0,
        attack_power: 1.0,
        turn_rate: 2.0,
        maturation_period: 30.0,
        maternal_investment: 0.4,
    }
}

fn spawn_creatures(mut commands: Commands) {
    // Rows: herbivore, omnivore, carnivore. Columns vary body/segment/tail/fin
    // style and organ sizes so the contact sheet exercises every part variant.
    let diets: [(u8, [f32; 3], &str); 3] = [
        (FOOD_PLANT | FOOD_NUTRIENT, [0.25, 0.85, 0.35], "herbivore"),
        (FOOD_PLANT | FOOD_MEAT, [0.35, 0.65, 0.95], "omnivore"),
        (FOOD_MEAT, [0.9, 0.3, 0.25], "carnivore"),
    ];

    let mut index = 0usize;
    for (row, (food_mask, color, _label)) in diets.iter().enumerate() {
        for column in 0..8 {
            let body_style = (index % 4) as u8;
            let segment_style = (index % 3) as u8;
            let tail_style = (index % 4) as u8;
            let fin_style = (index % 3) as u8;
            let segment_count = index % 5;
            let segments = (0..segment_count)
                .map(|seg| {
                    let distance = seg as f32 + 1.0;
                    (-0.65 * distance, (1.0 - distance * 0.11).max(0.45))
                })
                .collect();
            let juvenile_scale = if column % 2 == 0 { 0.45 } else { 1.0 };
            let adult_size = 38.0 + (index * 73 % 256) as f32 / 255.0 * 37.0;
            let plan = BodyPlan {
                segments,
                tail_len: (index * 47 % 256) as f32 / 255.0 * 1.5,
                fin_size: (index * 89 % 256) as f32 / 255.0,
                gradient_dir: (index % 2) as f32,
                segment_metabolic_cost: segment_count as f32 * 0.1,
                mouth_size: 0.3 + row as f32 * 0.3,
                jaw_size: if row == 2 { 0.9 } else { 0.15 },
                gland_size: (index * 31 % 256) as f32 / 255.0,
                body_style,
                segment_style,
                tail_style,
                fin_style,
            };
            let eye_count = (index / 2) % 3;
            let phenotype = minimal_phenotype(*color, eye_count, *food_mask);
            let x = -710.0 + column as f32 * 215.0;
            let y = 300.0 - row as f32 * 280.0;
            commands.spawn((
                Creature,
                CreatureBodyPlan(plan),
                CreaturePhenotype(phenotype),
                Sprite {
                    color: evolution_sim::components::pigment(*color),
                    custom_size: Some(Vec2::new(
                        adult_size * juvenile_scale,
                        adult_size * 0.62 * juvenile_scale,
                    )),
                    ..default()
                },
                Transform::from_xyz(x, y, 0.0),
            ));
            index += 1;
        }
    }

    // Large showcase creature with full anatomy.
    let selected = commands
        .spawn((
            Position(Vec2::new(560., -390.)),
            BoundingBox {
                half_w: 90.,
                half_h: 55.,
            },
            Creature,
            CreatureBodyPlan(BodyPlan {
                segments: vec![(-0.65, 0.9), (-1.25, 0.75), (-1.75, 0.6), (-2.15, 0.5)],
                tail_len: 1.4,
                fin_size: 0.9,
                gradient_dir: 1.0,
                segment_metabolic_cost: 0.4,
                mouth_size: 0.8,
                jaw_size: 0.8,
                gland_size: 0.5,
                body_style: 1,
                segment_style: 1,
                tail_style: 1,
                fin_style: 2,
            }),
            CreaturePhenotype(minimal_phenotype(
                [0.7, 0.4, 0.95],
                2,
                FOOD_PLANT | FOOD_MEAT,
            )),
            Sprite {
                color: evolution_sim::components::pigment([0.35, 0.4, 0.95]),
                custom_size: Some(Vec2::new(180.0, 110.0)),
                ..default()
            },
            Transform::from_xyz(560.0, -390.0, 0.0),
        ))
        .id();
    commands.insert_resource(SelectedCreature(Some(selected)));
}
