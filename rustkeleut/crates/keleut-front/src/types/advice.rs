//! 型検査に失敗したときだけ、実際に型注釈を挿入して候補を確かめる。
//!
//! `Observe` で名前と使用箇所を調べ、`Verify` で候補を一つずつ試す。
//! 宣言を越えた推論を許すのは、未確定の型を調べる `Observe` だけである。
//! 候補の検証は普通の型検査で行う。プログラムは実行しない。

use super::fx::HashMap;
use super::{Emit, Env, Fail, KView, TVar, Tc, Ty, TyNode, display};
use crate::actions::Ctx;
use crate::ast::{Decl, DeclKind, LetBinding, Pat, PatKind, TypeExp, TypeExpKind};
use crate::pos::{Files, Span};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Site {
    Parameter,
    Value,
    Pattern,
    Signature { arrow: bool },
}

fn signature_site(b: &LetBinding) -> Site {
    Site::Signature {
        arrow: b
            .ret
            .as_ref()
            .is_some_and(|t| matches!(t.kind, TypeExpKind::Arrow(..))),
    }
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
    pub partial_signature: bool,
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
        self.record(site, name, span, ty, false);
    }

    fn record(&mut self, site: Site, name: &str, span: Span, ty: Ty, rec_param: bool) {
        let Some(Mode::Observe(target, trace)) = self.mode.as_deref_mut() else {
            return;
        };
        let keep = match target {
            Target::Weak(w) => matches!(site, Site::Value | Site::Pattern) && span == *w,
            Target::Rows => !rec_param && matches!(site, Site::Parameter | Site::Value),
            Target::Recursive => matches!(site, Site::Signature { .. }) || rec_param,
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

    /// 再帰群内の参照のために完全なシグネチャを組み立てるときも、同じ仮引数の型を使う。
    pub fn parameter_type(&mut self, p: &Pat) -> Option<TypeExp> {
        self.patch(Site::Parameter, p)
    }

    pub fn parameter(&mut self, ty: Ty, p: &Pat) -> Option<Pat> {
        if let PatKind::Var(x) = &p.kind {
            self.remember(Site::Parameter, x, p.meta.span, ty);
            let t = self.parameter_type(p)?;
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

    /// 行か仮引数の型を 1 つ書けば完全なシグネチャになる束縛を記録する。
    pub fn recursive(&mut self, b: &LetBinding, ps: &[Pat], args: &[Ty], pre: Ty) {
        if b.is_pub || b.tparams.is_empty() || b.ret.is_none() {
            return;
        }
        let mut missing = ps
            .iter()
            .zip(args)
            .filter(|(p, _)| !matches!(p.kind, PatKind::Annot(..)));
        let first = missing.next();
        if missing.next().is_some() {
            return;
        }
        if let (PatKind::Var(x), None, None) = (&b.name.kind, &b.eff, first) {
            self.partial_signature = true;
            self.remember(signature_site(b), x, b.name.meta.span, pre);
        } else if let Some((p, &ty)) = first
            && b.eff.is_some()
            && let PatKind::Var(x) = &p.kind
        {
            self.partial_signature = true;
            self.record(Site::Parameter, x, p.meta.span, ty, true);
        }
    }

    pub fn signature(&mut self, b: &LetBinding) -> Option<TypeExp> {
        self.patch(signature_site(b), &b.name)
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
    /// 判明したラベルを残し、未確定の行の末尾だけを閉じる。値の型やリージョンは推測しない。
    /// 関数については純粋な引数も試す。共有した型を展開するので、表示する前に大きさを制限する。
    fn annotation(&mut self, t: Ty, pure: bool) -> Option<String> {
        fn visit(
            tc: &mut Tc,
            t: Ty,
            pure: bool,
            budget: &mut usize,
            arrow: &mut bool,
        ) -> Option<Ty> {
            *budget = budget.checked_sub(1)?;
            let t = tc.repr(t);
            Some(match tc.node(t) {
                TyNode::Var(v) => {
                    let TVar::Unbound(i) = tc.cell(v) else {
                        return None;
                    };
                    if !matches!(
                        tc.kview(i.vkind),
                        KView::EffRow | KView::RecordRow | KView::VariantRow
                    ) {
                        return None;
                    }
                    tc.row_empty
                }
                TyNode::App(..) => return None,
                TyNode::Con(c, args) => {
                    let args = args
                        .iter()
                        .map(|&a| visit(tc, a, pure, budget, arrow))
                        .collect::<Option<_>>()?;
                    tc.con(c, args)
                }
                TyNode::Arrow(p, r, eff) => {
                    *arrow = true;
                    let p = visit(tc, p, pure, budget, arrow)?;
                    let r = visit(tc, r, pure, budget, arrow)?;
                    let eff = if pure {
                        tc.row_empty
                    } else {
                        visit(tc, eff, pure, budget, arrow)?
                    };
                    tc.arrow(p, r, eff)
                }
                TyNode::Record(row) => {
                    let row = visit(tc, row, pure, budget, arrow)?;
                    tc.record(row)
                }
                TyNode::Variant(row) => {
                    let row = visit(tc, row, pure, budget, arrow)?;
                    tc.variant(row)
                }
                TyNode::RowEmpty => t,
                TyNode::RowExtend(label, field, tail) => {
                    let field = visit(tc, field, pure, budget, arrow)?;
                    let tail = visit(tc, tail, pure, budget, arrow)?;
                    tc.extend(label, field, tail)
                }
            })
        }
        let mut arrow = false;
        let copy = visit(self, t, pure, &mut 64, &mut arrow)?;
        if pure && !arrow {
            return None;
        }
        self.annotation_text(copy)
    }

    fn candidates(&mut self, target: Target, b: &Binder) -> Vec<String> {
        let t = self.repr(b.ty);
        if matches!(b.site, Site::Signature { .. })
            && let TyNode::Arrow(_, _, eff) = self.node(t)
        {
            // ほかの本体から制約が付くこともある。純粋な行、判明したラベルの順で試す。
            let mut texts = vec!["{}".to_owned()];
            texts.extend(self.annotation(eff, false).filter(|s| s != "{}"));
            return texts;
        }
        if matches!(self.node(t), TyNode::Arrow(..) | TyNode::Record(_)) {
            let pure = self.annotation(t, true);
            let exact =
                if matches!(target, Target::Rows) && matches!(self.node(t), TyNode::Record(_)) {
                    None
                } else {
                    self.annotation(t, false)
                };
            let second = exact.filter(|s| Some(s) != pure.as_ref());
            pure.into_iter().chain(second).collect()
        } else if matches!(target, Target::Weak(_) | Target::Recursive) {
            self.annotation(t, false).into_iter().collect()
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
            Site::Signature { arrow } => {
                let where_ = if arrow {
                    "の返り値の型を括弧で囲み、その後に"
                } else {
                    "の返り値の型の後に"
                };
                format!("の {name} {where_} @ {text} を追加すると、再帰群の中でも多相に使えます")
            }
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
                if matches!(b.site, Site::Signature { .. }) {
                    // 接尾辞を付けても群の中では単相なので、検証できた修正に絞って案内する。
                    msg = format!(
                        "{} を再帰群の中で多相に使うには、エフェクト行まで書いてください(LangSpec §6.3)",
                        display(&b.name)
                    );
                } else if b.site == Site::Parameter && matches!(target, Target::Recursive) {
                    msg = format!(
                        "再帰群の中で多相に使うには、仮引数 {} にも型が必要です(LangSpec §6.3)",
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
