"""Check strict album and artist boundaries and ranking statistics."""

from itertools import combinations, product
import math
from pathlib import Path
from statistics import mean
import unittest
from unittest.mock import patch

from album_pairs import (
    changes, evaluate, expected, paired_bootstrap, ranks, report, scores, summarize, trials,
)
from albums import Recording


def songs(n=7):
    return [Recording(f"{i}{side}", i, side, f"{i}{side}")
            for i in range(n) for side in ("a", "b")]


class AlbumPairTests(unittest.TestCase):
    def test_exclude_whole_query_album_in_both_pools_and_directions(self):
        entries = songs()
        entries[3] = entries[3]._replace(album=entries[0].album)
        entries[4] = entries[4]._replace(album=entries[0].album)
        opposite = trials(entries)
        together = trials(entries, combined=True)
        self.assertEqual(opposite[0].pool, {1, 5, 7, 9, 11, 13})
        self.assertEqual(together[0].pool, set(range(14)) - {0, 3, 4})
        for plan in (opposite, together):
            for i, trial in enumerate(plan):
                self.assertEqual(plan[trial.target].target, i)
                self.assertNotIn(i, trial.pool)
                for j in trial.pool:
                    self.assertNotEqual(entries[i].album, entries[j].album)
                    self.assertEqual(trial.target == j, entries[i].label == entries[j].label)
        orders = [[3, 4, 2, 1]] + [[] for _ in entries[1:]]
        self.assertEqual(ranks(opposite, orders)[0], 1)
        self.assertEqual(ranks(together, orders)[0], 2)

    def test_reject_leaks_missing_targets_and_small_pools(self):
        for change, message in [
            (dict(work="0a"), "works"), (dict(album="0a"), "different albums"),
            (dict(gallery="a"), "per artist"), (dict(gallery="other"), "per artist"),
            (dict(label=10), "two songs"),
        ]:
            entries = songs()
            entries[1] = entries[1]._replace(**change)
            with self.assertRaisesRegex(ValueError, message):
                trials(entries)
        for entries in ([], songs(4), songs()[:-1]):
            with self.assertRaises(ValueError):
                trials(entries)

    def test_known_destination_requires_competing_artists_on_that_release(self):
        entries = songs(12)
        for i in range(1, 13, 2):
            entries[i] = entries[i]._replace(album="compilation")
        # Five tracks on a second release would give a guaranteed hit.
        for i in range(12, 22, 2):
            entries[i] = entries[i]._replace(album="other")
        plan = trials(entries)
        # An outsider outranks each target, and the last target comes
        # behind all five other tracks on the compilation.
        order = [[23, t.target] if i < 12 else [] for i, t in enumerate(plan)]
        order[10] = [23, 1, 3, 5, 7, 9, 11]
        old = [[t.target] for t in plan]
        result = report(entries, plan, {"sound": order}, {"sound": old})
        control = result["target_album"]
        self.assertEqual(control["queries"], 6)
        self.assertEqual(control["queries_by_side"], {"a": 6})
        self.assertEqual(control["artists"], 6)
        self.assertEqual(control["candidates"], {"min": 6, "max": 6})
        self.assertAlmostEqual(control["chance"]["hit5_rate"], 5 / 6)
        profile = control["profiles"]["sound"]
        self.assertEqual(profile["from_a"], profile["current"])
        self.assertNotIn("from_b", profile)
        self.assertEqual(profile["current"]["top1"], 5)
        self.assertEqual(profile["current"]["hit5"], 5)
        self.assertEqual(profile["previous"]["top1"], 6)
        self.assertEqual(profile["hit5"]["artists_down"], 1)
        self.assertEqual(result["combined"]["profiles"]["sound"]["current"]["top1"], 0)

    def test_missing_targets_count_as_misses_and_invalid_rankings_fail(self):
        plan = trials(songs())
        empty = [[] for _ in plan]
        for order in ([1, 1], [0], [-1], [14], [True], [2.5]):
            with self.assertRaisesRegex(ValueError, "indices"):
                ranks(plan, [order, *empty[1:]])
        with self.assertRaises(ValueError):
            ranks(plan, empty[:-1])
        result = scores(ranks(plan, [[3, 1], *empty[1:]]))
        self.assertEqual(result, dict(top1=0, hit5=1, mrr=0.5 / len(plan), missing=13))
        self.assertEqual(expected(7, None, 5), (0, 0, 0))

    @patch("album_pairs.local_entries")
    @patch("album_pairs.analyze")
    def test_query_subset_preserves_distractors_and_checks_only_selected_sizes(self, analyze, local):
        entries = songs()
        entries[3] = entries[3]._replace(album=entries[0].album)
        local.return_value = [(entry, Path("audio.wav")) for entry in entries]
        for choice in (set(), {0, 10}):
            with self.assertRaisesRegex(ValueError, "artist labels"):
                evaluate(Path("input"), artists=choice)
        with self.assertRaisesRegex(ValueError, "sample size"):
            evaluate(Path("input"), artists={0}, sizes=[7])
        analyze.assert_not_called()
        orders = [[] for _ in entries]
        orders[12], orders[13] = [1, 13], [2, 12]
        analyze.return_value = (entries, [], {"sound": orders})
        result = evaluate(Path("input"), artists={6}, sizes=[7])
        self.assertEqual(result["artists"], 7)
        for name, count in (("opposite", 7), ("combined", 13)):
            part = result[name]
            self.assertEqual((part["artists"], part["queries"]), (1, 2))
            self.assertEqual(part["candidates"], {"min": count, "max": count})
            self.assertEqual(part["profiles"]["sound"]["current"]["mrr"], 0.5)
        self.assertIsNone(result["target_album"])

    def test_exact_expectation_matches_all_subsets_including_the_full_pool(self):
        for n, size in [(7, 5), (8, 6), (9, 9)]:
            for rank in range(1, n + 1):
                observed = [1 + sum(j < rank for j in subset)
                            for subset in combinations([j for j in range(1, n + 1) if j != rank],
                                                       size - 1)]
                values = expected(n, rank, size)
                self.assertAlmostEqual(values[0], observed.count(1) / len(observed))
                self.assertAlmostEqual(values[1], mean(j <= 5 for j in observed))
                self.assertAlmostEqual(values[2], mean(1 / j for j in observed))
        for size in (4, 10):
            with self.assertRaises(ValueError):
                expected(9, 1, size)
        for rank in (0, 10):
            with self.assertRaises(ValueError):
                expected(9, rank, 5)

    def test_average_sides_matches_every_assignment_with_shared_albums(self):
        entries = songs(8)
        entries[3] = entries[3]._replace(album=entries[0].album)
        entries[9] = entries[9]._replace(album=entries[1].album)
        orders = [[] for _ in entries]
        # Exercise pairs with both, one or neither song ahead of the
        # target, including a higher-ranked song on the query album.
        orders[0] = [3, 4, 5, 6, 8, 10, 12, 14, 1]
        orders[1] = [9, 3, 6, 0, 4]
        previous = [[] for _ in entries]
        previous[0] = [1]
        result = report(entries, trials(entries), {"sound": orders},
                        {"sound": previous}, artists={0})
        actual = result["opposite"]["profiles"]["sound"]["average_sides"]
        self.assertEqual(actual["previous"], dict(top1_rate=0.5, hit5_rate=0.5, mrr=0.5))
        # Fix the query pair. Swapping all sides leaves both searches unchanged.
        positions = []
        for assignment in product((0, 1), repeat=7):
            swapped = [e._replace(gallery="a" if e.gallery == "b" else "b")
                       if e.label and assignment[e.label - 1] else e for e in entries]
            positions.extend(ranks(trials(swapped), orders)[:2])
        expected_scores = scores(positions)
        for key in ("top1", "hit5"):
            self.assertAlmostEqual(actual["current"][key + "_rate"],
                                   expected_scores[key] / len(positions))
        self.assertAlmostEqual(actual["current"]["mrr"], expected_scores["mrr"])

    def test_credit_paired_gains_separately_from_direction_changes(self):
        plan = trials(songs())
        old = [1, 7, None, None, 1, 1] + [None] * 8
        new = [6, 1, 3, 1, None, 7] + [None] * 8
        self.assertEqual(changes(plan, old, new, 5),
                         dict(gained=3, lost=3, artists_up=1, artists_down=1))
        full = [[t.target] for t in plan]
        result = summarize(plan, {"sound": full}, {"sound": [[] for _ in plan]}, [5])
        self.assertEqual(result["queries"], 14)
        self.assertAlmostEqual(result["chance"]["top1_rate"], 1 / 7)
        self.assertAlmostEqual(result["chance"]["mrr"], math.fsum(1 / j for j in range(1, 8)) / 7)
        report = result["profiles"]["sound"]
        self.assertEqual(report["hit5"]["artists_up"], 7)
        self.assertEqual(report["from_a"]["top1"], 7)
        self.assertEqual(report["expected"][5]["mrr"], 1.0)
        self.assertEqual(report["expected_previous"][5]["hit5_rate"], 0.0)

    def test_bootstrap_keeps_sides_together_even_after_shuffling(self):
        plan = trials(songs())
        plan = plan[::2] + plan[1::2]
        old = [1] * 7 + [None] * 7
        for previous, current, estimates in [
            (old, old[::-1], (0.0, 0.0, 0.0)),
            ([None] * 14, [1] * 7 + [2] * 7, (0.5, 1.0, 0.75)),
        ]:
            result = paired_bootstrap(plan, previous, current, 100)
            for metric, value in zip(("top1_rate", "hit5_rate", "mrr"), estimates, strict=True):
                self.assertEqual(result[metric], dict(difference=value, lower=value, upper=value))
        with self.assertRaisesRegex(ValueError, "both queries"):
            paired_bootstrap(plan[:-1], old[:-1], old[:-1], 100)
        for base, draws in ((None, 50), (Path("old"), 1), (Path("old"), -1)):
            with self.assertRaisesRegex(ValueError, "baseline"):
                evaluate(Path("unused"), baseline=base, draws=draws)

    @patch("album_pairs.local_entries")
    @patch("album_pairs.analyze")
    def test_identical_inputs_for_both_versions_and_no_labels_in_results(self, analyze, local):
        entries = songs()
        items = [(entry, Path("private.wav")) for entry in entries]
        local.return_value = items
        full = [[t.target] for t in trials(entries)]
        analyze.side_effect = [(entries, [], {"default": full, "style": full}),
                               (entries, [], {"default": full})]
        with self.assertRaises(ValueError):
            evaluate(Path("input"), sizes=[8])
        analyze.assert_not_called()
        result = evaluate(Path("input"), Path("now"), Path("old"), [5], draws=100)
        self.assertEqual(analyze.call_count, 2)
        self.assertTrue(all(call.args == (items,) for call in analyze.call_args_list))
        self.assertNotIn("private", str(result))
        self.assertEqual(result["combined"]["candidates"], {"min": 13, "max": 13})
        self.assertIsNone(result["target_album"])
        self.assertEqual(result["opposite"]["profiles"]["default"]["bootstrap"]["draws"], 100)
        self.assertNotIn("bootstrap", result["combined"]["profiles"]["default"])
        self.assertNotIn("previous", result["opposite"]["profiles"]["style"])
        self.assertNotIn("previous", result["opposite"]["profiles"]["style"]["average_sides"])
        self.assertNotIn("average_sides", result["combined"]["profiles"]["default"])


if __name__ == "__main__":
    unittest.main()
