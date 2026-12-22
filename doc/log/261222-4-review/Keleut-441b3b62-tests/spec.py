"""LangSpec のコード例を単独で型検査する。引数は Keleut リポジトリのルート。"""
from pathlib import Path
from collections import Counter
import os
import subprocess
import sys
import tempfile

def main():
    root = Path(sys.argv[1])
    doc = (root / "doc" / "LangSpec.md").read_text(encoding="utf-8").splitlines()
    commands = [[os.environ.get("DIKTOR", "diktor"), "--type-check"],
                [os.environ.get("KELEUT", "keleut"), "check"]]
    counts = Counter()
    with tempfile.TemporaryDirectory() as tmp:
        for i, line in enumerate(doc):
            if line != "```keleut":
                continue
            end = doc.index("```", i+1)
            path = Path(tmp) / f"example-{i+2}.kel"
            path.write_text("\n".join(doc[i+1:end])+"\n", encoding="utf-8")
            results = [subprocess.run(cmd+[str(path)], capture_output=True, timeout=10)
                       for cmd in commands]
            pair = tuple(r.returncode for r in results)
            counts[pair] += 1
            print(i+2, pair, doc[i+1][:70])
    print(counts)
if __name__ == "__main__":
    main()
