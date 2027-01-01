"""The registered #10 split, factor map, guards and compiled scoring probes."""
from itertools import product
from pathlib import Path
from random import Random
import re
from tempfile import TemporaryDirectory
import unittest

from calibrate import MODULES
from mode_trace import NOTES
from seventh_build import SIZE, stage, symbols
from seventh_metrics import (SEVENTHS, SIXTHS, check_grid, decode, gates, invariants,
                             panel, select)
from seventh_patch import CANDIDATES, PROFILES, VOTES, factors


def cells():
    """Regenerate the literal cells without hearing or scoring either split."""
    rng = Random(1019)
    for index in range(36):
        alphabet = "0123456" if 16 <= index < 24 else "0134"
        while True:
            s = "0"
            for _ in range(18):
                s += rng.choice(alphabet.replace(s[-1], ""))
            floor = 1 if len(alphabet) == 7 else 3
            if s[-1] != "0" and all(floor <= s.count(n) <= 7 for n in alphabet):
                yield s
                break


class SeventhTests(unittest.TestCase):
    def test_new_symbols_and_separate_binaries(self):
        symbols()
        literal = (MODULES / "seventh_corpus.rs").read_text()
        self.assertEqual(re.findall(r'"([0-6]{19})"', literal), list(cells()))
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            for reserved in (False, True):
                stage(work, reserved)
                self.assertEqual({p.name for p in work.iterdir()}, {"corpus.rs", "seventh_corpus.rs"})
                self.assertNotRegex((work / "corpus.rs").read_text(), r'"[0-6]{8}"')
                rendered = (work / "seventh_corpus.rs").read_text()
                self.assertEqual(re.findall(r'"([0-6]{19})"', rendered), list(cells())[int(reserved)::2])

    def test_paired_sevenths_and_all_interventions(self):
        self.assertEqual(set(map(decode, range(120))), set(product(
            SEVENTHS, SIXTHS, ("soft", "strong"), ("one", "three"), ("together", "broken"))))
        for v in range(0, 120, 3):
            self.assertEqual([decode(v + j)[0] for j in range(3)], list(SEVENTHS))
            self.assertEqual(len({decode(v + j)[1:] for j in range(3)}), 1)
        for v in (-1, 120):
            with self.assertRaises(ValueError):
                decode(v)
        self.assertEqual(set(map(factors, CANDIDATES)),
                         set(product((None, *PROFILES), (None, *VOTES))) - {(None, None)})

    def test_no_abstention_tonic_confidence_or_unlabelled_changes(self):
        def check(a, b, i="parallel-00/0/M/short/4"):
            return invariants({i: {"baseline": a, "trial": b}}, "trial")
        self.assertFalse(check(["C minor", 12], ["C major", 9]))
        self.assertFalse(check([None, 0], [None, 0]))
        for a, b in ((["C minor", 0], ["C major", 1]), (["C minor", 1], ["C minor", 0]),
                     (["C minor", 1], ["D major", 1]), ([None, 0], ["C minor", 0]),
                     (["C major", 1], [None, 0]), (["C major", 1], ["C minor", 1])):
            self.assertTrue(check(a, b))
        for family in ("mixed", "open"):
            self.assertTrue(check(["C minor", 1], ["C major", 1], family + "-00/0/root/short/0"))

    def test_gates_use_labelled_denominators_and_family_coverage(self):
        # Symbolic predictions only. One newly correct case per major family.
        rows = {}
        for f in range(0, 36, 2):
            modes = ("M", "m") if f < 28 else ("root",)
            task = ("parallel" if f < 16 else "relative" if f < 24 else
                    "harmonic" if f < 28 else "mixed" if f < 32 else "open")
            for j, mode, length, v in product(range(12), modes, ("short", "long"),
                                               range(120 if f < 16 else 2 if f < 24 else 8)):
                identity = f"{task}-{f:02}/{j}/{mode}/{length}/{v}"
                ref = NOTES[j] + {"M": " major", "m": " minor", "root": ""}[mode]
                win = task == "parallel" and j == 0 and mode == "M" and v == 4 and length == "short"
                rows[identity] = dict(target=ref, baseline=["C minor", 0] if win else [None, 0],
                                      trial=["C major", 0] if win else [None, 0])
        self.assertEqual(len(rows), SIZE)
        check_grid(rows, False)
        with self.assertRaises(ValueError):
            check_grid(rows, True)
        table = panel(rows, "trial")
        self.assertFalse(gates(table))
        self.assertEqual(table["target/major"]["transitions"]["WC"], 8)
        self.assertEqual(table["target/major"]["baseline"]["unknown"], 3072 - 8)
        for family in range(0, 8, 2):
            table[f"target/parallel-{family:02}/major"]["candidate"]["key"] = 0
        self.assertIn("target/gains in fewer than five families", gates(table))
        table["harmonic/minor"]["baseline"]["key"] = 1
        self.assertIn("harmonic/minor exact loss", gates(table))
        rows["parallel-00/0/M/short/0"]["target"] = "C minor"
        with self.assertRaises(ValueError):
            check_grid(rows, False)

    def test_selection_and_hold(self):
        def proposal(target, total):
            counts = lambda k: dict(baseline={"key": 0}, candidate={"key": k})
            return {"target/major": counts(target), "parallel": counts(total),
                    "all": {"transitions": {"CW": 0}}}
        pool = {k: proposal(1, 20) for k in CANDIDATES}
        failures = {k: ["hold"] for k in CANDIDATES}
        self.assertIsNone(select(pool, failures))
        failures.update(peak=[], span=[], shared_either=[])
        self.assertEqual(select(pool, failures), "peak")
        pool["shared_either"] = proposal(2, 10)
        self.assertEqual(select(pool, failures), "shared_either")
