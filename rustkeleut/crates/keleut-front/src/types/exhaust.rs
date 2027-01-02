//! 網羅性と到達不能の検査である(Diktor の exhaust.ml、第10章に当たる)。
//! 判定には Maranget の usefulness のアルゴリズムを使う。

use super::fx::{FxHasher, HashMap, HashSet};
use super::{Fail, KView, Oid, R, Resolved, TVar, Tc, Ty, TyNode, UnitId, bug, guard};
use crate::ast::{Number, Pat, PatKind};
use crate::escape::ocaml_escaped;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// 型が値を持つかどうかの 1 回の判定で調べる、型の延べ数の上限である。
/// データ型のほかに、その型引数、行のフィールドの型、コンストラクタの引数の型と、キーを作るために調べる型のノードも数える。
/// 型構成子を取る型引数は縮めないので、キーのノードを数えないと、大きな型構成子で時間とメモリが抑えられない。
/// Diktor の `max_steps` と同じ値にする。
/// 違う値にすると、2 つの実装で、警告の有無と、操作節の条件の判定(ハンドラの受理)が変わることがある。
const MAX_STEPS: usize = 30000;

/// 粗い規則([`Tc::inhabited_coarse`])の 1 回の判定で、キーを作るために調べる型のノードの延べ数の上限である。
/// Diktor の `max_key_nodes` と同じ値にする。
const MAX_KEY_NODES: usize = 1_000_000;

/// 粗い規則による判定の状態である([`Tc::inhabited_coarse`])。
struct Coarse {
    /// 調べ終えたデータ型の結果。型引数まで含めたキーで記録する。
    memo: HashMap<String, bool>,
    /// たどっている途中のデータ型の名前。
    seen: Vec<Oid>,
    /// キーを作るために調べてよい型のノードの残りの個数。上限を超えたら `None` になる。
    left: Option<usize>,
}

/// 型が値を持つかどうかの判定の状態である([`Tc::inhabited`])。
#[derive(Default)]
struct Inhabited {
    /// 値を持たないと分かったデータ型のキー。入っていない型は値を持つと仮定する。
    empty: HashSet<String>,
    /// いまの巡で調べたデータ型のキー。
    visited: HashSet<String>,
    /// いまの巡で `empty` に追加したかどうか。
    changed: bool,
    /// 調べた型の延べ数。
    steps: usize,
}

/// パターンのリテラルである。
/// バリアントは Diktor の `lit` と同じ順に宣言する。
/// 導出した `Ord` は、この宣言の順で値を比較する。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Lit {
    Bool(bool),
    Text(String),
    /// パターンの数値リテラルのキー。
    Num(NumKey),
    /// 反例として表示する数値の表記。パターンからは作らず、反例の候補だけが使う。
    Shown(String),
}

/// 数値リテラルの比較に使うキーである(Diktor の `num_key`)。
///
/// 読めなかった値は `None` にする。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum NumKey {
    /// 整数の形。`Int32` と `Int64` のそれぞれで読んだ値の組。
    /// 検査の時点では列の型が決まっていないことがあるので、両方の値が等しい表記だけを同じキーにする。
    Int(Option<i32>, Option<i64>),
    /// 浮動小数の形。`Float64` で読んだ値のビット列で、-0.0 は 0.0 にまとめる。
    Float(Option<u64>),
}

/// 網羅性と到達不能の検査に使う、内部表現のパターンである。
///
/// 部分パターンは `Rc` で共有する。
/// パターン行列を特殊化するたびに部分パターンをコピーすると、深いパターンでは時間とメモリが深さの 2 乗に比例するからである。
#[derive(Clone, Debug, PartialEq, Eq)]
enum IPat {
    Wild,
    Lit(Lit),
    Variant(Oid, Rc<IPat>),
    Ctor(Oid, Rc<[IPat]>),
    /// 第 2 の値は閉じたパターンかどうかを表し、反例の表示にだけ使う。
    /// 反例では、その位置の型の行の末尾が空の行のときに真にする([`Tc::rebuild`])。
    Record(Rc<[(Oid, IPat)]>, bool),
}

/// パターンの先頭のコンストラクタである。パターン行列は、このコンストラクタごとに特殊化する。
/// バリアントは Diktor の `ctor` と同じ順に宣言する。
/// 導出した `Ord` は、この宣言の順で値を比較する。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ctor {
    Variant(Oid),
    Data(Oid),
    Lit(Lit),
    Record(Vec<Oid>),
}

/// 結果の表([`Memo`])の項目の数の上限である。
const MEMO_MAX: usize = 65536;

/// 表が覚えるキーの大きさ(ハッシュ値を作るために読んだパターンの数)に 1 を足した値の合計の上限である([`Memo::size`])。
///
/// 新しい結果を覚えると項目の数かこの合計が上限を超えるときは、表を空にしてから覚える([`Memo::put`])。
/// 空にせずに覚えるのをやめると、表が深い位置の結果で埋まった後は、浅い位置の結果を覚えられず、
/// 同じ部分行列を調べ直す回数が減らないからである。
/// 空にすると、消えた結果は、次に同じ位置に来たときに求め直す。
/// 1 つで上限を超える結果は覚えない。
const MEMO_SIZE_MAX: u64 = 524288;

/// 表を引くための費用の限度である。
///
/// キーを作るには行列の全体を読むので、表に当たらない形や、当たっても省ける仕事が小さい形では、
/// 表を引く時間が検査の時間より大きくなりうる。
/// そこで、費用([`MemoState::cost`])が、
/// この値と仕事の量([`MemoState::work`])の [`MEMO_SHARE`] 分の 1 の和を超えている間は、表を引かない。
/// 仕事の量は表がなかったときの量を超えないので、費用は、項目ごとに、
/// 表がなかったときの仕事の量の `MEMO_SHARE` 分の 1 と、この値と、
/// 最後に引いた 1 回の分(キーを作る量と、項目を 1 つ比べる量)の和までである。
/// 表が効く形では、当たるたびに省いた仕事の量が足されるので、限度に掛からない。
const MEMO_FREE: u64 = 262144;

/// [`MEMO_FREE`] を見よ。
const MEMO_SHARE: u64 = 4;

/// 仕事の量([`MemoState::work`])の上限である。
/// 表に当たったときに足す量は指数的に増えうるので、この値で止める。
const MEMO_WORK_MAX: u64 = (1 << 61) - 1;

/// 1 回しか現れていない行列のハッシュ値を覚える個数の上限である([`Memo::seen`])。
/// 超えたら、はじめて現れた行列の結果も覚える。
const MEMO_SEEN_MAX: usize = 4 * MEMO_MAX;

/// 結果の表を引いた結果である([`Tc::memo_find`])。
enum Probe<V> {
    /// 当たった。値は覚えていた結果である。
    Hit(V),
    /// 外れた。呼んだ側は、求めた結果を覚える([`Memo::put`])。
    Store,
    /// 外れた。結果は覚えない。
    Skip,
}

/// 結果の表のキーになる、枝分かれする位置である。
/// 行列 `rows`、ベクトル `q`(`missing` では空)、列の型の並び `tys` を持つ。
struct Pos<'a> {
    rows: &'a [Vec<IPat>],
    q: &'a [IPat],
    tys: &'a [Ty],
}

/// 結果の表のキーに使う、行の表である。
///
/// 等しい行に同じ番号を振る。行列は、行の番号の並びで覚える。
/// 部分行列は元の行列の行を使い回すので、行列ごとに行の写しを持つより、覚える量が少ない。
#[derive(Clone, Default)]
struct RowTable {
    /// 行のハッシュ値から、その値を持つ行の番号の並びを引く。
    index: HashMap<u64, Vec<u32>>,
    rows: Vec<Vec<IPat>>,
}

impl MemoState {
    /// 費用が限度([`MEMO_FREE`])を超えていれば真を返す。
    fn over(&self) -> bool {
        self.cost > MEMO_FREE + self.work / MEMO_SHARE
    }

    /// 仕事の量に `w` を足す。和が上限([`MEMO_WORK_MAX`])を超えるときは、上限にする。
    fn add_work(&mut self, w: u64) {
        self.work = self.work.saturating_add(w).min(MEMO_WORK_MAX);
    }
}

impl RowTable {
    /// 行 `row` の番号を返す。表になければ足す。
    /// スタックの残りが足りなくて行を読めなかったときは、`None` を返す。
    /// 等しい行に違う番号を振ることはあっても、違う行に同じ番号を振ることはない。
    fn intern(&mut self, row: &[IPat]) -> Option<u32> {
        let mut h = FxHasher::default();
        let mut n = 0;
        for p in row {
            hash_ipat(&mut h, p, &mut n)?;
        }
        let h = h.finish();
        if let Some(ids) = self.index.get(&h) {
            for &i in ids {
                if same_row(&self.rows[i as usize], row) {
                    return Some(i);
                }
            }
        }
        let id = self.rows.len() as u32;
        self.rows.push(row.to_vec());
        self.index.entry(h).or_default().push(id);
        Some(id)
    }
}

/// 検査中の項目で、`missing` と `useful` がした仕事の量と、結果の表が共に使う値である。
#[derive(Clone, Default)]
struct MemoState {
    rows: RowTable,
    /// この項目で `missing` と `useful` がした仕事の量。
    /// 呼び出しごとに行列の行の数に 1 を足した値を数え、表に当たったときは、覚えていた結果を求めたときの量を足す。
    /// 表がなかったときの仕事の量を超えない。[`MEMO_WORK_MAX`] で止める。
    work: u64,
    /// この項目で、表を引くために使った費用。
    /// 表のキーを作るために読んだパターンの数と、
    /// 表の中の同じハッシュ値の項目とキーを比べるために読むパターンと型の数である([`Tc::memo_find`])。
    cost: u64,
    /// 結果を覚える位置([`Probe::Store`])のキーのハッシュ値と、表を引いたときの仕事の量と、キーの大きさの組を、
    /// 外側の位置から順に積んだもの。
    /// `missing` と `useful` の局所変数に置かないのは、再帰の 1 段が使うスタックを増やさないためである。
    starts: Vec<(u64, u64, u64)>,
    /// `missing` の表に当たったときの、覚えていた結果。[`Tc::memo_take_missing`] が取り出す。
    /// 表を引いた関数の戻り値にしないのも、`missing` の再帰の 1 段が使うスタックを増やさないためである。
    hit: Option<Vec<IPat>>,
}

/// 結果の表の 1 つの項目である。
/// キーは、行列 `rows` とベクトル `q`(どちらも [`RowTable`] の行の番号。`missing` では `q` は空の行)と、列の型の並び `tys` である。
#[derive(Clone)]
struct MemoItem<V> {
    rows: Vec<u32>,
    q: u32,
    tys: Vec<Ty>,
    val: V,
    /// `val` を求めたときの仕事の量([`MemoState::work`] の増分)。
    work: u64,
}

/// `missing` と `useful` が、枝分かれする位置の結果を覚える表である。
///
/// 行列、ベクトル、型の先頭の構成子から作ったハッシュ値で引き、同じ値の項目は中身を比べる。
/// 型は番号で比べない。同じ構造の型でも、作るたびに番号が変わるからである([`Tc::same_ty`])。
#[derive(Clone)]
struct Memo<V> {
    tbl: HashMap<u64, Vec<MemoItem<V>>>,
    /// 項目の数。
    len: usize,
    /// 覚えたキーの大きさに 1 を足した値の合計。
    size: u64,
    /// 1 回だけ現れた行列のハッシュ値。
    /// 結果を覚えるのは、同じハッシュ値の行列が 2 回目に現れたときからである。
    /// 同じ部分行列が現れない形(列の多い、ふつうの `match`)では、行列を 1 つも覚えずに済む。
    /// 結果を覚えるかどうかを決めるだけなので、ハッシュ値が衝突しても答えは変わらない。
    seen: HashSet<u64>,
}

impl<V> Memo<V> {
    fn new() -> Self {
        Memo {
            tbl: HashMap::default(),
            len: 0,
            size: 0,
            seen: HashSet::default(),
        }
    }

    /// 位置 `pos` の結果 `val` を覚える。
    /// キーのハッシュ値と大きさ、結果を求めたときの仕事の量は、表を引いたときに積んだ組([`MemoState::starts`])から得る。
    /// 覚えると項目の数かキーの大きさの合計が上限([`MEMO_MAX`]、[`MEMO_SIZE_MAX`])を超えるときは、
    /// 先に、表と行の表([`MemoState::rows`])を空にする。
    /// 行の表を空にしてよいのは、`missing` の表と `useful` の表を同時には置かないからである([`Memos`])。
    /// 1 つで上限を超える結果と、スタックの残りが足りなくて行を読めなかった結果は、覚えない。
    fn put(&mut self, st: &mut MemoState, pos: &Pos, val: V) {
        let Some((hash, start, size)) = st.starts.pop() else {
            return;
        };
        let n = size + 1;
        if n > MEMO_SIZE_MAX {
            return;
        }
        if self.len >= MEMO_MAX || n > MEMO_SIZE_MAX - self.size {
            self.tbl.clear();
            self.len = 0;
            self.size = 0;
            st.rows = RowTable::default();
        }
        let mut ids = Vec::with_capacity(pos.rows.len());
        for row in pos.rows {
            match st.rows.intern(row) {
                Some(i) => ids.push(i),
                None => return,
            }
        }
        let Some(q) = st.rows.intern(pos.q) else {
            return;
        };
        self.len += 1;
        self.size += n;
        self.tbl.entry(hash).or_default().push(MemoItem {
            rows: ids,
            q,
            tys: pos.tys.to_vec(),
            val,
            work: st.work.saturating_sub(start),
        });
    }
}

/// 検査中の項目の表である。[`Tc::check_entry`] が、項目ごとに作って置き、検査が終わったら外す。
///
/// `missing` の表は `missing` を呼ぶ間だけ、`useful` の表と行の表は節ごとに作り直して置く。
/// 2 つの表を同時に置くことはない。
/// 節が違えば、行列かベクトル `q` が違い、同じキーはほとんど現れないからである。
/// `missing` の答えは、行列と列の型のほかに、[`Tc::ctor_writable`] が読む module と単位で決まり、
/// この 2 つは 1 つの項目の検査の間は変わらない。
#[derive(Clone, Default)]
struct Memos {
    st: MemoState,
    missing: Option<Memo<Option<Vec<IPat>>>>,
    useful: Option<Memo<bool>>,
}

/// 網羅性の検査の状態である。[`Tc`] が箱に入れて持つ。
/// 箱に入れるのは、`Tc` の値を大きくしないためである。
/// `Tc` の値が大きいと、検査のスレッドの根元のフレームが大きくなり、すべての再帰で、使えるスタックが減る。
#[derive(Clone, Default)]
pub(crate) struct State {
    /// 検査キュー。
    pub(crate) pending: Vec<Entry>,
    /// 検査中の項目の、結果の表。項目を検査している間だけ置く。
    memos: Memos,
}

/// 検査キューの項目である。
/// 検査するパターンとガードの有無の並び `rows` と、照合対象の型 `ty` を持つ。
/// `rows` は、`match` では節ごとに 1 行、関数の引数や `let` などのパターンではガードなしの 1 行である。
/// `module` と `unit` は、項目を追加した時点の module と単位である。
/// 反例に置くコンストラクタを名前で書けるかどうかは、`match` を書いた位置で決まるので、項目が持ち運ぶ。
#[derive(Clone)]
pub struct Entry {
    rows: Vec<(Pat, bool)>,
    ty: Ty,
    module: Option<String>,
    unit: UnitId,
}

/// 一般化する前に決める型と、外側の束縛でも使う型を区別する。
/// 同じパターンに両方が現れたら、前者だけを閉じ、警告は外側まで待つ。
struct Boundary<'a> {
    level: i32,
    tys: &'a [Ty],
    generalize: bool,
    deferred: bool,
}

// ---- OCaml の数値の読み取り ----

/// `nbits` ビットの整数を、OCaml の `parse_intnat`(`Int32.of_string` と `Int64.of_string` の実装)と同じ規則で読む。
fn ocaml_parse_int(s: &str, nbits: u32) -> Option<i64> {
    let b = s.as_bytes();
    let mut p = 0;
    let mut sign = 1i32;
    if p < b.len() && b[p] == b'-' {
        sign = -1;
        p += 1;
    } else if p < b.len() && b[p] == b'+' {
        p += 1;
    }
    let mut base = 10u64;
    let mut signed = true;
    if p + 1 < b.len() && b[p] == b'0' {
        match b[p + 1] {
            b'x' | b'X' => {
                base = 16;
                signed = false;
                p += 2;
            }
            b'o' | b'O' => {
                base = 8;
                signed = false;
                p += 2;
            }
            b'b' | b'B' => {
                base = 2;
                signed = false;
                p += 2;
            }
            b'u' | b'U' => {
                signed = false;
                p += 2;
            }
            _ => {}
        }
    }
    let digit = |c: u8| -> Option<u64> {
        match c {
            b'0'..=b'9' => Some((c - b'0') as u64),
            b'a'..=b'f' => Some((c - b'a' + 10) as u64),
            b'A'..=b'F' => Some((c - b'A' + 10) as u64),
            _ => None,
        }
    };
    let threshold = u64::MAX / base;
    let d = digit(*b.get(p)?).filter(|d| *d < base)?;
    let mut res = d;
    p += 1;
    while p < b.len() {
        let c = b[p];
        if c == b'_' {
            p += 1;
            continue;
        }
        match digit(c).filter(|d| *d < base) {
            None => break,
            Some(d) => {
                if res > threshold {
                    return None;
                }
                res = res.wrapping_mul(base).wrapping_add(d);
                if res < d {
                    return None;
                }
            }
        }
        p += 1;
    }
    if p != b.len() {
        return None;
    }
    if signed {
        if sign >= 0 {
            if res >= 1u64 << (nbits - 1) {
                return None;
            }
        } else if res > 1u64 << (nbits - 1) {
            return None;
        }
    } else if nbits < 64 && res >= 1u64 << nbits {
        return None;
    }
    let v = if sign < 0 {
        (res as i64).wrapping_neg()
    } else {
        res as i64
    };
    Some(match nbits {
        32 => v as i32 as i64,
        _ => v,
    })
}

/// OCaml の `Int32.of_string_opt` と同じ結果を返す。
pub(crate) fn ocaml_int32_opt(s: &str) -> Option<i32> {
    ocaml_parse_int(s, 32).map(|v| v as i32)
}

/// OCaml の `Int64.of_string_opt` と同じ結果を返す。
pub(crate) fn ocaml_int64_opt(s: &str) -> Option<i64> {
    ocaml_parse_int(s, 64)
}

/// 浮動小数の形のリテラルを読む(OCaml の `float_of_string_opt` に当たる)。桁区切りの `_` を取り除いてから読む。
/// 浮動小数の形の表記は 10 進だけなので、16 進、8 進、2 進の表記には `None` を返す。
fn ocaml_float_opt(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| *c != '_').collect();
    let (neg, body) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.as_str()),
    };
    if !body
        .bytes()
        .all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-'))
    {
        return None;
    }
    super::emit::parse_decimal_float(body).map(|v| if neg { -v } else { v })
}

/// 数値リテラルのキーを作る(Diktor の `norm_num`)。
///
/// 整数の形か浮動小数の形かは、字句解析が決めた `is_float` で選ぶ。
/// `0x1f64` は 16 進の整数 8036 なので、綴りの末尾の文字で選んではならない。
fn num_key(n: &Number) -> NumKey {
    if n.is_float {
        // -0.0 + 0.0 は 0.0 なので、±0.0 が同じビット列になる。
        NumKey::Float(ocaml_float_opt(&n.text).map(|f| (f + 0.0).to_bits()))
    } else {
        NumKey::Int(ocaml_int32_opt(&n.text), ocaml_int64_opt(&n.text))
    }
}

/// 反例の候補 `i` の値が、`keys` のどれかに一致しうるなら真を返す(Diktor の `may_match`)。
///
/// 整数の形では、`Int32` と `Int64` のどちらかで読んだ値が `i` に等しければ、一致しうるとみなす。
/// キー全体の等しさで比べると、`Int32` の列の `-0xFFFFFFFF`(値は 1)に対して、候補 1 を反例に選んでしまう。
fn may_match(i: i32, keys: &[&NumKey]) -> bool {
    keys.iter().any(|k| match k {
        NumKey::Int(a, b) => *a == Some(i) || *b == Some(i64::from(i)),
        NumKey::Float(f) => *f == Some(f64::from(i).to_bits()),
    })
}

impl Tc {
    fn ex_convert(&mut self, p: &Pat) -> R<IPat> {
        guard()?;
        Ok(match &p.kind {
            PatKind::Wildcard | PatKind::Var(_) => IPat::Wild,
            PatKind::Bool(b) => IPat::Lit(Lit::Bool(*b)),
            PatKind::Text(s) => IPat::Lit(Lit::Text(s.clone())),
            PatKind::Number(n) => IPat::Lit(Lit::Num(num_key(n))),
            PatKind::Annot(sub, _) => self.ex_convert(sub)?,
            PatKind::Variant(s, sub) => {
                let l = self.intern(s);
                IPat::Variant(l, Rc::new(self.ex_convert(sub)?))
            }
            PatKind::Record(fields, rest) => {
                let mut fs = Vec::new();
                for (l, sub) in fields {
                    let lo = self.intern(l);
                    fs.push((lo, self.ex_convert(sub)?));
                }
                IPat::Record(fs.into(), rest.is_none())
            }
            PatKind::Ctor(_, args) => match self.resolved.get(&p.meta.id).cloned() {
                Some(Resolved::CtorPat(_, ctor, field_to_arg)) => {
                    let mut subs = Vec::new();
                    for ai in field_to_arg {
                        subs.push(match ai {
                            Some(i) => self.ex_convert(&args[i].pat)?,
                            None => IPat::Wild,
                        });
                    }
                    IPat::Ctor(ctor, subs.into())
                }
                _ => return bug("PCtor が解決されていません(elab_pat が resolved を書いていない)"),
            },
        })
    }

    fn ctor_fields_of(&self, c: Oid) -> Vec<super::FieldInfo> {
        let owner = self.d.ctor_owner[&c];
        let dd = &self.d.datas[&owner];
        dd.dd_ctors
            .iter()
            .find(|ct| ct.ct_name == c)
            .map(|ct| ct.ct_fields.clone())
            .unwrap_or_default()
    }

    fn ex_arity(&self, c: &Ctor) -> usize {
        match c {
            Ctor::Variant(_) => 1,
            Ctor::Data(c) => self.ctor_fields_of(*c).len(),
            Ctor::Lit(_) => 0,
            Ctor::Record(ls) => ls.len(),
        }
    }

    fn record_labels(&mut self, ty: Ty) -> Vec<Oid> {
        let ty = self.repr(ty);
        match self.node(ty) {
            TyNode::Record(row) => self.row_fields(row).0.into_iter().map(|(l, _)| l).collect(),
            _ => Vec::new(),
        }
    }

    fn ctor_of(&mut self, p: &IPat, ty: Ty) -> Option<Ctor> {
        match p {
            IPat::Wild => None,
            IPat::Lit(l) => Some(Ctor::Lit(l.clone())),
            IPat::Variant(l, _) => Some(Ctor::Variant(*l)),
            IPat::Ctor(c, _) => Some(Ctor::Data(*c)),
            IPat::Record(..) => Some(Ctor::Record(self.record_labels(ty))),
        }
    }

    fn field_type_of(&mut self, row: Ty, label: Oid) -> Ty {
        let (fs, _) = self.row_fields(row);
        match fs.iter().find(|(l, _)| *l == label) {
            Some((_, t)) => *t,
            None => self.new_var(0),
        }
    }

    fn sub_types(&mut self, c: &Ctor, ty: Ty) -> R<Vec<Ty>> {
        let rt = self.repr(ty);
        match (c, self.node(rt)) {
            (Ctor::Variant(l), TyNode::Variant(row)) => Ok(vec![self.field_type_of(row, *l)]),
            (Ctor::Data(ctor), TyNode::Con(n, args)) if self.d.datas.contains_key(&n) => {
                let dd = self.d.datas[&n].clone();
                let subst: Vec<(Oid, Ty)> = if dd.dd_params.len() == args.len() {
                    dd.dd_params
                        .iter()
                        .map(|i| i.vid)
                        .zip(args.iter().copied())
                        .collect()
                } else {
                    Vec::new()
                };
                let fields = self.ctor_fields_of(*ctor);
                let mut out = Vec::new();
                for f in fields {
                    out.push(self.subst_params(0, &subst, f.fi_ty)?);
                }
                Ok(out)
            }
            (Ctor::Record(_), TyNode::Record(row)) => {
                Ok(self.row_fields(row).0.into_iter().map(|(_, t)| t).collect())
            }
            (Ctor::Lit(_), _) => Ok(Vec::new()),
            _ => {
                let n = self.ex_arity(c);
                Ok((0..n).map(|_| self.new_var(0)).collect())
            }
        }
    }

    fn specialize(&self, c: &Ctor, rows: &[Vec<IPat>]) -> Vec<Vec<IPat>> {
        let mut out = Vec::new();
        for row in rows {
            let Some((h, rest)) = row.split_first() else {
                continue;
            };
            match (h, c) {
                (IPat::Wild, _) => {
                    let mut v = vec![IPat::Wild; self.ex_arity(c)];
                    v.extend_from_slice(rest);
                    out.push(v);
                }
                (IPat::Variant(l1, sub), Ctor::Variant(l2)) if l1 == l2 => {
                    let mut v = vec![(**sub).clone()];
                    v.extend_from_slice(rest);
                    out.push(v);
                }
                (IPat::Ctor(l1, subs), Ctor::Data(l2)) if l1 == l2 => {
                    let mut v = subs.to_vec();
                    v.extend_from_slice(rest);
                    out.push(v);
                }
                (IPat::Lit(a), Ctor::Lit(b)) if a == b => out.push(rest.to_vec()),
                (IPat::Record(fs, _), Ctor::Record(labels)) => {
                    let mut v = align_record_pat(labels, fs);
                    v.extend_from_slice(rest);
                    out.push(v);
                }
                _ => {}
            }
        }
        out
    }

    fn complete_sig(&mut self, ty: Ty) -> Option<Vec<Ctor>> {
        let ty = self.repr(ty);
        match self.node(ty) {
            TyNode::Variant(row) => {
                let (fs, tail) = self.row_fields(row);
                if self.repr_is_empty(tail) {
                    let mut v: Vec<Ctor> = fs.into_iter().map(|(l, _)| Ctor::Variant(l)).collect();
                    v.sort();
                    v.dedup();
                    Some(v)
                } else {
                    None
                }
            }
            TyNode::Con(n, args) => {
                if let Some(dd) = self.d.datas.get(&n) {
                    if dd.dd_opaque {
                        None
                    } else {
                        Some(
                            dd.dd_ctors
                                .iter()
                                .map(|ct| Ctor::Data(ct.ct_name))
                                .collect(),
                        )
                    }
                } else if args.is_empty() && n == self.o_boolean {
                    Some(vec![
                        Ctor::Lit(Lit::Bool(true)),
                        Ctor::Lit(Lit::Bool(false)),
                    ])
                } else {
                    None
                }
            }
            TyNode::Record(row) => {
                let ls = self.row_fields(row).0.into_iter().map(|(l, _)| l).collect();
                Some(vec![Ctor::Record(ls)])
            }
            _ => None,
        }
    }

    /// レコード型の行の末尾が空の行なら真を返す。レコード型でなければ真を返す。
    /// 末尾が行変数なら、注釈で固定された行変数、一般化された行変数、未束縛の単一化変数のどれでも偽を返す。
    fn record_closed(&mut self, ty: Ty) -> bool {
        let ty = self.repr(ty);
        match self.node(ty) {
            TyNode::Record(row) => {
                let tail = self.row_fields(row).1;
                self.repr_is_empty(tail)
            }
            _ => true,
        }
    }

    /// コンストラクタ `c` と、その引数の位置の反例に残りの列の反例を続けた `ws` から、反例の並びを組み立てる。
    ///
    /// `closed` は、レコードの反例に置く開閉で、ほかのコンストラクタでは使わない。
    /// 呼び出し元は、その列の型を [`Self::record_closed`] で調べて渡す。
    /// 閉じた行の反例は、すべてのフィールドを書いたレコードで、`_item` だけならタプルの記法で表示する。
    /// 開いた行の反例は、検査の時点で分かっているフィールドだけを書いたレコードで、値はほかのフィールドを持っていてもよい。
    /// これをタプルの記法で表示すると、ソースに書いたときに行を閉じるパターンになるので、レコードの記法のまま表示する。
    /// 開閉は検査の時点の型で決め、後でその行が閉じても表示は変えない。
    /// 開閉を [`Ctor::Record`] に持たせないのは、シグネチャが完全かどうかの判定がコンストラクタの比較によるからである。
    fn rebuild(&self, closed: bool, c: &Ctor, ws: Vec<IPat>) -> Vec<IPat> {
        match c {
            Ctor::Variant(l) => {
                let mut it = ws.into_iter();
                let first = it.next().unwrap_or(IPat::Wild);
                let mut v = vec![IPat::Variant(*l, Rc::new(first))];
                v.extend(it);
                v
            }
            Ctor::Data(l) => {
                let n = self.ex_arity(c).min(ws.len());
                let mut ws = ws;
                let rest = ws.split_off(n);
                let mut v = vec![IPat::Ctor(*l, ws.into())];
                v.extend(rest);
                v
            }
            Ctor::Lit(l) => {
                let mut v = vec![IPat::Lit(l.clone())];
                v.extend(ws);
                v
            }
            Ctor::Record(ls) => {
                let n = ls.len().min(ws.len());
                let mut ws = ws;
                let rest = ws.split_off(n);
                let fs = ls.iter().copied().zip(ws).collect();
                let mut v = vec![IPat::Record(fs, closed)];
                v.extend(rest);
                v
            }
        }
    }

    fn close_row(&mut self, ty: Ty, scope: &mut Boundary<'_>) -> R<()> {
        let ty = self.repr(ty);
        if let TyNode::Variant(row) = self.node(ty)
            && let Some(tv) = self.row_tail_var(row)
        {
            if self.postpone(tv, scope)? {
                scope.deferred = true;
                return Ok(());
            }
            let t = self.tvar(tv);
            let e = self.row_empty;
            self.unify(t, e)?;
        }
        Ok(())
    }

    fn roots_of(&mut self, rows: &[Vec<IPat>], ty: Ty) -> Vec<Ctor> {
        let mut v = Vec::new();
        for r in rows {
            if let Some(h) = r.first()
                && let Some(c) = self.ctor_of(h, ty)
            {
                v.push(c);
            }
        }
        v.sort();
        v.dedup();
        v
    }

    /// 列ごとに [`Self::close_column`] を適用する。
    ///
    /// ある列の行を閉じるかどうかは、ほかの列のパターンで節を絞り込まずに決める。
    /// 絞り込むと、列の順序、つまり型に書いたフィールドの順序で、型が変わるからである(LangSpec §11.2、§18.3)。
    fn close_variant_rows(
        &mut self,
        rows: &[Vec<IPat>],
        tys: &[Ty],
        scope: &mut Boundary<'_>,
    ) -> R<()> {
        for (i, &ty) in tys.iter().enumerate() {
            let col: Vec<Vec<IPat>> = rows
                .iter()
                .filter_map(|r| r.get(i).map(|p| vec![p.clone()]))
                .collect();
            self.close_column(&col, ty, scope)?;
        }
        Ok(())
    }

    /// 1 列の行列 `col` の型の行を、ワイルドカードの行がなければ閉じ、コンストラクタの中の列もたどる。
    fn close_column(&mut self, col: &[Vec<IPat>], ty: Ty, scope: &mut Boundary<'_>) -> R<()> {
        guard()?;
        let ty0 = self.repr(ty);
        let has_default = col.iter().any(|r| matches!(r.first(), Some(IPat::Wild)));
        let roots = self.roots_of(col, ty0);
        if !has_default && !roots.is_empty() {
            self.close_row(ty0, scope)?;
        }
        let ty = self.repr(ty0);
        for c in &roots {
            let sp = self.specialize(c, col);
            let ts = self.sub_types(c, ty)?;
            self.close_variant_rows(&sp, &ts, scope)?;
        }
        Ok(())
    }

    /// 2 つの型が同じ構造なら真を返す。型変数は、同じ変数のときだけ等しい。
    ///
    /// `missing` と `useful` が列の型から読むのは、代表までたどった後の構造だけなので、
    /// この意味で等しい型の列は、同じ行列に同じ答えを与える。
    /// スタックの残りが足りなければ偽を返す。偽は表に当たらないだけで、答えを変えない。
    /// 比べた型の数を `n` に足す。
    fn same_ty(&mut self, a: Ty, b: Ty, n: &mut u64) -> bool {
        *n += 1;
        if a == b {
            return true;
        }
        let (a, b) = (self.repr(a), self.repr(b));
        if a == b {
            return true;
        }
        if guard().is_err() {
            return false;
        }
        match (self.node(a), self.node(b)) {
            (TyNode::Con(c, xs), TyNode::Con(d, ys)) => c == d && self.same_tys(&xs, &ys, n),
            (TyNode::App(f, x), TyNode::App(g, y)) => {
                self.same_ty(f, g, n) && self.same_ty(x, y, n)
            }
            (TyNode::Arrow(a1, r1, e1), TyNode::Arrow(a2, r2, e2)) => {
                self.same_ty(a1, a2, n) && self.same_ty(r1, r2, n) && self.same_ty(e1, e2, n)
            }
            (TyNode::Record(r), TyNode::Record(s)) | (TyNode::Variant(r), TyNode::Variant(s)) => {
                self.same_ty(r, s, n)
            }
            (TyNode::RowEmpty, TyNode::RowEmpty) => true,
            (TyNode::RowExtend(l, f, r), TyNode::RowExtend(m, g, s)) => {
                l == m && self.same_ty(f, g, n) && self.same_ty(r, s, n)
            }
            (TyNode::Var(r), TyNode::Var(s)) => r == s,
            _ => false,
        }
    }

    fn same_tys(&mut self, xs: &[Ty], ys: &[Ty], n: &mut u64) -> bool {
        xs.len() == ys.len() && xs.iter().zip(ys).all(|(&x, &y)| self.same_ty(x, y, n))
    }

    /// 位置 `pos` の結果を、表 `m` から引く。`st` は、検査中の項目の [`MemoState`] である。
    ///
    /// 費用が限度([`MEMO_FREE`])を超えているときと、スタックの残りが足りなくてパターンを読めなかったときは、[`Probe::Skip`] を返す。
    /// ハッシュ値は、行列とベクトルの全体と、型の先頭の構成子から作る。同じ値になる型の区別は [`Self::same_ty`] に任せる。
    ///
    /// 同じハッシュ値の項目は、キーを 1 つずつ比べる。
    /// 比べるたびに、引くキーの大きさ(ハッシュ値を作るために読んだパターンの数)に 1 を足した値と、比べた型の数を費用に足す。
    /// 2 つ目からは、費用が限度を超えていたら、比べるのをやめて `Probe::Skip` を返す。
    /// 同じ行列で列の型だけが違う位置は同じハッシュ値を持つので、比べる量にも限度が要る。
    /// 1 つ目を必ず比べるのは、キーを作った直後は費用が限度を超えていることが多く、そこでやめると、覚えた結果に当たらなくなるからである。
    /// [`Probe::Store`] を返すときは、ハッシュ値とその時点の仕事の量、キーの大きさを [`MemoState::starts`] に積む。
    fn memo_find<V: Clone>(&mut self, m: &mut Memo<V>, st: &mut MemoState, pos: &Pos) -> Probe<V> {
        if st.over() {
            return Probe::Skip;
        }
        let cost0 = st.cost;
        let mut h = FxHasher::default();
        for row in pos.rows.iter().map(|r| &r[..]).chain([pos.q]) {
            h.write_u8(7);
            for p in row {
                if hash_ipat(&mut h, p, &mut st.cost).is_none() {
                    return Probe::Skip;
                }
            }
        }
        for &ty in pos.tys {
            let ty = self.repr(ty);
            match self.node_ref(ty) {
                TyNode::Con(n, _) => h.write_u32(*n),
                TyNode::RowExtend(l, _, _) => h.write_u32(*l),
                TyNode::Record(_) => h.write_u8(1),
                TyNode::Variant(_) => h.write_u8(2),
                TyNode::Arrow(..) => h.write_u8(3),
                TyNode::App(..) => h.write_u8(4),
                TyNode::Var(_) => h.write_u8(5),
                TyNode::RowEmpty => h.write_u8(6),
            }
        }
        let hash = h.finish();
        let size = st.cost - cost0;
        if let Some(items) = m.tbl.get(&hash) {
            for (i, it) in items.iter().enumerate() {
                if i > 0 && st.over() {
                    return Probe::Skip;
                }
                st.cost += size + 1;
                if self.same_tys(&it.tys, pos.tys, &mut st.cost)
                    && same_row(&st.rows.rows[it.q as usize], pos.q)
                    && it.rows.len() == pos.rows.len()
                    && it
                        .rows
                        .iter()
                        .zip(pos.rows)
                        .all(|(&i, r)| same_row(&st.rows.rows[i as usize], r))
                {
                    st.add_work(it.work);
                    return Probe::Hit(it.val.clone());
                }
            }
        }
        if m.seen.len() < MEMO_SEEN_MAX && m.seen.insert(hash) {
            return Probe::Skip;
        }
        st.starts.push((hash, st.work, size));
        Probe::Store
    }

    /// `missing` の表を引く([`Self::memo_find`])。表を置いていないときは、[`Probe::Skip`] を返す。
    /// 当たったときは、覚えていた結果を [`MemoState::hit`] に置く。呼んだ側は [`Self::memo_take_missing`] で取り出す。
    ///
    /// 表を引く関数と覚える関数は、`missing` と `useful` に埋め込ませない。
    /// 埋め込むと、再帰の 1 段が使うスタックが増え、列の多い行列で入れ子の限度に早く達するからである。
    #[inline(never)]
    fn memo_find_missing(&mut self, rows: &[Vec<IPat>], tys: &[Ty]) -> Probe<()> {
        let mut ms = std::mem::take(&mut self.ex.memos);
        let pos = Pos { rows, q: &[], tys };
        let r = match ms.missing.as_mut() {
            Some(m) => match self.memo_find(m, &mut ms.st, &pos) {
                Probe::Hit(r) => {
                    ms.st.hit = r;
                    Probe::Hit(())
                }
                Probe::Store => Probe::Store,
                Probe::Skip => Probe::Skip,
            },
            None => Probe::Skip,
        };
        self.ex.memos = ms;
        r
    }

    /// [`Self::memo_find_missing`] が当たったときの結果を取り出して、`missing` の戻り値の形で返す。
    #[inline(never)]
    fn memo_take_missing(&mut self) -> R<Option<Vec<IPat>>> {
        Ok(self.ex.memos.st.hit.take())
    }

    /// `useful` の表を引く。
    #[inline(never)]
    fn memo_find_useful(&mut self, rows: &[Vec<IPat>], q: &[IPat], tys: &[Ty]) -> Probe<bool> {
        let mut ms = std::mem::take(&mut self.ex.memos);
        let pos = Pos { rows, q, tys };
        let r = match ms.useful.as_mut() {
            Some(m) => self.memo_find(m, &mut ms.st, &pos),
            None => Probe::Skip,
        };
        self.ex.memos = ms;
        r
    }

    /// `missing` の結果を覚える([`Memo::put`])。表を引いて [`Probe::Store`] を得た位置でだけ呼ぶ。
    /// `val` は反例で、`None` は反例がないことを表す。
    #[inline(never)]
    fn memo_put_missing(&mut self, rows: &[Vec<IPat>], tys: &[Ty], val: Option<&[IPat]>) {
        let ms = &mut self.ex.memos;
        if let Some(m) = ms.missing.as_mut() {
            m.put(
                &mut ms.st,
                &Pos { rows, q: &[], tys },
                val.map(<[IPat]>::to_vec),
            );
        }
    }

    /// `useful` の結果を覚える。
    #[inline(never)]
    fn memo_put_useful(&mut self, rows: &[Vec<IPat>], q: &[IPat], tys: &[Ty], val: bool) {
        let ms = &mut self.ex.memos;
        if let Some(m) = ms.useful.as_mut() {
            m.put(&mut ms.st, &Pos { rows, q, tys }, val);
        }
    }

    /// 行のどれかがワイルドカードだけからなれば真を返す([`has_wild_row`])。`ncols` は列の数である。
    /// なければ、この行列を調べる 1 回の呼び出しを仕事の量に足して、偽を返す。
    ///
    /// `missing` と `useful` に埋め込ませないのは、再帰の 1 段が使うスタックを増やさないためである。
    #[inline(never)]
    fn wild_row_or_count(&mut self, rows: &[Vec<IPat>], ncols: usize) -> bool {
        if has_wild_row(rows, ncols) {
            return true;
        }
        self.ex.memos.st.add_work(rows.len() as u64 + 1);
        false
    }

    /// 行列 `rows` のどの行にも一致しない値の形を 1 つ返す。なければ `None` を返す。
    ///
    /// シグネチャが完全でない列には、節に現れていないコンストラクタを置く。
    /// ただし、置くコンストラクタが `newtype` のもので、どの節もその列にコンストラクタを書いておらず、
    /// [`Tc::ctor_writable`] が偽なら、ワイルドカードを置く。
    /// module の非公開の型や、import していない単位の型のコンストラクタは、示してもユーザが節に書けないからである。
    /// どの節もコンストラクタを書いていない列では、どの行もその列がワイルドカードなので、ワイルドカードを置いた反例は正しい。
    /// 節がコンストラクタを書いている列では、ワイルドカードを置くと節が覆っている値まで反例に含めるので、コンストラクタを置く。
    /// `ctor_writable` は現在の module と単位を読むので、呼ぶ側が `match` を書いた位置のものに設定しておく([`Self::check_entry`])。
    fn missing(&mut self, rows: &[Vec<IPat>], tys: &[Ty]) -> R<Option<Vec<IPat>>> {
        guard()?;
        if self.wild_row_or_count(rows, tys.len()) {
            return Ok(None);
        }
        let Some((&ty, tys_tail)) = tys.split_first() else {
            return Ok(if rows.is_empty() {
                Some(Vec::new())
            } else {
                None
            });
        };
        let ty = self.repr(ty);
        let roots = self.roots_of(rows, ty);
        let sig = self.complete_sig(ty);
        if sig_complete(&sig, &roots) {
            let sig = sig.unwrap_or_default();
            // コンストラクタが 1 個以下の列は枝分かれしないので、表を引かない。
            // 同じ部分行列を何度も調べるのは、枝分かれの先だけだからである。
            let mut store = false;
            if sig.len() >= 2 {
                match self.memo_find_missing(rows, tys) {
                    Probe::Hit(()) => return self.memo_take_missing(),
                    Probe::Store => store = true,
                    Probe::Skip => {}
                }
            }
            for c in &sig {
                let sp = self.specialize(c, rows);
                let mut ts = self.sub_types(c, ty)?;
                ts.extend_from_slice(tys_tail);
                if let Some(w) = self.missing(&sp, &ts)? {
                    let closed = self.record_closed(ty);
                    let w = self.rebuild(closed, c, w);
                    if store {
                        self.memo_put_missing(rows, tys, Some(&w));
                    }
                    return Ok(Some(w));
                }
            }
            if store {
                self.memo_put_missing(rows, tys, None);
            }
            Ok(None)
        } else {
            let dm = default_matrix(rows);
            match self.missing(&dm, tys_tail)? {
                None => Ok(None),
                Some(w) => {
                    let head = self.missing_head(ty, &sig, &roots);
                    let mut v = vec![head];
                    v.extend(w);
                    Ok(Some(v))
                }
            }
        }
    }

    /// シグネチャが完全でない列に置く、反例の先頭のパターンを返す。
    /// `sig` は列の型 `ty` のシグネチャ、`roots` は行列のその列に現れるコンストラクタである。
    ///
    /// `missing` に埋め込ませないのは、再帰の 1 段が使うスタックを増やさないためである。
    #[inline(never)]
    fn missing_head(&mut self, ty: Ty, sig: &Option<Vec<Ctor>>, roots: &[Ctor]) -> IPat {
        match sig {
            Some(s) => match s.iter().find(|c| !roots.contains(c)) {
                Some(Ctor::Data(d)) if roots.is_empty() && !self.ctor_writable(*d) => IPat::Wild,
                Some(c) => {
                    let n = self.ex_arity(c);
                    let closed = self.record_closed(ty);
                    self.rebuild(closed, c, vec![IPat::Wild; n]).remove(0)
                }
                None => IPat::Wild,
            },
            None => {
                let used_num: Vec<&NumKey> = roots
                    .iter()
                    .filter_map(|c| match c {
                        Ctor::Lit(Lit::Num(n)) => Some(n),
                        _ => None,
                    })
                    .collect();
                let used_txt: Vec<&String> = roots
                    .iter()
                    .filter_map(|c| match c {
                        Ctor::Lit(Lit::Text(s)) => Some(s),
                        _ => None,
                    })
                    .collect();
                if !used_txt.is_empty() {
                    let mut i = 0;
                    loop {
                        let s = "a".repeat(i);
                        if !used_txt.contains(&&s) {
                            break IPat::Lit(Lit::Text(s));
                        }
                        i += 1;
                    }
                } else if used_num.is_empty() {
                    IPat::Wild
                } else {
                    // 整数の形と浮動小数の形は、型検査で同じ列に混ざらない。
                    // 列の型を見なくても、キーの種別で候補の表記を選べる。
                    let mut i = 0;
                    while may_match(i, &used_num) {
                        i += 1;
                    }
                    let is_float = matches!(used_num[0], NumKey::Float(_));
                    IPat::Lit(Lit::Shown(if is_float {
                        format!("{i}.0")
                    } else {
                        i.to_string()
                    }))
                }
            }
        }
    }

    fn useful(&mut self, rows: &[Vec<IPat>], q: &[IPat], tys: &[Ty]) -> R<bool> {
        guard()?;
        if self.wild_row_or_count(rows, tys.len()) {
            return Ok(false);
        }
        let Some((&ty, tys_tail)) = tys.split_first() else {
            return Ok(rows.is_empty());
        };
        let ty = self.repr(ty);
        // q の先頭を写さずに読む。写すと、再帰の 1 段が使うスタックが増える。
        let head = match q.first() {
            Some(p) => self.ctor_of(p, ty),
            None => None,
        };
        match head {
            Some(c) => {
                let q2 = match self.specialize(&c, &[q.to_vec()]).pop() {
                    Some(q2) => q2,
                    None => return bug("useful: specialize q"),
                };
                let sp = self.specialize(&c, rows);
                let mut ts = self.sub_types(&c, ty)?;
                ts.extend_from_slice(tys_tail);
                self.useful(&sp, &q2, &ts)
            }
            None => {
                let roots = self.roots_of(rows, ty);
                let sig = self.complete_sig(ty);
                if sig_complete(&sig, &roots) {
                    let sig = sig.unwrap_or_default();
                    let mut store = false;
                    if sig.len() >= 2 {
                        match self.memo_find_useful(rows, q, tys) {
                            Probe::Hit(r) => return Ok(r),
                            Probe::Store => store = true,
                            Probe::Skip => {}
                        }
                    }
                    let mut found = false;
                    for c in &sig {
                        let sp = self.specialize(c, rows);
                        let mut q2 = vec![IPat::Wild; self.ex_arity(c)];
                        q2.extend_from_slice(&q[1..]);
                        let mut ts = self.sub_types(c, ty)?;
                        ts.extend_from_slice(tys_tail);
                        if self.useful(&sp, &q2, &ts)? {
                            found = true;
                            break;
                        }
                    }
                    if store {
                        self.memo_put_useful(rows, q, tys, found);
                    }
                    Ok(found)
                } else {
                    let dm = default_matrix(rows);
                    self.useful(&dm, &q[1..], tys_tail)
                }
            }
        }
    }

    fn show_ipat(&self, p: &IPat) -> String {
        match p {
            IPat::Wild => "_".to_string(),
            IPat::Lit(l) => show_lit(l),
            IPat::Variant(l, sub) if matches!(&**sub, IPat::Record(fs, true) if fs.is_empty()) => {
                format!("#{}", self.display_of(*l))
            }
            IPat::Variant(l, sub) => format!("#{}({})", self.display_of(*l), self.show_ipat(sub)),
            IPat::Ctor(c, subs) if subs.is_empty() => self
                .ctor_spelling(*c)
                .unwrap_or_else(|| self.display_of(*c)),
            IPat::Ctor(c, subs) => format!(
                "{}({})",
                self.ctor_spelling(*c)
                    .unwrap_or_else(|| self.display_of(*c)),
                subs.iter()
                    .map(|s| self.show_ipat(s))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            IPat::Record(fs, true) if fs.is_empty() => "()".to_string(),
            IPat::Record(fs, closed) => {
                if *closed && !fs.is_empty() && fs.iter().all(|(l, _)| *l == self.l_item) {
                    let inner = fs
                        .iter()
                        .map(|(_, p)| self.show_ipat(p))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("({inner}{}", if fs.len() == 1 { ",)" } else { ")" })
                } else {
                    format!(
                        "{{{}}}",
                        fs.iter()
                            .map(|(l, p)| format!(
                                "{} = {}",
                                self.display_of(*l),
                                self.show_ipat(p)
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
        }
    }

    /// 検査を検査キューに追加する(Diktor の `Exhaust.queue`)。
    pub(crate) fn ex_queue(&mut self, rows: Vec<(Pat, bool)>, ty: Ty) {
        self.ex.pending.push(Entry {
            rows,
            ty,
            module: self.d.current_module.clone(),
            unit: self.d.current_unit,
        });
    }

    fn empty_open_scrutinee(&mut self, e: &Entry) -> Option<(Cell2, i32)> {
        if !e.rows.is_empty() {
            return None;
        }
        let t = self.repr(e.ty);
        let c = self.var_cell(t)?;
        match self.cell(c) {
            TVar::Unbound(i) if i.vcls.is_empty() => Some((c, i.vlevel)),
            _ => None,
        }
    }

    fn settle_empty(&mut self, v: Cell2) -> R<()> {
        let t = self.tvar(v);
        match self.unify(t, self.t_never) {
            Err(Fail::Type(_)) | Ok(()) => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn undetermined(&mut self, ty: Ty) -> bool {
        let t = self.repr(ty);
        match self.var_cell(t).map(|c| self.cell(c).clone()) {
            Some(TVar::Unbound(i)) => !i.vcls.iter().any(|c| self.is_predicate(*c)),
            _ => false,
        }
    }

    /// 型から、判定の表のキーにする文字列を作る(Diktor の `ty_key` に対応する)。
    /// `left` は、調べてよい型のノードの残りの個数である。なくなったら `None` に変え、キーを作るのを途中でやめる。
    /// 途中でやめたキーは使ってはならない。
    fn ty_key(&mut self, ty: Ty, b: &mut String, left: &mut Option<usize>) -> R<()> {
        guard()?;
        *left = left.and_then(|n| n.checked_sub(1));
        if left.is_none() {
            return Ok(());
        }
        let ty = self.repr(ty);
        match self.node(ty) {
            TyNode::Con(n, args) => {
                b.push_str(&n.to_string());
                b.push('[');
                for a in args.iter() {
                    self.ty_key(*a, b, left)?;
                    b.push(',');
                }
                b.push(']');
            }
            TyNode::Record(r) => {
                b.push('{');
                self.ty_key(r, b, left)?;
                b.push('}');
            }
            TyNode::Variant(r) => {
                b.push('<');
                self.ty_key(r, b, left)?;
                b.push('>');
            }
            TyNode::RowEmpty => b.push('.'),
            TyNode::RowExtend(l, f, rest) => {
                b.push_str(&l.to_string());
                b.push(':');
                self.ty_key(f, b, left)?;
                b.push(';');
                self.ty_key(rest, b, left)?;
            }
            TyNode::Arrow(..) | TyNode::App(..) | TyNode::Var(_) => b.push('_'),
        }
        Ok(())
    }

    /// 型が値を持てば真を返す(Diktor の `inhabited` に対応する)。
    ///
    /// データ型の型引数が値の有無に関わるのは、その引数の型が値を持つかどうかだけなので、
    /// 型引数を `Unit` か `Never` に縮めた型([`Tc::shrink_arg`])ごとに答えを記録する。
    /// はじめはどの型も値を持つと仮定し、答えが変わらなくなるまで調べ直す。
    /// 調べる型の延べ数が [`MAX_STEPS`] を超えたら、粗い規則([`Tc::inhabited_coarse`])で判定し直す。
    /// 調べる順序と数え方は Diktor と同じなので、どちらの規則で答えるかも一致する。
    fn inhabited(&mut self, ty: Ty) -> R<bool> {
        let mut st = Inhabited::default();
        loop {
            st.changed = false;
            st.visited.clear();
            let r = self.inhabited_go(&mut st, ty)?;
            if st.steps > MAX_STEPS {
                let mut st = Coarse {
                    memo: HashMap::default(),
                    seen: Vec::new(),
                    left: Some(MAX_KEY_NODES),
                };
                let r = self.inhabited_coarse(&mut st, ty)?;
                return Ok(r || st.left.is_none());
            }
            if !st.changed {
                return Ok(r);
            }
        }
    }

    fn inhabited_go(&mut self, st: &mut Inhabited, ty: Ty) -> R<bool> {
        guard()?;
        st.steps += 1;
        if st.steps > MAX_STEPS {
            return Ok(true);
        }
        let ty = self.repr(ty);
        match self.node(ty) {
            TyNode::Con(n, args) if self.d.datas.contains_key(&n) => {
                let mut small = Vec::new();
                for a in args.iter() {
                    small.push(self.shrink_arg(st, *a)?);
                }
                let ty = self.con(n, small);
                let mut k = String::new();
                let mut left = MAX_STEPS.checked_sub(st.steps);
                if left.is_some() {
                    self.ty_key(ty, &mut k, &mut left)?;
                }
                // 途中でやめたキーは使わない。
                let Some(left) = left else {
                    st.steps = MAX_STEPS + 1;
                    return Ok(true);
                };
                st.steps = MAX_STEPS - left;
                if !st.visited.contains(&k) && !st.empty.contains(&k) {
                    st.visited.insert(k.clone());
                    if !self.has_value(ty, &mut |tc, t| tc.inhabited_go(st, t))? {
                        st.empty.insert(k.clone());
                        st.changed = true;
                    }
                }
                Ok(!st.empty.contains(&k))
            }
            _ => self.has_value(ty, &mut |tc, t| tc.inhabited_go(st, t)),
        }
    }

    /// 型引数を、値の有無だけを残した型に置き換える。
    ///
    /// 型構成子を取る引数と、行の末尾の行変数は、そのまま残す。
    /// 行の引数では、各フィールドの型を置き換えて、ラベルの順に並べる。
    /// 同じラベルの重なりは、最初のフィールドと、残りに値を持たない型があるかどうかだけを残す。
    /// レコードはすべてのフィールドが、ヴァリアントはラベルごとの最初のペイロードが、値の有無を決めるからである。
    fn shrink_arg(&mut self, st: &mut Inhabited, a: Ty) -> R<Ty> {
        let a = self.repr(a);
        let k = self.kind_of(a)?;
        match self.kview(k) {
            KView::Arrow(..) => Ok(a),
            KView::EffRow | KView::RecordRow | KView::VariantRow | KView::AnyRow => {
                let (fields, tail) = self.row_fields(a);
                let mut by_label: BTreeMap<Oid, (bool, bool)> = BTreeMap::new();
                for (l, f) in fields {
                    let v = self.inhabited_go(st, f)?;
                    by_label
                        .entry(l)
                        .and_modify(|(_, rest)| *rest &= v)
                        .or_insert((v, true));
                }
                let (unit, never) = (self.t_unit, self.t_never);
                let mut row = self.repr(tail);
                for (l, (first, rest)) in by_label.into_iter().rev() {
                    if !rest {
                        row = self.extend(l, never, row);
                    }
                    row = self.extend(l, if first { unit } else { never }, row);
                }
                Ok(row)
            }
            _ => Ok(if self.inhabited_go(st, a)? {
                self.t_unit
            } else {
                self.t_never
            }),
        }
    }

    /// 粗い規則で、型が値を持てば真を返す(Diktor の `inhabited_coarse` に対応する)。
    ///
    /// たどっている途中の同じ名前に戻ったら、値を持つとみなして打ち切る。
    /// 粗い規則は型引数を縮めないので、宣言の列に沿って型引数が倍に増える型では、キーの長さが列の長さの指数になる。
    /// 調べた型のノードが [`MAX_KEY_NODES`] を超えたら値を持つとみなし、呼び出し元もそれに従う。
    fn inhabited_coarse(&mut self, st: &mut Coarse, ty: Ty) -> R<bool> {
        guard()?;
        if st.left.is_none() {
            return Ok(true);
        }
        let ty = self.repr(ty);
        match self.node(ty) {
            TyNode::Con(n, _) if self.d.datas.contains_key(&n) => {
                let mut k = String::new();
                self.ty_key(ty, &mut k, &mut st.left)?;
                if st.left.is_none() {
                    return Ok(true);
                }
                if let Some(r) = st.memo.get(&k) {
                    return Ok(*r);
                }
                if st.seen.contains(&n) {
                    return Ok(true);
                }
                st.seen.push(n);
                let r = self.has_value(ty, &mut |tc, t| tc.inhabited_coarse(st, t))?;
                st.seen.pop();
                st.memo.insert(k, r);
                Ok(r)
            }
            _ => self.has_value(ty, &mut |tc, t| tc.inhabited_coarse(st, t)),
        }
    }

    /// 型が値を持つかどうかを、型の構造に従って調べる(Diktor の `has_value` に対応する)。
    ///
    /// 完全シグネチャのどれかのコンストラクタについて、引数の型がすべて値を持てば、その型は値を持つ。
    /// 引数の型は `data` で調べる。
    fn has_value(&mut self, ty: Ty, data: &mut dyn FnMut(&mut Tc, Ty) -> R<bool>) -> R<bool> {
        let Some(cs) = self.complete_sig(ty) else {
            return Ok(true);
        };
        for c in cs {
            let mut all = true;
            for s in self.sub_types(&c, ty)? {
                if !data(self, s)? {
                    all = false;
                    break;
                }
            }
            if all {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// 項目を、追加した時点の module と単位のもとで検査し、終わったら元に戻す。
    /// 外側の束縛まで遅らせた項目は、別の宣言の検査で調べることがあるので、調べる時点の module と単位は使わない。
    /// 結果の表は項目ごとに作り、検査が終わったら外す。
    /// 操作節の判定([`Self::ex_op_clause_total`])は 1 行の行列しか調べないので、表を置かない。
    fn check_entry(&mut self, e: &Entry, scope: &mut Boundary<'_>) -> R<Vec<String>> {
        let cm = std::mem::replace(&mut self.d.current_module, e.module.clone());
        let cu = std::mem::replace(&mut self.d.current_unit, e.unit);
        self.ex.memos = Memos {
            missing: Some(Memo::new()),
            ..Memos::default()
        };
        let r = self.check_entry_here(e, scope);
        self.ex.memos = Memos::default();
        self.d.current_module = cm;
        self.d.current_unit = cu;
        r
    }

    fn check_entry_here(&mut self, e: &Entry, scope: &mut Boundary<'_>) -> R<Vec<String>> {
        let mut out = Vec::new();
        let mut all: Vec<(Vec<IPat>, bool)> = Vec::new();
        for (p, g) in &e.rows {
            all.push((vec![self.ex_convert(p)?], *g));
        }
        let unguarded: Vec<Vec<IPat>> = all
            .iter()
            .filter(|(_, g)| !g)
            .map(|(r, _)| r.clone())
            .collect();
        let tys = [e.ty];
        self.close_variant_rows(&unguarded, &tys, scope)?;
        if scope.deferred {
            return Ok(Vec::new());
        }
        let single = e.rows.len() == 1;
        if single && !self.inhabited(e.ty)? {
            return Ok(Vec::new());
        }
        match self.missing(&unguarded, &tys)? {
            Some(_) if e.rows.is_empty() && self.undetermined(e.ty) => out.push(
                "match が非網羅的です。照合対象の型は、網羅性を調べた時点で Never のようなコンストラクタを持たない型と分かっていません(節のない match {} が網羅的なのは、照合対象がそのような型のときだけです)".to_string(),
            ),
            Some(w) => out.push(format!(
                "match が非網羅的です。たとえば {} が漏れています",
                w.iter().map(|p| self.show_ipat(p)).collect::<Vec<_>>().join(", ")
            )),
            None => {}
        }
        // `missing` の表は、ここから後では使わない。
        self.ex.memos.missing = None;
        for (i, (row, _)) in all.iter().enumerate() {
            let prior: Vec<Vec<IPat>> = all[..i]
                .iter()
                .filter(|(_, g)| !g)
                .map(|(r, _)| r.clone())
                .collect();
            self.ex.memos.st.rows = RowTable::default();
            self.ex.memos.st.starts.clear();
            self.ex.memos.useful = Some(Memo::new());
            if !self.useful(&prior, row, &tys)? {
                out.push(if single {
                    "このパターンには一致する値がありません".to_string()
                } else {
                    format!("第 {} 節は到達不能です(冗長)", i + 1)
                });
            }
        }
        Ok(out)
    }

    fn mentions_var(&mut self, r: Cell2, t: Ty) -> R<bool> {
        guard()?;
        let t = self.repr(t);
        Ok(match self.node(t) {
            TyNode::Var(v) => v == r,
            TyNode::Con(_, args) => {
                for a in args.iter() {
                    if self.mentions_var(r, *a)? {
                        return Ok(true);
                    }
                }
                false
            }
            TyNode::App(f, a) => self.mentions_var(r, f)? || self.mentions_var(r, a)?,
            TyNode::Arrow(a, ret, e) => {
                self.mentions_var(r, a)? || self.mentions_var(r, ret)? || self.mentions_var(r, e)?
            }
            TyNode::Record(row) | TyNode::Variant(row) => self.mentions_var(r, row)?,
            TyNode::RowEmpty => false,
            TyNode::RowExtend(_, f, rest) => {
                self.mentions_var(r, f)? || self.mentions_var(r, rest)?
            }
        })
    }

    /// 束縛の入口から追加した項目だけを調べ、外側と共有する行と空の `match` を保留する。
    /// 無関係な `let` で行を閉じたり、そのたびに保留中の項目を走査したりしない。
    pub(crate) fn ex_drain(
        &mut self,
        since: usize,
        level: i32,
        tys: &[Ty],
        gen_: bool,
    ) -> R<Vec<String>> {
        let entries = self.ex.pending.split_off(since);
        let mut scope = Boundary {
            level,
            tys,
            generalize: gen_,
            deferred: false,
        };
        for e in &entries {
            if let Some((v, l)) = self.empty_open_scrutinee(e)
                && l > level
                && !self.ex_visible(v, tys)?
            {
                self.settle_empty(v)?;
            }
        }
        let mut out = Vec::new();
        for e in entries {
            scope.deferred = false;
            if let Some((v, _)) = self.empty_open_scrutinee(&e)
                && self.postpone(v, &scope)?
            {
                scope.deferred = true;
            } else {
                out.extend(self.check_entry(&e, &mut scope)?);
            }
            if scope.deferred {
                self.ex.pending.push(e);
            }
        }
        Ok(out)
    }

    fn postpone(&mut self, v: Cell2, scope: &Boundary<'_>) -> R<bool> {
        let TVar::Unbound(i) = self.cell(v) else {
            return Ok(false);
        };
        Ok(scope.level > 0
            && (i.vlevel <= scope.level || (!scope.generalize && self.ex_visible(v, scope.tys)?)))
    }

    fn ex_visible(&mut self, v: Cell2, tys: &[Ty]) -> R<bool> {
        for &t in tys {
            if self.mentions_var(v, t)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// 操作節の引数のパターンの並び `pats` が、どんな引数にも一致するなら真を返す
    /// (Diktor の `Exhaust.op_clause_total` に対応する)。
    ///
    /// `tys` は引数の型の並び、`args_ty` は引数の並びをそのままレコード型にしたものである。
    /// 1 行のパターン行列に `missing` が反例を返さなければ、真である。
    /// 反例が返っても、引数の並びの型が値を持たなければ、真である。
    /// その操作に渡せる引数がないので、パターンの形によらず、漏れる引数もないからである。
    /// `missing` を先に呼び、反例が返ったときにだけ [`Tc::inhabited`] を呼ぶ。
    pub(crate) fn ex_op_clause_total(&mut self, pats: &[&Pat], tys: &[Ty], args_ty: Ty) -> R<bool> {
        let mut row = Vec::new();
        for p in pats {
            row.push(self.ex_convert(p)?);
        }
        Ok(self.missing(&[row], tys)?.is_none() || !self.inhabited(args_ty)?)
    }
}

type Cell2 = super::Cell;

fn align_record_pat(labels: &[Oid], fields: &[(Oid, IPat)]) -> Vec<IPat> {
    let mut used = vec![false; fields.len()];
    labels
        .iter()
        .map(|l| {
            for (i, (l2, p)) in fields.iter().enumerate() {
                if l2 == l && !used[i] {
                    used[i] = true;
                    return p.clone();
                }
            }
            IPat::Wild
        })
        .collect()
}

/// 行のどれかが、ワイルドカードだけからなれば真を返す。`ncols` は列の数である。
///
/// そのような行は `specialize` でも [`default_matrix`] でも残り、列がなくなったときに行列を空でなくする。
/// したがって、`missing` は `None` を、`useful` は偽を返す。
fn has_wild_row(rows: &[Vec<IPat>], ncols: usize) -> bool {
    rows.iter()
        .any(|r| r.len() >= ncols && r.iter().all(|p| matches!(p, IPat::Wild)))
}

/// パターンを、ハッシュ値の計算に加える。読んだパターンの数を `n` に足す。
/// スタックの残りが足りなければ `None` を返す。
fn hash_ipat(h: &mut FxHasher, p: &IPat, n: &mut u64) -> Option<()> {
    guard().ok()?;
    *n += 1;
    match p {
        IPat::Wild => h.write_u8(1),
        IPat::Lit(l) => {
            h.write_u8(2);
            l.hash(h);
        }
        IPat::Variant(l, sub) => {
            h.write_u8(3);
            h.write_u32(*l);
            hash_ipat(h, sub, n)?;
        }
        IPat::Ctor(c, subs) => {
            h.write_u8(4);
            h.write_u32(*c);
            for s in subs.iter() {
                hash_ipat(h, s, n)?;
            }
        }
        IPat::Record(fs, closed) => {
            h.write_u8(if *closed { 5 } else { 6 });
            for (l, s) in fs.iter() {
                h.write_u32(*l);
                hash_ipat(h, s, n)?;
            }
        }
    }
    Some(())
}

/// 2 つのパターンが等しければ真を返す。共有している部分パターンは、中を読まずに等しいとする。
/// スタックの残りが足りなければ偽を返す。偽は表に当たらないだけで、答えを変えない。
fn same_ipat(a: &IPat, b: &IPat) -> bool {
    if guard().is_err() {
        return false;
    }
    match (a, b) {
        (IPat::Wild, IPat::Wild) => true,
        (IPat::Lit(x), IPat::Lit(y)) => x == y,
        (IPat::Variant(l, x), IPat::Variant(m, y)) => {
            l == m && (Rc::ptr_eq(x, y) || same_ipat(x, y))
        }
        (IPat::Ctor(c, xs), IPat::Ctor(d, ys)) => {
            c == d && (Rc::ptr_eq(xs, ys) || same_row(xs, ys))
        }
        (IPat::Record(xs, c), IPat::Record(ys, d)) => {
            c == d
                && (Rc::ptr_eq(xs, ys)
                    || xs.len() == ys.len()
                        && xs
                            .iter()
                            .zip(ys.iter())
                            .all(|((l, x), (m, y))| l == m && same_ipat(x, y)))
        }
        _ => false,
    }
}

fn same_row(a: &[IPat], b: &[IPat]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_ipat(x, y))
}

fn default_matrix(rows: &[Vec<IPat>]) -> Vec<Vec<IPat>> {
    rows.iter()
        .filter_map(|r| match r.split_first() {
            Some((IPat::Wild, rest)) => Some(rest.to_vec()),
            _ => None,
        })
        .collect()
}

fn sig_complete(sig: &Option<Vec<Ctor>>, roots: &[Ctor]) -> bool {
    match sig {
        Some(s) if s.is_empty() => true,
        Some(s) => s.iter().all(|c| roots.contains(c)),
        None => false,
    }
}

fn show_lit(l: &Lit) -> String {
    match l {
        Lit::Bool(b) => b.to_string(),
        Lit::Text(s) => format!("\"{}\"", ocaml_escaped(s.as_bytes())),
        Lit::Shown(s) => s.clone(),
        Lit::Num(_) => unreachable!("反例の数値は Lit::Shown で持つ"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocaml_の整数の読みと同じ() {
        assert_eq!(ocaml_int32_opt("0xFFFFFFFF"), Some(-1));
        assert_eq!(ocaml_int32_opt("2147483648"), None);
        assert_eq!(ocaml_int32_opt("-2147483648"), Some(i32::MIN));
        assert_eq!(ocaml_int32_opt("1_000"), Some(1000));
        assert_eq!(ocaml_int32_opt("0x1_0"), Some(16));
        assert_eq!(ocaml_int32_opt("_1"), None);
        assert_eq!(ocaml_int64_opt("0xFFFFFFFFFFFFFFFF"), Some(-1));
        assert_eq!(ocaml_int64_opt("9223372036854775808"), None);
        assert_eq!(ocaml_int32_opt("1.5"), None);
    }

    #[test]
    fn ocaml_の浮動小数の読みと同じ() {
        assert_eq!(ocaml_float_opt("1."), Some(1.0));
        assert_eq!(ocaml_float_opt("1.e5"), Some(1e5));
        assert_eq!(ocaml_float_opt("1_0.5"), Some(10.5));
        assert_eq!(ocaml_float_opt("-1_0.5"), Some(-10.5));
        assert_eq!(ocaml_float_opt("0x1F"), None);
        assert_eq!(ocaml_float_opt("0b1"), None);
    }

    /// 字句解析の結果と同じ形の `Number` からキーを作る。
    fn key(text: &str, is_float: bool) -> NumKey {
        num_key(&Number {
            text: text.to_string(),
            is_float,
            suffix: None,
            suffix_text: String::new(),
        })
    }

    #[test]
    fn 数値のキーはリテラルの形ごとの値で決まる() {
        let int = |s| key(s, false);
        let float = |s| key(s, true);
        assert_eq!(int("1"), int("0x1"));
        for s in ["0b0", "0o0", "0x0", "-0"] {
            assert_eq!(int(s), int("0"), "{s}");
        }
        assert_eq!(float("1."), float("1.0"));
        // `1f64` の本文は `1` である。
        assert_eq!(float("1"), float("1.0"));
        assert_eq!(float("0.0"), float("-0.0"));
        assert_ne!(float("1.0"), int("1"));
        // 0x1f64 は 16 進の整数 8036 である。
        assert_eq!(int("0x1f64"), int("8036"));
        // Int32 では等しく、Int64 では違う。
        assert_ne!(int("0xFFFFFFFF"), int("-1"));
    }

    #[test]
    fn 反例の候補はどちらかの読み方で一致すれば飛ばす() {
        let a = key("0", false);
        let b = key("-0xFFFFFFFF", false);
        let keys = [&a, &b];
        assert!(may_match(0, &keys));
        // Int32 で読むと 1 である。
        assert!(may_match(1, &keys));
        assert!(!may_match(2, &keys));
        let f = key("1", true);
        assert!(may_match(1, &[&f]));
        assert!(!may_match(0, &[&f]));
    }
}
