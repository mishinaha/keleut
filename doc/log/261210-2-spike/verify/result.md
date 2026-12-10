# accept

## accept-1 [valid] sev=medium §4.3(ir_run.t:212 の扱い)、7.3
問題: 表にない名前に替えて呼び出しを残すと、ir_run.t:219 のコマンド(emit-ir && run-ir; echo exit)の出力が 1 行から 2 行に増える。期待出力の行が 1 行増えるので、219 行より後ろの行番号がすべて 1 つずれる。known-diffs.toml は ir_run.t の 383 行と 387 行を鍵にしている(known-diffs.toml:528-539)ので、計画の「行数は変えない」とそのままでは両立しない。呼び出しを r から外せば行は増えないが、ir_run.t:280-281 の試験(関数 main/r が extern のグローバルに渡す辞書の数)が呼び出し元を失う。計画はこの 2 つのどちらを採るかを書いていない。あわせて、書き出す KIR の大きさも変わる(同じ長さの名前に替えても 1468 バイトが 1465 バイトになる)ので、後続の patch_kir の固定の位置(970、1233、1397、1310、1230、1231、1406、1413、1030、1083、1336)は全部ずれる。
訂正: 4.3 節の ir_run.t:212 の箇条(計画 209-213 行目)を次のように直す。

(a) 210 行目「表にない実装名に替えると、検証の規則の試験は保てるが、実装を呼ぶ部分は 未実装のプリミティブ になる」の後に、次を足す。「そのまま替えると、219 行のコマンドの出力が `exit: 0` の 1 行から、`実行時エラー: 未実装のプリミティブ: ...` と `exit: 3` の 2 行に増える【実測】。行を増やさないために、次のどちらかを採る。案 1: 219 行の `diktor --run-ir vrules.kir` に `2> /dev/null` を付け、220 行の期待を `exit: 3` にする。main/r の呼び出しが残るので、281 行と 284 行の診断は実装名の部分だけが変わる。案 2: 呼び出しを r から外し、引数を取る関数の本体へ移す。220 行は `exit: 0` のままだが、281 行と 284 行の診断の関数名が main/r から変わり、1310 と 1336 の位置の試験も影響を受ける。案 1 を採る。」(案 1 のほうが変更が小さい。どちらにするかは計画の著者が決めればよいが、どちらかを明記する。)

(b) 211 行目「宣言を替えると位置がずれうる」を「宣言を替えると KIR の大きさが変わり(同じ長さの名前に替えても 1468 バイトが 1465 バイトになる【実測】)、固定の位置 970、1233、1397、1310、1230、1231、1406、1413、1030、1083、1336 の 11 個をすべて測り直す。281 行の診断の実装名も変わる」に直す。461 行目の「位置がずれうる」も同じく「ずれる」にする。

(c) 212 行目の `known-diffs.toml:541-549` を `known-diffs.toml:528-539`(ir_run.t の 383 行と 387 行)に直し、`corpus/index.tsv` には 519-521 行(ir_run.t:319、334、402)と書き添える。

(d) 7.3 節(397 行目)の「ir_run.t の 2 か所(4.3 節、4.4 節)も、行数を変えずに直す」に、「4.3 節は 219 行の出力が増えない形(4.3 節の案 1)にする」を足す。M120 の行(406 行目)の「ir_run.t:212 の作り直し」に「219-220 行の期待と patch_kir の 11 個の位置の測り直しを含む」を足す。

## accept-2 [valid] sev=medium §4.3(照合の内容)、4.7 の 2
問題: エフェクト行を行変数で明示する宣言は、型パラメータを 1 個書く必要がある。`extern "prim" let __int32_add[E](x: Int32, y: Int32): Int32 @ E` は、いま --no-prelude で両方の処理系が受理し、正しく動く。計画の「型パラメータを持たないこと」を文字どおり当てると、この宣言は拒否に変わる。これは「エフェクト行は照合しない」と食い違う。`__panic[A, E](message: String): A @ E` も同じで、「ちょうど 1 個」に反する。既存の extern "C" の照合は型パラメータの個数を見ていない(elab.ml:6485-6495 は param_tys と ret_ty の構成子だけを比べる)ので、「extern "C" と同じ扱い」でもない。型パラメータの検査の対象が、宣言に書いた型パラメータなのか、引数と返り値の型に現れる型変数なのかが決まっていない。
訂正: 4.3 節の「照合は厳密な一致にする」の箇条を、宣言に書いた型パラメータの個数ではなく、引数と返り値の型に対する条件に書き直す。

- 1 つ目(:203)を次に替える: 「引数の個数が表と同じこと。各引数と返り値が、表と同じ名前の、引数のない型構成子であること(extern "C" の照合と同じ判定で、`repr` した型が `TCon (c, [])` であること)。型パラメータが引数や返り値に現れる宣言は、この条件で型エラーになる。」
- 2 つ目(:204)を次に替える: 「`__panic` だけは、引数が `String`、返り値が、その宣言の制約のない型パラメータ(剛体の型変数)であること。」
- 3 つ目(:205)を次に替える: 「エフェクト行は照合しない。`extern "C"` と同じ扱いである。行変数を書くための型パラメータ(`[E] … @ E`、`__panic[A, E](message: String): A @ E`)は受理する【実測: いま両方の実装が受理し、終了コード 0】。」
- 1 文足す: 「引数にも返り値にも行にも現れない、制約のない型パラメータ(`__int32_add[A](x: Int32, y: Int32): Int32`)は、辞書を増やさず害がないので受理する。制約を付けた型パラメータは、(a) 引数か返り値に現れれば上の条件で、(b) 現れなければ既存の『制約を付けた型パラメータは束縛の型に現れなければならない』の検査で、どちらも型エラーになる。」(拒否する方を選ぶなら、その旨と理由を同じ場所に書き、extern "C" と違う扱いになることを明記する。)

4.7 節の 2(:249)を直す: 受理の側の「エフェクト行を明示した宣言」を「エフェクト行を明示した宣言(`@ {}` の閉じた行と、`[E] … @ E` の行変数の両方。`__panic[A, E](message: String): A @ E` を含む)、使わない型パラメータを足した宣言(`__int32_add[A](x: Int32, y: Int32): Int32`)」に替える。拒否の側の「多相にした宣言」は「引数か返り値を型パラメータにした宣言」と書き、受理の側と区別する。

9 節の D584 の行(:440)の「エフェクト行と引数の名前は照合しない」に「型パラメータの個数も照合しない(引数と返り値の型だけを見る)」を足す。

## accept-3 [low] §4.3(照合の内容)
問題: 型エイリアスを経由した宣言の扱いが書かれていない。4.4 節は「推論した後の型で比べる」と明記し、理由(type Unit = Int32)も挙げているが、4.3 節には対応する文がない。「表と同じ名前の」を構文の上の名前と読むと、`type I = Int32` と `extern "prim" let __int32_add(x: I, y: I): I`(--no-prelude。いまは受理されて正しく動く)が拒否に変わる。展開した後の型と読むと受理のままである。既存の extern "C" の照合は repr した型で比べるので、エイリアスを受理する。どちらの読みかで、拒否に変わるプログラムの範囲と、2 つの実装が一致するかどうかが変わる。4.7 の試験にもエイリアスの入力がない。
直し方: 4.3 節に「エイリアスを展開した後の型で比べる(extern "C" の照合と同じ)」と 1 文足し、4.7 の 2 に `type I = Int32` を経由した正しい宣言(受理)と、`type I = String` を経由した __int32_add(拒否)を足す。

## accept-4 [low] §4.3、9(受理していたプログラムが拒否に変わる)
問題: 厳密な一致は、穴にならない宣言も拒否に変える。`extern "prim" let __panic(message: String): Never` は --no-prelude でいま受理され、実装は返らないので型の前提を破らない。計画の規則(型パラメータをちょうど 1 個、返り値がその型パラメータ)では拒否になる。計画はこの形を 4.7 の入力にも、拒否に変わる例にも挙げていない。リポジトリの中の試験には該当する宣言がないので実害は確かめられず、判断の漏れとしての指摘である。
直し方: 4.3 節か 4.7 の 2 に、`__panic(message: String): Never` を拒否する(または受理する)と明記する。

### confirmed
- 4.2: 同梱のプレリュード(diktor/lib/prelude.kel)が宣言する型は Unit、Option、List、Console、Print だけで、予約型名 5 個を宣言していない。keleut-front の写しとは cmp で同一である。
- 4.2: register_builtins は基本型を con_kinds と reserved_type_names に直接書く(decls.ml:1180-1184)。add_data を呼ぶのは Ref、Array、MutableArray、Never だけで(decls.ml:1059-1061、1227)、どれも予約型名ではない。免除を外しても組み込みの登録は検査に当たらない(コードを読んだ範囲)。
- 4.2: diktor/test の --prelude の差し替えプレリュードは 10 個(p10、pre、pshowpre、pre_evil、pmpre、visbipre、pconsole、mypre、wpre、開けないファイル)、cargo の試験では repl_cmd.rs の 4 個(repl_prelude_div、repl_prelude_type、同梱を加工した nows と ows)で、予約型名を宣言するものは 1 つもない。予約型名を再宣言する既存の入力(typecheck.t:266、typecheck_m7.t:248、verify_fixes.t:252)は、どれもユーザのファイルである。rustkeleut/conformance の .t に --prelude の使用はない。
- 4.3: 同梱のプレリュードの extern "prim" は 48 個で、kir の PRIMS の 48 個と名前が一致する。型パラメータを持つのは __panic[A](message: String): A だけで、ほかは引数と返り値がすべて Int32、Int64、Float64、String、Boolean である。
- 4.3、9 節: 既知名に表と違う型を付けて、いま受理されている宣言は、リポジトリの中では ir_run.t:212 だけである。extern_c.t:50、verify_fixes.t:259、:267、:272 は標準のプレリュードの下で、いまも「プレリュードの extern … は再宣言できません」で拒否されている。typecheck_m7.t:12-14、ir_emit.t:698、extern_c_blocking.t:16、ast.t:132、repl_cmd.rs:297、kir の fixtures の源(ir_emit_009、typecheck_m7_001)は表と同じ型である(ir_emit の引数名 a、b は違うが、計画は名前を照合しない)。
- 4.3: 表にない名前の宣言(typecheck_m6.t の __open ほか、eval.t:882 の add、dictionary_passing.t:279、:360、repl.t:297、verify_fixes.t:290 の cos、pub.t:15、prim.t の __no_such)は対象にならない。bench/programs、doc/ir/examples、diktor/test/sample/stubs.kel に extern "prim" はなく、doc/sample.kel の extern はすべて "C" である。
- 4.3: 既知名の検査を extern "prim" に限っても、リンケージを替えて実装に届く道はない。--no-prelude の `extern "C" let __int32_add(x: String, y: String): String` を呼ぶと、keleut(interp)も Diktor も「未実装のプリミティブ: __int32_add」で 3 になる。`extern "prim" let sin(x: String): String` も同じく 3 である(実測)。
- 4.4、4.5: プレリュードとして Console を宣言する既存の入力は pshowpre(classes.t:419)、pmpre(resolved_names.t:11)、pconsole(ir_run.t:318)と同梱を加工した 2 個である。(String) => Unit でないのは ir_run.t:318 の (String) => Int32 だけである。Print を宣言する差し替えプレリュードは同梱を加工した 2 個だけで、どちらも (String) => Unit のままである。
- 4.4、4.5: (String) => Unit でない Console と Print を宣言するほかの入力(runtime_effects.t:95、repl.t:185、repl_cmd.rs:142)はすべて --no-prelude のユーザの宣言で、計画の検査の対象にならない。pconsole.kel と hw.kel は ir_run.t:318-325 でだけ使われている。
- 5.1: same_kind は、同じ変数どうしの場合を変数の分岐より前で真にしている(syntax.ml:495、mod.rs:833)。kind_occurs を変数の分岐に置いても、変数を自分自身と単一化する正当な場合を誤って拒否しない。
- 5.1: 循環を作って受理される入力は見つからなかった。使われないエイリアスの引数(type W[X] = Int32 への W[X[X]])を、let の引数、newtype のフィールド、エイリアスの本体、局所の let の注釈、局所の関数の引数、fn の引数、クラスのメソッドの型パラメータに置いた入力と、T[X, X](type T[F, A] = F[A])、K[Int32, X[X]] は、両方の処理系が限度の診断で拒否する(keleut は --native-stack 16m、Diktor は timeout 5。tmp-accept の k3〜k11、m1、m3、m6、m7)。effect の型パラメータ、操作の型パラメータ、インスタンスの頭部の X[X] は、構文か別の型エラーで先に拒否される。
- 5.1: 循環しない隣の形(let f[X, Y](x: W[X[Y]], y: W[Y[Int32]])、使われない型パラメータを持つ局所の let)は、いま両方の処理系が受理する。計画の検査は変数が相手に現れる場合だけを拒否するので、これらは受理のままである(コードの読みによる)。

# tests

## T1 [valid] sev=medium §4.3(変わる既存の試験 ir_run.t:212)、7.3
問題: 実装名だけを替える素直な修正では、ir_run.t:221-222 の期待出力が 1 行(exit: 0)から 2 行(実行時エラー: 未実装のプリミティブ: … と exit: 3)に増え、行数が変わる。vrules.kel の 216 行(let r: Int32 = … + __int32_neg(1))がトップレベルで実装を呼ぶためである。行が 1 つ増えると、index.tsv の ir_run.t:319、:334、:402 と known-diffs.toml の ir_run.t の line = 383、387 がずれる。加えて、ir_run.t:291 の期待出力(main/__int32_neg に渡す辞書の数 1 が…)は実装名を含むので必ず変わるが、計画はこの行を挙げていない。
訂正: 4.3 節の「変わる既存の試験は ir_run.t:212」の箇条(計画 209-212 行)を次のように直す。

- **210 行**: 「実装を呼ぶ部分は `未実装のプリミティブ` になる」の後に足す。「216 行の `let r: Int32 = … + __int32_neg(1)` はトップレベルで実装を呼ぶので、名前だけを替えると 221-222 行の期待出力が『実行時エラー: 未実装のプリミティブ: …』と『exit: 3』の 2 行になり、行が 1 つ増える【実測】。そこで 216 行を `let r(): Int32 = …` と関数にして、呼び出しを評価させない。こうすると exit: 0 の 1 行のままで、行数は変わらない【実測】。」
- **211 行**: 「宣言を替えると位置がずれうる」を次に替える。「実装名は `__int32_neg` と同じ長さ(11 文字)で、文字列の表の順序が変わらない名前にする(例: `__int32_nex`)。この名前で、216 行を関数にした版も含めて、KIR は 1468 バイトのまま、11 件の `patch_kir` の位置と結果は変わらなかった【実測】。長さの違う名前は測っていないので、選ぶなら 1 件ずつ確かめる。」
- **期待出力の項を足す**: 「変わる期待出力は ir_run.t:281(`main/__int32_neg に渡す辞書の数 1 が、受け取る数 2 と違います`)の実装名だけである。」
- **212 行**: 引用を `known-diffs.toml:527-539`(`diktor/test/ir_run.t` の line = 383、387)と `corpus/index.tsv` の ir_run.t:319、:334、:402 に直す。いまの 541-549 は corpus/ir_run/0005-hw.kel の項目で、ir_run.t の行番号を鍵にしていない。
- **461 行(8 節の危険)**: 同じ趣旨に直す。同じ長さの名前では位置は保たれ、危険なのは 216 行のトップレベルの呼び出しによる行数の増加である。
- **216 行を関数にしない場合**: 行数が 1 つ増えるものとして、7.3 節の作業(index.tsv の 3 行と known-diffs.toml の line = 383、387 を 1 つずつ送る)を M120 の表(406 行)とコミット(426 行)に入れる。

指摘の修正案にある「ir_run.t:291」は「ir_run.t:281」と読み替える。

## T2 [partial] sev=medium §4.2、7.4(M120、M121)、7.5
問題: マイルストーンの割り当てが食い違う。diktor/lib/prelude.kel の注釈を M120 で直して親のサブモジュールを進め、写しを M121 に回すと、M120 の終わりの cargo test(7.1 節の条件)で、2 つのファイルの一致を確かめる単体試験が落ちる。計画は 9 節でこの試験に触れているが、「変わる既存の試験」としても M120 の成果物としても挙げていない。
訂正: 注釈の修正と写しを M120 にそろえる(免除を外すのと同じマイルストーンで注釈を直すので、誤った注釈が残らない)。

1. 4.2 節の最後の箇条を次のように直す。「`diktor/lib/decls.ml:629-631` と `prelude.kel` の §15.2 の注釈(免除の説明、`diktor/lib/prelude.kel:76-78`)を、M120 の中で直す。`prelude.kel` を直したら、同じ M120 の中で `rustkeleut/crates/keleut-front/src/types/prelude.kel` に写す。2 つはバイト単位で同じに保つ(keleut-front の試験 `プレリュードは_diktor_のものと同じ`、`types/check.rs:546-559` が確かめる)。」
2. 7.4 の M120 の成果物に「免除の注釈の修正と `prelude.kel` の写し」を足す。M121 の「Diktor の注釈、`prelude.kel` の写し」は、「Diktor の注釈(`Console.write` と `Print.print` の照合の分)。`prelude.kel` を変えたときはその写し」に直す。
3. 7.5 の M120 で、diktor に `doc: 予約型名の免除の注釈を直す` を足し、親の `diktor: …の版に進める` の後に `rustkeleut: prelude.kel を Diktor の版に合わせる` を足す。M121 の同名の親のコミットは「M121 で `prelude.kel` を変えたときだけ」と添える。

別案として注釈の修正を M121 に回すなら、4.2 節に「注釈の修正と写しは M121 で行う(7.5 の `doc: 注釈を検査に合わせる`)。M120 では `prelude.kel` を変えない」と明記する。

## T3 [low] §4.7 の 5
問題: cram の .t からは同梱のプレリュードのファイル(diktor/lib/prelude.kel)に届かない。この項目は、いまの仕組みのままでは builtin_sig.t に書けない。
直し方: この項目を cram から外し、cargo の試験(keleut-front は PRELUDE を埋め込んでいる)と Diktor 側の別の手段にするか、test/dune の deps と kconform の runner に prelude.kel を足す変更を計画に書く。同梱のプレリュードはどの通常の実行でも同じ検査を通るので、表との一致は 4.7 の 6 と既存の全試験で確かめられる、と書き直してもよい。

### confirmed
- 1.2 節 / 観点 (a): 「型検査で再帰が深すぎます」を期待する試験のうち、循環に当たるのは rustkeleut/crates/keleut-front/tests/types.rs:185-194 だけである。diktor/test/run_exit.t:171、:178、:197 と conformance/frontend-depth/typecheck.t:18、:26、repl.t:68 は、深い式か大きい型の入力である。diktor/test、conformance、crates の tests と src、bench、コーパスを X[X] の形と相互の適用の形で探し、ほかに該当はなかった(正規表現による粗い探索)。
- 4.4 節 / 観点 (c): ir_run.t:318 の pconsole.kel を (String) => {} に替えても、ファイル名が同じなら hw.kir は 1 バイトも変わらない(cmp で一致、864 バイト)。patch_kir hw.kir 817 の位置と文面も変わらない。
- 4.3 節: 標準のプレリュードの下で既知名に違う型を付けて宣言する既存の試験(extern_c.t:50、verify_fixes.t:259、:267、:272)は、いまも「プレリュードの extern … は再宣言できません」を期待している。計画のとおり add_extern の後に照合を置けば、期待出力は変わらない。
- 9 節 / 観点 (b): 既知名に表と違う型を付けた extern "prim" の宣言で、受理を期待する試験は ir_run.t:212 だけである。ほかは表と同じ型(typecheck_m7.t:12-14、extern_c_blocking.t:16、ast.t:132、ir_emit.t:698、repl_cmd.rs:297)か、表にない名前(__no_such、__open、__read、__write、__close、cos、add、f、foo、ex1、myp)である。
- 観点 (b): --prelude で差し替えるプレリュードは、classes.t:417、resolved_names.t:8、typecheck_m7.t:150、std_names.t:69、import.t:74、verify_fixes.t:703、visibility.t:643、runtime_effects.t:101、ir_run.t:318 の 9 個である。予約型名も Print も宣言するものはなく、Console を宣言するのは ir_run.t:318 のほかは write: (String) => Unit(type Unit = {})の 2 個で、受理のままである。repl_cmd.rs:320-341 は同梱のプレリュードのコードの一部だけを置き換える。
- 4.5 節: --no-prelude でユーザが宣言する Print と Console(repl.t:185、repl_cmd.rs:142、runtime_effects.t:95、typecheck_m6.t:14-15 など)は、プレリュードの処理中ではないので照合の対象にならない。
- 1.1 節: 同梱のプレリュードの extern "prim" の宣言は 48 個である。grep の 50 件のうち 2 件は prelude.kel:195 と :210 のコメントである。
- 3.2 節、7.3 節 / 観点 (d): コーパスの番号は .t ごとに 1 から振り、ディレクトリは .t の名前である(crates/kconform/src/corpus.rs の extract_one)。新しい .t を足しても、既存の項目の番号、index.tsv の source、known-diffs の鍵はずれない。
- 観点 (d): コーパスや試験の総数を等号で比べる試験はない。件数の表明は下限だけである(n >= 16、>= 10、>= 40、>= 30、>= 15 など)。
- 3.2 節 / 観点 (e): sample.kel の blob と md5 を持つのは diktor/test/sample/README.md:18 だけである。試験が sample.kel を読むのは --dump-ast と --dump-tokens の wc -l、sed、tail、--type-check、実行、--emit-ir で、コメント 2 行の書き換えでは行数も位置も変わらない。:834 と :865 を引くのは spec_gaps.t:19(:865)だけで、diktor/lib、doc/LangSpec.md、doc/IRSpec.md、rustkeleut にはない。
- 観点 (f): prelude.kel のバイト列に依存する試験は check.rs:549 の一致の試験だけである(指摘 T2)。プレリュードの中の位置(<prelude>:行、prelude.kel:行)を期待する試験は、diktor/test、conformance、rustkeleut/crates のどこにもない。書き出す KIR は位置を持たないので、注釈の変更で KIR の fixture も変わらない。
- 6.1 節: printf の \xHH を含むコマンドの行は、tokens.t 12、errloc.t 3、verify_fixes.t 1 の 16 行で、rustkeleut/conformance にはない。この 3 つの .t を抽出元にする index.tsv の項目は 65 である。
- 1.3 節、6.2 節: cargo の試験で bash を直接起動するのは keleut-cli/tests/jit_cmd.rs:121 だけで、ほかは sh である。

# diag

## diag-1 [valid] sev=medium §4.4(および 4.5)
問題: 計画が挙げる 2 つの置き場所は、操作名の重複の検査に対して前後が逆になりうる。Diktor の「操作の型を推論した直後」は List.map の中(elab.ml:4867-4869)で、重複の検査 dup(elab.ml:4873)より前である。Rust の「decl.rs:211 の前」は、重複の検査のループ(decl.rs:197-208 付近)の後である。文字どおりに置くと、プレリュードの effect Console = { write: (Int32) => {}, write: (String) => {} } で、Diktor は新しいシグネチャの診断を、keleut-front は「操作 write が二重に宣言されています」を出す。write が 2 つあるときにどちらを照合するかも決めていない。
訂正: 4.4 節の 1 つ目の箇条書き(「置き場所は、effect 宣言の操作の型を推論した直後、Decls.set_effect_ops の前である(…)」)を次の内容に直す。

「置き場所は、全部の操作の型を推論し、操作名の重複の検査を終えた後、Decls.set_effect_ops の直前である。Diktor は elab.ml:4873 の dup e.T.ef_ops と 4874 の set_effect_ops の間、keleut-front は decl.rs:208(重複のループの終わり)と 209 の間に置く。照合は操作ごとのループの中に置かない。出来上がった ops から write を引いて照合する。したがって、矢印型でない操作の診断と、操作名の重複の診断は、新しい診断より先に出る。write が重複した宣言は重複の診断で止まるので、照合する write は高々 1 つである。」

4.5 節の「4.4 節と同じ位置で」はそのままでよい。4.4 節の位置が一意になるためである。

4.7 節の試験 1(H1)に次の 2 件を足す。
- --prelude で effect Console = { write: (Int32) => {}, write: (String) => {} } と、順序を逆にしたもの → 「操作 write が二重に宣言されています」で 1。新しい診断ではない。
- --prelude で effect Console = { write: (Int32) => {}, foo: Int32 } → 「操作 foo の型は矢印型でなければなりません」で 1。

Print にも同じ形の重複の入力を 1 件、試験 4(H4)に足すとよい。

## diag-2 [valid] sev=medium §4.1、4.4、4.5
問題: register_effect の既存の診断には位置の流儀が 2 つあり、計画はどちらにするかを決めていない。操作ごとの診断は操作の型の位置を指す(elab.ml の register_effect の前の解説「操作ごとの診断(…)は、その操作の型の位置を指す」)。宣言全体の診断は宣言の先頭を指す。4.4 節の置き場所に素の type_error / terr を書くと、宣言の先頭になり、操作ごとの診断の流儀から外れる。at_node te / Fail::TypeAt(te.meta.span) で包むかどうかを 2 つの実装で別々に決めると、列が食い違う。5.1 節は位置を書いているのに、4 節は書いていない。
訂正: 1. 4.4 節の「照合の内容」の箇条の後に 1 項を足す:
「診断の位置は、`write` の操作の型の位置にする。`register_effect` の操作ごとの診断(矢印でない型、名前の重複)と同じ流儀である。Diktor は `at_node te`、keleut-front は `Fail::TypeAt(te.meta.span, …)` で包む。例: `effect Console = { write: String }` の既存の診断は 1:27 を指す【実測】。」

2. 4.5 節の「4.4 節と同じ位置で、同じ形で照合する。」の後に足す:
「診断の位置も同じく、`print` の操作の型の位置にする。」

3. 4.3 節の置き場所の項に足す:
「診断の位置は宣言の先頭である。既存の `extern "C"` の照合(`elab.ml:6494-6495` の素の `type_error`)と同じで、包まない【実測: 2 行目、字下げ 2 の宣言で 2:3】。」

4. 4.7 節の試験 1、2、4 に「診断の行:列を期待出力に含め、2 つの処理系で一致することを確かめる」を足す(任意)。4.1 節の「同じ位置に同じ検査を置く」は、コードの置き場所の意味であることが分かるよう「同じ箇所」とするか、「診断の位置は各節に書く」と添える。

## diag-3 [valid] sev=medium §4.1(診断の文言)、4.4、4.7 の 1
問題: 文言の中の Unit は、差し替えプレリュードでは処理系が意味を決めていない名前である(計画 1.1 節「Unit … は、どちらの処理系も名前で引いていない」)。計画自身の試験(4.7 の 1、type Unit = Int32 と (String) => Unit)では、利用者が書いた綴り (String) => Unit をそのまま「でなければなりません」と告げる診断になり、原因が読み取れない。処理系の型の表示も Unit ではなく {} である。そろえる相手の C の文言 (Float64) => Float64 は、処理系が表示する型の綴りと一致している。
訂正: REPO/doc/log/261210-2-plan.md を次のように直す。

1. 4.1 節の 186-187 行の文言を、処理系の型の表示に合わせる。
   - 「プレリュードの effect Console の操作 write の型は (String) => {} でなければなりません」
   - 「プレリュードの effect Print の操作 print の型は (String) => {} でなければなりません」
   その下に 1 文を足す: 「期待する型は、処理系の型の表示と同じ {} で書く。Unit はプレリュードのエイリアスで、差し替えプレリュードでは別の型を指しうるためである。」

2. 4.4 節の 221 行に足す: 「type Unit = Int32 と (String) => Unit の組み合わせでは、診断は (String) => {} を求める。利用者の書いた綴りをそのまま求める文言にはしない。」

3. 4.5 節の 229 行、D585(441 行)、D586(442 行)、P269(499 行)の「(String) => Unit」を「(String) => {}(同梱のプレリュードでは Unit)」に改め、文言と決定の記述を一致させる。

4. 4.7 節の 1 に、期待する文言が (String) => {} であることを足す。type Unit = Int32 の場合の診断に Unit の綴りが出ないことを確かめる。

## diag-4 [low] §4.5(と 4.4 の条件の文)
問題: Print は runtime_effects に無い。4.4 節の条件をそのまま写すと Print は照合されない。4.5 節は Print の条件(何の表で名前を引くか)を書いていない。runtime_effects に Print を足す実装をすると、ハンドルの禁止(elab.ml:3159)とトップレベルの行(toplevel_effects = runtime_effects @ [Blocking]、prims.ml:253)が変わり、プレリュードの println などが型エラーになる。Rust 側も RUNTIME_EFFECTS は Console だけである。
直し方: 4.5 節に条件を書く: 「プレリュードの処理中(in_prelude)で、エフェクトの名前が Print である。runtime_effects には足さない」。照合する名前と操作の組(Console/write、Print/print)を 1 つの表にして、Diktor と keleut-front の両方に置くと書く。

## diag-5 [low] §4.4
問題: 操作の矢印型のエフェクト行を照合するかどうかを書いていない。4.3 節は「エフェクト行は照合しない」と明記している。行を付けた write はいま受理され、正しく動く。行を照合するかどうかを 2 つの実装が別々に決めると、結果が食い違う。
直し方: 4.4 節に「操作の型のエフェクト行は照合しない」を足し、4.7 の 1 の受理する入力に @ {Blocking} を付けた write を 1 件足す。

## diag-6 [low] §4.1、4.3
問題: __panic の診断で表示する型の綴りを決めていない。C の表は表示用の文字列を表に持つ(decls.ml:211-214、decls.rs:289-296)。48 個の表を 2 つの実装が別々に書くので、__panic の綴り(型パラメータの名前、[A] を付けるか)が食い違いうる。
直し方: 4.3 節に __panic の文言を 1 行足す(たとえば「extern "prim" の既知名 __panic の型は [A](String) => A でなければなりません」か、表示に合わせた「(String) => A」)。4.7 の 2 の __panic の 2 件がその文言を固定する。

### confirmed
- 4.3: 既存の extern "C" の照合は、両実装で順序と条件が同じである(ABI の検査 → pub の注釈 → add_extern → rigids → 引数 → 行 → 返り値 → 照合 → generalize)。diktor/lib/elab.ml:6455-6495 と rustkeleut/crates/keleut-front/src/types/decl.rs:1418-1474 を読んだ。add_extern は両方で照合より前にある(elab.ml:6464、decl.rs:1433)。
- 4.3: 「extern "C" の既知名 sin の型は (Float64) => Float64 でなければなりません」は、トップレベル(c1.kel:3:1)、module の中の pub extern(c2.kel:3:3、鍵は修飾しない実装名)、2 つ目のファイル(m2.kel:2:3)、--prelude のファイル(p1.kel:3:1、終了コード 1)、対話的な実行(<stdin>:2:1、<stdin>:4:12)、--repl --prelude(終了コード 1)で、Diktor と keleut の位置と文言が一致する【実測】。位置は宣言の先頭(pub を含む)である。
- 4.3: 対話的な実行で、照合が拒否した extern は add_extern の登録ごと取り消され、同じ名前を正しい型で宣言し直せる(両実装で r : Float64 = 0.0)【実測】。add_extern の後に検査を置いても登録は残らない。
- 4.3: 標準のプレリュードがあるときの extern "prim" let __int32_add(x: String): String は、両実装とも「! rd.kel:2:3: 型エラー: プレリュードの extern __int32_add は再宣言できません」、終了コード 1【実測】。文言の引用は decls.ml:176 と一致する。
- 4.3: 実装の表は ABI で選ばれる。--no-prelude で extern "C" let __int32_neg、extern "prim" let sin、extern "C" let __string_length を宣言して呼ぶと、diktor、keleut の interp と jit のすべてが「未実装のプリミティブ」で終了コード 3【実測】。extern "prim" だけを照合すれば、ABI を替えてすり抜ける道はない(wasm は測っていない)。
- 4.3: 注釈を省いた引数(extern "prim" let __string_length(x): Int32 に 5 を渡す)は、いま Diktor が 3、keleut の interp が 139 になる穴である【実測】。照合の時点(generalize の前)で引数の型は未解決の変数なので、計画の「引数のない型構成子であること」という厳密な一致で拒否できる。
- 1.1、4.3: diktor/lib/prelude.kel の extern "prim" は 48 個で、builtin.ml の prims の表の名前と対応する。keleut-front の prelude.kel は Diktor のものとバイト単位で同じである(cmp)。同梱のプレリュードは予約型名を再宣言していない(grep)。
- 4.2: 「組み込み型 Int32 は newtype で再宣言できません」「組み込み型 String は型エイリアスで再宣言できません」「組み込み型 Boolean は effect で再宣言できません」は、両実装が同じ位置(宣言の先頭。r1.kel:2:3、r2.kel:2:3、r3.kel:2:2)と同じ文言で出し、終了コードは 1【実測】。decls.rs:562、:593、:634 の行番号は正しい。
- 4.4: in_prelude に当たる条件は Rust にある(self.d.in_prelude、decls.rs:86)。check_prelude が立てて戻す(decl.rs:1530-1535、Diktor は elab.ml:6604-6608)。バッチ(check.rs:484)と対話的な実行(session.rs:245)が同じ check_prelude を通る。Prims.runtime_effects に当たるのは elab.rs:76 の RUNTIME_EFFECTS である。register_effect は両実装で同じ構造で、推論した型(elab_type と generalize の後)を同じ形で持つ(elab.ml:4862-4874、decl.rs:185-214)。
- 4.1: --prelude のファイルの型エラーは、両実装が「! FILE:行:列: 型エラー: …」と終了コード 1 で報告する【実測。p1.kel と p2.kel】。
- 5.1: Diktor の Type モジュール(syntax.ml)から type_error を呼べる。syntax.ml:109 に open Aux があり、same_kind(:491)より前である。同じモジュールが既に Aux の bug を使っている(:636)。aux.ml は Syntax に依存しない。
- 5.1: Rust の same_kind は R<bool> を返す(mod.rs:823)。呼び出し元 15 か所(unify.rs:248、:395、:447、:454、decl.rs:452、:468、elab.rs:709、:840、:917、:1006、:1108、:1338、:1408 と自分自身の再帰)はすべて ? で受ける。terr を返すだけで済み、呼び出し元の変更は要らない。
- 5.1: same_kind の呼び出し元は、両実装とも位置のない type_error / terr を同じ at_node / at の内側で出している(elab.ml:910 と elab.rs:840、elab.ml:1602 と elab.rs:1338 など)。same_kind の中から投げた位置のないエラーは、同じ場所の既存の不一致の診断と同じ位置になる。Fail::TypeAt を自分で組み立てる箇所(elab.rs と decl.rs の 12 か所)に same_kind の呼び出し元は無い。
- 5.1: 文面で分岐する述語(row_failure、clash、has_sub の呼び出し)は「occurs check」も「カインド」も調べない(elab.ml:372-374、elab.rs:88-92、decl.rs:1555-1559、elab_bind.rs:871-872)。新しい文面が既存の言い換えの分岐に入ることはない。型エラーを捨てる節と包み直す節は両実装で対応している(exhaust.ml:1057 と exhaust.rs:704、elab.ml:2806 と elab.rs:2345、elab.ml:3824、:3864 と elab_bind.rs:129、:181、elab.ml:4730、:4755 と decl.rs:35、:612)。
- 5.1: Rust の show は失敗をすべて Fail::Limit に変える(show.rs:371、:378、:385)が、show.rs は same_kind も kind_of も呼ばない。新しい型エラーが限度の診断に化ける道は show には無い。
- 引用の照合: elab.ml:6495 の文言、unify.ml:202 と unify.rs:107 の「occurs check に失敗しました(無限型が発生します)」、「型検査で再帰が深すぎます(スタックオーバーフロー)」(elab.ml:7027、check.rs:270)、syntax.ml:496-497、mod.rs:834-841、guard() の mod.rs:824、:849、:866、decls.ml:211、decl.rs:211 は、計画の記述と一致する。

# kind

## kind-1 [valid] sev=medium §5.4(最初に確かめること の 2 点目)、5.1、5.5 の 1 と 2
問題: 型エイリアスではこの推論が成り立たない。エイリアスの本体は、既定化の前には試しの精緻化でしか読まれない。正式な検査はパス 2 にあり、既定化の後である。循環のエラーを捨てた後、パラメータのカインドは既定化で Type → Type などに決まり、パス 2 は occurs check ではなく通常の不一致を報告する。5.5 の「型エイリアス」と値域の側の 4 件目(type T[F, G] = (T[F[G], G], Int32))は、新しい文言にならない。5.4 の「見込みと違ったら実装を止めて検査の置き場所を見直す」に必ず当たる。
訂正: **5.4「最初に確かめること」の 2 点目**

次の文に置き換える。

「試しの精緻化(`speculate_newtype`、`speculate_alias`)は型エラーを捨てる。newtype では、その後のパス 1b(`register_newtype`)が既定化の前に同じ本体を読み、同じ箇所で同じエラーを投げる見込みである。型エイリアスの本体は、既定化の前には試しの精緻化でしか読まれない(`elab.ml:6135`、`:6220`、`decl.rs:1057`、`:1112`)。正式な検査はパス 2(`elab.ml:6374-6380`)で、既定化(`:6267`、`decl.rs:1147`)の後である。そのため、型エイリアスの循環は occurs check の文言にならない。`drop_arrows` が決めた a → b が既定化で Type → Type になり、パス 2 が通常の不一致(`型引数のカインドが一致しません: Type を期待しましたが … は [_] Type です`、値域の側は `型エイリアス T の型引数のカインドが一致しません: [_] Type を期待しましたが … は Type です`)を位置付きで報告する見込みである【推論、代理の入力 `type A[X[_]] = X[X]` と `type T[F[_], G] = (T[F[G], G], Int32)` で両実装の一致を実測】。newtype でも、試しの精緻化と 1b の間に別の宣言がカインドを決めると、報告が通常の不一致に変わりうる。」

**5.4 の末尾**

「どれかが見込みと違ったら…」の「見込み」に、型エイリアスの通常の不一致を含めることを書く。実装を止める条件に当たらないようにするためである。

**5.1**

- 文言の項目に 1 文足す: 「型エイリアスの本体の循環は、この文言ではなく、既定化の後の通常のカインドの不一致として報告される(5.4)。」
- 「診断は、位置のない限度の行から、位置の付いた型エラーに変わる」は、そのままでよい。

**5.5**

- 1 の「型エイリアス」と、2 のうち `type T[F, G] = (T[F[G], G], Int32)` には、期待する診断が通常の不一致であることを明記する。
- 5 の「試しの精緻化と 1b の間に…」とは別の件として数える。

**8 節(裁定)**

D589 の中か新しい番号で、次のどちらかを決める。
- (a) 型エイリアスでは通常の不一致で受け入れる。実装の追加はない。位置付きの型エラーで終了コード 1 であり、両実装は一致する。
- (b) 型エイリアスにも occurs check の診断を出す。たとえば `speculate_alias` が循環のエラーだけを記録し、既定化の前に報告する。両実装に同じ変更が要る。

(a) を採るなら、5.3 の LangSpec の文「型エラーである」は変えなくてよい。

## kind-3 [valid] sev=medium §5.2
問題: guard() はスタックの残りが下端を割ったときにだけ失敗する。循環を検出しない。既定のスタックでは、約 8 GiB を使ってから止まる。8 GiB を使わずに止まるのは、ループで数える codomain_is_row の 2^24 回の上限だけである。検査に漏れがあれば、既定のスタックの keleut は 1 プロセスあたり約 8 GiB を使う。5.4 と 7.2 の安全の前提(漏れても軽い)にならない。
訂正: doc/log/261210-2-plan.md の次の箇所を直す。

1. 5.2 節(278 行目)の 2 文目「届かないコードになるが、検査に漏れがあったときに 8 GiB を使わずに止まる。」を、次に置き換える。
「届かないコードになる。検査に漏れがあったとき、guard() はスタックを使い切った時点で、SIGSEGV ではなく処理系の限度の診断で止める。循環は検出しないので、既定のスタックでは約 8 GiB を使ってから止まる(--native-stack 16m で約 43 MB、256m で約 287 MB と、スタックの大きさに比例する【実測】。8 GiB での値は外挿である)。8 GiB を使わずに止まるのは、ループで数える codomain_is_row の 2^24 回の上限だけである。」

2. 9 節の D590(446 行目)の理由「検査に漏れがあったときの防御になる」を、「検査に漏れがあったとき、SIGSEGV や無限ループにせず限度の診断で止める。メモリの使用は抑えない」に直す。

3. 5.4 節の手順 5 と 6 に、次の条件を足す。「手順 4 で、循環の入力(定義域の側と値域の側の両方)が --native-stack 16m で新しい型エラーになることを確かめてから進む。限度の診断が出たら検査に漏れがあり、既定のスタックでは 1 プロセスあたり約 8 GiB を使うので、.t への追加と kconform の並列実行に進まない。」7.2 節が「漏れても軽い」ことを前提にしている文があれば、同じ条件に合わせる。

4. 漏れへの備えを強めるかどうかは、計画で決める。案は、same_kind、default_kind、kind_arity の再帰に深さか回数の上限を置き、超えたら Fail::Limit にすることである。置かないなら、D590 に「メモリの上限は置かない」と明記する。

## kind-4 [valid] sev=medium §7.1、7.2(固有の条件 1 点目)、7.4、5.4 の手順 5 と 6
問題: M117 と M118 は M119 より前にあり、7.1 節の cargo test を直す前の keleut-front で走らせる。そこには types.rs:185 の試験が入っていて、既定の 8 GiB のスタックで循環をたどる。マイルストーンごとに 2 回(既定の構成と --no-default-features)走る。計画 1.2 節はこの試験がレビューの SIGKILL の原因だと推論しているのに、7.2 節の条件の例外として扱っていない。また 5.4 節は手順 5 で試験を走らせ、手順 6 で types.rs を直す順なので、手順 5 に cargo test を含めるとこの試験が失敗する。
訂正: 直すのは 7.2 節、5.4 節、1.2 節の 3 か所である。マイルストーンの順序(7.4 節)は変えない。

**7.2 節「本計画に固有の条件」の 1 点目**
次のどちらかに書き換える。7.2 節の規則を文面どおり守れるのは案 A だけである。

- **案 A(推奨)**: 次の文を足し、7.5 節の M117 の先頭に親のコミット `test: 循環したカインドの試験を 16 MiB のスタックで走らせる` を足す。
  - 「既存の `rustkeleut/crates/keleut-front/tests/types.rs:185-194` は、既定の 8 GiB のスタックで循環をたどり、約 8 GiB を数秒使う。M117 の最初のコミットで、この試験だけを `check_limits(DEFAULT_MAX_NEST, Some(16 << 20))` で走らせる形に直す。期待出力は変わらない。」
  - `check()` は共有の補助関数なので、スタックを指定する変種を足す。
  - release ビルドの 16m では同じ限度の行になることを測った。`cargo test` の debug ビルドで 16 MiB が下限(`MIN_CHECK_NEST`)を満たすかは未確認である。満たさなければ 64 MiB などにする。
- **案 B**: 例外として明記する。
  - 「例外: 既存の `types.rs:185-194` は、M119 の手順 3 で直すまで、`cargo test` のたびに既定のスタックで走り、約 8 GiB を数秒使う(構成ごとに 1 回)。M117、M118 と、M119 の手順 3 までは、`cargo test` と同時に kconform などの重い処理を走らせない。」

**5.4 節の手順**
手順 6 を手順 3 に移す。

- 手順 3: 「keleut-front の `same_kind` を直し、同じ作業で `tests/types.rs:185-194` を新しい診断を期待する形に直し(5.5 節の値域の側の 1 件もここで足す)、`cargo build --release` する。」
- 手順 5: 「ここで初めて、循環の入力を `.t` に足し、コーパスを抽出し、試験(`cargo test` を含む)を走らせる。」
- 手順 6 は削る。

**1.2 節の 4 項目め**
末尾に 1 文足す: 「この試験は、直すまで 7.1 節の `cargo test` のたびに走る(7.2 節)。」

## kind-5 [valid] sev=medium §5.4 の手順 2、4、5
問題: 手順 2 と 4 が確かめるのは 1〜2 個の入力だけで、5.5 の残りの十数個(エイリアス、クラスとインスタンスのメソッド、extern、局所の let、module、対話的な実行、値域の側の残り 3 件)は、手順 5 で初めて走る。そこには保護がない。dune の cram には時間の上限がなく、Diktor に漏れがあれば dune runtest が終わらない。kconform は --native-stack を足さず、上限は .t あたり 600 秒である。keleut に漏れがあれば、6 並列(ka と kr-ka は 8 回実行)で 1 プロセスあたり約 8 GiB を使う。cargo test のコーパスの試験も既定のスタックで走る。
訂正: 5.4 の手順を次のように直す。

1. 手順 4 の後に手順を 1 つ足し、以降の番号を繰り下げる: 「5. 5.5 節の 1〜5 の入力を全部、1 つずつ確かめる。新しい Diktor には `timeout 20` を付けて `--type-check` で渡す。新しい `keleut` には `timeout 20` と `--native-stack 16m` を付けて `keleut check` で渡す(対話的な実行の入力は `diktor --repl` と `keleut repl --native-stack 16m` に渡す)。どの入力も、時間切れ(124)にならず、限度の行(`処理系の限度`)を出さず、位置の付いた型エラーで終わり、2 つの実装の出力が一致することを確かめる。1 つでも外れたら `.t` に足さず、下の『見込みと違ったら』の扱いに従う。」

2. いまの手順 5 を「6. 手順 5 が全部通ってから初めて、循環の入力を `.t` に足し、コーパスを抽出し、試験を走らせる。」に改め、いまの手順 6 を 7 にする。

3. 5.4 の冒頭の段落に理由を 1 文足す: 「dune の cram には時間の上限がなく、kconform は `--native-stack` を足さず、上限は `.t` 1 ファイルあたり 600 秒なので、試験として走らせる段階には保護がない。」

4. 7.2 の固有の条件に 1 項足す: 「循環するカインドの入力は、直した後も、5.4 節の手順 5 で 1 つずつ確かめるまで、dune runtest、kconform、cargo test のコーパスの試験に入れない。」

9 節の「ホストが落ちる」の項は 7.2 を参照しているので、そのままでよい。

## kind-2 [low] §5.4(最初に確かめること の 2 点目)、9 節「診断が 2 つの実装で一致しない」
問題: 型エラーを捨てる箇所がもう 1 つある。パス 1c の signature_of_binding は、完全に注釈された let のシグネチャの型エラーを捨てて None を返す。直した後は循環のエラーもここで捨てられ、その束縛を前方参照する束縛が先に `未束縛の変数` を報告する。循環を書いた宣言の位置の occurs check にはならない。両実装は同じ結果になる見込みだが、計画はこの経路を挙げておらず、5.5 にこの形の試験もない。
直し方: 5.4 と 9 節に signature_of_binding を 3 つ目の経路として書き、5.5 に「@ を書いた完全な注釈の let を前方参照する形」を 1 件足す。

## kind-6 [low] §1.2 の 4 点目、9 節
問題: 調査の根拠は、同じ名前の自己適用(X[X])の grep と、限度の文言の grep である。相互の適用や別の宣言を経由する形は grep で探せない。循環を作った後に別の型エラーで拒否されている既存の試験があれば、報告が occurs check に変わる。そういう入力が実在することは kind-2 の e7、e8 と、インスタンスの束縛子の例で確かめた。既存の .t とコーパスにそれが無いことは、構築できないので確かめられなかった。
直し方: M119 の受け入れに「既存の .t と期待出力で変わったものを全部挙げ、循環によるものかを見る」を足す。変わったら 7.3 節の行番号の規則に従う。

### confirmed
- 1.2 / 5.1: カインド変数のリンクを書くのは両実装とも 4 か所だけである(Diktor: syntax.ml:481 の経路の圧縮、:497 の same_kind、:504 の default_kind、unify.ml:105 の drop_arrows。Rust: mod.rs:793、:835 と :839、:853、unify.rs:48)。k_link と set_klink、kinds[..] への代入を grep して確かめた。循環を作れるのは same_kind の変数の分岐だけである。
- 5.1: Rust の same_kind は変数の分岐が 2 つに分かれている(mod.rs:834-837 と :838-841)。Diktor は or パターン 1 つ(syntax.ml:496-497)で、変数どうしのときは両実装とも左を右にリンクする。
- 5.1: syntax.ml は 109 行で open Aux しており、type_error(aux.ml:96)を Type モジュールの中の same_kind から呼べる。
- 1.2: 値域の側の 4 入力で、いまの Diktor は timeout 5 で 124 になる(再現した)。keleut は --native-stack 16m で限度の診断を出す。
- 5 節: 値域の側の入力 `let f[X, Y, Z](p: Z[X], q: Z[X[Y]])` と `newtype Q[F, G] = MkQ(Q[F[G], G])` は、コードを追うと same_kind の変数の分岐(elab.ml:910、:1250 経由)で ρ を (a → ρ) にリンクして循環を作る。default_kind と codomain だけで循環ができる道はない。
- 5.4: speculate_newtype と speculate_alias は、どちらの実装でもカインドの状態を巻き戻さない(elab.ml:4721-4755、decl.rs:85-118)。trail を使うのは対話的な実行の with_undo と probe だけである(driver.ml:1361、:1427)。drop_arrows が決めたリンクは残る。
- 5.4 / 調査 8.4: 検査の中の kind_repr の経路の圧縮が trail に記録されても害はない。Diktor の undo は新しい順に元へ戻し(driver.ml:1367)、Rust の kind_trail も rollback で戻す(session.rs:978)。
- 調査 4 節: unify.ml:438 と :509 は、same_kind が偽を返すといまも直ちに type_error を投げる。same_kind の中から投げても、単一化の途中の状態に新しい種類は生じない。bind はリンクを張る前に same_kind を呼ぶ。
- 調査 4 節: unify.ml:613、:618 と exhaust.ml:1057(settle_empty)、driver.ml:1398(probe の Show)は、相手が KRow か KStar の定数なので、検査は失敗しない。
- Type_error を捕まえて別の処理へ進む箇所(elab.ml:2806 の fallback、exhaust.ml:1057、driver.ml:1398)は、定数のカインドとの照合しか通らない。それ以外の捕捉(elab.ml:2238、:2474、:2702、:2775、:3824、:4387、:5822、unify.ml:897、:997)は文言を足して投げ直すだけである。
- 新しい文言 `カインドの occurs check に失敗しました(無限カインドが発生します)` は、文言で分岐する row_failure(elab.ml:372)、escape_failure(:383)、clash(:4342)のどれにも当たらない。
- Rust の same_kind の呼び出し元 14 か所は、すべて ? で失敗を伝える。握りつぶす箇所は Diktor と対応している(decl.rs:33 の swallow、:612、elab.rs:2345、exhaust.rs:704、session.rs:643)。
- 5.5 の 6: `newtype N[X, Y] = MkN(X[Y[X]])` は両実装が受理し、`newtype H[F[_]] = MkH(F[F])` は両実装が `1:23` の通常の不一致を出す(実測)。前者は検査を入れても変数が相手に現れない。
- 5.5 の 3: 対話的な実行は、いまも循環の入力の後で続く入力を処理する(両実装で実測)。
- 5.1: いま受理されていて拒否に変わる入力は見つからなかった。インスタンスの束縛子、本体の中の注釈、エイリアスの経由、別のエラーとの組み合わせを 20 件ほど試し、受理される循環は 0 件だった。
- 5.2: guard() の位置 mod.rs:824、:849、:866 と、codomain_is_row の上限 decl.rs:1226 は記述どおりである。
- 1.2 / 5.4: types.rs の check は check_limits(DEFAULT_MAX_NEST, None) で、既定の 8 GiB のスタックを使う(types.rs:116、check.rs:109)。keleut の最大 RSS はスタックの大きさに比例する(16m、64m、256m で実測)。

# shell

## shell-1 [valid] sev=high §6.4 / 11 節 P272
問題: この機械は Arch Linux で、apt も dpkg も無い。計画の書く取得手順はそのままでは実行できない。Arch の dash パッケージは glibc のほかに libedit に依存するので「dash 単体で動く」とも言えない(ただし libedit はこの機械に入っている)。
訂正: 1. 502 行(11 節 P272)の括弧書きを直す。
現: 「dash の実行ファイルをホームの下に取得してよいか(`apt download dash` と `dpkg -x`。システムには入れない)。ネットワークを使う」
案: 「dash の実行ファイルをホームの下に取得してよいか(この機械は Arch Linux で apt も dpkg もないので、Arch のパッケージ dash-0.5.13.4-1-x86_64.pkg.tar.zst を `curl` で取得し、`bsdtar -x` でホームの下のディレクトリに展開する。`pacman -S` は使わず、システムには入れない。このパッケージは glibc のほかに libedit に依存するが、/usr/lib/libedit.so.0 は既に入っている)。ネットワークを使う」

2. 347 行(6.4 節の 1 項目め)に取得手順を足す。
案: 「P272 で許可を得たら、Arch のパッケージを `curl` で取得して `bsdtar` で展開し、dash の実行ファイル(usr/bin/dash)をホームの下に置く(システムには入れない。`pacman -S` は使わない)。この dash は libedit.so.0 を動的にリンクするので、置いたあと `ldd` で解決を確かめる。」以下の `sh` のリンクと PATH の文はそのままでよい。

3. 任意。Debian の .deb を使う案を残すなら、取得は `curl`、展開は `ar x` と `tar`(または `bsdtar`)と書く。`apt download` と `dpkg -x` は書かない。

4. 451 行(D595)と 36 行は取得の道具に触れていないので直さなくてよい。

## shell-2 [valid] sev=medium §6.4
問題: `#!/bin/sh` で始まるスクリプトはカーネルが /bin/sh(この機械では bash)で起動するので、PATH の差し替えが効かない。該当するのは `DIR/run`、kconform の shim、selfcheck の偽の diktor と keleut である。特に `DIR/run` は、6.4 節が dash で確かめる対象に挙げ、6.5 節が AGENTS.md:40 の「not with dash」を改める根拠にするのに、この方法では bash で走る。
訂正: doc/log/261210-2-plan.md の次の 4 か所を直す。

1. 6.4 節の 1 項目め(347 行)。「dune の cram も kconform も PATH の `sh` を使うので、これで dash の下の結果が得られる。」を次に改める。
「dune の cram と kconform の runner(`runner.rs:215`)、keleut-cli の試験の `Command::new("sh")` は PATH の `sh` を使うので、`.t` のコマンド行と `sh -c` に渡す文字列は dash で走る。ただし `#!/bin/sh` で始まるスクリプトは、カーネルが `/bin/sh`(この機械では bash)で起動するので、PATH の差し替えが効かない。該当するのは、`keleut build` が書く `DIR/run`(`keleut-wasm/src/launch.rs:91`)、kconform の shim(`kconform/src/shim.rs:130`)、自己検査の偽の diktor と keleut(`kconform/tests/selfcheck.rs:31`、256)である。」

2. 6.4 節の 2 項目め(348 行)。`DIR/run` の確かめ方を明示する。
「`keleut build` が書く `DIR/run` は、`dash DIR/run` と明示して起動して確かめる。標準出力を閉じた場合(`dash DIR/run >&-`: 書くプログラムは 74、書かないプログラムは 0、出力の前の実行時エラーは 3)と、開いた場合の両方を、`keleut run --backend wasm` の結果と比べる。`wasm_cmd.rs:256` の `sh_out("'{run}' >&-")` は、PATH を差し替えても `DIR/run` の本体を bash で走らせるので、この確認の代わりにならない。」
同じ項目に次を足す。
「shim と偽の diktor、keleut は、PATH の差し替えでは bash のままである。dash で確かめるなら、シバンを dash の絶対パスに書き換えた写しを `dash` で直接走らせて確かめる(リポジトリのファイルは変えない)。確かめなければ、記録に『shim と偽のスクリプトは bash でだけ確かめた』と書く。」

3. 6.5 節(355 行)。「dash で `DIR/run` を確かめたら」を「6.4 節のとおり `dash DIR/run` で、標準出力を閉じた場合と開いた場合を確かめたら」に改める。PATH の差し替えだけの結果を、「not with dash」を改める根拠にしない。

4. D595 の行(451 行)。決定の文に「`#!/bin/sh` のスクリプト(`DIR/run`、shim、偽の diktor と keleut)にはこの方法が効かないので、`dash` で明示して起動する」を足す。

## shell-3 [valid] sev=medium §6.4
問題: dune は cram の動作の digest に PATH も `sh` の実体も入れない。M118 の受け入れで bash の下の `dune runtest` が通った後に PATH だけを替えて `dune runtest` を走らせると、cram は再実行されず、何も走らないまま成功する。計画に `--force` や `_build` の消去の記述は無い(`force` の grep は 0 件)。dash で走らせていないのに「dash で確かめた」と記録するおそれがある。
訂正: 6.4 節を次のように直す。

1. 347 行の末尾「dune の cram も kconform も PATH の `sh` を使うので、これで dash の下の結果が得られる。」に、次の文を足す。「ただし dune は cram の再実行の判定に PATH も `sh` の実体も入れない(`diktor/test/dune` が依存に挙げる環境変数は `DIKTOR_VIA_IR` だけである)。bash の下で通った後に PATH だけを替えた `dune runtest` は、何も走らせずに成功する。」

2. 348 行の「確かめるもの: `dune runtest`、…」の `dune runtest` を「`dune runtest --force`(PATH を替えた後は必ず `--force` を付ける)」に改める。

3. 同じ節に、dash で走ったことを確かめる手順を足す。例: 「dash の下で cram が実際に走ったことを確かめるために、直した 16 行のうち dash で偶然通らない 1 行を、作業ツリーで一時的に `\xHH` に戻して `dune runtest --force` が落ちることを見てから、元に戻す(コミットしない)。この結果も実施記録に書く。」

4. 必要なら D595 の表の行(451 行)にも「dune は `--force` で走らせる」を足す。

## shell-4 [valid] sev=medium §6.2
問題: 3 つ目のコマンド `cd /nonexistent_dir_xyz` は組み込みコマンドの誤りである。dash は組み込みの誤りに `<arg0>: N: cd: can't cd to ...` の形の接頭辞を付け、コマンド名の位置に K.sh ではなく `cd` が入る。util.rs の dash 用の照合は `<parent>: N: <command のスクリプト>: ` の形だけを除くので、`main.sh: N: ` が出力に残る。dune の sanitize も同じ形だけを除くので「dune と同じ」は保たれるが、計画の性質 1 は dash で成り立たない見込みである。util.rs の単体試験にある dash の例は `not found` の形だけ、runner.rs:452 は `cannot create` の形だけで、組み込みの誤りの形は試験に無い。
訂正: doc/log/261210-2-plan.md の 6.2 節を次のように直す。

1. 334 行目「ほかの `sh` のとき」の文を、次に置き換える。
「ほかの `sh` のとき: シェルに依らない性質だけを確かめる。どの出力行にも `K.sh` のパス(meta ディレクトリの `0.sh` など)が残っていないこと、失敗する 3 つのコマンド(`nosuchcmd_xyz`、リダイレクトの失敗、`cd`)がどれも 0 でない終了コードの行を持つことである。`main.sh:` が残らないことは性質にしない。組み込みコマンド(`cd`)の誤りでは、dash はコマンド名の位置に `K.sh` でなく組み込みの名前を入れると見込まれる【推論。dash は未確認】。その行は `util.rs:141-146` の照合にも dune の `cram_exec.ml:246-257` にも当たらず、`main.sh: N: ` が残る。dune も同じく残すので、kconform の除去は変えない。」

2. 336 行目を、次のように範囲を限る。
「dash の接頭辞の除去のうち `<main.sh>: N: <K.sh>: ` の形は、`util.rs:194-206` の単体試験(`not found` の形)と `runner.rs:452`(`cannot create` の形)が確かめている。組み込みの誤りの形は試験に無い。」

3. 6.4 節(349 行目の近く)の確かめるものに、次を足す。
「dash での `cd` の失敗の文言と接頭辞の形を実測し、dune の cram の出力と kconform の出力が一致することを確かめる。実測した形に合わせて、6.2 節の性質を強められるなら強める。」

## shell-5 [low] §6.4
問題: 6.2 節で `sh` にそろえる jit_cmd.rs:121 と、`sh -c` で `ulimit -v`、`>&-`、`<&-`、`trap ''` を使う keleut-cli の試験(run_cmd、kir_cmd、oom_cmd、repl_cmd、emit_kir_cmd、wasm_cmd)は、この一覧のどれでも dash の下で走らない。survey が dash で落ちると推測した `runtest-via-ir`(via_ir_run.py:256 は PATH の `sh`)も一覧に無い。レビュー 4.2 が dash で落ちたと書く資源上限の 2 件は keleut-cli の試験である。
直し方: 6.4 節の一覧に `cargo test -p keleut-cli`(少なくとも jit_cmd と `sh -c` を使う試験)と `dune build @runtest-via-ir --force` を足す。

## shell-6 [low] §1.3 / 6.5
問題: シェルの機能としては 3 種で正しい(自分の走査でも同じ)。しかし `.t` は POSIX の外の外部コマンドとオプションにも依存しており、survey 2.1 の一覧(`grep -boa`、`head -c`、`dd`、`od`、`seq`、`timeout`、`python3`、…)にも漏れがある。6.5 節の文のままでは、「POSIX の sh と bash と ulimit -v があれば走る」と読める。
直し方: 6.5 節の文書に、GNU の coreutils、sed、grep と python3 を前提にすることを 1 文足す。1.3 節の「3 種だけ」は「シェルの機能では」と限定する。

## shell-7 [low] §6.3
問題: survey 2.1 の一覧は lexerr.t:13、string_bytes.t:23、39 を挙げるが、lexerr.t:13 は `\\U0011`(大文字)で、小文字の `\\u` を持つのは lexerr.t:9(`\\u12`)である。`\u` を大文字と小文字を区別せずに見れば 4 行、区別すれば lexerr.t:9、string_bytes.t:23、39 の 3 行で、一覧の行番号が実物と合わない。一覧のとおりに例外を行番号で書くと誤る。
直し方: 例外を行番号の一覧で持たず、`\\` を先に 1 組として読み飛ばす作りにすると書く(これで `\\u` の行は当たらない)。`$'` は ir_emit.t:932 の 1 行だけを通す。

### confirmed
- 1.3 節: `.t` は 95 個、コマンドは 3,821 個である(自分の走査で同じ数)。
- 1.3 節: `printf` の `\xHH` は 16 行、53 箇所で、tokens.t の 12 行、errloc.t の 3 行、verify_fixes.t:343 である。rustkeleut/conformance には無い。
- 1.3 節: シェルの機能で POSIX の外のものは、`\xHH`、`bash -c` と PIPESTATUS(verify_fixes.t:683)、`ulimit -v`(gc.t:36、52、115、oom/shape.t:31)の 3 種だけである。`[[`、`[ a == b ]`、`$'...'`、`<<<`、プロセス置換、`&>`、`|&`、local、source、function、declare、pushd、pipefail、連番のブレース、チルダ、`cd -`、`$RANDOM`、`${v//}` や `${v:n}`、trap、kill、wait、exec、read、`ulimit -s/-n`、バッククォートは 0 件。
- dash との差が知られた点に当たる行は無い: `echo -n`、`echo -e` は 0 件、`echo` の引数にバックスラッシュを含む行は 0 件(254 行を確認。変数を含む引数もバックスラッシュを運ばない)、`printf` の `%b`、`%q`、`\e`、`\c`、`\u` は 0 件(`%` の指定は `%%`、`%d`、`%0510d` だけ)、関数の呼び出しに付けた `VAR=値` は 0 件。
- ヒアドキュメントの開始はすべて引用符付き(`<<'EOF'` 444、`<<'EOF2'` 71、`<<'KEL'` 713)で、本体はシェルが展開しない。
- 期待出力の終了コードは 1、2、3、4、64、65、74 だけで、126 以上は無い。`>&-` 7 行と `<&-` 1 行はどれも diktor か keleut(外部コマンド)に付いている。
- 6.1 節: survey 4.3 節の 16 行は、元の行と出力先のファイル名が同じで、書式を POSIX の規則(3 桁の 8 進)で読んだバイト列が、元の行の `\xHH` を読んだバイト列、および bash の printf の実際の出力と 16 行とも一致する(python で計算)。8 進の直後に数字が続く行は無い。
- 6.1 節: corpus/index.tsv の tokens.t、verify_fixes.t、errloc.t の項目は 65 個である。行数を変えない書き換えなので行番号はずれない。
- 6.2 節: bash 以外のときに実際の出力を得る手段はある。`kconform expect --promote` が実際の結果で `.t` を書き直す(main.rs:904-918)ので、試験はそれを読める。
- 6.2 節: util.rs:194-206 の単体試験は、bash の形 `K.sh: line N: ` と dash の形 `main.sh: N: K.sh: ` の除去を確かめている(dash の例は `not found` の形だけ)。
- 6.2 節: 「3 つのコマンドがどれも 0 でない終了コードの行を持つ」は、存在しないコマンド、作れないリダイレクト、cd の失敗のどれもシェルによらず 0 以外になるので、性質として妥当である(dash での値は未実測)。
- 6.3 節: 検査は誤検出なく書ける。`\\` を先に 1 組として読み飛ばせば、16 進の 16 行のほかに当たるのは ir_emit.t:932 の `$'`(grep のパターンの末尾)の 1 行だけである。
- 6.4 節: kconform の runner(runner.rs:215)は `Command::new("sh")` で、PATH は shim のディレクトリの後に元の PATH から diktor か keleut を持つディレクトリを除いたもの(filter_path、runner.rs:143-154)である。`sh` だけを持つディレクトリは残るので、PATH の先頭の `sh` が使われる。
- 6.4 節: dune 3.21.1 の cram は PATH から `sh` を探す(cram_exec.ml:440-445)。via_ir_run.py:256 も `subprocess.run(["sh", main])` で、PATH の `sh` を使う。
- 6.2 節 / (6): jit_cmd.rs:121 の中身は `ulimit -v 524288; exec '<bin>' run ... gres.kir` だけで、bash 固有の機能は無い。run_cmd.rs:218 などの `sh -c` と同じ形なので、`sh` にそろえて問題ない(dash の `ulimit -v` は計画が推論と明示している)。
- 1.3 節: `bash` を直接起動する試験は jit_cmd.rs:121 だけである(crates の tests と src、diktor/test の .py を grep)。

# small

## small-1 [valid] sev=medium §3.2 節(865 行の文案)、8 節 D597、11 節 P274
問題: 「するしかなく」が実測と食い違う。非公開の newtype を pub newtype のフィールドに包む形でも、外からは内側の表現を開けず、表示には公開した名前(M.Pub)が出る。pub のエイリアスは唯一の手段ではなく、「表示には元の型名が出る」もエイリアスの場合に限った話である。
訂正: doc/log/261210-2-plan.md の 3.2 節、165 行の文案(sample.kel の 865 行)から「するしかなく」の断定を外す。1 行のまま、行数は変えない。例:

865: // TODO: newtype の表現を隠す専用の構文。いまは非公開の newtype を pub のエイリアスで公開できるが、表示には元の型名が出る。

包む形にも触れるなら、次の文にする:

865: // TODO: newtype の表現を隠す専用の構文。いまは非公開の newtype を、pub のエイリアスで公開する(表示には元の型名が出る)か、pub newtype で包むしかない。

どちらでも TODO は 12 件のままで、spec_gaps.t の記述は変わらない。

D597(453 行)と P274(504 行)の修正は任意である。直すなら、P274 の問いに「非公開の newtype を pub newtype で包む形でも隠せる(実測: 42、w : M.Pub、外での P は拒否)。865 行は唯一の手段とは書かない」を足す。

包む形を sample.kel に書く場合は、3.2 節の visibility_alias.t の試験に次の 2 件を足す: d1.kel の形(42、終了 0)と、外で P を書く形(診断、終了 1)。

## small-2 [low] §1.4 節の最後の項目、2.2 節「LangSpec:12 の優先順位の規則の変更」
問題: LangSpec:12 の文は選択肢を 2 つ書いており、sample.kel を直すことも規則の中にある。計画の読みは後半を落としている。sample.kel を直す決定は規則の例外ではないので、2.2 節で「規則を変えない」と断る必要も、規則と緊張する前提も成り立たない。
直し方: 1.4 節を「LangSpec:12 は、LangSpec と処理系を直すか sample.kel を直すかのどちらかで解消すると定める。本計画は後者を採る」に直す。

## small-3 [low] §3.2 節(visibility.t:595-596 の項目)
問題: 596 行は、その 1 文と末尾の「:」だけでできている。文を除くと行が空になるか消えるので、「除く」と「行数は変えない」は置き換える文がなければ両立しない。sample.kel の 2 行には文案があるのに、ここには無い。visibility.t の行番号は corpus/index.tsv の鍵である。
直し方: 596 行を置き換える文を計画に書く(例: 「型名だけを公開する構文はない。pub のエイリアスを使う例は visibility_alias.t にある:」)。2 行のまま直すことを明記する。

## small-4 [low] §3.2 節(865 行の文案)
問題: sample.kel の 14 節の TODO は、現在の状態を「現状は/現状の」で書く。「いま」を現在の意味で使う行は sample.kel に 1 つもない。文案は周りの注釈の言い回しと合わない。
直し方: 「いまは」を「現状は」にする。

## small-5 [low] §3.2 節(865 行の文案)、11 節 P274
問題: 元の 865 行は「パッケージ内で隠す手段」で、パッケージという単位に触れている。文案はこの語を落とすが、計画はそのことを書かず、P274 の問いにも入っていない。調査の報告は所有者に問う点として挙げていた。TODO の範囲を狭める変更が、問いを経ずに入る。
直し方: P274 に「『パッケージ内』の語を落としてよいか」を足すか、3.2 節に落とす理由(LangSpec にパッケージの単位がない)を書く。

## small-6 [low] §8 節 D596 の理由、2.3 節「diktor.opam の条件を 5.3 未満に狭める案」
問題: 0 節の 10 と 3.1 節は、P273 の許可がなければ「5.3 で動く」とは書かず、別の理由(新しい警告、sedlex、menhir)で落ちる可能性を残すと書く。D596 の理由は、確かめていない「5.3 以降でも使える」を断定しており、同じ計画の中で約束の強さが食い違う。版の条件(>= 5.2、上限なし)を変えないので、確かめないまま 5.3 以降を条件に含め続けることにもなる。
直し方: D596 の理由を「2 字句の変更で済み、予約語との衝突がなくなる(5.3 でのビルドは P273 で確かめる)」に直す。

## small-7 [low] §3.2 節「TODO の件数は 12 件のままである。diktor/test/spec_gaps.t:12、:19 の記述は変えずに済む」
問題: 件数と行番号(:865)は合ったままだが、spec_gaps.t:19 は TODO を「newtype の表現を隠す手段」と呼び、ブロックがないと書く。文案の後は TODO は「専用の構文」に狭まり、表現を隠す手段そのものは visibility_alias.t が固定する。834 行と visibility.t:596 で直す「手段がない」という読みが、spec_gaps.t:19 に残る。
直し方: spec_gaps.t:19 を、行数を変えずに「newtype の表現を隠す専用の構文(:865)」に直すことを 3.2 節に足す。直さないなら理由を書く。

## small-8 [low] §3.2 節の同期の手順、7.1 節「push はしない」
問題: 手順と順序は README と合う。ただし README に書く親の版は push されていないコミットの番号になる。commit.md は後からの rebase や squash を認めており、過去にトレイラの付け直しで番号が変わったことがある。親のコミットを後で書き換えると、README の版が指す先がなくなる(blob と md5 の照合は残る)。計画はこの制約を書いていない。
直し方: 9 節のリスクか 3.2 節に「README に書いた親のコミットは書き換えない。書き換えたら README の版を直す」を足す。

### confirmed
- 1.4 節・3.1 節: コードの識別子としての effect は diktor/lib/ir_write.ml:716 と :786 の 2 か所だけ。grep -nw effect(lib/*.ml、bin/main.ml)の残りはコメント、文字列、effect' で、ラベル ~effect やフィールド名 effect はない(フィールドは h_effect)。parser.mly の当たりはコメントの 5 行だけ。rustkeleut の gen_tables.ml にもない。
- 3.1 節: handle_site は ir_write.ml:704 から 786 行までで、その中に eff という名前はない(eff は :176 と :568-569 の別の関数の局所変数だけ)。effect_sym は :125 の関数で、:718 が呼ぶので変数名に使えない。eff への改名は衝突しない。
- 1.4 節: effect' は ' を含む 1 つの識別子として字句解析されるので、予約語 effect と衝突しない(OCaml の字句規則の知識による。5.3 のコンパイラでは確かめていない)。
- OCaml 5.3 で新しく予約語になったのは effect だけである(知識による。確度は中。5.4 以降は確かめていない)。
- 3.1 節: dune-project、lib/dune、bin/dune に -keywords などの版に依る指定はなく、dev の警告は -warn-error -a+31 だけがエラーなので、新しい警告で落ちる範囲は狭い。計画は 3.1 節で sedlex と menhir について約束していない(食い違うのは D596 の理由の文だけ)。
- 3.2 節: doc/sample.kel は 881 行。834 行と 865 行はどちらも行全体がコメントで、文案は 1 行ずつの置き換えなので行数と位置は変わらない。文案の長さは 77 字と 79 字で、既存の最長 142 字より短い。括弧は全角（§14）で周りと合う。
- 1.4 節: doc/LangSpec.md:1703-1704 は計画の引用のとおり。LangSpec:11、:12 の位置も合う。
- 3.2 節・834 行の文案: 非公開の newtype を指す pub のエイリアスで型を公開でき、コンストラクタは隠れる。a1 は両方の処理系で 42、終了 0。a2(式)と a3(パターン)は両方で「コンストラクタ P は module M の外からは参照できません(newtype M.Priv に pub を付けてください)」、終了 1。追加で試した ._0、レコードのフィールド .a、M.P(n) のパターン、M.P(0) の式も両方で拒否された(tmp-small の b1〜b4)。
- 3.2 節「表示には元の型名が出る」: エイリアスの場合は正しい。a6 は両方で「M.Priv は Show のインスタンスではありません」、b5 の --type-check と keleut check は両方で「x : M.Priv」。
- 3.2 節 visibility_alias.t: 3 つの入力の期待出力は diktor と keleut run で一致し、DIKTOR_VIA_IR=1 でも同じ(42/0、型エラー/1、型エラー/1)。diktor/test/visibility_alias.t はまだ存在しない。新しい .t は test/dune の cram と runtest-via-ir の glob に自動で入る。
- 3.2 節: TODO は 12 件(grep -c 'TODO:' doc/sample.kel)。文案は TODO を 1 件のまま保つので spec_gaps.t:12 の件数と :865 の行番号は合ったままである。
- 3.2 節: README の同期手順(git -C .. show、chmod 755、dune runtest、README の版・blob・md5 を同じコミットで更新、手で編集しない)と計画の手順・順序は合う。いまの写しは親と同じ blob b450cb18…、md5 130f6088…、モード 100755 である。
- 3.2 節【推論】: tokens.t は sample のトークン数(2526)と末尾、ast.t は行数と先頭、typecheck_sample.t は型検査の出力を固定する。行全体がコメントの 2 行を同じ行数で置き換えても、これらは変わらない見込みである(走らせてはいない)。
- 1.4 節: visibility.t:151-152 は pub のエイリアスで非公開の型を見せる扱いを書き、:596 の「まだない」と食い違う。known-diffs.toml と via-ir-exclude.txt に visibility.t の鍵はなく、index.tsv だけが行番号を鍵にする。
- 観点 (6): sample.kel の 13 節と 14 節でほかに食い違いを探したが見つからなかった。比べたのは、トップレベルの Console と Blocking(LangSpec:1566)、import の構文とパス(§15.4)、標準環境の修飾名と module Array(§15.3、実測 c2/c3)、module の入れ子(§15.3、実測 c4)、公開したコンストラクタを修飾せずに使う(実測 c6)、インスタンスの可視性(LangSpec:1155-1161)、整数の折り返し(:282)、nan/inf(:1935)、不変配列(:1671)、リージョンのカインド(:1584-1585)、型パラメータのカインド(:151-156、実測 c1)である。

# doc

## doc-1 [valid] sev=medium §4.2 / 7.4 / 7.5(M120 と M121)
問題: マイルストーンの割り当てが本文と表で食い違う。M120 で diktor の prelude.kel(免除の説明は `diktor/lib/prelude.kel:76-78`)を直して写しを M121 に回すと、M120 の終わりの `cargo test`(7.1 節)が落ちる。直さずに M121 まで待つなら 4.2 節の文と合わない。
訂正: 注釈の変更と写しを、免除を外す M120 に置く。直す箇所は 4 つである。

1. 4.2 節の最後の項目を次のようにする。「`diktor/lib/decls.ml:629-631` と `diktor/lib/prelude.kel:76-78` の注釈(免除の説明)を、M120 の中で直す。`prelude.kel` は行数を変えずに直す(`?kN` の番号がプレリュードの行数で変わるため。`diktor/lib/elab.ml:791-793`)。直したら同じ M120 の中で `rustkeleut/crates/keleut-front/src/types/prelude.kel` に写す。keleut-front の試験 `プレリュードは_diktor_のものと同じ`(`types/check.rs:545-559`)がバイト単位の一致を確かめるので、写さないと M120 の終わりの `cargo test` が落ちる。」

2. 7.4 節の表の M120 の行の成果物に「`decls.ml` と `prelude.kel` の免除の注釈、`prelude.kel` の写し」を足す。M121 の行の「Diktor の注釈、`prelude.kel` の写し」は、M121 が `prelude.kel` を変える(`Console` と `Print` の注釈を直す)ならその旨を書いて残し、変えないなら「`prelude.kel` の写し」を消す。

3. 7.5 節の M120 に次を足す。diktor の側に `doc: 予約型名の免除の注釈を直す`(`decls.ml` と `prelude.kel`)。親の側の `diktor: …の版に進める` の後に `rustkeleut: prelude.kel を Diktor の版に合わせる`。M121 の `rustkeleut: prelude.kel を Diktor の版に合わせる` は、M121 が `prelude.kel` を変えるときだけ残す。

4. 9 節(466 行)の「同じマイルストーンの中で写す」はそのままでよい。上の 3 つを直せば、本文と表がこの文に合う。

## doc-2 [valid] sev=medium §4.7 の 6、冒頭の「対象」、D582
問題: この試験は keleut-front の単体試験としては書けない。keleut-front は keleut-lir に依存せず、`numeric` は keleut-lir の非公開モジュールで `sig` と `by_name` は `pub(crate)` である。試験を書くには keleut-lir の公開範囲を変えるか、試験を keleut-lir か keleut-cli の側に置く必要があり、計画の対象と置き場所の記述から外れる。
訂正: 1. 4.7 節の 6(261210-2-plan.md:253)を 2 つに分ける。「6. keleut-front の単体試験: keleut-front の表と `kir::builtins::PRIMS` の名前と個数(48)が一致すること。」「7. keleut-lir の crate 内の試験(`src/numeric.rs` の `#[cfg(test)]`。`numeric` は非公開で `by_name` と `sig` は `pub(crate)` なので、crate の外からは書けない): keleut-front が公開する表の各名前を `numeric::by_name` で引き、`numeric::sig` の引数の個数と Rep が、表の型名を Rep に写したもの(Int32→I32、Int64→I64、Float64→F64、String→Str、Boolean→Bool、`__panic` の返り値→Any)と一致すること。このために keleut-lir の `[dev-dependencies]` に keleut-front を足し(keleut-front は kir だけに依存するので循環しない)、keleut-front は既知名の表を `pub` で出す(たとえば `keleut_front::types` から名前、引数の型名、返り値の型名の組を返す関数を再公開する)。」
2. 冒頭の「対象」(:10)の `rustkeleut/(keleut-front、kconform、keleut-cli の試験)` を `rustkeleut/(keleut-front、kconform、keleut-cli の試験、keleut-lir の試験と dev-dependency)` に直す。
3. D582 の行(:438)と 4.1 節(:183)の「KIR、LIR、バックエンドは変えない」に、「keleut-lir には試験と dev-dependency だけを足し、下ろしの振る舞いは変えない」と補う。
4. 4.3 節(:208)の「食い違いを防ぐ試験を足す(4.7 節)」に、keleut-lir との照合は keleut-lir の側の試験で行うことを書く。

## doc-3 [valid] sev=medium §7.1 / 7.2 / 7.4(M117、M118 の受け入れ)
問題: M117 と M118 の受け入れの `cargo test` は、直す前の keleut-front で `tests/types.rs:185-194` の循環の入力を既定の 8 GiB のスタックで走らせる(1 回の受け入れで default と no-default-features の 2 回、マイルストーン後の検証でも繰り返す)。7.2 節の固有の条件と矛盾する。調査報告もこの点を落とし穴に挙げている。
訂正: マイルストーンの順序は変えず、次の 3 か所を直す。

1. **7.2 節の固有の条件の 1 行目(385 行)** を次のように書き換える。
   「循環するカインドの入力は、直す前の処理系で、既定のスタックのまま走らせない(5.4 節)。例外は `rustkeleut/crates/keleut-front/tests/types.rs:185-194` の既存の試験 1 件である。この試験は既定の 8 GiB のスタックで循環をたどり、M97 からの受け入れで通ってきた。M117 と M118 の受け入れ、およびその後の検証の `cargo test` と `cargo test --no-default-features` は、この試験を含めて走らせる。その間は kconform や別の `cargo test` を同時に走らせない。約 8 GiB を使う【推論】ので、空きメモリが足りないときは `cargo test -- --skip 循環したカインド` で外し、外したことを実施記録に書く。M119 でこの試験を新しい診断に直した後は、例外がなくなる。」

2. **8 節の「ホストが落ちる」(463 行)** の「循環の入力と 139 の入力は、直す前の処理系で試験として走らせない」に、「(`types.rs:185-194` の既存の 1 件は 7.2 節の例外)」を足す。

3. **7.4 節の表の M117 と M118 の行、または 7.1 節の `cargo test` の項(363 行)** に、「M119 より前の `cargo test` は `types.rs:185-194` を既定のスタックで走らせる(7.2 節の例外)」と 1 文を足す。

あわせて 5.4 節の冒頭(288 行)に、「新しい循環の入力を足さない」という順序の規則が既存のこの試験には及ばないことを 1 文で断ると、7.2 節と読み合わせやすい。

## doc-4 [valid] sev=medium §6.4
問題: `DIR/run` は shebang `#!/bin/sh` で起動する。PATH の先頭に `sh` を置いても `/bin/sh`(この機械では bash)が使われるので、この手順では `DIR/run` を dash で確かめたことにならない。`DIR/run` を直接起動する cargo の試験(wasm_cmd.rs)も同じである。この結果を根拠に 6.5 節で AGENTS.md の「not with dash」を改めると、誤った記述になる。
訂正: 計画 doc/log/261210-2-plan.md の次の文を直す。

1. 6.4 節 347 行。「dune の cram も kconform も PATH の `sh` を使うので、これで dash の下の結果が得られる。」の後に次を足す。「この方法で dash になるのは、PATH の `sh` を名前で起動するものだけである(dune の cram、kconform、cargo の試験の `Command::new("sh")`)。`keleut build` が書く `DIR/run` は shebang が `#!/bin/sh`(`rustkeleut/crates/keleut-wasm/src/launch.rs:91`)なので、PATH に依らず `/bin/sh`(この機械では bash)で走る。`wasm_cmd.rs` の `sh_out` も、外側の `sh -c` が dash になるだけで、`DIR/run` 自身は bash で走る。」

2. 6.4 節 348 行。確かめるものの並びから `DIR/run` を外し、別の項にする。「`DIR/run` は `dash DIR/run` と dash を名指しして走らせる。`wasm_cmd.rs` の `build_の起動の台本は閉じた標準出力で_run_と同じ` と同じ 3 つのプログラム(出力する、出力しない、出力の前に実行時エラー)を、標準出力を閉じた場合(`>&-`。74、0、3)と開いた場合(`KELEUT_STDOUT_CLOSED=1` が環境に残っている場合を含む)で走らせ、`keleut run --backend wasm` と同じ結果になることを見る。外側で `>&-` を行うシェルも dash にする。」

3. 6.5 節 355 行。「dash で `DIR/run` を確かめたら」を「`dash DIR/run` の形で確かめたら(PATH の `sh` を差し替えた試験の結果は根拠にしない)」に改める。

4. 判断の表 451 行(D595)。「dash での確認は、PATH の先頭に `sh` という名前のリンクを置いて行う」に「`DIR/run` だけは shebang が `/bin/sh` なので `dash DIR/run` と名指しで走らせる」を足す。

## doc-5 [valid] sev=medium §2.4 の表の 1 行目、1.1 の「Diktor はこの穴を知った上で検査していなかった」、D585
問題: prims.ml のその段落が述べるのは、`Console` の操作の集合と `with_runtime` が受け取る操作の集合の一致(「`--prelude` で差し替えたプレリュードが `Console` に操作を追加すると…この一致を検査しない」)であり、`write` の型ではない。計画は D585 と 4.4 節で「`write` 以外の操作を足した `Console` はいまと同じく受理する」と決めているので、引用した決定そのものは覆さずに残る。表の「覆す」と D585 が食い違い、4.6 節の「`prims.ml:214-234` の注釈を直す」で何を書き換えるのかも定まらない。
訂正: 直すのは `REPO/doc/log/261210-2-plan.md` の次の 5 か所である。

1. 2.4 節の表の 1 行目(145 行)
   - 「過去の決定」を「差し替えるプレリュードの宣言の型が組み込みの実装と合うかを検査しない」に改める。
   - 「所在」を `diktor/lib/decls.ml:153-157`、`diktor/lib/prelude.kel:205-206`、`rustkeleut/doc/lir.md:79-86` に改める。
   - 表の下に 1 文足す:「`diktor/lib/prims.ml:227-231` の、`Console` の操作の集合と `with_runtime` の一致を検査しないという決定は覆さない(D585。足した操作は全部の処理系で `未処理のエフェクト操作` の 3 になり一致している)。」

2. 1.1 節(64 行)
   - 「`diktor/lib/prims.ml:228-234` に…とある」を次に差し替える:「`diktor/lib/decls.ml:153-157` は、型と実装が合っていることを、オプションを指定したユーザが保証すると書く。`rustkeleut/doc/lir.md:79-86` は、`write` の返り値の型の穴を書いている。」
   - `prims.ml` を残すなら、「操作の集合の一致についても同じ方針を取っている(`prims.ml:227-231`)。こちらは変えない」と分けて書く。

3. 冒頭の判断事項(21 行)と P266(496 行)
   - 「プレリュードの差し替えは信頼する」を「差し替えたプレリュードの宣言の型は検査しない」に改める。
   - 操作の集合の一致は引き続き検査しないことを添える。

4. 4.6 節(242 行)
   - `prims.ml:214-234` について、直す内容を書く:「操作の集合の一致を検査しないという記述は残す。`write` の型はプレリュードの型検査で照合するようになったことを 1 文足す。」

5. D585(441 行)
   - 「操作の集合の一致は引き続き検査しない(`prims.ml:227-231` の決定を保つ)」を足す。

## doc-6 [low] §4.6(Diktor の注釈の一覧)、4.2
問題: D584 の後に偽になる注釈が一覧にない。`diktor/lib/prelude.kel:201-215` は「この分け方の代償は、型と実装が食い違っても処理系が検出しないことである」と書き、再宣言の拒否だけが保護だと説明している。`extern "prim"` の照合を入れると、この段落は実装と合わなくなる。
直し方: 4.6 節の一覧に `prelude.kel:195-215`(と `:243` 付近の「宣言のない名前は…再宣言が拒否されず」)を足し、写しと同じマイルストーンで直すと書く。

## doc-7 [low] §7.5(M119 の親のコミットの順)、5.4、7.2
問題: 循環の入力を含む `kind_cycle.t` を持つ diktor の版へ進めるコミットが、keleut-front の検査のコミットより前にある。この中間の親のコミットを取り出して `cargo build` と kconform を走らせると、直す前の keleut-front が循環の入力を既定のスタックで受ける。5.4 節の「両方の実装を直すまで循環の入力を試験に足さない」が、作業木では守れても履歴では守れない。
直し方: 親では `rustkeleut: カインドの単一化で循環を検査する` を先に置き、その後で diktor の版を進める。diktor の側でも、実装のコミットを含む版へ先に進め、試験のコミットを含む版へは keleut-front の修正の後に進める形にする。

## doc-8 [low] §4.3(`ir_run.t:212` の項)
問題: `known-diffs.toml:541-549` は `.t` の行番号を鍵にする項目ではない。コーパスのファイル `corpus/ir_run/0005-hw.kel`(`line = 1`)の項目で、鍵はヒアドキュメントの通し番号である。しかもこれは 4.4 節の `hw.kel` の項目で、4.3 節の `vrules.kel` とは別である。`ir_run.t` の行番号を鍵にする項目は `:507-539` の 5 個である。
直し方: 引用を `:507-539`(行番号が鍵)と `:541-549`(コーパスの通し番号が鍵。ヒアドキュメントの個数と順を変えない)に分けて書く。コーパスの `hw.kel` は `pconsole.kel`(printf で作るのでコーパスにない)を開けない入力なので、4.4 節の変更が届かないことも書く。

## doc-9 [low] §7.1(共通の条件)、12
問題: 前の計画(261104-3 の 6 節の末尾)と調査報告が挙げた落とし穴が落ちている。`litcheck.py` はコードの字句を HEAD と比べるので、コードと注釈を同じ作業で変える M119〜M121 ではそのままでは通らない。前の計画の 7.1 節にあった「新しい試験のうち `--tier` か `--backend jit` を使う例には `#[cfg(feature = "llvm")]` を付ける」「文書だけのマイルストーンでは cargo の検査を省いてよい」も引き継がれていない。
直し方: 7.1 節に、コードを変えたコミットでは `--base` をコードのコミットに向けるか、コメントの規約だけを確かめて記録する、と書く。`cfg(feature = "llvm")` の規則と、M122 の扱いも書く。

## doc-10 [low] §5.1 / 5.4(最初に確かめること)
問題: 調査報告が未確認とした点が 1 つ落ちている。Diktor の `same_kind` は `syntax.ml` の `Type` モジュールにあり、`syntax.ml` にはいま `type_error` を呼ぶ箇所がない。`open Aux` で名前は見えるが、`same_kind` を呼ぶ側(真偽値を受け取って文面を作る箇所、`at_node` の外から呼ぶ箇所)で例外が位置なしに抜けないかは確かめていない。
直し方: 5.4 節の最初に確かめることに「`same_kind` のすべての呼び出し元が `at_node` の内側にあり、例外が位置つきで報告されること」を足す。

## doc-11 [low] §2.2(範囲に入れないもの)、0 節の 13
問題: レビュー 4.3 が挙げた未登録の差 31 件のうち「残る 1 件は、試験用 Unix socket の作成が実行環境に拒否されたもの」について、計画は扱うとも扱わないとも書いていない。2.2 節にも台帳にもない。
直し方: 2.2 節に 1 行足す(環境に依存する試験として V260 の仲間に入れるか、対象外とする理由を書く)。

## doc-12 [low] §2.1 の表、冒頭の「対象」
問題: 節の参照がずれている。8 節は裁定の表で、締めの受け入れの内容は 7.4 節(M122 の行)と 7.2 節にある。対象の列挙も本文と合わない。6.5 節は `rustkeleut/conformance/README.md` を直し、各マイルストーンは `conformance/corpus/` を作り直し、7.3 節は `known-diffs.toml` を直しうるが、対象に `conformance/` がない。
直し方: 表の節を「7.4」に直し、対象に `rustkeleut/conformance/`(README、corpus、known-diffs)を足す。

## doc-13 [low] §6.1(文章)
問題: `verify_fixes.t:343` に 16 行あるように読める。1.3 節の「16 行、53 箇所。tokens.t の 12 行、errloc.t の 3 行、verify_fixes.t:343」と数え方が違って見える。
直し方: 「対象は `diktor/test/tokens.t` の 12 行、`errloc.t` の 3 行、`verify_fixes.t:343` の 1 行で、合わせて 16 行である。」

## doc-14 [low] §6.1(文章)
問題: 「には触れない」が「規則に抵触しない」とも「この規則を論じない」とも読める。次の文の「動機も」は何に並ぶのかが分からない。
直し方: 「期待出力の行は変えないので、AGENTS.md の規則「RustKeleut のために diktor/test の期待を変えない」に反しない。変更の動機は、Diktor 自身の `dune runtest` を POSIX の `sh` で通すことであり、RustKeleut の都合ではない。」

## doc-15 [low] §7.2、13.1(文章)
問題: 「担当には…を走らせない」は使役の形が崩れていて、だれが走らせないのかが定まらない。
直し方: 「下請けの担当(サブエージェント)は、cargo、dune、kconform を走らせない。走らせるのは親の作業者だけである。」「担当は cargo、dune、kconform を走らせていない。」

## doc-16 [low] §1.2、1.3、0 節の 9(文章: 指示語と主語)
問題: 「これ」の先(スタックを使い切るまでの再帰)が文にない。「cargo の試験の 1 件」は何の 1 件かが書かれていない(レビュー 4.2 の第一群の 1 件)。0 節の 9 は「何が bash のとき」かの主語がない。
直し方: 「この試験は既定の 8 GiB のスタックで走り、循環をスタックが尽きるまでたどる。レビューが報告した SIGKILL は、このメモリの使用で説明できる【推論】。」「レビュー 4.2 の第一群が挙げた cargo の試験 1 件は、`…selfcheck.rs:152` である。」「`sh` が bash のときは今の期待値と比べ、ほかのシェルのときは…」

## doc-17 [low] §5.1、1.4、4.4、2.2(文章)
問題: 5.1 節は主題「位置は」と述語「位置を付ける」が対応しない。1.4 節は「直す側」が直す主体に読める(意図は直される対象)。4.4 節は、どの入力で 0 になり、どの入力で食い違うのかが 1 文に混ざっている。2.2 節は範囲に入れない理由になっていない。
直し方: 「診断の位置には、既存の仕組み(`at_node`)が、最も内側のノードの位置を付ける。」「この規則をそのまま当てると、直す対象は LangSpec と処理系になる。」「`perform write` の結果を使わないプログラムは、いまは全部の処理系が 0 で終わる。結果を `Int32` と注釈した変数に受けて演算に使うと、Unit の値が入っているので、処理系ごとに結果が食い違う【実測】。」「**CI の設定、親リポジトリの README**: レビュー 5.2 の末尾が挙げたが、依頼の 4 群に含まれない。」

### confirmed
- 番号の範囲は本文、表、要約で一致する: D582〜D599 は 8 節に 18 個すべてあり、V248〜V264 は 10 節に 17 個、P266〜P275 は 11 節に 10 個、M117〜M122 は 7.4 節と 7.5 節に 6 個ある。13.4 節の次の番号(D600、V265、M123、P276)も合う。
- 1.3 節の数は実測と合う: `.t` は 95 個(diktor/test 68 個)、`  $ ` 行は 3,821 個、`printf` の `\x` は 16 行(tokens.t 12、errloc.t 3、verify_fixes.t:343)、`bash -c` と `PIPESTATUS` は verify_fixes.t:683 の 1 行、`ulimit -v` は gc.t:36、:52、:115 と oom/shape.t:31 の 4 行。`echo -n`、`[[`、`<<<`、`local`、`source` などは 0 件である。
- 6.3 節の誤検出の数は合う: `printf` の `\\u` は 3 行(lexerr.t:9、string_bytes.t:23、:39)、grep のパターンの `$'` は 1 行(ir_emit.t:932)。
- 1.1 節の引用は合う: `ir_check.ml:102`、`emit.rs:2398`、`kir/src/verify.rs:241-242` の `runtime` の判定(名前と個数 1 だけ)、`builtin.ml:227` の表、`numeric.rs:58` と `:150`、`elab.ml:6485-6495`、`decl.rs:1455-1474`、`lir.md:76` と `:79-86`、`260919-1-plan.md:6248`。
- 同梱のプレリュードの `extern "prim"` の宣言は 48 個で、型パラメータを持つのは `prelude.kel:288` の `__panic[A](message: String): A` だけである。ほかの 47 個は引数と返り値がすべて `Int32`、`Int64`、`Float64`、`String`、`Boolean` である。2 つの prelude.kel は cmp で同一である。
- H1 は実測で再現した: `effect Console = { write: (String) => Float64 }` のプレリュードで `keleut check` は `x : Float64` で 0、`keleut run --backend interp` は 139、Diktor は `a` を出して 3。
- H2 は `--no-prelude` のユーザのファイルだけで再現した: `extern "prim" let __string_length(x: Int32): Int32` を呼ぶと、keleut は interp でも既定の階層でも 139、Diktor は `String ではありません: 7` で 3。
- 1.2 節と 5.5 節の実測は合う: `newtype N[X] = MkN(X[X])` は両方の処理系が位置のない限度の行で 1(keleut は `--native-stack 16m`)。値域の側の `newtype Q[F, G] = MkQ(Q[F[G], G])` は Diktor が `timeout 5` で 124、keleut は限度の行で 1。`newtype N[X, Y] = MkN(X[Y[X]])` は両方が受理し、`newtype H[F[_]] = MkH(F[F])` は両方が同じ通常の不一致(1:23)を出す。
- カインドのリンクを書く箇所は 4 つで(`syntax.ml:481`、`:497`、`:504`、`unify.ml:105`)、相手を調べずに書くのは `same_kind` の `:496-497` だけである。Rust は `mod.rs:834-841` の 2 分岐で、`guard()` は `:824`、`:849`、`:866` にある。`decl.rs:1226` の 2^24 回の上限も合う。
- 4.2 節の位置は合う: `decls.ml:575`、`:653`、`:738` と `decls.rs:562`、`:593`、`:634` に `in_prelude` の免除があり、`decls.ml:1180-1184` は基本型を `con_kinds` と `reserved_type_names` に直接書く。
- 4.3 節と 4.4 節の既存の試験の位置は合う: `ir_run.t:212` は `extern "prim" let __int32_neg[A: Show](x: A): Int32`、`:318` は `pub effect Console = { write: (String) => Int32 }`、`:324` は `patch_kir hw.kir 817`。diktor/test、conformance、cargo の試験の中で、`--prelude` のファイルがこれ以外に既知名の型違い、型違いの `Console.write`、型違いの `Print.print`、予約型名の再宣言を書く例は見つからなかった。
- 1.4 節と 3 節の引用は合う: `ir_write.ml:716` と `:786` の `effect`、`:125` の `effect_sym`、`handle_site` は `:704` からで関数の中に `eff` はない。`diktor.opam:14`、`README.md:94`、`AGENTS.md:20`、`sample.kel:834` と `:865`(881 行、`TODO:` は 12 件)、`LangSpec.md:1703-1704`(§15.1)、`:12`、`visibility.t:595-596` と `:151-152`、`spec_gaps.t:12` と `:19`。
- 3.2 節の 3 つの入力は実測と合う: 公開エイリアス経由の値は両方の処理系で `42` と 0、外でのコンストラクタの式とパターンはどちらも `コンストラクタ P は module M の外からは参照できません(newtype M.Priv に pub を付けてください)` で 1。
- 節の参照は存在する: LangSpec §3.2(`:133`)、§15.1、§16.4(`:1958`)、lir.md 1.3 節と `console_write` の項(`:992-995`)、IRSpec 12.5 節(`:1311-1315`)と付録 A.5(`:1907-1920`)、IRSpec 14 節の履歴、`survey/sh-portability.md` の 1.2、2.1、4.3 節、`probe/sh-portability/oct.py`。
- 6.2 節の引用は合う: `runner.rs:215` は `Command::new("sh")`、`selfcheck.rs:134-149` の期待値は `command not found` を含み 0 でない終了コードのコマンドは 3 つ、`jit_cmd.rs:121` は `bash -c` で中身は `ulimit -v` と `exec` だけ、`util.rs:194-206` は dash の形の接頭辞の除去を試験している。
- 7.3 節は合う: `known-diffs.toml` に `diktor/test/verify_fixes.t` の項目が 3 個、`diktor/test/ir_run.t` の項目が 5 個あり、`corpus/index.tsv` の tokens、errloc、verify_fixes の項目は 65 個、`via-ir-exclude.txt` は `ファイル名:行番号` を鍵にする。
- 7.1 節の検査は AGENTS.md が変更のたびに求める cargo の 6 つ(と no-default-features の clippy)、`kconform expect` の 3 つの集合、`kir-roundtrip`、`--pairs dk` を含む。D598 は AGENTS.md の締めの受け入れ(3 通り、D565)と合う。7.5 節は diktor を先にコミットし、期待出力と試験を実装と別のコミットにしている。
- 10 節の V260〜V262 の数は `survey/env-tests.md` と合う(環境変数で黙って戻る 19 件、Node で黙って戻る 19 件、Worker の 10,691 MiB と 16,448 MiB)。
- 11 節の推奨は本文の決定と合う(P267 と D584、P268 と D588、P269 と D585、P271 と D591、P274 と D597、P275 と D599)。
