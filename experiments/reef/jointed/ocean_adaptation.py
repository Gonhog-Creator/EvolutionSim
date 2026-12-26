"""Does swimming improve in a generated ocean? Real energy, jointed bodies.

heritable  animals swim with their own gait genes
scrambled  gait genes mutate and pass on, but each animal swims with a
           stranger's, so nothing can select them

Primary test, fixed before the run: mean still-water speed coded by the genes
of living animals born in the ocean, heritable against scrambled, paired by
seed, two-sided sign test. New founders keep arriving with random genes, so
they are left out. The other rows are secondary.

    python ocean_adaptation.py TEST_BINARY OUTPUT.csv [--minutes 30]
"""
import argparse
import csv
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean, median

from adaptation import sign_test

ARMS = ("heritable", "scrambled")
FIELDS = ("arm", "seed", "minutes", "animals", "born_here", "deepest", "births",
          "founder_speed", "speed", "founder_cost", "cost", "parent_gap")


def run(job):
    binary, arm, seed, minutes = job
    env = dict(os.environ, SEED=str(seed), MINUTES=str(minutes), JOINTED="1",
               ENERGY="1", CURRENTS="0", MICROBES="0", GAIT=arm)
    out = subprocess.run(
        [binary, "--exact", "--ignored", "--nocapture", "life_trial::life_trial"],
        env=env, capture_output=True, text=True, encoding="utf8")
    if out.returncode:
        raise RuntimeError(f"{arm} {seed}: {out.stdout[-500:]} {out.stderr[-500:]}")
    rows = [r.split(",") for r in out.stdout.splitlines()
            if r.startswith("swim,") and not r.startswith("swim,seed")]
    # swim, seed, id, generation, children, alive, speed, cost
    data = [(int(r[3]), int(r[4]), int(r[5]), float(r[6]), float(r[7])) for r in rows]
    founders = [d for d in data if d[0] == 0]
    here = [d for d in data if d[0] > 0 and d[2]]
    parents = [d[3] for d in founders if d[1]]
    others = [d[3] for d in founders if not d[1]]
    average = lambda values: round(mean(values), 5) if values else ""
    return dict(arm=arm, seed=seed, minutes=minutes, animals=sum(d[2] for d in data),
                born_here=len(here), deepest=max(d[0] for d in data),
                births=len(data) - len(founders),
                founder_speed=average([d[3] for d in founders]),
                speed=average([d[3] for d in here]),
                founder_cost=average([d[4] for d in founders]),
                cost=average([d[4] for d in here]),
                parent_gap=average(parents) - average(others) if parents else "")


def report(rows):
    at = {(r["arm"], r["seed"]): r for r in rows}
    seeds = sorted({r["seed"] for r in rows})
    for arm in ARMS:
        group = [at[arm, s] for s in seeds]
        print(f"{arm}: median animals {median(r['animals'] for r in group)}, "
              f"births {median(r['births'] for r in group)}, "
              f"deepest {median(r['deepest'] for r in group)}")
        for now, first in (("speed", "founder_speed"), ("cost", "founder_cost")):
            pairs = [(r[now], r[first]) for r in group if r[now] != ""]
            print(f"  {now}: founders {mean(b for _, b in pairs):.4f}, living "
                  f"descendants {mean(a for a, _ in pairs):.4f}; "
                  f"{sign_test([a - b for a, b in pairs])}")
        gaps = [r["parent_gap"] for r in group if r["parent_gap"] != ""]
        print(f"  founders that bred minus the rest, speed: {mean(gaps):.4f}; "
              f"{sign_test(gaps)}")
    for key in ("speed", "cost", "animals", "births", "deepest"):
        gaps = [at["heritable", s][key] - at["scrambled", s][key] for s in seeds
                if "" not in (at["heritable", s][key], at["scrambled", s][key])]
        print(f"heritable - scrambled, {key}: median {median(gaps):.4f}; "
              f"{sign_test(gaps)}")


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
        rows = list(pool.map(run, jobs))
    with open(args.output, "w", newline="") as f:
        writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    report(rows)


if __name__ == "__main__":
    main()
