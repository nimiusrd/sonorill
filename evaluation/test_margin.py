"""Issue #8. Symbolic splits, the observer and the registered comparison rules."""
from copy import deepcopy
from pathlib import Path
import re
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from calibrate import MODULES, ROOT
from margin_build import stage_corpus, symbols
from margin_metrics import decide, gates, invariant_failures, parallel_factors
from margin_patch import CANDIDATES
from margin_trace import stage
from mode_trace import rank, read_trace


class MarginTests(unittest.TestCase):
    def test_old_cells_and_other_split_are_absent(self):
        symbols()
        source = (MODULES / "margin_corpus.rs").read_text()
        cells = re.findall(r'"[0-6]{17}"', source)
        self.assertEqual(len(cells), 36)
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            for reserved in (False, True):
                stage_corpus(work, reserved)
                self.assertEqual({p.name for p in work.iterdir()}, {"corpus.rs", "margin_corpus.rs"})
                self.assertNotRegex((work / "corpus.rs").read_text(), r'"[0-6]{8}"')
                staged = (work / "margin_corpus.rs").read_text()
                self.assertEqual(re.findall(r'"[0-6]{17}"', staged), cells[int(reserved)::2])
        self.assertEqual(len({parallel_factors(i) for i in range(32)}), 32)
        self.assertEqual(parallel_factors(12), ("one", "soft", "sixth", "b7", "together"))

    def test_stage_order_and_distinct_runner_up(self):
        row = dict(target="C major", before="C minor", after="C minor", reject=None)
        scores = [0.] * 24
        scores[0] = scores[12] = 0.7
        scores[3] = 0.9
        selected = rank(scores, 0, {0, 12})
        self.assertEqual((selected["best"], selected["second"], selected["gap"]),
                         ("C major", "C minor", 0.0))
        self.assertEqual(rank(scores, 0)["best"], "D# major")
        self.assertIsNone(rank(scores, 0, {0})["second"])
        self.assertIsNone(rank(scores, 0, set())["best"])
        for name, x in (("refined", -.1), ("relative", -.2), ("profile", -.1)):
            row[name] = {"difference": x}
            self.assertEqual(stage(row), name)
        row["relative"]["difference"] = 0.1
        self.assertEqual(stage(row), "profile")
        self.assertEqual(stage(dict(row, before="C major")), "final")
        self.assertEqual(stage(dict(row, after="G minor")), "other")
        self.assertEqual(stage(dict(row, after=None, reject="gap")), "unknown/gap")
        with self.assertRaises(ValueError):
            read_trace(["input\t0\n"])

    def test_per_id_guards_cover_reversals_and_nondecisions(self):
        a = ["C major", 12]
        for b in (["C minor", 13], ["C major", 11], ["G minor", 12], [None, 0]):
            self.assertTrue(invariant_failures({"id": {"baseline": a, "alt": b}}, "alt"))
        for b in (a, ["C minor", 12], ["C minor", 10]):
            self.assertFalse(invariant_failures({"id": {"baseline": a, "alt": b}}, "alt"))

    def test_decision_checks_each_budget_and_target_before_tie_breaking(self):
        def cohort(size, labels=None, gain=0):
            counts = dict(tonic=200, key=100, parallel=12, unknown=20, relative=3)
            return dict(n=size, labelled=size if labels is None else labels,
                        baseline=counts, candidate=dict(counts, key=100 + gain), transitions={"CW": 0})

        table = {
            "all": cohort(13344, 13056), "all/short": cohort(6672, 6528),
            "parallel": cohort(12288, gain=6), "parallel/major": cohort(6144, gain=6),
            "parallel/minor": cohort(6144), "parallel/short": cohort(6144),
            "single/major": cohort(1536, gain=2), "single/minor": cohort(1536),
            "harmonic": cohort(384), "harmonic/minor": cohort(192),
            "relative": cohort(384), "mixed": cohort(192, 0), "open": cohort(96, 0),
        }
        for i in range(8):
            table[f"family/parallel-{i}"] = cohort(1536)
            table[f"family/parallel-{i}/major"] = cohort(768, gain=int(i < 5))
        self.assertFalse(gates(table))
        for name, field, change in [
            ("single/major", "key", -2), ("parallel/major", "key", -6),
            ("parallel", "key", -6), ("parallel/minor", "parallel", 16),
            ("parallel/minor", "key", -31), ("parallel/short", "key", -16),
            ("relative", "relative", 1), ("harmonic/minor", "key", -1),
            ("all", "tonic", -1), ("all", "unknown", 1),
            ("family/parallel-4/major", "key", -1), ("family/parallel-6", "key", -16),
        ]:
            with self.subTest(name=name, field=field):
                bad = deepcopy(table)
                bad[name]["candidate"][field] += change
                self.assertTrue(gates(bad))
        options = {k: deepcopy(table) for k in CANDIDATES}
        with patch("margin_metrics.panel", side_effect=lambda rows, k: options[k]):
            self.assertEqual(decide({})[1], "triad")
            options["color"]["parallel"]["candidate"]["key"] += 1
            self.assertEqual(decide({})[1], "color")
            options["refund"]["single/major"]["candidate"]["key"] += 1
            self.assertEqual(decide({})[1], "refund")
            for t in options.values():
                t["relative"]["candidate"]["key"] -= 1
            self.assertIsNone(decide({})[1])
