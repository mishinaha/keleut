import random,subprocess,sys,os,collections
from concurrent.futures import ThreadPoolExecutor
B=os.path.expanduser('~/keleut-runs/261216-plan/bin-v5/'); D=os.path.expanduser('~/keleut-runs/261217-review/wf/rows/fz/')
LIB='''effect Ghost = {ghost: () => Int32}
effect Log = {logg: (Int32) => Unit}
effect Fail = {throw: (Int32) => Never}
newtype Bx[R] = Bx(#A | R, () => Int32 @ R)
type Al[R] = #A | R
type Th[R] = () => Int32 @ R
let ve[R](x: #A | R, k: () => Int32 @ R): Int32 @ R = x match { case #A => k() + 1 case _ => k() }
let vk[R](x: Al[R], k: Th[R]): Th[R] = k
let ev[R](k: () => Int32 @ R): #A | R = #A
let re[R](r: {extends R}, k: () => Int32 @ R): () => Int32 @ R = k
let rv[R](r: {extends R}): #A | R = #A
let er[R](k: () => Int32 @ R, r: {extends R}): {extends R} = r
let vv[R](x: #A | R, y: #A | R): #A | R = y
let vx[R](x: #A | R): () => Int32 @ R = fn() => 5
let bx[R](x: #A | R, k: () => Int32 @ R): Bx[R] = Bx(x, k)
let ub[R](b: Bx[R]): Int32 @ R = b match { case Bx(#A, k) => k() case Bx(_, k) => 7 }
let uv[R](b: Bx[R]): #A | R = b match { case Bx(v, _) => v }
let hg[E](k: () => Int32 @ {Ghost extends E}): Int32 @ E = k() handle { case ghost() => resume(3) case return(v) => v }
let hf[E](k: () => Int32 @ {Fail extends E}): Int32 @ E = k() handle { case throw(m) => m + 100 case return(v) => v }
let hl[E](k: () => Int32 @ {Log extends E}): Int32 @ E = k() handle { case logg(m) => resume() + 1 case return(v) => v }
let hgv[E](x: #Ghost | E, k: () => Int32 @ {Ghost extends E}): Int32 @ E = k() handle { case ghost() => resume(4) case return(v) => v }
let nar[R](x: #Ghost | R): #Ghost | R = x
let st(x) = x match { case #A => 1 case #Ghost => 2 }
let sf(x) = x match { case #A => 1 case #Fail => 2 case #Log => 3 }
'''
def I(r,d,vs):
    c=[lambda:str(r.randint(0,9))]
    if d>0:
        c+= [lambda:f"({K(r,d-1,vs)})()"]*2+[
        lambda:f"ve({V(r,d-1,vs)}, {K(r,d-1,vs)})",lambda:f"ub({X(r,d-1,vs)})",
        lambda:f"hg({K(r,d-1,vs)})",lambda:f"hf({K(r,d-1,vs)})",lambda:f"hl({K(r,d-1,vs)})",
        lambda:f"hgv({V(r,d-1,vs)}, {K(r,d-1,vs)})",
        lambda:"perform ghost()",lambda:"perform throw(1)",lambda:"{ perform logg(2); 1 }",
        lambda:f"st({V(r,d-1,vs)})",lambda:f"sf({V(r,d-1,vs)})",
        *[lambda:M(r,d,vs)]*8,
        lambda:f"run h {{ let r = Ref.new({I(r,d-1,vs)}); {I(r,d-1,vs+[('i','Ref.get(r)')])} }}",
        lambda:f"{I(r,d-1,vs)} + {I(r,d-1,vs)}",
        lambda:LT(r,d,vs),lambda:LT(r,d,vs),lambda:LT(r,d,vs)]
    c+=[(lambda n=n:n) for k,n in vs if k=='i']*2
    return r.choice(c)()
import threading
cnt=[0]
def LT(r,d,vs):
    cnt[0]+=1;n=f"z{cnt[0]}"
    k=r.choice('vkx'); e={'v':V,'k':K,'x':X}[k](r,d-1,vs)
    return f"{{ let {n} = {e}; {I(r,d-1,vs+[(k,n)]*3)} }}"
def M(r,d,vs):
    cs=r.sample(['#A','#Ghost','#Fail','#Log','#Heap(_)'],r.randint(1,4))
    if r.random()<.3: cs.append('_')
    return "("+V(r,d-1,vs)+" match { "+" ".join(f"case {c} => {I(r,max(0,d-2),vs)}" for c in cs)+" })"
M0=M
def M(r,d,vs):
    if r.random()<.35: return M0(r,d,vs)
    L=['#A','#Ghost','#Fail','#Log','#Heap(_)','_','_']
    k=r.randint(0,2)
    if k==0:
        s=f"({V(r,d-1,vs)}, {V(r,d-1,vs)})"; p=lambda:f"({r.choice(L)}, {r.choice(L)})"
    elif k==1:
        s=f"Some({V(r,d-1,vs)})"; p=lambda:r.choice(['None',f"Some({r.choice(L)})",f"Some({r.choice(L)})"])
    else:
        s=f"{{a = {V(r,d-1,vs)}, b = {r.choice(['true','false'])}}}"; p=lambda:f"{{a = {r.choice(L)}, b = {r.choice(['true','false','_'])}}}"
    g=lambda:' if false' if r.random()<.1 else ''
    return "("+s+" match { "+" ".join(f"case {p()}{g()} => {I(r,max(0,d-2),vs)}" for _ in range(r.randint(2,6)))+" })"
def V(r,d,vs):
    c=[lambda:'#A']*2+[lambda:'#Ghost',lambda:'#Fail',lambda:'#Log']
    if d>0: c+=[lambda:f"ev({K(r,d-1,vs)})"]*3+[lambda:f"vv({V(r,d-1,vs)}, {V(r,d-1,vs)})",lambda:f"uv({X(r,d-1,vs)})",lambda:f"nar({V(r,d-1,vs)})",lambda:"rv({})",
       lambda:"run h { let r = Ref.new(1); "+V(r,d-1,vs+[('i','Ref.get(r)')])+" }"]
    c+=[(lambda n=n:n) for k,n in vs if k=='v']*2
    return r.choice(c)()
def K(r,d,vs):
    c=[lambda:'(fn() => 1)',lambda:'(fn() => perform ghost())',lambda:'(fn() => perform throw(2))']
    if d>0: c+=[lambda:f"(fn() => {I(r,d-1,vs)})"]*4+[lambda:f"vk({V(r,d-1,vs)}, {K(r,d-1,vs)})",lambda:f"vx({V(r,d-1,vs)})",lambda:f"re({{}}, {K(r,d-1,vs)})",lambda:f"re({{q = 1}}, {K(r,d-1,vs)})"]
    c+=[(lambda n=n:n) for k,n in vs if k=='k']*2
    return r.choice(c)()
def X(r,d,vs):
    c=[lambda:f"bx({V(r,max(0,d-1),vs)}, {K(r,max(0,d-1),vs)})",lambda:f"Bx({V(r,max(0,d-1),vs)}, {K(r,max(0,d-1),vs)})"]
    c+=[(lambda n=n:n) for k,n in vs if k=='x']*2
    return r.choice(c)()
def sh(*a):
    p=subprocess.run(['timeout','20',*a],capture_output=True,text=True,errors='replace'); return p.returncode,p.stdout+p.stderr
LK=threading.Lock()
def gen(seed):
    r=random.Random(seed); cnt[0]=0
    src=LIB
    form=r.randint(0,2); e=I(r,r.randint(2,5),[])
    if form==0: src+=f"echoln(show({e}))\n"
    elif form==1: src+=f"let main() = {e}\necholn(show(main()))\n"
    else: src+=f"let g(v, k) = {I(r,r.randint(2,4),[('v','v'),('k','k')])}\necholn(show(hg(fn() => hl(fn() => hf(fn() => g({V(r,1,[])}, {K(r,2,[])}))))))\n"
    return src,e
def one(seed):
    with LK: src,e=gen(seed)
    f=f"{D}{seed}.kel"; open(f,'w').write(src)
    k=sh(B+'keleut','check',f); d=sh(B+'diktor','--type-check',f)
    res=[]
    if k!=d: res.append('CHECKDIFF')
    if k[0]==0:
        warn='非網羅' in k[1]
        a=sh(B+'keleut','run','--backend','interp',f); b=sh(B+'diktor',f)
        j=sh(B+'keleut','run','--backend','jit','--tier','jit-only',f)
        if not(a==b==j): res.append('RUNDIFF')
        if a[0]!=0 and not (a[0]==3 and warn): res.append(f'BAD{a[0]}')
        kf=f+'.kir'; x=sh(B+'keleut','emit-kir','-o',kf,f); y=sh(B+'keleut','kir','verify',kf)
        if x[0] or y[0]: res.append('KIR')
        if os.path.exists(kf): os.remove(kf)
        tag='ok-warn' if warn else 'ok'; tag+=str(a[0])+('-mix' if any(w in src[len(LIB):] for w in ('perform ghost','perform throw','perform logg')) and any(w in src[len(LIB):] for w in ('ev(','ve(','vk(','bx(','Bx(','vx(','hgv(')) else '')
    else:
        l=[x for x in k[1].splitlines() if '! ' in x]
        tag='rej'
        if k[0]!=1: res.append(f'CK{k[0]}')
    if not res: os.remove(f)
    return seed,tag,res
lo,hi=int(sys.argv[1]),int(sys.argv[2]); c=collections.Counter()
with ThreadPoolExecutor(12) as ex:
    for s,t,res in ex.map(one,range(lo,hi)):
        c[t]+=1
        for x in res: c[x]+=1
        if res: print(s,t,res)
print(c)
