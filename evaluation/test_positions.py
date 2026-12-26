"""Position-dependent accuracy and rank changes on fixed candidate pools."""

import io
import unittest
from unittest.mock import patch
import wave
import zipfile

from different import Entry
from positions import (
    changes, evaluate, groups, guitar_inputs, label_sensitivity, rankings, report, summarize,
)


def measure(*args, **kwargs):
    return report(rankings(*args, **kwargs))


class PositionTests(unittest.TestCase):
    def test_gained_excerpts_can_offset_a_loss_for_the_same_query(self):
        previous = [({1}, [[1], [1], [], [], []]), ({2}, [[], [2], [2], [2], [2]])]
        current = [({1}, [[], [], [3, 1], [1], []]), ({2}, [[2], [], [2], [], []])]

        def group(rows):
            return {"all": {("sound", "ordinary"): rows}}

        score = report(group(current), group(previous))["all"]["sound"]["ordinary"]
        self.assertEqual(score["previous"]["hit5"]["total"], 5)
        self.assertEqual(score["hit5"]["total"], 3)
        self.assertEqual(score["changes"]["hit5"], {
            "gained": 2, "lost": 4, "more_successes": 1, "fewer_successes": 1,
        })
        self.assertEqual(score["changes"]["top1"], {
            "gained": 1, "lost": 4, "more_successes": 0, "fewer_successes": 1,
        })
        with self.assertRaisesRegex(ValueError, "different relevant"):
            changes(previous, current[::-1], 1)
        with self.assertRaises(ValueError):
            changes(previous, current[:1], 1)

    def test_accuracy_spread_and_individual_flips_have_different_denominators(self):
        rows = [
            ({1, 2}, [[2, 1], [1, 2, 4], [3, 1, 4], [], [3, 5]]),
            ({6}, [[], [6], [6], [6], [6]]),
            ({7}, [[], [], [], [], []]),
        ]
        result = summarize(rows)
        self.assertEqual((result["queries"], result["trials"]), (3, 12))
        self.assertEqual(result["full"], {"top1": 1, "hit5": 1, "relevant": 2})
        self.assertEqual(result["top1"]["counts"], [2, 1, 1, 1])
        self.assertEqual(result["distinct_firsts"], 3)
        self.assertEqual(result["most_frequent_first"], 4)
        self.assertEqual(result["hit5"], {
            "counts": [2, 2, 1, 1], "total": 6, "worst": 1, "best": 2, "sd": 0.5,
        })
        self.assertEqual(result["relevant"]["counts"], [3, 2, 1, 1])
        self.assertEqual((result["always_hit5"], result["never_hit5"]), (1, 1))
        self.assertEqual(result["one_second"], {
            "pairs": 6, "same_first": 2, "shared_in_five": 4, "top1_flips": 1, "hit5_flips": 0,
        })
        self.assertEqual(result["between_starts"], {
            "pairs": 12, "same_first": 5, "shared_in_five": 5, "top1_flips": 2, "hit5_flips": 4,
        })

    def test_concentration_uses_only_first_choices_for_excerpts(self):
        empty = summarize([({1}, [[1], [], [], [], []])])
        self.assertEqual((empty["distinct_firsts"], empty["most_frequent_first"]), (0, 0))
        constant = summarize([({5}, [[5], [2], [2], [2], [2]]),
                              ({3}, [[5], [2], [2], [2], [2]])])
        self.assertEqual((constant["distinct_firsts"], constant["most_frequent_first"]), (1, 8))
        self.assertEqual(constant["top1"]["sd"], 0)

    def test_label_sensitivity_keeps_galleries_fixed_and_omits_whole_query_groups(self):
        entries = [Entry(i, name, 0) for i, name in enumerate(["first", "first", "second"])]
        old = [({0, 1}, [[], [0], [1], [], []]), ({1}, [[], [1], [1], [], []]),
               ({2}, [[2], [], [], [], []])]
        new = [({0, 1}, [[], [0], [1], [2, 0], [2, 1]]), ({1}, [[], [1], [1], [1], [1]]),
               ({2}, [[2], [], [], [], []])]
        # Two successful queries and one miss yield 50% with equal label weights.
        score = label_sensitivity(old, new, entries, 5)
        self.assertEqual(score["labels"], 2)
        self.assertEqual(score["label_mean_previous"], {"mean": 25, "sd": 25, "min": 0})
        self.assertEqual(score["label_mean_current"], {"mean": 50, "sd": 0, "min": 50})
        self.assertEqual(score["omit_mean"], {"min": 0, "max": 50, "improved": 1})
        self.assertEqual(score["omit_sd"], {"min": -50, "max": 0, "improved": 1})
        self.assertEqual(score["omit_min"], {"min": 0, "max": 100, "improved": 1})
        top = label_sensitivity(old, new, entries, 1)
        self.assertEqual(top["label_mean_current"]["mean"], 37.5)
        single = label_sensitivity(old[:2], new[:2], entries, 5)
        self.assertEqual(single["labels"], 1)
        self.assertEqual(single["label_mean_current"]["mean"], 100)
        self.assertNotIn("omit_mean", single)

    def test_uniform_gain_preserves_spread_when_thirds_round_differently(self):
        entries = [Entry(i, i, 0) for i in range(2)]
        miss = ({0}, [[], [], [], [], []])
        hit = ({0}, [[], [0], [0], [0], [0]])
        shared = [hit, ({0}, [[], [0], [], [0], []]), ({1}, [[], [], [], [], []])]
        result = label_sensitivity([miss, *shared], [hit, *shared], entries, 5)
        self.assertEqual(result["omit_sd"], {"min": 0, "max": 0, "improved": 0})

    def test_reject_empty_incomplete_or_unaligned_trials(self):
        row = ({0}, [[]] * 5)
        for bad in ([], [({0}, [[]] * 3)], [({0}, [[]] * 6)], [row, ({0}, [[]] * 7)]):
            with self.assertRaises(ValueError):
                summarize(bad)
        with self.assertRaisesRegex(ValueError, "unaligned"):
            measure(["a", "b"] * 4 + ["b", "a"], None, ["a", "b"], 4)
        with self.assertRaisesRegex(ValueError, "two start"):
            evaluate(None, starts=[20])
        with self.assertRaisesRegex(ValueError, "cross-role"):
            evaluate(None, cross_role=True)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            evaluate(None, starts=[10, 10], guitarset=True)

    def test_local_galleries_score_other_works_even_when_versions_change_label(self):
        entries = [Entry(i, (i + gallery) % 2, gallery) for gallery in range(2) for i in range(6)]
        files = [(entry, None) for entry in entries]

        def run(items, collect, executable):
            def predict(q, pool):
                seed = entries[q % len(entries)]
                self.assertEqual(len(pool), 5)
                self.assertEqual(len({entries[i].gallery for i in pool}), 1)
                self.assertNotIn(seed.work, {entries[i].work for i in pool})
                return {name: (pool, pool) for name in ("default", "sound", "style")}

            return collect(entries * 5, predict)

        with patch("positions.local_entries", return_value=files), \
                patch("positions.with_ranker", side_effect=run):
            result = evaluate(None, starts=[15, 60])
        score = result["all"]["default"]["ordinary"]
        self.assertEqual(result["works"], 6)
        self.assertEqual(score["queries"], 24)
        self.assertEqual(score["trials"], 96)
        # Two matches in the recording's own gallery and three in the other.
        self.assertEqual(score["relevant"]["total"], 12 * 4 * 5)

    def test_disjoint_work_splits_do_not_depend_on_input_order(self):
        entries = [Entry(i, i // 2, 0) for i in range(12)]

        def partition(items):
            return {group: ({items[i].work for i in candidates}, {items[i].work for i in queries})
                    for group, candidates, queries in groups(items, True)}

        splits = partition(entries)
        self.assertEqual(splits, partition(list(reversed(entries))))
        dev, queries = splits["development"]
        gallery, held = splits["held_out_queries"]
        self.assertEqual(dev, queries)
        self.assertEqual((len(dev), len(held)), (8, 4))
        self.assertTrue(dev.isdisjoint(held))
        self.assertEqual(dev | held, gallery)
        self.assertEqual(splits["all"], (gallery, gallery))

    def test_only_other_complete_works_can_compete_for_every_excerpt(self):
        entries = [Entry(i, 0, 0) for i in range(12)]
        n = len(entries)
        _, (_, dev, _), (_, _, held) = groups(entries, True)
        seen = []

        def predict(q, pool):
            original = q % n
            allowed = set(range(n)) if len(pool) == n - 1 else set(dev)
            self.assertIn(original, allowed)
            self.assertEqual(set(pool), allowed - {original})
            seen.append((q, tuple(pool)))
            return {name: (pool[:5], pool[:1] + pool[-4:]) for name in ("default", "sound", "style")}

        scores = measure(entries * 5, predict, entries, 4, splits=True)
        self.assertEqual(len(seen), 5 * (n + len(dev) + len(held)))
        self.assertEqual(scores["all"]["sound"]["ordinary"]["trials"], 48)
        self.assertEqual(scores["development"]["sound"]["diverse"]["always_hit5"], len(dev))
        self.assertEqual(scores["held_out_queries"]["default"]["ordinary"]["queries"], len(held))

    def test_singleton_labels_remain_candidates_but_do_not_lower_the_hit_rate(self):
        entries = [Entry(i, i // 2 if i < 2 else i, 0) for i in range(6)]

        def predict(q, pool):
            self.assertIn(q % 6, (0, 1))
            self.assertEqual(len(pool), 5)
            return {name: (pool, pool) for name in ("default", "sound", "style")}

        result = measure(entries * 5, predict, entries, 4)["all"]["style"]["ordinary"]
        self.assertEqual(result["hit5"]["total"], result["trials"])
        self.assertEqual(result["queries"], 2)

    def test_guitarset_reads_exact_positions_from_the_mic_archive(self):
        blob = io.BytesIO()
        with wave.open(blob, "wb") as wav:
            wav.setparams((1, 1, 5, 0, "NONE", "not compressed"))
            wav.writeframes(bytes(range(100)))
        entry = Entry(0, "rock", ("00", "solo", 0))
        with zipfile.ZipFile(io.BytesIO(), "w", compression=zipfile.ZIP_DEFLATED) as audio:
            audio.writestr("take_mic.wav", blob.getvalue())
            items = list(guitar_inputs(["take"], audio, [entry], 2, [(20, 0), (20, 1)]))
            self.assertEqual(items[0], (entry, blob.getvalue()))
            for (e, clip), start in zip(items[1:], [20, 25], strict=True):
                self.assertEqual(e, entry)
                with wave.open(io.BytesIO(clip), "rb") as wav:
                    self.assertEqual(wav.readframes(20), bytes(range(start, start + 10)))
            with self.assertRaisesRegex(ValueError, "must fit"):
                list(guitar_inputs(["take"], audio, [entry], 2, [(90, 1)]))

    def test_baseline_and_current_compare_the_same_positions_and_order(self):
        entries = [Entry(i, i // 2, 0) for i in range(6)]
        files = [(entry, None) for entry in entries]
        calls = []

        def run(items, collect, executable):
            calls.append((executable, list(items)))

            def predict(_, pool):
                order = pool if executable == "new" else []
                return {name: (order, order) for name in ("default", "sound", "style")}

            return collect(entries * 5, predict)

        with patch("positions.local_entries", return_value=files), \
                patch("positions.inputs", side_effect=lambda *args: iter(files * 5)), \
                patch("positions.with_ranker", side_effect=run):
            result = evaluate(None, starts=[12, 70], executable="new", baseline="old")
        self.assertEqual(calls, [("old", files * 5), ("new", files * 5)])
        self.assertEqual(result["positions"], [
            {"percent": p, "shift_seconds": s} for p in (12, 70) for s in (0, 1)
        ])
        score = result["all"]["sound"]["ordinary"]
        self.assertEqual(score["previous"]["hit5"]["total"], 0)
        self.assertEqual(score["changes"]["hit5"]["gained"], 24)
        by_label = score["label_sensitivity"]["hit5"]
        self.assertEqual(by_label["labels"], 3)
        self.assertEqual(by_label["omit_mean"]["improved"], 3)

    def test_guitarset_uses_another_player_and_excludes_both_tempo_variants(self):
        entries = [Entry(i, i // 2, (player, role, version))
                   for player in ("00", "01") for role in ("solo", "comp")
                   for version in (0, 1) for i in range(6)]
        for cross in (False, True):
            def predict(q, pool):
                seed = entries[q % len(entries)]
                self.assertEqual(len(pool), 5)
                self.assertEqual(len({entries[i].gallery for i in pool}), 1)
                for j in pool:
                    other = entries[j]
                    self.assertNotEqual(other.work, seed.work)
                    self.assertNotEqual(other.gallery[0], seed.gallery[0])
                    self.assertEqual(other.gallery[1] != seed.gallery[1], cross)
                return {name: (pool, pool) for name in ("default", "sound", "style")}

            result = measure(entries * 5, predict, entries, 4, guitarset=True, cross_role=cross)
            # One trial per query and target gallery, with two variants.
            self.assertEqual(result["all"]["style"]["ordinary"]["queries"], 2 * len(entries))
