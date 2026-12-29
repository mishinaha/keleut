//! PATH の先頭に置く `diktor` と `keleut` の shim である。
//!
//! shim は小さな `sh` のスクリプトである。
//! スクリプトは呼び出しをログに書く。
//! ペアが `dk` のときと、ペアが設定されていないときは、`diktor` の shim が本物の diktor を直接 `exec` する。
//! それ以外の呼び出しは `kconform __shim diktor|keleut ARGS…` を `exec` し、本モジュールが振り分ける。
//!
//! shim を Rust の実行ファイルそのものにしないのは、Rust のランタイムが起動時に、閉じている標準入出力(ファイル記述子 0、1、2)を `/dev/null` で開き直すからである。
//! shim が Rust の実行ファイルだと、`diktor x.kel >&-` のように標準出力を閉じて終了コード 74 を確かめるテストで、コマンドが 0 で終了してしまう。
//! そこで、スクリプトは、呼ばれたときに閉じていたファイル記述子の番号を `KCONFORM_CLOSED_FDS` で渡し、本モジュールが `exec` の前にそれらを閉じ直す。
//!
//! 転送先などの設定は環境変数で受け取る。
//!
//! | 変数 | 内容 |
//! |---|---|
//! | `KCONFORM_REAL_DIKTOR` | 本物の diktor の実行ファイル |
//! | `KCONFORM_REAL_KELEUT` | 本物の keleut の実行ファイル |
//! | `KCONFORM_PAIR` | ペアの名前(`dk`、`dk-ir`、`ki` など) |
//! | `KCONFORM_PAIR_ARGS` | ペアが `keleut run` に渡すオプションを空白で区切ったもの。RustKeleut のバックエンドで実行するペアでは `--extra` のオプションを含む |
//! | `KCONFORM_LOG` | 呼び出しを 1 行ずつ追記するログファイル |
//! | `KCONFORM_CMD` | 実行中の cram のコマンドの番号 |
//! | `KCONFORM_CLOSED_FDS` | shim が呼ばれたときに閉じていた標準入出力のファイル記述子の番号(空白区切り) |
//!
//! 転送先の実行ファイルは `exec` で起動する。
//! そのため、標準入力、開いているファイル記述子、シグナルによる終了の扱いが、本物を直接呼んだときと同じになる。

use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::Command;

/// Diktor の呼び出しの分類である。
/// [`classify`] が決め、[`diktor`] がペアと分類から転送先を選ぶ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// 実行。ほかのどの分類にも該当しない呼び出しで、オプションなしか、`--prelude`、`--no-prelude`、`--import-path` を付けた呼び出しがこれになる。
    Run,
    /// `--type-check` か `--strict-exhaustive` を付けた呼び出し。
    TypeCheck,
    /// `--dump-tokens` か `--dump-ast` を付けた呼び出し。
    Dump,
    /// `--repl` を付けた呼び出し。
    Repl,
    /// Diktor 自身の IR の経路を試す呼び出し。
    /// ペア `x-ir` では、KIR を書き出すだけの呼び出しを `keleut emit-kir` に転送する。
    /// それ以外は、どのペアでも本物の diktor に渡す。
    DiktorIr,
}

/// Diktor の IR のオプションである。
/// 1 つでも含む呼び出しは [`Route::DiktorIr`] に分類する。
const IR_FLAGS: &[&str] = &[
    "--emit-ir",
    "--emit-ir-text",
    "--run-ir",
    "--via-ir",
    "--max-depth",
    "--dump-ir-tables",
];

/// 引数を 1 つ取る Diktor のオプションである。
/// その引数をオプションと取り違えないために使う。
const TAKES_ARG: &[&str] = &[
    "--prelude",
    "--import-path",
    "--emit-ir",
    "--emit-ir-text",
    "--run-ir",
    "--max-depth",
];

/// Diktor に渡す引数を、処理系の引数と `--` から始まるプログラム引数に分ける。
/// オプションの値に置いた `--` は区切りにしない。
fn split_program_args(args: &[OsString]) -> (&[OsString], &[OsString]) {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--" {
            return args.split_at(i);
        }
        let a = args[i].to_str().unwrap_or("");
        i += 1 + usize::from(TAKES_ARG.contains(&a));
    }
    (args, &[])
}

/// Diktor の呼び出しを分類する。
///
/// 複数の分類に該当する呼び出しは、IR(`via_ir` が真か、IR のオプションがある)、`--repl`、ダンプ、型検査の順に調べ、最初に該当した分類にする。
/// どれにも該当しなければ実行に分類する。
/// `via_ir` には、環境変数 `DIKTOR_VIA_IR` が設定されているかどうかを渡す。
pub fn classify(args: &[OsString], via_ir: bool) -> Route {
    let (args, _) = split_program_args(args);
    let mut flags = Vec::new();
    let mut i = 0;
    while i < args.len() {
        // オプションは ASCII なので、UTF-8 でない引数はオプションでない。
        let a = args[i].to_str().unwrap_or("");
        if a.starts_with("--") {
            flags.push(a);
            if TAKES_ARG.contains(&a) {
                i += 1;
            }
        }
        i += 1;
    }
    let has = |names: &[&str]| flags.iter().any(|f| names.contains(f));
    if via_ir || has(IR_FLAGS) {
        Route::DiktorIr
    } else if has(&["--repl"]) {
        Route::Repl
    } else if has(&["--dump-tokens", "--dump-ast"]) {
        Route::Dump
    } else if has(&["--type-check", "--strict-exhaustive"]) {
        Route::TypeCheck
    } else {
        Route::Run
    }
}

/// 環境変数 `DIKTOR_VIA_IR` が設定されていれば真を返す。
///
/// kconform はテストの環境からこの変数を取り除くので、設定されているのはテストのコマンドが自分で設定したときだけである。
/// Diktor が `--via-ir` と同じ実行をするのは値が `1` のときだけである。
/// しかし `DIKTOR_VIA_IR=0` も、構文木の評価器を明示して選ぶ呼び出しなので、値によらず [`Route::DiktorIr`] に分類する。
pub fn via_ir_env() -> bool {
    std::env::var_os("DIKTOR_VIA_IR").is_some()
}

fn env(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

/// shim のスクリプトを作る。
///
/// `who` は shim の名前(`diktor` か `keleut`)、`kconform` は kconform の実行ファイルの絶対パスである。
/// ログの 1 行は「コマンドの番号、タブ、shim の名前、タブ、引数を 0x1f で区切って並べたもの」で、1 回の `printf` で追記する。
/// 1 回の write で書くので、パイプの両側で並行に呼ばれた shim の行は混ざらない。
pub fn script(who: &str, kconform: &str) -> String {
    let direct = if who == "diktor" {
        "case \"${KCONFORM_PAIR-}\" in\n  dk|'') exec \"$KCONFORM_REAL_DIKTOR\" \"$@\" ;;\nesac\n"
    } else {
        ""
    };
    format!(
        "#!/bin/sh\n\
         # kconform の shim({who})。kconform が実行されるたびに作り、終わったら消す。\n\
         if [ -n \"${{KCONFORM_LOG-}}\" ]; then\n\
         \x20 kc_us=$(printf '\\037'); kc_l=\"${{KCONFORM_CMD-}}\t{who}\t\"; kc_s=\n\
         \x20 for kc_a in \"$@\"; do kc_l=\"$kc_l$kc_s$kc_a\"; kc_s=$kc_us; done\n\
         \x20 printf '%s\\n' \"$kc_l\" >> \"$KCONFORM_LOG\"\n\
         fi\n\
         {direct}\
         kc_c=\n\
         for kc_n in 0 1 2; do [ -L /proc/$$/fd/$kc_n ] || kc_c=\"$kc_c $kc_n\"; done\n\
         KCONFORM_CLOSED_FDS=$kc_c; export KCONFORM_CLOSED_FDS\n\
         exec {} __shim {who} \"$@\"\n",
        crate::util::sh_quote(kconform)
    )
}

/// shim のスクリプトが呼ばれたときに閉じていた標準入出力を、閉じ直す。
fn restore_closed_fds() {
    use std::os::fd::{FromRawFd, OwnedFd};
    let closed = std::env::var("KCONFORM_CLOSED_FDS").unwrap_or_default();
    for n in closed
        .split_whitespace()
        .filter_map(|n| n.parse::<i32>().ok())
    {
        if (0..=2).contains(&n) {
            // SAFETY: 0〜2 は Rust のランタイムが起動時に `/dev/null` で開いたもので、
            // 本プロセスはこれらのファイル記述子を所有する値をほかに持たない(標準入出力は使うたびに借用する)。
            drop(unsafe { OwnedFd::from_raw_fd(n) });
        }
    }
}

/// 実行ファイルを起動できなかったことを標準エラーに書き、終了コード 127 を返す。
/// 127 は、シェルがコマンドを見つけられないときと同じ値である。
fn exec_failed(prog: &OsString, e: std::io::Error) -> u8 {
    eprintln!(
        "kconform shim: {} を起動できません: {e}",
        String::from_utf8_lossy(prog.as_bytes())
    );
    127
}

/// 本物の実行ファイルを `exec` で起動する。
/// 戻るのは失敗したときだけである。
fn exec(prog: &OsString, arg0: &str, args: &[OsString]) -> u8 {
    let e = Command::new(prog).arg0(arg0).args(args).exec();
    exec_failed(prog, e)
}

fn required(name: &str) -> Result<OsString, u8> {
    env(name).ok_or_else(|| {
        eprintln!("kconform shim: 環境変数 {name} がありません");
        127
    })
}

fn pair_args() -> Vec<OsString> {
    std::env::var("KCONFORM_PAIR_ARGS")
        .unwrap_or_default()
        .split_whitespace()
        .map(OsString::from)
        .collect()
}

/// KIR を書く一時ファイルのパスを作る。
/// 置く場所は `std::env::temp_dir()` が返すディレクトリである。
/// これは `TMPDIR` の値で、kconform は `TMPDIR` にテストごとに作るディレクトリを設定する。
fn temp_kir() -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("kconform-shim-{}-{nanos}.kir", std::process::id()))
}

/// Diktor の実行の呼び出しを、`diktor --emit-ir` と、その後の `diktor --run-ir` の 2 回の呼び出しに置き換える(ペア `dk-ir`)。
///
/// `run_ir_args` は `--run-ir` の呼び出しに追加するオプション(`--max-depth N` など)である。
/// `--emit-ir` の終了コードが 0 でなければ、`--run-ir` を実行せずにその終了コードを返すので、出力も `--emit-ir` のものだけになる。
/// `--emit-ir` がシグナルで終了したときは 70 を返す。
fn diktor_via_emit(real: &OsString, args: &[OsString], run_ir_args: &[OsString]) -> u8 {
    let kir = temp_kir().into_os_string();
    let mut emit = vec![OsString::from("--emit-ir"), kir.clone()];
    let (front, program) = split_program_args(args);
    emit.extend_from_slice(front);
    let st = match Command::new(real).arg0("diktor").args(&emit).status() {
        Ok(st) => st,
        Err(e) => return exec_failed(real, e),
    };
    if !st.success() {
        return st.code().map_or(70, |c| c as u8);
    }
    let mut run = vec![OsString::from("--run-ir"), kir];
    run.extend_from_slice(run_ir_args);
    run.extend_from_slice(program);
    exec(real, "diktor", &run)
}

/// Diktor の実行の呼び出しからオプションとファイルを取り出し、`keleut emit-kir` の引数に変換する(ペア `x-ir`)。
///
/// `--no-prelude`、`--prelude`、`--import-path` は同じ名前のまま渡す。
/// ほかのオプションを含む呼び出し、UTF-8 でない引数を含む呼び出し、使い方のエラーになる呼び出し(入力ファイルのない呼び出しを含む)では `None` を返す。
/// `None` を受け取った呼び出し元は、その呼び出しを本物の diktor に渡す。
fn emit_args(args: &[OsString]) -> Option<Vec<OsString>> {
    let mut out = Vec::new();
    let mut files = 0;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str()?;
        match a {
            "--no-prelude" => out.push(OsString::from(a)),
            "--prelude" | "--import-path" => {
                let v = args.get(i + 1)?.to_str()?;
                out.push(OsString::from(a));
                out.push(OsString::from(v));
                i += 1;
            }
            _ if a.starts_with('-') => return None,
            _ => {
                files += 1;
                out.push(OsString::from(a));
            }
        }
        i += 1;
    }
    (files > 0).then_some(out)
}

/// `keleut emit-kir` を実行する。
///
/// `text` が真ならテキストの KIR を、偽ならバイナリの KIR を `out` に書かせる。
/// `quiet` が真なら、`keleut emit-kir` の標準エラーをいったん受け取り、失敗したときだけ shim の標準エラーに書く(成功したときは捨てる)。
/// 失敗したときは、shim が返す終了コードを `Err` で返す。
fn keleut_emit(
    real_keleut: &OsString,
    text: bool,
    out: &OsString,
    eargs: &[OsString],
    quiet: bool,
) -> Result<u8, u8> {
    let mut cmd = Command::new(real_keleut);
    cmd.arg0("keleut").arg("emit-kir");
    if text {
        cmd.arg("--text");
    }
    cmd.arg("-o").arg(out).args(eargs);
    log_route("x-ir-emit", if text { "text" } else { "binary" });
    if quiet {
        match cmd.stderr(std::process::Stdio::piped()).output() {
            Ok(o) if o.status.success() => Ok(0),
            Ok(o) => {
                use std::io::Write;
                let _ = std::io::stderr().write_all(&o.stderr);
                Err(o.status.code().map_or(70, |c| c as u8))
            }
            Err(e) => Err(exec_failed(real_keleut, e)),
        }
    } else {
        match cmd.status() {
            Ok(st) if st.success() => Ok(0),
            Ok(st) => Err(st.code().map_or(70, |c| c as u8)),
            Err(e) => Err(exec_failed(real_keleut, e)),
        }
    }
}

/// Diktor の実行の呼び出しを、`keleut emit-kir` と、その後の `diktor --run-ir` の 2 回の呼び出しに置き換える(ペア `x-ir`)。
///
/// `keleut emit-kir` の終了コードが 0 でなければ、`--run-ir` を実行せずにその終了コードを返すので、出力も `keleut emit-kir` のものだけになる。
/// [`emit_args`] が `None` を返す呼び出しは、本物の diktor に渡す。
fn keleut_via_emit(real: &OsString, args: &[OsString], run_ir_args: &[OsString]) -> u8 {
    let (front, program) = split_program_args(args);
    let Some(eargs) = emit_args(front) else {
        return exec(real, "diktor", args);
    };
    let keleut = match required("KCONFORM_REAL_KELEUT") {
        Ok(r) => r,
        Err(c) => return c,
    };
    let kir = temp_kir().into_os_string();
    if let Err(c) = keleut_emit(&keleut, false, &kir, &eargs, false) {
        return c;
    }
    let mut run = vec![OsString::from("--run-ir"), kir];
    run.extend_from_slice(run_ir_args);
    run.extend_from_slice(program);
    exec(real, "diktor", &run)
}

/// ペア `x-ir` で、KIR を書き出すだけの呼び出しを `keleut emit-kir` に転送する。
/// 転送するのは、`--emit-ir`、`--emit-ir-text` と、プレリュードと import のオプションだけを付けた呼び出しである。
///
/// `--emit-ir` と `--emit-ir-text` の両方があれば、Diktor と同じくテキストを先に書き、警告は 1 回だけ出す。
/// ほかの IR のオプション(`--run-ir`、`--via-ir`、`--max-depth`、`--dump-ir-tables`)やモードのオプションを含む呼び出しと、
/// 環境変数 `DIKTOR_VIA_IR` を設定した呼び出しは、本物の diktor に渡す。
fn x_ir_emit(real: &OsString, args: &[OsString]) -> u8 {
    if via_ir_env() {
        return exec(real, "diktor", args);
    }
    let mut bin = None;
    let mut text = None;
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].to_str() {
            Some("--emit-ir") if i + 1 < args.len() => {
                bin = Some(args[i + 1].clone());
                i += 1;
            }
            Some("--emit-ir-text") if i + 1 < args.len() => {
                text = Some(args[i + 1].clone());
                i += 1;
            }
            Some(a @ ("--prelude" | "--import-path")) if i + 1 < args.len() => {
                rest.push(OsString::from(a));
                rest.push(args[i + 1].clone());
                i += 1;
            }
            _ => rest.push(args[i].clone()),
        }
        i += 1;
    }
    let Some(eargs) = emit_args(&rest) else {
        return exec(real, "diktor", args);
    };
    let keleut = match required("KCONFORM_REAL_KELEUT") {
        Ok(r) => r,
        Err(c) => return c,
    };
    if let Some(t) = &text
        && let Err(c) = keleut_emit(&keleut, true, t, &eargs, bin.is_some())
    {
        return c;
    }
    if let Some(b) = &bin
        && let Err(c) = keleut_emit(&keleut, false, b, &eargs, false)
    {
        return c;
    }
    0
}

/// `diktor` の shim の本体である。
/// 呼び出しを [`classify`] で分類し、ペアと分類から転送先を選ぶ。
pub fn diktor(args: &[OsString]) -> u8 {
    restore_closed_fds();
    let real = match required("KCONFORM_REAL_DIKTOR") {
        Ok(r) => r,
        Err(c) => return c,
    };
    let pair = std::env::var("KCONFORM_PAIR").unwrap_or_default();
    let route = classify(args, via_ir_env());
    match (pair.as_str(), route) {
        ("dk-ir", Route::Run) => diktor_via_emit(&real, args, &[]),
        // `--strict-exhaustive` があって `--type-check` のない呼び出しは `Route::TypeCheck` に分類されるが、
        // Diktor はプログラムを実行するので、ペア `ki` と同じく実行として扱う。
        ("dk-ir", Route::TypeCheck) if strict_exhaustive_run(args) => {
            diktor_via_emit(&real, args, &[])
        }
        ("x-ir", Route::Run) => keleut_via_emit(&real, args, &[]),
        ("x-ir", Route::TypeCheck) if strict_exhaustive_run(args) => {
            keleut_via_emit(&real, args, &[])
        }
        ("x-ir", Route::DiktorIr) => x_ir_emit(&real, args),
        ("x-ir", _) => exec(&real, "diktor", args),
        (p, Route::Repl) if repl_pair(p) => repl_to_keleut(&real, args),
        ("dk" | "dk-ir" | "", _) | (_, Route::Repl | Route::DiktorIr) => {
            exec(&real, "diktor", args)
        }
        (_, Route::Dump) => dump_to_keleut(&real, args),
        ("kf", Route::Run | Route::TypeCheck) => kf_check(&real, args),
        (p, Route::Run | Route::TypeCheck) if is_keleut_pair(p) => keleut_backend(&real, args),
        (p, Route::Run | Route::TypeCheck) if is_rust_pair(p) => rust_backend(&real, args),
        (_, Route::TypeCheck) => exec(&real, "diktor", args),
        (p, Route::Run) => {
            eprintln!("kconform shim: ペア {p} の diktor の実行の振り分けはありません");
            4
        }
    }
}

/// [`Route::TypeCheck`] に分類した呼び出しが、実際には実行であれば真を返す。
/// `--strict-exhaustive` があり、モードが実行のままで、入力ファイルのある呼び出しである。
fn strict_exhaustive_run(args: &[OsString]) -> bool {
    matches!(diktor_mode(args), Some((Mode::Run, f, _)) if !f.is_empty())
}

/// Diktor が書いた KIR を RustKeleut のバックエンド(`keleut run`)で実行するペア(`ki kj kt ka km kw`)であれば真を返す。
fn is_keleut_pair(name: &str) -> bool {
    crate::pairs::expand(name)
        .is_some_and(|ps| ps.iter().all(|p| p.engine == crate::pairs::Engine::Keleut))
}

/// Rust のフロントエンドと RustKeleut のバックエンドで実行するペア(`kr-*`)であれば真を返す。
fn is_rust_pair(name: &str) -> bool {
    crate::pairs::expand(name).is_some_and(|ps| {
        ps.iter()
            .all(|p| p.engine == crate::pairs::Engine::RustKeleut)
    })
}

/// RustKeleut のバックエンドで実行するペア(`ki kj kt ka km kw` と `kr-*`)であれば真を返す。
///
/// これらのペアでは、`--repl` の呼び出しを `keleut repl` に転送する。
/// `keleut repl` はペアのバックエンドに関係なくインタプリタで実行し、ペアのオプション(`--backend`、`--tier`、`--frontend`)は受け付けて無視する。
/// そのため、どのペアでも REPL の出力は同じになる。
/// kconform は RustKeleut のバックエンドで実行するペアどうしの結果が完全に一致することを要求するが、REPL のブロックもこの条件を満たす。
fn repl_pair(name: &str) -> bool {
    crate::pairs::expand(name).is_some_and(|ps| {
        ps.iter().all(|p| {
            matches!(
                p.engine,
                crate::pairs::Engine::Keleut | crate::pairs::Engine::RustKeleut
            )
        })
    })
}

/// Diktor の `--repl` の呼び出しを、`keleut repl` の呼び出しに置き換える。
/// 引数は、ペアのオプション、Diktor のオプションの順に並べる。
///
/// Diktor のオプションのうち、`--no-prelude`、`--prelude` と `--type-details` を渡す。
/// `--import-path` と `--strict-exhaustive` は Diktor の REPL に影響しないので渡さない。
/// 入力ファイルや未知のオプションを渡した呼び出し(使い方のエラー)、UTF-8 でない引数を含む呼び出し、モードが `--repl` でない呼び出しは、本物の diktor に渡す。
fn repl_to_keleut(real: &OsString, args: &[OsString]) -> u8 {
    let mut mode = Mode::Run;
    let mut flags = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let Some(a) = args[i].to_str() else {
            return exec(real, "diktor", args);
        };
        match a {
            "--type-check" => mode = Mode::TypeCheck,
            "--repl" => mode = Mode::Repl,
            "--dump-tokens" => mode = Mode::DumpTokens,
            "--dump-ast" => mode = Mode::DumpAst,
            "--no-prelude" | "--type-details" => flags.push(OsString::from(a)),
            "--strict-exhaustive" => {}
            "--prelude" | "--import-path" => {
                let Some(v) = args.get(i + 1) else {
                    return exec(real, "diktor", args);
                };
                if a == "--prelude" {
                    flags.push(OsString::from(a));
                    flags.push(v.clone());
                }
                i += 1;
            }
            _ => return exec(real, "diktor", args),
        }
        i += 1;
    }
    if mode != Mode::Repl {
        return exec(real, "diktor", args);
    }
    let keleut = match required("KCONFORM_REAL_KELEUT") {
        Ok(r) => r,
        Err(c) => return c,
    };
    log_route("keleut-repl", "keleut");
    let mut v = vec![OsString::from("repl")];
    v.extend(pair_args());
    v.extend(flags);
    exec(&keleut, "keleut", &v)
}

/// ペア `kr-*` で、Diktor の実行と型検査の呼び出しを振り分ける。
///
/// - 実行は `keleut compat-diktor ペアのオプション -- ARGS…` の呼び出しに置き換える(ペアのオプションは `--frontend rust` を含む)。
///   `ARGS` は Diktor の呼び出しの引数そのままで、`keleut compat-diktor` が Diktor と同じように解釈して `keleut run` の処理を実行する。
/// - 型検査(`--type-check`)は、ペア `kf` と同じく `keleut check` に渡す。
/// - 使い方のエラーになる呼び出し(入力ファイルのない呼び出しを含む)は、本物の diktor に渡す。
fn rust_backend(real: &OsString, args: &[OsString]) -> u8 {
    match kf_check_args(args) {
        Some((Mode::Run, _)) => compat_diktor(args, "keleut-rust"),
        Some((Mode::TypeCheck, _)) => kf_check(real, args),
        _ => exec(real, "diktor", args),
    }
}

/// Diktor の実行の呼び出しを、`keleut compat-diktor ペアのオプション -- ARGS…` の呼び出しに置き換える。
///
/// `outcome` は、ログの `keleut-run` の行に書く転送先の名前である。
fn compat_diktor(args: &[OsString], outcome: &str) -> u8 {
    let keleut = match required("KCONFORM_REAL_KELEUT") {
        Ok(r) => r,
        Err(c) => return c,
    };
    log_route("keleut-run", outcome);
    let mut v = vec![OsString::from("compat-diktor")];
    v.extend(pair_args());
    // `--` の前がペアのオプションで、後が Diktor の引数である。
    // `--` で区切るので、`keleut compat-diktor` は Diktor の `--max-depth` をペアのオプションと取り違えない。
    v.push(OsString::from("--"));
    v.extend_from_slice(args);
    exec(&keleut, "keleut", &v)
}

/// Diktor が KIR を書くペア(`ki kj kt ka km kw`)で、Diktor の実行と型検査の呼び出しを振り分ける。
///
/// - 実行(オプションなしか、`--prelude`、`--no-prelude`、`--import-path`、`--strict-exhaustive` だけを付けた呼び出し)は、
///   `keleut compat-diktor ペアのオプション -- ARGS…` の呼び出しに置き換える。
///   ペアのオプションの先頭に `--frontend diktor` があるので、`keleut run` は PATH の `diktor`(この shim)を `--emit-ir` で呼び、
///   shim はその呼び出しを [`Route::DiktorIr`] に分類して本物の diktor に渡す。
///   本物の `diktor --emit-ir` の終了コードが 0 でなければ、`keleut run` は同じ終了コードで終了する。
///   網羅漏れの警告があるときに 1 で終了するかどうかも、同じオプションを渡した `diktor --emit-ir` が決める。
/// - 型検査(`--type-check`)は、ペア `kf` と同じく `keleut check` に渡す。
/// - 使い方のエラーになる呼び出し(入力ファイルのない呼び出しを含む)は、本物の diktor に渡す。
fn keleut_backend(real: &OsString, args: &[OsString]) -> u8 {
    match diktor_mode(args) {
        Some((Mode::Run, files, _)) if !files.is_empty() => compat_diktor(args, "keleut"),
        Some((Mode::TypeCheck, files, _)) if !files.is_empty() => kf_check(real, args),
        _ => exec(real, "diktor", args),
    }
}

/// Diktor のモードである。
/// モードのオプションを複数書いた呼び出しでは、最後に書いたものが優先される。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Run,
    TypeCheck,
    Repl,
    DumpTokens,
    DumpAst,
}

/// IR のオプションを含まない Diktor の呼び出しを、Diktor の引数解析(`driver.ml` の `parse_args`)と同じ規則で読む。
///
/// モード、入力ファイル、`--prelude` があったかどうかを返す。
/// 未知のオプションや、引数の足りないオプションがあれば `None` を返す。
/// 呼び出し元はその呼び出しを本物の diktor に渡し、使い方のエラーを報告させる。
/// UTF-8 でない引数を含む呼び出しでも `None` を返す。
/// keleut は UTF-8 でない引数を使い方のエラーにするので、ペア `kf` と `kr-*` の [`kf_check_args`] と同じく、
/// そのような呼び出しは本物の diktor に任せる。
fn diktor_mode(args: &[OsString]) -> Option<(Mode, Vec<OsString>, bool)> {
    let mut mode = Mode::Run;
    let mut details = false;
    let mut files = Vec::new();
    let mut prelude = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str()?;
        match a {
            "--type-check" => mode = Mode::TypeCheck,
            "--repl" => mode = Mode::Repl,
            "--dump-tokens" => mode = Mode::DumpTokens,
            "--dump-ast" => mode = Mode::DumpAst,
            "--no-prelude" | "--strict-exhaustive" => {}
            "--type-details" => details = true,
            "--prelude" | "--import-path" => {
                if i + 1 >= args.len() {
                    return None;
                }
                prelude |= a == "--prelude";
                i += 1;
            }
            "--" if mode == Mode::Run && args[i + 1..].iter().all(|s| s.to_str().is_some()) => {
                break;
            }
            _ if a.starts_with('-') => return None,
            _ => files.push(OsString::from(a)),
        }
        i += 1;
    }
    if details && !matches!(mode, Mode::TypeCheck | Mode::Repl) {
        return None;
    }
    Some((mode, files, prelude))
}

/// `--dump-tokens` と `--dump-ast` の呼び出しを `keleut dump tokens|ast` に転送する。
/// `dk`、`dk-ir`、`x-ir` 以外のペア(`kf` と、RustKeleut のバックエンドで実行するペア)で使う。
///
/// Diktor のダンプのモードは、プレリュードと import のオプションを無視し、ファイルを並べた順に処理する。
/// `keleut dump` も同じ順に処理するので、ファイルだけを渡す。
/// 使い方のエラーになる呼び出し(入力ファイルのない呼び出しを含む)は、本物の diktor に渡す。
fn dump_to_keleut(real_diktor: &OsString, args: &[OsString]) -> u8 {
    let tool = match diktor_mode(args) {
        Some((Mode::DumpTokens, files, _)) if !files.is_empty() => ("tokens", files),
        Some((Mode::DumpAst, files, _)) if !files.is_empty() => ("ast", files),
        _ => return exec(real_diktor, "diktor", args),
    };
    let real = match required("KCONFORM_REAL_KELEUT") {
        Ok(r) => r,
        Err(c) => return c,
    };
    let mut v = vec![OsString::from("dump"), OsString::from(tool.0)];
    v.extend(tool.1);
    exec(&real, "keleut", &v)
}

/// Diktor の実行と型検査の呼び出しを、オプションの名前を変えずに `keleut check` の引数に変換する。
/// ペア `kf` と、型検査を `keleut check` に渡すペアで使う。
///
/// モードと、`keleut check` に渡す引数を返す。
/// 引数は、オプションを先に、ファイルを後に並べる。
/// 使い方のエラーになる呼び出し(入力ファイルのない呼び出しを含む)と、UTF-8 でない引数を含む呼び出しでは `None` を返す。
/// `None` を受け取った呼び出し元は、その呼び出しを本物の diktor に渡す。
fn kf_check_args(args: &[OsString]) -> Option<(Mode, Vec<OsString>)> {
    let mut mode = Mode::Run;
    let mut details = false;
    let mut flags = Vec::new();
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str()?;
        match a {
            "--type-check" => mode = Mode::TypeCheck,
            "--repl" => mode = Mode::Repl,
            "--dump-tokens" => mode = Mode::DumpTokens,
            "--dump-ast" => mode = Mode::DumpAst,
            "--no-prelude" | "--strict-exhaustive" => flags.push(OsString::from(a)),
            "--type-details" => {
                details = true;
                flags.push(OsString::from(a));
            }
            "--prelude" | "--import-path" => {
                let v = args.get(i + 1)?.to_str()?;
                flags.push(OsString::from(a));
                flags.push(OsString::from(v));
                i += 1;
            }
            "--" if mode == Mode::Run && args[i + 1..].iter().all(|s| s.to_str().is_some()) => {
                break;
            }
            _ if a.starts_with('-') => return None,
            _ => files.push(OsString::from(a)),
        }
        i += 1;
    }
    if files.is_empty() || (details && mode != Mode::TypeCheck) {
        return None;
    }
    flags.extend(files);
    Some((mode, flags))
}

/// `keleut check` に渡した呼び出しの結果を、ログに 1 行追記する。
/// ログには `kf-check` の行として追記され、`--list-invocations` は、そのコマンドの `呼び出し:` の行の並びに `kf-check` を表示する。
fn log_kf(outcome: &str) {
    log_route("kf-check", outcome);
}

/// 振り分けの結果を、ログに 1 行追記する。
/// ログには `tag` の行として追記され、`--list-invocations` は、そのコマンドの `呼び出し:` の行の並びに `tag` を表示する。
fn log_route(tag: &str, outcome: &str) {
    let Some(log) = env("KCONFORM_LOG") else {
        return;
    };
    let cmd = std::env::var("KCONFORM_CMD").unwrap_or_default();
    let line = format!("{cmd}\t{tag}\t{outcome}\n");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(log)
    {
        use std::io::Write;
        let _ = f.write_all(line.as_bytes());
    }
}

/// Diktor の実行と型検査の呼び出しを、RustKeleut の型検査に通す。
/// この関数が処理するのは、ペア `kf` の実行の呼び出しと、`kf` と RustKeleut のバックエンドで実行するペアの型検査の呼び出しである。
///
/// 型検査の呼び出し(`--type-check`)は `keleut check` に転送し、その出力と終了コードを返す。
/// 実行の呼び出しは、先に `keleut check --quiet` を実行する。
/// Diktor が実行の前に行う型検査までで終了する入力(読めない入力、字句エラー、構文エラー、型エラー、import のエラー、`--strict-exhaustive` の警告)では、
/// `keleut check` の診断と終了コードを返す。
/// 型検査に通った入力は、本物の diktor に渡して実行する(警告は diktor が改めて出す)。
fn kf_check(real_diktor: &OsString, args: &[OsString]) -> u8 {
    let (mode, kargs) = match kf_check_args(args) {
        Some((m @ (Mode::Run | Mode::TypeCheck), k)) => (m, k),
        _ => return exec(real_diktor, "diktor", args),
    };
    let real = match required("KCONFORM_REAL_KELEUT") {
        Ok(r) => r,
        Err(c) => return c,
    };
    let mut cmd = Command::new(&real);
    cmd.arg0("keleut").arg("check");
    if mode == Mode::Run {
        cmd.arg("--quiet");
    }
    cmd.args(&kargs);
    if mode == Mode::TypeCheck {
        match cmd.status() {
            Ok(st) => {
                log_kf("keleut");
                st.code().map_or(70, |c| c as u8)
            }
            Err(e) => exec_failed(&real, e),
        }
    } else {
        let out = cmd
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .output();
        match out {
            Ok(o) if o.status.success() => {
                log_kf("keleut-pass");
                exec(real_diktor, "diktor", args)
            }
            Ok(o) => {
                log_kf("keleut");
                use std::io::Write;
                let _ = std::io::stderr().write_all(&o.stderr);
                o.status.code().map_or(70, |c| c as u8)
            }
            Err(e) => exec_failed(&real, e),
        }
    }
}

/// `keleut run` のオプションのうち Diktor にもあるものと、その引数の個数である。
const RUN_SHARED: &[(&str, usize)] = &[("--no-prelude", 0), ("--prelude", 1), ("--import-path", 1)];

/// `keleut run` のオプションのうち RustKeleut だけにあるものと、その引数の個数である。
const RUN_KELEUT_ONLY: &[(&str, usize)] = &[
    ("--backend", 1),
    ("--tier", 1),
    ("--max-depth", 1),
    ("--native-stack", 1),
    ("--frontend", 1),
    ("--gc-stress", 0),
    ("--no-yield-prune", 0),
];

/// `keleut run ARGS` の `ARGS` を、Diktor の呼び出しの引数に変換する(ペア `dk`、`dk-ir`、`kf`、`x-ir`)。
///
/// 返り値は、Diktor の引数、`--run-ir` に追加するオプション、KIR のファイルを実行するかどうかの 3 つである。
/// RustKeleut だけにあるオプションは取り除き、そのうち `--max-depth` だけを `--run-ir` に追加するオプションに入れる。
/// テキストの KIR(`.kirt`)も KIR のファイルとして扱う。
/// `diktor --run-ir` はバイナリしか読まないので、[`keleut`] がその呼び出しを拒否する。
fn run_to_diktor(args: &[OsString]) -> (Vec<OsString>, Vec<OsString>, bool) {
    let mut out = Vec::new();
    let mut ir_extra = Vec::new();
    let mut is_kir = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "--" {
            out.extend_from_slice(&args[i..]);
            break;
        }
        if let Some((_, n)) = RUN_SHARED.iter().find(|(f, _)| *f == a) {
            out.extend(args[i..(i + 1 + n).min(args.len())].iter().cloned());
            i += 1 + n;
        } else if let Some((f, n)) = RUN_KELEUT_ONLY.iter().find(|(f, _)| *f == a) {
            if *f == "--max-depth" {
                ir_extra.extend(args[i..(i + 1 + n).min(args.len())].iter().cloned());
            }
            i += 1 + n;
        } else {
            let b = args[i].as_bytes();
            if b.ends_with(b".kir") || b.ends_with(b".kirt") {
                is_kir = true;
            }
            out.push(args[i].clone());
            i += 1;
        }
    }
    (out, ir_extra, is_kir)
}

/// `keleut` の shim の本体である。
///
/// `keleut run` は、Diktor で実行するペア(`dk`、`dk-ir`、`kf`、`x-ir`)では Diktor の呼び出しに変換する。
/// それ以外のペアでは、ペアのオプションを付けて本物の keleut に渡す。
/// `run` 以外のサブコマンドは、引数を変えずに本物の keleut に渡す。
pub fn keleut(args: &[OsString]) -> u8 {
    restore_closed_fds();
    let pair = std::env::var("KCONFORM_PAIR").unwrap_or_default();
    let is_run = args.first().is_some_and(|a| a == "run");
    if is_run && (pair == "dk" || pair == "dk-ir" || pair == "kf" || pair == "x-ir") {
        let real = match required("KCONFORM_REAL_DIKTOR") {
            Ok(r) => r,
            Err(c) => return c,
        };
        let (dargs, ir_extra, is_kir) = run_to_diktor(&args[1..]);
        // `diktor --run-ir` はテキストの KIR を読めないので、そのまま渡すと、shim の変換が原因で Diktor の側だけが終了コード 65 で終了する。
        // バイナリに変換して渡すと、基準のペアの結果が RustKeleut のアセンブラに依存するので、変換せずに拒否する。
        let (front, program) = split_program_args(&dargs);
        if front.iter().any(|a| a.as_bytes().ends_with(b".kirt")) {
            eprintln!(
                "kconform shim: ペア {pair} は keleut run のテキストの KIR(.kirt)を Diktor で実行できません"
            );
            return 4;
        }
        if is_kir {
            let mut v = vec![OsString::from("--run-ir")];
            v.extend_from_slice(front);
            v.extend(ir_extra);
            v.extend_from_slice(program);
            return exec(&real, "diktor", &v);
        }
        if pair == "dk-ir" {
            return diktor_via_emit(&real, &dargs, &ir_extra);
        }
        if pair == "x-ir" {
            return keleut_via_emit(&real, &dargs, &ir_extra);
        }
        return exec(&real, "diktor", &dargs);
    }
    let real = match required("KCONFORM_REAL_KELEUT") {
        Ok(r) => r,
        Err(c) => return c,
    };
    if is_run {
        let pargs = pair_args();
        let (own, note) = own_backend(&pargs, &args[1..]);
        if let Some(note) = note {
            log_route("backend-override", &note);
        }
        let mut v = vec![OsString::from("run")];
        v.extend(pargs);
        v.extend(own);
        return exec(&real, "keleut", &v);
    }
    exec(&real, "keleut", args)
}

/// コマンドが自分で書いた `keleut run --backend` と、ペアのバックエンドの食い違いを処理する。
///
/// shim はペアのオプションを先に、コマンドの引数を後に並べ、`keleut run` は後に書いたオプションを優先する。
/// そのままでは、コマンドの `--backend` がペアのバックエンドより優先される。
/// LLVM ペア(`kj`、`kt`、`ka`、`km`、`kr-kj`、`kr-kt`、`kr-ka`、`kr-km`)では、ペアのバックエンドを優先して、コマンドの `--backend` を取り除く。
/// `--backend interp` を書いたコマンドがペアの JIT で実行されず、JIT を比較したことにならないのを防ぐためである。
/// LLVM ペアかどうかは、ペアの名前でなく、ペアのオプションから [`crate::pairs::is_jit_args`] で判別する。
/// それ以外のペア(`kw` など)では、コマンドの `--backend` を残す。
/// 仮想メモリを 512 MiB に制限するコマンド(`ulimit -v 524288`)は、Node を起動できないので、WasmGC バックエンドでは実行できないからである。
///
/// 返すのは、ペアのオプションの後に並べる引数と、食い違いがあったときにログに書くメッセージである。
/// メッセージは呼び出しのログに `backend-override` の行として追記する。
/// kconform はそのコマンドを、バックエンドを上書きしたコマンドとして `ペアのバックエンドの上書き` の行で報告する。
fn own_backend(pair_args: &[OsString], own: &[OsString]) -> (Vec<OsString>, Option<String>) {
    let jit = crate::pairs::is_jit_args(&pair_args_str(pair_args));
    let pair_backend = pair_args
        .windows(2)
        .rev()
        .find(|w| w[0] == "--backend")
        .map(|w| w[1].to_string_lossy().into_owned())
        .or_else(|| jit.then(|| "jit".to_string()));
    let mut out = Vec::with_capacity(own.len());
    let mut notes = Vec::new();
    let mut i = 0;
    while i < own.len() {
        if own[i] == "--" {
            out.extend_from_slice(&own[i..]);
            break;
        }
        if own[i] == "--backend" && i + 1 < own.len() {
            let v = own[i + 1].to_string_lossy().into_owned();
            match &pair_backend {
                Some(pb) if jit => {
                    if *pb != v {
                        notes.push(format!("--backend {v} を取り除いて {pb} で実行した"));
                    }
                }
                Some(pb) if *pb != v => {
                    notes.push(format!("--backend {v} がペアの {pb} より優先された"));
                    out.extend_from_slice(&own[i..i + 2]);
                }
                _ => out.extend_from_slice(&own[i..i + 2]),
            }
            i += 2;
        } else {
            let n = RUN_SHARED
                .iter()
                .chain(RUN_KELEUT_ONLY)
                .find(|(f, _)| own[i] == *f)
                .map_or(0, |(_, n)| *n);
            out.extend_from_slice(&own[i..(i + 1 + n).min(own.len())]);
            i += 1 + n;
        }
    }
    let note = (!notes.is_empty()).then(|| notes.join("、"));
    (out, note)
}

/// ペアのオプションを `&str` の配列にする(UTF-8 でないものは空文字列にする)。
fn pair_args_str(args: &[OsString]) -> Vec<&str> {
    args.iter().map(|a| a.to_str().unwrap_or("")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(xs: &[&str]) -> Vec<OsString> {
        xs.iter().map(OsString::from).collect()
    }

    #[test]
    fn プログラム引数から処理系の指定を拾わない() {
        let args = a(&[
            "--prelude",
            "--",
            "x.kel",
            "--",
            "--via-ir",
            "--repl",
            "--type-check",
            "--backend",
            "wasm",
            "x.kirt",
        ]);
        let (front, program) = split_program_args(&args);
        assert_eq!(front, &args[..3]);
        assert_eq!(program, &args[3..]);
        assert_eq!(classify(&args, false), Route::Run);
        assert_eq!(diktor_mode(&args), Some((Mode::Run, a(&["x.kel"]), true)));
        assert_eq!(kf_check_args(&args), Some((Mode::Run, front.to_vec())));
        assert_eq!(run_to_diktor(&args), (args.clone(), vec![], false));
        assert_eq!(own_backend(&a(&["--backend", "jit"]), &args), (args, None));
    }

    #[test]
    fn llvm_の組ではコマンドの後段より組の後段を優先する() {
        let own = a(&["--native-stack", "512k", "--backend", "interp", "x.kel"]);
        let (v, n) = own_backend(&a(&["--tier", "threshold=1"]), &own);
        assert_eq!(v, a(&["--native-stack", "512k", "x.kel"]));
        assert_eq!(
            n.as_deref(),
            Some("--backend interp を取り除いて jit で実行した")
        );
        let (v, n) = own_backend(&a(&["--backend", "jit", "--tier", "jit-only"]), &own);
        assert_eq!(v, a(&["--native-stack", "512k", "x.kel"]));
        assert!(n.is_some());
        let (v, n) = own_backend(&a(&["--backend", "wasm"]), &own);
        assert_eq!(v, own);
        assert_eq!(
            n.as_deref(),
            Some("--backend interp がペアの wasm より優先された")
        );
        let (v, n) = own_backend(&a(&["--backend", "interp", "--tier", "interp-only"]), &own);
        assert_eq!((v, n), (own.clone(), None));
        // ペア `kr-kj`、`kr-kt`、`kr-ka`、`kr-km` も、フロントエンドのオプションに関係なく LLVM ペアとして扱う。
        let (v, n) = own_backend(&a(&["--frontend", "rust", "--tier", "alternating=3"]), &own);
        assert_eq!(v, a(&["--native-stack", "512k", "x.kel"]));
        assert!(n.is_some());
        let (v, n) = own_backend(
            &a(&[
                "--frontend",
                "rust",
                "--backend",
                "interp",
                "--tier",
                "interp-only",
            ]),
            &own,
        );
        assert_eq!((v, n), (own.clone(), None));
        let plain = a(&["x.kel"]);
        assert_eq!(
            own_backend(&a(&["--tier", "alternating=1"]), &plain),
            (plain, None)
        );
    }

    #[test]
    fn 詳細表示は型検査と対話実行でだけ受け付ける() {
        let args = a(&["x.kel", "--type-details", "--type-check", "--no-prelude"]);
        assert_eq!(
            kf_check_args(&args),
            Some((
                Mode::TypeCheck,
                a(&["--type-details", "--no-prelude", "x.kel"])
            ))
        );
        let repl = a(&["--type-check", "--type-details", "--repl"]);
        assert_eq!(diktor_mode(&repl), Some((Mode::Repl, vec![], false)));
        for args in [
            a(&["x.kel", "--type-details"]),
            a(&["--type-check", "--type-details", "--dump-ast", "x.kel"]),
        ] {
            assert!(diktor_mode(&args).is_none());
            assert!(kf_check_args(&args).is_none());
        }
        let args = a(&["--prelude", "--type-details", "x.kel"]);
        assert_eq!(diktor_mode(&args), Some((Mode::Run, a(&["x.kel"]), true)));
        assert_eq!(kf_check_args(&args), Some((Mode::Run, args)));
    }

    #[test]
    fn 後段の組を見分ける() {
        for p in ["ki", "kj", "kt", "ka", "km", "kw"] {
            assert!(is_keleut_pair(p), "{p}");
        }
        for p in [
            "dk", "dk-ir", "kf", "x-ir", "zz", "", "kr-ki", "kr-kj", "kr-kt", "kr-ka", "kr-km",
            "kr-kw",
        ] {
            assert!(!is_keleut_pair(p), "{p}");
        }
        for p in ["kr-ki", "kr-kj", "kr-kt", "kr-ka", "kr-km", "kr-kw"] {
            assert!(is_rust_pair(p), "{p}");
            assert!(repl_pair(p), "{p}");
        }
        // 実行と型検査は、Diktor の引数解析と同じ規則でモードを決める(後に書いたオプションが優先される)。
        let (m, f, _) = diktor_mode(&a(&["--strict-exhaustive", "x.kel"])).unwrap();
        assert_eq!((m, f), (Mode::Run, a(&["x.kel"])));
        let (m, _, _) = diktor_mode(&a(&["--strict-exhaustive", "--type-check", "x.kel"])).unwrap();
        assert_eq!(m, Mode::TypeCheck);
    }

    #[test]
    fn rust_のフロントエンドの組と_repl_の組を見分ける() {
        assert!(is_rust_pair("kr-ki"));
        assert!(!is_keleut_pair("kr-ki"));
        for p in ["dk", "ki", "kw", "x-ir", ""] {
            assert!(!is_rust_pair(p), "{p}");
        }
        // --repl は、ペアのバックエンドに関係なく、RustKeleut のバックエンドで実行するペアすべてで keleut repl に転送する。
        for p in ["ki", "kj", "kt", "ka", "km", "kw", "kr-ki"] {
            assert!(repl_pair(p), "{p}");
        }
        for p in ["dk", "dk-ir", "kf", "x-ir", "zz", ""] {
            assert!(!repl_pair(p), "{p}");
        }
    }

    #[test]
    fn 網羅を厳しくする実行は組_dk_ir_でも実行にする() {
        assert!(strict_exhaustive_run(&a(&["--strict-exhaustive", "x.kel"])));
        assert!(strict_exhaustive_run(&a(&[
            "--no-prelude",
            "--strict-exhaustive",
            "x.kel"
        ])));
        assert!(!strict_exhaustive_run(&a(&[
            "--strict-exhaustive",
            "--type-check",
            "x.kel"
        ])));
        assert!(!strict_exhaustive_run(&a(&["--type-check", "x.kel"])));
        assert!(!strict_exhaustive_run(&a(&["--strict-exhaustive"])));
        assert!(!strict_exhaustive_run(&a(&[
            "--strict-exhaustive",
            "--typo",
            "x.kel"
        ])));
    }

    #[test]
    fn 表のとおりに振り分ける() {
        assert_eq!(classify(&a(&["x.kel"]), false), Route::Run);
        assert_eq!(classify(&a(&["--no-prelude", "x.kel"]), false), Route::Run);
        assert_eq!(
            classify(&a(&["--prelude", "p.kel", "x.kel"]), false),
            Route::Run
        );
        assert_eq!(
            classify(&a(&["--import-path", "lib", "x.kel"]), false),
            Route::Run
        );
        assert_eq!(
            classify(&a(&["--type-check", "x.kel"]), false),
            Route::TypeCheck
        );
        assert_eq!(
            classify(&a(&["--strict-exhaustive", "x.kel"]), false),
            Route::TypeCheck
        );
        assert_eq!(classify(&a(&["--dump-ast", "x.kel"]), false), Route::Dump);
        assert_eq!(classify(&a(&["--repl"]), false), Route::Repl);
        assert_eq!(
            classify(&a(&["--emit-ir", "o.kir", "x.kel"]), false),
            Route::DiktorIr
        );
        assert_eq!(classify(&a(&["x.kel"]), true), Route::DiktorIr);
    }

    #[test]
    fn 二つの行に当たれば_ir_の旗を先に当てる() {
        assert_eq!(
            classify(
                &a(&["--type-check", "--emit-ir-text", "t.kirt", "x.kel"]),
                false
            ),
            Route::DiktorIr
        );
        assert_eq!(
            classify(&a(&["--repl", "--max-depth", "5"]), false),
            Route::DiktorIr
        );
    }

    #[test]
    fn 旗の引数を旗と取り違えない() {
        assert_eq!(
            classify(&a(&["--prelude", "--repl", "x.kel"]), false),
            Route::Run
        );
    }

    #[test]
    fn diktor_のモードと入力を読む() {
        let (m, f, p) = diktor_mode(&a(&["--no-prelude", "--dump-ast", "x.kel", "y.kel"])).unwrap();
        assert_eq!((m, f, p), (Mode::DumpAst, a(&["x.kel", "y.kel"]), false));
        let (m, _, p) = diktor_mode(&a(&[
            "--dump-tokens",
            "--type-check",
            "--prelude",
            "p.kel",
            "x.kel",
        ]))
        .unwrap();
        assert_eq!((m, p), (Mode::TypeCheck, true));
        assert!(diktor_mode(&a(&["--typo", "x.kel"])).is_none());
        assert!(diktor_mode(&a(&["x.kel", "--prelude"])).is_none());
        // UTF-8 でない引数を含む呼び出しは本物の diktor に任せる。
        use std::os::unix::ffi::OsStringExt;
        let bad = OsString::from_vec(b"\xff.kel".to_vec());
        assert!(diktor_mode(&[bad]).is_none());
    }

    #[test]
    fn keleut_run_の選択肢を_diktor_に写す() {
        let (d, ir, k) = run_to_diktor(&a(&[
            "--backend",
            "interp",
            "--no-prelude",
            "--max-depth",
            "10",
            "x.kel",
        ]));
        assert_eq!(d, a(&["--no-prelude", "x.kel"]));
        assert_eq!(ir, a(&["--max-depth", "10"]));
        assert!(!k);
        assert!(run_to_diktor(&a(&["p.kir"])).2);
    }

    #[test]
    fn 実行の旗を_emit_kir_に写す() {
        assert_eq!(
            emit_args(&a(&["--no-prelude", "--import-path", "lib", "x.kel"])).unwrap(),
            a(&["--no-prelude", "--import-path", "lib", "x.kel"])
        );
        assert!(emit_args(&a(&["--typo", "x.kel"])).is_none());
        assert!(emit_args(&a(&["--no-prelude"])).is_none());
        assert!(emit_args(&a(&["x.kel", "--prelude"])).is_none());
    }
}
