# Keleut の開発手順

[README](../README.md) は最初のビルドと実行例、[CLI の手引き](CLI.md) はコマンドと実行時の限度、[AGENTS.md](../AGENTS.md) は編集とコミットの決まりを扱う。
この文書では、どの実装を調べ、何を一緒に変更し、どの試験で確かめるかを説明する。
以下のシェル例は、特に断らない限り親リポジトリの直下で実行する。

## 開発環境

| 用途 | 必要なもの |
| --- | --- |
| RustKeleut | x86_64、Rust 1.98 以上、Cargo。edition 2024、resolver 3。依存関係は [Cargo.toml](../rustkeleut/Cargo.toml) と [Cargo.lock](../rustkeleut/Cargo.lock) を参照 |
| ランタイムの C コード | `clang`、`llvm-ar`、`wasm-ld`。LLVM JIT を外しても必要。別名のコマンドは `KELEUT_CLANG`、`KELEUT_AR`、`KELEUT_WASM_LD` で指定する |
| LLVM JIT | LLVM 22 の共有ライブラリと `llvm-config`。複数版がある環境では `LLVM_SYS_221_PREFIX` に LLVM 22 のインストール先を指定できる |
| WasmGC の実行 | Node 26.9.0 以上。`keleut run` 用には `KELEUT_NODE` も使える。配布物の `run` は PATH 上の `node` を使う |
| Diktor | OCaml 5.2 以上の opam スイッチ、Dune 3.0 以上、Menhir、Sedlex。Rust の構文解析表を再生成する場合は `ocamlfind` と `menhirSdk` も使う |
| 試験 | Python 3、POSIX `sh`、Bash、GNU coreutils、diffutils、sed、grep、awk。仮想メモリを制限する試験は `ulimit -v` を使う |

Rust の標準ライブラリは x86_64 用だけでよい。
[rtcore](../rustkeleut/rtcore/README.md) は C から x86_64 と wasm32 用にビルドする。
ローカルの `reference/` は Git に含まれないので、ビルドや試験から参照しない。
CI と同じ版を調べるには [ワークフロー](../.github/workflows/ci.yml) と [setup.sh](../.github/ci/setup.sh) を見る。

## ビルドと最初の照合

新しいクローンでは、親が記録する Diktor の版を取得する。
既存の作業ツリーでは、先に `git status --short` と `git -C diktor status --short` で未保存の作業を確認する。

```sh
git submodule update --init --recursive
(cd diktor && opam install dune menhir sedlex)
```

依存関係がそろったら、次の手順でビルドし、README の例を両処理系で比較する。

```sh
(cd diktor && dune build)
(cd rustkeleut && cargo build --locked --release)
rustkeleut/target/release/keleut --version
(cd rustkeleut && target/release/kconform --pairs dk,kr-ki --jobs 6 ../diktor/test/readme.t)
```

LLVM JIT を使わない場合は、`cargo build --locked --release --no-default-features` とする。
同じプロファイルの `keleut` と `kconform` はビルドし直すと置き換わる。
比較の前に `--version` で `backends` を確認する。

## 結果が違うときに見る場所

Diktor は OCaml の参照実装で、構文木を直接評価する経路と KIR を評価する経路を持つ。
主実装の RustKeleut は、ソースを KIR に変換し、検証した KIR を LIR に変換してから実行する。
同じ KIR を複数の読み手に渡すと、ソースの解釈と実行のどちらに違いがあるか調べられる。

| 違いが出たところ | 比べるもの | 実装 |
| --- | --- | --- |
| ソースの受理、警告、型 | 同じ入力パスでトークン、脱糖した木、宣言ごとの型を順に比べる | [Diktor のライブラリ](../diktor/lib/)、[keleut-front のモジュール対応表](../rustkeleut/crates/keleut-front/src/lib.rs) |
| 出力した KIR | 正準テキストの名前、キャプチャ、辞書引数、末尾の印、初期化順 | [ir_write.ml](../diktor/lib/ir_write.ml)、[emit.rs](../rustkeleut/crates/keleut-front/src/types/emit.rs)、[kir](../rustkeleut/crates/kir/src/) |
| Diktor の直接評価 | 同じソースの `--via-ir` と、同じ KIR の `--run-ir` | [interp.ml](../diktor/lib/interp.ml)、[ir_eval.ml](../diktor/lib/ir_eval.ml) |
| Rust の全後段 | Diktor の KIR 評価、`dump lir --unassigned`、`dump lir` | [keleut-lir](../rustkeleut/crates/keleut-lir/src/)、[rtcore](../rustkeleut/rtcore/)、[keleut-rtcore](../rustkeleut/crates/keleut-rtcore/) |
| インタプリタと JIT | `dump bytecode`、`dump llvm`、実行方式を固定した場合と混在させた場合 | [keleut-interp](../rustkeleut/crates/keleut-interp/src/)、[native.rs](../rustkeleut/crates/keleut-interp/src/native.rs)、[keleut-llvm](../rustkeleut/crates/keleut-llvm/src/)、[keleut-rt](../rustkeleut/crates/keleut-rt/src/) |
| WasmGC | 同じ KIR に対する `run --backend wasm` と `build --target wasm` の出力先の `run` | [keleut-wasm](../rustkeleut/crates/keleut-wasm/src/)、[Node ホスト](../rustkeleut/host/keleut-host.mjs) |
| 対話実行 | 入力を同じ行に区切り、失敗の前後の束縛、`:type`、表示、次の入力を比較する | [driver.ml](../diktor/lib/driver.ml)、[session.rs](../rustkeleut/crates/keleut-front/src/types/session.rs)、[repl_cmd.rs](../rustkeleut/crates/keleut-cli/src/repl_cmd.rs) |
| 引数、終了コード、出力先 | 同じオプション、入出力、環境変数、制限で比較する | [Diktor の入口](../diktor/bin/main.ml)、[keleut-cli](../rustkeleut/crates/keleut-cli/src/)、[kconform](../rustkeleut/crates/kconform/src/) |

Diktor と Rust で挙動が一致しても、両方で同じ前提を置いている可能性がある。
仕様から期待値を作った小例と、[LangSpec §18 の変換試験](../rustkeleut/conformance/langspec.md)も使う。

## 一緒に更新するファイル

### 設計原典と生成物

| 変更するもの | 更新と検査 |
| --- | --- |
| [doc/sample.kel](sample.kel) | [写しの更新手順](../diktor/test/sample/README.md)に従って `diktor/test/sample/sample.kel` にそのまま写す。コピー元のリビジョン、ハッシュ、行番号を参照する試験と注記を揃える |
| [README のプログラム](../README.md) | `Skip` の例は [readme.t](../diktor/test/readme.t)、設計原典の型と出力は [typecheck_sample.t](../diktor/test/typecheck_sample.t) と照合する |
| [parser.mly](../diktor/lib/parser.mly) | [gen_tables.ml](../rustkeleut/crates/keleut-front/tools/gen_tables.ml) 冒頭の手順で `keleut-front/src/tables.rs` を再生成する。文法のハッシュも入る。意味動作は [actions.rs](../rustkeleut/crates/keleut-front/src/actions.rs) に手で反映する |
| [diktor/lib/prelude.kel](../diktor/lib/prelude.kel) | [Rust の同梱版](../rustkeleut/crates/keleut-front/src/types/prelude.kel) と同じ内容にする |
| `diktor/test/*.t` のソース例 | `rustkeleut/` で `target/release/kconform extract-corpus` を実行して `conformance/corpus/` を更新し、差分と `--check` を確認する |
| 仕様の節番号、診断中の参照 | `LangSpec §N` と書き、続く番号は `、§N` とする。両処理系の参照を `secref` で検査する。共通の規則の適用先を変えたら [試験の対応表](../rustkeleut/conformance/langspec.md) を更新する |

写しと参照を確認するだけなら、次のコマンドは原本も生成物も書き換えない。

```sh
cmp doc/sample.kel diktor/test/sample/sample.kel
cmp diktor/lib/prelude.kel rustkeleut/crates/keleut-front/src/types/prelude.kel
(cd rustkeleut && cargo test --locked -p keleut-front --test secref)
(cd rustkeleut && target/release/kconform extract-corpus --check)
```

原典の定義を使う試験では、`sample/stubs.kel` と `sample/sample.kel` の後に使用例を渡す。
[sample_examples.t](../diktor/test/sample_examples.t) はこの方法でパーサーの結果や後始末の順序を調べる。
原典に依存する使用例は `diktor/test/sample/` に置くか `printf` で作ると、単独で動くソースとしてコーパスに抽出されずに済む。

```sh
(cd diktor && dune runtest test/typecheck_sample.t test/sample_examples.t test/ast.t test/tokens.t)
(cd rustkeleut && target/release/kconform --jobs 6 ../diktor/test/typecheck_sample.t ../diktor/test/sample_examples.t)
```

### フロントエンド

次の表のファイル名は、Diktor 側は `diktor/lib/`、Rust 側は `rustkeleut/crates/keleut-front/src/` からの相対パスである。
試験は `diktor/test/` にある。

| 対象 | 両側で揃える規則 | 試験 |
| --- | --- | --- |
| タプルとラベル | `parser.mly` と `actions.rs` の `max_tuple_index` と `MAX_TUPLE_INDEX` は 10,000。`_` と数字だけのラベルをどの構文で拒否するか、意味動作が報告する最初のエラーも揃える | `tuple_index_limit.t`、`reserved_label.t` |
| カインド | 型宣言ではパラメータに書いた形で決める。関数やメソッドなどでの推論と区別する。レコード行、ヴァリアント行、エフェクト行、リージョンを混同しない（LangSpec §3.2、§3.3） | `kinds.t`、`kind_annot.t`、`kind_cycle.t`、`constraint_kind.t`、`region.t`、`row_position.t`、`row_arg.t` |
| 型表示 | `elab.ml` と `types/decl.rs` の `note_decl_names` で名前を集め、`show.ml` と `types/show.rs` で型変数名を選ぶ。プレリュードを含む全ファイルの型、エイリアス、エフェクト、クラスの名前を避け、拒否した REPL 入力の名前を取り消す | `show_names.t`、`gen_writeback.t`、`gen_repl.t` |
| 推論を終える位置 | `elab.ml` と `types/decl.rs` で、宣言ごとに数値の既定化、制約の解決、名前ごとの型の確定を調べる。関数内で共有するエフェクト行、ヴァリアントの行、空の `match` は、該当する範囲の終わりに調べる | `inference_order.t`、`pending_rows.t`、`empty_match.t`、`gen_reorder.t`、`gen_reorder2.t` |
| [型推論の詳細表示](CLI.md#型推論の詳細表示) | `show.ml` と `types/show.rs` で表示した変数名とカインドを、束縛時の型とともに記録する。`Unify.Shared_rows` と `types/shared_rows.rs` で共有する行に付いた最初の制約を追い、REPL の問い合わせや失敗した入力での変更を取り消す | `type_details.t`、`builtin_rows.t`、`spec_gaps.t`、Rust の `check_cmd`、`repl_cmd`、`compat_cmd` |
| 注釈の候補 | `advice.ml` と `types/advice.rs` で、失敗した型検査から候補を探す処理と、注釈を補って通常の規則で検査する処理を分ける。試行中の制約、診断、警告は捨てる。実行せずに検査し、表示した候補をソースに転記して試す | `annotation_advice.t`、Rust の `check_cmd`、`repl_cmd` |
| 行の診断 | `unify.ml` と `types/unify.rs` で、行のカインド、単一化に失敗した理由、比較した行の組を保つ。エフェクト行の衝突に限って、呼び出しやコンストラクタの引数に補足を付ける。補足の選択に整形済みの文面を使わない | `ctor_field_row.t`、`annot_rows.t`、`region.t` |
| 組み込みの型 | `decls.ml` の `prim_known_signatures`、`types/decls.rs` の `PRIM_KNOWN_SIGNATURES`、`keleut-lir` の `numeric::sig` を揃える。`kir::builtins::PRIMS` と同梱プレリュードも照合する | `builtin_sig.t`、`annot_rows.t`、`unhandled_op.t`、`cargo test -p keleut-front` |
| 網羅性と到達可能性 | `exhaust.ml` と `types/exhaust.rs` の、値を持たない型の探索上限、メモ化の上限、作業量の数え方を揃える | `op_total.t`、`exhaust_cost.t`、`exhaust_oracle.t`、`gen_single.t` |

既知の `extern "prim"` 56 個の引数と返り値は実装が前提にする型に合わせる。
`__array_empty` の要素型と `__panic`、`__exit` の返り値が制約のない型パラメータであることも確かめる。
`__stdin_read_byte`、`__stdin_read_line`、`__app_args`、`__stderr_write`、`__exit` の行はプレリュードの `@ Console` に限る。
行の読み取りは [std/io](../lib/std/io.kel) が非公開で宣言する。返り値の 4 つのラベルとペイロード、閉じた行を確かめる。
ユーザーの `--no-prelude` と `--prelude` でも検査する。
`Console.write` と `Print.print` の型、予約した基本型名、操作の先頭の矢印に付く `@` の拒否も確かめる。
Diktor の既知名の表はプレリュードの検査だけでは欠落を検出できない。
プリミティブを追加したら `diktor --dump-ir-tables` と `keleut kir tables` を照合する。
[表の内訳](../rustkeleut/crates/keleut-cli/src/kir_cmd.rs)、[表全体の行数](../rustkeleut/crates/keleut-cli/tests/kir_cmd.rs)、[Diktor の期待値](../diktor/test/ir_tables.t)も確認する。

値を持たない型を調べる `max_steps` と `max_key_nodes` は操作節の受理にも影響する。
メモ化の `memo_max`、`memo_size_max`、`memo_seen_max`、`memo_free`、`memo_share`、`memo_work_max` は検索の費用と保持量に関わる。
Rust 側の定数名は対応する大文字である。
変更時は警告と反例が一致することに加えて、深い入力が通る最小の `OCAMLRUNPARAM=l=…` と `--native-stack` を測る。

### 標準ライブラリ

[標準ライブラリ](StandardLibrary.md)は親の [lib/std/](../lib/std/) で両処理系に同じソースを提供する。
ファイル間では相対 import を使い、利用側のプログラムにはリポジトリの直下から `--import-path lib` を渡す。
関数、引数、変数の名前は Scala に対応する名前があれば `snake_case` に直す。

`rustkeleut/` で `cargo test --locked -p keleut-cli --test stdlib_cmd` を実行すると、[利用側の試験](../tests/stdlib/)に加え、[行の集計例](../examples/line_stats.kel)と [tsvstat](../examples/tsvstat.md) を試せる。
`KELEUT_DIKTOR` を指定すると、Diktor の直接実行と KIR 経由の結果、両ライタが作る KIR も照合する。
標準入力を変更したときは `diktor/test/stdin.t`、配布した WasmGC の起動スクリプト、対話中の先読みと出力の順序も確認する。
プログラム引数、標準エラー、終了処理を変えたときは `diktor/test/cli.t` と `stdlib_cmd` で、引数の区切り、出力先、終了コード、`cancel` 節、配布物の動作を比べる。
`stdlib_cmd` は [配列の長さと TSV の列数の試験](../tests/stdlib/checked.kel) を各実行系で実行する。
また、`lib/std/` の各モジュールの公開値について、`check --interface --json` から得た型を別ファイルの公開宣言に写して型検査する。
`kconform` の `shim.rs` では、`--` の後のプログラム引数を実行時だけ渡す。

### KIR、LIR、実行系

- [IRSpec](IRSpec.md) §14 に従い、両ライタは 1.3 を出す。
  両リーダはメジャー 1 の全マイナー版を受け付け、草稿の 0 系を含むほかのメジャーを拒否する。
  必須機能ビット 0 は 1.1 以降で `extern std` があるとき、ビット 1 は 1.2 以降で `extern cli` があるとき、ビット 2 は 1.3 以降で `extern text` があるときに立てる。
  版や宣言に合わないビットと未知のビットは拒否する。
  旧 ABI の `extern prim` の `__string_sub` は文字境界を検査しない。
  [IRSpec 付録 A.5](IRSpec.md#a5-プリミティブと-c-の関数)に従い、両ライタで 5 個の名前を `extern std` に、3 個を `extern cli` に、`__stdin_read_line` を `extern text` に変換する。
  マイナー版で追加できるのは読み飛ばせるセクションと機能ビットで保護した命令である。
  既存の意味や符号化を変えるときはメジャーを上げる。
- [仕様書の KIR の例](ir/examples/)を照合するときは、そのディレクトリで `closure.kel` などをファイル名だけで渡し、`--no-prelude` を付ける。
  `diktor --emit-ir-text` と `keleut emit-kir --text` の出力を、同名の `.kirt` と比較する。
- 以前のライタの出力を保存した標本は、プレリュードを更新しても作り直さない。
  `rustkeleut/conformance/` の `float/inf` と `init/` の `lit`、`inst0`、`inst2`、`rev`、`rev2`、`fwd`、`fwdm` の `.kirt` と `.kir`、Diktor の `test/float_inf.kir` と `test/init_*.kir` が該当する。
  [CLI 用の標本](../rustkeleut/crates/keleut-cli/tests/fixtures/run/README.md) と [版ごとの KIR 標本](../rustkeleut/conformance/kir-fixtures/README.md) の由来も確認する。
- [LIR](../rustkeleut/doc/lir.md) §1.8 は GC のルート、§16 は巻き戻し、§17 は `yield` の判定を定める。
  値の表現、フレーム、呼び出しを変えるときは、インタプリタ、JIT の `NativeCtx` と `krt_*`、WasmGC の実装、検証器を照合する。
  WasmGC の生成物は `wasmparser` で検証し、トラップしうる命令が `safe.*` の関数内に限られることも調べる。
- 実行時の値の表示を切る上限は 32,768 バイトである。
  `diktor/lib/value.ml`、`keleut-rt/src/show.rs`、`rustkeleut/host/keleut-host.mjs` を一緒に変更し、[比較規則](../rustkeleut/conformance/README.md#出力の後処理)と `conformance/recshow/` を確認する。
  通常の実行時エラーと `cancel` で抑制した脱出の記録の両方を試す。

## 変更に応じた試験

まず対象を絞り、仕様から期待する出力、診断、終了コードを確認する。
次に影響する実装を比較し、最後に構成を広げる。
試験が外部の処理系を見つけられず比較を省く場合があるので、使う実行ファイルと環境変数を確認する。

### Diktor

```sh
(cd diktor && dune runtest && dune build @runtest-via-ir)
```

前者は通常の Cram 試験、後者は KIR 経由である。
キャッシュを使わずに実行するときは、それぞれに `--force -j 6` を付ける。
失敗したら実際の出力と期待値の差を読み、原因を確かめてから必要な箇所だけ `dune promote` で反映する。

Diktor の日本語解説はソースから章として読める。
次の例は作業ツリーを変更しない。

```sh
chapter=$(mktemp)
(cd diktor && awk -f tools/weave.awk lib/unify.ml) > "$chapter"
(cd diktor && python3 tools/litcheck.py)
```

`litcheck.py` は記事の書式と仕様の節番号を調べ、コメントを除くトークン列を既定では HEAD と比べる。
コメントだけを直したときはコミットの前に実行する。
コードも変更したときは意図したトークンの変更が差として出るので、節番号だけなら Rust の `secref` でも確認できる。
記事の長い行を読点で折り返すには `diktor/` で `python3 tools/litwrap.py lib/unify.ml` を使い、差分を確認する。

### RustKeleut

次のブロックから「CI」まで、コマンドは `rustkeleut/` で実行する。
最初の `cd` は一度だけ行う。
環境変数には別のディレクトリからも使える絶対パスを指定する。
比較試験は入力ごとに Diktor を起動する。
途中で `dune build` が実行ファイルを置き換えると、起動時にファイルが見つからないことがある。
並行して Diktor を修正するときは、比較に使う版の実行ファイルを一時ディレクトリにコピーし、以下の `KELEUT_DIKTOR` にそのパスを指定するとよい。

```sh
cd rustkeleut
export KELEUT_DIKTOR="$PWD/../diktor/_build/install/default/bin/diktor"
export KELEUT_FRONT_DIKTOR="$KELEUT_DIKTOR"
export KIR_DIKTOR="$KELEUT_DIKTOR"
test -x "$KELEUT_DIKTOR"
cargo fmt --check
cargo build --locked --release
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --no-fail-fast -- --test-threads=8
cargo build --locked --no-default-features
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked --no-default-features --no-fail-fast -- --test-threads=8
```

`--no-default-features` の二つの検査とビルドはデバッグ構成なので、この順なら既定のリリース用バイナリをそのまま使える。
通常の `cargo test` で除外する JIT の検査も含めるには `cargo test --locked --release -p keleut-cli --test jit_cmd -- --test-threads=1` を使う。

| 対象 | 絞って実行する例 | 追加の入力 |
| --- | --- | --- |
| 字句、構文、型、KIR 出力 | `cargo test -p keleut-front` | `KELEUT_FRONT_DIKTOR`。入力を替える場合は `KELEUT_FRONT_CORPUS` |
| KIR の読み書きと検証 | `cargo test -p kir` | `KIR_DIKTOR`、別途用意した `.kir` を読むときは `KIR_CORPUS_DIR` |
| LIR への変換、深い木 | `cargo test -p keleut-lir` | `KELEUT_DIKTOR` または `KIR_CORPUS_DIR` |
| ソースの実行、対話、表示 | `cargo test -p keleut-cli --test run_cmd --test repl_cmd` | `KELEUT_DIKTOR` を使うコーパス比較を含む |
| WasmGC | `cargo test -p keleut-wasm`、`cargo test -p keleut-cli --test wasm_cmd` | `KELEUT_DIKTOR` と Node。変換、検証、トラップの検査と実行を分ける |
| 差分試験のコマンド、シェルの書式 | `cargo test -p kconform` | `diktor/test/*.t` と `conformance/` の `.t` |

### Cram と差分試験

`diktor/test/*.t` には言語の挙動と診断の例を、`rustkeleut/conformance/` には主実装の CLI や KIR の入力例も置く。
`.t` のシェルは POSIX `sh` とし、`printf` の書式でバイトを書くときは `\101` のように 3 桁の 8 進数で書く。
`echo -e`、`echo -n`、`[[`、`$'…'` と、`printf` の `\xHH`、`\u`、`\e`、`\c` は使わない。
書式の検査は `printf` のある行全体に及ぶ。
`--prelude` で指定したファイルに依存するソースは `printf` で作る。
ヒアドキュメントで書くと、コーパスの抽出時にプレリュードのない独立のプログラムとして取り出される。

```sh
target/release/kconform extract-corpus --check
target/release/kconform expect conformance/kir-bad/*.t conformance/kir-fixtures/*/*.t conformance/frontend-depth/*.t
target/release/kconform kir-roundtrip
target/release/kconform --pairs dk,dk-ir,kf,ki,x-ir,kr-ki --jobs 6 ../diktor/test/readme.t
```

- `kconform` は自身と同じ場所の `keleut` を使う。
  Diktor は `--diktor`、`KELEUT_DIKTOR`、`../diktor/_build/install/default/bin/diktor` の順で探す。
- `expect` は記録した期待値と比較する。
  `--promote` を付けると書き換えるので、必ず差分を確認する。
  `kir-roundtrip` は Diktor が書いた KIR を Rust 側で検証し、`dis` と `asm` の結果を Diktor のテキストとバイナリに照合する。
  版ごとの標本も両リーダで調べる。
  Rust 側のソースからの書き出しは、`KELEUT_FRONT_DIKTOR` を指定した `cargo test -p keleut-front --test emit` で比較する。
- `--pairs` は書き手と実行系を選ぶ。
  `dk` は Diktor の直接評価、`dk-ir` は Diktor の KIR 経由、`kf` はフロントエンドの比較、`x-ir` は Rust が出した KIR を Diktor で実行する。
  `ki`、`kj`、`kt`、`ka`、`km`、`kw` は Diktor の出力を Rust で実行し、`kr-` を付けると Rust の出力を使う。
  `ka=1-4` のようにシードを絞れる。
- 同じ書き手からの Rust の各後段では出力をバイト単位で一致させる。
  処理系間の既知の違いを登録する際は [known-diffs.toml](../rustkeleut/conformance/known-diffs.toml) に理由、V 番号、対象と最も狭い `when` を書く。
  接頭辞だけなら `prefix`、未実装の診断には `unimplemented` を使える。
  `any` は差分の内容を問わない。
  詳細は [ペアと比較規則](../rustkeleut/conformance/README.md) にある。

### 意味を保つ変換

LangSpec §18 か型検査を変更したら、次の比較を行う。
`cargo test` と `kconform` のどちらにも含まれない。

```sh
work=$(mktemp -d)
python3 conformance/transform.py --impl "$KELEUT_DIKTOR" \
  --impl "$PWD/target/release/keleut run" --work "$work" --jobs 6
```

[規則と試験の対応表](../rustkeleut/conformance/langspec.md)で前提と保証の範囲を確認する。
文や再帰群の並べ替えに絞るときは `--only swap --only rec` を加える。
この 2 種類は、両方向の受理と実行結果に加え、`--type-details` に出る名前ごとの型を比べる。
型に違いがあれば、`--work` の下に残したソースの組と `.diag` の型を照合する。
検査自体を変更したときは `--fault cond1 --only swap` などで条件を一つ外し、違いを検出できるか調べられる。
`diktor/test/` の `gen_rename.t`、`gen_reorder.t`、`gen_reorder2.t`、`gen_labels.t`、`gen_alias.t`、`gen_import.t`、`gen_writeback.t`、`exhaust_oracle.t` は固定した乱数の種を使う。
例を増やすには、ヒアドキュメントの Python を取り出して別の種で実行する。
`gen_single.t` と `gen_repl.t` は組み合わせを列挙する。

### 実行時の確保失敗

[oom_cmd.rs](../rustkeleut/crates/keleut-cli/tests/oom_cmd.rs) の試験は、`KELEUT_TEST_ALLOC_FAIL=ROLE:SITE:MODE:SKIP` で指定した確保を失敗させる。
テスト対象のプロセスだけに渡す。
複数指定するときはコンマで区切り、最大 8 件までとする。

| 項目 | 意味 |
| --- | --- |
| `ROLE` | `exec` は実行と構造的な `Eq`、`conv` はフロントエンドと KIR 処理、`jit` は LLVM 翻訳 |
| `SITE` | `collect`、`rec_fields`、`call_args`、`chunk`、`resume`、`cont`、`shape`、`check`、`kir`、`jit`、`pending`。呼び出し側が印を付けた場所を選ぶ |
| `MODE` | `soft` は指定した 1 回を通常の予備メモリの経路で失敗させる。`hard` はその後の再試行も含めて失敗させ、予備メモリに触れない |
| `SKIP` | 先に成功させる回数。0 なら最初に失敗する |

標準エラーに `keleut: テスト: SITE の確保を失敗させました` が出たことを調べ、目的の経路を通ったことを確認する。
失敗を扱えない `exec` の箇所に `hard` を使うと異常終了するので使わない。
`shape` は起動時、表の拡張時、REPL のリセットや入力ごとにも使う。
[wasm_cmd.rs](../rustkeleut/crates/keleut-cli/tests/wasm_cmd.rs) は `KELEUT_TEST_WASM_MEM_GROW=BYTES` で起動後の線形メモリの増加量を制限する。
出力用の 64 KiB は起動時に確保する。

## CI

[ci.yml](../.github/workflows/ci.yml) は `ja/ci/**` への push または手動実行で起動する。
`ja/bleeding` への push と PR の作成だけでは起動しない。
同じ参照で新しく起動すると実行中のものを取り消す。
起動時の権限とコミットの扱いは [AGENTS.md の CI](../AGENTS.md#ci) を参照する。

| ジョブ | 内容 |
| --- | --- |
| `build` | 両実装をビルドし、`diktor`、`keleut`、`kconform` をまとめて渡す |
| `dune` | `build` とは独立に通常の Cram と KIR 経由の試験を実行する |
| `light` | 書式、コーパス、`expect`、KIR の往復、Diktor 単体、`sh` を Bash にした比較、変換試験 |
| `test` 2 件 | 既定と LLVM なしの構成で Clippy と、Diktor を指定した `cargo test` を実行する |
| `conform` 27 件 | `--suite all` のペアを 9 組に分け、通常、`--gc-stress`、`--no-yield-prune` で実行する |
| `depth` | `--suite depth` の 5 組を同じ 3 条件で順に実行する。論理的な深さを指定できない `dk` と `kf` は除く |

全体で 33 ジョブある。
[補助スクリプト](../.github/ci/)でツール、試験件数、メモリ、作業ツリーの変更を検査する。
ツールの版はワークフローに合わせ、Actions はコミットで固定する。
`kconform` は `diktor` か `keleut` を含むディレクトリを PATH から外すので、受け取ったバイナリを置く `$KBIN` は PATH に入れない。
ランナーだけで失敗する試験も、課題番号を残さずに外さない。

重い受け入れ試験は CI で行う。
手元では対象を絞った試験と、基準版との比較など CI にない検証を優先する。
手元で全構成を試す場合は、一つの計画につき 1 回までとし、ペアを分けて `--jobs 6` で一組ずつ実行する。
結果はホームディレクトリ配下に保存する。
WasmGC の試験には約 10.4 GiB、約 16 GiB のスタックを予約するものがあり、ほかの大きな試験と同時に走らせると資源不足の原因を特定しにくい。
速度を比べる手順と入力は [ベンチマークの手引き](../rustkeleut/bench/README.md) にある。
