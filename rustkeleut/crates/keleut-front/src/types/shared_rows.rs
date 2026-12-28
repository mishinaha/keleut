//! 共有する行の最初の制約を追う(Diktor の `Unify.Shared_rows`)。
//!
//! 型のリンクは代表へ向けて圧縮するので、途中の変数と使用箇所は別の表に覚える。
//! 変数どうしを結んだときは追跡先だけを移す。ラベルが加わるか、空の行か注釈で固定した行に
//! 一致したときに初めて位置を記録する。永続マップなので REPL は入力前の根を保存すればよい。

use super::elab::pat_bindings;
use super::{Env, KView, Oid, R, TVar, Tc, Ty, TyNode, display, pmap::PMap, show::FreeVars};
use crate::ast::{Exp, ExpKind, LetBinding, PatKind};
use crate::pos::{Files, Pos};
use std::rc::Rc;

#[derive(Clone)]
struct Origin {
    id: Oid,
    name: Rc<str>,
    bound: Pos,
    variable: Option<Rc<str>>,
    kind: KView,
}

struct Initial {
    text: Rc<str>,
    rows: Vec<Origin>,
}

#[derive(Clone, Default)]
pub(super) struct Sharing {
    outer: Option<Origin>,
    initial: Option<Rc<Initial>>,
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

#[derive(Clone)]
enum State {
    Watching(Origin),
    Follow(Oid),
    Decided(First),
}

#[derive(Clone, Default)]
pub(super) struct SharedRows {
    pub files: Rc<Files>,
    rows: PMap<Oid, State>,
    events: Vec<(Origin, First)>,
    pub position: Option<Pos>,
    owner: Option<Rc<str>>,
}

impl SharedRows {
    pub fn enter_binding(&mut self, b: &LetBinding) -> (Option<Pos>, Option<Rc<str>>) {
        let name = match &b.name.kind {
            PatKind::Var(x) => Some(Rc::from(x.as_str())),
            _ => None,
        };
        (
            self.position.replace(b.body.meta.span.start),
            std::mem::replace(&mut self.owner, name),
        )
    }

    pub fn leave_binding(&mut self, old: (Option<Pos>, Option<Rc<str>>)) {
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
        if let Some(State::Watching(o)) = self.rows.get(&id)
            && (o.variable.is_some() || o.name.as_ref() != name || o.bound != bound)
        {
            return o.clone();
        }
        let origin = Origin {
            id,
            name: Rc::from(name),
            bound,
            kind,
            variable: variable.map(Rc::from),
        };
        self.rows = self.rows.add(id, State::Watching(origin.clone()));
        origin
    }

    fn first(&self, mut id: Oid) -> Option<&First> {
        loop {
            match self.rows.get(&id)? {
                State::Follow(next) => id = *next,
                State::Decided(first) => return Some(first),
                State::Watching(_) => return None,
            }
        }
    }
}

impl Tc {
    /// 一般化の後、外側の矢印に残った行変数の追跡を始める。呼び出しの診断に使う。
    pub(super) fn watch_binding(&mut self, mut env: Env, b: &LetBinding) -> Env {
        for (x, bound) in pat_bindings(&b.name) {
            let Some(&t) = env.values.get(x) else {
                continue;
            };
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
            env.shared = env.shared.add(
                Rc::from(x),
                Sharing {
                    outer: Some(outer),
                    initial: None,
                },
            );
        }
        env
    }

    /// 詳細表示では、出力した名前と同じ名前で、入れ子の位置にある行変数やデータの行変数も追う。
    pub(super) fn remember_binding(
        &mut self,
        env: &mut Env,
        x: &str,
        bound: Pos,
        text: Rc<str>,
        free: FreeVars,
    ) {
        let mut rows = Vec::new();
        for (var, k, id) in free {
            let kind = self.kview(k);
            if matches!(kind, KView::EffRow | KView::RecordRow | KView::VariantRow) {
                rows.push(self.shared.watch(id, x, bound, kind, Some(var)));
            }
        }
        let mut info = env.shared.get(x).cloned().unwrap_or_default();
        info.initial = Some(Rc::new(Initial { text, rows }));
        env.shared = env.shared.add(Rc::from(x), info);
    }

    /// 単一化か行の書き換えで単一化変数のリンクが決まった。
    pub(super) fn link_shared(&mut self, id: Oid, t: Ty) {
        let Some(State::Watching(origin)) = self.shared.rows.get(&id) else {
            return;
        };
        let origin = origin.clone();
        if let TyNode::Var(c) = self.node_ref(t)
            && let TVar::Unbound(other) = self.cell(*c)
        {
            let next = other.vid;
            self.shared.rows = self.shared.rows.add(id, State::Follow(next));
            if !self.shared.rows.contains(&next) {
                self.shared.rows = self.shared.rows.add(next, State::Watching(origin));
            }
        } else if let Some(here) = self.shared.position {
            let fact = match self.node_ref(t) {
                TyNode::RowEmpty => Fact::Empty,
                TyNode::RowExtend(l, _, _) => Fact::Includes(*l),
                _ => Fact::Annotated,
            };
            let first = First {
                here,
                owner: self.shared.owner.clone(),
                fact,
            };
            self.shared.rows = self.shared.rows.add(id, State::Decided(first.clone()));
            if self.type_details {
                self.shared.events.push((origin, first));
            }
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
        let first = self.shared.first(origin.id)?;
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
        self.describe_first(env.shared.get(name.as_str())?.outer.as_ref()?)
    }

    pub(super) fn drain_shared(&mut self) -> Vec<String> {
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

    /// 単独の名前では、参照時に具体化して行を開いた型と、束縛時と現在の環境にある型を示す。
    pub(super) fn show_query(&mut self, env: &Env, e: &Exp, t: Ty) -> R<String> {
        let result = self.show_type(t, false)?;
        if self.type_details
            && let ExpKind::Ident(li) = &e.kind
        {
            let name = self.ident_name(env, li);
            if let Some(&scheme) = env.values.get(name.as_str()) {
                let current = self.show_type(scheme, true)?;
                let info = env.shared.get(name.as_str());
                let (initial, rows) = match info.and_then(|i| i.initial.as_deref()) {
                    Some(i) => (i.text.as_ref(), i.rows.as_slice()),
                    None => (
                        current.as_str(),
                        info.and_then(|i| i.outer.as_ref())
                            .map_or(&[][..], std::slice::from_ref),
                    ),
                };
                let x = display(&name);
                let mut lines = vec![
                    format!("参照時 {x} : {result}"),
                    format!("束縛時 {x} : {initial}"),
                ];
                if initial != current {
                    lines.push(format!("現在の束縛 {x} : {current}"));
                }
                lines.extend(rows.iter().filter_map(|o| self.describe_first(o)));
                return Ok(lines.join("\n"));
            }
        }
        Ok(result)
    }
}
