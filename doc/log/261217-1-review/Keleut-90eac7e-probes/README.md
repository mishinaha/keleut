# Keleut 90eac7e のレビュー用再現例

2026年12月16日。対象は [Keleut](https://github.com/mishinaha/keleut/tree/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00) と [Diktor](https://github.com/mishinaha/diktor/tree/cf77e08f279a6ec99b1991650412f174f620aeed)。リポジトリのソース一式やバイナリは含まない。報告書 `Keleut-90eac7e-review.md` にある例は、特記しない限り `cases/` の中にある。失敗例も観測対象なので、プログラムの終了1、2、3、70はそれぞれ結果の一部である。

## すぐ読める記録

- `runs.jsonl` は起点62ファイル、読み込み専用3ファイルの個別例。各行の `file` と `mode` で選ぶ。通常の5経路では `code` は終了コード、`stdout` と `stderr` は各出力を表す。`kir` は二つの処理系が出力したバイナリの比較と SHA-256、`kir-lines` はテキスト表現からの抜粋である。`*-kir-2` と `*-kir-3` は深さ上限2、3での実行を指す。
- `matrix.jsonl` は4ラベル全順列を5系列。`source` はプログラム、`results` の各配列は終了コード、標準出力、標準エラーの順。`eqxy.kel` と `eqyx.kel` がこの試験の最小例にあたる。
- `effects.jsonl` は125プログラムと5経路の記録。`results` は終了コードと標準出力・標準エラーを合わせた列。`tiers.jsonl` は同じ `id` に対する再試験で、`equal` は保存済みの Diktor 構文木評価と6通りすべてが一致したかを表す。
- `wide.jsonl` と `handlers.jsonl` は10,000と10,001の比較。`node-validate` の `code` は Node プロセスの終了コードであり、合否は `out` の `true` か `false` で読む。`whole=false` は先頭要素だけを比較する対照である。
- `sample.jsonl` と `bench.jsonl` は付属例の照合結果。`limits.jsonl` はメモリ制限を変えた実験で、各行は対象、仮想メモリ上限（KiB）、バイナリ、終了コード、標準出力、標準エラーの順である。
- `memory/` に型検査のメモリ実験と計測専用の差分、`logs/` に既存のテストランナーの記録を収めた。ホスト固有の作業場所は `<work>` 等に置き換えた。`conform.log` は当初の Node の版の不一致を含み、`recheck.log` はその差を含め未登録差が出た全9ファイルの再実行である。`dune-result.txt` は各手順の終了状態、`dune-ir.log` は KIR 経由の試験の出力である。

## 準備

Linux x86-64、Python 3、Rust 1.98.0、LLVM 22.1.8、Node 26.9.0、OCaml 5.3、Dune 3.17.2 で調べた。コマンドは Bash 用。依存関係を導入した後、展開先のこの README があるディレクトリで、リポジトリの場所を指定する。通常のビルド場所を使う想定である。

```bash
export KELEUT=/absolute/path/to/keleut
export K="$KELEUT/rustkeleut/target/release/keleut"
export D="$KELEUT/diktor/_build/install/default/bin/diktor"
export KELEUT_DIKTOR="$D"
export PROBES="$PWD"
export OUT="$(mktemp -d)"
printf '%s\n' "$OUT"
git -C "$KELEUT" rev-parse HEAD
git -C "$KELEUT" submodule status
(cd "$KELEUT/diktor" && dune build @install)
(cd "$KELEUT/rustkeleut" && cargo build --release --locked)
"$K" --version
node --version
```

## 最小例

下記のうち拒否される入力も続けて実行できるよう、各行を個別に実行する。

```bash
"$K" run --backend interp cases/eqxy.kel
"$K" run --backend interp cases/eqyx.kel
"$D" cases/ghost7.kel
"$D" cases/import_ghost7.kel
"$K" check cases/display1.kel
"$K" check cases/display2.kel
"$K" run --backend interp cases/order.kel
"$K" run --backend jit --tier jit-only --gc-stress cases/unwind.kel
"$K" run --backend wasm cases/ref_fold.kel
```

## 記録の再作成

生成物は `OUT` に置く。元の観測値には上書きしない。特に `matrix.py` はカレントディレクトリに `matrix.jsonl` を書く。`tiers.py` は同梱の `effects.jsonl` に記録された入力と基準結果を使う。`wide.py` と `handlers.py` の大きなソースとビルド生成物は一時ディレクトリで作る。

```bash
python3 "$PROBES/run.py" > "$OUT/runs.jsonl"
(cd "$OUT" && python3 "$PROBES/matrix.py" > matrix.log)
python3 "$PROBES/effects.py" > "$OUT/effects.jsonl"
python3 "$PROBES/tiers.py" > "$OUT/tiers.jsonl"
python3 "$PROBES/wide.py" > "$OUT/wide.jsonl"
python3 "$PROBES/handlers.py" > "$OUT/handlers.jsonl"
python3 "$PROBES/sample.py" > "$OUT/sample.jsonl"
(cd "$KELEUT/rustkeleut" && python3 "$PROBES/bench.py") > "$OUT/bench.jsonl"
```

## メモリ実験

`memory/quad2.py` は作業ディレクトリに `q*.kel` を作る。各行は N、入力種別、コマンド、`wait4` の状態、最大常駐メモリ（KiB）、経過秒、CPU 秒の順である。`one` は一関数、`split` はトップレベルに分割、`control` は関数をその場で呼んだ場合。`memory/count-patch.sh` は Rust のフロントエンドの一時コピーにだけ計数器を付ける。通常版の測定と計数用バイナリでの測定は別である。`patch` と `rustc` が必要になる。

```bash
mkdir "$OUT/rss"
for i in 1 2 3
do
  (cd "$OUT/rss" && python3 "$PROBES/memory/quad2.py") > "$OUT/quad$i.log"
done
python3 "$PROBES/memory/gen-rows.py" "$OUT/rows"
(cd "$OUT/rows" && bash "$PROBES/memory/count-patch.sh" "$KELEUT" qone{500,1000,2000,3000}.kel qsplit3000.kel qcontrol3000.kel) > "$OUT/counts.log"
```

次は別のビルドを用意する場合だけ使う。`limits.py` は対象版のテストが作る `eq_cancel_source` を使用し、子プロセスの仮想メモリ上限だけを変更する。上限と失敗箇所の対応は環境に依存する。

```bash
(cd "$KELEUT/rustkeleut" && cargo build --release --locked --no-default-features --target-dir "$OUT/no-llvm")
export K_NO_LLVM="$OUT/no-llvm/release/keleut"
python3 "$PROBES/limits.py" > "$OUT/limits.jsonl"
```

## 既存の試験

以下は独立のコマンドである。環境によって失敗する項目の詳細は報告書第6節にある。`kconform` の `--suite all` では構成を7組に絞った。`logs/recheck.list` は `rustkeleut` からの相対パスである。

```bash
(cd "$KELEUT/diktor" && dune runtest && dune build @runtest-via-ir)
cd "$KELEUT/rustkeleut"
cargo test --release --locked --no-fail-fast -- --test-threads=4
cargo test --release --locked --no-default-features --target-dir "$OUT/no-llvm" --no-fail-fast -- --test-threads=2
target/release/kconform extract-corpus --check
target/release/kconform kir-roundtrip
target/release/kconform expect conformance/kir-bad/*.t conformance/kir-fixtures/1.0/*.t conformance/frontend-depth/*.t
target/release/kconform --pairs dk-ir,kr-ki,kr-kj,kr-kw --suite depth --jobs 4
target/release/kconform --pairs dk,dk-ir,kf,kr-ki,kr-kj,kr-kw,x-ir --suite all --jobs 5
mapfile -t cases < "$PROBES/logs/recheck.list"
target/release/kconform --pairs dk,dk-ir,kf,kr-ki,kr-kj,kr-kw,x-ir --jobs 5 "${cases[@]}"
```

