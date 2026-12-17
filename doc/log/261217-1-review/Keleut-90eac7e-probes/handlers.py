"""WasmGC のハンドラ節で同じ上限を確かめる。"""
import os,subprocess as sp,json,tempfile
from pathlib import Path
K,D=os.environ['K'],os.environ['D']
with tempfile.TemporaryDirectory() as d:
 os.chdir(d)
 for n in [10000,10001]:
  ops=', '.join(f'give{i}: () => Int32' for i in range(n))
  cs='\n'.join(f'case give{i}() => resume({i})' for i in range(n))
  Path('ops.kel').write_text('effect E = {'+ops+'}\nlet x = perform E.give0() handle {\n'+cs+'\n}\necholn(show(x))\n')
  for mode,cmd in [('emit',[K,'emit-kir','-o','ops.kir','ops.kel']),('dk-ir',[D,'--run-ir','ops.kir']),('interp',[K,'run','--backend','interp','ops.kir']),('wasm',[K,'run','--backend','wasm','ops.kir'])]:
   r=sp.run(cmd,capture_output=True,text=True,timeout=180)
   print(json.dumps(dict(n=n,mode=mode,code=r.returncode,out=r.stdout,err=r.stderr),ensure_ascii=False),flush=True)
   if mode=='emit' and r.returncode:break
