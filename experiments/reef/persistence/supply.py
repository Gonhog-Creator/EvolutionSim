"""Summarize supply_probe logs against the charged reach baseline."""
from collections import Counter, defaultdict
from pathlib import Path
import csv
import sys

from gate_windows import read, reference
from persistence import SEEDS, table

FIELDS = "microbe_ticks charged blocked room empty12 empty24 rich eligible eligible_empty12 draws".split()


def collect(folder, mode, flag):
    lines = read(folder / f"supply_{flag}.log")
    assert reference(lines) == reference(read(folder / f"after_charge_{flag}.log"))
    cells = defaultdict(Counter)
    flows, caps = {}, {}
    for line in lines:
        tag, *values = line.split(",")
        if tag == "supply_seed":
            seed = int(values[0])
        elif tag == "cell":
            minute, x, y, nutrient, *counts = values
            c = dict(zip(FIELDS, map(int, counts), strict=True))
            assert 0 <= c["empty24"] <= c["empty12"] <= c["room"] <= c["blocked"]
            assert c["blocked"] + c["eligible"] == c["charged"] <= c["microbe_ticks"]
            assert c["eligible_empty12"] <= c["eligible"] and c["rich"] <= c["room"]
            assert c["draws"] <= c["eligible"]
            cells[seed, int(x), int(y), nutrient].update(c)
        elif tag == "flow":
            minute, *values = map(int, values)
            assert (seed, minute) not in flows
            flows[seed, minute] = values
        elif tag == "cap":
            assert seed not in caps
            caps[seed] = int(values[0])
    assert len(flows) == 60 and len(caps) == 6
    reefs = table(lines, "reef")
    families = table(lines, "family")
    output = []
    for seed in SEEDS:
        totals = Counter()
        for (key, x, y, nutrient), counts in cells.items():
            if key == seed:
                totals.update(counts)
        points = [r for r in reefs if int(r["seed"]) == seed]
        assert len(points) == 10
        for r in points:
            assert int(r["new_founders"]) == flows[seed, int(r["minute"])][2]
        solid, fit, arrived, blocked_ticks, eligible_ticks = flows[seed, 10]
        assert solid + fit + arrived == totals["draws"]
        assert not flag or not totals["draws"]
        living = sum(int(r["living"]) for r in families if int(r["seed"]) == seed)
        animals = int(points[-1]["animals"])
        assert 0 <= living <= animals and (not flag or living == animals)
        output.append(dict(mode=mode, seed=seed, **totals, solid=solid, no_fit=fit,
                           arrived=arrived, ticks_with_block=blocked_ticks,
                           ticks_with_eligible=eligible_ticks, cap_ticks=caps[seed],
                           initial_living=living, later_living=animals-living))
    patches = [dict(mode=mode, seed=seed, x=x, y=y, nutrient_type=n, **counts)
               for (seed,x,y,n), counts in sorted(cells.items())]
    return output, patches


def main(folder):
    summary, patches = [], []
    for mode, flag in [("closed", 1), ("open", 0)]:
        rows, bins = collect(folder, mode, flag)
        low = sum(max(0, b["rich"] + b["empty24"] - b["room"]) for b in bins)
        print(mode, "minimum rich and empty24 with room", low)
        summary.extend(rows)
        patches.extend(bins)
        print(mode, {k: sum(r[k] for r in rows) for k in list(rows[0])[2:]})
    for name, data in [("supply", summary), ("supply_patches", patches)]:
        with (folder / (name+".csv")).open("w", newline="") as f:
            writer = csv.DictWriter(f, fieldnames=data[0], lineterminator="\n")
            writer.writeheader()
            writer.writerows(data)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
