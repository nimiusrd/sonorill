"""Post-lock comparison of full archives for #10. No selection or network access."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import wave

from calibrate import ROOT
from margin_build import BASE as SEVEN, measure as ninth
from margin_metrics import invariant_failures, panel as ninth_panel, parallel_factors
from margin_regression import folder, tracked_errors
from margin_tables import matched
from mode_build import BASE as FIVE, ESTIMATOR, digest, extract, git, library, runner
from mode_metrics import delta
from mode_pairs import paired
from mode_regression import build, cc0, cohort, legacy, observed as observe_v2
from mode_stability import CHECK, compare
from mode_tables import panel as seventh_panel
from mode_trace import trace
from regression_v2 import VERSIONS
from seventh_build import BASE, SIZE, driver, measure
from seventh_lock import PLAN, SELECTED, SOURCES
from seventh_metrics import check_grid, gates, invariants, panel
from seventh_patch import MODULE
from seventh_trace import observed
from seventh_train import digests, sources

HISTOGRAMS = """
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


def archives(work, lock):
    for revision, parent in ((lock, PLAN), (PLAN, BASE)):
        if not re.fullmatch(r"[0-9a-f]{40}", revision) or git(
                "show", "-s", "--format=%P", revision).decode().strip() != parent:
            raise ValueError("expected consecutive reference, plan and lock")
    trees = {k: extract(work / k, rev) for k, rev in zip(VERSIONS, (BASE, lock), strict=True)}
    old, new = trees.values()
    changed = git("diff", "--name-only", BASE, lock, "--", "src", "Cargo.toml", "Cargo.lock",
                  "LICENSE-APACHE", "LICENSE-MIT").decode().splitlines()
    code = sources((old / ESTIMATOR).read_text(encoding="utf-8"), SELECTED)
    if set(changed) != {ESTIMATOR, MODULE} or digests(code) != SOURCES:
        raise ValueError("unexpected files or candidate digests")
    for path, expected in code.items():
        if (new / path).read_bytes() != expected:
            raise ValueError("different implementation at " + path)
    # Check the actual scripts invoked on this checkout as well as the lock.
    inputs = git("diff", "--name-only", BASE, PLAN, "--", "evaluation").decode().splitlines()
    inputs.extend("evaluation/" + name for name in (
        "calibration/corpus.rs", "calibration/holdout_v2.rs", "calibration/mode_corpus.rs",
        "calibration/margin_corpus.rs", "calibration/mode_pairs.rs", "calibration/mode_legacy.rs",
        "mode_build.py", "mode_metrics.py", "mode_regression.py", "mode_stability.py",
        "mode_pairs.py", "mode_trace.py", "mode_tables.py", "margin_build.py", "margin_metrics.py",
        "margin_regression.py", "margin_tables.py", "regression_v2.py", "open_loops.py",
        "loop_sources.py", "modes.py", "phase.py"))
    for path in inputs:
        if path.endswith("test_seventh.py"):
            continue
        expected = git("show", f"{PLAN}:{path}")
        if ((new / path).read_bytes() != expected or
                (ROOT / path).read_bytes().replace(b"\r\n", b"\n") != expected):
            raise ValueError("plan or input drift at " + path)
    for path in (old / "tests").glob("*.rs"):
        if not (new / "tests" / path.name).read_bytes().startswith(path.read_bytes()):
            raise ValueError("modified previous test " + path.name)
    return trees


def replay_training(work, lock, jobs, path):
    """Rebuild the locked pair independently of the eleven-way executable."""
    trees = archives(work, lock)
    log = json.loads(path.read_text(encoding="utf-8"))
    if (log["base"], log["selected"], log["sources"][SELECTED]) != (BASE, SELECTED, SOURCES):
        raise ValueError("unrelated training result")
    libs = {k: library(work, tree, k) for k, tree in trees.items()}
    actual = measure(work, libs, jobs, reserved=False)
    check_grid(actual["rows"], False)
    if log["rows"].keys() != actual["rows"].keys():
        raise ValueError("training IDs changed")
    for i, row in actual["rows"].items():
        ref = log["rows"][i]
        if (row["target"], row["baseline"], row["candidate"]) != (
                ref["target"], ref["baseline"], ref[SELECTED]):
            raise ValueError("candidate replay mismatch at " + i)
    return dict(verified=SIZE, selected=SELECTED, output=actual["output"])


def original_ids(work, observations, alerts):
    """Identify old errors by actual #5, #7 and #9 predictions in that order."""
    five = trace(folder(work, "five"), extract(work / "source5", FIVE))
    seven = trace(folder(work, "seven"), extract(work / "source7", SEVEN))
    nine, new = (observations[v] for v in VERSIONS)
    groups = tracked_errors(five, {"baseline": seven, "candidate": nine}, alerts)
    ids = {"#7": groups["fixed"], "#9": [], "remaining": []}
    for i in groups["residual"]:
        if nine[i]["after"] == nine[i]["target"]:
            ids["#9"].append(i)
        elif nine[i]["after"] == five[i]["after"]:
            ids["remaining"].append(i)
        else:
            raise ValueError("unexpected #9 outcome at " + i)
    if list(map(len, ids.values())) != [31, 22, 11]:
        raise ValueError("old v2 error partition changed")
    rows = {}
    for group, names in ids.items():
        for i in names:
            if group != "remaining" and new[i]["after"] != new[i]["target"]:
                alerts.append("relapse " + i)
            rows[i] = dict(group=group, target=five[i]["target"],
                           keys=[trace_rows[i]["after"] for trace_rows in (five, seven, nine, new)])
    return rows


def primary9(identity):
    if not identity.startswith("parallel-") or "/M/" not in identity:
        return False
    return {"one", "sixth", "b7"}.issubset(parallel_factors(int(identity.rsplit("/", 1)[1])))


def follow9(old, new):
    ids = {"minor": [], "unknown": []}
    for i, a in old.items():
        if not primary9(i):
            continue
        if a["after"] is None and a["reject"]:
            if a["reject"] != new[i]["reject"] or new[i]["after"] is not None:
                raise ValueError("abstention changed at " + i)
            ids["unknown"].append(i)
        elif a["after"] == a["target"].split()[0] + " minor":
            ids["minor"].append(i)
        else:
            raise ValueError("unexpected #9 result at " + i)
    cases = [old[i] for i in ids["minor"]]
    if (len(cases), sum(r["target_contrast"] <= .5 for r in cases),
        sum(r["support"]["gap"] > .1775 for r in cases)) != (422, 226, 417):
        raise ValueError("unexpected #9 errors")
    if Counter(old[i]["reject"] for i in ids["unknown"]) != {"count": 249, "no-triad": 97}:
        raise ValueError("unexpected #9 rejection reasons")
    return {k: sorted(v) for k, v in ids.items()}


def compare_traces(raw, old, new):
    if old.keys() != new.keys() or not old.keys() <= raw.keys():
        raise ValueError("mismatched observer IDs")
    matched(old, raw, "baseline")
    matched(new, raw, "candidate")
    ignored = {"challenge", "margin", "flip", "after", "confidence", "final_margin", "final_delta"}
    for i, a in old.items():
        b = new[i]
        if any(a.get(k) != b.get(k) for k in (a.keys() | b.keys()) - ignored):
            raise ValueError("pre-existing stages changed at " + i)
        if a["flip"] and b["after"] != a["after"]:
            raise ValueError("reversed an accepted decision at " + i)


def history(work, libs, jobs, report):
    panels = {
        "pr7": (paired, seventh_panel, (6765, 2480, 4285, 4007, 377, 305)),
        "pr9": (ninth, ninth_panel, (4669, 1641, 3028, 3146, 98, 306)),
    }
    for name, (run, summarize, reference) in panels.items():
        print(name, file=sys.stderr, flush=True)
        report[name] = run(folder(work, name), libs, jobs, reserved=True)
        rows = report[name]["rows"]
        report["alerts"].extend(invariant_failures(rows, "candidate"))
        table = summarize(rows, "candidate")
        cohorts = ("parallel", "parallel/major", "parallel/minor", "parallel/short",
                   "single/major", "relative")
        if name == "pr9":
            cohorts += ("single/no-b7/major", "single/b7/major")
            reference += (98, 0)
        for k, expected in zip(cohorts, reference, strict=True):
            if table[k]["baseline"]["key"] != expected:
                raise ValueError("baseline drift in " + name + "/" + k)
            if delta(table[k]) < 0:
                report["alerts"].append(name + "/" + k)


def diagnostics(work, trees, jobs, report):
    with ThreadPoolExecutor(max_workers=min(4, jobs)) as pool:
        traces = {(p, v): pool.submit(observed, folder(work, p + "-" + v), trees[v], p)
                  for p in ("previous", "replication") for v in VERSIONS}
        for p, group in (("previous", "pr9"), ("replication", "replication")):
            old, new = (traces[p, v].result() for v in VERSIONS)
            compare_traces(report[group]["rows"], old, new)
            report[group]["trace"] = dict(baseline=old, candidate=new)
            if p == "previous":
                report["tracked9"] = follow9(old, new)


def stability(work, trees, libs, report, jobs):
    # Use the very same held-out grid as in the paired comparison.
    code = CHECK.replace("corpus::mode_corpus", "corpus::seventh_corpus")
    code += "\nfn main() {" + driver(True).split("fn main() {", 1)[1]
    rows = report["replication"]["rows"]
    counts = compare(work, trees, libs, rows, code, jobs, preserve_flips=True)
    for key, values in counts.items():
        if values["seam"] != SIZE or values["gain_key"] != SIZE:
            report["alerts"].append("seam or gain " + key)
    a, b = (counts[v] for v in VERSIONS)
    for shift in ("-2", "+2"):
        if 10000 * (a[shift] - b[shift]) > 50 * SIZE:
            report["alerts"].append("tracking " + shift)
    report["stability"] = counts


def run(work, lock, directory, jobs):
    trees = archives(work, lock)
    result = dict(base=BASE, plan=PLAN, lock=lock, selected=SELECTED, builds={}, alerts=[])
    alerts = result["alerts"]
    binaries, libs = build(work, trees, result)
    print("New independent replication", file=sys.stderr, flush=True)
    fresh = folder(work, "replicate")
    result["replication"] = measure(fresh, libs, jobs, reserved=True)
    rows = result["replication"]["rows"]
    check_grid(rows, True)
    alerts.extend(invariants(rows, "candidate"))
    alerts.extend(gates(panel(rows, "candidate")))
    print("Replication gates", alerts, file=sys.stderr, flush=True)
    print("v1, v2, CLI, recording and public chroma", file=sys.stderr, flush=True)
    subprocess.run([runner(work, HISTOGRAMS, libs, "histograms")], check=True)
    result["histograms"] = 4096
    records = legacy(work, libs, binaries, result)
    for name in ("v1", "v2"):
        cases = list(records[name].values())
        result[name] = cohort(name, cases, alerts)
        if any((p.old and p.old.split()[0]) != (p.new and p.new.split()[0]) for p in cases):
            alerts.append(name + " tonic or availability")
    result["trace"] = observe_v2(work, trees, records["v2"])
    result["tracked"] = original_ids(work, result["trace"], alerts)
    history(work, libs, jobs, result)
    print("Observer checks and #9 outcomes", file=sys.stderr, flush=True)
    diagnostics(work, trees, jobs, result)
    print("Verified CC0", file=sys.stderr, flush=True)
    if directory:
        try:
            cc0(directory, binaries, result)
            if delta(result["cc0"]["family/microlag"]) < 0:
                alerts.append("Microlag")
            for _, _, _, old, new in result["changes"]:
                if (old and old.split()[0]) != (new and new.split()[0]):
                    alerts.append("CC0 tonic or availability")
        except (OSError, ValueError, wave.Error, subprocess.CalledProcessError) as exc:
            print(f"CC0 failed: {exc}", file=sys.stderr)
            alerts.append("incomplete CC0")
    else:
        alerts.append("missing CC0")
    print("Seams, gain, transpositions and accepted reversals", file=sys.stderr, flush=True)
    stability(fresh, trees, libs, result, jobs)
    for version in VERSIONS:
        for kind, path in (("cli", binaries[version]), ("lib", libs[version])):
            if digest(path) != result["builds"][version][kind]:
                raise ValueError("binary changed during comparison")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", required=True)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--cc0", type=Path, help="full regression with pulse/ and microlag/")
    action.add_argument("--replay-training", type=Path, help="check the training JSON only")
    parser.add_argument("--jobs", type=int, choices=range(1, 33), default=4)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-seventh-regression-") as tmp:
        if args.replay_training:
            print(json.dumps(replay_training(Path(tmp), args.lock, args.jobs, args.replay_training)))
            sys.exit(0)
        report = run(Path(tmp), args.lock, args.cc0, args.jobs)
    print(json.dumps(report, sort_keys=True, allow_nan=False))
    if report["alerts"]:
        sys.exit("hold: " + ", ".join(report["alerts"]))
