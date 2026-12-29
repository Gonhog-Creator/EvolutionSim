//! Carrying a few animals of one family to other water, which the player pays
//! for. It changes where they are and nothing else.
use crate::{
    analytics::AnalyticsData,
    components::{Creature, Position},
    config::Settings,
    falls::fits,
    jointed::JointedBody,
    lineage::Lineage,
    world::WorldGrid,
};
use bevy::prelude::*;

/// Animals carried at most.
pub const GROUP: usize = 6;
/// Relatives farther from the chosen animal stay, in world units.
const REACH: f32 = 200.0;
/// World units between two places that are tried.
const APART: f32 = 12.0;

/// One journey that is paid for at the next step.
pub struct Journey {
    pub leader: Entity,
    pub to: Vec2,
    pub price: u64,
}

#[derive(Resource, Default)]
pub struct Carrying(pub Option<Journey>);

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Carrying>().add_systems(
        FixedUpdate,
        carry
            .before(crate::sim::OceanPhase::Water)
            .run_if(crate::state::sim_active)
            .run_if(|carrying: Res<Carrying>| carrying.0.is_some()),
    );
}

type Member<'a> = (Entity, &'a Lineage, &'a Position, &'a JointedBody);

/// The chosen animal and its nearest relatives, nearest first.
pub fn group<'a>(leader: Entity, animals: impl Iterator<Item = Member<'a>>) -> Vec<Member<'a>> {
    let all: Vec<_> = animals.collect();
    let Some(first) = all.iter().find(|a| a.0 == leader).copied() else {
        return Vec::new();
    };
    let away = |a: &Member| a.2.0.distance_squared(first.2.0);
    let mut near: Vec<_> = all
        .into_iter()
        .filter(|a| a.0 == leader || a.1.root == first.1.root && away(a) <= REACH * REACH)
        .collect();
    // Ties go by number, so that the order of storage does not matter.
    near.sort_by(|a, b| {
        let rank = |m: &Member| (m.0 != leader, away(m));
        let (a_rank, b_rank) = (rank(a), rank(b));
        a_rank
            .0
            .cmp(&b_rank.0)
            .then(a_rank.1.total_cmp(&b_rank.1))
            .then(a.1.id.cmp(&b.1.id))
    });
    near.truncate(GROUP);
    near
}

/// Where each of these bodies fits around a place, nearest first, one body to a
/// place. None for a body without room.
pub fn places<'a>(
    bodies: impl Iterator<Item = &'a JointedBody>,
    at: Vec2,
    grid: &WorldGrid,
    size: (f32, f32),
) -> Vec<Option<Vec2>> {
    let mut free: Vec<Vec2> = (-2..=2)
        .flat_map(|y| (-2..=2).map(move |x| Vec2::new(x as f32, y as f32) * APART))
        .collect();
    free.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    bodies
        .map(|body| {
            let found = free.iter().position(|p| fits(body, at + *p, grid, size))?;
            Some(at + free.remove(found))
        })
        .collect()
}

fn carry(
    mut carrying: ResMut<Carrying>,
    mut analytics: ResMut<AnalyticsData>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    mut animals: Query<(Entity, &Lineage, &mut Position, &JointedBody), With<Creature>>,
) {
    let Some(Journey { leader, to, price }) = carrying.0.take() else {
        return;
    };
    let sim = &settings.simulation;
    let size = (sim.world_width, sim.world_height);
    let all = group(leader, animals.iter());
    let Some(root) = all.first().map(|a| a.1.root) else {
        return;
    };
    let spots = places(all.iter().map(|a| a.3), to, &grid, size);
    let moves: Vec<_> = all
        .iter()
        .zip(spots)
        .filter_map(|(a, spot)| Some((a.0, spot?)))
        .collect();
    let analytics = &mut *analytics;
    if moves.is_empty() || !analytics.discoveries.pay_journey(&analytics.journal, price) {
        return;
    }
    let (x, y) = grid.world_to_tile(to, size.0, size.1);
    let place = grid.tile(x, y).biome;
    analytics.journal.carried(moves.len(), root, place);
    for (animal, spot) in moves {
        if let Ok((_, _, mut at, _)) = animals.get_mut(animal) {
            at.0 = spot;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{genome::Genome, world::TileKind};
    use rand::SeedableRng;

    /// Still water with a wall down the middle, and eight animals on the left:
    /// six near relatives, a far one, and a stranger.
    fn chamber(points: f64) -> (App, Vec<Entity>) {
        let mut app = App::new();
        let mut settings = Settings::default();
        let sim = &mut settings.simulation;
        (sim.world_tiles_width, sim.world_tiles_height) = (100, 60);
        (sim.world_width, sim.world_height) = (2000.0, 1200.0);
        let mut grid = WorldGrid::new(100, 60);
        for i in 0..100 * 60 {
            let kind = if i % 100 == 50 {
                TileKind::Stone
            } else {
                TileKind::Water
            };
            grid.tile_mut(i % 100, i / 100).kind = kind;
        }
        let mut analytics = AnalyticsData::default();
        analytics.discoveries.steady = points;
        app.insert_resource(settings)
            .insert_resource(grid)
            .insert_resource(analytics)
            .init_resource::<Carrying>()
            .add_systems(Update, carry);
        let genome = Genome::from_rng(&mut rand_chacha::ChaCha8Rng::seed_from_u64(1));
        let animals = (0..8)
            .map(|i| {
                let x = if i == 6 {
                    -900.0
                } else {
                    -500.0 + 10.0 * i as f32
                };
                let line = Lineage {
                    id: i + 1,
                    root: if i == 7 { 8 } else { 1 },
                    parent: 0,
                    mate: 0,
                    generation: 0,
                };
                let body = JointedBody::new(&genome, 0.0);
                app.world_mut()
                    .spawn((Creature, line, Position(Vec2::new(x, 0.0)), body))
                    .id()
            })
            .collect();
        (app, animals)
    }

    fn go(app: &mut App, leader: Entity, to: Vec2) -> Vec<bool> {
        app.world_mut().resource_mut::<Carrying>().0 = Some(Journey {
            leader,
            to,
            price: 10,
        });
        app.update();
        let world = app.world_mut();
        let mut all = world.query::<(&Lineage, &Position)>();
        let mut all: Vec<_> = all
            .iter(world)
            .map(|(l, p)| (l.id, p.0.distance(to) < 60.0))
            .collect();
        all.sort_unstable();
        all.into_iter().map(|a| a.1).collect()
    }

    fn left(app: &App) -> (u64, u64) {
        let a = app.world().resource::<AnalyticsData>();
        (
            a.discoveries.left(&a.journal),
            a.discoveries.journey_price(),
        )
    }

    #[test]
    fn near_relatives_go_along_and_strangers_stay() {
        let (mut app, animals) = chamber(12.0);
        let moved = go(&mut app, animals[2], Vec2::new(500.0, 100.0));
        assert_eq!(moved, [true, true, true, true, true, true, false, false]);
        assert_eq!(left(&app), (2, 15));
        // Nobody shares a place.
        let world = app.world_mut();
        let mut all = world.query::<&Position>();
        let all: Vec<_> = all.iter(world).map(|p| p.0).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| a.distance(*b) >= APART * 0.8));
        }
        // Not enough for a second journey.
        let moved = go(&mut app, animals[0], Vec2::new(-500.0, 400.0));
        assert_eq!(moved, [false; 8]);
        assert_eq!(left(&app), (2, 15));
    }

    #[test]
    fn a_journey_into_rock_or_without_its_leader_costs_nothing() {
        let (mut app, animals) = chamber(100.0);
        // Rock reaches from edge to edge, and every place around it is tried.
        for i in 0..100 * 60 {
            if i % 100 > 44 {
                app.world_mut()
                    .resource_mut::<WorldGrid>()
                    .tile_mut(i % 100, i / 100)
                    .kind = TileKind::Stone;
            }
        }
        assert_eq!(go(&mut app, animals[0], Vec2::new(500.0, 0.0)), [false; 8]);
        app.world_mut().despawn(animals[0]);
        go(&mut app, animals[0], Vec2::new(-300.0, 0.0));
        assert_eq!(left(&app), (100, 10));
    }

    /// Carries the largest family's oldest group across the sea in minute AT and
    /// follows it. SEED, and the rules of `testing::generated_ocean`.
    #[test]
    #[ignore = "measurement"]
    fn carry_trial() {
        let number = |name: &str, other: u64| {
            std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap())
        };
        let (seed, at) = (number("SEED", 42), number("AT", 6));
        let mut app = crate::testing::generated_ocean(seed);
        let mut carried: Vec<u64> = Vec::new();
        for minute in 1..=at + 4 {
            for _ in 0..3600 {
                app.update();
                app.world()
                    .resource::<crate::ledger::Ledger>()
                    .assert_balanced();
            }
            let world = app.world_mut();
            let mut all = world
                .query_filtered::<(Entity, &Lineage, &Position, &JointedBody), With<Creature>>();
            let line: Vec<(u64, u64)> = all.iter(world).map(|a| (a.1.id, a.1.parent)).collect();
            let alive = carried.iter().filter(|c| line.iter().any(|l| l.0 == **c));
            let young = line.iter().filter(|l| carried.contains(&l.1)).count();
            println!(
                "{seed},{minute},{},{},{},{young}",
                line.len(),
                carried.len(),
                alive.count()
            );
            if minute != at {
                continue;
            }
            // The animal with the most relatives beside it.
            let ids: Vec<Entity> = all.iter(world).map(|a| a.0).collect();
            let best = ids
                .into_iter()
                .max_by_key(|e| group(*e, all.iter(world)).len());
            let Some(leader) = best else { continue };
            let members = group(leader, all.iter(world));
            carried = members.iter().map(|m| m.1.id).collect();
            let sim = world.resource::<Settings>().simulation.clone();
            let size = (sim.world_width, sim.world_height);
            let from = members[0].2.0;
            let grid = world.resource::<WorldGrid>();
            let walls = crate::passages::Walls::survey(grid);
            // The open water at the same depth that lies farthest away.
            let to = (0..grid.width)
                .filter_map(|x| {
                    let p = Vec2::new(x as f32 * 20.0 + 10.0 - size.0 * 0.5, from.y);
                    let (tx, ty) = grid.world_to_tile(p, size.0, size.1);
                    let all = places(members.iter().map(|m| m.3), p, grid, size);
                    let good = !walls.shut(ty * grid.width + tx) && all.iter().all(|p| p.is_some());
                    good.then_some(p)
                })
                .max_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
            let Some(to) = to else { continue };
            println!(
                "{seed},carried {} by {:.0}",
                carried.len(),
                to.distance(from)
            );
            let mut data = world.resource_mut::<AnalyticsData>();
            data.discoveries.steady += 1000.0;
            let price = data.discoveries.journey_price();
            world.resource_mut::<Carrying>().0 = Some(Journey { leader, to, price });
        }
    }
}
