"""Confidence filters and exact offsets for adjacent excerpt comparisons."""

import io
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
import wave

from stability import shifted_clips, summarize


class StabilityTest(unittest.TestCase):
    def test_offsets_are_one_second_apart_and_duplicates_do_not_vote_twice(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "track.wav"
            with wave.open(str(path), "wb") as out:
                out.setparams((1, 1, 8000, 0, "NONE", "not compressed"))
                out.writeframes(b"".join(bytes([i]) * 8000 for i in range(60)))
            starts = []
            for (number, part), data in shifted_clips([path, path]):
                self.assertEqual((number, part), (1, len(starts)))
                with wave.open(io.BytesIO(data), "rb") as clip:
                    self.assertEqual(clip.getnframes(), 160000)
                    starts.append(clip.readframes(1)[0])
            self.assertEqual(starts, [12, 13, 39, 40])

            short = list(shifted_clips([path], 6))
            self.assertEqual(len(short), 4)
            for (_, data), start in zip(short, starts, strict=True):
                with wave.open(io.BytesIO(data), "rb") as clip:
                    self.assertEqual(clip.getnframes(), 48000)
                    self.assertEqual(clip.readframes(1)[0], start)
            shifted = list(shifted_clips([path], 6, (28, 73)))
            for (_, data), start in zip(shifted, [16, 17, 43, 44], strict=True):
                with wave.open(io.BytesIO(data), "rb") as clip:
                    self.assertEqual(clip.readframes(1)[0], start)
            for invalid in [(-1, 73), (10,), (60, 60), (73, 28), (30, 89), (0, 100)]:
                with self.assertRaises(ValueError):
                    list(shifted_clips([path], 6, invalid))
            longer = list(shifted_clips([path], 30, (10, 45)))
            self.assertEqual(len(longer), 4)
            for (_, data), start in zip(longer, [6, 7, 27, 28], strict=True):
                with wave.open(io.BytesIO(data), "rb") as clip:
                    self.assertEqual(clip.getnframes(), 30 * 8000)
                    self.assertEqual(clip.readframes(1)[0], start)
            with self.assertRaisesRegex(ValueError, "at least one"):
                list(shifted_clips([path], 0))
            with self.assertRaisesRegex(ValueError, "must fit"):
                list(shifted_clips([path], 21))

    def test_relative_switches_keep_only_jointly_available_pairs_in_common(self):
        def make(keys):
            return [{"key": k, "key_conf": 0.6 if k else 0.0} for k in keys]
        current = make(["C major", "C minor", "A minor", "C major"])
        previous = make(["C major", "A minor", None, "C major"])
        result = summarize(current, previous)
        self.assertEqual(result["changed_availability"], 1)
        self.assertEqual(result["changed_tonic"], 1)
        self.assertEqual(result["changed_mode_only"], 0)
        self.assertEqual(result["relative_switches"], {
            "current": 1, "baseline": 1, "common": {"available": 1, "baseline": 1, "current": 0}
        })

    def test_parallel_switches_do_not_include_relative_keys_or_unclassified_views(self):
        labels = ["C major", "C minor", "C major", "A minor", None, "C minor", None, None]
        rows = [{"key": key, "key_conf": 1.0} for key in labels]
        self.assertEqual(summarize(rows)["parallel_switches"], {"current": 1})
        self.assertEqual(summarize(rows)["relative_switches"], {"current": 1})
        baseline = [{**r, "key": "C major"} if r["key"] == "C minor" else r for r in rows]
        result = summarize(rows, baseline)
        self.assertEqual(result["changed_mode_only"], 2)
        self.assertEqual(result["thresholds"][0]["common"]["lost"], 1)
        self.assertEqual(summarize(baseline, rows)["thresholds"][0]["common"]["gained"], 1)

    def test_same_number_of_predictions_can_cover_different_pairs(self):
        strong = {"key": "C major", "key_conf": 0.5}
        low = {"key": "D major", "key_conf": 0.1}
        unknown = {"key": None, "key_conf": 0.0}
        current = [strong, low, strong, strong]
        earlier = [strong, strong, strong, unknown]
        result = summarize(current, earlier)
        self.assertEqual(result["pairs"], 2)
        self.assertEqual(result["thresholds"][0]["baseline"], {"available": 1, "agree": 1})
        self.assertEqual(result["thresholds"][2], {
            "minimum": 0.1, "current": {"available": 2, "agree": 1},
            "baseline": {"available": 1, "agree": 1},
            "common": {"available": 1, "baseline_agree": 1, "current_agree": 0,
                       "gained": 0, "lost": 1},
        })
        self.assertEqual(result["thresholds"][-1]["common"]["available"], 0)
        self.assertNotIn("baseline", summarize(current)["thresholds"][0])

    def test_tonic_agreement_includes_parallel_keys_at_the_same_thresholds(self):
        def report(key, confidence=0.5):
            return {"key": key, "key_conf": confidence}

        new = [report("A minor"), report("A major"), report("G major", 0.1), report("G minor")]
        old = [report("A minor"), report("C major"), report("G major"), report(None, 0)]
        result = summarize(new, old)
        self.assertEqual(result["thresholds"][0]["current"]["agree"], 0)
        self.assertEqual(result["tonic_thresholds"][2]["current"], {"available": 2, "agree": 2})
        self.assertEqual(result["tonic_thresholds"][3]["current"], {"available": 1, "agree": 1})
        for full, tonic in zip(result["thresholds"], result["tonic_thresholds"], strict=True):
            self.assertEqual(full["minimum"], tonic["minimum"])
            self.assertEqual(full["common"]["available"], tonic["common"]["available"])
            self.assertEqual(tonic["common"]["gained"], 1)
        self.assertNotIn("common", summarize(new)["tonic_thresholds"][0])

    def test_missing_or_incomplete_pairs_fail(self):
        for data in ([], [{"key": None, "key_conf": 0}] * 2):
            with self.assertRaises(ValueError):
                summarize(data)
