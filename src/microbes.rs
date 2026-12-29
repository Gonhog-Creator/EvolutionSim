//! Heritable microbes, an opt-in rule for a whole ocean.
//!
//! The simple microbes in `sim::microbe_system` are a food background: they
//! pay no upkeep and have no genes. Under `LivingMicrobes` every cell carries
//! genes, pays for what it builds, and splits its own energy between two
//! daughters. Nothing scores a cell. A family grows if its members collect
//! more than they spend before something kills them.
//!
//! With `colonies` on, a sixth gene makes daughters stay attached. Attached
//! cells share energy and move as one body whose push is the sum of theirs and
//! whose drag grows with its radius. Any gain or loss follows from that.
//!
//! With `engulfing` on, a seventh gene builds a mouth out of membrane, and a
//! cell takes in whatever it touches and can wrap itself around. See
//! `docs/origins.md`.
//!
//! With `jobs` on, attached daughters may build themselves by a second budget,
//! which is inherited beside the first. Nothing rewards two kinds of cell.
//!
//! With `chemistry` on, cells live on what the water really holds: vent gas,
//! light with vent gas, or light with water, which makes oxygen. See
//! `docs/research/vent-life.md`.
//!
//! Random numbers come from the world seed, the cell's ID and its age, never
//! from `SimRng`. A cell's luck is then independent of entity order, and a
//! loaded ocean continues exactly.
use crate::genome::{PG_CHEMO_EFFICIENCY, PG_PHOTO_EFFICIENCY, PlantGenome};
use crate::{
    analytics::AnalyticsData,
    components::*,
    config::Settings,
    genome::{Genome, MutationParams},
    journal::CellStep,
    ledger::{
        Meter,
        Pool::{self, Microbial, Nutrient},
    },
    sim::pulse_rank,
    state::{SimStats, SystemTimings},
    world::{LightGrid, Tile, WorldGrid},
};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Shared with the simple microbes: living cells stop dividing at this count.
pub const CELL_CAP: usize = 500;
/// The same with `sizes`. Small cells are many, and food holds hunted ones near
/// 1,000 in a chamber, so this is a stop for the computer's sake.
const SMALL_CELL_CAP: usize = 1500;
/// Energy per second from one unit of light if the whole budget harvests it.
pub(crate) const LIGHT_YIELD: f32 = 0.1;
/// Share of a tile's nutrients an all-uptake cell takes per second.
pub(crate) const UPTAKE: f32 = 0.2;
/// Energy per unit of tile nutrients. Animals grazing a tile get the same.
pub(crate) const NUTRIENT_YIELD: f32 = 12.0;
/// Energy per second spent on staying alive.
pub(crate) const UPKEEP: f32 = 0.05;
/// Extra energy per second for running an all-motor cell.
const MOTOR_COST: f32 = 0.2;
/// World units per second of an all-motor cell.
const MOTOR_SPEED: f32 = 60.0;
/// Budget weight every cell spends on parts that earn nothing.
pub(crate) const HOUSEKEEPING: f32 = 64.0;
/// Turns per second with no sensory signal.
const TUMBLE_RATE: f32 = 0.5;
/// How strongly an all-sensor cell reacts to a relative change in income.
/// Crossing a few percent of a gradient is enough to matter, as in bacteria.
const SENSE_GAIN: f32 = 400.0;
/// Seconds of income a cell remembers.
const MEMORY: f32 = 2.0;
/// Chance per second of dying from causes outside the model.
const HAZARD: f32 = 1.0 / 400.0;
/// Random drift in world units per square root of a second.
const DRIFT: f32 = 1.5;
/// Chance that one gene changes at a division, and the largest change.
const MUTATION: f32 = 0.05;
const MUTATION_STEP: f32 = 24.0;
/// Extra energy per second for the glue of a cell that always stays attached.
const GLUE_COST: f32 = 0.01;
/// Chance per second that a cell without glue lets go of its colony. Cells
/// divide every few hundred seconds, so this must be slow to matter.
const LET_GO: f32 = 0.005;
/// Share of the gap to its colony's mean energy a cell closes per second.
const SHARE_RATE: f32 = 0.2;
/// Chance per second that the stickiest cell takes hold of rock it touches.
/// Real bacteria are first held loosely, and firmly after minutes.
const TAKE_HOLD: f32 = 0.2;
/// How near rock has to be to touch it: the radius of a cell as drawn.
const TOUCH: f32 = 1.5;
/// Width of a cell of `MIDDLE` energy as drawn.
const LOOKS: f32 = 2.0 * TOUCH;
/// World units a second at which a lone cell of `MIDDLE` energy sinks: 0.18 metres
/// in a day of the game, as measured in a small flagellate while it grows
/// (Monochrysis lutheri, BioNumbers 105172). Large diatoms sink over 10.
const SINKING: f32 = 0.18 * 20.0 / crate::currents::TILE_METRES / crate::world::DAY_LENGTH;
/// World units between a daughter and its mother.
const SPACING: f32 = 3.0;
/// Share of a swallowed cell that becomes the eater. Plankton models have used
/// 40% for single-celled eaters. An assumption, inside their range.
const KEPT: f32 = 0.4;
/// Share that comes out undigested, as when animals eat flesh. Respiration
/// takes what is left.
const LEFTOVERS: f32 = 1.0 - crate::budget::FLESH_ABSORBED;
/// Energy per second that an all-mouth cell digests. The richest vent water
/// feeds an all-uptake cell about as fast.
const DIGESTION: f32 = 2.0;
/// Largest difference in genes at which a cell takes another for itself: one
/// mutation. Without it a cell would eat its own daughters.
const SELF: u32 = MUTATION_STEP as u32;
pub const MAX_ENERGY: f32 = 60.0;
/// Energy of a cell of the size that all numbers above are for, the middle of
/// what cells held before size could evolve.
const MIDDLE: f32 = 30.0;
/// With `sizes`, the smallest energy at which a cell can split, and the largest
/// over it. 400 times the volume is 7 times the width. Real cells differ more.
pub(crate) const SMALLEST: f32 = 5.0;
const SPAN: f32 = 400.0;
/// Energy at which a cell splits, for each value of the gene. Every cell asks
/// every tick.
static SPLIT_SIZES: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|gene| SMALLEST * SPAN.powf(gene as f32 / 255.0)));
/// How upkeep, digestion and motor power grow with volume. What plankton eat
/// for their volume falls as volume to the -0.23 (Hansen et al. 1997).
const POWER: f32 = 0.77;
/// Oxygen in mg/L behind one unit of energy in a tile. Plants make as much.
/// It stands for 0.0025 mmol of carbon, which the numbers below share.
pub(crate) const OXYGEN: f32 = 0.08;
/// Hydrogen sulfide for one unit of energy when oxygen burns it. Measured in
/// a vent bacterium: 0.35 carbon fixed for each sulfide.
pub(crate) const BURNT_SULFIDE: f32 = 0.243;
/// Oxygen used by each mg of that sulfide, 1.65 molecules for each one.
pub(crate) const BURNING: f32 = 1.55;
/// Sulfide for one unit of energy without oxygen. Turning it into pyrite and
/// methane frees 74 kJ/mol instead of 829.
const BARE_SULFIDE: f32 = BURNT_SULFIDE * 829.0 / 74.0;
/// Sulfide for one unit of energy caught from light, half a molecule a carbon.
const LIT_SULFIDE: f32 = 0.0425;
/// The same three numbers for hydrogen, on the same scale of energy: 32.75
/// kJ/mol with carbon dioxide, 237 with oxygen, and two molecules a carbon.
const BARE_HYDROGEN: f32 = 0.364;
pub(crate) const BURNT_HYDROGEN: f32 = BARE_HYDROGEN * 32.75 / 237.0;
const LIT_HYDROGEN: f32 = 0.0101;
/// Oxygen used by each mg of hydrogen that burns.
pub(crate) const HYDROGEN_BURNING: f32 = 7.94;
/// Energy from light with sulfide, against light with water. A bacterium that
/// can do both fixed 0.059 and 0.033 carbon for each photon.
const EASY_LIGHT: f32 = 1.8;
/// Share of the pace at which a cell breaks down food without oxygen: about 2
/// of 30 ATP.
const FERMENTING: f32 = 1.0 / 15.0;
/// Oxygen and sulfide in mg/L at which a cell gets half of what it could use.
/// Cells start breathing at about 1% of today's oxygen. The value for sulfide
/// is an assumption.
const HALF: f32 = 0.1;

/// World rule. Off by default, chosen when an ocean is created.
#[derive(Resource, Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LivingMicrobes {
    pub enabled: bool,
    /// Daughters may stay attached.
    #[serde(default)]
    pub colonies: bool,
    /// Cells may take in other cells.
    #[serde(default)]
    pub engulfing: bool,
    /// Cells taken in by others.
    #[serde(default)]
    pub engulfed: u64,
    /// Cells live on the gases and light that are there. No ocean in the menu
    /// uses this yet.
    #[serde(default)]
    pub chemistry: bool,
    /// Cells of a colony may take on a second job. No ocean in the menu uses
    /// this yet.
    #[serde(default)]
    pub jobs: bool,
    /// Cells evolve over a wide range of sizes, and what they can do and must
    /// pay changes with size. No ocean in the menu uses this yet.
    #[serde(default)]
    pub sizes: bool,
    /// The ocean starts without plants, and colonies can grow into them.
    #[serde(default)]
    pub rooting: bool,
    /// Colonies that took root.
    #[serde(default)]
    pub rooted: u64,
    /// Sticky cells hold on to rock they touch, and to what grows there.
    #[serde(default)]
    pub clinging: bool,
    /// Cells are a little heavier than water.
    #[serde(default)]
    pub sinking: bool,
    /// First animals are round clumps that move by cilia, without muscle or fins.
    #[serde(default)]
    pub blobs: bool,
    /// Muscle also squeezes water out behind animals that began that way.
    #[serde(default)]
    pub squeeze: bool,
    /// Animals without jaws swallow what they touch and what fits their mouth,
    /// as cells do. No ocean in the menu uses this yet.
    #[serde(default)]
    pub swallow: bool,
    /// First animals have many forms, made by mutation without selection.
    #[serde(default)]
    pub forms: bool,
    next_id: u64,
    seed: u64,
    pub arrivals: u64,
    pub divisions: u64,
    /// Ran out of energy, whether unfed or grazed.
    pub starved: u64,
    pub accidents: u64,
    /// Divisions refused because the cap on cells was reached.
    pub refused: u64,
    #[serde(default)]
    pub gases: Gases,
    /// Experimental control: cells run on the genes of an unrelated random
    /// cell, while their own genes still mutate and pass on.
    #[cfg(test)]
    #[serde(skip)]
    scrambled: bool,
    /// Control for colonies: attachment follows a random gene at each
    /// generation instead of the inherited one.
    #[cfg(test)]
    #[serde(skip)]
    stick_scrambled: bool,
    /// Control for engulfing: mouths are built and paid for but never close.
    #[cfg(test)]
    #[serde(skip)]
    toothless: bool,
    /// Control for ancestry: an animal gets random genes, not its cell's.
    #[cfg(test)]
    #[serde(skip)]
    pub(crate) unrelated: bool,
    /// Experiment: strength and rhythm genes that every other clump starts with.
    #[cfg(test)]
    #[serde(skip)]
    pub(crate) given: Option<[u8; 2]>,
    /// Control for jobs: cells are told their job and build the first anyway.
    #[cfg(test)]
    #[serde(skip)]
    idle: bool,
    /// Per colony size 1, 2, 3, 4 and more: ticks that cells lived, cells
    /// swallowed, millionths of income a second, divisions, and thousandths of
    /// energy held.
    #[cfg(test)]
    #[serde(skip)]
    by_size: [[u64; 4]; 5],
    /// Control for chemistry: no cell ever learns to split water.
    #[cfg(test)]
    #[serde(skip)]
    unsplit: bool,
}

/// What cells did to the water, in mg/L times tiles.
#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Gases {
    pub oxygen_made: f64,
    pub oxygen_used: f64,
    pub sulfide_used: f64,
    #[serde(default)]
    pub hydrogen_used: f64,
}

impl Gases {
    /// Feed one cell for `dt` seconds. `light` is what its light machinery
    /// would earn from water. Returns energy per second from light and gas.
    fn feed(&mut self, tile: &mut Tile, build: &Build, light: f32, dt: f32) -> [f32; 2] {
        let before = [tile.h2s, tile.h2];
        // Light that takes its electrons from gas, while there is some.
        let wish = light * EASY_LIGHT * (1.0 - build.split) * dt;
        let sulfide = (wish * share(tile.h2s)).min(tile.h2s / LIT_SULFIDE);
        tile.h2s = (tile.h2s - sulfide * LIT_SULFIDE).max(0.0);
        let hydrogen = ((wish - sulfide) * share(tile.h2)).min(tile.h2 / LIT_HYDROGEN);
        tile.h2 = (tile.h2 - hydrogen * LIT_HYDROGEN).max(0.0);
        let easy = sulfide + hydrogen;
        // Gas alone. It enters a cell the way dissolved food does.
        let pace = (build.vent * UPTAKE * dt).min(1.0);
        let mut dark = 0.0;
        for (gas, burning, burnt, bare) in [
            (&mut tile.h2s, BURNING, BURNT_SULFIDE, BARE_SULFIDE),
            (
                &mut tile.h2,
                HYDROGEN_BURNING,
                BURNT_HYDROGEN,
                BARE_HYDROGEN,
            ),
        ] {
            let taken = *gas * pace;
            *gas -= taken;
            let burns = (taken * share(tile.oxygen)).min(tile.oxygen / burning);
            let left = (tile.oxygen - burns * burning).max(0.0);
            self.oxygen_used += f64::from(tile.oxygen - left);
            tile.oxygen = left;
            dark += burns / burnt + (taken - burns) / bare;
        }
        self.sulfide_used += f64::from(before[0] - tile.h2s);
        self.hydrogen_used += f64::from(before[1] - tile.h2);
        // Light that splits water leaves oxygen behind.
        let split = light * build.split * dt;
        let before = tile.oxygen;
        tile.oxygen += split * OXYGEN;
        self.oxygen_made += f64::from(tile.oxygen - before);
        [(easy + split) / dt, dark / dt]
    }

    /// Take up to this much oxygen out of a tile.
    fn breathe(&mut self, tile: &mut Tile, amount: f32) {
        let before = tile.oxygen;
        tile.oxygen = (before - amount).max(0.0);
        self.oxygen_used += f64::from(before - tile.oxygen);
    }
}

/// How well a cell can use something this dilute.
pub(crate) fn share(amount: f32) -> f32 {
    let amount = amount.max(0.0);
    amount / (amount + HALF)
}

impl LivingMicrobes {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..default()
        }
    }

    pub(crate) fn seed(&self) -> u64 {
        self.seed
    }

    fn expressed(&self, cell: &Cell) -> Build {
        #[cfg(test)]
        if self.scrambled {
            let mut luck = Luck::new(self.seed, cell.id, cell.generation, 4);
            return Genes::random(&mut luck, self).build();
        }
        #[cfg(test)]
        if self.stick_scrambled {
            let mut build = cell.genes.build();
            build.stick = Luck::new(self.seed, cell.id, cell.generation, 5).next();
            return build;
        }
        #[cfg(test)]
        if self.idle {
            return cell.genes.build();
        }
        // A cell on its own has to do everything, so it uses the first budget.
        if cell.job && cell.colony != 0 {
            return cell.genes.second().build();
        }
        cell.genes.build()
    }

    fn splits(&self) -> bool {
        #[cfg(test)]
        if self.unsplit {
            return false;
        }
        self.chemistry
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

/// Weights of the parts of a cell, and what it does with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Genes {
    pub light: u8,
    pub uptake: u8,
    pub motor: u8,
    pub sense: u8,
    pub divide: u8,
    /// Chance that daughters stay attached. Always 0 without colonies.
    #[serde(default)]
    pub stick: u8,
    /// Weight of the mouth in the budget. Always 0 without engulfing.
    #[serde(default)]
    pub mouth: u8,
    /// Weight of the parts that live on vent gas. Always 0 without chemistry.
    #[serde(default)]
    pub vent: u8,
    /// How much of the light machinery takes its electrons from water instead
    /// of vent gas. Always 0 without chemistry.
    #[serde(default)]
    pub split: u8,
    /// The six parts of the budget, from light to vent, for the second job.
    #[serde(default)]
    pub second: [u8; 6],
    /// Chance that an attached daughter takes the second job. Always 0
    /// without jobs.
    #[serde(default)]
    pub jobs: u8,
}

/// What the genes build. The six shares and housekeeping add up to one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Build {
    pub light: f32,
    pub uptake: f32,
    pub motor: f32,
    pub sense: f32,
    /// Energy at which the cell splits.
    pub divide: f32,
    /// Chance of staying attached at a division.
    pub stick: f32,
    pub mouth: f32,
    pub vent: f32,
    /// Share of the light machinery that splits water.
    pub split: f32,
}

impl Genes {
    fn parts(&self) -> [u8; 6] {
        [
            self.light,
            self.uptake,
            self.motor,
            self.sense,
            self.mouth,
            self.vent,
        ]
    }

    /// The same cell at its second job.
    fn second(&self) -> Self {
        let [light, uptake, motor, sense, mouth, vent] = self.second;
        Self {
            light,
            uptake,
            motor,
            sense,
            mouth,
            vent,
            ..*self
        }
    }

    pub fn build(&self) -> Build {
        let parts = self.parts();
        let [light, uptake, motor, sense, mouth, vent] = parts.map(f32::from);
        let total = light + uptake + motor + sense + mouth + vent + HOUSEKEEPING;
        Build {
            light: light / total,
            uptake: uptake / total,
            motor: motor / total,
            sense: sense / total,
            divide: 20.0 + f32::from(self.divide) / 255.0 * 35.0,
            stick: f32::from(self.stick) / 255.0,
            mouth: mouth / total,
            vent: vent / total,
            split: f32::from(self.split) / 255.0,
        }
    }

    fn random(luck: &mut Luck, rule: &LivingMicrobes) -> Self {
        let mut byte = || (luck.next() * 256.0) as u8;
        let first = Self {
            // The first cells lived in the dark. Using light comes later.
            light: if rule.chemistry { 0 } else { byte() },
            uptake: byte(),
            motor: byte(),
            sense: byte(),
            divide: byte(),
            stick: if rule.colonies { byte() } else { 0 },
            mouth: if rule.engulfing { byte() } else { 0 },
            vent: if rule.chemistry { byte() } else { 0 },
            split: 0,
            second: [0; 6],
            jobs: 0,
        };
        if !rule.jobs {
            return first;
        }
        // The second budget can only hold what the first one could.
        let open = [
            !rule.chemistry,
            true,
            true,
            true,
            rule.engulfing,
            rule.chemistry,
        ];
        Self {
            second: open.map(|open| if open { byte() } else { 0 }),
            jobs: byte(),
            ..first
        }
    }

    fn mutated(self, luck: &mut Luck, rule: &LivingMicrobes) -> Self {
        let mut change = |gene: u8| {
            if luck.next() < MUTATION {
                let delta = (luck.next() * 2.0 - 1.0) * MUTATION_STEP;
                (f32::from(gene) + delta).round().clamp(0.0, 255.0) as u8
            } else {
                gene
            }
        };
        Self {
            light: change(self.light),
            uptake: change(self.uptake),
            motor: change(self.motor),
            sense: change(self.sense),
            divide: change(self.divide),
            stick: if rule.colonies { change(self.stick) } else { 0 },
            mouth: if rule.engulfing {
                change(self.mouth)
            } else {
                0
            },
            vent: if rule.chemistry { change(self.vent) } else { 0 },
            split: if rule.splits() { change(self.split) } else { 0 },
            second: if rule.jobs {
                let open = [true, true, true, true, rule.engulfing, rule.chemistry];
                let mut parts = self.second;
                for (part, _) in parts.iter_mut().zip(open).filter(|(_, open)| *open) {
                    *part = change(*part);
                }
                parts
            } else {
                [0; 6]
            },
            jobs: if rule.jobs { change(self.jobs) } else { 0 },
        }
    }

    /// How different two cells look to each other.
    fn distance(&self, other: &Self) -> u32 {
        let list = |g: &Self| {
            [
                g.light, g.uptake, g.motor, g.sense, g.divide, g.stick, g.mouth, g.vent, g.split,
            ]
            .map(u32::from)
        };
        let (own, other) = (list(self), list(other));
        own.iter().zip(other).map(|(a, b)| a.abs_diff(b)).sum()
    }

    /// The way of life that feeds most of this cell, where chemistry decides.
    fn step(&self) -> Option<CellStep> {
        if self.light > self.uptake.max(self.vent) {
            let water = self.split > 127;
            Some(if water {
                CellStep::Water
            } else {
                CellStep::Light
            })
        } else {
            (self.vent > self.uptake).then_some(CellStep::Gas)
        }
    }

    /// Whether light and vent gas feed most of this cell, not matter that
    /// others made.
    pub fn makes_food(&self) -> bool {
        let made = u32::from(self.light) + u32::from(self.vent);
        made > u32::from(self.uptake) + u32::from(self.mouth)
    }

    pub fn kind(&self) -> MicrobeType {
        if self.light >= self.uptake.max(self.vent) {
            MicrobeType::Photosynthetic
        } else {
            MicrobeType::Nutrient
        }
    }

    pub fn color(&self) -> Color {
        let b = self.build();
        let feeding = (b.light + b.uptake + b.vent).max(1e-3);
        let green = b.light / feeding;
        // Motile cells are paler.
        let pale = b.motor * 0.6;
        let mix = |orange: f32, leaf: f32| {
            let base = orange + (leaf - orange) * green;
            base + (1.0 - base) * pale
        };
        let [red, green, blue] = [mix(0.85, 0.2), mix(0.55, 0.8), mix(0.15, 0.2)];
        // Eaters are rose.
        let rose = |own: f32, rose: f32| own + (rose - own) * (b.mouth * 2.0).min(1.0);
        Color::srgb(rose(red, 0.95), rose(green, 0.35), rose(blue, 0.55))
    }
}

/// A cell's heritable and remembered state. Everything here is saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub id: u64,
    pub parent: u64,
    /// ID of the arrival this family descends from.
    pub root: u64,
    pub generation: u32,
    /// Cells with the same number are attached. 0 is a cell on its own.
    #[serde(default)]
    pub colony: u64,
    pub genes: Genes,
    /// Ticks since this cell formed.
    pub age: u32,
    heading: f32,
    /// Running average of income per second.
    memory: f32,
    /// Seconds until the last meal is digested.
    #[serde(default)]
    pub busy: f32,
    /// Told to do the second job, which it does while it is attached.
    #[serde(default)]
    pub job: bool,
    /// Holds on to rock.
    #[serde(default)]
    pub held: bool,
    /// Kept in place, by its own hold or by that of its colony.
    #[serde(default)]
    pub moored: bool,
}

impl Cell {
    /// A cell to look at, outside any ocean.
    pub fn sample(id: u64, genes: Genes) -> Self {
        Self {
            id,
            parent: 0,
            root: id,
            generation: 0,
            colony: 0,
            genes,
            age: 0,
            heading: 0.0,
            memory: 0.0,
            busy: 0.0,
            job: false,
            held: false,
            moored: false,
        }
    }

    /// A damaged record is dropped, and the microbe counts as a new arrival.
    pub(crate) fn from_save(cell: Option<Self>) -> Option<Self> {
        cell.filter(|c| c.heading.is_finite() && c.memory.is_finite() && c.busy.is_finite())
    }
}

/// Genes for the body of an animal and for that of a plant, carried by a cell.
/// It uses only one of them itself: the temperature it is made for.
/// They copy and mutate at each division like the cell's own. An animal that
/// grows from the cell inherits them, so animals descend from their cells, and
/// plants do as well under `LivingMicrobes::rooting`.
#[derive(Component, Debug, Clone)]
pub struct BodyGenes(pub Genome, pub PlantGenome);

impl BodyGenes {
    /// The first of its family.
    pub(crate) fn first(luck: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(luck);
        Self(Genome::from_rng(&mut rng), PlantGenome::from_rng(&mut rng))
    }

    /// The same, where first animals have many forms. The dice for that are its
    /// own, so they change nothing else.
    fn first_of(luck: u64, forms: bool) -> Self {
        let mut first = Self::first(luck);
        if forms {
            let mut rng = ChaCha8Rng::seed_from_u64(luck ^ 0x0066_6f72_6d73);
            first.0.drift(&mut rng, crate::genome::FORMING);
        }
        first
    }

    fn mutated(&self, rng: &mut ChaCha8Rng, jointed: bool) -> Self {
        // As rare as a change in the genes that a cell does use.
        let params = MutationParams {
            bit_flips: u32::from(rng.random::<f32>() < MUTATION),
            field_gauss_prob: MUTATION,
            diet_mutation_prob: MUTATION,
            ..default()
        };
        let mut genome = self.0.mutate(rng, params.clone());
        if jointed {
            genome.mutate_links(rng, params);
        }
        Self(genome, self.1.clone())
    }

    /// The plant genes have dice of their own, so they change nothing else.
    fn with_plant_changed(mut self, luck: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(luck);
        self.1 = self.1.mutate(&mut rng, 8.0, MUTATION);
        self
    }

    /// The plant that a colony with these cells grows into. It keeps their
    /// machinery for light, and for vent gas where cells have any.
    pub(crate) fn plant(&self, cell: &Genes, chemistry: bool) -> PlantGenome {
        let mut plant = self.1.clone();
        plant.bytes[PG_PHOTO_EFFICIENCY] = cell.light;
        if chemistry {
            plant.bytes[PG_CHEMO_EFFICIENCY] = cell.vent;
        }
        plant
    }

    /// A cell whose body genes were damaged gets those of a new family.
    pub(crate) fn from_save(body: Option<&[u8]>, plant: Option<Vec<u8>>, cell: &Cell) -> Self {
        let mut genes = Self::first(pulse_rank(cell.id));
        if let Some(body) = body.and_then(Genome::from_bytes) {
            genes.0 = body;
        }
        if let Some(bytes) = plant.filter(|p| p.len() == genes.1.bytes.len()) {
            genes.1 = PlantGenome { bytes };
        }
        genes
    }
}

/// Numbers in [0, 1) fixed by a seed, a cell and a moment.
pub(crate) struct Luck(u64);

impl Luck {
    pub(crate) fn new(seed: u64, id: u64, age: u32, salt: u64) -> Self {
        let place = pulse_rank(seed ^ pulse_rank(id.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
        Self(pulse_rank(place ^ (u64::from(age) << 8) ^ salt))
    }

    pub(crate) fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        (pulse_rank(self.0) >> 40) as f32 / (1u64 << 24) as f32
    }
}

const STEP: u64 = 1;
const BIRTH: u64 = 2;
const SPLIT: u64 = 3;
const BODY: u64 = 6;
const PLANT: u64 = 7;
const HOLD: u64 = 9;
pub(crate) const ROOT: u64 = 8;

/// What size does to a cell, each as a multiple of a cell of `MIDDLE` energy.
/// Energy stands for volume.
#[derive(Clone, Copy)]
pub(crate) struct Bulk {
    /// Radius. Food that diffuses to a ball arrives in proportion to it.
    pub wide: f32,
    /// Outline, which catches light and holds glue.
    pub area: f32,
    /// Upkeep, digestion and motor.
    pub power: f32,
    /// Speed at that motor power against the drag on a small ball, which is
    /// radius times speed. Power is drag times speed.
    speed: f32,
}

impl Bulk {
    pub fn new(energy: f32, on: bool) -> Self {
        if !on {
            return Self {
                wide: 1.0,
                area: 1.0,
                power: 1.0,
                speed: 1.0,
            };
        }
        let volume = (energy / MIDDLE).max(1e-3);
        let (wide, power) = (volume.cbrt(), volume.powf(POWER));
        Self {
            wide,
            area: wide * wide,
            power,
            speed: (power / wide).sqrt(),
        }
    }
}

/// Turns per second. Rising income postpones a turn and falling income
/// hastens it. The cell knows its own income now and recently, and no place.
fn tumble_rate(sense: f32, income: f32, memory: f32) -> f32 {
    let change = (income - memory) / (income + memory).max(1e-4);
    TUMBLE_RATE * (-SENSE_GAIN * sense * change).clamp(-3.0, 3.0).exp()
}

fn image(kind: MicrobeType, textures: &CreatureTextures) -> Handle<Image> {
    match kind {
        MicrobeType::Nutrient => textures.microbe_chemotroph.clone(),
        MicrobeType::Photosynthetic => textures.microbe_phototroph.clone(),
    }
}

/// The bundle every living cell is spawned or restored with.
pub(crate) fn cell_bundle(
    cell: Cell,
    body: BodyGenes,
    pos: Vec2,
    velocity: Vec2,
    energy: f32,
    image: Handle<Image>,
) -> impl Bundle {
    let kind = cell.genes.kind();
    (
        Microbe,
        kind,
        cell,
        body,
        Position(pos),
        Velocity(velocity),
        Energy {
            current: energy,
            max: MAX_ENERGY,
        },
        Sprite {
            image,
            color: cell.genes.color(),
            custom_size: Some(Vec2::splat(LOOKS)),
            ..default()
        },
        Transform::from_translation(pos.extend(0.5)),
        BoundingBox {
            half_w: 1.5,
            half_h: 1.5,
        },
        DespawnOnExit(crate::state::AppState::InGame),
    )
}

/// Give genes to microbes placed by the shared arrival rules. Weights are
/// random except that the larger feeding weight suits the arrival's site.
#[allow(clippy::type_complexity)]
pub(crate) fn attach_cells(
    mut commands: Commands,
    rule: Option<ResMut<LivingMicrobes>>,
    settings: Res<Settings>,
    textures: Res<CreatureTextures>,
    arrivals: Query<
        (Entity, &MicrobeType, &Position, &Velocity, &Energy),
        (With<Microbe>, Without<Cell>),
    >,
) {
    let Some(mut rule) = rule.filter(|r| r.enabled) else {
        return;
    };
    for (entity, kind, pos, vel, energy) in &arrivals {
        if rule.next_id == 0 {
            rule.seed = settings.simulation.seed;
        }
        let id = rule.id();
        rule.arrivals += 1;
        let mut luck = Luck::new(rule.seed, id, 0, BIRTH);
        let mut genes = Genes::random(&mut luck, &rule);
        if !rule.chemistry && genes.kind() != *kind {
            std::mem::swap(&mut genes.light, &mut genes.uptake);
        }
        let cell = Cell {
            id,
            parent: 0,
            root: id,
            generation: 0,
            colony: 0,
            genes,
            age: 0,
            heading: luck.next() * std::f32::consts::TAU,
            memory: 0.0,
            busy: 0.0,
            job: false,
            held: false,
            moored: false,
        };
        commands.entity(entity).insert(cell_bundle(
            cell,
            BodyGenes::first_of(Luck::new(rule.seed, id, 0, BODY).0, rule.forms),
            pos.0,
            vel.0,
            energy.current,
            image(cell.genes.kind(), &textures),
        ));
    }
}

/// What the members of one colony do together during a tick.
#[derive(Default, Clone, Copy)]
pub(crate) struct Body {
    count: u32,
    energy: f32,
    push: Vec2,
    kick: Vec2,
    step: Vec2,
    blocked: [bool; 2],
    /// One of its cells holds on to rock.
    held: bool,
}

type CellParts = (
    Entity,
    &'static mut Cell,
    &'static mut Position,
    &'static mut Velocity,
    &'static mut Energy,
    &'static mut MicrobeType,
    &'static mut Sprite,
);

/// Speed at which a lump of cells sinks, given its volume in cells of `MIDDLE`
/// energy. Weight over drag grows with the square of the radius (Stokes).
fn sinks(volume: f32) -> f32 {
    SINKING * volume.max(1e-3).powf(2.0 / 3.0)
}

/// Carry each colony along rigidly. Pushes add up as vectors, so members that
/// disagree cancel. Drag grows with radius, and the radius of a flat patch
/// with the square root of its cell count. A lone cell's rules are the case of
/// one member. A wall that stops one member stops them all.
fn move_bodies(
    cells: &mut Query<CellParts>,
    bodies: &mut HashMap<u64, Body>,
    grid: &WorldGrid,
    size: Vec2,
    dt: f32,
    (sinking, sizes): (bool, bool),
) {
    if bodies.is_empty() {
        return;
    }
    for body in bodies.values_mut() {
        let count = body.count as f32;
        body.push /= count.sqrt();
        // The kicks of n cells add up to a kick of size sqrt(n). A patch
        // diffuses as one over its radius, so its kick is n^(-1/4).
        let kick = body.kick * count.powf(-0.75);
        body.step = body.push * dt + kick * DRIFT * dt.sqrt();
        if sinking {
            let volume = if sizes { body.energy / MIDDLE } else { count };
            body.step.y -= sinks(volume) * dt;
        }
        if body.held {
            (body.push, body.step) = (Vec2::ZERO, Vec2::ZERO);
        }
    }
    let half = size / 2.0;
    for (_, cell, pos, ..) in cells.iter() {
        if let Some(body) = bodies.get_mut(&cell.colony) {
            for (axis, step) in [Vec2::X, Vec2::Y].into_iter().enumerate() {
                let next = pos.0 + body.step * step;
                body.blocked[axis] |=
                    next.clamp(-half, half) != next || grid.is_blocked_at(next, size.x, size.y);
            }
        }
    }
    for (_, mut cell, mut pos, mut vel, ..) in cells.iter_mut() {
        if let Some(body) = bodies.get(&cell.colony) {
            vel.0 = body.push;
            let free = body.blocked.map(|b| f32::from(u8::from(!b)));
            pos.0 += body.step * Vec2::from_array(free);
            if body.blocked[0] || body.blocked[1] {
                // Every member turns away by the same angle.
                cell.heading = (cell.heading + 2.4) % std::f32::consts::TAU;
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn living_microbe_system(
    mut meter: Meter,
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    rule: Option<ResMut<LivingMicrobes>>,
    light: Res<LightGrid>,
    textures: Res<CreatureTextures>,
    mut grid: ResMut<WorldGrid>,
    mut stats: ResMut<SimStats>,
    mut analytics: Option<ResMut<AnalyticsData>>,
    mut cells: Query<CellParts>,
    mut crowd: Local<HashMap<(usize, usize), u32>>,
    mut ready: Local<Vec<(u64, Entity)>>,
    mut bodies: Local<HashMap<u64, Body>>,
    (mut asleep, budget, mut timings): (
        Query<&mut BodyGenes>,
        crate::budget::Budget,
        Option<ResMut<SystemTimings>>,
    ),
    jointed: Option<Res<crate::jointed::JointedWorld>>,
) {
    let began = std::time::Instant::now();
    let jointed = jointed.is_some_and(|j| j.0);
    let feels = budget.cell_warmth();
    let Some(mut rule) = rule.filter(|r| r.enabled) else {
        return;
    };
    let dt = time.delta_secs();
    let (width, height) = (
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let half = Vec2::new(width, height) / 2.0;
    crowd.clear();
    bodies.clear();
    for (_, cell, pos, _, energy, ..) in &cells {
        if cell.colony != 0 {
            let body = bodies.entry(cell.colony).or_default();
            body.count += 1;
            body.energy += energy.current;
            body.held |= cell.held;
        }
        *crowd
            .entry(grid.world_to_tile(pos.0, width, height))
            .or_default() += 1;
    }
    #[cfg(test)]
    for (_, cell, ..) in &cells {
        let count = bodies.get(&cell.colony).map_or(1, |b| b.count);
        rule.by_size[0][count.clamp(1, 4) as usize - 1] += 1;
    }
    ready.clear();
    let mut living = 0;
    for (entity, mut cell, mut pos, mut vel, mut energy, _, mut sprite) in &mut cells {
        let mut build = rule.expressed(&cell);
        let bulk = Bulk::new(energy.current, rule.sizes);
        if rule.sizes {
            build.divide = SPLIT_SIZES[usize::from(cell.genes.divide)];
            energy.max = MAX_ENERGY.max(build.divide * 1.1);
            let width = LOOKS * bulk.wide;
            let drawn = sprite.custom_size.map_or(0.0, |s| s.x);
            // Redrawn only when the eye could tell.
            if (width - drawn).abs() > 0.05 * width {
                sprite.custom_size = Some(Vec2::splat(width));
            }
        }
        let mut luck = Luck::new(rule.seed, cell.id, cell.age, STEP);
        cell.age += 1;
        let (tx, ty) = grid.world_to_tile(pos.0, width, height);
        let sharing = crowd.get(&(tx, ty)).copied().unwrap_or(1).max(1);

        let start = energy.current;
        // Neighbors in a tile split its light. Nutrients run out by themselves.
        let bright: f32 = light.light(tx, ty).spectrum.bands.iter().sum();
        let tile = grid.tile_mut(tx, ty);
        // Everything a cell does slows in water it is not made for, and its
        // upkeep follows the warmth, as in animals.
        let mut upkeep = UPKEEP * bulk.power;
        if feels && let Ok(genes) = asleep.get(entity) {
            let liking = genes.0.thermal_pref();
            let vigor = crate::budget::vigor(tile.temperature, liking);
            upkeep *= crate::budget::warmth(tile.temperature, liking);
            build.light *= vigor;
            build.uptake *= vigor;
            build.vent *= vigor;
            build.motor *= vigor;
        }
        let pace = if rule.chemistry {
            FERMENTING + (1.0 - FERMENTING) * share(tile.oxygen)
        } else {
            1.0
        };
        let cleared = (build.uptake * UPTAKE * pace * bulk.wide * dt).min(1.0);
        let split = grid.loose_mut(tx, ty).is_some();
        let (pool, food) = match split {
            true => (Pool::Loose, grid.loose_mut(tx, ty).unwrap()),
            false => (Nutrient, &mut grid.tile_mut(tx, ty).nutrients),
        };
        let taken = *food * cleared;
        let before = *food;
        *food -= taken;
        meter.change(pool, "microbial uptake", before, *food);
        let tile = grid.tile_mut(tx, ty);
        let mut light_rate = build.light * bright * LIGHT_YIELD * bulk.area / sharing as f32;
        let mut gas_rate = 0.0;
        let uptake = taken * NUTRIENT_YIELD;
        let glue = GLUE_COST * build.stick * bulk.area;
        let motor = MOTOR_COST * build.motor * bulk.power;
        if rule.chemistry {
            build.vent *= bulk.wide;
            [light_rate, gas_rate] = rule.gases.feed(tile, &build, light_rate, dt);
            // What a cell spends it burns, as far as there is oxygen.
            let burning = OXYGEN * (upkeep + motor + glue) * dt * share(tile.oxygen);
            rule.gases.breathe(tile, burning);
        }
        if split {
            // Light and gas give energy only as far as there are minerals to
            // build with. What is burnt gives its minerals back.
            let wanted = (light_rate + gas_rate) * dt / NUTRIENT_YIELD;
            let built = wanted.min(tile.nutrients);
            if built < wanted {
                light_rate *= built / wanted;
                gas_rate *= built / wanted;
            }
            let start = tile.nutrients;
            tile.nutrients = (start - built).max(0.0);
            meter.change(Nutrient, "cell growth", start, tile.nutrients);
            let before = tile.nutrients;
            let raw = before + (upkeep + motor + glue) * dt / NUTRIENT_YIELD;
            tile.nutrients = raw.min(before.max(1.0));
            meter.credit(Nutrient, "cell breath", before, raw, tile.nutrients);
        }
        let income = light_rate + uptake / dt + gas_rate;
        #[cfg(test)]
        {
            let k = bodies.get(&cell.colony).map_or(1, |b| b.count).clamp(1, 4) as usize - 1;
            rule.by_size[2][k] += (income * 1e6) as u64;
            rule.by_size[4][k] += (start * 1e3) as u64;
        }
        energy.current += (income - upkeep - motor - glue) * dt;
        let sources = [light_rate, uptake, gas_rate];
        meter.cell_budget(start, dt, sources, [upkeep, motor, glue]);
        // Every member closes the same share of its gap to the mean, so what
        // one gives the others receive.
        if let Some(body) = bodies.get(&cell.colony) {
            let mean = body.energy / body.count as f32;
            let before = energy.current;
            energy.current += (mean - start) * (SHARE_RATE * dt).min(1.0);
            let side = if energy.current < before {
                "share out"
            } else {
                "share in"
            };
            meter.change(Microbial, side, before, energy.current);
        }
        let uncapped = energy.current;
        energy.current = energy.current.min(energy.max);
        meter.change(Microbial, "capacity", uncapped, energy.current);
        let spare = uncapped - energy.current;
        if split && spare > 0.0 {
            grid.leave_edible(&mut meter, (tx, ty), "cell overflow", spare);
        }
        if energy.current <= 0.0 || luck.next() < HAZARD * dt {
            if energy.current <= 0.0 {
                meter.change(Microbial, "starvation debt", energy.current, 0.);
                rule.starved += 1;
            } else {
                meter.change(Microbial, "accident", energy.current, 0.);
                grid.leave_edible(&mut meter, (tx, ty), "cell remains", energy.current);
                rule.accidents += 1;
            }
            commands.entity(entity).despawn();
            continue;
        }
        living += 1;

        if cell.age == 1 {
            cell.memory = income;
        }
        if luck.next() < tumble_rate(build.sense, income, cell.memory) * dt {
            cell.heading = luck.next() * std::f32::consts::TAU;
        }
        cell.memory += (income - cell.memory) * (dt / MEMORY).min(1.0);

        if rule.clinging {
            // The glue that holds cells together holds rock as well.
            let mut luck = Luck::new(rule.seed, cell.id, cell.age, HOLD);
            cell.held = grid.touches_rock(pos.0, TOUCH, width, height)
                && if cell.held {
                    luck.next() >= LET_GO * (1.0 - build.stick) * dt
                } else {
                    luck.next() < TAKE_HOLD * build.stick * dt
                };
            // All of a colony is kept or carried, also when one of its cells
            // has only just taken hold.
            cell.moored = match bodies.get(&cell.colony) {
                Some(body) => body.held,
                None => cell.held,
            };
        }
        let swim = Vec2::from_angle(cell.heading) * MOTOR_SPEED * build.motor * bulk.speed;
        let kick =
            Vec2::new(luck.next() - 0.5, luck.next() - 0.5) * 12f32.sqrt() / bulk.wide.sqrt();
        let mut step = swim * dt + kick * DRIFT * dt.sqrt();
        if rule.sinking {
            let volume = if rule.sizes { start / MIDDLE } else { 1.0 };
            step.y -= sinks(volume) * dt;
        }
        // A body of cells moves after all of them have pushed.
        if let Some(body) = bodies.get_mut(&cell.colony) {
            body.push += swim;
            body.kick += kick;
            if luck.next() < LET_GO * (1.0 - build.stick) * dt {
                cell.colony = 0;
            }
        } else if cell.moored {
            vel.0 = Vec2::ZERO;
        } else {
            vel.0 = swim;
            for step in [Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y)] {
                let next = (pos.0 + step).clamp(-half, half);
                if grid.is_blocked_at(next, width, height) {
                    // Bumping into something also turns the cell.
                    cell.heading = luck.next() * std::f32::consts::TAU;
                } else {
                    pos.0 = next;
                }
            }
        }
        if energy.current >= build.divide {
            ready.push((Luck::new(rule.seed, cell.id, cell.age, SPLIT).0, entity));
        }
    }

    let weight = (rule.sinking, rule.sizes);
    move_bodies(
        &mut cells,
        &mut bodies,
        &grid,
        Vec2::new(width, height),
        dt,
        weight,
    );

    // When few places are free, lots decide who divides, not entity order.
    let cap = if rule.sizes { SMALL_CELL_CAP } else { CELL_CAP };
    let room = cap.saturating_sub(living);
    ready.sort_unstable();
    rule.refused += ready.len().saturating_sub(room) as u64;
    for &(rank, entity) in ready.iter().take(room) {
        let Ok((_, mut cell, pos, vel, mut energy, mut kind, mut sprite)) = cells.get_mut(entity)
        else {
            continue;
        };
        let mut luck = Luck(rank);
        let before = energy.current;
        energy.current /= 2.0;
        meter.change(Microbial, "division parent", before, energy.current);
        let stick = rule.expressed(&cell).stick;
        #[cfg(test)]
        {
            let count = bodies.get(&cell.colony).map_or(1, |b| b.count);
            rule.by_size[3][count.clamp(1, 4) as usize - 1] += 1;
        }
        if let Some(analytics) = &mut analytics {
            let journal = &mut analytics.journal;
            if let Some(step) = cell.genes.step().filter(|_| rule.chemistry) {
                journal.cell_step(step, cell.root);
            }
            journal.cell_born(cell.generation + 1, cell.root);
        }
        let mut daughter = Cell {
            id: rule.id(),
            parent: cell.id,
            root: cell.root,
            generation: cell.generation + 1,
            colony: 0,
            genes: cell.genes.mutated(&mut luck, &rule),
            age: 0,
            heading: luck.next() * std::f32::consts::TAU,
            memory: 0.0,
            busy: 0.0,
            job: false,
            held: false,
            moored: false,
        };
        let Ok(mut body) = asleep.get_mut(entity) else {
            continue;
        };
        // Both halves are new cells. The one that keeps the ID also mutates.
        let mut rng = ChaCha8Rng::seed_from_u64(pulse_rank(rank ^ BODY));
        let daughter_body = body
            .mutated(&mut rng, jointed)
            .with_plant_changed(pulse_rank(rank ^ PLANT));
        *body = body
            .mutated(&mut rng, jointed)
            .with_plant_changed(pulse_rank(!rank ^ PLANT));
        cell.genes = cell.genes.mutated(&mut luck, &rule);
        cell.generation += 1;
        *kind = cell.genes.kind();
        sprite.color = cell.genes.color();
        sprite.image = image(*kind, &textures);
        let mut place = pos.0;
        let apart = Bulk::new(energy.current, rule.sizes).wide;
        if rule.colonies && luck.next() < stick {
            if cell.colony == 0 {
                cell.colony = rule.id();
            }
            daughter.colony = cell.colony;
            daughter.moored = cell.moored;
            daughter.job = rule.jobs && luck.next() * 255.0 < f32::from(cell.genes.jobs);
            let beside =
                pos.0 + Vec2::from_angle(luck.next() * std::f32::consts::TAU) * SPACING * apart;
            let inside = beside.clamp(-half, half) == beside;
            if inside && !grid.is_blocked_at(beside, width, height) {
                place = beside;
            }
        }
        commands.spawn(cell_bundle(
            daughter,
            daughter_body,
            place,
            vel.0,
            energy.current,
            image(daughter.genes.kind(), &textures),
        ));
        meter.change(Microbial, "division daughter", 0., energy.current);
        rule.divisions += 1;
        stats.biogenesis += 1;
    }
    if let Some(timings) = &mut timings {
        timings.record("cells", began.elapsed());
    }
}

/// One cell as others meet it.
#[derive(Clone, Copy)]
pub(crate) struct Meeting {
    x: f32,
    id: u64,
    entity: Entity,
    pos: Vec2,
    energy: f32,
    colony: u64,
    genes: Genes,
    mouth: f32,
    busy: bool,
    eaten: bool,
}

/// 0 for a cell on its own, up to 3 for a colony of four or more.
#[cfg(test)]
fn class(line: &[Meeting], colony: u64) -> usize {
    if colony == 0 {
        return 0;
    }
    let count = line.iter().filter(|c| c.colony == colony).count();
    count.clamp(1, 4) - 1
}

/// Cells take in what they touch. A cell wraps around prey no bigger than
/// itself, so everything attached to the prey counts. Nothing here favors
/// staying together: a pair is simply more to swallow.
#[allow(clippy::too_many_arguments)]
pub(crate) fn engulf_system(
    mut meter: Meter,
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    rule: Option<ResMut<LivingMicrobes>>,
    mut grid: ResMut<WorldGrid>,
    mut analytics: Option<ResMut<AnalyticsData>>,
    mut cells: Query<(Entity, &mut Cell, &Position, &mut Energy)>,
    mut line: Local<Vec<Meeting>>,
    mut whole: Local<HashMap<u64, f32>>,
    mut hungry: Local<Vec<usize>>,
    mut timings: Option<ResMut<SystemTimings>>,
) {
    let began = std::time::Instant::now();
    let Some(mut rule) = rule.filter(|r| r.engulfing) else {
        return;
    };
    let dt = time.delta_secs();
    line.clear();
    whole.clear();
    for (entity, mut cell, pos, energy) in &mut cells {
        if cell.busy > 0.0 {
            cell.busy = (cell.busy - dt).max(0.0);
        }
        if cell.colony != 0 {
            *whole.entry(cell.colony).or_default() += energy.current;
        }
        line.push(Meeting {
            x: pos.0.x,
            id: cell.id,
            entity,
            pos: pos.0,
            energy: energy.current,
            colony: cell.colony,
            genes: cell.genes,
            mouth: rule.expressed(&cell).mouth,
            busy: cell.busy > 0.0,
            eaten: false,
        });
    }
    // Sorted from left to right, so that a cell only looks at its neighbors.
    line.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then(a.id.cmp(&b.id)));
    hungry.clear();
    hungry.extend((0..line.len()).filter(|&i| !line[i].busy && line[i].mouth > 0.0));
    // The biggest go first, and may take a smaller one that is hungry too.
    hungry.sort_unstable_by(|&a, &b| {
        let (a, b) = (&line[a], &line[b]);
        b.energy.total_cmp(&a.energy).then(a.id.cmp(&b.id))
    });
    for &i in hungry.iter() {
        let eater = line[i];
        if eater.eaten {
            continue;
        }
        let (genes, mouth) = (eater.genes, eater.mouth);
        #[cfg(test)]
        if rule.toothless {
            continue;
        }
        // The more of its skin is mouth, the more of a touch counts.
        // A small cell can only be touched from closer by.
        let bulk = Bulk::new(eater.energy, rule.sizes);
        let reach = SPACING * mouth * bulk.wide;
        let sizes = rule.sizes;
        let touch =
            |c: &Meeting| SPACING * mouth * 0.5 * (bulk.wide + Bulk::new(c.energy, sizes).wide);
        let size = |c: &Meeting| whole.get(&c.colony).copied().unwrap_or(c.energy);
        let left = line[..i].iter().enumerate().rev();
        let right = line.iter().enumerate().skip(i + 1);
        let prey = left
            .take_while(|(_, c)| eater.x - c.x <= reach)
            .chain(right.take_while(|(_, c)| c.x - eater.x <= reach))
            .filter(|(_, c)| {
                !c.eaten
                    && (c.colony == 0 || c.colony != eater.colony)
                    && size(c) < eater.energy
                    && c.pos.distance_squared(eater.pos) <= touch(c).powi(2)
                    && genes.distance(&c.genes) > SELF
            })
            .min_by(|(_, a), (_, b)| {
                let away = |c: &Meeting| c.pos.distance_squared(eater.pos);
                away(a).total_cmp(&away(b)).then(a.id.cmp(&b.id))
            })
            .map(|(j, _)| j);
        let Some(j) = prey else { continue };
        let (colony, mut meal) = (line[j].colony, 0.0);
        #[cfg(test)]
        {
            let k = class(&line, colony);
            let lost = line.iter().filter(|c| c.colony == colony).count() as u64;
            rule.by_size[1][k] += if colony == 0 { 1 } else { lost };
        }
        for k in 0..line.len() {
            if k == j || (colony != 0 && line[k].colony == colony) {
                if line[k].eaten {
                    continue;
                }
                line[k].eaten = true;
                meal += line[k].energy;
                meter.change(Microbial, "engulfed", line[k].energy, 0.0);
                commands.entity(line[k].entity).despawn();
                rule.engulfed += 1;
            }
        }
        let Ok((_, mut cell, pos, mut energy)) = cells.get_mut(eater.entity) else {
            continue;
        };
        cell.busy = meal / (DIGESTION * mouth * bulk.power);
        if let Some(analytics) = &mut analytics {
            analytics.journal.cell_step(CellStep::Meal, cell.root);
        }
        let (before, raw) = (energy.current, energy.current + meal * KEPT);
        energy.current = raw.min(energy.max);
        meter.credit(Microbial, "engulfing", before, raw, energy.current);
        line[i].energy = energy.current;
        let sim = &settings.simulation;
        let (x, y) = grid.world_to_tile(pos.0, sim.world_width, sim.world_height);
        if grid.tile(x, y).kind.is_water() {
            let left = meal * LEFTOVERS;
            let split = grid.leave_edible(&mut meter, (x, y), "microbial leftovers", left);
            let tile = grid.tile_mut(x, y);
            let before = tile.nutrients;
            // Edible scraps stay loose, and what digestion burnt is mineral.
            let (cause, share) = match split {
                true => ("cell breath", 1.0 - KEPT - LEFTOVERS),
                false => ("microbial leftovers", LEFTOVERS),
            };
            let raw = before + meal * share / NUTRIENT_YIELD;
            tile.nutrients = raw.min(1.0);
            meter.credit(Nutrient, cause, before, raw, tile.nutrients);
        }
    }
    if let Some(timings) = &mut timings {
        timings.record("cells eating", began.elapsed());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::world::flags;

    const DT: f32 = 1.0 / 60.0;

    pub(crate) fn genes(light: u8, uptake: u8, motor: u8, sense: u8) -> Genes {
        Genes {
            light,
            uptake,
            motor,
            sense,
            divide: 255,
            stick: 0,
            second: [0; 6],
            jobs: 0,
            mouth: 0,
            vent: 0,
            split: 0,
        }
    }

    /// A square of open, dark, empty water with rows of air above it.
    pub(crate) fn chamber(side: usize, seed: u64) -> App {
        let mut settings = Settings::default();
        settings.simulation.seed = seed;
        settings.simulation.world_tiles_width = side;
        settings.simulation.world_tiles_height = side;
        settings.simulation.world_width = side as f32 * 20.0;
        settings.simulation.world_height = side as f32 * 20.0;
        let mut app = App::new();
        app.insert_resource(settings)
            .insert_resource(WorldGrid::new(side, side))
            .insert_resource(LightGrid::new(side, side))
            .insert_resource(LivingMicrobes::new(true))
            .insert_resource(CreatureTextures {
                body: default(),
                segment: default(),
                tail: default(),
                fin: default(),
                microbe: default(),
                microbe_phototroph: default(),
                microbe_chemotroph: default(),
            })
            .init_resource::<SimStats>()
            .insert_resource(Time::<()>::default())
            .add_systems(First, |mut time: ResMut<Time>| {
                time.advance_by(std::time::Duration::from_secs_f32(DT))
            })
            .add_systems(
                Update,
                (attach_cells, living_microbe_system, engulf_system).chain(),
            );
        app
    }

    pub(crate) fn put(app: &mut App, id: u64, pos: Vec2, energy: f32, genes: Genes) -> Entity {
        app.world_mut().resource_mut::<LivingMicrobes>().next_id = 1_000_000;
        let cell = Cell {
            id,
            parent: 0,
            root: id,
            generation: 0,
            colony: 0,
            genes,
            age: 0,
            heading: id as f32 * 2.4,
            memory: 0.0,
            busy: 0.0,
            job: false,
            held: false,
            moored: false,
        };
        app.world_mut()
            .spawn(cell_bundle(
                cell,
                BodyGenes::first(id),
                pos,
                Vec2::ZERO,
                energy,
                default(),
            ))
            .id()
    }

    fn cells(app: &mut App) -> Vec<(Cell, Vec2, f32)> {
        let world = app.world_mut();
        let mut all: Vec<_> = world
            .query::<(&Cell, &Position, &Energy)>()
            .iter(world)
            .map(|(cell, pos, energy)| (*cell, pos.0, energy.current))
            .collect();
        all.sort_by_key(|(cell, ..)| cell.id);
        all
    }

    #[test]
    fn a_cell_looks_as_big_as_it_is() {
        for (sizes, expected) in [(false, 3.0), (true, 1.5)] {
            let mut app = chamber(20, 1);
            app.world_mut().resource_mut::<LivingMicrobes>().sizes = sizes;
            // An eighth of the middle volume is half as wide.
            let cell = put(&mut app, 1, Vec2::ZERO, MIDDLE / 8.0, genes(0, 0, 0, 0));
            app.update();
            let drawn = app.world().get::<Sprite>(cell).unwrap().custom_size;
            assert!((drawn.unwrap().x - expected).abs() < 0.08);
        }
    }

    #[test]
    fn cells_sink_onto_rock_and_together_they_sink_faster() {
        // How deep the first cell comes in 40 seconds, less what chance does to
        // the same cells without weight.
        let falls = |fellows: u64, rock: bool| {
            let depth = |sinking| {
                let mut app = chamber(20, 1);
                if rock {
                    let mut grid = app.world_mut().resource_mut::<WorldGrid>();
                    for x in 0..20 {
                        grid.tile_mut(x, 13).kind = crate::world::TileKind::Stone;
                    }
                }
                let mut rule = LivingMicrobes::new(true);
                (rule.colonies, rule.sinking) = (true, sinking);
                app.insert_resource(rule);
                // Just above the floor of stone, if there is one.
                for id in 1..=fellows {
                    let at = Vec2::new(10.0 + id as f32 * 0.1, -56.0);
                    let glued = Genes {
                        stick: 255,
                        ..genes(0, 0, 0, 0)
                    };
                    let cell = put(&mut app, id, at, 20.0, glued);
                    if fellows > 1 {
                        let mut cell = app.world_mut().entity_mut(cell);
                        cell.get_mut::<Cell>().unwrap().colony = 7;
                    }
                }
                for _ in 0..2400 {
                    app.update();
                }
                cells(&mut app)[0].1.y
            };
            depth(false) - depth(true)
        };
        let one = falls(1, false);
        assert!((one - 40.0 * SINKING).abs() < 0.01 * one, "{one}");
        let eight = falls(8, false);
        // Four times as fast, until an accident takes one of them.
        assert!(eight > 3.0 * one && eight < 4.01 * one, "{eight} {one}");
        // A floor stops them. The rest is chance.
        let stopped = falls(8, true);
        assert!(stopped < 20.0, "{stopped}");
    }

    #[test]
    fn a_sticky_cell_holds_on_to_rock_and_keeps_its_colony_there() {
        // Seconds held of 60, and how far the farthest cell got.
        let hold = |stick: u8, clinging: bool, rock: bool| {
            let mut app = chamber(20, 1);
            if rock {
                let mut grid = app.world_mut().resource_mut::<WorldGrid>();
                grid.tile_mut(10, 10).kind = crate::world::TileKind::Stone;
            }
            let mut rule = LivingMicrobes::new(true);
            (rule.colonies, rule.clinging) = (true, clinging);
            app.insert_resource(rule);
            // Just above the stone, and its fellow three units further up.
            let start = [Vec2::new(10.0, 1.0), Vec2::new(10.0, 4.0)];
            let cells = [0, 1].map(|i| {
                let genes = Genes {
                    stick,
                    ..genes(0, 60, 200, 0)
                };
                let id = put(&mut app, i as u64 + 1, start[i], 30.0, genes);
                app.world_mut().get_mut::<Cell>(id).unwrap().colony = 7;
                id
            });
            let (mut held, mut far) = (0, 0.0f32);
            for _ in 0..3600 {
                app.update();
                let [a, b] = cells.map(|c| *app.world().get::<Cell>(c).unwrap());
                assert_eq!(a.moored, b.moored, "a colony stays whole");
                for (cell, start) in cells.into_iter().zip(start) {
                    let world = app.world();
                    held += u32::from(world.get::<Cell>(cell).unwrap().moored);
                    far = far.max(world.get::<Position>(cell).unwrap().0.distance(start));
                }
            }
            (held / 120, far)
        };
        let (held, far) = hold(255, true, true);
        assert!(held > 30, "{held} {far}");
        assert_eq!(hold(255, false, true).0, 0, "switched off");
        assert_eq!(hold(255, true, false).0, 0, "no rock");
        assert_eq!(hold(0, true, true).0, 0, "no glue");
    }

    #[test]
    fn a_cell_falls_off_rock_that_is_gone() {
        let mut app = chamber(20, 1);
        (app.world_mut().resource_mut::<LivingMicrobes>()).clinging = true;
        let sticky = Genes {
            stick: 255,
            ..genes(0, 60, 0, 0)
        };
        let id = put(&mut app, 1, Vec2::new(10.0, 1.0), 30.0, sticky);
        let world = app.world_mut();
        world.get_mut::<Cell>(id).unwrap().held = true;
        world.resource_mut::<WorldGrid>().tile_mut(10, 10).kind = crate::world::TileKind::Stone;
        for _ in 0..60 {
            app.update();
        }
        let at = app.world().get::<Position>(id).unwrap().0;
        assert_eq!(at, Vec2::new(10.0, 1.0));
        assert!(app.world().get::<Cell>(id).unwrap().moored);
        (app.world_mut().resource_mut::<WorldGrid>())
            .tile_mut(10, 10)
            .kind = crate::world::TileKind::Water;
        app.update();
        assert!(!app.world().get::<Cell>(id).unwrap().moored);
    }

    /// A sealed chamber in which dissolved food is split. Gives the matter in
    /// minerals, loose matter, plankton and cells at the start and the end, and
    /// the energy of all cells.
    fn split_chamber(bright: f32, start: [f32; 2], genes: Genes) -> ([f64; 2], f64) {
        let mut app = chamber(20, 1);
        app.init_resource::<crate::state::SystemTimings>();
        app.add_systems(PostUpdate, crate::plankton::plankton_system);
        crate::ledger::audit_chamber(&mut app);
        for id in 1..=20 {
            let at = Vec2::new(id as f32 * 17.0 - 180.0, id as f32 * -8.0 - 10.0);
            put(&mut app, id, at, 40.0, genes);
        }
        let world = app.world_mut();
        for level in &mut world.resource_mut::<LightGrid>().levels {
            level.spectrum.bands.fill(bright / 8.0);
        }
        let mut grid = world.resource_mut::<WorldGrid>();
        each_water(&mut grid, |tile| {
            (tile.nutrients, tile.nutrient_regen, tile.h2s) = (start[0], 0.0, 0.0);
        });
        let mut plankton = crate::plankton::Plankton::barren(400);
        plankton.splits = true;
        for (i, here) in plankton.living.iter_mut().enumerate() {
            if grid.tile(i % 20, i / 20).kind.is_water() {
                *here = [0.05, 0.0, start[1]];
            }
        }
        grid.plankton = Some(plankton);
        let sum = |world: &mut World| {
            let cells: f64 = world
                .query_filtered::<&Energy, With<Cell>>()
                .iter(world)
                .map(|e| f64::from(e.current))
                .sum();
            let grid = world.resource::<WorldGrid>();
            let free: f64 = (grid.export_tiles().2.iter())
                .filter(|t| t.kind.is_water())
                .map(|t| f64::from(t.nutrients))
                .sum();
            let plankton = grid.plankton.as_ref().unwrap();
            let matter = free + plankton.total() + plankton.loose();
            (matter + cells / f64::from(NUTRIENT_YIELD), cells)
        };
        let (before, _) = sum(app.world_mut());
        for _ in 0..3600 {
            app.update();
        }
        let (after, cells) = sum(app.world_mut());
        ([before, after], cells)
    }

    #[test]
    fn split_food_makes_and_loses_no_matter() {
        for (bright, light, uptake) in [(8.0, 200, 40), (0.0, 0, 200), (4.0, 120, 120)] {
            let genes = genes(light, uptake, 20, 0);
            let ([before, after], _) = split_chamber(bright, [0.4, 0.1], genes);
            let off = (after / before - 1.0).abs();
            assert!(off < 1e-4, "{bright} {light}: {before} became {after}");
        }
    }

    #[test]
    fn minerals_feed_no_cell_and_light_cells_need_them() {
        let eater = genes(0, 200, 0, 0);
        let maker = genes(200, 0, 0, 0);
        let energy = |bright, food, genes| split_chamber(bright, food, genes).1;
        let fed = energy(0.0, [0.0, 0.5], eater);
        let minerals = energy(0.0, [0.5, 0.0], eater);
        assert!(
            minerals < 0.9 * 800.0 && fed > minerals + 60.0,
            "{fed} {minerals}"
        );
        let lit = energy(8.0, [0.5, 0.0], maker);
        let bare = energy(8.0, [0.0, 0.0], maker);
        let dark = energy(0.0, [0.5, 0.0], maker);
        assert!(lit > 1.2 * bare && lit > 1.2 * dark, "{lit} {bare} {dark}");
    }

    #[test]
    fn body_genes_drift_slowly_and_keep_relatives_alike() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let changed = |a: &BodyGenes, b: &BodyGenes| {
            let (a, b) = (a.0.to_bytes(), b.0.to_bytes());
            a.iter().zip(&b).filter(|(x, y)| x != y).count()
        };
        let (first, stranger) = (BodyGenes::first(1), BodyGenes::first(2));
        assert_eq!(changed(&first, &BodyGenes::first(1)), 0);
        let mut line = first.clone();
        let mut steps = 0;
        for _ in 0..20 {
            let next = line.mutated(&mut rng, false);
            steps += changed(&line, &next);
            line = next;
        }
        // About two of 128 genes change at a division.
        assert!((10..100).contains(&steps), "{steps}");
        assert!(2 * changed(&first, &line) < changed(&first, &stranger));
        // Without joints there is no list of links to grow.
        assert!(line.0.links.is_empty());
        // With them, the number of links drifts as well.
        let counts: std::collections::BTreeSet<_> = (0..200)
            .map(|_| {
                line = line.mutated(&mut rng, true);
                line.0.links.len()
            })
            .collect();
        assert!(counts.len() > 2, "{counts:?}");
    }

    #[test]
    fn division_hands_body_genes_to_both_halves() {
        let mut app = chamber(20, 1);
        let mother = put(&mut app, 1, Vec2::ZERO, 59.0, genes(0, 255, 0, 0));
        let before = app.world().get::<BodyGenes>(mother).unwrap().0.to_bytes();
        app.update();
        let world = app.world_mut();
        let all: Vec<_> = world.query::<&BodyGenes>().iter(world).collect();
        assert_eq!(all.len(), 2);
        for body in all {
            let now = body.0.to_bytes();
            let same = now.iter().zip(&before).filter(|(a, b)| a == b).count();
            assert!(same > 100, "{same} of 128");
        }
    }

    /// Under the warmth rule, a cell gains most in water it is made for.
    #[test]
    fn the_wrong_temperature_slows_a_cell() {
        let gain = |real: bool, off: f32, food: f32, sizes: bool| {
            let mut app = chamber(20, 1);
            app.world_mut().resource_mut::<LivingMicrobes>().sizes = sizes;
            app.insert_resource(crate::budget::RealEnergy {
                on: real,
                warmth: true,
                ..default()
            });
            let cell = put(&mut app, 1, Vec2::ZERO, 30.0, genes(0, 255, 0, 0));
            let world = app.world_mut();
            let liking = world.get::<BodyGenes>(cell).unwrap().0.thermal_pref();
            let mut grid = world.resource_mut::<WorldGrid>();
            each_water(&mut grid, |tile| {
                (tile.temperature, tile.nutrients) = (liking + off, food);
            });
            for _ in 0..30 {
                app.update();
            }
            app.world().get::<Energy>(cell).unwrap().current - 30.0
        };
        for sizes in [false, true] {
            let [cold, home, hot] = [-10.0, 0.0, 10.0].map(|off| gain(true, off, 1.0, sizes));
            assert!(hot < cold && cold < home, "{hot} {cold} {home}");
            // Without food, only upkeep is left, and it grows with warmth.
            let [cold, home, hot] = [-10.0, 0.0, 10.0].map(|off| gain(true, off, 0.0, sizes));
            assert!(hot < home && home < cold, "{hot} {home} {cold}");
        }
        assert_eq!(gain(false, 10.0, 1.0, true), gain(false, 0.0, 1.0, true));
    }

    #[test]
    fn size_changes_what_a_cell_can_do_and_must_pay() {
        let [small, middle, large] = [0.125, 1.0, 8.0].map(|v| Bulk::new(v * MIDDLE, true));
        assert_eq!([middle.wide, middle.power, middle.speed], [1.0; 3]);
        // Eight times the volume is twice the width, and brings twice the food.
        assert!((large.wide - 2.0).abs() < 1e-5 && (small.wide - 0.5).abs() < 1e-5);
        // Upkeep grows by more than that, so large cells need richer water.
        assert!(large.power > 4.5 && large.power < 5.5);
        // Large cells are faster, but by fewer of their own lengths.
        assert!(large.speed > 1.0 && large.speed < large.wide);
        let plain = Bulk::new(8.0 * MIDDLE, false);
        assert_eq!([plain.wide, plain.area, plain.power, plain.speed], [1.0; 4]);
    }

    #[test]
    fn cells_split_at_the_size_their_genes_set() {
        for (gene, energy, split) in [(0, 6.0, true), (255, 1000.0, false), (255, 2010.0, true)] {
            let mut app = chamber(20, 1);
            app.world_mut().resource_mut::<LivingMicrobes>().sizes = true;
            let mut genes = genes(0, 0, 0, 0);
            genes.divide = gene;
            let cell = put(&mut app, 1, Vec2::ZERO, energy, genes);
            app.world_mut().get_mut::<Energy>(cell).unwrap().max = 3000.0;
            app.update();
            assert_eq!(
                cells(&mut app).len(),
                1 + usize::from(split),
                "{gene} {energy}"
            );
        }
    }

    #[test]
    fn ledger_tracks_cell_flows_without_changing_the_chamber() {
        use crate::ledger::{Ledger, audit_chamber};
        fn setup() -> App {
            let mut app = chamber(20, 1);
            app.world_mut()
                .resource_mut::<WorldGrid>()
                .tile_mut(10, 10)
                .nutrients = 0.75;
            for level in &mut app.world_mut().resource_mut::<LightGrid>().levels {
                level.spectrum.bands.fill(1.);
            }
            let glued = Genes {
                stick: 255,
                ..genes(100, 200, 50, 0)
            };
            attached(
                &mut app,
                &[(Vec2::ZERO, 10., 0.), (Vec2::ZERO, 50., 0.)],
                glued,
            );
            put(&mut app, 3, Vec2::ZERO, MAX_ENERGY, genes(0, 255, 0, 0));
            put(&mut app, 4, Vec2::ZERO, 0.0001, genes(0, 0, 0, 0));
            // With the chamber's initial cell seed, ID 96 has an accident on tick 1.
            put(&mut app, 96, Vec2::ZERO, 20., genes(0, 0, 0, 0));
            app
        }

        let (mut audited, mut plain) = (setup(), setup());
        audit_chamber(&mut audited);
        for tick in 1..=120 {
            audited.update();
            plain.update();
            let l = audited.world().resource::<Ledger>();
            assert_eq!(l.tick, tick);
            l.assert_balanced();
            assert_eq!(cells(&mut audited), cells(&mut plain));
            assert_eq!(
                audited.world().resource::<LivingMicrobes>(),
                plain.world().resource::<LivingMicrobes>()
            );
        }
        let l = audited.world().resource::<Ledger>();
        let flow = |name| l.totals[&(Microbial, name)];
        for name in [
            "photosynthesis",
            "uptake",
            "share in",
            "division daughter",
            "starvation debt",
        ] {
            assert!(flow(name) > 0., "{name}");
        }
        for name in [
            "upkeep",
            "motor",
            "glue",
            "share out",
            "capacity",
            "accident",
            "division parent",
        ] {
            assert!(flow(name) < 0., "{name}");
        }
        assert_eq!(flow("division daughter"), -flow("division parent"));
        assert!(l.totals[&(Nutrient, "microbial uptake")] < 0.);
    }

    #[test]
    fn budget_shares_and_costs_add_up() {
        let build = genes(100, 50, 200, 30).build();
        let spent = build.light + build.uptake + build.motor + build.sense;
        assert!((spent + HOUSEKEEPING / 444.0 - 1.0).abs() < 1e-6);
        // A dark, empty chamber only takes energy away, at the stated rate.
        let mut app = chamber(20, 1);
        put(&mut app, 1, Vec2::ZERO, 30.0, genes(100, 50, 200, 30));
        for _ in 0..600 {
            app.update();
        }
        let expected = 30.0 - 10.0 * (UPKEEP + MOTOR_COST * build.motor);
        assert!((cells(&mut app)[0].2 - expected).abs() < 1e-3);
    }

    #[test]
    fn eating_moves_nutrients_and_division_creates_no_energy() {
        let mut app = chamber(20, 1);
        for y in 10..20 {
            for x in 0..20 {
                app.world_mut()
                    .resource_mut::<WorldGrid>()
                    .tile_mut(x, y)
                    .nutrients = 0.5;
            }
        }
        let stock = |app: &App| -> f64 {
            let grid = app.world().resource::<WorldGrid>();
            grid.export_tiles()
                .2
                .iter()
                .map(|t| f64::from(t.nutrients * NUTRIENT_YIELD))
                .sum()
        };
        let start = stock(&app) + 54.0;
        put(
            &mut app,
            1,
            Vec2::new(0.0, -100.0),
            54.0,
            genes(0, 192, 0, 0),
        );
        let mut upkeep = 0.0;
        for _ in 0..1200 {
            app.update();
            upkeep += f64::from(UPKEEP * DT) * cells(&mut app).len() as f64;
        }
        let rule = app.world().resource::<LivingMicrobes>();
        assert_eq!(rule.starved + rule.accidents, 0);
        assert!(rule.divisions > 0);
        let held: f64 = cells(&mut app).iter().map(|c| f64::from(c.2)).sum();
        let residual = stock(&app) + held + upkeep - start;
        // Daughters born on a tick pay their first upkeep on the next.
        assert!(residual.abs() < 0.02, "{residual}");
    }

    #[test]
    fn passive_drift_matches_its_diffusion_law() {
        let mut app = chamber(100, 7);
        for id in 1..=400 {
            put(&mut app, id, Vec2::ZERO, 50.0, genes(0, 0, 0, 0));
        }
        for _ in 0..1200 {
            app.update();
        }
        let all = cells(&mut app);
        let mean: Vec2 = all.iter().map(|c| c.1).sum::<Vec2>() / all.len() as f32;
        let square = all.iter().map(|c| c.1.length_squared()).sum::<f32>() / all.len() as f32;
        let expected = 2.0 * DRIFT * DRIFT * 20.0;
        assert!(mean.length() < 1.5, "{mean}");
        assert!((square / expected - 1.0).abs() < 0.2, "{square} {expected}");
    }

    fn attached(app: &mut App, spots: &[(Vec2, f32, f32)], genes: Genes) {
        app.world_mut().resource_mut::<LivingMicrobes>().colonies = true;
        for (i, &(pos, energy, heading)) in spots.iter().enumerate() {
            let entity = put(app, i as u64 + 1, pos, energy, genes);
            let mut cell = app.world_mut().get_mut::<Cell>(entity).unwrap();
            cell.colony = 77;
            cell.heading = heading;
        }
    }

    #[test]
    fn attached_cells_share_energy_without_creating_any() {
        let glued = Genes {
            stick: 255,
            ..genes(0, 0, 0, 0)
        };
        let mut app = chamber(20, 1);
        let spots = [10.0, 20.0, 45.0].map(|e| (Vec2::new(e / 10.0, 0.0), e, 0.0));
        attached(&mut app, &spots, glued);
        for _ in 0..1200 {
            app.update();
        }
        let all = cells(&mut app);
        assert_eq!(all.len(), 3);
        let expected = 25.0 - 20.0 * (UPKEEP + GLUE_COST);
        let mean = all.iter().map(|c| c.2).sum::<f32>() / 3.0;
        assert!((mean - expected).abs() < 1e-2, "{mean} {expected}");
        // Four time constants close all but a few percent of the gap.
        assert!(all.iter().all(|c| (c.2 - mean).abs() < 0.6), "{all:?}");
    }

    #[test]
    fn a_colony_moves_rigidly_by_the_sum_of_its_pushes() {
        let glued = Genes {
            stick: 255,
            ..genes(0, 0, 192, 0)
        };
        let speed = MOTOR_SPEED * 0.75;
        let run = |headings: &[f32]| {
            let mut app = chamber(100, 1);
            let spots: Vec<_> = headings
                .iter()
                .enumerate()
                .map(|(i, &h)| (Vec2::new(i as f32 * 3.0, 0.0), 30.0, h))
                .collect();
            attached(&mut app, &spots, glued);
            app.update();
            let all = cells(&mut app);
            for (cell, spot) in all.iter().zip(&spots) {
                let moved = (cell.1 - spot.0) - (all[0].1 - spots[0].0);
                assert!(moved.length() < 1e-4, "{moved}");
            }
            let world = app.world_mut();
            world.query::<&Velocity>().iter(world).next().unwrap().0
        };
        // Four cells pulling together beat the drag of twice the radius.
        assert!((run(&[0.0; 4]).x / speed - 2.0).abs() < 1e-3);
        // Cells that pull apart go nowhere.
        let pi = std::f32::consts::PI;
        assert!(run(&[0.0, pi, 0.0, pi]).length() < 1e-3);
        assert!((run(&[0.0]).x / speed - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_second_job_is_done_only_in_a_colony() {
        let mut rule = LivingMicrobes::new(true);
        (rule.colonies, rule.jobs) = (true, true);
        let gene = Genes {
            second: [0, 0, 192, 0, 0, 0],
            ..genes(0, 192, 0, 0)
        };
        let mut app = chamber(20, 1);
        let entity = put(&mut app, 1, Vec2::ZERO, 30.0, gene);
        let mut cell = *app.world().get::<Cell>(entity).unwrap();
        for (job, colony, motor) in [(false, 7, 0.0), (true, 0, 0.0), (true, 7, 0.75)] {
            (cell.job, cell.colony) = (job, colony);
            let build = rule.expressed(&cell);
            assert_eq!((build.motor, build.uptake), (motor, 0.75 - motor));
        }
        // Without the rule no gene for it can appear.
        rule.jobs = false;
        let mut luck = Luck::new(1, 1, 1, 1);
        let plain = gene.mutated(&mut luck, &rule);
        assert_eq!((plain.second, plain.jobs), ([0; 6], 0));
    }

    #[test]
    fn daughters_take_the_job_their_genes_give() {
        for (chance, jobs) in [(0, 0), (255, 1)] {
            let mut app = chamber(40, 4);
            let mut rule = app.world_mut().resource_mut::<LivingMicrobes>();
            (rule.colonies, rule.jobs) = (true, true);
            let gene = Genes {
                stick: 255,
                jobs: chance,
                ..genes(0, 255, 0, 0)
            };
            put(&mut app, 1, Vec2::ZERO, 59.0, gene);
            app.update();
            let all = cells(&mut app);
            assert_eq!(all.len(), 2);
            assert_eq!(all.iter().filter(|c| c.0.job).count(), jobs);
        }
    }

    #[test]
    fn a_wall_stops_a_whole_colony_and_no_cell_enters_rock() {
        let glued = Genes {
            stick: 255,
            ..genes(0, 0, 192, 0)
        };
        let mut app = chamber(40, 1);
        for y in 0..40 {
            app.world_mut()
                .resource_mut::<WorldGrid>()
                .tile_mut(25, y)
                .kind = crate::world::TileKind::Stone;
        }
        let spots: Vec<_> = (0..12)
            .map(|i| (Vec2::new(70.0 + i as f32 * 2.0, 0.0), 40.0, 0.0))
            .collect();
        attached(&mut app, &spots, glued);
        for _ in 0..1200 {
            app.update();
            let all = cells(&mut app);
            let grid = app.world().resource::<WorldGrid>();
            assert!(all.iter().all(|c| !grid.is_blocked_at(c.1, 800.0, 800.0)));
            for pair in all.windows(2) {
                let apart = (pair[1].0.id - pair[0].0.id) as f32 * 2.0;
                assert!((pair[1].1 - pair[0].1).distance(Vec2::new(apart, 0.0)) < 0.05);
            }
        }
    }

    #[test]
    fn glue_decides_whether_daughters_stay_and_the_switch_can_be_off() {
        for (colonies, stick) in [(true, 255), (true, 0), (false, 255)] {
            let mut app = chamber(40, 4);
            app.world_mut().resource_mut::<LivingMicrobes>().colonies = colonies;
            let gene = Genes {
                stick,
                ..genes(0, 0, 0, 0)
            };
            for id in 1..=20 {
                put(&mut app, id, Vec2::new(id as f32 * 10.0, 0.0), 58.0, gene);
            }
            app.update();
            app.update();
            let all = cells(&mut app);
            assert_eq!(all.len(), 40);
            let joined = all.iter().filter(|c| c.0.colony != 0).count();
            assert_eq!(joined, if colonies && stick > 0 { 40 } else { 0 });
        }
    }

    /// One eater, one prey of this energy that may be part of a pair, and
    /// whether they carry almost the same genes.
    fn meet(prey: f32, pair: bool, kin: bool, open: bool) -> (App, usize) {
        let mut app = chamber(20, 6);
        crate::ledger::audit_chamber(&mut app);
        let mut rule = app.world_mut().resource_mut::<LivingMicrobes>();
        rule.engulfing = true;
        rule.toothless = !open;
        let eater = Genes {
            mouth: 255,
            ..genes(0, 0, 0, 0)
        };
        put(&mut app, 1, Vec2::ZERO, 40.0, eater);
        let other = Genes {
            mouth: if kin { 240 } else { 0 },
            ..eater
        };
        put(&mut app, 2, Vec2::X, prey, other);
        if pair {
            put(&mut app, 3, Vec2::X * 4.0, prey, other);
            let world = app.world_mut();
            for mut cell in world.query::<&mut Cell>().iter_mut(world) {
                if cell.id > 1 {
                    cell.colony = 77;
                }
            }
        }
        app.update();
        app.world()
            .resource::<crate::ledger::Ledger>()
            .assert_balanced();
        let left = cells(&mut app).len();
        (app, left)
    }

    #[test]
    fn a_cell_takes_in_what_it_can_wrap_around() {
        let (mut app, left) = meet(25.0, false, false, true);
        assert_eq!(left, 1);
        let (cell, _, energy) = cells(&mut app)[0];
        assert!((energy - 40.0 - 25.0 * KEPT).abs() < 0.01, "{energy}");
        assert!(cell.busy > 10.0);
        // A pair is too big a mouthful, and so is anything larger than itself.
        assert_eq!(meet(25.0, true, false, true).1, 3);
        assert_eq!(meet(45.0, false, false, true).1, 2);
        // Two very small ones fit, and go down together.
        assert_eq!(meet(12.0, true, false, true).1, 1);
        // Its own kind is safe, and a control never closes its mouth.
        assert_eq!(meet(25.0, false, true, true).1, 2);
        assert_eq!(meet(25.0, false, false, false).1, 2);
    }

    fn each_water(grid: &mut WorldGrid, mut change: impl FnMut(&mut Tile)) {
        for i in 0..grid.width * grid.height {
            let tile = grid.tile_mut(i % grid.width, i / grid.width);
            if tile.kind.is_water() {
                change(tile);
            }
        }
    }

    /// Energy from one tile over a second, and the tile afterwards.
    fn fed(build: Genes, light: f32, h2s: f32, oxygen: f32) -> ([f32; 2], Tile, Gases) {
        let mut tile = Tile::default_water(1.0);
        (tile.h2s, tile.oxygen) = (h2s, oxygen);
        let mut gases = Gases::default();
        let made = gases.feed(&mut tile, &build.build(), light, 1.0);
        (made, tile, gases)
    }

    #[test]
    fn vent_gas_feeds_eleven_times_more_with_oxygen() {
        let eater = Genes {
            vent: 255,
            ..genes(0, 0, 0, 0)
        };
        let (bare, dark, _) = fed(eater, 0.0, 5.0, 0.0);
        // Plenty of oxygen, so that nearly all of the gas burns.
        let (burnt, air, gases) = fed(eater, 0.0, 5.0, 1000.0);
        assert_eq!((bare[0], dark.h2s), (0.0, air.h2s));
        assert!((burnt[1] / bare[1] - 829.0 / 74.0).abs() < 0.01);
        let per_gas = (1000.0 - air.oxygen) / (5.0 - air.h2s);
        assert!((per_gas - BURNING).abs() < 0.01, "{per_gas}");
        assert!((gases.oxygen_used - f64::from(1000.0 - air.oxygen)).abs() < 1e-6);
        // Never more than there is, and nothing from clean water.
        let (_, spent, _) = fed(eater, 0.0, 5.0, 0.01);
        assert!(spent.oxygen >= 0.0 && spent.h2s > 0.0);
        assert_eq!(fed(eater, 1.0, 0.0, 5.0).0, [0.0; 2]);
    }

    #[test]
    fn hydrogen_feeds_both_ways_of_living_on_gas() {
        let hydrogen = |build: Genes, light: f32, oxygen: f32| {
            let mut tile = Tile::default_water(1.0);
            (tile.h2, tile.oxygen) = (5.0, oxygen);
            let mut gases = Gases::default();
            let [lit, dark] = gases.feed(&mut tile, &build.build(), light, 1.0);
            assert!((gases.hydrogen_used - f64::from(5.0 - tile.h2)).abs() < 1e-6);
            assert_eq!(gases.sulfide_used, 0.0);
            (lit, dark, 5.0 - tile.h2, oxygen - tile.oxygen)
        };
        let eater = Genes {
            vent: 255,
            ..genes(0, 0, 0, 0)
        };
        let (_, bare, taken, _) = hydrogen(eater, 0.0, 0.0);
        assert!((bare - taken / BARE_HYDROGEN).abs() < 1e-5);
        let (_, burnt, taken, used) = hydrogen(eater, 0.0, 1000.0);
        assert!((burnt / bare - 237.0 / 32.75).abs() < 0.01);
        assert!((used / taken - HYDROGEN_BURNING).abs() < 0.01);
        let (lit, dark, taken, _) = hydrogen(genes(255, 0, 0, 0), 1.0, 0.0);
        assert!((lit - EASY_LIGHT * share(5.0)).abs() < 1e-5 && dark == 0.0);
        assert!((taken - lit * LIT_HYDROGEN).abs() < 1e-5);
    }

    #[test]
    fn light_needs_gas_or_the_gene_that_splits_water() {
        let old = genes(255, 0, 0, 0);
        let new = Genes { split: 255, ..old };
        assert_eq!(fed(old, 1.0, 0.0, 0.0).0, [0.0; 2]);
        let (made, tile, gases) = fed(new, 1.0, 0.0, 0.0);
        assert_eq!(made, [1.0, 0.0]);
        assert!((tile.oxygen - OXYGEN).abs() < 1e-6);
        assert!((gases.oxygen_made - f64::from(OXYGEN)).abs() < 1e-6);
        // With plenty of gas the old way earns more and makes no oxygen.
        let (made, tile, _) = fed(old, 1.0, 100.0, 0.0);
        assert!((made[0] - EASY_LIGHT).abs() < 0.01 && tile.oxygen == 0.0);
        // It cannot use gas that is not there.
        let (made, tile, _) = fed(old, 1.0, 0.01, 0.0);
        assert!(made[0] <= 0.01 / LIT_SULFIDE && tile.h2s >= 0.0);
    }

    #[test]
    fn the_first_cells_use_no_light_and_the_books_balance() {
        let mut app = chamber(20, 4);
        crate::ledger::audit_chamber(&mut app);
        let mut rule = app.world_mut().resource_mut::<LivingMicrobes>();
        rule.chemistry = true;
        for level in &mut app.world_mut().resource_mut::<LightGrid>().levels {
            level.spectrum.bands.fill(1.0);
        }
        let mut grid = app.world_mut().resource_mut::<WorldGrid>();
        each_water(&mut grid, |tile| (tile.h2s, tile.oxygen) = (3.0, 0.5));
        for kind in [MicrobeType::Nutrient, MicrobeType::Photosynthetic] {
            let energy = Energy {
                current: 30.0,
                max: MAX_ENERGY,
            };
            let place = (Position(Vec2::ZERO), Velocity(Vec2::ZERO));
            app.world_mut().spawn((Microbe, kind, place, energy));
        }
        app.update();
        let first: Vec<_> = cells(&mut app).iter().map(|c| c.0.genes).collect();
        assert!(first.iter().all(|g| g.light == 0 && g.split == 0));
        assert!(first.iter().any(|g| g.vent > 0));
        let ways = [(9, 0, 0), (0, 9, 0), (0, 9, 200)].map(|(vent, light, split)| {
            let cell = Genes {
                vent,
                split,
                ..genes(light, 0, 0, 0)
            };
            cell.step()
        });
        let steps = [CellStep::Gas, CellStep::Light, CellStep::Water];
        assert_eq!(ways, steps.map(Some));
        let lit = Genes {
            split: 128,
            vent: 60,
            ..genes(200, 60, 0, 0)
        };
        put(&mut app, 9, Vec2::ZERO, 30.0, lit);
        let sum = |app: &App| {
            let (_, _, tiles) = app.world().resource::<WorldGrid>().export_tiles();
            let of = |f: fn(&Tile) -> f32| tiles.iter().map(|t| f64::from(f(t))).sum::<f64>();
            (of(|t| t.oxygen), of(|t| t.h2s))
        };
        let before = sum(&app);
        app.world_mut().resource_mut::<LivingMicrobes>().gases = Gases::default();
        for _ in 0..300 {
            app.update();
            let l = app.world().resource::<crate::ledger::Ledger>();
            l.assert_balanced();
        }
        let after = sum(&app);
        let gases = app.world().resource::<LivingMicrobes>().gases;
        assert!(gases.oxygen_made > 0.0 && gases.sulfide_used > 0.0);
        let net = gases.oxygen_made - gases.oxygen_used;
        assert!((after.0 - before.0 - net).abs() < 1e-3);
        assert!((before.1 - after.1 - gases.sulfide_used).abs() < 1e-3);
    }

    /// A sea without oxygen that slopes from a sunlit vent field down to a
    /// deep one. Heat moves the water. Closed after the first 120 cells.
    ///
    /// GAS_SEEDS=1,2 GAS_MINUTES=60 GAS_VENTS=20 is the width of each field.
    /// GAS_START=5 is the sulfide in the first water, in mg/L.
    /// GAS_FLOW=1 multiplies what the vents give.
    /// GAS_SEA=1 takes the whole first sea with a volcano instead, without
    /// oxygen and with hydrogen from its vents.
    /// GAS_SEEP=0.1 lets its sunny floor seep a tenth of a vent's gas a tile.
    /// GAS_SPREAD=1 puts its first cells anywhere in the water, not at vents.
    /// GAS_STILL=1 gives the first cells of the last two arms no motor.
    /// GAS_DRIFT=1 lets the currents carry the cells, as in the game.
    /// GAS_TOP=18 is the row of the shallowest vent. Water begins at row 10.
    /// GAS_ARM=all|mixed|random|ideal|unsplit|dark|sealed: nothing withheld,
    /// first cells with random light genes, the same and random water
    /// splitting, nothing but small cells that live on light and water, no
    /// cell can learn to split water, no light, or no gas.
    #[test]
    #[ignore = "longitudinal chamber, see docs/research/vent-life.md"]
    fn gas_trial() {
        let var = |name: &str, default: &str| std::env::var(name).unwrap_or(default.into());
        let minutes: usize = var("GAS_MINUTES", "30").parse().unwrap();
        let vents: usize = var("GAS_VENTS", "20").parse().unwrap();
        let top: usize = var("GAS_TOP", "18").parse().unwrap();
        // The first sea: a volcano that climbs into the light, with hydrogen.
        let sea = var("GAS_SEA", "0") == "1";
        let still = var("GAS_STILL", "0") == "1";
        // Gas from each tile of sunny floor, as a share of a vent's.
        let seep: f32 = var("GAS_SEEP", "0").parse().unwrap();
        // Gas from each vent, as a multiple of what `world.rs` gives.
        let flow: f32 = var("GAS_FLOW", "1").parse().unwrap();
        // The vents ran long before the first cell.
        let old: f32 = var("GAS_START", "5").parse().unwrap();
        let arm = var("GAS_ARM", "all");
        assert!(
            [
                "all", "mixed", "random", "ideal", "unsplit", "dark", "sealed"
            ]
            .contains(&arm.as_str())
        );
        println!("step,seed,cells,pays,light_per_share,income,mean_gain,tenth,ninetieth");
        println!(
            "gas,arm,seed,minute,cells,roots,generation,light,vent,split,light_users,splitters,deep,oxygen,sulfide,made,used,taken,starved,accidents,refused,hydrogen,eaten,sunny,poor,up"
        );
        for seed in var("GAS_SEEDS", "1").split(',') {
            let seed: u64 = seed.parse().unwrap();
            let side = 60;
            let mut app = chamber(side, seed);
            let mut rule = app.world_mut().resource_mut::<LivingMicrobes>();
            rule.chemistry = true;
            rule.unsplit = arm == "unsplit";
            let floor = |x: usize| top + x * (56 - top) / 59;
            let mut fields = Vec::new();
            let mut seeps = Vec::new();
            if sea {
                use crate::{first_sea::Shape::Volcano, world_gen::Map::FirstSea};
                let mut grid = FirstSea(Volcano).generate(seed, 160, 120);
                grid.make_young();
                for i in 0..160 * 120 {
                    let (x, y) = (i % 160, i / 160);
                    let floor = y < 119 && grid.tile(x, y + 1).kind.is_solid();
                    if seep > 0.0 && floor && grid.tile(x, y).kind.is_water() {
                        let vent = grid.tile(x, y).terrain_flags & flags::HOT_VENT != 0;
                        if !vent && crate::world::noon_light(&grid, x, y) > 2.0 {
                            seeps.push((x, y));
                        }
                    }
                    let tile = grid.tile_mut(x, y);
                    // Nothing but the vents feeds this sea.
                    (tile.nutrients, tile.nutrient_regen) = (0.0, 0.0);
                    let hot = tile.terrain_flags & (flags::VENT | flags::HOT_VENT) != 0;
                    if tile.kind.is_water() && hot {
                        fields.push((x, y));
                    }
                }
                fields.extend(&seeps);
                if var("GAS_SPREAD", "0") == "1" {
                    let all = (0..160 * 120).map(|i| (i % 160, i / 160));
                    let wet = |at: &(usize, usize)| grid.tile(at.0, at.1).kind.is_water();
                    fields = all.filter(wet).collect();
                }
                app.insert_resource(grid)
                    .insert_resource(LightGrid::new(160, 120));
                let mut settings = app.world_mut().resource_mut::<Settings>();
                settings.simulation.world_width = 3200.0;
                settings.simulation.world_height = 2400.0;
            }
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            for x in (0..side).filter(|_| !sea) {
                for y in 0..side {
                    let tile = grid.tile_mut(x, y);
                    tile.nutrients = 0.0;
                    tile.nutrient_regen = 0.0;
                    tile.oxygen = 0.0;
                    if tile.kind.is_water() && arm != "sealed" {
                        tile.h2s = old;
                    }
                    if y > floor(x) {
                        tile.kind = crate::world::TileKind::Stone;
                    }
                }
                if (2..2 + vents).contains(&x) || (58 - vents..58).contains(&x) {
                    let tile = grid.tile_mut(x, floor(x));
                    tile.heat_source = 0.05;
                    if arm != "sealed" {
                        tile.terrain_flags |= flags::VENT;
                    }
                    fields.push((x, floor(x)));
                }
            }
            let dark = arm == "dark";
            app.insert_resource(crate::currents::Currents::new(true).with_tide(sea));
            app.add_systems(
                PreUpdate,
                move |mut light: ResMut<LightGrid>,
                      mut grid: ResMut<WorldGrid>,
                      mut current: ResMut<crate::currents::Currents>,
                      mut tick: Local<u32>| {
                    if !dark && tick.is_multiple_of(30) {
                        crate::world::march_light(&mut light, &grid, *tick as f32 * DT);
                    }
                    *tick += 1;
                    grid.flowing_step(DT, &mut current);
                    if sea {
                        for &(x, y) in &seeps {
                            let tile = grid.tile_mut(x, y);
                            tile.h2s += 0.1 * seep * DT;
                            tile.h2 += 0.077 * seep * DT;
                        }
                        return;
                    }
                    each_water(&mut grid, |tile| {
                        if tile.terrain_flags & flags::VENT != 0 {
                            tile.h2s = (tile.h2s + 0.1 * (flow - 1.0) * DT).min(10.0);
                        }
                    });
                    // Oxygen and sulfide react where they meet, 1.88 to 1.
                    each_water(&mut grid, |tile| {
                        let met = 0.01 * tile.oxygen * tile.h2s * DT;
                        let met = met.min(tile.oxygen / 1.88).min(tile.h2s);
                        tile.oxygen = (tile.oxygen - met * 1.88).max(0.0);
                        tile.h2s -= met;
                    });
                },
            );
            if var("GAS_DRIFT", "0") == "1" {
                app.add_systems(PostUpdate, crate::currents::drift_system);
            }
            let (w, h) = if sea {
                (160.0, 120.0)
            } else {
                (side as f32, side as f32)
            };
            for i in 0..120u64 {
                let mut luck = Luck::new(seed, i, 0, 99);
                let (x, y) = fields[(luck.next() * fields.len() as f32) as usize];
                let up = (luck.next() * 3.0).floor();
                let at = Vec2::new(x as f32 + 0.5 - w / 2.0, h / 2.0 - 0.5 - y as f32 + up) * 20.0;
                app.world_mut().spawn((
                    Microbe,
                    MicrobeType::Nutrient,
                    Position(at),
                    Velocity(Vec2::ZERO),
                    Energy {
                        current: 30.0,
                        max: MAX_ENERGY,
                    },
                ));
            }
            println!("sources,{seed},{}", fields.len());
            app.update();
            if ["mixed", "random", "ideal"].contains(&arm.as_str()) {
                let world = app.world_mut();
                for mut cell in world.query::<&mut Cell>().iter_mut(world) {
                    let mut luck = Luck::new(seed, cell.id, 0, 98);
                    cell.genes.light = (luck.next() * 256.0) as u8;
                    if arm == "ideal" {
                        cell.genes = Genes {
                            split: 255,
                            divide: 0,
                            ..genes(255, 0, 0, 0)
                        };
                        continue;
                    }
                    if still {
                        cell.genes.motor = 0;
                    }
                    if arm == "random" {
                        cell.genes.split = (luck.next() * 256.0) as u8;
                    }
                }
            }
            for minute in 0..=minutes {
                if minute > 0 {
                    (0..3600).for_each(|_| app.update());
                }
                if minute % 10 != 0 && minute != minutes {
                    continue;
                }
                let all = cells(&mut app);
                let mean = |f: &dyn Fn(&(Cell, Vec2, f32)) -> f32| {
                    all.iter().map(f).sum::<f32>() / all.len().max(1) as f32
                };
                let is = |yes: bool| f32::from(u8::from(yes));
                let mut roots: Vec<_> = all.iter().map(|c| c.0.root).collect();
                roots.sort_unstable();
                roots.dedup();
                let grid = app.world().resource::<WorldGrid>();
                let (_, _, tiles) = grid.export_tiles();
                // Tiles that are sunny, and those of them that are poor in gas.
                let (mut sunny, mut poor) = (0, 0);
                for (i, tile) in tiles.iter().enumerate() {
                    let at = (i % grid.width, i / grid.width);
                    if tile.kind.is_water() && crate::world::noon_light(grid, at.0, at.1) > 2.0 {
                        sunny += 1;
                        poor += usize::from(tile.h2s + tile.h2 < 0.1);
                    }
                }
                let water: Vec<_> = tiles.iter().filter(|t| t.kind.is_water()).collect();
                let held = |f: fn(&Tile) -> f32| {
                    water.iter().map(|t| f(t)).sum::<f32>() / water.len() as f32
                };
                let rule = app.world().resource::<LivingMicrobes>();
                println!(
                    "gas,{arm},{seed},{minute},{},{},{:.1},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3},{:.4},{:.4},{:.1},{:.1},{:.1},{},{},{},{:.3},{:.1},{sunny},{poor},{:.3}",
                    all.len(),
                    roots.len(),
                    mean(&|c| c.0.generation as f32),
                    mean(&|c| c.0.genes.build().light),
                    mean(&|c| c.0.genes.build().vent),
                    mean(&|c| c.0.genes.build().split),
                    mean(&|c| is(c.0.genes.light > c.0.genes.vent)),
                    mean(&|c| is(c.0.genes.light > c.0.genes.vent && c.0.genes.split > 127)),
                    mean(&|c| is(c.1.x > 0.0)),
                    held(|t| t.oxygen),
                    held(|t| t.h2s),
                    rule.gases.oxygen_made,
                    rule.gases.oxygen_used,
                    rule.gases.sulfide_used,
                    rule.starved,
                    rule.accidents,
                    rule.refused,
                    held(|t| t.h2),
                    rule.gases.hydrogen_used,
                    // Share of the cells in water with noon light over 2.
                    mean(&|c| {
                        let (x, y) = grid.world_to_tile(c.1, w * 20.0, h * 20.0);
                        is(crate::world::noon_light(grid, x, y) > 2.0)
                    }),
                );
            }
            if var("GAS_STEP", "0") == "1" {
                first_step(&mut app, seed);
            }
        }
    }

    /// What a first bit of light machinery is worth to each cell, over a day.
    ///
    /// A new part takes its share from all the others, so it pays only where
    /// light earns more for each share than the whole body earns now.
    fn first_step(app: &mut App, seed: u64) {
        let mut sums: HashMap<u64, [f32; 4]> = HashMap::new();
        for _ in 0..crate::world::DAY_LENGTH as usize {
            (0..60).for_each(|_| app.update());
            let all = cells(app);
            let (grid, light) = (
                app.world().resource::<WorldGrid>(),
                app.world().resource::<LightGrid>(),
            );
            let (w, h) = (grid.width as f32 * 20.0, grid.height as f32 * 20.0);
            for (cell, pos, _) in all {
                let (x, y) = grid.world_to_tile(pos, w, h);
                let bright: f32 = light.light(x, y).spectrum.bands.iter().sum();
                let mut tile = grid.tile(x, y).clone();
                let build = cell.genes.build();
                let whole = Build {
                    light: 1.0,
                    split: 0.0,
                    vent: 0.0,
                    ..build
                };
                let mut gases = Gases::default();
                let rate = bright * LIGHT_YIELD;
                let lit = gases.feed(&mut tile.clone(), &whole, rate, DT)[0];
                let now = gases.feed(&mut tile, &build, build.light * rate, DT);
                let sum = sums.entry(cell.id).or_default();
                let new = [1.0, lit, now[0] + now[1], MOTOR_COST * build.motor];
                sum.iter_mut().zip(new).for_each(|(s, n)| *s += n);
            }
        }
        // Cells that were there for the whole day. A step of 12, the mean of
        // one mutation upward, out of a whole budget.
        let whole: Vec<_> = sums.values().filter(|s| s[0] >= 119.0).collect();
        let gain = |s: &&[f32; 4]| (s[1] - s[2] + s[3]) / s[0] * 12.0 / 400.0;
        let mut gains: Vec<f32> = whole.iter().map(gain).collect();
        gains.sort_by(f32::total_cmp);
        let mean = |k: usize| whole.iter().map(|s| s[k] / s[0]).sum::<f32>() / whole.len() as f32;
        println!(
            "step,{seed},{},{},{:.4},{:.4},{:.5},{:.5},{:.5}",
            gains.len(),
            gains.iter().filter(|g| **g > 0.0).count(),
            mean(1),
            mean(2),
            gains.iter().sum::<f32>() / gains.len() as f32,
            gains[gains.len() / 10],
            gains[gains.len() * 9 / 10],
        );
    }

    /// Mean horizontal position after a minute in light that grows to the right.
    fn climb(genes: Genes) -> f32 {
        let mut app = chamber(100, 3);
        for y in 0..100 {
            for x in 0..100 {
                let mut light = app.world_mut().resource_mut::<LightGrid>();
                let i = light.idx(x, y);
                light.levels[i].spectrum.bands[0] = x as f32 / 20.0;
            }
        }
        // Drop the crowding term by spreading cells one to a tile.
        for id in 0..200u64 {
            let at = Vec2::new(0.0, 700.0 - id as f32 * 7.0);
            put(&mut app, id + 1, at, 30.0, genes);
        }
        for _ in 0..3600 {
            app.update();
        }
        let all = cells(&mut app);
        all.iter().map(|c| c.1.x).sum::<f32>() / all.len() as f32
    }

    #[test]
    fn sensing_its_own_income_carries_a_cell_uphill() {
        let blind = climb(genes(60, 0, 130, 0));
        let sensing = climb(genes(60, 0, 130, 60));
        let still = climb(genes(60, 0, 0, 60));
        assert!(sensing > blind + 100.0, "{sensing} {blind}");
        assert!(still.abs() < 20.0, "{still}");
    }

    #[test]
    fn births_do_not_depend_on_entity_order_when_places_are_short() {
        let run = |reverse: bool| {
            let mut app = chamber(100, 5);
            let mut ids: Vec<u64> = (1..=495).collect();
            if reverse {
                ids.reverse();
            }
            for id in ids {
                let at = Vec2::new((id % 90) as f32 * 20.0 - 900.0, 0.0);
                put(&mut app, id, at, 59.0, genes(0, 0, 0, 0));
            }
            app.update();
            app.update();
            let rule = app.world().resource::<LivingMicrobes>().clone();
            assert!(rule.refused > 0);
            let all = cells(&mut app);
            assert_eq!(all.len(), CELL_CAP);
            all.iter().map(|c| (c.0.id, c.0.parent)).collect::<Vec<_>>()
        };
        assert_eq!(run(false), run(true));
    }

    #[test]
    fn arrivals_get_genes_that_suit_their_site_and_the_rule_can_be_off() {
        for enabled in [true, false] {
            let mut app = chamber(20, 9);
            app.insert_resource(LivingMicrobes::new(enabled));
            for kind in [MicrobeType::Nutrient, MicrobeType::Photosynthetic] {
                app.world_mut().spawn((
                    Microbe,
                    kind,
                    Position(Vec2::ZERO),
                    Velocity(Vec2::ZERO),
                    Energy {
                        current: 30.0,
                        max: MAX_ENERGY,
                    },
                ));
            }
            app.update();
            let found = cells(&mut app);
            assert_eq!(found.len(), if enabled { 2 } else { 0 });
            if enabled {
                assert_eq!(found[0].0.genes.kind(), MicrobeType::Nutrient);
                assert_eq!(found[1].0.genes.kind(), MicrobeType::Photosynthetic);
                assert_ne!(found[0].0.root, found[1].0.root);
            }
        }
    }

    /// Lit water over nutrient-rich vents, closed to arrivals.
    ///
    /// MICROBE_SEEDS=1,2 MICROBE_MINUTES=60 MICROBE_CONTROL=inherit|scrambled
    /// MICROBE_COLONIES=1 lets daughters stay attached. MICROBE_CONTROL=stick
    /// then scrambles attachment alone. MICROBE_ENGULF=1 lets cells take in
    /// others, and MICROBE_CONTROL=toothless keeps their mouths from closing.
    /// MICROBE_SIZES=1 lets cells evolve over a wide range of sizes.
    /// MICROBE_JOBS=1 lets attached cells take a second job, and
    /// MICROBE_CONTROL=idle has them build the first budget all the same.
    #[test]
    #[ignore = "longitudinal chamber, see docs/ecology.md"]
    fn microbe_trial() {
        let var = |name: &str, default: &str| std::env::var(name).unwrap_or(default.into());
        let minutes: usize = var("MICROBE_MINUTES", "30").parse().unwrap();
        let control = var("MICROBE_CONTROL", "inherit");
        assert!(["inherit", "scrambled", "stick", "toothless", "idle"].contains(&control.as_str()));
        let colonies = var("MICROBE_COLONIES", "0") == "1";
        println!(
            "microbe,seed,minute,cells,roots,generation,light,uptake,motor,sense,divide,light_top,light_bottom,energy,starved,accidents,divisions,refused,stick,attached,mean_colony,largest_colony,mouth,engulfed,eaters,jobs,apart,second_light,second_uptake,second_motor,second_sense,second_mouth,working"
        );
        for seed in var("MICROBE_SEEDS", "1").split(',') {
            let seed: u64 = seed.parse().unwrap();
            let side = 60;
            let mut app = chamber(side, seed);
            let mut rule = app.world_mut().resource_mut::<LivingMicrobes>();
            rule.scrambled = control == "scrambled";
            rule.stick_scrambled = control == "stick";
            rule.colonies = colonies;
            rule.toothless = control == "toothless";
            rule.engulfing = var("MICROBE_ENGULF", "0") == "1";
            rule.jobs = var("MICROBE_JOBS", "0") == "1";
            rule.idle = control == "idle";
            rule.sizes = var("MICROBE_SIZES", "0") == "1";
            app.add_systems(
                PreUpdate,
                |mut light: ResMut<LightGrid>,
                 mut grid: ResMut<WorldGrid>,
                 mut stats: ResMut<SimStats>| {
                    stats.elapsed += DT;
                    crate::world::march_light(&mut light, &grid, stats.elapsed);
                    for y in 0..60 {
                        for x in 0..60 {
                            let tile = grid.tile_mut(x, y);
                            let regen = tile.nutrient_regen;
                            tile.nutrients = (tile.nutrients + regen * DT).min(1.0);
                        }
                    }
                },
            );
            {
                let mut grid = app.world_mut().resource_mut::<WorldGrid>();
                for y in 0..side {
                    for x in 0..side {
                        let tile = grid.tile_mut(x, y);
                        if !tile.kind.is_water() {
                            continue;
                        }
                        // Two vents, fading over about six tiles.
                        let near = [15.0, 45.0]
                            .map(|v: f32| (x as f32 - v).hypot(y as f32 - 58.0))
                            .into_iter()
                            .fold(f32::MAX, f32::min);
                        let strength = (-near / 6.0).exp();
                        tile.nutrient_regen = 0.0002 + 0.012 * strength;
                        tile.nutrients = 0.04 + 0.8 * strength;
                        if near < 2.0 {
                            tile.terrain_flags |= flags::VENT;
                        }
                    }
                }
            }
            for i in 0..120u64 {
                let mut luck = Luck::new(seed, i, 0, 99);
                let top = i < 60;
                let x = luck.next() * 1160.0 - 580.0;
                let y = luck.next() * 200.0 + if top { 280.0 } else { -580.0 };
                let kind = if top {
                    MicrobeType::Photosynthetic
                } else {
                    MicrobeType::Nutrient
                };
                app.world_mut().spawn((
                    Microbe,
                    kind,
                    Position(Vec2::new(x, y)),
                    Velocity(Vec2::ZERO),
                    Energy {
                        current: 30.0,
                        max: MAX_ENERGY,
                    },
                ));
            }
            app.update();
            for minute in 0..=minutes {
                if minute > 0 {
                    for _ in 0..3600 {
                        app.update();
                    }
                }
                if minute % 10 != 0 && minute != minutes {
                    continue;
                }
                let all = cells(&mut app);
                let mean = |f: &dyn Fn(&(Cell, Vec2, f32)) -> f32, keep: &dyn Fn(f32) -> bool| {
                    let kept: Vec<f32> = all.iter().filter(|c| keep(c.1.y)).map(f).collect();
                    kept.iter().sum::<f32>() / kept.len() as f32
                };
                let gene = |f: fn(Build) -> f32| mean(&|c| f(c.0.genes.build()), &|_| true);
                let second =
                    |f: fn(Build) -> f32| mean(&|c| f(c.0.genes.second().build()), &|_| true);
                // Share of the budget that the two jobs spend differently.
                let apart = |c: &(Cell, Vec2, f32)| {
                    let list = |b: Build| [b.light, b.uptake, b.motor, b.sense, b.mouth, b.vent];
                    let (a, b) = (c.0.genes.build(), c.0.genes.second().build());
                    let pairs = list(a).into_iter().zip(list(b));
                    pairs.map(|(a, b)| (a - b).abs()).sum::<f32>() / 2.0
                };
                let balance = |c: &(Cell, Vec2, f32)| {
                    let b = c.0.genes.build();
                    b.light / (b.light + b.uptake).max(1e-6)
                };
                let mut roots: Vec<_> = all.iter().map(|c| c.0.root).collect();
                roots.sort_unstable();
                roots.dedup();
                let mut sizes: HashMap<u64, usize> = HashMap::new();
                for cell in all.iter().filter(|c| c.0.colony != 0) {
                    *sizes.entry(cell.0.colony).or_default() += 1;
                }
                sizes.retain(|_, n| *n > 1);
                let attached: usize = sizes.values().sum();
                let rule = app.world().resource::<LivingMicrobes>();
                println!(
                    "microbe,{seed},{minute},{},{},{:.1},{:.4},{:.4},{:.4},{:.4},{:.2},{:.3},{:.3},{:.2},{},{},{},{},{:.4},{:.4},{:.2},{},{:.4},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
                    all.len(),
                    roots.len(),
                    mean(&|c| c.0.generation as f32, &|_| true),
                    gene(|b| b.light),
                    gene(|b| b.uptake),
                    gene(|b| b.motor),
                    gene(|b| b.sense),
                    gene(|b| b.divide),
                    mean(&balance, &|y| y > 0.0),
                    mean(&balance, &|y| y <= 0.0),
                    mean(&|c| c.2, &|_| true),
                    rule.starved,
                    rule.accidents,
                    rule.divisions,
                    rule.refused,
                    gene(|b| b.stick),
                    attached as f32 / all.len() as f32,
                    all.len() as f32 / (sizes.len() + all.len() - attached) as f32,
                    sizes.values().max().unwrap_or(&1),
                    gene(|b| b.mouth),
                    rule.engulfed,
                    // More of the budget in the mouth than in either way to
                    // feed without prey.
                    gene(|b| f32::from(u8::from(b.mouth > b.light.max(b.uptake)))),
                    mean(&|c| f32::from(c.0.genes.jobs) / 255.0, &|_| true),
                    mean(&apart, &|_| true),
                    second(|b| b.light),
                    second(|b| b.uptake),
                    second(|b| b.motor),
                    second(|b| b.sense),
                    second(|b| b.mouth),
                    mean(
                        &|c| f32::from(u8::from(c.0.job && c.0.colony != 0)),
                        &|_| true
                    ),
                );
                let r = rule.by_size;
                println!("size,{seed},{minute},{r:?}");
                // Energy at which cells split: tenths of the living cells.
                let mut splits: Vec<u8> = all.iter().map(|c| c.0.genes.divide).collect();
                splits.sort_unstable();
                let mut held: Vec<f32> = all.iter().map(|c| c.2).collect();
                held.sort_unstable_by(f32::total_cmp);
                let at = |share: f32| ((held.len() - 1) as f32 * share) as usize;
                if !held.is_empty() {
                    let shares = [0.0, 0.1, 0.5, 0.9, 1.0];
                    println!(
                        "spread,{seed},{minute},{:.1?},{:?}",
                        shares.map(|p| held[at(p)]),
                        shares.map(|p| splits[at(p)])
                    );
                }
            }
        }
    }
}
