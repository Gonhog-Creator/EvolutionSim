"""Reconcile living reserves against archived family data and compare trace hashes."""
import csv
from itertools import product
from pathlib import Path

costs = "signal neural regen strike removed corpse".split()
base = {(r["mode"], r["seed"], r["root"]): r for r in
        csv.DictReader(Path("reserves.csv").read_text().splitlines())}
assert len(base) == 768
output = []


def read(path):
    raw = Path(path).read_bytes()
    return raw.decode("utf16" if raw.startswith(b"\xff\xfe") else "utf8").splitlines()


for mode, flag in [("closed", 1), ("open", 0)]:
    lines = read(f"ledger_{flag}.log")
    assert any("1 passed" in line for line in lines)
    traces = [s for s in lines if s.startswith("trace,")]
    assert len(traces) >= 21600
    assert traces == [s for s in read(f"early_{flag}.log") if s.startswith("trace,")]
    far = {}
    for line in lines:
        if line.startswith("far,"):
            _, seed, root, hits = line.split(",")
            key = mode, seed, root
            assert key not in far
            far[key] = int(hits)
    assert len(far) == 384
    rows = {}
    for line in lines:
        if not line.startswith("ledger,"):
            continue
        _, seed, root, *values = line.split(",")
        key = mode, seed, root
        assert key not in rows
        b = base[key]
        r = dict(zip(costs, map(float, values), strict=True))
        residual = sum(float(b[k]) for k in ["founder_energy", "credited", "endowed"])
        residual -= sum(float(b[k]) for k in ["charged", "maintenance", "drag", "reserves"])
        r["error"] = residual - sum(r[k] for k in costs[:-1])
        r["far_hits"] = far[key]
        assert 0 <= far[key] * 5 <= r["neural"]
        r.update(mode=mode, seed=seed, root=root)
        rows[key] = r
    assert len(rows) == 384
    output.extend(rows[k] for k in sorted(rows))
    for seed in sorted({key[1] for key in rows}):
        subset = [r for r in rows.values() if r["seed"] == seed]
        print(seed, sum(r["far_hits"] for r in subset), sum(r["neural"] for r in subset)/5)
    print("total far", sum(far.values()))
    print(mode, rows[mode, "42", "1"])
    print("max error", max(abs(r["error"]) for r in rows.values()))
    print({k: round(sum(r[k] for r in rows.values()), 3) for k in costs})
    for width in [5, 10, 20]:
        pairs = [(a, b) for a, b in product(rows, repeat=2)
                 if int(base[a]["living60"]) and not int(base[b]["living60"])
                 and a[1] == b[1] and base[a]["births"] == base[b]["births"]
                 and float(base[a]["founder_energy"]) // width == float(base[b]["founder_energy"]) // width]
        print(width, len(pairs))
        for k in ["signal", "neural", "strike"]:
            def rate(x):
                return rows[x][k] / int(base[x]["ticks"])
            print(k, sum(rate(a)<rate(b) for a,b in pairs), "ties", sum(rate(a)==rate(b) for a,b in pairs))
assert max(abs(r["error"]) for r in output) < 0.001
with open("ledger.csv", "w", newline="") as f:
    writer = csv.DictWriter(f, fieldnames=output[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(output)
