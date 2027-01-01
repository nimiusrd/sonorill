"""Measure #8 controls or choose a candidate. No replication option."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from calibrate import replace_once
from margin_build import BASE, measure
from margin_metrics import decide
from margin_patch import CANDIDATES, edits
from mode_build import ESTIMATOR, extract, library
from mode_train import control

CONTROLS = ("common_profile", "no_relative", "no_seventh", "no_discount")


def changed(code, name):
    if name == "no_discount":
        return replace_once(code, "let triad = signal.triads.strength(root);",
                            "let triad = 0.0 * signal.triads.strength(root);")
    if name in CONTROLS:
        return control(code, name)
    for old, new in edits(name):
        code = replace_once(code, old, new)
    return code


def run(work, action, jobs):
    tree = extract(work / "main", BASE)
    code = (tree / ESTIMATOR).read_text(encoding="utf-8")
    libs = {"baseline": library(work, tree, "baseline")}
    sources = {}
    for name in CONTROLS if action == "controls" else CANDIDATES:
        dest = work / name
        shutil.copytree(tree / "src", dest / "src")
        source = changed(code, name).encode()
        (dest / ESTIMATOR).write_bytes(source)
        sources[name] = sha256(source).hexdigest()
        libs[name] = library(work, dest, name)
    print("Comparing", ", ".join(libs), file=sys.stderr, flush=True)
    report = measure(work, libs, jobs, reserved=False)
    report.update(base=BASE, action=action, sources=sources)
    if action == "candidates":
        report["failures"], report["selected"] = decide(report["rows"])
        print(report["failures"], report["selected"], file=sys.stderr)
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["controls", "candidates"])
    parser.add_argument("--jobs", type=int, choices=range(1, 33), default=4)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-margin-") as tmp:
        log = run(Path(tmp), args.action, args.jobs)
    print(json.dumps(log, sort_keys=True, allow_nan=False))
