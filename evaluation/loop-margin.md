# Reconsidering the mode at a fixed loop tonic

[日本語](loop-margin.ja.md) · [Plan](margin-plan.md) · [Training](margin-training.md) · [Replication, regression and 64 earlier errors](margin-tables.md)

Exact matches on new synthetic parallel loops rose from **4,258 to 4,669 of 12,288**. The change recovered 22 of 33 residual errors and preserved all 31 prior fixes. The primary task, a single major third with a flat sixth, improved from **63 to 98 of 1,536**, still only 6.38% correct.

## Change

[Issue #8](https://github.com/nimiusrd/sonorill/issues/8) concerns loops where the tonic is correct but a brief major third loses to a flat sixth or other scale evidence. The affected paths are `Tonality::from_loop` and `--loop-key`.

The [estimator](../src/tonality.rs) first decides availability and tonic, then keeps any existing final reversal and its confidence. Only if that vote leaves the mode in place can a simultaneous triad supporting the rival challenge the **original major/minor gap** at that tonic. The sixth and triad challenges never add together.

- Reuse [#7 window evidence](../src/tonality/triads.rs) for the concurrent root, third and fifth. Suppress the challenge when the contrast toward the rival is at most 0.5, its third does not lead in pooled chroma, or the two thirds together are already strong. Mixed thirds attenuate the vote.
- The existing cap is 0.1875. Require at least 0.01 beyond the gap and take the smaller of the original and reversal margins. The tuning file, public API, CLI format and dependencies are unchanged.

## Sequence

| Stage | Commit | Record |
| --- | --- | --- |
| After #7 | `d88ecb1c8ddf4e4235d9983ef952204f30d45129` | Reference for diagnosis and comparison |
| Before comparison | `20e4174b676a73f96713cfc2e86b1e81cdf3caaf` | [Cells, split, alternatives and budgets](margin-plan.md) |
| Before replication | `eb25deb321af6a8e94aacab4e412a422df7cc3a0` | [Decision and source digest](margin-lock.md) and [training results](margin-training.md) |

The [observer](margin_trace.py) records the best two candidates and scores after profile, relative, flat-seventh and tonic support. Read the major-minus-minor gap and signed triad contrast at the target tonic after inference. Labels and IDs never enter the estimator. For a rejection record the reason and only the stages reached.

Single-factor controls used 13,344 cases from 18 training families. Removing relative support cut relative matches from 260 to 184 of 384. Sharing all non-third profile weights left 236. Removing flat-seventh support gained 623 parallel major matches but lost 551 minor matches and added 174 abstentions. Removing the #7 sixth discount lost 134 correct decisions.

Of the three designs, refund restored part of the flat-seventh gap but did not improve the primary task. Color scaled the triad vote with the strength of sixths and sevenths. Both color and the direct triad vote improved the primary count from 70 to 138 of 1,536. The next criterion selected **triad** with 4,271 parallel exact matches over color with 4,214. We froze this one build with no later retuning or substitution.

## Independent replication

The 18 new odd-numbered families comprise 13,344 cases. Every denominator includes abstentions. Rows overlap. The [paired tables](margin-tables.md) include both directions of parallel errors and all correct, wrong and unknown transitions by family.

| Exact matches | Reference | Locked | Difference (percentage points) |
| --- | ---: | ---: | ---: |
| Single major third with flat sixth | 63/1,536 (4.10%) | 98/1,536 (6.38%) | +2.28 |
| Parallel major | 1,343/6,144 | 1,641/6,144 | +4.85 |
| Parallel minor | 2,915/6,144 | 3,028/6,144 | +1.84 |
| Parallel overall | 4,258/12,288 | 4,669/12,288 | +3.34 |
| Parallel under 8 s | 2,791/6,144 | 3,146/6,144 | +5.78 |
| Parallel at least 8 s | 1,467/6,144 | 1,523/6,144 | +0.91 |
| Relative | 306/384 | 306/384 | 0 |
| Fifth harmonic with an independent third | 108/384 | 111/384 | +0.78 |

- Parallel major improved in all eight families. Major→parallel minor errors fell from 1,931 to 1,633 and minor→parallel major from 421 to 308. Among the 298 major rescues, minor first led on 104 after correlation, 12 after relative support and 182 after flat-seventh support. Relative-key errors on the relative task stayed at 54.
- Across all 13,056 mode labels exact matches rose from 4,672 to 5,086. Across 13,344 cases, 7,088 correct tonics and 6,202 abstentions were unchanged. Each ID kept its tonic and availability. There were 414 wrong-to-correct moves, no correct-to-wrong moves and no changes involving abstentions. All 336 existing reversals stood. Within parallel exercises, the final vote rescued 201→612 cases and reversed 130→130 correct decisions. Existing harmful reversals remain. Of the 414 changes, confidence decreased in 202 and held in 212. Confidence bits also matched for the other 12,930 cases.
- Correct minor keys with a strong fifth harmonic stayed at 56/192. No mode changed across 192 mixed-third and 96 no-independent-third examples. Those groups had tonic labels only, with 56/192 and 3/96 correct. With 136 and 93 abstentions respectively these controls tell us little about broader harmonic interference.

### Remaining difficulty

With a single major third and a flat sixth, 828 correct tonics and 708 abstentions were unchanged. Parallel minor errors dropped from 765 to 730. Short matches rose from 44 to 72 of 768 and long from 19 to 26 of 768. Simultaneous voicing went from 24 to 41 of 768 and broken voicing from 39 to 57. The latter separates attacks and releases. Windows may span boundaries and an upper voice or harmonic may supply the same pitch class. Seven of eight families improved, but one contributed 19 of the 35 gains.

Without a flat seventh the primary count rose from 63 to 98 of 768. **With a flat seventh it stayed at 0/768**, with 346 abstentions and 422 parallel minors. The post-hoc median mode gap in the 422 errors was 0.32898. In 417 the gap exceeded 0.1775, beyond reach even at the cap. This overlaps with 226 weak major triad contrasts. Across all parallel major inputs with a flat seventh, including repeated thirds, matches increased from 376 to 538 of 3,072. We did not vary the cap or rejection thresholds.

## Matching earlier errors by ID

Exact matches on 384 v2 parallel cases rose from 142 to 164. Major matches rose from 55 to 77 of 192, minor stayed at 87 of 192 and 203 abstentions remained. We linked the [64 original errors](margin-tables.md#v2--original-major-errors--元の長調誤り) by ID from the pre-#7 estimator.

| Original errors | Correct | Still parallel minor | Other tonic | Unknown |
| --- | ---: | ---: | ---: | ---: |
| 33 already minor before the final vote | 22 | 11 | 0 | 0 |
| 24 under 8 s | 20 | 4 | 0 | 0 |
| 9 at least 8 s | 2 | 7 | 0 | 0 |
| 31 previously fixed in #7 | 31 | 0 | 0 | 0 |

Within the 33, we recovered nine of 19 that favored minor at correlation, eight of nine after relative support and all five after the flat seventh. Of the 11 remaining, four had zero triad contrast, two were beyond the cap and five lacked sufficient advantage for a reversal.

On #7 replication, single major thirds with a flat sixth improved from 167 to 377 of 2,304 (7.25% to 16.36%). The correct tonic count stayed at 1,399. Of 1,232 parallel minor errors, minor first led after correlation in 1,033, relative support in 36, flat seventh in 162 and the final vote in one. Recoveries were 117, eight, 85 and zero respectively, with 58 other tonics and 847 abstentions unchanged. These stage counts depend on the order of addition.

## Regression and compatibility

The [runner](margin_regression.py) extracts both full commits separately and checks the selected source against the training build. Both builds saw identical PCM with matching public chroma bits. All preregistered checks passed.

| Panel | Correct tonic | Exact key | Unknown |
| --- | ---: | ---: | ---: |
| v1 | 790→790/864 | 768→768/768 | 74→74/864 |
| v2 | 907→907/1,536 | 726→748/1,152 | 478→478/1,536 |
| #7 replication | 9,176→9,176/14,496 | 6,584→7,209/14,400 | 4,956→4,956/14,496 |
| CC0 | 51→51/59 | 24→24/29 | 3→3/59 |
| CC0 under 8 s | 16→16/20 | 8→8/11 | 2→2/20 |
| Microlag | 3→3/11 | 0→0/5 | 3→3/11 |

- All 14,496 #7 locked predictions matched this baseline in key and confidence bits. Parallel major went from 1,983 to 2,480 of 6,912, minor from 4,157 to 4,285 of 6,912 and short from 3,571 to 4,007 of 6,912. Relative stayed at 305/384 on #7 and 200/384 on v2.
- Checked hashes and distinct PCM for the [59 CC0 loops](open-loops.md). Both versions gave identical keys and public chroma on originals and ±2 semitone variants. Tracking stayed at 55/59 for −2 and 56/59 for +2. Seam agreement per version was 258/258 on originals and 59/59 per shift. All 59 ordinary CLI outputs matched. All 24 exact keys came from Pulse chords.
- Keys, confidence bits and chroma bits matched on 912 synthetic recording-path inputs and all 4,096 binary pitch subsets through `Tonality::from_chroma`. On a 16-bit PCM probe from the #7 training input `parallel-00/0/M/short/8`, the baseline gave C minor and the candidate C major, with each CLI matching its Rust API.

The first stability build passed the wrong temporary source to the compiler. We corrected the harness in `89468c46f4de43f6b039ed65793ffdf02da5ae05` and reran the complete regression with the same inputs and estimators. Stability counts on the new replication agreed between a three-worker run checked against the diagnostic logs and a five-worker run checked against the paired results. No production code changed after lock.

## Stability and limitations

On all 13,344 replication inputs, rotating by one fifth of the frame count rounded down plus one frame preserved each build’s key, confidence bits and chroma bits. Scaling by 1/8 preserved every key in both builds. Tracking at ±2 semitones went from 5,605 to 5,643 of 13,344 in each direction. Compare resyntheses wrapped to the twelve tonic indices. An abstention at either end counts as a miss. Only tonic movement is required for tonic-only labels.

The split separates upper voices but shares the synthesizer and instrumentation design. Transpositions and lengths within a family are dependent. The change cannot rescue wrong roots or abstentions. Large gaps remain common for one major third with both a flat sixth and a flat seventh. These figures cannot establish a comparable gain on recordings in general.

## Reproduce

Measured on 1 January 2027 (UTC) with macOS 27.3 arm64, rustc and Cargo 1.98.1, rustfmt 1.9.0, Python 3.14.7 and Git 2.55.0. Use Rust, the Python 3.12+ standard library and a full-history LF checkout. Set `CC0` to the parent of `pulse/` and `microlag/` prepared with the [CC0 protocol](open-loops.md). Missing CC0 fails regression as incomplete. Synthetic tasks and diagnosis need no external audio.

The split audit reads symbols only. Each new measurement binary omits the old exercises and the opposite split. Three and five workers reproduced all control and candidate predictions, confidence bits and the training table. All 19 staged files for the historical v2 search matched the baseline byte for byte.

The baseline passed 182 Rust tests and the candidate passed 183, in each of debug and release. SHA-256 of the ordered replication output including keys and confidence was `2ff65f58e047e7e99706ab99b5e0358f9a69a17bd81343f4b49ff5bea887e038`. Floating-point and platform differences can affect the digest. Use the repository root at the revision containing this report to include the harness correction.

```sh
set -eu
out=$(mktemp -d)
base=d88ecb1c8ddf4e4235d9983ef952204f30d45129
lock=eb25deb321af6a8e94aacab4e412a422df7cc3a0
git merge-base --is-ancestor "$base" "$lock"
git diff --exit-code "$lock" HEAD -- src
python3 -B evaluation/margin_build.py
python3 -B evaluation/margin_trace.py v2 > "$out/v2.json"
python3 -B evaluation/margin_trace.py previous > "$out/previous.json"
python3 -B evaluation/margin_trace.py training > "$out/train.json"
python3 -B evaluation/margin_train.py controls --jobs 5 > "$out/controls.json"
python3 -B evaluation/margin_train.py candidates --jobs 5 > "$out/candidates.json"
python3 -B evaluation/margin_tables.py --training "$out/train.json" \
  "$out/controls.json" "$out/candidates.json" > "$out/training.md"
diff -u evaluation/margin-training.md "$out/training.md"

python3 -B evaluation/margin_regression.py --lock "$lock" --jobs 5 \
  --cc0 "$CC0" > "$out/results.json"
for version in baseline candidate; do
  python3 -B evaluation/margin_regression.py --lock "$lock" \
    --observe "$version" > "$out/$version.json"
done
python3 -B evaluation/margin_results.py "$out/results.json" \
  "$out/baseline.json" "$out/candidate.json" > "$out/tables.md"
diff -u evaluation/margin-tables.md "$out/tables.md"
python3 -B evaluation/margin_results.py "$out/results.json" \
  "$out/baseline.json" "$out/candidate.json" --full > "$out/full.md"
cargo fmt --all -- --check
rustfmt --edition 2024 --config skip_children=true --check evaluation/calibration/*.rs
cargo clippy --all-targets --all-features --frozen -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --lib --frozen
cargo test --frozen
cargo test --release --frozen
cargo build --frozen --examples --bins
cargo package --frozen
python3 -B -m unittest discover -s evaluation
```
