"""Screen observed family diets, without inferring inheritance from appearance.

Called by forage_lab.py for runs with lifetime output. Retain only the current
window's family records and 30-minute aggregates during offline analysis.
"""
import itertools
import math
from collections import Counter, defaultdict

SOURCES = ("plankton", "cells", "plants", "carrion", "hunt")
COLUMNS = ["tick", "root", "live", "exposure", "births", "attempts", "encounters",
           "misses", "credited", "overflow", *SOURCES, "rejected_energy", "rejected_space"]
BLOCK = 30 * 60 * 60  # thirty minutes at 60 ticks/s


def family_row(line):
    data = line.strip().split(",")[1:]
    if len(data) != len(COLUMNS):
        raise ValueError("unexpected family schema")
    row = {k: (float(v) if 8 <= i < 15 else int(v))
           for i, (k, v) in enumerate(zip(COLUMNS, data))}
    if any(not math.isfinite(x) or x < 0 for x in row.values()) or row["root"] == 0:
        raise ValueError("invalid family record")
    return row


def shares(food):
    total = sum(food[s] for s in SOURCES)
    if total <= 0:
        return {}, "unknown"
    income = {s: food[s] / total for s in SOURCES}
    ordered = sorted(income, key=income.get, reverse=True)
    leader = ordered[0] if income[ordered[0]] > income[ordered[1]] else "tie"
    return income, leader


def screen(groups, exposure, children):
    """Gross gains after assimilation. Deliberately leave unresolved clips visible."""
    candidates = {}
    for root, food in sorted(groups.items()):
        income, leader = shares(food)
        if (income and leader not in ("unknown", "tie") and children[root] > 0
                and 10 * food["exposure"] >= exposure > 0):
            candidates[root] = (income, leader)
    hits = []
    for a, b in itertools.combinations(candidates, 2):
        x, left = candidates[a]
        y, right = candidates[b]
        overlap = sum(min(x[s], y[s]) for s in SOURCES)
        if left != right and overlap <= 0.60:
            hits.append((a, b, left, right, overlap))
    return hits


def diets(path, case, plan, windows):
    """Return partial-block screens too. Require repeated complete blocks for a lead."""
    warm = plan["warm"] * 60
    end = warm + plan["span"] * 60
    groups = defaultdict(lambda: defaultdict(Counter))
    children = defaultdict(Counter)
    exposure = Counter()
    for w in windows:
        if w["tick"] > warm:
            exposure[(w["tick"] - warm - 1) // BLOCK] += w["animal_ticks"]
    # Each printed life is either dead or endpoint-censored. Attribute the
    # successful child back to its birth window, even if it bred much later.
    with path.open(encoding="utf8") as stream:
        for line in stream:
            if line.startswith("life,"):
                a = line.rstrip().split(",")
                root, parent, tick, paid = (int(a[i]) for i in (2, 3, 6, 10))
                if tick > warm and parent and paid:
                    children[(tick - warm - 1) // BLOCK][root] += 1
            elif line.startswith("family,"):
                row = family_row(line)
                tick, root = row.pop("tick"), row.pop("root")
                if tick <= warm:
                    continue
                slot = (tick - warm - 1) // BLOCK
                row.pop("live")
                groups[slot][root].update(row)

    families, pairs = [], []
    prior = {}
    for slot in sorted(exposure):
        start = warm + slot * BLOCK
        stop = min(start + BLOCK, end)
        info = dict(case=case.key(), first_tick=start + 1, last_tick=stop, full=stop - start == BLOCK)
        records = groups[slot]
        if sum(g["exposure"] for g in records.values()) != exposure[slot]:
            raise ValueError(f"{case.key()} missing family exposure in block {slot}")
        for root, g in sorted(records.items()):
            profile, leader = shares(g)
            total = sum(g[s] for s in SOURCES)
            families.append(dict(**info, root=root,
                                 exposure_share=g["exposure"] / exposure[slot] if exposure[slot] else None,
                                 animal_s=g["exposure"] / 60, young=g["births"],
                                 young_that_bred=children[slot][root], leading_source=leader,
                                 absorbed=total, forage_overflow=g["overflow"],
                                 **{s: profile.get(s) for s in SOURCES}))
        ongoing = {}
        for a, b, left, right, overlap in screen(records, exposure[slot], children[slot]):
            key = a, b, left, right
            streak = prior.get(key, 0) + 1 if info["full"] else 0
            ongoing[key] = streak
            pairs.append(dict(**info, root_a=a, root_b=b, source_a=left, source_b=right,
                              overlap=overlap, consecutive_full_blocks=streak,
                              review_final_two_hours=streak >= 3 and start - 2 * BLOCK >= end - 4 * BLOCK))
        prior = ongoing
    return families, pairs
