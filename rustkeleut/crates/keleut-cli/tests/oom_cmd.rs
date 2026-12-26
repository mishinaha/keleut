//! `KELEUT_TEST_ALLOC_FAIL` で確保を失敗させ、`keleut run` がどう終了するかを確かめるテスト。
//!
//! 多くのテストは、`cancel` 節を持つハンドラの中で確保を失敗させる。
//! まず、標準エラーの `keleut: テスト: SITE の確保を失敗させました` の行で、狙った確保箇所で失敗したことを確かめる。
//! 続いて、`before` の行、`cancel` 節の出力(節の中で作ったリストの表示を含む)、
//! `実行時エラー: メモリ不足です` の行、終了コード 3 を確かめる。
//! これと違う結果を確かめるテスト(コンパイル中の確保の失敗、`keleut repl`、起動時のシェイプの登録、値スタックのチャンクの解放など)は、
//! それぞれの関数の説明に、確かめる結果を書く。
//! `--tier` を使うテストは、LLVM バックエンドを含むビルドでだけ実行する。

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// ハンドラの中で、末尾再帰の処理を続けるプログラム。
/// GC と、呼び出しの引数の配列の確保が、この処理の中で起きる。
/// フィールドを追加するレコードを行多相の関数に渡さないので、確保箇所 `rec_fields` の確保は起きない。
/// `cancel` 節はリストを作って表示する。
const LOOP: &str = r#"effect Res = { use: () => Unit }
effect Ask = { ask: (Int32) => Int32 }
let rec build(n: Int32, acc: List[Int32]): List[Int32] = if n == 0 then acc else build(n - 1, Cons(n, acc))
let rec len(l: List[Int32], k: Int32): Int32 = l match { case Nil => k case Cons(_, t) => len(t, k + 1) }
let rec work(i: Int32, s: Int32): Int32 = if i == 0 then s else {
  let r = { a = i, b = s };
  let r2 = {c = i extends r};
  work(i - 1, s + len(build(50, Nil), 0) + r2.c - r2.a + perform Ask.ask(1))
}
let main(): Int32 = run h { run a { work(20000, 0) } handle { case ask(x) => resume(x) } } handle { case use() => resume(()) case cancel => { echoln("cancel"); echoln(show(build(5, Nil))) } }
echoln("before")
echoln(show(main()))
"#;

/// ハンドラの中で、非末尾の再帰を深く続けるプログラム。
/// 値スタックのチャンクの確保と、行多相の関数がレコードのフィールドを置く領域の確保が、この再帰の中で起きる。
const DEEP: &str = r#"effect Res = { use: () => Unit }
let rec build(n: Int32, acc: List[Int32]): List[Int32] = if n == 0 then acc else build(n - 1, Cons(n, acc))
let ext[R](p: {extends R}, i: Int32): {c: Int32 extends R} = {c = i extends p}
let rec deep(n: Int32): Int32 = if n == 0 then 0 else {
  let r = ext({a = n}, n);
  1 + deep(n - 1) + r.c - r.a
}
let main(): Int32 = run h { deep(300000) } handle { case use() => resume(()) case cancel => { echoln("cancel"); echoln(show(build(5, Nil))) } }
echoln("before")
echoln(show(main()))
"#;

/// ハンドラの中で、`cancel` 節を持つ内側のハンドラを脱出で抜けることを繰り返すプログラム。
/// 内側のハンドラのフレームが脱出の状態ワードを退避するので、GC と GC の間に、退避した状態ワードの表が拡張される。
const PEND: &str = r#"effect Res = { use: () => Unit }
effect Fail = { fail: (Int32) => Never }
let rec build(n: Int32, acc: List[Int32]): List[Int32] = if n == 0 then acc else build(n - 1, Cons(n, acc))
let inner(x: Int32): Int32 @ {Fail} = run g { perform fail(x) } handle { case use() => resume(()) case cancel => () }
let attempt(x: Int32): Int32 = inner(x) handle { case fail(v) => v }
let rec rounds(k: Int32, a: Int32): Int32 = if k == 0 then a else rounds(k - 1, (a + attempt(k)) % 1000003)
let main(): Int32 = run h { rounds(200000, 0) } handle { case use() => resume(()) case cancel => { echoln("cancel"); echoln(show(build(5, Nil))) } }
echoln("before")
echoln(show(main()))
"#;

/// `DEEP` の `cancel` 節に、16,000 段の非末尾の再帰を追加したプログラムを返す。
///
/// `cancel` 節のフレームは、ハンドラのフレームの次から始まり、1 つ目のチャンクの終わりを越えて、2 つ目のチャンクに入る。
/// `exec:chunk:hard:2` では、このとき 2 つ目のチャンクの確保がすでに失敗しているので、2 つ目のチャンクには値スタックの予備チャンクを使うしかない。
/// 段数は、予備チャンクを使わなければ失敗する 11,000 段と、予備チャンクを使えば実行できる 21,796 段の間から選んだ。
fn deep_spare() -> String {
    let s = DEEP
        .replace(
            r#"echoln(show(build(5, Nil))) } }"#,
            r#"echoln(show(build(5, Nil))); echoln(show(down(16000))) } }"#,
        )
        .replace(
            "let rec deep",
            "let rec down(n: Int32): Int32 = if n == 0 then 0 else 1 + down(n - 1)\nlet rec deep",
        );
    assert_eq!(s.matches("down(").count(), 3);
    s
}

/// `LOOP` の `cancel` 節に、それまで呼んでいない関数を長く実行する処理を追加したプログラムを返す。
/// `--tier threshold=N` では、`cancel` 節を実行している間もコンパイルスレッドがコンパイルを続ける。
#[cfg(feature = "llvm")]
fn slow_cancel() -> String {
    let s = LOOP
        .replace(
            r#"echoln(show(build(5, Nil))) } }"#,
            r#"echoln(show(build(5, Nil))); echoln(show(slow(3000000, 0))) } }"#,
        )
        .replace(
            "let rec work",
            "let rec slow(i: Int32, s: Int32): Int32 = if i == 0 then s else slow(i - 1, s + i % 7)\nlet rec work",
        );
    assert_eq!(s.matches("slow(").count(), 3);
    s
}

/// `LOOP` の `cancel` 節を、確保の少ない節に置き換えたプログラムを返す。
fn light() -> String {
    let s = LOOP.replace(
        r#"case cancel => { echoln("cancel"); echoln(show(build(5, Nil))) }"#,
        r#"case cancel => echoln("cancel")"#,
    );
    assert_ne!(s, LOOP);
    s
}

/// `cancel` 節まで実行したときの標準出力。
const CANCELLED: &str = "before\ncancel\n[1, 2, 3, 4, 5]\n";
/// `light()` のプログラムを `cancel` 節まで実行したときの標準出力。
const CANCELLED_LIGHT: &str = "before\ncancel\n";

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("keleut-oom-cmd-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// `src` を書いた `.kel` を、`KELEUT_TEST_ALLOC_FAIL=spec` を設定して `keleut run` で実行する。
fn run(tag: &str, src: &str, spec: &str, backend: &[&str], envs: &[(&str, &str)]) -> Output {
    let d = scratch(tag);
    let f = d.join("p.kel");
    std::fs::write(&f, src).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_keleut"));
    c.arg("run")
        .args(backend)
        .arg(&f)
        .env_remove("KELEUT_JIT_STATS")
        .env_remove("KELEUT_GC_STATS")
        .env("KELEUT_TEST_ALLOC_FAIL", spec)
        .stdin(Stdio::null());
    for (k, v) in envs {
        c.env(k, v);
    }
    let r = c.output().unwrap();
    std::fs::remove_dir_all(&d).unwrap();
    r
}

fn test_line(site: &str) -> String {
    format!("keleut: テスト: {site} の確保を失敗させました\n")
}

fn describe(r: &Output) -> String {
    format!(
        "終了コード {:?}\n標準出力:\n{}\n標準エラー:\n{}",
        r.status.code(),
        String::from_utf8_lossy(&r.stdout),
        String::from_utf8_lossy(&r.stderr)
    )
}

/// 狙った確保箇所 `site` で確保が失敗した後に `cancel` 節が実行され、メモリ不足の実行時エラーとして終了コード 3 で終了することを確かめる。
fn expect_cancelled(tag: &str, src: &str, spec: &str, site: &str, backend: &[&str]) {
    expect_out(tag, src, spec, site, backend, CANCELLED);
}

fn expect_out(tag: &str, src: &str, spec: &str, site: &str, backend: &[&str], out: &str) {
    let r = run(tag, src, spec, backend, &[]);
    let want_err = format!("{}実行時エラー: メモリ不足です\n", test_line(site));
    assert!(
        r.status.code() == Some(3) && r.stdout == out.as_bytes() && r.stderr == want_err.as_bytes(),
        "{spec} {backend:?}: {}",
        describe(&r)
    );
}

const INTERP: &[&str] = &["--backend", "interp"];
#[cfg(feature = "llvm")]
const JIT_ONLY: &[&str] = &["--tier", "jit-only"];

/// `SKIP` を 6 にして、GC の中の 7 回目の確保を失敗させる。
/// 最初の 6 回の確保は失敗しても GC を続けられるが、7 回目の確保が失敗すると、GC はマークを中断する。
#[test]
fn 回収の中の確保の一度の失敗で_cancel_節が走る_interp() {
    expect_cancelled(
        "collect-soft-i",
        LOOP,
        "exec:collect:soft:6",
        "collect",
        INTERP,
    );
}

#[cfg(feature = "llvm")]
#[test]
fn 回収の中の確保の一度の失敗で_cancel_節が走る_jit() {
    expect_cancelled(
        "collect-soft-j",
        LOOP,
        "exec:collect:soft:6",
        "collect",
        JIT_ONLY,
    );
}

/// マークを中断し、付けたマークを消し、スイープをせずにメモリ不足を返す経路を通す。
/// `cancel` 節には確保の少ない節を使う。
#[test]
fn 回収の中の確保がすべて失敗しても_cancel_節が走る_interp() {
    expect_out(
        "collect-hard-i",
        &light(),
        "exec:collect:hard:0",
        "collect",
        INTERP,
        CANCELLED_LIGHT,
    );
}

#[cfg(feature = "llvm")]
#[test]
fn 回収の中の確保がすべて失敗しても_cancel_節が走る_jit() {
    expect_out(
        "collect-hard-j",
        &light(),
        "exec:collect:hard:0",
        "collect",
        JIT_ONLY,
        CANCELLED_LIGHT,
    );
}

#[test]
fn レコードの欄の確保の失敗で_cancel_節が走る_interp() {
    expect_cancelled(
        "rec-i",
        DEEP,
        "exec:rec_fields:soft:3",
        "rec_fields",
        INTERP,
    );
}

#[cfg(feature = "llvm")]
#[test]
fn レコードの欄の確保の失敗で_cancel_節が走る_jit() {
    expect_cancelled(
        "rec-j",
        DEEP,
        "exec:rec_fields:soft:3",
        "rec_fields",
        JIT_ONLY,
    );
}

#[test]
fn 呼び出しの引数の確保の失敗で_cancel_節が走る_interp() {
    expect_cancelled("args-i", LOOP, "exec:call_args:soft:0", "call_args", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 呼び出しの引数の確保の失敗で_cancel_節が走る_jit() {
    expect_cancelled(
        "args-j",
        LOOP,
        "exec:call_args:soft:0",
        "call_args",
        JIT_ONLY,
    );
}

#[test]
fn 値のスタックの塊の確保の失敗で_cancel_節が走る_interp() {
    expect_cancelled("chunk-soft-i", DEEP, "exec:chunk:soft:2", "chunk", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 値のスタックの塊の確保の失敗で_cancel_節が走る_jit() {
    expect_cancelled("chunk-soft-j", DEEP, "exec:chunk:soft:2", "chunk", JIT_ONLY);
}

/// 2 つ目以降のチャンクの確保がすべて失敗しても、`cancel` 節は値スタックの予備チャンクにフレームを置いて実行される。
/// `hard` はグローバルアロケータの予備領域を使わないので、`cancel` 節が 2 つ目のチャンクとして使えるのは予備チャンクだけである([`deep_spare`])。
#[test]
fn 値のスタックの塊がすべて失敗しても予備の塊で_cancel_節が走る_interp() {
    expect_out(
        "chunk-hard-i",
        &deep_spare(),
        "exec:chunk:hard:2",
        "chunk",
        INTERP,
        "before\ncancel\n[1, 2, 3, 4, 5]\n16000\n",
    );
}

#[cfg(feature = "llvm")]
#[test]
fn 値のスタックの塊がすべて失敗しても予備の塊で_cancel_節が走る_jit() {
    expect_out(
        "chunk-hard-j",
        &deep_spare(),
        "exec:chunk:hard:2",
        "chunk",
        JIT_ONLY,
        "before\ncancel\n[1, 2, 3, 4, 5]\n16000\n",
    );
}

/// 退避した状態ワードの表を拡張する確保がすべて失敗しても、メモリ不足の状態ワードの退避は表を拡張しないので、`cancel` 節が実行される。
#[test]
fn 退避した状態語の表を広げられなくても_cancel_節が走る_interp() {
    expect_cancelled("pending-i", PEND, "exec:pending:hard:0", "pending", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 退避した状態語の表を広げられなくても_cancel_節が走る_jit() {
    expect_cancelled(
        "pending-j",
        PEND,
        "exec:pending:hard:0",
        "pending",
        JIT_ONLY,
    );
}

/// コンパイル中の確保が失敗すると、その関数のコンパイル結果を捨てて以後のコンパイルをやめ、プログラムはインタプリタで実行を続ける。
#[cfg(feature = "llvm")]
#[test]
fn 翻訳の確保の失敗のあとはインタプリタで走り続ける() {
    let r = run(
        "jit-soft",
        LOOP,
        "jit:jit:soft:0",
        JIT_ONLY,
        &[("KELEUT_JIT_STATS", "1")],
    );
    let err = String::from_utf8_lossy(&r.stderr);
    assert!(
        r.status.code() == Some(0)
            && r.stdout == b"before\n1020000\n"
            && err.starts_with(&test_line("jit"))
            && err.contains("コンパイルした関数 0、"),
        "{}",
        describe(&r)
    );
}

/// コンパイル中の確保が失敗して予備領域を使っても、予備領域は確保し直されるので、
/// その後に実行スレッドの確保が失敗しても `cancel` 節が実行される。
#[cfg(feature = "llvm")]
#[test]
fn 翻訳の確保の失敗のあとも予備が取り直されて_cancel_節が走る() {
    let r = run(
        "jit-args",
        LOOP,
        "jit:jit:soft:0,exec:call_args:soft:0",
        JIT_ONLY,
        &[],
    );
    let want_err = format!(
        "{}{}実行時エラー: メモリ不足です\n",
        test_line("jit"),
        test_line("call_args")
    );
    assert!(
        r.status.code() == Some(3)
            && r.stdout == CANCELLED.as_bytes()
            && r.stderr == want_err.as_bytes(),
        "{}",
        describe(&r)
    );
}

/// 実行スレッドがグローバルアロケータの予備領域を使った後に、コンパイルスレッドの確保が失敗しても、プロセスは異常終了しない。
/// コンパイルスレッドは、予備領域を確保し直してから確保をやり直し、以後のコンパイルをやめる。
/// `--tier threshold=1` では、`cancel` 節を実行している間もコンパイルが続く([`slow_cancel`])。
#[cfg(feature = "llvm")]
#[test]
fn 実行の役割が予備を使った後の翻訳の確保の失敗でも_cancel_節が走る() {
    let r = run(
        "jit-after-exec",
        &slow_cancel(),
        "jit:jit:soft:200,exec:call_args:soft:0",
        &["--tier", "threshold=1"],
        &[],
    );
    let err = String::from_utf8_lossy(&r.stderr);
    assert!(
        r.status.code() == Some(3)
            && r.stdout == b"before\ncancel\n[1, 2, 3, 4, 5]\n8999997\n"
            && err.contains(&test_line("call_args"))
            && err.contains(&test_line("jit"))
            && err.ends_with("実行時エラー: メモリ不足です\n")
            && err.lines().count() == 3,
        "{}",
        describe(&r)
    );
}

/// `KELEUT_TEST_ALLOC_FAIL=spec` を設定した `keleut repl` に、`input` を標準入力として読ませる。
fn repl(input: &str, spec: &str) -> Output {
    use std::io::Write;
    let mut c = Command::new(env!("CARGO_BIN_EXE_keleut"))
        .arg("repl")
        .env_remove("KELEUT_REPL_STATS")
        .env_remove("KELEUT_GC_STATS")
        .env("KELEUT_TEST_ALLOC_FAIL", spec)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    c.wait_with_output().unwrap()
}

/// ヒープの確保の関数(`Rt::alloc`)を通らない確保が予備領域を使うと、実行スレッドのフラグが立つ。
/// `keleut repl` は、入力の単位を実行する前にこのフラグを下ろし、その入力をメモリ不足の実行時エラーとして報告する。
/// フラグは次の入力まで残らないので、次の入力は関数を定義でき、セッションは続く。
/// フラグが残っていれば、次の入力で表を拡張する確保が失敗する。
/// 失敗させる確保は、プレリュードの後、1 つ目の入力を実行する前に起きる。
#[test]
fn repl_で予備を使った入力だけがメモリの不足になり次の入力は続く() {
    let r = repl(
        "let a = 1\nlet f(x: Int32): Int32 = x\nf(2)\n",
        "exec:call_args:soft:0",
    );
    assert!(
        r.status.code() == Some(0)
            && r.stdout
                == "実行時エラー: メモリ不足です\nf : (Int32) => Int32 = <fn>\n_ : Int32 = 2\n"
                    .as_bytes()
            && r.stderr == test_line("call_args").as_bytes(),
        "{}",
        describe(&r)
    );
}

/// 関数 `name` の定義を返す。この関数は、ラベル `a` と `b0`〜`b6` のフィールドを 2 つずつ重ねる拡張を 300 段続ける。
///
/// 段 i のレコードは 2i + 1 個のフィールドを持ち、どの段のシェイプも新しい。
/// シェイプ表に入るラベルの合計は段数の 2 乗に比例して増えるので、連鎖の途中でシェイプ表を何度も拡張する。
fn shape_chain(name: &str, a: &str, b: &str) -> String {
    let mut s = format!("let {name}(): Int32 = {{\n  let s0 = {{{a} = 0}}\n");
    for i in 1..=300 {
        s.push_str(&format!(
            "  let s{i} = {{{a} = {i}, {b}{} = 1 extends s{}}}\n",
            i % 7,
            i - 1
        ));
    }
    s.push_str(&format!("  s300.{a}\n}}\n"));
    s
}

/// ハンドラの中で [`shape_chain`] の連鎖を実行するプログラムを返す。
///
/// `cancel_builds` が真なら、`cancel` 節でも、ラベルだけが違う同じ長さの連鎖を実行し、シェイプ表をさらに拡張させる。
fn shape_prog(cancel_builds: bool) -> String {
    let mut s = String::from("effect Res = { use: () => Unit }\n");
    s.push_str(&shape_chain("f", "a", "b"));
    let clause = if cancel_builds {
        s.push_str(&shape_chain("g", "x", "y"));
        r#"{ echoln("cancel"); echoln(show(g())) }"#
    } else {
        r#"echoln("cancel")"#
    };
    s.push_str(&format!(
        "let main(): Int32 = run h {{ f() }} handle {{ case use() => resume(()) case cancel => {clause} }}\n"
    ));
    s.push_str("echoln(\"before\")\necholn(show(main()))\n");
    s
}

/// シェイプ表の確保を `exec:shape:hard:SKIP` で失敗させ、起動後の最初の拡張で失敗した実行の結果を返す。
///
/// 起動時の登録(プレリュードとプログラムのシェイプの登録)も、確保箇所 `shape` でシェイプ表を確保し、拡張する。
/// そこで、`SKIP` で起動時の確保の回数だけ飛ばす。
/// この回数はプレリュードとプログラムのシェイプの個数で変わるので、`SKIP` を 0 から増やし、プログラムが `before` を書く最初の値を選ぶ。
/// それより小さい `SKIP` では、どれも起動時の登録で失敗する。
/// 起動時の登録で失敗した実行が、標準出力に何も書かず、初期化の開始時の実行時エラー(メモリ不足)として終了コード 3 で終了することも確かめる。
fn shape_first_runtime_failure(tag: &str, src: &str, backend: &[&str]) -> Output {
    let start_err = format!("{}実行時エラー: メモリ不足です\n", test_line("shape"));
    for skip in 0..200 {
        let spec = format!("exec:shape:hard:{skip}");
        let r = run(tag, src, &spec, backend, &[]);
        if !r.stdout.is_empty() {
            assert!(skip > 0, "{spec} {backend:?}: {}", describe(&r));
            return r;
        }
        assert!(
            r.status.code() == Some(3) && r.stderr == start_err.as_bytes(),
            "{spec} {backend:?}: {}",
            describe(&r)
        );
    }
    panic!("{backend:?}: 起動時の登録の後にシェイプ表を拡張する確保に当たらない");
}

/// シェイプ表を拡張できなくても `cancel` 節が実行され、メモリ不足の実行時エラーとして終了コード 3 で終了することを確かめる。
fn expect_shape_light(tag: &str, backend: &[&str]) {
    let r = shape_first_runtime_failure(tag, &shape_prog(false), backend);
    let want_err = format!("{}実行時エラー: メモリ不足です\n", test_line("shape"));
    assert!(
        r.status.code() == Some(3)
            && r.stdout == CANCELLED_LIGHT.as_bytes()
            && r.stderr == want_err.as_bytes(),
        "{backend:?}: {}",
        describe(&r)
    );
}

/// `cancel` 節の中でレコードにフィールドを追加するときにもシェイプ表を拡張できなければ、`cancel` 節からの脱出として抑制の記録を書き、
/// 巻き戻しを続けて、メモリ不足の実行時エラーとして終了コード 3 で終了することを確かめる。
fn expect_shape_in_cancel(tag: &str, backend: &[&str]) {
    let r = shape_first_runtime_failure(tag, &shape_prog(true), backend);
    let want_err = format!(
        "{}cancel 節で例外が抑制されました: メモリ不足です\n実行時エラー: メモリ不足です\n",
        test_line("shape")
    );
    assert!(
        r.status.code() == Some(3)
            && r.stdout == CANCELLED_LIGHT.as_bytes()
            && r.stderr == want_err.as_bytes(),
        "{backend:?}: {}",
        describe(&r)
    );
}

#[test]
fn 形の表を広げられなくても_cancel_節が走る_interp() {
    expect_shape_light("shape-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 形の表を広げられなくても_cancel_節が走る_jit() {
    expect_shape_light("shape-j", JIT_ONLY);
}

#[test]
fn cancel_節の中でも形の表を広げられなければ打ち切りを記録して巻き戻しを続ける_interp() {
    expect_shape_in_cancel("shape-cancel-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn cancel_節の中でも形の表を広げられなければ打ち切りを記録して巻き戻しを続ける_jit() {
    expect_shape_in_cancel("shape-cancel-j", JIT_ONLY);
}

/// `keleut repl` の起動時と `:reset` の後のシェイプの登録がメモリ不足になれば、
/// `keleut run` と同じく、初期化の開始時の実行時エラー(メモリ不足)として終了コード 3 で終了する。
#[test]
fn repl_の起動と_reset_の形の登録の失敗はメモリ不足の_3_で終わる() {
    let want_err = format!("{}実行時エラー: メモリ不足です\n", test_line("shape"));
    // `SKIP` が 0 なら起動時の最初のシェイプ表の確保、1 なら `:reset` の後の最初のシェイプ表の確保が失敗する。
    for (skip, want_out) in [(0, ""), (1, "_ : Int32 = 2\n")] {
        let r = repl("1 + 1\n:reset\n2 + 2\n", &format!("exec:shape:hard:{skip}"));
        assert!(
            r.status.code() == Some(3)
                && r.stdout == want_out.as_bytes()
                && r.stderr == want_err.as_bytes(),
            "SKIP {skip}: {}",
            describe(&r)
        );
    }
}

/// `keleut repl` で入力のシェイプをシェイプ表に登録できなければ、その入力だけがメモリ不足になり、セッションは続く。
/// シェイプ表はほかの表より先に拡張するので、失敗した入力のためにグローバルの表は拡張していない。
/// 起動時にシェイプ表が行う確保の回数はプレリュードで変わるので、`SKIP` を 0 から増やし、
/// 起動に成功して 1 つ目の入力 `let x = 3` が受理される最初の値を選ぶ。
/// その値では、新しいシェイプを使う 2 つ目の入力で確保が失敗する。
#[test]
fn repl_で形の表を広げられない入力だけがメモリの不足になり次の入力は続く() {
    let input = "let x = 3\nlet r = {qq = x, rr = x}\nx + 1\n{qq = 5, rr = 6}\n";
    let want_out = "x : Int32 = 3\n実行時エラー: メモリ不足です\n_ : Int32 = 4\n_ : {qq: Int32, rr: Int32} = {qq = 5, rr = 6}\n";
    for skip in 0..50 {
        let r = repl(input, &format!("exec:shape:soft:{skip}"));
        if r.stdout.starts_with(b"x : Int32 = 3\n") {
            assert!(
                r.status.code() == Some(0)
                    && r.stdout == want_out.as_bytes()
                    && r.stderr == test_line("shape").as_bytes(),
                "SKIP {skip}: {}",
                describe(&r)
            );
            return;
        }
    }
    panic!("入力のシェイプを入れる確保に当たらない");
}

// ---- 値スタックのチャンクの解放と注入 ----

/// 3 段のハンドラ(`inner`、`mid`、`outer`)の中で、`mid` の分類 G の操作節が継続をキャプチャするプログラムを返す。
///
/// `mid` の分類 G の操作節は、長さ 1,000,000 のリストを作って GC を起こしてから、値を作らずに `resume` する。
/// GC は、キャプチャした継続のフレームが使っていた値スタックのチャンクを解放する。
/// 継続は `deep` の `depth` 段のフレーム(1 段 12 ワード)と `inner` のハンドラからなる。
/// `depth` が 300,000 なら約 360 万ワードで、`CHUNK_WORDS`(131,072 ワード)のチャンク 27 個ほどになり、4 チャンク(524,288 ワード)を十分に超える。
/// GC は、生きているフレームのうち最も上のものを含むチャンクと、その次の 1 つだけを残す。
/// そのため、通常の `resume` は、継続を配置し直すチャンクのうち、足りない分を新しく確保しなければならない。
/// `depth` が約 21,900 段(約 2 チャンク)以上のときに確保箇所 `resume` の確保を失敗させると、通常の `resume` は必要なチャンクを確保できない。
///
/// `inner` の `cancel` 節は、48 個の値を生存させたまま `echoln` を呼ぶ。
/// 節のフレーム(55 ワード)は、コピーチャンク(継続が持つフレームのコピーの領域を、そのままつないだチャンク)の上端の空きに収まらず、次のチャンクに置かれる。
/// 上端の空きは 8 ワードで、`inner` の本体のフレームの分である。
fn inj(depth: u32) -> String {
    inj_clause(depth, "1 + resume(0 * len(build(1000000, Nil), 0))")
}

/// [`inj`] のプログラムの、`mid` の操作節の本体を `clause` にしたプログラムを返す。
fn inj_clause(depth: u32, clause: &str) -> String {
    let lets: Vec<String> = (1..=48).map(|i| format!("let x{i} = k({i})")).collect();
    let sum: Vec<String> = (1..=48).map(|i| format!("x{i}")).collect();
    format!(
        r#"effect Op = {{ op: () => Int32 }}
effect Res = {{ use: () => Unit }}
let rec build(n: Int32, acc: List[Int32]): List[Int32] = if n == 0 then acc else build(n - 1, Cons(n, acc))
let rec len(l: List[Int32], k: Int32): Int32 = l match {{ case Nil => k case Cons(_, t) => len(t, k + 1) }}
let k(i: Int32): Int32 = i * 1
let inner(): Int32 = run h {{ perform op() }} handle {{ case use() => resume(()) case cancel => {{ {}; echoln("inner cancel"); echoln(show({})) }} }}
let rec deep(n: Int32): Int32 = if n == 0 then inner() else 1 + deep(n - 1)
let mid(): Int32 = deep({depth}) handle {{ case op() => {clause} case cancel => echoln("own cancel") }}
let outer(): Int32 = run h {{ mid() }} handle {{ case use() => resume(()) case cancel => echoln("outer cancel") }}
echoln("before")
echoln(show(outer()))
"#,
        lets.join("; "),
        sum.join(" + ")
    )
}

/// [`inj`] の 3 つの `cancel` 節がすべて実行されたときの標準出力。1176 は 1 から 48 までの和である。
const INJ_CANCELLED: &str = "before\ninner cancel\n1176\nown cancel\nouter cancel\n";

/// 通常の `resume` が継続を配置し直すチャンク(確保箇所 `resume`)を 1 つも確保できなくても、
/// 注入は継続のコピーをチャンクのまま値スタックにつなぐので、新しいチャンクを確保しない。
/// そのため、継続の中の `cancel` 節から順に、3 つの `cancel` 節がすべて実行されることを確かめる。
/// 注入が新しいチャンクを確保する実装では、注入も失敗し、`inner cancel` と `own cancel` の行が出力されない。
fn expect_inj_resume(tag: &str, backend: &[&str]) {
    expect_out(
        tag,
        &inj(300_000),
        "exec:resume:hard:0",
        "resume",
        backend,
        INJ_CANCELLED,
    );
}

#[test]
fn 継続を置き直す塊を取れなくても注入で継続の中の_cancel_節が走る_interp() {
    expect_inj_resume("inj-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 継続を置き直す塊を取れなくても注入で継続の中の_cancel_節が走る_jit() {
    expect_inj_resume("inj-j", JIT_ONLY);
}

#[test]
fn 継続を置き直す塊を取れなくても注入で継続の中の_cancel_節が走る_gc_stress() {
    expect_inj_resume("inj-g", &["--backend", "interp", "--gc-stress"]);
}

/// [`inj`] の `mid` の操作節を、末尾位置の `resume` と末尾位置にない `resume` を 1 つずつ持つ節にしたプログラムを返す。
///
/// 節は `if len(build(1000000, Nil), 0) > T then resume(0) else 1 + resume(0)` で、分類は G である。
/// `tail` が真なら `T` を 0 にして、実行時に末尾位置の `resume` の枝を通す。
/// 偽なら `T` を 2,000,000 にして、末尾位置にない `resume` の枝を通す。
/// どちらの枝でも、条件の式がリストを作って GC を起こしてから再開する。
fn inj_branch(tail: bool) -> String {
    let t = if tail { 0 } else { 2_000_000 };
    inj_clause(
        300_000,
        &format!("if len(build(1000000, Nil), 0) > {t} then resume(0) else 1 + resume(0)"),
    )
}

/// [`inj_branch`] のプログラムで、`resume` が継続を配置し直すチャンクを確保できなければ、
/// 通る枝が末尾位置でも末尾位置になくても、継続の中の `cancel` 節から順に 3 つの `cancel` 節がすべて実行されることを確かめる。
///
/// 末尾位置の枝では、節を呼んだハンドラのフレームは、再開の前に自分を置き換えてもうない。
/// 配置に失敗した `resume` 自身が継続にメモリ不足を注入しなければ、`inner cancel` と `own cancel` の行が出力されない。
fn expect_branch(tag: &str, tail: bool, specs: &[&str], backend: &[&str]) {
    let src = inj_branch(tail);
    for spec in specs {
        expect_out(tag, &src, spec, "resume", backend, INJ_CANCELLED);
    }
}

/// 1 つ目のチャンクを確保できない場合と、チャンクを 1 つか 2 つ追加した後で確保できない場合。
const BRANCH_HARD: &[&str] = &[
    "exec:resume:hard:0",
    "exec:resume:hard:1",
    "exec:resume:hard:2",
];
/// [`BRANCH_HARD`] の両端。
const BRANCH_HARD_ENDS: &[&str] = &["exec:resume:hard:0", "exec:resume:hard:2"];
/// 1 回だけ失敗させる場合。グローバルアロケータが予備領域を解放してやり直す経路を通る。
const BRANCH_SOFT: &[&str] = &["exec:resume:soft:0", "exec:resume:soft:1"];

#[test]
fn 末尾の_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_interp() {
    expect_branch("br-t-i", true, BRANCH_HARD, INTERP);
}

#[test]
fn 末尾でない_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_interp() {
    expect_branch("br-n-i", false, BRANCH_HARD, INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 末尾の_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_jit() {
    expect_branch("br-t-j", true, BRANCH_HARD_ENDS, JIT_ONLY);
}

#[cfg(feature = "llvm")]
#[test]
fn 末尾でない_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_jit() {
    expect_branch("br-n-j", false, BRANCH_HARD_ENDS, JIT_ONLY);
}

#[cfg(feature = "llvm")]
#[test]
fn 末尾の_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_threshold() {
    expect_branch("br-t-t", true, BRANCH_HARD_ENDS, &["--tier", "threshold=1"]);
}

#[cfg(feature = "llvm")]
#[test]
fn 末尾でない_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_threshold() {
    expect_branch(
        "br-n-t",
        false,
        BRANCH_HARD_ENDS,
        &["--tier", "threshold=1"],
    );
}

#[test]
fn 末尾の_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_gc_stress() {
    expect_branch(
        "br-t-g",
        true,
        BRANCH_HARD_ENDS,
        &["--backend", "interp", "--gc-stress"],
    );
}

#[test]
fn 末尾でない_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_gc_stress() {
    expect_branch(
        "br-n-g",
        false,
        BRANCH_HARD_ENDS,
        &["--backend", "interp", "--gc-stress"],
    );
}

#[test]
fn 末尾の_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_no_yield_prune() {
    expect_branch(
        "br-t-p",
        true,
        BRANCH_HARD_ENDS,
        &["--backend", "interp", "--no-yield-prune"],
    );
}

#[test]
fn 末尾でない_resume_が継続を置き直せなくても継続の中の_cancel_節が走る_no_yield_prune() {
    expect_branch(
        "br-n-p",
        false,
        BRANCH_HARD_ENDS,
        &["--backend", "interp", "--no-yield-prune"],
    );
}

#[test]
fn 末尾の_resume_が一度だけ塊を取れなくても継続の中の_cancel_節が走る_interp() {
    expect_branch("br-t-si", true, BRANCH_SOFT, INTERP);
}

#[test]
fn 末尾でない_resume_が一度だけ塊を取れなくても継続の中の_cancel_節が走る_interp() {
    expect_branch("br-n-si", false, BRANCH_SOFT, INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 末尾の_resume_が一度だけ塊を取れなくても継続の中の_cancel_節が走る_jit() {
    expect_branch("br-t-sj", true, BRANCH_SOFT, JIT_ONLY);
}

#[cfg(feature = "llvm")]
#[test]
fn 末尾でない_resume_が一度だけ塊を取れなくても継続の中の_cancel_節が走る_jit() {
    expect_branch("br-n-sj", false, BRANCH_SOFT, JIT_ONLY);
}

/// [`inj_branch`] のプログラムで、`exec:resume:hard:SKIP` が確保を失敗させる最大の `SKIP` を探し、
/// その `SKIP` でも 3 つの `cancel` 節がすべて実行されることを確かめる。
///
/// 最大の `SKIP` では、継続を配置し直すチャンクのうち最後の 1 つだけを確保できない。
/// 再開が確保するチャンクの数は GC の時期で変わるので、`SKIP` を定数にせずに探す。
/// `hard` は `SKIP` 回目より後の確保をすべて失敗させるので、確保が失敗するかどうかは `SKIP` に対して単調であり、2 分探索で探せる。
/// 探す範囲は 0 から 64 までで、64 でも失敗するならテストを失敗させる。
fn expect_branch_last(tag: &str, tail: bool, backend: &[&str]) {
    let src = inj_branch(tail);
    let line = test_line("resume");
    let at = |skip: u32| run(tag, &src, &format!("exec:resume:hard:{skip}"), backend, &[]);
    let fails = |r: &Output| r.stderr.starts_with(line.as_bytes());
    let mut last = at(0);
    assert!(fails(&last), "SKIP 0: {}", describe(&last));
    let top = at(64);
    assert!(!fails(&top), "SKIP 64: {}", describe(&top));
    let (mut lo, mut hi) = (0, 64);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        let r = at(mid);
        if fails(&r) {
            lo = mid;
            last = r;
        } else {
            hi = mid;
        }
    }
    let want_err = format!("{line}実行時エラー: メモリ不足です\n");
    assert!(
        last.status.code() == Some(3)
            && last.stdout == INJ_CANCELLED.as_bytes()
            && last.stderr == want_err.as_bytes(),
        "SKIP {lo} {backend:?}: {}",
        describe(&last)
    );
}

#[test]
fn 末尾の_resume_が最後の塊だけ取れなくても継続の中の_cancel_節が走る_interp() {
    expect_branch_last("br-t-li", true, INTERP);
}

#[test]
fn 末尾でない_resume_が最後の塊だけ取れなくても継続の中の_cancel_節が走る_interp() {
    expect_branch_last("br-n-li", false, INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 末尾の_resume_が最後の塊だけ取れなくても継続の中の_cancel_節が走る_jit() {
    expect_branch_last("br-t-lj", true, JIT_ONLY);
}

#[cfg(feature = "llvm")]
#[test]
fn 末尾でない_resume_が最後の塊だけ取れなくても継続の中の_cancel_節が走る_jit() {
    expect_branch_last("br-n-lj", false, JIT_ONLY);
}

/// `resume` がどれも末尾位置にある節(分類 T)は継続を作らないので、確保箇所 `resume` の確保は起きない。
/// `exec:resume:hard:0` を指定しても、確保を失敗させた行は出力されず、プログラムは正常に終わる。
fn expect_all_tail(tag: &str, backend: &[&str]) {
    let src = inj_clause(
        300_000,
        "if len(build(1000000, Nil), 0) > 0 then resume(0) else resume(1)",
    );
    let r = run(tag, &src, "exec:resume:hard:0", backend, &[]);
    assert!(
        r.status.code() == Some(0) && r.stdout == b"before\n300000\n" && r.stderr.is_empty(),
        "{backend:?}: {}",
        describe(&r)
    );
}

#[test]
fn resume_がどれも末尾にある節は継続を置き直す確保をしない_interp() {
    expect_all_tail("br-all-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn resume_がどれも末尾にある節は継続を置き直す確保をしない_jit() {
    expect_all_tail("br-all-j", JIT_ONLY);
}

/// `cont_make` が継続のコピーを確保できなければ、キャプチャする区間の最上段から、メモリ不足で巻き戻す。
/// `--tier jit-only` では、JIT のフレームのエフェクト命令が、区間の最下段の結果をフレームヘッダの再開点に返し直す経路を通る。
/// `soft` では、予備領域を解放してやり直した確保が成功するので、`hard` でコピーの確保をすべて失敗させる。
#[cfg(feature = "llvm")]
#[test]
fn 継続の写しを取れなければ取り出した区間から巻き戻す_jit() {
    expect_out(
        "cont-j",
        &inj(1000),
        "exec:cont:hard:0",
        "cont",
        JIT_ONLY,
        INJ_CANCELLED,
    );
}

#[test]
fn 継続の写しを取れなければ取り出した区間から巻き戻す_interp() {
    expect_out(
        "cont-i",
        &inj(1000),
        "exec:cont:hard:0",
        "cont",
        INTERP,
        INJ_CANCELLED,
    );
}

/// 深さ 3,000,000 の再帰から戻った後に、長さ 7,000,000 のリストを 2 回作るプログラム。
///
/// 再帰で確保したチャンクを解放すれば、メモリの最大使用量は、再帰の分とリストの分の大きいほうに近くなる。
/// 解放しなければ、2 つの和に近くなる。
/// リストの長さは、2 つの分が同じ程度(どちらも約 300 MB)になるように選んだ。
const CHUNKS: &str = r#"let rec deep(n: Int32): Int32 = if n == 0 then 0 else 1 + deep(n - 1)
let rec build(n: Int32, acc: List[Int32]): List[Int32] = if n == 0 then acc else build(n - 1, Cons(n, acc))
let rec len(l: List[Int32], k: Int32): Int32 = l match { case Nil => k case Cons(_, t) => len(t, k + 1) }
let rec rounds(r: Int32, k: Int32): Int32 = if r == 0 then k else rounds(r - 1, k + len(build(7000000, Nil), 0))
let a = deep(3000000)
let b = rounds(2, 0)
echoln(show(a + b))
"#;

/// 深い再帰で確保した値スタックのチャンクを GC の後に解放するので、その後にリストを作っても `ulimit -v` の上限に収まる。
///
/// 上限は、LLVM バックエンドを含むビルドでは 720,000 KiB、含まないビルド(`--no-default-features`)では 500,000 KiB にする。
/// LLVM バックエンドを含むビルドは、LLVM の共有ライブラリを読み込む分だけ仮想メモリを多く使うからである。
/// 実測では、このプログラムを実行できる上限の最小値は次の表のとおりである。
/// どちらの上限も、チャンクを解放する実装の最小値と、解放しない実装の最小値の間にある。
///
/// | ビルド | チャンクを解放する実装 | チャンクを解放しない実装 |
/// | --- | --- | --- |
/// | LLVM バックエンドを含むリリースビルド | 約 583,000 KiB | 約 863,000 KiB |
/// | LLVM バックエンドを含むデバッグビルド(テストで使うビルド) | 約 592,000 KiB | 測っていない |
/// | LLVM バックエンドを含まないリリースビルド | 約 372,000 KiB | 約 653,000 KiB |
/// | LLVM バックエンドを含まないデバッグビルド(テストで使うビルド) | 約 379,000 KiB | 約 661,000 KiB |
///
/// これらの値はマシンとアロケータで変動するので、cram のテストにはしない。
#[test]
fn 深い再帰の後の回収で塊を返し仮想メモリの上限に収まる() {
    let d = scratch("chunks-ulimit");
    std::fs::write(d.join("p.kel"), CHUNKS).unwrap();
    let r = Command::new("sh")
        .arg("-c")
        .arg("ulimit -v \"$1\"; exec \"$0\" run --backend interp --native-stack 64m --max-depth 20000000 p.kel")
        .arg(env!("CARGO_BIN_EXE_keleut"))
        .arg(if cfg!(feature = "llvm") { "720000" } else { "500000" })
        .current_dir(&d)
        .env_remove("KELEUT_JIT_STATS")
        .env_remove("KELEUT_GC_STATS")
        .env_remove("KELEUT_TEST_ALLOC_FAIL")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    std::fs::remove_dir_all(&d).unwrap();
    assert!(
        r.status.code() == Some(0) && r.stdout == b"17000000\n" && r.stderr.is_empty(),
        "{}",
        describe(&r)
    );
}

/// `cancel` 節のないハンドラで再開しない操作を 3 回処理してから、G の節を 1 回実行するプログラムを返す。
///
/// 3 回の処理が状態ワードを 1 回ずつ退避するので、G の節を呼んだハンドラのフレームの退避は 4 回目になり、退避した状態ワードの表の拡張が要る。
/// `clause` は、`flag()`(偽)の `else` の側に書く式である。
/// `then` の側に末尾位置にない `resume` があるので、節は G に分類される。
/// 継続の中には `finally_` があり、節を持つハンドラと外側のハンドラは `cancel` 節を持つ。
fn pend_clause(clause: &str) -> String {
    format!(
        r#"effect Ask = {{ ask: () => Int32 }}
effect Fail = {{ fail: (Int32) => Never }}
let pre(x: Int32): Int32 = {{ perform fail(x) }} handle {{ case fail(v) => v }}
let flag(): Boolean = pre(0) + pre(0) + pre(0) > 100
let rec descend(n: Int32): Int32 =
  if n == 0 then finally_(fn() => echoln("closed"), fn() => perform ask())
  else 1 + descend(n - 1)
let mid(): Int32 = descend(10) handle {{
  case ask() => if flag() then 1 + resume(0) else {clause}
  case cancel => echoln("cancel")
}}
let result = mid() handle {{ case fail(v) => v case cancel => echoln("outer cancel") }}
echoln(show(result))
"#
    )
}

/// `pend_clause` のプログラムで、4 回目の退避が失敗した後の標準出力。
/// 継続の中の `finally_`、節を持つハンドラの `cancel` 節、外側のハンドラの `cancel` 節の順である。
const PEND_CLAUSE_CANCELLED: &str = "closed\ncancel\nouter cancel\n";

/// G の節を呼んだハンドラのフレームが状態ワードを退避できなくても、メモリ不足の状態ワードに置き換えて、継続の中の `cancel` 節とそのハンドラの `cancel` 節を実行する。
///
/// 節は 3 通りである。末尾 `resume`(`tail_resume` の目印の退避)、`resume` せずに値を返す(注入する `DISCARD` の退避)、`resume` の前に実行時エラーで脱出する(`ERROR` の退避)。
/// 3 つ目では、最後の実行時エラーが、節のエラーでなくメモリ不足になる。
///
/// 表を拡張する確保を 1 回だけ失敗させる場合(`soft`)と、すべて失敗させる場合(`hard`)の両方で確かめる。
/// メモリ不足の状態ワードの退避は表を拡張しないので、`hard` でも、巻き戻しの先のハンドラのフレームはどれもメモリ不足の状態ワードを退避でき、`cancel` 節を実行する。
fn expect_pend_clause(tag: &str, backend: &[&str]) {
    for (i, clause) in ["resume(0)", "7", r#"__panic("boom")"#]
        .into_iter()
        .enumerate()
    {
        for (j, spec) in PEND_SPECS.into_iter().enumerate() {
            expect_out(
                &format!("{tag}-{i}-{j}"),
                &pend_clause(clause),
                spec,
                "pending",
                backend,
                PEND_CLAUSE_CANCELLED,
            );
        }
    }
}

/// 退避した状態ワードの表を拡張する確保を、1 回だけ失敗させる指定と、すべて失敗させる指定。
const PEND_SPECS: [&str; 2] = ["exec:pending:soft:0", "exec:pending:hard:0"];

#[test]
fn 節を呼んだハンドラが状態語を退避できなくても継続の中の_cancel_節が走る_interp() {
    expect_pend_clause("pend-clause-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 節を呼んだハンドラが状態語を退避できなくても継続の中の_cancel_節が走る_jit() {
    expect_pend_clause("pend-clause-j", JIT_ONLY);
}

/// `cancel` 節を持つ内側のハンドラを、再開しない操作で 40 回抜けるプログラム。
/// 内側の `cancel` 節は、周の番号を書く。
/// 始めに `cancel` 節のないハンドラで 1 回退避するので、表の拡張が要る 4 回目の退避は、2 周目の内側のハンドラのフレームが `cancel` 節の前に行う退避になる。
const PEND_OWN_CANCEL: &str = r#"effect Res = { use: () => Unit }
effect Fail = { fail: (Int32) => Never }
let inner(x: Int32): Int32 @ {Fail, Console} = run g { perform fail(x) } handle { case use() => resume(()) case cancel => echoln(show(x)) }
let attempt(x: Int32): Int32 = inner(x) handle { case fail(v) => v }
let pre(x: Int32): Int32 = { perform fail(x) } handle { case fail(v) => v }
let rec rounds(k: Int32, a: Int32): Int32 = if k == 0 then a else rounds(k - 1, (a + attempt(k)) % 1000003)
let main(): Int32 = run h { rounds(40, pre(0)) } handle { case use() => resume(()) case cancel => echoln("cancel") }
echoln("before")
echoln(show(main()))
"#;

/// ハンドラのフレームが、`cancel` 節の前に、ほかのハンドラ宛ての状態ワードを退避できなくても、メモリ不足の状態ワードに置き換えて、自分の `cancel` 節(`39` を書く)を実行する。
/// 外側のハンドラの `cancel` 節(`cancel` を書く)は、その後に実行される。
/// 表を拡張する確保を 1 回だけ失敗させる場合(`soft`)と、すべて失敗させる場合(`hard`)の両方で確かめる。
fn expect_pend_own_cancel(tag: &str, backend: &[&str]) {
    for (j, spec) in PEND_SPECS.into_iter().enumerate() {
        expect_out(
            &format!("{tag}-{j}"),
            PEND_OWN_CANCEL,
            spec,
            "pending",
            backend,
            "before\n40\n39\ncancel\n",
        );
    }
}

/// `PEND_OWN_CANCEL` の外側に、`cancel` 節(`cancel2` を書く)を持つハンドラをもう 1 段足したプログラムを返す。
fn pend_own_cancel2() -> String {
    let s = PEND_OWN_CANCEL
        .replace("let main(): Int32 = run h {", "let main0(): Int32 = run h {")
        .replace(
            "echoln(\"before\")",
            "let main(): Int32 = run h2 { main0() } handle { case use() => resume(()) case cancel => echoln(\"cancel2\") }\necholn(\"before\")",
        );
    assert!(s.contains("main0()") && s.contains("cancel2"));
    s
}

/// 表を拡張する確保がすべて失敗していても、メモリ不足を巻き戻す途中の `cancel` 節は、内側から順にすべて実行される。
/// 置き換えたメモリ不足の状態ワードを、自分の `cancel` 節を実行するハンドラのフレームと、その外側の 2 つのハンドラのフレームが、順に退避する。
fn expect_pend_own_cancel2(tag: &str, backend: &[&str]) {
    for (j, spec) in PEND_SPECS.into_iter().enumerate() {
        expect_out(
            &format!("{tag}-{j}"),
            &pend_own_cancel2(),
            spec,
            "pending",
            backend,
            "before\n40\n39\ncancel\ncancel2\n",
        );
    }
}

#[test]
fn 表を広げられないままでも外側の_cancel_節が二つとも走る_interp() {
    expect_pend_own_cancel2("pend-own2-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 表を広げられないままでも外側の_cancel_節が二つとも走る_jit() {
    expect_pend_own_cancel2("pend-own2-j", JIT_ONLY);
}

#[test]
fn cancel_節の前に状態語を退避できなくても自分の_cancel_節が走る_interp() {
    expect_pend_own_cancel("pend-own-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn cancel_節の前に状態語を退避できなくても自分の_cancel_節が走る_jit() {
    expect_pend_own_cancel("pend-own-j", JIT_ONLY);
}

/// `cancel` 節のないハンドラで再開しない操作を 3 回処理した後、節が `resume` せずに値 `7` を返すハンドラを 1 回実行するプログラム。
///
/// 4 回目の退避は、ハンドラのフレームが自分宛ての `DISCARD` を受け取ったときの退避である。
/// このハンドラは、内側に `cancel` 節を持たず、自分の `cancel` 節も実行しない場合である。
const PEND_OWN_VALUE: &str = r#"effect Res = { use: () => Unit }
effect Fail = { fail: (Int32) => Never }
effect Ask = { ask: () => Int32 }
let pre(x: Int32): Int32 = { perform fail(x) } handle { case fail(v) => v }
let t(x: Int32): Int32 = run g { 1 + perform ask() } handle { case ask() => 7 }
let main(): Int32 = run h { pre(1) + pre(2) + pre(3) + t(0) } handle { case use() => resume(()) case cancel => echoln("outer cancel") }
echoln(show(main()))
"#;

/// 自分宛ての `DISCARD` を退避できないときは、メモリ不足の状態ワードに置き換えずに失敗する。
/// 置き換えると、退避した値がそのハンドラ式の値として返り、プログラムはメモリ不足にならずに続く。
/// 表を拡張する確保を 1 回だけ失敗させる場合(`soft`)と、すべて失敗させる場合(`hard`)の両方で確かめる。
fn expect_pend_own_value(tag: &str, backend: &[&str]) {
    for (i, spec) in PEND_SPECS.into_iter().enumerate() {
        expect_out(
            &format!("{tag}-{i}"),
            PEND_OWN_VALUE,
            spec,
            "pending",
            backend,
            "outer cancel\n",
        );
    }
}

#[test]
fn 自分宛ての_discard_を退避できなければ置き換えずに失敗する_interp() {
    expect_pend_own_value("pend-ownval-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 自分宛ての_discard_を退避できなければ置き換えずに失敗する_jit() {
    expect_pend_own_value("pend-ownval-j", JIT_ONLY);
}

/// ローカル変数 `x1` 〜 `x200` の宣言の並びと、その和の式を返す。
/// これを本体に書いた関数のフレームは、211 ワードになる。
fn locals200() -> (String, String) {
    let lets: String = (1..=200).map(|i| format!("let x{i} = k({i}); ")).collect();
    let sum = (1..=200)
        .map(|i| format!("x{i}"))
        .collect::<Vec<_>>()
        .join(" + ");
    (lets, sum)
}

/// 深さ `pad` の非末尾の再帰の底で、本体が `body` を書いてから `__panic` を起こすハンドラを実行するプログラムを返す。
///
/// 内側のハンドラの `cancel` 節は、ローカル変数を 200 個持ち(フレームは 211 ワード)、それらを計算した後に `c` を書く。
/// 外側のハンドラの `cancel` 節は `outer cancel` を書く。
fn cancel_frame(pad: u32) -> String {
    let (lets, sum) = locals200();
    format!(
        r#"effect Res = {{ use: () => Unit }}
let k(i: Int32): Int32 = i * 1
let h(): Int32 @ {{Console}} = {{ echoln("body"); __panic("boom") }} handle {{ case use() => resume(()) case cancel => {{ {lets}echoln("c"); let z = 0 * ({sum}); () }} }}
let rec pad(n: Int32): Int32 @ {{Console}} = if n == 0 then h() else 1 + pad(n - 1)
let outer(): Int32 = pad({pad}) handle {{ case use() => resume(()) case cancel => echoln("outer cancel") }}
echoln(show(outer()))
"#
    )
}

/// `cancel_frame(pad)` を、2 つ目のチャンクの確保が失敗する指定で実行する。
fn run_cancel_frame(tag: &str, pad: u32, backend: &[&str]) -> Output {
    run(tag, &cancel_frame(pad), "exec:chunk:hard:2", backend, &[])
}

/// `cancel` 節のフレームを値スタックに置けないとき、その失敗は、`cancel` 節の中のエラーと同じように抑制されて記録され、元のエラー(`panic: boom`)は置き換わらない。
///
/// 再帰の深さを、チャンクの確保が初めて失敗する値(2 分探索で求める)から 40 個動かす。
/// 深さが増えるにつれて、失敗する配置は、`cancel` 節の中の呼び出しのフレーム、`cancel` 節のフレーム、本体より前のフレームの順に移る。
/// 本体が `body` を書いた実行は、どれも、抑制の記録を書き、`panic: boom` で終わらなければならない。
/// `body` を書かなかった実行は、内側のハンドラ式を評価する前の失敗で、メモリ不足で終わる。
/// `cancel` 節のフレームを置けない深さを含むことは、抑制の記録を書いた実行が 2 個以上あることで確かめる(`cancel` 節の中の呼び出しのフレームを置けない深さは、1 個だけである)。
fn expect_cancel_frame(tag: &str, backend: &[&str]) {
    let failed = |r: &Output| String::from_utf8_lossy(&r.stderr).starts_with(&test_line("chunk"));
    let (mut lo, mut hi) = (10_000u32, 12_000u32);
    let r = run_cancel_frame(tag, lo, backend);
    assert!(!failed(&r), "深さ {lo} {backend:?}: {}", describe(&r));
    let r = run_cancel_frame(tag, hi, backend);
    assert!(failed(&r), "深さ {hi} {backend:?}: {}", describe(&r));
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if failed(&run_cancel_frame(tag, mid, backend)) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let suppressed = format!(
        "{}cancel 節で例外が抑制されました: メモリ不足です\n実行時エラー: panic: boom\n",
        test_line("chunk")
    );
    let before_body = format!("{}実行時エラー: メモリ不足です\n", test_line("chunk"));
    let mut count = 0;
    for pad in hi..hi + 40 {
        let r = run_cancel_frame(tag, pad, backend);
        let want_err = match r.stdout.as_slice() {
            b"body\nouter cancel\n" => {
                count += 1;
                &suppressed
            }
            b"outer cancel\n" => &before_body,
            _ => panic!("深さ {pad} {backend:?}: {}", describe(&r)),
        };
        assert!(
            r.status.code() == Some(3) && r.stderr == want_err.as_bytes(),
            "深さ {pad} {backend:?}: {}",
            describe(&r)
        );
    }
    assert!(
        count >= 2,
        "{backend:?}: 抑制の記録を書いた実行が {count} 個しかない(深さ {hi} から)"
    );
}

#[test]
fn cancel_節のフレームを置けなければ抑制を記録して元のエラーで終わる_interp() {
    expect_cancel_frame("cancel-frame-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn cancel_節のフレームを置けなければ抑制を記録して元のエラーで終わる_jit() {
    expect_cancel_frame("cancel-frame-j", JIT_ONLY);
}

/// ハンドラ式を 2,000 段入れ子にするプログラムを返す。その前に、深さ `pad` の非末尾の再帰を置く。
///
/// 段の番号は外側ほど大きい。
/// 各段の本体は、ローカル変数を 200 個持ち(フレームは 211 ワード)、始めに段の番号を書く。
/// `cancel` 節は、`c` と段の番号を書く。
/// `chain` が真なら、操作節は段の番号で再開し、`cancel` 節は続けて `h` と `perform Res.use()` の結果を書いて、全体を、`99999` で再開するハンドラで包む。
fn nested_bodies(pad: u32, chain: bool) -> String {
    let (lets, sum) = locals200();
    let (ty, row, clause, cancel, top) = if chain {
        (
            "Int32",
            "{Console, Res}",
            "resume(n)",
            r#"{ echoln("c"); echoln(show(n)); echoln("h"); echoln(show(perform Res.use())) }"#,
            format!("echoln(show(pad({pad}, 2000) handle {{ case use() => resume(99999) }}))"),
        )
    } else {
        (
            "Unit",
            "{Console}",
            "resume(())",
            r#"{ echoln("c"); echoln(show(n)) }"#,
            format!("echoln(show(pad({pad}, 2000)))"),
        )
    };
    format!(
        r#"effect Res = {{ use: () => {ty} }}
let k(i: Int32): Int32 = i * 1
let rec pad(n: Int32, m: Int32): Int32 @ {row} = if n == 0 then deep(m) else 1 + pad(n - 1, m)
and deep(n: Int32): Int32 @ {row} = if n == 0 then 0 else {{ echoln(show(n)); {lets}let r = deep(n - 1); r + 0 * ({sum}) }} handle {{ case use() => {clause} case cancel => {cancel} }}
{top}
"#
    )
}

/// `nested_bodies(pad, chain)` を、2 つ目のチャンクの確保が失敗する指定で実行し、標準出力の行を返す。
/// メモリ不足の実行時エラーとして終了コード 3 で終了することを確かめる。
fn run_nested_bodies(tag: &str, pad: u32, chain: bool, backend: &[&str]) -> Vec<String> {
    let r = run(
        tag,
        &nested_bodies(pad, chain),
        "exec:chunk:hard:2",
        backend,
        &[],
    );
    let want_err = format!("{}実行時エラー: メモリ不足です\n", test_line("chunk"));
    assert!(
        r.status.code() == Some(3) && r.stderr == want_err.as_bytes(),
        "深さ {pad} {backend:?}: {}",
        describe(&r)
    );
    String::from_utf8(r.stdout)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

/// 本体のフレームを値スタックに置けなかったハンドラの `cancel` 節は、実行されない(本体を始める前のエラーである)。
///
/// 前に置く再帰の深さを 8 通りに変え、どれでも、最初に実行される `cancel` 節の番号が、最後に始まった本体の番号と等しいことを確かめる。
/// 本体を始められなかった段の `cancel` 節が実行されると、最初の `cancel` 節の番号は 1 小さくなる。
fn expect_body_frame(tag: &str, backend: &[&str]) {
    for i in 0..8 {
        let pad = 7 * i;
        let out = run_nested_bodies(tag, pad, false, backend);
        let c = out.iter().position(|l| l == "c");
        let c = c.unwrap_or_else(|| panic!("深さ {pad} {backend:?}: cancel 節が実行されていない"));
        assert!(
            c >= 1 && out[c - 1] == out[c + 1],
            "深さ {pad} {backend:?}: 最後に始まった本体は {}、最初の cancel 節は {}",
            out[c - 1],
            out[c + 1]
        );
    }
}

#[test]
fn 本体のフレームを置けなかったハンドラの_cancel_節は走らない_interp() {
    expect_body_frame("body-frame-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 本体のフレームを置けなかったハンドラの_cancel_節は走らない_jit() {
    expect_body_frame("body-frame-j", JIT_ONLY);
}

/// 本体のフレームを値スタックに置けなかったハンドラは、連鎖に入ったまま巻き戻るが、外側の段のハンドラが連鎖から外れるときに、いっしょに外れる。
///
/// `cancel` 節の `perform` は、その段のハンドラを連鎖から外した後に実行されるので、1 つ外側の段のハンドラに届く。
/// 実行された `cancel` 節のどれでも、`perform` の結果は、その節の段の番号に 1 を足した値(いちばん外の段 2000 では `99999`)でなければならない。
/// 本体を始められなかった段のハンドラが連鎖に残っていれば、最初の `cancel` 節の `perform` の結果は、その節の番号より 1 小さい値になる。
fn expect_body_frame_chain(tag: &str, backend: &[&str]) {
    let out = run_nested_bodies(tag, 0, true, backend);
    let c = out.iter().position(|l| l == "c");
    let c = c.unwrap_or_else(|| panic!("{backend:?}: cancel 節が実行されていない"));
    assert!(
        c >= 1 && out[c - 1] == out[c + 1],
        "{backend:?}: 最後に始まった本体は {}、最初の cancel 節は {}",
        out[c - 1],
        out[c + 1]
    );
    let first: u32 = out[c + 1].parse().unwrap();
    let rest = &out[c..];
    assert_eq!(rest.len() as u32, 4 * (2000 - first + 1), "{backend:?}");
    for (n, g) in (first..=2000).zip(rest.chunks(4)) {
        let want = if n == 2000 { 99999 } else { n + 1 };
        assert_eq!(
            g,
            [
                "c".to_string(),
                n.to_string(),
                "h".to_string(),
                want.to_string()
            ],
            "{backend:?}: 段 {n} の cancel 節"
        );
    }
}

#[test]
fn 本体のフレームを置けなかったハンドラは連鎖に残らない_interp() {
    expect_body_frame_chain("body-chain-i", INTERP);
}

#[cfg(feature = "llvm")]
#[test]
fn 本体のフレームを置けなかったハンドラは連鎖に残らない_jit() {
    expect_body_frame_chain("body-chain-j", JIT_ONLY);
}
