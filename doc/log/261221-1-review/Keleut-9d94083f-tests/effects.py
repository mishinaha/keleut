"""同じ 1,400 入力を、異なる実行条件で比較する。"""
from collections import Counter
import os, tempfile, argparse
from random import Random
from pathlib import Path
import subprocess as sp
r=Random(7888)
def make():
    n=r.randint(2,5)
    ops='ABCDE'[:n]
    heads=''.join('effect '+c+' = { '+c.lower()+': () => Unit }\n' for c in ops)
    def p(c):
        return f'perform {c}.{c.lower()}()'
    def act(cs):
        if cs and r.random()<0.67: return p(r.choice(cs))
        return r.choice(['()','()','()','???'])
    code='{ '+('; '.join(p(r.choice(ops)) for i in range(r.randint(1,5))))+'; '+r.choice(['0','0','0','???'])+' }'
    for i,c in enumerate(ops):
        rest=ops[i+1:]
        finish=r.choice(['resume()','let x = resume(); echo("r"); x + 1','10','if false then resume() + 1 else 10','let x=resume(); '+act(rest)+';x','if true then resume() else resume() + 1'])
        guard= ('case '+c+'.'+c.lower()+'() if { '+act(rest)+'; false } => 2\n') if r.random()<0.3 else ''
        ret='case return(v) => { echo("t"); '+act(rest)+';v }\n' if r.random()<0.4 else ''
        cancel='case cancel => { echo("'+c+'"); '+act(rest)+'; echo("k") }\n'
        code='('+code+' handle {\n'+guard+'case '+c+'.'+c.lower()+'() => { echo("'+c.lower()+'"); '+act(rest)+'; '+finish+' }\n'+ret+cancel+'})'
    return heads+'let ans: Int32 = '+code+'\necholn(show(ans))\n'

def invoke(args):
    proc = sp.run(args, capture_output=True, timeout=30)
    return proc.returncode, proc.stdout, proc.stderr

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--count", type=int, default=1400)
    ap.add_argument("--wasm", action="store_true", help="WasmGC モジュールの生成も確かめる")
    opt = ap.parse_args()
    d, k = os.getenv("DIKTOR","diktor"), os.getenv("KELEUT","keleut")
    totals = [Counter(), Counter()]
    with tempfile.TemporaryDirectory() as wd:
        path = Path(wd)/"probe.kel"
        for i in range(opt.count):
            src = make()
            path.write_text(src, encoding="utf-8")
            depth = str(r.choice([2,3,4,5,6,7,8,10,14,18,40,60,999,999]))
            contexts = [
                ([d], [k,"run","--backend","interp","--no-yield-prune","--gc-stress","--max-depth","999"]),
                ([d,"--via-ir","--max-depth",depth], [k,"run","--backend","interp","--max-depth",depth])
            ]
            for j,(left,right) in enumerate(contexts):
                a,b = invoke(left+[path]),invoke(right+[path])
                if a != b or a[0] not in (0,3):
                    raise RuntimeError(i, j, depth, src, a, b)
                totals[j][a[0]] += 1
            if opt.wasm:
                z = invoke([k,"build","--target","wasm","-o",Path(wd)/"out",path])
                if z[0]: raise RuntimeError(i, src, z)
    print("seed 7888, cases", opt.count)
    print("direct vs stress", dict(totals[0]))
    print("KIR vs interpreter", dict(totals[1]))
    if opt.wasm: print("WasmGC builds",opt.count)

if __name__ == "__main__": main()
