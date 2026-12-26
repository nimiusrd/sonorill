"""Cross-album artist retrieval from existing FMA MFCC summaries. No audio or network."""

import argparse
from collections import Counter, defaultdict
import csv
from dataclasses import dataclass
import io
import json
import math
from pathlib import Path
import random
import re
from statistics import mean, pstdev
import subprocess
import unicodedata
import zipfile

from fmak import verify

SPLITS = ("training", "validation", "test")
METHODS = ("euclidean", "manhattan", "sonorill")


@dataclass(frozen=True, slots=True)
class Track:
    number: int
    artist: int
    album: int
    title: str
    release: str
    credit: str
    split: str


def normalized(text):
    return "".join(c for c in unicodedata.normalize("NFKC", text).casefold() if c.isalnum())


def metadata(rows):
    header = list(zip(next(rows), next(rows), strict=True))
    columns = [header.index(pair) for pair in (
        ("artist", "id"), ("album", "id"), ("track", "title"), ("album", "title"),
        ("artist", "name"), ("set", "split"), ("track", "duration"),
    )]
    if next(rows)[0] != "track_id":
        raise ValueError("expected FMA track IDs")
    tracks = {}
    artists = defaultdict(set)
    credits = defaultdict(set)
    splits = defaultdict(set)
    for row in rows:
        number = int(row[0])
        artist, album, title, release, credit, split, duration = (row[j] for j in columns)
        if int(artist or 0) <= 0 or int(album or 0) <= 0 or int(duration or 0) < 30:
            continue
        title = normalized(re.split(r"[\(\[\{]", title, maxsplit=1)[0])
        release, credit = normalized(release), normalized(credit)
        if not title or not release or credit in {"", "various", "variousartists", "unknown"}:
            continue
        if number in tracks or split not in SPLITS:
            raise ValueError("duplicate track or unexpected split")
        track = Track(number, int(artist), int(album), title, release, credit, split)
        tracks[number] = track
        artists[credit].add(track.artist)
        credits[track.artist].add(credit)
        splits[track.artist].add(split)
    if any(len(values) != 1 for values in splits.values()):
        raise ValueError("artist in more than one split")
    # Exclude ambiguous names and inconsistent IDs, across all splits.
    return {k: t for k, t in tracks.items() if len(artists[t.credit]) == len(credits[t.artist]) == 1}


def features(rows, tracks):
    header = list(zip(next(rows), next(rows), next(rows), strict=True))
    # The first FMA column is the constant term. Compare coefficients 1..19.
    indices = [header.index(("mfcc", stat, f"{i:02}"))
               for stat in ("mean", "std") for i in range(2, 21)]
    if next(rows)[0] != "track_id":
        raise ValueError("expected FMA feature IDs")
    vectors = {}
    for row in rows:
        number = int(row[0])
        if number not in tracks:
            continue
        if number in vectors:
            raise ValueError("duplicate feature row")
        values = tuple(float(row[i]) for i in indices)
        if all(map(math.isfinite, values)) and min(values[19:]) > 0:
            vectors[number] = values
    counts = Counter(vectors.values())
    return {k: v for k, v in vectors.items() if counts[v] == 1}


def read_archive(path):
    verify(path, "f0df49ffe5f2a6008d7dc83c6915b31835dfe733", "sha1")
    with zipfile.ZipFile(path) as archive:
        def read(name, parse, *args):
            with archive.open(f"fma_metadata/{name}.csv") as source:
                rows = csv.reader(io.TextIOWrapper(source, encoding="utf-8", newline=""))
                return parse(rows, *args)

        previous = csv.field_size_limit(4_000_000)
        try:
            tracks = read("tracks", metadata)
            vectors = read("features", features, tracks)
        finally:
            csv.field_size_limit(previous)
    return [t for k, t in tracks.items() if k in vectors], vectors


def distinct(a, b):
    return a.album != b.album and a.release != b.release and a.title != b.title


def pairs(tracks, split, seed=42):
    """One pair per artist, independent of acoustic distances."""
    artists = defaultdict(list)
    for item in tracks:
        if item.split == split:
            artists[item.artist].append(item)
    rng = random.Random(seed)
    selected = []
    for _, group in sorted(artists.items()):
        if len({t.album for t in group}) < 2:
            continue
        rng.shuffle(group)
        pair = next(((a, b) for i, a in enumerate(group) for b in group[i + 1:]
                     if distinct(a, b)), None)
        if pair:
            selected.append(pair)
    rng.shuffle(selected)
    return selected


def trials(selected, size):
    """Reverse the whole gallery together. Neither direction includes the query album."""
    if not selected or len({a.artist for a, _ in selected}) != len(selected):
        raise ValueError("expected one pair per artist")
    if any(a.artist != b.artist or not distinct(a, b) for a, b in selected):
        raise ValueError("invalid cross-album pair")
    if not 5 <= size <= len(selected):
        raise ValueError("need at least five eligible artists per gallery")
    rng = random.Random(2026)
    for a, b in selected:
        for side, (query, target) in enumerate(((a, b), (b, a))):
            negatives = [row[1 - side] for row in selected
                         if row[0].artist != query.artist and distinct(query, row[1 - side])]
            if len(negatives) < size - 1:
                raise ValueError("insufficient cross-album candidates")
            gallery = [target, *rng.sample(negatives, size - 1)]
            rng.shuffle(gallery)
            yield query, target, gallery


def predict(selected, vectors, size, executable=None):
    """Only numeric vectors and independently shuffled array indices reach Rust."""
    order = [t for pair in selected for t in pair]
    random.Random(17).shuffle(order)
    index = {t.number: i for i, t in enumerate(order)}
    if len(index) != len(order):
        raise ValueError("duplicate recording")
    command = ["cargo", "run", "--release", "--frozen", "--quiet", "--example", "compare_mfcc"]
    if executable is not None:
        command = [str(executable.resolve())]
    ranks = {method: [] for method in METHODS}
    with subprocess.Popen(command, cwd=Path(__file__).resolve().parents[1], text=True,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        with child.stdin:
            print(len(order), file=child.stdin)
            for track in order:
                print(*vectors[track.number], file=child.stdin)
            for query, target, pool in trials(selected, size):
                ids = [index[t.number] for t in pool]
                print(index[query.number], *ids, file=child.stdin, flush=True)
                ranking = json.loads(child.stdout.readline())
                for name in METHODS:
                    row = ranking[name]
                    if len(row) != size or set(row) != set(ids):
                        raise ValueError("incomplete or invalid ranking")
                    ranks[name].append(row.index(index[target.number]) + 1)
        if child.wait():
            raise RuntimeError("MFCC comparison failed")
    return ranks


def changes(old, new, cutoff):
    delta = [int(b <= cutoff) - int(a <= cutoff) for a, b in zip(old, new, strict=True)]
    # The two directions for one artist are not independent queries.
    per_artist = [x + y for x, y in zip(delta[::2], delta[1::2], strict=True)]
    return {
        "gained": delta.count(1), "lost": delta.count(-1),
        "artists_up": sum(v > 0 for v in per_artist),
        "artists_down": sum(v < 0 for v in per_artist),
    }


def training_scale(tracks, vectors):
    """Fit per-coordinate reference distances without consulting the test artists."""
    rows = [vectors[t.number] for t in tracks if t.split == "training"]
    if len(rows) < 2:
        raise ValueError("need training vectors for standardized distances")
    # Centering cancels in pairwise differences. Preserve non-negative deviations.
    return tuple(pstdev(column) or 1.0 for column in zip(*rows, strict=True))


def compare(selected, vectors, size, scales, executable=None):
    """Repeat exactly the same candidate draws with scaled L1 and L2 controls."""
    raw = predict(selected, vectors, size, executable)
    scaled = {t.number: tuple(x / s for x, s in zip(vectors[t.number], scales, strict=True))
              for pair in selected for t in pair}
    for name, values in predict(selected, scaled, size, executable).items():
        if name != "sonorill":
            raw[f"standardized_{name}"] = values
    return summarize(raw, size)


def summarize(ranks, size):
    current = ranks["sonorill"]
    if not current or len(current) % 2:
        raise ValueError("expected both directions for every artist")
    scores = {}
    for method, values in ranks.items():
        if len(values) != len(current) or not all(1 <= r <= size for r in values):
            raise ValueError("invalid ranks or mismatched query count")
        scores[method] = {"top1": values.count(1), "hit5": sum(v <= 5 for v in values),
                          "mrr": mean(1 / v for v in values)}
        if method != "sonorill":
            scores[method]["changes_to_sonorill"] = {
                name: changes(values, current, k) for name, k in (("top1", 1), ("hit5", 5))
            }
    return {"artists": len(current) // 2, "queries": len(current), "candidates": size,
            "random_rates": {"top1": 1 / size, "hit5": 5 / size}, "scores": scores}


def evaluate_split(tracks, vectors, split, size, scales, executable=None, *, draws=1):
    """Keep the first draw as the main result. Repeated draws reuse artists."""
    if draws < 1:
        raise ValueError("need at least one draw")
    scores = defaultdict(lambda: defaultdict(list))
    distinct_pairs = set()
    artists = None
    result = None
    for seed in range(42, 42 + draws):
        selected = pairs(tracks, split, seed)
        current = {a.artist for a, _ in selected}
        if artists is not None and current != artists:
            raise ValueError("artist set changed between draws")
        artists = current
        row = compare(selected, vectors, size, scales, executable)
        if result is None:
            result = row
        if draws == 1:
            return result
        distinct_pairs.update(tuple(sorted((a.number, b.number))) for a, b in selected)
        for name, metrics in row["scores"].items():
            for metric in ("top1", "hit5", "mrr"):
                scores[name][metric].append(metrics[metric])
    result["sensitivity"] = {
        "draws": draws, "distinct_pairs": len(distinct_pairs), "scores": scores,
    }
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="local fma_metadata.zip")
    parser.add_argument("--split", nargs="+", choices=SPLITS, default=["test"])
    parser.add_argument("--candidates", type=int, default=100)
    parser.add_argument("--draws", type=int, default=1,
                        help="repeat the track pairing with seeds starting at 42")
    parser.add_argument("--executable", type=Path, help="examples/compare_mfcc binary")
    args = parser.parse_args()
    records, stats = read_archive(args.archive)
    scales = training_scale(records, stats)
    result = {}
    for group in args.split:
        result[group] = evaluate_split(records, stats, group, args.candidates, scales,
                                       args.executable, draws=args.draws)
    print(json.dumps(result, indent=2, allow_nan=False))
