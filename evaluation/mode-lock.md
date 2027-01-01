# Issue #6 · final vote only / 最終補正だけを固定

[Plan](mode-plan.md) · [事前計画](mode-plan.ja.md) · [Measured contrasts / 調整表](mode-training.md)

- v2 · `9f02c31a9a452124cebed64a5ad3c74860aab78a`
- Plan / 計画 · `6ba37266b8039db195d3abbac169ba362f2a2312`
- Selected / 選定 · `final`
- `src/tonality.rs` SHA-256 (LF) · `d0a7aa5726510fc6b861008c85880b7729c28112fdb8100fedc8e126b41c9165`
- `src/tonality/triads.rs` SHA-256 (LF) · `5304d97af4ed52661bccb949cd0007f8c9ba1caec2f5a03d76e5c09ce6049fe1`

## 選定理由

新規の偶数番14系列だけで、同じ PCM を渡した各ビルドの公開クロマを全ビット照合しました。対照・候補・観測で v2 のキーと確信度も全14,496件一致しました。候補3案を5並列と3並列で比較し、キー・確信度と採否がすべて一致しました。長調で誤反転した41件では、平均の補正前点差が 0.02204、6度の寄与が −0.06629 でした。逆方向の238件では 0.06020 と +0.09243 です。同主調で最終補正が救った長調35件もあり、そこでは導音の寄与が平均 +0.07293 でした。

- 6度だけを外すと同主調の完全一致が 5,260→5,517 になりました。ただし6度を全廃する対照は選定対象外です。平行調票を外すと平行調の完全一致が 281→182、プロファイルの3度以外を共通化しても 281→260 です。短7度を外すと同主調の長調が352件増え、短調が424件減りました。
- 同じ `THIRD_FLOOR` を半分にした場合、短7度側では同主調の主音正解が142件減り、最終段側では正解から誤りへ12件移りました。全係数を保ちます。
- `early` と `both` は同主調の主音正解が93件減り、未判定が39件増えました。事前の限度を超えます。唯一合格の `final` は長調を全6系列で改善し、同主調で正解→誤り0件、誤り→正解212件、未判定との出入り0件でした。長調の改善40件中36件は誤反転を防いだもの、4件は他の票が残って最終段で正解に戻ったものです。
- 候補はループの最終段で、同時に鳴った三和音と矛盾する6度の寄与だけを弱めます。v2 の音高プロファイル2組とスカラー33個、係数ファイル、長短の選択前の処理、未判定条件、通常録音は維持します。新しい調整係数はありません。

独立検証と回帰の前にコードを固定します。候補はこの1件に限ります。結果による再調整や差し替えは行いません。

## Selection rationale

On the 14 new even-indexed families, all versions agreed on every public chroma bit for shared PCM. The baseline key and confidence bits agreed across the control, candidate and observed runs for all 14,496 cases. Three and five workers produced identical keys, confidence bits and decisions for the three candidates. In the 41 major losses on parallel exercises, mean pre-vote gap was 0.02204 against a −0.06629 sixth contribution. In 238 reverse losses it was 0.06020 against +0.09243. The final vote also rescued 35 major examples, with a +0.07293 mean leading-tone contribution.

- Removing only the sixth raised parallel exact matches from 5,260 to 5,517. This global ablation was diagnostic only. Removing relative support cut relative matches from 281 to 182. Sharing non-third profile weights cut them to 260. Removing the flat-seventh vote gained 352 major but lost 424 minor parallel keys.
- Halving the same `THIRD_FLOOR` in the flat-seventh term lost 142 correct parallel tonics. Halving it in the final vote turned 12 correct keys into errors. Keep all coefficients fixed.
- Both `early` and `both` lost 93 correct parallel tonics and added 39 abstentions, outside the preregistered limits. Only `final` passed. It improved major matches in all six parallel families, with zero correct-to-wrong changes, 212 wrong-to-correct and no abstention transitions. Of 40 major gains, 36 prevented a harmful reversal and four allowed the remaining evidence to reverse an earlier error.
- Attenuate only the sixth contradicting a simultaneously sounded tonic triad in the final loop vote. Keep both v2 profiles, all 33 scalars, tuning file, pre-vote decisions, abstention gates and recordings unchanged. No new fitted coefficient.

Freeze this single implementation before replication and regressions. No subsequent retuning or replacement.
