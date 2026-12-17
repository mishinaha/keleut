import os, subprocess, resource, pathlib, time
K,D=os.environ['K'],os.environ['D']
for n in [500,1000,2000,3000]:
 for k in ['one','split','control']:
  s='let g(): Unit @ {} = ()\n'
  x='{ let f = if true then g else g; () }\n'
  if k=='split': s+=x*n
  elif k=='one': s+='let main() = {\n'+x*n+'}\n'
  else: s+='let main() = {\n'+x.replace('if true then g else g','if true then g() else g()')*n+'}\n'
  f='q'+k+str(n)+'.kel';pathlib.Path(f).write_text(s)
  for p in [[K,'check',f],[D,'--type-check',f]]:
   start=time.perf_counter();pid = os.fork()
   if pid==0:
    os.dup2(os.open('/dev/null',os.O_WRONLY),1)
    os.execv(p[0],p)
   _,rc,r=os.wait4(pid,0)
   print(n,k,p[1],rc,r.ru_maxrss,round(time.perf_counter()-start,3),round(r.ru_utime+r.ru_stime,3),flush=True)
   if rc: quit()
