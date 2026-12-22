"""Keleut 441b3b62 の観察結果を記録する。通常の観察用入力には意図的な型エラーと実行時エラーを含む。"""
from pathlib import Path
import os,sys,subprocess as sp,tempfile,json
here=Path(__file__).resolve().parent
dk,kr=os.environ.get("DIKTOR","diktor"),os.environ.get("KELEUT","keleut")
def run(args, data=None):
    r=sp.run(args, input=data, cwd=here, capture_output=True,timeout=30)
    return r.returncode, r.stdout, r.stderr
def emit(test,mode,r):
    print(json.dumps(dict(test=test,mode=mode,exit=r[0],stdout=r[1].decode(),stderr=r[2].decode()),ensure_ascii=False))
def must(args):
    r=run(args)
    if r[0]: raise RuntimeError((args,r))
    return r
def main():
    with tempfile.TemporaryDirectory() as td:
        t=Path(td)
        passed=0
        for p in sorted((here/'cases').glob('*.kel')):
            f=str(p.relative_to(here))
            for mode,cmd in [('Dcheck',[dk,'--type-check']),('Rcheck',[kr,'check']),('Dast',[dk]),('Dkir',[dk,'--via-ir']),('Rinterp',[kr,'run','--backend','interp'])]:
                r=run(cmd+[f])
                emit(p.stem,mode,r)
                if mode=='Rcheck' and r[0]==0 and '--wasm' in sys.argv:
                    out=t/p.stem
                    must([kr,'build','--target','wasm','-o',str(out),f])
                    must(['node','-e','const fs=require("fs"); for(let file of process.argv.slice(1)){if(!WebAssembly.validate(fs.readFileSync(file)))process.exit(1)}',str(out/'program.wasm'),str(out/'rt.wasm')])
                    passed+=1
            if p.stem in ('row','row-empty','row-wild','row-reverse','row-tuple','capture-quiet'):
                for mode,cmd in [('Dstrict',[dk,'--type-check']),('Rstrict',[kr,'check'])]:
                    emit(p.stem,mode,run(cmd+['--strict-exhaustive',f]))
            if p.stem in ('capture','capture-quiet','capture-read','repl-order'):
                for mode,cmd in [('Drepl',[dk,'--repl']),('Rrepl',[kr,'repl'])]:
                    emit(p.stem,mode,run(cmd,p.read_bytes()))
            if p.stem in ('mix','sin','dict','capture-quiet','forward-late','discard'):
                a,b=t/'a.kir',t/'b.kir'
                must([dk,'--emit-ir',str(a),f])
                must([kr,'emit-kir','-o',str(b),f])
                if a.read_bytes()!=b.read_bytes(): raise ValueError('KIR differs: '+f)
                print(json.dumps(dict(test=p.stem,mode="kir-byte-equal",size=a.stat().st_size)))
                if p.stem=='sin':
                    emit(p.stem,'shared-D',run([dk,'--run-ir',str(a)]))
                    emit(p.stem,'shared-R',run([kr,'run','--backend','interp',str(a)]))
                if p.stem=='mix':
                    for depth in range(1,33):
                        cmd=['--max-depth',str(depth)]
                        ref=run([dk]+cmd+['--run-ir',str(a)])
                        for flag in ('--gc-stress','--no-yield-prune'):
                            got=run([kr,'run','--backend','interp',flag]+cmd+[str(a)])
                            if got!=ref: raise ValueError((flag,depth,ref,got))
                        emit('mix','depth-'+str(depth),ref)
        if '--wasm' in sys.argv: print(json.dumps({'wasm-build-validate':passed}))
if __name__=='__main__': main()
