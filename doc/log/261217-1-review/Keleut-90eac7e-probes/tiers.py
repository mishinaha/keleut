"""保存した125例を再生する。入力中のプログラムは effects.py が生成したもの。"""
import concurrent.futures as cf
import os, json, subprocess as sp, tempfile
from pathlib import Path
K = os.environ['K']
def replay(line):
    item=json.loads(line)
    ref=item['results']['dk']
    with tempfile.TemporaryDirectory() as d:
        Path(d,'test.kel').write_text(item['src'])
        result={}
        for name,options in [('interp',['--backend','interp','--gc-stress']),('jit-only',['--backend','jit','--tier','jit-only','--gc-stress']),('mixed=1',['--backend','jit','--tier','mixed=1','--gc-stress']),('alternating=1',['--backend','jit','--tier','alternating=1','--gc-stress']),('threshold=1',['--backend','jit','--tier','threshold=1','--gc-stress']),('wasm',['--backend','wasm'])]:
            r=sp.run([K,'run',*options,'--no-yield-prune','test.kel'],cwd=d,stdout=sp.PIPE,stderr=sp.STDOUT,text=True,timeout=90)
            result[name]=[r.returncode,r.stdout]
        return dict(id=item['id'],results=result,equal=all(x==ref for x in result.values()))
if __name__=='__main__':
    with cf.ThreadPoolExecutor(max_workers=4) as pool:
        for x in pool.map(replay,Path(__file__).with_name('effects.jsonl').read_text().splitlines()):
            print(json.dumps(x,ensure_ascii=False),flush=True)
