"""Compare quiet-minute founding on and off across held-out seeds.

python experiments/reef/persistence/heldout.py OUTPUT.csv [--jobs N]

Runs ten simulated minutes of the open reef per seed and arm, one process
each. The six reference seeds run with the rule off only, to check that the
default game still matches supply.csv.
"""
import argparse
import csv
import json
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from math import comb
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HELD_OUT = range(201, 225)  # The interval and quiet-minute trials used 101.
REFERENCE = (42, 777, 2026, 7, 99, 31337)
FIELDS = ("seed", "rule", "animals", "initial_animals", "later_animals",
          "initial_roots", "new_founders", "starved", "initial_starved_per_animal_minute",
          "minutes_at_cap", "mean_us")


def build():
    out = subprocess.run(
        ["cargo", "test", "--locked", "--release", "--lib", "--no-run",
         "--message-format=json"], cwd=REPO, check=True, stdout=subprocess.PIPE, text=True,
        encoding="utf8").stdout
    paths = [d["executable"] for d in map(json.loads, out.splitlines())
             if d.get("executable") and "lib" in d["target"]["kind"]]
    assert len(paths) == 1, paths
    return paths[0]


def trial(binary, seed, rule):
    env = {k: v for k, v in os.environ.items() if not k.startswith("REEF_")}
    env.update(REEF_SEEDS=str(seed), REEF_MINUTES="10", REEF_CLOSED="0",
               REEF_SUPPLEMENTAL=str(int(rule)))
    out = subprocess.run([binary, "reef_trial", "--ignored", "--nocapture"], cwd=REPO,
                         env=env, check=True, capture_output=True, text=True,
                         encoding="utf8").stdout
    lines = [line.split(",") for line in out.splitlines()]

    def table(kind):
        header = next(r for r in lines if r[:2] == [kind, "seed"])
        return [dict(zip(header, r)) for r in lines if r[:2] == [kind, str(seed)]]

    reef, families, audits = table("reef"), table("family"), table("faudit")
    assert len(reef) == 10 and len(families) == len(audits) == 64
    last = {k: int(reef[-1][k]) for k in ("animals", "original_roots", "new_founders", "starved")}
    initial = sum(int(r["living"]) for r in families)
    starved = sum(int(r["starved"]) for r in families)
    ticks = sum(int(r["observed"]) for r in audits)
    return dict(zip(FIELDS, (
        seed, "on" if rule else "off", last["animals"], initial, last["animals"] - initial,
        last["original_roots"], last["new_founders"], last["starved"],
        round(starved / (ticks / 3600), 4),
        sum(int(r["animals"]) >= 300 for r in reef),
        round(sum(int(r["mean_us"]) for r in reef) / 10))))


def sign_test(up, down):
    n = up + down
    return min(1, 2 * sum(comb(n, k) for k in range(min(up, down) + 1)) / 2 ** n)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument("--jobs", type=int, default=10)
    args = parser.parse_args()
    binary = build()
    jobs = [(s, r) for s in HELD_OUT for r in (False, True)] + [(s, False) for s in REFERENCE]
    with ThreadPoolExecutor(args.jobs) as pool:
        repeat = pool.submit(trial, binary, HELD_OUT[0], True)
        rows = list(pool.map(lambda job: trial(binary, *job), jobs))
        again = repeat.result()
    first = next(r for r in rows if (r["seed"], r["rule"]) == (HELD_OUT[0], "on"))
    assert {**first, "mean_us": 0} == {**again, "mean_us": 0}, "repeat run differs"

    with open(HERE / "supply.csv", newline="") as f:
        published = {int(r["seed"]): (int(r["arrived"]), int(r["initial_living"]),
                                      int(r["later_living"]))
                     for r in csv.DictReader(f) if r["mode"] == "open"}
    for r in rows:
        if r["seed"] in REFERENCE:
            now = (r["new_founders"], r["initial_animals"], r["later_animals"])
            print(f"reference {r['seed']}: now {now} published {published[r['seed']]}")
    with args.output.open("w", newline="") as f:
        writer = csv.DictWriter(f, FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    pairs = [(next(r for r in rows if (r["seed"], r["rule"]) == (s, "off")),
              next(r for r in rows if (r["seed"], r["rule"]) == (s, "on"))) for s in HELD_OUT]
    for key in FIELDS[2:]:
        diffs = [b[key] - a[key] for a, b in pairs]
        up, down = sum(d > 0 for d in diffs), sum(d < 0 for d in diffs)
        print(f"{key}: off {sum(a[key] for a, _ in pairs):.4g} on "
              f"{sum(b[key] for _, b in pairs):.4g} median change {median(diffs):.4g} "
              f"up {up} down {down} sign p {sign_test(up, down):.3f}")


if __name__ == "__main__":
    main()
