import random,subprocess,os,sys,itertools,concurrent.futures as cf
B=os.path.expanduser('~/keleut-runs/261216-plan/bin/')
ROOT=os.path.expanduser('~/keleut-runs/261216-plan/refute/names/g/')
TY=[('Int32','1'),('String','"s"'),('Boolean','true')]
# item: ('class',pub,methods,tag) ('mod',pub,[member]) ('eff',pub,tag)
# member: ('val',pub,name,tag,kind) ('ty',pub,tyidx) ('nt',pub,ctor)
def gen_file(r,fid,N,std,pmod=.7,pcls=.55,peff=.25):
    items=[];c=[0]
    def tag():
        c[0]+=1; return f'{fid}{c[0]}'
    names=['a','b'] if not std else ['extra','a']+(['get'] if r.random()<.25 else [])
    if r.random()<pcls and not (std=='Show'):
        ms=[m for m in names if r.random()<.4] or [r.choice(names)]
        items.append(('class',r.random()<.8,ms,tag()))
    if r.random()<pmod:
        hasT=False;hasN=False
        for _ in range(r.choice([1,1,2,3])):
            mem=[]
            for _ in range(r.choice([0,1,1,2])):
                mem.append(('val',r.random()<.75,r.choice(names),tag(),r.choice(['let','let','rec'])))
            if not hasT and r.random()<.5:
                hasT=True; mem.append(('ty',r.random()<.75,r.randrange(3)))
            if not hasN and r.random()<.4:
                hasN=True; mem.append(('nt',r.random()<.75,'K'+fid))
            r.shuffle(mem)
            items.append(('mod',r.random()<.7,mem))
    if r.random()<peff and not std: items.append(('eff',r.random()<.8,tag()))
    r.shuffle(items)
    return items
def show(items,N):
    o=[]
    for it in items:
        p='pub ' if it[1] else ''
        if it[0]=='class':
            o.append(f'{p}type class {N}[A] {{\n'+'\n'.join(f'  val {m}: (A) => String' for m in it[2])+'\n}')
            if N=='M': o.append(f'type instance {N}[Int32] {{\n'+'\n'.join(f'  let {m}(x) = "{it[3]}"' for m in it[2])+'\n}')
        elif it[0]=='eff': o.append(f'{p}effect {N} = {{ ask: () => String }}')
        else:
            l=[]
            for m in it[2]:
                q='pub ' if m[1] else ''
                if m[0]=='val':
                    l.append(f'  {q}let {"rec " if m[4]=="rec" else ""}{m[2]}(x: Int32): String = "{m[3]}"')
                elif m[0]=='ty': l.append(f'  {q}type T = {TY[m[2]][0]}')
                else: l.append(f'  {q}newtype W = {m[2]}(Int32)')
            o.append(f'{p}module {N} {{\n'+'\n'.join(l)+'\n}')
    return o
BUILTIN={'Array':{'get','length','each'},'Show':{'show'},'M':set()}
def selfok(items,N):
    cls=[i for i in items if i[0]=='class']; vals={m[2] for i in items if i[0]=='mod' for m in i[2] if m[0]=='val'}
    ms=set(cls[0][2]) if cls else set()
    if ms&vals: return False
    if (ms|vals)&BUILTIN[N]: return False
    return True
def public(items):
    """visible outside"""
    d={'class':None,'eff':None,'mod':None}
    for i in items:
        if i[0]=='class' and i[1]: d['class']=(i[2],i[3])
        if i[0]=='eff' and i[1]: d['eff']=i[2]
        if i[0]=='mod' and i[1]:
            m=d['mod'] or {'vals':{},'ty':None,'nt':None}
            for x in i[2]:
                if not x[1]: continue
                if x[0]=='val': m['vals'][x[2]]=x[3]
                elif x[0]=='ty': m['ty']=x[2]
                else: m['nt']=x[2]
            d['mod']=m
    return d
def model(libs,imps,own,probe,N):
    used={l for l,_ in imps}
    for l in used:
        if not selfok(libs[l],N): return 'R'
    if not selfok(own,N): return 'R'
    cls=set();mod=set();eff=set();vals={}
    V={}
    for l,n in imps:
        p=public(libs[l])
        if n=='N':
            if not any(p.values()): return 'R'
            for k,s in (('class',cls),('mod',mod),('eff',eff)):
                if p[k] is not None: s.add(l)
            if p['class']:
                for m in p['class'][0]: vals.setdefault(m,set()).add((l,'m'))
        else:
            if p['mod'] is None or n not in p['mod']['vals']: return 'R'
            vals.setdefault(n,set()).add((l,'v'))
    if len(cls)>1 or len(mod)>1 or len(eff)>1: return 'R'
    if any(len(s)>1 for s in vals.values()): return 'R'
    oc=[i for i in own if i[0]=='class'];om=[i for i in own if i[0]=='mod'];oe=[i for i in own if i[0]=='eff']
    if (oc and cls) or (om and mod) or (oe and eff): return 'R'
    # candidates
    cand={}
    def add(n,t): cand.setdefault(n,[]).append(t)
    for l in cls:
        ms,t=public(libs[l])['class']
        for m in ms: add(m,('ok',t))
    for l in mod:
        for x,t in public(libs[l])['mod']['vals'].items(): add(x,('ok',t))
    for i in oc:
        for m in i[2]: add(m,('ok',i[3]))
    last={}
    for i in om:
        for x in i[2]:
            if x[0]=='val': last[x[2]]=('ok' if x[1] else 'hid',x[3])
    for x,t in last.items(): add(x,t)
    if any(len(v)>1 for v in cand.values()): return 'R'
    k=probe[0]
    if k=='none': return 'A:'
    if k=='val':
        c=cand.get(probe[1])
        return 'A:'+c[0][1] if c and c[0][0]=='ok' else 'R'
    if k=='std': return 'A:7'
    if k in('ty','ctor'):
        f=1 if k=='ty' else None
        got=None
        for l in mod:
            p=public(libs[l])['mod']; got=p['ty'] if k=='ty' else p['nt']
        for i in om:
            for x in i[2]:
                if x[1] and x[0]==('ty' if k=='ty' else 'nt'): got=x[2]
        return 'A:ok' if got is not None and got==probe[1] else 'R'
    if k=='eff': return 'A:5' if eff or oe else 'R'
def ptxt(p,N,std):
    if p[0]=='none': return []
    if p[0]=='val': return [f'echoln({N}.{p[1]}(1))']
    if p[0]=='ty': return [f'let zq: {N}.T = {TY[p[1]][1]}','echoln("ok")']
    if p[0]=='ctor': return [f'let zq: Int32 = {N}.{p[1]}(1) match {{ case {N}.{p[1]}(x) => x }}','echoln("ok")']
    if p[0]=='eff': return [f'let zq: String = perform {N}.ask() handle {{ case {N}.ask() => resume("5") }}','echoln(zq)']
    if p[0]=='std': return ['echoln(Show.show(7))'] if N=='Show' else ['echoln(show(Array.get(arr, 0)))']
def run(bin,args,cwd,inp=None):
    p=subprocess.run(['bash','-c','ulimit -v 12000000; exec timeout 20 "$@"','x',B+bin]+args,cwd=cwd,capture_output=True,text=True,input=inp)
    return p.returncode,p.stdout,p.stderr
def cls_(rc,o,e):
    if rc==0: return 'A:'+o.strip()
    if rc==1 and ('型エラー' in e+o or 'import エラー' in e+o): return 'R'
    return f'?{rc}:{(o+e)[:200]}'
def gen_ok(r,*a):
    x=gen_file(r,*a)
    for _ in range(50):
        if selfok(x,a[1]) or r.random()<.05: break
        x=gen_file(r,*a)
    return x
def one(seed):
    r=random.Random(seed)
    std=r.choice([None,None,None,'Array','Show']); N=std or 'M'
    libs={f'l{i}':gen_ok(r,'AB'[i],N,std,[.8,.35][i],[.3,.75][i]) for i in range(2)}
    own=gen_ok(r,'O',N,std,.25,.2,.1)
    imps=[]
    for l in libs:
        if r.random()<(.92 if any(public(libs[l]).values()) else .03): imps.append((l,'N'))
        if r.random()<.12: imps.append((l,r.choice(['a','b'])))
    if any(i[0]=='class' for i in own): imps=[i for i in imps if i[1]=='N']
    r.shuffle(imps)
    probes=[('none',)]+[('val',x) for x in (['a','b'] if not std else ['extra','a'])]+[('ty',i) for i in range(3)]+[('ctor','K'+x) for x in 'ABO']
    if N=='M': probes.append(('eff',))
    else:
        probes.append(('std',)); 
        if any(i[0]=='class' for f in list(libs.values())+[own] for i in f): probes=[p for p in probes if p[0]!='val']
    d=ROOT+f'{seed}/'; os.makedirs(d,exist_ok=True)
    for l,it in libs.items(): open(d+l+'.kel','w').write('\n'.join(show(it,N)+['pub let zz: Int32 = 1'])+'\n')
    bad=[];n=0;acc=0
    head=[f'from "./{l}" import {N if n_=="N" else N+"."+n_}' for l,n_ in imps]
    ap=1
    for i,p in enumerate(probes):
        body=head+show(own,N)+(['let arr: Array[Int32] = run h { MutableArray.freeze(MutableArray.new(1, 7)) }'] if p[0]=='std' and N=='Array' else [])+ptxt(p,N,std)
        open(d+f'p{i}.kel','w').write('\n'.join(body)+'\n')
        want=model(libs,imps,own,p,N)
        got=cls_(*run('diktor-new',[f'p{i}.kel'],d)); n+=1
        if want!='R': acc+=1
        if want!=got: bad.append((seed,i,p,want,got))
        if os.environ.get('MID'):
            open(d+f'q{i}.kel','w').write('\n'.join(body+['pub let zw: Int32 = 1'])+'\n')
            open(d+f'r{i}.kel','w').write(f'from "./q{i}" import zw\n')
            g2=cls_(*run('diktor-new',[f'r{i}.kel'],d)); n+=1
            if want!=g2: bad.append((seed,i,p,want,'MID '+g2))
        if os.environ.get('OLD'):
            g3=cls_(*run('diktor-old',[f'p{i}.kel'],d))
            if g3!=got: 
                with open(ROOT+'../olddiff.txt','a') as f: f.write(f'{seed} {i} {p} old={g3!r} new={got!r}\n')
    if not bad: subprocess.run(['rm','-rf',d])
    return n,acc,bad
if __name__=='__main__':
    a,b=int(sys.argv[1]),int(sys.argv[2]); tot=ac=0;bads=[]
    with cf.ThreadPoolExecutor(8) as ex:
        for n,k,bad in ex.map(one,range(a,b)):
            tot+=n;ac+=k;bads+=bad
    print('runs',tot,'accept-cases',ac,'bad',len(bads))
    for x in bads[:25]: print(x)
