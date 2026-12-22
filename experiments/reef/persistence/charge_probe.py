"""Apply only to a disposable extracted trial."""
from pathlib import Path
p = Path("trial/src/sim.rs")
s = p.read_text(encoding="utf8")
for anchor, addition in [
    ("for seed in seeds {", 'println!("charge_seed,{seed}");'),
    ("state.charge_target = Some(target);", """
            let distance = pos.0.distance(victim_query.get(target).unwrap().3.0);
            println!("charge_start,{},{distance}", entity.to_bits());"""),
    ("energy.current -= ATTACK_COST;", 'println!("charge_paid,{},{}", entity.to_bits(), ATTACK_COST);'),
    ("victim_health.current -= body;", 'println!("charge_hit,{}", entity.to_bits());'),
]:
    if s.count(anchor) != 1:
        raise ValueError(anchor)
    s = s.replace(anchor, anchor + "\n" + addition)
p.write_bytes(s.encode())
