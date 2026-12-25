"""Keleut 0171a886 のレビュー用。リポジトリ内には書き込まない。"""
import argparse
import os
from pathlib import Path
import random
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parent
p = argparse.ArgumentParser(description=__doc__)
p.add_argument("--keleut", default="keleut", help="RustKeleut の実行ファイル")
p.add_argument("--diktor", default="diktor", help="Diktor の実行ファイル")
p.add_argument("--mode", choices=["all", "cleanup", "semantics", "aliases"], default="all")
p.add_argument("--strict-cleanup", action="store_true",
               help="確保失敗時の後始末が仕様と一致しなければ終了コード 1 とする")
p.add_argument("--repeat", type=int, default=7, choices=range(1, 32))
a = p.parse_args()


def execute(cmd, *, failure=None, stdin=None):
    env = os.environ.copy()
    for key in ("KELEUT_TEST_ALLOC_FAIL", "DIKTOR_VIA_IR"):
        env.pop(key, None)
    if failure is not None:
        env["KELEUT_TEST_ALLOC_FAIL"] = f"exec:resume:hard:{failure}"
    res = subprocess.run(cmd, input=stdin or b"", env=env, capture_output=True, timeout=30)
    return res.returncode, res.stdout, res.stderr


def describe(result):
    status, out, err = result
    return f"exit={status} stdout={out.decode('utf8','replace')!r} stderr={err.decode('utf8','replace')!r}"


def cleanup():
    bad = 0
    for src in sorted((ROOT / "cleanup").glob("*.kel")):
        print(src.name)
        normal = execute([a.keleut, "run", "--backend", "interp", src])
        print("  normal", describe(normal))
        expected = (3, b"closed\ncancel\n") if src.stem == "panic" else (0, b"closed\n50000\n")
        if normal[:2] != expected:
            raise SystemExit("通常時の対照が期待と異なる")
        for n in range(3):
            test = execute([a.keleut, "run", "--backend", "interp", src], failure=n)
            injected = "resume の確保を失敗させました".encode() in test[2]
            if injected:
                ok = test[:2] == (3, b"closed\ncancel\n")
                tag = "OK" if ok else "MISSING"
                bad += int(not ok)
            elif test == normal:
                tag = "NO INJECTION"
            else:
                raise SystemExit("注入の記録がないのに結果が変わった " + describe(test))
            print(f"  skip={n} {tag}", describe(test))
    print(f"後始末の不一致 {bad} 件")
    return bad


def semantics():
    mismatch = 0
    with tempfile.TemporaryDirectory() as work:
        d, r = Path(work) / "d.kir", Path(work) / "r.kir"
        for src in sorted((ROOT / "semantics").glob("*.kel")):
            dc = execute([a.diktor, "--type-check", src])
            rc = execute([a.keleut, "check", src])
            print(src.name, describe(rc))
            if dc != rc:
                print("  Diktor check", describe(dc))
                mismatch += 1
            if rc[0] or dc[0]:
                continue
            for cmd in ([a.diktor, "--emit-ir", d, src], [a.keleut, "emit-kir", "-o", r, src]):
                result = execute(cmd)
                if result[0]:
                    raise SystemExit(describe(result))
            equal = d.read_bytes() == r.read_bytes()
            runs = [execute(cmd) for cmd in ([a.diktor, src], [a.diktor, "--via-ir", src],
                                              [a.keleut, "run", "--backend", "interp", src])]
            print(f"  KIR={equal} runs={len(set(runs)) == 1}", describe(runs[0]))
            if not equal or len(set(runs)) != 1:
                mismatch += 1
                print("  via-ir", describe(runs[1]), "interp", describe(runs[2]))
    for cmd in ([a.diktor, "--repl"], [a.keleut, "repl"]):
        print("REPL", describe(execute(cmd, stdin=b"fn(x) => x\n:type fn(x) => x\n")))
    print(f"処理系間の不一致 {mismatch} 件")
    return mismatch


def aliases():
    jobs = []
    for src in sorted((ROOT / "aliases").glob("*.kel")):
        jobs += [(src, "rs", [a.keleut, "check", "--quiet", src]),
                 (src, "dk", [a.diktor, "--type-check", src])]
    rng = random.Random(804)
    times = {(src.stem, label): [] for src, label, _ in jobs}
    for _ in range(a.repeat):
        rng.shuffle(jobs)
        for src, label, cmd in jobs:
            start = time.perf_counter_ns()
            result = execute(cmd)
            if result[0]:
                raise SystemExit(describe(result))
            times[(src.stem, label)].append((time.perf_counter_ns() - start) / 1e6)
    for key, values in sorted(times.items()):
        print(*key, f"{statistics.median(values):.2f} ms")


if __name__ == "__main__":
    missing = cleanup() if a.mode in ("all", "cleanup") else 0
    different = semantics() if a.mode in ("all", "semantics") else 0
    if a.mode in ("all", "aliases"):
        aliases()
    raise SystemExit(int(bool(different or (missing and a.strict_cleanup))))
