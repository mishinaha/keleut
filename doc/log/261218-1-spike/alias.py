from lexu import *
from collections import Counter
BIN=[x for x in sys.argv[1:]] or [B+'diktor',B+'keleut']
PT={t[1] for t in lex(open(P).read()) if t[0]=='id' and t[1][0].isupper() and len(t[1])>1}|set('Int32 Int64 String Boolean Float64 Unit Ref Array Heap Never'.split())
class Bad(Exception):pass
def ptype(ts,k):
    """付録A.7 の型。(次の位置, 部分式の区間のリスト, 種類)"""
    spans=[]
    def T(k): return ts[k][1] if k<len(ts) else ''
    def ty(k):
        s=k
        if T(k)=='(':
            c=close(ts,k)
            if c is None: raise Bad
            if T(c+1)=='=>':
                j=k+1
                while j<c:
                    j=ty(j)
                    if T(j)==',': j+=1
                    elif j!=c: raise Bad
                j=ty(c+2)
                omit=True
                if T(j)=='@': j=eff(j+1);omit=False
                elif T(c+2)=='(' : 
                    cc=close(ts,c+2);omit = T(cc+1)!='=>' 
                spans.append((s,j,'arrow_omit' if T(j-1)and omit else 'arrow'));return j
        j=app(k)
        u=False
        while T(j)=='|': j=app(j+1);u=True
        if u: spans.append((s,j,'union'))
        return j
    def app(k):
        s=k;a=T(k)
        if a in('(',):
            c=close(ts,k);j=k+1
            while j<c:
                j=ty(j)
                if T(j)==',': j+=1
                elif j!=c: raise Bad
            j=c+1;spans.append((s,j,'paren'));return j
        if a=='{': 
            j=brace(k);spans.append((s,j,'brace'));return j
        if ts[k][0]=='hash':
            j=k+1
            if T(j)=='(':
                c=close(ts,j);j+=1
                while j<c:
                    j=ty(j)
                    if T(j)==',': j+=1
                    elif j!=c: raise Bad
                j=c+1
            spans.append((s,j,'hash'));return j
        if ts[k][0]!='id' or a in KW: raise Bad
        j=k+1
        while T(j)=='.': j+=2
        if T(j)=='[':
            c=close(ts,j);j+=1
            while j<c:
                if T(j)=='_': j+=1
                else: j=ty(j)
                if T(j)==',': j+=1
                elif j!=c: raise Bad
            j=c+1;spans.append((s,j,'app'))
        else: spans.append((s,j,'name'))
        return j
    def brace(k):
        c=close(ts,k);j=k+1
        while j<c:
            if T(j)=='extends': j=ty(j+1)
            elif T(j+1)==':': j=ty(j+2)
            else:
                n=len(spans);j=app(j)
                if T(j-1)!=']' : pass
                del spans[n:]
            if T(j)==',': j+=1
            elif T(j)=='extends': pass
            elif j!=c: raise Bad
        return c+1
    def eff(k):
        n=len(spans)
        j=brace(k) if T(k)=='{' else app(k)
        del spans[n:]
        return j
    return ty(k),spans
def cands(s,ts):
    e=enclosing(ts);g=lambda k:ts[k][1] if 0<=k<len(ts) else ''
    out=[];pub=False;done=-1;stmt=''
    decl=set();mod=set();hk=set();modend=-1
    for k,(a,t,_,_) in enumerate(ts):
        if t=='module': modend=close(ts,k+2) or -1
        if t in('type','newtype','effect') and g(k+1)[:1].isupper(): (mod if k<modend else decl).add(g(k+1))
        if t=='type' and g(k+1)in('class',): decl.add(g(k+2))
        if t[0].isupper() and g(k+1)=='[' and g(k+2)=='_' and g(e[k])=='[': hk.add((t,g(k+3)))
    for k,(a,t,_,_) in enumerate(ts):
        if t in('let','newtype','type','effect','extern','val','with','fn') and a=='id':
            if t!='fn' : stmt=t; pub= g(k-1)=='pub'
        if t!=':' or k<done: continue
        en=e[k]; eb=g(en)
        if eb=='[' : continue            # 型パラメータの制約
        if stmt=='type' : continue
        if stmt=='effect': continue
        try: j,sp=ptype(ts,k+1)
        except (Bad,IndexError,TypeError): out.append(None);done=k+1;continue
        done=j
        # 値束縛の先頭か
        head = g(k-2)in('let','rec','and')
        for (x,y,kd) in sp:
            if pub and any('arrow_omit'==q[2] and x<=q[0] and q[1]<=y for q in sp): continue
            if x==k+1 and head and kd=='arrow_omit': continue
            if kd=='name': continue
            out.append((x,y,kd,stmt,x==k+1,pub))
    return out,decl,mod,hk
def build(s,ts,c,decl,mod,hk):
    x,y,kd,stmt,top,pub=c
    ps=[]
    for k in range(x,y):
        a,t,_,_=ts[k]
        if a!='id' or t in KW or ts[k-1][1]=='.' and k>x: continue
        if t[0].isupper():
            if ts[k+1][1]=='.' : continue
            if t in mod: return None
            if t in PT or t in decl: continue
            if t not in ps: ps.append(t)
        else:
            if ts[k+1][1]==':' or t=='_': continue
            if t not in ps: ps.append(t)
    h=dict(hk);pl=[]
    for p in ps: pl.append(p)
    txt=s[ts[x][2]:ts[y-1][3]]
    if re.search(r'\bTODO\b',txt): return None
    dd=[]
    for p in ps:
        m=re.search(r'\b'+p+r'(\[\s*_[\s,_]*\])',s); dd.append(p+(m.group(1) if m else ''))
    d='type Zq9'+('['+', '.join(dd)+']' if dd else '')+' = '+re.sub(r'\s+',' ',re.sub(r'//[^\n]*','',txt))+'\n'
    use='Zq9'+('['+', '.join(ps)+']' if ps else '')
    if kd=='union' or True: pass
    i=ts[0][2]
    if ts[0][1]=='from':return None
    base=s[:i]+d+s[i:]
    new=s[:i]+d+s[i:ts[x][2]]+use+s[ts[y-1][3]:]
    return base,new
if __name__=='__main__':
    jobs=[];st=Counter()
    for n,fl in rows():
        s=open(C+n,newline='').read();ts=lex(s)
        if not ts: continue
        try: r,decl,mod,hk=cands(s,ts)
        except ZeroDivisionError: continue
        st['parse失敗']+=sum(c is None for c in r);r=[c for c in r if c]
        rng=random.Random(n);rng.shuffle(r)
        for i,c in enumerate(r[:5]):
            b=build(s,ts,c,decl,mod,hk)
            if b: jobs.append((n,i,c,fl,s,b))
            else: st['build skip']+=1
    def one(j):
        n,i,c,fl,s,(b,w)=j;p=os.getcwd()+'/out/'+n.replace('/','__')[:-4]+f'.{i}'
        for x,q in(('o',s),('d',b),('a',w)): open(p+x+'.kel','w',newline='').write(q)
        return j,p,[[run(z,p+x+'.kel',fl)[:] for x in'oda'] for z in BIN]
    with cf.ThreadPoolExecutor(12) as ex:
        for j,p,R in ex.map(one,jobs):
            c=j[2];st['pairs']+=1;st['kind '+c[2]]+=1
            o,d,a=R[0]
            if d[0] in(0,3) and a[0] in (0,3): st['both acc']+=1
            for z,(o,d,a) in zip(BIN,R):
                if o[:2]!=d[:2]: st['DECLONLY '+z[-6:]]+=1;print('DECL',z[-6:],p.split('out/')[1],o[0],d[0],d[2].decode()[-150:].split('型エラー')[-1].strip())
                if d[:2]!=a[:2]: st['DIFF '+z[-6:]]+=1;print('DIFF',z[-6:],p.split('out/')[1],c[2:],d[0],a[0],(a if a[0] in(1,2) else d)[2].decode()[-230:])
    print(dict(st))
