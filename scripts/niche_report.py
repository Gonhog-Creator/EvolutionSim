"""Audit matched desktop trials and reduce them to portable CSV. Python 3.10+."""
from __future__ import annotations

import argparse
import csv
import hashlib
import math
from collections import Counter, defaultdict
from itertools import product
from pathlib import Path
from statistics import fmean

from forage_lab_diets import family_row

BASE = Path(__file__).resolve().parents[1] / "experiments/niches"
MINUTES = (50, 60, 70, 80, 90, 100)
ROOTS = (19, 629)
FOODS = ("mixed", "cells", "plankton")
LAYOUTS = ("banks", "stripes", "alternating")
SEEDS = range(61101, 61107)
DOSES = (0.375, 1.5, 6.)
TEXT = {"food", "source", "mode"}
FRACTION = {"dose", "capacity", "net", "removed", "absorbed", "overflow", "muscles",
            "signal", "upkeep", "residual", "cells", "plankton", "offered", "exports",
            "remaining", "consumed", "bodies"}
SCORES = ("fraction", "net", "removed", "absorbed", "overflow", "muscles", "signal",
          "upkeep", "effort", "capacity")
WINDOW = ("peak", "offered", "exports", "remaining", "consumed", "bodies", "residual")


def check(ok, reason):
    if not ok:
        raise ValueError(str(reason))


def rows(path):
    with path.open(newline="", encoding="utf-8") as f:
        for number, row in enumerate(csv.DictReader(f), 2):
            check(None not in row and all(row.values()), (path, number))
            for k, v in row.items():
                if k not in TEXT:
                    row[k] = float(v) if k in FRACTION else int(v)
                    check(math.isfinite(row[k]) and (k == "net" or row[k] >= 0), (path, number, k))
            yield row


def write(path, items):
    items = list(items)
    check(items, path)
    path.parent.mkdir(exist_ok=True, parents=True)
    with path.open("w", newline="", encoding="utf-8") as f:
        out = csv.DictWriter(f, items[0], lineterminator="\n")
        out.writeheader()
        for row in items:
            # Keep raw float precision in the population ledger for replay checks.
            if "offered" in row:
                out.writerow(row)
            else:
                out.writerow({k: f"{v:.10g}" if isinstance(v, float) else v for k, v in row.items()})


def field(replay):
    """Require exact minute and individual membership, including the last live tick."""
    with (replay / "windows.csv").open() as f:
        actual = [r for r in csv.DictReader(f) if r["seed"] == "61002" and r["layout"] == "native"
                  and r["cutoff"] == "animal" and r["arm"] == "own"]
    with (BASE / "reference.csv").open() as f:
        reference = list(csv.DictReader(f))
    check(len(actual) == len(reference) == 120, "history length")
    for m, (r, a) in enumerate(zip(reference, actual), 1):
        check(int(r["tick"]) == 3600*m and all(a[k] == v for k, v in r.items()), ("trace", m))
    lives, feeds = {}, {}
    with (replay / "61002-own-native-animal.log").open() as f:
        for line in f:
            if line.startswith("life,"):
                values = tuple(map(int, line.split(",")[1:11]))
                check(values[0] not in lives, "duplicate animal")
                lives[values[0]] = values
            elif line.startswith("family,"):
                r = family_row(line)
                check(r["tick"] % 3600 == 0, "fractional minute")
                key = (r["tick"]//3600, r["root"])
                check(key not in feeds, "duplicate family")
                feeds[key] = r
    check(len(lives) == int(actual[-1]["total_births"]), "unmatched birth")
    mixed = pairs = 0
    for i, root, p, mate, gen, born, seen, alive, _, _ in lives.values():
        check(0 < born <= seen <= 432000 and (seen == 432000) == bool(alive), i)
        if p:
            check(lives[p][1] == root and lives[p][4]+1 == gen, i)
        if mate:
            pairs += 1
            mixed += int(lives[mate][1] != root)
    expected, series = set(), []
    for m in range(1, 121):
        live = [(i, x[1]) for i, x in lives.items() if x[5] <= 3600*m <= x[6]]
        check(len(live) == int(reference[m-1]["animals"]), ("live", m))
        counts = Counter(r for _, r in live)
        if m in MINUTES:
            check(set(counts) == set(ROOTS), ("other donors", m))
            expected.update((m, root, i) for i, root in live)
        if m >= 50:
            check(set(counts) == set(ROOTS), ("other root", m))
            for root in ROOTS:
                r = feeds[m, root]
                check(counts[root] == r["live"], ("census", m, root))
                series.append(dict(minute=m, root=root, alive=r["live"], births=r["births"],
                                   cells=r["cells"], plankton=r["plankton"],
                                   other=r["plants"]+r["carrion"]+r["hunt"],
                                   exposure=r["exposure"], attempts=r["attempts"]))
    print(f"{len(lives)} lives, {pairs} with a second parent, {mixed} across roots. "
          f"{len(expected)} donors, {len({i for _, _, i in expected})} distinct IDs.")
    return expected, series


def meal_keys():
    yield "held", 1.5, "cells", 0
    yield "held", 1.5, "plankton", 0
    for pose in range(8):
        yield "free", 0., "empty", pose
        for dose, source in product(DOSES, FOODS[1:]):
            yield "free", dose, source, pose


def verify_meal(r):
    check(0 < r["ticks"] <= 240 and r["attempts"] <= r["ticks"], "invalid duration")
    check(r["capacity"] > 0 and r["residual"] <= 1e-7, "unbalanced meal")
    check(r["removed"] <= 25*r["dose"]+1e-6, "more than supplied")
    check(r["absorbed"] <= 0.906*r["removed"]+0.00011, "excess absorption")
    check(r["overflow"] <= r["absorbed"]+0.0001, "impossible overflow")
    if r["source"] == "empty":
        check(r["absorbed"] == r["removed"] == 0 and r["net"] < 0, "empty credit")
    if r["mode"] == "held":
        check(r["signal"] == r["muscles"] == 0 and r["attempts"] == r["ticks"], "held")
    net = r["absorbed"]-r["overflow"]-r["muscles"]-r["signal"]-r["upkeep"]
    start = r["capacity"] / 2
    check(abs(r["net"]-max(net, -start)) < 0.003, "reserve reconciliation")
    exhausted = r["net"] <= -start + 1e-6
    check(exhausted or r["ticks"] == 240, "censored meal")
    return dict(r, fraction=r["net"]/r["capacity"], effort=r["attempts"]/r["ticks"],
                exhausted=exhausted)


def means(items):
    return {s: fmean(x[s] for x in items) for s in SCORES}


def meals(raw, expected):
    groups = defaultdict(dict)
    for r in raw:
        key = (r["minute"], r["root"], r["id"])
        setting = (r["mode"], r["dose"], r["source"], r["pose"])
        check(key in expected and setting not in groups[key], ("duplicate or unknown", key, setting))
        groups[key][setting] = verify_meal(r)
    check(set(groups) == expected, "missing animals")
    cells = defaultdict(list)
    animals = []
    for key, group in sorted(groups.items()):
        check(group.keys() == set(meal_keys()), ("wrong meal set", key))
        check(len({r["capacity"] for r in group.values()}) == 1, ("changed capacity", key))
        strata = defaultdict(list)
        for setting, result in sorted(group.items()):
            strata[setting[:3]].append(result)
        d = dict(zip(("minute", "root", "id"), key))
        for (mode, dose, source), items in strata.items():
            item = means(items)
            item.update(exhausted=sum(x["exhausted"] for x in items),
                        residual=max(x["residual"] for x in items))
            cells[(*key[:2], mode, dose, source)].append(item)
            if mode == "free" and dose in (0., 1.5):
                d[source] = item["fraction"]
        animals.append(d)
    summaries = []
    for (m, root, mode, dose, source), items in sorted(cells.items()):
        summaries.append(dict(minute=m, root=root, mode=mode, dose=dose, source=source,
                              donors=len(items), **means(items),
                              positive=sum(x["net"] > 0 for x in items),
                              exhausted=sum(x["exhausted"] for x in items),
                              residual=max(x["residual"] for x in items)))
    return summaries, animals


def reversal(a, b, c, d):
    """19 cells, 629 cells, 19 plankton, 629 plankton. Ties do not pass."""
    if a > b and d > c and min(a, d) > 0:
        return "predicted"
    if a < b and d < c and min(b, c) > 0:
        return "opposite"
    return "neither"


def comparisons(data):
    q = {(r["minute"], r["mode"], r["dose"], r["source"], r["root"]): r for r in data}
    for m in MINUTES:
        for mode, dose in [("free", d) for d in DOSES] + [("held", 1.5)]:
            trials = [q[m, mode, dose, s, root] for s, root in product(FOODS[1:], ROOTS)]
            a, b, c, d = (r["fraction"] for r in trials)
            yield dict(minute=m, mode=mode, dose=dose, cell_gap=a-b, plankton_gap=c-d,
                       interaction=a-b-c+d, screen=reversal(a, b, c, d),
                       absolute=reversal(*(r["net"] for r in trials)))


def recovery(rare, common):
    if rare["peak"] >= 500:
        return "capped"
    a, b = rare["alive"], common["alive"]
    if a+b == 0:
        return "both lost"
    if a == 0:
        return "rare lost"
    if b == 0:
        return "common lost"
    if a <= 2 or 6*a <= a+b or not rare["paid_by_children"]:
        return "no recovery"
    return "recovered"


def check_census(r, prior=None, delivery=1):
    start = 2 if r["root"] == r["rare"] else 10
    check(r["alive"]+r["starved"]+r["aged"] == start+r["births"], "population mismatch")
    check(max(r["paid_by_children"], r["cross_mates"]) <= r["births"], "impossible parentage")
    check(0 <= r["attempts"] <= r["ticks"], "excess attempts")
    check(r["alive"] <= r["peak"] and 12 <= r["peak"] <= 500, "wrong peak")
    check(r["offered"] == 337.5*delivery*(r["second"]//15), "wrong supply")
    check(abs(r["offered"]-r["exports"]-r["remaining"]-r["consumed"]) <= 1e-6,
          "food outside ledger")
    check(r["residual"] <= 1e-7, "ledger drift")
    check(bool(r["extinct_tick"]) == (r["alive"] == 0)
          and r["extinct_tick"] <= 60*r["second"], "wrong extinction")
    if r["food"] in FOODS[1:]:
        other = "cells" if r["food"] == "plankton" else "plankton"
        check(r[other] == 0, "wrong food")
    if prior:
        for k in ("births", "paid_by_children", "cross_mates", "starved", "aged", "cells",
                  "plankton", "attempts", "ticks", "poor", "crowded", "peak", "bodies",
                  "offered", "exports", "consumed", "residual"):
            check(r[k] >= prior[k], f"{k} went backwards")
        if not prior["alive"]:
            check(r["extinct_tick"] == prior["extinct_tick"] and r["births"] == prior["births"],
                  "resurrected family")
        elif not r["alive"]:
            check(r["extinct_tick"] > 60*prior["second"], "extinction before live census")


def contests(raw, foods=FOODS, delivery=1):
    pairs = {}
    for r in raw:
        key = tuple(r[k] for k in ("seed", "food", "rare", "second", "root"))
        check(key not in pairs, ("duplicate census", key))
        pairs[key] = r
    times = range(60, 481, 60)
    expected = set(product(SEEDS, foods, ROOTS, times, ROOTS))
    check(pairs.keys() == expected, "incomplete treatment matrix")
    results = []
    for seed, food in product(SEEDS, foods):
        tally = dict(seed=seed, food=food)
        for rare in ROOTS:
            other = next(r for r in ROOTS if r != rare)
            for t in times:
                key = (seed, food, rare, t)
                a, b = (pairs[(*key, r)] for r in (rare, other))
                for r in (a, b):
                    check_census(r, pairs.get((seed, food, rare, t-60, r["root"])), delivery)
                check(all(a[k] == b[k] for k in WINDOW), "world counters disagree")
                check(a["alive"]+b["alive"] <= a["peak"], "below headcount")
                absorbed = sum(r["cells"]+r["plankton"] for r in (a, b))
                check(absorbed <= 0.906*a["consumed"] + max(0.01, a["consumed"]*0.001),
                      "excess uptake")
            tally[f"rare_{rare}"] = a["alive"]
            tally[f"common_vs_{rare}"] = b["alive"]
            tally[f"result_{rare}"] = recovery(a, b)
        tally["both"] = int(all(tally[f"result_{r}"] == "recovered" for r in ROOTS))
        results.append(tally)
    return results


def rates(histories):
    """Intervals following a live count, ending inclusively on the last minute."""
    for start, end in ((50, 80), (80, 110), (110, 120), (50, 120)):
        for root in ROOTS:
            g = [r for r in histories if start < r["minute"] <= end and r["root"] == root]
            check(len(g) == end-start, "incomplete field interval")
            d = {k: sum(r[k] for r in g) for k in
                 ("exposure", "cells", "plankton", "other", "births", "attempts")}
            seconds = d["exposure"]/60
            total = d["cells"]+d["plankton"]+d["other"]
            yield dict(start=start, end=end, root=root, animal_seconds=seconds,
                       cell_fraction=d["cells"]/total, plankton_fraction=d["plankton"]/total,
                       cells_per_s=d["cells"]/seconds, plankton_per_s=d["plankton"]/seconds,
                       birth_count=d["births"], births_per_1000s=1000*d["births"]/seconds,
                       attempt_fraction=d["attempts"]/d["exposure"])


def intervention(raw, expected):
    """One contrast per donor, resource and density, never one vote per frame."""
    by_id = defaultdict(dict)
    for r in raw:
        donor = r["minute"], r["root"], r["id"]
        key = r["dose"], r["source"], r["code"], r["pose"]
        check(donor in expected and key not in by_id[donor], ("bad paired trial", donor, key))
        by_id[donor][key] = verify_meal(dict(r, mode="free"))
    check(by_id.keys() == expected, "missing intervention donor")
    codes = (68, 215)
    treatments = set(product(DOSES, FOODS[1:], codes, range(8)))
    groups = defaultdict(list)
    for (m, root, _), cases in sorted(by_id.items()):
        check(cases.keys() == treatments, "incomplete intervention")
        check(len({x["capacity"] for x in cases.values()}) == 1, "capacity changed")
        for dose in DOSES:
            pair = {}
            for source, code in product(FOODS[1:], codes):
                trials = [cases[dose, source, code, pose] for pose in range(8)]
                pair[source, code] = means(trials)
            outcomes = {}
            for source in FOODS[1:]:
                low, high = (pair[source, k] for k in codes)
                delta = high["net"] - low["net"]
                outcomes.update({source+"_low": low["net"], source+"_high": high["net"],
                                 source+"_better_high": int(delta > .0001),
                                 source+"_better_low": int(delta < -.0001)})
                for metric in ("net", "upkeep", "absorbed", "muscles", "signal"):
                    outcomes[source+"_"+metric] = high[metric] - low[metric]
            cross = outcomes["cells_better_low"] and outcomes["plankton_better_high"]
            outcomes["crossover"] = int(cross)
            outcomes["profitable"] = int(cross and min(outcomes["cells_low"],
                                                       outcomes["plankton_high"]) > 0)
            trials = [r for k, r in cases.items() if k[0] == dose]
            outcomes["exhausted"] = sum(x["exhausted"] for x in trials)
            outcomes["residual"] = max(x["residual"] for x in trials)
            groups[m, root, dose].append(outcomes)
            groups[0, 0, dose].append(outcomes)
    for (m, root, dose), items in sorted(groups.items()):
        row = dict(minute=m, root=root, dose=dose, donors=len(items))
        for key in items[0]:
            fn = max if key == "residual" else sum if isinstance(items[0][key], int) else fmean
            row[key] = fn(x[key] for x in items)
        yield row


def follow_up(later, earlier):
    """Stop on first loss. A zero loss tick means both still lived at the horizon."""
    keys = ("seed", "rare", "second", "root")
    prefix = {tuple(r[k] for k in keys): r for r in earlier if r["food"] == "mixed"}
    series = defaultdict(dict)
    for r in later:
        key = tuple(r[k] for k in keys)
        seed, rare, t, root = key
        check(r["food"] == "mixed" and root in ROOTS and 0 < t <= 28800 and not t % 60,
              ("follow-up outside design", key))
        run = series[seed, rare]
        check((t, root) not in run, ("duplicate", key))
        if t <= 480:
            check(r == prefix.get(key), ("changed baseline", key))
        run[t, root] = r
    check(series.keys() == set(product(SEEDS, ROOTS)), "missing follow-up")
    for (seed, rare), run in sorted(series.items()):
        end = max(t for t, _ in run)
        check(end >= 480 and run.keys() == set(product(range(60, end+1, 60), ROOTS)),
              "incomplete follow-up")
        for t in range(60, end+1, 60):
            a, b = [run[t, r] for r in ROOTS]
            check(all(a[k] == b[k] for k in WINDOW), "divergent tank observations")
            for r in ROOTS:
                check_census(run[t, r], run.get((t-60, r)), delivery=4)
            if 480 <= t < end:
                check(a["alive"] and b["alive"], "continued after irreversible loss")
        times = [(x["extinct_tick"], x["root"]) for x in (a, b) if x["extinct_tick"]]
        check(times or end == 28800, "premature censoring")
        tick = min((v for v, _ in times), default=0)
        lost = [r for v, r in times if v == tick]
        yield dict(seed=seed, rare=rare, census_s=end, first_loss_tick=tick,
                   lost=lost[0] if len(lost) == 1 else (-1 if lost else 0),
                   alive_19=a["alive"], alive_629=b["alive"], peak=a["peak"],
                   residual=a["residual"])


def analyze(replay, raw, dest):
    expected, histories = field(replay)
    data, individuals = meals(rows(raw/"acute.csv"), expected)
    gaps = list(comparisons(data))
    populations = list(rows(raw/"contests.csv"))
    patterns = list(rows(raw/"layouts.csv"))
    rich = list(rows(raw/"rich.csv"))
    varied = list(rows(raw/"rich_layouts.csv"))
    fast = list(rows(raw/"fast.csv"))
    paired = [dict(band=band, **p) for band, sample, foods, delivery in [
        ("usual", populations, FOODS, 1), ("usual", patterns, LAYOUTS, 1),
        ("rich", rich, FOODS, 4), ("rich", varied, LAYOUTS, 4),
        ("fast", fast, ("mixed",), 4)]
        for p in contests(sample, foods, delivery)]
    all_counts = populations + patterns + rich + varied + fast
    later = list(rows(raw/"follow_19.csv")) + list(rows(raw/"follow_629.csv"))
    losses = list(follow_up(later, rich))
    print("Follow-up", len(losses), "runs,", sum(not r["first_loss_tick"] for r in losses),
          "still together at the horizon")
    write(dest/"duration.csv", losses)
    write(dest/"follow.csv", [r for r in later if r["second"] > 480])
    changed = list(intervention(rows(raw/"intervention.csv"), expected))
    for name, items in (("intervention", changed), ("history", histories), ("rates", rates(histories)), ("meals", data), ("individuals", individuals),
                        ("gaps", gaps), ("census", populations), ("layouts", patterns), ("rich", rich),
                        ("rich_layouts", varied), ("fast", fast), ("pairs", paired)):
        write(dest/f"{name}.csv", items)
    for mode, dose in [("free", d) for d in DOSES] + [("held", 1.5)]:
        selected = [r for r in gaps if r["mode"] == mode and r["dose"] == dose]
        print(mode, dose, dict(Counter(r["screen"] for r in selected)))
    for band in ("usual", "rich", "fast"):
        for food in (("mixed",) if band == "fast" else FOODS + LAYOUTS):
            print(band, food, sum(r["both"] for r in paired
                                  if r["food"] == food and r["band"] == band), "of 6")
    print("Meal trials", len(expected)*len(set(meal_keys())), "exhausted",
          sum(r["exhausted"] for r in data), "max residual", max(r["residual"] for r in data))
    print("Contests", len(paired)*2, "max population", max(r["peak"] for r in all_counts),
          "max residual", max(r["residual"] for r in all_counts))
    for name in ("acute", "contests", "layouts", "rich", "rich_layouts", "fast", "intervention",
                 "follow_19", "follow_629"):
        path = raw/(name+".csv")
        print(path.name, hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--replay", type=Path, default=Path("target/replay"))
    p.add_argument("--raw", type=Path, default=Path("target/measure"))
    p.add_argument("--out", type=Path, default=Path("target/niches"))
    args = p.parse_args()
    analyze(args.replay, args.raw, args.out)
