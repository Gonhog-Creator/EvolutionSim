//! Water that moves when it is heated or cooled.
//!
//! An opt-in world rule. Warm water rises, and because water cannot pile up or
//! leave a gap, the rest of the basin has to circulate to replace it. Velocity
//! lives on tile faces, so what leaves one tile always enters its neighbour.
//! Rock, air, magma and the edge of the world are closed. No random numbers.
use bevy::asset::RenderAssetUsages;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::components::{
    Corpse, Creature, FoodBud, Microbe, Position, Spore, SporeDispersal, StemSegment,
};
use crate::config::Settings;
use crate::jointed::JointedBody;
use crate::microbes::Cell;
use crate::state::{AppState, DebugZones, Paused, SimSpeed, SystemTimings};
use crate::world::{ALPHA_THERMAL, CONVECT_DAMPING, DAY_LENGTH, G, TileKind, WorldGrid, flags};

/// Real size of a tile. A size 1 animal is 14.4 of a tile's 20 world units long
/// and stands for 4 cm, so currents and swimmers share one scale.
pub(crate) const TILE_METRES: f32 = 0.04 * 20.0 / 14.4;
/// Ticks between solves. Whatever drifts uses the latest flow every tick.
const EVERY: u32 = 6;
/// Ticks between two rounds of carrying heat and gases along. At the highest speed
/// water crosses a fifth of a tile meanwhile.
const CARRY: u32 = 3;
/// Over-relaxation of the pressure solve.
const RELAX: f32 = 1.85;
const SWEEPS: usize = 60;
/// How far the first guess of the pressure follows its last change where a tide
/// runs. Saves a third of the sweeps. Near 0.8 the guesses run away.
const TREND: f32 = 0.5;
/// Fewest rows worth handing to another thread.
const ROWS: usize = 15;
/// Largest net flow left in a tile, in tile volumes per second.
const TOLERANCE: f32 = 1e-4;
/// Tiles per second. Keeps transport stable, far above speeds seen in play.
const LIMIT: f32 = 4.0;
/// Speed of the fastest hundredth of the tide at its peak, in tiles per second.
/// It stands for 3 cm/s, the low end of what field studies report over reefs.
/// Those were measured among real rock, so it is set after rock steers the flow.
const TIDE_SPEED: f32 = 0.03 / TILE_METRES;
/// Two tides a day, like most coasts have. In seconds.
const TIDE_PERIOD: f32 = DAY_LENGTH / 2.0;
/// Drag of plants, for the area they turn to the flow and the square of its
/// speed. Monismith and others (2022) call it "O(1)" for kelp.
const PLANT_DRAG: f32 = 1.0;
/// Most passes spent finding the tide's path, once per change of rock.
const TIDE_SWEEPS: usize = 2000;
/// The path of the tide is worked out from nothing, which takes a stronger push
/// than following a flow that hardly changes. At 1.85 the volcano sea was still
/// 6 to 8% off after 2000 rounds.
const TIDE_RELAX: f32 = 1.98;
/// The tide is worked out in tiles of open surface, so about a hundred times the
/// size of the flow. This leaves 0.02% of error.
const TIDE_TOLERANCE: f32 = 1e-2;

/// The flow of the current world. Saved, and off in older saves.
#[derive(Resource, Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Currents {
    pub enabled: bool,
    width: usize,
    height: usize,
    /// Rightward speed through the left face of each tile, `width + 1` per row.
    right: Vec<f32>,
    /// Upward speed through the top face of each tile, `height + 1` rows.
    up: Vec<f32>,
    /// Push that balances the flow, in tiles per second. The starting guess
    /// for the next solve. Saved so a reload continues exactly.
    pressure: Vec<f32>,
    /// The pressure one solve earlier, kept only with a tide.
    #[serde(default)]
    before: Vec<f32>,
    ticks: u32,
    /// Whether upper and deep water slide past each other and back, as an
    /// internal tide does. A closed basin cannot have any other: a push that is
    /// the same at every depth only raises the pressure at the far shore.
    #[serde(default)]
    pub tide: bool,
    /// Seconds since the tide last turned toward the right at the surface.
    #[serde(default)]
    tide_clock: f32,
    #[serde(skip)]
    plan: Plan,
}

/// Which tiles hold water, worked out once and reused until rock changes.
#[derive(Debug, Default, Clone)]
struct Plan {
    open: Vec<bool>,
    /// Open tiles of each checkerboard colour, in reading order.
    colours: [Vec<Site>; 2],
    old_right: Vec<f32>,
    old_up: Vec<f32>,
    /// Path of the tide at full strength through the right and up faces. It only
    /// depends on rock. Empty without a tide.
    tide_right: Vec<f32>,
    tide_up: Vec<f32>,
    /// What each tile was when the path was found. Ice and air matter too.
    charted: Vec<TileKind>,
    stand: Stand,
}

/// How much of each tile rooted plants block: for water moving sideways, then
/// for water moving up or down. It is their area facing the flow over the area
/// of a tile, as if the ocean were one tile deep. Whole numbers, so the order in
/// which plants are added cannot matter. Follows from the plants, so not saved.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Stand(Vec<[u32; 2]>);

impl Stand {
    /// One tile of area, in the numbers kept here.
    const WHOLE: f32 = 65536.0;

    /// Forget all plants.
    pub fn clear(&mut self, tiles: usize) {
        self.0.clear();
        self.0.resize(tiles, [0; 2]);
    }

    pub fn add(&mut self, tile: usize, area: [f32; 2]) {
        for (sum, area) in self.0[tile].iter_mut().zip(area) {
            *sum += (area * Self::WHOLE) as u32;
        }
    }

    /// Slowing between two tiles, for each tile per second of speed.
    /// `side` is 0 for sideways flow and 1 for upward flow.
    #[inline]
    fn drag(&self, a: usize, b: usize, side: usize) -> f32 {
        match (self.0.get(a), self.0.get(b)) {
            (Some(a), Some(b)) => (a[side] + b[side]) as f32 * (0.5 * PLANT_DRAG / Self::WHOLE),
            _ => 0.0,
        }
    }
}

/// Derived from the grid, so it says nothing about whether two flows agree.
impl PartialEq for Plan {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// An open tile with at least one open side.
#[derive(Debug, Clone, Copy)]
struct Site {
    tile: u32,
    /// Index of its left face.
    face: u32,
    /// One over the number of open sides.
    share: f32,
    /// 1 for an open side and 0 for a closed one: left, right, top, bottom.
    sides: [f32; 4],
}

impl Plan {
    /// Returns whether rock or water changed.
    fn fit(&mut self, grid: &WorldGrid) -> bool {
        let (w, h) = (grid.width, grid.height);
        let tiles = grid.export_tiles().2;
        let same = self.open.len() == tiles.len()
            && self
                .open
                .iter()
                .zip(tiles)
                .all(|(open, t)| *open == t.kind.is_water());
        if same {
            return false;
        }
        self.open = tiles.iter().map(|t| t.kind.is_water()).collect();
        self.colours = default();
        for i in (0..w * h).filter(|i| self.open[*i]) {
            let (x, y) = (i % w, i / w);
            let sides = [
                x > 0 && self.open[i - 1],
                x + 1 < w && self.open[i + 1],
                y > 0 && self.open[i - w],
                y + 1 < h && self.open[i + w],
            ]
            .map(|open| f32::from(u8::from(open)));
            let count: f32 = sides.iter().sum();
            if count > 0.0 {
                self.colours[(x + y) % 2].push(Site {
                    tile: i as u32,
                    face: (y * (w + 1) + x) as u32,
                    share: 1.0 / count,
                    sides,
                });
            }
        }
        true
    }
}

/// Tiles the tide can reach from the sky. It passes through water, air and floating
/// ice from the top of the world, and nothing else. A sealed cavern has no sea
/// to rise and fall with, so it has no tide.
fn open_to_the_sky(grid: &WorldGrid) -> Vec<bool> {
    let (w, h) = (grid.width, grid.height);
    let tiles = grid.export_tiles().2;
    let lets_through = |i: usize| {
        tiles[i].kind.is_water() || matches!(tiles[i].kind, TileKind::Air | TileKind::Ice)
    };
    let mut reached = vec![false; w * h];
    let mut next: Vec<usize> = (0..w).collect();
    while let Some(i) = next.pop() {
        if reached[i] || !lets_through(i) {
            continue;
        }
        reached[i] = true;
        next.extend(neighbours(i, w, h));
    }
    reached
}

/// Tiles that share a side with tile `i`.
fn neighbours(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then(|| i + 1),
        (y > 0).then(|| i - w),
        (y + 1 < h).then(|| i + w),
    ]
    .into_iter()
    .flatten()
}

impl Plan {
    /// Find how rock steers the tide in each sea. The push is strongest to the
    /// right at its surface, zero halfway down and opposite at its bottom. The
    /// tide is this flow times a strength that rises and falls, so it is worked
    /// out once.
    fn chart_tide(&mut self, grid: &WorldGrid) {
        let (w, h) = (grid.width, grid.height);
        let tiles = grid.export_tiles().2;
        if self.charted.iter().eq(tiles.iter().map(|t| &t.kind)) {
            return;
        }
        self.charted = tiles.iter().map(|t| t.kind).collect();
        self.tide_right = vec![0.0; (w + 1) * h];
        self.tide_up = vec![0.0; w * (h + 1)];
        let reached = open_to_the_sky(grid);
        let mut left: Vec<bool> = reached
            .iter()
            .zip(&self.open)
            .map(|(r, o)| *r && *o)
            .collect();
        let mut widest = 0;
        for start in 0..w * h {
            // One sea at a time: every tile of water joined to this one.
            let (mut sea, mut next) = (Vec::new(), vec![start]);
            while let Some(i) = next.pop() {
                if std::mem::take(&mut left[i]) {
                    sea.push(i);
                    next.extend(neighbours(i, w, h));
                }
            }
            let (Some(top), Some(last)) = (
                sea.iter().map(|i| i / w).min(),
                sea.iter().map(|i| i / w).max(),
            ) else {
                continue;
            };
            // What rises and falls is the open surface. A sea under a roof of
            // rock with one small hole hardly has a tide.
            let surface = sea
                .iter()
                .filter(|i| **i < w || reached[**i - w] && !self.open[**i - w]);
            let surface = surface.count();
            widest = widest.max(surface);
            let height = (last + 1 - top) as f32;
            for i in sea {
                let (x, y) = (i % w, i / w);
                if x > 0 && self.open[i - 1] {
                    let depth = ((y - top) as f32 + 0.5) / height * std::f32::consts::PI;
                    self.tide_right[y * (w + 1) + x] = depth.cos() * surface as f32;
                }
            }
        }
        // Always from rest, so a loaded ocean finds exactly the same flow.
        let mut pressure = vec![0.0; w * h];
        let (right, up) = (&mut self.tide_right, &mut self.tide_up);
        balance(
            &self.colours,
            w,
            right,
            up,
            &mut pressure,
            (TIDE_SWEEPS, TIDE_TOLERANCE, TIDE_RELAX),
        );
        let moving = self.tide_right.iter().chain(&self.tide_up);
        let mut speeds: Vec<f32> = moving.map(|v| v.abs()).filter(|v| *v > 0.0).collect();
        speeds.sort_by(f32::total_cmp);
        let fast = speeds
            .get(speeds.len() * 99 / 100)
            .map_or(1.0, |v| v.max(0.01));
        // Full strength needs open water over a quarter of the world.
        let share = (widest as f32 * 4.0 / w as f32).min(1.0);
        for v in self.tide_right.iter_mut().chain(&mut self.tide_up) {
            *v *= share / fast;
        }
    }
}

/// Find the pressure that leaves no net flow in any tile. Neighbours always
/// have the opposite colour, so the order cannot matter.
fn balance(
    colours: &[Vec<Site>; 2],
    w: usize,
    right: &mut [f32],
    up: &mut [f32],
    pressure: &mut [f32],
    (sweeps, tolerance, relax): (usize, f32, f32),
) {
    for _ in 0..sweeps {
        let mut worst = 0.0_f32;
        for site in colours.iter().flatten() {
            let (i, face) = (site.tile as usize, site.face as usize);
            let excess = right[face] - right[face + 1] + up[i + w] - up[i];
            worst = worst.max(excess.abs());
            let push = excess * site.share * relax;
            pressure[i] += push;
            // Push water out through every open side.
            right[face] -= push * site.sides[0];
            right[face + 1] += push * site.sides[1];
            up[i] += push * site.sides[2];
            up[i + w] -= push * site.sides[3];
        }
        if worst < tolerance {
            break;
        }
    }
}

/// Bilinear value of a field with `across` columns at a point between samples.
#[inline]
fn blend(field: &[f32], across: usize, rows: usize, p: Vec2) -> f32 {
    let p = p.clamp(Vec2::ZERO, Vec2::new(across as f32, rows as f32) - 1.0);
    let (x, y) = (p.x as usize, p.y as usize);
    let (x1, y1) = ((x + 1).min(across - 1), (y + 1).min(rows - 1));
    let f = p.fract();
    let get = |x: usize, y: usize| field[y * across + x];
    let top = get(x, y) + (get(x1, y) - get(x, y)) * f.x;
    let bottom = get(x, y1) + (get(x1, y1) - get(x, y1)) * f.x;
    top + (bottom - top) * f.y
}

/// The same halfway between four samples.
#[inline]
fn middle(a: f32, b: f32, c: f32, d: f32) -> f32 {
    let top = a + (b - a) * 0.5;
    let bottom = c + (d - c) * 0.5;
    top + (bottom - top) * 0.5
}

impl Currents {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..default()
        }
    }

    /// The tide moves water only where currents are on.
    pub fn with_tide(mut self, tide: bool) -> Self {
        self.tide = tide;
        self
    }

    /// A damaged or resized field restarts from still water.
    fn fit(&mut self, grid: &WorldGrid) {
        let (w, h) = (grid.width, grid.height);
        let sound = (self.width, self.height) == (w, h)
            && self.right.len() == (w + 1) * h
            && self.up.len() == w * (h + 1)
            && self.pressure.len() == w * h
            && self.tide_clock.is_finite()
            && [&self.right, &self.up, &self.pressure]
                .into_iter()
                .flatten()
                .chain(&self.before)
                .all(|v| v.is_finite());
        if !sound {
            *self = Self {
                enabled: self.enabled,
                width: w,
                height: h,
                right: vec![0.0; (w + 1) * h],
                up: vec![0.0; w * (h + 1)],
                pressure: vec![0.0; w * h],
                before: Vec::new(),
                ticks: 0,
                tide: self.tide,
                tide_clock: 0.0,
                plan: std::mem::take(&mut self.plan),
            };
        }
    }

    /// Whether the next step works out a new flow.
    pub(crate) fn turns_next(&self) -> bool {
        self.enabled && self.ticks.is_multiple_of(EVERY)
    }

    /// The plants that stand in the water, to be renewed before each new flow.
    pub(crate) fn stand(&mut self) -> &mut Stand {
        &mut self.plan.stand
    }

    /// Advance one simulation tick.
    pub(crate) fn step(&mut self, grid: &WorldGrid, dt: f32) {
        self.fit(grid);
        if self.ticks.is_multiple_of(EVERY) {
            self.solve(grid, dt * EVERY as f32);
        }
        self.ticks = (self.ticks + 1) % EVERY;
    }

    /// How many ticks of heat and gases to carry now, if it is time. Never in the
    /// tick of a solve, which is the longest already.
    pub(crate) fn carries(&self) -> Option<u32> {
        (self.ticks % CARRY == CARRY - 1).then_some(CARRY)
    }

    /// Speed the tide adds during one solve where it runs at full strength.
    fn tide_push(&self, dt: f32) -> f32 {
        let now = (self.tide_clock / TIDE_PERIOD * std::f32::consts::TAU).sin();
        now * TIDE_SPEED * CONVECT_DAMPING * dt
    }

    /// Guess the next pressure. A tide changes it steadily, so it goes on halfway
    /// the way it went. The flow over changed rock says nothing about a trend.
    fn guess(&mut self, rock_changed: bool) {
        if !self.tide {
            return;
        }
        if rock_changed || self.before.len() != self.pressure.len() {
            self.before.clone_from(&self.pressure);
        }
        for (push, before) in self.pressure.iter_mut().zip(&mut self.before) {
            let last = *push;
            *push += TREND * (last - *before);
            *before = last;
        }
    }

    fn solve(&mut self, grid: &WorldGrid, dt: f32) {
        use rayon::prelude::*;
        let (w, h) = (self.width, self.height);
        let tiles = grid.export_tiles().2;
        let mut plan = std::mem::take(&mut self.plan);
        // A plan is not saved. Its first one after loading is no change of rock.
        let fresh = plan.open.is_empty();
        let refit = plan.fit(grid);
        if refit {
            for (push, open) in self.pressure.iter_mut().zip(&plan.open) {
                *push *= f32::from(u8::from(*open));
            }
        }
        if self.tide {
            plan.chart_tide(grid);
        }
        self.guess(refit && !fresh);
        plan.old_right.clone_from(&self.right);
        plan.old_up.clone_from(&self.up);
        let (open, right, up) = (&plan.open, &plan.old_right, &plan.old_up);
        // Start from a guess that is nearly right.
        let pressure = &self.pressure;

        // Water carries its own motion. Trace each face back to where its
        // water came from, then push it with buoyancy and slow it with drag.
        let still = CONVECT_DAMPING * dt;
        let keep = 1.0 / (1.0 + still);
        // Plants slow the water by the square of its speed.
        let stand = &plan.stand;
        let slowed = |drag: f32, speed: Vec2| {
            if drag > 0.0 {
                1.0 / (1.0 + still + drag * speed.length() * dt)
            } else {
                keep
            }
        };
        let tide = self.tide.then(|| self.tide_push(dt));
        let across = |(y, row): (usize, &mut [f32])| {
            for (x, face) in row.iter_mut().enumerate() {
                *face = if x > 0 && x < w && open[y * w + x - 1] && open[y * w + x] {
                    let above = y * w + x - 1;
                    let rise = middle(up[above], up[above + 1], up[above + w], up[above + w + 1]);
                    let speed = Vec2::new(right[y * (w + 1) + x], rise);
                    let at = Vec2::new(x as f32, y as f32 + 0.5) - down(speed) * dt;
                    let old = blend(right, w + 1, h, at - Vec2::new(0.0, 0.5));
                    let push = tide.map_or(0.0, |t| t * plan.tide_right[y * (w + 1) + x]);
                    let keep = slowed(stand.drag(above, above + 1, 0), speed);
                    ((old + push) * keep + pressure[above]) - pressure[above + 1]
                } else {
                    0.0
                };
            }
        };
        let climb = |(y, row): (usize, &mut [f32])| {
            for (x, face) in row.iter_mut().enumerate() {
                let i = y * w + x;
                *face = if y > 0 && y < h && open[i - w] && open[i] {
                    let left = (y - 1) * (w + 1) + x;
                    let side = middle(
                        right[left],
                        right[left + 1],
                        right[left + w + 1],
                        right[left + w + 2],
                    );
                    let speed = Vec2::new(side, up[i]);
                    let at = Vec2::new(x as f32 + 0.5, y as f32) - down(speed) * dt;
                    // Only differences along a level matter. Whatever a whole
                    // level shares is balanced by pressure in the solve below.
                    let warmth = 0.5 * (tiles[i].temperature + tiles[i - w].temperature);
                    let lift = G * ALPHA_THERMAL * (warmth - 4.0) / TILE_METRES;
                    let old = blend(up, w, h + 1, at - Vec2::new(0.5, 0.0));
                    let push = dt * lift + tide.map_or(0.0, |t| t * plan.tide_up[i]);
                    let keep = slowed(stand.drag(i - w, i, 1), speed);
                    ((old + push) * keep - pressure[i - w]) + pressure[i]
                } else {
                    0.0
                };
            }
        };
        // Each face reads only the old flow, so rows can go to any thread.
        self.right
            .par_chunks_mut(w + 1)
            .enumerate()
            .with_min_len(ROWS)
            .for_each(across);
        self.up
            .par_chunks_mut(w)
            .enumerate()
            .with_min_len(ROWS)
            .for_each(climb);

        let (right, up) = (&mut self.right, &mut self.up);
        balance(
            &plan.colours,
            w,
            right,
            up,
            &mut self.pressure,
            (SWEEPS, TOLERANCE, RELAX),
        );
        for v in self.right.iter_mut().chain(&mut self.up) {
            *v = v.clamp(-LIMIT, LIMIT);
        }
        self.plan = plan;
        if self.tide {
            self.tide_clock = (self.tide_clock + dt) % TIDE_PERIOD;
        }
    }

    /// Water entering a tile minus water leaving it, in volumes per second.
    #[cfg(test)]
    fn excess(&self, x: usize, y: usize) -> f32 {
        let (i, row) = (y * self.width + x, y * (self.width + 1) + x);
        self.right[row] - self.right[row + 1] + self.up[i + self.width] - self.up[i]
    }

    /// Speed into a tile through its left, right, top and bottom face, and the
    /// tile each stream comes from. Water that leaves carries what the tile
    /// itself holds, so nothing is created on the way.
    #[inline]
    pub(crate) fn sources(&self, x: usize, y: usize) -> ([f32; 4], [usize; 4]) {
        let (w, h) = (self.width, self.height);
        let (i, row) = (y * w + x, y * (w + 1) + x);
        let speed = [
            self.right[row],
            -self.right[row + 1],
            -self.up[i],
            self.up[i + w],
        ];
        let from = |speed: f32, there: bool, j: usize| if speed > 0.0 && there { j } else { i };
        let from = [
            from(speed[0], x > 0, i.wrapping_sub(1)),
            from(speed[1], x + 1 < w, i + 1),
            from(speed[2], y > 0, i.wrapping_sub(w)),
            from(speed[3], y + 1 < h, i + w),
        ];
        (speed, from)
    }

    /// Rate at which the flow changes a dissolved amount in one tile.
    #[cfg(test)]
    fn supply(&self, x: usize, y: usize, amount: impl Fn(usize) -> f32) -> f32 {
        let (speed, from) = self.sources(x, y);
        (0..4).map(|side| speed[side] * amount(from[side])).sum()
    }

    /// Upward speed in the middle of a tile.
    pub(crate) fn rise(&self, x: usize, y: usize) -> f32 {
        let i = y * self.width + x;
        0.5 * (self.up[i] + self.up[i + self.width])
    }

    /// Velocity in the middle of a tile, in tiles per second.
    pub(crate) fn middle_of(&self, x: usize, y: usize) -> Vec2 {
        if !self.enabled || self.right.is_empty() {
            return Vec2::ZERO;
        }
        let i = y * (self.width + 1) + x;
        Vec2::new(0.5 * (self.right[i] + self.right[i + 1]), self.rise(x, y))
    }

    /// Smooth velocity in tiles per second, right and up, at a point measured
    /// in tiles from the top left corner.
    fn sample(&self, at: Vec2) -> Vec2 {
        let (w, h) = (self.width, self.height);
        Vec2::new(
            blend(&self.right, w + 1, h, at - Vec2::new(0.0, 0.5)),
            blend(&self.up, w, h + 1, at - Vec2::new(0.5, 0.0)),
        )
    }

    /// Velocity of the water at a place in the ocean, in world units per second.
    pub fn at(&self, pos: Vec2, world: Vec2) -> Vec2 {
        if !self.enabled || self.right.is_empty() {
            return Vec2::ZERO;
        }
        let tile = world / Vec2::new(self.width as f32, self.height as f32);
        let from_corner = Vec2::new(pos.x + world.x * 0.5, world.y * 0.5 - pos.y);
        self.sample(from_corner / tile) * tile
    }
}

/// The same motion in tile coordinates, which grow downwards.
fn down(v: Vec2) -> Vec2 {
    Vec2::new(v.x, -v.y)
}

/// Share of the current that a body withstands by holding on, from 0 to 1.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Hold(pub f32);

type Afloat = Or<(
    With<Creature>,
    With<Microbe>,
    With<Spore>,
    With<Corpse>,
    With<FoodBud>,
)>;

/// Move everything that floats with the water around it. Swimming is added on
/// top by each animal's own movement rule. Rooted plants and buds stay put.
#[allow(clippy::type_complexity)]
pub(crate) fn drift_system(
    time: Res<Time>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    currents: Option<Res<Currents>>,
    mut afloat: Query<
        (
            &mut Position,
            Option<&JointedBody>,
            Option<&Cell>,
            Option<&FoodBud>,
            Option<(&Spore, &SporeDispersal)>,
            Option<&Hold>,
        ),
        (Afloat, Without<StemSegment>),
    >,
    mut colonies: Local<HashMap<u64, (Vec2, f32, [bool; 2])>>,
    timings: Option<ResMut<SystemTimings>>,
) {
    let begun = std::time::Instant::now();
    let Some(currents) = currents.filter(|c| c.enabled) else {
        return;
    };
    let dt = time.delta_secs();
    let world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let half = world * 0.5;
    let wall = |p: Vec2| p.clamp(-half, half) != p || grid.is_blocked_at(p, world.x, world.y);
    let colony = |cell: Option<&Cell>| cell.map(|c| c.colony).filter(|id| *id != 0);

    // A colony is one rigid raft, carried by the average flow around it.
    colonies.clear();
    for (pos, _, cell, ..) in &afloat {
        if let Some(id) = colony(cell) {
            let raft = colonies.entry(id).or_default();
            raft.0 += currents.at(pos.0, world) * dt;
            raft.1 += 1.0;
        }
    }
    for raft in colonies.values_mut() {
        raft.0 /= raft.1;
    }
    if !colonies.is_empty() {
        for (pos, _, cell, ..) in &afloat {
            if let Some(raft) = colony(cell).and_then(|id| colonies.get_mut(&id)) {
                raft.2[0] |= wall(pos.0 + Vec2::new(raft.0.x, 0.0));
                raft.2[1] |= wall(pos.0 + raft.0);
            }
        }
    }

    // Each thing moves only itself.
    let colonies = &*colonies;
    afloat
        .par_iter_mut()
        .for_each(|(mut pos, body, cell, bud, spore, hold)| {
            let rests = spore.is_some_and(|(spore, way)| spore.settled(way));
            let holds = cell.is_some_and(|c| c.moored);
            if rests || holds || bud.is_some_and(|b| b.plant.is_some()) {
                return;
            }
            if let Some(raft) = colony(cell).and_then(|id| colonies.get(&id)) {
                let free = raft.2.map(|blocked| f32::from(u8::from(!blocked)));
                pos.0 += raft.0 * Vec2::from_array(free);
                return;
            }
            let loose = hold.map_or(1.0, |h| 1.0 - h.0.clamp(0.0, 1.0));
            let step = currents.at(pos.0, world) * dt * loose;
            if step == Vec2::ZERO {
                return;
            }
            let shape = body.map(JointedBody::joints);
            // A long body stops when another of its points would enter rock.
            // It rests on the ground as drawn, like when it swims.
            let shut =
                |p: Vec2| p.clamp(-half, half) != p || grid.is_closed_at(p, world.x, world.y);
            let enters = |from: Vec2, to: Vec2| shut(to) && !shut(from);
            let hits = |from: Vec2, to: Vec2| match &shape {
                Some(points) => points.iter().any(|p| enters(from + *p, to + *p)),
                None => wall(to),
            };
            // Slide along walls, one axis at a time.
            let mut next = pos.0;
            for part in [Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y)] {
                if !hits(next, next + part) {
                    next += part;
                }
            }
            // The ground slopes, so a body held on both axes slides along it. Each
            // point that would enter takes away the part of the step toward it, and
            // a little more, since the slope bends.
            if let Some(points) = shape.as_ref().filter(|_| next == pos.0) {
                let mut along = step;
                for _ in 0..4 {
                    let hit = points
                        .iter()
                        .find(|p| enters(pos.0 + **p, pos.0 + **p + along));
                    let Some(hit) = hit else {
                        next = pos.0 + along;
                        break;
                    };
                    let ground = grid.ground_at(pos.0 + *hit + along, world.x, world.y);
                    let into = along.dot(ground.inward).max(0.0) + 0.1 * along.length();
                    along = (along - ground.inward * into).clamp_length_max(step.length());
                }
            }
            if next != pos.0 {
                pos.0 = next;
            }
        });
    if let Some(mut timings) = timings {
        timings.record("drift", begun.elapsed());
    }
}

/// One puff of mineral smoke above a hot vent. Drawing only.
#[derive(Component)]
pub(crate) struct Smoke {
    age: f32,
    life: f32,
    /// Turns per second, and the resting angle in radians.
    spin: f32,
    angle: f32,
    /// Size of this puff relative to an average one.
    girth: f32,
}

const PUFFS: usize = 1400;
/// Shapes in the smoke atlas, side by side, and the width of one in pixels.
const SHAPES: u32 = 6;
const PIXELS: u32 = 96;

fn smooth(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Billowing puffs built from overlapping lobes, lit from the upper left like
/// the terrain. Drawn once, so a puff costs no more than a plain sprite.
fn smoke_atlas() -> Image {
    let (w, h) = (SHAPES * PIXELS, PIXELS);
    let mut data = vec![0_u8; (w * h * 4) as usize];
    let mut rng = StdRng::seed_from_u64(0x9_0FF5);
    for shape in 0..SHAPES {
        // Big lobes near the middle, small ones towards the rim.
        let lobes: Vec<Vec3> = (0..26)
            .map(|i| {
                let out = (i as f32 / 26.0).sqrt() * 0.62;
                let turn = i as f32 * 2.4 + rng.random_range(-0.5..0.5);
                let at = Vec2::from_angle(turn) * out;
                at.extend(rng.random_range(0.16..0.30) * (1.25 - 0.7 * out))
            })
            .collect();
        // Height of the cloud over a point, and nothing outside it.
        let height = |p: Vec2| {
            let mut sum = 0.0;
            let mut top = 0.0_f32;
            for lobe in &lobes {
                let d = p.distance_squared(lobe.truncate()) / (lobe.z * lobe.z);
                let bump = (1.0 - d).max(0.0);
                sum += bump * bump;
                top = top.max(lobe.z * bump.sqrt());
            }
            (top, sum)
        };
        for y in 0..PIXELS {
            for x in 0..PIXELS {
                let p = (Vec2::new(x as f32, y as f32) + 0.5) / PIXELS as f32 * 2.0 - 1.0;
                let (top, sum) = height(p);
                let e = 0.03;
                let slope = Vec2::new(
                    height(p + Vec2::X * e).0 - height(p - Vec2::X * e).0,
                    height(p + Vec2::Y * e).0 - height(p - Vec2::Y * e).0,
                ) / (2.0 * e);
                // Image rows grow downwards, so the light is at negative y.
                let normal = Vec3::new(-slope.x, -slope.y, 1.0).normalize();
                let light = normal.dot(Vec3::new(-0.45, -0.60, 0.66)).max(0.0);
                let shade = 0.34 + 0.66 * light * smooth(0.0, 0.22, top);
                let fade = 1.0 - smooth(0.55, 0.98, p.length());
                let alpha = smooth(0.0, 0.9, sum) * fade;
                let i = ((y * w + shape * PIXELS + x) * 4) as usize;
                let grey = (shade * 255.0) as u8;
                data[i..i + 4].copy_from_slice(&[grey, grey, grey, (alpha * 255.0) as u8]);
            }
        }
    }
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Hot vents smoke, and the smoke follows the water. Puffs have their own
/// random stream and nothing in the simulation reads them.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn vent_smoke(
    mut commands: Commands,
    time: Res<Time>,
    pace: (Res<Paused>, Res<SimSpeed>),
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    currents: Res<Currents>,
    images: Option<ResMut<Assets<Image>>>,
    mut puffs: Query<(&mut Smoke, &mut Transform, &mut Sprite)>,
    mut vents: Local<Vec<Vec2>>,
    mut atlas: Local<Option<Handle<Image>>>,
    mut random: Local<Option<StdRng>>,
    mut timings: ResMut<SystemTimings>,
) {
    let begun = std::time::Instant::now();
    let Some(mut images) = images.filter(|_| currents.enabled) else {
        return;
    };
    // A new ocean starts paused. Fill it once, then hold still.
    if pace.0.0 && !puffs.is_empty() {
        return;
    }
    let rng = random.get_or_insert_with(|| StdRng::seed_from_u64(0x5_0C4E));
    let dt = time.delta_secs() * pace.1.0;
    let world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let tile = world / Vec2::new(grid.width as f32, grid.height as f32);
    // Another ocean can be opened and rock can be repainted, so look again
    // for each new set of puffs and now and then.
    if puffs.is_empty() || rng.random_range(0..600) == 0 {
        vents.clear();
        for (i, t) in grid.export_tiles().2.iter().enumerate() {
            if t.kind.is_water() && t.terrain_flags & flags::HOT_VENT != 0 {
                let (x, y) = ((i % grid.width) as f32, (i / grid.width) as f32);
                vents.push(Vec2::new(
                    (x + 0.5) * tile.x - world.x * 0.5,
                    world.y * 0.5 - (y + 0.5) * tile.y,
                ));
            }
        }
    }
    if vents.is_empty() {
        return;
    }
    let mut start = |smoke: &mut Smoke, at: &mut Transform| {
        let vent = vents[rng.random_range(0..vents.len())];
        let spread = Vec2::new(rng.random_range(-0.25..0.25), rng.random_range(-0.4..0.0));
        at.translation = (vent + spread * tile).extend(crate::world_mesh::ADRIFT_Z);
        *smoke = Smoke {
            age: 0.0,
            life: rng.random_range(12.0..50.0),
            spin: rng.random_range(-0.12..0.12),
            angle: rng.random_range(0.0..std::f32::consts::TAU),
            girth: rng.random_range(0.7..1.3),
        };
    };
    if puffs.is_empty() {
        let image = atlas.get_or_insert_with(|| images.add(smoke_atlas()));
        for i in 0..PUFFS {
            let mut smoke = Smoke {
                age: 0.0,
                life: 1.0,
                spin: 0.0,
                angle: 0.0,
                girth: 1.0,
            };
            let mut at = Transform::default();
            start(&mut smoke, &mut at);
            // Stagger the first generation.
            smoke.age = smoke.life * i as f32 / PUFFS as f32;
            let left = (i as u32 % SHAPES * PIXELS) as f32;
            let side = PIXELS as f32;
            commands.spawn((
                smoke,
                at,
                Sprite {
                    image: image.clone(),
                    rect: Some(Rect::new(left, 0.0, left + side, side)),
                    color: Color::NONE,
                    custom_size: Some(Vec2::ONE),
                    ..default()
                },
                DespawnOnExit(AppState::InGame),
            ));
        }
    }
    for (mut smoke, mut at, mut sprite) in &mut puffs {
        smoke.age += dt;
        let here = at.translation.truncate();
        let water = currents.at(here, world);
        // Small eddies the tiles are too coarse to hold.
        let sway = (smoke.age * 0.9 + smoke.angle).sin() * 0.12 * water.length();
        let next = here + (water + water.perp().normalize_or_zero() * sway) * dt;
        if smoke.age >= smoke.life {
            start(&mut smoke, &mut at);
        } else {
            // Smoke gathers and spreads along rock, and fades there with age.
            let slide = [next, Vec2::new(next.x, here.y), Vec2::new(here.x, next.y)];
            let clear = |p: &Vec2| !grid.is_blocked_at(*p, world.x, world.y);
            if let Some(next) = slide.into_iter().find(clear) {
                at.translation = next.extend(at.translation.z);
            }
        }
        let t = smoke.age / smoke.life;
        let turn = smoke.angle + smoke.spin * smoke.age * std::f32::consts::TAU * 0.25;
        at.rotation = Quat::from_rotation_z(turn);
        // Fresh smoke is dense, dark mineral. It pales as it mixes and spreads.
        let density = smooth(0.0, 0.06, t) * (1.0 - t).powf(1.3);
        let tint = Vec3::new(0.30, 0.25, 0.23).lerp(Vec3::new(0.62, 0.57, 0.52), t.sqrt());
        sprite.color = Color::srgba(tint.x, tint.y, tint.z, 0.60 * density);
        sprite.custom_size = Some(tile * smoke.girth * (0.28 + 1.05 * t.sqrt()));
    }
    timings.record("vent_smoke", begun.elapsed());
}

/// Short paths the water would follow, brighter where it moves faster.
pub(crate) fn draw_streamlines(
    zones: Res<DebugZones>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    currents: Res<Currents>,
    mut gizmos: Gizmos,
) {
    if !zones.show_currents || !currents.enabled {
        return;
    }
    let world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let tile = world / Vec2::new(grid.width as f32, grid.height as f32);
    for y in (0..grid.height).step_by(2) {
        for x in (y / 2 % 2..grid.width).step_by(2) {
            let mut at = Vec2::new(
                (x as f32 + 0.5) * tile.x - world.x * 0.5,
                world.y * 0.5 - (y as f32 + 0.5) * tile.y,
            );
            let speed = currents.at(at, world).length();
            if speed < 0.03 || !grid.tile(x, y).kind.is_water() {
                continue;
            }
            let strength = (speed / 3.0).sqrt().min(1.0);
            let hue = Vec3::new(0.35, 0.75, 1.0).lerp(Vec3::new(1.0, 0.85, 0.45), strength);
            for i in 1..=10 {
                let v = currents.at(at, world).normalize_or_zero();
                let next = at + v * tile.x * (0.10 + 0.14 * strength);
                if v == Vec2::ZERO || grid.is_blocked_at(next, world.x, world.y) {
                    break;
                }
                let color = Color::srgba(
                    hue.x,
                    hue.y,
                    hue.z,
                    0.08 * i as f32 * (0.3 + 0.7 * strength),
                );
                gizmos.line_2d(at, next, color);
                at = next;
                if i == 10 {
                    for turn in [2.6, -2.6] {
                        let barb = Vec2::from_angle(turn).rotate(v) * tile.x * 0.22;
                        gizmos.line_2d(at, at + barb, color);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const DT: f32 = 1.0 / 60.0;

    /// The first, unhurried solver. The fast one must match it to the bit.
    /// It knows nothing of plants.
    impl Currents {
        fn plain_solve(&mut self, grid: &WorldGrid, dt: f32, rock_changed: bool) {
            let (w, h) = (self.width, self.height);
            let (_, _, tiles) = grid.export_tiles();
            let open: Vec<bool> = tiles.iter().map(|t| t.kind.is_water()).collect();

            // Water carries its own motion. Trace each face back to where its
            // water came from, then push it with buoyancy and slow it with drag.
            self.guess(rock_changed);
            let old = self.clone();
            let keep = 1.0 / (1.0 + CONVECT_DAMPING * dt);
            let mut chart = Plan::default();
            chart.fit(grid);
            chart.chart_tide(grid);
            let tide = f32::from(u8::from(self.tide)) * old.tide_push(dt);
            for y in 0..h {
                for x in 0..=w {
                    let i = y * (w + 1) + x;
                    self.right[i] = if x > 0 && x < w && open[y * w + x - 1] && open[y * w + x] {
                        let at = Vec2::new(x as f32, y as f32 + 0.5);
                        (old.sample(at - down(old.sample(at)) * dt).x + tide * chart.tide_right[i])
                            * keep
                    } else {
                        0.0
                    };
                }
            }
            for y in 0..=h {
                for x in 0..w {
                    let i = y * w + x;
                    self.up[i] = if y > 0 && y < h && open[i - w] && open[i] {
                        let at = Vec2::new(x as f32 + 0.5, y as f32);
                        // Only differences along a level matter. Whatever a whole
                        // level shares is balanced by pressure in the solve below.
                        let warmth = 0.5 * (tiles[i].temperature + tiles[i - w].temperature);
                        let lift = G * ALPHA_THERMAL * (warmth - 4.0) / TILE_METRES;
                        (old.sample(at - down(old.sample(at)) * dt).y
                            + (dt * lift + tide * chart.tide_up[i]))
                            * keep
                    } else {
                        0.0
                    };
                }
            }

            // Find the pressure that leaves no net flow in any tile. Neighbours
            // always have the opposite colour, so the order cannot matter.
            let doors: Vec<f32> = (0..w * h)
                .map(|i| {
                    let (x, y) = (i % w, i / w);
                    let n = u8::from(x > 0 && open[i - 1])
                        + u8::from(x + 1 < w && open[i + 1])
                        + u8::from(y > 0 && open[i - w])
                        + u8::from(y + 1 < h && open[i + w]);
                    if open[i] && n > 0 {
                        1.0 / f32::from(n)
                    } else {
                        0.0
                    }
                })
                .collect();
            // Start from a guess that is nearly right.
            for (i, push) in old.pressure.iter().enumerate() {
                if doors[i] == 0.0 {
                    self.pressure[i] = 0.0;
                } else {
                    self.plain_spread(i % w, i / w, *push, &open);
                }
            }
            for _ in 0..SWEEPS {
                let mut worst = 0.0_f32;
                for colour in 0..2 {
                    for y in 0..h {
                        for x in (((y + colour) % 2)..w).step_by(2) {
                            let i = y * w + x;
                            if doors[i] == 0.0 {
                                continue;
                            }
                            let excess = self.excess(x, y);
                            worst = worst.max(excess.abs());
                            let push = excess * doors[i] * RELAX;
                            self.pressure[i] += push;
                            self.plain_spread(x, y, push, &open);
                        }
                    }
                }
                if worst < TOLERANCE {
                    break;
                }
            }
            for v in self.right.iter_mut().chain(&mut self.up) {
                *v = v.clamp(-LIMIT, LIMIT);
            }
        }

        /// Push water out of a tile through every open side.
        fn plain_spread(&mut self, x: usize, y: usize, push: f32, open: &[bool]) {
            let (w, h) = (self.width, self.height);
            let i = y * w + x;
            let row = y * (w + 1) + x;
            if x > 0 && open[i - 1] {
                self.right[row] -= push;
            }
            if x + 1 < w && open[i + 1] {
                self.right[row + 1] += push;
            }
            if y > 0 && open[i - w] {
                self.up[i] += push;
            }
            if y + 1 < h && open[i + w] {
                self.up[i + w] -= push;
            }
        }
    }

    #[test]
    fn the_fast_solver_matches_the_plain_one_exactly() {
        for seed in [42, 7, 314] {
            let mut grid = crate::world_gen::generate_basin(seed, 120, 120);
            let mut fast = Currents::new(true).with_tide(seed != 42);
            fast.fit(&grid);
            let mut plain = fast.clone();
            for round in 0..40 {
                // Rock can be painted while the water moves.
                let mut changed = false;
                if round == 20 {
                    for (x, y) in [(60, 60), (30, 70)] {
                        changed |= grid.tile(x, y).kind.is_water();
                        grid.tile_mut(x, y).kind = TileKind::Stone;
                    }
                }
                plain.tide_clock = fast.tide_clock;
                fast.solve(&grid, DT * EVERY as f32);
                plain.plain_solve(&grid, DT * EVERY as f32, changed);
                let bits = |f: &Currents| -> Vec<u32> {
                    let all = f.right.iter().chain(&f.up).chain(&f.pressure);
                    // Closed faces may differ in the sign of zero.
                    all.map(|v| (v + 0.0).to_bits()).collect()
                };
                let same = bits(&fast) == bits(&plain);
                assert!(same, "seed {seed}, round {round}");
            }
        }
    }

    #[test]
    fn plants_slow_the_tide_and_push_it_around_them() {
        let speeds = |area: f32| {
            let mut grid = sea(60, 32);
            let mut flow = Currents::new(true).with_tide(true);
            flow.stand().clear(60 * 32);
            // A forest in the deep half, in the middle of the sea.
            for (x, y) in (24..36).flat_map(|x| (20..31).map(move |y| (x, y))) {
                flow.stand().add(y * 60 + x, [area; 2]);
            }
            run(&mut grid, &mut flow, (TIDE_PERIOD / DT) as usize / 4);
            assert!(worst_gap(&flow) < 1e-3);
            let mean = |rows: std::ops::Range<usize>| {
                let n = rows.len() as f32;
                rows.map(|y| flow.right[y * 61 + 30].abs()).sum::<f32>() / n
            };
            (mean(20..31), mean(16..20))
        };
        let (bare, thin, thick) = (speeds(0.0), speeds(0.5), speeds(4.0));
        // Thicker stands slow it more, and some water passes above them instead.
        assert!(thin.0 < 0.95 * bare.0, "{bare:?} {thin:?}");
        assert!(thick.0 < 0.8 * thin.0, "{thin:?} {thick:?}");
        assert!(thick.0 > 0.02 * bare.0, "{thick:?}");
        assert!(thick.1 > 1.05 * bare.1, "{bare:?} {thick:?}");
    }

    /// Speeds over one tide in a generated ocean, with and without its plants.
    #[test]
    #[ignore = "measurement"]
    fn kelp_report() {
        let seed: u64 = std::env::var("SEED").map_or(42, |v| v.parse().unwrap());
        let mut app = crate::testing::generated_ocean(seed);
        app.insert_resource(Currents::new(true).with_tide(true));
        let minutes: usize = std::env::var("MINUTES").map_or(1, |v| v.parse().unwrap());
        (0..3600 * minutes).for_each(|_| app.update());
        let grid = app.world().resource::<WorldGrid>().clone();
        let bare = {
            let mut flow = app.world().resource::<Currents>().clone();
            flow.plan.stand = default();
            flow
        };
        let mut flows = [bare, app.world().resource::<Currents>().clone()];
        let stand = flows[1].plan.stand.clone();
        let area = |i: usize| stand.0[i][0] as f32 / Stand::WHOLE;
        let mut sums = vec![[0.0_f64; 2]; 120 * 120];
        let mut grids = [grid.clone(), grid.clone()];
        // The first tide lets both settle.
        for tick in 0..(2.0 * TIDE_PERIOD / DT) as usize {
            for k in 0..2 {
                run(&mut grids[k], &mut flows[k], 1);
                if tick >= (TIDE_PERIOD / DT) as usize && tick % 60 == 0 {
                    for (i, sum) in sums.iter_mut().enumerate() {
                        let at = Vec2::new((i % 120) as f32 + 0.5, (i / 120) as f32 + 0.5);
                        sum[k] += f64::from(flows[k].sample(at).length_squared());
                    }
                }
            }
        }
        for (name, least, most) in [
            ("no plants", -1.0, 0.0),
            ("thin", 0.0, 0.3),
            ("middling", 0.3, 0.8),
            ("thick", 0.8, 1e9),
        ] {
            let mut rows: Vec<[f32; 2]> = (0..120 * 120)
                .filter(|i| {
                    let kind = &grid.tile(i % 120, i / 120).kind;
                    kind.is_water() && area(*i) > least && area(*i) <= most
                })
                .map(|i| sums[i].map(|v| (v / 60.0).sqrt() as f32 * 20.0))
                // Only water that moves.
                .filter(|v| v[0] > 1.0)
                .collect();
            let n = rows.len();
            if n == 0 {
                continue;
            }
            let mean = |k: usize| rows.iter().map(|v| v[k]).sum::<f32>() / n as f32;
            let (before, after) = (mean(0), mean(1));
            rows.sort_by(|a, b| (a[1] / a[0]).total_cmp(&(b[1] / b[0])));
            let ratio = |at: usize| rows[at][1] / rows[at][0];
            println!(
                "kelp,{seed},{name},tiles {n},before {before:.2},after {after:.2},ratio p10 {:.2} median {:.2} p90 {:.2}",
                ratio(n / 10),
                ratio(n / 2),
                ratio(n * 9 / 10),
            );
        }
        let timings = app.world().resource::<SystemTimings>();
        println!(
            "cost,{seed},solve needs plants {:?}",
            timings.current.get("plant_drag")
        );
        let dt = DT * EVERY as f32;
        for (k, name) in ["bare", "plants"].iter().enumerate() {
            let mut spent: Vec<_> = (0..1000)
                .map(|_| {
                    let t = std::time::Instant::now();
                    flows[k].solve(&grids[k], dt);
                    t.elapsed()
                })
                .collect();
            spent.sort();
            println!("cost,{seed},solve {name},median {:?}", spent[500]);
        }
    }

    #[test]
    fn the_tide_slides_layers_past_each_other_and_turns() {
        let mut grid = sea(42, 22);
        let mut flow = Currents::new(true).with_tide(true);
        let speed = |flow: &Currents, y: usize| flow.right[y * 43 + 21];
        let quarter = (TIDE_PERIOD / DT) as usize / 4;
        run(&mut grid, &mut flow, quarter);
        let (top, bottom) = (speed(&flow, 1), speed(&flow, 20));
        assert!(top > 0.1 && bottom < -0.1, "{top} {bottom}");
        assert!(top < TIDE_SPEED && bottom > -TIDE_SPEED, "{top} {bottom}");
        assert!(speed(&flow, 10).abs() < 0.2 * top);
        assert!(worst_gap(&flow) < 1e-3);
        run(&mut grid, &mut flow, 2 * quarter);
        assert!(speed(&flow, 1) < -0.1 && speed(&flow, 20) > 0.1);
    }

    #[test]
    fn only_water_open_to_the_sky_has_a_tide() {
        // A sea, a floor of rock, and a sealed cavern underneath.
        let mut grid = sea(42, 42);
        for x in 0..42 {
            grid.tile_mut(x, 20).kind = TileKind::Stone;
        }
        let fastest = |grid: &WorldGrid, rows: std::ops::Range<usize>| {
            let mut plan = Plan::default();
            plan.fit(grid);
            plan.chart_tide(grid);
            let faces = &plan.tide_right[rows.start * 43..rows.end * 43];
            faces.iter().fold(0.0_f32, |most, v| most.max(v.abs()))
        };
        assert!(fastest(&grid, 0..20) > 0.5);
        assert_eq!(fastest(&grid, 21..42), 0.0);
        // Ice floats, so the tide passes under it. A lid of rock stops it.
        let mut lid = grid.clone();
        for (kind, moves) in [(TileKind::Ice, true), (TileKind::Stone, false)] {
            (0..42).for_each(|x| lid.tile_mut(x, 0).kind = kind);
            assert_eq!(fastest(&lid, 0..20) > 0.5, moves, "{kind:?}");
        }
        // One hole in the lid lets in a little.
        let whole = fastest(&grid, 0..20);
        lid.tile_mut(20, 0).kind = TileKind::Air;
        let little = fastest(&lid, 0..20);
        assert!(little > 0.0 && little < 0.2 * whole, "{little} {whole}");
        // Digging through the floor lets it into the cavern.
        for x in 5..12 {
            grid.tile_mut(x, 20).kind = TileKind::Water;
        }
        assert!(fastest(&grid, 21..42) > 0.1);
        // A pool beside a sea barely moves.
        let mut grid = sea(120, 20);
        for y in 0..20 {
            grid.tile_mut(8, y).kind = TileKind::Stone;
        }
        let mut plan = Plan::default();
        plan.fit(&grid);
        plan.chart_tide(&grid);
        let most = |from: usize, to: usize| {
            let faces = plan.tide_right.chunks(121).flat_map(|row| &row[from..to]);
            faces.fold(0.0_f32, |most, v| most.max(v.abs()))
        };
        assert!(
            most(0, 9) < 0.1 * most(9, 121),
            "{} {}",
            most(0, 9),
            most(9, 121)
        );
    }

    /// Cost of each part of the water, and of the signal grid.
    #[test]
    #[ignore = "measurement"]
    fn water_costs() {
        use crate::world_gen::Map;
        let volcano = Map::FirstSea(crate::first_sea::Shape::Volcano);
        for (name, map) in [("chambers", Map::Chambers), ("volcano", volcano)] {
            println!("{name}");
            let w = map.width(120);
            let mut grid = map.generate(42, w, 120);
            let mut flow = Currents::new(true).with_tide(true);
            run(&mut grid, &mut flow, 1200);
            let mut signals = crate::world::SignalGrid::new(w, 120);
            for i in 0..200 {
                signals.emit(i * 37 % w, i * 53 % 120, 1.0);
            }
            let solid: Vec<bool> = grid
                .export_tiles()
                .2
                .iter()
                .map(|t| t.kind.is_solid())
                .collect();
            let dt = DT * EVERY as f32;
            let time = |name: &str, rounds: usize, work: &mut dyn FnMut()| {
                let mut spent: Vec<_> = (0..rounds)
                    .map(|_| {
                        let t = std::time::Instant::now();
                        work();
                        t.elapsed()
                    })
                    .collect();
                spent.sort();
                println!(
                    "cost,{name},median {:?},p95 {:?}",
                    spent[rounds / 2],
                    spent[rounds * 95 / 100]
                );
            };
            let mut other = flow.clone();
            time("solve, plain", 400, &mut || {
                other.plain_solve(&grid, dt, false)
            });
            let mut other = flow.clone().with_tide(false);
            time("solve", 400, &mut || other.solve(&grid, dt));
            time("tide chart", 5, &mut || {
                let mut plan = Plan::default();
                plan.fit(&grid);
                plan.chart_tide(&grid);
            });
            let mut other = flow.clone().with_tide(true);
            time("solve, tide", 400, &mut || other.solve(&grid, dt));
            time("signals", 400, &mut || signals.step(&solid));
            let mut still = grid.clone();
            time("water, vertical only", 400, &mut || still.physics_step(DT));
            time("water, flowing", 400, &mut || {
                grid.flowing_step(DT, &mut flow)
            });
            time("water, flowing, gas breaks down", 400, &mut || {
                grid.burning_step(DT, &mut flow)
            });
        }
    }

    /// Breaking a wall works this out in the middle of play.
    #[test]
    fn the_path_of_the_tide_settles_in_time() {
        use crate::{first_sea::Shape, world_gen::Map};
        for seed in [42, 7] {
            for map in [Map::Chambers, Map::FirstSea(Shape::Volcano)] {
                let grid = map.generate(seed, map.width(120), 120);
                let mut plan = Plan::default();
                plan.fit(&grid);
                plan.chart_tide(&grid);
                let (w, mut worst) = (grid.width, 0.0_f32);
                for i in (0..w * grid.height).filter(|i| plan.open[*i]) {
                    let face = i / w * (w + 1) + i % w;
                    let sideways = plan.tide_right[face] - plan.tide_right[face + 1];
                    let excess = sideways + plan.tide_up[i + w] - plan.tide_up[i];
                    worst = worst.max(excess.abs());
                }
                assert!(worst < 5e-4, "{map:?} seed {seed}: {worst}");
            }
        }
    }

    /// A closed tank with rock on all sides.
    fn tank(w: usize, h: usize) -> WorldGrid {
        let mut grid = WorldGrid::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                let tile = grid.tile_mut(x, y);
                *tile = crate::world::Tile::default_water(0.0);
                tile.nutrient_regen = 0.0;
                if edge {
                    tile.kind = TileKind::Stone;
                    tile.terrain_flags = crate::world::flags::OBSTACLE;
                    tile.nutrients = 0.0;
                }
            }
        }
        grid
    }

    /// A tank without a lid.
    fn sea(w: usize, h: usize) -> WorldGrid {
        let mut grid = tank(w, h);
        (1..w - 1).for_each(|x| grid.tile_mut(x, 0).kind = TileKind::Air);
        grid
    }

    fn run(grid: &mut WorldGrid, flow: &mut Currents, ticks: usize) {
        for _ in 0..ticks {
            grid.flowing_step(DT, flow);
        }
    }

    fn worst_gap(flow: &Currents) -> f32 {
        (0..flow.width * flow.height)
            .map(|i| flow.excess(i % flow.width, i / flow.width).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn even_temperature_leaves_water_still() {
        let mut grid = tank(24, 20);
        let mut flow = Currents::new(true);
        run(&mut grid, &mut flow, 600);
        let fastest = flow
            .right
            .iter()
            .chain(&flow.up)
            .fold(0.0, |m, v| v.abs().max(m));
        assert!(fastest < 1e-3, "{fastest}");
    }

    #[test]
    fn a_vent_drives_a_plume_and_the_basin_circulates() {
        let mut grid = tank(41, 30);
        grid.tile_mut(20, 28).heat_source = 0.5;
        let mut flow = Currents::new(true);
        run(&mut grid, &mut flow, 3600);
        let plume = flow.rise(20, 20);
        assert!(plume > 0.005, "{plume}");
        // Water sinks far from the vent, flows in below and out above.
        assert!(flow.rise(5, 15) < 0.0);
        let row = |y: usize, x: usize| flow.right[y * 42 + x];
        assert!(row(27, 15) > 0.0 && row(27, 26) < 0.0);
        assert!(row(2, 15) < 0.0 && row(2, 26) > 0.0);
        assert!(worst_gap(&flow) < 1e-3, "{}", worst_gap(&flow));
        // No flow through rock.
        for y in 0..30 {
            for x in 0..41 {
                if !grid.tile(x, y).kind.is_water() {
                    let (i, r) = (y * 41 + x, y * 42 + x);
                    let faces = [
                        flow.up[i],
                        flow.up[i + 41],
                        flow.right[r],
                        flow.right[r + 1],
                    ];
                    assert_eq!(faces, [0.0; 4]);
                }
            }
        }
    }

    #[test]
    fn flow_moves_dissolved_matter_without_making_any() {
        let mut grid = tank(41, 30);
        grid.tile_mut(20, 28).heat_source = 0.5;
        let mut flow = Currents::new(true);
        run(&mut grid, &mut flow, 1800);
        let concentration = |x: usize, y: usize| if x < 20 { 0.6 } else { 0.1 + y as f32 * 0.01 };
        let water: Vec<(usize, usize)> =
            (1..29).flat_map(|y| (1..40).map(move |x| (x, y))).collect();
        let of = |i: usize| concentration(i % 41, i / 41);
        let net: f64 = water
            .iter()
            .map(|&(x, y)| f64::from(flow.supply(x, y, of)))
            .sum();
        let moved: f64 = water
            .iter()
            .map(|&(x, y)| f64::from(flow.supply(x, y, of)).abs())
            .sum();
        assert!(moved > 0.01 && net.abs() < 1e-4 * moved, "{net} of {moved}");
        // An even mixture stays even.
        for (x, y) in water {
            assert!(flow.supply(x, y, |_| 0.5).abs() < 1e-3);
        }
    }

    #[test]
    fn a_saved_flow_continues_exactly() {
        let mut heated = tank(30, 24);
        heated.tile_mut(9, 22).heat_source = 0.5;
        let ocean = crate::world_gen::generate_basin(7, 120, 120);
        for (mut grid, tide) in [(ocean, true), (heated, false)] {
            let mut flow = Currents::new(true).with_tide(tide);
            run(&mut grid, &mut flow, 1003);
            assert_eq!(flow.before.is_empty(), !tide);
            let text = ron::to_string(&flow).unwrap();
            let mut loaded: Currents = ron::from_str(&text).unwrap();
            assert_eq!(loaded, flow);
            let mut copy = grid.clone();
            run(&mut grid, &mut flow, 500);
            run(&mut copy, &mut loaded, 500);
            assert_eq!(loaded, flow);
            for (a, b) in grid.export_tiles().2.iter().zip(copy.export_tiles().2) {
                assert_eq!(a.temperature.to_bits(), b.temperature.to_bits());
            }
        }
        // Damaged fields fall back to still water.
        let mut copy = tank(30, 24);
        let mut loaded = Currents::new(true);
        run(&mut copy, &mut loaded, 60);
        loaded.up[40] = f32::NAN;
        run(&mut copy, &mut loaded, 60);
        assert!(loaded.up.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn loose_things_drift_while_rooted_ones_stay() {
        use crate::components::Velocity;
        let mut grid = tank(41, 30);
        grid.tile_mut(20, 28).heat_source = 0.5;
        let mut flow = Currents::new(true);
        run(&mut grid, &mut flow, 3600);
        let mut settings = Settings::default();
        settings.simulation.world_width = 41.0 * 20.0;
        settings.simulation.world_height = 30.0 * 20.0;
        let world = Vec2::new(820.0, 600.0);
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f32(DT));
        let mut app = App::new();
        app.insert_resource(grid)
            .insert_resource(settings)
            .insert_resource(time)
            .insert_resource(flow.clone())
            .add_systems(Update, drift_system);
        // Above the vent, where the plume rises.
        let start = Vec2::new(0.0, -80.0);
        assert!(flow.at(start, world).y > 0.0);
        let bud = |plant| FoodBud {
            plant,
            remaining: 1.0,
            max_energy: 1.0,
            base_size: 1.0,
            is_meat: true,
            growth_rate: 0.0,
            attached_node: None,
            offset_along: 0.0,
        };
        let plant = app.world_mut().spawn_empty().id();
        let animal = app.world_mut().spawn((Creature, Position(start))).id();
        let microbe = app
            .world_mut()
            .spawn((Microbe, Velocity(Vec2::ZERO), Position(start)))
            .id();
        let rooted = app
            .world_mut()
            .spawn((bud(Some(plant)), Position(start)))
            .id();
        let loose = app.world_mut().spawn((bud(None), Position(start))).id();
        let pressed = Vec2::new(0.0, 279.9);
        let ceiling = app.world_mut().spawn((Creature, Position(pressed))).id();
        for _ in 0..600 {
            app.update();
        }
        let place = |e: Entity| app.world().get::<Position>(e).unwrap().0;
        for e in [animal, microbe, loose] {
            assert!(place(e).y > start.y + 0.5, "{}", place(e));
            assert_eq!(place(e), place(animal));
        }
        assert_eq!(place(rooted), start);
        let grid = app.world().resource::<WorldGrid>();
        assert!(!grid.is_blocked_at(place(ceiling), world.x, world.y));
        // Without the rule nothing moves.
        let before = place(animal);
        app.world_mut().resource_mut::<Currents>().enabled = false;
        app.update();
        assert_eq!(app.world().get::<Position>(animal).unwrap().0, before);
    }

    #[test]
    fn a_colony_drifts_as_one_raft_and_stops_at_rock() {
        let mut grid = tank(41, 30);
        grid.tile_mut(20, 28).heat_source = 0.5;
        let mut flow = Currents::new(true);
        run(&mut grid, &mut flow, 3600);
        let mut settings = Settings::default();
        settings.simulation.world_width = 820.0;
        settings.simulation.world_height = 600.0;
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f32(DT));
        let mut app = App::new();
        app.insert_resource(grid)
            .insert_resource(settings)
            .insert_resource(time)
            .insert_resource(flow)
            .add_systems(Update, drift_system);
        let cell = |colony: u64| -> Cell {
            ron::from_str(&format!(
                "(id:1,parent:0,root:1,generation:0,colony:{colony},genes:(light:1,uptake:1,\
                 motor:1,sense:1,divide:1,stick:1),age:0,heading:0.0,memory:0.0)"
            ))
            .unwrap()
        };
        // One raft is free in the plume. The other already touches the ceiling.
        let free = [
            Vec2::new(-30.0, -80.0),
            Vec2::new(0.0, -80.0),
            Vec2::new(30.0, -60.0),
        ];
        let stuck = [Vec2::new(0.0, 279.9999), Vec2::new(0.0, 200.0)];
        let mut add = |colony, at: Vec2| {
            app.world_mut()
                .spawn((Microbe, cell(colony), Position(at)))
                .id()
        };
        let a = free.map(|at| add(1, at));
        let b = stuck.map(|at| add(2, at));
        for _ in 0..600 {
            app.update();
        }
        let place = |e: Entity| app.world().get::<Position>(e).unwrap().0;
        let moved = place(a[0]) - free[0];
        assert!(moved.y > 0.5, "{moved}");
        for (e, start) in a.iter().zip(free) {
            assert!((place(*e) - start - moved).length() < 1e-2);
        }
        let grid = app.world().resource::<WorldGrid>();
        assert!(!grid.is_blocked_at(place(b[0]), 820.0, 600.0));
        assert!((place(b[0]) - place(b[1]) - (stuck[0] - stuck[1])).length() < 1e-2);
    }

    /// Prints what the rule does to a real basin, and what it costs.
    #[test]
    #[ignore = "measurement"]
    fn basin_report() {
        let seed: u64 = std::env::var("SEED").map_or(42, |v| v.parse().unwrap());
        {
            let mut still = crate::world_gen::generate_basin(seed, 120, 120);
            let mut grid = still.clone();
            let tide = std::env::var("TIDES").as_deref() == Ok("1");
            let mut flow = Currents::new(true).with_tide(tide);
            let mut worst = 0.0_f32;
            println!(
                "seed,minute,mean_speed,median,p99_speed,max_speed,gap,mean_temp,mean_temp_off,o2,o2_off"
            );
            let mut spent = [std::time::Duration::ZERO; 2];
            // Look a quarter tide after slack water, when it runs hardest.
            for minute in 1..=10 {
                for _ in 0..if minute == 1 { 900 } else { 3600 } {
                    let t = std::time::Instant::now();
                    grid.flowing_step(DT, &mut flow);
                    spent[0] += t.elapsed();
                    let t = std::time::Instant::now();
                    still.physics_step(DT);
                    spent[1] += t.elapsed();
                }
                worst = worst.max(worst_gap(&flow));
                let mut speeds: Vec<f32> = (0..120 * 120)
                    .filter(|i| grid.tile(i % 120, i / 120).kind.is_water())
                    .map(|i| {
                        flow.sample(Vec2::new((i % 120) as f32 + 0.5, (i / 120) as f32 + 0.5))
                            .length()
                            * 20.0
                    })
                    .collect();
                speeds.sort_by(f32::total_cmp);
                let n = speeds.len();
                let mean = |g: &WorldGrid, of: fn(&crate::world::Tile) -> f32| {
                    let water = g.export_tiles().2.iter().filter(|t| t.kind.is_water());
                    water.map(|t| f64::from(of(t))).sum::<f64>() / n as f64
                };
                println!(
                    "{seed},{minute},{:.3},{:.3},{:.3},{:.3},{worst:.1e},{:.2},{:.2},{:.2},{:.2}",
                    speeds.iter().sum::<f32>() / n as f32,
                    speeds[n / 2],
                    speeds[n * 99 / 100],
                    speeds[n - 1],
                    mean(&grid, |t| t.temperature),
                    mean(&still, |t| t.temperature),
                    mean(&grid, |t| t.oxygen),
                    mean(&still, |t| t.oxygen),
                );
            }
            let top = (0..120 * 120)
                .max_by(|a, b| {
                    flow.rise(a % 120, a / 120)
                        .total_cmp(&flow.rise(b % 120, b / 120))
                })
                .unwrap();
            println!("fastest rise at tile {},{}", top % 120, top / 120);
            println!(
                "per tick: flowing {:?}, vertical only {:?}",
                spent[0] / 33_300,
                spent[1] / 33_300
            );
        }
    }

    /// A generated ocean filled the way the game fills it, with its real water.
    /// CURRENTS, JOINTED and ENERGY set to 1 turn on rules. Prints one row a
    /// minute, then what happened to nutrients and how far life moved.
    #[test]
    #[ignore = "measurement"]
    fn currents_trial() {
        use crate::analytics::AnalyticsData;
        use crate::components::Plant;
        use crate::ledger::{Ledger, Pool};
        use crate::lineage::Lineage;
        use crate::state::SimStats;
        let on = |name: &str| std::env::var(name).as_deref() == Ok("1");
        let number = |name: &str, other: u64| {
            std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap())
        };
        let (seed, minutes) = (number("SEED", 42), number("MINUTES", 10));
        let rule = u8::from(on("CURRENTS"));
        let mut app = crate::testing::generated_ocean(seed);
        let sim = &app.world().resource::<Settings>().simulation;
        let world = Vec2::new(sim.world_width, sim.world_height);

        // Where each animal and spore was first and last seen, and for how long.
        type Track = (Vec2, Vec2, u32);
        let mut animals = BTreeMap::<u64, Track>::new();
        let mut spores = BTreeMap::<u64, Track>::new();
        let (mut carried, mut looks) = (0.0, 0.0_f64);
        println!(
            "row,currents,seed,minute,animals,families,births,deepest,deaths,starved,plants,food,nutrients"
        );
        for minute in 1..=minutes {
            for second in 0..60 {
                for _ in 0..60 {
                    app.update();
                    app.world().resource::<Ledger>().assert_balanced();
                }
                let world_mut = app.world_mut();
                let flow = world_mut.resource::<Currents>().clone();
                let mut query = world_mut.query_filtered::<(&Lineage, &Position), With<Creature>>();
                for (line, at) in query.iter(world_mut) {
                    let track = animals.entry(line.id).or_insert((at.0, at.0, 0));
                    (track.1, track.2) = (at.0, track.2 + 1);
                    if second % 10 == 0 {
                        carried += f64::from(flow.at(at.0, world).length());
                        looks += 1.0;
                    }
                }
                let mut query = world_mut.query_filtered::<(Entity, &Position), With<Spore>>();
                for (e, at) in query.iter(world_mut) {
                    let track = spores.entry(e.to_bits()).or_insert((at.0, at.0, 0));
                    (track.1, track.2) = (at.0, track.2 + 1);
                }
            }
            let world_mut = app.world_mut();
            let mut query = world_mut.query_filtered::<&Lineage, With<Creature>>();
            let roots: Vec<u64> = query.iter(world_mut).map(|l| l.root).collect();
            let distinct = roots
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            let plants = world_mut.query::<&Plant>().iter(world_mut).count();
            let stats = world_mut.resource::<SimStats>();
            let f = &world_mut.resource::<AnalyticsData>().families;
            println!(
                "row,{rule},{seed},{minute},{},{distinct},{},{},{},{},{plants},{:.1},{:.1}",
                roots.len(),
                f.descendants,
                f.deepest,
                stats.deaths,
                stats.starvation_deaths,
                stats.food_eaten,
                stats.nutrients_eaten
            );
        }
        let ledger = app.world().resource::<Ledger>();
        let flow = |cause| ledger.totals.get(&(Pool::Nutrient, cause)).copied();
        let regrown = flow("regeneration").unwrap_or(0.0);
        let lost = -flow("water ceiling").unwrap_or(0.0);
        let travel = |tracks: &BTreeMap<u64, Track>, least: u32| {
            let far: Vec<f32> = tracks
                .values()
                .filter(|t| t.2 >= least)
                .map(|t| t.0.distance(t.1))
                .collect();
            (far.iter().sum::<f32>() / far.len().max(1) as f32, far.len())
        };
        let (animal, n) = travel(&animals, 60);
        let (spore, m) = travel(&spores, 5);
        println!(
            "end,currents,seed,regeneration,ceiling,share,animal_travel,animals,spore_travel,spores,water_speed_at_animals"
        );
        println!(
            "end,{rule},{seed},{regrown:.1},{lost:.1},{:.4},{animal:.1},{n},{spore:.1},{m},{:.3}",
            lost / regrown,
            carried / looks.max(1.0)
        );
    }
}
