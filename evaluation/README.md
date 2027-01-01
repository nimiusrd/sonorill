# Evaluating Sonorill on recorded performances

[日本語](README.ja.md)

[A brief major third against a flat seventh](loop-seventh.md)
reports 59→117 exact matches on 3,072 synthetic loops with one major third,
a flat sixth and a flat seventh. Accuracy remains low at 3.81%. Parallel major
matches rose from 6,366 to 7,031 of 23,040. Tonics and abstentions did not
change. CC0 exact matches stayed at 24/29.

[Reconsidering the mode at a fixed tonic](loop-margin.md) previously
raised parallel matches from 4,258 to 4,669 on 12,288 other synthetic loops.
The 768 cases with a single major third, flat sixth and flat seventh had zero
matches then. The new comparison recovers ten of those cases.

[The previous parallel loop study](loop-mode.md) examines a brief third against a conflicting sixth.
On 13,824 held-out examples from six families, exact matches rose from 5,873
to 6,140. CC0 exact matches stayed at 24/29.

[Loop calibration v2](loop-calibration-v2.md) covers the tonic and fifth
constraint, short pedal validation and regressions on parallel keys.
See also the [59-loop CC0 protocol](open-loops.md) and the
[reason for holding v1](loop-calibration.md).

For guitar recordings and retrieval, [tonic stability and cross-artist search](tonic-artists.md)
includes examples using `key_edits.py` and `artist_search.py`.
The preceding reports cover [tonic estimation and cross-album search](tonic-albums.md)
and [parallel keys, arrangements and cross-album retrieval](parallel-keys.md).
Earlier reports measure [loop accuracy and search by excerpt position](loop-accuracy.md).
The [loop stability comparison](loop-stability.md) introduced the complete-cycle key estimator.
The [short excerpts and retrieval across works](short-excerpts.md) report includes held-out players and works.
Earlier reports cover [minor keys and retrieval across different works](relative-keys.md) and
[key stability and alternate versions](key-stability.md).
The comparison below describes the analyzer at commit `37513e0`.

We compared `567ef8c` and `37513e0` on the same 360 microphone recordings from
[GuitarSet 1.1.0](https://zenodo.org/records/3371780). The results describe
acoustic guitar performances. They provide limited evidence about other
instrumentation or a listener's personal preferences.

## Analysis

| Measure | Previous (360) | Updated (360) | Updated accompaniment (180) | Updated solo (180) |
| --- | ---: | ---: | ---: | ---: |
| BPM returned | 206 | 323 | 173 | 150 |
| BPM within 4% | 97 (26.9%) | 280 (77.8%) | 151 (83.9%) | 129 (71.7%) |
| BPM allowing half or double | 162 (45.0%) | 304 (84.4%) | 162 (90.0%) | 142 (78.9%) |
| Mean beat F1 at ±70 ms | 0.273 | 0.669 | 0.737 | 0.600 |
| Key returned | 286 | 305 | 149 | 156 |
| Exact key | 145 (40.3%) | 221 (61.4%) | 121 (67.2%) | 100 (55.6%) |
| Mean chroma overlap | 0.771 | 0.809 | 0.749 | 0.868 |

The updated estimator missed tempo on 37 recordings, with 8 estimates at
half tempo and 16 at double tempo. Of 19,099 detected beats, 14,146 matched
the 21,120 reference beats (74.1% precision, 67.0% recall). Excluding three
recordings with reported annotation issues gave 77.6% strict tempo accuracy,
61.3% key accuracy and 0.666 mean beat F1.

Among the 124 recordings with key confidence of at least 0.5, 114 (91.9%)
had the correct key. At the same threshold, only 23 recordings qualified for
tempo and 22 (95.7%) were correct. These subsets cover 34.4% and 6.4% of the
data respectively. Confidence is uncalibrated.

| Style (72 each) | Correct BPM | Mean beat F1 | Exact key | Chroma overlap |
| --- | ---: | ---: | ---: | ---: |
| Bossa nova | 65 | 0.705 | 56 | 0.819 |
| Funk | 65 | 0.805 | 31 | 0.778 |
| Jazz | 49 | 0.582 | 42 | 0.811 |
| Rock | 62 | 0.795 | 39 | 0.801 |
| Singer-songwriter | 39 | 0.455 | 53 | 0.834 |

### Effect of excerpt length

Each recording contributed two excerpts starting at 10% and 55% of its
duration. Each row compares the previous and updated engines on 720 clips.
The last column compares the previous default and the updated `segment`
profile in 360 searches from the earlier clip to the later clips.

| Length | Correct BPM | Mean beat F1 | Global key matches | Chroma overlap | Hits at 5 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 s | 73 → 59 | 0.144 → 0.113 | 102 → 113 | 0.697 → 0.743 | 107 → 106 |
| 4 s | 151 → 197 | 0.226 → 0.234 | 113 → 146 | 0.721 → 0.766 | 148 → 157 |
| 6 s | 180 → 295 | 0.258 → 0.297 | 127 → 193 | 0.734 → 0.779 | 170 → 212 |

Double-tempo estimates fell from 84 to 25 on six-second clips. At alternate
start positions of 5% and 50%, correct tempo estimates rose from 169 to 298.
On two-second clips, tempo accuracy fell from 10.1% to 8.2%. Prefer the
whole recording for tempo estimation when available.

With `--clips`, the `clip_analysis` field uses reference beats from the
first frame up to the exclusive end of the clip, relative to its start.
Only the overlapping part of each note contributes to chroma. Two of the
two-second clips had no annotated note duration, leaving 718 for the
chroma average. Tempo and key use recording-level labels. A short passage
may suggest a different key, so global key agreement has limited value as
a measure of local key accuracy.

## Retrieval

Each row represents 360 queries. Compare the previous default with the
updated default and the [profile](../README.md#find-similar-tracks)
designed for the task.

| Target | Setting | Top 1 | Hit at 5 | Precision at 5 | MRR |
| --- | --- | ---: | ---: | ---: | ---: |
| Same lead sheet | Previous | 161 (44.7%) | 273 (75.8%) | 26.2% | 0.587 |
| Same lead sheet | Updated default | 220 (61.1%) | 326 (90.6%) | 46.5% | 0.739 |
| Same lead sheet | `performance` | 295 (81.9%) | 349 (96.9%) | 67.9% | 0.886 |
| Same style, other sheet | Previous | 72 (20.0%) | 182 (50.6%) | 15.3% | 0.355 |
| Same style, other sheet | Updated default | 82 (22.8%) | 193 (53.6%) | 21.9% | 0.382 |
| Same style, other sheet | `style` | 104 (28.9%) | 250 (69.4%) | 26.6% | 0.459 |
| Same recording, 6 s clips | Previous | 105 (29.2%) | 170 (47.2%) | 9.4% | 0.378 |
| Same recording, 6 s clips | Updated default | 118 (32.8%) | 188 (52.2%) | 10.4% | 0.428 |
| Same recording, 6 s clips | `segment` | 128 (35.6%) | 212 (58.9%) | 11.8% | 0.463 |

For style retrieval, the default hit rate at five remains below the random
baseline of 61.5%. The `style` profile exceeds that baseline, though its hit
rate for the same lead sheet drops to 50.3%.

<details>
<summary>Compare all 11 settings on the updated engine (hits at five)</summary>

| Setting | Lead sheet | Style | 6 s excerpt |
| --- | ---: | ---: | ---: |
| `default` | 326 | 193 | 188 |
| `performance` | 349 | 141 | 198 |
| `style` | 181 | 250 | 74 |
| `segment` | 345 | 174 | 212 |
| `timbre_only` | 62 | 225 | 52 |
| `no_timbre` | 343 | 171 | 183 |
| `no_harmony` | 247 | 229 | 106 |
| `no_tempo` | 285 | 168 | 186 |
| `no_rhythm` | 330 | 187 | 207 |
| `no_energy` | 328 | 194 | 191 |
| `no_structure` | 328 | 194 | 190 |

</details>

### Queries held out during this iteration

The previous full-corpus aggregates were known before development. Changes
to the analyzer and the `performance` and `style` profiles used 160 recordings
from players 00–03, covering 20 sheets in both roles. To reserve two sheets
per style, we sorted the six sheets by nominal tempo and sampled one from
each half with seed 42. The [scoring script](benchmark.py) contains the fixed
IDs. We then evaluated the 120 queries from players 04–05, including 40 on
the reserved sheets. Candidate pools stay the same as in the full evaluation.

Each cell shows the previous result followed by the updated result. The last
two columns compare the previous default to `performance` and `style` respectively.

| Queries | Correct BPM | Mean beat F1 | Exact key | Chroma overlap | Sheet hits at 5 | Style hits at 5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Reserved players (120) | 26 → 80 | 0.230 → 0.560 | 46 → 73 | 0.770 → 0.810 | 97 → 114 | 64 → 81 |
| Reserved players and sheets (40) | 9 → 28 | 0.243 → 0.610 | 18 → 23 | 0.783 → 0.821 | 34 → 38 | 21 → 27 |

For `segment` we saw preliminary full-corpus results before comparing weighting
rules on the 160 development recordings and part of a separate local library.
The final rule increases the tempo weight at 16 detected query beats. For
the 120 queries, segment hits at five went from 55 to 62 with the updated
default and 66 with `segment`. For the 40-query subset the corresponding
counts were 17, 17 and 18. Moving the six-second clips to the 5% and 50%
positions gave 195 hits with the updated default and 211 with `segment` over
all 360 queries.

After seeing many double-tempo errors in a preliminary aggregate, we used
the 160 development recordings and synthetic attacks to adjust short-clip
timing. On the 240 six-second clips from players 04–05, correct BPM estimates
rose from 44 to 63 while mean beat F1 fell from 0.199 to 0.195. On the 80
clips that also used reserved sheets, correct BPM estimates rose from 18 to
23 and mean beat F1 fell from 0.242 to 0.236.

These results are descriptive. Queries share players and sheets, and all
subsets reuse a corpus evaluated previously. Independent recordings are
needed to assess how well the changes generalize.

## Scoring rules

The [Rust adapter](../examples/evaluate.rs) runs `analyze_wav`,
`Report::features` and `find_similar` on audio only. It receives no file names,
tags, reference values or player IDs. The [Python script](benchmark.py)
scores the output. See the [dataset description](https://guitarset.weebly.com/)
and [Xi et al., ISMIR 2018](https://zenodo.org/records/1492449) for details
of the six players, 30 lead sheets, five styles and two roles.

- Include missing estimates in the denominator. `strict` accepts BPM within
  4% of the reference. `half` and `double` apply the same tolerance around half
  and twice that reference. These counts are disjoint.
- Pair detected beats one-to-one with the annotated click grid within ±70 ms
  from the start. Average per-recording F1, assigning zero to empty detections.
  Sonorill reports observed attacks, so rests can lower recall against the grid.
- Match tonic and major/minor mode, treating enharmonic spellings as equivalent.
  `tonic` ignores mode.
- For `chroma_overlap`, round each MIDI note to the nearest semitone, fold
  across octaves, accumulate duration across strings and normalize to unit
  sum. Sum the minima of corresponding bins and average across recordings.
  Duration is a proxy for pitch content. This metric measures agreement
  between distributions and gives no accuracy estimate for individual notes.
- The primary run uses all original annotations. `unflagged` omits the
  three files mentioned in upstream [timing](https://github.com/marl/GuitarSet/issues/5)
  and [duplicate note](https://github.com/marl/GuitarSet/issues/4) reports.

| Retrieval target | Candidates | Relevant | Random top 1 | Random hit at 5 |
| --- | ---: | ---: | ---: | ---: |
| Same lead sheet | 300 | 10 | 3.3% | 15.7% |
| Same style, other sheet | 290 | 50 | 17.2% | 61.5% |
| Same recording, other clip | 360 | 1 | 0.3% | 1.4% |

- `lead` excludes the query player. Recordings of the same sheet share the
  style, progression, nominal tempo and key. Both roles are relevant.
- `style` additionally excludes every performance of the query sheet.
- For excerpt retrieval, take six seconds starting at 10% and 55% of each
  recording. Search from each first excerpt against the later excerpts
  only, with the same recording as the sole relevant item.

`top1` and `hit5` count queries with at least one relevant result in the first
one and five positions. `precision5` is the mean fraction of relevant items
in those five positions. `mrr` averages the reciprocal rank of the first hit.
For `map`, sum precision at each relevant rank, divide by the number of
relevant candidates, then average over queries. Missing hits contribute
zero. Random rates assume uniform sampling without replacement.

Shuffle inputs with seed 42 before assigning numeric IDs for tie breaks.
The adapter returns the default, three named alternatives, timbre alone
and six variants each omitting one component.

## Reproduce the public benchmark

These optional checks use Rust and the Python 3.12+ standard library. The
library, CLI and ordinary Cargo tests require neither Python nor audio data.
Place `audio_mono-mic.zip` and `annotation.zip` from
[GuitarSet 1.1.0 on Zenodo](https://zenodo.org/records/3371780) in one
directory outside the repository. The script checks both archives, matches
audio to JAMS annotations by stem and prints aggregate JSON.

```sh
python3 -B -m unittest discover -s evaluation
python3 -B evaluation/benchmark.py guitarset /path/to/GuitarSet
for seconds in 2 4 6; do
  python3 -B evaluation/benchmark.py guitarset /path/to/GuitarSet --clips "$seconds" 10 55
done
python3 -B evaluation/benchmark.py guitarset /path/to/GuitarSet --clips 6 5 50
python3 -B evaluation/benchmark.py guitarset /path/to/GuitarSet --development
```

The full run includes the 120- and 40-query groups under `subsets`.
`--development` restricts the input itself to 160 recordings. That leaves
6 relevant items out of 120 for lead sheets, and 18 out of 114 for style.
These smaller retrieval tasks have different baselines.

To score the previous engine with the same script, unpack it separately
and replace just the Python scorer.

```sh
base=$(mktemp -d)
git archive 567ef8c | tar -xf - -C "$base"
cp evaluation/benchmark.py "$base/evaluation/"
python3 -B "$base/evaluation/benchmark.py" guitarset /path/to/GuitarSet
for seconds in 2 4 6; do
  python3 -B "$base/evaluation/benchmark.py" guitarset /path/to/GuitarSet --clips "$seconds" 10 55
done
python3 -B "$base/evaluation/benchmark.py" guitarset /path/to/GuitarSet --clips 6 5 50
```

## Check a local collection

```sh
python3 -B evaluation/benchmark.py local /path/to/wavs
python3 -B evaluation/benchmark.py local /path/to/wavs --clips 20 5 50
```

Use a directory of integer PCM WAVs readable by Python's `wave` module and
Sonorill. The script searches subdirectories and needs at least five distinct
tracks of 60 seconds or more. By default it checks full tracks for coverage
and takes 20-second clips at 20% and 65%. Specify
`--clips SECONDS FIRST_PCT LAST_PCT` to analyze only the two excerpts.
They must fit without overlap on each recording.

The script removes byte-identical clip pairs and searches from the first
clip against only the second clips. `subsets.second_half` keeps the second
half of shuffled tracks as queries against the entire candidate set. The
JSON contains only aggregates. Key and BPM agreement (larger/smaller BPM
≤ 1.04) use pairs with both estimates. These values and the median absolute
changes in eight metrics describe within-track variation. Measuring accuracy
requires reference labels. Complete rankings use quadratic time and memory.
Keep recordings and private results out of version control.
