# kind-occurs: カインドの単一化に occurs check が無い(レビュー 1.3)

調べた版は親 4273385、diktor 2d49d84 である。
実測に使ったのは、構築済みの `rustkeleut/target/release/keleut`(2026-11-21 17:36)と `diktor/_build/install/default/bin/diktor` である。
入力は `doc/log/261210-2-spike/probe/kind-occurs/` にある。
keleut にはすべて `--native-stack 16m` を付け、diktor は `ulimit -s 8192` と `timeout` の下で走らせた。
既定のスタック(8 GiB)では一度も走らせていない。

## 0. 要点

1. 循環を作るのは `same_kind` の変数の分岐だけである。そこに検査を 1 つ置けば、カインドは循環しなくなる(1.3 節)。
2. 循環には 2 つの形がある。定義域の側の循環(`X[X]`)は、両実装とも限度の診断で止まる。値域の側の循環(`newtype Q[F, G] = MkQ(Q[F[G], G])`)では、**Diktor が終了しない**(スタックもメモリも増えない無限ループ)。keleut は限度の診断で止まる。レビューが挙げていない、より重い不具合である(3.2 節)。
3. レビューの SIGKILL は、`tests/types.rs` の試験が既定の 8 GiB のスタックで循環を辿ることで説明できる(推測。2.3 節)。
4. 直し方は、`same_kind` が循環を見つけたら型エラーを投げる案 A を勧める。偽を返す案 B は、既存の文面に不安定な `?kN` が出る(4 節)。
5. 既存の期待出力で変わるのは `tests/types.rs:185-194` の 1 件だけである。diktor/test、conformance、corpus に循環に当たる入力は無く、known-diffs.toml に関係する項目も無い(5 節)。

## 1. 現状の仕組み (a)

### 1.1 カインドの表現

Diktor:

- 型は `KStar | KRow | KArrow of kind * kind | KVar of kind_ref`、変数は `kind_ref = { k_id : oid; mutable k_link : kind option }` である(diktor/lib/syntax.ml:265-271)。
- 変数にレベルは無い。型変数の `var_info` が `vlevel` を持つ(syntax.ml:305)のと違い、`kind_ref` は番号とリンクだけである。
- `kind_repr` はリンクをたどり、経路を圧縮する(syntax.ml:478-483)。圧縮の書き込みも `set_klink` を通る。
- `set_klink` は、`trailing` が真の間は書き換えを `trail` に記録する(syntax.ml:466-470)。

RustKeleut:

- `Kind(u32)` は `kinds: Vec<KNode>` の添字で、`KNode::Var(id, Option<Kind>)` がリンクを持つ(rustkeleut/crates/keleut-front/src/types/mod.rs:58、105、292)。レベルは無い。
- `kind_repr` は経路を圧縮し、`kind_trail` に記録する(mod.rs:787-799)。`set_klink` も記録する(mod.rs:812-817)。

### 1.2 カインドをたどる関数

| 関数 | Diktor | RustKeleut | 循環したときのふるまい(コードの読みによる) |
|---|---|---|---|
| 単一化 | `same_kind` syntax.ml:491-499 | mod.rs:823-845 | 定義域の再帰は末尾でないのでスタックを使う。Diktor の `&&` の右は末尾位置なので、値域の循環ではスタックを使わずに回り続ける。Rust は入口の `guard()`(mod.rs:824)で止まる |
| 既定化 | `default_kind` syntax.ml:502-508 | mod.rs:848-862 | Diktor は 2 つ目の呼び出しが末尾位置。Rust は `guard()`(mod.rs:849) |
| 表示 | `show_kind` と内側の `args` syntax.ml:510-519 | `show_kind` mod.rs:874-887、`kind_arity` mod.rs:865-871 | 値域の列を数える。Diktor の `args` は末尾でない。Rust は `guard()`(mod.rs:866) |
| 引数の個数 | `arity` elab.ml:889、926、`kind_arity` elab.ml:5233 | `kind_arity` mod.rs:865 | 末尾でない |
| 矢印を剥がす | `drop_arrows` unify.ml:97-107 | unify.rs:39-56 | 回数 n で止まる |
| 値域 | `codomain` elab.ml:6253、6272 | `codomain_is_row` decl.rs:1224-1234 | Diktor は末尾再帰で止まらない。Rust は 2^24 回で `Fail::Limit`(decl.rs:1226、1233) |
| 決まった引数の数 | `count` elab.ml:6139-6140 | `count_known` decl.rs:1237- | 値域の列をたどる。Rust は `guard()` |
| 先頭の n 個 | `peel` elab.ml:4691 | (decl.rs:45-56 付近) | 回数 n で止まる |
| 構造を見るだけの箇所 | `kind_repr` の結果の照合 elab.ml:798、803、818、908、1211、1221、1226、1248-1249、1255、1384、1391、1709、5295、show.ml:208 | `kview` mod.rs:802-810 の利用箇所 | 1 段だけ見るので止まる |

Diktor には `Unify.kind_of t' = KRow`(elab.ml:1044)、`kind_repr (...) = KRow`(elab.ml:1249)、`<> KRow`(elab.ml:1709)、`codomain k = KRow`(elab.ml:6257、6276)という構造の比較がある。
相手が引数のない構成子なので、循環したカインドでも比較はすぐに終わる(推測。OCaml の `compare` の仕様からの判断で、実測はしていない)。

### 1.3 リンクを書く箇所と、循環ができる箇所

`k_link` を書くのは次の 4 か所だけである。

| 書く箇所 | Diktor | RustKeleut | 循環を作るか |
|---|---|---|---|
| 経路の圧縮 | syntax.ml:481 | mod.rs:792-793 | 作らない(既にたどれる先へ付け替えるだけ) |
| `same_kind` の変数の分岐 | syntax.ml:496-497 | mod.rs:834-841 | **作る** |
| `default_kind` | syntax.ml:504 | mod.rs:851-853 | 作らない(`KStar` へ) |
| `drop_arrows` | unify.ml:102-105 | unify.rs:44-48 | 作らない(新しい変数 2 個の矢印へ) |

したがって、`same_kind` の変数の分岐で「変数が相手の中に現れないこと」を確かめれば、循環したカインドは一度も作られない。
検査の前のカインドが循環していなければ、検査の走査も必ず終わる。

`X[X]` で循環ができる道筋は次のとおりである(elab.ml:903-916 の読みによる)。

1. `kind_of acc'` が `drop_arrows` を呼び、`X` のカインド変数 κ を `KArrow (a, ρ)` に決める(elab.ml:907、unify.ml:102-105)。
2. `kind_repr (kind_of acc)` が `KArrow (a, ρ)` になり、`same_kind a (kind_of at)` を呼ぶ(elab.ml:908-910)。`at` も `X` なので、相手は `KArrow (a, ρ)` である。
3. `same_kind` は未解決の `a` を相手にリンクする(syntax.ml:496-497)。`a = a → ρ` という循環ができる。この時点では真を返し、エラーにならない。
4. その後に同じカインドを比べるか既定化すると、再帰が終わらない。

Rust の対応箇所は elab.rs:833-850 と mod.rs:834-841 である。

### 1.4 スタックの限度と診断

- Diktor は `Stack_overflow` を `limit_error` で `処理系の限度: 型検査で再帰が深すぎます(スタックオーバーフロー)`(位置なし、終了コード 1)にする(elab.ml:7024-7026、7040、7068、7436)。位置を付けない理由は elab.ml:7021-7023 にある。
- keleut の `guard()` は、スタックの残りが下端を割ると `Fail::Limit` を返す(mod.rs:246-258)。`Fail::Limit` は同じ文面になる(check.rs:266-271)。
- 型検査のスレッドの既定のスタックは 8 GiB で、上限でもある(check.rs:104-109)。`guard()` が残す余裕は `stack_bytes / 8` を 256 KiB〜4 MiB に切ったものである(mod.rs:230-232)。
- `guard()` は残量だけを見る。同じ循環を回っていることは検出しない。

### 1.5 経緯(doc/log/261024-3-record.md:4319-4346)

- M97(フロントエンドその 2、record:4217)の「計画から外れたこと」の 5 にある。
- 型検査の限度を、入れ子の数ではなくスタックの残りの検査にした(record:4319-4324)。
- 既定のスタックを約 1.6 GiB から 8 GiB に上げた。Diktor が検査を終える入力と、Diktor が「occurs check に失敗しました」を出す入力で、keleut が限度の診断を出したからである(record:4328-4330)。
- カインドの循環は変異の試験で見つかった。Diktor も同じ診断で止まるので、`same_kind`、`default_kind`、`show_kind`、引数の個数にも同じ検査を通した(record:4343-4344)。
- Diktor の `codomain` は循環したカインドでは止まらないので、keleut は 2^24 回の上限を置いた(record:4345-4346)。
- この件に専用の V 番号も D 番号も付いていない。同じ項にある番号は V213(`OCAMLRUNPARAM` のブロック、record:4347-4349)だけで、循環とは関係しない。

## 2. 既存の試験で循環に当たるもの

### 2.1 見つかったもの

循環に当たる試験は 1 件だけである。

rustkeleut/crates/keleut-front/tests/types.rs:185-194:

```
fn 循環したカインドは処理系の限度で止まる() {
    let src = "newtype Callback[E] = Callback(() => {} @ E)\nnewtype N2[X] = MkN2(Callback[X[X]])\nlet f2(n: N2[{}]): Int32 = 0\n";
    let (out, code) = check(&[("k.kel", src)], true);
    assert_eq!(code, 1);
    assert_eq!(out, "! 処理系の限度: 型検査で再帰が深すぎます(スタックオーバーフロー)\n");
```

期待は、位置のない限度の診断と終了コード 1 である。

### 2.2 見つからなかったもの

- 同じ名前の自己適用(`X[X]`、`X[X, ...]`)を `grep -P '\b([A-Z]\w*)\[\1[\],\[]'` で、diktor/test、rustkeleut/conformance(corpus を含む)、rustkeleut/crates、doc/sample.kel、doc/LangSpec.md から探した。当たったのは types.rs:187 と、循環でない `List[List[Opaque]]`、`Callback[Callback[E]]`、`Ref[Ref[h, Int32], Int32]`、`Option[Option[Int32]]` だけである(diktor/test/premise.t:338、kinds.t:116、region.t:385、typecheck_m5.t:54)。
- 型検査の限度の文面は、diktor/test では run_exit.t:171、178、197 にだけある。どれも `OCAMLRUNPARAM=l=100k` で深い式を検査する場合である(run_exit.t:163-197)。
- conformance では frontend-depth/typecheck.t:18、26 と frontend-depth/repl.t:68 にだけある。どれも型が大きい入力(`f_i` を 2 回合成する形)である(typecheck.t:9-11、repl.t:57-61)。
- 相互の適用による循環は grep では探せない。上の 2 点から、循環によって限度の診断を出す試験は diktor/test と conformance に無いと判断した(推測を含む。値域の循環は Diktor が終了しないので、あれば `dune runtest` が終わらない)。
- rustkeleut/crates の中で限度の文面を持つのは、check.rs:270、tests/types.rs:192、keleut-cli/tests/run_cmd.rs:998 の 3 か所である。run_cmd.rs:998 は深い木を捨てる試験で、循環とは関係しない。
- rustkeleut/conformance/known-diffs.toml(632 行)に「カインド」「循環」「occurs」「kind」を含む行は無い。

### 2.3 レビューの SIGKILL

`tests/types.rs` の補助関数 `check` は `check_limits(keleut_front::DEFAULT_MAX_NEST, None)` で限度を作る(types.rs:116)。
`--native-stack` に当たる指定が無いので、型検査のスレッドは既定の 8 GiB のスタックで走る(check.rs:109)。
循環の再帰は、`guard()` が失敗するまで、つまり余裕の 4 MiB を残して約 8 GiB を使うまで続く。
スタックは使った分だけ実メモリを使う(check.rs:108)。
レビューの環境で試験のプロセスが SIGKILL になった(doc/log/261210-1-review.md:87、214)のは、この約 8 GiB をカーネルが出せなかったためと考えられる(推測。既定のスタックでは走らせていない)。

## 3. 実測

時間は壁時計で、1 回ずつ測った。

### 3.1 定義域の側の循環(両実装とも限度の診断)

すべて `--no-prelude` の型検査である。
出力は両実装とも `! 処理系の限度: 型検査で再帰が深すぎます(スタックオーバーフロー)`、終了コード 1 だった。
時間は keleut(`--native-stack 16m`)が 0.01〜0.03 秒(初回だけ 0.18〜0.22 秒)、Diktor(OCaml の既定の上限)が 0.95〜1.19 秒である。

| 類型 | 入力 |
|---|---|
| newtype の自己適用 | `newtype N2[X] = MkN2(X[X])` |
| レビューの入力 | `newtype Callback[E] = Callback(() => {} @ E)` / `newtype N2[X] = MkN2(Callback[X[X]])` / `let f2(n: N2[{}]): Int32 = 0` |
| 入れ子、複数の引数 | `newtype N[X] = MkN(X[X[X]])`、`newtype N[X] = MkN(X[X, X])` |
| レコードの中 | `newtype N[X] = MkN({a: X[X]})` |
| 相互の適用 | `newtype M[F, G] = MkM(F[G], G[F])`、`let f[X, Y](x: X[Y], y: Y[X]): Int32 = 0` |
| 別の宣言を経由(前後どちらの順でも) | `newtype B[F, G] = MkB(F[G])` / `newtype C[X] = MkC(B[X, X])` |
| 別の newtype の中の自己適用 | `newtype A[X] = MkA(B[X])` / `newtype B[Y] = MkB(Y[Y])` |
| 型エイリアス | `type A[X] = X[X]`(使わなくても同じ) |
| let の型パラメータ | `let f[X](x: X[X]): Int32 = 0` |
| 局所の let | `let g(u: Int32): Int32 = { let f[X](x: X[X]): Int32 = 0; 1 }`(`--type-check` では先に `_ : {}` が出る) |
| クラスのメソッドの型パラメータ | `type class C[T] { val m[X]: (T, X[X]) => Int32 }` |
| インスタンスのメソッドの型パラメータ | `type instance C[Int32] { let m[Y](a, b: Y[Y]) = 0 }` |
| extern の型パラメータ | `extern "prim" let foo[X](x: X[X]): Int32` |
| module の中 | `module M { pub newtype N[X] = MkN(X[X]) }` |

循環にならない形も確かめた。

- `newtype H[F[_]] = MkH(F[F])`: 両実装とも `! v11.kel:1:23: 型エラー: 型引数のカインドが一致しません: Type を期待しましたが F は [_] Type です`(1)。`[_]` でカインドが先に決まるからである。
- `newtype P[F, A] = MkP(F[A])` / `let f[X](x: P[X, X]): Int32 = 0`: 両実装とも `! v19.kel:2:13: 型エラー: 型構成子 P の第2引数のカインドが一致しません: Type を期待しましたが ς1 は [_] Type です`(1)。前の宣言のカインドは既定化が済んでいるからである。
- `type class K[F[_]] { val m[X]: (F[X], X[X]) => Int32 }`: 両実装とも `! w08.kel:2:20: 型エラー: 型構成子ではない型に型引数が適用されています`(1)。
- `newtype N[X, Y] = MkN(X[Y[X]])`: 両実装とも受理する(0)。
- インスタンスの頭部には `_` しか書けない(`インスタンスの対象の型の型引数は _ だけです`)ので、頭部では循環を作れない。
- クラスパラメータは `KStar` か `k_arrow` に固定される(elab.ml:5038)ので、クラスパラメータでは循環を作れない。
- effect 宣言は型パラメータを持てない(`effect 宣言に型パラメータは書けません`)。

実行、KIR の書き出し、REPL でも同じ診断になる。

- `keleut run --native-stack 16m run.kel`(`echoln("before")` / `newtype N[X] = MkN(X[X])` / `echoln("after")`): 標準出力は空、標準エラーに限度の診断、終了コード 1、0.02 秒。`keleut emit-kir` も同じ。
- `diktor run.kel`(構文木の評価器): 同じ診断、終了コード 1、1.14 秒。型検査の段で止まるので、実行は始まらない。`before` は出ない。
- `keleut repl --native-stack 16m` と `diktor --repl` に `let y = 1` / `newtype N[X] = MkN(X[X])` / `echoln(show(y))` を与えると、どちらも `y : Int32 = 1`、限度の診断、`1` を出して 0 で終わる。
- `OCAMLRUNPARAM=l=100k diktor --type-check --no-prelude v01.kel` は同じ診断を 0.01 秒で出す。Diktor の 1 秒は、OCaml の既定のスタックの上限まで再帰する時間である。

### 3.2 値域の側の循環(Diktor が終了しない)

| 入力 | keleut(16m) | Diktor |
|---|---|---|
| `newtype Q[F, G] = MkQ(Q[F[G], G])` | 限度の診断、1、0.02 秒 | 出力なし、`timeout 20` で 124 |
| `newtype Q[F, G] = MkQ(R[F[G], G])` / `newtype R[F, G] = MkR(Q[F, G], F[G])` | 同上 | 124 |
| `let f[X, Y, Z](p: Z[X], q: Z[X[Y]]): Int32 = 0` | 同上 | `timeout 5` で 124 |
| `type T[F, G] = (T[F[G], G], Int32)` | 同上 | `timeout 5` で 124 |

- `OCAMLRUNPARAM=l=100k` を付けても Diktor は終了しなかった(`timeout 5` で 124)。`ulimit -v 4000000` の下でも止まらなかった。スタックもメモリも増えない無限ループである。
- `--type-check` でも、実行(オプションなし)でも、`--repl` でも終了しない。REPL は `y : Int32 = 1` を出した後で止まる。
- 原因は末尾位置の再帰と考えられる(推測)。`F[G]` の結果のカインド ρ が `F` のカインド `g → ρ` 自身と単一化されると、`ρ = g → ρ` になる。`same_kind` の `&&` の右(syntax.ml:494)、`default_kind` の 2 つ目の呼び出し(syntax.ml:505-507)、`codomain`(elab.ml:6253、6272)はどれも末尾位置で値域をたどるので、スタックを使わずに回り続ける。3 つ目の入力は let なので、`codomain`(パス 1b の後処理)だけが原因ではない。どの関数で回っているかは実測で区別していない。
- この入力では、keleut(終了コード 1)と Diktor(終了しない)の結果がいま食い違っている。known-diffs.toml に項目は無い。

### 3.3 循環しないが共有の多いカインド

`newtype N[F0, ..., Fn] = Mk(F1[F0, F0], F2[F1, F1], ..., Fn[Fn-1, Fn-1])` は循環しないが、カインドを木として展開すると大きさが 2^n になる。

| n | keleut(16m) | Diktor |
|---|---|---|
| 16 | 0.03 秒 | 0.01 秒 |
| 20 | 0.23 秒 | 0.15 秒 |
| 23 | 1.96 秒 | 1.13 秒 |

いまの走査(`same_kind`、`default_kind`)は、共有されたカインドを木としてたどるので、既に指数時間である。

### 3.4 型の occurs check の診断(そろえる相手)

`let f = fn(x) => x(x)` は、両実装とも `! occ.kel:1:18: 型エラー: occurs check に失敗しました(無限型が発生します)`(1)である。
投げているのは unify.ml:202 と unify.rs:107 で、位置は `at_node` が最も内側のノードの位置を付ける(elab.ml:176-183、mod.rs:213-216)。
diktor/test では region.t:390 がこの文面を期待している。

## 4. 直し方の案 (b)

### 案 A: `same_kind` が循環を見つけたら型エラーを投げる(推奨)

`same_kind` の変数の分岐で、リンクを書く前に、変数が相手のカインドに現れるかを調べる。
現れたら、型の occurs check と同じ形で `type_error` を投げる。

```
let rec kind_occurs r k =
  match kind_repr k with
  | KVar r' -> r' == r
  | KArrow (a, b) -> kind_occurs r a || kind_occurs r b
  | KStar | KRow -> false
```

- 変わるファイル: diktor/lib/syntax.ml(§1.6 の解説の本文、`same_kind`)。`type_error` は aux.ml:94-96 にあり、syntax.ml は 109 行で `open Aux` しているので、`Type` モジュールの中から使える見込みである(構築では確かめていない)。rustkeleut/crates/keleut-front/src/types/mod.rs(`same_kind` と、mod.rs:821-822 のコメント)。
- 文面の案: `カインドの occurs check に失敗しました(無限カインドが発生します)`。unify.ml:202 の `occurs check に失敗しました(無限型が発生します)` に形をそろえた。
- 位置: `at_node` が付ける、最も内側のノードの位置になる。`X[X]` を直接書いた場合は、その適用の先頭になる見込みである(推測。同じ分岐の既存のエラーが `v11.kel:1:23` を指すことからの類推で、構築して確かめてはいない)。型構成子を経由する場合(`B[X, X]`)は、その型構成子の適用の先頭になる見込みである(同じく `v19.kel:2:13` からの類推)。
- 利点: `same_kind` の呼び出し元を変えなくてよい。文面が呼び出し元によらず 1 つになる。
- 試しの精緻化との関係: `speculate_newtype` と `speculate_alias` は型エラーを捨てる(elab.ml:4728-4730、4755、decl.rs:33-38、85-117)。捨てた後も、`drop_arrows` が決めた `κ = a → ρ` は残り、`a` は未解決のまま残る。パス 1b が同じ本体をもう一度精緻化し、同じ箇所で同じエラーを投げる(推測。コードの読みによる)。ただし、試しの精緻化と 1b の間に別の宣言が `a` を決めると、1b では occurs check ではなく通常の不一致(`型引数のカインドが一致しません: Type を期待しましたが …`)になりうる。どちらになっても、両実装は同じ順で同じ処理をするので、結果は一致する見込みである。
- 型エラーを包み直す箇所(`注釈された返り値型を満たしません(…)` elab.ml:3824 など)では、型の occurs check と同じく、文面が括弧の中に入る。単一化(`bind`、unify.ml:509)の中でカインドの循環が起こる入力は作れなかった。起こりえないとは示していない。

### 案 B: `same_kind` が偽を返す

循環を見つけたら、リンクを書かずに偽を返す。
呼び出し元の既存の不一致の文面が出る。

- 変わるファイル: syntax.ml と mod.rs の `same_kind` だけ。
- 欠点: `X[X]` では elab.ml:912-913 の文面が出て、期待したカインドとして未解決の変数を表示する。`show_kind` は未解決の変数を `?k` と番号で表示する(syntax.ml:519、mod.rs:882-884)。その番号はプレリュードの行数で変わるので、文面に出さない方針である(elab.ml:791-793)。`型引数のカインドが一致しません: ?kN を期待しましたが X は [_] Type です` という、不安定で読みにくい文面になる(推測。構築して確かめてはいない)。elab.ml:1255-1257 の文面も、`show_kind pk` で同じことが起こりうる。
- 採るなら、未解決のカインドを表示しうる呼び出し元を個別に直す必要がある。

### 案 C: 循環を表す専用の失敗を返し、呼び出し元が文面を決める

`same_kind` の返り値を 3 値にするか、専用の例外を投げて、呼び出し元が「型パラメータ X を X 自身に適用しています」のような利用者向けの文面を作る。

- 変わるファイル: syntax.ml、unify.ml、elab.ml の `same_kind` の呼び出し元すべて(下の表)と、Rust の対応箇所。
- 利点: 診断が分かりやすい。
- 欠点: 変更が広い。相互の適用や別の宣言を経由する形では、「何を何に適用したか」を 1 つの文面で言えない。

### `same_kind` の呼び出し元

相手が `KRow` か `KStar` の定数なら、occurs check は失敗しない。

| Diktor | RustKeleut | 相手 | 偽のとき |
|---|---|---|---|
| unify.ml:438 | unify.rs:248 | 型のカインド | `クラス … は … のクラスですが、…` |
| unify.ml:509 | unify.rs:395 | 型のカインド | `カインドが一致しません: …` |
| unify.ml:613、618 | unify.rs:447、454 | `KRow` | (判定) |
| elab.ml:805 | elab.rs:709 | `KStar` | `kind_error` |
| elab.ml:910 | elab.rs:840 | 型引数のカインド | `型引数のカインドが一致しません: …`(期待の側を `show_kind` する) |
| elab.ml:1044、1089 | elab.rs:917、1006 | `KRow` | (判定) |
| elab.ml:1250 | elab.rs:1108 | 型引数のカインド | elab.ml:1255-1257 の文面(期待の側を `show_kind` する) |
| elab.ml:1602、1655 | elab.rs:1338、1408 | `KRow` | 行のエラー |
| elab.ml:5298 | decl.rs:452 | 新しい変数か `k_arrow` | インスタンスの束縛子のエラー |
| elab.ml:5304 | decl.rs:468 | 頭部のカインド | `インスタンスの対象の型 … のカインドが … と一致しません` |

循環が起こりうるのは、相手が定数でない 6 組である。
実測で循環を作れたのは、elab.ml:910 と elab.ml:1250 を通る形だけだった。

### 両実装で同じ診断になる条件

1. 文面が 1 字まで同じであること。
2. 検査を `same_kind` の中の、リンクを書く直前に置くこと。Rust は mod.rs:834-841 の 2 つの分岐の両方に置く。
3. 循環の検出は引数の順序によらない。変数どうしなら検査は要らず、変数と矢印なら、どちらが左でも同じ変数を同じ矢印の中で探す。変数どうしのリンクの向きは、いまも両実装で同じである(左を右へ。syntax.ml:496、mod.rs:834-836)。
4. 矢印どうしの比較は、定義域を先に、値域を後に比べ、定義域が偽なら値域を比べない(syntax.ml:494、mod.rs:831)。この順はいまも同じである。
5. 位置は `at_node` と `at` が付ける。同じ分岐の既存の診断は、いまも両実装で同じ位置を出している(3.1 節の `1:23`、`2:13`、`2:20`)。

### 検査の計算量

- 1 回の検査は、相手のカインドを木としてたどる。大きさは、その宣言のグループの中の型の適用の数で抑えられる。通常は数個である。
- 経路の圧縮はある(syntax.ml:478-483)。レベルは無いので、型の `occurs_adjust` のようなレベルの調整は要らない。
- 共有の多いカインド(3.3 節)では、検査も木の大きさに比例し、指数時間になる。ただし、いまの `default_kind` と `same_kind` が既に同じ桁の時間を使っているので、桁は変わらない。訪問済みの印(`k_id` の集合)を付ければ線形にできるが、ほかの走査が指数のままなので、検査だけを直す意味は小さい。

## 5. 直すと変わるもの (c)

### 診断

- 3.1 節の入力: 位置のない `処理系の限度: 型検査で再帰が深すぎます(スタックオーバーフロー)` から、位置の付いた `型エラー` に変わる。終了コードは 1 のままである。
- 3.2 節の入力: Diktor は終了しない状態から型エラー(1)に変わる。keleut は限度の診断から型エラーに変わる。
- 時間: Diktor の約 1 秒と、keleut の既定のスタックでの約 8 GiB の使用(推測)が無くなる。
- いま受理されているプログラムで、拒否に変わるものは無い見込みである(推測)。循環したカインドは、宣言の終わりの `default_kind`(elab.ml:3635、5073、6240-6243、6267)が必ずたどるので、循環を作って受理される道筋が見当たらない。
- いま別の型エラーで拒否されているプログラムのうち、そのエラーより前に循環を作っているものは、報告されるエラーが occurs check に変わりうる。

### 期待出力と試験

| 対象 | 変更 |
|---|---|
| rustkeleut/crates/keleut-front/tests/types.rs:185-194 | 試験の名前と期待出力を変える。既定のスタックで走っても、すぐに終わるようになる |
| diktor/test/*.t | 既存の期待出力は変わらない見込み(2.2 節) |
| rustkeleut/conformance(corpus、frontend-depth を含む) | 既存の期待出力は変わらない見込み(2.2 節) |
| rustkeleut/crates/keleut-cli/tests/run_cmd.rs:998 | 変わらない |
| rustkeleut/conformance/known-diffs.toml | 関係する項目なし。足す項目もなし |

### コードのコメントと文書

| 対象 | 変更 |
|---|---|
| diktor/lib/syntax.ml:413-458(§1.6 の解説) | `same_kind` が循環を検査することを書く。litcheck と litwrap の規約に従う |
| diktor/lib/syntax.ml:490 | `same_kind` の直前のコメント |
| rustkeleut/crates/keleut-front/src/types/mod.rs:819-822 | 「occurs check をしないので循環することがある」を直す |
| rustkeleut/crates/keleut-front/src/types/decl.rs:1220-1223 | 「循環したカインドでは終了しない」を直す。2^24 の上限を残すかどうかは (e) |
| doc/LangSpec.md:153-160(§3.2) | 規則を足すなら、ここに「カインドが有限に決まらない宣言はエラーになる」という 1 文を足す。いまは循環についての記述が無い |
| doc/sample.kel:246-250 | LangSpec に足すなら、対応する注釈を足す。足したら diktor/test/sample/README.md の手順で同期する |
| doc/IRSpec.md、rustkeleut/doc/lir.md、AGENTS.md | 該当する記述なし(grep で「occurs」「循環」と「カインド」の組、「型検査で再帰」が 0 件) |

## 6. 足すべき試験 (d)

1. diktor/test/kinds.t に、循環の類型ごとのブロックを足す。候補は 3.1 節と 3.2 節の入力である。少なくとも次を入れる。
   - `newtype N[X] = MkN(X[X])`
   - `let f[X](x: X[X]): Int32 = 0`
   - 相互の適用 `newtype M[F, G] = MkM(F[G], G[F])`
   - 別の宣言を経由する形を、前後の両方の順で
   - 型エイリアス、クラスのメソッド、インスタンスのメソッド、extern、局所の let、module の中
   - 値域の側の循環 4 件(いま Diktor が終了しない入力)
   - REPL(拒否した後、続く入力を処理すること)
   - 実行(オプションなし)で、初期化を始めずに 1 で終わること
2. 循環にならない隣の形(`X[Y[X]]` の受理、`H[F[_]] = MkH(F[F])` の通常の不一致)を、回帰の試験として足す。
3. kinds.t に足したら、`kconform extract-corpus` で conformance/corpus を作り直す。corpus の全プログラムを Diktor と比べる試験(`KELEUT_FRONT_DIKTOR` の `cargo test -p keleut-front`、kconform の `kf` と `kr-*` の組)が、両実装の診断の一致を確かめる。
4. tests/types.rs の試験を、新しい診断を期待するものに直す。値域の側の循環を 1 件足す。
5. 試しの精緻化と 1b の間に別の宣言がカインドを決める形(4 節の案 A)を 1 件入れる。両実装の一致を確かめるためである。
6. 期待出力の更新は、実装の変更と別のコミットにする(AGENTS.md の Testing Guidelines)。

## 7. 判断が分かれる点 (e)

1. 文面。型の occurs check にそろえた `カインドの occurs check に失敗しました(無限カインドが発生します)` にするか、利用者向けの言い方(たとえば `型パラメータのカインドが決まりません(自分自身を含むカインドになります)`)にするか。用語の対応表(rk-wf/ja-audit/glossary.md:588)は「occurs check」を英語のまま使う語に挙げている。「無限カインド」は対応表に無い。
2. 案 A(投げる)、案 B(偽を返す)、案 C(呼び出し元で文面を作る)のどれにするか。
3. LangSpec §3.2 と sample.kel に規則を足すか。足さなければ、仕様の外の実装の診断として扱う。
4. 直した後、keleut のカインドの関数の `guard()`(mod.rs:824、849、866)と `codomain_is_row` の 2^24 の上限(decl.rs:1226)を残すか。残せば防御になるが、届かないコードになる。
5. 型検査の既定のスタック 8 GiB(check.rs:109)を、この件の範囲で見直すか。循環が無くなっても、正当だが型が大きい入力では 8 GiB まで使いうる(record:4328-4333)。レビュー 1.3 の後半はこの点も指している(review:99)。
6. 共有の多いカインドの指数時間(3.3 節)を、この件で扱うか。既存のふるまいで、レビューは指摘していない。
7. 値域の側の循環で Diktor が終了しないことを、台帳に V 番号で記録するか。

## 8. 危険と落とし穴 (f)

1. **循環の入力を既定のスタックで走らせない。** keleut は約 8 GiB を使い切るまで再帰する(推測)。直す前の版で試すときは、必ず `--native-stack 16m` を付ける。`cargo test -p keleut-front` は types.rs:185 の試験を既定のスタックで走らせるので、直す前の版では重い。
2. **値域の側の循環は、直す前の Diktor では終了しない。** 試験を先に kinds.t に足して `dune runtest` を走らせると、止まらない。実装を先に直すか、`timeout` を付ける。kconform の `dk` の組も同じである。
3. 検査は、リンクを書く 2 つの分岐の両方に要る。Rust は分岐が 2 つに分かれている(mod.rs:834-841)。片方だけに置くと、引数の順序で結果が変わる。
4. 検査は `kind_repr` を通してたどる。経路の圧縮は `set_klink` を通るので、`trailing` の間は記録が増える(syntax.ml:466-470、481)。害は無いが、検査が書き込みをすることになる。
5. 試しの精緻化が型エラーを捨てるので、「最初に循環を見つけた箇所」と「報告する箇所」が違う。4 節の案 A に書いたとおり、間に別の宣言がカインドを決めると、報告が通常の不一致に変わりうる。両実装の一致は、試験で確かめる必要がある。
6. Diktor の `same_kind` は syntax.ml の `Type` モジュール(syntax.ml:196-761)にある。`type_error`(aux.ml:96)は `open Aux`(syntax.ml:109)で見えるが、syntax.ml の中でこれまで型エラーを投げていたかは確かめていない。
7. syntax.ml の解説を書き換えたら、`python3 tools/litcheck.py` を通す。コードも変わるので、「コメントだけの変更」の検査(コードのトークンが HEAD と一致すること)は、そのままでは使えない。
8. `?k` の番号を診断に出さない(elab.ml:791-793)。案 B と案 C では、未解決のカインドを表示する箇所に注意する。
9. diktor の変更は、diktor の中でコミットしてから、親でサブモジュールの版を進める。sample.kel を変えるなら、diktor/test/sample の同期を同じ流れで行う。
10. この報告の「見込み」「推測」と書いた点(位置、1b での再検出、案 B の文面)は、構築していないので確かめていない。実装のときに最初に確かめる。
