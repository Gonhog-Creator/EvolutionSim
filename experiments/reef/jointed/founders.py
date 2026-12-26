"""Do founders that swim better leave more descendants?

python experiments/reef/jointed/founders.py TEST_BINARY [--minutes 10] [--seeds 301-324]

An exploratory follow-up to adaptation.py. Each closed reef starts with 64
random founders. For every trait, the script compares founders whose family is
alive at the end with founders whose family is gone, within each seed. A
permutation test shuffles which founders survived inside each seed. In the
scrambled runs no founder swims with its own gait genes, so a gait difference
there is chance. With --patchy, fixed before the first patchy run, the primary
measure is the speed gap in the heritable runs. Size is not a gait gene and works in both.
"""
import argparse
import os
import random
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean

TRAITS = {"speed": lambda r: r[0], "distance either way": lambda r: abs(r[0]),
          "cost": lambda r: r[1], "turning": lambda r: abs(r[2]), "size": lambda r: r[3]}


def run(job):
    binary, arm, seed, minutes, patchy = job
    env = {k: v for k, v in os.environ.items() if not k.startswith("REEF_")}
    env.update(REEF_SEEDS=str(seed), REEF_MINUTES=str(minutes), REEF_CLOSED="1",
               REEF_JOINTED="1", REEF_GAIT=arm, REEF_SWIM=str(minutes),
               REEF_PATCHY=str(int(patchy)))
    out = subprocess.run([binary, "reef_trial", "--ignored", "--nocapture"], env=env,
                         capture_output=True, text=True, encoding="utf8", check=True)
    rows = [r.split(",") for r in out.stdout.splitlines() if r.startswith("swim,")]
    alive = {r[4] for r in rows if int(r[2]) == minutes}
    return [([float(x) for x in r[6:10]], r[4] in alive) for r in rows if r[2] == "0"]


def gap(values, alive):
    kept = [v for v, a in zip(values, alive) if a]
    lost = [v for v, a in zip(values, alive) if not a]
    return mean(kept) - mean(lost)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("--minutes", type=int, default=10)
    parser.add_argument("--seeds", default="301-324")
    parser.add_argument("--jobs", type=int, default=6)
    parser.add_argument("--patchy", action="store_true",
                        help="patches of food with bare gaps, a quarter of the inflow")
    args = parser.parse_args()
    first, last = map(int, args.seeds.split("-"))
    binary = str(Path(args.binary).resolve())
    rng = random.Random(1)
    for arm in ("heritable", "scrambled"):
        jobs = [(binary, arm, s, args.minutes, args.patchy) for s in range(first, last + 1)]
        with ThreadPoolExecutor(args.jobs) as pool:
            seeds = [s for s in pool.map(run, jobs) if 0 < sum(a for _, a in s) < len(s)]
        total = sum(len(s) for s in seeds)
        kept = sum(a for s in seeds for _, a in s)
        print(f"{arm}: {len(seeds)} seeds, {kept} of {total} founder families alive")
        for name, trait in TRAITS.items():
            data = [([trait(t) for t, _ in s], [a for _, a in s]) for s in seeds]
            spread = mean(abs(v - mean(vs)) for vs, _ in data for v in vs)
            real = mean(gap(v, a) for v, a in data)
            extreme = sum(abs(mean(gap(v, rng.sample(a, len(a))) for v, a in data)) >= abs(real)
                          for _ in range(2000))
            print(f"  {name}: survivors minus lost {real:+.4f} "
                  f"(typical spread {spread:.4f}), p {(extreme + 1) / 2001:.4f}")


if __name__ == "__main__":
    main()
