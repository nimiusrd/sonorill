"""Post-lock comparisons. Use both complete commits and verify the CLI with PCM."""
import argparse
from collections import Counter, defaultdict
from io import BytesIO
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import wave

from calibrate import MODULES, ROOT
from mode_build import BASE, ESTIMATOR, corpus, digest, extract, git, library, runner
from mode_metrics import fresh_gates, groups, legacy_gates
from mode_pairs import paired, pairs
from mode_trace import trace
from modes import labeled_files
import open_loops
from regression_v2 import EXPECTED, Pair, VERSIONS

PLAN = "6ba37266b8039db195d3abbac169ba362f2a2312"
TRIADS = "src/tonality/triads.rs"
# LF digests captured from the selected training build before replication.
SELECTED = {
    ESTIMATOR: "d0a7aa5726510fc6b861008c85880b7729c28112fdb8100fedc8e126b41c9165",
    TRIADS: "5304d97af4ed52661bccb949cd0007f8c9ba1caec2f5a03d76e5c09ce6049fe1",
}


def archives(work, lock):
    if not re.fullmatch(r"[0-9a-f]{40}", lock) or git("rev-parse", lock + "^").decode().strip() != PLAN:
        raise ValueError("expected the full SHA of the implementation lock following the plan")
    diff = git("diff", "--name-only", BASE, lock, "--", "src", "Cargo.toml", "Cargo.lock",
               "LICENSE-APACHE", "LICENSE-MIT").decode().splitlines()
    if set(diff) != {ESTIMATOR, TRIADS}:
        raise ValueError(f"unexpected production diff {diff}")
    trees = {k: extract(work / k, rev) for k, rev in zip(VERSIONS, (BASE, lock), strict=True)}
    old, new = trees.values()
    for name in ("mode_metrics.py", "calibration/mode_corpus.rs", "mode-plan.md", "mode-plan.ja.md"):
        path = "evaluation/" + name
        expected = git("show", f"{PLAN}:{path}")
        if (new / path).read_bytes() != expected or (ROOT / path).read_bytes().replace(b"\r\n", b"\n") != expected:
            raise ValueError("plan drift: " + name)
    for path in ("calibration/corpus.rs", "calibration/holdout_v2.rs", "open_loops.py",
                 "loop_sources.py", "modes.py", "phase.py", "regression_v2.py"):
        if (old / "evaluation" / path).read_bytes() != (ROOT / "evaluation" / path).read_bytes().replace(b"\r\n", b"\n"):
            raise ValueError("legacy input drift: " + path)
    for test in (old / "tests").glob("*.rs"):
        if (new / "tests" / test.name).read_bytes() != test.read_bytes():
            raise ValueError("existing integration test changed")
    for name, expected in SELECTED.items():
        if digest(new / name) != expected or (new / name).read_bytes() != git("show", f"{lock}:{name}"):
            raise ValueError("incomplete candidate source")
    if digest(old / ESTIMATOR) == digest(new / ESTIMATOR):
        raise ValueError("identical implementations")
    return trees


def build(work, trees, result):
    binaries, libs = {}, {}
    for version, tree in trees.items():
        target = tree / "target"
        env = dict(os.environ, CARGO_TARGET_DIR=str(target))
        tests = {}
        for profile in ("debug", "release"):
            print(f"{version} {profile}", file=sys.stderr, flush=True)
            flags = ["--release"] if profile == "release" else []
            check = subprocess.run(["cargo", "test", "--frozen", "--quiet", *flags],
                                   env=env, cwd=tree, stdout=subprocess.PIPE, text=True)
            if check.returncode:
                print(check.stdout, file=sys.stderr)
                result["alerts"].append(f"{version}/{profile}")
            tests[profile] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", check.stdout)))
        out = subprocess.check_output(
            ["cargo", "build", "--release", "--frozen", "--bin", "sonorill", "--message-format=json"],
            cwd=tree, env=env, text=True)
        cli, = [Path(row["executable"]) for row in map(json.loads, out.splitlines())
                if row.get("executable") and row["target"]["name"] == "sonorill"]
        if cli.resolve().parent != (target / "release").resolve():
            raise ValueError("unexpected CLI path")
        binaries[version] = cli
        libs[version] = library(work, tree, version)
        result["builds"][version] = dict(
            tests=tests, estimator=digest(tree / ESTIMATOR), cli=digest(cli), lib=digest(libs[version]),
            triads=digest(tree / TRIADS) if (tree / TRIADS).exists() else None)
    for kind in ("cli", "lib"):
        if len({v[kind] for v in result["builds"].values()}) != 2:
            raise ValueError(f"same {kind} supplied twice")
    return binaries, libs


def probe(program, binaries):
    header, old, new, pcm = subprocess.check_output([program, "probe"]).split(b"\n", 3)
    rate, identity = header.decode().split("\t")
    buf = BytesIO()
    with wave.open(buf, "wb") as wav:
        wav.setparams((1, 2, int(rate), 0, "NONE", ""))
        wav.writeframes(pcm)
    keys = {}
    for version, line in zip(VERSIONS, (old, new), strict=True):
        key, confidence, chroma = line.decode().split("\t")
        report = json.loads(subprocess.check_output(
            [binaries[version], "--loop-key", "-"], input=buf.getvalue()))
        if (report["key"], report["key_confidence"], report["chroma"]) != (
                key or None, float(confidence), json.loads(chroma)):
            raise ValueError(f"{version} CLI does not match its Rust API")
        keys[version] = key or None
    if keys["baseline"] == keys["candidate"]:
        raise ValueError("non-differential probe")
    return {"id": identity, **keys}


def legacy(work, libs, binaries, result):
    corpus(work, legacy=True, fresh=True)
    code = (MODULES / "mode_legacy.rs").read_text(encoding="utf-8")
    program = runner(work, code, libs, "legacy")
    result["probe"] = probe(program, binaries)
    result["legacy_binary"] = digest(program)
    rows = defaultdict(dict)
    for line in subprocess.check_output([program], text=True).splitlines():
        name, *fields = line.split("\t")
        if name == "recordings":
            result["recordings"] = int(fields[0])
            continue
        identity, target, a, b = fields
        if identity in rows[name]:
            raise ValueError("repeated legacy ID")
        family, _, _, length, _ = identity.split("/")
        rows[name][identity] = Pair(family, length == "short", target, a or None, b or None)
    if result.get("recordings") != 912:
        raise ValueError("incomplete recording check")
    return rows


def cohort(name, rows, alerts):
    table = groups(rows)
    all_rows, short = table["all"], table["all/short"]
    sizes = (all_rows["n"], all_rows["labelled"], short["n"], short["labelled"],
             len({r.family for r in rows}))
    if sizes != EXPECTED[name]:
        raise ValueError(f"unexpected {name} sizes {sizes}")
    alerts.extend(legacy_gates(name, table))
    return table


def cc0(directory, binaries, result):
    """The frozen verifier checks file hashes, labels and PCM uniqueness first."""
    checks = Counter()
    rows = defaultdict(list)
    changes = []
    with TemporaryDirectory() as temp:
        manifests = open_loops.prepare(open_loops.sources(directory), Path(temp))
        for group, (path, tonic_only) in manifests.items():
            for (_, ref), wav in labeled_files(path, tonic_only=tonic_only):
                family = wav.name.rsplit("-", 2)[0] if group.startswith("pulse-") else "microlag"
                with wave.open(str(wav), "rb") as stream:
                    short = stream.getnframes() < 8 * stream.getframerate()
                old, new = (subprocess.check_output([binaries[v], wav]) for v in VERSIONS)
                checks["ordinary"] += old == new
                outputs = {}
                for version, steps, target, report, seams in open_loops.reports(wav, ref, short, binaries):
                    outputs[steps, version] = target, report
                    checks[f"seams/{steps}/{version}"] += seams
                for steps in (0, -2, 2):
                    (label, a), (other, b) = (outputs[steps, v] for v in VERSIONS)
                    if label != other:
                        raise ValueError("different ground truth")
                    checks[f"chroma/{steps}"] += a["chroma"] == b["chroma"]
                    pair = Pair(family, short, label, a["key"], b["key"])
                    rows[steps].append(pair)
                    if pair.old != pair.new:
                        changes.append([wav.name, steps, label, pair.old, pair.new])
    table = cohort("cc0", rows[0], result["alerts"])
    result.update(cc0=table, cc0_checks=checks, changes=changes, tracking={}, shifted={})
    if checks["ordinary"] != 59:
        result["alerts"].append("ordinary CLI")
    for steps in (0, -2, 2):
        if checks[f"chroma/{steps}"] != 59 or any(
                checks[f"seams/{steps}/{v}"] != (59 if steps else 258) for v in VERSIONS):
            result["alerts"].append(f"chroma/seams {steps}")
        if not steps:
            continue
        result["shifted"][str(steps)] = groups(rows[steps])
        def tracked(field):
            return sum(open_loops.shifted_match(getattr(r, field), getattr(s, field), steps,
                                                r.mode == "tonic-only")
                       for r, s in zip(rows[0], rows[steps], strict=True))
        a, b = tracked("old"), tracked("new")
        result["tracking"][str(steps)] = [a, b]
        if b < a:
            result["alerts"].append(f"tracking {steps}")
    before = table["all"]["baseline"]
    if (before["tonic"], before["key"], before["unknown"], table["family/microlag"]["labelled"],
        table["family/microlag"]["baseline"]["key"], result["tracking"]["-2"][0],
        result["tracking"]["2"][0]) != (51, 24, 3, 5, 0, 55, 56):
        result["alerts"].append("CC0 baseline mismatch")


def observed(work, trees, rows):
    observations = {}
    for version, attr in zip(VERSIONS, ("old", "new"), strict=True):
        folder = work / ("observe_" + version)
        folder.mkdir()
        panel = trace(folder, trees[version])
        if set(panel) != {k for k in rows if k.startswith("parallel-")}:
            raise ValueError("missing parallel trace IDs")
        for identity, entry in panel.items():
            pair = rows[identity]
            if entry["target"] != pair.target or entry["after"] != getattr(pair, attr):
                raise ValueError("inconsistent observer")
        observations[version] = panel
    for k, a in observations["baseline"].items():
        b = observations["candidate"][k]
        for field in ("profile", "relative", "refined", "scored", "selection", "before", "reject"):
            if a.get(field) != b.get(field):
                raise ValueError(f"pre-vote stage changed at {k}: {field}")
    return observations


def run(work, lock, source, jobs):
    trees = archives(work, lock)
    result = dict(base=BASE, plan=PLAN, lock=lock, builds={}, alerts=[])
    binaries, libs = build(work, trees, result)
    print("Independent replication", file=sys.stderr, flush=True)
    fresh = paired(work, libs, jobs, reserved=True)
    result["fresh"] = groups(list(pairs(fresh["rows"], "candidate")))
    result["replication"] = fresh
    result["alerts"].extend(fresh_gates(result["fresh"]))
    print("Legacy panels, CLI probe and recordings", file=sys.stderr, flush=True)
    rows = legacy(work, libs, binaries, result)
    for name in ("v1", "v2"):
        result[name] = cohort(name, list(rows[name].values()), result["alerts"])
    table = result["v2"]
    if [table[k]["baseline"]["key"] for k in ("parallel", "parallel/major", "parallel/minor",
                                              "parallel/short", "relative")] != [81, 24, 57, 50, 200]:
        result["alerts"].append("v2 reference keys")
    if (table["parallel"]["baseline"]["tonic"], table["parallel"]["baseline"]["unknown"]) != (181, 203):
        result["alerts"].append("v2 reference availability")
    result["trace"] = observed(work, trees, rows["v2"])
    if source:
        print("Local CC0 and CLI", file=sys.stderr, flush=True)
        try:
            cc0(source, binaries, result)
        except (OSError, ValueError, wave.Error, subprocess.CalledProcessError) as exc:
            print(f"CC0 failed: {exc}", file=sys.stderr)
            result["alerts"].append("incomplete CC0")
    else:
        result["alerts"].append("missing CC0")
    for version in VERSIONS:
        if digest(binaries[version]) != result["builds"][version]["cli"]:
            raise ValueError("CLI changed during comparison")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lock", required=True)
    parser.add_argument("--cc0", type=Path, help="directory containing pulse/ and microlag/")
    parser.add_argument("--jobs", type=int, choices=range(1, 33), default=4)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="sonorill-replication-") as tmp:
        report = run(Path(tmp), args.lock, args.cc0, args.jobs)
    print(json.dumps(report, sort_keys=True, allow_nan=False))
    if report["alerts"]:
        sys.exit("hold: " + ", ".join(report["alerts"]))
