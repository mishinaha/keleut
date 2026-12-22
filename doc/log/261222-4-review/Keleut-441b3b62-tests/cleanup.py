"""§13.6 と §16.5 の小さな独立検査。結果は事前にイベント列として計算する。"""
from itertools import product
import os
import subprocess
import tempfile
from pathlib import Path

def program(actions, end, layers):
    log = []
    cleanup = 'ABCDEF'[:layers][::-1]
    result = 9
    status = 0
    suspended = 0
    for i, mode in enumerate(actions):
        log.append('w'+str(i)+'p')
        if mode == 'drop':
            log.extend(('d', cleanup))
            result = 7
            break
        if mode == 'post':
            suspended += 1
        log.append('r')
    else:
        log.append('e')
        log.append(cleanup)
        if end == 'stop':
            log.append('s')
            result = 5
            suspended = 0
        elif end == 'error':
            status = 3
    if status == 0:
        log.append('P' * suspended + str(result+suspended) + '\n')
    expected = ''.join(log).encode()
    src = [
        'effect Pause = { pause: (Int32) => Unit }',
        'effect Fail = { stop: () => Never }',
        'let go(): Int32 = {',
        *[f'  with _ = finally_(fn() => echo("{c}"))' for c in cleanup[::-1]],
        *[f'  echo("w{i}"); perform Pause.pause({i}); echo("r")' for i in range(len(actions))],
        '  echo("e")',
        {'ok':'  9','stop':'  perform Fail.stop()', 'error':'  1 / 0'}[end],
        '}',
        'let result = go() handle {',
    ]
    for i, mode in enumerate(actions):
        p = str(i) if i != len(actions)-1 else '_'
        body = {'tail':'resume()', 'post':'{ let x = resume(); echo("P"); x + 1 }',
                'drop':'{ echo("d"); 7 }'}[mode]
        src.append(f'  case Pause.pause({p}) => {{ echo("p"); {body} }}')
    src += ['} handle { case Fail.stop() => { echo("s"); 5 } }', 'echoln(show(result))']
    return '\n'.join(src)+'\n', (status,expected)

def main():
    dk,kr = os.environ.get('DIKTOR','diktor'),os.environ.get('KELEUT','keleut')
    commands = [[dk],[dk,'--via-ir'],[kr,'run','--backend','interp']]
    count = failures = 0
    with tempfile.TemporaryDirectory() as td:
        f = Path(td)/'trace.kel'
        for n in (1,2,3):
            for actions,end,layers in product(product(('tail','post','drop'),repeat=n),('ok','stop','error'),(1,3)):
                code, want=program(actions,end,layers)
                f.write_text(code,encoding='utf-8')
                for cmd in commands:
                    p=subprocess.run(cmd+[str(f)],capture_output=True,timeout=10)
                    if (p.returncode,p.stdout)!=want or (p.stderr!=b'' if want[0]==0 else 'ゼロ除算'.encode() not in p.stderr):
                        failures+=1
                        if failures<=3:
                            print(code,cmd,want,p.returncode,p.stdout,p.stderr.decode(errors='replace'))
                count+=1
    print(f'{count} programs, {count*len(commands)} executions, {failures} differences')
    if failures: raise SystemExit(1)
if __name__=='__main__':
    main()
