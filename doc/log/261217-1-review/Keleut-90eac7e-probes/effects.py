import subprocess as sp
import itertools, os, tempfile, json
from pathlib import Path
allprogs = []
for i,(a,b,d) in enumerate(itertools.product(
  ['{ let x = resume(3); echoln("a"); x + 1 }', 'resume(3)', '1', '{ let x = resume(3); resume(4) }','{ perform stop(); resume(3) }'],
  ['perform ask()', '{ let t = perform ask(); perform stop(); t }','{ perform tick(); perform ask() }','{ perform tick(); perform stop(); 91 }','{ let x = perform ask(); x / 0 }'],
  ['{ let z = resume(2); z + 10 }', '20', 'resume(25)', 'if false then resume(resume(2)) else 30','{ let a = 1 / 0; 7 }'])):
 s=f'''effect Fail = {{ stop: () => Never }}
effect Tick = {{ tick: () => Unit }}
effect Ask = {{ ask: () => Int32 }}
let t() = (
  ((finally_(fn() => {{ echoln("C"); let i = perform ask(); echoln("D" + show(i)) }},
      fn() => finally_(fn() => {{ echoln("Z"); let y = perform ask(); echoln("Y" + show(y)) }}, fn() => {b}))
    handle {{case tick() => {{echoln("tick"); let x = resume(); x + 12}}
            case cancel => {{ let x = perform ask(); echoln("X" + show(x)) }} }})
    handle {{ case ask() => {a}
           case cancel => {{ let n = perform ask(); echoln("W" + show(n)) }}  }})
    handle {{ case stop() => {{ echoln("N"); 5 }} }})
    handle {{ case ask() => {d}
             case cancel => echoln("V") }}
echoln(show(t()))
'''
 allprogs.append(s)

K,D = os.environ['K'],os.environ['D']
with tempfile.TemporaryDirectory() as d:
    for i,src in enumerate(allprogs):
        Path(d,'test.kel').write_text(src)
        out={}
        for name,cmd in [('dk',[D]),('dk-ir',[D,'--via-ir']),('interp',[K,'run','--backend','interp','--gc-stress']),('jit',[K,'run','--backend','jit','--tier','jit-only','--gc-stress']),('wasm',[K,'run','--backend','wasm'])]:
            p=sp.run(cmd+['test.kel'],cwd=d,stdout=sp.PIPE,stderr=sp.STDOUT,text=True,timeout=45)
            out[name]=(p.returncode,p.stdout)
        print(json.dumps(dict(id=i,src=src,results=out,equal=len(set(out.values()))==1),ensure_ascii=False),flush=True)
