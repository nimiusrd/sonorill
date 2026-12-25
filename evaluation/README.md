# Evaluating Sonorill with recordings

[日本語](README.ja.md)

## Results at `61104e5`

All 360 microphone recordings in GuitarSet 1.1.0 were scored. These are
acoustic guitar excerpts. Scoring rules and limitations are given below.

| Measure | Overall | Accompaniment (180) | Solo (180) |
| --- | ---: | ---: | ---: |
| BPM returned | 206 | 129 | 77 |
| BPM within 4% | 97 (26.9%) | 52 (28.9%) | 45 (25.0%) |
| BPM allowing half or double | 162 (45.0%) | 90 (50.0%) | 72 (40.0%) |
| Mean beat F1 at ±70 ms | 0.273 | 0.346 | 0.200 |
| Key returned | 286 | 133 | 153 |
| Exact key | 145 (40.3%) | 86 (47.8%) | 59 (32.8%) |
| Mean chroma overlap | 0.771 | 0.738 | 0.805 |

The detector missed tempo on 154 recordings and gave half or double tempo on
26 and 39 respectively. Of 8,460 detected beats, 4,990 matched one of the
21,120 reference beats (59.0% precision, 23.6% recall).
Excluding three recordings with reported annotation issues gave 27.2% strict
tempo accuracy, 40.3% key accuracy and 0.275 mean beat F1.

| Retrieval task | Top 1 | Hit at 5 | Precision at 5 | MRR |
| --- | ---: | ---: | ---: | ---: |
| Same lead sheet | 44.7% | 75.8% | 26.2% | 0.587 |
| Random, same lead sheet | 3.3% | 15.7% | 3.3% | — |
| Same style, other sheets | 20.0% | 50.6% | 15.3% | 0.355 |
| Random, same style | 17.2% | 61.5% | 17.2% | — |

The default search found other performances of the same sheet much more
often than chance. For style retrieval, both top-five measures fell below
chance. Dropping harmony reduced the number of queries with a lead-sheet hit
in the top five from 273 to 142, but increased style hits from 182 to 247.
The [full comparison](README.ja.md) includes all eight weighting profiles.

These optional checks use Python 3.12+ (standard library only) to read WAV and
JAMS files and score the output. The [Rust adapter](../examples/evaluate.rs)
runs `analyze_wav`, `Report::features` and `find_similar` on the audio. It
receives no file names, tags, reference values or player IDs. The library, CLI
and ordinary Cargo tests require neither Python nor downloaded data.

## Reproduce the public benchmark

Download `audio_mono-mic.zip` and `annotation.zip` from
[GuitarSet 1.1.0 on Zenodo](https://zenodo.org/records/3371780) into the same
directory outside this checkout. Leave the archives zipped. Run from the
Sonorill root, substituting the directory containing both files.

```sh
python3 -B -m unittest discover -s evaluation
python3 -B evaluation/benchmark.py guitarset /path/to/GuitarSet
```

The script verifies the published checksums and requires all 360 recordings.
It uses the original microphone signal and matches each file to its JAMS
annotation by stem. Source credit goes to Q. Xi, R. Bittner, J. Pauwels,
X. Ye and J. P. Bello, [GuitarSet, ISMIR 2018](https://zenodo.org/records/1492449).
The [dataset description](https://guitarset.weebly.com/) explains the
recording conditions, five musical styles and accompaniment and solo parts.

### Analysis

- Count every recording in the denominator, including missing estimates.
  `strict` accepts BPM within 4% of the reference. `half` and `double` apply
  the same tolerance around half and twice that reference. These counts are
  disjoint. The `bpm` and `key` counts measure coverage.
- Pair detected beats one-to-one with the annotated click grid within
  ±70 ms from the beginning of the recording. Use the mean of per-recording
  F1 scores, assigning zero to empty detections. Sonorill reports observed
  attacks, so rests can lower recall against this continuous grid.
- Match the tonic and major/minor mode, treating enharmonic spellings as
  equivalent. `tonic` ignores mode. Confidence subsets at 0.5 describe the
  selected recordings only. The confidence values are uncalibrated.
- For `chroma_overlap`, round each MIDI note to the nearest semitone, fold
  across octaves, accumulate duration across strings and normalize to unit
  sum. Sum the minima of corresponding bins and average across recordings.
  Duration approximates pitch content, so this measures agreement with a
  proxy. It is not a note transcription score.
- The primary run uses the original annotations. `unflagged` omits the
  three files mentioned in the upstream [timing](https://github.com/marl/GuitarSet/issues/5)
  and [duplicate note](https://github.com/marl/GuitarSet/issues/4) reports.

### Retrieval

Use every recording as a query. Remove all recordings of the same player.
For `lead`, 10 of 300 candidates use the same lead sheet (style, progression,
specified tempo and key) across the other five players and both roles. For
`style`, remove those 10 as well. Of the remaining 290, 50 share the musical
style. These tasks test specific kinds of resemblance. They do not predict
which songs an individual listener will like.

`top1` and `hit5` count queries with at least one relevant result in the first
one and five positions. `precision5` is the mean fraction of relevant items
in those five positions. `mrr` averages the reciprocal rank of the first hit.
`map` averages precision at each relevant rank, dividing by the number of
relevant candidates before averaging across queries. Missing results count as
misses. Random rates assume uniform sampling without replacement.

The default weights, timbre alone and six runs each omitting one component
use the same recordings and candidate lists. Input order is shuffled with
seed 42 before assigning numeric IDs for tie breaks. No weights are fitted.
The queries share players and lead sheets, so results are descriptive.

## Check a local collection

```sh
python3 -B evaluation/benchmark.py local /path/to/wavs
```

Use a directory of PCM WAVs readable by Python's `wave` module and Sonorill.
The script searches subdirectories and needs at least five distinct tracks
lasting 60 seconds or more. It reads the full tracks for coverage and
extracts non-overlapping 20-second clips starting at 20% and 65% of the
duration. It removes byte-identical clip pairs and searches from the first
clip against only the second clips, with one relevant recording per query.
The full recording is never a candidate. Use a modest collection as complete
rankings take quadratic time and space in the number of tracks.

The JSON includes only aggregates. The two clips' key and BPM agreement
(maximum/minimum BPM ≤ 1.04) and median absolute changes in the eight metrics
describe within-track variation. Without reference labels they cannot measure
accuracy. Keep recordings and private results outside this repository.
