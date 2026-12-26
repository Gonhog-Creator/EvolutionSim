"""How many animals can an ocean feed without newcomers?

base   before these rules
bite   a mouth takes in microbes as fast as other solid food
smell  bite, and animals smell microbes together with dissolved food
all    smell, and only animals of one species have young together

Newcomers stop after five minutes of thirty. Primary measure, fixed before the
run: mean number of animals over minutes 16 to 30, each version against the one
before it, paired by seed, two-sided sign test. The rest is secondary.

    python residents.py OUTPUT.csv base=EXE bite=EXE smell=EXE all=EXE
"""
import csv
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from math import comb
from pathlib import Path
from statistics import mean, median

SEEDS = range(401, 413)
FIELDS = ("arm", "seed", "residents", "animals", "families", "births", "deepest",
          "forage", "microbes", "meat", "buds")


def run(job):
    arm, binary, seed = job
    env = dict(os.environ, SEED=str(seed), MINUTES="30", CLOSE="5", JOINTED="1",
               ENERGY="1", CURRENTS="0", MICROBES="0")
    out = subprocess.run(
        [binary, "--exact", "--ignored", "--nocapture", "life_trial::life_trial"],
        env=env, capture_output=True, text=True, encoding="utf8")
    if out.returncode:
        raise RuntimeError(f"{arm} {seed}: {out.stdout[-500:]} {out.stderr[-500:]}")
    rows = [line.split(",") for line in out.stdout.splitlines()]
    minutes = [r for r in rows if r[0] == "minute" and r[1] == str(seed)]
    lives = [r for r in rows if r[0] == "life" and r[1] == str(seed)]
    flow = {(r[2], r[3]): float(r[4]) for r in rows if r[0] == "flow"}
    last = minutes[-1]
    return dict(arm=arm, seed=seed,
                residents=round(mean(int(r[3]) for r in minutes[15:]), 2),
                animals=last[3], families=last[4], births=last[5],
                deepest=max(int(r[3]) for r in lives),
                forage=round(flow.get(("Animal", "tiles"), 0)),
                microbes=round(flow.get(("Animal", "microbes"), 0)),
                meat=round(flow.get(("Animal", "meat"), 0)),
                buds=round(flow.get(("Animal", "buds"), 0)))


def sign_test(gaps):
    up, down = sum(g > 0 for g in gaps), sum(g < 0 for g in gaps)
    n = up + down
    p = min(1, 2 * sum(comb(n, k) for k in range(min(up, down) + 1)) / 2 ** n)
    return f"{up} up, {down} down, p {p:.4f}"


def main():
    output, *arms = sys.argv[1:]
    arms = [(name, str(Path(path).resolve())) for name, path in
            (arm.split("=") for arm in arms)]
    jobs = [(*arm, seed) for seed in SEEDS for arm in arms]
    with ThreadPoolExecutor(6) as pool:
        rows = list(pool.map(run, jobs))
    with open(output, "w", newline="") as f:
        writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    names = [name for name, _ in arms]
    for name in names:
        group = [r for r in rows if r["arm"] == name]
        print(name, *(f"{key} {median(float(r[key]) for r in group):g}"
                      for key in FIELDS[2:]))
    pairs = list(zip(names, names[1:])) + [(names[0], names[-1])]
    for before, after in pairs:
        for key in ("residents", "births", "families", "deepest"):
            at = {(r["arm"], r["seed"]): float(r[key]) for r in rows}
            print(f"{after} - {before}, {key}:",
                  sign_test([at[after, s] - at[before, s] for s in SEEDS]))


if __name__ == "__main__":
    main()
