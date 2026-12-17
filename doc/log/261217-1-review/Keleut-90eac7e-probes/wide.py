"""WasmGC 出力の確認。生成データも一時ディレクトリの中で作る。"""
import subprocess as sp, tempfile, os, json, hashlib
from pathlib import Path
K,D=os.environ['K'],os.environ['D']
with tempfile.TemporaryDirectory() as d:
    os.chdir(d)
    def run(label,cmd):
        x=sp.run(cmd,capture_output=True,text=True,timeout=180)
        print(json.dumps(dict(n=n,whole=whole,mode=label,code=x.returncode,out=x.stdout,err=x.stderr.replace(d,'<tmp>')),ensure_ascii=False),flush=True)
        return x.returncode==0
    for n,whole in [(10000,True),(10001,True),(10001,False)]:
        src='let p = ('+', '.join(['1']*n)+')\nlet q = {p with _item = 2}\necholn(show(p == q))\n'
        if not whole: src=src.replace("p == q","p._0 == q._0")
        Path('wide.kel').write_text(src)
        if not run('emit',[K,'emit-kir','-o','wide.kir','wide.kel']): continue
        run('kir-verify',[K,'kir','verify','wide.kir'])
        run('diktor-ir',[D,'--run-ir','wide.kir'])
        run('interp',[K,'run','--backend','interp','wide.kir'])
        run('jit',[K,'run','--backend','jit','--tier','jit-only','wide.kir'])
        run('wasm',[K,'run','--backend','wasm','wide.kir'])
        out='out'+str(n)+str(whole)
        if run('build',[K,'build','--target','wasm','-o',out,'wide.kir']):
            run('node-validate',['node','-e','console.log(WebAssembly.validate(require("node:fs").readFileSync(process.argv[1])))',out+'/program.wasm'])
            run('launch',[out+'/run'])
