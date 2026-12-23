"""V217の1件を切り出して終了値と診断の変化が区別できるかを比べる。"""
import os, tempfile, subprocess, sys, shutil
from pathlib import Path
env = os.environ.copy()
d,k,c = [shutil.which(env.get(var,exe)) for var,exe in (('DIKTOR','diktor'),('KELEUT','keleut'),('KCONFORM','kconform'))]
if not (d and k and c): sys.exit("DIKTOR, KELEUT, KCONFORM を設定")
env['REVIEW_KELEUT'] = str(Path(k).resolve())
with tempfile.TemporaryDirectory() as tmp:
    t=Path(tmp)
    env['TMPDIR']=str(t)
    root = t/'rustkeleut'
    led = root/'conformance/known-diffs.toml'
    led.parent.mkdir(parents=True)
    cram=t/'diktor/test/import.t'
    cram.parent.mkdir(parents=True)
    cram.write_text('\n'*295+r"""  $ mkdir -p dir.kel
  $ printf 'from "./dir" import x\n' > dd.kel
  $ diktor dd.kel
  diktor: ファイルを開けません: dir.kel: Is a directory
  [64]
""")
    correct = """[[diff]]
file = "diktor/test/import.t"
line = 298
pairs = ["kf", "x-ir", "kr-ki", "kr-kj", "kr-kt", "kr-ka", "kr-km", "kr-kw"]
reason = "診断の接頭辞が keleut: である(Diktor は diktor:)"
ledger = "V217"
"""
    proxy = t/'changed'
    proxy.write_text("""#!/bin/sh
if [ "$1" = "check" ]; then
    echo 'a completely different diagnostic' >&2
    exit 1
fi
exec "$REVIEW_KELEUT" "$@"
""")
    proxy.chmod(0o700)
    for title,exe,ledger,code in [('original',k,correct,0),('changed',proxy,correct,0),('changed-without-V217',proxy,'',1)]:
        led.write_text(ledger)
        r=subprocess.run([c,'--root',root,'--diktor',d,'--keleut',exe,'--pairs','dk,kf','--check-shim','--verbose',cram],env=env,stderr=subprocess.STDOUT,stdout=subprocess.PIPE,timeout=35)
        print(title,r.returncode)
        print(r.stdout.decode().replace(tmp,'<work>'),end='')
        if r.returncode!=code: raise RuntimeError('結果が対象版の観測と異なる')
