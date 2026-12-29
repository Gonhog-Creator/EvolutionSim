use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

use crate::genome::{Genome, Phenotype, SpeciesId, derive_diet};
use crate::state::SimStats;

/// Population counts by diet category, sampled each interval.
pub struct DietCounts {
    pub herbivores: usize,
    pub omnivores: usize,
    pub carnivores: usize,
    pub microbes: usize,
}

/// Plant analytics counts, sampled each interval.
pub struct PlantCounts {
    pub plant_species: usize,
    pub plant_population: usize,
    pub avg_bud_growth_rate: f32,
    pub avg_spore_emission_rate: f32,
}

/// Brain-complexity counts, sampled each interval.
/// The `level_*` counts track how many creatures are at each evolutionary
/// brain level (see `neural::BrainLevel`). `fixed_brains` is the sum of
/// Level 1 and Level 2 creatures. Level 0 is microbes, which have no neural
/// network.
pub struct BrainComplexityCounts {
    pub fixed_brains: usize,
    pub level_0: usize,
    pub level_1: usize,
    pub level_2: usize,
    pub level_3: usize,
    pub level_4: usize,
    pub level_5: usize,
    pub avg_latch_nodes: f32,
}

/// Reconstruct a Genome from a stored representative_genome Vec.
pub(crate) fn genome_from_vec(v: &[u8]) -> Genome {
    let mut all = v.to_vec();
    all.resize(v.len().max(128), 0);
    Genome::from_bytes(&all).unwrap_or_else(|| Genome {
        bytes: std::array::from_fn(|i| all[i]),
        links: Vec::new(),
        cilia: None,
    })
}

/// How many genome bytes must differ to create a new species.
const SPECIES_SPLIT_THRESHOLD: usize = 24;
/// Sample interval for time-series data (simulation seconds).
pub(crate) const SAMPLE_INTERVAL: f32 = 1.0;

/// A single data point in a time series.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DataPoint {
    pub time: f32,
    pub value: f32,
}

/// Time-series metric tracker. Caps stored points to avoid unbounded memory growth.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TimeSeries {
    pub points: Vec<DataPoint>,
}

/// Soft cap that triggers compression. We sample once per second, so 108,000
/// points is ~30 hours of raw data. When the buffer exceeds this, the oldest
/// half is compressed by averaging pairs, leaving the newest 54,000 points
/// (~15 hours) at full 1-second resolution. Older data keeps being
/// re-compressed, so memory stays bounded but nothing is ever erased.
const MAX_TS_POINTS: usize = 108_000;

impl TimeSeries {
    pub fn push(&mut self, time: f32, value: f32) {
        self.points.push(DataPoint { time, value });
        // Factorio-style retention: newest data is full-resolution, older data
        // is progressively downsampled but never dropped. This preserves the
        // entire simulation history while keeping memory bounded.
        if self.points.len() > MAX_TS_POINTS {
            let n = self.points.len();
            let half = n / 2;
            let mut compressed = Vec::with_capacity(n - half / 2);
            for i in (0..half).step_by(2) {
                if i + 1 < half {
                    let a = self.points[i];
                    let b = self.points[i + 1];
                    compressed.push(DataPoint {
                        time: (a.time + b.time) * 0.5,
                        value: (a.value + b.value) * 0.5,
                    });
                } else {
                    compressed.push(self.points[i]);
                }
            }
            compressed.extend_from_slice(&self.points[half..]);
            self.points = compressed;
        }
    }

    /// Get points within a time window [start, end].
    pub fn window(&self, start: f32, end: f32) -> impl Iterator<Item = &DataPoint> + use<'_> {
        self.points
            .iter()
            .filter(move |p| p.time >= start && p.time <= end)
    }

    /// Downsample for display: every Nth point, or average buckets.
    #[allow(dead_code)]
    pub fn downsample(&self, max_points: usize) -> Vec<DataPoint> {
        if self.points.len() <= max_points {
            return self.points.clone();
        }
        let step = self.points.len() / max_points;
        self.points.iter().step_by(step.max(1)).cloned().collect()
    }
}

/// Statistics snapshot for a species at a point in time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeciesStats {
    pub count: usize,
    pub avg_speed: f32,
    pub avg_size: f32,
    pub avg_metabolism: f32,
    pub avg_thermal_pref: f32,
    pub dominant_diet: String,
}

/// A node in the genealogy tree representing one species.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeciesNode {
    pub id: SpeciesId,
    pub parent_id: Option<SpeciesId>,
    pub latin_name: String,
    pub first_seen: f32,
    pub last_seen: f32,
    pub peak_population: usize,
    pub total_births: u64,
    pub total_deaths: u64,
    pub representative_genome: Vec<u8>,
    pub stats_history: Vec<(f32, SpeciesStats)>,
    /// Children species that diverged from this one.
    pub children: Vec<SpeciesId>,
}

impl SpeciesNode {
    pub fn new(
        id: SpeciesId,
        parent_id: Option<SpeciesId>,
        name: String,
        first_seen: f32,
        genome: &Genome,
    ) -> Self {
        let rep = genome.to_bytes();
        Self {
            id,
            parent_id,
            latin_name: name,
            first_seen,
            last_seen: first_seen,
            peak_population: 0,
            total_births: 0,
            total_deaths: 0,
            representative_genome: rep,
            stats_history: Vec::new(),
            children: Vec::new(),
        }
    }
}

/// Generates Latin-sounding names from genome hashes.
pub struct LatinNameGenerator;

impl LatinNameGenerator {
    const GENERA: &'static [&'static str] = &[
        "Aquila", "Arbor", "Astro", "Aurum", "Bellator", "Brevi", "Caelum", "Calcar", "Canis",
        "Celer", "Cerva", "Citrin", "Coleo", "Corax", "Corpus", "Crusta", "Cupid", "Decur",
        "Densus", "Draco", "Dulci", "Electr", "Ferox", "Flumen", "Fulgor", "Glacies", "Gravis",
        "Ignis", "Imber", "Lacus", "Lapis", "Latus", "Lepus", "Levis", "Limus", "Litor", "Lucid",
        "Lupis", "Macul", "Marin", "Mollis", "Monta", "Murus", "Nebul", "Nigrum", "Nodus", "Ocul",
        "Omnis", "Orbis", "Palus", "Pardus", "Patul", "Pectus", "Piger", "Planus", "Pondus",
        "Porta", "Pulcher", "Pumex", "Purum", "Rapid", "Rarus", "Rector", "Rex", "Rigor", "Rubrum",
        "Rupes", "Salix", "Saltu", "Sanguis", "Saxum", "Scutum", "Serpens", "Silex", "Solid",
        "Spina", "Spiril", "Stella", "Strep", "Tardum", "Tectus", "Tener", "Tenuis", "Terra",
        "Tigris", "Torpor", "Tumul", "Umbra", "Unguis", "Vacuus", "Valens", "Varius", "Velox",
        "Venter", "Ventus", "Verum", "Vexill", "Vibran", "Virid", "Vitrum", "Volucr", "Vorax",
        "Vulgus",
    ];

    const EPITHETS: &'static [&'static str] = &[
        "acanthus",
        "acutus",
        "aeneus",
        "alatus",
        "albus",
        "ambulans",
        "amoenus",
        "angularis",
        "aquaticus",
        "arboris",
        "argenteus",
        "ater",
        "atrox",
        "aureus",
        "barbatus",
        "brevipes",
        "caecus",
        "caeruleus",
        "callidus",
        "canorus",
        "capillaris",
        "carnivorus",
        "celeris",
        "chalybeus",
        "chloris",
        "cineraceus",
        "cinereus",
        "clavatus",
        "concolor",
        "coronatus",
        "cristatus",
        "croceus",
        "crudelis",
        "crystallinus",
        "cupreus",
        "cyaneus",
        "degener",
        "delicatus",
        "dentatus",
        "dilutus",
        "domesticus",
        "elegans",
        "enormis",
        "equester",
        "excelsus",
        "ferrugineus",
        "flammeus",
        "flavus",
        "flexilis",
        "formosus",
        "fragilis",
        "frigidus",
        "fulgidus",
        "fuscus",
        "gibbosus",
        "glaber",
        "glaucus",
        "gracilis",
        "grandis",
        "gularis",
        "herbivorus",
        "hirsutus",
        "hyacinthinus",
        "ignavus",
        "immaculatus",
        "imperator",
        "inermis",
        "inops",
        "insignis",
        "intermedius",
        "jaculus",
        "lacteus",
        "laevus",
        "laticeps",
        "lepidus",
        "lepturus",
        "leucurus",
        "lividus",
        "longicaudus",
        "lucidus",
        "luteus",
        "maculatus",
        "magnificus",
        "major",
        "marmoratus",
        "maximus",
        "medius",
        "melanurus",
        "migratorius",
        "minimus",
        "minor",
        "mirabilis",
        "modestus",
        "mollis",
        "monstrosus",
        "mutabilis",
        "niger",
        "nigriceps",
        "notatus",
        "novus",
        "obscurus",
        "occidentalis",
        "ochraceus",
        "olivaceus",
        "omnivorus",
        "opacus",
        "orientalis",
        "ornatus",
        "pallidus",
        "paradoxus",
        "parvus",
        "pectoralis",
        "pennatus",
        "perdix",
        "personatus",
        "pictus",
        "plumbeus",
        "pratensis",
        "procerus",
        "pulcher",
        "pumilus",
        "punctatus",
        "pusillus",
        "pygmaeus",
        "radiatus",
        "recurvirostris",
        "rigidus",
        "roseus",
        "rotundus",
        "rubecula",
        "ruber",
        "rufus",
        "sagittarius",
        "sanguineus",
        "semper",
        "sibilans",
        "silvestris",
        "similis",
        "spectabilis",
        "squalidus",
        "striatus",
        "subfuscus",
        "sulphureus",
        "superbus",
        "sylvaticus",
        "tenebrosus",
        "terrestris",
        "timidus",
        "torquatus",
        "triangularis",
        "tristis",
        "tuberculatus",
        "umbrosus",
        "undulatus",
        "unicolor",
        "urbanus",
        "ustulatus",
        "vagans",
        "variegatus",
        "velox",
        "vernus",
        "versicolor",
        "verticalis",
        "virgatus",
        "virens",
        "virescens",
        "viridis",
        "vitellinus",
        "volans",
        "vulgaris",
    ];

    /// Generate a binomial Latin name from a genome hash.
    pub fn generate(genome: &Genome) -> String {
        let genus_idx = Self::hash_to_index(genome, 0, Self::GENERA.len());
        let epithet_idx = Self::hash_to_index(genome, 4, Self::EPITHETS.len());
        format!(
            "{} {}",
            Self::GENERA[genus_idx],
            Self::EPITHETS[epithet_idx]
        )
    }

    /// Generate a related name when a species diverges.
    /// Keeps the genus if divergence is moderate, changes both if major.
    pub fn diverge(parent_genome: &Genome, child_genome: &Genome, distance: usize) -> String {
        let genus_idx = Self::hash_to_index(child_genome, 0, Self::GENERA.len());
        let epithet_idx = Self::hash_to_index(child_genome, 4, Self::EPITHETS.len());

        // If divergence is very high (>20 bytes), change genus too.
        if distance > 20 {
            return format!(
                "{} {}",
                Self::GENERA[genus_idx],
                Self::EPITHETS[epithet_idx]
            );
        }

        // Keep parent's genus, new epithet.
        let parent_genus = Self::GENERA[Self::hash_to_index(parent_genome, 0, Self::GENERA.len())];
        format!("{} {}", parent_genus, Self::EPITHETS[epithet_idx])
    }

    fn hash_to_index(genome: &Genome, offset: usize, max: usize) -> usize {
        let slice = &genome.bytes[offset..offset + 4];
        let val = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
        (val as usize) % max
    }
}

/// The full genealogy tree of all observed species.
/// `nodes` is a `BTreeMap` so iteration order is deterministic across
/// processes: `register_birth` scans living species in map order and the
/// first match within the split threshold wins, so a `HashMap`'s per-process
/// `RandomState` used to assign different species IDs to identical newborns
/// in different runs (ECO-7). `SpeciesId` is a `u64`, so ascending-ID order
/// is a stable total order.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GenealogyTree {
    pub nodes: BTreeMap<SpeciesId, SpeciesNode>,
    pub root_species: Vec<SpeciesId>,
}

impl GenealogyTree {
    pub fn add_species(&mut self, node: SpeciesNode) {
        if let Some(parent) = node.parent_id {
            if let Some(p) = self.nodes.get_mut(&parent) {
                p.children.push(node.id);
            }
        } else {
            self.root_species.push(node.id);
        }
        self.nodes.insert(node.id, node);
    }

    pub fn get(&self, id: SpeciesId) -> Option<&SpeciesNode> {
        self.nodes.get(&id)
    }

    pub fn get_mut(&mut self, id: SpeciesId) -> Option<&mut SpeciesNode> {
        self.nodes.get_mut(&id)
    }

    /// Compute a hierarchical tree layout returning screen positions for each node.
    /// Positions are (x, depth) pairs where depth starts at 0 for roots.
    /// Only nodes present in `visible` are included; the tree compresses around hidden branches.
    pub fn compute_layout(
        &self,
        visible: &std::collections::HashSet<SpeciesId>,
    ) -> Vec<(SpeciesId, f32, usize)> {
        let mut positions = Vec::new();
        let mut x_cursor: f32 = 0.0;
        const H_GAP: f32 = 60.0;

        for root_id in &self.root_species {
            if visible.contains(root_id) {
                x_cursor =
                    self.layout_subtree(root_id, 0, x_cursor, H_GAP, visible, &mut positions);
                x_cursor += H_GAP * 2.0;
            }
        }
        positions
    }

    fn layout_subtree(
        &self,
        node_id: &SpeciesId,
        depth: usize,
        x_cursor: f32,
        h_gap: f32,
        visible: &std::collections::HashSet<SpeciesId>,
        positions: &mut Vec<(SpeciesId, f32, usize)>,
    ) -> f32 {
        let node = match self.nodes.get(node_id) {
            Some(n) => n,
            None => return x_cursor,
        };

        // Filter children to only those that are visible.
        let visible_children: Vec<SpeciesId> = node
            .children
            .iter()
            .filter(|c| visible.contains(c))
            .copied()
            .collect();

        if visible_children.is_empty() {
            positions.push((*node_id, x_cursor, depth));
            return x_cursor + h_gap;
        }

        let mut child_x = x_cursor;
        for child_id in &visible_children {
            child_x = self.layout_subtree(child_id, depth + 1, child_x, h_gap, visible, positions);
        }

        let first_child_pos = positions
            .iter()
            .find(|(id, _, d)| *id == visible_children[0] && *d == depth + 1)
            .map(|(_, x, _)| *x)
            .unwrap_or(x_cursor);
        let last_child_pos = positions
            .iter()
            .rfind(|(id, _, d)| visible_children.contains(id) && *d == depth + 1)
            .map(|(_, x, _)| *x)
            .unwrap_or(child_x - h_gap);

        let node_x = (first_child_pos + last_child_pos) / 2.0;
        positions.push((*node_id, node_x, depth));
        child_x
    }
}

/// Full analytics resource. Persisted to save files.
#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AnalyticsData {
    pub journal: crate::journal::Journal,
    pub discoveries: crate::discoveries::Discoveries,
    pub families: crate::lineage::Families,
    pub population: TimeSeries,
    pub births: TimeSeries,
    pub deaths: TimeSeries,
    pub starvation_deaths: TimeSeries,
    pub age_deaths: TimeSeries,
    pub combat_deaths: TimeSeries,
    pub biogenesis: TimeSeries,
    pub herbivore_pop: TimeSeries,
    pub omnivore_pop: TimeSeries,
    pub carnivore_pop: TimeSeries,
    pub microbe_pop: TimeSeries,
    pub plant_species: TimeSeries,
    pub plant_population: TimeSeries,
    pub avg_bud_growth_rate: TimeSeries,
    pub avg_spore_emission_rate: TimeSeries,
    pub fixed_brain_count: TimeSeries,
    pub level_0_count: TimeSeries,
    pub level_1_count: TimeSeries,
    pub level_2_count: TimeSeries,
    pub level_3_count: TimeSeries,
    pub level_4_count: TimeSeries,
    pub level_5_count: TimeSeries,
    pub avg_latch_nodes: TimeSeries,
    pub genealogy: GenealogyTree,
    /// Map from species ID to its current population count.
    pub species_population: HashMap<SpeciesId, usize>,
    /// Last sample time to avoid duplicate entries.
    pub last_sample_time: f32,
    /// Next species serial number for disambiguation.
    pub species_counter: u64,
}

impl AnalyticsData {
    /// Animals alive over the last quarter of an hour, all diets together.
    pub fn animals(&self) -> TimeSeries {
        let [a, b, c] = [&self.herbivore_pop, &self.omnivore_pop, &self.carnivore_pop]
            .map(|s| &s.points[s.points.len().saturating_sub(900)..]);
        let sum = |((a, b), c): ((&DataPoint, &DataPoint), &DataPoint)| DataPoint {
            time: a.time,
            value: a.value + b.value + c.value,
        };
        TimeSeries {
            points: a.iter().zip(b).zip(c).map(sum).collect(),
        }
    }

    /// Sample current simulation stats into time series.
    pub fn sample(
        &mut self,
        stats: &SimStats,
        diet_counts: DietCounts,
        brain_counts: BrainComplexityCounts,
        plant_counts: PlantCounts,
    ) {
        let t = stats.elapsed;
        if t - self.last_sample_time < SAMPLE_INTERVAL {
            return;
        }
        self.last_sample_time = t;

        self.population.push(t, stats.population as f32);
        self.births.push(t, stats.births as f32);
        self.deaths.push(t, stats.deaths as f32);
        self.starvation_deaths
            .push(t, stats.starvation_deaths as f32);
        self.age_deaths.push(t, stats.age_deaths as f32);
        self.combat_deaths.push(t, stats.combat_deaths as f32);
        self.biogenesis.push(t, stats.biogenesis as f32);
        self.herbivore_pop.push(t, diet_counts.herbivores as f32);
        self.omnivore_pop.push(t, diet_counts.omnivores as f32);
        self.carnivore_pop.push(t, diet_counts.carnivores as f32);
        self.microbe_pop.push(t, diet_counts.microbes as f32);
        self.plant_species
            .push(t, plant_counts.plant_species as f32);
        self.plant_population
            .push(t, plant_counts.plant_population as f32);
        self.avg_bud_growth_rate
            .push(t, plant_counts.avg_bud_growth_rate);
        self.avg_spore_emission_rate
            .push(t, plant_counts.avg_spore_emission_rate);
        self.fixed_brain_count
            .push(t, brain_counts.fixed_brains as f32);
        self.level_0_count.push(t, brain_counts.level_0 as f32);
        self.level_1_count.push(t, brain_counts.level_1 as f32);
        self.level_2_count.push(t, brain_counts.level_2 as f32);
        self.level_3_count.push(t, brain_counts.level_3 as f32);
        self.level_4_count.push(t, brain_counts.level_4 as f32);
        self.level_5_count.push(t, brain_counts.level_5 as f32);
        self.avg_latch_nodes.push(t, brain_counts.avg_latch_nodes);
    }

    /// Register a creature birth and track/speciate it.
    pub fn register_birth(
        &mut self,
        elapsed: f32,
        genome: &Genome,
        _phenotype: &Phenotype,
        parent_species: Option<SpeciesId>,
    ) -> SpeciesId {
        let id = SpeciesId::from_genome(genome);

        // First: check if this genome still matches its parent species.
        // Children are most likely to belong to their parent's species.
        if let Some(parent_id) = parent_species
            && let Some(parent_node) = self.genealogy.get(parent_id)
        {
            let parent_genome = genome_from_vec(&parent_node.representative_genome);
            if crate::genome::SpeciesId::genome_distance(genome, &parent_genome)
                <= SPECIES_SPLIT_THRESHOLD
            {
                *self.species_population.entry(parent_id).or_insert(0) += 1;
                if let Some(node) = self.genealogy.get_mut(parent_id) {
                    node.last_seen = elapsed;
                    node.total_births += 1;
                    node.peak_population = node
                        .peak_population
                        .max(self.species_population[&parent_id]);
                }
                return parent_id;
            }
        }

        // Second: check against all currently LIVING species.
        let mut matched = None;
        for (sid, node) in &self.genealogy.nodes {
            // Skip extinct species — their representatives may accidentally
            // capture new mutations and prevent tree growth.
            if self.species_population.get(sid).copied().unwrap_or(0) == 0 {
                continue;
            }
            let rep = genome_from_vec(&node.representative_genome);
            if crate::genome::SpeciesId::genome_distance(genome, &rep) <= SPECIES_SPLIT_THRESHOLD {
                matched = Some(*sid);
                break;
            }
        }

        if let Some(sid) = matched {
            *self.species_population.entry(sid).or_insert(0) += 1;
            if let Some(node) = self.genealogy.get_mut(sid) {
                node.last_seen = elapsed;
                node.total_births += 1;
                node.peak_population = node.peak_population.max(self.species_population[&sid]);
            }
            return sid;
        }

        // New species.
        let name = if let Some(parent_id) = parent_species {
            if let Some(parent_node) = self.genealogy.get(parent_id) {
                let parent_genome = genome_from_vec(&parent_node.representative_genome);
                let dist = crate::genome::SpeciesId::genome_distance(genome, &parent_genome);
                LatinNameGenerator::diverge(&parent_genome, genome, dist)
            } else {
                LatinNameGenerator::generate(genome)
            }
        } else {
            LatinNameGenerator::generate(genome)
        };

        let node = SpeciesNode::new(id, parent_species, name, elapsed, genome);
        self.genealogy.add_species(node);
        self.species_population.insert(id, 1);
        id
    }

    /// Register a creature death.
    pub fn register_death(&mut self, elapsed: f32, species_id: SpeciesId) {
        if let Some(count) = self.species_population.get_mut(&species_id) {
            *count = count.saturating_sub(1);
        }
        if let Some(node) = self.genealogy.get_mut(species_id) {
            node.last_seen = elapsed;
            node.total_deaths += 1;
        }
    }

    /// Update species stats snapshot for all living species.
    #[allow(dead_code)]
    pub fn update_species_stats(&mut self, elapsed: f32, creatures: &[(SpeciesId, Phenotype)]) {
        // Group by species.
        let mut groups: HashMap<SpeciesId, Vec<&Phenotype>> = HashMap::new();
        for (sid, pheno) in creatures {
            groups.entry(*sid).or_default().push(pheno);
        }

        for (sid, phenos) in groups {
            let count = phenos.len();
            let avg_speed = phenos.iter().map(|p| p.speed).sum::<f32>() / count as f32;
            let avg_size = phenos.iter().map(|p| p.size).sum::<f32>() / count as f32;
            let avg_metabolism = phenos.iter().map(|p| p.metabolism).sum::<f32>() / count as f32;
            let avg_thermal = phenos.iter().map(|p| p.thermal_pref).sum::<f32>() / count as f32;

            let herb = phenos
                .iter()
                .filter(|p| matches!(derive_diet(p.food_mask), crate::genome::Diet::Herbivore))
                .count();
            let carn = phenos
                .iter()
                .filter(|p| matches!(derive_diet(p.food_mask), crate::genome::Diet::Carnivore))
                .count();
            let dominant = if herb > carn {
                "herbivore"
            } else if carn > herb {
                "carnivore"
            } else {
                "omnivore"
            };

            if let Some(node) = self.genealogy.get_mut(sid) {
                node.stats_history.push((
                    elapsed,
                    SpeciesStats {
                        count,
                        avg_speed,
                        avg_size,
                        avg_metabolism,
                        avg_thermal_pref: avg_thermal,
                        dominant_diet: dominant.to_string(),
                    },
                ));
            }
        }
    }
}
