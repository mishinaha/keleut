# builtin-sig: 組み込みが前提とするシグネチャと宣言の食い違い(レビュー 1.2)

調査日 2026-12-10。コードは変更していない。実測はビルド済みの `rustkeleut/target/release/keleut` と `diktor/_build/install/default/bin/diktor` で行った。
入力と台本は `doc/log/261210-2-spike/probe/builtin-sig/` にある(`run.sh`、`t.sh`、`rp.sh` と `p*.kel`、`q*.kel`、`n*.kel`、`r*.kel`、`s*.kel`)。
行番号は親 4273385、diktor 2d49d84 のものである。

## 0. 結論の要約

レビュー 1.2 が指摘した穴は `Console.write` の 1 件だが、同じ種類の穴が 4 つある。直す計画は 4 つをまとめて扱う必要がある。

| 番号 | 穴 | 入口 | 最悪の結果(実測) |
| --- | --- | --- | --- |
| H1 | `Console.write` の型を検査しない | `--prelude` | interp と JIT が 139、wasm が 70 |
| H2 | `extern "prim"` の既知名 48 個の型を検査しない | `--prelude` と **`--no-prelude` のユーザのファイル** | interp と JIT が 139、wasm が 70、黙って 0 で終わる場合もある |
| H3 | 予約型名(`Int32` など 5 個)をプレリュードが再宣言できる | `--prelude` | 黙って 0 で終わる(Diktor は 3)、wasm が 70。H1 と H2 の名前による照合も、既存の `extern "C"` の照合も、これですり抜ける |
| H4 | 対話的な実行の `Print.print` の型を検査しない | `--repl --prelude` | `keleut repl` が 139 |

- H2 は `--no-prelude` を付ければユーザのファイルだけで 139 に達する。「プレリュードの読み込み時に検査する」だけでは塞がらない。検査は extern 宣言の推論の位置(既存の C の既知名の照合の隣)に置く必要がある。
- H3 を塞がないと、H1 と H2 の検査を型構成子の名前の一致で書いても無効になる(§2.5 の r15)。
- `.kir` を直接与える経路にも同じ穴がある(139 を実測)。KIR は型を持たないので検証器では塞げない。
- `Unit`、`Option`、`List`、`with_stdout`、`echo` などは、どちらの処理系も名前で引いていない。差し替えても食い違いは起きない(§1.6)。

## 1. (a) 現状の仕組み: 処理系が名前で特別に扱うものの一覧

### 1.1 組み込み表が登録するもの(プレリュードでは宣言できない)

Diktor は `Decls.register_builtins`(diktor/lib/decls.ml:1173-1232)で登録する。RustKeleut の対応は keleut-front の decls.rs:976-1122 と、KIR の表 rustkeleut/crates/kir/src/builtins.rs である。

| 種類 | 名前 | 登録 | 再宣言したとき |
| --- | --- | --- | --- |
| 基本型 | `Boolean` `Int32` `Int64` `Float64` `String` | decls.ml:1180-1184(`con_kinds` と `reserved_type_names`)。builtins.rs:8 `TYPES` | ユーザは「組み込み型 … は … で再宣言できません」(decls.ml:575、:653、:738)。**プレリュードの処理中は免除**(H3) |
| 型 | `Never` | decls.ml:1227(`add_data`、コンストラクタ 0 個) | プレリュードでも「標準環境の newtype Never は再宣言できません」(実測 r8、終了コード 1) |
| 型 | `Ref` `Array` `MutableArray` | decls.ml:1054(`register_ref_array`)。syntax.ml:756-758 | プレリュードでも「標準環境の newtype Ref は再宣言できません」(実測 r7) |
| エフェクト | `Heap` `Blocking` | syntax.ml:751、:760。`register_ref_array` | プレリュードでも「標準環境の effect … は再宣言できません」(実測 r5、r6、終了コード 1) |
| クラス | `Add` `Sub` `Mul` `Div` `Rem` `Neg` `Eq` `Ord` `Show`、予約述語 `Integral` `Fractional` | decls.ml:1205-1224。builtins.rs:23 `CLASSES` | プレリュードでも「標準環境の type class Add は再宣言できません」(実測 r9、終了コード 1) |
| インスタンス | 44 個の (クラス, 型, メソッド) | decls.ml:1205-1218、実装は builtin.ml:361-430。builtins.rs:38 `METHODS` | プレリュードでも「標準環境のインスタンス Show[Int32] は再宣言できません」(実測 r10) |
| 値 | `Ref.new` など 11 個と `pinned` | builtins.rs:86 `VALUES`、decls.ml の `register_ref_array` と `register_pinned`(:1231-1232) | プレリュードのトップレベルで `let pinned` を書くと隠すだけで、食い違いは出ない(実測 r11、すべて 0) |

これらは型も実装も処理系が持つので、宣言と実装が食い違う入口がない。ただし基本型 5 個だけは H3 の免除がある。

### 1.2 プレリュードが宣言し、処理系が名前で引き当てるもの

| 名前 | Diktor の判定 | RustKeleut の判定 | 見るもの |
| --- | --- | --- | --- |
| `Console`(エフェクト名) | `Prims.runtime_effects = ["Console"]`(prims.ml:249)と `Decls.prelude_owned "effect"` の両方(elab.ml:3159 のハンドル禁止、elab.ml:4484-4500 のトップレベルの行) | elab.rs:76 `RUNTIME_EFFECTS`、elab.rs:2618、elab_bind.rs:839 | 名前とプレリュード所有だけ |
| `Console.write`(木の評価器) | `op_console_write = intern "Console.write"`(builtin.ml:492)。`with_runtime` が `as_text (arg1 args)` で受け、`unit` で再開する(builtin.ml:497-515) | 対応なし(木の評価器がない) | 操作の完全名だけ。個数と型は実行時の `arg1`、`as_text` が調べる |
| `Console.write`(KIR の `runtime` の印) | ir_check.ml:102 `is_runtime_op`: `e_sym = "prelude/Console" && o_name = "write" && o_arity = 1`。ir_write.ml:174。評価は ir_eval.ml:813-818(`CPerform_runtime`) | emit.rs:2398(書き出し)、kir/src/verify.rs:241-242(検証)、keleut-lir/src/lower.rs:1151-1166(`runtime && vs.len() == 1` なら `coerce(vs[0], Rep::Str)` して `ConsoleWrite`、結果は `Rep::Any`) | シンボル、操作名、個数 1。**引数と返り値の型は見ない** |
| `Print`、`Print.print`(対話的な実行だけ) | driver.ml:1412-1413(`prelude_owned "effect" Print` なら `with_runtime ~print:true`)、builtin.ml:494、:505 | session.rs:247-248、:827、:837。emit.rs:2234-2250(`prelude/Print` の `print` が引数 1 個で `never` でなく、`prelude/Console` の `write` が `runtime` のときだけ囲む) | 名前、所有、個数。型は見ない |
| `extern "prim"` の実装名 48 個 | builtin.ml:227-279 の表 `prims`、`find_extern`(builtin.ml:309-310)。引数は `arg1`/`arg2`/`as_i32` などが実行時に調べる(builtin.ml:58-72) | builtins.rs:102 `PRIMS`、keleut-lir/src/numeric.rs:58 `by_name`、:150 `sig`(引数と結果の Rep)。lower.rs:1031-1039 は個数が合えば `prim_call`、合わなければ `call_value` | 実装名(修飾しない `ex_prim`)だけ。**宣言の型は見ない** |
| `extern "C"` の既知名 5 個 | `Decls.c_known_signatures`(decls.ml:211-216)と照合(elab.ml:6485-6495)。実装は builtin.ml:293-300 | decls.rs:287-300、decl.rs:1455-1474 | **引数と返り値の型構成子の名前を照合する**。行は照合しない |
| 前置 `-` | `Prims.neg_method = ("Neg", "neg")`(prims.ml:247) | emit.rs:1252 | 組み込みクラスなので食い違わない |

型検査は、どちらの処理系も宣言の型をそのまま信じる。`Console` の操作の型は elab.ml:4863-4875 で推論して `Decls.set_effect_ops` に渡すだけで(Rust は decl.rs:211)、照合はない。`extern` は elab.ml:6455-6506(Rust は decl.rs:1418-1480)で、照合は `ex_abi = "C"` のときだけである。

Diktor の注釈は、この穴を知ったうえで検査しないと書いている。

- prims.ml:228-234「`--prelude` で差し替えたプレリュードが `Console` に操作を追加すると…食い違いが起きる。Diktor は、差し替えるプレリュードを信頼できるものとして扱い、起動時にこの一致を検査しない。一致させるのは、プレリュードを差し替える人の責任である。」
- decls.ml:186-187「§6.2 では、処理系は `extern` の型注釈が実装と合っているかどうかを検査できないと述べた。C リンケージの既知名…だけは例外である。」
- diktor/test/verify_fixes.t:263-264「プレリュードはプリミティブの実装表のすべての名前を extern で宣言しているので、実装表のどの名前も再宣言できない。宣言のない名前があると、ユーザが偽の型を付けて実装を呼び出せる」。この保護は同梱のプレリュードがあるときしか働かない。

同梱のプレリュードは 48 個すべてを宣言している(`grep -v '^//' diktor/lib/prelude.kel | grep -c 'extern "prim"'` が 48、builtins.rs:102 の `PRIMS` も 48)。`diktor/lib/prelude.kel` と `rustkeleut/crates/keleut-front/src/types/prelude.kel` は同一である(diff で確認)。

### 1.3 仕様書がカスタムプレリュードについて約束していること

- rustkeleut/doc/lir.md:79-86(1.3 節): 「型検査を済ませたプログラムでも、この前提が破られる場合が 1 つある。`console_write`(13 節)は、宣言された返り値の型によらず `r` を Unit にする。KIR の操作表が持つのは、操作の名前、引数の個数、`never` と `runtime` の印だけで、返り値の型は持たない。そのため変換器は、プレリュードが `Console.write` を `(String) => Unit` と宣言していることを確認できない。`--prelude` で差し替えたプレリュードが別の返り値の型を宣言すると、そのプログラムは LIR の前提を満たさない。…Diktor はこのプログラムで `a` を出力し、値を調べた箇所で実行時エラー(`Int32 ではありません: ()`)になって、終了コード 3 で終了する。」
- lir.md:76-77: 「この前提が破られたときの動作は処理系の内部エラーで、バックエンドは終了コード 70 で終了してよい。」実測の 139 はこの記述より悪い。「場合が 1 つある」も誤りで、H2、H3、H4 がある。
- lir.md:992-995(13 節 `console_write` の前提): 「プレリュードが `Console.write` の返り値の型を Unit と宣言している。KIR はこの型を持たないので、変換器も検証器も検査しない。」
- doc/IRSpec.md:1311-1315(12.5 節): 「`runtime` は、プレリュードの単位の `Console`(シンボル `prelude/Console`)の、引数が 1 個の `write` にだけ付く。ほかの単位が宣言した `Console` の操作は、`--no-prelude` のときの起点の単位のものも含めて、どれも `user` である。」IRSpec.md:1710(13.8 節の 14)が同じ規則を検証の項目にしている。
- IRSpec.md:1907-1920(付録 A.5): 48 個の実装名を挙げ、「この表にない実装名の `extern` も書ける。そのグローバルを呼ぶと実行時エラー…になる」とする。**型は書いていない**。C の 5 個だけ「どれも `(Float64) => Float64` である」と書く。
- doc/LangSpec.md:1558-1563(§13.7): `Console` は `write: (String) => Unit`、`Print` は `print: (String) => Unit`。
- LangSpec.md:1958-1985(§16.4): プリミティブのシグネチャを定める(`(T, T) => T`、`__string_sub : (String, Int32, Int32) => String`、`__panic : [A] (String) => A` など)。変換の 6 個(`__i32_to_i64` など)は §16.4 ではなく LangSpec.md:299-303 付近の表(変換元と変換先の型)にある。
- LangSpec.md:7「標準環境（処理系ではプレリュードと呼ぶ）は、すべてのソースファイルが暗黙に import する」。LangSpec は `--prelude` と `--no-prelude` に触れていない(grep で `prelude` は 0 件、「プレリュード」はこの 1 行だけ)。差し替えは処理系の機能で、言語仕様の外である。
- doc/sample.kel:465-467: 「effect Console = { write: (String) => Unit } // ランタイムが提供する低レベルのエフェクト(上の 2 つは標準環境が持ち、宣言し直せない…)」。
- AGENTS.md には、プレリュードの差し替えと組み込みのシグネチャの関係を述べた箇所はない(`--prelude` はオプションの列挙に出るだけ)。

### 1.4 `--no-prelude` のとき

- ユーザが宣言した `Console` はプレリュード所有でないので、トップレベルの行に入らず、`perform write` は型エラーになる(実測 n1、n3: 両処理系とも「エフェクト Console をここでは実行できません…」で 1)。diktor/test/runtime_effects.t:86-103 がこの設計を記録している。H1 は `--no-prelude` では起きない。
- `extern "prim"` はプレリュードの保護(decls.ml:176)がなくなるので、ユーザが 48 個のどれにも好きな型を付けられる(H2。実測 n2、m1)。
- 組み込みのクラスとインスタンスは残る(実測 n5: `1 + 2`、`Show.show`、`"a" + "b"` が両処理系で動く)。

### 1.5 KIR の検証器

- `runtime` の印は規則どおりかだけを見る(kir/src/verify.rs:1567、ir_check.ml:749)。KIR は型を持たない(lir.md:81)。
- Diktor が書いた KIR(keleut が書いたものとバイト一致)を `keleut run --backend interp FILE.kir` に渡すと 139 になった(p1、p7、q2、q4、n2 で実測)。`diktor --run-ir` は 3 である。
- つまり `.kir` を直接与える経路にも同じ穴があり、検証器では塞げない。塞ぐならバックエンドの側の防御になる(§3 の案 C)。

### 1.6 名前で引いていないことを確かめたもの

- `Unit`、`Option`、`List`、`Cons`、`Nil`、`Some`、`None`、`echo`、`echoln`、`println`、`with_stdout`: diktor/lib/*.ml の `intern "…"` を全部挙げた結果に現れない(現れるのは builtin.ml:492、:494、decls.ml:1054、:1227、ir_write.ml:975、driver.ml:1398-1412、exhaust.ml:475、interp.ml:554-576、syntax.ml:726-760、elab.ml:2988 だけ)。Rust 側も keleut-front、keleut-lir、keleut-interp、keleut-rt、keleut-wasm、keleut-llvm、kir、keleut-cli、host を `"List"`、`"Option"`、`"Unit"`、`prelude/` などで grep して、`prelude/Console` と `prelude/Print`(emit.rs:756、:2245、:2246、:2398、verify.rs:242)しか出ない。
- 実測 r14(`List`、`Option`、`Unit` を別の形で宣言)は両処理系とも同じ型エラーで 1。食い違いなし。
- `type Unit = Int32` は `Unit` 自体では害がないが、`write: (String) => Unit` と組み合わせると H1 になる(実測 r13)。H1 の照合はエイリアスを展開した後の型で行う必要がある。

## 2. 実測

表の値は終了コードである。「interp」は `keleut run --backend interp`、「jit」は `--backend jit --tier jit-only`、「wasm」は `--backend wasm`(Node で実行できた)、「dk」は Diktor の木の評価器、「dk-ir」は `diktor --emit-ir` の後の `--run-ir`、「ki-kir」は Diktor の書いた `.kir` を `keleut run --backend interp` に渡したもの。`keleut emit-kir` の出力は、書き出せた場合はすべて Diktor の出力とバイト一致だった。
分類は、破綻(139)、内部エラー(70)、黙った食い違い(keleut が 0 で Diktor が 3)の 3 つである。

### 2.1 H1: `--prelude` で `Console` を宣言する

| 入力 | プレリュードの宣言 | check(両方) | interp | jit | wasm | dk | dk-ir | ki-kir |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| p1/u1 | `write: (String) => Float64`、`perform write("a") + 1.0` | 0、`x : Float64` | **139** | **139** | 70 `RuntimeError: illegal cast`(`a` は出る) | 3 `Float64 ではありません: ()` | 3 | **139** |
| p7/u7 | `write: (String) => String`、結果をもう一度 `write` に渡す | 0 | **139** | **139** | 70 | 3 `String ではありません: ()` | 3 | **139** |
| p2/u2 | `write: (Int32) => {}`、`perform write(42)` | 0 | **139** | **139** | 70 | 3 `String ではありません: 42` | 未測定 | 未測定 |
| p6/u6 | `write: ({a: String}) => {}` | 0 | **0(黙る)** | **0** | 70 | 3 `String ではありません: {a = "s"}` | 3 `[BUG] プリミティブに渡せない値: {a = "s"}` | 0 |
| p3/u3 | `write: (String, String) => {}`(個数 2) | 0 | 3 `未処理のエフェクト操作: Console.write` | 3 | 3 | 3 **`プリミティブの引数が1個ではありません`** | 3 `未処理のエフェクト操作` | 3 |
| p4/u4 | `write` に加えて `read: () => String` | 0 | 3 `未処理のエフェクト操作: Console.read` | 3 | 3 | 3(同じ文言) | 3 | 3 |
| p5/u5 | `write: (String) => Never`、`let x: Int32 = perform write("a")` | 0、`x : Int32` | 0(`a`) | 0 | 0 | 0 | 0 | 0 |
| r13/s13 | `type Unit = Int32` と `write: (String) => Unit`、`perform write("a") + 1` | 0、`x : Int32` | **0(黙る)** | 未測定 | 未測定 | 3 `Int32 ではありません: ()` | 未測定 | 未測定 |

- p3 は Diktor の木の評価器と KIR の評価器の間でも文言が違う(終了コードは同じ 3)。
- p5 は全部が一致して 0 だが、`x : Int32` に Unit の値が入っており、型の健全性は破れている。`let y = x + 1` を足すと(u5b.kel)、interp は `a` を出して 0(黙る)、Diktor は `a実行時エラー: Int32 ではありません: ()` で 3 になった。`=> Never` も穴である。
- p4(操作の追加)は一致している。

### 2.2 H2: `extern "prim"` の既知名に別の型を付ける

| 入力 | 宣言と使い方 | 入口 | check | interp | jit | wasm | dk | dk-ir | ki-kir |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| q2/v2 | `__string_length(x: Int32): String`、`__string_concat(__string_length(7), "z")` | `--prelude` | 0 | **139** | **139** | 70 | 3 `String ではありません: 7` | 3 | **139** |
| n2 | 同じ宣言をユーザのファイルに書く | **`--no-prelude`** | 0 | **139** | **139** | 70 | 3 | 3 | **139** |
| m1 | 同じ宣言を `module M { … }` の中に書く | `--no-prelude` | 未測定 | **139** | 未測定 | 未測定 | 3 | 未測定 | 未測定 |
| q4/v4 | `__panic(message: Int32): Int32`、`__panic(3)` | `--prelude` | 0 | **139** | **139** | 70 | 3 `String ではありません: 3` | 3 | **139** |
| q1/v1 | `__int32_add(x: String, y: String): String`、`__int32_add("a", "b")` | `--prelude` | 0 | **0(黙る)** | **0** | 70 | 3 `Int32 ではありません: "b"` | 3 | 0 |
| q6/v6 | `__int32_add[A](x: A, y: A): A` を `String` と `Int32` で使う | `--prelude` | 0 | **0(黙る)** | **0** | 70 | 3 | 3 | 0 |
| q3/v3 | `__int32_neg(x: Int32, y: Int32): Int32`(個数違い) | `--prelude` | 0 | **0(黙る)** | **0** | 70 `呼び出せない値を呼びました` | 3 `プリミティブの引数が1個ではありません` | 3 | 0 |
| q5/v5 | 表にない名前 `__nosuch`、`extern "prim" let sin` | `--prelude` | 0 | 3 `未実装のプリミティブ` | 3 | 3 | 3 | 3 | 3 |
| n2(標準のプレリュード) | n2 をオプションなしで | なし | 1 `プレリュードの extern __string_length は再宣言できません` | 1 | 1 | — | 1 | — | — |

表にない名前(q5)は全部が一致して 3 で、穴ではない。

### 2.3 H3: プレリュードが予約型名を再宣言する

| 入力 | プレリュード | ユーザの式 | check | interp | wasm | dk | dk `--via-ir` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| r2/s2b | `newtype Int32 = MkI(String)` | `let f(i: Int32): String = i match { case MkI(s) => s }`、`f(4)` | 0 | **0(黙る)** | 70 | 3 `match のどの節にも一致しません: 3` | 3 |
| r2/s2 | 同じ | `1 + 2`、`MkI("a") == …` | 0 | 65 `KIR の検証に失敗しました: …組み込みのインスタンス builtin/Add[prelude/Int32] は付録 A.3 にありません` | 65 | 3 `Int32 ではありません: MkI("a")` | 65(同じ文言) |
| r3/s3b | `newtype Boolean = Yes \| No` | `(1 == 1) match { case Yes => 1 case No => 2 }`、`if Yes then 1 else 2` | 0(警告あり) | **0(黙る)** | 70 | 3 `match のどの節にも一致しません: true` | 3 |
| r4/s4b | `newtype String = S(Int32)` | `g("lit")`(`g` は `S(n)` に照合) | 0 | **0(黙る)** | 70 | 3 | 3 |
| r15/s15 | `newtype Float64 = F(Int32)` と `extern "C" let sin(x: Float64): Float64` | `sin(F(1))` | 0 | **0(黙る)** | 70 | 3 `Float64 ではありません: F(1)` | 未測定 |
| r1/s1 | `type Int32 = String` | `let z: Int32 = 3` | 1(両方同じ型エラー) | 1 | 1 | 1 | 1 |

- r2/s2 では Diktor の木の評価器(3)と Diktor 自身の KIR の経路(65)が食い違う。再宣言した型のシンボルが `prelude/Int32` になり、付録 A.3 の `builtin/Int32` と別物になるためである。
- r15 は、**既存の `extern "C"` の照合(elab.ml:6490 の `same_con`、decl.rs:1460 の `is_con0`)が H3 ですり抜けられる**ことを示す。照合は型構成子の oid の一致を見るが、再宣言された `Float64` も同じ oid だからである(推測: `intern "Float64"` が同じ oid を返し、`TCon` はそれしか持たない。r15 が check を通ったことと整合する)。
- module の中で予約型名と同じ名前の型を宣言する経路は穴ではない。`module M { pub newtype Float64 = F(Int32)  pub extern "C" let sin(x: Float64): Float64 }`(mm.kel)は、標準のプレリュードでも `--no-prelude` でも、両処理系が「extern "C" の既知名 sin の型は (Float64) => Float64 でなければなりません」で 1 になった。module の型は `M.Float64` という別の名前になるからである。したがって、名前の一致による照合をすり抜ける入口は H3 の免除だけで、A3 で足りる。
- 免除を入れている箇所: decls.ml:575(エイリアス)、:653(newtype)、:738(effect)、Rust は decls.rs:562、:593、:634。同梱のプレリュードはこの免除を使っていない(prelude.kel の §15.2「このファイルは、これらの名前を宣言していない」)。

### 2.4 H4: 対話的な実行の `Print`

| プレリュード | 入力 | keleut repl | diktor --repl |
| --- | --- | --- | --- |
| pr1: `Console.write: (String) => {}`、`Print.print: (Int32) => {}` | `perform print(42)` | **139** | `実行時エラー: String ではありません: 42`、0 |
| pr2: `Print.print: (String) => Int32` | `__int32_add(perform print("a"), 1)` | `a_ : Int32 = 1`、0(**黙る**) | `a実行時エラー: Int32 ではありません: ()`、0 |
| pr3: `Print` だけを宣言し `Console` がない | `perform print("a")` | `未処理のエフェクト操作: Print.print`、0 | `a`、0 |

pr3 はシグネチャの穴ではなく別の食い違いである。Diktor は `Print` がプレリュード所有なら `with_runtime ~print:true` で直接 sink に書く(builtin.ml:505)。RustKeleut は `Console.write` もあるときだけ `Print` を囲む(emit.rs:2234-2250)。

### 2.5 プレリュードの型エラーの終了コード

`--prelude` のファイルの型エラーは、両処理系とも `! FILE:行:列: 型エラー: …` で終了コード 1 だった(check は r5、r6、r8、r9、r10 で、run は r5 で実測)。新しい検査を型エラーにすれば、同じ形になる。

## 3. (b) 直し方の案

### 案 A(推奨): 型検査で 4 つの穴を塞ぐ

Diktor と keleut-front の同じ位置に同じ検査を置き、同じ文言の型エラー(終了コード 1)にする。KIR は変えない。

**A1. `extern "prim"` の既知名 48 個のシグネチャを照合する(H2)**

- 置き場所: 既存の C の既知名の照合の隣。Diktor は elab.ml:6485-6495、keleut-front は decl.rs:1455-1474。`Decls.add_extern`(elab.ml:6464、decl.rs:1433)の後なので、標準のプレリュードがあるときのユーザの再宣言は、今までどおり「プレリュードの extern … は再宣言できません」が先に出る。
- `in_prelude` に依らず、どの extern 宣言にも行う。`--no-prelude` のユーザのファイル、module の中の宣言(キーは修飾しない `ex_prim`)も対象になる。
- 表の置き場所: Diktor は `Decls.c_known_signatures`(decls.ml:211)の隣に `prim_known_signatures` を足す(§6.2b の章の順序の理由は decls.ml:203-204 にある)。keleut-front は decls.rs:287 の `c_known_signature` の隣。表の内容は LangSpec §16.4 と同梱のプレリュードの宣言に合わせる。
- 照合の方法(案): 引数の個数、各引数と返り値が引数なしの型構成子 `TCon(c, [])` で名前が表と一致すること(C と同じ `same_con`)。`__panic` だけは `[A] (String) => A` で、返り値がその宣言の型パラメータ(制約なし)であることを見る。行は照合しない(C と同じ。LangSpec.md:1338、:1888 が `@` の省略を新しい行変数と定め、extern_c_blocking.t:13-16 がそれを試している)。型パラメータは `__panic` の 1 個のほかは認めない。
- 診断の文言(案): C の文言(elab.ml:6495)にそろえて `extern "prim" の既知名 __int32_add の型は (Int32, Int32) => Int32 でなければなりません`。
- 表にない名前は今までどおり受理する(IRSpec.md:1910-1911、conformance/prim/prim.t:4)。

**A2. プレリュードの `Console.write` のシグネチャを照合する(H1)**

- 置き場所: effect 宣言の操作の型を推論した直後、`Decls.set_effect_ops` の前。Diktor は elab.ml:4863-4875、keleut-front は decl.rs:211 の前。条件は「`in_prelude` が立っていて、名前が `Prims.runtime_effects` にある」。これは elab.ml:3159 と elab.ml:4484-4500 が `Console` をランタイム提供とみなす条件と同じなので、検査の範囲と特別扱いの範囲が一致する。
- `--no-prelude` でユーザが宣言した `Console` は対象外でよい(§1.4。ランタイムに届かない)。
- 照合の方法(案): 操作 `write` の型が、引数 1 個で `String`、返り値が空の閉じたレコード(`Type.t_unit`)であること。**推論後の型で比べる**(`type Unit = Int32` の r13 を拒否し、`=> {}` と `=> Unit` の両方を受理するため)。
- 診断の文言(案): `プレリュードの effect Console の操作 write の型は (String) => Unit でなければなりません`。
- `write` 以外の操作と、`write` のない `Console` の扱いは判断が要る(§6 の Q2)。

**A3. 予約型名の免除をなくす(H3)**

- decls.ml:575、:653、:738 の `&& not !in_prelude` を外す。keleut-front は decls.rs:562、:593、:634。decl.rs:919 と flatten.rs:261 も `reserved_type_names` を見るが、module 名との衝突の検査で `in_prelude` の免除はない(確認済み)。
- `register_builtins` は基本型を `con_kinds` に直接書き、`add_data`/`add_alias` を通さない(decls.ml:1180-1184)ので、免除を外しても組み込みの登録は壊れない(コードを読んだ限りの判断。未実行)。
- 診断は既存の「組み込み型 Int32 は newtype で再宣言できません」がそのまま出る。
- これをしないと A1、A2 と既存の C の照合が無効になる(r15)。

**A4. 対話的な実行の `Print.print`(H4)**

2 つの置き方がある(§6 の Q3)。

- A4a: プレリュードが `Print` を宣言するなら `print: (String) => Unit` でなければならない、と A2 と同じ位置で常に照合する。文言は A2 と同じ形。
- A4b: 対話的な実行で `Print` をトップレベルに残す条件(driver.ml:1412、session.rs:247-248)に、シグネチャの一致を足す。合わなければ `--no-prelude` のときと同じく「エフェクト Print をここでは実行できません」になる(repl.t:182-188 と同じ形)。

変わるファイル: diktor/lib/elab.ml、decls.ml、(A4b なら driver.ml)、prims.ml と builtin.ml と prelude.kel の注釈。rustkeleut/crates/keleut-front/src/types/decl.rs、decls.rs、(A4b なら session.rs と emit.rs)、prelude.kel(Diktor のものと同一に保つ)。仕様書は §4。
影響: KIR、LIR、バックエンドは変わらない。同梱のプレリュードを使うプログラムの結果は変わらない(推測: 同梱の宣言は表と一致するはず。表を作るときに機械的に確かめる)。

### 案 B: `Console` とプリミティブの宣言を組み込み表へ移す

`effect Console` と 48 個の `extern "prim"` を `register_builtins` に移し、プレリュードから消す。宣言と実装が 1 か所になるので、照合そのものが要らなくなる。

- 変わるもの: `Console` のシンボルが `prelude/Console` から `builtin/Console` になる(IRSpec 12.5 節、13.8 節の 14、4 節の `noyield` の規則、付録 A)。書き出される KIR が変わるので、IRSpec 14 節の版の規則ではメジャーを上げる変更になると推測する。`Console` を自分で宣言している差し替えプレリュードの試験(classes.t:417-427、resolved_names.t:10-12、ir_run.t:318、typecheck_m6.t:14-15 など)がすべて再宣言のエラーになる。`--no-prelude` で `echo` 相当を自分で書く使い方も変わる。
- 影響が大きく、レビューが求める「局所的な対処」を超える。今回は勧めない。

### 案 C: バックエンドの側で防御する(案 A と併用する追加策)

`.kir` を直接与えたときの 139 は案 A では残る。lir.md:76-77 は前提が破れたら「終了コード 70 で終了してよい」とするので、139 を 70 にするには、解釈器と JIT が値のタグを調べる箇所を足す必要がある(wasm は既に `illegal cast` で 70 になっている)。

- 範囲を狭める案: `console_write` の結果を読む箇所と、プリミティブの引数の `coerce`(lower.rs:300、:1104)にだけ検査付きの unbox を使う。それでも、型の合わない `.kir` は `ctor_tag` や `unbox` のどこでも前提を破れるので、139 を完全にはなくせない。
- 実行速度に影響する。効果も部分的である。所有者の判断が要る(§6 の Q5)。

## 4. (c) 直すと変わる診断・期待出力・試験・文書

### 4.1 既存の試験で結果が変わるもの

- **diktor/test/ir_run.t:212**: `extern "prim" let __int32_neg[A: Show](x: A): Int32` を `--no-prelude` で宣言し、`__int32_neg(1)` を呼んで `exit: 0` を期待している(:216-217)。A1 で型エラーになる。この `vrules.kel` から書いた `vrules.kir` を、後続の `patch_kir` がバイト位置を指定して書き換えている(:218 以降。例は :314 の 617、:324 の 817)。宣言を変えると位置がずれるおそれがある。**この試験の作り直しが A1 でいちばん手間のかかる箇所である**。辞書を取る extern で実装が動くものは A1 の後は書けなくなる(§6 の Q4)。
- **diktor/test/ir_run.t:318-326**: 差し替えプレリュード `pub effect Console = { write: (String) => Int32 }`。A2 で型エラーになる。`(String) => {}` に直せば、KIR は型を持たないので `hw.kir` の内容は変わらないと推測する(`patch_kir hw.kir 817` の位置は実行して確かめる)。
- 上の 2 つは `rustkeleut/conformance/corpus/ir_run/` に抽出されている(known-diffs.toml:545 に `corpus/ir_run/0005-hw.kel` の項目がある)。`kconform extract-corpus` のやり直しと、known-diffs.toml:541-549 の `file` と `line` の確認が要る。
- `rustkeleut/crates/kir/tests/fixtures/src/` にも diktor/test 由来の `.kel` がある(typecheck_m7_001.kel、typecheck_m6_001.kel、ir_emit_009.kel)。ir_run 由来の fixture はない(`ls … | grep -c ir_run` が 0)。

### 4.2 既存の試験で結果が変わらないことを確かめたもの

- extern_c.t:50-53、verify_fixes.t:259-275(標準のプレリュードでの再宣言): `add_extern` の検査が先なので、文言は「プレリュードの extern … は再宣言できません」のまま。
- typecheck_m7.t:12-14、ast.t:132、ir_emit.t:698(`a`、`b` という引数名)、extern_c_blocking.t:16、repl_cmd.rs:296-297: 表と同じ型を宣言している。引数名は照合しない。
- typecheck_m6.t:36-39(`__open` など)、eval.t:882(実装名 `add`)、repl.t:297(`ex1`)、dictionary_passing.t:279、:360(`f`、`foo`)、pub.t:15(`myp`)、prim.t の `__no_such`: 表にない名前。
- classes.t:417-427、resolved_names.t:10-12、typecheck_m6.t:14-15: 差し替えプレリュードの `Console` は `write: (String) => Unit` で、`type Unit = {}` を併せて宣言している。
- runtime_effects.t:94-103(`--no-prelude` と `Console` のないプレリュードで、ユーザの `effect Console = { write: (Int32) => Int32 }`): ユーザの宣言は A2 の対象外。文言は変わらない。
- verify_fixes.t:252-255、typecheck_m7.t:248-251(ユーザによる予約型名の再宣言): A3 の後も同じ文言。
- repl.t:182-188(`--no-prelude` の `Print`): 変わらない。
- rustkeleut/crates の `.rs` を、エスケープした `extern \"prim\"`、`effect Console`、`effect Print`、予約型名の宣言で grep した結果は repl_cmd.rs:142(`--no-prelude` 相当の `effect Print = { print: (Int32) => Int32 }`。repl.t:182-188 と同じ入力で、ユーザの宣言なので A4 の対象外)と repl_cmd.rs:297(表と同じ型)だけである。doc/ir/examples と rustkeleut/bench には `extern "prim"`、`effect Console`、`effect Print` の宣言がない。
- 差し替えプレリュードで予約型名、別の型の `Console`、別の型の `Print` を宣言する試験は、diktor/test、rustkeleut/conformance、cargo の試験を grep した範囲では、上に挙げたもの以外にない。

### 4.3 known-diffs.toml

両処理系が同じ診断を出すので、新しい項目は要らない見込みである。既存の項目は §4.1 の ir_run の位置の確認だけ。

### 4.4 文書と注釈

- rustkeleut/doc/lir.md:79-86(1.3 節)と :992-995(13 節): 「前提が破られる場合が 1 つある」を、フロントエンドが検査するという記述に改める。`.kir` を直接与えた場合が残ることは書く。
- doc/IRSpec.md:1907-1920(付録 A.5): 48 個のシグネチャを書くか、LangSpec §16.4 を参照する。IRSpec.md:1311-1315 に、プレリュードの `Console.write` は `(String) => Unit` であることをフロントエンドが検査する、と足す。IRSpec 1 節の終了コードの一覧に関係するかは未確認。
- doc/LangSpec.md §13.7(:1558-1563)、§16.4(:1958-1985)、§17: 処理系が宣言を照合することを書くかどうかは判断による。変換の 6 個と `__show_int32` 以外のシグネチャが §16.4 にそろっているかを確かめ、足りなければ足す。
- doc/sample.kel: 変更は要らない見込み(:465-467 は既に「宣言し直せない」と書く)。
- AGENTS.md: 該当する記述がないので、変更は要らない見込み。試験の節に新しい conformance のディレクトリを足すなら、冒頭の一覧に 1 行足す。
- Diktor の注釈: prims.ml:214-234(「起動時にこの一致を検査しない」)、decls.ml:160-216(§6.2、§6.2b)、decls.ml:629-631(「プレリュードの処理中でない限り」)、elab.ml:6456-6457、builtin.ml:281-288、prelude.kel の §15.2(予約型名の免除の説明)。prelude.kel を直したら keleut-front の写しも同じにする。
- diktor/test/runtime_effects.t:86-91、verify_fixes.t:263-264 の説明文。

## 5. (d) 足すべき試験

diktor/test に足し、コーパスの抽出を通して kconform の全ペアで比べる形がよい(終了コードと診断が両処理系で同じになることを確かめられる)。

1. H1: `--prelude` で `write: (String) => Float64`、`(Int32) => {}`、`(String, String) => {}`、`(String) => Never`、`type Unit = Int32` と `(String) => Unit` → どれも新しい型エラーで 1。`(String) => {}` と `(String) => Unit`(`type Unit = {}` 付き)は受理。
2. H1 の境界: `Console` に `write` がない、操作を足した `Console`(Q2 の答えに合わせる)。
3. H2: `--prelude` と `--no-prelude` のそれぞれで、型違い(q2)、個数違い(q3)、多相化(q6)、`__panic(message: Int32): Int32`(q4)、module の中の宣言(m1)→ 型エラーで 1。正しい宣言、`@ {}` や `@ E` を明示した宣言、引数名を変えた宣言、表にない名前は受理。
4. H2: 48 個すべてについて、同梱のプレリュードの宣言が表と一致することを確かめる試験(同梱のプレリュードを `--prelude` で渡して `--type-check` が通る。repl_cmd.rs:322-339 が似たことをしている)。
5. H3: `--prelude` で `newtype Int32 = …`、`type String = …`、`effect Boolean = …` → 「組み込み型 … は … で再宣言できません」で 1。
6. H4: Q3 の答えに合わせて `--repl --prelude` の 2 件(pr1、pr2)。
7. RustKeleut だけの試験: keleut-front の tests/types.rs に、表(Rust)と `kir::builtins::PRIMS`、`numeric::sig` の個数と Rep が一致することを確かめる単体試験。表が 3 か所(Diktor の decls.ml、keleut-front、keleut-lir の numeric.rs)に分かれるためである。
8. `.kir` を直接与える経路: 案 C を採るなら、型の合わない `.kirt` を conformance/kir-bad かそれに近い場所に置き、70 を期待する。採らないなら、139 になる入力は試験に入れない(ホストに core が出るため)。

## 6. (e) 判断が分かれる点(所有者に問うこと)

- **Q1. 範囲**: レビュー 1.2 は `Console.write` だけを挙げる。H2(`--no-prelude` で 139)、H3、H4 も同じ計画で直すか。H3 は A1、A2 の前提なので外せないと考える。
- **Q2. `Console` の照合の厳しさ**: (i) `write` があればその型だけを照合する。(ii) 操作はちょうど `write` 1 個でなければならない。(ii) なら p4(操作の追加、今は全処理系が一致して 3)と「`write` のない `Console`」も型エラーになる。p3(個数 2)は木の評価器と KIR の評価器で文言が違うので、少なくとも「`write` という名前なら `(String) => Unit`」は要る。`(String) => Never`(p5、今は一致して 0)も拒否でよいか。
- **Q3. `Print`**: A4a(プレリュードの `Print` は常に `print: (String) => Unit`)か、A4b(対話的な実行でトップレベルに残す条件に足す)か。A4a は、対話的でない実行で `Print` を別の型で宣言する差し替えプレリュードも拒否する。pr3(`Console` のないプレリュードでの食い違い)を同じ計画で直すか。
- **Q4. `extern "prim"` の照合の厳しさ**: 表と厳密に一致させると、ir_run.t:212 のような「既知名に辞書つきの多相な型を付けて、実装を実際に動かす」試験が書けなくなる。extern の `dicts` が 1 以上で実装が動く経路(IRSpec の `GExtern { dicts }`、ir_check.ml:417)を試す手段が、表にない名前の「未実装のプリミティブ」だけになる。これを受け入れるか、照合を「具体化したときに表の型になる」まで緩めるか(緩めると q6 のような宣言が通り、穴が残る)。厳密な一致を勧める。
- **Q5. `.kir` を直接与えたときの 139**: lir.md:76-77 は 70 でよいとするが、実際は 139 になる。案 C で 70 に寄せるか、「検証器は型の健全性を検査しない」(lir.md:74)の範囲として文書に 139 もありうると書くか。
- **Q6. 検証器に個数の検査を足すか**: 既知名の extern を表と違う個数で呼ぶ KIR(q3 の形)は、解釈器が黙って 0 で終わる。KIR の検証で拒否できるが、IRSpec 13.8 節の検証の項目が増える。IRSpec 14 節の版の規則でこれが許されるか(今まで受理していた入力を拒否する)は所有者の判断による。案 A1 を入れればフロントエンドからは作れなくなる。
- **Q7. 診断の文言**: §3 の 2 つの文言でよいか。既存の C の文言「extern "C" の既知名 … の型は … でなければなりません」にそろえた。`Console` の側は新しい形になる。
- **Q8. 番号**: 裁定、台帳、マイルストーン、問いの次の番号(doc/log/261104-3-plan.md:1306 は D582、V245、M117、P266 と書く。その後の記録 261104-4 で進んでいないかを確かめる)。

## 7. (f) 危険と落とし穴

- **検査の順序**: A1 は `add_extern` の後に置く。先に置くと、標準のプレリュードでのユーザの再宣言(extern_c.t:50、verify_fixes.t:259-275)の文言が変わる。
- **エイリアス**: A2 を構文で比べると `type Unit = Int32`(r13)を通す。推論後の型を `repr` して比べる。`Unit` を宣言しないプレリュードは `=> {}` と書くので、診断の「(String) => Unit」という表示は、そのプレリュードに `Unit` がなくても出る。
- **A3 を忘れると A1、A2 が無効**: r15 のとおり。A3 を先に入れる。
- **`__panic`**: 返り値が剛体の型変数になる唯一のもの。照合は「その宣言の、制約のない型パラメータ」であることを見る。`[A: Show]` を付けた宣言は拒否する(辞書を取る形になり、LIR の `numeric::sig` の前提と個数が合わなくなる。lower.rs:1035-1040 は個数が合わないと `call_value` へ回る)。
- **表が 3 か所になる**: Diktor の decls.ml、keleut-front の decls.rs、keleut-lir の numeric.rs:150。食い違いを防ぐ試験(§5 の 4 と 7)を必ず足す。
- **ir_run.t のバイト位置**: `vrules.kel` を変えると `patch_kir` の位置がずれる。同じ長さの名前に替えても、文字列表の内容と `dicts` の値が変わりうる。1 件ずつ実行して確かめる。期待出力の更新は実装の変更と別のコミットにする(AGENTS.md の Testing Guidelines)。
- **コーパスの再生成**: diktor/test を変えたら `kconform extract-corpus` をやり直す。known-diffs.toml の `file` と `line` がずれると「使われない既知の差」が増える。
- **prelude.kel の 2 つの写し**: 注釈を直したら両方を同じにする。Diktor の注釈は litcheck の規約に従う(`python3 tools/litcheck.py`)。`dune fmt` と `ocamlformat` は走らせない。
- **対話的な実行**: `:reset` はプレリュードを読み直す(driver.ml:1414-1418)。A2、A4 の検査は `check_prelude` の中にあれば `:reset` でも働く。keleut-front は session.rs:240-248 が同じ経路である。
- **`Decls.in_prelude` と `register_builtins`**: `register_builtins` も `in_prelude` を立てる(decls.ml:1176-1178)。A2 の条件を `in_prelude` と名前にすると、組み込みの登録が `Console` を登録しない限り影響しない(現状は登録しない)。
- **実測の注意**: 139 になる入力は解釈器の出力バッファを失う(p1 の interp は `a` を出さない)。試験の期待出力に 139 を書かない。wasm の 70 は Node の `RuntimeError: illegal cast` で、標準出力は出る。
- **未測定の箇所**: 表の「未測定」のほか、H2 は既定の `--tier threshold=1000` で測っていない。H1 の p1 と p2 は、オプションなしの `keleut run --prelude`(既定の階層)でも 139 だった。p2 の「jit」の欄はこの既定の階層での値で、`jit-only` では測っていない。`keleut-wasm` の `keleut build` で作った成果物の挙動も測っていない。
