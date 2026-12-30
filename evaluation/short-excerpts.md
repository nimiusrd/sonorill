# Relative keys in short excerpts and retrieval across works

[日本語](short-excerpts.ja.md) · [Previous evaluation](relative-keys.md) · [Library and CLI guide](../README.md)

> **Archived loop evaluation.** The Apple Loops procedures and figures on this page are historical.
> Exclude those recordings and derivatives from tuning, validation and regression tests.
> Use the [current CC0 loop evaluation](open-loops.md).

We compared `060b00d` with `150627a` on the same audio. Arrows run from old to new except in the table about work IDs.

- **With six seconds of audio**, relative-key errors fell from 155 to 119 in 720 contiguous GuitarSet excerpts. Exact matches rose from 243 to 283. Use the full recording for a global key when possible. With limited reading time, `--check-key` samples separated passages and can abstain.
- **For different pieces**, try `sound` for instrumentation or production, and `style` for timing and dynamics. On one album, another piece by the same artist ranked first for 36/92 queries with `sound`, up from 26/92 with the old default. Listener preferences may differ.

## Six contiguous seconds

For PCM with four or more prominent pitch classes, the [key estimator](../src/tonality.rs) now counts simultaneous minor thirds and perfect fifths per window. For C major versus A minor, it contrasts pairs starting on E and G with pairs on B, G♯ and D. It retains support for A minor when A–C and A–E pairs stand out or detected pitches account for little power.

The profile and cadence retain priority for nearly constant numbers of active pitch classes. Each relative pair receives opposite adjustments, at most ±0.15 per score, tapering from six seconds to zero at eight. Public chroma and `Tonality::from_chroma` are unchanged.

From each of the 360 [GuitarSet 1.1.0](https://zenodo.org/records/3371780) microphone recordings we took six seconds starting at 10% and 55% of its length. The reference is the recording's global `key_mode`, even when local harmony differs. Exact means correct tonic and mode. Relative mistakes switch mode while keeping the key signature. Parallel mistakes switch mode at the same tonic. Unknowns stay in the denominator.

| Input | N | Exact | Relative | Parallel | Other error | Unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 6 s, contiguous | 720 | 243 → 283 | 155 → 119 | 33 → 28 | 185 → 214 | 104 → 76 |
| Major | 480 | 190 → 209 | 55 → 42 | 33 → 28 | 126 → 143 | 76 → 58 |
| Minor | 240 | 53 → 74 | 100 → 77 | 0 → 0 | 59 → 71 | 28 → 18 |
| Reserved players | 240 | 82 → 96 | 60 → 46 | 8 → 9 | 56 → 64 | 34 → 25 |
| Reserved players and sheets | 80 | 22 → 26 | 29 → 21 | 1 → 2 | 18 → 22 | 10 → 9 |
| 4 × 1.5 s | 720 | 378 → 390 | 53 → 54 | 30 → 41 | 168 → 180 | 91 → 55 |
| Two agreeing sets of four slices | 360 | 132 → 143 | 3 → 5 | 5 → 6 | 22 → 19 | 198 → 187 |
| Full recording | 360 | 248 → 248 | 13 → 13 | 19 → 19 | 57 → 57 | 23 → 23 |

- Exact accuracy rose from **33.8% to 39.3%**, with 69 gains and 29 losses. Relative errors fell from **21.5% to 16.5%**. On the same 585 excerpts with estimates from both versions, exact matches rose from 233 to 260 and relative errors fell from 145 to 110. There were 27 relative-to-exact changes and five in reverse.
- Exact matches increased for all six players and all five styles. Accompaniments went from 123 to 154 exact matches, solos from 120 to 129. Relative errors fell from 100 to 67 on accompaniments and from 55 to 52 on solos. The other-error category grew by 29 overall.
- Development used 160 recordings by players 00–03 and validation used 80 more by those players on different sheets. We report the 120 recordings by players 04 and 05 separately, including the subset of 40 on ten reserved sheets. Prior evaluations used this collection and we saw interim aggregates during this work. These splits are not a blind test on new music.
- For the distributed condition we used two disjoint sets of four 1.5 s slices, following [`KeyCheck`](sampling.py). Among 603 inputs classified by both versions, exact matches fell from 370 to 360. Requiring agreement across the two sets of slices accepted 162 → 173 recordings, with 132 → 143 correct.

### Duration and location

We centered two clips of 3–6 s at the quarter points of each recording. For 7, 8 and 10 s we took one clip at the midpoint. The 6 s positions differ from those above. Rows reuse the same recordings.

| Length | All N | Exact | Relative | Reserved players N | Exact | Relative |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 3 s | 720 | 226 → 277 | 74 → 56 | 240 | 73 → 86 | 28 → 20 |
| 4 s | 720 | 255 → 303 | 86 → 65 | 240 | 94 → 108 | 30 → 18 |
| 5 s | 720 | 282 → 346 | 84 → 64 | 240 | 104 → 130 | 32 → 21 |
| 6 s | 720 | 320 → 375 | 90 → 67 | 240 | 117 → 136 | 34 → 25 |
| 7 s | 360 | 152 → 160 | 30 → 31 | 120 | 51 → 51 | 10 → 10 |
| 8 s | 360 | 159 → 159 | 31 → 31 | 120 | 57 → 57 | 9 → 9 |
| 10 s | 360 | 178 → 178 | 41 → 41 | 120 | 62 → 62 | 15 → 15 |

Location mattered even at a fixed duration. Seven seconds had one more relative error, and results at eight seconds and longer were unchanged.

We also changed the WAV sample rate for the original 10% and 55% clips and moved the reference tonic by the corresponding number of semitones. This changes playback speed and effective duration too.

| Input | N | Exact | Relative | Parallel | Other error | Unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Down two semitones | 720 | 254 → 283 | 155 → 133 | 31 → 34 | 184 → 195 | 96 → 75 |
| Up two semitones | 720 | 245 → 284 | 154 → 119 | 33 → 28 | 185 → 214 | 103 → 75 |

### Short loops

We compared the 822 Apple Loops in the [previous evaluation](relative-keys.md) with their key tags. An initial prototype reduced exact matches from 146 to 121 and increased relative mistakes from 53 to 81 on loops shorter than eight seconds. After seeing these totals we grouped likely variants by parent directory and case-folded stem with whitespace, digits, hyphens and underscores removed. We shuffled the 688 sorted families with `random.Random(2026)`. We used the 150 short loops from the first 229 families for further tuning and kept individual examples from the other families out of this step.

| Input | N | Exact | Relative | Parallel | Other error | Unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Under 8 s | 431 | 146 → 155 | 53 → 54 | 20 → 16 | 128 → 132 | 84 → 74 |
| Development subset | 150 | 53 → 60 | 22 → 19 | 6 → 4 | 46 → 47 | 23 → 20 |
| Remaining families | 281 | 93 → 95 | 31 → 35 | 14 → 12 | 82 → 85 | 61 → 54 |
| At least 8 s | 391 | 148 → 148 | 51 → 51 | 11 → 11 | 115 → 115 | 66 → 66 |
| Separate families, center 3 s | 334 | 95 → 104 | 35 → 34 | 7 → 6 | 103 → 106 | 94 → 84 |
| Separate families, center 4 s | 334 | 102 → 106 | 41 → 35 | 8 → 6 | 116 → 118 | 67 → 69 |
| Separate families, center 5 s | 334 | 101 → 105 | 39 → 40 | 9 → 11 | 111 → 113 | 74 → 65 |
| Separate families, center 6 s | 334 | 106 → 112 | 49 → 42 | 7 → 9 | 107 → 110 | 65 → 61 |
| Separate families, center 7 s | 334 | 118 → 110 | 45 → 42 | 8 → 7 | 108 → 115 | 55 → 60 |
| Separate families, center 8 s | 334 | 114 → 114 | 50 → 50 | 10 → 10 | 100 → 100 | 60 → 60 |

Among the 431 short loops, 363 had minor tags. Exact matches rose from 124 to 133 for minor and stayed at 22 for major. Relative errors **increased from 31 to 35** in the remaining families. For an additional check we selected the first recording in each of the 334 families with no member shorter than eight seconds. Centered clips from these families also lost exact matches at seven seconds. The key of an isolated loop can be ambiguous.

### Moving the start by one second

We used 235 local recordings lasting at least 60 s, including vocals, backing tracks and different arrangements. We compared six seconds at 20% and 65% of each track with clips starting one second later. This measures stability. Reference keys are unavailable.

- Of the 470 pairs, 386 → 391 had both estimates and 308 → 296 agreed. For the same 353 pairs available in both versions, switches between relative keys fell from 19 to 15, but all-key agreement fell from 284 to 273. Changes to other keys increased.
- Requiring confidence of at least 0.2 on both clips left 171 shared pairs with 166 → 167 agreements. Confidence has no probability calibration.
- At additional offsets of 28% and 73% on the 165 recordings outside the 70-track development pool, the 234 shared pairs had 5 → 8 relative switches and 188 → 180 agreements. The direction can depend on the start location.
- The new `--check-key 6` matched the [direct analysis of the same four-slice PCM inputs](sampling.py) for all 235 files. When full, contiguous and distributed estimates were all available, 134 of 348 contiguous excerpts and 162 of 348 distributed excerpts agreed with the full-track estimate.

## Searching across works

[Similarity scoring](../src/similarity.rs) now compares [relative amplitude changes across 24 bands and short-lag autocorrelation of onset strength](../src/texture.rs). The `balanced` weights are unchanged. The revised `style` preset emphasizes rhythm and changes in level. The new `sound` preset assigns timbre a weight of 65 out of 100. The estimated key itself does not enter the ranking.

[Evaluation](different.py) excludes every recording of the query work, including alternate performances and arrangements. The analyzer receives audio only. **Artist and style agreement are proxies for similarity.** We did not collect listener judgments.

| Task and preset | Queries | Trials | Top 1 | Hit@5 | P@5 | MAP |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Artist · `balanced` | 92 | 92 | 28.3% → 32.6% | 68.5% → 65.2% | 22.0% → 21.5% | 0.220 → 0.229 |
| Artist · `sound` | 92 | 92 | 28.3% → 39.1% | 68.5% → 71.7% | 22.0% → 24.6% | 0.220 → 0.265 |
| Playing style · `balanced` | 360 | 3,600 | 19.2% → 23.0% | 65.9% → 67.0% | 17.7% → 18.4% | 0.345 → 0.367 |
| Playing style · `style` | 360 | 3,600 | 21.8% → 26.1% | 65.5% → 69.3% | 17.5% → 19.5% | 0.353 → 0.390 |
| Section code · `style` | 320 | 2,560 | 17.9% → 19.1% | 58.1% → 60.0% | 15.6% → 16.5% | 0.232 → 0.241 |
| Other arrangements · `balanced` | 21 | 21 | 33.3% → 42.9% | 52.4% → 61.9% | 10.5% → 15.2% | 0.349 → 0.400 |
| Day or night · `balanced` | 50 | 100 | 49.0% → 48.0% | 100.0% → 100.0% | 50.0% → 50.4% | 0.560 → 0.557 |
| Instrument family · `sound` | 688 | 688 | 67.0% → 75.1% | 88.8% → 92.3% | 61.3% → 71.2% | 0.455 → 0.507 |

The comparison for `sound` uses the old default. Other rows compare presets of the same name. Hit@5 requires at least one relevant recording among the first five. P@5 is the share of those five that are relevant. Average precision sums precision at each relevant rank and divides by all relevant candidates. MAP averages this score. We average galleries within each query before averaging queries equally. Trials without a possible match are skipped. Unranked relevant recordings count as misses.

- **Artist.** One album had 104 works by 21 artists. We used the 92 works with at least one other piece by the same artist as queries, each against 103 alternatives. At rank one, `sound` gained 17 and lost seven. Giving each eligible artist equal weight raised the result from 15.8% to 34.0%. The new default gained at rank one (26 → 30) but lost top-five hits (63 → 60).
- **Playing style.** We grouped tempo and key variants of a numbered GuitarSet exercise as one work. Each query searched two galleries for each of five other players, keeping accompaniment and solo roles separate. Two of 14 candidates matched the style. Top-one hits with `style` rose from 785 to 941.
- **Section code.** We looked for the same suffix on another theme among 40 themes with eight recordings each. The [previous assignment](relative-keys.md) gives 39 candidates per trial. Top-one hits with `style` rose from 458 to 490. These production labels are a weak proxy.
- **Additional checks.** In 33 other arrangements from the same album the default rose from seven to nine hits among 21 eligible queries. They overlap the primary works. For day and night versions of 25 works, the parity of shuffled work index plus version index assigned two mixed galleries. The default did not beat the 50% chance baseline for the same version label on a different work.
- **Instrument family.** Using one loop per family and 11 instrument categories, top-one hits rose from 461 to 517. Giving each category equal weight gave 26.9% → 40.6%. This checks timbre separately from song retrieval.

### Reserved works and players

For local works we shuffled lexicographically sorted work IDs with `random.Random(2026)` and reserved the first third, rounded down. GuitarSet reserved players 04 and 05. Development excluded them on both sides. Rows marked “queries” restrict only the queries and retain the full candidate pool. Rows marked “both sides” also restrict the gallery, changing candidate counts and which queries have a possible hit.

| Task and preset | Queries | Trials | Top 1 | Hit@5 | P@5 | MAP |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Artist queries · `sound` | 30 | 30 | 23.3% → 30.0% | 70.0% → 63.3% | 24.0% → 22.7% | 0.232 → 0.259 |
| Playing style queries · `style` | 120 | 1,200 | 21.9% → 25.6% | 65.6% → 68.4% | 17.5% → 18.8% | 0.353 → 0.384 |
| Section code queries · `style` | 104 | 832 | 18.8% → 17.8% | 60.1% → 62.0% | 16.1% → 16.9% | 0.234 → 0.240 |
| Artist both sides · `sound` | 29 | 29 | 20.7% → 24.1% | 72.4% → 69.0% | 22.1% → 24.8% | 0.320 → 0.335 |
| Playing style both sides · `style` | 120 | 240 | 23.8% → 23.8% | 68.8% → 71.7% | 17.5% → 19.0% | 0.363 → 0.379 |
| Section code both sides · `style` | 104 | 616 | 22.3% → 24.7% | 70.3% → 72.5% | 18.7% → 19.8% | 0.359 → 0.370 |

For reserved artist queries, `sound` got seven → nine top-one hits but 21 → 19 top-five hits. Restricting both sides by player left top-one style accuracy flat. Restricting the section-code queries alone lowered top-one accuracy.

Removing one query label at a time from the full results left gains of 9.0–14.1 percentage points for artist search with `sound` and 3.3–5.8 for playing style with `style`. With rankings fixed, 9,999 shuffles of work-level label blocks gave 95th percentiles of 21 and 658 top-one hits respectively. This checks association with labels. It does not establish the significance of the improvement or how it will transfer to other catalogs.

### Catalogs with several versions of a work

We added 33 alternate arrangements to the 104 tracks and kept the same 92 eligible query tracks. There were 103 other works per query. **Only this table compares raw → grouped counts.** Grouping skips all versions of the query work and keeps the highest-scoring recording of each other work before limiting the result. We applied the same rule to the old ranking offline.

| Preset | Own work first | Distinct other works in five, summed | Top 1 hits | Hit@5 count |
| --- | ---: | ---: | ---: | ---: |
| Old default | 6 → 0 | 424 → 460 | 24 → 24 | 63 → 65 |
| `balanced` | 7 → 0 | 423 → 460 | 25 → 27 | 61 → 63 |
| `sound` | 1 → 0 | 448 → 460 | 33 → 34 | 62 → 62 |
| `style` | 2 → 0 | 426 → 460 | 20 → 20 | 56 → 58 |

For grouped results, the old default to `sound` comparison gave 24 → 34 top-one hits and 65 → 62 top-five hits. Across 137 queries, three presets and six limits, `find_similar_by_work` matched the filtered full ranking in all 2,466 checks. Supply work IDs through `--work-map`. Sonorill does not infer which recordings share a work from filenames.

### Existing retrieval tasks

On the [64 version pairs](key-stability.md) against 190 candidates, the default gained at rank one (39 → 45) and in the top five (52 → 54). Top-one hits went from five to six of six backing tracks, stayed at 17 of 33 other arrangements, and rose from 17 to 22 of 25 night versions. On 235 recordings, finding another 20 s excerpt from the same recording with `segment` improved from 164 to 169 top-one hits. These tasks deliberately retain the query work.

## Reproduce the comparison

For loop tests use the [current procedure](open-loops.md#reproduce-the-comparison).

Use Rust 1.87+ and Python 3.12+. We used Rust 1.98.1 and Python 3.14.7 with their standard libraries. Place the GuitarSet `audio_mono-mic.zip` and `annotation.zip` archives together and run from the repository root.

```sh
base=$(mktemp -d)
git archive 060b00d | tar -x -C "$base"
cargo build --frozen --release --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --example evaluate
old="$base/target/release/examples/evaluate"
cargo build --frozen --release
python3 -B -m unittest discover -s evaluation
python3 -B evaluation/modes.py guitarset /path/to/GuitarSet --baseline "$old"
python3 -B evaluation/modes.py short /path/to/GuitarSet --baseline "$old"
python3 -B evaluation/modes.py short-transposed /path/to/GuitarSet --baseline "$old"
python3 -B evaluation/different.py guitarset /path/to/GuitarSet --splits --permutations 9999 --baseline "$old"
```

Private audio and manifests are not included. Supply uncompressed PCM WAVs and UTF-8 TSV files as described in the [key and retrieval manifest formats](relative-keys.md) and [version pairs](key-stability.md). Keep them outside the repository.

- `local-short` takes `key` and `wav` columns. Every file must be at least eight seconds long.
- `different.py` takes `work`, `label`, `gallery` and `wav`. To pool galleries with `--query-gallery 0`, include each work once in gallery `0` and keep its label the same across versions. The ordinary CLI work map uses only `work` and `wav`.
- Use `--splits` when each split has at least five other works per gallery and some queries with a relevant candidate. Permutation checks require the same works in each scored gallery. Omit `--baseline` to measure the current version alone.

```sh
python3 -B evaluation/modes.py local keys.tsv --baseline "$old"
python3 -B evaluation/modes.py local-short longer.tsv --baseline "$old"
python3 -B evaluation/different.py local works.tsv --splits --permutations 9999 --baseline "$old"
python3 -B evaluation/different.py local mixed.tsv --query-gallery 0 --baseline "$old"
python3 -B evaluation/stability.py pairs.tsv --seconds 6 --baseline "$old"
python3 -B evaluation/sampling.py local pairs.tsv --seconds 6 --cli target/release/sonorill
python3 -B evaluation/versions.py pairs.tsv --baseline "$old"
python3 -B evaluation/versions.py pairs.tsv --sections --baseline "$old"
```
