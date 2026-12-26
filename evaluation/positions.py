"""Measure how excerpt position affects retrieval of other works in fixed galleries."""

import argparse
from collections import Counter, defaultdict
from itertools import combinations
import json
from pathlib import Path
from statistics import mean, pstdev
import wave

from benchmark import guitarset_source
from different import CUTOFF, guitar_labels, held_out, local_entries, other_player
from excerpt_search import excerpt, inputs, offsets
from shortlist import checked, trials, with_ranker


def column_counts(rows):
    """Counts, not rates. Every position has the same eligible queries."""
    counts = [sum(position) for position in zip(*rows, strict=True)]
    return {
        "counts": counts, "total": sum(counts), "worst": min(counts),
        "best": max(counts), "sd": pstdev(counts),
    }


def summarize(rows):
    """One row per query, including empty predictions. Slot zero is the full query."""
    if not rows:
        raise ValueError("no eligible queries")
    width = len(rows[0][1]) - 1
    if width < 4 or width % 2 or any(len(series) != width + 1 for _, series in rows):
        raise ValueError("need pairs at two or more start positions")

    first, hits, relevant = [], [], []
    winners = Counter()
    full = {"top1": 0, "hit5": 0, "relevant": 0}
    pairs = {name: {"pairs": 0, "same_first": 0, "shared_in_five": 0,
                    "top1_flips": 0, "hit5_flips": 0}
             for name in ("one_second", "between_starts")}
    for targets, (original, *clips) in rows:
        full["top1"] += bool(targets.intersection(original[:1]))
        full["hit5"] += bool(targets.intersection(original))
        full["relevant"] += len(targets.intersection(original))
        top = [bool(targets.intersection(order[:1])) for order in clips]
        slots = [len(targets.intersection(order)) for order in clips]
        hit = [n > 0 for n in slots]
        first.append(top)
        hits.append(hit)
        relevant.append(slots)
        # Recommending the same recording for unrelated queries can
        # make position-specific rates look artificially stable.
        winners.update(order[0] for order in clips if order)

        for i, j in combinations(range(width), 2):
            a, b = clips[i], clips[j]
            bucket = pairs["one_second" if i // 2 == j // 2 else "between_starts"]
            bucket["pairs"] += 1
            bucket["same_first"] += bool(a and b and a[0] == b[0])
            bucket["shared_in_five"] += len(set(a).intersection(b))
            bucket["top1_flips"] += top[i] != top[j]
            bucket["hit5_flips"] += hit[i] != hit[j]

    return {
        "queries": len(rows), "trials": len(rows) * width, "full": full,
        "top1": column_counts(first), "hit5": column_counts(hits),
        "relevant": column_counts(relevant),
        "distinct_firsts": len(winners),
        "most_frequent_first": max(winners.values(), default=0),
        "always_hit5": sum(map(all, hits)),
        "never_hit5": sum(not any(row) for row in hits),
        **pairs,
    }


def groups(entries, splits, guitarset=False):
    """Split by work or player before ranking. Singleton labels remain candidates."""
    indices = list(range(len(entries)))
    yield "all", indices, set(indices)
    if splits:
        held = held_out(entries, guitarset)
        development = [i for i in indices if i not in held]
        yield "development", development, set(development)
        yield "held_out_queries", indices, held


def rankings(entries, predict, originals, positions, *, splits=False, guitarset=False, cross_role=False):
    """Count each eligible query/gallery pair once at each position.

    A work may have one recording in each gallery. Filtering by work
    before ranking keeps all its versions out of every candidate pool.
    """
    if entries != originals * (1 + positions):
        raise ValueError("unaligned full and excerpt queries")
    n = len(originals)
    result = {}

    def accept(query, gallery):
        return other_player(query, gallery, cross_role=cross_role)

    for group, indices, queries in groups(originals, splits, guitarset):
        data = defaultdict(list)
        subset = [originals[i] for i in indices]
        for local, pool, relevant in trials(subset, accept=accept if guitarset else None):
            query = indices[local]
            if query not in queries:
                continue
            candidates = [indices[i] for i in pool]
            targets = {indices[i] for i in relevant}
            series = defaultdict(list)
            for offset in range(1 + positions):
                ranks = predict(query + offset * n, candidates)
                for name, ordinary, diverse in checked(ranks, candidates):
                    series[name, "ordinary"].append(ordinary)
                    series[name, "diverse"].append(diverse)
            for key, orders in series.items():
                data[key].append((targets, orders))
        if not data:
            raise ValueError(f"no eligible queries in {group}")
        result[group] = data
    return result


def changes(before, after, cutoff):
    """Count paired wins and losses, both per excerpt and per query/gallery."""
    gained = lost = more = fewer = 0
    for (targets, old), (current, new) in zip(before, after, strict=True):
        if current != targets:
            raise ValueError("different relevant works in paired trials")
        delta = 0
        # Exclude the full-recording control at index zero.
        for a, b in zip(old[1:], new[1:], strict=True):
            was = bool(targets.intersection(a[:cutoff]))
            now = bool(targets.intersection(b[:cutoff]))
            gained += now and not was
            lost += was and not now
            delta += now - was
        more += delta > 0
        fewer += delta < 0
    return {"gained": gained, "lost": lost, "more_successes": more, "fewer_successes": fewer}


def label_sensitivity(before, after, entries, cutoff):
    """Compare percentage rates with equal label weights or one label of queries omitted."""
    def rates(positions, denominator=1):
        # Compute spread in counts first. Rounding each position to a rate can
        # make a uniform gain across positions look like a change in spread.
        return {"mean": 100 * mean(positions) / denominator,
                "sd": 100 * pstdev(positions) / denominator,
                "min": 100 * min(positions) / denominator}

    def scores(rows):
        grouped = defaultdict(list)
        for targets, (_, *clips) in rows:
            # Every relevant candidate has the same label as the query.
            label, = {entries[i].label for i in targets}
            grouped[label].append([bool(targets.intersection(order[:cutoff])) for order in clips])

        counts = {label: [sum(col) for col in zip(*block, strict=True)]
                  for label, block in grouped.items()}
        macro = [[count / len(grouped[label]) for count in row] for label, row in counts.items()]
        equal = rates([mean(col) for col in zip(*macro, strict=True)])
        total = [sum(col) for col in zip(*counts.values(), strict=True)]
        omitted = {}
        if len(grouped) > 1:
            for label, removed in counts.items():
                remaining = len(rows) - len(grouped[label])
                omitted[label] = rates([n - x for n, x in zip(total, removed, strict=True)], remaining)
        return len(grouped), equal, omitted

    _, old, previous = scores(before)
    labels, new, current = scores(after)
    result = {"labels": labels, "label_mean_previous": old, "label_mean_current": new}
    if current:
        for metric in ("mean", "sd", "min"):
            changes = [current[k][metric] - previous[k][metric] for k in current]
            result["omit_" + metric] = {
                "min": min(changes), "max": max(changes),
                "improved": sum(x < 0 if metric == "sd" else x > 0 for x in changes),
            }
    return result


def report(current, previous=None, *, entries=None):
    result = {}
    for group, data in current.items():
        result[group] = {}
        for (profile, selection), rows in data.items():
            score = summarize(rows)
            if previous is not None:
                old = previous[group][profile, selection]
                score["previous"] = summarize(old)
                score["changes"] = {"top1": changes(old, rows, 1), "hit5": changes(old, rows, CUTOFF)}
                if entries is not None:
                    score["label_sensitivity"] = {
                        name: label_sensitivity(old, rows, entries, cutoff)
                        for name, cutoff in (("top1", 1), ("hit5", CUTOFF))
                    }
            result[group].setdefault(profile, {})[selection] = score
    return result


def guitar_inputs(names, audio, originals, seconds, positions):
    files = list(zip(originals, (name + "_mic.wav" for name in names), strict=True))
    for entry, name in files:
        yield entry, audio.read(name)
    for percent, shift in positions:
        for entry, name in files:
            with audio.open(name) as stream, wave.open(stream, "rb") as wav:
                yield entry, excerpt(wav, seconds, percent, shift)


def evaluate(source, *, seconds=None, starts=(20, 28, 65, 73), splits=False, executable=None,
             baseline=None, guitarset=False, cross_role=False):
    if len(starts) < 2:
        raise ValueError("need at least two start positions")
    if cross_role and not guitarset:
        raise ValueError("cross-role requires GuitarSet")
    if seconds is None:
        seconds = 2 if guitarset else 6
    positions = offsets(seconds, starts)

    def run(originals, items):
        def collect(entries, predict):
            return rankings(entries, predict, originals, len(positions), splits=splits,
                            guitarset=guitarset, cross_role=cross_role)

        previous = with_ranker(items(), collect, baseline) if baseline else None
        return report(with_ranker(items(), collect, executable), previous, entries=originals)

    if guitarset:
        with guitarset_source(source) as (names, audio, _):
            originals = guitar_labels(names)
            scores = run(originals, lambda: guitar_inputs(names, audio, originals, seconds, positions))
        scores["cross_role"] = cross_role
    else:
        files = local_entries(source)
        originals = [entry for entry, _ in files]
        scores = run(originals, lambda: inputs(files, seconds, starts))
    return {
        "seconds": seconds, "works": len({e.work for e in originals}),
        "positions": [{"percent": p, "shift_seconds": t} for p, t in positions],
        **scores,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="work/label/gallery/wav TSV or GuitarSet directory")
    parser.add_argument("--guitarset", action="store_true", help="search other guitarists playing different works")
    parser.add_argument("--cross-role", action="store_true", help="compare solos and accompaniment")
    parser.add_argument("--seconds", type=int, help="query length (default 6 s, or 2 s for GuitarSet)")
    parser.add_argument("--starts", type=int, nargs="+", default=(20, 28, 65, 73))
    parser.add_argument("--splits", action="store_true", help="also score development and held-out queries")
    parser.add_argument("--executable", type=Path, help="examples/shortlist binary (default cargo run)")
    parser.add_argument("--baseline", type=Path, help="also run a prior examples/shortlist on the same trials")
    args = parser.parse_args()
    result = evaluate(args.source, seconds=args.seconds, starts=args.starts,
                      splits=args.splits, executable=args.executable, baseline=args.baseline,
                      guitarset=args.guitarset, cross_role=args.cross_role)
    print(json.dumps(result, indent=2, allow_nan=False))
