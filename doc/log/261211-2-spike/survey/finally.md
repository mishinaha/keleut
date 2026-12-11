# 調査報告: finally(261211-1 の 2.3 節「後始末の補助関数を標準環境に置く」)

- 対象の版: 親 419e5d5、diktor ee4ce70(`git rev-parse` で確かめた)。
- 使ったバイナリ: `diktor/_build/install/default/bin/diktor`、`rustkeleut/target/release/keleut`(`backends: interp jit wasm`)。
- 作業ファイル: `doc/log/261211-2-spike/probe/finally/`(以下 `probe/`)。
- 【実測】は自分で走らせて確かめたこと、【推論】はコードや文書を読んだだけのことである。
- リポジトリの中のファイルは変えていない(`git status --short` は空)。

## 0 要約

1. 261211-1 の 2.3 節の関数は、両実装で同じ結果になる。`examples/finally.kel` は Diktor、`keleut run` の既定(JIT)、`--backend interp`、`--backend wasm` の 4 通りで同じ出力、終了コード 3 だった【実測】。2.3 節が挙げた主張(正常終了、内側の節が値を返す、本体の実行時エラー、外側の再開しない操作による破棄で、後始末が 1 回ずつ。`return` の経路のエラーは外へ伝わり、`cancel` の経路のエラーは抑制される)は、すべて再現した【実測】。
2. **2.3 節の定義をそのままプレリュードに置くと、WasmGC バックエンドのすべてのプログラムが `Worker` の経路に移る**【実測】。`return` 節が値(`cleanup`)を呼ぶので、`finally_` を使わない `echoln("hi")` だけのプログラムでも `r = 1`、`B_prog = 2752`、`path=worker stackSizeMb=2891` になる(現在は `r = 0`、1536、`path=direct`)。`ulimit -v 8388608` で現在は動く hello が、終了コード 70 になる【実測】。`keleut-wasm` の `clause_path`(`crates/keleut-wasm/src/lib.rs:254`)が、到達できるかどうかを見ずにプログラム全体の節を数えるからである【推論】。
3. 後始末を `return` 節ではなくハンドラ式の後ろに書く形(本書 2.1 節の形 B)にすると、`r = 0`、`path=direct` のままになる【実測】。形 B は、本報告の意味の表(8 節の s1〜s8、e1〜e3、d1、d2)のすべてで、2.3 節の形と同じ出力と終了コードだった【実測】。計画は形 B を採るのがよい。
4. プレリュードに足す宣言は、KIR に対して追加だけの変化になる。既存のシンボル、`$N` の接尾辞、表の添字は動かない。末尾に足しても途中に足しても、変わるのは `fn`、`global`、`init` の中の並びの位置だけである【実測】。Diktor と keleut-front が書く KIR は、テキストもバイナリも一致した【実測】。hello の `.kir` は 4951 バイトから 5205 バイトになる(2.3 節の形)。
5. 既存の試験で期待出力が変わるものは、形 B を末尾に足す限り、見つからなかった【推論。全試験は走らせていない】。KIR のバイト位置を使う試験は `--no-prelude` を付けているか、ヘッダの 16 バイト以内だけを書き換えている。フィクスチャは凍結されたファイルで、作り直さない。
6. 名前の取り合いは 3 つある【実測】。(a) 補助のエフェクトの名前(`Dummy`)を利用者が宣言すると `標準環境の effect Dummy は再宣言できません` になる。(b) 利用者が同じ操作名 1 個だけのエフェクトを宣言して修飾しない `case dummy()` を書くと `handle の対象エフェクトが曖昧です(Dummy, X)` になり、行の注釈のない `perform dummy()` は `操作 dummy は複数のエフェクト(Dummy, X)に属します` になる。(c) 補助のエフェクトの名前は、`finally_` を包んだ関数の表示される型(`(() => A @ {Dummy extends R1}) => A`)に現れる。値の名前 `finally_` は、利用者が隠せる。コーパス、`diktor/test`、`rustkeleut/conformance`、`doc/sample.kel`、`doc/LangSpec.md`、`rustkeleut/bench`、`rustkeleut/crates` に、`Dummy`、`dummy`、`finally_`、`Finally` を使うものはない【実測】。
7. 補助のエフェクトを利用者から見えなくする方法はない【実測】。操作名は英小文字で始めなければならず(`__finally` は `操作名 __finally は英小文字で始めてください` で拒否)、エフェクト名は `upper_ident` なので `__` で始められず、モジュールの中にエフェクト宣言は書けない(LangSpec §15.3)。名前を、取り合いの起きにくい綴りにするしかない。
8. 引数の順を `(cleanup, body)` にすると、`with _ = finally_(fn() => echoln("close"))` と末尾ブロック `finally_(fn() => …) { … }` で書ける【実測】。2.3 節の順 `(body, cleanup)` では `with` が使えない(`with` は最後の引数に継続を足す。LangSpec §6.5(708 行)、sample.kel:614-618)。順序は計画が決めるべき点である。
9. 文書で直すのは、LangSpec の §13.6(1 文)、§13.7(表に 1 行)、§16.1(語の確認だけ)、§16.3 の後ろの新しい節、プレリュードの文芸的な説明(冒頭の一覧と新しい §15.10)、keleut-front の写しである。IRSpec は変えない(プレリュードの内容を列挙していない。KIR 1.0 のまま)。AGENTS.md はプレリュードの内容を列挙していないので、必須の変更はない。`doc/sample.kel` は行数を変えると Diktor の注釈の `sample.kel:NNN`(lib に 209 か所、試験に 49 か所)がずれるので、変えないか、行数を保って 1 行を置き換える。

## 1 現在の実装

### 1.1 プレリュード

- `diktor/lib/prelude.kel`(527 行)。コードは 124〜127 行(`Unit`、`Option`、`List`)、190〜191 行(`Console`、`Print`)、251〜300 行(`extern "prim"` 48 本)、325〜327 行(`echo`、`echoln`、`println`)、388〜392 行(`with_stdout`)、452〜527 行(`Show` と `Eq` のインスタンス)。節は §15.1〜§15.9。
- `rustkeleut/crates/keleut-front/src/types/prelude.kel` は同じバイト列の写しである(`cmp` で一致【実測】)。`check.rs:19` が `include_str!` で埋め込み、`check.rs:596-607` の試験 `プレリュードは_diktor_のものと同じ` が一致を調べる。
- Diktor は `lib/dune:13-23` の rule で `{prelude|` … `|prelude}` の引用文字列に埋め込む。本文にこの閉じる並びを書けない(prelude.kel:66)。
- `check.rs:561-590` の試験は、プレリュードの `extern "prim" let ` で始まる行を `PRIM_KNOWN_SIGNATURES` と 1 対 1 に照合する。足す宣言は `extern` ではないので、この試験は影響を受けない【推論】。

### 1.2 標準環境の名前の規則

- プレリュードで宣言した型とエフェクトは「プレリュード所有」と記録され(prelude.kel:71-93)、利用者が同じ種別で宣言すると `標準環境の effect X は再宣言できません` になる(`diktor/lib/decls.ml:839`、`keleut-front/src/types/decls.rs:654`)。LangSpec §16.1(1914 行)が規範である。
- 値(`echoln`、`with_stdout` など)は、利用者が同じ名前で束縛し直せる。`let echoln(x: Int32): Int32 = x + 1` は受理され、後ろの参照は新しい束縛を指す【実測 c2b】。足した `finally_` も、`let finally_ = 1` や `let finally_[A](x: A): A = x` で隠せる【実測 c2、c2c】。

### 1.3 ハンドラの対象の決め方

- 修飾しない節の対象は、全節の操作名を宣言し、かつ全操作がその `handle` に書かれているエフェクトである。候補が 2 つ以上なら `handle の対象エフェクトが曖昧です(…)` になる(`diktor/lib/elab.ml:3176-3209`、`keleut-front/src/types/elab.rs:2670-2707`)。
- `Console` が候補から外れるのは、`Prims.runtime_effects`(`diktor/lib/prims.ml:256`、`[ "Console" ]`)に名前があり、かつプレリュード所有だからである(`elab.ml:3159`、3183 行の `all_effects`)。この仕組みは「利用者が処理できないエフェクト」のためのもので、補助のエフェクトをここに入れると `finally_` 自身の `handle` も拒否される(`elab.ml:3172`、修飾した節でも `runtime_provided` なら型エラー)。使うには「候補から外すが、修飾すれば処理できる」という 3 つ目の区分を両実装に足すことになり、規則が増える【推論】。
- 既存の `Print` にも同じ取り合いがある。利用者の `effect Log = { print: (String) => Unit }` と修飾しない `case print(s)` は、今も `handle の対象エフェクトが曖昧です(Print, Log)。Print.print のように修飾してください` になる【実測 c5】。補助のエフェクトの取り合いは、新しい種類の問題ではない。

### 1.4 操作節を持たないハンドラ

- `return` 節と `cancel` 節だけのハンドラは `handle には少なくとも1つの操作節が必要です` で拒否される(`elab.ml:3081`、`keleut-front elab.rs:2617`)【実測 n1。両実装で同じ診断、位置 2:3、終了コード 1】。
- これが V130(「操作を起こさないダミーのエフェクトを行に足す回避策しかない」、`doc/log/261017-1-plan.md:761`)と P83(同 777 行)、D343(同 128 行)である。261211-1 の 6 節(527 行)は、P83 と V130 を保留のままにするとした。

### 1.5 操作名の字句の制限

- エフェクト宣言の操作名は英小文字で始めなければならない(`elab.ml:4852-4856`、`keleut-front decl.rs:208`)。`effect Finally = { __finally: () => Unit }` をプレリュードに書くと、`操作名 __finally は英小文字で始めてください(handle の節が操作名として読めません)` になる【実測 p-hid.kel】。
- `effect __Hidden = …` は構文エラーになる【実測 h1】(`upper_ident ::= "A"…"Z" idchar*`、LangSpec 2184 行)。

### 1.6 WasmGC のスタックの見積もり

- `clause_path`(`crates/keleut-wasm/src/lib.rs:254`)は、プログラムのすべての関数を調べ、深い再帰に入ることがある `return` 節を `r` に数える。「値を呼ぶ関数」は深い再帰に入ることがあるものに数える(`reaches_recursion`、同 125 行。AGENTS.md の `--backend wasm` の説明と同じ)。使われない関数を除く処理は見当たらない【推論】。
- 2.3 節の定義の `case return(x) => { cleanup(); x }` は値 `cleanup` を呼ぶので、この節が `r` に数えられる【実測。0 節の 2】。

## 2 変更の設計案

### 2.1 定義の形

形 A(2.3 節のまま):

```keleut
effect Dummy = { dummy: () => Unit }
let finally_[A, E](body: () => A @ {Dummy extends E}, cleanup: () => Unit @ E): A @ E =
  body() handle {
    case dummy() => resume()
    case return(x) => { cleanup(); x }
    case cancel => cleanup()
  }
```

形 B(推奨。名前と引数の順は 6 節で決める):

```keleut
let finally_[A, E](body: () => A @ {Dummy extends E}, cleanup: () => Unit @ E): A @ E = {
  let r = body() handle {
    case dummy() => resume()
    case cancel => cleanup()
  }
  cleanup()
  r
}
```

- 形 B は、正常終了の後始末をハンドラ式の後ろで行う。`return` 節は省略する(恒等)。
- 形 A と形 B は、8 節の s1〜s7、e1〜e3 のすべてで、Diktor と `keleut run --backend interp` の出力と終了コードが同じだった【実測】。s8 は `keleut run --backend interp` と `diktor --emit-ir` + `--run-ir --max-depth 1000` で、d1 は keleut の interp だけで、d2 は Diktor と interp で比べ、どれも形 A と形 B で同じだった【実測】。s4、s6、s7、例(ex2)は、`--tier jit-only` と `--backend wasm` でも interp と同じだった【実測】。
- 論理的な深さの使い方も同じだった。`finally_` を 100 段入れ子にした d1.kel は、形 A も形 B も `--max-depth 300` で超過、350 で通った【実測】。
- 形 B は、深い入れ子でも WasmGC の直接の経路で動いた。`finally_` を 340,000 段入れ子にした d3.kel(論理的な深さは既定の L = 1,048,576 の近く)は、形 B で `path=direct` のまま `340000` を出力し、最も深い所でゼロ除算を起こす d4.kel は終了コード 3 で、どちらも interp と同じだった【実測】。`r = 0` の見積もりで足りている。
- WasmGC の統計(hello.kel)【実測】:

| プレリュード | `k` | `r` | `B_prog` | 経路 |
| --- | --- | --- | --- | --- |
| 現在 | 0 | 0 | 1536 | `path=direct` |
| 形 A を末尾に足す | 0 | 1 | 2752 | `path=worker stackSizeMb=2891` |
| 形 B を末尾に足す | 0 | 0 | 1536 | `path=direct` |

- 形 B で `finally_` を実際に呼ぶプログラム(w1.kel)も `k = 0`、`r = 0`、`path=direct` だった【実測】。`cancel` 節はハンドラ式を含まないので `k` に数えない。
- 形 A での hello の実行時間は 0.051〜0.062 秒、現在と形 B は 0.043〜0.047 秒だった(3 回ずつ)【実測】。`ulimit -v 8388608` では、形 A の hello は `ERR_WORKER_OUT_OF_MEMORY` で終了コード 70、現在のプレリュードでは `hi` を出力して 0 だった【実測】。

### 2.2 置き場所

- **プレリュードの末尾**(`Eq[Option[_]]` の後ろ)に、新しい節 `## 15.10` として、エフェクトと関数をまとめて置くのがよい。
- 理由 1: 既存の節番号 §15.1〜§15.9 が動かない。`diktor/lib/value.ml:387`、`decls.ml:969`、`decls.ml:974` と prelude.kel の中の参照(46、59、74、95、141、214、290、449 行)が §15.x を指している。途中に節を足すと、これらを直すことになる。
- 理由 2: KIR の変化が末尾への追加になる(本書 2.4 節)。
- エフェクトだけを `Print` の隣(191 行の後)に置く案は、§15.4 の表と「2 つのエフェクト」という節の題も直すことになるので採らない。

### 2.3 診断

- 新しい診断は要らない。足すのは Keleut の宣言だけで、型検査器、評価器、KIR、ランタイムのコードは変えない【推論】。
- 利用者に見える診断の変化は、名前の取り合いによる既存の 3 つの診断だけである(0 節の 6)。両実装で文言、位置、終了コードが同じだった【実測 c1、c3、c3i】。
  - `! c1.kel:1:1: 型エラー: 標準環境の effect Dummy は再宣言できません`
  - `! c3.kel:3:9: 型エラー: handle の対象エフェクトが曖昧です(Dummy, X)。Dummy.dummy のように修飾してください`
  - `! c3i.kel:2:13: 型エラー: 操作 dummy は複数のエフェクト(Dummy, X)に属します。Dummy.dummy のように修飾してください`
- 取り合いが起きない形【実測】: 節を `case X.dummy()` と修飾する(c3q)。行の注釈 `@ X` のある関数の中の `perform dummy()` は修飾しなくてよい(c3p)。操作が 2 個以上あるエフェクトで全操作を書いたハンドラは、修飾しなくても曖昧にならない(c4)。

### 2.4 KIR への影響(両実装で同じにする方法)

- 対照: 無変更の写しを `--prelude` で渡すと、既定のプレリュードとの差は 3 行目の `(unit "prelude" (paths "<prelude>"))` が `(paths "p-base.kel")` になることだけだった(Diktor、keleut とも)。既定どうしでは Diktor と keleut の `.kirt` は一致した【実測】。`--prelude` で渡した写しは、プレリュード所有として扱われる(c1 の診断が `標準環境の` で始まる)【実測】。
- 末尾に足した場合(p-end.kel)の `.kirt` の差【実測】:
  - 18 行目に `(effect "prelude/Dummy" (op dummy 0 resume user))` が増える。
  - `(global "prelude/finally_" fn "prelude/finally_")` が増える。
  - `fn` が 5 個増える(`prelude/finally_`、`…$h0.body`、`…$h0.op.dummy`、`…$h0.return`、`…$h0.cancel`)。
  - `(init "prelude" …)` の末尾に `(def_fns "prelude/finally_")` が増える。
  - ほかの行は変わらない。522 行が 566 行になる。
- 途中に足した場合(p-mid.kel、`with_stdout` の後)は、増える内容は同じで、`fn` と `init` の中の位置がソースの順に従って前へ移る。エフェクトだけを `Print` の後に置いた場合(p-split.kel)は、末尾に足した場合と `paths` の行以外は同じだった【実測】。
- 3 つの変種とも、Diktor の `--emit-ir-text`、`--emit-ir` と、keleut の `emit-kir --text`、`emit-kir` の出力はバイト単位で一致した【実測】。
- 両実装を同じにする方法は現在のままでよい。`diktor/lib/prelude.kel` を直し、同じバイト列を `keleut-front/src/types/prelude.kel` に写す。写しを忘れると `check.rs:596` の試験が落ちる。

## 3 変わる既存の試験と期待出力

形 B をプレリュードの末尾に足し、名前を既存の試験と重ならないものにした場合、**期待出力が変わる既存の試験は見つからなかった**【推論。cargo、dune、kconform は走らせていない】。確かめた範囲は次のとおりである。

| 依存の種類 | 所在 | 結果 |
| --- | --- | --- |
| KIR のバイト位置を書き換える試験 | `diktor/test/ir_run.t:195`、`:221-223`(`patch_kir`)、`:408` | `--no-prelude` で書き出した `.kir` を使う。`:200-202` に「位置はプレリュードの内容によらない」とある。影響なし【推論】 |
| 同上、既定のプレリュードの `.kir` | `ir_run.t:169-175`(seek 1、4、8)、`ir_version.t:5-39`(seek 4、6 と先頭 16 バイト) | ヘッダの中だけを書き換える。影響なし【推論】 |
| KIR のテキストを期待に持つ試験 | `diktor/test/ir_emit.t:33-76` ほか | `--no-prelude` を使う。既定のプレリュードで書き出すブロック(`:859`、`:888`、`:907`、`:932`、`:952`)は、コマンドの行を見る限り `grep` や `awk` で `main/` や `builtin/` の特定の行だけを取り出している(859-862 行だけ本文を読んだ。ほかはコマンドの行だけを見た)。`:912-913` は 2 回の出力を比べるだけ。影響なしと見るが、実施で確かめる【推論】 |
| 凍結したフィクスチャ | `rustkeleut/conformance/kir-fixtures/1.0/`(`sample.kir` など)、`rustkeleut/crates/kir/tests/fixtures/` | ファイルどうしを比べ、読んで走らせるだけで、現在の書き出しとは比べない(`fixtures.t:1-40`、`crates/kir/tests/verify.rs:238-256`)。古いプレリュードの KIR のまま正しい。作り直さない【推論】 |
| プレリュードの行番号の出る診断 | `diktor/test`、`rustkeleut/conformance`(コーパスを除く)、`rustkeleut/crates` | `prelude.kel:NNN`、`<prelude>:NNN` を期待に持つものは 0 件【実測(grep)】 |
| プレリュードの名前を列挙する出力 | `--type-check`、`--dump-tokens`、`--dump-ast`、`--dump-ir-tables` | 利用者のファイルと組み込み表だけを出力する。`sample/stubs.kel` と `sample/sample.kel` の `--type-check` の出力は、足したプレリュード(p-sw.kel)でも 68 行すべて同じで、keleut とも一致した【実測】 |
| WasmGC の統計を調べる試験 | `crates/keleut-cli/tests/wasm_cmd.rs:930`、`:975`(`path=direct`)、`:1020`、`:1091`(`k = 1、B_prog = 2896 バイト、r = 0`)、`:1104` | 形 B なら影響なし。**形 A では `r` が 1 増え、これらの期待が変わるか落ちる**【推論。0 節の 2 の実測から】 |
| REPL の統計 | `crates/keleut-cli/tests/repl_cmd.rs:424-470` | 行数と、入力ごとの増分の一致だけを調べる。プレリュードの個数は期待にない。影響なし【推論】 |
| 確保の失敗を数で指定する試験 | `oom_cmd.rs:176-311`(`exec:*`)、`:476`、`:550`、`:571`(`exec:shape`)、`run_cmd.rs:789-812`(`conv:check`、`conv:kir`) | `exec:shape` の SKIP を 0 から探す試験は、プレリュードで回数が変わる前提で書いてある(`oom_cmd.rs:466-470`、`:563-565`)。手で再現した範囲では変わらない: REPL の `exec:shape:hard:0` と `:1`(`1 + 1`、`:reset`、`2 + 2`)、`exec:shape:soft:N` で 1 つ目の入力が受理される最初の N(= 1)、hello の `exec:shape:hard:0..3`、`conv:check:soft:0`、`conv:check:hard:0`、`conv:kir:soft:0` は、既定、`p-sw.kel`、`p-end.kel` で出力と終了コードが同じだった【実測 oom.sh】。`exec:collect:soft:6`、`exec:rec_fields:soft:3`、`jit:jit:soft:200` などの試験は手で再現していない。足す関数は呼ばれなければ実行時の確保をしないので変わらないと見る【推論】 |
| 関数の番号 | `crates/*/tests`、`conformance/`(コーパスを除く) | `kfN` の形の番号を期待に持つ試験は grep で 0 件。`run_cmd.rs:402-404` の `dump bytecode` は固定の `div0.kir` を読む。影響なし【推論】 |
| JIT の統計 | `oom_cmd.rs:333`(`コンパイルした関数 0、`)、`codegen.rs:60`(`n > 100`)、`small_stack.rs:52,57` | hello の「コンパイルした関数」は足す前も後も 5 だった【実測】。影響なし【推論】 |
| プレリュードの写しの一致 | `keleut-front/src/types/check.rs:596-607` | 写しを更新すれば通る |
| `extern` と既知名の表 | `check.rs:561-590`、`keleut-lir/src/numeric.rs:368` | `extern` を足さないので影響なし【推論】 |
| 名前の取り合い | コーパス 1147 本、`diktor/test`、`rustkeleut/conformance`、`doc/sample.kel`、`doc/LangSpec.md`、`rustkeleut/bench`、`rustkeleut/crates`(Rust の試験の中の Keleut)、`diktor/lib` | `Dummy`、`dummy`、`finally_`、`Finally`、`ensure`、`bracket`、`with_cleanup`、`Cleanup`、`cleanup` を単語として含むファイルは 0 件(`finally` は `diktor/test/via_ir_run.py` の Python の予約語だけ、`dummy` は `diktor/lib/driver.ml:801` の注釈の中の語だけ)【実測(GNU grep -rlw)】 |

足すことになる試験(新設):

- `diktor/test/finally.t`(仮称)。本書 8 節の s1〜s8 と c1、c3 の形を載せる。新設すると `kconform extract-corpus` でコーパスが増えるので、`conformance/corpus/` を作り直す(`extract-corpus --check` が落ちる)。
- WasmGC の経路の回帰試験。既定のプレリュードで hello が `r = 0`、`path=direct` のままであることを `wasm_cmd.rs` に 1 件足すと、形 A への後戻りを検出できる。
- `doc/log/261211-1-spike/examples/finally.kel` は、自分で `effect Dummy` と `finally_` を宣言している。標準環境が同じエフェクト名を持つと、この例は `再宣言できません` で落ちる【実測 c1 と同じ形】。記録の材料なので、直すか、注記するかを計画で決める。

## 4 仕様と文書の直す箇所

### 4.1 `doc/LangSpec.md`

- **§13.6、1540 行**「正常に終了したときの後始末は `return` 節に書く。」の後ろに 1 文を足す。
  案:「どの抜け方でも同じ後始末を 1 回だけ行うには、標準環境の `finally_`(§16.5)を使う。」
- **§13.7、1560-1565 行の表**に 1 行を足す。
  案:「| `Finally` | `finally_mark: () => Unit`。`finally_` が内部で使う | 可(利用者が処理する必要はない) |」
  1568 行「`Print` やユーザが定義したエフェクトは、ハンドラで処理しなければならない。」は、このエフェクトにも当てはまる(トップレベルの行に残せない)ので、文面は変えなくてよい。
- **§16.1、1912 行**「標準のエフェクトを提供する」と 1914 行「標準環境の型とエフェクトの名前は…宣言に使えない」は、文面を変えなくてよい。足したエフェクト名が宣言に使えなくなることは、この文から従う。
- **§16.3 の後ろに新しい節**を足す(現在の §16.4「プリミティブ」を §16.5 にずらすか、§16.3 の中に置くかは計画が決める。ずらすと、§16.4 を指す参照(LangSpec 1894 行、IRSpec 1816 行と 1933 行、`diktor/lib` と `rustkeleut` の注釈と文書に 17 か所。AGENTS.md にはない)を直すことになるので、**§16.3 の題を「出力と後始末」にせず、末尾に §16.5 として足す**のが安い)。
  案(形 B、2.3 節の引数の順の場合):

  ```text
  finally_ : [A, E] (() => A @ {Finally extends E}, () => Unit @ E) => A @ E
  ```

  「`finally_(body, cleanup)` は `body()` を評価し、その評価がどの形で終わっても `cleanup()` を 1 回実行する。
  `body()` が値を返したときは、`cleanup()` を実行してからその値を返す。このとき `cleanup()` の実行時エラーや、`cleanup()` が起こした操作による破棄は、ふつうの式と同じく外へ伝わる。
  `body()` が実行時エラー、外側のハンドラによる破棄(再開しない操作を含む)で巻き戻されるときは、`cancel` 節(§13.6)として `cleanup()` を実行する。このとき `cleanup()` からの脱出は §13.6 のとおり抑制され、診断に記録される。
  `body` の中のハンドラが自分の節の値で抜けた場合は、`body()` が値を返した場合にあたる。
  `finally_` を入れ子にすると、内側の後始末を先に実行する。
  処理系が `cancel` 節を実行せずに終了する場合(§15.5 が定める場合)は、`cleanup()` も実行しない。
  `Finally` は `finally_` が内部で処理するエフェクトで、呼び出す側の行には残らない。」
- 保証として書けること(実測の裏付け):
  - 正常終了、内側の節が値を返す、本体の実行時エラー、外側の節が `resume` せずに値を返す、外側の再開しない操作、論理的な深さの超過(`--max-depth`)で、後始末は 1 回【実測 ex、s5、s8】。
  - 外側のハンドラが `resume` を 2 回呼んでも、2 回目はアフィンの検査で実行時エラーになり、後始末は 1 回目の正常終了の 1 回だけ【実測 s6】。
  - 入れ子は内側が先【実測 s7】。内側の後始末が `cancel` の経路で失敗しても外側の後始末は走る。内側の後始末が正常終了の経路で失敗すると、外側は `cancel` の経路で走る【実測 s7、s7b】。
  - 後始末が `E` の操作を起こせる(正常終了の経路でも `cancel` の経路でも、再開する操作なら届いて戻る)【実測 s3】。`cancel` の経路で再開しない操作を起こすと `cancel 節で例外が抑制されました: cancel 節から操作の巻き戻しで脱出しようとしました` が記録され、元の抜け方が続く【実測 s4】。
- 注意として書くこと: `cleanup` の型は `() => Unit @ E` なので、最後の式が `Unit` でない関数は型エラーになる(`fn() => { echoln("c"); 5 }` は `{} は Integral のインスタンスではありません`)【実測 e3】。

### 4.2 `doc/sample.kel`

- 578 行「defer 構文は持たない。後始末は、ハンドラの `cancel` 節に書く。」のあたりに触れるなら、**行数を変えずに 1 行を置き換える**。`sample.kel:NNN` の形の参照が `diktor/lib` と `rustkeleut/crates` に 209 か所、試験(コーパスを除く)に 49 か所あり、行がずれるとすべて直すことになる【実測(grep の件数)】。`diktor/test/sample/README.md` の同期手順(写し、blob、md5 の更新)も要る。
- 推奨: sample.kel は変えない。後始末の関数は LangSpec §16 だけに書く。sample.kel に `with_stdout` は現れず(grep で 0 件)、標準環境の関数の宣言として載っているのは 510 行の `let println` だけで、標準環境の関数を列挙する場所ではない【実測(grep)】。

### 4.3 `doc/IRSpec.md`

- 変えない。プレリュードのシンボルの一覧を持たない(`prelude/` の出現は `prelude/Console` と例の `prelude/instance:Show[List]` だけ。237、250、1314、1716 行)【実測(grep)】。KIR は 1.0 のまま(命令もセクションも足さない)。

### 4.4 `AGENTS.md`、README

- AGENTS.md はプレリュードの内容を列挙していない(7 行目「`diktor/lib/prelude.kel` provides the prelude」だけ)。必須の変更はない。
- `diktor/README.md:52`(章の表)も変えなくてよい。

### 4.5 Diktor の注釈(プレリュードの文芸的な説明)

- prelude.kel の冒頭の一覧(11〜15 行)に 1 項目を足す。案:「- 後始末の補助関数 `finally_` と、その補助のエフェクト(§15.10)」。
- 末尾に `// ## 15.10 finally_` の節を足す。書く内容: 操作節を持たないハンドラが書けないので補助のエフェクトを使うこと、後始末を `return` 節ではなくハンドラ式の後ろに書く理由(正常終了の経路をふつうの式にする)、`cancel` 節の経路との違い。注釈の規範(である調、D/M 番号と経緯を書かない、`|prelude}` を書かない)に従う。
- §15.2 の「標準環境の名前に数えるもの」(87〜90 行)と §15.4 の題「2 つのエフェクト」は、エフェクトを §15.10 に置けば変えなくてよい。ただし §15.4 の本文が「2 つのエフェクト」と数えているので、「出力の 2 つのエフェクト」と読めるかを確かめる。
- 写し `rustkeleut/crates/keleut-front/src/types/prelude.kel` を同じバイト列に更新する。

## 5 覆す過去の決定とその所在

覆す決定はない。関係する決定は次のとおりである。

| 番号 | 内容 | 所在 | この変更との関係 |
| --- | --- | --- | --- |
| D343 | 操作節を持たないハンドラと、標準環境の `Fail` エフェクトを足さない | `doc/log/261017-1-plan.md:128` | 覆さない。操作節を持たないハンドラは足さない。ただし標準環境に `Console`、`Print` 以外の、操作を持つエフェクトを初めて足すことになる |
| P83 | 操作節を持たないハンドラを加えるか | 同 777 行、`261017-2-m63.md:281` | 保留のまま(261211-1 の 6 節、527 行) |
| V130 | 汎用の finally と defer の補助関数を書けない。ダミーのエフェクトの回避策しかない | 同 761 行、`261017-2-m63.md:259`、`261017-3-spike/inventory/ledger.md:136` | 回避策を標準環境に置くことで、利用者の側の不便は解消する。V130 を閉じるか、P83 とともに残すかは計画が決める |
| (番号なし) | 自分の節が計算を捨てたときも `cancel` 節を実行する案を退けた | `diktor/doc/log/260829-1-plan.md` の 1125〜1127 行(261211-1 の 525 行が引く) | 覆さない |
| prelude.kel:181-183 | `effect File` と `with_file` はプレリュードに置かない(仕様の用例との二重管理を避ける) | `diktor/lib/prelude.kel` | 抵触しない。`finally_` は仕様の用例ではなく、標準環境の関数として仕様に書く |

## 6 計画が決めるべき未決の点と推奨

1. **定義の形**。推奨: 形 B(後始末をハンドラ式の後ろに書く)。形 A は WasmGC の全プログラムを `Worker` の経路に移す(0 節の 2)。形 A のまま `clause_path` を到達できる関数だけに絞る直し方もあるが、バックエンドの変更と試験が増える。
2. **補助のエフェクトと操作の名前**。`Dummy` / `dummy` は、(a) 利用者が宣言できなくなる名前として一般的すぎ、(b) 表示される型に `{Dummy extends R1}` と出て意味が伝わらない。推奨: エフェクト `Finally`、操作 `finally_mark`(p-sw.kel で両実装が受理し、型の表示は `(() => {}, () => _A @ {Finally extends _R1}) => _A`【実測】)。見えなくする方法はない(0 節の 7)。候補から外す仕組み(本書 1.3 節)は規則が増えるので採らない。
3. **関数の名前**。既存のプレリュードの値の名前は `echo`、`echoln`、`println`、`with_stdout` で、末尾の下線を持つものはない。`finally` は予約語ではない(LangSpec 58-62 行の一覧にない)ので、下線なしでも書ける。sample.kel は `try_` という名前を使っている(572 行)。候補: `finally_`(261211-1 のまま。`try_` と並ぶ)、`finally`、`ensure`、`bracket`、`with_cleanup`、`defer`(引数の順を逆にして `with` で使う場合に合う)。どれも既存の試験、コーパス、仕様と重ならない【実測】。推奨: 所有者が 261211-1 の文面で了承した `finally_` を保つ。引数の順を変えるなら、名前も合わせて所有者に問う。
4. **引数の順**。`(cleanup, body)` にすると `with _ = finally_(fn() => file_close(h))` と書け、sample.kel:618 のいう「defer に相当する処理」になる【実測 w1】。`(body, cleanup)` は `try … finally` の読み順に合うが、`with` と末尾ブロックで本体を渡せない。推奨: `(cleanup, body)`。261211-1 の 2.3 節の型と違うので、所有者への問いにする。
5. **V130 と P83 の扱い**。推奨: V130 は「標準環境の `finally_` で回避する」として閉じ、P83 は保留のまま残す。
6. **LangSpec の節の置き場所**。推奨: §16 の末尾に新しい節として足し、既存の節番号を動かさない(本書 4.1 節)。
7. **sample.kel を変えるか**。推奨: 変えない(本書 4.2 節)。
8. **`doc/log/261211-1-spike/examples/finally.kel` の扱い**。エフェクト名を `Dummy` 以外にすれば、この例はそのまま動く(利用者の `finally_` は標準環境のものを隠す)。推奨の名前 `Finally` なら直さなくてよい。
9. **試験の置き場所**。推奨: `diktor/test/finally.t` を新設し、コーパスを作り直す。WasmGC の経路の回帰試験を `wasm_cmd.rs` に 1 件足す。

## 7 リスクと最初に測るべきこと

1. **WasmGC の `r`**(最大のリスク)。プレリュードに足す定義を決めたら、最初に `KELEUT_WASM_STATS=1 keleut run --backend wasm --prelude 写し hello.kel` で `r = 0`、`path=direct` を確かめる。関数の本体を少し変えるだけで `r` が変わりうる(`return` 節や再開しない操作の節から値を呼ぶ形にすると 1 になる)。
2. **全試験を走らせていない**。3 節の「影響なし」は grep と読解による。実施では、プレリュードを直した直後に `dune runtest` と `cargo test` を 1 回ずつ走らせ、落ちる試験の一覧を先に得る。コーパス 1147 本の全件比較(`kconform`)は、分割して `--jobs 6` で行う。
3. **起動の費用**。プレリュードは起動のたびにパースと型検査をする。足すのは 10 行ほどで、hello の実行時間に差は見えなかった(interp、JIT は測っていない。wasm の形 B は現在と同じ 0.045 秒前後)【実測は wasm だけ】。`bench/corpus.py` の合計で確かめるとよい。
4. **名前の取り合いによる利用者のプログラムの拒否**。リポジトリの中には該当がないが、外の利用者のプログラムは調べられない。エフェクト名と操作名を一般的でない綴りにして抑える。
5. **表示される型への漏れ**。`finally_` を包んだ関数の推論された型に補助のエフェクトが出る。仕様の §13.7 の表に載せておかないと、利用者には出どころが分からない。
6. **`--prelude` で差し替えた古いプレリュード**。試験が `--prelude` に渡す独自のプレリュード(`ir_run.t:323` の pconsole.kel、`resolved_names.t` の pmpre.kel、`std_names.t` の p10.kel など)は `finally_` を持たないが、使っていないので影響しない【推論】。
7. **REPL の `:reset`**。プレリュードを読み直すだけなので影響しないはずだが、`diktor --repl` と `keleut repl` で `finally_` の型の表示が一致することは確かめた【実測 repl.in】。
8. **プレリュードの注釈の検査**。`tools/litcheck.py` は `lib/prelude.kel` を既定の対象に含み(`litcheck.py:32`)、埋め込みの終端 `|prelude}` がないことも調べる(同 186 行)。litcheck は「コードのトークンが HEAD と同じ」ことを調べる道具なので、コードを足すコミットではその検査は差を報告する【推論】。コードを足すコミットと、注釈だけを足すコミットを分けると、後者で litcheck を使える。

## 8 実測した入力の一覧

すべて `probe/` にある。`p-*.kel` はプレリュードの写しで、`--prelude` で渡した。

| ファイル | 内容 | 結果 |
| --- | --- | --- |
| `ex.kel` | `examples/finally.kel` の写し | diktor、keleut 既定、interp、wasm で同じ出力。終了コード 3 |
| `p-base.kel` | 無変更の写し(対照) | 既定との差は `paths` の行だけ |
| `p-end.kel` | 形 A を末尾に足す | hello の `.kir` 5205 バイト(既定 4951)。wasm は `r = 1`、worker |
| `p-mid.kel` | 形 A を `with_stdout` の後に足す | 内容は同じ、`fn` と `init` の位置だけ違う |
| `p-split.kel` | エフェクトを `Print` の後、関数を末尾 | `p-end` と `paths` 以外は同じ |
| `p-end2.kel` | 形 B を末尾に足す | wasm は `r = 0`、direct |
| `p-hid.kel` | 操作名 `__finally` | `操作名 __finally は英小文字で始めてください` |
| `p-sw.kel` | 形 B、`Finally` / `finally_mark`、引数の順 `(cleanup, body)` | 受理。wasm は `r = 0`、direct |
| `hello.kel` | `echoln("hi")` | KIR の差、wasm と JIT の統計、時間、`ulimit -v` |
| `c1.kel` | 利用者の `effect Dummy` | `標準環境の effect Dummy は再宣言できません`(1:1、終了 1) |
| `c2.kel`、`c2c.kel` | 利用者の `let finally_` | 受理。利用者の束縛を指す |
| `c2b.kel` | 既定のプレリュードで `let echoln` を束縛し直す | 受理 |
| `c3.kel` | `effect X = { dummy }` と修飾しない `case dummy()` | 足したプレリュードでは曖昧のエラー(3:9)。既定では 1 を出力 |
| `c3q.kel`、`c3p.kel` | 節を修飾、または `@ X` の注釈 | 受理 |
| `c3i.kel` | 注釈のない `perform dummy()` | `操作 dummy は複数のエフェクト(Dummy, X)に属します`(2:13) |
| `c4.kel` | 操作 2 個のエフェクト | 受理 |
| `c5.kel` | 既定のプレリュードで `effect Log = { print }` | `handle の対象エフェクトが曖昧です(Print, Log)` |
| `h1.kel` | `effect __Hidden` | 構文エラー(1:8、終了 2) |
| `n1.kel` | 操作節のないハンドラ | `handle には少なくとも1つの操作節が必要です`(2:3) |
| `t1.kel`、`t2.kel`、`tc.kel`、`repl.in` | 型エラーと型の表示 | `(() => _A @ {Dummy extends _R1}, () => {}) => _A`、包んだ関数は `(() => A @ {Dummy extends R1}) => A`。両実装で同じ |
| `s1.kel` | 正常終了の経路で後始末が実行時エラー | エラーが外へ伝わる。後始末は 1 回。終了 3 |
| `s2.kel` | 本体が panic、後始末も実行時エラー | `cancel 節で例外が抑制されました: ゼロ除算です` の後に `実行時エラー: panic: boom` |
| `s3.kel` | 後始末が `E` の操作を起こす | 両方の経路で届き、戻る |
| `s4.kel` | 後始末が再開しない操作を起こす | 正常終了の経路では外のハンドラへ抜ける。`cancel` の経路では抑制の記録 |
| `s5.kel` | 外側の節が `resume` しない、`resume` する、再開しない操作 | どれも後始末は 1 回 |
| `s6.kel` | 外側が `resume` を 2 回 | 後始末 1 回の後、`resume は高々1回しか呼べません(アフィン)`。終了 3 |
| `s7.kel`、`s7b.kel` | 入れ子、内側の後始末の失敗 | 内側、外側の順。失敗しても外側は走る |
| `s8.kel` | `--max-depth 1000` の超過 | 後始末 1 回の後、深さの限度のエラー(interp と `diktor --run-ir`) |
| `e1.kel`、`e2.kel` | 閉じた行の名前付き関数、フィールド、呼び出しの結果を本体に渡す | すべて受理 |
| `e3.kel` | 後始末が `Unit` を返さない | 型エラー(3:37) |
| `d1.kel`、`d2.kel` | 入れ子 100 段の深さ、30 万回のループ | 形 A と形 B で同じ(300 で超過、350 で通る。ループは `--max-depth 100` で通る) |
| `d3.kel`、`d4.kel` | 入れ子 340,000 段(正常終了と、底でのゼロ除算)を wasm と interp で | 形 B は `path=direct`、形 A は `path=worker stackSizeMb=2891`。出力と終了コードは interp と同じ |
| `r1.in`、`r2.in`、`oom.sh` | `KELEUT_TEST_ALLOC_FAIL` の `exec:shape`、`conv:check`、`conv:kir` を既定、`p-sw.kel`、`p-end.kel` で | 3 つのプレリュードで同じ |
| `w1.kel` | `with _ = finally_(cleanup)` と末尾ブロック | 受理。期待どおりの順で出力。両実装で同じ |
| `sample/stubs.kel` + `sample/sample.kel` | `--type-check` を既定と `p-sw.kel` で | 68 行すべて同じ。keleut とも一致 |

`m.sh` は、1 つの入力を形 A と形 B のプレリュードで Diktor と `keleut run --backend interp` に渡し、出力と終了コードを比べる台本である。

### 261211-1 の記述について分かったこと

- 2.3 節の実測の主張は、すべて再現した。誤りはない。
- 2.3 節が書いていないこと: (1) その定義のままプレリュードに置くと WasmGC の全プログラムのスタックの見積もりが変わること、(2) `Dummy` が利用者の宣言できない名前になり、操作名 `dummy` が修飾しない節で曖昧になりうること、(3) `Dummy` が表示される型に現れること(2.3 節の「呼び出す側の行には現れない」は、`finally_` を呼んだ式の行については正しいが、`finally_` を包む関数の引数の型には現れる)、(4) 引数の順のために `with` で使えないこと。
- 依頼の文面の `doc/log/261211-simplify.md` は、実際には `doc/log/261211-1-simplify.md` である。
