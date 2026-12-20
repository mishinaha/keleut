"""仕様を維持して修正した後の受け入れ条件。現在の版では意図的に失敗する。"""
from probes import report

rows = report()
tests = 0
errors = []

def check(ok, name):
    global tests
    tests += 1
    if not ok:
        errors.append(name)
        print("FAIL",name)

for engine in ["diktor","diktor-ir","rust"]:
    def read(key):
        r = rows[key+".kel"][engine]
        return r["status"],r["stdout"]
    for family in ["label","class","tag","callback"]:
        a,b=read(family+"1"),read(family+"2")
        check(a[0]==0 and a==b,(engine,family,a,b))
    for family in ["wrong_kind","used_kind"]:
        for suffix in ["","_typed"]:
            name=family+suffix
            check(read(name)[0]==1,(engine,name))
    for suffix in ["","_typed"]:
        check(read("right_kind"+suffix)==(0,"task\n"),(engine,"right_kind"+suffix))
    for idx,expected in enumerate([1,1,0,0], start=1):
        name="public"+str(idx)
        check(read(name)[0]==expected,(engine,name))
    for name,expected in [("guard",(0,"PCR42\n")),("region_ok",(0,"7\n")),("dict",(0,"key : 1\n2 : true\n"))]:
        check(read(name)==expected,(engine,name))
    check(read("region_bad")[0]==1,(engine,"region_bad"))
for e in ["diktor","rust"]:
    for f,pos in [("one","1"),("reverse","2"),("split","2")]:
        display=rows[f+".repl"][e]["stdout"]
        check("<stdin>:"+pos+":" in display and "型エラー" in display,(e,f))
print(tests, "checks,",len(errors),"failed")
raise SystemExit(int(bool(errors)))
