"""python3 more.py <doc/LangSpec.md> <rustkeleut/conformance/corpus>"""
import os, subprocess, pathlib, sys, tempfile, re, concurrent.futures as cf
d=os.getenv('DIKTOR','diktor')
k=os.getenv('KELEUT','keleut')
def run(cmd,stdin=None):
    p=subprocess.run(cmd,capture_output=True,timeout=20,input=stdin)
    return p.returncode,p.stdout,p.stderr

def repl():
    def test(lines):
        inp=('\n'.join(lines)+'\n').encode()
        a=run([d,'--repl'],inp)
        b=run([k,'repl'],inp)
        if a!=b or a[0] or a[2]:raise RuntimeError((lines,a,b))
        return a[1].decode().splitlines()
    pre=['let id(x)=x','let f = id(fn(y) => y)']
    post=['f("fine")','let r = {zq = 1, aa = 2}','let g(a) = a','newtype Box(Int32)','Box(5)']
    orig=test(pre+post)
    if len(orig)!=len(pre+post)-1 or '_ : String = "fine"' not in orig: raise RuntimeError(orig)
    count=0
    for prefix in ['','let g(x) = 42; ','newtype Box(Boolean); ']:
        for value in ['42','true','1.25','Some(3)','(1, 2)','{aa=2,zq=9}']:
            for suffix in ['1 / 0','__panic("fail")','???','1 + true','not_bound']:
                msg=prefix+'let lost = f('+value+'); '+suffix
                out=test(pre+[msg]+post)
                err=out[len(pre)]
                if not err.startswith(('!', '実行時エラー:')) or out[:len(pre)]+out[len(pre)+1:]!=orig:
                    raise RuntimeError((msg,out,orig))
                count+=1
    print('REPL baseline +',count,'failed insertions per implementation, unchanged',flush=True)

def examples(path,work):
    text=path.read_text()
    rejects=[]
    n=0
    for m in re.finditer(r'^\x60{3}keleut\n(.*?)\n\x60{3}',text,re.M|re.S):
        line=text.count('\n',0,m.start())+2
        f=work/f'spec{line}.kel'
        f.write_text(m[1]+'\n')
        a=run([d,'--type-check',str(f)])
        b=run([k,'check',str(f)])
        if a!=b: raise RuntimeError((line,a,b))
        if a[0]: rejects.append(line)
        n+=1
    print('LangSpec',n,'equal, nonzero first source lines',rejects,flush=True)

def depth(corpus,work):
    groups='dictionary_passing handle_clause_loc finally resume_sites ir_depth never_ops runtime_effects record_extend invariants region eval classes premise resume_guard verify_fixes repl tuple_index_note trailing_block if named_args ir_run spec_gaps'.split()
    files=sorted(f for group in groups for f in (corpus/group).glob('*.kel'))
    if not files: raise ValueError(corpus)
    def one(f):
        src=f.read_text(errors='ignore')
        if 'from "' in src or len(src)>2500 or re.search(r'\d{5,}',src) or not re.search(r'echo|perform|==|__panic|resume|handle',src):return (0,0)
        name=str(work/(f.parent.name+'-'+f.stem+'.kir'))
        if run([d,'--emit-ir',name,str(f)])[0]:return (0,0)
        for i in range(1,9):
            a=run([d,'--run-ir',name,'--max-depth',str(i)])
            b=run([k,'run','--backend','interp',name,'--max-depth',str(i),'--gc-stress'])
            if a!=b: raise RuntimeError((f,i,a,b))
            if a[0]==0:break
        return (1,i)
    with cf.ThreadPoolExecutor(3) as pool:
        rs=list(pool.map(one,files))
    print('depth inputs',len(files),'emitted',sum(x for x,y in rs),'equal comparisons',sum(y for x,y in rs))

if __name__=='__main__':
    with tempfile.TemporaryDirectory() as tmp:
        work=pathlib.Path(tmp)
        examples(pathlib.Path(sys.argv[1]),work)
        repl()
        depth(pathlib.Path(sys.argv[2]),work)
