"""The mode audit must keep missing estimates visible and preserve matched inputs."""

from contextlib import nullcontext
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch
import wave

from fmak import NOTES
from modes import agreement, guitarset, labeled_files, relation, summary, transpose
from test_versions import wav


class ModeTests(unittest.TestCase):
    def test_relative_in_both_directions_is_distinct_from_parallel(self):
        for i, tonic in enumerate(NOTES):
            major = f"{tonic} major"
            minor = f"{NOTES[(i + 9) % 12]} minor"
            self.assertEqual(relation(major, minor), "relative")
            self.assertEqual(relation(minor, major), "relative")
            self.assertEqual(relation(major, f"{tonic} minor"), "parallel")
            self.assertEqual(relation(major, f"{NOTES[(i + 9) % 12]} major"), "other")

    def test_all_recordings_and_jointly_classified_recordings(self):
        a, c = "A minor", "C major"
        rows = [(a, a, c), (a, c, a), (a, a, c), (a, None, a), (a, a, None), (c, None, None)]
        result = summary(rows, True)
        self.assertEqual(result["major"]["current"]["unknown"], 1)
        minor = result["minor"]
        self.assertEqual(minor["n"], 5)
        self.assertEqual(minor["current"]["exact"], 3)
        self.assertEqual(minor["current"]["unknown"], 1)
        common = minor["common"]
        self.assertEqual((common["n"], common["current"]["exact"]), (3, 2))
        self.assertEqual((common["relative_to_exact"], common["exact_to_relative"]), (2, 1))
        self.assertEqual((minor["gained_exact"], minor["lost_exact"]), (3, 2))
        self.assertNotIn("common", summary(rows, False)["minor"])

    def test_mode_is_independent_of_the_exact_tonic(self):
        rows = [("A minor", k, None) for k in ("G minor", "C major", "F major", None)]
        result = summary(rows, False)["minor"]
        self.assertEqual(result["current"]["exact"], 0)
        self.assertEqual(result["predicted_modes"]["current"], {"major": 2, "minor": 1, "unknown": 1})

    def test_each_release_requires_its_own_consensus(self):
        c, a = "C major", "A minor"
        self.assertEqual(agreement((c, a), (c, c)), (c, None))
        self.assertEqual(agreement((None, a), (c, a)), (None, a))

    def test_partitions_and_repeated_views(self):
        labels = ["00_BN3-120-C_comp", "00_BN1-147-Gb_solo", "05_Rock1-130-A_comp"]
        annotation = Mock()
        annotation.read.return_value = json.dumps({
            "annotations": [{"namespace": "key_mode", "data": [{"value": "A:minor"}]}]
        })
        files = nullcontext((labels, None, annotation))
        values = [(i, ("A minor", None)) for i in range(3) for _ in range(6)]
        with (
            patch("modes.guitarset_source", return_value=files),
            patch("modes.compare", return_value=values),
        ):
            result = guitarset(None, True)
        for split in ("development", "validation", "held_out_players"):
            self.assertEqual(result[split]["full"]["minor"]["n"], 1)
        self.assertEqual(result["all"]["continuous"]["minor"]["n"], 6)
        self.assertEqual(result["all"]["checked"]["minor"]["current"]["exact"], 3)
        self.assertEqual(result["full_groups"]["role"]["comp"]["minor"]["n"], 2)
        self.assertEqual(result["full_groups"]["style"]["BN"]["minor"]["n"], 2)
        self.assertEqual(result["full_groups"]["player"]["05"]["minor"]["n"], 1)

    def test_transposition_preserves_pcm_and_mode_across_octaves(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "tone.wav"
            wav(path, 123)
            for steps, ref, expected in [(2, "B minor", "C# minor"), (-2, "C major", "A# major")]:
                key, data = transpose(path.read_bytes(), ref, steps)
                self.assertEqual(key, expected)
                with wave.open(io.BytesIO(data), "rb") as clip:
                    self.assertEqual(clip.getframerate(), round(8000 * 2 ** (steps / 12)))
                    self.assertEqual(clip.readframes(16), (123).to_bytes(2, "little") * 16)

    def test_local_annotations_and_duplicate_audio(self):
        with TemporaryDirectory() as tmp:
            manifest = Path(tmp) / "keys.tsv"
            header = "key\twav\n"
            path = manifest.parent / "track.wav"
            wav(path, 1)
            manifest.write_text(header + "F# minor\ttrack.wav\n")
            self.assertEqual(list(labeled_files(manifest)), [((2, "F# minor"), path)])
            for bad in ["H major", "A", "F minor extra", "A unknown"]:
                manifest.write_text(header + bad + "\ttrack.wav\n")
                with self.assertRaises(ValueError):
                    list(labeled_files(manifest))
            wav(manifest.parent / "copy.wav", 1)
            manifest.write_text(header + "C major\ttrack.wav\nA minor\tcopy.wav\n")
            with self.assertRaisesRegex(ValueError, "duplicate PCM"):
                list(labeled_files(manifest))
