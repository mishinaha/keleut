"""部分文字列を返す場合と、位置を持つ場合を同じ KIR 実行系で測る。"""

import os
import re
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
K = HERE.parents[2] / "rustkeleut/target/release/keleut"
SOURCE = (HERE / "slices.kel").read_text(encoding="utf-8").split("let s = make(")[0]


def main():
    with tempfile.TemporaryDirectory(prefix="keleut-slices-") as name:
        work = Path(name)
        for k in range(12, 16):
            methods = ("suffix", "offset")
            samples = {method: [] for method in methods}
            gc = {}
            for method in methods:
                src = work / f"{method}.kel"
                text = SOURCE + f'let s = make({k}, ".")\necholn(show({method}(s, 0)))\n'
                src.write_text(text, encoding="utf-8")
                subprocess.run([K, "emit-kir", "-o", src.with_suffix(".kir"), src], check=True)
            for index in range(8):
                for method in methods if index % 2 == 0 else reversed(methods):
                    # 最初の 1 回だけ GC の統計を取り、時間の集計から外す。
                    env = os.environ.copy()
                    env.pop("KELEUT_GC_STATS", None)
                    if index == 0:
                        env["KELEUT_GC_STATS"] = "1"
                    command = [K, "run", "--backend", "interp", work / f"{method}.kir"]
                    start = time.perf_counter_ns()
                    result = subprocess.run(command, env=env, capture_output=True,
                                            timeout=30, check=True)
                    elapsed = (time.perf_counter_ns() - start) / 1_000_000
                    if result.stdout != f"{2 ** k}\n".encode():
                        raise ValueError(result)
                    if index == 0:
                        gc[method] = int(re.search(r"GC (\d+) 回", result.stderr.decode())[1])
                    else:
                        samples[method].append(elapsed)
            for method in methods:
                med = statistics.median(samples[method])
                raw = " ".join(f"{x:.3f}" for x in samples[method])
                print(f"{2 ** k:5} {method}  {med:7.3f} ms  GC {gc[method]:3}  [{raw}]")


if __name__ == "__main__":
    main()
