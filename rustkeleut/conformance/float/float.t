Float64 のリテラルの読み取りと、境界値の表示のテストである。
演算、libm、整数への変換は prim/prim.t で確かめる。
期待出力は keleut run の結果で、Diktor の構文木の評価器の結果とも一致する。
ペア kr-* と x-ir ではフロントエンド(crate keleut-front)によるリテラルの読み取りを、ペア kw と kr-kw では wasm32 での表示を確かめる。

リテラルの表記と境界値を確かめる。
小数点の後ろの省略と指数の大文字、絶対値が小さすぎて 0.0 に丸まる値、最小の非正規化数の半分の前後、2^53 を超える整数の丸め、最大の有限値の前後の丸め、正規化数の境界、10 の累乗の表示を並べる:

  $ cat > lit.kel <<'EOF'
  > echoln(show(1.))
  > echoln(show(1.e5))
  > echoln(show(1E5))
  > echoln(show(1.5e-3))
  > echoln(show(1e-400))
  > echoln(show(2.4703282292062327e-324))
  > echoln(show(2.4703282292062328e-324))
  > echoln(show(9007199254740993.0))
  > echoln(show(9007199254740995.0))
  > echoln(show(1.7976931348623158e308))
  > echoln(show(0.1e1))
  > echoln(show(123456789012345678901234567890.0))
  > echoln(show(0.000000000000000000000000000001))
  > echoln(show(4.9406564584124654e-324))
  > echoln(show(2.2250738585072011e-308))
  > echoln(show(2.2250738585072014e-308))
  > echoln(show(1e0 + 1e-16))
  > echoln(show(3.0 * 0.1))
  > echoln(show(-1e16))
  > echoln(show(9999999999999998.0))
  > echoln(show(1e22))
  > echoln(show(1e23))
  > echoln(show(0.1 * 3.0 == 0.3))
  > echoln(show(__f64_to_i64(9.2233720368547748e18)))
  > EOF
  $ keleut run lit.kel
  1.0
  100000.0
  100000.0
  0.0015
  0.0
  0.0
  5e-324
  9007199254740992.0
  9007199254740996.0
  1.7976931348623157e308
  1.0
  1.2345678901234568e29
  1e-30
  5e-324
  2.225073858507201e-308
  2.2250738585072014e-308
  1.0
  0.30000000000000004
  -1e16
  9999999999999998.0
  1e22
  1e23
  false
  9223372036854774784

接尾辞 f64 と桁区切りの _ を確かめる。
0x10f64 は、f64 の部分も 16 進の数字として読まれるので、Int32 の 69476 になる。
桁の多い 10 進の整数に f64 を付けると、Float64 に丸められる:

  $ cat > suffix.kel <<'EOF'
  > echoln(show(3f64))
  > echoln(show(1_000.5))
  > echoln(show(0x10f64))
  > echoln(show(0x1_0f64))
  > echoln(show(99999999999999999999f64))
  > echoln(show(1e5f64))
  > echoln(show(1.5f64))
  > EOF
  $ keleut run suffix.kel
  3.0
  1000.5
  69476
  69476
  1e20
  100000.0
  1.5

f64 まで 16 進の数字として読んだ値が Int32 の範囲を超えると、型エラーになり、終了コード 1 で終了する。
リテラルを評価する前に拒否するので、before は出力されない:

  $ printf 'echoln("before")\necholn(show(0xffffffffffffffffff_f64))\n' > hexrange.kel
  $ keleut run hexrange.kel
  ! hexrange.kel:2:13: 型エラー: 数値リテラル 0xffffffffffffffffff_f64 は Int32 の範囲を超えます
  [1]

次の表記は構文エラーになり、終了コード 2 で終了する。
指数には桁区切りを書けず、2 進と 8 進の整数には f64 を付けられず、16 進の浮動小数点数の表記はない:

  $ printf 'echoln(show(1_0e1_0))\n' > e_sep.kel
  $ keleut run e_sep.kel
  e_sep.kel:1:13: 構文エラー: 数値リテラル 1_0e1 の直後に _0 が続いています(数値リテラルの表記を確認してください)
  [2]
  $ printf 'echoln(show(0b101f64))\n' > e_bin.kel
  $ keleut run e_bin.kel
  e_bin.kel:1:13: 構文エラー: 数値リテラル 0b101 の直後に f64 が続いています(数値リテラルの表記を確認してください)
  [2]
  $ printf 'echoln(show(0o17f64))\n' > e_oct.kel
  $ keleut run e_oct.kel
  e_oct.kel:1:13: 構文エラー: 数値リテラル 0o17 の直後に f64 が続いています(数値リテラルの表記を確認してください)
  [2]
  $ printf 'echoln(show(0x1p3))\n' > e_hexp.kel
  $ keleut run e_hexp.kel
  e_hexp.kel:1:13: 構文エラー: 数値リテラル 0x1 の直後に p3 が続いています(数値リテラルの表記を確認してください)
  [2]
  $ printf 'echoln(show(0x1.8))\n' > e_hexdot.kel
  $ keleut run e_hexdot.kel
  e_hexdot.kel:1:13: 構文エラー: 数値リテラル 0x1 の直後に .8 が続いています(数値リテラルの表記を確認してください)
  [2]
  $ printf 'echoln(show(0x1.8f64))\n' > e_hexdotf.kel
  $ keleut run e_hexdotf.kel
  e_hexdotf.kel:1:13: 構文エラー: 数値リテラル 0x1 の直後に .8f64 が続いています(数値リテラルの表記を確認してください)
  [2]
  $ printf 'echoln(show(0x1p3f64))\n' > e_hexpf.kel
  $ keleut run e_hexpf.kel
  e_hexpf.kel:1:13: 構文エラー: 数値リテラル 0x1 の直後に p3f64 が続いています(数値リテラルの表記を確認してください)
  [2]

a * b + c を、関数の引数として受け取った値と、同じ値の定数式で計算する。
どのペアも積を丸めてから足すので、3 組の値のどれでも結果は 0.0 になる。
積と和を 1 回の丸めにまとめる(fma に縮約する)と、順に 5.551115123125783e-17、-4.930380657631324e-32、-5.551115123125783e-17 になる。
LLVM バックエンドの最適化と定数畳み込みが IEEE 754 の丸めを変えないことを確かめる:

  $ cat > arith.kel <<'EOF'
  > let fma_form(a: Float64, b: Float64, c: Float64): Float64 = a * b + c
  > echoln(show(fma_form(0.1, 10.0, -1.0)))
  > echoln(show(0.1 * 10.0 + -1.0))
  > echoln(show(fma_form(1.0000000000000002, 0.9999999999999998, -1.0)))
  > echoln(show(1.0000000000000002 * 0.9999999999999998 + -1.0))
  > echoln(show(fma_form(1.0 / 3.0, 3.0, -1.0)))
  > echoln(show(1.0 / 3.0 * 3.0 + -1.0))
  > EOF
  $ keleut run arith.kel
  0.0
  0.0
  0.0
  0.0
  0.0
  0.0

表示の桁数 p に丸めるときは、最も近い値に丸め、2 つの値から等距離なら p 桁目が偶数になるほうに丸める。
先の 3 つは 17 桁目で等距離になる値である。
5.9604644775390625e-8 は、16 桁では偶数の側に丸めた表記が元の値に戻らないので、17 桁になる。
600000000000000.25 は 16 桁目で等距離になる:

  $ cat > round.kel <<'EOF'
  > echoln(show(1125899906842624.25))
  > echoln(show(1125899906842624.75))
  > echoln(show(-1125899906842624.25))
  > echoln(show(5.9604644775390625e-8))
  > echoln(show(600000000000000.25))
  > EOF
  $ keleut run round.kel
  1125899906842624.2
  1125899906842624.8
  -1125899906842624.2
  5.9604644775390625e-8
  600000000000000.2

最も近い値に丸めた結果が無限大になるリテラルは、型エラーになり、終了コード 1 で終了する。
境目は絶対値 2^1024 − 2^970 で、1.7976931348623158e308 はそれより小さく、1.7976931348623159e308 は大きい。
リテラルを評価する前に拒否するので、before は出力されない。
パターンのリテラルと、- をまとめたリテラルも同じである。
最後の inf5.kel は 9 を 332 桁並べて f64 を付けた表記で、診断が長いので、形だけを確かめる:

  $ printf 'echoln("before")\necholn(show(1e309))\n' > inf1.kel
  $ keleut run inf1.kel
  ! inf1.kel:2:13: 型エラー: 数値リテラル 1e309 は Float64 の範囲を超えます
  [1]
  $ printf 'echoln("before")\necholn(show(1.7976931348623159e308))\n' > inf2.kel
  $ keleut run inf2.kel
  ! inf2.kel:2:13: 型エラー: 数値リテラル 1.7976931348623159e308 は Float64 の範囲を超えます
  [1]
  $ printf 'echoln("before")\necholn(show(-1e309))\n' > inf3.kel
  $ keleut run inf3.kel
  ! inf3.kel:2:13: 型エラー: 数値リテラル -1e309 は Float64 の範囲を超えます
  [1]
  $ printf 'echoln("before")\nlet f(x: Float64): Int32 = x match { case 1e309 => 1 case _ => 0 }\n' > inf4.kel
  $ keleut run inf4.kel
  ! inf4.kel:2:43: 型エラー: 数値リテラルのパターン 1e309 は Float64 の範囲を超えるので、どの値にも一致しません
  [1]
  $ printf 'echoln(show(99999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999f64))\n' > inf5.kel
  $ keleut run inf5.kel 2>&1 | grep -c '^! inf5.kel:1:13: 型エラー: 数値リテラル 9*f64 は Float64 の範囲を超えます$'
  1

無限大のリテラルを持つ KIR は、そのまま読んで実行する。
KIR は Float64 のリテラルをビット列で持つので、読み手にとって、無限大のリテラルはほかの値のリテラルと同じである。
inf.kirt は、そのリテラルを受理していた版の Diktor が書き出した KIR のテキストで、式とパターンの両方に 0x7ff0000000000000 と 0xfff0000000000000 のリテラルを持つ。
inf.kir は、それを keleut kir asm でバイナリに変換したものである。
元のソースは、次の 8 行である。書き出したときのファイル名は float_inf.kel で、標本はその名前を記録している:

  $ cat > inf.kel <<'EOF'
  > echoln(show(1e999))
  > echoln(show(-1e999))
  > let inf = 1.0 / 0.0
  > let f(x: Float64): String = x match { case 1e999 => "+inf" case -1e999 => "-inf" case _ => "other" }
  > echoln(f(inf))
  > echoln(f(0.0 - inf))
  > echoln(f(1.7976931348623157e308))
  > echoln(show(1e999 == inf))
  > EOF
  $ keleut run inf.kel
  ! inf.kel:1:13: 型エラー: 数値リテラル 1e999 は Float64 の範囲を超えます
  [1]
  $ keleut kir dis inf.kir | cmp - inf.kirt && echo same
  same
  $ grep -c 'lit f64 0x[7f]ff0000000000000' inf.kirt
  5
  $ keleut kir verify inf.kir
  $ keleut run inf.kir
  inf
  -inf
  +inf
  -inf
  other
  true

仮数の桁が長く、指数の絶対値が大きい表記も、値のとおりに読む。
1 の後ろに 0 を 699,700 個続けて指数を -700000 にした表記と、0. の後ろに 0 を 699,699 個と 1 を続けて指数を 700000 にした表記は、1e-300 と 1e300 である。
後者の指数を 700309 にした表記は 1e609 で、範囲を超える。
指数の数字が 64 ビットの整数に収まらない表記は、範囲を超えるか、0 になる:

  $ python3 -c 'print("echoln(show(1" + "0" * 699700 + "e-700000))")' > big1.kel
  $ keleut run big1.kel
  1e-300
  $ python3 -c 'print("echoln(show(0." + "0" * 699699 + "1e700000))")' > big2.kel
  $ keleut run big2.kel
  1e300
  $ python3 -c 'print("let f(x: Float64): Int32 = x match { case 1" + "0" * 699700 + "e-700000 => 1 case _ => 0 }"); print("echoln(show(f(1e-300)))")' > big3.kel
  $ keleut run big3.kel
  1
  $ python3 -c 'print("echoln(show(0." + "0" * 699699 + "1e700309))")' > big4.kel
  $ keleut run big4.kel 2>&1 | grep -c '^! big4.kel:1:13: 型エラー: 数値リテラル 0\.0*1e700309 は Float64 の範囲を超えます$'
  1
  $ python3 -c 'print("echoln(show(123.25e18446744073709551616))")' > big5.kel
  $ keleut run big5.kel
  ! big5.kel:1:13: 型エラー: 数値リテラル 123.25e18446744073709551616 は Float64 の範囲を超えます
  [1]
  $ python3 -c 'print("echoln(show(123.25e-18446744073709551616))")' > big6.kel
  $ keleut run big6.kel
  0.0
