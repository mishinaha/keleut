import random,sys,subprocess,os
from concurrent.futures import ThreadPoolExecutor
P=os.path.expanduser('~/keleut-runs'); OLD=P+'/261216-plan/bin-v5/diktor'; NEW=os.environ.get('NEW') or P+'/261217-plan/bin-v3/diktor'
seed,N=int(sys.argv[1]),int(sys.argv[2]); 
# types: ('i',)('s',)('b',) ('v',{label:ty|None}) ('r',{l:ty}) ('o',t) ('l',t) ('t',a,b) ('w',t)
def ty(R,d):
    k=R.choice('isbvvvvrotlw' if d>0 else 'isbvvv')
    if k in'isb': return (k,)
    if k=='v': return ('v',{l:(ty(R,d-1) if R.random()<.5 and d>0 else None) for l in R.sample('ABCD',R.randint(1,3))})
    if k=='r': return ('r',{l:ty(R,d-1) for l in R.sample('abcd',R.randint(1,3))})
    if k=='t': return ('t',ty(R,d-1),ty(R,d-1))
    return (k,ty(R,d-1))
def sh(R,t):
    k=t[0]
    if k in'isb': return {'i':'Int32','s':'String','b':'Boolean'}[k]
    if k=='v':
        its=list(t[1].items()); R.shuffle(its); return '('+' | '.join('#'+l+(f'({sh(R,x)})' if x else '') for l,x in its)+')' if len(its)>1 else '#'+its[0][0]+(f'({sh(R,its[0][1])})' if its[0][1] else '')
    if k=='r':
        its=list(t[1].items()); R.shuffle(its); return '{'+', '.join(f'{l}: {sh(R,x)}' for l,x in its)+'}'
    if k=='t': return f'({sh(R,t[1])}, {sh(R,t[2])})'
    return {'o':'Option','l':'List','w':'W'}[k]+'['+sh(R,t[1])+']'
def val(R,t):
    k=t[0]
    if k=='i': return R.randint(0,2)
    if k=='s': return 's'+R.choice('pq')
    if k=='b': return R.random()<.5
    if k=='v': l=R.choice(list(t[1])); return (l,val(R,t[1][l]) if t[1][l] else None)
    if k=='r': return {l:val(R,x) for l,x in t[1].items()}
    if k=='t': return (val(R,t[1]),val(R,t[2]))
    if k=='o': return None if R.random()<.3 else [val(R,t[1])]
    if k=='l': return [val(R,t[1]) for _ in range(R.randint(0,2))]
    return [val(R,t[1])]
def ex(R,t,v):
    k=t[0]; w=R.random()
    if w<.06: return f'id({ex(R,t,v)})'
    if w<.09: return '{ let q = '+ex(R,t,v)+'; q }'
    if w<.12: return f'(if true then {ex(R,t,v)} else {ex(R,t,val(R,t))})'
    if k=='i': return str(v)
    if k=='s': return '"'+v+'"'
    if k=='b': return 'true' if v else 'false'
    if k=='v': return '#'+v[0]+(f'({ex(R,t[1][v[0]],v[1])})' if t[1][v[0]] else '')
    if k=='r':
        its=list(v.items()); R.shuffle(its); return '{'+', '.join(f'{l} = {ex(R,t[1][l],x)}' for l,x in its)+'}'
    if k=='t': return f'({ex(R,t[1],v[0])}, {ex(R,t[2],v[1])})'
    if k=='o': return 'None' if v is None else f'Some({ex(R,t[1],v[0])})'
    if k=='l':
        s='Nil'
        for x in reversed(v): s=f'Cons({ex(R,t[1],x)}, {s})'
        return s
    return f'MkW({ex(R,t[1],v[0])})'
PRE='''newtype W[A] = MkW(A)
type instance [A: Eq] Eq[W[_]] {
  let eq(p, q) = p match { case MkW(x) => q match { case MkW(y) => x == y } }
}
let id[T](x: T): T = x
let same[A: Eq](x: A, y: A): Boolean = x == y
let ap[A, B](x: A, f: (A) => B): B = f(x)
'''
def prog(seed):
    R=random.Random(seed); out=[PRE]; exp=[]
    for i in range(R.randint(1,2)):
        t=ty(R,2); n=R.randint(1,3); vs=[val(R,t) for _ in range(n)]
        body=[]; names=[]; pins=[]
        for j in range(n):
            if R.random()<.4: names.append((f'p{j}',vs[j],True))
            else:
                m=R.random()
                if m<.5: body.append(f'let u{j} = id({ex(R,t,vs[j])})')
                else: body.append(f'let u{j}: {sh(R,t)} = {ex(R,t,vs[j])}')
                if m<.5 and R.random()<.85: pins.append(f'let z{j}: {sh(R,t)} = u{j}')
                names.append((f'u{j}',vs[j],False))
        res=[]; st=[]
        for q in range(R.randint(1,4)):
            def side():
                if R.random()<.45:
                    a=R.choice(names); return a[0],a[1]
                v=val(R,t) if R.random()<.5 else R.choice(vs); return ex(R,t,v),v
            (a,va),(b,vb)=side(),side(); o=va==vb; m=R.random()
            if m<.35: e=f'{a} == {b}'
            elif m<.5: e=f'{a} != {b}'; o=not o
            elif m<.65: e=f'same({a}, {b})'
            elif m<.75: e=f'ap({a}, fn(k) => k == {b})'
            elif m<.85: e=f'({a}, 1) == ({b}, 1)'
            else: e='{ let g(k) = '+f'k == {b}; g({a})'+' }'
            if R.random()<.3: st.append(e)
            st.append(f'let r{q} = {e}'); res.append((f'r{q}',o))
        # insert pins at random
        for p in pins: st.insert(R.randint(0,len(st)),p)
        rec=R.random()<.3
        ps=[x for x in names if x[2]]
        sg=', '.join(f'{x[0]}: {sh(R,t)}' if R.random()<.8 else x[0] for x in ps)
        acc=' + '.join(f'(if {r} then {2**i2} else 0)' for i2,(r,_) in enumerate(res))
        if rec:
            out.append(f'let rec f{i}({sg}): Int32 = {{\n  '+'\n  '.join(body+st)+f'\n  {acc}\n}}\nand h{i}({", ".join(x[0] for x in ps)}) = f{i}({", ".join(x[0] for x in ps)})')
        else: out.append(f'let f{i}({sg}) = {{\n  '+'\n  '.join(body+st)+f'\n  {acc}\n}}')
        out.append(f'echoln(show({"h" if rec else "f"}{i}({", ".join(ex(R,t,x[1]) for x in ps)})))')
        exp.append(sum(2**i2 for i2,(_,o) in enumerate(res) if o))
    return '\n'.join(out)+'\n',''.join(f'{e}\n' for e in exp).encode()
def run(b,m,f):
    p=subprocess.run(['timeout','30',b]+m+[f],capture_output=True); return p.returncode,p.stdout,p.stderr
def one(i):
    s,e=prog(seed*1000000+i); f=f'g{i}.kel'; open(f,'w').write(s)
    o=run(OLD,[],f); n=run(NEW,[],f); v=run(NEW,['--via-ir'],f); bad=[]
    if o[0]==0:
        if o!=n: bad.append('REGR')
        if run(OLD,['--type-check'],f)!=run(NEW,['--type-check'],f): bad.append('TYPES')
    if n!=v: bad.append('VIA')
    if n[0]==0 and n[1]!=e: bad.append('SEM')
    if n[0] not in(0,1) or b'BUG' in n[1]+n[2] or '内部'.encode() in n[1]+n[2]: bad.append('BUG%d'%n[0])
    if bad: print(bad,f,n,v,e)
    elif n[0]==1 and o[0]==1 and o!=n and '制約'.encode() not in n[2]: pass
    if not bad and not(n[0] and i<int(os.environ.get('KEEP',0))): os.remove(f)
    return o[0],n[0],(n[1]+n[2]).decode()[:0 if n[0]==0 else 400]
import collections
with ThreadPoolExecutor(4) as x: rs=list(x.map(one,range(N)))
print(collections.Counter((a,b) for a,b,_ in rs))
import re
c=collections.Counter(re.sub(r'.*エラー: ','',m)[:0]+('行' if '行が閉じて' in m else '頭' if '先頭' in m else m[-160:]) for a,b,m in rs if b)
print(c.most_common(12))
