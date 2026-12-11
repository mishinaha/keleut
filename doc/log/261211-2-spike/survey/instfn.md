# 調査報告 instfn: 3.1 インスタンスのメソッドを関数束縛に限る(P163 を覆す)

対象の版は親 419e5d5、diktor ee4ce70 である。行番号はこの版のものである。
自分で走らせて確かめたことは【実測】、コードや文書を読んだだけのことは【推論】と書く。
走らせたのはビルド済みの `diktor` と `keleut` だけである。変更後の振る舞いは実装していないので、すべて【推論】である。

## 0 要約

1. 案は成り立つ。型クラスのメソッドの型は矢印型でなければならず、定数メソッド(`val zero: A`)は今でも宣言できない【実測】。
   `! c1.kel:2:13: 型エラー: メソッド zero の型は矢印型でなければなりません`(両実装で同じ)。
   したがって「関数束縛でしか書けなくなって、実装できなくなるメソッド」は無い。引数 0 個のメソッド `val zero: () => A` は `let zero() = 0` で書ける【実測】。
2. prelude.kel(Diktor と keleut-front の写し)、doc/sample.kel、diktor/test/sample/、bench/programs に、値束縛のメソッドは 0 か所である【実測、走査】。
3. 261211-1 の数字は合っている。コーパス(conformance/corpus、1147 ファイル)はインスタンス 176 個、関数束縛 156 か所、値束縛 28 か所、28 ファイル【実測、走査】。
   元の diktor/test/*.t では 30 か所、9 ファイルである(コーパスの 28 に、instance_init.t の REPL のブロックの 2 か所が加わる)。
   RustKeleut の側には別に 3 か所ある(conformance/init/init.t:105、keleut-cli の tests/repl_cmd.rs:100、tests/fixtures/run/inst2.kel:6)。
4. 拒否は型検査で行うのがよい(構文で行うと parser.mly の MD5 が変わり、keleut-front の tables.rs を menhir で作り直すことになる。終了コードも 2 になる)。
   置き場所は、インスタンスを登録する走査の `name_of_b`(Diktor `lib/elab.ml` 5351〜5356 行、keleut-front `types/decl.rs` 535〜543 行)。位置はメソッドの名前、終了コードは 1。
5. 消せるコードは型検査の中だけである: `check_init_row`(許す行と per_use の分類)、値束縛の無名関数に宣言の引数の型を渡す分岐、診断の「初期化式の値の型の最も外側の行が空ではありません」の枝。
   評価器と KIR には値束縛メソッド専用の構造は無い。KIR の `def_instance`(辞書 0 個の実装を 1 回だけ評価する)と `dictabs` は関数束縛でも同じ形で使うので残る。KIR 1.0 の符号化と意味は変えない。
6. 言語から書けなくなる結果、KIR の読み手の 2 つの振る舞い(`def_instance` が閉包でない本体を 1 回だけ評価する、評価の途中で自分のメソッドを選ぶと付録 B の 6 番)は、ソースからは試せなくなる。
   手書き(HEAD の Diktor が書いたもの)の `.kirt` を試験に残す必要がある。HEAD が書いた `inst2.kirt` を `keleut kir asm` で組み立て、`keleut run` と `diktor --run-ir` の両方で同じ出力になることを確かめた【実測】。
7. D244 は半分だけ覆る。制約付きで一般化した値束縛と式文を使うたびに評価する規則(§6.4 の 698、700 行)は残る。

## 1 現在の実装

### 1.1 構文(両実装とも、本体の形を区別しない)

- Diktor `lib/parser.mly` 745〜746 行: `TYPE INSTANCE typarams_opt upper_id LBRACKET ty_args RBRACKET instance_body`。873 行 `instance_body: lbrace items RBRACE`。本体はトップレベルと同じ `items` で読む。
- `check_instance_body`(parser.mly 508〜521 行)は `pub` だけを構文エラーにする(位置は `type`、終了コード 2)【実測 v6】。
- `lib/syntax.ml` 1258 行: `ins_body : decl list; (* let だけであることは elab が検査する *)`。1136 行: `lb_params : pat list option; (* None = 値束縛。Some ps = 関数定義 *)`。関数束縛かどうかは `lb_params` で分かる。
- keleut-front: `src/actions.rs` 876〜893 行(`check_instance_body`)、1132 行(呼び出し)。`src/tables.rs` は parser.mly の MD5(`bc594b4b…`)を持ち、`src/lib.rs` 143〜161 行の試験が今の parser.mly と比べる。

### 1.2 型検査: 登録の走査(§11.35)

- Diktor `lib/elab.ml` 5349〜5362 行: 本体の各項目から名前を取る。
  `DLet` / `DLetRec` 以外は `インスタンス本体には let(と let rec)だけが書けます`、名前束縛でなければ `インスタンス本体の let は名前束縛でなければなりません`。どちらも位置はインスタンス宣言の `type`【実測 v4、v5、v9: `v4.kel:3:1`】。
- keleut-front `src/types/decl.rs` 535〜551 行が同じ(文言も位置も同じ)【実測】。

### 1.3 型検査: 本体の検査(§11.38)、値束縛のためのコード

Diktor `lib/elab.ml` の `check_instance_bodies`(5739〜5932 行)と、その記事(5520〜5737 行)。

| 箇所 | 内容 | 関数束縛に限った後 |
| --- | --- | --- |
| 5881〜5903 行 `check_init_row`、呼び出し 5914 行と 5923〜5927 行 | 初期化式の行 ρ を「許す行」と比べる。5883 行 `per_use = pk <> [] \|\| mk <> []`、5884 行 `allowed = if per_use then TRowEmpty else eff0`。診断 2 種(5892〜5898 行) | 消せる。関数束縛の束縛そのものは何も評価しないので、ρ にラベルは入らない【推論】。`eff0` の引数(5739 行、呼び出し 6575 行)も要らなくなる |
| 5909 行、5916 行の `rho = new_row_var 0` | 束縛の位置の行 | `elab_binding` / `elab_rec_bindings` に渡す行は要るので、変数は残るが使い捨てになる【推論】 |
| 3842〜3856 行(`elab_binding` の値束縛の枝) | 注釈のない値束縛の初期化式が無名関数で、仮引数がすべて変数か `_` のとき、宣言の引数の型を `elab_check` で渡す(LangSpec 1071 行の規則) | 消せる。`expected_params` を使うのは関数束縛の 3810 行と `let rec` の関数束縛の 4359 行だけになる |
| 5850〜5857 行 `culprit` の `None` の枝 | `の初期化式の値の型の最も外側の行が空ではありません`(clsvalrow) | 消せる |
| 5829〜5834 行 | 包摂の後で実装の行がまだ決まっていない行変数なら空の行に決める(D438) | 値でない初期化式のために入れたが、関数束縛でも一般化した行変数を `instantiate_ev` した結果がこの形になる【推論】。消すと D438 の前の経路に戻る。規則の数に関わらないので、残すことを勧める(6 節) |
| 5825〜5828 行(閉じた行を開く)、5835〜5864 行(純粋性の言い換え)、5784〜5868 行 `subsume` の本体、5772〜5783 行 `expected_params_of` | 関数束縛でも使う | 残る |
| 5803〜5804 行 `Tree.DMethod (own, mk, adapter)`、5758 行 `Tree.DInstance pk` | 辞書渡し | 残る |
| 6574〜6589 行 | 宣言の終わりの曖昧性検査(`check_ambiguity ~all:true`)。コメントは「値制限で一般化されない本体の let では…」(inam) | 関数束縛は一般化するときに検査される(inam2 の経路)。消せる可能性があるが、測ってから決める(6 節) |
| 記事 5589〜5621 行、5672〜5675 行、5720〜5725 行、5736〜5737 行 | 値でない初期化式、許す行、値束縛の仮引数 | 書き直す |

keleut-front の対応箇所(`src/types/`):

| 箇所 | 内容 |
| --- | --- |
| `decl.rs` 830〜877 行 `check_init_row`、呼び出し 916 行、933〜938 行 | 消せる。`check_instance_bodies` の `eff0`(882 行、呼び出し 1592 行)も消せる |
| `elab_bind.rs` 157〜172 行 | 値束縛の無名関数に `expected_params` を渡す枝。消せる |
| `decl.rs` 786〜797 行の `culprit` の `None` の枝(794 行) | 消せる |
| `decl.rs` 879〜945 行 `check_instance_bodies`、689〜720 行 `expected_params_of`、`instance_subsume` | 残る |
| `decl.rs` 1591〜1606 行 | 宣言の終わりの曖昧性検査(Diktor の 6574〜6589 行に対応) |

### 1.4 評価器(Diktor `lib/interp.ml`)

- 1423〜1470 行 `exec_decl` の `DInstance`。各メソッドを「辞書の並びを受け取って実装を返す関数」にする(`method_fn`、1439〜1451 行)。
  1447〜1450 行: `pk = [] && mk = []` なら宣言の実行で `build []` を 1 回だけ評価し、そうでなければ使うたびに `build` を呼ぶ。
- 値束縛専用の構造は無い【推論】。`eval_binding_value` は関数束縛なら閉包を作るだけである。関数束縛に限った後も、前提付きインスタンスは使うたびに閉包を作るが、観測できない。
- 変わるのはコメントだけである(1433〜1436 行、§14.12 の記事、621 行は制約付きの値束縛の話なので残る)。

### 1.5 KIR(Diktor `lib/ir_write.ml`、keleut-front `types/emit.rs`、IRSpec)

- `ir_write.ml` 1093〜1132 行。メソッドごとに `root_dictabs`(辞書 `pk @ mk` を受け取る関数)を書き、本体は `binding_value`(関数束縛なら `closure`、値束縛なら初期化式)。最後に `Def_instance`。keleut-front は `emit.rs` 2673 行以下。
- IRSpec の該当: 7.3 節の表(643〜647 行、「値の束縛 | 初期化式」の行)、7.4 節 658 行(辞書 0 個の実装は `def_instance` が 1 回だけ評価した値を使う)、7.5 節 677〜680 行(「使うたびの評価」)、10.1 節 901 行と 905〜909 行(`def_instance` の意味と、評価の途中の付録 B の 6 番、例 `let k = { let n = sz(B(1)); fn(b) => n }`)、1053 行、付録 B の 6 番(1960 行)。
- 値束縛メソッド専用の命令や表は無い【推論】。`def_instance` と `dictabs` は関数束縛のメソッドでも同じ形で書かれる【実測 q5: `(init "main" (def_instance "main/instance:Sz[B]") (run_exp "main/$init1"))`、メソッドは `(method sz 0 …)` と `dictabs` の関数】。
- 値束縛の実装は、`dictabs` の関数の本体が `closure` でなく式になる【実測 inst2.kirt 516〜524 行: `(seq (call … "prelude/echoln" …) (closure …))`】。
- 整理: KIR 1.0 は変えない。IRSpec 14 節は意味や符号化の変更でメジャーを上げると定めるので、読み手(`diktor --run-ir`、`keleut run`、3 つのバックエンド)は `def_instance` の「閉包でない本体を 1 回評価する」「評価の途中で自分のインスタンスを選ぶと 6 番」をそのまま保つ。
  書き手(両フロントエンド)がそういう KIR を書かなくなるだけである。関数束縛だけのプログラムの KIR の出力は変わらない【推論。既存の kir-fixtures と `tests/fixtures/run/*.kir` はそのまま有効】。

### 1.6 現在の受理の形【実測】

| 入力 | 形 | Diktor と keleut-front(同じ結果) |
| --- | --- | --- |
| v1 | `let sz = fn(x) => 1i32` | 受理、`1` |
| v2 | `let rec sz = fn(x) => 1i32` | 受理、`1` |
| v3 | `let rec sz(x) = 1i32` | 受理、`1` |
| v7 | `let rec sz(x) = … and tw = fn(x) => 2i32` | 受理、`3` |
| p4 | `let sz = sizeF`(名前だけ) | 受理、`5` |
| p6 | `let tw = { echoln("init"); fn(x) => 2i32 }` | 受理、`init` の後に `2` |
| v4、v9 | `let (sz, t) = …`、`let _ = …` | `3:1: 型エラー: インスタンス本体の let は名前束縛でなければなりません`、終了 1 |
| v5 | 式文 | `3:1: 型エラー: インスタンス本体には let(と let rec)だけが書けます`、終了 1 |
| v6 | `pub let` | `3:1: 構文エラー: …`、終了 2 |
| p1 | 型が合わない値束縛 | `4:7: 型エラー: インスタンスメソッド sz がクラス宣言の型を満たしません(…)`。位置はメソッドの名前 |

## 2 変更の設計案

### 2.1 拒否する形と受理する形

- 受理: `let m(x) = e`、`let m[B](x: T): U @ R = e`、`let rec m(x) = e`、`let rec m(x) = e and n(y) = e`(どれも `lb_params = Some _`)。
- 拒否: `let m = e`、`let m = fn(x) => e`、`let m: T = e`、`let rec m = fn(x) => e`、再帰群の中に 1 つでも値束縛の形があるもの、パターンの束縛(`lb_params = None` のすべて)。

### 2.2 置き場所(推奨: 型検査、登録の走査)

- Diktor: `lib/elab.ml` 5351〜5356 行の `name_of_b` に、`b.T.lb_params = None` の検査を足す。位置を束縛にするため `at_node bnode` で包む。
- keleut-front: `src/types/decl.rs` 535〜543 行の `name_of_b` に同じ検査を足し、`at(b.meta.span, …)` で包む。
- 理由:
  1. parser.mly を変えると MD5 が変わり、tables.rs を menhir で作り直す必要がある(`src/lib.rs` 143〜161 行の試験が落ちる)。意味動作のヘッダ(`%{ … %}`)だけの変更でも MD5 は変わる。
  2. 既存の本体の形の検査(式文、パターン)が同じ場所で、同じ型エラー(終了 1)である。
  3. 構文エラーにすると位置が `type` になる(`check_instance_body` は本体を読み終えてから投げる。parser.mly 484〜486 行のコメント)。
  4. 登録の走査は両実装で同じ構造なので、ほかの診断(`クラス … にメソッド … はありません`、`網羅していません`、孤児規則)との前後も同じになる。
- 登録の走査に置くと、本体の検査(§11.38)には値束縛が届かない。`check_instance_bodies` の 5928 行の `| _ -> type_error "インスタンス本体には let だけが書けます"` と同じく、届かない枝は `bug` にできる。

### 2.3 診断の文言と位置(案)

```
! f.kel:4:7: 型エラー: インスタンスのメソッド sz は関数束縛で書きます(let sz(x) = ... の形。値束縛 let sz = ... では書けません)
```

- 位置はメソッドの名前(`at_node bnode` の位置。p1 の `4:7` と同じ)。インスタンスに複数のメソッドがあっても、どれかが分かる。
- 種別は型エラー、終了コード 1。REPL ではその入力だけを拒否し、セッションは続く【推論。既存の同じ場所の型エラーでは続くことを実測 r1.txt】。
- パターンの束縛は、既存の `インスタンス本体の let は名前束縛でなければなりません`(位置は `type`)のままにする案と、新しい文言にまとめる案がある(6 節)。この既存の文言を期待値に持つ cram は無い【実測、grep】。
- 両実装で同じにする方法: 文言を同じ文字列で書き、同じ走査の同じ順(名前を取る検査の直後)に置く。kconform の `dk` と `kf`、`kr-*` のペアが新しい cram の拒否の期待値で比べる。

### 2.4 消すコードと残すコード

1.3 節の表のとおり。消すのは次の 3 つ(両実装)。

1. `check_init_row` と呼び出し、`eff0` の引数。
2. 値束縛の無名関数に宣言の引数の型を渡す枝(elab.ml 3842〜3856 行の `match` の 1 つ目の節、elab_bind.rs 157〜172 行)。
3. `culprit` の `None` の枝。

残すのは、`subsume`、`expected_params_of`、閉じた行を開く扱い、純粋性の言い換え、`DMethod` / `DInstance` の辞書、評価器の `method_fn`、KIR の書き出しである。
`elab_rec_bindings` の値束縛の枝は、インスタンスの外の `let rec` で使うので残る。

### 2.5 値束縛でしか書けなかった形の書き換え【実測】

| 元の形 | 書き換え | 結果 |
| --- | --- | --- |
| `let sz = memo(fn(x) => 7i32)`(1 回だけ計算した値を共有) | トップレベルに `let cache = memo(…)` を置き、`let sz(x) = cache(x)` | p3: `7`(両実装) |
| `let sz = sizeF`(名前だけ) | `let sz(x) = sizeF(x)` | 自明(p4 の形) |
| `let run1 = fn(a, g) => g()`(`@ E` のメソッド) | `let run1(a, g) = g()`、`let rec run1(a, g) = g()` | q1、q2: `2` |
| 前提付きで注釈に `A` を使う値束縛 | `let sz(b: Box[A]): Int32 @ {} = …` | q4: `1` |
| 返り値が関数のメソッド | `let mk(x) = fn(n) => n + 1i32` | p5: `2` |
| 引数 0 個 | `val zero: () => A` に `let zero() = 0` | c3: `0` |

失われるのは次の 2 つである。
- インスタンス宣言の位置で 1 回だけエフェクト(`Console`)を起こすこと(instinitcon)。トップレベルの式文か値束縛で書ける。
- 前提付きインスタンスで、前提の辞書に依存する値を「使うたびに」計算して閉包に持たせること。関数束縛の本体で計算すれば同じである(使うたびの評価なので、共有の利点は元から無い)。

## 3 変わる既存の試験と期待出力

### 3.1 diktor/test/*.t の値束縛のメソッド(30 か所、9 ファイル)【実測、走査 scan.py】

分類は、(a) 値束縛の規則そのものの試験(拒否の期待に書き換えるか削る)、(b) 関数束縛に書き直せば目的を保てるもの。

| ファイル:行 | ブロック | 形 | 分類と扱い |
| --- | --- | --- | --- |
| annot_rows.t:1510 | instmonorowval | `let show: (N) => String = mk(0)` | (a) 削る。関数束縛の形 instmonorow(1495〜1505 行)が同じ目的を持つ。1491〜1493 行の前書きを直す |
| classes.t:109 | inam | 値でない初期化式の曖昧性(宣言の終わりの検査) | (a) 削る。関数束縛の inam2 が残る。102〜104 行の前書きを直す |
| classes.t:265 | clsannotalias | `let size: Fn = fn(b) => 1` | (a) 削る(値束縛の注釈の先頭のエイリアス) |
| classes.t:279 | clsvalrow | `let size = sizeP`。期待は 283 行の `初期化式の値の型の…` | (a) 削る(文言そのものが消える) |
| dictionary_passing.t:409 | insthole | 前提付き、`let show = ???` | (a) 評価の時点の試験。`let show(x) = ???` に直すと、どちらも `after` だけになる(q3)。目的が消えるので削るか、「宣言は式を評価しない」の試験に変える |
| dictionary_passing.t:416 | insthole2 | 前提なし、`let show = ???` | 同上(期待が `実行時エラー` から `after` に変わる) |
| instance_init.t:16、37、48、61、78、90、106、117、133、151、167、184 | instinitcon、instweakrow、instweakrowuser、instinithandled、instinitpoly、instinitpolylocal、instinitask、instinitheap、instinitperuse、inidiv、inipremdiv、inipure(12 ブロック) | 初期化式の行と評価の時点 | (a) ファイル全体が値束縛の規則の試験。削り、拒否の試験のファイルに置き換える |
| instance_init.t:197、202 | REPL のブロック(192〜210 行) | `perform print` の初期化式、memo | (a) 削る |
| instance_param_types.t:18 | insnever の D2 | `let d2 = fn(n) => n match {}` | (a) D2 のクラスとインスタンスの 2 行を削る(D1、D3 は残る)。前書き 2 行目と 11 行目を直す |
| instance_param_types.t:28 | insrecval | `let rec d3 = fn(n) => …` | (a) 削る(4 行目、21〜22 行目の前書きも) |
| invariants.t:209、213 | reorderinsthole_a / _b | `let show: (N) => String = ???` | (a) §18.2 の条件 3 が除く形の試験。条件 3 の区別が消えるので削る。関数束縛に直すと 2 つとも `a`、終了 0 になる(q6、q7) |
| ir_emit.t:900 | inst0 | `let k = { let n = sz(B(1)); fn(b) => n }`。期待は実行時エラー(付録 B の 6 番)と `(init …)` の行 | 実行時エラーの半分は (a)。`(init "main" (def_instance …) (run_exp …))` の行は (b)(関数束縛でも同じ行、q5)。6 番の試験は手書きの KIR に移す(3.3 節) |
| rigid_empty_row.t:81 | clsrigid | 注釈付きの値束縛 | (a) 削る。関数束縛の clsfnrigid が同じ診断を持つ |
| rigid_empty_row.t:92 | clsrecrigid | `let rec` の注釈付きの値束縛 | (a) 削る |
| rigid_empty_row.t:123 | clsvalomit | `let run1 = fn(a, g) => g()` | (b) `let run1(a, g) = g()` に直す(q1 で受理) |
| rigid_empty_row.t:132 | clsrecomit | `let rec run1 = fn(a, g) => g()` | (b) `let rec run1(a, g) = g()` に直す(q2 で受理) |
| verify_fixes.t:208 | instnv | 前提付き、値でない本体、注釈に `A` | (b) `let sz(b: Box[A]): Int32 @ {} = …` に直す(q4)。行数を変えないこと(3.4 節) |

数: (a) 26 か所(うち 4 か所は関数束縛に直して別の事実の試験にする余地がある)、(b) 4 か所(rigid_empty_row の 2、verify_fixes の 1、ir_emit の `(init …)` の行)。

期待出力の文言が消える行: classes.t:283(`初期化式の値の型の最も外側の行が空ではありません`)、instance_init.t:111、122、141(`初期化式では実行できません`)。この 2 つの文言を持つ試験は、ほかに無い【実測、grep】。

### 3.2 RustKeleut の側(3 か所)【実測、走査】

| ファイル:行 | 内容 | 扱い |
| --- | --- | --- |
| rustkeleut/conformance/init/init.t:105(98〜116 行のブロック) | inst2。「値を束縛するメソッドは def_instance が 1 回だけ評価する」 | `.kel` では書けなくなる。手書きの `.kirt` の試験に移す(3.3 節) |
| rustkeleut/crates/keleut-cli/tests/repl_cmd.rs:100(97〜103 行) | REPL で初期化式が `Print` を起こせる | 削るか、拒否の期待に変える |
| rustkeleut/crates/keleut-cli/tests/fixtures/run/inst2.kel:6 | `inst2.kir` の元のソース。試験(run_cmd、jit_cmd、gc_stress)が読むのは `.kir`【推論、試験のコードを grep】 | `.kir` はそのまま有効。`.kel` は書けなくなるので、削るか、`.kirt` に置き換える |

keleut-front の単体試験(`tests/emit.rs`、`src/**` の中のソース片)に、値束縛のメソッドは無い【実測、走査: crates の `.rs` と `.kel` でインスタンス 17 個、値束縛 2 か所(上の 2 つ)】。

### 3.3 足す試験

1. 新しい cram(例 `diktor/test/instance_fn_only.t`。instance_init.t を置き換える)。
   拒否: `let m = e`、`let m = fn(x) => e`、`let m: T = fn(x) => e`、`let rec m = fn(x) => e`、再帰群の一部が値束縛、前提付きインスタンス、REPL(拒否の後も続く)。
   受理: `let m(x) = e`、`let rec m(x) = e`、`let m() = e`、2.5 節の書き換えの形。
   定数メソッドの宣言の拒否(`メソッド zero の型は矢印型でなければなりません`)が既存の試験にあるかを確かめ、無ければ足す。
2. KIR の読み手の試験。`def_instance` が閉包でない本体を 1 回評価すること(inst2)と、評価の途中の 6 番(inst0)を、HEAD の Diktor が書いた `.kirt` を置いて試す。
   置き場所の候補は `rustkeleut/conformance/init/`(`keleut kir asm` で組み立てて `keleut run` する。recshow の 9 番の `nomatch.kirt` と同じ型)。
   変更の前に HEAD の `diktor --emit-ir-text` で `inst0.kirt` と `inst2.kirt` を作って保存しておくこと(変更の後はソースから作れない)。
   `inst2.kirt` → `keleut kir asm` → `keleut run inst2.kir` と `diktor --run-ir inst2.kir` は、どちらも `init sz` / `after` / `3` / `3`、終了 0【実測】。

### 3.4 行番号を鍵にするファイルへの影響【実測】

- `rustkeleut/conformance/known-diffs.toml`: 9 ファイルのうち項目があるのは verify_fixes.t(339、632、636、668 行)と ir_emit.t(14、829 行)だけである。
  verify_fixes.t の変更箇所は 208 行で、4 項目より前にある。行数を変えずに 1 行を書き換えれば、鍵は動かない。
  ir_emit.t の変更箇所は 896〜911 行で、2 項目より後ろにある。影響しない。
  conformance/init/init.t の項目は無い。
- `diktor/test/via-ir-exclude.txt`: 載っているのは if.t と tail_calls.t だけ。影響しない。
- `rustkeleut/conformance/corpus/index.tsv` と corpus/: `kconform extract-corpus` で作り直す。ブロックを削ると、同じ `.t` の後ろのファイルの連番が変わる(annot_rows、classes、dictionary_passing、instance_param_types、invariants、ir_emit、rigid_empty_row。instance_init はディレクトリごと消える)。
  連番つきのコーパスのパスを直接引く箇所は、crates、bench、conformance/README.md、known-diffs.toml に無い【実測、grep】。
- 削る `.t` のブロックの後ろに `--suite all` の known-diffs の項目がある場合に鍵がずれるのは verify_fixes.t だけなので、そこは行数を保つ。

## 4 仕様と文書の直す箇所

### 4.1 LangSpec §12.2(doc/LangSpec.md)

- 1065 行 `本体では、クラスのすべてのメソッドを \`let\` か \`let rec\` で定義する。` を次に置き換える。

  ```
  本体では、クラスのすべてのメソッドを、関数束縛（`let m(x) = e` か `let rec m(x) = e`）で定義する。
  値束縛（`let m = e`）で書いたメソッドは、初期化式が無名関数であっても、型検査で拒否する。
  ```

- 1071 行(値束縛の無名関数の仮引数)を消す。
- 1072〜1076 行の箇条書きから 1074 行(`let rec` の値束縛の形)を消す。1075、1076 行は残す。
- 1084 行(「…本節で後に定める。」)を消す。
- 1110〜1114 行(初期化式が起こしてよいエフェクト)と 1116〜1123 行(値でない初期化式、一般化、前提付きインスタンスの注釈の条件、例、評価の時点)を、空行 1115 を含めてすべて消す。
- 残すもの: 1066〜1070 行、1078〜1081 行、1083 行、1085〜1108 行。
- 足す文の候補(1 文。規則ではなく帰結): `インスタンス宣言の実行は式を評価しない。` 置き場所は §6.4 のほうが合う(4.2 節)。

### 4.2 LangSpec §6.4

- 697 行(インスタンス宣言を実行する前に呼び出すと実行時エラー)は残す。関数束縛でも成り立つ(既存の invariants.t の reorderinst_a、conformance/init/init.t の inst)。
- 698 行、700 行は残す(制約付きで一般化した値束縛と式文。D244 の残る半分)。
- 699 行、701 行、702 行、703 行を消す。
- 704 行(評価の時点の違いを観測できる場合)と 705 行は残す。704 行は 698 行の値束縛についての文として読める【推論】。
- 697 行の後ろに足す候補: `インスタンス宣言は関数束縛だけを持つ（§12.2）ので、その実行は式を評価しない。`

### 4.3 LangSpec §18.2、§15.4、付録 A

- 2086 行(条件 3): `…型クラス、値束縛で書いたメソッドを持たないインスタンス、関数束縛、…` を `…型クラス、インスタンス、関数束縛、…` にする。
- 2082 行: `インスタンスのメソッドの本体と初期化式も、同じくたどる。` を `インスタンスのメソッドの本体も、同じくたどる。` にする。
- 2081 行(使うたびに評価する値束縛)は残す。
- 1815 行(§15.4): `各ファイルのトップレベルの式文、値束縛の初期化式、インスタンス宣言の中の値束縛の初期化式を、` から `、インスタンス宣言の中の値束縛の初期化式` を消す。
- 付録 A の 2285 行の並びに 1 文を足す: `\`type instance\` の本体の \`items\` に書けるのは、関数束縛の \`let\` と \`let rec\` だけである（§12.2）。`(文法 2259 行は `items` のままにする。)
- 335 行(§5.1 の「使うたびに評価する値束縛は §6.4」)は残す。

### 4.4 doc/sample.kel、diktor/test/sample/

- 値束縛のメソッドは無い【実測、走査: prelude 2 つと sample 2 つと bench でインスタンス 22 個、値束縛 0】。コードは変えない。
- インスタンスの説明のコメント(411〜421 行、437〜446 行の辺り)に「メソッドは関数束縛で書く」の 1 文を足すかどうかは計画が決める。足すなら sample.kel を同期する手順(test/sample/README.md)が要る。足さなくても LangSpec が規範なので矛盾はしない【推論】。

### 4.5 IRSpec(doc/IRSpec.md)

KIR 1.0 の符号化と読み手の意味は変えない。直すのは説明と例である。

- 7.3 節の表(643〜647 行): 「値の束縛 | 初期化式」の行。書き手はもう書かないが、読み手は `dictabs` の本体に任意の式を受け付ける。行を残して「Keleut のソースからは書かれない」と注記するか、行を消して本文に 1 文を足す。
- 658 行、901 行、905〜908 行: そのまま(読み手の意味)。
- 909 行の例(`let k = { let n = sz(B(1)); fn(b) => n }`): Keleut のソースの例でなくなる。KIR の形(本体が `closure` でない実装の関数)の例に書き換える。
- 677 行: `辞書を受け取る値束縛は、使うたびに初期化式を評価する(§6.4、§12.2)。` の `、§12.2` を消す。678〜680 行は残す(制約付きの値束縛の話)。
- 1 節(読み手ごとの限度と既知の逸脱)には関係しない【推論】。

### 4.6 AGENTS.md、conformance/README.md

- AGENTS.md に値束縛のメソッドへの言及は無い【実測、grep】。3.3 節の 2 の試験を既存の `conformance/init/` に置くなら変更は要らない。新しいディレクトリを作るなら、AGENTS.md の conformance の列挙と conformance/README.md の表に足す。

### 4.7 Diktor の注釈(コメント)

- `lib/elab.ml`: §11.38 の記事(5589〜5621 行、5672〜5675 行、5720〜5725 行、5736〜5737 行)、`subsume` の中のコメント(5829〜5833 行、5848〜5849 行)、5870〜5880 行、3842〜3845 行、6576〜6581 行。§11.35 に新しい検査の説明を足す。
- `lib/syntax.ml` 1258 行のコメント(`let だけであることは elab が検査する`)。
- `lib/interp.ml` 1433〜1436 行と §14.12。`lib/ir_write.ml` の `DInstance` の辺り。
- コメントの規範(である調、D/M 番号や経緯を書かない)と `tools/litcheck.py` に従う。
- keleut-front の rustdoc(decl.rs、elab_bind.rs)も同じ内容で直す。

## 5 覆す過去の決定とその所在

| 決定 | 内容 | 所在 | 扱い |
| --- | --- | --- | --- |
| P163 | 初期化式が起こしてよいエフェクト: 1 回だけ評価するものはトップレベルと同じ行、使うたびに評価するものは空の行 | `doc/log/261017-3-plan.md` 9.2 節 (3)、8194〜8218 行。判断の一覧 15470 行。実施は `doc/log/261017-4-m67.md` 1385 行(M73) | 覆す。問いそのものが無くなる |
| P163 の代案 C | 初期化式を構文上の値に限る。「受理の変化がほかの案より大きい」として採らなかった | 同 8203〜8204 行、8214 行 | 本案は代案 C より多くを拒否する |
| D433、D434 | 本体を新しい行変数の下で推論し、包摂の後で許す行と比べる。許す行の決め方 | 同 8231〜8238 行 | 覆す(`check_init_row` を消す) |
| D438 | 包摂で、決まっていない実装の行を空の行に決める | 同 8236 行、P165(8220〜8229 行) | 動機(値でない初期化式)は無くなる。コードは残す案を勧める(6 節) |
| D439 | 純粋性の名指しの文言は変えない | 同 8240〜8242 行 | 関数束縛の 2 つの枝は残る。値束縛の枝(clsvalrow)だけ消える |
| P166 | 初期化式の行の検査の位置 | 同 8220 行の辺り | 無くなる |
| D244 | 制約付きで一般化した値束縛と、前提付きインスタンスの値束縛のメソッドを、使うたびに評価する | `doc/log/261010-1-plan.md` 140 行、3483 行、3547〜3548 行、3672 行 | 後半(インスタンスのメソッド)だけ無くなる。前半は残る |
| D252 | §18.2 にインスタンスの値束縛の反例を取り込む | `doc/log/261010-1-plan.md` 97 行、167 行 | 条件 3 の区別が無くなる |
| V95 | 組み込みクラスの値束縛メソッド im1/im3 の拒否 | `doc/log/261010-1-plan.md` 3189 行、5885 行。解消は `doc/log/261010-2-m53.md` 340 行、379 行、686 行 | 対象の形(im1 = instmonorowval)が書けなくなる。im3(instmonorow、関数束縛)は残る |
| V110 | 値束縛のメソッドの初期化式の診断と行の検査 | `doc/log/261010-1-plan.md` 4282 行。修正は `doc/log/261017-4-m67.md` 680〜682 行、697 行、1166 行(M73) | 対象が無くなる |
| 仮引数の型の規則の値束縛の部分 | `let` の値束縛の無名関数に宣言の型を渡し、`let rec` の値束縛には渡さない | `doc/log/261017-4-m67.md` 733 行(insrecval) | 無くなる |

diktor/doc/log には該当の記述が無い(ディレクトリに `.md` が無い)【実測、glob が空】。

## 6 計画が決めるべき未決の点と推奨

1. 拒否の位置: 型検査(登録の走査)を勧める。構文にすると tables.rs の作り直しと終了コード 2。
2. 診断の文言: 2.3 節の案。メソッド名を入れ、位置は名前にする。
3. パターンの束縛(`let (a, b) = …`、`let _ = …`)の診断: 既存の `名前束縛でなければなりません`(位置は `type`)を残し、名前が取れた値束縛だけを新しい文言にする案を勧める(変更が最小)。1 つの文言にまとめる案もある。
4. `let rec m = fn(x) => e`: 拒否する(261211-1 の 3.1 節は関数束縛の 2 つの形だけを受理する。LangSpec 1074 行が消える)。再帰群の一部だけが値束縛の形のときも拒否する。
5. D438 の 1 行(elab.ml 5834 行、keleut-front の対応箇所)を消すか: 残すことを勧める。仕様の規則に関わらず、消すと関数束縛の経路が変わる。消すなら全試験で測る。
6. 宣言の終わりの曖昧性検査(elab.ml 6576〜6589 行、decl.rs 1593〜1605 行)を消すか: 残すことを勧める。消すなら、関数束縛だけで届く形が無いことを測ってから。
7. instance_init.t: ファイルを削って新しい名前の cram にするか、同じ名前で中身を入れ替えるか。コーパスのディレクトリ名が変わるだけなので、内容に合う新しい名前を勧める。
8. (a) のうち dictionary_passing の insthole / insthole2 と invariants の reorderinsthole: 削るか、「インスタンス宣言は式を評価しない」の試験に変えるか。新しい cram に 1 つ置けば足りるので、元のブロックは削ることを勧める。
9. `def_instance` の読み手の試験を手書きの KIR に移す場所(3.3 節の 2)。`conformance/init/` を勧める。`tests/fixtures/run/inst2.kel` は削り、`.kir` と期待値は残す。
10. IRSpec 7.3 節の表の「値の束縛」の行を残すか。読み手の規定として残し、注記を足すことを勧める。
11. sample.kel のコメントに 1 文を足すか(4.4 節)。足さないことを勧める(同期の手間のわりに、規範は LangSpec にある)。
12. 番号: 新しい決定は D600 以降、マイルストーンは M123 以降、判断事項は P276 以降(記憶の記録による)。

## 7 リスクと最初に測るべきこと

1. 実装の前に、HEAD の Diktor で `inst0.kirt` と `inst2.kirt` を書き出して保存する。変更の後はソースから作れない。
2. 変更の後、コーパスの関数束縛のインスタンス(156 か所)の受理と KIR の出力が変わらないこと。`check_init_row` を消しても関数束縛に影響しないことは【推論】なので、`dune runtest` と `kconform kir-roundtrip`、`kconform --pairs dk,kf,x-ir,kr-ki` で確かめる。
3. `let rec` の再帰群: `check_init_row` は再帰群で共有する行の末尾を閉じる(elab.ml 5899〜5902 行)。消した後、開いたままの行変数が残って宣言の終わりの処理に影響しないかを測る(関数束縛の群では行に何も入らないはずだが、【推論】である)。
4. 登録の走査で拒否すると、今は本体の検査で出ている別の診断より先に新しい診断が出る。値束縛のメソッドを持ち、別の理由で拒否される既存の試験(clsrigid、clsrecrigid、clsannotalias、clsvalrow、instinitask など)は、3.1 節で削る対象に入っている。
5. tables.rs の MD5: parser.mly に触れないこと。コメントだけの変更でも MD5 が変わる。parser.mly の §3.10 のコメント(475〜486 行)は直さなくてよい内容である【推論】。
6. コーパスの連番が変わるので、`kconform extract-corpus` の後の差分が大きく見える。期待値の更新は実装のコミットと分ける。
7. verify_fixes.t の行数を保つ(known-diffs の 4 項目)。
8. 3 つの実装の場所(Diktor、keleut-front、試験)を同じマイルストーンで変える。片方だけ変えた中間の状態では `kf` と `kr-*` のペアが食い違う。
9. 利用者への影響: 点なしの定義(`let show = show_int`)と、宣言の位置での 1 回だけの初期化が書けなくなる。prelude、sample、bench には無い【実測】。

## 8 実測した入力の一覧

置き場所は `doc/log/261211-2-spike/probe/instfn/` である。
どれも `diktor FILE` と `keleut run FILE` の両方で走らせ、結果は同じだった。

| ファイル | 内容 | 結果 |
| --- | --- | --- |
| c1.kel | `val zero: A` と `let zero = 0` | `2:13: 型エラー: メソッド zero の型は矢印型でなければなりません`、終了 1 |
| c2.kel | `val zero: A` と `let zero() = 0` | 同じ診断 |
| c4.kel | `val zero: A` の宣言だけ | 同じ診断 |
| c3.kel | `val zero: () => A` と `let zero() = 0` | `0` |
| v1〜v9.kel | 1.6 節の表 | 1.6 節のとおり |
| v8.kel | `type F = (Foo) => Int32` と `val sz: F` | `型エラー: メソッド sz の型にクラスパラメータが現れません…`(試験の書き方の誤り。p2 が正しい形) |
| p1.kel | 型の合わない値束縛 | `4:7`(位置はメソッドの名前) |
| p2.kel | メソッドの型がエイリアス `F[A]`、関数束縛 | `1` |
| p3.kel | トップレベルの `cache` を関数束縛から呼ぶ | `7` |
| p4.kel | `let sz = sizeF` | `5`(今は受理) |
| p5.kel | 返り値が関数のメソッドを関数束縛で | `2` |
| p6.kel | 関数束縛と、`echoln` を起こす値束縛の混在 | `init`、`2` |
| q1.kel、q2.kel | clsvalomit、clsrecomit の関数束縛への書き換え | `2` |
| q3.kel | insthole、insthole2 の関数束縛への書き換え | `after` |
| q4.kel | instnv の関数束縛への書き換え | `1` |
| q5.kel | inst0 の関数束縛への書き換え | `1`。`--emit-ir-text` の `(init "main" (def_instance "main/instance:Sz[B]") (run_exp "main/$init1"))` |
| q6.kel、q7.kel | reorderinsthole の関数束縛への書き換え | どちらも `a`、終了 0 |
| q8.kel | inam の関数束縛の形 | `3:30: 型エラー: 曖昧な制約: Show を満たす型が決まりません…` |
| q9.kel | 関数束縛の本体の誤った接尾辞 | `3:47: 型エラー: 数値リテラル 300i8 の接尾辞 i8 はありません…`(宣言の終わりの検査の確認のつもりだったが、別の診断になった。6 節の 6 の判断材料にはならない) |
| r1.txt | REPL にパターンの束縛のインスタンス、次に `1 + 1` | 両 REPL とも型エラーの後に `_ : Int32 = 2`、終了 0 |
| inst2.kel、inst2.kirt、inst2.kir | HEAD の Diktor で `--emit-ir-text`、`keleut kir asm`、`keleut run inst2.kir`、`diktor --run-ir inst2.kir` | どちらも `init sz` / `after` / `3` / `3`、終了 0 |
| scan.py、scan-diktor-test.txt、scan-corpus.txt | インスタンスの本体の束縛の走査 | diktor/test/*.t: インスタンス 200、関数束縛 174、値束縛 30、9 ファイル。コーパス: 176、156、28、28 ファイル |

走査 scan.py は、`type instance` の本体の深さ 1 の `let` / `let rec` / `and` を、名前の直後(型パラメータの後)が `(` かどうかで分ける簡易なものである。文字列と行コメントは読み飛ばす。数は 261211-1 の数字(176、156、28、28)と一致した。
