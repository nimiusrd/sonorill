"""Smoke tests for the #6 split, instrumentation, transitions and selection."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from calibrate import MODULES, ROOT, historical_loop, replace_once
from mode_build import ESTIMATOR, audit, library, runner, training_corpus
from mode_metrics import fresh_gates, guard, groups, legacy_gates, select, stats
from margin_lock import selected_edits
from mode_patch import edits
from mode_regression import probe
from mode_trace import instrument, parse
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

    def test_historical_source_and_selected_edit_round_trip(self):
        source = (ROOT / ESTIMATOR).read_text(encoding="utf-8")
        original = historical_loop(source)
        self.assertEqual(sha256(original.encode()).hexdigest(),
                         "faab142348b33ce93f067524f6893d372bc525a91466529b7ebb1edf9dc8634a")
        for before, after in edits("final"):
            original = replace_once(original, before, after)
        self.assertEqual(sha256(original.encode()).hexdigest(),
                         "d0a7aa5726510fc6b861008c85880b7729c28112fdb8100fedc8e126b41c9165")
        for before, after in selected_edits():
            original = replace_once(original, before, after)
        from margin_lock import SOURCE
        from seventh_lock import selected_edits as seventh_edits
        self.assertEqual(sha256(original.encode()).hexdigest(), SOURCE)
        for before, after in seventh_edits():
            original = replace_once(original, before, after)
        self.assertEqual(source, original)

    def test_borrowed_sixths_keep_both_modes_across_gain_transposition_and_seam(self):
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            training_corpus(work)
            code = (MODULES / "mode_examples.rs").read_text(encoding="utf-8")
            binary = runner(work, code, {"engine": library(work, ROOT, "engine")}, "examples")
            subprocess.run([binary], check=True)

    def test_single_eligible_triad_has_no_finite_runner_up(self):
        row = [1.0] + 11 * [0.0]
        scores = [json.dumps(row), json.dumps([0.0] * 12)]
        dist = [.4, 0, 0, 0, .3, 0, 0, .3, 0, 0, 0, 0]
        events = dict(input=["3", "0.04", json.dumps(dist)], profile=scores, scored=scores,
                      top=["1", "-inf"], before=["0", "Major"], margin=["inf"])
        result = parse(events, "C major", "C major", "1")
        self.assertIsNone(result["margin"])
        self.assertIsNone(result["selection"]["gap"])
        json.dumps(result, allow_nan=False)

    def test_legacy_limits_apply_to_short_inputs_and_v2_relative_keys(self):
        row = {"n": 400, "labelled": 400}
        counts = {"unknown": 0, "tonic": 400, "key": 400}
        row.update(baseline=counts, candidate=counts.copy())
        table = {name: deepcopy(row) for name in
                 ("all", "all/short", "relative", "parallel", "parallel/major",
                  "parallel/minor", "parallel/short")}
        table["all/short"]["candidate"]["key"] -= 2
        self.assertEqual(legacy_gates("v1", table), [])
        self.assertEqual(legacy_gates("cc0", table), ["cc0/all/short key"])
        table["relative"]["candidate"]["key"] -= 1
        self.assertEqual(legacy_gates("v2", table), ["v2/relative key"])
        table["all/short"]["candidate"]["key"] -= 1
        self.assertEqual(legacy_gates("v1", table), ["v1/all/short key"])

    def test_differential_probe_rejects_swapped_cli_results(self):
        packet = b"11025\tx\nC minor\t0.25\t[]\nC major\t0.25\t[]\n\0\0"
        data = [json.dumps(dict(key=f"C {m}", key_confidence=0.25, chroma=[])).encode()
                for m in ("minor", "major")]
        with patch("mode_regression.subprocess.check_output", side_effect=[packet, *data]) as call:
            result = probe("program", {"baseline": "old", "candidate": "new"})
            self.assertEqual(result["candidate"], "C major")
            self.assertEqual(call.call_args_list[1].kwargs["input"], call.call_args_list[2].kwargs["input"])
        with patch("mode_regression.subprocess.check_output", side_effect=[packet, *reversed(data)]):
            with self.assertRaisesRegex(ValueError, "CLI"):
                probe("program", {"baseline": "new", "candidate": "old"})
