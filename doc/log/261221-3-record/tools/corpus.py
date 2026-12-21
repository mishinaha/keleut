#!/usr/bin/env python3
"""コーパスを 1 つのバイナリで走らせ、終了コードと出力を記録する。
使い方: corpus.py BIN OUT.json [--corpus DIR] [--jobs N] [--prelude FILE]"""
import sys, os, json, subprocess, hashlib, argparse
from concurrent.futures import ThreadPoolExecutor
ap = argparse.ArgumentParser()
ap.add_argument("bin"); ap.add_argument("out")
ap.add_argument("--corpus", default=os.path.expanduser("~/keleut-runs/261221-spike/corpus"))
ap.add_argument("--jobs", type=int, default=8)
ap.add_argument("--extra", default="")
o = ap.parse_args()
items = []
for line in open(os.path.join(o.corpus, "index.tsv"), encoding="utf-8"):
    if line.startswith("#") or not line.strip(): continue
    path, _, flags = line.rstrip("\n").split("\t")
    flags = [] if flags == "?" else flags.split()
    if "--prelude" in flags: continue
    items.append((path, flags))
def run(it):
    path, flags = it
    d, f = os.path.split(os.path.join(o.corpus, path))
    try:
        r = subprocess.run([o.bin] + o.extra.split() + flags + [f], cwd=d, stdin=subprocess.DEVNULL, capture_output=True, timeout=30)
        return path, [r.returncode, r.stdout.decode("utf-8", "replace"), r.stderr.decode("utf-8", "replace")]
    except subprocess.TimeoutExpired:
        return path, [None, "", "TIMEOUT"]
with ThreadPoolExecutor(o.jobs) as ex:
    res = dict(ex.map(run, items))
json.dump(res, open(o.out, "w"), ensure_ascii=False, indent=0, sort_keys=True)
c = {}
for v in res.values(): c[v[0]] = c.get(v[0], 0) + 1
print(len(res), "programs; exit codes:", sorted(c.items(), key=lambda x: str(x[0])))
