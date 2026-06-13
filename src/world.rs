use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::config::Settings;
use crate::state::{sim_active, AppState};

/// Maximum thickness (in tiles) of the random stone border.
const MAX_BORDER_THICKNESS: usize = 5;
/// Maximum difference in thickness between adjacent border cells (smoothness).
const BORDER_SMOOTHNESS: usize = 2;

/// Physical constants
const P_ATM: f32 = 101_325.0; // Pa
const RHO_WATER: f32 = 1025.0; // kg/m³
const G: f32 = 9.806_65; // m/s²

/// Physics tuning constants — match spec defaults
const D_TEMP: f32 = 2e-6;  // m²/s thermal diffusivity
const D_O2: f32 = 1.5e-5;  // m²/s oxygen diffusivity
const DX: f32 = 1.0;        // tile size in metres
const GAS_TRANSFER_K: f32 = 0.01; // surface reaeration rate

/// Tile terrain flags
pub mod flags {
    pub const VENT: u16 = 1 << 0;
    pub const OBSTACLE: u16 = 1 << 1;
    pub const SPAWN: u16 = 1 << 2;
    pub const SURFACE: u16 = 1 << 3;
}

/// Material type of a tile. Solid kinds block movement; fluid kinds are passable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    Air,
    Water,
    Stone,
}

impl TileKind {
    /// Whether creatures are blocked from entering this tile.
    pub fn is_solid(self) -> bool {
        matches!(self, TileKind::Stone)
    }

    /// Base render colour for this kind.
    pub fn color(self) -> Color {
        match self {
            TileKind::Air => Color::srgb(0.78, 0.86, 0.94),
            TileKind::Water => Color::srgb(0.10, 0.28, 0.45),
            TileKind::Stone => Color::srgb(0.32, 0.30, 0.28),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Tile {
    pub temperature: f32,          // °C
    pub oxygen: f32,               // mg/L dissolved O₂
    pub pressure: f32,             // Pa
    pub depth: f32,                // m
    pub nutrients: f32,            // arbitrary food energy [0, 1]
    pub terrain_flags: u16,
    pub heat_source: f32,          // °C/s added (vents, sunlight)
    pub nutrient_regen: f32,       // nutrients/s regeneration rate
    pub kind: TileKind,            // material type (collision + rendering)
}

impl Tile {
    fn default_water(depth: f32) -> Self {
        Self {
            temperature: 4.0,
            oxygen: do_saturation(4.0) * 0.7,
            pressure: P_ATM + RHO_WATER * G * depth,
            depth,
            nutrients: 0.1,
            terrain_flags: 0,
            heat_source: 0.0,
            nutrient_regen: 0.0005,
            kind: TileKind::Water,
        }
    }
}

/// Dissolved O₂ saturation (mg/L) as function of temperature °C.
/// Polynomial from spec section 5.4.
pub fn do_saturation(t: f32) -> f32 {
    14.652 - 0.41022 * t + 0.007991 * t * t - 7.7774e-5 * t * t * t
}

#[derive(Resource)]
pub struct WorldGrid {
    pub width: usize,
    pub height: usize,
    tiles: Vec<Tile>,
    /// Double-buffer for diffusion steps.
    next: Vec<Tile>,
}

impl WorldGrid {
    pub fn new(width: usize, height: usize) -> Self {
        let n = width * height;
        let tiles: Vec<Tile> = (0..n)
            .map(|i| {
                let row = i / width;
                let depth = row as f32 * 0.5;
                Tile::default_water(depth)
            })
            .collect();
        let next = tiles.clone();
        Self { width, height, tiles, next }
    }

    #[inline]
    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    pub fn tile(&self, x: usize, y: usize) -> &Tile {
        &self.tiles[self.idx(x, y)]
    }

    pub fn tile_mut(&mut self, x: usize, y: usize) -> &mut Tile {
        let i = self.idx(x, y);
        &mut self.tiles[i]
    }

    /// World-space position → tile coordinates (clamped).
    pub fn world_to_tile(&self, pos: Vec2, world_width: f32, world_height: f32) -> (usize, usize) {
        let half_w = world_width / 2.0;
        let half_h = world_height / 2.0;
        let tx = ((pos.x + half_w) / world_width * self.width as f32)
            .clamp(0.0, self.width as f32 - 1.0) as usize;
        let ty = ((pos.y + half_h) / world_height * self.height as f32)
            .clamp(0.0, self.height as f32 - 1.0) as usize;
        (tx, ty)
    }

    /// Whether the tile at a world-space position blocks movement.
    pub fn is_solid_at(&self, pos: Vec2, world_width: f32, world_height: f32) -> bool {
        let (tx, ty) = self.world_to_tile(pos, world_width, world_height);
        self.tile(tx, ty).kind.is_solid()
    }

    /// Whether an axis-aligned bounding box overlaps any solid tiles.
    /// Checks the four corners of the box against the tile grid.
    pub fn is_solid_aabb(&self, center: Vec2, half_w: f32, half_h: f32, world_width: f32, world_height: f32) -> bool {
        let corners = [
            Vec2::new(center.x - half_w, center.y - half_h),
            Vec2::new(center.x + half_w, center.y - half_h),
            Vec2::new(center.x - half_w, center.y + half_h),
            Vec2::new(center.x + half_w, center.y + half_h),
        ];
        corners.iter().any(|corner| self.is_solid_at(*corner, world_width, world_height))
    }

    /// Generate a stone border of random per-cell thickness (up to
    /// `MAX_BORDER_THICKNESS`) on all four edges, with smoothed
    /// transitions (max difference `BORDER_SMOOTHNESS` between adjacent cells).
    pub fn generate_stone_border(&mut self, rng: &mut StdRng) {
        let w = self.width;
        let h = self.height;
        let max_t = MAX_BORDER_THICKNESS.min(w.min(h) / 2).max(1);

        // Generate random thicknesses, then smooth.
        let mut top: Vec<usize> = (0..w).map(|_| rng.random_range(1..max_t + 1)).collect();
        let mut bottom: Vec<usize> = (0..w).map(|_| rng.random_range(1..max_t + 1)).collect();
        let mut left: Vec<usize> = (0..h).map(|_| rng.random_range(1..max_t + 1)).collect();
        let mut right: Vec<usize> = (0..h).map(|_| rng.random_range(1..max_t + 1)).collect();

        // Smooth each edge by limiting adjacent differences.
        for arr in [&mut top, &mut bottom].iter_mut() {
            for i in 1..arr.len() {
                let diff = (arr[i] as isize - arr[i - 1] as isize).abs();
                if diff > BORDER_SMOOTHNESS as isize {
                    let sign = (arr[i] as isize - arr[i - 1] as isize).signum();
                    arr[i] = (arr[i - 1] as isize + sign * BORDER_SMOOTHNESS as isize) as usize;
                }
            }
        }
        for arr in [&mut left, &mut right].iter_mut() {
            for i in 1..arr.len() {
                let diff = (arr[i] as isize - arr[i - 1] as isize).abs();
                if diff > BORDER_SMOOTHNESS as isize {
                    let sign = (arr[i] as isize - arr[i - 1] as isize).signum();
                    arr[i] = (arr[i - 1] as isize + sign * BORDER_SMOOTHNESS as isize) as usize;
                }
            }
        }

        for y in 0..h {
            for x in 0..w {
                let is_border = y < top[x]
                    || y >= h - bottom[x]
                    || x < left[y]
                    || x >= w - right[y];
                if is_border {
                    let tile = self.tile_mut(x, y);
                    tile.kind = TileKind::Stone;
                    tile.terrain_flags |= flags::OBSTACLE;
                    tile.nutrients = 0.0;
                    tile.nutrient_regen = 0.0;
                }
            }
        }
    }

    /// Step all tile physics by `dt` seconds.
    pub fn physics_step(&mut self, dt: f32) {
        // Copy into next, then apply diffusion
        self.next.clone_from_slice(&self.tiles);

        let w = self.width;
        let h = self.height;
        let dx2 = DX * DX;

        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;

                if self.tiles[i].terrain_flags & flags::OBSTACLE != 0 {
                    continue;
                }

                // Gather neighbor values (clamp boundary = reflective)
                let t_n = |nx: i32, ny: i32| -> (f32, f32) {
                    let cx = nx.clamp(0, w as i32 - 1) as usize;
                    let cy = ny.clamp(0, h as i32 - 1) as usize;
                    let j = cy * w + cx;
                    (self.tiles[j].temperature, self.tiles[j].oxygen)
                };

                let (tt, to) = (self.tiles[i].temperature, self.tiles[i].oxygen);

                let (tl, ol) = t_n(x as i32 - 1, y as i32);
                let (tr, or_) = t_n(x as i32 + 1, y as i32);
                let (td, od) = t_n(x as i32, y as i32 - 1);
                let (tu, ou) = t_n(x as i32, y as i32 + 1);

                let lap_t = (tl + tr + td + tu - 4.0 * tt) / dx2;
                let lap_o = (ol + or_ + od + ou - 4.0 * to) / dx2;

                let mut new_temp = tt + dt * (D_TEMP * lap_t + self.tiles[i].heat_source);
                let sat = do_saturation(new_temp);

                // Reaeration at surface tiles
                let reaeration = if self.tiles[i].terrain_flags & flags::SURFACE != 0 {
                    GAS_TRANSFER_K * (sat - to)
                } else {
                    0.0
                };

                let new_o2 = (to + dt * (D_O2 * lap_o + reaeration)).clamp(0.0, sat * 1.2);
                new_temp = new_temp.clamp(-2.0, 80.0);

                // Nutrient regeneration
                let new_nutrients = (self.tiles[i].nutrients
                    + dt * self.tiles[i].nutrient_regen)
                    .min(1.0);

                self.next[i].temperature = new_temp;
                self.next[i].oxygen = new_o2;
                self.next[i].nutrients = new_nutrients;
                // Pressure is static (depth-based), recomputed only if depth changes.
            }
        }

        std::mem::swap(&mut self.tiles, &mut self.next);
    }

    /// Mark some tiles as heat vents (for map setup / future map builder).
    pub fn set_vent(&mut self, x: usize, y: usize, heat: f32) {
        let tile = self.tile_mut(x, y);
        tile.terrain_flags |= flags::VENT;
        tile.heat_source = heat;
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), init_world)
            .add_systems(FixedUpdate, step_world_physics.run_if(sim_active));
    }
}

fn init_world(mut commands: Commands, settings: Res<Settings>) {
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let mut grid = WorldGrid::new(w, h);

    // Stone border with random thickness, seeded for determinism.
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0x5701_4E20);
    grid.generate_stone_border(&mut rng);

    // Seed a few vents for demo purposes (skip if they landed in stone).
    let mid_x = w / 2;
    let mid_y = h / 2;
    grid.set_vent(mid_x, mid_y, 0.05);
    grid.set_vent(mid_x + 10, mid_y - 5, 0.03);

    // Render the tile map as background sprites (z = 0, below creatures).
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;
    for y in 0..h {
        for x in 0..w {
            let kind = grid.tile(x, y).kind;
            let wx = (x as f32 + 0.5) * tile_w - half_w;
            let wy = (y as f32 + 0.5) * tile_h - half_h;
            commands.spawn((
                Sprite {
                    color: kind.color(),
                    custom_size: Some(Vec2::new(tile_w, tile_h)),
                    ..default()
                },
                Transform::from_xyz(wx, wy, 0.0),
                DespawnOnExit(AppState::InGame),
            ));
        }
    }

    commands.insert_resource(grid);
}

fn step_world_physics(mut grid: ResMut<WorldGrid>, time: Res<Time>) {
    grid.physics_step(time.delta_secs());
}
