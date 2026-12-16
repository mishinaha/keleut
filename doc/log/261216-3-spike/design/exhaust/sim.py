# 検査のアルゴリズム(exhaust.ml の missing / useful)を写した模型。ビルドせずに、キーの案を比べるために使う。
#   sim.py MODE SEED N > OUT   MODE は old(今のキー)、key(案のキー。候補もキー全体で比べる)、new(案のキー。候補は成分ごと)。
#   bad32 と badsuf は、gen.py が誤りを見つけることを確かめるための、わざと壊した変種である
# old の出力が diktor --type-check の警告の行と一致することを、先に確かめてから使う
import re, sys
src = open(__file__.replace('sim.py', 'gen.py')).read().replace('main(sys.argv[1:])\n', '')
exec(src)
MODE = sys.argv[1]
FL = re.compile(r'-?\d+(\.\d*)?([eE][+-]?\d+)?$')

def oint(s, b):          # OCaml の Int32/Int64.of_string_opt
    neg, u = s.startswith('-'), s.lstrip('-')
    if u[:2] in ('0x', '0o', '0b'):
        v = int(u, 0)
        if v >= 2**b: return None
        v = wrap(v, b); return wrap(-v if neg else v, b)
    if not re.fullmatch(r'[\d_]+', u): return None
    v = int(u); v = -v if neg else v
    return v if -2**(b - 1) <= v < 2**(b - 1) else None

def oflt(s):             # OCaml の float_of_string_opt
    t = s.replace('_', ''); neg, u = t.startswith('-'), t.lstrip('-')
    if u.startswith('0x'): return -float(int(u, 16)) if neg else float(int(u, 16))
    return float(t) + 0.0 if FL.match(t) else None

def split(s):            # 字句解析と同じ所で接尾辞を分ける
    u = s.lstrip('-'); radix = u[:2] in ('0x', '0o', '0b')
    for suf in (('i32', 'i64') if radix else ('i32', 'i64', 'f64')):
        if s.endswith(suf): return s[:-3], suf
    return s, ''

def key(s):
    body, suf = split(s)
    isf = suf == 'f64' or (body.lstrip('-')[:2] not in ('0x', '0o', '0b') and any(c in body for c in '.eE'))
    if MODE == 'bad32': return ('F', oflt(body)) if isf else ('I', oint(body, 32), 0)   # 壊した変種: Int32 だけで読む
    if MODE == 'badsuf' and s.endswith('f64'): return ('F', float(int(s[:-3], 0)) if '0x' in s else oflt(s[:-3]))   # 壊した変種: 本文の末尾で種別を決める
    if MODE == 'old': return (oint(body, 32), oint(body, 64), oflt(body))
    return ('F', oflt(body)) if isf else ('I', oint(body, 32), oint(body, 64))

def conv(p, t):
    if p == '_': return '_'
    if p[0] == 'lit':
        if t == STR: return (('S', p[1][1:-1]), ())
        if t == BOOL: return (('B', p[1] == 'true'), ())
        return (('N', key(p[1])), ())
    if p[0] == 'tup': return (('R',), tuple(conv(q, u) for q, u in zip(p[1], t[1])))
    if p[0] == 'rec': return (('R',), tuple(conv(q, u) for (_, q), (_, u) in zip(p[1], t[1])))
    us = field_tys(t, p[1])[1]
    if not us and p[1][0] == '#': return (('C', p[1]), ((('R',), ()),))
    return (('C', p[1]), tuple(conv(q, u) for q, u in zip(p[2], us)))

UNIT = ('tup', ())
def subs(c, t):
    if c[0] == 'R': return list(t[1]) if t[0] == 'tup' else [u for _, u in t[1]]
    if c[0] == 'C':
        us = list(field_tys(t, c[1])[1])
        return us or ([UNIT] if c[1][0] == '#' else [])
    return []

def sig(t):
    if t == BOOL: return [('B', True), ('B', False)]
    if t[0] in ('tup', 'rec'): return [('R',)]
    if t[0] == 'data': return [('C', c) for c, _ in t[2]]
    if t[0] == 'var': return [('C', '#' + l) for l, _ in t[1]]

def spec(c, n, rows):
    return [(['_'] * n if r[0] == '_' else list(r[0][1])) + r[1:] for r in rows if r[0] == '_' or r[0][0] == c]
def dflt(rows): return [r[1:] for r in rows if r[0] == '_']
def roots(rows): return [r[0][0] for r in rows if r[0] != '_']

def witness(used, t):
    nums = [c[1] for c in used if c[0] == 'N']; txt = [c[1] for c in used if c[0] == 'S']
    if txt:
        i = 0
        while 'a' * i in txt: i += 1
        return (('S', 'a' * i), ())
    if not nums: return '_'
    i = 0
    while True:
        s = f'{i}.0' if t == F64 else str(i)
        hit = any(k[1] == i if k[0] == 'F' else i in k[1:] for k in nums) if MODE == 'new' else key(s) in nums
        if not hit: return (('D', s), ())
        i += 1

def missing(rows, tys):
    if not tys: return None if rows else []
    t, g, used = tys[0], sig(tys[0]), roots(rows)
    if g is not None and all(c in used for c in g):
        for c in g:
            us = subs(c, t)
            w = missing(spec(c, len(us), rows), us + tys[1:])
            if w is not None: return [(c, tuple(w[:len(us)]))] + w[len(us):]
        return None
    w = missing(dflt(rows), tys[1:])
    if w is None: return None
    if g is None: return [witness(used, t)] + w
    c = next(c for c in g if c not in used)
    return [(c, ('_',) * len(subs(c, t)))] + w

def useful(rows, q, tys):
    if not tys: return not rows
    t, g, used = tys[0], sig(tys[0]), roots(rows)
    if q[0] != '_':
        c = q[0][0]; us = subs(c, t)
        return useful(spec(c, len(us), rows), list(q[0][1]) + q[1:], us + tys[1:])
    if g is not None and all(c in used for c in g):
        return any(useful(spec(c, len(subs(c, t)), rows), ['_'] * len(subs(c, t)) + q[1:], subs(c, t) + tys[1:]) for c in g)
    return useful(dflt(rows), q[1:], tys[1:])

def shw(w, t):
    if w == '_': return '_'
    c, xs = w
    if c[0] == 'S': return f'"{c[1]}"'
    if c[0] == 'B': return str(c[1]).lower()
    if c[0] == 'D': return c[1]
    ss = [shw(x, u) for x, u in zip(xs, subs(c, t))]
    if c[0] == 'R':
        if not ss: return '()'
        if t[0] == 'tup': return '(' + commas(ss)
        return '{' + ', '.join(f'{l} = {s}' for (l, _), s in zip(t[1], ss)) + '}'
    if ss == ['()']: ss = []
    return c[1] + ('(' + ', '.join(ss) + ')' if ss else '')

for i, (t, cs) in enumerate(cases(int(sys.argv[2]), int(sys.argv[3]))):
    print(f'f{i} : -')
    rows = [([conv(p, t)], g) for p, g in cs]
    w = missing([r for r, g in rows if not g], [t])
    if w is not None: print('⚠ match が非網羅的です。たとえば ' + shw(w[0], t) + ' が漏れています')
    for j, (r, _) in enumerate(rows):
        if not useful([r2 for r2, g in rows[:j] if not g], r, [t]):
            print(f'⚠ 第 {j + 1} 節は到達不能です(冗長)' if len(rows) > 1 else '⚠ このパターンには一致する値がありません')
