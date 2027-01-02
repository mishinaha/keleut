//! 共有する行の最初の制約を追う(Diktor の `Unify.Shared_rows`)。
//!
//! 型のリンクは代表へ向けて圧縮するので、どの束縛から来た変数かを別の表に覚える。
//! 未確定の変数どうしを結んだときは、両方の束縛を代表へ移す。ラベルが加わるか、
//! 空の行か注釈で固定した行に一致したときに、各束縛の変数からその位置を引けるようにする。
//! 永続マップなので REPL は入力前の根を保存すればよい。

use super::elab::pat_bindings;
use super::{Env, KView, Oid, R, TVar, Tc, Ty, TyNode, display, pmap::PMap};
use crate::ast::{Exp, ExpKind, LetBinding, PatKind};
use crate::pos::{Files, Pos, Span};
use std::rc::Rc;

#[derive(Clone)]
pub(super) struct Origin {
    id: Oid,
    name: Rc<str>,
    bound: Pos,
    variable: Option<Rc<str>>,
    kind: KView,
}

#[derive(Clone)]
enum Fact {
    Empty,
    Includes(Oid),
    Annotated,
}

#[derive(Clone)]
struct First {
    here: Pos,
    owner: Option<Rc<str>>,
    fact: Fact,
}

/// 同じ行に合流した変数の列。両端を持ち、列を走査せずに連結する。
#[derive(Clone)]
struct Group {
    head: Origin,
    last: Oid,
}

#[derive(Clone, Default)]
pub(super) struct SharedRows {
    pub files: Rc<Files>,
    /// 現在の代表から、元は別々に束縛された変数の列を引く。
    pending: PMap<Oid, Group>,
    /// 列の中の次の変数。変数が 1 つだけの間は項目を作らない。
    next: PMap<Oid, Origin>,
    /// 束縛時の変数から最初の制約を直接引く。
    decided: PMap<Oid, First>,
    events: Vec<(Origin, First)>,
    pub position: Option<Span>,
    owner: Option<Rc<str>>,
}

impl SharedRows {
    pub fn enter_binding(&mut self, b: &LetBinding) -> (Option<Span>, Option<Rc<str>>) {
        let name = match &b.name.kind {
            PatKind::Var(x) => Some(Rc::from(x.as_str())),
            _ => None,
        };
        (
            self.position.replace(b.body.meta.span),
            std::mem::replace(&mut self.owner, name),
        )
    }

    pub fn leave_binding(&mut self, old: (Option<Span>, Option<Rc<str>>)) {
        (self.position, self.owner) = old;
    }

    fn watch(
        &mut self,
        id: Oid,
        x: &str,
        bound: Pos,
        kind: KView,
        variable: Option<String>,
    ) -> Origin {
        let name = display(x);
        if let Some(group) = self.pending.get(&id) {
            return group.head.clone();
        }
        let origin = Origin {
            id,
            name: Rc::from(name),
            bound,
            kind,
            variable: variable.map(Rc::from),
        };
        self.pending = self.pending.add(
            id,
            Group {
                head: origin.clone(),
                last: id,
            },
        );
        origin
    }

    fn move_to(&mut self, group: Group, target: Oid) {
        let group = if let Some(other) = self.pending.get(&target) {
            self.next = self.next.add(other.last, group.head);
            Group {
                head: other.head.clone(),
                last: group.last,
            }
        } else {
            group
        };
        self.pending = self.pending.add(target, group);
    }

    fn decide(&mut self, group: Group, first: First, details: bool) {
        let mut origin = group.head;
        loop {
            let id = origin.id;
            self.decided = self.decided.add(id, first.clone());
            if details {
                self.events.push((origin, first.clone()));
            }
            let Some(next) = self.next.get(&id).cloned() else {
                break;
            };
            self.next = self.next.remove(&id);
            origin = next;
        }
    }
}

impl Tc {
    /// 一般化の後、外側の矢印に残った行変数の追跡を始める。呼び出しの診断に使う。
    pub(super) fn watch_binding(&mut self, mut env: Env, b: &LetBinding) -> R<Env> {
        for (x, bound) in pat_bindings(&b.name) {
            let Some(&t) = env.values.get(x) else {
                continue;
            };
            self.advice.value(b, t);
            if self.type_details && self.has_unbound(t, false)? {
                // 詳細表示では局所名の型の中にあるデータの行も追う。
                for (var, k, id) in self.details(t, true)?.1 {
                    let kind = self.kview(k);
                    if matches!(kind, KView::EffRow | KView::RecordRow | KView::VariantRow) {
                        self.shared.watch(id, x, bound.start, kind, Some(var));
                    }
                }
            }
            let t = self.repr(t);
            let TyNode::Arrow(_, _, eff) = self.node(t) else {
                continue;
            };
            let Some(c) = self.row_tail_var(eff) else {
                continue;
            };
            let TVar::Unbound(i) = self.cell(c) else {
                continue;
            };
            let id = i.vid;
            let outer = self.shared.watch(id, x, bound.start, KView::EffRow, None);
            env.shared = env.shared.add(Rc::from(x), outer);
        }
        Ok(env)
    }

    /// 単一化か行の書き換えで単一化変数のリンクが決まった。
    pub(super) fn link_shared(&mut self, id: Oid, t: Ty) {
        let Some(group) = self.shared.pending.get(&id).cloned() else {
            return;
        };
        self.shared.pending = self.shared.pending.remove(&id);
        if let TyNode::Var(c) = self.node_ref(t)
            && let TVar::Unbound(other) = self.cell(*c)
        {
            self.shared.move_to(group, other.vid);
        } else if let Some(here) = self.shared.position {
            let fact = match self.node_ref(t) {
                TyNode::RowEmpty => Fact::Empty,
                TyNode::RowExtend(l, _, _) => Fact::Includes(*l),
                _ => Fact::Annotated,
            };
            let first = First {
                here: here.start,
                owner: self.shared.owner.clone(),
                fact,
            };
            self.shared.decide(group, first, self.type_details);
        }
    }

    fn requirement(&self, kind: KView, fact: &Fact) -> String {
        match fact {
            Fact::Empty if kind == KView::EffRow => "空の行 @ {}".to_string(),
            Fact::Empty => "空の行".to_string(),
            Fact::Includes(l) => {
                let prefix = match kind {
                    KView::RecordRow => "フィールド ",
                    KView::VariantRow => "ケース #",
                    _ => "",
                };
                format!("{prefix}{} を含む行", self.display_of(*l))
            }
            Fact::Annotated => "注釈で固定された行".to_string(),
        }
    }

    fn site(&self, first: &First) -> String {
        let owner = first
            .owner
            .as_ref()
            .map(|x| format!("({})", display(x)))
            .unwrap_or_default();
        format!("{}{owner}", self.shared.files.show(first.here))
    }

    fn describe_first(&self, origin: &Origin) -> Option<String> {
        let first = self.shared.decided.get(&origin.id)?;
        let what = self.requirement(origin.kind, &first.fact);
        let bound = self.shared.files.show(origin.bound);
        let here = self.site(first);
        let var = match &origin.variable {
            Some(n) => format!(" {n} "),
            None => String::new(),
        };
        Some(format!(
            "  {bound} で束縛した {} の行変数{var}は、すべての使用箇所で共有されます。{here} で初めて「{what}」という制約が付きました。",
            origin.name
        ))
    }

    pub(super) fn shared_note(&mut self, env: &Env, f: &Exp) -> Option<String> {
        let ExpKind::Ident(li) = &f.kind else {
            return None;
        };
        let name = self.ident_name(env, li);
        self.describe_first(env.shared.get(name.as_str())?)
    }

    pub(super) fn drain_shared(&mut self) -> Vec<String> {
        self.shared.pending = PMap::new();
        self.shared.next = PMap::new();
        self.shared.decided = PMap::new();
        std::mem::take(&mut self.shared.events)
            .iter()
            .map(|(o, first)| {
                let var = match &o.variable {
                    Some(n) => format!(" {n} "),
                    None => "行変数".to_string(),
                };
                let what = self.requirement(o.kind, &first.fact);
                format!(
                    "  {} で {} の{var}に最初の制約「{what}」が付きました。",
                    self.site(first),
                    o.name
                )
            })
            .collect()
    }

    /// 単独の名前では、参照時に具体化して行を開いた型と、束縛時の型を示す。
    pub(super) fn show_query(&mut self, env: &Env, e: &Exp, t: Ty) -> R<String> {
        let result = self.show_type(t, false)?;
        if self.type_details
            && let ExpKind::Ident(li) = &e.kind
        {
            let name = self.ident_name(env, li);
            if let Some(&scheme) = env.values.get(name.as_str()) {
                let current = self.show_type(scheme, true)?;
                let x = display(&name);
                return Ok(format!("参照時 {x} : {result}\n束縛時 {x} : {current}"));
            }
        }
        Ok(result)
    }
}
