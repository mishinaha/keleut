"""48本の固定例を再現する。ログの更新は標準出力にだけ行う。"""
import json, os, subprocess, sys
from pathlib import Path
from tempfile import TemporaryDirectory
from collections import Counter
here = Path(__file__).resolve().parent
d = os.environ.get("DIKTOR","diktor")
k = os.environ.get("KELEUT","keleut")
routes = {"dk-check":[d,"--type-check"],"kr-check":[k,"check"],"dk":[d],"dk-ir":[d,"--via-ir"],"kr-ki":[k,"run","--backend","interp"],"kr-extra":[k,"run","--backend","interp","--gc-stress","--no-yield-prune"]}
def call(cmd):
    p = subprocess.run(cmd, cwd=here, capture_output=True, timeout=30)
    return {"code":p.returncode,"out":p.stdout.decode(),"err":p.stderr.decode()}
def main():
    results, totals = [], Counter()
    for src in sorted((here/"cases").glob("*.kel")):
        f=str(src.relative_to(here))
        runs={name:call(cmd+[f]) for name,cmd in routes.items()}
        for a,b in [("dk-check","kr-check"),("dk","dk-ir"),("kr-ki","kr-extra"),("dk","kr-ki")]:
            if runs[a]!=runs[b] and not (src.stem=="sin" and (a,b)==("dk","kr-ki")):
                raise RuntimeError((f,a,b,runs[a],runs[b]))
        totals["check",runs["dk-check"]["code"]]+=1
        totals["run",runs["dk"]["code"]]+=1
        if runs["dk-check"]["code"]==0:
            with TemporaryDirectory() as tmp:
                p,q=Path(tmp)/"d.kir",Path(tmp)/"k.kir"
                a=call([d,"--emit-ir",str(p),f])
                b=call([k,"emit-kir","-o",str(q),f])
                if a!=b or a["code"] or p.read_bytes()!=q.read_bytes(): raise RuntimeError((f,a,b))
                runs.update({"dk-write":a,"kr-write":b})
                totals["kir-equal",0]+=1
                for name, cmd in (("dk-read",[d,"--run-ir"]),("kr-read",[k,"run","--backend","interp"])):
                    runs[name]=call(cmd+[str(p)])
                    want = runs["dk" if name=="dk-read" else "kr-ki"].copy()
                    want["err"] = "".join(line for line in want["err"].splitlines(True) if not line.startswith("⚠ "))
                    if runs[name]!=want:
                        raise RuntimeError((f,name,runs[name]))
        results.append({"file":f,"runs":runs})
    print(json.dumps(results,ensure_ascii=False,indent=2))
    print(len(results),"files,",sum(len(item["runs"]) for item in results),"invocations",dict(totals),file=sys.stderr)
if __name__=="__main__": main()
