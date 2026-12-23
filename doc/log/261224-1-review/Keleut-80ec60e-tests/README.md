# Keleut のレビューに用いた試験

2026年12月24日。対象は [Keleut の 80ec60e](https://github.com/mishinaha/keleut/tree/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f) と、そこで指定した [Diktor の 4c6a046](https://github.com/mishinaha/diktor/tree/4c6a0467f9abfba4b4bc58e364f0023f86c56d52)。処理系は同梱しない。以下は Linux、Python 3.10 以上での手順である。シンボリックリンクを作れる一時ディレクトリを使う。

## 再現

展開したディレクトリで実行する。`ROOT` はサブモジュールを含めてビルドした対象版のリポジトリとする。実行ファイルが別の場所にある場合は、`DIKTOR` と `KELEUT` にそれぞれ絶対パスを設定する。Rust の実行はインタプリタに限定してあり、LLVM を含まないビルドでも利用できる。

```sh
export ROOT=/path/to/keleut
export DIKTOR="$ROOT/diktor/_build/install/default/bin/diktor"
export KELEUT="$ROOT/rustkeleut/target/release/keleut"
python3 check.py --output new-results --compare
```

`--compare` は今回の観測結果と、終了コード、標準出力、標準エラーを比較する。修正後の処理系を調べるときは外す。今回の振る舞いの一部は仕様に違反する。全出力をそのまま新しい回帰試験の期待値にしてはいけない。

`cases/rows/first.kel` と `last.kel` の差は型のフィールド順だけである。現行版では片方が通り他方が拒否される。言語仕様 §18.3 が要求するのは両者の一致である。`plain.kel` は通常の単一節の照合、`two.kel` は値を持たないコンストラクタが複数ある場合を扱う。

`check.py` は固定例42件を2通りの型検査と4通りの実行で調べる。`direct` は Diktor の直接実行、`ir` は `--via-ir`、`interp` は Rust インタプリタ、`stress` はこれに `--gc-stress --no-yield-prune` を追加したもの。入力の拒否も記録の対象となる。`imports/B/impl.kel` は実行時に一時コピーの上で `../A/impl.kel` へのシンボリックリンクとして作る。

さらに、`matrix()` が192件を生成して両処理系で型検査する。結果のキーは検査の種類、型の種類、型のラベル順、パターンのラベル順をつないだもの。`handle-nominal-pbz-bp` は名目的な型を使い、型を `p, b, z`、パターンを `b, p` とした操作節を指す。`logs/check.txt` 中の組の左は終了コード、右は警告の有無である。今回は両処理系で一致したので、`matrix.json` に各組の出力を一つずつ記録した。

## 補助試験

```sh
python3 measure/coverage.py
python3 measure/examples.py "$ROOT/doc/LangSpec.md"
python3 measure/wasm.py
python3 control/fuzz.py
python3 control/nested.py
```

- `coverage.py` はタグを先頭と末尾に置いたレコード型の型検査を交互に計測する。出力はタグの個数、処理系、位置、入力バイト数、中央値と5回の測定値。単位はミリ秒で、CLI 起動を含む。各条件で最初の1回を除く。`logs/coverage.txt` に観測値を収めた。
- `examples.py` は仕様書の `keleut` コードブロックを単独で取り出す。出力はコードフェンスの行番号、型検査と実行の終了値。拒否された例の実行欄は `-` となる。`wasm.py` は固定例のうち型検査に通った標準環境かつ検索パス指定なしの24例をビルドし、Node の `WebAssembly.validate` で2モジュールをそれぞれ検査する。Wasm の実行は行わない。
- `control/` は入れ子のハンドラ、巻き戻し、再開、深さの上限などの差分試験。1,500件と900件で、同じ形が複数回現れることがある。時刻と機械の性能によってはタイムアウトの調整を要する。
- `measure/grow.py` では同じフィールドを拡張する場合と更新する場合の最大常駐メモリを比べる。出力は回数、処理系、操作、中央値、各回の値。単位は KiB。`dk` は Diktor の直接実行、`ki` はここでは Rust のフロントエンドとインタプリタの組を指し、kconform のペア名とは異なる。
- `shape-run.c` は対象版の C の表を使い、容量を一緒に増やす方針と不足分だけ増やす方針を比較する。`compare.py` は C の Float64 表示を Python の桁数指定と読み戻しで照合する。どちらも処理系全体の試験とは別に実施した。
- `logs/shape-rss.txt` は表だけを使うプログラムの5回の交互測定を示す。`used` の行は順に形とラベルの使用数、各容量、最終の表の要求バイト数。直後の整数が最大常駐メモリ（KiB）である。

```sh
cd measure
RT="$ROOT/rustkeleut/rtcore"
gcc -O2 timed.c -o timed
python3 grow.py
gcc -O2 -std=c99 -I"$RT" shape-run.c "$RT/shape.c" -o shaperun
./shaperun
./shaperun split
for i in 1 2 3 4 5
do
  ./timed ./shaperun
  ./timed ./shaperun split
done
gcc -O2 -std=c99 -ffreestanding -shared -fPIC "$RT/f64show.c" -o rtcore.so
python3 compare.py
```

## リポジトリ付属の試験

実行場所はリポジトリ直下。`logs/conformance.txt` と `logs/kir.txt` は結果の要約で、KIR のログでは作業用ディレクトリの絶対パスを省いた。今回の作業用コピーでは `extract-corpus` で試験からコーパスを再生成した。通常のチェックアウトには収録済みである。

```sh
cd "$ROOT"
KCONF="$ROOT/rustkeleut/target/release/kconform"
"$KCONF" --root "$ROOT/rustkeleut" --diktor "$DIKTOR" --keleut "$KELEUT" --jobs 4 --pairs dk,dk-ir,kf,ki,x-ir,kr-ki diktor/test/*.t
"$KCONF" kir-roundtrip --root "$ROOT/rustkeleut" --diktor "$DIKTOR" --keleut "$KELEUT" --jobs 3
"$DIKTOR" --type-check diktor/test/sample/stubs.kel doc/sample.kel
"$KELEUT" check diktor/test/sample/stubs.kel doc/sample.kel
```

今回利用したのは [CI の run 51323281295](https://github.com/mishinaha/keleut/actions/runs/51323281295) の成果物である。調査対象との差分は記録文書に限られる。ローカルには LLVM 22 がなく、Rust の起動時にだけ必要な LLVM シンボルを、呼ばれれば異常終了するスタブで解決した。JIT は使用しなかった。正式なツールチェーンを用いた場合にも、時刻とプロセスのメモリ量は一致する必要がない。
