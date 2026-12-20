"""ラベルの全順列を列挙し、両実装の判定と各群内の成否を報告する。"""
import os,tempfile
from pathlib import Path
from itertools import permutations
from collections import Counter
import subprocess
def case(kind,form,tier,order):
    arg='E' if kind=='class' else 'Out'
    tag='newtype Tag[E] = Tag'
    if tier=='fixed':
        tag += '\nnewtype Force[E] = Force(Tag[E], () => Unit @ E)'
    if tier=='alias':
        tag='type Tag[E] = Int32'
    ty = [f'Tag[{{}}]', f'Tag[{arg}]','String','Boolean']
    r='{' + ', '.join('abcd'[i]+': '+ty[i] for i in order) + '}' if form=='record' else ' | '.join('#'+'ABCD'[i]+'('+ty[i]+')' for i in order)
    body= (f'type class Reader[A] {{ val readTag[E]: (() => A @ E, {r}) => A }}' if kind=='class' else f'type Out: EffectRow = {{Console}}\neffect Test = {{ op: ({r}) => Unit }}')
    return tag+'\n'+body+'\necholn("ok")\n'
def run(impl,p):
    r=subprocess.run(impl+[str(p)],capture_output=True)
    return (r.returncode,r.stdout,r.stderr)
def main():
    impls=[[os.getenv('DIKTOR','diktor')],[os.getenv('KELEUT','keleut'),'run','--backend','interp']]
    with tempfile.TemporaryDirectory() as wd:
        for k in ('class','effect'):
            for f in ('record','variant'):
                for t in ('phantom','alias','fixed'):
                    counts=Counter()
                    for i,o in enumerate(permutations(range(4))):
                        p=Path(wd)/f'{k}_{f}_{t}_{i}.kel'
                        p.write_text(case(k,f,t,o))
                        a,b=[run(cmd,p) for cmd in impls]
                        if a!=b or a[0] not in [0,1]: raise RuntimeError(p.read_text(),a,b)
                        counts[a[0]]+=1
                    print(k,f,t,dict(counts))
if __name__=='__main__': main()
