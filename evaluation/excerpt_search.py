"""Search full recordings with displaced short queries. Exclude every query work."""

import argparse
import json
from pathlib import Path
import wave

from benchmark import analyze, clip_bytes
from different import CUTOFF, PROFILES, local_entries, score


def offsets(seconds, starts):
    if seconds <= 0 or not starts or any(not 0 <= x < 100 for x in starts):
        raise ValueError("need positive seconds and starts between 0 and 99 percent")
    if len(set(starts)) != len(starts):
        raise ValueError("duplicate start percentage")
    return [(p, shift) for p in starts for shift in (0, 1)]


def excerpt(source, seconds, percent, shift):
    rate, frames = source.getframerate(), source.getnframes()
    start = frames * percent // 100 + shift * rate
    if start + seconds * rate > frames:
        raise ValueError("every shifted excerpt must fit")
    return clip_bytes(source, start, seconds * rate)


def inputs(files, seconds, starts):
    """Full references first, followed by two excerpts at each percentage."""
    positions = offsets(seconds, starts)
    yield from files
    for percent, shift in positions:
        for entry, path in files:
            with wave.open(str(path), "rb") as source:
                yield entry, excerpt(source, seconds, percent, shift)


def project(entries, rankings, offset):
    """Only whole recordings of other works can appear, even below rank five."""
    count = len(entries)
    projected = {}
    for name in PROFILES:
        if name not in rankings:
            continue
        rows = rankings[name][offset:offset + count]
        projected[name] = [
            [j for j in order if j < count and entries[j].work != entry.work]
            for entry, order in zip(entries, rows, strict=True)
        ]
    return projected


def overlap(before, after):
    """Keep all queries. Missing rankings count as zero retained hits."""
    shared = {}
    for profile, rows in before.items():
        pairs = list(zip(rows, after[profile], strict=True))
        shared[profile] = {
            "queries": len(pairs),
            "available": sum(bool(a and b) for a, b in pairs),
            "same_first": sum(bool(a and b and a[0] == b[0]) for a, b in pairs),
            "retained_in_five": sum(len(set(a[:CUTOFF]) & set(b[:CUTOFF])) for a, b in pairs),
        }
    return shared


def evaluate(source, *, seconds=6, starts=(20, 65), baseline=None):
    files = local_entries(source)
    entries = [entry for entry, _ in files]
    if len({e.gallery for e in entries}) != 1:
        raise ValueError("provide a single gallery with one recording per work")

    def run(binary):
        labels, _, ranks = analyze(inputs(files, seconds, starts), executable=binary)
        if labels != entries * (1 + 2 * len(starts)):
            raise ValueError("unaligned full and excerpt queries")
        return [project(entries, ranks, i * len(entries)) for i in range(1 + 2 * len(starts))]

    current = run(None)
    previous = run(baseline) if baseline else None

    def measure(i):
        return score(entries, current[i], previous=previous[i] if previous else None)

    result = {"seconds": seconds, "full": measure(0), "starts": {}}
    for i, percent in enumerate(starts):
        a = 1 + 2 * i
        row = {"anchor": measure(a), "shifted": measure(a + 1),
               "current": overlap(current[a], current[a + 1])}
        if previous:
            row["previous"] = overlap(previous[a], previous[a + 1])
        result["starts"][str(percent)] = row
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="single-gallery work/label/gallery/wav TSV")
    parser.add_argument("--seconds", type=int, default=6)
    parser.add_argument("--starts", type=int, nargs="+", default=(20, 65), help="percentages of duration")
    parser.add_argument("--baseline", type=Path, help="earlier examples/evaluate binary")
    args = parser.parse_args()
    result = evaluate(args.source, seconds=args.seconds, starts=args.starts, baseline=args.baseline)
    print(json.dumps(result, indent=2, allow_nan=False))
