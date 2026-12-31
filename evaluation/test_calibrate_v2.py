"""Pre-search checks. Only the separate counterexample test refers to the v1 draw."""
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import calibrate
import calibrate_v2 as v2


class ConstrainedCalibrationTest(unittest.TestCase):
    def test_metadata_and_constraints(self):
        v2.run("audit")

    def test_search_uses_only_training_cells_and_no_history(self):
        with TemporaryDirectory() as tmp, patch("calibrate.subprocess.check_output") as git:
            root = Path(tmp)
            v2.stage(root)
            git.assert_not_called()
            files = {p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file()}
            self.assertTrue(all(name.endswith(".rs") for name in files))
            self.assertEqual(
                {name for name in files if "/" in name and name.startswith("tonality/")},
                {"tonality/contracts.rs", "tonality/trial.rs"},
            )
            self.assertFalse({"main.rs", "holdout_v2.rs", "measure.rs"} & files)
            self.assertFalse(any("locked" in name or "tuning" in name for name in files))
            self.assertNotIn("tuning::", (root / "tonality.rs").read_text(encoding="utf-8"))
            self.assertNotIn("847817", (root / "tonality/trial.rs").read_text(encoding="utf-8"))

            def cells(path):
                return re.findall(r'"([0-6]{8})"', (path / "corpus.rs").read_text(encoding="utf-8"))

            self.assertEqual(cells(root), [c for i, c in enumerate(cells(calibrate.MODULES))
                                           if i % 4 != 3])
            self.assertEqual(len(cells(root)), 30)

    def test_v1_proposal_fails_because_both_votes_clip(self):
        # A separate binary with no search entry point. Prove this is the
        # frozen vector byte-for-byte and exercise the very first gate.
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            v2.stage(root)
            main = root / "lib.rs"
            main.write_text(calibrate.replace_once(
                main.read_text(encoding="utf-8"), v2.SEARCH, "tonality::trial::regression();"
            ), encoding="utf-8")
            with (root / "tonality" / "trial.rs").open("a", encoding="utf-8") as trial:
                trial.write(r"""
pub(crate) fn regression() {
    let p = space::draw(847817);
    CURRENT.set(p);
    let mut s = ChromaAccumulator::default();
    s.bass[0] = 1.;
    s.bass[7] = 1.;
    for i in [0, 3, 7] { s.roots[i] = 1.; }
    let clipped = loop_votes(&s);
    assert_eq!((clipped[0], clipped[7]), (0.03125, 0.03125));
    assert!(!triad_votes());
    let gates = requirements();
    assert!(matches!(evaluate(847817, &gates, &[]), Err(0)));

    // Probe the raw votes using only a wider ceiling in this fixture.
    CURRENT.set(Params { tonic_limit: 1., ..p });
    let raw = loop_votes(&s);
    assert!((raw[0] - 0.081229).abs() < 1e-6);
    assert!((raw[7] - 0.051335).abs() < 1e-6);
    assert!(!triad_votes()); // the tonic no longer reaches the cap
    CURRENT.set(Params {root_weight: 2., tonic_gain: 1., tonic_limit: 0.28, ..Params::default()});
    assert!(triad_votes());
    print!("{}", p.source());
}
""")
            source = subprocess.check_output([v2.build(root)], cwd=root)
        frozen = (calibrate.MODULES / "locked.rs").read_bytes().replace(b"\r\n", b"\n")
        self.assertEqual(v2.formatted(source), frozen)
