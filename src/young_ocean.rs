//! The chemistry of an ocean that starts without oxygen.
//!
//! Oxygen comes only from what lives in the water. The air is a finite store that
//! the sea fills, and vent gases and dissolved iron use oxygen up. Nothing here
//! makes oxygen or waits for a date. See `docs/research/oxygen.md`.

use crate::world::{Tile, TileKind, do_saturation, flags};
use serde::{Deserialize, Serialize};

/// Ticks between two rounds of chemistry.
const EVERY: u32 = 6;
/// Share of a gas that one mg/L of oxygen uses up each second. An assumption. It
/// makes the two disappear within a minute of meeting, half a day here.
const REACTION: f32 = 0.01;
/// The same in an ocean with today's air, whose water holds hardly any iron to
/// speed it up. Sulfide halves in 50 hours at 25 °C (Millero and others 1987), or
/// 250 seconds here, at about 7 mg/L of oxygen.
const CALM_REACTION: f32 = 0.0004;
/// Oxygen used up by each mg of hydrogen sulfide, methane and dissolved iron.
/// Two molecules of oxygen for each of the gases, one for four atoms of iron.
const NEED: [f32; 3] = [1.88, 4.0, 0.143];
/// Carbon dioxide from each mg of methane.
const BURNT: f32 = 2.75;
/// Iron in the first water, in mg/L. An assumption.
const IRON: f32 = 5.0;
/// Speed of exchange between air and water, as in `world.rs`.
const EXCHANGE: f32 = 0.01;
/// Iron bound by each mg of hydrogen sulfide, one atom for each molecule. The two
/// make a black mineral that sinks.
const IRON_BOUND: f32 = 1.64;
/// Hydrogen from each hot vent, in mg/L a second. Thirteen molecules for each of
/// hydrogen sulfide, as at vents in iron-rich rock. Such rock was common early on.
const HYDROGEN: f32 = 0.077;
/// Hydrogen over sulfide in the water that a new ocean starts with, in mg.
const HYDROGEN_SHARE: f32 = HYDROGEN / 0.1;
/// Oxygen the air holds at today's level, in mg/L for each tile of water. The
/// sea of today holds about as much. Real air holds far more, which would take
/// years of play to fill.
const AIR: f64 = 10.0;

/// Where oxygen went since the ocean began, in mg/L times tiles.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Used {
    pub sulfide: f64,
    pub methane: f64,
    pub iron: f64,
}

/// Hydrogen since the ocean began, in mg/L times tiles. What came minus what
/// escaped and what is still in the water is what cells have eaten.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hydrogen {
    pub came: f64,
    pub escaped: f64,
}

/// Hydrogen sulfide that left the water without oxygen, in mg/L times tiles.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sulfide {
    pub escaped: f64,
    /// Bound to iron.
    pub sunk: f64,
}

/// Let oxygen break down vent gases for `dt` seconds in one tile of an ocean with
/// today's air. Takes hydrogen sulfide, methane and carbon dioxide, and returns
/// what they become.
///
/// The oxygen is not taken from the water. The map is a small slice of a sea, with
/// far more vents for its water than a real one, and charging for them empties the
/// sea of oxygen within hours. See `docs/research/first-sea.md`.
#[inline]
pub(crate) fn burn([sulfide, methane, carbon]: [f32; 3], oxygen: f32, dt: f32) -> [f32; 3] {
    let met = (CALM_REACTION * oxygen * dt).clamp(0.0, 1.0);
    [
        sulfide * (1.0 - met),
        methane * (1.0 - met),
        (carbon + methane * met * BURNT).min(5.0),
    ]
}

/// World rule. Absent in every ocean that has today's air.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YoungOcean {
    /// Oxygen in the air, and what it would hold at today's level.
    air: f64,
    full: f64,
    /// Iron dissolved in each tile. It does not drift with the water.
    iron: Vec<f32>,
    pub used: Used,
    pub hydrogen: Hydrogen,
    pub sulfide: Sulfide,
    ticks: u32,
}

impl YoungOcean {
    /// Take all oxygen out of an ocean and fill it with iron. Water that holds
    /// vent sulfide gets the hydrogen that comes with it.
    pub(crate) fn begin(tiles: &mut [Tile]) -> Self {
        let mut water = 0;
        let mut hydrogen = Hydrogen::default();
        for tile in tiles.iter_mut() {
            tile.oxygen = 0.0;
            tile.h2 = 0.0;
            if tile.kind.is_water() {
                tile.h2 = tile.h2s * HYDROGEN_SHARE;
                hydrogen.came += f64::from(tile.h2);
            }
            water += usize::from(tile.kind.is_water());
        }
        Self {
            air: 0.0,
            full: water as f64 * AIR,
            iron: vec![IRON; tiles.len()],
            used: Used::default(),
            hydrogen,
            sulfide: Sulfide::default(),
            ticks: 0,
        }
    }

    /// Oxygen in the air as a share of today's.
    pub fn air_share(&self) -> f32 {
        (self.air / self.full.max(1.0)) as f32
    }

    /// Share of the first iron that is still dissolved.
    pub fn iron_left(&self, tiles: &[Tile]) -> f32 {
        let water = tiles.iter().zip(&self.iron);
        let water = water.filter(|(tile, _)| tile.kind.is_water());
        let (count, sum) = water.fold((0, 0.0), |(n, sum), (_, iron)| (n + 1, sum + iron));
        sum / (count.max(1) as f32 * IRON)
    }

    /// Advance one simulation tick.
    pub(crate) fn step(&mut self, tiles: &mut [Tile], width: usize, dt: f32) {
        self.ticks = (self.ticks + 1) % EVERY;
        if self.ticks != 0 || self.iron.len() != tiles.len() {
            return;
        }
        let dt = dt * EVERY as f32;
        for i in 0..tiles.len() {
            if !tiles[i].kind.is_water() {
                continue;
            }
            if i >= width && tiles[i - width].kind == TileKind::Air {
                let tile = &mut tiles[i];
                let even = do_saturation(tile.temperature).max(0.0) * self.air_share();
                let taken = (EXCHANGE * dt * (even - tile.oxygen)).min(self.air as f32);
                let before = tile.oxygen;
                tile.oxygen = (before + taken).max(0.0);
                self.air -= f64::from(tile.oxygen - before);
                // Hydrogen that reaches the air rises to space.
                let gone = tile.h2 * (EXCHANGE * dt);
                tile.h2 -= gone;
                self.hydrogen.escaped += f64::from(gone);
                let gone = tile.h2s * (EXCHANGE * dt);
                tile.h2s -= gone;
                self.sulfide.escaped += f64::from(gone);
            }
            let tile = &mut tiles[i];
            if tile.terrain_flags & (flags::VENT | flags::HOT_VENT) != 0 {
                tile.h2 += HYDROGEN * dt;
                self.hydrogen.came += f64::from(HYDROGEN * dt);
            }
            if tile.h2s > 0.0 && self.iron[i] > 0.0 {
                let met = (REACTION * self.iron[i] * dt).min(1.0);
                let sunk = (tile.h2s * met).min(self.iron[i] / IRON_BOUND);
                tile.h2s -= sunk;
                self.iron[i] = (self.iron[i] - sunk * IRON_BOUND).max(0.0);
                self.sulfide.sunk += f64::from(sunk);
            }
            if tile.oxygen > 0.0 {
                self.react(tile, i, dt);
            }
        }
    }

    /// Let oxygen use up what it meets in one tile, until one of them runs out.
    fn react(&mut self, tile: &mut Tile, i: usize, dt: f32) {
        let met = (REACTION * tile.oxygen * dt).min(1.0);
        let [sulfide, methane, iron] = [tile.h2s, tile.ch4, self.iron[i]].map(|v| v.max(0.0) * met);
        let need = [sulfide * NEED[0], methane * NEED[1], iron * NEED[2]];
        let total: f32 = need.iter().sum();
        if total <= 0.0 {
            return;
        }
        let part = (tile.oxygen / total).min(1.0);
        tile.oxygen = (tile.oxygen - total * part).max(0.0);
        tile.h2s -= sulfide * part;
        tile.ch4 -= methane * part;
        tile.co2 = (tile.co2 + methane * part * BURNT).min(5.0);
        self.iron[i] -= iron * part;
        self.used.sulfide += f64::from(need[0] * part);
        self.used.methane += f64::from(need[1] * part);
        self.used.iron += f64::from(need[2] * part);
    }

    #[cfg(test)]
    fn oxygen(&self, tiles: &[Tile]) -> f64 {
        let water: f64 = tiles.iter().map(|t| f64::from(t.oxygen)).sum();
        water + self.air + self.used.sulfide + self.used.methane + self.used.iron
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currents::Currents;
    use crate::world::WorldGrid;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn oxygen_burns_vent_gas_at_the_measured_pace() {
        // Sulfide halves in 50 hours of a 24-hour day, 250 seconds of ours.
        let mut water = [1.0, 0.0, 0.4];
        for _ in 0..250 {
            water = burn(water, 7.0, 1.0);
        }
        assert!((water[0] - 0.5).abs() < 0.02, "{water:?}");
        assert_eq!(water[2], 0.4);

        // Methane leaves carbon dioxide, and nothing burns without oxygen.
        let after = burn([1.0, 0.5, 0.4], 7.0, 10.0);
        assert!(after[1] < 0.5);
        assert!((after[2] - 0.4 - (0.5 - after[1]) * BURNT).abs() < 1e-6);
        assert_eq!(burn([3.0, 3.0, 0.4], 0.0, 60.0), [3.0, 3.0, 0.4]);
        assert_eq!(burn([3.0, 0.0, 0.4], 10.0, 1e5)[0], 0.0);
    }

    /// Run a young ocean in which sunlit water gains oxygen, `made` mg/L a second.
    fn run(grid: &mut WorldGrid, flow: &mut Currents, made: f32, seconds: usize) -> f64 {
        let lit: Vec<_> = (0..grid.width)
            .flat_map(|x| (0..grid.height).map(move |y| (x, y)))
            .filter(|(x, y)| grid.tile(*x, *y).kind.is_water())
            .filter(|(x, y)| crate::world::noon_light(grid, *x, *y) > 2.0)
            .collect();
        assert!(lit.len() > 100);
        for _ in 0..seconds * 60 {
            for (x, y) in &lit {
                grid.tile_mut(*x, *y).oxygen += made * DT;
            }
            grid.flowing_step(DT, flow);
        }
        lit.len() as f64 * f64::from(made) * seconds as f64
    }

    fn ocean(seed: u64) -> (WorldGrid, Currents) {
        let mut grid = crate::world_gen::generate_basin(seed, 120, 120);
        grid.make_young();
        (grid, Currents::new(true).with_tide(true))
    }

    #[test]
    fn an_ocean_without_makers_of_oxygen_never_gains_any() {
        let (mut grid, mut flow) = ocean(7);
        run(&mut grid, &mut flow, 0.0, 60);
        let (_, _, tiles) = grid.export_tiles();
        assert!(tiles.iter().all(|t| t.oxygen == 0.0));
        let young = grid.young.as_ref().unwrap();
        assert_eq!((young.air_share(), young.used), (0.0, Used::default()));
        // Sulfide binds iron without any oxygen, and nothing else takes it.
        let water = tiles.iter().filter(|t| t.kind.is_water()).count();
        let gone = (1.0 - f64::from(young.iron_left(tiles))) * water as f64 * f64::from(IRON);
        let bound = young.sulfide.sunk * f64::from(IRON_BOUND);
        assert!(
            bound > 0.0 && (gone / bound - 1.0).abs() < 0.02,
            "{gone} {bound}"
        );
    }

    #[test]
    fn oxygen_is_used_up_first_and_every_bit_is_accounted_for() {
        let (mut grid, mut flow) = ocean(7);
        let (mut made, mut iron) = (0.0, 1.0);
        for _ in 0..4 {
            made += run(&mut grid, &mut flow, 0.02, 60);
            let tiles = grid.export_tiles().2;
            let young = grid.young.as_ref().unwrap();
            let gap = young.oxygen(tiles) / made - 1.0;
            assert!(gap.abs() < 0.02, "{gap}");
            let left = young.iron_left(tiles);
            assert!(left < iron);
            iron = left;
        }
        let young = grid.young.as_ref().unwrap();
        assert!(young.used.iron > 0.0 && young.air_share() > 0.0);
    }

    /// How much of the water, the vents and the seeps the open sea reaches.
    #[test]
    #[ignore = "measurement"]
    fn reach_report() {
        use crate::world::flags::{COLD_VENT, HOT_VENT, VENT};
        for seed in [42, 7, 314, 5, 99, 777, 1001, 2026] {
            let grid = crate::world_gen::generate_basin(seed, 120, 120);
            let (w, h, tiles) = grid.export_tiles();
            let wet = |i: usize| tiles[i].kind.is_water();
            let mut seen = vec![false; w * h];
            let mut queue: Vec<usize> = (w..w * h)
                .filter(|i| wet(*i) && tiles[i - w].kind == TileKind::Air)
                .collect();
            while let Some(i) = queue.pop() {
                if std::mem::replace(&mut seen[i], true) {
                    continue;
                }
                let (x, y) = (i % w, i / w);
                let near = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < w).then(|| i + 1),
                    (y > 0).then(|| i - w),
                    (y + 1 < h).then(|| i + w),
                ];
                queue.extend(near.into_iter().flatten().filter(|j| wet(*j) && !seen[*j]));
            }
            let share = |of: &dyn Fn(usize) -> bool| {
                let all = (0..w * h).filter(|i| wet(*i) && of(*i)).count();
                let open = (0..w * h).filter(|i| seen[*i] && of(*i)).count();
                format!("{open} of {all}")
            };
            let has = |flag: u16| move |i: usize| tiles[i].terrain_flags & flag != 0;
            println!(
                "reach,{seed},water {},hot vents {},cold {}",
                share(&|_| true),
                share(&has(VENT | HOT_VENT)),
                share(&has(COLD_VENT))
            );
        }
    }

    #[test]
    fn hydrogen_from_vents_drifts_and_is_accounted_for() {
        use crate::first_sea::Shape::Volcano;
        use crate::world_gen::Map;
        for flowing in [true, false] {
            let mut grid = Map::FirstSea(Volcano).generate(7, 160, 120);
            grid.make_young();
            let held = |grid: &WorldGrid| -> f64 {
                grid.export_tiles().2.iter().map(|t| f64::from(t.h2)).sum()
            };
            let start = held(&grid);
            let mut flow = Currents::new(true).with_tide(true);
            for _ in 0..60 * 60 {
                if flowing {
                    grid.flowing_step(DT, &mut flow);
                } else {
                    grid.physics_step(DT);
                }
            }
            let account = grid.young.as_ref().unwrap().hydrogen;
            assert!(account.came > start + 50.0);
            let tiles = grid.export_tiles().2;
            assert!(tiles.iter().all(|t| t.h2 == 0.0 || t.kind.is_water()));
            let gap = (held(&grid) + account.escaped) / account.came - 1.0;
            println!("flowing {flowing}: {account:?} gap {gap}");
            // Still water has no real flow, so only currents must balance.
            assert!(!flowing || gap.abs() < 0.02, "{gap}");
            assert!(!flowing || account.escaped > 0.0);
        }
    }

    /// Gas in the water next to hot vents of the first sea, minute by minute.
    #[test]
    #[ignore = "measurement"]
    fn vent_gas_report() {
        use crate::first_sea::Shape::Volcano;
        let number =
            |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse().unwrap());
        for seed in [number("SEED", 42)] {
            let mut grid = crate::world_gen::Map::FirstSea(Volcano).generate(seed, 160, 120);
            grid.make_young();
            let mut flow = Currents::new(true).with_tide(true);
            let mut spent = 0.0;
            for minute in 0..=number("MINUTES", 10) {
                let (w, _, tiles) = grid.export_tiles();
                let hot = |i: usize| tiles[i].terrain_flags & (flags::VENT | flags::HOT_VENT) != 0;
                let vents = (0..tiles.len()).filter(|i| tiles[*i].kind.is_water() && hot(*i));
                let vents: Vec<usize> = vents.collect();
                let lit = |i: &&usize| crate::world::noon_light(&grid, *i % w, *i / w) > 1.0;
                let mean = |of: fn(&Tile) -> f32, all: &[usize]| {
                    all.iter().map(|i| of(&tiles[*i])).sum::<f32>() / all.len() as f32
                };
                let bright: Vec<usize> = vents.iter().filter(lit).copied().collect();
                let all = (0..tiles.len()).filter(|i| tiles[*i].kind.is_water());
                let sunny: Vec<usize> = all.filter(|i| lit(&i)).collect();
                let clear = sunny.iter().filter(|i| tiles[**i].h2s < 0.5).count();
                let iron = grid.young.as_ref().unwrap().iron_left(tiles);
                let rich = |least: f32| tiles.iter().filter(|t| t.h2s >= least).count();
                println!(
                    "gas,{seed},{minute},vent h2s {:.2} h2 {:.2},lit vent h2s {:.2} h2 {:.2},tiles h2s>2 {} >0.5 {},sunny {} clear {clear},iron {iron:.2},ms {spent:.3}",
                    mean(|t| t.h2s, &vents),
                    mean(|t| t.h2, &vents),
                    mean(|t| t.h2s, &bright),
                    mean(|t| t.h2, &bright),
                    rich(2.0),
                    rich(0.5),
                    sunny.len(),
                );
                let start = std::time::Instant::now();
                (0..3600).for_each(|_| grid.flowing_step(DT, &mut flow));
                spent = start.elapsed().as_secs_f64() / 3.6;
            }
        }
    }

    #[test]
    fn a_reaction_stops_when_either_side_runs_out() {
        let mut tiles = vec![Tile::default_water(3.0); 2];
        let mut young = YoungOcean::begin(&mut tiles);
        // Iron would take up sulfide too.
        young.iron.fill(0.0);
        tiles[0].oxygen = 1.0;
        tiles[0].h2s = 10.0;
        tiles[1].oxygen = 9.0;
        tiles[1].h2s = 1.0;
        let before = young.oxygen(&tiles);
        (0..60 * 600).for_each(|_| young.step(&mut tiles, 2, DT));
        assert!(tiles[0].oxygen < 0.02 && tiles[0].h2s > 9.0);
        assert!(tiles[1].h2s < 1e-4 && tiles[1].oxygen > 6.0);
        assert!((young.oxygen(&tiles) - before).abs() < 1e-3);
    }
}
