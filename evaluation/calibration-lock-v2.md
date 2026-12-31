# v2 候補の固定 / Frozen v2 proposal

[事前計画](calibration-plan-v2.ja.md) · [Preregistration](calibration-plan-v2.md) · [係数 / Parameters](calibration/locked_v2.rs)

| 項目 / Item | 値 / Value |
| --- | --- |
| 基準 / Base | `8bd46a9db8f19a1bf9a2302aca325ded793440d8` |
| 計画 / Plan | `100408390f12d955b350a49a113c8b4f13802f65` |
| 試行番号 / Winning index | 499867 |
| Q | 11272855, 11371524, 11537035 |
| S | 45454269 |
| SHA-256 (LF) | `26a7bc46605497e446777fca516dde0d86a7e43026175ebcdade937bd4536ae4` |

5 並列と 3 並列で係数ファイルと以下のログがバイト単位で一致した。検証前の固定であり、採用判断は含まない。`first_by_gate` は検査順の初回棄却数で、同じ候補を 2 回数えない。

The five- and three-worker runs produced identical source and log bytes. This lock precedes validation and makes no adoption decision. `first_by_gate` lists first failures in execution order, counting each rejection once.

```text
Preparing 2592 training cases and 151 theory checks
Checking 1048576 seeded draws
first_by_gate=[769374, 147285, 103306, 1528, 681, 2, 3390, 723, 2996, 18, 2012, 0, 8907, 215, 162, 0, 8, 0, 81, 2, 0, 0, 28, 0, 75, 24, 0, 0, 0, 0, 387, 0, 0, 0, 0, 0, 35, 0, 14, 0, 7, 1447, 0, 29, 0, 2, 0, 0, 20, 0, 1, 0, 0, 45, 1, 42, 0, 0, 2, 1, 3, 0, 0, 64, 2, 3, 0, 0, 0, 1, 1, 0, 106, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 17, 0, 0, 0, 0, 39, 0, 1, 0, 0, 0, 0, 17, 0, 0, 0, 0, 0, 0, 0, 178, 0, 1, 0, 0, 1, 0, 0, 0, 200, 0, 0, 15, 0, 2, 12, 0, 0, 0, 0, 291, 0, 0, 0, 79, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 0, 94, 0, 0, 0, 0, 0, 0, 0, 0, 0, 115, 0, 0, 0, 27, 0, 0, 0, 823]
serial_draws=1048576 fronts=60 triad_pass=279202 first_rejections={"bounds": 0, "chords": 0, "clear-third": 0, "conflict": 0, "dominant": 0, "dominant-v1": 147285, "ending": 0, "extended": 2729, "line": 964, "mixed": 0, "mixed-v1": 103306, "pairs": 387, "pcm-ambiguous": 823, "pcm-extended": 148, "pcm-line": 422, "pcm-parallel": 0, "pcm-relative": 5, "pcm-scale": 2334, "pcm-sixth": 16, "relative": 1546, "scale": 3158, "seventh": 2, "sixth": 12453, "triad": 769374} eligible=3624
seed=0x534f4e4f52494c4c eligible=3624 trial=499867 score=45454269 folds=[11272855, 11371524, 11537035]
winner_parity=2592
sha256=26a7bc46605497e446777fca516dde0d86a7e43026175ebcdade937bd4536ae4
```
