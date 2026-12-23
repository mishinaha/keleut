"""Keleut §18.1–4 の小さな実行可能モデル。Python 3.10 以上、外部依存なし。

python3 laws.py --out trial -- /path/to/diktor
python3 laws.py --out trial-rust -- /path/to/keleut run --backend interp

入力は生成器で指定した有限部分に限る。チェックする各軸で他の表記を固定する。
受理と出力を別々に観測し、拒否どうしを「正しい」と決めつけない。
"""
import argparse
import itertools
import json
from pathlib import Path
import subprocess
import tempfile

# p の型、型の中にある値を全て受けるパターン、値が存在するか。
# この有限部分では再帰、開いた行、複数の構築可能な選択肢は使わない。
SHAPES = {
    "bare":    ("Never", "_", False),
    "box":     ("Void", "MkVoid(_)", False),
    "wild":    ("Void", "_", False),
    "variant": ("#V(Never)", "#V(_)", False),
    "record":  ("{v: Never}", "{v = _}", False),
    "tuple":   ("(Never,)", "(_,)", False),
    "bool":    ("Boolean", "_", True),
    "live":    ("Box", "MkBox(_)", True),
}
AXES = ("18.1/binder", "18.3/type", "18.3/pattern", "18.4/alias")
BITS = tuple(itertools.product((0, 1), repeat=4))
PRE = "newtype Void = MkVoid(Never)\nnewtype Box = MkBox(Int32)\n"


def record(p, b, reverse):
    return "{" + ", ".join((b, p) if reverse else (p, b)) + "}"


def operation(shape, mode, bits):
    """固定した抽象プログラムから、4軸を独立に変えてソースを印字する。"""
    rename, t_order, pat_order, alias = bits
    ty, inner, _ = SHAPES[shape]
    arg = ("x", "renamed")[rename]
    typ = record("p: " + ("Payload" if alias else ty), "b: Boolean", t_order)
    sel = "true" if mode == "partial" else "_"
    pat = record("p = " + inner, "b = " + sel, pat_order)
    guard = " if true" if mode == "guard" else ""
    return (PRE + f"type Payload = {ty}\n"
            f"effect E = {{ op: ({typ}) => Unit }}\n"
            f"let h({arg}: Int32): Int32 = {arg} handle {{\n"
            f"  case E.op({pat}){guard} => 0\n"
            "}\necholn(show(h(42)))\n")


def oracle(shape, mode):
    """§11.2 と §13.4 から、この断片だけの期待値を決める。"""
    inhabited = SHAPES[shape][2]
    # 操作ごとに無条件の節が必要。空型はガード無しの単一節なら網羅的。
    total = mode != "guard" and (not inhabited or mode == "total")
    return (0, b"42\n") if total else (1, b"")


def paired(bits):
    """二つの操作で型の順とパターンの順を独立に取る。"""
    def sig(i):
        return record("p: Void", "b: Boolean", i)

    def pat(i):
        return record("p = MkVoid(_)", "b = true", i)

    a, d, pa, pd = bits
    return ("newtype Void = MkVoid(Never)\n"
            f"effect E = {{ a: ({sig(a)}) => Unit, d: ({sig(d)}) => Unit }}\n"
            "let h(): Unit = () handle {\n"
            f"  case E.a({pat(pa)}) => ()\n"
            f"  case E.d({pat(pd)}) => ()\n"
            '}\necholn("ok")\n')


def reorder(family, grouped, reverse):
    """§18.2。順序で型の受理が変わり得る。確定済みの r も対照に含める。"""
    fixed = family == "fixed"
    numbers = family == "numbers"
    annotation = ": (Int32) => Int32 @ {}" if fixed else ""
    common = "let idf[A](x: A): A = x\nlet r" + annotation + " = idf(fn(y) => y)\n"
    if numbers:
        pair = ["a(): Int32 @ {} = { r(1); 0 }", "b(): Int64 @ {} = r(2)"]
    else:
        pair = ["a(): Int32 @ {} = r(1)", "b(): Int32 @ Console = r(2)"]
    if reverse:
        pair.reverse()
    first, second = ("let rec ", "and ") if grouped else ("let ", "let ")
    return (common + first + pair[0] + "\n" + second + pair[1] +
            '\necholn(show(a()))\necholn(show(b()))\n')


def run_suite(cmd, out, tmp):
    rejected = (1, b"")
    counts = dict(programs=0, comparisons=0, edge_diffs=0, oracle_diffs=0,
                  order_only=0, other=0)
    seen = {}
    witnesses = []
    input_path = tmp / "test.kel"

    def run(src):
        if src in seen:
            return seen[src]
        input_path.write_text(src, encoding="utf-8")
        try:
            p = subprocess.run(cmd + [str(input_path)], stdin=subprocess.DEVNULL,
                               capture_output=True, timeout=10)
            if p.returncode not in (0, 1, 3):
                raise RuntimeError(f"終了状態 {p.returncode}\n{src}\n{p.stderr!r}")
            result = p.returncode, p.stdout
            # 型エラーの文面は観測に入れない。想定外の拒否の調査用にだけ保存する。
            if p.returncode == 1 and p.stdout:
                raise RuntimeError(f"型エラーの前に標準出力あり\n{src}\n{p.stdout!r}")
        except subprocess.TimeoutExpired:
            raise RuntimeError(f"時間切れ、判定を保留\n{src}") from None
        seen[src] = result
        counts["programs"] += 1
        return result

    def save(kind, tag, src, other=None):
        if out is None:
            return
        stem = out / f"{kind}-{tag}"
        stem.with_suffix(".a.kel").write_text(src, encoding="utf-8")
        if other is not None:
            stem.with_suffix(".b.kel").write_text(other, encoding="utf-8")

    def cube(tag, source, expected, axes):
        programs = {b: source(b) for b in BITS}
        results = {b: run(s) for b, s in programs.items()}
        wrong = [b for b, r in results.items() if r != expected]
        counts["oracle_diffs"] += len(wrong)
        if wrong:
            save("expected", tag, programs[wrong[0]])
        diffs = {}
        for i, axis in enumerate(axes):
            n = 0
            for b in BITS:
                if b[i]:
                    continue
                c = b[:i] + (1,) + b[i + 1:]
                counts["comparisons"] += 1
                if results[b] != results[c]:
                    if not n:
                        save(f"axis{i}", tag, programs[b], programs[c])
                    n += 1
            if n:
                diffs[axis] = n
                counts["edge_diffs"] += n
        if wrong or diffs:
            print(tag, "期待と相違", len(wrong), "一軸の相違", diffs)
        if out:
            rows = {"".join(map(str, b)): [rc, data.hex()] for b, (rc, data) in results.items()}
            witnesses.append(dict(group=tag, axes=axes, expected=[expected[0], expected[1].hex()],
                                  observations=rows, differences=diffs))

    for shape, mode in itertools.product(SHAPES, ("partial", "total", "guard")):
        cube(shape + "-" + mode, lambda b: operation(shape, mode, b),
             oracle(shape, mode), AXES)
    cube("paired", paired, (0, b"ok\n"),
         ("18.3/type-a", "18.3/type-d", "18.3/pattern-a", "18.3/pattern-d"))

    for kind, grouped in itertools.product(("numbers", "rows", "fixed"), (False, True)):
        name = kind + ("-rec" if grouped else "-let")
        s, t = (reorder(kind, grouped, b) for b in (False, True))
        a, b = run(s), run(t)
        if a == rejected or b == rejected:
            status = "両方拒否" if a == b else "受理のみ変化（許容）"
            counts["order_only"] += int(a != b)
        else:
            counts["comparisons"] += 1
            status = "同じ" if a == b else "評価の相違"
            counts["edge_diffs"] += int(a != b)
        if kind == "fixed" and (a != (0, b"1\n2\n") or b != (0, b"1\n2\n")):
            status += " | 注釈付き対照の期待と相違"
            counts["other"] += 1
        print("18.2", name, a, b, status)
        save("order", name, s, t)
        if out:
            witnesses.append(dict(group=name, observations=[[r, v.hex()] for r, v in (a, b)],
                                  status=status))
    print("集計", counts)
    if out:
        (out / "summary.json").write_text(
            json.dumps(dict(counts=counts, groups=witnesses), indent=2, ensure_ascii=False)
            + "\n", encoding="utf-8")
    return int(any(counts[k] for k in ("edge_diffs", "oracle_diffs", "other")))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="新規に作る結果ディレクトリ")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    cmd = args.command
    if cmd and cmd[0] == "--":
        cmd = cmd[1:]
    if not cmd:
        parser.error("実行コマンドが必要")
    if args.out:
        args.out.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory() as tmp:
        return run_suite(cmd, args.out, Path(tmp))


if __name__ == "__main__":
    raise SystemExit(main())
