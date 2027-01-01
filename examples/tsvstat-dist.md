# tsvstat の配布方法を選ぶ

[tsvstat](tsvstat.md) を受け取る人が KIR 1.3 の機能に対応した処理系を使っていれば、`tsvstat.kir` を 1 個渡せばよい。
Node 26.9.0 以降がある環境には `keleut build --target wasm` が作るディレクトリを渡せる。
どちらもない x86_64 Linux では、インタプリタに KIR を埋め込んだ実行ファイル 1 個で集計できた。

| 配布先での用途や条件 | 渡すもの | ファイル数 | 展開後の合計（バイト） | tar.gz（バイト） |
| --- | --- | ---: | ---: | ---: |
| 集計の仕方を変更する | `tsvstat.kel` と `lib/std/` の 7 ファイル | 8 | 48,550 | 12,477 |
| 対応する `keleut` か Diktor がある | `tsvstat.kir` | 1 | 35,528 | 11,848 |
| Node 26.9.0 以降がある | WasmGC の配布物 | 4 | 237,458 | 76,218 |
| 複数の KIR を同じ処理系で実行したい | LLVM JIT を外した `keleut`、KIR、起動用の `run` | 3 | 6,152,546 | 2,367,321 |
| x86_64 Linux でこのコマンドだけを使う | KIR を埋め込んだ `tsvstat`（試作） | 1 | 2,361,840 | 1,045,568 |

表の容量と後述の実測値は KIR 1.2 当時の記録で、容量は渡すファイルだけを数えた。
[入力と集計を改善した後の測定](tsvstat-fast.md#互換性と検査)に、KIR 1.3 のファイルサイズと配布物の検査結果を記した。
最後の 2 通りは今回の実験で作った。
現在の `keleut build` が出力するのは WasmGC の配布物である。
全形式を一度に作るには[測定手順](#測定を再現する)のスクリプトを使う。

ソースと KIR の圧縮後の差は 629 バイトしかない。
KIR を選ぶ利点は、ライブラリを探す手間を省けて、起動のたびにソースを型検査せずに済むことにある。

## KIR を渡す

[ビルド](../README.md#最初のプログラムを動かす)を済ませ、リポジトリの直下で次のように実行する。
出力には標準環境と、プログラムが直接または間接に読み込むモジュールの定義も入る。

```sh
k="$PWD/rustkeleut/target/release/keleut"
input="$PWD/rustkeleut/conformance/corpus/index.tsv"
out=$(mktemp -d)
"$k" emit-kir --import-path lib -o "$out/tsvstat.kir" examples/tsvstat.kel
```

受け取った側では、手元の `keleut` でまず `kir verify` が成功するか確かめる。
引数の前に `--` を置くと `--help` が `tsvstat` に届く。

```sh
"$k" kir verify "$out/tsvstat.kir"
"$k" run "$out/tsvstat.kir" -- --help
"$k" run "$out/tsvstat.kir" < "$input"
```

Diktor なら `diktor --run-ir "$out/tsvstat.kir" < "$input"` で同じ集計ができる。
両処理系に同じ相対パスでソースを渡すと、生成した KIR もバイト単位で一致した。

現在の `tsvstat.kir` を `keleut kir dis` でテキストにすると、先頭に `(kir 1 3 7)` と出る。
行単位の入力に使う `extern text` が必須になったため、KIR 1.2 当時の RustKeleut（`32dbae88`）と Diktor（`9e8a784`）はどちらも `0x00000007` を処理できず、実行前に 65 で終了した。

配布実験当時の KIR の先頭は `(kir 1 2 3)` だった。
[IRSpec §14](../doc/IRSpec.md#14-バージョン) の必須機能ビット 0（`extern std`）と 1（`extern cli`）を使う。
KIR 1.1 当時の RustKeleut（`0666ce9f`）と Diktor（`64cc3c7`）は、どちらも `0x00000003` を処理できず、実行前に 65 で終了した。
新旧の `keleut --version` はどちらも `0.1.0` と表示するので、処理系の版番号だけでは見分けられない。

## Node がある環境に渡す

先ほどの KIR を WasmGC に変換し、出力先のディレクトリを丸ごと移す。
作成後は `keleut` も `tsvstat.kir` もいらない。
`run` が `/bin/sh`、`dirname`、PATH 上の `node` を使う。

```sh
"$k" build --target wasm -o "$out/tsvstat-wasm" "$out/tsvstat.kir"
"$out/tsvstat-wasm/run" --help
"$out/tsvstat-wasm/run" < "$input"
```

- `program.wasm`、`rt.wasm`、`main.mjs`、`run` の 4 ファイルを一緒に置く。
  `rt.wasm` を外すと 70 で終了した。
  別の場所からリンクを張る場合はディレクトリを指定する。
  `run` だけにリンクを張ると、リンクの隣で `main.mjs` を探して失敗した。
- `run --help` は成功する。
  `run -- --help` では `--` も引数に入るので、使い方を標準エラーに出力して 64 で終了する。
- シェルがない環境では `node "$out/tsvstat-wasm/main.mjs" --help` として起動できる。
  ただし [Node が閉じた記述子を開き直す](../doc/CLI.md#wasmgc-で実行配布する)ため、閉じた標準入力を空入力と区別できない。
  標準入力を閉じて試すと、`run` は 1 行目の読み取り失敗を報告して 74 を返し、直接起動は 0 行の集計を出力して 0 を返した。

### 仮想アドレス空間に上限がある場合

Linux の `RLIMIT_AS` を変えて[適合試験の索引](../rustkeleut/conformance/corpus/index.tsv)を集計した。
WasmGC 版は上限 512 MiB で Node がコード用の領域を予約できず、2 GiB で実行スレッドを作れず、4 GiB で Worker のヒープが足りずに終了した。
8 GiB では成功した。
ほかの 4 種類の配布物では 512 MiB でも成功した。

`build --target wasm --max-depth 4096` で作り直すと、Worker のスタック予約量は 1,656 MiB から 104 MiB に減った。
それでも 4 GiB での失敗は変わらなかった。
4 GiB の条件は `prlimit --core=0 --as=4294967296 -- "$out/tsvstat-wasm/run" < "$input"` で試せる。
この試験から、必要な物理メモリの量は分からない。

## x86_64 Linux に処理系ごと渡す

既定の `keleut` は起動時に LLVM 22 の共有ライブラリを読み込む。
今回の `libLLVM.so.22.1` は単体で 171,090,976 バイトあった。
このファイルだけを見えなくすると、`run --backend interp` と指定しても、オプションを解釈する前にローダーが 127 で終了した。

**処理系を同梱する**場合は `--no-default-features` でビルドした `keleut` を使う。
この構成なら配布先に Node も LLVM もいらない。
この `keleut` は動的ローダー、`libc.so.6`、`libgcc_s.so.1` を使い、`GLIBC_2.39` のシンボルを参照していた。
配布先の glibc で動くかを確かめる必要がある。
起動用の `run` には `/bin/sh` と `dirname` も必要である。
処理系を残して `tsvstat.kir` だけ更新でき、同じ `keleut` でほかの KIR やソースも実行できる。

**単一ファイルの試作**では、[起動用の Rust プログラム](../rustkeleut/bench/tsvstat_embed.rs)に `include_bytes!` で KIR を埋め込んだ。
KIR の読み込みと検証、LIR への変換、インタプリタとランタイムを静的にリンクした。
`readelf` で見ると、動的ローダーを指定する `PT_INTERP` も、共有ライブラリを指定する `DT_NEEDED` もなかった。
シェルや共有ライブラリを置かず、実行ファイル 1 個だけを見せても動いた。
集計のコードは起動時に KIR から変換して解釈する。
ネイティブコードへの事前コンパイル（AOT）は行っていない。

単一ファイルなら実行ファイルの名前や配置を変えてもよい。
一方、プログラムや組み込んだ処理系を更新するたびにリンクし直す必要がある。
試したのは x86_64 Linux の 1 環境で、ほかの OS や CPU での動作は未確認である。

## 起動から終了までの時間

起動して使い方を表示する場合と、適合試験の索引を集計する場合を比べた。
索引はヘッダーを除く 2,353 行、3 列で、ヘッダー込みで 112,820 バイトある。
時間は新しいプロセスを起動してから出力を回収するまでの中央値である。
括弧内は 10 パーセンタイルから 90 パーセンタイルまでの範囲である。

| 実行方法 | 配布物の外に置いたファイル（MiB） | `--help`（ms） | 索引の集計（ms） |
| --- | ---: | ---: | ---: |
| 既定の `keleut` でソース | 214.28 | 31.08（30.31〜32.65） | 110.68（108.00〜114.00） |
| 既定の `keleut` で KIR | 214.28 | 15.36（14.81〜16.24） | 95.00（92.64〜101.08） |
| WasmGC の `run` | 119.96 | 41.84（38.36〜44.52） | 77.37（75.22〜80.48） |
| WasmGC の `node main.mjs` | 117.98 | 39.12（36.51〜42.66） | 74.31（72.23〜79.47） |
| `keleut` 同梱版の `run` | 4.51 | 9.78（9.50〜10.30） | 123.29（115.38〜125.73） |
| 単一ファイルの `tsvstat` | 0 | 7.16（6.89〜7.50） | 109.01（106.27〜115.94） |
| Diktor でソース | 10.59 | 16.76（16.17〜18.32） | 895.10（885.00〜943.87） |
| Diktor で KIR | 10.59 | 4.26（4.14〜4.75） | 238.44（233.62〜250.94） |

2 列目は配布物の外に用意した実行ファイルと、`ldd` が挙げた共有ライブラリとローダーの合計である。
同じファイルへの別名は一度だけ数えた。
OS にもともとあるファイルも含むので、追加でダウンロードする量は配布先によって変わる。

単一ファイル版は `--help` では WasmGC の `run` より 34.68 ms 早く終わったが、索引の集計では 31.64 ms 長くかかった。
小さなコマンドの配布でも、使い方の表示にかかる時間だけでは実際の集計時間を予測できない。
[性能の比較](tsvstat-perf.md)では、入力の行数と行幅を変え、集計時のスループット、最大 RSS、GC の時間を調べた。

## 配布のために整備したい機能

1. `keleut --version` に、書き出す KIR の版、読み込めるメジャー版、対応する必須機能ビットを表示する。
   現行の処理系なら、それぞれ `1.3`、`1`、`0x00000007` となる。
   `kir verify` で未対応のビットを見つけたときも、ファイル側と処理系側の情報を併記すると原因を調べやすい。
2. 単一ファイルを正式にサポートするなら、まず KIR を埋め込む方式を候補にする。
   たとえば `keleut run` は、仮想アドレス空間の上限で LIR への変換スレッドを作れないとき、スタックを縮めて再試行する。
   試作にはこの再試行がないため、実用化する際は [KIR の読み込みから変換までの処理](../rustkeleut/crates/keleut-cli/src/run_cmd.rs)を共通化したい。
   ネイティブ AOT に進むかどうかは、実行時間のうちインタプリタにどれだけかかっているかを測ってから判断できる。

## 測定を再現する

2026 年 12 月 29 日に Keleut `38199537`、Diktor `9e8a784` で測った。
測定スクリプトと単一ファイル用の起動処理は `49e04361` で追加した。

| 項目 | 測定環境 |
| --- | --- |
| CPU と OS | AMD Ryzen 9 7950X、WSL2 上の Arch Linux x86_64、glibc 2.44 |
| RustKeleut | Rust 1.100.1、JIT 用の LLVM 22.1.8、ランタイムのビルド用の `clang`、`llvm-ar`、`wasm-ld` は 23.1.7 |
| ほかの実行環境 | OCaml 5.2.1、Dune 3.21.1、Node 26.15.1 |
| 検査と計測 | Python 3.14.10、bubblewrap 0.13.1 |

[開発環境](../doc/Development.md#開発環境)に加え、以下の手順では Python 3.12 以降、`bwrap`、`ldd`、静的リンク用の glibc を使う。
[測定スクリプト](../rustkeleut/bench/tsvstat_dist.py)は WasmGC 版の検査に Node 26.9.0 以降を使う。
JIT を外しても、ビルド時には `clang`、`llvm-ar`、`wasm-ld` が必要である。

```sh
(cd diktor && dune build)
(cd rustkeleut && cargo build --locked --release)
(cd rustkeleut && CARGO_PROFILE_RELEASE_STRIP=symbols RUSTFLAGS="--remap-path-prefix=$HOME=/build" \
  cargo build --locked --release --no-default-features -p keleut-cli --target-dir target/no-llvm)
work=$(mktemp -d)
python3 rustkeleut/bench/tsvstat_dist.py \
  --interp rustkeleut/target/no-llvm/release/keleut --static \
  --diktor diktor/_build/install/default/bin/diktor \
  --isolate --repeat 32 --out "$work/dist"
```

`--out` にはまだ存在しないディレクトリを指定する。
配布物の作成と検査だけなら `--repeat 32` を省ける。
各形式の `tar.gz` に加え、そのまま使える `tsvstat.kir` と `tsvstat`、ファイル別の容量と各回の時間を記録した `results.json` が残る。
アーカイブはファイルの順序、時刻、所有者とモードを揃え、gzip の圧縮レベルを 9 にした。
同じ機械で別のディレクトリにソースを展開し、処理系もビルドし直して比較した。
配布物を作る `keleut` を LLVM JIT なしの版に替えても、5 種類のアーカイブはすべてバイト単位で一致した。

```sh
for name in source kir wasm interp static
do
  tar -xzf "$work/dist/tsvstat-$name.tar.gz" -C "$work"
done
k="$PWD/rustkeleut/target/release/keleut"
src="$work/tsvstat-source"
"$k" run --import-path "$src/lib" "$src/examples/tsvstat.kel" -- --help
"$k" run "$work/tsvstat-kir/tsvstat.kir" -- --help
"$work/tsvstat-wasm/run" --help
"$work/tsvstat-interp/run" --help
"$work/tsvstat-static/tsvstat" --help
```

- `--interp` と `--static` を省くと、ソース、KIR、WasmGC の 3 種類を調べる。
  `--diktor` を省けば RustKeleut と Node で検査できる。
  `--keleut rustkeleut/target/no-llvm/release/keleut` を指定すると、既定構成のビルドも省ける。
  `--isolate` を省けばユーザー名前空間を作れない環境でも検査できるが、配布物の外にあるファイルを参照できる。
- ソース配布物には `examples/tsvstat.kel` と `lib/std/` の `array`、`cli`、`io`、`list`、`string`、`string_builder`、`utf8` の各 `.kel` を入れた。
  各ライブラリを 1 個ずつ外すと、それぞれ import エラーになった。
- 配布物を作った一時ディレクトリを削除し、日本語と空白を含む別のパスにアーカイブを展開して、空のディレクトリから起動した。
  `--isolate` では各配布物を読み取り専用にした。
  単一ファイル版以外では `/proc` と `/dev` を用意し、実行ファイルとローダー、共有ライブラリを追加した。
- 空入力、日本語と列数違いを含む TSV、64 KiB の境界を絵文字がまたぐ長い行、`--help`、未知の引数、余分な `--`、不正な UTF-8、標準入力の読み取り失敗、索引の 9 件を試した。
  8 通りすべてで標準出力、標準エラー、[終了コード](tsvstat.md#終了コード)が期待値と一致した。
- 時間は隔離の外で測った。
  入力ごとに全コマンドを 1 回ずつ予備実行し、先頭になるコマンドを毎回 1 つずつずらして 32 回ずつ測った。
  標準入出力にはパイプを使い、ファイルキャッシュは消去していない。
  ビルド、圧縮、展開の時間は含めていない。
  パーセンタイルは `statistics.quantiles` の `n=10`、`method="inclusive"` で求めた。
