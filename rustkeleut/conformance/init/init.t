初期化の順序と、初期化済みのフラグのテストである(IRSpec 10 節)。
期待出力は、Diktor の構文木の評価器の結果と一致する。

グローバルを参照するときの初期化の検査を省いてよいのは、その参照を含むトップレベルの宣言か式文の初期化手順が、参照先のグローバルの初期化手順より後にあるときと、両者が同じ def_fns の初期化手順にあるときだけである(IRSpec 10.3 節)。
参照が初期化より前になるプログラムは、値を宣言より前で使う形なので、ソースからは書けない(LangSpec §6.4)。
rev.kirt、rev2.kirt、fwd.kirt、fwdm.kirt は、値の前方参照を受理していた版の Diktor が書き出した KIR のテキストである。
rev.kir、rev2.kir、fwd.kir、fwdm.kir は、それぞれのテキストを keleut kir asm でバイナリに変換したものである。
2 つが同じプログラムであることを確かめてから、.kir を実行する。

rev の元のソースは、let p = {f = fn(x: Int32) => h(x)}、echoln("before")、echoln(show(p.f(1)))、let h(x: Int32): Int32 @ {} = x + 1 の 4 行である。
p の無名関数は、h の初期化手順より前に作られ、h の初期化の前に呼び出せるので、検査を残さなければならない:

  $ keleut kir dis rev.kir | cmp - rev.kirt && echo same
  same
  $ keleut run rev.kir
  before
  実行時エラー: 未束縛の変数: h
  [3]

rev2 の元のソースは、同じ宣言を p、h の順に並べ、その後で echoln(show(p.f(1))) を実行する。
同じ無名関数を h の初期化の後に呼べば、検査に通る:

  $ keleut kir dis rev2.kir | cmp - rev2.kirt && echo same
  same
  $ keleut run rev2.kir
  2

fwd の元のソースは、let f(): Int32 @ {} = g()、echoln("a")、let x = f()、let g(): Int32 @ {} = 1 の 4 行である。
後で初期化する関数を呼ぶ関数は、それを呼び出した時点で後の関数がまだ初期化されていなければ、実行時エラーになる:

  $ keleut kir dis fwd.kir | cmp - fwd.kirt && echo same
  same
  $ keleut run fwd.kir
  a
  実行時エラー: 未束縛の変数: g
  [3]

fwdm の元のソースは、module M の本体に、pub let f(): Int32 @ {} = h()、pub let y: Int32 = f()、pub let h(): Int32 @ {} = 2 を並べたものである。
module の中のグローバルは、単位のキーを除いた修飾名で報告する:

  $ keleut kir dis fwdm.kir | cmp - fwdm.kirt && echo same
  same
  $ keleut run fwdm.kir
  実行時エラー: 未束縛の変数: M.h
  [3]

トップレベルでのタプルとレコードの分解は def_pattern の初期化手順になり、束縛するグローバルを順に初期化する:

  $ cat > tup.kel <<'EOF'
  > let (a, b) = (1, "x")
  > let {u, v = w} = {u = 2, v = true}
  > echoln(show(a) + b + show(u) + show(w))
  > EOF
  $ keleut run tup.kel
  1x2true

照合に失敗する def_pattern は、それより前の文の出力の後で実行時エラーになる:

  $ cat > somefail.kel <<'EOF'
  > echoln("before")
  > let Some(c) = None
  > echoln("after")
  > EOF
  $ keleut run somefail.kel
  ⚠ match が非網羅的です。たとえば None が漏れています
  before
  実行時エラー: パターンに値が一致しません: None
  [3]

インスタンスは、def_instance の初期化手順を実行した後で使えるようになる。
それより前にメソッドを選ぶと、実行時エラーになる:

  $ cat > inst.kel <<'EOF'
  > type class Render[A] {
  >   val render: (A) => String
  > }
  > newtype L(String)
  > let use(x: L): String = render(x)
  > echoln("before")
  > echoln(use(L("q")))
  > type instance Render[L] {
  >   let render(x) = x match { case L(s) => s }
  > }
  > EOF
  $ keleut run inst.kel
  before
  実行時エラー: Render[L] のインスタンスは宣言より前の位置では使えません(実行はまだ実体を持ちません。インスタンス宣言を使用より前に置いてください)
  [3]

def_instance は、クロージャでない本体を持つメソッドを、宣言の順に 1 回だけ評価する。
メソッドは関数束縛で書くので、この形の def_instance はソースからは書けない。
inst2.kirt は、値を束縛するメソッドを受理していた版の Diktor が書き出した KIR のテキストである。
元のソースは、クラス Sz[A] のメソッド sz を let sz = { echoln("init sz"); fn(b) => 3 } と実装し、その後で after を出力して sz を 2 回呼ぶ。
inst2.kir は、inst2.kirt を keleut kir asm でバイナリに変換したものである。
2 つが同じプログラムであることを確かめてから、inst2.kir を実行する:

  $ keleut kir dis inst2.kir | cmp - inst2.kirt && echo same
  same
  $ keleut run inst2.kir
  init sz
  after
  3
  3

本体の評価の途中でそのインスタンスのメソッドを選ぶと、実行時エラーになる(IRSpec 付録 B)。
inst0.kirt の元のソースは、メソッド k を let k = { let n = sz(B(1)); fn(b) => n } と実装する。
k の本体が、同じインスタンスのメソッド sz を、インスタンスが使えるようになる前に呼ぶ:

  $ keleut kir dis inst0.kir | cmp - inst0.kirt && echo same
  same
  $ keleut run inst0.kir
  実行時エラー: Sz[B] のインスタンスは宣言より前の位置では使えません(実行はまだ実体を持ちません。インスタンス宣言を使用より前に置いてください)
  [3]

範囲外の数値リテラルの式(lit_error)は、評価したときに初めて実行時エラーになる。
型検査が範囲外の整数リテラルを拒否するので、この式はソースからは書けない。
lit.kirt は、範囲外のリテラルを受理していた版の Diktor が書き出した KIR のテキストである。
元のソースは、let f() = 2147483648、echoln("before")、let x = f() の 3 行である。
lit.kir は、lit.kirt を keleut kir asm でバイナリに変換したものである。
2 つが同じプログラムであることを確かめてから、lit.kir を実行する:

  $ keleut kir dis lit.kir | cmp - lit.kirt && echo same
  same
  $ keleut run lit.kir
  before
  実行時エラー: 数値リテラルが範囲外です: 2147483648
  [3]

??? も評価したときに初めて実行時エラーになる:

  $ cat > hole.kel <<'EOF'
  > let f(): Int32 = ???
  > echoln("ok")
  > let x = f()
  > EOF
  $ keleut run hole.kel
  ok
  実行時エラー: ??? に到達しました
  [3]
