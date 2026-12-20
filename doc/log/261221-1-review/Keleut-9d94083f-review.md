# Keleut 言語仕様・実装レビュー

2026年12月21日　｜　[ja/bleeding・9d94083f](https://github.com/mishinaha/keleut/commit/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72)　｜　[参照実装 Diktor・064449a7](https://github.com/mishinaha/diktor/commit/064449a706582f28f1fec527c4b7c96e8248fd64)

## 総評

Keleut の設計でいちばん説得力があるのは、計算の内側で使った仕組みと、呼び出し側が引き受ける責任とを、型で区別できる点だ。README の例は正の数を足すだけの短い関数だが、可変参照を使い、負数に出会うと呼び出し側に判断を委ね、その後で同じ計算を続ける。関数の型に残るのは `Skip` だけだ。状態を使ったという事実は、利用者が知る必要のない実装の細部にできている。

いちばん不安定なのは、型の意味を決める過程だ。二つのフィールドを交換すると型検査で拒否される。型注釈を一つ足すと、それまで許された不正な型適用が見つかる。もっと深刻な既知例では、使われない二つの関数の宣言順を替えると、別の関数の計算が32ビットから64ビットに変わる。いずれも Diktor と RustKeleut が同じ結論に達した。

この違いは重要だ。Keleut は「二つの処理系が同じプログラムを同じように扱うか」を丹念に試験している。これと独立に「仕様上同じ意味の二つのプログラムを、一つの処理系が同じように扱うか」を問うと、別の答えが出る。今回とりわけ価値があったのは、開発者がすでに[第18節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L2263-L2280)で後者を明文化し、試験器まで用意していたことだ。

以下、仕様との不一致、仕様どおりに動いても残る設計上の弱点、性能、試験の順に述べる。実例のファイル名は添付の再現資料の `cases/` を指す。公開リポジトリへの変更は行っていない。

## 1　仕様上の保証と実装が食い違うところ

### 1.1　宣言順で計算結果が変わる　最優先・既知 V363

[第18.2節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L2301-L2344)は、条件を満たして入れ替えた二つのプログラムが両方とも型検査に通るなら、評価結果の一致を保証する。[開発記録](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/log/261218-3-record.md#L231-L248)と[Diktor の試験](https://github.com/mishinaha/diktor/blob/064449a706582f28f1fec527c4b7c96e8248fd64/test/invariants.t#L1464-L1495)には、すでにこの保証に反する例がある。そこで独自の型を除き、標準の `Option` に置き換えて確かめた。

```keleut
let idf[T](x: T): T = x
let same[T](a: T, b: T): T = a
let tie[H](x: H, f: () => Unit @ Heap[Option[H]]): H = x
let mk(): () => Unit @ {} = fn() => ()
let p = idf(fn() => ())
let q = idf(fn() => ())
let s1() = same(p, q)
let s2() = same(Some(mk()), Some(p))
let t() = { let a = tie(2147483647, q); let b = tie(1i64, q); a + 1 }
echoln(show(t()))
```

- `order1.kel` はこの順で、推論結果は `t : () => Int32`、出力は `-2147483648`。
- `order2.kel` は `s1` と `s2` だけを交換した。推論結果は `t : () => Int64`、出力は `2147483648`。

両方とも正常終了する。`s1` と `s2` は一度も呼ばれない。`p` と `q` は関数呼び出しの結果なので一般化されず、使い方から後で型が決まる。`s1` が先なら、未知の行どうしが結び付き、`s2` によって閉じる。`q` を使うたびにその末尾が開くので、二つの `tie` の整数型は別々に決まる。`s2` が先なら、閉じた `p` の行を開いてから `q` と合わせる。`q` に残った開いた行を二つの呼び出しが共有するため、後の `1i64` が先の整数の幅まで決める。

[第13.2節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L1458-L1469)が認める受理の順序依存が、ここでは値にまで届いた。第18.2節の除外条件にある「同じ型」を表面だけで読むと、リージョンの位置は `Option[H]` で、値の型は `H` なので、この例を覆えない。

短期には該当する保証に既知の反例を明記するのが正確だ。恒久策として、`Heap` の引数と `Ref`、`MutableArray` の第1引数に専用のカインドを導入する案を支持する。`Option[H]` をリージョンとして使う経路を閉じられる。さらに、閉じた行をいつ開くかを制約の収集順から切り離す必要がある。後者を残したまま第18.2節全体が成立するとは言えない。

### 1.2　レコード型のラベルを交換すると拒否される　高優先・今回の反例

[第18.3節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L2372-L2388)では、型に書いた異なるラベルの順序を替えても、受理と評価結果の両方を保つ。次の例には同名ラベルも値の評価順の変更もない。

```keleut
newtype Tag[E] = Tag
type Test[E] = {a: Tag[{Console}], b: () => Tag[E] @ E}
echoln("ok")
```

`label1.kel` は `ok` を出力する。2行目だけを次のようにした `label2.kel` は、Diktor の直接実行、KIR 経由、Rust インタプリタの全経路で終了1となる。

```keleut
type Test[E] = {b: () => Tag[E] @ E, a: Tag[{Console}]}
```

診断は「エフェクトラベルはこの位置(レコード型)では使えません」。原因は、[レコード型を右から調べる処理](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/elab.rs#L952-L965)と、[型引数を値の型として読むか行として読むかの分岐](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/elab.rs#L1093-L1121)にある。先に `b` を読むと `Tag` の引数が行と分かる。先に `a` を読むと `{Console}` をレコードとして読んで失敗し、[型エイリアスの試行](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/decl.rs#L103-L120)をそこで終える。残りのフィールドから手がかりを得る機会が消える。[Diktor 側の走査](https://github.com/mishinaha/diktor/blob/064449a706582f28f1fec527c4b7c96e8248fd64/lib/elab.ml#L1046-L1055)も同じ方向だ。

未使用の型だけに起こる問題でもない。`callback1.kel` では、二つの関数を受け取り、順に呼び出す。

```keleut
type Id[A] = A
type Box[E] = {f: () => Unit @ Id[E], g: () => Unit @ E}
let call[E](r: Box[E]): Unit @ E = { r.f(); r.g() }
call({f = fn() => echoln("a"), g = fn() => echoln("b")})
```

この順なら `a`、`b` と出力する。型の `f` と `g` だけを交換した `callback2.kel` は `Id[E]` のカインドで拒否される。第3.3節には `@ Id[E]` 自体が推論の手がかりにならないとあるが、もう一方の `@ E` は同じ宣言の中に残っている。

もう一系統は、型クラスやエフェクト宣言の中で同じ型構成子に `{}` と既知の行を渡す場合だ。`class1/2.kel` と `tag1/2.kel` がこれに当たる。型クラスとエフェクト、レコードとヴァリアント、未使用の型引数を持つ名目的な型と別名を組み合わせた8群について、4ラベルの24順列を調べた。各群とも受理12件、拒否12件。レコードとヴァリアントでは、受理される相対順が逆になった。別の宣言であらかじめ行と確定した対照群96件はすべて受理された。両実装は全288件で終了コードも出力も一致した。

この結果から、走査方向をそろえる変更だけでは不十分と判断する。同一宣言中の制約を先に集め、未決の引数に対する `{}` や `{Console}` の解釈、既知の行を要求する検査を保留する。型宣言群ではその依存先が解決した時点で再検査する。真の矛盾を見つけた場合と、まだ情報が足りない場合の区別が必要だ。既存の [transform.py](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/conformance/transform.py#L894-L923) は入力を4本加えるだけで両処理系とも4組すべての違反を検出した。

### 1.3　型クラスの本体でカインドの制約が失われる　高優先・既知 V362 の検証

[原典の規則](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/sample.kel#L412-L419)では、インスタンスのパラメータは対応する型構成子の引数が要求するカインドを持つ。[開発記録の V362](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/log/261218-3-record.md#L224-L227) にある疑いを、行以外の例でも確かめた。

```keleut
newtype Box[A] = Box(A)
type instance[A] Show[Box[_]] {
  let show(x) = { let y: Option[A[Int32]] = None; "ok" }
}
echoln(show(Box(1)))
```

`Box` のフィールドには値が入る。したがって `A` のカインドは `Type` であり、`A[Int32]` は不正な適用だ。ところが `wrong_kind.kel` は両実装で `ok` を出力する。`show(x: Box[A])` と仮引数の型を補っただけで、両方が拒否する。`used_kind.kel` では問題の局所変数を実際にパターン照合し、引数も結果に使った。同じ差が残った。

逆方向の例もある。`right_kind.kel` では、`Wrap[F,E]` が `F[E]` と `() => Unit @ E` を格納する。`F` は行を受け取り値の型を返す。インスタンス内の局所関数 `pp[T](v: F[T])` と分解パターンを組み合わせると拒否され、仮引数に `Wrap[F,E]` と書き足した版だけが `task` を出力した。

Rust は[登録時に対応を検査](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/decl.rs#L498-L535)しながら、[本体では make_rigids に None を渡す](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/decl.rs#L877-L886)。結果として[新しいカインド変数を作る](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/elab.rs#L3104-L3116)。Diktor にも[登録](https://github.com/mishinaha/diktor/blob/064449a706582f28f1fec527c4b7c96e8248fd64/lib/elab.ml#L5543-L5576)と[本体検査](https://github.com/mishinaha/diktor/blob/064449a706582f28f1fec527c4b7c96e8248fd64/lib/elab.ml#L5952-L5963)の間に同じ断絶がある。

対処として、対象の型構成子の引数のうち、インスタンスで束縛した個数だけ先頭からカインドを保存し、本体に引き渡す。部分適用したまま残す引数は含めない。型検査の誤りを示す証拠はあるが、この例で異なる型の値を実行時に取り違えた事実はない。

### 1.4　公開シグネチャで矢印の検査範囲が一定しない　中優先

[第15.2節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L1860-L1873)は公開シグネチャに入れ子の矢印の `@` を要求し、展開すると消える型引数も明記している。

```keleut
type Pure[X]: EffectRow = {}
type Callback[E] = () => Unit @ E
pub let f(g: () => Unit @ Pure[() => Unit]): Unit = g()
```

`public1.kel` は受理される。`g` の型を `Callback[Pure[() => Unit]]` と書いた `public2.kel` は、矢印に `@` がないとして拒否される。`Pure[() => Unit @ {}]` に直すと両方が通る。[Rust の検査](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/elab.rs#L537-L600)は矢印の引数型と結果型を調べる一方、行の中に立ち入らない。[Diktor のコメント](https://github.com/mishinaha/diktor/blob/064449a706582f28f1fec527c4b7c96e8248fd64/lib/elab.ml#L589-L594)にはその意図が明記されている。

公開 API の明示性を守るなら、行の中の型引数も走査するのが自然だ。使われない型引数を検査から外す設計を選ぶ場合も、表記の経路によらず同じ扱いにする必要がある。実際に未宣言の効果を起こせた事例ではない。

### 1.5　REPL で型の二重宣言を見落とす　中優先

次の4行を1行ずつ入力した。`split.repl` に収録した。

```keleut
module M { pub type M = Int32 }
type M = String
let x: M = "a"
let y: M = 1
```

両 REPL は2行目で衝突を報告せず、3行目を型不一致として拒否し、4行目で `y : Int32 = 1` を表示した。最初の二宣言を一入力にまとめるか、別入力で順序を逆にすると二重宣言を拒否する。

[第6.6節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L788-L804)と[第15.3節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L1881-L1888)が定める入力間の整合性に反する。[REPL の平坦化](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/session.rs#L333-L347)は今回の入力だけを対象とする。[コンパニオン型の登録時](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/decl.rs#L937-L980)には既存の型を調べるが、逆向きの[トップレベルの登録](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/decls.rs#L624-L652)で既存の別名を見落とす。永続する名前表で両方向の衝突を一つの規則にまとめ、宣言順と入力の分割を組み合わせて検査するのがよい。

## 2　言語設計の評価

### 行を共有する利点と、混同する代償

[同じラベルの順序を保存する規則](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L217-L228)には統一感がある。レコードに同名フィールドを重ね、外側だけを取り除く。タプルでは `_item` の重なりを要素の順序とする。入れ子の `run` ではいちばん内側の `Heap` が優先される。これらを同じ説明で理解できるのが利点だ。

一方、[内部のカインド](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/mod.rs#L104-L111)は行を一種類として扱う。`mixed_row.kel` は `{x: Int32 extends E}` の残りの行を返り値の関数の `@ E` にそのまま流す。`{x=1,y=2}` を渡すと、両処理系が `g : () => {} @ {y[Int32]}` と表示する。ソースにエフェクト `y` を宣言する構文はない。この例は[既知の設計課題 P314](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/log/261217-2-plan.md#L119-L127)が型表示に現れたものだ。

型検査器の行の単一化処理は共有したまま、少なくともデータの行とエフェクト行を区別する方がよい。リージョンの区別も同じ時期に設計する。ただし、これで第1.2項の問題が消えるわけではない。`Tag` の反例に行の混用はない。

### ライブラリ利用者が書ける型

高階型と型クラスの組合せは実際に働いている。`dict.kel` では `Pair[K,V]` を部分適用し、インスタンスの前提 `K: Show` とメソッド側の制約 `A: Show` を同時に使った。出力は `key : 1` と `2 : true` で、両ライタの KIR も一致する。別々の由来を持つ同じクラスの辞書を正しく使い分けた。

ところが次の値を公開しようとすると、言語が自ら推論した型を書き表せない。

```keleut
pub newtype Compose[F[_], G[_], A] = Compose(F[G[A]])
let value = Compose(Some(Cons(1, Nil)))
```

表示は `Compose[Option, List, Int32]`。これをそのまま `pub let value: ...` の型注釈にすると、`Option` に型引数が必要だと診断する。`Option[_]` もインスタンス対象にしか使えない。[第3.2節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L168-L172)と[第15.2節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L1860-L1865)が組み合わさった仕様上の制約である。期待カインドが既知の型引数位置で、必要な数の引数を残した型構成子を許すと、推論した型を API に転記できる範囲が大きく広がる。

同種の問題が後始末にもある。`let protect[A,E](f: () => A @ E): A @ E = finally_(fn() => (), f)` は拒否される。`f` に `@ {Finally extends E}` を書くと通る。[プレリュードの実装](https://github.com/mishinaha/diktor/blob/064449a706582f28f1fec527c4b7c96e8248fd64/lib/prelude.kel#L550-L558)に必要な印が、ライブラリの利用者にも見える。固定した行変数に任意の効果を足せば、同名の外側の操作を捕捉しかねない。後始末専用の仕組みを持つ価値を評価する際の、具体的な判断材料になる。

### 「純粋」の範囲と、状態の寿命

`region_ok.kel` では外側の参照を内側の参照に一時保存し、取り出した外側の参照だけを読むクロージャを内側から返す。外側で呼ぶと `7` が得られた。内側の参照を書き換えるクロージャを外に返す `region_bad.kel` は拒否される。[新しいリージョンを導入する処理](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/elab.rs#L2302-L2312)と[型変数のスコープ検査](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/unify.rs#L126-L171)が、クロージャを作った場所と捕捉した状態の寿命を正しく区別している。

`guard.kel` の出力は `PCR42` となる。操作節に入り、再開した本体が終了して後始末をし、操作節に戻ってから結果を加工する。`pure.kel` では空の行 `@ {}` を明記した関数が `42` を返す一方、後始末の `panic` を抑制した診断が標準エラーに出る。これは[巻き戻し](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L1604-L1672)と[後始末](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L2186-L2220)の規則に適合する。空の行は外側に残る効果がないことを表す。終了性、失敗しないこと、診断を出さないことまでは導けない。最適化で未使用の関数呼び出しを除去するには別の根拠が要る。

### 構文と標準環境

`#Ok(x)` と名目的な `Some(x)` をソース上で区別する判断や、代入を持たず更新と拡張を分ける判断には、名前解決の前に式の形を読める利点がある。反面、[`{x}` はブロック、`{x,}` はレコード](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L403-L427)という違いは一文字に意味が集中する。単一フィールドの例では `{x = x}` が最も誤読しにくい。

[名目的なコンストラクタ](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L934-L947)では、`newtype Pair = Pair(x: Int32, x: String)` が受理される。`Pair(x = 1, "ok")` は通るが、`Pair(1, x = "ok")` は二重指定になる。名前は[先頭の一致](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/types/elab.rs#L1739-L1750)を選ぶ。レコードのようにラベルを剥がす操作もないため、コンストラクタに限って宣言時に重複を診断する方が単純だ。

[文字列は任意のバイト列](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L338-L347)であり、[外部関数の実行範囲](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L2222-L2261)は狭い。文字単位の操作を前提とする用途には、妥当な UTF-8 を表す型や変換関数が欲しい。[設計原典](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/sample.kel#L740-L810)の並行処理は、[現行の標準環境](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L1692-L1698)と分けて評価した。スタブ付きで型検査に通ることは、タスクの中断や資源の解放が実装された証拠にはならない。

## 3　実装の評価

### KIR の境界が効いている

[構文解析表](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/tools/gen_tables.ml#L1-L17)は Diktor の Menhir 文法から生成し、Rust の意味動作は別に書いている。KIR をテキストとバイナリで固定し、フロントエンドと評価器を交差させて比べられる。型検査までの差と、コード生成後の差を切り分けるうえで有用な構造だ。

[KIR の操作節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/IRSpec.md#L763-L777)では、再開不能な N、再開がすべて末尾にある T、一般の G を分ける。読み手が分類を計算し直すため、書き手の印だけに頼らない。Rust は[フレーム割り当ての前後で LIR を検証](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-lir/src/lib.rs#L168-L212)し、[操作節で継続を使用したかどうかと巻き戻し](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-lir/src/effect.rs#L385-L509)を共通の中間表現に置く。特に `cancel` の順序のような誤りやすい規則をバックエンドごとに書く必要が減る。

代償もある。Rust 内の各バックエンドが一致しても、共通の変換が誤れば全部が同じように誤る。Diktor の構文木評価を残す理由はここにある。型検査側では両実装の手順そのものがよく似ているので、さらに独立した検査原理が要る。

### タプルの選択が中間レコードを作る　既知 V333 の原因を切り分けた

[第8節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L862-L887)は、`t._N` を `_item` を N 個取り除いた後の選択として説明する。実装はこの等価性を文字どおりに実行している。[フロントエンド](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-front/src/actions.rs#L523-L541)は除去の列を作り、[LIR への変換](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-lir/src/record.rs#L124-L159)はレイアウトが未知のとき除去を一つずつ残す。[実行系](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-rt/src/ctx.rs#L445-L492)はそのたびにフィールド列をコピーして、新しいレコードを作る。

[既存の観測](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/log/261217-2-plan.md#L121-L126)は添字64付近の段差に注目していた。今回は、タプルを関数の引数として渡してレイアウトを未知にした。すると2要素で既に1回、8要素で7回、64要素で63回、100要素で99回の `rec_restrict` がループ本体に現れた。末尾まで取り除く際のコピーの総量は要素数の二乗に比例する。64は[既知のレイアウトを保存する上限](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/keleut-lir/src/record.rs#L19-L30)であり、この経路の発生条件ではない。

8要素の末尾選択は `rec_restrict` 7命令に続く `rec_field … _item 0`、同じ結果の `let (_, _, _, _, _, _, _, x) = t` は単一の `rec_get … 7` だった。Rust インタプリタで同じ要素を1万回加算し、あらかじめ出力した KIR の起動から終了まで測った。各1回の予行後に順序を混ぜた5回の中央値は次のとおり。

- 8要素で末尾の添字選択は14.28 ms、分解は6.67 ms。
- 64要素で239.40 ms と7.52 ms。
- 100要素で499.26 ms と6.84 ms。先頭を選ぶ対照は7.02 ms。

プロセス起動と KIR の読み込みを含む、この機械での比較である。絶対時間より命令列の差の方が再現しやすい。LLVM JIT と WasmGC の速度は今回測っていない。

修正候補は、同じラベルの除去が連続し、途中の値を他で使わず、最後にそのラベルを選択するとき、[既存の rec_field の第 n 引数](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/doc/lir.md#L728-L735)にまとめることだ。元の式は1回だけ評価する。同名ラベルの順序、開いたレコード、先頭が `_item` でないシェイプを試験に含める。一般のレコードで無条件に `rec_get N` にすると、別のラベルが混じる場合に誤る。

### 実行の契約に残る境界

- 数値。`sin18.kel` では Diktor と Rust がバイト単位で同じ KIR を生成した。その一つを両方で読むと、`sin(18.0)` はこの環境で `-0.750987246771676` と `-0.7509872467716762` に分かれた。前者との等値を条件にすれば出力は `A` と `B` になる。[第17節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L2235-L2240)と [KIR 仕様](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/IRSpec.md#L38-L45)が許す差である。数値の許容誤差は後段の制御の違いにもなるので、再現性を約束する範囲は明示したい。
- 資源不足。[第15.5節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L2021-L2045)はメモリ不足も実行時エラーとし、巻き戻し、終了3、出力の書き出しを定める。[KIR の例外規定](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/IRSpec.md#L48-L74)には V8 ヒープ枯渇時の70、LLVM 内部などでの異常終了134もある。[WasmGC の既知例 V336](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/log/261217-3-record.md#L216-L224)は、最適化後に実際のフレームが見積もりを超えた記録だ。これらは文書とソースからの評価で、今回の実測には含めない。言語が処理できる資源上限とホスト側の異常終了を利用者向け仕様でも区別し、後始末の保証がどこまで届くかを同じ節に置くのがよい。

## 4　試験の信頼性と開発の優先順位

### 数が多いことと、独立な証拠が多いこと

既存コーパスから変換器が作った5,859組では、Diktor と Rust インタプリタのどちらも新たな違反を検出しなかった。ラベル順の試験は139組で、両方が受理されたのは92組だった。今回の4組を同じ試験器に与えると4組とも違反を検出した。今回の問題に関しては、比較の仕組みは既に役割を果たす。既存入力には、別のフィールドにカインドの決め手を持つ例が足りなかった。

もう一つ、期待値の扱いには注意が要る。`norm.t` は成功したプログラムに `実行時エラー: A` と出力させ、期待値をわざと `実行時エラー: B` にした。`kconform expect --verbose` は生の差を表示した後、差分0件、終了0となった。[正規化処理](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/crates/kconform/src/normalize.rs#L37-L69)は診断の種別に続く文字列を落とす。[既知の制限](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/conformance/README.md#L268-L277)であり、同じライタの Rust バックエンド間の比較には適用されない。通常のプログラムについて、コマンド単位で標準出力をバイト比較し、必要な診断だけを別に正規化する経路があれば、現在の結合出力の検査と両立する。

[変換器の判定](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/rustkeleut/conformance/transform.py#L872-L891)にも小さな盲点がある。両側が同じ異常終了コードと同じ標準出力なら、予期しない終了コードを検査する前に `same` を返す。これは静的に確認した分岐で、今回の5,859組に内部エラーが混入したという主張ではない。無条件に失敗とする終了コードを同一性の判定より前に調べると、共通の異常終了を見落とさずに済む。

### コーディングエージェントによる開発への所見

作業記録は細かく、反証できたこと、未決事項、既知の逸脱を残している。V363 を既存の成功試験から追えるのは、その価値をよく示す。ただし「現行の差が残っていることを確かめる試験」と「仕様を満たすことを確かめる試験」の意味は逆だ。前者だけを合格条件にすると、正しく直したときに試験が赤くなる。記録する試験に加え、仕様上の期待値と現時点での失敗理由を結び付け、予期せず成功したときにも知らせる方式が適している。

[第18節の形式化計画](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/log/261218-1-plan.md#L384-L404)に対しては、まず「ラベルの順序を替えても、集めたカインド制約の解が変わらない」ことを小さな独立モデルで扱う案を支持する。宣言的な規則の証明と、実装がその規則どおり制約を集めることの検査は分ける。第18.2節には値制限、数値の既定化、閉じた行を開く規則、辞書選択が絡む。これらを省いた核だけで証明できても V363 には届かない。

[現行 CI](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/.github/workflows/ci.yml#L5-L10)の起動は手動と `ja/ci/**` への push である。`ja/bleeding` に対しては、今回の小さな対照例と型検査、短い変換試験だけでも常時実行する価値がある。高コストの全構成試験には現行の別起動を残せる。

優先順位の判断基準は、利用者がどこで異常に気付けるかだ。値が変わって正常終了する問題を最初に置く。次が不正な宣言の受理と、表記だけで起こる拒否である。公開型の表現力と実行コストの予測可能性は、その次に効いてくる。Keleut の強みを損なわずに小さくできるのは、機能の数よりも、同じ型を別の場所に書いたときだけ必要になる例外規則の数だ。

## 検証記録と限界

- GitHub 上の対象コミットと、固定されたサブモジュールの仕様、ソース、試験、開発記録を照合した。現行言語の判定は [LangSpec 第1節](https://github.com/mishinaha/keleut/blob/9d94083ff3a53ff31bcd6c5e5affe8aaad830c72/doc/LangSpec.md#L3-L12)と原典に従った。すべての履歴やソース行の網羅的監査ではない。
- 実行ファイルは [CI 実行 50620115218](https://github.com/mishinaha/keleut/actions/runs/50620115218) の成果物を使用した。33ジョブの成功を GitHub 上で確認した。[ビルド元から対象までの差分](https://github.com/mishinaha/keleut/compare/b11cf4336d53cd74005903d95ee187ad88f3018d...9d94083ff3a53ff31bcd6c5e5affe8aaad830c72)は文書と CI コメントのみ。取得した ZIP の SHA-256 を成果物記録と照合した。
- この環境では Rust と OCaml のコンパイラによる再ビルドは行っていない。LLVM 22 がないため、未使用の LLVM 関数は呼ばれると即座に停止するローカルの代替ライブラリを用い、Rust 版は JIT を呼ばない経路に限定した。WasmGC は生成まで確認した。Node は24.24.0で要求版26.9.0に達しない。LLVM JIT と WasmGC の実行結果についての独自の追試はない。
- README の例は Diktor、同 KIR 経由、Rust インタプリタで `skipped -1`、`total 7`。原典はスタブ付きで両者が型検査に成功し、型表示も一致した。
- Diktor の91ファイル、4,651コマンドを `dk,dk-ir,kf,ki,x-ir,kr-ki` の6構成で比較した。期待値比較27,906件、未登録差分0、既知差分124、失敗0。正規化前の不一致は62件。すべてを独立した言語機能の試験とは数えない。
- 既存の1,590入力から、KIR 往復試験の対象842件が通過し、対象外748件。固定標本は19件すべて通過。別途、実行系の9ファイルで900比較を行い、既知差分58、未登録差分2。2件とも `bytes.t:106` の同じ準備操作が環境の Unix ソケット作成制限により失敗し、意図した処理系の出力エラーを検証できなかった。
- 独自に生成した2〜5段のハンドラ1,400本を、ガード、末尾・非末尾の再開、再開の省略、後始末、実行時エラーを含めて照合した。Diktor 直接評価と Rust の `--gc-stress --no-yield-prune --max-depth 999` では正常677、実行時エラー723。Diktor の KIR 経由と Rust インタプリタの深さ上限をそれぞれの入力でそろえた場合は正常501、実行時エラー899。各条件内の標準出力、標準エラー、終了コードは全件一致した。同じ1,400本の WasmGC 生成にも成功した。
- 添付資料には小さなソース34本、対話3通り、生成器、実行記録、修正後の挙動を確認する回帰試験を収録した。回帰試験は現時点で60判定のうち26判定が失敗する。複数の経路で同じ問題を調べた結果である。
