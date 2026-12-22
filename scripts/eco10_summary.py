"""Summarize ECO-10 reef trial logs (10/30-minute open/closed family persistence).

Reads the UTF-16/UTF-8 trial logs written by scripts/run_eco10.ps1, checks that
repeat invocations of the same trial agree (determinism evidence), and prints
per-seed persistence summaries plus family-audit feeding totals.

Usage: python scripts/eco10_summary.py logs/eco10
"""
import csv
import io
import sys
from collections import defaultdict
from pathlib import Path

SEEDS = ("42", "777", "2026")


def decode(path: Path) -> str:
    raw = path.read_bytes()
    # The runner writes a UTF-8 header line, then appends the trial's stdout
    # as UTF-16LE. Locate the aligned start of the UTF-16 payload.
    marker = b"r\x00u\x00n\x00n\x00i\x00n\x00g\x00"
    idx = raw.find(marker)
    if idx >= 0:
        return raw[idx:].decode("utf-16-le", errors="replace")
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return raw.decode("utf-16")
    return raw.decode("utf-8", errors="replace")


def rows_of(text: str, kind: str):
    rdr = csv.reader(io.StringIO(text))
    header = None
    for row in rdr:
        if not row or row[0] != kind:
            continue
        if len(row) > 1 and row[1] in ("seed", "root"):
            header = row
            continue
        yield header, row


def main(folder: Path) -> int:
    ok = True
    for minutes in (10, 30):
        for mode in ("open", "closed"):
            logs = sorted(folder.glob(f"{mode}-{minutes}-*.log"))
            if not logs:
                continue
            texts = [decode(p) for p in logs]
            # Determinism: every repeat must produce identical reef rows.
            def reef_rows(text):
                out = []
                for _, r in rows_of(text, "reef"):
                    r = list(r)
                    del r[13:15]  # mean and p95 timing vary across processes
                    out.append(r)
                return out
            base = reef_rows(texts[0])
            for path, text in zip(logs[1:], texts[1:]):
                if reef_rows(text) != base:
                    print(f"DIFF {mode}-{minutes}: {path.name} differs from {logs[0].name}")
                    ok = False
            per_seed = defaultdict(list)
            for _, row in rows_of(texts[0], "reef"):
                per_seed[row[1]].append(row)
            print(f"== {mode} {minutes} min ({len(logs)} identical copies) ==")
            for seed in SEEDS:
                rows = per_seed.get(seed)
                if not rows:
                    continue
                last = rows[-1]
                # reef,seed,minute,animals,original_roots,offspring,deepest,deaths,
                # plants,buds,food,nutrients,mean_thermal,mean_us,p95_us,
                # new_founders,starved,aged,combat
                print(
                    f"  seed {seed}: minute {last[2]} animals={last[3]} "
                    f"original_roots={last[4]} offspring={last[5]} deepest={last[6]} "
                    f"new_founders={last[15]} starved={last[16]} aged={last[17]} "
                    f"combat={last[18]}"
                )
            # Family audit totals from the first copy.
            fam_header = None
            totals = defaultdict(float)
            counts = defaultdict(int)
            for header, row in rows_of(texts[0], "faudit"):
                fam_header = header
                if row[1] in SEEDS:
                    counts[row[1]] += 1
                    for name, value in zip(header[3:], row[3:]):
                        totals[(row[1], name)] += float(value)
            if fam_header:
                cols = ["observed", "attempts", "ingestions", "missed_attempts",
                        "energy_credited", "energy_overflow", "food_microbe", "food_tile"]
                for seed in SEEDS:
                    if counts[seed]:
                        parts = [f"{name}={totals[(seed, name)]:.0f}" for name in cols]
                        print(f"  faudit {seed}: families={counts[seed]} " + " ".join(parts))
    return 0 if ok else 1


if __name__ == "__main__":
    folder = Path(sys.argv[1] if len(sys.argv) > 1 else "logs/eco10")
    raise SystemExit(main(folder))
