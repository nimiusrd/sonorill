"""The optimizer must work without release constants, recordings or old labels."""

from pathlib import Path
import re
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import calibrate


class CalibrationTest(unittest.TestCase):
    def test_search_build_has_no_parameter_file_or_evaluation_inputs(self):
        with TemporaryDirectory() as tmp:
            dst = Path(tmp)
            calibrate.stage(dst, "search", False)
            self.assertFalse((dst / calibrate.PARAMS).exists())
            self.assertFalse((dst / "main.rs").exists())
            self.assertTrue(all(p.suffix == ".rs" for p in dst.rglob("*") if p.is_file()))
            code = (dst / "tonality.rs").read_text(encoding="utf-8")
            self.assertNotIn("tuning::", code)
            self.assertNotIn("mod tests", code)
            self.assertIn("trial::capture(", code)
            used = set(re.findall(r"trial::params\(\)\.(\w+)", code))
            release = (calibrate.ROOT / "src" / calibrate.PARAMS).read_text(encoding="utf-8")
            declared = {n.lower() for n in re.findall(r"const (\w+):", release)}
            self.assertEqual(used, declared)
            self.assertEqual(len(used), 35)

    def test_no_history_or_custom_init_in_search(self):
        with patch("calibrate.subprocess.check_output") as git:
            for action in ("audit", "search"):
                with self.assertRaises(ValueError):
                    calibrate.stage(Path(), action, True)
            git.assert_not_called()

    def test_instrumentation_rejects_an_unknown_estimator(self):
        for unexpected in ("", "mod tuning;\nmod tuning;"):
            with self.assertRaises(ValueError):
                calibrate.instrument(unexpected)

    def test_group_integrity_and_search_build(self):
        calibrate.run("audit")
