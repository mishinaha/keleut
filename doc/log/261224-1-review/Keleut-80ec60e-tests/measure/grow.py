import subprocess, statistics, shutil, os
D=shutil.which(os.getenv("DIKTOR","diktor"))
K=shutil.which(os.getenv("KELEUT","keleut"))
src=open('grow.kel').read()
for n in [500,1000,1500,2000,2500,3000,3500,4000]:
 for engine,cmd in [('dk',[D]),('ki',[K,'run','--backend','interp'])]:
  for mode,program in [('update',src.replace('{x = n extends r}','{r with x = n}')),('grow',src)]:
   open('g.kel','w').write(program.replace('500',str(n)))
   runs=[]
   for i in range(3):
    out=subprocess.check_output(['./timed']+cmd+['g.kel']).splitlines()
    assert out[0]==b'1',out
    runs.append(int(out[1]))
   print(n,engine,mode,statistics.median(runs),runs,flush=True)
