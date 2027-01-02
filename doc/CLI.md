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
| `keleut check --interface FILE.kel` | | 公開宣言と初期化の行。`--json` を併用できる |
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
- `check --type-details` は行変数を省略せず、一般化と未確定の区別、カインド、共有する行への最初の制約を示す。
  `rec` のない関数が外側の同名の関数を呼ぶときは、呼び出しと定義の位置も出す。
  再帰群の中で別の関数を単相の型で参照するときは、その位置と多相に使うための注釈を示す（LangSpec §6.3）。
  たとえば `module M` の `let f(x) = f(x)` で外側の `f` を呼んでいることが分かる。
  この案内は警告に数えない。
- `check --quiet` は警告とエラーだけを標準エラーに出す。
  `--type-details` を併用しても、成功した束縛の型や制約の説明は出さない。
- `emit-kir` は `-o` を省くと標準出力に書く。テキストを見るには `--text` を付ける。

ソースの処理は既定で Rust のフロントエンドが行う。
`run --frontend diktor` では、環境変数 `KELEUT_DIKTOR` で指定したコマンドか、未指定なら PATH 上の `diktor` を `--emit-ir` 付きで起動する。
Diktor の構文木評価と KIR 評価を比べるには次のようにする。

```sh
"$d" "$src"
"$d" --via-ir "$src"
KELEUT_DIKTOR="$d" "$k" run --frontend diktor --backend interp "$src"
```

### ファイルを使う側から見える型を調べる

RustKeleut の `check --interface` は、起点のファイルから import できる宣言と定義位置を示す。
たとえば、配列の関数を使う前に次のように調べられる。

```sh
"$k" check --interface lib/std/array.kel
"$k" check --interface --json lib/std/array.kel > "$out/array.json"
```

`Array.foreach` の行から、次のように関数型を転記できる。
`R1` は `EffectRow` の変数であり、引数 `f` を呼ぶときに使う行を呼び出し側に伝える。

```keleut
from "std/array" import Array
let each[A, R1: EffectRow](): ((Array[A], (A) => {} @ R1) => {} @ R1) @ {} =
  Array.foreach
```

型パラメータの名前は、型に現れる順に付け直す。
型エイリアスは展開するが、非公開の名目的な型を同じ型引数で指す公開名があれば、その名前で示す。
コンストラクタの行には、フィールドと構築結果を書く。
コンストラクタ自体は関数の値として渡せない（[LangSpec](LangSpec.md) §10.2）。
操作の型には、操作の要求と応答を書く（§13.2）。

JSON の `version` は 1 で、次の配列がある。

| キー | 内容 |
| --- | --- |
| `imports` | 起点に書いた import のパス、取り込む名前 `names`、ファイル別名 `alias`、解決先、位置。`from` 形式の `alias` は `null`、別名付きの `names` は空の配列。内部だけで使う import も含む |
| `exports` | 起点の公開名 `name`、種類 `kind`、定義位置 `location`、型パラメータ `parameters`、その表記 `binders`、型や定義 `signature`、転記できない理由 `note` |
| `instances` | 読み込んだソースが定義するインスタンスのクラス、対象、前提、宣言位置、依存関係。標準環境のものは除く |
| `initialization` | 初期化順のファイル、依存関係、値の初期化式や式文の有無 `has_initializer`、型検査に必要な行のラベル `effects` |

`parameters` の要素には `name`、`kind`、`constraints` がある。
`signature` は型を添えない宣言や、型に公開名のない部分や共有中の変数が残る場合に `null` になる。
後者では `note` と `location` を手掛かりに宣言を直せる。
`relation` は起点を `root`、直接の依存を `direct`、間接の依存を `indirect` と示す。
同じファイルに複数の経路で到達するときは、直接の依存を優先する。

`instances` が示すのは、型検査で使えるインスタンスである。
たとえば [注文番号の例](../examples/id_report/README.md) で `Orders.Id` と表示する型のインスタンスは、定義元で非公開の型構成子 `Raw` に対して宣言している（[LangSpec](LangSpec.md) §12.2）。
型名を取り込まずに `from_int` だけを取り込むと、対象を `Id(orders.kel)` のように公開名と定義元で示す。括弧内は型注釈には書かない。
公開名がない場合は `<非公開>` と表示する。

初期化の行は通常の検査に加えて、空の行、`Console`、`Blocking` の順に、そのファイルの検査に通る最初の行を探して求める。
どれでも通らないときは両方のラベルを示す。
関数を定義しただけなら、その関数を呼ぶための行は初期化に含めない。
式の値によってどの操作が実際に起こるかや、初期化の成否は分からない。

`--interface` の診断は標準エラーに出し、成功時にだけ標準出力に一覧を書く。
`--quiet`、`--type-details` とは併用できない。
`--json` には `--interface` が必要である。

## プログラムに引数を渡す

`keleut run` と `diktor` では、入力ファイルを並べた後に `--` を一つ書き、その後ろにプログラムの引数を書く。
たとえば `tsvstat` の使い方を表示するには、次のように実行する。

```sh
"$k" run --import-path lib examples/tsvstat.kel -- --help
"$d" --import-path lib examples/tsvstat.kel -- --help
```

[`App.args()`](StandardLibrary.md#プログラムの引数と終了コード) が返す配列には、この例では `"--help"` だけが入る。
区切りを省いた場合と、区切りの後に何も書かなかった場合は空配列になる。
`-- '青い 空' '' --` と書けば、空白を含む文字列、空文字列、`"--"` の順に 3 要素が入る。
引数が UTF-8 として不正なら、両処理系とも実行前に終了コード 64 で止まる。

KIR を保存しておく場合も、引数は実行のたびに指定できる。
`check`、`emit-kir`、`build` にプログラムの引数を渡すことはできない。

```sh
"$k" emit-kir --import-path lib -o "$out/tsvstat.kir" examples/tsvstat.kel
"$k" run "$out/tsvstat.kir" -- --help
"$d" --run-ir "$out/tsvstat.kir" -- --help
```

## 標準入力を読む

[標準ライブラリ](StandardLibrary.md)を使うプログラムには `--import-path lib` を指定する。
[行の集計例](../examples/line_stats.kel)を両処理系で試すと、どちらも `2 行 5 文字 16 バイト` と表示する。

```sh
printf '雪\n青い空💡\n' | "$k" run --import-path lib examples/line_stats.kel
printf '雪\n青い空💡\n' | "$d" --import-path lib examples/line_stats.kel
```

プログラムが標準入力を読む前に、処理系はそれまでの標準出力を書き出す。
書き出しに失敗したら出力エラーで終了する（74）。
標準入力の読み取り失敗と UTF-8 の誤りは `Source` や `StdIn` が値で返す。
この例は `__panic` で行番号を報告して終了する（3）。

## 型推論の詳細表示

`check` と `repl` は、通常の表示でも型注釈が必要な位置や、検査を通った修正候補を示す。
`--type-details` を付けると、型変数の意味、候補を調べたときの使用箇所、行に最初の制約が付いた位置も分かる。
このオプションで型検査の規則は変わらない。

### 型注釈を書く位置を選ぶ

まず、どこまでの情報で型を決められるかを確かめる（[LangSpec](LangSpec.md) §6.2、§6.3、§13.2）。

| 状況 | 確かめること | 注釈の例 |
| --- | --- | --- |
| トップレベルやモジュールで呼び出しの結果を束縛する | この宣言だけで要素型などが決まるか | `let xs: List[String] = List.empty()` |
| 複数の名前を同時に束縛する | どの名前の型が未確定か | `let (a, b): (Int32, Option[String]) = …` |
| 同じ関数を違うエフェクト行で使う | 純粋な引数をほかの引数と区別したいか | `let use(p: () => Unit @ {}, q) = …` |
| 再帰群の中で同じ関数を異なる型で呼ぶ | 引数、返り値、関数自身の行をすべて書いたか | `let rec id[T](x: T): T @ {} = x` |
| `show(None)` などでインスタンスが決まらない | `show` に渡す値の型が決まるか | `let v: Option[Int32] = None` を置いて `show(v)` |

局所名は、同じ宣言の中の後続の使用箇所からも型を決められる。
たとえば `let names() = { let xs = List.empty(); Cons("Ada", xs) }` の `xs` に注釈は要らない。
`let xs = Nil` は構文上の値を束縛するので、トップレベルでも要素型を一般化できる。
公開する宣言には別に注釈の規則がある（§15.2）。

### 候補を読んで直す

次の例は、トップレベルに置いた `xs` の要素型が決まらないので、両処理系とも終了コード 1 で停止する。
3 行目は診断の手掛かりになる。

```sh
libdir="$PWD/lib"
cat > "$out/empty.kel" <<'KEL'
from "std/list" import List
let xs = List.empty()
let names = Cons("Ada", xs)
KEL
(cd "$out" && "$k" check --import-path "$libdir" --type-details empty.kel)
(cd "$out" && "$d" --type-check --import-path "$libdir" --type-details empty.kel)
```

```text
! empty.kel:2:5: 型エラー: xs の要素型が決まりません。この宣言に型注釈が必要です(LangSpec §6.2)
  推論した型: List[_A]  [未確定 _A (Type)]
  修正候補（再検査済み）: empty.kel:2:5 の宣言に xs: List[String] と書けます。
  xs の使用箇所: empty.kel:3:25
```

`empty.kel:2:5` は 2 行目の 5 桁目、名前 `xs` の先頭を指す。
行も桁も 1 から数える。
桁は Unicode コードポイントの数で決まり、漢字、タブ、結合文字もそれぞれ 1 桁に数える。
`_A` は未確定の型を表示するための名前である。
ここで文字列を扱うなら、「修正候補」の `xs: List[String]` を宣言に写せる。

```sh
sed 's/let xs =/let xs: List[String] =/' "$out/empty.kel" > "$out/names.kel"
"$k" check --import-path "$libdir" "$out/names.kel"
```

**修正候補（再検査済み）**は、処理系が注釈を一つ補って、関係する宣言の型検査に成功したことを示す。
処理系は、同じ入力の中で `let`、`let rec`、式文が連続する範囲を調べる。
型やインスタンスなどの宣言をまたがず、別の import 先や次の REPL 入力まで検査しない。
候補がプログラム全体で使えるか、意図に合うかは、書き直してから確かめる。
再検査でソースを書き換えたり、初期化式を実行したりすることはない。

調べる候補は 1 回のエラーにつき最大 6 件で、表示するのは最初に通った 1 件である。
行の末尾だけが未確定なら、判明したラベルを残して行を閉じる案も試す。
たとえば `List[() => Int32 @ {Console extends _R1}]` に対して、`List[() => Int32 @ {Console}]` を試す。
型が決まらない場合や同じ範囲に別の誤りがある場合には、候補が出ないことがある。
候補が出ないことから、注釈で解決できないとは判断できない。
`例（要素が Int32 の場合）` のような表示は、型を選ぶための例である。
`show(None)` の要素型など、使いたい型を処理系が選べないときに出る。

### 呼び出しのエラーから仮引数をたどる

次の例で型が合わないのは 4 行目の第 2 引数である。
行を共有する原因は 3 行目にある。

```sh
cat > "$out/effects.kel" <<'KEL'
let call_pure(f: () => Unit @ {}): Unit @ {} = f()
let both[E](f: () => Unit @ E, g: () => Unit @ E): Unit @ E = { f(); g() }
let use(p, q) = { both(p, q); call_pure(p); () }
use(fn() => (), fn() => echoln("ok"))
KEL
(cd "$out" && "$k" check --type-details effects.kel)
```

出力の末尾は次のようになる。

```text
use : (() => {} @ {}, () => {} @ {}) => {} @ {}
! effects.kel:4:25: 型エラー: ラベル Console がありません(行は閉じています)(呼び出す関数の行は @ {Console extends _R1}、この位置の行は @ {} です。LangSpec §13.2)
  修正候補（再検査済み）: effects.kel:3:9 の仮引数を p: () => Unit @ {} と書けます。
  p の使用箇所: effects.kel:3:24、effects.kel:3:41
```

`both(p, q)` が `p` と `q` に同じ行を要求し、`call_pure(p)` が `p` に空の行を要求する。
2 文を入れ替えても両方の引数に空の行が必要になる。
`p` に `@ {}` と明記すると、`p` を使う位置ごとに行を開けるので、`q` に出力を許せる。
次の実行結果は `ok` になる。

```sh
sed 's/let use(p, q)/let use(p: () => Unit @ {}, q)/' "$out/effects.kel" > "$out/fixed.kel"
"$k" run "$out/fixed.kel"
```

一方、`let greet(): Unit @ {} = echoln("Hello")` と書けば、宣言した空の行と本体が要求する `Console` が矛盾する。
この場合は、出力を許すなら関数自身に `@ Console` と書き、純粋な関数にしたいなら出力を呼び出し側に移す。

関数を名前で渡した場合も、要求された行とその関数の型を見比べられる。

```keleut
let pure(f: () => Unit @ {}) = f()
let log() = echoln("hi")
pure(log)
```

この例では「この位置には純粋な関数(@ {})が必要です。log の型にはエフェクト Console が含まれます」と出る。
`log` に `@ {}` と書き足しても、本体が `echoln` を呼ぶので解決しない。
出力を許すなら、たとえば `let call[E](f: () => Unit @ E): Unit @ E = f()` を定義し、`call(log)` と書く。

### 局所名の行を調べる

```sh
cat > "$out/rows.kel" <<'KEL'
let relay[A](x: A): A = x
let fresh = fn() => ()
let closed: () => Unit @ {} = relay(fn() => ())
let use() = {
  let f = relay(fn() => ())
  let silent(): Unit @ {} = f()
  silent()
}
KEL
(cd "$out" && "$k" check --type-details rows.kel)
(cd "$out" && "$d" --type-check --type-details rows.kel)
```

```text
relay : (A) => A @ R1  [一般化 A (Type), R1 (EffectRow)]
fresh : () => {} @ R1  [一般化 R1 (EffectRow)]
closed : () => {} @ {}
use : () => {} @ R1  [一般化 R1 (EffectRow)]
  rows.kel:6:29(silent) で f の _R1 に最初の制約「空の行 @ {}」が付きました。
```

`fresh` の行変数 `R1` は一般化され、使用箇所ごとに新しくなる。
`closed` の行は空である。
`() => {} @ {}` の最初の `{}` は返り値の型 `Unit` を表す。
局所名 `f` の行は使用箇所の間で共有する。
この例では `silent` で空の行を要求した位置が分かる。

変数名は型を一つ表示するごとに付ける。
異なる型で同じ `R1` と表示されても、同じ変数とは限らない。
`Type`、`EffectRow`、`RecordRow`、`VariantRow`、`Region` などは変数のカインドを表す。
型クラスの制約は `[A: Eq]` のように型の前に付く。
詳細表示では異なるラベルを一定の順に表示し、タプルや `Heap` など同じラベルの順序は保つ。

### REPL で束縛時の型を調べる

```sh
{
  head -n 3 "$out/rows.kel"
  printf '%s\n' ':type closed' ':type relay(None)'
} | "$k" repl --type-details
```

最後の 3 行は次のようになる。

```text
参照時 closed : () => {} @ R1  [一般化 R1 (EffectRow)]
束縛時 closed : () => {} @ {}
Option[_A]  [未確定 _A (Type)]
```

`:type closed` の最初の行には、参照時に開いた行の変数が現れる。
`:type relay(None)` は名前を導入しないので、要素型が決まっていなくても調べられる。
`:type` での問い合わせと、型エラーや実行時エラーで取り消した入力からは、型も制約の記録も引き継がない。
`:reset` は記録も消し、詳細表示の設定は保つ。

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
`run` と `build` に KIR を渡すときは、`.kir` か `.kirt` を一つ指定する。
`diktor --run-ir` が受け取るのはバイナリの `.kir` だけである。
`kir tables` と `diktor --dump-ir-tables` は組み込みの表を出力する。

両ライタは KIR 1.3 を書く。
同梱のプレリュードは `extern std` と `extern cli` の両方を使うため、1.0 と 1.1 のリーダは必須機能ビットを見て拒否する（65）。
`std/io` を読み込むと `extern text` の宣言が加わり、1.2 のリーダもビット 2 を見て拒否する。
同じプレリュードで `extern text` を使わなければ 1.2 のリーダも読める。
1.0〜1.2 のファイルは現行のリーダで引き続き実行できる。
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

配布物にはプログラムの引数を直接渡す。
`run` や `main.mjs` の後ろに `--` を置くと、その `--` も引数に入る。

```sh
"$k" build --target wasm -o "$out/tsvstat" --import-path lib examples/tsvstat.kel
"$out/tsvstat/run" --help
node "$out/tsvstat/main.mjs" --help
```

Node は不正な UTF-8 の引数を U+FFFD（`�`）に置き換える。
Linux で `/proc/self/cmdline` を読める場合は、配布物も元のバイト列を検査して不正な引数を 64 で拒否する。
それ以外の環境では、配布物は Node が渡した文字列を使う。

`run` は Node を起動する前に標準入力、標準出力、標準エラーのどれが閉じているか調べる。
標準入力が閉じていれば、`StdIn.read_line()` は `#IoError` を返す。
プログラムが閉じた標準出力や標準エラーに書こうとすると、出力エラー（74）になる。
`node main.mjs` を直接起動した場合は Node が閉じた記述子を `/dev/null` で開き直すので、この違いを検出できない。

[tsvstat の配布方法の比較](../examples/tsvstat-dist.md)に、KIR と WasmGC の配布物を別の環境で動かす手順、容量と実行時間の測定結果がある。

## 対話実行

```sh
printf 'let x = 42\n:type x\nx + 1\n:reset\n:quit\n' | "$k" repl
```

`:type x` で型を調べ、`:reset` で初期状態に戻し、`:quit` で終了する。
RustKeleut の REPL は開始時と `:reset` 時にプレリュードを実行する。
受理した入力ごとに KIR を検証して LIR に追加し、同じヒープでその入力のトップレベルだけを実行する。
受理しなかった入力の宣言は取り消す。
実行時エラーが起きた入力についても名前やグローバル値は取り消すが、追加したコードは残る。
REPL ではプログラム引数は空である。
`Sys.exit` による終了はセッション全体に及ぶ。
REPL と実行中の式は標準入力を共有する。
式が読み取ったバイトは、その式が実行時エラーで止まっても戻らない。
`KELEUT_REPL_STATS=1` で入力ごとに追加した関数の数を確認できる。

- [`--type-details`](#型推論の詳細表示)、`--prelude`、`--no-prelude`、`--max-nest`、`--native-stack`、`--max-depth`、`--gc-stress`、`--no-yield-prune` を使える。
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
`check` と `repl` は、既定の 8 GiB を確保できないとき、木の深さの上限から見積もったサイズがそれより小さければ、そのサイズで再試行する。
フロントエンドのスレッドを作れなければ、終了コードは 70 になる。
`repl` が起動時のプレリュードを KIR で処理する段階で、仮想メモリの上限によりスレッドを作れないときは、処理系の限度として 1 で終了する。
ソースの入れ子が構文解析の上限に達する前に、KIR の書き手の上限に達することもある。

WasmGC では論理的な深さと、入れ子の `cancel`、`return`、再開しない操作節の形から Node のスタック予約量を決める。
既定の深さでは通常でも約 1.6 GiB で、節の形によっては 10 GiB を超える。
これはアドレス空間の予約量で、実際に使うメモリはプログラムによる。
予約に失敗するときは `--max-depth` を小さくして試せるが、プログラムが許される深さも変わる。
引数の数にも上限がある。
計算方法は [WasmGC の実装](../rustkeleut/crates/keleut-wasm/src/lib.rs)、[起動処理](../rustkeleut/crates/keleut-wasm/src/launch.rs)、[LIR §13](../rustkeleut/doc/lir.md) を参照する。

次の表は処理系が決める終了コードを示す。
プログラムが `Sys.exit(status)` を呼ぶと、終了時に標準出力を書き出した後、`status` の下位 8 ビット（0〜255）を返す。
このとき処理系は終了の診断を追加しない。
書き出しに失敗したときは 74 が優先する。
たとえば [tsvstat](../examples/tsvstat.md#終了コード) は、不正な UTF-8 を入力で見つけると、行番号とバイト位置を標準エラーに書いて 65 で終わる。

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
`RUN-OPTIONS` 直後の `--` から Diktor の引数が始まる。
実行時は入力ファイルの後にもう一つ `--` を置くと、その後ろがプログラムの引数になる。
`--type-check`、`--repl`、`--dump-tokens`、`--dump-ast` は最後のものが有効で、指定がなければ実行する。
`--type-details` は有効なモードが `--type-check` か `--repl` のときだけ使える。
拡張子にかかわらず入力をソースとみなす。

`--max-depth` を実行用に指定するときは `--` の前に置く。
Diktor のオプションとして IR 用オプション、`--help`、`-h` を指定すると 64 になる。
Diktor の IR 経路を調べる試験は本物の Diktor に渡す。
引数の区分は [compat_cmd.rs](../rustkeleut/crates/keleut-cli/src/compat_cmd.rs) にある。
