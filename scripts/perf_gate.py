#!/usr/bin/env python3
"""P5-6 perf regression gate.

Compares criterion results for `sim_step` against a baseline and fails
(exit 1) when any benchmark's median regresses by more than REGRESSION_PCT.

Two modes:

  # CI: same-runner comparison. The job benches the current commit with
  # `--save-baseline current`, checks out main, benches it with
  # `--save-baseline main`, then:
  python3 scripts/perf_gate.py --baseline-name main --result-name current

  # Local: compare the last `cargo bench` run (criterion's `new/`) against
  # the committed baselines in benches/baseline/ (Apple M4 reference):
  python3 scripts/perf_gate.py

Refresh committed baselines after an intentional perf change:
    cargo bench --bench sim_step -- --save-baseline main
    cp target/criterion/sim_step/update/*/main/estimates.json \\
       <matching path under benches/baseline/sim_step/update/>
"""

import argparse
import json
import sys
from pathlib import Path

REGRESSION_PCT = 0.20
BASELINE_DIR = Path("benches/baseline/sim_step/update")
RESULTS_DIR = Path("target/criterion/sim_step/update")


def median_ns(path: Path) -> float:
    with open(path) as f:
        return json.load(f)["median"]["point_estimate"]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--baseline-name",
        help="criterion baseline dir under target/criterion (CI same-runner mode)",
    )
    parser.add_argument(
        "--result-name",
        default="new",
        help="criterion result dir under target/criterion (default: new)",
    )
    args = parser.parse_args()

    if args.baseline_name:
        pairs = [
            (
                bench_dir.name,
                bench_dir / args.baseline_name / "estimates.json",
                bench_dir / args.result_name / "estimates.json",
            )
            for bench_dir in sorted(RESULTS_DIR.iterdir())
            if bench_dir.is_dir() and bench_dir.name != "report"
        ]
    else:
        pairs = [
            (
                baseline_file.parent.name,
                baseline_file,
                RESULTS_DIR / baseline_file.parent.name / "new" / "estimates.json",
            )
            for baseline_file in sorted(BASELINE_DIR.glob("*/estimates.json"))
        ]

    failures = []
    rows = []
    for bench, base_path, new_path in pairs:
        if not base_path.exists() or not new_path.exists():
            failures.append(f"{bench}: missing {base_path} or {new_path}")
            continue
        base = median_ns(base_path)
        new = median_ns(new_path)
        delta = (new - base) / base
        rows.append((bench, base, new, delta))
        if delta > REGRESSION_PCT:
            failures.append(
                f"{bench}: {new/1e6:.3f} ms vs baseline {base/1e6:.3f} ms "
                f"(+{delta * 100:.1f}%, limit +{REGRESSION_PCT * 100:.0f}%)"
            )

    print(f"{'bench':>8}  {'baseline':>10}  {'new':>10}  {'delta':>8}")
    for bench, base, new, delta in rows:
        print(f"{bench:>8}  {base/1e6:>8.3f}ms  {new/1e6:>8.3f}ms  {delta * 100:>+7.1f}%")

    if failures:
        print("\nPERF REGRESSION:", file=sys.stderr)
        for f in failures:
            print(f"  {f}", file=sys.stderr)
        return 1
    print("\nAll sim_step benchmarks within regression budget.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
