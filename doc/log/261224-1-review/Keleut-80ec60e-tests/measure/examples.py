"""言語仕様の Keleut コードブロックを単独で試す。引数は LangSpec.md。"""
from pathlib import Path
import os, re, subprocess, tempfile, sys
s=Path(sys.argv[1]).read_text()
d=os.getenv('DIKTOR','diktor')
k=os.getenv('KELEUT','keleut')
def compare(a,b):
    x,y=(subprocess.run(c+[str(path)],capture_output=True,timeout=10) for c in [a,b])
    assert (x.returncode,x.stdout,x.stderr)==(y.returncode,y.stdout,y.stderr),(start,x,y)
    return x.returncode
with tempfile.TemporaryDirectory() as tmp:
    path=Path(tmp)/'snippet.kel'
    for m in re.finditer(r'^```keleut\n(.*?)^```$',s,re.S|re.M):
        start=s.count('\n',0,m.start())+1
        path.write_text(m.group(1))
        check=compare([d,'--type-check'],[k,'check'])
        status='-' if check else compare([d],[k,'run','--backend','interp'])
        print(start,check,status)
