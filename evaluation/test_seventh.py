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
        from seventh_tables import check_scope
        # A matching size alone would let an unpaired control replace a diagnostic.
        trace = {i: None for i in rows if i.startswith("parallel-") and "/M/" in i
                 and int(i.rsplit("/", 1)[1]) % 60 in (*range(3, 9), *range(18, 24))}
        check_scope(rows, trace)
        trace["parallel-00/0/M/short/0"] = trace.pop("parallel-00/0/M/short/4")
        with self.assertRaisesRegex(ValueError, "diagnostic"):
            check_scope(rows, trace)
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

    def test_runner_order_and_confidence_are_verified_in_the_report(self):
        from hashlib import sha256
        from seventh_tables import verified_rows
        ids = ("parallel-00/2/M/short/4", "parallel-00/10/M/short/4", "parallel-00/0/m/short/0")
        logs = {i: dict(target="C major", baseline=[None, 0], trial=["C minor", 10]) for i in reversed(ids)}
        digest = sha256("".join(f"{i}\tC major\t\t0\tC minor\t10\n" for i in ids).encode()).hexdigest()
        run = dict(rows=logs, output=digest)
        self.assertEqual(tuple(verified_rows(run, ["trial"])), ids)
        logs[ids[1]]["trial"][1] += 1
        with self.assertRaises(ValueError):
            verified_rows(run, ["trial"])

    def test_pitch_contributions_must_reconstruct_the_score(self):
        from seventh_trace import decompose
        import json

        # Three prominent notes, one admissible triad and no rival.
        bins = [0.4, 0, 0, 0, 0.3, 0, 0, 0.3, 0, 0, 0, 0]
        a, b = json.dumps([1.] + [0.] * 11), json.dumps([0.] * 12)
        events = dict(input=["3", "0.04", json.dumps(bins)], profile=[a, b], scored=[a, b],
                      top=["1", "-inf"], before=["0", "Major"], margin=["inf"],
                      terms=[a, a, b], held=[b, b, b, "16", "1"])
        row = decompose(events, "C major", "C major", "1")
        self.assertEqual(sum(row["pitches"]), 1.0)
        self.assertNotIn("seventh_delta", row)
        events["terms"] = [a, b, b]
        with self.assertRaisesRegex(ValueError, "correlation"):
            decompose(events, "C major", "C major", "1")

    def test_check_diagnostics_identifies_preexisting_changes(self):
        from copy import deepcopy
        from seventh_regression import compare_traces

        r = dict(target="C major", after="C minor", confidence=0., flip=None, prior_margin=-.04)
        old = {"case": r}
        new = deepcopy(old)
        new["case"].update(after="C major", flip="minor->major", final_margin=.02)
        raw = {"case": dict(target="C major", baseline=["C minor", 0], candidate=["C major", 0])}
        compare_traces(raw, old, new)
        new["case"]["prior_margin"] = 0.01
        with self.assertRaisesRegex(ValueError, "pre-existing"):
            compare_traces(raw, old, new)

    def test_unchanged_total_cannot_hide_an_abstention_reason_switch(self):
        from copy import deepcopy
        from seventh_regression import follow9

        old = {}
        for j in range(768):
            reason = None if j < 422 else "count" if j < 671 else "no-triad"
            old[f"parallel-{j:03}/0/M/short/12"] = dict(
                reject=reason, target="C major", after=None if reason else "C minor",
                target_contrast=.5 if j < 226 else .8, support={"gap": .3 if j < 417 else .05})
        new = deepcopy(old)
        partition = follow9(old, new)
        self.assertEqual(len(partition["unknown"]), 346)
        i, j = partition["unknown"][0], partition["unknown"][-1]
        new[i]["reject"], new[j]["reject"] = new[j]["reject"], new[i]["reject"]
        with self.assertRaisesRegex(ValueError, "abstention"):
            follow9(old, new)

    def test_selected_batch_and_compiled_private_comparison(self):
        from hashlib import sha256
        import shutil
        import subprocess
        from calibrate import ROOT, before_seventh
        from mode_build import ESTIMATOR
        from seventh_lock import SELECTED, SOURCES
        from seventh_patch import MODULE
        from seventh_train import sources

        original = before_seventh((ROOT / ESTIMATOR).read_text(encoding="utf-8"))
        for name, content in sources(original, SELECTED).items():
            self.assertEqual(sha256(content).hexdigest(), SOURCES[name])
            self.assertEqual((ROOT / name).read_text(encoding="utf-8").encode(), content)
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            shutil.copytree(ROOT / "src", work / "src")
            # Attach unit tests only in this build, leaving the selected source intact.
            target = (work / MODULE).parent / "rescore"
            target.mkdir()
            shutil.copyfile(MODULES / "seventh_contracts.rs", target / "contracts.rs")
            with (work / MODULE).open("a", encoding="utf-8") as out:
                out.write("\n#[cfg(test)] mod contracts;\n")
            binary = work / "contracts.exe"
            subprocess.run(["rustc", "--edition=2024", "-F", "unsafe_code", "--test",
                            work / "src/lib.rs", "-o", binary], check=True)
            log = subprocess.check_output([binary, "tonality::rescore::contracts::"], text=True)
            self.assertIn("2 passed", log)

    def test_wav_probe_changes_only_the_third_and_inverts_the_second_channel(self):
        from array import array
        from io import BytesIO
        import wave
        from seventh_wav import encode, samples

        a, b = (samples(11025, 0, third) for third in (3, 4))
        self.assertEqual(len(a), 45937)
        self.assertEqual(a[:7350], b[:7350])
        self.assertNotEqual(a[7350:11025], b[7350:11025])
        self.assertEqual(a[11025:], b[11025:])
        for c in (1, 2):
            with wave.open(BytesIO(encode(11025, a, c))) as inp:
                self.assertEqual(inp.getparams()[:4], (c, 2, 11025, len(a)))
                decoded = array("h", inp.readframes(len(a)))
            self.assertEqual(decoded[::c], a)
            if c == 2:
                self.assertEqual(decoded[1::2], array("h", (-s for s in a)))

    def test_seventh_bound_does_not_add_a_prior_challenge(self):
        from seventh_tables import ceiling

        def wrong(gap):
            return dict(target="C major", before="C minor", after="C minor",
                        support={"gap": gap}, seventh_delta=-.2, span=.8, prior_margin=-.02)

        old = {"in": wrong(.18), "out": wrong(.21)}
        rescued = dict(after="C major")
        self.assertEqual(ceiling(old, {"in": rescued, "out": old["out"]}, old), (2, 2, 1, 1, 1, 1))
        with self.assertRaises(ValueError):
            ceiling(old, {"in": rescued, "out": rescued}, old)
