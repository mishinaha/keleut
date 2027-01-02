# conformance

ここには、Diktor と RustKeleut の結果を比較する試験と、書き換えの前後を比較する試験がある。
処理系の比較には [kconform](../crates/kconform/) を使う。
[主な使い方](#主な使い方)にコマンド例を、[LangSpec の規則と試験の対応](langspec.md)に仕様を変更するときの試験の選び方を示す。

## ファイル構成

| パス | 内容 |
| --- | --- |
| `known-diffs.toml`、`known-diffs-*.toml` | 既知の差分の一覧。`kconform` は `known-diffs.toml` と、同じディレクトリの `known-diffs-*.toml` を読み、どれにも登録のない差分が 1 件でもあれば失敗する。`known-diffs-*.toml` は一時的な登録に使うファイルで、現在は 1 つもない |
| `corpus/` | `kconform extract-corpus` が `diktor/test/*.t` のヒアドキュメントから抽出した `.kel` と、その一覧 `index.tsv` |
| `transform.py` | `corpus/` に LangSpec §18 の変換を施し、前と後の結果を比べる台本(「意味を変えない変換」の節) |
| `kir-bad/` | 不正な KIR。`keleut kir` がどれも終了コード 65 で拒否することを確かめる |
| `kir-fixtures/` | KIR の各バージョンのフィクスチャ(IRSpec 14 節)。[マイナーバージョンごとのディレクトリ](kir-fixtures/README.md)に、Diktor と RustKeleut の両方のリーダが読む正しい `.kir` と `.kirt` を置く。`--suite all` のペア `dk`、`dk-ir`、`kf`、`x-ir` では `keleut run FILE.kir` が `diktor --run-ir` になるので、Diktor のリーダも同じフィクスチャを読む。`kconform kir-roundtrip` もフィクスチャを両方のリーダで読む |
| `init/`、`prim/`、`bytes/` | `keleut run` のテスト(初期化、プリミティブ、UTF-8 の文字境界、標準出力への出力の規則)。期待出力は `keleut run` の結果である |
| `float/` | `Float64` のリテラルの読み取りと、境界値の表示のテスト。絶対値が小さすぎて 0 に丸まるリテラル、最小の非正規化数と最大の有限値の前後の丸め、丸めた結果が無限大になるリテラルの拒否(LangSpec §4.2)、無限大のリテラルを持つ KIR の読み取り、接尾辞 `f64` と桁区切り、構文エラーになる表記(1 件につき 1 ファイル)を確かめる。`a * b + c` を引数の値で計算しても定数の式で計算しても丸めが変わらないことも確かめる。期待出力は `keleut run` の結果で、Diktor の構文木の評価器(構文木を直接たどって評価する。`--run-ir` も `--via-ir` も付けない実行)とも一致する |
| `depth/` | 論理的な深さのテスト(IRSpec 11 節)。`keleut run --max-depth N` で実行し、`--suite depth` でペア `dk-ir` と RustKeleut のペアを比較する |
| `oom/` | メモリ不足のときに `cancel` 節を実行して終了コード 3 で終了することのテスト。`oom.t` は 1 回の確保の上限 `N_alloc_max` を超える確保を、`shape.t` はシェイプ表を拡張できない場合を確かめる。期待出力は `keleut run` の結果である。実行の方法と既知の差分は、表の後の `oom/` の説明に書く |
| `gc/` | GC のテスト。期待出力は `keleut run` の結果で、Diktor の構文木の評価器とも一致する。確かめる内容は、表の後の `gc/` の説明に書く |
| `stack/` | ネイティブスタックのテスト。`--native-stack 512k` で、JIT コンパイルした関数が非末尾の再帰を深く重ねた後に行う構造的な `Eq` の比較と、20 万段の入れ子になった値どうしの構造的な `Eq` の比較が、どのバックエンドでも同じ結果になることを確かめる。期待出力は `keleut run` の結果で、Diktor の構文木の評価器とも一致する |
| `frame/` | スロットの多い関数のフレームのテスト。`slots.t` は、300 個の `Int32` を生存させたまま `id` を呼ぶ関数を `awk` で生成し、スロット数が 256 を超える関数がすべてのペアで同じ結果になることを確かめる。期待出力は `keleut run` の結果で、Diktor の構文木の評価器とも一致する |
| `select/` | タプルの要素の選択 `t._N` と、フィールドの除去の連鎖に続く選択のテスト。幅 1〜100 のタプルのすべての要素を、引数で受け取る形(`arg.kel`)と関数の中で作る形(`local.kel`)で読み、ほかのラベルが混ざったレコード(`mixed.kel`)からも `_item` をすべて読んで、値を照合する。`chain.kel` は、連鎖の元の式を 1 回だけ評価することと、違うラベルの除去、`let` で束縛した途中のレコード、更新と拡張を挟んだ連鎖の結果を確かめる。期待出力は `keleut run` の結果で、Diktor の構文木の評価器とも一致する |
| `effects/` | G の節(IRSpec 9.2 節の分類)の継続のキャプチャと再開のテスト(`g.t`)と、ティアの境界をまたぐ継続のキャプチャと再開のテスト(`tier.t`)。`g.t` は、生成器、深い再帰の底の yield、2 回目の resume、再開の合間の GC、G と N と T の節の組み合わせ、メソッド呼び出しと引数の多い関数の中の yield、組み込みの `Array.each` と `pinned` の中の yield と Never を返す操作を扱う。`tier.t` は、ハンドラ式の評価と継続の再開を数千回繰り返し、ティアを切り替えるペア(`kt`、`ka`、`km`)で継続のキャプチャと再開がティアの境界をまたぐようにする。期待出力は `keleut run` の結果で、Diktor の構文木の評価器とも一致する |
| `recshow/` | レコードを含む `<値>` と、長さの上限で打ち切る引数の組の表記のテスト(IRSpec 付録 B)。各値を、`cancel` 節の抑制の記録の行と、最上位の実行時エラーの行の 2 つの形式で書く。期待出力は `keleut run` の結果である。実行の方法と比較の方法は、表の後の `recshow/` の説明に書く |
| `frontend-depth/` | Rust のフロントエンド(crate `keleut-front`)の入れ子の上限のテスト(`parse.t` は `keleut dump ast`、`typecheck.t` は `keleut check`、`repl.t` は `keleut repl` で実行する)。Diktor の結果を期待値にできないので、`kconform expect` でだけ実行する |

どのテストも cram 形式の `.t` で書き、`.kel` は `.t` と同じディレクトリか、`.t` のヒアドキュメントに置く。
`.t` のコマンドは `diktor` でなく `keleut` を呼ぶ。
`keleut run` の呼び出しは、shim がペアごとに振り分ける(「ペア」の節の表の右の列)。

`Float64` は 2 つのディレクトリで確かめる。
`float/` はリテラルの読み取りと境界値の表示を、`prim/` は演算、libm、整数への変換を扱う。
値を文字列化する関数そのものは、crate `keleut-rtcore` のテスト `tests/fltcmp.rs` も、glibc の出力と比較して確かめる。

`oom/shape.t` は、レコードの拡張を 4,200 段つないだ関数を、仮想メモリを制限して(`ulimit -v 524288`)実行する。
`.kel` は制限をかけずに `keleut emit-kir` で `.kir` に変換し、制限をかけた状態では `.kir` だけを `--backend interp` で実行する。
そのため、`gc/` のコマンドと同じく、ペア `kw` と `kr-kw` でもインタプリタで実行される。
LLVM ペア(`kj`、`kt`、`ka`、`km`、`kr-kj`、`kr-kt`、`kr-ka`、`kr-km`)では shim がこのオプションを取り除いて JIT バックエンドを選ぶが、4,200 段の関数はコンパイルのコストが `JIT_COST_MAX` を超えるので、インタプリタで実行される。
JIT コードがレコードを拡張する経路 `krt_rec_op` は、`crates/keleut-cli/tests/oom_cmd.rs` の `--tier jit-only` のテストが 300 段の連鎖で確かめる。
Diktor は `oom.t` でも `shape.t` でも終了コード 0 で終了する。
そこで、Diktor で実行するペアと期待出力との差分と、RustKeleut のペアと基準のペア `dk` との差分を、既知の差分に登録してある(`oom.t` は台帳 V215、`shape.t` は台帳 V240)。

`gc/` は次のことを確かめる。

- 100 万要素のリストを、`--native-stack 512k` で作って走査できる。
- 仮想メモリを制限したとき(`ulimit -v 524288`)に、確保の合計が制限を超えるプログラムを最後まで実行でき、エフェクトの表の項目も解放される。
- 構造的な `Eq` の入れ子の比較の途中で GC を実行できる。
- バンプ割り当て中のページをちょうど使い切ったときに、スイープできる。
- 生きている浅い継続が、再利用する大きなコピー領域(継続が持つフレームのコピーを置く領域)を持ち続けない(`ulimit -v 1048576` で確かめる)。
- 巨大な文字列を並べたリストと、同じ値の共有を重ねた値の照合に失敗しても、診断の値の表記がメモリを使い尽くさない(`ulimit -v 1048576` で確かめる)。

`gc/` の `ulimit -v` を使う 5 つのコマンドは `--backend interp` を指定するので、ペア `kw` でもインタプリタで実行される。
Node は、仮想メモリを 512 MiB に制限すると起動できないからである(台帳 V215)。
LLVM ペアでは shim がこのオプションを取り除くので、ペアのバックエンドとティアの設定で実行される。

`recshow/` のうち、付録 B の 9 番(ハンドラのどの節にも一致しない)はソースから書けない。
そこで、手で書いた `nomatch.kirt` を `keleut kir asm` で `nomatch.kir` に変換して実行し、cram の中で `keleut kir dis` の出力が `nomatch.kirt` と一致することを確かめる。
`nomatch.kel` は `.kirt` を作り直すための元のソースで、どのコマンドも実行しない。
`nomatch2.kel`、`nomatch2.kirt`、`nomatch2.kir` も同じ手順で作ったもので、引数の組の表記を上限で打ち切る場合を確かめる。
`t13` は、レコードを含む表記を打ち切る場合を確かめる。残る部分は Diktor と RustKeleut で違うので、`--pairs` の比較の前に、最初のレコードの `{` より後ろを除く(「既知の差分」の節の正規化の説明)。
`--pairs` で期待出力や Diktor と比較するときは、抑制の記録の行も最上位の実行時エラーの行も、フィールドを並べ替えてから比較する。
打ち切っていない値では、フィールドの順序以外の表記の違いを検出できる。
バックエンドのグループ(`ki kj kt ka km kw` と `kr-*`)の中では正規化せずに比較するので、値を文字列化する 2 つの実装(crate keleut-rt の `Rt::show` と host の `show`)が同じ順序で書くことを検査できる。
この検査は、同じグループのペアを 2 つ以上同時に実行したときだけ行われるので、少なくとも `ki` と `kw`、`kr-ki` と `kr-kw` を同時に実行する。

`init/` の `lit.kirt`、`inst0.kirt`、`inst2.kirt`、`rev.kirt`、`rev2.kirt`、`fwd.kirt`、`fwdm.kirt` と、それぞれを `keleut kir asm` で変換した `.kir` は、ソースからは書き出せなくなる KIR の見本である。
`lit` は範囲外の数値リテラルの式(`lit_error`)を、`inst0` と `inst2` は、クロージャでない本体を持つ `def_instance`(値を束縛するメソッド)を含む。
`rev`、`rev2`、`fwd`、`fwdm` は、参照先の初期化より前に評価されうる `global` の参照(値の前方参照)を含み、読み手が初期化の検査を残すことを確かめる。
7 つとも、これらの形を受理していた版の Diktor が `--emit-ir-text` で書き出したもので、同じ版の `keleut emit-kir --text` の出力とバイト単位で一致した。
プレリュードのユニットを含む固定の見本であり、その後のプレリュードの変更には合わせない。
元のソースは、それぞれの `.kir` を実行するテスト(`init/init.t`)の説明に書いてある。

`float/` の `inf.kirt` と、それを `keleut kir asm` で変換した `inf.kir` も、ソースからは書き出せなくなる KIR の見本である。
式とパターンの両方に、無限大のビット列(`0x7ff0000000000000` と `0xfff0000000000000`)の `lit f64` を含み、読み手がこのリテラルをほかの値のリテラルと同じに読むことを確かめる。
丸めた結果が無限大になるリテラルを受理していた版の Diktor が書き出したもので、`diktor/test/float_inf.kir` と同じ内容である。
これもプレリュードのユニットを含む固定の見本であり、その後のプレリュードの変更には合わせない。
元のソースは、`float/float.t` の説明に書いてある。

## ペア

ペアは、KIR のライタ(KIR を書き出す処理系)と、その KIR を実行する処理系の組み合わせである。
本書のコードブロックの中のコメントは、ペアを「組」、バックエンドを「後段」、テストを「試験」、期待出力を「記録」、上限を「限度」、ティアを「段」と書く。
`--pairs` を省くと、現在使えるペアをすべて実行する。
`--no-default-features` でビルドした `keleut` では LLVM ペア(`kj`、`kt`、`ka`、`km`、`kr-kj`、`kr-kt`、`kr-ka`、`kr-km`)を除き、除いたペアを標準エラーに書く(本節のペア `kj` の説明を参照)。
基準のペアは、`--pairs` に書いた順序によらず、`dk` があれば `dk`、なければ `dk-ir`、それもなければ最初に挙げたペアである。
ほかのペアは基準のペアと比較する。
要約の行の「基準」が、選んだペアを示す。
どのペアも、`.t` に書いた期待出力とも比較する。

| ペア | `diktor` の実行の呼び出し | `keleut run` の呼び出し |
| --- | --- | --- |
| `dk` | 本物の diktor(構文木の評価器) | Diktor の対応する呼び出し |
| `dk-ir` | `diktor --emit-ir` の後の `diktor --run-ir` | 左の列と同じ |
| `kf` | 先に `keleut check` を実行し、型検査でエラーになる入力はその結果を返す。型検査に通れば本物の diktor に渡す | Diktor の対応する呼び出し |
| `ki` | `keleut compat-diktor --frontend diktor --backend interp --tier interp-only --` に同じ引数を渡す。`keleut run --frontend diktor` が PATH の `diktor`(shim)を `--emit-ir` で呼び、shim はその呼び出しを本物の diktor に渡す。本物の `diktor --emit-ir` の終了コードが 0 でなければ、`keleut run` は同じ終了コードで終了し、出力は `diktor --emit-ir` が書いたものだけになる | `keleut run --backend interp --tier interp-only` |
| `kj` | `ki` と同じく、`keleut compat-diktor --frontend diktor --backend jit --tier jit-only --` に同じ引数を渡す | `keleut run --backend jit --tier jit-only` |
| `kt` | `ki` と同じく、`keleut compat-diktor --frontend diktor --tier threshold=1 --` に同じ引数を渡す | `keleut run --tier threshold=1` |
| `ka` | シード 1〜8 のそれぞれで、`keleut compat-diktor --frontend diktor --tier alternating=SEED --` に同じ引数を渡す | `keleut run --tier alternating=SEED` |
| `km` | シード 1〜4 のそれぞれで、`keleut compat-diktor --frontend diktor --tier mixed=SEED --` に同じ引数を渡す | `keleut run --tier mixed=SEED` |
| `kw` | `ki` と同じく、`keleut compat-diktor --frontend diktor --backend wasm --` に同じ引数を渡す | `keleut run --backend wasm` |
| `x-ir` | `keleut emit-kir` の後の `diktor --run-ir` | 左の列と同じ |
| `kr-ki` | `keleut compat-diktor --frontend rust --backend interp --tier interp-only --` に同じ引数を渡す | `keleut run --frontend rust --backend interp --tier interp-only` |
| `kr-kj` | `keleut compat-diktor --frontend rust --backend jit --tier jit-only --` に同じ引数を渡す | `keleut run --frontend rust --backend jit --tier jit-only` |
| `kr-kt` | `keleut compat-diktor --frontend rust --tier threshold=1 --` に同じ引数を渡す | `keleut run --frontend rust --tier threshold=1` |
| `kr-ka` | シード 1〜8 のそれぞれで、`keleut compat-diktor --frontend rust --tier alternating=SEED --` に同じ引数を渡す | `keleut run --frontend rust --tier alternating=SEED` |
| `kr-km` | シード 1〜4 のそれぞれで、`keleut compat-diktor --frontend rust --tier mixed=SEED --` に同じ引数を渡す | `keleut run --frontend rust --tier mixed=SEED` |
| `kr-kw` | `keleut compat-diktor --frontend rust --backend wasm --` に同じ引数を渡す | `keleut run --frontend rust --backend wasm` |

表の「`diktor` の実行の呼び出し」の列は、Diktor の実行の呼び出し(オプションなしか、`--prelude`、`--no-prelude`、`--import-path`、`--strict-exhaustive` だけを付けた呼び出し)の転送先である。
`keleut compat-diktor` は、`--` の前に置いたペアのオプションをバックエンドのオプションとして読み、`--` の後の Diktor のオプションを Diktor と同じように解釈して、`keleut run` の処理を実行する。
入力ファイルは、名前が `.kir` で終わっていても、Diktor と同じくソースとして読む。
入力ファイルの後の `--` はプログラム引数の区切りである。
shim はそれ以降の引数をオプションやファイル名の判定に使わず、`dk-ir` と `x-ir` では KIR の実行時にだけ渡す。
UTF-8 でない引数を含む呼び出しは、どのペアでも本物の diktor に渡す。
keleut は UTF-8 でない引数を使い方のエラーにするからである。
`ki` から `kr-kw` までのペアでも、`--type-check` は `keleut check`、`--dump-tokens` と `--dump-ast` は `keleut dump`、`--repl` は `keleut repl` に転送し、使い方のエラーになる呼び出しは本物の diktor に渡す。

`keleut run` の既定のフロントエンドは Rust(`--frontend rust`)である。
Diktor が KIR を書くペア(`ki`、`kj`、`kt`、`ka`、`km`、`kw`)は、ペアのオプションの先頭に `--frontend diktor` を置く。
これらのペアでは、表の右の列の `keleut run` にも、このオプションが先頭に付く。
`.t` の中の `keleut run FILE.kel` は、`--frontend diktor` が付くと PATH の `diktor`(shim)を `--emit-ir` で呼び、shim はその呼び出しを本物の diktor に渡す。
kconform は `.t` を実行するシェルの環境から `KELEUT_DIKTOR` を取り除くので、`keleut run` は必ず shim を呼ぶ。
`kconform expect` が `keleut run` に追加するオプション(ペア `ki` と同じ)にも `--frontend diktor` が入っている。

ペア `kf` は、Rust のフロントエンド(crate `keleut-front`。`keleut dump` と `keleut check` が使う)を Diktor と比較する。
ペア `ki` は、Diktor が書いた KIR を RustKeleut のインタプリタで実行し、バックエンドだけを比較する。
ペア `kw` は、同じ KIR を WasmGC バックエンド(crate `keleut-wasm`。Node 26.9.0 以上で動く)で実行する。
`kw` の shim の振り分けは `ki` と同じである。

ペア `kj` は、同じ KIR を LLVM の JIT バックエンド(crate `keleut-llvm`)で実行する。
JIT コンパイルできる関数は、`handle`、`resume`、`perform` を含む関数も含めて、最初に呼ぶときにコンパイルし、JIT コードで実行する。
`kj` の shim の振り分けは `ki` と同じである。
ペア `kt`、`ka`、`km` は、同じ KIR を、ティアを切り替える設定で実行する。
`kt` は、インタプリタで 1 回呼んだ関数を、コンパイルスレッドで完了を待たずにコンパイルする。
`ka` は、JIT コンパイルした関数に入るたびに、シードから決まる擬似乱数でティアを選ぶ。
`km` は、シードで決まる半分の関数だけをコンパイルする。
これらのペアのオプションは `--tier` が `interp-only` でなく、`--backend` を含まないので、`keleut run` はバックエンド `jit` で実行する。
`ka` と `km` はシードごとに別の構成として実行し、既知の差分の一覧ではシードを付けない名前で照合する。

`kj` は、feature `llvm` を有効にしてビルドした `keleut` でだけ実行できる。
`llvm` は既定の feature なので、`cargo build --release` でビルドした `keleut` で実行できる。
`cargo build --release --no-default-features` でビルドした `keleut` では、どのコマンドも未実装を表す終了コード 4 で終了する。
`kt`、`ka`、`km` も同じである。
kconform は `keleut --version` の `backends:` の行で、`keleut` がバックエンド `jit` を持つかどうかを調べる。
持たないとき、`--pairs` を省いた実行はこれらのペアを除き、除いたペアを標準エラーに書く。
`--pairs` でこれらのペアを指定した実行は、使い方のエラー(終了コード 64)で終了する。

ペア `kr-ki` は、Rust のフロントエンドが書いた KIR をインタプリタで実行する。
KIR は `keleut run --frontend rust` がプロセスの中で書き、ファイルを経由しない。
ペア `kr-kj`、`kr-kt`、`kr-ka`、`kr-km`、`kr-kw` は、同じく Rust のフロントエンドが書いた KIR を、それぞれ `kj`、`kt`、`ka`、`km`、`kw` と同じバックエンドの設定で実行する。
`kr-ka` と `kr-km` は、`ka` と `km` と同じく、シードごとに別の構成として実行する。
`kr-kj`、`kr-kt`、`kr-ka`、`kr-km` は、`kj` と同じく feature `llvm` を有効にしてビルドした `keleut` でだけ実行でき、`--no-default-features` でビルドした `keleut` での扱いも `kj` と同じである。

`kw` で V8 のヒープそのものが尽きたときは、Node が SIGABRT で終了し、`keleut run` は終了コード 3 でなく 70 で終了する。
このとき `cancel` 節は実行されず、ホストのバッファに残っていた標準出力は失われる。
`ERROR(OutOfMemory)` と終了コード 3 になるのは、`N_alloc_max` を超える確保と、ホストが線形メモリを拡張できないためにシェイプ表を作れないか拡張できないときだけである。
`oom/oom.t` は前者を確かめ、後者は `crates/keleut-cli/tests/wasm_cmd.rs` が、テスト用に線形メモリの拡張を制限する `KELEUT_TEST_WASM_MEM_GROW` で確かめる。
ホストが文字列の受け渡しに使う 64 KiB のバッファは起動時に確保して拡張しないので、シェイプ表が線形メモリを使い切った後でも、`cancel` 節は出力できる。
V8 のヒープが尽きて終了コード 70 で終了することは、§15.5 との既知の相違(台帳 V215)で、既知の差分には登録していない。

LLVM ペア(`kj`、`kt`、`ka`、`km`、`kr-kj`、`kr-kt`、`kr-ka`、`kr-km`)でも、プロセスのメモリ(仮想メモリの制限、Rust と LLVM のヒープ)が尽きると、`keleut run` は終了コード 3 でなく SIGABRT(終了コード 134)で終了することがある。
このときも `cancel` 節は実行されず、バッファに残っていた標準出力は失われる。
異常終了する箇所は、LLVM の中の確保(ORC の `JIT session error: Cannot allocate memory` の後の確保の失敗)のことも、`Interp::fx_call` の `Vec` のように失敗を返さない小さな確保のこともある。
`ERROR(OutOfMemory)` と終了コード 3 を保証するのは、GC のヒープが尽きたときと、`N_alloc_max` を超える確保だけである。
V215 と同じく既知の相違として扱い、差分テストには入れず、既知の差分にも登録していない。

shim はペアのオプションを先に、コマンドの引数を後に並べ、`keleut run` は後に書いたオプションを優先する。
LLVM ペア(`kj`、`kt`、`ka`、`km`、`kr-kj`、`kr-kt`、`kr-ka`、`kr-km`)では、shim がコマンドの `--backend` を取り除き、ペアのバックエンドで実行する。
shim は、LLVM ペアかどうかを、ペアの名前でなくペアのオプションで判別する。
`--backend jit` があるか、`--backend` がなく `interp-only` でない `--tier` があれば、LLVM ペアである。
それ以外のペアでは、コマンドの `--backend` がペアのバックエンドより優先される。
どちらの場合も、ペアのバックエンドと違う `--backend` を書いたコマンドを、kconform は `ペアのバックエンドの上書き` の行で報告する。
現在は、`gc/gc.t` の `ulimit -v` を使う 5 つのコマンドと、`oom/shape.t` の `ulimit -v` を使うコマンドが報告される。
これらのコマンドは、ペア `kw` ではインタプリタで実行されるので WasmGC バックエンドの比較にならず、LLVM ペアでは `--backend` を取り除かれて、ペアのバックエンドとティアの設定で実行される。

`dk`、`dk-ir`、`x-ir` を除くすべてのペア(`kf`、RustKeleut のバックエンドのペア、`kr-*`)は、`--dump-tokens` と `--dump-ast` の呼び出しを `keleut dump` に、`--type-check` の呼び出しを `keleut check` に転送する。
`dk`、`dk-ir`、`x-ir` は、これらを本物の diktor に渡す。
`--type-check` を含まず `--strict-exhaustive` を含む呼び出しは、Diktor がプログラムを実行するので、ペア `dk-ir` と `ki` では実行の呼び出しとして振り分ける。
Diktor の IR のオプション(`--emit-ir`、`--run-ir`、`--max-depth` など)を含む呼び出しは、ペア `x-ir` の KIR の書き出しを除いて、本物の diktor に渡す。
`--repl` の呼び出しは、RustKeleut のバックエンドのペア(`ki`、`kj`、`kw`、`kr-ki` など)では、ペアのオプションと `--no-prelude`、`--prelude` を付けて `keleut repl` に転送し、`dk`、`dk-ir`、`kf`、`x-ir` では本物の diktor に渡す。
型検査と REPL の呼び出しに `--type-details` があれば、転送先でも同じオプションを使う。
通常表示と詳細表示の比較例は [type_details.t](../../diktor/test/type_details.t) にある。
`keleut repl` はペアのオプション(`--backend`、`--tier`、`--frontend`)を受け付けて無視し、Rust のフロントエンドとインタプリタで実行する。
そのため、どのバックエンドのペアでも REPL のブロックの出力は同じになり、バックエンドのペアが互いに完全に一致するという条件を REPL のブロックでも満たす。
ペア `ki` でも、REPL の KIR のライタは Rust のフロントエンドである。
入力ファイルを渡した `--repl` の呼び出し(使い方のエラー)は、どのペアでも本物の diktor に渡す。

`--extra=FLAG` は、RustKeleut のバックエンドのペア(`ki`、`kw`、`kr-ki` など)が実行するすべての `keleut run` と `keleut repl` に `FLAG` を追加する。
`keleut repl` では、`--native-stack` はフロントエンドのスレッドのスタックサイズを指定する。
リリースビルドでは `--extra=--native-stack 512k` で構文解析の入れ子の上限が 128 段に下がり、デバッグビルドでは `keleut repl` が使い方のエラー(終了コード 64)で終了する。
GC を重点的にテストするときは `--extra=--gc-stress` を付ける。
`keleut run --gc-stress` は、確保箇所(最上段のフレームの関数と点の組)を初めて通る確保では必ず GC を実行し、それ以外では、前回の GC の処理量を W として、確保を約 W / 64 回行うごとに GC を実行する。
この間隔には擬似乱数で変動を加える。
実行したどの確保箇所でも少なくとも 1 回は GC を実行するが、確保のたびに GC を実行するわけではない。
呼び出し元のフレームのルートがテストされるのは、そのフレームが中断している間に GC が起きたときだけである。
`--gc-stress` が有効なのはインタプリタと JIT(`--backend interp` と `jit`)だけである。
`keleut run` の `--native-stack` は、インタプリタと JIT のスタックのほかに、Rust のフロントエンドのスレッドと、KIR の読み込みと検証のスレッドのスタックサイズも決める。
`--backend wasm` はどちらのオプションも受け付けるが、バックエンドには使わない。
GC は V8 が行い、Node のスタックサイズは深さの上限 L から決めるからである。
そのため、`--extra=--gc-stress` を付けてもペア `kw` の GC はテストされない。
`keleut run` を Diktor で実行するペア(`dk`、`dk-ir`、`kf`、`x-ir`)では、テキストの KIR(`.kirt`)の実行を shim が拒否し、終了コード 4 で終了する。
`diktor --run-ir` はバイナリの KIR しか読めないからである。

## スイート

`--suite all`(既定)は、`diktor/test/*.t` の全ブロック、コーパスの全件、`conformance/` のうち `corpus/`、`depth/`、`frontend-depth/` を除くすべての `.t` を実行する。
コーパスには期待出力がないので、ペアが 2 つ以上のときだけ実行し、ペアの間でだけ比較する。
`--suite depth` は `conformance/depth/` だけを実行する。
`dk` と `kf` は Diktor の構文木の評価器で実行するので、`keleut run --max-depth` の上限が適用されない。
そのため、深さのテストは `dk-ir` と RustKeleut のペアで比較し、`--pairs` を省くと `dk` と `kf` を除いたペアを実行して `dk-ir` を基準にする。
`--pairs` に `dk` か `kf` を書くと終了コード 64 で終了する。
`--suite depth` を LLVM ペア(`--pairs` を省いたときの既定のペアにも含まれる)で実行するときは、`--jobs` を 6 程度にする。
32 コア、31 GB のマシンで既定の並列数(CPU の数)にすると、ペア `ka` と `kr-ka` の `depth/gresume.t` がメモリ不足になり、OOM killer に強制終了される(終了コード 137)。
深さのテストでは、どのペアでも、終了コード 70 を失敗として扱う。
スタック残量の検査で終了したときの終了コードだからである(原因は調べないので、ほかの内部エラーの 70 も失敗になる)。
どのスイートでも、実行するテストが 1 つもなければ終了コード 1 で終了する。
`FILES` を与えたときは、スイートの代わりにその `.t` と `.kel` を実行する。

## 既知の差分

既知の差分の一覧は、TOML のサブセットで書く。
`kconform` は `known-diffs.toml` と、同じディレクトリの `known-diffs-*.toml` を名前順に読む。
`--known-diffs FILE` を与えたときは、そのファイルだけを読む。

```toml
[[diff]]
file = "diktor/test/run_exit.t"   # 試験のパスの末尾。コーパスなら conformance/corpus/DIR/NNNN-NAME.kel
line = 168                        # `  $ ` の行の番号。コーパスは 1
pairs = ["dk-ir", "ki"]           # 差のある組(`*` はすべての組)
reason = "上限は I(§15.5)"
ledger = "V213"
when = "any"                      # "any"、"unimplemented"、"prefix" のどれか
against = "record"                # 省略できる。"record" か "pair"
```

`ledger` には課題を識別する V 番号を書く。
新しい差分を登録するときは、原因と該当する条件を `reason` に書き、変更理由と番号をコミットにも残す。
過去の V 番号は親リポジトリの直下で `git grep -n -w V213 20bb7deb -- 'doc/log/*.md'` のように調べられる。
ペアの間の差分は、基準でない側のペアの名前で照合する。
RustKeleut のバックエンドのペア(`ki kj kt ka km kw`。`ka` と `km` はシードごとの個々の構成)は、既知の差分の一覧に関係なく、互いに完全に一致しなければならない。
Rust のフロントエンドを使うペア(`kr-ki kr-kj kr-kt kr-ka kr-km kr-kw`。`kr-ka` と `kr-km` はシードごとの個々の構成)も、互いに完全に一致しなければならない。
`kconform` は、ライタごとに 2 つのグループ(`ki kj kt ka km kw` と `kr-*`)を作り、グループごとにエラーのない最初のペアを基準にして、ほかのペアの結果を正規化せずに比較する。
ライタの違うペア(`ki` と `kr-ki` など)は、診断メッセージの接頭辞が違ってよい(台帳 V217)ので、この方法では比較しない。
バックエンドの間の差分は、一覧のどの項目にも該当せず、すべて未登録の差分として数える。
`when` がどの値の項目も、バックエンドの間の差分には該当しない。
`when` は、項目が該当する条件を決める。
`when` は省略できない。
`"any"`、`"unimplemented"`、`"prefix"` のどれかを書く。
`when = "any"` の項目は、差分の内容を見ずに該当する。
内容を縛れない差分(台帳 V213、V215、V240)に使う。
`when = "prefix"` の項目は、比較対象とそのペアの結果の行数が同じで、違う行がどれも、一方が `diktor: `、他方が `keleut: ` で始まり、その後ろが同じであるときだけ該当する。
違う行の向きは、すべて同じでなければならない。
終了コードの行(`[N]`)も行として比べるので、終了コードが違えば該当しない。
診断の接頭辞だけが違う差分(台帳 V217)は、この条件を付けて登録する。
接頭辞を全体の正規化で同一視しないのは、cram の出力では、診断の行とプログラムが書いた行を区別できないからである。
`when = "unimplemented"` の項目は、そのペアの結果が `keleut: 未実装` の行を含み、その行より前の行が比較対象の先頭の行と(`--pairs` では正規化の後で)一致するときだけ該当する。
未実装の機能を実行しようとして終了コード 4 で終了するブロックを、一時的に登録するために使う。
未実装の機能に達する前の出力の違いと、未実装の機能に達しなくなったブロックの差分は隠さない。
`when = "unimplemented"` の項目は現在 1 つもない。
`when = "prefix"` は V217 の 37 項目が、`when = "any"` は残りの 43 項目が持つ。
`when = "any"` の項目のうち、`diktor/test` の V213 の 35 項目は `against` を省いているので、該当するペアの結果を何も縛らない。
この 35 個のコマンドでは、`kr-*` のグループの全体、`ki`〜`kw` のグループの全体、`kf`、`x-ir`、`dk-ir` の結果が何に変わっても、差分にならない(グループの中の食い違いは差分になる)。
Diktor が加わるペアの結果が OCaml のスタックの上限で決まり、同じ機械でも該当する項目としない項目があるので、条件を狭めていない。
同じ意図のテストは、期待出力つきで `depth/` と `frontend-depth/` に置いてある。
`against` は、項目が許す比較を決める。
`against = "record"` の項目は期待出力との差分だけに、`against = "pair"` の項目は基準のペアとの差分だけに該当し、省くと両方に該当する。
期待出力が `keleut run` の結果である `conformance/bytes/` では、期待出力と違うのは Diktor で実行するペアで、基準のペア `dk` と違うのはペア `ki` なので、2 つを分けて登録する。
`kconform expect` は期待出力とだけ比較するので、`against = "pair"` の項目を使わない。

項目の行がコマンドの行を指していなければ、`kconform` は終了コード 64 で終了する。
次の項目もエラーで、`kconform` は終了コード 64 で終了する。

- ペアの名前が、`*`、「ペア」の節の表にある名前、`kr-` で始まる名前のどれでもない項目
- 台帳の番号が `V` と数字の形式でない項目
- ファイル、行、ペアが同じで、許す比較が重なる項目(一覧のファイルをまたいでも調べる。`when` が違っていてもエラーにする。内容を見ない項目を並べると、`when = "prefix"` の条件が効かなくなるからである)
- `when` のない項目
- 同じキーを 2 回書いた項目(後の値で上書きすると、`when = "prefix"` の後ろに `when = "any"` を書いて条件を消せるからである)

重なりは、項目に書いたファイルの綴りとペアの綴りが同じかどうかだけで調べる。
`pairs = ["*"]` の項目と個別のペアの項目、パスの末尾の綴りが違う項目(`diktor/test/eval.t` と `test/eval.t`)は、同じコマンドに該当しても重なりとして見つからず、一覧で先にある項目が使われる。

`FILES` を与えずにスイートを実行するときは、どのテストのファイル(`diktor/test`、`conformance/` のすべての `.t`、コーパス)にも該当しない項目もエラーにする。
`--verbose` は、該当した既知の差分、使われなかった既知の差分、正規化の前だけの不一致を表示する。

`known-diffs.toml` の、ペア `ki` を挙げる項目にはペア `kw` も挙げてある。
2 つのバックエンドは互いに一致するので、`ki` と期待出力や Diktor との差分は、`kw` にも同じように現れるからである。

REPL の表示の行(`名前 : 型 = 値`)でレコードのフィールドを並べる順序は、処理系が決める。
Diktor はレコードを作った順に書き、`keleut repl` は表示する型にフィールドが並ぶ順(レイアウトを持たない値ではラベルのバイト列の順)に書くので、`diktor/test` の `--repl` のブロックがこの順序だけで違うことがある。
どちらも、長い値の表示は、診断の `<値>` と同じ 32,768 バイトの上限で打ち切る。
現在のテストスイートには該当するコマンドがなく、`known-diffs.toml` に項目を置いていない。
該当するコマンドが現れたら、そのコマンドをペア `ki`〜`kw` と `kr-*` の 12 ペアで登録し、台帳を V221、理由を「処理系が決める表示の順序の差分」とする。
正規化でこの順序を並べ替えることはしない。
cram は標準出力と標準エラーを 1 本にまとめて読むので、REPL の表示の行とプログラムが書いた行を区別できず、並べ替えると評価の結果の本当の差分を隠すことがあるからである。

`--pairs` の実行では、期待出力との比較と基準のペアとの比較の前に、両方の行を次の規則で正規化する。
`kconform expect` では正規化せず、後処理をした行(「出力の後処理」の節)を、期待出力の行とそのまま比較する。
`実行時エラー: ` または `cancel 節で例外が抑制されました: ` の直後に付録 B の 3 番、4 番、9 番のメッセージ(`パターンに値が一致しません: `、`match のどの節にも一致しません: `、`handle のどの節にも一致しません: `)が続く行では、その後ろの `<値>` に含まれるレコードのフィールドを、ラベルのバイト列の順に安定に並べ替える(`kconform::fieldsort`)。
IRSpec 付録 B が、ラベルの違うフィールドどうしの順序をリーダに任せているからである。
Diktor は値を作った順に書き、RustKeleut は正準なレイアウトの順に書くので、並べ替えないと、順序だけの差分が未登録の差分になる。
32,768 バイトを超える `<値>` は、Diktor も RustKeleut も途中で打ち切り、末尾に `…(以下省略)` を付ける(付録 B)。
打ち切った後に残る部分はフィールドの順序で変わり、並べ替えてもそろわないので、レコードを含むときは、最初のレコードの `{`(文字列の中のものを除く)より後ろを除いて比較する。
レコードを含まない打ち切った `<値>` は、残った部分の全体を比較する。
トークンに区切れない値(閉じていない文字列、対応しない括弧など)の行は並べ替えない。
ほかの行は変えないので、診断と警告の文言も、行の全体を比較する。
2 つの実装の文言を違えたまま残すときは、既知の差分に登録する。
接頭辞だけの違いなら `when = "prefix"` を付ける。

この正規化のために、`--pairs` の比較は次の違いを見落とす。
プログラムが上の形式の行を標準出力に書くと、cram の出力からは処理系の診断と区別できないので、その行も正規化する。
そのため、違いがレコードのフィールドの順序だけにあるときと、打ち切りの印の付いた値の最初の `{` より後ろだけにあるときは、差分にならない。
ライタごとのバックエンドのグループの中の比較には、この正規化を適用しない。
正規化とは別に、出力を `.t` の行の形にするときに失われる違いがあり、「出力の後処理」の節に書く。

## シェルの前提

kconform は、`.t` のコマンドを PATH の `sh` で実行する。
dune の cram も同じである。
そのため、`.t` のコマンドは POSIX の `sh` の範囲で書く。

- `printf` の書式では、バイトを 3 桁の 8 進表記(`\101`)で書く。`\xHH`、`\u`、`\e`、`\c` は使わない。
- `echo -e`、`echo -n`、`[[`、`$'...'` は使わない。

`cargo test -p kconform` のテスト(`crates/kconform/src/posix.rs`)が、`diktor/test/*.t` とこのディレクトリの `.t` を読み、上の書き方を拒否する。
ヒアドキュメントの本体は調べない。
検査は `printf` という語を含む行の全体を見るので、書式でない引数や、同じ行の別のコマンドに書いた `\x` なども拒否する。
そういうデータは、ヒアドキュメントで書く。

シェルの言語の外では、次のものを前提にする。

- `sh` の `ulimit -v`(`gc/gc.t`、`oom/shape.t`)。POSIX の外だが、bash にも dash にもある。
- `bash`。`diktor/test/verify_fixes.t` の 1 つのコマンドが、`PIPESTATUS` を使うために `bash -c` を呼ぶ。
- GNU の coreutils、diffutils(`cmp`、`diff`)、sed、grep、awk と、python3。

`sh` が bash の場合と、dash 0.5.13.5 の場合の両方で、テストが通ることを確かめた。
シェル自身のエラーメッセージ(存在しないコマンド、リダイレクトの失敗、`cd` の失敗)と終了コードは `sh` の実装ごとに違うので、期待出力に入れない。
`#!/bin/sh` で始まるスクリプト(kconform の shim など)は、PATH ではなく `/bin/sh` で動く。

## 出力の後処理

各コマンドの出力は、dune 3.21.1 の cram と同じ順序で後処理する。
まず端末の色の指定を取り除く。
次に、`/` で始まり、空白、改行、CR、タブ、`:` を含まない単語ごとに、単語の先頭が `TMPDIR` の値なら `$TMPDIR` に、作業ディレクトリなら `$TESTCASE_ROOT` に、1 度だけ置き換える。
単語の途中に現れるパスは置き換えない。
単語の区切り方と `$TESTCASE_ROOT` への置き換えは dune と同じである。
`$TMPDIR` への置き換えは kconform だけが行う。
dune のテストのシェルの `TMPDIR` は dune が作る `/tmp/build_*_dune` で、dune はこれを置き換えない。
最後に、シェルのエラーメッセージの先頭にあるスクリプトの位置を取り除く。

行は LF で区切り、LF の直前の CR を 1 つ取り除く。
LF で終わらない最後の部分は、CR 1 つだけなら捨てる。
これは `diktor/test/via_ir_run.py` と同じ規則である。

比較は、こうして得た行と、終了コードの行の並びで行う。
終了コードが 0 でないコマンドでは、出力の行の後に `[N]`(N は終了コード)の行を加える。
そのため、次の違いは、`kconform expect` でも、`--pairs` のどの比較でも差分にならない。

- 最後の行が空でなく、CR でも終わらないときに、その行が LF で終わるかどうか。`a` だけを書くコマンドと、`a` と LF を書くコマンドは、どちらも `a` の 1 行になる。
- 出力の最後の `[N]` の行と、終了コード N。`[3]` の行を書いて終了コード 0 で終了するコマンドと、何も書かずに終了コード 3 で終了するコマンドは、どちらも `[3]` の 1 行になる。

これらの違いを確かめるテストでは、違いを出力の行に表す。
終了コードは `echo "exit: $?"` で書き、最後の LF の有無は `od -c` などを通して書く。

`.t` の読み方も dune 3.21.1 の cram と同じで、`via_ir_run.py` の `parse_cram` と同じく、行ごとに 3 つの状態を遷移する。
コメントの行の後に続く、2 つの空白で始まる行は、どのコマンドにも属さない。
コマンドの出力の後の空白 1 つだけの行も、その次が `  $ ` の行であれば、どのコマンドにも属さない。
dune はこれらの行を捨て、捨てた行は dune では期待出力との差分になる。
kconform も、これらの行を期待出力との差分として報告する。

## コーパス

`corpus/` は生成物だが、リポジトリに置く。
`--suite all` と `kconform kir-roundtrip` が、同じ内容のコーパスを使うためである。
`diktor/test` を変えたら `kconform extract-corpus` で作り直す。
`kconform extract-corpus --check` は、コーパスが `diktor/test` と食い違っていれば終了コード 1 で終了する。

`index.tsv` の各行は、コーパスの中のパス、抽出元(`テスト.t:行`)、オプションである。
オプションは、同じ `.t` の後ろのコマンドのうち、そのファイルを引数に取る最初の `diktor` の呼び出しから取る。
そのような呼び出しがないファイルは、オプションの列を `?` にする。
`--suite all` は、各ファイルを `diktor オプション FILE` の 1 つのコマンドとして実行する(`オプション` は `index.tsv` のそのファイルの行のオプションで、`?` なら何も付けない)。
`kir-roundtrip` は、各ファイルを `index.tsv` のオプションで KIR に書き出す。
オプションが `?` のファイルは、オプションなしで書き出し、失敗すれば(終了コードが 0 でなければ)`--no-prelude` を付けてやり直す。

## 意味を変えない変換

`transform.py` は、`corpus/` のプログラムに LangSpec §18 の変換を施し、変換の前と後で受理と評価の結果を比べる。
変換は、改名、フィールドの省略記法の展開、隣り合う文と再帰群の並べ替え、ラベルの並べ替え、型エイリアスへの置き換えである。
処理系どうしの比較ではないので、1 つのコマンドだけでも検査できる。
コーパスのプログラムは引数なしで実行し、終了コードと標準出力を比較する。
文と再帰群の並べ替え（`swap`、`rec`）では、どちらの方向でも受理が変われば違いに数える。
両方とも受理したときは、`--type-details` が表示する名前ごとの型も比較する。
このため、`--impl` には Diktor の実行ファイルか `keleut run` を指定する。
引数を取り、標準エラーに書いて明示的に終了するプログラムの書き換えは [stdlib_cmd.rs](../crates/keleut-cli/tests/stdlib_cmd.rs) で調べる。

```sh
cargo build --release
python3 conformance/transform.py \
  --impl ../diktor/_build/install/default/bin/diktor \
  --impl 'target/release/keleut run' \
  --work ~/keleut-transform
```

- 違いがあれば、その組を `--work` のディレクトリに残し、終了コード 1 で終わる。残すファイルの名前は、`コーパスのパス.種類.通し番号.a.kel`(前)と `.b.kel`(後)である。
- 変換した組と、両方とも受理された組の数を、種類ごとに表示する。
- 「型が違う」の列は、`swap` と `rec` で、型、制約、変数の共有関係やカインドが異なる組と、詳細表示に失敗した組の数である。
  名前の順は無視し、同名の再束縛の順は保つ。
  位置の補足、警告、名前のない式文は型の比較から除く。
  違いがあれば、両方の型表示を `.diag` に記録する。
  局所名の型やインスタンスの選択は、外に現れる型と実行結果を通じて調べる。
- 乱数の種は `--seed`、変換の種類は `--only`、並列の数は `--jobs`(既定は 6)で選ぶ。
- ラベルの並べ替えには、並びを全部同時に並べ替える `label` と、1 つだけ並べ替える `label1` がある。全部同時に並べ替えると、2 つの変化が打ち消し合うことがあるからである。`label1` は、並びが 2 つ以上あるプログラムで、並びごとに 1 組を作る。
- 並べ替える並びは、型(注釈、型エイリアスの右辺、コンストラクタのフィールド)と、レコードのパターン(`case` の節、`let` と `with` の左辺、関数束縛と無名関数の引数)に書いたものである。
- `--fault` は、§18 の条件を 1 つ外して変換する(`rename`、`label`、`cond1`、`cond2`、`cond3`)。違いを検出できることの確認に使う。`--fault kind` は、作るエイリアスにカインドの注釈を書かない。
- 終了コードが 0、1、3 のどれでもない結果は、前と後が同じでも、変換の種類によらず違いとして報告する。
- ただし、変換する前のコーパスのプログラムが同じ終了コード 2(構文エラー)か 4(未実装の構文)で終わる組は、違いに数えず、「元が異常」に数える。
- 型エイリアスへの置き換えで作るエイリアスには、置き換える式の位置から決めたカインドを注釈する。リージョンの位置の式と、`VariantRow` のパラメータへの型引数に書いた `{}` は置き換えない(LangSpec §18.4)。
- 足したエイリアスの宣言だけで拒否になる組は、「宣言で拒否」として報告し、違いと同じく終了コード 1 で終わる。
- 改名では、プレリュードの値、メソッド、操作の名前と同じ綴りを、変える前と後のどちらにも使わない。
- 改名の新しい綴りと、足すエイリアスの名前は、ソースの識別子とプレリュードの名前のどれとも違うものを選ぶ。
- 基本型をエイリアスに置き換える変換は、基本型の綴りを宣言し直すか、型パラメータに使うプログラムを見送る。出現がどの宣言を指すかを、字句から決められないからである。見送った数は、最初の行に表示する。
- 変換の場所を字句から判別できないときは変換しない。複数のファイルからなるプログラムと、`--prelude` や `--import-path` を使うプログラムの大半は対象にならない。

`transform.py` は、§18 の保証のほかに、次の 2 つも検査する。
診断と警告のメッセージは評価の結果に含まれない(LangSpec §18)ので、どれも §18 の違反ではない。
型検査が書いた順に依存する箇所の手掛かりになるので、違いと同じく、組を `--work` のディレクトリに残して終了コード 1 で終わる。
残した組には、2 つの標準エラーを書いたファイル(`.diag`)を添える。

- 「診断が違う」: `label`、`label1`、`base` の、前も後も拒否される組で、標準エラーの診断を比べる。ファイル名と位置を除き、`base` のエイリアスの名前を基本型に戻し、行ごとに単語を整列して比べる。単語を整列するのは、型の表示の中のラベルの順と、型変数の名前の振り直しを違いに数えないためである。拒否されたプログラムが警告も出すときは、警告の行は最初の「。」までを比べる。「。」より後ろの反例は、ラベルを並べ替えると別の値に替わることがあるからである。
- 「警告が違う」: 前も後も受理される組で、警告の種類(`⚠` で始まる行の最初の「。」まで)の多重集合を比べる。表の「警告のある組」は、受理どうしの組のうち、前か後に警告のある組の数で、「警告が違う」と「既知の警告」の組を含む。
- `--fault` を付けた実行では、この 2 つの検査と型の比較を行わない。

診断や警告に違いが出たときも、残った組と `.diag` を読む。
「診断が違う」では、拒否の理由が入れ替わっていないか(前と後で、別の箇所を別の理由で拒否していないか)を調べる。
処理系の誤りなら直す。
残すと決めた違いは、`transform.py` の検査ごとの表(`KNOWN_DIAG`、`KNOWN_WARN`)に、番号を除いたコーパスのパスと変換の種類をキーにして、理由とともに載せる。
`label1`、`alias`、`swap` は 1 つずつ変える種類なので、1 つのキーが、そのファイルのその種類の組の全部を、その検査に限って既知にする。載せるときは、理由に、載せた時点の組の数を書く。
警告の文言を変えるときは、警告の種類の分け方(最初の「。」まで)が保たれることを確かめる。

仕様が保証の外に置く違いを出すプログラムは、コーパスに取り出されない書き方で試験に置く。
節が 2 つ以上の `match` の警告は、型に書いたフィールドの順で変わることがあり、型を調べる量が処理系の上限を超える型を引数に取る操作では、ハンドラの受理もフィールドの順で変わることがある(LangSpec §18 の前書き)。
`diktor/test/op_total.t` は、この 2 つの形のプログラムを、ヒアドキュメントで書かずに台本で生成する。
ヒアドキュメントで書くと、`label` と `label1` が、前者を「警告が違う」、後者を違いと報告する。

この検査は `kconform` にも `cargo test` にも入っていない。
CI の `light` が、2 つの実装に毎回掛ける。
手元では、LangSpec §18 か、型検査を変えたときに実行する。
`diktor/test/gen_rename.t`、`gen_reorder.t`、`gen_reorder2.t`、`gen_labels.t`、`gen_alias.t` は、生成したプログラムで同じ保証を検査する。
`diktor/test/gen_single.t` は、パターンが 1 つだけの位置(LangSpec §11.2 と §13.4)のプログラムを、位置、型の形、書き方、型のラベルの順とパターンのラベルの順のすべての組み合わせで作り、受理と警告の数を、仕様の文から計算した期待と比べる。
`diktor/test/gen_repl.t` は、対話的な実行で受理されなかった入力の列を作り、後に続く入力の結果が変わらないこと(§18.5)を検査する。
この 2 つは、組み合わせをすべて作るので、乱数の種を持たない。
`diktor/test/delegation.t` は、LangSpec が 2 つ以上の種類の位置に 1 つの規則を当てはめると書いている形(`{ case ... }` と `match`、穴と再開しない操作の `perform`、省略した `@` と `@ {}`、同じファイルで宣言したエフェクトと import したエフェクト、`#Pair(a, b)` と `#Pair((a, b))`、パターンが 1 つだけの位置と節が 1 つの `match`、インスタンスのメソッドの本体と仮引数に型を注釈した関数、無名関数と末尾ブロックと `with` が作る無名関数)を、位置の種類ごとに書いて結果を比べる。
複数の構文に同じ規則を適用する箇所と、各変換の試験範囲は [LangSpec の規則と試験の対応](langspec.md) にまとめた。

## 主な使い方

`rustkeleut/` で次のように実行する。

```sh
cargo build --release
target/release/kconform --pairs dk,ki --suite all              # Diktor と keleut run を比べる
target/release/kconform                                        # 使える組をすべて走らせる(--no-default-features の keleut では LLVM の組を除く)
target/release/kconform --pairs ki,kj --suite all              # JIT をインタプリタと比べる
target/release/kconform --pairs ki,kj,kt,ka,km --suite all     # 段の切り替えの組も比べる
target/release/kconform --pairs dk --check-shim ../diktor/test/*.t  # shim が本物の diktor に渡すことの自己検査
target/release/kconform --pairs dk,kr-ki --suite all           # Rust のフロントエンドとインタプリタを Diktor と比べる
target/release/kconform --pairs dk,kr-ki,kr-kj,kr-kt,kr-ka,kr-km,kr-kw,x-ir --suite all  # Rust のフロントエンドを各後段で比べる
target/release/kconform expect conformance/frontend-depth/repl.t  # REPL が限度の後で入力を続けること
target/release/kconform expect conformance/kir-bad/*.t         # 記録した期待とだけ比べる
target/release/kconform kir-roundtrip                          # コーパスの全件で KIR を往復させる
target/release/kconform extract-corpus                         # コーパスを作り直す
```

本物の diktor の場所は、`--diktor` か環境変数 `KELEUT_DIKTOR` で指定する。
どちらもなければ `../diktor/_build/install/default/bin/diktor` を使う。
