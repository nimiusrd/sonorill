"""Post-lock checks use synthetic counts and the immutable proposal."""

from hashlib import sha256
from pathlib import Path
import unittest

from calibration_regression import decline, pool, warnings


class CalibrationRegressionTest(unittest.TestCase):
    def test_frozen_proposal_is_separate_from_production(self):
        locked = Path(__file__).parent / "calibration" / "locked.rs"
        digest = sha256(locked.read_bytes().replace(b"\r\n", b"\n")).hexdigest()
        self.assertEqual(digest, "4cc8e08f4c0fab1b18030f54fa83e255b2b3be6d5fd59350dd084093563325a1")
        production = locked.parents[2] / "src" / "tonality" / "tuning.rs"
        self.assertNotEqual(locked.read_text(), production.read_text())

    def test_key_denominator_includes_unknowns_but_no_root_only_cases(self):
        def bucket(**row):
            return {"under_8s": {"current": {0: row}}}

        rows = {
            "labelled": bucket(n=12, tonic=8, key=0, unknown=1, identical_seams=108),
            "root-only": bucket(n=3, tonic=1, unknown=2, identical_seams=27),
            "long-only": {"all": {}},
        }
        self.assertEqual(
            pool(rows, "under_8s", "current", 0),
            dict(n=15, labelled=12, tonic=9, key=0, unknown=3, identical_seams=135),
        )

    def test_predeclared_threshold_requires_count_and_rate(self):
        self.assertFalse(decline(12, 10, 12))
        self.assertFalse(decline(22, 19, 31))
        self.assertTrue(decline(22, 19, 30))
        self.assertFalse(decline(19, 22, 30))

    def test_alerts_include_short_unknowns_and_each_transposition(self):
        def totals():
            return {
                0: dict(n=30, labelled=20, tonic=25, key=15, unknown=1),
                -2: dict(n=30, stable=27),
                2: dict(n=30, stable=28),
            }

        rows = {
            bucket: {version: totals() for version in ("current", "baseline")}
            for bucket in ("all", "under_8s")
        }
        self.assertEqual(list(warnings(rows)), [])
        rows["all"]["current"][-2]["stable"] -= 3
        rows["under_8s"]["current"][0]["unknown"] += 3
        self.assertEqual(list(warnings(rows)), ["under_8s unknown", "transpose -2"])
        rows["under_8s"]["current"][0]["labelled"] += 1
        with self.assertRaises(ValueError):
            list(warnings(rows))
