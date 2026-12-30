# Parallel keys, alternate arrangements and cross-album retrieval

[日本語](parallel-keys.ja.md) · [Previous evaluation](loop-accuracy.md) · [CLI and Rust API](../README.md)

> **Archived loop evaluation.** The Apple Loops procedures and figures on this page are historical.
> Exclude those recordings and derivatives from tuning, validation and regression tests.
> Use the [current CC0 loop evaluation](open-loops.md).

We ran `032793b` and `78c7530` on the same recordings. Arrows point from the earlier result to the new one. The JSON reports call `balanced` the `default` profile.

- Among the 419 loops with the correct tonic, mode accuracy went from **89.7% to 92.4%**. No tonic or abstention changed. Exact accuracy across all 822 loops including abstentions went from **45.7% to 47.1%**.
- With 64 version pairs and 190 candidates, the previous default ranked 45 matches first in one direction and 39 in reverse. The new default reached 50 and 46. The new `arrangement` profile reached **53 and 52**.
- We report searches on local recordings separately from a test of the timbre comparison on published features. In the feature test with 100 candidates, Sonorill had 177 top-five hits and 68 first-place hits. Standardized Euclidean distance had 161 and 69 respectively.

## Distinguishing major and minor with a fixed tonic

[Key estimation](../src/tonality.rs) first compares the same 24 candidates as before. Parallel keys such as C major and C minor share a tonic. Relative keys such as C major and A minor share a key signature. Only after accepting a key with at least four prominent pitch classes can the estimator reconsider the mode at that tonic. The new evidence must exceed the original gap by at least 0.01. Switching mode cannot raise confidence. Reported chroma and `Tonality::from_chroma` are unchanged.

- **Complete cycles** have no privileged ending. We compare the thirds in the bass and consider the sixths if the thirds are weak or resolved peaks explain little of the power. When both thirds and a flat sixth or seventh occur, we discount a possible major third from the fifth harmonic of the tonic.
- **Ordinary recordings** need unclear thirds, tonic support in both the bass and the overall distribution, and a more prominent tonic near the end. We compare sixths and sevenths across the recording and in its ending, giving the seventh half the weight of the sixth. The adjustment fades in between six and twelve seconds.

### Loop tags and seam stability

We used the [same 822 Apple Loops](loop-accuracy.md), excluding duplicate PCM. Each original contributes only once to accuracy. A short riff or isolated note may provide insufficient evidence for the tagged key.

| Loops | Count | Exact | Parallel errors | Relative errors | Other errors | Unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 822 | 376 → 387 | 43 → 32 | 41 | 247 | 115 |
| Major | 145 | 43 → 44 | 7 → 6 | 13 | 66 | 16 |
| Minor | 677 | 333 → 343 | 36 → 26 | 28 | 181 | 99 |
| Under 8 s | 431 | 207 → 214 | 28 → 21 | 15 | 129 | 52 |
| At least 8 s | 391 | 169 → 173 | 15 → 11 | 26 | 118 | 63 |

Of 21 changed modes, 11 became correct and ten already had an incorrect tonic. No exact hit was lost. All seven gains under eight seconds were minor. Ordinary analysis remained at 306 / 822 on the same material.

We grouped stems within a parent folder, ignoring case, digits, spaces, underscores and hyphens. We sorted the 688 families and shuffled with `Random(2026)`. The first 229 families were used for initial development. Among the remaining 547 recordings, exact hits rose from 251 to 257 and parallel errors fell from 29 to 23. Exact hits on the 281 shorter loops in this group rose from 122 to 125. We inspected aggregates for the remaining families during development.

The [seam check](phase.py) tested three starts on all 822 loops and eight on the 431 shorter loops. Within each version the complete JSON, including key, confidence and chroma, was invariant. Among 3,017 comparisons to the original start for the shorter loops, both ends had a key in 2,653 comparisons and always agreed. Both were correct in 1,449 → 1,498 comparisons.

In a separate check on all 822 loops, we moved the seam by 37% of the frame count rounded down plus one frame, and simultaneously halved the amplitude by scaling 16-bit integers by 32,768 into 32-bit PCM. The updated estimator preserved every key and abstention. Maximum absolute confidence difference was below 5 × 10⁻¹⁵.

### Recorded performances and displaced cuts

For ordinary analysis on 360 [GuitarSet](README.md) microphone recordings, exact matches went from 248 to 251 and parallel errors from 19 to 16, with 23 abstentions. Major improved from 159 to 162 of 240 and minor stayed at 89 of 120. All three gains were in development. The validation set stayed at 51 of 80 and the held-out players at 83 of 120. Trimming a second at both ends gave 235 → 237 hits. Changing playback speed and reference tonic together by two semitones gave 251 → 253 hits going down and 249 → 252 going up.

We cut four bars at a time at annotated downbeats, extending the last phrase to the end of the file. Treating each as a complete cycle yielded 415 → 420 exact hits and 88 → 83 parallel errors over 1,320 phrases. Seven hits were gained and two lost. The first eight bars gave 210 → 213 of 720 hits and the remaining bars 205 → 207 of 600. The recording's global key is a proxy. Individual phrases may be in a different key.

For [one-second displacements](stability.py) on 235 unlabeled recordings, we tested two starts per condition. We took 6 s at 20% and 65%, 10 s at 35% and 75%, 12 s at 10% and 50%, 14 s at 13% and 59%, 16 s at 25% and 58%, 18 s at 2% and 48%, and 20 s at 20% and 65% or 5% and 40%.

- Both sides had a key in 3,067 of 3,760 pairs. Both versions agreed within **2,736 pairs (89.2%)**. No pair gained or lost agreement. Only three of the 7,520 estimates changed mode. Every tonic and abstention stayed fixed.
- With both confidence scores at least 0.5, agreement remained 959 / 960. At cutoffs of 0.05, 0.10 or 0.15 one fewer pair qualified in each case. Conditions reuse recordings, and the two estimates can agree on an incorrect key.
- Six-second GuitarSet excerpts still agreed in 455 of the 596 pairs with two estimates, out of 720 pairs overall.

## What the search compares

The new [`arrangement` profile](../src/similarity.rs) weights timbre, harmony, tempo, rhythm, energy and structure by 5, 40, 5, 10, 5 and 35 respectively. Existing profile weights stay fixed. Ranking uses audio descriptors. Estimated keys, track names, artists and album labels do not enter the score.

1. [Timbre](../src/cepstrum.rs) reuses the 4,096-point power spectrum with 64 triangular filters from 0 to 11,025 Hz. We floor the log energies 80 dB below each window's peak and take orders 1 through 19 of an orthonormal type-II discrete cosine transform. Streaming means and population standard deviations use the fourth root of window power as weight. The constant term is omitted.
2. For each order `j`, we add the squared difference of means to four times the squared difference of standard deviations, then divide by the sum of variances plus `2048 / j`. For the average `d` across 19 orders, `Mfcc::similarity` gives `1 / (1 + 2d)`. When both summaries are available the previous timbre score is multiplied by `0.875 + 0.125 × similarity`.
3. [Pitch movement](../src/contour.rs) uses up to 256 blocks to summarize the strength of 12 pitch classes in 16 equal sections. Each pitch class is centered over time and the result is quantized to signed bytes. Harmony starts from global chroma overlap and rewards matching changes in order. When both recordings have sufficient pitch variation and one constant transposition gives a cosine similarity over 0.5 across all sections, a shifted comparison can recover at most half the score gap.
4. Structure considers correlation of levels in the 16 sections. Nearly flat levels have little influence. The duration difference moderates support from matching changes in level. The extra timing evidence for harmony and structure fades in as the shorter recording grows from 32 to 64 seconds. A clip covering one section of the longer track or less gets no such correction. The effect fades back in over the next section.

Search tables show **first-place / top-five hits**. One or more relevant recordings among the first five count as a top-five hit. Mean reciprocal rank (MRR) averages the reciprocal of the first correct rank, with zero for a missing answer. Results here use ordinary score order.

## Finding another arrangement of the same work

We reused [254 recordings](key-stability.md). There were six vocal/backing pairs, 25 day/night arrangements and 33 other alternate versions. One side of each pair supplied queries. The 64 opposite sides and 126 unpaired recordings supplied the candidates. In reverse we swapped all 64 pairs together, keeping the 126 distractors. Each trial has exactly one designated answer among 190 candidates. Directions reuse recordings.

| Direction | Setting | All 64 | MRR | Other 33 | Day/night 25 | Vocal/backing 6 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Forward | Old `balanced` | 45 / 53 | 0.764 | 16 / 24 | 23 / 23 | 6 / 6 |
| Forward | New `balanced` | 50 / 53 | 0.813 | 21 / 24 | 23 / 23 | 6 / 6 |
| Forward | Old, same weights `arrangement` | 41 / 49 | 0.708 | 20 / 26 | 15 / 17 | 6 / 6 |
| Forward | New `arrangement` | 53 / 58 | 0.864 | 25 / 29 | 22 / 23 | 6 / 6 |
| Forward | New `performance` | 48 / 54 | 0.787 | 24 / 26 | 18 / 22 | 6 / 6 |
| Forward | Duration only | 38 / 51 | 0.682 | 21 / 25 | 11 / 20 | 6 / 6 |
| Reverse | Old `balanced` | 39 / 52 | 0.695 | 11 / 23 | 22 / 23 | 6 / 6 |
| Reverse | New `balanced` | 46 / 52 | 0.772 | 17 / 23 | 23 / 23 | 6 / 6 |
| Reverse | Old, same weights `arrangement` | 40 / 48 | 0.683 | 20 / 23 | 14 / 19 | 6 / 6 |
| Reverse | New `arrangement` | 52 / 55 | 0.838 | 23 / 26 | 23 / 23 | 6 / 6 |
| Reverse | New `performance` | 46 / 51 | 0.760 | 22 / 23 | 18 / 22 | 6 / 6 |
| Reverse | Duration only | 36 / 50 | 0.661 | 21 / 25 | 10 / 19 | 5 / 6 |

The same-weights control applies the new `arrangement` weights to the old engine. Switching from the old default to the new `arrangement` gained nine first-place matches forward and 13 in reverse. One forward match lost first place. Top-five gains were five and three with no losses. On forward day/night queries the new default returned one more correct first match than `arrangement`.

The duration control ranks by shorter duration divided by longer duration. Of the 33 alternate pairs, 25 differ by less than 1%. For the eight differing by at least 1%, duration alone had 0 / 0 hits in both directions. `arrangement` reached 2 / 4 forward and 1 / 1 in reverse, while `performance` reached 3 / 4 forward and 1 / 1 in reverse. Arrangements of unequal length remain difficult. These results apply to the designated pairs, with limited evidence on unrelated cover recordings.

For another section of the same recording we used 235 tracks at least 60 seconds long. Each 20-second query at 20% searched the 20-second clips at 65%. Hits were 168 / 194 → 169 / 196 with `balanced` and 174 / 198 → 179 / 204 with `sound`. Keys agreed on 112 of the 183 jointly estimated pairs in both versions.

### Variants of a theme

A separate collection has 40 themes with eight recordings each. We put all 40 recordings with the same production code in a gallery. Each of the 320 queries searched each of the seven other galleries, with one relevant candidate per search and 2,240 trials overall. Each theme has a different artist, so production choices are informative. The variants can also represent different parts of a work. They need not be independent covers or full arrangements.

| Profile | Old, all 2,240 | New, all 2,240 | Old, 2,138 differing by ≥1% | New, same subset |
| --- | ---: | ---: | ---: | ---: |
| `balanced` | 1,096 / 1,751 | 1,168 / 1,797 | 1,035 / 1,665 | 1,106 / 1,709 |
| `sound` | 1,314 / 1,853 | 1,415 / 1,908 | 1,245 / 1,762 | 1,337 / 1,817 |
| `style` | 534 / 1,254 | 543 / 1,239 | 502 / 1,187 | 496 / 1,168 |
| `performance` | 544 / 1,211 | 538 / 1,198 | 509 / 1,153 | 504 / 1,141 |
| `arrangement` | 614 / 1,281 | 588 / 1,270 | 581 / 1,213 | 548 / 1,200 |
| Duration only | 92 / 411 | 92 / 411 | 41 / 309 | 41 / 309 |

The old `arrangement` row uses the same-weights control.

The default profile gained 109 first-place hits and lost 37, with net gains on 29 themes and losses on seven. For `sound` there were 115 gains and 14 losses, with net gains on 32 themes and a loss on one. Top-five hits for `style` fell. For these variants with shared production, `sound` performed best.

## Searching for other works

We used the [same 104 works](relative-keys.md), 33 alternate recordings and 22 additional works from eight other albums, totaling 159 recordings of 126 works on nine albums. Every version of the query work is excluded. A different work by the same primary artist is relevant. Only queries with an eligible answer contribute to the counts. The expanded galleries add the same 22 works. Most correct matches remain on the original album.

Queries used the whole recording or 16 six-second clips per track, at 20, 28, 65, 73, 10, 40, 55 and 82% and one second later at each position. All candidates are full recordings.

| Query → pool | Expanded | Queries | Candidates | Full `balanced` | Full `sound` | Clips `balanced` |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Main → Main | No | 92 | 103 | 32 / 63 → 34 / 65 | 40 / 68 → 39 / 66 | 371 / 897 → 381 / 924 |
| Main → Main | Yes | 92 | 125 | 30 / 63 → 33 / 64 | 38 / 68 → 38 / 66 | 357 / 885 → 371 / 910 |
| Main → Alternate | No | 89 | 32–33 | 20 / 48 → 21 / 51 | 22 / 52 → 22 / 48 | 386 / 689 → 384 / 695 |
| Main → Alternate | Yes | 89 | 54–55 | 16 / 40 → 17 / 42 | 6 / 38 → 7 / 38 | 239 / 543 → 267 / 555 |
| Alternate → Main | No | 22 | 103 | 7 / 12 → 8 / 15 | 5 / 14 | 77 / 217 → 72 / 222 |
| Alternate → Main | Yes | 22 | 125 | 7 / 12 → 8 / 15 | 5 / 14 | 63 / 213 → 57 / 216 |
| Alternate → Alternate | No | 21 | 32 | 9 / 16 → 10 / 15 | 9 / 14 → 11 / 15 | 87 / 188 → 89 / 188 |
| Alternate → Alternate | Yes | 21 | 54 | 9 / 16 → 10 / 15 | 9 / 14 → 11 / 15 | 76 / 187 → 79 / 187 |

We also alternated whole tracks and the first six-second excerpt across the 104 main candidates, then reversed the assignment. Every full-track query excluded its own work. With `balanced`, excerpts took first place 11 → 19 times out of 208. The 184 searches with a relevant candidate yielded 51 / 113 → 52 / 115 hits.

### Sensitivity to excerpt position

For the main recordings we repeated the six-second search at [44 positions](positions.py), giving 4,048 trials on 92 eligible tracks. We computed the population standard deviation and minimum across position-specific hit rates. A flip means a hit became a miss or vice versa after a one-second shift, out of 2,024 pairs.

| Profile | Rank | Mean | SD (points) | Minimum | Flips |
| --- | --- | ---: | ---: | ---: | ---: |
| `balanced` | First | 25.89% → 26.14% | 2.88 → 3.24 | 20.65% → 18.48% | 256 → 260 |
| `balanced` | Top five | 61.34% → 62.52% | 3.01 → 2.83 | 54.35% → 55.43% | 207 → 227 |
| `sound` | First | 33.28% → 33.35% | 3.78 → 4.02 | 25.00% | 213 → 196 |
| `sound` | Top five | 66.65% → 66.80% | 3.60 → 3.13 | 55.43% → 57.61% | 142 → 168 |
| `style` | First | 23.69% → 23.72% | 3.68 → 3.43 | 14.13% → 16.30% | 201 → 200 |
| `style` | Top five | 61.51% → 61.81% | 2.82 → 2.94 | 55.43% → 54.35% | 242 → 234 |

For `balanced` and `sound`, average and minimum top-five rates rose and top-five spread fell. First-place spread increased and more one-second shifts changed top-five success.

### Excluding the query album

The [cross-album check](albums.py) uses the main and additional works, excluding the query album and work. Even after grouping featured credits under the primary artist, only three queries have an eligible different work by that artist. Searching 124–125 candidates with whole recordings gave `balanced` 0 / 1, `sound` 0 / 2, `style` 0 / 0 → 0 / 2. This is too small to establish a general improvement in same-artist retrieval from audio on different albums.

A separate check groups 16 tracks from four albums into two broad genres, game music and J-pop, and searches for a track of the same genre on a different album. Whole-track searches returned `balanced` 6 / 14 → 7 / 14, `sound` 2 / 13 → 5 / 13, `style` 4 / 13 → 4 / 14. Multiple tracks can qualify. Even a random ranking has an expected top-five hit rate of 83.5%.

### Isolating the timbre comparison across albums

We used a local [FMA](https://github.com/mdeff/fma) metadata archive and [`fma_albums.py`](fma_albums.py). The [Rust adapter](../examples/compare_mfcc.rs) read published means and standard deviations of 19 non-constant MFCCs. This measures `Mfcc::similarity` alone. It does not exercise WAV analysis or full search. Avoid mixing externally computed statistics with Sonorill's own when extraction conventions differ.

- Recordings must be at least 30 seconds long with one-to-one artist names and IDs and unique feature vectors. For each artist, we select one pair with distinct album IDs, normalized album names and track titles. We remove title suffixes starting at brackets. Spelling variants of a song or artist may survive.
- We inspected 2,829 training and 328 validation pairs during development. After fixing the comparison formula we evaluated 338 test pairs in both directions. Each trial has a single positive and 99 or 299 other artists. The query album and matching titles are also excluded from distractors.
- Every method sees the same features and candidates. The standardized baselines divide each coordinate by its population standard deviation across 76,876 eligible training recordings. The Sonorill score uses no such corpus statistics.

| Method | 100 candidates, 676 queries | MRR | 300 candidates, 676 queries | MRR |
| --- | ---: | ---: | ---: | ---: |
| Euclidean | 43 / 126 | 0.140 | 22 / 61 | 0.077 |
| Manhattan | 55 / 145 | 0.166 | 30 / 79 | 0.093 |
| Standardized Euclidean | 69 / 161 | 0.181 | 43 / 84 | 0.109 |
| Standardized Manhattan | 67 / 158 | 0.182 | 38 / 85 | 0.105 |
| Sonorill | 68 / 177 | 0.189 | 39 / 97 | 0.109 |

Against standardized Euclidean distance with 100 candidates, Sonorill gained 31 top-five hits and lost 15. Combining directions for each artist gave 28 net gains and 14 net losses. The top-five advantage also held with 300 candidates. At both sizes, standardized Euclidean distance returned more first-place hits. These controls measure feature distances independently of the previous Sonorill version.

We checked how track selection affected the outcome. With `--draws 10` we kept the same 338 artists and drew pairs and candidate pools using seeds 42 through 51, including the first comparison. There were 2,315 distinct unordered track pairs. The table gives mean counts and ranges across draws of 676 searches. Draws reuse artists and recordings.

| Candidates | Method | Mean first (range) | Mean top five (range) | Mean MRR |
| --- | --- | ---: | ---: | ---: |
| 100 | Standardized Euclidean | 69.7 (63–79) | 167.5 (155–188) | 0.186 |
| 100 | Standardized Manhattan | 67.4 (54–74) | 164.8 (150–184) | 0.184 |
| 100 | Sonorill | 74.1 (61–84) | 177.6 (160–196) | 0.197 |
| 300 | Standardized Euclidean | 42.5 (38–48) | 93.8 (84–111) | 0.113 |
| 300 | Standardized Manhattan | 38.5 (33–48) | 94.1 (85–101) | 0.108 |
| 300 | Sonorill | 46.0 (36–56) | 103.5 (88–117) | 0.121 |

Sonorill returned more top-five hits than standardized Euclidean distance on nine of ten draws with 100 candidates and all ten draws with 300. First-place counts were higher on six draws, tied on two and lower on two with 100 candidates. They were higher on seven and lower on three with 300.

### Effects on other tasks

| Match | Trials | `balanced` | `sound` | `style` |
| --- | ---: | ---: | ---: | ---: |
| Production code across themes | 2,560 | 470 / 1,488 → 476 / 1,530 | 415 / 1,440 → 412 / 1,453 | 519 / 1,581 → 577 / 1,664 |
| Instrument family across loops | 688 | 502 / 637 → 515 / 640 | 508 / 635 → 529 / 636 | 425 / 610 → 425 / 611 |
| GuitarSet, same role and style | 3,600 | 878 / 2,436 → 886 / 2,427 | 756 / 2,346 → 736 / 2,329 | 992 / 2,532 → 977 / 2,521 |
| GuitarSet, other role and same style | 3,600 | 800 / 2,357 → 803 / 2,347 | 636 / 2,145 → 636 / 2,134 | 881 / 2,436 → 872 / 2,417 |

For [different-work retrieval](different.py), 4–5 of 39 other themes, 1–294 of 687 other loop families or two of 14 different GuitarSet progressions were relevant. The default profile gained first-place hits but lost top-five hits on GuitarSet.

The labels approximate relevance. We did not measure agreement with listening judgments. Local recordings and GuitarSet have been used in development and earlier comparisons. Directions, positions and works recur, so the trials are dependent.

### Feature size and comparison time

On this Apple Silicon Mac with Rust 1.98.1, `size_of::<TrackFeatures>()` grew from 1,504 to 1,864 bytes per track. Testing each possible transposition separately was expensive. In `4bfe6f1` we indexed a repeated pitch-class array and shared normalization across all 11 shifts.

Using eight tracks between 70 and 110 seconds long, we repeated the 56 directed comparisons between different tracks for 499,968 pairs per run at default weights. The medians over 12 runs with varying execution order were 91 ns per pair on the old engine, 391 ns before optimization on the new engine and 237 ns after optimization. These local timings include contention from concurrent evaluations. Reading WAV files, extracting features and sorting results were outside the timed region.

Scores and components for all 64 comparisons including self-matches were identical before and after optimization. On 254 recordings and 470 excerpts the [evaluation adapter](../examples/evaluate.rs) also returned identical measurements and rankings under every profile.

## Reproduction

For loop tests use the [current procedure](open-loops.md#reproduce-the-comparison).

Use Rust 1.87 or newer and Python 3.12 or newer, both with their standard libraries. We used Rust 1.98.1 and Python 3.14.7. Set the paths to the [GuitarSet microphone and annotation archives](README.md) and your local `fma_metadata.zip`. Run from the repository root.

```sh
base=$(mktemp -d)
git archive 032793b | tar -x -C "$base"
cargo build --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --release --frozen
cargo build --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --release --examples --frozen
cargo build --release --frozen
cargo build --release --examples --frozen
python3 -B -m unittest discover -s evaluation
old="$base/target/release"
previous="$old/examples/evaluate"
guitar=/path/to/GuitarSet
archive=/path/to/fma_metadata.zip
python3 -B evaluation/modes.py guitarset "$guitar" --baseline "$previous"
python3 -B evaluation/modes.py transposed "$guitar" --baseline "$previous"
python3 -B evaluation/phase.py guitarset "$guitar" --seconds 6 --baseline "$previous"
python3 -B evaluation/phase.py bars "$guitar" --divisions 2 --loop-cli target/release/sonorill --baseline-loop-cli "$old/sonorill"
python3 -B evaluation/different.py guitarset "$guitar" --baseline "$previous"
python3 -B evaluation/different.py guitarset "$guitar" --baseline "$previous" --cross-role
python3 -B evaluation/fma_albums.py "$archive" --split training validation --candidates 100
python3 -B evaluation/fma_albums.py "$archive" --split test --candidates 100 --draws 10
python3 -B evaluation/fma_albums.py "$archive" --split test --candidates 300 --draws 10
```

Local manifests are UTF-8 TSV files with a header. Private recordings and manifests are omitted. Supply integer PCM WAV paths either absolute or relative to each manifest. Labels define eligible pools and correct matches. The similarity function never sees them.

- `keys.tsv` has columns `key` and `wav`. Give a reference like `C# minor` and one complete cycle per recording.
- [`pairs.tsv`](key-stability.md) has `group`, `query` and `candidate`. Put one pair on each row. For unpaired candidates leave the first two columns empty.
- `variants.tsv` has `work`, `label`, `gallery` and `wav`. Each gallery must have one recording for each work. The eight codes from `A1` through `R2` served as galleries and their first letters as labels. `themes.tsv` rearranges the same 320 recordings using the [previous protocol](relative-keys.md). `instruments.tsv` uses one loop per family labeled by instrument and `works.tsv` one main recording per work labeled by artist.
- `albums.tsv` and `genre.tsv` have `work`, `label`, `gallery`, `album` and `wav`. Put originals in `main`, their other versions with matching work IDs in `alternate` and unrelated extra works for both galleries in `shared`. The last two galleries are optional. `genre.tsv` uses just `main` with genre labels. The `other_albums` group draws from `main` and `shared`, excluding the query work and album.
- Avoid duplicate PCM and duplicate works within a gallery. All excerpts must fit, including the one-second shift. In `positions.py`, `sd` gives the standard deviation in counts. Divide by `queries` and multiply by 100 for percentage points.

```sh
python3 -B evaluation/phase.py loops keys.tsv --include-long --divisions 3 --loop-cli target/release/sonorill --baseline-loop-cli "$old/sonorill"
python3 -B evaluation/phase.py loops keys.tsv --divisions 8 --loop-cli target/release/sonorill --baseline-loop-cli "$old/sonorill"
python3 -B evaluation/modes.py local keys.tsv --baseline "$previous"
for settings in "6 20 65" "10 35 75" "12 10 50" "14 13 59" "16 25 58" "18 2 48" "20 20 65" "20 5 40"
do
  printf '%s\n' "$settings" | while read -r seconds first second
  do
    python3 -B evaluation/stability.py pairs.tsv --seconds "$seconds" --starts "$first" "$second" --baseline "$previous"
  done
done
python3 -B evaluation/versions.py pairs.tsv --both --baseline "$previous"
python3 -B evaluation/versions.py pairs.tsv --sections --baseline "$previous"
python3 -B evaluation/variants.py variants.tsv --baseline "$previous"
for source in works.tsv themes.tsv instruments.tsv
do
  python3 -B evaluation/different.py local "$source" --baseline "$previous"
done
for source in albums.tsv genre.tsv
do
  python3 -B evaluation/albums.py "$source" --seconds 6 --starts 20 28 65 73 10 40 55 82 --baseline "$old/examples/shortlist" --executable target/release/examples/shortlist
done
python3 -B evaluation/positions.py works.tsv --seconds 6 --splits --starts 20 28 65 73 10 40 55 82 15 36 59 78 0 4 12 24 32 45 50 63 75 86 --baseline "$old/examples/shortlist" --executable target/release/examples/shortlist
```

To use the `arrangement` weights on the earlier engine, add a comparison example in the temporary copy while keeping its library intact.

```sh
sed 's/SimilarityWeights::ARRANGEMENT/SimilarityWeights { timbre: 5, harmony: 40, tempo: 5, rhythm: 10, energy: 5, structure: 35 }/' examples/evaluate.rs > "$base/examples/equal.rs"
cargo build --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --release --example equal --frozen
python3 -B evaluation/versions.py pairs.tsv --both --baseline "$old/examples/equal"
python3 -B evaluation/variants.py variants.tsv --baseline "$old/examples/equal"
```
