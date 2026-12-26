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


def shifted_clips(paths, seconds=20):
    # On a 60 s recording, 20 s remain after the later 65% + 1 s offset.
    if not 1 <= seconds <= 20:
        raise ValueError("expected an excerpt of 1 to 20 seconds")
    seen = set()
    for path in paths:
        with wave.open(str(path), "rb") as stream:
            rate = stream.getframerate()
            length = stream.getnframes()
            if length < 60 * rate:
                continue
            clips = [clip_bytes(stream, length * percent // 100 + shift, seconds * rate)
                     for percent in (20, 65) for shift in (0, rate)]
        identity = tuple(hashlib.sha256(clip).digest() for clip in clips)
        if identity not in seen:
            seen.add(identity)
            for part, clip in enumerate(clips):
                yield (len(seen), part), clip


def matches(reports, minimum, outcome):
    """Keep a slot for every pair so comparisons never mix eligibility sets."""
    return [
        relation(a["key"], b["key"]) == outcome
        if all(r["key"] is not None and r["key_conf"] >= minimum for r in (a, b)) else None
        for a, b in zip(reports[::2], reports[1::2], strict=True)
    ]


def counts(values):
    return {"available": len(values) - values.count(None), "agree": values.count(True)}


def shared(old, current):
    return [(a, b) for a, b in zip(old, current, strict=True)
            if a is not None and b is not None]


def summarize(reports, previous=None):
    if not reports or len(reports) % 4:
        raise ValueError("expected two complete pairs per recording of at least 60 seconds")
    rows = []
    for step in range(11):
        minimum = step / 20
        current = matches(reports, minimum, "exact")
        row = {"minimum": minimum, "current": counts(current)}
        if previous is not None:
            old = matches(previous, minimum, "exact")
            common = shared(old, current)
            row.update(baseline=counts(old), common={
                "available": len(common),
                "baseline_agree": sum(x for x, _ in common),
                "current_agree": sum(y for _, y in common),
            })
        rows.append(row)
    current = matches(reports, 0, "relative")
    relative = {"current": current.count(True)}
    if previous is not None:
        old = matches(previous, 0, "relative")
        common = shared(old, current)
        relative.update(baseline=old.count(True), common={
            "available": len(common),
            "baseline": sum(a for a, _ in common),
            "current": sum(b for _, b in common),
        })
    return {"recordings": len(reports) // 4, "pairs": len(reports) // 2,
            "relative_switches": relative, "thresholds": rows}


def evaluate(paths, baseline=None, *, seconds=20):
    current, previous = [], []
    runs = [(current, None)]
    if baseline is not None:
        runs.append((previous, baseline))
    # Bound memory and the cost of the evaluation adapter's unused rankings.
    # Send exactly the same bytes to both processes.
    for batch in batched(shifted_clips(paths, seconds), 32):
        for output, executable in runs:
            _, reports, _ = analyze(batch, executable=executable)
            output.extend({"key": r["key"], "key_conf": r["key_conf"]} for r in reports)
    return {"seconds": seconds, **summarize(current, previous if baseline is not None else None)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="WAV directory or versions.py manifest")
    parser.add_argument("--baseline", type=Path, help="path to an earlier examples/evaluate binary")
    parser.add_argument("--seconds", type=int, default=20, choices=range(1, 21),
                        help="excerpt length at each offset (default 20)")
    args = parser.parse_args()
    if args.source.is_dir():
        paths = sorted(p for p in args.source.rglob("*") if p.is_file() and p.suffix.lower() == ".wav")
    else:
        paths = [path for _, path in recordings(args.source)]
    print(json.dumps(evaluate(paths, args.baseline, seconds=args.seconds), indent=2, allow_nan=False))
