# ループ用キー推定の独立した再調整

[English](loop-calibration.md) · [探索前の計画と全範囲](calibration-plan.ja.md) · [評価一覧](README.ja.md)

> **v1 の記録**　このページの本体と再現手順は PR #4 マージ時点のものです。元の手順は `git worktree add --detach ../sonorill-v1 8bd46a9db8f19a1bf9a2302aca325ded793440d8` で切り出した作業ツリーで実行してください。[現行の v2 評価](loop-calibration-v2.ja.md)は別に記録しています。

**結論は採用保留です。** 2026 年 12 月 31 日に、合成課題だけで係数を選び直しました。CC0 59 件の主音と完全一致は維持しましたが、主音と完全 5 度の低音が同程度の場合に三和音の有無を区別できなくなる例が見つかりました。候補は[評価用ファイル](calibration/locked.rs)に保存しました。[本体](../src/tonality/tuning.rs)は従来値を維持しており、本体の係数の由来に関する課題は残ります。

## 手順と独立性

1. [Issue #2](https://github.com/nimiusrd/sonorill/issues/2) と [PR #3](https://github.com/nimiusrd/sonorill/pull/3) は評価セットを更新しました。基準版 `f88faca` の実装と履歴を調べ、`1765c17` で通常録音とループの設定を分けました。従来の数値を直接検査していた箇所は、上限、減衰の中点、補正の消失を検査します。主音の順位や期待するキーは変えていません。従来値のまま既存 179 件の成功を確認しました。
2. [事前計画](calibration-plan.ja.md)と探索プログラムを `e9e7d28` に記録しました。対象と対象外の根拠、生成法、分割、探索範囲、採点式、採用保留条件はこの時点で固定しました。過去の Apple Loops の評価記事は調査の履歴として残しています。旧音源、派生データ、分割情報、過去の評価値は入力にも目標にもしていません。
3. [calibrate.py](calibrate.py) は一時ビルドから本体の係数ファイルを取り除き、[独立した候補](calibration/space.rs)を渡します。試行ごとの変数は音高分布 2 組と 33 個のスカラーです。探索時に読み込む波形ファイルはありません。FFT 後、ピーク選別前の値から 5 種の低音閾値、3 種の密な窓の下限、4 種の合成幅の全組み合わせを計算し、判定直前の集計量だけをメモリ内で再利用します。
4. SplitMix64 の種 `0x534f4e4f52494c4c` と試行番号の排他的論理和を使いました。1,048,576 件中 21,406 件が理論課題と補正方向の検査を通り、番号 **847817** が最大でした。3 群の Q は 11,300,635、11,367,758、11,583,329。合計と最小値の和 S は **45,552,357** です。全調整例で直接解析との照合も通りました。
5. 検証前に候補を `464be82` に固定しました。5 並列と 3 並列で候補、得点、全係数が一致しました。LF での SHA-256 は `4cc8e08f4c0fab1b18030f54fa83e255b2b3be6d5fd59350dd084093563325a1` です。その後の検証結果による再選定、次点への変更はありません。`42c1b2e` で本体の採用を保留しました。

## データの由来と利用条件

- **調整と独立検証**にはリポジトリ内の[合成課題 v1](calibration/corpus.rs)を使いました。音階・和音・発音順を自作し、音名と長短は生成規則から決めました。サンプル、既存曲、別配布の音色や外部注釈を含みません。生成器はプロジェクトと同じ MIT OR Apache-2.0 で、第三者素材の追加クレジットはありません。40 系列のうち 30 系列を調整用、10 系列を独立検証用に割り当てています。移調、音色違い、テンポ違い、切れ目の変更は別系列にしません。
- **候補の比較**では、既存 CC0 セットと系列が重ならず、音源とキー注釈の両方が CC0 と確認できる十分な別セットを見つけられませんでした。[Freesound Loop Dataset](https://zenodo.org/records/3967852) は[提供元の案内](https://mtg.github.io/mtg-toolbox/sample-packs/freesound-loop-dataset/)に非営利条件の表記があります。[Artificial Audio Multitracks v1.1.0](https://zenodo.org/records/5794629) はミックス、楽器別音源、キー等の注釈を含むレコードに [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) が表示されています。[Zenodo 利用規約 4・7](https://about.zenodo.org/terms/)のメタデータの扱いを音源や注釈ファイルに拡張しません。AAM には曲からの切り出しと区間の調の確認も必要です。優先順位に従い、今回は自作音源を選び、両候補の音源や注釈は使いませんでした。
- **回帰だけ**に [固定済み 59 件](open-loops.ja.md)を使いました。配布元、取得方法と識別子は同手順および [loop_sources.py](loop_sources.py) を参照してください。[StudioSphere Pulse Open Loops](https://pulse.studiosphere.space/open-loops/kits) のオリジナル 24 キットは各 ZIP の `LICENSE.txt` と形式 1 のマニフェストで CC0-1.0 を確認しました。注釈には同梱の調とパートの事実情報だけを使い、独立した注釈ライセンスを推定していません。[Pulse 利用規約第 3 条](https://pulse.studiosphere.space/terms)のアクセス制限を守ります。
- **Stargate Sample Pack / Microlag** は `dbfd6ec52d4ed53b60bdbea5fc6adf295127c027` の[配布方針](https://github.com/stargatedaw/stargate-sample-pack/blob/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/README.md)と [CC0 ライセンス](https://github.com/stargatedaw/stargate-sample-pack/blob/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/LICENSE)を確認しました。11 件のラベルは同じ配布物のファイル名に由来します。[GitHub 利用規約](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service)と[適正利用ポリシー](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies)も参照してください。両配布元の音源は [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/deed.ja) で帰属表示は不要です。再現のため出典を明記しました。照合した全 WAV の SHA-256 が一致し、PCM の重複はありません。

## 本体と候補の全係数

表の「旧」は現在も有効な値です。長短の各主音を 1 にしたのは相関の倍率不変性によります。主音からの半音数で、音階音と追加の 7 度だけに重みを与えました。構造上の 0 は探索対象外です。主音の重みで割って比べると、長調の短 7 度はどちらも 0.25 です。スカラーは 27 個が変わり、6 個が独立に同じ値となりました。組み合わせ全体で選んだため、個々の数値の単独の精度への寄与は特定できません。

[推定処理](../src/tonality.rs)で各値を使う場所は次のとおりです。詳しい履歴と選定範囲は[事前計画](calibration-plan.ja.md)にまとめています。

| 場所 | 役割 |
| --- | --- |
| `ChromaAccumulator::add_window`, `KeyProfile::short_weight`, `estimate_key` | 低音と密な窓の下限、合成幅、短尺の音数条件と根音の圧縮、`LOOP_MAJOR` と `LOOP_MINOR` の相関 |
| `Evidence::tonic_support` | 根音の重み、低音と三和音を統合した票のゲインと上限 |
| `ChromaAccumulator::loop_evidence` | 共有音階の集中度と充足、補助和音の重み、平行調のゲインと上限 |
| `ChromaAccumulator::refine_loop` | 3 度不足と短 7 度の閾値、短調側への補正と上限 |
| `Evidence::parallel_support` | 3 度混在と低音、6 度・導音、被覆率、混在時の減点、同主調の逆転票の上限 |
| `PartialChords::loop_support` | 音の組の正規化、被覆率、属音の比較、対比のゲインと上限 |

| 半音 | 長調 旧 | 長調 候補 | 短調 旧 | 短調 候補 |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 5 | 1 | 5 | 1 |
| 1 | 0 | 0 | 0 | 0 |
| 2 | 2 | 0.1875 | 1.5 | 0.25 |
| 3 | 0 | 0 | 3.5 | 0.6875 |
| 4 | 3 | 0.8125 | 0 | 0 |
| 5 | 2 | 0.375 | 2 | 0.4375 |
| 6 | 0 | 0 | 0 | 0 |
| 7 | 4 | 0.875 | 3 | 0.8125 |
| 8 | 0 | 0 | 1.5 | 0.25 |
| 9 | 1.5 | 0.4375 | 0 | 0 |
| 10 | 1.25 | 0.25 | 2.5 | 0.25 |
| 11 | 2 | 0.25 | 0.5 | 0.0625 |

| 変数 | 旧 | 候補 | 役割 |
| --- | ---: | ---: | --- |
| `BASS_FLOOR` | 0.025 | 0.125 | 低音と認める強さ |
| `DENSE_FLOOR` | 0.5 | 0.25 | 密な窓でのピーク下限の比率 |
| `FADE_SECONDS` | 2 | 1 | 8 秒までの合成幅（秒） |
| `MINIMUM_RELIEF` | 0.25 | 0.5 | 短尺で目立つ音の採用条件を緩める割合 |
| `ROOT_INCREMENT` | 0.1 | 0 | 短尺で根音の圧縮指数に足す値 |
| `ROOT_WEIGHT` | 2 | 2 | 三和音中の根音の重み（再選定で一致） |
| `TONIC_GAIN` | 0.25 | 0.25 | 低音と三和音による加点の係数（再選定で一致） |
| `TONIC_LIMIT` | 0.0625 | 0.03125 | 主音への加点の上限。ここで差が消えた |
| `SCALE_SLOPE` | 10 | 5 | 共有音階への集中度の傾き |
| `DEGREE_FLOOR` | 0.05 | 6/56 | 7 音のうち最弱音が満たす比率 |
| `CHORD_WEIGHT` | 1 | 0.75 | IV・V の補助票 |
| `RELATIVE_GAIN` | 0.25 | 0.375 | 平行調の低音対比の係数 |
| `RELATIVE_LIMIT` | 0.1 | 0.09375 | 平行調の両側の上限 |
| `THIRD_FLOOR` | 0.04 | 0.125 | 3 度不足とする境界。2 か所で共用 |
| `SEVENTH_FLOOR` | 0.04 | 1/12 | 短 7 度が十分とする境界 |
| `SEVENTH_GAIN` | 0.25 | 0.375 | 3 度がないときの主音係数 |
| `SEVENTH_LIMIT` | 0.1 | 0.09375 | 短 7 度補正の上限 |
| `MIXED_FLOOR` | 0.04 | 0.03125 | 長短両方の 3 度が混ざる境界 |
| `COLOR_FLOOR` | 0.04 | 0.0625 | 短 6・7 度の合計の境界 |
| `MODE_START` | 0.375 | 0.375 | 同主調の被覆率減衰開始（再選定で一致） |
| `MODE_END` | 0.5 | 0.875 | 同主調の被覆率減衰終了 |
| `SIXTH_WEIGHT` | 1 | 2 | 6 度の寄与 |
| `MODE_GAIN` | 2 | 2 | 低音の 3 度と 6 度の合成係数（再選定で一致） |
| `LEADING_WEIGHT` | 1 | 1 | 導音の寄与（再選定で一致） |
| `CONFLICT_GAIN` | 0.25 | 0.1875 | 混在する 3 度の減点係数 |
| `CONFLICT_POWER` | 2 | 3 | 混在時の非線形指数 |
| `MODE_LIMIT` | 0.25 | 0.0625 | 同主調の逆転票の両側の上限 |
| `PAIR_SHRINK` | 0.2 | 0.25 | 音の組の分母での振幅の重み |
| `PAIR_START` | 0.25 | 0.25 | 音の組の被覆率減衰開始（再選定で一致） |
| `PAIR_END` | 0.5 | 0.625 | 音の組の被覆率減衰終了 |
| `DOMINANT_WEIGHT` | 0.5 | 0.25 | 属音による間接対比 |
| `PAIR_GAIN` | 0.5 | 1 | 同時発音の係数 |
| `PAIR_LIMIT` | 0.0625 | 0.125 | 音の組の両側の上限 |

両側の上限は ± の絶対値です。三和音の分母は根音の重み + 2、共有音階の一次式の切片は 1 − 傾きです。旧実装で暗黙だった重み 1 も表に含めました。

## 調整と独立検証

各数は旧 → 候補の順です。未判定も分母に含めます。完全一致・平行調・同主調の分母は長短が明確な例、長調・短調は各モードの例です。短尺は 8 秒未満です。

| 集合 | 主音 | 完全一致 | 長調 | 短調 | 未判定 | 平行調誤り | 同主調誤り |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 調整 | 2300 → 2353 / 2592 | 2268 → 2292 / 2304 | 1130 → 1145 / 1152 | 1138 → 1147 / 1152 | 282→238 | 3→0 | 0→0 |
| 調整・短尺 | 1145 → 1194 / 1296 | 1120 → 1140 / 1152 | 558 → 569 / 576 | 562 → 571 / 576 | 143→101 | 1→0 | 0→0 |
| 調整・8 秒以上 | 1155 → 1159 / 1296 | 1148 → 1152 / 1152 | 572 → 576 / 576 | 576 → 576 / 576 | 139→137 | 2→0 | 0→0 |
| 検証 | 773 → 790 / 864 | 768 → 768 / 768 | 384 → 384 / 384 | 384 → 384 / 384 | 91→74 | 0→0 | 0→0 |
| 検証・短尺 | 387 → 404 / 432 | 384 → 384 / 384 | 192 → 192 / 192 | 192 → 192 / 192 | 45→28 | 0→0 | 0→0 |
| 検証・8 秒以上 | 386 → 386 / 432 | 384 → 384 / 384 | 192 → 192 / 192 | 192 → 192 / 192 | 46→46 | 0→0 | 0→0 |

独立検証で主音正解率は 89.47% から 91.44% になりました。増えた 17 件はすべて、3 度のない短い持続低音課題です。持続低音全体では 5/96 から 22/96 で、まだ 74 件が未判定です。長短付きは両版とも全件正解で、この検証だけでは同主調や平行調の識別能力の差を測れません。同じ生成器の変種は互いに相関しており、録音や楽曲全般への一般化はできません。

## 59 件の回帰と通常解析

[既定の手順](open-loops.ja.md)に従い、元のフレーム数で長さを分類しました。開始位置は 3 通り、短尺はさらに 7 通りです。±2 半音ではサンプルレートを変えて整数 Hz に丸め、半周ずらした結果とも比較しています。追従は元の推定に対する一致で、どちらかが未判定なら失敗です。

| 条件 | 主音 | 完全一致 | 未判定 | 切れ目の全項目一致（両版） | 移調追従 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 全体 | 51 → 51 / 59 | 25 → 25 / 29 | 3→2 | 258/258 | — |
| 8 秒未満 | 16 → 16 / 20 | 8 → 8 / 11 | 3→2 | 180/180 | — |
| 8 秒以上 | 35 → 35 / 39 | 17 → 17 / 18 | 0→0 | 78/78 | — |
| −2 半音 | 52 → 52 / 59 | 25 → 25 / 29 | 1→1 | 59/59 | 56 → 57 / 59 |
| ＋2 半音 | 51 → 51 / 59 | 25 → 25 / 29 | 2→2 | 59/59 | 56 → 57 / 59 |
| 短尺 −2 半音 | 17 → 17 / 20 | 8 → 8 / 11 | 1→1 | 20/20 | 17 → 18 / 20 |
| 短尺 ＋2 半音 | 16 → 16 / 20 | 8 → 8 / 11 | 2→2 | 20/20 | 17 → 18 / 20 |

元音源の主音 86.44%、完全一致 86.21% は同じでした。Pulse はコードの完全一致とベースの主音が各 24/24。Microlag は長短付きの完全一致 1/5、旋法名付きの主音 2/5、主音のみの 1 件は未判定です。全体の長調は両版とも 0/2、短調は 25/27 でした。短尺の分母は 20 件しかなく、同じパックの系列に偏っています。

元音源でキーが変わったのは Microlag の 3 件です。A major のベースは未判定から F# minor へ変わり、平行調の誤りが全体で 1 件から 2 件に増えました。同主調の誤りは両版とも 0 件です。F# major のギターと主音 F のギターは、いずれも A# minor から C# major に変わり、主音違いのままでした。移調に追従しても正解とは限りません。

通常解析では、検証用 864 件と、系列 19 を 4 回繰り返して減衰させた長い 48 件を 1,337 サンプルずつ [Analyzer](../src/lib.rs) に渡しました。全 912 件でキー、確信度、クロマのビット列が一致しました。CC0 の全 59 件で通常 CLI 出力はバイト単位、ループの公開クロマも値が一致しました。従来値を維持した本体と基準版についても、合成課題の全集計、通常解析 912 件、CC0 のグループ別集計が一致しました。

## 採用を止めたテスト

候補の Rust テストは debug、release とも 178/179 件成功しました。失敗は `tonality::tests::loop_tonics_combine_bass_and_triad_support_in_every_transposition` です。等しい主音と 5 度の低音に対し、主音側だけが三和音を作る入力です。音の組による追加票はありません。

| 票 | 上限適用前 | 旧上限 0.0625 | 候補上限 0.03125 |
| --- | ---: | ---: | ---: |
| 主音 | 0.25 × (√(1/6) − 1/12) ≈ 0.081229 | 0.0625 | 0.03125 |
| 完全 5 度 | 0.25 × (√(1/12) − 1/12) ≈ 0.051335 | 0.051335 | 0.03125 |

候補の上限で両方が飽和し、三和音を伴う主音を優先する厳密な不等式が成立しません。実音源の正解率に大幅な低下はありませんが、[事前条件](calibration-plan.ja.md)に従い採用を保留しました。理論課題だけではこの境界を検査しきれませんでした。テストの不等式は維持しています。

## 再現

macOS arm64、rustc 1.98.1、rustfmt 1.9.0、Python 3.14.7 で実行しました。Git 履歴を含むチェックアウト、Rust と rustfmt、Python 3.12 以上の標準ライブラリを使います。プラットフォームによって浮動小数点計算や整形に差が出る可能性があります。探索にはネットワークも過去の音源も不要です。回帰時にだけ [取得手順](open-loops.ja.md) の `pulse/` と `microlag/` を含むリポジトリ外の親フォルダーを環境変数 `CC0` に設定してください。

```sh
set -eu
work=$(mktemp -d)
python3 -B evaluation/calibrate.py audit
python3 -B evaluation/calibrate.py search --jobs 5 > "$work/selected.rs"
cmp "$work/selected.rs" evaluation/calibration/locked.rs

for rev in f88faca 464be82; do
  mkdir "$work/$rev"
  git archive "$rev" | tar -x -C "$work/$rev"
  cargo build --frozen --release --bin sonorill \
    --manifest-path "$work/$rev/Cargo.toml" --target-dir "$work/$rev/target"
done
cmp "$work/selected.rs" "$work/464be82/src/tonality/tuning.rs"
old="$work/f88faca/target/release/sonorill"
candidate="$work/464be82/target/release/sonorill"
for action in report recordings; do
  python3 -B evaluation/calibrate.py "$action" --baseline > "$work/before-$action"
  python3 -B "$work/464be82/evaluation/calibrate.py" "$action" > "$work/locked-$action"
  python3 -B evaluation/calibrate.py "$action" > "$work/retained-$action"
  cmp "$work/before-$action" "$work/retained-$action"
done
cmp "$work/before-recordings" "$work/locked-recordings"
cat "$work/before-report" "$work/locked-report"

python3 -B evaluation/calibration_regression.py "$CC0" \
  --baseline "$old" --current "$candidate" > "$work/regression.json"
cat "$work/regression.json"
```

[回帰集計](calibration_regression.py)は [open_loops.py](open_loops.py) の照合・評価処理を呼び、長短の分母と通常解析の比較を追加します。`cc0_alerts` は CC0 部分だけの警告です。固定時の失敗を単独で再現するには、上記と同じシェルで次を実行します。このコマンドは失敗終了します。

```sh
cargo test --frozen --manifest-path "$work/464be82/Cargo.toml" --lib -- \
  --exact tonality::tests::loop_tonics_combine_bass_and_triad_support_in_every_transposition
```
