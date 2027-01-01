# tsvstat で TSV を調べる

[tsvstat](tsvstat.kel) は標準入力から UTF-8 のタブ区切りデータ（**TSV**）を読み、空欄の数、文字数の範囲、整数の割合と合計を列ごとに出力する。
[ビルド](../README.md#最初のプログラムを動かす)を済ませ、リポジトリの直下で実行する。
手元のファイルを調べるときは `<` の右側にファイル名を指定する。

```sh
rustkeleut/target/release/keleut run --import-path lib examples/tsvstat.kel < rustkeleut/conformance/corpus/index.tsv
```

[Diktor](../diktor/) で同じ入力を試すには、`rustkeleut/target/release/keleut run` を `diktor/_build/install/default/bin/diktor` に置き換える。

使い方だけを調べるには、`--` の後に `-h` または `--help` を渡す。
[WasmGC の配布物](../doc/CLI.md#wasmgc-で実行配布する)では `run --help` のように直接渡す。

```sh
rustkeleut/target/release/keleut run --import-path lib examples/tsvstat.kel -- --help
```

別の環境でも使う場合は、[配布方法の比較](tsvstat-dist.md)に、KIR や WasmGC に変換して渡す手順と、実行ファイル 1 個にまとめた試作の結果がある。
[最初の性能比較](tsvstat-perf.md)で時間のかかる箇所を調べ、[入力と集計を改善した後の測定](tsvstat-fast.md)で Python、OCaml、Rust ともう一度比べた。

## 列数の違う行を見つける

次の例では、3 行目の `短い` には最後の列がなく、5 行目の `長い` には余分な列がある。
2 行目の `雪` は末尾のタブの後ろに空欄があるので、ヘッダーと同じ 3 列になる。

```sh
printf '%b\n' '# name\tqty\tnote' '雪\t+03\t' '短い\t1000' '海\t-1\t青' \
  '長い\t500\t!\textra' '青い空💡\t?\t' |
  rustkeleut/target/release/keleut run --import-path lib examples/tsvstat.kel
```

全体の集計と列ごとの集計を空行で区切って出力する。
以下では見やすいように空白で揃えたが、実際の区切りはどちらの表もタブ 1 個である。
端末で列を揃えたいときは、`column` コマンドがあれば末尾に `| column -t -s "$(printf '\t')"` を加えられる。

```text
Rows                  5
Columns               3
Malformed rows        2
First malformed line  3
Fields on that line   2

Column  Empty  Non-empty  Min chars  Max chars  Integers  Sum
name        0          3          1          4       0/3    -
qty         0          3          1          3       2/3    2
note        2          1          1          1       0/1    -
```

`Rows` はヘッダーを除く全行数、`Columns` はヘッダーの列数である。
列数が異なる行は `Malformed rows` に数え、行全体を列ごとの集計から除く。
該当する行があれば、最初の行番号（ヘッダーが 1 行目）とその行の列数も出力する。

この例の `qty` には `+03`、`-1`、`?` の 3 個が残る。
このうち整数に変換できるのは 2 個なので `Integers` は `2/3`、合計は `3 + (-1)` で `2` になる。

| 項目 | 数え方 |
| --- | --- |
| `Empty`、`Non-empty` | 長さが 0 の値と、それ以外の値の数。和は `Rows` から `Malformed rows` を引いた数に等しい |
| `Min chars`、`Max chars` | 空欄を除いた最小文字数と最大文字数。Unicode スカラー値を数えるので `青い空💡` は 4 文字 |
| `Integers` | `String.to_long_option` で `Int64` に変換できた件数を分子、`Non-empty` を分母とした比。先頭の `+` と `-` は許し、数字は ASCII の 10 進数字に限る |
| `Sum` | 変換できた整数だけの合計。入力順に足して途中で一度でも `Int64` の範囲を超えると `overflow` と表示し、件数は数え続ける |

空欄しかない列やデータ行がない表では、文字数の範囲と整数の比を `-` と表示する。
整数が 1 個もない列の合計も `-` になる。

## 入力とエラーの扱い

- 先頭行をヘッダーとする。
  先頭の UTF-8 BOM と、試験の索引で使う `# `（`#` と半角空白）をこの順で 1 回ずつ取り除く。
  データ行の `# ` は値に含める。
- 同じ名前の列や名前のない列も、入力順に別々に集計する。
  列名の表示では `\` を `\\` に、制御文字（U+0000〜U+001F、U+007F〜U+009F）を `\x1B` のような 2 桁の 16 進表記に変える。
- 改行は LF と CRLF を受け付け、最終行の改行は省略できる。
  入力が空なら 0 行 0 列となる。
  空行は空欄 1 個の行として扱う。
- タブの前後の空白や引用符は値に含める。
  引用符で囲んでもタブと改行は区切りになる。

## 終了コード

| 終了コード | 条件 | 出力 |
| ---: | --- | --- |
| 0 | 引数なしで入力を読み終えた | 標準出力に集計結果。列数の違いや合計の桁あふれも結果に含む |
| 0 | `-h` または `--help` のみ | 標準入力を読まず、標準出力に使い方と説明 |
| 64 | その他の引数 | 標準入力を読まず、標準エラーに使い方 |
| 65 | 入力が不正な UTF-8 | 標準エラーに行番号と、行頭を 0 とするバイト位置 |
| 74 | 標準入力の読み取り失敗 | 標準エラーに行番号 |

行番号はヘッダーを 1 行目とする。
入力の誤りや読み取り失敗で止まったときは、集計途中の結果を出力しない。
標準出力や標準エラーへの書き込みに失敗したときも、処理系は 74 を返す。

## Keleut で実装したときの課題

[標準ライブラリ](../doc/StandardLibrary.md)の `StdIn.read_line` で 1 行ずつ読み、`run h` 内の `MutableArray` で列ごとの集計値を更新する。
入力の行数が増えても、それまでに読んだデータ行を保持する必要はない。

- ヘッダーは `String.split_with_limit(line, "\t", -1)` で分割し、末尾の空欄も残す。
  データ行では `String.split_byte_offsets` が欄の終点をバイト単位で同じ配列に書き込み、列数を返す。
  配列に収まらない欄も数えるので、列が多すぎる場合も実際の列数を報告できる。
  列数の合わない行は集計から除く。空欄の数は集計した行数から空でない欄の数を引いて求める。
- `String.byte_slice_to_long_option` は元の行から直接 `Int64` を読む。
  変換できた欄は ASCII の数字と符号だけなので、バイト数がそのまま文字数になる。
  それ以外の欄の文字数は `String.byte_slice_length` で数える。
  非空欄の数、最短と最長の文字数、整数の数、合計にはそれぞれ 1 個の可変配列を使い、最終結果の `Column` は列ごとに 1 回作る。
- 個々の値が `Int64` に収まっても合計は範囲を超えることがある。
  `add_integer` で加算前に上下限を調べた。
  ほかの集計でも同じ処理が必要になれば、検査付き加算を共通化できる。
- [std/cli](../doc/StandardLibrary.md#プログラムの引数と終了コード) の `App.args()` で受け取った引数を `main` で調べてから入力を読む。
  読み取りに失敗すると `fail` が `Console.err.println` で診断を書き、`Sys.exit` で終了コードを返す。
