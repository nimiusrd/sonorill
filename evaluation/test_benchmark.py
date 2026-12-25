"""Small offline checks for the scoring rules. No downloaded recordings required."""

from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory
import io
import json
import unittest
from unittest.mock import Mock, patch
import wave

from benchmark import (
    beat_matches, compare, consistency, cross_player, development_item, excerpt_pair, held_out_queries,
    guitarset_segments, local_items, retrieval, segment_scores, summary, timed_excerpts,
)


class ScoringTests(unittest.TestCase):
    def test_beats_are_one_to_one_and_include_boundaries(self):
        self.assertEqual(beat_matches([0, 1, 2], [0.07, 0.98, 1, 2.071]), 2)
        self.assertEqual(beat_matches([0, 1], []), 0)
        self.assertEqual(beat_matches([0, 0.1], [0.05]), 1)

    def test_missing_predictions_and_half_tempo(self):
        jams = {
            "file_metadata": {"duration": 1},
            "annotations": [
                {"namespace": "tempo", "data": [{"value": 120}]},
                {"namespace": "key_mode", "data": [{"value": "Db:major"}]},
                {"namespace": "beat_position", "data": [{"time": 0}, {"time": 0.5}]},
                {"namespace": "note_midi", "data": [{"value": 61.1, "duration": 1}]},
            ],
        }
        report = {"frames": 8000, "rate": 8000, "bpm": None, "key": None,
                  "beats": [], "chroma": [0, 1] + [0] * 10}
        empty = compare(report, jams)
        self.assertFalse(empty["strict"] or empty["correct"] or empty["half"])
        self.assertEqual(empty["f1"], 0)
        report.update(bpm=60, key="C# major", beats=[0, 4000])
        row = compare(report, jams)
        self.assertTrue(row["half"] and row["correct"] and not row["strict"])
        self.assertEqual(row["chroma"], 1)
        self.assertEqual(row["f1"], 1)

    def test_clips_shift_beats_and_crop_both_ends_of_sustained_notes(self):
        jams = {
            "file_metadata": {"duration": 3},
            "annotations": [
                {"namespace": "tempo", "data": [{"value": 120}]},
                {"namespace": "key_mode", "data": [{"value": "D:minor"}]},
                {"namespace": "beat_position", "data": [
                    {"time": t} for t in (0.99, 1.0, 1.5, 2.0)
                ]},
                {"namespace": "note_midi", "data": [
                    {"time": 0, "duration": 1.25, "value": 60},
                    {"time": 1.25, "duration": 1, "value": 62},
                    {"time": 2, "duration": 1, "value": 64},
                ]},
            ],
        }
        report = {"frames": 8000, "rate": 8000, "bpm": 120, "key": "D minor",
                  "beats": [0, 4000], "chroma": [0.25, 0, 0.75] + [0] * 9}
        row = compare(report, jams, start_frame=8000)
        self.assertEqual((row["matched"], row["grid"], row["f1"]), (2, 2, 1))
        self.assertEqual(row["chroma"], 1)
        self.assertTrue(row["correct"] and row["strict"])
        for start in (-1, 17_000):
            with self.assertRaises(ValueError):
                compare(report, jams, start_frame=start)
        with self.assertRaises(ValueError):
            compare(report, jams)

    def test_unannotated_silence_is_excluded_only_from_undefined_measures(self):
        jams = {
            "file_metadata": {"duration": 3},
            "annotations": [
                {"namespace": "tempo", "data": [{"value": 120}]},
                {"namespace": "key_mode", "data": [{"value": "D:minor"}]},
                {"namespace": "beat_position", "data": [{"time": 1}]},
                {"namespace": "note_midi", "data": [{"time": 1, "duration": 1, "value": 62}]},
            ],
        }
        report = {"frames": 8000, "rate": 8000, "bpm": None, "key": None,
                  "beats": [], "chroma": [0, 0, 1] + [0] * 9}
        silent = compare(report, jams, start_frame=0)
        self.assertIsNone(summary([silent])["chroma_overlap"])
        scores = summary([silent, compare(report, jams, start_frame=8000)])
        self.assertEqual((scores["n"], scores["strict"], scores["correct"]), (2, 0, 0))
        self.assertEqual((scores["macro_f1_count"], scores["macro_f1"]), (1, 0))
        self.assertEqual((scores["chroma_overlap_count"], scores["chroma_overlap"]), (1, 1))

    def test_rank_metrics_count_empty_queries_and_use_all_relevant_items(self):
        scores = retrieval([[False, True, True], [], [True]], 10, 2)
        self.assertEqual(scores["top1"], 1)
        self.assertEqual(scores["hit5"], 2)
        self.assertAlmostEqual(scores["precision5"], 0.2)
        self.assertAlmostEqual(scores["mrr"], 0.5)
        self.assertAlmostEqual(scores["map"], (0.5 + 2/3 + 1) / 6)
        self.assertAlmostEqual(scores["random_hit5"], 1 - 56/252)

    def test_style_excludes_same_player_and_same_sheet(self):
        labels = [
            ("00", "SS1-68-E", "comp"),
            ("00", "SS2-88-F", "solo"),
            ("01", "SS1-68-E", "solo"),
            ("01", "Rock1-90-C#", "comp"),
            ("01", "SS2-88-F", "comp"),
            ("02", "Rock2-85-F", "solo"),
            ("02", "Rock3-113-A", "comp"),
            ("02", "Jazz3-150-C", "comp"),
        ]
        ranks = [[1, 2, 3, 4]] + [[] for _ in labels[1:]]
        scores = cross_player(labels, ranks, [0])
        self.assertEqual(scores["lead"]["candidates"], 6)
        self.assertEqual(scores["style"]["candidates"], 5)
        self.assertEqual(scores["lead"]["top1"], 1)
        self.assertEqual(scores["style"]["top1"], 0)
        self.assertEqual(scores["style"]["hit5"], 1)

    def test_development_excludes_either_held_out_factor(self):
        labels = [
            ("00", "SS1-68-E", "comp"),
            ("03", "SS2-88-F", "solo"),
            ("04", "SS1-68-E", "solo"),
            ("05", "Rock2-85-F", "comp"),
        ]
        self.assertEqual([development_item("_".join(row)) for row in labels],
                         [True, False, False, False])
        self.assertEqual(held_out_queries(labels), {
            "held_out_players": [2, 3], "held_out_players_and_sheets": [3],
        })

    def test_query_subset_keeps_the_entire_cross_player_gallery(self):
        for players, sheets, expected in [(4, 4, (120, 6, 114, 18)), (6, 6, (300, 10, 290, 50))]:
            labels = [(p, f"{style}{i}-120-C", role) for p in range(players)
                      for style in "ABCDE" for i in range(sheets) for role in range(2)]
            scores = cross_player(labels, [[] for _ in labels], [0, 1])
            lead, style = scores["lead"], scores["style"]
            self.assertEqual((lead["candidates"], lead["relevant"],
                              style["candidates"], style["relevant"]), expected)
            self.assertEqual(lead["queries"], 2)
            self.assertEqual(lead["hit5"], 0)

    def test_nonoverlapping_clips_and_duplicate_exclusion(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            for name, seconds in [("a.wav", 60), ("b.WAV", 60), ("c.wav", 59)]:
                with wave.open(str(root / name), "wb") as out:
                    out.setparams((1, 1, 1, seconds, "NONE", "NONE"))
                    out.writeframes(bytes(range(seconds)))
            counts = Counter()
            first, last, full = list(local_items(root, counts))
            self.assertTrue(full[1].is_file())
            self.assertEqual(counts, {"files": 3, "short": 1, "duplicates": 1})
            for item, start in [(first, 12), (last, 39)]:
                with wave.open(io.BytesIO(item[1])) as clip:
                    self.assertEqual(clip.readframes(60), bytes(range(start, start + 20)))
            counts.clear()
            early, late = list(local_items(root, counts, (6, 10, 55)))
            self.assertEqual([early[0], late[0]], [(1, 0), (1, 1)])
            self.assertEqual(counts, {"files": 3, "short": 1, "duplicates": 1})
            for item, start in [(early, 6), (late, 33)]:
                with wave.open(io.BytesIO(item[1]), "rb") as clip:
                    self.assertEqual(clip.readframes(60), bytes(range(start, start + 6)))

    def test_six_second_excerpts_check_overlap_and_end_of_file(self):
        buf = io.BytesIO()
        with wave.open(buf, "wb") as out:
            out.setparams((1, 1, 10, 144, "NONE", "NONE"))
            out.writeframes(bytes(range(144)))
        buf.seek(0)
        with wave.open(buf, "rb") as w:
            pair = excerpt_pair(w, 6, (10, 55))
            self.assertEqual(timed_excerpts(w, 6, (10, 55)), [(14, pair[0]), (79, pair[1])])
            for starts in [(10, 50), (10, 60), (55, 10), (-1, 55), (10, 100)]:
                with self.assertRaises(ValueError):
                    excerpt_pair(w, 6, starts)
            with self.assertRaises(ValueError):
                excerpt_pair(w, 0, (10, 55))
        for data, start in zip(pair, (14, 79), strict=True):
            with wave.open(io.BytesIO(data), "rb") as clip:
                self.assertEqual(clip.readframes(144), bytes(range(start, start + 60)))

    def test_segment_ranking_excludes_full_tracks_and_earlier_excerpts(self):
        labels = [(i, part) for i in range(6) for part in range(3)]
        order = [[] for _ in labels]
        # Full track, other early excerpt, then five different late excerpts.
        order[0] = [2, 3, 4, 7, 10, 13, 16, 1]
        scores = segment_scores(labels, {"default": order}, [0])
        self.assertEqual(scores["pairs"], 1)
        self.assertEqual(scores["default"]["candidates"], 6)
        self.assertEqual(scores["default"]["hit5"], 0)
        self.assertAlmostEqual(scores["default"]["mrr"], 1 / 6)

    def test_held_out_clip_analysis_uses_both_parts_but_one_query(self):
        names = [f"0{i}_SS1-68-E_comp" for i in range(5)] + ["05_SS2-88-F_solo"]
        audio = io.BytesIO()
        with wave.open(audio, "wb") as w:
            w.setparams((1, 1, 10, 100, "NONE", "NONE"))
            w.writeframes(bytes(range(100)))
        recordings, annotations = Mock(), Mock()
        recordings.read.return_value = audio.getvalue()
        annotations.read.return_value = json.dumps({
            "file_metadata": {"duration": 10},
            "annotations": [
                {"namespace": "tempo", "data": [{"value": 120}]},
                {"namespace": "key_mode", "data": [{"value": "E:major"}]},
                {"namespace": "beat_position", "data": [{"time": 1.1}, {"time": 5.6}]},
            ],
        })

        def predictions(items):
            labels = [label for label, _ in items]
            reports = [{"frames": 20, "rate": 10, "bpm": 120 if i == 5 else None,
                        "key": None, "beats": [1], "chroma": [0] * 12, "metrics": [0] * 8}
                       for i, _, _ in labels]
            return labels, reports, {"default": [[] for _ in labels]}

        with patch("benchmark.analyze", predictions):
            result = guitarset_segments(names, recordings, annotations, False, (2, 10, 55))
        self.assertEqual(result["clip_analysis"]["n"], 12)
        players = result["subsets"]["held_out_players"]
        self.assertEqual(players["clip_analysis"]["n"], 4)
        both = result["subsets"]["held_out_players_and_sheets"]
        self.assertEqual(both["clip_analysis"]["n"], 2)
        self.assertEqual(both["clip_analysis"]["strict"], 2)
        self.assertEqual(both["clip_analysis"]["macro_f1"], 1)
        self.assertEqual((both["pairs"], both["default"]["candidates"]), (1, 6))

    def test_excerpt_consistency_only_compares_pairs_with_both_estimates(self):
        first = {"bpm": 100, "key": "F major", "metrics": [0.0] * 8}
        second = {"bpm": 104, "key": None, "metrics": [0.25] * 8}
        third = {"bpm": None, "key": "D minor", "metrics": [0.75] * 8}
        scores = consistency([(first, second), (first, third)])
        self.assertEqual(scores["bpm"], {"available": 1, "agree": 1})
        self.assertEqual(scores["key"], {"available": 1, "agree": 0})
        self.assertEqual(set(scores["median_absolute_change"].values()), {0.5})
