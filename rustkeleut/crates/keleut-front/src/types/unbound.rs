//! 未束縛の変数の診断である(Diktor の elab.ml の `unbound_value`)。
//!
//! 値の名前は、宣言より後ろでだけ見える。
//! 後ろの宣言や自分自身を指す名前には直し方を案内するので、
//! まだ処理していない宣言の名前と、処理中の宣言の名前を覚えておく。
//! 名前の解決には使わず、型も持たない。

use super::elab::{pat_bindings, pat_var_names};
use super::fx::HashMap;
use super::{Env, GRef, Oid, R, Tc, Ty, terr};
use crate::ast::{Decl, DeclKind, ExpKind, LetBinding, PatKind};

/// まだ処理していない値の宣言(Diktor の `later_decl`)。
#[derive(Clone)]
struct LaterDecl {
    /// 属する module の内部名。
    module: Option<String>,
    /// 関数の束縛なら真。
    is_fn: bool,
    is_pub: bool,
}

/// 宣言の名前の記録(Diktor の `later_decls` と `current_decl`)。
#[derive(Clone, Default)]
pub(crate) struct LaterDecls {
    /// 名前(module の中では修飾した内部名)から引く、まだ処理していない宣言。
    /// 同じ名前の宣言が 2 個以上あれば、先に宣言するものほど後ろに並ぶ。
    later: HashMap<String, Vec<LaterDecl>>,
    /// 処理中の宣言が束縛する名前。
    current: Vec<String>,
    /// 処理中の宣言が関数の束縛なら真。
    current_is_fn: bool,
    pub(super) notes: Vec<String>,
}

/// 関数の束縛(関数束縛か、右辺が無名関数の値束縛)なら真を返す。
/// `let rec` の右辺に書ける形と同じである。
pub(super) fn binds_function(b: &LetBinding) -> bool {
    matches!(b.name.kind, PatKind::Var(_))
        && (b.params.is_some() || matches!(b.body.kind, ExpKind::Lambda(_)))
}

/// 宣言が束縛する値の、名前、関数の束縛かどうか、`pub` の有無を返す。
fn declared_values(node: &Decl) -> Vec<(String, bool, bool)> {
    let of_binding = |b: &LetBinding| {
        let is_fn = binds_function(b);
        let is_pub = b.is_pub;
        pat_var_names(&b.name)
            .into_iter()
            .map(move |x| (x, is_fn, is_pub))
    };
    match &node.kind {
        DeclKind::Let(b) => of_binding(b).collect(),
        DeclKind::LetRec(bs) => bs.iter().flat_map(of_binding).collect(),
        DeclKind::Extern(ex) => vec![(ex.name.clone(), false, ex.is_pub)],
        _ => Vec::new(),
    }
}

impl Tc {
    /// 宣言の並びの全体を、まだ処理していない宣言として記録し直す(Diktor の `collect_later_decls`)。
    pub(super) fn collect_later_decls(&mut self, decls: &[Decl]) {
        self.later = LaterDecls::default();
        for node in decls.iter().rev() {
            if self.type_details {
                let mut site = |b: &LetBinding| {
                    for (x, loc) in pat_bindings(&b.name) {
                        self.d
                            .value_sites
                            .insert(GRef::Decl(b.meta.id, x.to_string()), loc);
                    }
                };
                match &node.kind {
                    DeclKind::Let(b) => site(b),
                    DeclKind::LetRec(bs) => bs.iter().for_each(site),
                    DeclKind::Extern(ex) => {
                        self.d
                            .value_sites
                            .insert(GRef::Decl(node.meta.id, ex.name.clone()), node.meta.span);
                    }
                    DeclKind::Class(c) => {
                        for v in &c.vals {
                            self.d.value_sites.insert(
                                GRef::Method(format!("{}.{}", c.name, v.name)),
                                v.ty.meta.span,
                            );
                        }
                    }
                    _ => {}
                }
            }
            let module = self.d.decl_module.get(&node.meta.id);
            for (x, is_fn, is_pub) in declared_values(node) {
                let d = LaterDecl {
                    module: module.cloned(),
                    is_fn,
                    is_pub,
                };
                self.later.later.entry(x).or_default().push(d);
            }
        }
    }

    /// 宣言 1 つの処理を始める(Diktor の `enter_decl`)。
    /// その宣言の名前を、まだ処理していない宣言から除き、処理中の宣言として記録する。
    pub(super) fn enter_decl(&mut self, node: &Decl) {
        self.later.notes.clear();
        let values = declared_values(node);
        for (x, _, _) in &values {
            if let Some(v) = self.later.later.get_mut(x) {
                v.pop();
                if v.is_empty() {
                    self.later.later.remove(x);
                }
            }
        }
        self.later.current_is_fn = !values.is_empty() && values.iter().all(|(_, f, _)| *f);
        self.later.current = values.into_iter().map(|(x, _, _)| x).collect();
    }

    /// `rec` のない関数の本体で外側の同名の関数を呼ぶとき、解決先を示す。
    /// 引数やパターンで名前を隠すと `add_local` が候補を消す。修飾した呼び出しは除く。
    pub(super) fn note_outer_call(&mut self, env: &Env, f: &crate::ast::Exp) {
        let (Some(x), ExpKind::Ident(li)) = (&env.nonrec_name, &f.kind) else {
            return;
        };
        if li.0.len() != 1 || li.0[0] != **x {
            return;
        }
        let name = self.ident_name(env, li);
        let (target, loc) = match env.tops.get(name.as_str()) {
            Some(GRef::Builtin(y)) => (y.as_str(), None),
            Some(g @ (GRef::Decl(_, y) | GRef::Method(y))) => {
                (super::display(y), self.d.value_sites.get(g))
            }
            None => (name.as_str(), env.local_sites.get(name.as_str())),
        };
        let site = loc.map_or_else(
            || "組み込み".to_string(),
            |s| self.shared.files.show(s.start),
        );
        let here = self.shared.files.show(f.meta.span.start);
        self.later.notes.push(format!(
            "  {here} の {x} は外側の {target} ({site}) を呼びます。自分を呼ぶには let rec を使ってください。"
        ));
    }

    /// 未束縛の変数 `name`(ソースに書いた綴り)の型エラーを返す(Diktor の `unbound_value`)。
    ///
    /// 次の順に調べ、最初に当てはまったものを報告する。
    ///
    /// 1. 処理中の宣言そのものを指すなら、関数の束縛のときだけ `let rec` を案内する。
    ///    関数でない値束縛では、`rec` を付けても型エラーになるので、案内を付けない。
    /// 2. 前で宣言した module の公開の値と同じ綴りなら、修飾名を案内する。
    /// 3. 後ろの宣言を指すなら、宣言を前に移すことを案内する。
    ///    `let rec` と `and` でつなぐ書き方も案内するのは、使う側と参照先がどちらも関数の束縛で、
    ///    同じトップレベルか同じ module にあるときだけである。
    /// 4. 後ろで宣言する module の公開の値と同じ綴りなら、宣言を前に移して修飾することを案内する。
    pub(super) fn unbound_value(&mut self, env: &Env, name: &str) -> R<Ty> {
        let fail = |note: &str| terr(format!("未束縛の変数: {name}{note}"));
        // 名前が指しうる宣言の内部名。module の中では、その module の値、トップレベルの値の順に調べる。
        let keys = match &self.d.current_module {
            Some(m) if !name.contains('.') => vec![format!("{m}.{name}"), name.to_string()],
            _ => {
                let l = std::mem::take(&mut self.later);
                let known = |x: &str| l.current.iter().any(|c| c == x) || l.later.contains_key(x);
                let k = self.resolve_value_in(known, name);
                self.later = l;
                vec![k]
            }
        };
        if keys.iter().any(|k| self.later.current.contains(k)) {
            return fail(if self.later.current_is_fn {
                "(自分の本体から参照するには、let rec で宣言してください)"
            } else {
                ""
            });
        }
        // 候補に挙げるのは pub の名前だけである。
        // pub でない名前を案内すると、そのとおりに書いても可視性のエラーになる。
        let o = self.intern(name);
        let candidates = self.val_synonym_candidates(o);
        let qualified = |qs: &[Oid]| {
            let names: Vec<String> = qs.iter().map(|q| self.display_of(*q)).collect();
            names.join(" か ")
        };
        let earlier: Vec<Oid> = candidates
            .iter()
            .copied()
            .filter(|q| match env.tops.get(&*self.name_of(*q)) {
                Some(GRef::Decl(decl, _)) => {
                    self.d.decl_visibility.get(decl).is_none_or(|v| v.vis_pub)
                }
                Some(_) => true,
                None => false,
            })
            .collect();
        if !earlier.is_empty() {
            return fail(&format!("({} と修飾してください)", qualified(&earlier)));
        }
        if let Some(d) = keys
            .iter()
            .find_map(|k| self.later.later.get(k).and_then(|v| v.last()))
        {
            let joinable = self.later.current_is_fn && d.is_fn && d.module == self.d.current_module;
            return fail(if joinable {
                "(後ろで宣言しています。宣言をここより前に移すか、let rec と and でつないでください)"
            } else {
                "(後ろで宣言しています。宣言をここより前に移してください)"
            });
        }
        let later: Vec<Oid> = candidates
            .into_iter()
            .filter(|q| {
                self.later
                    .later
                    .get(&*self.name_of(*q))
                    .is_some_and(|v| v.iter().any(|d| d.is_pub))
            })
            .collect();
        if later.is_empty() {
            return fail(&self.file_hint(super::decls::SpellingKind::Value, name));
        }
        let qs = qualified(&later);
        fail(&format!(
            "({qs} は後ろで宣言しています。宣言をここより前に移し、{qs} と修飾してください)"
        ))
    }
}
