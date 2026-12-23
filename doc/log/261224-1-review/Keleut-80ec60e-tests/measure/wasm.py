"""型検査に通った単一起点の固定例（標準環境、検索パス指定なし）を WasmGC へ変換する。"""
import json, os, subprocess, tempfile
from pathlib import Path
root=Path(__file__).resolve().parents[1]
data=json.loads((root/'logs/cases.json').read_text())
count=0
for name,results in data.items():
    if results['kcheck']['exit'] or name.startswith(('prelude/','imports/')):
        continue
    with tempfile.TemporaryDirectory() as tmp:
        dst=Path(tmp)/'out'
        cmd=[os.getenv('KELEUT','keleut'),'build','--target','wasm','-o',str(dst),str(root/'cases'/name)]
        subprocess.run(cmd,check=True,capture_output=True)
        files=[dst/'program.wasm',dst/'rt.wasm']
        subprocess.run(['node','-e','for(const f of process.argv.slice(1)){if(!WebAssembly.validate(require("fs").readFileSync(f)))process.exit(1)}',*files],check=True)
        print(name,*(p.stat().st_size for p in files))
        count+=1
print('validated',count)
