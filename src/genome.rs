use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Unique identifier for a species, derived from genome hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, bevy::prelude::Component, Serialize, Deserialize)]
pub struct SpeciesId(pub u64);

impl SpeciesId {
    /// Compute a species hash from the first 32 bytes of a creature genome.
    pub fn from_genome(genome: &Genome) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(&genome.bytes[..32]);
        let result = hasher.finalize();
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&result[..8]);
        SpeciesId(u64::from_be_bytes(bytes))
    }

    /// Compute Hamming distance between two genomes (first 32 bytes).
    pub fn genome_distance(a: &Genome, b: &Genome) -> usize {
        a.bytes[..32]
            .iter()
            .zip(b.bytes[..32].iter())
            .filter(|(x, y)| x != y)
            .count()
    }
}

/// Fixed 128-byte genome. All mutation operates on raw bytes; hash is derived.
/// Layout matches the spec in details.txt section 4.
#[derive(Clone, Debug)]
pub struct Genome {
    pub bytes: [u8; 128],
}

/// Decoded phenotype — all values in [0,1] or natural units, derived from bytes.
#[derive(Clone, Copy, Debug)]
pub struct Phenotype {
    pub speed: f32,              // m/s world units
    pub size: f32,               // multiplier
    pub metabolism: f32,         // energy/s base cost
    pub gill_efficiency: f32,    // O2 uptake multiplier
    pub buoyancy: f32,           // vertical tendency [-1,1]
    pub thermal_pref: f32,       // preferred temp °C
    pub pressure_tolerance: f32, // Pa tolerance
    pub personal_space: f32,     // desired minimum distance from other creatures (10..60)
    pub forage_threshold: f32,    // energy fraction below which food-seeking activates (0.1..0.9)
    pub neural_seed: u32,        // seed for NN weight generation
    pub color: [f32; 3],         // RGB [0,1]
    pub max_health: f32,         // max hit points (80..200)
    pub regeneration: f32,        // health regen per second (0..3)
    pub attack_speed: f32,        // seconds to charge an attack (0.5..5.0)
    pub food_mask: FoodMask,      // bit mask of edible FoodTypes
    pub dietary_flexibility: f32, // 0 = easily locked, 1 = never locks (0.0..1.0)
    pub eye_count: usize,         // number of directional eyes (0..3)
    pub eye_angles: [f32; 3],     // relative angles in radians for eyes 1-3
    pub eye_fov: f32,             // per-eye field of view in radians (0.2..2.0)
    pub vision_range: f32,        // max sight distance (50..200)
    pub color_sensitivity: f32,   // color diff threshold for same-species (0.1..0.5)
    pub sens_peak: f32,           // center of sensitive spectral band (0..N_SPECTRAL_BANDS)
    pub sens_width: f32,          // width of sensitive spectral band (bands)
    pub sens_strength: f32,       // overall sensitivity (0..1)
    pub mark_peak: f32,           // center of reflective marking band (0..N_SPECTRAL_BANDS)
    pub mark_width: f32,          // width of reflective marking band (bands)
    pub mark_strength: f32,       // overall marking strength (0..1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diet {
    Herbivore = 0,
    Carnivore = 1,
    Omnivore = 2,
}

/// Concrete food sources a creature can consume. Stored as bits in a food mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FoodType {
    Plant = 0,
    Meat = 1,
    Nutrient = 2,
}

/// Bit mask of edible `FoodType`s.
pub type FoodMask = u8;

pub const FOOD_PLANT: FoodMask = 1 << FoodType::Plant as u8;
pub const FOOD_MEAT: FoodMask = 1 << FoodType::Meat as u8;
pub const FOOD_NUTRIENT: FoodMask = 1 << FoodType::Nutrient as u8;

impl FoodType {
    pub const ALL: &'static [FoodType] = &[FoodType::Plant, FoodType::Meat, FoodType::Nutrient];

    pub fn mask(self) -> FoodMask {
        1 << self as u8
    }
}

/// Derive the traditional diet category from the food mask.
pub fn derive_diet(food_mask: FoodMask) -> Diet {
    let has_plant = food_mask & FOOD_PLANT != 0;
    let has_meat = food_mask & FOOD_MEAT != 0;
    let has_nutrient = food_mask & FOOD_NUTRIENT != 0;
    if (has_plant || has_nutrient) && !has_meat {
        Diet::Herbivore
    } else if has_meat && !(has_plant || has_nutrient) {
        Diet::Carnivore
    } else {
        Diet::Omnivore
    }
}

// Genome byte offsets (per spec)
const OFF_VERSION: usize = 0;
const OFF_SPEED: usize = 1;
const OFF_SIZE: usize = 2;
const OFF_METABOLISM: usize = 3;
const OFF_GILL_EFF: usize = 4;
const OFF_BUOYANCY: usize = 5;
const OFF_THERMAL_PREF: usize = 6;
const OFF_PRESSURE_TOL: usize = 7;
const OFF_PERSONAL_SPACE: usize = 15;
const OFF_FORAGE_THRESHOLD: usize = 16;
const OFF_NEURAL_SEED: usize = 8; // 4 bytes
pub const OFF_COLOR: usize = 12;      // 3 bytes (RGB, 4th reserved)
const OFF_MAX_HEALTH: usize = 17;
const OFF_REGENERATION: usize = 18;
const OFF_ATTACK_SPEED: usize = 19;
const OFF_FOOD_MASK: usize = 20;  // bit mask of edible FoodTypes
const OFF_DIETARY_FLEX: usize = 21;
const OFF_EYE_COUNT: usize = 22;
const OFF_EYE_ANGLE_1: usize = 23;
const OFF_EYE_ANGLE_2: usize = 24;
const OFF_EYE_ANGLE_3: usize = 25;
const OFF_EYE_FOV: usize = 34;       // per-eye field of view (0.2..2.0 rad)
const OFF_VISION_RANGE: usize = 26;
const OFF_COLOR_SENS: usize = 27;
const OFF_SENS_PEAK: usize = 28;      // spectral sensitivity peak (0..N_SPECTRAL_BANDS)
const OFF_SENS_WIDTH: usize = 29;     // spectral sensitivity width (bands)
const OFF_SENS_STRENGTH: usize = 30;  // overall sensitivity strength (0..1)
const OFF_MARK_PEAK: usize = 31;      // spectral marking peak (0..N_SPECTRAL_BANDS)
const OFF_MARK_WIDTH: usize = 32;     // spectral marking width (bands)
const OFF_MARK_STRENGTH: usize = 33;  // overall marking strength (0..1)

fn map_byte(b: u8, lo: f32, hi: f32) -> f32 {
    lo + (b as f32 / 255.0) * (hi - lo)
}

fn read_u32(bytes: &[u8; 128], off: usize) -> u32 {
    u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
}

impl Genome {
    pub fn from_rng(rng: &mut StdRng) -> Self {
        let mut bytes = [0u8; 128];
        for b in bytes.iter_mut() {
            *b = rng.random::<u8>();
        }
        bytes[OFF_VERSION] = 1;
        // Give newly generated creatures a viable classic diet.
        bytes[OFF_FOOD_MASK] = match rng.random_range(0..3u8) {
            0 => FOOD_PLANT,
            1 => FOOD_MEAT,
            _ => FOOD_PLANT | FOOD_MEAT,
        };
        Self { bytes }
    }

    pub fn decode(&self) -> Phenotype {
        Phenotype {
            speed: map_byte(self.bytes[OFF_SPEED], 10.0, 120.0),
            size: map_byte(self.bytes[OFF_SIZE], 0.3, 2.5),
            metabolism: map_byte(self.bytes[OFF_METABOLISM], 0.5, 5.0),
            gill_efficiency: map_byte(self.bytes[OFF_GILL_EFF], 0.5, 3.0),
            buoyancy: map_byte(self.bytes[OFF_BUOYANCY], -1.0, 1.0),
            thermal_pref: map_byte(self.bytes[OFF_THERMAL_PREF], 0.0, 40.0),
            pressure_tolerance: map_byte(self.bytes[OFF_PRESSURE_TOL], 0.0, 1.0),
            personal_space: map_byte(self.bytes[OFF_PERSONAL_SPACE], 10.0, 60.0),
            forage_threshold: map_byte(self.bytes[OFF_FORAGE_THRESHOLD], 0.1, 0.9),
            neural_seed: read_u32(&self.bytes, OFF_NEURAL_SEED),
            color: [
                self.bytes[OFF_COLOR] as f32 / 255.0,
                self.bytes[OFF_COLOR + 1] as f32 / 255.0,
                self.bytes[OFF_COLOR + 2] as f32 / 255.0,
            ],
            max_health: map_byte(self.bytes[OFF_MAX_HEALTH], 80.0, 200.0),
            regeneration: map_byte(self.bytes[OFF_REGENERATION], 0.0, 3.0),
            attack_speed: map_byte(self.bytes[OFF_ATTACK_SPEED], 0.5, 5.0),
            food_mask: self.bytes[OFF_FOOD_MASK],
            dietary_flexibility: map_byte(self.bytes[OFF_DIETARY_FLEX], 0.0, 1.0),
            eye_count: (self.bytes[OFF_EYE_COUNT] % 4) as usize,
            eye_angles: [
                map_byte(self.bytes[OFF_EYE_ANGLE_1], -std::f32::consts::PI, std::f32::consts::PI),
                map_byte(self.bytes[OFF_EYE_ANGLE_2], -std::f32::consts::PI, std::f32::consts::PI),
                map_byte(self.bytes[OFF_EYE_ANGLE_3], -std::f32::consts::PI, std::f32::consts::PI),
            ],
            eye_fov: map_byte(self.bytes[OFF_EYE_FOV], 0.2, 2.0),
            vision_range: map_byte(self.bytes[OFF_VISION_RANGE], 50.0, 200.0),
            color_sensitivity: map_byte(self.bytes[OFF_COLOR_SENS], 0.1, 0.5),
            sens_peak: map_byte(self.bytes[OFF_SENS_PEAK], 0.0, crate::world::N_SPECTRAL_BANDS as f32),
            sens_width: map_byte(self.bytes[OFF_SENS_WIDTH], 0.5, crate::world::N_SPECTRAL_BANDS as f32),
            sens_strength: map_byte(self.bytes[OFF_SENS_STRENGTH], 0.0, 1.0),
            mark_peak: map_byte(self.bytes[OFF_MARK_PEAK], 0.0, crate::world::N_SPECTRAL_BANDS as f32),
            mark_width: map_byte(self.bytes[OFF_MARK_WIDTH], 0.5, crate::world::N_SPECTRAL_BANDS as f32),
            mark_strength: map_byte(self.bytes[OFF_MARK_STRENGTH], 0.0, 1.0),
        }
    }

    /// Mutate a copy of the genome; does not modify self.
    pub fn mutate(&self, rng: &mut StdRng, params: MutationParams) -> Genome {
        let mut child = self.clone();

        // Bit-flip mutations
        for _ in 0..params.bit_flips {
            let bit = rng.random_range(8u32..1024) as usize; // skip version byte
            child.bytes[bit / 8] ^= 1 << (bit % 8);
        }

        // Gaussian field perturbations on key trait bytes (diet is handled separately).
        for &off in &[OFF_SPEED, OFF_SIZE, OFF_METABOLISM, OFF_GILL_EFF, OFF_THERMAL_PREF, OFF_PERSONAL_SPACE, OFF_FORAGE_THRESHOLD, OFF_MAX_HEALTH, OFF_REGENERATION, OFF_ATTACK_SPEED, OFF_DIETARY_FLEX, OFF_EYE_COUNT, OFF_EYE_ANGLE_1, OFF_EYE_ANGLE_2, OFF_EYE_ANGLE_3, OFF_EYE_FOV, OFF_VISION_RANGE, OFF_COLOR_SENS, OFF_SENS_PEAK, OFF_SENS_WIDTH, OFF_SENS_STRENGTH, OFF_MARK_PEAK, OFF_MARK_WIDTH, OFF_MARK_STRENGTH] {
            if rng.random_range(0.0..1.0_f32) < params.field_gauss_prob {
                let delta = gaussian(rng, params.field_sigma);
                child.bytes[off] = child.bytes[off].saturating_add_signed(delta);
            }
        }

        // Controlled food-preference mutation: flip a random food bit with
        // probability scaled by dietary_flexibility. If the creature would
        // be left with no food source, restore one bit so it stays viable.
        let parent_phenotype = self.decode();
        if rng.random_range(0.0..1.0_f32) < parent_phenotype.dietary_flexibility * params.diet_mutation_prob {
            let idx = rng.random_range(0..FoodType::ALL.len());
            let food = FoodType::ALL[idx];
            child.bytes[OFF_FOOD_MASK] ^= food.mask();
            if child.bytes[OFF_FOOD_MASK] == 0 {
                child.bytes[OFF_FOOD_MASK] = FOOD_PLANT;
            }
        }

        // Neural seed point mutation
        if rng.random_range(0.0..1.0_f32) < 0.05 {
            let off = OFF_NEURAL_SEED + rng.random_range(0usize..4);
            child.bytes[off] ^= rng.random::<u8>();
        }

        child
    }
}

fn gaussian(rng: &mut StdRng, sigma: f32) -> i8 {
    // Box-Muller approximation
    let u1 = rng.random_range(0.0001..1.0_f32);
    let u2 = rng.random_range(0.0001..1.0_f32);
    let z = (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos();
    ((z * sigma) as i8).clamp(-30, 30)
}

#[derive(Clone, Debug)]
pub struct MutationParams {
    pub bit_flips: u32,
    pub field_gauss_prob: f32,
    pub field_sigma: f32,
    /// Base probability that diet changes per birth, scaled by dietary_flexibility.
    pub diet_mutation_prob: f32,
}

impl Default for MutationParams {
    fn default() -> Self {
        Self {
            bit_flips: 2,
            field_gauss_prob: 0.3,
            field_sigma: 10.0,
            diet_mutation_prob: 0.1,
        }
    }
}

/// Seed a new Genome from a deterministic seed u64.
#[allow(dead_code)]
pub fn genome_from_seed(seed: u64) -> Genome {
    let mut rng = StdRng::seed_from_u64(seed);
    Genome::from_rng(&mut rng)
}

// ─── Plant Genome ────────────────────────────────────────────────────────────

/// 32-byte plant genome. Controls growth, shape, color, and food traits.
#[derive(Clone, Debug)]
pub struct PlantGenome {
    pub bytes: [u8; 32],
}

/// Decoded plant phenotype — all values in natural units.
#[derive(Clone, Debug)]
pub struct PlantPhenotype {
    pub max_age: f32,
    pub growth_rate: f32,
    pub max_depth: usize,
    pub max_stems: usize,
    pub segment_length: f32,
    pub base_thickness: f32,
    pub bud_interval: f32,
    #[allow(dead_code)]
    pub bud_energy: f32,
    pub bud_energy_min: f32,
    pub bud_energy_max: f32,
    pub bud_growth_rate: f32, // energy per second added to existing buds
    #[allow(dead_code)]
    pub attraction_radius: f32,
    pub branch_spread: f32,
    pub color: [f32; 3],
    pub nutrient_drip: f32,
}

const PG_VERSION: usize = 0;
const PG_MAX_AGE: usize = 1;
const PG_GROWTH_RATE: usize = 2;
const PG_MAX_DEPTH: usize = 3;
const PG_MAX_STEMS: usize = 4;
const PG_SEGMENT_LEN: usize = 5;
const PG_BASE_THICKNESS: usize = 6;
const PG_BUD_INTERVAL: usize = 7;
const PG_BUD_ENERGY: usize = 8;
const PG_BUD_ENERGY_MIN: usize = 16;
const PG_BUD_ENERGY_MAX: usize = 17;
const PG_BUD_GROWTH_RATE: usize = 18;
const PG_ATTRACTION: usize = 9;
const PG_BRANCH_SPREAD: usize = 10;
const PG_COLOR: usize = 11; // 3 bytes
const PG_NUTRIENT_DRIP: usize = 14;

impl PlantGenome {
    pub fn from_rng(rng: &mut StdRng) -> Self {
        let mut bytes = [0u8; 32];
        for b in bytes.iter_mut() {
            *b = rng.random::<u8>();
        }
        bytes[PG_VERSION] = 1;
        Self { bytes }
    }

    pub fn decode(&self) -> PlantPhenotype {
        PlantPhenotype {
            max_age: map_byte(self.bytes[PG_MAX_AGE], 10.0, 100.0),
            growth_rate: map_byte(self.bytes[PG_GROWTH_RATE], 0.3, 2.0),
            max_depth: map_byte(self.bytes[PG_MAX_DEPTH], 2.0, 10.0) as usize,
            max_stems: map_byte(self.bytes[PG_MAX_STEMS], 5.0, 80.0) as usize,
            segment_length: map_byte(self.bytes[PG_SEGMENT_LEN], 20.0, 60.0),
            base_thickness: map_byte(self.bytes[PG_BASE_THICKNESS], 2.0, 12.0),
            bud_interval: map_byte(self.bytes[PG_BUD_INTERVAL], 1.0, 10.0),
            bud_energy: map_byte(self.bytes[PG_BUD_ENERGY], 5.0, 40.0),
            bud_energy_min: map_byte(self.bytes[PG_BUD_ENERGY_MIN], 2.0, 20.0),
            bud_energy_max: map_byte(self.bytes[PG_BUD_ENERGY_MAX], 10.0, 80.0),
            bud_growth_rate: map_byte(self.bytes[PG_BUD_GROWTH_RATE], 0.05, 0.5),
            attraction_radius: map_byte(self.bytes[PG_ATTRACTION], 20.0, 80.0),
            branch_spread: map_byte(self.bytes[PG_BRANCH_SPREAD], 0.3, 2.0),
            color: [
                self.bytes[PG_COLOR] as f32 / 255.0,
                self.bytes[PG_COLOR + 1] as f32 / 255.0,
                self.bytes[PG_COLOR + 2] as f32 / 255.0,
            ],
            nutrient_drip: map_byte(self.bytes[PG_NUTRIENT_DRIP], 0.01, 0.05),
        }
    }

    #[allow(dead_code)]
    pub fn mutate(&self, rng: &mut StdRng) -> PlantGenome {
        let mut child = self.clone();
        // 1-3 bit flips
        for _ in 0..rng.random_range(1..=3u32) {
            let bit = rng.random_range(8u32..256) as usize;
            child.bytes[bit / 8] ^= 1 << (bit % 8);
        }
        // Gaussian perturbation on trait bytes
        for &off in &[PG_MAX_AGE, PG_GROWTH_RATE, PG_MAX_DEPTH, PG_MAX_STEMS,
                      PG_SEGMENT_LEN, PG_BASE_THICKNESS, PG_BUD_INTERVAL, PG_BUD_ENERGY,
                      PG_BUD_ENERGY_MIN, PG_BUD_ENERGY_MAX, PG_BUD_GROWTH_RATE] {
            if rng.random_range(0.0..1.0_f32) < 0.3 {
                let delta = gaussian(rng, 10.0);
                child.bytes[off] = child.bytes[off].saturating_add_signed(delta);
            }
        }
        child
    }
}
