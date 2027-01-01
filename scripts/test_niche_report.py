import csv
import unittest

import niche_report as report


def template_meal(mode, dose, source, pose):
    return dict(minute=50, root=19, id=1, mode=mode, dose=dose, source=source, pose=pose,
                capacity=10, net=-1, removed=0, absorbed=0, overflow=0, muscles=0, signal=0,
                upkeep=1, attempts=240, ticks=240, residual=0)


def example_world(rare=19, alive=3, second=60):
    return dict(seed=61101, rare=rare, food="mixed", second=second, root=rare, alive=alive,
                births=1, paid_by_children=1, cross_mates=0, starved=3-alive, aged=0,
                extinct_tick=60 if not alive else 0, cells=2., plankton=1., attempts=2,
                ticks=3000, crowded=0, poor=3000, peak=14, offered=1350.*second/60,
                exports=1350.*second/60-350., remaining=330., consumed=20.,
                bodies=0., residual=0.)


class TestNicheReport(unittest.TestCase):
    def test_equal_or_losing_winners_do_not_pass(self):
        self.assertEqual(report.reversal(2, 1, 1, 2), "predicted")
        self.assertEqual(report.reversal(1, 2, 2, 1), "opposite")
        self.assertEqual(report.reversal(1, 1, 2, 3), "neither")
        self.assertEqual(report.reversal(0, -1, 1, 2), "neither")
        self.assertEqual(report.reversal(-1, -2, -3, -1), "neither")

    def test_matched_starts_and_no_missing_donor(self):
        cases = [template_meal(*k) for k in report.meal_keys()]
        expected = {(50, 19, 1)}
        results, individuals = report.meals(cases, expected)
        self.assertEqual((len(cases), len(results), len(individuals)), (58, 9, 1))
        self.assertEqual(individuals[0]["cells"], -0.1)
        for broken in (cases[:-1], cases+[cases[0]], cases[:-1]+[cases[0]], []):
            with self.assertRaises(ValueError):
                report.meals(broken, expected)

    def test_empty_tank_and_energy(self):
        r = template_meal("free", 0, "empty", 0)
        for changes in (dict(absorbed=0.1), dict(net=0), dict(ticks=200, attempts=100),
                        dict(residual=2e-7), dict(removed=1), dict(upkeep=1.2)):
            with self.assertRaises(ValueError):
                report.verify_meal(r | changes)
        self.assertTrue(report.verify_meal(r | dict(net=-5, upkeep=5.01))["exhausted"])

    def test_recovery_requires_turnover_share_and_both_present(self):
        rare = example_world()
        other = dict(alive=10)
        self.assertEqual(report.recovery(rare, other), "recovered")
        for changes in (dict(alive=2), dict(paid_by_children=0), dict(peak=500)):
            self.assertNotEqual(report.recovery(rare | changes, other), "recovered")
        for common in (0, 15, 16):
            self.assertNotEqual(report.recovery(rare, dict(alive=common)), "recovered")
        self.assertEqual(report.recovery(example_world(alive=0), dict(alive=0)), "both lost")

    def test_bad_import_or_resurrection(self):
        a = example_world()
        report.check_census(a)
        for changes in (dict(remaining=300), dict(offered=0), dict(alive=5),
                        dict(root=629), dict(paid_by_children=2)):
            with self.assertRaises(ValueError):
                report.check_census(a | changes)
        with self.assertRaises(ValueError):
            report.check_census(example_world(second=120), example_world(alive=0))
        with self.assertRaises(ValueError):
            report.contests([a])

    def test_intervention_requires_paired_complete_starts(self):
        trials = []
        for dose in report.DOSES:
            for source in ("cells", "plankton"):
                for code in (68, 215):
                    for pose in range(8):
                        row = template_meal("free", dose, source, pose)
                        if (source == "cells") == (code == 68):
                            row.update(absorbed=1.8, removed=2, net=0.8)
                        trials.append(dict(row, code=code))
        expected = {(50, 19, 1)}
        groups = list(report.intervention(trials, expected))
        self.assertEqual(len(groups), 6)
        self.assertTrue(all(g["profitable"] == g["crossover"] == 1 for g in groups))
        with self.assertRaises(ValueError):
            list(report.intervention(trials[:-1], expected))

    def test_long_follow_up_preserves_every_original_draw(self):
        rich = list(report.rows(report.BASE / "data" / "rich.csv"))
        rich = [r for r in rich if r["food"] == "mixed"]
        with self.assertRaisesRegex(ValueError, "premature censoring"):
            list(report.follow_up(rich, rich))
        with self.assertRaisesRegex(ValueError, "changed baseline"):
            list(report.follow_up([rich[0] | {"alive": 0}]+rich[1:], rich))

    def test_frozen_sampling_frame(self):
        with (report.BASE / "reference.csv").open() as f:
            reference = list(csv.DictReader(f))
        self.assertEqual(len(reference), 120)
        self.assertEqual(sum(int(reference[m-1]["animals"]) for m in report.MINUTES), 378)
        self.assertEqual(reference[-1]["trace"], "7216772248031519321")


if __name__ == "__main__":
    unittest.main()
