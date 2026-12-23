import random, subprocess, os, sys, shutil, tempfile
D = os.path.abspath(shutil.which(os.getenv("DIKTOR", "diktor")))
K = os.path.abspath(shutil.which(os.getenv("KELEUT", "keleut")))
temp = tempfile.TemporaryDirectory()
os.chdir(temp.name)
r=random.Random(309487)
R=r.choice
cmds=[[D],[D,'--via-ir'],[K,'run','--backend','interp','--gc-stress']]
def run(src,i=0,depth=None):
    file=f'fx{i}.kel'
    open(file,'w').write(src)
    out=[]
    for j,c in enumerate(cmds):
        if depth and not j:continue
        extra=['--max-depth',str(depth)] if depth else []
        got=subprocess.run(c+extra+[file],capture_output=True, timeout=3)
        out.append((got.returncode,got.stdout,got.stderr))
    if out[0][0] not in [0,3]:
        print(src, out); raise Exception(str(out))
    if len(set(out))>1:
        print(i,depth,src,out,flush=True)
        raise RuntimeError(f'case {i} differs')
        return False
    os.remove(file)
    return True
def case(i):
    n=R([3,4,5,6])
    dead=[r.random()<.25 for _ in range(n)]
    def op(i):return f'perform e{i}()'
    def num(i):
        if i<n and r.random()<.58:return op(R(range(i,n)))
        return R(['1','2','3','4','5','6','7','8','9','10','11','12/0'])
    def action(i):
        a=num(i)
        return f'let _ = {a}; ' if a.startswith('perform') or '/' in a else ''
    def block(i,e,k):return '{ echo("'+k+'"); '+action(i)+e+' }'
    def gen(i):
        if not i:return '{ '+action(0)+op(0)+' + '+num(0)+' }'
        m=i-1
        res=num(i)
        if not dead[m]:
            a=num(i)
            res=R([f'resume({a})',f'resume({a})',f'resume({a}) + {num(i)}',f'if true then resume({a}) else resume(4) + 5',f'if true then {res} else resume(5) + 3',f'resume({a}) + resume({num(i)})',res])
        body=block(i,res,'G'+str(m))
        ret=block(i,'v+'+num(i),'R'+str(m))
        cancel=block(i,'()','C'+str(m))
        guard=''
        if r.random()<.36:guard=f'case e{m}() if {num(i)} == 0 => 55 '
        return '('+gen(i-1)+f' handle {{\n {guard}case e{m}() => {body} case return(v) => {ret} case cancel => {cancel} }})'
    return '\n'.join('effect E%d = { e%d: () => %s }'%(k,k, ('Never' if dead[k] else 'Int32')) for k in range(n))+'\nlet a = '+gen(n)+'\necholn(show(a))\n'
if __name__=='__main__':
    failed=0
    for i in range(1500):
        src=case(i)
        if not run(src,i,None if i%2 else R(range(2,11))):failed+=1
        if failed:break
        if not i%100:print(i,failed,flush=True)
    print('generated',i+1,'differences',failed)
