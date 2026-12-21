#!/usr/bin/env python3
"""2 つの corpus.py の結果を比べる。使い方: cmp.py BASE.json NEW.json [-v]"""
import sys, json
a, b = json.load(open(sys.argv[1])), json.load(open(sys.argv[2]))
v = "-v" in sys.argv
cats = {}
for k in sorted(a):
    if k not in b: cats.setdefault("missing", []).append(k); continue
    p, q = a[k], b[k]
    if p[0] == q[0]:
        if p[1] != q[1]: cats.setdefault(f"{p[0]}のまま標準出力が変わる", []).append(k)
        elif p[2] != q[2]: cats.setdefault(f"{p[0]}のまま診断だけ変わる", []).append(k)
    else: cats.setdefault(f"{p[0]}->{q[0]}", []).append(k)
for c in sorted(cats):
    print(f"{c}: {len(cats[c])}")
    if v:
        for k in cats[c]: print("   ", k)
if not cats: print("違いなし")
