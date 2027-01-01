# Sonorill

[日本語](README.ja.md)

Sonorill analyzes music and finds similar tracks in a local collection. It
estimates tempo and key, locates beats, measures levels, finds quiet passages
and summarizes waveform, spectrum and chroma. The Rust library and CLI
use only the standard library. The build and tests have no third-party dependencies.

**v0.1.0 requires Rust 1.87 or later.** Build from source or
[use the library from Git or a local checkout](#use-the-library). Registry publication is disabled
while we evaluate performance in a player.

Key and tempo estimates can be absent. Exact keys matched for 259 of 360
[guitar recordings](evaluation/tonic-artists.md). In the
[v2 loop evaluation](evaluation/loop-calibration-v2.md), keys matched for 24 of
24 synthesized Pulse chord loops and 0 of 5 Microlag loops with explicit
major or minor labels. These counts include unknowns as misses.
Search scores describe
audio similarity. They do not predict a listener's preferences.

## Try it

With a Rust toolchain installed, run the built-in example from this checkout.

```sh
cargo run --frozen --quiet --release -- --demo
```

The demo analyzes one second of a 750 Hz tone at half amplitude, with 250 ms
of silence on each side. Look for `dominant_hz` of 750, `peak_dbfs` near −6.02
and `silence_frames` of `[[0, 12000], [60000, 72000]]`. No audio device is used.

To test beat detection, run `target/release/sonorill --demo-beats`. The first
of twelve clicks is at frame 12,000 (0.25 s at 48 kHz). Each subsequent click
is 24,000 frames later, giving 120 BPM. The steady tone above has no tempo.

Run `target/release/sonorill --demo-key` to analyze a C–F–G–C progression.
Look for `"key": "C major"` and the strongest chroma values at C and G.

Run `target/release/sonorill --demo-similar` to rank three synthetic tracks
against a 220 Hz pulse at 120 BPM. The 220 Hz track at 122 BPM comes first.

Run the same executable on a WAV file or a pipe. The CLI writes one JSON object
to stdout and reports errors on stderr with a nonzero exit code.

```sh
target/release/sonorill track.wav
target/release/sonorill --waveform track.wav > report.json
target/release/sonorill - < track.wav
```

## Find similar tracks

Give the query WAV first, followed by files or directories. Choose a
profile for the task or set individual weights with `--weights`.

```sh
target/release/sonorill --similar --limit 5 track.wav ./music
target/release/sonorill --similar --profile arrangement --limit 5 track.wav ./music
target/release/sonorill --similar --profile sound --limit 5 track.wav ./music
target/release/sonorill --similar --profile discovery --limit 5 track.wav ./music
target/release/sonorill --similar --profile style --limit 5 track.wav ./music
target/release/sonorill --similar --weights tempo=3,timbre=1 track.wav a.wav b.wav
```

| `--profile` | Rust API on `SimilarityWeights` | Use case |
| --- | --- | --- |
| `balanced` (default) | `BALANCED` | General music search |
| `arrangement` | `ARRANGEMENT` | Other arrangements with similar pitch movement and changes in level |
| `performance` | `PERFORMANCE` | Other performances in a similar key and tempo |
| `sound` | `SOUND` | Other pieces with similar instrumentation or production |
| `discovery` | `DISCOVERY` | Other pieces with similar timbre, rhythm and changes in level |
| `style` | `STYLE` | Other pieces with similar rhythm and level changes |
| `segment` | `for_segment(&query)` | Other excerpts of the same recording |

Use `discovery` to compare instrumentation, rhythmic feel and dynamics
across keys and recording levels. The engine does not inspect tags. To
exclude the query artist, filter your catalog before searching.

For example, pass `SimilarityWeights::STYLE` as the last argument to
`find_similar`. Profiles only change the weights. You can reuse the same
features across profiles. `sound` ignores the BPM comparison. `style` ignores
absolute chroma and does not classify genres.

Try `arrangement` for [versions with similar sections](evaluation/parallel-keys.md).
For different pieces with similar instrumentation and production, try
`sound`. In a [cross-album check](evaluation/tonic-albums.md), it retrieved
the other song by the same artist in the top five for 80 of 270 queries
among 124–135 candidates. The analyzer only uses the audio.
Use `--work-map` to look for other works. It excludes all versions of the
query work, including arrangements.

The JSON `matches` array contains up to ten results by default, ordered by
descending `score` and then by absolute `path`. Each result includes the
individual scores in `components`. A score closer to 1 means a closer match.

| Component | Balanced | Arrangement | Performance | Sound | Discovery | Style | Segment | Features compared |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `timbre` | 35 | 5 | 5 | 75 | 60 | 10 | 30 / 20 | Changes in 24 bands, seven-band power overlap, brightness, bass fraction and MFCCs |
| `harmony` | 15 | 40 | 40 | 10 | 0 | 0 | 45 / 35 | Chroma overlap and ordered changes in pitch-class balance |
| `tempo` | 10 | 5 | 40 | 0 | 5 | 10 | 5 / 30 | Log BPM ratio, scoring 1 at equal speed and 0 at half or double speed and beyond |
| `rhythm` | 10 | 10 | 5 | 5 | 15 | 35 | 5 | Repeated attacks, pulse regularity, density and relative beat intervals |
| `energy` | 10 | 5 | 5 | 5 | 0 | 5 | 10 | Overall intensity |
| `structure` | 20 | 35 | 5 | 5 | 20 | 40 | 5 / 0 | Level contour, dynamics, contrast and complexity |

The two segment weights apply to queries with fewer than 16 detected beats
and to queries with 16 or more, respectively. Resolve the weights once per
query with `SimilarityWeights::for_segment(&query)`. All candidates then
use those weights.

For `timbre`, changes in the relative amplitudes of 24 bands contribute
up to 75% of the base spectral score. Three quarters of the change distance
compares bands at the same frequencies. The rest compares the sorted
amounts of change. For example, movement concentrated in one band still
looks similar when the instrument plays in another register. When both
signals change very little, spectral balance carries more weight. The hop
is 2,048 frames, so sample rate differences can affect this comparison.

For short excerpts, `timbre` also compares the contrast between neighboring
frequency bands (up to 12.5%) and how evenly the spectrum changes across
frequency and time (up to 25%). Both comparisons fade in from 2 to 4
seconds, reach full weight at 4–8 seconds and fade out by 16 seconds.
They require a much longer reference. For a six-second excerpt, the
extra weight is zero up to 48 seconds of reference audio and reaches
full strength at 96 seconds. For longer excerpts these thresholds scale
with the excerpt length. Swapping the inputs gives the same timbre score.

For `rhythm`, start with 60% beat interval overlap and 40% pulse regularity
and density. Measure intervals in sixths of each track's beat. If beats
are missing, use regularity and density for the base score. When both tracks
have onset correlations at lags of about 10–360 ms, compare them relative to
their combined strength, with a floor for weak patterns. If this timing score
is lower than the base score, subtract 75% of the gap. This works even
without a BPM.

For `structure`, compare levels across 16 equal sections. When the shorter
recording fits within one section of the longer one, split the contour weight
equally between contrast and complexity. Fade the positional comparison back
in over the next section. For example, against a 160-second recording, a
six-second clip ignores contour order and a 20-second clip uses its full
weight. To exclude a clip's source recording from the results, give both
the same work ID.

For recordings of comparable length, Sonorill also compares changes in
pitch and level over 16 sections. These comparisons fade in as the shorter
recording goes from 32 to 64 seconds. The excerpt limit above also applies.

- `harmony` combines global chroma overlap with changes around the mean
  of each pitch class. If pitch movement goes beyond changes in level
  and lines up well under a single transposition, the shifted comparison
  can close up to half the gap to a direct match. A different song form
  or a changing transposition can still defeat the comparison.
- `structure` considers whether the levels rise and fall together. Nearly
  flat levels have little influence. A large difference in duration can
  halve the support from aligned level changes.
- `timbre` uses mel-frequency cepstral coefficients (MFCCs) when both
  recordings support them. Short clips use the spectral score multiplied
  by `0.875 + 0.125 × MFCC similarity`. With enough context, the comparison
  shifts to 12.5% spectral score, 50% spectral envelope and 37.5% shared
  variation between nearby MFCCs. The transition uses the same duration
  limits as `harmony`. Without the correlations, the short-clip formula
  still applies. MFCCs require at least 22,050 Hz, sufficient FFT resolution
  and at least two windows with energy in the measured frequency range.

When both tracks have MFCCs and correlations, long-track timbre also
compares intermittent changes in 24 bands. `report.texture.spectral_modulation`
divides the RMS change in each band's relative amplitude by its mean plus
0.0025. The correction is at most ±3/128 of the timbre scale. It drops out
if a descriptor is missing or the shorter track lasts 32 seconds or less.

In Rust, `report.texture.mfcc` holds means and standard deviations of 19
coefficients. `mfcc_correlations` describes how 51 pairs of orders change
together. `pitch_contour` summarizes pitch movement in 16 sections.
Each has fixed size and is `None` when unavailable.
`Mfcc::from_stats` accepts external means and spreads. Compare statistics
computed with matching filter banks and conventions. If you replace `mfcc`
with imported statistics, restore the corresponding correlations with
`MfccCorrelations::from_values(saved)` or leave them unset. It accepts
the 51 signed bytes from `values()` and rejects −128 or an incorrect length.
Excerpt scoring still needs `spectral_change` and `spectral_edges` on both recordings.

**Existing Rust code** that builds `Texture` with struct literals can add
`spectral_modulation: None` and, if needed, `mfcc_correlations: None`.
Alternatively, use `..Texture::default()`
to supply missing fields. A `Report` can still use `texture: Default::default()`.
The CLI JSON fields are unchanged.

Use either `--profile` or `--weights` once. Custom weights take integers
from 0 to 65535 and require at least one positive weight. Omitted weights
become zero. Missing BPM or chroma in either track gives a `null` component.
The score is the weighted mean of available components. Candidates with
no comparable weighted features are omitted.

Directory searches include `.wav` files recursively, ignoring extension case
and skipping symlinks within directories. Search uses UTF-8 paths, excludes
the query and analyzes each distinct path once per invocation. Silent and
unreadable candidate files produce warnings on stderr. A failed query or
missing input path stops the search.

### Favor tracks with shared neighbors

```sh
target/release/sonorill --similar --profile discovery --neighbors --limit 5 track.wav ./music
```

`--neighbors` reorders the first 48 matches. For each candidate, leave it
out and find the four closest tracks to the query and to that candidate
within the remaining shortlist. Take the original rank starting at one,
add one and divide by three for each shared track. Smaller values come
first. Ties and results beyond the first 48 keep their original order.
Even the first match can change. JSON `score` still describes the pair.

Filter the library before searching. `--work-map` groups recordings before
reranking and `--limit` applies last. Use only one of `--neighbors` and
`--diverse`. The Rust functions `find_neighbors` and `find_neighbors_by_work`
need at most 2,256 additional comparisons.

### Reduce repetition in a shortlist

```sh
target/release/sonorill --similar --diverse --profile sound --limit 5 clip.wav ./music
```

`--diverse` keeps the usual first result. For each later pick it maximizes
the query score minus one quarter of the highest similarity to any previous
pick. Every comparison uses the same weights. Unavailable comparisons add no
penalty. JSON `score` still measures similarity to the query, so the values
can increase between picks. Omit `--diverse` for descending score order.

In Rust, use `find_diverse` or `find_diverse_by_work`. With `--work-map`,
selection follows grouping by work. It uses linear memory and compares
each pick with the remaining candidates, so keep limits small for large
collections.

### Exclude other recordings of the same piece

Supply a work ID for each recording with `--work-map`. In this example,
the search skips `a-live.wav` and keeps the better match of `b.wav` and
`b-alt.wav`. The limit applies after grouping.

```sh
target/release/sonorill --similar --work-map works.tsv --profile sound --limit 5 music/a.wav music
```

```text
work	wav
w1	music/a.wav
w1	music/a-live.wav
w2	music/b.wav
w2	music/b-alt.wav
```

Use a UTF-8 file with the two headers shown above and literal tabs between
fields. Paths can be absolute or relative to the map. Each file must exist
and may appear only once. The map never adds files to the search. Each
unlisted file counts as a separate work.

In Rust, map each recording ID to its work with
`find_similar_by_work(&tracks, &query, 5, SimilarityWeights::SOUND, |id| work_ids[id])`.
This example assumes a copyable work ID for every recording. Ordinary
search excludes only the query ID.

## Use the library

To use the published source, pin the Git tag in your application's `Cargo.toml`.

```toml
[dependencies]
sonorill = { git = "https://github.com/nimiusrd/sonorill.git", tag = "v0.1.0" }
```

The `v0.1.0` tag predates `TrackFeatures::discovery_score` and
`MfccCorrelations::from_values`. To use those methods, point your
application at a local checkout of this revision.

```toml
[dependencies]
sonorill = { path = "../sonorill" }
```

Pass decoded, interleaved `f32` samples to one analyzer per track. Full scale
is 1.0. Values outside ±1.0 are retained. Use the original positive sample rate
and 1–32 channels. Chunks can end between channels.

```rust
use sonorill::Analyzer;

fn main() -> Result<(), sonorill::Error> {
    let mut analyzer = Analyzer::new(48_000, 2)?;
    analyzer.process(&[0.25, -0.25, 0.5])?;
    analyzer.process(&[-0.5])?;
    let report = analyzer.finish()?;
    assert_eq!(report.frames, 2);
    assert_eq!(report.peak, 0.5);
    Ok(())
}
```

For WAV, call `sonorill::analyze_wav(reader)` with any `std::io::Read`, such as
a buffered file. Both entry points return the same [Report](src/lib.rs).
The reader consumes the first `data` chunk following `fmt ` in a little-endian
RIFF/WAVE file. It accepts unsigned 8-bit PCM, signed 16/24/32-bit PCM and
32-bit IEEE float, including their extensible formats. Compressed audio and
RF64 require a separate decoder that supplies PCM.

In a player, run analysis on a worker. Processing can allocate and run
transforms. Memory for onsets, silence ranges and level summaries grows with
duration. Feed each frame once in source order. A seek or a repeated section
changes the result. A chunk containing NaN or infinity is rejected in full.

For repeated searches, store the fixed-size `TrackFeatures` returned by
`report.features()` in a `BTreeMap` keyed by track ID. Call
`find_similar(&tracks, &query_id, 5, SimilarityWeights::default())` to rank
other tracks without decoding them again. Compare two summaries directly
with `TrackFeatures::similarity`. Tracks at or below −60 dBFS peak return
`None`. The features have no stable format for storage on disk.

Use `query.discovery_score(&candidate)` to rank a library that mixes songs
and short clips. It starts with `DISCOVERY`, then subtracts up to 0.04 from
candidates shorter than a minute when the query is longer than a minute.
For queries between one and two minutes, closely matched tempos or similar
changes in the 24 frequency bands can soften this penalty for candidates
longer than 15 seconds when both BPMs are available. With a missing BPM,
the relief is at most one eighth of the penalty. Queries up to one minute
retain the original score.

For queries over 100 and under 120 seconds, a strong mismatch in rhythm
or band modulation limits the relief for clips shorter than 30 seconds.
For clips of 20 seconds or less, relief fades from 115 to 120 seconds
even when both tempos are known.

For queries longer than 105 seconds, a clip under 29 seconds can incur
an extra penalty within the same 0.04 limit. A large difference in band
modulation can trigger it. A smaller difference also requires a mismatch
in rhythm and structure. A close rhythm match or missing modulation data
prevents this extra penalty. The rule continues past two minutes so a
clip does not suddenly move up at that boundary.

For queries over two minutes, a dynamic recording that ends quietly
can recover the extra modulation penalty when the query also has clear
level changes and a similar balance of bass and other bands. The basic
duration penalty remains. Very brief candidates can lose more when the
query has a high RMS-to-peak ratio or their band powers differ. A close
match in band modulation helps once the clip spans more than one of
the query's 16 sections. These adjustments fade in from 120 to 128
seconds and use the same rhythm and missing-data safeguards.

For a query longer than two minutes, a clip shorter than both 12 seconds
and one query section can also lose points. This keeps fragments from
moving up when longer excerpts move down. For clips under 48 seconds,
the method checks high scores against the spectral envelope (MFCCs)
when the query exceeds two minutes plus 1.5 times the clip length.
This check fades out from 32 to 48 seconds as the usual timbre comparison
gets more context. Strongly matching band motion or a fade supported by
both tempo and rhythm can soften the discount. Missing MFCCs skip the
envelope check. Both rules require measured band modulation and spare
close rhythm matches. They share the 0.04 cap.

When the query exceeds two minutes and the candidate exceeds one minute,
the timbre adjustment can add up to 0.04. It looks for similar timbre and RMS-to-peak
ratios, then checks both average spectral change and intermittent attacks
across 24 bands. Uniform gain leaves the ratio unchanged. Missing spectral
change or modulation on either track disables the boost.

The boost fades in from 120 to 128 seconds for the query and from 60 to
64 seconds for the candidate. It closes at most a quarter of the gap to
1.0, so this adjustment alone can raise a score of 0.96 to at most 0.97.

Different mixes of the same performance can have different timbres. When
both tracks exceed two minutes and differ in length by less than one
second, the method also checks for matching versions. The tempos, beat
coverage and structure must agree. It compares the relative strengths of
the 12 pitch classes and how the level rises and falls across 16 sections.
A flat profile, missing tempo or too few observed beats disables this
adjustment. No key label or track metadata is required.

The larger of the two boosts wins. The version boost fades in as the
shorter track goes from 120 to 122 seconds. It can add at most 0.12 and
close at most three quarters of the gap to 1.0. For example, a score of
0.96 can rise to at most 0.99.

This Rust method is directional. Apply it to **every** candidate before
selecting the top results. The CLI, `find_similar` and `TrackFeatures::similarity`
use the original scores without these adjustments.

We tuned this heuristic on one local catalog of 9,076 tracks. Among 897
queries lasting 60 to under 120 seconds, 268 had a clip under 30 seconds
in the top five, down from 427 with unadjusted `DISCOVERY`. For the 505
queries with another title by the same artist on another album, top-five
matches rose from 96 to 98, with six gains and four losses compared with
unadjusted `DISCOVERY`.

For the 186 queries lasting 105 to under 120 seconds, clips under
30 seconds occupied 62 of 930 slots, down from 71 with `72292b2`.
Of 112 eligible queries, 33 returned a match, up from 31. Across all
queries lasting 60 to under 120 seconds, all 145 previously matching
pairs kept or improved their rank.

We compared the version adjustment with `a473e18` on the same catalog.
For 71 same-album pairs differing only by a subtitle, each track served
as the query once. The other version appeared in the top five for 69 of
142 queries, up from 20. No previous hit was lost. On the 27 pairs set
aside before tuning, hits rose from 13 to 25 of 54. All 49 gains came
from two albums. Tags defined evaluation groups only. These checks do
not establish how the ranking will perform on other catalogs or how
listeners will judge the results.

For queries of at least two minutes, another title from the same album
appeared in the top five for 2,524 of 7,164 eligible queries, up from
2,511. Clips under 30 seconds still occupied 650 of 36,280 slots. All
scores for queries or candidates up to 120 seconds stayed unchanged.

The [catalog example](examples/catalog.rs) reuses the same features for two searches.

```sh
cargo run --release --frozen --example catalog -- query.wav a.wav b.wav
```

## Track metrics

The eight [Sonorill metrics](src/metrics.rs) describe sound on a 0–1 scale.
These heuristics make no prediction about quality, preference or genre.

| Field under `metrics` | Calculation |
| --- | --- |
| `energy` | 35% RMS/peak, 35% attack activity, 20% BPM/240 (zero if unknown), 10% brightness |
| `brightness` | Log-scaled spectral centroid, reaching 1 at 8 kHz |
| `bass` | Power fraction below 250 Hz, including DC |
| `density` | Mean of spectral band diversity and attack activity |
| `rhythm` | Tempo confidence times the fraction of expected beats detected, capped at full coverage |
| `dynamics` | Twice the duration-weighted standard deviation of block RMS, divided by the strongest block RMS |
| `complexity` | 60% chroma diversity and 40% mean absolute change in relative block RMS |
| `contrast` | Difference between the highest and lowest relative section levels |

Diversity uses normalized Shannon entropy. Attack activity excludes the first
attack and saturates at eight per second. Analysis retains one power sum per
roughly 100 ms until the track ends. Blocks crossing a section boundary
contribute in proportion to their overlap. JSON `level_contour` (Rust
`report.metrics.level_contour`) gives the RMS of 16 equal sections in order,
relative to the loudest. Tracks peaking at or below −60 dBFS have zero
metrics and yield no search features.

## Read the report

A frame contains one sample from each channel at the same instant. Sonorill
accepts 1–32 channels and a positive sample rate. It rejects empty streams,
incomplete final frames and non-finite samples.

| JSON fields | Interpretation |
| --- | --- |
| `frames`, `sample_rate`, `channels`, `duration_seconds` | Duration equals frame count divided by sample rate. |
| `peak`, `rms` | Maximum absolute sample and root mean square over all samples. |
| `peak_dbfs`, `rms_dbfs` | 20 × log₁₀ of the matching linear amplitude. Zero maps to `null`. These are sample-level measurements. |
| `bpm` | One representative tempo in the range 40–240 BPM, or `null` if no stable pulse is found. |
| `tempo_confidence` | Periodicity score from 0 to 1. Higher values indicate stronger repetition. The score is zero without a tempo. |
| `beat_frames` | Ordered, zero-based frame indices. Divide by `sample_rate` for seconds. Empty without a tempo. |
| `chroma_labels`, `chroma` | Twelve pitch classes in ascending semitones from C, and their relative strengths across octaves. The strengths sum to one, or are all zero without pitched content. |
| `key` | Global tonic and mode, such as `F# minor`, or `null` for insufficient or ambiguous evidence. Accidentals use sharps. |
| `key_confidence` | A score between 0 and 1 based on the strongest profile match and its lead over the runner-up. Zero without a key. |
| `silence_frames` | Half-open ranges `[start, end)` lasting at least 100 ms where every channel stays at or below −60 dBFS. Divide indices by the sample rate for seconds. |
| `waveform`, `frames_per_bin` | With `--waveform`, up to 512 ordered `[min, max]` pairs across channels. The last bin may be shorter. Always available in the library. |
| `dominant_hz`, `centroid_hz` | Strongest bin center (including DC) and power-weighted mean frequency. Both are `null` for zero power. |
| `band_edges_hz`, `band_power` | Lower inclusive edges of seven bands and their fractions of total power. The last band includes Nyquist. Empty bands have zero power. |

The [FFT](src/spectrum.rs) uses 4,096 frames with a sine window and 50% overlap.
Zero padding covers both ends. Power is summed across channels so opposite
polarities cannot cancel. Bin spacing is `sample_rate / 4096` Hz. A 440 Hz tone
at 44.1 kHz can peak at 441.43 Hz. The strongest bin identifies a spectral peak,
which may be a harmonic of the perceived pitch.

## Tempo and beats

The library exposes `report.rhythm.bpm`, `report.rhythm.confidence` and
`report.rhythm.beat_frames` when analysis finishes. The [detector](src/rhythm.rs)
measures increases in the short-time spectrum about every 10 ms. It sums
small groups of input frames at high sample rates, retaining peak positions
in the original PCM. The [tracker](src/rhythm/pulse.rs) scores recurring
attack intervals over up to eight beats, then follows shifts in beat phase.
Only observed attacks can become beats. A missing hit or a long rest can
leave a gap in the list.

At least four aligned attacks are required. On short clips, longer intervals
have fewer opportunities to repeat. The tracker compensates for this effect
and gives less emphasis to the first attack, since a cut can start between
beats. Two seconds may contain too few beats. In the [recording benchmark](evaluation/README.md)
tempo estimates were more accurate on full performances.

Very quiet or unmetered audio may yield no estimate. The score measures
repetition and has no probability
interpretation. Strong subdivisions can double the estimate, and prominent
accents can halve it. For music that changes tempo, the report describes one
prevailing pulse and may omit sections that do not follow it.

The PCM buffer scales with channel count. The waveform merges neighboring
bins as needed. Memory for silence ranges, candidate attacks and detected
beats scales with the number of events. Run analysis on a worker if playback
has a real-time deadline.

## Chroma and key

In Rust, `report.tonality.chroma` follows `sonorill::PITCH_CLASSES` order.
`report.tonality.key` is an `Option<Key>` with a tonic and a `Mode` (major or
minor). The corresponding score is `report.tonality.confidence`.

The [chroma extractor](src/tonality.rs) interpolates spectral peaks between
FFT bins and groups notes from A1 through A7 by pitch class, using equal
temperament with A4 at 440 Hz. At input rates of 22,050 Hz or higher, a
low-pass filter and decimation improve low-note resolution for chroma.
The full-band spectrum uses the original sample rate.

Each window gives less weight to likely overtones and to frequencies close
to the boundary between two notes. Compressing the window level keeps a
single loud attack from dominating the chroma.

For key estimation, a pitch class gains extra support when its third or
fifth sounds at the same time. The estimator correlates these strengths
with [major and minor templates](src/tonality.rs) rotated through 12 tonics.
It needs at least 200 ms of audio and a clear best match. If exactly three
pitch classes stand out, they must form a major or minor triad. A single
sine wave can have strong chroma and no key. The score is a heuristic.
Relative keys can be hard to distinguish, and a single estimate cannot
describe key changes.

The key path favors clear chords over quiet tails. It compresses the
accumulated root evidence so a persistent bass or lead is less likely to
dominate. For close relative keys it uses both the whole recording and the
ending. For example, the tonic triads of C major and A minor share C and E,
so G versus A helps distinguish them. A short excerpt may end on a different
chord from the recording. The key adjustment leaves the reported chroma
and search features unchanged.

For short excerpts the key estimator samples the pitch signal every 512 frames
instead of every 2,048, admits weaker peaks gradually and gives the ending
less influence. This reduces sensitivity to the alignment of a cut with an FFT
window. The extra evidence fades out from six to eight seconds. It leaves
the reported chroma, spectrum and other features unchanged. For streams
of unknown length, the extra pass keeps 1,536 samples per channel and
runs only near the start. WAVs of eight seconds or more skip it entirely.

For excerpts under eight seconds with at least four prominent pitch classes,
the estimator also looks for simultaneous minor thirds and perfect fifths.
It favors the original profile and cadence when the number of active pitch
classes stays nearly constant. This adjustment tapers from six seconds to
zero at eight seconds. A passage can be in a different key from the whole
piece. Analyze the full recording when you need its global key.

For recordings over 20 seconds with four or more prominent pitch classes,
the estimator compares each possible tonic across the recording and near
the ending. This evidence grows to full strength at 26 seconds and applies
equally to the major and minor candidates for each tonic. The estimator
also compares the bass with simultaneous perfect fifths to distinguish a
tonic from a prominent dominant. This comparison draws on the entire
recording, so its weight grows faster than the ending's between 20 and 26
seconds. A strong concentration of fifths on one pitch reduces the influence
of other bass notes on that candidate. The vote fades when pitched peaks
explain little power or many windows contain five or more strong pitch classes.

For **parallel keys** such as C major and C minor, the estimator may
reconsider the mode once the tonic is established and at least four pitch
classes stand out. For ordinary recordings it compares the sixths and
sevenths when the thirds are unclear, a strong bass supports the tonic
and that tonic grows stronger near the end. The correction fades in from
six to twelve seconds. It preserves the tonic and abstentions. A change
of mode cannot increase confidence.

For an existing histogram, `Tonality::from_chroma(bins)` normalizes twelve
nonnegative finite values in C-to-B order. It returns `None` for invalid
input. Silence and ambiguous distributions give a valid result with no key.
Without the simultaneous notes in each window, the matcher gives more
weight to the tonic as pitch classes become more evenly represented.
Reanalyzing `report.tonality.chroma` can give a different key from PCM.

### Analyze one complete loop

```sh
target/release/sonorill --loop-key loop.wav
target/release/sonorill --loop-key - < loop.wav
```

Use this when you have one complete cycle and its starting point is arbitrary.
The [loop analyzer](src/loops.rs) aligns the cycle to a high-power frame and
breaks ties by comparing complete frames and their successors. A rotation by
any whole number of frames gives identical `key`, `key_confidence`, `chroma`
and `chroma_labels`. A key can still be wrong or `null`. Trimming, crossfading
or adding samples changes the cycle. Use ordinary analysis for a song excerpt
with a meaningful ending.

The loop estimator uses separate major and minor profiles. It gives the
tonic more weight and treats the seam as an arbitrary cut. With four or
more prominent pitch classes, it checks whether a recurring bass note
also has support from the root, third and fifth across the cycle. Where
peaks explain little power, simultaneous minor thirds and perfect fifths
help distinguish a root from its fifth. For relative
keys sharing a scale, such as C major and A minor, it also compares the
lowest clear pitch across windows. When all seven degrees and several
simultaneous notes are present, the bass under the supporting chords
also helps. A flat seventh can favor minor when neither third is clear.
To distinguish parallel keys it also weighs the thirds in the bass and
the relative strength of the sixths. Where both thirds occur, a flat
sixth or seventh can help discount a possible harmonic of the tonic.
When a brief third sounds with the selected tonic and fifth, the estimator
reduces the influence of a conflicting sixth. If the mode still stands,
a clear triad can challenge the original score gap on its own. If an initial
minor decision survives both comparisons, a clear major third persisting
across adjacent windows after overtone suppression can weaken the influence
of a flat seventh. Each comparison uses the original gap independently.
These adjustments preserve the selected tonic, abstentions and public chroma.

In Rust, call `Tonality::from_loop(sample_rate, channels, &pcm)?` on interleaved
`f32` samples. The input stays in place. `sonorill::loop_wav_key(reader)?` and
the CLI buffer up to 8,388,608 decoded samples in total (32 MiB of PCM).
The normal WAV reader continues to stream.

### Check a key across sections

Analyze the full track by default. To accept a key only when two excerpts
agree on both tonic and mode, run the following command.

```sh
target/release/sonorill --check-key 20 track.wav
```

The number is the total length in seconds **per estimate**. This example
requires at least 40 seconds in a seekable WAV. It reads eight disjoint
five-second slices, grouping slices 1, 4, 6, 7 and slices 2, 3, 5, 8. The JSON
includes both keys and confidence scores in `estimates`. The top-level
`key` is null on disagreement or a missing estimate. Both estimates can
make the same mistake. See [results on recordings](evaluation/key-stability.md#checking-keys-across-slices).

In Rust, use `sonorill::check_wav_key(reader, 20)?.key()`. For decoded PCM,
`KeyCheck::ranges(total_frames, frames_per_estimate)` gives the two sets of
ranges. Feed each set to a separate `Analyzer` in time order. Joins disrupt
beat timing and break the correspondence with original timestamps.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --frozen --all-targets --all-features -- -D warnings
cargo test --frozen
cargo test --release --frozen
cargo doc --frozen --no-deps --lib
cargo tree --frozen -e all
```

The dependency tree should contain only Sonorill. The test suite generates its
own signals and WAV fixtures. Cargo forbids unsafe code in all targets.

Run `python3 -B -m unittest discover -s evaluation` with Python 3.12 or later
to test the optional evaluation scripts. Keep private recordings and manifests
in the ignored `evaluation/local/` directory.

### Measure processing time

```sh
cargo run --release --frozen --example throughput
```

The [timing example](examples/throughput.rs) warms up once per case. It reports
the median time for five runs on 180 seconds of stereo PCM at each sample rate.
The input repeats one second of filtered noise and bursts. Each block contains
up to 1,024 frames. The measurement includes constructing the analyzer,
processing, finishing and extracting features.

The search measurement takes the median of 11 top-five `DISCOVERY` queries
on 1,000 and 10,000 entries built from 16 synthetic summaries. The reported
size of a single summary excludes map and ID overhead. Measure decoding, disk
access, memory and playback under load separately in the host application.

## Accuracy on recordings

[A brief major third against a flat seventh](evaluation/loop-seventh.md)
reports 59→117 exact matches on 3,072 synthetic loops with one major third,
a flat sixth and a flat seventh. Accuracy remains low at 3.81%. Parallel major
matches rose from 6,366 to 7,031 of 23,040. Tonics and abstentions did not
change. CC0 exact matches stayed at 24/29.

[Reconsidering the mode at a fixed tonic](evaluation/loop-margin.md) previously
raised parallel matches from 4,258 to 4,669 on 12,288 other synthetic loops.
The 768 cases with a single major third, flat sixth and flat seventh had zero
matches then. The new comparison recovers ten of those cases.

[The previous parallel loop study](evaluation/loop-mode.md) examines a brief third against a conflicting sixth.
On 13,824 held-out examples from six families, exact matches rose from 5,873
to 6,140. CC0 exact matches stayed at 24/29.

[Loop calibration v2](evaluation/loop-calibration-v2.md) covers the tonic and fifth
constraint, short pedal validation and regressions on parallel keys.
See also the [59-loop CC0 protocol](evaluation/open-loops.md) and the
[reason for holding v1](evaluation/loop-calibration.md).

[Tonic stability and cross-artist search](evaluation/tonic-artists.md)
separates accuracy from consistency across edits and measures same-genre
retrieval with different artists and albums.

[Tonic estimation and cross-album search](evaluation/tonic-albums.md)
compares correct tonics, full keys, stability after moving a cut and
retrieval of other songs on different albums from decoded audio.

[Parallel keys, alternate arrangements and cross-album retrieval](evaluation/parallel-keys.md)
covers major/minor errors, stability across cuts, two-way retrieval of
arrangements and matches on other albums.

[Loop accuracy and search by excerpt position](evaluation/loop-accuracy.md)
reports correct keys, abstentions, the weakest query positions and how
often moving an excerpt changes a successful search into a miss or vice versa.

[Loops, shifted excerpts and similar tracks](evaluation/loop-stability.md)
compares key agreement with correctness, and reports both gains and losses
in the top five for different works.

[Short excerpts and retrieval across works](evaluation/short-excerpts.md)
covers relative-key errors on 3–10 second excerpts and the `sound` and
`style` profiles, including held-out players and works.

[Minor keys, relative keys and retrieval across different works](evaluation/relative-keys.md)
compares exact keys, relative-key errors and abstentions. The search evaluation
excludes all versions of the query work and measures matching artists or styles.

See [key stability and alternate versions](evaluation/key-stability.md)
for vocal and instrumental pairs, arrangements, excerpt consistency, and a
local evaluation recipe with a private TSV file.

For results on real recordings and instructions for comparing releases, see
[Evaluation on GuitarSet and local WAVs](evaluation/README.md). The optional
evaluation uses Python's standard library for scoring. Audio stays local.

## License

Licensed under either the [MIT License](LICENSE-MIT) or the
[Apache License, Version 2.0](LICENSE-APACHE), at your option.
