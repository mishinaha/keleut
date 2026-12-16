# 入力と、直した後の期待

入力は `t/*.kel`、期待は `t/*.exp`(標準出力と標準エラー出力を合わせたものと、終了コード)である。
`check.sh D <diktor>` と `check.sh K <keleut> [interp|jit|wasm]` が全部を比べる。`.exp` は `gen_exp.py` が作る。
r と d の `.exp` は新しい規則から書いた文面、q と c の `.exp` はいまの diktor の出力(対照)である。
いまの処理系では、D も K(interp)も、45 本(44 ファイルと REPL)のうち r と d の 20 本と REPL の計 21 本だけが NG になる【実測】。直した後は NG 0 になる。

## 受理から拒否に変わる形(文面は「操作 OP は複数のエフェクト(E1, E2)に属します。E1.OP、E2.OP のどれかに修飾してください」)

| 入力 | 形 | いま |
|---|---|---|
| r01_row1 | 行の注釈で候補が 1 個に決まる | x |
| r02_handlebody | 注釈のない関数の、handle の本体 | 1 |
| r03_lamarg | 操作の引数に書いた無名関数の本体(V101 の規則) | x |
| r04_toplevel | `File` を宣言したファイルの、トップレベルの `perform write` | x |
| r05_eff1、r06_eff2 | レビューの例。順序で結果が変わっていた | 1、2 |
| r07_import2 | import を 1 個増やすと意味が変わっていた | 2 |
| r08_finally | 標準環境の `Finally.finally_mark` と同名 | mine |
| r09_with | `with` の継続で `File.write` に決まっていた | r |
| r10_closedA、r11_closedB | 案 d では残る反例 | A、B |
| r12_declafter | 2 個目の宣言が `perform` より後ろにある | 1 |
| r13_never | 再開しない操作 | 7 |

## 拒否から受理に変わる形

なし。候補が 2 個以上の分岐は必ず型エラーになり、1 個の分岐と修飾した名前の分岐は変えない【推論】。

## 拒否のまま、診断が変わる形

| 入力 | 変わり方 |
|---|---|
| d01_norow | 同じ位置。末尾が「A1.op1 のように」から「A1.op1、A2.op1 のどれかに」になる |
| d02_tworow | 同じ位置。「この位置の行に現れる」が消える |
| d03_threecand | 同じ位置。行に現れない E2 も候補に並ぶ |
| d04_moved | 最初のエラーが handle(3:9)から perform(2:24)に移る |
| d05_importza、d06_importaz、d07_diamond | 候補は、処理系がファイルを処理する順(依存するファイルが先)に並ぶ。d07 では、先に書いた import の `Xx` より、`Xx` のファイルが import する `Zed` が前に来る |

## 変わってはならない形(対照)

| 入力 | 確かめること |
|---|---|
| q01〜q13 | r の各入力を修飾した形。いまの r と同じ結果になる |
| c01_one | 候補が 1 個なら、行の注釈がなくても修飾は要らない |
| c02_notimported、c09_hidden | import していないエフェクトは数えない。`liba.kel` の中の修飾しない `op` も通る |
| c03_prelude | 利用者が `write` と `print` を持つエフェクトを宣言しても動く。標準環境の `echoln`、`println`、`with_stdout`、`finally_` は変わらない |
| c10_libunannot、c11_prelude | ライブラリとプレリュードの中の、行を注釈しない `perform op()` と `perform write("p")` が、利用者のファイルの同名の操作を数えない。行に候補がない位置なので、いまの処理系でも、2 個以上見えていれば拒否になる形である(c11 は `--prelude prel.prelude` で走らせる) |
| c04_handleamb | handle の節の曖昧の診断は変わらない |
| c05_handleok | 修飾しない操作節は、いままでどおり書ける |
| c06_wrongqual | 修飾した操作が行にないときの診断は変わらない |
| c07_lampure | 無名関数の本体の行の規則(§13.3)は残る |
| c08_unknown | 候補 0 個の診断は変わらない |
| repl.txt | 受理済みの `f` は、後から `B` を宣言しても使える。`B` の宣言の後の入力では修飾が要る |
