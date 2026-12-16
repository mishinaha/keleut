import glob,subprocess,os,re
from concurrent.futures import ThreadPoolExecutor
B=os.path.expanduser('~/keleut-runs/261216-plan/bin/')
def run(f):
    r=[subprocess.run(f'(ulimit -v 12000000; timeout 20 {B}diktor-{v} {f})',shell=True,capture_output=True,text=True).returncode for v in('old','new')]
    return f,r
fs=[f for f in glob.glob('g/*.kel')]
seen={}
with ThreadPoolExecutor(8) as e:
  for f,r in e.map(run,fs):
    if r==[0,1]:
      s=open(f).read().split('H(F[Int32])\n')[1]
      if s.startswith('let f[') :
        k=re.sub(r': (Show|Eq|Show \+ Eq|Add|Fu)\]',': C]',s)
        seen.setdefault(k,f)
for k,f in sorted(seen.items()): print(f,k)
