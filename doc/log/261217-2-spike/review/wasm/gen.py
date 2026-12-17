import sys
def dictrec(n): return 'let p = ('+', '.join(['1']*n)+')\nlet q = {p with _item = 2}\necholn(show(p == q))\n'
def variant(n):  # 大きな閉じたヴァリアント型の Eq。実行時は比較 1 回
    t=' | '.join(f'#L{i}(Int32)' for i in range(n))
    return f'type V = {t}\nlet a: V = #L0(1)\nlet b: V = #L1(1)\necholn(show(a == b))\n'
def ownc(n):
    ps=', '.join(f'B{i}: Show' for i in range(n)); ts=', '.join(f'B{i}' for i in range(n))
    return f'type class C[A] {{ val m[{ps}]: (A, ({ts})) => String }}\ntype instance C[Int32] {{ let m(a, b) = show(b._0) }}\necholn(m(1, ('+', '.join(['1']*n)+')))\n'
def ownp(n):
    s=ownc(n).replace('echoln(m(1, ','let f[A: C](a: A): String @ {} = m(a, ')
    return s.rstrip()[:-1]+'\necholn(f(1))\n'
def ownv(n):
    s=ownc(n).replace('echoln(m(1, (','let f[A: C](a: A): String @ {} = { let h = m; h(a, (')
    return s.rstrip()[:-1]+' }\necholn(f(1))\n'
def deep(n):
    return 'let f(x: Int32): Int32 @ {} = if x == 0 then 0 else { let t = ('+', '.join(['x']*n)+'); let r = f(x - 1); r + t._0 - x + 1 }\necholn(show(f(1000000)))\n'
def deepr(n):
    return 'let f(x: Int32): Int32 @ {} = if x == 0 then 0 else { let t = ('+', '.join([f'x+{i}' for i in range(n)])+'); let r = f(x - 1); r + t._0 - x + 1 }\necholn(show(f(1000000)))\n'
def fdict(n):
    ps=', '.join(f'B{i}: Show' for i in range(n)); ts=', '.join(f'B{i}' for i in range(n))
    return f'let m[{ps}](b: ({ts})): String @ {{}} = show(b._0)\necholn(m(('+', '.join(['1']*n)+')))\n'
def live(n):
    return 'let f(x: Int32): Int32 @ {} = x\nlet g() = { let t = ('+', '.join([f'f({i})' for i in range(n)])+'); t._0 }\necholn(show(g()))\n'
def ctors(n):
    cs=' | '.join(f'K{i}' for i in range(n))
    return f'newtype T = {cs}\nlet f(t: T): Int32 @ {{}} = t match {{\n'+'\n'.join(f'case K{i} => {i}' for i in range(n))+f'\n}}\necholn(show(f(K{n-1})))\n'
def ctorargs(n): return 'newtype T = K('+', '.join(['Int32']*n)+')\nlet t = K('+', '.join(['1']*n)+')\nt match { case K(a, '+', '.join(['_']*(n-1))+') => echoln(show(a)) }\n'
def globs(n): return '\n'.join(f'let a{i} = {i}' for i in range(n))+f'\necholn(show(a{n-1}))\n'
def tup(n): return 'let p = ('+', '.join(['1']*n)+')\necholn(show(p._0))\n'
print(globals()[sys.argv[1]](int(sys.argv[2])),end='')
