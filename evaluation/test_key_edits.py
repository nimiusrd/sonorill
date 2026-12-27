"""Check paired changes in projected tonics and exact keys."""

import io
import unittest
import wave

from key_edits import TRIMS, agreement, edits, summarize


class KeyEditsTest(unittest.TestCase):
    def test_missing_predictions_and_wraparound(self):
        pairs = [
            (("B minor", "B minor", "B minor"), ("C# minor", "C# minor", "B minor")),
            (("C major", "G major", "C major"), ("A# major", "F minor", "A# major")),
            (("C minor", None, "D minor"), ("D minor", "D minor", "E minor")),
            (("A minor", "C major", None), ("B minor", "D major", None)),
        ]
        full = agreement(pairs)
        self.assertEqual(full["previous"], {"available": 3, "agree": 2})
        self.assertEqual(full["current"], {"available": 3, "agree": 2})
        self.assertEqual(full["common"], {
            "available": 2, "previous": 1, "current": 1, "gained": 1, "lost": 1,
        })
        tonic = agreement(pairs, tonic_only=True)
        self.assertEqual(tonic["common"]["current"], 2)
        self.assertEqual(tonic["common"]["lost"], 0)

    def test_repeating_an_error_does_not_count_as_two_correct_estimates(self):
        pairs = [
            (("B minor", "E minor", "B minor"), ("C minor", "F minor", "C minor")),
            (("D major", "D minor", "G major"), ("E major", "E minor", "A major")),
            (("A minor", "A minor", None), ("B minor", "B minor", "B minor")),
        ]
        result = agreement(iter(pairs))
        self.assertEqual(result["current"], {"available": 3, "agree": 3})
        self.assertEqual(result["both_correct"], {
            "previous": 1, "current": 1,
            "common": {"available": 2, "previous": 1, "current": 0, "gained": 0, "lost": 1},
        })
        tonic = agreement(pairs, tonic_only=True)["both_correct"]
        self.assertEqual(tonic["current"], 2)
        self.assertEqual(tonic["common"]["gained"], 1)
        self.assertEqual(tonic["common"]["lost"], 1)

    def test_expected_ranges_and_accuracy(self):
        data = io.BytesIO()
        with wave.open(data, "wb") as stream:
            stream.setparams((1, 2, 8000, 0, "NONE", ""))
            stream.writeframes(bytes(2 * 5 * 8000))
        cases = list(edits([("B major", data.getvalue())]))
        self.assertEqual(len(cases), len(TRIMS) + 3)
        self.assertEqual(cases[-1][0][-1], "C# major")
        for ((_, _, _), audio), (left, right) in zip(cases[1:-2], TRIMS, strict=True):
            with wave.open(io.BytesIO(audio), "rb") as stream:
                self.assertEqual(stream.getnframes(), 8000 * (5 - left - right))
        result = summarize((meta, (meta[2], None)) for meta, _ in cases)
        self.assertEqual(result["additional_trims"]["accuracy"]["tonic"]["current"], 6)
        self.assertEqual(result["trim_1_1"]["key"]["common"]["available"], 0)
        self.assertEqual(result["shift_2"]["key"]["current"]["agree"], 1)
        self.assertEqual(result["original"]["previous"]["unknown"], 1)

        chromatic = list(edits([("B major", data.getvalue())], chromatic=True))
        keys = [ref for (_, name, ref), _ in chromatic if not name.startswith("trim_")]
        self.assertEqual(len(set(keys)), 12)
        self.assertEqual(len(keys), 12)
        extra = summarize((meta, (meta[2], "B major")) for meta, _ in chromatic)
        shifted = extra["additional_shifts"]
        self.assertEqual(shifted["accuracy"]["n"], 9)
        self.assertEqual(shifted["key"]["common"]["previous"], 0)
        self.assertEqual(shifted["key"]["common"]["current"], 9)
        self.assertEqual(extra["shift_2"]["accuracy"]["n"], 1)

    def test_too_short_or_empty(self):
        with self.assertRaisesRegex(ValueError, "no recordings"):
            summarize([])
        data = io.BytesIO()
        with wave.open(data, "wb") as stream:
            stream.setparams((1, 2, 8000, 0, "NONE", ""))
            stream.writeframes(bytes(2 * 4 * 8000))
        with self.assertRaisesRegex(ValueError, "longer than four"):
            list(edits([("A minor", data.getvalue())]))
