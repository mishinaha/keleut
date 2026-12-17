# Keleut 言語仕様・処理系レビュー

2026年12月16日　｜　[mishinaha/keleut・ja/bleeding・90eac7e](https://github.com/mishinaha/keleut/tree/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00)　｜　[Diktor・cf77e08](https://github.com/mishinaha/diktor/tree/cf77e08f279a6ec99b1991650412f174f620aeed)

## 結論

Keleut の設計で最も成功しているのは、関数が呼び出し側に何を要求するかを、局所的な実装の選択から切り離せた点だ。可変配列を使う型推論器も、途中で中止できる走査も、呼び出す側には必要な操作だけを見せられる。さらに、処理を再開しないとき、資源はどの順序で解放されるかまで、型と操作節から読み取れる。

一方、二つの等しい型を交換しても同じプログラムとして扱われるという、より基礎的な約束がいくつかの場所で崩れる。最も重要な反例はわずか3行である。型注釈のフィールド順を入れ替えるだけで、構造的な `Eq` を導出できるかどうかが変わる。実行コードを一文字も変えずに再現する。

私が安定版の判定で重く見る順序は次のとおりだ。

1. 型の同一性と名前解決。等価な注釈での受理の変化、単独で通るファイルが import で失敗する現象、標準のエフェクト名を修飾できない問題は、ライブラリの利用者に及ぶ。
2. 実行物の信頼性。Wasm のビルドが成功しても、指定された実行環境が読み込めない例がある。起動に必要なスタック量とは別件である。
3. 実装上の費用と診断。一つの関数内で、効果行の検査に使う型ノードの数が局所式の個数の二乗に比例して増える例がある。型表示からは、コールバックの効果が呼び出し元に伝わるかどうかを判別できない。

この報告でいう「受理」は、特記しない限り通常の型検査を指す。警告を拒否に変える `--strict-exhaustive` は別に記した。実測した挙動、規範との相違、設計に関する判断を区別してある。再現用ファイル名は付属アーカイブの `cases/` 以下に対応する。

### 調査の基準

[注釈付きプログラム](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/sample.kel#L1-L53) は設計の基準であり、[言語仕様 §1](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L3-L12) は両者が食い違えば前者を優先すると定める。実装範囲と現在の詳細規則は後者を読んだ。[並行処理](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1644-L1647) は構想の段階で、スタブを付けたサンプルの成功から動作を推定できない。KIR は [1.0 の意味と例外](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L1-L75)、Rust 内部の変換は [LIR 仕様](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/doc/lir.md#L1-L16) を基準にした。

過去のレビューで挙がった同名のモジュールとクラス、無修飾の操作選択、数値パターンの反例、循環する値の診断などは [M132〜M139 の修正記録](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/log/261216-4-record.md#L15-L35) と照合した。[M140](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/log/261216-5-rowclose.md#L9-L50) の修正例も再検査した。`row_order.kel` と `row_reversed.kel` は通常モードでは両方とも同じ意味の警告を出して `2` を出力し、終了0だった。厳格モードでは両方とも拒否された。以下の `Eq` の問題に `match` は登場しない。

## 1　型の順序で受理が変わる

### 1.1　構造的な等値比較を判定するのが早すぎる

通常モードで [§18.3](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L2297-L2310) の受理保存に反する。`eqxy.kel` と `eqyx.kel` を比較した。

```keleut
let same[A: Eq](p: {x: A, y: #A}): Boolean = p.x == p.x
let dup[T](v: T): {x: T, y: T} = {x = v, y = v}
echoln(show(same(dup(#A))))
```

このままでは Diktor、RustKeleut ともに「行変数を含む型 `#A | _R1` に Eq の構造的導出は適用できません」と拒否し、終了コードは1となった。2行目の返り値注釈だけを `{y: T, x: T}` にすると、両方とも `true` を出力し、0で終了した。右辺のレコード式は同じ順序のままにした。

`#A` の構築式は開いたヴァリアント行を持つ。しかし `dup` の両フィールドは同じ `T` である。`same` が `y` に要求する閉じた型 `#A` と一致すれば `x` も閉じる。`x` を調べた瞬間にはまだ自由だった行が、同じ引数の検査が終わる時点では決まる。[§9](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L886-L891) と [§12.5](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1288-L1302) を同時に満たす解がある。先に `let a: #A = #A` と閉じて渡せば元の順でも成功することは `same_closed.kel` で確認した。

処理の順序は次のとおりである。

1. [実引数の検査](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/elab.rs#L2389-L2406) が `unify(ty, expected)` を呼ぶ。
2. [行の単一化](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/unify.rs#L618-L637) は、一つのフィールドを単一化してから残りへ進む。
3. [型変数の束縛](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/unify.rs#L391-L411) がクラス制約をその場で移す。[構造的な制約の検査](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/unify.rs#L317-L333) は未解決の末尾を見た時点で拒否する。Diktor にも [同じ判定](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/lib/unify.ml#L459-L479) と [同じ走査順](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/lib/unify.ml#L878-L902) がある。

独立に `z: Int32` と `w: Boolean` を足し、返り値の4フィールドを全24通りに並べた。`x` の型を `T`、`Option[T]`、`{w: T}`、`(T, T)` とした4系列では、各系列とも `x` が `y` に先行した12通りがすべて失敗し、後続した12通りがすべて成功した。`T` が初めから `Boolean` の対照は24通りすべて成功した。計120入力で二つの処理系の答えは完全に一致した。`matrix.py` は入力と結果を保存する。

修正に当たっては、開いた行に対する制約を、同じ単一化で残る等式が解けるまで保留するのが自然だ。最終的に開いた行や、比較できないペイロードを含む行は従来どおり拒否する。ラベルを整列するだけだと、どの綴りを先に置いたかで誤った拒否が固定されうる。回帰試験には、並べ替えの一致に加えて「この組は受理して `true`」という判定を入れる意味がある。

### 1.2　入れ子の空型を再帰型と取り違える

```keleut
newtype Box[A] = MkBox(A)
let f(x: Box[Box[Never]]): Int32 = x match { case MkBox(MkBox(y)) => 0 }
```

`box.kel` では「このパターンには一致する値がありません」と警告する。節を `case _ if false => 0` とした `box_guard.kel` では、今度は `MkBox(_)` が漏れていると警告する。どちらも厳格モードで終了1となる。

照合対象を作れないという事実そのものは正しい。問題は [§11.2](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1045-L1055) が、値を持たない型を一つのパターンで受けるとき、どちらの警告も出さないと明記している点だ。`Box` の宣言には再帰がなく、内側の `Box[Never]` は有限の展開で空と分かる。

[型の値の有無を調べる箇所](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L748-L785) は、結果を型ごとに記憶する一方で、再訪の検出には型構成子名だけを使う。外側の `Box` を処理中なら、内側の `Box` も再帰とみなして値があると答える。[Diktor](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/lib/exhaust.ml#L1117-L1148) にも同じ分岐がある。この答えが [単一節の警告抑制](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L802-L842) を左右する。

`xy.kel` と `yx.kel` はその切り分けである。

```keleut
newtype Box[A] = MkBox(A)
newtype Alt = Bad(Box[Never]) | Good
let f(p: {x: Box[Box[Never]], y: Alt}): Int32 =
  p match { case {y = Good} => 0 }
```

`x` が先なら網羅漏れ、`y` が先なら警告なし。`Alt` の検査で先に `Box[Never]` が空と記録されると、結果が変わる。通常モードは両方0で、厳格モードは1と0になる。この区別は重要だ。非再帰の宣言は型引数を含めて展開し、宣言の依存グラフに実際の循環があるところだけ保守的に扱えばよい。非正則な再帰もあるので、単純に再訪キーを型全体へ広げるだけでは停止性を保てない。

## 2　行の共通化が名前の意味に及んでいる

### 2.1　単独で通るソースが import で拒否される

再現した中では、言語設計への影響が最も広い。`ghost7.kel` は、それ自体で完結した次のファイルである。

```keleut
pub effect Ghost = {ghost: () => Unit}
let f[R](x: #A | R): Unit @ R = ()
pub let g(): Unit @ Ghost = f(#Ghost)
```

単独で実行すると終了0になる。別のファイルに `from "./ghost7" import {g, Ghost}` とだけ書いて実行すると、読み込まれた側の3行目が「ラベル Ghost がありません」で拒否される。`f(#A)` に変えた `ghost8.kel` は両方で通る。入出力も初期化の副作用もない。二つの処理系が同じ結果を返す。

`R` はここで、構造的なヴァリアントの残りのケースと、関数が起こすエフェクトの行を兼ねている。起点で宣言したエフェクト `Ghost` の内部名は `Ghost`、読み込まれた単位では `%1.Ghost` になる。一方、構造的ラベル `#Ghost` の名前はどちらでも `Ghost` である。構造的な名前と宣言に属する名前が、起点でだけ一致してしまう。

- [単位名を付ける処理](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/decls.rs#L229-L244) と [単独のエフェクト名](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/elab.rs#L1363-L1386) および [波括弧内のエフェクト名](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/elab.rs#L1454-L1469) の処理 に対し、[ヴァリアント式](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/elab.rs#L2134-L2150) はラベルそのものを登録する。
- [行の合成](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/elab.rs#L982-L1038) と [Diktor の対応箇所](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/lib/elab.ml#L1099-L1138) は、和の末尾で行の由来を区別しない。
- `lib.kel` は `type Answer[R] = #No | R` と宣言し、`Answer[{Log}]` の値に `#Log` を入れる別の再現例である。単独では受理、`main.kel` 経由では拒否になる。`libeq.kel` と `maineq.kel` では `#No` を使って両方を通し、`answer == answer` の KIR を出した。比較辞書には実際に `Log` と `"%1.Log"` が現れた。標準の `Console` を使う対照 `libstd.kel` は両方で受理された。

### 2.2　網羅性検査がソースに書けないラベルを示す

```keleut
let f[R](r: {extends R}): #A | R = #A
let x = f({x=1})
echoln(x match {case #A => "ok"})
```

`mixed9.kel` の推論結果は `x : #A | #x(Int32)`。警告は「たとえば `#x(_)` が漏れています」と言い、プログラムは `ok` と出力する。ところが `mixed8.kel` でその節を足すと字句エラー、終了2になる。[§2.2](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L39-L54) が `#` の後ろに大文字を要求するためだ。`mixed7.kel` では同じ方法でレコードの行を関数の効果行へ移し、未宣言の `@ {x[Int32], z[String]}` を表示させられる。

[行の種類を区別しないこと自体は既知の V26](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/doc/log/260919-2-m29.md#L107-L111) である。上の結果で重要なのは、それが名前解決や利用者向けの診断にも現れる点だ。`h.kel` では `type Output: EffectRow = {Heap[Int32]}`、`type V = #A | Output` と書き、`#Heap(42)` を構築、照合して `42` を取り出すこともできた。これは実際にヒープへのアクセス権を得たことを意味しない。リージョンの脱出や、型の違う値の読み出しは確認していない。

設計としては、行の書き換え、同名ラベルの順序、末尾変数の単一化は共用する価値がある。一方、レコードのラベル、構造的なケース、宣言されたエフェクトは名前の同一性を決める規則が異なる。行変数にどの用途が許されるかを追跡し、異なる用途を結び付ける宣言をそこで診断するのがよい。エフェクト行の別名だけを禁止しても、最初の3行には別名が一つもない。

### 2.3　`Heap` の型引数で別名展開の前後が一致しない

```keleut
type R: EffectRow = {Print}
let a(x: () => Unit @ Heap[R]): Unit = ()
a(fn() => ())
echoln("x")
```

`heapvariant.kel` は `x` を出力する。`Heap[R]` だけを `Heap[{Print}]` に展開した `heapvarianta.kel` は、エフェクトラベルをレコード型の位置に置けないとして拒否される。さらに簡単な `heap1.kel` では、処理系が表示した `Heap[{Print}]` をそのまま書き戻しても通らない。`Ref[R, Int32]` は `Type` が必要な位置に `Row` が来たと、正しく拒否された。

[§14.1](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1653-L1662) は `Heap[Int32]` を明示的に許す。`Int32` のカインドはリージョン変数と同じ `Type` である。ここで渡した `R` は行のカインドを持つ。`Type` と行の区別が [§3.3](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L187-L199) と [§18.4](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L2312-L2333) の要求どおりに働いていない。[Rust の eff_label_arg](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/elab.rs#L1328-L1341) と [Diktor](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/lib/elab.ml#L1666-L1675) は型の読み取りだけを行い、ここで値型のカインドを確認しない。`Heap` の引数について `Ref` と同じカインド制約を課すのが小さく明確な修正になる。

## 3　名前解決と構文

### 3.1　修飾しても選べない候補が診断に出る

`collision.kel` で `pub module M { pub type Console = Int32 }` と宣言し、利用側で `from "./collision" import M.Console` と書く。

- `short.kel` の `perform write("hi\n")` は標準出力に `hi` と書く。
- `full.kel` の `perform Console.write("hi\n")` は「未知のエフェクト: Console」で拒否される。
- 同名の操作を持つ `effect File = {write: (String) => Unit}` を加えると、`help.kel` の無修飾の呼び出しは `Console.write` か `File.write` に修飾せよと指示される。前者に従った `full2.kel` はやはり拒否される。
- `control.kel` のように `M` を import して型の短い名前を導入しなければ、`Console.write` が通る。

[型の import](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/units.rs#L521-L534) は単位の別名表に `Console` を登録する。[修飾された操作](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/elab.rs#L2506-L2552) はその表を引く。一方、[無修飾の候補](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/decls.rs#L752-L758) は、[内部名に接頭辞のない標準エフェクトを常に可視](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/decls.rs#L407-L424) とする。二つの規則を組み合わせると、参照できない名前を処理系自身が提案してしまう。

[§15.4](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1927-L1961) と [§16.1](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L2035-L2041) は標準環境の暗黙の import、トップレベルの再宣言禁止、値の探索順を定める。モジュールのメンバーを短い名前で import する場合にも、標準型・エフェクト名と衝突した時点で拒否し、`import M` と書けば使えると案内する方針なら説明が簡単だ。隠すことを許す場合も、提示する候補を修飾名として引き直す試験は必要になる。

### 3.2　同じ `Never` の綴りで後始末の時点が変わる

上の問題が実行順にまで及ぶ例だ。`module.kel` は `pub module M { pub type Never = Int32 }` の1行だけである。

```keleut
from "./module" import M
effect Fail = { stop: () => Never }
let x: Int32 = finally_(fn() => echoln("cleanup"), fn() => perform stop()) handle {
  case stop() => { echoln("handler"); 42 }
}
echoln(show(x))
```

`stop.kel` の出力順は `cleanup → handler → 42`。先頭行の `import M` を `import M.Never` にした `restart.kel` では `handler → cleanup → 42`。両方とも5経路で成功した。KIR の操作節も前者が `N`、後者が `T` である。

理由は明瞭で、後者の `Never` は `Int32` の別名になっている。[§13.6](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1554-L1584) は、再開しない操作では節の本体を評価する前に継続を破棄し、再開可能な操作を再開せずに終える場合は節の値が決まった後に破棄すると定める。この実行順は規則どおりであり、二つの import の同値性を仮定してはいない。それでも、資源解放の時点を見積もるときに標準型の綴りだけを信頼できない代償は大きい。

同じ現象は `std_shadow_original.kel` と `std_shadow_width.kel` にも現れる。`M.Int32` が `Int64` の別名なら、`let n: Int32 = 2147483647` に続く `n + 1` の結果は、`import M` では `-2147483648`、`import M.Int32` では `2147483648` になる。

### 3.3　ヴァリアントに明記した `()` が消える

```keleut
let a: #V(Int32) = #V(())(42)
a match { case #V(v) => echoln(show(v)) }
```

`variant.kel` は `42` を出す。両処理系の構文木ではすでに `(#V 42)` になっている。ところが `let u = ()` として `#V(u)(42)` と書いた `variant_name.kel` は、構築済みのヴァリアントを関数として呼ぼうとするため、型エラーになる。

[呼び出しの左結合](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L353-L365) と [一つのペイロードを持つ規則](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L884-L891) から、前者も後者と同じ二段の適用になるはずだ。[Diktor の文法アクション](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/lib/parser.mly#L253-L290) と [Rust の call](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/actions.rs#L597-L611) は、まだ引数リストを読んでいない裸のラベルの印に `RecordEmpty` を使う。これは明示した `()` の構文木でもある。最初の引数リストを消費した事実を保持するだけで、ペイロードの値に依存せずに区別できる。

### 3.4　改名の規則は同時束縛を除外する必要がある

[§18.1](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L2220-L2236) の4条件に、[§11.1](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L931-L935) の同時束縛の重複禁止が入っていない。`rename.kel` の `case op(x, y) => resume()` では変数をどちらも使わない。`y` を `x` に変えても参照の捕獲はないが、`rename2.kel` は拒否される。実装の拒否は妥当だ。改名の前提に「同じ引数列、パターン、再帰群などで同時に束縛する別の名前と重複しない」を加えればよい。

## 4　この言語でプログラムを書くと何が見えるか

### 4.1　局所状態と呼び出し側の責任

今回いちばん気に入った用例は、[Keleut で書かれた小さな型検査器](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/bench/programs/typecheck.kel#L199-L214) である。単一化のためのリンクとレベルを配列で、変数番号を参照で持ち、推論の失敗を `TypeErr` で通知する。その外側の `check` は式を一つ受け取って文字列を返す。この一行の型で十分なのは、変更可能な状態の寿命と、失敗をどう報告するかの二つを、関数自身が引き受けたからだ。

実行すると、5経路とも固定例には `(Int -> Int)`、生成した12,000式には `10969 1031 77314` を返した。後者は成功数、失敗数、結果のバイト数の累計を 1,000,003 で割った余りである。これは Keleut 自体の型検査に失敗した件数ではない。

切り分けのため、`ref_fold.kel` ではリストから正の要素だけを加算し、それ以外をどう扱うかは `note` という操作で外へ尋ねた。`run h` で `Ref` を隠し、`note` を外に残す。型検査器が返すのは次の型だ。

```text
sum_positive : (List[Int32]) => Int32 @ {Record}
```

ここで `Record` はこの例で宣言したエフェクト名である。呼び出し側で `note` を受けて表示してから再開すると、5経路とも `skip -1`、`7` と出力した。局所的な蓄積と、負数に出会ったときの処置とを、別々の人が変更できる。

代償もはっきりしている。[§14.1](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1651-L1695) では、標準の参照操作は最も左の `Heap` を使う。外側の参照を持ったまま内側の `run` に入ると、外の参照をそこから直接更新することはできない。型変数 `h` を明示していても、使うヒープをその都度選べるわけではない。局所性を優先するこの判断には賛成する。二つの作業領域を同時に使う例は、領域を一つにまとめる版と、内側の計算を値として返してから外を更新する版の両方が教材になる。

### 4.2　制御が戻らない二つの場合を分けたのは正しい

`order.kel` は一つのエフェクトに二つの操作を宣言する。

```keleut
effect Exit = { stop: () => Never, pause: () => Unit }
let invoke(f: () => Unit @ {Exit, Finally, Console}): Unit @ Console =
  finally_(fn() => echoln("close"), f) handle {
    case stop() => echoln("stop")
    case pause() => echoln("pause")
  }
invoke(fn() => perform stop())
invoke(fn() => perform pause())
```

結果は `close → stop → pause → close`。どちらの節にも `resume` はない。それでも `stop` のときは、節に入る前に資源を解放できる。`pause` のときには、節自身が再開する機会を持つ。節が再開せずに値を返したところで、初めて継続を捨てる。この差を `Never`、[巻き戻しの規則](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1554-L1621)、[プレリュードの finally_](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/lib/prelude.kel#L550-L558)、[KIR の節の分類](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L756-L771) が一貫して表している。

さらに `unwind.kel` では、再開を囲む位置に別のハンドラを置いた。内側の後始末がゼロ除算で失敗しても、外側の後始末が実行され、その中の `ask` には再開側で設置したハンドラの `7` が返る。最外のハンドラなら `1` を返すはずである。標準出力は `G1 → Z → C1 → C2=7 → N → G3 → G2 → 115`、標準エラーにはゼロ除算の抑制記録が1件だった。これが一致することには、単なる末尾再帰の速度以上の意味がある。途中で失敗したときにも、どの環境が資源を片付けるかをプログラマが推論できるからだ。

[§13.5](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1523-L1552) が `resume` を自由に保存できない構文としたのも妥当だ。ただし、同じ継続を二度使う経路は実行時にエラーになる。`effects.py` は内側の操作節、処理本体、外側の操作節を各5通り組み合わせる。125件について、標準出力と標準エラーを合わせた列と終了コードが5経路ですべて一致した。100件が正常終了、25件が実行時エラーである。Rust のインタプリタと JIT では `--gc-stress` を付けた。これは経路間の一致を調べた試験で、125件すべてに独立した意味論から期待値を付けた試験ではない。

### 4.3　効果の表示でいちばん重要な情報が失われる

```keleut
let apply[E](f: () => Unit @ E): Unit @ E = f()
let skip[E,F](f: () => Unit @ E): Unit @ F = ()
```

両方の型を尋ねると、どちらも `(() => {}) => {}` と表示される。二つの `{}` はどちらも `Unit` を表す。`apply` は引数の効果を呼び出し側へ伝え、`skip` は伝えない。`noisy` を `Console` を要求する関数とすると、`@ {}` の関数内で `skip(noisy)` は成功し、`apply(noisy)` は拒否される。`display1.kel` と `display2.kel` がこの一対である。

これは [§13.1](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1347-L1350) と [表示の実装](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/show.rs#L315-L322) が一致して起こる。変数しか持たない行を省くと、同じ変数が二度出たという関係まで消えるからだ。型を見る主な理由の一つは、関数をどこに渡せるかを知ることである。完全表示では `(() => {} @ E) => {} @ E` と `(() => {} @ E) => {} @ F` を区別し、簡略表示でも少なくとも共有する変数は残したい。

[§13.2](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1370-L1428) では、最外の `@` の省略は非公開関数なら推論、公開関数なら空の行、`extern "C"` なら `Blocking`、`extern "prim"` なら新しい変数となる。加えて、[公開シグネチャの内側の矢印](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1810-L1818) では省略が許されない。公開境界で契約を明示する目的はよい。ならば、処理系が表示する型を契約の手本に使えることはとりわけ重要になる。

もう一つ、`@ {}` から読み取れることにも限度がある。`pure-log.kel` では、`pub let pure(n: Int32): Int32 @ {}` の後始末で `42 / n` を計算する。`pure(0)` は `17` を返し、同時にゼロ除算を抑制した旨が標準エラーへ書かれる。[§18 の観測範囲](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L2210-L2218) が定める標準出力と終了の種類には、この診断は含まれない。空の行は、呼び出し側に扱うべき操作を要求しないことを示す。停止性、例外的な終了の有無、診断が出ないことまでは保証しない。この点は最適化と将来の並行処理の設計に関わる。

### 4.4　構造の統一と記法

[同じラベルを重ねたレコードとしてのタプル](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L838-L864) は、位置と名前を一つの仕組みで表現する。`()`、空レコード、空タプルが同じ値であることも説明できる。ただし、次の二つの `_0` は異なるものを指す。

```keleut
let r = {_0=23, _item=45}
echoln(show(r._0))
echoln(r match {case {_0=x} => show(x)})
```

`tuple_issue.kel` の出力は `45`、`23` である。ドットの後では最初の `_item` を選び、パターンでは文字どおり `_0` というフィールドを選ぶ。[設計例](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/sample.kel#L157-L204) と規則から説明できるものの、読み手には同じ名前が二つの意味を持つ。`_` と数字だけのフィールド宣言に警告を付ける程度でも、事故を防ぐ効果はある。

[文字列](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L316-L328) については、バイト列と文字の区別が問題になる。`String` の部分列が不正な UTF-8 になっても値として扱えるので、ソース、外部入出力、バイナリの試験に都合がよい。反面、利用者が「先頭の一文字」を取り出す操作は単なる切り出しでは済まない。バイト列の基本操作を維持し、妥当性を検査した文字列の走査をライブラリの別の入口として提供するのが自然だ。


### 4.5　高階型と効果多相を組み合わせる意味

[§12.2](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1196-L1215) は、インスタンスを型かクラスの宣言元に限り、一つの組に一つだけ認める。ライブラリの組み合わせによって既存の比較の意味が変わる余地を小さくする規則である。一方、[§12.3](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1216-L1238) の `Functor[F[_]]` に効果行 `E` を受け取る `map` を置いた例には、別の注意が要る。

`traversal.kel` では、入力を `[1, 2]` とし、`f` は引数を表示して1を足し、`g` は引数を表示して2倍する。同じリストを二度走査する `map(map(xs,f),g)` と一度だけ走査する `map(xs,fn(x) => g(f(x)))` の結果はともに `[4, 6]` だった。だが出力は前者が `f1 → f2 → g2 → g3`、後者が `f1 → g2 → f2 → g3` である。

[設計例](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/sample.kel#L439-L460) のいうとおり、効果付きの `map` は走査の役割も果たせる。ここに表現上の経済がある。同時に、型が示すのは使いうるエフェクトであり、コールバックを何回、どの順に呼ぶかは型から決まらない。`Functor` という名前から、任意の関数について二つの `map` を一つにまとめてよいと推論すると、出力が変わる。ライブラリの契約に走査順と呼び出し回数を含めるだけの理由がある。


## 5　実装の評価

### 5.1　中間表現を二段に分けた効用

互換性を負う [KIR](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L1-L37) と、Rust の三つの実行系が共有する [LIR](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/doc/lir.md#L1-L17) を分けたのは、今後にも効く設計である。今回の反例の調査では、まず二つのフロントエンドが同じバイト列を出すかを調べ、次に一つのファイルを4経路で実行した。構文解析、型検査、KIR の書き出し、読んだ後の実行のどこで差が生じたかを、処理系を改造せずに判定できた。

LIR で評価したいのは、[再開点と GC の安全点](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/doc/lir.md#L191-L235) を区別し、[操作節を呼び出しへ変換する規則](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/doc/lir.md#L1169-L1188) と [継続の複製や復元に失敗した場合](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/doc/lir.md#L1274-L1295) まで書いた点だ。復元を終える前に継続を使用済みにすれば、メモリ不足のときにその中の後始末を失う。仕様は、全フレームを置いてから印を立てると明記する。読者には些細に見える一行が、失敗時の挙動を決めている。

また [yield の枝刈り](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/doc/lir.md#L1422-L1437) は、最適化を切るスイッチを持ち、インタプリタは起きないはずの中断が起きたら内部エラーにする。最適化に用いた仮定を別の実行系で検査するこの発想には、ほかの最適化にも使える価値がある。

ただし、独立性には限界がある。Rust の LR 表は [Diktor の文法から生成](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/tools/gen_tables.ml#L1-L12) され、型検査も二つの実装で同じ手順をたどる。三つの Rust バックエンドは一つの変換器を共有し、[JIT もエフェクトの処理にインタプリタの機構を使う](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-interp/src/native.rs#L65-L70)。5経路が一致したとき、どの部分に独立の証拠が増えたかを分けて解釈する必要がある。

### 5.2　Wasm のビルド成功後に読み込みが失敗する

`wide.py` は、すべての要素が `1` のタプル `p` を作り、先頭を `2` に変えた `q` と比較する。比較結果は最初の一要素だけで偽と決まる。

- 要素数10,000。KIR の検証、Diktor の KIR 評価器、Rust のインタプリタ、JIT、Wasm が成功し、実行結果は `false` だった。
- 要素数10,001。KIR の検証と Wasm のビルドは成功する。Diktor、インタプリタ、JIT の出力は `false`。Node 26.9.0 の `WebAssembly.validate` は生成物を拒否し、付属の起動スクリプトも `keleut run --backend wasm` も終了70となった。エラーの要点は `Requested length 10001 for array.new_fixed too large, maximum is 10000` である。
- 同じ10,001要素で、比較式だけを `p._0 == q._0` に変更。Wasm の検証、実行とも成功した。

[通常の値の配列](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-wasm/src/func.rs#L1178-L1201) は [1,000要素](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-wasm/src/func.rs#L98-L100) を超えると配列を確保して一つずつ書く。一方、[構造的辞書のラベル配列](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-wasm/src/func.rs#L1821-L1835) は常に `array.new_fixed` を出す。`handlers.py` は独立に、同じエフェクトへの操作節を10,000個から10,001個に増やして同じ失敗を再現する。実際に呼ぶのは最初の操作だけだ。[操作番号と節の分類の配列](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-wasm/src/func.rs#L2264-L2282) も同じ命令を無条件に使う。

大きな整数配列を作る共通の処理にも、確保してから各要素を設定する経路が要る。修正の合格条件は、境界の両側でビルドが成功し、対象の Node でモジュールを読み込め、ほかの経路と同じ答えになることだ。これは次に述べる意図的な制限や、実行スレッドのスタックの予約失敗とは原因が異なる。

### 5.3　既知の制限が互換性の約束から抜けている

`arity1032.kel` は1,032個の引数を取り、最後の `1031` を表示する。`arity1033.kel` の1,033個では、Wasm だけが終了70になり、ほかは `1032` を表示する。両者とも、各フロントエンドの出力はバイト単位で一致する。

[32個を直接渡し、残りを1,000個まで配列にする上限](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-wasm/src/lib.rs#L50-L62) は [明示的に検査](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-wasm/src/lib.rs#L966-L972) しており、[開発記録](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/log/261024-3-record.md#L3643-L3647) にもある。しかし [KIR 1.0 の同一結果保証と例外](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L36-L75) からはこの制限を知り得ない。利用者に重要なのは、ある実行系向けに出力できるかどうかだ。実装の能力を記述する箇所に、この上限が LIR の一呼び出しに対して課されることを明記する価値がある。

### 5.4　効果行を閉じ直す過程で、比較のたびにメモリが残る

`memory/gen-rows.py` が作るプログラムは、先頭に `let g(): Unit @ {} = ()` を置き、一つの関数本体の中で、次のブロックを N 回繰り返す。

```keleut
{ let f = if true then g else g; () }
```

計測対象は実行前の型検査だけである。N を 500、1,000、2,000、3,000 と増やした。Linux の `wait4` が返す子プロセスごとの最大常駐メモリを、各3回の中央値で示す。単位は KiB。

- Rust、一つの関数に収めた場合は 64,504 → 83,812 → 158,332 → 278,896。
- Rust、同じブロックをトップレベルに分けた場合は 58,904 → 61,020 → 67,376 → 71,548。
- Rust、一つの関数で、両方の `g` を `g()` に変えた場合は 59,404 → 62,000 → 68,444 → 74,448。
- Diktor、一つの関数に収めた元の例は 9,500 → 11,356 → 14,408 → 17,696。

最後の N でもソースは114,041バイトにすぎない。起動時の費用やメモリ管理の差を含むので、処理系間の単純な倍率より、同じ Rust バイナリでブロックを分けただけの差が重要である。

[閉じた効果行を開く処理](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/elab.rs#L408-L454) は、開いた末尾を `opened_rows` に記録する。閉じ直すときはこの一覧を複製し、最初から候補を調べる。[一覧を区切る位置](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/decl.rs#L1324-L1332) は個々の局所式より外側だ。そして、候補の識別子を比較するための `tvar(rv)` が [型ノードを作り](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/mod.rs#L551-L553)、[型の格納領域へ追加する](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-front/src/types/mod.rs#L511-L516)。[Diktor の実装](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/lib/elab.ml#L463-L494) も線形探索をするが、比較用の値をすべて同じ表に残す構造ではない。

ソースの一時コピーだけに計数処理を加えた。該当の `tvar(rv)` の呼び出しは 250,000 → 1,000,000 → 4,000,000 → 9,000,000 回、すべて正確に N² 回だった。この環境ではノード一つが24バイトなので、最後の例ではこの箇所だけで計216,000,000バイト相当の型ノードを追加する。N が3,000のままトップレベルに分けると3,000回、`g()` に変えると0回だった。差分と記録は `memory/reclose-counter.patch`、`memory/counts.log` に収めた。

一覧を逆から調べる実験では900万回が3,000回に減った。この入力では探したいものが直近にあるためだ。一覧の複製も、古いものに当たるまでの探索も残る。まず候補の代表元を型ノードの新設なしに比較すること、次いで「使用時に開かれた末尾に由来する」という性質を、単一化とその取り消しに合わせて管理することを分けて検討できる。レベルの検査を省くと外側の型変数を早く閉じてしまうので、この条件は保存する必要がある。

### 5.5　構造的な等値比較に残った二次の仕事

[インタプリタ](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-interp/src/interp.rs#L1192-L1205) と [Wasm の実行時処理](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-wasm/src/rt.rs#L2252-L2270) は、今比較するラベルが同名の中で何番目かを知るため、先頭から直前までを毎回数え直す。全項目が等しく最後まで比較する場合、全ラベルが異なっていても、この部分だけで n(n−1)/2 回ラベルを照合する。これはコードからの計数であり、比較全体の実測時間ではない。

[KIR の辞書はラベルのバイト列順](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L687-L698) で、[検証器がそれを確認](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/kir/src/verify.rs#L614-L621) する。同じラベルは連続する。直前のラベルと同じなら添字を一つ進め、違えばゼロに戻すだけで、この計数は線形になる。実際のレコードから値を取り出す費用は別に残る。

ここで比較の順序自体は変更できない。`rev.kel` では `Y` の `Eq` を `???` にし、`{z = Y(1), a = 1}` と `{z = Y(1), a = 2}` を比較した。結果は `false`。次に `a` も等しくすると `???` に達して終了3となった。ユーザが書いた順にかかわらず `a` で先に短絡することを観測できる。[言語仕様 §12.5](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L1288-L1302) でも、KIR の規則を参照して、この順序を利用者が確認できるようにするのが望ましい。


### 5.6　辞書のメモ化を許す理由には、深さの条件が要る

[KIR §7.5](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L682-L685) は、同じ辞書の並びなら結果の再利用を観測できないと述べる。だが、[論理的な深さ](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L1024-L1038) は同じ辞書を渡すときにも呼び出し位置で変わる。[末尾位置の dictapp でも深さが増える](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L1058-L1070) からである。

```keleut
let s = show
let t = s
let v: (Int32) => String @ {} = t
let again(): (Int32) => String @ {} = t
echoln(v(1))
echoln(again()(2))
```

`memo.kel` の KIR は、`t` に同じ組み込み辞書 `Show[Int32]` を二度渡す。最初は深さ0で始まるので `t` とその中の `s` に深さ1、2で入る。二度目は `again` に入った深さ1から同じことをするので、`t` が2、`s` が3になる。`--max-depth 2` で実行すると全4経路が `1` の後に終了3、上限3なら `1`、`2` と表示して正常終了する。

`cache.kel` では二度目の `t` の結果を初回の `v` に手で置き換えた。上限2でも正常終了する。これは最適化案の反例である。現行のリーダにこの誤動作はなかった。外側の `dictapp` の深さだけ検査しても内側の `s` を飛ばすため不十分だ。省略するすべての深さ検査と失敗時の挙動が変わらない範囲で許す、と限定するのが妥当である。

### 5.7　浮動小数点の例外は終了状態にまで伝わる

`sincase.kel` は `sin(2.5)` の結果が `0.5984721441039565` と等しければ `yes` を書き、違えば `???` に入る。Diktor の両経路は末尾が `65` で終了0、Rust の3経路は `0.5984721441039564` で終了3になった。書き出した KIR は同じである。

[言語仕様 §17](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L2183-L2186) と [KIR の例外](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L36-L46) が認めた1 ulp の差が原因で、これは許容範囲の実例だ。「値に最下位1ビット程度の差がある」と「プログラムの振る舞いの差がその範囲に収まる」は異なる。この例は、複数環境で再現可能な計算を必要とする利用者に対する、短い注意書きとしても役立つ。

## 6　試験の読み方と開発体制への所見

### 6.1　調査した版と範囲

対象は `ja/bleeding` の冒頭に記したコミットと、そこに固定された Diktor のサブモジュールである。最後にリモートの枝先も再照合した。Linux x86-64 上で Rust 1.98.0、LLVM 22.1.8、Node 26.9.0、OCaml 5.3、Dune 3.17.2 を使った。Rust はリリースビルドを用い、既定構成と LLVM を外した構成を分けた。言語仕様、KIR、LIR、実装、開発記録、既存試験と生成した反例を照合した。調査対象のソースやテストの期待値を変更していない。

本稿でいう5経路は、Diktor の構文木評価、Diktor の `--via-ir`、Rust フロントエンドとインタプリタ、同じく LLVM の `jit-only`、同じく WasmGC と Node である。型検査で拒否されるプログラムはバックエンドまで届かない。すでに出力した KIR を比較する場合は、構文木の評価を除いた4経路になる。

- `runs.jsonl` の個別の起点は62ファイル。5経路の終了コード、標準出力、標準エラーをそれぞれ比べた。60件が一致し、差が出たのは引数1,033個と `sin` の分岐だった。12件で二つのフロントエンドから出した KIR をバイト単位で比較し、すべて一致した。生成器による幅の試験は別集計である。
- 型のフィールド順は120入力を2処理系で検査した。エフェクトの125入力については前述の625回に加え、`--no-yield-prune` を指定して、インタプリタ、JIT 専用、`threshold=1`、`alternating=1`、`mixed=1`、Wasm の6通りで計750回を再実行した。Diktor の構文木評価で記録した結果との差は0件だった。Wasm 以外に `--gc-stress` も付けた。
- リポジトリ付属の [typecheck](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/bench/programs/typecheck.kel#L1-L15)、[gen](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/bench/programs/gen.kel#L1-L9)、[tailresume](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/bench/programs/tailresume.kel#L1-L6) の出力は5経路で一致した。後二者の結果はそれぞれ `498503`、`985003`。ここで測ったのは結果の一致であり、速度の順位は付けていない。

### 6.2　既存試験の成績と残った制約

- Diktor の `dune runtest` は成功。`dune build @runtest-via-ir` は83試験で差なし。うち [スタック上限に依存する3コマンド](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/test/via-ir-exclude.txt#L1-L18) は定義どおり構文木で動く。
- `kconform extract-corpus --check` で1,460本が最新だった。`kir-roundtrip` は対象781本に失敗なし、対象外679本。加えて固定サンプル19個もすべて成功した。`kir-bad`、`kir-fixtures/1.0`、`frontend-depth` は記録された期待値と137コマンドすべて一致した。
- `kconform --suite all` は `dk,dk-ir,kf,kr-ki,kr-kj,kr-kw,x-ir` の7組を選択。1,561試験、6,081コマンド、期待出力との比較32,347件、登録済みの差276件。初回の未登録差99件のうち96件は、実行環境の切り替え時に必要な版を下回る Node 24.24.0 が使われたものだった。差の出た全9ファイルを Node 26.9.0 と同じ7組で再実行した。648コマンド、4,536比較で未登録差は3件になった。再実行は未登録差のあったファイルに限った。
- 残る3件は [同じソケット試験](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/conformance/bytes/bytes.t#L96-L108) の3経路であり、Python が Unix ドメインソケットを作る時点で `EPERM` になる。Keleut の呼び出しに到達せず、該当条件での出力エラー処理は検証できなかった。`--suite depth` は `dk-ir,kr-ki,kr-kj,kr-kw` の4組で70コマンド、280比較、未登録差0件、既知の差4件だった。
- Rust の `cargo test --release --locked --no-fail-fast` は既定構成で389件成功、2件失敗。失敗した [スタック上限](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-cli/tests/wasm_cmd.rs#L1117-L1144) と [return 節の鎖](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-cli/tests/wasm_cmd.rs#L1320-L1334) を直列でも再試行した。Node のワーカーが16,448 MiB と10,691 MiB のスタックを要求し、スレッド作成が `EAGAIN` になった。これは予約要求の大きさであり、実際に使ったメモリ量を示さない。[KIR が認めた環境依存の失敗](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/IRSpec.md#L51-L55) に該当する。この規模の実行結果は未確認である。
- `--no-default-features` では353件成功、4件失敗。上の2件に加え、[REPL](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-cli/tests/repl_cmd.rs#L374-L402) と [深い構造的比較](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/rustkeleut/crates/keleut-cli/tests/run_cmd.rs#L734-L757) の試験が固定の仮想メモリ制限に依存していた。

最後の2件は同じ入力で仮想メモリ上限を動かして調べた。REPL の 524,288 KiB では、既定構成はフロントエンドのスレッド作成で終了70、LLVM なしではその先の KIR の初期化時に終了1だった。393,216 KiB なら両構成とも終了70。構造的比較の 650,000 KiB では既定構成は `before → cancel` で終了3、LLVM なしでは最後まで比較できて `before → true` で終了0だった。500,000 KiB ならともに `before → cancel` で終了3だった。

ここから確かに言えるのは、同じメモリ制限でも同じ箇所で失敗する保証がないことだ。挙動の単体試験は狙ったスレッド作成を意図的に失敗させ、実際の OS の制限を使う試験は失敗地点も記録して扱いを分けると、契約の違反と環境の差を判別しやすい。

### 6.3　新しい読者と、コードを変更するエージェントのために

リポジトリの先頭には [開発用の詳しい手引き](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/AGENTS.md#L1-L12) がある一方、初めて言語を動かす人に向けたルートの README がない。[設計例の757行目](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/sample.kel#L754-L760) は `Instant` を使うため、ファイル単独の型検査は両処理系ともここで止まる。Diktor の試験内にあるコピーと親のサンプルはバイト単位で同じだった。[スタブ](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/test/sample/stubs.kel#L1-L19) を先に与えれば5経路で `test` が2行出る。既存の [全体試験](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/test/typecheck_sample.t#L1-L7) もこの方法である。

開発者には、何を変えるとどの試験を走らせるかが詳しく示されている。利用者には、ファイル一つで完結し、正常終了し、目に見える結果のある例がいちばん必要だ。たとえば `ref_fold.kel` には、名目的なリスト、局所状態、エフェクトの宣言と処理、再開が十数行でそろう。この程度の用例と、設計例をスタブとともに実行するコマンドを区別して示せば、入口の問題はほとんど解消する。

コードを自動生成する体制にとって、いちばん価値の高い資産は [言語仕様の第18節](https://github.com/mishinaha/keleut/blob/90eac7e7750d48d4e63b22c56caf0f95ea4d9a00/doc/LangSpec.md#L2210-L2236) だと考える。第18節は、何を変えても答えが変わってはならないかを列挙している。これは、一方の実装を手本に他方を書くときにも、独立の検査基準として働く。

- [行を閉じる試験](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/test/row_close.t#L1-L30) は、同じ一例を型の順序を変えて検査する。ここへクラス制約、空型、型別名を一つずつ重ねれば、今回の反例を捉えられる。
- [網羅性を検算する試験](https://github.com/mishinaha/diktor/blob/cf77e08f279a6ec99b1991650412f174f620aeed/test/exhaust_oracle.t#L1-L16) は優れた先例である。独立に作った値とパターンで警告を検算する。ただし現在は開いた行、再帰型、`Never` などを生成しない。非再帰の有限型に `Never` と型引数の入れ子を加えるだけでも、空であることを厳密に判定できる例が増える。
- 診断に挙げた修飾名を実際に名前解決し、網羅漏れの見本をパターンにして再び解析する。短い追加試験で「処理系の説明に従っても失敗する」という利用者にとって費用の高い誤りを検出できる。
- 変更した両実装が一致したかに加え、受理すべき代表例と拒否すべき負例を一つずつ固定する。すべての順序で同じように拒否する修正は、順序の比較だけでは合格してしまう。

## 総評

Keleut は、ある関数の内部で起きたことのうち、呼び出した人が引き受けるべきものを型に表せる。その区別が、変更可能な状態、エラー処理、資源の解放という、普通は別々に説明する三つの問題に通用した。この点に言語としての個性がある。

今回、最も説得力があった成功例は、難しい巻き戻しを含むプログラムの出力を実行前に予測できたことだった。最も重大な失敗例は、たった二つのフィールドを持つ型のどちらを先に書くべきか、利用者が型の意味から予測できなかったことだった。両方とも二実装で一致した。この事実が、現在の Keleut の強みと、試験に残っている盲点をよく表している。

