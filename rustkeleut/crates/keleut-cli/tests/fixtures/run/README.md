# keleut run の fixture

`tests/run_cmd.rs` が使う。
各 `NAME.kel` を Diktor(diktor ecb7cc0)で `diktor --emit-ir NAME.kir NAME.kel` として KIR にし、`diktor --run-ir NAME.kir` の標準出力、標準エラー、終了状態を `NAME.stdout`、`NAME.stderr`、`NAME.code` に書いた。
`deep` だけは両方に `--max-depth 100` を足す。
`inst2.kel` はインスタンスのメソッドを値束縛で書いているので、いまの Diktor と keleut は型エラーにする。`inst2.kir` は、値束縛のメソッドを受理していた版の Diktor が書いた KIR であり、クロージャでない本体を持つ `def_instance` の読み手のテストとして残す。`inst2.kel` を関数束縛に書き直して `inst2.kir` を作り直してはならない。
`lit.kel` は範囲外の数値リテラルを含むので、いまの Diktor と keleut は型エラーにする。`lit.kir` は、範囲外のリテラルを受理していた版の Diktor が書いた KIR であり、`lit.kel` からは書き出し直せない。
`fwd.kel` は後ろで宣言する関数を使うので、いまの Diktor と keleut は型エラーにする。`fwd.kir` は、値の前方参照を受理していた版の Diktor が書いた KIR であり、初期化していないグローバルの検査のテストとして残す。`fwd.kel` を並べ替えて `fwd.kir` を作り直してはならない。

`num.kir` は KIR 1.0 の `extern prim` で `__string_sub` を使い、UTF-8 の文字の途中で切った結果も出力する。
現在のソースからは境界を検査する `extern std` が生成される。互換性を検査するため、旧版のファイルを残す。

`effect` はハンドラを使う。
M87 の記録は keleut の結果(`before` の後に未実装で 4)だったが、M89 でエフェクトを入れたので、ほかと同じく Diktor の結果に書き直した。

`num`、`order`、`order2`、`div0`、`lit`、`inst`、`fwd`、`inst2`、`hole`、`matchfail` は、初期の試作から同名のファイルを写した。
当時の入力は親リポジトリの直下で `git ls-tree --name-only 20bb7deb:doc/log/261024-1-spike/probe/fid` として一覧できる。
たとえば `git show 20bb7deb:doc/log/261024-1-spike/probe/fid/num.kel` で `num` の元のソースを読める。

`noyield.kirt` は、生成器(G の節の末尾でない resume)の `noyield.kel` を `diktor --no-prelude --emit-ir-text` でテキストにし、ハンドラ式の本体の `gen` の呼び出しの印を手で `noyield` に書き換えたものである。
印が誤っているので、yield の刈り込み(パス 11)を行う既定の `keleut run` は 70 で終わり、`--no-yield-prune` では 0 で終わる。

レコードを含む `<値>` を書く見本は [conformance/recshow/](../../../../../conformance/recshow/) に置く。
ここの見本は、`tests/run_cmd.rs`、`tests/jit_cmd.rs`、`tests/gc_stress.rs`、`tests/wasm_cmd.rs` が keleut の出力とバイト列で比べる。
IRSpec 付録 B はレコードのラベルの違うフィールドどうしの順を読み手に任せ、Diktor と keleut ではその順が違いうるので、keleut の出力が、Diktor の出力を写した見本とバイト列で一致しないことがある。
