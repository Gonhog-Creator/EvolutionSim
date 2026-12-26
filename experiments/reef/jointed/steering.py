"""Does steering, a good stroke or both raise the number of young?

Every animal in a generated ocean draws a movement rule and a stroke from its
own ID, so all arms share the same water and food.

move   own    the animal's brain drives its muscles
       limp   muscles relaxed
       food   steers toward the nearest food it can see
       scent  steers up the slope of dissolved food
stroke own    inherited
       good   the fastest head-first swimmer among 2,000 random genomes

Half the animals in every arm also keep their mouth open. The CSV pools them.

    python steering.py run TEST_BINARY OUTPUT.csv --nerves paired
    python steering.py report OUTPUT.csv
"""
import argparse
import csv
import os
import subprocess
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

SEEDS = (7, 42, 99, 314, 1001, 2024)
FIELDS = ("nerves", "seed", "move", "stroke", "lives", "seconds", "eaten",
          "travel", "children")


def run(binary, seed, minutes):
    env = dict(os.environ, SEED=str(seed), MINUTES=str(minutes), JOINTED="1",
               ENERGY="1", CURRENTS="0", MICROBES="0")
    out = subprocess.run(
        [binary, "--exact", "--ignored", "--nocapture", "steer_trial::steer_trial"],
        env=env, capture_output=True, text=True, encoding="utf8")
    if out.returncode:
        raise RuntimeError(f"{seed}: {out.stdout[-500:]} {out.stderr[-500:]}")
    return out.stdout


def pool(text, nerves):
    lines = [r.split(",") for r in text.splitlines() if r.startswith("steer,")]
    arms = defaultdict(lambda: [0, 0.0, 0.0, 0.0, 0])
    for line in lines[1:]:
        life = dict(zip(lines[0], line))
        arm = arms[int(life["seed"]), life["move"], life["gait"]]
        arm[0] += 1
        for i, key in enumerate(("seconds", "eaten", "travel"), 1):
            arm[i] += float(life[key])
        arm[4] += int(life["children"])
    return [dict(zip(FIELDS, (nerves, *key, *(round(v, 2) for v in arm))))
            for key, arm in sorted(arms.items())]


def report(rows):
    arms = defaultdict(lambda: defaultdict(float))
    for row in rows:
        for key in FIELDS[4:]:
            arms[row["nerves"], row["stroke"], row["move"]][key] += float(row[key])
    print("nerves,stroke,move,lives,eaten_per_s,travel_per_s,young_per_life")
    for key, a in arms.items():
        print(*key, int(a["lives"]), f"{a['eaten'] / a['seconds']:.3f}",
              f"{a['travel'] / a['seconds']:.2f}", f"{a['children'] / a['lives']:.3f}",
              sep=",")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=("run", "report"))
    parser.add_argument("paths", nargs="+")
    parser.add_argument("--nerves", default="paired")
    parser.add_argument("--minutes", type=int, default=20)
    args = parser.parse_args()
    if args.command == "run":
        binary, output = str(Path(args.paths[0]).resolve()), args.paths[1]
        with ThreadPoolExecutor(6) as jobs:
            texts = jobs.map(lambda seed: run(binary, seed, args.minutes), SEEDS)
            rows = [row for text in texts for row in pool(text, args.nerves)]
        with open(output, "w", newline="") as f:
            writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
    else:
        with open(args.paths[0], newline="") as f:
            rows = list(csv.DictReader(f))
    report(rows)


if __name__ == "__main__":
    main()
