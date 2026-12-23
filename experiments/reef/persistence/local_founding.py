"""Analyze isolated local-founding experiments with the two charged-reach reference logs."""
from pathlib import Path
from collections import defaultdict
from statistics import mean
import sys
import csv
from persistence import table, SEEDS
from gate_windows import read, reference


def collect(folder, version):
    lines = read(folder / f"patch_{version}.log")
    actual = reference(lines)
    if version != "local":
        flag = int(version == "closed")
        assert actual == reference(read(folder / f"after_charge_{flag}.log"))
    arrivals = defaultdict(dict)
    occupancy, living, caps = {}, defaultdict(dict), {}
    for line in lines:
        if line.startswith("local_seed,"):
            seed = int(line.split(",")[1])
        elif line.startswith("local_add,"):
            _, tick, root, pop = line.split(",")
            assert version == "local" and 0 < int(pop) <= 300
            assert int(tick) % 3600 == 1800 and int(root) > 64
            assert int(root) not in arrivals[seed] and int(tick) not in arrivals[seed].values()
            arrivals[seed][int(root)] = int(tick)
        elif line.startswith("regions,"):
            _, s, m, count = line.split(",")
            occupancy[int(s), int(m)] = int(count)
        elif line.startswith("present,"):
            _, s, m, root, count = line.split(",")
            living[int(s), int(m)][int(root)] = int(count)
        elif line.startswith("cap,"):
            caps[seed] = int(line.split(",")[1])
    reef, families, budgets = (table(lines, tag) for tag in ("reef","family","budget"))
    rows, events = [], []
    for seed in SEEDS:
        points = [p for p in reef if int(p["seed"]) == seed]
        assert len(points) == 10
        for m,p in enumerate(points,1):
            assert int(p["minute"]) == m
            assert sum(living[seed,m].values()) == int(p["animals"])
            assert sum(root <= 64 for root in living[seed,m]) == int(p["original_roots"])
            assert occupancy[seed,m] <= int(p["animals"])
        extra = arrivals[seed]
        assert len(extra) <= 10
        for root,tick in extra.items():
            counts = {f"m{m}": living[seed,m].get(root,0) for m in range(1,11)}
            assert not any(counts[f"m{m}"] for m in range(1,tick//3600+1))
            events.append(dict(seed=seed,root=root,second=tick//60,**counts))
        end = points[-1]
        final = living[seed,10]
        initial = [f for f in families if int(f["seed"]) == seed]
        assert len(initial) == 64
        ordinary = int(end["new_founders"]) - len(extra)
        assert ordinary >= 0
        rows.append(dict(version=version,seed=seed,added=len(extra),ordinary=ordinary,
            added_roots=sum(k in extra for k in final),
            added_animals=sum(n for k,n in final.items() if k in extra),
            ordinary_animals=sum(n for k,n in final.items() if k>64 and k not in extra),
            initial_roots=int(end["original_roots"]),
            initial_animals=sum(int(r["living"]) for r in initial),
            initial_starved=sum(int(r["starved"]) for r in initial),
            initial_ticks=sum(int(b["animal_ticks"]) for b in budgets if int(b["seed"]) == seed),
            cap_ticks=caps[seed],occupied_samples=sum(occupancy[seed,m] for m in range(1,11)),
            final_regions=occupancy[seed,10],mean_us=round(mean(int(r["mean_us"]) for r in points),1),
            worst_minute_p95_us=max(int(r["p95_us"]) for r in points)))
        row = rows[-1]
        assert sum(row[k] for k in ("initial_animals","ordinary_animals","added_animals")) == int(end["animals"])
    return rows, events


def main(folder):
    summary, roots = [], []
    for version in ("control","local","closed"):
        rows, events = collect(folder,version)
        summary.extend(rows)
        roots.extend(events)
        totals = {k:sum(r[k] for r in rows) for k in list(rows[0])[2:-2]}
        print(version,totals,"starved/min",round(3600*totals["initial_starved"]/totals["initial_ticks"],3),
              "mean us",round(mean(r["mean_us"] for r in rows),1))
    for age in (30, 90, 150, 270):
        counts = [r["m"+str((r["second"]+age)//60)] for r in roots if r["second"]+age <= 600]
        print(age, "seconds", sum(n>0 for n in counts), "of", len(counts))
    for name,data in [("local_founding",summary),("local_arrivals",roots)]:
        with (folder / (name+".csv")).open("w",newline="") as f:
            writer = csv.DictWriter(f,fieldnames=data[0],lineterminator="\n")
            writer.writeheader()
            writer.writerows(data)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
