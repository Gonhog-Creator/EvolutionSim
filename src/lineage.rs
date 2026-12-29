//! Individual IDs survive saves. Family membership follows the paying parent.
//! Both body parents are recorded, even if the brain was inherited asexually.
use crate::{biomes::Biome, components::MicrobeType};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Component, Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Lineage {
    pub id: u64,
    pub root: u64,
    pub parent: u64,
    pub mate: u64,
    pub generation: u32,
}

/// A family that once had this many living members is remembered when it ends.
const MEMORABLE: u64 = 20;
/// Families remembered at most. The one with the fewest members ever goes first.
const REMEMBERED: usize = 12;

/// The name of a family. It follows from its number alone, so nothing is stored,
/// and 12000 numbers in a row have different names.
pub fn name(id: u64) -> String {
    const FIRST: [&str; 30] = [
        "Al", "Bel", "Cor", "Dal", "El", "Fen", "Gal", "Hal", "Il", "Jor", "Kel", "Lor", "Mar",
        "Nel", "Ost", "Pel", "Quil", "Ral", "Sel", "Tal", "Ul", "Vel", "Wen", "Yar", "Zel", "Bren",
        "Cal", "Dor", "Mir", "Tor",
    ];
    const MIDDLE: [&str; 25] = [
        "ad", "al", "am", "an", "ar", "as", "av", "ed", "el", "em", "en", "er", "es", "ev", "id",
        "il", "im", "in", "ir", "is", "od", "ol", "om", "on", "or",
    ];
    const LAST: [&str; 16] = [
        "a", "e", "o", "is", "us", "ea", "ia", "on", "en", "ix", "ara", "ine", "ora", "une", "eth",
        "os",
    ];
    const ALL: u64 = (FIRST.len() * MIDDLE.len() * LAST.len()) as u64;
    // A prime step, so that neighbours do not sound alike.
    let n = (id % ALL * 7919 % ALL) as usize;
    let (first, n) = (FIRST[n % FIRST.len()], n / FIRST.len());
    let (middle, last) = (MIDDLE[n % MIDDLE.len()], LAST[n / MIDDLE.len()]);
    match id / ALL {
        0 => format!("{first}{middle}{last}"),
        again => format!("{first}{middle}{last} {}", again + 1),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Family {
    pub origin: Option<(MicrobeType, Biome)>,
    pub started: f32,
    pub living: u64,
    pub peak: u64,
    pub total: u64,
    pub depth: u32,
    pub ended: Option<f32>,
    /// Energy that all members together got from food, and how much of it was
    /// flesh of the dead and of living prey. What a hunter comes back to after
    /// the kill counts as dead.
    #[serde(default)]
    pub food: f64,
    #[serde(default)]
    pub carrion: f64,
    #[serde(default)]
    pub prey: f64,
    /// The cell family that the first member grew from, and how many times
    /// that cell's line had divided.
    #[serde(default)]
    pub cell: Option<(u64, u32)>,
    /// Genes of the first member, once the interface has seen it.
    #[serde(default)]
    pub first: Option<Vec<u8>>,
}
impl Family {
    /// Share of all food that this family tore from living animals.
    pub fn hunted(&self) -> f64 {
        self.prey / self.food.max(f64::MIN_POSITIVE)
    }

    /// Food of all members so far in whole percent: grazed, found dead and
    /// hunted. None before the first meal.
    pub fn diet(&self) -> Option<[u32; 3]> {
        if self.food <= 0.0 {
            return None;
        }
        let share = |part: f64| (100.0 * part / self.food).round().clamp(0.0, 100.0) as u32;
        let dead = share(self.carrion);
        let hunted = share(self.prey).min(100 - dead);
        Some([100 - dead - hunted, dead, hunted])
    }

    /// A few words about a family that has died out.
    pub fn obituary(&self, id: u64) -> String {
        let ended = self.ended.unwrap_or(self.started);
        let days = (ended - self.started).max(0.) / crate::world::DAY_LENGTH;
        let living = match self.diet() {
            Some([grazed, dead, hunted]) if grazed >= dead.max(hunted) => ", living by grazing",
            Some([_, dead, hunted]) if dead >= hunted => ", living off the dead",
            Some(_) => ", living by hunting",
            None => "",
        };
        format!(
            "The {} family died out after {days:.1} days. It had {} members, {} at its height, and reached generation {}{living}.",
            name(id),
            self.total,
            self.peak,
            self.depth
        )
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Families {
    next: u64,
    pub active: BTreeMap<u64, Family>,
    pub pinned: Option<u64>,
    pub photo: u64,
    pub chemo: u64,
    pub imports: u64,
    pub descendants: u64,
    pub extinct: u64,
    pub deepest: u32,
    /// Families worth remembering that have died out, the latest last.
    #[serde(default)]
    pub lost: Vec<(u64, Family)>,
}
impl Families {
    fn start(&mut self, origin: Option<(MicrobeType, Biome)>, started: f32) -> Lineage {
        self.next += 1;
        let id = self.next;
        self.active.insert(
            id,
            Family {
                origin,
                started,
                living: 1,
                peak: 1,
                total: 1,
                depth: 0,
                ended: None,
                food: 0.0,
                carrion: 0.0,
                prey: 0.0,
                cell: None,
                first: None,
            },
        );
        Lineage {
            id,
            root: id,
            ..default()
        }
    }
    pub fn imported(&mut self) -> Lineage {
        self.imports += 1;
        self.start(None, 0.)
    }
    pub fn founder(&mut self, kind: MicrobeType, biome: Biome, time: f32) -> Lineage {
        match kind {
            MicrobeType::Nutrient => self.chemo += 1,
            MicrobeType::Photosynthetic => self.photo += 1,
        }
        self.start(Some((kind, biome)), time)
    }
    pub fn child(&mut self, parent: Lineage, mate: u64) -> Lineage {
        let Some(f) = self.active.get_mut(&parent.root) else {
            return default();
        };
        self.next += 1;
        self.descendants += 1;
        f.living += 1;
        f.total += 1;
        f.peak = f.peak.max(f.living);
        let generation = parent.generation + 1;
        f.depth = f.depth.max(generation);
        self.deepest = self.deepest.max(generation);
        Lineage {
            id: self.next,
            root: parent.root,
            parent: parent.id,
            mate,
            generation,
        }
    }
    /// A member of this family gained energy, some of it from flesh.
    pub fn meal(&mut self, root: u64, food: f32, carrion: f32, prey: f32) {
        if let Some(f) = self.active.get_mut(&root) {
            f.food += f64::from(food);
            f.carrion += f64::from(carrion);
            f.prey += f64::from(prey);
        }
    }
    pub fn death(&mut self, line: Lineage, time: f32) {
        if let Some(f) = self.active.get_mut(&line.root) {
            f.living -= 1;
            if f.living == 0 {
                self.extinct += 1;
                f.ended = Some(time);
                if f.peak >= MEMORABLE || self.pinned == Some(line.root) {
                    self.lost.push((line.root, f.clone()));
                    if self.lost.len() > REMEMBERED {
                        let least = (0..REMEMBERED).min_by_key(|i| self.lost[*i].1.total);
                        self.lost.remove(least.unwrap_or(0));
                    }
                }
                if self.pinned != Some(line.root) {
                    self.active.remove(&line.root);
                }
            }
        }
    }
    /// The largest living family that grew from the same line of cells.
    pub fn kin(&self, id: u64, family: &Family) -> Option<(u64, &Family)> {
        let line = family.cell?.0;
        let living = self.active.iter().filter(|f| *f.0 != id && f.1.living > 0);
        living
            .filter(|f| f.1.cell.is_some_and(|c| c.0 == line))
            .max_by_key(|f| f.1.living)
            .map(|(id, f)| (*id, f))
    }
    pub fn toggle(&mut self, id: u64) {
        let old = self.pinned.take();
        if let Some(k) = old
            && self.active.get(&k).is_some_and(|f| f.living == 0)
        {
            self.active.remove(&k);
        }
        if old != Some(id) && self.active.contains_key(&id) {
            self.pinned = Some(id);
        }
    }
}
#[test]
fn names_differ_and_stay() {
    let all: std::collections::HashSet<_> = (0..24_000).map(name).collect();
    assert_eq!(all.len(), 24_000);
    assert_eq!(name(58), name(58));
}
#[test]
fn large_and_pinned_families_are_remembered_with_their_kin() {
    let mut f = Families::default();
    let small = f.imported();
    f.death(small, 1.);
    assert!(f.lost.is_empty());
    let founder = f.founder(MicrobeType::Nutrient, Biome::OpenOcean, 120.);
    let cousin = f.founder(MicrobeType::Nutrient, Biome::OpenOcean, 130.);
    for line in [founder, cousin] {
        f.active.get_mut(&line.root).unwrap().cell = Some((7, 1));
    }
    let mut all = vec![founder];
    all.extend((1..MEMORABLE).map(|_| f.child(founder, 0)));
    f.meal(founder.root, 4., 1., 0.);
    all.iter().for_each(|line| f.death(*line, 420.));
    let f: Families = ron::from_str(&ron::to_string(&f).unwrap()).unwrap();
    let (id, family) = &f.lost[0];
    assert_eq!((f.lost.len(), *id), (1, founder.root));
    assert_eq!(f.kin(*id, family).unwrap().0, cousin.root);
    let told = family.obituary(*id);
    let rest = "died out after 2.5 days. It had 20 members, 20 at its height, and reached generation 1, living by grazing.";
    assert_eq!(told, format!("The {} family {rest}", name(founder.root)));

    // The list stays short, and the smallest family goes first.
    let mut f = f;
    for _ in 0..REMEMBERED + 3 {
        let pinned = f.imported();
        f.toggle(pinned.root);
        f.death(pinned, 500.);
    }
    assert_eq!(f.lost.len(), REMEMBERED);
    assert_eq!(f.lost[0].0, founder.root);
}
#[test]
fn pin_survives_extinction_and_reload() {
    let mut f = Families::default();
    let a = f.imported();
    let b = f.imported();
    let c = f.child(a, b.id);
    assert_eq!(
        (c.root, c.parent, c.mate, c.generation),
        (a.id, a.id, b.id, 1)
    );
    f.meal(a.root, 6., 2., 0.);
    f.meal(c.root, 2., 0., 2.);
    f.toggle(a.root);
    for x in [a, b, c] {
        f.death(x, 5.);
    }
    let mut f: Families = ron::from_str(&ron::to_string(&f).unwrap()).unwrap();
    assert_eq!(f.active.len(), 1);
    assert_eq!(f.active[&a.root].peak, 2);
    let family = &f.active[&a.root];
    assert_eq!((family.food, family.carrion, family.prey), (8., 2., 2.));
    assert_eq!(family.hunted(), 0.25);
    assert_eq!(family.diet(), Some([50, 25, 25]));
    assert_eq!(f.extinct, 2);
    f.toggle(a.root);
    assert!(f.active.is_empty());
    let new = f.imported();
    assert!(new.id > c.id);
    assert_eq!(f.active[&new.root].diet(), None);
}
