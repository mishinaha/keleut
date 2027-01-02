//! 宣言の精緻化と、宣言の並びの処理である
//! (Diktor の elab.ml の §11.31〜§11.41 と §11.43。§11.42 に当たる処理は flatten.rs にある)。

use super::advice::Target;
use super::decls::{ClassInfo, CtorInfo, DataInfo, EffectInfo, FieldInfo};
use super::elab::{
    INSTANCE_PARAM_KIND_NOTE, check_dup_tparams, class_param_kind_note, pat_var_names, show_long_id,
};
use super::elab_bind::Rigids;
use super::fx::{HashMap, HashSet};
use super::unify::Deferral;
use super::{
    DictInfo, Emit, Env, Fail, GRef, KView, OutLine, R, TVar, Tc, Ty, TyNode, VarInfo, at, bug,
    display, terr,
};
use crate::ast::{
    ClassDecl, Decl, DeclKind, Effect, InstanceDecl, LetBinding, LongId, Newtype, PatKind,
    TypeExpKind, TypeParam,
};
use std::rc::Rc;

/// 値束縛、再帰群、式文は各分岐で既定化する。宣言表を変更しないので注釈を補って再検査できる。
pub(super) fn is_term(node: &Decl) -> bool {
    matches!(
        node.kind,
        DeclKind::Let(_) | DeclKind::LetRec(_) | DeclKind::Exp(_)
    )
}

/// クラスのメソッド 1 つについて、後で実行する検査に使うデータである(メソッドの名前、型、メソッドの型パラメータ)。
type ClassCheck = (String, Ty, Vec<(String, Ty)>);

/// クラスのメソッドの名前と型の並びである。
type Methods = Vec<(String, Ty)>;

fn binding_name(b: &LetBinding) -> Option<String> {
    match &b.name.kind {
        PatKind::Var(x) => Some(x.clone()),
        _ => None,
    }
}

/// 1 つのコンストラクタに、同じ名前のフィールドを 2 つ以上宣言していないことを検査する(Diktor の `check_dup_fields`)。
///
/// 位置は、2 つ目のフィールドの型にする。
/// 宣言のすべてのフィールドの型を調べた後に呼ぶので、型の診断が先に出る。
fn check_dup_fields(n: &Newtype) -> R<()> {
    for c in &n.ctors {
        let mut seen = HashSet::default();
        for f in &c.fields {
            if let Some(l) = &f.label
                && !seen.insert(l.as_str())
            {
                return Err(Fail::TypeAt(
                    f.ty.meta.span,
                    format!(
                        "フィールド {l} が二重に宣言されています(コンストラクタ {})",
                        display(&c.name)
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// 宣言 1 つに書いた型パラメータのリストのそれぞれを、[`check_dup_tparams`] で調べる(Diktor の `check_decl_tparams`)。
///
/// インスタンスでは、前提のリストと、本体のメソッドのリストを調べる。
/// 局所の束縛のリストは `elab_exp` が調べる。
/// クラスパラメータと `effect` の型パラメータのリストは調べない。
/// 2 個以上のクラスパラメータと、`effect` の型パラメータは、重複がなくてもパス 1b が拒否するからである。
/// クラスパラメータが 1 個でないクラスは、メソッドのリストも調べず、パス 1b の診断に任せる。
fn check_decl_tparams(node: &Decl) -> R<()> {
    match &node.kind {
        DeclKind::Type(t) => check_dup_tparams(&t.params),
        DeclKind::Newtype(n) => check_dup_tparams(&n.params),
        DeclKind::Let(b) => check_dup_tparams(&b.tparams),
        DeclKind::LetRec(bs) => bs.iter().try_for_each(|b| check_dup_tparams(&b.tparams)),
        DeclKind::Extern(ex) => check_dup_tparams(&ex.tparams),
        DeclKind::Class(c) if c.params.len() == 1 => c
            .vals
            .iter()
            .try_for_each(|v| check_dup_tparams(&v.tparams)),
        DeclKind::Instance(i) => {
            check_dup_tparams(&i.tparams)?;
            i.body.iter().try_for_each(check_decl_tparams)
        }
        _ => Ok(()),
    }
}

impl Tc {
    /// newtype の型パラメータの型環境を作る(Diktor の `newtype_param_env`)。
    ///
    /// パラメータごとのカインドは、パス 1a が型構成子のカインドに入れたものを取り出す。
    /// パス 1a は、パラメータに書いた形だけからカインドを決めている。
    fn newtype_param_env(&mut self, env: &Env, n: &Newtype) -> (Vec<VarInfo>, Env) {
        let no = self.intern(&n.name);
        let k = self.con_kind(no, n.params.len());
        let mut head_kinds = Vec::new();
        let mut cur = k;
        let mut left = n.params.len();
        while left > 0 {
            match self.kview(cur) {
                KView::Arrow(a, r) => {
                    head_kinds.push(a);
                    cur = r;
                    left -= 1;
                }
                _ => {
                    for _ in 0..left {
                        head_kinds.push(self.new_kind_var());
                    }
                    left = 0;
                }
            }
        }
        let mut params = Vec::new();
        for (tp, hk) in n.params.iter().zip(head_kinds) {
            let kind = if tp.arity > 0 {
                self.k_arrow(tp.arity)
            } else {
                hk
            };
            params.push(VarInfo {
                vid: self.new_oid(),
                vlevel: 0,
                vkind: kind,
                vcls: Vec::new(),
            });
        }
        let mut env2 = env.clone();
        for (tp, i) in n.params.iter().zip(params.iter()) {
            let c = self.new_cell(TVar::Generic(i.clone()));
            let t = self.tvar(c);
            env2.types = env2.types.add(Rc::from(tp.name.as_str()), t);
        }
        (params, env2)
    }

    fn register_newtype(&mut self, env: &Env, n: &Newtype) -> R<()> {
        let (params, env2) = self.newtype_param_env(env, n);
        let mut ctors = Vec::new();
        for c in &n.ctors {
            let mut fields = Vec::new();
            for f in &c.fields {
                if n.is_pub {
                    Self::check_pub_type("pub な newtype のフィールド", &f.ty)?;
                }
                let ty = self.elab_type(&env2, 1, &f.ty)?;
                let what = format!("コンストラクタ {} のフィールドの型", display(&c.name));
                let r = (|| {
                    let k = self.kind_of_exp(&env2, &f.ty, ty)?;
                    self.check_value_kind(k, &what, ty)
                })();
                at(f.ty.meta.span, r)?;
                self.generalize(0, ty)?;
                let fi_label = f.label.as_ref().map(|l| self.intern(l));
                fields.push(FieldInfo {
                    fi_label,
                    fi_ty: ty,
                });
            }
            let ct_name = self.intern(&c.name);
            ctors.push(CtorInfo {
                ct_name,
                ct_fields: fields,
            });
        }
        check_dup_fields(n)?;
        let dd_name = self.intern(&n.name);
        self.add_data(DataInfo {
            dd_name,
            dd_params: params,
            dd_ctors: ctors,
            dd_public: n.is_pub || self.d.in_prelude,
            dd_opaque: false,
        })
    }

    fn is_unit(&mut self, ty: Ty) -> bool {
        let t = self.repr(ty);
        let TyNode::Record(row) = *self.node_ref(t) else {
            return false;
        };
        let row = self.repr(row);
        matches!(self.node_ref(row), TyNode::RowEmpty)
    }

    /// 行の読み取り結果が、指定した 4 通りだけを持つ閉じたヴァリアントか調べる。
    fn is_stdin_line(&mut self, ty: Ty) -> bool {
        let t = self.repr(ty);
        let TyNode::Variant(row) = *self.node_ref(t) else {
            return false;
        };
        let (mut fields, tail) = self.row_fields(row);
        if !matches!(self.node_ref(tail), TyNode::RowEmpty) {
            return false;
        }
        self.sort_row_fields(&mut fields);
        let &[(e, u), (i, pos), (err, v), (l, s)] = fields.as_slice() else {
            return false;
        };
        e == self.intern("Eof")
            && i == self.intern("InvalidUtf8")
            && err == self.intern("IoError")
            && l == self.intern("Line")
            && self.is_unit(u)
            && self.is_con0(pos, self.o_int32)
            && self.is_unit(v)
            && self.is_con0(s, self.o_string)
    }

    /// 型 `ty` が、`String` の引数を 1 つ取り、空の閉じたレコード(Unit)を返す矢印型なら真を返す。
    /// 矢印の行は見ない。
    fn is_string_to_unit(&mut self, ty: Ty) -> bool {
        let t = self.repr(ty);
        let TyNode::Arrow(p, r, _) = *self.node_ref(t) else {
            return false;
        };
        if !self.is_unit(r) {
            return false;
        }
        let p = self.repr(p);
        let TyNode::Record(row) = *self.node_ref(p) else {
            return false;
        };
        let row = self.repr(row);
        let TyNode::RowExtend(l, f, rest) = *self.node_ref(row) else {
            return false;
        };
        let rest = self.repr(rest);
        let string = self.o_string;
        l == self.l_item
            && self.is_con0(f, string)
            && matches!(self.node_ref(rest), TyNode::RowEmpty)
    }

    fn register_effect(&mut self, env: &Env, e: &Effect) -> R<()> {
        if !e.params.is_empty() {
            return terr("effect 宣言に型パラメータは書けません(LangSpec §13.1)");
        }
        for (op, te) in &e.ops {
            let r = (|| -> R<()> {
                if op == "return" || op == "cancel" {
                    return terr(format!(
                        "操作名 {op} は予約されています(handle の {op} 節と衝突するため宣言できません)"
                    ));
                }
                if !op
                    .as_bytes()
                    .first()
                    .is_some_and(|c| c.is_ascii_lowercase())
                {
                    return terr(format!(
                        "操作名 {op} は英小文字で始めてください(handle の節が操作名として読めません)"
                    ));
                }
                Ok(())
            })();
            at(te.meta.span, r)?;
        }
        let mut ops = Vec::new();
        for (op, te) in &e.ops {
            match te.kind {
                TypeExpKind::Arrow(ref args, ref ret, ref eff) => {
                    // 先頭の矢印に書いた `@` を、型の式を読む前に拒否する。
                    // 診断は `@` の右に書いた行を指す。
                    if let Some(row) = eff {
                        return Err(Fail::TypeAt(
                            row.meta.span,
                            format!(
                                "操作 {op} の型の先頭の矢印に @ は書けません(perform の行は、操作を処理する handle が決めます。LangSpec §13.2)"
                            ),
                        ));
                    }
                    if e.is_pub {
                        for t in args.iter().chain(std::iter::once(ret.as_ref())) {
                            Self::check_pub_type("pub なエフェクトの操作の型", t)?;
                        }
                    }
                    let ty = self.elab_type(env, 1, te)?;
                    self.generalize(0, ty)?;
                    let o = self.intern(op);
                    ops.push((o, ty));
                }
                _ => {
                    return Err(Fail::TypeAt(
                        te.meta.span,
                        format!("操作 {op} の型は矢印型でなければなりません"),
                    ));
                }
            }
        }
        for (i, (op, _)) in e.ops.iter().enumerate() {
            if let Some((_, te2)) = e.ops[i + 1..].iter().find(|(o, _)| o == op) {
                return Err(Fail::TypeAt(
                    te2.meta.span,
                    format!("操作 {op} が二重に宣言されています"),
                ));
            }
        }
        // 処理系が実装を持つ操作(Console の write、Print の print)は、プレリュードが宣言する型を `(String) => {}` と照合する。
        // エイリアスを展開した後の型で比べる。診断は、その操作の型を指す。
        if self.d.in_prelude
            && let Some((_, op)) = super::elab::PRELUDE_STRING_OPS
                .iter()
                .find(|(ef, _)| *ef == e.name)
        {
            let o = self.intern(op);
            if let (Some((_, ty)), Some((_, te))) = (
                ops.iter().find(|(n, _)| *n == o).copied(),
                e.ops.iter().find(|(n, _)| n == op),
            ) && !self.is_string_to_unit(ty)
            {
                return Err(Fail::TypeAt(
                    te.meta.span,
                    format!(
                        "プレリュードの effect {} の操作 {op} の型は (String) => {{}} でなければなりません",
                        e.name
                    ),
                ));
            }
        }
        let ef_name = self.intern(&e.name);
        self.set_effect_ops(EffectInfo {
            ef_name,
            ef_ops: ops,
        });
        Ok(())
    }

    /// 型クラスを登録する(Diktor の `register_class`)。
    ///
    /// メソッドの並びと、後で実行する検査に使うデータを返す。
    /// この検査(`run_class_check`)は、メソッドの型に現れない型パラメータに付いた制約をエラーにする。
    fn register_class(&mut self, env: &Env, c: &ClassDecl) -> R<(Methods, Vec<ClassCheck>)> {
        let cls = self.intern(&c.name);
        let dn = display(&c.name).to_string();
        let dno = self.intern(&dn);
        if self.reserved_predicate(dno) {
            return terr(format!(
                "{dn} は予約されたリテラル述語です(ユーザ宣言不可、D8)"
            ));
        }
        // カインドの注釈の語は、型クラスの名前にできない。
        // 制約の位置に 1 語だけ書いたその語は、カインドの注釈として読むからである。
        if self.kind_of_word(&dn).is_some() {
            return terr(format!(
                "{dn} はカインドの注釈に使う語です(EffectRow、RecordRow、VariantRow、Region という名前の型クラスは宣言できません)"
            ));
        }
        let param = match c.params.as_slice() {
            [p] => p,
            _ => {
                return terr(
                    "type class のパラメータは1個です(多パラメータ型クラスは意図的に排除、sample.kel:356)",
                );
            }
        };
        let param_kind = if param.arity > 0 {
            self.k_arrow(param.arity)
        } else {
            self.k_star
        };
        if self.kind_annot(param)?.is_some() {
            return terr(format!(
                "クラスパラメータ {} にカインドの注釈は書けません({})",
                param.name,
                class_param_kind_note(param)
            ));
        }
        if !param.classes.is_empty() {
            return terr(
                "クラスパラメータに制約は書けません(スーパークラスは入れないという設計上の決定です。両方が必要なときは [A: Eq + Ord] のように並べて書いてください)",
            );
        }
        let pinfo = VarInfo {
            vid: self.new_oid(),
            vlevel: 0,
            vkind: param_kind,
            vcls: vec![cls],
        };
        let pcell = self.new_cell(TVar::Generic(pinfo.clone()));
        let pvar = self.tvar(pcell);
        let mut methods = Vec::new();
        let mut checks = Vec::new();
        for v in &c.vals {
            let mut mt_params = Vec::new();
            for tp in &v.tparams {
                // カインドは、注釈か [_] があれば書いた形で決まる。
                // どちらもなければ、型パラメータを使った位置から決める。
                // 決まらなかったカインドは、メソッドの型を一般化した直後に Type に決める。
                let kind = self.fn_kind(tp)?;
                let mut classes = Vec::new();
                for li in self.constraint_classes(tp)? {
                    let o = self.intern(&show_long_id(li));
                    classes.push(self.resolve_class(o));
                }
                let vid = self.new_oid();
                let cell = self.new_cell(TVar::Generic(VarInfo {
                    vid,
                    vlevel: 0,
                    vkind: kind,
                    vcls: classes,
                }));
                mt_params.push((tp.name.clone(), self.tvar(cell)));
            }
            let mut env2 = env.clone();
            env2.types = env2.types.add(Rc::from(param.name.as_str()), pvar);
            for (n, t) in &mt_params {
                env2.types = env2.types.add(Rc::from(n.as_str()), *t);
            }
            // クラスパラメータにはカインドの注釈を書けないので、行の位置の診断は、注釈の案内の代わりに、
            // クラスパラメータのカインドの決まり方を述べる。
            let mut fixed = vec![(pvar, Rc::from(class_param_kind_note(param).as_str()))];
            fixed.extend(env.kind_fixed.iter().cloned());
            env2.kind_fixed = Rc::from(fixed);
            if c.is_pub {
                Self::check_pub_type("pub な型クラスのメソッド", &v.ty)?;
            }
            let ty = self.elab_type(&env2, 1, &v.ty)?;
            self.generalize(0, ty)?;
            for (_, t) in &mt_params {
                let rt = self.repr(*t);
                if let Some(cell) = self.var_cell(rt) {
                    let k = self.var_info_of(cell)?.vkind;
                    self.default_kind(k)?;
                }
            }
            let chk = (|| -> R<()> {
                let rt = self.repr(ty);
                match self.node(rt) {
                    TyNode::Arrow(..) => {
                        if !self.dkeys_of(ty)?.iter().any(|(vid, _)| *vid == pinfo.vid) {
                            return terr(format!(
                                "メソッド {} の型にクラスパラメータが現れません(どのインスタンスのメソッドかを型から決められません)",
                                v.name
                            ));
                        }
                        Ok(())
                    }
                    _ => terr(format!(
                        "メソッド {} の型は矢印型でなければなりません",
                        v.name
                    )),
                }
            })();
            at(v.ty.meta.span, chk)?;
            checks.push((v.name.clone(), ty, mt_params));
            methods.push((v.name.clone(), ty));
        }
        for (i, v) in c.vals.iter().enumerate() {
            if let Some(w) = c.vals[i + 1..].iter().find(|w| w.name == v.name) {
                return Err(Fail::TypeAt(
                    w.ty.meta.span,
                    format!("メソッド {} が二重に宣言されています", v.name),
                ));
            }
        }
        self.add_class_decl(ClassInfo {
            ci_name: cls,
            ci_param: pinfo,
            ci_param_kind: param_kind,
            ci_derive_structural: false,
            ci_builtin: false,
            ci_methods: methods.clone(),
        })?;
        Ok((methods, checks))
    }

    /// クラスのメソッドの型パラメータに付いた制約のうち、カインドがクラスのパラメータと違うものと、メソッドの型から決められないものをエラーにする。
    /// `register_class` が返すデータを使って実行する検査である。
    fn run_class_check(&mut self, name: &str, ty: Ty, mt_params: &[(String, Ty)]) -> R<()> {
        let dks = self.dkeys_of(ty)?;
        for (pn, t) in mt_params {
            let rt = self.repr(*t);
            if let Some(cell) = self.var_cell(rt) {
                let i = self.var_info_of(cell)?;
                for c in &i.vcls {
                    let who = format!("メソッド {name} の型パラメータ");
                    self.check_constraint_kind(&who, pn, *c, i.vkind)?;
                    if !self.is_predicate(*c) && !dks.contains(&(i.vid, *c)) {
                        return terr(format!(
                            "曖昧な制約: メソッド {name} の型パラメータ {pn} の制約 {} をメソッドの型から決められません(メソッドの型に現れない型パラメータに制約が付いています)",
                            self.display_of(*c)
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn instance_head(&mut self, i: &InstanceDecl) -> R<(super::Oid, super::Oid, usize)> {
        let co = self.intern(&i.class);
        let cls = self.resolve_class(co);
        let head = match i.args.as_slice() {
            [h] => h,
            _ => return terr("type instance の型引数は1個です(D11)"),
        };
        let (con, holes) = match &head.kind {
            TypeExpKind::Ident(LongId(comps)) => {
                let o = self.intern(&comps.join("."));
                (self.resolve_con(o), 0)
            }
            TypeExpKind::Apply(h, args) if matches!(&h.kind, TypeExpKind::Ident(_)) => {
                let TypeExpKind::Ident(LongId(comps)) = &h.kind else {
                    unreachable!()
                };
                for a in args {
                    if !matches!(a.kind, TypeExpKind::Hole) {
                        return terr("インスタンスの対象の型の型引数は _ だけです(List[_] の形)");
                    }
                }
                let o = self.intern(&comps.join("."));
                (self.resolve_con(o), args.len())
            }
            _ => {
                return terr(
                    "インスタンスの対象の型は 型構成子 か 型構成子[_, ...] の形で書いてください",
                );
            }
        };
        self.check_con_visible(con)?;
        let k = self.con_kind(con, holes);
        let arity = self.kind_arity(k)?;
        if holes != arity {
            return terr(format!(
                "インスタンスの対象の型 {} は型引数を {arity} 個取りますが、_ が {holes} 個書かれています",
                self.display_of(con)
            ));
        }
        let np = i.tparams.len();
        if np > holes {
            return terr(format!(
                "インスタンスの型パラメータが {np} 個ありますが、対象の型 {} の _ は {holes} 個です",
                self.display_of(con)
            ));
        }
        Ok((cls, con, holes))
    }

    fn register_instance(&mut self, i: &InstanceDecl) -> R<()> {
        let (cls, con, holes) = self.instance_head(i)?;
        // インスタンスの型パラメータのカインドは対象の型構成子から決まるので、注釈は書かせない。
        for tp in &i.tparams {
            if self.kind_annot(tp)?.is_some() {
                return terr(format!(
                    "インスタンスの型パラメータ {} にカインドの注釈は書けません({INSTANCE_PARAM_KIND_NOTE})",
                    tp.name
                ));
            }
        }
        if self.reserved_predicate(cls) {
            return terr(format!(
                "{} は予約されたリテラル述語です(インスタンスは宣言できません、D8)",
                i.class
            ));
        }
        let Some(ci) = self.find_class(cls) else {
            return terr(format!(
                "未知のクラス: {}{}",
                i.class,
                self.file_hint(super::decls::SpellingKind::Class, &i.class)
            ));
        };
        // 公開エイリアスでインスタンスを利用できるが、宣言の対象には型構成子自身の名前が必要である。
        if self.d.aliases.contains_key(&con) {
            return terr(format!(
                "型エイリアス {} にはインスタンスを宣言できません。対象には型構成子を書いてください(LangSpec §12.2)",
                self.shown_name(con, false)
            ));
        }
        if !self.d.con_kinds.contains_key(&con) {
            return terr(format!("未知の型構成子: {}", self.display_of(con)));
        }
        let mut k = self.con_kind(con, holes);
        // 対象の型の引数のカインド。
        // 束縛子のカインドが、型構成子がその位置に要求するカインドと合うことも調べる。
        // [_] を書いた束縛子は、同じ個数の Type を取る型構成子の位置にだけ対応させられる。
        // [_] を書かない束縛子は、型構成子を取る位置には対応させられない。
        // どちらのカインドも決まっているので、変数を書き換えずに調べる。
        let mut con_args = Vec::new();
        for tp in &i.tparams {
            match self.kview(k) {
                KView::Arrow(a, r) => {
                    con_args.push(a);
                    let fits = if tp.arity > 0 {
                        let kb = self.k_arrow(tp.arity);
                        self.kind_fits(a, kb)?
                    } else {
                        !matches!(self.kview(a), KView::Arrow(..))
                    };
                    if !fits {
                        return terr(format!(
                            "インスタンスの型パラメータ {} のカインドが対象の型 {} の引数と一致しません",
                            tp.name,
                            self.display_of(con)
                        ));
                    }
                    k = r;
                }
                _ => {
                    return bug(
                        "instance: 束縛子が対象の型のアリティを超えています(D96 の検査が先にエラーにするはず)",
                    );
                }
            }
        }
        if !self.kind_fits(ci.ci_param_kind, k)? {
            // 引数に Type でないものがある型構成子は、引数の個数が合っていても合わないので、2 つのカインドを添える。
            let note = if self.has_non_type_arg(k)? {
                format!(
                    "(対象の型のカインドは {}、クラス {} のパラメータのカインドは {} です)",
                    self.show_kind(k)?,
                    i.class,
                    self.show_kind(ci.ci_param_kind)?
                )
            } else {
                String::new()
            };
            return terr(format!(
                "インスタンスの対象の型 {} のカインドがクラス {} のパラメータと一致しません{note}",
                self.display_of(con),
                i.class
            ));
        }
        let mut premises = Vec::new();
        for (idx, tp) in i.tparams.iter().enumerate() {
            for c in self.class_names_of(tp)? {
                premises.push((idx, c));
            }
        }
        // 前提のクラスのカインドを、型パラメータが対応する引数のカインドと比べる。
        for (idx, c) in &premises {
            self.check_constraint_kind(
                "インスタンスの型パラメータ",
                &i.tparams[*idx].name,
                *c,
                con_args[*idx],
            )?;
        }
        let mut methods: Vec<super::Oid> = Vec::new();
        let mut method_spans: Vec<crate::pos::Span> = Vec::new();
        for d in &i.body {
            let mut name_of_b = |tc: &mut Tc, b: &LetBinding| -> R<()> {
                match binding_name(b) {
                    Some(x) => {
                        // メソッドは関数束縛で書く。値束縛で書いたメソッドは、初期化式が無名関数であっても拒否する。
                        // 位置はメソッドの名前にする。
                        if b.params.is_none() {
                            return Err(Fail::TypeAt(
                                b.name.meta.span,
                                format!(
                                    "インスタンスのメソッド {x} は関数束縛で書かなければなりません(let {x}(x) = ... の形)"
                                ),
                            ));
                        }
                        methods.push(tc.intern(&x));
                        method_spans.push(b.name.meta.span);
                        Ok(())
                    }
                    None => terr("インスタンス本体の let は名前束縛でなければなりません"),
                }
            };
            match &d.kind {
                DeclKind::Let(b) => name_of_b(self, b)?,
                DeclKind::LetRec(bs) => {
                    for b in bs {
                        name_of_b(self, b)?;
                    }
                }
                _ => return terr("インスタンス本体には let(と let rec)だけが書けます"),
            }
        }
        // 同じメソッドを 2 回束縛していないことを検査する。位置は、2 回目の束縛の名前にする。
        for (k, m) in methods.iter().enumerate() {
            if methods[..k].contains(m) {
                let name = self.display_of(*m);
                return Err(Fail::TypeAt(
                    method_spans[k],
                    format!("インスタンスのメソッド {name} が二重に束縛されています"),
                ));
            }
        }
        for m in &methods {
            let mut found = false;
            for (m2, _) in &ci.ci_methods {
                if self.intern(m2) == *m {
                    found = true;
                    break;
                }
            }
            if !found {
                return terr(format!(
                    "クラス {} にメソッド {} はありません",
                    i.class,
                    self.display_of(*m)
                ));
            }
        }
        for (m, _) in &ci.ci_methods {
            let mo = self.intern(m);
            if !methods.contains(&mo) {
                return terr(format!(
                    "インスタンスがメソッドを網羅していません: {m} が漏れています"
                ));
            }
        }
        if !self.d.in_prelude && self.find_instance(cls, con).is_none() {
            let cur = self.d.current_unit;
            if self.entity_unit(cls) != cur && self.entity_unit(con) != cur {
                let c = self.display_of(cls);
                let t = self.display_of(con);
                return terr(format!(
                    "{c}[{t}] のインスタンスは、{c} か {t} を宣言したファイルにだけ書けます"
                ));
            }
        }
        self.add_instance(false, cls, con, premises)
    }

    /// 完全な注釈を持つ束縛のシグネチャを返す(Diktor の `signature_of_binding`)。
    /// 注釈が完全でなければ `None` を返す。
    pub(super) fn signature_of_binding(&mut self, env: &Env, b: &LetBinding) -> R<Option<Ty>> {
        let params_annotated = match &b.params {
            None => true,
            Some(ps) => ps.iter().all(|p| {
                matches!(p.kind, PatKind::Annot(..)) || self.advice.parameter_type(p).is_some()
            }),
        };
        let patch = self.advice.signature(b);
        let full = params_annotated
            && b.ret.is_some()
            && (patch.is_some() || super::elab::fixed_outer_row(b));
        if !full {
            return Ok(None);
        }
        let r = (|| -> R<Ty> {
            let lvl = 1;
            let rigids = self.make_rigids(None, lvl, &b.tparams)?;
            let env_ty = env.with_types(&rigids);
            let ty = match &b.params {
                Some(ps) => {
                    let mut param_tys = Vec::new();
                    for p in ps {
                        let patch = self.advice.parameter_type(p);
                        let te = match (&p.kind, patch.as_ref()) {
                            (PatKind::Annot(_, te), _) => te,
                            (_, Some(t)) => t,
                            _ => return bug("完全なシグネチャに仮引数の型がありません"),
                        };
                        param_tys.push(self.elab_value_type(&env_ty, lvl, "型注釈", te)?);
                    }
                    let fn_eff = match b.eff.as_ref().or(patch.as_ref()) {
                        Some(e) => self.elab_eff(&env_ty, lvl, e)?,
                        None => return bug("完全なシグネチャに行がありません"),
                    };
                    let ret_ty = match &b.ret {
                        Some(t) => self.elab_value_type(&env_ty, lvl, "返り値の型注釈", t)?,
                        None => return bug("assert false"),
                    };
                    let row = self.closed_item_row(&param_tys);
                    let p = self.record(row);
                    self.arrow(p, ret_ty, fn_eff)
                }
                None => match &b.ret {
                    Some(t) => self.elab_value_type(&env_ty, lvl, "型注釈", t)?,
                    None => return bug("assert false"),
                },
            };
            self.generalize(0, ty)?;
            self.release_rigids(&rigids)?;
            Ok(ty)
        })();
        match r {
            Ok(t) => Ok(Some(t)),
            Err(Fail::Type(_) | Fail::TypeAt(..) | Fail::NotImpl(_) | Fail::NotImplAt(..)) => {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn expected_of(&mut self, ci: &ClassInfo, head_ty: Ty, mname: &str) -> R<Ty> {
        match ci.ci_methods.iter().find(|(n, _)| n == mname) {
            Some((_, scheme)) => {
                let mut memo = HashMap::default();
                memo.insert(ci.ci_param.vid, head_ty);
                self.map_generics_with(
                    &mut memo,
                    &mut |tc, info| {
                        let c = tc.new_cell(TVar::Generic(info.clone()));
                        tc.tvar(c)
                    },
                    *scheme,
                )
            }
            None => bug("instance: メソッドの型スキーム未登録"),
        }
    }

    fn expected_params_of(
        &mut self,
        ci: &ClassInfo,
        head_ty: Ty,
        mname: &str,
    ) -> R<Option<Vec<Ty>>> {
        let e = self.expected_of(ci, head_ty, mname)?;
        let e = self.repr(e);
        match self.node(e) {
            TyNode::Arrow(p, _, _) => {
                let mut memo = HashMap::default();
                let t = self.map_generics_with(
                    &mut memo,
                    &mut |tc, i| tc.new_var_k(i.vkind, Vec::new(), 1),
                    p,
                )?;
                let t = self.repr(t);
                match self.node(t) {
                    TyNode::Record(row) => {
                        let (fields, tail) = self.row_fields(row);
                        if self.repr_is_empty(tail) && fields.iter().all(|(l, _)| *l == self.l_item)
                        {
                            Ok(Some(fields.into_iter().map(|(_, t)| t).collect()))
                        } else {
                            Ok(None)
                        }
                    }
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn instance_subsume(
        &mut self,
        ci: &ClassInfo,
        head_ty: Ty,
        pk: &[(super::Oid, super::Oid)],
        b: &LetBinding,
        mname: &str,
        inferred: Ty,
    ) -> R<()> {
        let lvl = 1;
        let expected = self.expected_of(ci, head_ty, mname)?;
        let mut smemo = HashMap::default();
        let skol = self.map_generics_with(
            &mut smemo,
            &mut |tc, i| tc.new_rigid(i.vkind, i.vcls.clone(), lvl),
            expected,
        )?;
        let mut mk = Vec::new();
        for (gi, c) in self.constraints_of(expected)? {
            let t = smemo[&gi.vid];
            let t = self.repr(t);
            match self.var_cell(t) {
                Some(r) => mk.push((self.var_info_of(r)?.vid, c)),
                None => return bug("instance: スコーレム定数ではありません"),
            }
        }
        let amark = self.hole_mark();
        let dmark = self.deferred_mark();
        let (inf, adapter) = self.instantiate_ev(b.meta.span, lvl, inferred)?;
        let wrap = |r: R<()>| match r {
            Err(Fail::Type(msg)) => terr(format!(
                "インスタンスメソッド {mname} がクラス宣言の型を満たしません({msg})"
            )),
            r => r,
        };
        let ri = self.repr(inf);
        let rs = self.repr(skol);
        match (self.node(ri), self.node(rs)) {
            (TyNode::Arrow(ia, ir, ie), TyNode::Arrow(sa, sr, se)) => {
                let r = self.check_arity(inf, skol, ia, sa);
                wrap(r)?;
                let r = self.unify(ia, sa);
                wrap(r)?;
                let r = self.unify(ir, sr);
                wrap(r)?;
                let (_, tail) = self.row_fields(ie);
                let ie = if self.repr_is_empty(tail) && !self.repr_is_empty(ie) {
                    let v = self.new_eff_var(lvl);
                    self.row_append(ie, v)?
                } else {
                    ie
                };
                let rie = self.repr(ie);
                if let Some(c) = self.var_cell(rie)
                    && matches!(self.cell(c), TVar::Unbound(_))
                {
                    let e = self.row_empty;
                    self.unify(ie, e)?;
                }
                if !self.repr_is_empty(ie) {
                    let (sfs, stail) = self.row_fields(se);
                    let bare = sfs.is_empty() && {
                        let st = self.repr(stail);
                        matches!(self.node_ref(st), TyNode::Var(_) | TyNode::RowEmpty)
                    };
                    let culprit = if super::elab::fixed_outer_row(b) {
                        " の注釈に @ {} 以外の行を書いています。元の報告: "
                    } else {
                        " の本体がエフェクトを起こしています。元の報告: "
                    };
                    self.unify_with(Some(KView::EffRow), ie, se, |_, rows, msg| {
                        if bare && rows.is_some() {
                            Ok(format!(
                                "型クラスのメソッドの実装は純粋でなければなりません(宣言の最も外側の行にラベルがありません — LangSpec §12.2)。インスタンスメソッド {mname}{culprit}{msg}"
                            ))
                        } else {
                            Ok(format!(
                                "インスタンスメソッド {mname} がクラス宣言の型を満たしません({msg})"
                            ))
                        }
                    })?;
                }
            }
            _ => {
                let r = self.unify(inf, skol);
                wrap(r)?;
            }
        }
        self.settle_deferred(Deferral::Never, dmark)?;
        let mut params = mk.clone();
        params.extend_from_slice(pk);
        self.solve_holes_at(amark, &params)?;
        let own = match self.dict.get(&b.meta.id) {
            Some(DictInfo::Abs(ks)) => ks.clone(),
            _ => Vec::new(),
        };
        self.set_dict(b.meta.id, DictInfo::Method(own, mk, adapter));
        Ok(())
    }

    /// インスタンスの本体の束縛の推論に渡した行 `rho` を、空の行に決めて閉じる(Diktor の `close_row`)。
    ///
    /// メソッドはどれも関数束縛なので、本体の束縛の評価はエフェクトを起こさない。
    fn close_init_row(&mut self, rho: Ty) -> R<()> {
        let (_, tail) = self.row_fields(rho);
        let tail = self.repr(tail);
        if self.var_cell(tail).is_some() {
            let e = self.row_empty;
            self.unify(tail, e)?;
        }
        Ok(())
    }

    fn check_instance_bodies(&mut self, env: &Env, inode: &Decl, i: &InstanceDecl) -> R<()> {
        let (cls, con, holes) = self.instance_head(i)?;
        let Some(ci) = self.find_class(cls) else {
            return bug("instance: class 未登録");
        };
        let imark = self.hole_mark();
        let dmark = self.deferred_mark();
        // 束縛子は、対象の型構成子の対応する位置の引数のカインドを持つ。
        // 本体の中の型注釈も、このカインドで照合する。
        let mut head_kinds = Vec::new();
        let mut hk = self.con_kind(con, holes);
        while head_kinds.len() < i.tparams.len() {
            match self.kview(hk) {
                KView::Arrow(a, r) => {
                    head_kinds.push(a);
                    hk = r;
                }
                _ => break,
            }
        }
        let head_rigids = self.make_rigids(Some(&head_kinds), 1, &i.tparams)?;
        let head_ty = self.con(con, head_rigids.iter().map(|(_, t, _)| *t).collect());
        let mut pk = Vec::new();
        for (_, _, r) in &head_rigids {
            let info = self.var_info_of(*r)?;
            for c in &info.vcls {
                if !self.is_predicate(*c) {
                    pk.push((info.vid, *c));
                }
            }
        }
        self.set_dict(inode.meta.id, DictInfo::Instance(pk.clone()));
        let mut env = env.with_types(&head_rigids);
        // インスタンスの型パラメータにはカインドの注釈を書けないので、行の位置の診断は、注釈の案内の代わりに、
        // そのカインドの決まり方を述べる。
        let note: Rc<str> = Rc::from(format!(
            "インスタンスの型パラメータの{INSTANCE_PARAM_KIND_NOTE}"
        ));
        let mut fixed: Vec<(Ty, Rc<str>)> = head_rigids
            .iter()
            .map(|(_, t, _)| (*t, note.clone()))
            .collect();
        fixed.extend(env.kind_fixed.iter().cloned());
        env.kind_fixed = Rc::from(fixed);
        for d in &i.body {
            match &d.kind {
                DeclKind::Let(b) => {
                    let Some(mname) = binding_name(b) else {
                        return bug("instance: 名前なし");
                    };
                    let rho = self.new_eff_var(0);
                    let ep = self.expected_params_of(&ci, head_ty, &mname)?;
                    let env2 = self.elab_binding(ep, &env, 0, rho, b)?;
                    let inferred = *env2.values.get(mname.as_str()).expect("メソッド");
                    let mark = self.deferred_mark();
                    let r = self.instance_subsume(&ci, head_ty, &pk, b, &mname, inferred);
                    self.at_from(mark, b.meta.span, r)?;
                    self.close_init_row(rho)?;
                }
                DeclKind::LetRec(bs) => {
                    let rho = self.new_eff_var(0);
                    let ci2 = ci.clone();
                    let ep = move |tc: &mut Tc, m: &str| tc.expected_params_of(&ci2, head_ty, m);
                    let env2 = self.elab_rec_bindings(false, &ep, &env, 0, rho, bs)?;
                    for b in bs {
                        let Some(mname) = binding_name(b) else {
                            return bug("instance: 名前なし");
                        };
                        let inferred = *env2.values.get(mname.as_str()).expect("メソッド");
                        let mark = self.deferred_mark();
                        let r = self.instance_subsume(&ci, head_ty, &pk, b, &mname, inferred);
                        self.at_from(mark, b.meta.span, r)?;
                    }
                    self.close_init_row(rho)?;
                }
                _ => return terr("インスタンス本体には let だけが書けます"),
            }
        }
        self.settle_deferred(Deferral::Never, dmark)?;
        self.solve_holes_at(0.max(imark), &pk)?;
        self.release_rigids(&head_rigids)?;
        Ok(())
    }

    fn register_companion(&mut self, tyname: &str) -> R<()> {
        let Some(sm) = self.d.current_module.clone() else {
            return Ok(());
        };
        let m = display(&sm).to_string();
        if tyname != format!("{sm}.{m}") {
            return Ok(());
        }
        let taken = |tc: &mut Tc, which: u8| {
            let a = tc.intern(&sm);
            let has = |tc: &Tc, o| match which {
                0 => tc.d.con_kinds.contains_key(&o),
                1 => tc.d.aliases.contains_key(&o),
                _ => tc.d.effects.contains_key(&o),
            };
            if has(tc, a) {
                return true;
            }
            let b = tc.intern(&m);
            has(tc, b)
        };
        let mo = |tc: &mut Tc| {
            let o = tc.intern(&m);
            tc.d.reserved_type_names.contains(&o)
        };
        if taken(self, 0) || taken(self, 1) || mo(self) {
            terr(format!(
                "module {m} のコンパニオン型 {m} は既存の型 {m} と同名です(module 内の型とトップレベルの型は同名にできません)"
            ))
        } else if taken(self, 2) {
            terr(format!(
                "module {m} のコンパニオン型 {m} は既存のエフェクト {m} と同名です(型とエフェクトは同名にできません)"
            ))
        } else if super::decls::marks_unit(self.d.current_unit) {
            let t = self.intern(tyname);
            let mo = self.intern(&m);
            self.d.unit_synonyms.insert((self.d.current_unit, mo), t);
            Ok(())
        } else {
            let t = self.intern(tyname);
            let mo = self.intern(&m);
            self.add_con_synonym(mo, t);
            Ok(())
        }
    }

    fn no_param_constraints(&self, what: &str, tparams: &[TypeParam]) -> R<()> {
        for tp in tparams {
            if !self.constraint_classes(tp)?.is_empty() {
                return terr(format!(
                    "{what} の型パラメータ {} には型クラスの制約を書けません",
                    tp.name
                ));
            }
        }
        Ok(())
    }

    pub(super) fn check_signature_dicts(
        &mut self,
        span: crate::pos::Span,
        fn_ty: Ty,
        sg: Ty,
    ) -> R<()> {
        let a: Vec<super::Oid> = self.dkeys_of(fn_ty)?.into_iter().map(|(_, c)| c).collect();
        let b: Vec<super::Oid> = self.dkeys_of(sg)?.into_iter().map(|(_, c)| c).collect();
        if a != b {
            return at(span, bug("シグネチャと本体の辞書パラメータが一致しません"));
        }
        Ok(())
    }

    /// 後続の宣言から候補を調べる間だけ、判断を最後まで待つ。
    fn decide(&mut self, tys: &[Ty]) -> R<()> {
        if !self.advice.finding_type() {
            self.check_ambiguity(true, 0, tys)?;
            self.default_numerics()?;
        }
        Ok(())
    }

    fn finish_binding(&mut self, env: &Env, b: &LetBinding, emit: Emit) -> R<()> {
        // 捨てる成分以外は詳細表示の有無や import によらず、既定化後に検査する。
        let names = super::elab::pat_bindings(&b.name);
        for &(x, bound) in &names {
            let Some(&t) = env.values.get(x) else {
                continue;
            };
            if !self.advice.finding_type() && self.has_unbound(t, false)? {
                self.advice.weak = Some(b.name.meta.span);
                let place = if matches!(b.name.kind, PatKind::Var(_)) {
                    "この宣言に"
                } else {
                    "分解パターン全体の後に"
                };
                let (detail, free) = self.details(t, false)?;
                let t = self.repr(t);
                let why = match self.node(t) {
                    TyNode::Con(c, args)
                        if self.prelude_owned("data", c)
                            && matches!(
                                self.display_of(c).as_str(),
                                "Option" | "List" | "Array"
                            )
                            && args.len() == 1
                            && self.has_unbound(args[0], false)?
                            && {
                                let a = self.repr(args[0]);
                                self.var_cell(a).is_some()
                            } =>
                    {
                        "要素型".to_owned()
                    }
                    _ if !free.is_empty()
                        && free
                            .iter()
                            .all(|(_, k, _)| matches!(self.kview(*k), KView::EffRow)) =>
                    {
                        "エフェクト行".to_owned()
                    }
                    _ => "型".to_owned(),
                };
                let ty = if self.type_details {
                    detail
                } else {
                    self.show(t)?
                };
                return Err(Fail::TypeAt(
                    bound,
                    format!(
                        "{} の{why}が決まりません。{place}型注釈が必要です(LangSpec §6.2)\n  推論した型: {ty}",
                        display(x)
                    ),
                ));
            }
        }
        if emit != Emit::None && (self.type_details || matches!(b.name.kind, PatKind::Var(_))) {
            for (x, _) in names {
                let Some(&t) = env.values.get(x) else {
                    continue;
                };
                let s = self.show_type(t, true)?;
                if emit == Emit::All {
                    self.current_out
                        .push(OutLine::Binding(format!("{} : {s}", display(x))));
                }
            }
        }
        Ok(())
    }

    /// 型変数の表示名に使わない綴りの集合に、名前 `name` の成分を入れる(Diktor の `note_shown_name`)。
    ///
    /// 単位の接頭辞を外した名前を `.` で分け、それぞれの成分を入れる。
    fn note_shown_name(&mut self, name: &str) {
        for part in display(name).split('.') {
            self.d.shown_taken.insert(part.to_string());
        }
    }

    /// 宣言の並び `decls` が宣言する newtype、型エイリアス、エフェクト、型クラスの名前を、
    /// 型変数の表示名に使わない綴りの集合に入れる(Diktor の `note_decl_names`)。
    ///
    /// module は中へ下り、中の宣言の名前に `prefix` と module の名前を前に付けて渡す。
    /// module の名前は、中にこれらの宣言があるときにだけ、その宣言の名前 `M.T` の成分として集合に入る。
    /// これらの宣言を持たない module の名前は入らない。
    /// 平坦化した後の宣言は名前が `M.T` になっているので、平坦化の前でも後でも、集合に入る綴りは同じである。
    /// 型の表示はパス 1a と 1b の診断でも行うので、宣言を登録する各パスより前に呼ぶ。
    pub(crate) fn note_decl_names(&mut self, prefix: &str, decls: &[Decl]) {
        for node in decls {
            let name = match &node.kind {
                DeclKind::Type(t) => &t.name,
                DeclKind::Newtype(n) => &n.name,
                DeclKind::Effect(e) => &e.name,
                DeclKind::Class(c) => &c.name,
                DeclKind::Module(_, m, body) => {
                    self.note_decl_names(&format!("{prefix}{m}."), body);
                    continue;
                }
                _ => continue,
            };
            if prefix.is_empty() {
                self.note_shown_name(name);
            } else {
                self.note_shown_name(&format!("{prefix}{name}"));
            }
        }
    }

    /// 宣言の並びを処理する(Diktor の `process_decls`)。
    pub(crate) fn process_decls(
        &mut self,
        allowed: &[&str],
        env: &Env,
        decls: &[Decl],
        emit: Emit,
    ) -> R<Env> {
        self.note_decl_names("", decls);
        let eff0 = self.toplevel_eff(allowed);
        // パス 1a: 型の名前、型構成子と型エイリアスのカインド、エフェクトの名前を登録する。
        // newtype と型エイリアスの型パラメータのカインドは、パラメータに書いた形だけで、ここで決まる。
        // パス 1a が終わると、すべての型構成子とエイリアスのカインドが決まっているので、
        // 後のパスは本体を 1 度だけ読めばよく、カインドの既定化も要らない。
        // 型パラメータの重複は、宣言ごとに、登録の前に調べる。
        for node in decls {
            check_decl_tparams(node)?;
            let r = self.with_decl_scope(node.meta.id, |tc| match &node.kind {
                DeclKind::Type(t) => {
                    tc.no_param_constraints(
                        &format!("型エイリアス {}", display(&t.name)),
                        &t.params,
                    )?;
                    // 結果のカインドの注釈に書けるのは、Type と EffectRow の 2 語である。
                    // 省略は Type と同じである。データの行とリージョンのエイリアスは書けない。
                    match t.kind.as_deref() {
                        None | Some("Type" | "EffectRow") => {}
                        Some(w) => {
                            return terr(format!(
                                "型エイリアス {} の結果のカインドの注釈に {w} は書けません(書けるのは Type、EffectRow です)",
                                display(&t.name)
                            ));
                        }
                    }
                    tc.register_companion(&t.name)?;
                    let al_name = tc.intern(&t.name);
                    let mut al_kinds = Vec::new();
                    for tp in &t.params {
                        al_kinds.push(tc.written_kind(tp)?);
                    }
                    tc.add_alias(super::AliasInfo {
                        al_name,
                        al_params: t.params.clone(),
                        al_kinds,
                        al_kind: t.kind.clone(),
                        al_body: t.body.clone(),
                        al_module: tc.d.current_module.clone(),
                        al_unit: tc.d.current_unit,
                    })
                }
                DeclKind::Newtype(n) => {
                    tc.no_param_constraints(&format!("newtype {}", display(&n.name)), &n.params)?;
                    let no = tc.intern(&n.name);
                    tc.check_companion_twin("newtype", no)?;
                    tc.claim_type_name("newtype", no)?;
                    tc.register_companion(&n.name)?;
                    let no = tc.intern(&n.name);
                    if tc.prelude_owned("data", no) && !tc.d.in_prelude {
                        return terr(format!(
                            "標準環境の newtype {} は再宣言できません",
                            display(&n.name)
                        ));
                    }
                    let mut k = tc.k_star;
                    for tp in n.params.iter().rev() {
                        let a = tc.written_kind(tp)?;
                        k = tc.k_arrow2(a, k);
                    }
                    let no = tc.intern(&n.name);
                    tc.d.con_kinds.insert(no, k);
                    Ok(())
                }
                DeclKind::Effect(e) => {
                    let o = tc.intern(&e.name);
                    tc.declare_effect(o)
                }
                _ => Ok(()),
            });
            at(node.meta.span, r)?;
        }
        // パス 1b: newtype、effect、type class を登録する。
        let mut class_checks: Vec<(usize, Vec<ClassCheck>)> = Vec::new();
        let mut env = env.clone();
        for (idx, node) in decls.iter().enumerate() {
            let r = self.with_decl_scope(node.meta.id, |tc| match &node.kind {
                DeclKind::Newtype(n) => tc.register_newtype(&env, n).map(|_| None),
                DeclKind::Effect(e) => tc.register_effect(&env, e).map(|_| None),
                DeclKind::Class(c) => {
                    let (methods, checks) = tc.register_class(&env, c)?;
                    let mut e2 = env.clone();
                    for (mn, ty) in &methods {
                        e2 = tc.add_method(&e2, &c.name, mn, *ty);
                    }
                    Ok(Some((e2, checks)))
                }
                _ => Ok(None),
            });
            if let Some((e2, checks)) = at(node.meta.span, r)? {
                env = e2;
                class_checks.push((idx, checks));
            }
        }
        // パス 1b の後処理: メソッドの型パラメータのクラス名を検査し、register_class が返した検査(run_class_check)を実行する。
        for (idx, node) in decls.iter().enumerate() {
            let r = self.with_decl_scope(node.meta.id, |tc| match &node.kind {
                DeclKind::Class(c) => {
                    for v in &c.vals {
                        for tp in &v.tparams {
                            tc.class_names_of(tp)?;
                        }
                    }
                    if let Some((_, checks)) = class_checks.iter().find(|(i, _)| *i == idx) {
                        for (name, ty, mt) in checks.clone() {
                            tc.run_class_check(&name, ty, &mt)?;
                        }
                    }
                    Ok(())
                }
                _ => Ok(()),
            });
            at(node.meta.span, r)?;
        }
        // パス 1c: インスタンスを登録する。
        for node in decls {
            if let DeclKind::Instance(i) = &node.kind {
                let r = self.with_decl_scope(node.meta.id, |tc| tc.register_instance(i));
                at(node.meta.span, r)?;
            }
        }
        self.unify_reset();
        self.collect_later_decls(decls);
        env = self.with_deferral(Deferral::Always, |tc| -> R<Env> {
            let mut base = env.clone();
            let mut start = 0;
            for (i, node) in decls.iter().enumerate() {
                tc.advice.weak = None;
                tc.advice.effect_conflict = false;
                tc.advice.partial_signature = false;
                match tc.step(&env, eff0, node, emit) {
                    Ok(next) => env = next,
                    Err(error) if is_term(node) => {
                        let (target, initial, from) = if let Some(span) = tc.advice.weak {
                            (Target::Weak(span), &env, i)
                        } else if tc.advice.effect_conflict {
                            (Target::Rows, &base, start)
                        } else if tc.advice.partial_signature {
                            (Target::Recursive, &env, i)
                        } else {
                            return Err(error);
                        };
                        return Err(tc.with_advice(error, target, initial, eff0, &decls[from..]));
                    }
                    Err(error) => return Err(error),
                }
                if !is_term(node) {
                    base = env.clone();
                    start = i + 1;
                }
            }
            Ok(env)
        })?;
        Ok(env)
    }

    /// 宣言を 1 つ処理する(Diktor の `process_decls` の `step`)。
    pub(super) fn step(&mut self, env: &Env, eff0: Ty, node: &Decl, emit: Emit) -> R<Env> {
        let wbefore = self.warnings.len();
        let mark = self.deferred_mark();
        self.enter_decl(node);
        let r = self.with_decl_scope(node.meta.id, |tc| -> R<Env> {
            let env2 = tc.step_inner(env, eff0, node, emit)?;
            if !is_term(node) {
                tc.settle_deferred(Deferral::Never, 0)?;
                tc.default_numerics()?;
            }
            if !tc.advice.finding_type() {
                tc.check_number_ranges()?;
                tc.solve_holes_at(0, &[])?;
                if let Some(h) = tc.first_unsolved_hole() {
                    let hd = tc.hole(h);
                    let name = tc.display_of(hd.h_cls);
                    return Err(Fail::TypeAt(
                        hd.h_loc.unwrap_or_default(),
                        format!("曖昧な制約: {name} を満たす型が決まりません(この宣言か式文の中で型注釈を追加してください。LangSpec §6.2)"),
                    ));
                }
            }
            tc.opened_rows.clear();
            Ok(env2)
        });
        let env2 = self.at_from(mark, node.meta.span, r)?;
        let constraints = self.drain_shared();
        if emit == Emit::All {
            self.current_out
                .extend(self.later.notes.drain(..).map(OutLine::Constraint));
            self.current_out
                .extend(constraints.into_iter().map(OutLine::Constraint));
        }
        match emit {
            Emit::None => {}
            Emit::All => {
                for i in wbefore..self.warnings.len() {
                    let w = self.warnings[i].clone();
                    self.current_out.push(OutLine::Warning(w));
                }
            }
            Emit::Warnings(u) => {
                // 起点でない単位の警告には、どのファイルの警告かを示すパスを先頭に付ける。
                let p = self.unit_path(u);
                for i in wbefore..self.warnings.len() {
                    let w = format!("{p}: {}", self.warnings[i]);
                    self.current_out.push(OutLine::Warning(w));
                }
            }
        }
        Ok(env2)
    }

    fn step_inner(&mut self, env: &Env, eff0: Ty, node: &Decl, emit: Emit) -> R<Env> {
        match &node.kind {
            DeclKind::Type(t) => {
                if t.is_pub {
                    Self::check_pub_type("pub な型エイリアス", &t.body)?;
                }
                let o = self.intern(&t.name);
                let info = self.d.aliases[&o].clone();
                let lvl = 1;
                let rigids = self.make_rigids(Some(&info.al_kinds), lvl, &info.al_params)?;
                let env_ty = env.with_types(&rigids);
                match info.al_kind.as_deref() {
                    Some("EffectRow") => {
                        self.elab_eff(&env_ty, lvl, &info.al_body)?;
                    }
                    _ => {
                        // 注釈のないエイリアスと Type のエイリアスの本体は、カインドが Type でなければならない。
                        // 展開した本体が型パラメータそのものであるエイリアス(type Id[A] = A)も、同じ検査を通る。
                        let body = &info.al_body;
                        let ty = self.elab_type(&env_ty, lvl, body)?;
                        let r = (|| {
                            let k = self.kind_of_exp(&env_ty, body, ty)?;
                            self.check_alias_body_kind(display(&t.name), k, ty)
                        })();
                        at(body.meta.span, r)?;
                        if t.is_pub {
                            let params: Vec<_> = rigids.iter().map(|(_, t, _)| *t).collect();
                            if let Some(con) = self.alias_target(ty, &params)
                                && self.d.datas.get(&con).is_some_and(|d| !d.dd_public)
                            {
                                self.d.abstract_types.insert(o, con);
                                self.note_spelling(self.d.current_unit, o, false, display(&t.name));
                            }
                        }
                    }
                }
                self.release_rigids(&rigids)?;
                Ok(env.clone())
            }
            DeclKind::Let(b) => {
                let mut env3 = self.elab_binding(None, env, 0, eff0, b)?;
                for x in pat_var_names(&b.name) {
                    let g = GRef::Decl(b.meta.id, x.clone());
                    if let Some(t) = env3.values.get(x.as_str()).copied() {
                        self.top_types.insert(g.clone(), t);
                    }
                    env3.tops = env3.tops.add(Rc::from(x.as_str()), g);
                }
                let bt = self.get_ty(b.meta.id)?;
                // 判定が型変数に新しい制約を付けることがあるので、曖昧性検査、既定化、型の表示より前に行う。
                self.settle_deferred(Deferral::Never, 0)?;
                self.decide(&[bt])?;
                self.finish_binding(&env3, b, emit)?;
                Ok(env3)
            }
            DeclKind::LetRec(bs) => {
                let env2 = self.elab_rec_bindings(true, &|_, _| Ok(None), env, 0, eff0, bs)?;
                let mut tys = Vec::new();
                for b in bs {
                    tys.push(self.get_ty(b.meta.id)?);
                }
                self.settle_deferred(Deferral::Never, 0)?;
                self.decide(&tys)?;
                for b in bs {
                    self.finish_binding(&env2, b, emit)?;
                }
                Ok(env2)
            }
            DeclKind::Exp(e) => {
                let hmark = self.hole_mark();
                let mark = self.class_mark();
                let value = super::elab::is_value(e);
                let t = self.elab_exp(env, if value { 1 } else { 0 }, eff0, e)?;
                let ws = self.ex_drain(0, 0, &[t], true)?;
                for w in ws {
                    self.warn(w);
                }
                self.settle_deferred(Deferral::Never, 0)?;
                if value && self.has_unbound(t, true)? {
                    self.check_ambiguity(false, 0, &[t])?;
                    self.generalize(0, t)?;
                    let dps = self.dkeys_of(t)?;
                    if !dps.is_empty() {
                        self.set_dict(node.meta.id, DictInfo::Abs(dps.clone()));
                    }
                    self.solve_holes_at(hmark, &dps)?;
                    if !self.advice.finding_type() {
                        self.default_numerics()?;
                    }
                } else {
                    if value {
                        self.lower_levels(mark, 0, t)?;
                    }
                    self.decide(&[t])?;
                }
                if emit != Emit::None {
                    let s = self.show_type(t, false)?;
                    if emit == Emit::All {
                        self.current_out.push(OutLine::Binding(format!("_ : {s}")));
                    }
                }
                Ok(env.clone())
            }
            DeclKind::Extern(ex) => {
                if ex.abi != "prim" && ex.abi != "C" {
                    return terr(format!(
                        "未知の extern リンケージ: {}(prim か C を指定してください)",
                        ex.abi
                    ));
                }
                if ex.is_pub {
                    Self::check_pub_annots(
                        Some(&ex.abi),
                        Some(&ex.params),
                        ex.ret.as_ref(),
                        ex.eff.as_ref(),
                    )?;
                }
                let cu = self.d.current_unit;
                self.add_extern(cu, &ex.prim, &ex.name)?;
                let lvl = 1;
                let rigids: Rigids = self.make_rigids(None, lvl, &ex.tparams)?;
                let env_ty = env.with_types(&rigids);
                let mut seen = Vec::new();
                let param_tys: Vec<Ty> = ex.params.iter().map(|_| self.new_var(lvl)).collect();
                // 外部関数には本体がないので、引数のパターンは照合にも束縛にも使わない。
                // 変数と `_`(どちらも型注釈を付けてよい)のほかのパターンは、書いた条件が診断なしに無視されるので拒否する。
                for p in &ex.params {
                    let mut q = p;
                    while let PatKind::Annot(sub, _) = &q.kind {
                        q = sub;
                    }
                    if !matches!(q.kind, PatKind::Var(_) | PatKind::Wildcard) {
                        return Err(Fail::TypeAt(
                            p.meta.span,
                            "extern の引数に書けるパターンは、変数か _ だけです(外部関数には本体がないので、パターンを照合しません)"
                                .to_string(),
                        ));
                    }
                }
                let mut e2 = env_ty.clone();
                for (p, t) in ex.params.iter().zip(param_tys.iter()) {
                    e2 = self.elab_pat(&e2, lvl, &mut seen, *t, p)?;
                }
                let fn_eff = match &ex.eff {
                    Some(e) => self.elab_eff(&env_ty, lvl, e)?,
                    None if ex.abi == "C" => {
                        let (b, u, e) = (self.eff_blocking, self.t_unit, self.row_empty);
                        self.extend(b, u, e)
                    }
                    None => self.new_eff_var(lvl),
                };
                let ret_ty = match &ex.ret {
                    Some(t) => self.elab_value_type(&env_ty, lvl, "返り値の型注釈", t)?,
                    None => self.new_var(lvl),
                };
                if ex.abi == "C"
                    && let Some((arg_cons, ret_con, rendered)) = self.c_known_signature(&ex.prim)
                {
                    let mut ok = param_tys.len() == arg_cons.len();
                    if ok {
                        for (t, c) in param_tys.iter().zip(arg_cons.iter()) {
                            if !self.is_con0(*t, *c) {
                                ok = false;
                                break;
                            }
                        }
                    }
                    ok = ok && self.is_con0(ret_ty, ret_con);
                    if !ok {
                        return terr(format!(
                            "extern \"C\" の既知名 {} の型は {rendered} でなければなりません",
                            ex.prim
                        ));
                    }
                }
                // プリミティブの既知名も、引数と返り値の型をシグネチャの表と照合する。
                // 実装は引数の値を宣言の型のとおりに読むので、型の合わない宣言を受理できない。
                if ex.abi == "prim"
                    && let Some(sig) = Tc::prim_known_signature(&ex.prim)
                {
                    let (arg_names, ret_name) = sig;
                    let mut ok = param_tys.len() == arg_names.len();
                    if ok {
                        for (t, n) in param_tys.iter().zip(arg_names.iter()) {
                            let c = self.intern(n);
                            if !self.is_con0(*t, c) {
                                ok = false;
                                break;
                            }
                        }
                    }
                    // __panic、__exit の返り値と __array_empty の要素型は、
                    // この宣言の制約のない型パラメータでなければならない。
                    let free_param = |tc: &mut Tc, t| {
                        let r = tc.repr(t);
                        let TyNode::Var(cell) = *tc.node_ref(r) else {
                            return false;
                        };
                        ex.tparams.iter().zip(rigids.iter()).any(|(tp, (_, _, c))| {
                            *c == cell && tc.constraint_classes(tp).is_ok_and(|cs| cs.is_empty())
                        })
                    };
                    ok = ok
                        && match ret_name {
                            None => free_param(self, ret_ty),
                            Some(n @ ("Array[A]" | "Array[String]")) => {
                                let array = self.intern("Array");
                                let r = self.repr(ret_ty);
                                match self.node_ref(r) {
                                    TyNode::Con(c, args) if *c == array && args.len() == 1 => {
                                        let elem = args[0];
                                        if n == "Array[A]" {
                                            free_param(self, elem)
                                        } else {
                                            self.is_con0(elem, self.o_string)
                                        }
                                    }
                                    _ => false,
                                }
                            }
                            Some("Unit") => self.is_unit(ret_ty),
                            Some(_) if ex.prim == "__stdin_read_line" => self.is_stdin_line(ret_ty),
                            Some(n) => {
                                let c = self.intern(n);
                                self.is_con0(ret_ty, c)
                            }
                        };
                    if !ok {
                        return terr(format!(
                            "extern \"prim\" の既知名 {} の型は {} でなければなりません",
                            ex.prim,
                            super::show_prim_known_signature(sig)
                        ));
                    }
                    if matches!(
                        ex.prim.as_str(),
                        "__stdin_read_byte"
                            | "__stdin_read_line"
                            | "__app_args"
                            | "__stderr_write"
                            | "__exit"
                    ) {
                        let console = self.intern("Console");
                        let eff = self.repr(fn_eff);
                        if !self.prelude_owned("effect", console)
                            || !matches!(self.node_ref(eff), TyNode::RowExtend(c, _, tail)
                                if *c == console && matches!(self.node_ref(*tail), TyNode::RowEmpty))
                        {
                            return terr(format!(
                                "{} のエフェクトはプレリュードの @ Console でなければなりません",
                                ex.prim
                            ));
                        }
                    }
                }
                let row = self.closed_item_row(&param_tys);
                let p = self.record(row);
                let ty = self.arrow(p, ret_ty, fn_eff);
                self.generalize(0, ty)?;
                self.release_rigids(&rigids)?;
                self.check_tparam_kinds(&rigids)?;
                let dps = self.dkeys_of(ty)?;
                self.check_tparam_constraints(&rigids, &dps)?;
                if !dps.is_empty() {
                    self.set_dict(node.meta.id, DictInfo::Abs(dps));
                }
                if emit != Emit::None {
                    let s = self.show_type(ty, true)?;
                    if emit == Emit::All {
                        self.current_out
                            .push(OutLine::Binding(format!("{} : {s}", display(&ex.name))));
                    }
                }
                Ok(self.add_top(env, &ex.name, ty, GRef::Decl(node.meta.id, ex.name.clone())))
            }
            DeclKind::Newtype(_) | DeclKind::Effect(_) | DeclKind::Class(_) => Ok(env.clone()),
            DeclKind::Instance(i) => {
                self.check_instance_bodies(env, node, i)?;
                let mut tys = Vec::new();
                for d in &i.body {
                    match &d.kind {
                        DeclKind::Let(b) => tys.push(self.get_ty(b.meta.id)?),
                        DeclKind::LetRec(bs) => {
                            for b in bs {
                                tys.push(self.get_ty(b.meta.id)?);
                            }
                        }
                        _ => {}
                    }
                }
                self.check_ambiguity(true, 0, &tys)?;
                Ok(env.clone())
            }
            DeclKind::Module(..) => {
                bug("module が平坦化されていません(flatten_modules を先に呼んでください)")
            }
        }
    }

    /// 型検査の状態を、プログラムの検査を始めるときの状態に戻す(Diktor の `start_program`)。
    pub(crate) fn start_program(&mut self) {
        self.warnings.clear();
        self.unify_reset();
        self.ex.pending.clear();
        self.ranged_numbers.clear();
        self.group_stack.clear();
        self.opened_rows.clear();
    }

    /// プレリュードを検査する(Diktor の `check_prelude`)。
    pub(crate) fn check_prelude(&mut self, prelude: &[Decl]) -> R<Env> {
        self.d.in_prelude = true;
        let env0 = self.initial_env();
        let r = self.process_decls(super::elab_bind::TOP_EFFECTS, &env0, prelude, Emit::None);
        self.d.in_prelude = false;
        r
    }

    /// 単位を検査する(Diktor の `check_unit`)。
    ///
    /// 起点の単位では束縛の型を表示する行と警告を出し、起点でない単位では警告だけを出す。
    pub(crate) fn check_unit(&mut self, unit: super::UnitId, env: &Env, decls: &[Decl]) -> R<Env> {
        let saved = self.d.current_unit;
        self.d.current_unit = unit;
        let emit = if unit == super::decls::ROOT_UNIT {
            Emit::All
        } else {
            Emit::Warnings(unit)
        };
        let r = self.process_decls(super::elab_bind::TOP_EFFECTS, env, decls, emit);
        self.d.current_unit = saved;
        r
    }
}

/// `ClassDecl` の import に未使用の警告が出ないようにするための関数である。どこからも呼ばない。
/// `ClassDecl` は `register_class` が引数の型に使っているので、この関数がなくても警告は出ない。
#[allow(dead_code)]
fn _unused(_: &ClassDecl) {}
