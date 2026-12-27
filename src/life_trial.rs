//! How animals live and die in a generated ocean. Compiled only for tests.
use bevy::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

use crate::analytics::AnalyticsData;
use crate::components::*;
use crate::config::Settings;
use crate::ledger::{Ledger, Pool};
use crate::lineage::Lineage;
use crate::sim::FamilyAudit;
use crate::world::WorldGrid;

/// What one animal was, and what happened to it.
#[derive(Default)]
struct Life {
    generation: u64,
    diet: u8,
    size: f32,
    metabolism: f32,
    max: f32,
    birth_cost: f32,
    start: f32,
    age: f32,
    /// Highest reserve as a share of what one birth costs.
    peak: f32,
    /// Sum over samples of dissolved food in the animal's tile.
    nutrients: f64,
    samples: u32,
    children: u32,
    alive: bool,
    genome: Option<crate::genome::Genome>,
    brain: Option<CreatureBrain>,
    eyes: usize,
}

/// SEED and MINUTES, plus the rules of `testing::generated_ocean`. GAIT set to
/// heritable, frozen or scrambled also swims every genome in still water.
#[test]
#[ignore = "measurement"]
fn life_trial() {
    let number =
        |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap());
    let (seed, minutes) = (number("SEED", 42), number("MINUTES", 10));
    let mut app = crate::testing::generated_ocean(seed);
    app.init_resource::<FamilyAudit>();
    let gait = std::env::var("GAIT").ok();
    let swim = gait.is_some();
    crate::sim::tests::control_gaits(&mut app, gait.as_deref().unwrap_or(""));
    if std::env::var("PEACE").as_deref() == Ok("1") {
        crate::hunting::tests::keep_the_peace(&mut app);
    }
    let sim = &app.world().resource::<Settings>().simulation;
    let (w, h) = (sim.world_width, sim.world_height);
    let mut clock = std::time::Duration::ZERO;
    let mut lives = BTreeMap::<u64, Life>::new();
    println!("minute,seed,minute,animals,families,births,deaths,killed");
    // CLOSE stops new founders after that many minutes.
    let close = number("CLOSE", u64::MAX);
    for minute in 1..=minutes {
        if minute > close {
            app.insert_resource(crate::sim::ClosedFounders);
        }
        for _ in 0..3600 {
            let start = std::time::Instant::now();
            app.update();
            clock += start.elapsed();
            let world = app.world_mut();
            world.resource::<Ledger>().assert_balanced();
            let mut query = world.query_filtered::<(
                &Lineage,
                &Position,
                &Energy,
                &Age,
                &CreaturePhenotype,
                &CreatureGenome,
                &CreatureBrain,
            ), With<Creature>>();
            for life in lives.values_mut() {
                life.alive = false;
            }
            let mut parents = Vec::new();
            let mut roots = Vec::new();
            for (line, pos, energy, age, body, genome, brain) in query.iter(world) {
                let life = lives.entry(line.id).or_insert_with(|| {
                    parents.push(line.parent);
                    roots.push(line.root);
                    Life {
                        generation: line.generation.into(),
                        diet: body.0.food_mask,
                        size: body.0.size,
                        metabolism: body.0.metabolism,
                        max: energy.max,
                        birth_cost: energy.max * body.0.maternal_investment * 1.25,
                        start: energy.current,
                        genome: swim.then(|| genome.0.clone()),
                        brain: swim.then(|| brain.clone()),
                        eyes: body.0.eye_count.min(2),
                        ..default()
                    }
                });
                life.alive = true;
                life.age = age.0;
                life.peak = life.peak.max(energy.current / life.birth_cost);
                life.samples += 1;
                let grid = world.resource::<WorldGrid>();
                let (x, y) = grid.world_to_tile(pos.0, w, h);
                life.nutrients += f64::from(grid.tile(x, y).nutrients);
            }
            for mother in parents {
                if let Some(life) = lives.get_mut(&mother) {
                    life.children += 1;
                }
            }
            let mut audit = world.resource_mut::<FamilyAudit>();
            for root in roots {
                audit.families.entry(root).or_default();
            }
        }
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Lineage, With<Creature>>();
        let roots: Vec<u64> = query.iter(world).map(|l| l.root).collect();
        println!(
            "minute,{seed},{minute},{},{},{},{},{}",
            roots.len(),
            roots.iter().collect::<BTreeSet<_>>().len(),
            world.resource::<AnalyticsData>().families.descendants,
            world.resource::<crate::state::SimStats>().deaths,
            world.resource::<crate::state::SimStats>().combat_deaths,
        );
    }
    println!(
        "life,seed,id,generation,diet,size,metabolism,max,birth_cost,start,age,peak,nutrients,children,alive"
    );
    for (id, l) in &lives {
        println!(
            "life,{seed},{id},{},{},{:.3},{:.3},{:.1},{:.1},{:.2},{:.2},{:.3},{:.4},{},{}",
            l.generation,
            l.diet,
            l.size,
            l.metabolism,
            l.max,
            l.birth_cost,
            l.start,
            l.age,
            l.peak,
            l.nutrients / f64::from(l.samples.max(1)),
            l.children,
            u8::from(l.alive)
        );
    }
    // Meaningful only when nothing else is running.
    let mut spent: Vec<_> = app
        .world_mut()
        .resource_mut::<crate::state::SystemTimings>()
        .take_accumulated()
        .into_iter()
        .collect();
    spent.sort_by_key(|(_, t)| std::cmp::Reverse(t.sum));
    let ticks = (minutes * 3600) as f64;
    println!("time,seed,system,us_per_tick,max_us");
    println!(
        "time,{seed},whole tick,{:.2},",
        clock.as_secs_f64() * 1e6 / ticks
    );
    for (name, t) in spent {
        println!(
            "time,{seed},{name},{:.2},{}",
            t.sum.as_secs_f64() * 1e6 / ticks,
            t.max.as_micros()
        );
    }

    use rayon::prelude::*;
    let lives: Vec<_> = lives.into_iter().collect();
    let swims: Vec<_> = lives
        .par_iter()
        .filter_map(|(id, l)| {
            let genome = l.genome.as_ref()?;
            let t = crate::jointed::SwimTrial::run(genome);
            let links = genome.body_links();
            let plan = genome.build_body_plan();
            let thick = links.iter().map(|l| l.width).fold(0.0, f64::max);
            let volume: f64 = links.iter().map(crate::genome::Link::volume).sum();
            // Positive when this brain turns this body toward food it sees
            // (sense 13) or smells (24) at one side.
            let way = (t.turn * t.speed).signum() as f32;
            let toward = [13, 24].map(|sense| {
                way * crate::steer_trial::steering(l.brain.as_ref().unwrap(), sense, l.eyes)
            });
            Some(format!(
                "swim,{seed},{id},{},{},{},{:.5},{:.5},{:.5},{:.5},{},{:.2},{:.3},{},{:.3},{:.3},{:.3},{:.3},{}",
                l.generation,
                l.children,
                u8::from(l.alive),
                t.speed,
                t.cost,
                toward[0],
                toward[1],
                links.len(),
                // Length in cube roots of the volume: how drawn out it is.
                links.iter().map(|l| l.length).sum::<f64>() / volume.cbrt(),
                links.iter().map(|l| l.fin).sum::<f64>() / links.len() as f64,
                links.iter().filter(|l| l.limb.is_some()).count(),
                links
                    .iter()
                    .filter_map(|l| l.limb.map(|m| m.length))
                    .sum::<f64>(),
                plan.mouth_size,
                plan.jaw_size,
                // Greatest width, in cube roots of the volume.
                thick * 0.3 / volume.cbrt(),
                l.eyes
            ))
        })
        .collect();
    println!(
        "swim,seed,id,generation,children,alive,speed,cost,sight,scent,links,slender,fin,limbs,reach,mouth,jaw,girth,eyes"
    );
    for row in swims {
        println!("{row}");
    }
    let seconds: f64 = lives.iter().map(|(_, l)| f64::from(l.samples) / 60.0).sum();
    println!("seconds,{seed},{seconds:.1}");
    let world = app.world();
    for ((pool, cause), amount) in &world.resource::<Ledger>().totals {
        let share = if *pool == Pool::Animal {
            amount / seconds
        } else {
            0.0
        };
        println!("flow,{seed},{pool:?},{cause},{amount:.2},{share:.5}");
    }
    // Attachment, division and mouth genes of the living cells.
    let mut cells = world.try_query::<&crate::microbes::Cell>().unwrap();
    let genes: Vec<_> = cells.iter(world).map(|c| (c.genes, c.colony)).collect();
    let share = |f: &dyn Fn(crate::microbes::Genes) -> u8| {
        genes.iter().map(|(g, _)| f32::from(f(*g))).sum::<f32>() / 255.0 / genes.len() as f32
    };
    println!(
        "cells,{seed},{},{},{:.3},{:.3},{:.3},{}",
        genes.len(),
        world.resource::<crate::microbes::LivingMicrobes>().engulfed,
        share(&|g| g.stick),
        share(&|g| g.divide),
        share(&|g| g.mouth),
        genes.iter().filter(|(_, colony)| *colony != 0).count()
    );
    // Living families, and what share of their food was hunted or found dead.
    let families = &world.resource::<AnalyticsData>().families;
    for (root, f) in families.active.iter().filter(|(_, f)| f.living > 0) {
        let dead = f.carrion / f.food.max(f64::MIN_POSITIVE);
        let (living, depth, hunted) = (f.living, f.depth, f.hunted());
        println!("family,{seed},{root},{living},{depth},{hunted:.3},{dead:.3}");
    }
    let stats = world.resource::<crate::state::SimStats>();
    println!(
        "deaths,{seed},{},{},{}",
        stats.starvation_deaths, stats.age_deaths, stats.combat_deaths
    );
    let mut sum = [0u64; 13];
    for r in world.resource::<FamilyAudit>().families.values() {
        for (total, value) in sum.iter_mut().zip([
            r.observed_ticks,
            r.low_reserve_ticks,
            r.attempts,
            r.edible_encounters,
            r.ingestions,
            r.missed_attempts,
            r.missed_bud,
            r.missed_microbe,
            r.missed_tile,
            r.rejected_energy,
            r.rejected_crowded,
            r.idle_access[0].iter().sum(),
            r.idle_access[1].iter().sum(),
        ]) {
            *total += value;
        }
    }
    println!(
        "feeding,seed,observed,hungry,attempts,encounters,meals,missed,missed_bud,missed_microbe,missed_tile,poor,crowded,idle_fed,idle_hungry"
    );
    println!("feeding,{seed},{}", sum.map(|v| v.to_string()).join(","));
}
