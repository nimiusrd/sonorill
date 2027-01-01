# Issue #8 · triad

[Plan](margin-plan.md) · [事前計画](margin-plan.ja.md) · [Training / 調整結果](margin-training.md)

| Reference · 参照 | Value |
| --- | --- |
| Baseline · 基準 | `d88ecb1c8ddf4e4235d9983ef952204f30d45129` |
| Plan · 比較前 | `20e4174b676a73f96713cfc2e86b1e81cdf3caaf` |
| Selected · 選定 | `triad` |
| src/tonality.rs SHA-256 (LF) | `04da77b04a651ab16151dedc725ddb3b38fb12986f7cb0352e2178173c8e131e` |

## 選定理由

新規の偶数番18系列13,344件だけを用いた。各版と基準版は同じ PCM で公開クロマの全ビットが一致した。観測・対照・候補の実行間でも基準版のキーと確信度は全件一致した。候補を5並列と3並列で再測定し、全件のキー・確信度、採否と選定結果が一致した。

1. 長3度1回＋短6度の正解は、基準の70/1,536件から triad と color がともに138件になった。refund は70件のままで不合格。次の指標である同主調の完全一致は triad が4,271件、color が4,214件。基準3,789件に対して triad の増加が大きかった。
2. triad の長調の改善312件は相関直後から短調が優勢だった群127件、平行調票から15件、短7度票から170件。短調も170件改善した。判定済みの正解の喪失、主音・未判定の変化は全課題で0件。混在・第5倍音のみの対照で新たな長短反転は0件。長3度1回＋短6度に短7度まで重ねた場合は0→0/768件で、改善は短7度のない側に限られた。
3. 3度以外のプロファイルを共通にする対照は平行調の正解を260→236/384件に減らした。平行調票の除去で184件まで落ち、短7度票の除去で同主調の短調が551件減った。#7 の6度減衰を外すと134件が正解から誤りに移った。いずれも採用しない。

ループの首位が判定条件を満たし、従来の最終補正が反転を決めなかった場合だけ、反対モードの同時発音を元の点差と比較する。上限は既存の MODE_LIMIT。従来の6度票と加算しない。この1案を固定してから独立検証と回帰に進む。再調整・差し替えは行わない。

## Selection rationale

Only the 13,344 new cases in 18 even-indexed families were used. Every build matched baseline public chroma bits on shared PCM. The observer, control and candidate runs agreed on every baseline key and confidence bit. Three and five workers produced the same candidate keys, confidence bits, gates and selection.

1. Both triad and color improved single major thirds with a flat sixth from 70 to 138 of 1,536. Refund remained at 70 and failed. The next criterion, parallel exact matches, favored triad at 4,271 over color at 4,214, up from 3,789.
2. Of the 312 major rescues by triad, minor first led after correlation in 127, relative support in 15 and the flat seventh in 170. Minor gained 170. Across all tasks there were no lost correct labels, changed tonics or changed abstentions. Neither mixed thirds nor the bass-harmonic controls without independent thirds acquired any mode flips. Adding a flat seventh to the primary slice still gave 0→0/768. All primary gains were on the side without it.
3. Sharing non-third profile weights reduced relative matches from 260 to 236 of 384. Removing relative support left 184. Removing flat-seventh support lost 551 parallel minor matches. Removing the #7 discount turned 134 correct decisions into errors. None was eligible.

Only when a loop clears the original decision gates and the existing final vote does not flip it, compare concurrent evidence for the rival mode against the original gap. Cap at the existing MODE_LIMIT. Never add the sixth vote. Freeze this one alternative before replication and regression. No retuning or substitution.
