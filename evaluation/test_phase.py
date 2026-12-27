"""Rotations preserve frames, and unlabeled outputs never count as matches."""

from contextlib import nullcontext
import io
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import wave

from phase import (
    adjacent_inputs, bar_clips, evaluate, guitar_inputs, loop_inputs, rotations, summarize,
    transposed_cycles,
)


def audio(frames, rate=4):
    buf = io.BytesIO()
    with wave.open(buf, "wb") as wav:
        wav.setparams((2, 1, rate, 0, "NONE", "not compressed"))
        wav.writeframes(bytes(v for i in range(frames) for v in (i, 255 - i)))
    return buf.getvalue()


def frames(blob):
    with wave.open(io.BytesIO(blob), "rb") as wav:
        assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) == (2, 1, 4)
        data = wav.readframes(wav.getnframes())
        return list(zip(data[::2], data[1::2], strict=True))


class PhaseTests(unittest.TestCase):
    def test_tonic_only_manifest_keeps_modes_unspecified_after_transposition(self):
        with TemporaryDirectory() as tmp:
            table = Path(tmp) / "tonics.tsv"
            (table.parent / "clip.wav").write_bytes(audio(32))
            table.write_text("tonic\twav\nB\tclip.wav\n")
            with self.assertRaisesRegex(ValueError, "key and wav"):
                list(loop_inputs(table, 3))
            items = loop_inputs(table, 3, include_long=True, tonic_only=True)
            shifted = transposed_cycles(items, 2)
            self.assertEqual([tag for tag, _ in shifted], [("at_least_8s", 2, "C#")] * 3)
            adjacent = list(adjacent_inputs(table, tonic_only=True))
            self.assertEqual([tag[2] for tag, _ in adjacent], ["B"] * 10)
            for bad in ["B minor", "", "Db", "H"]:
                table.write_text(f"tonic\twav\n{bad}\tclip.wav\n")
                with self.assertRaisesRegex(ValueError, "tonic"):
                    list(loop_inputs(table, 3, tonic_only=True))

    def test_tonic_only_pairs_ignore_modes_and_separate_consistency_from_accuracy(self):
        rows = [
            ("A", [("A minor", "E major"), ("A major", "E minor")]),
            ("C#", [("B major", "C# minor"), ("B minor", None)]),
            ("G", [(None, "G major"), ("G minor", "D major")]),
        ]
        result = summarize(rows, True, tonic_only=True)
        self.assertNotIn("anchor_by_mode", result)
        self.assertEqual(result["anchor"]["tonic"], {
            "current": 1, "previous": 2, "gained": 1, "lost": 2,
        })
        self.assertEqual(result["anchor"]["common"]["n"], 2)
        self.assertEqual(result["anchor"]["common"]["tonic"]["lost"], 1)
        self.assertEqual(result["anchor"]["current"]["unknown"], 1)
        self.assertEqual(result["current"], {"available": 2, "agree": 2, "both_correct": 1})
        self.assertEqual(result["previous"], {"available": 2, "agree": 1, "both_correct": 0})
        self.assertEqual(result["common"]["current"]["available"], 1)
        self.assertEqual(result["moved"]["tonic"]["current"], 2)
        self.assertEqual(summarize(rows, False, tonic_only=True)["anchor"]["tonic"], {"current": 1})

    def test_transposition_preserves_cuts_channels_and_original_duration_group(self):
        original = audio(11, 44_100)
        with wave.open(io.BytesIO(original), "rb") as source:
            cuts = list(rotations(source))
        for delta, ref, shifted in [(-2, "C minor", "A# minor"), (2, "B major", "C# major")]:
            series = [(("under_8s", 7, ref), clip) for clip in cuts]
            for clip, (key, result) in zip(cuts, transposed_cycles(series, delta), strict=True):
                self.assertEqual(key, ("under_8s", 7, shifted))
                with (wave.open(io.BytesIO(result), "rb") as moved,
                      wave.open(io.BytesIO(clip), "rb") as initial):
                    self.assertEqual(moved.getframerate(), round(44_100 * 2 ** (delta / 12)))
                    self.assertEqual((moved.getnchannels(), moved.getsampwidth()), (2, 1))
                    self.assertEqual(moved.readframes(11), initial.readframes(11))

    def test_bars_use_annotated_boundaries_and_keep_every_frame_once(self):
        beats = [{"time": i / 2, "value": {"position": i % 4 + 1, "num_beats": 4,
                                         "beat_units": 4}} for i in range(48)]
        original = audio(97)
        with wave.open(io.BytesIO(original), "rb") as source:
            clips = list(bar_clips(source, beats))
            self.assertEqual([len(frames(c)) for c in clips], [32, 32, 33])
            self.assertEqual([x for c in clips for x in frames(c)], frames(original))
            with self.assertRaisesRegex(ValueError, "bars"):
                list(bar_clips(source, beats[:-1]))
            beats[16]["time"] = beats[15]["time"]
            with self.assertRaisesRegex(ValueError, "unordered"):
                list(bar_clips(source, beats))

    def test_bar_offsets_shift_the_music_instead_of_rotating_the_same_clip(self):
        beats = [{"time": i / 2, "value": {"position": i % 4 + 1, "num_beats": 4,
                                         "beat_units": 4}} for i in range(48)]
        original = audio(97)
        with wave.open(io.BytesIO(original), "rb") as source:
            shifted = list(bar_clips(source, beats, offset=2))
            self.assertEqual([frames(c) for c in shifted], [frames(original)[16:48], frames(original)[48:80]])
            long, = bar_clips(source, beats, bars=8, offset=4)
            self.assertEqual(frames(long), frames(original)[32:])
            for width, start in ((2, 0), (4, -1), (4, 4), (8, 5)):
                with self.assertRaisesRegex(ValueError, "offset"):
                    list(bar_clips(source, beats, bars=width, offset=start))

    def test_one_second_mode_changes_are_separate_from_relative_keys(self):
        c = "C major"
        row = (c, [(c, None), ("C minor", None), ("A minor", None), (None, None)])
        score = summarize([row], False)["current"]
        self.assertEqual(score["parallel_switches"], 1)
        self.assertEqual(score["relative_switches"], 1)
        self.assertEqual(score["available"], 2)

    def test_rotations_wrap_stereo_frames_without_rounding_loss(self):
        data = audio(11)
        with wave.open(io.BytesIO(data), "rb") as source:
            source.setpos(4)
            clips = list(rotations(source))
            self.assertEqual(len(clips), 3)
            for i, clip in zip((0, 3, 7), clips, strict=True):
                self.assertEqual(frames(clip), frames(data)[i:] + frames(data)[:i])
            for parts in (1, 9):
                with self.assertRaisesRegex(ValueError, "distinct"):
                    list(rotations(source, parts))
        with wave.open(io.BytesIO(audio(2)), "rb") as source:
            with self.assertRaises(ValueError):
                list(rotations(source, 3))
        with wave.open(io.BytesIO(data[:-1]), "rb") as source:
            with self.assertRaisesRegex(ValueError, "truncated"):
                list(rotations(source))

    def test_duration_boundary_and_adjacent_positions(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            table = root / "keys.tsv"
            table.write_text("key\twav\nC major\tp.wav\n", encoding="utf-8")
            path = root / "p.wav"
            path.write_bytes(audio(31))
            self.assertEqual(len(list(loop_inputs(table, 4))), 4)
            with self.assertRaisesRegex(ValueError, "8 seconds"):
                list(adjacent_inputs(table))
            path.write_bytes(audio(32))
            self.assertEqual(list(loop_inputs(table, 3)), [])
            full = list(loop_inputs(table, 3, include_long=True))
            self.assertEqual([k for k, _ in full], [("at_least_8s", 2, "C major")] * 3)
            excerpts = list(adjacent_inputs(table))
            self.assertEqual(len(excerpts), 10)
            for s in range(3, 8):
                left, right = excerpts[2 * (s - 3): 2 * (s - 2)]
                self.assertEqual(left[0], (f"{s}s", 2, "C major"))
                self.assertEqual(left[0], right[0])
                a, b = frames(left[1]), frames(right[1])
                self.assertEqual((len(a), len(b)), (4 * s, 4 * s))
                self.assertEqual(a[0][0], (7 - s) * 2)
                self.assertEqual(a[4:], b[:-4])

    def test_guitar_excerpt_moves_back_if_the_end_would_overrun(self):
        class Archive:
            @staticmethod
            def read(_):
                return audio(60)

        corpus = (["04_sheet_comp"], Archive(), None)
        with patch("phase.guitarset_source", return_value=nullcontext(corpus)), \
                patch("phase.annotated_key", return_value="C major"):
            inputs = list(guitar_inputs(None))
            short = list(guitar_inputs(None, 3))
            self.assertEqual([frames(blob)[0][0] for _, blob in short], [6, 10, 33, 37])
            self.assertTrue(all(len(frames(blob)) == 12 for _, blob in short))
            with self.assertRaises(ValueError):
                list(guitar_inputs(None, 7))
        self.assertTrue(all(k[0] == "held_out_players" for k, _ in inputs))
        self.assertEqual([frames(data)[0][0] for _, data in inputs], [6, 10, 33, 29])

    def test_misses_and_stable_wrong_keys_are_not_correct_pairs(self):
        c, a, d = "C major", "A minor", "D major"
        rows = [
            (c, [(c, c), (c, a), (None, c)]),
            (a, [(d, c), (d, c), (a, None)]),
            (a, [(None, None), (None, None), (a, None)]),
        ]
        score = summarize(rows, True)
        self.assertEqual(score["pairs"], 6)
        self.assertEqual(score["anchor"]["current"]["unknown"], 1)
        self.assertEqual(score["anchor_by_mode"]["major"]["n"], 1)
        self.assertEqual(score["anchor_by_mode"]["minor"]["n"], 2)
        self.assertEqual(score["anchor_by_mode"]["minor"]["previous"]["relative"], 1)
        self.assertEqual(score["moved"]["previous"]["unknown"], 3)
        self.assertEqual(score["current"], {
            "available": 3, "agree": 2, "both_correct": 1, "relative_switches": 0,
            "parallel_switches": 0,
        })
        self.assertEqual(score["common"]["previous"], {
            "available": 2, "agree": 1, "both_correct": 0, "relative_switches": 1,
            "parallel_switches": 0,
        })
        self.assertEqual(score["common"]["current"]["available"], 2)
        self.assertNotIn("common", summarize(rows, False))

    def test_groups_must_be_complete_and_share_an_anchor(self):
        x = (("3s", 1, "A minor"), ("A minor", None))
        y = (("4s", 1, "A minor"), (None, None))
        with patch("phase.compare", side_effect=lambda items, _: iter(items)):
            for bad in ([], [x], [x, y], [x, x, y]):
                with self.assertRaises(ValueError):
                    evaluate(bad, 2)
            report = evaluate([x, x, y, y], 2)
        self.assertEqual(report["3s"]["current"]["agree"], 1)
        self.assertEqual(report["4s"]["current"]["available"], 0)
        self.assertEqual(report["all"]["pairs"], 2)

    def test_loop_cli_checks_confidence_and_chroma_even_when_the_key_is_unknown(self):
        items = [(("clip", 1, "D minor"), b"input")] * 2
        cli = Path("cli")
        unknown = b'{"key":null,"key_confidence":0,"chroma":[1]}'
        with patch("phase.subprocess.check_output", return_value=unknown) as run:
            result = evaluate(items, 2, loop_cli=cli)["clip"]
            run.assert_called_with([str(cli.resolve()), "--loop-key", "-"], input=b"input")
            self.assertEqual(result["current"]["available"], 0)
            self.assertEqual(result["current"]["agree"], 0)
        for other in [unknown.replace(b"[1]", b"[0]"), unknown.replace(b":0", b":1")]:
            with patch("phase.subprocess.check_output", side_effect=[unknown, other]):
                with self.assertRaisesRegex(ValueError, "rotating"):
                    evaluate(items, 2, loop_cli=cli)

    def test_loop_comparison_matches_the_same_baseline_order(self):
        items = [(("clip", 2, "D minor"), b"a"), (("clip", 2, "D minor"), b"b")]
        reports = [{"key": "F major"}, {"key": "D minor"}]
        with patch("phase.analyze", return_value=([], reports, {})) as run, \
             patch("phase.subprocess.check_output", return_value=b'{"key":"D minor"}'):
            result = evaluate(items, 2, Path("old"), loop_cli=Path("cli"))["clip"]
        run.assert_called_once_with(tuple(items), executable=Path("old"))
        self.assertEqual(result["current"]["both_correct"], 1)
        self.assertEqual(result["previous"]["relative_switches"], 1)

    def test_compare_loop_versions_checks_both_seams_and_counts_each_anchor_once(self):
        label = ("clip", 1, "D minor")
        items = [(label, b"a"), (label, b"b")]
        new, old = Path("current"), Path("baseline")
        current = b'{"key":"D minor","key_confidence":0.4}'
        previous = b'{"key":"F major","key_confidence":0.5}'
        with patch("phase.subprocess.check_output", side_effect=[current] * 2 + [previous] * 2) as run:
            result = evaluate(items, 2, loop_cli=new, baseline_loop_cli=old)["clip"]
            self.assertEqual([c.args[0][0] for c in run.call_args_list],
                             [str(p.resolve()) for p in (new, new, old, old)])
            self.assertEqual([c.kwargs["input"] for c in run.call_args_list], [b"a", b"b"] * 2)
        self.assertEqual(result["anchor"]["n"], 1)
        self.assertEqual(result["anchor"]["gained_exact"], 1)
        self.assertEqual(result["anchor"]["common"]["relative_to_exact"], 1)
        self.assertEqual(result["previous"]["agree"], 1)
        self.assertEqual(result["previous"]["both_correct"], 0)
        self.assertEqual(result["current"]["both_correct"], 1)
        broken = previous.replace(b"0.5", b"0.4")
        with patch("phase.subprocess.check_output", side_effect=[current] * 2 + [previous, broken]):
            with self.assertRaisesRegex(ValueError, "rotating"):
                evaluate(items, 2, loop_cli=new, baseline_loop_cli=old)

    def test_loop_baseline_requires_an_unambiguous_comparison(self):
        with self.assertRaisesRegex(ValueError, "two loop CLIs"):
            evaluate([], 2, baseline_loop_cli=Path("old"))
        with self.assertRaisesRegex(ValueError, "two loop CLIs"):
            evaluate([], 2, Path("ordinary"), loop_cli=Path("new"), baseline_loop_cli=Path("old"))
