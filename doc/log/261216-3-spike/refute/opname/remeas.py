import os,subprocess
from concurrent.futures import ThreadPoolExecutor
C=os.path.expanduser('~/repo/keleut/rustkeleut/conformance/corpus/');B=os.path.expanduser('~/keleut-runs/261216-plan/bin/')
W=os.path.expanduser('~/keleut-runs/261216-plan/refute/opname/rm/');os.makedirs(W,exist_ok=True)
L=[l.split('\t') for l in open(C+'index.tsv').read().split('\n')[1:] if l]
def f(a):
    i,(p,s,fl)=a;fl=[] if fl=='?' else fl.split();d,b=os.path.split(C+p);r=[]
    for x in('old','new'):
        o=f'{W}{i}.{x}'
        if os.path.exists(o):os.remove(o)
        q=subprocess.run([B+'diktor-'+x,*fl,'--emit-ir-text',o,b],cwd=d,capture_output=True,timeout=60)
        r.append((q.returncode,q.stdout,q.stderr,open(o,'rb').read() if os.path.exists(o) else None))
        if os.path.exists(o):os.remove(o)
    return p,fl,r
n=0
with ThreadPoolExecutor(8) as e:
    for p,fl,r in e.map(f,enumerate(L)):
        if r[0]!=r[1]: n+=1;print(p,fl,r[0][0],r[1][0])
print(len(L),n)
