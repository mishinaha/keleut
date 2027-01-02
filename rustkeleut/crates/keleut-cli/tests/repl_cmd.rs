//! `keleut repl` と `keleut run --frontend rust` のテスト。
//!
//! 期待出力は、`diktor/test/repl.t` などが記録している `diktor --repl` の出力と同じである。
//! 環境変数 `KELEUT_DIKTOR` を指定すると、コーパスの全件を `diktor --repl` と `keleut repl` の両方に標準入力として読ませ、
//! 標準出力と終了コードを比較する。
//! 同じく、コーパスの全件を `diktor` と `keleut run --frontend rust` で実行して比較する。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn keleut_in(dir: Option<&Path>, args: &[&str], input: &str) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_keleut"));
    c.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(d) = dir {
        c.current_dir(d);
    }
    let ch = c.spawn().unwrap();
    feed(ch, input)
}

/// 標準入力を別のスレッドで書き、出力を読みながら子プロセスの終了を待つ。
/// 入力を書き終えてから出力を読むと、出力がパイプの容量を超えたときに、子プロセスとデッドロックするからである。
fn feed(mut ch: std::process::Child, input: &str) -> Output {
    let mut stdin = ch.stdin.take().unwrap();
    let input = input.as_bytes().to_vec();
    let w = std::thread::spawn(move || {
        // 子プロセスが入力を読み終える前に終了すれば書き込みは失敗するが、その場合はテストの結果で分かる。
        let _ = stdin.write_all(&input);
    });
    let r = ch.wait_with_output().unwrap();
    w.join().unwrap();
    r
}

fn repl(args: &[&str], input: &str) -> (String, Option<i32>) {
    let mut a = vec!["repl"];
    a.extend_from_slice(args);
    let r = keleut_in(None, &a, input);
    (
        String::from_utf8_lossy(&r.stdout).into_owned(),
        r.status.code(),
    )
}

fn check(input: &str, want: &str) {
    let (out, code) = repl(&[], input);
    assert_eq!(out, want, "入力:\n{input}");
    assert_eq!(code, Some(0));
}

#[test]
fn 前の入力の束縛を使える() {
    check(
        "let a = 1\nlet geta(): Int32 = a\nlet a = \"s\"\na\ngeta()\n",
        "a : Int32 = 1\ngeta : () => Int32 = <fn>\na : String = \"s\"\n_ : String = \"s\"\n_ : Int32 = 1\n",
    );
}

#[test]
fn 詳細表示で問い合わせと取り消した入力の制約を残さない() {
    let (out, code) = repl(
        &["--type-details"],
        "let relay[A](x: A): A = x\n\
         let f: () => Unit @ {} = relay(fn() => ())\n\
         :type f()\n\
         let rejected = { f(); 1i32 + \"x\" }\n\
         let failed = { f(); 1 / 0 }\n\
         :type f\n\
         let f = relay(None); let x: Option[String] = f\n\
         let logged(): Unit @ Console = f()\n\
         :type f\n\
         let silent(): Unit @ {} = f()\n\
         :reset\n\
         :type f\n\
         let again = fn() => ()\n",
    );
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("型が一致しません: Int32 と String\n実行時エラー: ゼロ除算です"));
    assert_eq!(out.matches("参照時 f : () => {} @ R1  [一般化").count(), 2);
    assert_eq!(out.matches("束縛時 f : () => {} @ {}").count(), 2);
    assert_eq!(out.matches("最初の制約").count(), 0);
    assert!(out.contains("修正候補（再検査済み）: <stdin>:7:5 の宣言に f: Option[String]"));
    assert!(out.contains("logged : () => {} @ {Console} = <fn>"));
    assert!(out.contains("silent : () => {} @ {} = <fn>"));
    assert!(
        out.ends_with("未束縛の変数: f\nagain : () => {} @ R1  [一般化 R1 (EffectRow)] = <fn>\n")
    );
}

#[test]
fn 型エラーの入力は名前の束縛も戻る() {
    check(
        "let id[A](x: A): A = x\nlet f = fn(y) => y\nlet g = f(1); let bad = 1 + \"a\"\nf(\"a\")\ng\n",
        "id : (A) => A = <fn>\nf : (A) => A = <fn>\n\
         ! <stdin>:3:25: 型エラー: String は Integral のインスタンスではありません\n\
         _ : String = \"a\"\n! <stdin>:5:1: 型エラー: 未束縛の変数: g\n",
    );
}

#[test]
fn 実行時エラーの入力は戻り_それまでの出力は残る() {
    check(
        "let a = 2\nlet a = 3; let z = 5; echoln(\"before\"); 1 / 0\na\nz\n",
        "a : Int32 = 2\nbefore\n実行時エラー: ゼロ除算です\n_ : Int32 = 2\n\
         ! <stdin>:4:1: 型エラー: 未束縛の変数: z\n",
    );
}

#[test]
fn インスタンスも入力の単位で戻る() {
    check(
        "type class Tg[X] { val tg: (X) => Int32 }\n\
         type instance Tg[Int32] { let tg(x: Int32): Int32 = 1 }; 1 / 0\ntg(5)\n",
        "実行時エラー: ゼロ除算です\n! <stdin>:3:1: 型エラー: Int32 は Tg のインスタンスではありません\n",
    );
}

#[test]
fn トップレベルの_println_を印字する() {
    check(
        "println(\"hello\")\nwith_stdout(fn() => println(\"inner\"))\n",
        "hello\ninner\n",
    );
    // インスタンスのメソッドは関数束縛で書く。値束縛で書いたメソッドは型エラーになり、初期化式は評価されない。
    check(
        "type class Sz[A] { val sz: (A) => Int32 }\nnewtype Foo = Foo\n\
         type instance Sz[Foo] { let sz = { perform print(\"init\"); fn(x: Foo) => 1i32 } }\n\
         echoln(\"x\")\necholn(show(sz(Foo)))\n",
        "! <stdin>:3:29: 型エラー: インスタンスのメソッド sz は関数束縛で書かなければなりません(let sz(x) = ... の形)\n\
         x\n! <stdin>:5:16: 型エラー: Foo は Sz のインスタンスではありません\n",
    );
}

#[test]
fn 続きの行を待つ() {
    check(
        "let h(n: Int32): Int32 = {\n  n * 2\n}\nh(21)\n\"a\nb\"\n",
        "h : (Int32) => Int32 = <fn>\n_ : Int32 = 42\n_ : String = \"a\\nb\"\n",
    );
    check("let x = (1 +\n", "<stdin>: 入力が途中で終わっています\n");
}

#[test]
fn コマンド() {
    check(
        ":type fn(a) => a\nlet id[A](x: A): A = x\n:type id(None)\n:type       zzz\nlet x = 1\n:reset\nx\n:bogus\n",
        "(A) => A\nid : (A) => A = <fn>\nOption[_A]\n! <stdin>:4:13: 型エラー: 未束縛の変数: zzz\n\
         x : Int32 = 1\n! <stdin>:7:1: 型エラー: 未束縛の変数: x\n未知のコマンド: :bogus\n",
    );
    check("let x = 1\n:q\r\nlet y = 2\n", "x : Int32 = 1\n");
}

#[test]
fn 値の表示() {
    check(
        "newtype Pt = Pt(Int32, Int32)\n\
         type instance Show[Pt] { let show(p) = p match { case Pt(x, y) => \"<\" + show(x) + \",\" + show(y) + \">\" } }\n\
         Pt(1, 2)\nnewtype Q = Q(Int32)\nQ(3)\nlet p = (show, 1)\nlet q = (show, ???)\n\
         let r = {z = 4 extends {x = 1, y = 2}}\n",
        "_ : Pt = <1,2>\n_ : Q = Q(3)\np : [A: Show] ((A) => String, Int32) = (<fn>, 1)\n\
         q : [A: Show] ((A) => String, B) = <unevaluated>\n\
         r : {z: Int32, x: Int32, y: Int32} = {z = 4, x = 1, y = 2}\n",
    );
}

#[test]
fn 値の中の関数が未解決の辞書を使うと再束縛を取り消す() {
    check(
        "type class Default[A] { val make: () => A }\n\
         type instance Default[Int32] { let make() = 42 }\n\
         newtype Lazy[A](() => A @ {})\n\
         type instance[A] Show[Lazy[_]] { let show(t) = t match { case Lazy(f) => { f(); \"ok\" } } }\n\
         let concrete: Lazy[Int32] = Lazy(make)\n\
         let x = 13\n\
         let x = Lazy(make)\n\
         x\n\
         1\n",
        "concrete : Lazy[Int32] = ok\n\
         x : Int32 = 13\n\
         実行時エラー: 型の決まっていない制約の辞書を使いました\n\
         _ : Int32 = 13\n\
         _ : Int32 = 1\n",
    );
}

#[test]
fn show_自身が未解決の辞書を使うと入力を取り消す() {
    // 束縛には型を確定する必要がある。式文では、表示用の Show の前提だけが未解決になる。
    check(
        "type class Default[A] { val make: () => A }\n\
         type instance Default[Int32] { let make() = 42 }\n\
         newtype Marker[A] = Token\n\
         type instance[A: Default] Show[Marker[_]] { let show(x) = { let y: A = make(); \"ok\" } }\n\
         let idf[A](x: A): A = x\n\
         let v = idf(Token)\n\
         let v = 17; Token\n\
         let fixed: Marker[Int32] = Token\n\
         v\n\
         42\n",
        "idf : (A) => A = <fn>\n\
         ! <stdin>:6:5: 型エラー: v の型が決まりません。この宣言に型注釈が必要です(LangSpec §6.2)\n  推論した型: Marker[_A]\n\
         v : Int32 = 17\n\
         実行時エラー: 型の決まっていない制約の辞書を使いました\n\
         fixed : Marker[Int32] = ok\n\
         ! <stdin>:9:1: 型エラー: 未束縛の変数: v\n\
         _ : Int32 = 42\n",
    );
}

#[test]
fn 表示時に未解決の辞書を使わなければ後で型を決めて呼べる() {
    // 値と Show の両方が辞書を受け取る。表示中はどちらの辞書からもメソッドを選ばない。
    check(
        "type class Default[A] { val make: () => A }\n\
         type instance Default[Int32] { let make() = 42 }\n\
         newtype Lazy[A](() => A @ {})\n\
         type instance[A: Default] Show[Lazy[_]] { let show(t) = \"lazy\" }\n\
         let v = Lazy(make)\n\
         let n: Lazy[Int32] = v\n\
         n match { case Lazy(f) => f() }\n",
        "v : [A: Default] Lazy[A] = lazy\n\
         n : Lazy[Int32] = lazy\n\
         _ : Int32 = 42\n",
    );
}

#[test]
fn プレリュードなしと使い方の誤り() {
    let (out, code) = repl(
        &["--no-prelude"],
        "effect Print = { print: (Int32) => Int32 }\nperform print(1)\n",
    );
    assert_eq!(
        out,
        "! <stdin>:2:1: 型エラー: エフェクト Print をここでは実行できません(ラベル Print がありません(行は閉じています))\n"
    );
    assert_eq!(code, Some(0));
    let (_, code) = repl(&["x.kel"], "");
    assert_eq!(code, Some(64));
}

/// レコードのフィールドは型の行の順に表示し、値の表示の順を型の表示の順にそろえる。
///
/// フィールドを表示する順は処理系が決めてよい。
/// Diktor は値を作ったときの順に表示するので、型注釈とリテラルでフィールドの順が違う束縛と、レコードの更新では、Diktor と表示が違う。
/// 型注釈のないリテラルと拡張では、Diktor と同じ表示になる。
#[test]
fn レコードのフィールドは型の行の順に表示する() {
    // Diktor は k を {n = 1, m = 2}、t を {y = 1, x = 5} と表示する。
    check(
        "let k: {m: Int32, n: Int32} = {n = 1, m = 2}\nlet q = {y = 1, x = 2}\nlet t = {q with x = 5}\n",
        "k : {m: Int32, n: Int32} = {m = 2, n = 1}\nq : {y: Int32, x: Int32} = {y = 1, x = 2}\n\
         t : {x: Int32, y: Int32} = {x = 5, y = 1}\n",
    );
}

/// 受理した入力の表示の行を返す。
/// 受理しなかった入力が書く、`! ` で始まる行と `実行時エラー:` で始まる行は除く。
fn accepted_lines(input: &str) -> Vec<String> {
    let (out, code) = repl(&[], input);
    assert_eq!(code, Some(0), "{out}");
    out.lines()
        .filter(|l| !l.starts_with("! ") && !l.starts_with("実行時エラー:"))
        .map(str::to_string)
        .collect()
}

/// セッション A には `a` を、セッション B には受理されない入力 `pre` に続けて `b` を読ませ、表示の行が同じになることを確かめる。
/// 返り値は A の表示の行である。
fn same_display(a: &str, pre: &str, b: &str) -> Vec<String> {
    let la = accepted_lines(a);
    let lb = accepted_lines(&format!("{pre}{b}"));
    if la != lb {
        let i = (0..la.len().max(lb.len()))
            .find(|&i| la.get(i) != lb.get(i))
            .unwrap();
        let ca: Vec<char> = la.get(i).map_or("", String::as_str).chars().collect();
        let cb: Vec<char> = lb.get(i).map_or("", String::as_str).chars().collect();
        let p = (0..ca.len().max(cb.len()))
            .find(|&p| ca.get(p) != cb.get(p))
            .unwrap_or(0);
        let window = |c: &[char]| -> String {
            let lo = p.saturating_sub(200).min(c.len());
            let hi = (p + 200).min(c.len());
            c[lo..hi].iter().collect()
        };
        panic!(
            "受理しなかった入力で表示が変わる(行 {i}、文字 {p} から)\nA: {}\nB: {}",
            window(&ca),
            window(&cb)
        );
    }
    la
}

fn fields(labels: impl Iterator<Item = (String, usize)>) -> String {
    labels
        .map(|(l, v)| format!("{l} = {v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// 型がレイアウトのサイズの上限を超えるレコードの表示は、受理しなかった入力によらない。
///
/// フィールドが 600 個のレコードは型のレイアウトを使わず、フィールドをラベル名のバイト列の順に表示する。
/// セッション B では、同じラベルを番号の小さい順に書いて実行時エラーになる入力を先に置く。
#[test]
fn 上限を超えるレコードの表示は受理しなかった入力に依らない() {
    let fwd = fields((0..600).map(|i| (format!("f{i:03}"), i)));
    let rev = fields((0..600).rev().map(|i| (format!("f{i:03}"), i)));
    let a = format!("let r = {{{rev}}}\n");
    let pre = format!("let w = {{{fwd}}}.f000 / 0\n");
    let la = same_display(&a, &pre, &a);
    assert_eq!(la.len(), 1);
    assert!(la[0].ends_with(&format!("= {{{fwd}}}")), "{}", la[0]);
}

/// 型のレイアウトを使うかどうかの判定は、受理しなかった入力によらない。
///
/// 両方のセッションで、400 個のラベルを番号の小さい順に書いたレコードを受理させてから、同じラベルを番号の大きい順に書いたリテラルを受理させる。
/// セッション B では、新しい名前を多数使う型エラーの入力を先に置く。
/// 型検査が名前に振る通し番号は、入力を捨てても戻らないので、後の入力の名前の通し番号は桁が増える。
/// レイアウトを使うかどうかの判定が通し番号の桁数によらないことを確かめるためである。
/// フィールドが 400 個の型はレイアウトのサイズの上限に収まるので、番号の大きい順に書いたリテラルは、その型の行の順に表示される。
#[test]
fn 配置を使うかどうかの判定は受理しなかった入力に依らない() {
    let fwd = fields((0..400).map(|i| (format!("f{i}"), i)));
    let rev = fields((0..400).rev().map(|i| (format!("f{i}"), i)));
    let g = fields((0..9000).map(|i| (format!("g{i}"), 1)));
    let a = format!("let q = {{{fwd}}}\nlet r = {{{rev}}}\n");
    let pre = format!("let z = {{{g}}} + 1\n");
    let la = same_display(&a, &pre, &a);
    assert_eq!(la.len(), 2);
    assert!(la[1].ends_with(&format!("= {{{rev}}}")), "{}", la[1]);
}

/// 正則でない再帰型の値に含まれるレコードの表示は、受理しなかった入力によらない。
///
/// 深さ 10 の値の型はレイアウトのサイズの上限を超えるので、中のレコードはフィールドをラベル名のバイト列の順に表示する。
/// セッション B では、同じラベルを逆の順(`a`、`b`)で書いて実行時エラーになる入力を先に置く。
/// そのため、セッション B でこれらのラベルを最初に使うのは、受理されないこの入力である。
#[test]
fn 正則でない再帰型の値の表示は受理しなかった入力に依らない() {
    fn lit(d: usize) -> String {
        if d == 0 {
            "{b = 1, a = 2}".to_string()
        } else {
            let s = lit(d - 1);
            format!("({s}, {s})")
        }
    }
    let v = format!("{}L({}){}", "N(".repeat(10), lit(10), ")".repeat(10));
    let a = format!("newtype T[a] = L(a) | N(T[(a, a)])\nlet v: T[{{b: Int32, a: Int32}}] = {v}\n");
    let la = same_display(&a, "let w = {a = 1, b = 2}.a / 0\n", &a);
    assert_eq!(la.len(), 1);
    assert!(la[0].contains("{a = 2, b = 1}"), "{}", la[0]);
    assert!(!la[0].contains("{b = 1, a = 2}"), "{}", la[0]);
}

/// テスト用の一時ファイルを書き、そのパスを返す。
fn temp_file(name: &str, text: &str) -> String {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&p, text).unwrap();
    p.to_string_lossy().into_owned()
}

fn repl_err(args: &[&str], input: &str) -> (String, String, Option<i32>) {
    let mut a = vec!["repl"];
    a.extend_from_slice(args);
    let r = keleut_in(None, &a, input);
    (
        String::from_utf8_lossy(&r.stdout).into_owned(),
        String::from_utf8_lossy(&r.stderr).into_owned(),
        r.status.code(),
    )
}

#[test]
fn 詳細表示はプレリュードで束縛した時点の型を覚えている() {
    let path = temp_file(
        "repl_prelude_shared.kel",
        "let relay[A](x: A): A = x\nlet f: ({}) => {} @ {} = relay(fn(x) => x)\n",
    );
    let (out, err, code) = repl_err(
        &["--prelude", &path, "--type-details"],
        "let silent(): {} @ {} = f(())\n:type f\n:reset\n:type f\n",
    );
    assert_eq!(code, Some(0), "{err}");
    assert!(err.is_empty());
    assert!(out.starts_with("silent : () => {} @ {} = <fn>\n"));
    assert_eq!(out.matches("束縛時 f : ({}) => {} @ {}").count(), 2);
    assert_eq!(
        out.matches("参照時 f : ({}) => {} @ R1  [一般化").count(),
        2
    );
    assert!(!out.contains("最初の制約"));
}

/// プレリュードの初期化はセッションの開始時に実行する。
/// 初期化が実行時エラーになれば、診断を標準エラーに書いて終了コード 3 で終了する。
/// プレリュードが型エラーなら、終了コード 1 で終了する。
/// どちらも Diktor と同じである。
#[test]
fn プレリュードの誤りでセッションを終える() {
    let rt = temp_file(
        "repl_prelude_div.kel",
        "extern \"prim\" let __int32_div(x: Int32, y: Int32): Int32\nlet z: Int32 = __int32_div(1, 0)\n",
    );
    for input in ["", "1\nlet q = 2\nq\n"] {
        let (out, err, code) = repl_err(&["--prelude", &rt], input);
        assert_eq!(
            (out.as_str(), err.as_str()),
            ("", "実行時エラー: ゼロ除算です\n")
        );
        assert_eq!(code, Some(3));
    }
    let te = temp_file("repl_prelude_type.kel", "newtype T = A\nnewtype T = B\n");
    let (out, err, code) = repl_err(&["--prelude", &te], "1\n");
    assert_eq!(out, "");
    assert!(
        err.ends_with("型エラー: 標準環境の newtype T は再宣言できません\n"),
        "{err}"
    );
    assert_eq!(code, Some(1));
}

/// トップレベルの `Print` は、プレリュードの `with_stdout` の定義によらず、標準出力に出力する。
/// `with_stdout` を取り除いたプレリュードと、`with_stdout` が出力を書き換えるプレリュードで確かめる。
#[test]
fn トップレベルの_print_はプレリュードの_with_stdout_に依らない() {
    let src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../diktor/lib/prelude.kel"),
    )
    .unwrap();
    let ws = "let with_stdout[A, E](body: () => A @ {Print, Console extends E}): A @ {Console extends E} =\n  \
              body() handle {\n    case print(message) => resume(perform write(message))\n    case return(x) => x\n  }\n";
    assert!(src.contains(ws));
    let input = "println(\"x\")\nlet f(): Unit @ Print = println(\"y\")\nf()\n";
    let want = "x\nf : () => {} @ {Print} = <fn>\ny\n";
    let none = temp_file("repl_prelude_nows.kel", &src.replace(ws, ""));
    let other = temp_file(
        "repl_prelude_ows.kel",
        &src.replace(
            ws,
            &ws.replace("perform write(message)", "perform write(\"[\" + message)"),
        ),
    );
    for p in [none, other] {
        let (out, code) = repl(&["--prelude", &p], input);
        assert_eq!(out, want, "{p}");
        assert_eq!(code, Some(0));
    }
}

/// 前の入力の module の中の値と同じ名前のトップレベルの値を宣言できる。前の入力の関数は、前に指していた宣言を指し続ける。
#[test]
fn 前の入力の_module_の値と同じ名前のトップレベルの値を宣言できる() {
    check(
        "module B { pub let v: Int32 = 1; pub let g(): Int32 @ {} = v }\nmodule A { pub let v: Int32 = 2 }\nlet v = 3\nB.g()\nv\n",
        "B.v : Int32 = 1\nB.g : () => Int32 @ {} = <fn>\nA.v : Int32 = 2\nv : Int32 = 3\n_ : Int32 = 1\n_ : Int32 = 3\n",
    );
}

/// 標準入力が閉じていれば、終了コード 74 で終了する。
/// `--strict-exhaustive` と、kconform のバックエンドのペアが渡すオプション(`--backend` など)は、受け付けて無視する。
#[test]
fn 標準入力と受けて捨てる旗() {
    let k = env!("CARGO_BIN_EXE_keleut");
    let r = Command::new("sh")
        .arg("-c")
        .arg(format!("exec '{k}' repl <&-"))
        .output()
        .unwrap();
    assert_eq!(r.status.code(), Some(74));
    assert_eq!(
        String::from_utf8_lossy(&r.stderr),
        "keleut: 標準入力を読めません: Bad file descriptor\n"
    );
    let (out, code) = repl(&["--strict-exhaustive", "--backend", "wasm"], "1\n");
    assert_eq!((out.as_str(), code), ("_ : Int32 = 1\n", Some(0)));
}

/// スレッドを作れないような資源の不足は、入力のエラーではない。
/// そこで、診断を標準エラーに書き、セッションを終了コード 70 で終了する。
///
/// 既定のスタックでは、木の深さから見積もったサイズで再試行して起動できることがある。
/// 仮想メモリの上限 512 MiB を超える 1 GiB を明示し、フロントエンドのスレッド作成を失敗させる。
/// 診断は OS ごとに異なる部分の手前まで照合する。
#[test]
fn 資源の不足でセッションを_70_で終える() {
    let k = env!("CARGO_BIN_EXE_keleut");
    let mut ch = Command::new("sh")
        .arg("-c")
        .arg(r#"ulimit -v 524288 && exec "$0" repl --no-prelude --native-stack 1g"#)
        .arg(k)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // 子プロセスは入力を読む前に終わることがあるので、書き込みの失敗(EPIPE)は見ない。
    let _ = ch.stdin.take().unwrap().write_all(b"1 + 1\nlet x = 2\nx\n");
    let r = ch.wait_with_output().unwrap();
    assert_eq!(r.status.code(), Some(70));
    assert_eq!(String::from_utf8_lossy(&r.stdout), "");
    let err = String::from_utf8_lossy(&r.stderr);
    assert!(
        err.starts_with("keleut: フロントエンドのスレッドを作れません: "),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
}

/// 入れ子が KIR の上限を超えた入力は、`処理系の限度` の行を書いて受理せず、後の入力の処理を続ける。
#[test]
fn kir_の入れ子の限度を超えた入力は受理しない() {
    let n = 100_000;
    let e = format!("{}1{}", "1 + (".repeat(n), ")".repeat(n));
    let input = format!("let y = 1\nlet x = {e}\necholn(show(y))\nx + y\n");
    check(
        &input,
        "y : Int32 = 1\n<stdin>: 処理系の限度: KIR の書き出しで入れ子が深すぎます\n1\n\
         ! <stdin>:4:1: 型エラー: 未束縛の変数: x\n",
    );
}

/// `let x1 = 1 + 1` から `let xN = N + 1` までの N 行の入力。
fn chain(n: usize) -> String {
    (1..=n).map(|i| format!("let x{i} = {i} + 1\n")).collect()
}

/// 入力ごとに検証して LIR に変換する量は、それまでの入力の個数によらない。
///
/// `KELEUT_REPL_STATS=1` を設定すると、`keleut repl` は入力ごとに、検証した KIR の関数とグローバルの個数、LIR に変換して得た関数の個数を、
/// `+追加した個数/総数` の形式で標準エラーに書く。
/// 同じ形の入力では、追加した個数はどの入力でも同じで、総数だけが増える。
#[test]
fn 入力ごとに足した単位だけを検証して下ろす() {
    let mut c = Command::new(env!("CARGO_BIN_EXE_keleut"));
    c.arg("repl")
        .env("KELEUT_REPL_STATS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut ch = c.spawn().unwrap();
    ch.stdin
        .take()
        .unwrap()
        .write_all(chain(200).as_bytes())
        .unwrap();
    let r = ch.wait_with_output().unwrap();
    assert_eq!(r.status.code(), Some(0));
    let out = String::from_utf8_lossy(&r.stdout);
    assert!(out.ends_with("x200 : Int32 = 201\n"), "{out}");
    let err = String::from_utf8_lossy(&r.stderr);
    // 1 行目はプレリュード、続く 200 行が入力である。
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 201, "{err}");
    let parse = |l: &str| -> Vec<(usize, usize)> {
        l.trim_start_matches("keleut-repl-stats: ")
            .split(' ')
            .map(|kv| {
                let v = kv.split_once("=+").unwrap().1;
                let (a, b) = v.split_once('/').unwrap();
                (a.parse().unwrap(), b.parse().unwrap())
            })
            .collect()
    };
    let first = parse(lines[1]);
    let mut prev = first.clone();
    for l in &lines[2..] {
        let x = parse(l);
        for (k, ((add, total), (add0, _))) in x.iter().zip(&first).enumerate() {
            assert_eq!(add, add0, "{l}");
            assert_eq!(*total, prev[k].1 + add, "{l}");
        }
        prev = x;
    }
}

/// 入力 `make(n)` の処理時間が `n` に比例することを確かめる。
///
/// 入力ごとに、それまでの入力の個数に比例する時間がかかると、3 倍の入力に 9 倍の時間がかかる。
/// 比例していれば 3 倍である。
/// 並行して実行されるほかのテストによる変動を見込んで、6 倍未満であることを確かめる。
/// `last(n)` は、`make(n)` の出力の末尾の文字列である。
fn scales_linearly(n: usize, make: impl Fn(usize) -> String, last: impl Fn(usize) -> String) {
    let time = |n: usize| {
        let input = make(n);
        let t = std::time::Instant::now();
        let (out, code) = repl(&[], &input);
        let d = t.elapsed();
        assert_eq!(code, Some(0));
        let want = last(n);
        assert!(out.ends_with(&want), "{want:?} で終わらない: {:?}", {
            let k = out.len().saturating_sub(300);
            &out[out.floor_char_boundary(k)..]
        });
        d
    };
    let t1 = time(n).min(time(n));
    let t3 = time(3 * n).min(time(3 * n));
    let ratio = t3.as_secs_f64() / t1.as_secs_f64();
    assert!(
        ratio < 6.0,
        "{n} 個 {t1:?}、{} 個 {t3:?}(比 {ratio:.2})",
        3 * n
    );
}

/// 値を束縛する入力を、入力の個数に比例する時間で処理する。
#[test]
fn 入力の数に比例する時間で処理する() {
    let n = if cfg!(debug_assertions) { 300 } else { 1000 };
    scales_linearly(n, chain, |n| format!("x{n} : Int32 = {}\n", n + 1));
}

/// 型を宣言する入力と、型エラーの入力と、`:type` の入力が続いても、入力の個数に比例する時間で処理する。
///
/// 型検査の文脈のマークは宣言表と名前の表をコピーせず、受理しなかった入力のためにノードの番号の表を拡張し直すこともない。
/// 1 つの宣言の後に、実行しない入力(型エラーと `:type`)を 10 個置く。
/// 宣言表のサイズに比例する処理が入力ごとにあれば、その時間が目立つようにするためである。
#[test]
fn 宣言と受理しない入力も入力の数に比例する時間で処理する() {
    let n = if cfg!(debug_assertions) { 200 } else { 1000 };
    let make = |n: usize| -> String {
        let mut s = String::new();
        for i in 1..=n {
            s.push_str(&format!("newtype T{i} = T{i}(Int32)\n"));
            for _ in 0..5 {
                s.push_str(&format!("let r = T{i}(1) + 1\n:type T{i}(1)\n"));
            }
        }
        s
    };
    scales_linearly(n, make, |n| format!("T{n}\n"));
}

/// 型エラーの入力だけが続いても、入力の個数に比例する時間で処理する。
/// 受理しなかった入力のために、ノードの番号の表を拡張し直さないことを確かめる。
#[test]
fn 型エラーの入力だけが続いても入力の数に比例する時間で処理する() {
    let n = if cfg!(debug_assertions) { 1000 } else { 5000 };
    let make = |n: usize| -> String {
        (1..=n)
            .map(|i| format!("let y{i} = 1 + \"a\"\n"))
            .collect::<String>()
            + "echoln(\"end\")\n"
    };
    scales_linearly(n, make, |_| "end\n".to_string());
}

/// 仮想メモリを `ulimit -v` で `kib` KiB に制限し、`keleut repl ARGS` に `input` を読ませる。
#[cfg(target_os = "linux")]
fn repl_ulimit(kib: u64, args: &str, input: &str) -> Output {
    let mut c = Command::new("sh");
    c.arg("-c")
        .arg(format!("ulimit -v {kib} && exec \"$0\" repl {args}"))
        .arg(env!("CARGO_BIN_EXE_keleut"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    feed(c.spawn().unwrap(), input)
}

/// 仮想メモリを制限しているとき(`ulimit -v`)も、実行スレッドと LIR への変換のスレッドのスタックを縮めてセッションを続ける。
///
/// LIR への変換のスレッドのスタックは、検証が実際に使った入れ子の上限に必要なサイズにする。
/// 実行スレッドのスタックを縮めなければ、`ulimit -v 1000000` では実行スレッド(約 1.1 GB)を作れず、終了コード 70 で終了する。
/// `keleut repl` はフロントエンドのスレッドを上限に合わせて縮めないので、`--native-stack 64m` で小さくしておく。
/// デバッグビルドの既定のサイズでは、上限が 3,000,000 KiB でもフロントエンドのスレッドを作れない。
/// このテストの入力は、リリースビルドでもデバッグビルドでも、上限が 600,000 KiB 以上なら終了コード 0 で終了し、
/// 500,000 KiB では `処理系の限度` の行を書いて終了コード 1 で終了する。
#[cfg(target_os = "linux")]
#[test]
fn 仮想メモリの上限の下でも実行と下ろしのスレッドを縮めて続ける() {
    let r = repl_ulimit(1_000_000, "--native-stack 64m", "let x = 1\nx + 1\n");
    assert_eq!(
        String::from_utf8_lossy(&r.stdout),
        "x : Int32 = 1\n_ : Int32 = 2\n",
        "{}",
        String::from_utf8_lossy(&r.stderr)
    );
    assert_eq!(r.status.code(), Some(0));
}

/// 実行時エラーになった入力のグローバルの値は、GC ルートから外す。
///
/// 30 万要素のリストを束縛してからゼロ除算の実行時エラーになる入力を、40 回続ける。
/// リストは 1 回につき約 9 MiB で、値が残れば合計は約 370 MiB になる。
/// スレッドのスタックのサイズはビルドの種類で変わるので、先に、同じ入力を 1 回だけ読ませるセッションを
/// 最後まで処理できる仮想メモリの上限を、64 MiB 刻みで探す。
/// その上限に 160 MiB を足した値を上限にして、40 回の入力を最後まで処理できることを、`--gc-stress` を付けた場合と付けない場合の両方で確かめる。
/// 値が残れば、メモリの使用量がこの上限を超える。
#[cfg(target_os = "linux")]
#[test]
fn 実行時エラーで止まった入力の値は回収する() {
    const MK: &str = "let rec mk(n: Int32, acc: List[Int32]): List[Int32] = if n == 0 then acc else mk(n - 1, Cons(n, acc))\n";
    const FAIL: &str = "let b = mk(300000, Nil); 1 / 0\n";
    let session = |k: usize| format!("{MK}{}mk(3, Nil)\n", FAIL.repeat(k));
    let want = |k: usize| {
        format!(
            "mk : (Int32, List[Int32]) => List[Int32] = <fn>\n{}_ : List[Int32] = [1, 2, 3]\n",
            "実行時エラー: ゼロ除算です\n".repeat(k)
        )
    };
    let ok = |kib: u64, args: &str, k: usize| {
        let r = repl_ulimit(kib, args, &session(k));
        r.status.code() == Some(0) && String::from_utf8_lossy(&r.stdout) == want(k)
    };
    for args in ["--native-stack 64m", "--native-stack 64m --gc-stress"] {
        // 入力が 1 回のセッションを処理できる最小の上限を、二分探索で探す。
        let step = 65536;
        let (mut lo, mut hi) = (0u64, 512 * step);
        assert!(ok(hi, args, 1), "上限 {hi} KiB でも通らない");
        while hi - lo > step {
            let mid = (lo + hi) / 2;
            if ok(mid, args, 1) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let limit = hi + 160 * 1024;
        let r = repl_ulimit(limit, args, &session(40));
        assert_eq!(
            String::from_utf8_lossy(&r.stdout),
            want(40),
            "{args}、上限 {limit} KiB: {}",
            String::from_utf8_lossy(&r.stderr)
        );
        assert_eq!(r.status.code(), Some(0));
    }
}

/// 前の入力のエフェクト、関数、ハンドラ、インスタンスを、後の入力から使う。
#[test]
fn 入力をまたいでエフェクトとインスタンスを使う() {
    check(
        "effect Log = { log: (String) => Unit }\n\
         let say(s: String): Unit @ {Log} = perform log(s)\n\
         let withlog(body: () => Unit @ {Log}): Unit @ Console = body() handle { case log(s) => { echoln(\"L \" + s); resume() } }\n\
         withlog(fn() => { say(\"a\"); say(\"b\") })\n\
         type class Sz[X] { val sz: (X) => Int32 }\n\
         type instance Sz[String] { let sz(s: String): Int32 = 5 }\n\
         let usesz[A: Sz](x: A): Int32 = Sz.sz(x) + 1\n\
         newtype Box = Box(Int32)\n\
         type instance Sz[Box] { let sz(b: Box): Int32 = b match { case Box(n) => n } }\n\
         usesz(Box(41)) + usesz(\"q\")\n\
         Some(Box(2))\n",
        "say : (String) => {} @ {Log} = <fn>\n\
         withlog : (() => {} @ {Log}) => {} @ {Console} = <fn>\n\
         L a\nL b\n\
         usesz : [A: Sz] (A) => Int32 = <fn>\n\
         _ : Int32 = 48\n\
         _ : Option[Box] = Some(Box(2))\n",
    );
}

/// プレリュードのないセッションで、後の入力が初めて `handle` を書く。
/// このとき、ハンドラのフレームになる関数を、セッションの途中でプログラムに追加する。
#[test]
fn 後の入力で初めて_handle_を書く() {
    let (out, code) = repl(
        &["--no-prelude"],
        "let a = 1\neffect Ask = { ask: () => Int32 }\n\
         let q(): Int32 @ {Ask} = perform ask() + a\n\
         let v = q() handle { case ask() => resume(41) }\n\
         { q() + q() } handle { case ask() => resume(10) }\n",
    );
    assert_eq!(
        out,
        "a : Int32 = 1\nq : () => Int32 @ {Ask} = <fn>\nv : Int32 = 42\n_ : Int32 = 22\n"
    );
    assert_eq!(code, Some(0));
}

/// 前の入力が実行時に作ったレコードのシェイプと、後の入力の式に書いたレコードのシェイプは、同じシェイプ表を使う。
/// 前の入力が作った大きな値は、グローバルが GC ルートになるので、後の入力の確保が起こす GC で解放されない。
#[test]
fn 前の入力の形と値を後の入力で使う() {
    let input = "let with_q[R](p: {extends R}): {q: Int32 extends R} = { q = 5 extends p }\n\
         let t1 = with_q({ aa = 1, bb = \"s\" })\n\
         let t3 = { q = 9, aa = 3, bb = \"t\" }\n\
         let same(x: {q: Int32, aa: Int32, bb: String}, y: {q: Int32, aa: Int32, bb: String}): Boolean = x == y\n\
         same(t1, { q = 5, aa = 1, bb = \"s\" })\n\
         let rec build(i: Int32, acc: List[Int32]): List[Int32] = if i == 0 then acc else build(i - 1, Cons(i, acc))\n\
         let big = build(20000, Nil)\n\
         let rec churn(i: Int32): Int32 = if i == 0 then 0 else { let x = Cons(i, Cons(i, Nil)); churn(i - 1) }\n\
         churn(100000)\n\
         let rec sum(l: List[Int32]): Int32 = l match { case Nil => 0 case Cons(h, t) => h + sum(t) }\n\
         sum(big)\n";
    let want = "with_q : ({extends R1}) => {q: Int32 extends R1} = <fn>\n\
         t1 : {q: Int32, aa: Int32, bb: String} = {q = 5, aa = 1, bb = \"s\"}\n\
         t3 : {q: Int32, aa: Int32, bb: String} = {q = 9, aa = 3, bb = \"t\"}\n\
         same : ({q: Int32, aa: Int32, bb: String}, {q: Int32, aa: Int32, bb: String}) => Boolean = <fn>\n\
         _ : Boolean = true\n\
         build : (Int32, List[Int32]) => List[Int32] = <fn>\n";
    for args in [&[][..], &["--gc-stress"][..]] {
        let (out, code) = repl(args, input);
        assert_eq!(code, Some(0));
        assert!(out.starts_with(want), "{args:?}\n{out}");
        assert!(
            out.ends_with(
                "churn : (Int32) => Int32 = <fn>\n_ : Int32 = 0\n\
                 sum : (List[Int32]) => Int32 = <fn>\n_ : Int32 = 200010000\n"
            ),
            "{args:?}"
        );
    }
}

/// コーパスの全件を比較する 2 つのテストを、1 つずつ順に実行するためのロック。
///
/// どちらのテストもコーパスの全件で keleut を起動し、keleut のプロセスはそれぞれ大きなスタックのスレッドを作る。
/// 2 つのテストを並行して実行すると資源を奪い合うので、このロックで防ぐ。
static CORPUS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 結果が一致しなかった 1 件について、diktor と keleut の標準出力、標準エラー、終了コードを文字列にする。
///
/// keleut の標準エラーに内部エラー(スレッドを作れないなど)があれば、先頭に目印 `[keleut の内部エラー] ` を付ける。
fn describe(f: &Path, d: &Output, k: &Output) -> String {
    let kerr = String::from_utf8_lossy(&k.stderr);
    let mark = if kerr.contains("keleut: 内部エラー") || kerr.contains("スレッドを作れません")
    {
        "[keleut の内部エラー] "
    } else {
        ""
    };
    format!(
        "{mark}{}\n  diktor: {:?}\n    stdout={:?}\n    stderr={:?}\n  keleut: {:?}\n    stdout={:?}\n    stderr={:?}",
        f.display(),
        d.status,
        String::from_utf8_lossy(&d.stdout),
        String::from_utf8_lossy(&d.stderr),
        k.status,
        String::from_utf8_lossy(&k.stdout),
        kerr,
    )
}

/// 行が REPL の表示の行(`名前 : 型 = 値`)なら、値の表記が始まる位置を返す。
///
/// 行が `名前 : ` で始まるとき、` : ` の後ろを、文字列を読み飛ばし、括弧の深さを数えながら走査し、括弧の外にある最初の ` = ` を探す。
fn repl_value_start(l: &[u8]) -> Option<usize> {
    let colon = l.windows(3).position(|w| w == b" : ")?;
    if colon == 0 || l[..colon].contains(&b' ') {
        return None;
    }
    let mut depth = 0usize;
    let mut i = colon + 3;
    while i < l.len() {
        match l[i] {
            b'"' => {
                i += 1;
                while i < l.len() && l[i] != b'"' {
                    i += if l[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.checked_sub(1)?,
            b' ' if depth == 0 && l[i..].starts_with(b" = ") => return Some(i + 3),
            _ => {}
        }
        i += 1;
    }
    None
}

/// REPL の標準出力の各行で、IRSpec 付録 B の `<値>` と、表示の行の値に含まれるレコードのフィールドを並べ替える。
///
/// 表示の行では、` = ` の後ろに `kconform::fieldsort::sort_value` を適用する。
/// 打ち切った表記がレコードを含むときは、代わりに `drop_cut_record` を適用する。
/// それ以外の行には `sort_line` を適用する。
/// 読み取れない値は変えない。
/// 表示の行をこのように扱うのはこのテストだけで、kconform の正規化には含めない。
fn sort_repl(out: &[u8]) -> Vec<u8> {
    use kconform::fieldsort::{drop_cut_record, sort_line, sort_value};
    let mut v = Vec::with_capacity(out.len());
    for (i, l) in out.split(|&b| b == b'\n').enumerate() {
        if i > 0 {
            v.push(b'\n');
        }
        match repl_value_start(l) {
            Some(at) => match drop_cut_record(&l[at..]).or_else(|| sort_value(&l[at..])) {
                Some(x) => {
                    v.extend_from_slice(&l[..at]);
                    v.extend_from_slice(&x);
                }
                None => v.extend_from_slice(l),
            },
            None => v.extend_from_slice(&sort_line(l)),
        }
    }
    v
}

#[test]
fn repl_の表示の行を並べ替える() {
    let s = |x: &str| String::from_utf8(sort_repl(x.as_bytes())).unwrap();
    assert_eq!(
        s("t : {y: String, x: Boolean, x: Int32} = {y = \"t\", x = true, x = 1}\n"),
        "t : {y: String, x: Boolean, x: Int32} = {x = true, x = 1, y = \"t\"}\n"
    );
    assert_eq!(
        s(
            "f : ({b: Int32, a: Int32}) => Int32 = <fn>\n_ : (Int32, {q: Int32, p: Int32}) = (1, {q = 2, p = 3})"
        ),
        "f : ({b: Int32, a: Int32}) => Int32 = <fn>\n_ : (Int32, {q: Int32, p: Int32}) = (1, {p = 3, q = 2})"
    );
    // 表示の行でない行は `sort_line` の規則に従う。
    assert_eq!(s("{b = 1, a = 2}"), "{b = 1, a = 2}");
    assert_eq!(
        s("実行時エラー: パターンに値が一致しません: {b = 1, a = 2}"),
        "実行時エラー: パターンに値が一致しません: {a = 2, b = 1}"
    );
    // 読み取れない値は変えない。
    assert_eq!(s("x : Int32 = {b = 1, a"), "x : Int32 = {b = 1, a");
    // レコードを含む打ち切った表記は、最初のレコードより後ろを除く。
    assert_eq!(
        s("x : {b: String, a: Int32} = {b = \"bb…(以下省略)"),
        "x : {b: String, a: Int32} = {…(以下省略)"
    );
    assert_eq!(
        s("x : List[Int32] = Cons(1, …(以下省略)"),
        "x : List[Int32] = Cons(1, …(以下省略)"
    );
}

#[test]
fn 長い値の表示を打ち切ってもセッションは続く() {
    // フィールドを 300 個持つレコードを、内側に深く重ねる。
    // 順序の表を共有しないと、使うメモリが深さとフィールドの数の積になる。
    let fields = |x: &str| -> String { (0..299).map(|i| format!(", a{i}{x}")).collect() };
    let input = format!(
        "newtype R = End | R({{z: R{}}})\n\
         let rec mk(n: Int32, t: R): R = if n == 0 then t else mk(n - 1, R({{z = t{}}}))\n\
         let x = mk(20000, End)\n\
         1 + 1\n",
        fields(": Int32"),
        fields(" = 0"),
    );
    let (out, code) = repl(&[], &input);
    assert_eq!(code, Some(0));
    let x = out.lines().find(|l| l.starts_with("x : ")).unwrap();
    assert!(
        x.starts_with("x : R = R({z = R({z = R({z = "),
        "{}",
        &x[..60]
    );
    assert!(x.ends_with("…(以下省略)"));
    assert_eq!(
        x.len(),
        "x : R = ".len() + keleut_rt::show::SHOW_LIMIT + keleut_rt::show::SHOW_CUT.len()
    );
    assert_eq!(out.lines().last(), Some("_ : Int32 = 2"));
}

/// `KELEUT_DIKTOR` があれば、その diktor を返す。
fn diktor() -> Option<PathBuf> {
    std::env::var_os("KELEUT_DIKTOR").map(PathBuf::from)
}

fn corpus() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/corpus");
    let mut v = Vec::new();
    for d in std::fs::read_dir(&root).unwrap() {
        let d = d.unwrap().path();
        if d.is_dir() {
            for f in std::fs::read_dir(&d).unwrap() {
                let f = f.unwrap().path();
                if f.extension().is_some_and(|e| e == "kel") {
                    v.push(f);
                }
            }
        }
    }
    v.sort();
    v
}

#[test]
fn コーパスを_repl_に読ませて_diktor_と比べる() {
    let Some(dk) = diktor() else {
        return;
    };
    let _g = CORPUS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut bad = Vec::new();
    for f in corpus() {
        let src = std::fs::read_to_string(&f).unwrap_or_default();
        let dir = f.parent().unwrap();
        let mut c = Command::new(&dk);
        c.arg("--repl")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut ch = c.spawn().unwrap();
        ch.stdin.take().unwrap().write_all(src.as_bytes()).unwrap();
        let d = ch.wait_with_output().unwrap();
        let k = keleut_in(Some(dir), &["repl"], &src);
        // レコードのフィールドを表示する順は処理系が決めてよいので、並べ替えてから比較する。
        let out_differs = d.stdout != k.stdout && sort_repl(&d.stdout) != sort_repl(&k.stdout);
        if out_differs || d.status.code() != k.status.code() {
            bad.push(describe(&f, &d, &k));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn コーパスを_frontend_rust_で実行して_diktor_と比べる() {
    let Some(dk) = diktor() else {
        return;
    };
    let _g = CORPUS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut bad = Vec::new();
    for f in corpus() {
        let dir = f.parent().unwrap();
        let name = f.file_name().unwrap().to_str().unwrap();
        let d = Command::new(&dk)
            .arg(name)
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let k = Command::new(env!("CARGO_BIN_EXE_keleut"))
            .args(["run", "--frontend", "rust", name])
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        if d.stdout != k.stdout || d.status.code() != k.status.code() {
            bad.push(describe(&f, &d, &k));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn frontend_rust_の終了状態() {
    let d = std::env::temp_dir().join(format!("keleut-repl-cmd-front-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let run = |src: &str, extra: &[&str]| {
        std::fs::write(d.join("a.kel"), src).unwrap();
        let mut a = vec!["run", "--frontend", "rust"];
        a.extend_from_slice(extra);
        a.push("a.kel");
        let r = Command::new(env!("CARGO_BIN_EXE_keleut"))
            .args(&a)
            .current_dir(&d)
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&r.stdout).into_owned(),
            String::from_utf8_lossy(&r.stderr).into_owned(),
            r.status.code(),
        )
    };
    assert_eq!(
        run("echoln(\"hi\")\n", &[]),
        ("hi\n".into(), String::new(), Some(0))
    );
    let (_, e, c) = run("let x: Int32 = \"s\"\n", &[]);
    assert_eq!(c, Some(1));
    assert!(e.contains("型エラー"), "{e}");
    let (_, e, c) = run("let x = (\n", &[]);
    assert_eq!(c, Some(2));
    assert!(e.contains("構文エラー"), "{e}");
    assert_eq!(run("echoln(show(1 / 0))\n", &[]).2, Some(3));
    let src =
        "newtype T = A | B\nlet f(t: T): Int32 = t match { case A => 1 }\necholn(show(f(A)))\n";
    assert_eq!(run(src, &[]).2, Some(0));
    assert_eq!(run(src, &["--strict-exhaustive"]).2, Some(1));
    std::fs::remove_dir_all(&d).unwrap();
}
