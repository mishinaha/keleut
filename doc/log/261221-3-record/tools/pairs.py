#!/usr/bin/env python3
"""名指しの組の結果を並べる。使い方: pairs.py OUT/bundle.json"""
import sys, json
r = json.load(open(sys.argv[1]))
P = [("order", "rev/order1.kel", "rev/order2.kel"), ("rec_base", "rec_base_a.kel", "rec_base_b.kel"), ("lamdir", "lamdir_a.kel", "lamdir_b.kel"),
     ("patdir", "patdir_a.kel", "patdir_b.kel"), ("lamrec", "lamrec_a.kel", "lamrec_b.kel"), ("t2", "inv/t2_12.kel", "inv/t2_21.kel"),
     ("hkg", "c3/hkg_a.kel", "c3/hkg_b.kel"), ("heap_base", "heap_base_a.kel", "heap_base_b.kel"), ("row_base", "row_base_a.kel", "row_base_b.kel"),
     ("loclet", "loclet_a.kel", "loclet_b.kel"),
     ("c3", "c3/c3_a.kel", "c3/c3_b.kel"), ("c3r", "c3/c3r_a.kel", "c3/c3r_b.kel"), ("c3row", "c3/c3row_a.kel", "c3/c3row_b.kel"), ("refarg", "c3/refarg_a.kel", "c3/refarg_b.kel"),
     ("label", "rev/label1.kel", "rev/label2.kel"), ("class", "rev/class1.kel", "rev/class2.kel"), ("tag", "rev/tag1.kel", "rev/tag2.kel"),
     ("callback", "rev/callback1.kel", "rev/callback2.kel"), ("wrong_kind", "rev/wrong_kind.kel", None), ("used_kind", "rev/used_kind.kel", None), ("right_kind", "rev/right_kind.kel", None),
     ("mixed_row", "rev/mixed_row.kel", None), ("region_bad", "rev/region_bad.kel", None), ("region_ok", "rev/region_ok.kel", None)]
def s(k):
    v = r.get(k)
    if v is None: return "なし"
    t = (v[1].strip().replace("\n", "|") or v[2].strip().split("\n")[0])[:60]
    return f"{v[0]} {t}"
for n, a, b in P:
    if b is None: print(f"{n:11} {s(a)}"); continue
    va, vb = r.get(a), r.get(b)
    j = "そろう" if va and vb and va[:2] == vb[:2] else "分かれる"
    print(f"{n:11} {j}: {s(a)} / {s(b)}")
