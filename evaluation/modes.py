"""Audit minor keys and relative-key mistakes using labeled PCM recordings."""

import argparse
from collections import Counter, defaultdict
import csv
import io
from itertools import batched
import json
from pathlib import Path
import wave

from benchmark import (
    HELD_OUT_PLAYERS, analyze, clip_bytes, development_item, excerpt_pair, guitarset_source,
    key_name, style,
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


def breakdown(records, baseline):
    """Keep abstentions in the overall denominator, then compare identical eligible inputs."""
    current = [relation(ref, key) for ref, key, _ in records]
    result = {"n": len(records), "current": counts(current)}
    result["predicted_modes"] = {"current": predicted_modes(k for _, k, _ in records)}
    if baseline:
        result["predicted_modes"]["previous"] = predicted_modes(k for _, _, k in records)
        previous = [relation(ref, old) for ref, _, old in records]
        pairs = list(zip(previous, current, strict=True))
        result["gained_exact"] = sum(a != "exact" and b == "exact" for a, b in pairs)
        result["lost_exact"] = sum(a == "exact" and b != "exact" for a, b in pairs)
        common = [(a, b) for a, b in pairs if "unknown" not in (a, b)]
        result.update(previous=counts(previous), common={
            "n": len(common),
            "previous": counts(a for a, _ in common),
            "current": counts(b for _, b in common),
            "relative_to_exact": common.count(("relative", "exact")),
            "exact_to_relative": common.count(("exact", "relative")),
        })
    return result


def summary(records, baseline):
    return {
        mode: breakdown([r for r in records if r[0].endswith(" " + mode)], baseline)
        for mode in ("major", "minor")
    }


def labeled_files(manifest):
    seen = set()
    with manifest.open(encoding="utf-8-sig", newline="") as source:
        rows = csv.reader(source, delimiter="\t", strict=True)
        if next(rows, None) != ["key", "wav"]:
            raise ValueError("expected key and wav columns")
        for n, row in enumerate(rows, 2):
            if len(row) != 2 or not row[1].strip():
                raise ValueError(f"missing recording on line {n}")
            fields = row[0].split()
            if len(fields) != 2 or fields[0] not in NOTES or fields[1] not in ("major", "minor"):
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
    records = [(ref, *keys) for (_, ref), keys in compare(labeled_files(source), baseline)]
    if not records:
        raise ValueError("no labeled recordings")
    return summary(records, baseline)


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
    root, mode = ref.split()
    tonic = NOTES[(NOTES.index(root) + steps) % 12]
    output = io.BytesIO()
    with wave.open(io.BytesIO(data), "rb") as source, wave.open(output, "wb") as target:
        target.setparams(source.getparams())
        target.setframerate(round(source.getframerate() * 2 ** (steps / 12)))
        target.writeframes(source.readframes(source.getnframes()))
    return f"{tonic} {mode}", output.getvalue()


def transposed(root, baseline):
    results = {}
    with guitarset_source(root) as (names, audio, annotations):
        for steps in (-2, 2):
            items = (transpose(audio.read(n + "_mic.wav"), annotated_key(annotations, n), steps)
                     for n in names)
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

    def subset(accept):
        selected = [t for n, t in zip(names, tracks, strict=True) if accept(n)]
        return {view: summary([row for t in selected for row in t[view]], baseline)
                for view in tracks[0]}

    groups = {field: defaultdict(list) for field in ("player", "style", "role")}
    for name, track in zip(names, tracks, strict=True):
        player, lead, role = name.split("_")
        groups["player"][player].extend(track["full"])
        groups["style"][style(lead)].extend(track["full"])
        groups["role"][role].extend(track["full"])

    return {
        "all": subset(lambda _: True),
        "development": subset(development_item),
        "validation": subset(lambda n: not development_item(n) and n[:2] not in HELD_OUT_PLAYERS),
        "held_out_players": subset(lambda n: n[:2] in HELD_OUT_PLAYERS),
        "full_groups": {
            field: {k: summary(v, baseline) for k, v in sorted(bucket.items())}
            for field, bucket in groups.items()
        },
    }


if __name__ == "__main__":
    corpora = {"guitarset": guitarset, "transposed": transposed, "local": local}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", choices=corpora)
    parser.add_argument("source", type=Path, help="GuitarSet directory or labeled WAV manifest")
    parser.add_argument("--baseline", type=Path, help="earlier examples/evaluate binary")
    args = parser.parse_args()
    result = corpora[args.corpus](args.source, args.baseline)
    print(json.dumps(result, indent=2, allow_nan=False))
