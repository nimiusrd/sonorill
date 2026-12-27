"""Audit minor keys, relative keys and parallel keys using labeled PCM recordings."""

import argparse
from collections import Counter, defaultdict
import csv
import io
from itertools import batched
import json
from pathlib import Path
import wave

from benchmark import (
    HELD_OUT_PLAYERS, HELD_OUT_SHEETS, analyze, clip_bytes, development_item, excerpt_pair,
    guitarset_source, key_name, style,
)
from fmak import NOTES
from sampling import distributed_pair
from versions import pcm_digest


def relation(reference, estimate):
    """Relative keys share the key signature. Parallel keys have the same tonic and opposite modes."""
    if estimate is None:
        return "unknown"
    if reference == estimate:
        return "exact"
    root, mode = reference.split()
    other, other_mode = estimate.split()
    interval = (NOTES.index(other) - NOTES.index(root)) % 12
    if mode != other_mode:
        if interval == (9 if mode == "major" else 3):
            return "relative"
        if interval == 0:
            return "parallel"
    return "other"


def counts(outcomes):
    freq = Counter(outcomes)
    return {key: freq[key] for key in ("exact", "relative", "parallel", "other", "unknown")}


def predicted_modes(keys):
    """Count mode even if the tonic is wrong."""
    freq = Counter(k.split()[1] if k else "unknown" for k in keys)
    return {k: freq[k] for k in ("major", "minor", "unknown")}


def tonic_counts(current, previous=None):
    """A parallel key has the right tonic. Keep this separate from exclusive outcomes."""
    correct = ("exact", "parallel")
    result = {"current": sum(outcome in correct for outcome in current)}
    if previous is not None:
        pairs = [(a in correct, b in correct) for a, b in zip(previous, current, strict=True)]
        result.update(previous=sum(a for a, _ in pairs),
                      gained=pairs.count((False, True)), lost=pairs.count((True, False)))
    return result


def breakdown(records, baseline):
    """Keep abstentions in the overall denominator, then compare identical eligible inputs."""
    current = [relation(ref, key) for ref, key, _ in records]
    previous = [relation(ref, old) for ref, _, old in records] if baseline else None
    result = {"n": len(records), "current": counts(current), "tonic": tonic_counts(current, previous)}
    result["predicted_modes"] = {"current": predicted_modes(k for _, k, _ in records)}
    if previous is not None:
        result["predicted_modes"]["previous"] = predicted_modes(k for _, _, k in records)
        pairs = list(zip(previous, current, strict=True))
        result["gained_exact"] = sum(a != "exact" and b == "exact" for a, b in pairs)
        result["lost_exact"] = sum(a == "exact" and b != "exact" for a, b in pairs)
        result["changed_availability"] = sum(
            (a == "unknown") != (b == "unknown") for a, b in pairs
        )
        result["changed_tonic"] = sum(
            old.split()[0] != new.split()[0] for _, new, old in records if new and old
        )
        common = [(a, b) for a, b in pairs if "unknown" not in (a, b)]
        result.update(previous=counts(previous), common={
            "n": len(common),
            "tonic": tonic_counts([b for _, b in common], [a for a, _ in common]),
            "previous": counts(a for a, _ in common),
            "current": counts(b for _, b in common),
            "relative_to_exact": common.count(("relative", "exact")),
            "exact_to_relative": common.count(("exact", "relative")),
            "parallel_to_exact": common.count(("parallel", "exact")),
            "exact_to_parallel": common.count(("exact", "parallel")),
        })
    return result


def summary(records, baseline):
    return {
        mode: breakdown([r for r in records if r[0].endswith(" " + mode)], baseline)
        for mode in ("major", "minor")
    }


def labeled_files(manifest, *, tonic_only=False):
    seen = set()
    with manifest.open(encoding="utf-8-sig", newline="") as source:
        rows = csv.reader(source, delimiter="\t", strict=True)
        label = "tonic" if tonic_only else "key"
        if next(rows, None) != [label, "wav"]:
            raise ValueError(f"expected {label} and wav columns")
        for n, row in enumerate(rows, 2):
            if len(row) != 2 or not row[1].strip():
                raise ValueError(f"missing recording on line {n}")
            fields = row[0].split()
            if tonic_only:
                if len(fields) != 1 or fields[0] not in NOTES:
                    raise ValueError(f"expected a sharp or natural tonic on line {n}")
            elif len(fields) != 2 or fields[0] not in NOTES or fields[1] not in ("major", "minor"):
                raise ValueError(f"expected a sharp or natural tonic and major/minor on line {n}")
            path = manifest.parent / row[1]
            digest = pcm_digest(path)
            if digest in seen:
                raise ValueError(f"duplicate PCM on line {n}")
            seen.add(digest)
            yield (n, " ".join(fields)), path


def compare(items, baseline):
    for batch in batched(items, 24):
        labels, reports, _ = analyze(batch)
        earlier = [None] * len(batch)
        if baseline:
            _, previous, _ = analyze(batch, executable=baseline)
            earlier = [r["key"] for r in previous]
        for label, report, old in zip(labels, reports, earlier, strict=True):
            yield label, (report["key"], old)


def local(source, baseline):
    def items():
        for (_, ref), path in labeled_files(source):
            with wave.open(str(path), "rb") as audio:
                short = audio.getnframes() < 8 * audio.getframerate()
            yield (short, ref), path

    groups = {True: [], False: []}
    for (short, ref), keys in compare(items(), baseline):
        groups[short].append((ref, *keys))
    if not any(groups.values()):
        raise ValueError("no labeled recordings")
    return {
        **summary(groups[True] + groups[False], baseline),
        "under_8s": summary(groups[True], baseline),
        "at_least_8s": summary(groups[False], baseline),
    }


def inputs(names, audio):
    for i, name in enumerate(names):
        data = audio.read(name + "_mic.wav")
        yield i, data
        with wave.open(io.BytesIO(data), "rb") as stream:
            rate = stream.getframerate()
            yield i, clip_bytes(stream, rate, stream.getnframes() - 2 * rate)
            for clip in excerpt_pair(stream, 6, (10, 55)):
                yield i, clip
            for clip in distributed_pair(stream, 6):
                yield i, clip


def agreement(first, second):
    return tuple(a if a == b else None for a, b in zip(first, second, strict=True))


def annotated_key(annotations, name):
    annotation = json.loads(annotations.read(name + ".jams"))
    key, = [r for a in annotation["annotations"] if a["namespace"] == "key_mode"
            for r in a["data"]]
    return key_name(key["value"])


def transpose(data, ref, steps):
    """Change playback rate and reference tonic together. This also changes tempo."""
    root, space, mode = ref.partition(" ")
    tonic = NOTES[(NOTES.index(root) + steps) % 12]
    output = io.BytesIO()
    with wave.open(io.BytesIO(data), "rb") as source, wave.open(output, "wb") as target:
        target.setparams(source.getparams())
        target.setframerate(round(source.getframerate() * 2 ** (steps / 12)))
        target.writeframes(source.readframes(source.getnframes()))
    return tonic + space + mode, output.getvalue()


def shifted_inputs(names, audio, annotations, steps, clips):
    for name in names:
        ref = annotated_key(annotations, name)
        data = audio.read(name + "_mic.wav")
        if clips:
            with wave.open(io.BytesIO(data), "rb") as source:
                for clip in excerpt_pair(source, 6, (10, 55)):
                    yield transpose(clip, ref, steps)
        else:
            yield transpose(data, ref, steps)


def transposed(root, baseline, *, clips=False):
    results = {}
    with guitarset_source(root) as (names, audio, annotations):
        for steps in (-2, 2):
            items = shifted_inputs(names, audio, annotations, steps, clips)
            rows = [(ref, *keys) for ref, keys in compare(items, baseline)]
            results[f"{steps:+d}"] = summary(rows, baseline)
    return results


def guitarset(root, baseline):
    with guitarset_source(root) as (names, audio, annotations):
        keys = [annotated_key(annotations, name) for name in names]
        data = list(compare(inputs(names, audio), baseline))

    if [i for i, _ in data] != [i for i in range(len(names)) for _ in range(6)]:
        raise ValueError("incomplete evaluation")
    tracks = []
    for i, ref in enumerate(keys):
        full, trimmed, a, b, c, d = [row for _, row in data[6 * i:6 * i + 6]]
        tracks.append({
            "full": [(ref, *full)],
            "trimmed": [(ref, *trimmed)],
            "continuous": [(ref, *a), (ref, *b)],
            "distributed": [(ref, *c), (ref, *d)],
            "checked": [(ref, *agreement(c, d))],
        })

    return {
        **by_split(names, tracks, baseline),
        "full_groups": by_group(names, tracks, "full", baseline),
        "continuous_groups": by_group(names, tracks, "continuous", baseline),
    }


def by_group(names, tracks, view, baseline):
    groups = {field: defaultdict(list) for field in ("player", "style", "role")}
    for name, track in zip(names, tracks, strict=True):
        player, lead, role = name.split("_")
        groups["player"][player].extend(track[view])
        groups["style"][style(lead)].extend(track[view])
        groups["role"][role].extend(track[view])

    return {
        field: {k: summary(v, baseline) for k, v in sorted(bucket.items())}
        for field, bucket in groups.items()
    }


def by_split(names, tracks, baseline):
    def subset(accept):
        selected = [t for n, t in zip(names, tracks, strict=True) if accept(n)]
        return {view: summary([row for t in selected for row in t[view]], baseline)
                for view in tracks[0]}

    return {
        "all": subset(lambda _: True),
        "development": subset(development_item),
        "validation": subset(lambda n: not development_item(n) and n[:2] not in HELD_OUT_PLAYERS),
        "held_out_players": subset(lambda n: n[:2] in HELD_OUT_PLAYERS),
        "held_out_both": subset(lambda n: n[:2] in HELD_OUT_PLAYERS
                                and n.split("_")[1] in HELD_OUT_SHEETS),
    }


# Two clips centered at the quarter points, then a centered clip for
# longer windows. No overlap within a duration. Durations reuse recordings.
DURATIONS = (3, 4, 5, 6, 7, 8, 10)


def short_clips(stream, seconds, *, single=False):
    n = stream.getnframes()
    length = seconds * stream.getframerate()
    count = 1 if single or seconds > 6 else 2
    if length <= 0 or n < count * length:
        raise ValueError("recording too short for duration sweep")
    margin = (n - count * length) // (2 * count)
    starts = (margin, n - length - margin) if count == 2 else (margin,)
    return [clip_bytes(stream, start, length) for start in starts]


def short(root, baseline):
    def items():
        for i, name in enumerate(names):
            with wave.open(io.BytesIO(audio.read(name + "_mic.wav")), "rb") as stream:
                for seconds in DURATIONS:
                    for clip in short_clips(stream, seconds):
                        yield (i, seconds), clip

    with guitarset_source(root) as (names, audio, annotations):
        refs = [annotated_key(annotations, name) for name in names]
        tracks = [{f"{s}s": [] for s in DURATIONS} for _ in names]
        for (i, seconds), keys in compare(items(), baseline):
            tracks[i][f"{seconds}s"].append((refs[i], *keys))
    return by_split(names, tracks, baseline)


def local_short(source, baseline):
    """One centered excerpt per duration on a fixed set of labeled WAVs."""
    durations = [s for s in DURATIONS if s <= 8]

    def items():
        for (_, ref), path in labeled_files(source):
            with wave.open(str(path), "rb") as audio:
                for seconds in durations:
                    clip, = short_clips(audio, seconds, single=True)
                    yield (seconds, ref), clip

    groups = {s: [] for s in durations}
    for (seconds, ref), keys in compare(items(), baseline):
        groups[seconds].append((ref, *keys))
    if not all(groups.values()):
        raise ValueError("no labeled recordings")
    return {f"{s}s": summary(rows, baseline) for s, rows in groups.items()}


if __name__ == "__main__":
    corpora = {
        "guitarset": guitarset, "short": short, "transposed": transposed,
        "short-transposed": lambda root, old: transposed(root, old, clips=True),
        "local": local, "local-short": local_short,
    }
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", choices=corpora)
    parser.add_argument("source", type=Path, help="GuitarSet directory or labeled WAV manifest")
    parser.add_argument("--baseline", type=Path, help="earlier examples/evaluate binary")
    args = parser.parse_args()
    result = corpora[args.corpus](args.source, args.baseline)
    print(json.dumps(result, indent=2, allow_nan=False))
