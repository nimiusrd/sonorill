# Loop accuracy and search by excerpt position

[日本語](loop-accuracy.ja.md) · [Previous evaluation](loop-stability.md) · [CLI and Rust usage](../README.md)

> **Archived loop evaluation.** The Apple Loops procedures and figures on this page are historical.
> Exclude those recordings and derivatives from tuning, validation and regression tests.
> Use the [current CC0 loop evaluation](open-loops.md).

The comparisons below run `74de9f1` → `8395d8d` on the same audio, labels, candidates and search profiles. A single value in a table means both versions agree at the displayed precision.

- **Keys of complete loops** improved from 161 to 207 correct out of 431 loops under eight seconds (37.4% → 48.0%). Moving the seam preserved the output for all 431 loops, including errors and abstentions.
- **Finding another work from a six-second query** improved with the default profile. Hit@5 rose from 59.6% to 61.3% and the standard deviation across all 44 positions fell from 3.81 to 3.01 percentage points. The sound profile also increased average Hit@5 and reduced its spread.

## Accuracy and seam invariance

We used [the same 822 Apple Loops](short-excerpts.md) after removing duplicate PCM. A correct key matches both the tonic and mode in the tag. Relative keys share a key signature, as in C major and A minor. Parallel keys share a tonic, as in C major and C minor. Abstentions stay in the denominator. A tag may describe a key that a short riff or single-note part cannot establish on its own.

| Loops | Count | Exact | Relative error | Parallel error | Other error | Unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Under 8 s | 431 | 161 → 207 | 47 → 15 | 16 → 28 | 144 → 129 | 63 → 52 |
| Minor subset | 363 | 140 → 184 | 45 → 13 | 10 → 23 | 113 → 99 | 55 → 44 |
| Major subset | 68 | 21 → 23 | 2 → 2 | 6 → 5 | 31 → 30 | 8 → 8 |
| Outside development families | 281 | 97 → 122 | 30 → 9 | 11 → 20 | 96 → 93 | 47 → 37 |
| At least 8 s | 391 | 148 → 169 | 46 → 26 | 13 → 15 | 116 → 118 | 68 → 63 |

Each two-second range below eight seconds gained correct keys. The shortest loop lasted two seconds. Each range includes the lower bound and excludes the upper one.

| Duration | Count | Exact | Accuracy | Relative error | Parallel error | Unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2–4 s | 79 | 13 → 22 | 16.5% → 27.8% | 5 → 3 | 7 | 17 → 16 |
| 4–6 s | 180 | 64 → 81 | 35.6% → 45.0% | 28 → 10 | 4 → 12 | 15 |
| 6–8 s | 172 | 84 → 104 | 48.8% → 60.5% | 14 → 2 | 5 → 9 | 31 → 21 |

On short loops, 67 estimates became correct and 21 ceased to match the tag. On the 349 loops where both versions returned a key, 156 → 190 were correct. Of the relative errors, 23 became correct and three correct keys became relative errors. **Most gains came from minor keys. More minor loops were assigned the right tonic but the wrong mode.** Among longer loops, exact major keys fell from 23 to 20 out of 77, while exact minor keys rose from 125 to 149 out of 314.

The development set contains 150 short loops from the same 229 of 688 families as before. On the other 281 loops, 38 became correct and 13 ceased to match the tag. Of the 223 with predictions from both versions, 95 → 110 were correct. We saw aggregate results for these families during prototyping, so this comparison is exploratory.

### What changed

[`Tonality::from_loop`](../src/loops.rs) and `--loop-key` for WAV input keep the existing canonical rotation of a complete cycle. The [key estimator](../src/tonality.rs) uses profiles with more weight on the tonic and drops the cadence adjustment at the arbitrary seam. With four or more prominent pitch classes, it also considers two cues.

- When a pair of relative keys shares a scale explaining over 90% of the chroma, compare how often each tonic is the lowest clear pitch, weighted by window level. As all seven degrees become prominent and more windows contain at least three notes, bass pitches a fourth and fifth above each tonic also contribute.
- If a tonic and flat seventh are present and the two possible thirds together contribute less than 4% of the chroma, give minor a bounded boost. This leaves a dominant seventh chord with a clear major third alone.

[Regression tests](../tests/tonality.rs) cover all twelve tonics, including major sixth and minor seventh chords with the same pitch classes, pentatonic scales and multi-chord examples. Isolated notes and ambiguous sparse inputs can still yield no key.

### Measuring agreement separately

The [rotation check](phase.py) keeps a complete cycle and moves all channels by whole frames. It compares the entire `--loop-key` JSON object with the original at every new starting point. Any change in key, confidence or chroma fails the check. Each loop counts once toward accuracy.

For 431 short loops at eight starts (**3,448 inputs**), each version reproduced its original output at every position. We did not treat abstentions as matching keys. Of 3,017 pairs comparing another start to the original, 2,576 → 2,653 returned keys at both positions. All those pairs agreed. Both were correct in 1,127 → 1,449 pairs. With three starts for all 822 loops, outputs were also unchanged within each version. Exact matches at the original start rose from 309 to 376.

We also tried a cut outside those divisions, one frame past 37% of the frame count rounded down. For all 431 loops, reading that rotation from standard input reproduced the original WAV file output within each version. The original chroma also matched across versions. This guarantee applies to a circular shift of the same PCM. Adding or trimming audio changes the input.

Separately, we halved the amplitude by multiplying each signed 16-bit sample by 32,768 and storing it as signed 32-bit PCM. Both versions retained every key and abstention across all 431 loops. Maximum absolute differences were below 5 × 10⁻¹⁵ for confidence and 4 × 10⁻¹⁶ for each chroma bin.

With ordinary analysis, moving the cut changes the audio itself. In the [same one-second shifts of six-second excerpts](loop-stability.md), estimated keys agreed for 318 of 470 pairs from 235 recordings and 455 of 720 GuitarSet pairs. Both counts match the previous version. Ordinary analysis also retained 158 exact estimates out of 431 at the original loop start. The key scoring rules for ordinary analysis and `Tonality::from_chroma` are unchanged.

## Finding other works

Each excerpt of [the same 104 works](relative-keys.md) searches the other 103 full recordings. The query work, all its versions and all excerpts are excluded as candidates. Relevance means another work by the same artist. We score the 92 queries with a match from nine of the 21 artists. The remaining twelve works stay in the gallery. The ranker never sees artist or relevance labels. This single-album proxy does not measure listener judgments.

For each starting percentage, the [evaluation](positions.py) rounds down to a whole frame and also takes an equal-length excerpt starting one second later. Every position has the same denominator. Empty results count as misses.

- **Top 1** is the fraction of queries whose first result is relevant. **Hit@5** requires at least one relevant result in the first five. **Precision@5** counts all relevant slots out of the five per query.
- **SD** is the population standard deviation of position-specific rates, in percentage points. **Worst** gives the lowest success rate across positions.
- **Flips** count pairs of starts where the same query changes from hit to miss or vice versa. Retaining the same first work is a separate measure. Excerpts overlap and trials are correlated.

### Six-second queries at 24 positions

The starts are 20, 28, 65, 73%, then 10, 40, 55, 82%, then 15, 36, 59, 78%, plus one second after each. Each profile has 92 works × 24 positions = 2,208 trials. Results use ordinary score order unless indicated.

| Condition | Top 1 | Hit@5 | P@5 | Top 1 SD | Hit@5 SD | Worst Hit@5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `balanced` | 24.0% → 25.6% | 59.0% → 60.8% | 21.6% → 22.8% | 3.27 → 2.41 | 3.28 → 2.16 | 53.3% → 56.5% |
| `sound` | 32.1% → 34.1% | 63.4% → 66.8% | 26.3% → 27.7% | 3.93 → 3.62 | 3.33 → 3.04 | 55.4% → 60.9% |
| `style` | 24.2% → 24.4% | 60.9% → 61.1% | 19.0% → 19.4% | 2.27 → 2.47 | 2.69 → 2.72 | 55.4% |

The weakest position with the default `balanced` profile had 49 → 52 hits in 92 searches. For `sound` the minimum rose from 51 to 56. The best positions had 61 → 60 and 64 → 66 hits respectively. With `style`, the mean changed little and variation increased slightly.

These counts pair the same inputs before and after the change. The last two columns compare each work's number of successful searches out of 24.

| Profile and metric | Hits | Gained | Lost | Works gaining hits | Works losing hits |
| --- | ---: | ---: | ---: | ---: | ---: |
| `balanced` · Top 1 | 530 → 566 | 108 | 72 | 27 | 17 |
| `balanced` · Hit@5 | 1,303 → 1,343 | 90 | 50 | 34 | 12 |
| `sound` · Top 1 | 709 → 753 | 185 | 141 | 42 | 22 |
| `sound` · Hit@5 | 1,399 → 1,474 | 165 | 90 | 35 | 21 |

### What changes when the query moves

Always and never refer to Hit@5 for each of the 92 works. Shifting by one second gives 12 × 92 = 1,104 pairs. All unordered pairs from different starting percentages give 24,288 more. The last two columns count pairs retaining the same first result regardless of relevance.

| Condition | Always hit | Never hit | Hit@5 flips, +1 s | Hit@5 flips, other starts | Same first, +1 s | Same first, other starts |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `balanced` | 22 → 24 | 10 | 121 → 103 | 5,088 → 4,840 | 693 → 689 | 6,190 → 6,451 |
| `sound` | 25 → 33 | 7 → 6 | 101 → 82 | 5,124 → 5,012 | 718 → 712 | 6,310 → 6,063 |
| `style` | 29 | 14 | 119 → 116 | 3,910 → 3,808 | 729 → 733 | 11,793 → 11,776 |

We also count changes in the correctness of the first result. To check if the same track wins too often, we report the most first places taken by a single recording and the number of distinct recordings that took first place.

| Condition | Most wins by one track | Distinct firsts | Top 1 flips, +1 s | Top 1 flips, other starts |
| --- | ---: | ---: | ---: | ---: |
| `balanced` | 258 → 233 | 84 → 88 | 116 → 126 | 5,590 → 5,602 |
| `sound` | 159 → 103 | 94 → 96 | 111 → 113 | 5,756 → 6,142 |
| `style` | 1,050 → 1,047 | 67 → 66 | 97 → 95 | 3,058 → 3,070 |

With `balanced` and `sound`, Hit@5 changed less often for both one-second shifts and moves to other positions. The first result switched between correct and incorrect more often in both profiles. Less variation in aggregate accuracy need not preserve the first choice for an individual query.

### By position

Each row covers four starting percentages and the corresponding one-second shifts, for 736 trials. We inspected the last four percentages after choosing the method.

| Condition | Top 1 hits | Hits in top 5 | P@5 | Hit@5 SD | Worst Hit@5 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 20 / 28 / 65 / 73% · `balanced` | 173 → 186 | 438 → 452 | 21.9% → 23.3% | 3.20 → 2.66 | 53.3% → 56.5% |
| 20 / 28 / 65 / 73% · `sound` | 236 → 237 | 456 → 481 | 25.9% → 27.9% | 4.38 → 3.58 | 55.4% → 60.9% |
| 10 / 40 / 55 / 82% · `balanced` | 171 → 185 | 426 → 445 | 21.2% → 22.4% | 2.48 → 1.32 | 54.3% → 58.7% |
| 10 / 40 / 55 / 82% · `sound` | 236 → 257 | 471 → 499 | 26.5% → 27.4% | 2.52 → 1.95 | 58.7% → 65.2% |
| 15 / 36 / 59 / 78% · `balanced` | 186 → 195 | 439 → 446 | 21.8% → 22.9% | 3.74 → 2.16 | 55.4% → 57.6% |
| 15 / 36 / 59 / 78% · `sound` | 237 → 259 | 472 → 494 | 26.4% → 27.7% | 2.17 → 2.81 | 59.8% → 62.0% |

On the last eight positions, `sound` had more hits but the Hit@5 SD increased from 2.17 to 2.81 points.

The [previous evaluation](loop-stability.md) found a gap between 20% and 65% as one group and 28% and 73% as another. The same groups have 368 trials each.

| Condition | Top 1 hits | Hits in top 5 | P@5 |
| --- | ---: | ---: | ---: |
| `balanced` · 20 / 65% | 90 → 94 | 227 → 232 | 22.4% → 23.5% |
| `balanced` · 28 / 73% | 83 → 92 | 211 → 220 | 21.4% → 23.1% |
| `sound` · 20 / 65% | 130 → 129 | 241 → 253 | 26.7% → 29.3% |
| `sound` · 28 / 73% | 106 → 108 | 215 → 228 | 25.0% → 26.6% |

The absolute gap in Hit@5 counts was 16 → 12 for `balanced` and 26 → 25 for `sound`.

### Another 20 positions including the beginning

After choosing the method, we ran another 1,840 six-second searches at 0, 4, 12, 24, 32, 45, 50, 63, 75, 86% and the corresponding one-second shifts. These start percentages are separate from the 24 positions above. The totals across durations also exclude them.

| Condition | Top 1 hits | Hits in top 5 | Hit@5 | P@5 | Hit@5 SD | Worst Hit@5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `balanced` | 453 → 482 | 1,108 → 1,140 | 60.2% → 62.0% | 21.6% → 22.8% | 4.27 → 3.69 | 53.3% → 54.3% |
| `sound` | 594 | 1,202 → 1,224 | 65.3% → 66.5% | 26.0% → 25.9% | 4.90 → 4.16 | 57.6% → 55.4% |
| `style` | 423 → 420 | 1,141 → 1,140 | 62.0% | 19.2% → 19.5% | 2.82 → 2.88 | 54.3% → 55.4% |

Mean Hit@5 increased and SD decreased with both `balanced` and `sound`. At the beginning of each recording, however, `balanced` had 65 → 61 hits out of 92. One second later it had 56 → 59. With `sound`, the worst position fell from 53 to 51 hits.

### All 44 six-second positions

Combining the initial 24 positions with the additional 20 gives 4,048 trials per profile. We recomputed SD from the rates at all 44 positions. The last column counts changes in success across the 2,024 pairs one second apart.

| Profile | Hits in top 5 | Hit@5 | SD | Better / tied / worse positions | Hit@5 flips, +1 s |
| --- | ---: | ---: | ---: | ---: | ---: |
| `balanced` | 2,411 → 2,483 | 59.6% → 61.3% | 3.81 → 3.01 | 29 / 7 / 8 | 233 → 207 |
| `sound` | 2,601 → 2,698 | 64.3% → 66.7% | 4.23 → 3.60 | 31 / 6 / 7 | 187 → 142 |
| `style` | 2,486 → 2,490 | 61.4% → 61.5% | 2.80 → 2.82 | 16 / 17 / 11 | 246 → 242 |

On these same 2,024 pairs, changes in top 1 correctness numbered 243 → 256 with `balanced` and 221 → 213 with `sound`.

### Other lengths

Each starting percentage is paired with the same position plus one second. For 2 and 3 s we used 20, 28, 65, 73%. For 4 s we used 12, 80, 19, 36, 52, 70%. For 5 s we used 8, 23, 43, 69, 84%. For 8 s we used 17, 48, 72, 11, 30, 61%. For 12 s we used 30, 60, 8, 22, 45, 70%. The 86 positions across all lengths give 7,912 trials per profile. Compare SD within each duration.

| Condition | Trials | Top 1 hits | Hits in top 5 | P@5 | Hit@5 SD | Worst Hit@5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 s · `balanced` | 736 | 179 | 427 | 20.5% | 4.28 | 52.2% |
| 2 s · `sound` | 736 | 213 | 447 | 24.7% | 4.12 | 54.3% |
| 3 s · `balanced` | 736 | 171 → 174 | 426 → 445 | 20.8% → 21.8% | 5.67 → 3.48 | 51.1% → 56.5% |
| 3 s · `sound` | 736 | 220 → 222 | 451 → 464 | 25.0% → 25.4% | 3.26 → 3.61 | 55.4% → 58.7% |
| 4 s · `balanced` | 1,104 | 250 → 278 | 662 → 695 | 21.1% → 22.9% | 4.59 → 4.05 | 50.0% → 56.5% |
| 4 s · `sound` | 1,104 | 336 → 354 | 717 → 729 | 26.2% → 26.6% | 2.27 → 2.48 | 59.8% → 60.9% |
| 5 s · `balanced` | 920 | 245 | 559 → 581 | 21.8% → 23.6% | 4.25 → 2.03 | 52.2% → 59.8% |
| 5 s · `sound` | 920 | 348 → 344 | 628 → 642 | 28.5% → 28.7% | 3.79 → 2.27 | 64.1% → 65.2% |
| 8 s · `balanced` | 1,104 | 280 → 305 | 665 → 683 | 21.5% → 22.7% | 2.41 → 2.01 | 57.6% → 58.7% |
| 8 s · `sound` | 1,104 | 352 → 376 | 715 → 741 | 25.8% → 27.0% | 2.82 → 2.63 | 62.0% → 63.0% |
| 12 s · `balanced` | 1,104 | 264 → 281 | 688 → 711 | 22.2% → 23.0% | 3.83 → 3.29 | 55.4% → 58.7% |
| 12 s · `sound` | 1,104 | 381 → 407 | 716 → 758 | 26.9% → 27.7% | 2.92 → 3.32 | 58.7% → 62.0% |

Across all durations, Hit@5 counts rose from 4,730 to 4,885 with `balanced` and from 5,073 to 5,255 with `sound`. With `balanced`, Hit@5 increased and its SD fell for 3, 4, 5, 6, 8 and 12 seconds. Two-second inputs receive no adjustment. With `sound`, Hit@5 SD increased for 3, 4 and 12 seconds. The five-second check after method selection also lost four top 1 hits with `sound`.

### Different queries, galleries and selection methods at the initial 24 six-second positions

| Condition | Trials | Top 1 hits | Hits in top 5 | P@5 | Hit@5 SD | Worst Hit@5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Development only · `balanced` | 1,488 | 322 → 362 | 869 → 927 | 19.3% → 20.9% | 3.89 → 2.94 | 51.6% → 56.5% |
| Development only · `sound` | 1,488 | 442 → 497 | 925 → 983 | 24.2% → 26.5% | 3.67 → 3.28 | 54.8% → 59.7% |
| Reserved queries · `balanced` | 696 | 171 → 178 | 403 → 416 | 22.7% → 23.6% | 6.05 → 5.04 | 41.4% → 44.8% |
| Reserved queries · `sound` | 696 | 219 → 233 | 439 → 468 | 27.2% → 28.1% | 6.41 → 5.89 | 48.3% → 55.2% |
| Diverse · `balanced` | 2,208 | 530 → 566 | 1,302 → 1,365 | 20.8% → 22.1% | 2.81 → 3.10 | 54.3% → 56.5% |
| Diverse · `sound` | 2,208 | 709 → 753 | 1,446 → 1,504 | 26.2% → 27.2% | 2.39 → 2.48 | 58.7% → 63.0% |

For the reserved queries both profiles improved the mean and worst Hit@5 and lowered its SD. With `--diverse`, the number of hits increased but so did the SD.

For development we shuffled the 104 sorted work IDs with `random.Random(2026)` and removed the first 34 from both sides of the search. Of the remaining 70 works, 62 had a match in that smaller pool. We also searched the full pool with the 34 reserved works, scoring the 29 with a relevant candidate. We reviewed some aggregate results during iteration. We also queried those 70 works against the full gallery while comparing prototypes. After choosing the method we inspected the five-second results, the last eight of the initial 24 six-second positions, and all 20 additional positions. These excerpts come from the same recordings. They do not establish performance on new artists.

To check artist concentration, we held the candidates fixed and removed one of the nine artists at a time from the queries at the 24 six-second positions. For `balanced`, the change in Hit@5 ranged from +1.41 to +2.16 percentage points. SD decreased in every run. For `sound`, the change in Hit@5 ranged from +2.79 to +3.92 percentage points. SD decreased in seven of the nine runs.

To limit the influence of artists with many works, we also averaged Hit@5 for the nine artists with equal weights at each position. With `balanced` the mean rose from 36.1% to 37.8% and SD fell from 4.00 to 3.55 points. With `sound` the mean rose from 43.9% to 50.2% and SD rose from 5.31 to 6.11 points.

### Other recordings

| Condition | Trials | Top 1 hits | Hits in top 5 | P@5 | Hit@5 SD | Worst Hit@5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Other arrangements · `balanced` | 336 | 87 | 193 → 188 | 14.6% → 14.5% | 10.44 → 10.31 | 42.9% |
| Other arrangements · `sound` | 336 | 80 → 93 | 180 → 191 | 14.0% → 13.9% | 8.33 → 9.59 | 42.9% → 38.1% |
| Production labels 6 s · `balanced` | 20,480 | 2,686 → 2,672 | 10,084 → 10,200 | 13.0% → 12.8% | 1.54 → 1.17 | 47.3% → 48.8% |
| Production labels 6 s · `sound` | 20,480 | 2,874 → 2,808 | 10,708 → 10,673 | 13.4% → 13.1% | 1.41 → 1.05 | 49.9% → 50.3% |
| Production labels 6 s · `style` | 20,480 | 2,618 → 2,629 | 8,246 → 8,444 | 12.7% → 12.8% | 2.28 → 2.22 | 38.0% → 38.7% |
| Production labels 4 s · `balanced` | 20,480 | 2,769 → 2,734 | 10,702 → 10,661 | 13.3% → 13.2% | 1.87 → 1.67 | 49.8% → 50.3% |
| Production labels 4 s · `sound` | 20,480 | 3,023 → 2,873 | 11,045 → 10,852 | 13.8% → 13.3% | 3.13 → 2.07 | 49.5% → 50.7% |
| Production labels 4 s · `style` | 20,480 | 2,714 → 2,698 | 10,431 → 10,427 | 12.9% → 12.8% | 2.17 → 1.70 | 48.6% → 48.8% |
| GuitarSet · `style` | 28,800 | 6,102 | 18,557 | 17.6% | 0.75 | 63.5% |

- **Other arrangements** include 21 eligible queries among 33 works from the same album. We took six seconds starting at 20, 28, 65, 73, 10, 40, 55, 82% and at one-second offsets. The works overlap with the main collection. With `sound`, hits increased while the worst position fell from nine to eight hits out of 21 and SD increased. With `balanced`, hits fell.
- **Production labels** are an additional proxy. The [40 themes with eight recordings each](relative-keys.md) have production labels shared by different themes. Each recording searches eight galleries of 39 other themes. We took six seconds at 20, 28, 65, 73% and four seconds at 10, 40, 55, 82%, each with one-second offsets. This collection was outside development. Hit@5 SD decreased for all three profiles at both durations. Hits increased for `balanced` and `style` at six seconds, but fell for `sound` at six seconds and all three profiles at four seconds. At four seconds with `sound`, the 12 recordings of at most 48 seconds took first place 508 → 886 times. Duration bias remains a concern.
- **GuitarSet** uses 360 microphone recordings. Each searches two galleries for each of five other players in the same role. Removing both tempo/key variants of the query work leaves 14 candidates with two other works in the same style. The table uses three seconds starting at 10, 30, 55, 70% and at one-second offsets. The recordings last 14.4 to 45.7 seconds, below the threshold for the adjustment. Top 1 and Hit@5 counts were also unchanged across roles at three seconds, in both two-second conditions and within role at four seconds.

### Complete tracks and same-work retrieval

- All rankings matched the baseline for the 104 full recordings and for GuitarSet, including searches between accompaniment and solos. Rankings also matched for instrument-category retrieval with one loop per family across 688 families and 11 categories. These loops last at most 40 seconds.
- All rankings also matched in the [64 alternate-version searches against 190 candidates and the disjoint 20-second queries from 235 recordings](key-stability.md). An additional check used six vocal/backing pairs in both directions. Each search had one designated match among six versions in the other role and the 104 other tracks. Taking three seconds from 20, 28, 65, 73% and one second later gave 96 searches. Hit@5 counts were 37 → 39 with `balanced` and 50 → 55 with `sound`. This is a small same-work test.

### Timbre comparison

The [analyzer](../src/texture.rs) reuses the FFT. Within each window it measures the absolute difference in relative amplitude between each of the 24 bands and its lower neighbor. The lowest band is compared with zero. It weights windows by the fourth root of power and skips silence. Taking the difference before averaging distinguishes peaks that trade places between neighboring bands from peaks that occur together.

[Search features](../src/similarity.rs) cache two profiles and their squared norms once per recording.

1. Smooth adjacent-band contrast across frequency with weights 1, 2, 1 divided by four. Extend the endpoints. Call this profile `E`.
2. With `M` the change over time in the same band, compute `abs(M − E) / (M + E + 0.005)`. This compares how evenly the sound changes in time and frequency even when the amount of change differs.

For each profile, let `D` be the sum of squared differences and `S` the sum of the squared norms. The distance is `2D / (S + D)`, the Tanimoto distance for nonnegative profiles. We floor `S` at 0.0001 and 1 respectively to limit sensitivity to very small differences. Subtract each distance from one to obtain two scores contributing up to 12.5% and 25% of timbre. The original comparison supplies the rest.

- The adjustment is zero for a shorter input of two seconds or less or at least 16 seconds. It rises linearly from 2 to 4 seconds, peaks at 4–8 seconds and fades linearly from 8 to 16 seconds.
- Take the greater of the shorter duration and six seconds. A longer input at most eight times this length gets no adjustment. At least 16 times gets full weight. In between, the weight is linear in the ratio of this length to the longer duration. Two recordings of 48 seconds or less always use the original score.
- We multiply the two weights and skip the adjustment if either recording lacks a measurement. The comparison is symmetric and retains no waveform or sequence of windows.

During prototyping the two distances had different scales. This let short candidates with little or no correction take first place unusually often. We revised the distance and added a [regression test](../tests/similarity.rs) in which the acoustically closer track stays ahead as the other candidate changes length. Key names and confidence do not affect the ranking.

## Reproduction

For loop tests use the [current procedure](open-loops.md#reproduce-the-comparison).

Use Rust 1.87 or newer and Python 3.12 or newer. Both use only their standard libraries. The runs here used Rust 1.98.1 and Python 3.14.7. Place the microphone and annotation archives together as described in the [GuitarSet instructions](README.md). Run the commands from the repository root.

```sh
base=$(mktemp -d)
git archive 74de9f1 | tar -x -C "$base"
cargo build --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --release --frozen
cargo build --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --release --frozen --examples
cargo build --release --frozen
cargo build --release --frozen --examples
python3 -B -m unittest discover -s evaluation
old="$base/target/release"
old_ranker="$old/examples/shortlist"
ranker=target/release/examples/shortlist
guitar=/path/to/GuitarSet
python3 -B evaluation/phase.py guitarset "$guitar" --seconds 6 --baseline "$old/examples/evaluate"
for role in "" "--cross-role"
do
  python3 -B evaluation/positions.py "$guitar" --guitarset $role --seconds 2 --starts 10 30 55 75 --baseline "$old_ranker" --executable "$ranker"
  python3 -B evaluation/positions.py "$guitar" --guitarset $role --seconds 3 --starts 10 30 55 70 --baseline "$old_ranker" --executable "$ranker"
done
python3 -B evaluation/positions.py "$guitar" --guitarset --seconds 4 --starts 10 30 50 63 --baseline "$old_ranker" --executable "$ranker"
python3 -B evaluation/different.py guitarset "$guitar" --splits --baseline "$old/examples/evaluate"
python3 -B evaluation/different.py guitarset "$guitar" --cross-role --baseline "$old/examples/evaluate"
```

For local material, see [key and work manifests](relative-keys.md) and [alternate recordings](key-stability.md). The audio and private manifests are not distributed. The commands illustrate how to repeat the comparisons on another collection.

- `keys.tsv` contains `key` and `wav`. Give a tonic and mode such as `C# minor` and supply one complete cycle per PCM WAV file. By default only loops shorter than eight seconds are included. To group by duration, divide frame count by sample rate and split the manifest into two-second ranges.
- `works.tsv`, `alternate.tsv`, `themes.tsv` and `instruments.tsv` contain `work`, `label`, `gallery` and `wav`. Assign the same work ID to its versions and use at most one recording of a work per gallery. For the themes, use the [previous eight-gallery assignment](relative-keys.md). All excerpts must fit, including the one-second shift.
- `pairs.tsv` contains `group`, `query` and `candidate`. All manifests are UTF-8 TSV files with a header.

```sh
python3 -B evaluation/phase.py loops keys.tsv --include-long --loop-cli target/release/sonorill --baseline-loop-cli "$old/sonorill"
python3 -B evaluation/phase.py loops keys.tsv --divisions 8 --loop-cli target/release/sonorill --baseline-loop-cli "$old/sonorill"
python3 -B evaluation/phase.py loops keys.tsv --baseline "$old/examples/evaluate"
python3 -B evaluation/stability.py pairs.tsv --seconds 6 --starts 20 65 --baseline "$old/examples/evaluate"

compare_positions() {
  python3 -B evaluation/positions.py works.tsv --splits --baseline "$old_ranker" --executable "$ranker" "$@"
}
compare_positions --seconds 6 --starts 20 28 65 73 10 40 55 82 15 36 59 78
compare_positions --seconds 6 --starts 20 28 65 73
compare_positions --seconds 6 --starts 10 40 55 82
compare_positions --seconds 6 --starts 15 36 59 78
compare_positions --seconds 6 --starts 0 4 12 24 32 45 50 63 75 86
compare_positions --seconds 5 --starts 8 23 43 69 84
compare_positions --seconds 4 --starts 12 80 19 36 52 70
compare_positions --seconds 8 --starts 17 48 72 11 30 61
compare_positions --seconds 12 --starts 30 60 8 22 45 70
compare_positions --seconds 3 --starts 20 28 65 73
compare_positions --seconds 2 --starts 20 28 65 73
python3 -B evaluation/positions.py alternate.tsv --seconds 6 --starts 20 28 65 73 10 40 55 82 --baseline "$old_ranker" --executable "$ranker"
python3 -B evaluation/positions.py themes.tsv --seconds 6 --starts 20 28 65 73 --baseline "$old_ranker" --executable "$ranker"
python3 -B evaluation/positions.py themes.tsv --seconds 4 --starts 10 40 55 82 --baseline "$old_ranker" --executable "$ranker"
python3 -B evaluation/different.py local works.tsv --splits --baseline "$old/examples/evaluate"
python3 -B evaluation/different.py local instruments.tsv --baseline "$old/examples/evaluate"
python3 -B evaluation/versions.py pairs.tsv --baseline "$old/examples/evaluate"
python3 -B evaluation/versions.py pairs.tsv --sections --baseline "$old/examples/evaluate"
```

In `positions.py`, `default` refers to `balanced`. `ordinary` is the score order, and `diverse` is a less redundant shortlist. The `counts` array follows the order of `positions`. The script reports `sd` in counts. Divide `hit5.sd` by `queries` and multiply by 100 for the SD in the tables. The denominator for `relevant` is five times as large. Each eligible query/gallery pair contributes once to `queries`, so a query with several galleries can count more than once. Passing a baseline adds `previous` and `changes`.

The paired report also includes `label_sensitivity` to check label imbalance. Here `mean` and `min` are percentages. SD and changes use percentage points. The two `label_mean` summaries weight labels equally at each position. With two or more labels, `omit_mean`, `omit_sd` and `omit_min` give the range of changes and the number of improvements when leaving out one label of queries at a time with fixed galleries.
