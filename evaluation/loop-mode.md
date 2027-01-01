# Parallel loop keys with borrowed sixths

[日本語](loop-mode.ja.md) · [Plan](mode-plan.md) · [Training](mode-training.md) · [Paired results and 64 original errors](mode-tables.md) · [Issue #6](https://github.com/nimiusrd/sonorill/issues/6)

**Adopt the final-vote change alone.** On independent parallel exercises, exact accuracy rose from **28.08% to 28.69% in major** and from **42.48% to 44.42% overall**. Reverse errors fell from 554 to 329, with the same tonics and abstentions. The effect was larger on the earlier parallel exercises. All 31 of the 64 major errors introduced by the final vote were corrected.

## Order of work

Run on 1 January 2027 UTC. Each step has its own commit.

| Stage | Commit | Scope |
| --- | --- | --- |
| Baseline | `9f02c31a9a452124cebed64a5ad3c74860aab78a` | main after PR #5, v2 draw 499867 |
| Before contrasts | `6ba37266b8039db195d3abbac169ba362f2a2312` | [Exercises, split, selection and gates](mode-plan.md) |
| Before replication | `2ed1eaa9feae89e71aa4d62a36686b168510711a` | [Training results and rationale](mode-lock.md), implementation and source SHA-256 |

This covers `Tonality::from_loop` and `--loop-key`. Ordinary recordings, public API, CLI format, dependencies, licensing and existing test expectations stay intact.

## Where the errors arose

Replaying the v2 diagnosis in a separate baseline worktree reproduced 64 major loops classified as parallel minor. The [temporary observer](mode_trace.py) never receives IDs or answers. The harness joins by ID after prediction, recording the major-minus-minor difference at the reference tonic, the leading key and gap at each stage, component effects and reasons for abstention. With only three prominent notes the eligible candidates must form a tonic triad. A missing runner-up has a null gap.

- **33 were already minor before the final vote.** The initial correlations favored minor on 19. Adding relative evidence brought this to 28, then the flat-seventh vote to 33. The tonic vote adds equally to both modes, preserving that difference at a given root. We separated the two interleaved additions and checked the reconstruction against the actual arrays. The attribution follows this order of addition.
- **31 flipped in the final vote.** All had led as major through the preceding stages. The mean major-minus-minor gap was +0.025995. The sixth contributed −0.077178, bass thirds −0.000075, leading tone +0.002808 and the mixed-third penalty zero. For the 36 reverse errors the gap averaged −0.047781 against a +0.068316 sixth.
- The baseline final vote saved zero keys on these 384 examples. There were 203 abstentions, comprising 124 with too few notes, 73 without an eligible triad and six close calls. These previous exercises served only for baseline diagnosis and post-lock regression.

## Training contrasts

Split 28 new upper voices by even/odd index before rendering. Of 14,496 inputs per panel, six parallel families supply 13,824. Across 12 tonics, two modes and two lengths, vary the count, strength and register of thirds, the presence and strength of sixths and the presence of a flat seventh independently. Controls include relative keys, a strong fifth harmonic of the tonic and tonic-only cases with no independent third. The [generator](calibration/mode_corpus.rs) and labels are original. No audio is stored.

[Training tables](mode-training.md) cover eight diagnostic controls and three candidates. Removing only the sixth gained 257 parallel keys without changing tonic or availability. Removing the flat seventh gained 352 major but lost 424 minor keys. Removing relative support cut relative matches from 281 to 182. Changing `THIRD_FLOOR` had different effects at the two sites. Equalizing non-third profile weights lost 21 relative matches.

Only **final** passed. It attenuates just the sixth opposing a triad at the selected tonic. Weakening the flat-seventh vote alone or in combination lost 93 parallel tonics and added 39 abstentions. No retuning or substitutions followed the lock.

[Simultaneity](../src/tonality/triads.rs) uses the minimum post-suppression share of root, third and fifth in the same window. Weight its excess over the peak floor by squared level and keep separate maxima for major and minor. This preserves brief events without pooling separate notes. Maxima crossfade directly with the dense pass. For absolute [normalized contrast](mode-plan.md) q, only a contradictory sixth is scaled by 1 − q. Both profiles and all 33 scalars are unchanged.

## Independent replication and regression

Counts run from v2 to the locked candidate. Tonic and unknown use all inputs. Exact, parallel and relative errors use all mode labels. Abstentions stay in the denominators. The [paired tables](mode-tables.md) separate each dataset by mode, duration and family and report all six directions between correct, decided wrong and unknown.

| Replication | Tonic | Exact | Unknown | Parallel errors | Relative errors |
| --- | ---: | ---: | ---: | ---: | ---: |
| 14 families | 9,176/14,496 | 6,317→6,584/14,400 | 4,956 | 2,850→2,583 | 49 |
| Parallel | 8,718/13,824 | 5,873→6,140/13,824 | 4,791 | 2,845→2,578 | 0 |
| Parallel major | 4,232/6,912 | 1,941→1,983/6,912 | 2,580 | 2,291→2,249 | 0 |
| Parallel minor | 4,486/6,912 | 3,932→4,157/6,912 | 2,211 | 554→329 | 0 |
| Parallel under 8 s | 5,260/6,912 | 3,395→3,571/6,912 | 1,540 | 1,865→1,689 | 0 |
| Relative | 305/384 | 305/384 | 30 | 0 | 49 |

All six parallel families gained major matches. In families 01, 03, 05, 07, 09 and 11 the gains were **9, 10, 8, 2, 11 and 2** per 1,152 major inputs. Overall gains varied from four to 93 per family (50, 44, 93, 4, 54 and 22 respectively). No new tonic errors. All 267 changed keys went from wrong to correct. Strong fifth-harmonic controls stayed at 139/192 exact. Tonic-only controls stayed at 9/96 correct tonics.

| Regression | Tonic | Exact | Unknown | Parallel errors | Relative errors |
| --- | ---: | ---: | ---: | ---: | ---: |
| v1, 10 families | 790/864 | 768/768 | 74 | 0 | 0 |
| v2, 20 families | 907/1,536 | 665→726/1,152 | 478 | 100→39 | 151 |
| v2 parallel | 181/384 | 81→142/384 | 203 | 100→39 | 0 |
| v2 parallel major | 88/192 | 24→55/192 | 104 | 64→33 | 0 |
| v2 parallel minor | 93/192 | 57→87/192 | 99 | 36→6 | 0 |
| v2 parallel under 8 s | 111/192 | 50→81/192 | 81 | 61→30 | 0 |
| v2 relative | 200/384 | 200/384 | 33 | 0 | 151 |
| CC0, 9 families | 51/59 | 24/29 | 3 | 0 | 2 |

**Of the 64 original major errors, the 31 introduced by the final vote were all corrected.** Their mean sixth contribution changed from −0.077178 to −0.003998. All 33 already minor before the vote stayed minor. Of the 36 reverse errors, 30 were corrected. The remaining six were short, with leading-tone contributions larger than the residual sixths. The final vote itself rescued zero errors in either build on this panel. All gains came from avoiding harmful reversals.

The [CC0 protocol](open-loops.md) used the original provider labels and [frozen checksums](loop_sources.py). Pulse chords stayed at 24/24 and explicitly labelled Microlag at **0/5**. Original and shifted keys agreed across builds. Tracking remained 55/59 at −2 semitones and 56/59 at +2, counting either abstention as a miss. Each build returned identical complete JSON over 258/258 original seam changes and 59/59 at each shift. Public chroma agreed between builds on every original and shifted input. Ordinary CLI output matched byte for byte on 59/59.

## Build and side-effect checks

The [comparison](mode_regression.py) extracts the two complete Git archives separately. It verifies revisions, changed paths, selected source hashes, the plan and legacy exercises. The two builds have separate Cargo targets and crate identities. Both libraries receive the same PCM allocation and both CLIs receive the same WAV. A 16-bit rendering of training input `parallel-00/0/M/long/13` produced C minor on the baseline and C major on the candidate. Each CLI matched its corresponding library for key, confidence and chroma.

- Public chroma matched bitwise for every synthetic loop. Ordinary recordings matched on key and all confidence and chroma bits for 912 inputs. These comprise the previous 864 examples and 48 faded fourfold repetitions of long family-19 inputs, processed in chunks of 1,337 samples.
- On all 384 v2 parallel loops, observed and unobserved outputs matched in each build. Recorded pre-vote stages, selection and abstention reasons also agreed between builds.
- [Supplementary checks](mode_stability.py) matched output bits across a seam change of approximately one fifth of a cycle and keys at one eighth of the gain for all 14,496 replication inputs in each build. Tracking across re-syntheses at ±2 semitones rose from 7,522 to 7,540 each way, counting abstentions as misses. The two directions reverse the same pairs and are dependent.
- Disabling the final reversal in two temporary controls verified unchanged tonic and non-increasing confidence across the vote in each build on all 14,496 inputs. Within the independent parallel panel, harmful reversals fell from 358 to 101. The final vote rescued 30 keys in v2 and 40 in the candidate. Those 101 remaining reversals are an open limitation.
- Across builds, preventing a reversal or changing the strength of a competing vote can change confidence. There were 34 such replication inputs with unchanged keys, 31 lower and three higher.
- For historical parameter searches the [temporary staging code](calibrate.py) undoes this change. All 19 files staged for v2 search matched the baseline byte for byte. Replay the entire old measurement with the [original procedure](loop-calibration-v2.md) from a baseline worktree.

## Limits

With **one third plus a borrowed sixth**, independent major matches rose only from 148 to 167 out of 2,304. Parallel major examples with a flat seventh improved from 728 to 729 out of 3,456, compared with 1,213 to 1,254 out of 3,456 without one. Staggered chord members or a third suppressed as a harmonic can leave little joint evidence. This change cannot reduce abstentions. Patterns are disjoint but share a synthesis model. Variants from one family are dependent. CC0 covers few keys and timbres. The results do not establish an accuracy gain on recordings in general.

## Reproduce

Run this comparison at the #7 merge `d88ecb1c8ddf4e4235d9983ef952204f30d45129`.
The [follow-up on parallel decisions](loop-margin.md) extends the observer and grouping code.

macOS 27.3 arm64, rustc and Cargo 1.98.1, rustfmt 1.9.0, Python 3.14.7, Git 2.55.0. Use a checkout with history and LF endings and the Python 3.12+ standard library. From the repository root, set `CC0` to the parent of `pulse/` and `microlag/` from the [acquisition instructions](open-loops.md). Missing data puts adoption on hold. Each diagnostic JSON key encodes family, tonic index, mode, length and layer or variant.

Replaying with three workers matched the five-worker predictions and confidence bits on all training inputs for all eight controls and three candidates. Rust debug and release each passed 179 baseline and 182 candidate tests. New checks cover co-occurrence, dense windows and [training examples at 12 tonics, two gains and different seams](calibration/mode_examples.rs).

CLI SHA-256 for this run was `da91eccc95873ca076b23f7a60c541054f8a0f4b0111fc824bc819deee8d2764` for v2 and `a793553a44289f0a37d9a539da8296dfbc8d138adbf945f06ba634f77dda98e4` for the candidate. The ordered replication output including predictions and confidence bits had digest `4cb768a4c6b3c44727ec2abcfa82b3f62f58ff906af99086477da31f65913316`. Binary hashes identify these particular builds. Build environments and floating-point differences may affect results.

```sh
set -eu
out=$(mktemp -d)
base=9f02c31a9a452124cebed64a5ad3c74860aab78a
lock=2ed1eaa9feae89e71aa4d62a36686b168510711a
git worktree add --detach "$out/base" "$base"
python3 -B "$out/base/evaluation/diagnose_v2.py" \
  --lock 295f5aab9a114e04b0fb9b465e85bf0fbb57bc3c > "$out/v2.json"
git worktree remove "$out/base"
python3 -B evaluation/mode_trace.py > "$out/baseline.json"
python3 -B evaluation/mode_build.py
python3 -B evaluation/mode_trace.py --training > "$out/trace.json"
python3 -B evaluation/mode_train.py controls --jobs 5 > "$out/controls.json"
python3 -B evaluation/mode_train.py candidates --jobs 5 > "$out/candidates.json"
python3 -B evaluation/mode_tables.py --training "$out/trace.json" \
  "$out/controls.json" "$out/candidates.json" > "$out/training.md"
diff -u evaluation/mode-training.md "$out/training.md"

python3 -B evaluation/mode_regression.py --lock "$lock" --cc0 "$CC0" --jobs 5 \
  > "$out/results.json"
python3 -B evaluation/mode_tables.py --regression "$out/results.json" > "$out/results.md"
diff -u evaluation/mode-tables.md "$out/results.md"
python3 -B evaluation/mode_tables.py --regression "$out/results.json" --full > "$out/full.md"
python3 -B evaluation/mode_stability.py "$out/results.json" --jobs 5
python3 -B evaluation/mode_trace.py --revision "$lock" > "$out/candidate.json"
git diff --exit-code "$lock" HEAD -- src
cargo fmt --all -- --check
rustfmt --edition 2024 --config skip_children=true --check evaluation/calibration/*.rs
cargo clippy --frozen --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --frozen --no-deps --lib
cargo test --frozen
cargo build --frozen --examples --bins
cargo test --frozen --release
cargo package --frozen
python3 -B -m unittest discover -s evaluation
```
