"""レビューの例を照合する。修正案の REPL は --candidate で指定した場合だけ実行する。"""

import argparse
import re
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
D = ROOT / "diktor/_build/install/default/bin/diktor"
K = ROOT / "rustkeleut/target/release/keleut"


def run(cwd, *cmd, stdin=b""):
    result = subprocess.run(cmd, cwd=cwd, input=stdin, capture_output=True, timeout=30)
    return result.returncode, result.stdout, result.stderr


def same(label, actual, expected):
    if actual != expected:
        raise ValueError(f"{label}\n得た値 {str(actual)[:500]}\n期待値 {str(expected)[:500]}")


def check(work, cwd, path, *, rejected=False, status=0, stdout=None, flags=()):
    dt = run(cwd, D, "--type-check", *flags, path)
    same(path, run(cwd, K, "check", *flags, path), dt)
    same(path, dt[0], 1 if rejected else 0)
    dkir = work / "diktor.kir"
    kkir = work / "rust.kir"
    for output in (dkir, kkir):
        output.unlink(missing_ok=True)
    de = run(cwd, D, "--emit-ir", dkir, *flags, path)
    same(path, run(cwd, K, "emit-kir", "-o", kkir, *flags, path), de)
    same(path, de[0], dt[0])
    if rejected:
        return
    if not dkir.stat().st_size:
        raise ValueError(f"{path} の KIR が空です")
    same(path, dkir.read_bytes(), kkir.read_bytes())
    direct = run(cwd, D, *flags, path)
    same(path, direct[0], status)
    if stdout is not None:
        same(path, direct, (status, stdout.encode(), b""))
    for cmd in [
        (D, "--via-ir", *flags, path),
        (K, "run", "--backend", "interp", *flags, path),
        (K, "run", "--backend", "jit", "--tier", "jit-only", *flags, path),
        (K, "run", "--backend", "wasm", *flags, path),
    ]:
        same(f"{path} {cmd}", run(cwd, *cmd), direct)


def spec(work):
    spec_text = (ROOT / "doc/LangSpec.md").read_text(encoding="utf-8")
    blocks = re.findall(r"^```keleut\n(.*?)^```$", spec_text, re.M | re.S)
    same("仕様書の例の個数", len(blocks), 43)
    for i, block in enumerate(blocks, 1):
        name = f"s{i:02d}.kel"
        (work / name).write_text(block, encoding="utf-8")
        # 6 番は説明用の e1 を含む。14 番は型検査を通り、実行時に穴へ達する。
        check(work, work, name, rejected=i in {6, 9, 12, 13, 26}, status=3 if i == 14 else 0)
    print("LangSpec の例 43 件。型検査で止まるもの 5 件、実行するもの 38 件")


def depth32(work, kir, expected):
    for cmd in [(D, "--max-depth", "32", "--run-ir", kir)] + [
        (K, "run", "--max-depth", "32", "--backend", backend, "--tier", "jit-only", kir)
        for backend in ["interp", "jit", "wasm"]
    ]:
        same(cmd, run(work, *cmd), expected)


def examples(work):
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    (source,) = re.findall(r"^```keleut\n(.*?)^```$", readme, re.M | re.S)
    (work / "skip.kel").write_text(source, encoding="utf-8")
    check(work, work, "skip.kel", stdout="skipped -1\ntotal 7\n")
    check(work, HERE, "thunk.kel", stdout="ok\n")
    check(work, HERE, "order.kel",
          stdout="soft handler\nsoft cleanup\nhard cleanup\nhard handler\n0\n")
    check(work, HERE, "slices.kel", stdout="16384\n16384\n")
    check(work, HERE, "tail.kel", stdout="true\nfalse\n")
    kir = work / "rust.kir"
    depth32(work, kir, (0, b"true\nfalse\n", b""))
    meter = HERE / "meter"
    expected = ("sum 8 | sum 8, invalid 0\ninvalid at byte 2 | sum 8, invalid 2\n"
                "invalid at byte 1 | sum 3, invalid 3\nsum 0 | sum 0, invalid 0\n")
    check(work, meter, "main.kel", stdout=expected, flags=("--strict-exhaustive",))
    for args in [
        ("--backend", "interp", "--gc-stress", "--no-yield-prune"),
        ("--tier", "alternating=3", "--gc-stress"),
        ("--tier", "mixed=2"),
        (),
    ]:
        same(str(args), run(work, K, "run", *args, kir), (0, expected.encode(), b""))
    bundle = work / "standalone"
    same("build", run(meter, K, "build", "--target", "wasm", "-o", bundle, "main.kel"),
         (0, b"", b""))
    same("standalone", run(work, bundle / "run"), (0, expected.encode(), b""))
    print("README、辞書、後始末、末尾呼び出し、集計例と WasmGC の配布物")


def stream(work):
    meter = HERE / "meter"
    expected = """sum 0 [reads=1] | sum 0 [reads=1]
sum 8 [reads=3] | sum 8 [reads=3]
invalid at byte 2 [reads=2] | sum 8 [reads=4]
invalid at byte 2 [reads=1] | sum 8 [reads=2]
error io [reads=2] | error io [reads=2]
error bad size [reads=1] | error bad size [reads=1]
start
sum 7 [reads=2]
sum 4096 [reads=2] | sum 4096 [reads=2]
error bad size [reads=1] | error bad size [reads=1]
sum 4 [reads=2] | sum 4 [reads=2]
invalid at byte 1 [reads=1] | sum 3 [reads=3]
invalid at byte 1 [reads=1] | sum 3 [reads=3]
sum 10000 [reads=10001] | sum 10000 [reads=10001]
"""
    check(work, meter, "stream.kel", stdout=expected, flags=("--strict-exhaustive",))
    ok = (0, expected.encode(), b"")
    depth32(work, work / "rust.kir", ok)
    same("入力の途中の GC", run(work, K, "run", "--backend", "interp",
                            "--gc-stress", "--max-depth", "32", "rust.kir"), ok)
    bundle = work / "stream"
    same("build", run(meter, K, "build", "--target", "wasm", "-o", bundle, "stream.kel"),
         (0, b"", b""))
    same("standalone", run(work, bundle / "run"), ok)

    # feed_in の本体を保ち、ローカルな run で Heap を隠そうとする 2 例。
    (work / "reading.kel").write_bytes((meter / "reading.kel").read_bytes())
    source = (meter / "stream.kel").read_text(encoding="utf-8")
    partitions(work, source.split("\ntest(Nil)")[0])
    prefix, definition = source.split("let feed_in[")
    body = definition[definition.index("  let rest = "):].split("\n}")[0]
    for sig, reason in [
        ("let feed[A, E](xs: List[Piece], body: () => A @ {Input extends E})"
         ": {value: A, reads: Int32} @ E", "ラベル Heap を追加できません"),
        ("let feed(xs, body)", "スコープの外に漏れています"),
    ]:
        rejected = prefix + sig + " = run h {\n" + body + "\n}\n"
        (work / "poly.kel").write_text(rejected, encoding="utf-8")
        check(work, work, "poly.kel", rejected=True)
        if reason not in run(work, K, "check", "poly.kel")[1].decode():
            raise ValueError(sig)
    print("分割した入力、エラーと EOF、入力の代用に使うハンドラの型")


def partitions(work, definitions):
    # 各バイトの間を区切るかどうかで、空の断片を作らないすべての分割を選ぶ。
    calls = [definitions]
    lines = []
    for text in ("15?x2", "1あ2", "15024"):
        data = text.encode()
        bad = next((i for i, b in enumerate(data) if not 48 <= b <= 57), None)
        total = sum(b - 48 for b in data if 48 <= b <= 57)
        for mask in range(1 << (len(data) - 1)):
            cuts = [0] + [i for i in range(1, len(data)) if mask & (1 << (i - 1))] + [len(data)]
            pieces = "Nil"
            for i, j in reversed(list(zip(cuts, cuts[1:]))):
                pieces = f'Cons(Data(__string_sub("{text}", {i}, {j - i})), {pieces})'
            calls.append(f"test({pieces})")
            soft = f"sum {total} [reads={len(cuts)}]"
            hard = soft
            if bad is not None:
                reads = sum(c <= bad for c in cuts)
                hard = f"invalid at byte {bad} [reads={reads}]"
            lines.append(f"{hard} | {soft}")
    same("分割の数", len(lines), 48)
    (work / "parts.kel").write_text("\n".join(calls) + "\n", encoding="utf-8")
    check(work, work, "parts.kel", flags=("--strict-exhaustive",), stdout="\n".join(lines) + "\n")


def resume(work):
    source = (ROOT / "rustkeleut/bench/programs/gen.kel").read_text(encoding="utf-8")
    before = "let u = resume(()); u"
    same("resume の個数", source.count(before), 1)
    error = "実行時エラー: 論理的な深さが限度 32 を超えました\n".encode()
    for tail in [False, True]:
        src = source.replace(before, "resume(())") if tail else source
        (work / "gen.kel").write_text(src, encoding="utf-8")
        kir = work / ("gen_t.kir" if tail else "gen.kir")
        same("gen.kir", run(work, D, "--emit-ir", kir, "gen.kel"), (0, b"", b""))
        depth32(work, kir, (0, b"498503\n", b"") if tail else (3, b"", error))
    print("gen の非末尾と末尾の resume を深さの上限 32 で実行")


def rows(work):
    silent = "let silent(): Unit @ {} = f()"
    logged = 'let logged(): Unit @ Console = { echoln("called"); f() }'
    for label, binding in [
        ("simple", "let f = fn() => ()"),
        ("weak", "let f = relay(fn() => ())"),
        ("fixed", "let f: () => Unit @ {} = relay(fn() => ())"),
    ]:
        for first, second in [(silent, logged), (logged, silent)]:
            lines = ["let relay[A](x: A): A = x", binding, first, second, "silent()", "logged()"]
            (work / "row.kel").write_text("\n".join(lines) + "\n", encoding="utf-8")
            check(work, work, "row.kel", rejected=(label == "weak" and first == logged),
                  stdout="called\n")
    for annotation in ("", " @ {}"):
        g = f"g[T](x: T): T{annotation} = x"
        f = "f(w, v) = { g(w); g(v) }"
        for first, second in [(g, f), (f, g)]:
            lines = [f"let rec {first}", f"and {second}", "echoln(show(f(1i64, 2147483647) + 1))"]
            (work / "rec.kel").write_text("\n".join(lines) + "\n", encoding="utf-8")
            expected = "2147483648\n" if first == f and not annotation else "-2147483648\n"
            check(work, work, "rec.kel", stdout=expected)
    src = ("let relay[A](x: A): A = x\nlet f = relay(fn() => ())\n:type f\n"
           + logged + "\n:type f\n").encode()
    types = run(work, D, "--repl", stdin=src)
    same("行の確定", run(work, K, "repl", stdin=src), types)
    same("使用前後の型", types[1].splitlines()[2::2],
         [b"() => {}", b"() => {} @ {Console extends R1}"])
    print("行の注釈と宣言順の 6 通り、再帰群と数値の 4 通り")


def design(work):
    # bind の本体をそのままにして、sample.kel にある型注釈に戻す。
    check(work, HERE, "parser.kel", stdout="() | abc\nno match\nno match\nno match\n")
    check(work, HERE, "parser-effect.kel",
          stdout="ready\nfirst\n() | abc\nfirst\nno match\nfirst\nno match\nno match\n")
    sample = (ROOT / "doc/sample.kel").read_text(encoding="utf-8")
    pure = (HERE / "parser.kel").read_text(encoding="utf-8")
    old = next(line for line in sample.splitlines() if "pub let bind[" in line)
    new = next(line for line in pure.splitlines() if "pub let bind[" in line)
    (work / "old.kel").write_text(pure.replace(new, old.removesuffix(" ???")), encoding="utf-8")
    check(work, work, "old.kel", rejected=True)

    # sample.kel の末尾に 1 例ずつ追加して型を調べる。並行処理の実行は含まない。
    stubs = ROOT / "diktor/test/sample/stubs.kel"
    before = "body: () => A @ {Deadline extends E}"
    after = "body: () => A @ {Deadline, Async extends E}"
    same("with_timeout の引数", sample.count(before), 1)
    for variant in (sample, sample.replace(before, after)):
        for inner, ty, ok in [
            ("7", "Int32", True),
            ("{ perform yield_(); 9 }", "Int32", False),
            ("{ perform sleep(10i64); 7 }", "Int32", False),
            ("{ perform deadline(); perform sleep(10i64); 1 }", "Int32", False),
            ("with_timeout(1i64, fn() => 2)", "Option[Int32]", False),
        ]:
            caller = f"let timed(): Option[{ty}] @ Async = with_timeout(2i64, fn() => {inner})"
            name = "deadline.kel"
            (work / name).write_text(variant + "\n" + caller + "\n", encoding="utf-8")
            dt = run(work, D, "--type-check", stubs, name)
            same(caller, run(work, K, "check", stubs, name), dt)
            same(caller, dt[0], 0 if ok or variant != sample else 1)
            if dt[0] == 1:
                if "ラベル Async がありません" not in dt[1].decode():
                    raise ValueError(f"予期しない診断 {dt[1][-300:]}")
        infer = ("let slow(): Int32 @ Async = { perform sleep(10i64); 7 }\n"
                 "let timed() = with_timeout(2i64, fn() => slow())\n")
        (work / name).write_text(variant + "\n" + infer, encoding="utf-8")
        dt = run(work, D, "--type-check", stubs, name)
        same("行の推論", run(work, K, "check", stubs, name), dt)
        row = "{Async, Async extends R1}" if variant == sample else "{Async extends R1}"
        same("Async の数", dt[1].splitlines()[-1], f"timed : () => Option[Int32] @ {row}".encode())
    print("パーサーの 2 案と原案、with_timeout の型 2 案と呼び出し方 5 通り")


def nursery(work):
    sample = (ROOT / "doc/sample.kel").read_text(encoding="utf-8")
    stubs = ROOT / "diktor/test/sample/stubs.kel"
    task = ("let task(): Unit @ {ReqId, Async} = { perform req_id(); perform yield_() }\n"
            "let start_task(): Unit @ {Async, ReqId} = ")
    ref = "let start_task(): Unit @ Async = run h { let n = Ref.new(7); "
    child = "let start_task(): Unit @ Async = scope(fn() => perform spawn(fn() => "
    for caller, label in [
        (task + "scope(fn() => perform spawn(task))", "ReqId"),
        (task + "{ let id = perform req_id(); scope(fn() => perform spawn("
         "fn() => task() handle { case req_id() => resume(id) })) }", None),
        (ref + "scope(fn() => perform spawn(fn() => { Ref.get(n); perform yield_() })) }", "Heap"),
        (ref + "let v = Ref.get(n); scope(fn() => perform spawn("
         "fn() => if v > 0 then perform yield_() else ())) }", None),
        (child + "perform spawn(fn() => perform yield_())))", "Nursery"),
        (child + "scope(fn() => perform spawn(fn() => perform yield_()))))", None),
    ]:
        name = "spawn.kel"
        (work / name).write_text(sample + "\n" + caller + "\n", encoding="utf-8")
        dt = run(work, D, "--type-check", stubs, name)
        same(caller, run(work, K, "check", stubs, name), dt)
        same(caller, dt[0], 1 if label else 0)
        if label and f"ラベル {label} がありません" not in dt[1].decode():
            raise ValueError(caller)
    print("子タスクに渡す関数の型 6 通り")


def imports(work):
    (work / "core.kel").write_text(
        'echoln("init core")\npub let advance(x: Int32): Int32 = x + 1\n', encoding="utf-8")
    for side in ("left", "right"):
        (work / f"{side}.kel").write_text(
            'from "./core" import { advance }\n'
            f'echoln("init {side}")\npub let {side}(x: Int32): Int32 = advance(x)\n',
            encoding="utf-8")
    for first, second in (("left", "right"), ("right", "left")):
        (work / "diamond.kel").write_text(
            f'from "./{first}" import {{ {first} }}\nfrom "./{second}" import {{ {second} }}\n'
            'let result: Int32 = right(left(0))\necholn(show(result))\n', encoding="utf-8")
        check(work, work, "diamond.kel", stdout=f"init core\ninit {first}\ninit {second}\n2\n")
    print("重複した依存先と初期化順の 2 通り")


def exhaustiveness(work):
    (work / "none.kel").write_text(
        'let f(x: Option[Never]): Int32 = x match { case None => 5 }\necholn(show(f(None)))\n',
        encoding="utf-8")
    check(work, work, "none.kel")
    result = run(work, K, "check", "none.kel")
    if b"Some(_)" not in result[1]:
        raise ValueError(result)
    (work / "op.kel").write_text(
        'effect Get = { get: (Option[Never]) => Int32 }\n'
        'let r = perform get(None) handle { case get(None) => resume(5) }\n', encoding="utf-8")
    check(work, work, "op.kel", rejected=True)
    print("Option[Never] の網羅性の警告と操作節の拒否")


def library(work):
    expected = "[3, 2]\n2\n3\nSome(35)\n40\n2\n42\nNone\n9\n"
    check(work, HERE / "library", "main.kel", stdout=expected, flags=("--strict-exhaustive",))
    check(work, HERE / "library", "ordered.kel", stdout="false\ntrue\n81\n729\n",
          flags=("--strict-exhaustive",))
    (work / "seed.kel").write_text(
        'let value(): Int32 @ Console = { echoln("seed"); 1 }\n'
        'let xs = run h { MutableArray.freeze(MutableArray.new(0, value())) }\n'
        'echoln(show(Array.length(xs)))\n', encoding="utf-8")
    check(work, work, "seed.kel", stdout="seed\n0\n")
    (work / "empty.kel").write_text(
        'let empty[A](): Array[A] @ {} = run h {\n'
        '  let a = MutableArray.new(0, ???)\n'
        '  MutableArray.freeze(a)\n'
        '}\nlet xs: Array[Never] = empty()\necholn(show(Array.length(xs)))\n', encoding="utf-8")
    check(work, work, "empty.kel", status=3)
    print("明示的な import、浮動小数の比較、長さ 0 の配列の初期値")


def print_only(work):
    # V253 が残る版の観測結果。両者を同じ挙動に直したら見直す。
    (work / "print.kel").write_text("effect Print = { print: (String) => {} }\n", encoding="utf-8")
    src = b'perform Print.print("hello\\n")\n1\n'
    for cmd, line in [((D, "--repl"), "hello"), ((K, "repl"), "未処理のエフェクト操作: Print.print")]:
        result = run(work, *cmd, "--prelude", "print.kel", stdin=src)
        same("V253", result, (0, (line + "\n_ : Int32 = 1\n").encode(), b""))
    print("Print だけを宣言するプレリュードでの既知の違い V253")


def repl(work, candidate):
    # 未修正版にこの入力を渡さないため、明示的に指定された実行ファイルだけを使う。
    src = (HERE / "thunk.kel").read_bytes()
    error = "実行時エラー: 型の決まっていない制約の辞書を使いました\n".encode()
    expected = run(work, D, "--repl", stdin=src)
    same("Diktor の最初の診断", expected[1].splitlines(keepends=True)[0], error)
    same("次の入力", expected[1].splitlines()[-1], b"_ : Int32 = 1")
    same("終了状態", (expected[0], expected[2]), (0, b""))
    group = b"\n".join(src.splitlines()[:4]) + (
        '\nlet concrete: Lazy[Int32] = Lazy(make)\nlet x = 13\n'
        'let before = "printed"; let x = Lazy(make); let after = "never"\nbefore\nafter\nx\n1\n'
    ).encode()
    grouped = run(work, D, "--repl", stdin=group)
    same("印字と取り消し", grouped[1].splitlines()[2:4],
         [b'before : String = "printed"', error.rstrip()])
    same("以前の束縛", grouped[1].splitlines()[-2:], [b"_ : Int32 = 13", b"_ : Int32 = 1"])
    for flags in [(), ("--gc-stress",), ("--no-yield-prune",)]:
        same(flags, run(work, candidate.resolve(), "repl", *flags, stdin=src), expected)
        same(flags, run(work, candidate.resolve(), "repl", *flags, stdin=group), grouped)
    print("修正案の REPL の出力と終了状態")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, help="修正案をビルドした keleut のパス")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="keleut-review-") as tmp:
        work = Path(tmp)
        spec(work)
        examples(work)
        stream(work)
        resume(work)
        rows(work)
        design(work)
        nursery(work)
        imports(work)
        library(work)
        exhaustiveness(work)
        print_only(work)
        if args.candidate:
            repl(work, args.candidate)


if __name__ == "__main__":
    main()
