"""Reduce the December batches from original run directories.

    python experiments/forage/collect.py short /path/to/extracted/study
    python experiments/forage/collect.py long  /path/to/extracted/founding
    python experiments/forage/collect.py repeat /path/to/extracted/layouts

Each input directory can contain multiple runner outputs. Only include the
requested batch. Handles serial local repeats as well as the CI split. The
per-world raw files remain under the input directory.
"""
import argparse
import itertools
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "scripts"))
import forage_lab as lab
from forage_lab import Case, HZ, food, ratio, require


def design(batch):
    if batch == "repeat":
        return {Case(s, arm, layout, "animal") for s, arm, layout in
                itertools.product(range(61010, 61014), ("own", "drift"), lab.LAYOUTS[1:])}
    if batch == "short":
        primary = {Case(s, arm, "native", "animal") for s, arm in
                   itertools.product(range(61002, 61010), ("own", "no_ram", "drift"))}
        water = {Case(s, arm, layout, "animal") for s, arm, layout in
                 itertools.product(range(61002, 61006), ("own", "drift"), lab.LAYOUTS[1:])}
        return primary | water
    return {Case(s, "own", "native", cutoff) for s, cutoff in
            itertools.product(range(61001, 61004), lab.CUTOFFS)}


def blocks(path, case, plan, windows):
    """Compute effective root count with every root, including tiny ones."""
    groups, hits = food.diets(path, case, plan, windows)
    by_tick = defaultdict(list)
    for row in groups:
        by_tick[row["first_tick"]].append(row)
    warm = plan["warm"] * HZ
    for i in range(warm + 1, warm + plan["span"] * HZ + 1, food.BLOCK):
        rows = by_tick[i]
        active = [r for r in rows if r["animal_s"]]
        d2 = ratio(1, sum(r["exposure_share"] ** 2 for r in active))
        stop = min(i - 1 + food.BLOCK, warm + plan["span"] * HZ)
        pairs = [h for h in hits if h["first_tick"] == i]
        base = dict(seed=case.seed, cutoff=case.cutoff, start_min=(i-1)//3600,
                    end_min=stop//3600, active_roots=len(active), effective_roots=d2,
                    pairs=len(pairs), review=sum(h["review_final_two_hours"] for h in pairs))
        # Retain each line with enough time to enter the diet screen.
        leaders = [r for r in active if r["exposure_share"] >= .1]
        keys = ("root", "exposure_share", "leading_source", "young", "young_that_bred",
                "absorbed", "forage_overflow", *food.SOURCES)
        for row in sorted(leaders, key=lambda r: -r["exposure_share"]) or [{}]:
            yield dict(**base, **{k: row.get(k) for k in keys})


def lifetimes(path, warm, minutes):
    """Check that no ID occurs twice, then measure turnover of individuals."""
    ids, cutoff, at_end, generations = set(), set(), set(), []
    composition = defaultdict(Counter)
    families = {}
    with path.open(encoding="utf8") as log:
        for line in log:
            if minutes and line.startswith("family,"):
                f = food.family_row(line)
                families[f["tick"], f["root"]] = f
            if not line.startswith("life,"):
                continue
            animal, root, parent, mate, gen, born, seen, alive = map(int, line.split(",")[1:9])
            require(animal not in ids, f"duplicate animal {animal}")
            ids.add(animal)
            if born <= warm <= seen:
                cutoff.add(animal)
            if alive:
                at_end.add(animal)
                generations.append(gen)
            if minutes:
                for tick in range(max(warm, (born + 3599)//3600 * 3600), seen + 1, 3600):
                    composition[tick][root] += 1
    leaders = []
    for row in minutes:
        tick = row["tick"]
        counts = composition[tick]
        require(sum(counts.values()) == row["animals"] and len(counts) == row["roots"]
                and max(counts.values(), default=0) == row["largest"], "inconsistent family census")
        tied = sorted(k for k, v in counts.items() if v == row["largest"])
        root = tied[0] if tied else None
        record = families.get((tick, root))
        # A line founded on the final tick can exist before its first meal.
        income = food.shares(record)[0] if record else {}
        leaders.append(dict(seed=row["seed"], cutoff=row["cutoff"], minute=tick//3600,
                            root=root, tied=len(tied),
                            **{k: None if not income else round(income[k], 5) for k in food.SOURCES}))
    return dict(initial_still_alive=len(cutoff & at_end),
                deepest_living=max(generations, default=None)), leaders


def reduce_batch(folder, out, name):
    warm, span = {"short": (120, 120), "long": (1200, 6000), "repeat": (120, 1200)}[name]
    expected = design(name)
    records, provenance, inputs = {}, [], {}
    builds = set()
    for file in sorted(folder.rglob("manifest.json")):
        plan = json.loads(file.read_text(encoding="utf8"))
        require((plan["warm"], plan["span"], plan["hz"], plan["shape"], plan["flags"],
                 plan["lives"]) == (warm, span, HZ, "volcano", lab.FLAGS, True),
                f"wrong protocol in {file}")
        builds.add((plan["commit"], plan["profile"], plan.get("edits_sha256"), plan["rustc"],
                    plan["threads"]))
        batch = {k: v for k, v in plan.items() if k != "cases"}
        batch["logs"] = {}
        for args in plan["cases"]:
            case = Case(**args)
            path = file.parent / (case.key() + ".log")
            require(case in expected and case not in records, f"unexpected case {case.key()}")
            records[case] = lab.read_log(path, case, plan)
            inputs[case] = (plan, path)
            batch["logs"][case.key()] = lab.digest(path)
        provenance.append(batch)
    require(set(records) == expected, f"missing cases {expected - set(records)}")
    require(len(builds) == 1, "mixed builds")
    lab.validate_pairs(records, dict(warm=warm))
    endpoints, history, diets, leaders = [], [], [], []
    for case in sorted(records, key=Case.key):
        windows, meta = records[case]
        plan, path = inputs[case]
        anchor = next(r for r in windows if r["tick"] == warm * HZ)
        after = [r for r in windows if r["tick"] > warm * HZ]
        observed = sum(r["samples"] for r in after)
        info = lab.summarize(case, windows, plan)
        life, by_minute = lifetimes(path, warm * HZ, [anchor, *after] if name == "long" else [])
        leaders.extend(by_minute)
        info.update(meta, cap=anchor["cap"], start_roots=anchor["roots"], initial_trace=anchor["trace"],
                    step_us=sum(r["step_us"] for r in windows),
                    with_observer_us=sum(r["elapsed_us"] for r in windows),
                    exposed_fraction=ratio(sum(r["exposed"] for r in after), observed),
                    input16=ratio(sum(r["sense"] for r in after), observed),
                    **life)
        if name == "repeat":
            for side, sample in (("first", after[:2]), ("last", after[-2:])):
                margin = sum(r["intake"] - r["muscles"] for r in sample)
                info[side + "_margin"] = ratio(margin * HZ, sum(r["animal_ticks"] for r in sample))
        if name == "long":
            hour = [w for w in after if w["tick"] > windows[-1]["tick"] - 3600 * HZ]
            info.update(late_breeders=sum(r["breeders"] for r in hour),
                        late_empty_s=sum(r["empty"] for r in hour) / HZ)
            diets.extend(blocks(path, case, plan, windows))
            for r in windows:
                history.append(dict(seed=case.seed, cutoff=case.cutoff, minute=r["tick"]//3600,
                                    **{k: r[k] for k in ("animals", "roots", "largest", "marked",
                                                         "either", "origins", "born", "breeders",
                                                         "died", "empty", "capped")}))
        endpoints.append(info)
    out.mkdir(parents=True, exist_ok=True)
    lab.write_csv(out / (name + ".csv"), endpoints)
    (out / (name + ".json")).write_text(json.dumps(provenance, indent=2) + "\n", encoding="utf8")
    if name == "long":
        lab.write_csv(out / "history.csv", history)
        lab.write_csv(out / "diets.csv", diets)
        lab.write_csv(out / "leaders.csv", leaders)
    print(f"{name} complete, {len(records)} worlds, {len(records)*(warm+span)*HZ:,} ticks")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("batch", choices=["short", "long", "repeat"])
    cli.add_argument("inputs", type=Path)
    cli.add_argument("--out", type=Path, default=HERE / "data")
    args = cli.parse_args()
    reduce_batch(args.inputs, args.out, args.batch)
