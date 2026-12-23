"""§5.1 と §12.5 の期待値を、処理系を参照せずに作る。Python 3.10+。"""
import itertools
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

base = Path(__file__).resolve().parent
prefix = (base / 'cases/eq-trace.kel').read_text().split('echoln(show(')[0]
orders = sorted(set(itertools.permutations('aabz')))
diag = 'cancel 節で例外が抑制されました: panic: cmp '
def record(order, bad):
    fields, marks = [], ''
    ax = 0
    for label in order:
        if label == 'a':
            ax += 1
            pos = ax
        else:
            pos = {'b':3,'z':4}[label]
        n = pos + 10 if pos == bad else pos
        mark = f'{label}{n}/'
        fields.append(f'{label}=mark("{mark}",{n})')
        marks += mark
    return '{'+','.join(fields)+'}', marks

def groups():
    # 各ソースの大きさを抑え、期待した最初の差を特定できるようにする。
    for left in orders:
        source, output, errors, merged = prefix, '', '', ''
        for right, bad in itertools.product(orders, range(5)):
            lhs, l = record(left, 0)
            rhs, r = record(right, bad)
            source += f'echoln(show({lhs} == {rhs}))\n'
            answer = ('false' if bad else 'true') + '\n'
            comparisons = ''.join(f'{diag}{k}/{k+10 if bad==k else k}\n' for k in range(1,(bad or 4)+1))
            output += l + r + answer
            errors += comparisons
            merged += l + r + comparisons + answer
        yield ''.join(left), source, output, errors, merged

def test():
    d = os.environ.get('DIKTOR','diktor')
    k = os.environ.get('KELEUT','keleut')
    cmds = [[d], [d,'--via-ir'], [k,'run','--backend','interp'], [k,'run','--backend','interp','--gc-stress','--no-yield-prune']]
    with TemporaryDirectory() as work:
        for cmd in cmds:
            counts = [0,0]
            for name, text, out, err, merged in groups():
                path=Path(work) / (name+'.kel')
                path.write_text(text)
                for together in [False, True]:
                    result=subprocess.run(cmd+[str(path)],stdout=subprocess.PIPE,stderr=subprocess.STDOUT if together else subprocess.PIPE,timeout=60)
                    expected = [(out.encode(),err.encode()),(merged.encode(),None)][together]
                    if result.returncode or (result.stdout,result.stderr)!=expected:
                        for channel, x, y in zip(('stdout','stderr'),(result.stdout,result.stderr),expected):
                            if x!=y:
                                j=next((i for i,(a,b) in enumerate(zip(x,y)) if a!=b),min(len(x),len(y)))
                                print(channel,j,x[j:j+190],y[j:j+190])
                        raise RuntimeError((name, together, result.returncode))
                counts[0]+=out.count('\n')
                counts[1]+=err.count('\n')
            print(Path(cmd[0]).name, *cmd[1:], 'records', counts[0], 'Eq calls', counts[1], 'separate + merged OK',flush=True)
if __name__ == '__main__':
    test()
