# Plan for parallel errors preceding the final vote

[日本語](margin-plan.ja.md) · [Issue #8](https://github.com/nimiusrd/sonorill/issues/8) · [Decision rules](margin_metrics.py)

The baseline is `d88ecb1c8ddf4e4235d9983ef952204f30d45129` after #7. Freeze the cells, split, [alternatives](margin_patch.py) and gates before comparison. Use previous families only for baseline diagnosis and post-lock regression. Exclude Apple Loops and derivatives.

## Reference diagnosis and new inputs

The [observer](mode_trace.py) checks the public key and all confidence and chroma bits against the untouched build on the same PCM. Record the best two of all 24 candidates, scores and margin, eligibility at three prominent notes, rejection reason and simultaneous triad contrast. Select the reference bin from the label after inference. Measure major minus minor after correlation, relative, flat seventh and tonic support. Verify reconstruction of the two interleaved terms. Keep unvisited stages and absent runners-up missing.

- Of 384 v2 inputs, 33 major keys still ended in parallel minor. Minor led on 19 immediately after correlation, 28 through relative support and 33 through the flat seventh. Triads favored major at the annotated root in 29 cases.
- The 2,304 single major thirds with a flat sixth in #7 replication had 167 exact keys, 1,232 parallel errors, 58 other tonics and 847 abstentions. The first minor lead among parallel errors occurred at correlation in 1,033 cases, relative support in 36, flat seventh in 162 and the final vote in one. Four went minor, major, minor across the first three stages. These paths depend on addition order. Measure separate interventions on training.

The [original 17-pulse exercises](calibration/margin_corpus.rs) and labels use MIT OR Apache-2.0. Store no audio. Draw upper voices with Python Random(817), starting at 0 and choosing uniformly from 0134 (012345 for relative exercises) excluding the previous degree. Retry a row if the last degree is zero or any degree occurs outside 2–6 times. Of 36 fixed rows use 18 even families for training and 18 odd ones for replication after lock. Keep every variant of a cell together. Audit cyclic differences in degrees and semitones for no collision or shorter period across 17 nonzero changes, ignoring transposition, rotation and time scaling. v1 had at most eight changes, v2 eleven and #7 thirteen. Measurement binaries carry only the requested split.

Each split has 13,344 cases. Every family covers 12 tonics and both sides of eight seconds. Short loops use two pulses per beat at 70/81/95/106 BPM and long loops one at 90/100/114/125 BPM. Use 11,025/16,000 Hz and four existing additive patches. Match tempo and timbre across adjacent even and odd families. Offset the other parts with SplitMix64 seeded by `0x4d617267696e3137 XOR family index`.

| Task | Families / inputs | Conditions |
| --- | --- | --- |
| Parallel | 8 / 12,288 | Both modes. Third 1/3 times, amplitude 0.18/0.34, contrary sixth 0/2 times, flat seventh 0/1 time, simultaneous/broken root-third-fifth. All 32 combinations. Each third lasts half a pulse. 1,536 single major thirds with a flat sixth |
| Relative | 4 / 384 | Both modes. Nine home and eight relative triads, two bass and upper configurations |
| Fifth harmonic | 2 / 384 | Both modes. Fifth harmonic at 43% of the bass fundamental amplitude. Independent third in four count and level combinations |
| Mixed thirds | 2 / 192 | Vary order and level of second third. Tonic label only |
| No independent third | 2 / 96 | Two bass levels with fifth harmonic. Tonic label only |

## Contrasts and selection

On [training](margin_train.py), average non-third profile weights between modes, remove relative support, remove the flat-seventh vote and remove the #7 sixth discount one at a time. These controls are ineligible. Split baseline errors already present at correlation from later reversals. Track rescues and new errors.

Only reconsider the rival mode at a decided tonic, leaving ordinary recordings and public chroma alone. Keep any existing #7 reversal intact. Otherwise the alternate vote must beat the original mode gap by at least 0.01, with the smaller margin limiting confidence. Never add this vote to the sixth.

Let q be the simultaneous contrast oriented toward the rival, a and b the pooled shares of its third and the incumbent third. Return zero if a ≤ b or a + b ≥ THIRD_FLOOR. Otherwise scale the cap by max(0, 2q − 1) × max(0, 1 − b/MIXED_FLOOR). The condition q > 1/2 requires the stronger maximum to exceed three times the other plus the floor. Keep the existing tuning file.

| Alternative | Cap |
| --- | --- |
| triad | MODE_LIMIT |
| color | Scale the triad cap linearly up to COLOR_FLOOR using flat sixth plus flat seventh for major, natural sixth plus major seventh for minor |
| refund | Full mode gap due to the flat seventh on this tonic if the challenger is major. Zero for minor |

T (correct tonic) and U (unknown) use all cases. K (exact), P (parallel error) and R (relative error) use all mode labels. Include abstentions and compare by integer products. C means exact for mode labels or correct tonic otherwise, W a decided error. Report all six C/W/U changes and both major→minor and minor→major by family. Variants are dependent.

| Apply separately to training and replication | Relative to baseline |
| --- | --- |
| Single major third with flat sixth, parallel major, parallel overall | K must strictly improve in each |
| Parallel minor | K loss ≤0.50 percentage points, P increase ≤0.25 points |
| Short parallel and all short | K loss ≤0.25 points each |
| Relative K and R, fifth-harmonic K and its minor K | No deterioration in any |
| Eight parallel families | Major K improves in ≥5, K loss ≤1 point in each family |
| Every input | Identical tonic and availability by ID. Confidence cannot rise on a flip and must be bit-identical otherwise |

Require a net benefit alongside the primary gain. Keep #7 budgets for minor and short examples with tighter limits on reversals and small controls. Among eligible alternatives maximize single-major-with-flat-sixth K, then parallel K, then minimize parallel C→W, then prefer triad, color, refund in that order. Hold if none qualify. Commit one candidate and the selection record before replication and regression. No change of gates, retuning or substitution.

## Post-lock gates

- Separately build complete Git archives of baseline and lock. Verify sources and binaries and share PCM. Allow at most 0.50 points deterioration per T/K/U in v1 and v2 separately, overall and short. Require no loss of v2 relative K or parallel K overall, per mode and short. Classify the 33 as exact, parallel minor, other root or unknown. Allow no relapse among the 31 fixed by #7.
- Maintain #7 replication K for parallel overall, both modes, short, single major third with flat sixth and relative on the 14,496 cases. On every new replication require bit-identical key, confidence and chroma after rotation and the same key at 1/8 gain. Limit tracking loss at each ±2 semitone resynthesis to 0.50 points. An abstention at either end counts as a miss.
- Maintain CC0 T/K/U overall and short, Microlag K, and tracking at both ±2 semitones individually. Require seam agreement, ordinary CLI and public chroma agreement, and 912 identical recording results including key, confidence and chroma bits. Run existing and new tests, debug, release and CI. If a required check fails or is missing, keep baseline production code and document the outcome.
