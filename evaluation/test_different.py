"""Checks for retrieval across works, including exact random-ranking expectations."""

from itertools import combinations
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from different import (
    Entry, averages, by_work, chance, evaluate, guitar_labels, held_out, local_entries, metrics,
    other_player, score, shuffled_hits, tempo_only,
)
from test_versions import wav


class DifferentWorkTests(unittest.TestCase):
    def test_pooling_excludes_own_versions_before_truncating_and_uses_the_best_version(self):
        entries = [Entry(i, t, "a") for i, t in enumerate("xxbcde")]
        entries += [Entry(i, entries[i].label, "b") for i in (0, 1, 2)]
        # Query 0 sees its own alternate, two copies of work 2, and only
        # then the matching alternate of work 1 outside the raw top five.
        order = [[6, 8, 2, 3, 4, 7, 5, 1], [6, 0]] + [[] for _ in range(7)]
        works, ranked, raw = by_work(entries, {"s": order}, "a")
        self.assertEqual(ranked["s"][:2], [[2, 3, 4, 1, 5], [0]])
        self.assertEqual(raw["s"], {
            "eligible_queries": 2, "query_work_first": 1, "distinct_other_in_top5": 4,
            "top1_hits": 1, "top5_hits": 1,
        })
        result = score(works, ranked)
        self.assertEqual(result["profiles"]["s"]["queries"]["hit5"], 1)
        self.assertEqual(result["profiles"]["s"]["queries"]["top1"], 0.5)
        with self.assertRaisesRegex(ValueError, "exactly one"):
            by_work(entries, {}, "b")
        with self.assertRaisesRegex(ValueError, "different labels"):
            by_work([*entries, Entry(2, "y", "c")], {}, "a")
        with self.assertRaisesRegex(ValueError, "local"):
            evaluate(None, guitarset=True, query_gallery="a")

    @patch("different.local_entries", return_value=[])
    @patch("different.analyze")
    def test_mixed_gallery_baseline_uses_the_same_works_and_raw_query_count(self, analyze, _):
        entries = [Entry(i, i // 2, g) for g in ("a", "b") for i in range(6)]
        reports = [{"bpm": None} for _ in entries]
        raw = [[i + 6, i ^ 1] for i in range(6)] + [[] for _ in range(6)]
        new = entries, reports, {"sound": raw}
        old = entries, reports, {"default": [[] for _ in entries]}
        analyze.side_effect = [new, old]
        result = evaluate(None, baseline=Path("old"), query_gallery="a")
        self.assertEqual(result["source_recordings"], 12)
        self.assertEqual(result["works"], 6)
        self.assertEqual(result["ungrouped"]["sound"]["query_work_first"], 6)
        self.assertEqual(result["previous_ungrouped"]["default"]["eligible_queries"], 6)
        self.assertEqual(result["top1_changes"]["sound_vs_default"]["gained"], 6)
        self.assertEqual(result["profiles"]["sound"]["queries"]["top1"], 1)

    def test_top_five_changes_count_movement_across_the_cutoff_only(self):
        entries = [Entry(str(i), str(i // 2), "g") for i in range(8)]
        misses = [2, 3, 4, 5, 6]
        old = {"default": [misses + [1], [0] + misses] + [[] for _ in range(6)]}
        new = {"default": [misses[:4] + [1, 6], misses + [0]] + [[] for _ in range(6)]}
        result = score(entries, new, previous=old)
        delta = result["hit5_changes"]["default"]
        self.assertEqual((delta["gained"], delta["lost"], delta["lift"]), (1, 1, 0))
        self.assertEqual(result["top1_changes"]["default"]["gained"], 0)
        self.assertEqual(result["top1_changes"]["default"]["lost"], 1)

    def test_chance_matches_all_possible_relevance_orders(self):
        for n in (5, 7):
            for r in range(1, n + 1):
                observed = averages([
                    metrics([i in hits for i in range(n)], r)
                    for hits in combinations(range(n), r)
                ])
                for name, predicted in chance(n, r).items():
                    self.assertAlmostEqual(observed[name], predicted)

    def test_same_work_excluded_even_in_another_gallery(self):
        entries = [Entry(i, i // 2, g) for g in range(2) for i in range(6)]
        # All rankings contain only the other recording of the same work.
        order = [[(i + 6) % 12] for i in range(12)]
        result = score(entries, {"empty": order})
        self.assertEqual((result["works"], result["trials"]), (6, 24))
        self.assertEqual(result["candidates"], [5, 5])
        self.assertEqual(result["relevant"], [1, 1])
        self.assertEqual(result["profiles"]["empty"]["queries"]["hit5"], 0)
        self.assertEqual(result["profiles"]["random"]["queries"]["top1"], 0.2)

    def test_singletons_are_candidates_and_missing_results_are_misses(self):
        entries = [Entry(i, label, 0) for i, label in enumerate("aaabbc")]
        order = [[1], [2], [0], [], [], []]
        result = score(entries, {"partial": order})
        self.assertEqual((result["eligible_queries"], result["no_match_trials"]), (5, 1))
        profile = result["profiles"]["partial"]
        self.assertEqual(profile["queries"]["top1"], 3 / 5)
        self.assertEqual(profile["macro_labels"]["top1"], 0.5)
        self.assertEqual(profile["queries"]["map"], 3 / 10)
        self.assertAlmostEqual(profile["queries"]["precision5"], 3 / 25)
        low, high = profile["omit_one_label_top1_lift"]
        self.assertAlmostEqual(low, -0.2)
        self.assertAlmostEqual(high, 0.6)
        with self.assertRaisesRegex(ValueError, "no query"):
            score([Entry(i, i, 0) for i in range(6)], {})
        with self.assertRaisesRegex(ValueError, "five"):
            score(entries[:5], {})

    def test_permutation_moves_a_works_labels_together(self):
        # Every work has opposite labels across the two galleries. Shuffling
        # the recordings individually would make some of these pairs match.
        entries = [Entry(i, (i + g) % 2, g) for g in range(2) for i in range(6)]
        pairs = {"sample": [(i, i + 6) for i in range(6)]}
        result = shuffled_hits(entries, pairs, 17)["sample"]
        self.assertEqual(result, {"repeats": 17, "observed": 0, "at_least_observed": 17, "p95": 0})
        with self.assertRaisesRegex(ValueError, "same works"):
            shuffled_hits(entries[:-1], pairs, 17)

    def test_shuffle_recomputes_eligibility_for_singletons(self):
        entries = [Entry(i, label, 0) for i, label in enumerate("aabcde")]
        # After relabeling, a query that used to be a singleton can score.
        order = [[], [], [3], [2], [5], [4]]
        result = score(entries, {"p": order}, permutations=100)
        self.assertEqual(result["eligible_queries"], 2)
        counts = result["shuffled_top1_hits"]["p"]
        self.assertEqual((counts["observed"], counts["p95"]), (0, 2))
        self.assertEqual(result, score(entries, {"p": order}, permutations=100))

    def test_guitar_variants_share_a_work_and_roles_do_not_mix(self):
        rows = guitar_labels([
            "00_BN1-90-C_comp", "01_BN1-132-A_comp", "00_BN2-80-D_comp", "02_BN2-114-F_solo",
        ])
        self.assertEqual(rows[0].work, rows[1].work)
        self.assertEqual(rows[0].label, rows[2].label)
        self.assertNotEqual(rows[0].work, rows[2].work)
        self.assertTrue(other_player(rows[0], rows[1].gallery))
        self.assertFalse(other_player(rows[0], rows[2].gallery))
        self.assertFalse(other_player(rows[0], rows[3].gallery))
        self.assertTrue(other_player(rows[0], rows[3].gallery, cross_role=True))
        self.assertFalse(other_player(rows[0], rows[1].gallery, cross_role=True))
        self.assertFalse(other_player(rows[0], ("00", "solo", 1), cross_role=True))
        with self.assertRaisesRegex(ValueError, "GuitarSet"):
            evaluate(None, cross_role=True)

    def test_missing_tempo_cannot_match(self):
        tempos = [{"bpm": bpm} for bpm in [100, 75, 130, None]]
        self.assertEqual(tempo_only(tempos), [[2, 1], [0, 2], [0, 1], []])

    def test_private_manifest_checks_works_and_pcm(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            manifest = folder / "data.tsv"
            wav(folder / "x.wav", 1)
            wav(folder / "y.wav", 2)
            head = "work\tlabel\tgallery\twav\na\tb\tc\tx.wav\n"
            manifest.write_text(head + "a\tb\td\ty.wav\n")
            self.assertIn((Entry("a", "b", "d"), folder / "y.wav"), local_entries(manifest))
            for row in ("a\tx\tc\ty.wav", "z\tb\td\tx.wav", "z\t\td\ty.wav"):
                manifest.write_text(head + row + "\n")
                with self.assertRaises(ValueError):
                    local_entries(manifest)

    def test_splits_keep_work_variants_together_and_allow_unseen_players(self):
        local = [Entry(str(i), str(i % 2), g) for i in range(24) for g in ("a", "b")]
        held = held_out(local, False)
        self.assertEqual(len(held), 16)
        self.assertTrue(all(i ^ 1 in held for i in held))
        rev = local[::-1]
        self.assertEqual({local[i] for i in held}, {rev[i] for i in held_out(rev, False)})
        players = [Entry("w", "test", (p, "solo", 0)) for p in ("03", "04", "05")]
        self.assertEqual(held_out(players, True), {1, 2})

    def test_only_reserved_queries_and_pools_count_and_missing_hits_are_losses(self):
        entries = [Entry(str(i), str(i // 2), "one") for i in range(8)]
        entries[-1] = Entry("7", "0", "one")
        pool = set(range(6))
        # Same-label candidate 7 is outside the pool, 0 is the query itself.
        old = [[7, 0, 2, 1], [7, 0]] + [[]] * 6
        now = [[7, 1, 2], []] + [[]] * 6
        earlier = {"default": old}
        result = score(entries, {"sound": now}, previous=earlier, query_ids={0, 1}, pool_ids=pool)
        self.assertEqual(result["trials"], 2)
        self.assertEqual(result["candidates"], [5, 5])
        self.assertEqual(result["recordings"], 6)
        self.assertEqual(result["previous_profiles"]["default"]["queries"]["top1"], 0.5)
        self.assertEqual(result["top1_changes"]["sound_vs_default"],
                         {"gained": 1, "lost": 1, "lift": 0.0})
        with self.assertRaisesRegex(ValueError, "complete corpus"):
            score(entries, {"default": now}, permutations=1, query_ids={0})

    @patch("different.local_entries", return_value=[])
    @patch("different.analyze")
    def test_baseline_preserves_alignment_and_does_not_require_new_profile(self, analyze, _):
        entries = [Entry(str(i), str(i % 2), "g") for i in range(30)]
        rows = [{"bpm": None} for _ in entries]
        order = [list(range(30)) for _ in entries]
        current = entries, rows, {"default": order, "sound": order, "arrangement": order}
        old = entries, rows, {"default": order}
        analyze.side_effect = [current, old]
        results = evaluate(None, baseline=Path("old"), splits=True)
        self.assertFalse(results["identical_rankings"])
        self.assertEqual(results["development"]["recordings"], 20)
        self.assertEqual(results["held_out"]["candidates"], [9, 9])
        self.assertEqual(results["held_out_queries"]["candidates"], [29, 29])
        self.assertEqual(results["held_out_queries"]["queries"], 10)
        self.assertEqual(results["top1_changes"]["default"]["omit_one_label_lift"], [0, 0])
        self.assertNotIn("sound", results["previous_profiles"])
        self.assertIn("arrangement", results["profiles"])
        self.assertNotIn("arrangement", results["top1_changes"])
        analyze.side_effect = [current, (entries[::-1], rows, old[2])]
        with self.assertRaisesRegex(ValueError, "order changed"):
            evaluate(None, baseline=Path("old"))
