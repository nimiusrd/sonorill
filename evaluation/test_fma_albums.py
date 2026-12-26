"""Cross-album sampling and paired scoring use no audio or external data."""

import unittest
from unittest.mock import patch

from fma_albums import (
    Track, changes, compare, evaluate_split, features, metadata, pairs,
    summarize, training_scale, trials,
)


def track(n, side):
    i = 2 * n + side
    return Track(i, n, i, str(i), f"album{i}", str(n), "test")


class AlbumFeaturesTests(unittest.TestCase):
    def test_metadata_excludes_ambiguous_artists_and_normalizes_names(self):
        header = [
            ["", "artist", "album", "track", "album", "artist", "set", "track"],
            ["", "id", "id", "title", "title", "name", "split", "duration"],
            ["track_id"],
        ]
        def row(number, credit, artist, duration="31", split="test"):
            return [str(number), str(artist), "5", "Ｔitle (live)", "The-Album",
                    credit, split, duration]
        data = [row(1, "One", 10), row(2, "Two", 11), row(3, "two", 12),
                row(4, "Unknown", 13), row(5, "Alias", 14), row(6, "Original", 14),
                row(7, "Short", 15, "29")]
        result = metadata(iter(header + data))
        self.assertEqual(result, {1: Track(1, 10, 5, "title", "thealbum", "one", "test")})
        with self.assertRaisesRegex(ValueError, "split"):
            metadata(iter(header + data + [row(8, "One", 10, split="validation")]))

    def test_only_unique_finite_nonconstant_statistics_are_kept(self):
        header = [[""] + ["mfcc"] * 40, [""] + ["mean"] * 20 + ["std"] * 20,
                  [""] + [f"{i:02}" for i in range(1, 21)] * 2, ["track_id"]]
        def row(n, first, last):
            return [str(n), str(n), str(first), *(["2"] * 18), "0", *(["3"] * 18), str(last)]
        data = [row(1, -2, 3), row(2, 1, 4), row(3, 1, 4), row(4, "nan", 6),
                row(5, 8, 0), row(6, 1, -1)]
        self.assertEqual(features(iter(header + data), set(range(1, 7))),
                         {1: (-2,) + (2,) * 18 + (3,) * 19})

    def test_pairing_avoids_duplicate_titles_and_album_names(self):
        first = track(1, 0)
        items = [first, Track(99, 1, 2, "new", "new", "1", "test"),
                 Track(98, 2, 98, "x", "a", "2", "test"),
                 Track(97, 2, 97, "x", "b", "2", "test"),
                 Track(96, 3, 96, "y", "c", "3", "test"),
                 Track(95, 3, 95, "z", "c", "3", "test")]
        self.assertEqual(pairs(items, "test"), [])
        items.append(track(1, 1))
        self.assertEqual(len(pairs(items, "test")), 1)
        self.assertEqual(pairs(items, "validation"), [])

    def test_both_directions_apply_exclusions_to_distractors_before_sampling(self):
        selected = [(track(i, 0), track(i, 1)) for i in range(1, 10)]
        first, second = selected[0]
        selected[1] = (track(2, 0), Track(5, 2, first.album, "5", "5", "2", "test"))
        rows = list(trials(selected, 7))
        self.assertEqual(rows, list(trials(selected, 7)))
        self.assertEqual(len(rows), 18)
        self.assertEqual(rows[0][:2], (first, second))
        self.assertEqual(rows[1][:2], (second, first))
        for query, target, pool in rows:
            self.assertIn(target, pool)
            self.assertEqual(len({t.artist for t in pool}), 7)
            self.assertNotIn(query.album, [t.album for t in pool])
            self.assertNotIn(query.title, [t.title for t in pool])
        with self.assertRaisesRegex(ValueError, "insufficient"):
            list(trials(selected, 9))
        with self.assertRaisesRegex(ValueError, "one pair"):
            list(trials(selected * 2, 5))

    def test_paired_gains_do_not_count_directions_as_independent_artists(self):
        a = [1, 2, 3, 4, 1, 1]
        b = [2, 1, 1, 1, 2, 6]
        self.assertEqual(changes(a, b, 1), {
            "gained": 3, "lost": 3, "artists_up": 1, "artists_down": 1,
        })
        result = summarize({"euclidean": a, "sonorill": b}, 10)
        self.assertEqual(result["artists"], 3)
        self.assertEqual(result["scores"]["sonorill"]["hit5"], 5)
        with self.assertRaisesRegex(ValueError, "both"):
            summarize({"sonorill": [1]}, 5)
        for invalid in [[2], [0, 1], [1, 6]]:
            with self.assertRaisesRegex(ValueError, "invalid ranks"):
                summarize({"sonorill": [1, 5], "euclidean": invalid}, 5)

    @patch("fma_albums.compare")
    def test_track_draws_keep_the_first_result_and_do_not_multiply_artists(self, compare_mock):
        tracks = [track(i, side) for i in range(7) for side in (0, 1)]
        with self.assertRaisesRegex(ValueError, "one draw"):
            evaluate_split(tracks, {}, "test", 5, (), draws=0)
        def score(n):
            return summarize({"sonorill": [1] * n + [3] * (14 - n)}, 5)
        compare_mock.side_effect = [score(2), score(2), score(6), score(9)]
        self.assertEqual(evaluate_split(tracks, {}, "test", 5, ()), score(2))
        result = evaluate_split(tracks, {}, "test", 5, (), draws=3)
        details = result.pop("sensitivity")
        self.assertEqual(result, score(2))
        self.assertEqual(details["draws"], 3)
        self.assertEqual(details["distinct_pairs"], 7)
        self.assertEqual(details["scores"]["sonorill"]["top1"], [2, 6, 9])
        self.assertEqual(details["scores"]["sonorill"]["hit5"], [14] * 3)
        for call, seed in zip(compare_mock.call_args_list, (42, 42, 43, 44), strict=True):
            self.assertEqual(call.args[0], pairs(tracks, "test", seed))

    @patch("fma_albums.predict")
    def test_reference_distances_use_only_training_scales_and_the_same_test_pairs(self, predict):
        train = [Track(i, 1, i, str(i), str(i), "x", "training") for i in range(2)]
        a, b = track(2, 0), track(2, 1)
        vectors = {0: (0, 1), 1: (4, 1), 4: (200, 30), 5: (100, 10)}
        scales = training_scale([*train, a, b], vectors)
        self.assertEqual(scales, (2, 1))
        with self.assertRaisesRegex(ValueError, "training"):
            training_scale([a, b], vectors)
        selected = [(a, b)]
        predict.side_effect = [{"euclidean": [4, 2], "sonorill": [2, 1]},
                               {"euclidean": [1, 1], "sonorill": [5, 5]}]
        result = compare(selected, vectors, 5, scales)["scores"]
        self.assertEqual(predict.call_args.args, (selected, {4: (100, 30), 5: (50, 10)}, 5, None))
        self.assertEqual(result["euclidean"]["top1"], 0)
        self.assertEqual(result["standardized_euclidean"]["top1"], 2)
        self.assertEqual(result["sonorill"]["top1"], 1)
