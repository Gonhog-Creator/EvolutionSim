"""Does swimming improve in a generated ocean? Real energy, jointed bodies.

heritable  animals swim with their own gait genes
scrambled  gait genes mutate and pass on, but each animal swims with a
           stranger's, so nothing can select them

Primary test, fixed before the run: mean still-water speed coded by the genes
of living animals born in the ocean, heritable against scrambled, paired by
seed, two-sided sign test. New founders keep arriving with random genes, so
they are left out. The other rows are secondary.

`sight` and `scent` say whether each brain turns its own body toward food at
one side, above zero, or away.

`links`, `slender` and `fin` came with bodies of any length (`body_plans_hour.csv`).
Every founder starts with three links. Copies and losses are equally likely, so
the scrambled arm shows where chance alone leads. For that run the primary test,
fixed beforehand, is the mean number of links of living animals born there.
Slender is length over the cube root of volume.

`limbs` (`limbs_hour.csv`) counts pairs of limbs. No founder has any. For that
run the primary test, fixed beforehand, is the mean number of pairs on living
animals born there. `reach` is their length and `limbed` the share with any. About `sight` and `scent`: In the scrambled arm the body that a genome
codes is not the one its brain drives, so brain and stroke cannot fit together.

    python ocean_adaptation.py TEST_BINARY OUTPUT.csv [--minutes 30]
"""
import argparse
import csv
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
from statistics import mean, median

from adaptation import sign_test

ARMS = ("heritable", "scrambled")
FIELDS = ("arm", "seed", "minutes", "animals", "born_here", "deepest", "births",
          "founder_speed", "speed", "founder_cost", "cost", "parent_gap",
          "founder_sight", "sight", "founder_scent", "scent",
          "links", "fewest", "most", "founder_slender", "slender", "founder_fin", "fin",
          "limbs", "reach", "limbed")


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
    # swim, seed, id, generation, children, alive, speed, cost, sight, scent,
    # links, slender, fin, limbs, reach
    data = [(int(r[3]), int(r[4]), int(r[5]), *map(float, r[6:])) for r in rows]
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
                parent_gap=average(parents) - average(others) if parents else "",
                founder_sight=average([d[5] for d in founders]),
                sight=average([d[5] for d in here]),
                founder_scent=average([d[6] for d in founders]),
                scent=average([d[6] for d in here]),
                links=average([d[7] for d in here]),
                fewest=min((d[7] for d in here), default=""),
                most=max((d[7] for d in here), default=""),
                founder_slender=average([d[8] for d in founders]),
                slender=average([d[8] for d in here]),
                founder_fin=average([d[9] for d in founders]),
                fin=average([d[9] for d in here]),
                limbs=average([d[10] for d in here]),
                reach=average([d[11] for d in here]),
                limbed=average([float(d[10] > 0) for d in here]))


def report(rows):
    at = {(r["arm"], r["seed"]): r for r in rows}
    seeds = sorted({r["seed"] for r in rows})
    for arm in ARMS:
        group = [at[arm, s] for s in seeds]
        print(f"{arm}: median animals {median(r['animals'] for r in group)}, "
              f"births {median(r['births'] for r in group)}, "
              f"deepest {median(r['deepest'] for r in group)}")
        for now, first in (("speed", "founder_speed"), ("cost", "founder_cost"),
                           ("sight", "founder_sight"), ("scent", "founder_scent"),
                           ("slender", "founder_slender"), ("fin", "founder_fin")):
            pairs = [(r[now], r[first]) for r in group if r[now] != ""]
            print(f"  {now}: founders {mean(b for _, b in pairs):.4f}, living "
                  f"descendants {mean(a for a, _ in pairs):.4f}; "
                  f"{sign_test([a - b for a, b in pairs])}")
        links = [r["links"] for r in group if r["links"] != ""]
        print(f"  links: founders 3, living descendants {mean(links):.3f}, from "
              f"{min(r['fewest'] for r in group if r['links'] != ''):.0f} to "
              f"{max(r['most'] for r in group if r['links'] != ''):.0f}; "
              f"{sign_test([v - 3 for v in links])}")
        for key in ("limbs", "limbed", "reach"):
            values = [r[key] for r in group if r[key] != ""]
            print(f"  {key}: living descendants {mean(values):.3f}")
        gaps = [r["parent_gap"] for r in group if r["parent_gap"] != ""]
        print(f"  founders that bred minus the rest, speed: {mean(gaps):.4f}; "
              f"{sign_test(gaps)}")
    for key in ("limbs", "limbed", "reach", "links", "slender", "fin", "speed", "cost", "sight", "scent", "animals", "births", "deepest"):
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
    # Every ocean is written as it ends, and a rerun does only what is missing.
    rows = []
    if os.path.exists(args.output):
        with open(args.output, newline="") as f:
            rows = [{k: v if k == "arm" or v == "" else float(v) for k, v in r.items()}
                    for r in csv.DictReader(f)]
        if any(r["minutes"] != args.minutes for r in rows):
            raise SystemExit(f"{args.output} holds runs of another length")
    done = {(r["arm"], int(r["seed"])) for r in rows}
    jobs = [j for j in jobs if (j[1], j[2]) not in done]
    with open(args.output, "a", newline="") as f, ThreadPoolExecutor(args.jobs) as pool:
        writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
        if not rows:
            writer.writeheader()
        for task in as_completed([pool.submit(run, j) for j in jobs]):
            rows.append(task.result())
            writer.writerow(rows[-1])
            f.flush()
    report(rows)


if __name__ == "__main__":
    main()
