# Parallel loop keys · preregistration for #6

[日本語](mode-plan.ja.md) · [Generator](calibration/mode_corpus.rs) · [Decision rules](mode_metrics.py)

Freeze this plan and the generator before comparing interventions. Baseline v2 is `9f02c31a9a452124cebed64a5ad3c74860aab78a` (draw 499867). The 384 previous parallel cases are for **baseline diagnosis and post-lock regression only**. [Tracing](mode_trace.py) checks a temporary observer against the unchanged API on the same allocation, including all chroma and confidence bits. It separates the interleaved relative and flat-seventh additions, checks reconstruction and records the actual winner and rejection path. Ground truth locates the reported score difference after prediction.

## New data

Original MIT OR Apache-2.0 exercises and labels, no external material, historical audio caches or recorded PCM. Use the existing additive oscillator. The 28 literal upper voices are authoritative (proposed using Python Random seed 608). Index parity owns the split, even for training, odd for replication. Every rendering of a family stays together. SplitMix64 seed `0x54726961645f3133 XOR index` sets the phase of extra voices. Zero-based degrees in major or natural minor. The audit checks distinct cyclic interval signatures in degrees and semitones, ignoring pitch, origin, register and tempo. Each new carrier has 13 changes with no shorter period. Existing v1 and v2 audits cover 40 and 20 families of at most 8 and exactly 11 changes respectively. Audit symbols only. Erase all v1 and odd cells, omit v2 in training builds.

Each split has 14 families and 14,496 loops. Every family has all 12 tonics, both modes where defined, and two lengths. At 11,025 or 16,000 Hz, short loops take 13 beats at 100/120/144/156 BPM, long ones 26 beats at 132/156/180/195 BPM (including exactly 8 s). Timbres include a sinusoid and three harmonic spectra. Family and sound design are paired by index across splits. This tests new patterns within a shared synthesis model.

| Task | Families | Cases per split | Construction |
| --- | ---: | ---: | --- |
| parallel | 6 | 13,824 | Root and fifth under an upper line without modal thirds or sixths. The extra third determines mode. Cross 1/3 attacks × 0.16/0.37 gain × two octaves × borrowed sixth gain 0/0.17/0.36 (two attacks if present) × flat seventh off/on. Use a flat sixth in major, natural sixth in minor. |
| relative | 4 | 384 | Seven stronger home triads against six relative triads. Two bass and upper arrangements. |
| harmonic | 2 | 192 | Three true thirds against a tonic with a strong fifth harmonic at two bass levels. |
| open | 2 | 96 | Same harmonic risk, no independent third, sixth or seventh. Score tonic only. |

## Controls and candidate choice

Use the same training PCM for all contrasts. Keep v2 profiles and every fitted constant in the candidates. Diagnose by removing relative, flat-seventh and final sixth votes one at a time, halving and doubling `THIRD_FLOOR` separately at the two sites, and equalizing the non-third profile weights across modes by their means. These artificial controls are ineligible. Report results and separate the initial profile, relative, seventh and tonic effects and the final bass thirds, sixths, leading tone and mixed-third penalty. Inspect the single-third plus borrowed-sixth subset and its reverse.

Use a continuous measure of a brief **simultaneous** triad. For each root and mode take the strongest window value of the minimum post-suppression share among root, third and fifth, minus the existing peak floor, floored at zero and weighted by the existing squared level. Let these peaks be M and m. Divide M − m by M + m plus one peak floor times the maximum squared level (zero for silence). This bounds the signed strength, cancels common gain, discounts conflicting evidence and gives short, clean events a voice. Blend maxima directly by the existing dense weight because repeated phases do not add mass to a maximum.

- **early** attenuates only the flat-seventh vote by one minus positive strength.
- **final** attenuates only a sixth opposing the strength by one minus its absolute value.
- **both** combines those changes. No positive bonus, changed root vote, new fitted gain, or alteration of rejection and confidence rules.

Apply the following fresh-data gates first on training alone. Among eligible candidates minimize the number of changed decision stages, then maximize parallel exact count, then parallel major exact count, then prefer final (cannot change the selected tonic or availability). Stop if none pass. Commit exactly one implementation with training results and rationale before any replication or regression result. No retuning, replacement or gate changes after lock.

## Gates fixed before contrasts

T (correct tonic) and U (unknown) use all inputs. K (exact), P (same tonic, opposite mode) and R (relative key) use all mode-labelled inputs, including unknowns. For transitions C means exact on labelled inputs and correct tonic otherwise, W a decided error, U an abstention. Report all six directed changes, separately by task, mode, duration and family. Count variants descriptively, never as independent trials. Compare integer counts by cross multiplication, without rounding.

| New training and independent replication, each vs v2 | Required change in percentage points | Rationale |
| --- | --- | --- |
| Parallel K overall and major | both strictly positive | Target and net benefit |
| Parallel minor K, minor P | K ≥ −0.50, P ≤ +0.25 | Allow at most one lost key in 200, halve that budget for a direct reversal |
| Parallel short K | ≥ −0.25 | Protect the previous weak slice |
| Parallel and all inputs, each T and U | T ≥ −0.25, U ≤ +0.25 | Limit substitution by root errors or abstention to one in 400 |
| Relative K and R, harmonic K, open T | no deterioration | Small controls and preservation of previous relative gains |
| Six parallel families | major K improves in ≥4, no family K falls by >1 | Require a majority and bound concentrated losses at twice the minor budget |

For v1 (10 families) and v2 (20), separately overall and short, allow at most 0.50 points deterioration in each T, K and U. Additionally require no loss in v2 relative K or parallel K overall, major, minor and short. On the small 59-loop CC0 set require no deterioration in T, K or U overall and short or in tracking at either ±2 semitones. Report Microlag separately even at zero. Require identical seams, public chroma, normal CLI and 912 recording results (keys, confidence and chroma bits). Build **full separate Git archives** of the baseline and lock, verify revisions, source diff and binary identities, and share PCM. Require the existing Rust contracts, new gain, transposition and seam tests, debug/release and CI checks. Any failure or missing mandatory comparison holds the implementation at v2. Keep the diagnostic record.
