# Keleut の言語仕様と実装を読む

2026年12月24日　｜　[ja/bleeding の 80ec60ef](https://github.com/mishinaha/keleut/tree/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f)　｜　[参照処理系 Diktor の 4c6a0467](https://github.com/mishinaha/diktor/tree/4c6a0467f9abfba4b4bc58e364f0023f86c56d52)

## 総評

Keleut の設計の核は、関数の内部で使う状態や操作のうち、どれが呼び出し側に伝わるかを型で指定できる点にある。`run` の中で参照を使い、一部の操作をハンドラで処理し、残った作用だけを公開シグネチャに載せられる。その上で、再開、破棄、後始末がどの順序で起きるかまで仕様で決めている。これは、ライブラリの作者が依存してよい性質を明確にするという点で、よくできている。

今回の検査で最も重大なのは、仕様が同じ型と定めた二つのレコード型を、操作節の検査が区別したことである。参照処理系と主処理系は、この誤りに関しても一致した。一方、処理系の後半では、制御の移動が複雑なプログラムを含め、比較した2,400件の生成例すべてで出力と終了コードが一致した。

優先度は、第一に型検査の受理が変わる問題、次いで同じ検査の計算量と、利用者が型を正確に読み取れない問題である。メモリの問題は、レコードの形が実行中に増え続ける使い方で特に大きい。以下では、仕様違反、仕様が決めていない点、既知の制限、設計への意見を区別した。

## 1　型のフィールド順だけでプログラムが拒否される

### 1.1　再現と判定

次のプログラムは両処理系で型検査に通り、`ok` を出力する。

```keleut
newtype Void = MkVoid(Never)
effect E = { op: ({p: Void, b: Boolean}) => Unit }
let h(): Unit = () handle { case E.op({p = MkVoid(_), b = true}) => () }
echoln("ok")
```

第2行だけを次のように変える。

```keleut
effect E = { op: ({b: Boolean, p: Void}) => Unit }
```

今度は両処理系が、ガードがなくどんな引数にも一致する節がないという型エラーを返し、終了コードは1となる。`h` は呼び出していない。評価以前の段階で差が生じている。

[言語仕様 §3.4](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L275-L286) は異なるラベルの順序を型の一致に使わず、[§18.3](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L2556-L2575) は並べ替え後の受理を明文で保証する。変更したのは型注釈の順だけである。式の評価順、重複ラベル、警告をエラーにする設定、処理系の資源上限は関与しない。したがって、少なくともこの二つの判定の組は明確な仕様違反である。

`Never` の値はない。`MkVoid` を作るには `Never` の値が要るから、`Void` の値も、このレコードの値も存在しない。反例となる引数も存在しない。[§11.2](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1192-L1206) と [§13.4](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1705-L1713) の趣旨からは、両方を受理するのが自然である。実際に値を渡せる操作でハンドラが処理を取りこぼしたという証拠はない。

### 1.2　どこで差が生じるか

レコードを分解した後のパターン行列は、[型に書かれたフィールドの順](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L311-L363) に従う。[不足する場合を探す関数](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L571-L613) は、先頭の列を調べてから部分問題へ進む。

1. `p` が先に来れば、`MkVoid` は唯一のコンストラクタなのでその引数まで分解する。そこでコンストラクタが一つもない `Never` に到達する。調べる枝はなく、漏れは見つからない。
2. `b` が先に来れば、`false` の場合を調べるため、`true` にしか合わない唯一の行を落とす。残った列 `p` に対し、検査器は `MkVoid(_)` を候補にできる。この経路では、`_` に入る `Never` の値が存在するかを調べない。
3. 通常の単一節の `match` には、[値を持たない型の早期判定](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L1004-L1024) がある。[操作節の検査](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/elab.rs#L3382-L3406) は [別の入口](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L1121-L1129) から直接 `missing` を呼ぶ。Diktor も [通常の入口](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/lib/exhaust.ml#L1305-L1324) と [操作節の入口](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/lib/elab.ml#L3768-L3790) が分かれ、[同じ分岐](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/lib/exhaust.ml#L757-L782) に至る。

[警告の反例についての規定](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1212-L1222) には、示した形の値が存在しないことがあるという留保がある。操作節を拒否する判断にそのまま使えば、この留保がソースの受理条件に入り込む。

### 1.3　再現範囲と直し方

添付試験の `check.py` は、`p` の型とパターンの組8種、関係のない `z: Int32` を加えた型の順列6種、パターンの順列2種、通常の照合と操作節の2種を組み合わせる。合計192件を両処理系で型検査した。

- `MkVoid(Never)`、`#V(Never)`、`{v: Never}`、`(Never,)` の4種を分解する操作節では、各12件のうち `p` が `b` より前の6件だけが受理された。パターンの記述順には依存しなかった。
- `p: Never` を直接 `_` で受けると全12件を受理した。`p: Void` を `_` で受けると全12件を拒否した。型を一段包んだことが判定に現れる。
- 通常の `match` では、値を持たない6種の全72件が警告なしになった。値を持つ対照2種の24件には警告が出て、対応する操作節の全24件は拒否された。

修正の第一候補は、ガードのない単一節について、引数の組が値を持つかどうかを先に調べる処理を共有することだ。値を持たないと確定できた場合は全域と判定できる。値を持つ場合や判定が打ち切られた場合には、引き続き網羅性を要求する。ガード、構文、型の整合性は検査に残す。判定の打ち切りを拒否条件に使うなら、上限付近でもラベルの並びに依存しない規則が要る。

`case E.op(_) => ()` を加えると二つの版はともに通る。逆に節を `case E.op(_) if true => ()` だけにすると両方が拒否される。しかし、これでは元の判定の不一致が試験から消える。回帰試験には元の一節の形を残すべきである。添付の `cases/rows/first.kel` と `last.kel` が最小の比較組になる。

## 2　同じ型の書き順で、型検査の所要時間も変わる

こちらは値を十分に作れる型の例である。`Tag` の各コンストラクタ `Ai` について、`bi` だけを調べる二つの節を並べる。縮小形は次のようになる。

```keleut
newtype Tag = A0 | A1
let f(t: {tag: Tag, b0: Boolean, b1: Boolean}) = t match {
  case {tag = A0, b0 = true}  => true
  case {tag = A0, b0 = false} => false
  case {tag = A1, b1 = true}  => true
  case {tag = A1, b1 = false} => false
}
```

16種類、32節、1,587バイトにすると、`tag` を型の先頭から末尾に移した際の中央値は、Diktor で11.31ミリ秒から555.82ミリ秒、RustKeleut で15.76ミリ秒から555.43ミリ秒になった。どの例も警告なしである。末尾に置いた場合、Rust 版は12、14、16種類でそれぞれ41.88、139.08、555.43ミリ秒だった。

CLI 起動込みの実時間で、順を交互にし、各条件で最初の1回を除いた5回の中央値を取った。Rust 側は今回の起動用ラッパーの時間も含む。異なる処理系どうしの速度を順位付けする測定には使えない。

先にタグで分ければ、各枝に残るのは一つの真偽値の照合だけである。先に真偽値で分けると、その列を見ないほかのタグの節が両方の枝に残る。`n` 個の真偽値の組合せは `2^n` 通りある。[特殊化](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L370-L402) と [網羅性の探索](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L571-L598) が処理する部分問題の数が増える。[MAX_STEPS](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L11-L19) は型に値があるかの判定用で、行列全体の探索量を抑える上限ではない。

第1節の意味上の問題を解いた上で、ワイルドカードの少ない列や、分岐後に候補がよく減る列から検査する方法が考えられる。列の交換は反例を組み立てる際に元へ戻す必要がある。節の優先順や同一ラベル間の順序は保存する。CI での回帰判定には、時計の値より、展開した部分行列の個数が適している。`measure/coverage.py` と `logs/coverage.txt` が測定の全体である。

## 3　型クラスの同一性が表示で失われる

別々のファイルで同じ名前のクラス `Describe` を定義する。一方には `Int32` の、他方には `String` のインスタンスだけを置く。各ファイルの公開関数 `left` と `right` は自分のファイルのクラスを要求する。利用側の全体はこうなる。

```keleut
from "./left1" import {left, Describe}
from "./right1" import right
let f(x) = left(x)
let g(x) = right(x)
let both(x) = f(x) + g(x)
```

両処理系の表示は一致した。

```text
f : [A: Describe] (A) => String
g : [A: Describe] (A) => String
both : [A: Describe + Describe] (A) => String
```

`f(1)` は通り、`g(1)` は拒否される。後者は、利用側でただ一つ名前で参照できる `Describe` が `Int32` のインスタンスを持つにもかかわらず、`Int32 は Describe のインスタンスではありません` と報告される。さらに `pub let h[A: Describe](x: A): String = g(x)` に対しては、すでに書いた `[A: Describe]` を書くよう促される。

この違いは実行に必要である。両ファイルにそれぞれ `Int32` の実装を用意し、片方は `"L"`、他方は `"R"` を返すと、`both` に相当する関数は正しく `LR` を返した。辞書選択は区別を保っている。

[型表示](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/show.rs#L124-L146) は名目的な型の同名衝突にファイルの手掛かりを付けられる。一方、[制約の整形](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/show.rs#L402-L417) と [制約違反の診断](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/unify.rs#L358-L400) は表示名に戻している。Diktor の [制約の整形](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/lib/show.ml#L608-L622) も同様である。

ここでは、一つの表示に同名クラスが二つ現れる場合だけ修正しても `g` の表示は直らない。現在の位置からその名前で解決できる宣言と、表示対象の宣言が同じかを確かめるのが肝要である。違う場合は診断用に宣言元を添え、現在のスコープに書けない注釈を提示しない方がよい。[§15.4](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L2084-L2129) の現行構文にはファイル修飾も import の別名もない。型を推論できても公開 API にそのまま書けない場合がある。これは表示の修正後にも残る、モジュール設計上の制限である。

再現例は `cases/classes/` に収めた。`phi0` が上記の基準、`phi1` と `phi2` が適用、`phi4` と `phi5` が手書きの制約、`both` が両辞書を実行する例である。

## 4　同じファイルを一度だけ読み込んでも、その依存先は一意に決まらない

[§15.4](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L2140-L2151) には、検索パスの複数のディレクトリに候補があればエラー、ファイルの同一性はシンボリックリンクを解決して判定、という二つの規則がある。[既存の試験](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/test/import.t#L271-L285) の説明からは、同じ実体に達する二つの候補を一つに数える意図が読み取れる。では、そのファイルの中にある相対 import はどこを起点にするか。

- 起点は `from "impl" import result` と `echoln(result)` の2行である。
- `A/impl.kel` は `from "./dep" import answer` で値を読み、`result` として公開する。`B/impl.kel` は `A/impl.kel` へのシンボリックリンクにする。
- `A/dep.kel` は `"A"`、`B/dep.kel` は `"B"` を返す。検索パスを `A, B` の順にすると出力は `A`、`B, A` では `B` になる。両処理系で同じである。

[探索](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/load.rs#L285-L318) で実体による重複を除き、[次の読み込み](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/load.rs#L461-L465) には最初に残った表記を渡す。[Diktor の探索](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/lib/driver.ml#L628-L656) も同様である。[KIR の単位キー](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/IRSpec.md#L124-L143) は最初の到達経路を重視するが、識別子をどう記すかと実際にどのファイルを開くかは別の決定である。

これは検索パスを変えた実験なので、同じプログラムについての等価性違反とは数えない。ライブラリをリンクで配置したときの再現性に関わる仕様の空白である。実体の親を相対探索の起点にすれば、この配置ではどちらも `A` になる。リンク先の差し替えによる構成を許す方針なら、今の「最初に到達した表記の親」を明記し、`cases/imports/` の二方向を試験にすればよい。

## 5　短い記法が隠す規則

### 5.1　フィールドがゼロの拡張

`let n: Int32 = {extends 42}` は通って `42` を返す。`{x = 1 extends 42}` は拒否される。[§5.4](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L485-L495) と [付録の文法](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L2794-L2797) は前者もレコードに分類する。[§7.2](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L938-L956) には追加するフィールドがある場合の説明がある。

[Rust の構文アクション](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/actions.rs#L1778-L1793) と [Diktor の文法](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/lib/parser.mly#L1267-L1276) は、ここで内側の式そのものを返す。型検査に入ると、レコードを要求する位置だったことが分からない。ゼロ個でも基底にレコード型を要求する方が、コード生成で最後の一フィールドを削ったときに基底の誤りを発見しやすい。任意の式に対する恒等操作を意図するなら、その規則を一文で決められる。現状を型安全性の破れとは判定しない。

### 5.2　引数を書かなかったパターン

```keleut
newtype T = C(Int32)
let get(x: T) = x match { case C => 0 case C(n) => n }
echoln(show(get(C(7))))
```

出力は `0` で、第2節には到達不能の警告が出る。`C` はここでは `C(_)` の働きをする。一方、`type T = #C(Int32)` の `case #C` はペイロードに `{}` を要求して型エラーになる。[§11.1](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1107-L1110) の省略規則と [位置引数の個数検査](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/elab.rs#L2219-L2228) を照らすと、位置指定がゼロの場合が境界にある。「引数を一つも書かない名目的なパターンでは全フィールドを無視する」と書き、二つの例を並べると読者の予測が正確になる。

さらに [末尾ブロックの説明](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L502-L528) の「小文字で始まる」は、実装では `_pass { 42 }` と `pass { _n => _n }` を含む。両例とも `42` になった。[字句文法](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L2645-L2649) への参照があれば、`_` で始まる識別子の扱いも一意に読める。以上は `cases/syntax/` にまとめた。

### 5.3　標準環境を差し替えたときの実行時の約束

`--prelude` で次の定義を渡した。

```keleut
effect Console = { write: (String) => {}, other: () => Int32 }
```

`let r = perform Console.other()` は型検査に通り、`r : Int32` と表示される。実行すると未処理の操作として終了コード3になる。利用者が両方の操作を処理するハンドラを書いても、`Console` は処理系の担当なので型検査が拒む。標準添付の環境で起きる例ではない。

[§13.7](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1824-L1841) と [宣言の検査](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/decl.rs#L266-L287) は `write` があるときの型を指定する。[ハンドラの禁止](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/elab.rs#L3213-L3229) はエフェクト全体に及び、[出力への変換](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/src/types/emit.rs#L2396-L2407) は特定の操作だけを扱う。処理系が引き受ける操作の集合を一か所で定義し、追加の操作は宣言時に拒否するのが一案である。再現例は `cases/prelude/` にある。


## 6　言語としての評価

### 6.1　行の共通規則と、値としての違い

Keleut はレコード、構造的ヴァリアント、エフェクトをいずれも行で扱い、[カインド](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L149-L165) で用途を分ける。異なるラベルの順を無視し、同じラベル同士の順を保存するという規則を三者で共有する。ここから生じる違いにこの言語の個性がある。

- レコードでは、外側の `x` を除去すれば内側の `x` が現れる。二つの型は異なってよい。未知の残りの行に `x` がないという制約を課さず、既存のレコードに一時的な情報を足して戻せる。
- [構造的ヴァリアント](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1028-L1036) では二番目の `#K` を構築する方法がない。それでも [構造的な等値比較](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1459-L1473) はそのペイロードにも `Eq` を要求する。書かれた型の全体から機械的に辞書を求められる反面、値として使えないケースが比較の可否を左右する。型の合成で重複した場合を考えると、比較の診断には何番目のケースが原因かも欲しい。
- [リージョン](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1894-L1913) では、同名の `Heap` が左から対応する。内側の `run` の本体で外側の参照を直接読み書きできないという制約が、この順序から導かれる。

三つ目の規則には、短くてよい試験がある。

```keleut
let n = run h {
  let r = Ref.new(40)
  let read = run j { fn() => Ref.get(r) }
  read()
}
echoln(show(n))
```

これは `40` を返す。`run j { Ref.get(r) }` とその場で読めば拒否される。`run h` の外へ、この参照を読む関数を返す例も拒否された。クロージャを作る位置と、呼んで状態を読む位置をきちんと区別している。`cases/effects/region.kel` では、局所変数を二度更新して `40` を `42` にする関数に `(Int32) => Int32 @ {}` という型が付く。

これは局所的な蓄積や配列構築を隠す用途によく合う。複数の独立した領域の状態を一つの繰り返しで更新する用途には、同じ領域にまとめるか、データの受け渡し方を変える必要が生じる。リージョンを増やせばそれだけ並行して使える状態も増える、という読み方はできない。

### 6.2　型表示はどこまで約束するか

```keleut
let skip[E](f: () => Unit @ E): Unit = ()
let act(): Unit @ Console = echoln("ran")
skip(act)
```

型検査は通り、`act` は呼ばれない。表示された `skip : (() => {}) => {}` を使って `let copy: (() => {}) => {} = skip` と束縛すると、今度は `copy(act)` が拒否される。表示で省略された一度しか現れない行変数が、入れ子の注釈では空の行を意味するからである。[§13.1](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1536-L1550) はこの例そのものを明記している。仕様どおりである。

[§13.2](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1594-L1622) も、名前の参照とほかの式で行が開く条件が違う場合や、使用順に型推論が影響される場合を正面から取り上げている。何が推論できるかに加え、どの書き換えが推論に影響するかまで記述した点に価値がある。ただし、推論結果を写して API を固定する、という自然な作業が失敗する。短い表示と並んで、行変数、空の行、宣言元、量化すべき引数を出す形式があると、エディタもコードを生成するエージェントも利用できる。第3節のように注釈で表現できないときは、その旨を伝える必要がある。

`@ {}` の読み方にも注意が要る。`cases/init/` では、型クラスのメソッドを `f: (Int32) => String @ {}` としてインスタンス宣言前に取り出せた。呼び出しを宣言後に置けば `start`、`ok` と出る。呼び出しだけを宣言前に移すと `start` の後に実行時エラーになる。[§6.4](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L824-L834) どおりで、空の行から停止、初期化の完了、実行時エラーの不在までは推論できない。ライブラリを使う側にとって、これらは別々の保証である。

### 6.3　再開した計算を誰が処理するか

```keleut
effect G   = { get: () => Int32 }
effect Ask = { ask: () => Int32 }
let a = ((perform get() + perform ask()) handle {
  case get() => (resume(1) handle { case ask() => resume(2) })
}) handle { case ask() => resume(3) }
echoln(show(a))
```

結果は `3` である。`get` の続きで `ask` が起きたとき、`resume(1)` を囲んでいた節が `2` を返す。内側の `Ask` ハンドラを除くと `4` になる。逆に外側だけを除くと、元の計算に残る `Ask` を理由に型検査が拒否する。特定の計算の流れでは内側が必ず処理すると分かっていても、型検査は、その流れを証明する必要のない保守的な規則を採っている。

[§13.5](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1724-L1753) の深いハンドラの説明には、この三例を加える価値がある。「再開しても同じハンドラが有効」だけでは、その外側が操作を起こした時点と再開した時点のどちらの環境になるかまでは読み取りにくい。[LIR の継続の復元](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/doc/lir.md#L1306-L1314) は、親を再開時のハンドラ列につなぐと明示している。

さらに、操作の結果型を変えた二つの例では、操作節の本体は同じで `resume` を呼ばないのに、次の違いが生じた。

- `stop: () => Never` なら `clean`、`clause`、`7` の順。
- `stop: () => Int32` なら `clause`、`clean`、`7` の順。

再開できないことが型で決まると、節本体を始める前に継続を破棄できる。再開する可能性があると、節の結果が決まるまで継続を保つ。[§13.6](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1755-L1788) と、[プレリュードの finally_](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/lib/prelude.kel#L550-L558) がこの順を説明する。二度目の `resume` に出力を伴う引数を与えた例でも、`arg` が出てから再開済みのエラーになった。後始末を利用者のコードとして書ける設計では、これほど細かい順序の規定が、実用上の信頼性になる。

標準環境でも、[リストの Show](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/lib/prelude.kel#L453-L485) が要素を小分けに文字列化し、左右の順序を保ちながら二つずつ併合している。長くなる文字列の先頭を繰り返しコピーするのを避けている。こうしたライブラリが言語自身で書けることは、機能が実際に組み合わさる証拠になる。


## 7　実装の構造と資源の使い方

### 7.1　KIR が誤りを切り分ける位置を作っている

[仕様を確定した KIR 1.0](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/IRSpec.md#L1-L29) で、型検査と精緻化を済ませたプログラムを両処理系の間でやり取りできる。たとえば同じソースを Diktor で直接実行し、Diktor が書いた KIR を Rust で実行し、Rust が書いた KIR を Diktor で実行できる。KIR を書く側に由来する違いと、読む側に由来する違いを切り分けられる。二つの処理系を維持する労力に見合う、実質のある仕組みである。

とくに [操作節の分類](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/IRSpec.md#L764-L787) がよい。N は再開しない操作、T は再開がすべて末尾にある節、G は一般の場合である。`resume` のない分岐も T で許す。[Rust の検証器](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/kir/src/verify.rs#L1219-L1265) は、入れ子のハンドラを越えて再開の所属先をたどり直し、操作の印と末尾位置の印から分類を再計算して食い違いを拒否する。これは KIR 内の整合性を確かめる検査であり、ソースの型付けの正しさまで証明するものではない。

[共通の LIR](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-lir/src/lib.rs#L1-L22) は、yield の枝刈りとフレーム割り当ての前後で検証される。[ハンドラの実装](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-lir/src/effect.rs#L6-L24) は、通常の進入と継続からの復帰に同じ `$rt_handle` を使う。パターンとガードを調べる段階と本体を実行する段階を分ける場合にも、ガードを二度評価しない。[LLVM 版](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-llvm/src/lib.rs#L16-L29) でも関数ごとに実行方法を切り替えられる。後始末の規則をバックエンドごとに書き直す範囲を狭めた判断は妥当である。

一方、三つのバックエンドが同じ LIR を受け取る以上、LIR への変換の誤りは三つに同居しうる。ここで Diktor の直接評価器を保つ意味がある。逆に、[Rust の LR 表](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-front/tools/gen_tables.ml#L1-L17) は Diktor の Menhir 文法から作られ、網羅性検査にも対応する分岐が多い。両者をどの問題について独立な検査と見なせるかは、段階ごとに違う。

### 7.2　レコードの形を保持する費用

これは [開発記録の V240](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/log/261223-4-record.md#L1072-L1094) の追試である。今回、実際のプログラムで更新と拡張を分け、表の容量の方針を変えた場合も単独で測定した。

```keleut
let rec grow[R: RecordRow](r: {x: Int32 extends R}, n: Int32): Int32 @ {} =
  if n == 0 then r.x else grow({x = n extends r}, n - 1)
echoln(show(grow({x=0}, 4000)))
```

拡張する式だけを `{r with x = n}` に替えたものを対照とした。どちらも出力は `1` だが、拡張は古い `x` をすべて残し、更新は外側の `x` だけを置き換える。一般には置換できない。

- Rust インタプリタで拡張すると、1,000回、2,000回、4,000回で、最大常駐メモリの中央値は順に14,020、29,956、76,508 KiB だった。
- 4,000回の更新では5,716 KiB だった。Diktor の直接評価では同じ4,000回で拡張8,388 KiB、更新8,164 KiB だった。いずれも Linux の `wait4` によるプロセス全体の測定で、各条件3回である。

[形の追加](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/rtcore/shape.c#L190-L207) は、現在の列をコピーして新しいラベルを挟む。[新しい形を登録する処理](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/rtcore/shape.c#L90-L96) はその長さの分だけ領域を消費する。この例では長さ1から4,001までがすべて異なるので、空の形を加えて4,002形、ラベルの延べ数は `4001 × 4002 / 2 = 8,006,001` となる。古いレコードの値が回収されても、形は表に残る。

ここにもう一つ独立した費用がある。[Rust の拡張処理](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-rtcore/src/lib.rs#L246-L259) は、どちらかの容量が足りなくなるたびに、形の容量もラベルの容量も倍にする。そこで [同じ C の表](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/rtcore/shape.c#L42-L49) と [同じ初期容量](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-rtcore/src/lib.rs#L184-L189) を用いて、二つの方針を測った。

- 同時に倍増する場合は、4,002形に対し2,097,152形分を確保する。最終的に表が要求するメモリ量は75,497,496バイト。表を動かす単独プログラムの最大常駐メモリは57,988 KiB だった。
- 足りない側だけを倍増する場合は、4,096形分で足りる。最終の表は33,636,376バイト。単独プログラムの最大常駐メモリは33,444 KiB だった。どちらもラベル容量は8,388,608で、すべての追加で返された形の番号と挿入位置が一致した。

最終的に表が要求するメモリ量は約55%減り、単独プログラムの最大常駐メモリは約42%減った。後者は5回ずつ交互に起動した中央値である。この比率を処理系全体に適用することはできない。表の確保量、実際に触ったページ、拡張中に新旧の表が同居する時間は別々に効く。

容量を分けても、ラベル列の総量は依然として二次である。連続した同一ラベルの個数を持つ形式はこの例に効く。異なるラベルを増やす場合も扱うなら形の間で共通部分を共有する設計が候補になる。さらに、[フィールドの値のコピー](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-rt/src/ctx.rs#L449-L470) には別の費用がある。[更新](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/keleut-rt/src/ctx.rs#L497-L504) でも値をコピーするが、同じ形を使える。表の対策だけで、拡張の鎖の実行時間まで線形になるとは期待できない。

添付した `measure/grow.py`、`measure/shape-run.c`、`logs/rss.txt`、`logs/shape-rss.txt` から、二つの測定を独立に追える。


## 8　試験の読み方と、現在の到達点

### 8.1　既存の試験が見ているもの

[比較に使った6構成](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/kconform/src/pairs.rs#L6-L24) は `dk, dk-ir, kf, ki, x-ir, kr-ki`。`diktor/test/*.t` の106ファイル、6,239コマンドで、期待出力との比較は37,434件だった。未登録差分0件、既知差分124件、失敗0件。正規化前に期待出力と一致しなかったものは62件、この実行で使われなかった既知差分の登録は22件だった。別々の集計なので、足し引きして合格率にはできない。今回の範囲は全構成の `--suite all` より狭い。

KIR の往復試験では、再生成したコーパス2,238件から対象になった993件がすべて通り、1,245件は対象外だった。用意されていたフィクスチャ19件も通った。対象外にはソースがそもそも拒否される例が含まれる。

[既知差分の登録](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/conformance/known-diffs.toml) には、V217 の37項目が `when = "prefix"` で残る。[照合関数](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/kconform/src/known_diffs.rs#L178-L208) は診断の処理系名以外の違いを許さない。これは改善である。一方で、[差の中身を問わない設定](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/crates/kconform/src/known_diffs.rs#L20-L30) は43項目ある。うち37項目は V213 であり、異なる評価器に同じスタックの限界を要求しにくいという理由には納得できる。それでも、許す終了の種類、最低限そこまでに出ているべき出力などを別に検査できる場合がある。

また、[比較する行の定義](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/conformance/README.md#L347-L357) では `[3]` を出力して正常終了するプログラムと、何も書かず終了コード3となるプログラムを区別できない。[§18 が定める評価結果](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L2458-L2474) は出力のバイト列と終了の種類の組である。コマンドの記録を読む仕組みと並行して、意味の保存を調べる試験では出力と終了コードを分けて保つのがよい。添付した試験はそのようにした。

### 8.2　今回追加した観測

1. 仕様書の `keleut` と記したコードブロック42個を別々のソースとして取り出した。両処理系で37個が型検査に通り、36個が正常終了し、[穴に到達する例](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L837-L841) が記述どおり終了コード3になった。残り5個は [記号を使った説明](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L631-L645)、[後の節の宣言を前提にする例](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L717-L726)、[再帰群](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L778-L786)、[前方参照](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L817-L822)、[開いた行の比較](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L1477-L1483) である。これを5件の仕様の誤りとは数えていない。
2. `doc/sample.kel` にリポジトリのスタブを与えると、型検査の出力68行が一致した。[README の例](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/README.md#L36-L70) も `skipped -1`、`total 7` と出力した。例全体がそのままテストとして機能している。
3. 仕様書からの抽出とは別に、固定例42件を2種の型検査と4種の実行で調べた。Diktor 直接評価、Diktor の `--via-ir`、Rust のインタプリタ、これに `--gc-stress --no-yield-prune` を付けたものを使った。拒否、警告、意図した実行時エラーも含め、型検査どうし、実行どうしの終了コード、標準出力、標準エラーはそれぞれ一致した。第1節の192件についても両処理系の判定は一致した。
4. 入れ子の操作、ガード、再開、破棄、`cancel`、実行時エラーを組み合わせた生成試験は延べ2,400件。1,470件は Diktor 直接評価、Diktor の `--via-ir` での実行、Rust の GC ストレス下でのインタプリタを比較した。930件は深さの制限を2から10の範囲で指定し、二つの KIR 経路で比較した。出力と終了コードに相違はなかった。同じ構造が再出現することがあり、網羅性の証明にはならない。
5. [Float64 の表示](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/rustkeleut/rtcore/f64show.c#L1-L26) は、隣り合う値との中点を整数で比較し、読み戻せる桁数を決める。2の冪で下側の間隔が狭い場合と最小正規数の場合を分けている。C の関数を単独でコンパイルし、Python で桁数を1から17まで変えながら丸めて読み戻す方法と比較した。全2,048指数、仮数部8通り、両符号の32,768件と、乱数の種を18に固定した10万件の合計132,768件が一致した。リテラルの読み取り全般を検査したものではない。

[直近の開発記録](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/log/261223-4-record.md#L1040-L1078) で扱われた箇所にも対照例を置いた。`newtype A = Mark` の下で恒等関数は `(B) => B`、結果が `A` の関数は `(B) => A`、`A` 専用の関数は `(A) => A` と区別できた。開いたレコードの反例には `{_item = false}` が現れた。`_0` をレコードのラベルに使う例、`1e309`、操作型の先頭の矢印に `@ {}` を書く例はいずれも拒否された。これらを現行版の不具合とは扱っていない。これに対し、位置を持たない警告は記録どおり残り、`cases/syntax/diag.kel` で別の二か所からまったく同じ警告が二行出る。

### 8.3　実用上の境界と開発方法への所見

[言語仕様の冒頭](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L3-L13) は、現在の言語を記述する `LangSpec.md` と、設計上の決定を含む `sample.kel` の関係を決めている。[並行処理の例](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/sample.kel#L724-L732) の `Async` は通常のエフェクトを使った説明である。型検査が通ることからスケジューラの存在を推論してはならない。[外部関数](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/doc/LangSpec.md#L2431-L2456) も現在呼び出せる C 関数は5個で、`pinned` 自体は別の仕事を並行に進めない。現状で最も説得力のある利用例は、データ変換に局所的な可変状態を使い、途中の判断や通知を利用側のハンドラに委ねるような計算である。README の例がまさにそれに当たる。

エージェントを使った開発については、[ラベル順を変える試験](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/test/gen_labels.t#L1-L9) と [網羅性を独立に判定する試験](https://github.com/mishinaha/diktor/blob/4c6a0467f9abfba4b4bc58e364f0023f86c56d52/test/exhaust_oracle.t#L1-L19) がすでにあることを重く見る。今回不足していたのは二つの性質の交点である。値のない型を内部に持つ行を生成し、単一節の `match` と、同じパターンの操作節を作り、さらにラベルを並べ替える。両処理系が同じ答えを返すかを見る前に、§11.2、§13.4、§18.3 から各処理系が単独で満たすべき関係を判定できる。

今回の反例で修正の合否を決める条件は三つある。空の引数型では並べ替えた両例を受理する。値を持つ型の対照例では不十分な節を拒否する。ガードだけで全域と見なさない。ラベルを一定の順にソートして両例をともに拒否しても、最初の条件が誤りを検出する。二つの実装がよく一致する段階ほど、こうした仕様から直接出た条件が効いてくる。

## 9　対象版、環境と証拠

対象は `mishinaha/keleut` の `ja/bleeding`、`80ec60ef0ff4d2c72525b2a2bf69401d403ae26f`。サブモジュールは `mishinaha/diktor` の `4c6a0467f9abfba4b4bc58e364f0023f86c56d52` に固定した。リポジトリのファイル、ブランチ、設定には変更を加えていない。

[CI の起動条件](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/.github/workflows/ci.yml#L1-L11) では push による検査は `ja/ci/**` が対象となる。[確認した CI](https://github.com/mishinaha/keleut/actions/runs/51323281295) の `0a85b239` では33ジョブが成功した。[対象版との差分](https://github.com/mishinaha/keleut/compare/0a85b2390a9780f6084ae537c556853d659a6054...80ec60ef0ff4d2c72525b2a2bf69401d403ae26f) は `doc/log/261223-4-record.md` だけである。対象コミット自身で同じ CI を走らせたという意味ではない。

手元の環境に Rust、OCaml のビルド環境と LLVM 22 がなかったため、ローカルの試験には上記 CI の配布物を取得し、ダイジェストを照合して用いた。`kbin.zip` の SHA-256 は `b1295f4d0e8f3d2e35d5c5cdccc3a43d08b342ba9f4a689cda0cf690115d7cb8` である。LLVM の共有ライブラリの代わりに、参照される関数を呼べば異常終了するスタブで動的リンクを満たした。JIT は動かしていない。C 単体の試験には GCC 14.2 を使った。

手元の Node は24.24.0で、[指定の26.9.0以上](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/README.md#L19-L30) を満たさない。固定例のうち標準環境を使い、検索パスを指定せずに型検査に通った24件から WasmGC を生成した。全例で `program.wasm` と `rt.wasm` の両方が `WebAssembly.validate` に通った。リンクしての実行や出力は検証していない。JIT と WasmGC の実行に関しては [既存の CI の構成](https://github.com/mishinaha/keleut/blob/80ec60ef0ff4d2c72525b2a2bf69401d403ae26f/.github/workflows/ci.yml#L305-L343) とその成功を根拠にした。今回追加した例で両バックエンドの実行結果を保証するものではない。

添付の `Keleut-80ec60e-tests.zip` は再現用のソース、生成器、測定手順、集計、固定例と順列試験の出力を含む。`README.md` に再現コマンドを記した。`--compare` の基準は調査時点での観測であり、意図した仕様と違う挙動も保存している。
