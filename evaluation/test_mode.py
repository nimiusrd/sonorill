"""Smoke tests for the #6 split, instrumentation, transitions and selection."""
from copy import deepcopy
from pathlib import Path
import re
from tempfile import TemporaryDirectory
import unittest

from calibrate import ROOT
from mode_build import ESTIMATOR, audit, training_corpus
from mode_metrics import fresh_gates, guard, groups, select, stats
from mode_trace import instrument
from regression_v2 import Pair


class ModeTests(unittest.TestCase):
    def test_symbolic_split_and_staged_inputs(self):
        audit()
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            training_corpus(work)
            self.assertFalse((work / "holdout_v2.rs").exists())
            self.assertNotRegex((work / "corpus.rs").read_text(), r'"[0-6]{8}"')
            code = (work / "mode_corpus.rs").read_text()
            self.assertEqual(len(re.findall(r'"[0-6]{13}"', code)), 14)
            original = (ROOT / "evaluation/calibration/mode_corpus.rs").read_text()
            for i, cell in enumerate(re.findall(r'"[0-6]{13}"', original)):
                self.assertEqual(cell in code, i % 2 == 0)

    def test_observer_requires_exactly_one_site(self):
        src = (ROOT / ESTIMATOR).read_text()
        self.assertIn('println!("before', instrument(src))
        with self.assertRaises(ValueError):
            instrument(src + "\nlet mut winner = None;")

    def test_all_directions_and_label_types(self):
        rows = [Pair("open-25", True, "C", a, b)
                for a in ("C minor", "F major", None) for b in ("C major", "G minor", None)]
        row = stats(rows)
        self.assertEqual(row["labelled"], 0)
        self.assertEqual(row["baseline"]["tonic"], 3)
        self.assertEqual(list(row["transitions"].values()), [1] * 6)
        p = groups([Pair("parallel-01", False, "C minor", "C major", "D# major")])
        r = p["family/parallel-01/minor/long"]
        self.assertEqual(r["baseline"]["parallel"], 1)
        self.assertEqual(r["candidate"]["relative"], 1)
        self.assertEqual(sum(r["transitions"].values()), 0)

    def test_guards_use_exact_denominators(self):
        row = {"n": 400, "labelled": 399, "baseline": {"key": 1, "unknown": 0},
               "candidate": {"key": 0, "unknown": 1}}
        self.assertTrue(guard({"a": row}, "a", "unknown", 25))
        self.assertFalse(guard({"a": row}, "a", "key", 25))
        self.assertFalse(guard({"a": row}, "a", "unknown", 24))

    def test_strict_gains_and_stage_priority(self):
        rows = []
        for family in range(6):
            for mode in ("major", "minor"):
                target = "C " + mode
                for i in range(1152):
                    old = "C minor" if i == 0 else target
                    rows.append(Pair(f"parallel-{family}", i % 2 == 0, target, old, target))
        for family, n in [("relative", 384), ("harmonic", 192), ("open", 96)]:
            target = "C" if family == "open" else "C minor"
            rows.extend([Pair(family + "-0", True, target, None, None)] * n)
        good = groups(rows)
        self.assertEqual(fresh_gates(good), [])
        cases = {k: deepcopy(good) for k in ("both", "early", "final")}
        cases["both"]["parallel"]["baseline"]["key"] -= 10
        self.assertEqual(select(cases), "final")
        for k, expected in (("final", "early"), ("early", "both"), ("both", None)):
            cases[k]["parallel/major"]["candidate"]["key"] -= 6
            self.assertEqual(select(cases), expected)
