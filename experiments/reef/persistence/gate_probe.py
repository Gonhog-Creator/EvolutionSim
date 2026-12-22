"""Instrument only an extracted 44873b0 archive in ./trial."""
from pathlib import Path
from hashlib import sha256

path = Path("trial/src/sim.rs")
s = path.read_text(encoding="utf8")
expected = "61429780ede912d79a67dc86440b8a32628a7b2c013fe2057cd3ef158baa057e"
ai = path.with_name("creature_ai.rs").read_text(encoding="utf8")
if sha256(s.encode()).hexdigest() != expected or "neural_attack_skips_distant" not in ai:
    raise ValueError("Expected clean 44873b0 archive")


def after(anchor, code):
    global s
    if s.count(anchor) != 1:
        raise ValueError(anchor)
    s = s.replace(anchor, anchor + "\n" + code)


after("pub struct FamilyAudit {", "    gate_probe: usize,")
after("pub struct FamilyAuditRecord {", "    gate_totals: BTreeMap<u64, [f64; 9]>,")
after("rec.energy_credited += credited;", """
            let totals = rec.gate_totals.entry(creature_entity.to_bits()).or_default();
            for (slot, value) in totals.iter_mut().zip([credited, gained_tile, gained_microbe, gained_plant, gained_meat]) {
                *slot += f64::from(value);
            }""")
after("let now = Instant::now();\n                    app.update();", """
                    // The following update sees the next tick number minus one.
                    app.world_mut().resource_mut::<FamilyAudit>().gate_probe += 1;""")
after("let cost = endowment * (1.0 + REPRO_OVERHEAD);", """
            if let Some(a) = audit.as_mut() {
                let tick = a.gate_probe + 1;
                if let Some(r) = a.families.get_mut(&line.root) {
                    let id = entity.to_bits();
                    let t = r.gate_totals.entry(id).or_default();
                    t[6] += 1.0;
                    t[7] += f64::from((energy.current >= 0.9 * cost) as u8);
                    t[8] += f64::from((energy.current >= cost) as u8);
                    if tick % 60 == 0 {
                        println!("gate,{tick},{},{id},{},{},{},{},{},{},{},{},{},{},{},{}",
                            line.root, energy.current, energy.max, cost,
                            t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8]);
                    }
                }
            }""")
after("            energy.current -= cost;\n", """
            if let Some(r) = audit.as_mut().and_then(|a| a.families.get_mut(&line.root)) {
                r.gate_totals.entry(entity.to_bits()).or_default()[5] += f64::from(cost);
            }""")
after("for seed in seeds {", '            println!("probe_seed,{seed}");')
path.write_bytes(s.encode())
