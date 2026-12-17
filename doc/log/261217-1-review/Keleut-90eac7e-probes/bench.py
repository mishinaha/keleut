"""rustkeleut ディレクトリで実行。"""
import subprocess as sp, os, json
K,D=os.environ['K'],os.environ['D']
for src in ['typecheck','gen','tailresume']:
 for tag,cmd in [('tree',[D]), ('dk-ir',[D,'--via-ir']), ('interp',[K,'run','--backend','interp']), ('jit',[K,'run','--backend','jit','--tier','jit-only']), ('wasm',[K,'run','--backend','wasm'])]:
    p=sp.run(cmd+['bench/programs/'+src+'.kel'],timeout=240,capture_output=True,text=True)
    print(json.dumps([src,tag,p.returncode,p.stdout,p.stderr],ensure_ascii=False),flush=True)
