"""Retrieve one other work by the same artist across albums. Requires private WAVs."""

import argparse
from collections import Counter, defaultdict, namedtuple
from functools import cache
import json
from math import comb
from pathlib import Path
from statistics import mean

from albums import Recording
from benchmark import analyze
from different import CUTOFF, chance, local_entries

Trial = namedtuple("Trial", "artist side pool target")
PROFILES = ("default", "sound", "style", "timbre_only", "arrangement", "performance")


def trials(entries, *, combined=False):
    """One song per side per artist. Never include another song on the query album."""
    if len({e.work for e in entries}) != len(entries):
        raise ValueError("expected different works across both sides")
    artists = defaultdict(dict)
    for i, entry in enumerate(entries):
        sides = artists[entry.label]
        if entry.gallery not in ("a", "b") or entry.gallery in sides:
            raise ValueError("expected one song per artist on each side a and b")
        sides[entry.gallery] = i
    if not entries or any(len(sides) != 2 for sides in artists.values()):
        raise ValueError("each artist needs two songs")

    plan = []
    for entry in entries:
        opposite = "b" if entry.gallery == "a" else "a"
        target = artists[entry.label][opposite]
        pool = {j for j, other in enumerate(entries)
                if other.album != entry.album and (combined or other.gallery == opposite)}
        if target not in pool:
            raise ValueError("each artist needs different albums")
        if len(pool) < CUTOFF:
            raise ValueError("need at least five eligible candidates")
        plan.append(Trial(entry.label, entry.gallery, pool, target))
    return plan


def ranks(plan, orders):
    """An unranked target counts as a miss. The chance model uses the entire pool."""
    result = []
    for i, (trial, order) in enumerate(zip(plan, orders, strict=True)):
        if (any(type(j) is not int or j == i or not 0 <= j < len(plan) for j in order)
                or len(set(order)) != len(order)):
            raise ValueError("expected unique, non-self ranking indices")
        filtered = [j for j in order if j in trial.pool]
        result.append(filtered.index(trial.target) + 1 if trial.target in filtered else None)
    return result


def scores(positions):
    return {
        "top1": positions.count(1),
        "hit5": sum(r is not None and r <= CUTOFF for r in positions),
        "mrr": mean(1 / r if r else 0.0 for r in positions),
        "missing": positions.count(None),
    }


def validate_size(total, size):
    if not CUTOFF <= size <= total:
        raise ValueError("sample size must fit every pool and be at least five")


@cache
def expected(total, rank, size):
    """Keep the target and draw size-1 distractors uniformly, without replacement."""
    validate_size(total, size)
    if rank is None:
        return 0.0, 0.0, 0.0
    if not 1 <= rank <= total:
        raise ValueError("rank outside candidate pool")
    # j of the rank-1 higher-scoring distractors survive the draw.
    count = comb(total - 1, size - 1)
    probabilities = [comb(rank - 1, j) * comb(total - rank, size - 1 - j) / count
                     for j in range(min(rank, size))]
    return (probabilities[0], sum(probabilities[:CUTOFF]),
            sum(p / i for i, p in enumerate(probabilities, 1)))


def sampled(plan, positions, size):
    values = [expected(len(t.pool), rank, size) for t, rank in zip(plan, positions, strict=True)]
    return dict(zip(("top1_rate", "hit5_rate", "mrr"), map(mean, zip(*values)), strict=True))


def changes(plan, previous, current, cutoff):
    net = Counter()
    gained = lost = 0
    for t, a, b in zip(plan, previous, current, strict=True):
        change = int(b is not None and b <= cutoff) - int(a is not None and a <= cutoff)
        gained += change > 0
        lost += change < 0
        net[t.artist] += change
    return {"gained": gained, "lost": lost, "artists_up": sum(n > 0 for n in net.values()),
            "artists_down": sum(n < 0 for n in net.values())}


def summarize(plan, current, baseline=None, sizes=(), *, minimum=CUTOFF):
    # Restrict queries only after ranking. Their indices still refer to
    # the full recording list, even for the target-album control.
    indices = [i for i, t in enumerate(plan) if len(t.pool) >= minimum]
    if not indices:
        return None
    selected = [plan[i] for i in indices]

    def positions(orders):
        all_ranks = ranks(plan, orders)
        return [all_ranks[i] for i in indices]

    counts = [len(t.pool) for t in selected]
    random = [chance(n, 1) for n in counts]
    result = {
        "queries": len(selected),
        "queries_by_side": dict(Counter(t.side for t in selected)),
        "artists": len({t.artist for t in selected}),
        "candidates": {"min": min(counts), "max": max(counts)},
        "chance": {"top1_rate": mean(p["top1"] for p in random),
                   "hit5_rate": mean(p["hit5"] for p in random),
                   "mrr": mean(p["map"] for p in random)},
        "profiles": {},
    }
    for profile in PROFILES:
        if profile not in current:
            continue
        new = positions(current[profile])
        report = {"current": scores(new)}
        for side in ("a", "b"):
            group = [r for t, r in zip(selected, new, strict=True) if t.side == side]
            if group:
                report["from_" + side] = scores(group)
        if sizes:
            report["expected"] = {size: sampled(selected, new, size) for size in sizes}
        if baseline is not None and profile in baseline:
            old = positions(baseline[profile])
            report["previous"] = scores(old)
            report["top1"] = changes(selected, old, new, 1)
            report["hit5"] = changes(selected, old, new, CUTOFF)
            if sizes:
                report["expected_previous"] = {size: sampled(selected, old, size) for size in sizes}
        result["profiles"][profile] = report
    if not result["profiles"]:
        raise ValueError("no supported profiles")
    return result


def report(entries, opposite, current, earlier=None, sizes=()):
    """Compare both galleries and a control with the destination album known."""
    combined = trials(entries, combined=True)
    # Restrict *all* candidates to the target release. A shared album
    # sound alone cannot identify which of its artists we want. Require
    # at least one more candidate than the top-five cutoff.
    albums = defaultdict(set)
    for i, entry in enumerate(entries):
        albums[entry.album].add(i)
    control = [t._replace(pool=albums[entries[t.target].album]) for t in combined]
    return {
        "artists": len(entries) // 2,
        "albums": len(albums),
        "opposite": summarize(opposite, current, earlier, sizes),
        "combined": summarize(combined, current, earlier),
        "target_album": summarize(control, current, earlier, minimum=CUTOFF + 1),
    }


def evaluate(source, executable=None, baseline=None, sizes=()):
    items = local_entries(source, entry_type=Recording)
    entries = [e for e, _ in items]
    opposite = trials(entries)
    for size in sizes:
        validate_size(min(len(t.pool) for t in opposite), size)
    _, _, current = analyze(items, executable=executable)
    earlier = analyze(items, executable=baseline)[2] if baseline else None
    return report(entries, opposite, current, earlier, sizes)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="TSV with work, label, gallery (a/b), album and wav")
    parser.add_argument("--executable", type=Path, help="built examples/evaluate")
    parser.add_argument("--baseline", type=Path, help="earlier examples/evaluate")
    parser.add_argument("--candidates", type=int, nargs="+", default=[],
                        help="also compute expected rates for smaller opposite-side galleries")
    args = parser.parse_args()
    print(json.dumps(evaluate(args.source, args.executable, args.baseline, args.candidates),
                     indent=2, allow_nan=False))
