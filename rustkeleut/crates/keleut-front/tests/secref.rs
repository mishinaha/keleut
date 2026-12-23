//! 診断の中の節番号が、言語仕様の実在する節を指していることを確かめる検査である。
//!
//! 2 つの実装(Diktor と RustKeleut)のソースの文字列リテラルの中の `§` を拾い、次の 2 つを調べる。
//!
//! - 形が「LangSpec §N」であること。続けて書く番号は「、§N」の形であること。
//!   文書名のない節番号は、どの文書の節かが利用者に分からない。
//! - N が `doc/LangSpec.md` の見出しの番号にあること。
//!   言語仕様の節を動かしたときに、診断が指す先が古くなったことに気づくためである。
//!
//! コメントの中の `§` は調べない。
//! 調べるのは、`§` を文字のまま書いたリテラルだけである。
//! リテラルの本文のエスケープは解かないので、`§` をエスケープで書いた参照と、`§` を使わずに節を指す文言は拾わない。
//! 読むのは、`diktor/lib/*.ml`、`diktor/lib/parser.mly`、`diktor/bin/main.ml` と、
//! `rustkeleut/crates/*/src` の下の `.rs` である。
//! menhir から生成する `tables.rs` は、診断の文言を持たないので読まない。
//!
//! 字句の読み方は、文字列リテラルを取り出すのに足りるだけの簡単なものである。
//! 文字列かコメントが閉じないままファイルが終わったときは、読み方がずれたものとして失敗させる。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// 文字列リテラル 1 個である。始まりの行の番号と、引用符の間の本文(エスケープは解かない)を持つ。
type Lit = (usize, String);

/// Rust のソースから、コメントの外の文字列リテラルを取り出す。
fn rust_strings(src: &str) -> Result<Vec<Lit>, String> {
    let c: Vec<char> = src.chars().collect();
    let n = c.len();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    while i < n {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch == '/' && i + 1 < n && c[i + 1] == '/' {
            while i < n && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && i + 1 < n && c[i + 1] == '*' {
            let start = line;
            let mut depth = 1;
            i += 2;
            while depth > 0 {
                if i >= n {
                    return Err(format!("{start} 行: コメントが閉じていない"));
                }
                if c[i] == '/' && i + 1 < n && c[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && i + 1 < n && c[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if ch == 'r'
            && (i == 0 || !ident(c[i - 1]) || (c[i - 1] == 'b' && (i < 2 || !ident(c[i - 2]))))
        {
            // 生の文字列 r"…"、r#"…"# である。`r` で始まる識別子と区別するために、`#` の並びの後の `"` を確かめる。
            let mut j = i + 1;
            while j < n && c[j] == '#' {
                j += 1;
            }
            if j < n && c[j] == '"' {
                let hashes = j - (i + 1);
                let start = line;
                let mut k = j + 1;
                let mut body = String::new();
                loop {
                    if k >= n {
                        return Err(format!("{start} 行: 生の文字列が閉じていない"));
                    }
                    if c[k] == '"'
                        && k + hashes < n
                        && c[k + 1..=k + hashes].iter().all(|&x| x == '#')
                    {
                        break;
                    }
                    if c[k] == '\n' {
                        line += 1;
                    }
                    body.push(c[k]);
                    k += 1;
                }
                out.push((start, body));
                i = k + 1 + hashes;
            } else {
                i += 1;
            }
        } else if ch == '"' {
            let start = line;
            let mut body = String::new();
            i += 1;
            loop {
                if i >= n {
                    return Err(format!("{start} 行: 文字列が閉じていない"));
                }
                if c[i] == '"' {
                    break;
                }
                if c[i] == '\\' && i + 1 < n {
                    body.push(c[i]);
                    i += 1;
                }
                if c[i] == '\n' {
                    line += 1;
                }
                body.push(c[i]);
                i += 1;
            }
            out.push((start, body));
            i += 1;
        } else if ch == '\'' {
            // 文字リテラルか、ライフタイムである。文字リテラルの中の `"` を文字列の始まりと読まないために区別する。
            if i + 1 < n && c[i + 1] == '\\' {
                i += 3;
                while i < n && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if i + 2 < n && c[i + 2] == '\'' {
                i += 3;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    Ok(out)
}

/// OCaml と menhir のソースから、コメントの外の文字列リテラルと引用文字列 `{id|…|id}` を取り出す。
fn ocaml_strings(src: &str) -> Result<Vec<Lit>, String> {
    let c: Vec<char> = src.chars().collect();
    let n = c.len();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = 1;
    while i < n {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch == '(' && i + 1 < n && c[i + 1] == '*' {
            let start = line;
            let mut depth = 1;
            i += 2;
            while depth > 0 {
                if i >= n {
                    return Err(format!("{start} 行: コメントが閉じていない"));
                }
                if c[i] == '(' && i + 1 < n && c[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && i + 1 < n && c[i + 1] == ')' {
                    depth -= 1;
                    i += 2;
                } else {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if ch == '"' {
            let start = line;
            let mut body = String::new();
            i += 1;
            loop {
                if i >= n {
                    return Err(format!("{start} 行: 文字列が閉じていない"));
                }
                if c[i] == '"' {
                    break;
                }
                if c[i] == '\\' && i + 1 < n {
                    body.push(c[i]);
                    i += 1;
                }
                if c[i] == '\n' {
                    line += 1;
                }
                body.push(c[i]);
                i += 1;
            }
            out.push((start, body));
            i += 1;
        } else if ch == '{' {
            let mut j = i + 1;
            while j < n && (c[j].is_ascii_lowercase() || c[j] == '_') {
                j += 1;
            }
            if j < n && c[j] == '|' {
                let mut close: Vec<char> = vec!['|'];
                close.extend(&c[i + 1..j]);
                close.push('}');
                let start = line;
                let mut k = j + 1;
                let mut body = String::new();
                loop {
                    if k + close.len() > n {
                        return Err(format!("{start} 行: 引用文字列が閉じていない"));
                    }
                    if c[k..k + close.len()] == close[..] {
                        break;
                    }
                    if c[k] == '\n' {
                        line += 1;
                    }
                    body.push(c[k]);
                    k += 1;
                }
                out.push((start, body));
                i = k + close.len();
            } else {
                i += 1;
            }
        } else if ch == '\'' {
            // 文字リテラルか、型変数や識別子の `'` である。
            if i + 1 < n && c[i + 1] == '\\' {
                i += 3;
                while i < n && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if i + 2 < n && c[i + 2] == '\'' {
                i += 3;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    Ok(out)
}

/// `doc/LangSpec.md` の見出しの番号(`## 13. …` の `13`、`### 13.2. …` の `13.2`)を集める。
fn headings(spec: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for l in spec.lines() {
        let rest = l.trim_start_matches('#');
        let level = l.len() - rest.len();
        if !(2..=6).contains(&level) {
            continue;
        }
        let Some(rest) = rest.strip_prefix(' ') else {
            continue;
        };
        let (num, len) = number(rest);
        if !num.is_empty() && rest[len..].starts_with(". ") {
            set.insert(num);
        }
    }
    set
}

/// `s` の先頭の節番号(数字の並びを `.` でつないだもの)と、そのバイト数を返す。なければ空である。
fn number(s: &str) -> (String, usize) {
    let b = s.as_bytes();
    let mut i = 0;
    loop {
        let d = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == d {
            // 数字がない。直前の `.` は番号に含めない。
            i = d.saturating_sub(1);
            break;
        }
        if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
            i += 1;
        } else {
            break;
        }
    }
    (s[..i].to_string(), i)
}

/// 文字列リテラルの本文 `text` の中の `§` を調べる。
/// 節番号の参照の個数と、問題の説明の列を返す。
fn check(text: &str, sections: &BTreeSet<String>) -> (usize, Vec<String>) {
    let mut count = 0;
    let mut problems = Vec::new();
    // 直前の参照の番号が終わったバイト位置である。「、§N」は、ここから続くときにだけ認める。
    let mut chain_end: Option<usize> = None;
    for (at, _) in text.match_indices('§') {
        let before = &text[..at];
        let after = &text[at + '§'.len_utf8()..];
        let (num, len) = number(after);
        let head = before.ends_with("LangSpec ");
        let cont = before.ends_with('、') && chain_end == Some(at - '、'.len_utf8());
        if num.is_empty() || !(head || cont) {
            problems.push("§ が「LangSpec §N」(続きは「、§N」)の形でない".to_string());
            chain_end = None;
            continue;
        }
        count += 1;
        chain_end = Some(at + '§'.len_utf8() + len);
        if !sections.contains(&num) {
            problems.push(format!("LangSpec に §{num} の見出しがない"));
        }
    }
    (count, problems)
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_rs(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs")
            && p.file_name().is_some_and(|x| x != "tables.rs")
        {
            out.push(p);
        }
    }
}

fn set(nums: &[&str]) -> BTreeSet<String> {
    nums.iter().map(|s| s.to_string()).collect()
}

#[test]
fn 節番号の形と見出しを調べる() {
    let s = set(&["6.3", "8", "13.2", "18.2"]);
    assert_eq!(check("のためのものです。LangSpec §8)", &s), (1, vec![]));
    assert_eq!(check("通りません。LangSpec §6.3、§18.2)", &s), (2, vec![]));
    assert_eq!(
        check("(LangSpec §13.2)。LangSpec §8 も見よ", &s),
        (2, vec![])
    );
    assert_eq!(check("節番号のない文言", &s), (0, vec![]));
    // 文書名がない形、別の文書名の形、続きの書き方が違う形。
    for bad in [
        "書いてください。§9)",
        "ありません — 仕様 §9)。",
        "書けません(sample.kel §9)",
        "LangSpec §6.3 と §18.2",
        "LangSpec §6.3、 §18.2",
        "LangSpec §",
        "LangSpec の §8",
        "、§8",
    ] {
        let (_, p) = check(bad, &s);
        assert!(p.iter().any(|x| x.contains("形でない")), "{bad}: {p:?}");
    }
    // 見出しにない番号。番号の後ろの `.` は番号に含めない。
    assert_eq!(
        check("LangSpec §13.9)", &s).1,
        vec!["LangSpec に §13.9 の見出しがない"]
    );
    assert_eq!(
        check("LangSpec §6.3、§99", &s).1,
        vec!["LangSpec に §99 の見出しがない"]
    );
    assert_eq!(check("LangSpec §8.", &s), (1, vec![]));
    assert_eq!(
        check("LangSpec §13", &s).1,
        vec!["LangSpec に §13 の見出しがない"]
    );
}

#[test]
fn 見出しの番号を集める() {
    let h = headings(
        "# 題\n\n## 13. エフェクト\n\n### 13.2. 行\n\n本文 ## 99. \n## 付録 A. 文法\n### A.1. 記法\n##14. 空白なし\n",
    );
    assert_eq!(h, set(&["13", "13.2"]));
}

#[test]
fn 文字列リテラルを取り出す() {
    let rs = "// \"a §1\"\n/* \"b\" /* 入れ子 */ \"c\" */\nlet x = \"d\\\"e\"; let c = '\"'; let l: &'static str = r#\"f\"g\"#;\nlet r = b'\\'';\n\"h\"";
    let got: Vec<Lit> = rust_strings(rs).unwrap();
    assert_eq!(
        got,
        vec![
            (3, "d\\\"e".to_string()),
            (3, "f\"g".to_string()),
            (5, "h".to_string())
        ]
    );
    assert!(rust_strings("let x = \"閉じない").is_err());
    let ml = "(* \"a\" (* 入れ子 *) *)\nlet x = \"d\\\"e\" ^ {|f\"g|} ^ {id|h|id}\nlet c = '\"' and f (x : 'a) = x'\nlet y = \"i\"";
    let got: Vec<Lit> = ocaml_strings(ml).unwrap();
    assert_eq!(
        got,
        vec![
            (2, "d\\\"e".to_string()),
            (2, "f\"g".to_string()),
            (2, "h".to_string()),
            (4, "i".to_string())
        ]
    );
    assert!(ocaml_strings("(* 閉じない").is_err());
}

/// 2 つの実装のソースの文字列リテラルを調べる。
#[test]
fn 診断の節番号が_langspec_の見出しにある() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let spec = std::fs::read_to_string(root.join("doc/LangSpec.md")).unwrap();
    let sections = headings(&spec);
    assert!(sections.len() > 50, "見出しの番号が {} 個", sections.len());

    let mut ml: Vec<PathBuf> = std::fs::read_dir(root.join("diktor/lib"))
        .expect("diktor/lib が読めない(サブモジュールを取り出すこと)")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ml"))
        .collect();
    ml.sort();
    assert!(!ml.is_empty());
    ml.push(root.join("diktor/lib/parser.mly"));
    ml.push(root.join("diktor/bin/main.ml"));
    let mut rs = Vec::new();
    let mut crates: Vec<PathBuf> = std::fs::read_dir(root.join("rustkeleut/crates"))
        .unwrap()
        .map(|e| e.unwrap().path().join("src"))
        .filter(|p| p.is_dir())
        .collect();
    crates.sort();
    for d in &crates {
        collect_rs(d, &mut rs);
    }
    assert!(!rs.is_empty());

    let mut bad = Vec::new();
    // 実装ごとの、節番号の参照の個数である。0 個なら、文字列を取り出せていない。
    let mut counts = [0usize; 2];
    for (which, files) in [&ml, &rs].into_iter().enumerate() {
        for f in files {
            let src = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            let lits = if which == 0 {
                ocaml_strings(&src)
            } else {
                rust_strings(&src)
            };
            let lits = match lits {
                Ok(l) => l,
                Err(e) => {
                    bad.push(format!("{}:{e}", f.display()));
                    continue;
                }
            };
            for (line, text) in lits {
                let (n, problems) = check(&text, &sections);
                counts[which] += n;
                for p in problems {
                    bad.push(format!("{}:{line}: {p}", f.display()));
                }
            }
        }
    }
    assert!(bad.is_empty(), "診断の節番号:\n{}", bad.join("\n"));
    assert!(
        counts[0] > 0 && counts[1] > 0,
        "節番号の参照が見つからない(Diktor {} 個、RustKeleut {} 個)",
        counts[0],
        counts[1]
    );
}
