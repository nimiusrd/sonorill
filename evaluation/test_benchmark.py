"""Small offline checks for the scoring rules. No downloaded recordings required."""

from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory
import io
import unittest
import wave

from benchmark import beat_matches, compare, cross_player, local_items, retrieval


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
        ]
        ranks = [[1, 2, 3, 4], [], [], [], []]
        scores = cross_player(labels, ranks)
        self.assertEqual(scores["lead"]["top1"], 1)
        self.assertEqual(scores["style"]["top1"], 0)
        self.assertEqual(scores["style"]["hit5"], 1)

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
