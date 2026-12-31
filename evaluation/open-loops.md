# Key estimates for complete CC0 loops

[日本語](open-loops.ja.md) · [Evaluation index](README.md) · [Usage](../README.md)

> This page preserves the acquisition protocol and its original results. See [v2 regression results](loop-calibration-v2.md) for the current coefficients.

The original benchmark compares `2d94cfa` and `ff43afc` on the **same 59
loops**. Both builds gave the counts below. The result depends strongly on
the source. The 24 synthesized Pulse chord loops cover only three minor
keys. The five Microlag loops with explicit major or minor labels include
two major keys. Neither source establishes accuracy across all keys.

**Scope.** Apple Loops and all data derived from them are excluded from
tuning, validation and regression testing. This includes clips, converted
files, labels, features, splits and historical target scores. Disregard the
loop protocols and results in the legacy reports for those purposes. Start
with an empty external directory. No earlier audio, manifests or caches
are needed.

## Results

A row counts each original once. Tonic ignores mode. An exact key requires
the tonic and mode. Unknown predictions count as misses. A dash means
the group has no reference mode for scoring. Rows below 8 seconds are
subsets, determined from the original frame count and sample rate. Exactly
8 seconds belongs to the longer group.

| Group | Length | Tonic | Exact key | Unknown | Equal reports after rotation |
| --- | --- | ---: | ---: | ---: | ---: |
| Pulse chords | All | 24/24 | 24/24 | 0 | 104/104 |
| Pulse chords | < 8 s | 8/8 | 8/8 | 0 | 72/72 |
| Pulse bass, mode hidden | All | 24/24 | — | 0 | 104/104 |
| Pulse bass, mode hidden | < 8 s | 8/8 | — | 0 | 72/72 |
| Microlag major/minor | All | 1/5 | 1/5 | 2 | 31/31 |
| Microlag major/minor | < 8 s | 0/3 | 0/3 | 2 | 27/27 |
| Microlag named modes | All ≥ 8 s | 2/5 | — | 0 | 10/10 |
| Microlag tonic tag only | All < 8 s | 0/1 | — | 1 | 9/9 |

On the Microlag major examples, exact keys were correct for 0/2 with one
unknown. On the minor examples the counts were 1/3 and one unknown. The
two known errors comprised one relative key and one other tonic.

We start a complete cycle at frame zero and at one and two thirds, rounding
down to whole frames. Below 8 seconds we also test all seven nonzero eighths.
Each cut moves the prefix to the end. A change in any JSON field fails the
run. Each build passed 258/258 comparisons on the original cycles, including
stable wrong estimates and abstentions.

### Transposition

For each shift we multiply the sample rate by `2^(semitones/12)` and round
to the nearest hertz. This changes tempo and duration too. We shift the
reference tonic and keep the original length group. For **each direction**
every build passed 59/59 comparisons of the full report at the original
seam and half a cycle later.

The table gives **−2 / +2 semitones** in that order. Each side uses the
same number of original cycles shown in the second column. A stable result
means that the original estimate moved by the expected interval, with
unchanged mode for full-key groups. Unknown on either side fails this
test. A wrong prediction can remain stable.

| Group | N | Tonic correct | Exact key | Unknown | Stable |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pulse chords | 24 | 24 / 24 | 24 / 24 | 0 / 0 | 24 / 24 |
| Pulse chords < 8 s | 8 | 8 / 8 | 8 / 8 | 0 / 0 | 8 / 8 |
| Pulse bass | 24 | 24 / 24 | — | 0 / 0 | 24 / 24 |
| Pulse bass < 8 s | 8 | 8 / 8 | — | 0 / 0 | 8 / 8 |
| Microlag major/minor | 5 | 1 / 1 | 1 / 1 | 1 / 1 | 3 / 3 |
| Microlag major/minor < 8 s | 3 | 0 / 0 | 0 / 0 | 1 / 1 | 1 / 1 |
| Microlag named modes ≥ 8 s | 5 | 2 / 2 | — | 0 / 0 | 5 / 5 |
| Microlag tonic tag only < 8 s | 1 | 1 / 0 | — | 0 / 1 | 0 / 0 |

## Sources and selection

Acquired on 2026-12-30 UTC. [loop_sources.py](loop_sources.py) pins the kit IDs,
WAV names, reference labels and SHA-256 hashes of the selected audio.
The two collections use [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
We credit both sources for reproducibility. CC0 requires no attribution.
Labels are factual key names supplied by the publishers. We did not verify
them by ear. We publish identifiers, checksums, the scoring method and
aggregates. Keep all audio outside the repository.

1. **StudioSphere Pulse Open Loops**, original kits, manifest format 1.
   Use *Download kit* on the [official kits page](https://pulse.studiosphere.space/open-loops/kits)
   for each pinned kit. Respect [Pulse terms §3](https://pulse.studiosphere.space/terms)
   and pause if rate limited. Save each ZIP in `pulse/` as `<kit_id>.zip`.
   The kit's `LICENSE.txt` dedicates the original synthesized audio under CC0.
   The [part page](https://pulse.studiosphere.space/open-loops/pol-original-copper-step-140-chords)
   and `manifest.json` supply the kit key and role. We use only these facts
   from the metadata. Exclude uploads, demos and both unselected parts
   in each kit. Use the unchanged four-bar `chords.wav` for full keys and
   `bass.wav` for tonic scoring with the mode hidden. In each of eight
   families the 96, 120 and 140 BPM versions are C minor (10 s), A minor
   (8 s) and D minor (about 6.86 s). All short Pulse examples share D minor.
2. **Stargate Sample Pack / Microlag**, revision `dbfd6ec52d4ed53b60bdbea5fc6adf295127c027`.
   Save the 11 listed files from [Loops](https://github.com/stargatedaw/stargate-sample-pack/tree/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/stargate-sample-pack/microlag/Loops)
   unchanged in `microlag/`, retaining the literal `#` in the F-sharp name.
   Check the [pack policy](https://github.com/stargatedaw/stargate-sample-pack/blob/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/README.md)
   and [CC0 license](https://github.com/stargatedaw/stargate-sample-pack/blob/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/LICENSE)
   for the contributed samples. The annotations are pitch and mode tokens
   in those filenames. There is no separate annotation file. Use the
   [GitHub terms](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service)
   and [acceptable use policy](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies)
   for access. Of 24 files we exclude 11 drum loops, one effect and one
   half-diminished chord. Only literal Major or Minor immediately after
   the tonic qualifies for key scoring (A and F# major, B, C and C# minor).
   Five named modes contribute only their tonic (C, D, D#, E, F). One
   ambience file names only A. We normalize Db to C# and Eb to D#.

**Split.** All 59 files are reserved for evaluation. Zero files go to
parameter tuning. Keep each Pulse family together across tempos, parts and
transformations, and keep the Microlag pack together. Any future tuning
requires independent families. The 59 files had distinct PCM. Versions,
cuts and pitch shifts do not increase the number of independent examples.

## Reproduce the comparison

Use Python 3.12 or newer, the standard library, Git history containing both
revisions and Rust [as required by Sonorill](../README.md). Start in a
checkout containing this report. Set `source` to the external directory
prepared above. The export directory must be new and outside the checkout.

```sh
source=/absolute/path/to/cc0
work=$(mktemp -d)
for rev in 2d94cfa ff43afc; do
  mkdir "$work/$rev"
  git archive "$rev" | tar -x -C "$work/$rev"
  cargo build --frozen --release --bin sonorill \
    --manifest-path "$work/$rev/Cargo.toml" --target-dir "$work/$rev/target"
done
old="$work/2d94cfa/target/release/sonorill"
new="$work/ff43afc/target/release/sonorill"
python3 -B -m unittest discover -s evaluation
python3 -B evaluation/open_loops.py "$source" --export "$work/set" \
  --baseline "$old" --current "$new" > "$work/results.json"
```

[open_loops.py](open_loops.py) reads the allowlist in order and ignores other
files. It checks the Pulse license, origin, labels and roles, verifies all
selected WAV hashes and rejects duplicate PCM across the entire set.
It preserves samples, sample rate and channels. With only `--export`, it
writes the five groups as WAVs and UTF-8 `key/wav` or `tonic/wav` TSVs with
relative paths. Without `--export`, verified files remain temporary.
Both binaries receive the same WAVs via `--loop-key -`. For a regression
run, change only `new` to the path of the new release binary and record its
revision. To inspect a group separately, use [phase.py](phase.py).

```sh
python3 -B evaluation/phase.py loops "$work/set/microlag-keys/keys.tsv" \
  --include-long --divisions 3 --loop-cli "$new" --baseline-loop-cli "$old"
python3 -B evaluation/phase.py loops "$work/set/pulse-bass/tonics.tsv" \
  --tonic-only --divisions 8 --loop-cli "$new" --baseline-loop-cli "$old"
```
