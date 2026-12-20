"""先頭選択、末尾選択、末尾をパターンで取り出す場合の所要時間を測る。"""
from pathlib import Path
import os, statistics, random, time, subprocess as sp, tempfile
K = os.getenv('KELEUT','keleut')

def make(root):
    for n in (2,8,16,64,65,100):
        for mode in ('index','unpack','first'):
            seq=', '.join(str(i+1) for i in range(n))
            u=', '.join(['_']*(n-1)+['x'])
            types=', '.join(['Int32']*n)
            e={'index':f't._{n-1}', 'unpack':'{ let ('+u+') = t; x }','first':'t._0'}[mode]
            p=root/f'tuple{n}-{mode}.kel'
            p.write_text(f'let rec loop(t: ({types}), n: Int32, acc: Int32): Int32 =\n  if n == 0 then acc else loop(t, n - 1, acc + {e})\necholn(show(loop(({seq}), 10000, 0)))\n')
            f=p.with_suffix('.kir')
            sp.run([K,'emit-kir','-o',f,p],check=True)
            lir=sp.check_output([K,'dump','lir',f]).decode()
            print(f.name,'rec_restrict',lir.count('rec_restrict'))
            yield f

def measure(p):
    start=time.perf_counter_ns()
    r=sp.run([K,'run','--backend','interp',p],capture_output=True,check=True)
    dt=(time.perf_counter_ns()-start)/1e6
    size=int(p.stem.split('-')[0][5:])
    if int(r.stdout)!=10000*(1 if 'first' in p.name else size): raise ValueError(p.name)
    return dt

def main():
    with tempfile.TemporaryDirectory() as wd:
        tests=sorted(make(Path(wd)))
        data={f:[] for f in tests}
        rng=random.Random(1729)
        for it in range(6):
            rng.shuffle(tests)
            for f in tests:
                dt=measure(f)
                if it:data[f].append(dt)
        for f in data: print(f.name,'median_ms',round(statistics.median(data[f]),2),' '.join(str(round(x,2)) for x in data[f]))

if __name__=='__main__': main()
