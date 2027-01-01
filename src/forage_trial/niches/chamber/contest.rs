//! Simultaneous starts with either paying family rare. Every slot, donor
//! draw and random seed is shared across food supplies.
use super::*;
use crate::components::{Corpse, FoodBud};
use crate::neat::{BrainLevelUnlock, InnovationTracker, NeatSpeciation};
use rand::{RngExt, seq::SliceRandom};

const START: usize = 12;
const PULSE: u64 = 15 * HZ;
#[derive(Clone, Copy)]
struct Refill {
    dose: f32,
    period: u64,
}

const USUAL: Refill = Refill {
    dose: 1.5,
    period: PULSE,
};
const RICH: Refill = Refill {
    dose: 6.,
    period: PULSE,
};
const FAST: Refill = Refill {
    dose: 1.5,
    period: PULSE / 4,
};
const UNIFORM: [&str; 3] = ["mixed", "cells", "plankton"];

#[derive(Clone, Copy)]
struct Design {
    seed: u64,
    rare: u64,
    food: &'static str,
    refill: Refill,
}

const LAYOUTS: [&str; 3] = ["banks", "stripes", "alternating"];

impl Design {
    fn supply(self, x: usize, pulse: u64) -> [f32; 2] {
        let half = [self.refill.dose / 2.; 2];
        let side = match self.food {
            "cells" => return [self.refill.dose, 0.],
            "plankton" => return [0., self.refill.dose],
            "mixed" => return half,
            "alternating" => pulse.is_multiple_of(2),
            "banks" | "stripes" if x == N / 2 => return half,
            "banks" => x < N / 2,
            "stripes" => x.is_multiple_of(2) == (x < N / 2),
            _ => unreachable!(),
        };
        if side == self.seed.is_multiple_of(2) {
            [self.refill.dose, 0.]
        } else {
            [0., self.refill.dose]
        }
    }
}

// Start a fresh mutation window above every inherited identifier.
fn tracker(donors: &[Donor]) -> InnovationTracker {
    let mut node = 0;
    let mut edge = 0;
    for d in donors {
        if let CreatureBrain::Neat(g) = &d.brain {
            for n in g.nodes() {
                node = node.max(n.id + 1);
            }
            for c in g.connections() {
                edge = edge.max(c.innovation + 1);
            }
        }
    }
    ron::from_str(&format!("(next_node_id:{node},next_innovation:{edge})")).unwrap()
}

#[derive(Default, Resource)]
struct History {
    groups: BTreeMap<u64, usize>,
    by_children: [u64; 2],
    cross: [u64; 2],
    origins: HashMap<u64, usize>,
    peak: usize,
}

fn newborns(
    mut history: ResMut<History>,
    born: Query<&Lineage, Added<Creature>>,
    population: Query<&Creature>,
) {
    history.peak = history.peak.max(population.iter().count());
    for line in &born {
        let k = history.groups[&line.root];
        if line.parent != 0 {
            assert_eq!(history.origins[&line.parent], k);
            if line.generation >= 2 {
                history.by_children[k] += 1;
            }
            if line.mate != 0 && history.origins[&line.mate] != k {
                history.cross[k] += 1;
            }
            assert!(history.origins.insert(line.id, k).is_none());
        }
    }
}

fn begin(donors: &[Donor], design: Design) -> App {
    let mut app = tank();
    reset(app.world_mut(), false);
    app.insert_resource(sim::SimRng(ChaCha8Rng::seed_from_u64(design.seed)))
        .insert_resource(tracker(donors))
        .insert_resource(BrainLevelUnlock::default_progression())
        .init_resource::<NeatSpeciation>()
        .init_resource::<crate::state::SimLog>()
        .add_systems(
            FixedUpdate,
            (
                sim::juvenile_growth_system,
                sim::health_regen_system,
                sim::reproduction_system,
                newborns,
                sim::death_system,
                sim::neat_speciation_system,
            )
                .chain()
                .after(sim::metabolism_system)
                .in_set(OceanPhase::Animals),
        );
    let w = app.world_mut();
    let mut analytics = AnalyticsData::default();
    let mut rng = ChaCha8Rng::seed_from_u64(design.seed ^ 0x1293);
    let groups = ROOTS.map(|root| {
        let mut group: Vec<_> = donors.iter().filter(|d| d.line.root == root).collect();
        group.shuffle(&mut rng);
        assert!(group.len() >= 10);
        group
    });
    let mut slots: Vec<usize> = (0..START).collect();
    slots.shuffle(&mut rng);
    let mut history = History::default();
    for (rank, slot) in slots.into_iter().enumerate() {
        let k = usize::from((rank < 2) != (design.rare == ROOTS[0]));
        let d = groups[k][if rank < 2 { rank } else { rank - 2 }];
        let mouth = Vec2::new((slot % 4) as f32 * 60. - 90., (slot / 4) as f32 * 80. - 80.);
        let heading = rng.random_range(0.0..std::f64::consts::TAU);
        let (mut b, body) = adult(d, mouth, heading, 0.2);
        b.lineage = analytics.families.imported();
        b.species_id = analytics.register_birth(0., &b.genome.0, &b.phenotype.0, None);
        history.groups.insert(b.lineage.root, k);
        history.origins.insert(b.lineage.id, k);
        let mut audit = w.resource_mut::<sim::FamilyAudit>();
        let record = audit.families.entry(b.lineage.root).or_default();
        record.living = 1;
        record.peak = 1;
        record.founder_energy = b.energy.current;
        w.spawn((b, body));
    }
    w.resource_mut::<SimStats>().births = START as u64;
    w.insert_resource(history);
    w.insert_resource(analytics);
    app
}

#[derive(Default)]
struct Boundaries {
    delivered: f64,
    leftover: f64,
    bodies: f64,
    cells: Vec<Entity>,
    extinct: [Option<u64>; 2],
    deaths: u64,
}

fn food(a: &crate::ledger::Inventory) -> f64 {
    a[Pool::Microbial as usize] + a[Pool::Plankton as usize] * f64::from(sim::TILE_FORAGE_RATE)
}

#[derive(Default)]
struct Group {
    alive: u64,
    born: u64,
    starved: u64,
    aged: u64,
    cells: f64,
    plankton: f64,
    attempts: u64,
    ticks: u64,
    crowded: u64,
    too_poor: u64,
}

fn census(w: &World) -> [Group; 2] {
    let mut counts = [Group::default(), Group::default()];
    let history = w.resource::<History>();
    for (root, a) in &w.resource::<sim::FamilyAudit>().families {
        let g = &mut counts[history.groups[root]];
        g.alive += a.living;
        g.born += a.births;
        g.starved += a.starved;
        g.aged += a.aged;
        g.cells += f64::from(a.food_microbe);
        g.plankton += f64::from(a.food_tile);
        g.attempts += a.attempts;
        g.ticks += a.observed_ticks;
        g.crowded += a.rejected_crowded;
        g.too_poor += a.rejected_energy;
    }
    let stats = w.resource::<SimStats>();
    assert_eq!(
        counts[0].alive + counts[1].alive,
        stats.births - stats.deaths
    );
    assert_eq!(stats.births as usize, history.origins.len());
    counts
}

fn interval(w: &mut World, design: Design, tick: u64, b: &mut Boundaries) {
    let pulse = (tick - 1).is_multiple_of(design.refill.period);
    let offered = f64::from(design.refill.dose) * (N * N) as f64;
    let previous = food(&w.resource::<Ledger>().end);
    if pulse {
        b.delivered += offered;
        b.leftover += previous;
        for e in b.cells.drain(..) {
            w.despawn(e);
        }
        b.cells = by_column(w, N, |x| {
            design.supply(x, (tick - 1) / design.refill.period)
        });
    }
    step(w, tick);
    let l = w.resource::<Ledger>();
    assert_eq!(food(&l.start), if pulse { offered } else { previous });
    assert_eq!(
        l.start[Pool::Meat as usize] + l.start[Pool::Carcass as usize],
        0.
    );
    let deaths = w.resource::<SimStats>().deaths;
    if deaths > b.deaths {
        b.bodies += l.end[Pool::Meat as usize] + l.end[Pool::Carcass as usize];
        let mut q = w.query_filtered::<Entity, Or<(With<FoodBud>, With<Corpse>)>>();
        let dead: Vec<_> = q.iter(w).collect();
        assert_eq!(dead.len() as u64, deaths - b.deaths);
        for e in dead {
            w.despawn(e);
        }
        b.deaths = deaths;
        for (k, g) in census(w).iter().enumerate() {
            if g.alive == 0 {
                b.extinct[k].get_or_insert(tick);
            }
        }
    }
}

const HEADER: &str = "seed,rare,food,second,root,alive,births,paid_by_children,cross_mates,starved,aged,extinct_tick,cells,plankton,attempts,ticks,crowded,poor,peak,offered,exports,remaining,consumed,bodies,residual";

fn contest(donors: &[Donor], design: Design, seconds: u64, out: &mut impl Write) {
    follow(donors, design, seconds, false, out);
}

fn follow(
    donors: &[Donor],
    design: Design,
    seconds: u64,
    stop_on_loss: bool,
    out: &mut impl Write,
) {
    let mut app = begin(donors, design);
    let w = app.world_mut();
    let mut b = Boundaries::default();
    for tick in 1..=seconds * HZ {
        interval(w, design, tick, &mut b);
        if !tick.is_multiple_of(60 * HZ) && tick != seconds * HZ {
            continue;
        }
        let mut counted = [0u64; 2];
        let mut live = w.query_filtered::<&Lineage, With<Creature>>();
        let h = w.resource::<History>();
        for line in live.iter(w) {
            if tick as f32 > sim::MAX_AGE * HZ as f32 {
                assert!(line.generation > 0);
            }
            counted[h.groups[&line.root]] += 1;
        }
        let l = w.resource::<Ledger>();
        let remaining = food(&l.end);
        let taken = |pool| {
            -l.totals
                .get(&(pool, "grazing"))
                .copied()
                .unwrap_or_default()
        };
        let eaten =
            taken(Pool::Microbial) + taken(Pool::Plankton) * f64::from(sim::TILE_FORAGE_RATE);
        assert!((b.delivered - b.leftover - remaining - eaten).abs() < 1e-6);
        for (k, g) in census(w).iter().enumerate() {
            assert_eq!(g.alive, counted[k]);
            let n = if ROOTS[k] == design.rare { 2 } else { 10 };
            assert_eq!(n + g.born, g.alive + g.starved + g.aged);
            writeln!(
                out,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                design.seed,
                design.rare,
                design.food,
                tick / HZ,
                ROOTS[k],
                g.alive,
                g.born,
                h.by_children[k],
                h.cross[k],
                g.starved,
                g.aged,
                b.extinct[k].unwrap_or(0),
                g.cells,
                g.plankton,
                g.attempts,
                g.ticks,
                g.crowded,
                g.too_poor,
                h.peak,
                b.delivered,
                b.leftover,
                remaining,
                eaten,
                b.bodies,
                l.peak.iter().copied().fold(0., f64::max)
            )
            .unwrap();
        }
        // Always reproduce the full eight-minute baseline. With no arrivals
        // a lost paying root cannot return, so the joint lifetime is known.
        if stop_on_loss && tick >= 480 * HZ && b.extinct.iter().any(Option::is_some) {
            break;
        }
    }
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn low_frequency() {
    series("contests", UNIFORM, USUAL);
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn arrangements() {
    series("layouts", LAYOUTS, USUAL);
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn rich_uniform() {
    series("rich", UNIFORM, RICH);
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn rich_layouts() {
    series("rich_layouts", LAYOUTS, RICH);
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn fast_mixed() {
    series("fast", ["mixed"], FAST);
}

fn series<const K: usize>(name: &str, foods: [&'static str; K], refill: Refill) {
    let Some(dir) = std::env::var_os("NICHE_SOURCE") else {
        return;
    };
    let donors = read_donors(Path::new(&dir), 70);
    let mut out = output(name, HEADER);
    let start = Instant::now();
    for seed in 61101..=61106 {
        for food in foods {
            for rare in ROOTS {
                contest(
                    &donors,
                    Design {
                        seed,
                        rare,
                        food,
                        refill,
                    },
                    480,
                    &mut out,
                );
                out.flush().unwrap();
                println!("{seed} {food} {rare}, {:?}", start.elapsed());
            }
        }
    }
}

#[test]
fn swaps_are_repeatable_and_replenishment_balances() {
    let donors: Vec<_> = (1..=20)
        .map(|seed| {
            let mut d = example(seed);
            d.line.root = ROOTS[(seed % 2) as usize];
            d
        })
        .collect();
    for rare in ROOTS {
        let design = Design {
            seed: 61101,
            rare,
            food: "mixed",
            refill: USUAL,
        };
        let mut a = Vec::new();
        let mut b = Vec::new();
        contest(&donors, design, 16, &mut a);
        contest(&donors, design, 16, &mut b);
        assert_eq!(a, b);
    }
}

#[test]
fn equal_energy_across_space_and_time() {
    assert_eq!(
        RICH.dose * FAST.period as f32,
        FAST.dose * RICH.period as f32
    );
    for refill in [USUAL, RICH] {
        for seed in [61101, 61102] {
            for food in LAYOUTS {
                let d = Design {
                    seed,
                    food,
                    rare: 19,
                    refill,
                };
                let mut total = [0.; 2];
                for pulse in 0..2 {
                    for x in 0..N {
                        let [a, b] = d.supply(x, pulse);
                        assert_eq!(a + b, refill.dose);
                        total[0] += a;
                        total[1] += b;
                    }
                }
                assert_eq!(total, [refill.dose * N as f32; 2]);
            }
        }
    }
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn follow_lorilen_rare() {
    long_series(ROOTS[0]);
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn follow_belene_rare() {
    long_series(ROOTS[1]);
}

fn long_series(rare: u64) {
    let Some(dir) = std::env::var_os("NICHE_SOURCE") else {
        return;
    };
    let donors = read_donors(Path::new(&dir), 70);
    let mut out = output(&format!("follow_{rare}"), HEADER);
    let start = Instant::now();
    for seed in 61101..=61106 {
        let d = Design {
            seed,
            rare,
            food: "mixed",
            refill: RICH,
        };
        follow(&donors, d, 8 * 3600, true, &mut out);
        out.flush().unwrap();
        println!("{seed} mixed {rare}, {:?}", start.elapsed());
    }
}
