"""Observe #8 stages. Pre-lock commands only cover the reference implementation."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mode_build import corpus, extract
from margin_build import BASE, SIZE, stage_corpus
from mode_trace import TRAINING, observe, summary, trace

SINGLE = """
fn main() {
    for x in corpus::mode_corpus::cases(true) {
        if x.case.family < 12 && x.case.mode == Some(Mode::Major)
            && x.variant % 2 == 0 && x.variant / 8 % 3 != 0 {
            let (rate, pcm) = x.render();
            trace(&x.id(), x.case.tonic, x.case.mode, rate, &pcm);
        }
    }
}
"""


def previous(work, tree):
    """The former replication is now regression only."""
    corpus(work, fresh=True)
    rows = observe(work, tree, SINGLE)
    if len(rows) != 2304:
        raise ValueError("incomplete #7 primary diagnostic")
    return rows


def training(work, tree):
    stage_corpus(work, False)
    rows = observe(work, tree, TRAINING.replace("mode_corpus", "margin_corpus"))
    if len(rows) != SIZE:
        raise ValueError("incomplete #8 training trace")
    return rows


def stage(row):
    """Group decisions by the earliest major/minor preference, not causality."""
    root, _, mode = row["target"].partition(" ")
    if not mode:
        return "unlabelled"
    opposite = root + (" minor" if mode == "major" else " major")
    if row["reject"]:
        return "unknown/" + row["reject"]
    if row["after"] == row["target"]:
        return "correct"
    if row["after"] != opposite:
        return "other"
    if row["before"] != row["after"]:
        return "final"
    for key in ("profile", "relative", "refined"):
        if key in row and row[key]["difference"] * (1 if mode == "major" else -1) < 0:
            return key
    return "tie"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    panels = {"v2": trace, "previous": previous, "training": training}
    parser.add_argument("panel", choices=panels)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-stages-") as tmp:
        work = Path(tmp)
        tree = extract(work / "baseline", BASE)
        rows = panels[args.panel](work, tree)
    print(json.dumps(summary(rows), sort_keys=True), file=sys.stderr)
    print(Counter(map(stage, rows.values())), file=sys.stderr)
    print(json.dumps(rows, sort_keys=True, allow_nan=False))
