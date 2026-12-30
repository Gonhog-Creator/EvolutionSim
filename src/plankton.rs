//! Life too small and too many to draw. Each tile of water holds an amount of
//! it, which drifts and spreads with the water. An ocean without plankton has no
//! `Plankton` and pays nothing.
//!
//! Where dissolved food is split, `Tile::nutrients` are minerals. They build
//! living matter and feed nobody. What can be eaten is the loose matter kept
//! here, and it comes only from life.
use crate::currents::Currents;
use crate::ledger::{Meter, Pool};
use crate::microbes::{self as cells, Bulk};
use crate::world::{DX, LightGrid, Tile, WorldGrid};
use bevy::prelude::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// How fast plankton spreads through still water, m²/s. The same as nutrients.
const SPREAD: f32 = crate::world::D_NUTRIENTS;

/// The kinds of plankton, as places in one entry of `Plankton::living`.
pub const LIGHT: usize = 0;
pub const GAS: usize = 1;
/// Loose edible matter from the dead and from waste, in the last place.
pub const LOOSE: usize = 2;

/// Plankton per tile, in units of `Tile::nutrients`, first the kind that lives on
/// light, then the kind that lives on vent gas, then loose edible matter. No
/// amount is too much.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plankton {
    pub living: Vec<[f32; 3]>,
    /// Whether minerals and edible matter are kept apart. Without this there is
    /// no loose matter, and all dissolved food can be eaten.
    #[serde(default)]
    pub splits: bool,
    /// Ticks since it last grew.
    #[serde(default)]
    waited: u8,
    /// The amounts after a step while the old ones are still read.
    #[serde(skip)]
    next: Vec<[f32; 3]>,
}

impl Plankton {
    /// Water for `tiles` tiles without any life in it yet.
    pub fn barren(tiles: usize) -> Self {
        Self {
            living: vec![[0.0; 3]; tiles],
            ..default()
        }
    }

    /// A trace of both kinds in all water. Where neither can live it dies out.
    /// Living on light and water had yet to evolve in an ocean without oxygen,
    /// so there only the gas kind starts.
    pub fn seeded(grid: &WorldGrid) -> Self {
        let light = if grid.young.is_some() { 0.0 } else { TRACE };
        let tiles = grid.export_tiles().2.iter();
        let wet = tiles.map(|t| {
            if t.kind.is_water() {
                [light, TRACE, 0.0]
            } else {
                [0.0; 3]
            }
        });
        Self {
            living: wet.collect(),
            ..default()
        }
    }

    /// The same with minerals and edible matter apart, in a sea already full of
    /// small life.
    pub fn settled(grid: &WorldGrid) -> Self {
        let mut plankton = Self::seeded(grid);
        plankton.splits = true;
        for here in &mut plankton.living {
            for (amount, settled) in here.iter_mut().zip(SETTLED) {
                // Rock stays empty, and a young ocean without life on light.
                *amount *= settled / TRACE;
            }
            if here[GAS] > 0.0 {
                here[LOOSE] = SETTLED[LOOSE];
            }
        }
        plankton
    }

    /// Both kinds together in one tile.
    pub fn amount(&self, tile: usize) -> f32 {
        self.living[tile][LIGHT] + self.living[tile][GAS]
    }

    /// Take a share of what lives in a tile, but no more than `most`. Gives what
    /// was taken, and the same without rounding for the books.
    pub(crate) fn strain(&mut self, tile: usize, share: f32, most: f32) -> (f32, f64) {
        let here = &mut self.living[tile];
        let exact = |v: &[f32; 3]| f64::from(v[LIGHT]) + f64::from(v[GAS]);
        let before = exact(here);
        let all = here[LIGHT] + here[GAS];
        let taken = (all * share.min(1.0)).min(most);
        if taken <= 0.0 {
            return (0.0, 0.0);
        }
        for k in [LIGHT, GAS] {
            here[k] = (here[k] * (1.0 - taken / all)).max(0.0);
        }
        (all - (here[LIGHT] + here[GAS]), before - exact(here))
    }

    /// All plankton of the ocean, both kinds together.
    pub(crate) fn total(&self) -> f64 {
        let both = |v: &[f32; 3]| f64::from(v[LIGHT]) + f64::from(v[GAS]);
        self.living.iter().map(both).sum()
    }

    /// All loose matter of the ocean.
    pub(crate) fn loose(&self) -> f64 {
        self.living.iter().map(|v| f64::from(v[LOOSE])).sum()
    }

    /// Spread and carry everything for `dt` seconds. Nothing enters rock or air,
    /// and nothing is made or lost.
    pub(crate) fn drift(&mut self, tiles: &[Tile], w: usize, dt: f32, flow: Option<&Currents>) {
        let old = &self.living;
        debug_assert_eq!(old.len(), tiles.len());
        self.next.resize(old.len(), [0.0; 3]);
        let kinds = if self.splits { 3 } else { 2 };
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
                        for k in 0..kinds {
                            new[k] += share * (old[j][k] - here[k]);
                        }
                    }
                }
                if let Some(flow) = flow {
                    let (speed, from) = flow.sources(x, y);
                    for (v, j) in speed.into_iter().zip(from) {
                        for k in 0..kinds {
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

/// Amount that new oceans start with.
const TRACE: f32 = 0.01;
/// The same where dissolved food is split. All other life lives on this, and
/// small life had filled the sea long before there were animals. Rounded means
/// of all depths in oceans that ran for an hour.
const SETTLED: [f32; 3] = [0.04, 0.02, 0.1];
/// Ticks between two steps of growth. Plankton changes over minutes.
const PAUSE: u8 = 6;
/// Share that unseen hunters clear per second for each unit in the tile, so
/// that thick plankton is eaten faster. Chosen by its result: they take half of
/// what plankton makes. In real seas it is 59 to 74%, by some authors less
/// (Calbet and Landry 2004).
const HUNTED: f32 = 0.03;
/// Share of the loose matter that unseen decomposers turn back to minerals in a
/// second. Fresh dissolved matter halves within hours to days in the sea (Hach
/// et al. 2020). Three of our days is the slow end of that, chosen here because
/// the cells we draw should get a share before it is gone.
const ROTS: f32 = 1.0 / (3.0 * crate::world::DAY_LENGTH);

/// Growth in full light over the upkeep, for algae. Chosen so that the sea makes
/// about as much as real coasts do, a median of 185 and a mean of 252 g of carbon
/// per m² and year (Cloern et al. 2014). See `docs/research/food-chain.md`.
const VIGOR: f32 = 30.0;
/// Share of the light at the surface that just pays the upkeep. The common
/// limit of the sunlit sea is 1%, and estimates run from 0.1 to 1%.
const LEAST_LIGHT: f32 = 0.01;
/// Light under the surface at noon, all bands together.
const NOON: f32 = 8.0;
/// Light that the night leaves everywhere, at any depth. Nothing grows by it.
const STARLIGHT: f32 = 0.1;

/// Plankton is made of the smallest cells that ours can evolve into, and works
/// at their rates, for one unit of itself. Half of what such a cell spends on
/// parts brings in matter, and half energy.
struct Rates {
    /// Share of the nutrients, and of vent gas, taken in per second.
    intake: f32,
    /// Share burnt per second to stay alive.
    upkeep: f32,
}

impl Rates {
    fn new() -> Self {
        let bulk = Bulk::new(cells::SMALLEST, true);
        let per_unit = cells::NUTRIENT_YIELD / cells::SMALLEST;
        let half = 0.5 * 255.0 / (255.0 + cells::HOUSEKEEPING);
        Self {
            intake: half * cells::UPTAKE * bulk.wide * per_unit,
            upkeep: cells::UPKEEP * bulk.power / cells::SMALLEST,
        }
    }
}

/// What happened to plankton and to the matter it is made of.
#[derive(Default, Clone, Copy)]
struct Tally {
    light: f64,
    gas: f64,
    burnt: f64,
    hunted: f64,
    returned: f64,
    /// Loose matter that hunters left, and what rotted.
    left: f64,
    rotten: f64,
}

/// One tile for `dt` seconds. Light and gas give the energy, nutrients the
/// matter. What dies or is burnt gives its matter back, because the energy in it
/// came from light or gas. Where there is loose matter, what is hunted becomes
/// that first and rots later.
fn live(
    rates: &Rates,
    tile: &mut Tile,
    here: &mut [f32; 2],
    mut loose: Option<&mut f32>,
    bright: f32,
    dt: f32,
) -> Tally {
    let rots = loose.as_ref().map(|v| **v * (ROTS * dt).min(1.0));
    let start = here.map(f64::from);
    let energy = cells::NUTRIENT_YIELD;
    let mut matter = here.map(|v| tile.nutrients * rates.intake * v * dt);
    let wanted = matter[LIGHT] + matter[GAS];
    if wanted > tile.nutrients {
        matter = matter.map(|v| v * tile.nutrients / wanted);
    }
    // Growth rises with light and then levels off, from the two facts above.
    let bend = -(1.0 - 1.0 / VIGOR).ln() / (LEAST_LIGHT * NOON);
    let lit = VIGOR * rates.upkeep * (1.0 - (-bend * (bright - STARLIGHT).max(0.0)).exp());
    let lit = (lit * here[LIGHT] * dt).min(matter[LIGHT]);
    let pace = (rates.intake * here[GAS] * dt).min(1.0) * cells::share(tile.oxygen);
    let mut fed = 0.0;
    for (gas, cost, air) in [
        (&mut tile.h2s, cells::BURNT_SULFIDE, cells::BURNING),
        (&mut tile.h2, cells::BURNT_HYDROGEN, cells::HYDROGEN_BURNING),
    ] {
        let burns = (*gas * pace)
            .min(tile.oxygen / air)
            .min((matter[GAS] - fed) * energy * cost)
            .max(0.0);
        *gas -= burns;
        tile.oxygen = (tile.oxygen - burns * air).max(0.0);
        fed += burns / cost / energy;
    }
    let gone = |v: f32| {
        let all = here[LIGHT] + here[GAS];
        let burnt = rates.upkeep * dt;
        let hunted = HUNTED * all * dt;
        let most = (burnt + hunted).max(1.0);
        [burnt, hunted].map(|share| v * share / most)
    };
    let [a, b] = here.map(gone);
    let lost = match rots {
        Some(rots) => a[0] + b[0] + rots,
        None => a[0] + a[1] + b[0] + b[1],
    };
    // A tile holds one unit of nutrients at most. The rest is not freed yet.
    let used = lit + fed;
    let freed = lost.min((1.0 - (tile.nutrients - used)).max(0.0));
    let part = if lost > 0.0 { freed / lost } else { 0.0 };
    let grown = [lit, fed];
    let losses = [a, b].map(|v| match rots {
        Some(_) => v[0] * part + v[1],
        None => (v[0] + v[1]) * part,
    });
    for k in [LIGHT, GAS] {
        here[k] = (here[k] + grown[k] - losses[k]).max(0.0);
    }
    let before = tile.nutrients;
    tile.nutrients = (before - used + freed).max(0.0);
    tile.oxygen = (tile.oxygen + cells::OXYGEN * energy * (lit - freed)).max(0.0);
    let (light, gas) = (f64::from(lit), f64::from(fed));
    let gone = a[1] + b[1];
    let hunted = f64::from(if rots.is_some() { gone } else { gone * part });
    let (mut left, mut rotten) = (0.0, 0.0);
    if let (Some(loose), Some(rots)) = (&mut loose, rots) {
        let before = f64::from(**loose);
        **loose = (**loose + gone - rots * part).max(0.0);
        // Decay closes the sum, with the rounding in it.
        left = f64::from(gone);
        rotten = f64::from(**loose) - before - left;
    }
    let end: f64 = here.map(f64::from).iter().sum();
    Tally {
        light,
        gas,
        hunted: -hunted,
        // Closes the sum, with the rounding of this tile in it.
        burnt: end - start[LIGHT] - start[GAS] - light - gas + hunted,
        returned: f64::from(tile.nutrients) - f64::from(before) + light + gas,
        left,
        rotten,
    }
}

/// Seconds of water and unseen life before a new ocean opens, ten whole days, so
/// that it opens in the morning.
pub(crate) const SETTLING: f32 = 10.0 * crate::world::DAY_LENGTH;
/// Ticks of the game in one step of that time.
const STRIDE: f32 = 5.0;

/// Let the water and the life too small to draw find their balance before
/// anything else lives there, as models of the sea do. Minerals rise, and
/// plankton gathers where there is light or gas. Without this it starts as thick
/// in the dark as in the light, and the first animals find little to eat.
pub(crate) fn settle(grid: &mut WorldGrid, currents: &mut Currents, real: bool, seconds: f32) {
    if currents.enabled {
        crate::heat::settle_rock(grid);
    }
    settle_by(grid, currents, real, seconds, STRIDE);
}

fn settle_by(grid: &mut WorldGrid, currents: &mut Currents, real: bool, seconds: f32, stride: f32) {
    let mut light = LightGrid::new(grid.width, grid.height);
    let dt = stride / 60.0;
    let steps = (seconds / dt).round() as u32;
    for step in 1..=steps {
        grid.settle_step(dt, currents, real);
        if step.is_multiple_of(u32::from(PAUSE)) {
            crate::world::march_light(&mut light, grid, step as f32 * dt);
            grow(grid, &light, dt * f32::from(PAUSE));
        }
    }
}

/// Grow, burn and be eaten, everywhere at once.
pub(crate) fn plankton_system(
    mut meter: Meter,
    mut grid: ResMut<WorldGrid>,
    light: Res<LightGrid>,
    time: Res<Time>,
    mut timings: ResMut<crate::state::SystemTimings>,
) {
    let begun = std::time::Instant::now();
    let Some(plankton) = &mut grid.plankton else {
        return;
    };
    plankton.waited += 1;
    if plankton.waited < PAUSE {
        return;
    }
    plankton.waited = 0;
    for (pool, cause, amount) in grow(&mut grid, &light, time.delta_secs() * f32::from(PAUSE)) {
        meter.add(pool, cause, amount);
    }
    timings.record("plankton", begun.elapsed());
}

/// `dt` seconds of that, and what it did for the books.
fn grow(grid: &mut WorldGrid, light: &LightGrid, dt: f32) -> [(Pool, &'static str, f64); 8] {
    let w = grid.width;
    let (plankton, tiles) = grid.plankton_and_tiles().unwrap();
    let splits = plankton.splits;
    let rates = Rates::new();
    let rows = tiles.par_chunks_exact_mut(w).with_min_len(16);
    let life = plankton.living.par_chunks_exact_mut(w);
    let rows: Vec<Tally> = rows
        .zip(life)
        .enumerate()
        .map(|(y, (tiles, life))| {
            let mut sum = Tally::default();
            for (x, (tile, here)) in tiles.iter_mut().zip(life).enumerate() {
                if !tile.kind.is_water() || *here == [0.0; 3] {
                    continue;
                }
                let bright = light.light(x, y).spectrum.bands.iter().sum();
                let [light_kind, gas_kind, loose] = here;
                let mut living = [*light_kind, *gas_kind];
                let loose = splits.then_some(loose);
                let now = live(&rates, tile, &mut living, loose, bright, dt);
                [*light_kind, *gas_kind] = living;
                sum.light += now.light;
                sum.gas += now.gas;
                sum.burnt += now.burnt;
                sum.hunted += now.hunted;
                sum.returned += now.returned;
                sum.left += now.left;
                sum.rotten += now.rotten;
            }
            sum
        })
        .collect();
    let sum = |of: fn(&Tally) -> f64| rows.iter().map(of).sum::<f64>();
    [
        (Pool::Plankton, "photosynthesis", sum(|t| t.light)),
        (Pool::Plankton, "chemosynthesis", sum(|t| t.gas)),
        (Pool::Plankton, "upkeep", sum(|t| t.burnt)),
        (Pool::Plankton, "unseen hunters", sum(|t| t.hunted)),
        (Pool::Nutrient, "plankton uptake", -sum(|t| t.light + t.gas)),
        (Pool::Nutrient, "plankton remains", sum(|t| t.returned)),
        (Pool::Loose, "unseen hunters", sum(|t| t.left)),
        (Pool::Loose, "decay", sum(|t| t.rotten)),
    ]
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
                plankton.living[i] = [(i % 7) as f32 * 9.0, (i % 3) as f32, 0.0];
            }
        }
        grid.plankton = Some(plankton);
        grid
    }

    fn totals(grid: &WorldGrid) -> [f64; 2] {
        let living = &grid.plankton.as_ref().unwrap().living;
        [LIGHT, GAS].map(|k| living.iter().map(|v| f64::from(v[k])).sum())
    }

    /// Row means of light plankton, gas plankton, loose matter, minerals and warmth.
    fn profile(grid: &WorldGrid) -> Vec<[f32; 5]> {
        let living = &grid.plankton.as_ref().unwrap().living;
        let rows = (0..grid.height).step_by(10).map(|y| {
            let wet = (0..grid.width).filter(|x| grid.tile(*x, y).kind.is_water());
            let all: Vec<_> = wet
                .map(|x| {
                    let (v, t) = (living[y * grid.width + x], grid.tile(x, y));
                    [v[LIGHT], v[GAS], v[LOOSE], t.nutrients, t.temperature]
                })
                .collect();
            std::array::from_fn(|k| all.iter().map(|v| v[k]).sum::<f32>() / all.len().max(1) as f32)
        });
        rows.collect()
    }

    /// What plankton offers an animal in each part of the sea, before there are any.
    /// Sums over one day after the water has settled. SEED.
    #[test]
    #[ignore = "measurement"]
    fn larder_report() {
        use crate::world::flags;
        let seed = std::env::var("SEED").map_or(4101, |v| v.parse().unwrap());
        let map = Map::FirstSea(Shape::Volcano);
        let mut grid = map.generate(seed, map.width(120), 120);
        grid.plankton = Some(Plankton::settled(&grid));
        let mut currents = Currents::new(true).with_tide(true);
        settle(&mut grid, &mut currents, true, SETTLING);
        let (w, h) = (grid.width, grid.height);
        let mut light = LightGrid::new(w, h);
        let dt = STRIDE / 60.0;
        let day = (crate::world::DAY_LENGTH / dt).round() as u32;
        let mut made = vec![[0.0f64; 2]; w * h];
        for step in 1..=day {
            grid.settle_step(dt, &mut currents, true);
            if step.is_multiple_of(u32::from(PAUSE)) {
                crate::world::march_light(&mut light, &grid, step as f32 * dt);
                let span = dt * f32::from(PAUSE);
                for (i, made) in made.iter_mut().enumerate() {
                    let mut tile = grid.tile(i % w, i / w).clone();
                    if tile.kind.is_water() {
                        let [a, b, mut loose] = grid.plankton.as_ref().unwrap().living[i];
                        let bright = light.light(i % w, i / w).spectrum.bands.iter().sum();
                        let rates = Rates::new();
                        let now = live(
                            &rates,
                            &mut tile,
                            &mut [a, b],
                            Some(&mut loose),
                            bright,
                            span,
                        );
                        made[LIGHT] += now.light;
                        made[GAS] += now.gas;
                    }
                }
                super::grow(&mut grid, &light, span);
            }
        }
        let vents: Vec<_> = (0..w * h)
            .filter(|i| grid.tile(i % w, i / w).terrain_flags & flags::HOT_VENT != 0)
            .map(|i| ((i % w) as i32, (i / w) as i32))
            .collect();
        let mut parts = std::collections::BTreeMap::<String, Vec<[f64; 10]>>::new();
        for (i, made) in made.iter().enumerate() {
            let (x, y) = (i % w, i / w);
            let tile = grid.tile(x, y);
            if !tile.kind.is_water() {
                continue;
            }
            let near = |v: &(i32, i32)| (v.0 - x as i32).abs().max((v.1 - y as i32).abs());
            let far = vents.iter().map(near).min().unwrap_or(99);
            let v = grid.plankton.as_ref().unwrap().living[i];
            let full = crate::world::do_saturation(tile.temperature).max(0.001);
            let row = [
                v[LIGHT],
                v[GAS],
                v[LOOSE],
                tile.temperature,
                tile.oxygen / full,
            ];
            let row = row.map(f64::from);
            let seconds = f64::from(crate::world::DAY_LENGTH);
            // Animals of size 1, at home in this water, that could live on all that
            // is made here, if unseen hunters left them everything.
            let fuel =
                (made[LIGHT] + made[GAS]) / seconds * f64::from(crate::sim::TILE_FORAGE_RATE);
            let needs =
                0.275 * f64::from(crate::budget::warmth(tile.temperature, tile.temperature));
            let feeds = fuel * f64::from(crate::budget::FLESH_ABSORBED) / needs;
            let row = [
                row[0],
                row[1],
                row[2],
                row[3],
                row[4],
                f64::from(tile.h2s),
                f64::from(tile.nutrients),
                made[LIGHT] / seconds,
                made[GAS] / seconds,
                feeds,
            ];
            parts
                .entry(format!("{:?}", tile.biome))
                .or_default()
                .push(row);
            let ring = match far {
                0..=1 => "vents 0 to 1",
                2..=4 => "vents 2 to 4",
                5..=9 => "vents 5 to 9",
                _ => continue,
            };
            parts.entry(ring.into()).or_default().push(row);
            let band = match tile.temperature {
                ..15.0 => "under 15",
                ..25.0 => "15 to 25",
                ..35.0 => "25 to 35",
                _ => "over 35",
            };
            parts
                .entry(format!("within 9 of vents {band}"))
                .or_default()
                .push(row);
        }
        let breathes = |i: &usize| {
            let flags = grid.tile(i % w, i / w).terrain_flags;
            flags & (flags::VENT | flags::HOT_VENT) != 0
        };
        let wet = |i: &usize| grid.tile(i % w, i / w).kind.is_water();
        let (in_water, in_rock): (Vec<_>, Vec<_>) = (0..w * h).filter(breathes).partition(wet);
        // Energy a second if cells burnt all sulfide with oxygen, and what they made.
        let most = in_water.len() as f64 * 0.1 / f64::from(cells::BURNT_SULFIDE);
        let used = made.iter().map(|m| m[GAS]).sum::<f64>() / f64::from(crate::world::DAY_LENGTH);
        println!("gas,seed,vents_in_water,vents_in_rock,energy_offered,energy_made");
        println!(
            "gas,{seed},{},{},{most:.3},{:.3}",
            in_water.len(),
            in_rock.len(),
            used * f64::from(cells::NUTRIENT_YIELD)
        );
        println!(
            "larder,seed,part,tiles,light,gas,loose,warmth,air,h2s,minerals,light_made,gas_made,animals_fed"
        );
        for (part, rows) in parts {
            let mean = |k: usize| rows.iter().map(|r| r[k]).sum::<f64>() / rows.len() as f64;
            let all: Vec<_> = (0..10).map(|k| format!("{:.6}", mean(k))).collect();
            println!("larder,{seed},{part},{},{}", rows.len(), all.join(","));
        }
    }

    /// What longer steps and shorter settling change, and the time each takes.
    #[test]
    #[ignore = "measurement"]
    fn settling_report() {
        // ROWS is the height of the sea.
        let rows = std::env::var("ROWS").map_or(120, |v| v.parse().unwrap());
        for (minutes, stride) in [(20, 1.0), (20, 5.0), (10, 5.0), (5, 5.0)] {
            let map = Map::FirstSea(Shape::Volcano);
            let mut grid = map.generate(3001, map.width(rows), rows);
            grid.plankton = Some(Plankton::settled(&grid));
            let mut currents = Currents::new(true).with_tide(true);
            let begun = std::time::Instant::now();
            settle_by(
                &mut grid,
                &mut currents,
                true,
                minutes as f32 * 60.0,
                stride,
            );
            println!("settling,{minutes},{stride},{:.2?}", begun.elapsed());
            for (row, means) in profile(&grid).iter().enumerate() {
                println!("row,{},{means:.4?}", row * 10);
            }
        }
    }

    #[test]
    fn a_settled_sea_has_its_plankton_where_the_light_is() {
        let settled = |flowing| {
            let map = Map::FirstSea(Shape::Volcano);
            let mut grid = map.generate(42, map.width(120), 120);
            grid.plankton = Some(Plankton::settled(&grid));
            let mut currents = Currents::new(flowing).with_tide(flowing);
            settle(&mut grid, &mut currents, true, 240.0);
            (grid, currents)
        };
        for flowing in [true, false] {
            let (grid, currents) = settled(flowing);
            let rows = profile(&grid);
            assert!(rows[1][LIGHT] > 0.08 && rows[7][LIGHT] < 0.03);
            assert!(rows.iter().flatten().all(|v| v.is_finite()));
            if !flowing {
                continue;
            }
            // The same seed opens the same ocean.
            let (again, flow) = settled(flowing);
            assert_eq!(again.plankton, grid.plankton);
            assert_eq!(profile(&again), rows);
            assert_eq!(flow, currents);
        }
    }

    #[test]
    fn grazing_thick_plankton_is_booked_without_rounding() {
        let mut plankton = Plankton::barren(1);
        let mut worst = 0.0_f64;
        for i in 0..1000 {
            plankton.living[0] = [3.0 + i as f32 * 0.00317, 0.7 + i as f32 * 0.00071, 0.0];
            let before = plankton.total();
            let (taken, booked) = plankton.strain(0, 0.013, 1.0);
            let gone = before - plankton.total();
            assert!((gone - booked).abs() < 1e-12);
            worst = worst.max((gone - f64::from(taken)).abs());
        }
        // What the animal gets is rounded by more than the books allow.
        assert!(worst > crate::ledger::TOLERANCE);
    }

    #[test]
    fn a_settled_sea_is_full_of_life_and_food_in_water_only() {
        for young in [false, true] {
            let mut grid = sea();
            if young {
                grid.make_young();
            }
            let plankton = Plankton::settled(&grid);
            assert!(plankton.splits);
            for (tile, here) in grid.export_tiles().2.iter().zip(&plankton.living) {
                let wet = tile.kind.is_water();
                assert_eq!(here[GAS] > 0.0 && here[LOOSE] > 0.0, wet);
                assert_eq!(here[LIGHT] > 0.0, wet && !young);
            }
        }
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
                assert!(tile.kind.is_water() || *amount == [0.0; 3]);
            }
        }
    }

    /// One tile of water that starts with some plankton of one kind.
    fn grow(kind: usize, bright: f32, set: fn(&mut Tile), seconds: u32) -> (Tile, [f32; 2]) {
        let grid = sea();
        let tiles = grid.export_tiles().2;
        let mut tile = tiles.iter().find(|t| t.kind.is_water()).unwrap().clone();
        (tile.nutrients, tile.oxygen, tile.h2s) = (0.5, 8.0, 0.0);
        set(&mut tile);
        let mut here = [0.0; 2];
        here[kind] = 0.05;
        let before = tile.nutrients + 0.05;
        let mut sum = 0.0;
        for _ in 0..seconds * 10 {
            let t = live(&Rates::new(), &mut tile, &mut here, None, bright, 0.1);
            sum += t.light + t.gas + t.burnt + t.hunted;
        }
        // Matter only changes hands, and the postings add up.
        let after = tile.nutrients + here[0] + here[1];
        assert!((after - before).abs() < 1e-3, "{before} {after}");
        let change = f64::from(here[0] + here[1]) - f64::from(0.05f32);
        assert!((sum - change).abs() < 1e-6, "{sum} {change}");
        (tile, here)
    }

    #[test]
    fn plankton_needs_light_or_gas_with_oxygen() {
        let gas = |tile: &mut Tile| tile.h2s = 5.0;
        let airless = |tile: &mut Tile| (tile.h2s, tile.oxygen) = (5.0, 0.0);
        let (tile, lit) = grow(LIGHT, 5.0, |_| {}, 300);
        assert!(lit[LIGHT] > 0.1 && tile.oxygen > 8.0, "{lit:?}");
        let (tile, fed) = grow(GAS, 0.0, gas, 60);
        assert!(
            fed[GAS] > 0.1 && tile.h2s < 5.0 && tile.oxygen < 8.0,
            "{fed:?}"
        );
        for (kind, set) in [(LIGHT, gas as fn(&mut Tile)), (GAS, airless)] {
            let (_, starved) = grow(kind, 0.0, set, 600);
            assert!(starved[kind] < 0.02, "{starved:?}");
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
