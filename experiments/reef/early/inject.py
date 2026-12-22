from pathlib import Path
import zipfile

with zipfile.ZipFile("source.zip") as archive:
    src = archive.read("src/sim.rs").decode().replace("\r\n", "\n")
p = Path("trial/src/sim.rs")
if p.read_text(encoding="utf8") != src:
    raise ValueError("Use a fresh extraction of source.zip")
marker = "                    times.push(now.elapsed().as_micros());\n"
observer = Path("early_observer.rs").read_text()
for anchor, addition in [
    (marker, observer),
    ("pub struct FamilyAuditRecord {", "\n    pub charged: f64,\n    pub promised: f64,"),
    ("            energy.current -= cost;\n\n            // Try sexual reproduction", None),
]:
    if src.count(anchor) != 1:
        raise ValueError(anchor)
    if addition is None:
        addition = anchor.replace("// Try sexual reproduction", """if let Some(rec) = audit.as_mut().and_then(|a| a.families.get_mut(&line.root)) {
                rec.charged += f64::from(cost);
                rec.promised += f64::from(endowment);
            }
            // Try sexual reproduction""")
        src = src.replace(anchor, addition)
    else:
        src = src.replace(anchor, anchor + addition)
p.write_bytes(src.encode())
