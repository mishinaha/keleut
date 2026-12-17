# §18 の変換をコーパスに掛ける試作。 xform.py CORPUS PRELUDE BIN OUT
import sys,re,os,subprocess,random,concurrent.futures as cf
corpus,prelude,binp,out=sys.argv[1:5]
TOK=re.compile(r'''(?P<ws>[ \t\r\n]+)|(?P<lc>//[^\n]*)|(?P<bc>/\*)|(?P<str>"(?:\\.|[^"\\])*")|(?P<num>\d[0-9A-Za-z_]*(?:\.\d*[0-9A-Za-z_]*(?:[eE][+-]?\d+)?)?)|(?P<hash>\#[A-Za-z]\w*)|(?P<id>[A-Za-z_]\w*)|(?P<op>\?\?\?|\.\.\.|=>|==|!=|<=|>=|&&|\|\||.)''',re.S)
KW=set('let rec and type newtype effect class instance module pub extern val with perform resume run fn from import if then else match handle case extends true false'.split())
def lex(s):
    i=0;r=[]
    while i<len(s):
        m=TOK.match(s,i)
        if not m: return None
        k=m.lastgroup
        if k=='bc':
            d=1;j=i+2
            while d and j<len(s):
                if s.startswith('/*',j): d+=1;j+=2
                elif s.startswith('*/',j): d-=1;j+=2
                else: j+=1
            i=j;continue
        if k not in('ws','lc'): r.append((k,m.group(),i,m.end()))
        i=m.end()
    return r
PRE={t[1] for t in lex(open(prelude).read()) if t[0]=='id'}
def enclosing(ts):
    st=[];e=[]
    for k,(a,t,_,_) in enumerate(ts):
        if t in(')',']','}') and a=='op' and st: st.pop()
        e.append(st[-1] if st else -1)
        if t in('(','[','{') and a=='op': st.append(k)
    return e
def sub(s,ts,f):
    o=[];p=0
    for k,t in enumerate(ts):
        n=f(k,t)
        if n is not None: o+= [s[p:t[2]],n];p=t[3]
    return ''.join(o)+s[p:]
def t_rename(s,ts,rng):
    e=enclosing(ts);bad=set();low=set();up=set();tp=set();badu=set()
    g=lambda k:ts[k][1] if 0<=k<len(ts) else ''
    for k,(a,t,_,_) in enumerate(ts):
        if a!='id' or t in KW: continue
        p,n,en=g(k-1),g(k+1),e[k]; eb=g(en) if en>=0 else ''
        if t[0].islower() or t[0]=='_':
            if t=='_': continue
            low.add(t)
            if p in('.','\\','val','perform','import') or n=='.': bad.add(t)
            if t in PRE or re.match(r'_\d+$',t): bad.add(t)
            if eb=='{' and p in('{',',') and n in(':','=',',','}','with'): bad.add(t)
            if eb=='(' and p in('(',',') and n=='=': bad.add(t)
            if eb=='(' and p in('(',',') and n==':' and re.match('[A-Z]',g(en-1)): bad.add(t)
        else:
            if eb=='[' and p in('[',',') and n in(']',',',':'): tp.add(t)
            if p in('type','newtype','effect','class','module','instance','|','.','case','import','+') or n in('(','.') or t in PRE and len(t)>1: badu.add(t)
            if p=='=' or p==':' and eb=='[': badu.add(t) if p==':' else None
    if 'extern' in {t[1] for t in ts}:
        for k in range(len(ts)-1):
            if ts[k][0]=='str' and g(k+1)=='let': bad.add(g(k+2))
    L=sorted(low-bad);U=sorted(u for u in tp-badu if len(u)<=2)
    if not L and not U: return []
    m1={w:f'zq{i}_' for i,w in enumerate(L)};m1.update({w:f'Zq{i}_' for i,w in enumerate(U)})
    r=[('fresh',m1)]
    for nm in('perm',):
        a=L[:];rng.shuffle(a);b=U[:];rng.shuffle(b)
        m=dict(zip(L,a));m.update(zip(U,b));r.append((nm,m))
    return [(nm,sub(s,ts,lambda k,t:m.get(t[1]) if t[0]=='id' else None)) for nm,m in r]
def split(s,ts,lo,hi):
    r=[];d=0;st=lo
    for k in range(lo,hi):
        t=ts[k][1];op=ts[k][0]=='op'
        if op and t in'([{': d+=1
        elif op and t in')]}': d-=1
        elif d==0 and op and t==',': r.append((st,k));st=k+1
    r.append((st,hi));return r
def close(ts,k):
    d=0
    for j in range(k,len(ts)):
        if ts[j][0]=='op':
            if ts[j][1] in'([{': d+=1
            elif ts[j][1] in')]}':
                d-=1
                if d==0: return j
    return None
def t_label(s,ts,rng):
    # 最も内側から順に並べ替えるため、1 か所ずつ書き換えて字句解析し直す
    n=0;pos=0
    while True:
        ts=lex(s);done=True
        for k,t in enumerate(ts):
            if t[2]<pos or t[1]!='{' or t[0]!='op' or k+2>=len(ts): continue
            a,b=ts[k+1],ts[k+2]
            rec=a[0]=='id' and a[1][0].islower() and a[1] not in KW and b[1]==':' and not(k>=2 and ts[k-1][1]=='=' and 'effect' in [x[1] for x in ts[max(0,k-8):k]])
            row=a[0]=='id' and a[1][0].isupper() and k>0 and ts[k-1][1]=='@'
            if not(rec or row): continue
            c=close(ts,k)
            if c is None: continue
            h=c;d=0
            for j in range(k+1,c):
                if ts[j][0]=='op' and ts[j][1] in'([{': d+=1
                elif ts[j][0]=='op' and ts[j][1] in')]}': d-=1
                elif d==0 and ts[j][1]=='extends': h=j;break
            ps=[p for p in split(s,ts,k+1,h) if p[0]<p[1]]
            ls=[ts[p[0]][1] for p in ps]
            if len(ps)<2 or len(set(ls))<len(ls): continue
            x=[s[ts[p[0]][2]:ts[p[1]-1][3]] for p in ps]
            y=x[:]
            while y==x: rng.shuffle(y)
            s=s[:ts[ps[0][0]][2]]+', '.join(y)+s[ts[ps[-1][1]-1][3]:]
            n+=1;pos=t[2]+1;done=False;break
        if done: break
    return [('label',s)] if n else []
def t_alias(s,ts,rng):
    e=enclosing(ts)
    if any(t[1]=='from' for t in ts) or not ts: return []
    use=set()
    def f(k,t):
        if t[0]!='id' or t[1] not in('Int32','Int64','String','Boolean','Float64'): return None
        j=e[k]
        while j>=0:
            if ts[j][1]=='[' and 'instance' in [x[1] for x in ts[max(0,j-12):j]]: return None
            j=e[j]
        if k and ts[k-1][1] in('type','newtype','effect','class','module','|','.') or k+1<len(ts) and ts[k+1][1]in('.','('): return None
        use.add(t[1]);return 'Zq'+t[1]
    b=sub(s,ts,f)
    if not use: return []
    q=ts[0][2];d=''.join(f'type Zq{u} = {u}\n' for u in sorted(use))
    return [('alias',b[:q]+d+b[q:])]
START=('let','type','newtype','effect','module','pub','extern','with')
def stmts(s,ts):
    d=0;r=[]
    for k,t in enumerate(ts):
        if d==0 and(t[2]==0 or s[t[2]-1]=='\n') and (t[0]in('id','num','str','hash') and t[1] not in('and','match','handle','then','else','case','extends','import') or t[1]in'({!'): r.append(k)
        if t[0]=='op' and t[1] in'([{': d+=1
        if t[0]=='op' and t[1] in')]}': d-=1
    return r
def t_swap(s,ts,rng):
    st=stmts(s,ts);R=[]
    if len(st)<2 or any(t[1] in('with','module') and not 0 for t in (ts[k] for k in st)) or ts[st[0]][1]=='from': return []
    st.append(len(ts));I=[]
    for a,b in zip(st,st[1:]):
        w=[t[1] for t in ts[a:b]];x=w[1:] if w[0]=='pub' else w
        ids={t[1].lstrip('#') for t in ts[a:b] if t[0]in('id','hash') and t[1] not in KW}
        if x[0]=='let':
            rec=len(x)>1 and x[1]=='rec';j=2 if rec else 1
            fun=rec or(len(x)>j+1 and re.match(r'[a-z_]\w*$',x[j]) and x[j+1]in'([')
            B={x[j]} if fun else set(ts[a+(w[0]=='pub')+1+i][1] for i in range(len(x)) if i+1<len(x) and (x[:i+2].count('=')==0) and re.match('[a-z_]',x[i+1]))
            if rec:
                B|={x[i+1] for i in range(len(x)-1) if x[i]=='and'}
            kind='F' if fun else 'V'
        elif x[0]=='type' and len(x)>1 and x[1]=='instance': kind='I';B=set()
        elif x[0]in('type','newtype','effect','extern'):
            # 宣言が束縛しうる名前を、現れる識別子すべてと見る(多めに数える)
            kind='F';B=ids-PRE
        else: kind='V';B=set()
        I.append((a,b,kind,B,ids))
    owner={}
    for i,x in enumerate(I):
        for n in x[3]: owner.setdefault(n,[]).append(i)
    inst=[i for i,x in enumerate(I) if x[2]=='I']
    def refs(i):
        seen={i};q=[i];R=set()
        while q:
            j=q.pop();R|=I[j][4]
            for n in I[j][4]:
                for o in owner.get(n,()):
                    if o not in seen: seen.add(o);q.append(o)
            for o in inst:
                if o not in seen: seen.add(o);q.append(o)
        return R
    for i in range(len(I)-1):
        p,q=I[i],I[i+1]
        if 'I' in(p[2],q[2]) or p[2]=='V'==q[2] or p[3]&q[3] or p[3]&refs(i+1) or q[3]&refs(i): continue
        A=s[ts[p[0]][2]:ts[p[1]-1][3]];B=s[ts[q[0]][2]:ts[q[1]-1][3]]
        R.append((f'swap{i}',s[:ts[p[0]][2]]+B+'\n'+A+'\n'+s[ts[q[1]-1][3]:]))
    return R
def run(path,flags):
    try: r=subprocess.run([binp]+EXTRA+flags+[path],capture_output=True,timeout=20,stdin=subprocess.DEVNULL);return r.returncode,r.stdout
    except subprocess.TimeoutExpired: return 'T',b''
EXTRA=['run','--backend','interp'] if os.path.basename(binp)=='keleut' else []
def one(l):
    c=l.rstrip('\n').split('\t');f=os.path.join(corpus,c[0]);fl=c[2] if len(c)>2 else ''
    if fl not in('?','','-') : return c[0],'flags',[]
    try: s=open(f,newline='').read()
    except UnicodeDecodeError: return c[0],'utf8',[]
    ts=lex(s)
    if not ts: return c[0],'lex',[]
    rng=random.Random(c[0]);base=run(f,[]);r=[]
    for T in(t_rename,t_label,t_alias,t_swap):
        for nm,x in T(s,ts,rng):
            g=os.path.join(out,c[0].replace('/','__')[:-4]+'.'+nm+'.kel')
            open(g,'w',newline='').write(x);y=run(g,[])
            ok= y==base or(nm.startswith('swap') and 1 in(y[0],base[0]))
            acc=base[0] not in(1,2) and y[0] not in(1,2)
            r.append((nm,ok,acc,base,y,g))
            if ok: os.remove(g)
    return c[0],None,r
L=[l for l in open(os.path.join(corpus,'index.tsv')) if l.split('\t')[0].endswith('.kel')]
from collections import Counter
C=Counter();prog=Counter()
with cf.ThreadPoolExecutor(12) as ex:
    for n,sk,r in ex.map(one,L):
        if sk: prog['skip '+sk]+=1;continue
        prog['run']+=1
        for k in {re.sub(r'\d','',x[0]) for x in r}: prog['has '+k]+=1
        for nm,ok,acc,b,y,g in r:
            k=re.sub(r'\d','',nm);C[k,'pairs']+=1;C[k,'both accepted']+=acc
            if not ok: C[k,'DIFF']+=1;print('DIFF',nm,n,b[0],b[1][:40],'->',y[0],y[1][:40])
print(dict(prog));
for k in sorted(C): print(k,C[k])
