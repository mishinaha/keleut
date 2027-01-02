# Keleut の標準ライブラリ

文字列を扱うには `from "std/string" import String` を、標準入力を 1 行ずつ読むには `from "std/io" import StdIn` をファイルの先頭に書く。
[lib/std/](../lib/std/) にあるモジュールを使うので、リポジトリの直下で `--import-path lib` を指定する。
[行の集計例](../examples/line_stats.kel)はそのまま実行できる。

```sh
k=rustkeleut/target/release/keleut
printf '雪\n青い空💡\n' | "$k" run --import-path lib examples/line_stats.kel
```

出力は `2 行 5 文字 16 バイト` になる。
行末の LF と CRLF は集計から除く。
Diktor でも `diktor --import-path lib examples/line_stats.kel` で同じプログラムを実行できる。
KIR に変換した後や WasmGC の[配布物](CLI.md#wasmgc-で実行配布する)を動かすときは、ライブラリのソースを探す必要はない。

## モジュールと名前

`List[A]`、`Option[A]`、`Array[A]` などの型と、`Nil`、`Cons`、`None`、`Some` などのコンストラクタは標準環境にある。
次のモジュールを必要に応じて読み込む。
以下の `keleut` のコード例は、それぞれ一つのファイルとして実行できる。

| import するファイル | 公開モジュール | 用途 |
| --- | --- | --- |
| [std/string](../lib/std/string.kel) | `String` | UTF-8 の文字列を切り出す、探す、変換する |
| [std/array](../lib/std/array.kel) | `Array` | 不変配列を作り、添字で要素を読む。更新した結果は新しい配列で受け取る |
| [std/list](../lib/std/list.kel) | `List` | 連結リストを作り、先頭からたどる |
| [std/vec](../lib/std/vec.kel) | `Size`、`Vec`、`Index` | 検査した配列と添字を同じ長さの型で使う（試作） |
| [std/tsv_row](../lib/std/tsv_row.kel) | `TsvRow` | 列数が合った行の列名と値を組にして使う（試作） |
| [std/option](../lib/std/option.kel) | `Option` | 値がある場合だけ関数を呼ぶ |
| [std/io](../lib/std/io.kel) | `StdIn`、`Source` | 標準入力やメモリ上のデータを行単位で処理する |
| [std/cli](../lib/std/cli.kel) | `App`、`Console`、`Sys` | 起動時の引数を読み、出力先と終了コードを選ぶ |
| [std/string_builder](../lib/std/string_builder.kel) | `StringBuilder` | 多数の文字列を順に連結する |
| [std/utf8](../lib/std/utf8.kel) | `Utf8` | バイト列から 1 文字ずつ読み出す |

公開名は Scala の [List](https://www.scala-lang.org/api/2.13.16/scala/collection/immutable/List.html)、[ArrayOps](https://www.scala-lang.org/api/2.13.x/scala/collection/ArrayOps.html)、[StringOps](https://www.scala-lang.org/api/2.13.x/scala/collection/StringOps.html)、[StdIn](https://www.scala-lang.org/api/2.13.0/scala/io/StdIn%24.html)、[Source](https://www.scala-lang.org/api/2.13.x/scala/io/Source.html) を参考にした。
関数と変数の名前は `snake_case` とする。
たとえば `xs.foldLeft(z)(op)` に対応する呼び出しは `List.fold_left(xs, z, op)`、`StdIn.readLine()` は `StdIn.read_line()` である。
メソッドの対象は第 1 引数に渡し、名前渡しに相当する引数には `fn() => …` を渡す。

## 文字列と UTF-8

`String` は常に正しい UTF-8 を保持する。
位置は 0 から数え、切り出しの終点は結果に含めない。
文字を指定する関数は Unicode スカラー値を単位にする。
1 文字を返す関数の結果も `String` である。

```keleut
from "std/string" import String

let text = "雪💡"
echoln(show(String.length(text)))              // 2
echoln(show(String.byte_length(text)))         // 7
echoln(String.char_at(text, 1))                // 💡
echoln(show(String.code_point_at(text, 1)))    // 128161
echoln(String.slice(text, 0, 1))               // 雪
echoln(show(String.slice_bytes(text, 1, 3)))   // None
echoln(show(String.length("e\u0301")))         // 2
```

結合文字も個別に数え、正規化は行わない。
`"é"` と `"e\u0301"` は表示が似ていても長さもバイト列も異なる。
`length` は文字列を走査し、`byte_length` は一定時間で求まる。
先頭から何度も `char_at` を呼ぶ処理には `foreach` や `fold_left` を使うと、文字ごとに先頭から探す手間を省ける。

| 操作 | 関数と返り値 |
| --- | --- |
| 文字を取り出す | `char_at(s, i)` と `apply(s, i)` は 1 文字、`code_point_at(s, i)` はスカラー値の整数を返す。範囲外は実行時エラー。`lift(s, i)` は `Option[String]` を返す |
| 整数から作る | `from_code_point(c)` はスカラー値なら `Some(文字)`、サロゲートや範囲外なら `None` を返す。0 は NUL 1 文字になる |
| 文字単位で切り出す | `slice(s, start, until)` は範囲を切り詰め、逆順なら空文字列を返す。`substring(s, start, until)` は範囲外と逆順を実行時エラーにする |
| バイト単位で調べる | `byte_at(s, i)` の結果は `Some(0〜255)` か `None`。`is_char_boundary(s, i)` は文字の先頭と末尾で真になる |
| バイト単位で切り出す | `slice_bytes(s, start, until)` は両端が文字境界で昇順なら `Some(部分文字列)`、それ以外は `None` を返す。両端が同じ文字境界なら `Some("")` になる |
| バイト区間を調べる | `byte_slice_length(s, start, until)` は区間の文字数を返す。範囲外、逆順、文字の途中での区切りは実行時エラーになる |
| バイト列と変換する | `get_bytes(s)` は `Array[Int32]` を返す。`from_utf8(bytes)` は各要素が 0〜255 で全体が正しい UTF-8 なら `Some(s)`、それ以外は `None` を返す |
| 部分文字列を探す | `contains`、`starts_with`、`ends_with` は真偽値を返す。`index_of` と `last_index_of` は最初と最後の一致の文字位置を返し、なければ −1 を返す。空文字列は全ての文字境界に一致する |
| 文字列を組み立てる | `concat(a, b)` は `a + b` と同じ。`strip_prefix` と `strip_suffix` は一致する部分を 1 回だけ除く。`trim` は両端の U+0020 以下の文字を除く |
| 置換する | `replace(s, target, replacement)` は先頭から順に、重ならない一致を全て置き換える。`target` が空なら両端を含む全ての文字境界に挿入する |

`split(s, separator)` は区切り文字列そのものを探し、結果を `Array[String]` で返す。
たとえば `"."` はピリオドだけに一致する。
`split_with_limit(s, separator, limit)` で分割数と末尾の空欄を制御できる。

| `limit` | `"a..b."` を `"."` で分けた結果 | 規則 |
| --- | --- | --- |
| 0（`split` の既定） | `"a"`、`""`、`"b"` | 末尾の空欄を全て捨てる |
| 負 | `"a"`、`""`、`"b"`、`""` | 末尾の空欄を残す |
| 2 | `"a"`、`".b."` | 正なら最大でその個数に分け、残りを最後の要素にまとめる |

入力が空のときは空文字列 1 個を返す。
区切りが空なら文字ごとに分ける。

フィールド数だけを調べるか、切り出す前に各欄の位置を知りたいときは `String.split_byte_offsets(s, separator, ends)` を使う。
分割の規則は `split_with_limit(s, separator, -1)` と同じで、末尾の空欄を数える。
各欄の終点を UTF-8 のバイト位置で `MutableArray[h, Int32]` の先頭から順に書き、欄の総数を返す。
最初の欄は位置 0 から始まり、次の欄は前の終点に区切りのバイト数を足した位置から始まる。
たとえば `"雪\t\t💡\t"` をタブで分けると終点は順に 3、4、9、10 になる。

配列が短くても全ての欄を数え、収まる分だけを書き込む。余った要素は変更しない。
[tsvstat](../examples/tsvstat.kel) はヘッダーと同じ列数の配列を行ごとに使い回す。
列数が合わなければ、その行の値を切り出さずに次を読める。

数値への変換には `to_int_option`（`Int32`）と `to_long_option`（`Int64`）がある。
先頭の `+` または `-` は省略でき、その後に 1 桁以上の ASCII の十進数字が必要である。
空白や桁区切りを含む場合と範囲外では `None` を返す。
`to_int` と `to_long` は変換できないと実行時エラーになる。

`byte_slice_to_long_option(s, start, until)` はバイト位置で指定した区間だけを `to_long_option` と同じ規則で読む。
空の区間、範囲外、逆順、文字の途中での区切りには `None` を返す。
たとえば `"雪+42💡"` の位置 3 から位置 6 の手前までを指定すると `Some(42i64)` になる。
この関数と `byte_slice_length` は元の文字列から直接読み取るので、欄ごとに短い文字列を作らずに済む。

## 配列とリスト

次の例はコンマ区切りの文字列から整数に変換できた項目だけを集め、合計を表示する。

```keleut
from "std/string" import String
from "std/array" import Array
from "std/list" import List
from "std/option" import Option

let fields = String.split("1, 20,雪,3", ",")
let parsed = Array.map(fields, fn(s) => String.to_int_option(String.trim(s)))
let values = List.flat_map(Array.to_list(parsed), Option.to_list)
echoln(List.mk_string(values, " + "))                      // 1 + 20 + 3
echoln(show(List.fold_left(values, 0, fn(z, x) => z + x))) // 24
```

`List` と `Array` には次の共通の操作がある。
コールバックのエフェクトは呼び出し側に伝わる。
特記しない限り、述語や変換関数を要素の先頭から順に呼ぶ。

| 用途 | 操作 |
| --- | --- |
| 作る | `empty()`、`range(start, end)`、`tabulate(n, f)`、`fill(n, fn() => elem)` |
| 大きさと位置を調べる | `length`、`is_empty`、`non_empty`、`is_defined_at(xs, i)` |
| 要素を取り出す | `head`、`last`、`apply(xs, i)`。値がないと実行時エラーになる。`head_option`、`last_option`、`lift(xs, i)` は `None` で知らせる |
| 一部を取り出す | `tail` は先頭、`init` は末尾を除く。空なら実行時エラー。`take`、`drop`、`take_right`、`drop_right`、`slice`、`split_at` は範囲を切り詰める |
| 変換と結合 | `map`、`flat_map`、`flatten`、`reverse`、`concat`、`updated(xs, i, elem)`。`updated` は元の値を保ち、範囲外なら実行時エラーになる |
| 条件で分ける | `filter`、`filter_not`、`partition`。`partition` は条件を満たすものとそれ以外を順序を保ったまま対にする |
| 先頭から条件を調べる | `take_while`、`drop_while`、`span`。`span` は条件を満たし続ける先頭部分と残りの対を返す |
| 探す | `find` は最初の一致を `Option` で返す。`exists`、`forall`、`contains` は結果が決まると止まる。`index_of`、`index_where` は見つからなければ −1 を返す |
| 集計する | `foreach`、`count`、`fold_left(xs, z, op)`、`fold_right(xs, z, op)`。左から畳むときは `op(acc, x)`、右からは `op(x, acc)` を呼ぶ |
| 対を作る | `zip(xs, ys)` は短い方の長さで止まる。`zip_with_index(xs)` は要素と 0 からの添字を組にする |
| 表示や変換 | `mk_string(xs, sep)` は各要素を `show` で文字列にして連結する。`List.to_array` と `Array.to_list` で相互に変換できる |

`range(start, end)` は `start` 以上 `end` 未満の整数を 1 ずつ増やす。
`end` が `start` 以下なら空になり、要素数が `Int32` の最大値を超える場合は生成前に実行時エラーになる。
`tabulate` は 0 から `n - 1` までを `f` に渡す。
`fill` は値を作る関数を要素ごとに 1 回呼ぶ。
どちらも `n` が 0 以下なら関数を呼ばない。
`let empty: Array[Never] = Array.empty()` のように初期値を用意できない配列も作れる。

`List` の先頭を読む操作と `tail` は一定時間で済む。
`Array` は任意の添字を一定時間で読める。
標準環境の `Array.get`、`Array.length`、`Array.each` は import なしで使える。
`Array.prefix_length(xs, p)` は `p` が真になる先頭部分の長さを返す。
可変配列を使う場合は [LangSpec §14.3](LangSpec.md#143-配列) を参照する。

`String` も `head`、`last`、`tail`、`init`、`head_option`、`last_option`、`is_empty`、`non_empty` を備える。
切り出しには `take`、`drop`、`take_right`、`drop_right`、`split_at` が使える。
先頭から条件を調べるには `take_while`、`drop_while`、`span`、集計には `fold_left`、`fold_right`、`foreach`、`count` を使う。
`find`、`exists`、`forall`、`filter`、`filter_not`、`map`、`reverse`、`to_list`、`to_array` では、要素は 1 文字の `String` である。
`String.map` は関数が返した文字列を順に連結する。

## 長さを検査した配列と添字

[std/vec](../lib/std/vec.kel) は、決まった長さの配列を何度も使う場合の試作である。
たとえば 3 要素の配列に対する添字を一度検査すれば、要素の型が違っても、別の 3 要素の配列に使える。

```keleut
from "std/vec" import {Size, Vec, Index}
from "std/array" import Array

let numbers = Vec.from_array(Size.three, Array.range(10, 13))
let position = Index.from_int(Size.three, 2)
(numbers, position) match {
  case (Some(xs), Some(i)) => {
    let labels = Vec.map(xs, fn(n) => "番号" + show(n))
    echoln(Vec.apply(labels, i))  // 番号12
  }
  case _ => echoln("配列の長さか添字が不正です")
}
```

- `Size.three` の型は `Size[Size.Three]` である。試作では `zero`、`one`、`two`、`three`、`four` を用意した。
  `Size.to_int` で長さ、`Index.to_int` で添字を `Int32` として取り出せる。
- `Vec.from_array(size, xs)` は長さが違えば `None`、`Index.from_int(size, i)` は `i` が負か長さ以上なら `None` を返す。
  長さ 0 の配列は作れるが、それに使える添字はない。
- `Vec.apply(xs, i)` と `Vec.updated(xs, i, elem)` は `Vec[N, A]` と `Index[N]` を受け取る。
  上の例で `position` だけを `Index.from_int(Size.two, 1)` に替えると、1 はどちらの配列にも収まるが、`Size.Two` と `Size.Three` が一致せず型エラーになる。
- `updated` と `map` は長さを保つ。`Vec.zip(xs, ys)` は同じ長さの配列同士を組にする。
  `Vec.length` は長さを返す。長さを変える処理には `Vec.to_array` で元の不変配列を取り出して使う。

型検査で確かめるのは、長さを表す型 `N` の一致である。
整数値と `N` の対応や、長さと範囲の検査はライブラリが受け持つ。
内部のコンストラクタは非公開である。任意の整数から利用者の指定した `Size[N]` を作る関数は用意しない。
実行時の配列アクセスには `Array.get` の範囲検査が残る。

## 列数を検査した TSV の行

[std/tsv_row](../lib/std/tsv_row.kel) は、入力を読むまで列数が分からない場合の試作である。
`TsvRow.split` にヘッダーを渡し、データの各行を `TsvRow.parse` で検査する。
引数の文字列からは、あらかじめ行末の LF や CRLF を除いておく。引用符やエスケープは解釈しない。

```keleut
from "std/tsv_row" import TsvRow

let names = TsvRow.split("名\t値\t値")
let display(line: String): Unit @ Console = TsvRow.parse(names, line) match {
  case #Ok(row) => TsvRow.foreach(row, fn(name, value) => echoln(name + "=" + value))
  case #WidthMismatch(m) => echoln("列数は " + show(m.actual) + "、必要な列数は " + show(m.expected))
}
display("雪\t2\t")
display("雨\t1")
```

最初の行は `名=雪`、`値=2`、`値=` の順に 1 行ずつ表示する。
同名の列も位置で区別し、末尾の空欄を残す。空行は空欄 1 個と数える。
次の行は `列数は 2、必要な列数は 3` と表示する。列の過不足があるとき、検査済みの行は返らない。

`TsvRow.length(row)` は列数、`TsvRow.lift(row, i)` は 0 から数えた位置の列名と値を `Some((name, value))` で返す。範囲外なら `None` になる。
`foreach` は列名と値を左から順にコールバックへ渡す。
列名と値は不変配列に保持するので、次の行を読み終えた後も使える。
値を残さずその場で集計する [tsvstat](../examples/tsvstat.kel) では、各欄の文字列を作らずに済む `String.split_byte_offsets` と作業配列を使っている。

## Option と StringBuilder

`Option` の `is_empty`、`non_empty`、`is_defined` は値の有無を調べる。
`map`、`flat_map`、`foreach`、`filter`、`filter_not`、`contains`、`exists`、`forall`、`flatten`、`to_list` は値が高々一つの列として扱える。
`get_or_else(option, default)` と `or_else(option, alternative)` は `None` の場合だけ引数の関数を呼ぶ。
`fold(option, if_empty, f)` は `None` なら `if_empty()`、`Some(x)` なら `f(x)` を返す。

`StringBuilder.empty()` で空のビルダーを作る。
`StringBuilder` は非公開の `newtype` に付けた公開名である。
断片と個数を持つコンストラクタ `Builder` は外から呼び出したりパターンに書いたりできない。
`StringBuilder.append(builder, s)` は新しいビルダーを返す。
以前のビルダーも引き続き使える。
連結するたびに全体をコピーせず、同じ個数の断片から作った部分をまとめる。

```keleut
from "std/string_builder" import StringBuilder
from "std/option" import Option
from "std/string" import String

let name = Option.get_or_else(String.head_option("雪"), fn() => "?")
let base = StringBuilder.append(StringBuilder.empty(), name)
let full = StringBuilder.append(base, "だるま")
echoln(StringBuilder.result(full)) // 雪だるま
echoln(StringBuilder.result(base)) // 雪
```

`StringBuilder` は型エイリアスのため、利用側が定義した型クラスでも、`type instance Label[StringBuilder]` とは書けない（[LangSpec](LangSpec.md) §12.2）。
文字列にするだけなら `StringBuilder.result` を呼べばよい。
型クラスを要求する関数に渡すときは、利用側で定義した `newtype` で包み、その型のインスタンスを宣言する。

```keleut
from "std/string_builder" import StringBuilder

type class Label[A] { val text: (A) => String @ {} }
newtype LocalBuilder(StringBuilder)
type instance Label[LocalBuilder] {
  let text(b) = b match {
    case LocalBuilder(value) => "builder " + StringBuilder.result(value)
  }
}

let buf = StringBuilder.append(StringBuilder.empty(), "7")
echoln(Label.text(LocalBuilder(buf))) // builder 7
```

## 標準入力を 1 行ずつ読む

`StdIn.read_line()` は `Console` を使う。
標準入力では UTF-8 をまとめて検査して 1 行の文字列を作る。
`Source.read_line(Source.stdin())` と同じ結果を返し、先読みしたバイトは `Source.stdin()` や REPL と共有する。
標準入力とほかの入力元の両方を扱う関数は、従来どおり `Source.read_line` を使える。
入力を待つ前に標準出力のバッファを書き出すので、改行のないプロンプトも入力する前に読める。

```keleut
from "std/io" import StdIn

echo("名前は？ ")
StdIn.read_line() match {
  case #Line(name) => echoln("こんにちは、" + name + "さん")
  case #Eof => echoln("入力はありません")
  case #InvalidUtf8(byte) => echoln("バイト位置 " + show(byte) + " で UTF-8 が不正です")
  case #IoError => echoln("標準入力を読めません")
}
```

LF と CRLF は行末として取り除く。
単独の CR は残す。
空行は `#Line("")` になり、最後の行に改行がなくても内容があれば 1 行と数える。
入力の末尾が改行の場合、その後に空行を補わず、次の読み取りで `#Eof` を返す。

`StdIn.read_int()` と `StdIn.read_long()` は 1 行をそれぞれ `Int32` と `Int64` に変換する。
数値の書き方は `String.to_int_option` と `String.to_long_option` と同じである。
成功は `#Value(n)`、変換できない場合は行の内容をそのまま含む `#InvalidNumber(s)` になる。
`#Eof`、`#InvalidUtf8(byte)`、`#IoError` も区別できる。

## 入力元を替える

`Source.stdin()` は標準入力を読む関数を返す。
`Source.from_string`、`Source.from_bytes`、`Source.from_chunks` で作った入力元も同じ手順で読める。
メモリ上の入力は読み取り位置を `Ref` に記録するので、呼び出し側を `run h` で囲む。
次の例では `"雪"` の 3 バイトを二つの配列に分けて渡す。

```keleut
from "std/io" import Source
from "std/array" import Array
from "std/string" import String

run h {
  let bytes = String.get_bytes("雪\r\n山")
  let (left, right) = Array.split_at(bytes, 1)
  let input = Source.from_chunks(Cons(left, Cons(right, Nil)))
  let total = Source.fold_lines(input, 0, fn(n, line) => n + String.length(line))
  total match {
    case #Ok(n) => echoln(show(n))  // 2
    case #InvalidUtf8({line, byte}) => echoln(show(line) + " 行目の位置 " + show(byte))
    case #IoError(line) => echoln(show(line) + " 行目で読み取りに失敗")
  }
}
```

| 呼び出し | 動作 |
| --- | --- |
| `Source.read_line(input)` | `StdIn.read_line()` と同じ形式で次の 1 行を返す |
| `Source.get_lines(input)` | 次の行を読む引数なしの関数を返す。返した関数を呼ぶまで入力を消費しない |
| `Source.mk_string(input)` | 残り全体を改行も含めて読み、`#Ok(s)`、`#InvalidUtf8(byte)`、`#IoError` のいずれかを返す。空なら `#Ok("")` になる |
| `Source.fold_lines(input, z, op)` | 改行を除いた行ごとに `op(acc, line)` を呼ぶ。最後は `#Ok(acc)`、失敗時は `#InvalidUtf8({line, byte})` か `#IoError(line)` を返す。空なら `#Ok(z)` になる |

同じ入力元を渡した関数は読み取り位置を共有する。
`fold_lines` の行番号は呼び出した時点から 1 で始まる。
不正な UTF-8 の位置は、行の先頭を 0 として、不正な並びの最初のバイトを指す。
`mk_string` では読み始めた位置を 0 とする。
不正な並びと分かるまでに消費したバイトは戻さない。
エラーの後で改行まで自動的に読み飛ばす処理もない。
`fold_lines` と `mk_string` は最初のエラーで止まる。

### 自分で入力元を作る

`Source.Reader[E]` は 1 回につき 1 バイトを読む関数 `() => Int32 @ E` である。
データには 0〜255、EOF には −1、読み取り失敗には −2 を返す。
`from_bytes` と `from_chunks` に渡す配列に負の数や 256 以上の値が入っていれば、不正な UTF-8 として扱う。
配列の中の −1 や −2 に特別な意味はない。
`from_chunks` は空の断片を飛ばし、文字や CRLF が断片をまたいでも読み続ける。

`Utf8.read(input)` は 1 文字分を読み、`#CodePoint(c)`、`#Eof`、`#InvalidUtf8`、`#IoError` のいずれかを返す。
`Utf8.read_text(input, stop_at_lf)` は 1 行または残り全体を読み、`#Text(s)`、`#Eof`、`#InvalidUtf8(byte)`、`#IoError` で知らせる。
文字の途中での EOF、最短でない符号化、サロゲート、U+10FFFF を超える値は全て不正な UTF-8 になる。
不正なデータを調べる用途では、変換前のバイトを残しておくとよい。

## プログラムの引数と終了コード

コマンドの結果を別のプログラムに渡すときは、結果を標準出力に、使い方やエラーを標準エラーに書き分ける。
たとえば、次のプログラムを `greet.kel` に保存すると、引数が一つのときだけ挨拶を標準出力に書く。

```keleut
from "std/cli" import App
from "std/cli" import Console
from "std/cli" import Sys

let args = App.args()
if Array.length(args) == 1 then
  Console.out.println("こんにちは、" + Array.get(args, 0) + "さん")
else {
  Console.err.println("usage: greet NAME")
  Sys.exit(64)
}
```

```sh
rustkeleut/target/release/keleut run --import-path lib greet.kel -- '青い 空'
```

この例では `こんにちは、青い 空さん` と表示し、終了コードは 0 になる。
引数の個数が違うと、標準出力には何も書かず、標準エラーに `usage: greet NAME` と表示して 64 で終わる。

| 呼び出し | 結果と動作 |
| --- | --- |
| `App.args()` | 起動時の引数を渡された順に `Array[String]` で返す。引数がなければ空配列を返す |
| `Console.out.print(s)`、`Console.out.println(s)` | `String` を標準出力に書く。`echo(s)`、`echoln(s)` と同じ |
| `Console.err.print(s)`、`Console.err.println(s)` | それまでの標準出力を書き出してから、`String` を標準エラーに書く |
| `Sys.exit(status)` | `Int32` の下位 8 ビットを終了コードに指定して実行を終える。たとえば `Sys.exit(-1)` は 255 になる |

`Console.out` と `Console.err` はどちらも `Console.PrintStream` 型の値なので、出力先を引数で選べる。
`print` は文字列をそのまま書き、`println` は末尾に LF を一つ足す。
表の呼び出しにはエフェクト `Console` が必要である。
`Sys.exit` は呼び出し元に戻らないので、`String` や `Option[A]` を返す関数のエラー分岐にも書ける。
巻き戻し時の `cancel` 節は実行する（[LangSpec](LangSpec.md) §13.6、§15.5）。

名前は Scala の [App.args](https://www.scala-lang.org/api/2.13.16/scala/App.html)、[Console.out と Console.err](https://www.scala-lang.org/files/archive/api/2.13.x/scala/Console%24.html)、[sys.exit](https://scala-lang.org/api/2.13.x/scala/sys/index.html) に合わせた。
Keleut ではモジュール名を大文字で始め、引数の取得は引数なしの関数呼び出し `App.args()` と書く。
ソース、KIR、WasmGC 配布物での引数の渡し方は [CLI の手引き](CLI.md#プログラムに引数を渡す)を参照する。
