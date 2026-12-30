# Tonic estimation and retrieval across albums

[日本語](tonic-albums.ja.md) · [Previous evaluation](parallel-keys.md) · [CLI and Rust API](../README.md)

> **Archived loop evaluation.** The Apple Loops procedures and figures on this page are historical.
> Exclude those recordings and derivatives from tuning, validation and regression tests.
> Use the [current CC0 loop evaluation](open-loops.md).

We ran `043544a` and `190b5cf` on the same audio, candidates and scoring rules. We used the evaluation scripts at `176f1f4`. Arrows go from earlier to current.

- **Tonic accuracy** improved from 267 to 275 of 360 GuitarSet recordings and from 419 to 433 of 822 complete loops. Exact keys, including mode, rose from 251 to 256 and from 387 to 399 respectively.
- **Stability** held across all tested loop rotations, including confidence and chroma. The same 6–20 second excerpts gave the same key estimates as before. Moving 30-second excerpts by one second on 600 tracks gave 868 agreements on 899 common pairs in each version.
- **Cross-album retrieval** used 700 local tracks including the redraw, plus 96 others for a balanced genre check. For 270 test queries from 135 artists held out during tuning, the task was to find the other song by the artist among 124–135 candidates. `sound` went from 25 to 36 first-place hits and from 67 to 80 top-five hits. For `balanced` the counts were 21 → 24 and 53 → 54.

## Identifying the tonic

The [key estimator](../src/tonality.rs) gets the tonic right for both an exact key and its parallel key. Given C minor, C major has the right tonic alone. E-flat major is the relative key and has a different tonic. Abstentions stay in the overall denominator.

With four or more prominent pitch classes, each possible tonic gets the same adjustment in both modes. The subsequent mode check, minimum score of 0.5 and minimum lead of 0.01 are unchanged. This leaves the reported chroma and `Tonality::from_chroma` intact.

- **Recordings** give equal weight to global chroma and a normalized distribution of chord roots favoring the end. Multiply the difference from 1/12 by 0.375 and cap the bonus at 0.1. An excerpt can end anywhere in a progression, so the adjustment is zero through 20 seconds and reaches full strength at 26 seconds.
- **Complete loops** favor bass notes supported by the notes of a triad across the cycle. Let `R` be a distribution emphasizing chord roots and `B` the bass distribution, each summing to one. With subscripts in semitones above a candidate, support is `√(B[0] × (2R[0] + R[3] + R[4] + R[7]) / 4)`. Use a quarter of the difference from 1/12, with the bonus capped at 0.0625. The seam has no role. In the major loop profile, the flat seventh now has a weight of 1.25, down from 1.5.

### Agreement with annotations

We used 360 [GuitarSet](README.md) microphone recordings and the [same 822 Apple Loops](parallel-keys.md) with distinct PCM. Each cycle counts once regardless of the number of cuts. Common inputs are those classified by both versions, to separate changes in coverage from changes on matched inputs.

| Input | N | Tonic | Exact | Abstain | Common | Common tonic | Common exact |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Recordings | 360 | 267 → 275 | 251 → 256 | 23 → 20 | 327 | 263 → 266 | 247 |
| Major recordings | 240 | 178 → 182 | 162 → 163 | 14 → 13 | 220 | 176 → 178 | 160 → 159 |
| Minor recordings | 120 | 89 → 93 | 89 → 93 | 9 → 7 | 107 | 87 → 88 | 87 → 88 |
| Loops | 822 | 419 → 433 | 387 → 399 | 115 → 106 | 685 | 411 → 413 | 380 → 381 |
| Major loops | 145 | 50 → 56 | 44 → 49 | 16 | 125 | 49 → 53 | 43 → 46 |
| Minor loops | 677 | 369 → 377 | 343 → 350 | 99 → 90 | 560 | 362 → 360 | 337 → 335 |
| Under 8 s | 431 | 235 → 240 | 214 → 217 | 52 → 49 | 368 | 231 → 233 | 210 → 211 |
| At least 8 s | 391 | 184 → 193 | 173 → 182 | 63 → 57 | 317 | 180 | 170 |

On full recordings, 14 tonics became correct and six became incorrect. The counts on loops were 26 and 12. Some of the overall gain came from fewer abstentions. Parallel-key errors rose from 16 to 19 on recordings and from 32 to 34 on loops. Relative-key errors stayed at 41 on loops overall and rose from 15 to 19 below eight seconds.

The number of loops with confidence at least 0.5 rose from 334 to 375. In that subset 224 → 248 had the right tonic (67.1% → 66.1%) and 208 → 228 were exact (62.3% → 60.8%). Coverage rose while conditional accuracy fell. Confidence is not a probability of correctness.

Loop hits stayed level on the inputs with confidence at least 0.5 in both versions. The next four rows keep equal counts from the top of each version’s confidence ranking. Counts use the full set including abstentions, rounded down. Selected inputs can differ between versions.

| Selection | Recordings | Tonic | Exact | Loops | Tonic | Exact |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Both ≥ 0.5 | 146 | 139 | 134 | 323 | 215 | 200 |
| Earlier count at 0.5 | 162 | 154 → 153 | 149 → 145 | 334 | 224 → 228 | 208 → 210 |
| Top 25% | 90 | 87 | 84 | 205 | 138 → 140 | 128 → 130 |
| Top 50% | 180 | 170 | 163 → 160 | 411 | 273 → 270 | 252 → 249 |
| Top 75% | 270 | 238 → 236 | 226 → 223 | 616 | 375 | 348 → 347 |

Running all 822 loops as ordinary recordings gave 333 → 331 correct tonics and 306 → 305 exact keys. Use `--loop-key` for material without a meaningful ending.

On the existing GuitarSet splits of 160 development recordings, 80 with other progressions and 120 by other players, tonic counts were 124 → 129, 55 → 57 and 88 → 89. Exact counts were 117 → 121, 51 → 53 and 83 → 82. We grouped the loops into 688 families by filename [as before](parallel-keys.md). On the 547 loops outside the first 229 families, tonic hits were 280 → 285 and exact keys 257 → 262. Weighting all families equally gave 51.0% → 52.9% tonic accuracy. We saw aggregate results on these corpora during development. These values do not establish accuracy on unseen music.

### Cuts, transposition and gain

| Input | N | Tonic | Exact | Abstain | Common | Common tonic | Common exact |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Trim 1 s at both ends | 360 | 253 → 256 | 237 | 27 → 23 | 324 | 251 → 249 | 235 → 233 |
| Recordings, -2 semitones | 360 | 270 → 278 | 253 → 259 | 20 → 21 | 329 | 268 → 274 | 251 → 255 |
| Recordings, +2 semitones | 360 | 268 → 271 | 252 → 254 | 21 → 25 | 328 | 265 → 266 | 249 |
| Loops, -2 semitones | 822 | 421 → 430 | 383 → 391 | 110 → 96 | 689 | 411 → 414 | 373 → 377 |
| Loops, +2 semitones | 822 | 413 → 425 | 385 → 394 | 120 → 106 | 679 | 403 → 406 | 375 → 377 |
| 4 bars | 1,320 | 503 → 525 | 420 → 438 | 161 → 134 | 1,103 | 488 → 489 | 409 → 411 |
| 4 bars, offset 2 | 960 | 358 → 366 | 315 → 323 | 126 → 104 | 792 | 340 → 336 | 299 → 296 |
| 8 bars | 600 | 314 → 320 | 289 → 295 | 64 → 47 | 514 | 303 → 304 | 278 → 279 |

On the original loops, errors a perfect fourth or fifth above the reference fell from 137 to 129. For loops under eight seconds alone, tonic hits were 237 → 236 at −2 semitones and 237 → 238 at +2.

For transposition we multiplied the sample rate by `2^(semitones/12)`, rounded to a whole Hz and shifted the reference. This changes tempo and duration too. For the bar tests we cut complete phrases at GuitarSet downbeats and passed each as a cycle. The final bar includes any tail to the end of the recording. A recording's global key is a proxy for a local phrase. Starting two bars later, tonic hits fell from 340 to 336 on the 792 phrases classified in both versions.

The [rotation check](phase.py) used three starts for all 822 loops, eight for the 431 under eight seconds and two per bar excerpt. In both versions, every cut of a loop gave the same complete CLI output. Of 3,017 comparisons under eight seconds, all 2,674 with two keys agreed in the current version. We also halved the amplitude exactly and rotated by `floor(0.37 × frames) + 1` frames at the same time. On all 822 loops the current `Tonality::from_loop` returned the original key or abstention. The largest absolute confidence change was below 4 × 10⁻¹⁵.

### Moving an ordinary excerpt by one second

The [stability check](stability.py) counts pairs with matching tonic and mode when the start moves one second and duration stays fixed. The denominator is the number with two keys. Common pairs require a key at both starts in both versions. The check works on unlabeled audio and can count consistent mistakes as agreements.

| Input | Pairs | Earlier | Current | Common | Common agreements |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous 235, 6–20 s | 3,760 | 2,736 / 3,067 | 2,736 / 3,067 | 3,067 | 2,736 |
| Previous 235, 30 s | 470 | 374 / 401 | 375 / 393 | 368 | 349 → 353 |
| Development 190, 30 s | 380 | 280 / 301 | 294 / 306 | 275 | 264 → 267 |
| Validation 140, 30 s | 280 | 224 / 231 | 225 / 236 | 216 | 210 → 208 |
| Test 270, 30 s | 540 | 422 / 439 | 431 / 450 | 408 | 394 → 393 |

The eight 6–20 second conditions follow the [previous evaluation](parallel-keys.md). Keys and confidence were identical between versions on all 7,520 inputs. Both versions agreed across offsets on 959 of 960 pairs with both confidences at least 0.5. On six-second GuitarSet excerpts both versions returned two keys on 596 of 720 pairs and agreed on 455 of those.

The 30-second trials start at 10% and 45% of each track. On the 600 development, validation and test recordings in the cross-album study, **both versions agreed on 868 of 899 common pairs (96.6%)**. Ten changed to agreement and ten to disagreement. There were 344 → 428 pairs with confidence at least 0.5 at both starts. All of these agreed in their respective versions.

For the 270 test tracks alone there were four gains and five losses on the 408 common pairs. Together with the previous 235 recordings there were 743 → 746 agreements on 776 common pairs. All 303 earlier and 370 current pairs with both confidences at least 0.5 agreed across offsets.

## What makes two tracks sound similar?

The [cepstral analysis](../src/cepstrum.rs) uses the existing 19 mel-frequency cepstral coefficients (MFCCs) to measure how nearby orders vary together. The same windows and weights used for means and variances update 51 covariances in one pass, between orders one to three apart. This requires no additional FFT or sample storage. Add one to each variance to suppress nearly constant orders, multiply the resulting correlations by 127 and round to signed bytes.

[Pair scoring](../src/similarity.rs) keeps the previous timbre formula when the shorter track lasts at most 32 seconds. From 32 to 64 seconds the blend shifts to the weights below. This transition stays off for excerpts at most 1/16 of the longer recording, then fades back in up to 1/8. Missing correlations keep the previous formula.

| Timbre component | Weight | Comparison |
| --- | ---: | --- |
| Spectral balance | 12.5% | Existing base score |
| Spectral envelope | 50% | For order `j`, let `e` be the sum of squared differences between means and between standard deviations. Let `s` be the sum of variances plus `512/j`. Average `e/(s + e/2)` to obtain `d` and use `1/(1 + 4d)`. This bounds the influence of a few outlying orders. |
| Correlations of nearby orders | 37.5% | With `D` the sum of squared differences between quantized correlations, use `1/(1 + D/(16 × 127²))`. |

Profile weights are unchanged. `balanced` appears as `default` in evaluation JSON. `sound` puts 75% on timbre and ignores tempo. Neither the estimated key nor file tags enter similarity. `Mfcc::similarity` keeps its earlier behavior for imported statistics. When constructing a Rust `Texture` with an explicit list of fields, add `mfcc_correlations: None`.

We timed these runs after the other evaluations finished. On this release build a `TrackFeatures` value took 1,864 → 1,912 bytes. Using the eight shortest development tracks (about 749 seconds total), we repeated 56 ordered pairs for 499,968 comparisons per run, alternating version order over 14 runs. Median time per `balanced` comparison was 0.129 → 0.133 μs. Median times for four runs analyzing all eight WAVs from memory were 1.98 → 1.94 s. Times depend on the machine and other activity.

## Retrieving a different work on another album

In the last evaluation just three queries had another work by the same primary artist on a different album. This time we decoded local stereo FLAC files to 44.1 kHz, 16-bit integer PCM WAV and ran complete recordings through the Rust analyzer. All features came from the audio.

| Split | Tracks | Artists | Albums | Hours |
| --- | ---: | ---: | ---: | ---: |
| Development | 190 | 95 | 100 | 13.0 |
| Validation | 140 | 70 | 53 | 10.6 |
| Test | 270 | 135 | 125 | 18.8 |
| Redraw | 100 | 50 | 88 | 7.0 |

Albums are grouped by normalized title, so different releases with identical titles can merge.

### Choosing tracks and defining relevance

Each query has one target with the same artist credit, a different title and a different album. This is a proxy for related vocals or arrangements. It cannot measure listener preference or reliably resolve aliases, collaborations, covers and tagging errors. These FLAC files contained no reference keys, so they do not count toward tonic accuracy.

1. We selected tracks lasting 75–480 seconds with one artist, title and album tag each. We applied Unicode NFKC normalization, case folding and alphanumeric matching, retaining non-Latin scripts. We stripped common qualifiers and feature credits from titles, disc numbers and some reissue suffixes from albums, and excluded explicit karaoke, remix and similar versions. Within a pair neither title could start with the other. Both the normalized album name and parent directory had to differ.
2. We selected two tracks per artist and randomly assigned them to sides A and B. We placed artists with fewer album and directory options first. The development, validation and test sets are disjoint by normalized title, artist, album, parent directory and PCM. The split used seed 2026. We chose coefficients with the development and validation sets and froze them before scoring the test set.
3. For 50 test artists we drew two other songs each, disjoint from the original 600. We used seed 2027 and preferred pairs with two previously unused albums when possible. This added 29 albums. The redraw tests sensitivity to track selection and does not add independent artists.
4. These sets span 700 tracks, 300 artists, 307 albums and about 49.4 hours. Decoded PCM matched every FLAC checksum. The normalized titles and PCM are unique. The two tracks also present in earlier version retrieval tests occur only in development. In a further duplicate check on 350 pairs, the maximum correlation of 100 ms log-power envelopes was below 0.747 allowing shifts up to five seconds in either direction. These checks cannot exclude every remaster or alternate take.

### Candidate pools and results

The [paired evaluation](album_pairs.py) removes the entire query album before scoring both A → B and B → A. `opposite` considers just the other side. `combined` considers both. Each has exactly one target. The two directions share the same tracks. Rust receives audio only and computes the features and rankings. Python handles the labels. Input order stays fixed across versions to preserve tie breaking.

**Top 1 / Hit@5** counts queries where the target appears first or among the first five. Mean reciprocal rank (MRR) averages the reciprocal of the target rank, counting a missing target as zero. The table uses ordinary score order.

| Query set | Queries | Candidates | `balanced` | MRR | `sound` | MRR |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Development opposite | 190 | 88–95 | 13 / 37 → 16 / 43 | 0.147 → 0.177 | 27 / 66 → 43 / 88 | 0.248 → 0.343 |
| Validation opposite | 140 | 59–70 | 21 / 47 → 26 / 52 | 0.251 → 0.282 | 17 / 46 → 28 / 55 | 0.230 → 0.296 |
| Test opposite | 270 | 124–135 | 21 / 53 → 24 / 54 | 0.149 → 0.159 | 25 / 67 → 36 / 80 | 0.180 → 0.218 |
| Redraw opposite | 100 | 47–50 | 10 / 32 → 12 / 34 | 0.213 → 0.234 | 10 / 27 → 18 / 44 | 0.216 → 0.305 |
| Development combined | 190 | 181–189 | 8 / 20 → 12 / 27 | 0.098 → 0.124 | 18 / 51 → 34 / 69 | 0.181 → 0.269 |
| Validation combined | 140 | 124–139 | 17 / 35 → 15 / 40 | 0.194 → 0.199 | 12 / 31 → 22 / 40 | 0.169 → 0.233 |
| Test combined | 270 | 256–269 | 12 / 33 → 17 / 41 | 0.097 → 0.116 | 17 / 51 → 30 / 58 | 0.131 → 0.170 |
| Redraw combined | 100 | 95–99 | 7 / 22 → 11 / 23 | 0.158 → 0.189 | 7 / 22 → 14 / 33 | 0.148 → 0.239 |

On the opposite side of the test set, `sound` Hit@5 rose from **24.8% to 29.6%** with 33 gains and 20 losses. A → B went from 33 to 39 hits and B → A from 34 to 41. The number of artists with hits in both directions rose from 24 to 30. Random ordering would give 3.8% Hit@5 in expectation. Sorting by duration ratio alone gave two first-place and eight top-five hits.

For `balanced` there were 11 gains and ten losses at five. Fixing the gallery size at 100 gives an expected Hit@5 of 27.1% → 33.7% for `sound` and 22.8% → 22.2% for `balanced`. The gains depend on the search conditions.

**Assignment sensitivity.** Each `opposite` profile includes `average_sides`, the expectation if each artist independently swaps A and B with probability 1/2. Consider the songs ahead of the target that are eligible after excluding the query album. If `d` other artists have both songs ahead and `m` have just one, the target rank is `1 + d` plus a binomial draw with `m` trials and success probability 1/2. We average Top 1, Hit@5 and MRR over this exact distribution. Missing targets contribute zero.

Averaging all assignments of the 270 test tracks, `sound` gave 9.71% → 13.61% Top 1 and 24.25% → 27.68% Hit@5. For `balanced` the rates were 6.37% → 8.42% Top 1 and 19.61% → 19.54% Hit@5. The small Hit@5 increase under the fixed assignment disappeared.

We resampled 135 artists with replacement 10,000 times (`--bootstrap 10000`, seed 42), retaining both directions and measuring paired differences against fixed galleries and rankings. The 2.5th and 97.5th percentiles of the Hit@5 change were −1.1 to +11.1 percentage points for `sound` and −3.0 to +4.1 points for `balanced`. Both ranges include zero. Artists share albums and candidate pools vary across libraries, so these numbers cannot establish the size of a gain elsewhere.

### Increasing the pool

We kept the same 270 held-out queries and added 330 development and validation tracks as candidates. Then we replaced both tracks for each of 50 artists while keeping the other 250 pairs fixed.

| Query set | Queries | Candidates | `balanced` | MRR | `sound` | MRR |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Test opposite | 270 | 289–300 | 10 / 32 → 14 / 33 | 0.088 → 0.104 | 13 / 45 → 20 / 49 | 0.116 → 0.139 |
| Test combined | 270 | 586–599 | 10 / 18 → 9 / 22 | 0.065 → 0.071 | 8 / 32 → 13 / 36 | 0.079 → 0.097 |
| 50 pairs, original | 100 | 292–300 | 3 / 9 → 4 / 11 | 0.072 → 0.088 | 4 / 17 → 7 / 17 | 0.111 → 0.135 |
| 50 pairs, redraw | 100 | 288–300 | 2 / 11 → 4 / 13 | 0.080 → 0.094 | 2 / 11 → 4 / 18 | 0.071 → 0.115 |

The last two rows score both directions of the 50 redrawn pairs against the opposite side. With 200 candidates on the opposite side, the expected Hit@5 of `sound` for the 270 test queries was 21.0% → 22.3%. Averaged over all A/B assignments, `sound` Hit@5 was 16.56% → 18.40% on the test split, 17.82% → 17.99% on the original 50 pairs and 9.98% → 18.42% on their redraw.

### Sensitivity to labels and album identity

- **Stricter credits and years.** We rebuilt both galleries from the 74 pairs with identical raw artist credits, distinct year tags between 1900 and 2026 and neither normalized album name a prefix of the other. With 148 queries and 64–74 candidates, `sound` gave 17 / 40 → 21 / 48 hits and `balanced` gave 17 / 43 → 18 / 40.
- **Restricting the gallery to the target album.** Under `target_album`, identifying the album sound alone cannot distinguish the target. This requires six or more candidates including the target to avoid automatic top-five hits. For 97 queries by 66 artists with 6–14 candidates, `sound` gave 23 / 69 → 24 / 73 hits and `balanced` gave 23 / 74 → 20 / 72.
- **Dropping one album at a time.** For each test album we removed all artists with a track on it, including their paired tracks, and rebuilt the candidate pools in both directions. Across all 125 exclusions the opposite-side Hit@5 gain for `sound` was 3.1–6.1 percentage points. The change for `balanced` ranged from −0.8 to +1.9 points. These runs reuse queries and do not constitute a confidence interval.
- **Genre across artists.** We used the 99 valid genre-tagged tracks on each test side separately, excluding the query album. Each side contains at most one track per artist. For 150 eligible queries there were 1–20 matches to the normalized tag among 88–98 candidates. Results were 11 / 50 → 9 / 55 for `balanced`, 16 / 51 → 13 / 50 for `sound` and 20 / 44 → 21 / 44 for `style`. Random Hit@5 would be 29.4%.

### Different playback levels by album

Each track on an album received the same gain. We listed the 125 test albums in first occurrence order at evaluation time, shuffled them with seed 2029 and assigned gains of 1, 1/2 and 1/4 in rotation. The groups had 42 albums with 81 tracks, 42 with 110 and 41 with 79. Shifting each signed 16-bit sample left by 8, 7 or 6 bits into a 24-bit PCM stream changed amplitude without rounding. In 170 of 270 queries the target received a different gain.

| Profile | Top 1 / Hit@5 after gain | MRR | First unchanged | Same five in order |
| --- | ---: | ---: | ---: | ---: |
| `balanced` | 21 / 53 → 24 / 54 | 0.149 → 0.159 | 268 → 269 | 267 → 265 |
| `sound` | 25 / 67 → 36 / 80 | 0.180 → 0.218 | 269 → 270 | 268 → 270 |
| `timbre_only` | 25 / 57 → 31 / 75 | 0.166 → 0.203 | 270 | 270 |

The table uses the opposite side. The last two columns count queries giving the same results before and after the gain change within each version. Both versions preserved the original key or abstention on all 270 tracks. With timbre alone the full order before filtering stayed the same.

The largest absolute change in key confidence was below 6 × 10⁻¹⁵. In each version seven of the 268 comparable BPM estimates changed slightly. The larger estimate divided by the smaller was always below 1.00085. With `sound` in the current version all 270 top fives kept their order, although ranks farther down the list changed.

### Another check with equal numbers per genre

Another 96 tracks are disjoint from the 700 above by normalized title, artist, album, parent directory and PCM. From tracks with a single genre tag we dropped empty, numeric and placeholder genres. Eight tags could supply four artists each, with three tracks from a distinct album for each artist. With seed 2028 we drew three galleries from 32 artists and 32 albums. The two collections total 796 tracks, 332 artists, 339 albums and about 56.2 hours.

The [other works evaluation](different.py) excludes the query artist in every gallery. All 31 candidates have a different artist and album from the query. Three candidates share its genre tag. Each of the 96 tracks searches all three galleries, for 288 searches reusing artists and tracks.

| Profile | Top 1 / Hit@5 | Precision@5 | MAP |
| --- | ---: | ---: | ---: |
| `balanced` | 32 / 139 → 41 / 146 | 12.2% → 12.1% | 0.215 → 0.220 |
| `sound` | 38 / 155 → 45 / 162 | 13.0% → 14.0% | 0.220 → 0.234 |
| `style` | 37 / 148 → 32 / 139 | 12.4% → 11.7% | 0.211 → 0.207 |
| `timbre_only` | 38 / 139 → 42 / 156 | 11.9% → 12.9% | 0.216 → 0.228 |

Random ranking gives 9.7% Top 1 and 42.2% Hit@5. Precision@5 measures the fraction of the first five tracks that match. MAP averages precision at the ranks of all three matches and then across queries.

First-place hits for `sound` rose from 38 to 45. Keeping the rankings fixed and shuffling genre labels by artist 1,000 times gave at least 45 hits on 26 shuffles. This checks association with the current rankings. It does not test the significance of the difference between versions. Both measures fell under `style`.

### Alternate arrangements and short excerpts

We reused [254 earlier recordings](parallel-keys.md) with 64 pairs of vocal and backing tracks, day and night arrangements and other versions. Each query has one designated match among 190 candidates.

| Profile | Forward | MRR | Reverse | MRR |
| --- | ---: | ---: | ---: | ---: |
| `balanced` | 50 / 53 | 0.813 → 0.815 | 46 / 52 → 48 / 51 | 0.772 → 0.781 |
| `sound` | 36 / 41 → 35 / 46 | 0.610 → 0.622 | 30 / 39 → 28 / 37 | 0.539 → 0.522 |
| `arrangement` | 53 / 58 | 0.864 → 0.865 | 52 / 55 | 0.838 |
| `performance` | 48 / 54 | 0.787 → 0.790 | 46 / 51 → 46 / 52 | 0.760 → 0.762 |

`arrangement` retained its hit counts in both directions. `sound` improved forward Hit@5 but lost both first-place and top-five hits in reverse. Of the 49 pairs with keys on both tracks from both versions, 22 had matching keys in each version.

Retrieving one 20-second excerpt from another starting at 20% and 65% of the same 235 recordings gave identical aggregate scores across all profiles. Among 235 candidates, `balanced` gave 169 / 196 and `sound` gave 179 / 204 hits.

### Excerpts in cross-album retrieval

We used the [shortlist example](../examples/shortlist.rs) on the 140 validation tracks with 59–70 candidates on the opposite side.

- **Excerpts against full tracks.** We used six seconds at 20% and 65% and one second after each, for 560 queries. Ordinary hits stayed at 62 / 166 for `balanced` and 63 / 140 for `sound`. The `--diverse` option also compares full candidates to each other. Top-five hits dropped from 170 to 167 and from 146 to 139 respectively.
- **Mixed-length galleries.** We queried with full tracks. In input order we alternated full candidates with six-second excerpts at 20%, then swapped assignments. Excerpts filled 50% of candidate slots in total. Across 280 queries, `balanced` gave 30 / 78 → 30 / 82 hits and `sound` gave 25 / 68 → 31 / 77. The number of times an excerpt ranked first rose from 45 to 76 and from 26 to 87 respectively. Input duration affects the score distribution.

## Reproducing the checks

For loop tests use the [current procedure](open-loops.md#reproduce-the-comparison).

Use Rust 1.87+ and Python 3.12+ with their standard libraries. We ran Rust 1.98.1 and Python 3.14.7. From the repository root, set the location of the [GuitarSet microphone audio and annotations](README.md).

```sh
base=$(mktemp -d)
git archive 043544a | tar -x -C "$base"
cargo build --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --release --frozen
cargo build --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --release --examples --frozen
cargo build --release --frozen
cargo build --release --examples --frozen
python3 -B -m unittest discover -s evaluation

old="$base/target/release"
previous="$old/examples/evaluate"
current=target/release/examples/evaluate
guitar=/path/to/GuitarSet
python3 -B evaluation/modes.py guitarset "$guitar" --baseline "$previous"
python3 -B evaluation/modes.py transposed "$guitar" --baseline "$previous"
python3 -B evaluation/phase.py guitarset "$guitar" --seconds 6 --baseline "$previous"
check_cycle() {
  python3 -B evaluation/phase.py "$@" --loop-cli target/release/sonorill --baseline-loop-cli "$old/sonorill"
}
check_cycle bars "$guitar" --divisions 2
check_cycle bars "$guitar" --divisions 2 --bar-offset 2
check_cycle bars "$guitar" --divisions 2 --bars-per-loop 8
```

For local audio use UTF-8 TSVs with headers and integer PCM WAV files. Paths can be absolute or relative to the manifest. The recordings, mappings and individual rankings are private.

- `keys.tsv` has columns `key` and `wav`, with a reference such as `C# minor` and one complete cycle. `pairs.tsv` uses the [version pairs format](key-stability.md) with `group`, `query` and `candidate`. Use the same format for `stable.tsv` with one row per artist pair. Stability uses tracks at least 60 seconds long.
- `test.tsv` and `main.tsv` use `work`, `label`, `gallery`, `album` and `wav` in that order. Work IDs must be unique. Use artist IDs as `label` and album IDs as `album`. Each artist needs one row with `gallery` set to `a` and one with `b`. The full `main.tsv` includes the 600 development, validation and test tracks. Put test artist IDs in `held.txt`, one per line without a header.
- `--candidates` computes the exact expectation when keeping the target and drawing the other candidates uniformly without replacement. For a target at rank `r` among `n` candidates, use a hypergeometric distribution for how many of the `r−1` higher-ranked songs survive a draw of `k−1` from `n−1`. Each requested size must be at least five and fit all selected queries. Full-pool results are always included.
- `balanced.tsv` uses `work`, `label`, `gallery` and `wav`. Use a unique artist and album pair as `work`, genre ID as `label` and one of the three track draws as `gallery`.

```sh
check_cycle loops keys.tsv --include-long --divisions 3
check_cycle loops keys.tsv --divisions 8
check_cycle loops keys.tsv --include-long --divisions 2 --semitones -2
check_cycle loops keys.tsv --include-long --divisions 2 --semitones 2
python3 -B evaluation/modes.py local keys.tsv --baseline "$previous"
for settings in "6 20 65" "10 35 75" "12 10 50" "14 13 59" "16 25 58" "18 2 48" "20 20 65" "20 5 40"
do
  printf '%s\n' "$settings" | while read -r seconds first second
  do
    python3 -B evaluation/stability.py pairs.tsv --seconds "$seconds" --starts "$first" "$second" --baseline "$previous"
  done
done
python3 -B evaluation/stability.py stable.tsv --seconds 30 --starts 10 45 --baseline "$previous"
python3 -B evaluation/versions.py pairs.tsv --both --baseline "$previous"
python3 -B evaluation/versions.py pairs.tsv --sections --baseline "$previous"
python3 -B evaluation/album_pairs.py test.tsv --baseline "$previous" --executable "$current" --candidates 50 100 --bootstrap 10000
python3 -B evaluation/album_pairs.py main.tsv --baseline "$previous" --executable "$current" --query-artists held.txt --candidates 50 100 200
python3 -B evaluation/different.py local balanced.tsv --baseline "$previous" --permutations 1000
```

During evaluation we temporarily cached per-recording reports and complete rankings to rescore subsets under the same conditions. Scoring subsets from a single run on 700 tracks gave the same results for every profile as separate runs on each split. We also checked the evaluation command on 26 tracks. One `balanced` and one `sound` CLI query returned the same five tracks in the same order as the evaluator. We enumerated all 8,192 assignments of the same 13 pairs. With four query tracks and 32,768 searches in total per profile and version, `average_sides` agreed with brute force for all six profiles and both versions.
