"""Apply after the local and interval probes to an isolated archive."""
from pathlib import Path

p = Path("trial/src/sim.rs")
s = p.read_text(encoding="utf8")


def swap(old, new):
    global s
    if s.count(old) != 1:
        raise ValueError(old)
    s = s.replace(old, new)


swap("    tick: usize,", "    tick: usize,\n    last_regular: Option<usize>,")
swap("let MicrobeLocal {\n        tick,", "let MicrobeLocal {\n        tick, last_regular,")
swap("struct PulseTrial { seed: u64, seconds: usize }",
     "struct PulseTrial { seed: u64, seconds: usize, gap: bool }")
swap("PulseTrial { seed, seconds }", 'PulseTrial { seed, seconds, gap: std::env::var("REEF_GAP").as_deref() == Ok("1") }')
swap("    let mut candidates = Vec::new();\n    let radius_sq", """
    let recent = last_regular.is_some_and(|prev| *tick - prev <= 3600);
    let gap = env.trial.as_ref().is_some_and(|t| t.gap);
    if pulse { println!("pulse_check,{},{}", *tick, recent); }
    let pulse = pulse && !(gap && recent);
    let mut candidates = Vec::new();
    let radius_sq""")
swap("        if local_addition {\n            let (x,y)", """        if local_addition {
            if gap && *last_regular == Some(*tick) { continue; }
            let (x,y)""")
swap("analytics.journal.founder(lineage, microbe_type, biome);", """analytics.journal.founder(lineage, microbe_type, biome);
                if !local_addition {
                    *last_regular = Some(*tick);
                    println!("regular_add,{},{}", *tick, lineage.root);
                }""")
swap("regions.insert((x/12,y/12));", """regions.insert((x/12,y/12));
                    println!("territory,{seed},{minute},{},{},{}", x/12,y/12,family.root);""")
p.write_bytes(s.encode())
