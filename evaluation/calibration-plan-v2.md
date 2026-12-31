# Constrained calibration of loop keys, v2 preregistration

[日本語](calibration-plan-v2.ja.md) · [Full v1 search space and rationale](calibration-plan.md)

Freeze this plan before search. The baseline is main at the start of the work, `8bd46a9db8f19a1bf9a2302aca325ded793440d8` after [PR #4](https://github.com/nimiusrd/sonorill/pull/4). The v1 `calibrate.py --baseline` remains pinned to `f88faca`. The [v2 comparison](regression_v2.py) extracts two archives of the v2 baseline, replacing only `src/tonality/tuning.rs` in the candidate tree.

## Constants of the experiment

Independently select two pitch profiles and 33 scalars for complete cycles while preserving existing behaviour. Keep the recording parameters, estimator structure, public API, CLI, licensing and dependencies unchanged.

- Check SHA-256 of the [generator](calibration/corpus.rs) and [search space](calibration/space.rs) against the baseline. Use exactly the three v1 folds with family index modulo 4 equal to 0, 1 or 2, each containing ten families and 864 examples. Reserve the ten families with remainder 3 for regression. Keep variants together.
- The [search build](calibrate_v2.py) skips installed weights and erases the ten validation cells from its staged source. It has no new validation module, locked vectors, evaluation results or external recordings. No Apple Loops, derived data or historical metrics enter the experiment. The 59 CC0 loops and related material are excluded from tuning.
- Seed SplitMix64 independently for each index in `0..1048576` with `0x534f4e4f52494c4c XOR index`. Generate an ungated serial reference before the candidate checks. Compare every field of each vector installed in the parallel trial to its serial counterpart. Rejecting a draw cannot consume randomness for another index.
- Keep [v1 scoring](calibration/trial.rs). Floor each rate after multiplying it by one million. T is tonic accuracy, K exact key accuracy, M and m exact accuracy in major and minor, U abstention and R and P relative and parallel errors. The suffix s means under eight seconds. T and U use all cases, K/R/P use mode-labelled ones, and M/m use each mode. Denominators include abstentions.

```text
Q = 4T + 4K + 2 min(M,m) + Ts + Ks - U - R - P
S = Q0 + Q1 + Q2 + min(Q0,Q1,Q2)
```

## Required checks before scoring

After setting the candidate, [trial.rs](calibration/trial.rs) and [contracts.rs](calibration/contracts.rs) run these checks in order. Count only the first failure and skip later checks. `first_by_gate` follows execution order. `first_rejections` aggregates checks with the same name. No check earns points.

1. `triad` calls the same `Evidence::tonic_support` as the [unit test](../src/tonality.rs) in all 12 transpositions. Equal tonic and fifth bass with no root evidence must give all zeros. After adding a minor triad, the tonic must reach the cap and strictly beat the fifth. The minor third must receive a negative vote. All votes must survive swapping the third to major, setting the fifth's ending to 100 and quadrupling bass. Record the isolated pass count. The reference count of 279,202 is a cross-check only. Never filter by index or coefficient ratio. Reproduce the v1 counterexample only in a [separate test binary](test_calibrate_v2.py).
2. Preserve `dominant-v1`, `mixed-v1` and the original 24 controls in order. Two registers × two modes × six checks (`relative`, `extended`, `seventh`, `sixth`, `line`, `scale`).
3. Mirror the existing tests for dominant reversal, mixed-third resolution and confidence across all roots, absence of ending votes, endpoints and midpoint of pair support, conflict penalty, shared-scale bounds, supporting chords and disabling the flat-seventh correction with a clear third.
4. Check key or abstention for 127 [mono test inputs](../tests/tonality.rs). There are 24 each for relative, extended, parallel, pentatonic and full-scale exercises, four borrowed-sixth cases and three ambiguous voicings. Exercise seams, stereo, invalid input, silence, very short signals, public chroma, WAV, CLI and ordinary recordings using the actual tests after locking. Leave the tests and their expectations intact.

Stop if no candidate passes. Maximize S and take the smallest index on a tie. Compare the winner, every Q, S, rejection counts, all coefficients and SHA-256 with LF endings between five- and three-worker runs. Demand identical keys and bit-identical confidence from the direct and cached paths for 2,592 checks covering all 60 front ends, then all 2,592 examples for the winner. Commit one `evaluation/calibration/locked_v2.rs` with its scores and hash before examining any results below. No further search, hand edits or runner-up substitutions.

## New independent synthetic validation

[holdout_v2.rs](calibration/holdout_v2.rs) defines the exact `CELLS`. Each describes an upper voice in eleven equal pulses using zero-based major or natural minor scale degrees. Original generator and labels under MIT OR Apache-2.0, with no third-party samples, scores, labels or additional credit requirements. All PCM stays in memory.

| Family | Count | Ground truth and challenge | Examples |
| --- | ---: | --- | ---: |
| pedal | 8 | Continuous tonic bass and only degrees 1, 2, 4 and 5 above it. Score tonic only. Report short pedals separately. | 384 |
| relative | 4 | Alternate six home and five relative triads. Accent the home bass and return home while emphasizing the rival note above. | 384 |
| parallel | 4 | One exposed third defines mode over root and fifth. Borrow the opposite mode's sixth. | 384 |
| rival | 4 | Tonic and fifth alternate at equal levels for half a pulse each. The upper triad determines the label. | 384 |

Each family has 12 tonics × two arrangements × two lengths, with two modes where labelled. Reserve all 20 families and 1,536 examples for validation. Of 768 short cases, 192 are pedals. Use 11,025 or 16,000 Hz and four additive timbres. Short cases take 11 beats at 86/96/120/165 BPM. Long cases take 22 beats at 120/132/144/165 BPM and include exactly eight seconds. Timbre, transposition, mode, tempo and origin never create another family.

Audit the symbolic patterns without scoring audio. In both scale degrees and semitones, drop repeated notes, take the shortest period of cyclic intervals and compare its lexicographically smallest rotation. Reject collisions between new families or with any of the previous 40. Each new sequence must have 11 irreducible changes. This also excludes matches with the previous eight-pulse cells, theory checks of at most six pulses and static algebraic probes.

## Post-lock comparisons and hold criteria

- Report the new 20 families, ten v1 regression families and [59 CC0 loops](open-loops.md) separately. Show T, K, U, R and P overall, by length, mode and family. Split previously unknown cases into correct and wrong resolutions, using exact correctness where labelled and tonic otherwise. Group Pulse parts and tempos into eight families, and all Microlag into one. Do not treat variants as independent samples in significance tests.
- Hold on a loss of T or K or increase in U of **at least ten percentage points and at least three cases**, on originals overall or under eight seconds in any cohort. Apply the same threshold to a drop in tracking for each of −2 and +2 semitones on the full CC0 set. Abstentions fail tracking. Mode must persist where labelled.
- Check CC0 hashes, duplicates, every JSON field across seams, public chroma and ordinary CLI bytes. Compare synthetic public chroma and the ordinary key, confidence and chroma for 912 recordings bit for bit. Run all debug and release Rust tests separately on baseline and candidate. Hold on any invariant violation, test failure, inability to reproduce or incomplete mandatory check.
- Copy the frozen file verbatim into production and verify identity only if all checks pass. Otherwise retain production weights and record the failed checks alongside the candidate.
