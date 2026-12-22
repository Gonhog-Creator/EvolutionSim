"""Run in the experiment directory after both release trials."""
import csv
from pathlib import Path
from itertools import product

base = {(r["mode"], r["seed"], r["root"]): r for r in
        csv.DictReader(Path("trial/experiments/reef/eco10c_motion.csv").read_text().splitlines())}
assert len(base) == 768
all_rows = []
for mode, flag in [("closed", 1), ("open", 0)]:
    raw = Path(f"early_{flag}.log").read_bytes()
    lines = raw.decode("utf16" if raw.startswith(b"\xff\xfe") else "utf8").splitlines()
    assert any("1 passed" in line for line in lines)
    rows, final = {}, {}
    for line in lines:
        if line.startswith("early,seed"):
            fields = line.split(",")[1:]
        elif line.startswith(("early,", "family,")) and not line.startswith("family,seed"):
            tag, seed, root, *values = line.split(",")
            key = mode, seed, root
            if key not in base:
                continue
            if tag == "family":
                assert key not in final
                final[key] = int(values[0])
            else:
                assert key not in rows
                rows[key] = dict(zip(fields, [seed, root, *values], strict=True))
    assert len(rows) == len(final) == 384
    for key, r in sorted(rows.items()):
        b = base[key]
        assert final[key] == int(b["living"])
        assert int(r["ticks"]) == int(b["early_ticks"])
        assert abs(float(r["drag"]) - float(b["early_drag"])) < 1e-7, (key, r["drag"], b["early_drag"])
        r.update(mode=mode, living60=final[key])
        all_rows.append(r)
    clipped = [r for r in rows.values() if float(r["promised"]) - float(r["endowed"]) > 0.0001]
    print(mode, "funding gaps > 0.0001", len(clipped))
    print("largest gap", max(float(r["promised"]) - float(r["endowed"]) for r in rows.values()))
    for width in [5, 10, 20]:
        pairs = [(a, b) for a, b in product(rows.values(), repeat=2)
                 if a["living60"] and not b["living60"] and
                 a["seed"] == b["seed"] and a["births"] == b["births"] and
                 float(a["founder_energy"]) // width == float(b["founder_energy"]) // width]
        print(mode, width, len(pairs), "unmatched", 384-len({id(r) for p in pairs for r in p}))
        for label, score in [
            ("higher absolute reserves", lambda r: float(r["reserves"])),
            ("more credited", lambda r: float(r["credited"])),
            ("lower drag", lambda r: -float(r["drag"])/int(r["ticks"])),
            ("higher reserve fraction", lambda r: float(r["reserves"])/float(r["founder_energy"])),
            ("lower maternal charge", lambda r: -float(r["charged"]))]:
            print(label, sum((score(a)>score(b)) + .5*(score(a)==score(b)) for a,b in pairs))
with open("reserves.csv","w", newline="") as f:
    writer = csv.DictWriter(f, fieldnames=all_rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(all_rows)
