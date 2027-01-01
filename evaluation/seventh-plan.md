# Preregistered comparison for loops with a flat sixth and flat seventh

[日本語](seventh-plan.ja.md) · [Issue #10](https://github.com/nimiusrd/sonorill/issues/10) · [Alternatives](seventh_patch.py) · [Decision rules](seventh_metrics.py)

The reference is `a60133ad1b199fcfc1546586e7c01adeeac48fda` after #9. Freeze the inputs, split, interventions, metrics, tolerances and selection before comparison. Reserve v1, v2, #7, #9 and CC0 for diagnosis and regression. Select on the new even families only, with no external recordings or derivatives.

## Scope and reference diagnosis

For `Tonality::from_loop` and `--loop-key`, keep the 24-way ranking, decision gates, tonic and accepted reversals. The primary error is choosing parallel minor for a major loop with one brief major third, a flat sixth and a flat seventh.

The [observer](seventh_trace.py) instruments a temporary build and checks the key, confidence and public chroma bits against the untouched library on identical PCM. Join targets and IDs only after inference. For semitone i above the reference tonic, multiply the centered, unit-length input's i-th element by the difference of the corresponding major and minor coefficients after separately centering and normalizing the two profiles. Check the sum against the original correlation difference. Separate relative votes from the flat seventh contribution −2p. Tonic votes are equal for both modes. Record the signed final comparison and the flip at the selected tonic. Never add a failed challenge to the scores.

Reproduced the #9 predictions. Of 768 cases, 346 abstentions split into 249 with fewer than three prominent classes and 97 without an eligible triad among three classes. The remaining 422 parallel errors had mean major minus minor components −0.06503 for correlation, −0.04828 for relative votes and −0.21954 for the seventh vote. The normalized flat seventh bin itself contributed +0.00272. Also measure adjacent windows separately in the 226 with simultaneous contrast at most 1/2. These observations diagnose the reference and do not select a candidate.

## New inputs

The [original 19-pulse patterns and labels](calibration/seventh_corpus.rs) are MIT OR Apache-2.0. The [regeneration test](test_seventh.py) recreates 36 upper lines with Python Random(1019). Start at 0 and sample uniformly from 0134 (0123456 for relative keys), excluding the preceding degree. Reject a final 0 or any count outside 3–7 (1–7 for relative keys). Audit cyclic differences in degrees and in major and minor semitones. Each line has 19 nonzero changes with no shorter period. All previous lines have at most 17. Keep every transposition, rotation, length and timbre of a family on the same side. Even zero-based indices give 18 training families. Use the 18 odd families only after the lock. Except for the symbolic audit, exclude old cells and the opposite split from the measurement binaries.

Each split contains 48,000 cases. Use all 12 tonics, lengths below and at least 8 s, 11,025/16,000 Hz, four timbres. Short patterns have two pulses per beat at 76/88/102/124 BPM, long ones one at 96/108/118/132 BPM. Offset events by family with SplitMix64 seeded by `0x536576656e746831 XOR family`. Match tempo and timbre within even/odd pairs.

| Task | Families | Cases | Design |
| --- | ---: | ---: | --- |
| Parallel | 8 | 46,080 | Both modes. Third once or three times, amplitude 0.16/0.32, simultaneous or broken. No sixth or flat/natural sixth at 0.15/0.29. Flat seventh absent or at 0.13/0.26. 120 variants |
| Relative | 4 | 384 | Ten tonic and nine relative triads, two bass/upper settings, both modes |
| Fifth harmonic with independent third | 2 | 768 | Bass harmonic at 43% of fundamental amplitude. Vary third count, level and seventh presence |
| Mixed thirds | 2 | 384 | Vary order, second level and seventh presence. Score tonic only |
| No independent third | 2 | 384 | 192 each with and without fifth harmonic. Vary bass level and seventh presence. Score tonic only |

From least significant digit, parallel variants encode seventh (3 levels), sixth (5), third level (2), count (2) and articulation (2). The third lasts half a pulse. In broken variants it follows the bass and precedes the fifth. Use a constant scale of 0.22. For 15,360 triplets per split, verify that both added sevenths leave PCM outside their pulse unchanged and that all three waveforms differ within it. The primary slice has 3,072 single major thirds with flat sixth and flat seventh. There are 1,536 matched controls without the seventh.

## Eleven alternatives

Only reconsider an initial minor decision that passed the original sixth and triad comparisons without a flip. Write its major minus minor difference as −gap. Require a comparison of at least +0.01 to choose major. Take the smaller of the original and new margins for confidence. Never add either earlier challenge.

- A replaces the correlation difference only. The sixths option moves each sixth coefficient halfway towards its across-mode mean. The shared option replaces all non-third weights by their across-mode means. Recenter and renormalize each profile independently. Preserve relative support.
- B attenuates the −2p seventh term. Peak uses the simultaneous triad contrast from #9. Span tracks the largest minimum across adjacent windows of the weighted excess over 1% power after overtone suppression, separately for every pitch. Break runs on silence. Accumulate sparse and dense windows separately and use the existing crossfade. As for peak, divide the major minus minor third value by their sum plus 1% of the loudest window weight. Either takes the larger contrast. Separately count occurrences above 1% and longest runs for both thirds in the dominant pass.
- A alone uses peak for eligibility. All variants require contrast q above 1/2 (stronger peak exceeds three times the other plus the floor), major third above three times minor third, minor third below MIXED_FLOOR, sum of thirds below THIRD_FLOOR, tonic and fifth both above 1% and summed flat sixth and seventh at least SEVENTH_FLOOR. B's reduction fraction is min(1, 4q−2) × (1−minor third/MIXED_FLOOR). With no competing peak this ramps from twice to four times the floor.
- Compare two A, three B and six A×B builds to the current one on shared PCM. The new margin is −gap plus the A correlation change plus B's 2p times the reduction fraction. An absent term is zero. No further threshold search.

## Selection and stopping

K is exact among all mode-labelled cases, T correct tonic and U unknown among all inputs. Abstentions stay in denominators. Use the same rules for training and independent replication.

- K must improve in the primary slice, parallel major and all parallel. Require primary and major gains each in at least five of eight families and no overall parallel K loss in any family.
- No K loss in matched major controls without the seventh, parallel without the seventh overall or in major, parallel minor, parallel short, parallel long, all short, relative, harmonic with independent third overall or in minor. No rise in parallel minor→major or relative errors in their respective tasks. No changed decisions on mixed or missing thirds.
- Tonic, decision availability and public chroma must match per input. Only minor→major changes are allowed. Confidence must never increase and must match bitwise for unchanged keys.
- Among passing builds maximize primary K, then overall parallel K, then minimize all correct→wrong transitions. Prefer no extra adjacent-window state, then a single intervention, then [declaration order](seventh_patch.py). Hold if none pass. Commit one choice and source digests before independent replication and regression. No rule changes, retuning or fallback to a runner-up.

After locking, build both complete Git trees separately. Allow at most 0.50 percentage points K loss overall and short for v1 and v2. Preserve v2 relative and parallel K (overall, by mode and short), #7 and #9 parallel K (overall, by mode, short and one major third with flat sixth) and relative K. Join the old 64 by ID and require no relapse in the 31 fixed in #7 or 22 fixed in #9. Follow the 422 and 346 from #9 separately and preserve K for the matching no-seventh group. Check tonic, decision availability and public chroma equality.

In replication require bitwise key, confidence and chroma equality after moving the seam, key equality at 1/8 gain, and no more than 0.50 percentage points loss in each ±2-semitone tracking rate. Preserve CC0 overall and short T/K/U, Microlag K, both tracking counts and seam matches. Check ordinary CLI, 912 inputs through the recording path, 4,096 public chroma inputs, existing and new tests and CI. Keep the reference and report the reason if a requirement fails or remains unverified.
