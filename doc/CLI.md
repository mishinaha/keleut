# Keleut のコマンド

[README](../README.md) の手順でビルドした後、親リポジトリの直下で実行する。
以下の例は同じシェルで上から順に試せる。
`k` に RustKeleut、`d` に参照実装 Diktor の実行ファイルを指定し、生成物は一時ディレクトリに置く。

```sh
k="$PWD/rustkeleut/target/release/keleut"
d="$PWD/diktor/_build/install/default/bin/diktor"
src=rustkeleut/bench/programs/hello.kel
out=$(mktemp -d)
"$k" --version
"$k" check "$src"
"$k" run "$src"
```

`--version` の `backends` 行に利用できる実行方式が並ぶ。
この例では `check` が `_ : {}`、`run` が `hello` を出力する。
Keleut は全ファイルの型検査を終えてから依存順に初期化する。
起点のファイルの初期化が終わると正常に終了する（[LangSpec](LangSpec.md) §15.4、§15.5）。

## ソースを調べる

| RustKeleut | Diktor | 出力 |
| --- | --- | --- |
| `keleut check FILE.kel` | `diktor --type-check FILE.kel` | 型、警告、エラー |
| `keleut dump tokens FILE.kel` | `diktor --dump-tokens FILE.kel` | 行番号を含むトークン列 |
| `keleut dump ast FILE.kel` | `diktor --dump-ast FILE.kel` | 脱糖した構文木 |
| `keleut emit-kir -o OUT.kir FILE.kel` | `diktor --emit-ir OUT.kir FILE.kel` | バイナリ KIR |
| `keleut emit-kir --text -o OUT.kirt FILE.kel` | `diktor --emit-ir-text OUT.kirt FILE.kel` | 正準なテキスト KIR |
| `keleut run FILE.kel` | `diktor FILE.kel` | プログラムの出力 |
| `keleut repl` | `diktor --repl` | 対話実行 |

複数のソースを順に渡せる。
`check`、`emit-kir`、ソースを読む `run` では次のオプションを使える。

- `--no-prelude` は標準環境を読み込まない。
  `--prelude PATH` は指定したファイルを標準環境とする。
- `--import-path DIR` は import の検索先を追加する。繰り返し指定できる。
- `--strict-exhaustive` は網羅性の警告をエラーとして扱う。
- `check --quiet` は警告とエラーだけを標準エラーに出す。
  `emit-kir` は `-o` を省くと標準出力に書く。テキストを見るには `--text` を付ける。

ソースの処理は既定で Rust のフロントエンドが行う。
`run --frontend diktor` では、環境変数 `KELEUT_DIKTOR` で指定したコマンドか、未指定なら PATH 上の `diktor` を `--emit-ir` 付きで起動する。
Diktor の構文木評価と KIR 評価を比べるには次のようにする。

```sh
"$d" "$src"
"$d" --via-ir "$src"
KELEUT_DIKTOR="$d" "$k" run --frontend diktor --backend interp "$src"
```

## KIR を保存して比較する

同じパスのソースを同じ条件で両処理系に渡す。
次の例では、バイナリが一致することと、テキストを経由して元のバイナリに戻ることを `cmp` で調べる。
成功すると `cmp` と `verify` は何も出力しない。

```sh
"$k" emit-kir -o "$out/hello.kir" "$src"
"$d" --emit-ir "$out/ref.kir" "$src"
cmp "$out/hello.kir" "$out/ref.kir"
"$k" kir verify "$out/hello.kir"
"$k" kir dis "$out/hello.kir" -o "$out/hello.kirt"
"$k" kir asm "$out/hello.kirt" -o "$out/again.kir"
cmp "$out/hello.kir" "$out/again.kir"
"$d" --run-ir "$out/hello.kir"
"$k" run --backend interp "$out/hello.kir"
```

`kir verify`、`kir dis`、`kir asm` は `.kir` と `.kirt` の両方を読める。
`dis` と `asm` の `--no-verify` は検証を省いてファイルを調べるために使う。
`run` と `build` に KIR を渡すときは、バイナリの `.kir` を一つ指定する。
`kir tables` と `diktor --dump-ir-tables` は組み込みの表を出力する。

[IRSpec](IRSpec.md) §1、§13、§14 が検証範囲と版の扱いを定める。
KIR にソースの型情報は残らず、`verify` に通ることだけでは型や実行時の表現が正しいと判断できない。

## 実行方式を選ぶ

| 指定 | 実行方法 |
| --- | --- |
| `--backend interp` | LIR から作ったレジスタ式バイトコードを解釈する。LLVM なしのビルドではこれが既定 |
| `--backend jit` | インタプリタと LLVM JIT を併用する。既定のビルドでは `--tier threshold=1000` で開始する |
| `--backend wasm` | WasmGC に変換し、Node で実行する。`KELEUT_NODE` が未指定なら PATH 上の `node` を使う |

`--tier` は JIT の使い方を選ぶ。
`--backend interp` と `--backend wasm` では無視する。
LLVM を外したビルドで JIT を指定すると終了コードは 4 になる。

| `--tier` の値 | 対象の関数をいつコンパイルするか |
| --- | --- |
| `threshold=N` | インタプリタでの呼び出しが N 回に達したら別スレッドで開始する。翻訳を待たずに実行を続け、プログラム終了時にも完了を待たない |
| `jit-only` | 初回の呼び出しでコンパイルする |
| `alternating=SEED` | 初回にコンパイルし、以降の実行方式を関数の入口で疑似乱数により選ぶ |
| `mixed=SEED` | シードで選んだ約半数の関数だけをコンパイルする |
| `interp-only` | すべてインタプリタで実行する |

翻訳費用の見積もりが `JIT_COST_MAX` を超える関数は、どの設定でもインタプリタに残る。
ネイティブスタックの残りが少ないときも関数の入口でインタプリタに戻る。
JIT で実行中のエフェクト操作はフレームを退避して `krt_fx` を呼び、再開する継続はインタプリタが実行する。
詳しくは [native.rs](../rustkeleut/crates/keleut-interp/src/native.rs) を参照する。

## 中間結果と統計を読む

```sh
"$k" dump lir --check "$out/hello.kir"
"$k" dump lir --unassigned "$out/hello.kir" > "$out/before.lir"
"$k" dump lir "$out/hello.kir" > "$out/after.lir"
"$k" dump bytecode "$src" > "$out/hello.bc.txt"
```

`dump lir` はバイナリかテキストの KIR を読み、[LIR](../rustkeleut/doc/lir.md) に変換して検証する。
`--check` は検査だけを行い、`--unassigned` はパス 12 でフレームを配置する前の状態を出す。
`dump bytecode` と `dump llvm` は `run` と同じ種類の入力を受け取る。
`dump llvm` は LLVM を含むビルドで使える。
これらのダンプは内部の調査用である。

- `--gc-stress` はインタプリタと JIT で、各確保箇所の最初の確保時と、その後の短い間隔で GC を起こす。
  間隔は前の回収の作業量のおよそ 64 分の 1 で、疑似乱数で変動する。
  呼び出し元が停止している間に回収が起きたときに限り、そのフレームのルートを調べられる。
- `--no-yield-prune` は LIR のパス 11 を無効にする。
  既定では `noyield` と判定した再開点に `yield` が届くと内部エラーになる。
- `KELEUT_GC_STATS=1` は回収回数と時間、`KELEUT_JIT_STATS=1` は翻訳した関数の数やスタックの使用量を標準エラーに出す。
  `KELEUT_WASM_STATS=1` は翻訳とスタックの情報、ホストの実行経路を出す。

## WasmGC で実行、配布する

Node 26.9.0 以降を使う。
次の例では生成したディレクトリを丸ごと移せば、移動先で Node とシェルを使って実行できる。

```sh
"$k" run --backend wasm "$src"
"$k" build --target wasm -o "$out/hello" "$src"
"$out/hello/run"
node "$out/hello/main.mjs"
```

`build` は `program.wasm`、`rt.wasm`、`main.mjs` と実行用の `run` を書く。
`run` は PATH 上の `node` を使い、自分のあるディレクトリを基準に `main.mjs` を探す。
リンクを使う場合はディレクトリに張る。
`run` だけにリンクを張ると `main.mjs` が見つからないことがある。

`run` は Node を起動する前に標準出力が閉じているか調べる。
閉じていれば、書き込みで 74、出力がなければ 0、出力前に実行時エラーが起きれば 3 となる。
`node main.mjs` を直接起動した場合は Node が閉じた標準出力を `/dev/null` で開き直すので、この違いを検出できない。

## 対話実行

```sh
printf 'let x = 42\n:type x\nx + 1\n:reset\n:quit\n' | "$k" repl
```

`:type x` で型を調べ、`:reset` で初期状態に戻し、`:quit` で終了する。
RustKeleut の REPL は開始時と `:reset` 時にプレリュードを実行する。
受理した入力ごとに KIR を検証して LIR に追加し、同じヒープでその入力のトップレベルだけを実行する。
受理しなかった入力の宣言は取り消す。
実行時エラーが起きた入力についても名前やグローバル値は取り消すが、追加したコードは残る。
`KELEUT_REPL_STATS=1` で入力ごとに追加した関数の数を確認できる。

- `--prelude`、`--no-prelude`、`--max-nest`、`--native-stack`、`--max-depth`、`--gc-stress`、`--no-yield-prune` を使える。
  `--backend`、`--tier`、`--frontend`、`--strict-exhaustive` は互換性のために受け付ける。入力は常に Rust 側で検査し、インタプリタで実行する。
- レコードの異なるラベルの表示順は処理系に委ねられる。
  Diktor は構築順、RustKeleut は表示用の配置があれば型の行の順に従う。
  型全体の大きさが 820 を超えるなど、配置がなければラベルのバイト順で、同名は外側から表示する。
- 値の構造から組み立てる表示は、32,768 バイト以内のトークン境界で切り、`…(以下省略)` を添える。
  `Show` の結果は切らない。

### 値の表示中に型が必要になるとき

REPL は多相な値もその場で表示する。
次の例では、`Lazy(make)` を表示するために `Show.show` が `make()` を呼ぶ。
`make` の実装を選ぶには、返り値の型が必要になる。

```sh
"$k" repl <<'KEL'
type class Default[A] { val make: () => A }
type instance Default[Int32] { let make() = 42 }
newtype Lazy[A](() => A @ {})
type instance[A] Show[Lazy[_]] { let show(t) = t match { case Lazy(f) => { f(); "ok" } } }
let x = 13
let x = Lazy(make)
x
let x: Lazy[Int32] = Lazy(make)
KEL
```

```text
x : Int32 = 13
実行時エラー: 型の決まっていない制約の辞書を使いました
_ : Int32 = 13
x : Lazy[Int32] = ok
```

`let x = Lazy(make)` では、`x` の型は `[A: Default] Lazy[A]` になる。
辞書は `A` に応じて `make` の実装を選ぶための値である。
`A` が決まる前にその辞書を使うと、REPL は実行時エラーを表示し、その入力だけを取り消す。
すでに書いた出力は残り、次の入力では前の `x` を参照できる（[LangSpec](LangSpec.md) §6.6、§15.5）。
最後の行では型注釈によって `Default[Int32]` を選べる。

`show` が `f` を呼ばずに `"lazy"` を返すなら、`x` は多相なまま表示できる。
ファイルを `run` で実行するときは、束縛ごとの自動表示がない。
上の `show` のままでも、`let x = Lazy(make)` と書き、`let n: Lazy[Int32] = x` のように使う箇所で型を決められる。

## 深さ、メモリ、終了コード

| 指定 | 何に効くか |
| --- | --- |
| `--max-nest N` | `check`、`emit-kir`、`repl`、トークンと構文木のダンプで扱う木の深さは既定で 200,000。KIR ツールと `dump lir` は既定で 100,000 |
| `--max-depth N` | `run`、`build`、`repl` の論理的な呼び出しの深さ。既定は 1,048,576。数え方は IRSpec §11 に従う |
| `--native-stack BYTES` | `k`、`m`、`g` の接尾辞を使える。`run` では Rust のフロントエンド、KIR の読み込みと検証、インタプリタと JIT のスタックに効く。WasmGC の実行には効かない。`repl` ではフロントエンド用 |

フロントエンドの既定のスタックは 8 GiB である。
スタックが足りなければ入れ子の上限も下がる。
`run` と `emit-kir` は仮想アドレス空間の上限（`RLIMIT_AS`）があるときスタックを縮めて再試行する。
`check` と `repl` のフロントエンドは同じ縮小を行わず、スレッドを作れないと終了 70 になることがある。
ソースの入れ子が構文解析の上限に達する前に、KIR の書き手の上限に達することもある。

WasmGC では論理的な深さと、入れ子の `cancel`、`return`、再開しない操作節の形から Node のスタック予約量を決める。
既定の深さでは通常でも約 1.6 GiB で、節の形によっては 10 GiB を超える。
これはアドレス空間の予約量で、実際に使うメモリはプログラムによる。
予約に失敗するときは `--max-depth` を小さくして試せるが、プログラムが許される深さも変わる。
引数の数にも上限がある。
計算方法は [WasmGC の実装](../rustkeleut/crates/keleut-wasm/src/lib.rs)、[起動処理](../rustkeleut/crates/keleut-wasm/src/launch.rs)、[LIR §13](../rustkeleut/doc/lir.md) を参照する。

| 終了コード | 主な意味 |
| ---: | --- |
| 0 | 正常終了 |
| 1 | 型エラー、import のエラー、ソース入力の型検査や実行前の変換で処理系の限度に達した場合 |
| 2 | 字句、構文のエラー、読み込みや構文解析の限度 |
| 3 | 実行時エラー。論理的な深さの超過、実行用メモリの不足を含む |
| 4 | 未実装の機能、LLVM を含まないビルドでの JIT 指定など |
| 64 | 使い方の誤り、ソースファイルを開けない場合など |
| 65 | 不正な KIR、KIR 入力の読み込み、検証、変換で処理系の限度に達した場合 |
| 70 | 内部エラー、Node を起動できない場合など |
| 74 | 出力先に書けない場合 |

V8 がヒープを使い尽くすと `keleut run --backend wasm` は 70 で終了し、`cancel` 節が実行されず、出力バッファの内容を失う場合がある。
一方、1 回の確保の要素数の上限や、線形メモリが足りず形の表を広げられない場合は、メモリ不足の実行時エラーになる。
処理系ごとの例外は IRSpec §1、§11.1 を参照する。

## 差分試験用の互換コマンド

`keleut compat-diktor [RUN-OPTIONS --] DIKTOR-ARGS...` は、[kconform](../rustkeleut/conformance/README.md) が Diktor 向けの試験を RustKeleut で実行するために使う。
`--` の後も Diktor のオプションとして読む。
`--type-check`、`--repl`、`--dump-tokens`、`--dump-ast` は最後のものが有効で、指定がなければ実行する。
拡張子にかかわらず入力をソースとみなす。

`--max-depth` を実行用に指定するときは `--` の前に置く。
Diktor 側の IR 用オプション、`--help`、`-h` をこの互換コマンドに渡すと 64 になる。
Diktor の IR 経路を調べる試験は本物の Diktor に渡す。
引数の区分は [compat_cmd.rs](../rustkeleut/crates/keleut-cli/src/compat_cmd.rs) にある。
