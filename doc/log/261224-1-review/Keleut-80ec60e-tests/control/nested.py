from fuzz import *
import itertools
def srcs():
 for ini,clause,outer,cleanup in itertools.product(
 ['{let z=perform f(); perform q(z) + z}', '{let z=perform f(); perform q(z) + perform f()}','perform stop()','1 / 0','perform f()'],
 ['resume(4)','let x = resume(4); x+1','13','if false then resume(4)+1 else 13','perform q(10)','resume(perform q(10))'],
 ['resume(v*10)','let x = resume(v*10); x+1','13','if false then resume(4)+1 else 13','perform stop()', '1 / 0'],
 ['perform q(11)','perform f()', 'perform stop()', 'perform dead()', '1 / 0']):
  yield f'''effect F = {{ f: () => Int32, dead: () => Never }}
effect Q = {{ q: (Int32) => Int32 }}
effect Stop = {{ stop: () => Never }}
effect D = {{ dummy: () => Int32 }}
let r = (((({ini} handle {{
    case dummy() => resume(1)
    case cancel => {{ echo("D"); let x: Int32 = {cleanup}; echo(show(x)) }}
}}) handle {{
    case f() => {{echo("F"); {clause}}}
    case dead() => {{echo("Z"); 222}}
    case cancel => echo("fc")
    case return(v) => {{echo("fr"); v}}
}}) handle {{
   case q(v) => {{echo("Q"); {outer}}}
   case return(y) => {{echo("qr"); y}}
   case cancel => echo("qc")
}}) handle {{
   case stop() => {{echo("S"); 1024}}
   case return(y) => {{echo("sr"); y}}
   case cancel => echo("sc")
}})
echo(show(r))\n'''
failed=0
for i,src in enumerate(srcs()):
 if not run(src,i, None if i%5 else R([4,5,6,7,8,9])):failed+=1
 if not i%100:print(i,failed,flush=True)
 if failed>5:break
print('generated',i+1,'differences',failed)
