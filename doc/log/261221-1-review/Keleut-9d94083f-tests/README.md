# Keleut のレビュー用試験

2026年12月21日。対象は [Keleut 9d94083f](https://github.com/mishinaha/keleut/commit/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72) と [Diktor 064449a7](https://github.com/mishinaha/diktor/commit/064449a706582f28f1fec527c4b7c96e8248fd64)。リポジトリの変更は不要。試験対象の実行ファイルは含めていない。Python 3.10 以降の標準ライブラリを使う。

## 実行

展開先で次のように実行する。最初の行はサブモジュール初期化済みで両処理系をビルドした作業ツリーを指す。Rust 側の試験は LLVM を使わない構成でも動かせる。記録では別途取得した CI 成果物を使用した。

```sh
export ROOT=/absolute/path/to/keleut
export DIKTOR="$ROOT/diktor/_build/install/default/bin/diktor"
export KELEUT="$ROOT/rustkeleut/target/release/keleut"
python3 probes.py > current.json
python3 labels.py
python3 effects.py --wasm
python3 tuples.py
python3 regression.py
```

- `probes.py` は34本のソースと3通りの対話を調べる。型検査、直接評価、KIR 経由、Rust インタプリタ、両ライタのバイト一致を JSON に記録する。診断を正規化しない。
- `labels.py` は4ラベルの全順列を12群について試す。各群で終了コード別の件数を示す。0 は成功、1 は型検査での拒否。2実装の応答に違いがあれば停止する。
- `effects.py` は同じ乱数種から多重ハンドラを生成する。既定は1,400件。`--count 20` で短縮できる。`--wasm` は WasmGC の生成も行う。Node による実行は含まない。正常終了と実行時エラーが混在する。どちらも標準出力、標準エラー、終了コードを区別して照合する。
- `tuples.py` は KIR 生成後に LIR の `rec_restrict` 命令数を数える。各プログラムで実行結果を検査し、1回ずつ予行した後に5回ずつ測る。時間の単位はミリ秒で、プロセス起動と KIR の読み込みを含む。
- `regression.py` はレビューで推奨した修正後の受け入れ条件を機械的に検査する。対象版では60判定中26判定が失敗し、終了コード1が出る。同じ問題を複数の実行経路で検出している。独立した26個の不具合を意味しない。`right_kind` の扱いは、対象の引数カインドを本体に引き継ぐという仕様解釈による。REPL の検査は現在の両 CLI の診断書式を前提とする。

## 付属の試験器で再現する場合

次の変換試験は対象版では両処理系とも4組すべてで差が出て終了1となる。出力先は一時ディレクトリである。

```sh
python3 "$ROOT/rustkeleut/conformance/transform.py" \
  --impl "$DIKTOR" --impl "$KELEUT run --backend interp" \
  --corpus "$PWD/cases" --only label --work "$(mktemp -d)"
```

期待値との比較で診断に似た出力が消える例は次で確かめられる。A と B が異なることを表示して終了0になる。この試験の期待値には意図的に誤った文字列を置いた。

```sh
export KELEUT_DIKTOR="$DIKTOR"
"$ROOT/rustkeleut/target/release/kconform" expect \
  --root "$ROOT/rustkeleut" --verbose "$PWD/cases/norm.t"
```

## 実例の読み方

- `label`、`tag`、`class`、`callback` の 1 と 2 は、レコード型の異なるラベルの順だけを替えたもの。
- `wrong_kind` と `used_kind` は誤った型適用、`right_kind` は行を引数に取る正しい型構成子を試す。`_typed` は仮引数の注釈を加えたもの。
- `order` は既知の V363 から独自型を省いた例。`public` は公開シグネチャの入れ子の矢印。`split`、`one`、`reverse` は対話の入力境界と宣言順。
- `dict`、`guard`、`pure`、`region` は辞書、再開、後始末、リージョンの確認。`mixed_row`、`protect`、`compose`、`dup` は言語設計への所見。`sin18` は許容された浮動小数の差が分岐を変えうる例で、数値はホストに依存する。

## 記録

`logs/probes.json` が個別の観測値、`regression.log` が修正案を基準にした失敗一覧。`matrix.log` は全順列、`effects.log` は生成試験の集計。`tuples-solo.log` は本文の測定値で、`tuples.log` と `bench.log` は予備の別試行。`index8.lir` と `unpack8.lir` は8要素の関数の命令列を抜き出したもの。

`suite.log` は Diktor の91ファイル、`kir.log` は往復試験、`transform.log` は既存コーパス、`labels.log` は4入力追加分。`backend.log` は追加9ファイル。ここでの未登録差分2件は、同じ Unix ソケットの準備を環境が拒否した記録。`normalize.log` は意図的な誤った期待値の扱い。実行記録に含まれる作業用の絶対パスは短縮した。
