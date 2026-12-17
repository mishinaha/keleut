import re,glob,collections,sys
R='/home/sumito3478/repo/keleut/'
# old planB
d=R+'doc/log/261002-2-spike/blk/show-open-var-runtest.txt'
tot=sh=0; ex=[]
shf=collections.Counter()
f=None
for l in open(d,errors='replace'):
    if l.startswith('+++'): f=l.split('/')[-1].strip()
    if re.match(r'^\+ ',l):
        tot+=1
        vs=re.findall(r'@ (_?R\d+)\b',l)
        c=collections.Counter(re.findall(r'\b_?R\d+\b',l))
        if any(c[v]>=2 for v in vs): sh+=1; shf[f]+=1; ex.append(l.strip())
print('planB changed',tot,'shared',sh,dict(shf))
print('\n'.join(ex[:60]))
# current
def scan(gl):
    n=arrow=multi=cand=0; files=collections.Counter(); diag=0
    for f in glob.glob(R+gl,recursive=True):
        for l in open(f,errors='replace'):
            if not l.startswith('  ') or l[2:4] in('$ ','> '): continue
            m=re.match(r"^  (?:keleut> |> )?([A-Za-z_][\w.]*) : (.*)$",l)
            if m:
                n+=1; t=m[2]
                if '=>' in t:
                    arrow+=1
                    k=t.count('=>')
                    bare=k-len(re.findall(r'@',t))
                    if bare>=1 and (k>=2 or re.search(r'\bR\d+',t)):
                        cand+=1; files[f.split('/')[-1]]+=1
            elif '=>' in l and 'エラー' in l and '型' in l: diag+=1
    print(gl,'typelines',n,'arrow',arrow,'candidate upper bound',cand,'files',len(files),'diag lines w/ arrow',diag)
    print(files.most_common(12))
scan('diktor/test/*.t'); scan('rustkeleut/conformance/**/*.t')
