//! 標準ライブラリを一般の利用者と同じ import で読み込み、各実行系と Wasm の配布物で試す。
//! `KELEUT_DIKTOR` を指定すれば、Diktor の直接実行と KIR 経由、書き出した KIR の一致も調べる。

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

const KELEUT: &str = env!("CARGO_BIN_EXE_keleut");
const STATS: &str = "examples/line_stats.kel";
const TSVSTAT: &str = "examples/tsvstat.kel";
const STDIN: &str = "tests/stdlib/stdin.kel";
const LINE_READER: &str = "tests/stdlib/line_reader.kel";
const CLI: &str = "tests/stdlib/cli.kel";
const CLI_EXIT: &str = "tests/stdlib/cli_exit.kel";
const FRONT: &[&str] = &["--strict-exhaustive", "--import-path", "lib"];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .unwrap()
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("keleut-stdlib-{tag}-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn have_node(node: &std::ffi::OsStr) -> bool {
    Command::new(node)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn commands(file: &str) -> Vec<Command> {
    let mut all = Vec::new();
    if let Some(d) = std::env::var_os("KELEUT_DIKTOR") {
        for via_ir in [false, true] {
            let mut cmd = Command::new(&d);
            if via_ir {
                cmd.args(["--via-ir", "--max-depth", "32"]);
            }
            all.push(cmd);
        }
    }
    let mut backends: Vec<&[&str]> = vec![&["--backend", "interp", "--gc-stress"]];
    if cfg!(feature = "llvm") {
        backends.push(&["--tier", "jit-only"]);
    }
    if have_node(&std::env::var_os("KELEUT_NODE").unwrap_or_else(|| "node".into())) {
        backends.push(&["--backend", "wasm"]);
    }
    for flags in backends {
        let mut cmd = Command::new(KELEUT);
        cmd.args(["run", "--max-depth", "32"]).args(flags);
        all.push(cmd);
    }
    for cmd in &mut all {
        cmd.current_dir(root()).args(FRONT).arg(file);
    }
    all
}

fn check(cmd: &Command, out: Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(out.status.code(), Some(code), "{cmd:?}: {out:?}");
    assert_eq!(out.stdout, stdout.as_bytes(), "{cmd:?}: {out:?}");
    assert_eq!(out.stderr, stderr.as_bytes(), "{cmd:?}: {out:?}");
}

// 試験用のプログラムは、読み取りを終えるまで大きな出力をしない。
fn feed(cmd: &mut Command, data: &[u8]) -> Output {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn 公開した関数を空の入力と長い入力で試す() {
    for name in ["collections", "string", "io", "checked"] {
        for mut cmd in commands(&format!("tests/stdlib/{name}.kel")) {
            let out = cmd.output().unwrap();
            check(&cmd, out, 0, &format!("{name} ok\n"), "");
        }
    }
}

fn check_sources(file: &Path) -> Vec<Output> {
    let mut keleut = Command::new(KELEUT);
    keleut.arg("check");
    let mut commands = vec![keleut];
    if let Some(diktor) = std::env::var_os("KELEUT_DIKTOR") {
        let mut cmd = Command::new(diktor);
        cmd.arg("--type-check");
        commands.push(cmd);
    }
    commands
        .iter_mut()
        .map(|cmd| {
            cmd.current_dir(root())
                .args(FRONT)
                .arg(file)
                .output()
                .unwrap()
        })
        .collect()
}

#[test]
fn 二つの番号を公開名で区別し型クラスで表記とハンドラで出力を決める() {
    for mut cmd in commands("examples/id_report/main.kel") {
        let out = cmd.output().unwrap();
        check(&cmd, out, 0, "> order #7\n> invoice #7\n", "");
    }
    let dir = Scratch::new("ids");
    for name in ["orders.kel", "billing.kel", "report.kel"] {
        std::fs::copy(
            root().join("examples/id_report").join(name),
            dir.0.join(name),
        )
        .unwrap();
    }
    let file = dir.0.join("use.kel");
    let imports = r#"import "./orders" as O
import "./billing" as B"#;
    for (source, expected) in [
        ("let wrong(p: O.Id): B.Id = p", "B.Id と O.Id"),
        ("let fake = O.Code(0)", "未知のコンストラクタ: O.Code"),
        (
            r#"type class Tag[T] { val tag: (T) => String @ {} }
type instance Tag[O.Id] { let tag(x) = "id" }"#,
            "型エイリアス O.Id にはインスタンスを宣言できません",
        ),
    ] {
        std::fs::write(&file, format!("{imports}\n{source}\n")).unwrap();
        for out in check_sources(&file) {
            assert_eq!(out.status.code(), Some(1), "{source} {out:?}");
            let msg = String::from_utf8(out.stdout).unwrap();
            assert!(msg.contains(expected) && !msg.contains("Raw"), "{msg}");
        }
    }

    // 型名を取り込まずに関数だけを使う場合にも、公開名と定義元を示す。
    std::fs::write(&file, r#"from "./orders" import from_int"#).unwrap();
    let out = Command::new(KELEUT)
        .current_dir(&dir.0)
        .args(["check", "--interface", "--json", "use.kel"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let api: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(api["instances"][0]["class"], "Render");
    assert_eq!(api["instances"][0]["target"], "Id(orders.kel)");
}

#[test]
fn 検査済みの配列と添字は長さを取り違えず表現も外から作れない() {
    let dir = Scratch::new("length");
    let file = dir.0.join("use.kel");
    let imports = r#"from "std/vec" import {Size, Index, Vec}
from "std/tsv_row" import TsvRow"#;
    for (source, first, second) in [
        (
            r#"let bad(xs: Vec[Size.Three, String], i: Index[Size.Two]): String = Vec.apply(xs, i)"#,
            "Size.Three",
            "Size.Two",
        ),
        (
            r#"let bad(xs: Vec[Size.Two, String], ys: Vec[Size.Three, Int32]) = Vec.zip(xs, ys)"#,
            "Size.Three",
            "Size.Two",
        ),
        (
            r#"let fake: Size[Size.Three] = Size.two"#,
            "Size.Three",
            "Size.Two",
        ),
        (
            r#"let fake: Size[Size.Three] = Size.Count(2)"#,
            "未知のコンストラクタ",
            "Size.Count",
        ),
        (
            r#"let fake: Index[Size.Three] = Index.Offset(3)"#,
            "未知のコンストラクタ",
            "Index.Offset",
        ),
        (
            r#"let fake: Vec[Size.Three, String] = Vec.Packed(TsvRow.split("x"))"#,
            "未知のコンストラクタ",
            "Vec.Packed",
        ),
        (
            r#"let bad(xs: Vec[Size.Three, String]) = { let Vec.Packed(raw) = xs; raw }"#,
            "未知のコンストラクタ",
            "Vec.Packed",
        ),
        (
            r#"let fake: TsvRow = TsvRow.Checked(TsvRow.split("a"), TsvRow.split("x\ty"))"#,
            "未知のコンストラクタ",
            "TsvRow.Checked",
        ),
        (
            r#"let wrong: Size.Width[Size.Three] = Size.three"#,
            "未知の型",
            "Size.Width",
        ),
        (
            r#"module Size { pub let wrong: Size[Three] = Count(2) }"#,
            "Size",
            "import した名前と同じ",
        ),
    ] {
        std::fs::write(&file, format!("{imports}\n{source}\n")).unwrap();
        for out in check_sources(&file) {
            assert_eq!(out.status.code(), Some(1), "{source} {out:?}");
            let msg = String::from_utf8(out.stdout).unwrap();
            assert!(
                msg.contains(first) && msg.contains(second),
                "{source}\n{msg}"
            );
        }
    }
}

#[test]
fn 標準ライブラリの公開値の型を別ファイルの公開宣言に転記できる() {
    let dir = Scratch::new("signatures");
    let file = dir.0.join("copy.kel");
    for entry in std::fs::read_dir(root().join("lib/std")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "kel") {
            continue;
        }
        let name = path.file_stem().unwrap().to_str().unwrap();
        let out = Command::new(KELEUT)
            .current_dir(root())
            .args(["check", "--interface", "--json"])
            .args(FRONT)
            .arg(&path)
            .output()
            .unwrap();
        assert!(out.status.success(), "{name} {out:?}");
        let api: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let exports = api["exports"].as_array().unwrap();
        let modules = exports
            .iter()
            .filter(|e| e["kind"] == "module")
            .map(|e| e["name"].as_str().unwrap())
            .collect::<Vec<_>>()
            .join(", ");
        let mut source = format!("from \"std/{name}\" import {{ {modules} }}\n");
        for (i, item) in exports.iter().filter(|e| e["kind"] == "let").enumerate() {
            assert!(item["note"].is_null(), "{item}");
            let value = item["name"].as_str().unwrap();
            let params = item["binders"].as_str().unwrap();
            let ty = item["signature"].as_str().unwrap();
            source.push_str(&format!(
                "pub let copy{i}{params}(): ({ty}) @ {{}} = {value}\n"
            ));
        }
        std::fs::write(&file, &source).unwrap();
        for out in check_sources(&file) {
            assert!(out.status.success(), "{name} {out:?}\n{source}");
        }
    }
}

#[test]
fn ビルダーの公開型から内部の断片を作ったり取り出したりできない() {
    let dir = Scratch::new("builder");
    let file = dir.0.join("builder.kel");
    let run = |source: &str| {
        std::fs::write(
            &file,
            format!("from \"std/string_builder\" import StringBuilder\n{source}\n"),
        )
        .unwrap();
        Command::new(KELEUT)
            .current_dir(root())
            .arg("check")
            .args(FRONT)
            .arg(&file)
            .output()
            .unwrap()
    };
    let good = run(
        "newtype Tree = Builder(String)\nlet v: StringBuilder = StringBuilder.empty()\nlet n = Builder(\"abc\")",
    );
    assert!(good.status.success(), "{good:?}");
    assert_eq!(
        String::from_utf8(good.stdout).unwrap(),
        "v : StringBuilder\nn : Tree\n"
    );
    for source in [
        "let bogus: StringBuilder = Builder(Cons((-2, \"x\"), Nil))",
        "let StringBuilder.Builder(parts) = StringBuilder.empty()",
    ] {
        let bad = run(source);
        assert_eq!(bad.status.code(), Some(1), "{bad:?}");
        assert!(
            String::from_utf8(bad.stdout)
                .unwrap()
                .contains("未知のコンストラクタ")
        );
    }
    let r = Command::new(KELEUT)
        .current_dir(root())
        .args(["check", "--interface", "lib/std/string_builder.kel"])
        .output()
        .unwrap();
    assert!(r.status.success());
    let api = String::from_utf8(r.stdout).unwrap();
    assert!(api.contains("let StringBuilder.empty : () => StringBuilder @ {}"));
    assert!(!api.contains("Parts") && !api.contains("constructor"));
}

#[test]
fn 部分関数は不正な引数で実行時エラーになる() {
    let dir = Scratch::new("errors");
    let file = dir.0.join("error.kel");
    let imports = r#"from "std/string" import String
from "std/list" import List
from "std/array" import Array"#;
    for (expr, error) in [
        (
            "String.substring(\"雪\", 0, 2)",
            "String.substring: 範囲外です",
        ),
        ("String.char_at(\"雪\", -1)", "String.char_at: 範囲外です"),
        (
            "String.byte_slice_length(\"雪\", 1, 3)",
            "String.byte_slice_length: 範囲または文字境界が不正です",
        ),
        (
            "String.byte_slice_length(\"雪\", 0, 2)",
            "String.byte_slice_length: 範囲または文字境界が不正です",
        ),
        (
            "String.byte_slice_length(\"雪\", 3, 0)",
            "String.byte_slice_length: 範囲または文字境界が不正です",
        ),
        (
            "String.byte_slice_length(\"雪\", 0, 4)",
            "String.byte_slice_length: 範囲または文字境界が不正です",
        ),
        (
            "String.to_int(\"2147483648\")",
            "String.to_int: Int32 に変換できません",
        ),
        ("List.tail(List.range(0, 0))", "List.tail: 空のリストです"),
        (
            "List.range(-2147483648, 0)",
            "List.range: リストが長すぎます",
        ),
        (
            "Array.range(-1, 2147483647)",
            "Array.range: 配列が長すぎます",
        ),
        ("List.updated(Nil, 0, 1)", "List.updated: 範囲外です"),
        (
            "Array.updated(Array.empty(), 0, 1)",
            "Array.updated: 範囲外です",
        ),
    ] {
        std::fs::write(&file, format!("{imports}\n{expr}\n")).unwrap();
        let expect = format!("実行時エラー: panic: {error}\n");
        for mut cmd in commands(file.to_str().unwrap()) {
            let out = cmd.output().unwrap();
            check(&cmd, out, 3, "", &expect);
        }
    }
}

#[test]
fn 手引きの例をそのまま実行できる() {
    let dir = Scratch::new("guide");
    let file = dir.0.join("example.kel");
    let guide = std::fs::read_to_string(root().join("doc/StandardLibrary.md")).unwrap();
    let mut examples = guide.split("```keleut\n").skip(1);
    for (input, output) in [
        ("", "2\n7\n💡\n128161\n雪\nNone\n2\n"),
        ("", "1 + 20 + 3\n24\n"),
        ("", "番号12\n"),
        ("", "名=雪\n値=2\n値=\n列数は 2、必要な列数は 3\n"),
        ("", "雪だるま\n雪\n"),
        ("", "builder 7\n"),
        ("雪\n", "名前は？ こんにちは、雪さん\n"),
        ("", "2\n"),
    ] {
        let (source, _) = examples.next().unwrap().split_once("\n```").unwrap();
        std::fs::write(&file, source).unwrap();
        let mut cmd = Command::new(KELEUT);
        cmd.current_dir(root())
            .args(["run", "--backend", "interp"])
            .args(FRONT)
            .arg(&file);
        let out = feed(&mut cmd, input.as_bytes());
        check(&cmd, out, 0, output, "");
    }
    let (greet, _) = examples.next().unwrap().split_once("\n```").unwrap();
    std::fs::write(&file, greet).unwrap();
    let mut cmd = Command::new(KELEUT);
    cmd.current_dir(root()).arg("run").args(FRONT).arg(&file);
    let out = cmd.output().unwrap();
    check(&cmd, out, 64, "", "usage: greet NAME\n");
    let out = cmd.args(["--", "青い 空"]).output().unwrap();
    check(&cmd, out, 0, "こんにちは、青い 空さん\n", "");
    assert!(
        examples.next().is_none(),
        "手引きの新しい例の期待値が必要です"
    );
}

#[test]
fn import_を含むライブラリの_kir_が一致する() {
    let Some(d) = std::env::var_os("KELEUT_DIKTOR") else {
        return;
    };
    let dir = Scratch::new("kir");
    let file = dir.0.join("std.kir");
    for source in [
        STATS,
        TSVSTAT,
        CLI,
        CLI_EXIT,
        STDIN,
        LINE_READER,
        "tests/stdlib/collections.kel",
        "tests/stdlib/checked.kel",
        "tests/stdlib/string.kel",
        "tests/stdlib/io.kel",
    ] {
        let mut dk = Command::new(&d);
        dk.current_dir(root())
            .arg("--emit-ir")
            .arg(&file)
            .args(FRONT)
            .arg(source);
        let out = dk.output().unwrap();
        check(&dk, out, 0, "", "");
        let out = Command::new(KELEUT)
            .current_dir(root())
            .arg("emit-kir")
            .args(FRONT)
            .arg(source)
            .output()
            .unwrap();
        assert!(out.status.success(), "{source}: {out:?}");
        assert_eq!(out.stderr, b"", "{source}");
        assert!(
            std::fs::read(&file).unwrap() == out.stdout,
            "{source}: KIR が違う"
        );
    }
}

// プログラム名を含めず、順序、空文字列、改行、処理系のオプションに見える引数を保つ。
// 2 回取得した配列から標準出力と標準エラーに同じ内容を書き、要素数を終了コードにする。
fn check_args(cmd: &mut Command, args: &[&str]) {
    let mut text = String::from("args:\0");
    for arg in args {
        text.push_str(&format!("[{arg}]\n"));
    }
    let out = cmd.args(args).output().unwrap();
    check(cmd, out, (args.len() & 255) as i32, &text, &text);
}

const ARGS: &[&str] = &[
    "",
    "a b",
    "雪💡\n",
    "--",
    "--help",
    "--backend",
    "jit",
    "f.kirt",
];

#[test]
fn 引数と両方の出力を各実行系で保つ() {
    for mut cmd in commands(CLI) {
        check_args(&mut cmd, &[]);
        check_args(cmd.arg("--"), ARGS);
    }
    // 64 KiB の境界が UTF-8 の文字の途中に来る。
    let long = "a".repeat(65535) + "💡雪";
    for mut cmd in commands(CLI) {
        check_args(cmd.arg("--"), &[&long]);
    }
}

#[test]
fn 改名やラベルの並べ替えで両方の出力と終了コードが変わらない() {
    let dir = Scratch::new("cli-rename");
    let file = dir.0.join("rename.kel");
    // LangSpec §18.1〜§18.4。ラベルと式の順は保ち、型とパターンの中だけで順を変える。
    for body in [
        r#"let prefix = "out="
let status: Int32 = 42
let result: {name: String, status: Int32} = {name = Array.get(App.args(), 0), status}
let {name, status} = result
Console.out.print(prefix + name)
Console.err.print("err=" + name)
Sys.exit(status)"#,
        r#"let code: Status = 42
let prefix = "out="
let result: {status: Status, name: String} = {name = Array.get(App.args(), 0), status = code}
let {status = value, name = message} = result
Console.out.print(prefix + message)
Console.err.print("err=" + message)
Sys.exit(value)"#,
    ] {
        let imports = r#"from "std/cli" import App
from "std/cli" import Console
from "std/cli" import Sys
type Status = Int32"#;
        std::fs::write(&file, format!("{imports}\n{body}\n")).unwrap();
        for mut cmd in commands(file.to_str().unwrap()) {
            let out = cmd.args(["--", "雪"]).output().unwrap();
            check(&cmd, out, 42, "out=雪", "err=雪");
            let merged = with_redirect(&cmd, r#"exec "$@" 2>&1"#);
            check(&cmd, merged, 42, "out=雪err=雪", "");
        }
    }
}

#[test]
fn 終了コードが_0_でも内側から後始末し_後始末中の終了を抑制する() {
    for mut cmd in commands(CLI_EXIT) {
        // 引数を配列に移す途中で GC が起きても個数を保ち、256 は下位 8 ビットの 0 になる。
        cmd.arg("--").args(std::iter::repeat_n("雪", 256));
        let out = cmd.output().unwrap();
        let log = "inner\ncancel 節で例外が抑制されました: Sys.exit(7)\nouter\n";
        check(&cmd, out, 0, "body", log);
        let out = cmd.arg("💡").output().unwrap();
        check(&cmd, out, 1, "body", log);
    }
}

#[test]
fn node_自身の終了コード_1_はプログラムが指定した_1_と区別する() {
    let mut cmd = Command::new(KELEUT);
    cmd.current_dir(root())
        .env("KELEUT_NODE", "false")
        .args(["run", "--backend", "wasm"])
        .args(FRONT)
        .arg(CLI_EXIT)
        .args(["--", "雪"]);
    let out = cmd.output().unwrap();
    check(
        &cmd,
        out,
        70,
        "",
        "keleut: 内部エラー: node が終了コード 1 で終了しました\n",
    );
}

#[test]
fn 保存した_kir_と別のフロントエンドでも実行時の引数が渡る() {
    let dir = Scratch::new("args-kir");
    for ext in ["kir", "kirt"] {
        let file = dir.0.join(format!("cli.{ext}"));
        let mut emit = Command::new(KELEUT);
        emit.current_dir(root()).arg("emit-kir").args(FRONT);
        if ext == "kirt" {
            emit.arg("--text");
        }
        let out = emit.arg("-o").arg(&file).arg(CLI).output().unwrap();
        check(&emit, out, 0, "", "");
        let mut run = Command::new(KELEUT);
        run.current_dir(&dir.0).arg("run").arg(&file).arg("--");
        check_args(&mut run, ARGS);
        if ext == "kir"
            && let Some(d) = std::env::var_os("KELEUT_DIKTOR")
        {
            let mut dk = Command::new(d);
            dk.arg("--run-ir").arg(&file).arg("--");
            check_args(&mut dk, ARGS);
        }
    }
    if std::env::var_os("KELEUT_DIKTOR").is_some() {
        let mut cmd = Command::new(KELEUT);
        cmd.current_dir(root())
            .args(["run", "--frontend", "diktor"])
            .args(FRONT)
            .arg(CLI)
            .arg("--");
        check_args(&mut cmd, ARGS);
    }
}

#[test]
fn 不正な_utf8_の引数を実行前に拒否する() {
    use std::os::unix::ffi::OsStrExt;
    for mut cmd in commands(CLI) {
        let out = cmd
            .arg("--")
            .arg(std::ffi::OsStr::from_bytes(b"\xff"))
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(64), "{cmd:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{cmd:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("UTF-8"),
            "{cmd:?}: {out:?}"
        );
    }
}

// 処理系の初期化より前に記述子を閉じる。
fn with_redirect(cmd: &Command, script: &str) -> Output {
    Command::new("sh")
        .current_dir(cmd.get_current_dir().unwrap())
        .args(["-c", script, "sh"])
        .arg(cmd.get_program())
        .args(cmd.get_args())
        .output()
        .unwrap()
}

#[test]
fn 標準入出力と標準エラーを閉じたときは書き込みか読み取りで失敗する() {
    for cmd in commands(CLI) {
        let out = with_redirect(&cmd, r#"exec "$@" 2>&-"#);
        check(&cmd, out, 74, "args:\0", "");
    }
    for cmd in commands(TSVSTAT) {
        let out = with_redirect(&cmd, r#"exec "$@" <&-"#);
        check(&cmd, out, 74, "", "tsvstat: 1 行目で標準入力を読めません\n");
    }
    let dir = Scratch::new("args-out");
    let file = dir.0.join("exit.kel");
    std::fs::write(
        &file,
        "from \"std/cli\" import Sys\necho(\"abc\")\nSys.exit(42)\n",
    )
    .unwrap();
    for cmd in commands(file.to_str().unwrap()) {
        let out = with_redirect(&cmd, r#"exec "$@" >&-"#);
        assert_eq!(out.status.code(), Some(74), "{cmd:?}: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("標準出力"),
            "{cmd:?}: {out:?}"
        );
    }
}

#[test]
fn 標準エラーに書けなければ後始末して_74_で終了する() {
    let dir = Scratch::new("stderr-unwinding");
    let file = dir.0.join("stderr.kel");
    std::fs::write(
        &file,
        r#"from "std/cli" import Console
let cleanup(): Unit @ Console = Console.out.println("cleanup")
let work(): Unit @ Console = {
  with _ = finally_(cleanup)
  Console.out.print("before ")
  Console.err.print("error")
  Console.out.print("after ")
}
work()"#,
    )
    .unwrap();
    for cmd in commands(file.to_str().unwrap()) {
        // 記述子 2 が開いていても、読み取り専用なら write は EBADF で失敗する。
        let out = with_redirect(&cmd, r#"exec "$@" 2</dev/null"#);
        check(&cmd, out, 74, "before cleanup\n", "");
    }
}

#[test]
fn 配布物の引数には区切りが要らない() {
    if !have_node("node".as_ref()) {
        return;
    }
    let dir = Scratch::new("wasm-args");
    let mut build = Command::new(KELEUT);
    build
        .current_dir(root())
        .args(["build", "--target", "wasm", "-o"])
        .arg(&dir.0)
        .args(FRONT)
        .arg(CLI);
    let out = build.output().unwrap();
    check(&build, out, 0, "", "");
    let mut run = Command::new(dir.0.join("run"));
    run.current_dir(&dir.0).env("KELEUT_STDERR_CLOSED", "1");
    let out = with_redirect(&run, r#"exec "$@" 2>&-"#);
    check(&run, out, 74, "args:\0", "");
    check_args(&mut run, ARGS);
    let mut node = Command::new("node");
    node.current_dir(&dir.0).arg("main.mjs");
    check_args(&mut node, &["--help", "--", "雪", "\u{fffd}", ""]);
    if cfg!(target_os = "linux") && std::fs::read("/proc/self/cmdline").is_ok() {
        use std::os::unix::ffi::OsStrExt;
        for mut cmd in [run, node] {
            // 正しい U+FFFD と、Node が置き換えた不正なバイトを区別する。
            let out = cmd
                .arg(std::ffi::OsStr::from_bytes(b"\xf0\x9f\x92"))
                .arg("")
                .output()
                .unwrap();
            check(&cmd, out, 64, "", "keleut: argument is not valid UTF-8\n");
        }
    }
}

#[test]
fn 入力する前にプロンプトが届き_複数回読める() {
    let input = "雪💡\r\n2147483647\n-9223372036854775808\r\n2147483648";
    let output =
        "line=雪💡/2\nvalue=2147483647\nvalue=-9223372036854775808\ninvalid=2147483648\neof\n";
    for mut cmd in commands(STDIN) {
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // フラッシュを忘れたときに、親子が互いの入力を待ち続けないようにする。
        let mut out = child.stdout.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = std::thread::spawn(move || {
            let mut prompt = [0; 7];
            let read = out.read_exact(&mut prompt);
            let _ = tx.send((read, prompt, out));
        });
        let Ok((read, prompt, out)) = rx.recv_timeout(Duration::from_secs(30)) else {
            drop(child.stdin.take());
            let _ = child.kill();
            let _ = child.wait();
            panic!("{cmd:?}: プロンプトが届かない");
        };
        reader.join().unwrap();
        read.unwrap();
        assert_eq!(&prompt, b"input> ", "{cmd:?}");
        child.stdout = Some(out);
        let mut stdin = child.stdin.take().unwrap();
        // 複数回の write にまたがる文字と、改行のない最後の行を含める。
        for byte in input.as_bytes() {
            stdin.write_all(&[*byte]).unwrap();
        }
        drop(stdin);
        check(&cmd, child.wait_with_output().unwrap(), 0, output, "");
    }
}

#[test]
fn 行とバイトを交互に読み_不正な文字の直後から再開できる() {
    // 入力の 8 KiB、Wasm の受け渡しの 64 KiB をまたぐ。
    let mut input = vec![b'a'; 8191];
    input.extend_from_slice("💡".as_bytes());
    input.extend_from_slice(&[0xe0, 0x80, b'X']);
    input.extend_from_slice(&[b'b'; 65535]);
    input.extend_from_slice("雪\r\n\n\0\n".as_bytes());
    input.extend_from_slice(&[
        0xc0, b'A', 0xed, 0xa0, b'B', 0xf0, 0x8f, b'C', 0xf4, 0x90, b'D', 0xf1, 0x80, 0x80, b'\n',
        b'E', b'Y', 0xf0, 0x9f,
    ]);
    let expected = concat!(
        "invalid 8195 next 88\n65538:雪\n0:\n1:\0\n",
        "invalid 0 next 65\ninvalid 0 next 66\ninvalid 0 next 67\n",
        "invalid 0 next 68\ninvalid 0 next 69\ninvalid 1 next -1\neof\n",
    );
    for mut cmd in commands(LINE_READER) {
        let out = feed(&mut cmd, &input);
        check(&cmd, out, 0, expected, "");
        let out = feed(&mut cmd, b"a\r\r\nb\r");
        check(&cmd, out, 0, "2:\r\n2:\r\neof\n", "");
    }
}

fn check_stats(cmd: &mut Command) {
    for (input, expected) in [
        ("", "0 行 0 文字 0 バイト\n"),
        ("\n", "1 行 0 文字 0 バイト\n"),
        ("雪\r\n\n青い空💡", "3 行 5 文字 16 バイト\n"),
        ("a\0e\u{301}\n", "1 行 4 文字 5 バイト\n"),
        (&"雪💡a".repeat(8193), "1 行 24579 文字 65544 バイト\n"),
    ] {
        let out = feed(cmd, input.as_bytes());
        check(cmd, out, 0, expected, "");
    }
    for bad in [
        b"\xed\xa0\x80".as_slice(),
        b"\xf0\x9f",
        b"\xc0\xaf",
        b"\xff",
    ] {
        let out = feed(cmd, &["a\n雪".as_bytes(), bad].concat());
        check(
            cmd,
            out,
            3,
            "",
            "実行時エラー: panic: 2 行目のバイト位置 3 で UTF-8 が不正です\n",
        );
    }
}

#[test]
fn 行を集計し_不正な_utf8_を位置付きで報告する() {
    for mut cmd in commands(STATS) {
        check_stats(&mut cmd);
    }
}

fn check_table(cmd: &mut Command, input: &str, summary: &str, columns: &str) {
    let header = "Column\tEmpty\tNon-empty\tMin chars\tMax chars\tIntegers\tSum";
    let expected = format!("{summary}\n\n{header}\n{columns}");
    let out = feed(cmd, input.as_bytes());
    check(cmd, out, 0, &expected, "");
}

#[test]
fn tsvstat_の既定の実行で索引の末尾の空欄を数えられる() {
    let index =
        std::fs::read_to_string(root().join("rustkeleut/conformance/corpus/index.tsv")).unwrap();
    // 索引を再生成しても使えるよう、ヘッダーを除いた行数とタブで終わる行数を直接数える。
    let lines = index.lines().skip(1);
    let rows = lines.clone().count();
    let empty = lines.filter(|s| s.ends_with('\t')).count();
    let mut cmd = Command::new(KELEUT);
    cmd.current_dir(root())
        .args(["run", "--import-path", "lib", TSVSTAT]);
    let out = feed(&mut cmd, index.as_bytes());
    assert!(
        out.status.success() && out.stderr.is_empty(),
        "{cmd:?}: {out:?}"
    );
    let report = String::from_utf8(out.stdout).unwrap();
    let (summary, columns) = report.split_once("\n\n").unwrap();
    assert_eq!(
        summary,
        format!("Rows\t{rows}\nColumns\t3\nMalformed rows\t0")
    );
    let flags = format!("flags\t{empty}\t{}\t", rows - empty);
    assert!(columns.lines().any(|s| s.starts_with(&flags)), "{report}");
}

#[test]
fn tsvstat_は列数を確かめてから行を集計する() {
    for mut cmd in commands(TSVSTAT) {
        check_table(
            &mut cmd,
            "\u{feff}# name\tqty\tnote\r\n雪\t+03\t\r\n短い\t1000\r\n海\t-1\t青\r\n\
             長い\t500\t!\textra\r\n青い空💡\t?\t",
            "Rows\t5\nColumns\t3\nMalformed rows\t2\nFirst malformed line\t3\nFields on that line\t2",
            "name\t0\t3\t1\t4\t0/3\t-\nqty\t0\t3\t1\t3\t2/3\t2\nnote\t2\t1\t1\t1\t0/1\t-\n",
        );
        // 空白、引用符、データ行の「# 」は値の一部。結合文字も 1 文字に数える。
        check_table(
            &mut cmd,
            "a\ta\t\n \t\"3\"\t\n# 1\te\u{301}\t\n",
            "Rows\t2\nColumns\t3\nMalformed rows\t0",
            "a\t0\t2\t1\t3\t0/2\t-\na\t0\t2\t2\t3\t0/2\t-\n\t2\t0\t-\t-\t-\t-\n",
        );
        // 行数と列数が実行時の深さの上限 (32) を超えても集計と出力を続ける。
        let row = format!("{}\n", "1\t".repeat(40));
        check_table(
            &mut cmd,
            &format!("{}tail\n{}", "n\t".repeat(40), row.repeat(64)),
            "Rows\t64\nColumns\t41\nMalformed rows\t0",
            &format!(
                "{}tail\t64\t0\t-\t-\t-\t-\n",
                "n\t0\t64\t1\t1\t64/64\t64\n".repeat(40)
            ),
        );
    }
}

#[test]
fn tsvstat_は空の入力と空行を区別し列名の制御文字をエスケープする() {
    for mut cmd in commands(TSVSTAT) {
        check_table(&mut cmd, "", "Rows\t0\nColumns\t0\nMalformed rows\t0", "");
        check_table(
            &mut cmd,
            "\n\n",
            "Rows\t1\nColumns\t1\nMalformed rows\t0",
            "\t1\t0\t-\t-\t-\t-\n",
        );
        check_table(
            &mut cmd,
            "\\\t\x1b\r\0\u{85}",
            "Rows\t0\nColumns\t2\nMalformed rows\t0",
            "\\\\\t0\t0\t-\t-\t-\t-\n\\x1B\\x0D\\x00\\x85\t0\t0\t-\t-\t-\t-\n",
        );
    }
}

#[test]
fn tsvstat_は整数への変換失敗と合計の桁あふれを区別する() {
    for mut cmd in commands(TSVSTAT) {
        check_table(
            &mut cmd,
            "a\tb\tc\td\n\
             9223372036854775807\t-9223372036854775808\t+9223372036854775807\t9223372036854775808\n\
             1\t-1\t-9223372036854775808\t-9223372036854775809\n\
             -1\t1\t+01\t\n",
            "Rows\t3\nColumns\t4\nMalformed rows\t0",
            "a\t0\t3\t1\t19\t3/3\toverflow\nb\t0\t3\t1\t20\t3/3\toverflow\n\
             c\t0\t3\t3\t20\t3/3\t0\nd\t1\t2\t19\t20\t0/2\t-\n",
        );
    }
}

#[test]
fn tsvstat_は引数を調べてから入力を読む() {
    let usage = "usage: tsvstat [-h | --help] < input.tsv\n";
    let help =
        format!("{usage}標準入力の UTF-8 の TSV を読み、先頭行を列名として列ごとに集計します。\n");
    for args in [&["--help"][..], &["-h"], &["--help", "x"], &["--no-such"]] {
        for mut cmd in commands(TSVSTAT) {
            cmd.arg("--").args(args);
            let out = feed(&mut cmd, b"\xff");
            if matches!(args, ["-h" | "--help"]) {
                check(&cmd, out, 0, &help, "");
            } else {
                check(&cmd, out, 64, "", usage);
            }
        }
    }
}

#[test]
fn tsvstat_は不正な_utf8_で途中の集計を出力しない() {
    for mut cmd in commands(TSVSTAT) {
        let out = feed(&mut cmd, b"# a\t\xff");
        check(
            &cmd,
            out,
            65,
            "",
            "tsvstat: 1 行目のバイト位置 4 で UTF-8 が不正です\n",
        );
        let out = feed(
            &mut cmd,
            &["a\tb\n1\t2\n3\n雪\t".as_bytes(), b"\xf0\x9f"].concat(),
        );
        check(
            &cmd,
            out,
            65,
            "",
            "tsvstat: 4 行目のバイト位置 4 で UTF-8 が不正です\n",
        );
    }
}

#[test]
fn 配布物はソースなしで標準入力を読める() {
    // 配布した run は KELEUT_NODE によらず PATH 上の node を起動する。
    if !have_node("node".as_ref()) {
        return;
    }
    let dir = Scratch::new("wasm");
    let mut build = Command::new(KELEUT);
    build
        .current_dir(root())
        .args(["build", "--target", "wasm", "-o"])
        .arg(&dir.0)
        .args(FRONT)
        .arg(STATS);
    let out = build.output().unwrap();
    check(&build, out, 0, "", "");
    let mut run = Command::new(dir.0.join("run"));
    run.current_dir(&dir.0).env("KELEUT_STDIN_CLOSED", "1");
    check_stats(&mut run);
    // Node が閉じた fd 0 を /dev/null で開き直す前に run が調べる。
    let mut closed = Command::new("sh");
    closed.current_dir(&dir.0).args(["-c", "exec ./run <&-"]);
    let out = closed.output().unwrap();
    check(
        &closed,
        out,
        3,
        "",
        "実行時エラー: panic: 1 行目で標準入力を読めません\n",
    );
}
