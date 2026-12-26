"""Check exclusion, gallery completeness and the duration control."""

import unittest

from different import Entry
from variants import score
from versions import paired_changes


class VariantsTests(unittest.TestCase):
    def test_repeated_wins_and_losses_can_cancel_for_one_work(self):
        pool = set(range(6))
        cases = [(i // 2, i, 2, pool) for i in range(6)]
        hit, miss, late = [9, 2], [], [9, 0, 1, 3, 4, 5, 2]
        previous = {"default": [hit, late, miss, miss, hit, hit]}
        current = {"arrangement": [late, hit, hit, hit, [1, 2], late]}
        result = paired_changes(cases, previous, current)["arrangement_vs_default"]
        self.assertEqual(result["top1"], {
            "gained": 3, "lost": 3, "works": 3, "works_up": 1, "works_down": 1,
        })
        self.assertEqual(result["hit5"], {
            "gained": 3, "lost": 2, "works": 3, "works_up": 1, "works_down": 1,
        })

    def test_query_gallery_is_never_searched_and_unranked_positives_are_misses(self):
        entries = [Entry(i, g // 2, g) for g in range(3) for i in range(5)]
        reports = [{"frames": 99 if g == 2 else 100, "rate": 10} for g in range(3) for _ in range(5)]
        order = [[i, i + 5, i + 10] for i in range(5)] + [[] for _ in range(10)]
        counts = score(entries, reports, {"default": order})["results"]
        self.assertEqual(counts["all"]["default"]["queries"], 30)
        self.assertEqual(counts["all"]["default"]["top1"], 10)
        self.assertEqual(counts["all"]["duration_only"]["top1"], 6)
        self.assertEqual(counts["same_label"]["default"]["hit5"], 5)
        self.assertEqual(counts["different_label"]["default"]["hit5"], 5)
        self.assertEqual(counts["at_least_1pct"]["default"]["queries"], 20)
        self.assertEqual(counts["under_1pct"]["default"]["queries"], 10)
        with self.assertRaisesRegex(ValueError, "complete"):
            score(entries[:-1], reports[:-1], {})
        with self.assertRaisesRegex(ValueError, "duplicate"):
            score(entries + entries[:1], reports, {})
