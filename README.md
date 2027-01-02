# Keleut

Keleut は、静的型付けの関数型プログラミング言語です。
関数の型に、戻り値に加えて、呼び出し側に処理を求める操作を書けます。
たとえば、合計の計算に使う可変状態を関数内に閉じ、無効な入力を見つけたときに処理を続けるかどうかは呼び出し側で決められます。

型推論、行多相のレコードと構造的ヴァリアント、型クラス、代数的エフェクトとハンドラ、リージョンで範囲を区切った可変状態を備えています。
主実装は Rust で書いた [RustKeleut](rustkeleut/) です。
[参照実装 Diktor](diktor/) は OCaml で書いたインタプリタで、Git のサブモジュールです。

[言語仕様](doc/LangSpec.md) · [コマンド](doc/CLI.md) · [開発手順](doc/Development.md) · [開発の経緯](#開発の経緯)

## 最初のプログラムを動かす

以下のコマンドはリポジトリの直下で実行します。
RustKeleut のビルドには x86_64 環境、Rust 1.98 以上、`clang`、`llvm-ar`、`wasm-ld` が必要です。
既定の構成では、JIT 用に LLVM 22 の共有ライブラリと `llvm-config` も使います。

```sh
(cd rustkeleut && cargo build --locked --release)
rustkeleut/target/release/keleut --version
rustkeleut/target/release/keleut run rustkeleut/bench/programs/hello.kel
```

最後のコマンドで `hello` と表示されます。
対話的に試すには `rustkeleut/target/release/keleut repl` を実行します。

LLVM 22 がない場合は `cargo build` に `--no-default-features` を加えます。
この構成ではインタプリタと WasmGC を使えます。
ランタイムをビルドする 3 つのコマンドは引き続き必要です。
WasmGC の実行には Node 26.9.0 以上を使います。
ツールの名前や場所を指定する方法は[開発環境](doc/Development.md#開発環境)を参照してください。

## 標準入力から行数と文字数を数える

[行の集計例](examples/line_stats.kel)は `Source.fold_lines` で標準入力を読み、各行の文字数とバイト数を集計します。
[公開関数の型と定義位置](doc/CLI.md#ファイルを使う側から見える型を調べる)は `rustkeleut/target/release/keleut check --interface lib/std/io.kel` で確認できます。
[標準ライブラリ](doc/StandardLibrary.md)のモジュールを使うときは `--import-path lib` を指定します。

```sh
printf '雪\n青い空💡\n' | rustkeleut/target/release/keleut run --import-path lib examples/line_stats.kel
```

出力は `2 行 5 文字 16 バイト` です。
文字列は UTF-8 で保持し、`String.length` は Unicode スカラー値、`String.byte_length` はバイトを数えます。
この例は行末の LF と CRLF を集計から除きます。

## TSV の空欄や列数の違いを調べる

[tsvstat](examples/tsvstat.kel) は先頭行を列名として、標準入力を 1 行ずつ集計します。
たとえば、適合試験の索引で `flags` が空の行を数えるには、次のコマンドを実行します。

```sh
rustkeleut/target/release/keleut run --import-path lib examples/tsvstat.kel < rustkeleut/conformance/corpus/index.tsv
```

`flags` 行の `Empty` が空欄の数です。
列数が合わない行は `Malformed rows` に数え、列ごとの集計から除きます。
末尾に `-- --help` を付けると、標準入力を読まずに使い方を表示します。
最初の `--` が [プログラムに渡す引数](doc/CLI.md#プログラムに引数を渡す) の区切りです。
文字数や整数の合計については [tsvstat の使い方](examples/tsvstat.md)を参照してください。
[配布方法の比較](examples/tsvstat-dist.md)では、受け取る人が使える処理系や Node の有無に応じて、どのファイルを渡すとよいかを説明します。
Keleut、Python、OCaml、Rust で同じ表を集計し、[起動時間、処理速度、最大メモリ使用量、GC の時間](examples/tsvstat-perf.md)を比べました。
[改善後の測定](examples/tsvstat-fast.md)では、行の読み取りと列の集計に加えた変更の効果を確認できます。

## 可変状態を閉じ、処理を再開する例

次のプログラムは、リストの正の数だけを足します。
`sum_positive` は `run h` の中で合計を更新します。
正でない数があると、`perform Skip.skipped(x)` で呼び出し側に知らせます。
合計の読み書きは `run h` の中で完結するので、関数の型に現れるエフェクトは `Skip` だけです。

```keleut
effect Skip = { skipped: (Int32) => Unit }

// 正の数だけを足し、ほかの数は Skip の操作で呼び出し元に知らせる
let sum_positive(xs: List[Int32]): Int32 @ Skip = run h {
  let total = Ref.new(0)
  let rec loop(ys) = ys match {
    case Nil => ()
    case Cons(x, rest) => {
      if x > 0 then Ref.set(total, Ref.get(total) + x) else perform Skip.skipped(x)
      loop(rest)
    }
  }
  loop(xs)
  Ref.get(total)
}

let numbers = Cons(3, Cons(-1, Cons(4, Nil)))

// 知らせを受けたら表示し、resume() で中断した計算を続ける
let total = sum_positive(numbers) handle {
  case Skip.skipped(n) => {
    echoln("skipped " + show(n))
    resume()
  }
}

echoln("total " + show(total))
```

この例を `skip.kel` に保存して実行します。

```sh
rustkeleut/target/release/keleut check skip.kel
rustkeleut/target/release/keleut run skip.kel
```

`run` の出力は次の 2 行です。

```text
skipped -1
total 7
```

`handle` の中で負の数を表示し、`resume()` で中断したところから計算を続けたので、最後の 4 も合計に入ります。
`resume()` の行を `0` に変えると、そこで 0 を返して計算を打ち切り、2 行目は `total 0` になります。

## 推論した型を調べる

**型注釈に迷ったら、その宣言だけで名前の型が決まるか**を確認してください。
トップレベル、モジュール、REPL では、後の宣言から前の名前の型を決めることはできません。
たとえば `let xs = Nil` は使うたびに要素型を選べますが、`List.empty()` のような呼び出しの結果は一般化しません。
文字列のリストに使うなら、`let xs: List[String] = List.empty()` と書きます。
関数の中の局所名なら、同じ関数の後の文から型を決めることもできます。

`check` や `repl` に `--type-details` を付けると、省略したエフェクト行や型変数の意味を確認できます。
次の例では、入力中の `Cons("Ada", xs)` を手掛かりに、処理系が注釈を試してから候補を示します。

```sh
printf '%s\n' 'let relay[A](x: A): A = x' 'let xs = relay(Nil); let names = Cons("Ada", xs)' |
  rustkeleut/target/release/keleut repl --type-details
```

```text
relay : (A) => A @ R1  [一般化 A (Type), R1 (EffectRow)] = <fn>
! <stdin>:2:5: 型エラー: xs の要素型が決まりません。この宣言に型注釈が必要です(LangSpec §6.2)
  推論した型: List[_A]  [未確定 _A (Type)]
  修正候補（再検査済み）: <stdin>:2:5 の宣言に xs: List[String] と書けます。
  xs の使用箇所: <stdin>:2:46
```

`_A` は、まだ決まっていない型を表す表示用の名前です。
2 行目を `let xs: List[String] = relay(Nil); let names = Cons("Ada", xs)` と書き直すと通ります。
[型推論の詳細表示](doc/CLI.md#型推論の詳細表示)では、関数を引数に渡す例で、エラーの位置から注釈を書く位置をたどります。

## Diktor と比べる

OCaml 5.2 以上の opam スイッチを使います。
最初の 2 行はサブモジュールと依存関係の準備です。

```sh
git submodule update --init --recursive
(cd diktor && opam install dune menhir sedlex)
(cd diktor && dune build)
diktor/_build/install/default/bin/diktor skip.kel
```

元の例なら Diktor も `skipped -1` と `total 7` を出力します。
同じプログラムから作った中間言語 KIR を両処理系で実行する手順は [CLI の手引き](doc/CLI.md#kir-を保存して比較する) にあります。

## 仕様と文書

| 知りたいこと | 読む場所 |
| --- | --- |
| 文字列、配列、リスト、検査済みの添字と TSV 行、標準入出力、コマンドの引数と終了コード | [標準ライブラリ](doc/StandardLibrary.md) |
| 同名の型を別々のファイルから使う例、型クラスとエフェクトの使い分け | [注文番号と請求番号の表示](examples/id_report/README.md) |
| 現在の構文、型規則、評価、標準環境 | [言語仕様](doc/LangSpec.md) |
| 言語設計の原典と未実装の構想 | [注釈付きプログラム](doc/sample.kel) |
| 両処理系が交換する KIR と実行時の約束 | [KIR 仕様](doc/IRSpec.md)、[記述例](doc/ir/examples/) |
| RustKeleut の各実行方式が共有する命令 | [LIR の仕様](rustkeleut/doc/lir.md) |
| 変更する箇所と検証方法 | [開発指針](AGENTS.md)、[開発手順](doc/Development.md)、[差分試験](rustkeleut/conformance/README.md)、[ベンチマーク](rustkeleut/bench/README.md) |

### 設計原典の例を試す

[doc/sample.kel](doc/sample.kel) は `Instant` などの型を使います。
Diktor に同梱したスタブを先に渡すと、両処理系で原典全体の型を検査できます。
§11 の `with_timeout` はスケジューラが未実装のため、本体を `???` とし、純粋な計算、`yield_`、`sleep`、期限の取得、期限の入れ子の 5 通りの呼び出しを型検査します。

```sh
rustkeleut/target/release/keleut check --type-details diktor/test/sample/stubs.kel doc/sample.kel
diktor/_build/install/default/bin/diktor --type-check --type-details diktor/test/sample/stubs.kel doc/sample.kel
```

`with_timeout` の型では、引数の関数の行 `{Async, Deadline extends R1}` と `with_timeout` 自身の行 `{Async extends R1}` に同じ `R1` が現れます。
末尾の `[一般化 A (Type), R1 (EffectRow)]` から、呼び出しごとに結果の型 `A` と追加のエフェクトの行 `R1` を選べると分かります。

§9 の `Parser` はそのまま実行できます。
`parens()` は `with` で二つのパーサーをつなぎ、入力の先頭で `(` と `)` を順に読みます。

```sh
rustkeleut/target/release/keleut run diktor/test/sample/stubs.kel doc/sample.kel
```

前後の `test` は、それぞれ `handle` と `capture` の出力です。
中央の 2 行は `()abc` から読み取った括弧と残りの文字列、続いて `(abc)` で 2 文字目が一致しなかった結果です。

```text
test
() | abc
no match
test
```

## 開発の経緯

**これまでの裁定はすべて暫定です。**
採用した案も見送った案も、目的や検証結果に応じて見直せます。

- [初期開発と引き継ぎ](doc/log/261228-1-early.md) に、2026 年 12 月 28 日までの経緯、言語と実装のレビュー、次の開発への提案をまとめました。
- [引き継ぎから tsvstat の性能改善まで](doc/log/270101-1-tsvstat.md) に、2027 年 1 月 1 日までの REPL と型診断の修正、標準ライブラリの整備、コマンドの配布実験と 4 言語での性能比較をまとめました。
- [公開する名前と型、再帰群の推論、検査済みの値](doc/log/270102-1-language.md) に、2027 年 1 月 2 日の仕様変更、既存のコードの移し方、変更前後の比較をまとめました。
- [文の順序によらない型推論と、型注釈の候補の再検査](doc/log/270102-2-inference.md) に、注釈が要る位置の判断、診断が示す候補の確かめ方、並べ替え試験と旧版からの移行結果をまとめました。

詳しい経緯は Git の履歴をたどってください。
整理前の資料は `git ls-tree --name-only 20bb7deb:doc/log` で一覧できます。
