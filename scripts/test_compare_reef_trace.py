"""ECO-7a acceptance tests for scripts/compare_reef_trace.py.

Pass conditions from docs/audit.md:
- Invalid traces (missing ticks, duplicate rows, malformed rows, empty files)
  fail distinctly with exit code 2 and a message naming seed and tick.
- A changed field names seed, field and tick, with exit code 1.
- A complete self-comparison passes with exit code 0.
"""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("compare_reef_trace.py")


def row(seed, minute, step, rng, count, digest):
    return f"trace,{seed},{minute},{step},{rng},{count},{digest}"


class CompareReefTraceTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)

    def trace(self, name, lines, encoding="utf-8"):
        path = self.dir / name
        path.write_bytes(("\n".join(lines) + "\n").encode(encoding))
        return path

    def run_cli(self, *logs):
        return subprocess.run(
            [sys.executable, str(SCRIPT), *[str(p) for p in logs]],
            capture_output=True,
            text=True,
        )

    def test_complete_self_comparison_passes(self):
        lines = [
            row(42, 1, 1, 7, 3, 100),
            row(42, 1, 2, 9, 3, 101),
            row(777, 1, 1, 5, 2, 99),
        ]
        a = self.trace("a.log", lines)
        b = self.trace("b.log", lines)
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("3 trace rows match", result.stdout)

    def test_utf16_log_self_comparison_passes(self):
        lines = [row(42, 1, 1, 7, 3, 100)]
        a = self.trace("a.log", lines, "utf-16")
        b = self.trace("b.log", lines, "utf-16")
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("1 trace rows match", result.stdout)

    def test_missing_tick_fails_distinctly(self):
        full = [row(42, 1, 1, 7, 3, 100), row(42, 1, 2, 9, 3, 101)]
        a = self.trace("a.log", full)
        b = self.trace("b.log", full[:1])
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 2)
        self.assertIn("missing or mismatched trace rows", result.stderr)
        self.assertIn("seed 42", result.stderr)
        self.assertIn("tick 2", result.stderr)

    def test_duplicate_row_fails_distinctly(self):
        lines = [row(42, 1, 1, 7, 3, 100), row(42, 1, 1, 8, 3, 100)]
        a = self.trace("a.log", lines)
        b = self.trace("b.log", lines[:1])
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 2)
        self.assertIn("duplicate", result.stderr)
        self.assertIn("(42, 1)", result.stderr)

    def test_malformed_row_fails_distinctly(self):
        lines = ["trace,42,1,1,notanumber,3,100"]
        a = self.trace("a.log", lines)
        b = self.trace("b.log", lines)
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 2)
        self.assertIn("malformed trace row", result.stderr)

    def test_empty_trace_fails_distinctly(self):
        a = self.trace("a.log", [])
        b = self.trace("b.log", [])
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 2)
        self.assertIn("missing or mismatched trace rows", result.stderr)
        self.assertIn("empty trace", result.stderr)

    def test_changed_field_names_seed_field_and_tick(self):
        a = self.trace("a.log", [row(42, 1, 2, 7, 3, 100)])
        b = self.trace("b.log", [row(42, 1, 2, 8, 3, 100)])
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout.split(), ["42", "rng_word", "2"])

    def test_digest_change_names_state_digest_and_absolute_tick(self):
        a = self.trace("a.log", [row(2026, 2, 1, 7, 3, 100)])
        b = self.trace("b.log", [row(2026, 2, 1, 7, 3, 101)])
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout.split(), ["2026", "state_digest", "3601"])

    def test_first_occurrence_of_each_field_is_reported(self):
        a = self.trace(
            "a.log",
            [
                row(42, 1, 1, 7, 3, 100),
                row(42, 1, 2, 7, 4, 100),
                row(42, 1, 3, 7, 4, 200),
            ],
        )
        b = self.trace(
            "b.log",
            [
                row(42, 1, 1, 7, 3, 100),
                row(42, 1, 2, 7, 3, 100),
                row(42, 1, 3, 7, 4, 200),
            ],
        )
        result = self.run_cli(a, b)
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout.split(), ["42", "position_count", "2"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
