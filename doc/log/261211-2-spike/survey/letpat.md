# 調査報告 letpat: `let` の最も外側のパターンにリテラルと `#Case` を許す(261211-1 の 2.4 節)

調べた版は、親 419e5d5、diktor ee4ce70 である。
【実測】は、ビルド済みの `diktor` と `keleut` で筆者が走らせた結果である。
【推論】は、ソースを読んだだけの判断である。
【引用】は、261211-1 の検討で別の担当が測った結果(`rk-wf/simplify-261211/digest.txt` 175〜209 行)で、筆者は確かめていない。
menhir、dune、cargo は走らせていない。

## 0 要約

- 禁止の所在は文法の 1 か所だけである。`diktor/lib/parser.mly:1316-1322` の `bind_pat` が、`pat`(1301〜1313 行)の持つ `NUMBER`、`HYPHEN NUMBER`、`TEXT`、`BOOL`、`HASH_IDENT`、`HASH_IDENT LPAREN pat_args RPAREN` の 6 規則を持たない。`with` の束縛(705、706、730、731 行)と関数の引数(925 行)は `pat` を使う。
- 括弧で囲んだ `let (1) = e` や `let (#A(x)) = e` は今も受理される【実測】。`paren_pat` は中身のパターンをそのまま返すので、`--dump-ast` は `(dlet (binding 1 = 1))` になり、括弧の跡は木に残らない【実測】。したがって、6 規則を足して作られる木は、今も作れる木と位置(桁)だけが違う。型検査、網羅性の検査、KIR、実行はすでに通っている道である【推論】。
- 型検査より後ろの変更は要らない。変えるのは、Diktor の `parser.mly`(6 規則と注釈)、keleut-front の `src/tables.rs`(作り直し)と `src/actions.rs`(6 つのキーを既存の腕に足す)である。KIR と IRSpec は変わらない。
- 期待出力が変わる既存の試験は 1 ブロックだけである。`diktor/test/reserved_word.t:24-27` の `let true = 1` が、予約語の構文エラー(終了 2)から型エラー(終了 1)に変わる【推論】。コーパス(`rustkeleut/conformance/corpus/`)に該当する形は 0 本である【実測、grep】。
- 最大の未決の点は `BOOL` の扱いである。`true` と `false` を足すと、予約語の誤用の判定(`driver.ml` §16.3a と `parser.rs:321`)にある `true`/`false` の例外が、もう効かない分岐になる見込みである【推論】。推奨は「`BOOL` も足し、例外の分岐は両実装から同時に除き、`reserved_word.t` の該当ブロックを別の位置の `true`(`r.true` など)に差し替える」である。
- 覆す所有者の決定はない。946〜947 行の文は最初の LangSpec(eadf7ed、2026-09-21)から実装の記述としてあり、決定番号は付いていない。

## 1 現在の実装

### 1.1 Diktor の文法

- `let` の規則: `parser.mly:738`(`LET binding`)、740(`LET REC binding and_bindings`)、764〜766(`and_bindings`)。`pub` は 734 行の `PUB decl_body` で付く。
- `binding`: 799〜806 行。関数の形 `lower_id typarams_opt LPAREN params RPAREN sig_tail EQ exp`(800 行)と、パターン束縛の形 `bind_pat annot_opt EQ exp`(804 行)。
- `bind_pat`: 1315〜1322 行。`LOWLINE`、`lower_id`、`upper_path`、`upper_path LPAREN pat_args RPAREN`、`record_pat`、`paren_pat` の 6 規則。
- `pat`: 1301〜1313 行。11 規則。`bind_pat` にない規則は、`NUMBER`(1303)、`HYPHEN NUMBER`(1304)、`TEXT`(1305)、`BOOL`(1306)、`HASH_IDENT`(1310)、`HASH_IDENT LPAREN pat_args RPAREN`(1311)と、`long_id` の小文字の呼び出しの形(1307〜1309)である。
- `with` の束縛: 705、706、730、731 行。どれも `WITH pat EQ exp`。
- 関数の引数: 925 行 `param: pat annot_opt`。
- 分けた理由の注釈: §3.16(770〜785 行)と §3.22(1268〜1273 行)。理由は、`case print(m)` のための小文字の呼び出しの形と `let f(x) = e` の関数の形が reduce/reduce になることだけである。リテラルと `#Case` を外した理由は書かれていない。782〜783 行は「`bind_pat` は、`_`、変数、大文字で始まるコンストラクタ、レコード、タプルだけを受理する」と書く。
- `paren_pat`(1343 行〜)は、要素が 1 個でカンマも `...` もないとき、中身のパターン `p` をそのまま返す。位置も中身の位置である(`let (true) = 1` の型エラーは 1:6 を指す【実測】)。

### 1.2 keleut-front

- 表: `rustkeleut/crates/keleut-front/src/tables.rs`。260〜265 行に `bind_pat` の 6 規則、267 行に `binding: bind_pat annot_opt EQ exp`。9 行の `PARSER_MLY_MD5` は `bc594b4ba81f4449f05e4f75c3fd138a` で、今の `parser.mly` の MD5 と一致する【実測、md5sum】。
- 意味動作: `src/actions.rs`。規則の文字列(`Prod` の `key`)で対応づける。パターンは 1805〜1874 行。`"pat: NUMBER"`(1809)、`"pat: HYPHEN NUMBER"`(1813)、`"pat: TEXT"`(1818)、`"pat: BOOL"`(1822)、`"pat: HASH_IDENT"`(1840)、`"pat: HASH_IDENT LPAREN pat_args RPAREN"`(1847)の腕がある。`bind_pat` の腕は 1806、1855、1858、1862、1868 行。
- 動作のない規則: `actions.rs:907` が `missing`(917 行、panic)を割り当てる。cargo の試験 `すべての規則に動作がある`(2120 行)が、動作のない規則を数えて落ちる。したがって、表を作り直してキーを足し忘れると、実行の前に試験で分かる【推論】。
- MD5 の試験: `src/lib.rs:145-167` の `表は今の_parser_mly_から作ってある`。`parser.mly` は注釈だけ変えても MD5 が変わる(記憶 `keleut-ja-audit-261121.md` の落とし穴)。
- AST: `PatKind::Number`、`Text`、`Bool`、`Variant` は既にある。新しい形は要らない。

### 1.3 型検査から実行まで(変更なしで通る道)

- パターン束縛は、節が 1 つの `match` と同じに扱い、網羅性の検査のキューに入れる(`diktor/lib/elab.ml:3784-3787` の注釈、`elab_binding` 3789 行〜)。
- モジュールの中: `elab.ml:6983-6989` と `rustkeleut/crates/keleut-front/src/types/flatten.rs:326-337` が、`lb_name` が変数(`PVar`)でなければ `module 内の let はパターン束縛にできません: module M` にする。`let rec` は `elab.ml:7002` と `flatten.rs:348`。変数かどうかだけで分けるので、リテラルと `#Case` も同じ診断になる【推論。括弧の形では実測】。
- インスタンスの本体: `elab.ml:5356` と `types/decl.rs:541` の `インスタンス本体の let は名前束縛でなければなりません`【括弧の形で実測】。
- 実行時の照合の失敗: `diktor/lib/interp.ml:213-216`(`bind_pat_exn`)、`ir_eval.ml:767`、`1280`、`rustkeleut/crates/keleut-interp/src/interp.rs:2680`、`keleut-wasm/src/meta.rs:122`。文言は `実行時エラー: パターンに値が一致しません: V`、終了 3。

### 1.4 現在の振る舞い【実測】(両実装で出力と終了コードが一致した)

| 入力 | 結果 |
|---|---|
| `let 1 = 1`、`let "s" = "s"`、`let -1 = 0 - 1`、`let #A(x) = #A(3)`、`let #A = #A` | `F:1:5: 構文エラー: 付近のトークンを確認してください`、終了 2 |
| `let true = true`、`let true = 1` | `F:1:5: 構文エラー: 予約語 true はここには書けません(予約語は識別子に使えません)`、終了 2 |
| `let Some(x) = Some(3)`(トップレベル) | `⚠ match が非網羅的です。たとえば None が漏れています` の後に実行、終了 0 |
| `let Some(x) = n`(`n` は `None`) | 警告の後、`実行時エラー: パターンに値が一致しません: None`、終了 3 |
| ブロックの中の `let Some(x) = n` | 同じ(警告は 1 回、失敗した呼び出しで終了 3) |
| `let (1) = 2` | `⚠ … たとえば 0 が漏れています`、`実行時エラー: パターンに値が一致しません: 2`、終了 3 |
| `let ("s") = "t"` | `⚠ … たとえば "" が漏れています`、`… 一致しません: "t"`、終了 3 |
| `let (-1) = 0 - 1`、`let (- 1) = 0 - 1` | 警告(例は `0`)つきで受理 |
| `let (true) = true` | `⚠ … たとえば false が漏れています` つきで受理 |
| `let (true) = 1` | `! F:1:6: 型エラー: Boolean は Integral のインスタンスではありません`、終了 1 |
| `let (#A) = #A`、`let (#A(y)) = #A(4)`、`let g(v) = { let (#Ok(x)) = v; x }` | 警告なしで受理(行が閉じる) |
| `let (#A(x)) = v`(`v: #A(Int32) \| #B`) | `⚠ … たとえば #B(_) が漏れています`、`#B` で `… 一致しません: #B`、終了 3 |
| `let (99999999999) = 1` | `! F:1:6: 型エラー: 数値リテラルのパターン 99999999999 は Int32 の範囲を超えるので、どの値にも一致しません`、終了 1 |
| `let (1.5) = 1.5`、`let (1): Int64 = 1` | 警告(例は `0.0` と `0`)つきで受理 |
| `--strict-exhaustive` と `let (1) = 2` | 警告を出して終了 1(実行しない) |
| `module M { let (1) = 1 }`、`module M { pub let Some(x) = n }` | `! F:L:3: 型エラー: module 内の let はパターン束縛にできません: module M`、終了 1 |
| `let rec (1) = 1`、`let rec Some(x) = Some(3)`、`let rec (#A(f)) = … and g(x) = x` | `! F:1:1: 型エラー: let rec の右辺は関数でなければなりません`、終了 1 |
| `pub let (1) = 1` | `! F:1:9: 型エラー: pub な宣言には完全な型注釈が必要です(返り値の型注釈がありません)`、終了 1 |
| `pub let (1): Int32 = 1`、`pub let (#A(x)): #A(Int32) = #A(1)` | 受理(前者は警告つき) |
| `type instance Show[Int32] { let (1) = 1 }` | `! F:1:1: 型エラー: インスタンス本体の let は名前束縛でなければなりません`、終了 1 |
| 関数の引数 `let f(1) = 10`、`let g(#A(x)) = x`、`let h("s", true, -1) = 0` | 警告つきで受理。`f(2)` は `… 一致しません: 2`、終了 3 |
| `with 5 = app()`、`with #Ok(v) = app2()` | 受理(前者は警告つき) |
| 対話: `let (1) = 2` | 警告と実行時エラーを出し、セッションは続く |
| 対話: `let (#A(q)) = #A(3)` | `q : Int32 = 3` |
| 対話: `let (1) = 1`、`let (#A) = #A` | 警告だけ(束縛する名前がないので、値の行は出ない) |
| 対話: `let 1 = 1`、`let #A(w) = #A(1)` | `<stdin>:N:5: 構文エラー: 付近のトークンを確認してください`、セッションは続く |
| 対話: `let true = true` | `<stdin>:N:5: 構文エラー: 予約語 true はここには書けません(…)` |
| `let` の直後で改行し、次の行に `1 = 1` | `F:9:4: 構文エラー: この位置の後ろ、10:1 のトークンが文法に合いません`(`let` は文を終えないので、改行は区切りにならない) |

## 2 変更の設計案

### 2.1 Diktor の `parser.mly` の差分の案

`bind_pat`(1315〜1322 行)を次にする。意味動作は `pat` の同じ規則(1303〜1306、1310、1311 行)の写しである。

```
(* let 束縛のパターン。小文字で始まる呼び出しの形は受理しない(§3.16) *)
bind_pat:
  | LOWLINE                            { mk $sloc PWildcard }
  | NUMBER                             { mk $sloc (PNumber $1) }
  | HYPHEN NUMBER                      { mk $sloc (PNumber { $2 with n_text = "-" ^ $2.n_text }) }
  | TEXT                               { mk $sloc (PText $1) }
  | BOOL                               { mk $sloc (PBool $1) }
  | lower_id                           { mk $sloc (PVar $1) }
  | upper_path                         { mk $sloc (PCtor (LongId $1, [])) }
  | upper_path LPAREN pat_args RPAREN  { mk $sloc (PCtor (LongId $1, $3)) }
  | HASH_IDENT                         { mk $sloc (PVariant ($1, mk $sloc (PRecord ([], None)))) }
  | HASH_IDENT LPAREN pat_args RPAREN  { mk $sloc (PVariant ($1, variant_pat_payload $sloc $3)) }
  | record_pat                         { $1 }
  | paren_pat                          { $1 }
```

- 衝突: 261211-1 の反証の担当 2 人が、この 6 規則を写しに足して `menhir --explain --strict --table` に掛け、終了 0、`parser.conflicts` が空であることを確かめた【引用】。筆者は確かめていない。計画は最初にこれを測り直す(7 節)。
- 曖昧さの検討【推論】:
  - `let -1 = e`: `let` は必ず宣言を始めるので、`-` を二項演算子と読む道はない。`let - 1 = e`(空白あり)も `HYPHEN NUMBER` で受理する。節のパターンと括弧の形 `let (- 1) = e` が今も同じである【実測】。
  - `let #A(x) = e`: `HASH_IDENT` の次の `(` は shift しかない。`bind_pat` の後ろに来るのは `:` か `=` だけである。
  - `let f(x) = e`: 800 行の関数の形のまま。小文字で始まる呼び出しの形は足さないので、§3.16 の reduce/reduce は起きない。
  - `let 1: Int32 = 1`、`let #B(y): #B(Int32) = #B(2)`: `annot_opt` はそのまま付く(括弧の形で実測)。
  - `let rec 1 = …`、`and #A = …`: 構文は受理され、型検査が `let rec の右辺は関数でなければなりません` にする(括弧の形で実測)。
  - 文の区切り: `let` は文を終えられるトークンではない(`lexer.ml` の `can_end_statement`、注釈は 809 行)。`let` の直後の改行は今も区切りにならないので、変更の後は `let` と `1 = 1` を 2 行に分けた形も受理する。字句解析に `let` の次のトークンで変わる状態はない。
- 注釈の直し(同じファイル): §3.16 の 782〜784 行(「…レコード、タプルだけを受理する」)、§3.22 の 1270〜1273 行、1315 行の 1 行の注釈。`bind_pat` と `pat` の違いは「小文字で始まる呼び出しの形」だけになった、と書く。

### 2.2 keleut-front

手順(`tools/gen_tables.ml` の冒頭 3〜10 行。`rustkeleut/crates/keleut-front` で実行する):

1. `menhir --cmly --table --explain --strict ../../../diktor/lib/parser.mly --base DIR/parser`
2. `cp tools/gen_tables.ml DIR/`、`ocamlfind ocamlopt -package menhirSdk -linkpkg DIR/gen_tables.ml -o DIR/gen`
3. `DIR/gen DIR/parser.cmly ../../../diktor/lib/parser.mly > src/tables.rs`
4. `cargo fmt`

冒頭の手順は `DIR` を `/tmp/kf` と書くが、`/tmp` は tmpfs なので、ホームの下の作業ディレクトリを使うのがよい。

- `parser.mly` の注釈の直し(2.1 節)も文法の変更と同時に済ませてから、表を 1 回だけ作り直す。注釈だけの変更でも MD5 が変わるからである。
- `src/actions.rs` は、既存の腕にキーを足すだけでよい。

```
"pat: NUMBER" | "bind_pat: NUMBER" => …
"pat: HYPHEN NUMBER" | "bind_pat: HYPHEN NUMBER" => …
"pat: TEXT" | "bind_pat: TEXT" => …
"pat: BOOL" | "bind_pat: BOOL" => …
"pat: HASH_IDENT" | "bind_pat: HASH_IDENT" => …
"pat: HASH_IDENT LPAREN pat_args RPAREN" | "bind_pat: HASH_IDENT LPAREN pat_args RPAREN" => …
```

  `a.t(1)`、`a.t(2)`、`a.t(3)` の添字は右辺の位置で、`pat` の規則と同じ並びなので、本体は変えない。
- AST、型検査、KIR の書き出しは変えない。

### 2.3 診断の文言と位置

新しい診断はない。新しく受理される形が通るのは、次の既存の診断である。位置は括弧の形より 1 桁左(パターンの先頭、たとえば 1:5)になる【推論】。

- 網羅漏れ: `⚠ match が非網羅的です。たとえば V が漏れています`(位置なし)。`--strict-exhaustive` で終了 1。
- 実行時: `実行時エラー: パターンに値が一致しません: V`、終了 3。
- 型: `Boolean は Integral のインスタンスではありません`、`数値リテラルのパターン N は Int32 の範囲を超えるので、どの値にも一致しません` など。
- 位置による制限: `module 内の let はパターン束縛にできません: module M`、`インスタンス本体の let は名前束縛でなければなりません`、`let rec の右辺は関数でなければなりません`、`pub な宣言には完全な型注釈が必要です(…)`。

### 2.4 両実装で同じにする方法

keleut-front の表は同じ `parser.mly` から作るので、受理する言語とエラーを検出するトークンは構成上一致する。意味動作は `pat` の腕を共有するので、木も一致する。確かめる手段は、新しい cram(3.2 節)を `kconform` の `dk`、`kf`、`kr-ki` などの組で走らせることと、`KELEUT_FRONT_DIKTOR` を付けた `cargo test -p keleut-front`(コーパスの各プログラムでトークン、AST、型検査の出力、KIR を比べる)である。

### 2.5 `true`/`false` と予約語の誤用の判定

`driver.ml:359-362` の注釈と 418、420 行の `literal`、`parser.rs:321-324` は、`let true = 1` のために置いた例外である。予約語を `(` の後ろに置けるときは汎用のメッセージにする規則(operand の判定)から、`BOOL` を外している。

- `BOOL` を `bind_pat` に足すと、`let true = 1` は構文としては受理され、型エラー `! F:L:5: 型エラー: Boolean は Integral のインスタンスではありません`(終了 1)になる【推論。`let (true) = 1` の 1:6 からの類推】。
- `let true(x: Int32): Int32 = x` と `let rec true(x: Int32): Int32 = x` は、今は `true` の位置(1:5、1:9)で予約語のメッセージになる【実測】。変更の後は `true` が読まれ、次の `(` で汎用の構文エラーになる【推論】。この 2 つを固定する試験はない。
- 今 `予約語 true はここには書けません` になるほかの位置【実測】: `r.true`(2:11)、`let f[true](…)`(1:7)、`let {a, true} = p`(2:9)、`{r with true = 2}`(2:17)、型のラベル `{true: Int32}`(1:11)、`extern "prim" let true(…)`(1:19)。どれも、その位置に `(` を置けない位置なので、operand の判定だけで同じ結果になり、`literal` の例外は要らない【推論】。
- 「識別子は置けて、`(` の後ろなら `true` を置けるが、`true` そのものは置けない」位置は、変更の前は `let` の直後(`bind_pat`)だけだった【推論】。変更の後、`literal` の分岐は結果を変えない分岐になる見込みである。ただしオートマトンで全状態を調べたわけではない。

## 3 変わる既存の試験と期待出力

### 3.1 期待出力が変わるもの(1 ブロック)

- `diktor/test/reserved_word.t:24-27`(`bool.kel`、`printf 'let x = true\nlet true = 1\n'`)。今の期待は `bool.kel:2:5: 構文エラー: 予約語 true はここには書けません(予約語は識別子に使えません)`、`[2]`。`BOOL` を足すと `! bool.kel:2:5: 型エラー: Boolean は Integral のインスタンスではありません`、`[1]` に変わる【推論】。推奨は、このブロックの入力を `true` が識別子の位置にある別の形(`let r = {a = 1}\nlet z = r.true`、今の出力は `2:11` の予約語のメッセージ【実測】)に差し替え、`true` と `false` が予約語として診断されることの試験を残すことである。
- `printf` で作るファイルなので、コーパスに写しはない。`kconform --suite all` は `diktor/test/*.t` を期待出力と比べるので、`.t` を直せば全部の組が従う。

### 3.2 変わらないことを確かめたもの【実測、grep】

- `let` の直後にリテラル、`#Label`、`true`、`false` を書いた行は、`diktor/test/*.t`、`rustkeleut/conformance/`(コーパスを除く)、`rustkeleut/crates/` の `.t`、`.kel`、`.rs` のうち、上の 1 行だけである(`.kirt` の `(let 0` などは KIR のテキストで無関係)。
- `rustkeleut/conformance/corpus/` に、`let`(`let rec` を含む)の直後がリテラル、`#Label`、`true`、`false` のファイルは 0 本。
- 括弧の形を使う既存の試験(`diktor/test/verify_fixes.t:188-197` の `let (5): …`、`typecheck_m5.t:120-130` の `let Cons(head, tail) = xs`)は影響を受けない。
- `diktor/test/nonfeatures.t` に、この禁止を固定する行はない。

### 3.3 足す試験の案

新しい cram(たとえば `diktor/test/let_literal_pattern.t`)に、1.4 節の表のうち次を、括弧なしの形で入れる。

- 受理と警告: `let 1 = 1`、`let "s" = "s"`、`let -1 = 0 - 1`、`let true = true`、`let #A = #A`、`let #A(x) = #A(3)`(警告なし)、型注釈つき。
- 失敗: `let 1 = 2`(終了 3)、`--strict-exhaustive`(終了 1)、`let true = 1`(型エラー)、範囲外のリテラル。
- 位置: ブロックの中、`module` の中(型エラー)、`let rec`(型エラー)、`pub let 1: Int32 = 1`、対話的な実行。
- 残る制限: `let f(x) = e` は関数束縛のまま、`let print(m) = e` も関数束縛。
- `--dump-ast` で括弧の形と同じ木になること。

ヒアドキュメントで書いた `.kel` はコーパスに入るので、`kconform extract-corpus` で `conformance/corpus/` を作り直す。実装の変更と期待出力の更新は別のコミットにし、Diktor を先にする。

## 4 仕様と文書の直す箇所

### 4.1 `doc/LangSpec.md`

- 946〜947 行(§11.1)。今の文:

  > `let` のパターンの最も外側に書けるのは、変数、`_`、名目的なコンストラクタ、レコード、タプルである。
  > リテラルや `#Case` を最も外側に書くことはできない。

  案: 2 文を削り、次の 1 文に替える。

  > `let` のパターンには、上の表のどの形も書ける。

  §11.1 の表に小文字の呼び出しの形(操作節の形、§13)はないので、この文で足りる。`let f(x) = e` が関数束縛であることは §6 が書いている。946 行の後ろの 2 文(型注釈、選択パターン)はそのまま残す。
- 976〜977 行(§11.2)は、`let` の一致しない可能性のあるパターンの警告と実行時エラーを既に書いている。直さない。
- 付録 A.6 の 2362〜2365 行。案:

  ```text
  bind_pat     ::= "_" | "-"? number | text | "true" | "false"
                 | lower_ident
                 | upper_path ( "(" list0(pat_arg) ")" )?
                 | hash_label ( "(" list0(pat_arg) ")" )?
                 | record_pat
                 | paren_pat
  ```

- 付録 A.6 の 2375 行。今の文: 「`bind_pat` は `let` の束縛にだけ使い、リテラル、構造的ヴァリアント、小文字で始まる名前の呼び出しの形を持たない。」案: 「`bind_pat` は `let` の束縛にだけ使い、小文字で始まる名前の呼び出しの形を持たない。その形は関数束縛である（付録 A.4）。」
- 付録 A.4 の 2266 行(`bind_pat ( ":" ty )? "=" exp`)は変えない。

### 4.2 ほかの文書

- `doc/sample.kel`: この制限を述べる記述はない(305 行の「let はパターンで分解できる。」だけ)。直さなくてよい。例を足すなら `diktor/test/sample/README.md` の手順で写しを同期する。足さないことを推奨する。
- `doc/IRSpec.md`: 変更なし。`letpat` は既にどのパターンも持てる。版も 1.0 のままである。
- `AGENTS.md`: この制限への言及はない。変更なし。
- Diktor の注釈: `parser.mly` の §3.16(782〜784 行)、§3.22(1270〜1273 行)、1315 行。`BOOL` を足し例外を除くなら、`driver.ml` の §16.3a の 359〜362 行(「`true` と `false` はこの判定の対象にしない。…」)と、`lexer.ml:1123-1124` の周り(必要なら)。注釈の規範は記憶の `diktor-comment-style.md`(である調、番号や経緯を書かない)。注釈だけのコミットは `python3 tools/litcheck.py` で確かめる(`lib/parser.mly` も対象)。文法の規則を変えるコミットはコードのトークンが変わるので、注釈だけのコミットと分ける。
- keleut-front の rustdoc: `parser.rs:321` の周りの説明(例外を除くとき)。

## 5 覆す過去の決定とその所在

覆す決定は見つからなかった。

- 946〜947 行の 2 文は、最初の LangSpec(親 eadf7ed、2026-09-21「現在の Keleut の日本語言語仕様を追加」)から同じ趣旨であり(`git log -S`)、cee82ae(2026-09-24)は文章の書き直しである。実装の記述として入ったもので、D 番号の決定は付いていない。
- `bind_pat` を分けた決定は `diktor/doc/log/260829-1-plan.md:614-617` にある。理由は `let f(x) = e` と小文字のコンストラクタの形の reduce/reduce だけで、リテラルと `#Case` には触れない。この決定は残す。
- 付録 A.6 の注記は 8bc1309(2026-10-10、計画 261010-1)が文法を付録に写したときのもので、`doc/log/261010-1-plan.md:4769-4782` は当時の文法の写しである。
- `doc/log/261010-1-plan.md` の D247 と P62(`with f(a)` の扱い、912〜920 行)は `with` の側を `bind_pat` に狭める案を退けた。本件とは逆向きで、衝突しない。
- grep した語: `bind_pat`、`最も外側に書`、`let の最も外側`、`let のパターンの最も外側`(`doc/log/*.md` と `diktor/doc/log/*.md`)。当たったのは上のものと 261211-1 だけである。

仕様として保証していた振る舞いのうち変わるのは、`let true = 1` の診断の種類(構文エラーから型エラー)だけである。`reserved_word.t` と `driver.ml` §16.3a の注釈が、これを意図した振る舞いとして固定している。決定番号はないが、計画に明記して直す。

## 6 計画が決めるべき未決の点と推奨

1. **`BOOL` を足すか。** 推奨: 足す。261211-1 は「リテラル」と書き、`true` と `false` はリテラルである。外すと「`let` の最も外側に `true` と `false` だけは書けない」という規則が 1 つ残り、案の目的に反する。代償は `reserved_word.t:24-27` の 1 ブロックである。
2. **予約語の誤用の判定の `literal` の例外をどうするか。** 推奨: 両実装から同時に除く(`driver.ml:418` と `420` の `literal` と注釈 359〜362 行、`parser.rs:321-324`)。除く前に、除いても `diktor/test/reserved_word.t` と 2.5 節の 6 つの位置の出力が変わらないことを測る。変わる位置が見つかったら残し、注釈の例だけを替える。
3. **`reserved_word.t` の `bool.kel` の扱い。** 推奨: 入力を `r.true` の形に差し替えて予約語の診断を残し、`let true = 1` の型エラーは新しい cram に置く。
4. **試験の置き場所。** 推奨: Diktor に新しい `.t` を 1 本(3.3 節)。RustKeleut の側は、コーパスの作り直しと `kconform` の組で足りる。`conformance/` に専用の試験は要らない。
5. **LangSpec 946〜947 行の後の文面。** 推奨: 4.1 節の 1 文。2 文を削るだけにする案もあるが、`let` のパターンが表の全部を使えることを 1 文で言うほうが、付録 A.6 を読まない読者に伝わる。
6. **`sample.kel` に例を足すか。** 推奨: 足さない(同期の作業が増え、利点が小さい)。
7. **`let` の直後の改行。** 変更の後は `let` と `1 = 1` を 2 行に分けた形も受理する。今の `let` と `x = 1` を 2 行に分けた形と同じ扱いなので、決めることはないが、計画に 1 行書いておく。
8. **コミットの分け方。** 推奨: Diktor で (a) 文法の 6 規則、(b) `parser.mly` と `driver.ml` の注釈、(c) 試験と期待出力。親で (d) サブモジュールの更新と `tables.rs` の作り直しと `actions.rs`、(e) コーパス、(f) LangSpec。表の作り直しは (a) と (b) の両方が入った後に 1 回だけ行う。

## 7 リスクと最初に測るべきこと

最初に測ること(親が行う):

1. `parser.mly` の写しに 2.1 節の差分を当て、`menhir --explain --strict --table` が終了 0 で、`parser.conflicts` が空であること(【引用】の測り直し)。
2. 作り直した `tables.rs` の差分が、規則 6 個と状態の増加に見合うこと。`cargo test -p keleut-front` の `すべての規則に動作がある` と `表は今の_parser_mly_から作ってある` が通ること。
3. `let true = 1` の変更後の診断(文言、位置 2:5、終了 1)が両実装で一致すること。
4. `literal` の例外を除いた版で、`reserved_word.t` の全ブロックと 2.5 節の 6 つの位置が変わらないこと。
5. `dune runtest` で、構文エラーの位置やメッセージが変わる試験がほかにないこと(grep では 1 ブロックだけだが、状態が変わるので全体で確かめる)。

リスク:

- **構文エラーの出方の変化。** `let` の直後で受理するトークンが 5 種類増える(`NUMBER`、`HYPHEN`、`TEXT`、`BOOL`、`HASH_IDENT`)。これらで始まる誤った入力は、エラーの位置が 1 トークン以上後ろへ動く。`let true(x) = …` は予約語のメッセージから汎用のメッセージに変わる。固定する試験はないが、利用者に見える変化である。
- **使い道の小さい形の受理。** `let 1 = e` は警告つきで受理され、値を束縛しない。`let 1 = 2` は実行時エラーになる。括弧の形で今も書けるので、新しい危険ではない。
- **表の作り直しの手順。** menhir と `ocamlfind` が要る。`cargo fmt` を忘れると `cargo fmt --check` が落ちる。`parser.mly` の注釈を表の作り直しの後に直すと、MD5 の試験が落ちる。
- **`literal` の例外を除く判断の根拠が推論であること。** 2.5 節の「ほかにその位置はない」はオートマトンを調べた結果ではない。測って 1 つでも変われば残す。
- **対話的な実行。** 入力の終わりの判定は、構文解析が失敗したときの直前のトークンで決まる(`driver.ml:1250-1262`)。`let 1` や `let #A(` で入力が切れたときに続きの行を待つかどうかは、`let x` や `let (` で切れたときと同じ規則に従うはずだが、測っていない。新しい cram に 1 例入れる。
- **重い試験。** 受け入れは `kconform --suite all` を `--jobs 6` で組を分けて走らせる(AGENTS.md)。

## 8 実測した入力の一覧

置き場所: `doc/log/261211-2-spike/probe/letpat/`。どれも `diktor FILE` と `keleut run FILE`(印のあるものは `diktor --type-check` と `keleut check`、または `--repl`)で 1 つずつ走らせ、両実装の出力と終了コードが一致した。

| ファイル | 内容 |
|---|---|
| `a1`〜`a6` | 括弧なしの `let 1`、`let "s"`、`let -1`、`let #A(x)`、`let #A`、`let true`(構文エラー) |
| `a7`〜`a9`、`b1`、`b6` | 括弧の形と `let Some(x)`(`println` を使ったので型エラーで止まる。警告だけを見た) |
| `b2`〜`b4` | 式の型注釈 `(None: T)` を書いた誤った入力(構文エラー。結果は使っていない) |
| `b5`、`c10`、`e5` | `let rec` のパターン束縛 |
| `c1`〜`c3` | `let Some(x)` のトップレベルとブロック、照合の失敗 |
| `c4`、`h2` | モジュールの中のパターン束縛 |
| `c5`〜`c9` | `let (1) = 2`、`#A`/`#B` の失敗、`("s")`、`(-1)`、`(true)`、`(#A)`、行が閉じる形 |
| `c11`、`h1`、`h4` | `pub let` のパターン束縛(注釈なしとあり) |
| `d1` | `--dump-ast` と `keleut dump ast`(括弧の跡が木に残らない) |
| `e1`、`e2`、`e6`、`e7`(型検査) | `(true) = 1`、型注釈つき、範囲外、`Float64` と `Int64` |
| `e3` | 関数の引数のリテラルと `#A(x)`、`with 5 = app()`、`with #Ok(v) = app2()`(最初の版は `with` の右辺が呼び出しでなく構文エラー。`sed` で `()` を足した後の版が現在のファイル) |
| `e4` | インスタンスの本体のパターン束縛 |
| `e8` | `let` の直後の改行(ファイルの前半は無関係) |
| `e10` | `let 1x = 1`(構文エラー 2:5) |
| `g1`〜`g12` | `true` を識別子の位置に書いた 12 の形(`r.true`、`[true]`、`{a, true}`、`{r with true = 2}`、`let rec true(…)`、`let true(…)`、`{true = 1}`、操作名、型のラベル、`extern`、`case true(a)`、`module true`) |
| `h3` | `let (- 1) = 0 - 1` |
| `h5` | ブロックの中の 4 つの括弧の形 |
| `r1.txt`、`r2.txt`(`--repl`) | 対話的な実行での括弧の形、`let Some(z)`、括弧なしの 3 つの形 |

測っていないこと: menhir の衝突、変更後の版の振る舞いのすべて(変更後のバイナリがない)、`kw` などほかのバックエンドでの括弧の形(`keleut run` の既定の組だけを走らせた)。
