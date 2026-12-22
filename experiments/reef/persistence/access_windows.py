"""Run alongside gate_windows.py with gate_windows.csv, ten and access logs."""
import csv
from collections import defaultdict
from pathlib import Path
import sys

from gate_windows import read, reference, FIELDS

ACCESS = "stocked masked emergency eligible ate neutral drag maintenance signal idle_neutral".split()


def measure(folder, mode, flag, baseline):
    lines = read(folder / f"access_{flag}.log")
    assert reference(lines) == reference(read(folder / f"ten_{flag}.log"))
    samples = defaultdict(list)
    pending = None
    for line in lines:
        if line.startswith("probe_seed,"):
            seed = line.split(",")[1]
        elif line.startswith(("access,", "gate,")):
            tag, tick, root, entity, *values = line.split(",")
            if not 3600 <= int(tick) <= 25200:
                continue
            key = (mode, seed, root, entity)
            if tag == "access":
                assert pending is None
                pending = key, tick, dict(zip(ACCESS, map(float, values), strict=True))
            else:
                assert pending[:2] == (key, tick)
                samples[key].append((int(tick), pending[2] | dict(zip(FIELDS, map(float, values), strict=True))))
                pending = None
    assert pending is None
    for key, series in sorted(samples.items()):
        if len(series) < 2:
            continue
        r = baseline.pop(key)
        (start, a), (end, b) = series[0], series[-1]
        assert (start, end) == (60*int(r["start"]), 60*int(r["end"]))
        assert end-start == 60*(len(series)-1) == float(r["checks"])
        d = {k: b[k]-a[k] for k in ACCESS}
        for k in FIELDS[3:]:
            assert abs(b[k]-a[k]-float(r[k])) < 1e-6
        assert 0 <= d["ate"] <= d["eligible"] <= d["stocked"] <= end-start
        assert 0 <= d["emergency"] <= d["eligible"]
        d["idle"] = d["eligible"]-d["ate"]
        d["locked"] = d["stocked"]-d["masked"]-d["eligible"]
        assert d["locked"] >= 0
        d["other_cost"] = float(r["expense"])-d["drag"]-d["maintenance"]-d["signal"]
        assert d["other_cost"] >= -0.001, (key, d)
        yield {k: r[k] for k in ("mode", "seed", "root", "entity", "cohort", "checks", "credit", "tile", "expense", "near")} | d


def report(rows):
    for mode in ("closed", "open"):
        data = [r for r in rows if r["mode"] == mode]
        for label in ("minute8", "alive", "42/34", "42/15", "2026/62"):
            group = [r for r in data if label in (r["cohort"], r["seed"]+"/"+r["root"])]
            totals = {k: sum(float(r[k]) for r in group) for k in list(rows[0])[5:]}
            roots = defaultdict(lambda: defaultdict(float))
            for r in group:
                for k in totals:
                    roots[r["seed"], r["root"]][k] += float(r[k])
            print("roots", len(roots), "signal largest",
                  sum(d["signal"] > max(d["maintenance"], d["drag"], d["other_cost"])
                      for d in roots.values()),
                  "idle majority", sum(d["idle"] > d["ate"] for d in roots.values()),
                  "stock below half", sum(d["stocked"] < d["checks"] / 2 for d in roots.values()))
            print(mode, label, " ".join(f"{k}={v:.2f}" for k,v in totals.items()))


def main(folder):
    with (folder / "gate_windows.csv").open() as f:
        baseline = {tuple(r[k] for k in ("mode", "seed", "root", "entity")): r for r in csv.DictReader(f)}
    rows = [r for mode, flag in [("closed", 1), ("open", 0)] for r in measure(folder, mode, flag, baseline)]
    assert not baseline
    report(rows)
    with (folder / "access_windows.csv").open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow({k: round(v, 6) if isinstance(v, float) else v for k,v in row.items()})


if __name__ == "__main__":
    main(Path(sys.argv[1]))
