use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::config::Settings;
use crate::state::{sim_active, AppState, DebugZones, SimSpeed};

/// Maximum thickness (in tiles) of the random stone border.
const MAX_BORDER_THICKNESS: usize = 5;
/// Maximum difference in thickness between adjacent border cells (smoothness).
const BORDER_SMOOTHNESS: usize = 2;

/// Physical constants
const P_ATM: f32 = 101_325.0; // Pa
const RHO_WATER: f32 = 1025.0; // kg/m³
const G: f32 = 9.806_65; // m/s²
const ALPHA_THERMAL: f32 = 2.1e-4; // 1/°C thermal expansion coefficient for water

/// Physics tuning constants — match spec defaults
const D_TEMP: f32 = 2e-6;  // m²/s thermal diffusivity
const D_O2: f32 = 1.5e-5;  // m²/s oxygen diffusivity
const D_NUTRIENTS: f32 = 1e-5;  // m²/s nutrient diffusivity
const DX: f32 = 1.0;        // tile size in metres
const GAS_TRANSFER_K: f32 = 0.01; // surface reaeration rate
const CONVECT_DAMPING: f32 = 0.5; // 1/s vertical velocity damping
const CONVECT_DRIVE: f32 = 0.3;   // m/s² per °C buoyancy

/// Tile terrain flags
pub mod flags {
    pub const VENT: u16 = 1 << 0;
    pub const OBSTACLE: u16 = 1 << 1;
    pub const SPAWN: u16 = 1 << 2;
    pub const SURFACE: u16 = 1 << 3;
    pub const PLANT_ZONE: u16 = 1 << 4;
    pub const STALACTITE_ZONE: u16 = 1 << 5;
    pub const ALGAE_ZONE: u16 = 1 << 6;
    /// Biome-specific plant slot (filled in `mark_biome_plant_zones`).
    pub const BIOME_PLANT_ZONE: u16 = 1 << 7;
    /// Hot vent (hydrothermal): bigger heat source than VENT.
    pub const HOT_VENT: u16 = 1 << 8;
    /// Cold vent (frozen sea): negative heat source.
    pub const COLD_VENT: u16 = 1 << 9;
}

/// Material type of a tile. Solid kinds block movement; fluid kinds are passable.
///
/// Solids: Stone, Dirt, Sand, Coral, Ice, Basalt, Slime, Salt, Glowstone.
/// Fluids: Air, Water, Magma, PollutedWater, BrineWater.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    Air,
    Water,
    Stone,
    Dirt,
    /// Soft sandy floor.
    Sand,
    /// Coral solid (reef biome).
    Coral,
    /// Frozen water solid (frozen sea biome).
    Ice,
    /// Volcanic rock (hydrothermal vent biome).
    Basalt,
    /// Toxic biological solid (slime biome).
    Slime,
    /// Hardened salt (salt flats biome).
    Salt,
    /// Bioluminescent rock (abyssal plain biome).
    Glowstone,
    /// Hot fluid (hydrothermal vent biome).
    Magma,
    /// Toxic fluid (slime biome).
    PollutedWater,
    /// Cold dense salt water (salt flats / frozen sea).
    BrineWater,
}

impl TileKind {
    /// Whether creatures are blocked from entering this tile.
    pub fn is_solid(self) -> bool {
        matches!(
            self,
            TileKind::Stone
                | TileKind::Dirt
                | TileKind::Sand
                | TileKind::Coral
                | TileKind::Ice
                | TileKind::Basalt
                | TileKind::Slime
                | TileKind::Salt
                | TileKind::Glowstone
        )
    }

    /// Whether this kind is a fluid (Water, Magma, PollutedWater, BrineWater, Air).
    pub fn is_fluid(self) -> bool {
        matches!(
            self,
            TileKind::Air | TileKind::Water | TileKind::Magma
                | TileKind::PollutedWater | TileKind::BrineWater
        )
    }

    /// Base render colour for this kind.
    pub fn color(self) -> Color {
        match self {
            TileKind::Air => Color::srgb(0.78, 0.86, 0.94),
            TileKind::Water => Color::srgb(0.10, 0.28, 0.45),
            TileKind::Stone => Color::srgb(0.32, 0.30, 0.28),
            TileKind::Dirt => Color::srgb(0.55, 0.45, 0.35),
            TileKind::Sand => Color::srgb(0.86, 0.78, 0.55),
            TileKind::Coral => Color::srgb(0.92, 0.55, 0.62),
            TileKind::Ice => Color::srgb(0.78, 0.92, 0.96),
            TileKind::Basalt => Color::srgb(0.18, 0.16, 0.18),
            TileKind::Slime => Color::srgb(0.45, 0.62, 0.18),
            TileKind::Salt => Color::srgb(0.92, 0.92, 0.85),
            TileKind::Glowstone => Color::srgb(0.55, 0.85, 1.00),
            TileKind::Magma => Color::srgb(0.95, 0.40, 0.10),
            TileKind::PollutedWater => Color::srgb(0.22, 0.32, 0.18),
            TileKind::BrineWater => Color::srgb(0.30, 0.55, 0.62),
        }
    }
}

/// Group contiguous tiles of the same kind into axis-aligned rectangles.
/// Returns (tile_x, tile_y, width_in_tiles, height_in_tiles).
fn group_tile_rectangles(grid: &WorldGrid, kind: TileKind) -> Vec<(usize, usize, usize, usize)> {
    let w = grid.width;
    let h = grid.height;
    let mut visited = vec![false; w * h];
    let mut rects = Vec::new();

    for y in 0..h {
        for x in 0..w {
            if grid.tile(x, y).kind != kind || visited[y * w + x] {
                continue;
            }
            // Expand right as far as possible.
            let mut rw = 1;
            while x + rw < w
                && grid.tile(x + rw, y).kind == kind
                && !visited[y * w + (x + rw)]
            {
                rw += 1;
            }
            // Expand down while every cell in the new row matches.
            let mut rh = 1;
            'down: while y + rh < h {
                for dx in 0..rw {
                    if grid.tile(x + dx, y + rh).kind != kind || visited[(y + rh) * w + (x + dx)] {
                        break 'down;
                    }
                }
                rh += 1;
            }
            // Mark rectangle visited.
            for dy in 0..rh {
                for dx in 0..rw {
                    visited[(y + dy) * w + (x + dx)] = true;
                }
            }
            rects.push((x, y, rw, rh));
        }
    }
    rects
}

#[derive(Clone, Debug)]
pub struct Tile {
    pub temperature: f32,          // °C
    pub oxygen: f32,               // mg/L dissolved O₂
    pub pressure: f32,             // Pa (hydrostatic + dynamic)
    pub depth: f32,                // m
    pub nutrients: f32,            // arbitrary food energy [0, 1]
    pub terrain_flags: u16,
    pub heat_source: f32,          // °C/s added (vents, sunlight)
    pub nutrient_regen: f32,       // nutrients/s regeneration rate
    pub kind: TileKind,            // material type (collision + rendering)
    pub vertical_velocity: f32,    // m/s, positive = upward (convection)
    pub dynamic_pressure: f32,     // Pa, deviation from hydrostatic
    /// Biome this tile belongs to (set by `biomes::generate_world_biomes`).
    pub biome: crate::biomes::Biome,
}

impl Tile {
    fn default_water(depth: f32) -> Self {
        Self {
            temperature: 4.0,
            oxygen: do_saturation(4.0) * 0.7,
            pressure: P_ATM + RHO_WATER * G * depth,
            depth,
            nutrients: 0.0,
            terrain_flags: 0,
            heat_source: 0.0,
            nutrient_regen: 0.0,
            kind: TileKind::Water,
            vertical_velocity: 0.0,
            dynamic_pressure: 0.0,
            biome: crate::biomes::Biome::OpenOcean,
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
    /// Y is flipped so y=0 (surface) maps to the top of the screen.
    pub fn world_to_tile(&self, pos: Vec2, world_width: f32, world_height: f32) -> (usize, usize) {
        let half_w = world_width / 2.0;
        let half_h = world_height / 2.0;
        let tx = ((pos.x + half_w) / world_width * self.width as f32)
            .clamp(0.0, self.width as f32 - 1.0) as usize;
        let ty = ((half_h - pos.y) / world_height * self.height as f32)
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

    /// Generate small dirt clumps in the bottom quarter of the map.
    pub fn generate_dirt_clumps(&mut self, rng: &mut StdRng) {
        let w = self.width;
        let h = self.height;
        let bottom_start = 3 * h / 4; // Bottom quarter
        let num_clumps = 15;
        let clump_radius: i32 = 3;

        for _ in 0..num_clumps {
            let cx = rng.random_range(clump_radius as usize..w - clump_radius as usize);
            let cy = rng.random_range(bottom_start.saturating_sub(clump_radius as usize)..h - clump_radius as usize);

            for dy in -clump_radius..=clump_radius {
                for dx in -clump_radius..=clump_radius {
                    let x = cx as i32 + dx;
                    let y = cy as i32 + dy;
                    if x >= 0 && x < w as i32 && y >= 0 && y < h as i32 {
                        let dist = ((dx * dx + dy * dy) as f32).sqrt();
                        if dist <= clump_radius as f32 {
                            let tile = self.tile_mut(x as usize, y as usize);
                            if tile.kind == TileKind::Water {
                                tile.kind = TileKind::Dirt;
                                tile.terrain_flags |= flags::OBSTACLE;
                                tile.nutrients = 0.0;
                                tile.nutrient_regen = 0.0;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Generate small nutrient-emitting clusters (3-4 tiles each) that also emit heat.
    pub fn generate_nutrient_clumps(&mut self, rng: &mut StdRng) {
        let w = self.width;
        let h = self.height;
        let num_clusters = 18;

        for _ in 0..num_clusters {
            let cluster_size = rng.random_range(3..=4);
            // Pick a random water tile as seed.
            let mut seed_x = rng.random_range(1..w - 1);
            let mut seed_y = rng.random_range(1..h - 1);
            while self.tile(seed_x, seed_y).kind != TileKind::Water {
                seed_x = rng.random_range(1..w - 1);
                seed_y = rng.random_range(1..h - 1);
            }

            let mut placed: Vec<(usize, usize)> = vec![(seed_x, seed_y)];
            let mut frontier: Vec<(usize, usize)> = vec![(seed_x, seed_y)];

            while placed.len() < cluster_size && !frontier.is_empty() {
                let idx = rng.random_range(0..frontier.len());
                let (cx, cy) = frontier[idx];
                let dirs = [(0, 1), (0, -1), (1, 0), (-1, 0)];
                let dir = dirs[rng.random_range(0..dirs.len())];
                let nx = (cx as i32 + dir.0) as usize;
                let ny = (cy as i32 + dir.1) as usize;
                if nx < w && ny < h && self.tile(nx, ny).kind == TileKind::Water && !placed.contains(&(nx, ny)) {
                    placed.push((nx, ny));
                    frontier.push((nx, ny));
                }
                // Occasionally remove the explored frontier tile to avoid infinite loops.
                if rng.random_range(0..3) == 0 {
                    frontier.remove(idx);
                }
            }

            for (x, y) in placed.iter() {
                let tile = self.tile_mut(*x, *y);
                tile.nutrient_regen = 0.005;
                tile.heat_source = 0.02; // Warm nutrient blocks
            }
        }
    }

    /// Detect plant zones: water tiles with 2 consecutive water tiles in a direction and adjacent dirt.
    pub fn detect_plant_zones(&mut self) {
        let w = self.width;
        let h = self.height;

        for y in 0..h {
            for x in 0..w {
                let tile = self.tile(x, y);
                if tile.kind != TileKind::Water {
                    continue;
                }

                // Check if adjacent to dirt.
                let has_adjacent_dirt = self.check_adjacent_dirt(x, y);

                if !has_adjacent_dirt {
                    continue;
                }

                // Check for 2 consecutive water tiles in any direction.
                let has_water_path = self.check_water_path(x, y);

                if has_water_path {
                    let tile = self.tile_mut(x, y);
                    tile.terrain_flags |= flags::PLANT_ZONE;
                }
            }
        }
    }

    fn check_adjacent_dirt(&self, x: usize, y: usize) -> bool {
        let w = self.width;
        let h = self.height;
        let dirs = [(0, 1), (0, -1), (1, 0), (-1, 0)];

        for (dx, dy) in dirs.iter() {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx >= 0 && nx < w as i32 && ny >= 0 && ny < h as i32 {
                if self.tile(nx as usize, ny as usize).kind == TileKind::Dirt {
                    return true;
                }
            }
        }
        false
    }

    fn check_water_path(&self, x: usize, y: usize) -> bool {
        let w = self.width;
        let h = self.height;
        let dirs = [(0, 1), (0, -1), (1, 0), (-1, 0)];

        for (dx, dy) in dirs.iter() {
            // Check first tile in direction.
            let nx1 = x as i32 + dx;
            let ny1 = y as i32 + dy;
            if nx1 < 0 || nx1 >= w as i32 || ny1 < 0 || ny1 >= h as i32 {
                continue;
            }
            if self.tile(nx1 as usize, ny1 as usize).kind != TileKind::Water {
                continue;
            }

            // Check second tile in direction.
            let nx2 = x as i32 + 2 * dx;
            let ny2 = y as i32 + 2 * dy;
            if nx2 < 0 || nx2 >= w as i32 || ny2 < 0 || ny2 >= h as i32 {
                continue;
            }
            if self.tile(nx2 as usize, ny2 as usize).kind == TileKind::Water {
                return true;
            }
        }
        false
    }

    /// Detect stalactite zones: water tiles with 2-4 consecutive stone tiles directly above.
    pub fn detect_stalactite_zones(&mut self) {
        let w = self.width;
        let h = self.height;

        for y in 1..h {
            for x in 0..w {
                let tile = self.tile(x, y);
                if tile.kind != TileKind::Water {
                    continue;
                }

                // Count consecutive stone tiles directly above.
                let mut stone_above = 0usize;
                for dy in 1..=4 {
                    if y < dy {
                        break;
                    }
                    let above = self.tile(x, y - dy);
                    if above.kind == TileKind::Stone {
                        stone_above += 1;
                    } else {
                        break;
                    }
                }

                if stone_above >= 2 {
                    let tile = self.tile_mut(x, y);
                    tile.terrain_flags |= flags::STALACTITE_ZONE;
                }
            }
        }
    }

    /// Detect algae zones: water tiles in the bottom third of the map.
    pub fn detect_algae_zones(&mut self) {
        let w = self.width;
        let h = self.height;
        let bottom_third = (h / 3).max(2);

        for y in 1..bottom_third {
            for x in 0..w {
                if self.tile(x, y).kind == TileKind::Water {
                    let tile = self.tile_mut(x, y);
                    tile.terrain_flags |= flags::ALGAE_ZONE;
                }
            }
        }
    }

    /// Step all tile physics by `dt` seconds.
    /// Includes diffusion, convection (buoyancy-driven vertical flow), and advection.
    /// Parallelized with rayon for multi-core tile processing.
    pub fn physics_step(&mut self, dt: f32) {
        use rayon::prelude::*;

        self.next.clone_from_slice(&self.tiles);

        let w = self.width;
        let h = self.height;
        let dx2 = DX * DX;
        let inv_dx = 1.0 / DX;

        // Parallelize over rows. Each row writes to disjoint indices in self.next,
        // and reads from the immutable self.tiles, so this is safe.
        let tiles = &self.tiles;
        // SAFETY: Cast pointer to usize so it is Send-safe, then cast back inside each thread.
        // Each thread only writes to indices in its assigned row (disjoint ranges).
        let next_ptr: usize = self.next.as_mut_ptr() as usize;

        (0..h).into_par_iter().for_each(|y| {
            let next = next_ptr as *mut Tile;
            for x in 0..w {
                let i = y * w + x;

                if tiles[i].terrain_flags & flags::OBSTACLE != 0 {
                    continue;
                }

                // Gather neighbor values (clamp boundary = reflective)
                let t_n = |nx: i32, ny: i32| -> (f32, f32, f32, f32) {
                    let cx = nx.clamp(0, w as i32 - 1) as usize;
                    let cy = ny.clamp(0, h as i32 - 1) as usize;
                    let j = cy * w + cx;
                    (tiles[j].temperature, tiles[j].oxygen, tiles[j].nutrients, tiles[j].vertical_velocity)
                };

                let tt = tiles[i].temperature;
                let to = tiles[i].oxygen;
                let tn = tiles[i].nutrients;
                let tw = tiles[i].vertical_velocity;

                let (tl, ol, nl, _wl) = t_n(x as i32 - 1, y as i32);
                let (tr, or_, nr, _wr) = t_n(x as i32 + 1, y as i32);
                let (td, od, nd, _wd) = t_n(x as i32, y as i32 - 1);
                let (tu, ou, nu, _wu) = t_n(x as i32, y as i32 + 1);

                let lap_t = (tl + tr + td + tu - 4.0 * tt) / dx2;
                let lap_o = (ol + or_ + od + ou - 4.0 * to) / dx2;
                let lap_n = (nl + nr + nd + nu - 4.0 * tn) / dx2;

                // ---- Convection: buoyancy drives vertical velocity ----
                let t_below = tu;
                let buoyancy = G * ALPHA_THERMAL * (tt - t_below);
                let new_w = tw + dt * (buoyancy - CONVECT_DAMPING * tw);
                let new_w = new_w.clamp(-2.0, 2.0);

                // ---- Advection: vertical flow carries scalar fields ----
                let adv_t = if new_w > 0.0 {
                    new_w * (tu - tt) * inv_dx
                } else {
                    new_w * (tt - td) * inv_dx
                };
                let adv_o = if new_w > 0.0 {
                    new_w * (ou - to) * inv_dx
                } else {
                    new_w * (to - od) * inv_dx
                };
                let adv_n = if new_w > 0.0 {
                    new_w * (nu - tn) * inv_dx
                } else {
                    new_w * (tn - nd) * inv_dx
                };

                let mut new_temp = tt + dt * (D_TEMP * lap_t + tiles[i].heat_source - adv_t);
                let sat = do_saturation(new_temp).max(0.001);
                let new_o2 = (to + dt * (D_O2 * lap_o - adv_o)).clamp(0.0, sat * 1.2);
                new_temp = new_temp.clamp(-2.0, 80.0);

                // Reaeration at surface tiles
                let sat = do_saturation(new_temp).max(0.001);
                let reaeration = if tiles[i].terrain_flags & flags::SURFACE != 0 {
                    GAS_TRANSFER_K * (sat - to)
                } else {
                    0.0
                };
                let new_o2 = (new_o2 + dt * reaeration).clamp(0.0, sat * 1.2);

                let new_nutrients = (tn + dt * (D_NUTRIENTS * lap_n + tiles[i].nutrient_regen - adv_n))
                    .clamp(0.0, 1.0);

                // ---- Dynamic pressure ----
                let rho_local = RHO_WATER * (1.0 - ALPHA_THERMAL * (tt - 4.0));
                let p_hydro = P_ATM + rho_local * G * tiles[i].depth;
                let p_dyn = -RHO_WATER * G * new_w * 0.1;

                // SAFETY: Each thread writes to disjoint indices in its row.
                unsafe {
                    let n = next.add(i);
                    (*n).temperature = new_temp;
                    (*n).oxygen = new_o2;
                    (*n).nutrients = new_nutrients;
                    (*n).vertical_velocity = new_w;
                    (*n).pressure = p_hydro + p_dyn;
                    (*n).dynamic_pressure = p_dyn;
                }
            }
        });

        std::mem::swap(&mut self.tiles, &mut self.next);
    }

    /// Set a base temperature gradient: cold at top, hot at bottom.
    pub fn set_temperature_gradient(&mut self, top_temp: f32, bottom_temp: f32) {
        let h = self.height;
        for y in 0..h {
            let frac = y as f32 / (h.saturating_sub(1).max(1) as f32);
            let temp = top_temp + frac * (bottom_temp - top_temp);
            let w = self.width;
            for x in 0..w {
                let tile = self.tile_mut(x, y);
                if tile.kind != TileKind::Stone {
                    tile.temperature = temp;
                }
            }
        }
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
            .add_systems(FixedUpdate, step_world_physics.run_if(sim_active))
            .add_systems(Update, (shimmer_water_tiles, update_zone_overlays).run_if(in_state(AppState::InGame)));
    }
}

pub fn init_world(
    mut commands: Commands,
    settings: Res<Settings>,
    asset_server: Res<AssetServer>,
) {
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let mut grid = WorldGrid::new(w, h);

    // ── Multi-biome generation: assigns biomes (Voronoi-style),
    // applies ambient (fluid + temperature + oxygen), scatters
    // biome-specific solids, places features (vents, magma pockets,
    // nutrient seeps), and marks BIOME_PLANT_ZONE flags. ──
    let mut biome_rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0xB10E_5EED);
    crate::biomes::generate_world_biomes(&mut grid, &mut biome_rng, settings.simulation.seed);

    // Hard stone border around the map for confinement (overlays biomes at edges).
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0x5701_4E20);
    grid.generate_stone_border(&mut rng);

    // Legacy zone flags for debug overlays and the existing kelp/stalactite/algae logic.
    grid.detect_plant_zones();
    grid.detect_stalactite_zones();
    grid.detect_algae_zones();

    // Render the tile map as background sprites (z = 0, below creatures).
    // Y is flipped so y=0 (surface) renders at the top of the screen.
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    // 1. Fluid tiles: shimmering colored sprites with biome-tinted color.
    for y in 0..h {
        for x in 0..w {
            let t = grid.tile(x, y);
            if !t.kind.is_fluid() || t.kind == TileKind::Air {
                continue;
            }
            let base_color = match t.kind {
                TileKind::Water => t.biome.water_tint(),
                _ => t.kind.color(),
            };
            let animated = matches!(
                t.kind,
                TileKind::Water | TileKind::BrineWater | TileKind::PollutedWater
            );
            let wx = (x as f32 + 0.5) * tile_w - half_w;
            let wy = half_h - (y as f32 + 0.5) * tile_h;
            commands.spawn((
                Sprite {
                    color: base_color,
                    custom_size: Some(Vec2::new(tile_w, tile_h)),
                    ..default()
                },
                Transform::from_xyz(wx, wy, 0.0),
                WaterTile { base_color, animated },
                DespawnOnExit(AppState::InGame),
            ));
        }
    }

    // 2. Solid tiles: stone/dirt use textures; new solids use solid colors.
    let stone_tex = asset_server.load("tiles/stone.png");
    let dirt_tex = asset_server.load("tiles/dirt.png");

    for y in 0..h {
        for x in 0..w {
            let kind = grid.tile(x, y).kind;
            if !kind.is_solid() {
                continue;
            }
            let wx = (x as f32 + 0.5) * tile_w - half_w;
            let wy = half_h - (y as f32 + 0.5) * tile_h;
            match kind {
                TileKind::Stone => {
                    commands.spawn((
                        Sprite {
                            image: stone_tex.clone(),
                            custom_size: Some(Vec2::new(tile_w, tile_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx, wy, 0.01),
                        DespawnOnExit(AppState::InGame),
                    ));
                }
                TileKind::Dirt => {
                    commands.spawn((
                        Sprite {
                            image: dirt_tex.clone(),
                            custom_size: Some(Vec2::new(tile_w, tile_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx, wy, 0.01),
                        DespawnOnExit(AppState::InGame),
                    ));
                }
                _ => {
                    commands.spawn((
                        Sprite {
                            color: kind.color(),
                            custom_size: Some(Vec2::new(tile_w, tile_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx, wy, 0.01),
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
        }
    }

    // Edge overlays: at every boundary where a solid tile touches a
    // different material, spawn a small semi-transparent sprite to
    // soften / jag the transition.
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0x8E11_FADE);
    for y in 0..h {
        for x in 0..w {
            let kind = grid.tile(x, y).kind;
            if !kind.is_solid() {
                continue;
            }
            let wx = (x as f32 + 0.5) * tile_w - half_w;
            let wy = half_h - (y as f32 + 0.5) * tile_h;

            // Check right and bottom neighbors only (to avoid double-drawing edges).
            for (dx, dy) in [(1i32, 0i32), (0, 1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || nx >= w as i32 || ny < 0 || ny >= h as i32 {
                    continue;
                }
                let nx = nx as usize;
                let ny = ny as usize;
                let nkind = grid.tile(nx, ny).kind;
                if nkind == kind {
                    continue; // same material – seamless, nothing to do
                }

                // Determine the neighbor's colour for the blend overlay.
                let blend_color = if nkind.is_solid() {
                    nkind.color().to_linear() * 0.35 // partial blend between solids
                } else {
                    // solid → fluid/air: stronger darkening for a natural crust
                    kind.color().to_linear() * 0.55
                };

                let ex = wx + dx as f32 * tile_w * 0.5;
                let ey = wy - dy as f32 * tile_h * 0.5;
                let jitter_x = (rng.random::<f32>() - 0.5) * tile_w * 0.35;
                let jitter_y = (rng.random::<f32>() - 0.5) * tile_h * 0.35;
                let edge_w = if dx != 0 {
                    tile_w * 0.35
                } else {
                    tile_w * 0.55
                };
                let edge_h = if dy != 0 {
                    tile_h * 0.35
                } else {
                    tile_h * 0.55
                };

                commands.spawn((
                    Sprite {
                        color: Color::from(blend_color).with_alpha(0.45),
                        custom_size: Some(Vec2::new(edge_w, edge_h)),
                        ..default()
                    },
                    Transform::from_xyz(ex + jitter_x, ey + jitter_y, 0.02),
                    DespawnOnExit(AppState::InGame),
                ));
            }
        }
    }

    commands.insert_resource(grid);
}

/// Marker for fluid tile sprites (for shimmer animation).
#[derive(Component)]
struct WaterTile {
    /// Base color (biome-tinted for Water; intrinsic for BrineWater/PollutedWater).
    base_color: Color,
    /// Whether the tile should shimmer (true for water-like fluids, false for Magma/Air).
    animated: bool,
}

/// Marker for zone overlay sprites.
#[derive(Component)]
struct ZoneOverlay;

fn update_zone_overlays(
    debug_zones: Res<DebugZones>,
    grid: Res<WorldGrid>,
    settings: Res<Settings>,
    mut commands: Commands,
    existing_overlays: Query<Entity, With<ZoneOverlay>>,
) {
    for entity in existing_overlays.iter() {
        commands.entity(entity).despawn();
    }

    let w = grid.width;
    let h = grid.height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    if debug_zones.show_plant_zones {
        for y in 0..h {
            for x in 0..w {
                let tile = grid.tile(x, y);
                let wx = (x as f32 + 0.5) * tile_w - half_w;
                let wy = half_h - (y as f32 + 0.5) * tile_h;
                if tile.terrain_flags & flags::PLANT_ZONE != 0 {
                    commands.spawn((
                        Sprite {
                            color: Color::srgba(0.4, 0.9, 0.55, 0.4),
                            custom_size: Some(Vec2::new(tile_w, tile_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx, wy, 0.1),
                        ZoneOverlay,
                        DespawnOnExit(AppState::InGame),
                    ));
                }
                if tile.terrain_flags & flags::STALACTITE_ZONE != 0 {
                    commands.spawn((
                        Sprite {
                            color: Color::srgba(0.7, 0.4, 0.9, 0.5),
                            custom_size: Some(Vec2::new(tile_w, tile_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx, wy, 0.11),
                        ZoneOverlay,
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
        }
    }

    if debug_zones.show_nutrients {
        for y in 0..h {
            for x in 0..w {
                let tile = grid.tile(x, y);
                if tile.nutrients > 0.001 {
                    let wx = (x as f32 + 0.5) * tile_w - half_w;
                    let wy = half_h - (y as f32 + 0.5) * tile_h;
                    let intensity = tile.nutrients.sqrt();
                    commands.spawn((
                        Sprite {
                            color: Color::srgba(1.0, 0.6, 0.0, intensity * 0.6),
                            custom_size: Some(Vec2::new(tile_w, tile_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx, wy, 0.15),
                        ZoneOverlay,
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
        }
    }

    if debug_zones.show_temperature {
        for y in 0..h {
            for x in 0..w {
                let tile = grid.tile(x, y);
                if (tile.terrain_flags & flags::OBSTACLE) == 0 && !tile.kind.is_solid() {
                    let wx = (x as f32 + 0.5) * tile_w - half_w;
                    let wy = half_h - (y as f32 + 0.5) * tile_h;
                    // Map -2..30°C to blue..red.
                    let t = tile.temperature.clamp(-2.0, 30.0);
                    let norm = (t + 2.0) / 32.0;
                    let r = (norm * 2.0).min(1.0);
                    let b = ((1.0 - norm) * 2.0).min(1.0);
                    let g = if norm < 0.5 { norm * 2.0 } else { (1.0 - norm) * 2.0 };
                    commands.spawn((
                        Sprite {
                            color: Color::srgba(r, g, b, 0.5),
                            custom_size: Some(Vec2::new(tile_w, tile_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx, wy, 0.12),
                        ZoneOverlay,
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
        }
    }
}

fn shimmer_water_tiles(
    time: Res<Time>,
    mut query: Query<(&mut Sprite, &Transform, &WaterTile)>,
) {
    let t = time.elapsed_secs();
    for (mut sprite, transform, water) in query.iter_mut() {
        if !water.animated {
            continue;
        }
        // Per-tile phase offset so shimmer ripples across the map.
        let phase = transform.translation.x * 0.3 + transform.translation.y * 0.3;
        let shimmer = 1.0 + 0.06 * (t * 2.5 + phase).sin();
        let lin = water.base_color.to_linear();
        sprite.color = Color::linear_rgb(
            (lin.red * shimmer).clamp(0.0, 1.0),
            (lin.green * shimmer).clamp(0.0, 1.0),
            (lin.blue * shimmer).clamp(0.0, 1.0),
        );
    }
}

fn step_world_physics(
    mut grid: ResMut<WorldGrid>,
    time: Res<Time>,
    sim_speed: Res<SimSpeed>,
) {
    grid.physics_step(time.delta_secs() * sim_speed.0);
}
