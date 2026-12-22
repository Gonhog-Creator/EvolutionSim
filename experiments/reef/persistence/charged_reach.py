"""Audit paired ten-minute charged-attack logs. See docs/ecology.md."""
from pathlib import Path
import csv
import sys
from collections import Counter
from gate_windows import read, reference
from persistence import table, SEEDS


def analyze(folder, version, mode, flag):
    lines = read(folder / f"{version}_charge_{flag}.log")
    summary = reference(lines)
    if version == "before":
        assert summary == reference(read(folder / f"ten_{flag}.log"))
    events = {}
    pending = {}
    for line in lines:
        if line.startswith("charge_seed,"):
            seed = int(line.split(",")[1])
            assert seed not in events
            events[seed] = counts = Counter()
            pending = {}
        elif line.startswith("charge_start,"):
            _, entity, distance = line.split(",")
            assert entity not in pending
            pending[entity] = float(distance) > 20
            counts["starts"] += 1
            counts["far"] += pending[entity]
        elif line.startswith("charge_paid,"):
            _, entity, cost = line.split(",")
            far = pending.pop(entity)
            counts["debits"] += 1
            counts["paid"] += float(cost)
            counts["far_paid"] += far * float(cost)
        elif line.startswith("charge_hit,"):
            assert entity == line.split(",")[1]
            counts["hits"] += 1
            counts["far_hits"] += far
    assert tuple(events) == SEEDS
    families = table(lines, "family")
    minutes = table(lines, "reef")
    assert len(minutes) == 60
    for seed, c in events.items():
        assert version == "before" or not c["far"]
        assert c["hits"] <= c["debits"] <= c["starts"]
        fam = [r for r in families if int(r["seed"]) == seed]
        end = [r for r in minutes if int(r["seed"]) == seed and r["minute"] == "10"]
        assert len(fam) == 64 and len(end) == 1
        row = dict(version=version, mode=mode, seed=seed)
        for key in "starts far debits paid far_paid hits far_hits".split():
            row[key] = c[key]
        row["misses"] = c["debits"] - c["hits"]
        for k in "animals original_roots new_founders starved combat offspring".split():
            row[k] = int(end[0][k])
        points = [r for r in minutes if int(r["seed"]) == seed]
        assert len(points) == 10
        row["cap_samples"] = sum(int(r["animals"]) >= 300 for r in points)
        row["roots_1"] = int(points[0]["original_roots"])
        row["roots_7"] = int(points[6]["original_roots"])
        row["deepest"] = int(end[0]["deepest"])
        row["largest_initial"] = max(int(r["living"]) for r in fam)
        row["initial_ticks"] = sum(int(r["animal_ticks"]) for r in table(lines,"budget") if int(r["seed"]) == seed)
        for k in ("living", "starved", "births"):
            row["initial_" + k] = sum(int(r[k]) for r in fam)
        assert row["original_roots"] == sum(int(r["living"]) > 0 for r in fam)
        yield row


def main(folder):
    rows = []
    for version in ("before", "after"):
        for mode, flag in [("closed", 1), ("open", 0)]:
            data = list(analyze(folder, version, mode, flag))
            rows.extend(data)
            print(version, mode, {k: sum(r[k] for r in data) for k in list(data[0])[3:] if k != "deepest"})
    with (folder / "charged_reach.csv").open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
