"""release ビルド2種の比較。Linux。KELEUT はリポジトリのルート。"""
from pathlib import Path
import os,subprocess as sp,re,tempfile,json,resource
src=(Path(os.environ["KELEUT"])/'rustkeleut/crates/keleut-cli/tests/run_cmd.rs').read_text()
s=src.split('fn eq_cancel_source(n: u32) -> String {')[1].split('format!(')[1].split(')\n}')[0].strip()[1:-1]
s=re.sub(r'\\\n\s*','',s).encode().decode('unicode_escape').format(n=200000)
with tempfile.TemporaryDirectory() as d:
    Path(d,'eqc.kel').write_text(s)
    for case,limits,args,data in [('repl',[393216,524288,655360],['repl','--no-prelude'],'1 + 1\nlet x = 2\nx\n'), ('eq',[500000,575000,650000,750000],['run','--native-stack','200m','--backend','interp','eqc.kel'],'')]:
        for lim in limits:
            for tool in ['K','K_NO_LLVM']:
                r=sp.run([os.environ[tool]]+args,input=data,cwd=d,capture_output=True,text=True,timeout=90,preexec_fn=lambda:resource.setrlimit(resource.RLIMIT_AS,(lim*1024,lim*1024)))
                print(json.dumps([case,lim,tool,r.returncode,r.stdout,r.stderr],ensure_ascii=False),flush=True)
