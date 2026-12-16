# names: 直した後の期待

実行は `t/` の中で `sh run.sh FILE.kel`(D と K の interp を 1 行にして比べる)。
「前」は diktor c27679c と親 fde24d6 の実測、「後」は試作の規則から導いた期待で、ビルドして確かめてはいない。
診断の位置と文言のうち r09、r12 と a17 は、`M` を import しない同じ形の入力(`probe/an/`)の実測に合わせた。
`衝突(M, test)` は「module M の test は型クラス M のメソッド test と修飾名が衝突します(module か メソッドを改名してください)」の略である。

## 受理に変わる形

| 入力 | 形 | 前 | 後(標準出力、終了コード 0) |
|---|---|---|---|
| a01、a02 | 型クラス M とモジュール M を別のファイルから両順で import。メンバ名は別。値、型、エイリアス、コンストラクタ(式とパターン) | 未束縛の変数 | `class other class` / `3` |
| a04 | import した型クラス M と起点の module M。pub のない値の自己修飾も使う | 未束縛の変数: M.own | `ownclass class 4` |
| a05(a05mid) | 同じ形を起点でないファイルに書き、その M を再び型クラス M と一緒に import | 未束縛の変数: M.own | `ownclass class 4` |
| a06、a06x(a06mid) | import したモジュール M と自分の型クラス M(起点、起点でない) | 未束縛の変数: M.meth | `meth other 5`、`meth other` |
| a07(std1) | 標準環境と同名の module Array、Show、Ref。宣言したファイルの中と import した側 | 未束縛の変数: Array.get | `7 3 7` / `extra1 2` / `rextra 1` |
| a08(std2) | 標準環境の修飾名と同じ先頭を持つ型クラス Array(メソッドは peek) | 未束縛の変数: Array.length | `3 peek` |
| a10、a11 | コンパニオン型を持つ module C と型クラス C(両順) | 未束縛の変数 | `10 tag tag` |
| a15、a16 | エフェクト M、モジュール M、型クラス M の 3 つ(2 通りの順) | 未束縛の変数 | `5 other class` |
| a17 | 型クラス M の import と自分の M.Secret。元のファイルの非公開の M.Secret と混ざらない | 未知のコンストラクタ | `1` |

## 拒否に変わる形(終了コード 1)

| 入力 | 前 | 後 |
|---|---|---|
| r01 | `module` | `r01.kel:2:21: import エラー: M.test は ./cls からも import しています(別の宣言です)` |
| r02 | `class` | `r02.kel:2:21: import エラー: M.test は ./mod からも import しています(別の宣言です)` |
| r03(pub let)、r04(pub なし) | `class` | `rNN.kel:2:12: 型エラー: ` 衝突(M, test) |
| r05(let rec)、r06(extern) | 受理 | `rNN.kel:2:12: 型エラー: ` 衝突(M, test) |
| r07(自分の型クラスと import した module) | 受理 | `r07.kel:2:1: 型エラー: ` 衝突(M, test) |
| r08(r08mid。起点でないファイル) | `class` | `r08mid.kel:2:16: 型エラー: ` 衝突(M, test) |
| r09a | 受理 | `2:10: 型エラー: 未知の型: M.Secret` |
| r09b | 受理 | `2:10: 型エラー: 未知の型: M.Al` |
| r09c | 受理 | `2:10: 型エラー: 未知の型: M.M` |
| r09d | 受理 | `2:18: 型エラー: 未知のエフェクト: M.Row` |
| r09e | 受理 | `2:18: 型エラー: 未知の型: M.Row` |
| r09f | 受理 | `3:1: 型エラー: 未知の型構成子: M.Secret` |
| r09g | 受理 | `2:14: 型エラー: 未知の型: M.Secret` |
| r10a、r10b(pub のないブロックの型) | 受理 | `2:10: 型エラー: 未知の型: M.T`、`未知の型: M.Al` |
| r12 | `1` | `4:15: 型エラー: 型が一致しません: M.Secret(priv.kel) と M.Secret(r12.kel)` |
| r13a、r13b(選択 1 を採るとき) | 受理 | `r13a.kel:1:1`、`r13lib.kel:1:1` の `型エラー: 型クラス Ref の get は組み込みの Ref.get と同名です(組み込みの名前は宣言できません)` |

## 拒否のまま、診断だけが変わる形

| 入力 | 前 | 後 |
|---|---|---|
| r11(import した module の pub のない型) | `2:10: 型エラー: 型 M.H は module M の外からは参照できません(pub を付けてください)` | `2:10: 型エラー: 未知の型: M.H` |

## 変わってはならない形(対照)

| 入力 | 結果 |
|---|---|
| a03(1 個のファイルの pub の型クラスとモジュール) | `other class` |
| a09(同じ名前の値を 2 個以上持つ module を 2 回 import) | `3 3` |
| a12(エイリアスとモジュールによる再公開) | `6` |
| a13(pub のないブロックの型を指す公開エイリアス。公開の値は pub のブロックの 1、ファイルの中では 2) | `1 1 2` |
| a14(型クラス M と import M.other) | `class other` |
| a18 | `ok` |
| k1 | `2:12: 型エラー: ` 衝突(M, test) |
| k2 | `1:16: 型エラー: module Array の length は組み込みの Array.length と同名です(組み込みの名前は宣言できません)` |
| k3 | `2:13: 型エラー: 未束縛の変数: M.mk` |
| k4 | `1:21: import エラー: ./blk に M.T という公開の宣言はありません` |
| k5 | `2:1: 型エラー: M は import した名前と同じです` |
| k6 | `2:21: import エラー: test は ./cls からも import しています(別の宣言です)` |
| k7(同じファイルの中の pub のない型) | `2:10: 型エラー: 型 M.H は module M の外からは参照できません(pub を付けてください)` |

## 対話的な実行(`--repl < repl1.in`、`keleut repl < repl1.in`)

前は 2 行目の型クラスが受理され、`M.test(1)` が `Int32 は M のインスタンスではありません` になる。後は次のとおり。

```
M.test : (Int32) => String @ {} = <fn>
! <stdin>:2:1: 型エラー: module M の test は型クラス M のメソッド test と修飾名が衝突します(module か メソッドを改名してください)
_ : String = "module"
_ : String = "methmodule"
Array.extra : (Int32) => Int32 @ {} = <fn>
_ : Int32 = 1
! <stdin>:9:1: 型エラー: 型クラス Ref の get は組み込みの Ref.get と同名です(組み込みの名前は宣言できません)
```
