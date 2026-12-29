//! Watch mode as a live fish tank. With the panels hidden the camera finds
//! animals worth a look, glides to them and says why. It moves the camera and
//! nothing else, and any hand on the controls takes over for a while.
use super::{hotkeys::world_input_enabled, layout::UiLayout, theme};
use crate::{
    camera::{ClearView, look_at},
    components::{Age, Creature, Position},
    creature_ai::{NeuralOutputs, motor},
    creature_inspect::FollowSelected,
    jointed::JointedBody,
    lineage::{Lineage, name},
    state::AppState,
};
use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

/// Seconds of real time that a scene lasts.
const SCENE: f32 = 14.0;
/// Seconds without a hand on the controls before the camera moves by itself.
const HANDS_OFF: f32 = 12.0;
/// How fast the camera closes in, as a share of the way each second.
const GLIDE: f32 = 1.3;
/// Lengths of the animal that fit across the height of the view.
const ROOM: f32 = 6.0;
/// An animal this young, in seconds, counts as newborn.
const NEWBORN: f32 = 30.0;
/// An output from which an animal means it.
const MEANT: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Newborn,
    Hunter,
    Oldest,
    Longest,
    Large,
    Common,
}

impl Why {
    const ALL: [Self; 6] = [
        Self::Newborn,
        Self::Hunter,
        Self::Oldest,
        Self::Longest,
        Self::Large,
        Self::Common,
    ];

    /// How well an animal fits, or nothing if it does not.
    fn fit(self, a: &Animal, kin: usize) -> Option<f32> {
        match self {
            Self::Newborn => (a.age < NEWBORN && a.line.parent != 0).then_some(-a.age),
            Self::Hunter => (a.attack > MEANT).then_some(a.attack),
            Self::Oldest => Some(a.age),
            Self::Longest => (a.line.generation > 0).then_some(a.line.generation as f32),
            Self::Large => Some(a.length),
            Self::Common => (kin > 1).then_some(kin as f32),
        }
    }

    fn text(self, a: &Animal, kin: usize) -> String {
        match self {
            Self::Newborn => "Just born".into(),
            Self::Hunter => "Ready to attack".into(),
            Self::Oldest => format!("The oldest animal alive, {}", age(a.age)),
            Self::Longest => format!(
                "Youngest of the longest line, generation {}",
                a.line.generation
            ),
            Self::Large => "The largest animal alive".into(),
            Self::Common => format!("One of the largest family, {kin} strong"),
        }
    }
}

fn age(seconds: f32) -> String {
    match seconds {
        s if s < 90.0 => format!("{s:.0} seconds"),
        s => format!("{:.0} minutes", s / 60.0),
    }
}

struct Animal {
    entity: Entity,
    line: Lineage,
    age: f32,
    attack: f32,
    length: f32,
}

/// The next scene after this reason that somebody fits, with somebody new if
/// there is a choice.
fn cast(animals: &[Animal], last: usize, seen: Option<Entity>) -> Option<(usize, Entity, String)> {
    let mut kin = std::collections::HashMap::<u64, usize>::new();
    for a in animals {
        *kin.entry(a.line.root).or_default() += 1;
    }
    let turns = (1..=Why::ALL.len()).map(|k| (last + k) % Why::ALL.len());
    let pick = |turn: usize, again: bool| {
        let why = Why::ALL[turn];
        let (_, a) = animals
            .iter()
            .filter_map(|a| Some((why.fit(a, kin[&a.line.root])?, a)))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.line.id.cmp(&a.1.line.id)))?;
        (again || seen != Some(a.entity)).then(|| (turn, a.entity, why.text(a, kin[&a.line.root])))
    };
    turns
        .clone()
        .find_map(|t| pick(t, false))
        .or_else(|| turns.clone().find_map(|t| pick(t, true)))
}

#[derive(Resource, Default)]
struct Tank {
    /// The animal in view, and whether it still lives.
    star: Option<(Entity, Lineage, bool)>,
    caption: String,
    turn: usize,
    left: f32,
    still: f32,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Tank>()
        .add_systems(OnEnter(AppState::InGame), |mut tank: ResMut<Tank>| {
            *tank = Tank::default();
        })
        .add_systems(
            Update,
            direct
                .run_if(in_state(AppState::InGame))
                .run_if(world_input_enabled),
        )
        .add_systems(
            EguiPrimaryContextPass,
            caption.run_if(in_state(AppState::InGame).and(resource_exists::<UiLayout>)),
        );
}

#[allow(clippy::type_complexity)]
fn direct(
    layout: Option<Res<UiLayout>>,
    follow: Option<Res<FollowSelected>>,
    mut tank: ResMut<Tank>,
    (time, keys, mouse, wheel): (
        Res<Time<Real>>,
        Res<ButtonInput<KeyCode>>,
        Res<ButtonInput<MouseButton>>,
        Res<AccumulatedMouseScroll>,
    ),
    (clear, window): (Res<ClearView>, Single<&Window>),
    animals: Query<
        (
            Entity,
            &Position,
            &Lineage,
            &Age,
            &JointedBody,
            Option<&NeuralOutputs>,
        ),
        With<Creature>,
    >,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    // Whoever follows an animal of their own keeps it.
    if !layout.is_some_and(|l| l.watch) || follow.is_some_and(|f| f.0) {
        if tank.star.is_some() || tank.still < HANDS_OFF {
            *tank = Tank {
                turn: tank.turn,
                still: HANDS_OFF,
                ..default()
            };
        }
        return;
    }
    let dt = time.delta_secs().min(0.1);
    // F2 itself began this, and keys that leave the camera alone do not count.
    let hands = wheel.delta.y != 0.0
        || mouse.pressed(MouseButton::Left)
        || keys.any_pressed([
            KeyCode::KeyW,
            KeyCode::KeyA,
            KeyCode::KeyS,
            KeyCode::KeyD,
            KeyCode::KeyH,
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::Equal,
            KeyCode::Minus,
            KeyCode::NumpadAdd,
            KeyCode::NumpadSubtract,
        ]);
    if hands {
        (tank.still, tank.left, tank.star) = (0.0, 0.0, None);
        return;
    }
    tank.still += dt;
    if tank.still < HANDS_OFF {
        return;
    }
    tank.left -= dt;
    if let Some((star, _, alive)) = &mut tank.star
        && *alive
        && !animals.contains(*star)
    {
        *alive = false;
        tank.caption = "It has died".into();
        tank.left = tank.left.min(4.0);
    }
    if tank.left <= 0.0 {
        let all: Vec<Animal> = animals
            .iter()
            .map(|(entity, _, line, age, body, outputs)| Animal {
                entity,
                line: *line,
                age: age.0,
                attack: outputs.map_or(0.0, |o| o.values[motor::ATTACK]),
                length: body.length(),
            })
            .collect();
        let seen = tank.star.map(|s| s.0);
        let Some((turn, star, text)) = cast(&all, tank.turn, seen) else {
            tank.star = None;
            return;
        };
        let line = all.iter().find(|a| a.entity == star).map(|a| a.line);
        tank.star = line.map(|line| (star, line, true));
        (tank.turn, tank.caption, tank.left) = (turn, text, SCENE);
    }
    let Some((star, ..)) = tank.star else { return };
    let Ok((_, at, _, _, body, _)) = animals.get(star) else {
        return;
    };
    let (transform, projection) = &mut *camera;
    let Projection::Orthographic(lens) = &mut **projection else {
        return;
    };
    let window = window.size();
    let wanted = (body.length() * ROOM / window.y.max(1.0)).clamp(0.05, 0.4);
    let share = 1.0 - (-GLIDE * dt).exp();
    lens.scale *= (wanted / lens.scale).powf(share);
    let to = look_at(at.0, window, clear.0, lens.scale);
    // It keeps up with a swimmer even at ten times the speed.
    let here = transform.translation.truncate();
    let view = window.y * lens.scale;
    let hurry = 1.0 + 3.0 * (here.distance(to) / view).min(1.0);
    let share = 1.0 - (-GLIDE * hurry * dt).exp();
    transform.translation = here.lerp(to, share).extend(transform.translation.z);
}

fn caption(mut contexts: EguiContexts, tank: Res<Tank>, layout: Res<UiLayout>) {
    let Some((_, line, _)) = tank.star.filter(|_| layout.watch) else {
        return;
    };
    let Ok(ctx) = contexts.ctx_mut() else { return };
    egui::Area::new(egui::Id::new("tank_caption"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(36.0, -34.0))
        .interactable(false)
        .show(ctx, |ui| {
            theme::glass().show(ui, |ui| {
                let colors = theme::ThemeColors::load();
                ui.horizontal(|ui| {
                    super::markers::dot(ui, line.root);
                    ui.weak(format!("{} family", name(line.root)));
                });
                let text = egui::RichText::new(&tank.caption)
                    .size(20.0)
                    .color(colors.text);
                ui.add(egui::Label::new(text).extend());
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn animal(n: u32, root: u64, generation: u32, age: f32) -> Animal {
        Animal {
            entity: Entity::from_raw_u32(n).unwrap(),
            line: Lineage {
                id: u64::from(n),
                root,
                parent: u64::from(generation > 0),
                generation,
                ..default()
            },
            age,
            attack: 0.0,
            length: 10.0 + n as f32,
        }
    }

    #[test]
    fn scenes_take_turns_and_change_the_star() {
        assert!(cast(&[], 0, None).is_none());
        let all = [
            animal(1, 1, 0, 900.0),
            animal(2, 1, 1, 200.0),
            animal(3, 2, 6, 5.0),
        ];
        let (mut turn, mut star) = (Why::ALL.len() - 1, None);
        let mut told = Vec::new();
        for _ in 0..12 {
            let (next, who, _) = cast(&all, turn, star).unwrap();
            assert_ne!(Some(who), star);
            (turn, star) = (next, Some(who));
            told.push(Why::ALL[turn]);
        }
        assert_eq!(told[0], Why::Newborn);
        assert!(told.contains(&Why::Oldest));
        assert!(!told.contains(&Why::Hunter), "nobody attacks");
        // A lone animal stays in view.
        let alone = [animal(1, 1, 0, 900.0)];
        assert!(cast(&alone, 0, Some(alone[0].entity)).is_some());
    }
}
