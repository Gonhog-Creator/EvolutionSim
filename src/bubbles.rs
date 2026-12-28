//! Gas that rises from seeps and vents. Only for the eye: bubbles have random
//! numbers of their own, and nothing in the simulation reads them.
use crate::{
    config::Settings,
    currents::Currents,
    state::{AppState, Paused, SimSpeed, SystemTimings},
    world::{WorldGrid, flags},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use rand::{RngExt, SeedableRng, rngs::StdRng};

/// Bubbles of one stream, and the most of all streams together.
const STREAM: usize = 24;
const MOST: usize = 384;
/// Tiles a bubble rises in a second of simulated time.
const RISE: f32 = 1.6;

#[derive(Component)]
pub(crate) struct Bubble {
    /// Place in `mouths`, counted round if there are fewer.
    stream: usize,
    age: f32,
    life: f32,
    /// Width in tiles.
    size: f32,
    phase: f32,
}

/// Where gas comes out, in world units.
#[derive(Default)]
pub(crate) struct Mouths(Vec<Vec2>);

impl Mouths {
    fn find(grid: &WorldGrid, world: Vec2) -> Self {
        let tile = world / Vec2::new(grid.width as f32, grid.height as f32);
        let gassy = flags::COLD_VENT | flags::HOT_VENT;
        let tiles = grid.export_tiles().2.iter().enumerate();
        let all: Vec<Vec2> = tiles
            .filter(|(_, t)| t.kind.is_water() && t.terrain_flags & gassy != 0)
            .map(|(i, _)| {
                let at = Vec2::new((i % grid.width) as f32, (i / grid.width) as f32) + 0.5;
                Vec2::new(at.x, -at.y) * tile + Vec2::new(-0.5, 0.5) * world
            })
            .collect();
        // Too many streams would look like a curtain, so thin them out evenly.
        let step = (all.len() * STREAM).div_ceil(MOST).max(1);
        Self(all.into_iter().step_by(step).collect())
    }
}

/// A thin bright rim, a clear middle and one highlight.
fn bubble_image() -> Image {
    const SIZE: u32 = 48;
    let data = (0..SIZE * SIZE)
        .flat_map(|i| {
            let p = (Vec2::new((i % SIZE) as f32, (i / SIZE) as f32) + 0.5) / SIZE as f32 * 2. - 1.;
            let r = p.length();
            let soft = |low: f32, high: f32| ((r - low) / (high - low)).clamp(0., 1.);
            let rim = soft(0.55, 0.86) * (1. - soft(0.88, 0.98));
            // Image rows grow downwards, so the light comes from negative y.
            let shine = (1. - p.distance(Vec2::new(-0.36, -0.40)) / 0.24).max(0.);
            let lower = (1. - p.distance(Vec2::new(0.34, 0.42)) / 0.30).max(0.) * 0.4;
            let body = 0.10 * (1. - soft(0.85, 0.95));
            let alpha = (body + 0.75 * rim + shine.sqrt() + lower).min(1.);
            [255, 255, 255, (alpha * 255.) as u8]
        })
        .collect();
    let size = Extent3d {
        width: SIZE,
        height: SIZE,
        depth_or_array_layers: 1,
    };
    Image::new(
        size,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn begin(bubble: &mut Bubble, at: &mut Transform, mouth: Vec2, tile: Vec2, rng: &mut StdRng) {
    bubble.age = 0.;
    bubble.life = rng.random_range(7.0..16.0);
    // Mostly small ones.
    bubble.size = 0.10 + 0.22 * rng.random::<f32>().powi(2);
    bubble.phase = rng.random_range(0.0..std::f32::consts::TAU);
    let off = Vec2::new(rng.random_range(-0.14..0.14), -0.4);
    at.translation = (mouth + off * tile).extend(crate::world_mesh::ADRIFT_Z);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn rise(
    mut commands: Commands,
    time: Res<Time>,
    pace: (Res<Paused>, Res<SimSpeed>),
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    currents: Option<Res<Currents>>,
    images: Option<ResMut<Assets<Image>>>,
    mut bubbles: Query<(&mut Bubble, &mut Transform, &mut Sprite)>,
    (mut mouths, mut image, mut looked): (Local<Mouths>, Local<Option<Handle<Image>>>, Local<f32>),
    mut random: Local<Option<StdRng>>,
    mut timings: ResMut<SystemTimings>,
) {
    let begun = std::time::Instant::now();
    let Some(mut images) = images else { return };
    if pace.0.0 && !bubbles.is_empty() {
        return;
    }
    let rng = random.get_or_insert_with(|| StdRng::seed_from_u64(0xB_0BB1E));
    let dt = time.delta_secs() * pace.1.0;
    let world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let tile = world / Vec2::new(grid.width as f32, grid.height as f32);
    // Another ocean can be opened and rock can be repainted.
    *looked += time.delta_secs();
    if bubbles.is_empty() || *looked > 5. {
        *looked = 0.;
        *mouths = Mouths::find(&grid, world);
    }
    let count = mouths.0.len();
    if count == 0 {
        for (_, _, mut sprite) in &mut bubbles {
            sprite.color = Color::NONE;
        }
        return;
    }
    if bubbles.is_empty() {
        let image = image.get_or_insert_with(|| images.add(bubble_image()));
        for n in 0..(count * STREAM).min(MOST) {
            let mut bubble = Bubble {
                stream: n,
                age: 0.,
                life: 1.,
                size: 0.1,
                phase: 0.,
            };
            let mut at = Transform::default();
            begin(&mut bubble, &mut at, mouths.0[n % count], tile, rng);
            // The first ones leave one after another.
            bubble.age = -bubble.life * rng.random::<f32>();
            commands.spawn((
                bubble,
                at,
                Sprite {
                    image: image.clone(),
                    color: Color::NONE,
                    custom_size: Some(Vec2::ONE),
                    ..default()
                },
                DespawnOnExit(AppState::InGame),
            ));
        }
    }
    for (mut bubble, mut at, mut sprite) in &mut bubbles {
        bubble.age += dt;
        if bubble.age < 0. {
            continue;
        }
        let here = at.translation.truncate();
        let water = currents.as_ref().map_or(Vec2::ZERO, |c| c.at(here, world));
        // Large bubbles rise faster, and all of them swing from side to side.
        let up = RISE * (0.6 + 2.2 * bubble.size);
        let swing = (bubble.age * 5. + bubble.phase).cos() * 0.35;
        // Whole tiles must not be skipped at high speed.
        let step = ((water + Vec2::new(swing, up) * tile) * dt).clamp(-tile * 0.9, tile * 0.9);
        let next = here + step;
        let stopped = grid.is_blocked_at(next, world.x, world.y);
        if stopped || bubble.age >= bubble.life {
            let mouth = mouths.0[bubble.stream % count];
            begin(&mut bubble, &mut at, mouth, tile, rng);
            // A pause, so that streams come in bursts.
            bubble.age = -rng.random_range(0.0..2.0);
            sprite.color = Color::NONE;
            continue;
        }
        at.translation = next.extend(at.translation.z);
        // The gas dissolves on the way, so a bubble shrinks and pales.
        let left = 1. - bubble.age / bubble.life;
        let shown = (bubble.age * 3.).min(1.) * left.sqrt();
        sprite.color = Color::srgba(0.86, 0.96, 1., 0.85 * shown);
        sprite.custom_size = Some(tile * bubble.size * (0.5 + 0.5 * left));
    }
    timings.record("bubbles", begun.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{first_sea::Shape, world_gen::Map};

    #[test]
    fn gas_comes_only_out_of_seeps_and_vents() {
        for seed in [42, 7, 314] {
            let map = Map::FirstSea(Shape::Volcano);
            let grid = map.generate(seed, map.width(120), 120);
            let world = Vec2::new(grid.width as f32, grid.height as f32) * 20.;
            let mouths = Mouths::find(&grid, world);
            assert!(!mouths.0.is_empty() && mouths.0.len() * STREAM <= MOST);
            for at in mouths.0 {
                let (x, y) = grid.world_to_tile(at, world.x, world.y);
                let tile = grid.tile(x, y);
                assert!(tile.kind.is_water());
                assert!(tile.terrain_flags & (flags::COLD_VENT | flags::HOT_VENT) != 0);
            }
        }
    }

    #[test]
    fn bubbles_rise_through_water_and_never_enter_rock() {
        let mut app = crate::testing::generated_ocean(42);
        app.init_resource::<Assets<Image>>()
            .insert_resource(Paused(false))
            .insert_resource(SimSpeed(10.));
        app.add_systems(PostUpdate, rise);
        let mut highest = 0_f32;
        for _ in 0..600 {
            app.update();
            let world = app.world_mut();
            let mut bubbles = world.query::<(&Bubble, &Transform)>();
            let grid = world.resource::<WorldGrid>();
            let sim = &world.resource::<Settings>().simulation;
            let size = Vec2::new(sim.world_width, sim.world_height);
            assert!(bubbles.iter(world).len() <= MOST);
            for (bubble, at) in bubbles.iter(world) {
                highest = highest.max(bubble.age);
                let at = at.translation.truncate();
                assert!(!grid.is_blocked_at(at, size.x, size.y), "{at}");
            }
        }
        assert!(highest > 3.);
    }
}
