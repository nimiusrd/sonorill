"""Compare key accuracy and agreement with the same recording after trimming or retuning."""

import argparse
from collections import defaultdict
import io
import json
from pathlib import Path
import wave

from benchmark import clip_bytes, guitarset_source
from modes import NOTES, annotated_key, breakdown, compare, labeled_files, transpose
from stability import counts, shared


# Seconds removed at the beginning and end. Keep the one-second reference
# condition separate from the six additional boundary checks.
TRIMS = ((1, 1), (0.5, 0.5), (1, 0), (0, 1), (2, 2), (0, 2), (2, 0))


def recordings(source, local):
    if local:
        for (_, ref), path in labeled_files(source):
            yield ref, path.read_bytes()
    else:
        with guitarset_source(source) as (names, audio, annotations):
            for name in names:
                yield annotated_key(annotations, name), audio.read(name + "_mic.wav")


def edits(items, *, chromatic=False):
    steps = [n for n in range(-5, 7) if n] if chromatic else (-2, 2)
    for i, (ref, data) in enumerate(items):
        yield (i, "original", ref), data
        with wave.open(io.BytesIO(data), "rb") as stream:
            rate = stream.getframerate()
            for left, right in TRIMS:
                start = round(left * rate)
                frames = stream.getnframes() - round(right * rate) - start
                if frames <= 0:
                    raise ValueError("each recording must be longer than four seconds")
                yield (i, f"trim_{left}_{right}", ref), clip_bytes(stream, start, frames)
        for step in steps:
            shifted, audio = transpose(data, ref, step)
            yield (i, f"shift_{step}", shifted), audio


def interval(record, column, tonic_only):
    key = record[column]
    if key is None:
        return None
    root, mode = key.split()
    steps = (NOTES.index(root) - NOTES.index(record[0].split()[0])) % 12
    return steps if tonic_only else (steps, mode)


def common_counts(old, new):
    both = shared(old, new)
    return {
        "available": len(both),
        "previous": sum(a for a, _ in both),
        "current": sum(b for _, b in both),
        "gained": both.count((False, True)),
        "lost": both.count((True, False)),
    }


def agreement(pairs, tonic_only=False):
    """Separate a repeatable estimate from two correct answers after undoing shifts."""
    old, new, old_correct, new_correct = [], [], [], []
    for a, b in pairs:
        for column, matches, correct in ((2, old, old_correct), (1, new, new_correct)):
            x, y = interval(a, column, tonic_only), interval(b, column, tonic_only)
            if x is None or y is None:
                matches.append(None)
                correct.append(None)
            else:
                matches.append(x == y)
                correct.append(x == interval(a, 0, tonic_only) and y == interval(b, 0, tonic_only))
    return {
        "previous": counts(old),
        "current": counts(new),
        "common": common_counts(old, new),
        "both_correct": {
            "previous": old_correct.count(True),
            "current": new_correct.count(True),
            "common": common_counts(old_correct, new_correct),
        },
    }


def summarize(rows):
    originals = {}
    groups = defaultdict(list)
    for (i, name, ref), (current, previous) in rows:
        record = ref, current, previous
        if name == "original":
            originals[i] = record
        else:
            pair = originals[i], record
            groups[name].append(pair)
            if name.startswith("trim_") and name != "trim_1_1":
                groups["additional_trims"].append(pair)
            if name.startswith("shift_") and name not in ("shift_-2", "shift_2"):
                groups["additional_shifts"].append(pair)
    if not originals:
        raise ValueError("no recordings")
    result = {"original": breakdown(list(originals.values()), True)}
    for name, pairs in groups.items():
        result[name] = {
            "accuracy": breakdown([record for _, record in pairs], True),
            "key": agreement(pairs),
            "tonic": agreement(pairs, tonic_only=True),
        }
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="GuitarSet directory or key/wav TSV with --local")
    parser.add_argument("--local", action="store_true", help="use a labeled WAV manifest")
    parser.add_argument("--chromatic", action="store_true",
                        help="test all 12 tonics at playback rates from -5 to +6 semitones")
    parser.add_argument("--baseline", type=Path, required=True, help="earlier examples/evaluate binary")
    args = parser.parse_args()
    inputs = edits(recordings(args.source, args.local), chromatic=args.chromatic)
    print(json.dumps(summarize(compare(inputs, args.baseline)), indent=2, allow_nan=False))
