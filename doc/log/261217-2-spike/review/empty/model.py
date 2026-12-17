# 型: ('never',) ('int',) ('p',i) ('con',D,(args)) ('rec',(tys)) ('app',i,ty) ('hk',D)
# 宣言: D -> (引数の種類 tuple of '*'/'h', コンストラクタの列(フィールドの型の列))
import random,itertools,sys
sys.setrecursionlimit(10000)
NV=('never',);UN=('rec',())
def sub(t,a):
    k=t[0]
    if k=='p': return a[t[1]]
    if k=='con': return ('con',t[1],tuple(sub(x,a) for x in t[2]))
    if k=='rec': return ('rec',tuple(sub(x,a) for x in t[1]))
    if k=='app': return ('con',a[t[1]][1],(sub(t[2],a),))
    return t
def current(ds,ty):
    memo={}
    def go(seen,t):
        if t==NV: return False
        if t[0]=='int': return True
        if t[0]=='rec': return all(go(seen,x) for x in t[1])
        if t in memo: return memo[t]
        if t[1] in seen: return True
        r=any(all(go(seen|{t[1]},sub(f,t[2])) for f in c) for c in ds[t[1]][1]); memo[t]=r; return r
    return go(frozenset(),ty)
cnt=[0]
def proposed(ds,ty):
    memo={};log=[]
    def canon(seen,t): return t if t[0]=='hk' else (UN if go(seen,t) else NV)
    def go(seen,t):
        if t==NV: return False
        if t[0]=='int': return True
        if t[0]=='rec': return all(go(seen,x) for x in t[1])
        k=('con',t[1],tuple(canon(seen,x) for x in t[2]))
        if k in memo: return memo[k]
        if k in seen: return True
        cnt[0]+=1; mark=len(log)
        r=any(all(go(seen|{k},sub(f,k[2])) for f in c) for c in ds[t[1]][1])
        if not r:
            for x in log[mark:]: memo.pop(x,None)
            del log[mark:]; memo[k]=False
        else: memo[k]=True; log.append(k)
        return r
    return go(frozenset(),ty)
def fix(ds,ty,init):   # 抽象領域の上の反復(参照)
    hks=[('hk',d) for d in ds if ds[d][0]==('*',)]
    keys=[('con',d,a) for d in ds for a in itertools.product(*[(NV,UN) if p=='*' else hks for p in ds[d][0]])]
    T={k:init for k in keys}
    def ev(t):
        if t==NV: return False
        if t[0]=='int': return True
        if t[0]=='rec': return all(map(ev,t[1]))
        return T[('con',t[1],tuple(x if x[0]=='hk' else (UN if ev(x) else NV) for x in t[2]))]
    while True:
        N={k:any(all(ev(sub(f,k[2])) for f in c) for c in ds[k[1]][1]) for k in keys}
        if N==T: return ev(ty)
        T=N
def cyclic(ds):
    def ment(t):
        s=set()
        if t[0] in('con','hk'): s.add(t[1])
        for x in (t[2] if t[0]=='con' else t[1] if t[0]=='rec' else (t[2],) if t[0]=='app' else ()): s|=ment(x)
        return s
    E={d:set().union(*[ment(f) for c in ds[d][1] for f in c]) if any(ds[d][1]) else set() for d in ds}
    for _ in ds: E={d:E[d].union(*[E[x] for x in E[d]]) if E[d] else E[d] for d in E}
    return any(d in E[d] for d in E)
def rty(R,ds,ps,depth,lo):
    o=['never','int']+[('p',i) for i,p in enumerate(ps) if p=='*']*3
    if depth>0: o+=['rec','con','con','con']+[('app',i) for i,p in enumerate(ps) if p=='h']*3
    c=R.choice(o)
    if c=='never': return NV
    if c=='int': return ('int',)
    if c=='rec': return ('rec',tuple(rty(R,ds,ps,depth-1,lo) for _ in range(2)))
    if c=='con':
        d=R.choice([x for x in ds if x>=lo] or [None])
        if d is None: return ('int',)
        a=[]
        for p in ds[d][0]:
            if p=='*': a.append(rty(R,ds,ps,depth-1,lo))
            else:
                h=[('p',i) for i,q in enumerate(ps) if q=='h']+[('hk',x) for x in ds if x>=lo and ds[x][0]==('*',)]
                if not h: return ('int',)
                a.append(R.choice(h))
        return ('con',d,tuple(a))
    if c[0]=='app': return ('app',c[1],rty(R,ds,ps,depth-1,lo))
    return c
R=random.Random(1);st=dict(n=0,acyc=0,cur_wrong_acyc=0,cur_ne_gfp=0,cur_order=0,prop_ne_gfp=0,acyc_gfp_ne_lfp=0,cur_false_gfp_true=0,gfp_ne_lfp=0)
mx=0
for it in range(60000):
    n=R.randint(1,4);sig={d:R.choice([(),('*',),('*',),('*','*'),('h',),('h','*')]) for d in range(n)}
    ds={d:(sig[d],[]) for d in range(n)}; ac=R.random()<.5
    for d in ds: ds[d]=(sig[d],[[rty(R,ds,sig[d],2,d+1 if ac else 0) for _ in range(R.randint(1,2))] for _ in range(R.randint(1,2))])
    a,b=rty(R,ds,(),3,0),rty(R,ds,(),3,0); t1,t2=('rec',(a,b)),('rec',(b,a))
    cnt[0]=0
    c1,c2,p1,p2=current(ds,t1),current(ds,t2),proposed(ds,t1),proposed(ds,t2); mx=max(mx,cnt[0])
    g,l=fix(ds,t1,True),fix(ds,t1,False); ay=not cyclic(ds)
    st['n']+=1;st['acyc']+=ay;st['cur_order']+=c1!=c2;st['prop_ne_gfp']+=(p1!=g)or(p2!=g)
    st['cur_ne_gfp']+=c1!=g;st['cur_false_gfp_true']+=(not c1) and g;st['gfp_ne_lfp']+=g!=l
    if ay: st['cur_wrong_acyc']+=c1!=l;st['acyc_gfp_ne_lfp']+=g!=l
print(st,'max expansions',mx)
