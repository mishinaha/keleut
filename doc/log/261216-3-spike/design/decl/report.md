# 設計の報告: 宣言の制約のカインド、extern の引数、名前付き引数

前提の版は親 fde24d6(コードは 040adf6)、diktor c27679c である。
試作は `copies/decl/` にあり、差分は `prototype.diff` に写した。
試作は Diktor 側だけで、ビルドしていない。
以下で「後」の動作と書くものは、すべて【推論】である。
「今」の動作は D と K(`--backend interp`)で実測した。

## 0. 決めた規則

1. 宣言の型パラメータに付けた制約は、クラスパラメータのカインドと型パラメータのカインドが一致しなければ型エラー(終了コード 1)にする。行変数への制約はこの規則で拒否される。
2. `extern` の引数に書けるパターンは、変数か `_`(型注釈と括弧は可)だけにする。ほかは型エラー(終了コード 1)にする。
3. 名前付き引数をコンストラクタ以外の呼び出しと `perform` に書くと、**構文エラー(終了コード 2)**にする。`_item = e` も同じ。

文言(両実装で同じ):

```
型パラメータ E に Show 制約を付けられません(クラス Show は Type のクラスですが、E のカインドは Row です)
メソッド m の型パラメータ E に Show 制約を付けられません(…同じ…)
インスタンスの型パラメータ E に Show 制約を付けられません(…同じ…)
extern の引数に書けるパターンは、変数か _ だけです(外部関数には本体がないので、パターンを照合しません)
関数の呼び出しに名前付き引数は使えません(名前付き引数を使えるのはコンストラクタだけです)
perform に名前付き引数は使えません(名前付き引数を使えるのはコンストラクタだけです)
```

「制約を付けられません」「〜のクラスですが」は、`unify.ml` の既存の文言に合わせた。

### 3 の終了コードを 2 にする理由

| 観点 | 2(構文の段階) | 1(型検査) |
|---|---|---|
| 変更箇所 | 意味動作 2 か所と補助関数 1 個を、両実装に | 両実装の構文木に印を足し、`Apply`、`Perform`、`append_last_arg`、ダンプ、型検査、その下流の `match` を直す |
| 文法の表 | 規則は変わらない。`tables.rs` は MD5 の 2 行だけ(先例は 684e232) | 意味動作を変えるので、やはり MD5 は変わる |
| `--dump-ast` | 受理される入力では変わらない | `f(_item = 1)` と `f(1)` を区別するには、形式を変えるか、ダンプに出ない印にする |
| 利用者から見た一貫性 | `#Foo(x = 1)` と `resume(x = 1)` がすでに 2 | 同じ誤りが、書く場所で 1 と 2 に分かれる |
| 情報の量 | それより前の束縛の型は表示されない。1 ファイルで最初の 1 件だけ報告する | 前の束縛の型は表示される |
| 文書 | 付録 A.5 に 1 文 | 付録 A.5 は変えない |

【コードで確認】段階の問題はない。
コンストラクタ名は文法上 `upper_ident`(付録 A.4 の `ctor`)で、値の名前は小文字で始まる。
`call` は、呼び出し先のパスの最後の要素が大文字なら `Construct`、`#Tag` なら `Variant`、それ以外は `Apply` にする。
したがって、宣言を見なくても `Apply` の枝に来た呼び出しはコンストラクタの呼び出しではない。

## 1. 規則の文面の案

IRSpec は変えない(3 項目とも KIR を書く前に拒否する)。

### LangSpec §5.3(384 行)

今: 「`f(x = 1)` のような名前付き引数は、コンストラクタ（§10.2）以外では使えない。」

後:

> `f(x = 1)` のような名前付き引数は、コンストラクタ（§10.2）以外では使えない。
> 関数の呼び出しと `perform`（§13.3）に書くと、構文エラーになる。

### LangSpec §12.1(1076 行)

今: 「行変数には型クラスの制約を付けられない。」

後:

> 制約を付ける型パラメータのカインドは、その型クラスのパラメータのカインドと一致しなければならない。
> 一致しない制約を書いた宣言は、その型パラメータを使わなくても型エラーになる。
> 型クラスのパラメータは行のカインドを取らないので、行変数には型クラスの制約を付けられない。

### LangSpec §12.2(前提付きインスタンス。1157 行「前提は、そのインスタンスを適用できるかどうかを決める条件である。」の前)

> 前提の型クラスのパラメータのカインドは、型パラメータが対応する引数のカインドと一致しなければならない（§12.1）。

### LangSpec §17(2108 行「宣言に本体は書かない。」の後)

> 引数のパターンに書けるのは、変数か `_` だけである。
> ほかのパターンを書いた宣言は、型エラーになる。

### LangSpec 付録 A.5(2479 行付近。今は「`hash_label` の引数にはラベルを付けられない（§9）。」「`resume` の引数にはラベルを付けられない。」)

2 文の後に足す:

> `arg` のラベルは、呼び出し先がコンストラクタのときだけ書ける（§5.3）。
> ほかの呼び出しと `perform` の引数に書くと、構文エラーになる。

### LangSpec 付録 A.8(「外部関数の形」の項目)

今: 「外部関数の形：`extern` は関数束縛の形だけを持ち、値束縛の形を持たない。」

後:

> - 外部関数の形：`extern` は関数束縛の形だけを持ち、値束縛の形を持たない。
>   引数の `param` は文法上は任意のパターンを取れるが、§17 が変数と `_` に限る。

## 2. Diktor の変更箇所(行は c27679c)

コードの変更は 15 か所である(関数の追加 3、呼び出しや分岐の変更 12)。

| ファイル:行 | 関数 | 変更 |
|---|---|---|
| `lib/elab.ml:2043` の前 | 新 `check_constraint_kind ~who name c kind`、新 `check_tparam_kinds rigids` | 照合と診断。`Decls.find_class`、`same_kind`、`show_kind` を使う |
| `lib/elab.ml:3979`、`3990`、`4008` | `elab_binding` | `release_rigids rigids` の直後に `check_tparam_kinds rigids` |
| `lib/elab.ml:4530` | `elab_rec_bindings` のループ | `release_rigids own` の直後に `check_tparam_kinds own`。次の束縛の本体より前に拒否する |
| `lib/elab.ml:4536` | 同、再帰群の終わり | `release_rigids !group_rigids` の直後に、束縛ごとに `at_node bn` で包んで検査する(解放を遅らせた型パラメータの分) |
| `lib/elab.ml:5283` 付近 | `register_class` の `check_tparams` | 曖昧性の検査の前にカインドを照合する。この関数は 1b の後処理で呼ばれ、クラス表はそろっている |
| `lib/elab.ml:5498` の後 | `register_instance` | 前提ごとに、型構成子の引数位置のカインドと照合する(1c。カインドは既定化済み) |
| `lib/elab.ml:6601` の前 | `process_decls` の `DExtern` | 引数のパターンの形を `elab_pat` の前に検査する。位置はパターンのノード |
| `lib/elab.ml:6655` | 同 | `release_rigids rigids` の直後に `check_tparam_kinds rigids` |
| `lib/unify.ml:612-617` | `rewrite_row` | 変数に制約があれば、`Link` を張る前に、伸ばした行に対して `add_class` を呼ぶ(`bind` の手順 3 と同じ) |
| `lib/parser.mly:246` の後 | 新 `positional_args sloc what args` | ラベルがあれば構文エラー、なければ `record_of_args` |
| `lib/parser.mly:274` | `call` の `Apply` の枝 | `positional_args` を使う |
| `lib/parser.mly:1140` | `atom` の `PERFORM` | 同上 |

`signature_of_binding`(5684 行の `release_rigids`)には検査を置かない。
この関数は型エラーを捨てて `None` を返すので、検査を置くとシグネチャが黙って消え、前方参照が未束縛の名前になる。

末尾ブロックは `trailing_call` が `call` を呼び、`with` は `call` の結果を受け取るので、`call` の検査だけで漏れない【コードで確認】。
`record_of_args` には置かない。レコード式(1208 行)とタプルも使うからである。

診断の位置は次のとおりである。

- 束縛: 束縛の先頭(名前の位置)。`曖昧な制約: 型パラメータ …` と同じ。
- 型クラス、インスタンスの前提、`extern`: 宣言の先頭。
- 名前付き引数: 呼び出し(`perform`)の先頭。今の型エラーと同じ位置で、`#Foo(...)` とも同じ決め方である。

### 改訂する注釈

- `parser.mly` §3.5(198、203〜205 行): 「ラベル付きの引数 `l = e` を書いたときだけ」「ラベル付きの引数を含む行の失敗は」は成り立たなくなる。§3.6 に `positional_args` の説明を足す。1063〜1067 行の resume の説明はそのままでよい。
- `elab.ml` 130 行付近(§11.1)、423〜425 行(`args_arity`)、2331 行付近(§11.12): 「ラベル付きの引数を含む呼び出しは個数を比べない」を削る。`args_arity` は、構文の段階を通った呼び出しでは常に `Some` を返すようになる。関数は残してよい。
- `elab.ml` §11.25、§11.27、§11.28: 検査の時点と理由を足す。§11.33 と §11.35: メソッドの型パラメータと前提の検査を足す。§11.40 の extern: パターンの制限を足す。
- `unify.ml` §8.6: 制約の伝播を足す。

## 3. RustKeleut の変更箇所

JS(`host/`)、kir、lir、バックエンドは変えない。
コードの変更は 14 か所(関数の追加 3、呼び出しや分岐の変更 11)と、`tables.rs` の MD5 である。
`PVar` と `PWildcard` の枝が 1 つにまとまっているので、Diktor より 1 か所少ない。

| ファイル:行 | 関数 | 変更 |
|---|---|---|
| `src/types/elab.rs:1774` の後 | 新 `check_constraint_kind`、新 `check_tparam_kinds` | 下のコード |
| `src/types/elab_bind.rs:188`、`207` | `elab_binding` | `release_rigids` の直後に検査 |
| `src/types/elab_bind.rs:631` | 再帰群のループ | `release_rigids(&own)?` の直後に検査(閉包の外の `at(b.meta.span, r)` が位置を付ける) |
| `src/types/elab_bind.rs:660` | 再帰群の終わり | 束縛ごとに `at(b.meta.span, …)` で検査 |
| `src/types/decl.rs` `run_class_check`(420 行付近) | | 曖昧性の検査の前にカインドを照合 |
| `src/types/decl.rs:500-533` | `register_instance` | `KView::Arrow(a, r)` で得た `a` を `Vec` に残し、前提ごとに照合 |
| `src/types/decl.rs:1464` の前後 | `DeclKind::Extern` | `elab_pat` の前に、パターンの形を検査 |
| `src/types/decl.rs:1550` | 同 | `release_rigids` の直後に検査 |
| `src/types/unify.rs:445-452` | `rewrite_row` | `set_tv` の前に `for c in &i.vcls { self.add_class(None, ext, *c)?; }` |
| `src/actions.rs:545` の後、`599`、`1654` | 新 `positional_args`、`call`、`atom: PERFORM …` | Diktor と同じ |
| `src/tables.rs:4`、`9` | | `gen_tables.ml` の手順で作り直す。変わるのは MD5 の 2 行の見込み |

```rust
pub(crate) fn check_constraint_kind(&mut self, who: &str, name: &str, c: Oid, kind: Kind) -> R<()> {
    let Some(ci) = self.find_class(c) else { return Ok(()) };
    if self.same_kind(ci.ci_param_kind, kind)? {
        return Ok(());
    }
    let dc = self.display_of(c);
    let ck = self.show_kind(ci.ci_param_kind)?;
    let pk = self.show_kind(kind)?;
    terr(format!(
        "{who} {name} に {dc} 制約を付けられません(クラス {dc} は {ck} のクラスですが、{name} のカインドは {pk} です)"
    ))
}

fn positional_args(
    cx: &mut Ctx, sloc: (Pos, Pos), what: &str, args: Vec<(Option<String>, Exp)>,
) -> Result<Exp, ActErr> {
    if args.iter().any(|(l, _)| l.is_some()) {
        return syntax_error(sloc.0, format!("{what}に名前付き引数は使えません(名前付き引数を使えるのはコンストラクタだけです)"));
    }
    Ok(record_of_args(cx, sloc, args))
}
```

`what` は「関数の呼び出し」と「perform 」(末尾に空白)である。

## 4. 期待値が変わる既存の試験と文書

【実測】`conformance/`、`diktor/`、`rustkeleut/bench/` の `.kel` と `doc/sample.kel` を `--dump-ast` で走査した(1,308 本が成功、33 本は構文エラーなどでダンプできない)。

- `extern` の引数に変数と `_` 以外を書くもの: 0 本。
- 関数か `perform` にラベル付きの引数を渡すもの: `corpus/arity/0007-label.kel` と `0008-labelmore.kel` の 2 本だけ。

制約のカインドの食い違いは、同じ行に `@ E`、`extends R`、`| R`、`F[…]` と制約が並ぶ宣言を正規表現で探した。
見つかったのは `dictionary_passing.t:56` の `F[_]: Applicative`(正しい形)と `premise.t:106` の `[F[_]: Eq] Eq[List[_]]` だけである。
後者は、前提の照合より前の「カインドが対象の型の引数と一致しません」で拒否されるので、期待は変わらない見込みである。
複数行に分かれた宣言はこの走査に掛からない。

| 対象 | 変更 |
|---|---|
| `diktor/test/arity.t` 3〜4 行 | 前書きの「ラベル付きの実引数を含む呼び出しでは個数を比較しない(下の label と labelmore)」を改める |
| 同 70〜90 行(label、labelmore) | 説明文と期待。`label.kel:2:18: 構文エラー: …`、終了 2。構文の段階で止まるので `f : (Int32) => Int32` の行も消える |
| `doc/LangSpec.md` | 1 節のとおり 6 か所 |
| `AGENTS.md` | 必須の変更はない。「Both front ends … check」の段落に `extern` の引数の制限を 1 文足してよい |
| `doc/sample.kel`、`IRSpec.md`、`known-diffs.toml`、`crates/*/tests` | 変更なし |
| `conformance/corpus/` | 新しい試験の分を `extract-corpus` で足す。`arity.t` の入力は消さずに残す(消すと後ろの番号がずれる) |

## 5. 足す試験

入力と期待は `t/*.kel`、`t/*.exp`、一覧は `expect.md`(56 本)。
`t/check.sh CMD...` で照合する。今の D と K では、どちらも 42 本が期待と違う(変わる形の 28 + 14 本と一致)。

- `diktor/test/constraint_kind.t`: `k*`。対話的な実行で `k03` の形がセッションを終わらせないことも入れる(今の `diktor --repl` は終了 3 で終わる)。
- `diktor/test/extern_param.t`: `x*`。
- `diktor/test/named_args.t`: `n*`。
- `rewrite_row` の防御は `k20`(前方参照)が通る。
- keleut 側は、上の `.t` から作るコーパスと `kf`、`kr-ki` の比較で足りる。新しい conformance のスイートは要らない。

## 6. 新しく拒否される形、意味が変わる形

- 行変数、`F[_]`、値の型の型パラメータに、カインドの違うクラスの制約を書いた宣言。使えば、試した範囲では今も型エラーか [BUG] になるが、**使わなければ今は動く**。純粋に宣言だけを残していたプログラムが拒否に変わる。
- `type instance [E: Show] Show[W[_]]`(`W` が行を取る)。今は宣言だけなら受理する(実測、`k16`)。
- `extern` の引数のリテラル、コンストラクタ、レコード、タプル、`()`。
- `f(_item = 1)`、`perform op(_item = 1)` と、型の決まっていない関数値への `f(x = 1)`。
- `f(x = 1)` は 1 から 2 に変わる。

**受理されたまま、黙って意味が変わるプログラムはない**。新しく受理される形もない。

## 7. 危ない点と、最初に測る点

1. 試作はビルドしていない。最初に `dune build` と `t/check.sh` を通す。
2. 宣言より前に使う位置の診断が出る形が残る(終了コードは 1)。
   - `k09`: 完全なシグネチャを持つ `let rec` が本体で自分を呼ぶ形。今と同じ 1:87 の診断のままである。
   - `k20`: 完全なシグネチャへの前方参照。`rewrite_row` の防御が、使う位置で拒否する。
   - **この 2 つがあるので、防御は任意ではない**。`k20` は今は [BUG] になる(実測)。
3. `k20` の診断の型の表示 `{b[_A] extends _R1}` と位置 1:13 は、`t04` と `r11` の実測からの推論である。違えば `.exp` を直す。
4. 検査を `signature_of_binding` に入れない(2 節)。
5. カインドの検査は曖昧性の検査より先に報告する。`[E: Show]` をどこにも使わない `k35` は、既定化で `Type` になるので今の診断のままである。両実装で順序をそろえる。
6. `Heap[h]` の `h` のカインドは `Type`(LangSpec 1606 行)なので、`[h: C]` も `[h: Show]` も受理のままになる(`k31`)。
7. `parser.mly` は注釈を直すだけでも MD5 が変わる。注釈の改訂をすべて終えてから `tables.rs` を 1 回作り直す。
8. 出力先の違い: 構文エラーの診断は先頭に `! ` が付かない。

## 8. 覆す過去の決定

- **D408**(`doc/log/261017-3-plan.md:5704-5706`): 「開いた行やラベル付きの引数(c4)は従来どおり行の単一化に任せる」のうち、ラベル付きの引数の部分だけを改める。開いた行の扱いと、個数を比べる条件は残す。ラベルを構文で拒否しないと決めた記録ではない。
- **V168**(`doc/log/261017-3-plan.md:8729-8730`、`9512`、`15370`、`261017-4-m67.md:1266`): 「直していない」を解消する。範囲を、`let`、`let rec`、`extern`、インスタンスのメソッドと前提、`F[_]` に広げる。
- `extern` のパターンについての決定は、`doc/log` と `diktor/doc/log` の検索では見つからなかった。

## 9. 所有者に示す選択

1. **名前付き引数の終了コード**。推奨は 2。理由は 0 節の表。失うのは、同じファイルの前の束縛の型の表示と、型エラーとしての連続性である。
2. **インスタンスの前提も同じ検査の対象にするか**。依頼の一覧にはなかったが、調べて見つかった同じ穴である。推奨は含める。§12.1 の規則を宣言の種類で変える理由がなく、変更は数行である。
3. **行変数だけでなく、カインドの不一致全般(`F[_]: Show`、`A: Functor`)を拒否するか**。推奨は拒否。検査は 1 つで、行だけに絞るほうが条件が増える。
4. **`extern` の `()` パターン**。反駁できないが、推奨は拒否(「変数か `_`」を例外なく保つ)。引数のない関数は `foo()` と書ける。

`k09` と `k20` の診断を宣言の位置に移す案は推奨しない。シグネチャを作る時点でも検査すれば移せるが、受理と終了コードは変わらず、検査の場所が増える。

## 10. 作業の順序とコミット

Diktor(サブモジュール)、RustKeleut、仕様の順に、項目ごとに分ける。

1. diktor: `rewrite_row` の防御と、宣言のカインドの検査(`unify.ml`、`elab.ml`)。続けて test: `constraint_kind.t`。
2. diktor: `extern` の引数の制限。続けて test: `extern_param.t`。
3. diktor: 名前付き引数の拒否(`parser.mly` と注釈)。続けて test: `named_args.t` と `arity.t` の期待。
4. 親: keleut-front の 1 と 2 に当たる変更を、項目ごとに 2 コミット。
5. 親: keleut-front の 3 に当たる変更(`actions.rs` と `tables.rs`)、サブモジュールの更新、コーパスの作り直しを 1 コミット。`tables.rs` の MD5 はサブモジュールの `parser.mly` と比べるので、分けると片方のコミットでテストが落ちる。
6. 親: `spec:` LangSpec の 6 か所。
7. 検査: `dune runtest`、`dune build @runtest-via-ir`、`cargo test`、`kconform --pairs dk,kf,kr-ki,x-ir --suite all --jobs 6`。バックエンドは変えないので、ほかのペアは計画全体の受け入れでまとめて走らせる。
