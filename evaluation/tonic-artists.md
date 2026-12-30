# Tonic stability and retrieval across artists

[日本語](tonic-artists.ja.md) · [Earlier evaluation](tonic-albums.md) · [Usage](../README.md)

> **Archived loop evaluation.** The Apple Loops procedures and figures on this page are historical.
> Exclude those recordings and derivatives from tuning, validation and regression tests.
> Use the [current CC0 loop evaluation](open-loops.md).

We compared `2d94cfa` and `059ee79` on identical audio. Tables show earlier → current counts and give a single number where the counts agree.

- **Tonic accuracy** rose to 278/360 guitar recordings from 275/360 and to 445/822 complete loops from 433/822. The two other guitarists had two fewer correct tonic estimates overall. Much of the loop improvement came from resolving previously unknown cases.
- **Key stability under one-second shifts** held on 30-second excerpts. Of the 2,988 pairs both versions could estimate, 2,840 → 2,842 agreed. Estimates up to 20 seconds stayed unchanged. Agreement fell by one pair among 2,020 at 21, 23 and 25 seconds combined.
- **Cross-artist retrieval** used one query from each of 174 additional artists against a fixed catalog of 352 tracks. The top five included a match to the genre tag for 52 queries with the old default, 54 with the new default and 60 with `discovery` plus `--neighbors`. For a further 214 artists, the corresponding counts were 66, 65 and 75. The effect varied with the mix of albums and genres.

## Scoring the tonic separately from the key

Tonic accuracy counts the correct pitch class. An exact key also requires the correct major or minor mode. Correct counts use every input, including abstentions in the denominator. “Both” restricts the comparison to inputs for which both versions returned a key.

| Reference | N | Tonic | Exact | Unknown | Both | Tonic on both | Exact on both |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All guitar recordings | 360 | 275 → 278 | 256 → 259 | 20 → 18 | 335 | 274 → 275 | 256 → 257 |
| Recordings in major | 240 | 182 → 185 | 163 → 166 | 13 | 223 | 181 → 182 | 163 → 164 |
| Recordings in minor | 120 | 93 | 93 | 7 → 5 | 112 | 93 | 93 |
| Two other guitarists | 120 | 89 → 87 | 82 → 80 | 8 → 7 | 110 | 89 → 86 | 82 → 79 |
| All loops | 822 | 433 → 445 | 399 → 410 | 106 → 95 | 712 | 433 → 436 | 399 → 401 |
| Loops in major | 145 | 56 → 58 | 49 → 51 | 16 → 13 | 129 | 56 | 49 |
| Loops in minor | 677 | 377 → 387 | 350 → 359 | 90 → 82 | 583 | 377 → 380 | 350 → 352 |
| Under 8 s | 431 | 240 → 244 | 217 → 220 | 49 → 46 | 380 | 240 → 241 | 217 |
| Separate loop families | 291 | 157 → 159 | 139 → 141 | 35 → 33 | 253 | 157 | 139 |

- [GuitarSet](README.md) supplied microphone recordings from six players on 30 lead sheets. Tonic counts were 129 → 132 on 160 development recordings, 57 → 59 on 80 recordings from other sheets and 89 → 87 on the two other players. In total 7 recordings gained the correct tonic and 4 lost it. Errors a perfect fifth above the reference went from 23 to 20. Relative-key errors numbered 14 → 16 and parallel-key errors 19.
- We used the [same 822 Apple Loops](tonic-albums.md) with distinct PCM, major or minor tags, 4/4 meter, at least four beats and 40–240 BPM. We grouped by parent directory and case-folded stem after removing digits, whitespace, hyphens and underscores. We shuffled 688 sorted families with seed 2026 and assigned 229, 229 and 230 families to the three sets. Tonic counts were 148 → 154 on 275 development loops, 128 → 132 on 256 validation loops and 157 → 159 on the remaining 291. Thirteen loops gained the correct tonic and one lost it. There were 11 fewer abstentions and three more correct tonics on the 712 common decisions.
- We resampled whole lead sheets, players and loop families with replacement, keeping both versions together. The 95% intervals for the change in tonic accuracy in percentage points were −1.11 to +2.78, −1.11 to +2.50 and +0.60 to +2.48, respectively, over 10,000 draws with seed 42. These collections have been used before, and the improvement on the guitar recordings remains uncertain.
- No tonic changed among the 169 recordings and 373 loops scoring at least 0.5 confidence in both versions. Taking the highest 179 recording scores per version gave 169 → 170 correct tonics. Taking the highest 375 loop scores gave 248 → 251. The confidence score ranks estimates. It has no probability calibration.

### What changed

The [tonic vote](../src/tonality.rs) uses pitch classes heard together in a window. With four or more prominent pitches, it adds the same amount to a root's major and minor scores. The minimum score of 0.5, margin of 0.01, public chroma and `Tonality::from_chroma` are unchanged.

**Ordinary recordings.** A frequent bass note can belong to the accompaniment. For each pitch and its perfect fifth, take the geometric mean of their peak power shares and weight it by the fourth root of the window's total power. Let `F`, `B` and `R` be the normalized distributions of fifth pairs, bass notes and chord roots. Indices are semitone offsets above each candidate.

- Reduce indirect bass evidence when fifths concentrate on this candidate. With `w = clamp(1 − 2(F[0] − 1/12), 0, 1)`, clip `(F[0] − B[0] + w × (B[5] + B[7] − 2B[1])) / 2` to at most ±3/32. Multiply by `min(1, 16 × min(R[0], R[7]))` to require evidence for both tonic and dominant roots.
- Let `P` be the weighted sum of peak power shares and `M` the mass of fifth pairs before normalization. Multiply by `M / (M + 0.08P)`. Multiply peak coverage by the fraction of windows with fewer than five pitch classes above 1% power, using the same window weights. Fade in between 3/8 and 1/2 of that product.
- Between 20 and 26 seconds let `t` rise linearly from zero to one. The vote from fifths across the recording scales with `√t`. The closing vote keeps its linear fade with `t`. For the weighted fraction `D` of windows with at least five prominent pitch classes, multiply the ±3/32 bound above by `max(0.5, 1 − 4D(1 − t))`. This limits large votes from incidental fifths during the transition. The vote is zero through 20 seconds and uses its full bound from 26 seconds.

**Complete loops.** The seam has no special weight. Alongside the existing bass and triad evidence, accumulate geometric means of relative amplitudes for simultaneous minor thirds and fifths. Normalize by the total pair mass plus 20% of the weighted amplitude sum to get `Q`. Clip `(Q[0] − Q[5] + (Q[7] − Q[4]) / 2) / 2` to ±1/16. Fade this correction out as peak coverage rises from 25% to 50%.

**Choose the input mode carefully.** Treating the same 822 loops as ordinary recordings yielded 331 → 330 correct tonics and 305 → 304 exact keys. Use `--loop-key` for a known single cycle.

### Loops with no single reference mode

After fixing the loop estimator we selected additional Apple Loops tagged with `key type` of `both` and a readable tonic, using the same beat count, meter and tempo criteria. We scored the pitch class alone with `--tonic-only`. The 232 loops from 166 families comprise 125 bass, 90 guitar, 15 keyboard and two string loops. All PCM was distinct, including from the earlier 822. The last two rows overlap the first.

| Loops tagged for both modes | N | Unknown | Tonic | Both | Tonic on both | Tonic at −2 | Tonic at +2 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 232 | 30 → 27 | 129 → 131 | 202 | 129 | 133 | 131 → 132 |
| Under 8 s | 146 | 14 → 12 | 87 → 89 | 132 | 87 | 91 | 89 → 90 |
| Families outside the earlier set | 224 | 30 → 27 | 123 → 125 | 194 | 123 | 128 | 125 → 126 |

Both additional correct tonics came from abstentions on loops under eight seconds. Both are in the 158 families disjoint from the earlier 688. We checked three starts at the original rate and two at each shifted rate. Each version preserved chroma, key and confidence across starts. The tag may indicate how to use a sample. A short phrase can admit several keys.

### Edits and changes in playback rate

“Both pairs” requires an estimate before and after the edit in both versions. Compare against the original after undoing any shift. An unchanged error also agrees, so the table reports accuracy separately.

| Edit | N | Tonic | Exact | Unknown | Both pairs | Tonic agreement | Key agreement | Key matches / eligible |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Trim 1 s at each end | 360 | 256 → 263 | 237 → 244 | 23 | 312 | 300 → 302 | 298 → 300 | 311/326 |
| Six more trims | 2,160 | 1,563 → 1,593 | 1,449 → 1,479 | 130 → 132 | 1,910 | 1,834 → 1,847 | 1,824 → 1,837 | 1,868/1,961 → 1,886/1,976 |
| Recordings −2 | 360 | 278 → 282 | 259 → 263 | 21 → 17 | 323 | 316 → 315 | 315 → 314 | 321/329 → 322/333 |
| Recordings +2 | 360 | 271 → 275 | 254 → 257 | 25 → 24 | 324 | 323 → 324 | 323 → 324 | 329/331 → 331/333 |
| Nine more shifts | 3,240 | 2,457 → 2,492 | 2,297 → 2,328 | 198 → 193 | 2,898 | 2,853 | 2,847 | 2,908/2,971 → 2,916/2,979 |
| Loops −2 | 822 | 430 → 431 | 391 → 393 | 96 → 91 | 670 | 639 → 640 | 632 → 633 | 635/676 → 642/688 |
| Loops +2 | 822 | 425 → 435 | 394 → 403 | 106 → 99 | 693 | 681 | 678 | 684/701 → 692/710 |

We also count pairs where both answers are correct. See `both_correct` in the output of `key_edits.py` for both all pairs and the common subset.

| Edits | Pairs | Both tonics correct | Both keys correct | Common pairs | Exact agreement on common pairs | Both keys correct on common pairs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Seven trims | 2,520 | 1,793 → 1,833 | 1,670 → 1,709 | 2,222 | 2,122 → 2,137 | 1,660 → 1,678 |
| Eleven shifts | 3,960 | 2,958 → 2,994 | 2,767 → 2,798 | 3,545 | 3,485 | 2,753 → 2,764 |

- The six additional trims removed `(0.5, 0.5)`, `(1, 0)`, `(0, 1)`, `(2, 2)`, `(0, 2)` and `(2, 0)` seconds from the start and end. Across these edits 53 tonics improved and 23 regressed. Correct counts declined for `(2, 0)`.
- Multiply the playback rate by `2^(semitones/12)`, round to an integer and shift the reference by the same interval. This changes duration and tempo. We tested all 12 tonics over −5 to +6 semitones on the same 360 recordings. These edits are repeated measures. Correct tonic counts rose on all 11 shifts. Key agreement on common pairs declined at -5, -4, -2, -1 semitones.
- We tried eight starts per loop under eight seconds and three otherwise. All 3,799 nontrivial rotations preserved chroma, key and confidence exactly. After decoding 16-bit PCM to floating point, halving the amplitude and moving the seam also preserved all 822 key decisions. The same rotation and gain checks preserved the decisions on 822 loops per shift at ±2 semitones.
- GuitarSet phrases analyzed as loops kept the same tonic counts. Four bars gave 525/1,320, four bars starting two bars later gave 366/960, and eight bars gave 320/600. We used each recording's global annotation as a proxy for the phrase.

We compared alternatives on 240 development and validation performances and repeatedly checked the other 120. With indirect bass evidence at full weight, exact agreement on common pairs fell by seven across the 11 shifts relative to the baseline. The final version held the baseline count. On the original recordings by the two other players the tonic count went from 88 with full indirect evidence to 87. These comparisons informed the decisions, so generalization to new players needs independent testing. The reported chroma stayed identical across all 6,840 original and edited guitar inputs.

### Neighboring starts and disjoint sections

We compared 30-second excerpts at 10%, 25%, 45% and 48% of each of 907 tracks against the same length starting one second later. Of 3,628 pairs, 2,988 were eligible for both versions. 3 gained exact agreement and 1 lost it. Tonic agreement was 2,854 → 2,856. All 1,288 pairs with confidence of at least 0.5 in both versions agreed.

| Tracks | Length and starts | Key matches / eligible | Common pairs | Exact agreement | Tonic agreement | Key matches / eligible ≥ 0.5 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 907 | 30 s · 4 starts | 2,857/3,009 → 2,861/3,012 | 2,988 | 2,840 → 2,842 | 2,854 → 2,856 | 1,310/1,310 → 1,326/1,326 |
| 733 | 30 s · 10%, 45% | 1,173/1,220 → 1,175/1,223 | 1,215 | 1,168 → 1,169 | 1,172 → 1,173 | 558/558 → 565/565 |
| 733 | 30 s · 25%, 48% | 1,141/1,213 → 1,140/1,210 | 1,200 | 1,132 | 1,138 | 519/519 → 526/526 |
| 82 | 30 s · 10%, 45% | 135/139 → 134/139 | 138 | 134 | 135 | 58/58 |
| 82 | 30 s · 25%, 48% | 127/137 | 137 | 127 | 127 | 47/47 |
| 82 | 45 s · 5%, 20% | 130/137 | 137 | 130 | 131 | 47/47 → 50/50 |
| 92 | 30 s · 10%, 45% | 140/150 → 142/151 | 149 | 139 → 140 | 140 → 141 | 58/58 → 61/61 |
| 92 | 30 s · 25%, 48% | 141/150 → 143/152 | 149 | 140 | 142 | 70/70 → 69/69 |
| 92 | 45 s · 5%, 20% | 136/141 → 137/141 | 140 | 136 | 137 | 54/54 → 55/55 |
| 526 | 30 s · `--check-key` | 248/410 → 251/414 | 410 | 248 → 250 | 263 → 265 | 93/109 |
| 174 | 20 s · `--check-key` | 58/120 | 120 | 58 | 65 | 13/17 |

- The first 733 recordings include 235 earlier tracks at least 60 seconds long, 352 catalog tracks, 128 same-artist controls and 18 composer controls. With the additional 82 and 92 queries, all 907 have distinct PCM. Several measurements on a track share the same audio.
- On the 235 earlier tracks we tested eight conditions at 6, 10, 12, 14, 16, 18 and 20 seconds, with two sets of start positions at 20 seconds. All 7,520 excerpts retained their key and confidence. Of 3,067 eligible pairs, 2,736 agreed across the shift, including 959/960 at confidence ≥ 0.5. The 1,440 six-second guitar excerpts also gave unchanged estimates, with 455/596 eligible pairs agreeing across a one-second shift.
- `--check-key` compares two disjoint estimates built from four slices each. Across 526 tracks with 30 seconds per estimate, 248 → 250 of the 410 common pairs agreed. These tracks lack reference key labels. Modulations or different arrangements within a song can reduce agreement.

### Inside the 20–26 second transition

We also tested the 235 earlier tracks and the 174 additional tracks at three lengths within the transition. For each of the 409 tracks we compared starts at 20% and 55% with starts one second later. The last two columns require all four estimates across the two versions to reach the indicated confidence.

| Length | Exact matches / eligible | Common pairs | Exact agreement | Tonic agreement | Exact on common pairs ≥ 0.1 | Exact on common pairs ≥ 0.5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 21 s | 622/676 → 618/675 | 670 | 616 | 623 | 547 / 564 | 207 / 207 |
| 23 s | 636/682 → 635/679 | 677 | 633 | 638 | 555 / 568 | 225 / 225 |
| 25 s | 637/680 → 637/681 | 673 | 632 → 631 | 635 → 634 | 560 / 574 | 242 / 242 |
| All 3 | 1,895/2,038 → 1,890/2,035 | 2,020 | 1,881 → 1,880 | 1,896 → 1,895 | 1,662 / 1,706 | 674 / 674 |

Across 2,020 common pairs, one lost exact agreement. This occurred at 25 seconds on the 174 additional tracks. Counts were unchanged at confidence ≥ 0.1. Fifteen pairs became eligible and 18 became unavailable. The confidence cutoffs here apply only to reporting.

With a fixed cap, intermediate revision `a7371e7` lost six agreements relative to the baseline on 2,019 common pairs. We examined disagreements on the 235 earlier tracks and adjusted the cap for crowded windows. Restricting all three versions to the same 2,010 eligible pairs gives 1,873 exact agreements at baseline, 1,871 at the intermediate revision and 1,872 in the final version. The change in eligibility accounts for part of the difference in losses. Relative to the intermediate version, keys for all 360 originals stayed the same. The seven trims lost two correct tonics in total and the 11 shifts lost one.

## Finding tracks by other artists

### Timbre and ranking

[Texture analysis](../src/texture.rs) measures the relative amplitude in each of 24 bands. For adjacent non-silent windows, it computes the root mean square of the difference in relative amplitude. Each band is divided by its mean relative amplitude plus 0.0025. This distinguishes intermittent energy from a sustained band even if the means match. It is insensitive to overall gain and needs constant storage as the track grows.

In [pairwise comparison](../src/similarity.rs), let `d` be the root mean square difference across the 24 bands and `T` the prior long-track timbre score. Clip `1 / (1 + 4d) − T` to ±1/16, multiply by 3/8 and add to `T`. The maximum change is ±3/128. Both recordings must have MFCCs, coefficient correlations and the new descriptor. The existing weight ramps up over 32–64 seconds of the shorter recording and a short-to-long duration ratio of 1/16–1/8.

- `balanced` and `sound` use their previous weights with this correction. `discovery` weights timbre, tempo, rhythm and structure at 60, 5, 15 and 20. Key and absolute level have zero weight.
- `--neighbors` examines the best 48 tracks after filtering the pool, for instance by album. For each candidate it compares the four closest tracks to the query and to the candidate, excluding the candidate from both lists. Add one to the original rank, divide by three for each shared track and sort in ascending order. Even the first result can change. In the tables, `+ --neighbors` uses `discovery`.

### Recordings, relevance and data splits

We decoded local FLAC files to stereo 44.1 kHz 16-bit WAV and checked the frame count and source PCM checksum. Durations were 75–480 seconds. Only audio enters feature extraction and ranking. The repository omits recordings, their tags, per-track features, filenames and individual rankings.

- Each track had one artist, album and title field. We applied Unicode NFKC, case folding and character filtering, and removed version suffixes and album disc numbers. We excluded explicitly marked karaoke, remix and similar variants and avoided overlaps between identifiable collaborators. Artist aliases and group members can still overlap.
- The 526 tracks had distinct normalized artists, titles and PCM, across 209 albums, 21 genre labels and about 37.4 hours. We exclude the query album. Relevance means matching the single normalized genre tag. Related genres can carry different tags, and two tracks with the same tag can sound quite different. This test does not measure listener preference.
- We compared alternatives on sets of 72 and 48 artists, checked 96 artists and 48 from other genres, then two more sets of 28 and 60. A stronger timbre correction lowered top-1 hits from 9 to 5 and top-5 hits from 24 to 22 for the last 88 queries against the full development pool. Bounding the correction kept 9 and 24 hits. We therefore count **all 352 tracks as development data**.
- We fixed a catalog of those 352 tracks on 194 albums. The next group had 82 other artists and the second group a further 92, each covering 15 genres and 39 albums. We fixed the correction and `discovery` weights before scoring the first group. After seeing direct rankings on that group, we explored shared neighbors on the 352 tracks and fixed the shortlist, peer count and factor at 48, 4 and 3 before scoring this option on either group. The second group is a later check on this design.
- Together the two groups represent 18 genres and 61 albums. For 148 queries the catalog has another track on the same album, which we remove for that query. We also report the 26 queries from albums outside the catalog. One track per artist rules out matches to another song by the same artist.

### Retrieval results

Cells show **top-1 hits / queries with a hit in the top five**. Fixed-catalog runs exclude the entire query set from candidates. The last four rows allow other query artists into the pool. The last row splits the 526 recordings by album and searches only the opposite side. Rows overlap.

| Pool and queries | N | Pool | Targets | Old default | Default | Old sound | Sound | Discovery | + `--neighbors` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Development catalog | 352 | 346–351 | 2–27 | 30 / 105 | 30 / 106 | 29 / 100 | 32 / 103 | 35 / 105 | 38 / 114 |
| Fixed, first group | 82 | 346–352 | 3–28 | 8 / 31 | 8 / 31 | 8 / 27 | 8 / 28 | 9 / 26 | 8 / 29 |
| Fixed, second group | 92 | 348–352 | 4–28 | 6 / 21 | 6 / 23 | 6 / 34 | 6 / 31 | 4 / 31 | 10 / 31 |
| Fixed, both groups | 174 | 346–352 | 3–28 | 14 / 52 | 14 / 54 | 14 / 61 | 14 / 59 | 13 / 57 | 18 / 60 |
| Fixed, albums outside first 120 tracks | 98 | 346–352 | 3–28 | 9 / 33 | 9 / 35 | 10 / 33 | 10 / 33 | 12 / 38 | 14 / 38 |
| Fixed, unseen albums | 26 | 352 | 6–28 | 3 / 11 | 3 / 12 | 2 / 9 | 2 / 8 | 5 / 15 | 5 / 12 |
| Entirely separate albums | 174 | 224 | 3–26 | 13 / 56 | 13 / 58 | 18 / 56 | 18 / 56 | 16 / 66 | 21 / 61 |
| Include first group | 82 | 424–433 | 3–33 | 9 / 26 | 9 / 25 | 8 / 25 | 8 / 26 | 7 / 27 | 7 / 34 |
| Include second group | 92 | 437–443 | 5–39 | 8 / 22 | 8 / 24 | 7 / 31 | 7 / 30 | 3 / 33 | 10 / 29 |
| Include both groups | 174 | 515–525 | 3–45 | 17 / 50 | 17 / 51 | 14 / 58 | 14 / 59 | 13 / 55 | 20 / 58 |
| Opposite side of all 526 | 174 | 258–268 | 3–26 | 19 / 59 | 18 / 59 | 13 / 50 | 14 / 54 | 14 / 60 | 25 / 61 |

On the 174 fixed-catalog queries the default gained two top-5 hits and lost none. `sound` gained one and lost three. Compared with the old default, `discovery` with `--neighbors` gained ten top-1 hits and lost six. It gained 26 top-5 hits and lost 18. It had two fewer top-5 hits in the first group and ten more in the second.

**Fully separate query and catalog albums.** Removing every recording on the 61 query albums left 224 candidates from 148 albums for the same 174 queries. `discovery` with `--neighbors` led at rank one with 21 hits. Direct `discovery` led in the top five with 66. MAP was 0.1042 for the old default, 0.1117 with the shared-neighbor option and 0.1085 for direct `discovery`. Compare settings within a pool because catalog size affects hit counts.

**174 queries against the fixed catalog.** P@5 is the fraction of the top five that are relevant. nDCG@5 gives more weight to high ranks and normalizes by the ideal order. MAP averages precision at every relevant rank over the number of relevant candidates and then over queries. Unscored candidates remain in the denominators. Genre and album averages weight each query group equally.

| Setting | Top 1 | Hit@5 | P@5 | nDCG@5 | MAP | Macro genre MAP | Macro album MAP |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Random expectation | 9.4 | 41.7 | 0.0539 | 0.0540 | 0.0687 | 0.0603 | 0.0718 |
| Old `balanced` | 14 | 52 | 0.0782 | 0.0757 | 0.0929 | 0.0962 | 0.0885 |
| `balanced` | 14 | 54 | 0.0816 | 0.0777 | 0.0932 | 0.0968 | 0.0889 |
| Old `sound` | 14 | 61 | 0.0851 | 0.0868 | 0.0907 | 0.0897 | 0.0882 |
| `sound` | 14 | 59 | 0.0839 | 0.0860 | 0.0919 | 0.0911 | 0.0886 |
| Old `style` | 9 | 47 | 0.0678 | 0.0639 | 0.0835 | 0.0798 | 0.0832 |
| `style` | 9 | 48 | 0.0701 | 0.0655 | 0.0836 | 0.0799 | 0.0832 |
| `discovery` | 13 | 57 | 0.0828 | 0.0810 | 0.0948 | 0.0944 | 0.0901 |
| `discovery + --neighbors` | 18 | 60 | 0.0862 | 0.0899 | 0.0964 | 0.0985 | 0.0913 |

We resampled query genres 10,000 times with replacement, pairing results for each query and holding the catalog fixed. Differences are in percentage points, including for MAP, with 95% intervals in brackets. The last column gives the range when leaving out one genre at a time. We used seed 42. These intervals do not cover variation across catalogs or dependence between tracks on a compilation.

| Contrast | Top 1 | Hit@5 | MAP | MAP after omitting any one genre |
| --- | ---: | ---: | ---: | ---: |
| Default vs old | +0.00 [+0.00, +0.00] | +1.15 [+0.00, +3.42] | +0.03 [-0.01, +0.09] | +0.01, +0.03 |
| Sound vs old | +0.00 [+0.00, +0.00] | -1.15 [-3.72, +1.43] | +0.12 [-0.01, +0.39] | +0.02, +0.14 |
| Discovery vs old default | -0.57 [-5.29, +4.85] | +2.87 [-4.00, +9.72] | +0.19 [-0.61, +0.99] | -0.09, +0.38 |
| Neighbors vs old default | +2.30 [-2.53, +7.91] | +4.60 [-5.00, +13.33] | +0.35 [-0.47, +1.18] | +0.11, +0.63 |
| Neighbors vs direct discovery | +2.87 [-1.69, +8.00] | +1.72 [-5.02, +9.09] | +0.16 [-0.35, +0.75] | +0.01, +0.27 |

For a single suggestion, `discovery` with `--neighbors` is a useful option here. For a top-five list, the old `sound` reached 61 hits on the 352-track catalog and direct `discovery` reached 66 on the 224-track catalog. Every reported 95% interval on the fixed catalog of 352 includes zero. With results sensitive to the catalog and the mix of genres, we retained the default profile and made reranking optional.

### Additional queries concentrated on one album

With the settings fixed, we looked for recordings with relevant tracks on other albums on both sides of the catalog. We excluded artist credits, identifiable collaborators, titles and PCM used in the earlier 526 tracks and controls. We shuffled the remaining 227 tracks with seed 542 and skipped conflicts with earlier picks. This gave 214 artists, 23 albums, seven genres and about 14.9 hours of additional decoded and checked audio. The main and additional sets together cover 740 artists, 209 albums, 21 genres and about 52.4 hours.

One album accounts for 127 queries and one genre for 139. We report this set separately from the 174, using the same 352-track catalog and excluding each query album. Cells show top-1 hits / queries with a top-five hit.

| Query set | N | Random expectation | Old default | Default | Old sound | Sound | Discovery | + `--neighbors` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 214 | 13.2 / 58.4 | 9 / 66 | 9 / 65 | 13 / 82 | 14 / 83 | 22 / 72 | 16 / 75 |
| Largest album | 127 | 6.9 / 31.2 | 5 / 34 | 5 / 34 | 6 / 45 | 6 / 45 | 10 / 40 | 9 / 39 |
| Remaining albums | 87 | 6.3 / 27.2 | 4 / 32 | 4 / 31 | 7 / 37 | 8 / 38 | 12 / 32 | 7 / 36 |

- Across all 214 queries, `discovery` alone had the most first hits (22). `sound` had the most top-five hits (83). Both default versions fell below the random expectation at rank one. The new default lost one top-five hit. Default MAP moved from 0.0818 to 0.0815. `discovery` scored 0.0896 alone and 0.0890 with reranking.
- Giving each of the 23 albums equal weight, first-hit rates were 2.1% for both defaults, 12.9% for `discovery` and 7.5% with reranking. Even without the largest album, `discovery` raised first hits from 4 under the old default to 12, with the same top-five count. Two of the seven genres contain only one query each. Changes in the mix of genres could shift these results considerably.
- Excluding all 23 query albums from the catalog left 309 candidates on 174 albums. Across the same 214 queries, top-1 / top-five counts were 5 / 49 for both defaults, 10 / 75 for the old `sound`, 11 / 74 for `sound`, 14 / 60 for `discovery` and 14 / 67 with reranking. We did not retune the search settings on these results.

### Varying the catalog split

Within each of the six development sets, we kept albums together and divided each genre evenly between A and B. We searched only the opposite side, in both directions. [The split counter](album_splits.py) counts assignments by how many relevant and irrelevant tracks rank higher, giving expectations over every valid split. Exchanging A and B counts as the same split. This calculation excludes `--neighbors` because it depends on the candidate pool.

| Development subset | Splits | Pool | Default top 1 | Default Hit@5 | Sound top 1 | Sound Hit@5 | Discovery top 1 | Discovery Hit@5 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 72 | 204,800 | 36 | 16.8% → 16.7% | 43.3% → 43.1% | 15.6% → 15.6% | 40.5% → 40.2% | 13.2% | 43.4% |
| 48 | 55,296 | 24 | 5.9% → 6.4% | 34.9% → 35.1% | 8.6% → 8.3% | 41.1% → 41.3% | 10.4% | 35.9% |
| 96 | 52,428,800 | 48 | 11.3% → 11.9% | 43.0% → 43.2% | 9.9% → 10.5% | 40.9% → 41.9% | 13.6% | 42.6% |
| 48 | 102,400 | 24 | 25.3% → 26.1% | 64.9% → 64.9% | 19.6% → 20.8% | 62.8% → 63.3% | 27.6% | 64.7% |
| 28 | 15,552 | 14 | 7.4% → 7.9% | 57.0% → 57.3% | 11.0% → 9.1% | 61.0% → 61.6% | 8.3% | 47.8% |
| 60 | 409,600 | 30 | 14.7% → 15.3% | 54.2% → 55.9% | 14.7% → 15.5% | 59.1% → 63.9% | 13.5% | 50.2% |

### Additional checks

- **A different artist performing the same work.** Ten pairs with matching title and composer but different artists and albums spanned 11 artists, four albums and two composer credits. In each direction we added 141 distractors for a total of 151 candidates. Top-1 held at 10/10 in both directions with `balanced`, and at 9/10 and 7/10 with `sound`. Reverse top-5 with `sound` went from 9 to 10. This is too small to characterize cover retrieval generally.
- **A different song by the same composer.** Nine pairs by different artists gave 18 queries with 16–17 candidates. Top-1 and top-5 held at 0 and 6 with `balanced`, and at 2 and 9 with `sound`.
- **Same artist, other albums.** A control set of 128 tracks from 64 artists and 82 albums gave 119–127 candidates per query. Top-1 and top-5 held at 12 and 26 with `balanced`. With `sound` top-1 stayed at 13 and top-5 rose from 37 to 38.
- **The earlier 64 recording pairs.** We searched 190 candidates in both directions. Default top-1 held at 50 and 48, with forward top-5 unchanged at 53 and reverse top-5 up from 51 to 52.
- **GuitarSet style across players and pieces.** In 3,600 trials with matching roles, default top-1 went from 875 to 876 and top-5 from 2,408 to 2,403. Switching between accompaniment and solo gave 792 → 793 and 2,344 → 2,334. With `sound` and matching roles, top-5 fell from 2,294 to 2,279.

## Reproduction

For loop tests use the [current procedure](open-loops.md#reproduce-the-comparison).

Use Rust 1.87 or newer and the Python 3.12+ standard library. We tested with Rust 1.98.1 and Python 3.14.7. Run from the repository root and adjust the path to the [GuitarSet recordings and annotations](README.md).

```sh
baseline=$(mktemp -d)
git archive 2d94cfa | tar -x -C "$baseline"
cargo build --manifest-path "$baseline/Cargo.toml" --target-dir "$baseline/target" --release --frozen --bins --examples
cargo build --release --frozen --bins --examples
python3 -B -m unittest discover -s evaluation
old="$baseline/target/release"
previous="$old/examples/evaluate"
current=target/release/examples/evaluate
guitar=/path/to/GuitarSet
python3 -B evaluation/key_edits.py "$guitar" --chromatic --baseline "$previous"
python3 -B evaluation/phase.py guitarset "$guitar" --seconds 6 --baseline "$previous"
python3 -B evaluation/different.py guitarset "$guitar" --splits --baseline "$previous"
python3 -B evaluation/different.py guitarset "$guitar" --cross-role --baseline "$previous"
check_cycle() {
  python3 -B evaluation/phase.py "$@" --loop-cli target/release/sonorill --baseline-loop-cli "$old/sonorill"
}
check_cycle bars "$guitar" --divisions 2
check_cycle bars "$guitar" --divisions 2 --bar-offset 2
check_cycle bars "$guitar" --divisions 2 --bars-per-loop 8
```

For your own collection use UTF-8 TSV files with headers. Relative WAV paths resolve from the manifest directory.

- `tonics.tsv` takes `tonic` and `wav` with pitch classes such as `C#`. `keys.tsv` and `long-keys.tsv` take `key` and `wav`. One possible key is `C# minor`. Trimming requires recordings longer than four seconds.
- `artists.tsv` takes `work`, `label`, `gallery`, `album`, `artist` and `wav` in that order. Use unique work and artist IDs and place each album on one side, `a` or `b`. Each query needs at least five candidates including both relevant and irrelevant ones. Put one query artist ID per line in `queries.txt`. The `--fixed-catalog` option adds a `catalog` result excluding that entire list from candidates. For fully disjoint albums, first remove catalog rows on any query album from the TSV.
- `balanced.tsv` has the same columns, with one label per album and equal counts per label on each side. `pairs.tsv` takes `group`, `query` and `candidate`. Leave the first two fields empty for distractor-only rows.

```sh
check_cycle loops tonics.tsv --tonic-only --include-long --divisions 3
check_cycle loops tonics.tsv --tonic-only --include-long --divisions 2 --semitones -2
check_cycle loops tonics.tsv --tonic-only --include-long --divisions 2 --semitones 2
check_cycle loops keys.tsv --divisions 8
check_cycle loops keys.tsv --include-long --divisions 3
check_cycle loops keys.tsv --include-long --divisions 2 --semitones -2
check_cycle loops keys.tsv --include-long --divisions 2 --semitones 2
python3 -B evaluation/key_edits.py --local long-keys.tsv --baseline "$previous"
python3 -B evaluation/stability.py ./wav --seconds 30 --starts 10 45 --baseline "$previous"
python3 -B evaluation/stability.py ./wav --seconds 30 --starts 25 48 --baseline "$previous"
python3 -B evaluation/stability.py ./wav --seconds 45 --starts 5 20 --baseline "$previous"
for seconds in 21 23 25; do
  python3 -B evaluation/stability.py ./transition --seconds "$seconds" --starts 20 55 --baseline "$previous"
done
target/release/sonorill --check-key 30 song.wav
python3 -B evaluation/artist_search.py artists.tsv --baseline "$previous" --executable "$current" \
  --bootstrap 10000 --neighbors --query-artists queries.txt --fixed-catalog
python3 -B evaluation/artist_search.py balanced.tsv --baseline "$previous" --executable "$current" \
  --bootstrap 10000 --balanced-splits
python3 -B evaluation/versions.py pairs.tsv --both --baseline "$previous"
```

[The evaluator](artist_search.py) sends only WAV audio to Rust and counts shared tracks using `discovery` ranks after restricting the pool. For 1,966 real query and pool combinations, direct and reranked orders both matched Rust. Rerunning from all 526 recordings and from the 398 with disjoint query and catalog albums reproduced every `catalog` value computed from the earlier rankings. Because the local recordings and metadata are private, other collections will yield different numbers.
