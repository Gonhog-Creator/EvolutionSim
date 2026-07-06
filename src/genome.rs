use rand::RngExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
/// Unique identifier for a species, derived from genome hash.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, bevy::prelude::Component, Serialize, Deserialize,
)]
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
    pub speed: f32,               // m/s world units
    pub size: f32,                // multiplier
    pub metabolism: f32,          // energy/s base cost
    pub gill_efficiency: f32,     // O2 uptake multiplier
    pub buoyancy: f32,            // vertical tendency [-1,1]
    pub thermal_pref: f32,        // preferred temp °C
    pub pressure_tolerance: f32,  // Pa tolerance
    pub personal_space: f32,      // desired minimum distance from other creatures (10..60)
    pub forage_threshold: f32,    // energy fraction below which food-seeking activates (0.1..0.9)
    pub neural_seed: u32,         // seed for NN weight generation
    pub color: [f32; 3],          // RGB [0,1]
    pub max_health: f32,          // max hit points (80..200)
    pub regeneration: f32,        // health regen per second (0..3)
    pub attack_speed: f32,        // seconds to charge an attack (0.5..5.0)
    pub food_mask: FoodMask,      // bit mask of edible FoodTypes
    pub dietary_flexibility: f32, // 0 = easily locked, 1 = never locks (0.0..1.0)
    pub eye_count: usize,         // number of directional eyes (0..2)
    pub eye_angles: [f32; 2],     // relative angles in radians for eyes 1-2
    pub eye_fov: f32,             // per-eye field of view in radians (0.2..2.0)
    pub vision_range: f32,        // max sight distance (50..200)
    pub color_sensitivity: f32,   // color diff threshold for same-species (0.1..0.5)
    pub sens_peak: f32,           // center of sensitive spectral band (0..N_SPECTRAL_BANDS)
    pub sens_width: f32,          // width of sensitive spectral band (bands)
    pub sens_strength: f32,       // overall sensitivity (0..1)
    pub mark_peak: f32,           // center of reflective marking band (0..N_SPECTRAL_BANDS)
    pub mark_width: f32,          // width of reflective marking band (bands)
    pub mark_strength: f32,       // overall marking strength (0..1)
    pub oscillator_period: f32,   // internal clock period in seconds (2..20)
    pub attack_power: f32,        // neural attack damage multiplier (0.5..3.0)
    pub turn_rate: f32,           // max turn speed in rad/s (derived from size)
    /// Maximum shell integrity (hp absorbed by armor before body takes damage).
    pub shell_strength: f32, // 0..60
    /// Shell repair rate (hp/s) when well fed. Energy cost scales with rate.
    pub shell_repair: f32, // 0..1.5
    /// Seconds from birth to full maturity. Juveniles deal less damage and
    /// take more damage until they finish maturing. (5..60)
    pub maturation_period: f32,
}

/// Decoded body plan — pseudo-segmented visual layout derived from genome bytes.
/// Segments are cosmetic only; physics collider stays a single box.
#[derive(Clone, Debug)]
pub struct BodyPlan {
    /// (offset_x, size_scale) for each visible segment, relative to main body.
    pub segments: Vec<(f32, f32)>,
    /// Tail length as a fraction of body size (0..1.5).
    pub tail_len: f32,
    /// Lateral fin size as a fraction of body size (0..1).
    pub fin_size: f32,
    /// Color gradient: 0 = head brighter, 1 = tail brighter.
    pub gradient_dir: f32,
    /// Extra metabolic cost per segment per second.
    pub segment_metabolic_cost: f32,
    /// Mouth size (0..1). Cosmetic and used for metabolic cost.
    pub mouth_size: f32,
    /// Jaw size (0..1). Cosmetic and used for metabolic cost.
    pub jaw_size: f32,
    /// Gland size (0..1). Cosmetic and used for metabolic cost.
    pub gland_size: f32,
}

impl BodyPlan {
    /// Total metabolic cost per second for all body organs (not including
    /// brain or basal metabolism). Scales with organ size so unused organs
    /// are free.
    pub fn organ_metabolic_cost(&self) -> f32 {
        let mouth_cost = if self.mouth_size > 0.01 {
            self.mouth_size * 0.3
        } else {
            0.0
        };
        let jaw_cost = if self.jaw_size > 0.01 {
            self.jaw_size * 0.5
        } else {
            0.0
        };
        let gland_cost = if self.gland_size > 0.01 {
            self.gland_size * 0.4
        } else {
            0.0
        };
        let eye_cost = 0.0; // charged per active eye in the phenotype/sensor system
        let tail_cost = if self.tail_len > 0.05 {
            self.tail_len * 0.2
        } else {
            0.0
        };
        let fin_cost = if self.fin_size > 0.05 {
            self.fin_size * 0.2
        } else {
            0.0
        };
        self.segment_metabolic_cost
            + mouth_cost
            + jaw_cost
            + gland_cost
            + eye_cost
            + tail_cost
            + fin_cost
    }
}

impl Genome {
    /// Decode body plan from genome bytes. Deterministic, no growth simulation.
    pub fn build_body_plan(&self) -> BodyPlan {
        let raw_count = (self.bytes[OFF_BP_SEGMENT_COUNT] % 5) as usize; // 0..4
        let fusion = self.bytes[OFF_BP_FUSION] as f32 / 255.0; // 0..1
        let taper = map_byte(self.bytes[OFF_BP_TAPER], 0.3, 1.0); // segment scale ratio
        let tail_len = map_byte(self.bytes[OFF_BP_TAIL_LEN], 0.0, 1.5);
        let fin_size = map_byte(self.bytes[OFF_BP_FIN_SIZE], 0.0, 1.0);
        let gradient_dir = self.bytes[OFF_BP_GRADIENT] as f32 / 255.0;
        let mouth_size = map_byte(self.bytes[OFF_MOUTH_SIZE], 0.0, 1.0);
        let jaw_size = map_byte(self.bytes[OFF_JAW_SIZE], 0.0, 1.0);
        let gland_size = map_byte(self.bytes[OFF_GLAND_SIZE], 0.0, 1.0);

        // Fusion: high fusion value merges adjacent segments, reducing effective count.
        // Each segment has `fusion` probability of being absorbed into the previous one.
        let mut segments: Vec<(f32, f32)> = Vec::new();
        let mut x_offset = 0.0;
        for i in 0..raw_count {
            // Deterministic "random" from byte index for fusion check
            let fuse_roll = (self.bytes[OFF_BP_FUSION].wrapping_add(i as u8)) as f32 / 255.0;
            if i > 0 && fuse_roll < fusion {
                // Merge: skip this segment, previous one already covers this space
                continue;
            }
            // Each segment is progressively smaller (taper) and offset behind the head
            let scale = taper.powi(i as i32);
            x_offset -= 0.6 * scale; // segments stack behind the head
            segments.push((x_offset, scale));
        }

        let segment_metabolic_cost = segments.len() as f32 * 0.15;

        BodyPlan {
            segments,
            tail_len,
            fin_size,
            gradient_dir,
            segment_metabolic_cost,
            mouth_size,
            jaw_size,
            gland_size,
        }
    }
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

/// Random food mask that is always viable, biased toward meat so the
/// ecosystem starts with more omnivores/carnivores than pure herbivores.
pub fn random_viable_food_mask(rng: &mut impl RngExt) -> FoodMask {
    let mut mask = rng.random::<u8>() & 0b111;
    if mask == 0 {
        mask = FOOD_NUTRIENT;
    }
    // If the random mask has no meat, give it a chance to pick up meat so
    // carnivores and omnivores appear more often at spawn.
    if mask & FOOD_MEAT == 0 && rng.random_range(0.0..1.0_f32) < 0.5 {
        mask |= FOOD_MEAT;
    }
    mask
}

impl FoodType {
    #[allow(dead_code)] // public API for future use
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

/// Heuristic genetic complexity score: a simple additive measure of how much
/// phenotype machinery the creature is running. Body segments, tail, fins, eyes,
/// active sensory/mark systems, and diet versatility all add points. This is not
/// a neural-network size metric (that architecture is fixed), but rather an
/// estimate of expressed genomic complexity.
pub fn genetic_complexity(ph: &Phenotype, bp: &BodyPlan) -> f32 {
    let base = 1.0;
    let body = bp.segments.len() as f32 * 2.0
        + if bp.tail_len > 0.05 { 2.0 } else { 0.0 }
        + if bp.fin_size > 0.05 { 2.0 } else { 0.0 }
        + if bp.mouth_size > 0.05 { 1.0 } else { 0.0 }
        + if bp.jaw_size > 0.05 { 1.5 } else { 0.0 }
        + if bp.gland_size > 0.05 { 1.0 } else { 0.0 };
    let senses = ph.eye_count as f32 * 3.0
        + if ph.color_sensitivity > 0.15 {
            1.0
        } else {
            0.0
        }
        + if ph.sens_strength > 0.1 { 2.0 } else { 0.0 }
        + if ph.mark_strength > 0.1 { 1.0 } else { 0.0 };
    let diet = ph.food_mask.count_ones() as f32 * 1.5;
    base + body + senses + diet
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
pub const OFF_COLOR: usize = 12; // 3 bytes (RGB, 4th reserved)
const OFF_MAX_HEALTH: usize = 17;
const OFF_REGENERATION: usize = 18;
const OFF_ATTACK_SPEED: usize = 19;
pub(crate) const OFF_FOOD_MASK: usize = 20; // bit mask of edible FoodTypes
const OFF_DIETARY_FLEX: usize = 21;
const OFF_EYE_COUNT: usize = 22;
const OFF_EYE_ANGLE_1: usize = 23;
const OFF_EYE_ANGLE_2: usize = 24;
const OFF_EYE_ANGLE_3: usize = 25;
const OFF_EYE_FOV: usize = 34; // per-eye field of view (0.2..2.0 rad)
const OFF_VISION_RANGE: usize = 26;
const OFF_COLOR_SENS: usize = 27;
const OFF_SENS_PEAK: usize = 28; // spectral sensitivity peak (0..N_SPECTRAL_BANDS)
const OFF_SENS_WIDTH: usize = 29; // spectral sensitivity width (bands)
const OFF_SENS_STRENGTH: usize = 30; // overall sensitivity strength (0..1)
const OFF_MARK_PEAK: usize = 31; // spectral marking peak (0..N_SPECTRAL_BANDS)
const OFF_MARK_WIDTH: usize = 32; // spectral marking width (bands)
const OFF_MARK_STRENGTH: usize = 33; // overall marking strength (0..1)
// Body plan bytes (using previously unused space starting at 35)
pub(crate) const OFF_BP_SEGMENT_COUNT: usize = 35; // 0..4 visible segments
pub(crate) const OFF_BP_FUSION: usize = 36; // fusion threshold (0=none, 255=max)
const OFF_BP_TAPER: usize = 37; // head/tail size ratio
const OFF_BP_TAIL_LEN: usize = 38; // tail length multiplier
const OFF_BP_FIN_SIZE: usize = 39; // lateral fin/wing size
const OFF_BP_GRADIENT: usize = 40; // color gradient direction (0=head bright, 255=tail bright)
const OFF_OSC_PERIOD: usize = 41; // oscillator period (2..20 seconds)
const OFF_ATTACK_POWER: usize = 42; // neural attack power multiplier (0.5..3.0)
const OFF_SHELL_STRENGTH: usize = 43; // max shell integrity (0..60 hp)
const OFF_SHELL_REPAIR: usize = 44; // shell repair rate (0..1.5 hp/s)
const OFF_MATURATION: usize = 45; // seconds from birth to maturity (5..60)
// Organ sizes (0..1, where 0 means the organ is absent).
const OFF_MOUTH_SIZE: usize = 46; // mouth size controls eat effectiveness
const OFF_JAW_SIZE: usize = 47; // jaw size controls attack effectiveness
const OFF_GLAND_SIZE: usize = 48; // gland size controls pheromone emission effectiveness

fn map_byte(b: u8, lo: f32, hi: f32) -> f32 {
    lo + (b as f32 / 255.0) * (hi - lo)
}

fn read_u32(bytes: &[u8; 128], off: usize) -> u32 {
    u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
}

impl Genome {
    pub fn from_rng(rng: &mut impl RngExt) -> Self {
        let mut bytes = [0u8; 128];
        for b in bytes.iter_mut() {
            *b = rng.random::<u8>();
        }
        bytes[OFF_VERSION] = 1;
        // Start with a random viable diet, biased toward meat so the population
        // is not exclusively herbivores at spawn.
        bytes[OFF_FOOD_MASK] = random_viable_food_mask(rng);
        bytes[OFF_EYE_COUNT] = 0;
        // Neutral buoyancy — creatures start neutrally buoyant and evolve
        // depth preference through mutation.
        bytes[OFF_BUOYANCY] = 128;
        // No body plan segments, tail, or fins — evolve those later.
        bytes[OFF_BP_SEGMENT_COUNT] = 0;
        bytes[OFF_BP_TAIL_LEN] = 0;
        bytes[OFF_BP_FIN_SIZE] = 0;
        Self { bytes }
    }

    pub fn decode(&self) -> Phenotype {
        let size = map_byte(self.bytes[OFF_SIZE], 0.3, 2.5);
        Phenotype {
            speed: map_byte(self.bytes[OFF_SPEED], 10.0, 120.0),
            size,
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
            eye_count: (self.bytes[OFF_EYE_COUNT] % 3) as usize, // 0, 1, or 2 eyes
            eye_angles: [
                map_byte(
                    self.bytes[OFF_EYE_ANGLE_1],
                    -std::f32::consts::PI,
                    std::f32::consts::PI,
                ),
                map_byte(
                    self.bytes[OFF_EYE_ANGLE_2],
                    -std::f32::consts::PI,
                    std::f32::consts::PI,
                ),
            ],
            eye_fov: map_byte(self.bytes[OFF_EYE_FOV], 0.2, 2.0),
            vision_range: map_byte(self.bytes[OFF_VISION_RANGE], 50.0, 200.0),
            color_sensitivity: map_byte(self.bytes[OFF_COLOR_SENS], 0.1, 0.5),
            sens_peak: map_byte(
                self.bytes[OFF_SENS_PEAK],
                0.0,
                crate::world::N_SPECTRAL_BANDS as f32,
            ),
            sens_width: map_byte(
                self.bytes[OFF_SENS_WIDTH],
                0.5,
                crate::world::N_SPECTRAL_BANDS as f32,
            ),
            sens_strength: map_byte(self.bytes[OFF_SENS_STRENGTH], 0.0, 1.0),
            mark_peak: map_byte(
                self.bytes[OFF_MARK_PEAK],
                0.0,
                crate::world::N_SPECTRAL_BANDS as f32,
            ),
            mark_width: map_byte(
                self.bytes[OFF_MARK_WIDTH],
                0.5,
                crate::world::N_SPECTRAL_BANDS as f32,
            ),
            mark_strength: map_byte(self.bytes[OFF_MARK_STRENGTH], 0.0, 1.0),
            oscillator_period: map_byte(self.bytes[OFF_OSC_PERIOD], 2.0, 20.0),
            attack_power: map_byte(self.bytes[OFF_ATTACK_POWER], 0.5, 3.0),
            turn_rate: 3.0 / size.max(0.1),
            shell_strength: map_byte(self.bytes[OFF_SHELL_STRENGTH], 0.0, 60.0),
            shell_repair: map_byte(self.bytes[OFF_SHELL_REPAIR], 0.0, 1.5),
            maturation_period: map_byte(self.bytes[OFF_MATURATION], 5.0, 60.0),
        }
    }

    /// Mutate a copy of the genome; does not modify self.
    pub fn mutate(&self, rng: &mut impl RngExt, params: MutationParams) -> Genome {
        let mut child = self.clone();

        // Bit-flip mutations
        for _ in 0..params.bit_flips {
            let bit = rng.random_range(8u32..1024) as usize; // skip version byte
            child.bytes[bit / 8] ^= 1 << (bit % 8);
        }

        // Gaussian field perturbations on key trait bytes (diet is handled separately).
        for &off in &[
            OFF_SPEED,
            OFF_SIZE,
            OFF_METABOLISM,
            OFF_GILL_EFF,
            OFF_THERMAL_PREF,
            OFF_PERSONAL_SPACE,
            OFF_FORAGE_THRESHOLD,
            OFF_MAX_HEALTH,
            OFF_REGENERATION,
            OFF_ATTACK_SPEED,
            OFF_DIETARY_FLEX,
            OFF_EYE_COUNT,
            OFF_EYE_ANGLE_1,
            OFF_EYE_ANGLE_2,
            OFF_EYE_ANGLE_3,
            OFF_EYE_FOV,
            OFF_VISION_RANGE,
            OFF_COLOR_SENS,
            OFF_SENS_PEAK,
            OFF_SENS_WIDTH,
            OFF_SENS_STRENGTH,
            OFF_MARK_PEAK,
            OFF_MARK_WIDTH,
            OFF_MARK_STRENGTH,
            OFF_BP_SEGMENT_COUNT,
            OFF_BP_FUSION,
            OFF_BP_TAPER,
            OFF_BP_TAIL_LEN,
            OFF_BP_FIN_SIZE,
            OFF_BP_GRADIENT,
            OFF_OSC_PERIOD,
            OFF_ATTACK_POWER,
            OFF_SHELL_STRENGTH,
            OFF_SHELL_REPAIR,
            OFF_MATURATION,
            OFF_MOUTH_SIZE,
            OFF_JAW_SIZE,
            OFF_GLAND_SIZE,
        ] {
            if rng.random_range(0.0..1.0_f32) < params.field_gauss_prob {
                let delta = gaussian(rng, params.field_sigma);
                child.bytes[off] = child.bytes[off].saturating_add_signed(delta);
            }
        }

        // Controlled food-preference mutation: flip a random food bit with
        // probability scaled by dietary_flexibility. If the creature would
        // be left with no food source, restore one bit so it stays viable.
        //
        // Gradual-transition rule: pure herbivores may only add meat, and pure
        // carnivores may only add plant/nutrient, so a diet switch always goes
        // through an omnivore intermediate. Only omnivores can flip any bit.
        let parent_phenotype = self.decode();
        if rng.random_range(0.0..1.0_f32)
            < parent_phenotype.dietary_flexibility * params.diet_mutation_prob
        {
            let current_mask = child.bytes[OFF_FOOD_MASK];
            let has_meat = current_mask & FOOD_MEAT != 0;
            let has_plant_or_nutrient = current_mask & (FOOD_PLANT | FOOD_NUTRIENT) != 0;
            let allowed: &[FoodType] = if has_meat && has_plant_or_nutrient {
                // Omnivore: free to add or remove any food type.
                &[FoodType::Plant, FoodType::Meat, FoodType::Nutrient]
            } else if has_meat {
                // Carnivore: may only add plant/nutrient to become omnivore.
                &[FoodType::Plant, FoodType::Nutrient]
            } else {
                // Herbivore: may only add meat to become omnivore.
                &[FoodType::Meat]
            };
            let idx = rng.random_range(0..allowed.len());
            let food = allowed[idx];
            child.bytes[OFF_FOOD_MASK] ^= food.mask();
            if child.bytes[OFF_FOOD_MASK] == 0 {
                child.bytes[OFF_FOOD_MASK] = FOOD_NUTRIENT;
            }
        }

        // Neural seed point mutation
        if rng.random_range(0.0..1.0_f32) < 0.05 {
            let off = OFF_NEURAL_SEED + rng.random_range(0usize..4);
            child.bytes[off] ^= rng.random::<u8>();
        }

        child
    }

    /// Sexual reproduction: uniform crossover with another parent, then mutate.
    pub fn crossover_and_mutate(
        &self,
        other: &Genome,
        rng: &mut impl RngExt,
        params: MutationParams,
    ) -> Genome {
        let mut child = self.clone();
        // Uniform crossover: for each byte, randomly pick from either parent.
        // Preserve version byte from self.
        for i in 1..128 {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                child.bytes[i] = other.bytes[i];
            }
        }
        // Apply the same mutation pipeline as asexual reproduction.
        child.mutate(rng, params)
    }
}

fn gaussian(rng: &mut impl RngExt, sigma: f32) -> i8 {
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
            diet_mutation_prob: 0.3,
        }
    }
}

// ─── Plant Genome ────────────────────────────────────────────────────────────

/// 32-byte plant genome. Controls growth, shape, color, and food traits.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlantGenome {
    pub bytes: [u8; 32],
}

/// Decoded plant phenotype — all values in natural units.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlantPhenotype {
    #[allow(dead_code)]
    pub max_age: f32,
    pub growth_rate: f32,
    pub max_depth: usize,
    pub max_stems: usize,
    pub segment_length: f32,
    pub base_thickness: f32,
    pub bud_interval: f32,
    pub bud_energy_min: f32,
    pub bud_energy_max: f32,
    pub bud_growth_rate: f32, // energy per second added to existing buds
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
const PG_BUD_ENERGY_MIN: usize = 16;
const PG_BUD_ENERGY_MAX: usize = 17;
const PG_BUD_GROWTH_RATE: usize = 18;
const PG_BRANCH_SPREAD: usize = 10;
const PG_COLOR: usize = 11; // 3 bytes
const PG_NUTRIENT_DRIP: usize = 14;

impl PlantGenome {
    pub fn from_rng(rng: &mut impl RngExt) -> Self {
        let mut bytes = [0u8; 32];
        for b in bytes.iter_mut() {
            *b = rng.random::<u8>();
        }
        bytes[PG_VERSION] = 1;
        Self { bytes }
    }

    /// Produce a mutated copy of this plant genome (Gaussian byte perturbation
    /// across every trait byte except the version). Used by spore reproduction
    /// so plant populations can co-evolve with the creatures that eat them.
    pub fn mutate(&self, rng: &mut impl RngExt, sigma: f32, rate: f32) -> PlantGenome {
        let mut child = self.clone();
        for i in 1..child.bytes.len() {
            if rng.random_range(0.0..1.0_f32) < rate {
                let delta = gaussian(rng, sigma);
                child.bytes[i] = child.bytes[i].saturating_add_signed(delta);
            }
        }
        child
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
            bud_energy_min: map_byte(self.bytes[PG_BUD_ENERGY_MIN], 2.0, 20.0),
            bud_energy_max: map_byte(self.bytes[PG_BUD_ENERGY_MAX], 10.0, 50.0),
            bud_growth_rate: map_byte(self.bytes[PG_BUD_GROWTH_RATE], 0.05, 0.5),
            branch_spread: map_byte(self.bytes[PG_BRANCH_SPREAD], 0.3, 2.0),
            color: [
                self.bytes[PG_COLOR] as f32 / 255.0,
                self.bytes[PG_COLOR + 1] as f32 / 255.0,
                self.bytes[PG_COLOR + 2] as f32 / 255.0,
            ],
            nutrient_drip: map_byte(self.bytes[PG_NUTRIENT_DRIP], 0.02, 0.15),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn genome_decode_roundtrip() {
        let mut rng = StdRng::seed_from_u64(123);
        let genome = Genome::from_rng(&mut rng);
        let pheno = genome.decode();
        assert!(pheno.speed >= 10.0 && pheno.speed <= 120.0);
        assert!(pheno.size >= 0.3 && pheno.size <= 2.5);
        assert!(pheno.metabolism >= 0.5 && pheno.metabolism <= 5.0);
        assert!(pheno.max_health >= 80.0 && pheno.max_health <= 200.0);
        assert!(pheno.eye_count <= 2);
    }

    #[test]
    fn genome_from_rng_produces_simple_creatures() {
        let mut rng = StdRng::seed_from_u64(42);
        let genome = Genome::from_rng(&mut rng);
        let pheno = genome.decode();
        assert_eq!(pheno.eye_count, 0);
        assert!(
            genome.bytes[OFF_FOOD_MASK] != 0,
            "spawn must have a viable diet"
        );
        assert_eq!(genome.bytes[OFF_BP_SEGMENT_COUNT] % 5, 0);
    }

    #[test]
    fn mutation_is_deterministic() {
        let parent = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let params = MutationParams::default();
        let child1 = parent.mutate(&mut StdRng::seed_from_u64(999), params.clone());
        let child2 = parent.mutate(&mut StdRng::seed_from_u64(999), params);
        assert_eq!(child1.bytes, child2.bytes);
    }

    #[test]
    fn mutation_changes_some_bytes() {
        let parent = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let child = parent.mutate(&mut StdRng::seed_from_u64(7), MutationParams::default());
        let diffs = parent
            .bytes
            .iter()
            .zip(child.bytes.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert!(diffs > 0);
    }

    #[test]
    fn mutation_preserves_version_byte() {
        let parent = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let version = parent.bytes[OFF_VERSION];
        let child = parent.mutate(&mut StdRng::seed_from_u64(7), MutationParams::default());
        assert_eq!(child.bytes[OFF_VERSION], version);
    }

    #[test]
    fn mutation_never_loses_all_food_sources() {
        let parent = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let params = MutationParams {
            diet_mutation_prob: 1.0,
            ..Default::default()
        };
        let mut current = parent;
        for _ in 0..100 {
            current = current.mutate(&mut StdRng::seed_from_u64(3), params.clone());
            assert!(current.bytes[OFF_FOOD_MASK] != 0);
        }
    }

    #[test]
    fn species_id_is_deterministic() {
        let genome = Genome::from_rng(&mut StdRng::seed_from_u64(55));
        let id1 = SpeciesId::from_genome(&genome);
        let id2 = SpeciesId::from_genome(&genome);
        assert_eq!(id1, id2);
    }

    #[test]
    fn species_id_differs_for_different_genomes() {
        let g1 = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let g2 = Genome::from_rng(&mut StdRng::seed_from_u64(2));
        assert_ne!(SpeciesId::from_genome(&g1), SpeciesId::from_genome(&g2));
    }

    #[test]
    fn genome_distance_is_symmetric() {
        let g1 = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let g2 = Genome::from_rng(&mut StdRng::seed_from_u64(2));
        let d12 = SpeciesId::genome_distance(&g1, &g2);
        let d21 = SpeciesId::genome_distance(&g2, &g1);
        assert_eq!(d12, d21);
    }

    #[test]
    fn body_plan_no_segments_for_simple_creature() {
        let genome = Genome::from_rng(&mut StdRng::seed_from_u64(42));
        let bp = genome.build_body_plan();
        assert!(bp.segments.is_empty());
        assert_eq!(bp.tail_len, 0.0);
        assert_eq!(bp.fin_size, 0.0);
        assert_eq!(bp.segment_metabolic_cost, 0.0);
    }

    #[test]
    fn body_plan_produces_segments_when_enabled() {
        let mut genome = Genome::from_rng(&mut StdRng::seed_from_u64(42));
        genome.bytes[OFF_BP_SEGMENT_COUNT] = 3;
        genome.bytes[OFF_BP_FUSION] = 0;
        genome.bytes[OFF_BP_TAPER] = 128;
        let bp = genome.build_body_plan();
        assert_eq!(bp.segments.len(), 3);
        assert!(bp.segment_metabolic_cost > 0.0);
        for &(offset_x, _) in &bp.segments {
            assert!(offset_x < 0.0);
        }
    }

    #[test]
    fn crossover_and_mutate_preserves_version_byte() {
        let parent_a = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let parent_b = Genome::from_rng(&mut StdRng::seed_from_u64(2));
        let version_a = parent_a.bytes[OFF_VERSION];
        let child = parent_a.crossover_and_mutate(
            &parent_b,
            &mut StdRng::seed_from_u64(99),
            MutationParams::default(),
        );
        assert_eq!(
            child.bytes[OFF_VERSION], version_a,
            "Child should preserve version byte from parent A"
        );
    }

    #[test]
    fn crossover_and_mutate_is_deterministic() {
        let parent_a = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let parent_b = Genome::from_rng(&mut StdRng::seed_from_u64(2));
        let params = MutationParams::default();
        let child1 = parent_a.crossover_and_mutate(
            &parent_b,
            &mut StdRng::seed_from_u64(999),
            params.clone(),
        );
        let child2 =
            parent_a.crossover_and_mutate(&parent_b, &mut StdRng::seed_from_u64(999), params);
        assert_eq!(child1.bytes, child2.bytes);
    }

    #[test]
    fn crossover_and_mutate_differs_from_both_parents() {
        let parent_a = Genome::from_rng(&mut StdRng::seed_from_u64(1));
        let parent_b = Genome::from_rng(&mut StdRng::seed_from_u64(2));
        let child = parent_a.crossover_and_mutate(
            &parent_b,
            &mut StdRng::seed_from_u64(7),
            MutationParams::default(),
        );
        let diffs_a = parent_a
            .bytes
            .iter()
            .zip(child.bytes.iter())
            .filter(|(a, b)| a != b)
            .count();
        let diffs_b = parent_b
            .bytes
            .iter()
            .zip(child.bytes.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert!(diffs_a > 0, "Child should differ from parent A");
        assert!(diffs_b > 0, "Child should differ from parent B");
    }

    #[test]
    fn oscillator_period_decodes_in_range() {
        let mut rng = StdRng::seed_from_u64(123);
        let genome = Genome::from_rng(&mut rng);
        let pheno = genome.decode();
        assert!(
            pheno.oscillator_period >= 2.0 && pheno.oscillator_period <= 20.0,
            "oscillator_period should be 2..20, got {}",
            pheno.oscillator_period
        );
    }

    #[test]
    fn attack_power_decodes_in_range() {
        let mut rng = StdRng::seed_from_u64(123);
        let genome = Genome::from_rng(&mut rng);
        let pheno = genome.decode();
        assert!(
            pheno.attack_power >= 0.5 && pheno.attack_power <= 3.0,
            "attack_power should be 0.5..3.0, got {}",
            pheno.attack_power
        );
    }

    #[test]
    fn shell_and_maturation_decode_in_range() {
        let g = Genome::from_rng(&mut StdRng::seed_from_u64(7));
        let p = g.decode();
        assert!(p.shell_strength >= 0.0 && p.shell_strength <= 60.0);
        assert!(p.shell_repair >= 0.0 && p.shell_repair <= 1.5);
        assert!(p.maturation_period >= 5.0 && p.maturation_period <= 60.0);
    }

    #[test]
    fn plant_genome_mutation_is_deterministic_and_changes_bytes() {
        let parent = PlantGenome::from_rng(&mut StdRng::seed_from_u64(11));
        let a = parent.mutate(&mut StdRng::seed_from_u64(99), 10.0, 0.5);
        let b = parent.mutate(&mut StdRng::seed_from_u64(99), 10.0, 0.5);
        assert_eq!(a.bytes, b.bytes, "plant mutation must be deterministic");
        assert_ne!(
            parent.bytes, a.bytes,
            "plant mutation must change something"
        );
        assert_eq!(a.bytes[0], parent.bytes[0], "version byte preserved");
    }

    #[test]
    fn body_plan_fusion_reduces_segment_count() {
        let mut genome = Genome::from_rng(&mut StdRng::seed_from_u64(42));
        genome.bytes[OFF_BP_SEGMENT_COUNT] = 4;
        genome.bytes[OFF_BP_FUSION] = 255;
        genome.bytes[OFF_BP_TAPER] = 128;
        let bp = genome.build_body_plan();
        assert!(bp.segments.len() < 4);
    }
}
