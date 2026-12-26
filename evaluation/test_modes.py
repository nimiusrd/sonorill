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
from modes import (
    agreement, guitarset, labeled_files, local, local_short, relation, shifted_inputs,
    short, short_clips, summary, transpose,
)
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

    def test_tonic_counts_include_parallel_keys_and_separate_changes_in_coverage(self):
        a, m, c = "A major", "A minor", "C major"
        rows = [(a, m, a), (a, a, m), (a, c, a), (a, m, c), (a, m, None),
                (a, None, a), (a, a, None), (a, None, None)]
        result = summary(rows, True)["major"]
        self.assertEqual(result["tonic"], {"previous": 4, "current": 5, "gained": 3, "lost": 2})
        self.assertEqual(result["common"]["tonic"],
                         {"previous": 3, "current": 3, "gained": 1, "lost": 1})
        self.assertEqual(sum(result["current"].values()), len(rows))
        self.assertEqual(summary(rows, False)["major"]["tonic"], {"current": 5})
        empty = summary([], True)["minor"]
        self.assertEqual(empty["common"]["tonic"], dict(previous=0, current=0, gained=0, lost=0))

    def test_parallel_repairs_do_not_include_abstentions_or_tonic_changes(self):
        a, m = "A major", "A minor"
        rows = [(a, m, a), (a, a, m), (a, a, m), (a, None, m), (a, m, "C major"),
                (a, a, None), (a, None, None)]
        score = summary(rows, True)["major"]
        self.assertEqual(score["common"]["parallel_to_exact"], 2)
        self.assertEqual(score["common"]["exact_to_parallel"], 1)
        self.assertEqual(score["changed_availability"], 2)
        self.assertEqual(score["changed_tonic"], 1)
        self.assertEqual(score["common"]["n"], 4)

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
        self.assertEqual(result["continuous_groups"]["role"]["comp"]["minor"]["n"], 4)
        self.assertEqual(result["full_groups"]["style"]["BN"]["minor"]["n"], 2)
        self.assertEqual(result["full_groups"]["player"]["05"]["minor"]["n"], 1)

    def test_short_windows_have_fixed_lengths_and_positions(self):
        data = io.BytesIO()
        with wave.open(data, "wb") as w:
            w.setparams((1, 1, 10, 0, "NONE", ""))
            w.writeframes(bytes(range(200)))
        with wave.open(io.BytesIO(data.getvalue()), "rb") as w:
            for seconds, starts in ((3, [35, 135]), (6, [20, 120]), (7, [65]), (10, [50])):
                clips = short_clips(w, seconds)
                for start, clip in zip(starts, clips, strict=True):
                    with wave.open(io.BytesIO(clip), "rb") as cut:
                        self.assertEqual(cut.readframes(200), bytes(range(start, start + seconds * 10)))
            with self.assertRaisesRegex(ValueError, "too short"):
                short_clips(w, 21)

    def test_duration_sweep_uses_the_same_annotation_and_joint_holdout(self):
        data = io.BytesIO()
        with wave.open(data, "wb") as w:
            w.setparams((1, 1, 10, 0, "NONE", ""))
            w.writeframes(bytes(range(200)))
        audio = Mock()
        audio.read.return_value = data.getvalue()
        files = nullcontext((["04_BN1-147-Gb_solo"], audio, None))
        with (
            patch("modes.guitarset_source", return_value=files),
            patch("modes.annotated_key", return_value="C major"),
            patch("modes.compare", side_effect=lambda items, _: [
                (label, ("C major", "A minor")) for label, _ in items
            ]),
        ):
            result = short(None, True)
        self.assertEqual(result["held_out_both"]["3s"]["major"]["common"]["relative_to_exact"], 2)
        self.assertEqual(result["held_out_players"]["8s"]["major"]["n"], 1)
        self.assertEqual(result["development"]["3s"]["major"]["n"], 0)

    def test_local_sweep_centers_every_duration_on_the_same_file(self):
        def compare(items, _):
            for label, clip in items:
                seconds, _ = label
                with wave.open(io.BytesIO(clip), "rb") as audio:
                    start = (101 - seconds * 10) // 2
                    self.assertEqual(audio.readframes(101), bytes(range(start, start + seconds * 10)))
                yield label, ("A minor", "C major")

        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root / "sample.wav"
            manifest = root / "keys.tsv"
            manifest.write_text("key\twav\nA minor\tsample.wav\n")
            with wave.open(str(path), "wb") as audio:
                audio.setparams((1, 1, 10, 0, "NONE", ""))
                audio.writeframes(bytes(range(101)))
            with patch("modes.compare", side_effect=compare):
                result = local_short(manifest, True)
            self.assertEqual(list(result), ["3s", "4s", "5s", "6s", "7s", "8s"])
            for record in result.values():
                self.assertEqual(record["minor"]["common"]["relative_to_exact"], 1)
                self.assertEqual(record["minor"]["n"], 1)

            with wave.open(str(path), "wb") as audio:
                audio.setparams((1, 1, 10, 0, "NONE", ""))
                audio.writeframes(bytes(range(79)))
            with (
                patch("modes.compare", side_effect=lambda items, _: list(items)),
                self.assertRaisesRegex(ValueError, "too short"),
            ):
                local_short(manifest, False)

    def test_local_splits_use_frame_count_and_keep_the_boundary_in_the_long_group(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            for frames in (799, 800):
                with wave.open(str(root / f"{frames}.wav"), "wb") as stream:
                    stream.setparams((1, 1, 100, 0, "NONE", ""))
                    stream.writeframes(bytes(frames))
            manifest = root / "keys.tsv"
            manifest.write_text("key\twav\nA minor\t799.wav\nC major\t800.wav\n")
            with patch("modes.compare", side_effect=lambda items, _: [
                    (label, (None, None)) for label, _ in items]):
                result = local(manifest, False)
            self.assertEqual(result["under_8s"]["minor"]["current"]["unknown"], 1)
            self.assertEqual(result["at_least_8s"]["major"]["n"], 1)
            self.assertEqual(result["under_8s"]["major"]["n"], 0)

    @patch("modes.annotated_key", return_value="A minor")
    def test_transposed_clips_keep_original_offsets_and_frame_counts(self, _):
        data = io.BytesIO()
        with wave.open(data, "wb") as w:
            w.setparams((1, 1, 10, 0, "NONE", ""))
            w.writeframes(bytes(range(200)))
        audio = Mock()
        audio.read.return_value = data.getvalue()
        clips = shifted_inputs(["piece"], audio, None, 2, clips=True)
        for start, (ref, clip) in zip([20, 110], clips, strict=True):
            self.assertEqual(ref, "B minor")
            with wave.open(io.BytesIO(clip), "rb") as w:
                self.assertEqual(w.getframerate(), 11)
                self.assertEqual(w.readframes(200), bytes(range(start, start + 60)))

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
