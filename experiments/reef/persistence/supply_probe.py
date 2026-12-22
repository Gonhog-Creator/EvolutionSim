"""Insert counters in a clean disposable d4b24b0 archive. Run from its parent."""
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


after("pub struct FamilyAudit {", "    cap_ticks: u64,")
after("if pop >= settings.simulation.population_cap {", """
        if let Some(a) = audit.as_mut() { a.cap_ticks += 1; }""")
after("pub struct MicrobeLocal {", """
    cells: BTreeMap<(usize,usize,bool),[u64;10]>,
    flow: [u64;6],""")
after("let MicrobeLocal {", "        cells, flow,")
after("biome_counts.clear();", """
    let mut fine = [[false;10];10];
    let mut coarse = [[false;5];5];""")
after("*biome_counts.entry(biome).or_insert(0) += 1;", """
        fine[ty/12][tx/12] = true;
        coarse[ty/24][tx/24] = true;""")
after("let mut evolve_positions: Vec<(Entity, Vec2, MicrobeType, u32, u32, f32)> = Vec::new();", """
    flow[0] += 1;
    let mut blocked = false;
    let mut eligible = false;""")
after("let total_creatures = biome_counts.values().sum::<usize>();", """
        let c = cells.entry((tx/12,ty/12,matches!(microbe_type,MicrobeType::Nutrient))).or_default();
        c[0] += 1;
        if energy.current >= MICROBE_MAX_ENERGY * 0.5 {
            c[1] += 1;
            if biome_pop >= EVOLUTION_POP_THRESHOLD {
                blocked = true;
                c[2] += 1;
                if total_creatures < settings.simulation.population_cap {
                    c[3] += 1;
                    c[4] += u64::from(!fine[ty/12][tx/12]);
                    c[5] += u64::from(!coarse[ty/24][tx/24]);
                    c[6] += u64::from(grid.tile(tx,ty).nutrients >= 0.5);
                }
            } else {
                eligible = true;
                c[7] += 1;
                c[8] += u64::from(!fine[ty/12][tx/12]);
            }
        }""")

s = s.replace("evolve_positions.push((", "c[9] += 1;\n            evolve_positions.push((")
after("if grid.is_blocked_at(pos, world_width, world_height) {", "            flow[1] += 1;")
after("founder_fallback_position(&grid, pos, half, world_width, world_height)\n        else {", "            flow[2] += 1;")
after("commands.entity(microbe_entity).try_despawn();", "        flow[3] += 1;")
after("// Respawn microbes when population is low.", """
    flow[4] += u64::from(blocked);
    flow[5] += u64::from(eligible);
    if flow[0] % 3600 == 0 {
        println!("flow,{},{},{},{},{},{}",flow[0]/3600,flow[1],flow[2],flow[3],flow[4],flow[5]);
        for ((x,y,n),v) in cells.iter() {
            println!("cell,{},{x},{y},{n},{},{},{},{},{},{},{},{},{},{}",flow[0]/3600,v[0],v[1],v[2],v[3],v[4],v[5],v[6],v[7],v[8],v[9]);
        }
        cells.clear();
    }""")
after("for seed in seeds {", '            println!("supply_seed,{seed}");')
after("            let audit = app.world().resource::<FamilyAudit>();", '            println!("cap,{}",audit.cap_ticks);')
p.write_bytes(s.encode())
