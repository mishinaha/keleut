import random,sys,subprocess,os,collections,re
BADM=bool(os.environ.get('BAD'))
src=open(__import__('os').path.join(__import__('os').path.dirname(__import__('os').path.abspath(__file__)),'gen-eq.py')).read().split('def prog(seed)')[0]
src=src.replace("{'i':'Int32'","{'i':'Nq'").replace("if k=='i': return str(v)","if k=='i': return f'MkNq({v})'")
exec(src)
PRE=PRE+'''newtype Nq = MkNq(Int32)
let k1[A, E](f: (Int32) => A @ E): A @ E = f(1)
effect Ask = { ask: () => Int32 }
type class C[A] { val mm: (A) => Int32 }
'''
def run(b,m,f):
    p=subprocess.run(['timeout','30',b]+m+[f],capture_output=True); return p.returncode,p.stdout,p.stderr
def prog(seed):
    R=random.Random(seed); out=[PRE]; exp=0
    mode=R.choice(['fun','fun','rec','inst','mod','top'])
    t=ty(R,2)
    while "('i',)" not in str(t): t=ty(R,2)
    n=R.randint(1,3); vs=[val(R,t) for _ in range(n)]
    names=[]; body=[]; pins=[]; params=[]
    cnt=[0]; res=[]
    def fresh(p): cnt[0]+=1; return f'{p}{cnt[0]}'
    for j in range(n):
        if R.random()<.5 and mode not in('top','mod'):
            an=R.random()<.4; params.append((f'p{j}'+(f': {sh(R,t)}' if an else ''),vs[j]))
            if not an or mode=='inst': pins.append(f'let z{j}: {sh(R,t)} = p{j}')
            names.append((f'p{j}',vs[j]))
        else:
            body.append(f'let u{j} = id({ex(R,t,vs[j])})'); pins.append(f'let z{j}: {sh(R,t)} = u{j}' if R.random()<.7 else f'let z{j} = same(u{j}, idt(u{j}))')
            names.append((f'u{j}',vs[j]))
    out.append(f'let idt(x: {sh(R,t)}): {sh(R,t)} = x')
    def cmp(scope):
        a,va=R.choice(scope)
        if R.random()<.4: b,vb=R.choice(scope)
        else: vb=val(R,t) if R.random()<.5 else R.choice(vs); b=ex(R,t,vb)
        if R.random()<.5: a,va,b,vb=b,vb,a,va
        o=va==vb; m=R.random()
        if m<.3: return f'{a} == {b}',o
        if m<.4: return f'{a} != {b}',not o
        if m<.55: return f'same({a}, {b})',o
        if m<.65: return f'ap({a}, fn(k) => k == {b})',o
        if m<.75: return f'({a}, 1) == ({b}, 1)',o
        if m<.8: return f'Some({a}) == Some({b})',o
        if m<.85: return f'MkW({a}) == MkW({b})',o
        if m<.9: return f'[x = {a}]'.replace('[','{').replace(']','}')+f' == '+'{x = '+b+'}',o
        return '{a = '+a+', b = 2} == {b = 2, a = '+b+'}',o
    def bexp(scope,d):
        m=R.random()
        if d<=0 or m<.4: return cmp(scope)
        k=fresh('kk')
        if m<.5:
            e,o=bexp(scope,d-1); g=fresh('g'); tp=R.choice(['','[T]','[T: Eq]']); pr='y: T' if tp else R.choice(['','y'])
            own=' && y == y' if pr and tp!='[T]' and R.random()<.5 and tp else ''
            return '{ let '+g+tp+f'({pr}) = {{ {e} }}{own}; {g}({"1" if pr else ""}) }}',o
        if m<.6:
            a,va=R.choice(scope); e,o=bexp(scope+[(k,va)],d-1); g=fresh('g')
            return f'{{ let {g}({k}: {sh(R,t)}) = {{ {e} }}; {g}({a}) }}',o
        if m<.67:
            e,o=bexp(scope,d-1); g=fresh('g'); h=fresh('h')
            return f'{{ let rec {g}(n) = if n == 0 then {{ {e} }} else {h}(n - 1)\n and {h}(n) = {g}(n)\n {g}(2) }}',o
        if m<.73:
            e,o=bexp(scope,d-1); return f'{{ with q = k1()\n {e} }}',o
        if m<.8:
            e,o=bexp(scope,d-1); e2,o2=bexp(scope,d-1)
            return f'({{ let a = perform Ask.ask(); a == 5 && {{ {e} }} }} handle {{\n case Ask.ask() => {{ let w = {e2}; resume(5) && w }}\n case return(v) => v\n }})',o and o2
        if m<.87:
            e,o=bexp(scope,d-1); e2,o2=bexp(scope,d-1); r=fresh('r')
            return f'{{ let {r} = {e}; {e2}; {r} }}',o
        if m<.93:
            e,o=bexp(scope,d-1); e2,o2=bexp(scope,d-1); r=fresh('r'); s=fresh('s')
            return f'{{ let ({r}, {s}) = ({e}, {e2}); {r} && {s} }}',o and o2
        e,o=bexp(scope,d-1); f=fresh('f')
        return f'{{ let {f} = fn() => {{ {e} }}; {f}() }}',o
    st=[]; acc=[]
    for q in range(R.randint(1,4)):
        e,o=bexp(names,R.randint(0,3)); st.append(f'let r{q} = {e}'); acc.append(f'(if r{q} then {2**q} else 0)'); exp+=2**q*o
    for p in pins: st.insert(R.randint(0,len(st)),p)
    blk='\n  '.join(body+st+[' + '.join(acc)])
    ps=', '.join(p for p,_ in params); ar=', '.join(ex(R,t,v) for _,v in params)
    if mode=='fun': out.append(f'let f({ps}) = {{\n  {blk}\n}}\necholn(show(f({ar})))')
    elif mode=='rec': out.append(f'let rec f({ps}) = {{\n  {blk}\n}}\nand h({", ".join(p.split(":")[0] for p,_ in params)}) = f({", ".join(p.split(":")[0] for p,_ in params)})\necholn(show(h({ar})))')
    elif mode=='inst':
        pre=f'let {"(" if len(params)>1 else ""}{", ".join(p.split(":")[0] for p,_ in params)}{")" if len(params)>1 else ""} = id(({ar}))\n  ' if params else ''
        out.append(f'newtype Z = MkZ\ntype instance C[Z] {{ let mm(zz) = {{\n  {pre}{blk}\n}}\n}}\necholn(show(mm(MkZ)))')
    elif mode=='mod': out.append(f'module M {{ let v = {{\n  {blk}\n}}\n pub let g(): Int32 = v }}\necholn(show(M.g()))')
    else: out.append(f'let v = {{\n  {blk}\n}}\necholn(show(v))')
    return '\n'.join(out)+'\n',f'{exp}\n'.encode()
os.makedirs(f'b{seed}',exist_ok=True); os.chdir(f'b{seed}')
def one(i):
    s,e=prog(seed*1000000+i); f=f'g{i}.kel'; open(f,'w').write(s)
    o=run(OLD,[],f); n=run(NEW,[],f); bad=[]
    if o[0]==0 and o!=n: bad.append('REGR')
    if n[0]==0:
        v=run(NEW,['--via-ir'],f)
        if v!=n: bad.append('VIA')
        if n[1]!=e: bad.append('SEM')
    else: bad.append('REJ%d'%n[0])
    if not bad: os.remove(f)
    return o[0],n[0],bad,f,(n[1]+n[2]).decode()[:300]
with ThreadPoolExecutor(3) as x: rs=list(x.map(one,range(N)))
print(collections.Counter((a,b,tuple(c)) for a,b,c,_,_ in rs))
c=collections.defaultdict(list)
for a,b,bad,f,m in rs:
    if bad: c[(tuple(bad),re.sub(r'[#_{(].*','',re.sub(r'^.*?エラー: ','',m)))].append((f,m))
for k,v in sorted(c.items(),key=lambda x:-len(x[1])): print(k,len(v),v[:2])
