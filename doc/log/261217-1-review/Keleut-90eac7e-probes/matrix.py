"""LangSpec §18.3 の比較。dup の返り値の注釈のみを並べ替える。"""
from itertools import permutations
from pathlib import Path
from collections import Counter
import os, subprocess, json, tempfile
K,D = os.environ["K"], os.environ["D"]
families = {
 'variant': ('T', '#A', 'v', '#A'),
 'option': ('Option[T]', '#A', 'Some(v)', '#A'),
 'record': ('{w: T}', '#A', '{w = v}', '#A'),
 'pair': ('(T, T)', '#A', '(v, v)', '#A'),
 'boolean': ('T', 'Boolean', 'v', 'true'),
}
def program(family, order):
    xtype, ytype, xvalue, example = families[family]
    ty = {'x': xtype, 'y': 'T', 'z': 'Int32', 'w': 'Boolean'}
    ret = ', '.join(f'{l}: {ty[l]}' for l in order)
    return f'''let same[A: Eq](p: {{x: A, y: {ytype}, z: Int32, w: Boolean}}): Boolean = p.x == p.x
let dup[T](v: T): {{{ret}}} = {{x = {xvalue}, y = v, z = 1, w = true}}
echoln(show(same(dup({example}))))
'''
def run():
    with tempfile.TemporaryDirectory() as d, open("matrix.jsonl","w") as records:
        for family in families:
            counts = Counter()
            for p in permutations('xyzw'):
                s=program(family,p)
                Path(d,'input.kel').write_text(s)
                results={}
                for name, cmd in [('diktor',[D]),('interp',[K,'run','--backend','interp'])]:
                    res = subprocess.run([*cmd,'input.kel'],cwd=d,capture_output=True,timeout=30,text=True)
                    results[name] = [res.returncode, res.stdout, res.stderr]
                row=dict(family=family,order=''.join(p),source=s,results=results)
                records.write(json.dumps(row,ensure_ascii=False)+'\n')
                counts[(p.index('x')<p.index('y'),results['diktor'][0],results['interp'][0],results['diktor']==results['interp'])]+=1
            print(family,counts,flush=True)
if __name__=="__main__": run()
