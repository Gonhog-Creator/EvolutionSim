//! The film that cells spin where they hold on to rock. Films of neighbours run
//! together into a mat. Only for the eye: nothing in the simulation reads them,
//! and cells carry no mark of them, which could change the order they live in.
use crate::components::Position;
use crate::{
    config::Settings,
    microbes::Cell,
    state::{AppState, Paused, SimSpeed, SystemTimings},
    world::WorldGrid,
};
use bevy::{
    asset::RenderAssetUsages,
    platform::collections::HashSet,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use rand::{RngExt, SeedableRng, rngs::StdRng};

/// Simulated seconds in which a film spreads and in which it wears off.
const SPREADS: f32 = 20.;
const WEARS: f32 = 8.;
/// Length and height of a film on rock, in world units.
const FILM: Vec2 = Vec2::new(26., 10.);
/// On the rock, whose drawn edge may lie on either side of the cells, and under
/// all that swims.
const FILM_Z: f32 = 0.02;
const _: () = assert!(crate::world_mesh::ROCK_Z < FILM_Z);
/// Shapes in the atlas, side by side, and the size of one in pixels.
const SHAPES: u32 = 4;
const SIZE: UVec2 = UVec2::new(192, 64);

#[derive(Component)]
pub(crate) struct Film {
    cell: Entity,
    /// From 0 to 1.
    grown: f32,
    size: Vec2,
}

/// The way out of the rock that a cell at `at` touches.
fn away_from_rock(grid: &WorldGrid, at: Vec2, world: Vec2) -> Option<Vec2> {
    let solid = |side: &Vec2| {
        let (x, y) = grid.world_to_tile(at + *side * 1.5, world.x, world.y);
        grid.tile(x, y).kind.is_solid()
    };
    let sides = [Vec2::NEG_Y, Vec2::NEG_X, Vec2::X, Vec2::Y];
    let sum: Vec2 = sides.iter().filter(|s| solid(s)).map(|s| -*s).sum();
    // Rock on two opposite sides leaves the first of them.
    let first = sides.iter().find(|s| solid(s)).map(|s| -*s);
    first.map(|first| sum.try_normalize().unwrap_or(first))
}

/// Low slimy cushions of many round lobes, with a wet shine along the top.
fn film_atlas() -> Image {
    let mut data = vec![0_u8; (SHAPES * SIZE.x * SIZE.y * 4) as usize];
    let mut rng = StdRng::seed_from_u64(0xF117);
    // Pixels are square, so all lengths are in heights of the film.
    let wide = SIZE.x as f32 / SIZE.y as f32;
    for shape in 0..SHAPES {
        // Large lobes in the middle, small ones at the ends.
        let lobes: Vec<Vec3> = (0..34)
            .map(|i| {
                let across = (i as f32 + rng.random_range(0.0..1.0)) / 34. * 2. - 1.;
                let thick = (1. - across * across).max(0.);
                let radius = rng.random_range(0.10..0.24) * (0.45 + 0.55 * thick);
                let up = rng.random_range(0.0..0.62) * thick;
                Vec3::new((across * 0.94 + 1.) * 0.5 * wide, up, radius)
            })
            .collect();
        // Smooth height of the slime above the picture at a point.
        let height = |p: Vec2| -> f32 {
            let sum = lobes.iter().map(|l| {
                // Below a lobe the cushion is full down to the rock.
                let d = Vec2::new(p.x - l.x, (p.y - l.y).max(0.));
                (-1.6 * d.length_squared() / (l.z * l.z)).exp()
            });
            sum.sum::<f32>()
        };
        for y in 0..SIZE.y {
            for x in 0..SIZE.x {
                let at = Vec2::new(x as f32 + 0.5, (SIZE.y - y) as f32 - 0.5) / SIZE.y as f32;
                let here = height(at);
                let cover = ((here - 0.35) / 0.25).clamp(0., 1.);
                let e = 0.02;
                let bulge = |p: Vec2| (height(p) - 0.35).max(0.).sqrt().min(1.4);
                let slope = Vec2::new(
                    bulge(at + Vec2::X * e) - bulge(at - Vec2::X * e),
                    bulge(at + Vec2::Y * e) - bulge(at - Vec2::Y * e),
                ) / (2. * e)
                    * 0.22;
                let normal = Vec3::new(-slope.x, -slope.y, 1.).normalize();
                let light = normal.dot(Vec3::new(-0.35, 0.62, 0.70)).max(0.);
                let shade = 0.30 + 0.45 * light + 0.45 * light.powi(18);
                let i = ((y * SHAPES * SIZE.x + shape * SIZE.x + x) * 4) as usize;
                let grey = (shade.min(1.) * 255.) as u8;
                // It thins out where it creeps over the rock.
                let foot = (at.y / 0.40).clamp(0., 1.);
                let alpha = cover * foot * foot * (3. - 2. * foot) * (0.70 + 0.25 * light);
                data[i..i + 4].copy_from_slice(&[grey, grey, grey, (alpha * 255.) as u8]);
            }
        }
    }
    Image::new(
        Extent3d {
            width: SHAPES * SIZE.x,
            height: SIZE.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn grow_films(
    mut commands: Commands,
    time: Res<Time>,
    pace: (Res<Paused>, Res<SimSpeed>),
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    images: Option<ResMut<Assets<Image>>>,
    cells: Query<(Entity, &Cell, &Position, &Sprite), Without<Film>>,
    mut films: Query<(Entity, &mut Film, &mut Sprite)>,
    mut covered: Local<HashSet<Entity>>,
    mut atlas: Local<Option<Handle<Image>>>,
    mut timings: ResMut<SystemTimings>,
) {
    let begun = std::time::Instant::now();
    let Some(mut images) = images else { return };
    let dt = if pace.0.0 {
        0.
    } else {
        time.delta_secs() * pace.1.0
    };
    covered.clear();
    for (entity, mut film, mut sprite) in &mut films {
        let holds = cells.get(film.cell).ok().filter(|c| c.1.held);
        let step = if holds.is_some() {
            covered.insert(film.cell);
            dt / SPREADS
        } else {
            -dt / WEARS
        };
        let grown = (film.grown + step).clamp(0., 1.);
        if holds.is_none() && grown == 0. {
            commands.entity(entity).try_despawn();
        } else if grown != film.grown {
            film.grown = grown;
            let ease = grown * (2. - grown);
            sprite.custom_size = Some(film.size * (0.35 + 0.65 * ease));
            sprite.color.set_alpha(ease);
        }
    }
    let world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    for (entity, cell, at, look) in &cells {
        if !cell.held || covered.contains(&entity) {
            continue;
        }
        let Some(up) = away_from_rock(&grid, at.0, world) else {
            continue;
        };
        let image = atlas.get_or_insert_with(|| images.add(film_atlas()));
        // Its number decides its shape, so a film looks the same after loading.
        let mut rng = StdRng::seed_from_u64(cell.id);
        let left = (rng.random_range(0..SHAPES) * SIZE.x) as f32;
        let size = FILM * rng.random_range(0.75..1.25);
        // An ocean that opens has its mats already.
        let grown = f32::from(u8::from(pace.0.0));
        let tint = look.color.to_linear() * 0.62;
        // The foot creeps a little over the rock.
        let middle = at.0 + up * (size.y * 0.5 - 4.5);
        commands.spawn((
            Film {
                cell: entity,
                grown,
                size,
            },
            Sprite {
                image: image.clone(),
                rect: Some(Rect::new(left, 0., left + SIZE.x as f32, SIZE.y as f32)),
                color: Color::from(tint).with_alpha(grown),
                custom_size: Some(size * (0.35 + 0.65 * grown)),
                flip_x: rng.random(),
                ..default()
            },
            Transform::from_translation(middle.extend(FILM_Z))
                .with_rotation(Quat::from_rotation_arc_2d(Vec2::Y, up)),
            DespawnOnExit(AppState::InGame),
        ));
    }
    timings.record("mats", begun.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::TileKind;

    #[test]
    fn a_film_turns_away_from_the_rock_it_lies_on() {
        let world = Vec2::splat(200.);
        let mut grid = WorldGrid::new(10, 10);
        for y in 0..10 {
            for x in 0..10 {
                grid.tile_mut(x, y).kind = TileKind::Water;
            }
        }
        grid.tile_mut(5, 5).kind = TileKind::Stone;
        // The stone covers 0 to 20 across and -20 to 0 up.
        for (at, up) in [
            (Vec2::new(10., 1.), Vec2::Y),
            (Vec2::new(10., -21.), Vec2::NEG_Y),
            (Vec2::new(-1., -10.), Vec2::NEG_X),
            (Vec2::new(21., -10.), Vec2::X),
        ] {
            assert_eq!(away_from_rock(&grid, at, world), Some(up));
        }
        assert_eq!(away_from_rock(&grid, Vec2::new(-50., 50.), world), None);
        // Between two rocks there is still one way to lie.
        grid.tile_mut(5, 3).kind = TileKind::Stone;
        grid.tile_mut(5, 4).kind = TileKind::Water;
        let up = away_from_rock(&grid, Vec2::new(10., 1.), world).unwrap();
        assert!(up.is_normalized());
    }
}
