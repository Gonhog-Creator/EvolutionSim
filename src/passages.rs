//! Breaking a wall between two waters.
//!
//! No list says which waters are shut. A water is shut while rock parts it from
//! the open sea, the largest water there is, so opening one needs no saved state.
//! Water, heat, chemicals and animals then pass by the usual rules.
use crate::{
    analytics::AnalyticsData,
    biomes::{self, Biome},
    components::{Plant, Position},
    config::Settings,
    first_sea::waters,
    world::{AIR_ROWS, Tile, TileKind, WorldGrid, flags},
};
use bevy::prelude::*;
use std::collections::VecDeque;

/// Tiles from the middle of a passage to its walls.
const HALF_WIDTH: f32 = 2.2;
/// The thickest wall that breaks, in tiles.
pub const THICKEST: u32 = 24;
/// Tiles at the edge of the map that never break.
const EDGE: usize = 3;

/// A place where a wall would break.
#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    /// Rock that would turn to water.
    pub tiles: Vec<usize>,
    /// What lies behind the wall.
    pub behind: Biome,
    /// Tiles of rock along the way.
    pub thickness: u32,
    /// The middle of the way, from the sea to the other water.
    way: Vec<usize>,
}

/// The rock between the open sea and the waters that are shut.
pub struct Walls {
    water: Vec<Option<usize>>,
    sea: usize,
    /// For each tile of rock, steps to the sea and the next tile on the way there.
    out: Vec<(u32, usize)>,
    /// The same toward the nearest water that is shut.
    back: Vec<(u32, usize)>,
}

/// Steps through cool rock to the nearest tile in `from`.
fn steps(tiles: &[Tile], w: usize, from: impl Fn(usize) -> bool) -> Vec<(u32, usize)> {
    let mut found = vec![(u32::MAX, 0); tiles.len()];
    let mut queue: VecDeque<usize> = (0..tiles.len()).filter(|i| from(*i)).collect();
    for i in &queue {
        found[*i] = (0, *i);
    }
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        let near = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (i + w < tiles.len()).then(|| i + w),
        ];
        for j in near.into_iter().flatten() {
            if found[j].0 == u32::MAX && breaks(tiles, w, j) {
                found[j] = (found[i].0 + 1, i);
                queue.push_back(j);
            }
        }
    }
    found
}

/// Mean temperature and oxygen of some tiles.
pub fn conditions(grid: &WorldGrid, tiles: &[usize]) -> [f32; 2] {
    let all = grid.export_tiles().2;
    let sum = tiles.iter().fold([0.0f64; 2], |[warm, air], i| {
        let tile = &all[*i];
        [
            warm + f64::from(tile.temperature),
            air + f64::from(tile.oxygen),
        ]
    });
    sum.map(|v| (v / tiles.len().max(1) as f64) as f32)
}

/// Rock that can fall away. Magma and heated rock would boil the water instead.
fn breaks(tiles: &[Tile], w: usize, i: usize) -> bool {
    let (x, y, h) = (i % w, i / w, tiles.len() / w);
    let inside = x >= EDGE && x + EDGE < w && y >= AIR_ROWS && y + EDGE < h;
    inside && tiles[i].kind.is_solid() && tiles[i].heat_source == 0.0
}

impl Walls {
    pub fn survey(grid: &WorldGrid) -> Self {
        let (w, _, tiles) = grid.export_tiles();
        let (water, sizes) = waters(grid);
        let sea = (0..sizes.len()).max_by_key(|i| sizes[*i]).unwrap_or(0);
        Self {
            out: steps(tiles, w, |i| water[i] == Some(sea)),
            back: steps(tiles, w, |i| water[i].is_some_and(|n| n != sea)),
            water,
            sea,
        }
    }

    /// Whether this tile is water that the sea cannot reach.
    pub fn shut(&self, i: usize) -> bool {
        self.water[i].is_some_and(|n| n != self.sea)
    }

    /// The tiles of the open sea, and those of the water behind a passage.
    pub fn sides(&self, way: &Passage) -> [Vec<usize>; 2] {
        let behind = way.way.last().and_then(|i| self.water[*i]);
        [Some(self.sea), behind].map(|n| {
            let all = 0..self.water.len();
            all.filter(|i| n.is_some() && self.water[*i] == n).collect()
        })
    }

    /// Tiles of rock in the thinnest wall that can break.
    pub fn thinnest(&self, grid: &WorldGrid) -> Option<u32> {
        let mut rock: Vec<(u32, usize)> = (0..self.out.len())
            .filter_map(|i| Some((self.out[i].0.checked_add(self.back[i].0)?, i)))
            .filter(|(steps, i)| *steps <= THICKEST && self.water[*i].is_none())
            .collect();
        rock.sort_unstable();
        let mut ways = rock.iter().filter_map(|(_, i)| self.passage(grid, *i));
        ways.next().map(|p| p.thickness)
    }

    /// The passage through one tile of rock, if a wall can break there.
    pub fn passage(&self, grid: &WorldGrid, at: usize) -> Option<Passage> {
        let (w, h, tiles) = grid.export_tiles();
        let thickness = self.out[at].0.checked_add(self.back[at].0)?;
        if !breaks(tiles, w, at) || thickness > THICKEST {
            return None;
        }
        let follow = |steps: &[(u32, usize)]| {
            let (mut way, mut i) = (Vec::new(), at);
            while steps[i].0 > 0 {
                i = steps[i].1;
                way.push(i);
            }
            way
        };
        let mut way = follow(&self.out);
        way.reverse();
        way.push(at);
        way.extend(follow(&self.back));

        let behind = self.water[*way.last()?]?;
        let reach = HALF_WIDTH.ceil() as i32;
        let mut hole = vec![false; tiles.len()];
        for i in &way {
            for (dx, dy) in (-reach..=reach).flat_map(|y| (-reach..=reach).map(move |x| (x, y))) {
                let (x, y) = ((i % w) as i32 + dx, (i / w) as i32 + dy);
                let far = (dx * dx + dy * dy) as f32 > HALF_WIDTH * HALF_WIDTH;
                if far || x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let j = y as usize * w + x as usize;
                if tiles[j].kind == TileKind::Magma {
                    return None;
                }
                hole[j] |= breaks(tiles, w, j);
            }
        }
        let holes: Vec<usize> = (0..hole.len()).filter(|i| hole[*i]).collect();
        // It must not open a third water by accident, or meet magma.
        for i in &holes {
            for j in [i - 1, i + 1, i - w, i + w] {
                let other = self.water[j].is_some_and(|n| n != self.sea && n != behind);
                if other || tiles[j].kind == TileKind::Magma {
                    return None;
                }
            }
        }
        Some(Passage {
            tiles: holes,
            behind: tiles[*way.last()?].biome,
            thickness: thickness - 1,
            way,
        })
    }
}

/// Turn the rock of a passage into water. It comes with the warmth and the
/// oxygen of the water nearest to it, and without food or other chemicals.
pub fn open(grid: &mut WorldGrid, passage: &Passage) {
    let (w, h) = (grid.width, grid.height);
    let ends = [passage.way[0], passage.way[passage.way.len() - 1]];
    let away = |i: usize, j: usize| {
        let (dx, dy) = ((i % w).abs_diff(j % w), (i / w).abs_diff(j / w));
        dx * dx + dy * dy
    };
    for i in &passage.tiles {
        let end = usize::from(away(*i, ends[1]) < away(*i, ends[0]));
        let like = grid.tile(ends[end] % w, ends[end] / w).clone();
        let tile = grid.tile_mut(i % w, i / w);
        *tile = Tile {
            temperature: like.temperature,
            oxygen: like.oxygen,
            co2: like.co2,
            biome: like.biome,
            nutrients: tile.nutrients,
            ..Tile::default_water(tile.depth)
        };
    }
    grid.kinds_changed();

    // Where things can root has changed, but only around the hole.
    let old: Vec<u16> = grid
        .export_tiles()
        .2
        .iter()
        .map(|t| t.terrain_flags)
        .collect();
    let roots = flags::PLANT_ZONE | flags::STALACTITE_ZONE | flags::BIOME_PLANT_ZONE;
    let mut near = vec![false; w * h];
    for i in &passage.tiles {
        for y in (i / w).saturating_sub(5)..(i / w + 6).min(h) {
            for x in (i % w).saturating_sub(5)..(i % w + 6).min(w) {
                near[y * w + x] = true;
            }
        }
    }
    for i in (0..w * h).filter(|i| near[*i]) {
        grid.tile_mut(i % w, i / w).terrain_flags &= !roots;
    }
    biomes::mark_biome_plant_zones(grid);
    grid.detect_plant_zones();
    grid.detect_stalactite_zones();
    for i in (0..w * h).filter(|i| !near[*i]) {
        grid.tile_mut(i % w, i / w).terrain_flags = old[i];
    }
}

/// Walls to break at the start of the next step, each with its price in points.
/// They are paid for as they break, so a wall is never paid and still whole.
#[derive(Resource, Default)]
pub struct Breaking(pub Vec<(Passage, u64)>);

/// Waters opened within the last day, and how they were before. Only the player
/// is told about them, so they are not saved.
#[derive(Resource, Default)]
pub struct Opened(pub Vec<OpenedWater>);

pub struct OpenedWater {
    pub biome: Biome,
    pub tiles: Vec<usize>,
    /// Mean temperature and oxygen.
    pub before: [f32; 2],
    /// Simulated seconds.
    pub at: f32,
}

/// A plant whose foothold fell away. It dies in the usual way within the step.
#[derive(Component)]
pub struct Uprooted;

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Breaking>()
        .init_resource::<Opened>()
        .add_systems(
            FixedUpdate,
            break_walls
                .before(crate::sim::OceanPhase::Water)
                .run_if(crate::state::sim_active)
                .run_if(|walls: Res<Breaking>| !walls.0.is_empty()),
        );
}

fn break_walls(
    mut walls: ResMut<Breaking>,
    mut grid: ResMut<WorldGrid>,
    mut commands: Commands,
    settings: Res<Settings>,
    mut analytics: ResMut<AnalyticsData>,
    (redraw, opened): (
        Option<ResMut<crate::state::TerrainMeshDirty>>,
        Option<ResMut<Opened>>,
    ),
    plants: Query<(Entity, &Position), With<Plant>>,
) {
    let analytics = &mut *analytics;
    let mut news = Vec::new();
    for (passage, price) in std::mem::take(&mut walls.0) {
        if !analytics.discoveries.pay(&analytics.journal, price) {
            continue;
        }
        let [_, tiles] = Walls::survey(&grid).sides(&passage);
        news.push(OpenedWater {
            biome: passage.behind,
            before: conditions(&grid, &tiles),
            tiles,
            at: analytics.journal.latest.map_or(0., |s| s.seconds),
        });
        open(&mut grid, &passage);
        analytics.journal.wall_broke(passage.behind);
    }
    if let Some(mut opened) = opened {
        opened.0.extend(news);
    }
    if let Some(mut redraw) = redraw {
        redraw.0 = true;
    }
    let (w, h) = (
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    for (plant, at) in &plants {
        let (x, y) = grid.world_to_tile(at.0, w, h);
        let rows = y.saturating_sub(1)..=(y + 1).min(grid.height - 1);
        let held = rows
            .flat_map(|y| (x.saturating_sub(1)..=(x + 1).min(grid.width - 1)).map(move |x| (x, y)))
            .any(|(x, y)| grid.tile(x, y).kind.is_solid());
        if !held {
            commands.entity(plant).insert(Uprooted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{first_sea::Shape, world_gen::Map};
    use std::collections::HashMap;

    /// The thinnest wall in front of each shut water.
    fn thinnest(grid: &WorldGrid) -> HashMap<Biome, Passage> {
        let walls = Walls::survey(grid);
        let mut best: HashMap<Biome, Passage> = HashMap::new();
        for i in 0..grid.width * grid.height {
            if let Some(p) = walls.passage(grid, i)
                && best
                    .get(&p.behind)
                    .is_none_or(|b| p.thickness < b.thickness)
            {
                best.insert(p.behind, p);
            }
        }
        best
    }

    /// The abyss and the salt flats lie behind other waters, so they need two steps.
    #[test]
    fn every_water_opens_alone_and_in_the_end_all_do() {
        for shape in Shape::ALL {
            for seed in [42, 7, 314, 1001] {
                let mut grid = Map::FirstSea(shape).generate(seed, 160, 120);
                let mut order = Vec::new();
                while waters(&grid).1.len() > 1 {
                    let place = format!("{shape:?} seed {seed} after {order:?}");
                    let mut ways: Vec<_> = thinnest(&grid).into_values().collect();
                    ways.sort_by_key(|p| (p.thickness, p.tiles[0]));
                    assert!(!ways.is_empty(), "{place}: the rest stays shut");
                    let quick = Walls::survey(&grid).thinnest(&grid);
                    assert_eq!(quick, Some(ways[0].thickness), "{place}");
                    let left = waters(&grid).1.len();
                    for passage in &ways {
                        let mut opened = grid.clone();
                        open(&mut opened, passage);
                        assert_eq!(waters(&opened).1.len(), left - 1, "{place}");
                        let walls = Walls::survey(&opened);
                        assert!(!walls.shut(*passage.way.last().unwrap()), "{place}");
                        let (old, new) = (grid.export_tiles().2, opened.export_tiles().2);
                        for i in 0..old.len() {
                            let changed = old[i].kind != new[i].kind;
                            assert_eq!(changed, passage.tiles.contains(&i), "{place}");
                            assert_eq!(old[i].nutrients, new[i].nutrients, "{place}");
                        }
                    }
                    order.push((ways[0].behind, ways[0].thickness));
                    open(&mut grid, &ways[0]);
                }
                println!("order,{shape:?},{seed},{order:?}");
            }
        }
    }

    /// Bodies, plants, spores and food near a wall when it breaks. Every tick closes.
    #[test]
    fn what_stood_on_a_wall_falls_and_nothing_is_lost() {
        use crate::components::{FoodBud, RootedPlant};
        use crate::ledger::Ledger;
        let mut app = crate::testing::generated_ocean(42);
        for _ in 0..1200 {
            app.update();
        }
        let world = app.world_mut();
        let size = {
            let sim = &world.resource::<Settings>().simulation;
            (sim.world_width, sim.world_height)
        };
        let feet: Vec<(Entity, Vec2)> = world
            .query_filtered::<(Entity, &Position), With<RootedPlant>>()
            .iter(world)
            .map(|(e, p)| (e, p.0))
            .collect();
        // Take all rock near a third of the plants.
        let grid = world.resource::<WorldGrid>();
        let (w, h) = (grid.width, grid.height);
        let mut tiles: Vec<usize> = Vec::new();
        let mut taken = Vec::new();
        for (plant, at) in feet.iter().step_by(3) {
            let (x, y) = grid.world_to_tile(*at, size.0, size.1);
            if x < 6 || x + 6 > w || y < 16 || y + 6 > h {
                continue;
            }
            taken.push(*plant);
            for i in (y - 2..=y + 2).flat_map(|y| (x - 2..=x + 2).map(move |x| y * w + x)) {
                if grid.tile(i % w, i / w).kind.is_solid() && !tiles.contains(&i) {
                    tiles.push(i);
                }
            }
        }
        assert!(taken.len() > 2, "{}", taken.len());
        let i = tiles[0];
        let way = Passage {
            behind: Biome::OpenOcean,
            thickness: 1,
            way: vec![i, i],
            tiles,
        };
        world.resource_mut::<Breaking>().0.push((way, 0));
        for _ in 0..600 {
            app.update();
            app.world().resource::<Ledger>().assert_balanced();
        }
        for plant in &taken {
            assert!(app.world().get_entity(*plant).is_err(), "still stands");
        }
        let world = app.world_mut();
        for stem in world.query::<&crate::components::StemSegment>().iter(world) {
            assert!(!taken.contains(&stem.plant), "a stem without its plant");
        }
        for (bud, at) in world.query::<(&FoodBud, &Position)>().iter(world) {
            assert!(bud.plant.is_none_or(|p| !taken.contains(&p)), "{at:?}");
        }
    }

    /// What comes through a wall. OPEN names the water to open after WARM minutes,
    /// or none. SEED, MINUTES and the rules of `generated_ocean`.
    /// Oxygen and vent gas over hours of play, in water without life.
    #[test]
    #[ignore = "measurement"]
    fn old_gas() {
        let number =
            |name: &str, other: f32| std::env::var(name).map_or(other, |v| v.parse().unwrap());
        let seed = number("SEED", 42.0) as u64;
        let map = crate::world_gen::Map::FirstSea(crate::first_sea::Shape::Volcano);
        let mut grid = map.generate(seed, map.width(120), 120);
        let walls = Walls::survey(&grid);
        let start = number("OXYGEN", 1.0);
        for y in 0..grid.height {
            for x in 0..grid.width {
                grid.tile_mut(x, y).oxygen *= start;
            }
        }
        let mut flow = crate::currents::Currents::new(true).with_tide(true);
        for minute in 0..=number("MINUTES", 240.0) as u32 {
            if minute % 20 == 0 {
                let (w, _, tiles) = grid.export_tiles();
                // Sea near the surface, all of it, and the deepest third; then
                // every shut water together.
                let mut sums = [[0.0_f64; 4]; 4];
                for (i, tile) in tiles.iter().enumerate().filter(|(_, t)| t.kind.is_water()) {
                    let sea = walls.water[i] == Some(walls.sea);
                    let top = i >= w && tiles[i - w].kind == crate::world::TileKind::Air;
                    let deep = i / w > 85;
                    for (n, here) in [sea && top, sea, sea && deep, !sea].into_iter().enumerate() {
                        if here {
                            let row = [1.0, tile.oxygen, tile.h2s, tile.ch4];
                            sums[n]
                                .iter_mut()
                                .zip(row)
                                .for_each(|(s, v)| *s += f64::from(v));
                        }
                    }
                }
                let [top, sea, deep, shut] =
                    sums.map(|[n, o, s, m]| format!("{:.2}/{:.2}/{:.2}", o / n, s / n, m / n));
                println!("gas,{seed},{start},{minute},top {top},sea {sea},deep {deep},shut {shut}");
            }
            for _ in 0..3600 {
                grid.burning_step(1.0 / 60.0, &mut flow);
            }
        }
    }

    #[test]
    #[ignore = "measurement"]
    fn opening_trial() {
        use crate::components::{Creature, Microbe};
        let number =
            |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse().unwrap());
        let seed = number("SEED", 42);
        let what = std::env::var("OPEN").unwrap_or_default();
        let mut app = crate::testing::generated_ocean(seed);
        let grid = app.world().resource::<WorldGrid>().clone();
        let (w, h, tiles) = grid.export_tiles();
        let walls = Walls::survey(&grid);
        // The waters as they were at the start, by the habitat most of each is.
        let mut kinds: HashMap<usize, HashMap<Biome, u32>> = HashMap::new();
        for i in (0..w * h).filter(|i| walls.shut(*i)) {
            let n = walls.water[i].unwrap();
            *kinds
                .entry(n)
                .or_default()
                .entry(tiles[i].biome)
                .or_default() += 1;
        }
        let name = |n: usize| {
            let best = kinds[&n].iter().max_by_key(|(b, c)| (**c, b.name()));
            best.unwrap().0.name()
        };
        let warm = number("WARM", 5);
        for minute in 1..=warm + number("MINUTES", 10) {
            if minute == warm + 1 && !what.is_empty() {
                let now = app.world().resource::<WorldGrid>();
                let ways = thinnest(now);
                let way = ways.values().find(|p| p.behind.name().contains(&what));
                let way = way.expect("no such wall").clone();
                println!("open,{seed},{},{} thick", way.behind.name(), way.thickness);
                app.world_mut().resource_mut::<Breaking>().0.push((way, 0));
            }
            let mut worst = 0.0_f32;
            for _ in 0..3600 {
                let start = std::time::Instant::now();
                app.update();
                worst = worst.max(start.elapsed().as_secs_f32() * 1e3);
                app.world()
                    .resource::<crate::ledger::Ledger>()
                    .assert_balanced();
            }
            let world = app.world_mut();
            let sim = &world.resource::<Settings>().simulation;
            let size = (sim.world_width, sim.world_height);
            let mut count: HashMap<usize, [u32; 2]> = HashMap::new();
            let mut all = [0; 2];
            for (at, animal) in world
                .query_filtered::<(&Position, Has<Creature>), Or<(With<Creature>, With<Microbe>)>>()
                .iter(world)
            {
                let (x, y) = grid.world_to_tile(at.0, size.0, size.1);
                all[usize::from(!animal)] += 1;
                if let Some(n) = walls.water[y * w + x] {
                    count.entry(n).or_default()[usize::from(!animal)] += 1;
                }
            }
            println!(
                "life,{seed},{minute},animals {},microbes {},slowest tick {worst:.1} ms",
                all[0], all[1]
            );
            let mut plants: HashMap<String, [u32; 2]> = HashMap::new();
            let mut means: HashMap<String, (f32, [f32; 5])> = HashMap::new();
            for (at, kind, body) in world
                .query_filtered::<(
                    &Position,
                    &crate::components::PlantSpecies,
                    &crate::components::PlantPhenotype,
                ), With<Plant>>()
                .iter(world)
            {
                let now = world.resource::<WorldGrid>();
                let (x, y) = now.world_to_tile(at.0, size.0, size.1);
                let [a, b, c] = crate::plants::means(&body.0, now, x, y);
                let light = crate::world::noon_light(now, x, y);
                let sum = means.entry(format!("{kind:?}")).or_default();
                sum.0 += 1.0;
                let row = [a, b, c, light, body.0.photosynthesis_efficiency];
                sum.1.iter_mut().zip(row).for_each(|(s, v)| *s += v);
                let (x, y) = grid.world_to_tile(at.0, size.0, size.1);
                let shut = usize::from(walls.water[y * w + x] != Some(walls.sea));
                plants.entry(format!("{kind:?}")).or_default()[shut] += 1;
            }
            let mut plants: Vec<_> = plants.into_iter().collect();
            plants.sort();
            for (kind, (n, sum)) in means {
                let [light, sulfide, methane, sun, photo] = sum.map(|v| v / n);
                println!(
                    "food,{seed},{minute},{kind},{n},light {light:.3},sulfide {sulfide:.3},methane {methane:.3},noon {sun:.2},photo {photo:.2}"
                );
            }
            println!("plants in the sea and elsewhere,{seed},{minute},{plants:?}");
            let now = world.resource::<WorldGrid>().export_tiles().2;
            let mut list: Vec<usize> = kinds.keys().copied().chain([walls.sea]).collect();
            list.sort_unstable();
            for n in list {
                let inside = (0..w * h).filter(|i| walls.water[*i] == Some(n));
                let (mut sum, mut tiles) = ([0.0_f32; 4], 0.0);
                for t in inside.map(|i| &now[i]) {
                    let row = [t.temperature, t.oxygen, t.nutrients, t.h2s];
                    sum.iter_mut().zip(row).for_each(|(a, b)| *a += b);
                    tiles += 1.0;
                }
                let sum = sum.map(|v| v / tiles);
                let c = count.get(&n).copied().unwrap_or_default();
                println!(
                    "water,{seed},{minute},{},{tiles},{:.2} C,{:.2} o2,{:.3} food,{:.3} h2s,{} animals,{} microbes",
                    if n == walls.sea { "Sea" } else { name(n) },
                    sum[0],
                    sum[1],
                    sum[2],
                    sum[3],
                    c[0],
                    c[1]
                );
            }
        }
    }

    #[test]
    #[ignore = "measurement"]
    fn wall_report() {
        for seed in [42, 7, 314, 1001] {
            let grid = Map::FirstSea(Shape::Volcano).generate(seed, 160, 120);
            let walls = Walls::survey(&grid);
            let start = std::time::Instant::now();
            Walls::survey(&grid);
            let spent = start.elapsed();
            let mut count: HashMap<Biome, u32> = HashMap::new();
            for i in 0..160 * 120 {
                if let Some(p) = walls.passage(&grid, i) {
                    *count.entry(p.behind).or_default() += 1;
                }
            }
            for (biome, p) in thinnest(&grid) {
                println!(
                    "wall,{seed},{},{} thick,{} tiles,{} places",
                    biome.name(),
                    p.thickness,
                    p.tiles.len(),
                    count[&biome]
                );
            }
            println!("survey {spent:?}");
        }
    }
}
