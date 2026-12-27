"""What does an ocean with every realistic rule on have that early life had?

A description, not a test: no version is compared with another, so there are no
p-values. Jointed bodies, real energy, heritable microbes and currents are on.

Income is energy that animals took in, split by source. Newcomers are animals
made from a microbe with a random genome. `gift` is the energy they came with.

    python milestones.py run TEST_BINARY OUTPUT.csv [--seeds 801-812]
    python milestones.py report OUTPUT.csv
"""
import argparse
import csv
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
from statistics import median

FIELDS = ("seed", "minutes", "animals", "families", "lives", "newcomers",
          "bred", "deepest", "tiles", "microbes", "buds", "meat", "gift",
          "strikes", "muscles", "carcasses", "starved", "aged", "killed",
          "small", "large")


def run(binary, seed, minutes):
    env = dict(os.environ, SEED=str(seed), MINUTES=str(minutes), JOINTED="1",
               ENERGY="1", CURRENTS="1", TIDES="1", MICROBES="1")
    out = subprocess.run(
        [binary, "--exact", "--ignored", "--nocapture", "life_trial::life_trial"],
        env=env, capture_output=True, text=True, encoding="utf8")
    if out.returncode:
        raise RuntimeError(f"{seed}: {out.stdout[-500:]} {out.stderr[-500:]}")
    rows = [line.split(",") for line in out.stdout.splitlines()]
    last = [r for r in rows if r[0] == "minute" and r[1] == str(seed)][-1]
    lives = [r for r in rows if r[0] == "life" and r[1] == str(seed)]
    deaths = next(r for r in rows if r[0] == "deaths")
    flow = {(r[2], r[3]): float(r[4]) for r in rows if r[0] == "flow"}
    animal = lambda *causes: round(sum(abs(flow.get(("Animal", c), 0)) for c in causes))
    sizes = sorted(float(r[5]) for r in lives if r[14] == "1") or [0]
    # Animals that lived long enough to have had the chance to breed.
    grown = [r for r in lives if float(r[10]) >= 60]
    return dict(
        seed=seed, minutes=minutes, animals=last[3], families=last[4],
        lives=len(lives), newcomers=sum(r[3] == "0" for r in lives),
        bred=round(sum(int(r[13]) > 0 for r in grown) / max(1, len(grown)), 3),
        deepest=max(int(r[3]) for r in lives), tiles=animal("tiles"),
        microbes=animal("microbes"), buds=animal("buds"), meat=animal("meat"),
        gift=animal("founder"), strikes=animal("attack", "neural attack"),
        muscles=animal("muscles"),
        carcasses=round(flow.get(("Meat", "carcass"), 0)),
        starved=deaths[2], aged=deaths[3], killed=deaths[4],
        small=sizes[len(sizes) // 20], large=sizes[-1 - len(sizes) // 20])


def report(rows):
    rows = [{k: float(v) for k, v in r.items()} for r in rows]
    for r in rows:
        income = r["tiles"] + r["microbes"] + r["buds"] + r["meat"]
        for key in ("tiles", "microbes", "buds", "meat"):
            r[key + " share"] = r[key] / income
        died = r["starved"] + r["aged"] + r["killed"]
        for key in ("starved", "aged", "killed"):
            r[key + " share"] = r[key] / died
        r["newcomer share"] = r["newcomers"] / r["lives"]
        r["gift per income"] = r["gift"] / income
        r["meat per strike energy"] = r["meat"] / max(1, r["strikes"])
        r["flesh eaten"] = r["meat"] / max(1, r["carcasses"])
        r["size spread"] = r["large"] / max(0.01, r["small"])
    print(f"{len(rows)} oceans: median (lowest to highest)")
    for key in rows[0]:
        values = [r[key] for r in rows]
        print(f"  {key}: {median(values):.3f} ({min(values):.3f} to {max(values):.3f})")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=("run", "report"))
    parser.add_argument("paths", nargs="+")
    parser.add_argument("--minutes", type=int, default=30)
    parser.add_argument("--seeds", default="801-812")
    parser.add_argument("--jobs", type=int, default=6)
    args = parser.parse_args()
    if args.command == "run":
        binary, output = str(Path(args.paths[0]).resolve()), Path(args.paths[1])
        first, last = map(int, args.seeds.split("-"))
        done = set()
        if output.exists():  # Go on where a stopped run ended.
            with output.open(newline="") as f:
                done = {int(r["seed"]) for r in csv.DictReader(f)}
        with output.open("a", newline="") as f, ThreadPoolExecutor(args.jobs) as pool:
            writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
            if not done:
                writer.writeheader()
            jobs = [pool.submit(run, binary, seed, args.minutes)
                    for seed in range(first, last + 1) if seed not in done]
            for job in as_completed(jobs):
                writer.writerow(job.result())
                f.flush()
        args.paths = [str(output)]
    with open(args.paths[0], newline="") as f:
        report(list(csv.DictReader(f)))


if __name__ == "__main__":
    main()
