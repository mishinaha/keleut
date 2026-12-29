#!/usr/bin/env python3
"""tsvstat の配布物を作り、展開してから別のディレクトリで実行する。

使い方と測定結果は examples/tsvstat-dist.md にある。
--isolate では配布物と実行に必要なファイルだけを見せる。時間は隔離の外で測る。
"""

import argparse
import gzip
import json
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import tarfile
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
RUST = ROOT / "rustkeleut"
ENTRY = Path("examples/tsvstat.kel")
INDEX = RUST / "conformance/corpus/index.tsv"
# tsvstat の KIR の unit 表にあるライブラリ。配布用のソースだけで KIR を書いて不足を検出する。
LIBRARIES = "array cli io list string string_builder utf8".split()
LAUNCHER = b'''#!/bin/sh
dir=$(dirname "$0") || exit 1
exec "$dir/keleut" run "$dir/tsvstat.kir" -- "$@"
'''
ENV = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8"}


def embed(kir, dest):
    """KIR を埋め込んだ x86_64 Linux 用の実行ファイルを作る。"""
    target = "x86_64-unknown-linux-gnu"
    flags = "-Ctarget-feature=+crt-static"
    build_dir = RUST / "target/tsvstat-embed"
    # Cargo が依存先も含めて同じディレクトリに .rlib を置くよう、rtcore も指定する。
    crates = ["kir", "keleut-lir", "keleut-rtcore", "keleut-rt", "keleut-interp"]
    subprocess.run(
        ["cargo", "build", "--locked", "--release", "--target", target, "--target-dir", build_dir,
         *(f"--package={name}" for name in crates)],
        cwd=RUST, env={**os.environ, "RUSTFLAGS": flags}, check=True,
    )
    lib = build_dir / target / "release"
    names = [name.replace("-", "_") for name in crates]
    dest.parent.mkdir()
    subprocess.run(
        ["rustc", "--edition=2024", "--target", target, "-O", flags, "-Cstrip=symbols",
         "-L", f"dependency={lib}", *(f"--extern={name}={lib}/lib{name}.rlib" for name in names),
         "bench/tsvstat_embed.rs", "-o", dest],
        cwd=RUST, env={**os.environ, "TSVSTAT_KIR": str(kir)}, check=True,
    )


def build(directory, opts):
    keleut = opts.keleut
    src = directory / "tsvstat-source"
    kir = directory / "tsvstat-kir" / "tsvstat.kir"
    wasm = directory / "tsvstat-wasm"
    for rel in [ENTRY, *(Path("lib/std") / f"{name}.kel" for name in LIBRARIES)]:
        (src / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / rel, src / rel)
    kir.parent.mkdir()
    # KIR にはビルドした機械の絶対パスを残さない。
    subprocess.run(
        [keleut, "emit-kir", "-o", kir, "--import-path", "lib", ENTRY], cwd=src, env=ENV, check=True
    )
    if opts.diktor:
        with tempfile.NamedTemporaryFile(suffix=".kir") as other:
            subprocess.run(
                [opts.diktor, "--emit-ir", other.name, "--import-path", "lib", ENTRY],
                cwd=src, env=ENV, check=True,
            )
            if other.read() != kir.read_bytes():
                raise RuntimeError("Diktor と RustKeleut が出力した KIR が異なります")
    subprocess.run([keleut, "build", "--target", "wasm", "-o", wasm, kir], cwd=src, env=ENV, check=True)
    if opts.static:
        embed(kir, directory / "tsvstat-static" / "tsvstat")
    if opts.interp:
        bundle = directory / "tsvstat-interp"
        bundle.mkdir()
        shutil.copyfile(kir, bundle / kir.name)
        shutil.copy(opts.interp, bundle / "keleut")
        (bundle / "run").write_bytes(LAUNCHER)
        (bundle / "run").chmod(0o755)


def pack(package, out):
    """展開後のファイルと tar.gz のバイト数を返す。時刻と所有者は測定に含めない。"""
    archive = out / (package.name + ".tar.gz")
    sizes = {}
    with archive.open("wb") as raw, gzip.GzipFile("", "wb", compresslevel=9, fileobj=raw, mtime=0) as gz:
        with tarfile.open(fileobj=gz, mode="w") as tar:
            for path in sorted(package.rglob("*")):
                if path.is_file():
                    rel = path.relative_to(package)
                    info = tarfile.TarInfo(path.relative_to(package.parent).as_posix())
                    info.size = sizes[str(rel)] = path.stat().st_size
                    info.mode = 0o755 if path.stat().st_mode & 0o111 else 0o644
                    with path.open("rb") as f:
                        tar.addfile(info, f)
    return {"files": sizes, "bytes": sum(sizes.values()), "tar_gz": archive.stat().st_size}


def routes(base, opts):
    """配布物、起動コマンド、使う実行ファイルを列挙する。最後の -- は引数があるときだけ付ける。"""
    src = base / "tsvstat-source"
    kir = base / "tsvstat-kir"
    wasm = base / "tsvstat-wasm"
    bundle = base / "tsvstat-interp"
    k = opts.keleut
    node = Path(shutil.which("node")).absolute()
    shell = [Path("/bin/sh"), Path(shutil.which("dirname")).absolute()]
    program = ["--import-path", src / "lib", src / ENTRY, "--"]
    yield "source", src, [k, "run", *program], [k]
    yield "kir", kir, [k, "run", kir / "tsvstat.kir", "--"], [k]
    yield "wasm", wasm, [wasm / "run"], [*shell, node]
    yield "node", wasm, [node, wasm / "main.mjs"], [node]
    if opts.interp:
        yield "interp", bundle, [bundle / "run"], [*shell, bundle / "keleut"]
    if opts.static:
        standalone = base / "tsvstat-static"
        yield "static", standalone, [standalone / "tsvstat"], []
    if opts.diktor:
        d = opts.diktor
        yield "dk-source", src, [d, *program], [d]
        yield "dk-kir", kir, [d, "--run-ir", kir / "tsvstat.kir", "--"], [d]


def sandbox(package, programs):
    """Linux の bubblewrap で、配布先に置く実行ファイルと共有ライブラリだけを追加する。"""
    cmd = [
        "bwrap", "--unshare-all", "--die-with-parent", "--new-session", "--cap-drop", "ALL",
        "--clearenv", "--dir", "/empty", "--chdir", "/empty", "--ro-bind", package, package,
    ]
    if programs:
        cmd.extend(["--proc", "/proc", "--dev", "/dev", "--setenv", "PATH",
                    os.pathsep.join(str(p.parent) for p in programs)])
    paths = set()
    for binary in programs:
        if not binary.is_relative_to(package):
            paths.add(binary)
        # ローダーの行には絶対パスが二つ現れる環境もある。
        output = subprocess.check_output(["ldd", binary], env=ENV, text=True)
        paths.update(Path(s) for s in output.split() if s.startswith("/"))
    # 同じ実体への別名も指定する。容量を求めるときだけ重複を除く。
    sizes = {}
    for path in sorted(paths):
        cmd.extend(["--ro-bind", path, path])
        stat = path.stat()
        sizes[stat.st_dev, stat.st_ino] = stat.st_size
    return [*cmd, "--"], sum(sizes.values())


HEADER = "Column\tEmpty\tNon-empty\tMin chars\tMax chars\tIntegers\tSum\n"


def index_case():
    """索引は 3 列とも整数を含まない。行数、空欄、文字数は索引から独立に計算する。"""
    data = INDEX.read_bytes()
    header, *lines = data.decode().splitlines()
    result = f"Rows\t{len(lines)}\nColumns\t3\nMalformed rows\t0\n\n{HEADER}"
    columns = zip(*(line.split("\t") for line in lines), strict=True)
    for name, col in zip(header.removeprefix("# ").split("\t"), columns, strict=True):
        lengths = [len(s) for s in col if s]
        n = len(lengths)
        if not n or any(re.fullmatch(r"[+-]?[0-9]+", s) for s in col):
            raise ValueError("索引の列の内容が変わりました。試験の期待値を確認してください")
        result += f"{name}\t{len(lines) - n}\t{n}\t{min(lengths)}\t{max(lengths)}\t0/{n}\t-\n"
    return [], data, 0, result, ""


def cases():
    usage = "usage: tsvstat [-h | --help] < input.tsv\n"
    help_text = usage + "標準入力の UTF-8 の TSV を読み、先頭行を列名として列ごとに集計します。\n"
    sample = "\ufeff# name\tqty\tnote\r\n雪\t+03\t\r\n短い\t1000\r\n海\t-1\t青\r\n長い\t500\t!\textra\r\n青い空💡\t?\t"
    report = (
        "Rows\t5\nColumns\t3\nMalformed rows\t2\nFirst malformed line\t3\nFields on that line\t2\n\n"
        + HEADER
        + "name\t0\t3\t1\t4\t0/3\t-\nqty\t0\t3\t1\t3\t2/3\t2\nnote\t2\t1\t1\t1\t0/1\t-\n"
    )
    # 行の途中に入力バッファの境界が来ても、改行のない最後の絵文字を 1 文字に数える。
    long_line = b"x\n" + b"a" * 65533 + "💡".encode()
    long_report = "Rows\t1\nColumns\t1\nMalformed rows\t0\n\n" + HEADER + "x\t0\t1\t65534\t65534\t0/1\t-\n"
    # 引数、標準入力、終了コード、標準出力、標準エラー。None は読み取れない入力。
    return {
        "empty": ([], b"", 0, "Rows\t0\nColumns\t0\nMalformed rows\t0\n\n" + HEADER, ""),
        "sample": ([], sample.encode(), 0, report, ""),
        "long": ([], long_line, 0, long_report, ""),
        "help": (["--help"], b"\xff", 0, help_text, ""),
        "usage": (["--backend", "wasm"], b"\xff", 64, "", usage),
        "delimiter": (["--", "--help"], b"\xff", 64, "", usage),
        "utf8": ([], "a\n雪".encode() + b"\xff", 65, "", "tsvstat: 2 行目のバイト位置 3 で UTF-8 が不正です\n"),
        "io": ([], None, 74, "", "tsvstat: 1 行目で標準入力を読めません\n"),
        "index": index_case(),
    }


def check(cmd, case, cwd):
    args, data, code, stdout, stderr = case
    if not args and cmd[-1] == "--":
        cmd = cmd[:-1]
    # ディレクトリを標準入力にすると Linux の read は EISDIR で失敗する。
    fd = os.open(cwd, os.O_RDONLY | os.O_DIRECTORY) if data is None else None
    try:
        start = time.perf_counter_ns()
        result = subprocess.run(
            [*cmd, *args], input=data, stdin=fd, capture_output=True, cwd=cwd, env=ENV, timeout=60
        )
        elapsed = time.perf_counter_ns() - start
    finally:
        if fd is not None:
            os.close(fd)
    if (result.returncode, result.stdout, result.stderr) != (code, stdout.encode(), stderr.encode()):
        raise RuntimeError(
            f"期待値は {code}, {stdout!r}, {stderr!r}\n"
            f"実際は {result.returncode}, {result.stdout[:500]!r}, {result.stderr[:500]!r}"
        )
    return elapsed / 1_000_000


def evaluate(base, cwd, opts):
    tests = cases()
    commands = {}
    external_bytes = {}
    for name, pkg, cmd, programs in routes(base, opts):
        prefix = []
        if opts.isolate:
            prefix, external_bytes[name] = sandbox(pkg, programs)
        for label, case in tests.items():
            try:
                check(prefix + cmd, case, cwd)
            except (OSError, RuntimeError, subprocess.SubprocessError) as e:
                raise RuntimeError(f"{name} / {label}: {e}") from e
        commands[name] = cmd
        extra = f"  配布物の外に {external_bytes[name]} B" if opts.isolate else ""
        print(f"{name}: {len(tests)} 件成功{extra}")
    times = {}
    if opts.repeat:
        # 時間には bwrap を含めない。入力ごとに全コマンドを 1 回ずつ予備実行する。
        for label in ("help", "index"):
            samples = {name: [] for name in commands}
            names = list(commands)
            for i in range(opts.repeat + 1):
                for name in names:
                    ms = check(commands[name], tests[label], cwd)
                    if i:
                        samples[name].append(ms)
                names.append(names.pop(0))
            times[label] = samples
            print(f"{label} 中央値 (ms):", "  ".join(f"{n} {statistics.median(s):.2f}" for n, s in samples.items()))
    return {
        "cases": list(tests), "routes": list(commands), "external_bytes": external_bytes,
        "index_bytes": INDEX.stat().st_size, "ms": times,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--keleut", type=Path, default=RUST / "target/release/keleut",
                        help="配布物を作る keleut（既定は rustkeleut/target/release/keleut）")
    parser.add_argument("--interp", type=Path, help="LLVM なしの keleut を KIR と同梱する")
    parser.add_argument("--static", action="store_true", help="KIR を埋め込んだ Linux 用実行ファイルも作る")
    parser.add_argument("--diktor", type=Path, help="Diktor の KIR と照合し、ソースと KIR を Diktor でも実行する")
    parser.add_argument("--isolate", action="store_true", help="bwrap と ldd で実行ファイルを絞って検査する")
    parser.add_argument("--repeat", type=int, default=0, help="時間も測る場合の繰り返し回数")
    parser.add_argument("--out", type=Path, help="配布物と測定値を残す新しいディレクトリ")
    opts = parser.parse_args()
    if opts.repeat < 0:
        parser.error("--repeat には 0 以上の整数を指定してください")
    if opts.out and opts.out.exists():
        parser.error(f"出力先は既に存在します: {opts.out}")
    tools = ["node", "dirname", "/bin/sh"]
    if opts.isolate:
        tools += ["bwrap", "ldd"]
    if opts.static:
        tools += ["cargo", "rustc"]
    for command in tools:
        if not shutil.which(command):
            parser.error(f"コマンドが見つかりません: {command}")
    for name in ("keleut", "interp", "diktor"):
        path = getattr(opts, name)
        if path:
            if not path.is_file() or not os.access(path, os.X_OK):
                parser.error(f"実行ファイルがありません: {path}")
            setattr(opts, name, path.resolve())

    if opts.interp:
        version = subprocess.check_output([opts.interp, "--version"], env=ENV, text=True)
        if "backends: interp wasm" not in version.splitlines():
            parser.error("--interp には --no-default-features でビルドした keleut を指定してください")

    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        out, unpacked, cwd = work / "out", work / "展開 先", work / "empty"
        out.mkdir()
        cwd.mkdir()
        with tempfile.TemporaryDirectory(dir=work) as staging:
            build(Path(staging), opts)
            packages = {p.name: pack(p, out) for p in sorted(Path(staging).iterdir())}
        for name, stats in packages.items():
            print(f"{name}: {len(stats['files'])} ファイル  {stats['bytes']} B  tar.gz {stats['tar_gz']} B")
            with tarfile.open(out / (name + ".tar.gz")) as tar:
                tar.extractall(unpacked, filter="data")
        results = evaluate(unpacked, cwd, opts)
        results.update(
            packages=packages,
            machine=platform.machine(),
            python=platform.python_version(),
            libc=platform.libc_ver(),
            kernel=platform.release(),
            node=subprocess.check_output(["node", "--version"], text=True, env=ENV).strip(),
            keleut=subprocess.check_output([opts.keleut, "--version"], text=True, env=ENV).splitlines(),
            isolated=opts.isolate,
        )
        if opts.out:
            shutil.copyfile(unpacked / "tsvstat-kir/tsvstat.kir", out / "tsvstat.kir")
            if opts.static:
                shutil.copy(unpacked / "tsvstat-static/tsvstat", out / "tsvstat")
            (out / "results.json").write_text(json.dumps(results, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            shutil.copytree(out, opts.out)
            print(f"保存先: {opts.out}")


if __name__ == "__main__":
    main()
