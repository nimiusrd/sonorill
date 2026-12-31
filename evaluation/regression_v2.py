"""Post-lock, paired loop regression. No search entry point and no network access."""
import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import wave

from calibrate import MODULES, PARAMS, ROOT
from calibrate_v2 import BASE, add_holdout
from calibration_regression import decline
from modes import labeled_files, relation
import open_loops

LOCKED = "evaluation/calibration/locked_v2.rs"
VERSIONS = ("baseline", "candidate")
EXPECTED = {  # n, labelled, short, short labelled, families
    "v2": (1536, 1152, 768, 576, 20),
    "v1": (864, 768, 432, 384, 10),
    "cc0": (59, 29, 20, 11, 9),
}


@dataclass(frozen=True)
class Pair:
    family: str
    short: bool
    target: str
    old: str | None
    new: str | None

    @property
    def mode(self):
        return self.target.partition(" ")[2] or "tonic-only"

    def outcome(self, key):
        if self.mode != "tonic-only":
            return relation(self.target, key)
        if key is None:
            return "unknown"
        return "tonic" if self.target == key.split()[0] else "other"


def summarize(rows):
    outcomes = [(r.outcome(r.old), r.outcome(r.new)) for r in rows]
    right = ("exact", "tonic")
    result = {
        "n": len(rows), "labelled": sum(r.mode != "tonic-only" for r in rows),
        "resolved_correct": sum(a == "unknown" and b in right for a, b in outcomes),
        "resolved_wrong": sum(a == "unknown" and b not in (*right, "unknown") for a, b in outcomes),
        "new_unknown": sum(a != "unknown" and b == "unknown" for a, b in outcomes),
    }
    for i, version in enumerate(VERSIONS):
        c = Counter(pair[i] for pair in outcomes)
        result[version] = dict(
            tonic=c["exact"] + c["parallel"] + c["tonic"], key=c["exact"],
            unknown=c["unknown"], relative=c["relative"], parallel=c["parallel"],
        )
    return result


def groups(rows):
    buckets = defaultdict(list)
    for row in rows:
        length = "short" if row.short else "long"
        labels = ["all", row.mode, "family/" + row.family, f"family/{row.family}/{row.mode}"]
        if row.family.startswith(("pedal-", "parallel-", "relative-", "rival-")):
            labels.append(row.family.split("-")[0])
        for label in labels:
            buckets[label].append(row)
            buckets[label + "/" + length].append(row)
    return {label: summarize(group) for label, group in buckets.items()}


def alerts(name, table):
    """Do not apply the stopping rule to post-hoc slices or pooled sets."""
    for bucket in ("all", "all/short"):
        counts = table[bucket]
        a, b = (counts[v] for v in VERSIONS)
        if decline(a["tonic"], b["tonic"], counts["n"]):
            yield f"{name}/{bucket} tonic"
        if decline(a["key"], b["key"], counts["labelled"]):
            yield f"{name}/{bucket} key"
        if decline(b["unknown"], a["unknown"], counts["n"]):
            yield f"{name}/{bucket} unknown"


def cohort(name, rows, failures):
    table = groups(rows)
    all_rows, short = table["all"], table["all/short"]
    sizes = (all_rows["n"], all_rows["labelled"], short["n"], short["labelled"],
             len({r.family for r in rows}))
    if sizes != EXPECTED[name]:
        raise ValueError(f"unexpected {name} cohort {sizes}")
    failures.extend(alerts(name, table))
    return table


def synthetic(work, trees):
    # Distinct crate metadata lets us pass the same allocation to both APIs.
    rustc = ["rustc", "--edition=2024", "-F", "unsafe_code", "-O"]
    externs = []
    for version, tree in trees.items():
        lib = work / f"lib{version}.rlib"
        subprocess.run([*rustc, "--crate-type=rlib", "--crate-name=sonorill",
                        f"-Cmetadata={version}", tree / "src/lib.rs", "-o", lib], check=True)
        externs.extend(["--extern", f"{version}={lib}"])
    for name in ("corpus.rs", "measure_v2.rs"):
        shutil.copyfile(MODULES / name, work / name)
    add_holdout(work)
    runner = work / "pairs.exe"
    subprocess.run([*rustc, "-A", "dead_code", *externs, work / "measure_v2.rs", "-o", runner],
                   check=True)
    rows = defaultdict(list)
    identical = Counter()
    for line in subprocess.check_output([runner], text=True).splitlines():
        name, family, short, ref, old, new, same = line.split("\t")
        rows[name].append(Pair(family, short == "true", ref, old or None, new or None))
        identical[name] += same == "true"
    return rows, identical


def recordings(trees):
    outputs = [subprocess.check_output(
        [sys.executable, "-B", tree / "evaluation/calibrate.py", "recordings"]
    ).splitlines() for tree in trees.values()]
    if any(len(lines) != 912 for lines in outputs):
        raise ValueError("missing ordinary recordings")
    return sum(a == b for a, b in zip(*outputs, strict=True))


def cc0(directory, binaries, failures):
    rows = defaultdict(list)
    checks = Counter()
    changes = []
    with TemporaryDirectory() as tmp:
        manifests = open_loops.prepare(open_loops.sources(directory), Path(tmp))
        for group, (path, tonic_only) in manifests.items():
            for (_, ref), wav in labeled_files(path, tonic_only=tonic_only):
                family = wav.name.rsplit("-", 2)[0] if group.startswith("pulse-") else "microlag"
                with wave.open(str(wav), "rb") as f:
                    short = f.getnframes() < 8 * f.getframerate()
                outputs = [subprocess.check_output([cli, wav]) for cli in binaries.values()]
                checks["ordinary"] += outputs[0] == outputs[1]
                cases = {}
                for version, steps, target, report, seams in open_loops.reports(wav, ref, short, binaries):
                    cases[steps, version] = target, report
                    checks[f"seams/{steps}/{version}"] += seams
                for steps in (0, -2, 2):
                    (label, a), (other, b) = (cases[steps, v] for v in VERSIONS)
                    if label != other:
                        raise ValueError("different references for the same input")
                    checks[f"chroma/{steps}"] += a["chroma"] == b["chroma"]
                    pair = Pair(family, short, label, a["key"], b["key"])
                    rows[steps].append(pair)
                    if steps == 0 and pair.old != pair.new:
                        changes.append([wav.name, ref, pair.old, pair.new])
    table = cohort("cc0", rows[0], failures)
    transpositions = {}
    for steps in (-2, 2):
        shifted = groups(rows[steps])
        for label, short in (("all", None), ("all/short", True), ("all/long", False)):
            pairs = [(r, s) for r, s in zip(rows[0], rows[steps], strict=True)
                     if short is None or r.short == short]
            for version, field in zip(VERSIONS, ("old", "new"), strict=True):
                shifted[label][version]["tracked"] = sum(
                    open_loops.shifted_match(getattr(r, field), getattr(s, field), steps,
                                             r.mode == "tonic-only") for r, s in pairs
                )
        a, b = (shifted["all"][v]["tracked"] for v in VERSIONS)
        if decline(a, b, len(rows[0])):
            failures.append(f"cc0 transpose {steps:+d}")
        transpositions[str(steps)] = shifted
    for steps in (0, -2, 2):
        for version in VERSIONS:
            if checks[f"seams/{steps}/{version}"] != (59 if steps else 258):
                failures.append(f"cc0 seams {steps} {version}")
        if checks[f"chroma/{steps}"] != 59:
            failures.append(f"cc0 chroma {steps}")
    if checks["ordinary"] != 59:
        failures.append("cc0 ordinary")
    return dict(cc0=table, shifted=transpositions, cc0_checks=checks, changes=changes)


def archive(work, lock):
    if not re.fullmatch("[0-9a-f]{40}", lock):
        raise ValueError("supply the full candidate lock commit")
    git = ["git", "-C", ROOT]
    subprocess.run([*git, "merge-base", "--is-ancestor", BASE, lock], check=True)
    frozen = subprocess.check_output([*git, "show", f"{lock}:{LOCKED}"])
    if frozen != (ROOT / LOCKED).read_bytes().replace(b"\r\n", b"\n"):
        raise ValueError("frozen candidate differs from the lock")
    trees = {name: work / name for name in VERSIONS}
    data = subprocess.check_output([*git, "archive", BASE])
    for path in trees.values():
        with tarfile.open(fileobj=BytesIO(data)) as tree:
            tree.extractall(path, filter="data")
    (trees["candidate"] / "src" / PARAMS).write_bytes(frozen)
    return trees, sha256(frozen).hexdigest()


def run(work, lock, source):
    trees, digest = archive(work, lock)
    failures = []
    result = dict(base=BASE, lock=lock, sha256=digest, alerts=failures, tests={})
    binaries = {}
    for version, tree in trees.items():
        def cargo(*args):
            return subprocess.run(["cargo", *args], cwd=tree, stdout=sys.stderr,
                                  env={**os.environ, "CARGO_TARGET_DIR": str(tree / "target")})
        for profile in ("debug", "release"):
            label = f"{version}/{profile}"
            print(f"Testing {label}", file=sys.stderr, flush=True)
            flags = ["--release"] if profile == "release" else []
            code = cargo("test", "--frozen", "--no-fail-fast", "--quiet", *flags).returncode
            result["tests"][label] = code
            if code:
                failures.append(label)
        cargo("build", "--frozen", "--release", "--bin", "sonorill").check_returncode()
        binaries[version] = tree / "target/release" / ("sonorill.exe" if os.name == "nt" else "sonorill")
    data, same = synthetic(work, trees)
    result["chroma"] = same
    for name in ("v2", "v1"):
        result[name] = cohort(name, data[name], failures)
        if same[name] != len(data[name]):
            failures.append(f"{name} chroma")
    result["recordings"] = recordings(trees)
    if result["recordings"] != 912:
        failures.append("ordinary recordings")
    if source is None:
        failures.append("missing CC0")
    else:
        try:
            result.update(cc0(source, binaries, failures))
        except (OSError, ValueError, subprocess.CalledProcessError) as exc:
            print(f"CC0 verification failed: {exc}", file=sys.stderr)
            failures.append("incomplete CC0")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", required=True, help="full SHA of the candidate lock commit")
    parser.add_argument("--cc0", type=Path, help="parent of the pulse/ and microlag/ folders")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-paired-") as tmp:
        result = run(Path(tmp), args.lock, args.cc0)
    print(json.dumps(result, indent=2, sort_keys=True))
    if result["alerts"]:
        sys.exit("hold: " + ", ".join(result["alerts"]))
