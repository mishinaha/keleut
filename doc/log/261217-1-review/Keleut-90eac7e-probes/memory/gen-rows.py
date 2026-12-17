"""Emit the row-closing test family into a chosen empty directory."""
from pathlib import Path
import sys
out=Path(sys.argv[1] if len(sys.argv)>1 else '.')
out.mkdir(parents=True,exist_ok=True)
for n in [500,1000,2000,3000]:
    for k in ['one','split','control']:
        s='let g(): Unit @ {} = ()\n'
        x='{ let f = if true then g else g; () }\n'
        if k=='split':
            s+=x*n
        elif k=='one':
            s+='let main() = {\n'+x*n+'}\n'
        else:
            s+='let main() = {\n'+x.replace('if true then g else g','if true then g() else g()')*n+'}\n'
        with (out/f'q{k}{n}.kel').open('x') as f:
            f.write(s)
