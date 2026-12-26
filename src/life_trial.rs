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
}

/// SEED and MINUTES, plus the rules of `testing::generated_ocean`.
#[test]
#[ignore = "measurement"]
fn life_trial() {
    let number =
        |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap());
    let (seed, minutes) = (number("SEED", 42), number("MINUTES", 10));
    let mut app = crate::testing::generated_ocean(seed);
    app.init_resource::<FamilyAudit>();
    let sim = &app.world().resource::<Settings>().simulation;
    let (w, h) = (sim.world_width, sim.world_height);
    let mut lives = BTreeMap::<u64, Life>::new();
    println!("minute,seed,minute,animals,families,births,deaths");
    for minute in 1..=minutes {
        for _ in 0..3600 {
            app.update();
            let world = app.world_mut();
            world.resource::<Ledger>().assert_balanced();
            let mut query = world.query_filtered::<(
                &Lineage,
                &Position,
                &Energy,
                &Age,
                &CreaturePhenotype,
            ), With<Creature>>();
            for life in lives.values_mut() {
                life.alive = false;
            }
            let mut parents = Vec::new();
            let mut roots = Vec::new();
            for (line, pos, energy, age, body) in query.iter(world) {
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
            "minute,{seed},{minute},{},{},{},{}",
            roots.len(),
            roots.iter().collect::<BTreeSet<_>>().len(),
            world.resource::<AnalyticsData>().families.descendants,
            world.resource::<crate::state::SimStats>().deaths,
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
    let seconds: f64 = lives.values().map(|l| f64::from(l.samples) / 60.0).sum();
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
