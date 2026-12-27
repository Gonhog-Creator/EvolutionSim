"""Does hunting shape the animals? The same oceans, with and without strikes.

Fixed before the first run: 24 oceans, seeds 901 to 924, one hour each, every
realistic rule on. The control silences the wish to strike and changes nothing
else. Animals compared: bred in the ocean, among the later half of all lives.

Main measure: their median still-water speed. Backward counts the same as
forward. Prey that must flee and hunters
that must reach them should both gain from it. Everything else is descriptive.
Two-sided sign tests over oceans.

    python hunting.py run TEST_BINARY OUTPUT.csv [--seeds 901-924]
    python hunting.py report OUTPUT.csv
"""
import argparse
import csv
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor, as_completed
from math import comb
from pathlib import Path
from statistics import mean, median

TRAITS = ("speed", "size", "girth", "slender", "links", "mouth", "jaw", "eyes", "cost")
COUNTS = ("animals", "families", "bred", "killed", "killed_late", "starved", "aged",
          "tiles", "microbes", "buds", "meat", "swallowed", "bitten", "healed",
          "meat_eaters", "tick_us")
FIELDS = ("seed", "hunting", "compared") + TRAITS + COUNTS


def run(binary, seed, hunting, minutes):
    env = dict(os.environ, SEED=str(seed), MINUTES=str(minutes), JOINTED="1",
               ENERGY="1", CURRENTS="1", TIDES="1", MICROBES="1", GAIT="heritable",
               PEACE=str(1 - hunting))
    out = subprocess.run(
        [binary, "--exact", "--ignored", "--nocapture", "life_trial::life_trial"],
        env=env, capture_output=True, text=True, encoding="utf8")
    if out.returncode:
        raise RuntimeError(f"{seed}: {out.stdout[-500:]} {out.stderr[-500:]}")
    tables, heads = {}, {}
    for row in (line.split(",") for line in out.stdout.splitlines()):
        if len(row) > 1 and row[1] == "seed":
            heads[row[0]] = row
        elif row[0] in heads:
            tables.setdefault(row[0], []).append(dict(zip(heads[row[0]], row)))
        elif row[0] == "flow":
            tables.setdefault("flow", {})[row[2], row[3]] = float(row[4])
        elif row[0] == "deaths":
            deaths = row
    size = {r["id"]: r["size"] for r in tables["life"]}
    swims = sorted(tables["swim"], key=lambda r: int(r["id"]))
    late = [dict(r, size=size[r["id"]]) for r in swims[len(swims) // 2:]
            if int(r["generation"]) > 0]
    minute = tables["minute"]
    flow = lambda pool, cause: round(abs(tables["flow"].get((pool, cause), 0)))
    alive = [r for r in tables["life"] if r["alive"] == "1"]
    result = {k: median(abs(float(r[k])) for r in late) for k in TRAITS}
    result["eyes"] = mean(float(r["eyes"]) for r in late)
    return dict(
        result, seed=seed, hunting=hunting, compared=len(late),
        # Mean over the last ten minutes.
        animals=mean(int(r["animals"]) for r in minute[-10:]),
        families=minute[-1]["families"], bred=minute[-1]["births"],
        killed=deaths[4], starved=deaths[2], aged=deaths[3],
        killed_late=int(deaths[4]) - int(minute[len(minute) * 2 // 3 - 1]["killed"]),
        tiles=flow("Animal", "tiles"), microbes=flow("Animal", "microbes"),
        buds=flow("Animal", "buds"), meat=flow("Animal", "meat"),
        swallowed=flow("Tissue", "swallowed") + flow("Animal", "swallowed"),
        bitten=flow("Tissue", "bitten"), healed=flow("Tissue", "healing"),
        meat_eaters=round(mean(int(r["diet"]) >> 1 & 1 for r in alive), 3) if alive else 0,
        tick_us=next(float(r["us_per_tick"]) for r in tables["time"]
                     if r["system"] == "whole tick"))


def report(rows):
    rows = [{k: float(v) for k, v in r.items()} for r in rows]
    for r in rows:
        r["flesh share"] = r["meat"] / (r["tiles"] + r["microbes"] + r["buds"] + r["meat"])
    sides = [{r["seed"]: r for r in rows if r["hunting"] == h} for h in (0, 1)]
    seeds = sorted(set(sides[0]) & set(sides[1]))
    print(f"{len(seeds)} pairs of oceans: median without, median with, ups, p")
    for key in TRAITS + COUNTS + ("flesh share",):
        pairs = [(sides[0][s][key], sides[1][s][key]) for s in seeds]
        up, down = sum(b > a for a, b in pairs), sum(b < a for a, b in pairs)
        n, k = up + down, min(up, down)
        p = min(1, 2 * sum(comb(n, i) for i in range(k + 1)) / 2 ** n)
        print(f"  {key}: {median(a for a, _ in pairs):.4g} {median(b for _, b in pairs):.4g}"
              f"  {up}/{n}  p {p:.3g}")
    late = [sides[1][s]["killed_late"] for s in seeds]
    print(f"kills in the last third: {sum(k > 0 for k in late)}/{len(late)} oceans, {late}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=("run", "report"))
    parser.add_argument("paths", nargs="+")
    parser.add_argument("--minutes", type=int, default=60)
    parser.add_argument("--seeds", default="901-924")
    parser.add_argument("--jobs", type=int, default=6)
    args = parser.parse_args()
    if args.command == "run":
        binary, output = str(Path(args.paths[0]).resolve()), Path(args.paths[1])
        first, last = map(int, args.seeds.split("-"))
        done = set()
        if output.exists():  # Go on where a stopped run ended.
            with output.open(newline="") as f:
                done = {(int(r["seed"]), int(r["hunting"])) for r in csv.DictReader(f)}
        with output.open("a", newline="") as f, ThreadPoolExecutor(args.jobs) as pool:
            writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
            if not done:
                writer.writeheader()
            jobs = [pool.submit(run, binary, seed, hunting, args.minutes)
                    for seed in range(first, last + 1) for hunting in (0, 1)
                    if (seed, hunting) not in done]
            for job in as_completed(jobs):
                writer.writerow(job.result())
                f.flush()
        args.paths = [str(output)]
    with open(args.paths[0], newline="") as f:
        report(list(csv.DictReader(f)))


if __name__ == "__main__":
    main()
