//! `.t` のコマンドが POSIX の `sh` の外の機能を使っていないことを確かめる検査である。
//!
//! kconform も dune の cram も、`.t` のコマンドを PATH の `sh` で実行する。
//! `sh` が bash のときにだけ通る書き方があると、ほかの `sh`(dash など)では出力が変わる。
//! ここでは、過去に紛れ込んだ書き方と、紛れ込みやすい書き方を拒否する。
//!
//! - `printf` の書式の `\x`、`\u`、`\e`、`\c`。バイトは 3 桁の 8 進表記 `\ooo` で書く。
//! - `echo -e` と `echo -n`(`-ne` のように重ねた形を含む)。`printf` を使う。
//! - `[[`。`[` を使う。
//! - `$'...'` の引用。
//!
//! ヒアドキュメントの本体は、シェルが解釈しないので調べない。
//!
//! 検査は、シェルの文法を完全には読まない。次の点は、厳しい側か緩い側に倒してある。
//!
//! - `printf` のエスケープは、`printf` という語を含む論理的な 1 行の全体で探す。
//!   書式でない引数や、同じ行の別のコマンド(sed のパターンなど)、コメントの中のものも拒否する。
//!   そういうデータは、ヒアドキュメントで書く。
//! - 二重引用符の中は、`[[` と `$'` を探さない。`"$(...)"` の中のコマンドも探さない。
//!   `"$(...)"` の中に引用符を入れ子に書いた行は、`閉じていない引用` として拒否する。
//!   そういう行は、先に変数に入れるなどして書き直す。
//!
//! 外部のコマンド(GNU の coreutils、sed、grep、python3、`bash -c`)と `ulimit -v` は、この検査の対象ではない。

/// コマンドの行の並び `text` から、POSIX の外の書き方を探す。
/// 見つけた書き方の名前を返す。
///
/// 引用とヒアドキュメントの状態を、行をまたいで追う。
/// コマンドの終わりで引用かヒアドキュメントが閉じていなければ、それも報告する。
/// この検査の読み方が実際のシェルとずれたときに、後ろの行を黙って読み飛ばさないためである。
pub fn violations(text: &[Vec<u8>]) -> Vec<&'static str> {
    #[derive(PartialEq, Clone, Copy)]
    enum Q {
        No,
        Single,
        Double,
    }
    let mut found = Vec::new();
    let mut add = |s: &'static str| {
        if !found.contains(&s) {
            found.push(s);
        }
    };
    let mut q = Q::No;
    // 読んでいる途中のヒアドキュメントの、終端の語と、行頭のタブを除くかどうかである。
    let mut pending: Vec<(Vec<u8>, bool)> = Vec::new();
    // 引用か行末の `\` で次の行へ続く行をつないだ、論理的な 1 行である。
    let mut logical: Vec<u8> = Vec::new();
    let check_logical = |l: &mut Vec<u8>, add: &mut dyn FnMut(&'static str)| {
        if contains_word(l, b"printf") {
            for e in printf_escapes(l) {
                add(e);
            }
        }
        for e in echo_flags(l) {
            add(e);
        }
        l.clear();
    };
    for l in text {
        if q == Q::No
            && let Some((w, strip)) = pending.first()
        {
            let body = if *strip {
                let n = l.iter().take_while(|b| **b == b'\t').count();
                &l[n..]
            } else {
                &l[..]
            };
            if body == &w[..] {
                pending.remove(0);
            }
            continue;
        }
        let mut heredocs = Vec::new();
        let mut continued = false;
        // 算術展開 `$((...))` の中では、`<<` はシフトの演算子である。
        let mut arith = false;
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
                    let at_word =
                        i == 0 || l[i - 1].is_ascii_whitespace() || b";&|()`".contains(&l[i - 1]);
                    if c == b'\\' {
                        if i + 1 == l.len() {
                            continued = true;
                        }
                        i += 1;
                    } else if c == b'$' && l[i + 1..].starts_with(b"((") {
                        arith = true;
                        i += 2;
                    } else if arith && c == b')' && l.get(i + 1) == Some(&b')') {
                        arith = false;
                        i += 1;
                    } else if c == b'#' && at_word {
                        // コメントである。行の残りは読まない。
                        break;
                    } else if c == b'$' && l.get(i + 1) == Some(&b'\'') {
                        add("$'");
                        q = Q::Single;
                        i += 1;
                    } else if c == b'\'' {
                        q = Q::Single;
                    } else if c == b'"' {
                        q = Q::Double;
                    } else if !arith
                        && c == b'<'
                        && l.get(i + 1) == Some(&b'<')
                        && l.get(i + 2) != Some(&b'<')
                    {
                        if let Some((w, strip, n)) = heredoc_word(&l[i + 2..]) {
                            heredocs.push((w, strip));
                            i += 1 + n;
                        } else {
                            i += 1;
                        }
                    } else if c == b'['
                        && l.get(i + 1) == Some(&b'[')
                        && at_word
                        && l.get(i + 2).is_none_or(|b| b.is_ascii_whitespace())
                    {
                        add("[[");
                        i += 1;
                    }
                }
            }
            i += 1;
        }
        logical.extend_from_slice(l);
        logical.push(b'\n');
        if q == Q::No && !continued {
            check_logical(&mut logical, &mut add);
        }
        pending.extend(heredocs);
    }
    check_logical(&mut logical, &mut add);
    if q != Q::No {
        add("閉じていない引用");
    }
    if !pending.is_empty() {
        add("閉じていないヒアドキュメント");
    }
    found
}

/// `<<` の直後の `r` から、ヒアドキュメントの終端の語を読む。
/// `<<WORD`、`<<'WORD'`、`<<"WORD"`、`<<\WORD`、`<<-WORD` の形を読む。
/// 終端の語、行頭のタブを除くかどうか(`<<-`)、読んだバイト数を返す。
fn heredoc_word(r: &[u8]) -> Option<(Vec<u8>, bool, usize)> {
    let mut n = 0;
    let strip = r.first() == Some(&b'-');
    if strip {
        n += 1;
    }
    while r.get(n) == Some(&b' ') {
        n += 1;
    }
    let w: Vec<u8> = match r.get(n) {
        Some(&c) if c == b'\'' || c == b'"' => {
            let w: Vec<u8> = r[n + 1..].iter().copied().take_while(|b| *b != c).collect();
            n += w.len() + 2;
            w
        }
        _ => {
            if r.get(n) == Some(&b'\\') {
                n += 1;
            }
            let w: Vec<u8> = r[n..]
                .iter()
                .copied()
                .take_while(|b| !b.is_ascii_whitespace() && !b";&|()<>".contains(b))
                .collect();
            n += w.len();
            w
        }
    };
    (!w.is_empty()).then_some((w, strip, n))
}

/// `echo` の直後のオプションの語から、`-n` と `-e`(`-ne` のように重ねた形を含む)を探す。
fn echo_flags(l: &[u8]) -> Vec<&'static str> {
    let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut found = Vec::new();
    for i in 0..l.len() {
        if !(l[i..].starts_with(b"echo") && (i == 0 || !is_id(l[i - 1]) && l[i - 1] != b'-')) {
            continue;
        }
        let mut r = &l[i + 4..];
        loop {
            let n = r.iter().take_while(|c| **c == b' ').count();
            if n == 0 {
                break;
            }
            r = &r[n..];
            let w: &[u8] = &r[..r
                .iter()
                .take_while(|c| !c.is_ascii_whitespace() && !b";&|()".contains(c))
                .count()];
            if w.len() < 2 || w[0] != b'-' || !w[1..].iter().all(|c| b"neE".contains(c)) {
                break;
            }
            if w.contains(&b'n') && !found.contains(&"echo -n") {
                found.push("echo -n");
            }
            if (w.contains(&b'e') || w.contains(&b'E')) && !found.contains(&"echo -e") {
                found.push("echo -e");
            }
            r = &r[w.len()..];
        }
    }
    found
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

/// `printf` を含む行から、`printf` に届く POSIX の外のエスケープを探す。
///
/// シェルの引用を追って、`printf` が受け取る文字列で判定する。
/// 単一引用符の中では、`\\` は 2 文字のまま届くので 1 組として読み飛ばす。`'\\u00e9'` は当たらない。
/// 二重引用符の中と引用の外では、シェルが `\\` を `\` 1 文字にするので、`"\\x41"` は `\x41` として届く。
/// 引用の外の `\x` は、シェルが `\` を取り除くので当たらない。
fn printf_escapes(l: &[u8]) -> Vec<&'static str> {
    fn name(c: u8) -> Option<&'static str> {
        match c {
            b'x' => Some("printf \\x"),
            b'u' | b'U' => Some("printf \\u"),
            b'e' | b'E' => Some("printf \\e"),
            b'c' => Some("printf \\c"),
            _ => None,
        }
    }
    let mut found = Vec::new();
    // 0 は引用の外、1 は単一引用符の中、2 は二重引用符の中である。
    let mut q = 0;
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let next = l.get(i + 1).copied();
        match (q, c) {
            (1, b'\'') | (2, b'"') => q = 0,
            (0, b'\'') => q = 1,
            (0, b'"') => q = 2,
            (1, b'\\') => {
                if let Some(n) = next.and_then(name) {
                    found.push(n);
                }
                i += 1;
            }
            (0 | 2, b'\\') => {
                if next == Some(b'\\') {
                    // `\\` は `\` 1 文字になり、次の文字とエスケープを作る。
                    if let Some(n) = l.get(i + 2).copied().and_then(name) {
                        found.push(n);
                        i += 1;
                    }
                } else if q == 2
                    && !matches!(next, Some(b'$' | b'`' | b'"' | b'\n'))
                    && let Some(n) = next.and_then(name)
                {
                    // 二重引用符の中では、この `\` はそのまま届く。
                    found.push(n);
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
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
        assert_eq!(v(&["echo -ne x"]), ["echo -n", "echo -e"]);
        assert_eq!(v(&["echo -n -E x"]), ["echo -n", "echo -e"]);
        assert_eq!(v(&["printf 'a\\", "\\x41'"]), ["printf \\x"]);
        assert_eq!(v(&["printf \\", "  '\\x41'"]), ["printf \\x"]);
        assert_eq!(
            v(&["echo a # it's", "if [[ -f x ]]; then echo b; fi"]),
            ["[["]
        );
        assert_eq!(v(&[r#"printf "\\x41\n""#]), ["printf \\x"]);
        assert_eq!(v(&[r#"printf "\x41\n""#]), ["printf \\x"]);
        assert_eq!(v(&[r"printf \\x41\\n"]), ["printf \\x"]);
        assert_eq!(v(&["x=`[[ -f a ]] && echo b`"]), ["[["]);
        assert_eq!(v(&["echo 'a"]), ["閉じていない引用"]);
        assert_eq!(v(&["cat <<EOF", "a"]), ["閉じていないヒアドキュメント"]);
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
        assert!(v(&["echo -- -e", "echo x-e -e2", "echo -x", "my-echo -n"]).is_empty());
        assert!(v(&["echo a # don't", "grep 'x$' f"]).is_empty());
        assert!(v(&["echo a#b 'x$' $#"]).is_empty());
        assert!(v(&[r#"printf '%s\n' "a\$x" \x41 "\\n""#]).is_empty());
        assert!(v(&["cat <<-E; cat <<\\F", "\tE", "echo -n", "F"]).is_empty());
        assert!(
            v(&[
                "cat > a <<'A' && cat > b <<'B'",
                "[[",
                "A",
                "$'",
                "B",
                "echo $((1 << 2))"
            ])
            .is_empty()
        );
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
