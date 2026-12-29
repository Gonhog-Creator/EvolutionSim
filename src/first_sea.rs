//! One large open sea to begin in, where hot vents climb from the dark into
//! sunlit water, beside a kelp forest on a sunlit shelf. Around it lie smaller waters behind rock, each a world of its
//! own that can be opened later. The other maps grow sealed chambers instead,
//! and no vent there ever opens into the light.
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::biomes::{self, Biome};
use crate::world::{AIR_ROWS, TileKind, WorldGrid, flags};

/// How the floor of the open sea runs. Three to compare, not yet a choice for
/// the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum Shape {
    /// A volcano rises from the deep to just below the surface.
    Volcano,
    /// Terraces step down from a beach to a deep vent field.
    Terraces,
    /// Thin towers of different heights stand on a wide, deep plain.
    Chimneys,
    /// A small bowl with one hot chimney and no other waters, for a start among
    /// cells. Made for maps `Shape::HOLLOW` tiles high. A trial.
    Hollow,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Volcano, Shape::Terraces, Shape::Chimneys];
    /// Rows of tiles in a map with a hollow: a tenth of the usual area.
    pub const HOLLOW: usize = 38;

    /// Depth of the floor at `u`, from 0 at the west side to 1 at the east, as
    /// a share of the water below the surface.
    fn floor(self, u: f32) -> f32 {
        // From 0 to 1 while `u` goes from `a` to `b`.
        let ramp = |a: f32, b: f32| {
            let t = ((u - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let deep = match self {
            Shape::Volcano => {
                let bowl = 0.18 + 0.56 * ramp(FOREST, 0.37) - 0.50 * ramp(0.83, 0.88);
                // Steep at the top and flat at the foot, like real ones.
                let from_rim = ((u - VOLCANO).abs() - 0.02).max(0.0);
                bowl.min(0.10 + 0.70 * (1.0 - (-from_rim / 0.075).exp()))
            }
            Shape::Terraces => {
                0.18 + 0.12 * ramp(FOREST, 0.32) + 0.18 * ramp(0.43, 0.48) + 0.26 * ramp(0.60, 0.65)
                    - 0.50 * ramp(0.82, 0.87)
            }
            Shape::Chimneys => {
                let bowl = 0.18 + 0.54 * ramp(FOREST, 0.35) - 0.62 * ramp(0.78, 0.87);
                let tower = |(at, top, half): (f32, f32, f32)| {
                    top + 14.0 * ((u - at).abs() - half).max(0.0)
                };
                TOWERS.into_iter().map(tower).fold(bowl, f32::min)
            }
            Shape::Hollow => {
                let bowl = 0.84 - 0.80 * (1.0 - ramp(0.02, 0.24)) - 0.80 * ramp(0.80, 0.98);
                let side = ((u - VENT).abs() - 0.03).max(0.0);
                return bowl.min(0.36 + 6.0 * side);
            }
        };
        // Stacks of rock on the shelf give kelp more to hold on to.
        let stack = |(at, top): (f32, f32)| top + 9.0 * ((u - at).abs() - 0.008).max(0.0);
        STACKS.into_iter().map(stack).fold(deep, f32::min)
    }

    /// Whether hot rock lies under the floor at `u`.
    fn hot(self, u: f32) -> bool {
        match self {
            Shape::Volcano => (u - VOLCANO).abs() < 0.17,
            Shape::Terraces => (0.42..0.80).contains(&u),
            Shape::Chimneys => (0.31..0.75).contains(&u),
            Shape::Hollow => (u - VENT).abs() < 0.17,
        }
    }

    /// Whether magma may lie at this place, if hot rock is all around it.
    fn magma(self, u: f32, v: f32) -> bool {
        let chamber = |at: f32, depth: f32, half: f32| {
            Vec2::new((u - at) / half, (v - depth) / (half * 0.8)).length() < 1.0
        };
        match self {
            Shape::Volcano => {
                chamber(VOLCANO, 0.68, 0.085) || ((u - VOLCANO).abs() < 0.014 && v < 0.68)
            }
            Shape::Terraces => chamber(0.54, 0.66, 0.05) || chamber(0.72, 0.83, 0.05),
            Shape::Chimneys => chamber(0.42, 0.79, 0.05) || chamber(0.62, 0.79, 0.06),
            Shape::Hollow => chamber(VENT, 0.88, 0.09),
        }
    }
}

/// The sunlit shelf with the kelp forest ends here. The deep begins beside it.
const FOREST: f32 = 0.28;
/// Middle and depth of the top of the rocks on the shelf.
const STACKS: [(f32, f32); 3] = [(0.065, 0.07), (0.145, 0.10), (0.225, 0.08)];
/// Where the volcano stands.
const VOLCANO: f32 = 0.64;
/// Where the chimney of the hollow stands.
const VENT: f32 = 0.55;
/// Middle, depth of the top, and half the width of each chimney.
const TOWERS: [(f32, f32, f32); 4] = [
    (0.38, 0.40, 0.012),
    (0.47, 0.13, 0.020),
    (0.58, 0.50, 0.010),
    (0.68, 0.27, 0.016),
];

/// A water behind rock: its middle and half its size, as shares of the map.
struct Pocket {
    biome: Biome,
    at: Vec2,
    half: Vec2,
}

/// A lagoon under the open sky, and five caverns below the sea.
const POCKETS: [Pocket; 6] = [
    pocket(Biome::CoralReef, 0.93, 0.10, 0.045, 0.13),
    pocket(Biome::FrozenSea, 0.12, 0.54, 0.085, 0.12),
    pocket(Biome::SaltFlats, 0.13, 0.87, 0.09, 0.075),
    pocket(Biome::FossilCave, 0.38, 0.88, 0.10, 0.065),
    pocket(Biome::AbyssalPlain, 0.65, 0.90, 0.11, 0.055),
    pocket(Biome::SlimeBiome, 0.91, 0.72, 0.065, 0.14),
];

const fn pocket(biome: Biome, u: f32, v: f32, half_u: f32, half_v: f32) -> Pocket {
    Pocket {
        biome,
        at: Vec2::new(u, v),
        half: Vec2::new(half_u, half_v),
    }
}

/// Tiles of plain rock kept between two waters, so none opens by accident.
const WALL: f32 = 3.0;
/// Tiles of its own material that line a water.
const LINING: f32 = 2.5;
/// Waters with fewer tiles than this are filled in.
const PUDDLE: usize = 60;
/// Tiles of rock between magma and water.
const CRUST: u32 = 3;
/// Water this many tiles from hot rock counts as vent water.
const NEAR_VENTS: i32 = 2;
/// One in this many tiles of water beside hot rock is a vent.
const VENTS: u32 = 4;

/// Smooth noise from -1 to 1 that changes over about `size` tiles.
fn noise(x: f32, y: f32, size: f32, seed: u64) -> f32 {
    let (x, y) = (x / size, y / size);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let at = |dx, dy| biomes::hash_noise(x.floor() as i32 + dx, y.floor() as i32 + dy, seed);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let top = at(0, 0).lerp(at(1, 0), ease(fx));
    let bottom = at(0, 1).lerp(at(1, 1), ease(fx));
    top.lerp(bottom, ease(fy)) * 2.0 - 1.0
}

/// Fill a new grid. The caller adds the stone border around the map
/// and then calls `fill_puddles`.
pub(crate) fn generate(grid: &mut WorldGrid, shape: Shape, seed: u64) {
    let (w, h) = (grid.width, grid.height);
    let wet_rows = (h - AIR_ROWS) as f32;
    let mut rng = StdRng::seed_from_u64(seed ^ 0xF125_75EA);
    // The same sea seldom twice: move everything a little and mirror half.
    let mirror = rng.random::<bool>();
    let shift: Vec<Vec2> = POCKETS
        .iter()
        .map(|_| Vec2::new(rng.random_range(-0.01..0.01), rng.random_range(-0.01..0.01)))
        .collect();
    let (stretch, slide) = (
        rng.random_range(0.94..1.06),
        rng.random_range(-0.015..0.015),
    );
    let across = |x: usize| {
        let u = (x as f32 + 0.5) / w as f32;
        if mirror { 1.0 - u } else { u }
    };

    let mut hot = vec![false; w * h];
    let mut molten = vec![false; w * h];
    for (x, y) in (AIR_ROWS..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
        let (fx, fy) = (x as f32, y as f32);
        let rough = 3.6 * noise(fx, fy, 13.0, seed) + 1.6 * noise(fx, fy, 5.0, seed ^ 1);
        let rough = if shape == Shape::Hollow {
            rough * 0.5
        } else {
            rough
        };
        let u = across(x) + slide;
        let v = (fy + 0.5 - AIR_ROWS as f32) / wet_rows;
        // Tiles outside each water, negative inside it.
        let pockets = POCKETS.iter().zip(&shift).map(|(pocket, shift)| {
            let from = (Vec2::new(u, v) - pocket.at - *shift) / pocket.half;
            // A lagoon keeps its width up to the surface.
            let open = pocket.at.y - pocket.half.y < 0.0 && from.y < 0.0;
            let from = if open { Vec2::new(from.x, 0.0) } else { from };
            let size = pocket.half * Vec2::new(w as f32, wet_rows);
            (
                (from.length() - 1.0) * size.min_element() + rough * 0.5,
                pocket.biome,
            )
        });
        let (outside, behind) = match shape {
            Shape::Hollow => (f32::MAX, Biome::OpenOcean),
            _ => pockets.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap(),
        };
        let floor = shape.floor(u) * stretch;
        // Smooth rock near the summit, so it does not reach the air.
        let below = (v - floor) * wet_rows + rough * (floor * 4.0).min(1.0);

        let tile = grid.tile_mut(x, y);
        let sea = below < 0.0 && outside > WALL + LINING;
        let is_hot = shape.hot(u) && outside > LINING;
        tile.biome = match () {
            _ if outside < LINING => behind,
            _ if shape != Shape::Hollow && u + rough * 0.004 < FOREST && v < 0.34 => {
                Biome::KelpForest
            }
            _ if v < 0.22 => Biome::SunlitShallows,
            _ => Biome::OpenOcean,
        };
        hot[y * w + x] = is_hot && !sea;
        molten[y * w + x] = shape.magma(u + rough * 0.002, v);
        if sea || outside < 0.0 {
            continue;
        }
        let lining = tile.biome.wall_tiles();
        let pick = biomes::hash_noise(x as i32 / 3, y as i32 / 3, seed ^ 2);
        tile.kind = if outside < LINING {
            lining[(pick * lining.len() as f32) as usize % lining.len()]
        } else if is_hot && below < 14.0 {
            TileKind::Basalt
        } else if below < LINING + rough && outside > WALL + LINING {
            if tile.biome == Biome::KelpForest {
                lining[(pick * lining.len() as f32) as usize % lining.len()]
            } else {
                TileKind::Sand
            }
        } else {
            TileKind::Stone
        };
        tile.terrain_flags = flags::OBSTACLE;
        tile.nutrients = 0.0;
        tile.nutrient_regen = 0.0;
    }
    biomes::apply_biome_ambient(grid);
    // Seeps and cold vents of the caverns. No cavern here is hot.
    biomes::place_biome_features(grid, &mut rng, seed);
    // One small chimney needs its vents closer together.
    let vents = if shape == Shape::Hollow { 2 } else { VENTS };
    heat(grid, &hot, &molten, vents, &mut rng);
    biomes::mark_biome_plant_zones(grid);
}

/// Number every tile by the water it belongs to, and count the tiles of each.
pub(crate) fn waters(grid: &WorldGrid) -> (Vec<Option<usize>>, Vec<usize>) {
    let (w, h, tiles) = grid.export_tiles();
    let (mut of, mut sizes) = (vec![None; w * h], Vec::new());
    for start in 0..w * h {
        let mut queue = vec![start];
        let mut size = 0;
        while let Some(i) = queue.pop() {
            if of[i].is_some() || !tiles[i].kind.is_water() {
                continue;
            }
            of[i] = Some(sizes.len());
            size += 1;
            let (x, y) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then(|| i + w),
            ];
            queue.extend(near.into_iter().flatten());
        }
        if size > 0 {
            sizes.push(size);
        }
    }
    (of, sizes)
}

/// Turn holes too small to live in into rock.
pub(crate) fn fill_puddles(grid: &mut WorldGrid) {
    let (of, sizes) = waters(grid);
    for (i, water) in of.iter().enumerate() {
        if water.is_some_and(|water| sizes[water] < PUDDLE) {
            let tile = grid.tile_mut(i % grid.width, i / grid.width);
            tile.kind = TileKind::Stone;
            tile.terrain_flags = flags::OBSTACLE;
            tile.nutrients = 0.0;
            tile.nutrient_regen = 0.0;
            tile.heat_source = 0.0;
            tile.h2s = 0.0;
            tile.ch4 = 0.0;
        }
    }
}

/// Put magma under the hot floor and vents along it, at every depth.
fn heat(grid: &mut WorldGrid, hot: &[bool], molten: &[bool], vents: u32, rng: &mut StdRng) {
    let (w, h) = (grid.width, grid.height);
    let mut depth = vec![0_u32; w * h];
    // Steps through hot rock to the nearest tile that is not.
    for round in 1..=CRUST {
        let last = depth.clone();
        for (x, y) in (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y))) {
            let i = y * w + x;
            let near = [i - 1, i + 1, i - w, i + w];
            if hot[i] && near.iter().all(|j| last[*j] >= round - 1 && hot[*j]) {
                depth[i] = round;
            }
        }
    }
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        if depth[i] == CRUST && molten[i] {
            let tile = grid.tile_mut(x, y);
            tile.kind = TileKind::Magma;
            tile.temperature = 100.0;
            tile.heat_source = 0.5;
            tile.terrain_flags = flags::HOT_VENT;
        }
    }
    let basalt: Vec<usize> = (0..w * h)
        .filter(|i| grid.tile(i % w, i / w).kind == TileKind::Basalt)
        .collect();
    for i in basalt {
        for (dx, dy) in (-NEAR_VENTS..=NEAR_VENTS)
            .flat_map(|dy| (-NEAR_VENTS..=NEAR_VENTS).map(move |dx| (dx, dy)))
        {
            let (x, y) = ((i % w) as i32 + dx, (i / w) as i32 + dy);
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                continue;
            }
            let tile = grid.tile_mut(x as usize, y as usize);
            // The caverns behind the rock keep what they are.
            if tile.kind.is_water()
                && matches!(tile.biome, Biome::SunlitShallows | Biome::OpenOcean)
            {
                tile.biome = Biome::HydrothermalVent;
                tile.nutrients = tile.biome.initial_nutrients();
                tile.nutrient_regen = tile.biome.nutrient_regen();
                tile.h2s = tile.biome.h2s_baseline();
            }
        }
    }
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        if grid.tile(x, y).biome != Biome::HydrothermalVent || y + 1 >= h || x == 0 || x + 1 >= w {
            continue;
        }
        let basalt = |j: usize| grid.tile(j % w, j / w).kind == TileKind::Basalt;
        if [i - 1, i + 1, i + w].into_iter().any(basalt) && rng.random_range(0..vents) == 0 {
            let tile = grid.tile_mut(x, y);
            tile.terrain_flags |= flags::HOT_VENT | flags::VENT;
            tile.heat_source = 0.12;
            tile.nutrients = tile.nutrients.max(0.85);
            tile.nutrient_regen = tile.nutrient_regen.max(0.02);
            tile.h2s = tile.h2s.max(2.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_gen::Map;

    const SEEDS: [u64; 8] = [42, 7, 314, 5, 99, 777, 1001, 2026];

    #[test]
    fn a_hollow_is_one_small_sea_around_a_hot_chimney() {
        let map = Map::FirstSea(Shape::Hollow);
        for seed in SEEDS {
            let (w, h) = (map.width(Shape::HOLLOW), Shape::HOLLOW);
            let grid = map.generate(seed, w, h);
            let (_, sizes) = waters(&grid);
            assert_eq!(sizes.len(), 1, "seed {seed}: {sizes:?}");
            let (_, _, tiles) = grid.export_tiles();
            let count =
                |f: &dyn Fn(&crate::world::Tile) -> bool| tiles.iter().filter(|t| f(t)).count();
            let vents = count(&|t| t.kind.is_water() && t.terrain_flags & flags::VENT != 0);
            let magma = count(&|t| t.kind == TileKind::Magma);
            println!(
                "hollow,{seed},{w}x{h},water {},vents {vents},magma {magma}",
                sizes[0]
            );
            assert!((500..1300).contains(&sizes[0]), "seed {seed}: {sizes:?}");
            assert!(vents >= 4, "seed {seed}: {vents} vents");
            assert!(magma >= 3, "seed {seed}: {magma} magma");
        }
    }

    #[test]
    fn vents_climb_into_the_light_and_other_waters_stay_shut() {
        for (shape, seed) in Shape::ALL.iter().flat_map(|s| SEEDS.map(|n| (*s, n))) {
            for h in [80, 120, 160] {
                let grid = Map::FirstSea(shape).generate(seed, h * 4 / 3, h);
                let (w, _, tiles) = grid.export_tiles();
                let (of, sizes) = waters(&grid);
                let place = format!("{shape:?} {seed} {h}: {sizes:?}");
                let sea = (0..sizes.len()).max_by_key(|i| sizes[*i]).unwrap();
                assert!(sizes[sea] * 2 > sizes.iter().sum(), "{place}");
                let lit = |i: &usize| crate::world::noon_light(&grid, i % w, i / w);
                // Every other water is one whole pocket of its own kind.
                assert_eq!(sizes.len(), POCKETS.len() + 1, "{place}");
                for pocket in &POCKETS {
                    let homes: std::collections::HashSet<_> = (0..tiles.len())
                        .filter(|i| tiles[*i].biome == pocket.biome)
                        .filter_map(|i| of[i])
                        .collect();
                    assert!(homes.len() == 1 && !homes.contains(&sea), "{place}");
                }
                let floor: Vec<usize> = (0..tiles.len() - w)
                    .filter(|i| tiles[*i].biome == Biome::KelpForest && of[*i].is_some())
                    .filter(|i| tiles[i + w].kind.is_solid())
                    .collect();
                assert!(floor.iter().all(|i| of[*i] == Some(sea)), "{place}");
                let sunny = floor.iter().filter(|i| lit(i) > 0.4).count();
                assert!(sunny * 4 > floor.len() * 3, "{place}: {sunny} sunny");
                let vents: Vec<usize> = (0..tiles.len())
                    .filter(|i| tiles[*i].terrain_flags & (flags::VENT | flags::HOT_VENT) != 0)
                    .filter(|i| tiles[*i].h2s > 2.0)
                    .collect();
                assert!(vents.iter().all(|i| of[*i] == Some(sea)), "{place}");
                let dark = vents.iter().filter(|i| lit(i) < 0.4).count();
                assert!(dark >= 3, "{place}: {dark} dark");
                if shape == Shape::Volcano {
                    let lit = vents.iter().filter(|i| lit(i) > 1.0).count();
                    assert!(lit >= 2, "{place}: {lit} lit");
                }
            }
        }
    }

    #[test]
    #[ignore = "measurement, writes pictures to the folder in OUT"]
    fn sea_report() {
        for shape in Shape::ALL {
            for seed in SEEDS {
                let wide = std::env::var("WIDE").map_or(160, |w| w.parse().unwrap());
                let grid = Map::FirstSea(shape).generate(seed, wide, 120);
                let (w, h, tiles) = grid.export_tiles();
                let (of, sizes) = waters(&grid);
                let sea = (0..sizes.len()).max_by_key(|i| sizes[*i]).unwrap();
                let wet: usize = sizes.iter().sum();
                let vents: Vec<usize> = (0..w * h)
                    .filter(|i| tiles[*i].terrain_flags & flags::VENT != 0 && tiles[*i].h2s > 2.0)
                    .collect();
                let open: Vec<_> = vents.iter().filter(|i| of[**i] == Some(sea)).collect();
                let light = |i: usize| crate::world::noon_light(&grid, i % w, i / w);
                let lit = open.iter().filter(|i| light(***i) > 1.0).count();
                let dark = open.iter().filter(|i| light(***i) < 0.2).count();
                let mut others: Vec<_> = sizes.iter().filter(|s| **s != sizes[sea]).collect();
                others.sort();
                println!(
                    "sea,{shape:?},{seed},water {wet},sea {},vents {} of {},lit {lit},dark {dark},others {others:?}",
                    sizes[sea],
                    open.len(),
                    vents.len()
                );
                if let Ok(out) = std::env::var("OUT") {
                    let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
                    for (i, t) in tiles.iter().enumerate() {
                        let (r, g, b) = if vents.contains(&i) {
                            (255, 230, 60)
                        } else {
                            crate::world_gen::tile_color(&t.kind, t.biome)
                        };
                        ppm.extend([r, g, b]);
                    }
                    std::fs::write(format!("{out}/{shape:?}-{seed}.ppm"), ppm).unwrap();
                }
            }
        }
    }
}
