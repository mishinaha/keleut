import random,subprocess,sys,concurrent.futures as cf
from gen import *
def one(seed):
    r=random.Random(seed); N=r.choice(['M','M','M','Array','Show']); std=None if N=='M' else N
    seq=[]
    for k in range(r.choice([2,3,4])): seq+= gen_file(r,f'i{k}x',N,std,.6,.4,.1)
    if not seq: return 0,[]
    ns=['a','b'] if not std else ['extra','a']
    inp=[];exp=[]
    cls=None;vals={};ty=None;nt={};eff=False
    for it in seq:
        src='\n'.join(show([it],N)[:1]) ; ok=True
        if it[0]=='class':
            ok= cls is None and not(set(it[2])&set(vals)) and not(set(it[2])&BUILTIN[N]) and N!='Show'
            if ok: cls=(set(it[2]),it[3])
        elif it[0]=='eff':
            ok=not eff
            if ok: eff=True
        else:
            v=[m for m in it[2] if m[0]=='val']; t=[m for m in it[2] if m[0]=='ty']; n=[m for m in it[2] if m[0]=='nt']
            names={m[2] for m in v}
            ok=not(cls and names&cls[0]) and not(names&BUILTIN[N]) and not(t and ty is not None) and not(n and nt)
            if ok:
                for m in v: vals[m[2]]=('ok' if m[1] else 'hid',m[3])
                if t: ty=t[0]
                if n: nt={1:n[0]}
            # one-line each: module body uses newlines inside braces; REPL reads until braces close
        inp.append(src); exp.append(ok)
        if it[0]=='class' and N=='M' and ok and cls[1]==it[3]:
            inp.append(show([it],N)[1]); exp.append(True)
        inp.append('"#"'); exp.append('#')
        for x in ns:
            if N!='M' and cls: break
            inp.append(f'{N}.{x}(1)')
            if x in vals: exp.append(vals[x][1] if vals[x][0]=='ok' else False)
            elif cls and x in cls[0]: exp.append(cls[1])
            else: exp.append(False)
    out=subprocess.run(['bash','-c','ulimit -v 12000000; exec timeout 20 "$@"','x',B+BIN,'--repl'],input='\n'.join(inp)+'\n',capture_output=True,text=True)
    txt=out.stdout+out.stderr
    # per-probe check: run split by marker
    chunks=out.stdout.split('_ : String = "#"\n')
    # compare errors count and values
    want=[(e if isinstance(e,str) else None) for e in exp if isinstance(e,str) and e!='#']
    import re
    got=[x for x in re.findall(r'_ : String = "(\w*)"',out.stdout)]
    nerr=len(re.findall(r'(?m)^! ',txt)); werr=sum(1 for e in exp if e is False)
    if got!=want or nerr!=werr or '構文' in txt or out.returncode: return len(exp),[(seed,nerr,werr,got,want,'\n'.join(inp),txt)]
    return len(exp),[]
BIN=sys.argv[3]
with cf.ThreadPoolExecutor(8) as ex:
    n=0;bad=[]
    for k,b in ex.map(one,range(int(sys.argv[1]),int(sys.argv[2]))): n+=k;bad+=b
print(n,'inputs; bad',len(bad))
for b in bad[:2]: print(*b,sep='\n')
