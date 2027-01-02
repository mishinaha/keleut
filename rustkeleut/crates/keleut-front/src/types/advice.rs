//! 型検査に失敗したときだけ、実際に型注釈を挿入して候補を確かめる。
//!
//! `Observe` で名前と使用箇所を調べ、`Verify` で候補を一つずつ試す。
//! 宣言を越えた推論を許すのは、未確定の型を調べる `Observe` だけである。
//! 候補の検証は普通の型検査で行う。プログラムは実行しない。

use super::fx::HashMap;
use super::{Emit, Env, Fail, Tc, Ty, TyNode, display};
use crate::actions::Ctx;
use crate::ast::{Decl, DeclKind, LetBinding, Pat, PatKind, TypeExp};
use crate::pos::{Files, Span};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Site {
    Parameter,
    Value,
    Pattern,
    Signature,
}

#[derive(Clone, Copy)]
pub(super) enum Target {
    Weak(Span),
    Rows,
    Recursive,
}

#[derive(Clone)]
struct Binder {
    site: Site,
    name: String,
    span: Span,
    ty: Ty,
    uses: Vec<Span>,
}

#[derive(Default, Clone)]
struct Trace {
    binders: Vec<Binder>,
    indices: HashMap<(String, Ty), usize>,
}

#[derive(Clone)]
enum Mode {
    Observe(Target, Trace),
    Verify {
        site: Site,
        span: Span,
        name: String,
        annotation: TypeExp,
        applied: bool,
    },
}

#[derive(Default, Clone)]
pub(super) struct Advice {
    pub weak: Option<Span>,
    pub effect_conflict: bool,
    mode: Option<Box<Mode>>,
}

impl Advice {
    pub fn finding_type(&self) -> bool {
        matches!(
            self.mode.as_deref(),
            Some(Mode::Observe(Target::Weak(_), _))
        )
    }

    fn remember(&mut self, site: Site, name: &str, span: Span, ty: Ty) {
        let Some(Mode::Observe(target, trace)) = self.mode.as_deref_mut() else {
            return;
        };
        let keep = match target {
            Target::Weak(w) => matches!(site, Site::Value | Site::Pattern) && span == *w,
            Target::Rows => matches!(site, Site::Parameter | Site::Value),
            Target::Recursive => site == Site::Signature,
        };
        if keep {
            trace
                .indices
                .insert((name.to_owned(), ty), trace.binders.len());
            trace.binders.push(Binder {
                site,
                name: name.to_owned(),
                span,
                ty,
                uses: Vec::new(),
            });
        }
    }

    /// 同名の変数を区別するため、具体化前の型も照合する。詳細表示用に最初の 2 箇所を残す。
    pub fn use_at(&mut self, name: &str, ty: Ty, span: Span) {
        if let Some(Mode::Observe(_, trace)) = self.mode.as_deref_mut()
            && let Some(&index) = trace.indices.get(&(name.to_owned(), ty))
            && let Some(b) = trace.binders.get_mut(index)
            && b.uses.len() < 2
        {
            b.uses.push(span);
        }
    }

    fn patch(&mut self, which: Site, p: &Pat) -> Option<TypeExp> {
        if let Some(Mode::Verify {
            site,
            span,
            name,
            annotation,
            applied,
        }) = self.mode.as_deref_mut()
            && which == *site
            && p.meta.span == *span
            && (which == Site::Pattern || matches!(&p.kind, PatKind::Var(x) if name == x))
        {
            *applied = true;
            return Some(annotation.clone());
        }
        None
    }

    pub fn parameter(&mut self, ty: Ty, p: &Pat) -> Option<Pat> {
        if let PatKind::Var(x) = &p.kind {
            self.remember(Site::Parameter, x, p.meta.span, ty);
            let t = self.patch(Site::Parameter, p)?;
            return Some(Pat {
                meta: p.meta,
                kind: PatKind::Annot(Box::new(p.clone()), t),
            });
        }
        None
    }

    pub fn value(&mut self, b: &LetBinding, ty: Ty) {
        if b.params.is_none()
            && b.ret.is_none()
            && let PatKind::Var(x) = &b.name.kind
        {
            self.remember(Site::Value, x, b.name.meta.span, ty);
        }
    }

    pub fn value_type(&mut self, b: &LetBinding) -> Option<TypeExp> {
        let site = if matches!(b.name.kind, PatKind::Var(_)) {
            Site::Value
        } else {
            Site::Pattern
        };
        self.patch(site, &b.name)
    }

    pub fn pattern(&mut self, b: &LetBinding, ty: Ty) {
        if b.ret.is_none() && !matches!(b.name.kind, PatKind::Var(_) | PatKind::Wildcard) {
            self.remember(Site::Pattern, "", b.name.meta.span, ty);
        }
    }

    pub fn recursive(&mut self, b: &LetBinding, unit: Ty) {
        if !b.is_pub
            && !b.tparams.is_empty()
            && b.ret.is_some()
            && b.eff.is_none()
            && b.params
                .as_ref()
                .is_some_and(|ps| ps.iter().all(|p| matches!(p.kind, PatKind::Annot(..))))
            && let PatKind::Var(x) = &b.name.kind
        {
            self.remember(Site::Signature, x, b.name.meta.span, unit);
        }
    }

    pub fn signature(&mut self, b: &LetBinding) -> Option<TypeExp> {
        self.patch(Site::Signature, &b.name)
    }
}

pub(super) fn eligible(node: &Decl) -> bool {
    matches!(
        node.kind,
        DeclKind::Let(_) | DeclKind::LetRec(_) | DeclKind::Exp(_)
    )
}

fn parse_type(text: &str) -> Option<TypeExp> {
    let src = format!("let value: {text} = ()");
    let mut input = super::check::parse_unit(
        &mut Ctx::new(256),
        &mut Files::new(),
        "<annotation>",
        src.as_bytes(),
    )
    .ok()?;
    if input.decls.len() == 1
        && let DeclKind::Let(b) = input.decls.pop()?.kind
    {
        return b.ret;
    }
    None
}

impl Tc {
    /// レコードのフィールドや高階関数の内側も含め、純粋な関数を渡せるか試す。
    /// 型のコピーに使うノード数を制限し、元の型変数には書き込まない。
    fn pure_functions(&mut self, t: Ty) -> Option<String> {
        fn visit(tc: &mut Tc, t: Ty, budget: &mut usize, arrow: &mut bool) -> Option<Ty> {
            *budget = budget.checked_sub(1)?;
            let t = tc.repr(t);
            Some(match tc.node(t) {
                TyNode::Arrow(p, r, _) => {
                    *arrow = true;
                    let p = visit(tc, p, budget, arrow)?;
                    let r = visit(tc, r, budget, arrow)?;
                    tc.arrow(p, r, tc.row_empty)
                }
                TyNode::Record(row) => {
                    let (fields, _) = tc.row_fields(row);
                    if fields.len() > *budget {
                        return None;
                    }
                    let mut row = tc.row_empty;
                    for (label, ty) in fields.into_iter().rev() {
                        let f = visit(tc, ty, budget, arrow)?;
                        row = tc.extend(label, f, row);
                    }
                    tc.record(row)
                }
                _ => t,
            })
        }
        let mut arrow = false;
        let copy = visit(self, t, &mut 64, &mut arrow)?;
        if arrow {
            self.annotation_text(copy)
        } else {
            None
        }
    }

    fn candidates(&mut self, target: Target, b: &Binder) -> Vec<String> {
        if b.site == Site::Signature {
            return vec!["{}".to_owned()];
        }
        let t = self.repr(b.ty);
        if matches!(self.node(t), TyNode::Arrow(..) | TyNode::Record(_)) {
            let pure = self.pure_functions(t);
            let exact =
                if matches!(target, Target::Rows) && matches!(self.node(t), TyNode::Record(_)) {
                    None
                } else {
                    self.annotation_text(t)
                };
            let second = exact.filter(|s| Some(s) != pure.as_ref());
            pure.into_iter().chain(second).collect()
        } else if matches!(target, Target::Weak(_)) {
            self.annotation_text(t).into_iter().collect()
        } else {
            Vec::new()
        }
    }

    fn describe_edit(&self, b: &Binder, text: &str) -> String {
        let x = display(&b.name);
        let name = x.rsplit('.').next().unwrap_or(x);
        let pos = |s: Span| self.shared.files.show(s.start);
        let what = match b.site {
            Site::Parameter => format!("の仮引数を {name}: {text} と書けます"),
            Site::Pattern => format!("の分解パターンの直後に : {text} と書けます"),
            Site::Value => format!("の宣言に {name}: {text} と書けます"),
            Site::Signature => format!(
                "の {name} の返り値の型の後に @ {text} を追加すると、再帰群の中でも多相に使えます"
            ),
        };
        let mut msg = format!("\n  修正候補（再検査済み）: {} {what}。", pos(b.span));
        if self.type_details && !b.uses.is_empty() {
            let uses = b
                .uses
                .iter()
                .copied()
                .map(pos)
                .collect::<Vec<_>>()
                .join("、");
            msg.push_str(&format!("\n  {name} の使用箇所: {uses}"));
        }
        msg
    }

    /// 宣言表を変更しない区間だけを、同じ名前環境から型検査し直す。
    /// 一時的な型やノードへの書き込みを捨ててから次の候補に移る。
    fn probe<T>(
        &mut self,
        mode: Mode,
        base: &Env,
        eff: Ty,
        nodes: &[Decl],
        finish: impl FnOnce(&mut Tc, bool) -> T,
    ) -> T {
        let mark = self.snapshot();
        self.start_input();
        self.type_details = false;
        self.advice.mode = Some(Box::new(mode));
        self.collect_later_decls(nodes);
        let mut env = base.clone();
        let mut success = true;
        for node in nodes {
            match self.step(&env, eff, node, Emit::None) {
                Ok(next) => env = next,
                Err(_) => {
                    success = false;
                    break;
                }
            }
        }
        if success && self.advice.finding_type() {
            success = self.default_numerics().is_ok();
        }
        let result = finish(self, success);
        self.rollback(mark);
        result
    }

    pub(super) fn with_advice(
        &mut self,
        error: Fail,
        target: Target,
        base: &Env,
        eff: Ty,
        nodes: &[Decl],
    ) -> Fail {
        let Fail::TypeAt(span, mut msg) = error else {
            return error;
        };
        let end = nodes
            .iter()
            .position(|d| !eligible(d))
            .unwrap_or(nodes.len());
        let nodes = &nodes[..end];
        let edits = self.probe(
            Mode::Observe(target, Trace::default()),
            base,
            eff,
            nodes,
            |tc, _| {
                let mut edits = Vec::new();
                if let Some(Mode::Observe(_, trace)) = tc.advice.mode.take().map(|m| *m) {
                    let mut binders = trace.binders;
                    // 宣言に近く、繰り返し使われている名前を先に試す。
                    binders.reverse();
                    binders.sort_by_key(|b| b.uses.len() < 2);
                    for b in binders {
                        for text in tc.candidates(target, &b) {
                            edits.push((b.clone(), text));
                            if edits.len() == 6 {
                                return edits;
                            }
                        }
                    }
                }
                edits
            },
        );
        for (b, text) in edits {
            let Some(annotation) = parse_type(&text) else {
                continue;
            };
            let mode = Mode::Verify {
                site: b.site,
                span: b.span,
                name: b.name.clone(),
                annotation,
                applied: false,
            };
            if self.probe(mode, base, eff, nodes, |tc, success| {
                success
                    && matches!(
                        tc.advice.mode.as_deref(),
                        Some(Mode::Verify { applied: true, .. })
                    )
            }) {
                if b.site == Site::Signature {
                    // 接尾辞を付けても群の中では単相なので、検証できた修正に絞って案内する。
                    msg = format!(
                        "{} を再帰群の中で多相に使うには、エフェクト行まで書いてください(LangSpec §6.3)",
                        display(&b.name)
                    );
                }
                msg.push_str(&self.describe_edit(&b, &text));
                break;
            }
        }
        Fail::TypeAt(span, msg)
    }
}
