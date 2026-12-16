# 宣言か import を 1 個足す / 新旧の比較
import random,subprocess,os,sys
sys.argv=['x',sys.argv[1],'0'];exec(open('fuzz.py').read().split('cnt={}')[0])
EX+=['perform opc()','perform oq(3)','perform op()','w2(fn() => perform op())']
B=os.path.expanduser('~/keleut-runs/261216-plan/bin/');W=W.replace('/fz','/add');os.makedirs(W,exist_ok=True)
Z=['op: () => Int32','op: () => Int32, oq: (Int32) => Int32','oq: (Int32) => Int32','opc: () => Int32','opc: () => Int32, reg: (() => Int32 @ {}) => Int32','big: () => Int64','big: () => Int64, more: () => Int32','thr: (String) => Never','thr: (String) => Unit','op: () => Int32, oq: (Int32) => Int32, zz: () => Int32','print: (String) => Unit','write: (String) => Unit']
def run(b,f):
    r=subprocess.run(['bash','-c','ulimit -v 12000000; exec timeout 20 %s %s'%(B+b,f)],cwd=W,capture_output=True);return r.returncode,r.stdout,r.stderr.decode()
acc=lambda r:'型エラー' not in r[2] and r[0] in(0,3)
for i,z in enumerate(Z): open(W+'/lib%d.kel'%i,'w').write('pub effect Z = { %s }\npub let zf(n: Int32): Int32 = n\n'%z)
def job(a):
    i,src,k=a;R=[]
    V={'base':src,'decl_end':src+'effect Z = { %s }\n'%Z[k],'decl_top':'effect Z = { %s }\n'%Z[k]+src,'imp_fn':'from "./lib%d" import zf\n'%k+src,'imp_eff':'from "./lib%d" import { zf, Z }\n'%k+src}
    r={}
    for v,s in V.items():
        f='%d_%s.kel'%(i,v);open(W+'/'+f,'w').write(s);r[v]=run('diktor-new',f);ro=run('diktor-old',f);os.remove(W+'/'+f)
        c='both-acc-same' if acc(ro) and acc(r[v]) and ro[:2]==r[v][:2] else 'NEWACC' if acc(r[v]) and not acc(ro) else 'SILENT-OLDNEW' if acc(ro) and acc(r[v]) else 'both-rej' if not acc(ro) else 'newrej-amb' if '複数のエフェクト' in r[v][2] else 'NEWREJ-OTHER'
        R.append('oldnew:'+c)
    for v in list(V)[1:]:
        b=r['base'];x=r[v]
        R.append('add:'+v+':'+('base-rej' if not acc(b) and not acc(x) else 'BASE-REJ-NOW-ACC' if not acc(b) else 'rej' if not acc(x) else 'same' if b[:2]==x[:2] else 'DIFF'))
    return R
J=[]
for i in range(1500):
    st=[stmt(j) for j in range(2)];J.append((i,PRE+'\n'.join([s[1] for s in st]+[use(s[0],s[2]) for s in st])+'\n',random.randrange(len(Z))))
from collections import Counter
C=Counter()
with ThreadPoolExecutor(12) as p:
    for r in p.map(job,J): C.update(r)
for k,v in sorted(C.items()): print(v,k)
