"""Collect headless reef logs. Run with Python 3.10+, no local model needed."""
import csv
import statistics
import sys
from pathlib import Path

def read_trial(path):
    raw = Path(path).read_bytes()
    text = raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig")
    if "test result: ok. 1 passed" not in text:
        raise ValueError(f"missing successful trial in {path}")
    rows = list(csv.DictReader(s for s in text.splitlines() if s.startswith("reef,")))
    if not rows:
        raise ValueError("missing reef rows")
    return rows

def main():
    if len(sys.argv) != 5:
        sys.exit("reef_report.py control.log open.log closed.log results.csv")
    runs = dict(zip(("control", "open", "closed"), map(read_trial, sys.argv[1:4])))
    keys = [(r["seed"], r["minute"]) for r in runs["open"]]
    if len(set(keys)) != len(keys) or any([(r["seed"], r["minute"]) for r in rows] != keys for rows in runs.values()):
        raise ValueError("unmatched observations")
    with Path(sys.argv[4]).open("w", newline="", encoding="utf8") as out:
        writer = csv.DictWriter(out, fieldnames=["condition", *list(runs["open"][0])[1:]], lineterminator="\n")
        writer.writeheader()
        for condition, rows in runs.items():
            for r in rows:
                r.pop("reef")
                writer.writerow(dict(condition=condition, **r))
            print(condition, "mean us", round(statistics.mean(int(r["mean_us"]) for r in rows)), "max minute p95 us", max(int(r["p95_us"]) for r in rows))
            for seed in sorted({r["seed"] for r in rows}, key=int):
                series = [r for r in rows if r["seed"]==seed]
                last = series[-1]
                lost = next((r["minute"] for r in series if not int(r["original_roots"])), "-")
                print(seed, "first zero roots", lost, "final animals, offspring, generation, founders, starvation, age, combat", *(last.get(k,"-") for k in "animals offspring deepest new_founders starved aged combat".split()))

if __name__=="__main__":
    main()
