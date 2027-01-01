# A brief major third against a flat seventh in loops

[日本語](loop-seventh.ja.md) · [Issue #10](https://github.com/nimiusrd/sonorill/issues/10) · [Plan](seventh-plan.md) · [Training](seventh-training.md) · [Replication, regressions and the 64 old cases](seventh-tables.md)

With a single brief major third, a flat sixth and a flat seventh in the same loop, exact matches on independent families rose from **59 to 117 of 3,072 (1.92% to 3.81%)**. Across all parallel major cases, matches rose from **6,366 to 7,031 of 23,040**. We adopted the candidate that weakens the flat seventh when a major third persists across adjacent windows for `Tonality::from_loop` and `--loop-key`. It met the preregistered replication and regression conditions without retuning.

## Separation of selection and verification

| Stage | Commit | Fixed |
| --- | --- | --- |
| After #9 | `a60133ad1b199fcfc1546586e7c01adeeac48fda` | Reference |
| Before comparison | `4be060417f71fa764565925c616daeb5b584f694` | [Inputs, split, alternatives and decision rules](seventh-plan.md) |
| Before replication | `c5cd8cb7a58f1f2be3fc217527fd16e0dc785321` | [Selection](seventh-lock.md) and [source digests](seventh_lock.py) |

The 36 [original 19-pulse patterns](calibration/seventh_corpus.rs) split into 18 even families for training and 18 odd families for independent replication with 48,000 cases on each side. The design crossed all 12 tonics, both modes, lengths below and at least 8 s, third level, count and articulation, sixth type and level, and flat seventh presence and level. Every variant stayed with its family. For 15,360 triplets per split the samples outside the flat seventh pulse matched. The observer joins IDs and labels after inference. Together and broken describe the timing of the third relative to the tonic and fifth. As in [#9](loop-margin.md), the flat sixth and flat seventh occur in the same loop on different pulses.

In [training](seventh-training.md), exact matches on one major third plus flat sixth and flat seventh started at 40/3,072. Moving sixth weights halfway toward their mean gave 40, sharing all non-third weights 45, attenuating the seventh by simultaneous triad contrast 58 and attenuating it by persistence across adjacent windows 94. Sharing non-third weights with the stronger of both contrasts led at 713, but changed five decisions from minor to major on controls with a fifth harmonic and no independent third. These controls have no mode label. A preregistered zero-change rule guards against a major bias there. Only `span`, using persistence alone, passed.

## Score decomposition and alternative

- The [observer](seventh_trace.py) centered and normalized the input and each template separately. It measured each pitch contribution to major minus minor at the reference tonic, reconstructed the gap from all 12 terms and the relative and flat seventh votes, and verified output against the untouched build.
- On the 422 parallel-minor errors in #9, mean contributions were +0.08543 from both thirds combined, +0.02345 from the fifth and −0.10589 from both sixths. The raw flat seventh coefficient is 0.25 in both profiles. Its normalized contribution was +0.00272, separate from the flat seventh vote. Over all 12 pitches, the correlation difference was −0.06503. Relative votes contributed −0.04828 and the seventh vote −0.21954. Tonic support was equal in both modes. The single-factor training comparisons measure the effects of interventions.
- The [locked candidate](https://github.com/nimiusrd/sonorill/blob/c5cd8cb7a58f1f2be3fc217527fd16e0dc785321/src/tonality/rescore.rs) only revisits minor at a decided tonic after neither previous challenge reversed the mode. After overtone suppression, weight each pitch’s share of power above 1% by the window weight. For each pitch track the largest of the smaller values across adjacent window pairs. Silence breaks a run. The sparse and dense passes have separate histories.
- With a sustained major third, little minor third and [support from the tonic and fifth](seventh-plan.md), restore at most 2p to the major-minus-minor gap, where the flat seventh had subtracted p from major and added p to minor. The reduction is zero at normalized contrast of 1/2 or less and rises continuously until the contrast reaches 3/4. Each challenge uses the original gap independently. Keep the decision unless the recomputed lead for major reaches 0.01. A reversal cannot increase confidence. Profiles, tonic selection, abstention criteria and the tuning file stay fixed.

## Independent replication

Denominators include abstentions. Rows overlap. Of 48,000 inputs, 384 with mixed thirds and 384 without an independent third have tonic labels only. The other 47,232 had **18,255→18,922 exact matches**. Correct tonic stayed at 23,972/48,000 and unknown at 23,186/48,000. Every input kept its tonic, decision availability and public chroma.

| Independent slice | Exact key | Unknown in both |
| --- | ---: | ---: |
| Primary (one major third, flat sixth and flat seventh) | 59→117/3,072 | 1,539 |
| Primary, <8 s | 25→45/1,536 | 696 |
| Primary, ≥8 s | 34→72/1,536 | 843 |
| Matched without the flat seventh | 280→280/1,536 | 817 |
| All parallel without the flat seventh | 6,216→6,273/15,360 | 7,688 |
| Parallel major | 6,366→7,031/23,040 | 11,582 |
| Parallel minor | 11,035→11,035/23,040 | 11,140 |
| All parallel | 17,401→18,066/46,080 | 22,722 |
| Parallel, <8 s | 9,828→10,322/23,040 | 9,789 |
| Parallel, ≥8 s | 7,573→7,744/23,040 | 12,933 |
| Relative keys | 296→296/384 | 14 |
| Fifth harmonic plus independent third | 558→560/768 | 77 |

- All eight families improved in parallel major. Five of eight improved on the primary slice and three tied. Matches ranged from zero to 56 per 384 primary cases in each family. Families 01 and 09 had 376 and 380 abstentions respectively and zero matches in both versions.
- On the primary slice matches went from 25 to 76 with a broken triad and 34 to 41 with simultaneous notes. A weaker major third gave 8→18 and a stronger one 51→99. Varying only the flat seventh gave 280→280 without it, 55→79 at the quieter level and 4→38 at the louder level. Each denominator is 1,536. Even when the generator plays no flat seventh, its measured chroma bin can be nonzero.
- In parallel keys major-to-minor errors fell from 4,626 to 3,961. Minor-to-major errors held at 563. Both versions made 74 relative errors in the relative task. Minor with an independent third and the fifth harmonic stayed at 327/384. No decision changed for mixed or absent thirds, including 192 cases with only the fifth harmonic suggesting a major third.
- All 667 changes were minor to major at the same tonic. They recovered 665 parallel cases and two harmonic cases. No correct decision was lost. Confidence fell on 530 inputs and was bitwise identical on the remaining 47,470. In the [family matrices](seventh-tables.md), rows refer to the baseline and columns to the locked version, in the order correct, decided error, unknown.

### Why primary accuracy remains low

Of 3,072 new primary cases, 1,539 still abstained, 53 had a different tonic and 1,363 remained in the parallel minor. Of the original 1,421 parallel-minor errors, 1,342 could not reach the threshold even with the full seventh term removed. That leaves an upper bound of 79. Of those, 78 had sustained contrast above 1/2 and 58 met the actual conditions for reversal.

On the corresponding [#9 holdout](loop-margin.md), matches rose from **0 to 10 of 768**. There were still 412 parallel-minor predictions. All 346 abstentions kept their IDs and reasons. There were 249 with fewer than three prominent pitches and 97 with three but no eligible triad. Matched controls without the flat seventh stayed at 98/768.

- The median gap on the original 422 errors was 0.32898. Of these, 417 exceeded the 0.1775 limit of the previous challenge. Removing only the seventh term gives `−gap + 2p ≥ 0.01` in just 14 cases. Five of the ten recoveries exceeded the previous limit. For the remaining four of 14, attenuation due to the minor third kept the lead below 0.01. See the [IDs and margins](seventh-tables.md).
- Of 226 cases with simultaneous contrast at or below 1/2, 184 had sustained contrast above 1/2. The upper bound was five recoveries in that group of 226, with four realized. For the other 196 with strong simultaneous evidence the bound was nine, with six realized.

## Regression and compatibility

| Panel | Correct tonic in both | Exact key | Unknown in both |
| --- | ---: | ---: | ---: |
| v1 | 790/864 | 768→768/768 | 74 |
| v2 | 907/1,536 | 748→748/1,152 | 478 |
| #7 holdout | 9,176/14,496 | 7,209→7,349/14,400 | 4,956 |
| #9 holdout | 7,088/13,344 | 5,086→5,330/13,056 | 6,202 |
| CC0 | 51/59 | 24→24/29 | 3 |
| CC0, <8 s | 16/20 | 8→8/11 | 2 |
| Microlag, all lengths | 3/11 | 0→0/5 | 3 |

- The v2 parallel and relative sets stayed at 164/384 and 200/384. Of the [64 tracked IDs](seventh-tables.md), all 31 fixes from #7 and all 22 from #9 held. The same eleven errors remained.
- Every label, prediction and confidence bit in the previous #7 and #9 results matched the new baseline for the corresponding holdout. Parallel matches rose from 6,765 to 6,905 of 13,824 on #7 and from 4,669 to 4,913 of 12,288 on #9. Minor stayed at 4,285/6,912 and 3,028/6,144 respectively. Relative matches stayed at 305/384 and 306/384.
- Rotating by one frame past one fifth of the length (rounded down) gave identical key, confidence and public chroma bits on all 48,000 inputs in each version. Reducing the amplitude to 1/8 preserved every key in both versions. For ±2 semitones compare re-syntheses with the same family and factors and a changed tonic. Score tonic alone on tonic-only labels and count an abstention on either side as a miss. Both directions improved from 19,229 to 19,347 of 48,000. All previously accepted reversals held. Compared with disabling all final mode challenges in each build, those challenges recovered 1,943→2,608 parallel cases. They cost 439 correct decisions in each build, with zero additional losses from this change.
- We checked hashes and PCM uniqueness on the [59 CC0 loops](open-loops.md). Both builds returned the same keys and public chroma on originals and both shifts. Tracking held at 55/59 for −2 and 56/59 for +2. All fields matched across 258/258 seam changes on originals and 59/59 at each shift. All 24 matches came from Pulse chords. Both versions missed all five mode-labelled Microlag cases.
- The ordinary CLI gave byte-identical output for all 59. The recording path on 912 synthetic inputs and `Tonality::from_chroma` on all 4,096 binary pitch sets agreed on key, confidence and chroma. On 16-bit PCM of the #7 training pattern `parallel-00/0/M/long/38`, C minor became C major and each `--loop-key` result agreed with its own Rust API. The baseline and locked version passed 183 and 184 Rust tests respectively in both debug and release.

### Additional WAV and CLI check

In the [regression test](../tests/tonality.rs) voicing, the third sounds with the tonic, without the fifth. The flat sixth and flat seventh sound in other segments. The [WAV check](seventh_wav.py) scales amplitude by 0.875, rounds each segment length at the new rate and quantizes to 16 bits. We added this diagnostic after locking the candidate. It played no role in selection or adoption.

| Sample rate | Major exact | Minor exact |
| --- | ---: | ---: |
| 11,025 Hz | 8→12/12 | 12→12/12 |
| 44,100 Hz | 10→12/12 | 12→12/12 |
| 48,000 Hz | 11→11/12 | 12→12/12 |

Both builds called D major D minor at 48,000 Hz. In each build all 144 combinations of 12 tonics, two modes, three rates and two channel layouts produced identical `--loop-key` bytes for a file, a pipe and a rotation by 8,001 frames. Keys also matched between mono and stereo with one channel inverted. These variations of the same voicing do not enter the independent test count.

## Limits

These are synthetic exercises. Variants of a family are correlated. Results vary widely by family and primary accuracy remains below 4%. Changing only the seventh cannot recover abstentions or incorrect tonics. CC0 accuracy did not improve. These tests give little evidence about performance on major keys in real recordings. The public API, CLI format, dependencies and licenses are unchanged.

## Reproduction

Use a full Git checkout of the revision containing this report, with LF line endings. Run at the repository root. Measured on macOS 27.3 arm64 with rustc and Cargo 1.98.1, rustfmt 1.9.0, Git 2.55.0 and Python 3.14.7. The programs use a Rust toolchain and the Python 3.12+ standard library. Adjust concurrency with `--jobs`.

Follow the [CC0 acquisition instructions, sources and credits](open-loops.md). Set shell variable `CC0` to the directory containing `pulse/` and `microlag/`. Only the `--cc0` step needs those files. The other steps use [original patterns and labels](calibration/seventh_corpus.rs) and earlier synthetic tasks in this repository. The new generator and labels share the project's MIT OR Apache-2.0 terms. Audio is not bundled.

[Training](seventh_train.py) and [regression](seventh_regression.py) use separate executables. The latter checks the plan and lock parents, inputs and source reconstructed from the training choice. With `--replay-training` the separately rebuilt reference and locked version matched all 48,000 training rows. Use `--full` for the 768 individual IDs from #9. The output SHA-256 covers the TSV in rendering order, including labels, keys and confidence bits. The last bits and digests can differ across platforms.

```sh
set -eu
out=$(mktemp -d)
base=a60133ad1b199fcfc1546586e7c01adeeac48fda
plan=4be060417f71fa764565925c616daeb5b584f694
lock=c5cd8cb7a58f1f2be3fc217527fd16e0dc785321
test "$(git rev-parse "$plan^")" = "$base"
test "$(git rev-parse "$lock^")" = "$plan"
git diff --exit-code "$lock" HEAD -- src tests Cargo.toml Cargo.lock
python3 -B evaluation/seventh_build.py
python3 -B evaluation/seventh_trace.py previous > "$out/previous.json"
python3 -B evaluation/seventh_trace.py training > "$out/training-trace.json"
python3 -B evaluation/seventh_train.py --jobs 5 > "$out/training.json"
python3 -B evaluation/seventh_tables.py "$out/training.json" \
  --training "$out/training-trace.json" > "$out/training.md"
diff -u evaluation/seventh-training.md "$out/training.md"

python3 -B evaluation/seventh_regression.py --lock "$lock" --jobs 4 \
  --replay-training "$out/training.json"
python3 -B evaluation/seventh_regression.py --lock "$lock" --jobs 5 \
  --cc0 "$CC0" > "$out/results.json"
python3 -B - "$out" <<'PY'
import json, sys
from pathlib import Path
out = Path(sys.argv[1])
def read(name):
    return json.loads((out / name).read_text(encoding="utf-8"))
report = read("results.json")
assert read("previous.json") == report["pr9"]["trace"]["baseline"]
assert not report["alerts"], report["alerts"]
print(report["probe"], report["builds"], report["cc0_checks"])
PY
python3 -B evaluation/seventh_tables.py "$out/results.json" > "$out/tables.md"
diff -u evaluation/seventh-tables.md "$out/tables.md"
python3 -B evaluation/seventh_tables.py "$out/results.json" --full > "$out/full.md"

python3 -B evaluation/seventh_wav.py --lock "$lock" > "$out/wav.json"
cat "$out/wav.json"
cargo fmt --all -- --check
rustfmt --edition 2024 --config skip_children=true --check evaluation/calibration/*.rs
cargo clippy --frozen --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --frozen --no-deps --lib
cargo test --frozen
cargo test --release --frozen
cargo build --frozen --examples --bins
cargo package --frozen
python3 -B -m unittest discover -s evaluation
```
