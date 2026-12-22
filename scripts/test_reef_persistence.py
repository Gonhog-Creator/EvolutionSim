"""Regression tests for family feeding and persistence analysis."""
import unittest

from reef_persistence import feeding, records


class FamilyProfiles(unittest.TestCase):
    def test_never_fed_is_separate_from_median(self):
        rows = [{"feeding_ticks": n, "first_bite_s": t}
                for n, t in [(0, ""), (5, "0.5"), (1, "2.0")]]
        self.assertEqual(feeding(rows), (1, 1.25))
        self.assertEqual(feeding(rows[:1]), (1, ""))
        self.assertEqual(feeding([]), (0, ""))

    def test_rejects_missing_bite_times(self):
        with self.assertRaisesRegex(ValueError, "inconsistent"):
            feeding([{"feeding_ticks": "1", "first_bite_s": ""}])

    def test_rejects_duplicate_or_incomplete_samples(self):
        header = "reef,seed,minute\n"
        row = "reef,42,1\n"
        for data in (row, row + row):
            with self.assertRaises(ValueError):
                records(header + data, "reef", "42", "minute", 2)


if __name__ == "__main__":
    unittest.main()
