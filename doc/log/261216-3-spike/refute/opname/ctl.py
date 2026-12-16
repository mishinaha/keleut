# qual2 / hw を修飾した形
import re,os,subprocess
T=os.path.expanduser('~/repo/keleut/diktor/test/')
def docs(t): return {m.group(1):re.sub(r'(?m)^  > ?','',m.group(3)) for m in re.finditer(r"cat > (\S+) <<'(\w+)'\n((?:  >.*\n)*?)  > \2\n",open(T+t).read())}
d=docs('typecheck_m6.t');open('qual2.kel','w').write(d['qual2.kel'].replace('perform write','perform Sink.write'))
d=docs('ir_run.t');open('hw.kel','w').write(d['hw.kel']);open('hwq.kel','w').write(d['hw.kel'].replace('perform write','perform W.write'));print(d['hw.kel'])
