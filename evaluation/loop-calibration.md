# Independent calibration of key estimation for complete loops

[日本語](loop-calibration.ja.md) · [Preregistered plan and full domains](calibration-plan.md) · [Evaluation index](README.md)

> **Archived v1 report.** Production status and instructions below refer to the merge of PR #4. Run the original commands in a worktree created with `git worktree add --detach ../sonorill-v1 8bd46a9db8f19a1bf9a2302aca325ded793440d8`. See the [current v2 evaluation](loop-calibration-v2.md).

**Adoption is on hold.** On 31 December 2026 we selected a vector using synthetic exercises alone. It maintained both tonic and exact accuracy on 59 CC0 loops but lost a distinction between a tonic supported by its triad and an equally frequent fifth in the bass. The [frozen proposal](calibration/locked.rs) remains available for study. The [library](../src/tonality/tuning.rs) retains the previous values. The provenance concern for the active values remains open.

## Sequence and independence

1. [Issue #2](https://github.com/nimiusrd/sonorill/issues/2) and [PR #3](https://github.com/nimiusrd/sonorill/pull/3) replaced the evaluation set. We audited baseline `f88faca` and its history. Commit `1765c17` separated the loop settings from those for ordinary recordings. Tests that asserted literal cap and threshold values now check saturation, half-strength midpoints and disappearance of the correction. The required tonic ordering and key identities are unchanged. All 179 tests passed with the previous values.
2. Commit `e9e7d28` fixed the [plan](calibration-plan.md), scope and exclusions, generator, family split, search domains, objective and hold criteria. The earlier Apple Loops reports remain historical records. The search used no earlier audio, derived material, splits or scores as inputs or targets.
3. [calibrate.py](calibrate.py) omits the library's parameter file from the temporary search build. It supplies [independent proposals](calibration/space.rs) for two pitch profiles and 33 scalars. No audio files enter this step. For each exercise it takes FFT output before peak selection and evaluates the product of five bass thresholds, three soft floors and four crossfade widths. Only statistics needed for the key decision are reused in memory.
4. Seed SplitMix64 with `0x534f4e4f52494c4c` XOR the trial index. Of 1,048,576 draws, 21,406 passed the theory and evidence-direction checks. Trial **847817** won with group scores 11,300,635, 11,367,758 and 11,583,329. Their sum plus the minimum gives **45,552,357**. Direct analysis agreed on all training examples.
5. Commit `464be82` locked the vector before validation. Runs with five and three workers gave identical indices, scores and source bytes. The LF SHA-256 is `4cc8e08f4c0fab1b18030f54fa83e255b2b3be6d5fd59350dd084093563325a1`. No reselection or substitution followed validation. Commit `42c1b2e` held adoption.

## Sources and terms

- **Training and independent validation** use [original exercises v1](calibration/corpus.rs). The generator defines both the sounds and their labels from scales, chords and pulse patterns. It uses no samples, existing pieces, instrument libraries or third-party annotations. It shares the project's MIT OR Apache-2.0 license and requires no additional third-party credits. Of 40 families, 30 are for training and ten for validation. All pitch, instrument, tempo and rotation variants stay in the same family.
- **Alternatives considered.** We did not identify a suitable independent CC0 set with confirmed CC0 terms for both the audio and key labels. The [Freesound Loop Dataset](https://zenodo.org/records/3967852) has a noncommercial notice on the [provider page](https://mtg.github.io/mtg-toolbox/sample-packs/freesound-loop-dataset/). [Artificial Audio Multitracks v1.1.0](https://zenodo.org/records/5794629) lists [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) for the record containing mixes, stems and annotations including keys. [Zenodo terms 4 and 7](https://about.zenodo.org/terms/) distinguish the record's metadata from its files. AAM would also require selecting excerpts and verifying local labels. We preferred original synthesis over attributed data and used no audio or annotations from either alternative.
- **Regression only.** The [fixed 59-loop protocol](open-loops.md) and [loop_sources.py](loop_sources.py) specify acquisition and identities. We checked CC0-1.0 in the `LICENSE.txt` and format-1 manifest of each of the 24 original [StudioSphere Pulse Open Loops](https://pulse.studiosphere.space/open-loops/kits) kits. We used the accompanying factual key and part fields only, without assuming a separate license for annotations. Observe the access limits in [Pulse terms §3](https://pulse.studiosphere.space/terms).
- **Stargate Sample Pack / Microlag.** We checked the [distribution policy](https://github.com/stargatedaw/stargate-sample-pack/blob/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/README.md) and [CC0 license](https://github.com/stargatedaw/stargate-sample-pack/blob/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/LICENSE) at `dbfd6ec52d4ed53b60bdbea5fc6adf295127c027`. The 11 labels come from filenames in the distribution. See the [GitHub terms](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service) and [acceptable use policies](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies). Both audio sources use [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). Attribution is optional. We credit them for reproducibility. Every WAV matched its SHA-256, with no duplicate PCM.

## Library and proposed values

The before column remains active. Fixing each tonic at one uses correlation's scale invariance. Diatonic and alternate seventh bins receive weights at the given semitone offsets. Structural zeros stay out of the search. After normalizing the old profiles by their tonic, the major flat seventh is 0.25 in both versions. Of the 33 scalars, 27 differ and six independently agree. Joint selection does not identify an isolated accuracy effect for each number.

The [estimator](../src/tonality.rs) uses the groups below. The [plan](calibration-plan.md) gives the history and selection domain for each group.

| Code | Role |
| --- | --- |
| `ChromaAccumulator::add_window`, `KeyProfile::short_weight`, `estimate_key` | Bass and dense-window floors, crossfade, short-clip prominence and compression, correlations with `LOOP_MAJOR` and `LOOP_MINOR` |
| `Evidence::tonic_support` | Root weight, gain and upper bound of the combined bass and triad vote |
| `ChromaAccumulator::loop_evidence` | Shared-scale concentration and completeness, supporting chords, relative-key gain and cap |
| `ChromaAccumulator::refine_loop` | Absent-third and flat-seventh thresholds, gain and cap of the minor adjustment |
| `Evidence::parallel_support` | Thirds in the bass, sixths, leading tone, coverage, mixed-third penalty and parallel-mode bound |
| `PartialChords::loop_support` | Pair normalization, coverage, dominant comparison, contrast gain and cap |

| Semitones | Major before | Major proposal | Minor before | Minor proposal |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 5 | 1 | 5 | 1 |
| 1 | 0 | 0 | 0 | 0 |
| 2 | 2 | 0.1875 | 1.5 | 0.25 |
| 3 | 0 | 0 | 3.5 | 0.6875 |
| 4 | 3 | 0.8125 | 0 | 0 |
| 5 | 2 | 0.375 | 2 | 0.4375 |
| 6 | 0 | 0 | 0 | 0 |
| 7 | 4 | 0.875 | 3 | 0.8125 |
| 8 | 0 | 0 | 1.5 | 0.25 |
| 9 | 1.5 | 0.4375 | 0 | 0 |
| 10 | 1.25 | 0.25 | 2.5 | 0.25 |
| 11 | 2 | 0.25 | 0.5 | 0.0625 |

| Parameter | Before | Proposal | Role |
| --- | ---: | ---: | --- |
| `BASS_FLOOR` | 0.025 | 0.125 | Minimum evidence for the bass |
| `DENSE_FLOOR` | 0.5 | 0.25 | Soft peak floor in dense windows |
| `FADE_SECONDS` | 2 | 1 | Width of fade ending at 8 s |
| `MINIMUM_RELIEF` | 0.25 | 0.5 | Prominence relief on short cycles |
| `ROOT_INCREMENT` | 0.1 | 0 | Short-cycle root exponent increment |
| `ROOT_WEIGHT` | 2 | 2 | Root weight in a triad (independently unchanged) |
| `TONIC_GAIN` | 0.25 | 0.25 | Bass/triad gain (independently unchanged) |
| `TONIC_LIMIT` | 0.0625 | 0.03125 | Upper cap on tonic votes, responsible for the tie |
| `SCALE_SLOPE` | 10 | 5 | Shared-scale concentration slope |
| `DEGREE_FLOOR` | 0.05 | 6/56 | Threshold for the weakest scale degree |
| `CHORD_WEIGHT` | 1 | 0.75 | IV/V support |
| `RELATIVE_GAIN` | 0.25 | 0.375 | Relative-key bass gain |
| `RELATIVE_LIMIT` | 0.1 | 0.09375 | Symmetric relative-key limit |
| `THIRD_FLOOR` | 0.04 | 0.125 | Absent-third threshold shared by both corrections |
| `SEVENTH_FLOOR` | 0.04 | 1/12 | Flat-seventh saturation |
| `SEVENTH_GAIN` | 0.25 | 0.375 | Tonic gain with missing thirds |
| `SEVENTH_LIMIT` | 0.1 | 0.09375 | Flat-seventh vote cap |
| `MIXED_FLOOR` | 0.04 | 0.03125 | Mixed-third threshold |
| `COLOR_FLOOR` | 0.04 | 0.0625 | Flat-sixth/seventh mass threshold |
| `MODE_START` | 0.375 | 0.375 | Mode taper start (independently unchanged) |
| `MODE_END` | 0.5 | 0.875 | Mode taper end |
| `SIXTH_WEIGHT` | 1 | 2 | Sixth contribution |
| `MODE_GAIN` | 2 | 2 | Gain on bass thirds and sixth evidence (independently unchanged) |
| `LEADING_WEIGHT` | 1 | 1 | Leading-tone weight (independently unchanged) |
| `CONFLICT_GAIN` | 0.25 | 0.1875 | Mixed-third penalty gain |
| `CONFLICT_POWER` | 2 | 3 | Mixed-third exponent |
| `MODE_LIMIT` | 0.25 | 0.0625 | Symmetric parallel-mode bound |
| `PAIR_SHRINK` | 0.2 | 0.25 | Amplitude shrinkage in pair normalization |
| `PAIR_START` | 0.25 | 0.25 | Pair taper start (independently unchanged) |
| `PAIR_END` | 0.5 | 0.625 | Pair taper end |
| `DOMINANT_WEIGHT` | 0.5 | 0.25 | Indirect dominant contrast |
| `PAIR_GAIN` | 0.5 | 1 | Pair contrast gain |
| `PAIR_LIMIT` | 0.0625 | 0.125 | Symmetric pair limit |

Symmetric limits give the magnitude on either side of zero. The triad denominator is root weight plus two. The scale-concentration intercept is one minus slope. The tables include formerly implicit unit weights.

## Training and independent validation

Entries read before → proposal. Denominators include abstentions. Exact, relative and parallel counts use mode-labelled cases. Major and minor columns use their own mode totals. Short means less than eight seconds.

| Set | Tonic | Exact | Major | Minor | Unknown | Relative errors | Parallel errors |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Training | 2300 → 2353 / 2592 | 2268 → 2292 / 2304 | 1130 → 1145 / 1152 | 1138 → 1147 / 1152 | 282→238 | 3→0 | 0→0 |
| Training short | 1145 → 1194 / 1296 | 1120 → 1140 / 1152 | 558 → 569 / 576 | 562 → 571 / 576 | 143→101 | 1→0 | 0→0 |
| Training ≥8 s | 1155 → 1159 / 1296 | 1148 → 1152 / 1152 | 572 → 576 / 576 | 576 → 576 / 576 | 139→137 | 2→0 | 0→0 |
| Validation | 773 → 790 / 864 | 768 → 768 / 768 | 384 → 384 / 384 | 384 → 384 / 384 | 91→74 | 0→0 | 0→0 |
| Validation short | 387 → 404 / 432 | 384 → 384 / 384 | 192 → 192 / 192 | 192 → 192 / 192 | 45→28 | 0→0 | 0→0 |
| Validation ≥8 s | 386 → 386 / 432 | 384 → 384 / 384 | 192 → 192 / 192 | 192 → 192 / 192 | 46→46 | 0→0 | 0→0 |

Validation tonic accuracy rose from 89.47% to 91.44%. All 17 extra hits came from short pedal exercises without a third. Across the pedal group the result grew from 5/96 to 22/96, with 74 abstentions remaining. Both versions solved every labelled validation case. This ceiling prevents measuring any difference in relative or parallel discrimination here. Variants from one generator are correlated. These figures do not establish accuracy on recordings in general.

## CC0 regression and ordinary analysis

We used [the existing procedure](open-loops.md) and assigned length by original frame counts. There are three starting positions plus seven more on short loops. Transposition changes the sample rate, rounded to integer Hz. We checked a half-cycle rotation in each direction. Tracking measures consistency with the original prediction. Abstention on either input counts as a miss.

| Condition | Tonic | Exact | Unknown | Identical seams, both builds | Tracking |
| --- | ---: | ---: | ---: | ---: | ---: |
| Overall | 51 → 51 / 59 | 25 → 25 / 29 | 3→2 | 258/258 | — |
| Below 8 s | 16 → 16 / 20 | 8 → 8 / 11 | 3→2 | 180/180 | — |
| At least 8 s | 35 → 35 / 39 | 17 → 17 / 18 | 0→0 | 78/78 | — |
| −2 semitones | 52 → 52 / 59 | 25 → 25 / 29 | 1→1 | 59/59 | 56 → 57 / 59 |
| +2 semitones | 51 → 51 / 59 | 25 → 25 / 29 | 2→2 | 59/59 | 56 → 57 / 59 |
| Short −2 | 17 → 17 / 20 | 8 → 8 / 11 | 1→1 | 20/20 | 17 → 18 / 20 |
| Short +2 | 16 → 16 / 20 | 8 → 8 / 11 | 2→2 | 20/20 | 17 → 18 / 20 |

Original tonic accuracy stayed at 86.44%, exact accuracy at 86.21%. Pulse exact chords and bass tonics were each 24/24. Microlag exact accuracy was 1/5, modal tonic accuracy 2/5, with an abstention on the remaining tonic-only clip. Overall major accuracy was 0/2 and minor 25/27 in both builds. Only 20 examples were short. Closely related sounds from one pack dominate the sample.

Three Microlag predictions changed. The A major bass went from unknown to F# minor, increasing relative errors from one to two. Parallel errors stayed at zero. Both the F# major guitar and the guitar labelled with tonic F changed from A# minor to C# major. Both still missed the tonic. A consistently transposed error counts towards tracking.

For ordinary analysis we fed [Analyzer](../src/lib.rs) blocks of 1,337 samples from the 864 validation cases and 48 longer fades created by repeating family 19 four times. All 912 keys, confidence bits and chroma bins agreed. On all 59 CC0 clips ordinary CLI output was byte-identical and public loop chroma agreed. We also compared the retained library to baseline. All synthetic summaries, 912 ordinary outputs and CC0 group totals matched.

## Failed adoption check

The proposal passed 178/179 Rust tests in both debug and release. The failure was `tonality::tests::loop_tonics_combine_bass_and_triad_support_in_every_transposition`. The tonic and fifth carry equal bass weight, but only the tonic has its triad. The extra pair vote is zero.

| Vote | Before cap | Old cap 0.0625 | Proposed cap 0.03125 |
| --- | ---: | ---: | ---: |
| Tonic | 0.25 × (√(1/6) − 1/12) ≈ 0.081229 | 0.0625 | 0.03125 |
| Perfect fifth | 0.25 × (√(1/12) − 1/12) ≈ 0.051335 | 0.051335 | 0.03125 |

The proposed cap saturates both votes and loses the strict preference for the triad-supported tonic. The accuracy aggregates stayed inside their limits, but this failed the [preregistered behavioral check](calibration-plan.md). The theory controls missed this boundary. We kept the strict inequality and withheld the proposal.

## Reproduce

Measured on macOS arm64 with rustc 1.98.1, rustfmt 1.9.0 and Python 3.14.7. Use a checkout with Git history, Rust, rustfmt and Python 3.12 or later. The scripts require only standard libraries. Floating-point behavior and formatting may vary by platform. The search needs no network or earlier recordings. For regression only, set the environment variable `CC0` to the external directory containing `pulse/` and `microlag/` as described in the [acquisition guide](open-loops.md).

```sh
set -eu
work=$(mktemp -d)
python3 -B evaluation/calibrate.py audit
python3 -B evaluation/calibrate.py search --jobs 5 > "$work/selected.rs"
cmp "$work/selected.rs" evaluation/calibration/locked.rs

for rev in f88faca 464be82; do
  mkdir "$work/$rev"
  git archive "$rev" | tar -x -C "$work/$rev"
  cargo build --frozen --release --bin sonorill \
    --manifest-path "$work/$rev/Cargo.toml" --target-dir "$work/$rev/target"
done
cmp "$work/selected.rs" "$work/464be82/src/tonality/tuning.rs"
old="$work/f88faca/target/release/sonorill"
candidate="$work/464be82/target/release/sonorill"
for action in report recordings; do
  python3 -B evaluation/calibrate.py "$action" --baseline > "$work/before-$action"
  python3 -B "$work/464be82/evaluation/calibrate.py" "$action" > "$work/locked-$action"
  python3 -B evaluation/calibrate.py "$action" > "$work/retained-$action"
  cmp "$work/before-$action" "$work/retained-$action"
done
cmp "$work/before-recordings" "$work/locked-recordings"
cat "$work/before-report" "$work/locked-report"

python3 -B evaluation/calibration_regression.py "$CC0" \
  --baseline "$old" --current "$candidate" > "$work/regression.json"
cat "$work/regression.json"
```

[The regression summary](calibration_regression.py) calls the verification and measurement functions of [open_loops.py](open_loops.py) and adds denominators and ordinary-path comparisons. The `cc0_alerts` field covers CC0 checks only. To reproduce the failed check in the same shell run the following command separately. It exits with failure.

```sh
cargo test --frozen --manifest-path "$work/464be82/Cargo.toml" --lib -- \
  --exact tonality::tests::loop_tonics_combine_bass_and_triad_support_in_every_transposition
```
