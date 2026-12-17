import os,re,subprocess,glob,collections,shutil
from concurrent.futures import ThreadPoolExecutor
B=os.path.expanduser('~/keleut-runs/261216-plan/bin-v5/keleut'); C='/home/sumito3478/repo/keleut/rustkeleut/conformance/corpus'
W='/home/sumito3478/keleut-runs/261217-review/wf/doc/meta'; shutil.rmtree(W,ignore_errors=True); os.makedirs(W)
def run(a,cwd): 
    p=subprocess.run(['timeout','20',B]+a,cwd=cwd,capture_output=True); return p.returncode,(p.stdout+p.stderr).decode(errors='replace')
fs=sorted(glob.glob(C+'/**/*.kel',recursive=True))
def one(i_f):
    i,f=i_f; d,b=os.path.split(f); a=run(['check',b],d)
    if a[0]!=0: return None
    src=open(f,errors='replace').read()
    dd=f'{W}/{i}'; os.makedirs(dd)
    res={'f':f,'imp':None,'cx':[]}
    if 'import' not in src:
        open(dd+'/lib.kel','w').write(src.rstrip()+'\npub let zz_: Int32 = 0\n'); open(dd+'/main.kel','w').write('from "./lib" import zz_\n'); r0=run(['check','lib.kel'],dd); res['base']=r0
        r=run(['check','main.kel'],dd); res['imp']=r
    for x in set(re.findall(r'たとえば (.*?) が漏れています',a[1])):
        open(dd+'/cx.kel','w').write(f'let f(x) = x match {{\n  case {x} => 0\n}}\n')
        r=run(['dump','ast','cx.kel'],dd)
        if r[0]!=0: res['cx'].append((x,r[1][:200]))
        else: res['cx'].append((x,None))
    return res
with ThreadPoolExecutor(8) as ex: R=[r for r in ex.map(one,enumerate(fs)) if r]
print('corpus',len(fs),'accepted',len(R),'import tried',sum(r['imp'] is not None for r in R))
c=collections.Counter(); 
for r in R:
    if r['imp'] and r['imp'][0]!=0 and r['base'][0]==0:
        m=r['imp'][1]; k=re.sub(r'^.*?エラー','エラー',m,flags=re.S)[:70]; c[k]+=1
        if c[k]<=2: print(os.path.relpath(r['f'],C),m[:230])
print(c.most_common(20))
al=[x for r in R for x in r['cx']]; print('cx',len(al),'unparsable',sum(x[1] is not None for x in al))
for r in R:
    for x in r['cx']:
        if x[1]: print(os.path.relpath(r['f'],C),x)
print('base ok',sum(r['base'][0]==0 for r in R),'base ok & import ok',sum(r['base'][0]==0 and r['imp'][0]==0 for r in R))
