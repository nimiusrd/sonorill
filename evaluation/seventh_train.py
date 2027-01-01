"""Compare all preregistered versions on the even families. No holdout option."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from calibrate import replace_once
from mode_build import ESTIMATOR, extract, library
from seventh_build import BASE, measure
from seventh_metrics import decide
from seventh_patch import CANDIDATES, MODULE, edits, module


def sources(original, name):
    for a, b in edits(name):
        original = replace_once(original, a, b)
    return {ESTIMATOR: original.encode(), MODULE: module(name).encode()}


def digests(files):
    return {path: sha256(code).hexdigest() for path, code in files.items()}


def build(work, tree, name):
    folder = work / name
    shutil.copytree(tree / "src", folder / "src")
    files = sources((tree / ESTIMATOR).read_text(encoding="utf-8"), name)
    for path, code in files.items():
        (folder / path).write_bytes(code)
    return library(work, folder, name), digests(files)


def run(work, jobs):
    tree = extract(work / "reference", BASE)
    libs = {"baseline": library(work, tree, "baseline")}
    hashes = {}
    for name in CANDIDATES:
        libs[name], hashes[name] = build(work, tree, name)
    print("Training", *libs, file=sys.stderr, flush=True)
    result = measure(work, libs, jobs, reserved=False)
    result.update(base=BASE, sources=hashes)
    result["failures"], result["selected"] = decide(result["rows"])
    print(result["failures"], result["selected"], file=sys.stderr, flush=True)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jobs", type=int, choices=range(1, 33), default=4)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-seventh-") as tmp:
        data = run(Path(tmp), args.jobs)
    print(json.dumps(data, sort_keys=True, allow_nan=False))
