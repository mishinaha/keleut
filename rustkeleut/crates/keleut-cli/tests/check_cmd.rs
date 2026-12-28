//! `keleut check` の詳細表示、入れ子の上限と import のテスト。
//!
//! 深い入力でも、プロセスがスタックオーバーフローで異常終了しないことを確かめる。
//! `--native-stack` で小さいスタックを指定したときは、深さの上限をスタックに収まる値まで下げることと、
//! 上限を超えた入力に対して `処理系の限度: 構文解析で再帰が深すぎます` の診断を書き、終了コード 2 で終了することを確かめる。

use std::path::PathBuf;
use std::process::{Command, Output};

fn keleut(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_keleut"))
        .args(args)
        .output()
        .unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("keleut-check-cmd-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn 詳細表示は共有する行の制約元をファイルをまたいで示す() {
    let d = scratch("details");
    let a = d.join("base.kel");
    let b = d.join("use.kel");
    std::fs::write(
        &a,
        "let relay[A](x: A): A = x\nlet fresh = fn() => ()\nlet f = relay(fn() => ())\n",
    )
    .unwrap();
    std::fs::write(
        &b,
        "let logged(): Unit @ Console = f()\nlet silent(): Unit @ {} = f()\n",
    )
    .unwrap();
    let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());
    let normal = keleut(&["check", a, b]);
    let detail = keleut(&["check", "--type-details", a, b]);
    let quiet = keleut(&["check", "--quiet", "--type-details", a, b]);
    for r in [&normal, &detail, &quiet] {
        assert_eq!(r.status.code(), Some(1), "{r:?}");
    }
    assert!(normal.stderr.is_empty() && detail.stderr.is_empty() && quiet.stdout.is_empty());
    let normal = String::from_utf8(normal.stdout).unwrap();
    let detail = String::from_utf8(detail.stdout).unwrap();
    assert!(normal.contains("fresh : () => {}\nf : () => {}\n"));
    assert!(detail.contains("fresh : () => {} @ R1  [一般化 R1 (EffectRow)]"));
    assert!(detail.contains("f : () => {} @ _R1  [共有 _R1 (EffectRow)]"));
    assert!(detail.contains("f の _R1 に最初の制約「Console を含む行」"));
    let diagnostic = &detail[detail.find("! ").unwrap()..];
    assert!(diagnostic.starts_with(&format!("! {b}:2:27: 型エラー")));
    assert!(diagnostic.contains(&format!("{a}:3:5 で束縛した f")));
    assert!(diagnostic.contains(&format!("{b}:1:32(logged)")));
    assert!(normal.ends_with(diagnostic));
    assert_eq!(quiet.stderr, diagnostic.as_bytes());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn 詳細表示で結び付いた行の制約元を各束縛に一度だけ出す() {
    let d = scratch("joined");
    let path = d.join("join.kel");
    std::fs::write(
        &path,
        "let relay[A](x: A): A = x\n\
         let a = relay(fn() => ())\n\
         let b = relay(fn() => ())\n\
         let c = relay(fn() => ())\n\
         let d = relay(fn() => ())\n\
         let left() = { a(); b() }\n\
         let right() = { c(); d() }\n\
         let join() = { right(); left() }\n\
         let close(): Unit @ {} = join()\n",
    )
    .unwrap();
    let r = keleut(&["check", "--type-details", path.to_str().unwrap()]);
    assert_eq!(r.status.code(), Some(0), "{r:?}");
    let out = String::from_utf8(r.stdout).unwrap();
    // 別々に作った 2 組をつなぐ。途中の変数は新しい制約元にならない。
    assert_eq!(out.matches("最初の制約").count(), 4);
    for name in ["a", "b", "c", "d"] {
        let note = format!("join.kel:9:26(close) で {name} の _R1 に最初の制約「空の行 @ {{}}」");
        assert!(out.contains(&note), "{out}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn 詳細表示と網羅性の警告を別々に扱う() {
    let d = scratch("details-warning");
    let path = d.join("warn.kel");
    std::fs::write(
        &path,
        "let f(b: Boolean): Int32 = b match { case true => 1 }\n",
    )
    .unwrap();
    let path = path.to_str().unwrap();
    let r = keleut(&["check", "--quiet", "--type-details", path]);
    let strict = keleut(&[
        "check",
        "--quiet",
        "--type-details",
        "--strict-exhaustive",
        path,
    ]);
    assert_eq!(r.status.code(), Some(0));
    assert_eq!(strict.status.code(), Some(1));
    assert!(r.stdout.is_empty() && strict.stdout.is_empty());
    assert!(r.stderr.starts_with("⚠ match".as_bytes()));
    assert_eq!(strict.stderr, r.stderr);
    for sub in ["run", "emit-kir"] {
        let r = keleut(&[sub, "--type-details", path]);
        assert_eq!(r.status.code(), Some(64));
    }
    let _ = std::fs::remove_dir_all(d);
}

/// `diktor/test/run_exit.t` と同じく、`1 + (...)` を 2 万段入れ子にした式のソースを返す。
fn deep_source() -> String {
    format!("let x = {}1{}\n", "1 + (".repeat(20000), ")".repeat(20000))
}

#[test]
fn 小さいスタックでも深い入力で落ちない() {
    let d = scratch("deep");
    let p = d.join("deep.kel");
    std::fs::write(&p, deep_source()).unwrap();
    let p = p.to_str().unwrap();
    for stack in ["4m", "16m"] {
        for extra in [&[][..], &["--no-prelude"][..]] {
            let mut args = vec!["check", "--native-stack", stack];
            args.extend_from_slice(extra);
            args.push(p);
            let r = keleut(&args);
            let err = String::from_utf8_lossy(&r.stderr);
            assert_eq!(r.status.code(), Some(2), "{args:?}: {err}");
            assert!(
                err.contains("処理系の限度: 構文解析で再帰が深すぎます"),
                "{args:?}: {err}"
            );
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// 文を 2 万個並べたブロックのソースを返す。
///
/// 文は `let` の連鎖に脱糖されるので、ブロックを閉じる 1 回の還元で深さ 2 万の木になる。
fn long_block_source() -> String {
    let mut s = String::from("let r = {\n");
    for i in 0..20000 {
        s.push_str(&format!("  let x{i} = {i}\n"));
    }
    s.push_str("  0\n}\n");
    s
}

#[test]
fn 限度を超えた長いブロックを捨てても落ちない() {
    let d = scratch("block");
    let p = d.join("block.kel");
    std::fs::write(&p, long_block_source()).unwrap();
    let p = p.to_str().unwrap();
    for stack in ["4m", "16m"] {
        let r = keleut(&["check", "--native-stack", stack, p]);
        let err = String::from_utf8_lossy(&r.stderr);
        assert_eq!(r.status.code(), Some(2), "{stack}: {err}");
        assert!(
            err.contains("処理系の限度: 構文解析で再帰が深すぎます"),
            "{stack}: {err}"
        );
    }
    let r = keleut(&["check", p]);
    assert_eq!(r.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&r.stdout), "r : Int32\n");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn 長い_import_の鎖も小さいスタックで型検査する() {
    // f0 が f1 を、f1 が f2 を、というように検索パスで import していく、3,000 段の import の連鎖を作る。
    let d = scratch("chain");
    let n = 3000;
    for i in 0..n {
        let src = if i + 1 < n {
            format!(
                "from \"f{}\" import v{}\npub let v{i}: Int32 = v{} + 1\n",
                i + 1,
                i + 1,
                i + 1
            )
        } else {
            format!("pub let v{i}: Int32 = 0\n")
        };
        std::fs::write(d.join(format!("f{i}.kel")), src).unwrap();
    }
    let m = d.join("m.kel");
    std::fs::write(&m, "from \"f0\" import v0\nlet r = v0\n").unwrap();
    let dir = d.to_str().unwrap();
    let r = keleut(&[
        "check",
        "--no-prelude",
        "--native-stack",
        "4m",
        "--import-path",
        dir,
        m.to_str().unwrap(),
    ]);
    assert_eq!(
        (
            r.status.code(),
            String::from_utf8_lossy(&r.stdout).into_owned()
        ),
        (Some(0), "r : Int32\n".to_string()),
        "{}",
        String::from_utf8_lossy(&r.stderr)
    );
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn 余白に満たないスタックは使い方の誤りである() {
    let d = scratch("small");
    let p = d.join("a.kel");
    std::fs::write(&p, "let x = 1\n").unwrap();
    let p = p.to_str().unwrap();
    let r = keleut(&["check", "--no-prelude", "--native-stack", "256k", p]);
    assert_eq!(r.status.code(), Some(64));
    assert!(String::from_utf8_lossy(&r.stderr).contains("--native-stack is too small"));
    let r = keleut(&["check", "--no-prelude", "--max-nest", "4000000000", p]);
    assert_eq!(r.status.code(), Some(64));
    let r = keleut(&["check", "--no-prelude", "--native-stack", "4m", p]);
    assert_eq!(r.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&r.stdout), "x : Int32\n");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn 深いヴァリアントのパターンの網羅性の検査() {
    let d = scratch("pat");
    let p = d.join("pat.kel");
    let n = 3000;
    let src = format!(
        "let v = {}1{}\nlet f = v match {{ case {}x{} => x }}\n",
        "#A(".repeat(n),
        ")".repeat(n),
        "#A(".repeat(n),
        ")".repeat(n)
    );
    std::fs::write(&p, src).unwrap();
    let r = keleut(&["check", "--no-prelude", p.to_str().unwrap()]);
    assert_eq!(
        r.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&r.stderr)
    );
    assert!(String::from_utf8_lossy(&r.stdout).ends_with("f : Int32\n"));
    std::fs::remove_dir_all(&d).unwrap();
}

/// import 先を検索パスで探すことと、import 先を開けないときに終了コード 64 で終了することを確かめる。
#[test]
fn import_の検索パスと開けない_import_先() {
    let d = scratch("import");
    std::fs::create_dir_all(d.join("sp/std")).unwrap();
    std::fs::write(d.join("sp/std/list.kel"), "pub let x: Int32 = 1\n").unwrap();
    std::fs::write(d.join("m.kel"), "from \"std/list\" import x\nlet y = x\n").unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_keleut"))
            .args(args)
            .current_dir(&d)
            .output()
            .unwrap()
    };
    let r = run(&["check", "--import-path", "sp", "m.kel"]);
    assert_eq!(String::from_utf8_lossy(&r.stdout), "y : Int32\n");
    assert_eq!(r.status.code(), Some(0));
    let r = run(&["check", "m.kel"]);
    assert_eq!(
        String::from_utf8_lossy(&r.stdout),
        "! m.kel:1:1: import エラー: import 先が検索パスに見つかりません: std/list\n"
    );
    assert_eq!(r.status.code(), Some(1));
    std::fs::create_dir_all(d.join("dir.kel")).unwrap();
    std::fs::write(d.join("dd.kel"), "from \"./dir\" import x\n").unwrap();
    let r = run(&["check", "dd.kel"]);
    assert_eq!(
        String::from_utf8_lossy(&r.stderr),
        "keleut: ファイルを開けません: dir.kel: Is a directory\n"
    );
    assert_eq!(r.status.code(), Some(64));
    std::fs::remove_dir_all(&d).unwrap();
}
