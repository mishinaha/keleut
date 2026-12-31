"""循環参照を回収する GC の区間だけを計測する。参照カウントの時間を含まない。"""

import gc
import sys
import time

sys.dont_write_bytecode = True
import tsvstat

start = None
elapsed = 0
collections = 0


def observe(phase, info):
    global start, elapsed, collections
    now = time.perf_counter_ns()
    if phase == "start":
        start = now
    else:
        elapsed += now - start
        collections += 1
        start = None


gc.callbacks.append(observe)
tsvstat.main()
gc.callbacks.remove(observe)
if start is not None:
    raise RuntimeError("GC の終了を観測できませんでした")
print(f'{{"cycles":{collections},"gc_ns":{elapsed}}}', file=sys.stderr)
