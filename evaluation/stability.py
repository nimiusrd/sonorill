"""Measure key changes when a 20-second excerpt starts one second later."""

import argparse
import hashlib
from itertools import batched
import json
from pathlib import Path
import wave

from benchmark import analyze, clip_bytes
from versions import recordings


def shifted_clips(paths):
    seen = set()
    for path in paths:
        with wave.open(str(path), "rb") as stream:
            rate = stream.getframerate()
            length = stream.getnframes()
            if length < 60 * rate:
                continue
            clips = [clip_bytes(stream, length * percent // 100 + shift, 20 * rate)
                     for percent in (20, 65) for shift in (0, rate)]
        identity = tuple(hashlib.sha256(clip).digest() for clip in clips)
        if identity not in seen:
            seen.add(identity)
            for part, clip in enumerate(clips):
                yield (len(seen), part), clip


def agreements(reports, minimum):
    """Keep a slot for every pair so comparisons never mix eligibility sets."""
    return [
        a["key"] == b["key"] if all(r["key"] is not None and r["key_conf"] >= minimum
                                   for r in (a, b)) else None
        for a, b in zip(reports[::2], reports[1::2], strict=True)
    ]


def counts(values):
    return {"available": sum(x is not None for x in values), "agree": sum(x is True for x in values)}


def summarize(reports, previous=None):
    if not reports or len(reports) % 4:
        raise ValueError("expected two complete pairs per recording of at least 60 seconds")
    rows = []
    for step in range(11):
        minimum = step / 20
        current = agreements(reports, minimum)
        row = {"minimum": minimum, "current": counts(current)}
        if previous is not None:
            old = agreements(previous, minimum)
            common = [(x, y) for x, y in zip(old, current, strict=True)
                      if x is not None and y is not None]
            row.update(baseline=counts(old), common={
                "available": len(common),
                "baseline_agree": sum(x for x, _ in common),
                "current_agree": sum(y for _, y in common),
            })
        rows.append(row)
    return {"recordings": len(reports) // 4, "pairs": len(reports) // 2, "thresholds": rows}


def evaluate(paths, baseline=None):
    current, previous = [], []
    runs = [(current, None)]
    if baseline is not None:
        runs.append((previous, baseline))
    # Bound memory and the cost of the evaluation adapter's unused rankings.
    # Send exactly the same bytes to both processes.
    for batch in batched(shifted_clips(paths), 32):
        for output, executable in runs:
            _, reports, _ = analyze(batch, executable=executable)
            output.extend({"key": r["key"], "key_conf": r["key_conf"]} for r in reports)
    return summarize(current, previous if baseline is not None else None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="WAV directory or versions.py manifest")
    parser.add_argument("--baseline", type=Path, help="path to an earlier examples/evaluate binary")
    args = parser.parse_args()
    if args.source.is_dir():
        paths = sorted(p for p in args.source.rglob("*") if p.is_file() and p.suffix.lower() == ".wav")
    else:
        paths = [path for _, path in recordings(args.source)]
    print(json.dumps(evaluate(paths, args.baseline), indent=2, allow_nan=False))
