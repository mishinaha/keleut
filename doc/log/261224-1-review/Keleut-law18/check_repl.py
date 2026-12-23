"""§18.5 に従い、同じ REPL で失敗入力の挿入前後を比較する。"""
import itertools
import pathlib
import sys
import subprocess

if not __debug__:
    raise SystemExit("検査には assert を使うため、-O は使えない")
if len(sys.argv) < 2:
    raise SystemExit("python3 check_repl.py /path/to/diktor --repl  または  python3 check_repl.py /path/to/keleut repl")
lines = pathlib.Path(__file__).with_name("repl-try.input").read_bytes().splitlines(keepends=True)
prefix = b"".join(lines[:5])
reject = lines[5:13]
suffix = b"".join(lines[13:]) + 'echo("[3]\\n"); echo(__string_sub("あ", 0, 1)); echo("\\r")\n'.encode()
diag = ["字句エラー:", "構文エラー:", "型エラー:", "partial\n実行時エラー: ゼロ除算です",
        "anchor : Int32 = 4\n実行時エラー: panic: fail at display",
        "cleanup\n実行時エラー: ゼロ除算です", "実行時エラー: resume は高々1回",
        "7\n実行時エラー: ゼロ除算です"]
all_idx = tuple(range(len(reject)))
combos = [(i,) for i in all_idx] + list(itertools.permutations(all_idx, 2)) + [all_idx, all_idx*10]
def run(data):
    p = subprocess.run(sys.argv[1:], input=data, capture_output=True, timeout=8)
    assert p.returncode == 0 and not p.stderr, (p.returncode,p.stderr)
    return p.stdout
# この試験の後続入力はすべて1行で完結する。出力を行として切り分けない。
tail_lines = suffix.splitlines(keepends=True)
baseline = {}
base = run(prefix)
want = run(prefix+suffix)
assert want.startswith(base)
assert b't : String = "ok"\n_ : Int32 = 73\n_ : Box = Box(10)\n_ : Box = replacement\n' in want
assert want.endswith(b'[3]\n\xe3\r')
for n in range(1, len(tail_lines) + 1):
    tail = b"".join(tail_lines[:n])
    expected = run(prefix + tail)
    assert expected.startswith(base) and want.startswith(expected), n
    baseline[tail] = expected[len(base):]
for combo in combos:
    altered = prefix + b"".join(reject[i] for i in combo)
    out = run(altered)
    assert out.startswith(base), (combo, out)
    for i in set(combo):
        assert out.count(diag[i].encode()) == combo.count(i), (combo,i,out)
    for n, (tail, expected) in enumerate(baseline.items(), 1):
        got = run(altered + tail)
        assert got == out + expected, (combo, n, got, out + expected)
print(len(combos), "挿入列 ×", len(baseline), "後続入力の区切りで一致")
