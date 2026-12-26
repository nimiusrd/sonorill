"""Displaced queries can retrieve only full recordings of other works."""

import io
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import wave

from different import Entry
from excerpt_search import evaluate, inputs, overlap, project


class ExcerptSearchTests(unittest.TestCase):
    def test_offsets_keep_stereo_samples_together_and_reject_truncated_pairs(self):
        with TemporaryDirectory() as folder:
            path = Path(folder) / "test.wav"
            with wave.open(str(path), "wb") as output:
                output.setparams((2, 1, 4, 0, "NONE", "not compressed"))
                output.writeframes(bytes(n for k in range(41) for n in (k, 255 - k)))
            files = [("label", path)]
            first, *clips = inputs(files, 2, (20, 60))
            self.assertEqual(first, files[0])
            for (_, clip), start in zip(clips, (8, 12, 24, 28), strict=True):
                with wave.open(io.BytesIO(clip), "rb") as reader:
                    self.assertEqual(reader.getnframes(), 8)
                    self.assertEqual(reader.readframes(1), bytes([start, 255 - start]))
            for positions in ((20, 20), (-1,), (80,), (100,), ()):
                with self.assertRaises(ValueError):
                    list(inputs(files, 2, positions))

    def test_project_filters_excerpts_and_originals_before_truncating(self):
        entries = [Entry(i, i // 2, "one") for i in range(6)]
        rows = [[] for _ in range(12)]
        rows[6] = [7, 0, 9, 8, 10, 11, 1, 5]
        ranks = project(entries, {"sound": rows}, 6)
        self.assertEqual(ranks["sound"][0], [1, 5])
        self.assertEqual(ranks["sound"][1:], [[]] * 5)
        self.assertEqual(overlap(ranks, ranks)["sound"], {
            "queries": 6, "available": 1, "same_first": 1, "retained_in_five": 2,
        })
        other = {"sound": [[5, 1]] + [[]] * 5}
        self.assertEqual(overlap(ranks, other)["sound"]["same_first"], 0)
        self.assertEqual(overlap(ranks, other)["sound"]["retained_in_five"], 2)

    @patch("excerpt_search.local_entries")
    @patch("excerpt_search.analyze")
    def test_each_block_uses_the_same_label_order_and_the_same_baseline(self, analyze, files):
        entries = [Entry(i, i // 2, "one") for i in range(6)]
        files.return_value = [(entry, None) for entry in entries]
        hits = [[i, 6 + i, i ^ 1] for i in range(6)]
        miss = [[] for _ in range(6)]
        old = (entries * 3, [], {"sound": miss * 3})
        new = (entries * 3, [], {"sound": miss + hits + hits})
        analyze.side_effect = [new, old]
        result = evaluate(None, starts=(20,), baseline=Path("v0"))
        row = result["starts"]["20"]
        self.assertEqual(row["anchor"]["top1_changes"]["sound"]["gained"], 6)
        self.assertEqual(row["shifted"]["profiles"]["sound"]["queries"]["top1"], 1)
        self.assertEqual(result["full"]["profiles"]["sound"]["queries"]["top1"], 0)
        self.assertEqual(row["current"]["sound"]["same_first"], 6)
        self.assertEqual(row["previous"]["sound"]["available"], 0)
        analyze.side_effect = [(entries * 2 + entries[::-1], [], {})]
        with self.assertRaisesRegex(ValueError, "unaligned"):
            evaluate(None, starts=(20,))
        files.return_value.append((Entry(0, 0, "another"), None))
        with self.assertRaisesRegex(ValueError, "single gallery"):
            evaluate(None)
