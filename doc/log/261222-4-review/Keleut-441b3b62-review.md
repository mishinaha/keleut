# Keleut 言語仕様・実装レビュー

2026年12月22日　｜　[ja/bleeding · 441b3b62](https://github.com/mishinaha/keleut/tree/441b3b625b2331d8859585fba7f63230f3c7772e)　｜　[Diktor · 769f9a76](https://github.com/mishinaha/diktor/tree/769f9a768894752125a3fcef0d236c35c5460f8a)

## 総評

Keleut の設計でいちばん説得力があるのは、関数の利用者が引き受ける仕事を、関数の型から読み取れることだ。内部で参照を作り、配列を書き換え、検査に失敗すれば呼び出し側に判断を委ねる。関数が戻るまでに自分で始末した作用は消え、外に委ねた判断だけが型に残る。これを、一つの短い関数の中で記述できる。

処理系にも、設計の中心がよく反映されている。とりわけ、操作を再開するとき、再開せずに捨てるとき、そもそも再開できないときの違いは、仕様、KIR、LIR、実行結果まで追跡できる。今回独立に作った後始末の試験は、702 回とも事前に計算した結果に合った。

懸念は、ソースを読む人の予測と処理系の判断との間にある。型注釈を完備したはずの変数が、前方参照の候補から消える。コンパイラの表示した型を書き戻すと、通っていた関数呼び出しが通らなくなる。行多相の組合せによっては、網羅性検査がソースに書けないケースを反例に挙げる。これらは二つの処理系に共通する。

現時点での評価は、エフェクトを持つ関数型言語の処理系としては実用的な実験を十分行える水準、第三者が長期間使うライブラリの公開規約としては、まだ固定するには早い、というものだ。以下では、実行結果に影響するものから取り上げる。仕様どおりの挙動への批評には、その旨を明記した。

読みどころは、参照先が変わる §1.1、相互に混ざる行の §2.1、内部エラーの §3.1、独立に実行順を検算した §4.3、メモリの実測を含む §5.1 である。検査の範囲と限界は §8 にまとめた。

## 1　名前の解決と初期化

### 1.1　型注釈付きの分解束縛が前方参照から落ちる

優先度は最も高い。仕様の読み方と実装の間に差があり、両解釈が異なる値を返す。

```keleut
let f() = x
let (x, y): (Int32, String) = (7, "z")
let x: Int32 = 9
echoln(show(f()))
```

Diktor の構文木評価、同 KIR 評価、Rust インタプリタはすべて `9` を出す。[§6.4](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L746-L760) は、値束縛に型が注釈され、先頭が関数型ならその行も書かれていれば完全なシグネチャを持つとする。[§11.1](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1018-L1022) は束縛全体の注釈を認め、[§15.4](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L2035-L2042) は後続の候補のうち最初のものを選ぶ。分解束縛を除外する文言は見当たらない。この三つを素直につないで読むと、先の `x` が選ばれて `7` になる。

対照を置くと、何が起きたかが分かる。

- 2 行目を `let x: Int32 = 7` とすると、出力は `7`。
- 元の 3 行目を削ると、1 行目の `x` は未束縛で型エラーになる。
- 分解の直後、再定義の前で `x` と `f()` を順に表示すると、型検査を通り、`7` を出した後に未初期化の `x` で実行時エラーになる。
- 分解に `pub` を付けると、別ファイルから `x` を import して `7` を読める。通常の名前や公開する名前としては存在する。

両フロントエンドが出した KIR はバイト単位で一致した。`def_pattern` は `main/x` を作り、`f` の本体は `main/x#1` を読む。実行前に参照先が決まっている。

原因は [Rust の binding_name](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/decl.rs#L27-L32) と[前方登録処理](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/decl.rs#L1203-L1225)にある。単一の変数パターンだけが候補になる。通常の宣言処理は [pat_var_names](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/decl.rs#L1354-L1374) で全変数を扱う。[Diktor](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/lib/elab.ml#L5394) も[前方登録時](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/lib/elab.ml#L6671-L6690)に同じ選別をする。

私なら、最初の版では前方参照の対象を単一名の宣言と明記し、途中に同名の注釈付き分解があるとき、後ろの宣言へ黙って飛ぶ使い方を診断する。仕様を字義どおりに実現する案なら、注釈付きパターンを分解して各名の単相型を先に登録する必要がある。どちらの案でも、参照先を KIR の段階で検査する試験が役に立つ。

再現例は `forward-*.kel`、`part.kel`、`main.kel`。

### 1.2　名前を持たない束縛でも、辞書が要求されると初期化が遅れる

```keleut
let _ = (later, show)
let later: Int32 = 2
echoln("end")
```

これも三経路で `end` を出して終了する。`show` を `fn(n: Int32) => show(n)` に置き換えると、型検査には通るが、最初の行で `later` が未初期化のため終了コード 3 になる。一方、左辺だけを `(_, _)` に変えると、`Show` の制約が曖昧なため型エラーになる。

[§6.2](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L642-L654) にある一般化の対象は、関数、構文上の値を「1 個の名前」に束縛する `let`、構文上の値の式文である。[§2.2](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L52-L54) と[§11.1](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L990-L994) によれば `_` は名前を束縛しない。実装は [Rust](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/elab_bind.rs#L177-L223) でも [Diktor](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/lib/elab.ml#L4409-L4442) でも単独の `_` を変数と同じように一般化する。未解決の `Show` が辞書を受け取る関数を作らせ、[§6.4](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L761-L764) の遅延規則が効く。この辞書を渡す呼び出しは一度も来ない。

現行の評価モデルを維持するなら、単独の `_` は式文と同じ扱いだと明記し、分解との違いを例示するのがよい。正格評価を説明する節からもこの例に到達できるようにしたい。再現例は `discard*.kel`。

## 2　行多相とパターン照合

### 2.1　網羅性検査が、書けないパターンを反例にする

```keleut
let trans[R](r: {extends R}): #OK | R = #OK
let u = trans({x = 42})
let y = u match { case #OK => 42 }
echoln(show(y))
```

両処理系は `u : #OK | #x(Int32)` と表示し、`#x(_)` が漏れていると警告する。通常の実行は `42`、`--strict-exhaustive` では終了コード 1。警告の形をそのまま `case #x(_) => 0` として補うと、今度は字句エラーで終了コード 2 になる。`case _ => 0` を置けば通る。引数を `{}` に替えても警告は消える。

[§3.2](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L143-L149) ではレコードの行もヴァリアントの行も `Row` である。呼び出しで `R` にレコードの小文字ラベルが入る。それがヴァリアントの末尾にも現れ、[型表示](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/show.rs#L244-L254)と[網羅性検査](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L398-L410)はそのラベルをケースとみなす。[字句規則](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L2499-L2502)は `#` の次に英大文字を要求するから、利用者はそのケースを構築することも、名指しすることもできない。

この例では `trans` が必ず `#OK` を返す。それを本体の解析から推定する必要はない。推論結果のラベルを字句規則に照らせば、問題が分かる。[§11.2 の反例の条件](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1114-L1135)には、値を持たないフィールドや後から決まる型への留保がある。ここで示されたペイロード型は、すでに確定した `Int32` である。

同じ問題は両方向で起きる。最初の例で引数をタプル `(1, 2)` にすると、`#_item(_)` が反例になる。逆方向も試した。

```keleut
let rest[R](r: {extends R}, v: #OK | R): {extends R} = r
let v: #OK | #Other(Int32) = #OK
let h(a) = rest(a, v)
```

両者は厳格な網羅性検査でも受理し、`h : ({Other: Int32}) => {Other: Int32}` と表示した。今度はヴァリアントの大文字ラベルがレコード側へ移った。表示どおりに `let copy: ({Other: Int32}) => {Other: Int32} = h` を加えると、両者が構文エラーで拒否する。この向きには `match` が一つもない。修正箇所を網羅性検査だけに限ることはできない。

[既存案 3c](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/log/261221-2-design.md#L365-L370) にはレコード行とヴァリアント行の分離がある。[当時の検討](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/log/261221-3-record.md#L4-L10)は宣言の順序依存の是正が主題だった。この例は、反例から人間がプログラムを書けるかという別の評価基準を与える。私は内部で行の用途を区別する案を支持する。空の行や用途の決まっていない行をどこまで共有できるかは、既存の行エイリアスとの互換性に関わる。表示上の `x` を大文字に変えるだけでは、元と違うラベルになる。

再現例は `row*.kel`。この例なら、行の混用を型検査の段階で拒否するか、具体化後の型と反例をともにソースに書き戻せることを、回帰試験の条件にできる。

### 2.2　重複ラベルがレコードとヴァリアントで違う意味を持つ

レコードでは `{x = 1 extends {x = "inner"}}` の外側の `x` を除けば、内側の `x` が現れる。タプルを `_item` の列に還元する設計にも、同じ規則が働く。[§7.2](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L860-L878) と[§8](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L890-L915) の統一は、行多相でタプルの先頭や残りを扱えるという実益がある。

ところが `type A = #K(Int32) | #K(String)` も両者が受理する。この型で `#K(3)` は構築でき、`#K("test")` は拒否される。`case #K(a)` の `a` は `Int32` となる。さらに 2 番目を関数型にすると、最初の `#K(3)` を自分自身と比べる `x == x` まで拒否される。

[網羅性検査](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L849-L856)は各ラベルの先頭ペイロードで値の有無を決める。[構造的な等値比較](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/unify.rs#L1302-L1325)はすべてのペイロードに辞書を求める。後者は [§12.5](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1356-L1366) に沿う。設計の疑問は、後ろのケースにどういう値を割り当てるつもりか、という点にある。

[原典](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/sample.kel#L216-L230)のように二つのエラー型を合成すると、双方に `#Invalid` が入ることは十分ありうる。明示した閉じた型とエイリアスの展開で生じる重複には、両方の宣言位置を示す診断が望ましい。開いた行の合成まで重複を禁止するなら、あるラベルを含まないという制約をどう表すかも設計対象になる。再現例は `variant-*.kel`。

## 3　処理系が利用者に見せる型と構文

### 3.1　タプルの添字で両処理系が内部エラーを返す

```keleut
let z = (0, 1)._99999999999999999999
```

これは確定した実装不具合である。Diktor の `--type-check` と RustKeleut の `check` が、いずれも `内部エラー: 予期しない例外です: Failure("int_of_string")` を出し、終了コード 3 で停止する。通常実行でも同じである。初期化には到達していない。

[§8](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L903-L906) の添字は非負の十進整数で、表記上の上限はない。[§15.5](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L2079-L2090) では、読み込み時に上限を超えた場合は 2、型検査での拒否は 1、初期化時の実行時エラーは 3 と区別している。[Diktor の dot_select](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/lib/parser.mly#L178-L191) はまずホストの `int` に変換する。[Rust の同じ意味動作](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/actions.rs#L523-L540) が、変換に失敗したときの OCaml の例外名まで明示的に再現する。Rust 側でその後に置いた上限検査には到達しない。

両方で、先頭のゼロを除いた桁列を処理系の上限と比べ、位置付きで拒否するのが小さな修正になる。長期的には「`_item` を N 回除去してから選択する」という意味を、一つの添字ノードで持たせたい。意味上の等価性を保ちつつ、構文解析時に N 個の木を作る手間を省ける。`_0001`、上限の前後、ホスト整数に収まらない桁数を同じ一組の試験にする。再現例は `index.kel`。

添字には別の紛らわしさもある。`let v = {_0 = "named", _item = 42}` の `v._0` は `42`、`let {_0 = name} = v` の `name` は `"named"` になる。これは仕様どおりだ。[既存の診断試験](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/test/tuple_index_note.t#L1-L20)は `_item` がなくて失敗する場合を扱っている。両方のラベルがあると選択が成功するので、注意書きも出ない。`index-clash.kel` の形こそ入門文書の例に適している。

### 3.2　表示した関数型を注釈に使うと、使える引数が減る

```keleut
let ignore_work[E](f: () => Unit @ E): Unit = ()
ignore_work(fn() => echoln("unused"))
echoln("ok")
```

両処理系とも `ok` だけを出す。表示は `ignore_work : (() => {}) => {}`。そこで表示された型を写す。

```keleut
let copy: (() => {}) => {} = ignore_work
copy(fn() => echoln("unused"))
```

代入は通るが、呼び出しは `Console` が行にないという型エラーになる。[§13.1](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1431-L1443) と[型表示の実装](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/show.rs#L328-L340)は、表示中に一度しか現れない単独の行変数を省く。[§13.2](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1474-L1493) が入れ子の矢印で省略された行に与える意味は、閉じた空の行である。型は正しく区別されている。人間に示したときに区別が消えた。

公開 API に必要な情報を明記した次の定義なら、元と同じコールバックを受け取れる。

```keleut
pub let copy[E](f: () => Unit @ E): Unit @ {} = ignore_work(f)
```

[§15.2](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1908-L1923) が公開シグネチャの内側の矢印にも明記を求める方針はよい。ならば、宣言に使える形式で型を出力する機能の価値は高い。行変数、量化する変数、制約をすべて印字し、生成した宣言を別ファイルから型検査する。人間にも、型検査器の出力を読んで修正するコーディングエージェントにも役に立つ。再現例は `effect-*.kel`。

### 3.3　再帰群を並べ替えると整数の符号が変わる

[§18.2 が明記した例外](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L2386-L2396)を追試した。実装は仕様に合う。

```keleut
let rec f(w, v) = { g(w); g(v) }
and g[T](x: T): T = x
echoln(show(f(1i64, 2147483647) + 1))
```

- この順では `f : (A, A) => A` と推論され、結果は `2147483648`。
- `g` を先に置くと `f : (A, B) => B` となり、結果は `-2147483648`。
- `g` の返り値を `T @ {}` と書けば、両順序とも `-2147483648`。

[§6.3](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L697-L708) によると `g` は、型変数、引数型、結果型をすべて書いても、行が欠けると完全なシグネチャを持たない。前から使うと単相なので、二つの引数がともに `Int64` になる。後ろから使うと別々に具体化され、第 2 引数は既定の `Int32` になる。型検査に成功したまま、加算が別の幅で行われる。

ここまで仕様で追えても、関数の順序を整理しただけの変更を査読する際に、この帰結を見抜くのは難しい。最初の対処として、群内で不完全なシグネチャの別の束縛を使った位置に、欠けた注釈を示す診断が有効だ。言語を変えてよいなら、依存グラフを強連結成分に分け、この例のように実際には片方向にしか呼ばない群を先に分離する余地がある。真の相互再帰群には別途、順序に依存しない一般化の規則が要る。再現例は `rec-*.kel`。

### 3.4　同じリスト内での型パラメータの重複

`type X[A,A] = A` と `let v: X[Int32,String] = "string"` が両処理系で通る。`newtype F[A,A] = Mk(A)` と関数の `[A,A]` も受理される。型引数を二つ要求しながら、前の `A` を本体で指せない。別のスコープで同名変数を導入する[メソッドの規則](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1268-L1269)には使い道がある。一つのリストに同名を二度書く利点は見いだせない。[コンストラクタのフィールド](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L962-L966)と同様、二つの位置を示して拒否するのが自然だ。

小さな用語の問題もある。[§3.2](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L156-L159) の `[A: Type]` はカインド注釈として使えないが、`Type` というクラスを宣言すれば、同じ表記が制約として通る。この限定を明記すれば文法と矛盾しない。再現例は `type-repeat.kel` と `type-class.kel`。

## 4　エフェクトとリージョンの保証

### 4.1　`run` を出た後、何が残るか

[§14.1](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1753-L1759) は、結果の型や外側の環境の型にリージョン `h` が漏れるのを禁じる。[§6.6](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L827-L828) は、さらに参照や可変配列を入力をまたいで保持できないと述べる。この二つは強さが違う。

```keleut
let f: () => Unit @ {} = run h {
  let a = MutableArray.new(2, 42)
  let g() = (a, false) match { case (_, true) => () }
  MutableArray.set(a, 0, 7)
  g
}
f()
```

最初の入力は非網羅の警告付きで受理される。次の入力 `f()` で、どちらの REPL も失敗した照合の対象を `(<mutable [7, 42]>, false)` と表示する。更新を済ませた配列が生きている。

- `capture-read.kel` で `g` の本体を `MutableArray.get(a, 0)` にすると、両者がリージョンの流出を拒否する。
- `capture-quiet.kel` で `fn() => { let _ = a; () }` を返すと、厳格な網羅性検査にも通る。KIR は `(closure "main/f$0" (local 0))` と配列を捕捉する。

[KIR への変換で run は消える](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/IRSpec.md#L85-L93)。[GC はクロージャの環境をたどる](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-rt/src/gc.rs#L724-L740)。これは、領域を離れたら全割り当てを解放する実装を想定する読者にとって重要な差である。今回、外側から型の付いた読み書きができる例は得ていない。保証を「後続の入力から、その `h` の `Heap[h]` を必要とする操作を実行できない」と書けば、型の規則、実装、観察の三つが一致する。診断に内部の値をどこまで含めるかは別に決められる。

### 4.2　初期化の作用は、公開関数の型からは読めない

`init.kel` のトップレベルが `echoln("init")` を実行し、純粋な恒等関数 `id` を公開する。`caller.kel` はこれを import し、`pub let call(): Int32 @ {} = id(42)` と定義する。型検査の表示は `call : () => Int32 @ {}`、実行は `init`、`42` の順だ。

[§13.7](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1735-L1740) の規則に沿う。呼び出しの作用は関数型で正しく分かる。一方、依存先を一つ増やすときの作用を調べるには、その先の初期化をたどることになる。ライブラリを配布する段階では、型検査器がファイルごとの初期化の行と、推移的な import を含めた行を別に報告できるとよい。出力を行わないはずのライブラリの検査にも使える。

### 4.3　ハンドラの価値は、途中で計算を捨てる場面で分かる

[§13.5–13.6](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1641-L1678) では、継続を再開できるのは高々一度で、二度目は実行時エラーになる。再開可能な操作を受けて、あえて再開せずに値を返すと、節の値が決まってから中断した計算が破棄される。返り値の型が `Never` の操作では、節の本体を始める前に破棄される。たとえば後始末とエラー報告の両方が文字を出力すれば、この時間差がそのまま印字順に現れる。

[標準環境の finally_](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/lib/prelude.kel#L550-L558) は、正常ならハンドラを抜けた後、破棄時なら `cancel` 節で `cleanup` を呼ぶ。この抽象化を Keleut 自身の短い定義で表せる。これは言語設計の成功である。利用者が個々の `cancel` 規則を毎回考えずに済むだけの力が、基本操作にある。

今回の `cleanup.py` は、1〜3 回の操作に、末尾で再開、再開後に加算、再開せずに値を返す、の三択を与えた。最後は正常終了、`Never` の操作、ゼロ除算の三通り、後始末は 1 層と 3 層である。計 234 本について、予想される印字列と終了コードを Python で先に計算し、Diktor の構文木評価、同 KIR 評価、Rust インタプリタで調べた。702 回とも一致した。エラー時は診断の種別も検査した。途中で打ち切る組には、同じ実行経路を通るものも含む。

別の `mix.kel` では、`Array.each`、`Ref`、三つのエフェクト、ガード、末尾と非末尾の再開、後始末中の操作を組み合わせた。両者の KIR は同一だった。その一つを使い、論理的な深さの上限を 1 から 32 まで変えた。Diktor と、Rust の `--gc-stress` および `--no-yield-prune` で、標準出力、標準エラー、終了コードが各上限でバイト単位で一致した。上限 13 まではエラー、14 からは三つの戻り値 `43`、`100`、`200` と、`cancel` 中の脱出を抑制した記録を得た。

## 5　空間と時間の評価

### 5.1　空リストを渡す末尾再帰にも、増え続ける引数がある

```keleut
let rec go[A: Eq](xs: List[A], n: Int32): Boolean @ {} =
  if n == 0 then xs == Nil else {
    let ys: List[List[A]] = Nil
    go(ys, n - 1)
  }
let start: List[Int32] = Nil
echoln(show(go(start, 100000)))
```

`List[List[A]]` の部分だけを `List[A]` にした対照と比べた。Rust インタプリタで `--max-depth 20` を指定し、50 万、100 万、200 万回について Linux で各 3 回、プロセス全体の最大常駐メモリの中央値を測った。すべて `true` で終了した。

- 型を固定したときは順に 13.58、13.50、13.37 MiB。
- 型を一段ずつ深くしたときは 20.32、33.36、59.55 MiB。

KIR には `call tail noyield` とあり、直下に `(dinst "prelude/instance:Eq[List]" (env 0))` がある。値はずっと `Nil` で、反復のたびに `Eq[A]` から `Eq[List[A]]` の辞書を作る。[LIR の辞書生成](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-lir/src/dict.rs#L87-L101)、[実行時の確保](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-rt/src/ctx.rs#L580-L589)、[GC の走査](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-rt/src/gc.rs#L724-L740)をたどると、前提一つなら 3 ワードで、前の辞書を参照したまま新しい辞書を作ることが分かる。最後の比較に渡すため、鎖の全体が生きている。

ここで末尾呼び出しは機能している。回収できないごみがたまった証拠もない。[§5.7](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L518-L523) の「一定のメモリ」を、呼び出し元へ戻るための情報が回数に比例して増えない、という保証に絞るべきだ。[末尾 resume](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L551-L556) と [§13.5](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1644-L1645) にも同じ区別が要る。明示された引数が一定の大きさでも、暗黙の辞書やクロージャの環境を通して生きているデータが増えうる。再現は `dict.kel` と `measure.py`。

### 5.2　整列済みのフィールドを、起動時にもう一度二乗時間で並べる

既知のレコードの拡張では [LIR 変換](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-lir/src/record.rs#L76-L105)が値をソース順に評価した後、ラベル番号で安定整列する。[レイアウトの登録](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-lir/src/record.rs#L54-L74)は最適化用の記録数の上限を超えても行う。[実行開始時](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-rt/src/ctx.rs#L128-L141)にこの列を[共通ランタイム](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-rtcore/src/lib.rs#L282-L297)に渡す。[Wasm ホスト](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/host/keleut-host.mjs#L515-L522)にも同じ登録がある。

[C の krt_shape_intern](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/rtcore/shape.c#L165-L179) は、各ラベルについて、自分より小さいものと自分より前の同値のものを全件数え直す。既に昇順でも比較回数は N² となる。`shape.c` だけを GCC の `-O2 -ffreestanding` でコンパイルし、昇順のラベルを空の表に入れる呼び出しの CPU 時間を 7 回ずつ計測した。中央値は 4,000 個で 19.195 ms、8,000 個で 61.077 ms、16,000 個で 289.741 ms だった。プログラム全体の起動時間や、一般的な小レコードの損失を示す数値ではない。

重複を許す昇順かを一度走査し、そうなら順にコピーして、位置を要求された場合だけ `pos[i] = i` とする。順序の違う入力は既存の経路に残せる。重複ラベルの並びが言語の意味を持つので、安定性を試験条件に残したい。[作業記録の V382–384](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/log/261222-3-record.md#L670-L673) は除去や型検査の費用を追っている。今回測ったのは、それに続くランタイムの費用である。

## 6　移植性と対話環境

### 6.1　同じ KIR でも、数学関数の末尾 1 ビットで終了コードが変わる

```keleut
extern "C" let sin(x: Float64): Float64 @ {}
echoln(show(sin(18.0)))
echoln(show(if sin(18.0) == -0.750987246771676 then 123 else 1 / 0))
```

`sin.kel` から両者が出した KIR は同一である。このバイナリを読ませると、今回の環境では Diktor が `-0.750987246771676` と `123` を出し、正常終了した。Rust インタプリタは `-0.7509872467716762` を出し、ゼロ除算で終了コード 3 になった。両値は隣接する倍精度数で、真値はその間にある。

[言語仕様 §17](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L2287-L2294) と [KIR の例外規定](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/IRSpec.md#L36-L47) が許している数値差である。ただし「出力の最後の一桁を無視すれば同じ」では済まない。戻り値を条件分岐に使えば、出力や終了の種類に関する制約はその先にも及ぶ。バックエンド間の完全な再現性を重視するなら、関数実装を揃えるか、数値差に依存した制御の例を例外規定に書く必要がある。差分試験で全出力に一律の許容誤差を与えるのは危険だ。

### 6.2　V387 の 2 件をどこまで説明できるか

[実施記録](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/log/261222-3-record.md#L559-L565) にあるうち [show_limit/0016](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/conformance/corpus/show_limit/0016-recorder.kel) は、レコードの拡張を加える前の入力でも差が出た。次の二入力まで縮められる。

```keleut
let z = {a = 0, b = 0}
({b = 2, a = 1}, 1) match { case (_, 2) => 1 }
```

警告まで両者は一致する。照合失敗の実行時診断は、Diktor が `({b = 2, a = 1}, 1)`、Rust が `({a = 1, b = 2}, 1)` を示す。元の入力のように各値を 32,768 バイトにすると、処理系が先に書いたフィールドの途中で表示が切れる。[§18](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L2314-L2326) と [IRSpec](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/IRSpec.md#L39-L43) が認める差だ。REPL で受理した値の表示順には別に[型から作ったレイアウト](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/types/session.rs#L94-L102)がある。診断の中の値と、正常に表示した値とは分けて比較すべきである。

[tail_calls/0011](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/conformance/corpus/tail_calls/0011-nontail_resume.kel) は元の入力でも、今回独自にレコードの拡張を先頭に足した入力でも、両処理系の REPL が `ok` を出した。当時の変換済み入力は[リポジトリ外の作業資料](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/log/261222-3-record.md#L12-L14)で、同一条件での再現には至らなかった。こちらの原因は未確定である。`repl-order.kel`、`repl.py`、`repl.log` に残した。

## 7　言語と処理系を一体として見た評価

### 7.1　何を簡単に書ける言語か

[README の sum_positive](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/README.md#L32-L66) はよい入門例だ。数の蓄積には局所的な可変状態、負数をどう扱うかには外側のハンドラを使う。呼び出し側は、途中で負数が見つかったという出来事を記録するか、そこで計算を打ち切るかを決められる。合計の保持方法は知る必要がない。[with_stdout](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/lib/prelude.kel#L389-L393) でも、抽象的な出力先を具体的な出力先へ変換する仕事が型で分かる。こうした「手順は共通で、途中の判断を外から与える」プログラムに Keleut の長所が出る。

宣言を読む負担も考えられている。名目的な `newtype` は再帰するデータや独自のインスタンスが必要な型、構造的ヴァリアントは複数の処理から集まる結果、行多相レコードは必要なフィールドだけを読む関数に向く。追加のフィールドを暗黙に捨てない[型の一致規則](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L234-L244)と整合する。`with` は後続の計算を関数にするため、通常の関数一つを使って `finally_` の有効範囲を書ける。反面、[その中では外側の resume は使えない](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1629-L1636)。糖衣構文の展開が、そのままスコープの規則になる好例だ。

型クラスは、[型構成子とクラスの組ごとに一意](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1274-L1281)で、宣言できるファイルも限る。後から別のライブラリを取り込んだせいで既存の `Eq` が別の比較を始める余地を小さくしている。[Functor の map](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1283-L1297) がコールバックの行を外に伝える点もよい。一方、[異なるクラスの同名メソッドを同時に導入できない](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1157-L1158)ので、`C.m` と書けるのに、独立に作ったクラスを一緒に使えないことがある。クラス名だけを import して、修飾して呼び出す経路があれば、名前の取り合いを避けられる。

[原典の並行処理](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/sample.kel#L737-L757) は将来像である。[現行の標準環境](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1735-L1740) にスケジューラやチャネルはなく、呼べる C 関数は指定の数学関数 5 個に限られる。[String](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L355-L363) は任意のバイト列で、切り出し後の UTF-8 の妥当性は保証されない。現在の状態では、純粋な計算と、ハンドラで環境を与えられる処理の実験に適する。外部 I/O やテキスト処理を多用する日常の道具を組むには、標準環境の選択肢が少ない。

### 7.2　KIR は不具合の位置を教えてくれる

KIR では、名前の解決、辞書の受け渡し、クロージャの捕捉、末尾位置が明示される。このレビューでも、誤って見える `9` はすでに KIR の名前解決で決まり、`sin` の差は同じ KIR を渡してから生じ、辞書の鎖は KIR の式と実行系のオブジェクトの両方で説明できた。境界の切り方がよい。[KIR 1.0 の版管理](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/IRSpec.md#L1785-L1802)も、意味を変える改訂と読み飛ばせる追加を区別し、古い標本を維持する方針が明確だ。

[操作節の分類](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/IRSpec.md#L763-L781)も評価できる。返り値が `Never` なら N、残りのうち非末尾の再開を含まない節は T、それ以外は G。リーダが分類を再計算して照合する。[LIR](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/doc/lir.md#L1189-L1234) は T の末尾再開を `return`、G の末尾再開を `tail_resume` に落とせる。仕様が区別する制御の違いを利用して、頻出する場合の仕事を減らしている。

実装の共有には、試験結果を読むときの注意点がある。[Rust のパーサ](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-front/src/parser.rs#L1-L12)は Diktor と同じ Menhir の解析表と動作手順を使う。[JIT](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-interp/src/native.rs#L60-L73) のエフェクト命令はインタプリタと処理を共有し、復元した継続の区間はインタプリタが走らせる。[WasmGC](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/keleut-wasm/src/lib.rs#L1-L18) は独自のコードを生成するが、LIR や共通ランタイムを使う。これらは保守上の利点になり、同じ原因で同じ間違いをする可能性も残す。6 通りが一致した結果を、独立した 6 件の正しさの証拠として扱うべきではない。

### 7.3　コーディングエージェントを使う開発について

[今回の変更記録](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/log/261222-3-record.md#L634-L649)には、比較で診断の文言を捨てる処理の撤廃、選択を一命令にまとめる変更、タイムアウト時の期待出力の上書き防止がある。とりわけ最後の変更は、処理系を作る作業と、処理系が正しいかを判定する作業の双方を自動化する開発に欠かせない。

私なら、試験の期待値の出所を三つに分けて残す。

1. 仕様から一意に決まる値。たとえば `Never` の節より先に内側の後始末が終わること。仕様の節と観測する事象を同じ試験に書く。
2. 仕様で許された複数の結果。たとえば診断内のレコードの順序。許す違いを限定し、元のバイト列と終了コードを保存する。
3. 現在の実装の振る舞いを記録しただけの値。たとえば分解束縛の例の `9`。言語設計上の決定を経るまで、将来の正解に昇格させない。

[独立に値を列挙する網羅性試験](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/test/exhaust_oracle.t#L1-L16)と[§18 の変換試験](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/conformance/transform.py#L1-L33)は、この方向で特に有効だ。前者は開いた行を生成しない。開いた行を別の用途で具体化し、閉じた結果に対する反例を、パーサに戻して照合できるところまで広げると、今回の `#x` を捉えられる。字句規則、名前の解決、型検査をまたぐ性質は、同じ部品同士の比較が何度成功しても検査できないことがある。

## 8　調査の範囲と再現性

[ja/bleeding の対象コミット](https://github.com/mishinaha/keleut/tree/441b3b625b2331d8859585fba7f63230f3c7772e) は `441b3b625b2331d8859585fba7f63230f3c7772e`、サブモジュールは [mishinaha/diktor](https://github.com/mishinaha/diktor/tree/769f9a768894752125a3fcef0d236c35c5460f8a) の `769f9a768894752125a3fcef0d236c35c5460f8a`。言語設計の原典と現行仕様の関係は [LangSpec §1](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L3-L12) に従った。調べた範囲は、設計原典、言語仕様、KIR と LIR の仕様、二つのフロントエンド、標準環境、実行系の主要経路、適合試験、直近の設計・実施記録である。

[CI 実行 51009939485](https://github.com/mishinaha/keleut/actions/runs/51009939485) は直前の `50b3ba1d` を対象に全 33 ジョブが成功した。[ワークフロー](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/.github/workflows/ci.yml#L5-L10)の起動は手動または `ja/ci/**` への push である。対象コミットとの差は[作業記録への追記](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/log/261222-3-record.md#L621-L630)のみと確認し、この実行の `kbin` 成果物から Diktor、RustKeleut、kconform を取り出して追試した。

- [既存試験](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/kconform/src/pairs.rs#L1-L24)は 95 ファイル、5,504 コマンドを `dk,dk-ir,kf,ki,x-ir,kr-ki` の 6 通りで実行した。期待出力との比較は 33,024 件。未登録の差分 0、[登録済みの差分](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/conformance/known-diffs.toml#L1-L10) 124、試験失敗 0。[正規化](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/crates/kconform/src/normalize.rs#L1-L15)前の期待出力との不一致は 62 件で、既知差分のうち今回使わなかった項目は 22 件だった。これらは異なる集計値である。
- 抽出し直したコーパスの 1,934 本と索引を、対象コミットのファイルと照合した。KIR の往復試験は書き出せた 904 本と固定標本 19 件に全件成功した。書き出せなかった 1,030 本は対象外で、内訳は終了コード 1 が 976 本、2 が 50 本、4 と 64 が各 2 本。
- [意味を変えない変換](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/rustkeleut/conformance/transform.py#L1-L33)は種 `44133` で 1,934 本のうち専用オプションが要る 2 本を除く 1,932 本に試みた。処理系ごとに変換前後 7,550 組を調べ、規則違反の報告は 0。入れ替えで片方だけが受理された組が各 2 組ある。[§18.2](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L2358-L2388) は両方が受理された場合の結果を保証する。
- [設計原典](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/sample.kel)を[補助宣言](https://github.com/mishinaha/diktor/blob/769f9a768894752125a3fcef0d236c35c5460f8a/test/sample/stubs.kel)とともに両処理系で型検査し、表示された 68 行も一致した。言語仕様の `keleut` コードブロック 37 本を個別に検査すると、33 本を受理した。残る 4 本は [条件式の図式](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L575-L585)、[型の曖昧さの例](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L660-L668)、[再帰群の拒否例](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L717-L723)、[開いた行の比較の拒否例](https://github.com/mishinaha/keleut/blob/441b3b625b2331d8859585fba7f63230f3c7772e/doc/LangSpec.md#L1375-L1378)で、単独で通るべき例の失敗はなかった。
- 添付資料の固定入力は 39 ファイル。両処理系の型検査、評価、REPL、厳格な網羅性検査、KIR の比較など 255 件の観察を再実行し、記録と照合した。型検査を通った 30 件では WasmGC も生成し、`program.wasm` と `rt.wasm` が Node 24.24.0 の `WebAssembly.validate` に通ることを確認した。

今回の環境には LLVM 22 がない。配布された Rust バイナリのロードには、LLVM の関数を呼ぶと直ちに終了コード 98 で止まる代替ライブラリを用いた。上記の追試では LLVM の呼び出しは生じていない。処理系全体の再ビルド、JIT 実行、指定の Node 26.9 以降での WasmGC 実行は今回の独自検証に含めない。モジュールの検証だけでは、ホストとの接続や実行結果の一致は確かめられない。これらの経路については CI の記録とコードの読解を根拠にした。

再現用の `Keleut-441b3b62-tests.zip` には、`cases/`、実行と比較のスクリプト、後始末の独立試験、測定と検査の記録、手順を収めた。ビルド済み実行ファイルは含まない。リポジトリの内容は変更していない。

## 結論

最初に決着を要するのは、名前の解決である。前方参照が選んだ値の違いは、実行に成功すると診断に残らない。次は、二つの用途をまたぐ行の具体化をどこで制限するかである。これが決まらないうちは、型の表示や網羅性の反例を読んでプログラムを直せるという保証が弱い。添字の内部エラーは言語全体の決定を待たず、局所的に直せる。

Keleut は、計算の途中で制御を渡し、受け取り、あるいは捨てるときに何が起きるかを、かなり正確に記述できる。その精度を、「この名前は何を指すか」「この表示どおりの型をどう書くか」という、プログラマが毎日使う二つの問いにも及ぼせるか。そこに、実験に使える言語と、安心してコードを預けられる言語の境目がある。
