import resource,subprocess,os
b=os.path.expanduser('~/keleut-runs/261216-plan/bin-v5/')
for n in (12,14,16,18,20):
    for kind,m in (('one','case y if false => 0'),('two','case y => 0 case z => 1')):
        f=f'grow{n}{kind}.kel'
        with open(f,'w') as h:
            for i in range(n): h.write(f'newtype T{i}[A] = A{i}(T{i+1}[(A, A)])\n')
            h.write(f'newtype T{n}[A] = A{n}(Never)\nlet f(p: T0[Int32]): Int32 = p match {{ {m} }}\n')
        for c in (['keleut','check'],['diktor','--type-check']):
            p=subprocess.Popen(['timeout','20',b+c[0]]+c[1:]+[f],stdout=subprocess.PIPE,stderr=-2,preexec_fn=lambda:resource.setrlimit(resource.RLIMIT_DATA,(2<<30,2<<30)))
            o=p.stdout.read().decode()[:160]; _,s,r=os.wait4(p.pid,0); print(n,kind,c[0],'st',s>>8,'%.2fs'%r.ru_utime,r.ru_maxrss//1024,'MB',o.replace('\n',' | '),flush=True)
