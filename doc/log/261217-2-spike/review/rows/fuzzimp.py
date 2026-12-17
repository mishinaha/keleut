import sys,re
src=open('/home/sumito3478/keleut-runs/261217-review/wf/rows/fuzz.py').read()
src=src.split("lo,hi=int(")[0]
exec(src)
D2=D+'imp/'; os.makedirs(D2,exist_ok=True)
def two(seed):
    with LK: s,e=gen(seed)
    if '2; 1' in s and False: pass
    f=f"{D2}s{seed}.kel"; m=f"{D2}r{seed}.kel"
    open(f,'w').write(s+"pub let zz(): Int32 = 1\n"); open(m,'w').write(f'from "./s{seed}" import {{zz}}\n')
    out=[]
    k1=sh(B+'keleut','check',f); k=sh(B+'keleut','check',m); d=sh(B+'diktor','--type-check',m)
    t=f"{k1[0]}->{k[0]}"
    if k!=d: out.append('CHECKDIFF')
    if k[0]==0:
        warn='非網羅' in k[1]
        a=sh(B+'keleut','run','--backend','interp',m); b=sh(B+'diktor',m); r=sh(B+'keleut','run','--backend','interp',f)
        if a!=b: out.append('RUNDIFF')
        if a[0]!=0 and not(a[0]==3 and warn): out.append('BAD')
        if k1[0]==0 and (a[0]!=r[0] or a[1].splitlines()[-1:]!=r[1].splitlines()[-1:]): out.append('ROOTDIFF')
    keep=out or k1[0]!=k[0]
    if not keep: os.remove(f); os.remove(m)
    return seed,t,out
c=collections.Counter(); ex1=[]
with ThreadPoolExecutor(12) as ex:
    for s,t,o in ex.map(two,range(int(sys.argv[1]),int(sys.argv[2]))):
        c[t]+=1
        for x in o: c[x]+=1
        if o or t in('0->1','1->0'): ex1.append((s,t,o))
print(c); print(ex1[:40])
