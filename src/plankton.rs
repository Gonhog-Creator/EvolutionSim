//! Life too small and too many to draw. Each tile of water holds an amount of
//! it, which drifts and spreads with the water. An ocean without plankton has no
//! `Plankton` and pays nothing.
use crate::currents::Currents;
use crate::world::{DX, Tile};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// How fast plankton spreads through still water, m²/s. The same as nutrients.
const SPREAD: f32 = crate::world::D_NUTRIENTS;

/// The kinds of plankton, as places in one entry of `Plankton::living`.
pub const LIGHT: usize = 0;
pub const GAS: usize = 1;

/// Plankton per tile, in units of `Tile::nutrients`, first the kind that lives on
/// light and then the kind that lives on vent gas. No amount is too much.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plankton {
    pub living: Vec<[f32; 2]>,
    /// The amounts after a step while the old ones are still read.
    #[serde(skip)]
    next: Vec<[f32; 2]>,
}

impl Plankton {
    /// Water for `tiles` tiles without any life in it yet.
    pub fn barren(tiles: usize) -> Self {
        Self {
            living: vec![[0.0; 2]; tiles],
            next: Vec::new(),
        }
    }

    /// All plankton of the ocean, both kinds together.
    pub(crate) fn total(&self) -> f64 {
        self.living.iter().flatten().map(|v| f64::from(*v)).sum()
    }

    /// Spread and carry everything for `dt` seconds. Nothing enters rock or air,
    /// and nothing is made or lost.
    pub(crate) fn drift(&mut self, tiles: &[Tile], w: usize, dt: f32, flow: Option<&Currents>) {
        let old = &self.living;
        debug_assert_eq!(old.len(), tiles.len());
        self.next.resize(old.len(), [0.0; 2]);
        let share = SPREAD * dt / (DX * DX);
        let rows = self.next.par_chunks_exact_mut(w).with_min_len(16);
        rows.enumerate().for_each(|(y, next)| {
            for (x, new) in next.iter_mut().enumerate() {
                let i = y * w + x;
                let here = old[i];
                *new = here;
                if !tiles[i].kind.is_water() {
                    continue;
                }
                let sides = [
                    (x > 0, i.wrapping_sub(1)),
                    (x + 1 < w, i + 1),
                    (y > 0, i.wrapping_sub(w)),
                    (i + w < old.len(), i + w),
                ];
                for (inside, j) in sides {
                    if inside && tiles[j].kind.is_water() {
                        for k in 0..2 {
                            new[k] += share * (old[j][k] - here[k]);
                        }
                    }
                }
                if let Some(flow) = flow {
                    let (speed, from) = flow.sources(x, y);
                    for (v, j) in speed.into_iter().zip(from) {
                        for k in 0..2 {
                            new[k] += dt * v * old[j][k];
                        }
                    }
                }
                *new = new.map(|v| v.max(0.0));
            }
        });
        std::mem::swap(&mut self.living, &mut self.next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{first_sea::Shape, world::WorldGrid, world_gen::Map};

    fn sea() -> WorldGrid {
        let map = Map::FirstSea(Shape::Volcano);
        let mut grid = map.generate(42, map.width(120), 120);
        let mut plankton = Plankton::barren(grid.width * grid.height);
        for (i, tile) in grid.export_tiles().2.iter().enumerate() {
            if tile.kind.is_water() {
                // Rich and empty tiles side by side are the hardest case.
                plankton.living[i] = [(i % 7) as f32 * 9.0, (i % 3) as f32];
            }
        }
        grid.plankton = Some(plankton);
        grid
    }

    fn totals(grid: &WorldGrid) -> [f64; 2] {
        let living = &grid.plankton.as_ref().unwrap().living;
        [LIGHT, GAS].map(|k| living.iter().map(|v| f64::from(v[k])).sum())
    }

    #[test]
    fn drifting_makes_and_loses_nothing() {
        for flows in [false, true] {
            let mut grid = sea();
            let start = grid.plankton.clone().unwrap().living;
            let before = totals(&grid);
            let mut flow = Currents::new(flows).with_tide(flows);
            for _ in 0..3600 {
                if flows {
                    grid.flowing_step(1.0 / 60.0, &mut flow);
                } else {
                    grid.physics_step(1.0 / 60.0);
                }
            }
            let after = totals(&grid);
            for k in [LIGHT, GAS] {
                let off = (after[k] / before[k] - 1.0).abs();
                assert!(off < 1e-4, "flows {flows}, kind {k}: {off}");
            }
            let now = &grid.plankton.as_ref().unwrap().living;
            assert_ne!(&start, now);
            for (tile, amount) in grid.export_tiles().2.iter().zip(now) {
                assert!(amount.iter().all(|v| v.is_finite() && *v >= 0.0));
                assert!(tile.kind.is_water() || *amount == [0.0; 2]);
            }
        }
    }

    /// The water itself must not notice what lives in it.
    #[test]
    fn plankton_leaves_the_water_as_it_was() {
        let mut with = sea();
        let mut without = with.clone();
        without.plankton = None;
        for grid in [&mut with, &mut without] {
            let mut flow = Currents::new(true).with_tide(true);
            (0..600).for_each(|_| grid.flowing_step(1.0 / 60.0, &mut flow));
        }
        let bits = |grid: &WorldGrid| -> Vec<_> {
            let tiles = grid.export_tiles().2.iter();
            tiles
                .map(|t| [t.temperature, t.oxygen, t.nutrients, t.h2s].map(f32::to_bits))
                .collect()
        };
        assert!(bits(&with) == bits(&without));
    }

    /// Cost of one pass over the first sea.
    #[test]
    #[ignore = "measurement"]
    fn drift_cost() {
        let mut grid = sea();
        let mut flow = Currents::new(true).with_tide(true);
        (0..600).for_each(|_| grid.flowing_step(1.0 / 60.0, &mut flow));
        let mut plankton = grid.plankton.take().unwrap();
        let mut spent: Vec<_> = (0..2000)
            .map(|_| {
                let begun = std::time::Instant::now();
                plankton.drift(grid.export_tiles().2, grid.width, 0.1, Some(&flow));
                begun.elapsed()
            })
            .collect();
        spent.sort();
        println!("drift,median {:?},p95 {:?}", spent[1000], spent[1900]);
    }
}
