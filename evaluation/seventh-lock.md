# Issue #10 · span

[Plan](seventh-plan.md) · [事前計画](seventh-plan.ja.md) · [All eleven comparisons / 全11案](seventh-training.md) · [Source digests / ソースのハッシュ](seventh_lock.py)

| Reference · 参照 | Value |
| --- | --- |
| Baseline · 基準 | `a60133ad1b199fcfc1546586e7c01adeeac48fda` |
| Before comparison · 比較前 | `4be060417f71fa764565925c616daeb5b584f694` |
| Selected for replication · 独立検証対象 | `span` |
| Training output SHA-256 | `edd34448bb6dfb039b3b5b23c530c7c9c030248736d0dec45a178ba704e01755` |

## 選定理由

新規の偶数番18系列48,000件を5並列で測定した。全12ビルドに同じ PCM を渡し、公開クロマが一致した。短7度を変えた15,360組で該当拍点以外の波形の一致を検査した。各入力の判定を並べ直して出力のハッシュを再計算し、独立の集計でも同じ1案だけが合格した。

- **span** は主課題40→94/3,072件（8系列中6系列で改善）、同主調の長調6,466→7,192/23,040件（8系列全てで改善）。対応する短7度なしは225/1,536件、同主調の短調は11,347/23,040件、平行調は320/384件のまま。全体で判定済みの誤り727件が正解に戻り、正解の喪失、主音・判定可否の変化、混在・独立3度なしの反転は0件。
- プロファイル単独の sixths は主課題40件のまま。shared は45件で改善の系列数が不足した。同時発音の peak は58件で系列数が不足し、第5倍音だけの対照でも1件反転した。
- 一番多く主課題に正解した shared_either は713件だったが、独立3度がない第5倍音対照5件で短調から長調に変わった。これらは主音のみのラベルなので、新しい誤りとは断定できない。それでも事前の保護条件に反する。A＋B の6案は全てこの対照で1〜5件変化した。

プロファイルと従来の票を維持し、隣接窓で長3度が優勢な場合に短7度の影響を一部または全部取り除く案を固定する。独立検証と旧系列の回帰で採否を決める。再調整・次点への変更は行わない。

## Selection

Five workers compared 12 builds on identical PCM from 48,000 new cases in the 18 even families. Public chroma matched. In 15,360 triplets the samples outside the seventh pulse matched. Reconstructing the ordered output verified the digest. An independent recount found the same sole passing build.

- **span** improved the primary slice from 40 to 94/3,072 across six of eight families, and parallel major from 6,466 to 7,192/23,040 across all eight. Matched controls without the seventh stayed at 225/1,536, parallel minor at 11,347/23,040 and relative keys at 320/384. Overall 727 decided errors became correct. No correct decisions were lost, tonics and availability were unchanged, and mixed or missing thirds saw no flips.
- With profiles alone, sixths stayed at 40 primary matches and shared reached 45 with too few families improving. Simultaneous peak reached 58, also with too few families, and reversed one fifth-harmonic-only control.
- The highest primary count, 713 with shared_either, came with five minor-to-major changes in fifth-harmonic controls without an independent third. These tonic-only labels cannot establish new mode errors. The changes still violate the predeclared safeguard. All six A+B variants changed one to five such cases.

Keep the profiles and previous decisions. Freeze the alternative that attenuates the seventh when a major third prevails over adjacent windows. Replication and regression will determine adoption. No retuning or second choice.
