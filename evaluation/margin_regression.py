"""Post-lock replication and regression for #8. No tuning or network access."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import wave

from calibrate import ROOT
from margin_build import BASE, SIZE, driver, measure, stage_corpus
from margin_lock import PLAN, SELECTED, SOURCE
from margin_metrics import gates, invariant_failures, panel
from margin_trace import previous
from margin_train import changed
from mode_build import BASE as V2, ESTIMATOR, digest, extract, git
from mode_metrics import delta
from mode_pairs import paired
from mode_regression import build, cc0, cohort, legacy, observed
from mode_stability import CHECK, compare
from mode_tables import panel as previous_panel, single_borrowed
from mode_trace import TRAINING, observe, trace
from regression_v2 import VERSIONS


def archives(work, lock):
    for revision, parent in ((lock, PLAN), (PLAN, BASE)):
        if not re.fullmatch(r"[0-9a-f]{40}", revision) or git(
                "show", "-s", "--format=%P", revision).decode().strip() != parent:
            raise ValueError("expected the implementation lock immediately after the plan")
    trees = {k: extract(work / k, rev) for k, rev in zip(VERSIONS, (BASE, lock), strict=True)}
    old, new = trees.values()
    diff = git("diff", "--name-only", BASE, lock, "--", "src", "Cargo.toml", "Cargo.lock",
               "LICENSE-APACHE", "LICENSE-MIT").decode().splitlines()
    if diff != [ESTIMATOR]:
        raise ValueError(f"unexpected implementation changes {diff}")
    expected = changed((old / ESTIMATOR).read_text(encoding="utf-8"), SELECTED).encode()
    if digest(new / ESTIMATOR) != SOURCE or (new / ESTIMATOR).read_bytes() != expected:
        raise ValueError("source differs from the selected training build")
    # Check the actual renderer, helpers and decision rules on disk as well as in the lock.
    files = git("diff", "--name-only", BASE, PLAN, "--", "evaluation").decode().splitlines()
    files.extend("evaluation/" + name for name in (
        "calibration/corpus.rs", "calibration/holdout_v2.rs", "calibration/mode_corpus.rs",
        "calibration/mode_pairs.rs", "calibration/mode_legacy.rs", "regression_v2.py",
        "mode_build.py", "mode_train.py", "mode_tables.py", "mode_regression.py",
        "open_loops.py", "loop_sources.py", "modes.py", "phase.py"))
    for path in files:
        if path.endswith("test_margin.py"):
            continue
        content = git("show", f"{PLAN}:{path}")
        if (new / path).read_bytes() != content or (ROOT / path).read_bytes().replace(b"\r\n", b"\n") != content:
            raise ValueError("plan or input drift: " + path)
    for path in (old / "tests").glob("*.rs"):
        if not (new / "tests" / path.name).read_bytes().startswith(path.read_bytes()):
            raise ValueError("existing test changed: " + path.name)
    return trees


def folder(work, name):
    path = work / name
    path.mkdir()
    return path


def stability(work, trees, libs, rows, jobs, alerts):
    # measure() already staged just the independent cells in this directory.
    code = CHECK.replace("corpus::mode_corpus", "corpus::margin_corpus")
    code += "\nfn main() {" + driver(True).split("fn main() {", 1)[1]
    counts = compare(work, trees, libs, rows, code, jobs, preserve_flips=True)
    a, b = (counts[k] for k in VERSIONS)
    for name, v in counts.items():
        if v["gain_key"] != SIZE or v["seam"] != SIZE:
            alerts.append("gain or seam " + name)
    for step in ("-2", "+2"):
        if 10000 * (a[step] - b[step]) > 50 * SIZE:
            alerts.append("replication tracking " + step)
    return counts


def tracked_errors(v2, trace_rows, alerts):
    old, new = (trace_rows[v] for v in VERSIONS)
    if not v2.keys() == old.keys() == new.keys():
        raise ValueError("v2 IDs changed")
    groups = {"residual": [], "fixed": []}
    for identity, r in v2.items():
        target = r["target"]
        root, mode = target.split()
        if target != old[identity]["target"] or target != new[identity]["target"]:
            raise ValueError("changed v2 annotation")
        if mode != "major" or r["after"] != root + " minor":
            continue
        group = "fixed" if r["before"] == target else "residual"
        expected = target if group == "fixed" else r["after"]
        if old[identity]["after"] != expected:
            raise ValueError("inconsistent #7 reference at " + identity)
        groups[group].append(identity)
        if group == "fixed" and new[identity]["after"] != target:
            alerts.append("relapse " + identity)
    if (len(groups["residual"]), len(groups["fixed"])) != (33, 31):
        raise ValueError("missing original major errors")
    return {k: sorted(v) for k, v in groups.items()}


def check_previous(work, tree, libs, jobs, report):
    raw = paired(folder(work, "previous"), libs, jobs, reserved=True)
    rows = raw["rows"]
    report["previous"] = raw
    alerts = report["alerts"]
    alerts.extend(invariant_failures(rows, "candidate"))
    table = previous_panel(rows, "candidate")
    for key, value in (("parallel", 6140), ("parallel/major", 1983),
                       ("parallel/minor", 4157), ("single/major", 167),
                       ("parallel/short", None), ("relative", None)):
        if value is not None and table[key]["baseline"]["key"] != value:
            raise ValueError("unexpected #7 reference for " + key)
        if delta(table[key]) < 0:
            alerts.append("#7 " + key)
    diagnostic = previous(folder(work, "prior_trace"), tree)
    if diagnostic.keys() != {i for i in rows if single_borrowed(i) and "/M/" in i}:
        raise ValueError("incorrect #7 single-third IDs")
    for i, row in diagnostic.items():
        if row["target"] != rows[i]["target"] or row["after"] != rows[i]["baseline"][0]:
            raise ValueError("wrong #7 trace")
    report["previous_trace"] = diagnostic


def replication_trace(work, lock, version):
    tree = archives(work, lock)[version]
    stage_corpus(work, True)
    code = TRAINING.replace("mode_corpus", "margin_corpus").replace("cases(false)", "cases(true)")
    rows = observe(work, tree, code)
    if len(rows) != SIZE:
        raise ValueError("incomplete independent diagnostic")
    return rows


def run(work, lock, source, jobs):
    trees = archives(work, lock)
    report = dict(base=BASE, plan=PLAN, lock=lock, selected=SELECTED, builds={}, alerts=[])
    alerts = report["alerts"]
    binaries, libs = build(work, trees, report)
    print("Independent replication", file=sys.stderr, flush=True)
    fresh = folder(work, "replicate")
    report["replication"] = measure(fresh, libs, jobs, reserved=True)
    rows = report["replication"]["rows"]
    alerts.extend(invariant_failures(rows, "candidate"))
    table = panel(rows, "candidate")
    alerts.extend(gates(table))
    print("Replication gates", alerts, file=sys.stderr, flush=True)
    print("Matched v1, v2, ordinary recordings and CLI", file=sys.stderr, flush=True)
    records = legacy(work, libs, binaries, report)
    for name in ("v1", "v2"):
        matched = list(records[name].values())
        report[name] = cohort(name, matched, alerts)
        if any((p.old and p.old.split()[0]) != (p.new and p.new.split()[0]) for p in matched):
            alerts.append(name + " tonic or availability")
    report["trace"] = observed(work, trees, records["v2"])
    original = trace(folder(work, "original"), extract(work / "v2", V2))
    report["tracked"] = tracked_errors(original, report["trace"], alerts)
    print("#7 replication and primary diagnostic", file=sys.stderr, flush=True)
    check_previous(work, trees["baseline"], libs, jobs, report)
    print("Verified CC0", file=sys.stderr, flush=True)
    if source:
        try:
            cc0(source, binaries, report)
            if delta(report["cc0"]["family/microlag"]) < 0:
                alerts.append("Microlag")
        except (OSError, ValueError, wave.Error, subprocess.CalledProcessError) as exc:
            print(f"CC0 failed: {exc}", file=sys.stderr)
            alerts.append("incomplete CC0")
    else:
        alerts.append("missing CC0")
    print("Gain, seam, transposition and pre-vote checks", file=sys.stderr, flush=True)
    report["stability"] = stability(fresh, trees, libs, rows, jobs, alerts)
    for version in VERSIONS:
        for kind, path in (("cli", binaries[version]), ("lib", libs[version])):
            if digest(path) != report["builds"][version][kind]:
                raise ValueError("binary changed during comparison")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", required=True)
    parser.add_argument("--observe", choices=VERSIONS, help="independent stage trace only")
    parser.add_argument("--cc0", type=Path, help="directory containing pulse/ and microlag/")
    parser.add_argument("--jobs", type=int, choices=range(1, 33), default=4)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-regression-") as tmp:
        if args.observe:
            data = replication_trace(Path(tmp), args.lock, args.observe)
            print(json.dumps(data, sort_keys=True, allow_nan=False))
            sys.exit(0)
        report = run(Path(tmp), args.lock, args.cc0, args.jobs)
    print(json.dumps(report, sort_keys=True, allow_nan=False))
    if report["alerts"]:
        sys.exit("hold: " + ", ".join(report["alerts"]))
