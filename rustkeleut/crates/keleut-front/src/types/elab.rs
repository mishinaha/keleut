//! 型、パターン、式を精緻化(elaboration)する(Diktor の `elab.ml` の §11.1〜§11.27 に対応する)。
//!
//! 型の式、パターン、式の精緻化と、`handle` の検査を持つ。
//! 束縛と再帰群は `elab_bind` に、宣言は `decl` に置く。

use super::fx::HashSet;
use super::unify::type_msg;
use super::{
    Cell, DictInfo, Env, Fail, GRef, KView, Kind, Oid, R, Resolved, TVar, Tc, Ty, TyNode, UnitId,
    at, bug, guard, noimpl, terr,
};
use crate::ast::{
    BinOp, BraceElem, Clause, CtorArgPat, Exp, ExpKind, LetBinding, LongId, NodeId, NumSuffix,
    Number, Pat, PatKind, TypeExp, TypeExpKind, TypeParam,
};
use crate::pos::Span;
use std::rc::Rc;

/// `resume` を書けない理由を表す(Diktor の `no_resume` に対応する)。
#[derive(Clone, Copy, Debug)]
pub enum NoResume {
    NeverClause(Oid),
    Guard,
    ReturnClause,
    CancelClause,
}

/// 検査中の再帰群 1 つの記録(Diktor の `group_rec` に対応する)。
#[derive(Clone)]
pub struct GroupRec {
    pub(crate) g_pres: Vec<(Ty, NodeId)>,
    pub(crate) g_cur: Option<NodeId>,
    /// 再帰群の中の参照を、追加した順に並べたもの。
    pub(crate) g_refs: Vec<GroupRef>,
}

/// 再帰群の中の参照 1 つ。
/// 参照している式、その位置、参照した側の束縛、参照された束縛、辞書のキーと穴の組の並びを持つ。
pub(crate) type GroupRef = (
    NodeId,
    Span,
    Option<NodeId>,
    NodeId,
    Vec<((Oid, Oid), super::HoleId)>,
);

/// pub な宣言の注釈を検査するときの文脈(Diktor の `pub_scope` に対応する)。
/// module、単位、型パラメータの名前と、展開中の型エイリアスの名前を持つ。
#[derive(Clone)]
pub(crate) struct PubScope {
    ps_module: Option<String>,
    ps_unit: UnitId,
    ps_tparams: Vec<String>,
    ps_alias: Option<String>,
}

/// エフェクト行と、データの行(レコード型とヴァリアント型の行)を取り違えたときの診断の文言である。
const ROW_KINDS_DIFFER: &str = "エフェクト行とデータの行は別のカインドです";

pub(crate) fn row_kind_clash() -> String {
    format!("行の種類が合いません({ROW_KINDS_DIFFER}): ")
}

/// インスタンスの型パラメータのカインドの決まり方を述べる文である。
/// 注釈を書いたときの診断と、その型パラメータを行の位置に書いたときの診断が使う。
pub(crate) const INSTANCE_PARAM_KIND_NOTE: &str = "カインドは対象の型から決まります";

/// 1 個の型パラメータのリストに、同じ名前を 2 回書いていないことを検査する(Diktor の `check_dup_tparams`)。
///
/// 重複を受理すると、名前は後ろの束縛子を指し、前の束縛子を指す書き方がない。
/// 比べるのは名前だけで、制約、`[_]`、カインドの注釈が違っても重複である。
/// 位置は、2 回目の束縛子の名前にする。
/// 外側の宣言のリストとは比べない。内側のリストの名前は、外側の同じ名前を隠す。
pub(crate) fn check_dup_tparams(tparams: &[TypeParam]) -> R<()> {
    if tparams.len() < 2 {
        return Ok(());
    }
    let mut seen = HashSet::default();
    for tp in tparams {
        if !seen.insert(tp.name.as_str()) {
            return Err(Fail::TypeAt(
                tp.span,
                format!("型パラメータ {} が二重に宣言されています", tp.name),
            ));
        }
    }
    Ok(())
}

/// クラスパラメータのカインドの決まり方を述べる文を返す(Diktor の `class_param_kind_note`)。
pub(crate) fn class_param_kind_note(param: &TypeParam) -> String {
    format!(
        "クラスパラメータのカインドは、Type か、{}[_] と書いた型構成子です",
        param.name
    )
}

/// 二項演算子に対応する型クラスとメソッドの名前を返す(Diktor の `Prims.bin_op_sem` に対応する)。
/// `And` と `Or` には `None` を返す。
pub(crate) fn bin_op_sem(op: BinOp) -> Option<(&'static str, &'static str)> {
    use BinOp::*;
    match op {
        Add => Some(("Add", "add")),
        Sub => Some(("Sub", "sub")),
        Mul => Some(("Mul", "mul")),
        Div => Some(("Div", "div")),
        Rem => Some(("Rem", "rem")),
        Eq | Ne => Some(("Eq", "eq")),
        Lt => Some(("Ord", "lt")),
        Le => Some(("Ord", "le")),
        Gt => Some(("Ord", "gt")),
        Ge => Some(("Ord", "ge")),
        And | Or => None,
    }
}

/// ランタイムが実装を持つエフェクトの名前(Diktor の `Prims.runtime_effects` に対応する)。
const RUNTIME_EFFECTS: &[&str] = &["Console"];

/// プレリュードが宣言するエフェクトのうち、処理系が実装を持つ操作である(Diktor の `Prims.prelude_string_ops` に対応する)。
/// エフェクトの名前と操作の名前の組で、どの操作も型は `(String) => {}` でなければならない。
pub(crate) const PRELUDE_STRING_OPS: &[(&str, &str)] = &[("Console", "write"), ("Print", "print")];

/// Keleut にない数値型の名前(Diktor の `absent_numeric` に対応する)。
/// 未知の型の診断に、使える数値型の一覧を添えるために使う。
const ABSENT_NUMERIC: &[&str] = &[
    "Int8", "Int16", "UInt8", "UInt16", "UInt32", "UInt64", "Float32",
];

pub(crate) fn has_sub(sub: &str, s: &str) -> bool {
    s.contains(sub)
}

fn row_failure(msg: &str) -> bool {
    has_sub("行型ではありません", msg)
        || has_sub("スコープ付きの型", msg)
        || has_sub("ラベル ", msg)
        || has_sub("は注釈で固定された行変数", msg)
}

fn escape_failure(msg: &str) -> bool {
    has_sub("がスコープの外に漏れています", msg)
}

fn op_row_note(what: &str) -> String {
    format!(
        "({what}が求める関数の行は空 = 純粋です。操作の型の矢印は書いたとおりに読み、@ の省略は @ {{}} と読みます。エフェクトを起こす関数を通すなら、操作の型のその矢印に @ で行を書いてください。§9)"
    )
}

pub(crate) fn show_long_id(li: &LongId) -> String {
    li.0.join(".")
}

fn upper_initial(s: &str) -> bool {
    s.as_bytes().first().is_some_and(|c| c.is_ascii_uppercase())
}

fn lower_initial(s: &str) -> bool {
    s.as_bytes().first().is_some_and(|c| c.is_ascii_lowercase())
}

/// パターンがどの値にも一致するなら真を返す(Diktor の `irrefutable_pat` に対応する)。
pub(crate) fn irrefutable_pat(p: &Pat) -> bool {
    match &p.kind {
        PatKind::Var(_) | PatKind::Wildcard => true,
        PatKind::Annot(q, _) => irrefutable_pat(q),
        PatKind::Record(fields, rest) => {
            fields.iter().all(|(_, q)| irrefutable_pat(q))
                && rest.as_ref().is_none_or(|r| irrefutable_pat(r))
        }
        _ => false,
    }
}

/// パターンが束縛する名前を返す(Diktor の `pat_var_names` に対応する)。
pub(crate) fn pat_var_names(p: &Pat) -> Vec<String> {
    match &p.kind {
        PatKind::Var(x) => vec![x.clone()],
        PatKind::Annot(q, _) => pat_var_names(q),
        PatKind::Record(fs, tail) => {
            let mut v: Vec<String> = fs.iter().flat_map(|(_, q)| pat_var_names(q)).collect();
            if let Some(t) = tail {
                v.extend(pat_var_names(t));
            }
            v
        }
        PatKind::Ctor(_, args) => args.iter().flat_map(|a| pat_var_names(&a.pat)).collect(),
        PatKind::Variant(_, q) => pat_var_names(q),
        _ => Vec::new(),
    }
}

/// 式が構文上の値なら真を返す(Diktor の `is_value` に対応する)。
pub(crate) fn is_value(e: &Exp) -> bool {
    match &e.kind {
        ExpKind::Bool(_)
        | ExpKind::Number(_)
        | ExpKind::Text(_)
        | ExpKind::Ident(_)
        | ExpKind::Hole
        | ExpKind::Lambda(_)
        | ExpKind::RecordEmpty => true,
        ExpKind::Variant(_, v) => is_value(v),
        ExpKind::Construct(_, args) => args.iter().all(|a| is_value(&a.exp)),
        ExpKind::RecordExtend(r, _, v) => is_value(r) && is_value(v),
        ExpKind::RecordRestriction(r, _) => is_value(r),
        _ => false,
    }
}

/// 実引数の式が `_item` のフィールドだけを持つレコードなら、フィールドの個数を返す(Diktor の `args_arity` に対応する)。
/// それ以外の式には `None` を返す。
fn args_arity(e: &Exp) -> Option<usize> {
    let mut n = 0;
    let mut cur = e;
    loop {
        match &cur.kind {
            ExpKind::RecordEmpty => return Some(n),
            ExpKind::RecordExtend(rest, l, _) if l == "_item" => {
                n += 1;
                cur = rest;
            }
            _ => return None,
        }
    }
}

/// 束縛の最も外側の矢印に `@` を書いていれば真を返す(Diktor の `outer_eff_written` に対応する)。
/// 仮引数のない束縛では、型注釈が矢印でなければ真を、型注釈がなければ偽を返す。
pub(crate) fn outer_eff_written(b: &LetBinding) -> bool {
    match &b.params {
        Some(_) => b.eff.is_some(),
        None => match &b.ret {
            Some(t) => match &t.kind {
                TypeExpKind::Arrow(_, _, eff) => eff.is_some(),
                _ => true,
            },
            None => false,
        },
    }
}

impl Env {
    /// ローカルの束縛を追加した環境を返す(Diktor の `add_local` に対応する)。
    pub(crate) fn add_local(&self, x: &str, t: Ty) -> Env {
        let mut e = self.clone();
        e.values = e.values.add(Rc::from(x), t);
        e.tops = e.tops.remove(x);
        e
    }

    pub(crate) fn with_types(&self, rigids: &[(String, Ty, Cell)]) -> Env {
        let mut e = self.clone();
        for (n, t, _) in rigids {
            e.types = e.types.add(Rc::from(n.as_str()), *t);
        }
        e
    }
}

impl Tc {
    /// グローバルの束縛を追加した環境を返す(Diktor の `add_top` に対応する)。
    pub(crate) fn add_top(&mut self, env: &Env, x: &str, t: Ty, g: GRef) -> Env {
        self.top_types.insert(g.clone(), t);
        if self.d.in_prelude {
            self.prelude_grefs.insert(g.clone());
        }
        let mut e = env.clone();
        e.values = e.values.add(Rc::from(x), t);
        e.tops = e.tops.add(Rc::from(x), g);
        e
    }

    /// 警告を追加する(Diktor の `warn` に対応する)。
    pub(crate) fn warn(&mut self, msg: String) {
        self.warnings.push(msg);
    }

    // ---- 数値リテラル ----

    /// 数値リテラルの型を返す(Diktor の `number_ty` に対応する)。
    /// 接尾辞のないリテラルには、整数か小数かに応じた組み込みの制約を付けた、新しい型変数を返す。
    pub(crate) fn number_ty(&mut self, loc: Span, level: i32, n: &Number) -> R<Ty> {
        match n.suffix {
            Some(NumSuffix::Int(_) | NumSuffix::UInt(_)) if n.is_float => terr(format!(
                "数値リテラル {} は浮動小数の本体に整数接尾辞が付いています",
                n.show()
            )),
            Some(NumSuffix::Int(32)) => Ok(self.t_int32),
            Some(NumSuffix::Int(64)) => Ok(self.t_int64),
            Some(NumSuffix::Float(64)) => Ok(self.t_float64),
            Some(_) => terr(format!(
                "数値リテラル {} の接尾辞 {} はありません(接尾辞は i32、i64、f64 だけです)",
                n.show(),
                n.suffix_text
            )),
            None => {
                let v = self.new_var(level);
                let c = if n.is_float {
                    self.cls_fractional
                } else {
                    self.cls_integral
                };
                self.add_class(None, v, c)?;
                self.note_literal(loc, v, c);
                Ok(v)
            }
        }
    }

    /// 型が `Int32` か `Int64` に決まった式とパターンの数値リテラルが、その型の範囲に収まることを調べる(Diktor の `check_number_ranges` に対応する)。
    ///
    /// 式のリテラルとパターンのリテラルは 1 つの一覧に入っていて、推論した順で最初のものを報告する。
    /// 診断の文言は、式とパターンで分ける。
    pub(crate) fn check_number_ranges(&mut self) -> R<()> {
        let nums = std::mem::take(&mut self.ranged_numbers);
        for (in_pat, span, t, n) in nums {
            let t = self.repr(t);
            let i32o = self.intern("Int32");
            let i64o = self.intern("Int64");
            let fits = match self.node_ref(t) {
                TyNode::Con(c, args) if args.is_empty() && *c == i32o => {
                    Some(("Int32", super::exhaust::ocaml_int32_opt(&n.text).is_some()))
                }
                TyNode::Con(c, args) if args.is_empty() && *c == i64o => {
                    Some(("Int64", super::exhaust::ocaml_int64_opt(&n.text).is_some()))
                }
                _ => None,
            };
            if let Some((tyname, false)) = fits {
                let msg = if in_pat {
                    format!(
                        "数値リテラルのパターン {} は {tyname} の範囲を超えるので、どの値にも一致しません",
                        n.show()
                    )
                } else {
                    format!("数値リテラル {} は {tyname} の範囲を超えます", n.show())
                };
                return Err(Fail::TypeAt(span, msg));
            }
        }
        Ok(())
    }

    fn unbound_value(&mut self, env: &Env, name: &str, scoped: Option<Oid>) -> R<Ty> {
        match scoped {
            Some(_) => terr(format!("未束縛の変数: {name}")),
            None => {
                let o = self.intern(name);
                let qs: Vec<Oid> = self
                    .val_synonym_candidates(o)
                    .into_iter()
                    .filter(|q| {
                        // 修飾名がこの位置の環境にあれば、それが指す宣言の可視性で決める。
                        let v = match env.tops.get(&*self.name_of(*q)) {
                            Some(GRef::Decl(decl, _)) => self.d.decl_visibility.get(decl),
                            _ => self.d.value_visibility.get(q),
                        };
                        v.is_none_or(|v| v.vis_pub)
                    })
                    .collect();
                if qs.is_empty() {
                    terr(format!("未束縛の変数: {name}"))
                } else {
                    let names: Vec<String> = qs.iter().map(|q| self.display_of(*q)).collect();
                    terr(format!(
                        "未束縛の変数: {name}({} と修飾してください)",
                        names.join(" か ")
                    ))
                }
            }
        }
    }

    // ---- pub の純粋な行 ----

    pub(crate) fn new_pub_pure_row(&mut self) -> Ty {
        let e = self.row_empty;
        let r = self.new_cell(TVar::Link(e));
        self.pub_pure_cells.insert(r);
        self.tvar(r)
    }

    fn is_pub_pure_row(&self, eff: Ty) -> bool {
        let mut cur = eff;
        loop {
            match self.node_ref(cur) {
                TyNode::Var(r) if self.pub_pure_cells.contains(r) => return true,
                TyNode::Var(r) => match self.cell(*r) {
                    TVar::Link(t) => cur = *t,
                    _ => return false,
                },
                TyNode::RowExtend(_, _, rest) => cur = *rest,
                _ => return false,
            }
        }
    }

    fn closed_row_arg(&mut self, t: Ty) -> bool {
        let t = self.repr(t);
        match self.node(t) {
            TyNode::RowEmpty => true,
            TyNode::RowExtend(..) => {
                let (_, tail) = self.row_fields(t);
                self.is_row_empty(tail)
            }
            _ => false,
        }
    }

    pub(crate) fn has_closed_arrow(&mut self, ty: Ty) -> R<bool> {
        guard()?;
        let ty = self.repr(ty);
        Ok(match self.node(ty) {
            TyNode::Arrow(args, ret, eff) => {
                let (_, tail) = self.row_fields(eff);
                self.is_row_empty(tail)
                    || self.has_closed_arrow(args)?
                    || self.has_closed_arrow(ret)?
            }
            TyNode::Con(_, tys) => {
                for t in tys.iter() {
                    if self.closed_row_arg(*t) || self.has_closed_arrow(*t)? {
                        return Ok(true);
                    }
                }
                false
            }
            TyNode::App(f, a) => self.has_closed_arrow(f)? || self.has_closed_arrow(a)?,
            TyNode::Record(r) | TyNode::Variant(r) => self.has_closed_arrow(r)?,
            TyNode::RowExtend(_, f, rest) => {
                self.has_closed_arrow(f)? || self.has_closed_arrow(rest)?
            }
            TyNode::RowEmpty | TyNode::Var(_) => false,
        })
    }

    fn check_call_arity(&mut self, what: &str, arg: &Exp, params: Ty) -> R<()> {
        if let (Some(n), Some(m)) = (args_arity(arg), self.item_arity(params))
            && n != m
        {
            return terr(format!(
                "引数の個数が一致しません: {what} {m} 個の引数を取りますが、{n} 個を渡しています"
            ));
        }
        Ok(())
    }

    /// 矢印型のエフェクト行が閉じていれば、末尾に新しい行変数を付けて開く(Diktor の `open_closed_arrow` に対応する)。
    /// 付けた行変数は `opened_rows` に記録する。
    pub(crate) fn open_closed_arrow(&mut self, level: i32, ty: Ty) -> R<Ty> {
        let r = self.repr(ty);
        match self.node(r) {
            TyNode::Arrow(a, ret, e) => {
                let (_, tail) = self.row_fields(e);
                if self.repr_is_empty(tail) {
                    let v = self.new_eff_var(level);
                    if let Some(rv) = self.var_cell(v) {
                        self.opened_rows.push(rv);
                    }
                    let e2 = self.row_append(e, v)?;
                    Ok(self.arrow(a, ret, e2))
                } else {
                    Ok(ty)
                }
            }
            _ => Ok(ty),
        }
    }

    /// 矢印型 `ty` のエフェクト行の末尾が、`open_closed_arrow` の付けた行変数のまま決まっていなければ、空の行に決めて閉じ直す(Diktor の `reclose_opened_tail` に対応する)。
    /// レベルが `lvl` より低い行変数は閉じない。
    pub(crate) fn reclose_opened_tail(&mut self, lvl: i32, ty: Ty) -> R<()> {
        let ty = self.repr(ty);
        if let TyNode::Arrow(_, _, e) = self.node(ty) {
            let (_, tail) = self.row_fields(e);
            let tail = self.repr(tail);
            if let Some(r) = self.var_cell(tail)
                && let TVar::Unbound(i) = self.cell(r).clone()
                && i.vlevel >= lvl
            {
                // 一覧は宣言の中の適用の数だけ長くなるので、型ノードを作らずに後ろから調べる。
                // 求めるのは一致の有無だけなので、調べる順序は結果に影響しない。
                let mut found = false;
                for i in (0..self.opened_rows.len()).rev() {
                    let c = self.opened_rows[i];
                    if self.root_cell(c) == Some(r) {
                        found = true;
                        break;
                    }
                }
                if found {
                    let t = self.tvar(r);
                    let e = self.row_empty;
                    self.unify(t, e)?;
                }
            }
        }
        Ok(())
    }

    /// 期待型 `expected` が矢印型なら、`ty` の閉じたエフェクト行を開く(Diktor の `subsume_closed` に対応する)。
    pub(crate) fn subsume_closed(&mut self, level: i32, ty: Ty, expected: Ty) -> R<Ty> {
        let e = self.repr(expected);
        match self.node_ref(e) {
            TyNode::Arrow(..) => self.open_closed_arrow(level, ty),
            _ => Ok(ty),
        }
    }

    /// pub な値の束縛で、注釈の型と本体の型を単一化する(Diktor の `unify_pub_value_annot` に対応する)。
    /// エフェクト行が一致しなければ、pub な宣言はエフェクトを起こせないという型エラーにする。
    pub(crate) fn unify_pub_value_annot(
        &mut self,
        vty: Ty,
        body: Ty,
        other: &dyn Fn(String) -> Fail,
    ) -> R<()> {
        let ta = self.repr(vty);
        let tb = self.repr(body);
        match (self.node(ta), self.node(tb)) {
            (TyNode::Arrow(p1, r1, e1), TyNode::Arrow(p2, r2, e2)) => {
                let r = (|| {
                    self.check_arity(ta, tb, p1, p2)?;
                    self.unify(p1, p2)?;
                    self.unify(r1, r2)
                })();
                match r {
                    Err(Fail::Type(msg)) => return Err(other(msg)),
                    r => r?,
                }
                match self.unify(e1, e2) {
                    Err(Fail::Type(msg)) => terr(format!(
                        "pub な宣言はエフェクトを起こせません(@ を明示するか pub を外してください。元の報告: {msg})"
                    )),
                    r => r,
                }
            }
            _ => match self.unify(vty, body) {
                Err(Fail::Type(msg)) => Err(other(msg)),
                r => r,
            },
        }
    }

    // ---- pub の注釈 ----

    /// 注釈に書いた名前 `li` を、`sc` の位置の規則で引く。
    /// 本体を調べる型エイリアスがあればそれと、パラメータのカインドの並びを返す。
    ///
    /// `eff` は、`li` を書いた位置がエフェクト行の位置かどうかである。
    /// エフェクト行の位置では、型の精緻化と同じく [`Tc::find_row_alias`] で引く。
    /// それ以外の位置では、[`Tc::resolve_con`] だけで引く。
    /// 使う位置から見えない型エイリアスと、位置に合わない型エイリアス
    /// (エフェクト行の位置の `EffectRow` でないものと、ほかの位置の `EffectRow` のもの)の本体は調べない。
    fn pub_lookup(
        &mut self,
        sc: &PubScope,
        eff: bool,
        li: &LongId,
    ) -> (Option<(Oid, Rc<super::AliasInfo>)>, Vec<Kind>) {
        if li.0.len() == 1 && sc.ps_tparams.contains(&li.0[0]) {
            return (None, Vec::new());
        }
        let saved = self.d.current_module.clone();
        let saved_unit = self.d.current_unit;
        self.d.current_module = sc.ps_module.clone();
        self.d.current_unit = sc.ps_unit;
        let name = show_long_id(li);
        let o = self.intern(&name);
        let oid = self.resolve_con(o);
        let row = if eff {
            self.find_row_alias(&name)
        } else {
            None
        };
        let found = row.or_else(|| self.d.aliases.get(&oid).map(|info| (oid, info.clone())));
        let r = match found {
            Some((oid, info)) => {
                let kinds = info.al_kinds.clone();
                let fits = (info.al_kind.as_deref() == Some("EffectRow")) == eff;
                let visible = self.con_visible_here(oid) != Some(false);
                ((fits && visible).then_some((oid, info)), kinds)
            }
            None => {
                let mut kinds = Vec::new();
                let mut k = self.d.con_kinds.get(&oid).copied();
                while let Some(KView::Arrow(a, r)) = k.map(|k| self.kview(k)) {
                    kinds.push(a);
                    k = Some(r);
                }
                (None, kinds)
            }
        };
        self.d.current_module = saved;
        self.d.current_unit = saved_unit;
        r
    }

    /// 名前 `li` を `args` に適用した式から、`@` のない矢印を探す。
    /// 型引数を先に、型エイリアスの本体を後に調べる。
    /// 型引数の位置がエフェクト行の位置かどうかは、渡す先のパラメータのカインドで決まる。
    fn unwritten_applied(
        &mut self,
        visited: &mut HashSet<Oid>,
        sc: &PubScope,
        eff: bool,
        li: &LongId,
        args: &[TypeExp],
    ) -> R<Option<Option<String>>> {
        let (alias, kinds) = self.pub_lookup(sc, eff, li);
        for (i, a) in args.iter().enumerate() {
            let eff_arg = kinds
                .get(i)
                .is_some_and(|&k| self.kview(k) == KView::EffRow);
            let r = self.unwritten_effect(visited, sc, eff_arg, a)?;
            if r.is_some() {
                return Ok(r);
            }
        }
        let Some((oid, info)) = alias else {
            return Ok(None);
        };
        if args.len() != info.al_params.len() || !visited.insert(oid) {
            return Ok(None);
        }
        let sc2 = PubScope {
            ps_module: info.al_module.clone(),
            ps_unit: info.al_unit,
            ps_tparams: info.al_params.iter().map(|tp| tp.name.clone()).collect(),
            ps_alias: Some(self.display_of(oid)),
        };
        self.unwritten_effect(visited, &sc2, eff, &info.al_body)
    }

    /// エフェクト行の位置でないところに書いた型注釈の並び `ts` を先頭から順に調べ、`@` のない矢印を探す。
    fn unwritten_first(
        &mut self,
        visited: &mut HashSet<Oid>,
        sc: &PubScope,
        ts: &[TypeExp],
    ) -> R<Option<Option<String>>> {
        for t in ts {
            let r = self.unwritten_effect(visited, sc, false, t)?;
            if r.is_some() {
                return Ok(r);
            }
        }
        Ok(None)
    }

    /// 型注釈の中から `@` のない矢印を探す(Diktor の `unwritten_effect` に対応する)。
    /// 見つからなければ `Ok(None)` を返す。
    /// 型エイリアスの本体で見つけたときは、その型エイリアスの名前を添えて返す。
    ///
    /// `eff` は、`te` を書いた位置がエフェクト行の位置かどうかである。
    /// 矢印の `@` の右、エフェクト行の要素と `extends` の右、`EffectRow` のエイリアスの本体、
    /// `EffectRow` のパラメータへの型引数が、エフェクト行の位置である。
    /// エフェクト行の中の矢印も対象にする(LangSpec §15.2)。
    ///
    /// `visited` は、本体を調べ始めた型エイリアスの集合で、呼び出し元は空の集合を渡す。
    /// 1 つの型エイリアスの本体は 1 度だけ調べる。
    /// 調べた結果は使う位置によらず、`@` のない矢印が見つかればそこで検査が終わるので、2 度調べる必要はない。
    /// 再帰する型エイリアスでも、調べている途中の本体に戻らないので、検査は止まる。
    ///
    /// 型エイリアスの連鎖の長さだけ再帰が深くなるので、スタックの残りが足りなければ [`Fail::Limit`] で失敗する。
    pub(crate) fn unwritten_effect(
        &mut self,
        visited: &mut HashSet<Oid>,
        sc: &PubScope,
        eff: bool,
        te: &TypeExp,
    ) -> R<Option<Option<String>>> {
        guard()?;
        match &te.kind {
            TypeExpKind::Arrow(_, _, None) => Ok(Some(sc.ps_alias.clone())),
            TypeExpKind::Arrow(params, ret, Some(e)) => {
                let r = self.unwritten_first(visited, sc, params)?;
                if r.is_some() {
                    return Ok(r);
                }
                let r = self.unwritten_effect(visited, sc, false, ret)?;
                if r.is_some() {
                    return Ok(r);
                }
                self.unwritten_effect(visited, sc, true, e)
            }
            TypeExpKind::Ident(li) => self.unwritten_applied(visited, sc, eff, li, &[]),
            TypeExpKind::Apply(f, args) => match &f.kind {
                TypeExpKind::Ident(li) => self.unwritten_applied(visited, sc, eff, li, args),
                _ => {
                    let r = self.unwritten_effect(visited, sc, false, f)?;
                    if r.is_some() {
                        return Ok(r);
                    }
                    self.unwritten_first(visited, sc, args)
                }
            },
            TypeExpKind::BraceRow(elems, ext) => {
                for e in elems {
                    let r = match e {
                        BraceElem::Field(_, t) => self.unwritten_effect(visited, sc, false, t),
                        BraceElem::Label(li, ts) if eff => {
                            self.unwritten_applied(visited, sc, true, li, ts)
                        }
                        BraceElem::Label(_, ts) => self.unwritten_first(visited, sc, ts),
                    }?;
                    if r.is_some() {
                        return Ok(r);
                    }
                }
                match ext {
                    Some(t) => self.unwritten_effect(visited, sc, eff, t),
                    None => Ok(None),
                }
            }
            TypeExpKind::VariantCase(_, Some(t)) => self.unwritten_effect(visited, sc, false, t),
            TypeExpKind::Union(ts) => self.unwritten_first(visited, sc, ts),
            TypeExpKind::VariantCase(_, None) | TypeExpKind::Hole => Ok(None),
        }
    }

    pub(crate) fn pub_scope(&self, tparams: Vec<String>) -> PubScope {
        PubScope {
            ps_module: self.d.current_module.clone(),
            ps_unit: self.d.current_unit,
            ps_tparams: tparams,
            ps_alias: None,
        }
    }

    pub(crate) fn pub_tparams(env: &Env, tps: &[TypeParam]) -> Vec<String> {
        let mut v: Vec<String> = tps.iter().map(|tp| tp.name.clone()).collect();
        v.extend(env.types.keys().iter().map(|k| k.to_string()));
        v
    }

    pub(crate) fn pub_effect_error(what: &str, r: Option<Option<String>>) -> R<()> {
        match r {
            None => Ok(()),
            Some(None) => terr(format!(
                "{what}には完全な型注釈が必要です(注釈の中の矢印に @ がありません)"
            )),
            Some(Some(a)) => terr(format!(
                "{what}には完全な型注釈が必要です(型エイリアス {a} の本体の矢印に @ がありません)"
            )),
        }
    }

    /// pub な宣言に完全な型注釈があることを調べる(Diktor の `check_pub_annots` に対応する)。
    ///
    /// `eff` は、宣言自身の `@` の右のエフェクト行である。
    /// 宣言自身の `@` と、値の束縛の注釈の先頭の矢印の `@` は省略できるが、書いた行の中の矢印は調べる。
    pub(crate) fn check_pub_annots(
        &mut self,
        tparams: Vec<String>,
        params: Option<&[Pat]>,
        ret: Option<&TypeExp>,
        eff: Option<&TypeExp>,
    ) -> R<()> {
        let sc = self.pub_scope(tparams);
        let check = |tc: &mut Tc, eff: bool, t: &TypeExp| {
            let r = tc.unwritten_effect(&mut HashSet::default(), &sc, eff, t)?;
            Self::pub_effect_error("pub な宣言", r)
        };
        if let Some(ps) = params {
            for p in ps {
                match &p.kind {
                    PatKind::Annot(_, te) => check(self, false, te)?,
                    _ => {
                        return terr(
                            "pub な宣言には完全な型注釈が必要です(引数に型注釈がありません)",
                        );
                    }
                }
            }
        }
        let Some(te) = ret else {
            return terr("pub な宣言には完全な型注釈が必要です(返り値の型注釈がありません)");
        };
        match (params, &te.kind) {
            (None, TypeExpKind::Arrow(ps, r, e)) => {
                for t in ps.iter().chain(std::iter::once(&**r)) {
                    check(self, false, t)?;
                }
                if let Some(e) = e {
                    check(self, true, e)?;
                }
            }
            _ => check(self, false, te)?,
        }
        match eff {
            Some(e) => check(self, true, e),
            None => Ok(()),
        }
    }

    // ---- カインドのエラー ----

    /// カインドのノードが、代表までたどらなくても `Type` なら真を返す(Diktor の構造の一致 `KStar`)。
    fn kind_raw_is_star(&self, k: Kind) -> bool {
        matches!(self.kinds[k.0 as usize], super::KNode::Star)
    }

    /// 型の式を読んだ結果の型から求めるカインドを返す(Diktor の `syn_kind_of`)。
    ///
    /// 行変数で終わらない、空でない行は、エフェクト行である。
    /// 型の式として書ける行のうち、ラベルを並べた形になるのはエフェクト行だけだからである。
    /// レコード型とヴァリアント型の行は、型パラメータ、`Row` エイリアス、空の行 `{}` でしか書けない(LangSpec §3.2)。
    /// 空の行は、形からは種類が決まらないので、[`Tc::kind_of`] が返す閉じた行の定数のままにする。
    fn syn_kind_of(&mut self, ty: Ty) -> R<Kind> {
        let r = self.repr(ty);
        let k = self.kind_of(r)?;
        if matches!(self.node_ref(r), TyNode::RowExtend(..)) && self.kview(k) == KView::AnyRow {
            return Ok(self.k_eff_row);
        }
        Ok(k)
    }

    /// 行の位置に、行でない型パラメータ `n` を書いたときの診断を作る(Diktor の `not_row_param`)。
    ///
    /// `tv` は `n` の型、`k` はそのカインドで、`rk` はその位置に求める行のカインドである。
    /// `n` のカインドが `Type` なら、束縛子に書くカインドの注釈を案内する。
    /// クラスパラメータとインスタンスの型パラメータにはカインドの注釈を書けないので、
    /// 案内の代わりに、そのカインドの決まり方を述べる(`Env` の `kind_fixed`)。
    fn not_row_param(&mut self, env: &Env, n: &str, tv: Ty, k: Kind, rk: Kind) -> R<String> {
        let (pos, word) = match self.kview(rk) {
            KView::Row => ("データの行", "Row"),
            _ => ("エフェクト行", "EffectRow"),
        };
        let ks = self.show_kind(k)?;
        let fixed = env.kind_fixed.iter().find(|(t, _)| *t == tv);
        let tail = match (self.kview(k), fixed) {
            (KView::Star, Some((_, note))) => format!("({note})"),
            (KView::Star, None) => {
                format!("({pos}のパラメータは、束縛子に {n}: {word} と書いてください)")
            }
            _ => String::new(),
        };
        Ok(format!(
            "型パラメータ {n} のカインドは {ks} なので、{pos}の位置には書けません{tail}"
        ))
    }

    /// 値の型の位置のカインドの照合と、行の位置のカインドの照合が共通に使う診断である(Diktor の `kind_error`)。
    ///
    /// `kind` は、呼び出し元が型の式から求めたカインドである([`Tc::kind_of_exp`])。
    /// カインドがまだ決まっていない変数のときと、閉じた行の定数のときは、メッセージにカインドを添えない。
    /// 閉じた行の定数は、言語のカインドではないからである。
    pub(crate) fn kind_error<T>(&mut self, kind: Kind, what: &str, expected: &str, ty: Ty) -> R<T> {
        let annot = match self.kview(kind) {
            KView::Var(_) | KView::AnyRow => String::new(),
            _ => format!(" :: {}", self.show_kind(kind)?),
        };
        let s = self.show(ty)?;
        terr(format!(
            "{what}のカインドが {expected} ではありません: {s}{annot}"
        ))
    }

    /// 型の式から求めたカインド `kind` を `Type` と合わせる(Diktor の `check_value_kind`)。
    /// カインドがまだ決まっていない型パラメータは、この照合で `Type` に決まる。
    pub(crate) fn check_value_kind(&mut self, kind: Kind, what: &str, ty: Ty) -> R<()> {
        let s = self.k_star;
        if !self.same_kind(kind, s)? {
            return self.kind_error(kind, what, "Type", ty);
        }
        Ok(())
    }

    /// カインドの注釈のないエイリアスと `: Type` のエイリアスの本体のカインドが `Type` であることを調べる
    /// (Diktor の `check_alias_body_kind`)。
    ///
    /// `k` は、本体の型の式から求めたカインドである([`Tc::kind_of_exp`])。
    /// 本体が行なら、本体のカインドに合う注釈(`: EffectRow` か `: Row`)を案内する。
    /// 本体が型構成子のエイリアスと、本体がリージョンのエイリアスも、エラーにする。
    /// 型エイリアスの結果のカインドは、`Type`、`EffectRow`、`Row` のどれかだからである。
    /// カインドは合わせずに調べるだけなので、カインド変数を決めることはない。
    pub(crate) fn check_alias_body_kind(&mut self, name: &str, k: Kind, ty: Ty) -> R<()> {
        let note = match self.kview(k) {
            KView::EffRow => {
                " :: EffectRow(エフェクト行に名前を付けるには : EffectRow を付けてください)"
                    .to_string()
            }
            KView::Row => {
                " :: Row(データの行に名前を付けるには : Row を付けてください)".to_string()
            }
            KView::AnyRow => {
                "(行に名前を付けるには : EffectRow か : Row を付けてください)".to_string()
            }
            KView::Region => {
                " :: Region(リージョンに名前を付ける型エイリアスは書けません)".to_string()
            }
            KView::Arrow(..) => format!(
                " :: {}(型構成子に名前を付ける型エイリアスは書けません)",
                self.show_kind(k)?
            ),
            KView::Star | KView::Var(_) => return Ok(()),
        };
        let s = self.show(ty)?;
        terr(format!(
            "Type エイリアス {name} の本体のカインドが Type ではありません: {s}{note}"
        ))
    }

    // ---- カインドの注釈 ----

    /// カインドの注釈に書く 3 つの語を、カインドに読み替える(Diktor の `kind_of_word`)。
    ///
    /// `EffectRow` はエフェクト行の、`Row` はレコード型とヴァリアント型の行の、`Region` はリージョンのカインドである。
    pub(crate) fn kind_of_word(&self, w: &str) -> Option<Kind> {
        match w {
            "EffectRow" => Some(self.k_eff_row),
            "Row" => Some(self.k_row),
            "Region" => Some(self.k_region),
            _ => None,
        }
    }

    /// 型パラメータの制約の位置に書いた語の並びを返す(Diktor の `constraint_words`)。
    ///
    /// カインドの注釈の語は、1 語だけを書いたときにカインドとして読む([`Tc::kind_annot`])。
    /// 型クラスの制約と `+` で並べた形は、ここで型エラーにする。
    /// 制約の位置を読む関数は、どれもこの関数を通す。
    fn constraint_words<'a>(&self, tp: &'a TypeParam) -> R<&'a [LongId]> {
        if tp.classes.len() >= 2 {
            for li in &tp.classes {
                if let [w] = li.0.as_slice()
                    && self.kind_of_word(w).is_some()
                {
                    return terr(format!(
                        "型パラメータ {} のカインドの注釈 {w} は、型クラスの制約と + で並べて書けません(カインドの注釈は 1 語だけで書きます)",
                        tp.name
                    ));
                }
            }
        }
        Ok(&tp.classes)
    }

    /// 型パラメータの制約の位置が 1 語だけで、その語がカインドの注釈の語なら、そのカインドを返す(Diktor の `kind_annot`)。
    ///
    /// この 3 つの名前の型クラスは宣言できないので、型クラスの制約と紛れることはない。
    pub(crate) fn kind_annot(&self, tp: &TypeParam) -> R<Option<Kind>> {
        Ok(match self.constraint_words(tp)? {
            [LongId(c)] if c.len() == 1 => self.kind_of_word(&c[0]),
            _ => None,
        })
    }

    /// カインドの注釈を除いた、型クラスの制約の並びを返す(Diktor の `constraint_classes`)。
    pub(crate) fn constraint_classes<'a>(&self, tp: &'a TypeParam) -> R<&'a [LongId]> {
        Ok(match self.kind_annot(tp)? {
            Some(_) => &[],
            None => tp.classes.as_slice(),
        })
    }

    /// 書いた形だけで決まるカインドを返す(Diktor の `written_kind`)。
    ///
    /// 何も付けなければ `Type`、`F[_]` は型構成子、注釈があればそのカインドである。
    /// `[_]` と注釈の両方を書いた形は、型エラーにする。
    pub(crate) fn written_kind(&mut self, tp: &TypeParam) -> R<Kind> {
        match self.kind_annot(tp)? {
            Some(k) => {
                if tp.arity > 0 {
                    return terr(format!(
                        "型パラメータ {} に、[_] とカインドの注釈の両方は書けません",
                        tp.name
                    ));
                }
                Ok(k)
            }
            None => Ok(self.k_arrow(tp.arity)),
        }
    }

    /// 関数、メソッド、extern、ローカル関数の型パラメータのカインドを返す(Diktor の `fn_kind`)。
    ///
    /// 注釈か `[_]` があれば、書いた形で決まる。
    /// どちらもなければカインド変数にし、使われた位置から決める。
    /// カインド変数は、基底のカインドのどれかに決まり、型構成子のカインドには決まらない。
    pub(crate) fn fn_kind(&mut self, tp: &TypeParam) -> R<Kind> {
        if self.kind_annot(tp)?.is_some() || tp.arity > 0 {
            self.written_kind(tp)
        } else {
            Ok(self.new_kind_var())
        }
    }

    fn unknown_type(&self, n: &str, oid: Oid) -> String {
        let cands: Vec<Oid> = self
            .con_synonym_candidates(oid)
            .into_iter()
            .filter(|q| self.d.con_visibility.get(q).is_none_or(|v| v.vis_pub))
            .collect();
        if !cands.is_empty() {
            let names: Vec<String> = cands.iter().map(|q| self.display_of(*q)).collect();
            format!("未知の型: {n}({} と修飾してください)", names.join(" か "))
        } else if ABSENT_NUMERIC.contains(&n) {
            format!("未知の型: {n}(数値型は Int32、Int64、Float64 だけです)")
        } else {
            format!("未知の型: {n}")
        }
    }

    // ---- 型の式 ----

    fn ty_elab(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        outer: bool,
        t: &TypeExp,
    ) -> R<Ty> {
        guard()?;
        let r = self.ty_elab_inner(env, level, expanding, outer, t);
        at(t.meta.span, r)
    }

    fn con_ident(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        name: &str,
        short: Option<&str>,
    ) -> R<Ty> {
        let o = self.intern(name);
        let oid = self.resolve_con(o);
        self.check_con_visible(oid)?;
        if let Some(info) = self.d.aliases.get(&oid).cloned() {
            return self.expand_alias(env, level, expanding, &info, &[]);
        }
        if let Some(k) = self.d.con_kinds.get(&oid).copied() {
            if self.kind_raw_is_star(k) {
                Ok(self.con0(oid))
            } else {
                terr(format!("型構成子 {name} には型引数が必要です"))
            }
        } else {
            match short {
                Some(n) => terr(self.unknown_type(n, oid)),
                None => terr(format!("未知の型: {name}")),
            }
        }
    }

    fn ty_elab_inner(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        outer: bool,
        t: &TypeExp,
    ) -> R<Ty> {
        match &t.kind {
            TypeExpKind::Ident(li) if li.0.len() == 1 => {
                let n = &li.0[0];
                match env.types.get(n.as_str()) {
                    Some(t) => Ok(*t),
                    None => self.con_ident(env, level, expanding, n, Some(n)),
                }
            }
            TypeExpKind::Ident(li) => {
                self.con_ident(env, level, expanding, &show_long_id(li), None)
            }
            TypeExpKind::Apply(head, args) => match &head.kind {
                TypeExpKind::Ident(LongId(comps)) if comps.len() > 1 => {
                    let name = comps.join(".");
                    let o = self.intern(&name);
                    let oid = self.resolve_con(o);
                    self.check_con_visible(oid)?;
                    if let Some(info) = self.d.aliases.get(&oid).cloned() {
                        return self.expand_alias(env, level, expanding, &info, args);
                    }
                    if self.d.con_kinds.contains_key(&oid) {
                        let k = self.con_kind(oid, args.len());
                        if self.kind_arity(k)? != args.len() {
                            terr(format!("型構成子 {name} の引数の個数が不正です"))
                        } else {
                            let a = self.con_args(env, level, expanding, &name, k, args)?;
                            Ok(self.con(oid, a))
                        }
                    } else {
                        terr(format!("未知の型: {name}"))
                    }
                }
                TypeExpKind::Ident(LongId(comps)) if comps.len() == 1 => {
                    let n = &comps[0];
                    match env.types.get(n.as_str()).copied() {
                        Some(t0) => {
                            // 適用される側の型パラメータは、束縛子に [_] を書いたものでなければならない。
                            // [_] を書かない型パラメータのカインドは、型構成子のカインドにならないからである。
                            // 型引数を読む前に調べる。
                            let r0 = self.repr(t0);
                            if let Some(c0) = self.var_cell(r0) {
                                let vk = self.var_info_of(c0)?.vkind;
                                if !matches!(self.kview(vk), KView::Arrow(..)) {
                                    return terr(format!(
                                        "型パラメータ {n} に型引数は付けられません(型構成子のパラメータは、束縛子に {n}[{}] と書いてください)",
                                        vec!["_"; args.len()].join(", ")
                                    ));
                                }
                            }
                            for a in args {
                                check_no_hole(a)?;
                            }
                            let mut acc = t0;
                            for a in args {
                                let at_ = self.ty_elab(env, level, expanding, false, a)?;
                                let acc2 = self.tapp(acc, at_);
                                self.kind_of(acc2)?;
                                let ka = self.kind_of(acc)?;
                                if let KView::Arrow(d, _) = self.kview(ka) {
                                    let kat = self.kind_of_exp(env, a, at_)?;
                                    if !self.same_kind(d, kat)? {
                                        let m = self.arg_kind_mismatch(d, kat, at_)?;
                                        return terr(format!(
                                            "型引数のカインドが一致しません: {m}"
                                        ));
                                    }
                                }
                                acc = acc2;
                            }
                            Ok(acc)
                        }
                        None => {
                            let o = self.intern(n);
                            let oid = self.resolve_con(o);
                            self.check_con_visible(oid)?;
                            if let Some(info) = self.d.aliases.get(&oid).cloned() {
                                return self.expand_alias(env, level, expanding, &info, args);
                            }
                            if self.d.con_kinds.contains_key(&oid) {
                                let k = self.con_kind(oid, args.len());
                                let expected = self.kind_arity(k)?;
                                if expected != args.len() {
                                    terr(format!(
                                        "型構成子 {n} の引数は {expected} 個必要です({} 個与えられました)",
                                        args.len()
                                    ))
                                } else {
                                    let a = self.con_args(env, level, expanding, n, k, args)?;
                                    Ok(self.con(oid, a))
                                }
                            } else {
                                terr(self.unknown_type(n, oid))
                            }
                        }
                    }
                }
                _ => terr("型適用の先頭は型名でなければなりません"),
            },
            TypeExpKind::Arrow(params, ret, eff_opt) => {
                let mut param_tys = Vec::new();
                for p in params {
                    param_tys.push(self.value_type(env, level, expanding, "矢印の引数の型", p)?);
                }
                let eff = match eff_opt {
                    Some(e) => {
                        let rk = self.k_eff_row;
                        self.eff_elab(rk, env, level, expanding, e)?
                    }
                    None => {
                        if outer {
                            self.new_eff_var(level)
                        } else {
                            self.row_empty
                        }
                    }
                };
                let rt = self.value_type(env, level, expanding, "矢印の返り値の型", ret)?;
                let row = self.closed_item_row(&param_tys);
                let p = self.record(row);
                Ok(self.arrow(p, rt, eff))
            }
            TypeExpKind::BraceRow(elems, ext) => {
                // エフェクトラベルを含む波括弧は、エフェクト行を書いたもので、レコード型にならない。
                // extends の右を型として読むと、そこに書いたエフェクト行の型パラメータに、
                // 行の種類が合わないという診断が先に出る。
                // そこで、extends の右をエフェクト行として読み、その中の誤りを先に報告してから、型エラーにする。
                if elems.iter().any(|e| matches!(e, BraceElem::Label(..))) {
                    if let Some(e) = ext {
                        let rk = self.k_eff_row;
                        self.row_elab(rk, env, level, expanding, e)?;
                    }
                    return terr("エフェクトラベルはこの位置(レコード型)では使えません");
                }
                let tail = match ext {
                    None => self.row_empty,
                    Some(e) => {
                        // 名前の解決と可視性の誤りを先に報告するので、型を読んだ後で調べる。
                        let tt = self.ty_elab(env, level, expanding, false, e)?;
                        if self.is_row_alias(env, e) {
                            return terr("extends の右に EffectRow の型エイリアスは書けません");
                        }
                        let r = self.repr(tt);
                        match self.node(r) {
                            TyNode::Record(row) => row,
                            _ => {
                                let k = self.kind_of_exp(env, e, r)?;
                                let kr = self.k_row;
                                if self.same_kind(k, kr)? {
                                    r
                                } else {
                                    return self.data_row_mismatch(
                                        env,
                                        e,
                                        r,
                                        k,
                                        "extends の右は行かレコード型でなければなりません"
                                            .to_string(),
                                    );
                                }
                            }
                        }
                    }
                };
                let mut acc = tail;
                for elem in elems.iter().rev() {
                    match elem {
                        BraceElem::Field(l, ft) => {
                            let what = if l == "_item" {
                                "タプルの要素の型".to_string()
                            } else {
                                format!("レコードのフィールド {l} の型")
                            };
                            let fty = self.value_type(env, level, expanding, &what, ft)?;
                            let lo = self.intern(l);
                            acc = self.extend(lo, fty, acc);
                        }
                        BraceElem::Label(..) => {
                            return terr("エフェクトラベルはこの位置(レコード型)では使えません");
                        }
                    }
                }
                Ok(self.record(acc))
            }
            TypeExpKind::VariantCase(s, payload) => {
                let pty = match payload {
                    None => self.t_unit,
                    Some(p) => self.value_type(
                        env,
                        level,
                        expanding,
                        &format!("ヴァリアント #{s} のペイロードの型"),
                        p,
                    )?,
                };
                let l = self.intern(s);
                let e = self.row_empty;
                let row = self.extend(l, pty, e);
                Ok(self.variant(row))
            }
            TypeExpKind::Union(ts) => {
                let n = ts.len();
                let mut rows = Vec::new();
                for (i, te) in ts.iter().enumerate() {
                    let is_last = i == n - 1;
                    let row = match &te.kind {
                        TypeExpKind::VariantCase(s, payload) => {
                            let pty = match payload {
                                None => self.t_unit,
                                Some(p) => self.value_type(
                                    env,
                                    level,
                                    expanding,
                                    &format!("ヴァリアント #{s} のペイロードの型"),
                                    p,
                                )?,
                            };
                            let l = self.intern(s);
                            let e = self.row_empty;
                            self.extend(l, pty, e)
                        }
                        _ => {
                            let tt = self.ty_elab(env, level, expanding, false, te)?;
                            if self.is_row_alias(env, te) {
                                return terr(
                                    "ヴァリアント型の要素に EffectRow の型エイリアスは書けません",
                                );
                            }
                            let r = self.repr(tt);
                            match self.node(r) {
                                TyNode::Variant(row) => {
                                    let (_, tail) = self.row_fields(row);
                                    if !is_last && !self.repr_is_empty(tail) {
                                        return terr(
                                            "ヴァリアント型の途中の要素は閉じていなければなりません",
                                        );
                                    }
                                    row
                                }
                                _ => {
                                    let k = self.kind_of_exp(env, te, r)?;
                                    let kr = self.k_row;
                                    if self.same_kind(k, kr)? {
                                        if is_last {
                                            r
                                        } else {
                                            return terr(
                                                "ヴァリアント型の途中に行変数は置けません",
                                            );
                                        }
                                    } else {
                                        let s = self.show(r)?;
                                        return self.data_row_mismatch(
                                            env,
                                            te,
                                            r,
                                            k,
                                            format!("ヴァリアント型の要素になれない型です: {s}"),
                                        );
                                    }
                                }
                            }
                        }
                    };
                    rows.push(row);
                }
                let mut acc: Option<Ty> = None;
                for r in rows.into_iter().rev() {
                    acc = Some(match acc {
                        None => r,
                        Some(rest) => self.row_append(r, rest)?,
                    });
                }
                let row = acc.unwrap_or(self.row_empty);
                Ok(self.variant(row))
            }
            TypeExpKind::Hole => {
                terr("_ はこの位置では使えません(インスタンスの対象の型の List[_] 専用)")
            }
        }
    }

    fn value_type(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        what: &str,
        t: &TypeExp,
    ) -> R<Ty> {
        let ty = self.ty_elab(env, level, expanding, false, t)?;
        let r = (|| {
            let k = self.kind_of_exp(env, t, ty)?;
            self.check_value_kind(k, what, ty)
        })();
        at(t.meta.span, r)?;
        Ok(ty)
    }

    /// 型引数を、宣言されたパラメータのカインドに合わせて読む(Diktor の `elab_con_args`)。
    ///
    /// 読み終えたらカインドを合わせる。
    /// newtype と型エイリアスのパラメータのカインドは、登録の時点で決まっているので、
    /// どちらで読むかの判定に、まだ決まっていないカインド変数は来ない。
    /// 関数の型パラメータのように、カインドがまだ決まっていない型引数は、この照合でパラメータのカインドに決まる。
    /// 呼び出し元が引数の個数を先に調べるので、`k` の矢印は `args` の個数だけある。
    fn con_args(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        cname: &str,
        k: Kind,
        args: &[TypeExp],
    ) -> R<Vec<Ty>> {
        let mut out = Vec::new();
        let mut k = k;
        for (i, a) in args.iter().enumerate() {
            let (pk, kr) = match self.kview(k) {
                KView::Arrow(a2, r) => (a2, r),
                _ => {
                    return bug(format!(
                        "elab_con_args: {cname} の引数がカインドの矢印より多い"
                    ));
                }
            };
            check_no_hole(a)?;
            let (t, ak) = self.arg_elab(env, level, expanding, pk, a)?;
            if !self.same_kind(pk, ak)? {
                let m = self.arg_kind_mismatch(pk, ak, t)?;
                return terr(format!(
                    "型構成子 {cname} の第{}引数のカインドが一致しません: {m}",
                    i + 1
                ));
            }
            out.push(t);
            k = kr;
        }
        Ok(out)
    }

    /// レコード型の `extends` の右とヴァリアント型の末尾に書いた式 `t` が、データの行にならなかったときの診断を返す
    /// (Diktor の `data_row_mismatch`)。
    ///
    /// `ty` は `t` を読んだ結果の型、`k` はそのカインドである。
    /// エフェクト行なら、行の種類が合わないと報告する。
    /// 式が型パラメータの名前だけなら、書いた名前で報告し、行でない型パラメータには注釈を案内する
    /// (行の位置を読む [`Tc::row_elab`] の診断と同じ文言)。
    /// どちらでもなければ、位置ごとの文言 `otherwise` で報告する。
    fn data_row_mismatch<T>(
        &mut self,
        env: &Env,
        t: &TypeExp,
        ty: Ty,
        k: Kind,
        otherwise: String,
    ) -> R<T> {
        let ke = self.k_eff_row;
        let is_eff = self.kind_fits(k, ke)?;
        match &t.kind {
            TypeExpKind::Ident(LongId(c)) if c.len() == 1 && env.types.contains(c[0].as_str()) => {
                let n = &c[0];
                if is_eff {
                    terr(format!("{}{n}", row_kind_clash()))
                } else {
                    let tv = *env.types.get(n.as_str()).expect("型パラメータ");
                    let kr = self.k_row;
                    let m = self.not_row_param(env, n, tv, k, kr)?;
                    terr(m)
                }
            }
            _ => {
                if is_eff {
                    let s = self.show(ty)?;
                    terr(format!("{}{s}", row_kind_clash()))
                } else {
                    terr(otherwise)
                }
            }
        }
    }

    /// 型引数 `a` を、渡す先のパラメータのカインド `pk` に合わせて読み、読んだ結果と、そのカインドを返す(Diktor の `elab_arg`)。
    ///
    /// `pk` が `EffectRow` か `Row` なら、その行のカインドを求める位置として [`Tc::row_elab`] で読む。
    /// それ以外なら型として読み、カインドを式から求める([`Tc::kind_of_exp`])。
    /// 返したカインドは、呼び出し元が [`Tc::same_kind`] で `pk` と合わせる。
    /// 行の位置を [`Tc::eff_elab`] でなく [`Tc::row_elab`] で読むのは、読んだ結果が行にならなかったことを、
    /// 呼び出し元が型構成子名と引数の位置を添えて報告するからである。
    fn arg_elab(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        pk: Kind,
        a: &TypeExp,
    ) -> R<(Ty, Kind)> {
        match self.kview(pk) {
            KView::EffRow | KView::Row => self.row_elab(pk, env, level, expanding, a),
            _ => {
                let t = self.ty_elab(env, level, expanding, false, a)?;
                let k = self.kind_of_exp(env, a, t)?;
                Ok((t, k))
            }
        }
    }

    /// 型引数の照合が失敗したときの診断の後半を作る(Diktor の `arg_kind_mismatch`)。
    ///
    /// `pk` は期待したカインド、`k` は型引数 `t` のカインドである。
    /// 照合が失敗したときに、型引数のカインドがまだ決まっていないのは、
    /// 型構成子を取るパラメータに、`[_]` を書かない型パラメータを渡したときだけである。
    /// 閉じた行の定数は、行とだけ述べる。
    fn arg_kind_mismatch(&mut self, pk: Kind, k: Kind, t: Ty) -> R<String> {
        let tail = match self.kview(k) {
            KView::Var(_) => {
                " は型構成子になりません(束縛子に [_] を書いていない型パラメータです)".to_string()
            }
            KView::AnyRow => " は行です".to_string(),
            _ => format!(" は {} です", self.show_kind(k)?),
        };
        let s = self.show(t)?;
        let p = self.show_kind(pk)?;
        Ok(format!("{p} を期待しましたが {s}{tail}"))
    }

    fn find_row_alias(&mut self, n: &str) -> Option<(Oid, Rc<super::AliasInfo>)> {
        let c = self.intern(n);
        let g = self.resolve_con_global(c);
        let l = self.resolve_con(c);
        for oid in [l, g] {
            if let Some(info) = self.d.aliases.get(&oid)
                && info.al_kind.as_deref() == Some("EffectRow")
            {
                return Some((oid, info.clone()));
            }
        }
        None
    }

    fn find_alias(&mut self, n: &str) -> R<Option<Rc<super::AliasInfo>>> {
        let c = self.intern(n);
        let found = match self.find_row_alias(n) {
            Some(r) => Some(r),
            None => {
                let ru = self.resolve_unit(c);
                if self.d.effects.contains_key(&ru) {
                    None
                } else {
                    let g = self.resolve_con_global(c);
                    let l = self.resolve_con(c);
                    let mut r = None;
                    for oid in [l, g] {
                        if let Some(info) = self.d.aliases.get(&oid) {
                            r = Some((oid, info.clone()));
                            break;
                        }
                    }
                    r
                }
            }
        };
        match found {
            Some((oid, info)) => {
                if info.al_kind.as_deref() == Some("EffectRow") {
                    self.check_con_visible(oid)?;
                }
                Ok(Some(info))
            }
            None => Ok(None),
        }
    }

    /// 型の位置に書いた式の先頭が、`EffectRow` エイリアスの名前であるかどうかを返す(Diktor の `is_row_alias` に対応する)。
    ///
    /// ヴァリアント型の要素と、レコード型の `extends` の右には、エフェクト行のエイリアスを書けない(LangSpec §3.3)。
    /// 展開した型からはどちらの行かを区別できないので、書かれた名前の宣言で判定する。
    /// 名前は、型の位置の名前と同じ規則([`Tc::resolve_con`])だけで引く。
    /// [`Tc::find_row_alias`] はグローバルな名前を引き直すので、
    /// モジュールの中の型と同じ名前の `EffectRow` エイリアスがトップレベルにあると、取り違える。
    fn is_row_alias(&mut self, env: &Env, t: &TypeExp) -> bool {
        self.alias_of_exp(env, t)
            .is_some_and(|i| i.al_kind.as_deref() == Some("EffectRow"))
    }

    /// 型の位置に書いた式の先頭が、`Row` エイリアスの名前であるかどうかを返す(Diktor の `is_data_row_alias`)。
    fn is_data_row_alias(&mut self, env: &Env, t: &TypeExp) -> bool {
        self.alias_of_exp(env, t)
            .is_some_and(|i| i.al_kind.as_deref() == Some("Row"))
    }

    /// データの行の位置に書いた、型パラメータでない名前 `n`(`t` は、その名前か、その適用)が、
    /// エフェクト行を作る名前であるかどうかを返す(Diktor の `names_effect_row`)。
    ///
    /// `EffectRow` エイリアスと、エフェクト名がそれである。
    /// 名前は型の位置と同じ規則([`Tc::resolve_con`])で引くので、モジュールの中の型とエイリアスは、
    /// 同じ名前のトップレベルの `EffectRow` エイリアスと標準環境のエフェクトを隠す。
    fn names_effect_row(&mut self, env: &Env, t: &TypeExp, n: &str) -> bool {
        match self.alias_of_exp(env, t) {
            Some(info) => info.al_kind.as_deref() == Some("EffectRow"),
            None => {
                let o = self.intern(n);
                let rc = self.resolve_con(o);
                !self.d.con_kinds.contains_key(&rc) && {
                    let o = self.intern(n);
                    let ru = self.resolve_unit(o);
                    self.d.effects.contains_key(&ru)
                }
            }
        }
    }

    /// 型の位置に書いた式の先頭がエイリアスの名前なら、そのエイリアスを返す(Diktor の `alias_of_exp`)。
    ///
    /// 名前は、型の位置と同じ順で引く。型パラメータが先で、次が [`Tc::resolve_con`] で解決した名前である。
    fn alias_of_exp(&mut self, env: &Env, t: &TypeExp) -> Option<Rc<super::AliasInfo>> {
        let li = match &t.kind {
            TypeExpKind::Ident(li) => li,
            TypeExpKind::Apply(head, _) => match &head.kind {
                TypeExpKind::Ident(li) => li,
                _ => return None,
            },
            _ => return None,
        };
        let n = show_long_id(li);
        if env.types.contains(n.as_str()) {
            return None;
        }
        let o = self.intern(&n);
        let o = self.resolve_con(o);
        self.d.aliases.get(&o).cloned()
    }

    /// 型の式 `t` を読んだ結果 `ty` のカインドを返す(Diktor の `kind_of_exp`)。
    ///
    /// 式の先頭が `EffectRow` エイリアスか `Row` エイリアスなら、そのエイリアスの結果のカインドである。
    /// エイリアスを展開した結果が空の行でも、エイリアスの宣言から行の種類が決まる。
    /// そのため、空の行に展開される `Row` エイリアスをエフェクト行の位置に書いた形も、
    /// 空の行に展開される `EffectRow` エイリアスをデータの行の位置に書いた形も、カインドの不一致になる。
    /// それ以外の式のカインドは、読んだ結果の型から求める([`Tc::syn_kind_of`])。
    pub(crate) fn kind_of_exp(&mut self, env: &Env, t: &TypeExp, ty: Ty) -> R<Kind> {
        match self
            .alias_of_exp(env, t)
            .as_ref()
            .and_then(|i| i.al_kind.as_deref())
        {
            Some("EffectRow") => Ok(self.k_eff_row),
            Some("Row") => Ok(self.k_row),
            _ => self.syn_kind_of(ty),
        }
    }

    fn unknown_effect(&mut self, n: &str) -> String {
        let o = self.intern(n);
        let rc = self.resolve_con(o);
        if self.d.con_kinds.contains_key(&rc) {
            return format!("型 {n} はエフェクトではありません(ここにはエフェクト行が必要です)");
        }
        let o2 = self.intern(n);
        let cands: Vec<Oid> = self
            .con_synonym_candidates(o2)
            .into_iter()
            .filter(|q| {
                self.d.con_visibility.get(q).is_none_or(|v| v.vis_pub)
                    && self
                        .d
                        .aliases
                        .get(q)
                        .is_some_and(|i| i.al_kind.as_deref() == Some("EffectRow"))
            })
            .collect();
        if cands.is_empty() {
            format!("未知のエフェクト: {n}")
        } else {
            let names: Vec<String> = cands.iter().map(|q| self.display_of(*q)).collect();
            format!(
                "未知のエフェクト: {n}({} と修飾してください)",
                names.join(" か ")
            )
        }
    }

    fn row_closed(&mut self, r: Ty) -> bool {
        let (_, tail) = self.row_fields(r);
        self.is_row_empty(tail)
    }

    fn splice_row(&mut self, alias_name: &str, expanded: Ty, acc: Ty) -> R<Ty> {
        let (fs, tail) = self.row_fields(expanded);
        let base = if self.is_row_empty(tail) {
            acc
        } else if self.row_closed(acc) {
            self.row_append(acc, tail)?
        } else {
            return terr(format!(
                "エイリアス {alias_name} は開いた行に展開されるので、extends や別の開いた行と同じ行には置けません(行変数は 1 つまで)"
            ));
        };
        let mut r = base;
        for (l, a) in fs.into_iter().rev() {
            r = self.extend(l, a, r);
        }
        Ok(r)
    }

    fn expand_alias(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        info: &super::AliasInfo,
        args: &[TypeExp],
    ) -> R<Ty> {
        if expanding.contains(&info.al_name) {
            return terr(format!(
                "型エイリアス {} が再帰しています(エイリアスは非再帰)",
                self.display_of(info.al_name)
            ));
        }
        if args.len() != info.al_params.len() {
            return terr(format!(
                "型エイリアス {} の引数は {} 個必要です({} 個与えられました。部分適用は禁止)",
                self.display_of(info.al_name),
                info.al_params.len(),
                args.len()
            ));
        }
        if info.al_kinds.len() != info.al_params.len() {
            return bug(format!(
                "expand_alias: {} の al_kinds の長さが al_params と違います",
                self.display_of(info.al_name)
            ));
        }
        let mut arg_tys = Vec::new();
        for (a, &pk) in args.iter().zip(info.al_kinds.iter()) {
            check_no_hole(a)?;
            let (t, ak) = self.arg_elab(env, level, expanding, pk, a)?;
            if !self.same_kind(pk, ak)? {
                let m = self.arg_kind_mismatch(pk, ak, t)?;
                return terr(format!(
                    "型エイリアス {} の型引数のカインドが一致しません: {m}",
                    self.display_of(info.al_name)
                ));
            }
            arg_tys.push(t);
        }
        let mut types = super::pmap::PMap::new();
        for (tp, t) in info.al_params.iter().zip(arg_tys) {
            types = types.add(Rc::from(tp.name.as_str()), t);
        }
        let mut env2 = env.clone();
        env2.types = types;
        let mut exp2 = vec![info.al_name];
        exp2.extend_from_slice(expanding);
        let saved = self.d.current_module.clone();
        let saved_unit = self.d.current_unit;
        self.d.current_module = info.al_module.clone();
        self.d.current_unit = info.al_unit;
        let r = match info.al_kind.as_deref() {
            Some("EffectRow") => {
                let rk = self.k_eff_row;
                self.eff_elab(rk, &env2, level, &exp2, &info.al_body)
            }
            Some("Row") => self.row_alias_body(&env2, level, &exp2, &info.al_body),
            _ => self.ty_elab(&env2, level, &exp2, false, &info.al_body),
        };
        self.d.current_module = saved;
        self.d.current_unit = saved_unit;
        r
    }

    /// `Row` エイリアスの右辺を読む(Diktor の `elab_row_alias_body`)。
    ///
    /// 右辺に書けるのは、`Row` の型パラメータ、`Row` エイリアスの使用、空の行 `{}` である(LangSpec §3.3)。
    /// `{}` は空の行として読み、ほかの形は型として読む。
    /// 読んだ結果のカインドが `Row` であることは、宣言を検査するときに調べる。
    fn row_alias_body(&mut self, env: &Env, level: i32, expanding: &[Oid], t: &TypeExp) -> R<Ty> {
        match &t.kind {
            TypeExpKind::BraceRow(elems, None) if elems.is_empty() => Ok(self.row_empty),
            _ => self.ty_elab(env, level, expanding, false, t),
        }
    }

    /// 行の位置に書いた型の式を読み、読んだ結果のカインドを `rk` と照合する(Diktor の `elab_eff`)。
    ///
    /// `rk` は、この位置に求める行のカインドである。
    /// 照合は、変数を書き換えずに調べる。まだ決まっていないカインドは、合わないものとして扱う。
    /// 診断の名詞句は、`rk` が `Row` なら「データの行の位置の型」、それ以外は「エフェクト位置の型」である。
    fn eff_elab(
        &mut self,
        rk: Kind,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        t: &TypeExp,
    ) -> R<Ty> {
        guard()?;
        let (ty, k) = self.row_elab(rk, env, level, expanding, t)?;
        let r = (|| {
            let fits = match self.kview(k) {
                KView::Var(_) => false,
                _ => self.kind_fits(k, rk)?,
            };
            if !fits {
                let what = if self.kview(rk) == KView::Row {
                    "データの行の位置の型"
                } else {
                    "エフェクト位置の型"
                };
                let expected = self.show_kind(rk)?;
                return self.kind_error(k, what, &expected, ty);
            }
            Ok(())
        })();
        at(t.meta.span, r)?;
        Ok(ty)
    }

    /// エフェクトのラベル `n`(解決した名前は `e`)の引数を読む(Diktor の `elab_label_arg` に対応する)。
    ///
    /// 引数を取るのは `Heap` だけで、カインドが `Region` の型を 1 個取る(LangSpec §13.1、§14.1)。
    /// `Region` の型は、`run` のリージョン変数か、`Region` の型パラメータである。
    /// カインドの注釈のない型パラメータを書くと、この照合がそのカインドを `Region` に決める。
    fn eff_label_arg(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        n: &str,
        e: Oid,
        args: &[TypeExp],
    ) -> R<Ty> {
        match args {
            [a] if e == self.eff_heap => {
                let ty = self.ty_elab(env, level, expanding, false, a)?;
                let r = (|| {
                    let k = self.kind_of_exp(env, a, ty)?;
                    let kr = self.k_region;
                    if !self.same_kind(k, kr)? {
                        return self.kind_error(
                            k,
                            &format!("エフェクト {n} の型引数"),
                            "Region",
                            ty,
                        );
                    }
                    Ok(())
                })();
                at(a.meta.span, r)?;
                Ok(ty)
            }
            _ if e == self.eff_heap => terr(format!("エフェクト {n} には型引数が 1 個必要です")),
            [] => Ok(self.t_unit),
            _ => terr(format!("エフェクト {n} は型引数を取りません")),
        }
    }

    /// 行の位置に書いた型の式を読み、読んだ結果と、そのカインドを返す(Diktor の `elab_row`)。
    ///
    /// `rk` は、この位置に求める行のカインドである。
    /// `@` の右、エフェクト行の `extends` の右、`EffectRow` エイリアスの右辺では `EffectRow` で、
    /// 行を取るパラメータへの型引数では、そのパラメータのカインド(`EffectRow` か `Row`)である。
    /// エフェクト名と `EffectRow` エイリアスが作る行は、`EffectRow` の位置にしか書けない。
    /// 最後の分岐を除いて、返すカインドは `rk` である。`rk` に合わない書き方は、それぞれの分岐が型エラーにする。
    /// 最後の分岐は、型として読んだ結果と、式から求めたカインドを、照合せずに返す。照合は呼び出し元が行う。
    /// [`Tc::eff_elab`] は行の位置の型の診断で報告し、型引数を読む [`Tc::con_args`] と [`Tc::expand_alias`] は、
    /// 型構成子名と引数の位置を添えて報告する。
    fn row_elab(
        &mut self,
        rk: Kind,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        t: &TypeExp,
    ) -> R<(Ty, Kind)> {
        guard()?;
        let r = self.row_elab_inner(rk, env, level, expanding, t);
        at(t.meta.span, r)
    }

    /// エフェクト行だけが書ける形を、データの行の位置に書いていれば、型エラーにする(Diktor の `eff_only`)。
    fn eff_only(&mut self, rk: Kind) -> R<()> {
        if self.kview(rk) != KView::EffRow {
            return terr("データの行(レコードとヴァリアント)の位置に、エフェクト行は書けません");
        }
        Ok(())
    }

    /// 行の位置に書いた式を型として読み、読んだ結果と、式から求めたカインドを返す。照合は呼び出し元が行う。
    fn row_as_type(
        &mut self,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        t: &TypeExp,
    ) -> R<(Ty, Kind)> {
        let ty = self.ty_elab(env, level, expanding, false, t)?;
        let k = self.kind_of_exp(env, t, ty)?;
        Ok((ty, k))
    }

    fn row_elab_inner(
        &mut self,
        rk: Kind,
        env: &Env,
        level: i32,
        expanding: &[Oid],
        t: &TypeExp,
    ) -> R<(Ty, Kind)> {
        // 型パラメータでない名前 1 つか、その適用なら、その名前。
        let plain_name = match &t.kind {
            TypeExpKind::Ident(LongId(c)) if c.len() == 1 => Some(&c[0]),
            TypeExpKind::Apply(head, _) => match &head.kind {
                TypeExpKind::Ident(LongId(c)) if c.len() == 1 => Some(&c[0]),
                _ => None,
            },
            _ => None,
        }
        .filter(|n| !env.types.contains(n.as_str()));
        match &t.kind {
            TypeExpKind::Ident(LongId(c)) if c.len() == 1 && env.types.contains(c[0].as_str()) => {
                let n = &c[0];
                let tv = *env.types.get(n.as_str()).expect("型パラメータ");
                let k = self.syn_kind_of(tv)?;
                let ka = self.k_any_row;
                if self.same_kind(k, rk)? {
                    Ok((tv, rk))
                } else if self.kind_fits(k, ka)? {
                    terr(format!("{}{n}", row_kind_clash()))
                } else {
                    let m = self.not_row_param(env, n, tv, k, rk)?;
                    terr(m)
                }
            }
            _ if plain_name.is_some() && self.kview(rk) == KView::Row => {
                // データの行の位置(Row のパラメータへの型引数と、その中の extends の右)に書いた、
                // 型パラメータでない名前と、その適用。
                // 名前は、データの行のほかの位置と同じく、型の位置の順で引く。
                // モジュールの中では、同じモジュールの宣言が、同じ名前のトップレベルのエイリアスと標準環境のエフェクトを隠す
                // (LangSpec §15.1)。
                // Row エイリアスなら、型として読む。型の位置の読み方がエイリアスを展開する。
                // EffectRow エイリアスとエフェクト名は、エフェクト行を書いたものとして型エラーにする。
                // それ以外(型、Type エイリアス、宣言のない名前)は型として読み、
                // カインドの不一致か未知の型として報告されるようにする。
                let n = plain_name.expect("名前");
                if self.is_data_row_alias(env, t) {
                    let ty = self.ty_elab(env, level, expanding, false, t)?;
                    Ok((ty, self.k_row))
                } else {
                    if self.names_effect_row(env, t, n) {
                        self.eff_only(rk)?;
                    }
                    self.row_as_type(env, level, expanding, t)
                }
            }
            TypeExpKind::Ident(LongId(c)) if c.len() == 1 => {
                let n = &c[0];
                match self.find_alias(n)? {
                    Some(info) => match info.al_kind.as_deref() {
                        Some("EffectRow") => {
                            let ty = self.expand_alias(env, level, expanding, &info, &[])?;
                            Ok((ty, rk))
                        }
                        Some("Row") => terr(format!(
                            "エフェクト位置に Row エイリアス {n} は使えません({ROW_KINDS_DIFFER})"
                        )),
                        _ => terr(format!(
                            "エフェクト位置に Type エイリアス {n} は使えません(: EffectRow を付けてください)"
                        )),
                    },
                    None => {
                        let o = self.intern(n);
                        let e = self.resolve_unit(o);
                        if self.d.effects.contains_key(&e) {
                            let field = self.eff_label_arg(env, level, expanding, n, e, &[])?;
                            let em = self.row_empty;
                            Ok((self.extend(e, field, em), rk))
                        } else {
                            let m = self.unknown_effect(n);
                            terr(m)
                        }
                    }
                }
            }
            TypeExpKind::Apply(head, args) if matches!(&head.kind, TypeExpKind::Ident(LongId(c)) if c.len() == 1) =>
            {
                let TypeExpKind::Ident(LongId(c)) = &head.kind else {
                    unreachable!()
                };
                let n = &c[0];
                let is_param = env.types.contains(n.as_str());
                if !is_param && self.find_row_alias(n).is_some() {
                    let (oid, info) = self.find_row_alias(n).expect("行の別名");
                    self.check_con_visible(oid)?;
                    let ty = self.expand_alias(env, level, expanding, &info, args)?;
                    return Ok((ty, rk));
                }
                let o = self.intern(n);
                let ru = self.resolve_unit(o);
                if self.d.effects.contains_key(&ru) {
                    self.eff_only(rk)?;
                    let field = self.eff_label_arg(env, level, expanding, n, ru, args)?;
                    let em = self.row_empty;
                    return Ok((self.extend(ru, field, em), rk));
                }
                if self.kview(rk) == KView::EffRow && !is_param {
                    let o = self.intern(n);
                    let oid = self.resolve_con(o);
                    if !(self.d.aliases.contains_key(&oid) || self.d.con_kinds.contains_key(&oid)) {
                        let m = self.unknown_effect(n);
                        return terr(m);
                    }
                }
                self.row_as_type(env, level, expanding, t)
            }
            TypeExpKind::BraceRow(elems, _)
                if self.kview(rk) == KView::Row
                    && elems
                        .iter()
                        .any(|e| matches!(e, BraceElem::Field(l, _) if l == "_item")) =>
            {
                // データの行の位置に書いたタプル型。
                // 行としては読まず、型として読んで、カインドの不一致として報告されるようにする。
                self.row_as_type(env, level, expanding, t)
            }
            TypeExpKind::BraceRow(elems, ext) => {
                let tail = match ext {
                    None => self.row_empty,
                    Some(e) => {
                        // 下の検査は、eff_elab の照合が先にエラーにするので失敗しないが、念のために残してある。
                        let tt = self.eff_elab(rk, env, level, expanding, e)?;
                        let k = self.kind_of(tt)?;
                        if self.kind_fits(k, rk)? {
                            tt
                        } else {
                            return terr("extends の右は行でなければなりません");
                        }
                    }
                };
                let mut acc = tail;
                for elem in elems.iter().rev() {
                    match elem {
                        BraceElem::Label(li, args) => {
                            self.eff_only(rk)?;
                            let n = show_long_id(li);
                            let is_param = env.types.contains(n.as_str());
                            if args.is_empty() && is_param {
                                return terr(format!("行変数 {n} は extends の位置にのみ書けます"));
                            }
                            let found = if is_param { None } else { self.find_alias(&n)? };
                            match found {
                                Some(info) if info.al_kind.as_deref() == Some("EffectRow") => {
                                    let ex =
                                        self.expand_alias(env, level, expanding, &info, args)?;
                                    acc = self.splice_row(&n, ex, acc)?;
                                }
                                Some(info) if info.al_kind.as_deref() == Some("Row") => {
                                    return terr(format!(
                                        "エフェクト行に Row エイリアス {n} は置けません({ROW_KINDS_DIFFER})"
                                    ));
                                }
                                Some(_) => {
                                    return terr(format!(
                                        "エフェクト行に Type エイリアス {n} は置けません(: EffectRow を付けてください)"
                                    ));
                                }
                                None => {
                                    let o = self.intern(&n);
                                    let ru = self.resolve_unit(o);
                                    if self.d.effects.contains_key(&ru) {
                                        let field = self
                                            .eff_label_arg(env, level, expanding, &n, ru, args)?;
                                        acc = self.extend(ru, field, acc);
                                    } else {
                                        let m = self.unknown_effect(&n);
                                        return terr(m);
                                    }
                                }
                            }
                        }
                        BraceElem::Field(l, _) => {
                            if self.kview(rk) == KView::Row {
                                return terr(format!(
                                    "Row のパラメータへの型引数に、フィールド {l} を並べた行は書けません(書けるのは、Row の型パラメータ、Row エイリアス、空の行 {{}} です)"
                                ));
                            }
                            return terr(format!("エフェクト行にフィールド {l} は書けません"));
                        }
                    }
                }
                Ok((acc, rk))
            }
            // 最後の分岐。修飾した名前と、文法が型の式を取る位置に書いた、上のどれでもない式が来る。
            // 型として読んだ結果と、式から求めたカインドを返す。ここでは照合しない。
            _ => self.row_as_type(env, level, expanding, t),
        }
    }

    /// 型注釈を精緻化する(Diktor の `elab_type_outer` に対応する)。
    /// 最も外側の矢印が `@` を省略していれば、そのエフェクト行を新しい行変数にする。
    pub(crate) fn elab_type_outer(&mut self, env: &Env, level: i32, t: &TypeExp) -> R<Ty> {
        let r = self.ty_elab(env, level, &[], true, t);
        at(t.meta.span, r)
    }

    /// 型の式を精緻化する(Diktor の `elab_type` に対応する)。
    /// `@` を省略した矢印のエフェクト行は、空の行にする。
    pub(crate) fn elab_type(&mut self, env: &Env, level: i32, t: &TypeExp) -> R<Ty> {
        let r = self.ty_elab(env, level, &[], false, t);
        at(t.meta.span, r)
    }

    /// 型の式を精緻化し、カインドが `Type` であることを調べる(Diktor の `elab_value_type` に対応する)。
    /// `what` は、診断に書く位置の名前である。
    pub(crate) fn elab_value_type(
        &mut self,
        env: &Env,
        level: i32,
        what: &str,
        t: &TypeExp,
    ) -> R<Ty> {
        let r = self.value_type(env, level, &[], what, t);
        at(t.meta.span, r)
    }

    /// `elab_type_outer` と同じ規則で型注釈を精緻化し、カインドが `Type` であることを調べる(Diktor の `elab_value_type_outer` に対応する)。
    pub(crate) fn elab_value_type_outer(
        &mut self,
        env: &Env,
        level: i32,
        what: &str,
        t: &TypeExp,
    ) -> R<Ty> {
        let ty = self.elab_type_outer(env, level, t)?;
        let r = (|| {
            let k = self.kind_of_exp(env, t, ty)?;
            self.check_value_kind(k, what, ty)
        })();
        at(t.meta.span, r)?;
        Ok(ty)
    }

    /// エフェクト行を書く位置の型の式を精緻化する(Diktor の `elab_eff` に対応する)。
    pub(crate) fn elab_eff(&mut self, env: &Env, level: i32, t: &TypeExp) -> R<Ty> {
        let rk = self.k_eff_row;
        let r = self.eff_elab(rk, env, level, &[], t);
        at(t.meta.span, r)
    }

    /// `Row` エイリアスの右辺を精緻化する(Diktor の `elab_row_alias_body` に対応する)。
    pub(crate) fn elab_row_alias_body(&mut self, env: &Env, level: i32, t: &TypeExp) -> R<Ty> {
        let r = self.row_alias_body(env, level, &[], t);
        at(t.meta.span, r)
    }

    // ---- パターン ----

    /// パターンを精緻化し、パターンが束縛する変数を追加した環境を返す(Diktor の `elab_pat` に対応する)。
    pub(crate) fn elab_pat(
        &mut self,
        env: &Env,
        level: i32,
        seen: &mut Vec<String>,
        expected: Ty,
        p: &Pat,
    ) -> R<Env> {
        guard()?;
        self.set_ty(p.meta.id, expected);
        let mark = self.deferred_mark();
        let r = self.elab_pat_inner(env, level, seen, expected, p);
        self.at_from(mark, p.meta.span, r)
    }

    fn elab_pat_inner(
        &mut self,
        env: &Env,
        level: i32,
        seen: &mut Vec<String>,
        expected: Ty,
        p: &Pat,
    ) -> R<Env> {
        match &p.kind {
            PatKind::Wildcard => Ok(env.clone()),
            PatKind::Var(x) => {
                if seen.contains(x) {
                    terr(format!("同じパターン内で変数 {x} が重複しています"))
                } else {
                    seen.push(x.clone());
                    Ok(env.add_local(x, expected))
                }
            }
            PatKind::Annot(sub, te) => {
                let t = self.elab_value_type(env, level, "型注釈", te)?;
                self.unify(expected, t)?;
                self.elab_pat(env, level, seen, expected, sub)
            }
            PatKind::Bool(_) => {
                let b = self.t_boolean;
                self.unify(expected, b)?;
                Ok(env.clone())
            }
            PatKind::Text(_) => {
                let s = self.t_string;
                self.unify(expected, s)?;
                Ok(env.clone())
            }
            PatKind::Number(n) => {
                let t = self.number_ty(p.meta.span, level, n)?;
                self.unify(expected, t)?;
                self.ranged_numbers.push((true, p.meta.span, t, n.clone()));
                Ok(env.clone())
            }
            PatKind::Record(fields, rest) => {
                let ftys: Vec<Ty> = fields.iter().map(|_| self.new_var(level)).collect();
                let tail = match rest {
                    None => self.row_empty,
                    Some(_) => self.new_row_var(level),
                };
                let mut row = tail;
                for ((l, _), t) in fields.iter().zip(ftys.iter()).rev() {
                    let lo = self.intern(l);
                    row = self.extend(lo, *t, row);
                }
                let rt = self.record(row);
                self.unify(expected, rt)?;
                let mut env2 = env.clone();
                for ((_, sub), t) in fields.iter().zip(ftys.iter()) {
                    env2 = self.elab_pat(&env2, level, seen, *t, sub)?;
                }
                match rest {
                    None => Ok(env2),
                    Some(rp) => {
                        let rt = self.record(tail);
                        self.elab_pat(&env2, level, seen, rt, rp)
                    }
                }
            }
            PatKind::Variant(s, sub) => {
                let tf = self.new_var(level);
                let rest = self.new_row_var(level);
                let l = self.intern(s);
                let row = self.extend(l, tf, rest);
                let vt = self.variant(row);
                self.unify(expected, vt)?;
                self.elab_pat(env, level, seen, tf, sub)
            }
            PatKind::Ctor(li, args) => self.elab_ctor_pat(env, level, seen, expected, p, li, args),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn elab_ctor_pat(
        &mut self,
        env: &Env,
        level: i32,
        seen: &mut Vec<String>,
        expected: Ty,
        p: &Pat,
        li: &LongId,
        args: &[CtorArgPat],
    ) -> R<Env> {
        let cname = li.0.last().cloned().unwrap_or_default();
        if !upper_initial(&cname) {
            return terr(format!(
                "未知のコンストラクタパターン: {}(操作節は handle の中でのみ使えます)",
                show_long_id(li)
            ));
        }
        let co = self.intern(&cname);
        let ctor = self.resolve_ctor(co);
        let Some(&dname) = self.d.ctor_owner.get(&ctor) else {
            return terr(format!("未知のコンストラクタ: {}", show_long_id(li)));
        };
        self.check_ctor_visible(ctor, dname)?;
        self.check_ctor_qualifier(&li.0, dname)?;
        let dd = self.d.datas[&dname].clone();
        if dd.dd_opaque {
            return terr(format!(
                "newtype {} の表現は ??? で隠されています",
                self.display_of(dname)
            ));
        }
        let Some(ct) = dd.dd_ctors.iter().find(|c| c.ct_name == ctor).cloned() else {
            return bug("List.find: コンストラクタ");
        };
        let nfields = ct.ct_fields.len();
        let mut field_to_arg: Vec<Option<usize>> = vec![None; nfields];
        let positional = args.iter().filter(|a| a.label.is_none()).count();
        if positional > 0 && args.len() != nfields {
            return terr(format!(
                "コンストラクタ {cname} のパターンは {nfields} 個のフィールドを取ります({} 個与えられました)",
                args.len()
            ));
        }
        for (ai, a) in args.iter().enumerate() {
            match &a.label {
                None => {
                    let Some(i) = (0..nfields).find(|i| field_to_arg[*i].is_none()) else {
                        return terr(format!(
                            "コンストラクタ {cname} のパターンの引数が多すぎます"
                        ));
                    };
                    field_to_arg[i] = Some(ai);
                }
                Some(l) => {
                    let lo = self.intern(l);
                    let Some(i) = ct.ct_fields.iter().position(|f| f.fi_label == Some(lo)) else {
                        return terr(format!(
                            "コンストラクタ {cname} にフィールド {l} はありません"
                        ));
                    };
                    if field_to_arg[i].is_some() {
                        return terr(format!("フィールド {l} が二重に指定されています"));
                    }
                    field_to_arg[i] = Some(ai);
                }
            }
        }
        self.set_resolved(
            p.meta.id,
            Resolved::CtorPat(dname, ctor, field_to_arg.clone()),
        );
        let mut subst = Vec::new();
        for i in &dd.dd_params {
            let v = self.new_class_var(i.vkind, i.vcls.clone(), level);
            subst.push((i.vid, v));
        }
        let ct_ty = self.con(dname, subst.iter().map(|(_, t)| *t).collect());
        self.unify(expected, ct_ty)?;
        let mut env2 = env.clone();
        for (fi, arg) in field_to_arg.iter().enumerate() {
            if let Some(ai) = arg {
                let f = &ct.ct_fields[fi];
                let ft = self.subst_params(level, &subst, f.fi_ty)?;
                env2 = self.elab_pat(&env2, level, seen, ft, &args[*ai].pat)?;
            }
        }
        Ok(env2)
    }

    // ---- 辞書の穴 ----

    fn record_group_ref(&mut self, id: NodeId, span: Span, sch: Ty, hs: &[super::HoleId]) -> R<()> {
        let need = self
            .group_stack
            .iter()
            .any(|g| g.g_pres.iter().any(|(p, _)| *p == sch));
        if !need {
            return Ok(());
        }
        let keys = self.dkeys_of(sch)?;
        for g in self.group_stack.iter_mut() {
            if let Some((_, target)) = g.g_pres.iter().find(|(p, _)| *p == sch) {
                let pairs: Vec<_> = keys.iter().copied().zip(hs.iter().copied()).collect();
                g.g_refs.push((id, span, g.g_cur, *target, pairs));
            }
        }
        Ok(())
    }

    /// 辞書の穴を解く(Diktor の `solve_holes_at` に対応する)。
    /// 束縛の型から決められない辞書があれば、曖昧な制約の型エラーにする。
    pub(crate) fn solve_holes_at(&mut self, since: i64, params: &[(Oid, Oid)]) -> R<()> {
        match self.solve_holes(since, params) {
            Err(Fail::Unsolved(h)) => {
                let hd = self.hole(h).clone();
                Err(Fail::TypeAt(
                    hd.h_loc.unwrap_or_default(),
                    format!(
                        "曖昧な制約: {} の辞書を束縛の型から決められません(束縛の型に現れない型変数に制約が付いています。注釈で型を決めてください)",
                        self.display_of(hd.h_cls)
                    ),
                ))
            }
            r => r,
        }
    }

    /// 型パラメータ `name` に付けた制約のクラス `c` が、`name` のカインド `kind` を取ることを検査する(Diktor の `check_constraint_kind` に対応する)。
    ///
    /// どちらのカインドも決まっているので、変数を書き換えない [`Tc::kind_fits`] で調べる。
    /// 行変数とリージョンの型パラメータに付けた型クラスの制約(LangSpec §12.1)も、この検査でエラーになる。
    /// クラスパラメータのカインドは、行にもリージョンにもならないからである。
    /// `who` は、診断で `name` の前に置く語である。
    pub(crate) fn check_constraint_kind(
        &mut self,
        who: &str,
        name: &str,
        c: Oid,
        kind: Kind,
    ) -> R<()> {
        let Some(ci) = self.find_class(c) else {
            return Ok(());
        };
        if self.kind_fits(ci.ci_param_kind, kind)? {
            return Ok(());
        }
        let cls = self.display_of(c);
        let ck = self.show_kind(ci.ci_param_kind)?;
        let pk = self.show_kind(kind)?;
        terr(format!(
            "{who} {name} に {cls} 制約を付けられません(クラス {cls} は {ck} のクラスですが、{name} のカインドは {pk} です)"
        ))
    }

    /// 束縛の型パラメータの制約のカインドを検査する(Diktor の `check_tparam_kinds` に対応する)。
    ///
    /// `release_rigids` の直後に呼ぶ。
    /// カインドは本体の中の注釈で決まることがあるので、本体の推論より前には検査できない。
    pub(crate) fn check_tparam_kinds(&mut self, rigids: &[(String, Ty, Cell)]) -> R<()> {
        for (name, _, r) in rigids {
            let i = self.var_info_of(*r)?;
            for c in &i.vcls {
                self.check_constraint_kind("型パラメータ", name, *c, i.vkind)?;
            }
        }
        Ok(())
    }

    pub(crate) fn check_tparam_constraints(
        &self,
        rigids: &[(String, Ty, Cell)],
        dps: &[(Oid, Oid)],
    ) -> R<()> {
        for (name, _, r) in rigids {
            let i = self.var_info_of(*r)?;
            for c in &i.vcls {
                if !self.is_predicate(*c) && !dps.contains(&(i.vid, *c)) {
                    return terr(format!(
                        "曖昧な制約: 型パラメータ {name} の制約 {} を束縛の型から決められません(束縛の型に現れない型パラメータに制約が付いています)",
                        self.display_of(*c)
                    ));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn has_constrained_unbound(&mut self, t: Ty) -> R<bool> {
        guard()?;
        let t = self.repr(t);
        Ok(match self.node(t) {
            TyNode::Var(v) => match self.cell(v) {
                TVar::Unbound(i) => {
                    !i.vcls.iter().any(|c| self.is_predicate(*c))
                        && i.vcls.iter().any(|c| !self.is_predicate(*c))
                }
                _ => false,
            },
            TyNode::Con(_, args) => {
                for a in args.iter() {
                    if self.has_constrained_unbound(*a)? {
                        return Ok(true);
                    }
                }
                false
            }
            TyNode::App(f, a) => {
                self.has_constrained_unbound(f)? || self.has_constrained_unbound(a)?
            }
            TyNode::Arrow(p, r, e) => {
                self.has_constrained_unbound(p)?
                    || self.has_constrained_unbound(r)?
                    || self.has_constrained_unbound(e)?
            }
            TyNode::Record(row) | TyNode::Variant(row) => self.has_constrained_unbound(row)?,
            TyNode::RowEmpty => false,
            TyNode::RowExtend(_, f, rest) => {
                self.has_constrained_unbound(f)? || self.has_constrained_unbound(rest)?
            }
        })
    }

    // ---- 式 ----

    /// 式を精緻化し、その型を返す(Diktor の `elab_exp` に対応する)。
    pub(crate) fn elab_exp(&mut self, env: &Env, level: i32, eff: Ty, node: &Exp) -> R<Ty> {
        guard()?;
        let mark = self.deferred_mark();
        let r = self.elab_exp_inner(env, level, eff, node);
        let t = self.at_from(mark, node.meta.span, r)?;
        let t = match node.kind {
            ExpKind::Ident(_) => self.open_closed_arrow(level, t)?,
            _ => t,
        };
        self.set_ty(node.meta.id, t);
        Ok(t)
    }

    fn method_use(
        &mut self,
        node: &Exp,
        level: i32,
        cls: &str,
        m: &str,
        args: &[Ty],
        eff: Ty,
    ) -> R<Ty> {
        let scheme = self.method_scheme(cls, m)?;
        let ret = self.new_var(level);
        let (it, hs) = self.instantiate_ev(node.meta.span, level, scheme)?;
        self.set_dict(node.meta.id, DictInfo::Use(hs));
        let it = self.open_closed_arrow(level, it)?;
        let row = self.closed_item_row(args);
        let p = self.record(row);
        let want = self.arrow(p, ret, eff);
        self.unify(it, want)?;
        Ok(ret)
    }

    fn use_scheme(&mut self, node: &Exp, level: i32, sch: Ty) -> R<Ty> {
        let (t, hs) = self.instantiate_ev(node.meta.span, level, sch)?;
        if !hs.is_empty() {
            self.set_dict(node.meta.id, DictInfo::Use(hs.clone()));
        }
        self.record_group_ref(node.meta.id, node.meta.span, sch, &hs)?;
        Ok(t)
    }

    fn elab_exp_inner(&mut self, env: &Env, level: i32, eff: Ty, node: &Exp) -> R<Ty> {
        match &node.kind {
            ExpKind::Bool(_) => Ok(self.t_boolean),
            ExpKind::Text(_) => Ok(self.t_string),
            ExpKind::Number(n) => {
                let t = self.number_ty(node.meta.span, level, n)?;
                self.ranged_numbers
                    .push((false, node.meta.span, t, n.clone()));
                Ok(t)
            }
            ExpKind::Ident(li) => {
                let name = self.resolve_value(env, &show_long_id(li));
                // module の中で修飾せずに書いた名前を、その module が値として宣言しているときは、
                // 局所の束縛、module が前に束縛した値、module の外に書いたときに指すもの、
                // module が後ろで宣言する完全なシグネチャの値の順に探す(Diktor の `T.Ident` の分岐)。
                let own = match (li.0.len(), self.d.current_module.clone()) {
                    (1, Some(m)) => {
                        let o = self.intern(&name);
                        self.d.module_val_synonyms.get(&(m, o)).copied()
                    }
                    _ => None,
                };
                let own_bound = match own {
                    Some(q) => {
                        let qn = self.name_of(q);
                        env.values.contains(&*qn) && !self.pending_sigs.contains(&*qn)
                    }
                    None => false,
                };
                let outer = match env.values.get(name.as_str()).copied() {
                    Some(sch) => match (own, env.tops.get(name.as_str())) {
                        (None, _) | (_, None) => Some(sch),
                        (Some(_), Some(_)) if own_bound => None,
                        (Some(_), Some(g)) => {
                            if matches!(g, GRef::Decl(..)) && !self.prelude_grefs.contains(g) {
                                let m = self
                                    .d
                                    .current_module
                                    .as_deref()
                                    .map(|m| super::display(m).to_string())
                                    .unwrap_or_default();
                                // 修飾名は、完全なシグネチャを先に登録してあるときだけ、宣言より前から引ける。
                                let registered =
                                    own.is_some_and(|q| env.values.contains(&*self.name_of(q)));
                                let advice = if registered {
                                    format!("{m}.{name} と書いてください")
                                } else {
                                    format!(
                                        "{name} の宣言をここより前に移すか、{name} に完全なシグネチャを付けて {m}.{name} と書いてください"
                                    )
                                };
                                return terr(format!(
                                    "{name} は、module {m} がこの後ろで宣言する {name} とも、トップレベルの {name} とも読めます(module {m} の {name} を指すなら {advice})"
                                ));
                            }
                            Some(sch)
                        }
                    },
                    None => None,
                };
                match outer {
                    Some(sch) => {
                        if let Some(g) = env.tops.get(name.as_str()) {
                            if let GRef::Decl(decl, _) = g {
                                let o = self.intern(&name);
                                self.check_value_visible(o, *decl)?;
                            }
                            self.set_resolved(node.meta.id, Resolved::Var(g.clone()));
                        }
                        self.use_scheme(node, level, sch)
                    }
                    None => {
                        let scoped = match self.d.current_module.clone() {
                            Some(m) => {
                                let o = self.intern(&name);
                                self.d.module_val_synonyms.get(&(m, o)).copied()
                            }
                            None => None,
                        };
                        let found = scoped.and_then(|q| env.values.get(&*self.name_of(q)).copied());
                        match found {
                            Some(sch) => {
                                let q = scoped.expect("別名");
                                match env.tops.get(&*self.name_of(q)) {
                                    Some(g) => {
                                        self.set_resolved(node.meta.id, Resolved::Var(g.clone()))
                                    }
                                    None => {
                                        return bug(format!(
                                            "別名の参照先の宣言がありません: {name}"
                                        ));
                                    }
                                }
                                self.use_scheme(node, level, sch)
                            }
                            None => match li.0.last() {
                                Some(last) if !last.is_empty() => {
                                    if upper_initial(last) {
                                        self.elab_construct(env, level, node, li, None, &[])
                                    } else {
                                        self.unbound_value(env, &show_long_id(li), scoped)
                                    }
                                }
                                _ => self.unbound_value(env, &show_long_id(li), scoped),
                            },
                        }
                    }
                }
            }
            ExpKind::Hole => Ok(self.new_var(level)),
            ExpKind::Lambda(l) => {
                let param_tys: Vec<Ty> = l.params.iter().map(|_| self.new_var(level)).collect();
                let mut seen = Vec::new();
                let mut env2 = env.clone();
                for (p, t) in l.params.iter().zip(param_tys.iter()) {
                    env2 = self.elab_pat(&env2, level, &mut seen, *t, p)?;
                }
                let body_eff = self.new_eff_var(level);
                let tr = self.elab_exp(&env2, level, body_eff, &l.body)?;
                for (p, t) in l.params.iter().zip(param_tys.iter()) {
                    if !irrefutable_pat(p) {
                        self.ex_queue(vec![(p.clone(), false)], *t);
                    }
                }
                let row = self.closed_item_row(&param_tys);
                let pr = self.record(row);
                Ok(self.arrow(pr, tr, body_eff))
            }
            ExpKind::Apply(f, arg) => {
                let tf = self.elab_exp(env, level, eff, f)?;
                let tf = self.open_closed_arrow(level, tf)?;
                let tr = self.new_var(level);
                let pvar = self.new_var(level);
                let want = self.arrow(pvar, tr, eff);
                let r = self.unify(tf, want);
                if let Some(msg) = type_msg(&r) {
                    let msg = msg.to_string();
                    let pub_pure = self.is_pub_pure_row(eff);
                    let rtf = self.repr(tf);
                    let callee_arrow = matches!(self.node_ref(rtf), TyNode::Arrow(..));
                    if pub_pure && callee_arrow && row_failure(&msg) && !escape_failure(&msg) {
                        return terr(format!(
                            "pub な宣言はエフェクトを起こせません(@ を明示するか pub を外してください。元の報告: {msg})"
                        ));
                    } else if callee_arrow && row_failure(&msg) && self.repr_is_empty(eff) {
                        return terr(format!(
                            "{msg}(この位置の行は空 = 純粋です — 注釈の @ {{}} か、高階の引数の行が @ {{}} だからです(入れ子の矢印の @ 省略も @ {{}} と読みます)。行を伝えるなら行変数を型パラメータに取ってください。§9)"
                        ));
                    } else {
                        return terr(msg);
                    }
                }
                r?;
                self.check_call_arity("呼び出す関数は", arg, pvar)?;
                self.elab_check(None, env, level, eff, arg, pvar)?;
                Ok(tr)
            }
            ExpKind::BinOp(l, op, r) => {
                let tl = self.elab_exp(env, level, eff, l)?;
                let tr = self.elab_exp(env, level, eff, r)?;
                match bin_op_sem(*op) {
                    None => {
                        let b = self.t_boolean;
                        self.unify(tl, b)?;
                        self.unify(tr, b)?;
                        Ok(b)
                    }
                    Some((cls, m)) => self.method_use(node, level, cls, m, &[tl, tr], eff),
                }
            }
            ExpKind::Not(e) => {
                let t = self.elab_exp(env, level, eff, e)?;
                let b = self.t_boolean;
                self.unify(t, b)?;
                Ok(b)
            }
            ExpKind::Neg(e) => {
                let te = self.elab_exp(env, level, eff, e)?;
                self.method_use(node, level, "Neg", "neg", &[te], eff)
            }
            ExpKind::RecordEmpty => Ok(self.t_unit),
            ExpKind::RecordExtend(rest, l, v) => {
                let tv = self.elab_exp(env, level, eff, v)?;
                let rest_row = self.new_row_var(level);
                let trest = self.elab_exp(env, level, eff, rest)?;
                // 残りの型がすでにレコード型なら、行変数と単一化せず、その行をそのまま使う。
                // 単一化のたびに行を末尾までたどると、リテラルの型検査の時間がフィールドの個数の 2 乗に比例する。
                // 省けるのは、行の中に `level` より深い単一化変数やスコーレム定数が残っていないからである。
                // レベルを上げる `run` と束縛は、式の型を返す前に、深いレベルの変数と定数を処理する。
                // 行変数は、残りの式を推論する前に作るので、使わずに終わることがある。
                let trest = self.repr(trest);
                let rest_row = match self.node(trest) {
                    TyNode::Record(row) => row,
                    _ => {
                        let rr = self.record(rest_row);
                        self.unify(trest, rr)?;
                        rest_row
                    }
                };
                let lo = self.intern(l);
                let row = self.extend(lo, tv, rest_row);
                Ok(self.record(row))
            }
            ExpKind::RecordSelection(r, l) => {
                let tf = self.new_var(level);
                let rest = self.new_row_var(level);
                let lo = self.intern(l);
                let row = self.extend(lo, tf, rest);
                let want = self.record(row);
                let tr = self.elab_exp(env, level, eff, r)?;
                self.unify_selection(l, tr, want)?;
                Ok(tf)
            }
            ExpKind::RecordRestriction(r, l) => {
                let tf = self.new_var(level);
                let rest = self.new_row_var(level);
                let lo = self.intern(l);
                let row = self.extend(lo, tf, rest);
                let want = self.record(row);
                let tr = self.elab_exp(env, level, eff, r)?;
                self.unify_selection(l, tr, want)?;
                Ok(self.record(rest))
            }
            ExpKind::RecordUpdate(r, l, v) => {
                let told = self.new_var(level);
                let rest = self.new_row_var(level);
                let lo = self.intern(l);
                let row = self.extend(lo, told, rest);
                let want = self.record(row);
                let tr = self.elab_exp(env, level, eff, r)?;
                self.unify(tr, want)?;
                let tv = self.elab_exp(env, level, eff, v)?;
                let lo = self.intern(l);
                let row = self.extend(lo, tv, rest);
                Ok(self.record(row))
            }
            ExpKind::Variant(s, v) => {
                let rv = self.new_row_var(level);
                let tv = self.elab_exp(env, level, eff, v)?;
                let l = self.intern(s);
                let row = self.extend(l, tv, rv);
                Ok(self.variant(row))
            }
            ExpKind::Seq(es) => {
                let Some((last, init)) = es.split_last() else {
                    return Ok(self.t_unit);
                };
                for s in init {
                    self.elab_exp(env, level, eff, s)?;
                }
                self.elab_exp(env, level, eff, last)
            }
            ExpKind::Let(b, body) => {
                check_dup_tparams(&b.tparams)?;
                let env2 = self.elab_binding(None, env, level, eff, b)?;
                self.elab_exp(&env2, level, eff, body)
            }
            ExpKind::LetRec(bs, body) => {
                for b in bs {
                    check_dup_tparams(&b.tparams)?;
                }
                let env2 = self.elab_rec_bindings(false, &|_, _| Ok(None), env, level, eff, bs)?;
                self.elab_exp(&env2, level, eff, body)
            }
            ExpKind::Match(scrut, clauses) => {
                let tscrut = self.elab_exp(env, level, eff, scrut)?;
                let tres = self.new_var(level);
                for c in clauses {
                    let mut seen = Vec::new();
                    let env2 = self.elab_pat(env, level, &mut seen, tscrut, &c.pat)?;
                    if let Some(g) = &c.guard {
                        let tg = self.elab_exp(&env2, level, eff, g)?;
                        let b = self.t_boolean;
                        self.unify(tg, b)?;
                    }
                    let tb = self.elab_exp(&env2, level, eff, &c.body)?;
                    self.unify(tb, tres)?;
                }
                let rows = clauses
                    .iter()
                    .map(|c| (c.pat.clone(), c.guard.is_some()))
                    .collect();
                self.ex_queue(rows, tscrut);
                Ok(tres)
            }
            ExpKind::Construct(li, args) => {
                let args: Vec<(Option<String>, &Exp)> =
                    args.iter().map(|a| (a.label.clone(), &a.exp)).collect();
                self.elab_construct(env, level, node, li, Some(eff), &args)
            }
            ExpKind::Perform(li, arg) => {
                let (eff_name, op, scheme) = self.resolve_perform(li)?;
                let full = format!("{}.{}", self.name_of(eff_name), self.name_of(op));
                let fo = self.intern(&full);
                self.set_resolved(node.meta.id, Resolved::Op(fo));
                let inst = self.instantiate(level, scheme)?;
                let inst = self.repr(inst);
                let (args_row, op_ret) = match self.node(inst) {
                    TyNode::Arrow(a, r, _) => (a, r),
                    _ => return bug("操作の型スキームが矢印型ではありません"),
                };
                let dop = self.display_of(op);
                self.check_call_arity(&format!("操作 {dop} は"), arg, args_row)?;
                let note = op_row_note(&format!("操作 {dop} の引数の型"));
                self.elab_check(Some(&note), env, level, eff, arg, args_row)?;
                let u = self.t_unit;
                let rv = self.new_eff_var(level);
                let want = self.extend(eff_name, u, rv);
                let r = self.unify(eff, want);
                if let Some(msg) = type_msg(&r) {
                    let msg = msg.to_string();
                    let de = self.display_of(eff_name);
                    if self.is_pub_pure_row(eff) {
                        return terr(
                            "pub な宣言はエフェクトを起こせません(@ を明示するか pub を外してください)",
                        );
                    } else if self.repr_is_empty(eff) {
                        return terr(format!(
                            "エフェクト {de} をここでは実行できません({msg})(この位置の行は空 = 純粋です — 注釈の @ {{}} か、高階の引数の行が @ {{}} だからです(入れ子の矢印の @ 省略も @ {{}} と読みます)。行を伝えるなら行変数を型パラメータに取ってください。§9)"
                        ));
                    } else {
                        return terr(format!("エフェクト {de} をここでは実行できません({msg})"));
                    }
                }
                r?;
                if self.is_never(op_ret) {
                    Ok(self.new_var(level))
                } else {
                    Ok(op_ret)
                }
            }
            ExpKind::Handle(body, clauses) => {
                self.elab_handle(env, level, eff, node, clauses, body)
            }
            ExpKind::Resume(arg) => match env.resume_ty {
                None => match env.no_resume {
                    Some(NoResume::NeverClause(op)) => terr(format!(
                        "再開しない操作 {} の節には resume を書けません(操作の返り値の型が Never です)",
                        self.display_of(op)
                    )),
                    Some(NoResume::Guard) => terr(
                        "操作節のガードには resume を書けません(ガードは節が選ばれる前に評価されるので、継続を再開できません)",
                    ),
                    Some(NoResume::ReturnClause) => {
                        terr("return 節には resume を書けません(再開する継続がありません)")
                    }
                    Some(NoResume::CancelClause) => {
                        terr("cancel 節には resume を書けません(再開する継続がありません)")
                    }
                    None => terr("resume は操作節の中でのみ使えます"),
                },
                Some((op_ret, tres)) => {
                    match arg {
                        Some(e) => {
                            let note = op_row_note("操作の返り値の型");
                            self.elab_check(Some(&note), env, level, eff, e, op_ret)?;
                        }
                        None => {
                            let u = self.t_unit;
                            self.unify(u, op_ret)?;
                        }
                    }
                    Ok(tres)
                }
            },
            ExpKind::Run(h, body) => {
                let result = self.new_var(level);
                let ks = self.k_region;
                let heap = self.new_rigid(ks, Vec::new(), level + 1);
                let mut env2 = env.clone();
                env2.types = env2.types.add(Rc::from(h.as_str()), heap);
                let eh = self.eff_heap;
                let e2 = self.extend(eh, heap, eff);
                let t = self.elab_exp(&env2, level + 1, e2, body)?;
                self.unify(result, t)?;
                Ok(result)
            }
        }
    }

    fn elab_construct(
        &mut self,
        env: &Env,
        level: i32,
        node: &Exp,
        li: &LongId,
        eff: Option<Ty>,
        args: &[(Option<String>, &Exp)],
    ) -> R<Ty> {
        let cname = li.0.last().map(String::as_str).unwrap_or_default();
        let co = self.intern(cname);
        let ctor = self.resolve_ctor(co);
        let Some(&dname) = self.d.ctor_owner.get(&ctor) else {
            return terr(format!("未知のコンストラクタ: {}", show_long_id(li)));
        };
        self.check_ctor_visible(ctor, dname)?;
        self.check_ctor_qualifier(&li.0, dname)?;
        let dd = self.d.datas[&dname].clone();
        if dd.dd_opaque {
            return terr(format!(
                "newtype {} の表現は ??? で隠されています",
                self.display_of(dname)
            ));
        }
        let Some(ct) = dd.dd_ctors.iter().find(|c| c.ct_name == ctor).cloned() else {
            return bug("List.find: コンストラクタ");
        };
        let nfields = ct.ct_fields.len();
        let mut assigned = vec![false; nfields];
        let mut arg_to_field = Vec::new();
        for (label, _) in args {
            match label {
                None => {
                    let Some(i) = (0..nfields).find(|i| !assigned[*i]) else {
                        return terr(format!("コンストラクタ {cname} の引数が多すぎます"));
                    };
                    assigned[i] = true;
                    arg_to_field.push(i);
                }
                Some(l) => {
                    let lo = self.intern(l);
                    let Some(i) = ct.ct_fields.iter().position(|f| f.fi_label == Some(lo)) else {
                        return terr(format!(
                            "コンストラクタ {cname} にフィールド {l} はありません"
                        ));
                    };
                    if assigned[i] {
                        return terr(format!("フィールド {l} が二重に指定されています"));
                    }
                    assigned[i] = true;
                    arg_to_field.push(i);
                }
            }
        }
        if assigned.iter().any(|a| !a) {
            return terr(format!(
                "コンストラクタ {cname} の引数が不足しています(式では全フィールド必須)"
            ));
        }
        self.set_resolved(
            node.meta.id,
            Resolved::Ctor(dname, ctor, arg_to_field.clone()),
        );
        let mut subst = Vec::new();
        for i in &dd.dd_params {
            let v = self.new_class_var(i.vkind, i.vcls.clone(), level);
            subst.push((i.vid, v));
        }
        for (ai, (_, e)) in args.iter().enumerate() {
            let f = &ct.ct_fields[arg_to_field[ai]];
            let ety = match eff {
                Some(eff) => self.elab_exp(env, level, eff, e)?,
                None => return bug("elab_construct: 引数つきなのに eff がない"),
            };
            let fty = self.subst_params(level, &subst, f.fi_ty)?;
            let r = self.unify(ety, fty);
            if let Some(msg) = type_msg(&r)
                && row_failure(msg)
                && self.has_closed_arrow(f.fi_ty)?
            {
                return terr(format!(
                    "{msg}(コンストラクタ {cname} のフィールドの行です。newtype のフィールドの矢印は書いたとおりに読み、@ の省略は @ {{}} — 純粋 — です。行を伝えるなら行変数を型パラメータに取ってください。§9)"
                ));
            }
            r?;
        }
        Ok(self.con(dname, subst.iter().map(|(_, t)| *t).collect()))
    }

    /// 式を期待型 `expected` で検査する(Diktor の `elab_check` に対応する)。
    pub(crate) fn elab_check(
        &mut self,
        row_note: Option<&str>,
        env: &Env,
        level: i32,
        eff: Ty,
        node: &Exp,
        expected: Ty,
    ) -> R<()> {
        guard()?;
        let mark = self.deferred_mark();
        let r = self.elab_check_inner(row_note, env, level, eff, node, expected);
        self.at_from(mark, node.meta.span, r)
    }

    fn elab_check_fallback(
        &mut self,
        row_note: Option<&str>,
        env: &Env,
        level: i32,
        eff: Ty,
        node: &Exp,
        expected: Ty,
    ) -> R<()> {
        let t0 = self.elab_exp(env, level, eff, node)?;
        let ty = self.subsume_closed(level, t0, expected)?;
        let re = self.repr(expected);
        let rt = self.repr(ty);
        if let (Some(note), TyNode::Arrow(p1, r1, e1), TyNode::Arrow(p2, r2, e2)) =
            (row_note, self.node(rt), self.node(re))
            && self.repr_is_empty(e2)
        {
            self.check_arity(ty, expected, p1, p2)?;
            self.unify(p1, p2)?;
            self.unify(r1, r2)?;
            return match self.unify(e1, e2) {
                Err(Fail::Type(msg)) => terr(format!("{msg}{note}")),
                r => r,
            };
        }
        self.unify(ty, expected)
    }

    fn elab_check_inner(
        &mut self,
        row_note: Option<&str>,
        env: &Env,
        level: i32,
        eff: Ty,
        node: &Exp,
        expected: Ty,
    ) -> R<()> {
        let re = self.repr(expected);
        match (&node.kind, self.node(re)) {
            (ExpKind::Lambda(l), TyNode::Arrow(pexp, rexp, eexp)) => {
                let rp = self.repr(pexp);
                match self.node(rp) {
                    TyNode::Record(prow) => {
                        let (fields, tail) = self.row_fields(prow);
                        if self.repr_is_empty(tail)
                            && fields.len() == l.params.len()
                            && fields.iter().all(|(lb, _)| *lb == self.l_item)
                        {
                            let mut seen = Vec::new();
                            let mut env2 = env.clone();
                            for (p, (_, t)) in l.params.iter().zip(fields.iter()) {
                                env2 = self.elab_pat(&env2, level, &mut seen, *t, p)?;
                            }
                            self.set_ty(node.meta.id, expected);
                            self.elab_check(row_note, &env2, level, eexp, &l.body, rexp)?;
                            for (p, (_, t)) in l.params.iter().zip(fields.iter()) {
                                if !irrefutable_pat(p) {
                                    self.ex_queue(vec![(p.clone(), false)], *t);
                                }
                            }
                            Ok(())
                        } else {
                            self.elab_check_fallback(row_note, env, level, eff, node, expected)
                        }
                    }
                    _ => self.elab_check_fallback(row_note, env, level, eff, node, expected),
                }
            }
            (ExpKind::RecordExtend(rest, l, v), TyNode::Record(row)) => {
                let lo = self.intern(l);
                match self.rewrite_row(row, lo) {
                    Ok((fty, rest_row)) => {
                        self.set_ty(node.meta.id, expected);
                        self.elab_check(row_note, env, level, eff, v, fty)?;
                        let rr = self.record(rest_row);
                        self.elab_check(row_note, env, level, eff, rest, rr)
                    }
                    Err(Fail::Type(_)) => {
                        self.elab_check_fallback(row_note, env, level, eff, node, expected)
                    }
                    Err(e) => Err(e),
                }
            }
            _ => self.elab_check_fallback(row_note, env, level, eff, node, expected),
        }
    }

    /// レコードの選択と除去の、受け手の型 `tr` と求める型 `want` の単一化を行う(Diktor の `with_tuple_index_note`)。
    ///
    /// タプルの要素の選択 `t._N` は、ラベル `_item` の除去を N 回重ねた後の選択に脱糖されている。
    /// 受け手が、`_0` のように `_` と数字だけの表記のラベルを持つ閉じたレコードと、単一化の前に分かっているときは、ラベル `_item` がないという診断に、選択の意味の補足を足す。
    /// 受け手の型がまだ決まっていない位置では足さない。
    fn unify_selection(&mut self, l: &str, tr: Ty, want: Ty) -> R<()> {
        let noted = l == "_item" && {
            let t = self.repr(tr);
            match self.node(t) {
                TyNode::Record(row) => {
                    let (fs, tail) = self.row_fields(row);
                    self.is_row_empty(tail)
                        && fs.iter().any(|&(fl, _)| {
                            let s = self.display_of(fl);
                            s.len() >= 2
                                && s.starts_with('_')
                                && s[1..].bytes().all(|b| b.is_ascii_digit())
                        })
                }
                _ => false,
            }
        };
        match self.unify(tr, want) {
            Err(Fail::Type(msg))
                if noted && msg == "ラベル _item がありません(行は閉じています)" =>
            {
                terr(format!(
                    "{msg}(._N はタプルの要素を選びます。ラベル _0 のフィールドは選択では取り出せません。§8)"
                ))
            }
            r => r,
        }
    }

    /// `perform` に書いた操作名を、エフェクト、操作、操作の型に解決する(Diktor の `resolve_perform` に対応する)。
    ///
    /// 修飾しない操作名は、それを宣言するエフェクトが現在の単位から 1 つだけ見えるときに解決できる。
    /// 2 つ以上見えるときは、エフェクト行によらず、修飾を求める型エラーにする。
    fn resolve_perform(&mut self, li: &LongId) -> R<(Oid, Oid, Ty)> {
        match li.0.as_slice() {
            [ename, op] => {
                let eo = self.intern(ename);
                let e = self.resolve_unit(eo);
                match self.find_effect(e) {
                    None => terr(format!("未知のエフェクト: {ename}")),
                    Some(info) => {
                        let opo = self.intern(op);
                        match info.ef_ops.iter().find(|(o, _)| *o == opo) {
                            Some((_, scheme)) => Ok((e, opo, *scheme)),
                            None => terr(format!("エフェクト {ename} に操作 {op} はありません")),
                        }
                    }
                }
            }
            [op] => {
                let opo = self.intern(op);
                let many = self.op_candidates(opo);
                let scheme_of = |tc: &Tc, e: Oid| -> R<Ty> {
                    match tc
                        .find_effect(e)
                        .and_then(|i| i.ef_ops.iter().find(|(o, _)| *o == opo).map(|(_, t)| *t))
                    {
                        Some(t) => Ok(t),
                        None => bug("List.assoc: 操作"),
                    }
                };
                match many.as_slice() {
                    [] => terr(format!("未知の操作: {op}")),
                    [e] => Ok((*e, opo, scheme_of(self, *e)?)),
                    _ => {
                        // 候補は宣言の順に並べる。
                        let names: Vec<String> = many
                            .iter()
                            .map(|e| self.display_of(*e).to_string())
                            .collect();
                        let quals: Vec<String> =
                            names.iter().map(|n| format!("{n}.{op}")).collect();
                        terr(format!(
                            "操作 {op} は複数のエフェクト({})に属します。{} のどれかに修飾してください",
                            names.join(", "),
                            quals.join("、")
                        ))
                    }
                }
            }
            _ => terr(format!("不正な操作名です: {}", show_long_id(li))),
        }
    }

    fn check_resume_static(&mut self, in_lambda: bool, node: &Exp) -> R<()> {
        guard()?;
        let r = self.check_resume_inner(in_lambda, node);
        at(node.meta.span, r)
    }

    fn check_resume_binding(&mut self, in_lambda: bool, b: &LetBinding) -> R<()> {
        match b.params {
            Some(_) => self.check_resume_static(true, &b.body),
            None => self.check_resume_static(in_lambda, &b.body),
        }
    }

    fn check_resume_inner(&mut self, in_lambda: bool, node: &Exp) -> R<()> {
        let go = |tc: &mut Tc, e: &Exp| tc.check_resume_static(in_lambda, e);
        match &node.kind {
            ExpKind::Resume(arg) => {
                if in_lambda {
                    terr(
                        "resume は second-class です(クロージャに閉じ込める・節の外へ持ち出すことはできません)",
                    )
                } else {
                    match arg {
                        Some(a) => go(self, a),
                        None => Ok(()),
                    }
                }
            }
            ExpKind::Lambda(l) => self.check_resume_static(true, &l.body),
            ExpKind::Handle(b, _) => go(self, b),
            ExpKind::Bool(_)
            | ExpKind::Number(_)
            | ExpKind::Text(_)
            | ExpKind::Ident(_)
            | ExpKind::Hole
            | ExpKind::RecordEmpty => Ok(()),
            ExpKind::Apply(f, a) => {
                go(self, f)?;
                go(self, a)
            }
            ExpKind::Construct(_, args) => {
                for a in args {
                    go(self, &a.exp)?;
                }
                Ok(())
            }
            ExpKind::Variant(_, v) | ExpKind::Not(v) | ExpKind::Neg(v) => go(self, v),
            ExpKind::BinOp(l, _, r) => {
                go(self, l)?;
                go(self, r)
            }
            ExpKind::Let(b, rest) => {
                self.check_resume_binding(in_lambda, b)?;
                go(self, rest)
            }
            ExpKind::LetRec(bs, rest) => {
                for b in bs {
                    self.check_resume_binding(in_lambda, b)?;
                }
                go(self, rest)
            }
            ExpKind::Seq(es) => {
                for e in es {
                    go(self, e)?;
                }
                Ok(())
            }
            ExpKind::Match(scrut, cs) => {
                go(self, scrut)?;
                for c in cs {
                    if let Some(g) = &c.guard {
                        go(self, g)?;
                    }
                    go(self, &c.body)?;
                }
                Ok(())
            }
            ExpKind::RecordExtend(r, _, v) | ExpKind::RecordUpdate(r, _, v) => {
                go(self, r)?;
                go(self, v)
            }
            ExpKind::RecordRestriction(r, _) | ExpKind::RecordSelection(r, _) => go(self, r),
            ExpKind::Perform(_, a) => go(self, a),
            ExpKind::Run(_, b) => go(self, b),
        }
    }

    pub(crate) fn is_never(&mut self, t: Ty) -> bool {
        let n = self.intern("Never");
        self.is_con0(t, n)
    }

    fn elab_handle(
        &mut self,
        env: &Env,
        level: i32,
        eff: Ty,
        _node: &Exp,
        clauses: &[Clause],
        body: &Exp,
    ) -> R<Ty> {
        enum Cl<'a> {
            Op(Oid, Option<Oid>, &'a [CtorArgPat], &'a Clause),
            Return(&'a Pat, &'a Clause),
            Cancel(&'a Clause),
        }
        let mut classified = Vec::new();
        for c in clauses {
            let mut classify = || -> R<Cl> {
                match &c.pat.kind {
                    PatKind::Var(v) if v == "cancel" => Ok(Cl::Cancel(c)),
                    PatKind::Ctor(LongId(comps), args) => {
                        let rev: Vec<&String> = comps.iter().rev().collect();
                        match rev.as_slice() {
                            [kw, _, ..] if kw.as_str() == "return" || kw.as_str() == "cancel" => {
                                terr(format!(
                                    "{kw} 節は修飾できません({kw} は操作名ではなく handle の節の名前です。修飾を外してください)"
                                ))
                            }
                            [kw, ..] if kw.as_str() == "cancel" => {
                                if !args.is_empty() {
                                    noimpl("cancel(reason)(v0 は case cancel のみ)")
                                } else {
                                    Ok(Cl::Cancel(c))
                                }
                            }
                            [kw, ..] if kw.as_str() == "return" => match args.as_slice() {
                                [CtorArgPat { label: None, pat }] => Ok(Cl::Return(pat, c)),
                                _ => terr("return 節は case return(x) の形で書いてください"),
                            },
                            [op, quals @ ..] if lower_initial(op) => {
                                let q = if quals.is_empty() {
                                    None
                                } else {
                                    let qs: Vec<&str> =
                                        quals.iter().rev().map(|s| s.as_str()).collect();
                                    let qo = self.intern(&qs.join("."));
                                    Some(self.resolve_unit(qo))
                                };
                                let opo = self.intern(op);
                                Ok(Cl::Op(opo, q, args, c))
                            }
                            _ => terr(format!(
                                "handle の節は操作名 / return / cancel で始めてください: {}",
                                comps.join(".")
                            )),
                        }
                    }
                    _ => terr("handle の節は操作名 / return / cancel で始めてください"),
                }
            };
            classified.push(at(c.pat.meta.span, classify())?);
        }
        let ops: Vec<(Oid, Option<Oid>, &[CtorArgPat], &Clause)> = classified
            .iter()
            .filter_map(|c| match c {
                Cl::Op(o, q, a, c) => Some((*o, *q, *a, *c)),
                _ => None,
            })
            .collect();
        let rets: Vec<(&Pat, &Clause)> = classified
            .iter()
            .filter_map(|c| match c {
                Cl::Return(p, c) => Some((*p, *c)),
                _ => None,
            })
            .collect();
        let cancels: Vec<&Clause> = classified
            .iter()
            .filter_map(|c| match c {
                Cl::Cancel(c) => Some(*c),
                _ => None,
            })
            .collect();
        if rets.len() >= 2 {
            return Err(Fail::TypeAt(
                rets[1].1.pat.meta.span,
                "return 節は1つまでです".into(),
            ));
        }
        if cancels.len() >= 2 {
            return Err(Fail::TypeAt(
                cancels[1].pat.meta.span,
                "cancel 節は1つまでです".into(),
            ));
        }
        if ops.is_empty() {
            return terr("handle には少なくとも1つの操作節が必要です");
        }
        let mut quals: Vec<Oid> = ops.iter().filter_map(|(_, q, _, _)| *q).collect();
        let op_names: Vec<Oid> = ops.iter().map(|(o, _, _, _)| *o).collect();
        let runtime_provided = |tc: &Tc, e: Oid| {
            RUNTIME_EFFECTS.contains(&&*tc.name_of(e)) && tc.prelude_owned("effect", e)
        };
        let runtime_msg = |tc: &Tc, e: Oid| {
            match &*tc.name_of(e) {
            "Console" => "エフェクト Console はランタイムが提供するため、ユーザはハンドルできません(仕様 sample.kel:466, :538)。出力先を変えたいときは Print をハンドルしてください(プレリュードの with_stdout が Print を Console へ置き換えます)".to_string(),
            n => format!("エフェクト {n} はランタイムが提供するため、ユーザはハンドルできません"),
        }
        };
        quals.sort();
        quals.dedup();
        let target = match quals.as_slice() {
            [e] => {
                if self.find_effect(*e).is_none() {
                    return terr(format!("未知のエフェクト: {}", self.display_of(*e)));
                } else if runtime_provided(self, *e) {
                    return terr(runtime_msg(self, *e));
                }
                *e
            }
            [_, _, ..] => return terr("handle の節の修飾エフェクトが一致しません"),
            [] => {
                let declares = |tc: &Tc, e: Oid, op: Oid| {
                    tc.find_effect(e)
                        .is_some_and(|i| i.ef_ops.iter().any(|(o, _)| *o == op))
                };
                let mut candidates = Vec::new();
                for op in &op_names {
                    candidates.extend(self.op_candidates(*op));
                }
                candidates.sort();
                candidates.dedup();
                let all_effects: Vec<Oid> = candidates
                    .iter()
                    .copied()
                    .filter(|e| !runtime_provided(self, *e))
                    .collect();
                if all_effects.is_empty() && !candidates.is_empty() {
                    return terr(runtime_msg(self, candidates[0]));
                }
                let holds_all: Vec<Oid> = all_effects
                    .iter()
                    .copied()
                    .filter(|e| op_names.iter().all(|op| declares(self, *e, *op)))
                    .collect();
                let covered: Vec<Oid> = holds_all
                    .iter()
                    .copied()
                    .filter(|e| {
                        self.find_effect(*e)
                            .is_some_and(|i| i.ef_ops.iter().all(|(op, _)| op_names.contains(op)))
                    })
                    .collect();
                match covered.as_slice() {
                    [e] => *e,
                    [] => match holds_all.first() {
                        Some(e) => {
                            let info = self.find_effect(*e).expect("エフェクト");
                            let missing: Vec<String> = info
                                .ef_ops
                                .iter()
                                .filter(|(op, _)| !op_names.contains(op))
                                .map(|(op, _)| self.display_of(*op))
                                .collect();
                            return terr(format!(
                                "ハンドラが操作を網羅していません: {} の {} が漏れています",
                                self.display_of(*e),
                                missing.join(", ")
                            ));
                        }
                        None => {
                            let names: Vec<String> =
                                op_names.iter().map(|o| self.display_of(*o)).collect();
                            return terr(format!(
                                "この操作の組を宣言するエフェクトがありません: {}",
                                names.join(", ")
                            ));
                        }
                    },
                    es => {
                        let names: Vec<String> = es.iter().map(|e| self.display_of(*e)).collect();
                        return terr(format!(
                            "handle の対象エフェクトが曖昧です({})。{}.{} のように修飾してください",
                            names.join(", "),
                            self.display_of(es[0]),
                            self.display_of(op_names[0])
                        ));
                    }
                }
            }
        };
        let target_info = self.find_effect(target).expect("対象のエフェクト");
        for (op, _, _, c) in &ops {
            if !target_info.ef_ops.iter().any(|(o, _)| o == op) {
                return Err(Fail::TypeAt(
                    c.pat.meta.span,
                    format!(
                        "操作 {} はエフェクト {} に属しません",
                        self.display_of(*op),
                        self.display_of(target)
                    ),
                ));
            }
        }
        for (op, _) in &target_info.ef_ops {
            if !op_names.contains(op) {
                return terr(format!(
                    "ハンドラが操作を網羅していません: {} の {} が漏れています",
                    self.display_of(target),
                    self.display_of(*op)
                ));
            }
        }
        // 操作節の引数を精緻化し、ガードがなく、引数のパターンが必ず一致する節(`total`)かどうかを調べる。
        struct OpClause<'a> {
            op: Oid,
            args: &'a [CtorArgPat],
            c: &'a Clause,
            env2: Env,
            op_ret: Ty,
            total: bool,
        }
        let mut op_clauses: Vec<OpClause> = Vec::new();
        for (op, _, args, c) in &ops {
            let scheme = target_info
                .ef_ops
                .iter()
                .find(|(o, _)| o == op)
                .expect("操作")
                .1;
            let inst = self.instantiate(level, scheme)?;
            let inst = self.repr(inst);
            let (args_row, op_ret) = match self.node(inst) {
                TyNode::Arrow(a, r, _) => (a, r),
                _ => return bug("操作の型スキームが矢印型ではありません"),
            };
            let full = format!("{}.{}", self.name_of(target), self.name_of(*op));
            let fo = self.intern(&full);
            let res = if self.is_never(op_ret) {
                Resolved::NeverOp(fo)
            } else {
                Resolved::Op(fo)
            };
            self.set_resolved(c.meta.id, res);
            let ar = self.repr(args_row);
            let param_tys: Vec<Ty> = match self.node(ar) {
                TyNode::Record(row) => self.row_fields(row).0.into_iter().map(|(_, t)| t).collect(),
                _ => Vec::new(),
            };
            let chk = (|| -> R<()> {
                if args.len() != param_tys.len() {
                    return terr(format!(
                        "操作 {} は {} 引数です(節には {} 個書かれています)",
                        self.display_of(*op),
                        param_tys.len(),
                        args.len()
                    ));
                }
                if args.iter().any(|a| a.label.is_some()) {
                    return terr("操作節の引数にラベルは書けません");
                }
                Ok(())
            })();
            at(c.pat.meta.span, chk)?;
            let mut seen = Vec::new();
            let mut env2 = env.clone();
            for (a, t) in args.iter().zip(param_tys.iter()) {
                env2 = self.elab_pat(&env2, level, &mut seen, *t, &a.pat)?;
            }
            let total = c.guard.is_none() && {
                let pats: Vec<&Pat> = args.iter().map(|a| &a.pat).collect();
                self.ex_missing_pats(&pats, &param_tys)?
            };
            op_clauses.push(OpClause {
                op: *op,
                args,
                c,
                env2,
                op_ret,
                total,
            });
        }
        for (op, _) in &target_info.ef_ops {
            let mine: Vec<&OpClause> = op_clauses.iter().filter(|oc| oc.op == *op).collect();
            if !mine.iter().any(|oc| oc.total) {
                let arity = mine.first().map_or(0, |oc| oc.args.len());
                let dop = self.display_of(*op);
                return terr(format!(
                    "操作 {dop} には、ガードがなく、どんな引数にも一致する節がありません(どの節にも一致しなかった操作を外側のハンドラへ回す規則はありません)。ガードのない case {dop}({}) を最後に置いてください",
                    vec!["_"; arity].join(", ")
                ));
            }
        }
        let mut seen_total: Vec<Oid> = Vec::new();
        for oc in &op_clauses {
            if seen_total.contains(&oc.op) {
                let m = format!(
                    "操作 {} の節は到達できません(前の節が既に何も漏らしません)",
                    self.display_of(oc.op)
                );
                self.warn(m);
            }
            if oc.total && !seen_total.contains(&oc.op) {
                seen_total.push(oc.op);
            }
        }
        let u = self.t_unit;
        let beff = self.extend(target, u, eff);
        let body_ty = self.elab_exp(env, level, beff, body)?;
        let tres = self.new_var(level);
        match rets.as_slice() {
            [(p, c)] => {
                self.set_resolved(c.meta.id, Resolved::ReturnClause);
                if let Some(g) = &c.guard {
                    return Err(Fail::TypeAt(
                        g.meta.span,
                        "return 節にガードは書けません".into(),
                    ));
                }
                let mut seen = Vec::new();
                let mut env1 = env.clone();
                env1.resume_ty = None;
                env1.no_resume = Some(NoResume::ReturnClause);
                let env2 = self.elab_pat(&env1, level, &mut seen, body_ty, p)?;
                let tb = self.elab_exp(&env2, level, eff, &c.body)?;
                self.unify(tb, tres)?;
                if !irrefutable_pat(p) {
                    self.ex_queue(vec![((*p).clone(), false)], body_ty);
                }
            }
            _ => self.unify(body_ty, tres)?,
        }
        if let [c] = cancels.as_slice() {
            self.set_resolved(c.meta.id, Resolved::CancelClause);
            if let Some(g) = &c.guard {
                return Err(Fail::TypeAt(
                    g.meta.span,
                    "cancel 節にガードは書けません".into(),
                ));
            }
            let mut env2 = env.clone();
            env2.resume_ty = None;
            env2.no_resume = Some(NoResume::CancelClause);
            let tb = self.elab_exp(&env2, level, eff, &c.body)?;
            let u = self.t_unit;
            self.unify(tb, u)?;
        }
        for oc in &op_clauses {
            if let Some(g) = &oc.c.guard {
                let mut eg = oc.env2.clone();
                eg.resume_ty = None;
                eg.no_resume = Some(NoResume::Guard);
                let tg = self.elab_exp(&eg, level, eff, g)?;
                let b = self.t_boolean;
                self.unify(tg, b)?;
            }
            let never = self.is_never(oc.op_ret);
            let mut e2 = oc.env2.clone();
            if never {
                e2.resume_ty = None;
                e2.no_resume = Some(NoResume::NeverClause(oc.op));
            } else {
                e2.resume_ty = Some((oc.op_ret, tres));
                e2.no_resume = None;
            }
            if !never {
                self.check_resume_static(false, &oc.c.body)?;
            }
            let tb = self.elab_exp(&e2, level, eff, &oc.c.body)?;
            self.unify(tb, tres)?;
        }
        Ok(tres)
    }

    /// 組み込みの型クラス `cls` のメソッド `m` の型を返す(Diktor の `method_scheme` に対応する)。
    fn method_scheme(&mut self, cls: &str, m: &str) -> R<Ty> {
        let c = self.intern(cls);
        match self.find_class(c) {
            Some(ci) => match ci.ci_methods.iter().find(|(n, _)| n == m) {
                Some((_, t)) => Ok(*t),
                None => bug(format!("組み込みクラス {cls} にメソッド {m} がありません")),
            },
            None => bug(format!("組み込みクラス {cls} が未登録です")),
        }
    }

    /// 型パラメータ `tp` に書いた制約の型クラスを解決して返す(Diktor の `class_names_of` に対応する)。
    pub(crate) fn class_names_of(&mut self, tp: &TypeParam) -> R<Vec<Oid>> {
        let mut out = Vec::new();
        for li in self.constraint_classes(tp)? {
            let s = show_long_id(li);
            let o = self.intern(&s);
            let c = self.resolve_class(o);
            if self.find_class(c).is_none() {
                return terr(format!("未知のクラス: {s}"));
            }
            if self.reserved_predicate(c) {
                return terr(format!(
                    "{s} は予約されたリテラル述語です(制約には書けません、D8)"
                ));
            }
            out.push(c);
        }
        Ok(out)
    }

    /// 型パラメータごとにスコーレム定数を作る(Diktor の `make_rigids` に対応する)。
    /// スコーレム定数は、型パラメータを固定した定数で、コードでは `Rigid` と書く。
    /// 型パラメータの名前、型、セルの組の並びを返す。
    ///
    /// `kinds` は、呼び出し元が先に決めたカインドの並びである。
    /// 型エイリアスの表のカインドと、インスタンスの対象の型構成子の引数のカインドを渡す。
    /// 渡さなければ、型パラメータごとに [`Tc::fn_kind`] で決める。
    pub(crate) fn make_rigids(
        &mut self,
        kinds: Option<&[Kind]>,
        level: i32,
        tparams: &[TypeParam],
    ) -> R<Vec<(String, Ty, Cell)>> {
        let kinds: Vec<Kind> = match kinds {
            Some(ks) if ks.len() == tparams.len() => ks.to_vec(),
            _ => {
                let mut ks = Vec::new();
                for tp in tparams {
                    ks.push(self.fn_kind(tp)?);
                }
                ks
            }
        };
        let mut out = Vec::new();
        for (tp, kind) in tparams.iter().zip(kinds) {
            let classes = self.class_names_of(tp)?;
            let r = self.new_rigid_ref(kind, classes, level);
            if let TVar::Rigid(i) = self.cell(r) {
                let vid = i.vid;
                self.rigid_tparams.insert(vid, tp.name.clone());
            }
            let t = self.tvar(r);
            out.push((tp.name.clone(), t, r));
        }
        Ok(out)
    }

    /// スコーレム定数を、一般化された型変数に変える(Diktor の `release_rigids` に対応する)。
    pub(crate) fn release_rigids(&mut self, rigids: &[(String, Ty, Cell)]) -> R<()> {
        for (_, _, r) in rigids {
            if let TVar::Rigid(i) = self.cell(*r).clone() {
                self.default_kind(i.vkind)?;
                self.set_tv(*r, TVar::Generic(i));
            }
        }
        Ok(())
    }
}

fn check_no_hole(t: &TypeExp) -> R<()> {
    match t.kind {
        TypeExpKind::Hole => {
            terr("_ はこの位置では使えません(インスタンスの対象の型の List[_] 専用)")
        }
        _ => Ok(()),
    }
}
