# Minor keys, relative keys and retrieval across different works

[日本語](relative-keys.ja.md) · [Key stability and alternate recordings](key-stability.md)

> **Archived loop evaluation.** The Apple Loops procedures and figures on this page are historical.
> Exclude those recordings and derivatives from tuning, validation and regression tests.
> Use the [current CC0 loop evaluation](open-loops.md).

We compared `f5ec824` and `eacc9f7` on the same recordings. **Use the full track for key estimation when possible.** On the 120 minor-key recordings in [GuitarSet 1.1.0](https://zenodo.org/records/3371780), exact matches rose from 73 to 89. Six-second excerpts from inside the recording still had many relative-key errors.

For retrieval, we removed every version of the query work. The most useful settings depended on whether the goal was to match an artist across songs or a style across performers. These tests use existing labels. We have no listener ratings of similarity.

## Distinguishing relative keys

C major and A minor share a key signature. Their tonic triads share C and E, but differ in G versus A. For each of the 12 relative pairs, the [PCM estimator](../src/tonality.rs) uses two sources of evidence.

- Over the entire track, it compares C and G on the major side with D and A on the minor side. Each pitch class receives extra weight when a third or fifth sounds simultaneously.
- Near the end it compares G with A, with weaker support from F versus G♯ in the two dominant sevenths. Earlier evidence halves in weight approximately every two seconds of non-silent audio. This adds twelve `f64` values to the streaming state.
- It only adjusts scores when four or more pitch classes stand out. Close major and minor fits receive a stronger adjustment, bounded at ±0.05 per candidate. If the leading fits are still too close, the estimator abstains.

Reported chroma, retrieval features and `Tonality::from_chroma` are unchanged. Repeating the [aggregate chroma comparison](key-stability.md) on 5,489 [FMA](https://github.com/mdeff/fma) mean CQT vectors with [FMAKv2](https://zenodo.org/records/12759100) labels gave identical summaries. A pooled distribution has no temporal order.

### Full recordings

We compared 360 microphone recordings to their GuitarSet `key_mode` annotations. An exact match requires both tonic and mode. Abstentions stay in the denominator. A relative error selects the relative major or minor. A parallel error preserves the tonic and switches mode. Arrows show counts from the earlier to the newer version.

| Reference | Recordings | Exact | Relative | Parallel | Other wrong | Unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Minor | 120 | 73 → 89 | 15 → 8 | 0 → 0 | 14 → 14 | 18 → 9 |
| Major | 240 | 152 → 159 | 9 → 5 | 16 → 19 | 40 → 43 | 23 → 14 |
| All | 360 | 225 → 248 | 24 → 13 | 16 → 19 | 54 → 57 | 41 → 23 |

- Exact accuracy rose from **60.8% to 74.2%** in minor, 63.3% to 66.3% in major and 62.5% to 68.9% overall. The new version gained 29 exact matches and lost six.
- On the same 307 recordings classified by both versions, exact matches went from 222 to 231 and relative errors from 19 to 10. Nine relative errors became exact matches. One exact match became a relative error.
- Ignoring tonic, minor references classified as minor rose from 78 to 94. Major references misclassified as minor went from 31 to 35. Precision among minor predictions went from 78/109 to 94/129.

| Split | Recordings | Exact | Exact minor | Relative errors |
| --- | ---: | ---: | ---: | ---: |
| Development | 160 | 111 → 114 | 31 → 35 / 48 | 5 → 3 |
| Other sheets, same four players | 80 | 39 → 51 | 14 → 24 / 32 | 7 → 2 |
| Two players outside development | 120 | 75 → 83 | 28 → 30 / 40 | 12 → 8 |

We reused the [existing split](benchmark.py). This corpus has been used in earlier evaluations. The two held-out players also play sheets present in development. For the six players in order, exact minor counts out of 20 went from 15 → 18, 9 → 13, 6 → 13, 15 → 15, 12 → 11 and 16 → 19. Across all players, minor matches rose from 40 to 49 out of 60 for accompaniment and 33 to 40 out of 60 for solos.

### Playback-rate changes

We shifted the same 360 performances by two semitones in each direction by changing the playback rate. We moved the reference tonic by the same interval and preserved the mode. Tempo and duration also change in this test. We count the original performances once.

| Shift | Exact / 360 | Exact minor / 120 | Relative errors | Unknown |
| --- | ---: | ---: | ---: | ---: |
| Down two semitones | 232 → 251 | 76 → 91 | 18 → 13 | 42 → 20 |
| Up two semitones | 226 → 249 | 74 → 90 | 23 → 13 | 41 → 21 |

### Endings and excerpts

| Condition | Inputs | Exact | Exact minor | Relative errors | Unknown |
| --- | ---: | ---: | ---: | ---: | ---: |
| Trim one second from both ends | 360 | 219 → 235 | 67 → 84 / 120 | 30 → 17 | 38 → 27 |
| Six continuous seconds | 720 | 239 → 243 | 50 → 53 / 240 | 155 → 155 | 110 → 104 |
| Six seconds in four slices | 720 | 363 → 378 | 111 → 120 / 240 | 50 → 53 | 118 → 91 |
| Require agreement between both sets of slices | 360 | 126 → 132 | 37 → 39 / 120 | 2 → 3 | 212 → 198 |

Continuous excerpts start at 10% and 55% of the track. The [`KeyCheck` layout](sampling.py) uses two disjoint sets of four 1.5-second slices per recording. We compare each input with the global key. Among pairs with agreeing estimates, accuracy went from 126/148 to 132/162. Coverage rose while accuracy on accepted estimates fell.

We also checked local Apple Loops tagged with a tonic and major or minor mode, in 4/4, with at least four beats and a tempo of 40–240 BPM based on beat count and duration. We removed both members of one identical PCM pair from 824 items. Exact agreement with the tags rose from 287 to 294 out of 822 and from 240 to 246 out of 677 in minor. Relative errors went from 102 to 104 and abstentions from 170 to 150. Among the same 620 classified by both versions, relative errors fell from 95 to 92. The sound of a short loop may not unambiguously establish its tagged key.

Across 235 local tracks, shifting a 20-second excerpt by one second gave 351/371 → 353/374 agreeing keys. On the 341 pairs available in both versions, agreement was 326 → 328. This measures [offset stability](stability.py). Reference keys are unavailable.

On the same tracks, comparing 20-second excerpts at 20% and 65% of the duration gave 115/180 → 112/183 agreements. Both versions agreed on 105 of the 162 tracks with estimates from both. On the [previous 64 alternate recordings](key-stability.md), agreement went from 22/48 to 23/52 and from 21 to 22 on the 44 pairs with estimates from both versions. Neither task had any change in retrieval rankings.

## Retrieval across works

The [evaluation script](different.py) sends only audio to Rust. It compares the full ranking from `find_similar` with labels after retrieval. Each gallery holds one recording per work. We exclude the query work even if the key, tempo, performer or arrangement differs. The key estimator change left search rankings unchanged.

### What counts as a match

1. **Artist**. We selected 104 local tracks from a single album with titles ending in ` (extended)` and without `～`. All 104 titles remained distinct after normalization and removal of bracketed notes. Each query has 103 candidates. The 1–25 candidates sharing its artist tag are relevant. Of 21 artists, 12 have only one song. These tracks remain candidates, leaving 92 eligible queries by nine artists. One album limits the diversity of production and recording conditions.
2. **Style**. We grouped the tempo and key variants of each numbered GuitarSet progression into 15 works. For each of 360 recordings, we queried each of the five other players, matching the role (accompaniment or solo) and forming separate galleries for the slower and faster takes. Each of the 3,600 trials has two relevant works in the same style out of 14 other works.
3. **Suffix across themes**. A local collection contains 40 themes by 40 distinct artists, each with eight suffixes (`A1`, `A2`, `B1`, `B2`, `C1`, `C2`, `R1`, `R2`). Each of the 320 recordings queries eight galleries, each with one recording per theme. Excluding its theme leaves 39 candidates, four or five sharing its suffix. These 2,560 trials measure a weak production label.

For the third task we shuffled the sorted themes with `random.Random(42)`. We assigned gallery IDs by adding the zero-based theme and suffix indices modulo eight. The local MP3s were temporarily decoded to 16-bit integer PCM. We checked for duplicate samples with matching audio format in each set.

### Results

Top 1 measures a match in first place. Hit@5 measures whether the first five include a match. P@5 measures the fraction of those five slots occupied by matches. We average across galleries for each query and give every eligible query equal weight. Random is the expectation under a uniform ranking without replacement within each gallery.

| Label | Profile | Top 1 | Hit@5 | P@5 | MAP |
| --- | --- | ---: | ---: | ---: | ---: |
| Artist | Default | **28.3%** | **68.5%** | 22.0% | 0.220 |
|  | `style` | 22.8% | 58.7% | 18.0% | 0.204 |
|  | `performance` | 22.8% | 63.0% | 19.3% | 0.200 |
|  | `segment` | **28.3%** | 63.0% | 20.0% | 0.207 |
|  | Timbre only | 21.7% | 62.0% | **23.7%** | **0.244** |
|  | BPM only | 18.5% | 50.0% | 13.7% | 0.142 |
|  | Random | 15.1% | 52.8% | 15.1% | 0.186 |
| Style | Default | 19.2% | **65.9%** | 17.7% | 0.345 |
|  | `style` | **21.8%** | 65.5% | 17.5% | 0.353 |
|  | `performance` | 20.5% | 65.2% | **17.8%** | **0.355** |
|  | `segment` | 20.0% | 65.5% | **17.8%** | 0.351 |
|  | Timbre only | 16.4% | 60.0% | 15.5% | 0.313 |
|  | BPM only | 16.6% | 58.8% | 17.4% | 0.307 |
|  | Random | 14.3% | 60.4% | 14.3% | 0.291 |
| Suffix | Default | 15.4% | 57.1% | 14.9% | 0.220 |
|  | `style` | **17.9%** | **58.1%** | **15.6%** | **0.232** |
|  | `performance` | 13.0% | 53.4% | 14.0% | 0.213 |
|  | `segment` | 14.1% | 54.6% | 14.1% | 0.215 |
|  | Timbre only | 14.5% | 52.7% | 13.7% | 0.211 |
|  | BPM only | 4.9% | 18.8% | 5.3% | 0.050 |
|  | Random | 12.5% | 50.7% | 12.5% | 0.200 |

- Default search found a different track by the same artist in first place for 26/92 queries and in the top five for 63/92. There were 101 matches in 460 slots. Giving each artist equal weight reduces Top 1 to 15.8% (random 9.0%). Omitting queries by each artist in turn kept the gain above random between +9.7 and +14.7 percentage points.
- Across other players, `style` placed a matching style first in 785/3,600 trials. Omitting query styles one at a time gave a gain of +5.8 to +9.4 percentage points over random. Default search had a slightly higher Hit@5.
- MAP averages precision at each relevant rank over all relevant candidates, then across galleries and queries. Missing results still count in the denominator. BPM only sorts by absolute log-tempo difference and counts missing tempos as misses. Tempo was available for 93/104, 323/360 and 110/320 recordings respectively.

### Repeated works

Treating repeated searches of the same work as independent could understate uncertainty. We held the rankings fixed and shuffled label assignments 9,999 times. We moved each work's entire set of labels together across galleries, including its tempo variants or arrangements. Each gallery kept its label counts.

| Task and profile | Observed Top 1 hits | Shuffled 95th percentile | Draws at or above observed |
| --- | ---: | ---: | ---: |
| Artist, default | 26 | 21 | 39 / 9,999 |
| Style, `style` | 785 | 611 | 0 / 9,999 |
| Suffix, `style` | 458 | 351 | 0 / 9,999 |

This checks the association of rankings and labels in these collections. We compared multiple settings. Zero exceedances still allow a nonzero probability. Generalization to other libraries or listener preferences remains untested.

## Reproduction

For loop tests use the [current procedure](open-loops.md#reproduce-the-comparison).

[modes.py](modes.py) and [different.py](different.py) were added in `d121db2`. Use Rust 1.87 or later, Python 3.12 or later, and the two verified GuitarSet 1.1.0 archives `audio_mono-mic.zip` and `annotation.zip` in one directory. The Python scripts use only the standard library. Run these commands from the repository root. They build the earlier analyzer in a temporary directory, leaving the current checkout intact.

```sh
base=$(mktemp -d)
git archive f5ec824 | tar -x -C "$base"
cargo build --frozen --release --manifest-path "$base/Cargo.toml" --target-dir "$base/target" --example evaluate
old="$base/target/release/examples/evaluate"
python3 -B -m unittest discover -s evaluation
python3 -B evaluation/modes.py guitarset /path/to/GuitarSet --baseline "$old"
python3 -B evaluation/modes.py transposed /path/to/GuitarSet --baseline "$old"
python3 -B evaluation/different.py guitarset /path/to/GuitarSet --permutations 9999 --baseline "$old"
```

For private libraries, prepare two separate UTF-8 TSV files. Paths can be absolute or relative to the TSV. Use uncompressed integer PCM WAVs. The local collections are private, so results depend on the supplied recordings and labels.

- `keys.tsv` has columns `key`, `wav`. Use a natural or sharp tonic followed by `major` or `minor`, for example `F# minor`.
- `works.tsv` has columns `work`, `label`, `gallery`, `wav`. Give all variants of one work the same work ID. Choose a label independently of Sonorill. For a single candidate pool, set `gallery` to the same value in every row and include one recording per work. Each gallery needs at least five other works per query. Queries with no possible match in a gallery are counted separately.
- Both scripts reject duplicate PCM. The search script also rejects a repeated work in one gallery. The optional `--permutations` requires the same work IDs in all galleries. Omit `--baseline` to evaluate just the current version. The scripts output aggregate JSON. Keep audio, manifests and identifying labels outside the repository.

```sh
python3 -B evaluation/modes.py local /path/to/keys.tsv --baseline "$old"
python3 -B evaluation/different.py local /path/to/works.tsv --permutations 9999 --baseline "$old"
```
