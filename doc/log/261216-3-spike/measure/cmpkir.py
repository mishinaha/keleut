# コーパス(index.tsv のオプションを付ける)と conformance のほかの .kel、bench/programs を、新旧の diktor --emit-ir-text で比べる
import subprocess,os,sys,glob,hashlib,tempfile,concurrent.futures as c
S,B,N,OUT=sys.argv[1:5]; C=S+'/rustkeleut/conformance/corpus'
jobs=[]
for l in open(C+'/index.tsv').read().splitlines()[1:]:
    p,src,fl=(l.split('\t')+[''])[:3]; jobs.append((C+'/'+p,[] if fl in('','?') else fl.split()))
seen={j[0] for j in jobs}
jobs+=[(f,[]) for f in sorted(glob.glob(S+'/rustkeleut/conformance/**/*.kel',recursive=True)+glob.glob(S+'/rustkeleut/bench/programs/*.kel')) if f not in seen]
T=tempfile.mkdtemp(dir=os.path.dirname(OUT))
def one(b,f,fl,i,t):
    o=f'{T}/{i}.{t}'; r=subprocess.run([b,*fl,'--emit-ir-text',o,os.path.basename(f)],cwd=os.path.dirname(f),capture_output=True,timeout=60)
    d=None
    if os.path.exists(o): d=hashlib.md5(open(o,'rb').read()).hexdigest(); os.remove(o)
    return r.returncode,r.stdout,r.stderr.replace(o.encode(),b''),d
def job(a):
    i,(f,fl)=a; return f,fl,one(B,f,fl,i,'b'),one(N,f,fl,i,'n')
same=ok=0; res=[]
with c.ThreadPoolExecutor(6) as ex:
    for f,fl,b,n in ex.map(job,enumerate(jobs)):
        if b==n: same+=1; ok+= b[0]==0
        else: res.append(('kir' if b[0]==n[0]==0 else 'diag' if b[0]==n[0] else 'rc',f.replace(S+'/',''),' '.join(fl),b[0],n[0],n[2].decode(errors='replace').replace('\n','|')[:200]))
os.rmdir(T)
with open(OUT,'w') as h:
    print(f'全体 {len(jobs)}、同じ {same}(うち KIR を書き出せたもの {ok})、違う {len(res)}',file=h)
    for r in res: print(*r,sep='\t',file=h)
