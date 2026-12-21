#!/usr/bin/env python3
"""dune runtest の差分を、ハンクごとに分類して数える。使い方: rtclass.py runtest.diff [-v]"""
import sys, re, collections
txt = open(sys.argv[1], encoding="utf-8", errors="replace").read().split("\n")
v = "-v" in sys.argv
files, cur, hunks = collections.OrderedDict(), None, []
h = None
for l in txt:
    m = re.match(r'^File "(test/[^"]+)"', l)
    if m:
        cur = m.group(1); files.setdefault(cur, []); h = None; continue
    if l.startswith("@@"):
        h = {"file": cur, "minus": [], "plus": []}; files.setdefault(cur, []).append(h); continue
    if h is None: continue
    if l.startswith("-") and not l.startswith("---"): h["minus"].append(l[1:])
    elif l.startswith("+") and not l.startswith("+++"): h["plus"].append(l[1:])
def err(ls): return any("エラー" in x or re.match(r"\s*\[[1-9]\d*\]\s*$", x) for x in ls)
def typeerr(ls): return any("型エラー" in x for x in ls)
cnt = collections.Counter(); per = collections.defaultdict(collections.Counter)
for f, hs in files.items():
    for h in hs:
        mi, pl = h["minus"], h["plus"]
        d0 = sum("differ" in x for x in mi); d1 = sum("differ" in x for x in pl)
        s0 = sum(re.search(r"\bsame\b", x) is not None for x in mi); s1 = sum(re.search(r"\bsame\b", x) is not None for x in pl)
        if "sample" in (f or ""): c = "sample.kel に由来"
        elif d0 != d1 or s0 != s1: c = "differ と same の入れ替わり"
        elif typeerr(pl) and not err(mi): c = "受理から拒否"
        elif typeerr(mi) and not err(pl): c = "拒否から受理"
        elif err(mi) and err(pl): c = "拒否のまま診断が変わる"
        elif not err(mi) and not err(pl): c = "受理のまま表示が変わる"
        else: c = "その他"
        cnt[c] += 1; per[f][c] += 1
print(f"差分のあるファイル {len(files)}、ハンク {sum(cnt.values())}")
for c, n in cnt.most_common(): print(f"  {c}: {n}")
if v:
    for f in per: print(f, dict(per[f]))
