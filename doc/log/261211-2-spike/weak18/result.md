# 弱めた §18.2 の保証の反例探しの結果

調べた保証は「条件 1〜3 を満たす隣り合う 2 つの文の入れ替え、または再帰群の並べ替えの前後のプログラムが、どちらも型検査に通るなら、評価の結果は同じである」である。
3 人の担当が、ビルド済みの処理系で探した。本書は担当の出力を機械的に並べたものである。

## 担当(試した組 10、反例 10)

### 反例: doc/log/261211-2-spike/weak18/ops/t01a.kel / t01b.kel

```keleut
effect A = { op: () => String }
effect B = { op: () => String }
let same[T](a: T, b: T): T = a
let mk(): () => String @ {A} = fn() => "m"
let f(q) = {
  let x = (fn() => { q(); perform B.op() }, fn() => { q(); perform op() })
  let y = same(q, mk())
  x
}
let (l2, l3) = f(fn() => "q")
echoln((l3() handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: 同じプログラムで、f の本体の let x = ... と let y = same(q, mk()) を入れ替えたもの
- 結果: 標準出力 B、終了コード 0、標準エラーなし / 標準出力 A、終了コード 0、標準エラーなし
- 条件: 条件 1: x の文は y を参照せず、y の文は x を参照しない(どちらも q、same、mk、A、B だけを参照する)。条件 2: 束縛する名前は x と y。条件 3: どちらも初期化式を評価するが、x は無名関数のタプル、y は純粋な呼び出し same(q, mk()) で、終了し、エフェクトも実行時エラーもない。ブロックの最後の文は x で、入れ替えの対象ではない。
- 処理系: diktor と keleut run の両方(s42 の試作でも同じ)
- 補足: 基本形。仕組み: y が先だと、same の T がまだ型変数の位置に名前の参照でない式 mk() が置かれ、q の型が閉じた行 {A} の関数に決まる。その後の q() は使用ごとに行を開き直すので、1 つ目の無名関数の B は 2 つ目の行に届かず、op は A.op に解決する。x が先だと q の行は 1 本の開いた行として共有され、1 つ目の無名関数の B が入っているので op は B.op に解決する。その後の same(q, mk()) は、期待型が矢印に決まっているので mk() の行を開いて受理する。p01a/p01b(op の前に perform A.op() を足す)で、x が先のときだけ行に A と B が並ぶことを確かめた。旧条件 4 では除かれる(型を注釈していない引数 q を両方が参照する)。

### 反例: 同じディレクトリの t02a/b、t20a/b、t27a/b、t19a/b

```keleut
t01 の f の本体を次に替える。t02: let x() = (同じタプル) と let y = same(q, mk())、最後は x()。t20: let x = (同じタプル) と let y() = same(q, mk())。t27: let x() = ... と let y() = ... の両方が関数束縛。t19: let y = fn() => same(q, mk())
```

- もう一方: それぞれ 2 つの文を入れ替えたもの
- 結果: どれも標準出力 B、終了コード 0 / どれも標準出力 A、終了コード 0
- 条件: 条件 1、2 は t01 と同じ。条件 3: t02、t20、t27 は少なくとも一方が関数束縛(初期化で式を評価しない宣言)。t27 は両方が関数束縛。t19 はどちらも無名関数の値。
- 処理系: diktor と keleut run の両方
- 補足: 条件 3 を「一方が宣言」の側で満たしても起きる。旧条件 4 では除かれる(引数 q)。

### 反例: 同じディレクトリの t03a/b(トップレベル)、t04a/b(モジュールの本体)

```keleut
(共通の前置き: A、B、same、idf、mk、run2 と)
let put[T](c: Option[T], v: T): Unit = ()
let get[T](c: Option[T], d: T): T = c match {
  case Some(v) => v
  case None => d
}
let cell = idf(None)
let x = (fn() => { get(cell, fn() => "q")(); perform B.op() }, fn() => { get(cell, fn() => "q")(); perform op() })
let y = put(cell, mk())
let (l2, l3) = x
echoln(run2(l3))
(t04 は cell、x、y を module M { ... } の中に置き、pub let go() から run2(l3) を呼ぶ)
```

- もう一方: let x = ... と let y = put(cell, mk()) を入れ替えたもの
- 結果: 標準出力 B、終了コード 0 / 標準出力 A、終了コード 0
- 条件: 条件 1: x と y は互いを参照しない(共有するのは cell、get、put、mk)。条件 2: 名前は x と y。条件 3: x は無名関数のタプル、y は純粋な put の呼び出しで、どちらも終了しエフェクトも実行時エラーもない。
- 処理系: diktor と keleut run の両方
- 補足: トップレベルとモジュールの本体でも起きる。旧条件 4 では除かれる(一般化しない束縛 cell を両方が参照する)。

### 反例: 同じディレクトリの t07a/b、t08a/b、t09a/b、t10a/b、t51a/b

```keleut
t01 と同じ 2 文で、q の出どころだけを替える。t07: let f(o) = { let (q, n) = o; X; Y; x }。t08: let f = idf(fn(q) => { X; Y; x })。t09: let f = idf { q => X; Y; x }(末尾ブロックの引数)。t10: X、Y の後ろに with _ = wrap() を置く(with の前の 2 文)。t51: let f(r) で r.q() と same(r.q, mk()) を使う
```

- もう一方: それぞれ X と Y を入れ替えたもの
- 結果: どれも標準出力 B、終了コード 0 / どれも標準出力 A、終了コード 0
- 条件: t01 と同じ。t10 の 2 文は with より前にあり、対象外の文ではない。
- 処理系: diktor と keleut run の両方
- 補足: 分解パターンの変数、無名関数の引数、末尾ブロックの引数、レコードのフィールド選択でも同じ。旧条件 4 では除かれる(一般化しない束縛か、注釈のない引数)。

### 反例: 同じディレクトリの t11a/b

```keleut
let f(o) = o match {
  case (q, n) => {
    let x = (fn() => { q(); perform B.op() }, fn() => { q(); perform op() })
    let y = same(q, mk())
    x
  }
}
let (l2, l3) = f((fn() => "q", 0))
echoln(run2(l3))
```

- もう一方: let x と let y を入れ替えたもの
- 結果: 標準出力 B、終了コード 0 / 標準出力 A、終了コード 0
- 条件: t01 と同じ。x と y が共有するのは match の節のパターン変数 q。
- 処理系: diktor と keleut run の両方
- 補足: 旧条件 4 で除かれるかは読み方による。match の節のパターン変数は「一般化しない束縛」とも「型を注釈していない引数」とも書かれていない(§6.2 は分解パターンで束縛した変数を一般化しないと書くだけ)。

### 反例: 同じディレクトリの t52a/b

```keleut
(共通の前置きと)
let getp[U, R, E](pf: (U) => R @ E, d: U): U = d
let rec p(u): Unit @ {} = ()
and g() = {
  let x = (fn() => { getp(p, fn() => "q")(); perform B.op() }, fn() => { getp(p, fn() => "q")(); perform op() })
  let y = p(mk())
  x
}
let (l2, l3) = g()
echoln(run2(l3))
```

- もう一方: g の本体の let x と let y を入れ替えたもの
- 結果: 標準出力 B、終了コード 0、標準エラーなし / 標準出力 A、終了コード 0、標準エラーなし
- 条件: 条件 1: x の文と y の文が参照するのは p、getp、mk、A、B だけで、p の本体は () なので、たどっても互いの名前に届かない。条件 2: 名前は x と y。条件 3: x は無名関数のタプル、y は純粋な呼び出し p(mk()) で、終了しエフェクトも実行時エラーもない。最後の文は x。
- 処理系: diktor、keleut run、s42 の試作の 3 つ
- 補足: 隣り合う 2 文の入れ替えのうち、旧条件 4 を文面どおりに読んでも除かれない形。2 文が共有するのは再帰群の中の関数 p で、p の注釈のない引数 u をどちらも参照しない(p の本体も u を使わない)。再帰群の中では p への参照が単相なので、u の型が t01 の q の役をする。条件 4 を戻すだけでは、弱めた保証は成り立たない。

### 反例: 同じディレクトリの t48a/b

```keleut
let f(q) = {
  let rec z(): Int32 = 0
  and x() = (fn() => { q(); perform B.op() }, fn() => { q(); perform op() })
  and y() = same(q, mk())
  x()
}
let (l2, l3) = f(fn() => "q")
echoln(run2(l3))
```

- もう一方: 再帰群の束縛の順序を z、y、x に変えたもの
- 結果: 標準出力 B、終了コード 0 / 標準出力 A、終了コード 0
- 条件: 再帰群の束縛の順序だけを変えた。どちらの順序も型検査に通る。群の束縛は型パラメータを持たず、互いを使わないので、現在の §18.2 の再帰群の除外(型パラメータを決める形)にはどの読み方でも当たらない。
- 処理系: diktor、keleut run、s42 の試作の 3 つ
- 補足: 再帰群についての弱めた保証の反例。再帰群の保証には条件 4 にあたるものがない。

### 反例: 同じディレクトリの t13a/b

```keleut
let rec p(u): Unit @ {} = ()
and x() = (fn() => { getp(p, fn() => "q")(); perform B.op() }, fn() => { getp(p, fn() => "q")(); perform op() })
and y() = p(mk())
let (l2, l3) = x()
echoln(run2(l3))
```

- もう一方: 再帰群の順序を p、y、x に変えたもの
- 結果: 標準出力 B、終了コード 0 / 標準出力 A、終了コード 0
- 条件: 再帰群の束縛の順序だけを変えた。どちらも型検査に通る。p、x、y は型パラメータを持たない。
- 処理系: diktor、keleut run、s42 の試作の 3 つ
- 補足: トップレベルの再帰群で、外側の引数も一般化しない束縛も使わない形。x と y は、同じ群の p の注釈のない引数 u の型を通じてつながる。u を型パラメータとみなす読み方なら現在の除外に入るとも言えるので、再帰群の反例としては t48 のほうが確かである。

### 反例: 同じディレクトリの t21a/b、t22a/b、t23a/b

```keleut
t01 の 2 つ目の無名関数を替える。t21: fn() => { q(); (perform C.c()) handle { case C.c() => perform op() } }(操作節の中)。t22: ... handle { case C.c() => resume("c") case return(v) => perform op() }(return 節の中)。t23: fn() => { q(); (perform op()) handle { case C.c() => resume("c") } }(handle の本体の中)
```

- もう一方: それぞれ let x と let y = same(q, mk()) を入れ替えたもの
- 結果: どれも標準出力 B、終了コード 0 / どれも標準出力 A、終了コード 0
- 条件: t01 と同じ(無名関数の中身が違うだけで、文の評価は無名関数を作るだけ)。
- 処理系: diktor と keleut run の両方
- 補足: 修飾しない perform が操作節、return 節、handle の本体のどこにあっても同じ。旧条件 4 では除かれる(引数 q)。

### 反例: 同じディレクトリの t39a/b

```keleut
t01 と同じ f で、最後の行を echoln((l3() handle { case A.op() => resume("A") }) handle { case B.op() => resume(show(1 / 0)) }) に替える
```

- もう一方: f の本体の let x と let y を入れ替えたもの
- 結果: 標準出力なし、標準エラー「実行時エラー: ゼロ除算です」、終了コード 3 / 標準出力 A、終了コード 0
- 条件: t01 と同じ。入れ替える 2 文そのものの評価は実行時エラーを起こさない(エラーは後ろの echoln の文で起きる)。
- 処理系: diktor と keleut run の両方
- 補足: 終了コードと実行時エラーの有無も分かれることを示す変種。旧条件 4 では除かれる。

### 警告だけが違う組


### 文面の穴

- t47a/b: let f() = { with c = callw(None); X; Y; x } で、with の後ろに並ぶ 2 文 X(get(c, ...) を使う無名関数のタプル)と Y(let y = put(c, mk()))を入れ替えると、どちらも受理されて出力が B と A に分かれる(diktor、keleut run)。「with と、その後ろの文」を with の直後の 1 文だけと読めば反例になり、with の後ろのすべての文(渡す無名関数の本体になる文)と読めば対象外である。文面はどちらとも読める。
- t12a/b: let rec f(u): (() => String @ {A, B}) @ {} = { X; Y; let (l2, l3) = x; l3 } で、X と Y が f 自身を参照する形(Y は let y = fn() => f(mk()))。入れ替えで出力が B と A に分かれる。ただし Y は f を参照し、f の本体は x を参照するので、条件 1 の「関数の本体をたどる」を自分を含む関数にも当てはめるなら条件 1 に違反する。自分自身の本体をたどるかどうかが文面からは決まらない。この問題のない形が t52 である。
- t11a/b と t52a/b: 旧条件 4 の「一般化しない束縛と型を注釈していない引数」は、match の節のパターン変数(t11)と、再帰群の中の関数への単相の参照を通じて共有される引数の型(t52)を文面では覆わない。条件 4 を戻して保証を保つ案を採るなら、この 2 つを覆う書き方が要る。
- w01、w03: 文 X が修飾しない操作名 po を使い、隣の文 Y が同じ操作名を持つ effect Q を宣言する組。条件 1 は「エフェクトとその操作」を名前に含めるので、X が指す先が P.po でも、Y の束縛する操作名 po を X が参照していると読めば条件 1 違反で対象外になる。実測では、エフェクトの宣言は順序によらず候補になり、どちらの順序も同じ結果だった(w01 と w03 は両方拒否、w02 は両方 P)。「参照」を名前の綴りで数えるのか解決先で数えるのかは、文面に書かれていない。

### 試した形

- p01a/b(t01 の 2 つ目の無名関数で op の前に perform A.op() を足した仕組みの確認): x が先は「行に現れる複数のエフェクト(A, B)」で拒否、y が先は A で受理。x が先のときだけ行に B が入ることの確認で、反例ではない。
- t05a/b(Y を let y: () => String @ {A} = q にする): x が先は「ラベル B がありません(行は閉じています)」で拒否、y が先は A。一方が拒否。
- t06a/b(Y を same(mk(), q) と引数を逆にする): x が先は拒否(ラベル B がない)、y が先は A。一方が拒否。
- t17a/b(Y を let y = if true then q else mk() にする): x が先は拒否(条件式の節では行を開かない)、y が先は A。一方が拒否。
- t14a/b、t15a/b、t16a/b(mk() の代わりに名前で参照する関数 afun を使う: same(q, afun)、same(afun, q)、if true then q else afun): x が先は B、y が先は「行に現れる複数のエフェクト(A, B)」で拒否。名前の参照は開いた行になり q の行が閉じないので、行が共有されて一方が拒否になる。
- t43a/b(Y を takes(q)、takes の引数の型は () => String @ {A, B})と t44a/b(takesE[E]、引数の型は () => String @ {A extends E}): x が先は B、y が先は A と B が行に並んで拒否。
- t50a/b(q を let q = idf(fn() => "q") にする。型は矢印に決まっていて行だけが単相): x が先は B、y が先は拒否(行が閉じず共有される)。
- t18a/b(Y を let y = (q, mk()) にする): どちらも B。タプルは 2 つの型を一致させないので結果が同じ。
- t26a/b(2 つ目の無名関数を fn() => same(q, fn() => perform op())() にする): どちらも q。same が q を返すので op は実行されず、結果が同じ。
- t24a/b、t25a/b(op を、引数の位置にない無名関数や idf に渡した無名関数の中に置く): どちらの順序も「操作 op は複数のエフェクトに属します」で拒否(新しい行に候補がない)。
- t40a/b(op を perform Reg.reg(fn() => perform op()) の引数の無名関数に置く。reg の引数の行は {A, B}): どちらの順序も拒否(行に A と B が並ぶ)。
- t28a/b(引数も単相の束縛も共有せず、外側の関数の行だけを共有する: let x = if false then perform op() else "x" と let y = if false then perform A.op() else "y"): x が先は拒否(候補が行にない)、y が先は受理で x。一方が拒否。
- t29a/b(同じく let x = if false then { perform B.op(); perform op() } else "x"): x が先は受理で x、y が先は A と B が並んで拒否。一方が拒否。行にラベルが増えるだけの形では、受理と受理で解決先が変わる組は作れなかった。
- t30a/b(名前で参照する閉じた行の関数だけを使う: let x = fn() => { bfun(); perform op() } と let y = fn() => { afun(); perform op() }): どちらも BA。使用ごとに行を開くので共有がなく、結果が同じ。
- t31a/b(q を一般化する let q = fn() => "q" にする): どちらの順序も拒否(q の行は使うたびに別で、op の位置の行に候補がない)。
- t37a/b(q の型を行の型パラメータで注釈する: let f[E](q: () => String @ E)): どちらの順序も拒否(固定された行変数にラベルを足せない)。
- t38a/b(q を q: () => String @ {A} と注釈する): どちらも A。結果が同じ。
- t45a/b(§13.4 の修飾しない操作節: 2 つ目の無名関数を (perform D.d2()) handle { case op() => ... case d2() => ... } にする。D は op と d2 を持つ): どちらも d。ハンドラの対象は宣言だけから決まり、文の順序によらない。
- w01a/b(let x(l: () => String @ P): String = l() handle { case po() => resume("P") } と effect Q = { po: () => String } の入れ替え): どちらも「handle の対象エフェクトが曖昧です(P, Q)」で拒否。
- w02a/b(let x(): String @ P = perform po() と effect Q の入れ替え): どちらも P。w03a/b(注釈のない let x() = perform po() と effect Q の入れ替え): どちらも拒否。エフェクトの宣言の位置は解決に影響しない。
- t03/t04 の最初の 2 つの版(トップレベルとモジュールで let q = idf(fn(d) => d)、次に let q = idf(pid) を運び手にした)と d01a/b、d02a/b: q 自身の行が単相でトップレベルの行と無名関数の行に共有されるため、x が先は「ラベル B がありません」、y が先は「ラベル Console がありません」などで拒否(d01b だけ受理で ok)。運び手を Option の cell に替えた版が反例の t03、t04 である。
- t07 の最初の版(match を前置で書いた)と H2 の最初の版は構文エラー(終了コード 2)で、書き直した。数には入れていない。
- 反例にならなかった形に共通する理由: 修飾しない操作名の解決は、その時点の行に候補がちょうど 1 個あることを求める。単一化は行のラベルを増やすだけなので、情報が増える順序では 0 個から 1 個か、1 個から 2 個に変わり、一方が拒否になる。受理と受理で解決先が変わるのは、型変数に閉じた行の関数型が入り、その後の使用ごとに行を開き直すことで、共有されていればあったはずのラベルが届かなくなるときだけだった(§13.2 の制限の 3 つ目の形)。
- 試した組は全部で 52 組(t01〜t31、t37〜t40、t43〜t45、t47、t48、t50〜t52 の 43 組、仕組みの確認 p01、d01、d02、文面の確認 w01〜w03、書き直す前の t03、t04 の 2 版ずつなど)。すべて diktor と keleut run の両方で走らせ、2 つの結果は全部一致した。出力の記録は doc/log/261211-2-spike/weak18/ops/results.txt にある。

## 担当(試した組 10、反例 10)

### 反例: doc/log/261211-2-spike/weak18/types/t15a.kel , t15b.kel

```keleut
effect A = { op: () => String }
effect B = { op: () => String }
let pick[T](a: T, b: T): T = b
let fb(): String @ B = perform B.op()
let rb: {k: () => String @ B} = {k = fb}
let go(s) = {
  let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
  let y = pick(s, rb.k)
  x match { case (_, f) => f() }
}
echoln((go(fb) handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: (a の 7 行目と 8 行目を入れ替えたもの)   let y = pick(s, rb.k)   let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
- 結果: exit 0、標準出力 A、標準エラーは空(diktor、keleut run とも) / exit 0、標準出力 B、標準エラーは空(diktor、keleut run とも)
- 条件: 条件 1: x の文は pick、s、A.op、op だけを、y の文は pick、s、rb だけを参照し、互いの束縛 x、y を参照しない。条件 2: 束縛する名前は x と y で別。条件 3: どちらも値束縛で、pick の呼び出し、タプルの構築、フィールドの選択だけを評価し、停止し、エフェクトも実行時エラーも起こさない(無名関数は呼ばれない)。どちらもブロックの最後の文ではなく、with も import もない。2 つは注釈のない引数 s を共有するので、外す予定の条件 4 には反する。
- 処理系: diktor と keleut run の両方(s42 では走らせていない)
- 補足: 基本形。仕組みは 1 つである。共有する名前 s の型がまだ裸の型変数のとき、名前の参照でない式 rb.k と同じ型にすると開かずに一致し(§13.2 の 1 つ目の制限)、s は閉じた行 {B} の関数になる。その後の s の参照は、参照のたびに別々に末尾を開く。そのため y が先だと、2 つ目の無名関数に渡る行は {B} を開いた写しで、A を含まず、perform op() は B.op に解決する。x が先だと、1 つ目の無名関数の行 {A | ρ} が s の型そのものになり、2 つ目の無名関数は同じ行を見て A.op に解決する。その後の y は s が関数型なので rb.k を開いて受理される。REPL で確かめた型: y が先なら go : (() => String @ {B}) => ...、x が先なら (() => String @ {A, B extends R1}) => ...。

### 反例: doc/log/261211-2-spike/weak18/types/t17a.kel , t17b.kel

```keleut
(t15a と同じ前後。ブロックの 2 文だけが違う)
  let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
  let y() = pick(s, rb.k)
```

- もう一方:   let y() = pick(s, rb.k)   let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
- 結果: exit 0、標準出力 A / exit 0、標準出力 B
- 条件: 条件 1、2 は t15 と同じ。条件 3: y は関数束縛であり、初期化で式を評価しない宣言である(条件 3 の前半だけで満たす)。
- 処理系: diktor と keleut run の両方
- 補足: t15 と同じ仕組み。一方を関数束縛にしても起きる。

### 反例: doc/log/261211-2-spike/weak18/types/t18a.kel , t18b.kel

```keleut
effect A = { op: () => Int32 }
effect B = { op: () => Int64 }
let pick[T](a: T, b: T): T = b
let fb(): String @ B = show(perform B.op())
let rb: {k: () => String @ B} = {k = fb}
let go(s) = {
  let x = (pick(s, fn() => show(perform A.op())), pick(s, fn() => show(perform op() + 2147483647)))
  let y = pick(s, rb.k)
  x match { case (_, f) => f() }
}
echoln((go(fb) handle { case A.op() => resume(1) }) handle { case B.op() => resume(1) })
```

- もう一方: (a の 7 行目と 8 行目を入れ替えたもの)
- 結果: exit 0、標準出力 -2147483648(Int32 で折り返す) / exit 0、標準出力 2147483648(Int64)
- 条件: t15 と同じ(x と y は互いを参照せず、別の名前を束縛し、どちらの評価も停止してエフェクトも実行時エラーも起こさない)。
- 処理系: diktor と keleut run の両方
- 補足: t15 と同じ仕組み。操作の返り値の型を Int32 と Int64 に分けたので、リテラル 2147483647 の型と加算の幅が順序で変わる。

### 反例: doc/log/261211-2-spike/weak18/types/t25a.kel , t25b.kel

```keleut
type class Nm[T] { val nm: (T) => String }
type instance Nm[Int32] { let nm(x) = "Int32" }
type instance Nm[Int64] { let nm(x) = "Int64" }
effect A = { op: () => Int32 }
effect B = { op: () => Int64 }
let pick[T](a: T, b: T): T = b
let fb(): String @ B = nm(perform B.op())
let rb: {k: () => String @ B} = {k = fb}
let go(s) = {
  let x = (pick(s, fn() => nm(perform A.op())), pick(s, fn() => nm(perform op())))
  let y = pick(s, rb.k)
  x match { case (_, f) => f() }
}
echoln((go(fb) handle { case A.op() => resume(0) }) handle { case B.op() => resume(0) })
```

- もう一方: (a の 10 行目と 11 行目を入れ替えたもの)
- 結果: exit 0、標準出力 Int32 / exit 0、標準出力 Int64
- 条件: t15 と同じ。インスタンス宣言は入れ替える 2 文より前にあり、入れ替えの対象ではない。
- 処理系: diktor、keleut run、試作 s42 の 3 つ
- 補足: t15 と同じ仕組み。選ばれる型クラスのインスタンス(Nm[Int32] か Nm[Int64])が順序で変わる。

### 反例: doc/log/261211-2-spike/weak18/types/t19a.kel , t19b.kel

```keleut
(前置きは t15 と同じ 5 行)
let r = (fn(s) => {
  let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
  let y = pick(s, rb.k)
  x match { case (_, f) => f }
})(fb)
echoln((r() handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: (x の文と y の文を入れ替えたもの)
- 結果: exit 0、標準出力 A / exit 0、標準出力 B
- 条件: t15 と同じ。共有するのは無名関数の注釈のない引数 s。
- 処理系: diktor と keleut run の両方
- 補足: t15 と同じ仕組み。無名関数の引数でも起きる。

### 反例: doc/log/261211-2-spike/weak18/types/t26a.kel , t26b.kel

```keleut
(前置きは t15 と同じ 5 行)
let go(l) = l match { case Cons(s, _) => {
  let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
  let y = pick(s, rb.k)
  x match { case (_, f) => f() }
} case Nil => "nil" }
echoln((go(Cons(fb, Nil)) handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: (x の文と y の文を入れ替えたもの)
- 結果: exit 0、標準出力 A / exit 0、標準出力 B
- 条件: t15 と同じ。共有するのは match のパターンの変数 s。
- 処理系: diktor、keleut run、試作 s42 の 3 つ
- 補足: t15 と同じ仕組み。パターンの変数でも起きる。

### 反例: doc/log/261211-2-spike/weak18/types/t27a.kel , t27b.kel

```keleut
(前置きは t15 と同じ 5 行に effect C = { ask: () => Unit } を足したもの)
let go(body) = body() handle { case ask() => {
  let s = resume(())
  let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
  let y = pick(s, rb.k)
  x match { case (_, f) => f }
} }
let r = go(fn() => { perform ask(); fb })
echoln((r() handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: (x の文と y の文を入れ替えたもの。let s = resume(()) は動かさない)
- 結果: exit 0、標準出力 A / exit 0、標準出力 B
- 条件: t15 と同じ。共有するのは resume の結果を束縛した s(一般化しない束縛)。x と y の文は resume を含まない。
- 処理系: diktor、keleut run、試作 s42 の 3 つ
- 補足: t15 と同じ仕組み。resume の結果でも起きる。

### 反例: doc/log/261211-2-spike/weak18/types/t30a.kel , t30b.kel

```keleut
(前置きは t27 と同じ)
let go(body) = body() handle { case return(s) => {
  let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
  let y = pick(s, rb.k)
  x match { case (_, f) => f }
} case ask() => resume(()) }
let r = go(fn() => { perform ask(); fb })
echoln((r() handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: (x の文と y の文を入れ替えたもの)
- 結果: exit 0、標準出力 A / exit 0、標準出力 B
- 条件: t15 と同じ。共有するのは return 節のパターンの変数 s。
- 処理系: diktor と keleut run の両方
- 補足: t15 と同じ仕組み。return 節の変数でも起きる。

### 反例: doc/log/261211-2-spike/weak18/types/t31a.kel , t31b.kel

```keleut
effect A = { op: () => String }
effect B = { op: () => String }
let pick[T](a: T, b: T): T = b
let fb(): String @ B = perform B.op()
let mkb(): () => String @ B = fb
let go(s) = {
  let x = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
  pick(s, mkb())
  x match { case (_, f) => f() }
}
echoln((go(fb) handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: (a の 7 行目と 8 行目を入れ替えたもの)
- 結果: exit 0、標準出力 A / exit 0、標準出力 B
- 条件: 条件 1: 式文 pick(s, mkb()) は名前を束縛せず、x を参照しない。x の文は mkb を参照しない。条件 2: 式文は何も束縛しない。条件 3: どちらの評価も純粋な呼び出しだけで、停止し、エフェクトも実行時エラーも起こさない。
- 処理系: diktor と keleut run の両方
- 補足: t15 と同じ仕組み。閉じる側は、フィールドの選択でなく呼び出しの結果 mkb() でもよく、値束縛でなく式文でもよい。

### 反例: doc/log/261211-2-spike/weak18/types/t29a.kel , t29b.kel

```keleut
(前置きは t15 と同じ 5 行)
let go(s) = {
  let rec x() = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
  and y() = pick(s, rb.k)
  x() match { case (_, f) => f() }
}
echoln((go(fb) handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方:   let rec y() = pick(s, rb.k)   and x() = (pick(s, fn() => perform A.op()), pick(s, fn() => perform op()))
- 結果: exit 0、標準出力 A / exit 0、標準出力 B
- 条件: 再帰群の保証の反例である。let rec と and でつないだ群の束縛の順序だけを変えた。どちらの順序も型検査に通る。x と y は型パラメータを持たないので、§18.2 の 2097 行の除外に当たらない。x と y の本体は互いを参照しないので、計画 261211-2 の 412 行の案(完全なシグネチャを持たない束縛をほかの束縛の本体が参照する群を除く)でも除かれない。
- 処理系: diktor、keleut run、試作 s42 の 3 つ
- 補足: t15 と同じ仕組みが再帰群の束縛の並べ替えにも及ぶ。群の外の注釈のない引数 s を 2 つの束縛が共有する。

### 警告だけが違う組

- t40a/t40b(ブロック、注釈のない引数 s を共有): let a = fn() => s match { case #P => 1 case _ => 0 } と let b = fn() => s match { case #P => 1 } の入れ替え。どちらも exit 0、標準出力 2。a が先なら警告なし、b が先なら「⚠ 第 2 節は到達不能です(冗長)」。b の match が s の行を #P に閉じるので、後から検査する a の case _ が到達できなくなる。diktor と keleut run の両方。
- t47a/t47b(トップレベル、一般化しない束縛 let s = idf(fn(g) => g) を共有): let a = fn(v) => s(v) match { case #P => 1 case _ => 0 } と let b = fn(v) => s(v) match { case #P => 1 } の入れ替え。どちらも exit 0、標準出力 2。a が先なら警告なし、b が先なら「⚠ 第 2 節は到達不能です(冗長)」。t40 のトップレベル版。diktor と keleut run の両方。
- t56a/t56b(ブロック、一般化しない束縛 let s = pick(Nil, Nil) を共有): let a = fn() => s match { case Cons(h, _) => h match {} case Nil => 0 } と let b = fn() => s match { case Cons(h, _) => h match { case #P => 1 } case Nil => 0 } の入れ替え。どちらも exit 0、標準出力 0。警告の文面が違う。a が先なら「⚠ match が非網羅的です。たとえば _ が漏れています」、b が先なら「⚠ match が非網羅的です。たとえば #P(_) が漏れています」。diktor と keleut run の両方。

### 文面の穴

- t33a/t33b: type class Df[T] { val df: () => T } の後ろで、type instance Df[Int32] { let df() = 32 } と let d = df() を入れ替え、その後ろに let z: Int32 = d と echoln(show(z)) を置く。インスタンスが先なら exit 0 で 32、d が先なら exit 3(実行時エラー: Df[Int32] のインスタンスは宣言より前の位置では使えません)。どちらも型検査に通る。条件 3 は、インスタンス宣言が式を評価しない宣言なので前半だけで満たされ、d の評価が実行時エラーになることは問われない。除くのは条件 1 の最後の文(他方が制約の解決でそのインスタンスを使わない)だけである。ところが d = df() がどのインスタンスを使うかは、入れ替えない後ろの文 let z: Int32 = d が決める。2 つの文だけを見て条件 1 を判定する読み方では条件を満たすことになり、反例になる。条件 1 に「制約の解決が後ろの文で決まる場合も含む」と書く必要がある。diktor と keleut run の両方で同じ結果。
- 反例 10 組はすべて、外す予定の条件 4 が除いていた形(注釈のない引数、パターンの変数、resume の結果、return 節の変数を 2 つの文が共有する)である。条件 4 を外して「どちらも型検査に通るなら」に置き換えると、この形が保証の範囲に入る。条件 4 を残したまま受理の保証だけを外せば、この 10 組は除かれる。
- 保証の文面は「評価の結果(標準出力、終了コード、実行時エラー)」と言う。警告を結果に数えるなら、t40、t47、t56 も反例になる。数えないことを文面に書く必要がある。

### 試した形

- 集計: 作った組は 52(t01〜t61、欠番 t32 t34 t35 t45 t46 t48 t51 t52 t53)。うち無効が 4 組(t11、t13、t28 は私の書き間違いによる構文エラーで両方 exit 2。t22 は再帰群で x と y でなく y と z を入れ替えていた)。有効な組は 48。反例 10、警告だけの違い 3、文面の穴 1(t33)、残り 34 は下のとおり。count は反例の数 10 である。すべて diktor と keleut run の両方で 1 本ずつ timeout 20 で走らせ、2 つの結果は全組で一致した。s42 は t22〜t27 と t29 だけ走らせた。
- 一方が拒否になる組(受理が割れるだけ): t01(トップレベル、k = idf(fn(g) => g) に fn() => perform op() と閉じた行の fa を渡す。op の文が先だと候補がなく型エラー)。t08(let d = df() の後ろの d == 1 と show(d)。show が先だと曖昧な制約)。t14(t15 の y を pick(s, fb) にした形。名前 fb は常に開くので s の行が開いたまま共有され、y が先だと op が A と B の両方に属して型エラー)。t16(t15 のトップレベル版、s = idf(fn() => "s"))と t20(モジュールの本体版)。s が初めから関数型なので rb.k が開かれ、行が共有されて y が先だと曖昧の型エラー。トップレベルとモジュールの本体に直接書いた 2 文では、反例を作れなかった。t23(y を if true then s else rb.k に)と t24(y を Cons(s, Cons(rb.k, Nil)) に)。x が先だと「ラベル A がありません(行は閉じています)」。t39(s match の #P、#Q と #P だけ。#P だけが先だと Q がなく型エラー)。t44(トップレベルの let l = mk() に Cons(1, l) と関数 f() = Cons(2i64, l)。値束縛が先だと Int32 に既定化され f が型エラー)。t60(t15 の s を run の中の Ref.get(c) の結果にした形。x が先だと「スコープ付きの型がスコープの外に漏れています」、y が先だと B)。
- どちらも拒否になる組: t05(go(p) の p + 1 と p + 2147483647。go が Int32 に決まり go(1i64) が型エラー)。t12(handle の修飾しない case op() は行によらず曖昧)。t21(let rec f、h、g で h の perform op() が曖昧)。t38(範囲外のリテラルのパターン 3000000000 が Int32 で型エラー)。t42(match {} と show(h) の組)。t43(r(1) と r(1.5)。Integral と Fractional が両立しない)。
- どちらも受理で結果が同じ組(数値の既定化): t02(トップレベルの r = idf(fn(y) => y) に nm(r(1)) と関数 f() = nm(r(2))。どちらも Int32)。t03(r(1) と f() = r(2147483647) + r(1)。どちらも -2147483648)。t04(ブロックの中で fn() => r(1) と r(2147483647) + r(1)、後ろで Int64 に決める。どちらも 2147483648。ブロックの中のローカルの一般化はリテラルを既定化しない)。t06(空のリスト l = mk() に Cons(1, l) と Cons(2147483647 + 1, l))。t07(let d = df() に d + 1 と show(d + 2147483647)。どちらも Int32 のインスタンス)。t49、t50(注釈のない引数 s に s + 2147483647 と show(s)、pick(s, 1i64))。t59、t61(Ref の中身の型を通したリテラル。どちらの順序でも同じ型)。既定化は宣言の終わりに必ず Int32 を選び、もう一方が Int64 を要求すれば片方の順序が拒否になるので、型が順序で別々に決まって両方受理される形は作れなかった。
- どちらも受理で結果が同じ組(そのほか): t09(Cons({h = ???, m = nm}, l) と l の型を決める関数。制約付きの型変数が残るかどうかによらず宣言の位置で評価され、どちらも exit 3 の ??? の実行時エラー)。t10(Cons(nm, l) と l を List[(Int64) => String] に決める関数。どちらも i64)。t36(構造的な Eq の s == s と pick(s, {x = 1, y = "s"})。どちらも true)。t37(インスタンス宣言と、制約付きで一般化した値束縛 let v = {m = df} の入れ替え。v は使うたびに評価されるので、どちらも 32)。t22(無効。上記)。t41、t54、t55、t57、t58(match {} の Never の決定と、照合対象の型を決める文の入れ替え。どちらの順序でも同じ警告と同じ出力)。
- 反例にならない理由の整理: 型の単一化は順序によらないので、順序で結果が変わるには、ある時点で決める規則が要る。調べた規則は 5 つである。(1) 数値リテラルの既定化は常に Int32 を選ぶので、割れるのは受理だけ。(2) 修飾しない perform op() の解決は、その位置の行に候補が増える方向にしか動かず、同じ行を見ているかぎり、同じ解決か型エラーになる。(3) 構造的ヴァリアントの行を閉じる規則は、受理と警告だけを変える。(4) match {} の Never は、警告だけを変える。(5) 使用時に行を開く規則は、共有する名前の型が裸の型変数か関数型かで、行が共有されるか、参照ごとの写しになるかが分かれる。(5) と (2) の組み合わせだけが、両方受理で結果の違う組を作った(反例 10 組)。
- 試していないもの: Float64 の文字列化と NaN の比較を順序で切り替える形(整数リテラルは Float64 にならないので、t43 の 1 組で打ち切った)。import をまたぐ形。with の右辺。トップレベルの直接の 2 文で、共有する名前の型を裸の型変数にする方法は見つからなかった(値を持てないため)。

## 担当(試した組 8、反例 8)

### 反例: doc/log/261211-2-spike/weak18/rec/g7a.kel と g7b.kel

```keleut
effect A = { op: () => String }
effect B = { op: () => String }
let idf[T](x: T): T = x
let r = idf(fn(k) => k)
let rec f1(n: Int32): Unit @ {} = { let u = r(fn() => perform A.op()); () }
and f2(n: Int32): (() => String @ {A, B}) @ {} = { let u = r(fn() => perform op()); u }
and f3(n: Int32): Unit @ {} = { let u = r(fn() => perform B.op()); () }
let go(): String @ {A, B} = f2(1)()
echoln((go() handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: 同じプログラムで、再帰群の束縛の順序だけを f3, f2, f1 にしたもの
- 結果: 終了コード 0、標準出力 A、標準エラーなし / 終了コード 0、標準出力 B、標準エラーなし
- 条件: 再帰群の束縛の並べ替えだけで、ほかの文は同じ。どちらの順序も型検査に通る。評価はエフェクトを op の 1 回だけ起こし、実行時エラーはない。
- 処理系: 現在の diktor、keleut run、試作 s42 の 3 つとも同じ結果
- 補足: 最も重い反例。3 つの束縛はどれも完全なシグネチャを持ち、互いを参照せず、型パラメータも持たない。したがって、現在の §18.2 の除外(型パラメータを決める形)にも、計画 261211-2 の 412 行の除外(完全なシグネチャを持たない束縛をほかの束縛の本体が参照する群)にも当たらない。原因は、群の外の一般化しない束縛 r の型を 3 つの本体が共有し、修飾しない op の解決(§13.3 の手順 2)が、その時点で r の引数の行に現れている候補で決まることにある。

### 反例: 同じディレクトリの g22a.kel と g22b.kel

```keleut
effect A / effect B は g7 と同じ
let mk(r) = {
  let rec f1(n: Int32): Unit @ {} = { let u = r(fn() => perform A.op()); () }
  and f2(n: Int32): (() => String @ {A, B}) @ {} = { let u = r(fn() => perform op()); u }
  and f3(n: Int32): Unit @ {} = { let u = r(fn() => perform B.op()); () }
  f2(1)
}
let go(): String @ {A, B} = mk(fn(k) => k)()
echoln(... g7 と同じ ...)
```

- もう一方: ブロックの中の再帰群の順序を f3, f2, f1 にしたもの
- 結果: 終了コード 0、標準出力 A / 終了コード 0、標準出力 B
- 条件: 再帰群の並べ替えだけ。どちらも受理。実行時エラーなし。
- 処理系: diktor、keleut、s42 の 3 つとも
- 補足: g7 の変種。共有するものが、外側の関数の型を注釈していない引数 r である。群の束縛はすべて完全なシグネチャを持つ。g7 と合わせて、原因が旧条件 4 の挙げた 2 種類(一般化しない束縛と、型を注釈していない引数)の共有であることを示す。

### 反例: 同じディレクトリの g1a.kel と g1b.kel

```keleut
effect A = { op: () => String }
effect B = { op: () => String }
let rec p(n: Int32) = if n > 0 then perform A.op() else "p"
and q(n: Int32) = if n > 0 then { p(0); s(0); perform op() } else "q"
and s(n: Int32) = if n > 0 then perform B.op() else "s"
echoln((q(1) handle { case A.op() => resume("A") }) handle { case B.op() => resume("B") })
```

- もう一方: 再帰群の順序を s, q, p にしたもの
- 結果: 終了コード 0、標準出力 A / 終了コード 0、標準出力 B
- 条件: 再帰群の並べ替えだけ。どちらも受理。実行時エラーなし。
- 処理系: diktor、keleut、s42 の 3 つとも
- 補足: 行を注釈しない束縛の群。q の本体を検査する時点で、推論中の行に A と B のどちらが入っているかが順序で変わる。型パラメータはないので現在の §18.2 の除外には当たらない。計画 412 行の除外(完全なシグネチャを持たない束縛を参照する群)には当たる。

### 反例: 同じディレクトリの g2a.kel と g2b.kel

```keleut
effect A / effect B は同じ
let rec f1(n: Int32): String @ {A, B} = g(fn() => perform A.op(), n)
and f2(n: Int32): String @ {A, B} = g(fn() => perform op(), n)
and f3(n: Int32): String @ {A, B} = g(fn() => perform B.op(), n)
and g(k, n: Int32): String @ {A, B} = if n > 0 then k() else "g"
let go(): String @ {A, B} = f2(1)
echoln(... 同じ ...)
```

- もう一方: 順序を f3, f2, f1, g にしたもの
- 結果: 終了コード 0、標準出力 A / 終了コード 0、標準出力 B
- 条件: 再帰群の並べ替えだけ。どちらも受理。実行時エラーなし。
- 処理系: diktor、keleut、s42 の 3 つとも
- 補足: 行はすべて注釈し、g の引数 k の型だけを注釈しない形(計画 1.1 節の c8a/c8b と同じ形の群)。計画 412 行の除外には当たる。

### 反例: 同じディレクトリの g3a.kel と g3b.kel

```keleut
g1 の 3 束縛を値束縛の形にしたもの: let rec p = fn(n: Int32) => ... and q = fn(n: Int32) => if n > 0 then { p(0); s(0); perform op() } else "q" and s = fn(n: Int32) => ...、let go() = q(1)
```

- もう一方: 順序を s, q, p にしたもの
- 結果: 終了コード 0、標準出力 A / 終了コード 0、標準出力 B
- 条件: 再帰群の並べ替えだけ。どちらも受理。
- 処理系: diktor、keleut、s42 の 3 つとも
- 補足: 値束縛の形(let rec f = fn ...)でも同じ。計画 412 行の除外には当たる。

### 反例: 同じディレクトリの g11a.kel と g11b.kel

```keleut
effect A / effect B は同じ
let sel3[T](x: T, y: T, z: T): T = z
let rec p(n: Int32) = fn() => perform A.op()
and q(n: Int32) = sel3(p(0), s(0), fn() => perform op())
and s(n: Int32) = fn() => perform B.op()
let go(): String @ {A, B} = q(1)()
echoln(... 同じ ...)
```

- もう一方: 順序を s, q, p にしたもの
- 結果: 終了コード 0、標準出力 A / 終了コード 0、標準出力 B
- 条件: 再帰群の並べ替えだけ。どちらも受理。
- 処理系: diktor、keleut、s42 の 3 つとも
- 補足: 群の中の無名関数と、返り値を注釈しない束縛の形。実引数の無名関数の本体で有効な行が、先に検査した束縛の返り値の型から来る。計画 412 行の除外には当たる。ファイルには使っていない mkB の宣言が 1 行残っている。

### 反例: 同じディレクトリの g18a.kel と g18b.kel

```keleut
g1 の再帰群を let go() = { let rec p ... and q ... and s ...; q(1) } のブロックの中に置いたもの
```

- もう一方: ブロックの中の順序を s, q, p にしたもの
- 結果: 終了コード 0、標準出力 A / 終了コード 0、標準出力 B
- 条件: 再帰群の並べ替えだけ。どちらも受理。
- 処理系: diktor、keleut、s42 の 3 つとも
- 補足: ブロックの中の再帰群でも同じ。

### 反例: 同じディレクトリの g19a.kel と g19b.kel

```keleut
g1 の再帰群を module M { let rec p ... and q ... and s ...; pub let mgo(): String @ {A, B} = q(1) } に置き、let go(): String @ {A, B} = M.mgo() から呼ぶもの
```

- もう一方: モジュールの中の順序を s, q, p にしたもの
- 結果: 終了コード 0、標準出力 A / 終了コード 0、標準出力 B
- 条件: 再帰群の並べ替えだけ。どちらも受理。
- 処理系: diktor、keleut、s42 の 3 つとも
- 補足: モジュールの本体の再帰群でも同じ。

### 警告だけが違う組

- w3a.kel と w3b.kel(トップレベルの隣り合う 2 文の入れ替え)。前置き: newtype E、let idf[T](x: T): T = x、let r = idf(fn(y) => y)。X: let a = fn(z) => (r(z) match {})、Y: let b = fn(e: E) => r(e)、後ろに echoln("x")。X;Y の順は終了コード 0、標準出力 x で、標準エラーに「⚠ match が非網羅的です。照合対象の型は、網羅性を調べた時点で Never のようなコンストラクタを持たない型と分かっていません…」が出る。Y;X の順は終了コード 0、標準出力 x で警告なし。diktor、keleut、s42 の 3 つとも同じ。条件 1(a と b は互いを参照しない)、条件 2、条件 3(どちらも無名関数の束縛で、評価は終了しエフェクトも実行時エラーもない)を満たす。2 文は一般化しない束縛 r を共有するので、旧条件 4 なら除かれていた組である。
- 再帰群の並べ替えでは、警告だけが違う組は見つからなかった(w1、w2、w5〜w11 の 9 組。下の tried に書いた)。

### 文面の穴

- 保証は 1 回の入れ替えにしか効かず、合成に閉じていない。t1a.kel(let f1; let f2; let f3 の順。g7 の 3 束縛を let rec でなく 3 つの関数束縛にしたもの)は A を、逆順の t1b.kel(f3; f2; f1)は B を出力し、どちらも終了コード 0 で受理される(3 つの処理系とも)。t1a から t1b へ隣り合う入れ替えでたどる途中の 4 つ(t1c = f2;f1;f3、t1d = f1;f3;f2、t1e = f3;f1;f2、t1f = f2;f3;f1)はすべて型エラー(修飾しない op が曖昧、または行に候補がない)なので、弱めた保証の反例ではない。しかし「依存のない宣言は、どちらも受理されるかぎり、どう並べても同じ結果」とは読めない。文面に、1 回の入れ替えについての保証であることを書くか、この形を除く必要がある。
- 条件 1 の「参照」が、綴りによるのか、解決した束縛によるのか、また 2 つのプログラムのどちらで判定するのかが書かれていない。d10(X: let show(x: Int32): String @ {} = "mine"、Y: let s = show(1)、後ろに echoln(s))は、X;Y で mine、Y;X で 1 を出力し、どちらも終了コード 0 で受理される。d11(Y を関数束縛 let s(): String @ {} = show(1) にした形。条件 3 は自明に成り立つ)も mine と 1 に分かれる。d17(前に type class C[T] { val foo: (T) => String } とそのインスタンス。X: let foo(x: Int32): String @ {} = "value"、Y: let s(): String @ {} = foo(1))は value と method に分かれる。Y;X の順のプログラムだけで見ると、Y の show や foo は標準環境の値やメソッドを指し、X の束縛を参照していないので、「参照」を解決した束縛で読み、条件を入れ替える前のプログラムで判定する読み方では、これらは反例になる。綴りで読む(X が束縛する名前と同じ綴りが Y に現れれば参照とみなす)か、前後の両方のプログラムで条件を求めると書けば除ける。
- 条件 2 の「同じ名前」が、名前の種類(値、型、コンストラクタ、操作、メソッド)をまたぐかどうかが書かれていない。条件 1 は種類を列挙するが、条件 2 は列挙しない。§15.1 の newtype Counter(Int32) は型とコンストラクタが同じ綴りであり、綴りだけで判定すると 1 つの宣言の中で衝突する。実測では、種類の違う同じ綴りの 2 宣言は並べて受理され、順序で結果は変わらなかった: 値 foo とメソッド foo(d7: どちらの順でも value。d8: 前の関数からの前方参照はどちらの順でも method。d9: モジュール M の foo と t を持つモジュール宣言と、メソッド foo を持つクラス宣言は、どちらの順でも M.t() が method)、メソッド opm とエフェクトの操作 opm(e5: どちらの順でも methodop)。したがって、この穴から評価の結果の違いは作れなかったが、条件 2 の文面は種類ごとの同名かどうかを決めていない。
- 条件 3 の「初期化で式を評価しない宣言」の列挙にモジュール宣言がない。モジュールの本体の値束縛は評価されるので、評価する側に数えるのが自然だが、文面では決まらない(実測の違いは作っていない)。

### 試した形

- 測り方: 各ファイルを現在の diktor、keleut run、試作 s42 の 3 つで 1 つずつ走らせ、終了コード、標準出力、標準エラーを分けて記録した(同じディレクトリの r.sh)。下で断らないかぎり 3 つの結果は同じである。ファイルは doc/log/261211-2-spike/weak18/rec/ にある。全部で 60 組あまりを測った。
- 【再帰群】g9(2 束縛。p が A.op、q が p を呼んでから修飾しない op、その後ろで B.op): p,q の順は A、q,p の順は型エラー(行に候補がない)。g10(p に完全なシグネチャ @ {A}、q が先に op を使う 2 束縛): どちらの順も型エラー。2 束縛では反例を作れなかった。先に検査する順では後の順より行の情報が少ないので、候補が 1 個に決まるなら同じになる、というのは推論であり、測ったのはこの 2 組だけである。
- 【再帰群】g8(完全なシグネチャだけで、共有するものがなく、本体の中のローカルな無名関数で修飾しない op を使う形): どちらの順も型エラー(無名関数の新しい行に候補がない)。g21(レコードのフィールドの無名関数を if の節に置く形): どちらの順も型エラー。
- 【再帰群】g12(p と s に完全なシグネチャ、q だけ注釈なしで p(0); op; s(0) の順に使う): どちらの順も A。シグネチャが本体の検査より前に反映されるので順序によらない。s42 でも同じ。
- 【再帰群、既定化と辞書】g13(注釈のない g(x) = show(x) を、f1 が g(0xffffffff)、f2 が g(1i64) で呼ぶ): どちらの順も「4294967295 1」。g14(f2 が g(1)): どちらの順も「-1 1」。型変数は群の終わりに 1 つの型に決まるので対称である。
- 【再帰群、型パラメータと制約、s42】g15(f[T: Show] と g[U: Show] が互いを別の型で呼ぶ、完全なシグネチャ): 現在の diktor と keleut はどちらの順も型エラー、s42 はどちらの順も受理して同じ出力 -11s。g16(行変数 E、F を持つ完全なシグネチャの相互再帰): diktor と keleut はどちらの順も型エラー、s42 はどちらの順も Apure。s42 だけで起きる違いは見つからなかった。
- 【再帰群、s42】g17(型パラメータを持つ完全なシグネチャの g[T](k: T, n) を f1、f2、f3 が無名関数で呼ぶ): g が先頭の順は 3 つとも型エラー(op の候補がない)。g が最後の順は、diktor と keleut が単相の前方参照の型エラー、s42 が op の型エラー。どちらの順も拒否なので反例ではない。
- 【再帰群、実行時】g20(再帰群より前の文が、初期化前の f と g を呼ぶ関数を呼ぶ): どちらの順も終了コード 3、標準出力 before、「未束縛の変数: f」。
- 【再帰群、警告】w1(g(x) = x match {} と f(e: E) = g(e)): どちらの順も警告なし。w2(h(n) = n と f = h(n) match {}): どちらの順も同じ非網羅の警告。w5: どちらの順も型エラー。w6(case _ を 2 つ): どちらの順も同じ 2 行の警告。w7(Never を返す操作を使う h と、その返り値を E に決める k、h(0) match {} の f を 3 通りの順で): どれも警告なし。w8、w9(組のパターン (1, z) と値を持たない型): どちらの順も警告なし。w10、w11(群の外の r を通す match {}): どちらの順も警告なし。
- 【再帰群、最初の版の失敗】g2 の最初の版は g が k を呼ばず、どちらの順も同じ出力 g で、op の解決先を観測できなかった。g7 と t1 の最初の版は f1 と f3 が r(...)() と呼んでいたため、呼び出しが r の引数の行を {A, B} に決め、どの順でも op が曖昧の型エラーになった。次の版は返り値の関数型を括弧で囲んでおらず構文エラーだった。g19 の最初の版はモジュールの go がトップレベルの go と同名で型エラーだった。
- 【隣り合う 2 文の入れ替え、修飾しない op】t1 の 6 通りの並びのうち隣り合う入れ替えの 6 組(t1a-t1c、t1a-t1d、t1b-t1e、t1b-t1f、t1c-t1f、t1d-t1e)は、どれも少なくとも一方が型エラー。d1(X: let a = fn() => r(fn() => perform A.op())、Y: 修飾しない op を使う関数 f2): X;Y は A、Y;X は型エラー。d2(前に B を入れる文を置く): X;Y は曖昧の型エラー、Y;X は B。d3(閉じた行の関数 c を r に渡してから op を使う、使用時に行を開く規則の形): X;Y は型エラー、Y;X は B。d18、d19(同じ形をブロックの中のローカルな r で): 一方が型エラー。1 回の入れ替えで、どちらも受理されて結果が違う組は、この 11 組では見つからなかった。
- 【宣言の入れ替え、エフェクト】d4(X: effect B = { op }、Y: let go(): String @ {A} = perform op()): どちらの順も A。d5(Y の行を注釈しない): どちらの順も型エラー。d6(Y が修飾しないハンドラの節 case op()): どちらの順も型エラー(handle の対象エフェクトが曖昧)。エフェクトの操作名は宣言の位置によらず見えるので、順序で変わらない。
- 【宣言の入れ替え、名前の解決】d7、d8、d9、d10、d11、d17 は wording_gaps に書いた。d12(同じ名前のない対照): 同じ。d13(トップレベルの n の宣言し直しと、古い n を参照する関数を呼ぶ文): どちらの順も oldnew。宣言し直しは受理され、古い束縛への参照は変わらない。
- 【宣言の入れ替え、既定化】d14(トップレベル。X: let a = fn() => r(0xffffffff)、Y: let b = fn() => r(1i64)): X;Y は型エラー(X の終わりで Int32 に決まる)、Y;X は 4294967295。d15(同じ形をブロックの中で、let a = r(0xffffffff) と let b: Int64 = r(1i64)): どちらの順も 4294967295。d16(どちらもリテラルだけ): どちらの順も -12。d1、d14 の最初の版は、トップレベルで r を直接呼んだため r の行が Console に決まり、純粋な関数からの呼び出しが「ラベル Console がありません」で拒否された。
- 【宣言の入れ替え、インスタンス、newtype、extern、評価の時点】e1(X: type instance C[Foo]、Y: C[Int32] だけを使う echoln(foo(1))): 同じ。e2(値束縛で書いたメソッドを持つインスタンスと、純粋な値束縛): 同じ。e3(newtype と関数束縛): 同じ。e5(メソッド opm を持つクラスと操作 opm を持つエフェクト): 同じ。d25(制約付きで一般化される let p = {a = ???, b = fn(x) => x + x} と関数束縛。p は使わない): どちらの順も 1 で、実行時エラーなし。e4(extern "prim" と関数束縛)は、プレリュードの名前の再宣言としてどちらの順も型エラーになり、extern を入れ替える組は受理される形で測れていない(--no-prelude を使わなかった)。
- 【結論】隣り合う 2 文の 1 回の入れ替えでは、条件 1〜3 を綴りで読むかぎり、標準出力か終了コードが違う組は見つからなかった(見つかったのは警告だけが違う w3 と、文面の読み方による d10、d11、d17)。再帰群の並べ替えでは 8 組の反例が見つかり、うち g7 と g22 は完全なシグネチャだけの群である。
