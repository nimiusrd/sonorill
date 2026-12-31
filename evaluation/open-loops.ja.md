# CC0 ループ 1 周分のキー推定

[English](open-loops.md) · [評価一覧](README.ja.md) · [使い方](../README.ja.md)

> このページは取得・検証手順と導入時の結果を記録しています。現行の係数での結果は [v2 の回帰評価](loop-calibration-v2.ja.md)を参照してください。

導入時のループ評価では、`2d94cfa` と `ff43afc` を**同じ 59 件**で比較しました。どちらも下表の件数です。音源によって結果が大きく違います。Pulse の合成コード 24 件は短調 3 種類に限られます。Microlag で長短が明示された 5 件のうち、長調は 2 件です。全調での精度には一般化できません。

**評価の範囲**　Apple Loops とその派生データは、パラメータ調整、検証、回帰評価のすべてから除外します。抜粋、変換音源、注釈、特徴量、分割情報、旧評価の数値を目標値として使うことも含みます。過去の報告にある旧ループの手順や数値は使いません。リポジトリ外の空のディレクトリから始められます。以前の音源、一覧、キャッシュは不要です。

## 結果

各行で元のループを 1 回ずつ数えます。主音は長短を問わず、キー完全一致は主音と長短の両方を採点します。未判定も分母に含めます。長短を採点しない欄は「—」です。8 秒未満の行は全体の内数です。元のフレーム数とサンプルレートで区分し、ちょうど 8 秒は 8 秒以上に含めます。

| 対象 | 長さ | 主音正解 | キー完全一致 | 未判定 | 切れ目変更後の全項目一致 |
| --- | --- | ---: | ---: | ---: | ---: |
| Pulse コード | 全体 | 24/24 | 24/24 | 0 | 104/104 |
| Pulse コード | 8 秒未満 | 8/8 | 8/8 | 0 | 72/72 |
| Pulse ベース、長短を伏せて採点 | 全体 | 24/24 | — | 0 | 104/104 |
| Pulse ベース、長短を伏せて採点 | 8 秒未満 | 8/8 | — | 0 | 72/72 |
| Microlag 長短あり | 全体 | 1/5 | 1/5 | 2 | 31/31 |
| Microlag 長短あり | 8 秒未満 | 0/3 | 0/3 | 2 | 27/27 |
| Microlag 旋法名あり | すべて 8 秒以上 | 2/5 | — | 0 | 10/10 |
| Microlag 主音表記のみ | すべて 8 秒未満 | 0/1 | — | 1 | 9/9 |

Microlag の長調は完全一致 0/2、未判定 1 件、短調は完全一致 1/3、未判定 1 件でした。判定した誤りは平行調 1 件と、それ以外の主音違い 1 件です。

ループ 1 周の先頭、1/3、2/3 を開始位置にし、端数はフレーム単位で切り捨てます。8 秒未満では 1/8 から 7/8 までの 7 か所も調べます。先頭から外した分を末尾に移し、出力 JSON のどれか 1 項目でも変われば検証を停止します。移調前の全項目一致は両版とも 258/258 でした。同じ誤判定や未判定が続く場合も含みます。

### 移調

サンプルレートに `2^(半音数/12)` を掛け、整数 Hz に丸めます。テンポと再生時間も変わります。正解の主音も同じだけ移し、長さの区分は移調前のままにします。移調後に元の切れ目と半周ずらした切れ目を比べると、両版とも各方向で全項目が 59/59 一致しました。

次の各欄は **−2 半音 / ＋2 半音** の順の件数です。左右それぞれの分母は 2 列目の元音源数です。「追従」は移調前の推定が想定した音程だけ移り、長短を採点する組では長短も維持できた件数です。片方でも未判定なら追従に含めません。誤判定のまま追従する場合もあります。

| 対象 | 元音源数 | 主音正解 | キー完全一致 | 未判定 | 追従 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pulse コード | 24 | 24 / 24 | 24 / 24 | 0 / 0 | 24 / 24 |
| Pulse コード 8 秒未満 | 8 | 8 / 8 | 8 / 8 | 0 / 0 | 8 / 8 |
| Pulse ベース | 24 | 24 / 24 | — | 0 / 0 | 24 / 24 |
| Pulse ベース 8 秒未満 | 8 | 8 / 8 | — | 0 / 0 | 8 / 8 |
| Microlag 長短あり | 5 | 1 / 1 | 1 / 1 | 1 / 1 | 3 / 3 |
| Microlag 長短あり 8 秒未満 | 3 | 0 / 0 | 0 / 0 | 1 / 1 | 1 / 1 |
| Microlag 旋法名あり 8 秒以上 | 5 | 2 / 2 | — | 0 / 0 | 5 / 5 |
| Microlag 主音表記のみ 8 秒未満 | 1 | 1 / 0 | — | 0 / 1 | 0 / 0 |

## 出典と選定

取得日は 2026 年 12 月 30 日（UTC）です。[loop_sources.py](loop_sources.py) にキット ID、WAV 名、採点用の表記、音源の SHA-256 を固定しました。両配布元の音源は [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/deed.ja) です。クレジットの義務はありませんが、再現のために出典を示します。注釈は配布者が示した音名や調の情報です。独立した聴き取り検証はしていません。公開するのは識別情報、チェックサム、採点方法と集計結果です。音源はすべてリポジトリ外に置きます。

1. **StudioSphere Pulse Open Loops** のオリジナルキット。マニフェスト形式は 1 です。[公式キット一覧](https://pulse.studiosphere.space/open-loops/kits) で対象の各キットを *Download kit* から取得します。[利用規約第 3 条](https://pulse.studiosphere.space/terms) に従い、利用制限がかかった場合は時間を空けます。`pulse/` に `<kit_id>.zip` として保存します。各 ZIP の `LICENSE.txt` でオリジナルの合成音が CC0 と明示されています。注釈には[個別ページ](https://pulse.studiosphere.space/open-loops/pol-original-copper-step-140-chords)と `manifest.json` のうち、調とパートの事実情報のみを使います。外部投稿、デモ、各キットの残り 2 パートは除きます。4 小節の `chords.wav` はキーを、`bass.wav` は長短を伏せて主音を採点します。8 系列とも 96 BPM は C minor（10 秒）、120 は A minor（8 秒）、140 は D minor（約 6.86 秒）です。8 秒未満はすべて D minor です。
2. **Stargate Sample Pack / Microlag** の `dbfd6ec52d4ed53b60bdbea5fc6adf295127c027`。[Loops](https://github.com/stargatedaw/stargate-sample-pack/tree/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/stargate-sample-pack/microlag/Loops) から対象 11 ファイルを `microlag/` にそのまま保存します。F# のファイル名では `#` を残します。提供音源の[配布方針](https://github.com/stargatedaw/stargate-sample-pack/blob/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/README.md)と [CC0 ライセンス](https://github.com/stargatedaw/stargate-sample-pack/blob/dbfd6ec52d4ed53b60bdbea5fc6adf295127c027/LICENSE)を確認します。注釈は同じ配布物のファイル名にある音名と旋法名です。別の注釈ファイルはありません。取得には [GitHub 利用規約](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service)と[適正利用ポリシー](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies)が適用されます。24 件のうちドラム 11 件、効果音 1 件、ハーフディミニッシュの和音 1 件を除外しました。主音の直後に Major か Minor がある 5 件だけを長調（A、F#）・短調（B、C、C#）として採点します。旋法名付きの 5 件は主音（C、D、D#、E、F）だけを使います。環境音 1 件には主音 A のみが記されています。Db は C#、Eb は D# にそろえます。

**分割**　59 件すべてを評価専用とし、調整用は 0 件です。Pulse はテンポ違い、別パート、変換後も同じ系列として扱います。Microlag はパック全体を一緒にします。今後の調整には独立した別系列を使います。59 件に PCM の重複はありませんでした。別バージョン、切れ目、移調で独立した例が増えるとはみなしません。

## 再現方法

Python 3.12 以上の標準ライブラリ、両コミットを含む Git 履歴、[Sonorill が必要とする Rust](../README.ja.md) を使います。この報告を含む作業ツリーのルートで、`source` を上記の取得先に置き換えて実行します。出力先にはリポジトリ外の未作成のディレクトリを指定します。

```sh
source=/absolute/path/to/cc0
work=$(mktemp -d)
for rev in 2d94cfa ff43afc; do
  mkdir "$work/$rev"
  git archive "$rev" | tar -x -C "$work/$rev"
  cargo build --frozen --release --bin sonorill \
    --manifest-path "$work/$rev/Cargo.toml" --target-dir "$work/$rev/target"
done
old="$work/2d94cfa/target/release/sonorill"
new="$work/ff43afc/target/release/sonorill"
python3 -B -m unittest discover -s evaluation
python3 -B evaluation/open_loops.py "$source" --export "$work/set" \
  --baseline "$old" --current "$new" > "$work/results.json"
```

[open_loops.py](open_loops.py) は登録済みの項目だけを順に読みます。Pulse のライセンス、由来、調、パートを照合し、選んだ全 WAV のハッシュを検査します。グループ間も含めて重複 PCM があれば停止します。サンプル値、サンプルレート、チャンネルは保ちます。`--export` のみなら 5 グループの WAV と、相対パスを記した UTF-8 の TSV（`key` と `wav`、または `tonic` と `wav`）を出力します。`--export` を省けば検査したファイルは一時保存に限ります。両版の `--loop-key -` には同じ WAV を渡します。以降の回帰評価では `new` を新しいリリースビルドのパスに替え、そのリビジョンを記録します。個別の集計は [phase.py](phase.py) でも確認できます。

```sh
python3 -B evaluation/phase.py loops "$work/set/microlag-keys/keys.tsv" \
  --include-long --divisions 3 --loop-cli "$new" --baseline-loop-cli "$old"
python3 -B evaluation/phase.py loops "$work/set/pulse-bass/tonics.tsv" \
  --tonic-only --divisions 8 --loop-cli "$new" --baseline-loop-cli "$old"
```
