"""Small anonymous fixtures for paired recording evaluation."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import wave

from versions import both_directions, evaluate, key_stability, recordings, score, section_score, sections


def wav(path, value):
    with wave.open(str(path), "wb") as stream:
        stream.setparams((1, 2, 8_000, 16, "NONE", "not compressed"))
        stream.writeframes(value.to_bytes(2, "little") * 16)


class VersionsTest(unittest.TestCase):
    def test_missing_queries_and_identical_pcm_are_rejected(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            manifest = folder / "samples.tsv"
            for i in range(6):
                wav(folder / f"{i}.wav", i)
            header = "group\tquery\tcandidate\n"
            extras = "".join(f"\t\t{i}.wav\n" for i in range(2, 6))
            manifest.write_text(header + "vocals\t0.wav\t1.wav\n" + extras)
            pairs = recordings(manifest)
            self.assertEqual(len(pairs), 6)
            self.assertEqual(pairs, recordings(manifest))
            self.assertIn(((2, "vocals", "query"), folder / "0.wav"), pairs)
            self.assertIn(((2, "vocals", "candidate"), folder / "1.wav"), pairs)
            wav(folder / "0.wav", 1)
            with self.assertRaisesRegex(ValueError, "duplicate PCM"):
                recordings(manifest)
            for row in ["\t\t1.wav\n", "vocals\t\t1.wav\n", "\t0.wav\t1.wav\n",
                        "vocals\t0.wav\t\n", "1.wav\n"]:
                manifest.write_text(header + row + extras)
                with self.assertRaises(ValueError):
                    recordings(manifest)

    def test_other_queries_are_removed_and_unrankable_targets_still_count(self):
        labels = [(4, "a", "query"), (3, "b", "query"), (3, "b", "candidate"),
                  (4, "a", "candidate")] + [(i, "", "candidate") for i in range(5, 9)]
        reports = [
            {"bpm": 120, "key": "D minor", "key_conf": 0.6, "metrics": [0] * 8,
             "chroma": [1] + [0] * 11}
            for _ in labels
        ]
        reports[2].update(key=None, key_conf=0.0, chroma=[0] * 12)
        order = [[1, 4, 3, 5, 6, 7], [0, 3, 4, 5, 6, 7]] + [[]] * 6
        result = score(labels, reports, {"default": order})
        all_pairs = result["all"]
        self.assertEqual(result["recordings"], 8)
        self.assertEqual(all_pairs["default"]["candidates"], 6)
        self.assertEqual(all_pairs["default"]["top1"], 0)
        self.assertEqual(all_pairs["default"]["hit5"], 1)
        self.assertEqual(all_pairs["default"]["mrr"], 0.25)
        self.assertEqual(all_pairs["key"], {"available": 1, "agree": 1})
        self.assertEqual(all_pairs["median_chroma_overlap"], 1)
        self.assertEqual(result["groups"]["a"]["default"]["mrr"], 0.5)
        self.assertEqual(result["groups"]["b"]["default"]["hit5"], 0)
        self.assertIsNone(result["groups"]["b"]["median_chroma_overlap"])

    def test_coverage_and_same_pairs_are_counted_separately(self):
        c = {"key": "C major", "key_conf": 0.5}
        a = {"key": "A minor", "key_conf": 0.3}
        miss = {"key": None, "key_conf": 0.0}
        current = [(c, c), (a, c), (c, miss), (c, a), (a, a)]
        previous = [(c, a), (a, a), (c, c), (c, miss), (a, a)]
        result = key_stability(current, previous)
        self.assertEqual(result["key_conf_0.5"], {"agree": 1, "available": 1})
        self.assertEqual(result["key_comparison"], {
            "baseline_available": 4, "baseline_agree": 3, "common": 3,
            "baseline_common_agree": 2, "current_common_agree": 2, "gained": 1, "lost": 1,
        })
        with self.assertRaises(ValueError):
            key_stability(current, previous[:-1])

    def test_swapping_pairs_keeps_unpaired_records_and_the_gallery_size(self):
        labels = [(i, "pair", role) for i in (0, 1) for role in ("query", "candidate")]
        labels.extend((i, "", "candidate") for i in (2, 3, 4))
        reports = [
            {"rate": 10, "frames": 100, "key": None, "bpm": None, "key_conf": 0.0,
             "metrics": [0] * 8, "chroma": [0] * 12} for _ in labels
        ]
        reports[1].update(rate=20, frames=198)
        reports[3].update(rate=20, frames=199)
        order = [[1], [3, 4, 0], [3], [0, 2], [], [], []]
        result = both_directions(labels, reports, {"default": order},
                                 previous_rankings={"default": [[] for _ in labels]})
        self.assertEqual(result["forward"]["all"]["default"]["top1"], 2)
        self.assertEqual(result["forward"]["changes"]["default"]["top1"]["gained"], 2)
        back = result["reverse"]
        self.assertEqual(back["changes"]["default"]["top1"]["gained"], 0)
        self.assertEqual(back["changes"]["default"]["hit5"]["gained"], 2)
        self.assertEqual(back["all"]["default"]["candidates"], 5)
        self.assertEqual(back["all"]["default"]["top1"], 0)
        self.assertEqual(back["all"]["default"]["mrr"], 0.5)
        for bucket in ("under_1pct", "at_least_1pct"):
            self.assertEqual(back["by_duration"]["pair"][bucket]["pairs"], 1)
        with self.assertRaisesRegex(ValueError, "whole"):
            evaluate(None, clips=True, both=True)

    def test_too_few_eligible_clips_cannot_fill_a_top_five(self):
        with self.assertRaisesRegex(ValueError, "five distinct"):
            section_score([], [], {})

    def test_sections_exclude_short_audio_and_duplicate_pairs(self):
        with TemporaryDirectory() as tmp:
            short, track = Path(tmp) / "short.wav", Path(tmp) / "long.wav"
            wav(short, 1)
            with wave.open(str(track), "wb") as stream:
                stream.setparams((1, 2, 8000, 480000, "NONE", "not compressed"))
                stream.writeframes(b"\x01\x00" * 480000)
            clips = sections([(None, short), (None, track), (None, track)])
            self.assertEqual([index for index, _ in clips], [(1, 0), (1, 1)])

    @patch("versions.recordings", return_value=[])
    @patch("versions.analyze")
    def test_comparison_checks_the_full_order_and_input_alignment(self, analyze, _):
        labels = [(i, j) for i in range(5) for j in (0, 1)]
        reports = [{"key": "G major", "bpm": 120, "key_conf": 0.8,
                    "metrics": [0] * 8} for _ in labels]
        order = {"default": [list(range(10)) for _ in labels]}
        current = labels, reports, order
        analyze.side_effect = [current, current]
        results = evaluate(None, clips=True, baseline=Path("previous"))
        self.assertTrue(results["identical_rankings"])
        self.assertEqual(results["previous"]["default"], results["default"])
        self.assertEqual(results["key_comparison"]["common"], 5)
        analyze.side_effect = [current, (labels[::-1], reports, order)]
        with self.assertRaisesRegex(ValueError, "order changed"):
            evaluate(None, clips=True, baseline=Path("previous"))
