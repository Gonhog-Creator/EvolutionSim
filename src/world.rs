use bevy::ecs::schedule::common_conditions::resource_changed;
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::config::Settings;
use crate::state::{AppState, DebugZones, TestScenarioMode, sim_active};

/// Maximum thickness (in tiles) of the random stone border.
const MAX_BORDER_THICKNESS: usize = 5;
/// Maximum difference in thickness between adjacent border cells (smoothness).
const BORDER_SMOOTHNESS: usize = 1;
/// Number of air rows at the top of the map (above the water surface).
pub const AIR_ROWS: usize = 10;

// ============================================================================
// LIGHT SYSTEM
// ============================================================================

/// Number of discrete spectral bands (300 nm – 1100 nm, 100 nm each).
pub const N_SPECTRAL_BANDS: usize = 8;

/// Minimum wavelength (nm) represented by band 0.
pub const SPECTRUM_MIN_NM: f32 = 300.0;

/// Maximum wavelength (nm) represented by the last band.
pub const SPECTRUM_MAX_NM: f32 = 1100.0;

/// Light intensity per wavelength band. Expandable for day/night/shadows.
#[derive(Clone, Copy, Debug, Default)]
pub struct LightSpectrum {
    pub bands: [f32; N_SPECTRAL_BANDS],
}

impl LightSpectrum {
    /// Full-spectrum light at a given intensity (used for development/testing).
    #[allow(dead_code)]
    pub fn full(intensity: f32) -> Self {
        Self {
            bands: [intensity; N_SPECTRAL_BANDS],
        }
    }

    /// Start wavelength (nm) for a band (band N maps to SPECTRUM_MAX_NM).
    pub fn band_start_nm(band: usize) -> f32 {
        SPECTRUM_MIN_NM
            + (band as f32) * (SPECTRUM_MAX_NM - SPECTRUM_MIN_NM) / N_SPECTRAL_BANDS as f32
    }

    /// Center wavelength (nm) for a band.
    pub fn band_center_nm(band: usize) -> f32 {
        SPECTRUM_MIN_NM
            + (band as f32 + 0.5) * (SPECTRUM_MAX_NM - SPECTRUM_MIN_NM) / N_SPECTRAL_BANDS as f32
    }
}

/// Light arriving at a single tile.
#[derive(Clone, Copy, Debug, Default)]
pub struct LightLevel {
    pub spectrum: LightSpectrum,
}

/// Fixed real-world spectral band ranges: UV, visible, and near-IR.
#[derive(Resource, Clone, Debug)]
pub struct SpectralConfig {
    pub uv_end: usize,      // 1 -> 400 nm
    pub visible_end: usize, // 5 -> 700 nm
}

impl Default for SpectralConfig {
    fn default() -> Self {
        Self {
            uv_end: 1,
            visible_end: 5,
        }
    }
}

impl SpectralConfig {
    /// Label for a single band index.
    pub fn label_band(&self, band: usize) -> &'static str {
        if band < self.uv_end {
            "UV"
        } else if band < self.visible_end {
            "visible"
        } else {
            "IR"
        }
    }
}

/// Per-tile light grid. Mirrors WorldGrid dimensions and indexing.
#[derive(Resource, Clone, Debug)]
pub struct LightGrid {
    pub width: usize,
    pub levels: Vec<LightLevel>,
}

impl LightGrid {
    pub fn new(width: usize, height: usize) -> Self {
        let mut levels = Vec::with_capacity(width * height);
        levels.resize(width * height, LightLevel::default());
        Self { width, levels }
    }

    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    pub fn light(&self, x: usize, y: usize) -> &LightLevel {
        &self.levels[self.idx(x, y)]
    }
}

/// Physical constants
pub const P_ATM: f32 = 101_325.0; // Pa
pub const RHO_WATER: f32 = 1025.0; // kg/m³
pub const G: f32 = 9.806_65; // m/s²
pub(crate) const ALPHA_THERMAL: f32 = 2.1e-4; // 1/°C thermal expansion coefficient for water

/// Physics tuning constants — match spec defaults
const D_TEMP: f32 = 0.5; // m²/s thermal diffusivity (boosted for gameplay so hot/cold tiles equalize visibly)
const D_O2: f32 = 1.5e-5; // m²/s oxygen diffusivity
const D_CO2: f32 = 1.9e-5; // m²/s CO2 diffusivity (slightly higher than O2)
pub(crate) const D_NUTRIENTS: f32 = 0.01; // m²/s nutrient diffusivity (boosted for gameplay)
const D_H2S: f32 = 1.0e-5; // m²/s hydrogen sulfide diffusivity
const D_H2: f32 = 3.0e-5; // m²/s hydrogen, about three times as fast as the sulfide
const D_CH4: f32 = 1.2e-5; // m²/s methane diffusivity
pub(crate) const DX: f32 = 1.0; // tile size in metres
const GAS_TRANSFER_K: f32 = 0.01; // surface reaeration rate
pub(crate) const CONVECT_DAMPING: f32 = 0.5; // 1/s vertical velocity damping

/// Tile terrain flags
pub mod flags {
    pub const VENT: u16 = 1 << 0;
    pub const OBSTACLE: u16 = 1 << 1;
    pub const PLANT_ZONE: u16 = 1 << 3;
    pub const STALACTITE_ZONE: u16 = 1 << 4;
    /// Biome-specific plant slot (filled in `mark_biome_plant_zones`).
    pub const BIOME_PLANT_ZONE: u16 = 1 << 5;
    /// Hot vent (hydrothermal): bigger heat source than VENT.
    pub const HOT_VENT: u16 = 1 << 7;
    /// Cold vent (frozen sea): negative heat source.
    pub const COLD_VENT: u16 = 1 << 8;
}

/// Material type of a tile. Solid kinds block movement; fluid kinds are passable.
///
/// Solids: Stone, Dirt, Sand, Coral, Ice, Basalt, Slime, Salt, Glowstone.
/// Fluids: Air, Water, Magma, PollutedWater, BrineWater.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// Dark stone-like thermal barrier between biomes.
    Insulation,
    /// Debug tile that continuously adds heat to its surroundings.
    HeatSource,
    /// Debug tile that continuously removes heat from its surroundings.
    HeatSink,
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
                | TileKind::Insulation
                | TileKind::HeatSource
                | TileKind::HeatSink
        )
    }

    /// Whether this kind is a fluid (Water, Magma, PollutedWater, BrineWater, Air).
    pub fn is_fluid(self) -> bool {
        matches!(
            self,
            TileKind::Air
                | TileKind::Water
                | TileKind::Magma
                | TileKind::PollutedWater
                | TileKind::BrineWater
        )
    }

    /// Whether this kind is a water-column fluid (Water, PollutedWater, BrineWater).
    /// Microbes and nutrients only exist in these tiles; air and magma are excluded.
    pub fn is_water(self) -> bool {
        matches!(
            self,
            TileKind::Water | TileKind::PollutedWater | TileKind::BrineWater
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
            TileKind::Insulation => Color::srgb(0.22, 0.20, 0.18),
            TileKind::HeatSource => Color::srgb(0.95, 0.25, 0.05),
            TileKind::HeatSink => Color::srgb(0.05, 0.45, 0.85),
        }
    }

    /// Intrinsic thermal source strength for this kind (degrees C per second).
    pub fn heat_source_value(self) -> f32 {
        match self {
            TileKind::HeatSource => 2.0,
            TileKind::HeatSink => -2.0,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tile {
    pub temperature: f32, // °C
    pub oxygen: f32,      // mg/L dissolved O₂
    pub co2: f32,         // mg/L dissolved CO₂
    pub h2s: f32,         // mg/L dissolved hydrogen sulfide (chemosynthesis)
    pub ch4: f32,         // mg/L dissolved methane (chemosynthesis)
    /// mg/L dissolved hydrogen. Only a young ocean has any.
    #[serde(default)]
    pub h2: f32,
    pub pressure: f32,  // Pa (hydrostatic + dynamic)
    pub depth: f32,     // m
    pub nutrients: f32, // arbitrary food energy [0, 1]
    pub terrain_flags: u16,
    pub heat_source: f32,       // °C/s added (vents, sunlight)
    pub nutrient_regen: f32,    // nutrients/s regeneration rate
    pub kind: TileKind,         // material type (collision + rendering)
    pub vertical_velocity: f32, // m/s, positive = upward (convection)
    pub dynamic_pressure: f32,  // Pa, deviation from hydrostatic
    /// Biome this tile belongs to (set by `biomes::generate_world_biomes`).
    pub biome: crate::biomes::Biome,
}

impl Tile {
    fn default_air() -> Self {
        Self {
            temperature: 20.0,
            oxygen: 0.0,
            co2: 0.0,
            h2s: 0.0,
            ch4: 0.0,
            h2: 0.0,
            pressure: P_ATM,
            depth: 0.0,
            nutrients: 0.0,
            terrain_flags: 0,
            heat_source: 0.0,
            nutrient_regen: 0.0,
            kind: TileKind::Air,
            vertical_velocity: 0.0,
            dynamic_pressure: 0.0,
            biome: crate::biomes::Biome::OpenOcean,
        }
    }

    pub(crate) fn default_water(depth: f32) -> Self {
        Self {
            temperature: 4.0,
            oxygen: do_saturation(4.0) * 0.7,
            co2: 0.5, // Baseline CO2 in mg/L
            h2s: 0.0, // Baseline H2S in mg/L (vents will increase this)
            ch4: 0.0, // Baseline CH4 in mg/L (cold seeps will increase this)
            h2: 0.0,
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

/// Hydrogen in one tile after it spreads and drifts for `dt` seconds. Kept apart
/// so that only a young ocean pays for it.
fn hydrogen(
    tiles: &[Tile],
    (w, h): (usize, usize),
    (x, y): (usize, usize),
    dt: f32,
    flow: Option<&crate::currents::Currents>,
    rise: f32,
) -> f32 {
    let i = y * w + x;
    let here = tiles[i].h2;
    if !tiles[i].kind.is_water() {
        return 0.0;
    }
    // Nothing crosses into rock or air here. `YoungOcean` lets gas out on top.
    let near = |inside: bool, j: usize| {
        if inside && tiles[j].kind.is_water() {
            tiles[j].h2
        } else {
            here
        }
    };
    let above = near(y > 0, i.wrapping_sub(w));
    let below = near(y + 1 < h, i + w);
    let sides = near(x > 0, i.wrapping_sub(1)) + near(x + 1 < w, i + 1);
    let spread = D_H2 * (sides + above + below - 4.0 * here) / (DX * DX);
    let drift = if let Some(flow) = flow {
        let (speed, from) = flow.sources(x, y);
        let brought = speed.iter().zip(from).map(|(v, j)| v * tiles[j].h2);
        brought.sum::<f32>()
    } else if rise > 0.0 {
        -rise * (below - here) / DX
    } else {
        -rise * (here - above) / DX
    };
    (here + dt * (spread + drift)).max(0.0)
}

/// Dissolved O₂ saturation (mg/L) as function of temperature °C.
/// Polynomial from spec section 5.4.
pub fn do_saturation(t: f32) -> f32 {
    14.652 - 0.41022 * t + 0.007991 * t * t - 7.7774e-5 * t * t * t
}

#[derive(Resource, Clone)]
pub struct WorldGrid {
    pub width: usize,
    pub height: usize,
    tiles: Vec<Tile>,
    /// Double-buffer for diffusion steps.
    next: Vec<Tile>,
    /// Steps from each tile to the nearest rock, for `terrain::Rock`.
    pub(crate) rock_rings: std::sync::OnceLock<Vec<u8>>,
    /// Chemistry of an ocean that began without oxygen. Absent in all others.
    pub young: Option<crate::young_ocean::YoungOcean>,
    /// Life too small to draw, where the rules of the ocean have any.
    pub plankton: Option<crate::plankton::Plankton>,
}

impl WorldGrid {
    pub fn new(width: usize, height: usize) -> Self {
        let n = width * height;
        let tiles: Vec<Tile> = (0..n)
            .map(|i| {
                let row = i / width;
                if row < AIR_ROWS {
                    Tile::default_air()
                } else {
                    // Depth starts at 0 at the water surface (row AIR_ROWS)
                    // and increases by 0.5 m per row.
                    let depth = (row - AIR_ROWS) as f32 * 0.5;
                    Tile::default_water(depth)
                }
            })
            .collect();
        let next = tiles.clone();
        Self {
            width,
            height,
            tiles,
            next,
            rock_rings: default(),
            young: None,
            plankton: None,
        }
    }

    /// Take the oxygen out of a new ocean. Only life can bring it back.
    pub fn make_young(&mut self) {
        self.young = Some(crate::young_ocean::YoungOcean::begin(&mut self.tiles));
    }

    /// Export tiles for serialization.
    pub fn export_tiles(&self) -> (usize, usize, &[Tile]) {
        (self.width, self.height, &self.tiles)
    }

    /// Reconstruct a WorldGrid from saved tile data.
    pub fn from_tiles(width: usize, height: usize, tiles: Vec<Tile>) -> Self {
        let next = tiles.clone();
        Self {
            width,
            height,
            tiles,
            next,
            rock_rings: default(),
            young: None,
            plankton: None,
        }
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

    /// Plankton together with the water it lives in, in an ocean that has any.
    pub(crate) fn plankton_and_tiles(
        &mut self,
    ) -> Option<(&mut crate::plankton::Plankton, &mut [Tile])> {
        Some((self.plankton.as_mut()?, &mut self.tiles))
    }

    /// Food in the water at a point, blended between the nearest tiles of water.
    /// Rock holds none and says nothing. `None` when there is only rock.
    /// `extra` holds more food for each tile, or is empty. `share` is how much
    /// of the dissolved food the nose cares for.
    pub fn dissolved(
        &self,
        at: Vec2,
        world_width: f32,
        world_height: f32,
        extra: &[f32],
        share: f32,
    ) -> Option<f32> {
        let x = (at.x / world_width + 0.5) * self.width as f32 - 0.5;
        let y = (0.5 - at.y / world_height) * self.height as f32 - 0.5;
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let (mut sum, mut weight) = (0.0, 0.0);
        for (dx, dy, part) in [
            (0.0, 0.0, (1.0 - fx) * (1.0 - fy)),
            (1.0, 0.0, fx * (1.0 - fy)),
            (0.0, 1.0, (1.0 - fx) * fy),
            (1.0, 1.0, fx * fy),
        ] {
            let x = (x.floor() + dx).clamp(0.0, self.width as f32 - 1.0) as usize;
            let y = (y.floor() + dy).clamp(0.0, self.height as f32 - 1.0) as usize;
            let tile = self.tile(x, y);
            if tile.kind.is_water() {
                let more = extra.get(y * self.width + x).copied().unwrap_or(0.0);
                sum += part * (self.edible(x, y) * share + more);
                weight += part;
            }
        }
        (weight > 1e-3).then_some(sum / weight)
    }

    /// Loose edible matter of a tile, where dissolved food is split.
    pub(crate) fn loose_mut(&mut self, x: usize, y: usize) -> Option<&mut f32> {
        let plankton = self.plankton.as_mut().filter(|p| p.splits)?;
        plankton
            .living
            .get_mut(y * self.width + x)
            .map(|v| &mut v[crate::plankton::LOOSE])
    }

    /// Dissolved food in a tile that can be eaten.
    pub fn edible(&self, x: usize, y: usize) -> f32 {
        match self.plankton.as_ref().filter(|p| p.splits) {
            Some(plankton) => plankton.living[y * self.width + x][crate::plankton::LOOSE],
            None => self.tile(x, y).nutrients,
        }
    }

    /// Where dissolved food is split, dead matter worth `energy` becomes loose
    /// edible matter. False where it is not, and nothing happened.
    pub(crate) fn leave_edible(
        &mut self,
        meter: &mut crate::ledger::Meter,
        (x, y): (usize, usize),
        cause: &'static str,
        energy: f32,
    ) -> bool {
        let Some(loose) = self.loose_mut(x, y) else {
            return false;
        };
        let before = *loose;
        *loose += energy.max(0.0) / crate::microbes::NUTRIENT_YIELD;
        meter.change(crate::ledger::Pool::Loose, cause, before, *loose);
        true
    }

    /// Call after changing the kind of a tile while the world runs, so that
    /// `terrain::Rock` measures again.
    pub fn kinds_changed(&mut self) {
        self.rock_rings.take();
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

    /// Whether the tile at a world-space position is impassable for swimming
    /// creatures/microbes (solid tiles OR air tiles — air is too low density
    /// for aquatic organisms to move through).
    pub fn is_blocked_at(&self, pos: Vec2, world_width: f32, world_height: f32) -> bool {
        let (tx, ty) = self.world_to_tile(pos, world_width, world_height);
        let kind = self.tile(tx, ty).kind;
        kind.is_solid() || kind == TileKind::Air
    }

    /// Whether rock is within reach on any of the four sides.
    pub fn touches_rock(&self, pos: Vec2, reach: f32, width: f32, height: f32) -> bool {
        [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
            .into_iter()
            .any(|side| {
                let (x, y) = self.world_to_tile(pos + side * reach, width, height);
                self.tile(x, y).kind.is_solid()
            })
    }

    /// Whether an axis-aligned bounding box overlaps any solid tiles.
    /// Checks the four corners of the box against the tile grid.
    #[allow(dead_code)]
    pub fn is_solid_aabb(
        &self,
        center: Vec2,
        half_w: f32,
        half_h: f32,
        world_width: f32,
        world_height: f32,
    ) -> bool {
        let corners = [
            Vec2::new(center.x - half_w, center.y - half_h),
            Vec2::new(center.x + half_w, center.y - half_h),
            Vec2::new(center.x - half_w, center.y + half_h),
            Vec2::new(center.x + half_w, center.y + half_h),
        ];
        corners
            .iter()
            .any(|corner| self.is_solid_at(*corner, world_width, world_height))
    }

    /// Whether an AABB overlaps any impassable tile (solid or air).
    pub fn is_blocked_aabb(
        &self,
        center: Vec2,
        half_w: f32,
        half_h: f32,
        world_width: f32,
        world_height: f32,
    ) -> bool {
        let corners = [
            Vec2::new(center.x - half_w, center.y - half_h),
            Vec2::new(center.x + half_w, center.y - half_h),
            Vec2::new(center.x - half_w, center.y + half_h),
            Vec2::new(center.x + half_w, center.y + half_h),
        ];
        corners
            .iter()
            .any(|corner| self.is_blocked_at(*corner, world_width, world_height))
    }

    /// Generate a stone border of random per-cell thickness (up to
    /// `MAX_BORDER_THICKNESS`) on the bottom and side edges, with smoothed
    /// transitions (max difference `BORDER_SMOOTHNESS` between adjacent cells).
    /// The top edge is left open because the air rows above already act as a
    /// boundary; placing stone at the water surface would block the surface.
    pub fn generate_stone_border(&mut self, rng: &mut StdRng) {
        let w = self.width;
        let h = self.height;
        let max_t = MAX_BORDER_THICKNESS.min(w.min(h) / 2).max(1);

        // Generate random thicknesses, then smooth.
        // No top border: the water surface must stay open to the air above.
        let mut bottom: Vec<usize> = (0..w).map(|_| rng.random_range(1..max_t + 1)).collect();
        let mut left: Vec<usize> = (0..h).map(|_| rng.random_range(1..max_t + 1)).collect();
        let mut right: Vec<usize> = (0..h).map(|_| rng.random_range(1..max_t + 1)).collect();

        // Smooth each edge by limiting adjacent differences (run multiple passes).
        fn smooth_edge(arr: &mut [usize], max_diff: isize) {
            for _ in 0..8 {
                for i in 1..arr.len() {
                    let diff = (arr[i] as isize - arr[i - 1] as isize).abs();
                    if diff > max_diff {
                        let sign = (arr[i] as isize - arr[i - 1] as isize).signum();
                        arr[i] = (arr[i - 1] as isize + sign * max_diff) as usize;
                    }
                }
                // Reverse pass for symmetry.
                for i in (1..arr.len()).rev() {
                    let diff = (arr[i] as isize - arr[i - 1] as isize).abs();
                    if diff > max_diff {
                        let sign = (arr[i - 1] as isize - arr[i] as isize).signum();
                        arr[i - 1] = (arr[i] as isize + sign * max_diff) as usize;
                    }
                }
            }
        }
        {
            let arr = &mut (&mut bottom);
            smooth_edge(arr, BORDER_SMOOTHNESS as isize);
        }
        for arr in [&mut left, &mut right].iter_mut() {
            smooth_edge(arr, BORDER_SMOOTHNESS as isize);
        }

        for y in 0..h {
            for (x, &bottom_val) in bottom.iter().enumerate().take(w) {
                // Don't overwrite air tiles — they should stay as sky.
                if self.tile(x, y).kind == TileKind::Air {
                    continue;
                }
                let is_border = y >= h - bottom_val || x < left[y] || x >= w - right[y];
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
            if nx >= 0
                && nx < w as i32
                && ny >= 0
                && ny < h as i32
                && self.tile(nx as usize, ny as usize).kind == TileKind::Dirt
            {
                return true;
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

    /// Step all tile physics by `dt` seconds.
    /// Includes diffusion, convection (buoyancy-driven vertical flow), and advection.
    /// Parallelized with rayon for multi-core tile processing.
    pub fn physics_step(&mut self, dt: f32) {
        self.measured_step(dt, &mut crate::ledger::Meter::default(), None, false);
    }

    /// Move the water, and every few ticks what it carries. The flow is worked out
    /// anew only every sixth tick, so carrying in smaller steps gains nothing.
    fn circulate(
        &mut self,
        dt: f32,
        meter: &mut crate::ledger::Meter,
        flow: &mut crate::currents::Currents,
        sealed: bool,
    ) {
        flow.step(self, dt);
        if let Some(ticks) = flow.carries() {
            self.measured_step(dt * ticks as f32, meter, Some(flow), sealed);
        }
    }

    /// The water alone, before an ocean opens. `real` is the energy budget.
    pub(crate) fn settle_step(
        &mut self,
        dt: f32,
        flow: &mut crate::currents::Currents,
        real: bool,
    ) {
        let mut meter = crate::ledger::Meter::default();
        if flow.enabled {
            self.circulate(dt, &mut meter, flow, real);
        } else {
            self.measured_step(dt, &mut meter, None, real);
        }
    }

    /// `physics_step` with water that circulates.
    #[cfg(test)]
    pub(crate) fn flowing_step(&mut self, dt: f32, flow: &mut crate::currents::Currents) {
        self.circulate(dt, &mut crate::ledger::Meter::default(), flow, false);
    }

    /// The same with a real energy budget, where vent gases break down.
    #[cfg(test)]
    pub(crate) fn burning_step(&mut self, dt: f32, flow: &mut crate::currents::Currents) {
        self.circulate(dt, &mut crate::ledger::Meter::default(), flow, true);
    }

    /// With `flow`, moving water carries heat and chemicals. Without it, a warm
    /// tile only exchanges with the tiles directly above and below.
    ///
    /// `sealed` keeps whatever is dissolved in the water out of rock and air.
    /// Older worlds let it diffuse into rock, which holds none and so absorbed
    /// about half of all nutrients. Gas still crosses the open surface below.
    fn measured_step(
        &mut self,
        dt: f32,
        meter: &mut crate::ledger::Meter,
        flow: Option<&crate::currents::Currents>,
        sealed: bool,
    ) {
        use rayon::prelude::*;

        let w = self.width;
        let h = self.height;
        // A young ocean keeps its own account of oxygen, so none may seep away.
        let young = self.young.is_some();
        // Only oceans with a real energy budget let oxygen break down vent
        // gases. A young ocean does so by itself.
        let burning = sealed && !young;
        let sealed = sealed || young;
        let dx2 = DX * DX;
        let inv_dx = 1.0 / DX;
        // The boosted heat diffusion stands in for missing currents. Where water
        // circulates, heat spreads like nutrients and the flow does the rest.
        let d_temp = if flow.is_some() { D_NUTRIENTS } else { D_TEMP };

        // Rows go to threads a few at a time, because a single row is too little
        // work to be worth handing over.
        let tiles = &self.tiles;
        let next = self.next.par_chunks_exact_mut(w).with_min_len(8);

        let rows = meter.enabled().then(|| {
            (0..h)
                .map(|_| std::sync::OnceLock::new())
                .collect::<Vec<_>>()
        });
        next.enumerate().for_each(|(y, next)| {
            let mut water = crate::ledger::Water::default();
            next.clone_from_slice(&tiles[y * w..][..w]);
            for (x, n) in next.iter_mut().enumerate() {
                let i = y * w + x;

                // Heat that comes in through rock and through the open surface.
                let taken = if flow.is_some() {
                    let own = &tiles[i];
                    let from = |j: usize| {
                        crate::heat::crossing(own.kind, tiles[j].kind)
                            * (tiles[j].temperature - own.temperature)
                    };
                    let sides = if x > 0 { from(i - 1) } else { 0.0 }
                        + if x + 1 < w { from(i + 1) } else { 0.0 };
                    let ends = if y > 0 { from(i - w) } else { 0.0 }
                        + if y + 1 < h { from(i + w) } else { 0.0 };
                    sides + ends
                } else {
                    0.0
                };
                if tiles[i].terrain_flags & flags::OBSTACLE != 0 {
                    if flow.is_some() {
                        n.temperature = crate::heat::held(n.kind)
                            .unwrap_or(n.temperature + dt * crate::heat::in_rock(taken));
                    }
                    continue;
                }

                // Gather neighbor values (clamp boundary = reflective)
                let t_n = |nx: i32, ny: i32| -> (f32, f32, f32, f32, f32, f32, f32) {
                    let cx = nx.clamp(0, w as i32 - 1) as usize;
                    let cy = ny.clamp(0, h as i32 - 1) as usize;
                    let j = cy * w + cx;
                    // No difference across the face means nothing crosses it.
                    let held = if sealed && !tiles[j].kind.is_water() {
                        &tiles[i]
                    } else {
                        &tiles[j]
                    };
                    // With currents, heat crosses rock and the surface above.
                    let warmth = if flow.is_some() && !tiles[j].kind.is_water() {
                        &tiles[i]
                    } else {
                        &tiles[j]
                    };
                    (
                        warmth.temperature,
                        held.oxygen,
                        held.co2,
                        held.h2s,
                        held.ch4,
                        held.nutrients,
                        tiles[j].vertical_velocity,
                    )
                };

                let tt = tiles[i].temperature;
                let to = tiles[i].oxygen;
                let tc = tiles[i].co2;
                let th = tiles[i].h2s;
                let tm = tiles[i].ch4;
                let tn = tiles[i].nutrients;
                let tw = tiles[i].vertical_velocity;

                let (tl, ol, cl, hl, ml, nl, _wl) = t_n(x as i32 - 1, y as i32);
                let (tr, or_, cr, hr, mr, nr, _wr) = t_n(x as i32 + 1, y as i32);
                let (td, od, cd, hd, md, nd, _wd) = t_n(x as i32, y as i32 - 1);
                let (tu, ou, cu, hu, mu, nu, _wu) = t_n(x as i32, y as i32 + 1);

                let lap_t = (tl + tr + td + tu - 4.0 * tt) / dx2;
                let lap_o = (ol + or_ + od + ou - 4.0 * to) / dx2;
                let lap_c = (cl + cr + cd + cu - 4.0 * tc) / dx2;
                let lap_h = (hl + hr + hd + hu - 4.0 * th) / dx2;
                let lap_m = (ml + mr + md + mu - 4.0 * tm) / dx2;
                let lap_n = (nl + nr + nd + nu - 4.0 * tn) / dx2;

                // ---- Convection: buoyancy drives vertical velocity ----
                let t_below = tu;
                let buoyancy = G * ALPHA_THERMAL * (tt - t_below);
                let new_w = tw + dt * (buoyancy - CONVECT_DAMPING * tw);
                let mut new_w = new_w.clamp(-2.0, 2.0);

                // ---- Advection: moving water carries scalar fields ----
                let [adv_t, adv_o, adv_c, adv_h, adv_m, adv_n] = if let Some(flow) = flow {
                    new_w = flow.rise(x, y);
                    // Each side brings what the tile upstream of it holds.
                    let (speed, from) = flow.sources(x, y);
                    let from = from.map(|j| &tiles[j]);
                    let carried = |of: fn(&Tile) -> f32| {
                        -(speed[0] * of(from[0])
                            + speed[1] * of(from[1])
                            + speed[2] * of(from[2])
                            + speed[3] * of(from[3]))
                    };
                    [
                        carried(|t| t.temperature),
                        carried(|t| t.oxygen),
                        carried(|t| t.co2),
                        carried(|t| t.h2s),
                        carried(|t| t.ch4),
                        carried(|t| t.nutrients),
                    ]
                } else {
                    let lift = |here: f32, above: f32, below: f32| {
                        if new_w > 0.0 {
                            new_w * (below - here) * inv_dx
                        } else {
                            new_w * (here - above) * inv_dx
                        }
                    };
                    [
                        lift(tt, td, tu),
                        lift(to, od, ou),
                        lift(tc, cd, cu),
                        lift(th, hd, hu),
                        lift(tm, md, mu),
                        lift(tn, nd, nu),
                    ]
                };

                let mut new_temp =
                    tt + dt * (d_temp * lap_t + taken + tiles[i].heat_source - adv_t);
                let sat = do_saturation(new_temp).max(0.001);
                let new_o2 = (to + dt * (D_O2 * lap_o - adv_o)).clamp(0.0, sat * 1.2);
                let new_co2 = (tc + dt * (D_CO2 * lap_c - adv_c)).clamp(0.0, 5.0);
                let new_h2s = (th + dt * (D_H2S * lap_h - adv_h)).clamp(0.0, 10.0);
                let new_ch4 = (tm + dt * (D_CH4 * lap_m - adv_m)).clamp(0.0, 10.0);
                new_temp = new_temp.clamp(-2.0, 80.0);

                // Water right under the air trades oxygen and carbon dioxide
                // with it.
                let surface =
                    y > 0 && tiles[i].kind.is_water() && tiles[i - w].kind == TileKind::Air;
                let sat = do_saturation(new_temp).max(0.001);
                let reaeration = if surface && !young {
                    GAS_TRANSFER_K * (sat - to)
                } else {
                    0.0
                };
                let new_o2 = (new_o2 + dt * reaeration).clamp(0.0, sat * 1.2);

                let co2_outgassing = if surface {
                    GAS_TRANSFER_K * (tc - 0.4) // Equilibrium with atmosphere ~0.4 mg/L
                } else {
                    0.0
                };
                let new_co2 = (new_co2 - dt * co2_outgassing).clamp(0.0, 5.0);

                let raw_nutrients =
                    tn + dt * (D_NUTRIENTS * lap_n + tiles[i].nutrient_regen - adv_n);
                let new_nutrients = raw_nutrients.clamp(0., 1.);
                if rows.is_some() {
                    if tiles[i].kind.is_water() {
                        water.add(
                            tn,
                            dt * tiles[i].nutrient_regen,
                            dt * (D_NUTRIENTS * lap_n - adv_n),
                            raw_nutrients,
                        );
                    } else {
                        water.reset -= tn as f64;
                    }
                }

                // Chemical emission at vents (H2S at hot vents, CH4 at cold seeps)
                let h2s_emission = if tiles[i].terrain_flags & (flags::VENT | flags::HOT_VENT) != 0
                {
                    0.1 // H2S emission rate at vents
                } else {
                    0.0
                };
                let ch4_emission = if tiles[i].terrain_flags & flags::COLD_VENT != 0 {
                    0.1 // CH4 emission rate at cold seeps
                } else {
                    0.0
                };
                // Vents also breathe out carbon dioxide, and seeps some of their
                // methane as it. Sealed caverns have no other source.
                let new_co2 = (new_co2 + dt * 0.3 * (h2s_emission + ch4_emission)).clamp(0.0, 5.0);
                let new_h2s = (new_h2s + dt * h2s_emission).clamp(0.0, 10.0);
                let new_ch4 = (new_ch4 + dt * ch4_emission).clamp(0.0, 10.0);
                let [new_h2s, new_ch4, new_co2] = if burning && tiles[i].kind.is_water() {
                    crate::young_ocean::burn([new_h2s, new_ch4, new_co2], new_o2, dt)
                } else {
                    [new_h2s, new_ch4, new_co2]
                };

                // ---- Dynamic pressure ----
                let rho_local = RHO_WATER * (1.0 - ALPHA_THERMAL * (tt - 4.0));
                let p_hydro = P_ATM + rho_local * G * tiles[i].depth;
                let p_dyn = -RHO_WATER * G * new_w * 0.1;

                {
                    n.temperature = new_temp;
                    if flow.is_some() && !n.kind.is_water() {
                        n.temperature = crate::heat::held(n.kind)
                            .unwrap_or(tt + dt * crate::heat::in_rock(taken));
                    }
                    n.oxygen = new_o2;
                    n.co2 = new_co2;
                    n.h2s = new_h2s;
                    n.ch4 = new_ch4;
                    n.vertical_velocity = new_w;
                    n.pressure = p_hydro + p_dyn;
                    n.dynamic_pressure = p_dyn;
                    // Nutrients only exist in the water column; clamp them to zero on
                    // air, solid, and magma tiles so the surface never shows nutrients.
                    if tiles[i].kind.is_water() {
                        n.nutrients = new_nutrients;
                    } else {
                        n.nutrients = 0.0;
                        n.nutrient_regen = 0.0;
                    }
                }
            }
            if let Some(rows) = &rows {
                rows[y].get_or_init(|| water);
            }
        });
        // A pass of its own, so the loop above stays quick for every other ocean.
        if young {
            let next = self.next.par_chunks_exact_mut(w).with_min_len(8);
            next.enumerate().for_each(|(y, next)| {
                for (x, n) in next.iter_mut().enumerate() {
                    n.h2 = hydrogen(tiles, (w, h), (x, y), dt, flow, n.vertical_velocity);
                }
            });
        }
        if let Some(rows) = rows {
            for row in rows {
                meter.water(row.into_inner().unwrap());
            }
        }

        std::mem::swap(&mut self.tiles, &mut self.next);
        if let Some(young) = &mut self.young {
            young.step(&mut self.tiles, w, dt);
        }
        if let Some(plankton) = &mut self.plankton {
            let totals = |p: &crate::plankton::Plankton| [p.total(), p.loose()];
            let before = meter.enabled().then(|| totals(plankton));
            plankton.drift(&self.tiles, w, dt, flow);
            if let Some(before) = before {
                meter.drifted(before, totals(plankton));
            }
        }
    }
}

// ============================================================================
// PHEROMONE / SIGNAL GRID
// ============================================================================

const SIGNAL_DECAY: f32 = 0.98; // per-step multiplicative decay
const SIGNAL_DIFFUSE: f32 = 0.12; // diffusion rate
const SIGNAL_MAX: f32 = 255.0;

/// Pheromone signal grid overlaying the world tiles.
/// Creatures emit signals that diffuse and decay over time.
#[derive(Resource)]
pub struct SignalGrid {
    pub width: usize,
    pub height: usize,
    cells: Vec<f32>,
    next: Vec<f32>,
}

impl SignalGrid {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cells: vec![0.0; width * height],
            next: vec![0.0; width * height],
        }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> f32 {
        self.cells[y * self.width + x]
    }

    /// Emit pheromone at a tile, increasing the level in a small neighborhood.
    pub fn emit(&mut self, x: usize, y: usize, amount: f32) {
        for dy in -1..=1i32 {
            for dx in -1..=1i32 {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || nx >= self.width as i32 || ny < 0 || ny >= self.height as i32 {
                    continue;
                }
                let nx = nx as usize;
                let ny = ny as usize;
                let boost = if dx == 0 && dy == 0 {
                    amount
                } else {
                    amount * 0.5
                };
                let idx = ny * self.width + nx;
                self.cells[idx] = (self.cells[idx] + boost).min(SIGNAL_MAX);
            }
        }
    }

    /// Diffuse and decay all signal cells by one step.
    /// `solid_mask` marks tiles where signals should not propagate (obstacles).
    pub fn step(&mut self, solid_mask: &[bool]) {
        // One thread, whole rows and no branches: the compiler turns this into
        // vector code, and handing rows to threads cost more than the sums.
        let (w, h) = (self.width, self.height);
        let cells = &self.cells;
        let level = |c: f32, solid: bool, near: [(f32, bool); 4]| {
            // Past an edge, or into rock, a tile sees its own level.
            let [left, right, down, up] = near.map(|(v, solid)| if solid { c } else { v });
            let lap = (left + right + down + up - 4.0 * c) * SIGNAL_DIFFUSE;
            let level = ((c + lap) * SIGNAL_DECAY).max(0.0);
            // Traces too faint for an ordinary float are slow and mean nothing.
            if solid || level < f32::MIN_POSITIVE {
                0.0
            } else {
                level
            }
        };
        for (y, out) in self.next.chunks_exact_mut(w).enumerate() {
            let row = |y: usize| (&cells[y * w..][..w], &solid_mask[y * w..][..w]);
            let (mid, solid) = row(y);
            let (below, below_solid) = row(y.saturating_sub(1));
            let (above, above_solid) = row((y + 1).min(h - 1));
            for x in [0, w - 1] {
                let (l, r) = (x.saturating_sub(1), (x + 1).min(w - 1));
                let near = [
                    (mid[l], solid[l]),
                    (mid[r], solid[r]),
                    (below[x], below_solid[x]),
                    (above[x], above_solid[x]),
                ];
                out[x] = level(mid[x], solid[x], near);
            }
            // Equal lengths let the compiler drop every bounds check.
            let n = w.saturating_sub(2);
            if n == 0 {
                continue;
            }
            let out = &mut out[1..][..n];
            let (l, c, r) = (&mid[..n], &mid[1..][..n], &mid[2..][..n]);
            let (sl, sc, sr) = (&solid[..n], &solid[1..][..n], &solid[2..][..n]);
            let (d, sd) = (&below[1..][..n], &below_solid[1..][..n]);
            let (u, su) = (&above[1..][..n], &above_solid[1..][..n]);
            for x in 0..n {
                let near = [(l[x], sl[x]), (r[x], sr[x]), (d[x], sd[x]), (u[x], su[x])];
                out[x] = level(c[x], sc[x], near);
            }
        }
        std::mem::swap(&mut self.cells, &mut self.next);
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedLightBand>()
            .init_resource::<SpectralConfig>()
            .init_resource::<crate::currents::Currents>()
            .add_systems(OnEnter(AppState::InGame), init_world)
            .add_systems(
                OnEnter(AppState::InGame),
                crate::world_mesh::spawn_terrain_meshes.after(init_world),
            )
            .add_systems(
                OnEnter(AppState::InGame),
                crate::world_mesh::spawn_drift_particles.after(init_world),
            )
            .add_systems(
                OnEnter(AppState::InGame),
                spawn_sky_and_border.after(init_world),
            )
            .add_systems(
                FixedUpdate,
                (
                    crate::plants::stand_in_currents,
                    step_world_physics,
                    crate::currents::drift_system,
                    update_light_grid,
                    step_signals,
                )
                    .chain()
                    .in_set(crate::sim::OceanPhase::Water)
                    .run_if(sim_active),
            )
            .add_systems(
                Update,
                shimmer_water_tiles.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    crate::world_mesh::drift_particle_system,
                    crate::currents::vent_smoke,
                    crate::bubbles::rise,
                    crate::mats::grow_films,
                    crate::currents::draw_streamlines,
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(Update, update_sky.run_if(in_state(AppState::InGame)))
            .add_systems(
                Update,
                crate::world_mesh::update_terrain_light.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                update_zone_overlays
                    .run_if(in_state(AppState::InGame))
                    .run_if(
                        resource_changed::<DebugZones>.or(resource_changed::<SelectedLightBand>),
                    ),
            )
            .add_systems(
                Update,
                update_light_overlay_colors.run_if(in_state(AppState::InGame)),
            );
    }
}

/// Length of a full day/night cycle in simulation seconds.
pub const DAY_LENGTH: f32 = 120.0;

/// Format a simulation time as a day/night label (e.g. "Day 3, 14:24").
/// Days since the midnight before the first morning. The light in `march_light`
/// starts two hours after a 06:00 sunrise, so an ocean begins at 08:00.
fn clock(elapsed: f32) -> f32 {
    elapsed / DAY_LENGTH + 8.0 / 24.0
}

/// Whether the sun is above the horizon.
pub fn is_day(elapsed: f32) -> bool {
    (0.25..0.75).contains(&clock(elapsed).fract())
}

pub fn format_time_of_day(elapsed: f32) -> String {
    let days = clock(elapsed);
    // Half a second of slack, so rounding cannot show 07:59 for 08:00.
    let minutes = (days.fract() * 24.0 * 60.0 + 0.01).floor() as u32;
    let (day, hour, minute) = (days.floor() as u32 + 1, minutes / 60, minutes % 60);
    format!("Day {day}, {hour:02}:{minute:02}")
}

/// Angular sun light system: sun moves across the sky throughout the day.
/// Light rays are cast from the sun direction, blocked by solid tiles,
/// and attenuated by water depth using Beer-Lambert per spectral band.
///
/// Sun angle: 0 = sunrise (east, left), PI/2 = noon (overhead), PI = sunset (west, right).
/// At night (sun below horizon), only faint moonlight/starlight remains.
pub fn update_light_grid(
    mut light_grid: ResMut<LightGrid>,
    grid: Res<WorldGrid>,
    stats: Res<crate::state::SimStats>,
    mut timings: ResMut<crate::state::SystemTimings>,
) {
    let _start = std::time::Instant::now();
    march_light(&mut light_grid, &grid, stats.elapsed);
    timings.record("light_grid", _start.elapsed());
}

/// Light in a tile when the sun stands straight above it. Zero under a roof.
pub(crate) fn noon_light(grid: &WorldGrid, x: usize, y: usize) -> f32 {
    let mut water = 0.0;
    for row in 0..y {
        match grid.tile(x, row).kind {
            kind if kind.is_solid() => return 0.0,
            TileKind::Air => {}
            _ => water += 0.5,
        }
    }
    EXTINCTION.iter().map(|k| (-k * water).exp()).sum()
}

/// How fast water swallows each color of light, for each half tile.
const EXTINCTION: [f32; N_SPECTRAL_BANDS] = [0.25, 0.20, 0.15, 0.10, 0.12, 0.18, 0.25, 0.35];

/// Share of each color that is left below this many rows of water.
fn fade(rows: usize) -> [f32; N_SPECTRAL_BANDS] {
    EXTINCTION.map(|k| (-k * (rows as f32 * 0.5)).exp())
}

/// `fade` for every depth of the maps on offer, instead of ten thousand
/// exponentials each tick.
static FADED: std::sync::LazyLock<Vec<[f32; N_SPECTRAL_BANDS]>> =
    std::sync::LazyLock::new(|| (0..256).map(fade).collect());

/// Fill `light_grid` for one moment of the day. Pure, so the renderer can light
/// a world that has not ticked yet without touching simulation state.
pub(crate) fn march_light(light_grid: &mut LightGrid, grid: &WorldGrid, elapsed: f32) {
    if light_grid.levels.is_empty() {
        return;
    }

    let w = light_grid.width;
    let h = grid.height;

    // Offset so the first day starts in the morning (~8am). At elapsed=0,
    // day_phase = TAU/12, sun_height ≈ 0.5 (well after sunrise).
    let day_phase = (elapsed / DAY_LENGTH) * std::f32::consts::TAU + std::f32::consts::TAU / 12.0;
    let sun_height = day_phase.sin();
    let sun_arc = sun_height.max(0.0);
    let sun_angle = day_phase
        .rem_euclid(std::f32::consts::TAU)
        .min(std::f32::consts::PI);

    // Light travel direction: sunrise (0) → right, noon (PI/2) → down, sunset (PI) → left.
    let light_dx = sun_angle.cos();
    let light_dy = sun_angle.sin();

    let mut surface_spectrum = LightSpectrum::default();
    for (i, band) in surface_spectrum.bands.iter_mut().enumerate() {
        let shortwave_factor = 1.0 - (i as f32 / (N_SPECTRAL_BANDS - 1) as f32);
        let night_base = 0.02 * shortwave_factor;
        let day_base = 0.2 + 0.15 * (1.0 - shortwave_factor);
        let base = night_base + (day_base - night_base) * sun_arc;
        *band = base + (1.0 - base) * sun_arc;
    }

    for level in light_grid.levels.iter_mut() {
        *level = LightLevel::default();
    }

    if sun_height <= 0.0 {
        for y in 0..h {
            for x in 0..w {
                light_grid.levels[y * w + x].spectrum = surface_spectrum;
            }
        }
        return;
    }

    // March rays from the top edge downward at the sun angle.
    let dx_per_row = light_dx / light_dy;

    let faded = |rows: usize| match FADED.get(rows) {
        Some(faded) => *faded,
        None => fade(rows),
    };
    for x_start in 0..w {
        // Rows of water above, half a tile of path each.
        let mut water: usize = 0;
        let mut cur_x = x_start as f32;

        for y in 0..h {
            let xi = cur_x.round() as i32;
            if xi < 0 || xi >= w as i32 {
                break;
            }
            let xi = xi as usize;

            let tile = grid.tile(xi, y);
            let level = &mut light_grid.levels[y * w + xi];

            if tile.kind.is_solid() {
                break;
            }

            if tile.kind == TileKind::Air {
                level.spectrum = surface_spectrum;
            } else {
                let left = faded(water);
                for (i, band) in level.spectrum.bands.iter_mut().enumerate() {
                    *band = surface_spectrum.bands[i] * left[i];
                }
                water += 1;
            }

            cur_x += dx_per_row;
        }
    }
}

// ── Sky background: day/night color + stars ──

/// Marker for star sprites that fade in at night.
#[derive(Component)]
struct Star {
    base_brightness: f32,
    twinkle_phase: f32,
    twinkle_speed: f32,
}

/// Spawn stars in the air region and a dark border around the map.
pub fn spawn_sky_and_border(mut commands: Commands, grid: Res<WorldGrid>, settings: Res<Settings>) {
    let w = grid.width;
    let h = grid.height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    // ── Stars: scatter small white dots across the air rows ──
    let mut rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0x57A8_0001);
    let air_rows = AIR_ROWS;
    let star_count = (w * air_rows / 3).max(50);
    for _ in 0..star_count {
        let tx = rng.random_range(0..w);
        let ty = rng.random_range(0..air_rows);
        let wx = (tx as f32 + 0.5) * tile_w - half_w;
        let wy = half_h - (ty as f32 + 0.5) * tile_h;
        let size = rng.random_range(1.0..3.0);
        let brightness = rng.random_range(0.4..1.0);
        let twinkle_phase = rng.random::<f32>() * std::f32::consts::TAU;
        let twinkle_speed = rng.random_range(1.0..4.0);
        commands.spawn((
            Star {
                base_brightness: brightness,
                twinkle_phase,
                twinkle_speed,
            },
            Sprite {
                color: Color::srgba(brightness, brightness, brightness * 0.95, 0.0),
                custom_size: Some(Vec2::splat(size)),
                ..default()
            },
            Transform::from_xyz(wx, wy, 0.001),
            DespawnOnExit(AppState::InGame),
        ));
    }

    // ── Dark border around the map perimeter ──
    // Thick enough to cover the visible area when zoomed out up to 10 tiles beyond the map.
    let border_thickness = tile_w.max(tile_h) * 12.0;
    let border_color = Color::srgb(0.01, 0.01, 0.02);

    // Top
    commands.spawn((
        Sprite {
            color: border_color,
            custom_size: Some(Vec2::new(
                world_width + border_thickness * 2.0,
                border_thickness,
            )),
            ..default()
        },
        Transform::from_xyz(0.0, half_h + border_thickness * 0.5, 0.002),
        DespawnOnExit(AppState::InGame),
    ));
    // Bottom
    commands.spawn((
        Sprite {
            color: border_color,
            custom_size: Some(Vec2::new(
                world_width + border_thickness * 2.0,
                border_thickness,
            )),
            ..default()
        },
        Transform::from_xyz(0.0, -half_h - border_thickness * 0.5, 0.002),
        DespawnOnExit(AppState::InGame),
    ));
    // Left
    commands.spawn((
        Sprite {
            color: border_color,
            custom_size: Some(Vec2::new(
                border_thickness,
                world_height + border_thickness * 2.0,
            )),
            ..default()
        },
        Transform::from_xyz(-half_w - border_thickness * 0.5, 0.0, 0.002),
        DespawnOnExit(AppState::InGame),
    ));
    // Right
    commands.spawn((
        Sprite {
            color: border_color,
            custom_size: Some(Vec2::new(
                border_thickness,
                world_height + border_thickness * 2.0,
            )),
            ..default()
        },
        Transform::from_xyz(half_w + border_thickness * 0.5, 0.0, 0.002),
        DespawnOnExit(AppState::InGame),
    ));
}

/// Update the camera clear color (sky) and star visibility based on the day/night cycle.
fn update_sky(
    time: Res<Time>,
    stats: Res<crate::state::SimStats>,
    mut clear_color: ResMut<ClearColor>,
    mut star_query: Query<(&Star, &mut Sprite)>,
) {
    let day_phase =
        (stats.elapsed / DAY_LENGTH) * std::f32::consts::TAU + std::f32::consts::TAU / 12.0;
    let sun_height = day_phase.sin();
    let sun_arc = sun_height.max(0.0);

    let lerp_color = |a: Color, b: Color, t: f32| {
        let la = a.to_linear();
        let lb = b.to_linear();
        Color::linear_rgb(
            la.red + (lb.red - la.red) * t,
            la.green + (lb.green - la.green) * t,
            la.blue + (lb.blue - la.blue) * t,
        )
    };

    let night = Color::srgb(0.02, 0.03, 0.06);
    let twilight = Color::srgb(0.45, 0.25, 0.15);
    let day = Color::srgb(0.45, 0.65, 0.85);

    let horizon_blend = sun_arc.min(1.0);
    let sky = lerp_color(twilight, day, horizon_blend);
    let sun_factor = (sun_height * 3.0).clamp(0.0, 1.0);
    clear_color.0 = lerp_color(night, sky, sun_factor);

    let star_alpha = (1.0 - sun_height * 4.0).clamp(0.0, 1.0);
    let t = time.elapsed_secs();
    for (star, mut sprite) in star_query.iter_mut() {
        let twinkle = 0.7 + 0.3 * ((t * star.twinkle_speed + star.twinkle_phase).sin());
        let b = star.base_brightness * twinkle;
        sprite.color = Color::srgba(b, b, b * 0.95, star_alpha);
    }
}

pub fn init_world(
    mut commands: Commands,
    settings: Res<Settings>,
    _asset_server: Res<AssetServer>,
    loaded: Res<crate::save::LoadedFromSave>,
    test_mode: Res<TestScenarioMode>,
    currents: Option<ResMut<crate::currents::Currents>>,
    budget: crate::budget::Budget,
) {
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;

    // When loading a save, the WorldGrid is restored from the save file before
    // this system runs. Skip procedural generation so we don't overwrite it.
    if !loaded.0 {
        let mut grid = match *test_mode {
            TestScenarioMode::PlantDiversity => {
                crate::test_scenarios::generate_plant_diversity_grid()
            }
            TestScenarioMode::None => {
                settings
                    .simulation
                    .map
                    .generate(settings.simulation.seed, w, h)
            }
        };
        if settings.simulation.plankton {
            use crate::plankton::Plankton;
            let start = if settings.simulation.minerals {
                Plankton::settled
            } else {
                Plankton::seeded
            };
            grid.plankton = Some(start(&grid));
            if let Some(mut currents) = currents {
                use crate::plankton::{SETTLING, settle};
                settle(&mut grid, &mut currents, budget.real(), SETTLING);
            }
        }
        commands.insert_resource(grid);
    }

    commands.insert_resource(LightGrid::new(w, h));
    commands.insert_resource(SignalGrid::new(w, h));
    commands.insert_resource(SpectralConfig::default());
    commands.insert_resource(SelectedLightBand::default());
}

/// Step the pheromone signal grid: diffuse and decay.
pub(crate) fn step_signals(
    mut signals: ResMut<SignalGrid>,
    grid: Res<WorldGrid>,
    mut solid_mask: Local<Vec<bool>>,
    mut timings: ResMut<crate::state::SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let w = grid.width;
    let h = grid.height;
    solid_mask.resize(w * h, false);
    for y in 0..h {
        for x in 0..w {
            solid_mask[y * w + x] = grid.tile(x, y).kind.is_solid();
        }
    }
    signals.step(solid_mask.as_ref());
    timings.record("step_signals", _start.elapsed());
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

/// Marker for light overlay sprites (updated every frame with the selected band).
#[derive(Component)]
struct LightOverlay;

/// Currently selected spectral band for the light debug overlay.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct SelectedLightBand {
    pub band: usize,
}

fn update_zone_overlays(
    debug_zones: Res<DebugZones>,
    grid: Res<WorldGrid>,
    light_grid: Res<LightGrid>,
    selected_band: Res<SelectedLightBand>,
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

    if debug_zones.show_plankton
        && let Some(plankton) = &grid.plankton
    {
        for (i, living) in plankton.living.iter().enumerate() {
            let [light, gas] = std::array::from_fn(|k| living[k] / crate::world_mesh::BLOOM[k]);
            let all = light + gas;
            if all <= 0.01 {
                continue;
            }
            let at = Vec2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            let part = gas / all;
            commands.spawn((
                Sprite {
                    color: Color::srgba(
                        0.35 + 0.65 * part,
                        1.0 - 0.6 * part,
                        0.3 + 0.4 * part,
                        0.7 * all / (all + 1.0),
                    ),
                    custom_size: Some(Vec2::new(tile_w, tile_h)),
                    ..default()
                },
                Transform::from_xyz(at.x * tile_w - half_w, half_h - at.y * tile_h, 0.15),
                ZoneOverlay,
                DespawnOnExit(AppState::InGame),
            ));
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
                    let g = if norm < 0.5 {
                        norm * 2.0
                    } else {
                        (1.0 - norm) * 2.0
                    };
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

    if debug_zones.show_light {
        let band = selected_band.band.min(N_SPECTRAL_BANDS - 1);
        let center_nm = LightSpectrum::band_center_nm(band);
        // Approximate color for the selected band: UV=violet, visible=rainbow, IR=red/dark.
        let (r, g, b) = spectral_color(center_nm);
        for y in 0..h {
            for x in 0..w {
                let light = light_grid.light(x, y);
                let intensity = light.spectrum.bands[band];
                if intensity > 0.001 {
                    let wx = (x as f32 + 0.5) * tile_w - half_w;
                    let wy = half_h - (y as f32 + 0.5) * tile_h;
                    commands.spawn((
                        Sprite {
                            color: Color::srgba(r, g, b, intensity * 0.5),
                            custom_size: Some(Vec2::new(tile_w, tile_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx, wy, 0.13),
                        ZoneOverlay,
                        LightOverlay,
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
        }
    }
}

/// Map a wavelength (nm) to an approximate RGB color.
fn spectral_color(nm: f32) -> (f32, f32, f32) {
    if nm < 400.0 {
        // UV: violet/white hint
        (0.7, 0.4, 1.0)
    } else if nm < 475.0 {
        // Blue
        (0.1, 0.4, 1.0)
    } else if nm < 560.0 {
        // Green
        (0.1, 0.9, 0.3)
    } else if nm < 600.0 {
        // Yellow
        (0.9, 0.8, 0.1)
    } else if nm < 700.0 {
        // Red
        (1.0, 0.3, 0.1)
    } else {
        // IR: dark red
        (0.6, 0.05, 0.05)
    }
}

/// Update light overlay sprite colors every frame so the day/night cycle animates
/// without rebuilding the overlay entities.
fn update_light_overlay_colors(
    light_grid: Res<LightGrid>,
    grid: Res<WorldGrid>,
    selected_band: Res<SelectedLightBand>,
    settings: Res<crate::config::Settings>,
    mut query: Query<(&mut Sprite, &Transform), With<LightOverlay>>,
) {
    let band = selected_band.band.min(N_SPECTRAL_BANDS - 1);
    let (r, g, b) = spectral_color(LightSpectrum::band_center_nm(band));
    let w = grid.width;
    let h = grid.height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    for (mut sprite, transform) in query.iter_mut() {
        let wx = transform.translation.x;
        let wy = transform.translation.y;
        let x = ((wx + half_w) / tile_w - 0.5).round() as usize;
        let y = ((half_h - wy) / tile_h - 0.5).round() as usize;
        let intensity = if x < w && y < h {
            light_grid.light(x, y).spectrum.bands[band]
        } else {
            0.0
        };
        sprite.color = Color::srgba(r, g, b, intensity * 0.5);
    }
}

fn shimmer_water_tiles(time: Res<Time>, mut query: Query<(&mut Sprite, &Transform, &WaterTile)>) {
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

pub(crate) fn step_world_physics(
    (mut meter, budget): (crate::ledger::Meter, crate::budget::Budget),
    mut grid: ResMut<WorldGrid>,
    time: Res<Time>,
    mut timings: ResMut<crate::state::SystemTimings>,
    currents: Option<ResMut<crate::currents::Currents>>,
) {
    let _start = std::time::Instant::now();
    let dt = time.delta_secs();
    let mut currents = currents.filter(|c| c.enabled);
    match &mut currents {
        Some(currents) => grid.circulate(dt, &mut meter, currents, budget.real()),
        None => grid.measured_step(dt, &mut meter, None, budget.real()),
    }
    timings.record("world_physics", _start.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_ocean_has_plankton_only_where_asked() {
        for asked in [false, true] {
            let mut app = App::new();
            let mut settings = Settings::default();
            settings.simulation.plankton = asked;
            app.insert_resource(settings)
                .insert_resource(crate::save::LoadedFromSave(false))
                .init_resource::<TestScenarioMode>()
                .add_plugins(AssetPlugin::default())
                .add_systems(Update, init_world);
            app.update();
            let grid = app.world().resource::<WorldGrid>();
            assert_eq!(grid.plankton.is_some(), asked);
            for (i, tile) in grid.tiles.iter().enumerate() {
                let here = grid.plankton.as_ref().map_or(0.0, |p| p.amount(i));
                assert_eq!(here > 0.0, asked && tile.kind.is_water());
            }
        }
    }

    #[test]
    fn a_new_ocean_opens_with_water_that_has_settled() {
        let mut app = App::new();
        let mut settings = Settings::default();
        settings.simulation.plankton = true;
        (
            settings.simulation.world_tiles_width,
            settings.simulation.world_tiles_height,
        ) = (60, 40);
        app.insert_resource(settings)
            .insert_resource(crate::save::LoadedFromSave(false))
            .insert_resource(crate::currents::Currents::new(true))
            .init_resource::<TestScenarioMode>()
            .add_plugins(AssetPlugin::default())
            .add_systems(Update, init_world);
        app.update();
        let grid = app.world().resource::<WorldGrid>();
        let plankton = grid.plankton.as_ref().unwrap();
        // It starts at 0.02 everywhere, and little of this small map is lit.
        let wet = (0..grid.tiles.len()).filter(|i| grid.tiles[*i].kind.is_water());
        assert!(wet.map(|i| plankton.amount(i)).all(|amount| amount < 0.01));
    }

    #[test]
    fn signals_spread_exactly_as_the_plain_rule_says() {
        for (w, h) in [(1, 1), (2, 3), (3, 1), (41, 30)] {
            let solid: Vec<bool> = (0..w * h).map(|i| i % 7 == 3).collect();
            let mut signals = SignalGrid::new(w, h);
            for i in (0..w * h).step_by(5) {
                signals.emit(i % w, i / w, 0.1 + i as f32 / 97.0);
            }
            for _ in 0..200 {
                let old = signals.cells.clone();
                let near = |i: usize, there: bool, j: usize| {
                    if there && !solid[j] { old[j] } else { old[i] }
                };
                signals.step(&solid);
                for i in 0..w * h {
                    let (x, y) = (i % w, i / w);
                    let sum = near(i, x > 0, i.wrapping_sub(1))
                        + near(i, x + 1 < w, i + 1)
                        + near(i, y > 0, i.wrapping_sub(w))
                        + near(i, y + 1 < h, i + w);
                    let lap = (sum - 4.0 * old[i]) * SIGNAL_DIFFUSE;
                    let plain = ((old[i] + lap) * SIGNAL_DECAY).max(0.0);
                    let plain = if solid[i] { 0.0 } else { plain };
                    assert_eq!(signals.cells[i].to_bits(), plain.to_bits(), "{w}x{h} {i}");
                }
            }
        }
    }

    #[test]
    fn water_under_the_open_sky_breathes() {
        let mut grid = crate::world_gen::generate_basin(42, 120, 120);
        // Rock over the right half, and water that holds nothing.
        for x in 60..120 {
            grid.tile_mut(x, AIR_ROWS).kind = TileKind::Stone;
        }
        for (x, y) in (0..120).flat_map(|x| (AIR_ROWS..120).map(move |y| (x, y))) {
            let tile = grid.tile_mut(x, y);
            (tile.oxygen, tile.co2) = (0.0, 0.0);
        }
        (0..3600).for_each(|_| grid.physics_step(1.0 / 60.0));
        let mut open = 0;
        for x in 0..120 {
            let tile = grid.tile(x, AIR_ROWS);
            let sat = do_saturation(tile.temperature);
            if x > 62 && grid.tile(x, AIR_ROWS + 1).kind.is_water() {
                assert!(grid.tile(x, AIR_ROWS + 1).oxygen < 0.1);
            } else if x < 58 && tile.kind.is_water() {
                assert!(tile.oxygen > sat * 0.3 && tile.oxygen <= sat);
                assert!(tile.co2 > 0.1 && tile.co2 <= 0.4);
                open += 1;
            }
        }
        assert!(open > 40, "{open}");
    }

    #[test]
    fn noon_light_agrees_with_the_sun_overhead() {
        let grid = crate::world_gen::generate_basin(42, 120, 120);
        let mut light = LightGrid::new(120, 120);
        // The day starts two hours after sunrise, so noon comes four later.
        march_light(&mut light, &grid, DAY_LENGTH / 6.0);
        let mut lit = 0;
        for (x, y) in (0..120).flat_map(|x| (0..120).map(move |y| (x, y))) {
            if grid.tile(x, y).kind.is_water() {
                let there: f32 = light.light(x, y).spectrum.bands.iter().sum();
                let quick = noon_light(&grid, x, y);
                assert!((there - quick).abs() < 0.02, "{x},{y}: {there} {quick}");
                lit += usize::from(quick > 0.5);
            }
        }
        assert!(lit > 100);
    }

    /// Milliseconds for a tick of water without currents, best of many.
    #[test]
    #[ignore = "measurement"]
    fn water_cost_report() {
        let mut grid = crate::world_gen::generate_basin(42, 120, 120);
        let mut best = f64::MAX;
        for _ in 0..40 {
            let start = std::time::Instant::now();
            (0..300).for_each(|_| grid.physics_step(1.0 / 60.0));
            best = best.min(start.elapsed().as_secs_f64() / 0.3);
        }
        println!("water,{best:.4}");
    }

    #[test]
    fn light_fades_with_depth_as_the_formula_says() {
        let mut depth: f32 = 0.0;
        for rows in 0..300 {
            let table = FADED.get(rows).copied().unwrap_or_else(|| fade(rows));
            for (k, left) in EXTINCTION.iter().zip(table) {
                assert_eq!(left.to_bits(), (-k * depth).exp().to_bits(), "{rows}");
            }
            depth += 0.5;
        }
    }

    #[test]
    fn the_clock_agrees_with_the_sun() {
        assert_eq!(format_time_of_day(0.0), "Day 1, 08:00");
        assert_eq!(format_time_of_day(DAY_LENGTH * 16.0 / 24.0), "Day 2, 00:00");
        for i in 0..480 {
            let t = (i as f32 + 0.5) * DAY_LENGTH / 240.0;
            let phase = (t / DAY_LENGTH + 1.0 / 12.0) * std::f32::consts::TAU;
            assert_eq!(is_day(t), phase.sin() > 0.0, "{t}");
        }
    }

    #[test]
    fn signal_grid_emit_increases_cell() {
        let mut grid = SignalGrid::new(10, 10);
        grid.emit(5, 5, 50.0);
        assert!(
            grid.get(5, 5) >= 50.0,
            "Center cell should have at least the emitted amount"
        );
        // Neighbors should also have some signal (0.5 * amount)
        assert!(
            grid.get(4, 5) > 0.0,
            "Neighbor cell should have diffuse signal"
        );
        assert!(
            grid.get(5, 4) > 0.0,
            "Neighbor cell should have diffuse signal"
        );
    }

    #[test]
    fn signal_grid_decay_toward_zero() {
        let mut grid = SignalGrid::new(10, 10);
        grid.emit(5, 5, 100.0);
        let initial = grid.get(5, 5);
        let solid_mask = vec![false; 100];
        for _ in 0..200 {
            grid.step(&solid_mask);
        }
        let final_val = grid.get(5, 5);
        assert!(
            final_val < initial,
            "Signal should decay over time: initial={}, final={}",
            initial,
            final_val
        );
        assert!(
            final_val < 1.0,
            "Signal should decay to near zero after 200 steps, got {}",
            final_val
        );
    }

    #[test]
    fn signal_grid_solid_tiles_stay_zero() {
        let mut grid = SignalGrid::new(10, 10);
        // Mark tile (5,5) as solid
        let mut solid_mask = vec![false; 100];
        solid_mask[5 * 10 + 5] = true;
        // Emit at a neighbor — it should diffuse but not into the solid tile
        grid.emit(4, 5, 100.0);
        grid.step(&solid_mask);
        assert_eq!(grid.get(5, 5), 0.0, "Solid tile should remain zero");
    }

    #[test]
    fn signal_grid_diffusion_spreads_to_neighbors() {
        let mut grid = SignalGrid::new(10, 10);
        grid.emit(5, 5, 100.0);
        let solid_mask = vec![false; 100];
        // After one step, neighbors should still have positive signal from diffusion
        grid.step(&solid_mask);
        let after = grid.get(4, 5);
        // The neighbor may have gained or lost signal depending on diffusion vs decay,
        // but it should still be positive.
        assert!(
            after > 0.0,
            "Diffusion should spread signal to neighbors, got {}",
            after
        );
    }

    #[test]
    fn temperature_diffusion_spreads_to_neighbors() {
        let mut grid = WorldGrid::new(10, 10);
        // Work in the water body (below any air rows).
        let center = (5, grid.height / 2 + 2);
        let neighbor = (center.0 + 1, center.1);
        let center_temp = 40.0;
        let neighbor_temp = grid.tile(neighbor.0, neighbor.1).temperature;

        // Set a hot water tile.
        let center_idx = grid.idx(center.0, center.1);
        grid.tiles[center_idx].temperature = center_temp;
        // Step long enough for diffusion to act (dt chosen to be stable with D_TEMP=0.5).
        let dt = 0.1;
        for _ in 0..20 {
            grid.physics_step(dt);
        }

        let t_after = grid.tile(neighbor.0, neighbor.1).temperature;
        assert!(
            t_after > neighbor_temp + 0.5,
            "Temperature should diffuse to neighbors: neighbor temp rose from {} to {}",
            neighbor_temp,
            t_after
        );
    }

    /// Water around a block of rock loses what it holds only in older worlds.
    #[test]
    fn rock_absorbs_nothing_when_sealed() {
        for sealed in [false, true] {
            let mut grid = WorldGrid::new(12, 12);
            for y in 0..12 {
                for x in 0..12 {
                    let t = grid.tile_mut(x, y);
                    *t = Tile::default_water(y as f32 * DX);
                    t.nutrients = 0.5;
                    t.co2 = 1.0;
                    if (4..8).contains(&x) && (4..8).contains(&y) {
                        t.kind = TileKind::Stone;
                        t.terrain_flags = flags::OBSTACLE;
                        t.nutrients = 0.0;
                        t.co2 = 0.0;
                    }
                }
            }
            let total = |g: &WorldGrid, of: fn(&Tile) -> f32| -> f64 {
                g.tiles.iter().map(|t| f64::from(of(t))).sum()
            };
            let before = [total(&grid, |t| t.nutrients), total(&grid, |t| t.co2)];
            for _ in 0..600 {
                let mut meter = crate::ledger::Meter::default();
                grid.measured_step(1.0 / 60.0, &mut meter, None, sealed);
            }
            let after = [total(&grid, |t| t.nutrients), total(&grid, |t| t.co2)];
            for (before, after) in before.into_iter().zip(after) {
                let kept = after / before;
                assert_eq!((kept - 1.0).abs() < 1e-5, sealed, "{sealed} {kept}");
            }
        }
    }

    // ── P5-2 property tests ──────────────────────────────────────────────

    mod props {
        use super::*;
        use proptest::prelude::*;
        use rand::SeedableRng;
        use rand::rngs::StdRng;

        proptest! {
            /// With no source terms (no heat_source/nutrient_regen, no SURFACE
            /// or VENT flags), diffusion + advection keeps total nutrient mass
            /// within epsilon and every field finite and non-negative.
            #[test]
            fn diffusion_conserves_nutrients_no_sources(
                seed in proptest::num::u64::ANY,
                w in 8usize..16,
                h in 8usize..16,
            ) {
                let mut rng = StdRng::seed_from_u64(seed);
                let mut grid = WorldGrid::new(w, h);
                for y in 0..h {
                    for x in 0..w {
                        let t = grid.tile_mut(x, y);
                        *t = Tile::default_water(y as f32 * DX);
                        t.nutrients = rng.random_range(0.0..1.0f32);
                        t.oxygen = rng.random_range(0.0..0.5f32);
                        t.temperature = rng.random_range(0.0..30.0f32);
                    }
                }
                let mass_before: f32 =
                    grid.tiles.iter().map(|t| t.nutrients).sum();
                let dt = 1.0 / 60.0;
                for _ in 0..30 {
                    grid.physics_step(dt);
                }
                let mass_after: f32 =
                    grid.tiles.iter().map(|t| t.nutrients).sum();
                prop_assert!(
                    (mass_after - mass_before).abs() <= mass_before.max(1.0) * 0.1,
                    "nutrient mass drifted: {mass_before} -> {mass_after}"
                );
                for t in &grid.tiles {
                    prop_assert!(t.nutrients.is_finite() && t.nutrients >= 0.0);
                    prop_assert!(t.oxygen.is_finite() && t.oxygen >= 0.0);
                    prop_assert!(t.temperature.is_finite());
                }
            }
        }
    }
}
