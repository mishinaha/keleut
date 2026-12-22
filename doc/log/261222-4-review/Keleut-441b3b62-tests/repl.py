"""V387 の追試。記録にある差し込み済みの元データはリポジトリに含まれていない。"""
from pathlib import Path
import os, sys, subprocess

def main():
    corpus=Path(sys.argv[1])/'rustkeleut/conformance/corpus'
    commands = [[os.environ.get('DIKTOR','diktor'),'--repl'],
                [os.environ.get('KELEUT','keleut'),'repl']]
    for stub in ('show_limit/0016','tail_calls/0011'):
        [file]=list(corpus.glob(stub+'*.kel'))
        base=file.read_bytes()
        for label,source in [('original',base),('added',b'let more = {a = 1 extends {b = 0}}\n'+base)]:
            print(stub,label)
            for exe, cmd in zip(('Diktor','Rust'),commands):
                output=subprocess.run(cmd, input=source, capture_output=True, timeout=30)
                print(exe,'exit',output.returncode,'bytes',len(output.stdout),len(output.stderr))
                for line in (output.stdout+output.stderr).decode('utf-8').splitlines():
                    if len(line) > 200:
                        print(line[:100]+' ... '+line[-60:])
                    else:
                        print(line)
if __name__ == '__main__':
    main()
