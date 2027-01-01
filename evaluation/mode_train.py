"""Ablations and candidate comparisons on the even-ID split only."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from calibrate import ROOT, replace_once
from mode_build import BASE, ESTIMATOR, extract, library
from mode_metrics import CANDIDATES, fresh_gates, groups, select
from mode_pairs import paired, pairs
from mode_patch import edits

CONTROLS = ("no_sixth", "no_relative", "no_seventh", "half_early", "double_early",
            "half_final", "double_final", "common_profile")


def control(code, name):
    if name == "no_sixth":
        text = "tuning::SIXTH_WEIGHT * sixth"
        return replace_once(code, text, "0.0 * " + text)
    if name == "no_relative":
        text = "self.loop_evidence(chroma).into_iter().enumerate() {"
        return replace_once(code, text, text + "\nlet change = change * 0.0;")
    if name == "no_seventh":
        text = "major[i] -= parallel;"
        return replace_once(code, text, "let parallel = parallel * 0.0;\n" + text)
    if name == "common_profile":
        text = "(tuning::LOOP_MAJOR, tuning::LOOP_MINOR)"
        return replace_once(code, text, """{
            let (mut a, mut b) = (tuning::LOOP_MAJOR, tuning::LOOP_MINOR);
            for i in 0..12 {
                if i != 3 && i != 4 {
                    a[i] = (a[i] + b[i]) * 0.5;
                    b[i] = a[i];
                }
            }
            (a, b)
        }""")
    if name not in CONTROLS:
        raise ValueError("unknown control")
    scale = "0.5" if name.startswith("half") else "2.0"
    numerator = "thirds" if name.endswith("early") else "(c(3) + c(4))"
    return replace_once(code, numerator + " / tuning::THIRD_FLOOR",
                        numerator + f" / ({scale} * tuning::THIRD_FLOOR)")


def candidate(code, name, dest):
    if name not in CANDIDATES:
        raise ValueError("unknown candidate")
    path = "src/tonality/triads.rs"
    shutil.copyfile(ROOT / path, dest / path)
    for old, new in edits(name):
        code = replace_once(code, old, new)
    return code


def run(work, action, jobs):
    original = extract(work / "v2", BASE)
    code = (original / ESTIMATOR).read_text(encoding="utf-8")
    libs = {"baseline": library(work, original, "baseline")}
    sources = {}
    for name in CONTROLS if action == "controls" else CANDIDATES:
        dest = work / name
        shutil.copytree(original / "src", dest / "src")
        if action == "controls":
            changed = control(code, name)
        else:
            changed = candidate(code, name, dest)
        (dest / ESTIMATOR).write_text(changed, encoding="utf-8")
        sources[name] = sha256(changed.encode()).hexdigest()
        libs[name] = library(work, dest, name)
    print(f"Measuring {', '.join(libs)}", file=sys.stderr, flush=True)
    result = paired(work, libs, jobs, reserved=False)
    result.update(base=BASE, action=action, sources=sources)
    if action == "candidates":
        tables = {k: groups(list(pairs(result["rows"], k))) for k in CANDIDATES}
        result["failures"] = {k: fresh_gates(v) for k, v in tables.items()}
        result["selected"] = select(tables)
        result["triads"] = sha256((ROOT / "src/tonality/triads.rs").read_bytes().replace(b"\r\n", b"\n")).hexdigest()
        print(result["failures"], result["selected"], file=sys.stderr)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["controls", "candidates"])
    parser.add_argument("--jobs", type=int, default=4, choices=range(1, 33))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-contrasts-") as temp:
        data = run(Path(temp), args.action, args.jobs)
    print(json.dumps(data, sort_keys=True))
