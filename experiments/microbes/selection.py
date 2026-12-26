"""Do heritable microbes respond to selection?

python experiments/microbes/selection.py TEST_BINARY OUTPUT.csv
    [--minutes 60] [--seeds 101-116] [--jobs 5]

TEST_BINARY is the release library test executable. Each run is a lit chamber
over two nutrient vents, closed to arrivals after the first 120 random cells.

inherit    normal rules
scrambled  cells live on the genes of an unrelated random cell, while their
           own genes mutate and pass on, so only drift can move them

Fixed after pilots on seeds 1 and 2 and before these seeds were run:
* Primary measure: mean uptake share of living cells at the last sample.
* Primary test: inherit against scrambled, paired by seed, two-sided sign test
  at 0.05. Extinct runs are dropped and reported.
* Everything else is descriptive.
"""
import argparse
import csv
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from math import comb
from pathlib import Path
from statistics import mean, median

ARMS = ("inherit", "scrambled")


def run(job):
    binary, arm, seed, minutes = job
    env = dict(os.environ, MICROBE_SEEDS=str(seed), MICROBE_MINUTES=str(minutes),
               MICROBE_CONTROL=arm)
    out = subprocess.run([binary, "microbe_trial", "--ignored", "--nocapture"], env=env,
                         capture_output=True, text=True, encoding="utf8")
    if out.returncode:
        raise RuntimeError(f"{arm} {seed}: {out.stdout[-500:]} {out.stderr[-500:]}")
    lines = [r.split(",")[1:] for r in out.stdout.splitlines() if r.startswith("microbe,")]
    return [dict(zip(["arm"] + lines[0], [arm] + r)) for r in lines[1:]]


def sign_test(values):
    up, down = sum(v > 0 for v in values), sum(v < 0 for v in values)
    n = up + down
    p = min(1, 2 * sum(comb(n, k) for k in range(min(up, down) + 1)) / 2 ** n)
    return f"{up} up, {down} down, p {p:.5f}"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("output")
    parser.add_argument("--minutes", type=int, default=60)
    parser.add_argument("--seeds", default="101-116")
    parser.add_argument("--jobs", type=int, default=5)
    args = parser.parse_args()
    first, last = map(int, args.seeds.split("-"))
    seeds = range(first, last + 1)
    binary = str(Path(args.binary).resolve())
    jobs = [(binary, arm, seed, args.minutes) for seed in seeds for arm in ARMS]
    with ThreadPoolExecutor(args.jobs) as pool:
        rows = [r for group in pool.map(run, jobs) for r in group]
    with open(args.output, "w", newline="") as f:
        writer = csv.DictWriter(f, rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    at = {(r["arm"], int(r["seed"]), int(r["minute"])): r for r in rows}
    alive = [s for s in seeds
             if all(int(at[a, s, args.minutes]["cells"]) for a in ARMS)]
    print(f"{len(alive)} of {len(seeds)} seeds alive in both arms")
    for key in ("uptake", "light", "motor", "sense", "divide", "cells", "generation",
                "roots", "starved", "accidents", "divisions", "refused"):
        start, one, two = ([float(at[a, s, m][key]) for s in alive] for a, m in
                           (("inherit", 0), ("inherit", args.minutes),
                            ("scrambled", args.minutes)))
        gap = [a - b for a, b in zip(one, two)]
        print(f"{key}: start {mean(start):.3f}, inherit {mean(one):.3f}, "
              f"scrambled {mean(two):.3f}, median gap {median(gap):.3f}; {sign_test(gap)}")


if __name__ == "__main__":
    main()
