//! The ground as it is drawn. The terrain shader turns square tiles into a curve
//! with a small ripple, so a body that stops at the tiles seems to float over the
//! seabed or to sink into it. This is the same curve for the simulation. Keep it
//! in step with `contour` and `fragment` in `assets/shaders/terrain.wgsl`.
use bevy::prelude::*;

use crate::world::{TileKind, WorldGrid};

/// Smoothed share of rock at which the shader draws the edge.
const SHORE: f32 = 0.46;
/// Ripple of the outline, in tiles, for noise from -0.675 to 0.675.
const RIPPLE: f32 = 0.34;

/// The first random value of a lattice cell, bit for bit that of the shader.
fn jitter(x: f32, y: f32) -> f32 {
    const M: u32 = 1_664_525;
    let mix = |v: f32| {
        (v.floor() as i32 as u32)
            .wrapping_mul(M)
            .wrapping_add(1_013_904_223)
    };
    let (mut x, mut y) = (mix(x), mix(y));
    for _ in 0..2 {
        x = x.wrapping_add(y.wrapping_mul(M));
        y = y.wrapping_add(x.wrapping_mul(M));
        x ^= x >> 16;
        y ^= y >> 16;
    }
    (x >> 8) as f32 / 16_777_216.0
}

fn noise(p: Vec2) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let u = f * f * (3.0 - 2.0 * f);
    let at = |x: f32, y: f32| jitter(i.x + x, i.y + y);
    let low = at(0.0, 0.0).lerp(at(1.0, 0.0), u.x);
    low.lerp(at(0.0, 1.0).lerp(at(1.0, 1.0), u.x), u.y)
}

/// Where the shader looks up the tiles for the point `raw`, both in tiles.
fn rippled(raw: Vec2) -> Vec2 {
    let pair = |scale: f32, a: f32, b: f32| {
        Vec2::new(noise(raw * scale + a), noise(raw * scale + b)) - 0.5
    };
    raw + (pair(0.9, 11.0, 47.0) + 0.35 * pair(3.1, 0.0, 23.0)) * RIPPLE
}

/// GROUND=tiles lets bodies stop at square tiles, as before. A control for trials.
#[cfg(test)]
fn by_tiles() -> bool {
    static OLD: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var("GROUND").as_deref() == Ok("tiles"));
    *OLD
}

fn is_rock(kind: TileKind) -> bool {
    !kind.is_water() && kind != TileKind::Air
}

/// How far a point lies in the drawn ground, and the way deeper into it, with y
/// upwards. Above zero is inside. The unit is a smoothed share of rock, about
/// 1 for each tile near a flat edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    pub depth: f32,
    pub inward: Vec2,
}

impl WorldGrid {
    /// The drawn ground at a point of the world.
    pub fn ground_at(&self, pos: Vec2, width: f32, height: f32) -> Ground {
        let raw = Vec2::new(
            (pos.x / width + 0.5) * self.width as f32,
            (0.5 - pos.y / height) * self.height as f32,
        );
        let rock = |cell: IVec2| {
            let x = cell.x.clamp(0, self.width as i32 - 1) as usize;
            let y = cell.y.clamp(0, self.height as i32 - 1) as usize;
            is_rock(self.tile(x, y).kind)
        };
        // Among nothing but water, or nothing but rock, the ripple changes nothing.
        let around = |cell: IVec2| (0..9).map(move |i| cell + IVec2::new(i % 3 - 1, i / 3 - 1));
        let count = around(raw.floor().as_ivec2()).filter(|c| rock(*c)).count();
        if count == 0 || count == 9 {
            return Ground {
                depth: if count == 0 { -SHORE } else { 1.0 - SHORE },
                inward: Vec2::ZERO,
            };
        }
        let p = rippled(raw);
        let f = p - p.floor() - 0.5;
        // Quadratic B-spline, and its slope.
        let weigh = |f: f32| {
            let (a, b) = (0.5 - f, 0.5 + f);
            [0.5 * a * a, 0.75 - f * f, 0.5 * b * b]
        };
        let tilt = |f: f32| [f - 0.5, -2.0 * f, f + 0.5];
        let (wx, wy, dx, dy) = (weigh(f.x), weigh(f.y), tilt(f.x), tilt(f.y));
        let (mut solid, mut slope) = (0.0, Vec2::ZERO);
        for (i, cell) in around(p.floor().as_ivec2()).enumerate() {
            if rock(cell) {
                let (x, y) = (i % 3, i / 3);
                solid += wx[x] * wy[y];
                slope += Vec2::new(dx[x] * wy[y], -wx[x] * dy[y]);
            }
        }
        Ground {
            depth: solid - SHORE,
            inward: slope.normalize_or_zero(),
        }
    }
    /// Whether a point lies in the drawn ground, or in air, where no body goes.
    pub fn is_closed_at(&self, pos: Vec2, width: f32, height: f32) -> bool {
        #[cfg(test)]
        if by_tiles() {
            return self.is_blocked_at(pos, width, height);
        }
        let (x, y) = self.world_to_tile(pos, width, height);
        self.tile(x, y).kind == TileKind::Air || self.ground_at(pos, width, height).depth > 0.0
    }

    /// The tile whose water surrounds a point. The curve cuts the corners of
    /// tiles, so a body in open water can be over a tile of rock. Without water
    /// beside it, the tile under the point.
    pub fn water_by(&self, pos: Vec2, width: f32, height: f32) -> (usize, usize) {
        let (x, y) = self.world_to_tile(pos, width, height);
        #[cfg(test)]
        if by_tiles() {
            return (x, y);
        }
        if self.tile(x, y).kind.is_water() {
            return (x, y);
        }
        let raw = Vec2::new(
            (pos.x / width + 0.5) * self.width as f32,
            (0.5 - pos.y / height) * self.height as f32,
        );
        let away = |&(x, y): &(usize, usize)| {
            let low = Vec2::new(x as f32, y as f32);
            raw.distance_squared(raw.clamp(low, low + 1.0))
        };
        let rows = y.saturating_sub(1)..=(y + 1).min(self.height - 1);
        rows.flat_map(|j| (x.saturating_sub(1)..=(x + 1).min(self.width - 1)).map(move |i| (i, j)))
            .filter(|&(i, j)| self.tile(i, j).kind.is_water())
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .unwrap_or((x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{first_sea::Shape, world_gen::Map};

    const TILE: f32 = 20.0;

    fn sea() -> (WorldGrid, f32, f32) {
        let map = Map::FirstSea(Shape::Volcano);
        let grid = map.generate(42, map.width(120), 120);
        let (w, h) = (grid.width as f32 * TILE, grid.height as f32 * TILE);
        (grid, w, h)
    }

    fn points(w: f32, h: f32) -> impl Iterator<Item = Vec2> {
        // Steps that never fall into step with the tiles.
        let (nx, ny) = ((w / 7.3) as i32, (h / 7.1) as i32);
        (0..nx * ny).map(move |i| {
            Vec2::new(
                (i % nx) as f32 * 7.3 - w * 0.5,
                (i / nx) as f32 * 7.1 - h * 0.5,
            )
        })
    }

    /// The curve follows the tiles: deep in rock is closed, open water is not.
    #[test]
    fn the_curve_stays_within_half_a_tile_of_the_tiles() {
        let (grid, w, h) = sea();
        let (mut edge, mut apart) = (0u32, 0u32);
        for pos in points(w, h) {
            let (x, y) = grid.world_to_tile(pos, w, h);
            let rock = is_rock(grid.tile(x, y).kind);
            let drawn = grid.ground_at(pos, w, h).depth > 0.0;
            edge += 1;
            if rock != drawn {
                apart += 1;
                // Some tile of the other sort is close by.
                let near = (0..16).any(|k| {
                    let q = pos
                        + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_8) * TILE * 0.75;
                    let (x, y) = grid.world_to_tile(q, w, h);
                    is_rock(grid.tile(x, y).kind) == drawn
                });
                assert!(near, "{pos} rock {rock}, drawn {drawn}");
            }
        }
        // They differ, or this file would have no purpose, but only at edges.
        assert!(apart * 200 > edge && apart * 10 < edge, "{apart} of {edge}");
    }

    /// Following `inward` leads into the ground, and away from it into water.
    #[test]
    fn inward_points_into_the_ground() {
        let (grid, w, h) = sea();
        let (mut right, mut all) = (0u32, 0u32);
        for pos in points(w, h) {
            let here = grid.ground_at(pos, w, h);
            if here.depth.abs() > 0.1 || here.inward == Vec2::ZERO {
                continue;
            }
            let at = |way: f32| grid.ground_at(pos + here.inward * way * 4.0, w, h).depth;
            all += 1;
            right += u32::from(at(1.0) > at(-1.0));
        }
        assert!(all > 500 && right * 100 > all * 97, "{right} of {all}");
    }

    /// Every open point next to water finds it.
    #[test]
    fn a_point_in_open_water_has_water_by_it() {
        let (grid, w, h) = sea();
        let mut corners = 0;
        for pos in points(w, h) {
            if grid.is_closed_at(pos, w, h) {
                continue;
            }
            let (x, y) = grid.water_by(pos, w, h);
            assert!(grid.tile(x, y).kind.is_water());
            corners += u32::from((x, y) != grid.world_to_tile(pos, w, h));
        }
        assert!(corners > 100, "{corners}");
    }

    /// Cost of one look, and how many points take the long way.
    #[test]
    #[ignore = "measurement"]
    fn ground_cost() {
        let (grid, w, h) = sea();
        let all: Vec<_> = points(w, h).collect();
        let begun = std::time::Instant::now();
        let mut sum = 0.0;
        for _ in 0..50 {
            for pos in &all {
                sum += grid.ground_at(*pos, w, h).depth;
            }
        }
        let each = begun.elapsed().as_nanos() as f64 / (50 * all.len()) as f64;
        println!("ground,{},{each:.1} ns,{sum}", all.len());
    }
}
