//! `.t` のコマンドが POSIX の `sh` の外の機能を使っていないことを確かめる検査である。
//!
//! kconform も dune の cram も、`.t` のコマンドを PATH の `sh` で実行する。
//! `sh` が bash のときにだけ通る書き方があると、ほかの `sh`(dash など)では出力が変わる。
//! ここでは、過去に紛れ込んだ書き方と、紛れ込みやすい書き方を拒否する。
//!
//! - `printf` の書式の `\x`、`\u`、`\e`、`\c`。バイトは 3 桁の 8 進表記 `\ooo` で書く。
//! - `echo -e` と `echo -n`。`printf` を使う。
//! - `[[`。`[` を使う。
//! - `$'...'` の引用。
//!
//! ヒアドキュメントの本体は、シェルが解釈しないので調べない。
//! 外部のコマンド(GNU の coreutils、sed、grep、python3、`bash -c`)と `ulimit -v` は、この検査の対象ではない。

/// コマンドの行の並び `text` から、POSIX の外の書き方を探す。
/// 見つけた書き方の名前を返す。
pub fn violations(text: &[Vec<u8>]) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut add = |s: &'static str| {
        if !found.contains(&s) {
            found.push(s);
        }
    };
    // ヒアドキュメントの本体を除いた行を集める。
    let mut lines: Vec<&[u8]> = Vec::new();
    let mut until: Option<Vec<u8>> = None;
    for l in text {
        if let Some(w) = &until {
            if l == w {
                until = None;
            }
            continue;
        }
        lines.push(l);
        until = heredoc_word(l);
    }
    for l in &lines {
        if contains_word(l, b"printf") {
            for e in printf_escapes(l) {
                add(e);
            }
        }
        if contains_seq(l, b"echo", b"-e") {
            add("echo -e");
        }
        if contains_seq(l, b"echo", b"-n") {
            add("echo -n");
        }
    }
    // 引用の外にある `$'` と、語としての `[[` を探す。
    // 引用の状態は行をまたいで続く。
    #[derive(PartialEq)]
    enum Q {
        No,
        Single,
        Double,
    }
    let mut q = Q::No;
    for l in &lines {
        let mut i = 0;
        while i < l.len() {
            let c = l[i];
            match q {
                Q::Single => {
                    if c == b'\'' {
                        q = Q::No;
                    }
                }
                Q::Double => {
                    if c == b'\\' {
                        i += 1;
                    } else if c == b'"' {
                        q = Q::No;
                    }
                }
                Q::No => {
                    if c == b'\\' {
                        i += 1;
                    } else if c == b'$' && l.get(i + 1) == Some(&b'\'') {
                        add("$'");
                        q = Q::Single;
                        i += 1;
                    } else if c == b'\'' {
                        q = Q::Single;
                    } else if c == b'"' {
                        q = Q::Double;
                    } else if c == b'['
                        && l.get(i + 1) == Some(&b'[')
                        && (i == 0 || l[i - 1].is_ascii_whitespace() || b";&|(".contains(&l[i - 1]))
                        && l.get(i + 2).is_none_or(|b| b.is_ascii_whitespace())
                    {
                        add("[[");
                        i += 1;
                    }
                }
            }
            i += 1;
        }
    }
    found
}

/// 行がヒアドキュメントを始めるなら、その終端の語を返す。
/// `<<WORD`、`<<'WORD'`、`<<"WORD"`、`<<-WORD` の形を読む。
fn heredoc_word(l: &[u8]) -> Option<Vec<u8>> {
    let p = l.windows(2).position(|w| w == b"<<")?;
    let mut r = &l[p + 2..];
    if r.first() == Some(&b'<') {
        return None;
    }
    if r.first() == Some(&b'-') {
        r = &r[1..];
    }
    while r.first().is_some_and(|b| *b == b' ') {
        r = &r[1..];
    }
    let w: Vec<u8> = match r.first() {
        Some(&c) if c == b'\'' || c == b'"' => {
            r[1..].iter().copied().take_while(|b| *b != c).collect()
        }
        _ => r
            .iter()
            .copied()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .collect(),
    };
    (!w.is_empty()).then_some(w)
}

/// `l` が、前後を英数字と `_` 以外で区切った語 `w` を含むなら真を返す。
fn contains_word(l: &[u8], w: &[u8]) -> bool {
    let is_id = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    (0..l.len().saturating_sub(w.len() - 1)).any(|i| {
        &l[i..i + w.len()] == w
            && (i == 0 || !is_id(l[i - 1]))
            && l.get(i + w.len()).is_none_or(|b| !is_id(*b))
    })
}

/// `l` が、語 `a`、空白、語 `b` の並びを含むなら真を返す。
fn contains_seq(l: &[u8], a: &[u8], b: &[u8]) -> bool {
    let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    (0..l.len()).any(|i| {
        l[i..].starts_with(a) && (i == 0 || !is_id(l[i - 1])) && {
            let r = &l[i + a.len()..];
            let n = r.iter().take_while(|c| **c == b' ').count();
            n > 0 && r[n..].starts_with(b) && r.get(n + b.len()).is_none_or(|c| !is_id(*c))
        }
    })
}

/// `printf` を含む行から、POSIX の外のエスケープを探す。
/// `\\` は 1 組として読み飛ばすので、`\\u` は当たらない。
fn printf_escapes(l: &[u8]) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut i = 0;
    while i + 1 < l.len() {
        if l[i] == b'\\' {
            match l[i + 1] {
                b'x' => found.push("printf \\x"),
                b'u' | b'U' => found.push("printf \\u"),
                b'e' | b'E' => found.push("printf \\e"),
                b'c' => found.push("printf \\c"),
                _ => {}
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cram;
    use std::path::{Path, PathBuf};

    fn v(lines: &[&str]) -> Vec<&'static str> {
        let text: Vec<Vec<u8>> = lines.iter().map(|l| l.as_bytes().to_vec()).collect();
        violations(&text)
    }

    #[test]
    fn posix_の外の書き方を見つける() {
        assert_eq!(v(&[r"printf 'a\x41' > f"]), ["printf \\x"]);
        assert_eq!(
            v(&[r"printf '\u00e9\e[0m\c'"]),
            ["printf \\u", "printf \\e", "printf \\c"]
        );
        assert_eq!(v(&["echo -e 'a'; echo  -n b"]), ["echo -e", "echo -n"]);
        assert_eq!(v(&["if [[ -f x ]]; then echo a; fi"]), ["[["]);
        assert_eq!(v(&[r"printf $'a\n'"]), ["$'"]);
    }

    #[test]
    fn posix_の中の書き方は通す() {
        assert!(v(&[r"printf '\101\012\\u00e9\\x41' > f"]).is_empty());
        assert!(v(&[r"grep 'eq$' f | head -4"]).is_empty());
        assert!(v(&[r#"echo "exit: $?"; [ -f x ] && echo "a[[0]]""#]).is_empty());
        assert!(
            v(&[
                "cat > a.kel <<'EOF'",
                r"printf '\x41' // echo -e [[ $'",
                "EOF",
                "echo ok"
            ])
            .is_empty()
        );
        assert!(v(&["cat <<-E | tr a b", "echo -n", "E"]).is_empty());
        assert!(v(&["echo -- -e", "echo x-e -e2"]).is_empty());
    }

    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut es: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        es.sort();
        for p in es {
            if p.is_dir() {
                collect(&p, out);
            } else if p.extension().is_some_and(|x| x == "t") {
                out.push(p);
            }
        }
    }

    /// `diktor/test` と `rustkeleut/conformance` のすべての `.t` を調べる。
    #[test]
    fn すべての_t_が_posix_の_sh_で書かれている() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        collect(&root.join("conformance"), &mut files);
        let n_conf = files.len();
        collect(&root.join("../diktor/test"), &mut files);
        assert!(n_conf > 0 && files.len() > n_conf, "{} 個", files.len());
        let mut bad = Vec::new();
        for f in &files {
            let items = cram::parse(&std::fs::read(f).unwrap());
            for c in cram::commands(&items) {
                for what in violations(&c.text) {
                    bad.push(format!("{}:{}: {what}", f.display(), c.line));
                }
            }
        }
        assert!(
            bad.is_empty(),
            "POSIX の sh の外の書き方:\n{}",
            bad.join("\n")
        );
    }
}
