"""Keleut 90eac7e の観測。修正後に比較できるよう結果を標準出力に JSON Lines で書く。"""
from pathlib import Path
import subprocess as sp, tempfile, os, json, hashlib
K,D = os.environ["K"], os.environ["D"]
os.chdir(Path(__file__).resolve().parent/'cases')
def measure(src,mode,cmd):
    r=sp.run(cmd, capture_output=True,timeout=90)
    data=dict(file=src,mode=mode,code=r.returncode,stdout=r.stdout.decode(),stderr=r.stderr.decode())
    print(json.dumps(data,ensure_ascii=False),flush=True)
def comp(src):
    with tempfile.TemporaryDirectory() as tmp:
        out=Path(tmp)/'out.kir'
        kr=sp.run([K,'emit-kir','-o',str(out),src],capture_output=True,timeout=90)
        dk=sp.run([D,'--emit-ir',str(Path(tmp)/'dk.kir'),src],capture_output=True,timeout=90)
        if kr.returncode or dk.returncode: raise RuntimeError((src,kr.stderr,dk.stderr))
        kir=out.read_bytes()
        print(json.dumps(dict(file=src,mode='kir',identical=kir==(Path(tmp)/'dk.kir').read_bytes(),bytes=len(kir),sha256=hashlib.sha256(kir).hexdigest())),flush=True)
        for depth in ([2,3] if src in ('memo.kel','cache.kel') else [None]):
            opts=[] if not depth else ['--max-depth',str(depth)]
            for name, cmd in [('diktor-kir',[D]+opts+['--run-ir']), ('interp-kir',[K,'run','--backend','interp']), ('jit-kir',[K,'run','--backend','jit','--tier','jit-only']), ('wasm-kir',[K,'run','--backend','wasm'])]:
                measure(src,name+(f'-{depth}' if depth else ''),cmd+([] if name=='diktor-kir' else opts)+[str(out)])
for f in sorted(Path().glob('*.kel')):
    s=f.name
    if s in ('std_mod.kel','collision.kel','module.kel'): continue
    if s in ("libeq.kel","maineq.kel","memo.kel","stop.kel","restart.kel"):
        text=sp.run([K,"emit-kir","--text",s],capture_output=True,text=True,check=True).stdout
        print(json.dumps(dict(file=s,mode="kir-lines",lines=[l for l in text.splitlines() if ("dvariant" in l or "dictapp" in l or "Log" in l or "stop" in l) and len(l)<3000][-5:]),ensure_ascii=False),flush=True)
    if s.startswith("display") or s.startswith("mixed") or s in ("heap1.kel","heap1a.kel","heap2.kel","ref_fold.kel"):
        measure(s,'rust-check',[K,'check',s])
        measure(s,'diktor-check',[D,'--type-check',s])
    if s in ('variant.kel','variant_name.kel'):
        measure(s,'ast-rust',[K,'dump','ast',s])
        measure(s,'ast-diktor',[D,'--dump-ast',s])
    for mode, command in [('diktor',[D]), ('via-ir',[D,'--via-ir']),('interp',[K,'run','--backend','interp']),('jit',[K,'run','--backend','jit','--tier','jit-only']),('wasm',[K,'run','--backend','wasm'])]:
        measure(s,mode,command+[s])
    if s in ('xy.kel','yx.kel','box.kel','box_guard.kel','row_order.kel','row_reversed.kel'):
        measure(s,'strict-diktor',[D,'--strict-exhaustive',s])
        measure(s,'strict-rust',[K,'run','--strict-exhaustive',s])
    if s in ('arity1032.kel','arity1033.kel','memo.kel','cache.kel','sincase.kel','unwind.kel','eqyx.kel','stop.kel','restart.kel','rev.kel','ref_fold.kel','traversal.kel'):
        comp(s)
