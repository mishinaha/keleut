# Keleut 言語仕様・処理系レビュー

2026年12月23日　[ja/bleeding の 81280eb6](https://github.com/mishinaha/keleut/commit/81280eb620cd0a3c72dd1b0a137811f00b356027)　／　[Diktor f9658cf](https://github.com/mishinaha/diktor/commit/f9658cfdcf258df73551b3bcefa2a30b6063245c)

## 総評

Keleut の設計が最もよく分かるのは、処理に失敗したときである。操作の戻り型を `Int32` から `Never` に変える。ハンドラ本体には手を触れない。それだけで、ハンドラの仕事と後始末の順が逆転する。型が、値の種類に加えて、残された計算をいつ捨てられるかまで記述しているからだ。

こうした細部を、Keleut で書いた標準環境、OCaml の参照処理系、Rust の主処理系で一貫して説明し、実行できる。ここがこの言語の一番の強みである。とりわけ、実装が複雑になりやすい箇所を中間言語の意味論として明記し、別の経路で検証できるようにした判断は優れている。

現時点で最も重く見るのは、処理系の答えを人間やコーディングエージェントが次の入力に使う場面だ。意味の異なる三つの関数が同じ型に見える。網羅漏れの例を写すと型検査に落ちる。既知の診断差を許す試験が、終了コードの変化まで見逃す。いずれも、同じ答えを出した処理系の数を数えるだけでは見つからない。

本稿は [現行仕様 §1](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L3-L12) の区別に従う。現行の動作は `LangSpec.md` に照らし、`sample.kel` は未実装の設計を含む原典として扱う。以下の「実測」は今回の実行、「仕様どおり」は現行の規則から導ける挙動、「設計判断」は筆者の評価である。再現例は別添の `cases/`、観測値は `logs/results.json` にある。

## 1　優先して直したい三点

### 1.1　同じ型表示から三通りの意味が読める

実測。次の `collision.kel` を二つの型検査器に渡した。

```keleut
newtype A = Mark
let id[T](x: T): T = x
let fixed[T](x: T): A = Mark
let only(x: A): A = x
```

両方とも次を表示した。

```text
id : (A) => A
fixed : (A) => A
only : (A) => A
```

`id` は任意の型の値を受け取って同じ型の値を返す。`fixed` は任意の型の値を受け取って名目的な型 `A` の値を返す。`only` はその `A` しか受け取れない。`two-results.kel` で恒等関数と定数関数に `true` を渡すと、それぞれ `Boolean` と名目的な `A` が返る。`print-type.kel` では表示を値の注釈に移すと、恒等関数まで `Boolean` を受け付けなくなる。

同じ問題は行にも及ぶ。`newtype R1 = End` があると、`row-name.kel` の表示には `{x: R1 extends R1}` が現れる。前の `R1` は型、後ろは生成されたレコード行変数である。直近でカインドを分離した効果が、ここで読者から見えなくなる。

[表示前の走査](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/show.rs#L65-L113) は名目的な型の名前を収集している。だが [Rust の採番](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/show.rs#L128-L158) も [Diktor の採番](https://github.com/mishinaha/diktor/blob/f9658cfdcf258df73551b3bcefa2a30b6063245c/lib/show.ml#L191-L230) も、`ABCDE` や `R1` から名前を決めるときにその集合を避けない。[既存の書き戻し試験](https://github.com/mishinaha/diktor/blob/f9658cfdcf258df73551b3bcefa2a30b6063245c/test/gen_writeback.t#L1-L15) はこの衝突を明示的に対象から外している。これは推論した型の取り違えを示す例ではない。型の区別が表示の段階で失われている。

型変数の候補名から、そのスコープで使える名目的な型名とエフェクト名を除くのが小さな修正である。ただし `id` の型だけを走査しても、外にある `A` は見つからない。根本的には、一般化した変数を明示する表示がよい。たとえば説明用に `id[T] : (T) => T`、`fixed[T] : (T) => A`、`only : (A) => A` と出せば区別がつく。コピー用には、型パラメータと制約を含む関数宣言の形を生成できる。回帰試験では再表示の一致とともに、元と同じ型の引数を受け取れるかを調べたい。

### 1.2　網羅漏れの反例を補うと型エラーになる

実測。`open.kel` は、先頭の `_item` が真のレコードにだけ答える。

```keleut
let head[R](r: {_item: Boolean extends R}): Int32 =
  r match { case {_item = true} => 1 }
```

両方の処理系が `たとえば (false,) が漏れています` と警告した。`case (false,) => 2` を足した `tuple-fix.kel` は終了1となる。1要素タプルはそこで行を閉じるが、`R` は任意のままにしておく必要がある。`case {_item = false} => 2` を足した `record-fix.kel` は警告なしで通る。後者なら `(false, 5)` や `{_item = false, name = "x"}` も受け取れる。

[§11.2](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1180-L1186) は分かっているフィールドだけを示してよいとし、[Diktor の既存試験](https://github.com/mishinaha/diktor/blob/f9658cfdcf258df73551b3bcefa2a30b6063245c/test/numeric.t#L854-L866) は実際に `(1,)` が `(1, 5)` を含む意味だとしている。だが [§8](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L965-L972) と [原典](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/sample.kel#L179-L187) は開いた行をタプルに戻さないと定めている。ここには、反例を「値の一部分」と読む規約と、同じ記法をソースのパターンとして読む規約の衝突がある。網羅漏れの有無自体は正しく判定されている。

[Rust の反例生成](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L433-L468) は行の末尾を捨て、再構成時に `IPat::Record(fs, true)` とする。[表示処理](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L677-L698) にはすでに開閉を区別する分岐がある。[Diktor](https://github.com/mishinaha/diktor/blob/f9658cfdcf258df73551b3bcefa2a30b6063245c/lib/exhaust.ml#L520-L545) も同じ判断をしている。反例生成まで行の開閉を保ち、開いていればレコード記法を使えばよい。[独立した網羅性試験](https://github.com/mishinaha/diktor/blob/f9658cfdcf258df73551b3bcefa2a30b6063245c/test/exhaust_oracle.t#L1-L16) が除外している開いた行に対しては、表示を一節として補った関数を再び型検査する試験が効く。

もう一つの境界が可視性である。`opaque.kel` では `Meter.T` が非公開の `Meter.Rep` を公開エイリアスで包む。外側の空の `match` に対して示された `Zero` を節に書くと、今度は非公開のコンストラクタを使えないと叱られる。これは [§15.1](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1954-L1956) どおりだ。利用者に必要なのは、ここから名前で分解できないことと、`case _` で扱えることである。公開エイリアスを表示に残す意味もここにある。

`two-warnings.kel` では同文の警告が二つ続き、どちらの `match` かを識別できない。[検査キューとメッセージ生成](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/exhaust.rs#L946-L987) に照合箇所の位置を渡し、該当箇所と書ける補完例を一組にして出す価値が高い。

### 1.3　既知差分の登録が、別の回帰まで許す

実測。対象は [import.t の298行](https://github.com/mishinaha/diktor/blob/f9658cfdcf258df73551b3bcefa2a30b6063245c/test/import.t#L296-L300) と [V217 の登録](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/conformance/known-diffs.toml#L465-L474) である。ディレクトリをソースとして開けない場合、両処理系の終了コードは64で、診断の先頭が `diktor:` と `keleut:` で異なる。

試験の該当3コマンドと登録1件を一時ディレクトリに切り出し、`dk,kf` で比べた。実物のコンパイラには変更を加えていない。

1. そのままなら既知差分2件、未登録0件で `kconform` は終了0。
2. 実験用のラッパーで `check` の診断を `a completely different diagnostic` に、終了コードを1に替えても、既知差分2件、未登録0件で終了0。
3. この登録だけを外すと、同じ変化で未登録差分2件、終了1。

2件になるのは、期待出力と基準ペアの双方に対して比較するからである。手順は `known.py`、差分の全文は `logs/known.log` に収めた。

[条件の既定値](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/kconform/src/known_diffs.rs#L69-L106) は `When::Always` であり、[照合関数](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/kconform/src/known_diffs.rs#L125-L146) は該当するパス、行、ペア、比較種別がそろうと結果の内容を問わない。対象版の台帳80項目のうち37項目が V217 だった。同一グループの [バックエンド間比較](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/kconform/src/main.rs#L622-L657) は登録の影響を受けない。

V217 には接頭辞だけを照合する専用条件が適する。対象となる診断の行頭だけを同じ表記に戻し、残るバイト列、行数、終了コードのすべてが一致する場合だけ通す。利用者のプログラムが書いた同じ文字列は置換の対象から外す。試験器自身に上の三つの試験を持たせれば、何を許したかを検証できる。

## 2　言語としての評価

### 2.1　エフェクトの型が後始末の時刻を決める

`abort.kel` と `discard.kel` は操作の戻り型だけが違う。

```keleut
effect Stop = { stop: () => Never }
let driver(): Int32 @ Console = {
  with _ = finally_(fn() => echoln("outer"))
  with _ = finally_(fn() => echoln("inner"))
  perform stop()
} handle { case stop() => {echoln("handler"); 7} }
echoln(show(driver()))
```

`Never` なら `inner → outer → handler → 7`、`Int32` なら `handler → inner → outer → 7` の順に出力した。前者は再開する値がないので、操作節の本体を実行する前に継続を捨てられる。後者は操作節が `resume` する余地があり、節の値が決まって初めて捨てる。[§13.6](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1712-L1746) の区別が実行結果にそのまま現れる。

[プレリュードの `finally_`](https://github.com/mishinaha/diktor/blob/f9658cfdcf258df73551b3bcefa2a30b6063245c/lib/prelude.kel#L530-L558) は、通常終了の経路と `cancel` の経路で後始末を一度ずつ記述し、一回の実行ではどちらか一方だけを通る。`with` は後続の文を関数にまとめて最後の実引数に加えるだけで、この用途にも使える。例外と資源管理を同じ規則で説明できることに、言語機構を増やさずに済んだ以上の価値がある。

実務上は、操作の戻り型を `Never` に変える変更には実行順の互換性が関わる。ファイルを閉じる操作と、失敗を受けて代替のファイルを開く操作を考えれば、どちらが先かは重要である。なお [再開は一度まで](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1681-L1710) で、二度目の実行をあらゆる場合に静的に排除する保証ではない。

### 2.2　行の設計は一貫している。添字と更新がその一貫性を崩す

異なるラベルの順序は無視し、同じラベルどうしの順序は保つ。この規則一つで、フィールドを重ねてから取り除く操作、`_item` を繰り返したタプル、入れ子の `Heap` を説明できる。[§3.4](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L266-L276) の簡潔さは本物である。レコード行とヴァリアント行を別のカインドにした直近の判断にも賛成する。構造の似ているデータを、書けるラベルや操作の違いに応じて区別できる。

ところが `dual-label.kel` には紛らわしい例がある。

```keleut
let n = {_0 = 1, _item = 2}
let p = {n with _0 = 42}
let {_0 = x} = p
echoln(show(n._0))
echoln(show(p._0))
echoln(show(x))
```

答えは `2`、`2`、`42` である。`_0` というフィールドを更新して、直後に `p._0` を読んでも、更新した値は得られない。選択だけが [構文解析時](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/actions.rs#L496-L549) に `_item` の選択へ変換される。`_item` がなければ [補足診断](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/elab.rs#L2955-L2986) が出るが、両方があると正常終了する。

これは現行の [§7.3 と §8](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L934-L963) から導ける。その上で、レコードのラベルに限り `_` と十進数字だけの名前を予約する設計を支持する。変数名やモジュールの値名を同時に禁ずる理由はない。既存のソースを保つなら、少なくとも両方がある閉じたレコードの選択時には、どちらを読んだかを示せる。

表記のもう一つの境界は空のパターンだ。`case {}` は `{x = 23}` を受け取り、`case ()` は受け取らない。これは [現行の規則](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1069-L1073) と実測が一致する。[原典183行](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/sample.kel#L179-L187) の「パターンでも同じ」という説明は、`{}` が空の値にも一致することと、空の値だけに一致することを分けて書く必要がある。

### 2.3　推論順が計算結果に入り込む

[§18.2 に明記された例](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2479-L2489) を、順序と最外のエフェクト注釈の有無を変えて試した。

```keleut
let rec g[T](x: T): T = x
and f(w, v) = { g(w); g(v) }
echoln(show(f(1i64, 2147483647) + 1))
```

この順では `f : (A, B) => B` となり、出力は `-2147483648`。`f` を先にすると `f : (A, A) => A` となり、出力は `2147483648`。`g` の返り値に `@ {}` を明記すると両方とも前者になる。`rec-ab`、`rec-ba` と各 `-closed` が対応する。

[§6.3](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L738-L766) の規則では、不完全なシグネチャの関数を前方から参照する間は単相で、後方からは一部の変数を具体化できる。この例では、二つの `g` の使用が同じ型を要求するかどうかで、整数の幅まで決まる。既知の仕様だが、開発者が関数の順序を整理するだけで正常終了するプログラムの数値が変わるのは代償が大きい。

この例では `g` は `f` に依存せず、相互再帰ですらない。群の依存グラフを強連結成分に分け、依存先から独立に型を決め、同じ成分に属する不完全な束縛だけを相互に単相とする方式には具体的な利点がある。真に相互再帰する成分の多相再帰には、引き続き完全なシグネチャを要求できる。受理範囲が変わるため、これは言語変更として比較すべき案である。

### 2.4　宣言の可視性と初期化

値の前方参照を廃した変更を支持する。`former-forward.kel`、`former-row.kel`、`rows-repeated.kel` はいずれも両処理系が型エラーとして拒否し、過大な添字 `index-limit.kel` は構文エラーで止まった。`row-argument.kel` では `Tagged[{x: Int32}]` と `Message[#Data(Int32)]` のいずれも書き戻せた。[直近の変更記録](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/log/261223-1-record.md#L74-L95) の主な変更点は追試で確認できた。

残る大きな例外は型クラスのインスタンスである。

```keleut
newtype N(Int32)
let n = N(12)
echoln(show(n))
type instance Show[N] { let show(N(x)) = show(x) }
```

`instance-late.kel` は型検査を通り、実行時に未初期化の `Show[N]` で終了3。宣言を使用の前に移せば `12` が出る。[§6.4](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L803-L811) はこの順序を明記している。関数の本体から後ろのインスタンスを参照できることは便利である。ところが、この例のように初期化の式がその場でメソッドを呼ぶ場合には、早期の診断が可能だ。一方、すべての辞書を単純に前へ移すと、メソッドがまだ初期化されていない値を参照する可能性が残る。

モジュールでは公開範囲がもう一つの順序を作る。`lib.kel` では `pub module M` で公開した `x = 1` の後に、`module M` を再び開いて `pub let x: Int32 = 2` を加えた。`module.kel` から読んだ `M.x` は1、同じライブラリ内から `M.x` を読む `here()` は2だった。[§15.3–15.4](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2023-L2051) が、同じファイルから見えるものと外部に公開するものを分けた結果である。この設計では、名前解決の説明に「参照先のファイルと宣言位置」を出せるだけで、診断の実用性が上がる。

[§16.2](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2240-L2245) の `show(x)` と `Show.show(x)` の同一性にも、`show` が隠されていないという前提がある。`shadow-method.kel` は `local`、`42` と出力する。[探索順](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2130-L2140) が明確なので、前提の一言を補えば済む。

### 2.5　エフェクトを省略する費用

[§13.2](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1535-L1586) には、宣言の種類と矢印の位置によって最外の `@` を省略したときの意味が変わるという規則がある。非公開関数で推論し、公開関数では空の行にする区別は理解できる。公開した契約が実装の変更だけで広がるのを防げる。

一方、以下の二つは人間の読み間違いを誘う。

- `skip[E](f: () => Unit @ E)` は `(() => {}) => {}` と表示される。`skip.kel` にある出力可能な関数を受け取れるが、表示を注釈に写した `skip-copy.kel` はその呼び出しを拒否した。[§13.1](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1494-L1508) が明記する制限である。`@` が一度しか現れない行変数も表示すれば、引数の純粋性との混同は減る。
- `effect Ask = { ask: () => String @ Console }` と宣言しても、`let f(): String @ Ask = perform Ask.ask()` が通る。`operation.kel` では `Ask` を処理した `g` の型は `() => String @ {}` で、値は `"yes"`。[実装](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/elab.rs#L2673-L2691) は操作型の先頭の矢印から引数と結果だけを取り出す。操作の引数に渡す関数の行には意味がある。先頭に書いても効かない注釈だけは、その位置で拒否するか、意味を持たないと知らせたい。

エラーの案内で使う節番号もこの問題に影響する。たとえば [この診断](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/elab.rs#L2527-L2531) の `§9` は `sample.kel` のエフェクトの節であり、`LangSpec.md` の §9 は構造的ヴァリアントである。文書名を含めて `LangSpec §13.2` とすれば読者が迷わない。

## 3　`@ {}` が保証する範囲

### 3.1　配列に触れる権限と、配列を保持すること

[§14.1](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1822-L1839) には見過ごしやすい区別がある。`run h` の外に `Ref[h, A]` や `Heap[h]` が型に現れる関数を返せない。他方、配列をクロージャが捕捉しても、その型に `h` が現れなければ返してよい。実行時エラーの診断は、その配列の内容を表示できる。

この区別を、正常終了するプログラムで確かめたのが `capture.kel` である。

```keleut
effect Stop = { stop: () => Never }
let work(): Int32 @ {} = run h {
  let a = MutableArray.new(1, 42)
  let see(b: Boolean): Unit @ {} = (a, b) match { case (_, true) => () }
  let report(): Int32 @ {} =
    finally_(fn() => see(false), fn() => perform stop())
    handle { case stop() => 7 }
  let first = report()
  MutableArray.set(a, 0, 99)
  first + report()
}
echoln(show(work()))
```

`see` の照合は意図的に非網羅的で、型検査時に警告が出る。既定の実行では、`stop` の巻き戻し中に `see(false)` が失敗する。`cancel` 中の失敗は記録され、元の巻き戻しが続くので、`report()` の値は二度とも7となる。標準出力は `14`、終了コードは0である。標準エラーには次の二つの値がこの順で現れた。

```text
(<mutable [42]>, false)
(<mutable [99]>, false)
```

プログラムに配列の読み出しを表す `get` は一つもない。診断を書いた処理系が内容を読んだのである。[§18](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2407-L2423) は観測対象を標準出力と終了の種類に限定している。この意味では上の二度の評価は同じ結果を返し、型の規則とも両立する。診断を通じて得られた値を Keleut の式から読み戻せたわけでもない。

この実験が問題になるのは [並行性の設計](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/sample.kel#L724-L744) にある [共有可変状態は存在しないという主張](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/sample.kel#L785-L789) である。`spawn.kel` は原典の操作型 `spawn: (() => Unit @ Async) => Unit` に、配列を捕捉した照合を渡す。両処理系で警告付きで型検査に通った。親はその後で配列を書き換えられる。ここで実行したのは逐次例であり、`spawn` の例では関数の定義を検査した。[現行の標準環境](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1800-L1805) にタスク実行機能はない。

したがって、型だけで「子が可変配列の API を呼べない」と言えることと、「別の実行主体が同じ記憶を読まない」と言えることには隔たりがある。並列に走らせるなら、タスクへ渡す関数の捕捉環境に条件を課すか、少なくとも診断が所有者以外の可変データを展開しない規則が要る。協調的な単一スレッドの実行と、複数スレッドの並列実行も区別したい。

現行の `Heap` には逆向きの制限もある。`Ref.set(y, Ref.get(x))` で `x` と `y` を別のリージョンに置くと、`@ {Heap[r], Heap[s]}` では `y` の位置、順序を逆にすると `x` の位置で拒否された。`regions-rs.kel` と `regions-sr.kel` がその例だ。[左端の `Heap` を使う規則](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1854-L1870) が、参照の脱出防止に加えて、異なる二領域を一つの式から直接操作することも制限している。これは反復の局所化を重視するなら納得できる。独立した二つの可変バッファ間のコピーまで想定するなら、制約が現れる具体的な場面として評価すべきである。

### 3.2　待機と外部世界への作用

`pinned.kel` は両処理系で型検査に通る。

```keleut
extern "C" let file_read(h: Int32): String @ Blocking
let read0(): String @ {} = pinned(fn() => file_read(0))
```

`read0` の本体は実行していない。[§17](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2380-L2405) で実行できる C 関数は数学関数5個に限られる。現状でファイルが読めるという主張ではない。

[原典のファイル操作](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/sample.kel#L597-L611) にこの型をそのまま採用すると、`pinned` によって `Blocking` が消え、外部の状態に依存する関数の行が空になる。待機する可能性と、外部の状態を観測したり書き換えたりする可能性は独立している。外部入出力には `IO` に相当するラベルを残し、`pinned` が取り除くのは `Blocking` だけに保つのが自然である。これは将来の並列計算の決定性を説明する際の前提にもなる。

## 4　実装の評価

### 4.1　KIR が二つの処理系を、LIR が三つの実行方式をつなぐ

[KIR 1.0](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/IRSpec.md#L14-L36) は型検査と精緻化を終えたプログラムを表し、[辞書](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/IRSpec.md#L610-L630)、[継続と操作節](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/IRSpec.md#L751-L784)、[初期化](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/IRSpec.md#L901-L923) を明示する。二つのフロントエンドが同じバイナリを出したか、同じ入力を二つの評価器が同じ意味で実行したかを別々に問える。実際、今回の `sin.kel` は KIR が同じで結果が違う。相違がフロントエンドより後にあると直ちに分かる。

Rust 側は [LIR の変換と検証](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-lir/src/lib.rs#L1-L21) を共有する。エフェクトの制御を共通の命令に落とし、`yield` の枝刈り、再開点、スロット割り当ての前後で検証する。[JIT とインタプリタの境界](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-interp/src/native.rs#L3-L31) はフレームのレイアウトを共有し、レジスタ渡しと値スタック渡しを接続する。継続を捕捉するとき、保存すべき値と GC が追うべき値を同じ表現に戻せるのが利点だ。

反面、ソース段階の一致には相関がある。[Rust の構文解析表](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/tools/gen_tables.ml#L1-L17) は Diktor の `parser.mly` から生成され、意味動作を移植している。型推論や反例表示も、コードを対照すると同じ手順が多い。文法の共有は保守にはプラスである。そこから得た二つの答えが一致することだけでは、文法や反例の意図まで正しいとは判定できない。

[REPL の復元](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/session.rs#L16-L25) は、型の単一化、宣言表、KIR の履歴で戻すべき範囲を分けている。一般化できない恒等関数に異なる具体型を渡し、その入力内で失敗させ、次の入力で文字列を渡す試験を行った。宣言の追加・再束縛も組み合わせた90通りで、失敗した入力自身の診断を除く表示は、失敗を挟まない基準と一致した。REPL の履歴を仕様の対象にした [§18.5](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2557-L2563) はよい設計である。

### 4.2　構造的な等値比較には二種類の順序がある

レコードの構築では [式に書いた順](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L399-L416) に作用が起きる。構造的な `Eq` では [ラベルのバイト列の昇順](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1420-L1429) に比較し、同名なら外側から進み、不一致で打ち切る。実行時の格納順はラベル番号順であり、これらを取り違えないことが重要だ。[辞書構成](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/unify.rs#L1345-L1359) に [ラベル名による安定な並べ替え](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-front/src/types/unify.rs#L1186-L1191) が入っている。

この順序を追うため、前節の `cancel` の性質を測定に利用した。構築時に各フィールドが識別子を標準出力に書く。要素の `Eq` は二つの整数を比較して真偽値を返すが、比較に先立って後始末の診断にその二値を一度だけ記録する。これで通常終了のまま、どの比較を行ったかが分かる。

`a, a, b, z` の並べ方は12通り。左右それぞれの並べ方と、不一致なし・1番目から4番目で不一致の5通りを掛けて720組となる。比較呼び出しは合計2,016回になる。`eq_order.py` で、この予測を Diktor の構文木、Diktor の KIR、Rust インタプリタ、Rust の `--gc-stress --no-yield-prune` の4条件と照合した。標準出力と標準エラーを分けても、同じ出力先にまとめても全件が予測と一致した。

`eq-custom.kel` では、常に偽を返す `Eq` を定義した値を自分自身と比較した。値そのもの、`Option`、リスト、レコード、タプル、ヴァリアントのすべてが偽だった。オブジェクトが同一という理由で比較を省くと、この結果を壊す。最適化の回帰試験に向く。

リストは仕様をもう一歩強くできる。[§12.4](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L1412-L1415) は等しい条件を記す。[プレリュード](https://github.com/mishinaha/diktor/blob/f9658cfdcf258df73551b3bcefa2a30b6063245c/lib/prelude.kel#L504-L515) は先頭から同時にたどる。`list.kel` では長さの違う二つのリストの先頭で比較が失敗し、`false` に到達せず終了3となる。先に長さを調べる実装とは結果が違う。レコードと同じように、比較の順序と短絡条件を明記する理由がある。

### 4.3　大きなレコードでは、途中の形をどれだけ保持するかが効く

[コンパイル時](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-lir/src/record.rs#L14-L30) はレイアウトを追うフィールド数を64個に制限し、生成する命令列の膨張を防いでいる。一方、[実行時の拡張](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/rtcore/shape.c#L190-L206) は変更前後のラベル配列を保持する。既存の形なら再利用できるが、長さが毎回違えば再利用は起こらない。

空の形から8種類のラベルを順に循環させ、一度に一つ追加した。`krt_shapes_labels_used` の実測は、1,001フィールドで501,501個、2,001で2,003,001個、6,001で18,009,001個だった。最後の値はラベル領域だけで72,036,004バイトに当たる。これは C の表の単体測定であり、Keleut プロセス全体の常駐メモリ量ではない。

長さ `n` までの全配列の保持量は `n(n+1)/2` である。[既知の V240](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/conformance/oom/shape.t#L1-L14) と、直近で改善された整列済みの単一シェイプの登録時間とは別の費用だ。実用上は毎回同じ形に更新する場合と、重ねるたびに新しい形になる場合を分けて測るべきである。後者には、中間レコードが外へ出ない連続拡張を一括構築に変換する方針が有力だ。フィールドの評価順と重複ラベルの順序を保つ必要があり、直前の試験がその確認に使える。

### 4.4　数値の移植性と内部仕様

`sin.kel` の `sin(18.0)` は、この環境の Diktor で `-0.750987246771676`、Rust インタプリタで `-0.7509872467716762` になった。前者のリテラルとの `==` は `true` と `false` に分かれる。同じ Diktor 産 KIR を使ってもこの違いは残る。[言語仕様 §17](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2380-L2387) と [KIR §1](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/IRSpec.md#L36-L48) が明示的に許す差である。同じ実行環境内での決定性と、異なる処理系間での再現性は別の保証になる。

文字列化については `rtcore` の C 版と `rt.wasm` を単独で呼び、Python で有効桁数を1から17まで増やして再読込する計算と比較した。固定乱数50,000個、各正規指数での2の冪とその前後6,138個、符号付きゼロ等7個の合計56,145個のビット列で両方が一致した。これは二つのビルドと別実装の参考値の一致であり、すべての浮動小数点数についての証明ではない。

ここには文書を改善できる点が三つある。

- `float.kel` の `1125899906842624.25` は、末尾を `.2` にしても `.3` にしても同じ `Float64` に戻る。表示は `.2`。[実装の偶数丸め](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/rtcore/f64show.c#L290-L306) を [§16.2](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2254-L2263) にも書けば、ちょうど中間の候補を決められる。
- `overflow.kel` では `1e999` は `inf`、`-1e-999` は `-0.0` となり、`case 1e999` は正の無限大に一致した。[§4.3](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L357-L361) の専用の綴りがないことと、十進リテラルが丸めによって無限大になることを分けて記すのが正確である。
- [LIR の説明](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/doc/lir.md#L543-L549) は数学関数5個すべての組み込み関数化を禁ずるように読める。[LLVM](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-llvm/src/codegen.rs#L1149-L1161) は `sqrt` に `llvm.sqrt.f64`、[Wasm](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-wasm/src/func.rs#L1637-L1646) は `f64.sqrt` を使う。平方根の結果の誤りを示す証拠はない。禁止対象を `rtcore` 経由の4関数に限定すれば実装と合う。

### 4.5　導入と保守

[README](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/README.md#L23-L30) は LLVM がなければ `--no-default-features` と説明する。この指定で省けるのは JIT と LLVM 22 共有ライブラリである。[CLI の依存](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-cli/Cargo.toml#L13-L32) に `keleut-rtcore` は残り、[ビルドスクリプト](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-rtcore/build.rs#L84-L96) は x86_64 ターゲットを要求する。[C と wasm32 のビルド](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-rtcore/build.rs#L123-L150) はどちらも走るので、既定の `clang`、`llvm-ar`、`wasm-ld` または指定した代替コマンドが必要になる。README のビルド節だけでこの区別が分かるようにしたい。

[Wasm の追加検査](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/keleut-wasm/src/check.rs#L128-L150) は `wasmparser` の命令を `Debug` で文字列化し、先頭を切り出して分類している。依存ライブラリの表示変更が判定に入り込む。列挙型を直接照合し、依存更新時に対象の命令一覧も見直せる構造の方が保守しやすい。今回この箇所で実際の誤判定を確認したわけではない。

[§15.5](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/LangSpec.md#L2165-L2189) のメモリ上限時の終了3、後始末、出力の保証は、[KIR で列挙されたホスト環境の異常終了](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/IRSpec.md#L49-L75) と合わせて読む必要がある。処理系が制御を取り戻して巻き戻せる上限と、実行環境そのものが終了する場合を言語仕様の同じ節で区別すれば、`finally_` が守る範囲が明確になる。

## 5　検証範囲と読み方

対象は親 `81280eb620cd0a3c72dd1b0a137811f00b356027`、サブモジュール `f9658cfdcf258df73551b3bcefa2a30b6063245c`。GitHub からツリーと該当ソース、テストを取得した。リポジトリには変更を加えていない。

[GitHub Actions 実行 51211328051](https://github.com/mishinaha/keleut/actions/runs/51211328051) は `ja/ci/main` の `cd028aef48c7c57dddcd97e9bbbdf12e9014452a` に対するもので、33ジョブすべて成功だった。ツリーを比較して、対象版と `rustkeleut/`、`diktor`、`.github/` が同一であることを確認した。先端の変更は [CI 結果の記録](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/doc/log/261223-1-record.md#L919-L928) である。

今回の実行には、その CI の `kbin` 成果物を使った。取得した ZIP の SHA-256 は GitHub が示す `43f0d32bac1d738a5dbb2766cb815c4c378852063ae9ecb23dc7ae718c942fe0` と一致した。この環境ではソースからのフルビルドを行っていない。LLVM 22 共有ライブラリがなかったため、Rust の非 JIT 経路に限り、未使用の LLVM 関数を呼べば直ちに停止する代替ライブラリを実行時に使った。配布された実行ファイル自体は変更していない。JIT はローカル未実行。Node は24.24.0で、必要な26.9.0に届かず、WasmGC は生成と `rt.wasm` の単体検証までである。JIT と WasmGC の全体動作については、実装の読解と既存 CI の成績を今回の実測と区別した。

### 今回の実行記録

- Diktor の `test/*.t` 全101本、5,894コマンドを [6経路](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/conformance/README.md#L87-L97) で比較。`dk,dk-ir,kf,ki,x-ir,kr-ki` の期待出力との比較35,364件、未登録差分0件、既知差分124件、失敗0件。比較には試験の準備コマンドも入る。35,364本の独立したプログラムを実行したという意味ではない。
- [KIR 往復](https://github.com/mishinaha/keleut/blob/81280eb620cd0a3c72dd1b0a137811f00b356027/rustkeleut/crates/kconform/src/roundtrip.rs#L1-L27) は抽出した2,096本のうち949本が対象となり、全件成功。対象外1,147本の内訳は終了1が1,086本、2が57本、4と64が各2本。バイナリとテキストの固定標本19件も検査成功。
- `LangSpec.md` の `keleut` コードブロック42個を個別に型検査。両者の終了コード、標準出力、標準エラーが一致し、37件が通過。残り5件はメタ変数を含む断片、前提が必要な例、意図したエラーの例で、仕様書の不具合とは数えなかった。`stubs.kel` を前置した設計原典の型検査も双方で通り、表示68行が一致した。
- 別添の固定例48本で428回の呼び出しを記録。型検査を通った35本の KIR はバイト単位で一致した。評価は正常32、型エラー12、構文エラー1、実行時エラー3。拒否や失敗を観察する例も含む。出力が分かれた `sin` は前述の仕様上の例外である。
- 別添の生成試験では、レコード720組、REPL への失敗入力90通り、`Float64` の56,145ビットパターンを調べた。さらに入力を絞った281本の同一 KIR について、論理的な深さの上限を1から8まで、正常終了するまで変えて比較した。Diktor の KIR 評価と Rust インタプリタの GC 負荷試験で、1,086組の終了コード、標準出力、標準エラーが一致した。これらは目的の異なる試験であり、コーパスには重複がある。

## 結論

Keleut は、型に現れるエフェクト、局所的な状態、継続の破棄を一つのプログラムで無理なく組み合わせられる。実装上の最も大きな成果は、その複雑な組み合わせを、異なる処理系の間で検証可能にしたところにある。

この開発方式で重視したいのは、処理系が出した答えをもう一度使う試験である。表示された型で元の呼び出しができるか。反例を節にしたとき同じ関数の型が保たれるか。既知差分に別の誤りを一つ足したとき試験は落ちるか。今回、三つの問いすべてに否定形の例があった。コーディングエージェントが診断を読み、そのまま次の変更を書く環境では、この三つが開発の正確さを左右する。
