"""Check recent arrivals and partition reef occupancy by lineage origin."""
from collections import Counter, defaultdict
from pathlib import Path
import csv
import sys
from statistics import mean
from gate_windows import read, reference
from gap_run import MODES, SEEDS
from persistence import table

MASKS = ("empty", "initial", "ordinary", "initial_ordinary", "extra",
         "initial_extra", "ordinary_extra", "all_three")


def collect(folder, mode):
    lines = read(folder / f"gap_{mode}.log")
    actual = reference(lines)
    if mode != "gap":
        assert actual == reference(read(folder / f"interval_{mode}.log"))
    ordinary, extra, pulses = [defaultdict(dict) for _ in range(3)]
    cells = defaultdict(lambda: defaultdict(Counter))
    caps, regions = {}, {}
    for line in lines:
        tag, *fields = line.split(",")
        if tag == "local_seed":
            seed = int(fields[0])
        elif tag == "pulse_check":
            tick = int(fields[0])
            assert tick not in pulses[seed]
            recent = any(tick-3600 <= t < tick for t in ordinary[seed].values())
            assert str(recent).lower() == fields[1]
            pulses[seed][tick] = recent
        elif tag in ("regular_add", "local_add"):
            tick, root, *pop = map(int,fields)
            assert root > 64 and root not in ordinary[seed] and root not in extra[seed]
            if tag == "regular_add":
                ordinary[seed][root] = tick
            else:
                assert tick in pulses[seed] and tick not in extra[seed].values()
                assert 0 < pop[0] <= 300
                extra[seed][root] = tick
        elif tag == "territory":
            s,m,x,y,root = map(int,fields)
            assert s == seed and 0<=x<10 and 0<=y<10
            if root>64:
                assert (ordinary[s] | extra[s])[root] <= m*3600
            cells[s,m][x,y][root] += 1
        elif tag == "regions":
            s,m,count = map(int,fields)
            regions[s,m] = count
        elif tag == "cap":
            caps[seed] = int(fields[0])
    assert len(regions)==120 and set(caps)==set(SEEDS)
    reefs, families, budgets = [table(lines,k) for k in ("reef","family","budget")]
    rows, coverage, follow = [], [], []
    for s in SEEDS:
        scheduled = set(range(1800,36001,3600)) if mode in ("fast","gap") else set()
        assert set(pulses[s]) == scheduled
        if mode == "gap":
            for tick in extra[s].values():
                assert not any(tick-3600 <= t <= tick for t in ordinary[s].values())
        points = [r for r in reefs if int(r["seed"])==s]
        assert len(points)==10
        counts = {}
        for m,p in enumerate(points,1):
            live = Counter()
            partition = Counter()
            for roots in cells[s,m].values():
                live.update(roots)
                mask = 0
                for k in roots:
                    mask |= 1 if k<=64 else (4 if k in extra[s] else 2)
                partition[MASKS[mask]] += 1
            counts[m] = live
            assert int(p["minute"]) == m
            assert sum(live.values()) == int(p["animals"])
            assert sum(k<=64 for k in live)==int(p["original_roots"])
            assert sum(partition.values()) == regions[s,m]
            assert sum(t<=m*3600 for t in (ordinary[s]|extra[s]).values()) == int(p["new_founders"])
            coverage.append(dict(mode=mode,seed=s,minute=m,regions=regions[s,m],
                                 **{key:partition[key] for key in MASKS[1:]}))
        for origin,group in [("ordinary",ordinary[s]),("extra",extra[s])]:
            for root,tick in group.items():
                # First minute census at or after each target age.
                samples = {}
                for age in (30,90,150,270,390,510):
                    minute = (tick + age*60 + 3599)//3600
                    samples[f"age_{age}"] = counts[minute][root] if minute<=10 else None
                follow.append(dict(mode=mode,seed=s,origin=origin,root=root,tick=tick,
                                   final=counts[10][root],**samples))
        original = [r for r in families if int(r["seed"])==s]
        assert len(original)==64 and all(counts[10][int(r["root"])]==int(r["living"]) for r in original)
        ticks=sum(int(r["animal_ticks"]) for r in budgets if int(r["seed"])==s)
        starved=sum(int(r["starved"]) for r in original)
        rows.append(dict(mode=mode,seed=s,recent=sum(pulses[s].values()),
                         ordinary=len(ordinary[s]),extra=len(extra[s]),initial_roots=int(p["original_roots"]),
                         ordinary_roots=sum(k in ordinary[s] for k in live),
                         extra_roots=sum(k in extra[s] for k in live),
                         total_roots=len(live),animals=sum(live.values()),
                         extra_animals=sum(live[k] for k in extra[s]),starved=starved,ticks=ticks,
                         rate=round(starved*3600/ticks,5),cap_ticks=caps[s],
                         regions=regions[s,10],extra_only=partition["extra"],
                         occupied_samples=sum(regions[s,m] for m in counts),
                         mean_us=round(mean(int(r["mean_us"]) for r in points),1)))
    return rows,coverage,follow


def main(folder):
    results = [[],[],[]]
    for mode in MODES:
        data = collect(folder, mode)
        for output,rows in zip(results,data,strict=True):
            output.extend(rows)
        totals={k:sum(r[k] for r in data[0]) for k in data[0][0] if k not in ("mode","seed","rate","mean_us")}
        print(mode,totals,round(totals["starved"]*3600/totals["ticks"],3))
        for age in (30,90,150,270):
            values = [r[f"age_{age}"] for r in data[2] if r["origin"]=="extra" and r[f"age_{age}"] is not None]
            if values:
                print(age,sum(x>0 for x in values),len(values))
    matched = {mode: [r for r in results[0] if r["mode"]==mode] for mode in MODES}
    for a,b in zip(matched["fast"], matched["gap"], strict=True):
        if a["recent"]==b["recent"]==0:
            assert all(a[k]==b[k] for k in a if k not in ("mode","mean_us"))
    for mode in MODES:
        final = [r for r in results[1] if r["mode"]==mode and r["minute"]==10]
        print(mode, {k:sum(r[k] for r in final) for k in MASKS[1:]})
    for mode in ("base","fast"):
        for key in ("initial_roots","total_roots","regions","rate","cap_ticks"):
            changes=[a[key]-b[key] for a,b in zip(matched["gap"],matched[mode],strict=True)]
            print(mode,key,"up",sum(d>0 for d in changes),"down",sum(d<0 for d in changes))
    for name,data in zip(("results","coverage","arrivals"),results,strict=True):
        with (folder / f"gap_{name}.csv").open("w",newline="") as f:
            writer=csv.DictWriter(f,fieldnames=data[0],lineterminator="\n")
            writer.writeheader()
            writer.writerows(data)


if __name__=="__main__":
    main(Path(sys.argv[1]))
