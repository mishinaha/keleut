#!/usr/bin/env python3
"""tsvstat の実行結果を照合し、起動、集計、最大 RSS と GC を測る。Linux 用。"""

import argparse
import csv
import datetime
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import socket
from statistics import median, quantiles
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent))
import tsvstat_dist as dist  # noqa: E402
import inputs  # noqa: E402

MODES = ("kel", "kir", "jit", "interp", "static", "wasm", "python", "ocaml", "rust")
STAGES = ("bytes", "decode", "lines", "split", "offsets")
ENV = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8"}
TIMEOUT = 180
# 測定する処理系や GC 統計の有無によらず、後で同じ列を参照できるようにする。
RUN_FIELDS = ("case", "mode", "kind", "run", "wall_ns", "user_us", "sys_us", "rss_kib",
              "events", "gc_ns", "major_slices")


def build(work, opts):
    """実行用ファイルは作業用のディレクトリでビルドし、全入力で使い回す。"""
    def compile_with(*args):
        subprocess.run(args, cwd=work, check=True)

    compile_with("cc", "-std=c11", "-O2", "-Wall", "-Wextra", "-o", "measure", HERE / "measure.c")
    compile_with("rustc", "--edition=2024", "-O", "-o", "rs", HERE / "tsvstat.rs")
    if "ocaml" in opts.modes:
        compile_with("ocamlopt", "-O3", "-c", "-o", "tsvstat.cmx", HERE / "tsvstat.ml")
        compile_with("ocamlopt", "-O3", "-o", "ml", "tsvstat.cmx")
    if opts.gc_repeat and "ocaml" in opts.modes and not opts.check_only:
        compile_with("ocamlopt", "-I", "+runtime_events", "-c", "-o", "gc_events.cmx", HERE / "gc_events.ml")
        compile_with("ocamlopt", "-I", "+runtime_events", "-o", "events", "runtime_events.cmxa", "gc_events.cmx")

    k = opts.keleut
    dist.build(work, argparse.Namespace(keleut=k, diktor=opts.diktor, interp=None, static="static" in opts.modes))
    kir = work / "tsvstat-kir/tsvstat.kir"
    commands = {
        "kel": [k, "run", "--import-path", "lib", dist.ENTRY],
        "kir": [k, "run", kir],
        "jit": [k, "run", "--tier", "jit-only", kir],
        "interp": [k, "run", "--backend", "interp", kir],
        "static": [work / "tsvstat-static/tsvstat"],
        "wasm": ["node", work / "tsvstat-wasm/main.mjs"],
        "python": [sys.executable, HERE / "tsvstat.py"],
        "ocaml": [work / "ml"],
        "rust": [work / "rs"],
        "diktor": [opts.diktor, "--run-ir", kir],
    }
    if opts.stages:
        src = work / "tsvstat-source"
        stages = work / "stages.kir"
        shutil.copyfile(HERE / "stages.kel", src / "stages.kel")
        subprocess.run([k, "emit-kir", "--import-path", "lib", "-o", stages, "stages.kel"],
                       cwd=src, env=ENV, check=True)
        for stage in STAGES:
            commands[stage] = [k, "run", stages, "--", stage]
    return commands


def stage_counts(data):
    """段階を分けたときはヘッダーや列数の合わない行も数える。"""
    lines = data.count(b"\n") + int(bool(data) and not data.endswith(b"\n"))
    fields = lines + data.count(b"\t")
    return dict(bytes=len(data), decode=len(data.decode()), lines=lines, split=fields, offsets=fields)


def command(commands, mode, args):
    delim = ["--"] if args and mode in ("kel", "kir", "jit", "interp", "diktor") else []
    return [*commands[mode], *delim, *args]


def verify(label, actual, expected):
    if actual != expected:
        raise RuntimeError(f"{label} の結果が異なります\n期待値 {str(expected)[:800]}\n実際 {str(actual)[:800]}")


def check(commands, cwd, modes, tests):
    for mode in modes:
        for name, (args, data, code, out, err) in tests.items():
            # CPython はディレクトリを標準入力にすると起動できないため、全処理系で
            # 起動後の read が失敗する未接続のソケットを使う。
            with socket.socket(socket.AF_UNIX) as sock:
                proc = subprocess.run(
                    command(commands, mode, args), cwd=cwd, env=ENV, timeout=TIMEOUT,
                    input=data, stdin=sock if data is None else None, capture_output=True,
                )
            verify(f"{mode}/{name}", (proc.returncode, proc.stdout, proc.stderr),
                   (code, out.encode(), err.encode()))
        print(f"{mode}: {len(tests)} 件一致", flush=True)


def profile(mode, cmd, work):
    env = ENV.copy()
    if mode == "ocaml":
        env.update(OCAML_RUNTIME_EVENTS_DIR=str(work), OCAML_RUNTIME_EVENTS_START="1",
                   OCAML_RUNTIME_EVENTS_PRESERVE="1", OCAMLRUNPARAM="e=18")
    elif mode == "python":
        cmd[1] = HERE / "gc_python.py"
    elif mode == "wasm":
        cmd.insert(1, "--trace-gc-nvp")
    else:
        env["KELEUT_GC_STATS"] = "1"
    return env


def v8_events(data):
    """Node が標準出力に書く GC の記録とプログラムの出力を分ける。"""
    output = []
    pauses = []
    for line in data.splitlines(keepends=True):
        event = re.match(rb"^\[\d+:[^]]+\]\s+\d+ ms:\s+(.*)", line)
        if event:
            payload = event[1]
            if payload.startswith(b"GC: {"):
                pauses.append(json.loads(payload[4:])["pause"])
            elif payload.startswith(b"pause="):
                pauses.append(float(payload.split()[0][6:]))
            elif not payload.startswith(b"Memory pool:"):
                raise ValueError(f"未知の V8 の記録です {payload[:160]!r}")
        elif not line.startswith(b", removed zone reservations:"):
            output.append(line)
    return b"".join(output), {"events": len(pauses), "gc_ns": round(sum(pauses) * 1e6)}


def gc_result(mode, work, out, err):
    if mode == "wasm":
        out, metrics = v8_events(out)
    elif mode == "ocaml":
        trace, = work.glob("*.events")
        metrics = json.loads(subprocess.check_output([work / "events", work, trace.stem], env=ENV))
        trace.unlink()
        metrics["events"] = metrics.pop("minor")
    elif mode == "python":
        metrics = json.loads(err)
        metrics["events"] = metrics.pop("cycles")
        err = b""
    else:
        result = re.fullmatch(r"keleut: gc: GC (\d+) 回、(\d+\.\d+) 秒、.*中断した GC 0\n", err.decode())
        if not result:
            raise RuntimeError(f"GC 統計を確認できません {err[:500]!r}")
        metrics = {"events": int(result[1]), "gc_ns": round(float(result[2]) * 1e9)}
        err = b""
    return out, err, metrics


def run_one(work, cmd, mode, path, expected, gc):
    """生成、ビルド、出力の比較、トレースの解析を測定区間から外す。"""
    env = profile(mode, cmd, work) if gc else ENV
    metrics = work / "metrics.json"
    with path.open("rb") as stdin, tempfile.TemporaryFile(dir=work) as stdout:
        proc = subprocess.run(
            [work / "measure", metrics, *cmd], cwd=work / "tsvstat-source", env=env,
            stdin=stdin, stdout=stdout, stderr=subprocess.PIPE, timeout=TIMEOUT,
        )
        stdout.seek(0)
        out, err = stdout.read(), proc.stderr
    label = f"{path.stem}/{mode}" + ("/gc" if gc else "")
    if proc.returncode:
        raise RuntimeError(f"{label} が {proc.returncode} で終了しました {err[:500]!r}")
    sample = json.loads(metrics.read_bytes())
    if gc:
        out, err, stats = gc_result(mode, work, out, err)
        sample.update(stats)
    verify(label, (out, err), (expected, b""))
    return sample


def summarize(case, mode, size, data):
    runs = [r for r in data if r["mode"] == mode and r["kind"] == "run"]
    traces = [r for r in data if r["mode"] == mode and r["kind"] == "gc"]
    times = [r["wall_ns"] / 1e6 for r in runs]
    q = quantiles(times, n=10, method="inclusive") if len(times) > 1 else times
    ms = median(times)
    rss = [r["rss_kib"] / 1024 for r in runs]
    row = dict(case=case, mode=mode, bytes=size, runs=len(runs), ms=ms, p10_ms=q[0], p90_ms=q[-1],
               mib_s=size / (1 << 20) * 1000 / ms if size else None,
               rss_mib=median(rss), peak_mib=max(rss), gc_runs=len(traces),
               events=None, major_slices=None, gc_ms=None, traced_ms=None, gc_pct=None)
    if traces:
        row.update(events=median(r["events"] for r in traces),
                   major_slices=median(r["major_slices"] for r in traces) if mode == "ocaml" else None,
                   gc_ms=median(r["gc_ns"] for r in traces) / 1e6,
                   traced_ms=median(r["wall_ns"] for r in traces) / 1e6,
                   gc_pct=median(r["gc_ns"] * 100 / r["wall_ns"] for r in traces))
    return {k: round(v, 6) if isinstance(v, float) else v for k, v in row.items()}


def measure(work, commands, opts, tests, case):
    path = work / f"{case}.tsv"
    inputs.generate(case, path)
    args = ["--help"] if case == "help" else []
    # long と utf8 では検査用の入力と測定用の入力が異なる。
    if case in ("help", "empty", "index"):
        expected = tests[case][3].encode()
    else:
        # 既知の例で検査済みの Rust 版を基準にし、全回の出力を照合する。
        with path.open("rb") as stdin:
            expected = subprocess.check_output(commands["rust"], stdin=stdin, env=ENV, timeout=TIMEOUT)
    outputs = dict.fromkeys(opts.modes, expected)
    if opts.stages and case != "help":
        for stage, n in stage_counts(path.read_bytes()).items():
            outputs[stage] = f"{n}\n".encode()
    size = path.stat().st_size
    print(f"{case} ({size:,} B)", flush=True)
    samples = []
    repeat = opts.startup_repeat if case in ("help", "empty") else opts.repeat
    for kind, count in [("warmup", 1), ("run", repeat), ("gc", opts.gc_repeat)]:
        modes = [m for m in outputs if kind != "gc" or m != "rust"]
        if not modes or not count:
            continue
        for i in range(count):
            for mode in modes:
                stats = run_one(work, command(commands, mode, args), mode, path, outputs[mode], kind == "gc")
                if kind != "warmup":
                    samples.append(dict(case=case, mode=mode, kind=kind, run=i + 1, **stats))
            modes.append(modes.pop(0))
        print(f"  {kind} × {count}", flush=True)
    rows = [summarize(case, m, size, samples) for m in outputs]
    for r in rows:
        print(f"  {r['mode']:7} {r['ms']:10.3f} ms  {r['rss_mib']:7.2f} MiB  "
              f"{r['mib_s'] or '-'} MiB/s  GC {r['gc_ms'] if r['gc_ms'] is not None else '-'} ms")
    return rows, samples


def save_csv(path, records, fields=None):
    if fields is None:
        fields = records[0].keys()
    with path.open("w", encoding="utf-8", newline="") as f:
        writer = csv.DictWriter(f, fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(records)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.ArgumentDefaultsHelpFormatter)
    ap.add_argument("--keleut", type=Path, default=dist.RUST / "target/release/keleut", help="測定する処理系")
    ap.add_argument("--diktor", type=Path, help="KIR の生成結果と実行結果を Diktor とも照合する")
    ap.add_argument("--modes", default=",".join(MODES), help="実行方法をコンマで区切る")
    ap.add_argument("--cases", default=",".join(inputs.CASES), help="入力名をコンマで区切る")
    ap.add_argument("--stages", action="store_true", help="KIR で読み取り、復号、行の組み立て、列の分割も測る")
    ap.add_argument("--check-only", action="store_true", help="仕様例の照合まで実行する")
    ap.add_argument("--repeat", type=int, default=9, help="通常の測定回数")
    ap.add_argument("--startup-repeat", type=int, default=27, help="help と empty の測定回数")
    ap.add_argument("--gc-repeat", type=int, default=3, help="別に GC 統計を取る回数。0 なら省く")
    ap.add_argument("--out", type=Path, help="CSV を保存する新しいディレクトリ")
    opts = ap.parse_args()
    for key, choices in (("modes", MODES), ("cases", inputs.CASES)):
        names = getattr(opts, key).split(",")
        if len(set(names)) != len(names) or not set(names).issubset(choices):
            ap.error(f"--{key} には {','.join(choices)} から重複なく指定してください")
        setattr(opts, key, names)
    if min(opts.repeat, opts.startup_repeat) < 1 or opts.gc_repeat < 0:
        ap.error("通常の測定は 1 回以上、GC は 0 回以上を指定してください")
    for key in ("keleut", "diktor"):
        path = getattr(opts, key)
        if path:
            if not path.is_file() or not os.access(path, os.X_OK):
                ap.error(f"実行ファイルがありません {path}")
            setattr(opts, key, path.resolve())
    if opts.out and opts.out.exists():
        ap.error(f"出力先は既に存在します {opts.out}")
    if "wasm" in opts.modes and not shutil.which("node"):
        ap.error("WasmGC 版には Node 26.9.0 以降が必要です")
    if sys.platform != "linux":
        ap.error("最大 RSS の測定には Linux が必要です")
    versions = {
        "system": f"{platform.system()} {platform.release()} {platform.machine()}",
        "cpu": next((line.partition(":")[2].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                     if line.startswith("model name")), platform.machine()),
        "logical_cpus": len(os.sched_getaffinity(0)),
        "python": sys.version,
        "rust": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "keleut": subprocess.check_output([opts.keleut, "--version"], env=ENV, text=True).strip(),
    }
    if "ocaml" in opts.modes:
        versions["ocaml"] = subprocess.check_output(["ocamlopt", "-version"], text=True).strip()
    if "wasm" in opts.modes:
        versions["node"] = subprocess.check_output(["node", "--version"], text=True).strip()
    if "jit" in opts.modes and "jit" not in versions["keleut"].split():
        ap.error("jit の測定には LLVM JIT を含むビルドが必要です")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        commands = build(work, opts)
        tests = inputs.checks()
        # 生成した表の比較基準は、測定対象を絞った場合も検査する。
        modes = list(dict.fromkeys([*opts.modes, "rust"]))
        if opts.diktor:
            modes.append("diktor")
        check(commands, work / "tsvstat-source", modes, tests)
        if opts.stages:
            data = tests["sample"][1]
            for stage, n in stage_counts(data).items():
                check(commands, work / "tsvstat-source", [stage], {"sample": ([], data, 0, f"{n}\n", "")})
        if opts.check_only:
            return
        if opts.out:
            opts.out.mkdir(parents=True)
        rows, samples = [], []
        meta = dict(versions=versions, start=datetime.datetime.now().astimezone().isoformat(),
                    modes=opts.modes, cases=opts.cases, repeat=opts.repeat, startup_repeat=opts.startup_repeat,
                    gc_repeat=opts.gc_repeat, stages=opts.stages, sha256={})
        for case in opts.cases:
            summary, raw = measure(work, commands, opts, tests, case)
            rows.extend(summary)
            samples.extend(raw)
            if opts.out:
                meta["end"] = datetime.datetime.now().astimezone().isoformat()
                with (work / f"{case}.tsv").open("rb") as f:
                    meta["sha256"][case] = hashlib.file_digest(f, "sha256").hexdigest()
                save_csv(opts.out / "runs.csv", samples, RUN_FIELDS)
                save_csv(opts.out / "summary.csv", rows)
                (opts.out / "environment.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
