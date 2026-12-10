import re,subprocess,os
R='REPO/'
D=R+'diktor/_build/install/default/bin/diktor'; K=R+'rustkeleut/target/release/keleut'
for f in ['tokens.t','errloc.t','verify_fixes.t']:
    L=open(R+'diktor/test/'+f,encoding='utf-8').read().split('\n')
    for i,l in enumerate(L):
        m=re.match(r"  \$ printf '(.*)' > (\S+)$",l)
        if not m or not re.search(r'\\x[0-9a-f]{2}',l): continue
        fmt,name=m.groups()
        # dash: \x stays literal; \n -> newline
        body=fmt.replace('\\n','\n')
        open(name,'w').write(body)
        cmd=L[i+1]; assert cmd.startswith('  $ diktor'),cmd
        exp=[]; j=i+2
        while j<len(L) and L[j].startswith('  ') and not L[j].startswith('  $ '): exp.append(L[j]); j+=1
        args=cmd[4:].split()[1:]
        def run(a):
            r=subprocess.run(['timeout','20']+a,capture_output=True)
            o=(r.stdout+r.stderr).decode('utf-8','replace').rstrip('\n').split('\n')
            o=['  '+x for x in o if x!='']
            if r.returncode: o.append('  [%d]'%r.returncode)
            return o
        od=run([D]+args)
        if args[0]=='--dump-tokens': ka=[K,'dump','tokens']+args[1:]
        elif args[0]=='--type-check': ka=[K,'check']+args[1:]
        else: ka=[K,'run','--backend','interp']+args
        ok=run(ka)
        print(f'{f}:{i+1} -> cmd line {i+2}: diktor {"SAME" if od==exp else "DIFF"} keleut {"SAME" if ok==exp else "DIFF"} dk==kel {od==ok}')
        if od!=exp: print('    got:',od[:2],' exp:',exp[:2])
