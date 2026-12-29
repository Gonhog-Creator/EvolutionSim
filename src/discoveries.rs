//! What an ocean has achieved, and the points it earned for it.
//!
//! Points reward what evolution led to. Births, mutations, arrivals and waiting
//! pay nothing by themselves, because a swarm of short lives makes the most of
//! them. Nothing here changes the ocean: it reads the journal and the families.
use crate::{
    biomes::Biome,
    journal::{CellStep, Journal},
    lineage::{Families, Family},
    world::DAY_LENGTH,
};
use serde::{Deserialize, Serialize};

/// Living members that make a family more than a run of luck.
const MANY: u64 = 10;
/// Generations of the first reward. Each later one takes twice as many.
const DEEP: u32 = 8;
/// Share of its food that a family of hunters tears from living animals.
const HUNTED: f64 = 0.25;

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Discoveries {
    /// Points from families that last, paid a little at a time.
    pub steady: f64,
    /// How often the deepest thriving family has doubled `DEEP`, counting from 1.
    depth: u32,
    hunters: bool,
    checked: f32,
    /// Points paid for broken walls, and how many there were.
    spent: u64,
    opened: u32,
    /// Food falls so far, and groups that were carried.
    falls: u32,
    journeys: u32,
}

/// One thing an ocean can achieve.
pub struct Goal {
    pub text: String,
    pub points: u32,
    pub done: bool,
    need: Need,
}

/// What an open goal waits for, where a family can be seen on the way to it.
#[derive(Clone, Copy, PartialEq)]
enum Need {
    Other,
    Depth(u32),
    Hunting,
}

/// Whether a family is large and old enough to count.
fn lasting(family: &Family) -> bool {
    family.living >= MANY && family.depth >= DEEP
}

/// Points a day for this many lasting families. The second adds half as much as
/// the first and the third a third.
pub fn income(families: usize) -> f64 {
    (1..=families).map(|n| 1.0 / n as f64).sum()
}

pub fn lasting_families(families: &Families) -> usize {
    families.active.values().filter(|f| lasting(f)).count()
}

impl Discoveries {
    /// Look once per simulated second.
    pub(crate) fn observe(&mut self, seconds: f32, families: &Families) {
        let passed = seconds - self.checked;
        if passed < 1.0 {
            return;
        }
        self.checked = seconds;
        let mut count = 0;
        for family in families.active.values().filter(|f| lasting(f)) {
            count += 1;
            self.depth = self.depth.max((family.depth / DEEP).ilog2() + 1);
            self.hunters |= family.hunted() >= HUNTED;
        }
        self.steady += income(count) * f64::from(passed / DAY_LENGTH);
    }

    /// Everything reached so far, and what could come next.
    pub fn goals(&self, journal: &Journal) -> Vec<Goal> {
        let mut goals = Vec::new();
        let mut goal = |text: String, points, done| {
            let need = Need::Other;
            goals.push(Goal {
                text,
                points,
                done,
                need,
            });
        };
        let (born, settled, steps) = journal.reached();
        for (step, text, points) in [
            (CellStep::Meal, "A cell swallowed another", 3),
            (CellStep::Gas, "Cells live on vent gas", 10),
            (CellStep::Light, "Cells live on light and vent gas", 20),
            (CellStep::Water, "Cells make oxygen", 40),
        ] {
            let done = steps.contains(&step);
            // The other three need a young ocean, which nobody can start yet.
            if done || step == CellStep::Meal {
                goal(text.into(), points, done);
            }
        }
        let places = |list: &[Biome], done: &str, next: &str| {
            let mut out: Vec<_> = list
                .iter()
                .map(|b| (format!("{done} the {}", b.name()), true))
                .collect();
            if list.len() < Biome::ALL.len() {
                out.push((next.into(), false));
            }
            out
        };
        for (text, done) in places(born, "Young born in", "Young born in a new habitat") {
            // One birth is luck, often by a newcomer, so it pays little.
            goal(text, 1, done);
        }
        for (text, done) in places(
            settled,
            "A family from elsewhere settled in",
            "A family settles in a habitat new to it",
        ) {
            goal(text, 2, done);
        }
        for level in 1..=self.depth + 1 {
            goal(
                format!(
                    "A family of {MANY} or more, {} generations deep",
                    DEEP << (level - 1)
                ),
                5 << (level - 1),
                level <= self.depth,
            );
        }
        let deepest = DEEP << self.depth;
        goal(
            "A lasting family takes a quarter of its food by hunting".into(),
            25,
            self.hunters,
        );
        let n = goals.len();
        goals[n - 1].need = Need::Hunting;
        goals[n - 2].need = Need::Depth(deepest);
        goals
    }

    /// How far the best family is on the way to an open goal, from 0 to 1.
    pub fn progress(&self, goal: &Goal, families: &Families) -> Option<(f32, String)> {
        let living = families.active.iter().filter(|(_, f)| f.living > 0);
        match goal.need {
            _ if goal.done => None,
            Need::Other => None,
            Need::Depth(deep) => {
                // Both have to come true in the same family.
                let near = |f: &Family| {
                    let many = f.living as f32 / MANY as f32;
                    many.min(1.) * (f.depth as f32 / deep as f32).min(1.)
                };
                let (id, best) = living.max_by(|a, b| near(a.1).total_cmp(&near(b.1)))?;
                let text = format!(
                    "Closest is the {} family: {} living, generation {}",
                    crate::lineage::name(*id),
                    best.living,
                    best.depth
                );
                Some((near(best), text))
            }
            Need::Hunting => {
                let best = living
                    .filter(|(_, f)| lasting(f))
                    .max_by(|a, b| a.1.hunted().total_cmp(&b.1.hunted()));
                let Some((id, best)) = best else {
                    return Some((0., "No lasting family yet".into()));
                };
                let share = best.hunted();
                let text = format!(
                    "Best is the {} family with {:.0}%",
                    crate::lineage::name(*id),
                    share * 100.
                );
                Some(((share / HUNTED).min(1.) as f32, text))
            }
        }
    }

    /// Points for the next wall of this many tiles. Every wall makes the next one
    /// half as dear again as the first, because each new water brings new firsts.
    pub fn price(&self, thickness: u32) -> u64 {
        u64::from((8 + 2 * thickness) * (2 + self.opened) / 2)
    }

    /// Points for the next food fall. Each costs half as much again as the first.
    pub fn fall_price(&self) -> u64 {
        5 * u64::from(2 + self.falls)
    }

    pub fn falls(&self) -> u32 {
        self.falls
    }

    /// Pay for a food fall. False, and nothing paid, if the points do not reach.
    pub(crate) fn pay_fall(&mut self, journal: &Journal, price: u64) -> bool {
        let enough = self.left(journal) >= price;
        if enough {
            self.spent += price;
            self.falls += 1;
        }
        enough
    }

    /// Points for the next group that is carried, raised in the same way.
    pub fn journey_price(&self) -> u64 {
        5 * u64::from(2 + self.journeys)
    }

    /// Pay for a journey. False, and nothing paid, if the points do not reach.
    pub(crate) fn pay_journey(&mut self, journal: &Journal, price: u64) -> bool {
        let enough = self.left(journal) >= price;
        if enough {
            self.spent += price;
            self.journeys += 1;
        }
        enough
    }

    /// Points that can be spent.
    pub fn left(&self, journal: &Journal) -> u64 {
        self.points(journal).saturating_sub(self.spent)
    }

    /// Pay for a wall. False, and nothing paid, if the points do not reach.
    pub(crate) fn pay(&mut self, journal: &Journal, price: u64) -> bool {
        let enough = self.left(journal) >= price;
        if enough {
            self.spent += price;
            self.opened += 1;
        }
        enough
    }

    /// All points earned so far.
    pub fn points(&self, journal: &Journal) -> u64 {
        let once: u32 = self
            .goals(journal)
            .iter()
            .filter(|g| g.done)
            .map(|g| g.points)
            .sum();
        u64::from(once) + self.steady as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::MicrobeType;

    /// A family of this many living members and generations.
    fn family(all: &mut Families, living: u64, depth: u32) -> u64 {
        let root = all
            .founder(MicrobeType::Nutrient, Biome::OpenOcean, 0.0)
            .root;
        let f = all.active.get_mut(&root).unwrap();
        (f.living, f.depth) = (living, depth);
        root
    }

    /// When an ocean earns what. SEED, MINUTES and the rules of `generated_ocean`.
    #[test]
    #[ignore = "measurement"]
    fn points_report() {
        let number =
            |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse().unwrap());
        let seed = number("SEED", 42);
        let mut app = crate::testing::generated_ocean(seed);
        let mut known = 0;
        for minute in 1..=number("MINUTES", 20) {
            (0..3600).for_each(|_| app.update());
            let a = app.world().resource::<crate::analytics::AnalyticsData>();
            let done: Vec<_> = a.discoveries.goals(&a.journal);
            let done: Vec<_> = done.iter().filter(|g| g.done).map(|g| &g.text).collect();
            if done.len() > known || minute % 5 == 0 {
                println!(
                    "points,{seed},{minute},{},steady {:.1},lasting {},goals {}",
                    a.discoveries.points(&a.journal),
                    a.discoveries.steady,
                    lasting_families(&a.families),
                    done.len()
                );
            }
            known = done.len();
            if minute == number("MINUTES", 20) {
                println!("found,{seed},{done:?}");
                let hunted = a.families.active.values().filter(|f| lasting(f));
                let hunted = hunted.map(|f| f.hunted()).fold(0.0, f64::max);
                println!("hunted,{seed},{hunted:.2}");
            }
        }
    }

    #[test]
    fn progress_follows_one_family_and_ends_with_the_goal() {
        let (mut d, mut all) = (Discoveries::default(), Families::default());
        let shown = |d: &Discoveries, all: &Families| -> Vec<_> {
            let goals = d.goals(&Journal::default());
            goals.iter().filter_map(|g| d.progress(g, all)).collect()
        };
        // A large shallow family and a small deep one are both halfway.
        family(&mut all, 400, DEEP / 4);
        let best = family(&mut all, MANY / 2, 90);
        let now = shown(&d, &all);
        assert_eq!(now.len(), 2);
        assert_eq!(now[0].0, 0.5);
        assert!(
            now[0]
                .1
                .contains(&format!("{} family:", crate::lineage::name(best))),
            "{now:?}"
        );
        assert_eq!(now[1].1, "No lasting family yet");
        let root = family(&mut all, MANY, DEEP);
        all.meal(root, 10.0, 0.0, 1.0);
        d.observe(1.0, &all);
        // The next goal takes twice as many generations.
        let now = shown(&d, &all);
        assert_eq!((now[0].0, now[1].0), (0.5, 0.4));
    }

    #[test]
    fn swarms_and_waiting_earn_nothing() {
        let (mut d, mut all) = (Discoveries::default(), Families::default());
        for _ in 0..50 {
            family(&mut all, 400, DEEP - 1);
            family(&mut all, MANY - 1, 40);
        }
        for second in 0..10_000 {
            d.observe(second as f32, &all);
        }
        assert_eq!(d.points(&Journal::default()), 0);
    }

    #[test]
    fn deep_families_pay_once_and_then_steadily() {
        let (mut d, mut all) = (Discoveries::default(), Families::default());
        let root = family(&mut all, MANY, 17);
        d.observe(1.0, &all);
        // Eight and sixteen generations.
        assert_eq!(d.points(&Journal::default()), 5 + 10);
        d = ron::from_str(&ron::to_string(&d).unwrap()).unwrap();
        for tick in 60..=60 * 121 {
            d.observe(tick as f32 / 60.0, &all);
        }
        assert!((d.steady - 1.0).abs() < 0.02, "{}", d.steady);
        // A hunt pays for a lasting family only, and what was earned stays.
        all.meal(root, 10.0, 0.0, 3.0);
        d.observe(200.0, &all);
        let before = d.points(&Journal::default());
        assert_eq!(before, 5 + 10 + 25 + 1);
        all.active.clear();
        d.observe(900.0, &all);
        assert_eq!(d.points(&Journal::default()), before);
    }

    #[test]
    fn a_wall_is_paid_once_and_only_with_points() {
        let journal = Journal::default();
        let mut d = Discoveries {
            steady: 40.0,
            ..Default::default()
        };
        let price = d.price(4);
        assert_eq!(price, 16);
        assert!(d.pay(&journal, price));
        assert_eq!((d.points(&journal), d.left(&journal)), (40, 24));
        assert_eq!(d.price(4), 24);
        d = ron::from_str(&ron::to_string(&d).unwrap()).unwrap();
        assert!(!d.pay(&journal, 25));
        assert_eq!((d.left(&journal), d.price(4)), (24, 24));
    }

    #[test]
    fn another_family_adds_less_than_the_one_before() {
        assert_eq!(income(0), 0.0);
        for n in 1..20 {
            assert!(income(n + 1) - income(n) < income(n) - income(n - 1));
        }
    }
}
