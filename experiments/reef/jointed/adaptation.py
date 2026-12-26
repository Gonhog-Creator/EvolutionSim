"""Does swimming adapt in the jointed ocean?

python experiments/reef/jointed/adaptation.py TEST_BINARY OUTPUT.csv
    [--minutes 30] [--seeds 301-324] [--jobs 6]

TEST_BINARY is the release library test executable. Each run is a reef closed
to new founders, so every animal descends from the same 64 random founders.

heritable  normal rules
frozen     gait genes recombine but never mutate
scrambled  gait genes mutate and pass on, but each animal swims with an
           unrelated random gait, so only drift and hitchhiking can move them

Fixed before the first run:
* Primary measure: mean still-water speed toward the head, in links per second,
  of living animals at the last sample, minus the mean of the 64 founders.
* Primary test: heritable against scrambled, paired by seed, two-sided sign
  test at 0.05. Seeds where either arm is extinct are dropped and reported.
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

ARMS = ("heritable", "frozen", "scrambled")
SAMPLE = 10
FIELDS = ("arm", "seed", "minute", "animals", "roots", "mean_generation",
          "speed", "backward", "cost", "turn", "size")


def run(job):
    binary, arm, seed, minutes = job
    env = {k: v for k, v in os.environ.items() if not k.startswith("REEF_")}
    env.update(REEF_SEEDS=str(seed), REEF_MINUTES=str(minutes), REEF_CLOSED="1",
               REEF_JOINTED="1", REEF_GAIT=arm, REEF_SWIM=str(SAMPLE))
    out = subprocess.run([binary, "reef_trial", "--ignored", "--nocapture"], env=env,
                         capture_output=True, text=True, encoding="utf8")
    if out.returncode:
        raise RuntimeError(f"{arm} {seed}: {out.stdout[-500:]} {out.stderr[-500:]}")
    lines = [r.split(",") for r in out.stdout.splitlines() if r.startswith("swim,")]
    rows = []
    for minute in range(0, minutes + 1, SAMPLE):
        group = [r for r in lines if int(r[2]) == minute]
        row = dict(arm=arm, seed=seed, minute=minute, animals=len(group),
                   roots=len({r[4] for r in group}))
        if group:
            speed = [float(r[6]) for r in group]
            row.update(mean_generation=round(mean(int(r[5]) for r in group), 2),
                       speed=round(mean(speed), 5),
                       backward=round(mean(s < 0 for s in speed), 4),
                       cost=round(mean(float(r[7]) for r in group), 5),
                       turn=round(mean(abs(float(r[8])) for r in group), 5),
                       size=round(mean(float(r[9]) for r in group), 4))
        rows.append(row)
    return rows


def sign_test(values):
    up, down = sum(v > 0 for v in values), sum(v < 0 for v in values)
    n = up + down
    p = min(1, 2 * sum(comb(n, k) for k in range(min(up, down) + 1)) / 2 ** n)
    return f"{up} up, {down} down, p {p:.4f}"


def report(rows):
    last = max(r["minute"] for r in rows)
    at = {(r["arm"], r["seed"], r["minute"]): r for r in rows}
    seeds = sorted({r["seed"] for r in rows})
    for arm in ARMS:
        alive = [s for s in seeds if at[arm, s, last]["animals"]]
        print(f"{arm}: {len(alive)} of {len(seeds)} seeds alive at {last} min, "
              f"median animals {median(at[arm, s, last]['animals'] for s in seeds)}")
        for key in ("speed", "backward", "cost", "turn", "size", "mean_generation"):
            old = [at[arm, s, 0][key] for s in alive]
            new = [at[arm, s, last][key] for s in alive]
            print(f"  {key}: {mean(old):.4f} -> {mean(new):.4f}; "
                  f"{sign_test([b - a for a, b in zip(old, new)])}")
    for one, two in (("heritable", "scrambled"), ("heritable", "frozen"),
                     ("frozen", "scrambled")):
        both = [s for s in seeds
                if at[one, s, last]["animals"] and at[two, s, last]["animals"]]
        for key in ("speed", "cost", "turn", "animals"):
            gap = [at[one, s, last][key] - at[two, s, last][key] for s in both]
            print(f"{one} - {two}, {key}: median {median(gap):.4f}; {sign_test(gap)}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("output")
    parser.add_argument("--minutes", type=int, default=30)
    parser.add_argument("--seeds", default="301-324")
    parser.add_argument("--jobs", type=int, default=6)
    args = parser.parse_args()
    first, last = map(int, args.seeds.split("-"))
    binary = str(Path(args.binary).resolve())
    jobs = [(binary, arm, seed, args.minutes)
            for seed in range(first, last + 1) for arm in ARMS]
    with ThreadPoolExecutor(args.jobs) as pool:
        rows = [r for group in pool.map(run, jobs) for r in group]
    with open(args.output, "w", newline="") as f:
        writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    report(rows)


if __name__ == "__main__":
    main()
