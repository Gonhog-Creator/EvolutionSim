//! How animals live and die in a generated ocean. Compiled only for tests.
use bevy::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

use crate::analytics::AnalyticsData;
use crate::components::*;
use crate::config::Settings;
use crate::ledger::{Ledger, Pool};
use crate::lineage::Lineage;
use crate::sim::FamilyAudit;
use crate::world::{LightGrid, WorldGrid};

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
    /// Sum over samples of the distance to its preferred temperature.
    off: f64,
    liking: f32,
    at: Option<Vec2>,
    /// Where it was at the last look, once in ten seconds.
    anchor: Option<Vec2>,
    samples: u32,
    children: u32,
    alive: bool,
    root: u64,
    parent: u64,
    /// Tick of birth.
    born: u64,
    genome: Option<crate::genome::Genome>,
    /// Cell family of an animal that grew from a cell.
    cell: Option<(u64, u32)>,
    brain: Option<CreatureBrain>,
    eyes: usize,
    /// Muscle of its hindmost link at birth.
    strength: f64,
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
    // ORPHANS=1 cuts the line from cell to animal: random genes, as before.
    if std::env::var("ORPHANS").as_deref() == Ok("1") {
        app.world_mut()
            .resource_mut::<crate::microbes::LivingMicrobes>()
            .unrelated = true;
    }
    // AIR=old makes life cheaper in water without oxygen, as before.
    let old = |name: &str| std::env::var(name).as_deref() == Ok("old");
    app.insert_resource(crate::budget::OldRules {
        air: old("AIR"),
        // FOSTER=1 swaps body genes and brain, FOSTER=body or brain only one,
        // and FOSTER=none swaps nothing. All of them take away the mate.
        foster: ["body", "brain", "none"]
            .map(|part| std::env::var("FOSTER").is_ok_and(|v| v == "1" || v == part)),
        // CELLS=old leaves cells without a sense of temperature.
        cells: old("CELLS"),
    });
    // Animal seconds by quarter of saturation, and by region.
    let mut breaths = [0u64; 4];
    let mut regions = BTreeMap::<String, (u64, f64, [f64; 5])>::new();
    if std::env::var("PEACE").as_deref() == Ok("1") {
        crate::hunting::tests::keep_the_peace(&mut app);
    }
    let sim = &app.world().resource::<Settings>().simulation;
    let (w, h) = (sim.world_width, sim.world_height);
    let mut clock = std::time::Duration::ZERO;
    let mut lives = BTreeMap::<u64, Life>::new();
    println!("minute,seed,minute,animals,families,births,deaths,killed");
    // Samples, then sums of speed, seen speed, plankton and their product.
    let mut strain = [0.0f64; 5];
    // Animal seconds, and those that pass each test of `chances`.
    let mut meets = [0.0f64; 7];
    // Looks ten seconds apart, and those that found an animal where it was. Then
    // animal ticks, and those with a stroke over 20 mm/s, of which few are real.
    let mut rest = [0u64; 4];
    // CLOSE stops new founders after that many minutes.
    let close = number("CLOSE", u64::MAX);
    for minute in 1..=minutes {
        if minute > close {
            app.insert_resource(crate::sim::ClosedFounders);
        }
        for tick in 0..3600 {
            let start = std::time::Instant::now();
            app.update();
            clock += start.elapsed();
            let world = app.world_mut();
            world.resource::<Ledger>().assert_balanced();
            if tick % 60 == 0 {
                let now = crate::hunting::tests::chances(world);
                for (sum, now) in meets.iter_mut().zip(now) {
                    *sum += now;
                }
            }
            let mut query = world.query_filtered::<(
                &Lineage,
                (&Position, &Velocity),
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
            let families = &world.resource::<AnalyticsData>().families.active;
            let origin = |root| families.get(&root).and_then(|f| f.cell);
            for (line, (pos, vel), energy, age, body, genome, brain) in query.iter(world) {
                let life = lives.entry(line.id).or_insert_with(|| {
                    parents.push(line.parent);
                    roots.push(line.root);
                    Life {
                        generation: line.generation.into(),
                        root: line.root,
                        parent: line.parent,
                        born: (minute - 1) * 3600 + tick,
                        diet: body.0.food_mask,
                        size: body.0.size,
                        metabolism: body.0.metabolism,
                        max: energy.max,
                        birth_cost: energy.max * body.0.maternal_investment * 1.25,
                        start: energy.current,
                        genome: Some(genome.0.clone()),
                        cell: (line.parent == 0).then(|| origin(line.root)).flatten(),
                        brain: swim.then(|| brain.clone()),
                        eyes: body.0.eye_count.min(2),
                        strength: genome.0.body_links()[0].strength,
                        ..default()
                    }
                });
                life.alive = true;
                life.age = age.0;
                life.peak = life.peak.max(energy.current / life.birth_cost);
                life.samples += 1;
                if tick % 600 == 0 {
                    if let Some(was) = life.anchor {
                        rest[0] += 1;
                        rest[1] += u64::from(was.distance(pos.0) < 0.5);
                    }
                    life.anchor = Some(pos.0);
                }
                rest[2] += 1;
                rest[3] += u64::from(vel.0.length() > 20.0 / 2.8);
                let grid = world.resource::<WorldGrid>();
                let (x, y) = grid.world_to_tile(pos.0, w, h);
                let tile = grid.tile(x, y);
                life.nutrients += f64::from(tile.nutrients);
                if let Some(plankton) = &grid.plankton {
                    // Speed as told and as seen, and food around the animal.
                    let seen = life.at.map_or(0.0, |at| at.distance(pos.0) * 60.0);
                    life.at = Some(pos.0);
                    let food = plankton.amount(y * grid.width + x);
                    let now = [vel.0.length(), seen, food, food * vel.0.length()];
                    for (sum, v) in strain.iter_mut().zip([1.0].into_iter().chain(now)) {
                        *sum += f64::from(v);
                    }
                }
                let air = tile.oxygen / crate::world::do_saturation(tile.temperature).max(0.001);
                breaths[((air * 4.0) as usize).min(3)] += 1;
                let region = regions.entry(format!("{:?}", tile.biome)).or_default();
                let off = tile.temperature - body.0.thermal_pref;
                life.off += f64::from(off.abs());
                life.liking = body.0.thermal_pref;
                let heat = (-off * off / 128.0).exp();
                region.0 += 1;
                region.1 += f64::from(air);
                for (sum, v) in region.2.iter_mut().zip([
                    heat,
                    off,
                    if off > 5.0 { 1.0 } else { 0.0 },
                    if off < -5.0 { 1.0 } else { 0.0 },
                    body.0.size,
                ]) {
                    *sum += f64::from(v);
                }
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
        let mut plants = BTreeMap::<String, u32>::new();
        for species in world
            .query_filtered::<&PlantSpecies, With<RootedPlant>>()
            .iter(world)
        {
            *plants.entry(format!("{species:?}")).or_default() += 1;
        }
        let rooted = world.resource::<crate::microbes::LivingMicrobes>().rooted;
        let standing: u32 = plants.values().sum();
        println!("rooted,{seed},{minute},{rooted},{standing}");
        println!(
            "chances,{seed},{minute},{:.1?}",
            crate::rooting::chances(world)
        );
        for (species, n) in &plants {
            println!("plants,{seed},{minute},{species},{n}");
        }
        if minute % 10 == 0 {
            // Every living animal and its genes, to see how varied they are.
            let mut all = world.query_filtered::<(
                &Lineage,
                &Position,
                &CreatureGenome,
                &CreaturePhenotype,
                &crate::genome::SpeciesId,
            ), With<Creature>>();
            for (line, pos, genome, body, species) in all.iter(world) {
                let grid = world.resource::<WorldGrid>();
                let (x, y) = grid.world_to_tile(pos.0, w, h);
                let genes: String = genome.0.bytes[..32]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                println!(
                    "one,{seed},{minute},{},{},{:x},{},{:.3},{:.1},{:.2},{},{x},{y},{:?},{genes}",
                    line.id,
                    line.root,
                    species.0,
                    body.0.food_mask,
                    body.0.size,
                    body.0.thermal_pref,
                    body.0.maternal_investment,
                    genome.0.body_links().len(),
                    grid.tile(x, y).biome
                );
            }
        }
        println!("meets,{seed},{minute},{meets:.0?}");
        meets = [0.0; 7];
        // How many living animals have each part of a body that can evolve.
        let mut parts = [0u32; 6];
        let mut all = world.query_filtered::<&CreatureGenome, With<Creature>>();
        for genome in all.iter(world) {
            let links = genome.0.body_links();
            for (n, has) in parts.iter_mut().zip([
                links.len() > 1,
                links.len() > 2,
                links.iter().any(|l| l.strength > 0.0),
                links.iter().any(|l| l.fin > 0.0),
                links.iter().any(|l| l.limb.is_some()),
                genome.0.decode().eye_count > 0,
            ]) {
                *n += u32::from(has);
            }
        }
        let [hinge, three, muscle, fin, limb, eye] = parts;
        println!("parts,{seed},{minute},{hinge},{three},{muscle},{fin},{limb},{eye}");
        // Animals, those with muscle doing 5% of their swimming, the share of
        // all swimming energy, links, length in mm, speed in mm/s and cilia.
        let mut all = world
            .query_filtered::<(&crate::jointed::JointedBody, &Age, &Velocity), With<Creature>>();
        let mut sums = [0.0f64; 7];
        for (body, age, vel) in all.iter(world) {
            let share = body.muscle_share(age.0.into());
            let mm = f64::from(crate::currents::TILE_METRES) * 50.0;
            let more = [
                1.0,
                f64::from(u8::from(share > 0.05)),
                share,
                body.gait.links.len() as f64,
                f64::from(body.length()) * mm,
                f64::from(vel.0.length()) * mm,
                body.gait.cilia.unwrap_or(0.0),
            ];
            sums.iter_mut().zip(more).for_each(|(s, v)| *s += v);
        }
        let [n, strong, rest @ ..] = sums;
        let [share, links, long, fast, cilia] = rest.map(|v| v / n.max(1.0));
        println!(
            "swims,{seed},{minute},{n},{strong},{share:.3},{links:.2},{long:.1},{fast:.2},{cilia:.2}"
        );
        // Colonies: how many, their largest, and the energy they hold.
        let mut held = BTreeMap::<u64, (u32, f32, u32)>::new();
        let mut cells = world.query::<(&crate::microbes::Cell, &Energy)>();
        let (mut count, mut deep) = (0, 0);
        for (cell, energy) in cells.iter(world) {
            count += 1;
            deep = deep.max(cell.generation);
            if cell.colony != 0 {
                let c = held.entry(cell.colony).or_default();
                *c = (c.0 + 1, c.1 + energy.current, c.2.max(cell.generation));
            }
        }
        held.retain(|_, c| c.0 > 1);
        // What the water holds, and what has fed animals so far.
        let (mut wet, mut food, mut air) = (0u32, 0.0, 0.0);
        let grid = world.resource::<WorldGrid>();
        for i in 0..grid.width * grid.height {
            let tile = grid.tile(i % grid.width, i / grid.width);
            if tile.kind.is_water() {
                wet += 1;
                food += f64::from(tile.nutrients);
                air += f64::from(tile.oxygen);
            }
        }
        println!(
            "water,{seed},{minute},{:.4},{:.3}",
            food / f64::from(wet),
            air / f64::from(wet)
        );
        if let Some(plankton) = &grid.plankton {
            // Light by depth, then what swimming animals have around them.
            let lights = world.resource::<LightGrid>();
            for y in (0..grid.height).step_by(10) {
                let rows = (0..grid.width).filter(|x| grid.tile(*x, y).kind.is_water());
                let of = |x: usize| -> [f32; 5] {
                    let bands = &lights.light(x, y).spectrum.bands;
                    let here = plankton.living[y * grid.width + x];
                    let food = grid.tile(x, y).nutrients;
                    [bands.iter().sum(), here[0], here[1], food, here[2]]
                };
                let all: Vec<_> = rows.map(of).collect();
                let mean = |k: usize| all.iter().map(|v| v[k]).sum::<f32>() / all.len() as f32;
                println!(
                    "depth,{seed},{minute},{y},{:.4?}",
                    [0, 1, 2, 3, 4].map(mean)
                );
            }
            let sum = |k: usize| plankton.living.iter().map(|v| f64::from(v[k])).sum::<f64>();
            let mut rich: Vec<f32> = (0..plankton.living.len())
                .filter(|i| grid.tile(i % grid.width, i / grid.width).kind.is_water())
                .map(|i| plankton.amount(i))
                .collect();
            rich.sort_by(f32::total_cmp);
            let at = |share: f32| rich[((rich.len() - 1) as f32 * share) as usize];
            println!(
                "plankton,{seed},{minute},{:.5},{:.5},{:.4},{:.4},{:.4},{:.4}",
                sum(crate::plankton::LIGHT) / f64::from(wet),
                sum(crate::plankton::GAS) / f64::from(wet),
                at(0.5),
                at(0.9),
                at(0.99),
                at(1.0)
            );
        }
        println!(
            "strain,{seed},{minute},{:.3?}",
            strain.map(|v| v / strain[0].max(1.0))
        );
        strain = [0.0; 5];
        let most = held.values().map(|c| c.0).max().unwrap_or(0);
        let rich = |least: f32| held.values().filter(|c| c.1 >= least).count();
        println!(
            "colony,{seed},{minute},{count},{deep},{},{most},{},{},{}",
            held.len(),
            rich(60.0),
            rich(100.0),
            rich(150.0)
        );
        println!(
            "minute,{seed},{minute},{},{},{},{},{}",
            roots.len(),
            roots.iter().collect::<BTreeSet<_>>().len(),
            world.resource::<AnalyticsData>().families.descendants,
            world.resource::<crate::state::SimStats>().deaths,
            world.resource::<crate::state::SimStats>().combat_deaths,
        );
    }
    // Who descends from whom, for `scripts/family_luck.py`.
    for (id, l) in &lives {
        println!(
            "given,{seed},{id},{},{},{:.1},{:.2},{}",
            l.root,
            l.generation,
            l.strength,
            l.born as f64 / 3600.0,
            l.children
        );
    }
    // The form of every animal that lived, and its young.
    for (id, l) in &lives {
        let Some(body) = l.genome.as_ref().map(|g| g.body_links()) else {
            continue;
        };
        println!(
            "form,{seed},{id},{},{},{},{},{:.2},{:.0},{},{}",
            l.root,
            l.generation,
            body.len(),
            body.iter().filter(|b| b.limb.is_some()).count(),
            l.born as f64 / 3600.0,
            l.age,
            l.children,
            u8::from(l.alive)
        );
        let genes = l.genome.as_ref().map_or_else(Vec::new, |g| g.to_bytes());
        let genes: String = genes.iter().map(|g| format!("{g:02x}")).collect();
        println!("genes,{seed},{id},{genes}");
    }
    println!("kin,seed,id,root,parent,born,seconds,alive");
    for (id, l) in &lives {
        println!(
            "kin,{seed},{id},{},{},{:.2},{:.2},{}",
            l.root,
            l.parent,
            l.born as f64 / 60.0,
            f64::from(l.samples) / 60.0,
            u8::from(l.alive)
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
    for (id, l) in &lives {
        let off = l.off / f64::from(l.samples.max(1));
        let (generation, liking) = (l.generation, l.liking);
        let (seconds, alive) = (l.samples / 60, u8::from(l.alive));
        println!("place,{seed},{id},{generation},{liking:.1},{off:.2},{seconds},{alive}");
    }
    // Animals that grew from cells: their fate, and how alike relatives are.
    let first: Vec<_> = lives.values().filter(|l| l.cell.is_some()).collect();
    for l in &first {
        let (cell, generation) = l.cell.unwrap();
        let (age, children, alive) = (l.age, l.children, u8::from(l.alive));
        println!("origin,{seed},{cell},{generation},{age:.1},{children},{alive}");
    }
    let mut apart = [(0usize, 0usize); 2];
    for (i, a) in first.iter().enumerate() {
        for b in &first[..i] {
            let (own, other) = (a.genome.as_ref().unwrap(), b.genome.as_ref().unwrap());
            let sum = &mut apart[usize::from(a.cell.unwrap().0 != b.cell.unwrap().0)];
            sum.0 += crate::genome::SpeciesId::genome_distance(own, other);
            sum.1 += 1;
        }
    }
    println!("apart,{seed},{apart:?}");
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
            let genome = l.genome.as_ref().filter(|_| swim)?;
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
    println!("air,{seed},{:?}", breaths.map(|n| n / 60));
    for (name, (n, air, heat)) in &regions {
        println!("region,{seed},{name},{},{:.3}", n / 60, air / *n as f64);
        println!(
            "heat,{seed},{name},{},{:.3?}",
            n / 60,
            heat.map(|v| v / *n as f64)
        );
    }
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
    println!("rest,seed,looks,still,ticks,fast");
    let [looks, still, ticks_all, fast] = rest;
    println!("rest,{seed},{looks},{still},{ticks_all},{fast}");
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

/// How many animals drift with a straight body, how old they are, and whether
/// their muscles are asked to pull. SEED and MINUTES as above.
#[test]
#[ignore = "measurement"]
fn drifters() {
    use crate::creature_ai::motor;
    let number =
        |name: &str, other: u64| std::env::var(name).map_or(other, |v| v.parse::<u64>().unwrap());
    let (seed, minutes) = (number("SEED", 42), number("MINUTES", 15));
    let mut app = crate::testing::generated_ocean(seed);
    println!(
        "seed,minute,animals,straight,level,slack,straight_founders,founders,straight_pull,bent_pull,straight_age,bent_age,straight_speed,bent_speed,blocked"
    );
    for minute in 1..=minutes {
        (0..3600).for_each(|_| app.update());
        let world = app.world_mut();
        let sim = world.resource::<Settings>().simulation.clone();
        let mut all = world.query_filtered::<(
            &crate::jointed::JointedBody,
            &crate::creature_ai::NeuralOutputs,
            &Lineage,
            &Age,
            &Velocity,
            &Position,
        ), With<Creature>>();
        let grid = world.resource::<WorldGrid>();
        // Straight or not: number, pull, age, speed.
        let mut sums = [[0.0f32; 4]; 2];
        let (mut level, mut slack, mut founders, mut first, mut blocked) = (0, 0, 0, 0, 0);
        for (body, out, line, age, vel, pos) in all.iter(world) {
            let joints = body.joints();
            let span = joints[joints.len() - 1] - joints[0];
            let long: f32 = joints.windows(2).map(|p| p[0].distance(p[1])).sum();
            let straight = span.length() > 0.998 * long;
            let pull = (out.values[motor::LEFT]
                .max(out.values[motor::RIGHT])
                .clamp(-1.0, 1.0)
                + 1.0)
                * 0.5;
            slack += usize::from(pull < 0.05);
            founders += usize::from(line.parent == 0);
            if straight {
                first += usize::from(line.parent == 0);
                level += usize::from(span.y.abs() < 0.05 * long);
                let near = |d| grid.is_blocked_at(pos.0 + d, sim.world_width, sim.world_height);
                blocked += usize::from(
                    [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
                        .iter()
                        .any(|d| near(*d * long * 0.6)),
                );
            }
            let sum = &mut sums[usize::from(!straight)];
            for (s, v) in sum.iter_mut().zip([1.0, pull, age.0, vel.0.length()]) {
                *s += v;
            }
        }
        let [s, b] = sums.map(|s| {
            [
                s[0],
                s[1] / s[0].max(1.0),
                s[2] / s[0].max(1.0),
                s[3] / s[0].max(1.0),
            ]
        });
        println!(
            "{seed},{minute},{},{},{level},{slack},{first},{founders},{:.2},{:.2},{:.0},{:.0},{:.2},{:.2},{blocked}",
            s[0] + b[0],
            s[0],
            s[1],
            b[1],
            s[2],
            b[2],
            s[3],
            b[3]
        );
    }
}
