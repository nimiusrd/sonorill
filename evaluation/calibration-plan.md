# Preregistered plan for calibrating complete loops

[日本語](calibration-plan.ja.md)

Fix the split, domain, objective and release checks before search. The goal is traceable coefficients. No historical accuracy target enters the search.

## Scope and history

[Issue #2](https://github.com/nimiusrd/sonorill/issues/2) and [PR #3](https://github.com/nimiusrd/sonorill/pull/3) changed evaluation material. The estimator in baseline `f88faca` is identical to the one on development commit `e2618b4`. Git cannot prove which experiment determined each number. We include potentially affected loop paths conservatively.

| History and evidence | Disposition |
| --- | --- |
| `88a4ff5`, `3a49aa1`, [short excerpts](short-excerpts.md) | Extra tuning on the earlier loop set is documented. The current `PartialChords::refine` variation, cadence and restoration terms apply only to recordings. Keep them. Reselect the denominator shrinkage later reused on the loop path. |
| `30fb224`, [seam study](loop-stability.md) | Reselect the dense-window soft floor, crossfade width, prominence relief and compression increment for short cycles. Keep the eight-second processing budget, four subdivisions of the FFT hop and corresponding phase normalization. They define work and window geometry shared by both paths. |
| `9b7bd30`, [loop keys](loop-accuracy.md) | Reselect both templates, low-note acceptance, shared-scale concentration and completeness, IV/V support, relative-key and flat-seventh adjustments and bounds. |
| `e7e486f`, [parallel modes](parallel-keys.md) | Include the revised major profile, thirds, sixths, sevenths, mixed-third penalty, coverage taper and parallel bound. Keep the recording-only cadence and sixth/seventh contrast. |
| `426facc`, `6b96be0`, [tonic](tonic-albums.md), [simultaneous pitches](tonic-artists.md) | Reselect bass/triad and pair votes, tapers and bounds. The progression and crowding changes in `a7371e7` and `059ee79` target longer recordings. |
| `d2c6a74` through `eacc9f7`, `0cdaca0` | Preserve earlier peak selection and harmonic attenuation, third support in accumulated roots, base compression, 200 ms minimum, spread, note count, correlation, decision margin, confidence scaling and recording profiles. The later mode check uses the same decision margin. The cycle origin follows a lexicographic rule. |

The 12 pitch classes, intervals, relative-key mapping, minimum triad size, centering, geometric means, chord-window fractions, sign symmetry and unit clamps follow mathematical or musical definitions. The triad denominator tracks the root weight plus two. Separate historically shared tunables only where cycles use them. The public chroma still uses the ordinary windows.

## Data and split

[corpus.rs](calibration/corpus.rs) defines the original v1 exercises. Eight pulses of scale degrees drive additive synthesis directly in memory. Labels come from the exercise. No external waveforms, derived features, labels, historical splits, caches or earlier scores enter the search. Reserve all 59 CC0 loops and their families for the final regression.

- Families 0–15 use single lines and bass. Families 16–31 use chords and layered instruments. Each has 12 tonics × two modes × two arrangements × two lengths. Families 32–39 use a pedal and seconds, fourths and fifths with no third. Score tonic only there.
- Choose eight beats at 62/72/92/115/138/164 BPM or sixteen at 72/84/90/100/112/120 BPM. Use original frame counts to classify clips below eight seconds. Vary sample rate (11,025/16,000/22,050 Hz), four harmonic envelopes, small tuning offsets, percussion and short reflections. SplitMix64 uses `0x4465677265650000 XOR variant ID` for style and tempo, `0x72696c6c00000000 XOR style` for noise.
- Family ID modulo four gives training groups 0, 1 and 2 (864 cases each) and validation group 3 (ten families, 864 cases). Preserve family across keys, arrangements, changes of tempo and rotations. Reject duplicate canonical cyclic differences in both degrees and semitones. Families are the independent units.
- Require 24 training-only theory checks in two registers and both modes. Check six situations involving a sixth chord or minor seventh over distinct bass notes, extended chords with an upper triad, a flat seventh, a borrowed sixth, a pentatonic line and diatonic harmonies. Two further checks adapt hand-written voice-count ratios from the synthetic unit tests. They check a change of tonic with a simultaneous fifth and the root and confidence constraints on resolving mixed thirds. These checks use no measured features or scores from previous recordings. Exclude them from accuracy counts.

## Search space

[space.rs](calibration/space.rs) specifies the discrete draws. Endpoints are inclusive. Correlation and normalized signal scales define the domains. The search build omits the installed parameter file.

| Quantity | Choices and rationale |
| --- | --- |
| Each mode profile | Correlation ignores scale, so set tonic to 1. In sixteenths, draw third 8–15, fifth 8–16, other diatonic notes 2–8 and the additional seventh (flat in major, raised in minor) from 1 through the native seventh. Retain chord-tone priority. Other bins stay zero. |
| Bass and short audio | Bass floor from 1/128 to 1/8 in powers of two. Start the soft ramp at 1/4, 1/2 or 3/4 of the ordinary threshold. Crossfade over 1/8–1/2 of the eight-second budget in one-second steps. Prominence relief 0–4/8 in eighths. Add 0–0.6 in tenths to the root exponent to stay at or below linear. |
| Pitch contributions | Root weight 1, 1.5, 2, 3 or 4 times another chord tone. Tolerate outside-scale mass to 1/{4,5,6,8,12,16,24}. Require 1/8–8/8 of an even 1/7 per scale degree. Third absence, mixed thirds, flat seventh and combined flat sixth/seventh each use {1,2,3,4,6,8,12}/8 of an even 1/12. |
| Vote caps and slopes | Draw independent tonic, relative, flat-seventh and pair caps from {1,2,3,4,6,8}/32 of unit correlation. Multiply by {4,8,16}, {1,2,4,8}, {2,4,8}, {2,4,8,16} respectively for gains. Inverse multipliers give the saturation contrasts. Bound the tonic above only. Signed correction limits are symmetric. |
| Indirect votes and pairs | IV/V and indirect dominant weights each take 1/4, 1/2, 3/4 or 1. Denominator shrinkage from 1/32 to 1/2 in powers of two. For pair and mode tapers separately, choose the start from 1–4, the end from start+1 through 7, then divide by eight. |
| Parallel mode | For a two-score difference draw conflict gain and cap separately from twice the unit-correlation cap grid. Exponent 1–4. Sixth weight {1/4,1/2,1,3/2,2}, bass contrast and leading tone each {1/4,1/2,1,2,4}. |

## Scoring and stopping

[trial.rs](calibration/trial.rs) checks indices 0 through 1,048,575 once each. Initialize SplitMix64 for each proposal with `0x534f4e4f52494c4c XOR index` and draw via integer remainders. Stop if none passes the required checks.

Compute each group's tonic accuracy T, exact accuracy K, exact major and minor rates M and m, abstention rate U, relative and parallel error rates R and P. Use all cases for T and U, mode-labelled cases for K, R and P, and the respective mode totals for M and m. Retain abstentions in denominators. The suffix s denotes clips under eight seconds. Multiply each rate by a million and round down.

```text
Q = 4T + 4K + 2 min(M,m) + Ts + Ks - U - R - P
S = Q0 + Q1 + Q2 + min(Q0,Q1,Q2)
```

Weight tonic and exact key equally, with extra credit for the weaker mode, short clips and weakest group. Maximize S, breaking ties by lowest index. Require identical keys and confidence bits between direct analysis and reused statistics on a per-case check spanning all 60 front ends and on the winner across every training case.

Commit the vector before any validation or [59-loop regression](open-loops.md). No retries or substitution of runners-up. Investigate and hold adoption if any condition applies.

- On either evaluation set, overall or below eight seconds, an original-audio decline in tonic or exact accuracy or increase in abstention by **at least ten percentage points and at least three cases**. Apply the same limit to overall transposition tracking in each direction on the 59 loops. This practical safeguard limits reactions to one or two cases in small groups. It is not a significance test.
- Any JSON discrepancy across seams, any change in ordinary recording keys, confidence or chroma, failed reproducibility or failed behavioral tests. Incomplete validation remains outstanding.
