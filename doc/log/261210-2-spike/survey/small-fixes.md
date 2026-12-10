# small-fixes: レビュー 5.1、5.2 と文書の関連箇所の調査

- 調査日: 2026-12-10。親 HEAD は 4273385、diktor HEAD は 2d49d84(`git -C diktor rev-parse HEAD`)。
- 行番号はこの 2 つの版のもの。コードとリポジトリの中のファイルは変えていない。
- 試した入力と道具は `doc/log/261210-2-spike/probe/small-fixes/` にある(`lex.ml`、`kw.py`、`a1.kel`〜`a6.kel`、`imp/`、`kwt.ml`)。
- 走らせたもの: ビルド済みの `keleut` と `diktor`(数行の入力、timeout 20)、`ocaml` のトップレベル(字句解析だけ)、`ocamlc -c`(2 行のファイル)、`opam switch list`。
  禁止に触れうる点が 1 つある。`opam list` を 1 回、読むだけの用途で走らせた(menhir と sedlex の版を見るため)。書き込みはしていない。

---

## 1. レビュー 5.2: OCaml 5.3 の予約語 `effect`

### (a) 現状

**版の条件の引用**

- `diktor/diktor.opam:14`: `"ocaml" {>= "5.2"}`(上限なし)。
- `diktor/dune-project:1-4`: `(lang dune 3.0)`、`(name diktor)`、`(using menhir 2.1)`、`(cram enable)`。OCaml の版の条件は書いていない。
- `diktor/README.md:94`: 「1. opam をインストールし、OCaml >= 5.2 のスイッチを作成します。」
- `AGENTS.md:20`: 「Use an opam switch with OCaml >= 5.2. Run these commands inside `diktor/`:」
- 親リポジトリの直下に README はない(`ls` の結果は `AGENTS.md diktor doc reference rustkeleut`)。

**識別子としての `effect` の全数**

OCaml 5.2.1 のコンパイラの字句解析器(compiler-libs の `Lexer.token`)で `diktor/lib/*.ml`(22 個)、`diktor/bin/main.ml`、menhir が生成した `diktor/_build/default/lib/parser.ml`(13,318 行)、`_build/default/lib/prelude_embed.ml`、`rustkeleut/crates/keleut-front/tools/gen_tables.ml` を字句に分け、`LIDENT "effect"` と `LABEL`/`OPTLABEL` の `effect` を数えた(`tmp-small-fixes/lex.ml`)。
コメントと文字列は字句解析器が除くので、分類は確実である。

| 場所 | 種別 | 内容 |
| --- | --- | --- |
| `diktor/lib/ir_write.ml:716` | let 束縛の変数(パターン変数) | `let effect =` |
| `diktor/lib/ir_write.ml:786` | 式の中の変数の参照 | `I.Handle { I.h_tail = env.tail; h_effect = effect; ... }` |

この 2 個だけである。ラベル、レコードのフィールド名としての `effect` はない(フィールドは `h_effect`、`diktor/lib/ir.ml:182`)。

確かめた範囲と根拠:

- `_build/default/lib/` の `ir_write.ml`、`syntax.ml`、`elab.ml`、`parser.mly` は `lib/` の同名のファイルと `cmp` で一致した。生成物は今の源に対応する。
- `lib/parser.mly` は OCaml の字句解析器では 1302 行で止まる(menhir の構文のため)。そこで生成された `parser.ml` を調べ、0 個だった。
  `parser.mly` のトークンは大文字の `EFFECT`(`lib/parser.mly:539`)で、コンストラクタになり衝突しない。`effect` という名前の非終端記号はない(`grep -n effect lib/parser.mly` はコメントの 5 行だけ: 826、831、833、1380、1384)。
- 自作の `kw.py`(コメントと文字列を除く近似)は `lib/ir_text.ml:285` も拾ったが、これは文字列 `node "effect"` で、誤検出である。
- `effect'`(`lib/syntax.ml:1194` の `type effect' = {`、`:1224` の `DEffect of effect'`、`lib/elab.ml:4839` の `T.effect'`)は、OCaml の字句規則では `'` を含む 1 つの識別子なので、予約語 `effect` とは別の字句になる【推論。5.3 のコンパイラでは確かめていない。レビューの `OCAMLPARAM='_,keywords=5.2'` でのビルドは予約語を無効にするので、この点の証拠にならない】。
- `lib/lexer.ml:263` の `"effect" -> EFFECT`、`:1060`、`lib/dump.ml:364`、`lib/decls.ml:739-748`、`lib/driver.ml:1412` などは文字列。残りの `grep -w effect` の当たりはコメント。
- `diktor/tools/` は Python と awk(`litcheck.py`、`litwrap.py`、`weave.awk`)、`diktor/test/` の非 `.t` は `dune`、`via_ir_run.py`、`via-ir-exclude.txt`、`sample/` で、OCaml の源はない。`.mli` と `.mll` は diktor に無い(`find` で 0 個)。字句解析は sedlex の ppx(`lib/dune` の `(preprocess (pps sedlex.ppx))`)。
- diktor の `_build` の外の `.ml`・`.mly` は 28 個(`find`)。`lib/` の 22 個と `lib/parser.mly`、`bin/main.ml` のほかは、`doc/log/260829-1-spike/menhir/` の `lex.ml`、`main.ml`、`kel.mly` と `doc/log/260829-1-spike/effect/main.ml` の 4 個である。dune ファイルは `bin/dune`、`lib/dune`、`test/dune` だけなので、この 4 個はビルドの対象でない。3 個の `.ml` も `lex.ml` で調べて 0 個、`kel.mly` の `grep -w effect` も 0 行だった。
- 親の `doc/log/*-spike/` の下に過去の `.ml` の写しが多数あるが、ビルドの対象でないので数えていない。

**この機械で 5.3 を確かめる手段**

- `opam switch list` はスイッチ `5.2.1`(`ocaml-base-compiler.5.2.1`)の 1 つだけ。5.3 以降のスイッチは無い。
- 入っている版: dune 3.21.1、menhir 20260209、sedlex 3.7(`opam list`)。
- 5.2.1 での互換指定の受け方を測った(`kwt.ml` は `let effect = 1` の 2 行):
  - `ocamlc -keywords 5.2 -c kwt.ml` → `ocamlc: unknown option '-keywords'.`、終了 2。
  - `OCAMLPARAM='_,keywords=5.2' ocamlc -c kwt.ml` → 警告 46(`discarding value of variable "keywords" in OCAMLPARAM`)を出して終了 0。
  - つまり dune の `flags` に `-keywords 5.2` を書くと 5.2 のビルドが壊れる。環境変数なら 5.2 でも通るが警告が出る。

### (b) 直し方の案

- **案 A(推奨): 変数を改名する。** `lib/ir_write.ml:716` と `:786` の 2 か所だけ。
  名前の候補は `eff`(同じファイルの `:568` が別の関数で `let eff, o = ...` と使っている。`handle_site` の 700〜786 行の中に `eff` は無く、衝突しない)か `eff_sym`。
  `effect_sym` は `:125` の関数で、`:718` がそれを呼ぶので使えない(隠してしまう)。
  変わるファイルは `diktor/lib/ir_write.ml` だけ。`parser.mly` に触れないので MD5(`bc594b4ba81f4449f05e4f75c3fd138a`、`rustkeleut/crates/keleut-front/src/tables.rs:4,9` の `PARSER_MLY_MD5`)は変わらず、`tables.rs` の作り直しは要らない。出力(KIR、診断)は変わらない。
- **案 B: 依存の条件を狭める。** `diktor.opam` を `{>= "5.2" & < "5.3"}` にし、`README.md:94` と `AGENTS.md:20` を合わせる。源は変えない。5.3 以降で使えないままになる。
- **案 C: 互換指定を手順に書く。** `OCAMLPARAM='_,keywords=5.2'` を README に書く。dune の `flags` に `-keywords` を入れる形は 5.2 を壊すので採れない(上の実測)。
- 案 A に加えて、5.3 で確かめていないことを README に正直に書くか、5.3 のスイッチで確かめるかは (e) の問い。

### (c) 直すと変わるもの

- 案 A: `diktor/test/*.t`、`rustkeleut/conformance`、cargo の試験、`known-diffs.toml`、仕様書の変更は無い【推論。局所変数の改名で、出力に現れない】。受け入れは `dune build` と `dune runtest`、親でのサブモジュールの版の更新。
  `python3 tools/litcheck.py` は「コメントだけの変更でコードの字句が HEAD と一致するか」の検査なので(`AGENTS.md:28`)、コードを変えるこのコミットには当てはまらない(字句の差が 2 個出るはず【推論】)。
- 案 B、C: `diktor/diktor.opam:14`、`diktor/README.md:94`、`AGENTS.md:20`。

### (d) 足すべき試験

- 試験としては足せない(版の違いは cram で測れない)。
  代わりに、5.3 のスイッチがあれば `dune build` と `dune runtest` を 1 回通し、結果を実施記録に書く。
- 再発を防ぐなら、`lex.ml` 相当の検査(`LIDENT "effect"` が 0 個)を `tools/` に置く案があるが、小さな問題に対して重い【推論】。範囲に入れない推奨。

### (e) 所有者に問うこと

1. 5.3 以降のスイッチを作って確かめてよいか(`opam switch create` は重く、ネットワークを使う。この調査では作っていない)。作らないなら、案 A を入れても「5.3 で通る」とは書けず、「予約語との衝突を除いた」までになる。
2. 版の条件を `>= 5.2` のままにするか、確かめた範囲に狭めるか。

### (f) 危険と落とし穴

- `effect` の衝突を除いても、5.3 以降で別の理由(警告の追加、標準ライブラリの廃止、sedlex 3.7 や menhir 20260209 の対応)で落ちる可能性は残る【推論。未確認】。`lib/dune` と `bin/dune` は dev で `-warn-error -a+31` なので、新しい警告がエラーになる範囲は狭い。
- レビューは 5.3.0 で `keywords=5.2` を付けて「ビルドできた」と書くが、試験が通ったとは書いていない(`doc/log/261210-1-review.md:281-289`)。
- 改名の 2 か所を片方だけ変えるとコンパイルエラーになる。`:786` は長い 1 行の中にある。
- diktor の中でコミットしてから親で版を記録する(`AGENTS.md:74`)。diktor のコメントの書き方の規範(である調、番号を書かない)はコメントを足す場合に当たる。

---

## 2. レビュー 5.1: sample.kel 834 行と LangSpec §15.1 の食い違い

### (a) 現状

**sample.kel の文(`doc/sample.kel:833-834`、§13「モジュールと可視性」)**

```
833: // newtype の型名とコンストラクタは可視性を共有する。pub なら両方を公開し、pub でなければ両方を隠す。
834: // 型名だけを公開して表現を隠す手段は、まだない（§14）。
```

834 行の `§14` は sample.kel 自身の 14 節「未決定事項」(`doc/sample.kel:853`)を指し、そこに次の TODO がある。

```
865: // TODO: newtype の表現をパッケージ内で隠す手段。pub だけでは、モジュール境界で抽象化できない。
```

同じ節の `doc/sample.kel:839` は `pub newtype BigInt  // 表現はまだ与えない（コンストラクタを持たない型）` で、コンストラクタの無い公開型の例である(これも外から値を作れない型だが、中からも作れない)。

**LangSpec の文(`doc/LangSpec.md:1692-1693`、`1702-1704`、§15.1)**

```
1693: `newtype` の型名とコンストラクタは、同じ可視性を持つ。
1702: 型エイリアスの本体に現れる名前は、エイリアスを宣言したモジュールまたはソースファイルの中で解決する。
1703: 非公開の型を指す公開エイリアスを宣言すると、その型をエイリアスを通して公開できる。
1704: ただし、非公開のコンストラクタまで公開されるわけではない。
```

**LangSpec 冒頭の関係の説明(`doc/LangSpec.md:10-12`)**

```
10: `doc/sample.kel` は、言語の設計を注釈つきのプログラムで示す仕様であり、まだ実装していない設計（並行処理のエフェクトなど）と未決の点も含む。
11: 本書は、現在の処理系が実装している言語を定め、`doc/sample.kel` が決めていない点も決める。
12: 両者が食い違うときは `doc/sample.kel` に従い、本書と処理系を直すか、`doc/sample.kel` を直して食い違いを解消する。
```

12 行の規則をそのまま当てると、いまは sample.kel(手段はない)が勝ち、LangSpec 1703 行と処理系が「直す側」になってしまう。これが食い違いを放置できない理由である。

**同じ主張をしている他の箇所(grep の結果、全部)**

| 場所 | 文 |
| --- | --- |
| `doc/sample.kel:834` | 型名だけを公開して表現を隠す手段は、まだない（§14）。 |
| `doc/sample.kel:865` | TODO: newtype の表現をパッケージ内で隠す手段。pub だけでは、モジュール境界で抽象化できない。 |
| `diktor/test/visibility.t:595-596` | 「newtype の型名とコンストラクタは可視性を共有する(§13)。pub なら両方を公開する。型名だけを公開して表現を隠す方法は、まだない:」(`vispub.kel` と `vispriv.kel` の前書き) |
| `diktor/test/spec_gaps.t:19` | 「newtype の表現を隠す手段(:865)にも、ブロックはない。」(主張ではなく、TODO の行番号の参照) |

- `doc/LangSpec.md`、`doc/IRSpec.md`、`rustkeleut/doc/lir.md`、`diktor/README.md`、`AGENTS.md`、`diktor/lib/`、`rustkeleut/crates/keleut-front/src`、`rustkeleut/conformance/README.md` に、同じ主張(`表現を隠`、`型名だけ`、`パッケージ内`、`モジュール境界`、`抽象化でき`)は無い。
- 逆の側(公開エイリアスで見せる)を書いているのは `doc/LangSpec.md:1703-1704` と `diktor/test/visibility.t:151-152`(「pub でない型を指す pub のエイリアスは、module の作者がその型を外へ見せると決めたものとして扱う」)。
  つまり `visibility.t` は、同じファイルの 151 行と 596 行で食い違っている。
- 過去のレビュー `doc/log/261009-2-review.md:132` も同じ工夫を指摘している(「非公開の名目的な型を公開エイリアスで露出させ、コンストラクタは非公開のままにできる」)。

**処理系の実際の振る舞い(実測、diktor と `keleut run` の両方で同じ出力)**

| 入力 | 内容 | 結果 |
| --- | --- | --- |
| `a1.kel` | module の中の `newtype Priv = P(Int32)`、`pub type Pub = Priv`、`pub let make`、`pub let get`。外で `M.Pub` を注釈に使い `M.get(M.make())` | `42`、終了 0 |
| `a2.kel` | 外で `P(0)` | `型エラー: コンストラクタ P は module M の外からは参照できません(newtype M.Priv に pub を付けてください)`、1 |
| `a3.kel` | 外で `case P(n)` のパターン | 同じ診断、1 |
| `a4.kel` | 外で `M.Priv` を注釈に書く | `型エラー: 型 M.Priv は module M の外からは参照できません(pub を付けてください)`、1 |
| `a5.kel` | `pub newtype Abs`(コンストラクタなし)を外で注釈に使う | 終了 0 |
| `a6.kel` | 外で `show(M.make())` | `型エラー: M.Priv は Show のインスタンスではありません`、1 |
| `imp/main.kel` | ファイルをまたぐ形: `lib/c.kel` の `newtype Priv`(pub なし)と `pub type Counter = Priv`、`pub let make/get` を import | `42`、0 |
| `imp/main2.kel` | import した側で `P(0)` | `型エラー: 未知のコンストラクタ: P`、1 |

観察:

- エイリアスは透明で、診断と `--type-check` の表示には非公開の名前 `M.Priv` が出る(`a6.kel`、`diktor/test/visibility.t:160-161` の `f : (M.Priv) => Int32`)。名前まで隠れるわけではない。
- module の境界でもファイルの境界でも、コンストラクタは隠れる。

**既存の試験**

- `diktor/test/visibility.t:151-161` の `vis10.kel` が、公開エイリアスで非公開の型を注釈に使えることを `--type-check` で固定している。コーパスでは `rustkeleut/conformance/corpus/visibility/0012-vis10.kel`。
- 足りないもの: (i) エイリアスを通した値を作って使い、実行する例、(ii) 外でコンストラクタを式とパターンに書くと拒否される例をエイリアスと組にしたもの、(iii) ファイルをまたぐ形。`vispriv.kel`(`visibility.t:609-612`)は型名の拒否だけを見ている。

### (b) 直し方の案

sample.kel はコメントだけを、行数 881 と各行の位置を変えずに書き換える。

- **文案 1(834 行だけを変える)**

  ```
  834: // 型名だけを公開する構文は、まだない（§14）。非公開の newtype を指す pub のエイリアスなら、コンストラクタを隠したまま型を公開できる。
  ```

  865 行の TODO はそのまま残す。「pub だけでは」は newtype の `pub` を指すと読めるので、矛盾はしないが弱い。

- **文案 2(834 行と 865 行を変える。推奨)**

  ```
  834: // 型名だけを公開する構文は、まだない（§14）。非公開の newtype を指す pub のエイリアスなら、コンストラクタを隠したまま型を公開できる。
  865: // TODO: newtype の表現を隠す専用の構文。いまは非公開の newtype を pub のエイリアスで公開するしかなく、表示には元の型名が出る。
  ```

  TODO を「手段がない」から「専用の構文がない、いまの回り道の欠点」に狭める。件数は 12 件のまま(`diktor/test/spec_gaps.t:12` の「TODO が 12 件ある」は変えずに済む)。

- どちらも行の数と位置を保つので、`diktor/lib` と `diktor/test` にある `sample.kel:NNN` の参照(例: `lib/elab.ml:636` の `:825-831`、`lib/decls.ml:298` の `:848`、`lib/syntax.ml:846` の `:879-881`、`lib/builtin.ml:152` の `:868-873`、`test/spec_gaps.t:13-19` の `:856`〜`:881`)はずれない。834 行と 865 行そのものを指す参照は `spec_gaps.t:19` の `(:865)` だけで、内容(「newtype の表現を隠す手段」)は文案 2 でも通じる。
- `diktor/test/visibility.t:595-596` の前書きも合わせて直す。案: 「newtype の型名とコンストラクタは可視性を共有する(§13)。pub なら両方を公開し、pub でなければ両方を隠す:」(「まだない」の文を除く)。`.t` の説明の行なので期待出力は変わらない。
- LangSpec の側は 1703〜1704 行で足りている。足すなら 1704 行の後に「エイリアスは展開されるので、診断と型の表示には元の型の名前が現れる」の 1 文【案。実測 `a6.kel` に基づく】。

**sample.kel を変えるときの手順(`diktor/test/sample/README.md` の引用)**

- `README.md:3-4` コピー元は親の `doc/sample.kel`。
- `README.md:5-6` コピー元リビジョン: `0bfca15`(「881 行のまま」)。以前のリビジョンの履歴を「その前の … は」と連ねて書く形になっている。
- `README.md:18` コピー元 blob: `b450cb18d3f6a2a1f6319f835689dae41b3baf7d`(md5: `130f60886fb2c88a185f6f76d3006db6`)。
  実測: `git rev-parse HEAD:doc/sample.kel` は `b450cb18…`、`md5sum doc/sample.kel diktor/test/sample/sample.kel` はどちらも `130f6088…`。いまは同期している。
- `README.md:19-26` 同期手順:

  ```
  git -C .. show <親のリビジョン>:doc/sample.kel > test/sample/sample.kel
  chmod 755 test/sample/sample.kel
  dune runtest            # typecheck_sample.t / ast.t / tokens.t が落ちる
  dune promote            # 目視レビューしてから、実装の変更とは別コミットで
  ```

  「この README のリビジョン・blob・md5 を同じコミットで更新する。」
- `README.md:27-31` 検証: `test "$(git rev-parse HEAD:test/sample/sample.kel)" = "$(git -C .. rev-parse <親のリビジョン>:doc/sample.kel)"`。
- `README.md:32` 「本体は決して手で編集しない(計画 260829-1 §9.2)。」`AGENTS.md:68` も同じ(「Never hand-edit `test/sample/sample.kel`」)。

**コミットの順**

1. 親: `spec: sample.kel の …`(`doc/sample.kel` だけ)。このコミットの版が「コピー元リビジョン」になる。
2. diktor: `git -C .. show <1 の版>:doc/sample.kel > test/sample/sample.kel`、`chmod 755`、README の版・blob・md5 と履歴の 1 文、`visibility.t:595-596` の前書き(別コミットでもよい)。`dune runtest`。
3. 親: サブモジュールの版を記録する。

### (c) 直すと変わるもの

- `doc/sample.kel`(834、865 行)、`diktor/test/sample/sample.kel`(写し)、`diktor/test/sample/README.md`(版、blob、md5、履歴)。
- 期待出力: 834 行と 865 行はどちらも行全体がコメントで、トークンの位置を変えない。`typecheck_sample.t`、`ast.t`、`tokens.t` の期待出力は変わらない見込みである。根拠は diktor の履歴で、コメントだけの同期 3 回(6a6174b「親の 0bfca15 に同期」、a935bde「fb99839 に同期」、10224ce「2ff868d に同期(843 行のコメントだけ)」)は `test/sample/README.md` と `test/sample/sample.kel` だけを変え、コードを変えた同期 42cf737(35fd429)だけが `ast.t`、`tokens.t`、`typecheck_sample.t` も変えている(`git -C diktor log --full-diff --name-only -- test/sample/sample.kel`)。今回の `dune runtest` は走らせていない。
- `rustkeleut/crates/kir/tests/fixtures/sample.kir`・`.kirt` と `rustkeleut/conformance/kir-fixtures/1.0/sample.kir`・`.kirt` は `stubs.kel` と `sample.kel` から書き出した KIR(`crates/kir/tests/fixtures/README.md:12`、`conformance/kir-fixtures/README.md:15`)。`sample.kirt` が源について持つのは単位のパス `(unit "main" (paths "sample/stubs.kel" "sample/sample.kel"))`(`conformance/kir-fixtures/1.0/sample.kirt:4`)で、`sample.kel` の語はこの 1 行にしか現れない。2 つの見本の最後のコミットは 2026-10-28(4b96e2e、72b468d)で、コメントだけを書き直した 0bfca15(2026-11-21)の後に作り直されていない。コメントの変更では作り直しは要らない見込みである【推論。位置の情報が別の形で入っていないことまでは全文を見ていない】。`kconform kir-roundtrip` と `cargo test -p kir` で確かめられる。
- `rustkeleut/conformance/corpus/` に sample.kel は無い(コーパスは `.t` のヒアドキュメントから抜く。kconform は `sample/*.kel` を実行のたびに写す、`crates/kconform/src/runner.rs:74-84`)。
- `known-diffs.toml`: `visibility`、`typecheck_sample`、`tokens.t`、`ast.t` を指す項目は無い(grep で 0 件)。
- LangSpec を足すなら `doc/LangSpec.md:1704` の後。`doc/IRSpec.md`、`rustkeleut/doc/lir.md`、`AGENTS.md` は変わらない。

### (d) 足すべき試験

`diktor/test/visibility.t` の `vis10` の後(または 596 行の `vispub`/`vispriv` の組の後)に足す案。内容は実測した `a1.kel`〜`a3.kel`、`a6.kel` で、出力は上の表のとおり両処理系で一致した。

1. `visabs1.kel`: `a1.kel` と同じ。`diktor visabs1.kel` → `42`。
2. `visabs2.kel`: 外で `P(0)` → コンストラクタの診断、`[1]`。
3. `visabs3.kel`: 外で `case P(n)` → 同じ診断、`[1]`。
4. (任意)`visabs4.kel`: 外で `show(M.make())` → `M.Priv は Show のインスタンスではありません`。表示に元の名前が出ることを固定する。固定したくなければ入れない。
5. (任意)ファイルをまたぐ形を `diktor/test/import.t` か `pub.t` に 1 組(`imp/` の形)。

### (e) 所有者に問うこと

1. 公開エイリアスで隠す書き方を、sample.kel が認める設計上の手段として書いてよいか。それとも「いまの処理系で偶然できること」にとどめ、sample.kel は TODO を残すだけにするか(その場合 LangSpec 1703〜1704 行の側を弱める必要が出る)。推奨は前者(文案 2)。
2. 865 行の TODO を残すか(専用の構文、表示に元の名前が出る点、「パッケージ内」という単位)。文案 2 は「パッケージ内」の語を落とす。パッケージという単位はいまの仕様に無い(`grep -c パッケージ doc/LangSpec.md` は 0。sample.kel では 386 行と 865 行の 2 か所だけ)。
3. 診断と `--type-check` の表示に非公開の名前 `M.Priv` が出ることを仕様に書くか、処理系の選択として書かないか。
4. LangSpec 冒頭の 12 行(食い違えば sample.kel に従う)を今回改めるか(3 節の項目 2)。

### (f) 危険と落とし穴

- 行を足すと、`diktor/lib` と `diktor/test` の `sample.kel:NNN` の参照と、`typecheck_sample.t:76` の `sample.kel:550`、`:662` のような位置がずれる。1 行で収まらない文にしない。
- `test/sample/sample.kel` は手で編集しない。必ず親のコミットから `git show` で写す(順を逆にすると blob が合わない)。`chmod 755` を忘れるとモードの差分が出る。
- コーパスに入るのは `cat > NAME.kel <<'EOF'` の形のヒアドキュメントだけで(`rustkeleut/crates/kconform/src/corpus.rs:2-16`、`:47-49`)、`printf` で作るファイルは入らない(`vispriv.kel` は `corpus/visibility/` に無い。27 個で、番号は抜き出したものの通し番号)。
  ヒアドキュメントの形で `visibility.t` にブロックを足すと `kconform extract-corpus` でコーパスを作り直す必要があり、足す位置より後ろのファイルの番号がずれる(いま `0012-vis10.kel` … `0027-visbi.kel`)。`corpus/visibility/00NN` の名前を引く箇所は `rustkeleut/` の `.rs`、`.toml`、`.md`、`.t`、`.py` に無い(grep で 0 件)。
  ファイルをまたぐ試験を `import.t` に足すときは、`known-diffs.toml:470` に `diktor/test/import.t` の項目が 1 個あり、行番号で引くので、その `line` より前に足すと項目を直す必要がある。`pub.t` の項目は無い。記録の数(試験 1,177、コマンド 4,781、コーパス 1,091、`doc/log/261104-4-record.md` の締めの受け入れ)も増える。`known-diffs.toml` は `.t` の `  $ ` の行番号で引くが、`visibility.t` の項目は無いので、このファイルの中で行がずれても既知の差には響かない。
- 期待出力の更新は実装の変更と別のコミットにする(`AGENTS.md:68`)。
- sample.kel の全角括弧 `（§14）` と句読点の流儀を保つ(元の行が全角)。

---

## 3. レビューの他の節で、文書の訂正だけで済むもの

レビュー全文(`doc/log/261210-1-review.md`、307 行)から拾った。「推奨」は今回の計画の範囲に入れるかどうか。

| # | レビューの節と行 | 事実 | 文書だけの直し方 | 推奨 |
| --- | --- | --- | --- | --- |
| 1 | 5.1(265-275) | sample.kel 834 と LangSpec 1703 の食い違い | 本報告 2 節 | 入れる |
| 2 | 5.1(277) | LangSpec 冒頭(`doc/LangSpec.md:10-12`)の「食い違えば sample に従う」は、現行の保証を読む側に負担。設計案、現行の規範、既知の非適合がひと目で分からない | 12 行を「現在の処理系の振る舞いは本書が定める。sample.kel の未実装の設計と未決の点は本書の制限の節に対応する」の向きに改める、など。規範の優先順位を変えるので所有者の判断が要る | 問いとして挙げる。文の変更は答え次第 |
| 3 | 5.2(281-291) | 版の条件と実際 | 本報告 1 節(案 B、C は文書だけ) | 入れる(案 A と合わせる) |
| 4 | 5.2(293) | GitHub Actions の workflow が無い | 事実: 親にも diktor にも `.github` が無い(`ls .github`、`ls diktor/.github` が失敗)。親の直下に README も無い。CI を作るのは文書の訂正ではない。文書でできるのは、初回のビルドと検証の入口(親の README)を書くことと、CI が無いことを明記すること | CI は範囲の外。親の README は問いとして挙げる(小さく入れられる) |
| 5 | 4.2(218)、4.3(234-237) | kconform の runner は `sh` を起動し(`rustkeleut/crates/kconform/src/runner.rs:215` の `Command::new("sh")`)、fixture は `printf '\xHH'` に頼る(`diktor/test/tokens.t:448-464`)。dash では 30 件の差分 | `AGENTS.md` と `rustkeleut/conformance/README.md` に bash の前提は書かれていない(`bash`、`dash`、`/bin/sh` の grep は `AGENTS.md:40` の `DIR/run` の文だけ)。この機械の `/bin/sh` は bash(`ls -l /bin/sh` → `bash`)。文書に「`sh` が bash であること」を前提として書けば文書だけで済む。runner を `bash` にするのはコードの変更 | 前提を書く 1〜2 文は入れてよい。runner の変更は別の題(あれば)に任せる |
| 6 | 4.2(212) | 環境変数が無いと 19 件の試験が早期 return で ok になる | `AGENTS.md:39` などは各試験に「Set `KELEUT_DIKTOR` …」と書いている。「未指定なら検査の本体に入らず ok になる」ことは明記が弱い【推論。全文は精査していない】 | 1 文足す程度。優先度は低い |
| 7 | 4.2(220-222) | `ulimit -v` の固定の上限による 2 件と、Worker の大きいスタックの 2 件が別の環境で落ちる | `AGENTS.md:39` には 2 GiB、4 GiB での `EAGAIN` などの測った値が既にある。試験が機械に依存することを試験の側の注記に書く余地 | 範囲の外(試験の設計の話)。記録に事実として残すだけ |
| 8 | 4.4(245-255) | 「差分 0」は出力のバイト列の一致を意味しない | `rustkeleut/conformance/README.md:256`(種別名の後ろを切り捨てる)と `:261-262`(プログラムが同じ形式の行を書けばそれも対象)に既に書いてある。レビューも「README にも明記されている」と書く | 訂正は不要。`AGENTS.md` の「差 0」の言い方に注を足すかは任意 |
| 9 | 3.1(169) | 2 つのフロントエンドの独立性は限定される(Diktor の物理的同一性、採番順、リストの順まで再現する方針) | `AGENTS.md:8` の keleut-front の説明は「it aims at Diktor's output, diagnostics and exit codes」。独立な根拠にならないことを 1 文書く余地 | 文書だけなら入れてよいが、4.4 の「独立な試験」の題と合わせるほうがよい |
| 10 | 1.1(49-53) | §18.3(`doc/LangSpec.md:2100-2103`「これらの順序を入れ替えても受理は変わらず」)が §13.2 の順序依存と両立しない | §18.2 の条件 4 に当たる除外(`LangSpec.md:2081-2093`)を §18.3 にも書けば、文書だけで矛盾は消える。レビューは「保証を狭めれば文章上の矛盾は解消できるが、判断は残る」と書く | 別の題(1.1)のもの。文書だけの案があることだけ記す |
| 11 | 1.2(75) | `rustkeleut/doc/lir.md:79-85` は前提の破れを「内部エラー、70 で終了してよい」と書くが、実際は SIGSEGV | 直すならコード(プレリュードのシグネチャの検査)。文書だけなら lir.md の文を実際に合わせることになるが、望ましくない | 別の題(1.2)のもの |
| 12 | 1.3(103) | 循環カインドの扱いは記録にあるが仕様書の制限に明記があるか | 別の題(1.3)のもの。未調査 | 別の題 |
| 13 | 2.2(125-127)、2.3、2.4、6(299) | リージョンの制限、エフェクト推論の例外、`cancel` の規則、未実装の範囲 | レビュー自身が「明記された仕様」「未実装と明記」と書く。訂正する誤りは無い | 入れない |

---

## 4. 計画文書の作法と番号

### 4.1 `doc/log/261104-3-plan.md` の構成(要約)

- **冒頭(1〜56 行)**: 題 `# 261104-3: …計画`。箇条で、日付、決定(所有者が何を求めたか、番号つきの依頼の群)、答え(問いへの答えの日付)、対象(変えるリポジトリとファイル)、前提(親と diktor の HEAD、使ったバイナリと日時、機械)、行番号(どの版の行番号か、実施のときは内容で探し直す)、ゴール(番号つき、観測できる形)、方針、番号(D、V、M、P の始まり)、判断事項、読み方(「本計画 3.1 節」と書き `§` は LangSpec、【実測】と【推論】の印)、材料(`doc/log/<計画>-spike/survey/` の報告名と `probe/`)。
- **0 節 要約(58〜98 行)**: 番号つきの 12 項目。各項目は 2〜7 文で、【実測】の事実(あれば)、決めたこと、括弧に入れた裁定・台帳・問い・マイルストーンの番号(例「(D564、M106)」)を書く。最後の項目がマイルストーンの数と実施記録の名前、節の末尾の 1 文が「既存の記録は書き換えない」である。
- **1 節 現状**: 依頼の群ごとの小節(1.1〜1.6)。測った事実と所在。
- **2 節 スコープ(238 行〜)**: 2.1「やるもの」は表(項目、群、裁定 D、節、M)。2.2「範囲に入れないもの」は箇条で理由つき。2.3「採らないもの」は退けた案と理由(問いの番号を添える)。
- **3〜6 節**: 群ごとの本文。小節の見出しに裁定と台帳の番号を括弧で付ける(例「4.2 大域の確保器と試験用の失敗(D568、V230)」)。
- **7 節 マイルストーン(1002 行〜)**: 7.1 共通の条件(cargo の 7 つの検査、`git status --short` が空、コミットの規則、diktor を変える M の条件、M の後の敵対的な検証 1 回)と、受け入れのコマンドの名前(全組 all、全組 depth、expect)。7.2 一覧の表(M、目標と成果物、受け入れ、依存、規模)。7.3 コミットの分け方(M ごとにコミットの題を並べる。`AGENTS.md` の文をどのコミットに入れるかも書く)。
- **8 節 裁定(1083 行〜)**: 表(番号、裁定、代案、理由)。
- **9 節 リスク**。
- **10 節 台帳(1125 行〜)**: 表(番号 V、内容、扱い)。
- **11 節 所有者への問い(1157 行〜)**: 表(番号 P、問い、本計画の決定、節)。推奨案で確定した形で本文を書き、答えを得たら冒頭と本節に反映する。
- **12 節 進め方の原則(1174 行〜)**: M ごとの敵対的な検証と反証者、振る舞いの分類は最小の変種で測る、時間の計測は負荷の平均を添える、`--suite all` を 2 つ同時に走らせない、`--suite depth` は `--jobs 6`、書き込み先は scratchpad、ヒアドキュメントは `<<'EOF'`、既存の `doc/log` の記録は書き換えない。
- **13 節 作成記録**: 13.1 手順、13.2 材料、13.3 検証の反映、13.4 再検証の反映、13.5 次に空いている番号。

### 4.2 番号の確認

- `doc/log/261104-4-record.md:3524-3527`「次に空いている番号」: 「裁定は D582、台帳は V248、マイルストーンは M117、所有者への問いは P266 である。計画 13.5 節は台帳を V245 としたが、実施の中で V245、V246(M106)と V247(M108)を使ったので V248 になった。」
- 計画 `261104-3-plan.md:1306` は「D582、V245、M117、P266」。台帳だけ食い違うが、記録が理由を説明している。記録の値(V248)が正しい。
- `doc/log/*.md`、`AGENTS.md`、`doc/*.md`、`known-diffs.toml`、`conformance/README.md` で D582 以降、V248 以降、M117 以降、P266 以降を数えると、現れるのは「次に空いている」と書く行だけである(D582 が 2 回、V248 が 3 回、M117 が 2 回、P266 が 2 回。使用は無い)。
- 親の直近 400 件と diktor の直近 200 件のコミットの題、`diktor/doc/log/`、`rk-wf/ja-audit/` と `rk-wf/ja-msg/` の `.md` にも、これらの番号の使用は無い。
- `doc/log` の最新は `261210-1-review.md`(親 4273385)。その前の 261121 の 2 つの作業(日本語の書き直し、出力の文言)は番号を使っていない。
- 結論: 次は D582、V248、M117、P266 で、食い違いは無い。新しい計画の名前は `doc/log/261210-2-plan.md` になる【推論。命名規約 YYMMDD-N-slug による】。
