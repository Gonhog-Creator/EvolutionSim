"""Apply after gate_probe.py in the disposable archive only."""
from pathlib import Path

p = Path("trial/src/sim.rs")
q = p.with_name("creature_ai.rs")
s, a = (x.read_text(encoding="utf8") for x in (p, q))


def edit(text, old, new):
    if text.count(old) != 1:
        raise ValueError(old)
    return text.replace(old, new)


s = edit(s, "gate_totals: BTreeMap<u64, [f64; 9]>", "pub gate_totals: BTreeMap<u64, [f64; 21]>")
s = edit(s, "let nutrient_type = FoodType::Nutrient;", """let nutrient_type = FoodType::Nutrient;
            if let Some(r) = record.as_mut() {
                let t = r.gate_totals.entry(creature_entity.to_bits()).or_default();
                t[9] += 1.0;
                if phenotype.0.food_mask & nutrient_type.mask() == 0 {
                    if !critical_hunger { t[10] += 1.0; }
                    else { t[11] += 1.0; }
                }
            }""")
s = edit(s, "sources |= 4;", """sources |= 4;
                    if let Some(r) = record.as_mut() {
                        let t = r.gate_totals.entry(creature_entity.to_bits()).or_default();
                        t[12] += 1.0;
                        t[13] += f64::from(attempting as u8);
                        if attempting {
                            t[14] += f64::from((NUTRIENT_DRAIN * dt * phenotype.0.metabolism).min(tile.nutrients) * TILE_FORAGE_RATE);
                        }
                        if !attempting {
                            t[20] += f64::from((NUTRIENT_DRAIN * dt * phenotype.0.metabolism).min(tile.nutrients) * TILE_FORAGE_RATE);
                        }
                    }""")
s = edit(s, "mut costs: ResMut<ReefCosts>,", "mut costs: ResMut<ReefCosts>, mut audit: ResMut<FamilyAudit>,")
s = edit(s, "sums[line.root as usize] += f64::from(energy.current);", """sums[line.root as usize] += f64::from(energy.current);
                let t = audit.families.get_mut(&line.root).unwrap().gate_totals.entry(entity.to_bits()).or_default();
                let now = f64::from(energy.current);
                if PHASE == 1 { t[15] += t[18] - now; }
                if PHASE == 2 { t[16] += t[18] - now; }
                t[18] = now;""")
s = edit(s, 'println!("gate,{tick}', '''println!("access,{tick},{},{id},{},{},{},{},{},{},{},{},{},{}", line.root,t[9],t[10],t[11],t[12],t[13],t[14],t[15],t[16],t[17],t[20]);
                        println!("gate,{tick}''')
a = edit(a, "pub fn signal_emission_system(", "pub fn signal_emission_system(mut audit: Option<ResMut<crate::sim::FamilyAudit>>,")
a = edit(a, "&Position, &NeuralActions, &mut Energy)", "Entity, &crate::lineage::Lineage, &Position, &NeuralActions, &mut Energy)")
a = edit(a, "(pos, actions, mut energy)", "(id, line, pos, actions, mut energy)")
a = edit(a, "energy.current -= SIGNAL_ENERGY_COST;", """energy.current -= SIGNAL_ENERGY_COST;
        if let Some(r) = audit.as_mut().and_then(|a| a.families.get_mut(&line.root)) {
            r.gate_totals.entry(id.to_bits()).or_default()[17] += f64::from(SIGNAL_ENERGY_COST);
        }""")
p.write_bytes(s.encode())
q.write_bytes(a.encode())
