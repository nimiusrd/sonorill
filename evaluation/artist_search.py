"""Measure label retrieval between artists and albums without sending metadata to Rust."""

import argparse
from collections import defaultdict, namedtuple
import json
from pathlib import Path
from random import Random
from statistics import mean, quantiles

from album_splits import AlbumSplits
from benchmark import analyze
from different import CUTOFF, averages, chance, local_entries, metrics


Track = namedtuple("Track", "work label gallery album artist")
Trial = namedtuple("Trial", "query pool relevant")
PROFILES = ("default", "sound", "style", "discovery", "timbre_only")
METRICS = ("top1", "hit5", "precision5", "ndcg5", "map")


def trials(entries, *, combined=False, fixed_queries=None):
    """An artist or work appears only once. Compilations stay on one side."""
    if fixed_queries is not None:
        if not combined or not fixed_queries or not fixed_queries.issubset({e.artist for e in entries}):
            raise ValueError("fixed queries need an artist subset and the combined pool")
    for field in ("artist", "work"):
        if len({getattr(e, field) for e in entries}) != len(entries):
            raise ValueError(f"expected one track per {field}")
    if {e.gallery for e in entries} != {"a", "b"}:
        raise ValueError("expected galleries a and b")
    albums = {}
    for e in entries:
        if albums.setdefault(e.album, e.gallery) != e.gallery:
            raise ValueError("an album crosses galleries")
    plan = []
    for e in entries:
        pool = {i for i, other in enumerate(entries)
                if e.album != other.album and (combined or e.gallery != other.gallery)}
        if fixed_queries is not None and e.artist in fixed_queries:
            # Retain the original indices for the two full rankings.
            pool = {i for i in pool if entries[i].artist not in fixed_queries}
        relevant = {i for i in pool if entries[i].label == e.label}
        if len(pool) < CUTOFF or not relevant or relevant == pool:
            raise ValueError("each query needs at least five candidates and both hits and misses")
        plan.append(Trial(e, pool, relevant))
    return plan


def measure(plan, ranking, splits=None):
    """Preserve the full denominator when a candidate has no comparable features."""
    rows = []
    for i, (t, order) in enumerate(zip(plan, ranking, strict=True)):
        if (any(type(j) is not int or j == i or not 0 <= j < len(plan) for j in order)
                or len(set(order)) != len(order)):
            raise ValueError("invalid candidate ranking")
        if splits is not None:
            rows.append(splits.expected(t.query, order))
        else:
            flags = [j in t.relevant for j in order if j in t.pool]
            rows.append(metrics(flags, len(t.relevant)))
    return rows


def shared_neighbors(plan, ranking):
    """Replay find_neighbors from validated pair rankings, after filtering each pool."""
    positions = [{j: rank for rank, j in enumerate(row)} for row in ranking]
    for trial, order in zip(plan, ranking, strict=True):
        candidates = [j for j in order if j in trial.pool]
        window = candidates[:48]
        if len(window) <= 5:
            yield candidates
            continue

        def priority(index):
            j = window[index]
            # The candidate cannot vote for itself. Use the next match to
            # complete the query's four peers when j is in the leading four.
            front = [k for k in window[:5] if k != j][:4]
            ranks = positions[j]
            peers = sorted((k for k in window if k in ranks), key=ranks.__getitem__)[:4]
            shared = len(set(front).intersection(peers))
            return (index + 2) * 3 ** (4 - shared)

        indices = sorted(range(len(window)), key=priority)
        yield [window[i] for i in indices] + candidates[48:]


def groups(plan, field):
    result = defaultdict(list)
    for i, t in enumerate(plan):
        result[getattr(t.query, field)].append(i)
    return list(result.values())


def summary(plan, rows):
    def macro(field):
        return averages([averages([rows[i] for i in group]) for group in groups(plan, field)])

    return {
        "queries": averages(rows),
        "macro_labels": macro("label"),
        "macro_albums": macro("album"),
        "sides": {
            side: averages([row for t, row in zip(plan, rows, strict=True)
                            if t.query.gallery == side])
            for side in sorted({t.query.gallery for t in plan})
        },
    }


def compare(plan, before, after, draws=0):
    """Keep the candidate pools fixed. Resample whole query labels with both sides."""
    if draws < 0 or draws == 1:
        raise ValueError("bootstrap needs zero or at least two draws")
    delta = [tuple(b[k] - a[k] for k in METRICS)
             for a, b in zip(before, after, strict=True)]
    labels = groups(plan, "label")
    if draws and len(labels) < 2:
        raise ValueError("bootstrap requires at least two query labels")
    sums = [tuple(sum(delta[i][j] for i in group) for j in range(len(METRICS)))
            for group in labels]
    rng = Random(42)
    samples = [[] for _ in METRICS]
    for _ in range(draws):
        chosen = rng.choices(range(len(labels)), k=len(labels))
        n = sum(len(labels[i]) for i in chosen)
        for j, values in enumerate(samples):
            values.append(sum(sums[i][j] for i in chosen) / n)

    result = {}
    for j, metric in enumerate(METRICS):
        changes = [d[j] for d in delta]
        total = sum(changes)
        omit = [(total - s[j]) / (len(plan) - len(group))
                for group, s in zip(labels, sums, strict=True) if len(group) < len(plan)]
        item = {"difference": mean(changes),
                "gained": sum(x > 1e-12 for x in changes), "lost": sum(x < -1e-12 for x in changes)}
        if omit:
            item["omit_one_label"] = [min(omit), max(omit)]
        if draws:
            cutoffs = quantiles(samples[j], n=40, method="inclusive")
            item["paired_label_interval_95"] = [cutoffs[0], cutoffs[-1]]
        result[metric] = item
    return result


def query_indices(plan, artists):
    if artists is None:
        return range(len(plan))
    if not artists or not artists.issubset({t.query.artist for t in plan}):
        raise ValueError("expected a non-empty subset of the manifest's artists")
    return [i for i, t in enumerate(plan) if t.query.artist in artists]


def score(plan, current, previous=None, *, draws=0, splits=None, artists=None, neighbors=False):
    # The ranks and split model still refer to every input track. Select
    # queries only when aggregating so distractors never disappear.
    indices = query_indices(plan, artists)
    queries = [plan[i] for i in indices]

    def bounds(which):
        lengths = [len(getattr(t, which)) for t in queries]
        return [min(lengths), max(lengths)]

    def measure_all(orders):
        result = {}
        for p in PROFILES:
            if p in orders:
                rows = measure(plan, orders[p], splits)
                result[p] = [rows[i] for i in indices]
        if not result:
            raise ValueError("no supported profiles")
        return result

    current_rows = measure_all(current)
    if neighbors:
        if splits is not None or "discovery" not in current:
            raise ValueError("shared neighbors require discovery rankings and a fixed pool")
        reranked = measure(plan, shared_neighbors(plan, current["discovery"]))
        current_rows["discovery_neighbors"] = [reranked[i] for i in indices]
    random_rows = [chance(len(t.pool), len(t.relevant)) for t in queries]
    result = {
        "query_count": len(queries),
        "query_labels": len({t.query.label for t in queries}),
        "candidates": bounds("pool"),
        "relevant": bounds("relevant"),
        "random": summary(queries, random_rows),
        "profiles": {p: summary(queries, v) for p, v in current_rows.items()},
    }
    if splits is not None:
        result["partitions"] = splits.partitions
    if previous is not None:
        prior = measure_all(previous)
        result["previous"] = {p: summary(queries, v) for p, v in prior.items()}
        pairs = [(p, p) for p in current_rows if p in prior]
        if "discovery" in current_rows:
            pairs.extend(("discovery", p) for p in ("default", "sound", "style") if p in prior)
        result["changes"] = {
            p if p == old else f"{p}_vs_{old}": compare(queries, prior[old], current_rows[p], draws)
            for p, old in pairs
        }
        if neighbors:
            for name, rows in (("discovery", current_rows), ("default", prior)):
                if name in rows:
                    result["changes"][f"neighbors_vs_{name}"] = compare(
                        queries, rows[name], current_rows["discovery_neighbors"], draws)
    elif draws:
        raise ValueError("bootstrap requires a baseline")
    return result


def evaluate(source, executable=None, baseline=None, *, draws=0, balanced_splits=False,
             artists=None, fixed_catalog=False, neighbors=False):
    if draws < 0 or draws == 1 or (draws and baseline is None):
        raise ValueError("use zero draws or at least two with a baseline")
    if fixed_catalog and not artists:
        raise ValueError("a fixed catalog requires query artists")
    items = local_entries(source, entry_type=Track)
    entries = [e for e, _ in items]
    opposite = trials(entries)
    combined = trials(entries, combined=True)
    catalog = trials(entries, combined=True, fixed_queries=artists) if fixed_catalog else None
    indices = query_indices(opposite, artists)
    if draws and len({entries[i].label for i in indices}) < 2:
        raise ValueError("bootstrap requires at least two query labels")
    splits = AlbumSplits(entries) if balanced_splits else None
    # Use the same shuffled index order for both binaries. The adapter
    # accepts only the WAV bytes and ranks all tracks before any filtering.
    def rankings(binary):
        labels, _, orders = analyze(items, executable=binary)
        if labels != entries:
            raise ValueError("input order changed during analysis")
        return orders

    previous = rankings(baseline) if baseline else None
    current = rankings(executable)
    def fixed_scores(plan):
        return score(plan, current, previous, draws=draws, artists=artists, neighbors=neighbors)

    results = {
        "artists": len(entries),
        "albums": len({e.album for e in entries}),
        "labels": len({e.label for e in entries}),
        "bootstrap_draws": draws,
        "opposite": fixed_scores(opposite),
        "combined": fixed_scores(combined),
    }
    if splits is not None:
        # Changing the pool changes each candidate's neighbors, so the
        # fixed-ranking expectation applies only to the direct profiles.
        results["balanced_splits"] = score(opposite, current, previous, draws=draws,
                                           splits=splits, artists=artists)
    if catalog is not None:
        results["catalog"] = fixed_scores(catalog)
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="work/label/gallery/album/artist/wav TSV")
    parser.add_argument("--executable", type=Path, help="current examples/evaluate binary")
    parser.add_argument("--baseline", type=Path, help="earlier examples/evaluate binary")
    parser.add_argument("--bootstrap", type=int, default=0, help="paired query-label resamples")
    parser.add_argument("--balanced-splits", action="store_true",
                        help="average all equal-count album splits (one label per album)")
    parser.add_argument("--query-artists", type=Path,
                        help="UTF-8 file with one query artist per line, keeping all candidates")
    parser.add_argument("--fixed-catalog", action="store_true",
                        help="also exclude all query artists from the combined candidate pool")
    parser.add_argument("--neighbors", action="store_true",
                        help="also rerank discovery by shared neighbors in fixed pools")
    args = parser.parse_args()
    artists = None
    if args.query_artists:
        lines = args.query_artists.read_text(encoding="utf-8-sig").splitlines()
        artists = {line.strip() for line in lines}
    print(json.dumps(evaluate(args.source, args.executable, args.baseline,
                              draws=args.bootstrap, balanced_splits=args.balanced_splits,
                              artists=artists, fixed_catalog=args.fixed_catalog,
                              neighbors=args.neighbors),
                     indent=2, allow_nan=False))
