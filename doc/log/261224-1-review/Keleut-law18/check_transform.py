"""手元の Keleut の transform.py を元のまま、四つの小さな入力で調べる。"""
import argparse
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile

CASES = [
    ("single", "label", "一つの操作の引数型の順序"),
    ("paired", "label", "二操作を同時に動かしたときの見落とし"),
    ("fresh", "fresh", "既に zq0_ があるときの名前の捕獲"),
    ("base", "base", "同名の M.Int32 と組み込みの Int32"),
]


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("repo", type=Path, help="サブモジュールを含む Keleut のルート")
    ap.add_argument("--out", type=Path, help="比較用ソースを残す新規ディレクトリ")
    ap.add_argument("--impl", action="append", required=True, help="実行コマンド。複数可")
    opts = ap.parse_args()
    transformer = opts.repo / "rustkeleut/conformance/transform.py"
    prelude = opts.repo / "diktor/lib/prelude.kel"
    if not transformer.is_file() or not prelude.is_file():
        ap.error("transform.py または prelude.kel が見つからない")
    if opts.out:
        opts.out.mkdir(parents=True, exist_ok=False)
    impls = []
    for cmd in opts.impl:
        if not shlex.split(cmd):
            ap.error("実行コマンドが空")
        impls += ["--impl", cmd]
    for name, mode, reason in CASES:
        print(f"\n--- {name} ({mode}) {reason}", flush=True)
        with tempfile.TemporaryDirectory() as tmp:
            corpus = Path(tmp) / "corpus"
            corpus.mkdir()
            file = f"{name}.kel"
            (corpus / file).write_bytes((Path(__file__).parent / "probes" / file).read_bytes())
            (corpus / "index.tsv").write_text(f"{file}\tprobe:1\t\n", encoding="utf-8")
            work = (opts.out or Path(tmp)) / name
            p = subprocess.run(
                [sys.executable, str(transformer), "--prelude", str(prelude),
                 "--corpus", str(corpus), "--work", str(work), "--only", mode,
                 "--jobs", "1", "--seed", "1", *impls],
                capture_output=True, timeout=90)
            sys.stdout.buffer.write(p.stdout)
            sys.stdout.flush()
            if p.returncode not in (0, 1) or p.stderr:
                raise RuntimeError((name, p.returncode, p.stderr))
            print("変換器の終了コード", p.returncode, flush=True)
    print("これは観察用。相違が §18 違反か、変換の前提違反かは README.md を参照。")


if __name__ == "__main__":
    main()
