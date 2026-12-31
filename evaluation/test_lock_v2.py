"""Post-lock integrity checks. These never run a candidate search."""
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import unittest

from calibrate import PARAMS, ROOT, replace_once
import calibrate_v2 as v2
from regression_v2 import LOCKED


class FrozenCalibrationTest(unittest.TestCase):
    def test_installed_vector_matches_the_frozen_draw(self):
        frozen = (ROOT / LOCKED).read_bytes().replace(b"\r\n", b"\n")
        self.assertEqual(sha256(frozen).hexdigest(),
                         "26a7bc46605497e446777fca516dde0d86a7e43026175ebcdade937bd4536ae4")
        self.assertEqual((ROOT / "src" / PARAMS).read_bytes().replace(b"\r\n", b"\n"), frozen)
        with TemporaryDirectory() as temp:
            root = Path(temp)
            v2.stage(root)
            lib = root / "lib.rs"
            driver = 'print!("{}", space::draw(499867).source());'
            lib.write_text(replace_once(lib.read_text(encoding="utf-8"), v2.SEARCH, driver),
                           encoding="utf-8")
            source = subprocess.check_output([v2.build(root)], cwd=root)
            # Only the documentation link differs from the v1 serializer.
            source = source.replace(b"evaluation/loop-calibration.md", b"evaluation/loop-calibration-v2.md")
            self.assertEqual(v2.formatted(source), frozen)

    def test_lock_accounts_for_every_trial_and_the_minimum_fold(self):
        record = (ROOT / "evaluation/calibration-lock-v2.md").read_text(encoding="utf-8")
        failures = json.loads(re.search(r"first_by_gate=(\[.*\])", record)[1])
        named = json.loads(re.search(r"first_rejections=(\{.*\})", record)[1])
        eligible = int(re.search(r"eligible=(\d+)", record)[1])
        self.assertEqual(len(failures), 162)
        self.assertEqual(sum(failures), sum(named.values()))
        self.assertEqual(sum(failures) + eligible, 1 << 20)
        self.assertEqual(failures[0], named["triad"])
        self.assertEqual((1 << 20) - failures[0], int(re.search(r"triad_pass=(\d+)", record)[1]))
        q = json.loads(re.search(r"folds=(\[.*\])", record)[1])
        self.assertEqual(len(q), 3)
        self.assertIn(f"trial=499867 score={sum(q) + min(q)} folds={q}", record)
