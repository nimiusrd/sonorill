"""Keep frame budgets, recording identities and reference labels comparable."""

import io
import unittest
from unittest.mock import Mock, patch
import wave

from sampling import batches, compare_methods, distributed_pair, local


def source(rate, frames):
    data = io.BytesIO()
    with wave.open(data, "wb") as out:
        out.setparams((2, 1, rate, frames, "NONE", "not compressed"))
        out.writeframes(b"".join(bytes([i, 255 - i]) for i in range(frames)))
    data.seek(0)
    return data


class SamplingTest(unittest.TestCase):
    def slices(self, budget, frames):
        with wave.open(source(budget, frames), "rb") as stream:
            clips = distributed_pair(stream, 1)
        rows = []
        for clip in clips:
            with wave.open(io.BytesIO(clip), "rb") as audio:
                self.assertEqual(audio.getparams()[:4], (2, 1, budget, budget))
                data = audio.readframes(budget)
            self.assertEqual(data[1::2], bytes(255 - x for x in data[::2]))
            row = list(data[::2])
            self.assertEqual(row, sorted(set(row)))
            rows.append(row)
        self.assertTrue(set(rows[0]).isdisjoint(rows[1]))
        return rows

    def test_four_chronological_slices_balance_time_without_shared_frames(self):
        self.assertEqual(self.slices(8, 48), [
            [2, 3, 20, 21, 32, 33, 38, 39],
            [8, 9, 14, 15, 26, 27, 44, 45],
        ])

    def test_odd_rates_and_shortest_possible_source(self):
        for budget in range(4, 17):
            for spare in range(17):
                self.slices(budget, 2 * budget + spare)
        for rate, frames in [(3, 80), (8, 15)]:
            with wave.open(source(rate, frames), "rb") as stream:
                with self.assertRaises(ValueError):
                    distributed_pair(stream, 1)
        with wave.open(io.BytesIO(source(8, 48).getvalue()[:-10]), "rb") as stream:
            with self.assertRaisesRegex(ValueError, "truncated slice"):
                distributed_pair(stream, 1)

    @patch("sampling.compare_methods")
    def test_local_duration_changes_only_the_budget(self, compare):
        folder = Mock()
        folder.is_dir.return_value = True
        folder.rglob.return_value = []
        for options, expected in [({}, 20), ({"seconds": 6}, 6)]:
            local(folder, **options)
            self.assertEqual(compare.call_args.args[1:], (expected, (20, 65)))
            self.assertEqual(compare.call_args.kwargs["minimum"], 60)

    def test_same_eligibility_and_duplicate_filter(self):
        def items():
            return [source(1, n) for n in (59, 60, 60, 80)]
        for split in (False, True):
            rows = batches(items, 20, (20, 65), split, 60)
            self.assertEqual([label for label, _ in rows], [(1, 0), (1, 1), (3, 0), (3, 1)])

    def test_key_agreement_and_annotation_accuracy_are_separate(self):
        labels = [(i, side) for i in range(5) for side in range(2)]
        rankings = {p: [[] for _ in labels] for p in ("default", "segment")}

        def run(keys):
            return labels, [{"key": k, "key_conf": 0.4 if k else 0.0} for k in keys], rankings

        with patch("sampling.analyze", side_effect=[
            run(["D"] * 10), run(["C", "C", None, "C"] + ["C", "D"] * 3)
        ]):
            output = compare_methods(list, 6, (10, 55), references=["C"] * 5, development={0})
        self.assertEqual(output["continuous"]["correct"], 0)
        self.assertEqual(output["continuous"]["key"]["agree"], 5)
        scores = output["distributed"]
        self.assertEqual((scores["correct"], scores["both_correct"]), (6, 1))
        self.assertEqual((scores["outside_development"], scores["outside_inputs"]), (4, 8))
        self.assertEqual(scores["key_comparison"]["common"], 4)
        self.assertEqual(scores["key_comparison"]["lost"], 3)
        self.assertEqual(scores["segment"]["queries"], 5)
        self.assertNotIn("bpm", scores)

    def test_full_track_comparison_uses_matching_positions_and_checks_cli(self):
        from pathlib import Path
        from types import SimpleNamespace
        import json
        from sampling import compare_full

        def report(key):
            return {"key": key, "key_conf": 0.3 if key else 0}

        labels = [(1, 0), (1, 1), (3, 0), (3, 1)]
        def sources():
            return ["skip", "a", "skip", "b"]

        first = [(report("C"), report(None)), (report("D"), report("D"))]
        second = [(report("C"), report("C")), (report("E"), report(None))]

        def invoke(args, **_):
            self.assertIn(args[-1], ["a", "b"])
            row = 0 if args[-1] == "a" else 1
            result = {"key": ["C", None][row]}
            if "--check-key" in args:
                result["estimates"] = [{"key": t["key"], "key_confidence": t["key_conf"]}
                                       for t in second[row]]
            return SimpleNamespace(stdout=json.dumps(result))

        with patch("sampling.subprocess.run", side_effect=invoke):
            data = compare_full(Path("sonorill"), sources, 20, labels, first, second)
            self.assertEqual(data["classified"], 1)
            self.assertEqual(data["continuous"]["consensus_compared"], 0)
            self.assertEqual(data["distributed"]["consensus_agree"], 1)
            self.assertEqual(data["common"]["compared"], 1)
            with self.assertRaisesRegex(ValueError, "differ at index 1"):
                compare_full(Path("sonorill"), sources, 20, labels, second, first)
