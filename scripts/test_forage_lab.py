import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import forage_lab as lab


CASE = lab.Case(61001, "own", "native", "open")
PLAN = dict(warm=60, span=60, lives=False, shape="volcano", threads=2, cases=[vars(CASE)])


def windows(case=CASE):
    fields = dict.fromkeys(lab.INTEGER | lab.REAL, 0)
    fields.update(vars(case))
    fields.update(tick=3600, ticks=3600, origins=2, animals=2, total_births=2, marked=2,
                  either=2, largest=1, roots=2, cap=500, trace=18, animal_ticks=3600, samples=3600)
    if case.arm == "bare":
        fields.update(samples=0)
    after = dict(fields, tick=7200, trace=19, animal_ticks=7200, samples=7200,
                 origins=0, born=1, total_births=3, died=1, total_deaths=1, intake=12,
                 muscles=3, full_offer=4, pump_offer=3, attempts=600, attempts_here=400,
                 at_limit=10, positive=300, exposed=4800)
    if case.arm == "bare":
        for key in ("samples", "attempts", "attempts_here", "at_limit", "positive", "exposed"):
            after[key] = 0
    return [fields, after]


def log_text(case=CASE):
    content = "running 1 test\nocean,160,120,50\n"
    for row in windows(case):
        content += "lab," + ",".join(f"{k}={v}" for k, v in row.items()) + "\n"
    return content + "done,7200,500\ntest result: ok\n"


class Validation(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.path = self.folder / (CASE.key() + ".log")
        self.path.write_text(log_text())

    def test_valid_complete_and_weighted(self):
        rows, meta = lab.read_log(self.path, CASE, PLAN)
        self.assertEqual(meta["width"], 160)
        row = lab.summarize(CASE, rows, PLAN)
        self.assertEqual(row["new_origins"], 0)
        self.assertAlmostEqual(row["food_less_work_s"], 9 / 120)
        self.assertAlmostEqual(row["young_per_1000s"], 1000 / 120)
        self.assertAlmostEqual(row["nominal_limit"], 0.025)
        self.assertAlmostEqual(row["speed_offer_share"], 0.25)
        self.assertIsNone(lab.ratio(1, 0))

    def test_truncation_and_zero_matches(self):
        for content in ["running 0 tests\n", log_text().split("done,")[0],
                        log_text().replace("tick=7200", "tick=7201"),
                        log_text().replace("residual=0", "residual=NaN"),
                        log_text().replace("residual=0", "residual=0.00001"),
                        log_text().replace("arm=own", "arm=drift")]:
            self.path.write_text(content)
            with self.assertRaises(ValueError):
                lab.read_log(self.path, CASE, PLAN)

    def test_lifetime_censoring(self):
        self.assertRaises(ValueError, lab.read_log, self.path, CASE, dict(PLAN, lives=True))
        records = ["life,1,1,0,0,0,1,4800,0,1,1,4,1,2", "life,2,2,0,0,0,2,7200,1,1,0,0,0,0",
                   "life,3,1,1,0,1,4300,7200,1,1,0,4,0,2"]
        self.path.write_text(log_text().replace("done,", "\n".join(records) + "\ndone,"))
        lab.read_log(self.path, CASE, dict(PLAN, lives=True))

    def test_impossible_counts(self):
        first, end = windows()
        for change in [dict(born=3), dict(positive=700), dict(samples=0), dict(marked=6),
                       dict(pump_offer=9), dict(empty=3601), dict(blocks=4)]:
            with self.assertRaises(ValueError):
                lab.check_window(dict(end, **change), CASE, 3600, 7200, first)

    def test_interventions(self):
        for case, error in [(lab.Case(1, "no_ram", "native", "open"), "velocity"),
                            (lab.Case(1, "own", "pulse", "open"), "redistribution"),
                            (lab.Case(1, "own", "native", "animal"), "founder")]:
            a, b = windows(case)
            if case.cutoff == "animal":
                b.update(origins=1, born=0)
            with self.assertRaisesRegex(ValueError, error):
                lab.check_window(b, case, 3600, 7200, a)

    def test_observer_and_seed_matching(self):
        meta = {"width": 160, "height": 120}
        for arm, idx in [("drift", 0), ("bare", 1)]:
            other = lab.Case(61001, arm, "native", "open")
            records = {CASE: (windows(), meta), other: (windows(other), meta)}
            lab.validate_pairs(records, PLAN)
            records[other][0][idx]["trace"] += 1
            self.assertRaises(ValueError, lab.validate_pairs, records, PLAN)

    def test_signed_pair_and_missing(self):
        other = lab.Case(61001, "drift", "native", "open")
        a = lab.summarize(CASE, windows(), PLAN)
        b = lab.summarize(other, windows(other), PLAN)
        b.update(food_less_work_s=0.1, young_per_1000s=None)
        pair, = lab.contrasts([a, b])
        self.assertAlmostEqual(pair["food_less_work_s"], -0.025)
        self.assertIsNone(pair["young_per_1000s"])
        self.assertFalse(list(lab.contrasts([a])))

    def test_nonminute_final_window(self):
        a, b = windows()
        b.update(tick=4380, ticks=780)
        lab.check_window(b, CASE, 3600, 4380, a)

    def test_resume_checks_completed_log(self):
        self.assertIn("verified", lab.execute(CASE, "missing", self.folder, PLAN))
        self.path.write_text("done,7200,400\n")
        self.assertRaises(ValueError, lab.execute, CASE, "missing", self.folder, PLAN)

    def test_hermetic_preset(self):
        with patch.dict("os.environ", {"YOUNG": "1", "BARE": "1", "DISSOLVED": "1", "GIVEN": "9"}):
            env = lab.environment(CASE, PLAN)
            self.assertTrue(set(lab.OTHER).isdisjoint(env.keys() - {"SHAPE"}))
            self.assertEqual(env["DISSOLVED"], "0")
            self.assertEqual(env["LAB_SEED"], "61001")
        self.assertEqual(lab.seeds("7,10:12"), [7, 10, 11, 12])
        self.assertRaises(ValueError, lab.seeds, "7,7")

    def test_offline_report_rejects_incomplete_batch(self):
        self.assertTrue(lab.report(self.folder, PLAN))
        self.assertTrue((self.folder / "endpoints.csv").is_file())
        self.path.rename(self.path.with_suffix(".partial"))
        self.assertFalse(lab.report(self.folder, PLAN))
        self.assertIn("INCOMPLETE", (self.folder / "report.md").read_text())


if __name__ == "__main__":
    unittest.main()
