"""Post-lock CC0 report. See loop-calibration.md. Never imported by the search."""

import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from modes import labeled_files, relation
from open_loops import evaluate, prepare, sources


def pool(groups, bucket, version, steps):
    """Count one original per case. Only the labelled groups have a key denominator."""
    rows = [
        group[bucket][version][steps]
        for group in groups.values() if bucket in group
    ]
    totals = Counter()
    for row in rows:
        totals.update(row)
    totals["labelled"] = sum(row["n"] for row in rows if "key" in row)
    return dict(totals)


def decline(old, new, denominator):
    """Preregistered descriptive alert, including the exact boundary."""
    return old - new >= 3 and 10 * (old - new) >= denominator


def warnings(totals):
    for bucket in ("all", "under_8s"):
        old = totals[bucket]["baseline"][0]
        new = totals[bucket]["current"][0]
        if (old["n"], old["labelled"]) != (new["n"], new["labelled"]):
            raise ValueError("different cohorts")
        if decline(old["tonic"], new["tonic"], old["n"]):
            yield f"{bucket} tonic"
        if decline(old["key"], new["key"], old["labelled"]):
            yield f"{bucket} key"
        if decline(new["unknown"], old["unknown"], old["n"]):
            yield f"{bucket} unknown"
    for steps in (-2, 2):
        old = totals["all"]["baseline"][steps]
        new = totals["all"]["current"][steps]
        if decline(old["stable"], new["stable"], old["n"]):
            yield f"transpose {steps:+d}"


def compare_originals(manifests, builds):
    """Compare ordinary CLI bytes, loop chroma and types of labelled errors."""
    identical = Counter()
    modes = {version: {"major": Counter(), "minor": Counter()} for version in builds}
    changes = []
    for path, tonic_only in manifests.values():
        for (_, ref), wav in labeled_files(path, tonic_only=tonic_only):
            reports = [subprocess.check_output([cli, wav]) for cli in builds.values()]
            identical["ordinary"] += reports[0] == reports[1]
            prediction = {
                version: json.loads(subprocess.check_output([cli, "--loop-key", wav]))
                for version, cli in builds.items()
            }
            left, right = prediction["baseline"], prediction["current"]
            identical["chroma"] += left["chroma"] == right["chroma"]
            if left["key"] != right["key"]:
                changes.append([wav.name, ref, left["key"], right["key"]])
            if not tonic_only:
                for version, data in prediction.items():
                    modes[version][ref.split()[1]][relation(ref, data["key"])] += 1
    return {"identical": identical, "labelled": modes, "changes": changes}


def compare(source, builds):
    with TemporaryDirectory() as tmp:
        manifests = prepare(sources(source), Path(tmp))
        groups = evaluate(manifests, builds)
        totals = {
            bucket: {
                version: {s: pool(groups, bucket, version, s) for s in (0, -2, 2)}
                for version in builds
            }
            for bucket in ("all", "under_8s", "at_least_8s")
        }
        checks = compare_originals(manifests, builds)
    alerts = list(warnings(totals))
    for field, n in checks["identical"].items():
        if n != totals["all"]["baseline"][0]["n"]:
            alerts.append(field)
    return {"totals": totals, "cc0_alerts": alerts, **checks, "groups": groups}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--baseline", required=True, type=Path)
    parser.add_argument("--current", required=True, type=Path)
    args = parser.parse_args()
    builds = {"baseline": args.baseline.resolve(), "current": args.current.resolve()}
    print(json.dumps(compare(args.source, builds), indent=2))


if __name__ == "__main__":
    main()
