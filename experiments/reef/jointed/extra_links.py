"""What are extra body links good for? Bodies of four lengths share each ocean.

Every animal gets its own body with one link less, unchanged, with one link
copied or with three copied, drawn from its ID. Weight is the same for all. Its
own genes pass on unchanged, so the draw is independent of family.

Primary test, fixed before the run: food eaten per second of life by animals
with one copied link against unchanged ones, paired by ocean, two-sided sign
test. The other rows are secondary.

    python extra_links.py TEST_BINARY OUTPUT.csv [--minutes 20]
"""
import argparse
import csv
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import mean, median

from adaptation import sign_test

EXTRA = (-1, 0, 1, 3)
FIELDS = ("seed", "minutes", "extra", "animals", "seconds", "eaten_per_s",
          "travel_per_s", "work_per_s", "speed", "life", "children")


def run(job):
    binary, seed, minutes = job
    env = dict(os.environ, SEED=str(seed), MINUTES=str(minutes), LINKS="1",
               JOINTED="1", ENERGY="1", CURRENTS="0", MICROBES="0")
    out = subprocess.run(
        [binary, "--exact", "--ignored", "--nocapture", "steer_trial::steer_trial"],
        env=env, capture_output=True, text=True, encoding="utf8")
    if out.returncode:
        raise RuntimeError(f"{seed}: {out.stdout[-500:]} {out.stderr[-500:]}")
    lines = [r.split(",") for r in out.stdout.splitlines() if r.startswith("steer,")]
    animals = [dict(zip(lines[0], r)) for r in lines[1:]]
    rows = []
    for extra in EXTRA:
        group = [a for a in animals if int(a["extra"]) == extra and float(a["seconds"]) > 0]
        time = sum(float(a["seconds"]) for a in group)
        per_second = lambda key: round(sum(float(a[key]) for a in group) / time, 5)
        rows.append(dict(
            seed=seed, minutes=minutes, extra=extra, animals=len(group),
            seconds=round(time, 1), eaten_per_s=per_second("eaten"),
            travel_per_s=per_second("travel"),
            work_per_s=round(mean(float(a["cost"]) for a in group), 5),
            speed=round(mean(abs(float(a["speed"])) for a in group), 5),
            life=round(time / len(group), 2),
            children=round(mean(int(a["children"]) for a in group), 4)))
    return rows


def report(rows):
    at = {(r["seed"], r["extra"]): r for r in rows}
    seeds = sorted({r["seed"] for r in rows})
    for key in FIELDS[5:]:
        print(f"{key}: " + ", ".join(
            f"{e:+d} {median(at[s, e][key] for s in seeds):.4f}" for e in EXTRA))
        for extra in (-1, 1, 3):
            print(f"  {extra:+d} against own: "
                  + sign_test([at[s, extra][key] - at[s, 0][key] for s in seeds]))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("output")
    parser.add_argument("--minutes", type=int, default=20)
    parser.add_argument("--seeds", default="601-624")
    parser.add_argument("--jobs", type=int, default=6)
    args = parser.parse_args()
    first, last = map(int, args.seeds.split("-"))
    binary = str(Path(args.binary).resolve())
    jobs = [(binary, seed, args.minutes) for seed in range(first, last + 1)]
    rows = []
    with open(args.output, "w", newline="") as f, ThreadPoolExecutor(args.jobs) as pool:
        writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
        writer.writeheader()
        for group in pool.map(run, jobs):
            rows += group
            writer.writerows(group)
            f.flush()
    report(rows)


if __name__ == "__main__":
    main()
