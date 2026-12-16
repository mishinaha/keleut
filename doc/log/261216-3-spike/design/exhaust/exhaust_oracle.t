網羅性検査(LangSpec §11.2)の警告を、検査と独立に計算した答えと突き合わせる。

oracle.py は、数値、文字列、Boolean、タプル、レコード、newtype、構造的ヴァリアントを入れ子にした
型と、その型を照合する match を、決まった乱数の種から作る。
検査の警告を読み、次のことを確かめる。

- 反例として出した値が、どの節にも一致しない。反例の中の _ は、型に合う値に置き換える。
- 網羅漏れの警告がない match では、調べた値のどれにも一致する節がある。
- 到達不能と報告した節に、先に一致する値がない。報告しなかった節には、その節に初めて一致する値がある。

値がどの節に一致するかは、oracle.py が LangSpec §4.2 と §11.1 に従って計算し、
同じ match に最後の節 case _ => -1 を足したプログラムの実行結果とも比べる。
Int32 か Int64 の片方だけで同じ値になる整数の表記の組(Int32 の 0xFFFFFFFF と -1 など)を含む
match だけは、冗長な節を報告しなくてもよいとする。

  $ cat > oracle.py <<'PY'
  > # 網羅性検査の警告を、検査と独立に計算した答えと突き合わせる。
  > #   gen.py gen SEED N    match を N 個持つ warn.kel を標準出力に書く
  > #   gen.py plan SEED N FILE   FILE(diktor --type-check warn.kel の出力)を読み、
  > #                             警告を確かめ、反例と標本の値を照合し直すプログラムを書く
  > #   gen.py check SEED N FILE RUN  RUN(そのプログラムの出力)を、期待する節の番号と比べる
  > # 同じ SEED と N からは、いつも同じ match ができる(乱数は自前の線形合同法)。
  > import math, sys
  > from itertools import product
  > 
  > class Rng:
  >     def __init__(self, seed): self.s = seed * 2654435761 + 1
  >     def below(self, n):
  >         self.s = (self.s * 6364136223846793005 + 1442695040888963407) % 2**64
  >         return (self.s >> 33) % n
  >     def pick(self, xs): return xs[self.below(len(xs))]
  > 
  > # ---- 型 ----
  > # 型は ('i32',)、('i64',)、('f64',)、('str',)、('bool',)、('tup', 型の並び)、
  > # ('rec', (ラベル, 型) の並び)、('data', 名前, (コンストラクタ, 型の並び) の並び)、
  > # ('var', (ラベル, 型か None) の並び) のどれかである
  > I32, I64, F64, STR, BOOL = ('i32',), ('i64',), ('f64',), ('str',), ('bool',)
  > def opt(t): return ('data', 'Option', (('None', ()), ('Some', (t,))))
  > W = ('data', 'W', (('WI', (I32,)), ('WP', (F64, BOOL)), ('WN', ())))
  > DECLS = 'newtype W = WI(Int32) | WP(Float64, Boolean) | WN\n'
  > SCALARS = [I32, I32, I64, I64, F64, F64, STR, BOOL]
  > 
  > def show_ty(t):
  >     k = t[0]
  >     if k == 'tup': return '(' + ', '.join(map(show_ty, t[1])) + (',)' if len(t[1]) == 1 else ')')
  >     if k == 'rec': return '{' + ', '.join(f'{l}: {show_ty(u)}' for l, u in t[1]) + '}'
  >     if k == 'data': return 'W' if t[1] == 'W' else f'Option[{show_ty(t[2][1][1][0])}]'
  >     if k == 'var': return ' | '.join(f'#{l}' + (f'({show_ty(u)})' if u else '') for l, u in t[1])
  >     return {'i32': 'Int32', 'i64': 'Int64', 'f64': 'Float64', 'str': 'String', 'bool': 'Boolean'}[k]
  > 
  > def rand_ty(r, depth):
  >     if depth == 0 or r.below(3) == 0: return r.pick(SCALARS)
  >     sub = lambda: rand_ty(r, depth - 1)
  >     k = r.below(6)
  >     if k == 0: return ('tup', (sub(), sub()))
  >     if k == 1: return ('tup', (sub(),))
  >     if k == 2: return ('rec', (('a', sub()), ('b', sub())))
  >     if k == 3: return opt(sub())
  >     if k == 4: return W
  >     return ('var', (('A', sub()), ('B', None)))
  > 
  > # ---- パターン ----
  > # パターンは '_'、('lit', 表記)、('tup'|'rec'|'con', …) のどれかである
  > # 先頭の 8 個は、値が 0 か 1 になる表記である(-0xFFFFFFFF は Int32 では 1、Int64 では -4294967295)
  > INTS = ['0', '0b0', '0o0', '-0', '1', '0b1', '-0xFFFFFFFF', '0x1', '0x0', '-0b0', '0o1', '01', '2', '0b1_0', '3', '0o3']
  > NEAR = ['0xFFFFFFFF', '-1', '-0b11111111111111111111111111111110', '0x7FFFFFFF', '0x80000000']
  > LITS = {
  >     'i32': INTS + ['1i32', '0b0i32'] + NEAR + ['-2147483648', '0o37777777777'],
  >     'i64': INTS + ['1i64', '0o0i64', '0x1f64', '8036'] + NEAR
  >            + ['4294967295', '0xFFFFFFFFFFFFFFFF', '-0xFFFFFFFFFFFFFFFF', '0x7FFFFFFFFFFFFFFF',
  >               '9007199254740992', '9007199254740993'],
  >     'f64': ['0.0', '-0.0', '0f64', '-0f64', '0.', '0e0', '1.0', '1f64', '1.', '10e-1', '1.f64', '2.0', '2f64',
  >             '0.1', '0.10000000000000002', '9007199254740993f64', '9007199254740992f64', '1_0f64', '10.0'],
  >     'str': ['""', '"a"', '"aa"', '"b"', '"あ"'], 'bool': ['true', 'false'],
  > }
  > 
  > def rand_pat(r, t):
  >     if r.below(5) == 0: return '_'
  >     k = t[0]
  >     if k in LITS:
  >         # 同じ値の別の表記が重なりやすいように、半分は最初の 8 個から選ぶ
  >         ls = LITS[k]
  >         return ('lit', r.pick(ls[:8] if r.below(2) else ls))
  >     if k == 'tup': return ('tup', tuple(rand_pat(r, u) for u in t[1]))
  >     if k == 'rec': return ('rec', tuple((l, rand_pat(r, u)) for l, u in t[1]))
  >     if k == 'data':
  >         c, us = r.pick(t[2])
  >         return ('con', c, tuple(rand_pat(r, u) for u in us))
  >     l, u = r.pick(t[1])
  >     return ('con', '#' + l, (rand_pat(r, u),) if u else ())
  > 
  > def commas(xs): return ', '.join(xs) + (',)' if len(xs) == 1 else ')')
  > 
  > def show_pat(p):
  >     if p == '_': return '_'
  >     if p[0] == 'lit': return p[1]
  >     if p[0] == 'tup': return '(' + commas([show_pat(q) for q in p[1]])
  >     if p[0] == 'rec': return '{' + ', '.join(f'{l} = {show_pat(q)}' for l, q in p[1]) + '}'
  >     return p[1] + ('(' + ', '.join(map(show_pat, p[2])) + ')' if p[2] else '')
  > 
  > def cases(seed, n):
  >     r = Rng(seed)
  >     out = []
  >     for _ in range(n):
  >         t = rand_ty(r, 2)
  >         out.append((t, [(rand_pat(r, t), r.below(6) == 0) for _ in range(1 + r.below(5))]))
  >     return out
  > 
  > def clauses(cs): return '\n'.join(f'  case {show_pat(p)}{" if b" if g else ""} => {i}' for i, (p, g) in enumerate(cs))
  > 
  > # ---- 値と照合(LangSpec §4.2、§4.3、§11.1)----
  > def read_int(s, bits):
  >     s = s.replace('_', '')
  >     for suf in ('i32', 'i64'):
  >         if s.endswith(suf): s = s[:-3]
  >     neg, s = s.startswith('-'), s.lstrip('-')
  >     base = {'0x': 16, '0o': 8, '0b': 2}.get(s[:2], 10)
  >     v = int(s[2:] if base != 10 else s, base)
  >     # 10 進のほかは、型のビット幅の並びとして読み、最上位のビットを符号とみなす
  >     if base != 10: v = wrap(v, bits)
  >     return wrap(-v if neg else v, bits)
  > 
  > def wrap(v, bits): return (v + 2**(bits - 1)) % 2**bits - 2**(bits - 1)
  > 
  > def read_lit(s, t):
  >     if t == I32: return read_int(s, 32)
  >     if t == I64: return read_int(s, 64)
  >     if t == F64: return float(s.replace('_', '').removesuffix('f64'))
  >     return s == 'true' if t == BOOL else s[1:-1]
  > 
  > def matches(p, v, t):
  >     if p == '_': return True
  >     k = t[0]
  >     if p[0] == 'lit': return read_lit(p[1], t) == v
  >     if k == 'tup': return all(matches(q, x, u) for q, x, u in zip(p[1], v, t[1]))
  >     if k == 'rec': return all(matches(q, x, u) for (_, q), x, (_, u) in zip(p[1], v, t[1]))
  >     c, us = field_tys(t, v[0])
  >     return p[1] == c and all(matches(q, x, u) for q, x, u in zip(p[2], v[1], us))
  > 
  > def field_tys(t, c):
  >     if t[0] == 'data': return c, dict(t[2])[c]
  >     u = dict(t[1])[c[1:]]
  >     return c, (u,) if u else ()
  > 
  > def chosen(cs, v, b, t): return next((i for i, (p, g) in enumerate(cs) if (b or not g) and matches(p, v, t)), -1)
  > 
  > def show_val(v, t):
  >     k = t[0]
  >     if k in ('i32', 'i64'): return f'{v}{k}'
  >     if k == 'f64': return '(0.0 / 0.0)' if math.isnan(v) else repr(v)
  >     if k == 'str': return f'"{v}"'
  >     if k == 'bool': return str(v).lower()
  >     if k == 'tup': return '(' + commas([show_val(x, u) for x, u in zip(v, t[1])])
  >     if k == 'rec': return '{' + ', '.join(f'{l} = {show_val(x, u)}' for x, (l, u) in zip(v, t[1])) + '}'
  >     c, us = field_tys(t, v[0])
  >     return c + ('(' + ', '.join(show_val(x, u) for x, u in zip(v[1], us)) + ')' if us else '')
  > 
  > # 位置ごとに、どのリテラルの組み合わせも区別できるだけの値を集める。
  > # その位置に現れるリテラルの値と、どれとも違う値 1 つである。
  > # Float64 では NaN を足し、String では空文字列を足す
  > def domain(t, ps):
  >     k = t[0]
  >     ps = [p for p in ps if p != '_']
  >     if k in LITS:
  >         vs = [read_lit(p[1], t) for p in ps]
  >         if k == 'bool': return [False, True]
  >         if k == 'str': return uniq(vs + ['', 'zz'])
  >         if k == 'f64': return uniq(vs + [777.25, 0.0, -0.0, math.nan])
  >         return uniq(vs + [0, 777])
  >     if k == 'tup': return list(product(*[domain(u, [p[1][i] for p in ps]) for i, u in enumerate(t[1])]))
  >     if k == 'rec': return list(product(*[domain(u, [p[1][i][1] for p in ps]) for i, (_, u) in enumerate(t[1])]))
  >     out = []
  >     for c in ([c for c, _ in t[2]] if k == 'data' else ['#' + l for l, _ in t[1]]):
  >         us = field_tys(t, c)[1]
  >         subs = [domain(u, [p[2][i] for p in ps if p[1] == c]) for i, u in enumerate(us)]
  >         out += [(c, x) for x in product(*subs)]
  >     return out
  > 
  > def uniq(xs): return list({repr(x): x for x in xs}.values())
  > 
  > # ---- 反例を値に直す ----
  > # 反例の表記を型に従って読み、`_` を、その位置の値の集まり(domain)のすべてに置き換える。
  > # `_` は「ここはどの値でも漏れる」という意味なので、どれに置き換えても、どの節にも一致してはならない
  > def concretize(s, t, ps):
  >     vals, rest = parse_cx(s, t, ps)
  >     assert rest == '', f'反例を最後まで読めない: {s!r} の {rest!r}'
  >     return vals
  > 
  > def parse_cx(s, t, ps):
  >     ps = [p for p in ps if p != '_']
  >     k = t[0]
  >     if s.startswith('_'): return domain(t, ps), s[1:]
  >     if k == 'str':
  >         e = s.index('"', 1)
  >         return [s[1:e]], s[e + 1:]
  >     if k in LITS:
  >         e = next((i for i, c in enumerate(s) if c in ',)}'), len(s))
  >         return [read_lit(s[:e], t)], s[e:]
  >     if k == 'tup':
  >         parts, s = parse_list(s[1:], [(u, [p[1][i] for p in ps]) for i, u in enumerate(t[1])])
  >         return list(product(*parts)), s.removeprefix(',').removeprefix(')')
  >     if k == 'rec':
  >         parts, s = [], s[1:]
  >         for i, (l, u) in enumerate(t[1]):
  >             s = s.removeprefix(', ')
  >             assert s.startswith(l + ' = '), s
  >             vs, s = parse_cx(s[len(l) + 3:], u, [p[1][i][1] for p in ps])
  >             parts.append(vs)
  >         return list(product(*parts)), s.removeprefix('}')
  >     e = next((i for i, c in enumerate(s) if c in '(,)}'), len(s))
  >     c, s = s[:e], s[e:]
  >     us = field_tys(t, c)[1]
  >     # ペイロードのないヴァリアントは空のレコードを持つので、反例は #B とも #B(_) とも出る
  >     if not us: return [(c, ())], s.removeprefix('(_)')
  >     parts, s = parse_list(s[1:], [(u, [p[2][i] for p in ps if p[1] == c]) for i, u in enumerate(us)])
  >     return [(c, x) for x in product(*parts)], s.removeprefix(')')
  > 
  > def parse_list(s, items):
  >     parts = []
  >     for u, ps in items:
  >         vs, s = parse_cx(s.removeprefix(', '), u, ps)
  >         parts.append(vs)
  >     return parts, s
  > 
  > # ---- 報告を確かめる ----
  > CX, UNREACH = 'match が非網羅的です。たとえば ', ' 節は到達不能です(冗長)'
  > 
  > def read_report(text, n):
  >     cur, rep = None, [[None, set()] for _ in range(n)]
  >     for line in text.splitlines():
  >         if line.startswith('f') and ' : ' in line: cur = int(line[1:line.index(' ')])
  >         elif line.startswith('⚠ ' + CX): rep[cur][0] = line[len('⚠ ' + CX):-len(' が漏れています')]
  >         elif line.startswith('⚠ 第 ') and line.endswith(UNREACH): rep[cur][1].add(int(line[4:-len(UNREACH)]) - 1)
  >         elif line.startswith(('⚠', '!')): sys.exit('予期しない行: ' + line)
  >     return rep
  > 
  > # 見逃してよい冗長な節。LangSpec の範囲で同じ値でも、Int32 と Int64 の片方でしか同じにならない
  > # 整数の表記の組があるときだけ、報告がなくてもよい
  > def may_miss(t, ps):
  >     ps = [p for p in ps if p != '_']
  >     k = t[0]
  >     if k in ('i32', 'i64'):
  >         bits, other = (32, 64) if k == 'i32' else (64, 32)
  >         def rd(s, b):
  >             body = s.removesuffix('i32').removesuffix('i64').replace('_', '')
  >             neg, u = body.startswith('-'), body.lstrip('-')
  >             if u[:2] in ('0x', '0o', '0b'): return read_int(s, b) if int(u, 0) < 2**b else None
  >             return int(body) if -2**(b - 1) <= int(body) < 2**(b - 1) else None
  >         lits = uniq([p[1] for p in ps])
  >         return any(rd(a, bits) == rd(b, bits) and rd(a, other) != rd(b, other) for a in lits for b in lits)
  >     if k in LITS: return False
  >     if k == 'tup': return any(may_miss(u, [p[1][i] for p in ps]) for i, u in enumerate(t[1]))
  >     if k == 'rec': return any(may_miss(u, [p[1][i][1] for p in ps]) for i, (_, u) in enumerate(t[1]))
  >     for c in ([c for c, _ in t[2]] if k == 'data' else ['#' + l for l, _ in t[1]]):
  >         for i, u in enumerate(field_tys(t, c)[1]):
  >             if may_miss(u, [p[2][i] for p in ps if p[1] == c]): return True
  >     return False
  > 
  > # 1 つの match の報告 (反例, 到達不能の節) を調べ、誤りの説明の並びと、照合し直す値の並びを返す
  > def judge(t, cs, cx, dead):
  >     ps = [p for p, _ in cs]
  >     dom = domain(t, ps)
  >     err = []
  >     uncovered = [v for v in dom if chosen(cs, v, False, t) < 0]
  >     # ガードは節ごとに独立とみなす。前の節のうち、覆うのはガードのないものだけである
  >     reached = {i for i, p in enumerate(ps) for v in dom
  >                if matches(p, v, t) and not any(not g and matches(q, v, t) for q, g in cs[:i])}
  >     probe = []
  >     if cx is None:
  >         if uncovered: err.append(f'網羅的とみなしたが {show_val(uncovered[0], t)} が漏れる')
  >     else:
  >         probe = concretize(cx, t, ps)
  >         for v in probe:
  >             i = chosen(cs, v, False, t)
  >             if i >= 0:
  >                 err.append(f'反例 {cx} の値 {show_val(v, t)} は第 {i + 1} 節に一致する')
  >                 break
  >     # パターンが 1 つの項目には、節の番号の付いた報告がない
  >     for i in range(len(cs)):
  >         if i in dead and i in reached: err.append(f'第 {i + 1} 節には到達できるのに、到達不能と報告した')
  >         if i not in dead and i not in reached and len(cs) > 1 and not may_miss(t, ps):
  >             err.append(f'第 {i + 1} 節の冗長を見逃した')
  >     step = max(1, len(probe) // 3)
  >     step2 = max(1, len(dom) // 4)
  >     return err, uniq(probe[::step][:3] + dom[::step2][:4])
  > 
  > def main(argv):
  >     cmd, seed, n = argv[0], int(argv[1]), int(argv[2])
  >     cs = cases(seed, n)
  >     if cmd == 'gen':
  >         print(DECLS, end='')
  >         for i, (t, c) in enumerate(cs): print(f'let f{i}(x: {show_ty(t)}, b: Boolean): Int32 = x match {{\n{clauses(c)}\n}}')
  >         return
  >     rep = read_report(open(argv[3]).read(), n)
  >     probes = []
  >     bad = 0
  >     for i, (t, c) in enumerate(cs):
  >         err, vs = judge(t, c, rep[i][0], rep[i][1])
  >         for e in err: print(f'誤り f{i}: {e}\n{clauses(c)}', file=sys.stderr)
  >         bad += len(err)
  >         probes += [(i, v, b, chosen(c, v, b, t)) for v in vs for b in (False, True)]
  >     if cmd == 'plan':
  >         # 最後に、どの値も受け取る節 -1 を足して、どの節にも一致しないことを値で表す
  >         print(DECLS, end='')
  >         for i, (t, c) in enumerate(cs):
  >             print(f'let f{i}(x: {show_ty(t)}, b: Boolean): Int32 = x match {{\n{clauses(c)}\n  case _ => -1\n}}')
  >         for i, v, b, _ in probes: print(f'echoln(show(f{i}({show_val(v, cs[i][0])}, {str(b).lower()})))')
  >         return
  >     got = [l for l in open(argv[4]).read().split('\n') if l and not l.startswith('⚠')]
  >     if len(got) != len(probes): sys.exit(f'出力は {len(probes)} 行のはずが {len(got)} 行')
  >     for (i, v, b, want), g in zip(probes, got):
  >         if int(g) != want:
  >             bad += 1
  >             print(f'誤り f{i}: {show_val(v, cs[i][0])} は節 {want} のはずが {g}', file=sys.stderr)
  >     print(f'警告の誤り {bad} 件')
  > 
  > main(sys.argv[1:])
  > PY
  $ python3 oracle.py gen 7 60 > warn.kel
  $ diktor --type-check warn.kel > warn.out
  $ python3 oracle.py plan 7 60 warn.out > run.kel
  $ diktor run.kel > run.out 2> /dev/null
  $ python3 oracle.py check 7 60 warn.out run.out
  警告の誤り 0 件
