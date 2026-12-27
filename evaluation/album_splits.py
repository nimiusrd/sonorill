"""Exact retrieval scores over album assignments with equal label counts per side."""

from collections import Counter, defaultdict
from math import prod

from different import CUTOFF, DISCOUNTS


def selections(sizes, quota, earlier, exclude=()):
    """Count ways to choose exactly quota tracks, indexed by how many rank earlier."""
    states = {(0, 0): 1}
    for album, size in sizes.items():
        if album in exclude:
            continue
        following = states.copy()
        for (total, ahead), ways in states.items():
            if total + size <= quota:
                pair = (total + size, ahead + earlier[album])
                following[pair] = following.get(pair, 0) + ways
        states = following
    return {ahead: n for (total, ahead), n in states.items() if total == quota}


def combine(left, right):
    """Labels own disjoint albums, so their counts of higher-ranked tracks add."""
    counts = Counter()
    for i, a in left.items():
        for j, b in right.items():
            counts[i + j] += a * b
    return counts


class AlbumSplits:
    def __init__(self, entries):
        self.entries = entries
        self.sizes = defaultdict(Counter)
        labels = {}
        balance = Counter()
        for e in entries:
            if labels.setdefault(e.album, e.label) != e.label:
                raise ValueError("balanced splits require one label per album")
            self.sizes[e.label][e.album] += 1
            balance[e.label] += 1 if e.gallery == "a" else -1
        if any(balance.values()):
            raise ValueError("balanced splits require equal label counts on each side")
        self.quota = {label: sum(sizes.values()) // 2 for label, sizes in self.sizes.items()}
        # Swapping A and B gives the same pools because both directions are scored.
        self.partitions = prod(
            selections(sizes, self.quota[label], Counter())[0]
            for label, sizes in self.sizes.items()
        ) // 2

    def expected(self, query, ranking):
        """Average each hit's contribution with the query's album outside the pool."""
        required = self.quota[query.label]
        ideal = sum(DISCOUNTS[:required])
        sizes = self.sizes[query.label]
        earlier = Counter()
        row = dict.fromkeys(("top1", "hit5", "precision5", "ndcg5", "map"), 0.0)
        for index in ranking:
            target = self.entries[index]
            if target.album == query.album:
                continue
            if target.label == query.label:
                # Force the hit's entire album into the pool, including other
                # tracks from that album that have already appeared in the ranking.
                positives = selections(sizes, required - sizes[target.album], earlier,
                                       (query.album, target.album))
                negatives = {0: 1}
                for label, other in self.sizes.items():
                    if label != query.label:
                        counts = selections(other, self.quota[label], earlier)
                        negatives = combine(negatives, counts)
                for before, count in positives.items():
                    hits = 1 + before + earlier[target.album]
                    for misses, ways in negatives.items():
                        rank = hits + misses
                        probability = (count * ways) / self.partitions
                        row["map"] += probability * hits / rank / required
                        if rank <= CUTOFF:
                            row["precision5"] += probability / CUTOFF
                            row["ndcg5"] += probability * DISCOUNTS[rank - 1] / ideal
                            if hits == 1:
                                row["hit5"] += probability
                            if rank == 1:
                                row["top1"] += probability
            earlier[target.album] += 1
        return row
