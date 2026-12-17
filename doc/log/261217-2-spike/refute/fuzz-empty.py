import random,sys,subprocess,os,re
H=os.path.expanduser('~/keleut-runs/')
NEW=os.environ.get('NEW') or H+'261217-plan/bin-v3/diktor'; OLD=H+'261216-plan/bin-v5/diktor'
# types: ('never',),('int',),('var',a),('con',i,args),('app',f,t),('rec',[(l,t)],tail),('var_',[(l,t)],tail),('arr',)
# row: ('row',((l,t),..),tail) tail None or ('rv',name)
def gen(rng):
    n=rng.randint(2,5); ds=[]
    for i in range(n):
        ps=[]
        for j in range(rng.choice([0,1,1,2,2,3])):
            ps.append((['A','B','C'][j],rng.choice('ssssrrh')))
        ds.append(ps)
    if not any(p==[('A','s')] for p in ds): ds[0]=[('A','s')]
    una=[i for i,p in enumerate(ds) if len(p)==1 and p[0][1]=='s']
    def ty(env,d,i):
        hk0=any(k=='h' for p,k in env)
        c=['never','int','arr']; 
        st=[p for p,k in env if k=='s']; hk=[p for p,k in env if k=='h']; rw=[p for p,k in env if k=='r']
        c+=['v']*3*bool(st)
        if d>0: c+=['con']*6+['rec','tup','vr']+['app']*3*bool(hk)+['vrow']*3*bool(rw)+['rrow']*2*bool(rw)
        k=rng.choice(c)
        if k=='never':return('never',)
        if k=='int':return('int',)
        if k=='arr':return('arr',)
        if k=='v':return('v',rng.choice(st))
        if k=='con':
            j=rng.choice([j for j in range(n) if i<0 or hk0 or all(k!='h' for _,k in ds[j])] or [None])
            if j is None: return ('never',)
            return('con',j,tuple(arg(env,d-1,i,j,kk) for _,kk in ds[j]))
        if k=='tup':return('rec',(('_',ty(env,d-1,i)),('_',ty(env,d-1,i))),None)
        if k=='rec':return('rec',(('x',ty(env,d-1,i)),),None)
        if k=='vr':return('vr',tuple((l,ty(env,d-1,i)) for l in rng.sample(['P','Q','Heap','Print'],rng.randint(1,2))),None)
        if k=='app':return('app',rng.choice(hk),ty(env,d-1,i))
        if k=='vrow':return('vr',tuple((l,ty(env,d-1,i)) for l in rng.sample(['P','Heap','Print'],rng.randint(1,1))),rng.choice(rw))
        if k=='rrow':return('rec',(('x',ty(env,d-1,i)),),rng.choice(rw))
    def arg(env,d,i,j,k):
        if k=='s':return ty(env,d,i)
        if k=='h':
            hk=[p for p,kk in env if kk=='h']
            return ('v',rng.choice(hk)) if hk else ('hc',rng.choice(una))
        rw=[p for p,kk in env if kk=='r']
        if rw and rng.random()<.5 : return('v',rng.choice(rw))
        fs=tuple((l,ty(env,d,i) if l=='Heap' else ('unit',)) for l in rng.sample(['Heap','Print','Console'],rng.randint(0,2)))
        return('row',fs,rng.choice(rw) if rw and j>i and rng.random()<.5 else None)
    defs=[]
    for i in range(n):
        cs=[]
        for c in range(rng.choice([1,1,1,2,2,3])):
            cs.append([ty(ds[i],2,i) for _ in range(rng.choice([1,1,2]))])
        for p,k in ds[i]:
            if k=='r': cs[0].append(('eff',p))
            if k=='h': cs[0].append(('arrapp',p))
        defs.append(cs)
    qs=[ty([],3,-1) for _ in range(12)]
    return ds,defs,qs
def sh(t):
    k=t[0]
    if k=='never':return'Never'
    if k=='int':return'Int32'
    if k=='unit':return'Unit'
    if k=='arr':return'(() => Never @ {})'
    if k=='eff':return'(() => Unit @ %s)'%t[1]
    if k=='arrapp':return'((%s[Int32]) => Unit)'%t[1]
    if k=='v':return t[1]
    if k=='hc':return'T%d'%t[1]
    if k=='con':return'T%d'%t[1]+('['+', '.join(map(sh,t[2]))+']' if t[2] else '')
    if k=='app':return'%s[%s]'%(t[1],sh(t[2]))
    if k=='row':return'{'+', '.join(l if l!='Heap' else 'Heap[%s]'%sh(u) for l,u in t[1])+(' extends '+t[2] if t[2] else '')+'}'
    if k=='rec':
        if t[1][0][0]=='_':return'('+', '.join(sh(u) for _,u in t[1])+')'
        return'{'+', '.join('%s: %s'%(l,sh(u)) for l,u in t[1])+(' extends '+t[2] if t[2] else '')+'}'
    if k=='vr':return'('+' | '.join('#%s(%s)'%(l,sh(u)) for l,u in t[1])+(' | '+t[2] if t[2] else '')+')'
    raise Exception(t)
def sub(t,e):
    k=t[0]
    if k in('never','int','arr','unit','hc'):return t
    if k in('eff','arrapp'):return('arr',)
    if k=='v':return e[t[1]]
    if k=='con':return('con',t[1],tuple(sub(a,e) for a in t[2]))
    if k=='app':return('con',e[t[1]][1],(sub(t[2],e),))
    fs=tuple((l,sub(u,e)) for l,u in t[1])
    if t[2]:
        r=e[t[2]]; assert r[0]=='row' and r[2] is None; fs+=r[1]
    return(k,fs,None)
def model(ds,defs,q,depth):
    memo={}; cnt=[0]
    def inh(t,d):
        k=t[0]
        if k=='never':return False
        if k in('int','arr','unit'):return True
        if k=='rec':return all(inh(u,d) for _,u in t[1])
        if k=='vr':
            seen=set(); r=False
            for l,u in t[1]:
                if l in seen: continue
                seen.add(l); r=r or inh(u,d)
            return r
        if d==0:return True
        key=(t,d)
        if key in memo:return memo[key]
        cnt[0]+=1
        if cnt[0]>20000: raise OverflowError
        e={p:a for (p,_),a in zip(ds[t[1]],t[2])}
        r=any(all(inh(sub(u,e),d-1) for u in c) for c in defs[t[1]])
        memo[key]=r;return r
    return inh(q,depth)
st=dict(prog=0,rej=0,q=0,un=0,falseempty=0,extra=0,old_extra=0,old_false=0,to=0,big=0)
def run(b,f):
    p=subprocess.run(['timeout','10',b]+(['compat-diktor'] if os.path.basename(b).startswith('keleut') else [])+['--type-check',f],capture_output=True,text=True); return p
def main(seed0,N):
    for s in range(seed0,seed0+N):
        rng=random.Random(s); ds,defs,qs=gen(rng)
        src=''
        for i,(ps,cs) in enumerate(zip(ds,defs)):
            src+='newtype T%d%s = '%(i,'['+', '.join(p+('[_]' if k=='h' else '') for p,k in ps)+']' if ps else '')+' | '.join('K%d%s(%s)'%(i,'abc'[c],', '.join(map(sh,a))) for c,a in enumerate(cs))+'\n'
        for i,q in enumerate(qs):
            src+='let q%d(p: {x: %s, y: #L%d | #M}): Int32 = p match { case {y = #M} => 0 }\n'%(i,sh(q),i+10)
        f='f%d.kel'%seed0; open(f,'w').write(src)
        p=run(NEW,f); st['prog']+=1
        if p.returncode==124: st['to']+=1; open('to%d.kel'%s,'w').write(src); continue
        if p.returncode: 
            st['rej']+=1
            if st['rej']<4: print(s,(p.stdout+p.stderr)[:300])
            continue
        o=run(OLD,f); oo=o.stdout+o.stderr; no=p.stdout+p.stderr
        for i,q in enumerate(qs):
            w='y = #L%d'%(i+10) in no; ow='y = #L%d'%(i+10) in oo
            try: m=model(ds,defs,q,11)
            except (OverflowError,RecursionError): st['big']+=1; continue
            st['q']+=1; st['un']+=not m
            if m and not w: st['falseempty']+=1; print('FALSE EMPTY',s,i,sh(q))
            if not m and w: st['extra']+=1; print('EXTRA',s,i,sh(q))
            if m and not ow: st['old_false']+=1
            if not m and ow: st['old_extra']+=1
    print(st)
main(int(sys.argv[1]),int(sys.argv[2]))
