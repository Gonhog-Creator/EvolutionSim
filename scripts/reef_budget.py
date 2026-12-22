"""Export a complete one-minute REEF_BUDGET log. Writes family totals to stdout."""
import csv
from pathlib import Path
import sys

from eco10_summary import SEEDS, decode
from reef_persistence import records


def extract(text):
    if "test result: ok. 1 passed" not in text:
        raise ValueError("incomplete reef run")
    for seed in SEEDS:
        reef = records(text, "reef", seed, "minute", 1)[1]
        families = records(text, "budget", seed, "root", 64)
        alive = sum(int(row["living"]) > 0 for row in families.values())
        if alive != int(reef["original_roots"]):
            raise ValueError(f"seed {seed}: inconsistent surviving family count")
        for row in families.values():
            del row["budget"]
            yield row


if __name__ == "__main__":
    rows = list(extract(decode(Path(sys.argv[1]))))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
