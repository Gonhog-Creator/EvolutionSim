//! Heat that passes through rock.
//!
//! In oceans with currents. Magma stays molten, rock conducts, water that touches
//! rock takes up its heat and carries it, and the open surface gives it to the
//! air. What one tile loses its neighbour gains. Sources and the numbers they
//! gave are in `docs/research/currents.md`.
use crate::world::{TileKind, WorldGrid};

/// Magma fresh from the deep, in °C. Basalt melts at 1000 to 1200.
const MOLTEN: f32 = 1100.0;
/// Heat that a cubic metre of sea water holds, in J per °C.
const WATER_HOLDS: f32 = 4.1e6;
/// The same for rock, compared with water.
const ROCK_HOLDS: f32 = 2.5e6 / WATER_HOLDS;
/// The air above a temperate sea, in °C. It takes all the heat it is given.
const AIR: f32 = 12.0;
/// Share of the difference to the air that surface water loses each second.
/// Wind and evaporation take about 40 W for every m² and °C. A day of the game
/// lasts 120 s, so what follows the day runs 720 times as fast.
const TO_AIR: f32 =
    40.0 * (86_400.0 / crate::world::DAY_LENGTH) / (WATER_HOLDS * crate::currents::TILE_METRES);

/// How well a tile conducts, in W/(m °C). Water next to rock is stirred, so only
/// the rock slows the heat there.
const fn conducts(kind: TileKind) -> f32 {
    match kind {
        TileKind::Sand | TileKind::Dirt => 2.0,
        TileKind::Basalt | TileKind::Magma | TileKind::Glowstone => 1.9,
        TileKind::Ice => 2.2,
        TileKind::Salt => 5.5,
        TileKind::Slime => 0.6,
        TileKind::Insulation => 0.03,
        TileKind::Stone | TileKind::Coral => 2.5,
        // Made to give and take heat quickly.
        TileKind::HeatSource | TileKind::HeatSink => 400.0,
        TileKind::Air | TileKind::Water | TileKind::PollutedWater | TileKind::BrineWater => 0.0,
    }
}

/// Share of a temperature difference that crosses between two neighbours each
/// second, in the heat that one tile of water holds. Water with water is not
/// covered, since currents carry heat there.
#[inline]
pub(crate) fn crossing(a: TileKind, b: TileKind) -> f32 {
    // From the middle of a tile to its side, over the heat a tile of water holds.
    const HALF: f32 =
        2.0 / (WATER_HOLDS * crate::currents::TILE_METRES * crate::currents::TILE_METRES);
    match (a.is_water(), b.is_water()) {
        (true, true) => 0.0,
        (true, false) if b == TileKind::Air => TO_AIR,
        (false, true) if a == TileKind::Air => TO_AIR,
        (true, false) => conducts(b) * HALF,
        (false, true) => conducts(a) * HALF,
        // Rock gives next to nothing to the air above it.
        _ if a == TileKind::Air || b == TileKind::Air => 0.0,
        _ => {
            let (a, b) = (conducts(a), conducts(b));
            HALF * a * b / (a + b)
        }
    }
}

/// The temperature of a tile that never changes.
#[inline]
pub(crate) fn held(kind: TileKind) -> Option<f32> {
    match kind {
        TileKind::Magma => Some(MOLTEN),
        TileKind::HeatSource => Some(80.0),
        TileKind::HeatSink => Some(-2.0),
        TileKind::Air => Some(AIR),
        _ => None,
    }
}

/// Warming of a tile of rock, in °C per second, from the heat it takes in.
#[inline]
pub(crate) fn in_rock(taken: f32) -> f32 {
    taken / ROCK_HOLDS
}

/// Give rock the temperatures it would reach if the water and magma around it
/// stayed as they are. Heat needs an hour through a few tiles, and the rock of a
/// new ocean has been there for ages.
pub(crate) fn settle_rock(grid: &mut WorldGrid) {
    /// Over-relaxation of the search.
    const RELAX: f32 = 1.9;
    let (w, h) = (grid.width, grid.height);
    let mut rock = Vec::new();
    for i in 0..w * h {
        let tile = grid.tile(i % w, i / w);
        if let Some(fixed) = held(tile.kind) {
            grid.tile_mut(i % w, i / w).temperature = fixed;
        } else if tile.kind.is_solid() {
            let (x, y) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then(|| i + w),
            ]
            .map(|j| {
                j.map_or((i, 0.0), |j| {
                    (j, crossing(tile.kind, grid.tile(j % w, j / w).kind))
                })
            });
            rock.push((i, near));
        }
    }
    for _ in 0..2000 {
        let mut most = 0.0_f32;
        for (i, near) in &rock {
            let total: f32 = near.iter().map(|n| n.1).sum();
            if total == 0.0 {
                continue;
            }
            let goal = near
                .iter()
                .map(|&(j, share)| share * grid.tile(j % w, j / w).temperature)
                .sum::<f32>()
                / total;
            let tile = grid.tile_mut(i % w, i / w);
            let change = RELAX * (goal - tile.temperature);
            tile.temperature += change;
            most = most.max(change.abs());
        }
        if most < 0.01 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currents::Currents;
    use crate::world::{Tile, flags};

    /// Rock all over, at 10 °C.
    fn block(w: usize, h: usize) -> WorldGrid {
        let mut grid = WorldGrid::new(w, h);
        for i in 0..w * h {
            *grid.tile_mut(i % w, i / w) = Tile::default_water(0.0);
            set(&mut grid, (i % w, i / w), TileKind::Basalt, 10.0);
        }
        grid
    }

    fn set(grid: &mut WorldGrid, (x, y): (usize, usize), kind: TileKind, celsius: f32) {
        let tile = grid.tile_mut(x, y);
        (tile.kind, tile.temperature) = (kind, celsius);
        tile.terrain_flags = if kind.is_solid() { flags::OBSTACLE } else { 0 };
    }

    /// Heat of everything, in °C of a tile of water.
    fn heat(grid: &WorldGrid) -> f64 {
        let (_, _, tiles) = grid.export_tiles();
        tiles
            .iter()
            .map(|t| {
                let holds = if t.kind.is_solid() { ROCK_HOLDS } else { 1.0 };
                f64::from(t.temperature * holds)
            })
            .sum()
    }

    fn run(grid: &mut WorldGrid, seconds: usize) {
        let mut flow = Currents::new(true);
        for _ in 0..seconds * 60 {
            grid.flowing_step(1.0 / 60.0, &mut flow);
        }
    }

    #[test]
    fn what_rock_loses_the_water_gains() {
        let mut grid = block(16, 12);
        for (x, y) in (3..13).flat_map(|x| (2..8).map(move |y| (x, y))) {
            set(&mut grid, (x, y), TileKind::Water, 10.0);
        }
        for x in 4..12 {
            set(&mut grid, (x, 8), TileKind::Basalt, 400.0);
        }
        let water = |g: &WorldGrid| (3..13).map(|x| g.tile(x, 7).temperature).sum::<f32>();
        let (before, cool) = (heat(&grid), water(&grid));
        run(&mut grid, 60);
        assert!(water(&grid) > cool + 1.0, "{}", water(&grid));
        let drift = (heat(&grid) - before).abs() / before;
        assert!(drift < 1e-4, "{drift}");
    }

    #[test]
    fn settled_rock_stays_settled_and_falls_evenly() {
        let mut grid = block(9, 12);
        for x in 0..9 {
            set(&mut grid, (x, 0), TileKind::Air, AIR);
            set(&mut grid, (x, 1), TileKind::Water, AIR);
            set(&mut grid, (x, 11), TileKind::Magma, 100.0);
        }
        settle_rock(&mut grid);
        let column: Vec<f32> = (2..11).map(|y| grid.tile(4, y).temperature).collect();
        let steps: Vec<f32> = column.windows(2).map(|p| p[1] - p[0]).collect();
        assert_eq!(grid.tile(4, 11).temperature, MOLTEN);
        assert!(
            steps.iter().all(|s| (s - steps[0]).abs() < 0.5),
            "{steps:?}"
        );
        run(&mut grid, 10);
        for (y, was) in (3..11).zip(&column[1..]) {
            let now = grid.tile(4, y).temperature;
            assert!((now - was).abs() < 0.5, "{was} {now}");
        }
    }

    #[test]
    fn warm_water_cools_under_the_sky() {
        let mut grid = block(12, 8);
        for x in 1..11 {
            set(&mut grid, (x, 0), TileKind::Air, AIR);
            (1..6).for_each(|y| set(&mut grid, (x, y), TileKind::Water, 35.0));
        }
        let before = heat(&grid);
        run(&mut grid, 60);
        assert!(heat(&grid) < before - 20.0);
        assert_eq!(grid.tile(5, 0).temperature, AIR);
    }

    /// Follows the default sea. SEED and MINUTES.
    #[test]
    #[ignore = "measurement"]
    fn heat_report() {
        use crate::{first_sea::Shape, world_gen::Map};
        let number =
            |n: &str, other: u64| std::env::var(n).map_or(other, |v| v.parse::<u64>().unwrap());
        let (seed, minutes) = (number("SEED", 42), number("MINUTES", 30));
        let mut grid = Map::FirstSea(Shape::Volcano).generate(seed, 160, 120);
        settle_rock(&mut grid);
        let mut flow = Currents::new(true).with_tide(true);
        let (of, sizes) = crate::first_sea::waters(&grid);
        let sea = (0..sizes.len()).max_by_key(|i| sizes[*i]).unwrap();
        let mine: Vec<usize> = (0..of.len()).filter(|i| of[*i] == Some(sea)).collect();
        println!("seed,minute,sea,near_vents,hottest,over_35,surface,fast_rise,ms_per_tick");
        for minute in 1..=minutes as usize {
            let begun = std::time::Instant::now();
            for _ in 0..3600 {
                grid.flowing_step(1.0 / 60.0, &mut flow);
            }
            let ms = begun.elapsed().as_secs_f64() / 3.6;
            if minute > 1 && !minute.is_multiple_of(5) {
                continue;
            }
            let of = |i: &usize| grid.tile(i % 160, i / 160);
            let mean = |all: &mut dyn Iterator<Item = f32>| {
                let all: Vec<f32> = all.collect();
                all.iter().sum::<f32>() / all.len() as f32
            };
            let mut rise: Vec<f32> = mine
                .iter()
                .map(|i| flow.rise(i % 160, i / 160) * 20.0)
                .collect();
            rise.sort_by(f32::total_cmp);
            println!(
                "{seed},{minute},{:.1},{:.1},{:.1},{},{:.1},{:.2},{ms:.3}",
                mean(&mut mine.iter().map(|i| of(i).temperature)),
                mean(
                    &mut mine
                        .iter()
                        .filter(|i| of(i).biome == crate::biomes::Biome::HydrothermalVent)
                        .map(|i| of(i).temperature)
                ),
                mine.iter().map(|i| of(i).temperature).fold(0.0, f32::max),
                mine.iter().filter(|i| of(i).temperature > 35.0).count(),
                mean(
                    &mut mine
                        .iter()
                        .filter(|i| **i >= 160 && of(&(*i - 160)).kind == TileKind::Air)
                        .map(|i| of(i).temperature)
                ),
                rise[rise.len() * 99 / 100],
            );
        }
    }
}
