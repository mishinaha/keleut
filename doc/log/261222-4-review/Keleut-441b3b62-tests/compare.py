"""記録した出力との差を表示する。変更後の正誤を自動で判定するものではない。"""
import difflib
import json
import sys
from pathlib import Path

def snapshot(path):
    data = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        r = json.loads(line)
        if 'mode' in r:
            data[r["test"],r["mode"]] = r
    return data

def main():
    old = snapshot(Path(__file__).with_name('observations.jsonl'))
    new = snapshot(Path(sys.argv[1]))
    different = 0
    for key in sorted(set(old) | set(new)):
        if old.get(key) == new.get(key):
            continue
        different += 1
        a, b = [json.dumps(d.get(key), ensure_ascii=False, sort_keys=True, indent=2)
                for d in (old, new)]
        print('\n'.join(difflib.unified_diff(a.splitlines(),b.splitlines(),
                            fromfile="441b3b62",tofile="local",lineterm="")))
    print(f"{different} changed observations")
    if different:
        raise SystemExit(1)
if __name__ == '__main__':
    main()
