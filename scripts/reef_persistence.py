"""Compare complete 30-minute reef trials and initial-family feeding outcomes.

Use legacy-open.log and legacy-closed.log for the pre-sensor control, and
open.log and closed.log for the treatment. Each file must cover all seeds.
"""
import argparse
import csv
from pathlib import Path
from statistics import median
import sys

from eco10_summary import SEEDS, decode, rows_of


def records(text, kind, seed, key, count):
    indexed = {}
    for header, row in rows_of(text, kind):
        if row[1] != seed:
            continue
        if not header or len(header) != len(row):
            raise ValueError(f"malformed {kind} row for {seed}")
        data = dict(zip(header, row))
        index = int(data[key])
        if index in indexed:
            raise ValueError(f"duplicate {kind} {seed} {index}")
        indexed[index] = data
    if set(indexed) != set(range(1, count + 1)):
        raise ValueError(f"incomplete {kind} rows for {seed}")
    return indexed


def feeding(families):
    group = list(families)
    bites = []
    for family in group:
        first = family["first_bite_s"]
        if bool(first) != (int(family["feeding_ticks"]) > 0):
            raise ValueError("inconsistent first bite and feeding ticks")
        if first:
            seconds = float(first)
            if not 0 < seconds <= 1800.001:
                raise ValueError("invalid first bite time")
            bites.append(seconds)
    return len(group) - len(bites), round(median(bites), 6) if bites else ""


def summarize(text, sensor, mode):
    if "test result: ok. 1 passed" not in text:
        raise ValueError("missing successful trial completion")
    for seed in SEEDS:
        minutes = records(text, "reef", seed, "minute", 30)
        families = records(text, "family", seed, "root", 64)
        surviving = [f for f in families.values() if int(f["living"]) > 0]
        lost = [f for f in families.values() if int(f["living"]) == 0]
        if len(surviving) != int(minutes[30]["original_roots"]):
            raise ValueError(f"family counts differ on {seed}")
        for row in minutes.values():
            n = int(row["animals"])
            imports = int(row["new_founders"])
            if mode == "closed" and imports:
                raise ValueError("closed reef contains new animal founders")
            if n + int(row["deaths"]) != 64 + int(row["offspring"]) + imports:
                raise ValueError("unbalanced population")
        result = [sensor, mode, seed]
        for minute in (10, 30):
            result.extend(minutes[minute][field] for field in
                          ("animals", "original_roots", "new_founders", "starved"))
        result.append(sum(int(row["animals"]) >= 300 for row in minutes.values()))
        if sensor == "fraction":
            result.extend(feeding(surviving))
            result.extend(feeding(lost))
        else:
            result.extend([""] * 4)
        yield result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    rows = []
    for sensor, prefix in (("legacy", "legacy-"), ("fraction", "")):
        for mode in ("open", "closed"):
            path = args.folder / f"{prefix}{mode}.log"
            rows.extend(summarize(decode(path), sensor, mode))
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("sensor mode seed animals10 roots10 imports10 starved10 animals30 roots30 imports30 starved30 samples_at_cap surviving_never_fed surviving_median_first_s lost_never_fed lost_median_first_s".split())
    writer.writerows(rows)


if __name__ == "__main__":
    main()
