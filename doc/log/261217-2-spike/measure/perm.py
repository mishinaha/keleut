# ラベルの順序だけを変えた組を作り、受理と出力が同じことを調べる。使い方: perm.py DIKTORかKELEUT SEED N(keleut は compat-diktor で起動し、--via-ir とは比べない)
import random,sys,subprocess,tempfile,os,itertools
from concurrent.futures import ThreadPoolExecutor
D,seed,N=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]); KL=os.path.basename(D).startswith('keleut'); R=random.Random(seed); T=tempfile.mkdtemp()
def wrap(k,t): return {'id':t,'opt':f'Option[{t}]','list':f'List[{t}]','pair':f'({t}, {t})','rec':f'{{q: {t}}}','var':f'#P({t}) | #Q'}[k]
def val(k,v): return {'id':v,'opt':f'Some({v})','list':f'Cons({v}, Nil)','pair':f'({v}, {v})','rec':f'{{q = {v}}}','var':f'#P({v})'}[k]
ex=[('#A','#A'),('#A | #B','#A'),('{a: Int32}','{a = 1}'),('Boolean','true'),('#N(Int32)','#N(3)'),('Option[#A]','Some(#A)')]
def case(i):
    ty,v=R.choice(ex); n=R.randint(2,4); ls=R.sample('abcdxyzw',n); ks=[R.choice(['id','id','opt','list','pair','rec','var']) for _ in ls]
    closed=R.randrange(n); cls=R.choice(['Eq','Eq','Show']) if ty=='Boolean' else 'Eq'
    var=R.random()<.3
    def row(kt,o): 
        fs=[(ls[j],wrap(ks[j],kt(j))) for j in o]
        return ' | '.join(f'#L{l.upper()}({t})' if '|' not in t else f'#L{l.upper()}({t})' for l,t in fs) if var else '{'+', '.join(f'{l}: {t}' for l,t in fs)+'}'
    out=[]
    ps=list(itertools.permutations(range(n))); 
    for o1 in R.sample(ps,min(4,len(ps))):
      for o2 in R.sample(ps,min(3,len(ps))):
        use=lambda j: ty if j==closed else 'A'
        body='true' if var else f'p.{ls[(closed+1)%n]} == p.{ls[(closed+1)%n]}'
        s=f'let same[A: Eq](p: {row(use,o1)}): Boolean = {body}\n'
        mk=f'#L{ls[0].upper()}({val(ks[0],"v")})' if var else '{'+', '.join(f'{ls[j]} = {val(ks[j],"v")}' for j in range(n))+'}'
        s+=f'let dup[T](v: T): {row(lambda j:"T",o2)} = {mk}\necholn(show(same(dup({v}))))\n'
        out.append(s)
    return out
def run(s,i,m):
    f=f'{T}/{i}.kel'; open(f,'w').write(s); p=subprocess.run(['timeout','20',D]+(['compat-diktor'] if KL else [])+m+[f],capture_output=True); os.remove(f); return p.returncode,p.stdout
bad=acc=rej=0; cs=[case(i) for i in range(N)]
with ThreadPoolExecutor(6) as e:
    js=[(i,j,s) for i,c in enumerate(cs) for j,s in enumerate(c)]
    rs=list(e.map(lambda a:(run(a[2],f'{a[0]}_{a[1]}',[]),None if KL else run(a[2],f'{a[0]}_{a[1]}v',['--via-ir'])),js))
g={}
for (i,j,s),(r,v) in zip(js,rs):
    if v is not None and r!=v: print('VIA',s,r,v)
    g.setdefault(i,[]).append((r,s))
for i,l in g.items():
    if len({r for r,_ in l})>1: bad+=1; 
    acc+=sum(r[0]==0 for r,_ in l); rej+=sum(r[0]!=0 for r,_ in l)
    if i<3 and os.environ.get('V'): print(l[0])
print('組',N,'本',len(js),'受理',acc,'拒否',rej,'順序で違う組',bad)
