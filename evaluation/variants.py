"""Look for another recording of the same work in each other complete gallery."""

import argparse
from collections import defaultdict
import json
from pathlib import Path

from benchmark import analyze, retrieval
from different import CUTOFF, local_entries
from versions import duration_group, duration_ranking, paired_changes


def score(entries, reports, rankings, *, previous=None):
    """Hold every distractor to the same variant as the expected target."""
    galleries = defaultdict(dict)
    works = {entry.work for entry in entries}
    for i, e in enumerate(entries):
        if e.work in galleries[e.gallery]:
            raise ValueError("duplicate work in one gallery")
        galleries[e.gallery][e.work] = i
    if len(galleries) < 2 or len(works) < CUTOFF or any(set(g) != works for g in galleries.values()):
        raise ValueError("need complete galleries covering at least five works")
    rankings = {**rankings, "duration_only": duration_ranking(reports)}
    rows = defaultdict(lambda: defaultdict(list))
    cases = []
    for gallery, targets in galleries.items():
        pool = set(targets.values())
        for i, entry in enumerate(entries):
            if entry.gallery == gallery:
                continue
            j = targets[entry.work]
            cases.append((entry.work, i, j, pool))
            duration = duration_group(reports[i], reports[j])
            label = "same_label" if entry.label == entries[j].label else "different_label"
            for name, ranks in rankings.items():
                flags = [k == j for k in ranks[i] if k in pool]
                for group in ("all", duration, label):
                    rows[group][name].append(flags)
    result = {
        "galleries": len(galleries), "works": len(works), "recordings": len(entries),
        "results": {
            group: {k: retrieval(orders, len(works), 1) for k, orders in data.items()}
            for group, data in rows.items()
        },
    }
    if previous is not None:
        result["changes"] = paired_changes(cases, previous, rankings)
    return result


def evaluate(source, *, executable=None, baseline=None):
    files = local_entries(source)
    current = analyze(files, executable=executable)
    if baseline:
        old = analyze(files, executable=baseline)
        if current[0] != old[0]:
            raise ValueError("recording order changed during comparison")
        result = score(*current, previous=old[2])
        result["previous"] = score(*old)
        return result
    return score(*current)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="work/label/gallery/wav TSV")
    parser.add_argument("--executable", type=Path, help="current examples/evaluate binary")
    parser.add_argument("--baseline", type=Path, help="previous examples/evaluate binary")
    args = parser.parse_args()
    print(json.dumps(evaluate(args.source, executable=args.executable, baseline=args.baseline),
                     indent=2, allow_nan=False))
