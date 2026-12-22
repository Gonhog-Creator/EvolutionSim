"""Compare first-second drag without matching on later births or food intake."""
import csv
from collections import defaultdict
from pathlib import Path
import sys


def load(path):
    data = {}
    with path.open(encoding="utf-8-sig", newline="") as stream:
        for row in csv.DictReader(stream):
            key = row["mode"], int(row["seed"]), int(row["root"])
            if key in data:
                raise ValueError(f"duplicate family {key}")
            data[key] = row
    return data


def analyze(folder):
    motion, family, budget = (load(folder / f"eco10c_{name}.csv")
                              for name in ("motion", "family", "budget"))
    if not motion or motion.keys() != family.keys() or family.keys() != budget.keys():
        raise ValueError("incomplete family joins")
    groups = defaultdict(list)
    for key, row in motion.items():
        if len({table[key]["living"] for table in (motion, family, budget)}) != 1:
            raise ValueError(f"inconsistent census {key}")
        groups[key[:2]].append(key)
    for (mode, seed), keys in sorted(groups.items()):
        if {k[2] for k in keys} != set(range(1, 65)):
            raise ValueError(f"missing original families {mode} {seed}")
        alive = [k for k in keys if int(motion[k]["living"])]
        lost = [k for k in keys if not int(motion[k]["living"])]
        def credit_rate(cohort):
            ticks = sum(int(budget[k]["animal_ticks"]) for k in cohort)
            return round(60 * sum(float(budget[k]["credited"]) for k in cohort) / ticks, 5) if ticks else ""
        for width in (5, 10, 20):
            def match_key(k):
                return int(motion[k]["early_ticks"]), int(float(family[k]["founder_energy"]) // width)
            matched = set()
            scores = []
            for a in alive:
                for b in lost:
                    if match_key(a) != match_key(b):
                        continue
                    matched.update((a, b))
                    x, y = (float(motion[k]["early_drag"]) for k in (a, b))
                    scores.append(int(x < y) + 0.5 * (x == y))
            yield (mode, seed, width, len(alive), len(matched.intersection(alive)),
                   len(matched.intersection(lost)), len(keys) - len(matched),
                   len(scores), sum(scores), credit_rate(alive), credit_rate(lost))


if __name__ == "__main__":
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("mode seed energy_bin alive matched_alive matched_lost unmatched pairs living_lower_score living_credit_rate lost_credit_rate".split())
    writer.writerows(analyze(Path(__file__).resolve().parents[1] / "experiments" / "reef"))
