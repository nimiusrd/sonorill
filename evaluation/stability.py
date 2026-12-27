"""Measure key changes when an excerpt starts one second later."""

import argparse
import hashlib
from itertools import batched
import json
from pathlib import Path
import wave

from benchmark import analyze, clip_bytes
from modes import relation
from versions import recordings


DEFAULT_STARTS = (20, 65)


def shifted_clips(paths, seconds=20, starts=DEFAULT_STARTS):
    if seconds < 1:
        raise ValueError("expected at least one second")
    if len(starts) != 2 or not 0 <= starts[0] < starts[1] < 100:
        raise ValueError("expected two increasing start percentages between 0 and 99")
    # Keep the same set of qualifying recordings even for custom starts.
    if (100 - starts[1]) * 60 < (seconds + 1) * 100:
        raise ValueError("second excerpt and its shift must fit on a 60 s recording")
    seen = set()
    for path in paths:
        with wave.open(str(path), "rb") as stream:
            rate = stream.getframerate()
            length = stream.getnframes()
            if length < 60 * rate:
                continue
            clips = [clip_bytes(stream, length * percent // 100 + shift, seconds * rate)
                     for percent in starts for shift in (0, rate)]
        identity = tuple(hashlib.sha256(clip).digest() for clip in clips)
        if identity not in seen:
            seen.add(identity)
            for part, clip in enumerate(clips):
                yield (len(seen), part), clip


def matches(reports, minimum, outcome):
    """Keep a slot for every pair so comparisons never mix eligibility sets."""
    def agrees(left, right):
        if outcome == "tonic":
            return left.split()[0] == right.split()[0]
        return relation(left, right) == outcome

    return [
        agrees(a["key"], b["key"])
        if all(r["key"] is not None and r["key_conf"] >= minimum for r in (a, b)) else None
        for a, b in zip(reports[::2], reports[1::2], strict=True)
    ]


def counts(values):
    return {"available": len(values) - values.count(None), "agree": values.count(True)}


def shared(old, current):
    return [(a, b) for a, b in zip(old, current, strict=True)
            if a is not None and b is not None]


def thresholds(reports, previous, outcome):
    rows = []
    for step in range(11):
        minimum = step / 20
        current = matches(reports, minimum, outcome)
        row = {"minimum": minimum, "current": counts(current)}
        if previous is not None:
            old = matches(previous, minimum, outcome)
            common = shared(old, current)
            row.update(baseline=counts(old), common={
                "available": len(common),
                "baseline_agree": sum(x for x, _ in common),
                "current_agree": sum(y for _, y in common),
                "gained": common.count((False, True)),
                "lost": common.count((True, False)),
            })
        rows.append(row)
    return rows


def summarize(reports, previous=None):
    if not reports or len(reports) % 4:
        raise ValueError("expected two complete pairs per recording of at least 60 seconds")
    result = {
        "recordings": len(reports) // 4,
        "pairs": len(reports) // 2,
        "thresholds": thresholds(reports, previous, "exact"),
        "tonic_thresholds": thresholds(reports, previous, "tonic"),
    }
    if previous is not None:
        keys = [(a["key"], b["key"]) for a, b in zip(previous, reports, strict=True)]
        result["changed_availability"] = sum((a is None) != (b is None) for a, b in keys)
        result["changed_tonic"] = sum(a.split()[0] != b.split()[0] for a, b in keys if a and b)
        result["changed_mode_only"] = sum(relation(a, b) == "parallel" for a, b in keys if a and b)
    for kind in ("relative", "parallel"):
        current = matches(reports, 0, kind)
        switches = {"current": current.count(True)}
        if previous is not None:
            old = matches(previous, 0, kind)
            common = shared(old, current)
            switches.update(baseline=old.count(True), common={
                "available": len(common),
                "baseline": sum(a for a, _ in common),
                "current": sum(b for _, b in common),
            })
        result[kind + "_switches"] = switches
    return result


def evaluate(paths, baseline=None, *, seconds=20, starts=DEFAULT_STARTS):
    current, previous = [], []
    runs = [(current, None)]
    if baseline is not None:
        runs.append((previous, baseline))
    # Bound memory and the cost of the evaluation adapter's unused rankings.
    # Send exactly the same bytes to both processes.
    for batch in batched(shifted_clips(paths, seconds, starts), 32):
        for output, executable in runs:
            _, reports, _ = analyze(batch, executable=executable)
            output.extend({"key": r["key"], "key_conf": r["key_conf"]} for r in reports)
    return {"seconds": seconds, "starts_percent": list(starts),
            **summarize(current, previous if baseline is not None else None)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="WAV directory or versions.py manifest")
    parser.add_argument("--baseline", type=Path, help="path to an earlier examples/evaluate binary")
    parser.add_argument("--seconds", type=int, default=20,
                        help="excerpt length at each offset, including the shift must fit in 60 s (default 20)")
    parser.add_argument("--starts", type=int, nargs=2, default=DEFAULT_STARTS, metavar=("FIRST", "SECOND"),
                        help="two start positions in percent (default 20 65)")
    args = parser.parse_args()
    if args.source.is_dir():
        paths = sorted(p for p in args.source.rglob("*") if p.is_file() and p.suffix.lower() == ".wav")
    else:
        paths = [path for _, path in recordings(args.source)]
    result = evaluate(paths, args.baseline, seconds=args.seconds, starts=args.starts)
    print(json.dumps(result, indent=2, allow_nan=False))
