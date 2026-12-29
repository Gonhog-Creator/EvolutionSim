//! Show the player where life is: when an ocean opens, and whenever H is
//! pressed. It moves the camera and nothing else.
use crate::{
    camera::{ClearView, look_at},
    components::{Creature, Microbe, Position},
    creature_inspect::FollowSelected,
    state::AppState,
    ui::hotkeys::world_input_enabled,
};
use bevy::prelude::*;

/// Camera scale of the close view. A cell is easily seen, and a pool fits.
const CLOSE: f32 = 0.5;
/// Side of a square in which life is counted, in world units.
const SQUARE: f32 = 100.;
/// An animal draws the eye like this many cells.
const ANIMAL: u32 = 3;

/// The next frame with life in it is where the ocean opens.
#[derive(Resource, Default)]
struct Opening(bool);

pub(super) fn install(app: &mut App) {
    app.init_resource::<Opening>()
        .add_systems(OnEnter(AppState::InGame), |mut o: ResMut<Opening>| {
            o.0 = true;
        })
        .add_systems(
            Update,
            show_life
                .run_if(in_state(AppState::InGame))
                .run_if(is_opening.or(asked.and(world_input_enabled))),
        );
}

fn is_opening(opening: Res<Opening>) -> bool {
    opening.0
}

fn asked(keys: Res<ButtonInput<KeyCode>>) -> bool {
    keys.just_pressed(KeyCode::KeyH)
}

/// Middle of the life in the view of this size that holds the most of it.
fn liveliest(life: &[(Vec2, u32)], view: Vec2) -> Option<Vec2> {
    let square = |p: Vec2| (p / SQUARE).floor().as_ivec2();
    let mut squares = std::collections::BTreeMap::<(i32, i32), (u32, Vec2)>::new();
    for (at, weight) in life {
        let s = square(*at);
        let sum = squares.entry((s.x, s.y)).or_default();
        sum.0 += weight;
        sum.1 += *at * *weight as f32;
    }
    let reach = (view * 0.5 / SQUARE).as_ivec2();
    let around = |(x, y): (i32, i32)| {
        let mut all = (0, Vec2::ZERO);
        for i in x - reach.x..=x + reach.x {
            for (_, s) in squares.range((i, y - reach.y)..=(i, y + reach.y)) {
                all = (all.0 + s.0, all.1 + s.1);
            }
        }
        all
    };
    let best = squares.keys().map(|k| around(*k)).max_by_key(|s| s.0)?;
    Some(best.1 / best.0 as f32)
}

#[allow(clippy::type_complexity)]
fn show_life(
    mut opening: ResMut<Opening>,
    follow: Option<ResMut<FollowSelected>>,
    clear: Res<ClearView>,
    window: Single<&Window>,
    life: Query<(&Position, Has<Creature>), Or<(With<Creature>, With<Microbe>)>>,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let life: Vec<_> = life
        .iter()
        .map(|(p, animal)| (p.0, if animal { ANIMAL } else { 1 }))
        .collect();
    let window = window.size();
    let Some(at) = liveliest(&life, window * clear.0.size() * CLOSE) else {
        return;
    };
    opening.0 = false;
    if let Some(mut follow) = follow {
        follow.0 = false;
    }
    let (transform, projection) = &mut *camera;
    if let Projection::Orthographic(ortho) = &mut **projection {
        ortho.scale = CLOSE;
    }
    let to = look_at(at, window, clear.0, CLOSE);
    transform.translation = to.extend(transform.translation.z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_with_most_life_is_found_and_animals_count_more() {
        let view = Vec2::new(800., 450.);
        assert_eq!(liveliest(&[], view), None);
        let crowd = |x: f32, n: usize, w| (0..n).map(move |i| (Vec2::new(x + i as f32, 40.), w));
        // Twenty cells spread over two squares beat twelve in one.
        let mut life: Vec<_> = crowd(-900., 12, 1).collect();
        life.extend(crowd(890., 20, 1));
        let at = liveliest(&life, view).unwrap();
        assert!((at - Vec2::new(899.5, 40.)).length() < 0.01, "{at}");
        // Four animals among the twelve tip it.
        life.extend(crowd(-900., 4, ANIMAL));
        assert!(liveliest(&life, view).unwrap().x < -890.);
    }

    #[test]
    fn an_ocean_opens_on_life_once_and_then_leaves_the_camera_alone() {
        let mut app = App::new();
        app.init_resource::<Opening>()
            .init_resource::<ClearView>()
            .add_systems(Update, show_life.run_if(is_opening));
        app.world_mut().resource_mut::<Opening>().0 = true;
        app.world_mut().spawn(Window::default());
        let camera = app.world_mut().spawn((
            Camera2d,
            Transform::default(),
            Projection::Orthographic(OrthographicProjection::default_2d()),
        ));
        let camera = camera.id();
        let place = |app: &App| app.world().get::<Transform>(camera).unwrap().translation.x;
        // Nothing lives yet, so it waits.
        app.update();
        assert_eq!(place(&app), 0.);
        app.world_mut()
            .spawn((Microbe, Position(Vec2::new(500., 0.))));
        app.update();
        assert_eq!(place(&app), 500.);
        app.world_mut()
            .get_mut::<Transform>(camera)
            .unwrap()
            .translation
            .x = 20.;
        app.update();
        assert_eq!(place(&app), 20.);
    }
}
