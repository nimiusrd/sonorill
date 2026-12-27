"""Exercise cross-artist pools, private manifests and paired comparisons."""

from itertools import product
import json
from pathlib import Path
from random import Random
from statistics import mean
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import wave

from album_splits import AlbumSplits
from artist_search import Track, Trial, compare, evaluate, measure, score, shared_neighbors, trials


def tracks():
    return [Track(f"work{i}", f"class{i % 3}", "ab"[i // 6], f"album{i // 2}", f"artist{i}")
            for i in range(12)]


def orders(plan, first=True):
    return [sorted((j for j in range(len(plan)) if j != i), key=lambda j: (j in t.relevant) != first)
            for i, t in enumerate(plan)]


class ArtistSearchTest(unittest.TestCase):
    def test_shared_neighbors_use_only_the_query_pool_and_keep_the_tail(self):
        # Same ranks as the Rust energy-only example, with two excluded
        # tracks that would otherwise occupy the top two positions.
        energy = [64, 63, 66, 67, 68, 69, 70, 59, 58, 57, 64, 64]
        ranking = [sorted((j for j in range(len(energy)) if j != i),
                          key=lambda j: abs(energy[j] - level))
                   for i, level in enumerate(energy)]
        plan = trials(tracks())
        plan[0] = Trial(plan[0].query, set(range(1, 10)), {2})
        self.assertEqual(next(shared_neighbors(plan, ranking)), [2, 1, 3, 4, 5, 6, 7, 8, 9])
        baseline = {"default": ranking}
        result = score(plan, {"discovery": ranking}, baseline, artists={"artist0"}, neighbors=True)
        self.assertEqual(result["profiles"]["discovery_neighbors"]["queries"]["top1"], 1)
        for name in ("neighbors_vs_default", "neighbors_vs_discovery"):
            self.assertEqual(result["changes"][name]["top1"]["difference"], 1)
        with self.assertRaises(ValueError):
            score(plan, baseline, neighbors=True)
        ranking[0] = ranking[0][:3]
        self.assertEqual(next(shared_neighbors(plan, ranking)), [1])

        rng = Random(19)
        plan = [Trial(None, set(range(75)) - {i}, set()) for i in range(75)]
        ranks = [rng.sample(sorted(t.pool), 74) for t in plan]
        for direct, reranked in zip(ranks, shared_neighbors(plan, ranks), strict=True):
            self.assertCountEqual(direct[:48], reranked[:48])
            self.assertEqual(direct[48:], reranked[48:])

    def test_album_split_expectation_matches_exhaustive_search(self):
        # One double and two single albums for the first label.
        # The second label has three hits per gallery.
        layout = [("x", "a", "PP"), ("x", "b", "QR"), ("y", "a", "SST"),
                  ("y", "b", "UVW")]
        entries = []
        for label, side, albums in layout:
            for album in albums:
                i = str(len(entries))
                entries.append(Track(i, label, side, album, i))
        plan = trials(entries)
        splits = AlbumSplits(entries)
        rng = Random(4)
        # Keep one album fixed to count A/B swaps only once.
        variants = []
        for sides in product("ab", repeat=7):
            by_album = dict(zip("PQRSTUVW", ("a", *sides), strict=True))
            trial = [e._replace(gallery=by_album[e.album]) for e in entries]
            if all(sum(e.gallery == "a" and e.label == label for e in trial) == n
                   for label, n in [("x", 2), ("y", 3)]):
                variants.append(trials(trial))
        self.assertEqual(len(variants), 8)
        self.assertEqual(splits.partitions, len(variants))
        for length in (0, 4, 8, len(plan) - 1):
            ranking = [rng.sample(row, length) for row in orders(plan)]
            result = measure(plan, ranking, splits)
            brute = [measure(v, ranking) for v in variants]
            for i, row in enumerate(result):
                for metric, value in row.items():
                    self.assertAlmostEqual(value, mean(v[i][metric] for v in brute))
            report = score(plan, {"default": ranking}, splits=splits)
            self.assertEqual(report["partitions"], len(variants))

    def test_balancing_rejects_mixed_albums_or_unequal_labels(self):
        with self.assertRaisesRegex(ValueError, "one label per album"):
            AlbumSplits(tracks())
        entries = [e._replace(album=e.work) for e in tracks()]
        with self.assertRaisesRegex(ValueError, "equal label counts"):
            AlbumSplits(entries[:-1])

    def test_pool_boundaries_and_exact_chance(self):
        entries = tracks()
        opposite = trials(entries)
        combined = trials(entries, combined=True)
        self.assertEqual(opposite[0].pool, set(range(6, 12)))
        self.assertEqual(opposite[0].relevant, {6, 9})
        self.assertEqual(combined[0].pool, set(range(2, 12)))
        self.assertEqual(combined[0].relevant, {3, 6, 9})
        report = score(opposite, {"default": orders(opposite)})
        self.assertEqual(report["candidates"], [6, 6])
        self.assertEqual(report["relevant"], [2, 2])
        self.assertEqual(report["random"]["queries"]["top1"], 2 / 6)
        result = report["profiles"]["default"]
        self.assertEqual(result["queries"]["map"], 1)
        self.assertEqual(result["queries"]["precision5"], 2 / 5)
        self.assertEqual(result["macro_albums"], result["queries"])
        self.assertEqual(result["sides"]["a"], result["sides"]["b"])

    def test_reject_leaks_and_impossible_task(self):
        for changes in ({"work": "work0"}, {"artist": "artist0"}, {"album": "album0"},
                        {"label": "unmatched"}, {"gallery": "c"}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                entries = tracks()
                entries[7] = entries[7]._replace(**changes)
                trials(entries)
        for entries in ([], tracks()[1:10], [t._replace(label="same") for t in tracks()]):
            with self.assertRaises(ValueError):
                trials(entries)

    def test_fixed_catalog_excludes_all_queries_and_same_album_distractors(self):
        entries = tracks()
        artists = {"artist0", "artist3", "artist5"}
        combined = trials(entries, combined=True)
        plan = trials(entries, combined=True, fixed_queries=artists)
        self.assertEqual(plan[0].pool, {2, 4, 6, 7, 8, 9, 10, 11})
        self.assertEqual(plan[0].relevant, {6, 9})
        ranking = orders(combined)
        # Remove two held-out queries and a track on the same album.
        ranking[0] = [3, 5, 1, 2, 6, 9]
        first = measure(plan, ranking)[0]
        self.assertEqual(first["top1"], 0)
        self.assertAlmostEqual(first["map"], (1 / 2 + 2 / 3) / 2)
        self.assertEqual(score(plan, {"default": ranking}, artists=artists)["query_count"], 3)
        with self.assertRaisesRegex(ValueError, "fixed catalog"):
            evaluate(None, fixed_catalog=True)
        for invalid in (set(), {"absent"}, {"artist0", "artist3", "artist6", "artist9"}):
            with self.assertRaises(ValueError):
                trials(entries, combined=True, fixed_queries=invalid)

    def test_missing_results_are_misses_and_malformed_rankings_fail(self):
        plan = trials(tracks())
        empty = [[] for _ in plan]
        self.assertEqual(measure(plan, empty)[0]["map"], 0)
        only_one_hit = [[next(iter(t.relevant))] for t in plan]
        self.assertEqual(measure(plan, only_one_hit)[0]["map"], 0.5)
        for invalid in (empty[1:], [[1, 1]] * len(plan), [[-1]] * len(plan),
                        [[True]] * len(plan), [[0]] * len(plan), [[len(plan)]] * len(plan)):
            with self.assertRaises(ValueError):
                measure(plan, invalid)

    def test_paired_changes_keep_labels_and_both_sides_together(self):
        plan = trials(tracks())
        old = {"default": orders(plan, False)}
        now = {"default": old["default"], "discovery": orders(plan)}
        report = score(plan, now, old, draws=50)
        changes = report["changes"]
        self.assertEqual(changes["default"]["top1"]["difference"], 0)
        lift = changes["discovery_vs_default"]["top1"]
        self.assertEqual(lift["gained"], len(plan))
        self.assertEqual(lift["lost"], 0)
        self.assertEqual(lift["omit_one_label"], [1, 1])
        self.assertEqual(lift["paired_label_interval_95"], [1, 1])
        self.assertEqual(report, score(plan, now, old, draws=50))
        with self.assertRaises(ValueError):
            score(plan, now, draws=50)
        for invalid in (-1, 1):
            with self.assertRaises(ValueError):
                compare(plan, [], [], invalid)

    def test_label_resampling_preserves_each_groups_size(self):
        entries = tracks()
        for i in (0, 6):
            entries[i] = entries[i]._replace(label="class1")
        plan = trials(entries)
        current = orders(plan)
        previous = [row if t.query.label != "class1" else []
                    for row, t in zip(current, plan, strict=True)]
        old = measure(plan, previous)
        new = measure(plan, current)
        lift = compare(plan, old, new, 1000)["top1"]
        self.assertEqual(lift["difference"], 0.5)
        self.assertEqual(lift["omit_one_label"], [0, 0.75])
        self.assertEqual(lift["paired_label_interval_95"], [0, 1])
        report = score(plan, {"sound": previous})["profiles"]["sound"]
        self.assertAlmostEqual(report["macro_labels"]["top1"], 2 / 3)

    def test_selected_artists_keep_the_entire_gallery(self):
        plan = trials(tracks())
        previous = {"default": orders(plan, False)}
        ranking = orders(plan)
        ranking[0] = [8, 6]
        current = {"default": ranking}
        result = score(plan, current, previous, artists={"artist0"})
        self.assertEqual(result["query_count"], 1)
        self.assertEqual(result["query_labels"], 1)
        self.assertEqual(result["candidates"], [6, 6])
        self.assertEqual(result["relevant"], [2, 2])
        self.assertEqual(result["random"]["queries"]["top1"], 2 / 6)
        self.assertEqual(set(result["profiles"]["default"]["sides"]), {"a"})
        self.assertEqual(result["profiles"]["default"]["queries"]["map"], 0.25)
        self.assertNotIn("omit_one_label", result["changes"]["default"]["top1"])
        selected = score(plan, current, previous, artists={"artist0", "artist1"}, draws=20)
        self.assertEqual(selected["changes"]["default"]["top1"]["difference"], 0.5)
        for unknown in (set(), {"artist1", "missing"}):
            with self.assertRaisesRegex(ValueError, "subset"):
                score(plan, current, artists=unknown)
        with self.assertRaisesRegex(ValueError, "two query labels"):
            score(plan, current, previous, artists={"artist0", "artist3"}, draws=50)
        with self.assertRaisesRegex(ValueError, "no supported profiles"):
            score(plan, {"unknown": ranking})

    def test_private_columns_and_both_passes_are_aligned(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / "input.tsv"
            rows = ["work\tlabel\tgallery\talbum\tartist\twav"]
            for i, entry in enumerate(tracks()):
                path = root / f"private{i}.wav"
                with wave.open(str(path), "wb") as audio:
                    audio.setparams((1, 2, 8000, 0, "NONE", ""))
                    audio.writeframes(bytes([i, 0]) * 8)
                rows.append("\t".join([*entry, path.name]))
            manifest.write_text("\n".join(rows), encoding="utf-8")
            baseline = Path("old")
            current = Path("new")
            with patch("artist_search.analyze") as analyze:
                ranking = {"default": [[] for _ in tracks()]}
                analyze.side_effect = lambda items, **kw: ([e for e, _ in items], [], ranking)
                result = evaluate(manifest, current, baseline, draws=2, fixed_catalog=True,
                                  artists={"artist0", "artist1"})
                self.assertEqual(result["catalog"]["query_count"], 2)
                first, second = analyze.call_args_list
                self.assertEqual(first.args, second.args)
                self.assertEqual(first.kwargs["executable"], baseline)
                self.assertEqual(second.kwargs["executable"], current)
                analyze.side_effect = lambda items, **kw: ([e for e, _ in reversed(items)], [], ranking)
                with self.assertRaisesRegex(ValueError, "order changed"):
                    evaluate(manifest, current)
            self.assertEqual(result["artists"], len(tracks()))
            output = json.dumps(result)
            for value in ("artist1", "album0", "private", "class0", "work0", str(root)):
                self.assertNotIn(value, output)
            (root / "private1.wav").write_bytes((root / "private0.wav").read_bytes())
            with self.assertRaisesRegex(ValueError, "duplicate PCM"):
                evaluate(manifest)
