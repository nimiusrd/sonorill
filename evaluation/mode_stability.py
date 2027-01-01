"""Supplementary post-lock checks on all independent patterns. No selection."""
import argparse
from collections import Counter
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from calibrate import MODULES, replace_once
from mode_build import ESTIMATOR, corpus, library, runner
from mode_regression import archives
from open_loops import shifted_match
from regression_v2 import VERSIONS

CHECK = r"""
use baseline::{Key, Mode, PITCH_CLASSES};
mod corpus;
use corpus::mode_corpus::{Exercise, cases};

fn compare(x: Exercise) -> String {
    let (rate, pcm) = x.render();
    let mut cut = pcm.clone();
    cut.rotate_left(pcm.len() / 5 + 1);
    let quiet: Vec<_> = pcm.iter().map(|s| s * 0.125).collect();
    macro_rules! check {
        ($engine:ident, $control:ident) => {{
            let analyze = |data: &[f32]| $engine::Tonality::from_loop(rate, 1, data).unwrap();
            let a = analyze(&pcm);
            let initial = $control::Tonality::from_loop(rate, 1, &pcm).unwrap();
            assert_eq!(a.key.map(|k| k.tonic), initial.key.map(|k| k.tonic));
            assert!(a.confidence <= initial.confidence, "{}", x.id());
            let b = analyze(&cut);
            assert_eq!(a.key, b.key, "{}", x.id());
            assert_eq!(a.confidence.to_bits(), b.confidence.to_bits());
            assert_eq!(a.chroma.map(f64::to_bits), b.chroma.map(f64::to_bits));
            (a.key.map(|k| k.to_string()).unwrap_or_default(), a.key == analyze(&quiet).key,
             initial.key.map(|k| k.to_string()).unwrap_or_default())
        }};
    }
    let (a, va, before) = check!(baseline, pre_baseline);
    let (b, vb, other) = check!(candidate, pre_candidate);
    assert_eq!(before, other);
    format!("{}\t{a}\t{b}\t{va}\t{vb}\t{before}", x.id())
}
"""


def run(work, report, jobs):
    trees = archives(work, report["lock"])
    libs = {k: library(work, v, k) for k, v in trees.items()}
    corpus(work, fresh=True)
    main = (MODULES / "mode_pairs.rs").read_text(encoding="utf-8").split("fn main() {", 1)[1]
    code = CHECK + "\nfn main() {" + main.replace("cfg!(replication)", "true")
    rows = report["replication"]["rows"]
    if len(rows) != 14496:
        raise ValueError("incomplete replication")
    return compare(work, trees, libs, rows, code, jobs)


def compare(work, trees, libs, rows, driver_code, jobs, *, preserve_flips=False):
    libs = libs.copy()
    # Observe the pre-vote public key and confidence in throwaway copies.
    # Compare to the unmodified builds used for the actual measurements.
    for name, tree in trees.items():
        dest = work / ("pre_" + name)
        shutil.copytree(tree / "src", dest / "src")
        path = dest / ESTIMATOR
        code = replace_once(path.read_text(encoding="utf-8"), "if advantage >= 0.01 {",
                            "if false && advantage >= 0.01 {")
        path.write_text(code, encoding="utf-8")
        libs["pre_" + name] = library(work, dest, "pre_" + name)
    binary = runner(work, driver_code, libs, "stability")
    seen = set()
    counts = {k: Counter() for k in VERSIONS}
    for line in subprocess.check_output([binary, str(jobs)], text=True).splitlines():
        identity, old, new, va, vb, initial = line.split("\t")
        if identity in seen:
            raise ValueError("duplicate input")
        if preserve_flips and old != initial and old != new:
            raise ValueError("reversed an existing flip")
        seen.add(identity)
        for v, key, same in zip(VERSIONS, (old, new), (va, vb), strict=True):
            if (key or None) != rows[identity][v][0]:
                raise ValueError("replication key mismatch")
            target = rows[identity]["target"]
            if identity.startswith("parallel-") and initial != key:
                counts[v]["parallel_flips"] += 1
                counts[v]["parallel_saved"] += target == key
                counts[v]["parallel_lost"] += target == initial
            counts[v]["seam"] += 1
            counts[v]["gain_key"] += same == "true"
            # Compare actual re-syntheses, without resampling. As in the
            # CC0 check, an abstention on either side counts as a miss.
            family, tonic, mode, length, variant = identity.split("/")
            for shift in (-2, 2):
                other = "/".join([family, str((int(tonic) + shift) % 12), mode, length, variant])
                counts[v][f"{shift:+}"] += shifted_match(
                    key or None, rows[other][v][0], shift, mode == "root")
    if seen != rows.keys():
        raise ValueError("incomplete stability check")
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("--jobs", type=int, choices=range(1, 33), default=4)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-stability-") as tmp:
        print(json.dumps(run(Path(tmp), json.loads(args.report.read_text()), args.jobs), indent=2))
