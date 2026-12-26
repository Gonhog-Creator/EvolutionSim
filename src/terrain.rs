//! How far things in the water are from anything they cannot enter.
//!
//! Rock, magma and air all block. Most of the ocean is open, so each tile
//! first answers from one stored byte whether rock is near enough to matter.
use bevy::prelude::*;

use crate::world::WorldGrid;

/// Rings of tiles around rock that the stored byte tells apart.
const RINGS: u8 = 5;

/// Distances to blocked tiles in world units.
#[derive(Clone, Copy)]
pub struct Rock<'a> {
    grid: &'a WorldGrid,
    rings: &'a [u8],
    /// Half the world, and the size of a tile with its inverse.
    half: Vec2,
    tile: Vec2,
    per_unit: Vec2,
}

impl<'a> Rock<'a> {
    /// The rings are kept with the grid and built on first use. Rock does not
    /// change while a world runs.
    pub fn new(grid: &'a WorldGrid, world: Vec2) -> Self {
        Self {
            grid,
            rings: grid.rock_rings.get_or_init(|| rings(grid)),
            half: world / 2.,
            tile: world / Vec2::new(grid.width as f32, grid.height as f32),
            per_unit: Vec2::new(grid.width as f32, grid.height as f32) / world,
        }
    }

    /// Distance of every tile to rock in tiles, which tells when rock changed.
    pub fn rings(&self) -> &[u8] {
        self.rings
    }

    /// World position of the middle of tile `i`.
    pub fn middle(&self, i: usize) -> Vec2 {
        let at = Vec2::new((i % self.grid.width) as f32, (i / self.grid.width) as f32) + 0.5;
        let at = at * self.tile;
        Vec2::new(at.x - self.half.x, self.half.y - at.y)
    }

    /// The point in tiles from the top left corner, y down like the grid.
    fn tiles(&self, at: Vec2) -> Vec2 {
        Vec2::new(at.x + self.half.x, self.half.y - at.y) * self.per_unit
    }

    /// Whether nothing blocked lies within `reach` of the point. A quick look
    /// that may say no when the answer is yes.
    pub fn open(&self, at: Vec2, reach: f32) -> bool {
        let p = self.tiles(at);
        let last = Vec2::new(self.grid.width as f32, self.grid.height as f32) - 1.;
        let tile = p.floor().clamp(Vec2::ZERO, last);
        let ring = self.rings[tile.y as usize * self.grid.width + tile.x as usize];
        if ring == 0 {
            return false;
        }
        // A blocked tile `ring` steps away leaves the tiles between clear, and
        // the rest of this one.
        let inside = (p - tile).min(tile + 1. - p) * self.tile;
        inside.min_element() + (ring - 1) as f32 * self.tile.min_element() >= reach
    }

    /// Distance to the closest blocked tile, no more than `reach`. It is zero
    /// inside one.
    pub fn gap(&self, at: Vec2, reach: f32) -> f32 {
        if self.open(at, reach) {
            return reach;
        }
        let p = self.tiles(at);
        let r = reach * self.per_unit;
        let last = Vec2::new(self.grid.width as f32, self.grid.height as f32) - 1.;
        let from = (p - r).floor().clamp(Vec2::ZERO, last).as_uvec2();
        let to = (p + r).floor().clamp(Vec2::ZERO, last).as_uvec2();
        let mut best = reach * reach;
        for y in from.y..=to.y {
            for x in from.x..=to.x {
                // Zero means blocked, and avoids touching the large tiles.
                if self.rings[y as usize * self.grid.width + x as usize] == 0 {
                    let corner = Vec2::new(x as f32, y as f32);
                    let away = (p - p.clamp(corner, corner + 1.)) * self.tile;
                    best = best.min(away.length_squared());
                }
            }
        }
        best.sqrt()
    }

    /// Whether a stalk from `base` keeps `radius` clear of rock from its middle
    /// on. Its foot may touch what it grows from.
    pub fn clears(&self, base: Vec2, along: Vec2, radius: f32) -> bool {
        [0.5, 0.75, 1.].into_iter().all(|t| {
            let at = base + along * t;
            self.open(at, radius) || self.gap(at, radius) >= radius
        })
    }
}

/// Steps from each tile to the nearest blocked one, diagonals included.
fn rings(grid: &WorldGrid) -> Vec<u8> {
    let (w, h) = (grid.width, grid.height);
    let mut rings: Vec<u8> = (0..w * h)
        .map(|i| {
            if grid.tile(i % w, i / w).kind.is_water() {
                RINGS
            } else {
                0
            }
        })
        .collect();
    for step in 1..RINGS {
        let old = rings.clone();
        for y in 0..h {
            for x in 0..w {
                let beside = (y.saturating_sub(1)..(y + 2).min(h))
                    .any(|v| (x.saturating_sub(1)..(x + 2).min(w)).any(|u| old[v * w + u] < step));
                if beside && old[y * w + x] > step {
                    rings[y * w + x] = step;
                }
            }
        }
    }
    rings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Tile, TileKind};

    /// Water, 20 units a tile, with rock at tile 10,10.
    fn pool() -> WorldGrid {
        let mut grid = WorldGrid::new(21, 21);
        for i in 0..21 * 21 {
            *grid.tile_mut(i % 21, i / 21) = Tile::default_water(0.);
        }
        grid.tile_mut(10, 10).kind = TileKind::Stone;
        grid
    }

    #[test]
    fn distances_match_a_slow_search() {
        let grid = pool();
        let rock = Rock::new(&grid, Vec2::splat(420.));
        // The rock covers -10 to 10 on both axes.
        for (at, expected) in [
            (Vec2::ZERO, 0.),
            (Vec2::new(25., 3.), 15.),
            (Vec2::new(-13., -14.), 5.),
            (Vec2::new(0., 45.), 35.),
            (Vec2::new(150., 0.), 50.),
        ] {
            assert!((rock.gap(at, 50.) - expected).abs() < 1e-3, "{at}");
        }
        for i in 0..4000 {
            let at = Vec2::new((i % 80) as f32 - 40., (i / 80) as f32 * 1.6 - 40.) * 4.;
            let exact = (at - at.clamp(Vec2::splat(-10.), Vec2::splat(10.))).length();
            for reach in [5., 30., 60.] {
                assert!((rock.gap(at, reach) - exact.min(reach)).abs() < 1e-3);
                assert!(!rock.open(at, reach) || exact >= reach);
            }
        }
    }

    #[test]
    fn painted_rock_is_seen_at_once() {
        let mut grid = pool();
        let at = Vec2::new(100., 0.);
        assert!(Rock::new(&grid, Vec2::splat(420.)).open(at, 10.));
        crate::ui::legacy::paint_tile(&mut grid, 15, 10, TileKind::Stone);
        assert!(!Rock::new(&grid, Vec2::splat(420.)).open(at, 10.));
    }

    #[test]
    fn a_stalk_may_touch_only_at_its_foot() {
        let grid = pool();
        let rock = Rock::new(&grid, Vec2::splat(420.));
        assert!(rock.clears(Vec2::new(0., 10.), Vec2::Y * 30., 4.));
        assert!(!rock.clears(Vec2::new(0., 40.), Vec2::NEG_Y * 28., 4.));
        assert!(!rock.clears(Vec2::new(-40., 0.), Vec2::X * 80., 0.5));
    }
}
