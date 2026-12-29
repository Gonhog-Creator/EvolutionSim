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
                if self.pinned != Some(line.root) {
                    self.active.remove(&line.root);
                }
            }
        }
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
