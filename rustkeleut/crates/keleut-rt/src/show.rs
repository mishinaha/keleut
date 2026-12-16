//! 値の表記を上限まで書くバッファ。
//!
//! 診断(IRSpec 付録 B の `<値>`)と `keleut repl` の表示は、値の表記を [`ShowBuf`] に字句の単位で書く。
//! 表記が [`SHOW_LIMIT`] バイトを超えるときは、上限に収まる字句までを書き、末尾に [`SHOW_CUT`] を付ける。
//!
//! 可変配列を通して循環する値の表記には終わりがない。
//! 循環がなくても、同じ値を何度も共有する値の表記は、値の大きさの指数関数になることがある。
//! 値をたどる処理は、子の値に進む前に必ず 1 つの字句を書くので、上限で止めれば、たどる回数も深さも上限を超えない。
//!
//! 同じ上限と印が、Diktor の `lib/value.ml` と `host/keleut-host.mjs` にもある。

/// 値の表記の上限(バイト数)。[`SHOW_CUT`] の長さは含まない。
pub const SHOW_LIMIT: usize = 32_768;

/// 上限で打ち切った表記の末尾に付ける印。
///
/// 文字列の中の ASCII でないバイトはエスケープになり、識別子には `…` を書けないので、打ち切らない表記の末尾には現れない。
pub const SHOW_CUT: &str = "…(以下省略)";

/// 上限に達したことを表す。値をたどる処理は、これを `?` で返して終わる。
#[derive(Debug, PartialEq, Eq)]
pub struct Full;

/// 字句を 1 つずつ書くバッファ。
#[derive(Default)]
pub struct ShowBuf {
    out: Vec<u8>,
    full: bool,
}

impl ShowBuf {
    /// 空のバッファを作る。
    pub fn new() -> Self {
        Self::default()
    }

    /// 字句 `t` を書く。
    ///
    /// 書くと上限を超えるときは、何も書かずに [`Full`] を返す。
    /// その後の呼び出しも、何も書かずに [`Full`] を返す。
    pub fn put(&mut self, t: &[u8]) -> Result<(), Full> {
        if self.full || self.out.len() + t.len() > SHOW_LIMIT {
            self.full = true;
            return Err(Full);
        }
        self.out.extend_from_slice(t);
        Ok(())
    }

    /// 文字列 `s` を引用符で囲んで書く。引用符と、1 文字かエスケープ 1 つを、それぞれ 1 つの字句とする。
    pub fn put_str(&mut self, s: &[u8]) -> Result<(), Full> {
        self.put(b"\"")?;
        for &b in s {
            match b {
                b'"' => self.put(b"\\\"")?,
                b'\\' => self.put(b"\\\\")?,
                b'\n' => self.put(b"\\n")?,
                b'\t' => self.put(b"\\t")?,
                b'\r' => self.put(b"\\r")?,
                8 => self.put(b"\\b")?,
                0x20..=0x7e => self.put(&[b])?,
                _ => self.put(&[b'\\', b'0' + b / 100, b'0' + b / 10 % 10, b'0' + b % 10])?,
            }
        }
        self.put(b"\"")
    }

    /// 書いた表記を返す。上限に達していれば、末尾に [`SHOW_CUT`] を付ける。
    pub fn finish(mut self) -> Vec<u8> {
        if self.full {
            self.out.extend_from_slice(SHOW_CUT.as_bytes());
        }
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(f: impl FnOnce(&mut ShowBuf) -> Result<(), Full>) -> (Result<(), Full>, String) {
        let mut b = ShowBuf::new();
        let r = f(&mut b);
        (r, String::from_utf8(b.finish()).unwrap())
    }

    #[test]
    fn 文字列は_ocaml_の規則で書く() {
        let (r, s) = text(|b| b.put_str("a\"\\\n\t\r\x08\x00'é\x7f".as_bytes()));
        assert_eq!(r, Ok(()));
        assert_eq!(s, "\"a\\\"\\\\\\n\\t\\r\\b\\000'\\195\\169\\127\"");
    }

    #[test]
    fn 上限ちょうどまでは印を付けない() {
        let fit = vec![b'a'; SHOW_LIMIT - 2];
        let (r, s) = text(|b| b.put_str(&fit));
        assert_eq!((r, s.len()), (Ok(()), SHOW_LIMIT));
        assert!(s.ends_with("a\""));
        // 1 バイト長いと、閉じる引用符が入らない。
        let over = vec![b'a'; SHOW_LIMIT - 1];
        let (r, s) = text(|b| b.put_str(&over));
        assert_eq!((r, s.len()), (Err(Full), SHOW_LIMIT + SHOW_CUT.len()));
        assert!(s.ends_with("a…(以下省略)"));
    }

    #[test]
    fn 字句の途中で切らない() {
        // 残り 3 バイトに、4 バイトのエスケープは入らない。
        let (r, s) = text(|b| {
            b.put(&vec![b'x'; SHOW_LIMIT - 4])?;
            b.put_str(&[0xc3])
        });
        assert_eq!(r, Err(Full));
        assert!(s.ends_with("xx\"…(以下省略)"));
        assert_eq!(s.len(), SHOW_LIMIT - 3 + SHOW_CUT.len());
        // 上限より長い名前は、1 バイトも書かない。
        let (r, s) = text(|b| b.put(&vec![b'n'; SHOW_LIMIT + 1]));
        assert_eq!((r, s.as_str()), (Err(Full), SHOW_CUT));
    }

    #[test]
    fn 上限に達した後は短い字句も書かない() {
        let (r, s) = text(|b| {
            b.put(&vec![b'x'; SHOW_LIMIT - 1])?;
            assert_eq!(b.put(b", "), Err(Full));
            b.put(b")")
        });
        assert_eq!(r, Err(Full));
        assert_eq!(s.len(), SHOW_LIMIT - 1 + SHOW_CUT.len());
    }
}
