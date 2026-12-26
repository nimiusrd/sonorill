"""Synthetic checks for track ID joins and chroma-only scoring."""

import io
import unittest

from fmak import annotations, artist_split, cqt_contrast, distributions, summary


def rows(*features):
    yield ["feature", "chroma_cens"] + ["chroma_cqt"] * 12
    yield ["statistic"] + ["mean"] * 13
    yield ["number", "01"] + [str(i) for i in range(1, 13)]
    yield ["track_id"] + [""] * 13
    for track, value in features:
        yield [str(track), "999"] + [str(value)] * 12


class FeaturesTest(unittest.TestCase):
    def test_artist_split_keeps_all_tracks_by_each_artist_together(self):
        data = io.StringIO(",artist\n,id\ntrack_id,\n1,15\n2,21\n3,15\n")
        self.assertEqual(artist_split(data, [2, 1, 3]), [False, True, True])

    def test_contrast_is_circular_and_does_not_amplify_a_flat_input(self):
        self.assertEqual(cqt_contrast([0.0] * 12), [0.0] * 12)
        self.assertEqual(cqt_contrast([1.001] + [1.0] * 11), [0.0] * 12)
        bins = [2.0] + [0.0] * 11
        expected = [3.0, 0.0] + [1.0] * 9 + [0.0]
        self.assertEqual(cqt_contrast(bins), expected)
        self.assertEqual(cqt_contrast(bins[5:] + bins[:5]), expected[5:] + expected[:5])

    def test_uses_track_ids_and_preserves_label_order(self):
        keys = annotations([
            {"track_id": "2", "key_and_mode": "Bb Major"},
            {"track_id": "1", "key_and_mode": "A minor"},
        ])
        self.assertEqual(keys, {2: "A# major", 1: "A minor"})
        selected = distributions(rows((1, 3), (5, 5), (2, 1)), keys)
        self.assertEqual(selected, [[1.0] * 12, [3.0] * 12])

    def test_no_silent_drops_or_ambiguous_joins(self):
        single = {"track_id": "7", "key_and_mode": "D minor"}
        with self.assertRaises(ValueError):
            annotations([single, single])
        for data in (rows((7, 1), (7, 2)), rows((7, -1)), rows((7, "nan")), rows((8, 1))):
            with self.assertRaises(ValueError):
                distributions(data, {7: "D minor"})

    def test_wrong_mode_and_abstention_both_count_as_misses(self):
        results = summary(["E major"] * 3, [("E minor", 0.7), (None, 0), ("E major", 0.5)])
        self.assertEqual(results, {
            "n": 3, "estimated": 2, "exact": 1, "tonic": 2,
            "confident": 2, "confident_exact": 1,
        })
        with self.assertRaises(ValueError):
            summary(["G major"], [])
