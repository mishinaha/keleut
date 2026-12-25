# Keleut 言語仕様と実装のレビュー

2026年12月26日　[ja/bleeding の 0171a886](https://github.com/mishinaha/keleut/commit/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77)　[Diktor 8802530](https://github.com/mishinaha/diktor/commit/880253010e68d9ad1765e3036cb396424eba322c)

## 総評

Keleut の設計がいちばんよくわかるのは、ある関数が内部で何をしてもよいかと、呼び出し側に何を要求するかを、別々に考えられるところだ。たとえば可変参照を使って集計し、不適切な入力を見つけたときの処置だけを呼び出し側に委ねられる。このとき関数の型に残るのは、呼び出し側に委ねた操作だけである。[README の sum_positive](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/README.md#L30-L72) は、この言語の紹介としてよくできている。

私の評価では、研究用の言語処理系としては、何を保証するか、どう確かめるかの両方がよく書けている。一方、利用者が長期にわたってコードを書き換える道具としては、まだ推論の経緯を知っていなければ予測できないことが多い。とくに、ある式に名前を付ける、型を表示して注釈に写す、引数を作る式を関数で包む、という日常的な操作で差が出る。

実装上、最も重い問題は、継続を戻すためのメモリ確保に失敗したとき、実行中の `finally_` の後始末が消えることだ。これは、以下で論じる型推論の設計上の得失と区別して扱う必要がある。

## 1　再開に失敗したとき、誰が後始末を引き受けるのか

### RustKeleut のインタプリタで確認した不具合

次の例で `descend` は非末尾の呼び出しを重ね、最深部で `finally_` を通して操作を起こす。`prep` は、継続を退避した後で一時的に配列を確保する。深さと配列の大きさは、再開時のスタック再確保を観察するために選んだ。

```keleut
effect Ask = { ask: () => Int32 }
let rec descend(n: Int32): Int32 =
  if n == 0 then finally_(fn() => echoln("closed"), fn() => perform ask())
  else 1 + descend(n - 1)
let prep() = run h { let a = MutableArray.new(200000, 0); MutableArray.length(a) > 0 }
let result = descend(50000) handle {
  case ask() => if prep() then resume(0) else 1 + resume(0)
  case cancel => echoln("cancel")
}
echoln(show(result))
```

通常は `closed`、`50000` の順に出力し、終了コードは 0 になる。選ばれる枝の `resume(0)` を `0 + resume(0)` としても同じだ。ところが、処理系自身が備える確保失敗試験を使うと、二つの実行結果が分かれる。

```sh
KELEUT_TEST_ALLOC_FAIL=exec:resume:hard:0 keleut run --backend interp cleanup/mixed-tail.kel
KELEUT_TEST_ALLOC_FAIL=exec:resume:hard:0 keleut run --backend interp cleanup/nontail.kel
```

- 末尾の `resume(0)` では標準出力が空になった。`closed` も `cancel` も出ない。
- 非末尾の `0 + resume(0)` では `closed`、`cancel` の順に出た。
- どちらも標準エラーに狙った確保の失敗とメモリ不足を報告し、終了コード 3 で終わった。OS による強制終了は起きていない。

再開用の確保を初回、2 回目、3 回目から失敗させ、通常設定、`--gc-stress`、`--no-yield-prune` の各設定で比較した。9 条件すべてで差が出た。対照として、`resume` の引数を評価中に `__panic` を起こした場合は両方の後始末が走った。さらに、両方の枝が末尾再開だけなら、この例で指定した再確保を通らず正常に終了した。最後のケースでは故障を注入できていない。

ここで最も重要なのは、実際には選ばれない `else 1 + resume(0)` である。この一節のため、操作節全体は継続を退避する G に分類される。その中で、実際に選ばれるのは末尾再開の経路だ。すべての再開が末尾の T とも、実際に非末尾で再開する G とも異なる。[KIR §9.2](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/IRSpec.md#L766-L784)

### 仕様とコードから読める原因

[言語仕様 §13.6](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1813-L1822) と [§15.5](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L2265-L2271) は、まだ再開していない計算を捨てる場合の巻き戻しを定めている。[§16.5](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L2440-L2459) の `finally_` は、この規則を利用している。ここでは実行時エラーとして制御が戻り、[LIR §16.4](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/doc/lir.md#L1306-L1315) は、復元に失敗した継続を未使用のまま残し、そこへエラーを注入する経路を明記している。

1. [G の末尾再開](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-lir/src/effect.rs#L440-L474) では、節を呼び出したフレームを `$rt_handle` への末尾呼び出しで置き換える。非末尾の場合は [通常の呼び出し](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-lir/src/effect.rs#L132-L152) が残る。
2. [cont_resume](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-interp/src/interp.rs#L1783-L1827) は、すべてのフレームを配置し終えてから `used` を立てる。配置中の `stack.place(...)?` が失敗すれば、継続は未使用のままだ。
3. [エラーを受けた実行ループ](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-interp/src/interp.rs#L2107-L2121) は [呼び出し元から巻き戻す](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-interp/src/interp.rs#L795-L806)。末尾経路では、未使用の継続を見つけてそこへエラーを注入する役目のフレームが、すでに消えている。

この説明は実測とコードを照合した原因の推定である。Diktor と RustKeleut が書き出した KIR は、この四つの例のそれぞれでバイト単位に一致した。Diktor が書いた KIR を Rust インタプリタで実行しても起きるので、フロントエンドより後ろに切り分けられる。

修正の条件は、復元が完了するまで、失敗時にその継続を巻き戻す責任の所在が一意に決まっていることだ。末尾再開では、置き換えた先のフレームにその責任を引き継がせる設計が考えられる。単に通常呼び出しに変えると、[末尾再開の空間保証](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1797-L1800) が失われうる。[既存の障害注入試験](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-cli/tests/oom_cmd.rs#L601-L653) に、節全体の分類と実際に通った枝が異なる場合を加える価値が高い。

## 2　小さなソースが巨大な型検査になる

### 両処理系で測定した性能上の問題

```keleut
type Duo[A] = (A,A)
type Shape = Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Duo[Int32]]]]]]]]]]]]]]]]]]
let sample(): Unit = { let id(x: Shape): Shape = x; () }
```

ファイルは改行を含めて 186 バイトである。`sample` を呼んでいない。`Shape` の値を一つも作っていない。表示される型は `sample : () => {}` だけだ。それでも、型引数を二つの位置で繰り返し使う費用は大きい。

同じマシンで各条件を 7 回、順を混ぜて新しいプロセスで測った。起動時間を含む壁時計時間の中央値で、Rust は `keleut check --quiet`、Diktor は `diktor --type-check` である。

- 12、14、16、18 段の順に、Rust は 6.77、18.49、58.54、231.22 ミリ秒、Diktor は 8.86、15.52、53.32、180.82 ミリ秒だった。
- 二番目の `A` を `Int32` に替えた `type Duo[A] = (A,Int32)` は、18 段で Rust 3.79、Diktor 5.11 ミリ秒だった。入れ子の深さと別名適用の数は同じである。
- 二か所とも `A` のまま、局所関数を `let discard(x: Shape): Unit = ()` に替えると、18 段で Rust 57.10、Diktor 44.05 ミリ秒になった。

完全に展開した型には 18 段で 262,144 個の `Int32` が現れる。同じ部分型を共有すれば、各段に必要な情報はわずかである。ここで検査したいのは「この二つの型は同じか」であり、全要素の列挙は求めていない。

Rust の [別名の展開](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/elab.rs#L1772-L1805) は引数を局所環境に入れる。ところが [具体化](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/unify.rs#L1073-L1139) で記録しているのは一般化した変数の置換であり、同じ複合型への二度目の訪問でも枝を組み直す。[一般化](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/unify.rs#L837-L879) も各枝をたどる。[Diktor の具体化](https://github.com/mishinaha/diktor/blob/880253010e68d9ad1765e3036cb396424eba322c/lib/unify.ml#L1472-L1504) にも同じ構造がある。

実測は共有部分の反復に敏感であることを示す。各関数が時間の何割を占めるかは未測定だ。対策の第一候補は、一度の具体化の中だけで、入力の型ノードから変換済みノードへの対応を覚えることだ。一般化、出現検査、型の比較もそれぞれ訪問数を測り、比較では型の対を単位とする。単一化で型変数の状態が変わる以上、検査全体での無条件な再利用は避けたい。回帰試験は壁時計時間に加え、ノードの訪問数と生成数を基準にできる。

## 3　エフェクト行の利点と、型表示から読み取れないこと

### 局所状態と処理の委譲

次の関数は、二つのリージョンに一つずつ参照を持つ。内側の `run k` の中で `Ref.get(a) + Ref.get(b)` と直接書くと、両処理系とも拒否する。`Ref.get` が要求する `Heap` は、同じラベルのうち最も左のものに対応するからだ。[§14.1](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1946-L1963)

```keleut
effect ReadOuter = { read: () => Int32 }
let count(): Int32 @ {} = run h {
  let a = Ref.new(10)
  (run k {
    let b = Ref.new(32)
    perform ReadOuter.read() + Ref.get(b)
  }) handle {
    case ReadOuter.read() => resume(Ref.get(a))
  }
}
echoln(show(count()))
```

この形なら、内側は「外の数が一つ欲しい」とだけ表明する。`a` を読める場所でその操作を引き受け、整数を渡して再開する。Diktor と RustKeleut はともに `count : () => Int32 @ {}` と判定し、結果は 42 だった。参照を読むクロージャを `run` の外に返そうとする対照例も両方で拒否した。

これは Keleut の設計がよく働く例だ。制限の代価もわかる。外の参照が一つ必要になっただけで、局所関数を切り出す以上の作業が生じる。とくにユーザ定義エフェクトには型パラメータがなく、この `ReadOuter` を型を問わない読み出しとして直接定義することはできない。[§13.1](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1512-L1524)

### 同じ型表示から異なる予測が必要になる

```keleut
let relay[A](x: A): A = x
let f = relay(fn() => ())
let silent(): Unit @ {} = f()
let logged(): Unit @ Console = { echoln("called"); f() }
silent()
logged()
```

この順で通る。`logged` を `silent` より先に定義すると、両処理系で `silent` が型エラーになる。ところが、二行目を `let f = fn() => ()` に替えると、どちらの順でも通る。いずれも、二行目で出力される型は `f : () => {}` だ。矢印の右の `{}` は返り値の `Unit` である。

呼び出しから得た `f` は一般化されず、未決の行を初回の使用で決める。初回が `silent` なら空の行になり、以後は使用時に開くことができる。初回が `logged` なら `Console` が含まれ、以後はそれを要求する。一方、無名関数を直接束縛した `f` では行変数を一般化できる。`let f: () => Unit @ {} = relay(fn() => ())` と明示した対照例も通った。

この挙動は [§6.2](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L704-L716) と [§13.2](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1626-L1640) に沿う。問題は、[表示規則](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1554-L1568) と [その実装](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/show.rs#L367-L381) が、その差をちょうど必要な位置で消していることにある。

型表示には二つの用途がある。推論を説明する表示では、一般化した行、ほかの使用と共有する未決の行、閉じた空の行を区別したい。ソースへ書き戻す表示では、その位置で有効な型パラメータ宣言と名前が要る。たとえば `from "./lib" import A.T` で宣言を取り込むと、`v : A.T` と表示されても `let v: A.T = X` は拒否され、`let v: T = X` が通る。[`import` が導入する名前](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L2162-L2170) は `T` だからだ。書き戻せないときはその理由を出す方がよい。

### 順序で整数の符号が変わる場合

[§18.2 が明記する既知の例](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L2591-L2600) も三経路で再現した。

```keleut
let rec g[T](x: T): T = x
and f(w, v) = { g(w); g(v) }
echoln(show(f(1i64, 2147483647) + 1))
```

この順では `f : (A, B) => B` となり、結果は −2147483648。`f` を先に書くと `f : (A, A) => A` となり、結果は 2147483648 である。先にある `f` から見ると、行の注釈を省いた `g` はまだ単相であり、`w` と `v` の型が結び付く。`g` に `@ {}` を一つ加えると、その二つの型を別々に決められ、どちらも −2147483648 になる。[§6.3](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L766-L781) ・ [再帰群の精緻化](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/elab_bind.rs#L487-L526)

この群には実際の循環が一つもない。設計を変更するなら、参照関係を調べ、互いに到達できる関数の集まりである強連結成分ごとに型を決める案が有力だ。成分内では完全な署名を持つものだけを多相参照し、成分間では推論の済んだ型を使う。制約の解決や数値の既定化も伴うので、互換性を評価すべき言語変更である。現在の仕様のままなら、順序で型が結び付いた場所を指摘する診断に価値がある。

## 4　正格評価を守る書き換え

[§13.2](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1626-L1630) は、閉じた行の関数を別の行の文脈に渡す方法として、無名関数で包む方法と、いったん名前を付ける方法を挙げている。二つの違いは、作った関数を二度使えばわかる。

```keleut
newtype Box(() => Unit @ Console)
let mk(): (() => Unit @ {}) @ Console = { echoln("build"); fn() => () }
let b = Box(mk())
echoln("use")
b match { case Box(f) => { f(); f() } }
```

両処理系は `Box(mk())` を拒否する。コンストラクタの引数に置いた呼び出しの結果には、この場で行を開く規則が適用されないからだ。そこで三行目だけを変更する。

- `let b = { let g = mk(); Box(g) }` では `build → use` と出る。
- `let b = Box(fn() => mk()())` では `use → build → build` と出る。

後者では、`mk()` の実行を関数が呼ばれる時点まで遅らせ、呼び出しのたびにそれを作り直す。どちらの書き換えも型検査に通る。元の式は拒否されているので、ここで比較したのは受理された二形の実行結果である。[§5.1 の正格評価](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L424-L434) に自然に対応する修正は、元の評価位置で一度だけ束縛する前者である。コーディングエージェントに修正を任せる場合も、この区別が必要だ。

この例では `@` を両側に書いているのに、診断は `@` の省略について説明する。さらに、次の例は単にフィールド `g` が足りない。

```keleut
newtype R = R({f: () => Int32, g: Int32})
let x = R({f = fn() => 1})
```

この場合にも、行変数を型パラメータにするよう補足が出た。Rust 側の [row_failure](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/elab.rs#L135-L144) は、整形した日本語に「ラベル 」などが含まれるかを調べ、[コンストラクタの検査](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/elab.rs#L2859-L2876) は型のどこかに閉じた矢印があるかを使っている。Diktor には [この出力を期待する試験](https://github.com/mishinaha/diktor/blob/880253010e68d9ad1765e3036cb396424eba322c/test/ctor_field_row.t#L132-L138) もある。

同じ行の演算を共有しても、失敗がレコード、ヴァリアント、エフェクトのどの行で起きたかは重要だ。単一化が失敗の種類、型の中の位置、期待した行、実際の行を返せば、説明の選択はその情報に基づいて行える。文言の変更が診断の分岐まで変えてしまう構造も避けられる。

## 5　両処理系が一致している、小さな仕様のずれ

[§6.2 の 708 行](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L704-L711) は、トップレベルに構文上の値を式文として置いた場合にも一般化すると述べる。ところが、両 REPL で同じ式を評価し、次に型だけを尋ねると、次のようになる。

```text
fn(x) => x
_ : (_A) => _A = <fn>

:type fn(x) => x
(A) => A
```

ファイルの型検査でも前者の型が表示される。[`decl.rs`](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/decl.rs#L1405-L1435) と [Diktor の `elab.ml`](https://github.com/mishinaha/diktor/blob/880253010e68d9ad1765e3036cb396424eba322c/lib/elab.ml#L6850-L6873) は、未解決のクラス制約付き変数のある値に限って一般化する。[`:type` の処理](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/types/session.rs#L769-L795) にはこの条件がない。[既存試験](https://github.com/mishinaha/diktor/blob/880253010e68d9ad1765e3036cb396424eba322c/test/show_names.t#L290-L306) も `_A` の表示を固定している。

式文は後で使える名前を残さないので、この例の実害は型を学ぶ際の混乱に限られる。通常の `let id = fn(x) => x` の多相性に問題があるという証拠でもない。他方、仕様と実装のどちらを直すかを決めるには十分な差である。私は、仕様の文と `:type` にそろえる方を採る。制約付きの値をいつ評価するかは [§6.4](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L832-L850) の別の規則なので、分けて試験する必要がある。

## 6　言語全体の見通し

### 共有する抽象と、利用者の語彙

レコードで最も魅力があるのは、重複ラベルを型を保ったまま利用できることだ。`let p = {x = 1 extends {x = "str"}}` で `p.x` は整数 1、`(p \ x).x` は文字列 `"str"` になる。これを `_item` に適用するとタプルが得られる。行から一つのエフェクトを引き受ける `handle` と `run` にも、同じラベルのうち外側の一つを扱う発想がある。[§7–8](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L946-L1016) ・ [§13.4](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1694-L1700)

ただし [構造的ヴァリアント](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1040-L1048) では、同じラベルの二番目のケースを構築できない。しかも [構造的な Eq](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1478-L1490) はそのペイロードにも辞書を要求する。レコードには内側の値を取り出す演算があるが、ヴァリアントにはそれに対応する操作がない。表示する型とエラーの説明には、この違いを出したい。ソース上で明示的に書いた重複ケースと、汎用的な行の合成を経て生じた重複は、診断の有用性も異なる。

関数の末尾ブロック、`with`、`finally_` の組み合わせもよい。正常終了と破棄という異なる制御の経路を、[わずか数行の普通のライブラリ関数](https://github.com/mishinaha/diktor/blob/880253010e68d9ad1765e3036cb396424eba322c/lib/prelude.kel#L550-L558) が引き受ける。そこで重要になるのは、`with _` が引数ゼロの継続を作り、`with _x` は引数一つの継続を作るという違いだ。[_ の規則](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L852-L873) は自動で未使用変数を消すツールにも関係する。

### 型クラスの一意性と、初期化の時刻

[インスタンスの宣言場所と一意性](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1388-L1399) を制限したことは、利用者がメソッドの実装を追う助けになる。だが、どの辞書を使うかが決まることと、その辞書をすでに使えることには差がある。

```keleut
type class C[A] { val c: (A) => String }
newtype B(Int32)
let g(x) = c(x)
echoln(g(B(1)))
type instance C[B] { let c(x) = "ok" }
```

両フロントエンドが受理し、直接評価、KIR 評価、Rust インタプリタのすべてが終了コード 3 になった。インスタンス宣言を `echoln` の前へ移すと `ok` と出る。[§6.4](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L832-L837) の規定どおりである。`g` を定義するだけなら問題はない。処理系が指摘するとすれば、初期化で実際に `g(B(1))` を呼ぶ位置である。すべての間接呼び出しを判定しようとせず、このように呼び出し先と辞書が静的に追える場合から始めるのが現実的だ。

### 空の行が約束する範囲

```keleut
effect Escape = { quit: () => Never }
let quiet(): Int32 @ {} =
  finally_(fn() => __panic("cleanup"), fn() => perform Escape.quit())
    handle { case quit() => 42 }
echoln(show(quiet()))
```

この例の `quiet` は `() => Int32 @ {}` と判定され、呼び出し側は 42 を表示して正常終了する。それでも標準エラーには `panic: cleanup` を抑制した記録が残る。これは [§13.6 の抑制規則](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1860-L1869) と整合する。空の行でも、停止しないこと、配列の範囲外で実行時エラーを起こすこと、実行中の診断を残すことはありうる。

現行の [§18](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L2517-L2535) は何を観測して等価とするかを標準出力と終了の種類で定めている。この区別は、設計原典にある [par と par_map](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/sample.kel#L721-L746) にも有用だ。たとえば片方が失敗し、もう片方が停止しない場合の終了条件や、両方が別々の抑制記録を残す場合の診断順は、空の行だけからは導けない。並行処理は [現行の標準環境には含まれない](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L1892-L1899)。この点は将来の設計に対する評価である。

また、[§17](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L2476-L2499) で実行できる C 関数は現在 5 種類に限られる。`sample.kel` のファイル操作や並行サーバーの構想、スタブを加えた型検査の成功、実際に配布できるプログラムの範囲は区別して読む必要がある。

## 7　処理系の設計と、コーディングエージェントによる開発

[KIR 1.0](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/IRSpec.md#L14-L41) で二つのフロントエンドをつなぎ、[LIR](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/doc/lir.md#L1-L48) で三つの実行系に共通する処理を定めた構成には、実験上の大きな利点がある。入力を変えなくても、一度出力した KIR を固定して、異なる処理系に渡せる。今回の再開の問題でも、この構成のおかげで調査対象を絞れた。

- Rust 版は [LIR への変換後とフレーム割り当て後](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-lir/src/lib.rs#L168-L202) に検証する。KIR が保証する範囲にも [元の型の健全性までは含めない](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/IRSpec.md#L1661-L1666) と明記してある。
- LLVM 版は [エフェクト命令を共通ランタイムへ渡す](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-llvm/src/codegen.rs#L23-L32)。WasmGC 版は [独自の再開用エントリ](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-wasm/src/func.rs#L50-L66) を使い、[出力の検証とトラップ命令の検査](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-wasm/src/launch.rs#L104-L123) を行う。共有範囲が異なる以上、インタプリタの不具合をそのまま両者へ外挿できない。
- レコードの形を表す情報には既知の費用がある。[LIR の静的レイアウト追跡](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-lir/src/record.rs#L16-L31) に上限を設けても、実行時には [値列の複製](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-rt/src/ctx.rs#L445-L470) と [ラベル列の保持](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/rtcore/shape.c#L70-L96) が残る。幅を一つずつ広げると、各段の幅の総和は段数の二乗に比例する。[4,200 段の既存試験](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/conformance/oom/shape.t#L1-L35) がこの点を扱う。今回測った型別名の問題とは別の費用であり、ここでの判断はソースと試験記述による。

二つの実装が一致することの意味も、層ごとに異なる。[Rust の構文解析表](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/keleut-front/src/lib.rs#L1-L16) は Diktor の文法から作られ、型検査にも対応する関数が多い。これは仕様変更の伝達に役立つ。同時に、両者が同じ解釈を共有することもある。今回の式文の一般化がその一例である。

このプロジェクトで最も評価したい開発上の判断は、[意味を変えない変換を言語仕様に入れたこと](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/doc/LangSpec.md#L2517-L2546) だ。実装同士の一致に加え、一つの実装の中で、意味が同じはずの二つのプログラムを比較できる。[変換スクリプト](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/conformance/transform.py#L1-L38) は、構文解析の誤りを試験側で共有しないよう別の解析を行っている。

これに加えて有効なのは、仕様上の観測を小さく固定する試験だ。再開の例なら、操作節全体の分類、選んだ枝の末尾性、復元途中の失敗位置を独立に変え、後始末の順番と回数を記録する。型推論なら、受理したか、型がどう表示されたか、表示をその場所に書き戻せるかを別々に判定する。最適化なら、結果の一致と、同一部分型の訪問回数を別々に測る。期待出力を更新するときに、どの観測が変わったかを人が判断できる。

## 8　調査の範囲と限界

別添の Keleut-0171a886-cases.zip に、後始末の対照例 4 本、言語仕様を調べる例 33 本、型別名の測定用 15 本、実行用の Python スクリプトと検査記録を収めた。

- [対象の先頭コミット](https://github.com/mishinaha/keleut/commit/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77) の親は `d175ab87` で、差は実施記録の追記だけだった。[親の CI](https://github.com/mishinaha/keleut/actions/runs/51785459619) は 33 ジョブが成功した。手元では、同じ実行の配布物 `kbin` を配布時のダイジェストと照合して使用した。ソースからの再ビルドは行っていない。
- LLVM 22.1 の共有ライブラリがないため、LLVM の関数が呼ばれたら即座に異常終了する代替ライブラリを、検証用のプロセスだけに指定した。Rust 版の実行には `--backend interp` を使った。JIT は手元では実行していない。Node は 24.24.0 で、必要な 26.9.0 に届かない。WasmGC は仕様書の受理例 38 本、README の 1 本、後始末の 4 本で生成と処理系内の検証に成功した。WasmGC の実行結果は今回の手元の比較に含めていない。
- `diktor/test/*.t` 全 114 ファイルを 104 本と 10 本の二群に分け、[kconform の六経路](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/conformance/README.md#L80-L112) `dk,dk-ir,kf,ki,kr-ki,x-ir` で実行した。6,621 コマンド、期待出力との比較 39,726 件。未登録の差分 0、既知の差分延べ 124、失敗 0。比較数は独立なプログラム数ではない。[既知の差分](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/conformance/README.md#L235-L263) は比較ごとの集計である。
- 同じテストから抽出した 2,327 本を [KIR 往復試験](https://github.com/mishinaha/keleut/blob/0171a8860fe8871e46f53a1ec12dfeac5f0f4c77/rustkeleut/crates/kconform/src/roundtrip.rs#L1-L30) に通した。KIR を生成できた 1,060 本と固定標本 19 件が通過した。残り 1,267 本は型エラーなどで書き出せず、往復試験の対象外だった。
- `transform.py` の種を 1226 として 2,325 本に変換を試みた。Diktor と Rust インタプリタの各 9,181 組のうち、変換前後とも受理されたものは各 5,051 組。仕様の保証に反する差は検出されなかった。独立宣言の交換では各 2 組で片側だけが受理され、これは §18.2 の許す範囲である。
- `LangSpec.md` の `keleut` コードブロック 43 個を個別に検査した。38 個を受理し、意図的な型エラー 4 個と説明用の式 1 個は拒否した。受理した 38 個の KIR は両者で一致し、Diktor の直接評価、KIR 評価、Rust インタプリタで標準出力、標準エラー、終了コードが一致した。37 個が正常終了し、穴 `???` を評価する 1 個が終了コード 3 となった。定義だけの例では関数本体を網羅しない。`doc/sample.kel` も指定のスタブと併せて両者で型検査し、68 行の出力が一致した。

## 結論

Keleut の長所は、型に現れる要求を、関数の利用者が引き受ける位置まで追えることにある。その約束が最も厳しく試されるのが、計算を続けられなくなった瞬間だ。今回の検査で最も重いのは、そこで `finally_` の後始末が失われることだった。言語設計で同じくらい長く効くのは、処理系が内部で区別している二つの型を、利用者にも区別できるようにすることだ。
