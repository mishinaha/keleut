//! 名前の有効範囲、再帰群、呼び出しの実引数で共有する行を、その範囲の検査後に閉じる。
//!
//! たとえば未注釈の `p.go` に `@ {}` を要求した後に `@ Console` を要求しても、
//! 使用時に行を開く規則で後者だけを通してはならない。
//! 群の宣言と外側の変数を、検査中に新しく作る変数とレベルで区別する。

use super::{Fail, KView, R, Tc, Ty, TyNode, VarInfo, guard};
use crate::pos::Span;

/// 行の等式をまとめて確認する範囲。
#[derive(Clone, Copy)]
pub(super) enum RowScope {
    RecGroup,
    Arguments,
    Body,
}

impl RowScope {
    pub(super) fn failure(self, loc: Option<Span>, mut msg: String) -> Fail {
        msg.push_str(match self {
            Self::Body => {
                "(推論中の関数の行は本体の中で共有します。引数か値の型に行を明記してください。LangSpec §13.2)"
            }
            Self::RecGroup => {
                "(再帰群で推論中の行は群全体で共有します。関数や引数の型に行を明記してください。LangSpec §6.3)"
            }
            Self::Arguments => {
                "(同じ呼び出しの実引数で推論中の行を共有します。渡す関数の型に行を明記してください。LangSpec §13.2)"
            }
        });
        match loc {
            Some(span) => Fail::TypeAt(span, msg),
            None => Fail::Type(msg),
        }
    }
}

#[derive(Clone)]
pub(super) struct Closing {
    scope: RowScope,
    level: i32,
    tails: Vec<(Ty, Option<Span>)>,
}

impl Tc {
    /// 内側で失敗した場合も、保留先を必ず元に戻す。
    /// 外側の変数と後から合流した末尾は、外側の範囲で改めて保留する。
    pub(super) fn with_rows<T>(
        &mut self,
        scope: RowScope,
        level: i32,
        check: impl FnOnce(&mut Self, i32) -> R<T>,
    ) -> R<T> {
        self.closing.push(Closing {
            scope,
            level,
            tails: Vec::new(),
        });
        let result = check(self, level + 1);
        let group = self.closing.pop().unwrap();
        let result = result?;
        for (tail, loc) in group.tails {
            let old = std::mem::replace(&mut self.shared.position, loc);
            let r = self.unify(self.row_empty, tail);
            self.shared.position = old;
            if let Err(Fail::Type(msg)) = r {
                self.advice.effect_conflict = true;
                return Err(scope.failure(loc, msg));
            }
            r?;
        }
        Ok(result)
    }

    /// 閉じた行を代入する時だけ、末尾と空の行の等式を保留する。
    /// 新しい末尾は元の変数と同じレベルなので、内側の束縛では一般化されない。
    pub(super) fn postpone_closing(&mut self, i: &VarInfo, t: Ty) -> R<Ty> {
        if self.closing.last().is_none_or(|g| i.vlevel > g.level) {
            return Ok(t);
        }
        if matches!(self.kview(i.vkind), KView::EffRow) {
            self.postpone_tail(i.vlevel, t)
        } else {
            self.postpone_in_type(i.vlevel, t)
        }
    }

    fn postpone_tail(&mut self, level: i32, row: Ty) -> R<Ty> {
        let (_, end) = self.row_fields(row);
        if !self.is_row_empty(end) {
            return Ok(row);
        }
        // この変数を共有する最も外側の範囲で 1 回だけ閉じる。
        let owner = self.closing.partition_point(|g| g.level < level);
        let tail = self.new_eff_var(level);
        self.closing[owner].tails.push((tail, self.shared.position));
        self.row_append(row, tail)
    }

    /// `p.go` より先に `p` 全体を渡す場合も同じ規則になるよう、型の中の行も調べる。
    /// 閉じた行がなければ元の型を共有し、データの行には等式を加えない。
    fn postpone_in_type(&mut self, level: i32, t: Ty) -> R<Ty> {
        guard()?;
        let r = self.repr(t);
        match self.node(r) {
            TyNode::Var(_) | TyNode::RowEmpty => {}
            TyNode::Con(n, args) => {
                if args.is_empty() {
                    return Ok(t);
                }
                let mut kinds = self.con_param_kinds(n);
                let mut changed = None;
                for (idx, &arg) in args.iter().enumerate() {
                    let a = match self.next_param_kind(&mut kinds) {
                        Some(KView::EffRow) => self.postpone_tail(level, arg)?,
                        _ => self.postpone_in_type(level, arg)?,
                    };
                    if a != arg {
                        changed.get_or_insert_with(|| args.to_vec())[idx] = a;
                    }
                }
                if let Some(args) = changed {
                    return Ok(self.con(n, args));
                }
            }
            TyNode::App(f, a) => {
                let f2 = self.postpone_in_type(level, f)?;
                let a2 = self.postpone_in_type(level, a)?;
                if (f2, a2) != (f, a) {
                    return Ok(self.tapp(f2, a2));
                }
            }
            TyNode::Arrow(p, r, e) => {
                let p2 = self.postpone_in_type(level, p)?;
                let r2 = self.postpone_in_type(level, r)?;
                let e2 = self.postpone_tail(level, e)?;
                if (p2, r2, e2) != (p, r, e) {
                    return Ok(self.arrow(p2, r2, e2));
                }
            }
            TyNode::Record(row) | TyNode::Variant(row) => {
                let row2 = self.postpone_in_type(level, row)?;
                if row2 != row {
                    return Ok(if matches!(self.node_ref(r), TyNode::Record(_)) {
                        self.record(row2)
                    } else {
                        self.variant(row2)
                    });
                }
            }
            TyNode::RowExtend(l, f, rest) => {
                let f2 = self.postpone_in_type(level, f)?;
                let rest2 = self.postpone_in_type(level, rest)?;
                if (f2, rest2) != (f, rest) {
                    return Ok(self.extend(l, f2, rest2));
                }
            }
        }
        Ok(t)
    }

    /// 等式の検査より前に失敗しても、実際に衝突した行が共有されていれば案内する。
    pub(super) fn conflicting_scope(&mut self, x: Ty, y: Ty) -> Option<RowScope> {
        if self.closing.is_empty() {
            return None;
        }
        let a = self.row_tail_var(x);
        let b = self.row_tail_var(y);
        for g in (0..self.closing.len()).rev() {
            for idx in (0..self.closing[g].tails.len()).rev() {
                let r = self.repr(self.closing[g].tails[idx].0);
                if let Some(v) = self.var_cell(r)
                    && (a == Some(v) || b == Some(v))
                {
                    return Some(self.closing[g].scope);
                }
            }
        }
        None
    }
}
