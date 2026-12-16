# 期待(.exp)を作る。r と d は新しい規則から求めた文面、q と c はいまの diktor の出力(対照)。
import glob,re,subprocess,os
D='<repo>/diktor/_build/install/default/bin/diktor'
T=os.path.dirname(os.path.abspath(__file__))+'/t'
C={'r01':'write Console File','r02':'write Console W','r03':'write Console File','r04':'write Console File','r05':'ask A B','r06':'ask A B','r07':'ask B A',
'r08':'finally_mark Finally Mine','r09':'write Console File','r10':'op A B','r11':'op A B','r12':'op A B','r13':'throw F1 F2',
'd01':'op1 A1 A2','d02':'op E1 E2','d03':'op E1 E2 E3','d04':'finally_mark Finally Mine','d05':'op Zed Abc','d06':'op Abc Zed','d07':'op Zed Xx'}
for f in sorted(glob.glob(T+'/[rdqc][0-9]*.kel')):
    n=os.path.basename(f); k=n[:3]
    if k in C:
        op,*es=C[k].split()
        for i,l in enumerate(open(f).read().split('\n'),1):
            j=l.find('perform '+op+'(')
            if j>=0: break
        else: raise SystemExit('no perform '+n)
        e=f"! {n}:{i}:{j+1}: 型エラー: 操作 {op} は複数のエフェクト({', '.join(es)})に属します。{'、'.join(x+'.'+op for x in es)} のどれかに修飾してください\nexit: 1\n"
    else:
        p=subprocess.run(['bash','-c','ulimit -v 12000000; timeout 20 "$@" 2>&1; echo "exit: $?"','x',D]+(['--prelude','prel.prelude'] if k=='c11' else [])+[n],cwd=T,capture_output=True,text=True); e=p.stdout
    open(f[:-4]+'.exp','w').write(e)
e=subprocess.run(['bash','-c','ulimit -v 12000000; timeout 20 "$0" --repl < repl.txt 2>&1',D],cwd=T,capture_output=True,text=True).stdout.split('\n')
e[1]='! <stdin>:4:22: 型エラー: 操作 op は複数のエフェクト(A, B)に属します。A.op、B.op のどれかに修飾してください'
open(T+'/repl.exp','w').write('\n'.join(e))
