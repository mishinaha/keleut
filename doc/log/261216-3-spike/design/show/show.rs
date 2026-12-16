// crates/keleut-rt/src/show.rs(新設)の骨組み。コンパイルしていない。
/// 値の表記の上限(バイト数)。Diktor の value.ml と host の keleut-host.mjs にも同じ値がある。
pub const SHOW_LIMIT: usize = 32_768;
/// 上限で打ち切った表記の末尾に書く印。
pub const SHOW_CUT: &str = "…(以下省略)";

/// 上限に達したことを表す。`?` で値をたどる処理から抜ける。
pub struct Full;

/// 字句を 1 つずつ書くバッファ。
pub struct ShowBuf { out: Vec<u8>, full: bool }
impl ShowBuf {
    pub fn new() -> Self { ShowBuf { out: Vec::new(), full: false } }
    /// 字句を 1 つ書く。書くと上限を超えるなら何も書かずに `Full` を返し、以後も書かない。
    pub fn put(&mut self, t: &[u8]) -> Result<(), Full> {
        if self.full || self.out.len() + t.len() > SHOW_LIMIT { self.full = true; return Err(Full); }
        self.out.extend_from_slice(t);
        Ok(())
    }
    /// 文字列を、引用符と、1 バイトごとの表記に分けて書く。
    pub fn put_str(&mut self, s: &[u8]) -> Result<(), Full> {
        self.put(b"\"")?;
        let mut e = [0u8; 4];
        for &b in s { let n = escape_byte(b, &mut e); self.put(&e[..n])?; }   // escape_into の 1 バイト版
        self.put(b"\"")
    }
    pub fn finish(mut self) -> Vec<u8> {
        if self.full { self.out.extend_from_slice(SHOW_CUT.as_bytes()); }
        self.out
    }
}

/// たどっている途中の並び。要素そのものは積まない。
struct Seq { w: Word, base: usize, i: usize, n: usize, close: &'static str, shape: Option<u32> }

impl Rt<'_> {
    pub fn show(&self, w: Word) -> Vec<u8> {                 // シグネチャは変えない
        let mut o = ShowBuf::new();
        let _ = self.show_to(&mut o, w);
        o.finish()
    }
    /// 付録 B の 9 番の引数の組。上限は組の全体に掛かる(effect::args_text はこれに置き換えて消す)。
    pub fn show_args(&self, xs: &[Word]) -> Vec<u8> {
        let mut o = ShowBuf::new();
        let _ = (|| {
            o.put(b"(")?;
            for (i, &x) in xs.iter().enumerate() {
                if i > 0 { o.put(b", ")?; }
                self.show_to(&mut o, x)?;
            }
            o.put(if xs.len() == 1 { b",)" } else { b")" })
        })();
        o.finish()
    }
    fn show_to(&self, o: &mut ShowBuf, w: Word) -> Result<(), Full> {
        let mut work: Vec<Seq> = Vec::new();
        self.show_one(o, &mut work, w)?;
        while let Some(f) = work.last_mut() {
            if f.i == f.n { let c = f.close; work.pop(); o.put(c.as_bytes())?; continue; }
            let (i, w, base, shape) = (f.i, f.w, f.base, f.shape);
            f.i += 1;
            if i > 0 { o.put(b", ")?; }
            if let Some(s) = shape {
                let l = self.shapes.labels(RtShape(s))[i];
                o.put(display_name(&self.prog.labels[l as usize]).as_bytes())?;
                o.put(b" = ")?;
            }
            // SAFETY: w は生きているオブジェクトで、i は要素数より小さい。たどる間は確保も GC も起きない。
            self.show_one(o, &mut work, Word(unsafe { value::get(w, base + i) }))?;
        }
        Ok(())
    }
    /// 値 w の先頭の字句を書く。要素を持つ値なら、開く括弧を書いて並びを work に積む。
    fn show_one(&self, o: &mut ShowBuf, work: &mut Vec<Seq>, w: Word) -> Result<(), Full> {
        // 分岐はいまの Rt::show と同じ。例:
        //   Str    => o.put_str(self.str_bytes(w))
        //   Record => tuple なら put("(") と Seq{base: 2, close: if n == 1 { ",)" } else { ")" }, shape: None}
        //             でなければ put("{") と Seq{base: 2, close: "}", shape: Some(shape)}
        //   Variant=> put("#名前")。ペイロードが Unit でなければ put("(") と Seq{base: 2, n: 1, close: ")"}
        //   Data   => put(名前) と put("(") と Seq{base: 2, close: ")"}
        //   Array  => put("[") と Seq{base: 1, close: "]"}      MArray => put("<mutable [") と Seq{base: 1, close: "]>"}
        unimplemented!()
    }
}
