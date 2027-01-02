//! 型を Keleut の構文の文字列にして表示する(Diktor の show.ml、第9章)。
//!
//! 型変数の名前は、1 回の表示の中で初めて現れた順に、カインドごとの名前の候補の並びから割り当てる。
//! プログラムが宣言した型、型エイリアス、エフェクト、型クラスの名前と同じ綴りの候補は飛ばす。
//! 表示名が同じで別の型(別の単位にある同名の型)が 1 回の表示に並ぶときは、型の名前に単位のパスを括弧で添える。
//! 制約の一覧に、表示名が同じで別の型クラスが並ぶときも、型クラスの名前に単位のパスを添える。
//! 型クラスは型と別の名前空間にあるので、型やラベルとは別の表で数える。

use super::fx::{HashMap, HashSet};
use super::interface::{Names, Parameter, Signature};
use super::unify::is_data_row;
use super::{Fail, KView, Kind, Oid, R, TVar, Tc, Ty, TyNode, VarInfo, guard};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Generalized,
    Unresolved,
    Fixed,
}

type Variables = Vec<(Role, String, Kind, Oid)>;
pub(super) type FreeVars = Vec<(String, Kind, Oid)>;

struct St<'a> {
    public: Option<&'a Names>,
    hidden: bool,
    /// 詳細表示と公開シグネチャでは、名前を初めて割り当てた順に変数を記録する。
    variables: Option<&'a mut Variables>,
    seen: HashMap<String, Vec<Oid>>,
    regions: HashSet<Oid>,
    /// 変数ごとの、表示する型の全体での出現の回数。
    uses: HashMap<Oid, usize>,
    names: HashMap<Oid, String>,
    constrained: Vec<(String, Vec<Oid>)>,
    star_count: usize,
    region_count: usize,
    arrow_count: usize,
    row_count: usize,
    rigid_count: usize,
}

impl<'a> St<'a> {
    fn new(variables: Option<&'a mut Variables>, public: Option<&'a Names>) -> Self {
        Self {
            public,
            hidden: false,
            variables,
            seen: HashMap::default(),
            regions: HashSet::default(),
            uses: HashMap::default(),
            names: HashMap::default(),
            constrained: Vec::new(),
            star_count: 0,
            region_count: 0,
            arrow_count: 0,
            row_count: 0,
            rigid_count: 0,
        }
    }

    fn name(&mut self, tc: &Tc, n: Oid, class: bool) -> String {
        if let Some(names) = self.public {
            if let Some(name) = names.get(tc, n, class) {
                return name;
            }
            self.hidden = true;
            return String::new();
        }
        tc.show_con_name(&self.seen, n, false)
    }
}

fn pick(pool: &str, i: usize) -> String {
    let cs: Vec<char> = pool.chars().collect();
    let n = cs.len();
    let mut s = cs[i % n].to_string();
    if i >= n {
        s.push_str(&(i / n).to_string());
    }
    s
}

/// `count` の番号から候補を作り、型変数の名前に使わない綴り `taken` にあれば次の番号へ進む。
///
/// 採った番号も飛ばした番号も、二度は使わない。
/// 宣言された名前と同じ綴りを変数の名前にすると、表示の中で、変数と宣言された型を読み分けられなくなる。
fn fresh(
    taken: &HashSet<String>,
    count: &mut usize,
    candidate: impl Fn(usize) -> String,
) -> String {
    loop {
        let n = *count;
        *count += 1;
        let name = candidate(n);
        if !taken.contains(&name) {
            return name;
        }
    }
}

impl Tc {
    /// 名前 `n` を、表示名ごとに宣言を数える表 `seen` に入れる。
    fn show_note(&self, seen: &mut HashMap<String, Vec<Oid>>, n: Oid, class: bool) {
        let d = self.shown_name(n, class);
        let prev = seen.entry(d).or_default();
        if !prev.contains(&n) {
            prev.insert(0, n);
        }
    }

    /// 変数 `v` が、表示する型の全体に現れた回数を 1 増やす。
    fn show_use(&mut self, st: &mut St<'_>, v: super::Cell) -> R<()> {
        let vid = self.var_info_of(v)?.vid;
        *st.uses.entry(vid).or_default() += 1;
        Ok(())
    }

    fn show_region(&mut self, st: &mut St<'_>, t: Ty) {
        let t = self.repr(t);
        if let Some(c) = self.var_cell(t)
            && let TVar::Unbound(i) | TVar::Generic(i) = self.cell(c)
        {
            st.regions.insert(i.vid);
        }
    }

    /// 型 `t` に現れる名前、リージョン、型変数の出現の回数を調べる。
    ///
    /// `structural` は、走査している行がレコード型かヴァリアント型の行であることを表す。
    /// ヴァリアントのケース `#Heap` のラベルは、エフェクトの `Heap` と同じ名前なので、
    /// `Heap` のラベルの引数をリージョンとして数えるのは、それ以外の行に限る。
    /// 型構成子の型引数に渡した行では、パラメータのカインドで決める。
    fn show_collect(&mut self, st: &mut St<'_>, structural: bool, t: Ty) -> R<()> {
        guard()?;
        let t = self.repr(t);
        match self.node(t) {
            TyNode::Con(n, args) => {
                self.show_note(&mut st.seen, n, false);
                if (n == self.ty_ref || n == self.ty_mutable_array) && !args.is_empty() {
                    self.show_region(st, args[0]);
                }
                let mut ks = self.con_param_kinds(n);
                for a in args.iter() {
                    let structural = self.next_param_kind(&mut ks).is_some_and(is_data_row);
                    self.show_collect(st, structural, *a)?;
                }
            }
            TyNode::App(f, a) => {
                self.show_collect(st, false, f)?;
                self.show_collect(st, false, a)?;
            }
            TyNode::Arrow(p, r, e) => {
                self.show_collect(st, false, p)?;
                self.show_collect(st, false, r)?;
                self.show_collect(st, false, e)?;
            }
            TyNode::Record(row) | TyNode::Variant(row) => self.show_collect(st, true, row)?,
            TyNode::RowExtend(l, f, rest) => {
                self.show_note(&mut st.seen, l, false);
                if l == self.eff_heap && !structural {
                    self.show_region(st, f);
                }
                self.show_collect(st, false, f)?;
                self.show_collect(st, structural, rest)?;
            }
            TyNode::Var(v) => self.show_use(st, v)?,
            TyNode::RowEmpty => {}
        }
        Ok(())
    }

    /// 名前 `n` を文字列にする。
    /// 表 `seen` に、同じ表示名で別の宣言が 2 つ以上あれば、宣言した単位のパスを括弧で添える。
    fn show_con_name(&self, seen: &HashMap<String, Vec<Oid>>, n: Oid, class: bool) -> String {
        let d = self.shown_name(n, class);
        match seen.get(&d) {
            Some(v) if v.len() >= 2 => {
                let u = self.entity_unit(n);
                format!("{d}({})", self.unit_path(u))
            }
            _ => d,
        }
    }

    fn show_record_cs(&self, st: &mut St<'_>, name: String, cs: &[Oid]) -> String {
        let mut uniq: Vec<Oid> = Vec::new();
        for c in cs {
            if !self.is_predicate(*c) && !uniq.contains(c) {
                uniq.push(*c);
            }
        }
        if !uniq.is_empty() && !st.constrained.iter().any(|(n, _)| *n == name) {
            st.constrained.push((name.clone(), uniq));
        }
        name
    }

    fn show_var_name(&mut self, st: &mut St<'_>, i: &VarInfo, generic: bool) -> String {
        let n = match st.names.get(&i.vid) {
            Some(n) => n.clone(),
            None => {
                let kind = self.kview(i.vkind);
                let taken: &HashSet<String> = &self.d.shown_taken;
                let base = match kind {
                    KView::EffRow | KView::RecordRow | KView::VariantRow => {
                        fresh(taken, &mut st.row_count, |n| format!("R{}", n + 1))
                    }
                    KView::Arrow(..) => fresh(taken, &mut st.arrow_count, |n| pick("FGH", n)),
                    _ if st.regions.contains(&i.vid) => {
                        fresh(taken, &mut st.region_count, |n| pick("h", n))
                    }
                    _ => fresh(taken, &mut st.star_count, |n| pick("ABCDE", n)),
                };
                let base = if generic { base } else { format!("_{base}") };
                st.names.insert(i.vid, base.clone());
                if let Some(vars) = &mut st.variables {
                    let role = if generic {
                        Role::Generalized
                    } else {
                        Role::Unresolved
                    };
                    vars.push((role, base.clone(), i.vkind, i.vid));
                }
                base
            }
        };
        self.show_record_cs(st, n, &i.vcls)
    }

    fn show_rigid_name(&self, st: &mut St<'_>, i: &VarInfo) -> String {
        match st.names.get(&i.vid) {
            Some(n) => n.clone(),
            None => {
                st.rigid_count += 1;
                let n = format!("ς{}", st.rigid_count);
                st.names.insert(i.vid, n.clone());
                if let Some(vars) = &mut st.variables {
                    vars.push((Role::Fixed, n.clone(), i.vkind, i.vid));
                }
                n
            }
        }
    }

    fn is_tuple_row(&mut self, fields: &[(Oid, Ty)], tail: Ty) -> bool {
        let tail = self.repr(tail);
        self.is_row_empty(tail) && fields.iter().all(|(l, _)| *l == self.l_item)
    }

    fn show_is_unit(&mut self, t: Ty) -> bool {
        let t = self.repr(t);
        match self.node(t) {
            TyNode::Record(r) => self.repr_is_empty(r),
            _ => false,
        }
    }

    /// 詳細表示ではラベル順に型変数へ番号を振る。同じラベルどうしの順は保つ。
    fn display_fields(&mut self, st: &St<'_>, row: Ty) -> (Vec<(Oid, Ty)>, Ty) {
        let (mut fields, tail) = self.row_fields(row);
        // 公開シグネチャは型パラメータの収集にも variables を使う。従来のラベル順を保つ。
        if st.variables.is_some() && st.public.is_none() {
            self.sort_row_fields(&mut fields);
        }
        (fields, tail)
    }

    fn show_go(&mut self, st: &mut St<'_>, t: Ty) -> R<String> {
        guard()?;
        let t = self.repr(t);
        Ok(match self.node(t) {
            TyNode::Var(v) => match self.cell(v).clone() {
                TVar::Unbound(i) => self.show_var_name(st, &i, false),
                TVar::Generic(i) => self.show_var_name(st, &i, true),
                TVar::Rigid(i) => self.show_rigid_name(st, &i),
                TVar::Link(t) => self.show_go(st, t)?,
            },
            TyNode::Con(n, args) if args.is_empty() => st.name(self, n, false),
            TyNode::Con(n, args) => {
                let head = st.name(self, n, false);
                let mut parts = Vec::new();
                let mut ks = self.con_param_kinds(n);
                for a in args.iter() {
                    let k = self.next_param_kind(&mut ks);
                    parts.push(self.show_con_arg(st, k, *a)?);
                }
                format!("{head}[{}]", parts.join(", "))
            }
            TyNode::App(..) => {
                let (h, args) = self.app_spine(t);
                let hs = self.show_go(st, h)?;
                let mut parts = Vec::new();
                for a in args {
                    parts.push(self.show_go(st, a)?);
                }
                format!("{hs}[{}]", parts.join(", "))
            }
            TyNode::Arrow(p, r, e) => {
                let ps = self.show_args(st, p)?;
                let rs = self.show_go(st, r)?;
                let es = self.show_eff_suffix(st, e)?;
                let rr = self.repr(r);
                let rs = if matches!(self.node_ref(rr), TyNode::Arrow(..)) && !es.is_empty() {
                    format!("({rs})")
                } else {
                    rs
                };
                format!("{ps} => {rs}{es}")
            }
            TyNode::Record(row) => {
                let (fields, tail) = self.display_fields(st, row);
                if self.is_tuple_row(&fields, tail) && !fields.is_empty() {
                    let mut parts = Vec::new();
                    for (_, t) in &fields {
                        parts.push(self.show_go(st, *t)?);
                    }
                    let close = if fields.len() == 1 { ",)" } else { ")" };
                    format!("({}{close}", parts.join(", "))
                } else {
                    let tail = self.repr(tail);
                    let empty = self.is_row_empty(tail);
                    match (fields.is_empty(), empty) {
                        (true, true) => "{}".to_string(),
                        (true, false) => format!("{{extends {}}}", self.show_go(st, tail)?),
                        (false, true) => {
                            let fs = self.show_fields(st, &fields)?;
                            format!("{{{fs}}}")
                        }
                        (false, false) => {
                            let fs = self.show_fields(st, &fields)?;
                            let ts = self.show_go(st, tail)?;
                            format!("{{{fs} extends {ts}}}")
                        }
                    }
                }
            }
            TyNode::Variant(row) => {
                let (fields, tail) = self.display_fields(st, row);
                let mut parts = Vec::new();
                for (l, t) in &fields {
                    if self.show_is_unit(*t) {
                        parts.push(format!("#{}", self.display_of(*l)));
                    } else {
                        let s = self.show_go(st, *t)?;
                        parts.push(format!("#{}({s})", self.display_of(*l)));
                    }
                }
                let tail = self.repr(tail);
                if !self.is_row_empty(tail) {
                    parts.push(self.show_go(st, tail)?);
                }
                if parts.is_empty() {
                    "#|".to_string()
                } else {
                    parts.join(" | ")
                }
            }
            TyNode::RowEmpty => "{}".to_string(),
            TyNode::RowExtend(..) => self.show_eff_row(st, t)?,
        })
    }

    /// 型構成子の型引数を文字列にする(Diktor の `con_arg`)。`k` は、その引数を渡すパラメータのカインドである。
    ///
    /// データの行のパラメータに渡した、ラベルのある行だけを、レコード型かヴァリアント型の書式で書く。
    /// 行変数だけの行、空の行、ほかのカインドの引数、カインドが分からない引数は、[`Tc::show_go`] の書式のままにする。
    fn show_con_arg(&mut self, st: &mut St<'_>, k: Option<KView>, a: Ty) -> R<String> {
        let a = self.repr(a);
        let a = match (k, self.node_ref(a)) {
            (Some(KView::RecordRow), TyNode::RowExtend(..)) => self.record(a),
            (Some(KView::VariantRow), TyNode::RowExtend(..)) => self.variant(a),
            _ => a,
        };
        self.show_go(st, a)
    }

    fn show_fields(&mut self, st: &mut St<'_>, fields: &[(Oid, Ty)]) -> R<String> {
        let mut parts = Vec::new();
        for (l, t) in fields {
            let s = self.show_go(st, *t)?;
            parts.push(format!("{}: {s}", self.display_of(*l)));
        }
        Ok(parts.join(", "))
    }

    fn show_args(&mut self, st: &mut St<'_>, p: Ty) -> R<String> {
        let p = self.repr(p);
        match self.node(p) {
            TyNode::Record(row) => {
                let (fields, tail) = self.display_fields(st, row);
                if self.is_tuple_row(&fields, tail) {
                    let mut parts = Vec::new();
                    for (_, t) in &fields {
                        parts.push(self.show_go(st, *t)?);
                    }
                    Ok(format!("({})", parts.join(", ")))
                } else {
                    let r = self.record(row);
                    self.show_go(st, r)
                }
            }
            _ => self.show_go(st, p),
        }
    }

    fn show_eff_row(&mut self, st: &mut St<'_>, row: Ty) -> R<String> {
        let (fields, tail) = self.display_fields(st, row);
        let mut parts = Vec::new();
        for (l, t) in &fields {
            // 引数を省略できない `Heap` だけは、ユニットの引数も `Heap[{}]` と書く。
            if self.show_is_unit(*t) && *l != self.eff_heap {
                parts.push(st.name(self, *l, false));
            } else {
                let head = st.name(self, *l, false);
                let s = self.show_go(st, *t)?;
                parts.push(format!("{head}[{s}]"));
            }
        }
        let tail = self.repr(tail);
        let ext = if self.is_row_empty(tail) {
            String::new()
        } else {
            let pre = if parts.is_empty() {
                "extends "
            } else {
                " extends "
            };
            format!("{pre}{}", self.show_go(st, tail)?)
        };
        Ok(format!("{{{}{ext}}}", parts.join(", ")))
    }

    fn show_eff_suffix(&mut self, st: &mut St<'_>, e: Ty) -> R<String> {
        let e = self.repr(e);
        match self.node(e) {
            TyNode::RowEmpty => Ok(" @ {}".to_string()),
            // 通常表示では、表示の中に 1 回しか現れない行変数だけの行は、`@` ごと省く(LangSpec §13.1)。
            TyNode::Var(v) => {
                let vid = self.var_info_of(v)?.vid;
                if st.variables.is_some() || st.uses.get(&vid).is_some_and(|n| *n > 1) {
                    Ok(format!(" @ {}", self.show_go(st, e)?))
                } else {
                    Ok(String::new())
                }
            }
            _ => Ok(format!(" @ {}", self.show_eff_row(st, e)?)),
        }
    }

    /// 複数の型をまとめて文字列にする(Diktor の `show_all`)。
    ///
    /// 型変数の名前の割り当てを `ts` の型の間で共有するので、同じ型変数はどの文字列でも同じ名前になる。
    /// 返り値は、型ごとの文字列と、制約の付いた型変数を並べた `[A: Add + Mul] ` の形の接頭辞である。
    /// 制約の付いた型変数がなければ、接頭辞は空である。
    fn show_all(
        &mut self,
        ts: &[Ty],
        variables: Option<&mut Variables>,
    ) -> R<(Vec<String>, String)> {
        let mut st = St::new(variables, None);
        for &t in ts {
            self.show_collect(&mut st, false, t)?;
        }
        let mut strs = Vec::new();
        for &t in ts {
            strs.push(self.show_go(&mut st, t)?);
        }
        // 制約の一覧は show_go の間にたまるので、型クラスの表は、すべての型を文字列にした後に作る。
        let mut cls_seen: HashMap<String, Vec<Oid>> = HashMap::default();
        for (_, cls) in &st.constrained {
            for c in cls {
                self.show_note(&mut cls_seen, *c, true);
            }
        }
        let ctx = if st.constrained.is_empty() {
            String::new()
        } else {
            let parts: Vec<String> = st
                .constrained
                .iter()
                .map(|(n, cls)| {
                    // パスを添えた後の文字列を、バイト順に並べる。
                    let mut names: Vec<String> = cls
                        .iter()
                        .map(|c| self.show_con_name(&cls_seen, *c, true))
                        .collect();
                    names.sort();
                    format!("{n}: {}", names.join(" + "))
                })
                .collect();
            format!("[{}] ", parts.join(", "))
        };
        Ok((strs, ctx))
    }

    /// 公開するシグネチャでは、型の本体にも制約にも呼び出し側で使える名前を選ぶ。
    /// コンストラクタのフィールドを並べるときは型変数の割り当てを共有する。
    pub(super) fn public_signature(&mut self, names: &Names, ts: &[Ty]) -> R<Signature> {
        let mut vars = Vec::new();
        let mut st = St::new(Some(&mut vars), Some(names));
        for &t in ts {
            self.show_collect(&mut st, false, t)?;
        }
        let mut types = Vec::new();
        for &t in ts {
            types.push(self.show_go(&mut st, t)?);
        }
        let mut constraints = HashMap::default();
        for (n, cls) in std::mem::take(&mut st.constrained) {
            let mut cs: Vec<_> = cls.iter().map(|&c| st.name(self, c, true)).collect();
            cs.sort();
            constraints.insert(n, cs);
        }
        let hidden = st.hidden;
        let mut params = Vec::new();
        let mut shared = false;
        for (role, name, k, _) in vars {
            if role != Role::Generalized {
                shared = true;
                continue;
            }
            params.push(Parameter {
                kind: self.show_kind(k)?,
                constraints: constraints.remove(&name).unwrap_or_default(),
                name,
            });
        }
        let note = if hidden {
            Some("型または制約を指す公開名がありません。公開エイリアスか import を追加してください")
        } else if shared {
            Some("共有中の変数が残っています。定義に型または行の注釈を補ってください")
        } else {
            None
        };
        Ok(Signature {
            types,
            params,
            note,
        })
    }

    /// 型 1 つを文字列にする(Diktor の `Show.show`)。
    /// 制約の付いた型変数があれば、制約の接頭辞を型の前に付ける。
    ///
    /// 途中でスタックが足りなくなったときは、[`Fail::Limit`] で失敗する。
    /// Diktor の `show` が `Stack_overflow` を投げ、`処理系の限度` の診断になるのと同じである。
    pub(crate) fn show(&mut self, t: Ty) -> R<String> {
        let (strs, ctx) = self.show_all(&[t], None).map_err(|_| Fail::Limit)?;
        Ok(format!("{ctx}{}", strs[0]))
    }

    /// 束縛と式の型を表示する。局所名に残った単一化変数は同じ宣言の中の使用箇所で共有する。
    /// 式だけを調べるときは、後で使うとは限らないので「未確定」と表示する。
    pub(crate) fn show_type(&mut self, t: Ty, binding: bool) -> R<String> {
        self.describe_type(t, binding).map(|(text, _)| text)
    }

    /// 表示した型と、そこに残った単一化変数を表示名とともに返す。
    pub(super) fn describe_type(&mut self, t: Ty, binding: bool) -> R<(String, FreeVars)> {
        if !self.type_details {
            return Ok((self.show(t)?, Vec::new()));
        }
        self.details(t, binding)
    }

    /// 表示用の変数名や制約を含まない、型注釈の候補を返す。
    pub(super) fn annotation_text(&mut self, t: Ty) -> Option<String> {
        let mut vars = Vec::new();
        let (mut texts, ctx) = self.show_all(&[t], Some(&mut vars)).ok()?;
        let mut text = texts.pop()?;
        if let Some(before) = text.strip_suffix("=> {} @ {}")
            && self.std_type_name("Unit")
        {
            text = format!("{before}=> Unit @ {{}}");
        }
        (vars.is_empty() && ctx.is_empty() && text.len() <= 256).then_some(text)
    }

    pub(super) fn details(&mut self, t: Ty, binding: bool) -> R<(String, FreeVars)> {
        let mut vars = Vec::new();
        let (strs, ctx) = self
            .show_all(&[t], Some(&mut vars))
            .map_err(|_| Fail::Limit)?;
        let mut result = format!("{ctx}{}", strs[0]);
        for (role, label) in [
            (Role::Generalized, "一般化"),
            (Role::Unresolved, if binding { "共有" } else { "未確定" }),
            (Role::Fixed, "固定"),
        ] {
            let mut names = Vec::new();
            for (r, n, k, _) in &vars {
                if *r == role {
                    names.push(format!("{n} ({})", self.show_kind(*k)?));
                }
            }
            if !names.is_empty() {
                result.push_str(&format!("  [{label} {}]", names.join(", ")));
            }
        }
        let free = vars
            .into_iter()
            .filter_map(|(r, n, k, id)| (r == Role::Unresolved).then_some((n, k, id)))
            .collect();
        Ok((result, free))
    }

    /// 2 つの型を `A と B` の形の 1 つの文字列にする(Diktor の `Show.show2`)。
    /// 制約の接頭辞は付けない。
    pub(crate) fn show2(&mut self, a: Ty, b: Ty) -> R<String> {
        let (strs, _) = self.show_all(&[a, b], None).map_err(|_| Fail::Limit)?;
        Ok(format!("{} と {}", strs[0], strs[1]))
    }

    /// 2 つの型を、型変数の名前を共有した 2 つの文字列にして返す(Diktor の `Show.show_pair`)。
    /// 制約の接頭辞は付けない。
    pub(crate) fn show_pair(&mut self, a: Ty, b: Ty) -> R<(String, String)> {
        let (mut strs, _) = self.show_all(&[a, b], None).map_err(|_| Fail::Limit)?;
        let y = strs.pop().unwrap_or_default();
        let x = strs.pop().unwrap_or_default();
        Ok((x, y))
    }
}
