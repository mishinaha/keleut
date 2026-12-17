import resource,subprocess,os
b=os.path.expanduser('~/keleut-runs/261216-plan/bin-v5/')
for n,kind in ((20,'pat2'),(22,'one'),(24,'one')):
    f=f'grow{n}{kind}.kel'; pat='y'
    for i in reversed(range(n)): pat=f'A{i}({pat})'
    with open(f,'w') as h:
        for i in range(n): h.write(f'newtype T{i}[A] = A{i}(T{i+1}[(A, A)])\n')
        h.write(f'newtype T{n}[A] = A{n}(Never)\nlet f(p: T0[Int32]): Int32 = p match {{ '+('case y if false => 0' if kind=='one' else f'case {pat} => 0 case z => 1')+' }\n')
    for c in (['keleut','check'],['diktor','--type-check']):
        p=subprocess.Popen(['timeout','20',b+c[0]]+c[1:]+[f],stdout=-3,stderr=-3,preexec_fn=lambda:resource.setrlimit(resource.RLIMIT_DATA,(2<<30,2<<30)))
        _,s,r=os.wait4(p.pid,0); print(n,kind,c[0],'st',s>>8,'%.2fs'%r.ru_utime,r.ru_maxrss//1024,'MB',flush=True)
