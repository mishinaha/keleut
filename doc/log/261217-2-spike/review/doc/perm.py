import os,re,subprocess,glob,shutil
from concurrent.futures import ThreadPoolExecutor
B=os.path.expanduser('~/keleut-runs/261216-plan/bin-v5/keleut'); C='/home/sumito3478/repo/keleut/rustkeleut/conformance/corpus'
W='/home/sumito3478/keleut-runs/261217-review/wf/doc/perm'; shutil.rmtree(W,ignore_errors=True); os.makedirs(W)
def run(a,cwd):
    p=subprocess.run(['timeout','20',B]+a,cwd=cwd,capture_output=True); return p.returncode,p.stdout.decode(errors='replace')
T=r'(?:#?[A-Za-z_][\w.]*(?:\[[\w, ]*\])?|\((?:[\w, ]*)\))'
P=re.compile(r'\{(\w+): ('+T+r'), (\w+): ('+T+r')(?=\}| extends)')
V=re.compile(r'(?<=[:=\[] )(#[A-Z]\w*(?:\([\w, ]*\))?) \| (#[A-Z]\w*(?:\([\w, ]*\))?)(?= ?[|,)=\n])')
def one(i_f):
    i,f=i_f; s=open(f,errors='replace').read()
    t=P.sub(lambda m: '{%s: %s, %s: %s'%(m[3],m[4],m[1],m[2]) if m[1]!=m[3] else m[0],s)
    t=V.sub(lambda m: f'{m[2]} | {m[1]}' ,t)
    if s==t: return None
    d=f'{W}/{i}'; os.makedirs(d); open(d+'/a.kel','w').write(s); open(d+'/b.kel','w').write(t)
    ra,rb=[run(['check','--strict-exhaustive',x],d)[0] for x in('a.kel','b.kel')]
    ea=run(['run','--backend','interp','a.kel'],d); eb=run(['run','--backend','interp','b.kel'],d)
    return f,d,(ra,ea),(rb,eb)
with ThreadPoolExecutor(8) as ex: R=[r for r in ex.map(one,enumerate(sorted(glob.glob(C+'/**/*.kel',recursive=True)))) if r]
bad=[r for r in R if r[2]!=r[3]]
print('mutated',len(R),'accepted',sum(r[2][1][0]!=1 for r in R),'differ',len(bad))
for r in bad[:15]: print(os.path.relpath(r[0],C),r[1],r[2],r[3])
