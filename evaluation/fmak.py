"""Test the key matcher on FMA aggregate chroma and FMAKv2 labels. No audio or network."""

import argparse
import csv
import hashlib
import io
from itertools import chain, islice
import json
import math
from pathlib import Path
import subprocess
import zipfile

from benchmark import key_name

NOTES = "C C# D D# E F F# G G# A A# B".split()


def verify(path, digest, algorithm):
    with path.open("rb") as source:
        if hashlib.file_digest(source, algorithm).hexdigest() != digest:
            raise ValueError(f"unexpected {path.name} checksum")


def annotations(rows):
    labels = {}
    for row in rows:
        track = int(row["track_id"])
        note, mode = row["key_and_mode"].split()
        key = key_name(f"{note}:{mode.lower()}")
        if track in labels or key.split()[0] not in NOTES or mode.lower() not in {"major", "minor"}:
            raise ValueError("duplicate track or invalid key")
        labels[track] = key
    return labels


def distributions(rows, labels):
    features, statistics, bins, ids = (next(rows) for _ in range(4))
    columns = [i for i, (name, stat) in enumerate(zip(features, statistics, strict=True))
               if name == "chroma_cqt" and stat == "mean"]
    if ids[0] != "track_id" or [int(bins[i]) for i in columns] != list(range(1, 13)):
        raise ValueError("expected twelve ordered mean CQT chroma columns")
    selected = {}
    for row in rows:
        track = int(row[0])
        if track not in labels:
            continue
        if track in selected:
            raise ValueError("duplicate feature row")
        values = [float(row[i]) for i in columns]
        if not all(math.isfinite(x) and x >= 0 for x in values):
            raise ValueError("invalid feature value")
        selected[track] = values
    if selected.keys() != labels.keys():
        raise ValueError("missing annotated track")
    return [selected[i] for i in labels]


def predict(vectors):
    """Send only the twelve numbers, in C through B order, to the example."""
    data = "".join(" ".join(map(str, v)) + "\n" for v in vectors)
    result = subprocess.run(
        ["cargo", "run", "--frozen", "--quiet", "--release", "--example", "estimate_chroma"],
        cwd=Path(__file__).resolve().parents[1], input=data, text=True, check=True,
        stdout=subprocess.PIPE,
    )
    reports = []
    for line in result.stdout.splitlines():
        key, confidence = line.split("\t")
        reports.append((None if key == "-" else key, float(confidence)))
    return reports


def summary(labels, predictions):
    pairs = list(zip(labels, predictions, strict=True))
    return {
        "n": len(pairs),
        "estimated": sum(key is not None for _, (key, _) in pairs),
        "exact": sum(key == ref for ref, (key, _) in pairs),
        "tonic": sum(key is not None and key.split()[0] == ref.split()[0]
                     for ref, (key, _) in pairs),
        "confident": sum(c >= 0.5 for _, (_, c) in pairs),
        "confident_exact": sum(c >= 0.5 and key == ref for ref, (key, c) in pairs),
    }


def remove_floor(v):
    floor = min(v)
    return [x - floor for x in v]


def cqt_contrast(v):
    """Use local semitone contrast on dense, track-averaged CQT bins only."""
    # Don't promote tiny differences in an almost uniform input to full scale.
    total = sum(v)
    if not total or math.hypot(*(x / total - 1 / 12 for x in v)) < 0.02:
        return [0.0] * 12
    return remove_floor([x - (v[i - 1] + v[(i + 1) % 12]) / 2 for i, x in enumerate(v)])


def artist_split(source, labels):
    # tracks.csv includes long, quoted text fields. Restore the caller's limit.
    limit = csv.field_size_limit(4_000_000)
    try:
        rows = csv.reader(source)
        group, field, ids = (next(rows) for _ in range(3))
        column = list(zip(group, field, strict=True)).index(("artist", "id"))
        if ids[0] != "track_id":
            raise ValueError("expected FMA track IDs")
        artists = {int(row[0]): int(row[column]) for row in rows if int(row[0]) in labels}
    finally:
        csv.field_size_limit(limit)
    return [artists[track] % 5 == 0 for track in labels]


def evaluate(metadata, fmak):
    verify(fmak, "3b2d16784ffbda850c8ddf0519478bfd", "md5")
    verify(metadata, "f0df49ffe5f2a6008d7dc83c6915b31835dfe733", "sha1")
    with fmak.open(encoding="utf-8", newline="") as source:
        labels = annotations(csv.DictReader(source))
    with zipfile.ZipFile(metadata) as archive:
        with archive.open("fma_metadata/tracks.csv") as source:
            development = artist_split(io.TextIOWrapper(source, encoding="utf-8"), labels)
        with archive.open("fma_metadata/features.csv") as source:
            # Numeric rows have no embedded newlines. Skip parsing unrelated tracks.
            rows = io.TextIOWrapper(source, encoding="utf-8")
            header = list(islice(rows, 4))
            body = (row for row in rows if int(row.partition(",")[0]) in labels)
            vectors = distributions(csv.reader(chain(header, body)), labels)

    keys = list(labels.values())
    result = {}
    for name, transform in (("raw", None), ("floor_removed", remove_floor),
                            ("neighbor_contrast", cqt_contrast)):
        output = predict(map(transform, vectors) if transform else vectors)
        stats = {"all": summary(keys, output)}
        for subset, flag in (("development", True), ("other_artists", False)):
            indices = [i for i, dev in enumerate(development) if dev == flag]
            stats[subset] = summary([keys[i] for i in indices], [output[i] for i in indices])
        result[name] = stats
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("metadata", type=Path, help="fma_metadata.zip")
    parser.add_argument("annotations", type=Path, help="fmakv2.csv")
    args = parser.parse_args()
    print(json.dumps(evaluate(args.metadata, args.annotations), indent=2, allow_nan=False))
