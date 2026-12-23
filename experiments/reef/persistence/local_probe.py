"""Apply only to a disposable d4b24b0 trial archive."""
from pathlib import Path
import hashlib
p = Path("trial/src/sim.rs")
s = p.read_text(encoding="utf8")
if hashlib.sha256(s.encode()).hexdigest() != "ddd52256cd21ce8a6e8f01525affdf92e570158f898c3e860317e28f70cb5717":
    raise ValueError("Expected unmodified d4b24b0")


def after(anchor, code):
    global s
    if s.count(anchor) != 1:
        raise ValueError(anchor)
    s = s.replace(anchor, anchor + "\n" + code)


after("pub struct MicrobeLocal {", "    tick: usize,")
after("let MicrobeLocal {", "        tick,")
after("biome_counts.clear();", """
    *tick += 1;
    let pulse = *tick % 3600 == 1800 && env.closed.is_none()
        && std::env::var("REEF_LOCAL").as_deref() == Ok("1");
    let mut candidates = Vec::new();
    let radius_sq = 150.0f32.powi(2);
    let clear = |p: Vec2| creature_query.iter().all(|(a,_)| a.0.distance_squared(p) > radius_sq);""")
after("let biome_pop = biome_counts.get(&tile_biome).copied().unwrap_or(0);", """
        if pulse && biome_pop >= EVOLUTION_POP_THRESHOLD && energy.current >= MICROBE_MAX_ENERGY * 0.5 {
            let (x,y) = grid.world_to_tile(pos.0, world_width, world_height);
            if grid.tile(x,y).biome == tile_biome && grid.tile(x,y).nutrients >= 0.5 && clear(pos.0) {
                candidates.push((entity,pos.0,*microbe_type,energy.current));
            }
        }""")
after("// Spawn clones at collected positions.", """
    let mut extra = None;
    let mut occupied = Vec::new();
    let pop = biome_counts.values().sum::<usize>();
    if pulse && pop + evolve_positions.len() < settings.simulation.population_cap {
        candidates.sort_by_key(|(e,_,_,_)| e.to_bits());
        if let Some(&(e,p,kind,charge)) = candidates.get((*tick/3600) % candidates.len().max(1)) {
            let mut plants = 0u32;
            let mut animals = 0u32;
            env.spatial.query_nearby_to_vec(p, 150.0, nearby_buf);
            for &other in nearby_buf.iter() {
                if creature_query.contains(other) { animals += 1; }
                else if let Ok((_, bud)) = food_bud_query.get(other)
                    && counts_as_founder_plant_stock(bud) { plants += 1; }
            }
            extra = Some(e);
            evolve_positions.push((e,p,kind,animals,plants,charge));
        }
    }""")
after("// The source microbe is consumed as the founding charge and its stored", """
        let local_addition = Some(microbe_entity) == extra;
        if local_addition {
            let (x,y) = grid.world_to_tile(spawn_pos, world_width, world_height);
            if pop + occupied.len() >= settings.simulation.population_cap
                || !clear(spawn_pos) || grid.tile(x,y).nutrients < 0.5
                || occupied.iter().any(|q: &Vec2| q.distance_squared(spawn_pos) <= radius_sq) {
                continue;
            }
            assert!(microbe_charge >= 30.0);
        }
        if pulse { occupied.push(spawn_pos); }
""")
after("analytics.journal.founder(lineage, microbe_type, biome);", """
                if local_addition { println!("local_add,{},{},{}", *tick, lineage.root, pop + occupied.len()); }""")
after("for seed in seeds {", '            println!("local_seed,{seed}");')
after("let mut roots = std::collections::BTreeSet::new();", """
                let mut present = BTreeMap::<u64,usize>::new();
                let mut regions = std::collections::BTreeSet::new();
                let settings = &world.resource::<Settings>().simulation;
                let (w,h) = (settings.world_width,settings.world_height);
                let mut q = world.query_filtered::<(&crate::lineage::Lineage,&Position), With<Creature>>();
                for (family,pos) in q.iter(world) {
                    let (x,y) = world.resource::<WorldGrid>().world_to_tile(pos.0,w,h);
                    regions.insert((x/12,y/12));
                    *present.entry(family.root).or_default() += 1;
                }
                println!("regions,{seed},{minute},{}",regions.len());
                for (root,count) in present { println!("present,{seed},{minute},{root},{count}"); }""")
after("pub struct FamilyAudit {", "    cap_ticks: u64,")
after("if pop >= settings.simulation.population_cap {", "        if let Some(a) = audit.as_mut() { a.cap_ticks += 1; }")
after("            let audit = app.world().resource::<FamilyAudit>();", '            println!("cap,{}",audit.cap_ticks);')
p.write_bytes(s.encode())
