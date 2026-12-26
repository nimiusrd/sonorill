"""Compare ordinary and diverse top fives on exactly the same eligible works."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import shutil
import subprocess

from benchmark import guitarset_source
from different import CUTOFF, guitar_labels, local_entries, other_player
from excerpt_search import inputs


def trials(entries, *, originals=None, accept=None):
    """Only original recordings may compete. Filter *before* diversifying."""
    galleries = defaultdict(list)
    for i, item in enumerate(entries[:originals]):
        galleries[item.gallery].append(i)
    for i, query in enumerate(entries):
        if originals is not None and i < originals:
            continue
        for gallery, pool in galleries.items():
            if accept and not accept(query, gallery):
                continue
            candidates = [j for j in pool if entries[j].work != query.work]
            if len(candidates) < CUTOFF:
                raise ValueError("need at least five other works per gallery")
            relevant = {j for j in candidates if entries[j].label == query.label}
            if relevant:
                yield i, candidates, relevant


def checked(result, pool):
    """Check IDs and the first-place invariant before computing any metric."""
    eligible = set(pool)
    for name in ("default", "sound", "style"):
        ordinary, diverse = result[name]
        if len(ordinary) != len(diverse) or ordinary[:1] != diverse[:1]:
            raise ValueError("diversification changed the first result or list length")
        for hits in (ordinary, diverse):
            if len(hits) > CUTOFF or len(set(hits)) != len(hits) or not set(hits) <= eligible:
                raise ValueError("invalid shortlist")
        yield name, ordinary, diverse


def score(rows, predict):
    totals = defaultdict(Counter)
    count = 0
    for query, pool, relevant in rows:
        count += 1
        for name, ordinary, diverse in checked(predict(query, pool), pool):
            a, b = (len(relevant.intersection(hits)) for hits in (ordinary, diverse))
            totals[name].update({
                "top1": len(relevant.intersection(ordinary[:1])),
                "ordinary_hit5": int(a > 0), "diverse_hit5": int(b > 0),
                "gained": int(a == 0 < b), "lost": int(b == 0 < a),
                "ordinary_relevant": a, "diverse_relevant": b,
            })
    if not count:
        raise ValueError("no trials with a relevant candidate")
    return {"trials": count, "slots": count * CUTOFF, "profiles": dict(totals)}


def with_ranker(items, measure, executable=None):
    """Analyze once and let measure request only the rankings it needs."""
    command = ["cargo", "run", "--release", "--frozen", "--quiet", "--example", "shortlist"]
    if executable is not None:
        command = [str(executable.resolve())]
    with subprocess.Popen(command, cwd=Path(__file__).resolve().parents[1],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        def predict(query, pool):
            child.stdin.write((" ".join(map(str, [query, *pool])) + "\n").encode())
            child.stdin.flush()
            return json.loads(child.stdout.readline())

        entries = []
        with child.stdin:
            for entry, audio in items:
                size = audio.stat().st_size if isinstance(audio, Path) else len(audio)
                if not size:
                    raise ValueError("empty WAV")
                child.stdin.write(f"{size}\n".encode())
                if isinstance(audio, Path):
                    with audio.open("rb") as source:
                        shutil.copyfileobj(source, child.stdin)
                else:
                    child.stdin.write(audio)
                entries.append(entry)
            child.stdin.write(b"0\n")
            result = measure(entries, predict)
        if child.wait():
            raise RuntimeError("shortlist evaluation failed")
    return result


def run(items, *, originals=None, accept=None, executable=None):
    def measure(entries, predict):
        return score(trials(entries, originals=originals, accept=accept), predict)

    return with_ranker(items, measure, executable)


def evaluate(source, guitarset=False, *, seconds=None, starts=None, cross_role=False, executable=None):
    if guitarset:
        if seconds is not None or starts is not None:
            raise ValueError("excerpts require a local manifest")
        with guitarset_source(source) as (names, audio, _):
            items = ((entry, audio.read(name + "_mic.wav"))
                     for name, entry in zip(names, guitar_labels(names), strict=True))
            result = run(items, accept=lambda q, g: other_player(q, g, cross_role=cross_role),
                         executable=executable)
        return {"cross_role": cross_role, **result}

    if cross_role:
        raise ValueError("cross_role requires GuitarSet")
    if starts is not None and seconds is None:
        raise ValueError("starts requires seconds")
    files = local_entries(source)
    if seconds is None:
        return run(files, executable=executable)
    starts = (20, 65) if starts is None else tuple(starts)
    result = run(inputs(files, seconds, starts), originals=len(files), executable=executable)
    return {"seconds": seconds, "starts_percent": list(starts), **result}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", choices=["local", "guitarset"])
    parser.add_argument("source", type=Path, help="work/label/gallery/wav TSV or GuitarSet directory")
    parser.add_argument("--seconds", type=int, help="use short local queries")
    parser.add_argument("--starts", type=int, nargs="+", help="start percentages (default 20 65)")
    parser.add_argument("--cross-role", action="store_true", help="compare solos and accompaniment")
    args = parser.parse_args()
    report = evaluate(args.source, args.corpus == "guitarset", seconds=args.seconds,
                      starts=args.starts, cross_role=args.cross_role)
    print(json.dumps(report, indent=2, allow_nan=False))
