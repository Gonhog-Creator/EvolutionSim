//! A per-ocean record. Birth observations enter here at the actual spawn site.
//! Sample population after deferred commands, so transient ordering within
//! a tick cannot create a false crash or recovery.
use crate::{
    analytics::AnalyticsData,
    biomes::Biome,
    components::{Creature, MicrobeType},
    lineage::{Families, Lineage},
    state::SimStats,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const CAPACITY: usize = 256;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    // Monotonic individual IDs ensure a founder created later has a larger root.
    last_root: u64,
    pub living_families: usize,
    pub seconds: f32,
    pub population: usize,
    pub photo: u64,
    pub chemo: u64,
    pub offspring: u64,
    pub extinct: u64,
    pub deepest: u32,
    pub crashes: u64,
    pub recoveries: u64,
    pub starvation: u64,
    pub age: u64,
    pub combat: u64,
    pub pin: Option<(u64, u64)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub seconds: f32,
    pub text: String,
    pub root: Option<u64>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Journal {
    pub latest: Option<Snapshot>,
    pub bookmark: Option<Snapshot>,
    pub low: usize,
    pub high: usize,
    pub events: VecDeque<Entry>,
    pub firsts: Vec<Entry>,
    pub dropped: u64,
    found_light: bool,
    found_chemical: bool,
    born_in: Vec<Biome>,
    crossed: Vec<Biome>,
    generation_record: u32,
    empty_since: Option<f32>,
    population_record: usize,
    cell_steps: Vec<CellStep>,
    cell_generation: u32,
    // Stamped at the end of the same fixed step, after stats advances.
    #[serde(skip)]
    pending: Vec<(String, Option<u64>, bool)>,
}

/// Ways of life that a cell has proved by dividing, and a first meal.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CellStep {
    Gas,
    Light,
    Water,
    Meal,
}

/// Generations worth an entry.
fn round_number(generation: u32) -> bool {
    generation.is_power_of_two() || matches!(generation, 10 | 25 | 50 | 100 | 250 | 500 | 1000)
}

impl Snapshot {
    /// Only evaluated with the journal open. Never copy the entire family table into a bookmark.
    pub fn surviving_families(&self, f: &Families) -> (usize, u64) {
        f.active
            .range(..=self.last_root)
            .filter(|(_, family)| family.living > 0)
            .fold((0, 0), |(count, total), (_, family)| {
                (count + 1, total + family.living)
            })
    }
}

impl Journal {
    /// Habitats with a birth, habitats settled by a family from elsewhere, and
    /// ways of life that cells found.
    pub(crate) fn reached(&self) -> (&[Biome], &[Biome], &[CellStep]) {
        (&self.born_in, &self.crossed, &self.cell_steps)
    }
    pub fn mark(&mut self) {
        if let Some(now) = self.latest {
            self.bookmark = Some(now);
            self.low = now.population;
            self.high = now.population;
        }
    }
    fn entry(&mut self, seconds: f32, text: String, root: Option<u64>, first: bool) {
        let item = Entry {
            seconds,
            text,
            root,
        };
        if first {
            self.firsts.push(item.clone());
        }
        if self.events.len() >= CAPACITY {
            self.events.pop_front();
            self.dropped += 1;
        }
        self.events.push_back(item);
    }
    pub(crate) fn founder(
        &mut self,
        line: Lineage,
        kind: MicrobeType,
        biome: Biome,
        cell: Option<(u64, u32)>,
    ) {
        let (seen, source) = match kind {
            MicrobeType::Photosynthetic => (&mut self.found_light, "photosynthetic"),
            MicrobeType::Nutrient => (&mut self.found_chemical, "nutrient-fed"),
        };
        if !*seen {
            *seen = true;
            let from = cell.map_or(String::new(), |(family, generation)| {
                format!(" It grew from generation {generation} of cell family #{family}.")
            });
            self.pending.push((
                format!("First recorded {source} founder in {}.{from}", biome.name()),
                Some(line.root),
                true,
            ));
        }
    }
    pub(crate) fn child(&mut self, line: Lineage, biome: Biome, origin: Option<Biome>) {
        if line.root == 0 {
            return;
        }
        if !self.born_in.contains(&biome) {
            self.born_in.push(biome);
            self.pending.push((
                format!("First recorded offspring in {}.", biome.name()),
                Some(line.root),
                true,
            ));
        }
        if let Some(from) = origin
            && from != biome
            && !self.crossed.contains(&biome)
        {
            self.crossed.push(biome);
            self.pending.push((
                format!(
                    "First offspring recorded in {} from a family founded in {}.",
                    biome.name(),
                    from.name()
                ),
                Some(line.root),
                true,
            ));
        }
        let g = line.generation;
        if g > self.generation_record {
            self.generation_record = g;
            if round_number(g) {
                self.pending.push((
                    format!("First recorded family to reach generation {g}."),
                    Some(line.root),
                    true,
                ));
            }
        }
    }
    /// A cell did something for the first time in this ocean. Cell families
    /// have their own numbers, so the entry names one and links to none.
    pub(crate) fn cell_step(&mut self, step: CellStep, family: u64) {
        if self.cell_steps.contains(&step) {
            return;
        }
        self.cell_steps.push(step);
        let what = match step {
            CellStep::Gas => "First cell to divide on vent gas",
            CellStep::Light => "First cell to divide on light, still tied to vent gas",
            CellStep::Water => "First cell to divide on light and water. It makes oxygen",
            CellStep::Meal => "First cell to swallow another",
        };
        self.pending
            .push((format!("{what}. Cell family #{family}."), None, true));
    }
    /// A wall broke and joined this water to the sea.
    pub(crate) fn wall_broke(&mut self, behind: Biome) {
        let text = format!("A wall broke. The {} is open to the sea.", behind.name());
        self.pending.push((text, None, true));
    }
    /// The player let a large dead animal sink.
    pub(crate) fn food_fell(&mut self, place: Biome) {
        let text = format!("A large dead animal sank into the {}.", place.name());
        self.pending.push((text, None, false));
    }
    pub(crate) fn carried(&mut self, animals: usize, root: u64, place: Biome) {
        let (name, s) = (
            crate::lineage::name(root),
            if animals == 1 { "" } else { "s" },
        );
        let text = format!(
            "You carried {animals} animal{s} of the {name} family to the {}.",
            place.name()
        );
        self.pending.push((text, Some(root), false));
    }
    pub(crate) fn cell_born(&mut self, generation: u32, family: u64) {
        if generation > self.cell_generation {
            self.cell_generation = generation;
            if round_number(generation) {
                let text = format!(
                    "First cell family to reach generation {generation}. Cell family #{family}."
                );
                self.pending.push((text, None, true));
            }
        }
    }
    fn observe(&mut self, stats: &SimStats, f: &Families, population: usize) {
        let t = stats.elapsed;
        let prev = self.latest.unwrap_or_default();
        let pin = f
            .pinned
            .and_then(|id| f.active.get(&id).map(|family| (id, family.living)));
        let mut now = Snapshot {
            seconds: t,
            last_root: f.active.last_key_value().map_or(0, |(&id, _)| id),
            living_families: f.active.len() - usize::from(pin.is_some_and(|(_, n)| n == 0)),
            population,
            pin,
            photo: f.photo,
            chemo: f.chemo,
            offspring: f.descendants,
            extinct: f.extinct,
            deepest: f.deepest,
            crashes: prev.crashes,
            recoveries: prev.recoveries,
            starvation: stats.starvation_deaths,
            age: stats.age_deaths,
            combat: stats.combat_deaths,
        };
        if !self.pending.is_empty() {
            for (text, id, first) in std::mem::take(&mut self.pending) {
                self.entry(t, text, id, first);
            }
        }
        if self.latest.is_none() {
            self.entry(
                t,
                format!("Observation began with {population} creatures."),
                None,
                false,
            );
        }
        if population == 0 && prev.population > 0 {
            now.crashes += 1;
            self.empty_since = Some(t);
            self.entry(
                t,
                "No creatures remain. Microbes are counted separately.".into(),
                None,
                now.crashes == 1,
            );
        } else if population > 0
            && let Some(start) = self.empty_since.take()
        {
            now.recoveries += 1;
            self.entry(
                t,
                format!(
                    "Creatures returned after {:.1} simulated seconds at zero.",
                    t - start
                ),
                None,
                now.recoveries == 1,
            );
        }
        if population > self.population_record {
            let previous = self.population_record;
            self.population_record = population;
            if previous == 0 || population.ilog2() > previous.ilog2() {
                self.entry(
                    t,
                    format!("Population reached {population} creatures."),
                    None,
                    false,
                );
            }
        }
        if let Some((id, living)) = prev.pin
            && living > 0
            && pin == Some((id, 0))
        {
            self.entry(
                t,
                format!(
                    "Pinned family {} lost its last living member.",
                    crate::lineage::name(id)
                ),
                Some(id),
                false,
            );
        }
        self.latest = Some(now);
        if self.bookmark.is_none() {
            self.mark();
        }
        self.low = self.low.min(population);
        self.high = self.high.max(population);
    }
}

pub(crate) fn record_tick(
    stats: Res<SimStats>,
    mut analytics: ResMut<AnalyticsData>,
    creatures: Query<(), With<Creature>>,
) {
    let a = &mut *analytics;
    a.journal
        .observe(&stats, &a.families, creatures.iter().len());
    a.discoveries.observe(stats.elapsed, &a.families);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_start_then_recovery_across_save() {
        let mut j = Journal::default();
        let mut f = Families::default();
        let mut s = SimStats::default();
        j.observe(&s, &f, 0);
        let l = f.founder(MicrobeType::Photosynthetic, Biome::OpenOcean, 1.);
        f.toggle(l.id);
        j.founder(l, MicrobeType::Photosynthetic, Biome::OpenOcean, None);
        s.elapsed = 1.;
        j.observe(&s, &f, 1);
        assert_eq!(j.latest.unwrap().recoveries, 0);
        j.mark();
        s.elapsed = 3.;
        f.death(l, 3.);
        j.observe(&s, &f, 0);
        let mut j: Journal = ron::from_str(&ron::to_string(&j).unwrap()).unwrap();
        assert_eq!(j.bookmark.unwrap().pin, Some((1, 1)));
        s.elapsed = 7.;
        j.observe(&s, &f, 0);
        s.elapsed = 9.;
        j.observe(&s, &f, 2);
        assert_eq!((j.low, j.high), (0, 2));
        let n = j.latest.unwrap();
        assert_eq!((n.crashes, n.recoveries), (1, 1));
        assert!(j.events.iter().any(|e| e.text.contains("6.0 simulated")));
        assert_eq!(
            j.events
                .iter()
                .filter(|e| e.text.contains("Pinned family"))
                .count(),
            1
        );
    }
    #[test]
    fn family_replacement_can_hide_behind_a_stable_population() {
        let mut f = Families::default();
        let mut j = Journal::default();
        let a = f.imported();
        let b = f.imported();
        j.observe(&SimStats::default(), &f, 2);
        let start = j.bookmark.unwrap();
        let c = f.child(a, b.id);
        f.death(a, 1.);
        f.death(b, 1.);
        f.imported();
        j.observe(&SimStats::default(), &f, 2);
        assert_eq!(start.surviving_families(&f), (1, 1));
        f.toggle(c.root);
        f.death(c, 2.);
        f.imported();
        j.observe(&SimStats::default(), &f, 2);
        assert_eq!(start.surviving_families(&f), (0, 0));
        assert_eq!(j.latest.unwrap().living_families, 2);
        assert_eq!((j.low, j.high), (2, 2));
    }
    #[test]
    fn a_cell_step_is_recorded_once_and_survives_a_save() {
        let (stats, families) = (SimStats::default(), Families::default());
        let mut j = Journal::default();
        for _ in 0..2 {
            j.cell_step(CellStep::Gas, 7);
            j.cell_step(CellStep::Water, 9);
            for generation in 1..=3 {
                j.cell_born(generation, 7);
            }
            j.observe(&stats, &families, 0);
            j = ron::from_str(&ron::to_string(&j).unwrap()).unwrap();
        }
        // Two steps, and generations 1 and 2 but not 3.
        assert_eq!(j.firsts.len(), 4);
        assert!(j.firsts.iter().all(|e| e.root.is_none()));
        assert!(j.firsts[1].text.contains("makes oxygen. Cell family #9."));
    }
    #[test]
    fn firsts_survive_rollover_without_duplicate_records() {
        let mut j = Journal::default();
        let f = Families::default();
        for i in 0..2000 {
            let l = Lineage {
                root: 1,
                id: 2,
                generation: 1,
                ..default()
            };
            j.child(l, Biome::KelpForest, Some(Biome::OpenOcean));
            j.observe(
                &SimStats {
                    elapsed: i as f32,
                    ..default()
                },
                &f,
                i % 2,
            );
        }
        assert_eq!(j.events.len(), CAPACITY);
        assert!(j.dropped > 0);
        assert_eq!(j.firsts.len(), 5);
        assert_eq!(j.firsts[0].root, Some(1));
        assert!(ron::to_string(&j).unwrap().len() < 50_000);
    }
}
