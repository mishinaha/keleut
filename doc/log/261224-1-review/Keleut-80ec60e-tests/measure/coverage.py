"""型注釈中のタグの位置を変え、両処理系の型検査を測定する。"""
from pathlib import Path
import os, shutil, statistics, subprocess, tempfile, time

def example(n, first):
    bs = [f'b{i}: Boolean' for i in range(n)]
    ty = ['tag: Tag']+bs if first else bs+['tag: Tag']
    lines = ['newtype Tag = '+' | '.join(f'A{i}' for i in range(n)),
        'let f(t: {'+', '.join(ty)+'}) = t match {']
    for i in range(n):
        for b in ('true','false'):
            lines.append(f'  case {{tag = A{i}, b{i} = {b}}} => {b}')
    return '\n'.join(lines+['}', ''])

cmds = {'Diktor':[os.getenv('DIKTOR','diktor'),'--type-check'],
        'Rust':[os.getenv('KELEUT','keleut'),'check']}
with tempfile.TemporaryDirectory() as td:
    path=Path(td)/'sample.kel'
    for n in [10,12,14,16]:
        for name,cmd in cmds.items():
            times = {'first':[], 'last':[]}
            for rep in range(6):
                for position in (['first','last'] if rep%2==0 else ['last','first']):
                    path.write_text(example(n,position=='first'))
                    start = time.perf_counter_ns()
                    p = subprocess.run(cmd+[str(path)],capture_output=True,timeout=15,check=True)
                    elapsed=(time.perf_counter_ns()-start)/1_000_000
                    assert '⚠'.encode() not in p.stdout+p.stderr
                    if rep:
                        times[position].append(round(elapsed,2))
            for pos,ms in times.items():
                print(n, name, pos, path.stat().st_size, statistics.median(ms), ms, flush=True)
