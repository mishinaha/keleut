import itertools,subprocess,os,sys
from concurrent.futures import ThreadPoolExecutor
B=os.path.expanduser('~/keleut-runs/261216-plan/bin/')
pre='''type class Fu[F[_]] { val mp[A, B]: (F[A], (A) => B) => F[B] }
type instance Fu[List[_]] { let rec mp(xs, f) = xs match { case Nil => Nil case Cons(x, t) => Cons(f(x), mp(t, f)) } }
newtype W[E] = W(() => Int32 @ E)
newtype RR[R] = RR({a: Int32 extends R})
newtype H[F[_]] = H(F[Int32])
'''
# (tparams, param, param ty, ret, body, args list)
sigs=[]
for c in ['Show','Eq','Show + Eq','Fu','Add']:
  for (pt,tv,body,args) in [
    ('{a: Int32 extends R}','R','x.a',['{a = 1, b = 2}','{a = 1}','u','{a = 1 extends u}','{c = 3, a = 1 extends u}']),
    ('{extends R}','R','1',['{a = 1, b = 2}','{}','u','{z = 1 extends u}']),
    ('#A(Int32) | R','R','1',['#A(1)','#B','u']),
    ('() => Int32 @ R','R','1',['fn() => 1','fn() => { echoln("x"); 1 }','u','fn() => { u(); 1 }']),
    ('() => Int32 @ {Console extends R}','R','1',['fn() => 1','fn() => { echoln("x"); 1 }','fn() => { perform Q.q(1); 1 }']),
    ('W[R]','R','1',['W(fn() => 1)','W(fn() => { echoln("x"); 1 })','W(u)']),
    ('RR[R]','R','1',['RR({a = 1, b = 2})','RR({a = 1})','RR(u)','RR({a = 1, b = "s" extends u})']),
    ('H[R]','R','1',['H(Some(1))','H(Cons(1, Nil))','H(u)']),
    ('R[Int32]','R[_]','1',['Some(1)','Cons(1, Nil)','u']),
    ('List[R]','R','1',['Cons(1, Nil)','Cons({a = 1}, Nil)','Cons(u, Nil)','Nil']),
    ('(R) => Int32','R','1',['fn(x) => 1','fn(x) => x','u','fn(x) => x.a','fn({a = a, b = b}) => a + b']),
    ('{a: R}','R','1',['{a = 1}','{a = u}','{a = {b = 1 extends u}}','{a = Some({b = u})}']),
  ]:
    for a in args: sigs.append((c,pt,tv,body,a))
def progs():
  for (c,pt,tv,body,a) in sigs:
    d=f'f[{tv.replace("R[_]","R[_]")}: {c}](x: {pt}): Int32 @ {{}} = {body}'
    d2=f'f[{tv}: {c}](x: {pt}) = {body}'
    q='effect Q = { q: (Int32) => {} }\n'
    use={'lam':f'let k = fn(u) => f({a})\n','fun':f'let k(u) = f({a})\n','rec':f'let rec k(u) = f({a})\n','blk':f'let k(u) = {{ let g(z) = f({a})\n g(u) }}\n',
     'blkrec':f'let k(u) = {{ let rec g(z) = h(z)\n and h(z) = f({a})\n g(1) }}\n'}
    if 'u' not in a.replace('fn','').replace('true',''): use['stmt']=f'echoln(show(f({a})))\n'
    for un,u in use.items():
      yield ('fwd',un,q+pre+u+'let '+d+'\n')
      yield ('inner',un,q+pre+'let t() = {\n let '+d2+'\n '+u.replace('\n','\n ')+'\n 1 }\n')
      yield ('let',un,q+pre+'let '+d2+'\n'+u)
      if un!='stmt' :
        yield ('and',un,q+pre+'let rec '+__import__('re').sub(r'^let (rec )?','',u).rstrip('\n')+'\nand '+d+'\n')
        yield ('and2',un,q+pre+'let rec '+d+'\nand '+__import__('re').sub(r'^let (rec )?','',u)+'\n')
    yield ('meth','',q+pre+f'type class M[A] {{ val f[{tv}: {c}]: ({pt}, A) => Int32 }}\nlet k(u) = f({a}, 1)\n')
    yield ('ext','',q+pre+f'let k(u) = f({a})\nextern "prim" let f[{tv}: {c}](x: {pt}): Int32\n')
    yield ('imeth','',q+pre+f'type class M[A] {{ val f[{tv}]: ({pt}, A) => Int32 }}\ntype instance M[Int32] {{ let f[{tv}: {c}](x: {pt}, y) = {body} }}\nlet k(u) = f({a}, 1)\n')
os.makedirs('g',exist_ok=True)
def run(i,p):
  fn=f'g/{i}.kel'; open(fn,'w').write(p[2])
  r=[]
  for v in ('old','new'):
    x=subprocess.run(f'(ulimit -v 12000000; timeout 20 {B}diktor-{v} {fn})',shell=True,capture_output=True,text=True)
    r.append((x.returncode,(x.stdout+x.stderr)))
  return i,p,r
from collections import Counter
C=Counter(); ex={}
ps=list(progs()); print(len(ps))
with ThreadPoolExecutor(8) as e:
  for i,p,r in e.map(lambda t:run(*t),enumerate(ps)):
    k=(p[0],r[0][0],r[1][0],'BUG' in r[0][1],'BUG' in r[1][1]); C[k]+=1
    ex.setdefault(k,[]).append(i)
    if r[1][0] not in(0,1) or 'BUG' in r[1][1] : (None if '未束縛の変数: f' in r[1][1] else print('!!',i,r[1]))
for k,v in sorted(C.items()): print(k,v,ex[k][:4])
print('--- kind-correct but newly rejected')
