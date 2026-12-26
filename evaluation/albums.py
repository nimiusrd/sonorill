"""Compare alternate arrangements and strict cross-album retrieval using private WAVs."""

import argparse
from collections import Counter, defaultdict, namedtuple
import json
from pathlib import Path
from statistics import mean

from different import CUTOFF, chance, local_entries
from excerpt_search import inputs, offsets
from positions import report
from shortlist import checked, with_ranker

Recording = namedtuple("Recording", "work label gallery album")


def trials(entries):
    """The two arrangement galleries have at most one version per work.
    Shared recordings add the same distractors to both. A strict trial
    also removes all recordings from the query's album before ranking.
    """
    groups = {key: [] for key in ("main", "alternate", "shared")}
    for i, entry in enumerate(entries):
        if entry.gallery not in groups:
            raise ValueError("expected main, alternate or shared gallery")
        groups[entry.gallery].append(i)
    main, alternate, shared = (groups[g] for g in ("main", "alternate", "shared"))
    originals = {entries[i].work for i in main}
    if not main or any(entries[i].work not in originals for i in alternate):
        raise ValueError("each alternate requires a main recording")
    if any(entries[i].work in originals for i in shared):
        raise ValueError("shared and main works must be disjoint")

    def eligible(name, queries, gallery, *, strict=False):
        for i in queries:
            q = entries[i]
            pool = [j for j in gallery if entries[j].work != q.work
                    and (not strict or entries[j].album != q.album)]
            targets = {j for j in pool if entries[j].label == q.label}
            if not targets:
                continue
            if len(pool) < CUTOFF:
                raise ValueError("need at least five eligible candidates")
            yield name, i, sorted(pool), targets

    for source in ("main", "alternate"):
        for dest in ("main", "alternate"):
            if not groups[source] or not groups[dest]:
                continue
            name = f"{source}_to_{dest}"
            yield from eligible(name, groups[source], groups[dest])
            if shared:
                yield from eligible(name + "_mixed", groups[source], groups[dest] + shared)
    yield from eligible("other_albums", main + shared, main + shared, strict=True)


def rankings(entries, predict, originals, plan, positions):
    if entries != originals * (1 + positions):
        raise ValueError("unaligned original recordings and excerpts")
    results = defaultdict(lambda: defaultdict(list))
    for name, query, pool, targets in plan:
        series = defaultdict(list)
        for pos in range(positions + 1):
            orders = predict(query + pos * len(originals), pool)
            for profile, ordinary, diverse in checked(orders, pool):
                series[profile, "ordinary"].append(ordinary)
                series[profile, "diverse"].append(diverse)
        for key, orders in series.items():
            results[name][key].append((targets, orders))
    return results


def describe(plan):
    groups = defaultdict(list)
    for name, _, pool, targets in plan:
        groups[name].append((len(pool), len(targets)))
    return {name: {
        "queries": len(sizes),
        "min_candidates": min(n for n, _ in sizes),
        "max_candidates": max(n for n, _ in sizes),
        "random_rates": {k: mean(chance(n, r)[k] for n, r in sizes) for k in ("top1", "hit5")},
    } for name, sizes in groups.items()}


def mixed_lengths(originals, predict):
    """Alternate full recordings and the first excerpt, then swap their roles.
    Each work appears at most once per query. Frequency of short winners
    measures exposure, independently of whether the first hit is relevant.
    """
    n = len(originals)
    main = [i for i, e in enumerate(originals) if e.gallery == "main"]
    if len(main) <= CUTOFF:
        return None
    scores = defaultdict(Counter)
    for side in (0, 1):
        # Number by the shuffled gallery before excluding the query.
        gallery = [i + n * ((j + side) % 2) for j, i in enumerate(main)]
        for i in main:
            pool = [j for j in gallery if j % n != i]
            targets = {j for j in pool if originals[j % n].label == originals[i].label}
            for name, order, _ in checked(predict(i, pool), pool):
                scores[name].update({
                    "trials": 1, "ranked": int(bool(order)),
                    "short_first": int(bool(order) and order[0] >= n),
                    "short_in_five": sum(j >= n for j in order),
                    "eligible": int(bool(targets)), "top1": len(targets.intersection(order[:1])),
                    "hit5": int(bool(targets.intersection(order))),
                })
    return dict(scores)


def evaluate(source, *, seconds=6, starts=(20, 28, 65, 73), executable=None, baseline=None):
    if len(starts) < 2:
        raise ValueError("need at least two start positions")
    positions = offsets(seconds, starts)
    files = local_entries(source, entry_type=Recording)
    originals = [entry for entry, _ in files]
    plan = list(trials(originals))
    if not plan:
        raise ValueError("no queries with a relevant candidate")

    def run(binary):
        def collect(items, predict):
            orders = rankings(items, predict, originals, plan, len(positions))
            return orders, mixed_lengths(originals, predict)
        return with_ranker(inputs(files, seconds, starts), collect, binary)

    old, earlier = run(baseline) if baseline else (None, None)
    current, mixed = run(executable)
    return {
        "works": len({e.work for e in originals}), "albums": len({e.album for e in originals}),
        "recordings": len(files), "seconds": seconds,
        "positions": [{"percent": p, "shift_seconds": s} for p, s in positions],
        "galleries": describe(plan), "results": report(current, old, entries=originals),
        "mixed_lengths": {"current": mixed, "previous": earlier},
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="work/label/gallery/album/wav TSV")
    parser.add_argument("--seconds", type=int, default=6)
    parser.add_argument("--starts", nargs="+", type=int, default=(20, 28, 65, 73))
    parser.add_argument("--baseline", type=Path, help="previous examples/shortlist binary")
    parser.add_argument("--executable", type=Path, help="current examples/shortlist binary")
    args = parser.parse_args()
    scores = evaluate(args.source, seconds=args.seconds, starts=args.starts,
                      executable=args.executable, baseline=args.baseline)
    print(json.dumps(scores, indent=2, allow_nan=False))
