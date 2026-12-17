"""リポジトリの設計例をコピーと照合し、単独で型検査したのちスタブとともに実行する。"""
import os, json, hashlib, subprocess as sp
from pathlib import Path
os.chdir(os.environ['KELEUT'])
K,D=os.environ['K'],os.environ['D']
s='doc/sample.kel'
stubs='diktor/test/sample/stubs.kel'
d='diktor/test/sample/sample.kel'
print(json.dumps({p:hashlib.sha256(Path(p).read_bytes()).hexdigest() for p in [s,d]}))
for name,cmd,extra in [('check-rust',[K,'check'],[]),('check-dk',[D,'--type-check'],[]),('dk',[D],[stubs]),('via-ir',[D,'--via-ir'],[stubs]),('interp',[K,'run','--backend','interp'],[stubs]),('jit',[K,'run','--backend','jit','--tier','jit-only'],[stubs]),('wasm',[K,'run','--backend','wasm'],[stubs])]:
    x=sp.run(cmd+extra+[s],capture_output=True,text=True,timeout=90)
    print(json.dumps([name,x.returncode,x.stdout,x.stderr],ensure_ascii=False))
