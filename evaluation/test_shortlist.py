"""Regression checks for paired comparisons on restricted candidate sets."""

import unittest

from different import Entry
from shortlist import evaluate, score, trials


class ShortlistTests(unittest.TestCase):
    def test_filter_work_and_gallery_before_selection_and_exclude_all_clips(self):
        originals = [Entry(work, work // 2, player) for player in range(3) for work in range(6)]
        query = originals[0]
        rows = list(trials(originals + [query, query], originals=len(originals),
                           accept=lambda q, g: q.gallery != g))
        self.assertEqual(rows, [
            (i, list(range(start, start + 5)), {start})
            for i in (18, 19) for start in (7, 13)
        ])

    def test_skip_no_match_but_count_missing_results_as_misses(self):
        entries = [Entry(i, i if i > 1 else 0, 0) for i in range(6)]
        rows = list(trials(entries))
        self.assertEqual([i for i, _, _ in rows], [0, 1])
        result = score(rows, lambda *_: {name: [[], []] for name in ("default", "style", "sound")})
        self.assertEqual(result["trials"], 2)
        self.assertEqual(result["slots"], 10)
        self.assertEqual(result["profiles"]["default"]["ordinary_hit5"], 0)
        with self.assertRaisesRegex(ValueError, "five other works"):
            list(trials(entries[:5]))
        with self.assertRaisesRegex(ValueError, "no trials"):
            score([], None)

    def test_one_hit_per_query_and_total_relevant_slots_are_distinct(self):
        def predict(query, pool):
            return {
                "sound": [[1, 2, 3, 4, 5], [1, 2, 3, 6, 7]],
                "style": [[1, 2, 3, 6, 7], [1, 2, 3, 4, 5]],
                "default": [[6, 7], [6, 1]],
            }

        result = score([(0, list(range(1, 8)), {6, 7})], predict)
        profiles = result["profiles"]
        self.assertEqual(profiles["sound"]["gained"], 1)
        self.assertEqual(profiles["sound"]["diverse_relevant"], 2)
        self.assertEqual(profiles["sound"]["diverse_hit5"], 1)
        self.assertEqual(profiles["style"]["lost"], 1)
        self.assertEqual(profiles["default"]["top1"], 1)
        self.assertEqual(profiles["default"]["lost"], 0)
        self.assertIs(type(profiles["sound"]["gained"]), int)

    def test_inconsistent_rankings_cannot_improve_the_score(self):
        for before, after in [([1], [2]), ([1], []), ([1, 2], [1, 1]),
                              ([1, 2], [1, 0]), ([1, 2, 3, 4, 5, 6], [1, 2, 3, 4, 5, 6])]:
            with self.subTest(before=before, after=after), self.assertRaises(ValueError):
                score([(0, list(range(1, 7)), {6})], lambda *_: {"default": [before, after]})

    def test_reject_misplaced_options_before_opening_files(self):
        for options in (dict(guitarset=True, seconds=4), dict(guitarset=True, starts=(10,)),
                        dict(cross_role=True), dict(starts=(20,))):
            with self.assertRaises(ValueError):
                evaluate(None, **options)
