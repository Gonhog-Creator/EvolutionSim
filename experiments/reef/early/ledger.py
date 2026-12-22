"""Run after inject.py on a disposable archive only."""
from pathlib import Path

sim = Path("trial/src/sim.rs")
ai = sim.with_name("creature_ai.rs")
s, a = (p.read_text(encoding="utf8") for p in (sim, ai))


def swap(text, old, new):
    if text.count(old) != 1:
        raise ValueError(old)
    return text.replace(old, new)


line = "&crate::lineage::Lineage"
for name in ["signal_emission", "neural_attack", "health_regen", "attack"]:
    anchor = f"pub fn {name}_system("
    param = anchor + "\n    mut ledger: Option<ResMut<crate::sim::FamilyAudit>>,"
    if name in ("signal_emission", "neural_attack"):
        a = swap(a, anchor, param)
    else:
        s = swap(s, anchor, param)

a = swap(a, "&Position, &NeuralActions, &mut Energy)", "&Position, &NeuralActions, &mut Energy, " + line + ")")
a = swap(a, "(pos, actions, mut energy)", "(pos, actions, mut energy, line)")
a = swap(a, "attacker_energy: Query<&mut Energy,", f"attacker_energy: Query<(&mut Energy, {line}),")
a = swap(a, "Ok(mut energy) = attacker_energy", "Ok((mut energy, line)) = attacker_energy")
s = swap(s, "&mut Health, &mut Energy, &CreaturePhenotype)", "&mut Health, &mut Energy, &CreaturePhenotype, " + line + ")")
s = swap(s, "(mut health, mut energy, phenotype)", "(mut health, mut energy, phenotype, line)")
s = swap(s, "&mut AttackState,", "&mut AttackState, " + line + ",")
s = swap(s, "mut state, _, _) in attacker_query", "mut state, _, _, _) in attacker_query")
s = swap(s, "mut state, species_id, attacker_juv)", "mut state, line, species_id, attacker_juv)")
fields = ["signal", "neural", "regen", "strike", "removed", "corpse"]
for field, cost in zip(fields[:4], ["SIGNAL_ENERGY_COST", "NEURAL_ATTACK_COST", "regen * 0.5", "ATTACK_COST"]):
    anchor = f"energy.current -= {cost};"
    code = anchor + """
        if let Some(rec) = ledger.as_mut().and_then(|a| a.families.get_mut(&line.root)) {
            rec.FIELD += f64::from(COST);
        }""".replace("FIELD", field).replace("COST", cost)
    if field in fields[:2]:
        a = swap(a, anchor, code)
    else:
        s = swap(s, anchor, code)
anchor = "commands.entity(entity).remove::<Creature>().insert(Corpse {"
s = swap(s, anchor, """if let Some(rec) = audit.as_mut().and_then(|a| a.families.get_mut(&line.root)) {
                rec.removed += f64::from(energy.current);
                rec.corpse += f64::from(meat_energy);
            }
            """ + anchor)
s = swap(s, "pub charged: f64,", "pub charged: f64," + "".join(f"\n    pub {k}: f64," for k in fields))
s = swap(s, "assert!(reserve.is_finite());", 'println!("ledger,{seed},{root}' + ',{}'*6 + '", ' + ', '.join('rec.'+k for k in fields) + ');\n            assert!(reserve.is_finite());')
sim.write_bytes(s.encode())
ai.write_bytes(a.encode())
