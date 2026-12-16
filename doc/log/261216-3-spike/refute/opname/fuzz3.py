import random,subprocess,os,sys,re,itertools
from concurrent.futures import ThreadPoolExecutor
seed=int(sys.argv[1]);N=int(sys.argv[2]);random.seed(seed)
D=os.path.expanduser('~/keleut-runs/261216-plan/bin/'+sys.argv[3])
W=os.path.expanduser('~/keleut-runs/261216-plan/refute/opname/fz3');os.makedirs(W,exist_ok=True)
PRE='''effect A = { op: () => Int32, oq: (Int32) => Int32 }
effect B = { op: () => Int32 }
effect C = { opc: () => Int32, reg: (() => Int32 @ A) => Int32 }
effect L = { big: () => Int64 }
effect S = { thr: (String) => Never }
type class Nm[T] { val nm: (T) => String }
type instance Nm[Int32] { let nm(x) = "I32:" + show(x + 2147483647) }
type instance Nm[Int64] { let nm(x) = "I64:" + show(x + 2147483647) }
type class Df[T] { val df: () => T }
type instance Df[Int32] { let df() = 32 }
type instance Df[Int64] { let df() = 64i64 }
let idf[X](x: X): X = x
let ha[R, E](b: () => R @ {A extends E}): R @ E = b() handle { case A.op() => resume(1)  case oq(n) => resume(n + 10) }
let hb[R, E](b: () => R @ {B extends E}): R @ E = b() handle { case B.op() => resume(2) }
let hc[R, E](b: () => R @ {C extends E}): R @ E = b() handle { case opc() => resume(3)  case reg(f) => resume(ha(f)) }
let hl[R, E](b: () => R @ {L extends E}): R @ E = b() handle { case big() => resume(2147483647) }
let hs[E](b: () => String @ {S extends E}): String @ E = b() handle { case thr(m) => "thr:" + m }
let w1 = idf(fn(y) => y)
let w2 = idf(fn(g) => g())
let w3 = idf(fn(g, n) => g(n))
let same[T](a: T, b: T): T = a
let mkA(): () => Int32 @ {A} = fn() => 7
let mkB(): () => Int32 @ {B} = fn() => 8
let mkE(): () => Int32 @ {} = fn() => 9
let w5 = idf(fn(d) => d)
let w4 = idf(fn(k) => fn() => k())
'''
EX=['w2(fn() => perform op())','w2(fn() => perform op())','w4(fn() => perform op())()','perform op()','w1(1)','w1(2147483647)','w2(fn() => 1)','w2(fn() => perform A.op())','w2(fn() => perform B.op())','w3(fn(z) => z, 5)','w3(fn(z) => z + 1, 2147483647)','w3(fn(z) => perform oq(z), 7)','perform opc()','perform big()','perform A.op()','perform B.op()','perform reg(fn() => perform A.op())','perform reg(fn() => w2(fn() => perform A.op()))','w4(fn() => 4)()','w4(fn() => perform B.op())()','w4(fn() => perform big())()','perform thr("x")','w1(perform big())','w1(df())','df()','(w1(3) match { case 3 => w2(fn() => 8)  case n => n })']
def ex():
    e=random.choice(EX)
    if random.random()<.3: e='{ let q = %s; %s }'%(random.choice(EX),e)
    if random.random()<.2: e='(if w1(1) == 1 then %s else %s)'%(e,random.choice(EX))
    return e
K=['mkA()','mkB()','mkE()','mkA','fn() => perform A.op()','fn() => perform B.op()','fn() => perform op()','fn() => 1','w5(???)']
K=K[:3]*2+K[4:]
def ext(i):
    n='s%d'%i;k=random.randrange(5)
    if k<=1: return n,'let %s() = { let h = w5(???); let u = same(h, %s); 5 }'%(n,random.choice(K)),'0'
    if k==2: return n,'let %s() = fn() => { w5(fn() => 3)(); %s }'%(n,random.choice(['perform op()','perform A.op()','perform B.op()','w2(fn() => perform op())'])),'h'
    if k==3: return n,'let %s(q) = { let x = (fn() => { q(); perform B.op() }, fn() => { q(); perform op() }); let y = same(q, %s); let (a, b) = x; b() }'%(n,random.choice(K)),'q'
    return n,'let %s() = w5(%s)()'%(n,random.choice(K)),'f'
def wrap(e):
    hs=['ha','hb','hc','hl'];random.shuffle(hs)
    s='nm(%s)'%e if random.random()<.8 else 'show(%s)'%e
    for h in hs: s='%s(fn() => %s)'%(h,s)
    return 'hs(fn() => %s)'%s
def stmt(i):
    k=random.randrange(7)
    if random.random()<.75: return ext(i)
    n='s%d'%i
    if k==0: return n,'let %s() = %s'%(n,ex()),'f'
    if k==1: return n,'let %s(f) = f(%s)'%(n,ex()),'g'
    if k==2: return n,'let %s() = %s'%(n,wrap(ex())),'p'
    if k==3: return n,'let %s = %s'%(n,wrap(ex())),'v'
    if k==4: return n,'let %s(): %s = %s'%(n,'String @ {}',wrap(ex())),'p'
    if k==5: return n,'let %s: Int64 = %s'%(n,random.choice(['w1(5)','w2(fn() => 6)','w3(fn(z) => z, 9)','w4(fn() => 4)()'])),'n'
    return n,'let %s() = { let r = idf(fn(y) => y); let a() = %s; let b = r(a); b() }'%(n,ex()),'f'
def use(n,k):
    return {'0':'()','f':'echoln(%s)'%wrap(n+'()'),'h':'echoln(%s)'%wrap(n+'()()'),'q':'echoln(%s)'%wrap(n+'(fn() => 1)'),'g':'echoln(%s)'%wrap(n+'(fn(x) => x)'),'p':'echoln(%s())'%n,'v':'echoln(%s)'%n,'n':'echoln(nm(%s))'%n}[k]
cnt={}
def run(src,tag):
    f='%s/%s.kel'%(W,tag);open(f,'w').write(src)
    r=subprocess.run(['bash','-c','ulimit -v 12000000; exec timeout 20 %s %s'%(D,f)],capture_output=True)
    return r.returncode,r.stdout,r.stderr
def job(a):
    i,src,alts=a
    r0=run(src,'%d_%d_0'%(seed,i));res=[]
    for j,s in enumerate(alts):
        r=run(s,'%d_%d_%d'%(seed,i,j+1))
        A0=r0[0] in(0,3) and b'\xe5\x9e\x8b\xe3\x82\xa8' not in r0[2]
        B0=r[0] in(0,3) and b'\xe5\x9e\x8b\xe3\x82\xa8' not in r[2]
        c='rej2' if not A0 and not B0 else 'rej1' if not(A0 and B0) else 'same' if r[:2]==r0[:2] else 'DIFF'
        for x in(r,r0):
            if x[0] not in(0,1,3) or b'BUG' in x[2]: c='CRASH'
        if c in('DIFF','CRASH'): print(c,seed,i,j+1,flush=True)
        else: os.remove('%s/%d_%d_%d.kel'%(W,seed,i,j+1))
        res.append(c)
    if not any(c in('DIFF','CRASH') for c in res): os.remove('%s/%d_%d_0.kel'%(W,seed,i))
    return res,r0
jobs=[]
for i in range(N):
    n=random.choice([3,3,4]);st=[stmt(j) for j in range(n)]
    rec=random.random()<.15
    us=[use(a,c) for a,b,c in st]
    blk=random.random()<.3
    def mk(order):
        b=[s[1] for s in order]
        if blk:
            w=[l for l in PRE.split('\n') if l.startswith('let w')]
            p='\n'.join(l for l in PRE.split('\n') if not l.startswith('let w'))
            return p+'let main_() = {\n'+'\n'.join('  '+x for x in w+b+us)+'\n}\nmain_()\n'
        return PRE+'\n'.join(b+us)+'\n'
    if rec and all(s[2] in'fpg0h' for s in st):
        def mk(order,us=us):
            return PRE+'let rec '+'\nand '.join(s[1][4:] for s in order)+'\n'+'\n'.join(us)+'\n'
        alts=[mk(list(o)) for o in list(itertools.permutations(st))[1:]]
    else:
        alts=[mk(st[:j]+[st[j+1],st[j]]+st[j+2:]) for j in range(n-1)]
    jobs.append((i,mk(st),alts))
with ThreadPoolExecutor(12) as p:
    errs={}
    for res,r0 in p.map(job,jobs):
        for c in res: cnt[c]=cnt.get(c,0)+1
        if r0[0]==1:
            m=re.sub(r'[\d:]+','#',r0[2].decode().split('\n')[0])[:110];errs[m]=errs.get(m,0)+1
print(cnt)
for m,c in sorted(errs.items(),key=lambda x:-x[1])[:12]: print(c,m)
