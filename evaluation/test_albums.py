"""Verify the candidate pools before any scores are requested."""

from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from albums import Recording, describe, mixed_lengths, rankings, trials
from different import local_entries
from test_versions import wav


def collection():
    return [Recording(i, i % 3, role, 0) for role in ("main", "alternate") for i in range(7)] + [
        Recording(i + 7, i % 3, "shared", i % 2 + 1) for i in range(6)
    ]


class AlbumTests(unittest.TestCase):
    def test_every_gallery_excludes_all_versions_of_the_query_work_before_ranking(self):
        data = collection()
        rows = list(trials(data))
        names = Counter(row[0] for row in rows)
        self.assertEqual(names["other_albums"], 13)
        self.assertEqual(names["alternate_to_main_mixed"], 7)
        self.assertEqual(len(names), 9)
        for name, query, pool, targets in rows:
            seed = data[query]
            self.assertEqual(len(pool), len({data[j].work for j in pool}))
            for j in pool:
                self.assertNotEqual(seed.work, data[j].work)
                if name == "other_albums":
                    self.assertNotEqual(seed.album, data[j].album)
                    self.assertNotEqual(data[j].gallery, "alternate")
                elif name.endswith("_mixed"):
                    self.assertEqual(len(pool), 12)
                else:
                    self.assertNotEqual(data[j].gallery, "shared")
                    self.assertEqual(len(pool), 6)
            self.assertEqual(targets, {j for j in pool if data[j].label == seed.label})
        stats = describe(rows)
        self.assertEqual(stats["other_albums"]["min_candidates"], 6)
        self.assertEqual(stats["other_albums"]["max_candidates"], 10)
        self.assertEqual(stats["main_to_main"]["queries"], 7)

    def test_an_artist_within_one_album_contributes_no_strict_queries(self):
        data = collection()[:14]
        self.assertNotIn("other_albums", describe(trials(data)))
        for entry in [Recording(99, 2, "alternate", 3), Recording(4, 2, "shared", 2),
                      Recording(98, 0, "unknown", 4)]:
            with self.assertRaises(ValueError):
                list(trials(data + [entry]))
        with self.assertRaisesRegex(ValueError, "five"):
            list(trials(data[:5]))

    def test_full_and_excerpt_candidates_are_identical_and_not_excerpts(self):
        data = collection()
        queries = []

        def predict(query, pool):
            self.assertTrue(all(i < len(data) for i in pool))
            queries.append(query)
            return {k: (pool[:5], pool[:5]) for k in ("default", "style", "sound")}

        plan = list(trials(data))
        result = rankings(data * 5, predict, data, plan, 4)
        self.assertEqual(len(queries), len(plan) * 5)
        self.assertEqual(queries[:5], [n * len(data) for n in range(5)])
        self.assertEqual(len(result["other_albums"]["default", "ordinary"]), 13)
        with self.assertRaisesRegex(ValueError, "unaligned"):
            rankings(data * 4, predict, data, plan, 4)

    def test_album_manifest_rejects_repeated_audio_and_duplicate_works_in_a_gallery(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            wav(folder / "a.wav", 1)
            wav(folder / "b.wav", 2)
            path = folder / "works.tsv"
            header = "work\tlabel\tgallery\talbum\twav\n1\t2\tmain\t3\ta.wav\n"
            path.write_text(header)
            self.assertEqual(local_entries(path, entry_type=Recording)[0][0],
                             Recording("1", "2", "main", "3"))
            for invalid in ("1\t2\tmain\t4\tb.wav", "1\t2\talternate\t3\ta.wav",
                            "1\t2\talternate\t\tb.wav"):
                path.write_text(header + invalid + "\n")
                with self.assertRaises(ValueError):
                    local_entries(path, entry_type=Recording)

    def test_each_mixed_gallery_swaps_lengths_and_omits_both_query_versions(self):
        data = collection()
        n = len(data)
        seen = Counter()

        def predict(i, pool):
            self.assertNotIn(i, pool)
            self.assertNotIn(i + n, pool)
            self.assertEqual(len({j % n for j in pool}), 6)
            seen.update((i, j) for j in pool)
            hits = sorted(pool, reverse=True)[:5]
            return {k: (hits, hits) for k in ("default", "sound", "style")}

        result = mixed_lengths(data, predict)["default"]
        self.assertEqual(result["trials"], 14)
        self.assertEqual(result["short_first"], 14)
        self.assertEqual(result["short_in_five"], 42)
        self.assertEqual(len(seen), 84)
        self.assertEqual(set(seen.values()), {1})
