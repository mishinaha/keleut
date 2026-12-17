import re,glob,sys
files=['doc/sample.kel','diktor/lib/prelude.kel']+glob.glob('rustkeleut/conformance/**/*.kel',recursive=True)+glob.glob('diktor/test/**/*.kel',recursive=True)+glob.glob('bench/**/*.kel',recursive=True)+glob.glob('rustkeleut/bench/**/*.kel',recursive=True)
# cram heredocs not in corpus too
def bodies(f):
    s=open(f,encoding='utf-8',errors='replace').read()
    return s
files+=glob.glob('diktor/test/*.t')+glob.glob('rustkeleut/conformance/**/*.t',recursive=True)
tot=0;seen=set();nrow=0
for f in files:
    s=bodies(f)
    s=re.sub(r'(?m)^  > ?','',s)
    s=re.sub(r'//.*','',s)
    # whole text: split to declarations with params
    decls=re.split(r'(?m)(?=^\s*(?:pub )?(?:let|type|newtype|extern|and|effect|def)\b)',s)
    for d in decls:
        m=re.match(r'\s*(?:pub )?(?:let(?: rec)?|type instance|type class|type|newtype|extern "\w+"(?: fn)?|and)\s*([\w.]*)\s*\[([^\]=]*(?:\[[^\]]*\][^\]=]*)*)\]',d)
        if not m: continue
        ps=[re.match(r'\s*(\w+)',p).group(1) for p in m.group(2).split(',') if re.match(r'\s*(\w+)',p)]
        for p in ps:
            k=set()
            if re.search(r'\{[^{}]*:[^{}]*extends\s+'+p+r'\b',d) or re.search(r'(?<!@ )(?<!@)\{\s*extends\s+'+p+r'\b',d) or re.search(r'\(\s*[^()]*\.\.\.\s*'+p+r'\b',d): k.add('rec')
            if re.search(r'\|\s*'+p+r'\b(?!\()',d): k.add('var')
            if re.search(r'@\s*'+p+r'\b',d) or re.search(r'@\s*\{[^}]*extends\s+'+p+r'\b',d): k.add('eff')
            if k: nrow+=1
            if len(k)>1:
                key=d.strip()[:200]
                if key in seen: continue
                seen.add(key); tot+=1; print(f,p,k,'::',key.replace('\n',' / '))
print('row params',nrow,'shared',tot)
