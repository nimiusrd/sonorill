# Key stability and alternate recordings

[日本語](key-stability.ja.md) · [Earlier evaluation](README.md)

> **Archived loop evaluation.** The Apple Loops procedures and figures on this page are historical.
> Exclude those recordings and derivatives from tuning, validation and regression tests.
> Use the [current CC0 loop evaluation](open-loops.md).

We compared `2ffc365` with `3b322db`. Commit `49c0114` exposes the earlier
key matcher to aggregate chroma inputs while retaining its audio algorithm.

- Short guitar excerpts matched the annotated key more often. On mixed
  recordings, the choice of excerpt can still change the estimate. Use
  the full track when available.
- `performance` found the backing track for all six vocal queries. The
  default profile had the most top-five hits across all arrangements.
  Search uses chroma directly. Changing the estimated key left every
  ranking unchanged.
- An exact match requires the tonic and mode. Missing estimates count
  against accuracy. When no reference exists we measure agreement between
  estimates. Both estimates can agree on an incorrect key.

## Searching a local library

We used 254 recordings totaling about 14 hours and 41 minutes. We temporarily
decoded 204 MP3s to 16-bit PCM with macOS `afconvert` and analyzed 50 WAVs
directly. No two inputs had identical PCM samples and format.

Titles, artist credits and version labels identified 6 vocal and backing
pairs, 25 day and night arrangements, and 33 other alternate versions.
We excluded all 64 queries from the gallery. Each query had one designated
match among **190 candidates** including 126 additional tracks. Only WAV
bytes passed to Rust.

Cells show **first-place hits / hits in the first five**. Random ordering
would yield 0.53% at rank one and 2.63% in the top five.

| Query | Count | Default | `performance` | `segment` | `style` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Vocal to backing | 6 | 5 / 6 | 6 / 6 | 6 / 6 | 3 / 4 |
| Day to night | 25 | 17 / 21 | 11 / 13 | 12 / 13 | 22 / 22 |
| Other alternate versions | 33 | 17 / 25 | 23 / 26 | 22 / 26 | 1 / 5 |
| All | 64 | 39 / 52 | 40 / 45 | 40 / 45 | 26 / 31 |
| Mean reciprocal rank | 64 | 0.712 | 0.665 | 0.677 | 0.467 |

Default Hit@5 was 52/64 (81.3%). Precision@5 was 52/320 (16.3%), with
a maximum of 20% given one target per query. MRR averages the reciprocal
of the designated track's rank. Missing matches contribute zero. The six
vocal pairs share much of the accompaniment and form a small sample. We
did not evaluate voice identification or listener preferences for other songs.

### Agreement without reference keys

Key coverage rose from 214 to 220 of 254 tracks. Both versions returned
242 tempos. Denominators below require two estimates. Tempos agree if the
larger divided by the smaller is at most 1.04.

| Pairs | Count | Previous key | Updated key | Tempo | Median chroma overlap |
| --- | ---: | ---: | ---: | ---: | ---: |
| Vocal and backing | 6 | 3/5 | 4/6 | 6/6 | 0.948 |
| Day and night | 25 | 9/23 | 8/21 | 19/25 | 0.735 |
| Other alternate versions | 33 | 11/18 | 10/21 | 24/31 | 0.861 |
| All | 64 | 23/46 | 22/48 | 49/62 | 0.862 |

On the 39 pairs available to both versions, agreement fell from 21 to
19. Arrangements can actually differ in key and tempo. Separately, on nine
MP3/WAV pairs with the same name and duration, key agreement went from
8/8 to 9/9. Both analyzers agreed on tempo on 9/9.

### Excerpts of the same recording

We took 20 seconds at 20% and 65% of each of the 235 recordings lasting
at least 60 seconds. Searching all 235 later excerpts with each earlier one,
`segment` ranked the match first 164 times and in the top five 187 times,
with MRR 0.746. Default results were 156, 180 and 0.715. This gallery
differs from the full-track gallery above.

- Key agreement rose from 106/168 to 115/180. On the 145 common pairs it
  fell from 96 to 94, with five gains and seven losses. Both versions
  agreed on only 1/5 eligible vocal recordings.
- Requiring both updated confidence scores to reach 0.5 gave 23/26
  agreements, excluding 209 of the 235 pairs. Scores are heuristic.
- We also split each 20-second budget across four 5-second samples. We
  summed their chroma equally and called `Tonality::from_chroma`. Starts
  at 5, 27, 49 and 71% versus 16, 38, 60 and 82% gave 79/188 agreements.
  The default analyzer does not use this sampling scheme.
- Raising only the declared playback rate of each of the 64 queries by
  two semitones should raise the tonic two steps and preserve the mode.
  This held for 52/52 and 57/59 pairs, respectively. On the 48 shared
  pairs it held for 48 and 47.

### Moving the start by one second

We compared each 20-second excerpt to one starting a second later. The
235 recordings give 470 pairs. Both sides must meet the threshold. Missing
estimates never count as agreements.

| Minimum confidence | Previous agreement | Updated agreement | Common pairs | Agreements on common pairs |
| --- | ---: | ---: | ---: | ---: |
| None | 349/363 | 351/371 | 318 | 310 → 309 |
| 0.1 | 305/311 | 308/311 | 261 | 257 → 260 |
| 0.5 | 107/107 | 102/102 | 75 | 75 → 75 |

We examined 0.1 after seeing the results. On 68 additional WAVs, excluding
paths and same-stem MP3 counterparts in the 254 recordings, agreement
changed from 105/110 to 102/108 with no threshold, and from 95/96 to 89/90
at 0.1. On the 80 common pairs at 0.1 it changed from 80 to 79. There
is no consistent gain in offset robustness. Callers can choose a confidence
threshold based on the coverage they need.

## Comparisons with references

### GuitarSet

We used the microphone recordings from [GuitarSet 1.1.0](https://zenodo.org/records/3371780).
On the same 160 development recordings as before, we examined level weighting
for quiet tails, compression for persistent bass and lead notes, diatonic
profiles and abstention thresholds. Six-second excerpts at 10% and 55% are
scored against the global key, which can differ from a local chord or key.

| Input | Count | Previous exact | Updated exact |
| --- | ---: | ---: | ---: |
| Full recordings | 360 | 221 (61.4%) | 225 (62.5%) |
| Development | 160 | 102 | 111 |
| Outside development | 200 | 119 | 114 |
| Two excluded players | 120 | 73 | 75 |
| Excluded players and sheets | 40 | 23 | 21 |
| Major | 240 | 143 | 152 |
| Minor | 120 | 78 | 73 |
| Six-second excerpts | 720 | 193 (26.8%) | 239 (33.2%) |
| Six-second excerpts from excluded players | 240 | 63 | 80 |

Subgroups overlap. Coverage rose from 305 to 319 full recordings and from
568 to 610 excerpts. At confidence 0.5 or higher, 89 of 96 updated
full-track estimates were correct. The overall full-track gain was small.
The 200 non-development recordings and the minor subset lost exact matches.
Tempo within 4% (280/360), mean beat F1 at ±70 ms (0.669), and mean chroma
overlap (0.809) stayed unchanged.

Among recordings with keys from both versions, exact matches changed from
209 to 207 of 281 full recordings and from 182 to 205 of 522 excerpts.
Both excerpts matched the reference on 53 recordings before and 70 after.
Trimming one second from both ends preserved the estimate on 249 of the
252 common recordings with each version.

### Short samples

We selected local Apple Loops in 4/4 with at least four beats, a named
tonic and major/minor mode, and 40–240 BPM based on beat count and duration.
Of 824 files, two had identical audio and conflicting key tags. We removed
both. Of the remaining 822, 677 were minor. The supplied key describes
the intended use of a sample, which may contain just one note or phrase.

Exact matches increased from 281 to 287 of 822 and coverage from 643 to
652. Mixed samples (7/22) and vocals (4/8) stayed unchanged. All 30 in
those categories had minor tags. Sonorill estimated 512 tempos with 342
within 4% of the reference and 481 allowing half or double tempo.

### Aggregate chroma from FMA

We joined the 12 mean CQT chroma bins in [FMA features](https://github.com/mdeff/fma)
to [expert key labels from FMAKv2](https://zenodo.org/records/12759100)
by track ID. This probes the key matcher alone. Sonorill never received
audio from FMA.

After seeing initial aggregate results, we used 1,098 tracks whose artist
IDs are divisible by five to examine direct scoring of pre-averaged inputs
and local semitone contrast. The table covers the other 4,391 tracks from
1,086 artists. This was an exploratory comparison with prior access to
aggregate scores.

| Matched preprocessing | Previous exact | Updated exact |
| --- | ---: | ---: |
| Raw means | 101 | 298 |
| Subtract minimum | 438 | 1,151 |
| Subtract mean of adjacent bins, then minimum | 1,675 (38.1%) | 2,168 (49.4%) |

The [evaluation script](fmak.py) applies the last transformation to the
CQT means and counts almost uniform inputs as abstentions. Coverage rose
from 3,342 to 3,928. Among 3,179 common predictions, exact matches rose
from 1,639 to 1,769. Across all 5,489 tracks the count rose from 2,165
to 2,788.

## Checking keys across slices

`--check-key` splits the frame budget for each estimate into four parts.
It groups eight disjoint slices as 1, 4, 6, 7 and 2, 3, 5, 8, matching the
mean and variance of the two sets of time positions. Centers
fall near 1/16, 3/16, …, 15/16 of the duration. Rounding cumulative frame
counts preserves the exact budget. Each set passes through the analyzer in
time order, retaining the window-level evidence lost when averaging four
normalized chroma vectors. The command returns a key only on agreement.

Both methods use the new estimator twice. We allocate 20 seconds to each
estimate on local tracks and six seconds on GuitarSet. Continuous inputs
start at 20% and 65% for local recordings, 10% and 55% for GuitarSet.
Each cell gives the continuous result followed by the four-slice result.

| Recordings | Matching keys / two estimates | Matches on common pairs | Same recording in top five |
| --- | --- | --- | --- |
| 235 local | 115/180 → 88/176 | 93 → 76 of 140 | 187 → 201 |
| 68 additional | 19/52 → 31/57 | 17 → 26 of 47 | 49 → 59 |
| 360 GuitarSet | 128/265 → 148/252 | 94 → 116 of 195 | 212 → 202 |

The four-slice check returned 88 keys on the 235 tracks. Another 88 pairs
disagreed and 59 lacked one or both estimates. Both the number and position
of slices changed in this comparison. We tried four and eight slices per
estimate on the 68 recordings, then compared two assignments with four
slices on the 235 tracks and the other sets. Grouping odd and even slices
separately gave matching keys on 88 of 235, 29 of 68 and 113 of 360
GuitarSet recordings (91 correct). We chose the final grouping after
seeing these results.

On GuitarSet, exact matches against the global key rose from 239/720 to
363/720 per input. Outside the 160 development recordings, the change was
123/400 to 201/400. Among pairs giving the same key, 70/128 continuous and
126/148 distributed estimates were correct. The latter means 126 correct
keys, 22 errors and 212 abstentions over 360 recordings. Accuracy conditional
on agreement has a different denominator from full-track accuracy.

Full-track estimates were available on 205 of 235 and 61 of 68 recordings.
For the two inputs per recording, we compared the same positions with
available estimates under both methods and on the full track.

| Recordings | Common inputs | Continuous matches full | Four slices match full | Consensus matches full |
| --- | ---: | ---: | ---: | ---: |
| 235 local | 322 | 181 (56.2%) | 213 (66.1%) | 79/84 |
| Vocal and backing subset (12) | 19 | 8 | 13 | 6/6 |
| 68 additional | 106 | 57 | 80 | 30/31 |

The last column counts recordings. Of 88 matching four-slice pairs on the
235 tracks, 84 also had a full-track key. The excerpts are part of the
full track, so agreement measures self-consistency. It does not establish
accuracy. Direct WAV seeks produced the same two keys and confidence scores
as separately extracted PCM on all 303 recordings.

Retrieval used `segment` to find one set from the other. First-place hits
on the 235 tracks fell from 164 to 159. We excluded BPM and beat timing
because the clips contain artificial joins. Checking across slices is
opt-in and leaves ordinary full-track analysis and retrieval unchanged.

## Reproduction

For loop tests use the [current procedure](open-loops.md#reproduce-the-comparison).

Use Rust and Python 3.12 or newer. All evaluation runs offline, using
only standard libraries. In Bash, with the input files already available,
run the following commands from the repository root.

```sh
baseline=$(mktemp -d)
git archive 49c0114 | tar -x -C "$baseline"
cargo build --release --frozen --manifest-path "$baseline/Cargo.toml" \
  --target-dir "$baseline/target" --example evaluate
old="$baseline/target/release/examples/evaluate"

for dir in "$baseline" .; do
  python3 -B "$dir/evaluation/benchmark.py" guitarset /path/to/GuitarSet
  python3 -B "$dir/evaluation/benchmark.py" guitarset /path/to/GuitarSet --clips 6 10 55
  python3 -B "$dir/evaluation/fmak.py" /path/to/fma_metadata.zip /path/to/fmakv2.csv
done
```

GuitarSet uses `annotation.zip` and `audio_mono-mic.zip`. The FMA run needs
only the metadata archive and annotations CSV. The scripts check input
checksums and record alignment.

### Comparing your own WAVs

Use authorized integer PCM WAVs. Keep the private manifest outside the
repository. The header below is literal. Separate fields with tabs and
use absolute paths or paths relative to the manifest.

```tsv
group	query	candidate
vocal	song-a.wav	backing-a.wav
arrangement	day-b.wav	night-b.wav
		other-c.wav
		other-d.wav
		other-e.wav
```

```sh
python3 -B evaluation/versions.py /path/to/pairs.tsv --baseline "$old"
python3 -B evaluation/versions.py /path/to/pairs.tsv --baseline "$old" --sections
python3 -B evaluation/stability.py /path/to/pairs.tsv --baseline "$old"
cargo build --release --frozen
python3 -B evaluation/sampling.py local /path/to/pairs.tsv --cli target/release/sonorill
python3 -B evaluation/sampling.py guitarset /path/to/GuitarSet
```

- Each row supplies one candidate. Give the group and query for each
  designated pair. Leave the first two fields blank for additional
  candidates. Supply at least one query and five candidates.
- Identical PCM is rejected. Check different encodings or masters manually.
  Input order is shuffled with seed 42 to reduce bias in tied rankings.
- `--sections` uses both columns, requiring at least five recordings of 60
  seconds or longer with distinct pairs of excerpts. The first copy of
  each pair is kept. The optional `--baseline` reports agreement on common
  pairs and checks whether all rankings stayed identical.
- `stability.py` (added in `7617669`) accepts either a TSV or a directory
  of WAVs. It measures one-second offsets at confidence thresholds from
  0 to 0.5 in increments of 0.05.
- Results from `versions.py` include group labels. Choose nonidentifying labels. Ranking every
  candidate takes quadratic time and space. Private recordings, manifests
  and per-track output are excluded from this repository.

`sampling.py local` accepts the same TSV or a WAV folder, using recordings
of at least 60 seconds. The optional `--cli` compares keys and confidence
from direct seeks to the supplied PCM excerpts and also compares the two
methods against full-track estimates.

### Credits

- Defferrard et al., [FMA](https://github.com/mdeff/fma), ISMIR 2017.
  [Feature extraction](https://github.com/mdeff/fma/blob/master/features.py).
- Wong and Hernandez, [FMAK](https://zenodo.org/records/10719860), ISMIR LBD
  2023. Kong et al., [STONE](https://doi.org/10.48550/arXiv.2407.07408),
  ISMIR 2024. [FMAKv2 annotations and revisions](https://zenodo.org/records/12759100).
- Xi et al., [GuitarSet](https://zenodo.org/records/3371780), ISMIR 2018.
