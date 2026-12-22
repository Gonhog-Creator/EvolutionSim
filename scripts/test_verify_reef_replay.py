"""Exercise replay validation without compiling or running the game."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from verify_reef_replay import SEEDS, check, validate


class ReplayTests(unittest.TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.a = Path(directory.name) / "a.log"
        self.b = Path(directory.name) / "b.log"
        rows = []
        for seed in SEEDS:
            rows.extend(f"trace,{seed},1,{i},100,200,300" for i in range(1, 3601))
            rows.append(f"reef,{seed},1,64,64,0,0,0,24,40,0,0,21,400,500,0,0,0,0")
            rows.extend(f"family,{seed},{i},1,1" for i in range(1, 65))
            for root in range(1, 65):
                rows.append(f"faudit,{seed},{root}," + ",".join(["0"] * 14))
                rows.append(f"idle,{seed},{root}," + ",".join(["0"] * 16))
        rows.append("test result: ok. 1 passed; 0 failed")
        self.data = "\n".join(rows)
        self.a.write_text(self.data, encoding="utf8")

    def test_timing_is_excluded_but_family_totals_matter(self):
        other = self.data.replace(",400,500,", ",410,610,")
        self.b.write_text(other, encoding="utf16")
        self.assertTrue(check(self.a, self.b, 1, True))
        self.b.write_text(other.replace("family,42,1,1,1", "family,42,1,0,1"), encoding="utf8")
        self.assertFalse(check(self.a, self.b, 1, True))

    def test_idle_source_changes_matter(self):
        self.b.write_text(self.data.replace("idle,42,1,0,", "idle,42,1,1,"), encoding="utf8")
        self.assertFalse(check(self.a, self.b, 1, True))
        self.b.write_text(self.data.replace("idle,42,1,0,", "idle,42,1,"), encoding="utf8")
        with self.assertRaisesRegex(ValueError, "invalid idle"):
            validate(self.b, 1, True)

    def test_identically_truncated_logs_are_invalid(self):
        with self.assertRaisesRegex(ValueError, "incomplete trace"):
            check(self.a, self.a, 2, True)

    def test_wrong_condition_is_invalid_even_when_population_balances(self):
        self.b.write_text(self.data.replace(",64,64,0,0,0,", ",65,64,0,0,0,")
                          .replace(",500,0,0,0,0", ",500,1,0,0,0"), encoding="utf8")
        validate(self.b, 1, False)
        with self.assertRaisesRegex(ValueError, "introduced"):
            validate(self.b, 1, True)


if __name__ == "__main__":
    unittest.main()
