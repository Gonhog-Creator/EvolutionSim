use rand::RngExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
/// Unique identifier for a species, derived from genome hash.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    bevy::prelude::Component,
    Serialize,
    Deserialize,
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
    /// Body links from tail to head. Empty in worlds without jointed animals
    /// and in animals saved before links could be copied. Those read three
    /// links from the gait bytes.
    pub links: Vec<LinkGene>,
    /// How fast the skin beats water backwards with cilia. `None` in animals
    /// that did not start as a clump of cells. Their mouths draw water for free.
    pub cilia: Option<u8>,
}

/// Genes of one body link: length, width, stiffness, muscle, delay of the
/// stroke behind the link before it, and fin. Then those of its pair of limbs:
/// length, thickness, blade, muscle, delay behind the link, delay of the right
/// limb behind the left, resting angle, and how far the blade gives way.
pub type LinkGene = [u8; LINK_GENES];
pub const LINK_GENES: usize = 14;
/// Links without limb genes, as in saves from before limbs.
const LIMBLESS: usize = 6;
/// First byte of a saved genome whose links have limb genes.
const WITH_LIMBS: u8 = 2;
/// The same, followed by one gene for cilia.
const WITH_CILIA: u8 = 3;
/// Genes that go around a circle.
const WRAPS: [usize; 3] = [LINK_LAG, 10, 11];
/// No limbs yet, and average values for what they would be like.
const NO_LIMBS: [u8; 8] = [100, 128, 128, 128, 0, 0, 128, 128];
const LINK_LAG: usize = 4;
/// Chance per birth that one link is copied, and that one is lost. The rate is
/// an assumption. Equal chances leave the direction to selection.
const LINK_CHANGE: f32 = 0.03;
/// Generations of drift before the first animals. Chosen so that a gene has
/// forgotten where it began and links were copied and lost about nine times.
pub const FORMING: u32 = 300;

/// One link of the decoded body. Lengths are in links of a middling animal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    pub length: f64,
    pub width: f64,
    /// Width that thin membranes add at the sides, for the water only.
    pub fin: f64,
    pub stiffness: f64,
    pub strength: f64,
    /// Delay behind the link before it, in radians.
    pub lag: f64,
    pub limb: Option<Limb>,
}

/// A pair of limbs, one on each side of a link. Thickness and blade are widths
/// as in `Link`. The blade stands across the plane of the body, like an oar's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limb {
    pub length: f64,
    pub width: f64,
    pub blade: f64,
    pub stiffness: f64,
    pub strength: f64,
    /// Delay behind the rhythm of the link, for the left and the right limb.
    pub lag: [f64; 2],
    /// Resting angle from straight out, positive towards the head.
    pub rest: f64,
    /// Share of the blade that folds away when water pushes on its front.
    pub give: f64,
}

impl Limb {
    /// `None` in the lower half of the length gene, so a limb has to appear as
    /// a bump before it can grow.
    fn decode(gene: &[u8]) -> Option<Self> {
        let g: [f64; 8] = std::array::from_fn(|i| f64::from(gene[i]) / 255.0);
        let turn = |v: f64| v * 255.0 / 256.0 * std::f64::consts::TAU;
        (g[0] > 0.5).then(|| Self {
            length: 0.05 + (g[0] - 0.5) * 2.3,
            width: 0.1 + g[1] * 0.7,
            blade: g[2] * 1.5,
            stiffness: 1.0,
            strength: g[3] * 200.0,
            lag: [turn(g[4]), turn(g[4]) + turn(g[5])],
            rest: (g[6] - 0.5) * 2.0,
            give: g[7] * 0.9,
        })
    }

    /// Tissue in both limbs.
    pub fn volume(&self) -> f64 {
        2.0 * self.length * (self.width * self.width + FIN_TISSUE * self.blade)
    }
}

/// Thickness of a fin, as a share of what a body of its width would weigh.
const FIN_TISSUE: f64 = 0.1;

impl Link {
    fn decode(gene: LinkGene) -> Self {
        let g = gene.map(|b| f64::from(b) / 255.0);
        let map = |v: f64, lo: f64, hi: f64| lo + v * (hi - lo);
        Self {
            length: map(g[0], 0.2, 2.0),
            width: map(g[1], 0.2, 2.0),
            stiffness: map(g[2], 0.3, 2.0),
            strength: g[3] * 200.0,
            // 256 steps around the circle, so mutation can wrap.
            lag: g[LINK_LAG] * 255.0 / 256.0 * std::f64::consts::TAU,
            // Nothing in the lower half, so a fin has to appear before it grows.
            fin: (g[5] - 0.5).max(0.0) * 3.0,
            limb: Limb::decode(&gene[LIMBLESS..]),
        }
    }

    /// Only for links without limbs, such as those of the older genes.
    pub(crate) fn encode(&self) -> LinkGene {
        let byte = |v: f64, lo: f64, hi: f64| ((v - lo) / (hi - lo) * 255.0).round() as u8;
        let mut gene = [0; LINK_GENES];
        gene[..LIMBLESS].copy_from_slice(&[
            byte(self.length, 0.2, 2.0),
            byte(self.width, 0.2, 2.0),
            byte(self.stiffness, 0.3, 2.0),
            byte(self.strength, 0.0, 200.0),
            (self.lag / std::f64::consts::TAU * 256.0).round() as u8,
            if self.fin > 0.0 {
                byte(self.fin, -1.5, 1.5)
            } else {
                100
            },
        ]);
        gene[LIMBLESS..].copy_from_slice(&NO_LIMBS);
        gene
    }

    /// Tissue in this link without its limbs.
    pub fn trunk(&self) -> f64 {
        self.length * (self.width * self.width + FIN_TISSUE * self.fin)
    }

    /// Tissue in this link and its limbs. A link of length 1 and width 1 holds 1.
    pub fn volume(&self) -> f64 {
        self.trunk() + self.limb.map_or(0.0, |l| l.volume())
    }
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
    /// Seconds from birth to full maturity. Juveniles deal less damage and
    /// take more damage until they finish maturing. (5..60)
    pub maturation_period: f32,
    /// Fraction of the mother's max energy endowed to each offspring at
    /// birth. The endowment is paid entirely from the mother's energy store
    /// plus a reproductive overhead, so it is the evolvable lever balancing
    /// offspring quality against brood frequency. (0.2..0.6)
    pub maternal_investment: f32,
    /// Whether it is priced and fed by what its body weighs. True for animals
    /// that began as clumps of cells.
    pub by_weight: bool,
}

/// `size` is a length: it sets the width of the body. Older rules take it for
/// a weight, so tiny animals pay far too much and also eat far too much. A
/// weight grows with length to the 3, and resting upkeep with weight to the
/// 0.75 (Kleiber's law). Intake keeps pace with upkeep.
impl Phenotype {
    /// The size its body really has, see `JointedBody::new`.
    fn width(&self) -> f32 {
        self.size.clamp(0.5, 3.0)
    }

    /// Resting upkeep over that of an animal of size 1.
    pub fn upkeep_share(&self) -> f32 {
        if self.by_weight {
            self.width().powf(2.25)
        } else {
            self.size.powf(0.75)
        }
    }

    /// Tissue and reserve over those of an animal of size 1.
    pub fn tissue_share(&self) -> f32 {
        if self.by_weight {
            self.width().powi(3)
        } else {
            self.size.powf(0.75)
        }
    }

    /// Bites over those of older rules, which grow with length.
    pub fn bite_share(&self) -> f32 {
        if self.by_weight {
            self.width().powf(1.25)
        } else {
            1.0
        }
    }

    /// What the gut takes in, over that of an animal of size 1.
    pub fn gut_share(&self) -> f32 {
        if self.by_weight {
            self.upkeep_share()
        } else {
            1.0
        }
    }

    /// Width of an open mouth that strains water, where the jaw is this large.
    /// No mouth of older rules is smaller than 5.
    pub fn gape(&self, jaw: f32) -> f32 {
        if self.by_weight {
            (8.0 * jaw).clamp(5.0, 8.0) * self.bite_share()
        } else {
            let whole = 8.0 * self.size;
            (jaw * whole).min(whole).max(5.0)
        }
    }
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
    /// Body silhouette variant index (0..4). Cosmetic only.
    pub body_style: u8,
    /// Segment silhouette variant index (0..3). Cosmetic only.
    pub segment_style: u8,
    /// Tail silhouette variant index (0..4). Cosmetic only.
    pub tail_style: u8,
    /// Fin silhouette variant index (0..3). Cosmetic only.
    pub fin_style: u8,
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

        // Cosmetic style indices derived from existing genome bytes so no new
        // genome space is consumed and golden snapshots are unaffected.
        let body_style = self.bytes[OFF_SPEED] % 4;
        let segment_style = self.bytes[OFF_BP_FUSION] % 3;
        let tail_style = self.bytes[OFF_BP_TAIL_LEN] % 4;
        let fin_style = self.bytes[OFF_BP_FIN_SIZE] % 3;

        BodyPlan {
            segments,
            tail_len,
            fin_size,
            gradient_dir,
            segment_metabolic_cost,
            mouth_size,
            jaw_size,
            gland_size,
            body_style,
            segment_style,
            tail_style,
            fin_style,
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
pub(crate) const OFF_METABOLISM: usize = 3;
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
const OFF_MATURATION: usize = 43; // seconds from birth to maturity (5..60)
// Organ sizes (0..1, where 0 means the organ is absent).
const OFF_MOUTH_SIZE: usize = 44; // mouth size controls eat effectiveness
const OFF_JAW_SIZE: usize = 45; // jaw size controls attack effectiveness
const OFF_GLAND_SIZE: usize = 46; // gland size controls pheromone emission effectiveness
const OFF_MATERNAL: usize = 47; // maternal investment: fraction of the mother's max energy endowed to each offspring

/// Skeleton and muscle rhythm for jointed worlds: three lengths, three widths,
/// two stiffnesses, two strengths, lag and frequency. Other worlds ignore them.
const OFF_GAIT: usize = 64;
const GAIT_BYTES: usize = 12;
const GAIT_LAG: usize = 10;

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
        Self {
            bytes,
            links: Vec::new(),
            cilia: None,
        }
    }

    /// Preferred temperature in °C, without decoding the rest.
    pub fn thermal_pref(&self) -> f32 {
        map_byte(self.bytes[OFF_THERMAL_PREF], 0.0, 40.0)
    }

    pub fn decode(&self) -> Phenotype {
        let size = map_byte(self.bytes[OFF_SIZE], 0.3, 2.5);
        Phenotype {
            by_weight: self.cilia.is_some(),
            speed: map_byte(self.bytes[OFF_SPEED], 0.5, 2.0),
            size,
            metabolism: map_byte(self.bytes[OFF_METABOLISM], 0.5, 5.0),
            gill_efficiency: map_byte(self.bytes[OFF_GILL_EFF], 0.5, 3.0),
            buoyancy: map_byte(self.bytes[OFF_BUOYANCY], -1.0, 1.0),
            thermal_pref: self.thermal_pref(),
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
            maturation_period: map_byte(self.bytes[OFF_MATURATION], 5.0, 60.0),
            // Floor at 0.2: mothers may not endow less than 20% of their max
            // energy per offspring, bounding the r-strategy edge — cheaper
            // young would turn "pump out children" into the dominant strategy
            // regardless of offspring survival. Ceiling 0.6: the sim has no
            // post-birth provisioning, so offspring must be independent at
            // birth; real breeders whose young fend for themselves invest a
            // few percent (fish) to ~30% (mammals, per litter) of adult body
            // energy. Within that band selection tunes the trade-off between
            // brood size and offspring survival.
            maternal_investment: map_byte(self.bytes[OFF_MATERNAL], 0.2, 0.6),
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
            OFF_MATURATION,
            OFF_MOUTH_SIZE,
            OFF_JAW_SIZE,
            OFF_GLAND_SIZE,
            OFF_MATERNAL,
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

    pub(crate) fn gait_bytes(&self) -> [u8; GAIT_BYTES] {
        std::array::from_fn(|i| self.bytes[OFF_GAIT + i])
    }

    /// For tests and controlled experiments only.
    #[cfg(test)]
    pub(crate) fn set_gait_bytes(&mut self, bytes: [u8; GAIT_BYTES]) {
        self.bytes[OFF_GAIT..OFF_GAIT + GAIT_BYTES].copy_from_slice(&bytes);
        self.links.clear();
    }

    /// The body, tail first.
    pub fn body_links(&self) -> Vec<Link> {
        if !self.links.is_empty() {
            return self.links.iter().map(|gene| Link::decode(*gene)).collect();
        }
        let g = self.gait_bytes().map(|b| f64::from(b) / 255.0);
        let map = |v: f64, lo: f64, hi: f64| lo + v * (hi - lo);
        (0..3)
            .map(|i| {
                // These genes had one width for body and fin together.
                let span = map(g[3 + i], 0.65, 1.45);
                Link {
                    length: map(g[i], 0.72, 1.35),
                    width: span.min(0.95),
                    fin: (span - 0.95).max(0.0),
                    stiffness: map(g[6 + i.min(1)], 0.75, 1.30),
                    strength: g[8 + i.min(1)] * 200.0,
                    lag: if i == 1 {
                        g[GAIT_LAG] * 255.0 / 256.0 * std::f64::consts::TAU
                    } else {
                        0.0
                    },
                    limb: None,
                }
            })
            .collect()
    }

    /// Strokes per second.
    pub fn stroke_rate(&self) -> f64 {
        0.5 + f64::from(self.gait_bytes()[GAIT_BYTES - 1]) / 255.0 * 3.5
    }

    /// Energy that an adult can store. Animals that began as clumps of cells
    /// store it in proportion to their weight. Older rules give a tiny animal
    /// nearly as much as a large one, so its young cost it far more than they
    /// need.
    pub fn reserve(&self) -> f32 {
        let body = self.decode();
        if body.by_weight {
            100.0 * body.tissue_share()
        } else {
            60.0 + 40.0 * body.size
        }
    }

    /// Make this the first body of a clump of cells: a ball without fins, limbs
    /// or muscle, driven by the flagella its cells had. All else has to evolve.
    pub fn round_up(&mut self, energy: f32, motor: u8) {
        // A link is 0.3 thick for each unit of width, so this one is round.
        let ball = Link {
            length: 0.6,
            width: 2.0,
            fin: 0.0,
            stiffness: 1.0,
            strength: 0.0,
            lag: 0.0,
            limb: None,
        };
        self.links = vec![ball.encode()];
        self.cilia = Some(motor);
        self.bytes[OFF_GAIT + GAIT_BYTES - 1] = 0;
        // Nor does it have the parts that an animal pays for, but for a mouth.
        for part in [
            OFF_EYE_COUNT,
            OFF_JAW_SIZE,
            OFF_GLAND_SIZE,
            OFF_BP_SEGMENT_COUNT,
            OFF_BP_TAIL_LEN,
            OFF_BP_FIN_SIZE,
        ] {
            self.bytes[part] = 0;
        }
        // As large as the cells can fill, so nothing of them is lost.
        let size = (energy / 100.0).cbrt().clamp(0.3, 2.5);
        self.bytes[OFF_SIZE] = ((size - 0.3) / 2.2 * 255.0).round().min(255.0) as u8;
    }

    /// For experiments: muscle and rhythm that a first body did not evolve.
    #[cfg(test)]
    pub(crate) fn give_muscle(&mut self, [strength, rhythm]: [u8; 2]) {
        self.links[0][3] = strength;
        self.bytes[OFF_GAIT + GAIT_BYTES - 1] = rhythm;
    }

    /// Write the body down as a list, which mutation can then lengthen.
    pub fn list_links(&mut self) {
        if self.links.is_empty() {
            self.links = self.body_links().iter().map(Link::encode).collect();
        }
    }

    /// The child of two parents has as many links as the first. Each gene may
    /// come from the other parent, from the same relative place on its body.
    pub(crate) fn mix_links(&mut self, other: &Genome, rng: &mut impl RngExt) {
        let mut other = other.clone();
        other.list_links();
        self.list_links();
        let count = self.links.len();
        for (i, gene) in self.links.iter_mut().enumerate() {
            let there = &other.links[(2 * i + 1) * other.links.len() / (2 * count)];
            for (mine, theirs) in gene.iter_mut().zip(there) {
                if rng.random_range(0.0..1.0_f32) < 0.5 {
                    *mine = *theirs;
                }
            }
        }
        if let (Some(mine), Some(theirs)) = (&mut self.cilia, other.cilia)
            && rng.random_range(0.0..1.0_f32) < 0.5
        {
            *mine = theirs;
        }
    }

    /// Many generations of mutation without any selection, for a first animal
    /// whose shape nobody chose. What mutation alone can make sets how many
    /// links there are and whether they carry fins or limbs.
    pub fn drift(&mut self, rng: &mut impl RngExt, generations: u32) {
        for _ in 0..generations {
            self.mutate_links(rng, MutationParams::default());
        }
    }

    /// Change single genes, and now and then copy or lose a whole link. A copy
    /// starts out identical, beside the original, and drifts from there.
    /// Kept out of `mutate` so that worlds without joints draw the same random
    /// numbers as before.
    pub(crate) fn mutate_links(&mut self, rng: &mut impl RngExt, params: MutationParams) {
        self.list_links();
        if rng.random_range(0.0..1.0_f32) < params.field_gauss_prob {
            let rhythm = &mut self.bytes[OFF_GAIT + GAIT_BYTES - 1];
            *rhythm = rhythm.saturating_add_signed(gaussian(rng, params.field_sigma));
        }
        if let Some(cilia) = &mut self.cilia
            && rng.random_range(0.0..1.0_f32) < params.field_gauss_prob
        {
            *cilia = cilia.saturating_add_signed(gaussian(rng, params.field_sigma));
        }
        for gene in &mut self.links {
            for (i, byte) in gene.iter_mut().enumerate() {
                if rng.random_range(0.0..1.0_f32) < params.field_gauss_prob {
                    let delta = gaussian(rng, params.field_sigma);
                    *byte = if WRAPS.contains(&i) {
                        byte.wrapping_add_signed(delta)
                    } else {
                        byte.saturating_add_signed(delta)
                    };
                }
            }
        }
        if rng.random_range(0.0..1.0_f32) < LINK_CHANGE && self.links.len() < crate::chain::MOST {
            let i = rng.random_range(0..self.links.len());
            self.links.insert(i, self.links[i]);
        }
        if rng.random_range(0.0..1.0_f32) < LINK_CHANGE && self.links.len() > 1 {
            let i = rng.random_range(0..self.links.len());
            self.links.remove(i);
        }
    }

    /// Everything a save has to keep. The first byte says how long the genes of
    /// a link are.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut all = self.bytes.to_vec();
        if !self.links.is_empty() {
            all[OFF_VERSION] = WITH_LIMBS;
            all.extend(self.links.iter().flatten());
        }
        if let Some(cilia) = self.cilia {
            all[OFF_VERSION] = WITH_CILIA;
            all.push(cilia);
        }
        all
    }

    /// `None` when there are too few bytes, a broken link or too many links.
    pub fn from_bytes(all: &[u8]) -> Option<Self> {
        let (bytes, mut rest) = all.split_at_checked(128)?;
        let mut bytes: [u8; 128] = bytes.try_into().ok()?;
        let mut cilia = None;
        if bytes[OFF_VERSION] == WITH_CILIA
            && let Some((last, links)) = rest.split_last()
        {
            (cilia, rest) = (Some(*last), links);
            bytes[OFF_VERSION] = if links.is_empty() { 1 } else { WITH_LIMBS };
        }
        let size = if bytes[OFF_VERSION] == WITH_LIMBS && !rest.is_empty() {
            bytes[OFF_VERSION] = 1;
            LINK_GENES
        } else {
            LIMBLESS
        };
        if rest.len() % size != 0 || rest.len() / size > crate::chain::MOST {
            return None;
        }
        let links = rest
            .chunks(size)
            .map(|genes| {
                let mut link = [0; LINK_GENES];
                link[LIMBLESS..].copy_from_slice(&NO_LIMBS);
                link[..size].copy_from_slice(genes);
                link
            })
            .collect();
        Some(Self {
            bytes,
            links,
            cilia,
        })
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

/// 40-byte plant genome. Controls growth, shape, color, food traits, and
/// reproduction. Expanded from 32 bytes in Phase 9 to accommodate energy source,
/// growth pattern, and environmental tolerance traits.
/// Uses Vec<u8> for serde compatibility.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlantGenome {
    pub bytes: Vec<u8>,
}

/// Decoded plant phenotype — all values in natural units.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlantPhenotype {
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
    // Spore / ecological traits (new in Phase 1).
    pub spore_emission_rate: f32,    // spores per second
    pub spore_energy: f32,           // energy invested in each spore
    pub spore_drift_speed: f32,      // pixels per second while drifting
    pub toxicity: f32,               // damage to creatures that eat the plant
    pub light_preference: f32,       // 0 = shade, 1 = full sun
    pub nutrient_preference: f32,    // 0 = oligotrophic, 1 = nutrient-rich
    pub temperature_preference: f32, // °C
    pub reproductive_maturity: f32,  // age (seconds) before spore emission begins
    // Energy source traits (new in Phase 9).
    pub photosynthesis_efficiency: f32, // 0 = none, 1 = high (sunlight-driven)
    pub chemosynthesis_efficiency: f32, // 0 = none, 1 = high (H2S/CH4-driven)
    pub bioluminescence: f32,           // 0 = none, 1 = bright (self-generated light)
    pub chemosynthesis_preference: f32, // 0 = H2S preference, 1 = CH4 preference
    // Growth pattern traits (new in Phase 9).
    pub branching_angle: f32,    // 0 = narrow, 1 = wide branching
    pub growth_speed: f32,       // 0 = slow, 1 = fast segment addition
    pub flexibility: f32,        // 0 = rigid, 1 = flexible (swaying)
    pub max_branch_depth: usize, // Maximum branching depth
    // Environmental tolerance traits (new in Phase 9).
    pub temperature_tolerance: f32, // 0 = narrow, 1 = wide temperature range
    pub pressure_tolerance: f32,    // 0 = shallow only, 1 = deep-adapted
    pub salinity_tolerance: f32,    // 0 = freshwater, 1 = marine
}

pub const PG_VERSION: usize = 0;
pub const PG_MAX_AGE: usize = 1;
pub const PG_GROWTH_RATE: usize = 2;
pub const PG_MAX_DEPTH: usize = 3;
pub const PG_MAX_STEMS: usize = 4;
pub const PG_SEGMENT_LEN: usize = 5;
pub const PG_BASE_THICKNESS: usize = 6;
pub const PG_BUD_INTERVAL: usize = 7;
pub const PG_BRANCH_SPREAD: usize = 10;
pub const PG_COLOR: usize = 11; // 3 bytes
pub const PG_NUTRIENT_DRIP: usize = 14;
pub const PG_BUD_ENERGY_MIN: usize = 16;
pub const PG_BUD_ENERGY_MAX: usize = 17;
pub const PG_BUD_GROWTH_RATE: usize = 18;
pub const PG_SPORE_EMISSION_RATE: usize = 19;
pub const PG_SPORE_ENERGY: usize = 20;
pub const PG_SPORE_DRIFT_SPEED: usize = 21;
pub const PG_TOXICITY: usize = 22;
pub const PG_LIGHT_PREF: usize = 23;
pub const PG_NUTRIENT_PREF: usize = 24;
pub const PG_TEMP_PREF: usize = 25;
pub const PG_REPRODUCTIVE_MATURITY: usize = 26;
pub const PG_PHOTO_EFFICIENCY: usize = 27;
pub const PG_CHEMO_EFFICIENCY: usize = 28;
pub const PG_BIOLUMINESCENCE: usize = 29;
pub const PG_CHEMO_PREFERENCE: usize = 30;
pub const PG_BRANCHING_ANGLE: usize = 31;
pub const PG_GROWTH_SPEED: usize = 32;
pub const PG_FLEXIBILITY: usize = 33;
pub const PG_MAX_BRANCH_DEPTH: usize = 34;
pub const PG_TEMP_TOLERANCE: usize = 35;
pub const PG_PRESSURE_TOLERANCE: usize = 36;
pub const PG_SALINITY_TOLERANCE: usize = 37;

/// Species identifier for plants, derived from a hash of the plant genome.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, bevy::prelude::Component, Serialize, Deserialize,
)]
pub struct PlantSpeciesId(pub u64);

impl PlantSpeciesId {
    /// Compute a species hash from the plant genome bytes.
    pub fn from_genome(genome: &PlantGenome) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(&genome.bytes);
        let result = hasher.finalize();
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&result[..8]);
        Self(u64::from_ne_bytes(bytes))
    }

    /// Compute Hamming distance between two plant genomes.
    #[allow(dead_code)] // used by speciation system in Phase 3
    pub fn genome_distance(a: &PlantGenome, b: &PlantGenome) -> usize {
        a.bytes
            .iter()
            .zip(b.bytes.iter())
            .filter(|(a, b)| a != b)
            .count()
    }
}

impl PlantGenome {
    pub fn from_rng(rng: &mut impl RngExt) -> Self {
        let mut bytes = vec![0u8; 40];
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

    /// Uniform crossover between two plant genomes. Each byte is taken from
    /// either parent with equal probability, then the child is lightly mutated
    /// so sexually produced offspring still diverge.
    #[allow(dead_code)] // used by spore reproduction in Phase 3
    pub fn crossover(&self, other: &PlantGenome, rng: &mut impl RngExt) -> PlantGenome {
        let mut child = self.clone();
        for i in 1..child.bytes.len() {
            if rng.random::<bool>() {
                child.bytes[i] = other.bytes[i];
            }
        }
        child.mutate(rng, 2.0, 0.05)
    }

    pub fn decode(&self) -> PlantPhenotype {
        let get_byte = |idx: usize| -> u8 { self.bytes.get(idx).copied().unwrap_or(0) };

        PlantPhenotype {
            max_age: map_byte(get_byte(PG_MAX_AGE), 100.0, 800.0),
            growth_rate: map_byte(get_byte(PG_GROWTH_RATE), 0.3, 2.0),
            max_depth: map_byte(get_byte(PG_MAX_DEPTH), 2.0, 10.0) as usize,
            max_stems: map_byte(get_byte(PG_MAX_STEMS), 5.0, 80.0) as usize,
            segment_length: map_byte(get_byte(PG_SEGMENT_LEN), 20.0, 60.0),
            base_thickness: map_byte(get_byte(PG_BASE_THICKNESS), 2.0, 12.0),
            bud_interval: map_byte(get_byte(PG_BUD_INTERVAL), 1.0, 10.0),
            bud_energy_min: map_byte(get_byte(PG_BUD_ENERGY_MIN), 2.0, 20.0),
            bud_energy_max: map_byte(get_byte(PG_BUD_ENERGY_MAX), 10.0, 50.0),
            bud_growth_rate: map_byte(get_byte(PG_BUD_GROWTH_RATE), 0.05, 0.5),
            branch_spread: map_byte(get_byte(PG_BRANCH_SPREAD), 0.3, 2.0),
            color: [
                get_byte(PG_COLOR) as f32 / 255.0,
                get_byte(PG_COLOR + 1) as f32 / 255.0,
                get_byte(PG_COLOR + 2) as f32 / 255.0,
            ],
            nutrient_drip: map_byte(get_byte(PG_NUTRIENT_DRIP), 0.02, 0.15),
            spore_emission_rate: map_byte(get_byte(PG_SPORE_EMISSION_RATE), 0.0, 2.0),
            spore_energy: map_byte(get_byte(PG_SPORE_ENERGY), 0.5, 6.0),
            spore_drift_speed: map_byte(get_byte(PG_SPORE_DRIFT_SPEED), 5.0, 50.0),
            toxicity: map_byte(get_byte(PG_TOXICITY), 0.0, 1.0),
            light_preference: map_byte(get_byte(PG_LIGHT_PREF), 0.0, 1.0),
            nutrient_preference: map_byte(get_byte(PG_NUTRIENT_PREF), 0.0, 1.0),
            temperature_preference: map_byte(get_byte(PG_TEMP_PREF), 0.0, 40.0),
            reproductive_maturity: map_byte(get_byte(PG_REPRODUCTIVE_MATURITY), 1.0, 20.0),
            photosynthesis_efficiency: map_byte(get_byte(PG_PHOTO_EFFICIENCY), 0.0, 1.0),
            chemosynthesis_efficiency: map_byte(get_byte(PG_CHEMO_EFFICIENCY), 0.0, 1.0),
            bioluminescence: map_byte(get_byte(PG_BIOLUMINESCENCE), 0.0, 1.0),
            chemosynthesis_preference: map_byte(get_byte(PG_CHEMO_PREFERENCE), 0.0, 1.0),
            branching_angle: map_byte(get_byte(PG_BRANCHING_ANGLE), 0.0, 1.0),
            growth_speed: map_byte(get_byte(PG_GROWTH_SPEED), 0.0, 1.0),
            flexibility: map_byte(get_byte(PG_FLEXIBILITY), 0.0, 1.0),
            max_branch_depth: map_byte(get_byte(PG_MAX_BRANCH_DEPTH), 2.0, 8.0) as usize,
            temperature_tolerance: map_byte(get_byte(PG_TEMP_TOLERANCE), 0.0, 1.0),
            pressure_tolerance: map_byte(get_byte(PG_PRESSURE_TOLERANCE), 0.0, 1.0),
            salinity_tolerance: map_byte(get_byte(PG_SALINITY_TOLERANCE), 0.0, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    /// First animals after drift: their forms are many, and the same luck gives
    /// the same form.
    #[test]
    fn drift_makes_many_forms() {
        let form = |seed: u64| {
            let mut rng = StdRng::seed_from_u64(seed);
            let mut genome = Genome::from_rng(&mut rng);
            genome.drift(&mut rng, FORMING);
            genome
        };
        assert_eq!(form(3).to_bytes(), form(3).to_bytes());
        let all: Vec<_> = (0..500).map(|s| form(s).body_links()).collect();
        let share = |f: &dyn Fn(&Vec<Link>) -> bool| {
            all.iter().filter(|b| f(b)).count() as f32 / all.len() as f32
        };
        let links = |n: std::ops::RangeInclusive<usize>| share(&|b| n.contains(&b.len()));
        let (limbs, fins) = (
            share(&|b| b.iter().any(|l| l.limb.is_some())),
            share(&|b| b.iter().any(|l| l.fin > 0.0)),
        );
        println!(
            "links 1: {:.2}, 2: {:.2}, 3: {:.2}, 4-6: {:.2}, 7-12: {:.2}, more: {:.2}; limbs {limbs:.2}, fins {fins:.2}",
            links(1..=1),
            links(2..=2),
            links(3..=3),
            links(4..=6),
            links(7..=12),
            links(13..=24)
        );
        assert!(links(3..=3) < 0.3 && links(1..=2) > 0.1 && links(7..=24) > 0.1);
        assert!((0.2..0.95).contains(&limbs) && (0.2..0.98).contains(&fins));
    }

    /// What the number of generations does to first animals.
    #[test]
    #[ignore = "measurement"]
    fn drift_survey() {
        println!("generations,1,2,3,4-6,7-12,13-23,24,mean,limbs,fins,at an end");
        for generations in [0, 30, 100, 300, 1000] {
            let (mut counts, mut sum) = ([0u32; 7], 0);
            let (mut limbs, mut fins, mut ends, mut genes) = (0, 0, 0, 0);
            for seed in 0..2000 {
                let mut rng = StdRng::seed_from_u64(seed);
                let mut genome = Genome::from_rng(&mut rng);
                genome.drift(&mut rng, generations);
                let body = genome.body_links();
                let n = body.len();
                let class = [1, 2, 3, 6, 12, 23, 24].iter().position(|m| n <= *m);
                counts[class.unwrap()] += 1;
                sum += n;
                limbs += u32::from(body.iter().any(|l| l.limb.is_some()));
                fins += u32::from(body.iter().any(|l| l.fin > 0.0));
                for gene in &genome.links {
                    // Length, width, stiffness, muscle and fin stop at the ends.
                    for i in [0, 1, 2, 3, 5] {
                        genes += 1;
                        ends += u32::from(gene[i] == 0 || gene[i] == 255);
                    }
                }
            }
            let share = |n: u32| f64::from(n) / 2000.0;
            println!(
                "{generations},{:.3?},{:.1},{:.2},{:.2},{:.3}",
                counts.map(share),
                sum as f64 / 2000.0,
                share(limbs),
                share(fins),
                f64::from(ends) / f64::from(genes.max(1))
            );
        }
    }

    /// Copying and losing links happens equally often, stays in bounds, and a
    /// copy is identical at first.
    #[test]
    fn links_are_copied_and_lost_without_a_preference() {
        let mut rng = StdRng::seed_from_u64(1);
        let mut start = Genome::from_rng(&mut rng);
        start.list_links();
        let mut longer = 0i32;
        let mut shorter = 0;
        for _ in 0..20_000 {
            let mut child = start.clone();
            let still = MutationParams {
                field_gauss_prob: 0.0,
                ..MutationParams::default()
            };
            child.mutate_links(&mut rng, still);
            match child.links.len() {
                2 => shorter += 1,
                4 => {
                    longer += 1;
                    assert!(child.links.windows(2).any(|w| w[0] == w[1]));
                }
                3 => (),
                other => panic!("{other} links"),
            }
        }
        assert!((longer - shorter).abs() < 150, "{longer} {shorter}");
        assert!((450..750).contains(&longer), "{longer}");
        for _ in 0..5_000 {
            start.mutate_links(&mut rng, MutationParams::default());
            assert!((1..=crate::chain::MOST).contains(&start.links.len()));
        }
    }

    /// A first body survives bytes, and all it lacks can still evolve.
    #[test]
    fn a_first_body_is_round_and_can_evolve() {
        let mut rng = StdRng::seed_from_u64(4);
        let mut genome = Genome::from_rng(&mut rng);
        genome.round_up(2.0, 90);
        let small = genome.decode().size;
        assert!(small < 0.31);
        let [ball] = genome.body_links()[..] else {
            panic!("one link")
        };
        assert_eq!((ball.fin, ball.strength, ball.limb), (0.0, 0.0, None));
        assert!((ball.length - 0.3 * ball.width).abs() < 0.01);
        assert_eq!(genome.decode().eye_count, 0);
        let mouth = genome.build_body_plan().mouth_size;
        assert_eq!(genome.build_body_plan().organ_metabolic_cost(), mouth * 0.3);
        let again = Genome::from_bytes(&genome.to_bytes()).unwrap();
        assert_eq!((&again.bytes, &again.links), (&genome.bytes, &genome.links));
        assert_eq!(again.cilia, Some(90));

        let mut large = genome.clone();
        large.round_up(80.0, 90);
        assert!((large.reserve() - 80.0).abs() < 1.0);

        for _ in 0..3_000 {
            genome.mutate_links(&mut rng, MutationParams::default());
        }
        assert_ne!(genome.cilia, Some(90));
        assert!(genome.body_links().iter().any(|l| l.strength > 0.0));
    }

    #[test]
    fn link_lists_keep_the_body_and_survive_bytes() {
        let mut rng = StdRng::seed_from_u64(2);
        for _ in 0..50 {
            let old = Genome::from_rng(&mut rng);
            let mut listed = old.clone();
            listed.list_links();
            for (a, b) in old.body_links().iter().zip(listed.body_links()) {
                assert!((a.length - b.length).abs() < 0.004);
                assert!((a.width - b.width).abs() < 0.004);
                assert!((a.fin - b.fin).abs() < 0.007, "{a:?} {b:?}");
                assert!((a.strength - b.strength).abs() < 0.5);
                assert!((a.lag - b.lag).abs() < 0.025);
            }
            let mut mate = Genome::from_rng(&mut rng);
            mate.list_links();
            mate.links.extend(mate.links.clone());
            listed.mix_links(&mate, &mut rng);
            assert_eq!(listed.links.len(), 3);
            let again = Genome::from_bytes(&listed.to_bytes()).unwrap();
            assert_eq!((again.bytes, &again.links), (listed.bytes, &listed.links));
            // Written before limbs: six genes a link.
            let mut earlier = listed.bytes.to_vec();
            earlier.extend(listed.links.iter().flat_map(|l| &l[..LIMBLESS]));
            let again = Genome::from_bytes(&earlier).unwrap();
            for (a, b) in again.links.iter().zip(&listed.links) {
                assert_eq!(a[..LIMBLESS], b[..LIMBLESS]);
                assert!(Limb::decode(&a[LIMBLESS..]).is_none());
            }
        }
        let whole = Genome::from_rng(&mut rng).to_bytes();
        assert_eq!(whole.len(), 128);
        assert!(Genome::from_bytes(&whole[..127]).is_none());
        assert!(Genome::from_bytes(&[whole.clone(), vec![0; 5]].concat()).is_none());
        assert!(Genome::from_bytes(&[whole, vec![0; 25 * LIMBLESS]].concat()).is_none());
    }

    #[test]
    fn genome_decode_roundtrip() {
        let mut rng = StdRng::seed_from_u64(123);
        let genome = Genome::from_rng(&mut rng);
        let pheno = genome.decode();
        assert!(pheno.speed >= 0.5 && pheno.speed <= 2.0);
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
    fn maturation_decode_in_range() {
        let g = Genome::from_rng(&mut StdRng::seed_from_u64(7));
        let p = g.decode();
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
    fn plant_phenotype_decodes_spore_and_ecological_traits() {
        let genome = PlantGenome::from_rng(&mut StdRng::seed_from_u64(33));
        let p = genome.decode();
        assert!(p.spore_emission_rate >= 0.0 && p.spore_emission_rate <= 2.0);
        assert!(p.spore_energy >= 0.5 && p.spore_energy <= 6.0);
        assert!(p.spore_drift_speed >= 5.0 && p.spore_drift_speed <= 50.0);
        assert!(p.toxicity >= 0.0 && p.toxicity <= 1.0);
        assert!(p.light_preference >= 0.0 && p.light_preference <= 1.0);
        assert!(p.nutrient_preference >= 0.0 && p.nutrient_preference <= 1.0);
        assert!(p.temperature_preference >= 0.0 && p.temperature_preference <= 40.0);
        assert!(p.reproductive_maturity >= 1.0 && p.reproductive_maturity <= 20.0);
    }

    #[test]
    fn plant_genome_crossover_is_deterministic_and_different_from_parents() {
        let parent_a = PlantGenome::from_rng(&mut StdRng::seed_from_u64(11));
        let parent_b = PlantGenome::from_rng(&mut StdRng::seed_from_u64(22));
        let child1 = parent_a.crossover(&parent_b, &mut StdRng::seed_from_u64(99));
        let child2 = parent_a.crossover(&parent_b, &mut StdRng::seed_from_u64(99));
        assert_eq!(
            child1.bytes, child2.bytes,
            "plant crossover must be deterministic"
        );
        assert_ne!(
            child1.bytes, parent_a.bytes,
            "child should differ from parent A"
        );
        assert_ne!(
            child1.bytes, parent_b.bytes,
            "child should differ from parent B"
        );
        assert_eq!(child1.bytes[0], parent_a.bytes[0], "version byte preserved");
    }

    #[test]
    fn plant_species_id_is_deterministic_and_differentiating() {
        let g1 = PlantGenome::from_rng(&mut StdRng::seed_from_u64(11));
        let g2 = PlantGenome::from_rng(&mut StdRng::seed_from_u64(22));
        let id1_a = PlantSpeciesId::from_genome(&g1);
        let id1_b = PlantSpeciesId::from_genome(&g1);
        let id2 = PlantSpeciesId::from_genome(&g2);
        assert_eq!(id1_a, id1_b, "same genome yields same species id");
        assert_ne!(id1_a, id2, "different genomes yield different species ids");
    }

    #[test]
    fn plant_genome_distance_is_symmetric() {
        let g1 = PlantGenome::from_rng(&mut StdRng::seed_from_u64(11));
        let g2 = PlantGenome::from_rng(&mut StdRng::seed_from_u64(22));
        let d12 = PlantSpeciesId::genome_distance(&g1, &g2);
        let d21 = PlantSpeciesId::genome_distance(&g2, &g1);
        assert_eq!(d12, d21);
        assert!(d12 > 0, "different random genomes should differ");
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

    // ── P5-2 property tests ──────────────────────────────────────────────

    mod props {
        use super::*;
        use proptest::prelude::*;
        use rand::SeedableRng;
        use rand::rngs::StdRng;

        fn arb_genome() -> impl Strategy<Value = Genome> {
            proptest::collection::vec(proptest::num::u8::ANY, 128).prop_map(|v| Genome {
                links: Vec::new(),
                cilia: None,
                bytes: v.try_into().unwrap(),
            })
        }

        fn arb_params() -> impl Strategy<Value = MutationParams> {
            (0u32..32, 0.0f32..1.0, 0.0f32..40.0, 0.0f32..1.0).prop_map(
                |(bit_flips, field_gauss_prob, field_sigma, diet_mutation_prob)| MutationParams {
                    bit_flips,
                    field_gauss_prob,
                    field_sigma,
                    diet_mutation_prob,
                },
            )
        }

        proptest! {
            /// Mutation never changes genome length or the version byte (bit 0..8
            /// are never touched by the bit-flip or gaussian paths).
            #[test]
            fn genome_mutate_preserves_version_and_length(
                g in arb_genome(),
                params in arb_params(),
                seed in proptest::num::u64::ANY,
            ) {
                let mut rng = StdRng::seed_from_u64(seed);
                let child = g.mutate(&mut rng, params);
                prop_assert_eq!(child.bytes.len(), 128);
                prop_assert_eq!(child.bytes[0], g.bytes[0]);
                // decode must never panic regardless of byte content.
                let _ = child.decode();
            }

            /// Crossover preserves the version byte of `self` and produces a
            /// decodable genome for arbitrary parents/params.
            #[test]
            fn genome_crossover_preserves_version(
                a in arb_genome(),
                b in arb_genome(),
                params in arb_params(),
                seed in proptest::num::u64::ANY,
            ) {
                let mut rng = StdRng::seed_from_u64(seed);
                let child = a.crossover_and_mutate(&b, &mut rng, params);
                prop_assert_eq!(child.bytes.len(), 128);
                prop_assert_eq!(child.bytes[0], a.bytes[0]);
                let _ = child.decode();
            }

            /// PlantGenome::decode always lands inside its documented ranges,
            /// even for arbitrary byte content.
            #[test]
            fn plant_genome_decode_stays_in_range(
                bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..64),
            ) {
                let g = PlantGenome { bytes };
                let p = g.decode();
                prop_assert!((100.0..=800.0).contains(&p.max_age));
                prop_assert!((0.3..=2.0).contains(&p.growth_rate));
                prop_assert!((2..=10).contains(&p.max_depth));
                prop_assert!((5..=80).contains(&p.max_stems));
                prop_assert!((20.0..=60.0).contains(&p.segment_length));
                prop_assert!((2.0..=12.0).contains(&p.base_thickness));
                prop_assert!((1.0..=10.0).contains(&p.bud_interval));
                prop_assert!((2.0..=20.0).contains(&p.bud_energy_min));
                prop_assert!((10.0..=50.0).contains(&p.bud_energy_max));
                prop_assert!((0.05..=0.5).contains(&p.bud_growth_rate));
                prop_assert!((0.3..=2.0).contains(&p.branch_spread));
                prop_assert!((0.02..=0.15).contains(&p.nutrient_drip));
                prop_assert!((0.0..=2.0).contains(&p.spore_emission_rate));
                prop_assert!((0.5..=6.0).contains(&p.spore_energy));
                prop_assert!((5.0..=50.0).contains(&p.spore_drift_speed));
                prop_assert!((0.0..=1.0).contains(&p.toxicity));
                prop_assert!((0.0..=1.0).contains(&p.light_preference));
                prop_assert!((0.0..=1.0).contains(&p.nutrient_preference));
                prop_assert!((0.0..=40.0).contains(&p.temperature_preference));
                prop_assert!((1.0..=20.0).contains(&p.reproductive_maturity));
                prop_assert!((0.0..=1.0).contains(&p.photosynthesis_efficiency));
                prop_assert!((0.0..=1.0).contains(&p.chemosynthesis_efficiency));
                prop_assert!((0.0..=1.0).contains(&p.bioluminescence));
                prop_assert!((0.0..=1.0).contains(&p.flexibility));
                prop_assert!((2..=8).contains(&p.max_branch_depth));
            }
        }
    }
}
