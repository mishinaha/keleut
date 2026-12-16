"""打ち切りの規則の参照モデル。値を遅延でたどって字句を出し、上限で打ち切る。期待値の表を作る"""
import itertools,sys
L=32768; CUT='…(以下省略)'.encode()
def esc(s):
    for b in s:
        yield {34:b'\\"',92:b'\\\\',10:b'\\n',9:b'\\t',13:b'\\r',8:b'\\b'}.get(b, bytes([b]) if 32<=b<=126 else b'\\%03d'%b)
class Ct:
    def __init__(s,n,*f): s.n=n; s.f=f
class Arr:
    def __init__(s,n,x,mut=False): s.n=n; s.x=x; s.mut=mut
class Tup:
    def __init__(s,*f): s.f=f
class Rec:
    def __init__(s,**f): s.f=f
def toks(v):
    st=[v]                       # 明示スタック(イテレータ)で深い値でも再帰しない
    def kids(v):
        if isinstance(v,bool): yield 't',b'true' if v else b'false'
        elif isinstance(v,int): yield 't',str(v).encode()
        elif isinstance(v,bytes):
            yield 't',b'"'
            for e in esc(v): yield 't',e
            yield 't',b'"'
        elif isinstance(v,str): yield 't',v.encode()
        elif isinstance(v,Ct):
            yield 't',v.n.encode()
            if v.f:
                yield 't',b'('
                for i,x in enumerate(v.f):
                    if i: yield 't',b', '
                    yield 'v',x
                yield 't',b')'
        elif isinstance(v,Arr):
            yield 't',b'<mutable [' if v.mut else b'['
            for i in range(v.n):
                if i: yield 't',b', '
                yield 'v',v.x() if callable(v.x) else v.x
            yield 't',b']>' if v.mut else b']'
        elif isinstance(v,Tup):
            yield 't',b'('
            for i,x in enumerate(v.f):
                if i: yield 't',b', '
                yield 'v',x
            yield 't',b',)' if len(v.f)==1 else b')'
        elif isinstance(v,Rec):
            yield 't',b'{'
            for i,(l,x) in enumerate(v.f.items()):
                if i: yield 't',b', '
                yield 't',l.encode(); yield 't',b' = '; yield 'v',x
            yield 't',b'}'
    s=[kids(v)]
    while s:
        r=next(s[-1],None)
        if r is None: s.pop()
        elif r[0]=='t': yield r[1]
        else: s.append(kids(r[1]))
def show(v,lim=L):
    out=bytearray()
    for t in toks(v):
        if len(out)+len(t)>lim: return bytes(out)+CUT
        out+=t
    return bytes(out)
def dag(n):
    v=Ct('L')
    for _ in range(n): v=Ct('N',v,v)
    return v
def lst(xs):
    v=Ct('Nil')
    for x in reversed(xs): v=Ct('Cons',x,v)
    return v
cyc=Ct('Link',None); cyc.f=(Arr(1,cyc,True),)
rec=Ct('Link',None); rec.f=(Rec(next=Arr(1,rec,True),tag=Ct('#A',Ct('End'))),)
fz=Arr(1,cyc,True)
da=Ct('Cell',None); db=Ct('Cell',None)
da.f=(Rec(prev=Arr(1,Ct('Non'),True),next=Arr(1,db,True),v=1),)
db.f=(Rec(prev=Arr(1,da,True),next=Arr(1,Ct('Non'),True),v=2),)
big=b'a'*(1<<22)
cases=dict(
 cyc=cyc,letpat=cyc,supp=cyc,before=cyc,rec=rec,freeze=Tup(Arr(1,cyc),1),dll=db,
 ref=Ct('Link','<ref>'),clo=Ct('Link',Arr(1,'<fn>',True)),marr=Tup(Arr(3,1,True),1),
 dag3=dag(3),dag16=dag(16),dag20=dag(20),dag30=dag(30),suppdag=dag(30),
 lin1000=lst(range(1,1001)),lin40000=lst(range(1,40001)),lin1000000=lst(range(1,1000001)),
 str_fit=b'a'*32766,str_over=b'a'*32767,esc2=b'a'+b'\n'*32768,esc2b=b'\n'*32768,esc4='é'.encode()*16384,
 int_mid=Tup(Arr(10000,12345),1),arr1m=Tup(Arr(1000000,1),1),bigarr=Tup(Arr(60000000,1),1),
 bigstr=lst([big]*1000),
 rec_order=Tup(Rec(a=b'a'*32768,b=b'b'*32768),1),args9=Tup(b'a'*40000))
if __name__=='__main__':
    for n,v in cases.items():
        s=show(v); cut=s.endswith(CUT)
        print(f"| {n} | {len(s)} | {'打ち切る' if cut else '変わらない'} | `{s[:30].decode()}` | `{s[-40:].decode('utf8','replace')}` |")
