# 調査報告: ctorqual(261211-1 の 2.2 節、コンストラクタの修飾子を検査する。V273)

対象の版は親 419e5d5、diktor ee4ce70 である。
【実測】は担当がビルド済みの `diktor` と `keleut` で走らせた結果、【推論】はソースを読んだだけの判断である。
パッチを当てたビルドは作っていないので、変更後の振る舞いはすべて【推論】である。

## 0 要約

- 修飾子を捨てるのは型検査だけである。
  構文解析は両実装とも `LongId` の全成分を木に残す(Diktor `lib/parser.mly:270-273`、`:1305-1309`、`:1319-1320`。keleut-front `src/actions.rs:587-592`、`:1826-1838`、`:1862-1872`)。
  `parser.mly` と `tables.rs` は変えずに済み、menhir は要らない。
- 捨てる箇所は各実装 3 つである。
  Diktor は `lib/elab.ml:1842-1848`(パターン)、`:2124-2127`(引数のないコンストラクタ)、`:2393-2397`(適用)。
  keleut-front は `types/elab.rs:1644-1652`、`:1899-1904`、`:2074-2079`。
- 検査に要る情報は既存の表にある。
  コンストラクタの持ち主の型 `owner` の `con_visibility[owner].vis_module` が、宣言したモジュールの内部名である(`lib/elab.ml:6923`、`:6966`、`types/flatten.rs:269-275`)。
  修飾子を `Decls.qualify` と同じ表(`unit_qualifiers`)で内部名に直して比べれば、「宣言したモジュールで、その位置から見える」を 1 回の比較で判定できる【推論】。
  新しい表は要らない。
- 拒否に変わる既存の試験とコーパスは 0 件である【実測と走査】。
  修飾付きコンストラクタを型検査まで通す既存の箇所は `diktor/test` に 5 か所(コーパスの 4 ファイルと printf で作る 1 ファイル)、`rustkeleut/crates/kir/tests/fixtures/src` に 1 か所あり、どれも宣言したモジュールの名前で修飾している。
- 現状で受理され、変更後に拒否になる形を 13 個の入力で確かめた(8 節)。
  `Zzz.A(1)`、`Option.Some(1)`、`T.A(1)`(型名での修飾)、`M.T.A(2)`、`Show.Some(1)`、import していない `M` での `M.A(2)`、パターンの `Q.A(n)` などである。
- 診断の文言に、今回見つけた非対称がある【実測】。
  未知のコンストラクタは、式では `未知のコンストラクタ: Nope`(修飾子を落とす)、パターンでは `未知のコンストラクタ: Zzz.Nope` と出る。
- V46 を「残す」とした文書に書いてある理由は「既存の `elab_pat` の振る舞いで、問題 1 の範囲外である」と、後の「261009-3 の 7 節の 2-8 の判断に依存する」の 2 つである(5 節)。

## 1 現在の実装

### 1.1 Diktor

構文解析は修飾子を残す。

- `lib/parser.mly:270-273` の `call` は、呼び出し先が `Ident (LongId comps)` で最後の成分が大文字なら `Construct (LongId comps, ...)` を作る。`comps` は全成分である。
- `lib/parser.mly:1305-1309` の `pat` は `long_id` から `PCtor (li, [])` と `PCtor ($1, $3)` を作る。
- `lib/parser.mly:1319-1320` の `bind_pat` は `upper_path` から `PCtor (LongId $1, ...)` を作る。
- `upper_path`(`:640-642`)は成分の数を制限しない。`M.T.A` も `X.Y.Z.B` も構文として通る。

型検査が最後の成分だけを使う。

- パターン: `lib/elab.ml:1842-1850`。
  `let cname = List.nth comps (List.length comps - 1)` の後、`Decls.resolve_ctor (intern cname)` で引く。
  見つからないときの診断だけが `show_long_id li`(全成分)を使う(`:1850`)。
- 引数のないコンストラクタ(`Ident` の経路): `lib/elab.ml:2082-2128`。
  `Decls.qualify (show_long_id li)` を値の環境で引き(`:2083`)、なければモジュールの値の別名を引き(`:2105-2109`)、それもなければ最後の成分が大文字のとき `elab_construct env level node last []` を呼ぶ(`:2124-2127`)。
- 適用: `lib/elab.ml:2393-2397`。`elab_construct` に `List.nth comps (List.length comps - 1)` だけを渡す。
- `elab_construct`(`lib/elab.ml:2642-2648`)は `cname`(文字列)だけを受け取る。
  見つからないときの診断は `"未知のコンストラクタ: " ^ cname` で、修飾子を表示しない(`:2645`)。

型検査より後ろは修飾子を読まない。
評価器(`lib/interp.ml:193`、`:348`)、網羅性検査(`lib/exhaust.ml:232`)、KIR の書き出し(`lib/ir_write.ml:381`、`:497`、`:503`)は、型検査が木に書いた `RCtor` と `RCtorPat` だけを読む。
`lib/dump.ml:220`、`:268` は木の `LongId` をそのまま表示する。

名前の表(`lib/decls.ml`)。

- コンストラクタの名前はモジュールで修飾されない。
  `flatten_modules` の `spell_ctors`(`lib/elab.ml:6819-6823`)は単位の接頭辞だけを付ける(`A`、起点でない単位では `%3.A`)。
  型の名前はモジュールで修飾される(`M.T`、`%3.M.T`)。
- `resolve_ctor`(`lib/decls.ml:505`)は `unit_ctors` の (現在の単位, 名前) から内部名を引く。
- `ctor_owner`(`lib/decls.ml:745`)がコンストラクタから型を引く。
- `con_visibility`(`lib/decls.ml:584`)は、モジュールの中の型だけに登録される。
  値は `{ vis_module = sname; vis_pub }` で、`sname` は `qualifier mname`(`lib/elab.ml:6923`、`:6813-6817`)、つまり `Decls.mark_spelling unit mname` である。
  起点では `M`、起点でない単位では `%3.M` になる。
  トップレベルの型と標準環境の型には登録がない。
- `unit_qualifiers`(`lib/decls.ml:487`)は (単位, 修飾名の先頭) から内部名を引く。
  書き込むのは、起点でない単位のモジュール宣言(`lib/elab.ml:6816`)、import したクラス(`:7425`)、import したモジュール(`:7435`)である。
  `Decls.qualify`(`lib/decls.ml:510-518`)がこれで修飾名の先頭を置き換える。
- `check_ctor_visible`(`lib/decls.ml:616-622`)が、非公開の型のコンストラクタをモジュールの外で使う形を拒否する。

### 1.2 keleut-front

Diktor の写しで、構造は同じである。

- 構文解析: `src/actions.rs:587-592`(`ExpKind::Construct(LongId(comps), args)`)、`:1826-1838`(`pat`)、`:1862-1872`(`bind_pat`)。全成分を残す。
- パターン: `src/types/elab.rs:1634-1656` の `elab_ctor_pat`。`li.0.last()` だけを使う(`:1644`)。
- 引数のないコンストラクタ: `src/types/elab.rs:1899-1904`。
- 適用: `src/types/elab.rs:2074-2079`。
- `elab_construct`: `src/types/elab.rs:2170-2183`。`cname: &str` だけを受け取る。
- 表と補助関数: `src/types/decls.rs:360`(`resolve_ctor`)、`:371-384`(`qualify`)、`:513-515`(`visible_here`)、`:552-562`(`check_ctor_visible`)、`src/types/flatten.rs:269-275`(`con_visibility` への登録)、`src/types/units.rs:479`、`:491`(import したクラスとモジュールの `unit_qualifiers`)。

### 1.3 現状の振る舞い【実測】

`doc/log/261211-1-spike/examples/v273-qual.kel` は、`diktor` も `keleut run` も `1` を出して終了コード 0 である。
`diktor --type-check` と `keleut check` はどちらも `w : M.T`、`v : Option[Int32]`、`u : M.T`、`r : Int32`、`_ : {}` を出して 0 である。
261211-1 の 492 行の記述(`Zzz.A(1)`、`List.Some(1)`、`M.T.A(2)`、パターンの `Q.A(n)` が受理される)と合う。

そのほかの現状は 8 節の表にまとめた。要点は次のとおりである。

- 修飾子は、存在しない名前、型名、クラス名、エフェクト名、別のモジュール名、3 成分以上のどれでも受理される。
- 未知のコンストラクタの診断は、式が `未知のコンストラクタ: Nope`、パターンが `未知のコンストラクタ: Zzz.Nope` で食い違う(p02c、p02d)。
- 非公開のコンストラクタは、修飾子が何であっても可視性の診断になる(p03、p03b、p03c)。
- 対話的な実行(`diktor --repl`、`keleut repl`)でも同じく受理される(repl1.txt)。
- 両実装の出力は、試した全部の入力で一致した。

## 2 変更の設計案

### 2.1 規則

`Q.C`(成分がちょうど 2 個)を受理するのは、次の両方が成り立つときだけとする。

1. `C` の持ち主の型が、モジュールの中で宣言されている(`con_visibility` に登録がある)。
2. その位置で名前 `Q` が指すモジュールが、その型を宣言したモジュールである。

成分が 3 個以上の形は、モジュールを入れ子にできない(LangSpec §15.3 の 1734 行、`diktor` は `未実装: module の入れ子(M10)` で終了コード 4。p14【実測】)ので、指す先がなく、常に拒否する。
成分が 1 個の形は今までどおりである。

### 2.2 置き場所と判定【推論】

共通の補助関数を 1 つ足し、3 か所から呼ぶ。

- Diktor: `lib/decls.ml` の `check_ctor_visible`(`:616`)の隣に `check_ctor_qualifier` を置く。
  引数は、ソースに書いた成分の並び `comps`、解決したコンストラクタ `ctor`、持ち主 `owner` である。
- keleut-front: `src/types/decls.rs` の `check_ctor_visible`(`:552`)の隣に同名の関数を置く。

判定は次の形で足りる。

```ocaml
(* 案。comps は LongId の成分 *)
let check_ctor_qualifier comps owner =
  match comps with
  | [ _ ] -> ()
  | [ q; _ ] ->
      let qm = match Hashtbl.find_opt unit_qualifiers (!current_unit, q) with Some h -> h | None -> q in
      (match Hashtbl.find_opt con_visibility owner with
       | Some v when v.vis_module = qm -> ()
       | _ -> type_error ...)
  | _ -> type_error ...
```

この比較が「宣言したモジュール」と「その位置から見える」の両方を兼ねる理由は次のとおりである。

- 起点の単位では、同じファイルのモジュールの内部名は接頭辞のない `M` で、`unit_qualifiers` に登録がないので、書いた `M` がそのまま `vis_module` の `M` と一致する。
- 起点でない単位では、自分のモジュール `M` は `unit_qualifiers[(u, "M")] = "%u.M"` に登録され(`lib/elab.ml:6816`)、`vis_module` も `%u.M` である。
- import したモジュールは `unit_qualifiers[(u, "M")] = "%3.M"` に登録される(`lib/elab.ml:7435`)。
- `from "p" import M.T` は `M` を束縛しないので(LangSpec 1778 行)、`unit_qualifiers` に登録がなく、書いた `M` は `%3.M` と一致しない。
- トップレベルと標準環境の型は `con_visibility` に登録がないので、どの修飾子も一致しない。

呼ぶ位置は 3 か所である。
`elab_construct` に `cname` ではなく `LongId` を渡すように引数を変えるのが素直である(Diktor `:2127`、`:2395`。keleut-front `:1903`、`:2078`)。
そうすれば、未知のコンストラクタの診断も式とパターンで同じ `show_long_id li` にできる。

値や型の修飾名の既存の解決関数を、そのまま再利用することはできない【推論】。

- 値は `Decls.qualify (show_long_id li)` を値の環境の鍵にして引く(`lib/elab.ml:2083`)。コンストラクタは値の環境にない。
- 型は `resolve_con`(`lib/decls.ml:552-556`)が `M.T` の形の内部名で `datas` と `aliases` を引く。コンストラクタの内部名は `M.` を含まない。
- 再利用できるのは部品である。`unit_qualifiers` の引き方(`qualify` の中身)と、`con_visibility` の `vis_module` を使う。
  `qualify` から「先頭の成分を内部名に置き換える」部分を小さい関数に切り出し、`qualify` と新しい検査の両方から呼ぶ形にすると、解決の規則が 1 か所にまとまる。

### 2.3 場合ごとの結果【推論】

| 形 | 変更後 | 根拠 |
| --- | --- | --- |
| `M.A(1)`、`case M.A(n)`(同じファイルの `module M` の公開の型) | 受理 | `vis_module = "M"` |
| モジュール `M` の中から `M.A(1)`(p01) | 受理 | 同上。可視性は `current_module = Some "M"` で通る |
| `Counter.Counter(3)`(コンパニオン型。p06) | 受理 | 修飾子はモジュール `Counter` として一致する |
| import した `M` での `M.A(1)`(i1、`import.t:512`、`:539`) | 受理 | `unit_qualifiers` が `%n.M` を返す |
| 起点でない単位の中の `M.A(5)`(i5 の `lib/k.kel`) | 受理 | `unit_qualifiers[(u, "M")] = "%u.M"` |
| `Zzz.A(1)`(存在しない名前) | 拒否 | 一致しない |
| `N.A(1)`(`A` は `M` の宣言。`N` は別のモジュール) | 拒否 | 一致しない |
| `M.A(1)`(`A` はトップレベルの宣言。p10) | 拒否 | `con_visibility` に登録がない |
| `Option.Some(1)`、`List.Cons(...)`(標準環境。p04) | 拒否 | 登録がない |
| `T.A(1)`(型名での修飾。p05) | 拒否 | 登録がない。2-8 を採るときに受理へ戻す形 |
| `Show.Some(1)`、`Console.Some(2)`、`Int32.Some(3)`(p09) | 拒否 | 登録がない |
| `M.T.A(2)`、`X.Y.Z.B`(p11) | 拒否 | 成分が 3 個以上 |
| `from "p" import M.T` の後の `M.A(2)`、`T.A(3)`(i2) | 拒否 | `M` を束縛していない。`T` は型名 |
| import した `Top` の `Top.TopC(3)`、`M.TopC(2)`(i3) | 拒否 | `TopC` はトップレベルの宣言 |
| import した型のモジュールと同名の、自分の `module M` での `M.A(2)`(i4) | 拒否 | 書いた `M` は自分のモジュールで、`A` を宣言していない |
| 非公開の型のコンストラクタを外から `M.A(1)`(p03) | 拒否(今と同じ可視性の診断) | 2.4 節 |
| 操作節の引数パターンの中の `Zzz.A(n)`(p15) | 拒否 | 同じ `elab_pat` を通る |
| `let` の分解 `let Q.A(k) = u`、無名関数の引数 `fn(Zzz.A(n))`(p17) | 拒否 | 同じ `elab_pat` を通る |

### 2.4 診断の文言、位置、順序の案

位置は今の「未知のコンストラクタ」と同じにする。
式は `Construct` か `Ident` のノードの先頭(p02c は 1:9)、パターンはパターンの先頭(p02d は 1:41)である【実測】。

文言は 1 種類にそろえる案を推奨する。

```text
型エラー: 未知のコンストラクタ: Zzz.A(コンストラクタ A は Zzz の中の宣言ではありません。修飾を外してください)
```

- 先頭を既存の `未知のコンストラクタ: ` にそろえ、案内を括弧で添える。`未知の型: Pub(M.Pub と修飾してください)`(`diktor/test/visibility.t:58`)と同じ形である。
- 表示する名前は `show_long_id li`(ソースに書いたとおり)にする。内部名の接頭辞を出さない。
- 案内を「修飾を外してください」だけにする理由は、検査を通ったコンストラクタは修飾しなければ必ず使えるからである(`resolve_ctor` で解決でき、可視性も通っている)。
  「`M.A` と修飾してください」と案内すると、`M` を束縛していない位置(i2)では、従っても通らない。
- 成分が 3 個以上の形も同じ文言でよい。

あわせて、式の側の「未知のコンストラクタ」も全成分を表示するようにそろえる(`lib/elab.ml:2645`、`types/elab.rs:2182`)。
`未知のコンストラクタ:` を期待する既存の試験は `diktor/test/classes.t:434`(`Some`)と `diktor/test/eval.t:730`(`Foo`)の 2 か所で、どちらもソースが修飾していないので、期待出力は変わらない【実測(grep)】。

検査の順序は、次を推奨する。

1. 最後の成分でコンストラクタを引く。なければ `未知のコンストラクタ: <全成分>`。
2. `check_ctor_visible`(今のまま)。
3. `check_ctor_qualifier`(新設)。

可視性を先にすると、非公開のコンストラクタに誤った修飾子を付けた形(p03b、p03c)の診断が今のまま変わらず、新しい診断が非公開の宣言の所在を漏らすこともない。
逆の順序(修飾子が先)にすると、型の `Zzz.T` が `未知の型` になるのと並びはそろうが、p03b と p03c の出力が変わる。既存の試験にこの形はない(3 節)。

### 2.5 両実装で同じにする方法

- 関数の名前、引数、呼ぶ順序、文言を一致させる。keleut-front の該当箇所は Diktor の写しなので、行ごとに対応が取れる。
- 新しい cram(`diktor/test/ctor_qual.t` を新設する案)に、2.3 節の表の全部の行と 2.4 節の順序の形を入れる。
  `kconform extract-corpus` がヒアドキュメントの `.kel` をコーパスに取り出すので、`kf`、`kr-*`、`x-ir` のペアと `cargo test -p keleut-front`(`KELEUT_FRONT_DIKTOR`)が keleut-front の出力を Diktor と比べる。
- import の形は複数のファイルが要る。`diktor/test/import.t:488-531` と同じ書き方(`mkdir`、ヒアドキュメント、`(cd dir && diktor main.kel)`)にする。
- 対話的な実行の形を 1 つ入れる(モジュールを前の入力で宣言し、後の入力で `M.A(1)` と `Zzz.A(2)`)。

## 3 変わる既存の試験と期待出力

期待出力が変わる既存の試験は 0 件である。数え方は次のとおりである。

### 3.1 木の走査【実測】

`diktor --dump-ast` を、`rustkeleut/conformance`、`diktor/test`、`doc`、`bench`、`rustkeleut/bench`、`diktor/lib` の下の全部の `.kel`(5,298 個。コーパスの 1,147 個を含む)に 1 つずつかけ、`(construct X.Y` と `(pctor X.Y` で最後の成分が大文字のものを集めた。
589 個は構文エラー(終了コード 2)で木が出ない。この 589 個は型検査に届かないので、変更の影響を受けない。
引数のない修飾付きコンストラクタ(`M.B`)は、式では木に `M.B` とだけ出て印が付かないので、この走査では拾えない。3.2 節の文字列の走査で補った。

`doc/log` の外で見つかったのは次の 5 ファイルである。

| ファイル | 形 | 元の cram | 変更後 |
| --- | --- | --- | --- |
| `rustkeleut/conformance/corpus/ast/0004-path.kel:4` | `Parser.Parser(g)` | `diktor/test/ast.t:67`、期待は `:74` | 変わらない。`--dump-ast` の試験。型検査にかけると 2 行目の別のエラーで止まる【実測】 |
| `corpus/import/0025-kind_main.kel:7` | `M.Mk(4)` | `diktor/test/import.t:512` | 受理のまま。`M` は import したモジュール(`import.t:495-499`)で `Mk` を宣言している |
| `corpus/ir_emit/0009-ext.kel:11` | `M.N(1)` | `diktor/test/ir_emit.t:708` | 受理のまま |
| `corpus/premise/0019-pr16.kel:6-7`、`:11` | `M.N`、`M.C(...)`(パターン 4 個、式 2 個と引数のない `M.N` が 2 個) | `diktor/test/premise.t:280-285` | 受理のまま |
| `corpus/visibility/0026-vispub.kel:4-5` | `M.Q(1)`、`case M.Q(n)` | `diktor/test/visibility.t:602-603` | 受理のまま |

### 3.2 文字列の走査【実測(grep)】

「大文字で始まる名前 `.` 大文字で始まる名前」の形を grep した。

- コーパス(`rustkeleut/conformance/corpus/**/*.kel`): 27 行。全部を読んだ。コンストラクタの位置にあるのは 3.1 節の 5 ファイルだけで、残りは型の位置(`M.Pub`、`M.L[_]`、`A.T` など)である。
- `diktor/test/*.t` と `diktor/test/**/*.kel`: 106 行。コマンドとヒアドキュメントの行(39 行)を全部読んだ。
  コーパスにない形は 2 つである。
  `diktor/test/import.t:539` の `get(M.Mk(1))`(printf で作るファイル。`import { M, M.get }` なので受理のまま)と、`diktor/test/trailing_block.t:232` の `M.Foo { k }`(構文エラーの試験。変わらない)。
- `rustkeleut/conformance` のコーパス以外の `.t`、`.kel`、`known-diffs.toml`、`bench`、両方の `prelude.kel`: コンストラクタの位置の該当なし。
- `doc/sample.kel` と `diktor/test/sample/sample.kel`: 635 行の `Parser.Parser[(String, String)]` だけで、型の位置である。
- `rustkeleut/crates/**/*.rs`、`*.kel`、`*.kirt`: `crates/kir/tests/fixtures/src/ir_emit_009.kel:11` の `M.N(1)`(`ir_emit.t:708` と同じプログラム。受理のまま)。`.rs` の中の Keleut の断片に該当なし。
- `doc/LangSpec.md`、`doc/IRSpec.md`: 修飾付きコンストラクタの例はない。

### 3.3 個数

- 拒否に変わる既存の試験、コーパス、期待出力: 0 件。261211-1 の 99 行の「0 件」と合う。
- 受理のまま残る修飾付きコンストラクタの箇所: `diktor/test` に 5 か所(`premise.t:280-285`、`import.t:512`、`import.t:539`、`visibility.t:602-603`、`ir_emit.t:708`)と、kir の fixture の元ファイル 1 か所。
- 型検査に届かないので関係しない箇所: 2 か所(`ast.t:67`、`trailing_block.t:232`)。
- `known-diffs.toml` に関係する登録はない(`V46`、`V273` を grep して 0 件)。

`doc/log` の下の過去の材料には、変更後に拒否になる例がある(`doc/log/261211-1-spike/examples/v273-qual.kel`、`doc/log/261017-3-spike/V48/verify/ex/imp/main.kel` の `Absurd.MkA` と `Opt2.Sm` など)。
これらは試験ではなく、期待出力を持たない。

## 4 仕様と文書の直す箇所

### 4.1 `doc/LangSpec.md`

- §15.1 の 1700 行の後ろに足す。案:

  > コンストラクタを `M.C` と修飾して書けるのは、`M` が、そのコンストラクタを持つ `newtype` を宣言したモジュールで、その位置から `M` を参照できるときだけである。
  > トップレベルで宣言した型と標準環境の型のコンストラクタは、修飾できない。型の名前で修飾することもできない(`Option.Some` とは書けない)。
  > この規則は、式にもパターンにも適用する。

- §15.4 の 1778〜1779 行(`from "p" import M.n` は `M` を束縛しない)は、文面を変えなくても上の規則から `M.C` が書けないことが導ける。
  明示するなら 1780 行の後ろに「`M` を束縛していなければ、コンストラクタを `M.C` と修飾することはできない」を 1 文足す。
- §10.2(899〜909 行)と §11.1 の表(923 行)は修飾に触れていない。§15.1 への参照を 1 文足すかどうかは計画が決める(推奨は足さない。規則は §15.1 の 1 か所に置く)。
- 文法の要約(2338 行の `long_id`、2358 行と 2361 行の `pat`、`bind_pat`、2372 行)は変えない。構文は変わらない。

### 4.2 `doc/sample.kel`

修飾付きコンストラクタの記述も例もない(833〜834 行は可視性の説明)。
変えなくても食い違いは生じない。
足すなら 834 行の後ろにコメントを 1〜2 行置くが、行が増えるので `diktor/test/sample/sample.kel` の同期と行番号の付け替え(`test/sample/README.md` の手順)が要る。
ほかの項目が `sample.kel` を改訂するなら、その同期に相乗りさせるのがよい。

### 4.3 `doc/IRSpec.md`

変えない【推論】。
KIR はコンストラクタを型のシンボルと名前の組で指し(228 行)、修飾子は KIR に出ない。受理されるプログラムの KIR は変わらない。

### 4.4 `AGENTS.md`

変えない。コマンドも試験の置き場所も変わらない。

### 4.5 Diktor の注釈(literate の記事)

- `lib/elab.ml:1819-1840`(§11.8 コンストラクタパターン): 修飾子の検査を 1 段落足す。
- `lib/elab.ml:2052-2053`(§11.11 の「大文字で始まる名前が値の環境になければ…」): 修飾付きの形の扱いを足す。
- `lib/elab.ml:2362`(§11.14)と `:2604` 以降(§11.18 コンストラクタの適用): `elab_construct` の引数が変わることと検査の順序を書く。
- `lib/decls.ml:355-457`(§6.4): 418 行の「コンストラクタの可視性は、所属する newtype の pub に従う」の近くに、修飾子の規則と、内部名がモジュールで修飾されないのに修飾子を検査できる理由(`vis_module`)を書く。
- `lib/parser.mly:256-267`: 「`call` は最後の要素だけを見て判定する」は構文の分類の説明で、正しいまま残る。修飾子は第11章が検査する、と 1 文足すかは任意である。
- 注釈には D/V 番号、計画、経緯を書かない(既存の規範)。`tools/litcheck.py` を通す。

### 4.6 keleut-front の rustdoc

`types/decls.rs` の新しい関数と、`types/elab.rs:2170` の `elab_construct` の引数の説明を日本語で書く。

### 4.7 台帳

V273 を解消、V46 を解消(V273 と同じ修正で閉じる)と記録する。
V46 は `doc/log/261017-3-spike/inventory/ledger.md:52` と `diktor/doc/log/260926-2-m34.md:339` で「残す」である。

## 5 覆す過去の決定とその所在

- **V46 を「直さない」「残す」とした扱い**。
  - `diktor/doc/log/260926-1-plan.md:88`(0.2 節の一覧。扱いは「直さない」)。
  - 同 `:244`、`:250-252`(2.2 節「延期するもの」)。引用: 「**コンストラクタパターンの修飾子**(V46)。`elab_pat` は修飾子を見ずに、名前の最後の成分でコンストラクタを引く。V39 の修正で、この緩さが操作節でも見えるようになる(§3 の (6))。」
  - 同 `:906-908`(§3 の (6) リスク)。引用: 「`elab_pat` は修飾子を見ずに、名前の最後の成分でコンストラクタを引く。そのため、`case ask(Option.MkBox(n))`(b15)も受理される(diktor-i1 で `3`、実測)。これは既存の `elab_pat` の振る舞いで、問題 1 の範囲外である。」
  - 同 `:4407`(台帳の行。「残す」)、`diktor/doc/log/260926-2-m34.md:339`(「残す」)。
  - 書いてある理由は「既存の振る舞いで、その計画の問題 1(V39)の範囲外」だけである。直すと困る、という理由は書かれていない。
- **V46 を 2-8 の判断に依存するとして独立の項目にしなかった扱い**。
  - `doc/log/261017-3-plan.md:72`: 「V46 は 261009-3 の 7 節の 2-8(コンストラクタの修飾)の判断に依存し、V51 は X-D74 が閉じるので、独立の項目にしない。」
  - 同 `:234-235`: 「V46(コンストラクタパターンの修飾子を見ない)。記録の扱いは「残す」で 260926-1 の 2.2 節は延期に挙げるが、直し方が 261009-3 の 7 節の 2-8(コンストラクタの修飾と一意性)の判断に依存する。」
  - 今回は 2-8 の判断を待たずに、モジュール名での修飾だけを検査する。
- **261009-3 の 7 節の指摘 2-8 との関係**。
  - `doc/log/261009-1-review.md:185-187`: 「案は、コンストラクタを型名で修飾できるようにし(`Tree.Leaf`)、一意性を型ごとに緩めることである。修飾せずに使えるのは、見えているコンストラクタの中で名前が一意なときに限る。コンパニオン型(§15.1)の仕組みと同じ形になる。」
  - `doc/log/261009-3-proposal.md:489`: 推奨は「`Tree.Leaf` の修飾を許し、一意性を型ごとにする」。所有者の判断は出ていない(`doc/log/261017-3-plan.md:232` が判断 9-9 として保留に挙げる)。
  - 今回の変更は 2-8 を覆さないが、`T.A`(p05。現状は偶然に受理される)を拒否にする。2-8 を後で採ると、この形を受理に戻すことになる(261211-1 の 100 行が同じことを書いている)。
  - コンパニオン型の `Counter.Counter(3)` は、今回はモジュール名での修飾として受理し、2-8 の後は型名での修飾としても読める。どちらでも同じコンストラクタを指すので、衝突しない【推論】。

## 6 計画が決めるべき未決の点と推奨

1. **診断の文言**。推奨は 2.4 節の 1 種類(`未知のコンストラクタ: Q.C(コンストラクタ C は Q の中の宣言ではありません。修飾を外してください)`)。
   場合ごとに文言を分ける案(未知のモジュール、別のモジュールの宣言、トップレベルの宣言、3 成分以上)は、実装が持たない「モジュールの一覧」の表を要し、両実装をそろえる箇所が増える。
2. **可視性の診断との順序**。推奨は可視性が先(2.4 節)。p03b と p03c の出力が変わらない。
3. **式の側の「未知のコンストラクタ」に修飾子を表示するか**。推奨は表示する(パターンの側とそろえる)。既存の期待出力は変わらない。
4. **型名での修飾 `T.A` を今回拒否にするか**。推奨は拒否(261211-1 の 2.2 節の文面どおり)。2-8 を採る見込みが高いなら、型名での修飾だけを検査から外す選択もあるが、規則が 1 つ増える。
5. **新しい試験の置き場所**。推奨は `diktor/test/ctor_qual.t` の新設と `kconform extract-corpus`。期待出力の更新は実装のコミットと分ける。
6. **`doc/sample.kel` に書くか**。推奨は書かない(4.2 節)。ほかの項目が `sample.kel` を改訂するなら 1〜2 行を相乗りさせる。
7. **import したクラスと同名の自分のモジュール**(7 節のリスク 2)。推奨は今回の範囲に入れず、食い違いとして番号を振って記録する。
8. **V46 の台帳の扱い**。推奨は V273 と同時に解消と記録する。

## 7 リスクと最初に測るべきこと

1. **モジュールの同一性の判定(設計の土台)**【推論】。
   `vis_module` と、`unit_qualifiers` で直した修飾子が、起点、起点でない単位、import したモジュールの 3 つの場合に同じ綴りになる、という読みはソースだけに基づく。
   実装の最初に、i1(import した `M`)、i5(起点でない単位の中の `M.A`)、p01(モジュールの中からの自己修飾)、対話的な実行の 4 つが受理のまま残ることを測る。
2. **import したクラスと同名のモジュール**【実測】。
   `unit_qualifiers` は、import したクラス(`lib/elab.ml:7425`)とモジュール(`:7435`)を同じ鍵 (単位, 名前) に書く。
   起点が型クラス `M` を import し、自分で `module M` を宣言すると、今でも値の `M.z` が `未束縛の変数: M.z` になる(`cls/main.kel`。両実装とも終了コード 1)。
   同じファイルにクラス `M` とモジュール `M` を宣言する形は通る(p16)。
   新しい検査は同じ表を使うので、この形では正しい `M.A(1)` も拒否する。既存の値の振る舞いと同じ向きの誤りで、今回の変更が作るものではないが、計画に書いておく。
3. **検査を呼び忘れる経路**。
   コンストラクタを引く箇所は 3 つ(パターン、`Ident`、適用)である。`Ident` の経路(`lib/elab.ml:2127`)は引数のない `M.B` だけが通り、木の走査で拾いにくい。試験に `M.B`、`Zzz.B` の式とパターンを必ず入れる。
4. **対話的な実行**。
   `keleut repl` と `diktor --repl` は、前の入力のモジュールを起点の名前として持つ。受理と拒否の両方を 1 つずつ測る。
   keleut-front は拒否した入力を変更の記録で巻き戻すので、新しい検査が表を書き換えないこと(読むだけであること)を守る。
5. **走査の限界**。
   3 節の「0 件」は、木の走査と文字列の走査による。パッチを当てたビルドで `dune runtest` と kconform を走らせた結果ではない。実装の後の最初の全体の試験で確かめる。
6. **`doc/log` の過去の例**。変更後に拒否になる例が残る(3.3 節)。試験ではないので直さないが、記録に 1 行書く。

## 8 実測した入力の一覧

置き場所は `doc/log/261211-2-spike/probe/ctorqual/` である。
どの入力も `diktor FILE` と `keleut run FILE` を 1 回ずつ、`timeout 20` を付けて走らせた。出力と終了コードは、全部の入力で両実装が一致した。

| 入力 | 内容 | 現状の結果 |
| --- | --- | --- |
| `v273-qual.kel` | 261211-1 の例の写し | `1`、0。`--type-check` と `keleut check` も 0 |
| `p01-own.kel` | モジュールの中から `M.A(1)`、`case M.A(n)`、`case M.B` | `1`、0 |
| `p02-unkval.kel` | `Zzz.f(1)` | `1:9: 型エラー: 未束縛の変数: Zzz.f`、1 |
| `p02b-unktype.kel` | `let x: Zzz.T = 1` | `1:8: 型エラー: 未知の型: Zzz.T`、1 |
| `p02c-unkctor.kel` | `Zzz.Nope(1)`(式) | `1:9: 型エラー: 未知のコンストラクタ: Nope`、1 |
| `p02d-unkctorpat.kel` | `case Zzz.Nope(n)` | `1:41: 型エラー: 未知のコンストラクタ: Zzz.Nope`、1 |
| `p03-priv.kel` | 非公開の `M.A(1)` を外から | `2:9: 型エラー: コンストラクタ A は module M の外からは参照できません(newtype M.T に pub を付けてください)`、1 |
| `p03b-privwrong.kel` | 非公開の `A` に別のモジュール `N.A(1)` | p03 と同じ文言(3:9)、1 |
| `p03c-privunk.kel` | 非公開の `A` に `Zzz.A(1)` | p03 と同じ文言(2:9)、1 |
| `p04-std.kel` | `Option.Some(1)`、`List.Cons(1, List.Nil)`、`case Option.Some(n)`、`case Option.None` | `1`、0 |
| `p05-typequal.kel` | `T.A(1)`、`case T.A(n)`、`case T.B`(型名での修飾) | `1`、0 |
| `p06-companion.kel` | `Counter.Counter(3)`、`case Counter.Counter(k)` | `3`、0 |
| `p09-classeff.kel` | `Show.Some(1)`、`Console.Some(2)`、`Int32.Some(3)` | 出力なし、0 |
| `p10-othermod.kel` | トップレベルの `A`、`B` に `M.A(1)`、`M.B` | 出力なし、0 |
| `p11-three.kel` | `M.T.A(2)`、`M.T.B`、`case M.T.A(n)`、`case X.Y.Z.B` | 出力なし、0 |
| `p13-nullary.kel` | `M.B`、`Zzz.B`(式)、`case M.B`、`case Zzz.A(n)` | `0`、0 |
| `p14-nested.kel` | `module M { module N { ... } }` | `1:12: 未実装: module の入れ子(M10)`、4 |
| `p15-opclause.kel` | 操作節の引数パターンの `Zzz.A(n)` | `4`、0 |
| `p16-samefile-class.kel` | 同じファイルのクラス `M` とモジュール `M`、`M.z`、`M.A(1)` | `1`、0 |
| `p17-lower.kel` | `M.T.A(2)`、`fn(Zzz.A(n)) => n`、`let Q.A(k) = u` | 非網羅の警告 2 行と `6`、0 |
| `imp/i1-mod.kel` | import した `M` で `M.A(1)`、`case M.A(n)` | `1`、0 |
| `imp/i2-member.kel` | `import M.T` の後に `A(1)`、`M.A(2)`、`T.A(3)` | 出力なし、0 |
| `imp/i3-top.kel` | import した `Top` と `M` で `TopC(1)`、`M.TopC(2)`、`Top.TopC(3)` | `ok`、0 |
| `imp/i4-localM.kel` | `import M.T` と自分の `module M`、`M.A(2)` | `ok`、0 |
| `imp/i5-lib.kel` | ライブラリの中の `M.A(5)` と `case M.A(n)` | `5`、0 |
| `imp/i6-unimported.kel` | 型を import せずに `case M.A(n)` | `2:27: 型エラー: 未知のコンストラクタ: M.A`、1 |
| `cls/main.kel` | import したクラス `M` と自分の `module M`、`M.z` | `4:9: 型エラー: 未束縛の変数: M.z`、1 |
| `repl1.txt` | `diktor --repl` と `keleut repl` に、`M.A(1)`、`Zzz.A(2)`、`M.B`、`Option.Some(1)`、パターンの `Q.A(n)` | 全部受理。`_ : M.T = A(2)` など、0 |
| `corpus/ast/0004-path.kel` | `diktor --type-check` と `keleut check` | `a : Option[Int32]` の後、`2:9: 型エラー: コンストラクタ Cons の引数が不足しています(式では全フィールド必須)`、1 |

走査の出力は同じ場所の `ast-scan.txt`、`ast-scan2.txt`、`ctor-uses.txt`、`dumpfail.txt`、`txt-corpus.txt`、`txt-dtest.txt` にある。
最初の `i3-top.kel` は `k.TopC(4)` を含み構文エラー(`レコードのラベルに大文字識別子は使えません`)になったので、その行を除いて走らせ直した。
最初の `p15-opclause.kel` は操作節の総和性のエラーになったので、`case ask(_)` を足して走らせ直した。
