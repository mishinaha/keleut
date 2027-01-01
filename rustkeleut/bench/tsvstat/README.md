# tsvstat の性能を測る

[最初の性能比較](../../../examples/tsvstat-perf.md)と[入力と集計を改善した後の測定](../../../examples/tsvstat-fast.md)では、[run.py](run.py) で各コマンドを起動した。
[集計の規則](../../../examples/tsvstat.md)を変えたときは、時間を比べる前に 4 言語の結果が一致するか確かめる。

## 実行する

リポジトリの直下で、[開発環境](../../../doc/Development.md#開発環境)を用意する。
全方式を測るには x86_64 Linux、静的リンク用の glibc、C コンパイラ、Python 3.11 以降、OCaml 5 の `ocamlopt`、Rust、LLVM JIT 付きの `keleut`、Node 26.9.0 以降を使う。
[配布物を作る処理](../tsvstat_dist.py)を共用するので、単一ファイル版と WasmGC 版をあらかじめ作る必要はない。

```sh
(cd diktor && dune build)
(cd rustkeleut && cargo build --locked --release)
bench=rustkeleut/bench/tsvstat
dk=diktor/_build/install/default/bin/diktor
python3 -B "$bench/test_run.py"
python3 "$bench/run.py" --diktor "$dk" --check-only
```

`--diktor` を指定すると、RustKeleut と Diktor が生成する KIR をバイト単位で比較し、Diktor でも KIR を実行して検査する。
Diktor の実行時間は比較に含めない。
表の `ocaml` は [OCaml で書いた集計プログラム](tsvstat.ml)を指す。

短時間で試すには、実行方法、入力、回数を絞る。
たとえば次のコマンドは KIR、Python、OCaml、Rust で索引を 3 回ずつ集計する。

```sh
python3 "$bench/run.py" --modes kir,python,ocaml,rust --cases index --repeat 3 --gc-repeat 0
```

全方式を測るときと、入力処理を段階ごとに測るときは、次のコマンドを順に実行する。
`--out` にはまだ存在しないディレクトリを指定する。
指定しなければ結果は端末にだけ表示する。

```sh
work=$(mktemp -d)
python3 "$bench/run.py" --diktor "$dk" --out "$work/full"
python3 "$bench/run.py" --modes kir --stages --cases mixed,large,ascii,utf8,numbers,wide,long \
  --out "$work/stages"
```

`--stages` を指定すると、[stages.kel](stages.kel) から作った 1 個の KIR に、どこまで処理するかを引数で渡す。
`bytes` はバイト数、`decode` は改行を含めた Unicode スカラー値の個数、`lines` は行数、`split` は各行をタブで分割したフィールド数の合計を出力する。
`offsets` は最初の行で列数を調べ、残りの行では `String.split_byte_offsets` でフィールドの終端を同じ可変配列に記録する。
`split` と `offsets` はどちらもヘッダーと列数の合わない行を含めた全フィールド数を出力する。
スクリプトは入力から各個数を求め、毎回の出力と照合する。
`help` は入力を読まないので、段階ごとの測定を省く。

## 改善の途中の版を測る

行の読み取りを変えてから 3 回目の測定まで、RustKeleut と Diktor の実装は同じである。
`5dcb0dbc` でビルドした実行ファイルを用意すれば、標準ライブラリ、集計例、測定プログラムを入れ替えて比較できる。
次の例では、作業ツリーのファイルを変更せず、各版を一時ディレクトリに展開する。

```sh
set -eu
work=$(mktemp -d)
for rev in 49e48779 b85d1334 5dcb0dbc
do
  mkdir "$work/$rev"
  git archive "$rev" lib examples/tsvstat.kel rustkeleut/bench rustkeleut/conformance/corpus/index.tsv |
    tar -x -C "$work/$rev"
  python3 -B "$work/$rev/rustkeleut/bench/tsvstat/run.py" \
    --keleut rustkeleut/target/release/keleut --diktor diktor/_build/install/default/bin/diktor \
    --modes kir --stages --cases mixed,large,ascii,utf8,numbers,wide,long --out "$work/$rev/result"
done
```

最初の版には `offsets` がない。
[入力のハッシュ](270101-fast/stages.json)を確認してから、各版の `result/summary.csv` で同じ入力、同じ処理の行を比べる。

## 実行方法

| 名前 | 起動するプログラム |
| --- | --- |
| `kel` | `keleut run --import-path lib examples/tsvstat.kel` |
| `kir` | `keleut run tsvstat.kir` |
| `jit` | `keleut run --tier jit-only tsvstat.kir` |
| `interp` | `keleut run --backend interp tsvstat.kir` |
| `static` | [単一ファイル版](../tsvstat_embed.rs)。KIR とインタプリタを静的にリンクした試作 |
| `wasm` | `node main.mjs`。変換済みの WasmGC 版を直接起動する |
| `python` | スクリプトを実行した Python で [tsvstat.py](tsvstat.py) を起動する |
| `ocaml` | `ocamlopt -O3` で [tsvstat.ml](tsvstat.ml) をコンパイルした実行ファイル |
| `rust` | `rustc --edition=2024 -O` で [tsvstat.rs](tsvstat.rs) をコンパイルした実行ファイル |

`kel` と `kir` では指定した `keleut` の[既定の実行方式](../../../doc/CLI.md#実行方式を選ぶ)を使う。
LLVM なしのビルドで試すときは `--keleut` でそのパスを指定し、`--modes` から `jit` を外す。
入力の検査には Rust 版を使うので、`rust` を測定対象から外した場合もビルドする。

## 集計の正しさを確かめる

[配布物の試験](../tsvstat_dist.py) 9 件に [境界例](inputs.py) 10 件を加え、標準出力、標準エラー、終了コードを検査する。
標準入力を読めない場合は、接続していない Unix ドメインソケットを渡す。
ディレクトリを渡す方法だと、CPython がプログラムを実行する前に終了するためである。

測定中も予備実行から GC の記録を取る回まで、出力を毎回比較し、差があれば中止する。
`help` と `empty` には固定の期待値がある。
`index` の期待値は索引から独立の手順で求め、生成した TSV は上の試験を通った Rust 版の出力と照合する。
入力名とデータの作り方は [inputs.py](inputs.py) で確認できる。

## 測定値を読む

[measure.c](measure.c) は `fork` の直前と `wait4` から戻った直後に `CLOCK_MONOTONIC` を読む。
標準入力には作成済みのファイルを渡し、標準出力は一時ファイルに向ける。
実行環境には `PATH` と `LC_ALL=C.UTF-8`、GC を測る回には記録用の設定も渡す。
集計に含めるのはコマンドの起動から終了までで、入力の生成、事前のビルド、出力の比較、記録の解析は含めない。

各入力で各方式を 1 回ずつ予備実行し、次の周から毎周、最初に実行した方式を末尾に回す。
毎回新しいプロセスで実行するので、前のプロセスが JIT で翻訳したコードは引き継がない。
OS のファイルキャッシュは消去しない。

| 出力ファイル | 内容 |
| --- | --- |
| `environment.json` | 処理系の版、CPU、測定日時、実行条件、入力ごとの SHA-256 |
| `runs.csv` | 予備実行を除く各回の値。`kind` 列の `run` は通常の実行、`gc` は GC 統計を有効にした実行。`run` 列はそれぞれの通し番号 |
| `summary.csv` | 入力と実行方法ごとの集計。時間の単位は ms、メモリの単位は MiB |

[最初の測定](270101/)と[改善後の測定](270101-fast/)では、全方式の `summary.csv` と `environment.json` をそのまま保存した。
段階別の測定の同じ 2 ファイルは `stages.csv`、`stages.json` とした。
改善の途中でも 2 回同じ方法で測り、行の読み取りを変えた時点の集計と環境を `first.csv`、`first.json`、欄の終点を記録するようにした時点を `second.csv`、`second.json` に保存した。
`heap.csv` は[確保量を調べる実験](#keleut-のヒープで確保した量を別に調べる)で作った。

[起動時間の追加測定](270101-fast/startup.csv)では、`run.py` の `measure` に次の 5 通りの `keleut run tsvstat.kir` を渡した。
`kir_bytes` は実行した KIR ファイルのバイト数である。
`help` と `empty` は 27 回、`index` は 9 回ずつ測り、GC の統計は取らなかった。

| `mode` | `keleut` の版 | 集計例と標準ライブラリの版 |
| --- | --- | --- |
| `old` | `32dbae88` | `32dbae88` |
| `base` | `5dcb0dbc` | `32dbae88` |
| `first` | `5dcb0dbc` | `49e48779` |
| `second` | `5dcb0dbc` | `b85d1334` |
| `final` | `5dcb0dbc` | `5dcb0dbc` |

- `runs.csv` の `wall_ns` は経過時間（ns）、`user_us` と `sys_us` はユーザーとカーネルの CPU 時間（µs）である。
  `gc_ns` は各処理系で得た時間を ns に換算した値で、元の計測精度は処理系によって異なる。
- `summary.csv` の `ms` は経過時間の中央値、`p10_ms` と `p90_ms` は最小値と最大値を両端とした線形補間による 10、90 パーセンタイルである。
  `mib_s` はヘッダーも含む入力全体のバイト数を 1,048,576 で割り、さらに中央値の秒数で割った値である。
  0 バイトの入力は空欄にする。
- **最大 RSS** は各プロセスが同時に物理メモリ上に保持したページの最大量で、共有ライブラリのページも含む。
  小さな C プログラムから各コマンドを起動して、計測を管理する Python のメモリ量が `fork` 時に測定値に混ざるのを避ける。
  Linux の `wait4` が返す `ru_maxrss` を KiB で記録し、`rss_mib` に各回の中央値、`peak_mib` に最大値を MiB で書く。
- `gc_ms` と `traced_ms` は GC を記録した回での、回収時間の合計とコマンドの経過時間の中央値である。
  `gc_pct` には各回の回収時間をその回の経過時間で割った百分率の中央値を書く。
  `events` と `major_slices` は次の表で数えた回数の中央値で、測っていない欄は空欄にする。

## GC の時間を測る

通常の測定を終えてから GC の記録を取る。
計測のための出力や追加メモリは通常の時間と最大 RSS に含めない。
処理系によって記録できる区間が異なるため、回数や時間は各処理系の中で比較する。

| 対象 | 時間と回数の求め方 |
| --- | --- |
| Keleut の JIT とインタプリタ | `KELEUT_GC_STATS=1` で [マークとスイープ](../../crates/keleut-rt/src/gc.rs)を含む回収の累計時間と回数を読む。時間は 1 ms 単位に丸められる。途中で中断した GC があれば測定を止める |
| WasmGC | `node --trace-gc-nvp` の `pause` を合計する。`events` はプロセス内の V8 が記録した停止の件数である。並行処理に使った CPU 時間は含めず、複数の実行環境で停止が重なれば重複して数える |
| CPython | [gc_python.py](gc_python.py) で集計プログラムの `main` の実行中だけ `gc.callbacks` に開始と終了を記録する。循環参照を調べる GC が対象で、参照カウントによる解放時間は含めない |
| OCaml | `OCAML_RUNTIME_EVENTS_START=1` で記録を保存し、[gc_events.ml](gc_events.ml) で `minor`、`major`、`compact` で始まる区間の和集合を求める。`events` はマイナー GC の回数、`major_slices` はメジャー GC の作業を分割して実行した回数である。イベントの上書きや対応の欠落はエラーにする |
| Rust | この実装にはトレース式の GC がない。所有権に基づく解放の費用は通常の実行時間に含む |

## Keleut のヒープで確保した量を別に調べる

通常のビルドで出す GC 統計の「持っているワード」は、終了時にヒープが保持する領域である。
同じ場所を何度も使ったときの累計を調べるには、[Heap::since_gc](../../crates/keleut-rt/src/heap.rs) が返すワード数を使う。
スイープごとにカウンタを 0 に戻す直前の値を取り、最後の GC から終了までの分も足す。
1 ワードは 8 バイトで、小さいオブジェクトは割り当てたセルの大きさで数える。
JIT の機械語、実行スタック、ヒープの管理表などは含まない。

次の例は、改善後のソースを一時ディレクトリに展開し、そこでだけ記録用の出力を加える。
このビルドでは時間や最大 RSS を測らない。
`heap` 行の 2 列目が前回からの確保量、3 列目が回収直後に生きている量、`tail` 行の 2 列目が終了までの残りである。
中断した GC が 0 回で、`heap` の行数が GC の回数と等しい場合に使う。

```sh
tmp=$(mktemp -d)
git archive 5dcb0dbc rustkeleut lib examples/tsvstat.kel | tar -x -C "$tmp"
(
  set -eu
  cd "$tmp"
  sed -i '
    /^        swept += heap.sweep().scanned;$/c\
        let words = heap.since_gc();\
        let sweep = heap.sweep();\
        eprintln!("heap {words} {}", sweep.live_words);\
        swept += sweep.scanned;
    /^    pub fn gc_stats(&self) -> String {$/a\
        eprintln!("tail {}", self.heap.since_gc());
  ' rustkeleut/crates/keleut-rt/src/gc.rs
  (cd rustkeleut && cargo build --locked --release -p keleut-cli)
  k=rustkeleut/target/release/keleut
  cp rustkeleut/bench/tsvstat/stages.kel .
  "$k" emit-kir --import-path lib -o stages.kir stages.kel
  "$k" emit-kir --import-path lib -o tsvstat.kir examples/tsvstat.kel
  PYTHONPATH=rustkeleut/bench:rustkeleut/bench/tsvstat python3 -B -c \
    'from pathlib import Path; from inputs import generate; generate("mixed", Path("data.tsv"))'
  for stage in bytes decode lines split offsets kir
  do
    if [ "$stage" = kir ]; then set -- tsvstat.kir; else set -- stages.kir -- "$stage"; fi
    KELEUT_GC_STATS=1 "$k" run "$@" < data.tsv > "$stage.out" 2> "$stage.log"
    awk -v name="$stage" '
      /^heap / { n++; if ($3 > live) live = $3 }
      /^heap |^tail / { words += $2 }
      /^keleut: gc: GC / && $4 == n + 0 && /中断した GC 0$/ { ok = 1 }
      END {
        if (!ok) exit 1
        printf "%s  %.3f MiB  GC %d  %s KiB\n", name, words / 131072, n,
               n ? sprintf("%.3f", live / 128) : "-"
      }' "$stage.log"
  done
)
```

最後の列は各回収直後の生存量の最大値である。
回収がなかった場合は `-` とする。
入力を替えるには `generate` の `"mixed"` を `"large"` などに替える。

[最初の記録](270101/heap.csv)と[改善後の記録](270101-fast/heap.csv)には各 3 回で一致した値を 1 行にまとめた。
後者には `step` 列を加えた。`first` は `49e48779`、`second` は `b85d1334`、`final` は `5dcb0dbc` のソースを使う。
3 版で処理系のコードは同じなので、上でビルドした `keleut` に各版の KIR を渡せる。
変更前は `74b14e1c` で処理系からビルドする。変更前と `first` の測定項目に `offsets` はない。

`allocated_bytes` は累計の確保量、`tail_bytes` はそのうち最後の GC から終了までの分、`max_live_bytes` は各回収直後の生存量の最大値である。
いずれも単位はバイトである。
