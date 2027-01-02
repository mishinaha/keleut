//! 型検査の中核(`keleut_front::types`)のテストである。
//!
//! 期待する文字列は、Diktor の `--type-check` の出力(diktor/test の typecheck.t などの期待出力)をコピーしたものである。
//! 環境変数 `KELEUT_FRONT_DIKTOR` に本物の diktor のパスを設定すると、`KELEUT_FRONT_CORPUS`(既定は `conformance/corpus`)のすべての `.kel` ファイルでも Diktor と比較する。
//! 比較するのは、プレリュードありの `--type-check` の出力(標準出力の後ろに標準エラーをつないだもの)と終了コードである。

use keleut_front::types::check::{
    CheckOptions, Stop, check_files, check_limits, check_program, on_check_stack, render_line,
};
use keleut_front::types::load::{SourceFs, StdFs, normalize_display};
use std::collections::HashMap;

/// ファイル名から内容を引く表を、ファイルシステムの代わりに読む `SourceFs` の実装である。
struct MemFs(HashMap<String, Vec<u8>>);

/// 表は、`normalize_display` で正規化したパスをキーにして引く。
/// 正規化では、`.` を取り除き、`..` を直前の要素とともに取り除く。
impl SourceFs for MemFs {
    fn read(&mut self, p: &str) -> Result<Vec<u8>, String> {
        self.0
            .get(&normalize_display(p))
            .cloned()
            .ok_or_else(|| format!("{p}: No such file or directory"))
    }
    fn exists(&mut self, p: &str) -> bool {
        self.0.contains_key(&normalize_display(p))
    }
    fn realpath(&mut self, p: &str) -> Result<String, String> {
        let k = normalize_display(p);
        // 登録したファイルのパスのほかに、そのファイルを含むディレクトリのパスも受ける。
        let is_dir = k.is_empty() || self.0.keys().any(|f| f.starts_with(&format!("{k}/")));
        if self.0.contains_key(&k) || is_dir {
            Ok(format!("/mem/{k}"))
        } else {
            Err(format!("{p}: No such file or directory"))
        }
    }
}

/// 相対パスを、フィールド `0` のディレクトリからのパスとして読む `SourceFs` の実装である。
/// プロセスの作業ディレクトリを変えずに、別のディレクトリで実行したのと同じ結果を得るために使う。
/// エラーメッセージの中のパスは、渡された相対パスに戻す。
struct DirFs(std::path::PathBuf);

impl DirFs {
    fn at(&self, p: &str) -> String {
        if p.starts_with('/') {
            p.to_string()
        } else {
            self.0.join(p).to_string_lossy().into_owned()
        }
    }
}

impl SourceFs for DirFs {
    fn read(&mut self, p: &str) -> Result<Vec<u8>, String> {
        let q = self.at(p);
        StdFs
            .read(&q)
            .map_err(|m| match m.strip_prefix(q.as_str()) {
                Some(r) => format!("{p}{r}"),
                None => m,
            })
    }
    fn exists(&mut self, p: &str) -> bool {
        let q = self.at(p);
        StdFs.exists(&q)
    }
    fn realpath(&mut self, p: &str) -> Result<String, String> {
        let q = self.at(p);
        StdFs
            .realpath(&q)
            .map_err(|m| match m.strip_prefix(q.as_str()) {
                Some(r) => format!("{p}{r}"),
                None => m,
            })
    }
}

/// `files` を型検査し、その結果を Diktor の `--type-check` と同じ形式の出力と終了コードにして返す。
fn run(fs: &mut dyn SourceFs, files: Vec<String>, no_prelude: bool) -> (String, u8) {
    run_nest(fs, files, no_prelude, keleut_front::DEFAULT_MAX_NEST)
}

/// [`run`] と同じだが、構文解析の上限 `max_nest` を指定する。
fn run_nest(
    fs: &mut dyn SourceFs,
    files: Vec<String>,
    no_prelude: bool,
    max_nest: usize,
) -> (String, u8) {
    let opts = CheckOptions {
        no_prelude,
        prelude: None,
        files,
        import_path: Vec::new(),
        max_nest,
    };
    match check_files(&opts, fs) {
        Ok(out) => {
            let mut s = String::new();
            for l in &out.lines {
                s.push_str(&render_line(l));
                s.push('\n');
            }
            let code = match &out.error {
                Some(e) => {
                    s.push_str(&e.render());
                    s.push('\n');
                    e.exit
                }
                None => 0,
            };
            (s, code)
        }
        Err(Stop::Lex(m) | Stop::Syntax(m)) => (format!("{m}\n"), 2),
        Err(Stop::Input(m)) => (format!("diktor: ファイルを開けません: {m}\n"), 64),
        Err(e) => (format!("{e:?}\n"), 3),
    }
}

/// (ファイル名, ソース)の並びをメモリ上のファイルとして型検査し、[`run`] と同じ形式の出力と終了コードを返す。
fn check(files: &[(&str, &str)], no_prelude: bool) -> (String, u8) {
    let files: Vec<(String, String)> = files
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let limits = check_limits(keleut_front::DEFAULT_MAX_NEST, None).unwrap();
    let max_nest = limits.max_nest;
    on_check_stack(limits, move || {
        let map: HashMap<String, Vec<u8>> = files
            .iter()
            .map(|(n, s)| (n.clone(), s.as_bytes().to_vec()))
            .collect();
        let mut fs = MemFs(map);
        // 最初のファイルだけをコマンド行のファイルとして渡す。
        // 残りのファイルは import 先として読まれる。
        run_nest(&mut fs, vec![files[0].0.clone()], no_prelude, max_nest)
    })
    .unwrap()
}

#[test]
fn 基本の型と別名() {
    let src = "type MyInt = Int32\ntype Point = {x: Float64, y: Float64}\ntype Pair = (Int32, String)\nlet n: MyInt = 42\nlet d = 1 + 2\nlet f = 1.5\nlet s = \"a\" + \"b\"\nlet big = 1_000_000i64\nlet point(x: Float64, y: Float64): Point = {x = x, y = y}\nlet dist2(p: Point): Float64 = p.x * p.x + p.y * p.y\nlet pair: Pair = (1, \"one\")\nlet first = pair._0\nlet second = pair._1\n";
    let (out, code) = check(&[("basics.kel", src)], true);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "n : Int32\nd : Int32\nf : Float64\ns : String\nbig : Int64\npoint : (Float64, Float64) => {x: Float64, y: Float64}\ndist2 : ({x: Float64, y: Float64}) => Float64\npair : (Int32, String)\nfirst : Int32\nsecond : String\n"
    );
}

#[test]
fn 行多相と型変数の名前() {
    let src = "let getx = fn(r) => r.x + 1\nlet fst2[A, R](t: {_item: A extends R}): A = t._0\nlet swap[A, B](p: (A, B)): (B, A) = (p._1, p._0)\nlet update = fn(p) => {p with x = 1.5}\nlet fma[A: Add + Mul](x: A, y: A, z: A): A = x * y + z\nlet weak = (fn(x) => x)(fn(y) => y)\n";
    let (out, code) = check(&[("rows.kel", src)], true);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "getx : ({x: Int32 extends R1}) => Int32\nfst2 : ({_item: A extends R1}) => A\nswap : ((A, B)) => (B, A)\nupdate : ({x: A extends R1}) => {x: Float64 extends R1}\nfma : [A: Add + Mul] (A, A, A) => A\nweak : (_A) => _A\n"
    );
}

#[test]
fn 型変数の表示名は宣言された名前を避ける() {
    // newtype、型エイリアス、エフェクト、型クラスの名前と、module の中の型の名前の成分を避ける。
    // 飛ばした候補の番号は使わず、宣言が後ろにあっても避ける。
    // 型を宣言しない module の名前(G)は避けない。弱い変数は、下線を除いた部分で避ける。
    let src = "let before(x) = x\nnewtype A = MkA(Int32)\nnewtype B = MkB(Int32)\nnewtype A1 = MkA1(Int32)\nnewtype F[X] = MkF(X)\neffect R1 = { tick: () => {} }\ntype class C[T] { val c: (T) => T }\nmodule M { pub newtype D = MkD(Int32)\n let id(x) = x }\nmodule G { pub let v: Int32 = 1 }\nlet six(a, b, c, d, e, f) = (a, b, c, d, e, f)\nlet g[K[_], X](x: K[X]): K[X] = x\nlet ap(f) = f()\nlet getx(r) = r.x + 1\nlet k[T: C](x: T, y: A): T = x\nlet weak = (fn(x) => x)(fn(y) => y)\n";
    expect(
        src,
        "before : (E) => E\nM.id : (E) => E\nG.v : Int32\nsix : (E, B1, C1, D1, E1, A2) => (E, B1, C1, D1, E1, A2)\ng : (G[E]) => G[E]\nap : (() => E @ R2) => E @ R2\ngetx : ({x: Int32 extends R2}) => Int32\nk : [E: C] (E, A) => E\nweak : (_E) => _E\n",
        0,
    );
    // import される側のファイルが宣言する名前は、import していなくても、pub でなくても避ける。
    let lib = "pub let x: Int32 = 1\nnewtype A = MkA(Int32)\nmodule B { pub type C = Int32 }\n";
    let (out, code) = check(
        &[
            (
                "m.kel",
                "from \"./lib\" import { x }\nlet id(v) = v\nlet bad: Int32 = fn(v) => v\n",
            ),
            ("lib.kel", lib),
        ],
        true,
    );
    assert_eq!(
        (out.as_str(), code),
        (
            "id : (D) => D\n! m.kel:3:5: 型エラー: 注釈された型を満たしません(型が一致しません: Int32 と (_D) => _D)\n",
            1
        )
    );
    // import される側のファイルの診断も、import する側のファイルが宣言する名前を避ける。
    let (out, code) = check(
        &[
            (
                "m.kel",
                "from \"./lib\" import { x }\nnewtype A = MkA(Int32)\nlet id(v) = v\n",
            ),
            (
                "lib.kel",
                "pub let x: Int32 = 1\nlet bad: Int32 = fn(v) => v\n",
            ),
        ],
        true,
    );
    assert_eq!(
        (out.as_str(), code),
        (
            "! lib.kel:2:5: 型エラー: 注釈された型を満たしません(型が一致しません: Int32 と (_B) => _B)\n",
            1
        )
    );
}

#[test]
fn 型エラーは位置と文面を出して_1_で終わる() {
    let (out, code) = check(
        &[("ml1b.kel", "let bad = fn(f) => {a = f(1), b = f(true)}\n")],
        true,
    );
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "! ml1b.kel:1:37: 型エラー: Boolean は Integral のインスタンスではありません\n"
    );
    let (out, code) = check(
        &[("ml5b.kel", "let ok = 1\nlet bad[A](x: A): A = x + 1\n")],
        true,
    );
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "ok : Int32\n! ml5b.kel:2:23: 型エラー: 型パラメータ ς1 は Add のインスタンスではありません。[A: Add] のように制約を書いてください\n"
    );
}

#[test]
fn プレリュードの型と網羅性の警告() {
    let src = "let xs = Cons(1, Nil)\nlet h(o: Option[Int32]): Int32 = o match { case Some(x) => x }\necholn(show(xs))\n";
    let (out, code) = check(&[("p.kel", src)], false);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "xs : List[Int32]\nh : (Option[Int32]) => Int32\n⚠ match が非網羅的です。たとえば None が漏れています\n_ : {}\n"
    );
}

#[test]
fn 開いた行の反例はレコードの記法で示す() {
    // 閉じた行(closed、unit)と、_item 以外のラベルが混じる開いた行(mixed)は、タプルの記法の規則が変わらない。
    // later の行は検査の後で閉じるが、反例は検査の時点の型で示す。
    let src = concat!(
        "let one[R](r: {_item: Boolean extends R}): Int32 = r match { case {_item = true} => 1 }\n",
        "let none[R](r: {extends R}): Int32 = r match { }\n",
        "let any[R](r: {_item: Boolean extends R}): Int32 = r match { }\n",
        "let elem[R](p: ({_item: Boolean extends R}, Boolean)): Int32 = p match { case ({_item = true}, true) => 1 case (_, false) => 2 }\n",
        "let pay[R: RecordRow](p: (#A({extends R}) | #B, Boolean)): Int32 = p match { case (#A({}), true) => 1 case (#B, _) => 2 }\n",
        "let later(x) = { let n = x match { case {_item = true} => 1 }; let (a,) = x; n }\n",
        "let closed(r: (Boolean,)): Int32 = r match { case (true,) => 1 }\n",
        "let unit(r: {}, b: Boolean): Int32 = (r, b) match { case (_, true) => 1 }\n",
        "let mixed[R](r: {_item: Boolean, y: Boolean extends R}): Int32 = r match { case {_item = true} => 1 }\n",
    );
    let out = concat!(
        "one : ({_item: Boolean extends R1}) => Int32\n",
        "⚠ match が非網羅的です。たとえば {_item = false} が漏れています\n",
        "none : ({extends R1}) => Int32\n",
        "⚠ match が非網羅的です。たとえば {} が漏れています\n",
        "any : ({_item: Boolean extends R1}) => Int32\n",
        "⚠ match が非網羅的です。たとえば {_item = _} が漏れています\n",
        "elem : (({_item: Boolean extends R1}, Boolean)) => Int32\n",
        "⚠ match が非網羅的です。たとえば ({_item = false}, true) が漏れています\n",
        "pay : ((#A({extends R1}) | #B, Boolean)) => Int32\n",
        "⚠ match が非網羅的です。たとえば (#A({}), false) が漏れています\n",
        "later : ((Boolean,)) => Int32\n",
        "⚠ match が非網羅的です。たとえば {_item = false} が漏れています\n",
        "closed : ((Boolean,)) => Int32\n",
        "⚠ match が非網羅的です。たとえば (false,) が漏れています\n",
        "unit : ({}, Boolean) => Int32\n",
        "⚠ match が非網羅的です。たとえば ((), false) が漏れています\n",
        "mixed : ({_item: Boolean, y: Boolean extends R1}) => Int32\n",
        "⚠ match が非網羅的です。たとえば {_item = false, y = true} が漏れています\n",
    );
    expect(src, out, 0);
}

#[test]
fn 名前で書けないコンストラクタは反例に示さない() {
    // module の非公開の型は、module の外と、ほかの module の中の match で _ と示す。
    let src = concat!(
        "module Meter {\n",
        "  newtype Rep = Zero | One\n",
        "  pub type T = Rep\n",
        "  pub let zero: T = Zero\n",
        "  pub let inside(p: (T, Boolean)): Int32 @ {} = p match { case (_, true) => 1 }\n",
        "}\n",
        "module Other {\n",
        "  pub let o(p: (Meter.T, Boolean)): Int32 @ {} = p match { case (_, true) => 1 }\n",
        "}\n",
        "let f(x: Meter.T): Int32 = x match { }\n",
        "let g(p: (Option[Meter.T], Boolean)): Int32 = p match { case (None, _) => 1 case (_, true) => 2 }\n",
    );
    let out = concat!(
        "Meter.zero : Meter.Rep\n",
        "Meter.inside : ((Meter.Rep, Boolean)) => Int32 @ {}\n",
        "⚠ match が非網羅的です。たとえば (Zero, false) が漏れています\n",
        "Other.o : ((Meter.Rep, Boolean)) => Int32 @ {}\n",
        "⚠ match が非網羅的です。たとえば (_, false) が漏れています\n",
        "f : (Meter.Rep) => Int32\n",
        "⚠ match が非網羅的です。たとえば _ が漏れています\n",
        "g : ((Option[Meter.Rep], Boolean)) => Int32\n",
        "⚠ match が非網羅的です。たとえば (Some(_), false) が漏れています\n",
    );
    assert_eq!(check(&[("p.kel", src)], false), (out.to_string(), 0));
    // import していない型のコンストラクタは、同じ綴りのコンストラクタを自分で宣言していても示さない。
    let lib = concat!(
        "newtype Rep = Zero | One\n",
        "pub type T = Rep\n",
        "pub let zero: T = Zero\n",
        "pub newtype PRep = PZero | POne\n",
        "pub let pzero: PRep = PZero\n",
        "pub let inlib(p: (T, Boolean)): Int32 @ {} = p match { case (_, true) => 1 }\n",
    );
    let m = concat!(
        "from \"./lib\" import { T, zero, pzero }\n",
        "newtype Mine = PZero | Zero\n",
        "let g(p: (T, Boolean)): Int32 = p match { case (_, true) => 1 }\n",
        "let h = (pzero, true) match { case (_, true) => 1 }\n",
        "let k(p: (Mine, Boolean)): Int32 = p match { case (_, true) => 1 }\n",
    );
    let out = concat!(
        "⚠ lib.kel: match が非網羅的です。たとえば (Zero, false) が漏れています\n",
        "g : ((Rep, Boolean)) => Int32\n",
        "⚠ match が非網羅的です。たとえば (_, false) が漏れています\n",
        "h : Int32\n",
        "⚠ match が非網羅的です。たとえば (_, false) が漏れています\n",
        "k : ((Mine, Boolean)) => Int32\n",
        "⚠ match が非網羅的です。たとえば (PZero, false) が漏れています\n",
    );
    assert_eq!(
        check(&[("m.kel", m), ("lib.kel", lib)], true),
        (out.to_string(), 0)
    );
    // 型を import すれば、コンストラクタを示す。
    let m = concat!(
        "from \"./lib\" import { PRep, pzero }\n",
        "let h = (pzero, true) match { case (_, true) => 1 }\n",
    );
    let out = concat!(
        "⚠ lib.kel: match が非網羅的です。たとえば (Zero, false) が漏れています\n",
        "h : Int32\n",
        "⚠ match が非網羅的です。たとえば (PZero, false) が漏れています\n",
    );
    assert_eq!(
        check(&[("m3.kel", m), ("lib.kel", lib)], true),
        (out.to_string(), 0)
    );
}

#[test]
fn 型パラメータへの適用からカインドは循環しない() {
    // カインド変数は基底のカインドにしか決まらないので、自分自身への適用を書いても、カインドは循環しない。
    // カインドは書いた形から作る有限の形にしかならないので、カインドの照合の再帰は、書いた形の深さで止まる。
    // [_] を書いた型パラメータを自分自身に適用した形は、型引数のカインドの不一致になる。
    let src = "newtype Callback[E: EffectRow] = Callback(() => {} @ E)\nnewtype N2[X[_]] = MkN2(Callback[X[X]])\n";
    let (out, code) = check(&[("k.kel", src)], true);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "! k.kel:2:34: 型エラー: 型引数のカインドが一致しません: Type を期待しましたが F は [_] Type です\n"
    );
    // [_] を書かない型パラメータへの適用は、型引数を読む前に型エラーになる。
    let src = "newtype Q[F, G] = MkQ(Q[F[G], G])\n";
    let (out, code) = check(&[("q.kel", src)], true);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "! q.kel:1:25: 型エラー: 型パラメータ F に型引数は付けられません(型構成子のパラメータは、束縛子に F[_] と書いてください)\n"
    );
}

/// プレリュードなしで `src` を型検査し、出力と終了コードが `out` と `code` であることを確かめる。
fn expect(src: &str, out: &str, code: u8) {
    assert_eq!(check(&[("p.kel", src)], true), (out.to_string(), code));
}

#[test]
fn 型宣言のカインドは書いた形で決まる() {
    // newtype と型エイリアスの型パラメータのカインドは、パラメータに書いた形だけで決まる。本体での使い方は、カインドを決めない。
    // 何も書かないパラメータは Type である。
    expect(
        "newtype Cb[E] = MkCb(() => {} @ E)\n",
        "! p.kel:1:33: 型エラー: 型パラメータ E のカインドは Type なので、エフェクト行の位置には書けません(エフェクト行のパラメータは、束縛子に E: EffectRow と書いてください)\n",
        1,
    );
    // 注釈があれば、後ろで宣言される型の行のパラメータにも、宣言の順によらず行を渡せる。
    expect(
        "newtype A[X: EffectRow] = MkA(Cb[{extends X}])\nnewtype Cb[E: EffectRow] = MkCb(() => {} @ E)\nlet f(c: Cb[{}], a: A[{}]): Int32 = 0\n",
        "f : (Cb[{}], A[{}]) => Int32\n",
        0,
    );
    // [_] と注釈の両方は書けない。
    expect(
        "newtype N[F[_]: EffectRow] = MkN(Int32)\n",
        "! p.kel:1:1: 型エラー: 型パラメータ F に、[_] とカインドの注釈の両方は書けません\n",
        1,
    );
    // 型構成子に名前を付ける型エイリアスは書けない。
    expect(
        "type Q[H[_]] = H\n",
        "! p.kel:1:16: 型エラー: Type エイリアス Q の本体のカインドが Type ではありません: ς1 :: [_] Type(型構成子に名前を付ける型エイリアスは書けません)\n",
        1,
    );
    // 結果の注釈に書けるのは Type と EffectRow である。
    expect(
        "type X: Region = Int32\n",
        "! p.kel:1:1: 型エラー: 型エイリアス X の結果のカインドの注釈に Region は書けません(書けるのは Type、EffectRow です)\n",
        1,
    );
    // データの行のエイリアスは書けない。
    for w in ["RecordRow", "VariantRow", "Row"] {
        expect(
            &format!("type E: {w} = {{}}\n"),
            &format!(
                "! p.kel:1:1: 型エラー: 型エイリアス E の結果のカインドの注釈に {w} は書けません(書けるのは Type、EffectRow です)\n"
            ),
            1,
        );
    }
    expect(
        "type V[R: VariantRow] = R\n",
        "! p.kel:1:25: 型エラー: Type エイリアス V の本体のカインドが Type ではありません: ς1 :: VariantRow(ヴァリアントの行に名前を付ける型エイリアスは書けません)\n",
        1,
    );
    // 空のレコード型のエイリアスは、レコード型の extends の右に書ける。
    expect(
        "type E = {}\nlet k(x: {a: Int32 extends E}): Int32 = x.a\n",
        "k : ({a: Int32}) => Int32\n",
        0,
    );
}

#[test]
fn カインドの注釈の語は制約の位置に_1_語だけ書く() {
    // EffectRow、RecordRow、VariantRow、Region は、制約の位置に 1 語だけ書いたときにカインドの注釈として読む。
    // 4 語の名前の型クラスは宣言できない。
    for w in ["EffectRow", "RecordRow", "VariantRow", "Region"] {
        expect(
            &format!("type class {w}[A] {{ val r: (A) => Int32 }}\n"),
            &format!(
                "! p.kel:1:1: 型エラー: {w} はカインドの注釈に使う語です(EffectRow、RecordRow、VariantRow、Region という名前の型クラスは宣言できません)\n"
            ),
            1,
        );
    }
    // Row は注釈の語ではない。型クラスの名前にでき、制約の位置ではその型クラスを指す。
    expect(
        "type class Row[A] { val r: (A) => Int32 }\nlet f[A: Row](x: A): Int32 = r(x)\n",
        "f : [A: Row] (A) => Int32\n",
        0,
    );
    expect(
        "let f[R: Row](x: {a: Int32 extends R}): Int32 = x.a\n",
        "! p.kel:1:5: 型エラー: 未知のクラス: Row\n",
        1,
    );
    // 型クラスの制約と + で並べた形は、ほかの検査より先に型エラーになる。
    expect(
        "let f[E: EffectRow + Nope](x: Int32): Int32 = x\n",
        "! p.kel:1:5: 型エラー: 型パラメータ E のカインドの注釈 EffectRow は、型クラスの制約と + で並べて書けません(カインドの注釈は 1 語だけで書きます)\n",
        1,
    );
    // クラスパラメータに注釈は書けない。
    expect(
        "type class C[A: EffectRow] { val c: (A) => Int32 }\n",
        "! p.kel:1:1: 型エラー: クラスパラメータ A にカインドの注釈は書けません(クラスパラメータのカインドは、Type か、A[_] と書いた型構成子です)\n",
        1,
    );
    // Type は注釈の語ではない。
    expect(
        "let f[A: Type](x: A): Int32 = 1\n",
        "! p.kel:1:5: 型エラー: 未知のクラス: Type\n",
        1,
    );
    // [_] と注釈の両方の診断は、前の型パラメータの未知のクラスより先に出る。
    expect(
        "let g[A: Nope, F[_]: RecordRow](x: A): Int32 = 1\n",
        "! p.kel:1:5: 型エラー: 型パラメータ F に、[_] とカインドの注釈の両方は書けません\n",
        1,
    );
    // インスタンスの型パラメータの注釈の診断は、予約された述語の診断より先に出る。
    expect(
        "type instance[A: RecordRow] Integral[Option[_]] { }\n",
        "! p.kel:1:1: 型エラー: インスタンスの型パラメータ A にカインドの注釈は書けません(カインドは対象の型から決まります)\n",
        1,
    );
}

#[test]
fn 型構成子のパラメータは束縛子に書く() {
    // [_] を書かない型パラメータに型引数を付けた形は、どの宣言でも型エラーである。
    // 診断は、型引数を読む前に出る。
    expect(
        "let g[F, A](x: F[Nope]): Int32 = 1\n",
        "! p.kel:1:16: 型エラー: 型パラメータ F に型引数は付けられません(型構成子のパラメータは、束縛子に F[_] と書いてください)\n",
        1,
    );
    // 自分自身への適用も、同じ診断になる。
    expect(
        "let f[X](x: X[X]): Int32 = 1\n",
        "! p.kel:1:13: 型エラー: 型パラメータ X に型引数は付けられません(型構成子のパラメータは、束縛子に X[_] と書いてください)\n",
        1,
    );
    // カインド変数は、型構成子のカインドに決まらない。
    expect(
        "newtype Fix[F[_]] = MkFix(F[Int32])\nlet g[X](x: Fix[X]): Int32 = 1\n",
        "! p.kel:2:13: 型エラー: 型構成子 Fix の第1引数のカインドが一致しません: [_] Type を期待しましたが ς1 は型構成子になりません(束縛子に [_] を書いていない型パラメータです)\n",
        1,
    );
    // インスタンスの束縛子の形は、対象の型の引数のカインドと合わせる。
    expect(
        "type class Sz[A] { val sz: (A) => Int32 }\nnewtype H[G[_]] = MkH(G[Int32])\ntype instance[F] Sz[H[_]] { let sz(x) = 1 }\n",
        "! p.kel:3:1: 型エラー: インスタンスの型パラメータ F のカインドが対象の型 H の引数と一致しません\n",
        1,
    );
    // インスタンスの型パラメータは、本体の中でも、対象の型の引数のカインドを持つ。
    expect(
        "type class Sz[A] { val sz: (A) => Int32 }\nnewtype Box[A] = MkBox(A)\ntype instance[A] Sz[Box[_]] { let sz(x) = { let g: () => {} @ A = fn() => {}; 1 } }\n",
        "! p.kel:3:63: 型エラー: 型パラメータ A のカインドは Type なので、エフェクト行の位置には書けません(インスタンスの型パラメータのカインドは対象の型から決まります)\n",
        1,
    );
}

#[test]
fn エフェクト行とデータの行とリージョンは別のカインドである() {
    // 1 つの型パラメータを、2 つのカインドに使うことはできない。
    // データの行に決まった型パラメータは、エフェクト行の位置に書けない。
    expect(
        "newtype Rec[R: RecordRow] = MkRec({a: Int32 extends R})\nlet f[X](x: Rec[X], g: () => {} @ X): Int32 = 1\n",
        "! p.kel:2:35: 型エラー: 行の種類が合いません(エフェクト行、レコードの行、ヴァリアントの行は別のカインドです): X\n",
        1,
    );
    // エフェクトラベルを含む波括弧は、extends の右をエフェクト行として読んでから型エラーにする。
    expect(
        "effect Log = { log: (String) => {} }\nnewtype Rec[R: RecordRow] = MkRec({a: Int32 extends R})\nlet f[R](x: Rec[R], y: {Log extends R}): Int32 = 1\n",
        "! p.kel:3:37: 型エラー: 行の種類が合いません(エフェクト行、レコードの行、ヴァリアントの行は別のカインドです): R\n",
        1,
    );
    // Type エイリアスは、空の行の形に展開されても、エフェクト行の位置に書けない。
    expect(
        "type E = {}\nlet bad(x: Int32): Int32 @ E = x\n",
        "! p.kel:2:28: 型エラー: エフェクト位置に Type エイリアス E は使えません(: EffectRow を付けてください)\n",
        1,
    );
    // 適用した形も、エフェクト行にならない。
    expect(
        "type V[R: RecordRow] = {extends R}\nlet f(x: Int32): Int32 @ V[{}] = x\n",
        "! p.kel:2:26: 型エラー: エフェクト位置の型のカインドが EffectRow ではありません: {} :: Type\n",
        1,
    );
    // エフェクト名は、データの行の位置に書けない。
    expect(
        "effect Log = { log: (String) => {} }\nnewtype Rec[R: RecordRow] = MkRec({a: Int32 extends R})\nlet f(x: Rec[Log]): Int32 = 1\n",
        "! p.kel:3:14: 型エラー: レコードの行の位置に、エフェクト行は書けません\n",
        1,
    );
    // 波括弧の中のラベルは、名前を引く前に、エフェクト行を書いたものとして型エラーにする。
    expect(
        "newtype Rec[R: RecordRow] = MkRec({a: Int32 extends R})\nlet f(x: Rec[{Nope}]): Int32 = 1\n",
        "! p.kel:2:14: 型エラー: レコードの行の位置に、エフェクト行は書けません\n",
        1,
    );
    // 引数つきのラベルは、引数を読む前に型エラーにする。
    expect(
        "newtype Rec[R: RecordRow] = MkRec({a: Int32 extends R})\nlet f(x: Rec[Heap[Int32]]): Int32 = 1\n",
        "! p.kel:2:14: 型エラー: レコードの行の位置に、エフェクト行は書けません\n",
        1,
    );
    // データの行の位置に書いた型は、型構成子の適用の位置で報告する。
    expect(
        "newtype Rec[R: RecordRow] = MkRec({a: Int32 extends R})\nlet f(x: Rec[Int32]): Int32 = 1\n",
        "! p.kel:2:10: 型エラー: 型構成子 Rec の第1引数のカインドが一致しません: RecordRow を期待しましたが Int32 はレコード型ではありません\n",
        1,
    );
    // RecordRow のパラメータへの型引数には、レコード型を書ける。
    expect(
        "newtype Rec[R: RecordRow] = MkRec({a: Int32 extends R})\nlet f(x: Rec[{b: Int32}]): Int32 = 1\n",
        "f : (Rec[{b: Int32}]) => Int32\n",
        0,
    );
    // リージョンは値の型にならない。
    expect(
        "let v[h](r: Ref[h, Int32], x: h): Int32 = 1\n",
        "! p.kel:1:31: 型エラー: 型注釈のカインドが Type ではありません: ς1 :: Region\n",
        1,
    );
    // Heap の引数はリージョンである。
    expect(
        "let f(x: Int32): Int32 @ Heap[Int32] = x\n",
        "! p.kel:1:31: 型エラー: エフェクト Heap の型引数のカインドが Region ではありません: Int32 :: Type\n",
        1,
    );
    // クラスパラメータには注釈を書けないので、診断は注釈を案内しない。
    expect(
        "type class C[T] { val c: (T) => {} @ T }\n",
        "! p.kel:1:38: 型エラー: 型パラメータ T のカインドは Type なので、エフェクト行の位置には書けません(クラスパラメータのカインドは、Type か、T[_] と書いた型構成子です)\n",
        1,
    );
    // モジュールの中の Type エイリアスは、データの行の位置で、同じ名前のトップレベルの EffectRow エイリアスを隠す。
    expect(
        "type V[E: EffectRow]: EffectRow = E\nnewtype Rec[R: RecordRow] = MkRec({a: Int32 extends R})\nmodule M {\n  type V[R: RecordRow] = {extends R}\n  pub let f[R](x: Rec[V[R]]): Int32 @ {} = 1\n}\n",
        "M.f : (Rec[R1]) => Int32 @ {}\n",
        0,
    );
    // 引数に Type でないものがある型構成子は、診断にカインドを表示する。
    expect(
        "newtype Cb[E: EffectRow] = MkCb(() => {} @ E)\ntype class Fun[F[_]] { val fm[A]: (F[A]) => Int32 }\ntype instance Fun[Cb[_]] { let fm(x) = 1 }\n",
        "! p.kel:3:1: 型エラー: インスタンスの対象の型 Cb のカインドがクラス Fun のパラメータと一致しません(対象の型のカインドは [EffectRow] Type、クラス Fun のパラメータのカインドは [_] Type です)\n",
        1,
    );
}

#[test]
fn 行の型引数は型として読む() {
    // RecordRow のパラメータには、レコード型の行を渡す。タプル型と、レコード型に展開されるエイリアスも書ける。
    expect(
        "newtype N[R: RecordRow] = N({a: Int32 extends R})\ntype Point = {x: Int32}\ntype Unit = {}\nlet a(p: N[{x: Int32}]): Int32 = 1\nlet b[S](p: N[{x: Int32 extends S}]): Int32 = 1\nlet c(p: N[{extends {x: Int32}}]): Int32 = 1\nlet d(p: N[(Int32, String)]): Int32 = 1\nlet e(p: N[{y: String extends Point}]): Int32 = 1\nlet f[S](p: N[{extends S}]): Int32 = 1\nlet g(p: N[Unit]): Int32 = 1\n",
        "a : (N[{x: Int32}]) => Int32\nb : (N[{x: Int32 extends R1}]) => Int32\nc : (N[{x: Int32}]) => Int32\nd : (N[(Int32, String)]) => Int32\ne : (N[{y: String, x: Int32}]) => Int32\nf : (N[R1]) => Int32\ng : (N[{}]) => Int32\n",
        0,
    );
    // VariantRow のパラメータには、ヴァリアント型の行を渡す。空の行は {} と書く。
    expect(
        "newtype V[Q: VariantRow] = V(#Z | Q)\ntype Sh = #A | #B(Int32)\nlet a(p: V[#A | #B(Int32)]): Int32 = 1\nlet b[S](p: V[#A | S]): Int32 = 1\nlet c(p: V[#C | Sh]): Int32 = 1\nlet d[S](p: V[S]): Int32 = 1\nlet e(p: V[{}], q: V[()]): Int32 = 1\n",
        "a : (V[#A | #B(Int32)]) => Int32\nb : (V[#A | R1]) => Int32\nc : (V[#C | #A | #B(Int32)]) => Int32\nd : (V[R1]) => Int32\ne : (V[{}], V[{}]) => Int32\n",
        0,
    );
    // {extends …} はレコード型の形なので、VariantRow のパラメータには書けない。
    expect(
        "newtype V[Q: VariantRow] = V(#Z | Q)\nlet f[S](p: V[{extends S}]): Int32 = 1\n",
        "! p.kel:2:15: 型エラー: ヴァリアントの行の位置に、{extends …} の形は書けません(行の型パラメータは名前だけで、空の行は {} で書いてください)\n",
        1,
    );
    // 空のレコード型に展開される型は、空の行を表す {} とは違って、VariantRow のパラメータに書けない。
    expect(
        "newtype V[Q: VariantRow] = V(#Z | Q)\ntype Unit = {}\nlet f(p: V[Unit]): Int32 = 1\n",
        "! p.kel:3:10: 型エラー: 型構成子 V の第1引数のカインドが一致しません: VariantRow を期待しましたが {} はヴァリアント型ではありません(空の行は {} と直接書いてください)\n",
        1,
    );
    // 型エイリアスのパラメータでも、同じ文言で報告する。
    expect(
        "newtype V[Q: VariantRow] = V(#Z | Q)\ntype W[Q: VariantRow] = #Z | Q\nlet f(p: W[{x: Int32}]): Int32 = 1\n",
        "! p.kel:3:10: 型エラー: 型エイリアス W の型引数のカインドが一致しません: VariantRow を期待しましたが {x: Int32} はヴァリアント型ではありません\n",
        1,
    );
    // {extends X} の X は、レコード型の extends の右と同じ規則で読む。
    expect(
        "effect Log = { log: (String) => {} }\nmodule M {\n  pub type W: EffectRow = {}\n}\nnewtype N[R: RecordRow] = N({a: Int32 extends R})\ntype W: EffectRow = {}\nlet f(x: N[{extends W}]): Int32 = 1\n",
        "! p.kel:7:12: 型エラー: extends の右に EffectRow の型エイリアスは書けません\n",
        1,
    );
    expect(
        "effect Log = { log: (String) => {} }\nmodule M {\n  pub type W: EffectRow = {}\n}\nnewtype N[R: RecordRow] = N({a: Int32 extends R})\ntype W: EffectRow = {}\nlet f(x: N[{extends M.W}]): Int32 = 1\n",
        "! p.kel:7:12: 型エラー: extends の右に EffectRow の型エイリアスは書けません\n",
        1,
    );
    expect(
        "effect Log = { log: (String) => {} }\nmodule M {\n  pub type W: EffectRow = {}\n}\nnewtype N[R: RecordRow] = N({a: Int32 extends R})\ntype W: EffectRow = {}\nlet f(x: N[{extends Log}]): Int32 = 1\n",
        "! p.kel:7:21: 型エラー: 未知の型: Log\n",
        1,
    );
    // module で修飾した EffectRow エイリアスを直接書いた形は、エフェクト行を書いたものとして報告する。
    expect(
        "effect Log = { log: (String) => {} }\nmodule M {\n  pub type W: EffectRow = {}\n}\nnewtype N[R: RecordRow] = N({a: Int32 extends R})\ntype W: EffectRow = {}\nlet f(x: N[M.W]): Int32 = 1\n",
        "! p.kel:7:12: 型エラー: レコードの行の位置に、エフェクト行は書けません\n",
        1,
    );
    // エイリアスの本体のパラメータは、渡した行が閉じていても、宣言したカインドを持つ。
    expect(
        "newtype N[R: RecordRow] = N({a: Int32 extends R})\nnewtype V[Q: VariantRow] = V(#Z | Q)\ntype T1[R: RecordRow] = N[R]\ntype T2[R: RecordRow] = T1[R]\ntype W[Q: VariantRow] = V[#C | Q]\nlet a(p: T2[{x: Int32}]): N[{x: Int32}] = p\nlet b(p: T2[{}]): N[{}] = p\nlet c(p: W[#A]): V[#A | #C] = p\n",
        "a : (N[{x: Int32}]) => N[{x: Int32}]\nb : (N[{}]) => N[{}]\nc : (V[#C | #A]) => V[#A | #C]\n",
        0,
    );
}

#[test]
fn 行の型引数はパラメータのカインドの書式で表示する() {
    // 行変数だけの行は変数名、空の行は {} と表示する。EffectRow のパラメータは、エフェクト行の書式のままである。
    expect(
        "effect Log = { log: (String) => {} }\nnewtype N[R: RecordRow] = N({a: Int32 extends R})\nnewtype V[Q: VariantRow] = V(#Z | Q)\nnewtype C[E: EffectRow] = C(() => Int32 @ E)\nlet a = N({a = 1, x = 2, y = \"s\"})\nlet b = N({a = 1})\nlet c = fn(x) => V(#B(x))\nlet d = fn(p) => p match { case N(r) => r.x + 1 }\nlet e[E](p: N[(Int32, String)], c: C[{Log extends E}], d: C[E]): Int32 = 1\n",
        "a : N[{x: Int32, y: String}]\nb : N[{}]\nc : (A) => V[#B(A) | R1]\nd : (N[{x: Int32 extends R1}]) => Int32\ne : (N[(Int32, String)], C[{Log extends R1}], C[R1]) => Int32\n",
        0,
    );
    // ケース #Heap のラベルは、エフェクト Heap と同じ綴りだが、行の型引数でもヴァリアント型のケースとして扱う。
    expect(
        "newtype V[Q: VariantRow] = V(#Z | Q)\nlet a = fn(x) => V(#Heap(x))\nlet f(v: V[#Heap(Int32)]): V[#Heap(String)] = v\n",
        "a : (A) => V[#Heap(A) | R1]\n! p.kel:3:5: 型エラー: 注釈された返り値型を満たしません(型が一致しません: String と Int32)\n",
        1,
    );
}

#[test]
fn import_した名前を型検査する() {
    let lib = "pub let x: Int32 = 1\nlet hidden: Int32 = 2\npub let f(o: Option[Int32]): Int32 @ {} = o match { case Some(n) => n }\n";
    let (out, code) = check(
        &[
            ("m.kel", "from \"./lib\" import { x }\nlet y = x\n"),
            ("lib.kel", lib),
        ],
        false,
    );
    assert_eq!(
        (out.as_str(), code),
        (
            "⚠ lib.kel: match が非網羅的です。たとえば None が漏れています\ny : Int32\n",
            0
        )
    );
    let (out, code) = check(
        &[
            ("m.kel", "from \"./lib\" import hidden\n"),
            ("lib.kel", lib),
        ],
        false,
    );
    assert_eq!(
        (out.as_str(), code),
        (
            "⚠ lib.kel: match が非網羅的です。たとえば None が漏れています\n! m.kel:1:21: import エラー: ./lib の hidden は公開されていません\n",
            1
        )
    );
    let (out, code) = check(&[("m.kel", "from \"./nothere\" import x\n")], true);
    assert_eq!(
        (out.as_str(), code),
        (
            "! m.kel:1:1: import エラー: import 先が見つかりません: ./nothere(nothere.kel)\n",
            1
        )
    );
}

#[test]
fn 深い式も型検査する() {
    let mut s = "1".to_string();
    for _ in 0..20000 {
        s = format!("1 + ({s})");
    }
    let src = format!("let x = {s}\n");
    let (out, code) = check(&[("deep.kel", &src)], true);
    assert_eq!((out.as_str(), code), ("x : Int32\n", 0));
}

#[test]
fn プレリュードは下げた限度の下限で構文解析できる() {
    use keleut_front::types::check::{MIN_CHECK_NEST, PRELUDE};
    let mut files = keleut_front::Files::new();
    let id = files.add("<prelude>");
    assert!(keleut_front::parse(PRELUDE.as_bytes(), id, &files, MIN_CHECK_NEST).is_ok());
}

#[test]
fn 長い_import_の鎖の単位の鍵を小さいスタックで決める() {
    // f0 が f1 を、f1 が f2 を、というように検索パスで import する、3,000 段の連鎖を作る。
    let n = 3000;
    let mut map: HashMap<String, Vec<u8>> = HashMap::new();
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
        map.insert(format!("f{i}.kel"), src.into_bytes());
    }
    map.insert(
        "m.kel".to_string(),
        b"from \"f0\" import v0\nlet r = v0\n".to_vec(),
    );
    let opts = CheckOptions {
        no_prelude: true,
        prelude: None,
        files: vec!["m.kel".to_string()],
        import_path: vec![".".to_string()],
        max_nest: keleut_front::DEFAULT_MAX_NEST,
    };
    let limits = check_limits(keleut_front::DEFAULT_MAX_NEST, Some(4 << 20)).unwrap();
    let keys = on_check_stack(limits, move || {
        let mut fs = MemFs(map);
        let c = check_program(&opts, &mut fs).unwrap();
        assert_eq!(c.output.error, None);
        c.unit_keys(&mut fs, &opts).unwrap()
    })
    .unwrap();
    // キーは、依存される側の単位が先になる順に並ぶ。
    let want: Vec<(String, String)> = (0..n)
        .rev()
        .map(|i| (format!("@1/f{i}.kel"), format!("f{i}.kel")))
        .collect();
    assert_eq!(keys, want);
}

/// `KELEUT_FRONT_DIKTOR` が設定されていれば、コーパスのすべてのファイルで、`--type-check` の出力と終了コードを Diktor と比較する。
#[test]
fn コーパスで_diktor_と同じ() {
    let Some(diktor) = std::env::var_os("KELEUT_FRONT_DIKTOR") else {
        return;
    };
    let corpus = std::env::var_os("KELEUT_FRONT_CORPUS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/corpus")
        });
    let mut files = Vec::new();
    let mut stack = vec![corpus];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "kel") {
                files.push(p);
            }
        }
    }
    files.sort();
    let mut diffs = Vec::new();
    for p in &files {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let o = std::process::Command::new(&diktor)
            .arg("--type-check")
            .arg(&name)
            .current_dir(p.parent().unwrap())
            .output()
            .unwrap();
        let mut want = String::from_utf8_lossy(&o.stdout).to_string();
        want.push_str(&String::from_utf8_lossy(&o.stderr));
        let dir = p.parent().unwrap().to_path_buf();
        let limits = check_limits(keleut_front::DEFAULT_MAX_NEST, None).unwrap();
        let n2 = name.clone();
        let (got, code) =
            on_check_stack(limits, move || run(&mut DirFs(dir), vec![n2], false)).unwrap();
        if (want.as_str(), o.status.code()) != (got.as_str(), Some(code as i32)) {
            diffs.push(p.display().to_string());
        }
    }
    assert!(diffs.is_empty(), "Diktor と違う: {diffs:?}");
}

/// `KELEUT_FRONT_DIKTOR` が設定されていれば、KIR の単位のキーを、`diktor --emit-ir-text` が出力する単位の行(`(unit ...)`)と比較する。
#[test]
fn 単位の鍵が_diktor_と同じ() {
    let Some(diktor) = std::env::var_os("KELEUT_FRONT_DIKTOR") else {
        return;
    };
    let d = std::env::temp_dir().join(format!("keleut-front-keys-{}", std::process::id()));
    let files: &[(&str, &str)] = &[
        ("p/lib/leaf.kel", "pub let base: Int32 = 10\n"),
        (
            "p/lib/left.kel",
            "from \"./leaf\" import base\npub let l: Int32 = base + 1\n",
        ),
        (
            "p/lib/right.kel",
            "from \"../lib/leaf\" import base\nfrom \"std/s\" import s\npub let r: Int32 = base + s\n",
        ),
        (
            "p/sp/std/s.kel",
            "from \"../t\" import t\npub let s: Int32 = t\n",
        ),
        ("p/sp/t.kel", "pub let t: Int32 = 2\n"),
        (
            "p/main.kel",
            "from \"./lib/left\" import l\nfrom \"./lib/right\" import r\nlet x = l + r\n",
        ),
        (
            "p/q/other.kel",
            "from \"../lib/leaf\" import base\nlet z = base\n",
        ),
    ];
    for (n, s) in files {
        let p = d.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
    }
    let cases: &[(&str, &[&str], &[&str])] = &[
        ("p", &["sp"], &["main.kel"]),
        ("", &["p/sp"], &["p/main.kel"]),
        ("p", &["./sp", "sp"], &["main.kel", "q/other.kel"]),
        ("p/q", &["../sp"], &["other.kel", "../main.kel"]),
    ];
    for (cwd, ipath, roots) in cases {
        let dir = d.join(cwd);
        let mut cmd = std::process::Command::new(&diktor);
        cmd.current_dir(&dir)
            .arg("--emit-ir-text")
            .arg("/dev/stdout");
        for i in *ipath {
            cmd.arg("--import-path").arg(i);
        }
        let o = cmd.args(*roots).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout);
        let want: Vec<String> = text
            .lines()
            .filter(|l| l.starts_with("(unit \""))
            .map(|l| l.to_string())
            .collect();
        assert!(want.len() > 3, "{cwd} {roots:?}: {text}");
        let opts = CheckOptions {
            no_prelude: false,
            prelude: None,
            files: roots.iter().map(|s| s.to_string()).collect(),
            import_path: ipath.iter().map(|s| s.to_string()).collect(),
            max_nest: keleut_front::DEFAULT_MAX_NEST,
        };
        let limits = check_limits(keleut_front::DEFAULT_MAX_NEST, None).unwrap();
        let got = on_check_stack(limits, move || {
            let mut fs = DirFs(dir);
            let c = check_program(&opts, &mut fs).unwrap();
            assert!(c.output.error.is_none());
            c.unit_keys(&mut fs, &opts).unwrap()
        })
        .unwrap();
        // Diktor の単位の行は、builtin、prelude、依存する単位、main の順に並ぶ。
        // 先頭の 2 行と最後の 1 行を除いた部分が、`unit_keys` の返すキーに対応する。
        let got: Vec<String> = got
            .iter()
            .map(|(k, p)| format!("(unit \"{k}\" (paths \"{p}\"))"))
            .collect();
        assert_eq!(&want[2..want.len() - 1], &got[..], "{cwd} {roots:?}");
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn レコードの行とヴァリアントの行は別のカインドである() {
    const CLASH: &str =
        "行の種類が合いません(エフェクト行、レコードの行、ヴァリアントの行は別のカインドです): R";
    // 1 個の型パラメータは、レコード型の行とヴァリアント型の行の両方には使えない。
    // 位置は、後に読んだほうの行である。
    for (src, pos) in [
        // 関数、レコードの行をヴァリアントの行へ移す関数、クラスのメソッド、extern。
        (
            "let h[R](x: {a: Int32 extends R}, y: #A | R): Int32 = x.a\n",
            "1:38",
        ),
        ("let trans[R](r: {extends R}): #OK | R = #OK\n", "1:31"),
        (
            "type class C[A] { val m[R]: (A, {extends R}) => #K | R }\n",
            "1:49",
        ),
        (
            "extern \"prim\" let foo[R](x: {extends R}, y: #A | R): Int32\n",
            "1:45",
        ),
        // 注釈のある newtype と型エイリアス。
        (
            "newtype Both[R: RecordRow] = Both(#A | R, {a: Int32 extends R})\n",
            "1:35",
        ),
        (
            "type B[R: VariantRow] = ({a: Int32 extends R}, #A | R)\n",
            "1:26",
        ),
        // 本体の内側の注釈。
        (
            "let f[R](r: Int32) = {\n  let g(x: #A | R): Int32 = 1\n  let h(x: {extends R}): Int32 = 1\n  2\n}\n",
            "3:12",
        ),
        // 型引数だけを通した使用。
        (
            "newtype Ph[R: RecordRow] = MkPh\nnewtype Pv[R: VariantRow] = MkPv\nlet conv[R](p: Ph[R]): Pv[R] = MkPv\n",
            "3:27",
        ),
    ] {
        expect(src, &format!("! p.kel:{pos}: 型エラー: {CLASH}\n"), 1);
    }
    // 分ければ書ける。
    expect(
        "let h[O, Q](x: {a: Int32 extends O}, y: #A | Q): Int32 = x.a\n",
        "h : ({a: Int32 extends R1}, #A | R2) => Int32\n",
        0,
    );
    // 行でない型パラメータの診断は、位置に合う注釈の語を案内する。
    expect(
        "newtype N[R] = N({a: Int32 extends R})\n",
        "! p.kel:1:18: 型エラー: 型パラメータ R のカインドは Type なので、レコードの行の位置には書けません(レコードの行のパラメータは、束縛子に R: RecordRow と書いてください)\n",
        1,
    );
    expect(
        "newtype N[R] = N(#A | R)\n",
        "! p.kel:1:18: 型エラー: 型パラメータ R のカインドは Type なので、ヴァリアントの行の位置には書けません(ヴァリアントの行のパラメータは、束縛子に R: VariantRow と書いてください)\n",
        1,
    );
    // ヴァリアントの行の位置に書いた、エフェクト名と、レコード型。
    expect(
        "effect Log = { log: (String) => {} }\nnewtype V[R: VariantRow] = V(#Z | R)\nlet f(x: V[Log]): Int32 = 1\n",
        "! p.kel:3:12: 型エラー: ヴァリアントの行の位置に、エフェクト行は書けません\n",
        1,
    );
    expect(
        "newtype V[R: VariantRow] = V(#Z | R)\nlet f(x: V[{a: Int32}]): Int32 = 1\n",
        "! p.kel:2:10: 型エラー: 型構成子 V の第1引数のカインドが一致しません: VariantRow を期待しましたが {a: Int32} はヴァリアント型ではありません\n",
        1,
    );
    // 空の行は、どの種類の行のパラメータにも渡せる。
    expect(
        "newtype N[R: RecordRow] = N({a: Int32 extends R})\nnewtype V[R: VariantRow] = V(#Z | R)\nlet f(x: N[{}], y: V[{}]): Int32 = 1\n",
        "f : (N[{}], V[{}]) => Int32\n",
        0,
    );
}

/// [`MemFs`] に、ファイルへのシンボリックリンクを足した `SourceFs` の実装である。
/// `links` は、リンクのパスから、リンクの指す先のファイルのパスを引く表である。
struct LinkFs {
    files: MemFs,
    links: HashMap<String, String>,
}

impl LinkFs {
    /// パスがリンクなら、リンクの指す先のパスを返す。
    fn target(&self, p: &str) -> String {
        let k = normalize_display(p);
        self.links.get(&k).cloned().unwrap_or(k)
    }
}

impl SourceFs for LinkFs {
    fn read(&mut self, p: &str) -> Result<Vec<u8>, String> {
        let t = self.target(p);
        self.files.read(&t)
    }
    fn exists(&mut self, p: &str) -> bool {
        let t = self.target(p);
        self.files.exists(&t)
    }
    fn realpath(&mut self, p: &str) -> Result<String, String> {
        let t = self.target(p);
        self.files.realpath(&t)
    }
}

#[test]
fn ファイルへのリンクと到達のディレクトリ() {
    // B/impl.kel は A/impl.kel へのリンクで、A と B のそれぞれに dep.kel がある。
    let run = |main: &str, ipath: &[&str]| -> (String, u8) {
        let mut map: HashMap<String, Vec<u8>> = HashMap::new();
        for (n, s) in [
            (
                "A/impl.kel",
                "from \"./dep\" import name\npub let result: String = name\n",
            ),
            ("A/dep.kel", "pub let name: String = \"A\"\n"),
            ("B/dep.kel", "pub let name: String = \"B\"\n"),
            ("m.kel", main),
        ] {
            map.insert(n.to_string(), s.as_bytes().to_vec());
        }
        let mut fs = LinkFs {
            files: MemFs(map),
            links: HashMap::from([("B/impl.kel".to_string(), "A/impl.kel".to_string())]),
        };
        let opts = CheckOptions {
            no_prelude: true,
            prelude: None,
            files: vec!["m.kel".to_string()],
            import_path: ipath.iter().map(|s| s.to_string()).collect(),
            max_nest: keleut_front::DEFAULT_MAX_NEST,
        };
        let limits = check_limits(keleut_front::DEFAULT_MAX_NEST, None).unwrap();
        on_check_stack(limits, move || match check_files(&opts, &mut fs) {
            Ok(out) => match &out.error {
                Some(e) => (e.render(), e.exit),
                None => (String::new(), 0),
            },
            Err(e) => (format!("{e:?}"), 3),
        })
        .unwrap()
    };
    // リンクと、その指す先の両方を import すると、順序によらずエラーになる。
    assert_eq!(
        run(
            "from \"./A/impl\" import result\nfrom \"./B/impl\" import result\n",
            &[]
        ),
        (
            "! m.kel:2:1: import エラー: ./B/impl は、別のディレクトリのパスで読み込み済みのファイルです(A/impl.kel と B/impl.kel。相対パスの import の起点が 1 つに決まりません。LangSpec §15.4)".to_string(),
            1
        )
    );
    assert_eq!(
        run(
            "from \"./B/impl\" import result\nfrom \"./A/impl\" import result\n",
            &[]
        ),
        (
            "! m.kel:2:1: import エラー: ./A/impl は、別のディレクトリのパスで読み込み済みのファイルです(B/impl.kel と A/impl.kel。相対パスの import の起点が 1 つに決まりません。LangSpec §15.4)".to_string(),
            1
        )
    );
    // 検索パスでは、到達のディレクトリが違う候補を別々に数える。
    assert_eq!(
        run("from \"impl\" import result\n", &["B", "A"]),
        (
            "! m.kel:1:1: import エラー: import 先が検索パスに複数あります: impl(B/impl.kel、A/impl.kel)".to_string(),
            1
        )
    );
    // 同じディレクトリを別の表記で書いた検索パスは、1 つと数える。
    assert_eq!(
        run("from \"impl\" import result\n", &["A", "./A"]),
        (String::new(), 0)
    );
    // リンクに 1 つのパスだけで到達するときは、リンクのあるディレクトリが起点になる。
    assert_eq!(
        run(
            "from \"./B/impl\" import result\nfrom \"./B/dep\" import name\n",
            &[]
        ),
        (String::new(), 0)
    );
    assert_eq!(
        run("from \"impl\" import result\n", &["B"]),
        (String::new(), 0)
    );
}

#[test]
fn フィールドが_0_個の拡張は右にレコードを求める() {
    // 型は右の式の型で、右の型が決まっていなければ行変数のレコードになる。
    expect(
        "let r = {x = 1}\nlet s = {extends r}\nlet f(p) = {extends p}\nlet u = {extends ()}\n",
        "r : {x: Int32}\ns : {x: Int32}\nf : ({extends R1}) => {extends R1}\nu : {}\n",
        0,
    );
    // 値制限は右の式で判定するので、右が構文上の値なら束縛は一般化される。
    expect(
        "let id = {extends {f = fn(x) => x}}\nlet a = id.f(1)\nlet b = id.f(\"s\")\n",
        "id : {f: (A) => A}\na : Int32\nb : String\n",
        0,
    );
    // 検査モードでは、レコードの期待型を右の式へ渡す。
    expect(
        "let t: {f: (Int32) => Int32} = {extends {f = fn(x) => x}}\n",
        "t : {f: (Int32) => Int32 @ {}}\n",
        0,
    );
    // 右がレコードでなければ、フィールドが 1 個以上の拡張と同じ診断になる。
    expect(
        "let n: Int32 = {extends 42}\n",
        "! p.kel:1:16: 型エラー: {extends _R1} は Integral のインスタンスではありません\n",
        1,
    );
    expect(
        "let g = {extends fn(x: Int32) => x}\n",
        "! p.kel:1:9: 型エラー: 型が一致しません: (Int32) => Int32 と {extends _R1}\n",
        1,
    );
}
