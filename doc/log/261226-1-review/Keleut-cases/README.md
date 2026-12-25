# Keleut のレビューに用いた再現例

対象は [Keleut 0171a886](https://github.com/mishinaha/keleut/commit/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77) と [Diktor 8802530](https://github.com/mishinaha/diktor/commit/880253010e68d9ad1765e3036cb396424eba322c) である。以下のコマンドはこの README のあるディレクトリで使う。Python 3 の標準ライブラリを使う。処理系とその依存ライブラリは同梱していない。

## 一番短い試験

```sh
keleut run --backend interp cleanup/mixed-tail.kel
KELEUT_TEST_ALLOC_FAIL=exec:resume:hard:0 keleut run --backend interp cleanup/mixed-tail.kel
KELEUT_TEST_ALLOC_FAIL=exec:resume:hard:0 keleut run --backend interp cleanup/nontail.kel
```

通常時は `closed` に続けて `50000` を表示する。後の二つは処理系自身の試験機能で、継続を戻すときの確保を意図的に失敗させる。どちらも終了コード 3 で、標準エラーに `resume の確保を失敗させました` が出ることを確認する。失敗時に期待する標準出力は `closed` と `cancel` の 2 行である。対象の版では `mixed-tail.kel` だけがこの 2 行を出さなかった。

## 一括実行

```sh
python3 review.py --mode cleanup
python3 review.py --mode cleanup --strict-cleanup
python3 review.py --mode semantics
python3 review.py --mode aliases --repeat 7
```

引数を省くと三群を実行する。PATH にないときは `--keleut /path/to/keleut` と `--diktor /path/to/diktor` を付ける。後始末の試験だけなら Diktor は不要。JIT と Node は使わない。実行ファイルが LLVM にリンクされている場合は、そのビルドに対応する共有ライブラリが要る。

- `cleanup/` は 4 本。両方の再開が末尾の例と、再開の引数で失敗する例も含む。確保失敗を開始するまでに飛ばす回数が 0、1、2 の三条件を比較する。`MISSING` は失敗注入を確認したうえでの終了値または出力の不一致、`NO INJECTION` は指定した失敗に至らなかった場合で、失敗時の判定対象外である。処理系の版やビルドによって再確保の有無が変わりうる。`--strict-cleanup` は `MISSING` がある場合にスクリプトを終了コード 1 にする。
- `semantics/` は 33 本。拒否や実行時エラーが意図された例を含む。二つの型検査の終了値と出力を照合し、双方が受理したものは KIR のバイト列と、Diktor の直接評価・KIR 評価・Rust インタプリタの結果を比べる。処理系間で差があればスクリプトの終了コードは 1 になる。型の表示自体が仕様に沿うかは別途判定する。`lib.kel` は import の例に必要である。
- `aliases/` は 15 本。`duo` は型引数を 2 回使い、`lin` は 1 回だけ使う。`arg` は 2 回使う別名のまま、引数の型だけを指定して本体では引数を使わない。数字は適用の深さである。`review.py` は実行ごとにプロセスを起動し、各条件の所要時間の中央値をミリ秒で示す。測定値は機械や負荷に依存する。

## 読み方

- `make` は拒否される原形、`makelet` と `makethunk` は一時束縛と無名関数の対照。出力される `build` の回数と順番を見る。
- `open` と `opposite` は未決の行を持つ関数を使用する順序だけを変えた。`general` と `annotated` はそれぞれ直接束縛と明示的な空の行。`closed` と `named` はフィールド選択を名前で受けるかどうかの違いである。
- `f-first`、`g-first` と各 `-explicit` は、再帰群で完全な署名の有無と記述順を組み合わせたもの。`mediated`、`nested`、`escape` はリージョンの例である。
- `weak` と REPL は一般化、`skip` と `skipt` は行の省略、`import`、`importt`、`importok`、`localty` は表示した型名と参照できる型名の違いを扱う。
- `early` と `normal` はインスタンスの初期化順、`diag` と `bounded` は空の行と診断・エラーの関係、`ctor` は診断の補足、`dup` と `inst` はレコードの操作を扱う。

## 記録

`evidence/` は調査時の記録である。検証機の絶対パスは取り除いた。配布物に含めた小例は実行用にまとめたもので、リポジトリ全体の試験は別途実施した。

- `examples.txt` は小例の出力。`cleanup.txt` はさらに 3 設定で、各例の KIR が Diktor と Rust で一致することを確認してから Diktor が書いた KIR を Rust インタプリタへ渡した計 72 回の結果である。列は例、追加オプション、飛ばした確保回数（−1 は故障なし）、終了コード、標準出力、標準エラーである。記録中の `tail` は `mixed-tail`、`ordinary` は `nontail`、`error` は `panic` に対応する。
- `alias-timings.txt` は各条件 7 回の中央値。`rs` は RustKeleut、`dk` は Diktor。
- `tests.txt` と `conformance.txt` は二群に分けて試験した 114 個のファイル名と 6 経路の集計。`kir.txt` は往復試験、`transforms.txt` は種 1226 での変換試験、`wasm-build.txt` は WasmGC の生成と検証のみの記録。後者の s に続く数字は LangSpec のコードフェンスの開始行である。

調査では GitHub Actions の実行 51785459619 の配布物を使った。調査環境に LLVM 22.1 がなかったため、呼び出されると停止する代替ライブラリを検証プロセスにだけ指定し、LLVM を使わない経路を実行した。手元では JIT と WasmGC の実行は行っていない。
