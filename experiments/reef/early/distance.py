"""Observe actual neural hit distances after ledger.py, without filtering hits."""
from pathlib import Path

p = Path("trial/src/creature_ai.rs")
s = p.read_text(encoding="utf8")
for old, new in [
    ("mut victim_query: Query<(&mut Health, &JuvenileState),", "mut victim_query: Query<(&mut Health, &JuvenileState, &Position),"),
    ("let Ok((mut victim_health, victim_juv))", "let Ok((mut victim_health, victim_juv, target_pos))"),
    ("victim_health.current -= body;", """victim_health.current -= body;
            if let Some(rec) = ledger.as_mut().and_then(|a| a.families.get_mut(&line.root)) {
                if pos.0.distance_squared(target_pos.0) > NEURAL_ATTACK_RANGE.powi(2) {
                    rec.far_hits += 1;
                }
            }"""),
]:
    if s.count(old) != 1:
        raise ValueError(old)
    s = s.replace(old, new)
p.write_bytes(s.encode())
p = Path("trial/src/sim.rs")
s = p.read_text(encoding="utf8")
s = s.replace("pub neural: f64,", "pub neural: f64, pub far_hits: u64,")
s = s.replace('println!("ledger,', 'println!("far,{seed},{root},{}", rec.far_hits); println!("ledger,')
p.write_bytes(s.encode())
