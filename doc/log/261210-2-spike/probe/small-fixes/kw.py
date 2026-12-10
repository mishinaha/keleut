import re,sys
def strip(src):
    out=[];i=0;n=len(src);depth=0
    while i<n:
        c=src[i]
        if src.startswith('(*',i) and not src.startswith('(*)',i):
            depth+=1;out.append('  ');i+=2;continue
        if depth>0 and src.startswith('*)',i):
            depth-=1;out.append('  ');i+=2;continue
        if c=='"':
            # strings (also inside comments, OCaml lexes them)
            j=i+1
            while j<n and src[j]!='"':
                j+=2 if src[j]=='\\' else 1
            seg=src[i:j+1]
            out.append(''.join('\n' if ch=='\n' else ' ' for ch in seg));i=j+1;continue
        if depth==0 and c=='{' :
            m=re.match(r'\{([a-z_]*)\|',src[i:])
            if m:
                end=src.find('|'+m.group(1)+'}',i)
                seg=src[i:end+len(m.group(1))+2]
                out.append(''.join('\n' if ch=='\n' else ' ' for ch in seg));i+=len(seg);continue
        if depth>0:
            out.append('\n' if c=='\n' else ' ');i+=1;continue
        out.append(c);i+=1
    return ''.join(out)
for f in sys.argv[1:]:
    s=strip(open(f,encoding='utf-8').read())
    for ln,l in enumerate(s.split('\n'),1):
        for m in re.finditer(r"(?<![A-Za-z0-9_'])effect(?![A-Za-z0-9_'])",l):
            print(f"{f}:{ln}: {l.strip()[:160]}")
