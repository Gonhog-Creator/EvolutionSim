"""Compare matched ten-minute runs. Supply earlier patch_control and patch_closed logs."""
from collections import defaultdict
from pathlib import Path
import csv
import sys
from statistics import mean, median
from interval_run import SEEDS, MODES
from gate_windows import read, reference
from persistence import table


def collect(folder, mode):
    lines = read(folder / f"interval_{mode}.log")
    reference(lines)
    if mode in ("base","closed"):
        name = "control" if mode == "base" else "closed"
        old = reference(read(folder / f"patch_{name}.log"))
        assert reference(lines)[:len(old)] == old
    extra = defaultdict(dict)
    regions, caps, present = {}, {}, defaultdict(dict)
    for line in lines:
        tag, *v = line.split(",")
        if tag == "local_seed":
            seed = int(v[0])
        elif tag == "local_add":
            tick, root, count = map(int,v)
            assert mode in ("fast","slow") and root>64 and 0<count<=300
            assert tick % (60*MODES[mode]) == 1800
            assert tick not in extra[seed].values() and root not in extra[seed]
            extra[seed][root] = tick
        elif tag == "regions":
            s,m,n = map(int,v)
            regions[s,m] = n
        elif tag == "present":
            s,m,root,n = map(int,v)
            assert root not in present[s,m]
            present[s,m][root] = n
        elif tag == "cap":
            caps[seed] = int(v[0])
    assert set(caps)==set(SEEDS) and len(regions)==120
    rows, arrivals = [], []
    reefs, families, budgets = [table(lines,k) for k in ("reef","family","budget")]
    assert len(reefs)==120 and len(families)==len(budgets)==768
    for seed in SEEDS:
        points = [r for r in reefs if int(r["seed"])==seed]
        assert len(points)==10
        for m,p in enumerate(points,1):
            live = present[seed,m]
            assert int(p["minute"])==m
            assert sum(live.values())==int(p["animals"])
            assert sum(k<=64 for k in live)==int(p["original_roots"])
            assert regions[seed,m]<=int(p["animals"])
        final = present[seed,10]
        original = [r for r in families if int(r["seed"])==seed]
        assert len(original)==64
        assert all(int(r["living"])==final.get(int(r["root"]),0) for r in original)
        for root,tick in extra[seed].items():
            record = dict(mode=mode,seed=seed,root=root,second=tick//60)
            for age in (30,90,150,270,390,510):
                m = (tick//60 + age)//60
                record[f"age_{age}"] = present[seed,m].get(root,0) if m<=10 else None
            record["final"] = final.get(root,0)
            arrivals.append(record)
        ordinary = int(points[-1]["new_founders"])-len(extra[seed])
        assert ordinary >= 0 and (mode!="closed" or ordinary==0)
        ticks = sum(int(b["animal_ticks"]) for b in budgets if int(b["seed"])==seed)
        starved = sum(int(r["starved"]) for r in original)
        rows.append(dict(mode=mode,seed=seed,extra=len(extra[seed]),ordinary=ordinary,
            extra_roots=sum(k in extra[seed] for k in final),
            ordinary_roots=sum(k>64 and k not in extra[seed] for k in final),
            initial_roots=int(points[-1]["original_roots"]),
            initial_animals=sum(v for k,v in final.items() if k<=64),
            extra_animals=sum(v for k,v in final.items() if k in extra[seed]),
            ordinary_animals=sum(v for k,v in final.items() if k>64 and k not in extra[seed]),
            starved=starved,ticks=ticks,rate=round(3600*starved/ticks,5),
            cap_ticks=caps[seed],regions=regions[seed,10],
            region_samples=sum(regions[seed,m] for m in range(1,11)),
            mean_us=round(mean(int(p["mean_us"]) for p in points),1),
            max_minute_p95_us=max(int(p["p95_us"]) for p in points)))
    return rows,arrivals


def main(folder):
    def first_minute(mode):
        return [line for line in reference(read(folder / f"interval_{mode}.log"))
                if line.startswith("reef,") and line.split(",")[2]=="1"]
    fast, slow = first_minute("fast"), first_minute("slow")
    assert len(fast)==len(SEEDS) and fast==slow
    all_rows, all_arrivals = [], []
    for mode in MODES:
        rows,arrivals = collect(folder,mode)
        if mode=="base":
            base = rows
        all_rows.extend(rows)
        all_arrivals.extend(arrivals)
        totals = {k:sum(r[k] for r in rows) for k in rows[0] if k not in
                  ("mode","seed","rate","mean_us","max_minute_p95_us")}
        print(mode,totals,"pooled rate",round(3600*totals["starved"]/totals["ticks"],3),
              "mean us",round(mean(r["mean_us"] for r in rows),1))
        if arrivals:
            for age in (30,90,150,270,390,510):
                values = [r[f"age_{age}"] for r in arrivals if r[f"age_{age}"] is not None]
                print(age,sum(v>0 for v in values),len(values))
            for key in ("initial_roots","regions","region_samples","cap_ticks","rate"):
                delta = [r[key]-b[key] for r,b in zip(rows,base,strict=True)]
                print(key,"up",sum(x>0 for x in delta),"down",sum(x<0 for x in delta),"median",round(median(delta),4))
    for name,data in [("interval_results",all_rows),("interval_arrivals",all_arrivals)]:
        with (folder / (name+".csv")).open("w",newline="") as f:
            writer = csv.DictWriter(f,fieldnames=data[0],lineterminator="\n")
            writer.writeheader()
            writer.writerows(data)


if __name__=="__main__":
    main(Path(sys.argv[1]))
