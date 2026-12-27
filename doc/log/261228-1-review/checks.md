# 検証記録と再現手順

[レビュー本文](../261228-1-review.md)の補足。
2026 年 12 月 28 日、親 `d25135c5`、Diktor `a9da292`。
ここで「基準版」は上のコミット、「試作版」は別のコピーに [repl.patch](repl.patch) と同じ変更を加えたものを指す。

## 1. 手元の環境

- Linux x86_64、WSL2（`6.18.58.1-microsoft-standard-WSL2`）、AMD Ryzen 9 7950X、論理 32 コア、メモリ約 31 GiB、スワップなし
- OCaml 5.2.1、Dune 3.21.1、Menhir 20260209、Sedlex 3.7
- Rust と Cargo 1.100.1、LLVM 22.1.8、Clang と wasm-ld 23.1.7、Node 26.15.1、Python 3.14.10

この環境では LLVM 22 と 23 が共存する。
`llvm-config` と JIT のリンクには LLVM 22、C のビルドにはシステム側のツールを指定した。
以下は親リポジトリのルートから実行する。
導入先は環境に合わせる。

```sh
export LLVM_SYS_221_PREFIX=/usr/lib/llvm22
export PATH="/usr/lib/llvm22/bin:$PATH"
export KELEUT_CLANG=/usr/bin/clang
export KELEUT_AR=/usr/bin/llvm-ar
export KELEUT_WASM_LD=/usr/bin/wasm-ld
export KELEUT_DIKTOR="$PWD/diktor/_build/install/default/bin/diktor"
export KELEUT_FRONT_DIKTOR="$KELEUT_DIKTOR"
export KIR_DIKTOR="$KELEUT_DIKTOR"
```

## 2. 基準版のビルドと試験

| 範囲 | 結果 |
| --- | --- |
| Diktor | `dune build`、`dune runtest --force -j 6`、`dune build @runtest-via-ir --force -j 6` 成功。KIR 経由は 114 試験、除外 3 コマンド。`python3 tools/litcheck.py` も成功 |
| Rust のビルド | `cargo build --locked --release` と `cargo build --no-default-features` 成功。既定の release バイナリは `interp jit wasm` を報告 |
| 静的検査 | `cargo fmt --check` と `cargo clippy --all-targets -- -D warnings` 成功。Clippy は `--no-default-features` でも成功 |
| Rust の既定構成 | `cargo test --locked --no-fail-fast -- --test-threads=8` は 475 件成功、失敗 0、除外 2 |
| Rust の LLVM なし | 同じコマンドに `--no-default-features` を追加。427 件成功、失敗 0 |
| リリースビルドでの JIT | `cargo test --locked --release -p keleut-cli --test jit_cmd -- --test-threads=1` は 6 件成功。デバッグで除外される仮想メモリ上限と、翻訳の終了を待たずに終了する試験を含む |

Rust 側の実行場所は `rustkeleut/` である。
Diktor を使う任意の試験には上記 3 変数を渡した。
成功件数はテストハーネスが報告した件数で、条件次第で何もしない試験もこの件数に入る。
たとえば外部の KIR ディレクトリを追加で読む `KIR_CORPUS_DIR` は指定していない。
Diktor のビルドでは `parser.mly` の未使用モジュール、LLVM を外した構成では `keleut-llvm` の依存 `keleut-interp` が未使用という Cargo の警告が出た。

### 生成物と原典

- 親の `doc/sample.kel` と `diktor/test/sample/sample.kel`、Diktor と Rust の `prelude.kel` がそれぞれ一致した。
- [gen_tables.ml](../../../rustkeleut/crates/keleut-front/tools/gen_tables.ml) の手順で Menhir の表を一時ディレクトリへ出力し、`src/tables.rs` と `cmp` で一致を確認した。
  [mod tables](../../../rustkeleut/crates/keleut-front/src/lib.rs#L35) には `rustfmt::skip` があるため、単体で `rustfmt tables.rs` をかけると形が変わる。
- `diktor/test/sample/stubs.kel doc/sample.kel` の順に入力を渡すと、両処理系の型検査の出力は 68 行で一致した。
  生成した KIR は 10,725 バイトで一致し、5 経路とも `test` を 2 行出力して終了 0 だった。
  ここでは `???` を含む関数を網羅的に呼んでいない。

## 3. 差分試験と変換試験

`rustkeleut/` で実行した。
次の四つの比較では、期待値の書き換えや差分の登録を行っていない。

```sh
target/release/kconform extract-corpus --check
target/release/kconform expect conformance/kir-bad/*.t conformance/kir-fixtures/1.0/*.t conformance/frontend-depth/*.t
target/release/kconform kir-roundtrip
target/release/kconform --pairs dk,dk-ir,kf,ki,x-ir,kr-ki --jobs 6 ../diktor/test/*.t
```

| 検査 | 結果 |
| --- | --- |
| コーパスの再抽出 | 登録済みと一致 |
| `expect` | 8 試験、154 コマンド、差分 0 |
| KIR の往復 | 2,344 件中 1,071 件が対象で全件成功。別に固定標本 19 件も全件成功 |
| Diktor の Cram を 6 ペアで比較 | 114 試験、6,663 コマンド、39,978 回の期待値照合。未登録の差分 0、既知の差分 124、失敗 0。正規化前の期待値との差は 62 件、未使用の既知差分は 22 件 |

KIR 往復の対象外 1,273 件の内訳は、終了 1 が 1,164 件、2 が 105 件、4 が 2 件、64 が 2 件である。
すべてのソースが KIR に変換できる構成の試験ではない。
`kconform` の既知の差分は[登録表](../../../rustkeleut/conformance/known-diffs.toml)と[比較規則](../../../rustkeleut/conformance/README.md)に基づく。
登録は 80 項目ある（V213 が 37、V217 が 37、V215 が 4、V240 が 2）。
一つの項目が複数のペアに適用されるので、照合時の 124 件は異なる不具合の数ではない。
既知の差分の件数と、正規化前の不一致の件数も別の集計である。

### 後段を変えた試験

`conformance/effects/*.t`、`init/*.t`、`select/*.t`、`gc/*.t`、`recshow/*.t` の 6 試験、97 コマンドを選び、`--jobs 6` で次の順に 1 組ずつ実行した。
上の 6 ペアの比較に含まれない JIT と WasmGC の経路もここで調べた。

| `--extra` | `--pairs` | 期待値照合 | 正規化前の不一致 |
| --- | --- | ---: | ---: |
| なし | `dk,dk-ir,ki,kj,kt,ka=1,km=2,kw,x-ir,kr-ki,kr-kj,kr-kw` | 1,164 | 27 |
| `--gc-stress` | `ki,kj,ka=2,kr-ki,kr-kj,kr-km=1` | 582 | 0 |
| `--no-yield-prune` | `ki,kj,ka=2,kw,kr-ki,kr-kj,kr-km=1,kr-kw` | 776 | 0 |

三つとも差分、既知の差分、失敗はすべて 0 だった。
この比較の対象は選んだ試験とシードに限る。
`--gc-stress` は全割り当てで GC を起こす設定ではない。

### §18 の変換

```sh
python3 conformance/transform.py --impl "$KELEUT_DIKTOR" \
  --impl "$PWD/target/release/keleut run" --work "$(mktemp -d)" --jobs 6
```

変換を試したソースは 2,342 件で、オプションによる除外は 2 件。
各実装につき 9 種類で延べ 9,277 組を作り、変換前後ともに受理した 5,108 組で評価結果の差は 0 件だった。
文の入れ替えで片方だけ受理した組が 2 件ある。
§18.2 はこの変換で両方が受理されることを保証しない。
診断の既知の違いは `label` と `base` にそれぞれ 4 件あった。
これは一つの処理系の中で書き換えの前後を比べる試験である。

### 調査用の小例

ルートで `python3 doc/log/261228-1-review/verify.py` を実行する。
構文と型の拒否例も検査対象に含めた。
スクリプトが前提とする例の数と順番は、このレビューの対象版に合わせている。

- LangSpec の `keleut` ブロック 43 件で型検査と KIR 出力コマンドの終了状態と出力を比較した。
  受理した 38 件でバイナリ KIR が一致し、Diktor の直接実行、`--via-ir`、Rust のインタプリタ、`jit-only`、WasmGC の標準出力、標準エラー、終了状態が一致した。
  37 件は終了 0、穴に到達する 1 件は終了 3 だった。
  型検査で止まる 5 件は順番で 6、9、12、13、26 番目で、最初は `e1` などを使う説明用の断片である。
- README の例、[値の表示](thunk.kel)のファイル実行、[後始末](order.kel)、[短絡演算](tail.kel)、[集計](meter/main.kel)、[文字列の走査](slices.kel)、[パーサー](parser.kel)、[エフェクト付きパーサー](parser-effect.kel)を比較した。
  集計例では `--strict-exhaustive`、混在実行、`--gc-stress`、`--no-yield-prune`、WasmGC の配布物も確認した。
- [分割した入力](meter/stream.kel)では EOF、入力エラー、長さ 0、4,096、4,097、NUL、UTF-8 の途中で区切ったデータ、1 万個の断片を確認した。
  深さの上限 32 での KIR の実行と WasmGC の配布物も照合した。
  さらに各 5 バイトの入力 3 個について、4 か所の境界で分割するかどうかを選ぶ全 48 通りを作った。
  Python でバイト列から計算した合計、最初の異常位置と断片ごとの要求回数を 5 経路の結果と比べ、すべて一致した。
- [設計の実験](design.md)の宣言順、再帰群、`with_timeout` のほか、import 順の入れ替え、`Option[Never]` の網羅性と操作節の例を検査した。
  `with_timeout` と、`spawn` に渡す関数 6 通りは型検査だけである。
- [浮動小数の比較](library/ordered.kel)では負の無限大、−1、−0、+0、最小正の非正規数、1、正の無限大、NaN とその符号反転を用いた。
  9 個から作る 81 組の比較演算の結果と 729 組の `<=` の推移律を確認した。
  この試験は特定のキーの規則を例示するもので、すべての浮動小数に対する証明ではない。
- [ライブラリ](library/main.kel)の明示的な import、長さ 0 の可変配列を作るときの初期値の評価、`Array[Never]` の初期値を穴にしたときの終了 3 を確認した。
- 対話実行では、宣言後に `:type` の結果が変わる例と、`Print` しか宣言しないプレリュードでの既知の違い V253 も照合した。

## 4. 性能の測定

別の大きな試験が走っていない時間に測った。
すべて手元の 1 台の結果である。
毎回別プロセスを起動しており、短い処理には起動時間が強く効く。

### 4.1 処理系と末尾 `resume`

[ベンチマーク](../../../rustkeleut/bench/README.md) から 7 本を選び、`gen` の操作節だけ変えた `gen_t` を加えた。
入力を Diktor であらかじめ KIR にし、設定ごとに 1 回捨てた後、各設定を順に回して 5 回ずつ測った。
以下は経過時間の中央値をミリ秒に丸めたもの。
KIR の読み込み、実行時の JIT コンパイル、Wasm への変換と Node の起動は各設定に含まれる。
ソースの型検査や KIR の生成は含まれない。

| プログラム | インタプリタ `ki` | `jit-only` `kj` | 既定 `kd` | WasmGC `kw` |
| --- | ---: | ---: | ---: | ---: |
| `hello` | 10 | 37 | 10 | 40 |
| `tail32` | 983 | 116 | 91 | 92 |
| `records` | 752 | 386 | 283 | 267 |
| `strings` | 495 | 244 | 191 | 146 |
| `tailresume` | 654 | 396 | 330 | 163 |
| `gen` | 529 | 564 | 482 | 154 |
| `gen_t` | 142 | 154 | 85 | 56 |
| `gdepth10` | 44 | 116 | 45 | 85 |

測定した 160 回はすべて終了 0 で、各プログラムの出力はランナーの比較で一致した。
`gen` と `gen_t` の差は、[gen.kel](../../../rustkeleut/bench/programs/gen.kel) の `let u = resume(()); u` を `resume(())` にする 1 か所である。
二つとも出力は `498503` だった。
KIR の操作節は前者が G、後者が T になった。
既定設定の 5 回の範囲は前者が 478.5〜513.5 ms、後者が 81.4〜85.7 ms だった。
別に `KELEUT_GC_STATS=1 KELEUT_JIT_STATS=1` を付けた既定設定の各 1 回では、GC は 3 回と 0 回、ネイティブスタック使用量の報告は 1,454,759 バイトと 247 バイトだった。
実行中にコンパイルされた関数の数も 3 と 2 で異なる。
時間差を一つの命令の単価に読み替えることはできない。

別に `verify.py` は両方の KIR を Diktor で作り、深さの上限を 32 にして `diktor --run-ir` と Rust のインタプリタ、`jit-only`、WasmGC で実行する。
前者はすべて標準出力が空、標準エラーに上限超過を出して終了 3、後者はすべて `498503` と改行だけを出力して終了 0 だった。

次は `rustkeleut/` から再実行する例である。
作業用ディレクトリにランナーをコピーするのは、登録済みのベンチマークに手を入れず、同じ条件で `gen_t` を測るためである。

```sh
b=$(mktemp -d)
mkdir "$b/programs"
cp bench/run.py "$b/"
cp bench/programs/*.kel "$b/programs/"
sed 's/let u = resume(()); u/resume(())/' bench/programs/gen.kel > "$b/programs/gen_t.kel"
python3 "$b/run.py" --diktor "$KELEUT_DIKTOR" --keleut "$PWD/target/release/keleut" \
  --configs ki,kj,kd,kw --bench hello,tail32,records,strings,tailresume,gen,gen_t,gdepth10 \
  --repeat 5 --warmup 1 --interleave --json "$b/results.json"
```

### 4.2 残りの文字列を切り出す費用

親のルートから `python3 doc/log/261228-1-review/measure.py` で再実行できる。
[slices.kel](slices.kel) の二つのループを個別に呼び出す KIR を作り、RustKeleut のインタプリタで実行した。
各長さで、どちらも入力と同じ個数の `"."` を数えた。
最初の 1 回だけ GC 統計を取り、次の 7 回は測る順を交互に入れ替え、経過時間の中央値を載せた。

| 入力のバイト数 | 残りを切り出す時間 | GC 回数 | 位置を持つ時間 | GC 回数 |
| ---: | ---: | ---: | ---: | ---: |
| 4,096 | 14.75 ms | 1 | 10.50 ms | 0 |
| 8,192 | 21.92 ms | 4 | 10.94 ms | 0 |
| 16,384 | 23.42 ms | 16 | 12.17 ms | 0 |
| 32,768 | 32.66 ms | 64 | 13.83 ms | 0 |

位置を持つ版も、照合する 1 バイトの文字列は毎回作る。
GC が 0 回であることから、割り当ても 0 回とは言えない。
実験の目的は、パーサーの返り値に残りの文字列を毎回入れるかを判断することにある。

## 5. REPL の修正案の検証

[差分](repl.patch) は 7 ファイル、追加 82 行、削除 8 行である。
親の基準版で `git apply --check` が成功した。
別途 `git archive` で基準版を取り出して差分を適用し、試験を実行したコピーと `rustkeleut/` 以下が一致することを確認した（ビルド出力を除く）。
適用後の `git apply --reverse --check` も成功した。

| 試作版の検査 | 結果 |
| --- | --- |
| `cargo fmt --check`、Clippy | 成功。Clippy は既定と `--no-default-features` の両方で `--all-targets -- -D warnings` を指定 |
| `cargo test --locked -p keleut-cli --test repl_cmd` | 既定と `--no-default-features` の両方で各 36 件成功。追加した 3 件と Diktor とのコーパス比較を含む |
| `cargo test --locked -p keleut-rt -p keleut-interp` | 43 件成功 |
| `cargo test --locked --release --no-fail-fast -- --test-threads=3` | 480 件成功、失敗 0、除外 0 |
| `verify.py --candidate` | `thunk.kel` と複数の束縛を一度に入力する例が、通常、`--gc-stress`、`--no-yield-prune` で Diktor と一致 |

最初に `--test-threads=6` でリリース構成を試したときは、479 件成功、1 件失敗だった。
[6 段の return 節を伴う再帰](../../../rustkeleut/crates/keleut-cli/tests/wasm_cmd.rs#L1323)で Node がシグナル 9 で終了した。
別のワークスペースの試験などを同じ時間帯に実行していた。
この記録だけからシグナルの原因は特定できない。
同じコードでこの 1 件を単独で再実行すると成功し、51.23 秒、最大常駐メモリの報告は 5,789,248 KiB だった。
その後、ほかの大きな試験と時間を分けてワークスペース全体を再実行した結果が表の 480 件である。

修正案を再検査するには、§1 の変数を設定して基準版の Diktor と RustKeleut をビルドした後、親のルートから次を実行する。
この手順は手元の実装ファイルを書き換えない。

```sh
trial=$(mktemp -d)
change="$PWD/doc/log/261228-1-review/repl.patch"
git archive d25135c5 rustkeleut doc/IRSpec.md doc/LangSpec.md doc/sample.kel | tar -x -C "$trial"
mkdir -p "$trial/diktor"
git -C diktor archive a9da292 bin lib test tools | tar -x -C "$trial/diktor"
(
  set -e
  cd "$trial"
  git apply --check "$change"
  git apply "$change"
  cd rustkeleut
  cargo build --release --locked
  cargo test --release --locked --no-fail-fast -- --test-threads=3
)
python3 doc/log/261228-1-review/verify.py --candidate "$trial/rustkeleut/target/release/keleut"
```

`--candidate` は未解決の辞書を扱う二つの対話例のみに適用される。
ほかの例では基準版を使う。
基準版の REPL が異常終了する入力は、通常の `verify.py` では対話実行しない。

## 6. 検証の範囲

- 今回は手元での調査であり、リモートの CI は起動していない。
  全シード、`--suite all` と `--suite depth` の全ペアを網羅した結果は今回の件数に含めていない。
  [前回の実施記録 §11](../261226-3-record.md#L879) には、親 `4e00e6fe` と Diktor `a9da292` で 33 ジョブが成功したとある。
  `git diff --name-only 4e00e6fe d25135c5` で確認できる変更は、その実施記録だけである。
- 試験結果は対象版とここに挙げた入力についての記録である。
  共有する構文解析表、型検査の設計、LIR、ランタイムのため、複数の経路が同じ誤りを含む可能性は残る。
- 性能の測定から、ほかのマシンや長時間動くアプリケーションの速度は予測できない。
  また、今回の試作には標準入力を提供するホスト、並行処理のスケジューラ、ネイティブ AOT の実装を含めていない。
