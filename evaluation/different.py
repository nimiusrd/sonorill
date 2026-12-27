"""Retrieve other works sharing an independent label. Only anonymous counts leave this script."""

import argparse
from collections import Counter, defaultdict, namedtuple
import csv
import json
from math import comb, log2
from pathlib import Path
import random
from statistics import mean

from benchmark import HELD_OUT_PLAYERS, analyze, guitarset_source, style
from versions import pcm_digest

Entry = namedtuple("Entry", "work label gallery")
PROFILES = ("default", "arrangement", "performance", "sound", "discovery", "style",
            "segment", "timbre_only")
CUTOFF = 5
DISCOUNTS = [1 / log2(i + 2) for i in range(CUTOFF)]


def local_entries(source, *, entry_type=Entry):
    """One representative per work per candidate pool. Exclude the query work across pools."""
    items, used, audio = [], set(), set()
    with source.open(encoding="utf-8-sig", newline="") as stream:
        rows = csv.reader(stream, delimiter="\t", strict=True)
        columns = [*entry_type._fields, "wav"]
        if next(rows, None) != columns:
            raise ValueError(f"expected {', '.join(columns)} columns")
        for number, row in enumerate(rows, 2):
            if len(row) != len(columns) or not all(v.strip() for v in row):
                raise ValueError(f"missing fields on line {number}")
            entry = entry_type(*(v.strip() for v in row[:-1]))
            if (entry.work, entry.gallery) in used:
                raise ValueError(f"duplicate work in one gallery on line {number}")
            path = source.parent / row[-1].strip()
            digest = pcm_digest(path)
            if digest in audio:
                raise ValueError(f"duplicate PCM on line {number}")
            used.add((entry.work, entry.gallery))
            audio.add(digest)
            items.append((entry, path))
    random.Random(42).shuffle(items)
    return items


def guitar_labels(names):
    """Group the two tempo/key variants of each numbered progression as one work."""
    by_work = defaultdict(set)
    for name in names:
        _, lead, _ = name.split("_")
        by_work[lead.split("-")[0]].add(lead)
    variants = {}
    for leads in by_work.values():
        if len(leads) != 2:
            raise ValueError("expected two variants for each numbered progression")
        for i, lead in enumerate(sorted(leads, key=lambda t: int(t.split("-")[1]))):
            variants[lead] = i
    rows = []
    for name in names:
        player, lead, role = name.split("_")
        rows.append(Entry(lead.split("-")[0], style(lead), (player, role, variants[lead])))
    return rows


def other_player(query, gallery, *, cross_role=False):
    player, role, _ = query.gallery
    return gallery[0] != player and (gallery[1] != role) == cross_role


def metrics(flags, relevant):
    """Missing or unrankable candidates are misses, including in the AP denominator."""
    hits = [i for i, flag in enumerate(flags, 1) if flag]
    early = [i for i in hits if i <= CUTOFF]
    ideal = sum(DISCOUNTS[:relevant])
    return {
        "top1": float(bool(hits) and hits[0] == 1),
        "hit5": float(bool(early)),
        "precision5": len(early) / CUTOFF,
        "ndcg5": sum(DISCOUNTS[i - 1] for i in early) / ideal,
        "map": sum(j / i for j, i in enumerate(hits, 1)) / relevant,
    }


def chance(n, r):
    """Expected metrics for a uniformly shuffled complete ranking, without replacement."""
    p = r / n
    harmonic = sum(1 / i for i in range(1, n + 1))
    return {
        "top1": p,
        "hit5": 1 - comb(n - r, CUTOFF) / comb(n, CUTOFF),
        "precision5": p,
        "ndcg5": p * sum(DISCOUNTS) / sum(DISCOUNTS[:r]),
        "map": (harmonic + (r - 1) * (n - harmonic) / (n - 1)) / n,
    }


def averages(rows):
    return {key: mean(item[key] for item in rows) for key in rows[0]}


def summarize(pairs, reference):
    """Average galleries within queries. Reweight labels to check class imbalance."""
    labels = defaultdict(list)
    margins = defaultdict(list)
    records = []
    for q, rows in pairs.items():
        values = averages(rows)
        records.append(values)
        labels[q.label].append(values)
        margins[q.label].append(values["top1"] - reference[q]["top1"])
    result = {
        "queries": averages(records),
        "macro_labels": averages([averages(v) for v in labels.values()]),
    }
    if len(labels) > 1:
        # Remove queries of one label at a time. The galleries stay fixed.
        total = sum(map(sum, margins.values()))
        omitted = [(total - sum(v)) / (len(records) - len(v)) for v in margins.values()]
        result["omit_one_label_top1_lift"] = [min(omitted), max(omitted)]
    return result


def shuffled_hits(entries, first, repeats):
    """Shuffle complete work labels across fixed rankings, including singleton queries.

    Preserve all recordings of each work together, even when labels vary by gallery.
    Count hits instead of treating repeated rankings as independent trials.
    """
    galleries = list(dict.fromkeys(e.gallery for e in entries))
    works = defaultdict(dict)
    for i, entry in enumerate(entries):
        works[entry.work][entry.gallery] = i
    if any(len(items) != len(galleries) for items in works.values()):
        raise ValueError("label shuffling requires the same works in every gallery")
    positions = [[items[g] for g in galleries] for items in works.values()]
    labels = [entry.label for entry in entries]
    blocks = [[labels[i] for i in group] for group in positions]

    def hits(pairs):
        return sum(labels[i] == labels[j] for i, j in pairs)

    observed = {p: hits(pairs) for p, pairs in first.items()}
    rng = random.Random(42)
    draws = {p: [] for p in first}
    for _ in range(repeats):
        rng.shuffle(blocks)
        for group, values in zip(positions, blocks, strict=True):
            for i, label in zip(group, values, strict=True):
                labels[i] = label
        for profile, pairs in first.items():
            draws[profile].append(hits(pairs))
    return {p: {
        "observed": observed[p],
        "repeats": repeats,
        "at_least_observed": sum(x >= observed[p] for x in values),
        "p95": sorted(values)[(95 * repeats - 1) // 100],
    } for p, values in draws.items()}


def held_out(entries, guitarset):
    """Keep a recording out of both sides of every development comparison."""
    if guitarset:
        return {i for i, e in enumerate(entries) if e.gallery[0] in HELD_OUT_PLAYERS}
    works = sorted({e.work for e in entries})
    random.Random(2026).shuffle(works)
    reserved = set(works[:len(works) // 3])
    return {i for i, e in enumerate(entries) if e.work in reserved}


def hit_change(before, after, metric):
    """Count paired trial changes, then compute the query-weighted lift."""
    gains = losses = 0
    by_label = defaultdict(list)
    for q, new in after.items():
        differences = [b[metric] - a[metric] for a, b in zip(before[q], new, strict=True)]
        gains += differences.count(1)
        losses += differences.count(-1)
        by_label[q.label].append(mean(differences))
    lift = sum(map(sum, by_label.values())) / len(after)
    result = {"gained": gains, "lost": losses, "lift": lift}
    if len(by_label) > 1:
        omit = [(lift * len(after) - sum(v)) / (len(after) - len(v)) for v in by_label.values()]
        result["omit_one_label_lift"] = [min(omit), max(omit)]
    return result


def score(entries, rankings, accept=None, permutations=0, *, previous=None,
          query_ids=None, pool_ids=None):
    """Score only pools with a possible match and report all excluded query counts."""
    if permutations < 0:
        raise ValueError("negative permutation count")
    if permutations and (query_ids is not None or pool_ids is not None):
        raise ValueError("label shuffling requires the complete corpus")
    pools = defaultdict(set)
    for i, entry in enumerate(entries):
        if pool_ids is None or i in pool_ids:
            pools[entry.gallery].add(i)
    for pool in pools.values():
        if len({entries[j].work for j in pool}) != len(pool):
            raise ValueError("a work appears twice in a gallery")
    rows = {p: defaultdict(list) for p in ["random", *rankings]}
    previous = previous or {}
    prior = {p: defaultdict(list) for p in previous}
    first = {p: [] for p in rankings}
    sizes, matches, eligible = [], [], set()
    skipped = 0
    for i, q in enumerate(entries):
        if query_ids is not None and i not in query_ids:
            continue
        for gallery, pool in pools.items():
            if accept is not None and not accept(q, gallery):
                continue
            candidates = {j for j in pool if entries[j].work != q.work}
            n = len(candidates)
            if n < CUTOFF:
                raise ValueError("need at least five other works per gallery")
            r = sum(entries[j].label == q.label for j in candidates)
            if permutations:
                # Singletons can become eligible under a new label assignment.
                for name, order in rankings.items():
                    top = next((j for j in order[i] if j in candidates), None)
                    if top is not None:
                        first[name].append((i, top))
            if r == 0:
                skipped += 1
                continue
            eligible.add(i)
            sizes.append(n)
            matches.append(r)
            rows["random"][q].append(chance(n, r))
            for orders, scores in ((rankings, rows), (previous, prior)):
                for name, order in orders.items():
                    flags = [entries[j].label == q.label for j in order[i] if j in candidates]
                    scores[name][q].append(metrics(flags, r))
    if not sizes:
        raise ValueError("no query has a matching label on a different work")
    reference = {q: averages(items) for q, items in rows["random"].items()}
    gallery_entries = [entries[i] for pool in pools.values() for i in pool]
    result = {
        "recordings": len(gallery_entries), "works": len({q.work for q in gallery_entries}),
        "labels": len({q.label for q in gallery_entries}),
        "queries": len(entries) if query_ids is None else len(query_ids),
        "eligible_queries": len(eligible),
        "eligible_labels": len({entries[i].label for i in eligible}),
        "trials": len(sizes), "no_match_trials": skipped,
        "candidates": [min(sizes), max(sizes)], "relevant": [min(matches), max(matches)],
        "profiles": {name: summarize(data, reference) for name, data in rows.items()},
    }
    if previous:
        result["previous_profiles"] = {p: summarize(v, reference) for p, v in prior.items()}
        for metric in ("top1", "hit5"):
            changes = {
                p: hit_change(prior[p], rows[p], metric) for p in rankings if p in prior
            }
            if "sound" in rankings and "default" in prior:
                changes["sound_vs_default"] = hit_change(prior["default"], rows["sound"], metric)
            result[f"{metric}_changes"] = changes
    if permutations:
        result["shuffled_top1_hits"] = shuffled_hits(entries, first, permutations)
    return result


def tempo_only(reports):
    """Rank by absolute log-tempo difference. Missing BPM cannot match."""
    bpms = [(i, log2(r["bpm"])) for i, r in enumerate(reports) if r["bpm"] is not None]
    order = [[] for _ in reports]
    for i, tempo in bpms:
        order[i] = [j for _, j in sorted((abs(v - tempo), j) for j, v in bpms if j != i)]
    return order


def by_work(entries, rankings, query_gallery):
    """Select the first ranked recording per other work, as in find_similar_by_work.

    One reference recording of every work must belong to query_gallery.
    Artist or other relevance labels must be consistent within a work.
    """
    anchors = [i for i, e in enumerate(entries) if e.gallery == query_gallery]
    works = [entries[i] for i in anchors]
    index = {e.work: i for i, e in enumerate(works)}
    if len(index) != len(works) or any(e.work not in index for e in entries):
        raise ValueError("query gallery must contain exactly one recording of every work")
    if any(works[index[e.work]].label != e.label for e in entries):
        raise ValueError("different labels for recordings of the same work")
    counts = Counter(e.label for e in works)
    grouped, raw = {}, {}
    for name, order in rankings.items():
        rows = []
        totals = dict(eligible_queries=0, query_work_first=0, distinct_other_in_top5=0,
                      top1_hits=0, top5_hits=0)
        for i in anchors:
            q = entries[i]
            ids = [index[entries[j].work] for j in order[i]]
            own = index[q.work]
            rows.append(list(dict.fromkeys(j for j in ids if j != own)))
            if counts[q.label] < 2:
                continue
            first = ids[:CUTOFF]
            hits = [j != own and works[j].label == q.label for j in first]
            totals["eligible_queries"] += 1
            totals["query_work_first"] += int(bool(first) and first[0] == own)
            totals["distinct_other_in_top5"] += len(set(first) - {own})
            totals["top1_hits"] += int(bool(hits) and hits[0])
            totals["top5_hits"] += int(any(hits))
        grouped[name] = rows
        raw[name] = totals
    return works, grouped, raw


def evaluate(source, guitarset=False, *, baseline=None, permutations=0, splits=False,
             query_gallery=None, cross_role=False):
    if cross_role and not guitarset:
        raise ValueError("cross_role requires GuitarSet")
    if guitarset and query_gallery is not None:
        raise ValueError("select a query gallery only for a local manifest")

    def run(executable):
        if not guitarset:
            return analyze(files, executable=executable)
        with guitarset_source(source) as (names, audio, _):
            items = ((entry, audio.read(name + "_mic.wav"))
                     for name, entry in zip(names, guitar_labels(names), strict=True))
            return analyze(items, executable=executable)

    files = None if guitarset else local_entries(source)

    def profiles(reports, order):
        data = {p: order[p] for p in PROFILES if p in order}
        data["tempo_only"] = tempo_only(reports)
        return data

    entries, reports, rankings = run(None)
    current = profiles(reports, rankings)
    previous = None
    if baseline is not None:
        old_entries, old_reports, old_rankings = run(baseline)
        if old_entries != entries:
            raise ValueError("recording order changed during comparison")
        previous = profiles(old_reports, old_rankings)

    pooled = {}
    if query_gallery is not None:
        pooled["source_recordings"] = len(entries)
        if previous is not None:
            _, previous, pooled["previous_ungrouped"] = by_work(entries, previous, query_gallery)
        entries, current, pooled["ungrouped"] = by_work(entries, current, query_gallery)

    def accept(query, gallery):
        return other_player(query, gallery, cross_role=cross_role)

    def measure(queries=None, pool=None, shuffles=0):
        return score(entries, current, accept if guitarset else None, shuffles,
                     previous=previous, query_ids=queries, pool_ids=pool)

    result = measure(shuffles=permutations)
    result.update(pooled)
    if guitarset:
        result["cross_role"] = cross_role
    if baseline is not None:
        result["identical_rankings"] = old_rankings == rankings
    if splits:
        test = held_out(entries, guitarset)
        development = set(range(len(entries))) - test
        result["development"] = measure(development, development)
        result["held_out"] = measure(test, test)
        result["held_out_queries"] = measure(test)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", choices=["local", "guitarset"])
    parser.add_argument("source", type=Path, help="private TSV or a GuitarSet directory")
    parser.add_argument("--baseline", type=Path, help="earlier examples/evaluate binary")
    parser.add_argument("--permutations", type=int, default=0, help="shuffle labels by work")
    parser.add_argument("--splits", action="store_true",
                        help="also restrict queries and galleries by player or work")
    parser.add_argument("--cross-role", action="store_true",
                        help="search GuitarSet solos against accompaniment and vice versa")
    parser.add_argument("--query-gallery",
                        help="query one local gallery against all recordings, keeping one hit per work")
    args = parser.parse_args()
    result = evaluate(args.source, args.corpus == "guitarset",
                      baseline=args.baseline, permutations=args.permutations, splits=args.splits,
                      query_gallery=args.query_gallery, cross_role=args.cross_role)
    print(json.dumps(result, indent=2, allow_nan=False))
