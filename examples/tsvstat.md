# tsvstat で TSV を調べる

[tsvstat](tsvstat.kel) は標準入力から UTF-8 のタブ区切りデータ（**TSV**）を読み、空欄の数、文字数の範囲、整数の割合と合計を列ごとに出力する。
[ビルド](../README.md#最初のプログラムを動かす)を済ませ、リポジトリの直下で実行する。
手元のファイルを調べるときは `<` の右側にファイル名を指定する。

```sh
rustkeleut/target/release/keleut run --import-path lib examples/tsvstat.kel < rustkeleut/conformance/corpus/index.tsv
```

[Diktor](../diktor/) で同じ入力を試すには、`rustkeleut/target/release/keleut run` を `diktor/_build/install/default/bin/diktor` に置き換える。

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

列数の違いや合計の桁あふれがあっても、集計結果を出力して終了コード 0 で終わる。
不正な UTF-8 や読み取りエラーでは、途中の集計を出力せずに終了コード 3 で止まる。
診断には行番号が入り、不正な UTF-8 では行頭を 0 とするバイト位置も入る。

## Keleut で実装したときの課題

[標準ライブラリ](../doc/StandardLibrary.md)の `StdIn.read_line` で 1 行ずつ読み、`run h` 内の `MutableArray` で列ごとの集計値を更新する。
入力の行数が増えても、それまでに読んだデータ行を保持する必要はない。

- `String.split` は末尾の空欄を落とすため、`String.split_with_limit(line, "\t", -1)` を使った。
  列数を確かめるために、集計から除く行もいったん文字列の配列に分けている。
- `String.to_long_option` で個々の値が `Int64` に収まるかは調べられる。
  合計には別の検査が必要で、`add_integer` で加算前に上下限を調べた。
  ほかの集計でも同じ処理が必要になれば、検査付き加算を共通化できる。
- プログラムの引数を受け取る関数や、標準エラー出力に書いて終了コードを選ぶ関数はまだない。
  入力はシェルで指定し、読み取りに失敗したら `__panic` で処理系の実行時エラーとして報告している。
