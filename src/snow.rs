//! Marine snow: loose edible matter that sticks together into flakes. A flake
//! sinks, drifts, leaks and runs out when eaten. It is made of matter that was in
//! the water before, so nothing is created. An ocean without snow pays nothing.
//! See `docs/research/marine-snow.md`.
use crate::{
    config::Settings,
    currents::Currents,
    ledger::{Meter, Pool},
    microbes::LivingMicrobes,
    plankton::LOOSE,
    world::{Tile, WorldGrid},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Sinking in tiles per second. Divers measured 74 ± 39 m a day in the sea
/// (Alldredge & Gotschalk 1988), which is 0.86 mm/s. A tile is 56 mm.
const SINKS: f32 = 0.86 / 56.0;
/// Flakes that begin per second in a tile, for loose matter squared, since two
/// pieces have to meet. Chosen by its result, no measured rate was found.
const STICKS: f32 = 0.005;
/// Share of a tile's loose matter that begins a flake.
const FIRST: f32 = 0.5;
/// Share of a tile's loose matter that a flake in it gathers per second. Chosen
/// so that an old flake in usual water holds about one unit.
const GATHERS: f32 = 0.014;
/// Share that leaks back into the water per second. As slow as loose matter rots.
const LEAKS: f32 = 1.0 / (3.0 * crate::world::DAY_LENGTH);
/// A flake with less than this falls apart.
const LEAST: f32 = 0.03;
/// Flakes at most, for speed. `Snow::refused` counts how often it mattered.
const MOST: usize = 1000;
/// Ticks between two steps of growth. Flakes move on every tick.
const PAUSE: u32 = 6;

/// One flake. Places are in tiles from the top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flake {
    /// Counts up over the life of the ocean.
    pub id: u32,
    pub at: [f32; 2],
    /// Matter in it, in units of `Tile::nutrients`.
    pub load: f32,
}

impl Flake {
    /// Half its width in tiles. One unit is a flake of 8 mm.
    pub fn radius(&self) -> f32 {
        0.07 * self.load.sqrt()
    }
}

/// All flakes of an ocean, always in the order in which they began.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snow {
    pub flakes: Vec<Flake>,
    /// Chance of its own, from the seed of the ocean.
    pub(crate) seed: u64,
    pub(crate) next_id: u32,
    pub(crate) ticks: u32,
    /// Flakes that could not begin because there were `MOST` already.
    pub refused: u64,
    /// Matter that animals ate, and that reached the ground.
    pub eaten: f64,
    pub landed: f64,
    /// Trials only: no flakes, and mouths strain the loose matter itself.
    #[serde(default)]
    pub even: bool,
    /// Trials only: who ate how much since this was last emptied.
    #[serde(skip)]
    pub(crate) diary: Option<Vec<(u64, f64)>>,
}

/// Dead matter that a mouth can reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Dish {
    /// By its place in `Snow::flakes`.
    Flake(usize),
    /// The loose matter of the tile, in trials with even food.
    Loose,
}

/// An even number from 0 to 1 that depends on nothing but these. The ocean's own
/// stream of chance is left alone.
fn chance(seed: u64, tick: u32, tile: usize, purpose: u32) -> f32 {
    let mix = |v: u64| {
        let v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        v ^ (v >> 31)
    };
    let when = (u64::from(tick) << 32) | u64::from(purpose);
    let tile = (tile as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (mix(mix(mix(seed) ^ when) ^ tile) >> 40) as f32 / (1u64 << 24) as f32
}

impl Snow {
    pub fn load(&self) -> f64 {
        self.flakes.iter().map(|f| f64::from(f.load)).sum()
    }

    /// One tick. `flow` gives the speed of the water in tiles per second, with
    /// y downwards. Loose matter only moves between tiles and flakes here.
    fn step(
        &mut self,
        living: &mut [[f32; 3]],
        tiles: &[Tile],
        w: usize,
        dt: f32,
        flow: impl Fn(Vec2) -> Vec2,
    ) {
        if self.even {
            return;
        }
        let tile = |at: [f32; 2]| {
            let (x, y) = (at[0].floor(), at[1].floor());
            let inside = x >= 0.0 && y >= 0.0 && x < w as f32;
            let i = inside.then(|| y as usize * w + x as usize)?;
            tiles.get(i)?.kind.is_water().then_some(i)
        };
        self.ticks = self.ticks.wrapping_add(1);
        let grows = self.ticks.is_multiple_of(PAUSE);
        let long = dt * PAUSE as f32;
        let landed = &mut self.landed;
        self.flakes.retain_mut(|f| {
            // A flake sits in water, unless rock came to be there.
            let Some(here) = tile(f.at) else {
                return true;
            };
            if grows {
                let loose = &mut living[here][LOOSE];
                let moved = (*loose * GATHERS - f.load * LEAKS) * long;
                f.load += moved;
                *loose = (*loose - moved).max(0.0);
                if f.load < LEAST {
                    *loose += f.load;
                    return false;
                }
            }
            let speed = flow(Vec2::from(f.at)) + Vec2::new(0.0, SINKS);
            let next = [f.at[0], f.at[1] + speed.y * dt];
            if tile(next).is_some() {
                f.at = next;
            } else if speed.y > 0.0 {
                // It breaks on the ground, so that nobody can sit and wait there.
                living[here][LOOSE] += f.load;
                *landed += f64::from(f.load);
                return false;
            }
            let next = [f.at[0] + speed.x * dt, f.at[1]];
            if tile(next).is_some() {
                f.at = next;
            }
            true
        });
        if !grows {
            return;
        }
        for (i, here) in living.iter_mut().enumerate() {
            let loose = here[LOOSE];
            if loose * FIRST < LEAST || !tiles[i].kind.is_water() {
                continue;
            }
            if chance(self.seed, self.ticks, i, 0) >= STICKS * loose * loose * long {
                continue;
            }
            if self.flakes.len() >= MOST {
                self.refused += 1;
                continue;
            }
            let load = loose * FIRST;
            here[LOOSE] -= load;
            let part = |k| 0.05 + 0.9 * chance(self.seed, self.ticks, i, k);
            let at = [(i % w) as f32 + part(1), (i / w) as f32 + part(2)];
            let id = self.next_id;
            self.next_id += 1;
            self.flakes.push(Flake { id, at, load });
        }
    }

    pub fn new(seed: u64, even: bool) -> Self {
        Self {
            seed,
            even,
            ..default()
        }
    }

    /// The nearest flake within `reach` tiles of a mouth.
    fn nearest(&self, mouth: Vec2, reach: f32) -> Option<usize> {
        let mut best = (reach, None);
        for (i, f) in self.flakes.iter().enumerate() {
            let gap = Vec2::from(f.at).distance(mouth) - f.radius();
            if gap < best.0 && f.load > 0.0 {
                best = (gap, Some(i));
            }
        }
        best.1
    }
}

/// What a mouth in tile `here` can eat of dead matter, if anything.
pub(crate) fn dish(grid: &WorldGrid, here: usize, mouth: Vec2, reach: f32) -> Option<Dish> {
    let plankton = grid.plankton.as_ref()?;
    let snow = plankton.snow.as_ref()?;
    if snow.even {
        return (plankton.living[here][LOOSE] > 0.0).then_some(Dish::Loose);
    }
    snow.nearest(mouth, reach).map(Dish::Flake)
}

/// Eat from it, `most` at most, and of loose matter no more than `share` of the
/// tile. Gives the matter taken.
pub(crate) fn eat(
    grid: &mut WorldGrid,
    meter: &mut Meter,
    (who, here): (u64, usize),
    dish: Dish,
    (share, most): (f32, f32),
) -> f32 {
    let Some(plankton) = &mut grid.plankton else {
        return 0.0;
    };
    let Some(snow) = &mut plankton.snow else {
        return 0.0;
    };
    let (matter, most) = match dish {
        Dish::Flake(i) => (&mut snow.flakes[i].load, most),
        Dish::Loose => {
            let loose = &mut plankton.living[here][LOOSE];
            let strained = *loose * share.min(1.0);
            (loose, strained.min(most))
        }
    };
    let before = *matter;
    *matter = (before - most.max(0.0)).max(0.0);
    let left = *matter;
    let booked = f64::from(before) - f64::from(left);
    snow.eaten += booked;
    if let Some(diary) = &mut snow.diary {
        diary.push((who, booked));
    }
    meter.add(Pool::Loose, "snow eaten", -booked);
    before - left
}

pub(crate) fn install(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        snow_system
            .after(crate::sim::OceanPhase::Animals)
            .run_if(crate::state::sim_active)
            .run_if(|rule: Option<Res<LivingMicrobes>>| rule.is_some_and(|r| r.snow)),
    );
}

fn snow_system(
    mut grid: ResMut<WorldGrid>,
    mut meter: Meter,
    currents: Option<Res<Currents>>,
    settings: Res<Settings>,
    time: Res<Time>,
    mut timings: ResMut<crate::state::SystemTimings>,
) {
    let begun = std::time::Instant::now();
    let (w, h) = (grid.width, grid.height);
    let Some((plankton, tiles)) = grid.plankton_and_tiles().filter(|(p, _)| p.splits) else {
        return;
    };
    let sim = &settings.simulation;
    let snow = plankton.snow.take();
    let mut snow = snow.unwrap_or_else(|| Snow::new(sim.seed, false));
    let world = Vec2::new(sim.world_width, sim.world_height);
    let tile = world / Vec2::new(w as f32, h as f32);
    let flow = |at: Vec2| {
        let pos = Vec2::new(at.x * tile.x - world.x * 0.5, world.y * 0.5 - at.y * tile.y);
        let v = currents.as_ref().map_or(Vec2::ZERO, |c| c.at(pos, world));
        Vec2::new(v.x, -v.y) / tile
    };
    let before = plankton.loose() + snow.load();
    snow.step(&mut plankton.living, tiles, w, time.delta_secs(), flow);
    // Rounding only: matter moves between flakes and water.
    let after = plankton.loose() + snow.load();
    plankton.snow = Some(snow);
    meter.add(Pool::Loose, "snow rounding", after - before);
    timings.record("marine snow", begun.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::TileKind;

    const W: usize = 20;

    /// Water with a floor of rock, this much loose matter everywhere.
    fn tank(loose: f32) -> (Vec<[f32; 3]>, Vec<Tile>) {
        let mut grid = WorldGrid::new(W, W);
        for i in 0..W * W {
            let floor = i / W == W - 1;
            grid.tile_mut(i % W, i / W).kind = if floor {
                TileKind::Stone
            } else {
                TileKind::Water
            };
        }
        let tiles = grid.export_tiles().2.to_vec();
        let living = tiles
            .iter()
            .map(|t| [0.0, 0.0, if t.kind.is_water() { loose } else { 0.0 }]);
        (living.collect(), tiles)
    }

    fn all(snow: &Snow, living: &[[f32; 3]]) -> f64 {
        snow.load() + living.iter().map(|v| f64::from(v[LOOSE])).sum::<f64>()
    }

    #[test]
    fn flakes_gather_sink_and_break_on_the_ground_without_making_matter() {
        let (mut living, tiles) = tank(0.4);
        let mut snow = Snow::default();
        let start = all(&snow, &living);
        for _ in 0..60 * 600 {
            snow.step(&mut living, &tiles, W, 1.0 / 60.0, |_| Vec2::ZERO);
            assert!(snow.flakes.windows(2).all(|f| f[0].id < f[1].id));
        }
        println!("{} flakes, {:.2} landed", snow.flakes.len(), snow.landed);
        assert!(snow.flakes.len() > 10 && snow.landed > 0.0);
        assert_eq!(snow.refused, 0);
        assert!((all(&snow, &living) - start).abs() < 1e-2 * start);
        assert!(living.iter().all(|v| v[LOOSE] >= 0.0));
    }

    #[test]
    fn a_flake_sinks_as_fast_as_divers_measured() {
        let (mut living, tiles) = tank(0.0);
        let mut snow = Snow::default();
        let flake = Flake {
            id: 0,
            at: [5.5, 2.0],
            load: 1.0,
        };
        snow.flakes.push(flake);
        for _ in 0..60 * 60 {
            snow.step(&mut living, &tiles, W, 1.0 / 60.0, |_| Vec2::ZERO);
        }
        let mm = (snow.flakes[0].at[1] - 2.0) * 56.0 / 60.0;
        assert!((mm - 0.86).abs() < 0.02, "{mm}");
    }

    #[test]
    fn a_mouth_empties_the_flake_it_touches_and_no_other() {
        let mut snow = Snow::default();
        for (id, x) in [(0, 3.0), (1, 9.0)] {
            snow.flakes.push(Flake {
                id,
                at: [x, 3.0],
                load: 0.5,
            });
        }
        let mut grid = WorldGrid::new(W, W);
        grid.plankton = Some(crate::plankton::Plankton::barren(W * W));
        grid.plankton.as_mut().unwrap().snow = Some(snow);
        assert_eq!(dish(&grid, 0, Vec2::new(6.0, 3.0), 0.3), None);
        let mouth = Vec2::new(3.1, 3.0);
        for (most, taken) in [(0.2, 0.2), (1.0, 0.3)] {
            let found = dish(&grid, 0, mouth, 0.3).unwrap();
            assert_eq!(found, Dish::Flake(0));
            let got = eat(&mut grid, &mut Meter::default(), (1, 0), found, (1.0, most));
            assert!((got - taken).abs() < 1e-6);
        }
        assert_eq!(dish(&grid, 0, mouth, 0.3), None);
        let snow = grid.plankton.unwrap().snow.unwrap();
        assert_eq!(snow.flakes[1].load, 0.5);
        assert!((snow.eaten - 0.5).abs() < 1e-6);
    }

    /// Oceans with the same water and other seeds get other flakes.
    #[test]
    fn every_ocean_has_its_own_flakes() {
        let places = |seed: u64| {
            let (mut living, tiles) = tank(0.4);
            let mut snow = Snow::new(seed, false);
            for _ in 0..60 * 60 {
                snow.step(&mut living, &tiles, W, 1.0 / 60.0, |_| Vec2::ZERO);
            }
            assert!(snow.flakes.len() > 5);
            snow.flakes.iter().map(|f| f.at[0]).collect::<Vec<_>>()
        };
        assert_eq!(places(1), places(1));
        let (one, two) = (places(1), places(2));
        assert!(one.iter().all(|x| !two.contains(x)));
    }

    /// Noses are a body width ahead of and behind the mouth, as in `sensor_system`.
    #[test]
    fn a_flake_smells_from_as_far_as_a_minute_of_swimming() {
        let (_, tiles) = tank(0.0);
        let mut grid = WorldGrid::new(W, W);
        for (i, tile) in tiles.iter().enumerate() {
            *grid.tile_mut(i % W, i / W) = tile.clone();
        }
        grid.plankton = Some(crate::plankton::Plankton::barren(W * W));
        // Plankton as thick as in the small sea, and one flake.
        let mut scent = vec![0.15; W * W];
        let flake = [10.5, 10.5];
        scent[10 * W + 10] += 0.5;
        let side = 400.0;
        let at = |x: f32| Vec2::new(x * 20.0 - 200.0, 200.0 - flake[1] * 20.0);
        let mut far = 0.0;
        for step in 1..200 {
            let away = step as f32 * 0.5;
            let mouth = at(flake[0] - away / 20.0);
            let smell = |d: f32| grid.dissolved(mouth + Vec2::X * d, side, side, &scent, 0.0);
            let (ahead, behind) = (smell(5.0).unwrap(), smell(-5.0).unwrap());
            if 2.0 * (ahead - behind) / (ahead + behind) > 0.05 {
                far = away;
            }
        }
        println!("noticed {:.0} mm away", far * 2.8);
        assert!((60.0..120.0).contains(&(far * 2.8)), "{far}");
    }
}
