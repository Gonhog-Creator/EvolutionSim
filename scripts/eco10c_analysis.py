"""ECO-10C: recheck the drag-survival association after the food fixes.

Parses REEF_BUDGET/REEF_TRACE one-minute reef_trial logs, exports the motion,
budget and family rows to CSV, and compares first-second drag per
animal-second between surviving and lost families:

- pooled paired comparison (every living family against every lost family,
  half credit for ties), as in the earlier first-second motion report;
- matched-group comparison within identical (founder_energy, births) pairs,
  reporting groups that cannot be matched.

Usage: python scripts/eco10c_analysis.py LOG [LOG ...]
Mode (open/closed) is inferred from each log filename.
"""
import csv
import io
import sys
from collections import defaultdict
from pathlib import Path

from eco10_summary import decode, rows_of


def families_from(path: Path):
    text = decode(path)
    mode = "closed" if "closed" in path.name else "open"
    # The observer prints motion rows without a header line; the field order
    # matches the println in reef_trial.
    motion_fields = ["seed", "root", "early_ticks", "size_sq", "speed_cube",
                     "early_drag", "resolved_drag", "clipped", "living", "expected_drag"]
    motion = {}
    budget = {}
    family = {}
    for header, row in rows_of(text, "motion"):
        rec = dict(zip(motion_fields, row[1:]))
        key = (mode, rec["seed"], int(rec["root"]))
        motion[key] = rec
    for header, row in rows_of(text, "budget"):
        rec = dict(zip(header[1:], row[1:]))
        key = (mode, rec["seed"], int(rec["root"]))
        budget[key] = rec
    for header, row in rows_of(text, "family"):
        rec = dict(zip(header[1:], row[1:]))
        key = (mode, rec["seed"], int(rec["root"]))
        family[key] = rec
    return motion, budget, family


def drag_rate(rec):
    return 60.0 * float(rec["early_drag"]) / float(rec["early_ticks"])


def paired_comparison(motion):
    groups = defaultdict(list)
    for key, rec in motion.items():
        groups[key[:2]].append((key, drag_rate(rec), int(rec["living"]) > 0))
    print("== Paired first-second drag, living versus lost ==")
    for (mode, seed), fams in sorted(groups.items()):
        living = [d for _, d, alive in fams if alive]
        lost = [d for _, d, alive in fams if not alive]
        if not living or not lost:
            print(f"  {mode} {seed}: no comparison (living={len(living)} lost={len(lost)})")
            continue
        wins = ties = 0
        for a in living:
            for b in lost:
                if a < b:
                    wins += 1
                elif a == b:
                    wins += 0.5
                    ties += 1
        total = len(living) * len(lost)
        print(
            f"  {mode} {seed}: living lower in {100 * wins / total:.1f}% of "
            f"{total} pairs (living n={len(living)}, lost n={len(lost)}, ties={ties})"
        )


def matched_groups(motion, family):
    groups = defaultdict(list)
    unmatched = []
    for key, rec in motion.items():
        fam = family.get(key)
        if fam is None:
            continue
        # Founder energy varies continuously; bucket it into 10-energy bins so
        # matching has statistical power, and match birth counts exactly.
        start = int(float(fam["founder_energy"]) // 10) * 10
        births = int(fam["births"])
        groups[(key[:2], start, births)].append((key, drag_rate(rec), int(rec["living"]) > 0))
    print("== Matched (founder_energy bin, births) groups ==")
    compared = living_lower = living_higher = 0
    for (mseed, start, births), fams in sorted(
        groups.items(), key=lambda item: (item[0][0][0], item[0][0][1], item[0][1], item[0][2])
    ):
        mode, seed = mseed
        living = [d for _, d, alive in fams if alive]
        lost = [d for _, d, alive in fams if not alive]
        if living and lost:
            compared += 1
            lm = sum(living) / len(living)
            dm = sum(lost) / len(lost)
            if lm < dm:
                living_lower += 1
            elif lm > dm:
                living_higher += 1
            print(
                f"  {mode} {seed} start=[{start},{start + 10}) births={births}: "
                f"living mean drag {lm:.3f} (n={len(living)}), "
                f"lost mean drag {dm:.3f} (n={len(lost)})"
            )
        else:
            unmatched.extend((mode, seed, key[2], start, births, alive) for key, _, alive in fams)
    print(
        f"  {compared} comparable groups: living lower in {living_lower}, "
        f"higher in {living_higher}; {len(unmatched)} unmatched families"
    )
    if unmatched:
        by_mode_seed = defaultdict(lambda: [0, 0])
        for mode, seed, _, _, _, alive in unmatched:
            by_mode_seed[(mode, seed)][0 if alive else 1] += 1
        for (mode, seed), (liv, los) in sorted(by_mode_seed.items()):
            print(f"    unmatched {mode} {seed}: {liv} living, {los} lost")


def budget_summary(budget):
    groups = defaultdict(list)
    for key, rec in budget.items():
        groups[key[:2]].append(rec)
    print("== Minute budget by survival (mean per family) ==")
    for (mode, seed), recs in sorted(groups.items()):
        living = [r for r in recs if int(r["living"]) > 0]
        lost = [r for r in recs if int(r["living"]) == 0]

        def mean(rows, col):
            return sum(float(r[col]) for r in rows) / len(rows) if rows else float("nan")

        print(
            f"  {mode} {seed}: living n={len(living)} "
            f"credited={mean(living, 'credited'):.0f} drag={mean(living, 'drag'):.0f} "
            f"maintenance={mean(living, 'maintenance'):.0f} "
            f"endowed={mean(living, 'endowed'):.0f} overhead={mean(living, 'overhead'):.0f} | "
            f"lost n={len(lost)} "
            f"credited={mean(lost, 'credited'):.0f} drag={mean(lost, 'drag'):.0f} "
            f"maintenance={mean(lost, 'maintenance'):.0f} "
            f"endowed={mean(lost, 'endowed'):.0f} overhead={mean(lost, 'overhead'):.0f}"
        )


def intake_matched(motion, budget):
    groups = defaultdict(list)
    for key, rec in motion.items():
        bud = budget.get(key)
        if bud is None:
            continue
        # Credited intake is continuous; bucket into 20-energy bins.
        credited = int(float(bud["credited"]) // 20) * 20
        groups[(key[:2], credited)].append((key, drag_rate(rec), int(rec["living"]) > 0))
    print("== Matched (credited-intake bin) groups ==")
    compared = living_lower = living_higher = 0
    for (mseed, credited), fams in sorted(
        groups.items(), key=lambda item: (item[0][0][0], item[0][0][1], item[0][1])
    ):
        mode, seed = mseed
        living = [d for _, d, alive in fams if alive]
        lost = [d for _, d, alive in fams if not alive]
        if living and lost:
            compared += 1
            lm = sum(living) / len(living)
            dm = sum(lost) / len(lost)
            if lm < dm:
                living_lower += 1
            elif lm > dm:
                living_higher += 1
            print(
                f"  {mode} {seed} credited=[{credited},{credited + 20}): "
                f"living mean drag {lm:.3f} (n={len(living)}), "
                f"lost mean drag {dm:.3f} (n={len(lost)})"
            )
    print(
        f"  {compared} comparable groups: living mean drag lower in {living_lower}, "
        f"higher in {living_higher}"
    )


def export(rows, kind, fields):
    out = Path("experiments/reef") / f"eco10c_{kind}.csv"
    with out.open("w", newline="") as fh:
        writer = csv.DictWriter(fh, fieldnames=fields, extrasaction="ignore")
        writer.writeheader()
        writer.writerows(rows)
    print(f"wrote {out} ({len(rows)} rows)")


def main(paths):
    motion, budget, family = {}, {}, {}
    for p in map(Path, paths):
        m, b, f = families_from(p)
        motion.update(m)
        budget.update(b)
        family.update(f)
    if not motion:
        print("no motion rows found")
        return 1
    motion_fields = ["mode", "seed", "root", "early_ticks", "size_sq", "speed_cube",
                     "early_drag", "resolved_drag", "clipped", "living", "expected_drag"]
    budget_fields = ["mode", "seed", "root", "animal_ticks", "credited", "drag",
                     "maintenance", "endowed", "overhead", "living"]
    family_fields = ["mode"] + list(next(iter(family.values())).keys())
    export([{"mode": k[0], **v} for k, v in sorted(motion.items())], "motion", motion_fields)
    export([{"mode": k[0], **v} for k, v in sorted(budget.items())], "budget", budget_fields)
    export([{"mode": k[0], **v} for k, v in sorted(family.items())], "family", family_fields)
    paired_comparison(motion)
    matched_groups(motion, family)
    intake_matched(motion, budget)
    budget_summary(budget)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
