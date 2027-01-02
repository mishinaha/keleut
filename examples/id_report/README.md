# 注文番号と請求番号の表示

同じ整数 `7` から注文番号と請求番号を作る。
両方のライブラリが型 `Id` と関数 `from_int` を公開する。
ファイル別名で区別し、番号の型に応じた表記を選び、最後に 2 行を出力する。

リポジトリの直下で、[ビルド済みの Keleut](../../README.md) を使う。

```sh
k=rustkeleut/target/release/keleut
"$k" check --interface examples/id_report/orders.kel
"$k" check --interface examples/id_report/main.kel
"$k" run examples/id_report/main.kel
```

`run` の出力は次の 2 行になる。

```text
> order #7
> invoice #7
```

## どこで何が決まるか

| 決めること | この例で使う機構 | 読む場所 |
| --- | --- | --- |
| どのライブラリの `Id` か | `import "./orders" as Orders` と `import "./billing" as Billing` | [main.kel](main.kel) の `announce` |
| 何を有効な番号とするか | 非公開の `newtype` と、正の数だけを受け付ける `from_int` | [orders.kel](orders.kel) と [billing.kel](billing.kel) |
| 無効な番号をどう扱うか | `Option` を `match` してその場で分岐する | [main.kel](main.kel) の `run_report` |
| 型ごとの標準の表記 | 型クラス `Render` のインスタンス | [report.kel](report.kel) の宣言と各ライブラリの `render` |
| 途中で出力を求める方法 | エフェクト `Log` の操作 `write` | [report.kel](report.kel) の `report` |
| 出力を受け取り、続きに戻る方法 | ハンドラで `out(line)` を呼び、`resume(())` で再開する | [main.kel](main.kel) の `handle` |
| 行頭に付ける文字列 | 呼び出しごとに選べる関数を渡す | [main.kel](main.kel) の最終行 |

## 型の境界を確かめる

`Orders.Id` と `Billing.Id` は、別々のファイルの `newtype Raw` を指す。
それぞれのファイルで `pub type Id = Raw` と書いても、2 つの型は一致しない。
`announce(invoice, order)` に変えると、仮引数が要求する型と実引数の型が合わない。
`Orders.Code(0)` も、`Code` が非公開なので構築できない。

`type instance Report.Render[Raw]` は型構成子を宣言したファイルに置く。
エイリアス `Id` を使う側からもこのインスタンスが見える。
`check --interface` で [main.kel](main.kel) を調べると、`Report.Render[Orders.Id]` と `Report.Render[Billing.Id]` が見える。
型の表記とインスタンスの宣言に書ける名前の違いは [LangSpec](../../doc/LangSpec.md) §12.2、§15.4 にある。

## 出力の方針を変える

`render` の行は `@ {}` で、表記を文字列で返す。
`report` の行は `@ Log` で、表記を選んだ後に `Log.write` を要求する。
この 2 つは独立している。呼び出し元で出力の接頭辞を替えるなら、最終行の関数を替えればよい。

`announce` が処理の途中で何度出力を要求しても、ハンドラが 1 回ずつ受け取る。
この例ではどの要求でも再開する。
出力先を一つの呼び出しで選ぶだけなら、`run_report` の `out` のように関数を引数で渡す方法が簡単である。
同じ番号に複数の形式が要るときも、呼び出しごとに整形関数を選べる。
