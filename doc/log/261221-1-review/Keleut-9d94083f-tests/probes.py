"""小さな実例を独立に実行し、標準出力と標準エラーを分けた JSON を出す。"""
from pathlib import Path
import json
import os
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
D = os.environ.get("DIKTOR", "diktor")
K = os.environ.get("KELEUT", "keleut")


def run(args, data=None):
    p = subprocess.run(args, cwd=HERE, input=data, capture_output=True, timeout=30)
    return dict(status=p.returncode, stdout=p.stdout.decode(), stderr=p.stderr.decode())


def report():
    out = {}
    with tempfile.TemporaryDirectory() as d:
        a, b = Path(d)/"d.kir", Path(d)/"r.kir"
        for src in sorted((HERE/"cases").glob("*.kel")):
            f = str(src.relative_to(HERE))
            rows = out[src.name] = {
                "diktor-check": run([D, "--type-check", f]),
                "rust-check": run([K, "check", f]),
                "diktor": run([D, f]),
                "diktor-ir": run([D, "--via-ir", f]),
                "rust": run([K, "run", "--backend", "interp", f])
            }
            if rows["diktor-check"]["status"] == rows["rust-check"]["status"] == 0:
                a.unlink(missing_ok=True)
                b.unlink(missing_ok=True)
                da = run([D, "--emit-ir", str(a), f])
                rb = run([K, "emit-kir", "-o", str(b), f])
                rows["identical-kir"] = (da["status"] == rb["status"] == 0 and
                                         a.read_bytes() == b.read_bytes())
                if src.stem == "sin18" and da["status"] == 0:
                    rows["from-same-ir-diktor"] = run([D, "--run-ir", str(a)])
                    rows["from-same-ir-rust"] = run([K, "run", "--backend", "interp", str(a)])
    for src in sorted((HERE/"cases").glob("*.repl")):
        data = src.read_bytes()
        out[src.name] = {"diktor": run([D, "--repl"], data), "rust": run([K, "repl"], data)}
    return out


if __name__ == "__main__":
    print(json.dumps(report(), ensure_ascii=False, indent=2))
