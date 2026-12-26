"""Offline retrieval of one designated alternate recording per query."""

import argparse
from collections import defaultdict
import csv
import hashlib
import json
from pathlib import Path
import random
from statistics import median
import wave

from benchmark import analyze, consistency, excerpt_pair, retrieval, segment_scores


def pcm_digest(path):
    """Catch identical PCM even if the file name or WAV metadata differs."""
    digest = hashlib.sha256()
    with wave.open(str(path), "rb") as stream:
        unit = stream.getnchannels() * stream.getsampwidth()
        digest.update(str(stream.getparams()[:4]).encode())
        remaining = stream.getnframes() * unit
        while remaining:
            block = stream.readframes(65536)
            if not block:
                raise ValueError("truncated PCM")
            digest.update(block)
            remaining -= len(block)
    return digest.digest()


def recordings(manifest):
    """Read a private TSV. Each numbered row defines a distinct candidate."""
    entries, seen = [], set()
    with manifest.open(encoding="utf-8-sig", newline="") as source:
        rows = csv.reader(source, delimiter="\t", strict=True)
        if next(rows, None) != ["group", "query", "candidate"]:
            raise ValueError("expected group, query and candidate columns")
        for number, row in enumerate(rows, 2):
            if len(row) != 3:
                raise ValueError(f"expected three fields on line {number}")
            group, query, candidate = row
            if not candidate or bool(group) != bool(query):
                raise ValueError(f"missing candidate or incomplete query on line {number}")
            for role, name in (("query", query), ("candidate", candidate)):
                if name:
                    path = manifest.parent / name
                    digest = pcm_digest(path)
                    if digest in seen:
                        raise ValueError(f"duplicate PCM on line {number}")
                    entries.append(((number, group, role), path))
                    seen.add(digest)
    if not any(label[2] == "query" for label, _ in entries):
        raise ValueError("at least one query required")
    if sum(label[2] == "candidate" for label, _ in entries) < 5:
        raise ValueError("at least five candidates required")
    random.Random(42).shuffle(entries)
    return entries


def key_stability(pairs, previous=None):
    """Count both abstentions and changes on the same jointly available pairs."""
    def agreed(pair):
        left, right = pair
        if left["key"] is None or right["key"] is None:
            return None
        return left["key"] == right["key"]

    certain = [agreed(p) for p in pairs if min(r["key_conf"] for r in p) >= 0.5]
    result = {"key_conf_0.5": {"available": len(certain), "agree": sum(certain)}}
    if previous is not None:
        flags = [(agreed(a), agreed(b)) for a, b in zip(previous, pairs, strict=True)]
        common = [(a, b) for a, b in flags if a is not None and b is not None]
        result["key_comparison"] = {
            "baseline_available": sum(a is not None for a, _ in flags),
            "baseline_agree": sum(a is True for a, _ in flags),
            "common": len(common),
            "baseline_common_agree": sum(a for a, _ in common),
            "current_common_agree": sum(b for _, b in common),
            "gained": sum(not a and b for a, b in common),
            "lost": sum(a and not b for a, b in common),
        }
    return result


def score(labels, reports, rankings, baseline=None):
    """Exclude every query from the candidate set, including other songs."""
    groups = defaultdict(list)
    candidates = {}
    for i, (row, group, role) in enumerate(labels):
        if role == "query":
            groups[group].append(i)
        else:
            candidates[row] = i
    gallery = set(candidates.values())

    def subset(queries):
        targets = [candidates[labels[i][0]] for i in queries]
        indices = list(zip(queries, targets, strict=True))
        pairs = [(reports[i], reports[j]) for i, j in indices]
        old = [(baseline[i], baseline[j]) for i, j in indices] if baseline is not None else None
        overlap = [sum(map(min, a["chroma"], b["chroma"])) for a, b in pairs
                   if any(a["chroma"]) and any(b["chroma"])]
        result = {
            "pairs": len(queries), **consistency(pairs), **key_stability(pairs, old),
            "chroma_pairs": len(overlap),
            "median_chroma_overlap": median(overlap) if overlap else None,
        }
        for profile, order in rankings.items():
            rows = [[j == expected for j in order[i] if j in gallery]
                    for i, expected in zip(queries, targets, strict=True)]
            result[profile] = retrieval(rows, len(gallery), 1)
        return result

    return {
        "recordings": len(labels),
        "key_estimates": sum(r["key"] is not None for r in reports),
        "bpm_estimates": sum(r["bpm"] is not None for r in reports),
        "all": subset([i for indices in groups.values() for i in indices]),
        "groups": {name: subset(indices) for name, indices in sorted(groups.items())},
    }


def sections(entries):
    """Use disjoint 20-second windows at 20% and 65% on every eligible recording."""
    seen = set()
    for number, (_, path) in enumerate(entries):
        with wave.open(str(path), "rb") as stream:
            if stream.getnframes() < 60 * stream.getframerate():
                continue
            clips = excerpt_pair(stream, 20, (20, 65))
        identity = tuple(hashlib.sha256(clip).digest() for clip in clips)
        if identity in seen:
            continue
        seen.add(identity)
        for part, clip in enumerate(clips):
            yield (number, part), clip


def section_score(labels, reports, rankings, baseline=None):
    def pair(rows):
        return list(zip(rows[::2], rows[1::2], strict=True))

    pairs = pair(reports)
    if len(pairs) < 5:
        raise ValueError("need at least five distinct 60-second recordings")
    previous = pair(baseline) if baseline is not None else None
    return {
        **consistency(pairs), **key_stability(pairs, previous),
        **segment_scores(labels, rankings),
    }


def evaluate(manifest, *, clips=False, baseline=None):
    entries = recordings(manifest)
    calculate = section_score if clips else score

    def run(executable):
        return analyze(sections(entries) if clips else entries, executable=executable)

    labels, reports, rankings = run(None)
    if baseline is None:
        return calculate(labels, reports, rankings)
    old_labels, old_reports, old_rankings = run(baseline)
    if labels != old_labels:
        raise ValueError("recording order changed during comparison")
    result = calculate(labels, reports, rankings, old_reports)
    result["previous"] = calculate(labels, old_reports, old_rankings)
    result["identical_rankings"] = rankings == old_rankings
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="private TSV with group, query, candidate")
    parser.add_argument("--sections", action="store_true", help="compare disjoint 20-second clips")
    parser.add_argument("--baseline", type=Path, help="path to a previous examples/evaluate binary")
    args = parser.parse_args()
    result = evaluate(args.manifest, clips=args.sections, baseline=args.baseline)
    print(json.dumps(result, indent=2, allow_nan=False))
