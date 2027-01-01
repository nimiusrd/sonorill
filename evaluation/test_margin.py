"""Issue #8. Symbolic splits, the observer and the registered comparison rules."""
from copy import deepcopy
from pathlib import Path
import re
import shutil
import subprocess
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
    def test_weak_or_conflicting_thirds_cannot_challenge(self):
        # Exercise the private vote without adding a test hook to the library.
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            src = shutil.copytree(ROOT / "src", work / "src")
            shutil.copyfile(MODULES / "margin_contracts.rs", src / "tonality/margin_contracts.rs")
            with (src / "tonality.rs").open("a", encoding="utf-8") as f:
                f.write("\n#[cfg(test)] mod margin_contracts;\n")
            binary = work / "contracts.exe"
            subprocess.run(["rustc", "--edition=2024", "-F", "unsafe_code", "--test", src / "lib.rs",
                            "-o", binary], check=True)
            log = subprocess.check_output([binary, "tonality::margin_contracts::"], text=True)
            self.assertIn("1 passed", log)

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

    def test_old_failures_are_matched_by_id_and_relapses_are_visible(self):
        from margin_regression import tracked_errors

        v2 = {str(i): dict(target="C major", before="C minor" if i < 33 else "C major",
                           after="C minor") for i in range(64)}
        baseline = {k: dict(target=v["target"], after=v["before"]) for k, v in reversed(list(v2.items()))}
        candidate = deepcopy(baseline)
        candidate["0"]["after"] = "C major"
        data = dict(baseline=baseline, candidate=candidate)
        warnings = []
        groups = tracked_errors(v2, data, warnings)
        self.assertFalse(warnings)
        self.assertEqual(set(groups["residual"]), {str(i) for i in range(33)})
        self.assertEqual(set(groups["fixed"]), {str(i) for i in range(33, 64)})
        candidate["33"]["after"] = None
        tracked_errors(v2, data, warnings)
        self.assertEqual(warnings, ["relapse 33"])
        del candidate["35"]
        with self.assertRaises(ValueError):
            tracked_errors(v2, data, warnings)

    def test_matching_keys_do_not_hide_stage_or_confidence_drift(self):
        from margin_results import check_observers

        raw = {"x": dict(target="C major", baseline=["C major", 0], candidate=["C major", 0])}
        old = {"x": dict(target="C major", before="C major", after="C major", confidence=0.,
                         flip=None, selection={"second": "C minor"})}
        new = deepcopy(old)
        new["x"]["challenge"] = -0.04
        check_observers(raw, old, new)
        new["x"]["selection"]["second"] = "A minor"
        with self.assertRaises(ValueError):
            check_observers(raw, old, new)
        new = deepcopy(old)
        new["x"]["confidence"] = 0.01
        with self.assertRaises(ValueError):
            check_observers(raw, old, new)

    def test_stability_driver_against_actual_mode_changes(self):
        # Exercise both compiled drivers on one training cell in every key.
        # No Git history, holdout or external recordings are needed in CI.
        from calibrate import before_seventh, replace_once
        from margin_build import driver
        from margin_lock import selected_edits
        from mode_build import ESTIMATOR, library, runner
        from mode_pairs import compare as measure
        from mode_stability import CHECK, compare as stability

        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            stage_corpus(work, False)
            old = work / "old"
            shutil.copytree(ROOT / "src", old / "src")
            source = before_seventh((old / ESTIMATOR).read_text(encoding="utf-8"))
            for a, b in reversed(selected_edits()):
                source = replace_once(source, b, a)
            (old / ESTIMATOR).write_text(source, encoding="utf-8")
            trees = {"baseline": old, "candidate": ROOT}
            libs = {k: library(work, v, k) for k, v in trees.items()}
            # Exercise the public histogram path for every subset of the
            # twelve pitches, including silence and ambiguous voicings.
            histograms = """
fn main() {
    for mask in 0..4096 {
        let bins = std::array::from_fn(|i| if mask & (1 << i) == 0 { 0.0 } else { 1.0 });
        let a = baseline::Tonality::from_chroma(bins).unwrap();
        let b = candidate::Tonality::from_chroma(bins).unwrap();
        assert_eq!(a.key.map(|k| k.to_string()), b.key.map(|k| k.to_string()));
        assert_eq!(a.chroma.map(f64::to_bits), b.chroma.map(f64::to_bits));
        assert_eq!(a.confidence.to_bits(), b.confidence.to_bits());
    }
}
"""
            subprocess.run([runner(work, histograms, libs, "histograms")], check=True)
            code = replace_once(driver(False), "let exercises = cases(false);", """
    let exercises: Vec<_> = cases(false).into_iter().filter(|x|
        x.case.family == 6 && x.case.short && x.variant == 6
        && x.case.mode == Some(Mode::Minor)).collect();""")
            code = replace_once(code, "13344", "12")
            rows = measure(work, libs, 1, code, 12)["rows"]
            self.assertTrue(any(r["target"] != r["baseline"][0] for r in rows.values()))
            self.assertTrue(all(r["target"] == r["candidate"][0] for r in rows.values()))
            check = CHECK.replace("corpus::mode_corpus", "corpus::margin_corpus")
            check += "\nfn main() {" + code.split("fn main() {", 1)[1]
            counts = stability(work, trees, libs, rows, check, 1, preserve_flips=True)
            for key in ("seam", "gain_key", "-2", "+2"):
                self.assertEqual(counts["candidate"][key], 12, key)
