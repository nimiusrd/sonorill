# Key stability on loops and displaced excerpts, and retrieval across works

[日本語](loop-stability.ja.md) · [Previous comparison](short-excerpts.md) · [CLI and Rust usage](../README.md)

> **Archived loop evaluation.** The Apple Loops procedures and figures on this page are historical.
> Exclude those recordings and derivatives from tuning, validation and regression tests.
> Use the [current CC0 loop evaluation](open-loops.md).

Arrows compare `4bf7b7b` → `5bf8fb7` on the same audio and with the same named preset. **Agreement** requires two estimates with the same tonic and mode. **Correctness** requires a match to the reference label. Two missing keys never count as agreement.

- **For one complete loop**, use `--loop-key`. Moving the seam left the entire output unchanged on all 431 loops. The analyzer returned 368 keys, of which 161 matched their tags.
- **For an excerpt**, use ordinary analysis. Moving a six-second excerpt by one second gave the same key in 296 → 318 of 470 pairs from 235 recordings. For a global key, use the whole recording whenever possible.
- **For a different piece**, `sound` placed another work by the same artist first in 36 → 40 of 92 searches. On GuitarSet, `style` placed a different work of the same style first in 941 → 992 of 3,600 trials matching accompaniment to accompaniment or solo to solo.

## Moving the seam

Of 822 tagged Apple Loops in the [same 688 families](short-excerpts.md#short-loops), 431 lasted less than eight seconds. Their tags included 363 minor and 68 major keys. We moved the leading frames to the end, retaining one complete cycle. Thirds compare the original to rotations by 1/3 and 2/3 of the recording. Quarters compare it to rotations by 1/4, 1/2 and 3/4. Round down to whole frames.

### Ordinary analysis

On short inputs the [key estimator](../src/tonality.rs) uses [pitch windows](../src/spectrum.rs) spaced 512 samples apart instead of 2,048, gradually increases the contribution of weaker peaks and reduces the weight of the ending. These are samples after decimation where applicable. The extra evidence fades from six to eight seconds. Recordings of eight seconds and up use the previous estimator. Reported chroma still uses the original windows.

Repeated pairs from a recording are not independent samples. Shared pairs have both estimates in both versions. Relative switches are changes between a major key and its relative minor, such as C major and A minor, in either direction. Errors against a tag are counted separately.

| Input | Pairs | Both known | Agree | Relative switches | Both correct | Agree on shared pairs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Thirds | 862 | 656 → 690 | 590 → 672 | 14 → 8 | 267 → 299 | 577 → 607 / 620 |
| Remaining families, thirds | 562 | 419 → 428 | 376 → 416 | 11 → 5 | 165 → 174 | 365 → 381 / 390 |
| Quarters | 1,293 | 995 → 1,036 | 919 → 1,016 | 20 → 10 | 423 → 449 | 889 → 922 / 938 |

At the original start, exact matches were 155 → 158, relative errors 54 → 46 and missing keys 74 → 69. Correct minor estimates rose from 133 to 138. Major matches fell from 22 to 20. In the 281 loops outside the original 150-loop development set, agreement improved while correct estimates at the original start fell from 95 to 93.

### Explicit cycle analysis

[`Tonality::from_loop`](../src/loops.rs) starts at the frame with the greatest summed power across channels. Channel values and the following frames break ties. This selects the same sequence even with repeated peaks, wherever the input starts.

We compared the entire JSON output from [`--loop-key`](../src/wav.rs) at three positions on each of 431 loops, for 1,293 inputs. Key, confidence, chroma and labels matched across each rotation. All 736 classified pairs had identical keys. The 126 other pairs came from the 63 loops without an estimate. Against the 431 tags there were 161 exact matches, 47 relative errors, 16 parallel errors and 144 other errors.

This guarantee covers whole-frame rotations of the same PCM. Adding, removing or crossfading audio changes the input. The WAV helper holds one decoded cycle of at most 32 MiB. Regular WAV analysis still streams.

## Moving an excerpt by one second

### Labeled recordings

For longer loops we selected one recording from each of 334 families with no member under eight seconds. For each duration from three to seven seconds we centered the union of the two clips. On 360 GuitarSet microphone recordings we started at 10% and 55% of duration and compared the excerpt with one beginning a second later, or a second earlier if necessary. We used the global `key_mode` label even when the local key might differ.

| Input | Pairs | Both known | Agree | Relative switches | Both correct | Agree on shared pairs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Longer loops | 1,670 | 1,191 → 1,230 | 877 → 941 | 66 → 73 | 411 → 456 | 830 → 851 / 1,080 |
| GuitarSet 2 s | 720 | 411 → 437 | 210 → 221 | 33 → 34 | 81 → 79 | 190 → 192 / 368 |
| GuitarSet 3 s | 720 | 509 → 509 | 310 → 315 | 44 → 33 | 123 → 120 | 278 → 279 / 443 |
| GuitarSet 4 s | 720 | 561 → 554 | 364 → 372 | 41 → 33 | 150 → 159 | 327 → 332 / 480 |
| GuitarSet 5 s | 720 | 582 → 595 | 404 → 411 | 23 → 36 | 193 → 191 | 379 → 373 / 523 |
| GuitarSet 6 s | 720 | 604 → 596 | 440 → 455 | 41 → 34 | 233 → 239 | 408 → 421 / 539 |

For five-second GuitarSet excerpts, agreement on the 523 shared pairs fell from 379 to 373 and relative switches increased. Even at six seconds, agreement for players 04 and 05 stayed at 152 of 240 pairs. For longer loops, 45 more pairs had two correct estimates, but there were seven additional relative switches.

### Checking correctness separately

| GuitarSet | N | Exact | Relative error | Unknown |
| --- | ---: | ---: | ---: | ---: |
| 6 s from 10% and 55% | 720 | 283 → 287 | 119 → 113 | 76 → 80 |
| Major subset | 480 | 209 → 210 | 42 → 44 | 58 → 59 |
| Minor subset | 240 | 74 → 77 | 77 → 69 | 18 → 21 |
| Centered at 25% and 75%, 3 s | 720 | 277 → 263 | 56 → 57 | 162 → 164 |
| Centered at 25% and 75%, 4 s | 720 | 303 → 311 | 65 → 63 | 148 → 132 |
| Centered at 25% and 75%, 5 s | 720 | 346 → 344 | 64 → 71 | 107 → 95 |
| Centered at 25% and 75%, 6 s | 720 | 375 → 373 | 67 → 72 | 77 → 69 |
| Four slices totaling 6 s | 720 | 390 → 375 | 54 → 57 | 55 → 53 |
| Four-slice consensus | 360 | 143 → 137 | 5 → 9 | 187 → 185 |
| Whole recording | 360 | 248 → 248 | 13 → 13 | 23 → 23 |

At 10% and 55%, the six-second estimates gained 27 correct answers and lost 23. Fewer estimates were correct on three-second clips centered at 25% and 75%, and when joining four separate 1.5-second slices. `--check-key 6` compares two sets of four slices, returning a key only on agreement. Centered eight- and ten-second estimates and full recordings stayed unchanged.

### Recordings including vocals and backing tracks

We used 235 tracks lasting at least 60 seconds from the [254-recording version comparison](key-stability.md) and a separate set of 169 more recordings. Each percentage gives an anchor that we compare with a start one second later. No reference keys are available here, so we can measure stability only.

| Set | Length | Starts | Pairs | Both known | Agree | Relative switches | Agree on shared pairs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Main | 3 s | 14% / 81% | 470 | 373 → 380 | 235 → 245 | 24 → 23 | 215 → 219 / 331 |
| Main | 5 s | 35% / 55% | 470 | 386 → 397 | 273 → 292 | 18 → 18 | 259 → 267 / 346 |
| Main | 6 s | 20% / 65% | 470 | 391 → 396 | 296 → 318 | 15 → 11 | 282 → 290 / 354 |
| Main | 6 s | 28% / 73% | 470 | 387 → 389 | 293 → 314 | 13 → 9 | 280 → 290 / 348 |
| Main | 20 s | 20% / 65% | 470 | 374 → 374 | 353 → 353 | 11 → 11 | 353 → 353 / 374 |
| Other | 6 s | 20% / 65% | 338 | 65 → 69 | 38 → 48 | 2 → 2 | 33 → 37 / 48 |
| Other | 6 s | 28% / 73% | 338 | 92 → 104 | 51 → 77 | 3 → 1 | 48 → 56 / 77 |

- At 20% and 65%, requiring both six-second estimates to have confidence at least 0.5 gave 144 agreements in 145 pairs with the new estimator. Only about a third of the 470 pairs passed that filter. Confidence has no probability calibration. Many of the additional recordings also lacked estimates, limiting what we can infer.
- On all 235 files, both keys and confidence values from `--check-key 6` matched direct analysis of the same PCM. Among 348 cases with a full-track estimate and both types of excerpt classified, 137 contiguous and 162 distributed estimates agreed with the full track.

## Searching for other works

The [similarity score](../src/similarity.rs) compares changes across 24 bands both in frequency order and sorted by magnitude. Weak periodicity in both tracks now limits how much onset timing can separate them. For the 16-section level contour, when the shorter recording covers between one and two sections of the longer one, we gradually transfer positional weight to contrast and complexity. See the [preset weights](../README.md#find-similar-tracks). Neither the estimated key label nor its confidence enters the ranking.

[Scoring](different.py) excludes every recording of the query work. Artist and style matches serve as proxies for similarity. We did not collect listener ratings. Only audio enters Rust. The evaluation uses work IDs and labels to filter candidates and measure results.

| Task and preset | Trials | Top 1 | Hit@5 | P@5 | MAP |
| --- | ---: | ---: | ---: | ---: | ---: |
| Artist · `balanced` | 92 | 32.6% → 34.8% | 65.2% → 68.5% | 21.5% → 23.0% | 0.229 → 0.235 |
| Artist · `sound` | 92 | 39.1% → 43.5% | 71.7% → 73.9% | 24.6% → 27.4% | 0.265 → 0.271 |
| Alternate versions added · `sound` | 92 | 37.0% → 37.0% | 67.4% → 71.7% | 23.7% → 26.3% | 0.259 → 0.262 |
| Alternate arrangements only · `sound` | 21 | 38.1% → 42.9% | 71.4% → 66.7% | 18.1% → 16.2% | 0.378 → 0.357 |
| Same role · `balanced` | 3,600 | 23.0% → 24.4% | 67.0% → 67.7% | 18.4% → 18.8% | 0.367 → 0.376 |
| Same role · `style` | 3,600 | 26.1% → 27.6% | 69.3% → 70.3% | 19.5% → 20.3% | 0.390 → 0.403 |
| Opposite roles · `style` | 3,600 | 23.1% → 24.5% | 66.8% → 67.7% | 18.6% → 19.4% | 0.370 → 0.383 |
| Section code · `style` | 2,560 | 19.1% → 20.3% | 60.0% → 61.8% | 16.5% → 17.2% | 0.241 → 0.247 |
| Instrument family · `balanced` | 688 | 70.1% → 73.0% | 91.0% → 92.6% | 64.4% → 66.4% | 0.447 → 0.460 |
| Instrument family · `sound` | 688 | 75.1% → 73.8% | 92.3% → 92.3% | 71.2% → 70.2% | 0.507 → 0.504 |

Hit@5 is the fraction of searches with at least one relevant result in the first five. P@5 is the fraction of those five that are relevant. Average precision sums precision at each relevant rank and divides by the number of relevant candidates. MAP averages that score. We skip trials with no possible match and average galleries within each query before averaging queries. Unranked relevant candidates still count in the denominator.

- **Artist.** One album contained 104 works by 21 artists. For the 92 queries with another piece by the same artist, we searched all 103 alternatives. When adding 33 arrangements we retained the best recording per work. The arrangement-only condition shares works with the primary set, so it is not independent.
- **Playing style.** GuitarSet has 15 numbered exercises after combining tempo and key variants of each exercise. Each of 360 recordings searched two galleries for each of five other players. Two of 14 candidates per trial had the same style. We tested matching roles separately from searching accompaniment against solo and vice versa.
- **Section code.** We used the [previous assignment](relative-keys.md) of eight recordings each for 40 works to check whether another work with the same code ranked highly. For instrument family we used one loop per family and 11 categories across 688 families. Top-one hits with `sound` dropped from 517 to 508.

### Paired gains and losses

| Task and preset | Top 1 hits | Gained / lost | Top 5 hits | Gained / lost |
| --- | ---: | ---: | ---: | ---: |
| Artist · `sound` | 36 → 40 | +10 / −6 | 66 → 68 | +9 / −7 |
| Alternate versions added · `sound` | 34 → 34 | +7 / −7 | 62 → 66 | +11 / −7 |
| Same role · `style` | 941 → 992 | +222 / −171 | 2,495 → 2,532 | +224 / −187 |
| Opposite roles · `style` | 833 → 881 | +221 / −173 | 2,403 → 2,436 | +224 / −191 |

- We kept the previous split, sorting local work IDs, shuffling with `random.Random(2026)` and setting aside the first third, rounded down. On queries from that group against all candidates, `sound` placed a match first in 9 → 13 of 30 cases. Restricting GuitarSet queries to players 04 and 05, `style` rose from 25.6% to 27.6% for matching roles. When restricting candidates to those two players as well and crossing roles, top-one accuracy fell from 51/240 to 46/240.
- With fixed rankings and 9,999 shuffles of labels by work, the 95th percentile of top-one hits was 20 for artist with `sound` and 671 for same-role style with `style`. This checks the association of rankings and labels. We compared multiple variants on these data and inspected subgroup results. We cannot infer the statistical significance of the change or expected accuracy on a new library.

### Short queries against full recordings of other works

The [excerpt comparison](excerpt_search.py) shortens only the query. All excerpts and every recording of the query work are excluded from the gallery. Two starts and the same starts one second later give four trials for each of 92 eligible works. We added the four-second condition after fixing the ordinary similarity formula. It shares the same works and candidates, and we also used it to explore `--diverse` below.

| Duration and starts | Preset | Top 1 / 368 | Hit@5 / 368 | P@5 | Same first / 208 | Retained in five / 1,040 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 4 s 12% / 80% | `balanced` | 79 → 83 | 210 → 213 | 19.3% → 20.4% | 99 → 101 | 678 → 679 |
| 4 s 12% / 80% | `sound` | 117 → 114 | 237 → 235 | 24.6% → 26.4% | 120 → 115 | 719 → 752 |
| 6 s 20% / 65% | `balanced` | 91 → 90 | 219 → 227 | 20.5% → 22.4% | 123 → 124 | 757 → 782 |
| 6 s 20% / 65% | `sound` | 111 → 130 | 240 → 241 | 25.0% → 26.7% | 123 → 137 | 760 → 800 |
| 6 s 28% / 73% | `balanced` | 83 → 83 | 211 → 211 | 20.4% → 21.4% | 125 → 130 | 695 → 730 |
| 6 s 28% / 73% | `sound` | 115 → 106 | 244 → 215 | 24.8% → 25.0% | 127 → 124 | 732 → 787 |
| 12 s 30% / 60% | `balanced` | 74 → 73 | 218 → 221 | 19.2% → 21.3% | 145 → 131 | 796 → 810 |
| 12 s 30% / 60% | `sound` | 104 → 112 | 235 → 231 | 23.4% → 25.2% | 155 → 164 | 820 → 873 |

Same first counts pairs with the same top result after moving the query by one second. Retained in five sums the number of works shared by both top fives. These two columns include all 104 works and two pairs per work, even without a possible artist match. Ranking stability and artist agreement measure different outcomes.

P@5 improved for `balanced` and `sound` in all four conditions. With `sound` at six seconds, the 20% and 65% starts gained 19 top-one hits, while the 28% and 73% starts lost nine top-one and 29 top-five hits. Even in the latter case, the total number of relevant results went from 457 to 460 across all five slots. Fewer queries accounted for more matches.

### Reducing redundancy in the top five

Only this table compares **ordinary → `--diverse` within the new version**. [The comparison](shortlist.py) restricts candidates before either selection. Both modes keep the same first hit. For each subsequent pick, subtract one quarter of the highest similarity to any previous pick from the query score. JSON retains the original score. Gains and losses count searches that acquired or lost a hit.

| Task and preset | Trials | Hit@5, ordinary → diverse | Gained / lost | P@5 |
| --- | ---: | ---: | ---: | ---: |
| Artist · `sound` | 92 | 68 → 70 | +3 / −1 | 27.4% → 26.7% |
| 4 s · `sound` | 368 | 235 → 239 | +14 / −10 | 26.4% → 25.3% |
| 6 s 20% / 65% · `sound` | 368 | 241 → 241 | +14 / −14 | 26.7% → 26.8% |
| 6 s 28% / 73% · `sound` | 368 | 215 → 234 | +27 / −8 | 25.0% → 25.1% |
| 8 s · `sound` | 552 | 363 → 369 | +17 / −11 | 25.9% → 26.2% |
| 12 s · `sound` | 368 | 231 → 239 | +15 / −7 | 25.2% → 25.4% |
| Same role · `style` | 3,600 | 2,532 → 2,648 | +167 / −51 | 20.3% → 20.6% |
| Opposite roles · `style` | 3,600 | 2,436 → 2,500 | +139 / −75 | 19.4% → 19.4% |
| Section code · `style` | 2,560 | 1,581 → 1,601 | +115 / −95 | 17.2% → 17.4% |
| Instrument family · `sound` | 688 | 635 → 635 | +4 / −4 | 70.2% → 69.8% |

Eight-second excerpts use three starts at 17%, 48% and 72% and the same positions one second later. Four, six and twelve seconds use the starts in the preceding table. For matching GuitarSet roles, both hits and the total number of relevant results increased. Across roles, the same 3,486 relevant results covered 64 more searches. For `sound` with whole recordings, hits rose from 68 to 70 but relevant results fell from 126 to 123. Four-second `sound` queries showed the same trade-off. Use ordinary ranking when descending query score matters most.

### Existing retrieval tasks

When the target is another recording of the same piece we keep the query work eligible. For 64 alternate versions among 190 candidates, `balanced` gave 45 → 45 top-one hits and 54 → 53 top-five hits. For disjoint 20-second excerpts from the same 235 recordings, `balanced` gave 166 → 168 top-one hits and 190 → 194 top-five hits. The `segment` preset gave 169 → 170 top-one hits.

## Reproduce the comparison

For loop tests use the [current procedure](open-loops.md#reproduce-the-comparison).

Use Rust 1.87 or newer and Python 3.12 or newer with their standard libraries. We used Rust 1.98.1 and Python 3.14.7. Follow the [GuitarSet setup](README.md) to place the microphone and annotation archives together. Run from the repository root.

```sh
base=$(mktemp -d)
git archive 4bf7b7b | tar -x -C "$base"
cargo build --frozen --release --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --example evaluate
old="$base/target/release/examples/evaluate"
cargo build --frozen --release
cargo build --frozen --release --example evaluate
python3 -B -m unittest discover -s evaluation
guitar=/path/to/GuitarSet
for n in 2 3 4 5 6
do
  python3 -B evaluation/phase.py guitarset "$guitar" --seconds "$n" --baseline "$old"
done
python3 -B evaluation/modes.py guitarset "$guitar" --baseline "$old"
python3 -B evaluation/modes.py short "$guitar" --baseline "$old"
python3 -B evaluation/different.py guitarset "$guitar" --splits --permutations 9999 --baseline "$old"
python3 -B evaluation/different.py guitarset "$guitar" --splits --cross-role --baseline "$old"
python3 -B evaluation/shortlist.py guitarset "$guitar"
python3 -B evaluation/shortlist.py guitarset "$guitar" --cross-role
```

For your own data, use uncompressed PCM WAVs and UTF-8 TSV files in the [key and work formats](relative-keys.md#reproduction) or [version format](key-stability.md). The local recordings and manifests are private. The commands below reproduce the protocol on your files.

- `keys.tsv` and `longer.tsv` contain `key` and `wav`. The latter requires recordings of at least eight seconds. The command with `--loop-cli` compares the new ordinary and loop modes.
- `works.tsv` and `mixed.tsv` contain `work`, `label`, `gallery` and `wav`. Excerpt search takes a single gallery with one recording per work and requires all shifted excerpts to fit. For multiple versions put one representative of every work in gallery `0`.
- `pairs.tsv` contains `group`, `query` and `candidate`. A directory of WAV files also works for `stability.py`.

```sh
python3 -B evaluation/phase.py loops keys.tsv --baseline "$old"
python3 -B evaluation/phase.py loops keys.tsv --divisions 4 --baseline "$old"
python3 -B evaluation/phase.py loops keys.tsv --loop-cli target/release/sonorill --baseline target/release/examples/evaluate
python3 -B evaluation/phase.py adjacent longer.tsv --baseline "$old"
python3 -B evaluation/stability.py pairs.tsv --seconds 6 --starts 20 65 --baseline "$old"
python3 -B evaluation/stability.py pairs.tsv --seconds 6 --starts 28 73 --baseline "$old"
python3 -B evaluation/stability.py pairs.tsv --seconds 3 --starts 14 81 --baseline "$old"
python3 -B evaluation/stability.py pairs.tsv --seconds 5 --starts 35 55 --baseline "$old"
python3 -B evaluation/stability.py pairs.tsv --seconds 20 --baseline "$old"
python3 -B evaluation/sampling.py local pairs.tsv --seconds 6 --cli target/release/sonorill
python3 -B evaluation/different.py local works.tsv --splits --permutations 9999 --baseline "$old"
python3 -B evaluation/different.py local mixed.tsv --splits --query-gallery 0 --baseline "$old"
python3 -B evaluation/excerpt_search.py works.tsv --seconds 4 --starts 12 80 --baseline "$old"
python3 -B evaluation/excerpt_search.py works.tsv --seconds 6 --starts 20 65 --baseline "$old"
python3 -B evaluation/excerpt_search.py works.tsv --seconds 6 --starts 28 73 --baseline "$old"
python3 -B evaluation/excerpt_search.py works.tsv --seconds 12 --starts 30 60 --baseline "$old"
python3 -B evaluation/versions.py pairs.tsv --baseline "$old"
python3 -B evaluation/versions.py pairs.tsv --sections --baseline "$old"
python3 -B evaluation/shortlist.py local works.tsv
python3 -B evaluation/shortlist.py local works.tsv --seconds 4 --starts 12 80
python3 -B evaluation/shortlist.py local works.tsv --seconds 6 --starts 20 65
python3 -B evaluation/shortlist.py local works.tsv --seconds 6 --starts 28 73
python3 -B evaluation/shortlist.py local works.tsv --seconds 8 --starts 17 48 72
python3 -B evaluation/shortlist.py local works.tsv --seconds 12 --starts 30 60
```
