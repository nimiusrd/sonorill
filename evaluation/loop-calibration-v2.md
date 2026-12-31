# Constrained calibration of loop keys, v2

[日本語](loop-calibration-v2.ja.md) · [Preregistration](calibration-plan-v2.md) · [Candidate and search log](calibration-lock-v2.md) · [All coefficients and family tables](calibration-tables-v2.md)

**We adopted the fixed vector.** We copied candidate `499867` verbatim into the [library](../src/tonality/tuning.rs). It passes the tonic versus fifth test. No preregistered hold condition fired overall or below eight seconds in any of the three cohorts, or for CC0 transposition tracking.

Results were mixed. On 20 new families, tonic hits rose by 46 and exact keys fell by one. **The gain on short pedals did not replicate on the new families.** On short parallel-key exercises alone, exact matches fell from 70/192 to 50/192. CC0 exact matches fell from 25/29 to 24/29.

## Order of operations

| Stage | Commit | Contents |
| --- | --- | --- |
| Baseline | `8bd46a9db8f19a1bf9a2302aca325ded793440d8` | main after [PR #4](https://github.com/nimiusrd/sonorill/pull/4). The separate v1 baseline is `f88faca` |
| Before search | `100408390f12d955b350a49a113c8b4f13802f65` | Conditions, cells, labels, split, search and measurement scripts, hold criteria |
| Before validation | `295f5aab9a114e04b0fb9b465e85bf0fbb57bc3c` | [One proposal](calibration/locked_v2.rs) and log. Production weights still unchanged |
| After validation | `4c7be02b439cd6565a956ba58172c4870b89fd01` | Identical installed file and lock integrity tests |

The frozen and installed files share SHA-256 `26a7bc46605497e446777fca516dde0d86a7e43026175ebcdade937bd4536ae4` with LF endings.

We ran this experiment on 31 December 2026 UTC. The [v1 report](loop-calibration.md) and its frozen proposal remain available. Search reads no production coefficients, v1 proposal, evaluation results or external audio. No Apple Loops, derived material or historical metrics were used. We wrote the synthetic patterns and labels ourselves. The generator is licensed under MIT OR Apache-2.0. No audio ships with the repository.

We retained the [30 training families](calibration/corpus.rs), [domains](calibration/space.rs), seed, draw order, Q, S and tie-break from v1. Each index uses SplitMix64 seeded with `0x534f4e4f52494c4c XOR index`. Every field of every vector read back after checking a parallel trial matched its ungated serial counterpart across all 1,048,576 indices.

## Checks and selection

[Candidate evaluation](calibration/trial.rs) first installs the vector, then invokes the actual `Evidence::tonic_support`. The probe covers empty roots, equal bass and triad evidence, third substitution, ending and gain changes in all 12 transpositions. **279,202 passed this check alone**, matching the independent reference count. This number played no role in acceptance. A [separate test](test_calibrate_v2.py) verifies that v1 index `847817` reproduces the locked file and fails the first check. Its raw votes of about 0.081229 and 0.051335 both clip to 0.03125.

We count each failure at its first failing check only. The table aggregates repeated checks of each type. Zero means no rejection among survivors of earlier checks. The [lock record](calibration-lock-v2.md) also gives the ordered counts for all 162 checks.

| Stage | First failures by check | Survivors |
| --- | --- | ---: |
| Tonic votes | triad 769,374 | 279,202 |
| v1 directions | dominant-v1 147,285, mixed-v1 103,306 | 28,611 |
| 24 v1 controls | relative 1,546, extended 2,729, seventh 2, sixth 12,453, line 964, scale 3,158 | 7,759 |
| [Unit test conditions](calibration/contracts.rs) | pairs 387. Zero each for dominant, mixed, ending, conflict, bounds, chords and clear-third | 7,372 |
| 127 mono inputs | pcm-relative 5, pcm-extended 148, pcm-parallel 0, pcm-sixth 16, pcm-line 422, pcm-scale 2,334, pcm-ambiguous 823 | 3,624 |

Five- and three-worker runs gave identical indices, logs and coefficient bytes. Fold Q values were 11,272,855, 11,371,524 and 11,537,035. Their sum plus the smallest Q gives **S = 45,454,269**. Direct analysis and cached statistics agreed on key and confidence bits in 2,592 checks covering 60 front ends, then on all 2,592 training examples for the winner. We independently recovered the same Q values from ordinary calls to `Tonality::from_loop` with the fixed vector. There were no manual edits, substitutions or further searches after the lock.

## Coefficients

The [full tables](calibration-tables-v2.md) compare baseline, v1 and v2. We normalized each profile to a unit tonic since correlation is invariant to scaling. The tables also show the baseline divided by five. Structural zeros and the normalized flat seventh in major (0.25) coincide.

- **27 scalars changed**, covering the bass and dense floors, short-loop prominence and root compression, shared scales and supporting chords, relative and parallel votes, the flat seventh, pair normalization and fading, and dominant weight.
- **Six scalars independently retained their values**. They are `FADE_SECONDS`, `ROOT_WEIGHT`, `TONIC_GAIN`, `TONIC_LIMIT`, `PAIR_GAIN` and `PAIR_LIMIT`. The selected tonic cap of 0.0625 separates the two votes at 0.0625 and about 0.051335. Selection was joint, so the effect of any individual weight is unidentified.
- The [scope](calibration-plan.md) excludes recording settings, interval and correlation definitions, shared decision margins and circular origin. The estimator algorithm, public API, CLI, dependencies, licensing and existing Rust tests are unchanged.

## Paired measurements after lock

The [comparison script](regression_v2.py) extracts two baseline trees and installs the frozen file in one. For [synthetic pairs](calibration/measure_v2.rs) both public APIs receive the same PCM slice. Counts below run from baseline to v2. Tonic hits and abstentions use all cases. Exact hits, relative errors and parallel errors use mode-labelled cases. Abstentions remain in denominators. Resolved counts split previous abstentions into right/wrong, using full keys where labelled. See [all denominators and outcomes by mode, family and length](calibration-tables-v2.md).

### Independent validation on 20 new families

| Group | Tonic | Exact | Unknown | Relative | Parallel | Resolved ✓/× | New unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 861→907 / 1,536 | 666→665 / 1,152 | 508→478 | 167→151 | 53→100 | 24/16 | 10 |
| <8 s | 448→492 / 768 | 345→359 / 576 | 236→208 | 84→68 | 31→61 | 20/16 | 8 |
| ≥8 s | 413→415 / 768 | 321→306 / 576 | 272→270 | 83→83 | 22→39 | 4/0 | 2 |

The [new cells](calibration/holdout_v2.rs) have eleven pulses and do not duplicate the older families or theory checks. Variants of the same pattern are correlated.

- **Eight pedal families** gave 72→72 / 192 tonic hits below eight seconds. None changed its count. Both versions abstained 120 times. Fewer than three prominent pitches accounted for 91→86 cases. Three pitches without a complete triad accounted for 29→34. All 72 correct tonics were reported as major at baseline and minor in v2. With no third, these cases have no mode ground truth.
- **Four relative-key families** gave 166→200 / 384 exact hits. All gains were on short inputs. Both versions scored 0/96 on long major examples. In `relative-4`, eight abstentions became correct and twelve became wrong.
- **Four parallel-key families** gave 169→181 / 384 tonic hits and 116→81 / 384 exact keys. With only one third and a borrowed sixth, major fell from 87 to 24 / 192 while minor rose from 29 to 57 / 192. [Post-lock tracing](diagnose_v2.py) showed that 33 of the 64 major cases reported as minor already favoured minor before the final mode vote. The other 31 flipped during that vote. Baseline counts were one and four respectively. Short parallel examples alone lost 10.42 percentage points. This slice within a preregistered cohort is an important limitation for review.
- **Four competing-bass families** scored 384/384 in both versions, leaving no room to measure a gain.

### Regression on ten v1 validation families

| Group | Tonic | Exact | Unknown | Relative | Parallel | Resolved ✓/× | New unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 773→790 / 864 | 768→768 / 768 | 91→74 | 0→0 | 0→0 | 17/0 | 0 |
| <8 s | 387→404 / 432 | 384→384 / 384 | 45→28 | 0→0 | 0→0 | 17/0 | 0 |
| ≥8 s | 386→386 / 432 | 384→384 / 384 | 46→46 | 0→0 | 0→0 | 0/0 | 0 |

All 17 additional hits came from short pedals. Family 35 gave 1→12 / 24 and family 39 gave 2→8 / 24, together 3→20 / 48. These exercises retrigger bass each pulse. The new eight families sustain it continuously. Upper voices, timbre, levels and duration also vary, so the cause cannot be attributed to articulation alone.

### CC0 regression on 59 loops

| Group | Tonic | Exact | Unknown | Relative | Parallel | Resolved ✓/× | New unknown |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 51→51 / 59 | 25→24 / 29 | 3→3 | 1→2 | 0→0 | 0/1 | 1 |
| <8 s | 16→16 / 20 | 8→8 / 11 | 3→2 | 1→2 | 0→0 | 0/1 | 0 |
| ≥8 s | 35→35 / 39 | 17→16 / 18 | 0→1 | 0→0 | 0→0 | 0/0 | 1 |

Following the [sources, terms and protocol](open-loops.md), all WAVs matched the [frozen hashes](loop_sources.py) with no duplicate PCM. The eight Pulse families scored 24/24 on chord keys and bass tonics each. Microlag scored 1→0 / 5 for explicit keys and 2→3 / 5 for tonics with modal labels. Both versions abstained on the sole tonic-only file. Four original predictions changed.

| Microlag case | Baseline→v2 | Outcome |
| --- | --- | --- |
| A major bass | unknown→F# minor | Relative error |
| C# minor guitar | C# minor→unknown | Lost one exact hit |
| F# major guitar | A# minor→C# major | Both tonics wrong |
| F harmonic minor guitar | A# minor→F minor | Gained one tonic hit, mode unscored |

Duration buckets use original frames. Both versions matched complete JSON across 258/258 seam changes and 59/59 half-cycle changes per shift. The ±2-semitone protocol also changes sample rate and duration. Tracking was 56→55 / 59 at −2 and 56→56 / 59 at +2, counting either abstention as failure. Public chroma agreed for all 59 originals and all 59 cases per shift. Ordinary CLI output matched byte for byte for all 59. The v1 regression script independently agreed across both builds, three length buckets and three transpositions, including the list of changes.

## Decision and limitations

- In each of the new, v1 and CC0 cohorts, we checked for losses of tonic or exact accuracy or increases in abstentions overall and below eight seconds. No deterioration reached both ten percentage points and three cases. The same held for tracking in each direction across CC0. CC0 exact accuracy fell 3.45 points.
- Baseline and candidate each passed 179/179 Rust tests in both debug and release. Public chroma matched bitwise on all 1,536 and 864 synthetic examples. We processed the same 864 ordinary recordings and 48 fading four-cycle repetitions of family 19 as v1 in chunks of 1,337 samples. Keys, confidence and chroma matched bitwise on all 912.
- These thresholds are operational. The generators have limited timbres and articulation, and only two CC0 examples are labelled major. The measurements cannot establish statistical significance or general performance on songs. Mode predictions deserve particular caution on weak thirds and modally ambiguous input.

## Reproduction

Two post-lock measurements in separate temporary directories produced identical `results.json` bytes. SHA-256 with LF endings was `78b7053ed5adc5b07f7d908e087d29f03525c6713edaba09b2ee71cce32a5a94`.

Tested on macOS 27.3 arm64, rustc 1.98.1, rustfmt 1.9.0 and Python 3.14.7. Use a Git checkout with history and LF endings, Rust with rustfmt and Python 3.12+ standard libraries. Floating point and formatting may vary across environments. Search needs no audio files. For independent replay, set `CC0` to the parent of `pulse/` and `microlag/` from the [acquisition instructions](open-loops.md).

```sh
set -eu
work=$(mktemp -d)
lock=295f5aab9a114e04b0fb9b465e85bf0fbb57bc3c

python3 -B evaluation/calibrate.py audit
python3 -B evaluation/calibrate_v2.py audit
python3 -B -m unittest discover -s evaluation
for n in 5 3; do
  python3 -B evaluation/calibrate_v2.py search --jobs "$n" \
    > "$work/$n.rs" 2> "$work/$n.log"
done
cmp "$work/5.rs" "$work/3.rs"
cmp "$work/5.log" "$work/3.log"
cmp "$work/5.rs" evaluation/calibration/locked_v2.rs
cmp evaluation/calibration/locked_v2.rs src/tonality/tuning.rs
cat "$work/5.log"

python3 -B evaluation/regression_v2.py --lock "$lock" --cc0 "$CC0" \
  > "$work/results.json" 2> "$work/tests.log"
python3 -B evaluation/tables_v2.py "$work/results.json" > "$work/tables.md"
cmp "$work/tables.md" evaluation/calibration-tables-v2.md
python3 -B evaluation/diagnose_v2.py --lock "$lock" > "$work/trace.json"
cat "$work/trace.json"
```

The [comparison](regression_v2.py) lists hold reasons in `alerts`. Omitting `--cc0` marks the run incomplete and exits unsuccessfully. `tests` contains exit codes by version and profile. The [table generator](tables_v2.py) reads JSON that also includes length and mode subsets within each family. Optional [diagnostics](diagnose_v2.py) observe decision branches in throwaway copies after the decision.
