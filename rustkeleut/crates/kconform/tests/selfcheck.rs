//! kconform の自己検査である。
//!
//! 本物の diktor の代わりに小さな `sh` のスクリプトを置き、cram の読み取り、shim を通る呼び出し、期待出力との比較を確かめる。

use std::path::{Path, PathBuf};
use std::process::Command;

/// テストごとに作る一時ディレクトリである。
/// ドロップすると内容ごと削除する。
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let p =
            std::env::temp_dir().join(format!("kconform-selfcheck-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 偽の diktor である。
/// 引数を標準出力に書き、引数に `fail.kel` があれば型エラーの行を標準エラーに書いて終了コード 3 で終了する。
/// 標準出力が閉じていれば 74 で終了する。
const FAKE: &str = "#!/bin/sh\n\
printf 'fake %s\\n' \"$*\" 2>/dev/null || exit 74\n\
case \"$*\" in *fail.kel*) echo 'x.kel:1:1: 型エラー: 偽の誤り' >&2; exit 3 ;; esac\n";

fn setup(d: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let fake = d.join("bin/diktor");
    std::fs::create_dir_all(fake.parent().unwrap()).unwrap();
    std::fs::write(&fake, FAKE).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    fake
}

fn kconform(d: &Path, fake: &Path, args: &[&str]) -> (i32, String) {
    kconform_with_path(d, fake, args, None)
}

/// `path` があれば、それを PATH にして kconform を動かす。
fn kconform_with_path(
    d: &Path,
    fake: &Path,
    args: &[&str],
    path: Option<&std::ffi::OsStr>,
) -> (i32, String) {
    // サブコマンドは、ここで追加するオプション(`--root` など)より前に置く。
    let (sub, rest) = match args.first() {
        Some(&s) if !s.starts_with('-') && !s.contains('/') => (vec![s], &args[1..]),
        _ => (vec![], args),
    };
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_kconform"));
    cmd.args(sub)
        .arg("--root")
        .arg(d)
        .arg("--diktor")
        .arg(fake)
        .arg("--known-diffs")
        .arg(d.join("known-diffs.toml"))
        .args(rest)
        .env("TMPDIR", d);
    if let Some(p) = path {
        cmd.env("PATH", p);
    }
    let out = cmd.output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

const GOOD: &str = "注釈の行。

  $ diktor a.kel
  fake a.kel
  $ diktor fail.kel
  fake fail.kel
  x.kel:1:1: 型エラー: 偽の誤り
  [3]
  $ x=1
  $ echo $x; pwd
  1
  $TESTCASE_ROOT
  $ cat > b.kel <<'EOF'
  > diktor
  > EOF
  $ diktor b.kel >&-; echo \"exit: $?\"
  exit: 74
  $ printf 'a\\n' | diktor --repl | cat
  fake --repl
  $ printf 'x\\n$\\ny\\n'
  x
  $
  y
  $ exit 5
  ***** UNREACHABLE *****
  $ echo never
  ***** UNREACHABLE *****
";

#[test]
fn 記録どおりなら差は無く_shim_を通る() {
    let d = Dir::new("good");
    let fake = setup(&d.0);
    std::fs::write(d.0.join("good.t"), GOOD).unwrap();
    let t = d.0.join("good.t");
    let (code, out) = kconform(
        &d.0,
        &fake,
        &["--pairs", "dk", "--check-shim", t.to_str().unwrap()],
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("差分 0 件"), "{out}");
    assert!(out.contains("shim の呼び出し 4 回"), "{out}");
    assert!(
        out.contains("diktor を含むコマンド 4 個のうち shim を通らないもの 0 個"),
        "{out}"
    );
}

/// dune 3.21.1 の cram が promote した内容である。
/// dune の cram は、改行の直前の CR を 1 つだけ取り除き、行の途中の CR と、出力の最後にあって改行が続かない CR は残す。
const CR: &str = "  $ printf \"a\\rb\\n\"\n  a\rb\n  $ printf \"x\\r\\r\\n\"\n  x\r\n  $ printf \"y\\r\"\n  y\r\n  $ printf \"\\r\\n\\r\\n\"\n  \n  \n";

#[test]
fn 出力の_cr_を_dune_と同じに扱う() {
    let d = Dir::new("cr");
    let fake = setup(&d.0);
    let t = d.0.join("cr.t");
    std::fs::write(&t, CR).unwrap();
    let (code, out) = kconform(&d.0, &fake, &["expect", t.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("差分 0 件"), "{out}");
}

/// dune 3.21.1 の cram が promote した内容である。
/// dune の cram は、シェルのエラーメッセージの先頭に付くスクリプトの位置と、端末の色の指定を、出力から取り除く。
const SHELL_MESSAGES: &str = "シェルの誤りと色。

  $ nosuchcmd_xyz
  nosuchcmd_xyz: command not found
  [127]
  $ echo hi > /nonexistent/dir/f
  /nonexistent/dir/f: No such file or directory
  [1]
  $ printf '\\033[31mred\\033[0m \\033[1;32mbold\\033[0m\\n'
  red bold
  $ cd /nonexistent_dir_xyz
  cd: /nonexistent_dir_xyz: No such file or directory
  [1]
  $ echo ok
  ok
";

/// PATH の `sh` が bash なら真を返す。
/// kconform は `.t` のコマンドを PATH の `sh` で実行する。
fn sh_is_bash() -> bool {
    let out = Command::new("sh")
        .arg("-c")
        .arg("echo \"${BASH_VERSION:+bash}\"")
        .output()
        .unwrap();
    out.stdout.starts_with(b"bash")
}

/// `sh` という名前で bash を指すリンクだけを持つディレクトリを作り、それを先頭に置いた PATH を返す。
/// bash が PATH になければパニックする。
fn path_with_bash_as_sh(d: &Path) -> std::ffi::OsString {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let bash = std::env::split_paths(&path)
        .map(|p| p.join("bash"))
        .find(|p| p.is_file())
        .expect("PATH に bash がない");
    let dir = d.join("bash-as-sh");
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&bash, dir.join("sh")).unwrap();
    std::env::join_paths(std::iter::once(dir).chain(std::env::split_paths(&path))).unwrap()
}

/// シェルのエラーメッセージと終了コードは、`sh` の実装ごとに違う。
/// dune の cram が書いた [`SHELL_MESSAGES`] は bash のものなので、`sh` を bash にした PATH で動かして 1 字まで比べる。
/// dune と同じ結果になることは、これで確かめる。
/// PATH の `sh` が bash でないときは、その `sh` でも動かし、シェルに依らない性質を確かめる。
/// 期待出力を目印の行にした `.t` を `--promote` で書き直させる。
/// 確かめるのは、目印の行が実際の出力に置き換わったこと、コマンドごとのスクリプトのパスがどの行にも残らないこと、
/// 色の指定が除かれること、失敗する 3 つのコマンドが 0 でない終了コードの行を持つことである。
/// 書き直した `.t` をもう一度の実行と比べることはしない。
/// dash は、組み込みコマンド `cd` の誤りの行に実行ごとに変わるスクリプトのパスを付け、kconform も dune もそれを除かないからである。
#[test]
fn シェルの誤りの位置と色の指定を_dune_と同じに除く() {
    let d = Dir::new("shellmsg");
    let fake = setup(&d.0);
    let t = d.0.join("shellmsg.t");
    std::fs::write(&t, SHELL_MESSAGES).unwrap();
    let path = path_with_bash_as_sh(&d.0);
    let (code, out) =
        kconform_with_path(&d.0, &fake, &["expect", t.to_str().unwrap()], Some(&path));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("差分 0 件"), "{out}");
    if sh_is_bash() {
        return;
    }
    // 各コマンドの期待出力を、どのシェルも出さない目印の 1 行にする。
    const MARK: &str = "KCONFORM_SELFCHECK_MARK";
    let mut src = String::new();
    for l in SHELL_MESSAGES.lines() {
        if l.starts_with("  $ ") {
            src.push_str(&format!("{l}\n  {MARK}\n"));
        } else if !l.starts_with("  ") {
            src.push_str(&format!("{l}\n"));
        }
    }
    std::fs::write(&t, src).unwrap();
    // 書き直す前の期待出力と比べた結果が終了コードになるので、この実行の終了コードは見ない。
    let (_, out) = kconform(&d.0, &fake, &["expect", "--promote", t.to_str().unwrap()]);
    assert!(out.contains("書き直した: "), "{out}");
    let got = std::fs::read_to_string(&t).unwrap();
    assert!(!got.contains(MARK), "{out}\n{got}");
    // コマンドごとの出力の行を集める。
    let mut blocks: Vec<(&str, Vec<&str>)> = Vec::new();
    for l in got.lines() {
        if let Some(c) = l.strip_prefix("  $ ") {
            blocks.push((c, Vec::new()));
        } else if let (Some(o), Some(b)) = (l.strip_prefix("  "), blocks.last_mut()) {
            b.1.push(o);
        }
    }
    assert_eq!(blocks.len(), 5, "{out}\n{got}");
    for (c, lines) in &blocks {
        for l in lines {
            // コマンドごとのスクリプトは、`meta/` の下の `K.sh`(K は 10 進数)である。
            let per_command = l.split("/meta/").skip(1).any(|r| {
                let n = r.bytes().take_while(u8::is_ascii_digit).count();
                n > 0 && r[n..].starts_with(".sh")
            });
            assert!(!per_command, "{c}: {l}\n{got}");
            assert!(!l.contains('\x1b'), "{c}: {l}\n{got}");
        }
    }
    for i in [0, 1, 3] {
        let (c, lines) = &blocks[i];
        let status = lines
            .last()
            .and_then(|l| l.strip_prefix('[')?.strip_suffix(']')?.parse::<u32>().ok());
        assert!(status.is_some_and(|n| n != 0), "{c}: {lines:?}\n{got}");
    }
    assert_eq!(blocks[2].1, ["red bold"], "{got}");
    assert_eq!(blocks[4].1, ["ok"], "{got}");
}

/// 時間切れになった実行には、結果の分からないコマンドがある。
/// `--promote` は、その `.t` を書き直さずに失敗として報告し、時間内に終わった `.t` だけを書き直す。
#[test]
fn 時間切れになった_t_を_promote_で書き直さない() {
    let d = Dir::new("promote-timeout");
    let fake = setup(&d.0);
    let slow = d.0.join("slow.t");
    let slow_text = "  $ echo new\n  old\n  $ sleep 60\n  $ echo new\n  new\n";
    std::fs::write(&slow, slow_text).unwrap();
    let args = ["expect", "--promote", "--timeout", "3"];
    let (code, out) = kconform(
        &d.0,
        &fake,
        &[&args[..], &[slow.to_str().unwrap()]].concat(),
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("タイムアウト"), "{out}");
    assert!(!out.contains("書き直した: "), "{out}");
    assert_eq!(std::fs::read_to_string(&slow).unwrap(), slow_text, "{out}");
    let quick = d.0.join("quick.t");
    std::fs::write(&quick, "  $ echo new\n  old\n").unwrap();
    let (_, out) = kconform(
        &d.0,
        &fake,
        &["expect", "--promote", quick.to_str().unwrap()],
    );
    assert!(out.contains("書き直した: "), "{out}");
    assert_eq!(
        std::fs::read_to_string(&quick).unwrap(),
        "  $ echo new\n  new\n",
        "{out}"
    );
}

#[test]
fn 診断の本文の違いと終了コードの違いは差分になる() {
    let d = Dir::new("diff");
    let fake = setup(&d.0);
    let t = d.0.join("diff.t");
    std::fs::write(
        &t,
        "  $ diktor fail.kel\n  fake fail.kel\n  x.kel:1:1: 型エラー: 別の本文\n  [3]\n  $ diktor a.kel\n  fake a.kel\n  [1]\n",
    )
    .unwrap();
    let (code, out) = kconform(&d.0, &fake, &["--pairs", "dk", t.to_str().unwrap()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("、差分 2 件"), "{out}");
    assert!(out.contains("正規化の前の期待出力との不一致 2 件"), "{out}");
    assert!(out.contains("diff.t:1 [dk]: 期待出力との差分"), "{out}");
    assert!(out.contains("diff.t:5 [dk]: 期待出力との差分"), "{out}");
}

/// `echoln("…")` だけを並べたプログラムを実行する、偽の処理系である。
/// 最後の引数のファイルを読み、文字列をそのまま標準出力に書く。
/// `diktor` としても `keleut run` としても使う。
const ECHOLN: &str = "#!/bin/sh\n\
if [ \"$1\" = --version ]; then echo 'backends: interp jit wasm'; exit 0; fi\n\
for f; do :; done\n\
sed -n 's/^echoln(\"\\(.*\\)\")$/\\1/p' \"$f\"\n";

/// 偽の処理系 [`ECHOLN`] を使い、`printed` を標準出力に書くプログラムの結果を、期待出力 `expected` と比較する。
/// `sub` は、kconform のサブコマンドとオプションである。
fn compare_printed(name: &str, sub: &[&str], printed: &str, expected: &str) -> (i32, String) {
    use std::os::unix::fs::PermissionsExt;
    let d = Dir::new(name);
    let bin = d.0.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    for n in ["diktor", "keleut"] {
        std::fs::write(bin.join(n), ECHOLN).unwrap();
        std::fs::set_permissions(bin.join(n), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let t = d.0.join("norm.t");
    std::fs::write(
        &t,
        format!(
            "  $ cat > n.kel <<'EOF'\n  > echoln(\"{printed}\")\n  > EOF\n  $ keleut run n.kel\n  {expected}\n"
        ),
    )
    .unwrap();
    let keleut = bin.join("keleut");
    let mut args = sub.to_vec();
    args.extend(["--keleut", keleut.to_str().unwrap(), t.to_str().unwrap()]);
    kconform(&d.0, &bin.join("diktor"), &args)
}

#[test]
fn プログラムが書いた診断と同じ形の行の違いは差分になる() {
    for (i, (printed, expected)) in [
        ("実行時エラー: A", "実行時エラー: B"),
        ("⚠ A", "⚠ B"),
        ("a.kel:1:1: 型エラー: A", "a.kel:1:1: 型エラー: B"),
        ("結果 未実装: 42", "結果 未実装: 43"),
    ]
    .into_iter()
    .enumerate()
    {
        for (mode, sub) in [("dk", &["--pairs", "dk"][..]), ("expect", &["expect"][..])] {
            let name = format!("norm-{mode}-{i}");
            // 期待出力が合っていれば、差分はない。
            let (code, out) = compare_printed(&name, sub, printed, printed);
            assert_eq!(code, 0, "{mode}: {out}");
            assert!(out.contains("、差分 0 件"), "{mode}: {out}");
            let (code, out) = compare_printed(&name, sub, printed, expected);
            assert_eq!(code, 1, "{mode}: {out}");
            assert!(out.contains("、差分 1 件"), "{mode}: {out}");
            assert!(
                out.contains(&format!("norm.t:4 [{mode}]: 期待出力との差分")),
                "{mode}: {out}"
            );
        }
    }
}

#[test]
fn フィールドの順序だけの違いは_expect_でだけ差分になる() {
    let ab = "実行時エラー: パターンに値が一致しません: {a = 1, b = 2}";
    let ba = "実行時エラー: パターンに値が一致しません: {b = 2, a = 1}";
    let (code, out) = compare_printed("order-dk", &["--pairs", "dk"], ab, ba);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("、差分 0 件"), "{out}");
    assert!(out.contains("正規化の前の期待出力との不一致 1 件"), "{out}");
    let (code, out) = compare_printed("order-expect", &["expect"], ab, ba);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("、差分 1 件"), "{out}");
}

/// 最後の引数のファイルの名前に `.diktor` か `.keleut`(自分の名前)を付けたファイルを、標準出力に書く偽の処理系である。
/// その名前にさらに `.code` を付けたファイルがあれば、その内容を終了コードにして終了する。
const CAT: &str = "#!/bin/sh\n\
if [ \"$1\" = --version ]; then echo 'backends: interp jit wasm'; exit 0; fi\n\
for f; do :; done\n\
cat \"$f.${0##*/}\"\n\
if [ -f \"$f.${0##*/}.code\" ]; then exit \"$(cat \"$f.${0##*/}.code\")\"; fi\n";

/// 偽の処理系 [`CAT`] を使い、偽の diktor が `diktor` の行を、偽の keleut が `keleut` の行を書くコマンドの結果を比較する。
/// 期待出力は、偽の diktor が書く行である。
/// `sub` は kconform のサブコマンドとオプション、`known` は既知の差分の一覧の内容である。
fn compare_writers(
    name: &str,
    sub: &[&str],
    diktor: &[&str],
    keleut: &[&str],
    known: &str,
) -> (i32, String) {
    compare_writers_with_codes(name, sub, (diktor, 0), (keleut, 0), known)
}

/// [`compare_writers`] と同じ比較を、偽の処理系の終了コードを指定して行う。
/// `diktor` と `keleut` は、それぞれの偽の処理系が書く行と終了コードである。
/// 期待出力は、偽の diktor が書く行と、0 でなければその終了コードの行である。
/// 比較するコマンドの行は、`compare_writers` より、0 でない終了コードの個数だけ後ろになる。
fn compare_writers_with_codes(
    name: &str,
    sub: &[&str],
    (diktor, diktor_code): (&[&str], i32),
    (keleut, keleut_code): (&[&str], i32),
    known: &str,
) -> (i32, String) {
    use std::os::unix::fs::PermissionsExt;
    let d = Dir::new(name);
    let bin = d.0.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    for n in ["diktor", "keleut"] {
        std::fs::write(bin.join(n), CAT).unwrap();
        std::fs::set_permissions(bin.join(n), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(d.0.join("known-diffs.toml"), known).unwrap();
    let mut src = String::new();
    for (n, ls) in [("diktor", diktor), ("keleut", keleut)] {
        src.push_str(&format!("  $ cat > n.kel.{n} <<'EOF'\n"));
        for l in ls {
            src.push_str(&format!("  > {l}\n"));
        }
        src.push_str("  > EOF\n");
    }
    for (n, code) in [("diktor", diktor_code), ("keleut", keleut_code)] {
        if code != 0 {
            src.push_str(&format!("  $ echo {code} > n.kel.{n}.code\n"));
        }
    }
    // 比較するコマンドの行は、終了コードがどちらも 0 なら `diktor.len() + keleut.len() + 5` 行目である。
    src.push_str("  $ diktor n.kel\n");
    for l in diktor {
        src.push_str(&format!("  {l}\n"));
    }
    if diktor_code != 0 {
        src.push_str(&format!("  [{diktor_code}]\n"));
    }
    let t = d.0.join("w.t");
    std::fs::write(&t, src).unwrap();
    let k = bin.join("keleut");
    let mut args = sub.to_vec();
    args.extend(["--keleut", k.to_str().unwrap(), t.to_str().unwrap()]);
    kconform(&d.0, &bin.join("diktor"), &args)
}

/// 期待出力のないコーパスのプログラムでは、書き手の違うペアの間の違いを見つけるのは、基準のペアとの比較だけである。
#[test]
fn 基準のペアとの文言の違いは差分になり_フィールドの順序だけの違いはならない() {
    let dk_ki = &["--pairs", "dk,ki"][..];
    for (i, (a, b)) in [
        ("a.kel:1:1: 型エラー: A", "a.kel:1:1: 型エラー: B"),
        ("実行時エラー: A", "実行時エラー: B"),
        ("⚠ A", "⚠ B"),
    ]
    .into_iter()
    .enumerate()
    {
        let (code, out) = compare_writers(&format!("base-{i}"), dk_ki, &[a], &[b], "");
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("w.t:7 [ki]: ペア dk との差分"), "{out}");
        assert!(out.contains("w.t:7 [ki]: 期待出力との差分"), "{out}");
        assert!(out.contains("、差分 2 件"), "{out}");
    }
    let (code, out) = compare_writers(
        "base-order",
        dk_ki,
        &["実行時エラー: パターンに値が一致しません: {a = 1, b = 2}"],
        &["実行時エラー: パターンに値が一致しません: {b = 2, a = 1}"],
        "",
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("、差分 0 件"), "{out}");
    assert!(out.contains("正規化の前の期待出力との不一致 1 件"), "{out}");
}

/// `when = "unimplemented"` の照合は、差分を見つけた比較と同じ形の行で行う。
#[test]
fn 未実装の条件の照合はフィールドの順序を_pairs_でだけ無視する() {
    let known = "[[diff]]\nfile = \"w.t\"\nline = 9\npairs = [\"*\"]\nwhen = \"unimplemented\"\nreason = \"試験\"\nledger = \"V0\"\n";
    let ab = "実行時エラー: パターンに値が一致しません: {a = 1, b = 2}";
    let ba = "実行時エラー: パターンに値が一致しません: {b = 2, a = 1}";
    let unimplemented = "keleut: 未実装: x";
    let run = |name: &str, sub: &[&str], first: &str| {
        compare_writers(name, sub, &[ab, "続き"], &[first, unimplemented], known)
    };
    let dk_ki = &["--pairs", "dk,ki"][..];
    let (code, out) = run("unimpl-pairs", dk_ki, ba);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("、差分 0 件、既知の差分 2 件"), "{out}");
    // `expect` では、前の行が 1 字まで同じときだけ該当する。
    let (code, out) = run("unimpl-expect-same", &["expect"], ab);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("、差分 0 件、既知の差分 1 件"), "{out}");
    let (code, out) = run("unimpl-expect-order", &["expect"], ba);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("、差分 1 件、既知の差分 0 件"), "{out}");
    // 前の行の文言が違えば、`--pairs` でも該当しない。
    let (code, out) = run("unimpl-text", dk_ki, "実行時エラー: B");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("、差分 2 件、既知の差分 0 件"), "{out}");
}

/// `when = "prefix"` の項目は、診断の接頭辞だけが違う差分を既知の差分にし、ほかの違いを隠さない。
#[test]
fn 接頭辞の条件の項目は本文と行数と終了コードの違いを隠さない() {
    // 比較するコマンドの行は、偽の keleut が書く行が 1 行なら 9 行目である。
    let item_at = |line: usize, when: &str| {
        format!(
            "[[diff]]\nfile = \"w.t\"\nline = {line}\npairs = [\"ki\"]\n{when}reason = \"試験\"\nledger = \"V0\"\n"
        )
    };
    let item = |when: &str| item_at(9, when);
    let prefix = item("when = \"prefix\"\n");
    let d = "diktor: ファイルを開けません: d: Is a directory";
    let k = "keleut: ファイルを開けません: d: Is a directory";
    let dk_ki = &["--pairs", "dk,ki"][..];
    let run = |name: &str, keleut: &[&str], code: i32, known: &str| {
        compare_writers_with_codes(name, dk_ki, (&[d], 64), (keleut, code), known)
    };
    // 接頭辞だけが違えば、期待出力との差分と基準のペアとの差分の両方が既知の差分になる。
    let (code, out) = run("prefix-same", &[k], 64, &prefix);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("、差分 0 件、既知の差分 2 件"), "{out}");
    // 診断の本文、終了コード、行数のどれかが違えば、登録のない差分である。
    for (name, keleut, exit) in [
        ("prefix-text", &["keleut: 別の診断"][..], 64),
        ("prefix-code", &[k][..], 1),
        ("prefix-lines", &[k, "続き"][..], 64),
        (
            "prefix-noprefix",
            &["ファイルを開けません: d: Is a directory"][..],
            64,
        ),
    ] {
        let line = 8 + keleut.len();
        let known = item_at(line, "when = \"prefix\"\n");
        let (code, out) = run(name, keleut, exit, &known);
        assert_eq!(code, 1, "{name}: {out}");
        assert!(
            out.contains("、差分 2 件、既知の差分 0 件"),
            "{name}: {out}"
        );
        assert!(
            out.contains(&format!("w.t:{line} [ki]: 期待出力との差分")),
            "{name}: {out}"
        );
        assert!(
            out.contains(&format!("w.t:{line} [ki]: ペア dk との差分")),
            "{name}: {out}"
        );
    }
    // 登録がなければ、接頭辞だけの違いも差分である。
    let (code, out) = run("prefix-none", &[k], 64, "");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("、差分 2 件"), "{out}");
    // `when = "any"` の項目は内容を見ないので、本文の違いも既知の差分になる。
    let any = item("when = \"any\"\n");
    let (code, out) = run("prefix-any", &["keleut: 別の診断"], 64, &any);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("、差分 0 件、既知の差分 2 件"), "{out}");
    // `when` を省いた項目のある一覧は、使い方のエラーである。
    let (code, out) = run("prefix-omitted", &[k], 64, &item(""));
    assert_eq!(code, 64, "{out}");
    // 同じファイル、行、ペアに `when` の違う項目を並べた一覧も、使い方のエラーである。
    let (code, out) = run("prefix-overlap", &[k], 64, &format!("{any}\n{prefix}"));
    assert_eq!(code, 64, "{out}");
}

/// 期待出力が RustKeleut の結果である試験では、接頭辞の向きが逆になる。
/// `when = "prefix"` の項目は、その向きにも該当し、ほかの違いを隠さない。
#[test]
fn 接頭辞の条件の項目は逆の向きにも該当する() {
    let known = "[[diff]]\nfile = \"w.t\"\nline = 11\npairs = [\"ki\"]\nwhen = \"prefix\"\nreason = \"試験\"\nledger = \"V0\"\n";
    let k = "keleut: 書き込みに失敗しました: No space left on device";
    let d = "diktor: 書き込みに失敗しました: No space left on device";
    // 期待出力は偽の diktor が書く行なので、偽の diktor に `keleut: ` の行を、偽の keleut に `diktor: ` の行を書かせる。
    // `kconform expect` は、偽の keleut の結果を期待出力と比べる。そのペアの名前は `ki` である。
    let run = |name: &str, keleut: &[&str], code: i32| {
        compare_writers_with_codes(name, &["expect"], (&["out", k], 74), (keleut, code), known)
    };
    let (code, out) = run("prefix-rev-same", &["out", d], 74);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("、差分 0 件、既知の差分 1 件"), "{out}");
    for (name, keleut, exit) in [
        // プログラムの出力の行が違う。
        ("prefix-rev-out", &["OUT", d][..], 74),
        ("prefix-rev-code", &["out", d][..], 1),
        ("prefix-rev-text", &["out", "diktor: 別の診断"][..], 74),
    ] {
        let (code, out) = run(name, keleut, exit);
        assert_eq!(code, 1, "{name}: {out}");
        assert!(
            out.contains("、差分 1 件、既知の差分 0 件"),
            "{name}: {out}"
        );
    }
}

#[test]
fn 既知の差に載せた差は失敗にしない() {
    let d = Dir::new("known");
    let fake = setup(&d.0);
    let t = d.0.join("k.t");
    std::fs::write(&t, "  $ diktor a.kel\n  wrong\n").unwrap();
    std::fs::write(
        d.0.join("known-diffs.toml"),
        "[[diff]]\nfile = \"k.t\"\nline = 1\npairs = [\"dk\"]\nwhen = \"any\"\nreason = \"試験\"\nledger = \"V0\"\n",
    )
    .unwrap();
    let (code, out) = kconform(&d.0, &fake, &["--pairs", "dk", t.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("既知の差分 1 件"), "{out}");
    std::fs::write(
        d.0.join("known-diffs.toml"),
        "[[diff]]\nfile = \"k.t\"\nline = 2\npairs = [\"dk\"]\nwhen = \"any\"\nreason = \"試験\"\nledger = \"V0\"\n",
    )
    .unwrap();
    let (code, _) = kconform(&d.0, &fake, &["--pairs", "dk", t.to_str().unwrap()]);
    assert_eq!(code, 64, "コマンドの行を指さない項目は使い方のエラー");
}

#[test]
fn ヒアドキュメントからコーパスを抜き出す() {
    let d = Dir::new("corpus");
    let fake = setup(&d.0);
    let tests = d.0.join("tests");
    std::fs::create_dir_all(&tests).unwrap();
    std::fs::write(tests.join("x.t"), GOOD).unwrap();
    let corpus = d.0.join("corpus");
    let args = [
        "--from",
        tests.to_str().unwrap(),
        "--corpus",
        corpus.to_str().unwrap(),
    ];
    let mut a = vec!["extract-corpus"];
    a.extend(args);
    let (code, out) = kconform(&d.0, &fake, &a);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        std::fs::read_to_string(corpus.join("x/0001-b.kel")).unwrap(),
        "diktor\n"
    );
    let index = std::fs::read_to_string(corpus.join("index.tsv")).unwrap();
    assert!(index.contains("x/0001-b.kel\tx.t:13\t\n"), "{index}");
    a.push("--check");
    let (code, out) = kconform(&d.0, &fake, &a);
    assert_eq!(code, 0, "{out}");
    std::fs::write(corpus.join("x/0001-b.kel"), "changed\n").unwrap();
    let (code, out) = kconform(&d.0, &fake, &a);
    assert_eq!(code, 1, "{out}");
}

#[test]
fn 深さの試験群は_dk_と_kf_を走らせず_試験が無ければ失敗にする() {
    let d = Dir::new("depth");
    let fake = setup(&d.0);
    for p in ["dk", "kf", "dk-ir,dk"] {
        let (code, _) = kconform(&d.0, &fake, &["--pairs", p, "--suite", "depth"]);
        assert_eq!(code, 64, "{p}");
    }
    // conformance/depth/ がなければ、実行するテストがないので失敗にする。
    let (code, out) = kconform(&d.0, &fake, &["--pairs", "dk-ir", "--suite", "depth"]);
    assert_eq!(code, 1, "{out}");
}

/// 偽の keleut を `d` の下に置き、そのパスを返す。
/// 偽の keleut は、`--version` には `version` の内容を出力し、ほかの引数では `fake` に続けてその引数を出力する。
fn fake_keleut(d: &Path, name: &str, version: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let k = d.join(format!("kbin-{name}/keleut"));
    std::fs::create_dir_all(k.parent().unwrap()).unwrap();
    std::fs::write(
        &k,
        format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then printf '{version}'; exit 0; fi\nprintf 'fake %s\\n' \"$*\"\n"
        ),
    )
    .unwrap();
    std::fs::set_permissions(&k, std::fs::Permissions::from_mode(0o755)).unwrap();
    k
}

/// 偽の keleut を使って kconform を実行し、終了コード、標準出力、標準エラーを返す。
fn kconform_with_keleut(
    d: &Path,
    fake: &Path,
    keleut: &Path,
    args: &[&str],
) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kconform"))
        .arg("--root")
        .arg(d)
        .arg("--diktor")
        .arg(fake)
        .arg("--keleut")
        .arg(keleut)
        .arg("--known-diffs")
        .arg(d.join("known-diffs.toml"))
        .args(args)
        .env("TMPDIR", d)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// LLVM ペアの名前をコンマで区切って並べたものである。
/// kconform が LLVM ペアを除いたときに標準エラーに書く並びと照合する。
const JIT_PAIRS: &str = "kj,kt,ka,km,kr-kj,kr-kt,kr-ka,kr-km";

#[test]
fn feature_llvm_を外した_keleut_では_llvm_の後段の組を除く() {
    let d = Dir::new("nojit");
    let fake = setup(&d.0);
    let t = d.0.join("echo.t");
    std::fs::write(&t, "  $ echo hi\n  hi\n").unwrap();
    let t = t.to_str().unwrap();
    let nojit = fake_keleut(&d.0, "nojit", "keleut 0.1.0\\nbackends: interp wasm\\n");

    // --pairs に LLVM ペアを書けば、使い方のエラーとして終了コード 64 で終了する。
    let (code, out, err) = kconform_with_keleut(&d.0, &fake, &nojit, &["--pairs", "ki,kj", t]);
    assert_eq!(code, 64, "{out}{err}");
    assert!(err.contains("kj"), "{err}");
    assert!(
        err.contains("feature llvm を外してビルドされています"),
        "{err}"
    );

    // --pairs を省けば、LLVM ペアを除いたことを標準エラーに書いて、残りのペアを実行する。
    let (_, out, err) = kconform_with_keleut(&d.0, &fake, &nojit, &[t]);
    assert!(
        err.contains(&format!("LLVM ペア {JIT_PAIRS} を実行しません")),
        "{err}"
    );
    let ran = ran_pairs(&out);
    assert_eq!(
        ran,
        ["dk", "dk-ir", "kf", "ki", "kw", "x-ir", "kr-ki", "kr-kw"],
        "{out}"
    );

    // `--version` の `backends:` の行に jit がある keleut と、その行を出力しない keleut では、ペアを除かない。
    for (name, version) in [
        ("jit", "keleut 0.1.0\\nbackends: interp jit wasm\\n"),
        ("noline", "keleut 0.1.0\\n"),
    ] {
        let k = fake_keleut(&d.0, name, version);
        let (_, out, err) = kconform_with_keleut(&d.0, &fake, &k, &[t]);
        assert!(!err.contains("を実行しません"), "{name}: {err}");
        assert!(!err.contains("feature llvm"), "{name}: {out}{err}");
        let ran = ran_pairs(&out);
        for p in [
            "kj", "kt", "ka=1", "ka=8", "km=4", "kr-kj", "kr-ka=8", "kr-km=1",
        ] {
            assert!(ran.contains(&p.to_string()), "{name}, {p}: {out}");
        }
    }
}

/// 要約の行(`kconform: ペア ` で始まる行)から、実行したペアの名前を取り出す。
/// シードのあるペアは、`ka=1` のようにシードごとの名前になる。
fn ran_pairs(out: &str) -> Vec<String> {
    let line = out
        .lines()
        .find(|l| l.starts_with("kconform: ペア "))
        .unwrap_or_else(|| panic!("要約の行がない: {out}"));
    let rest = &line["kconform: ペア ".len()..];
    let list = &rest[..rest.find('(').unwrap()];
    list.split(',').map(str::to_string).collect()
}
