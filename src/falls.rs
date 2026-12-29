//! Food falls: a large dead animal from far above, which the player pays for.
//! It is a carcass like any other, only larger. See `docs/research/carcasses.md`.
use crate::{
    analytics::AnalyticsData,
    budget::ADULT_TISSUE,
    carcass::Carcass,
    components::*,
    config::Settings,
    genome::Genome,
    jointed::{JointedBody, JointedWorld},
    ledger::{Meter, Pool},
    state::AppState,
    world::WorldGrid,
};
use bevy::prelude::*;
use rand::SeedableRng;

/// Length compared with a body of the same genes that grew up here. An animal
/// of 4 cm becomes one of 24 cm.
pub const LARGER: f32 = 6.0;

/// Falls that are paid for at the next step, by place and price.
#[derive(Resource, Default)]
pub struct Falling(pub Vec<(Vec2, u64)>);

/// What became of falls, for the interface. Not saved.
#[derive(Resource, Default)]
pub struct Gone(pub Vec<f32>);

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Falling>()
        .init_resource::<Gone>()
        .add_systems(
            FixedUpdate,
            sink_falls
                .before(crate::sim::OceanPhase::Water)
                .run_if(crate::state::sim_active)
                .run_if(|falls: Res<Falling>| !falls.0.is_empty()),
        );
}

/// The body of fall number `count` in the ocean of this seed. Its genes are as
/// random as those of a founder, and take nothing from the ocean's own stream.
pub fn body(seed: u64, count: u32) -> (Genome, JointedBody) {
    let mixed = seed ^ (u64::from(count) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let genome = Genome::from_rng(&mut rand_chacha::ChaCha8Rng::seed_from_u64(mixed));
    let mut body = JointedBody::new(&genome, 0.0);
    body.enlarge(LARGER);
    (genome, body)
}

/// Whether the whole body has open water around it here.
pub fn fits(body: &JointedBody, at: Vec2, grid: &WorldGrid, size: (f32, f32)) -> bool {
    body.joints().windows(2).all(|link| {
        (0..=8).all(|i| {
            let p = at + link[0].lerp(link[1], i as f32 / 8.0);
            let inside = p.x.abs() < size.0 * 0.5 && p.y.abs() < size.1 * 0.5;
            let (x, y) = grid.world_to_tile(p, size.0, size.1);
            inside && grid.tile(x, y).kind.is_water()
        })
    })
}

fn sink_falls(
    mut falls: ResMut<Falling>,
    mut commands: Commands,
    mut analytics: ResMut<AnalyticsData>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    jointed: Option<Res<JointedWorld>>,
    mut meter: Meter,
) {
    let analytics = &mut *analytics;
    let sim = &settings.simulation;
    let size = (sim.world_width, sim.world_height);
    for (at, price) in std::mem::take(&mut falls.0) {
        let (genome, body) = body(sim.seed, analytics.discoveries.falls());
        if !jointed.as_ref().is_some_and(|j| j.0)
            || !fits(&body, at, &grid, size)
            || !analytics.discoveries.pay_fall(&analytics.journal, price)
        {
            continue;
        }
        let ph = genome.decode();
        // The ocean is one body deep, so food grows with the area of its side.
        let flesh = ADULT_TISSUE * ph.size.powf(0.75) * LARGER * LARGER;
        let carcass = Carcass::enlarged(&body, flesh, LARGER);
        meter.change(Pool::Meat, "food fall", 0.0, carcass.left());
        let (x, y) = grid.world_to_tile(at, size.0, size.1);
        analytics.journal.food_fell(grid.tile(x, y).biome);
        commands.spawn((
            // Mouths take bites as large as from a body of their own size.
            carcass.food(8.0 * ph.size),
            carcass,
            CreaturePhenotype(ph),
            CreatureGenome(genome),
            body,
            Position(at),
            Velocity(Vec2::ZERO),
            Transform::from_translation(at.extend(1.0)),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{Ledger, audit_chamber};
    use crate::world::TileKind;

    /// Still water of 20 °C with this many points to spend.
    fn chamber(points: f64) -> App {
        let mut app = App::new();
        let mut grid = WorldGrid::new(120, 120);
        for i in 0..120 * 120 {
            let tile = grid.tile_mut(i % 120, i / 120);
            (tile.kind, tile.temperature, tile.nutrients) = (TileKind::Water, 20.0, 0.0);
        }
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f64(1.0 / 60.0));
        let mut analytics = AnalyticsData::default();
        analytics.discoveries.steady = points;
        app.insert_resource(grid)
            .insert_resource(time)
            .insert_resource(analytics)
            .insert_resource(Settings::default())
            .insert_resource(JointedWorld(true))
            .init_resource::<Falling>()
            .init_resource::<Gone>()
            .add_systems(Update, (sink_falls, crate::carcass::carcass_system).chain());
        audit_chamber(&mut app);
        app
    }

    fn drop_one(app: &mut App, at: Vec2) -> Option<(f32, f32)> {
        let price = app
            .world()
            .resource::<AnalyticsData>()
            .discoveries
            .fall_price();
        app.world_mut()
            .resource_mut::<Falling>()
            .0
            .push((at, price));
        app.update();
        app.world().resource::<Ledger>().assert_balanced();
        let world = app.world_mut();
        let mut all = world.query::<(&Carcass, &JointedBody)>();
        all.iter(world).last().map(|(c, b)| (c.left(), b.span()))
    }

    #[test]
    fn a_fall_is_paid_for_sinks_and_rots_slowly_with_every_unit_accounted_for() {
        let mut app = chamber(10.0);
        let (flesh, span) = drop_one(&mut app, Vec2::new(0.0, 900.0)).unwrap();
        let small = JointedBody::new(&body(42, 0).0, 0.0).span();
        assert!((span / small - LARGER).abs() < 0.2, "{span} {small}");
        let found = &app.world().resource::<AnalyticsData>().discoveries;
        let journal = &app.world().resource::<AnalyticsData>().journal;
        assert_eq!(
            (found.left(journal), found.falls(), found.fall_price()),
            (0, 1, 15)
        );
        // Broke, so nothing more comes down.
        drop_one(&mut app, Vec2::ZERO);
        let falls = app.world().resource::<AnalyticsData>().discoveries.falls();
        assert_eq!(falls, 1);
        for _ in 0..3600 {
            app.update();
            app.world().resource::<Ledger>().assert_balanced();
        }
        let world = app.world_mut();
        let (carcass, at) = world
            .query::<(&Carcass, &Position)>()
            .single(world)
            .unwrap();
        // A minute is a sixth of its mean life, and a whole one of a small body.
        let due = flesh * (-1.0 / LARGER).exp();
        assert!(
            (carcass.left() / due - 1.0).abs() < 0.01,
            "{} {due}",
            carcass.left()
        );
        assert!(at.0.y < 700.0, "{at:?}");
        assert!(carcass.eaten() < 1e-3, "{}", carcass.eaten());
    }

    #[test]
    fn falls_need_room_and_differ_from_one_another() {
        let mut app = chamber(100.0);
        assert!(drop_one(&mut app, Vec2::new(1199.0, 0.0)).is_none());
        let first = body(42, 0).0.to_bytes();
        assert_eq!(first, body(42, 0).0.to_bytes());
        assert_ne!(first, body(42, 1).0.to_bytes());
        assert_ne!(first, body(43, 0).0.to_bytes());
    }

    /// SEED, MINUTES, and FALL, the minute after which one comes down where most
    /// animals live. Rules as in `testing::generated_ocean`.
    #[test]
    #[ignore = "measurement"]
    fn fall_trial() {
        let number = |name: &str, other: u64| {
            std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap())
        };
        let (seed, minutes, fall) = (number("SEED", 42), number("MINUTES", 14), number("FALL", 0));
        let mut app = crate::testing::generated_ocean(seed);
        for minute in 1..=minutes {
            let begun = std::time::Instant::now();
            for _ in 0..3600 {
                app.update();
                app.world().resource::<Ledger>().assert_balanced();
            }
            let took = begun.elapsed().as_secs_f64() * 1000.0 / 3600.0;
            let world = app.world_mut();
            let mut animals = world.query_filtered::<&Position, With<Creature>>();
            let places: Vec<Vec2> = animals.iter(world).map(|p| p.0).collect();
            let plants = world
                .query_filtered::<(), With<Plant>>()
                .iter(world)
                .count();
            let mut falls = world.query::<&Carcass>();
            let large = falls.iter(world).find(|c| c.larger > 1.0);
            let state = large.map_or([-1.0; 2], |c| [c.left(), c.eaten()]);
            let gone = world.resource::<Gone>().0.first().copied().unwrap_or(-1.0);
            let families = &world.resource::<AnalyticsData>().families;
            println!(
                "{seed},{fall},{minute},{},{},{plants},{:.0},{:.3},{gone:.3},{took:.2}",
                places.len(),
                families.descendants,
                state[0],
                state[1]
            );
            if minute == fall {
                let sim = world.resource::<Settings>().simulation.clone();
                let grid = world.resource::<WorldGrid>();
                let (_, shape) = body(sim.seed, 0);
                let size = (sim.world_width, sim.world_height);
                let near = |p: Vec2| places.iter().filter(|q| q.distance(p) < 200.0).count();
                let at = places
                    .iter()
                    .map(|p| *p + Vec2::Y * 60.0)
                    .filter(|p| fits(&shape, *p, grid, size))
                    .max_by_key(|p| near(*p));
                let Some(at) = at else {
                    println!("{seed},no room");
                    continue;
                };
                let mut data = world.resource_mut::<AnalyticsData>();
                data.discoveries.steady += 1000.0;
                let price = data.discoveries.fall_price();
                world.resource_mut::<Falling>().0.push((at, price));
            }
        }
    }
}
