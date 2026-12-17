import subprocess,resource,sys,os
H=os.path.expanduser('~')
for n in (18,20,22):
  s=''.join(f'newtype T{i}[A] = A{i}(T{i+1}[(A, A)])\n' for i in range(n))+f'newtype T{n}[A] = A{n}(Never)\nlet f(p: T0[Int32]): Int32 = p match {{ case y if false => 0 }}\n'
  open(f'g{n}.kel','w').write(s)
  for c in ([H+'/keleut-runs/261216-plan/bin-v5/keleut','check'],[H+'/keleut-runs/261216-plan/bin-v5/diktor','--type-check']):
    p=subprocess.Popen(['timeout','20',*c,f'g{n}.kel'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
    o=p.stdout.read(); _,st,ru=os.wait4(p.pid,0)
    print(n,c[0][-6:],ru.ru_utime,ru.ru_maxrss//1024,st,o[-80:])
