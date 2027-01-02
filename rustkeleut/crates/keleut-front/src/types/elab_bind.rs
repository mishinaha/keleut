//! 束縛と再帰群を精緻化する(Diktor の `elab.ml` の §11.28〜§11.30 に対応する)。

use super::elab::{GroupRec, irrefutable_pat, is_value, outer_eff_written};
use super::fx::HashSet;
use super::unify::Deferral;
use super::{
    Cell, DictInfo, Env, Evidence, Fail, GRef, Hole, Oid, R, Tc, Ty, TyNode, at, guard, terr,
};
use crate::ast::{ExpKind, LetBinding, NodeId, Pat, PatKind, TypeExpKind};
use std::rc::Rc;

/// メソッドの名前から、期待する引数の型を求める関数(Diktor の `expected_params` に対応する)。
pub(crate) type ExpectedParams<'a> = &'a dyn Fn(&mut Tc, &str) -> R<Option<Vec<Ty>>>;

/// 再帰群のどの本体よりも先に準備する関数束縛の型。
struct RecFunction {
    args: Vec<Ty>,
    ret: Ty,
    eff: Ty,
}

fn rec_advice(name: &str) -> String {
    let x = super::display(name);
    format!(
        "{x} は再帰群の中では単相です。多相に使うには、{x} の引数と返り値の型、エフェクト行(純粋なら @ {{}})を明記してください。"
    )
}

/// スコーレム定数の並び。各項目は、型パラメータの名前、型、セルの組である。
pub(crate) type Rigids = Vec<(String, Ty, Cell)>;

/// 通常のファイルの初期化で使用できるエフェクト（LangSpec §13.7）。
pub(super) const TOP_EFFECTS: &[&str] = &["Console", "Blocking"];

impl Tc {
    fn method_param_tys(&mut self, lvl: i32, expected: Option<Vec<Ty>>, params: &[Pat]) -> Vec<Ty> {
        let fresh: Vec<Ty> = params.iter().map(|_| self.new_var(lvl)).collect();
        match expected {
            Some(ets) if ets.len() == params.len() => params
                .iter()
                .zip(ets.into_iter().zip(fresh))
                .map(|(p, (e, f))| match p.kind {
                    PatKind::Var(_) | PatKind::Wildcard => e,
                    _ => f,
                })
                .collect(),
            _ => fresh,
        }
    }

    fn finish_binding_dicts(
        &mut self,
        id: NodeId,
        gen_: bool,
        rigids: &Rigids,
        hmark: i64,
        fn_ty: Ty,
    ) -> R<()> {
        let dps = if gen_ {
            self.dkeys_of(fn_ty)?
        } else {
            Vec::new()
        };
        if gen_ {
            self.check_tparam_constraints(rigids, &dps)?;
        }
        if !dps.is_empty() {
            self.set_dict(id, DictInfo::Abs(dps.clone()));
        }
        self.solve_holes_at(hmark, &dps)
    }

    fn queue_params(&mut self, params: &[Pat], tys: &[Ty]) {
        for (p, t) in params.iter().zip(tys.iter()) {
            if !irrefutable_pat(p) {
                self.ex_queue(vec![(p.clone(), false)], *t);
            }
        }
    }

    /// `let` の束縛を精緻化し、束縛した名前を追加した環境を返す(Diktor の `elab_binding` に対応する)。
    pub(crate) fn elab_binding(
        &mut self,
        expected_params: Option<Vec<Ty>>,
        env: &Env,
        level: i32,
        eff: Ty,
        b: &LetBinding,
    ) -> R<Env> {
        guard()?;
        let mark = self.deferred_mark();
        let previous = self.shared.enter_binding(b);
        let r = self.elab_binding_inner(expected_params, env, level, eff, b);
        self.shared.leave_binding(previous);
        let env = self.at_from(mark, b.meta.span, r)?;
        Ok(self.watch_binding(env, b))
    }

    fn elab_binding_inner(
        &mut self,
        expected_params: Option<Vec<Ty>>,
        env: &Env,
        level: i32,
        eff: Ty,
        b: &LetBinding,
    ) -> R<Env> {
        if b.is_pub {
            let tps = Tc::pub_tparams(env, &b.tparams);
            self.check_pub_annots(tps, b.params.as_deref(), b.ret.as_ref(), b.eff.as_ref())?;
        }
        let is_fun = b.params.is_some();
        let gen_ = is_fun || is_value(&b.body);
        if !gen_ && !b.tparams.is_empty() {
            return terr(
                "非値の束縛に型パラメータは付けられません(値制限。関数にするか値を束縛してください)",
            );
        }
        let lvl = level + 1;
        let mark = self.class_mark();
        let hmark = self.hole_mark();
        let dmark = self.deferred_mark();
        let rigids = self.make_rigids(None, lvl, &b.tparams)?;
        let mut env_ty = env.with_types(&rigids);
        if self.type_details
            && super::unbound::binds_function(b)
            && let PatKind::Var(x) = &b.name.kind
        {
            env_ty.nonrec_name = x.rsplit('.').next().map(Rc::from);
        }
        let fn_ty = match &b.params {
            Some(params) => {
                let mut seen = Vec::new();
                let param_tys = self.method_param_tys(lvl, expected_params.clone(), params);
                let mut env2 = env_ty.clone();
                for (p, t) in params.iter().zip(param_tys.iter()) {
                    env2 = self.elab_pat(&env2, lvl, &mut seen, *t, p)?;
                }
                let fn_eff = match &b.eff {
                    Some(e) => self.elab_eff(&env_ty, lvl, e)?,
                    None if b.is_pub => self.new_pub_pure_row(),
                    None => self.new_eff_var(lvl),
                };
                let ret_ty = match &b.ret {
                    Some(t) => self.elab_value_type(&env_ty, lvl, "返り値の型注釈", t)?,
                    None => self.new_var(lvl),
                };
                let body_ty = self.elab_exp(&env2, lvl, fn_eff, &b.body)?;
                let sub = self.subsume_closed(lvl, body_ty, ret_ty)?;
                match self.unify(ret_ty, sub) {
                    Err(Fail::Type(msg)) if b.ret.is_some() => {
                        return terr(format!("注釈された返り値型を満たしません({msg})"));
                    }
                    r => r?,
                }
                self.queue_params(params, &param_tys);
                let row = self.closed_item_row(&param_tys);
                let p = self.record(row);
                self.arrow(p, ret_ty, fn_eff)
            }
            None => {
                let vty = match &b.ret {
                    None => self.new_var(lvl),
                    Some(t) => {
                        let ty = self.elab_value_type_outer(&env_ty, lvl, "型注釈", t)?;
                        let rt = self.repr(ty);
                        match (&t.kind, self.node(rt)) {
                            (TypeExpKind::Arrow(_, _, Some(_)), TyNode::Arrow(..)) => ty,
                            (TypeExpKind::Arrow(_, _, None), TyNode::Arrow(a, r, _))
                                if b.is_pub =>
                            {
                                let e = self.row_empty;
                                self.arrow(a, r, e)
                            }
                            _ => ty,
                        }
                    }
                };
                let body_ty = self.elab_exp(&env_ty, lvl, eff, &b.body)?;
                let body_ty = self.subsume_closed(lvl, body_ty, vty)?;
                if b.is_pub && !outer_eff_written(b) {
                    self.unify_pub_value_annot(vty, body_ty, &|msg| {
                        Fail::Type(format!("注釈された型を満たしません({msg})"))
                    })?;
                } else {
                    match self.unify(vty, body_ty) {
                        Err(Fail::Type(msg)) if b.ret.is_some() => {
                            return terr(format!("注釈された型を満たしません({msg})"));
                        }
                        r => r?,
                    }
                }
                vty
            }
        };
        self.set_ty(b.meta.id, fn_ty);
        match &b.name.kind {
            PatKind::Var(_) | PatKind::Wildcard => {
                let ws = self.ex_drain(level, &[fn_ty], gen_)?;
                for w in ws {
                    self.warn(w);
                }
                // 保留した制約は、型を決める処理(`ex_drain` と `reclose_opened_tail`)がすべて済んだ後で、
                // 穴を解く `finish_binding_dicts` より前に調べ直す。
                // 一般化しない束縛では、判定が型変数に付けた制約も `lower_levels` の対象にする。
                if gen_ {
                    let keep = self.outside(level, &[fn_ty])?;
                    self.settle_deferred(keep, dmark)?;
                    self.check_ambiguity(false, level, &[fn_ty])?;
                    self.generalize(level, fn_ty)?;
                } else {
                    self.reclose_opened_tail(lvl, fn_ty)?;
                    self.settle_deferred(Deferral::Always, dmark)?;
                    self.lower_levels(mark, level, fn_ty)?;
                }
                self.release_rigids(&rigids)?;
                self.check_tparam_kinds(&rigids)?;
                self.finish_binding_dicts(b.meta.id, gen_, &rigids, hmark, fn_ty)?;
                match &b.name.kind {
                    PatKind::Var(x) => {
                        Ok(env.add_local(x, fn_ty, self.type_details.then_some(b.name.meta.span)))
                    }
                    _ => Ok(env.clone()),
                }
            }
            _ => {
                if !gen_ {
                    self.reclose_opened_tail(lvl, fn_ty)?;
                    self.lower_levels(mark, level, fn_ty)?;
                }
                let mut seen = Vec::new();
                let env2 = self.elab_pat(env, level, &mut seen, fn_ty, &b.name)?;
                self.ex_queue(vec![(b.name.clone(), false)], fn_ty);
                let ws = self.ex_drain(level, &[fn_ty], false)?;
                for w in ws {
                    self.warn(w);
                }
                self.settle_deferred(Deferral::Always, dmark)?;
                self.lower_levels(mark, level, fn_ty)?;
                self.release_rigids(&rigids)?;
                self.check_tparam_kinds(&rigids)?;
                self.finish_binding_dicts(b.meta.id, false, &rigids, hmark, fn_ty)?;
                Ok(env2)
            }
        }
    }

    // ---- 再帰群 ----

    /// `let rec` の再帰群を精緻化し、束縛した名前を追加した環境を返す(Diktor の `elab_rec_bindings` に対応する)。
    pub(crate) fn elab_rec_bindings(
        &mut self,
        top: bool,
        expected_params: ExpectedParams,
        env: &Env,
        level: i32,
        eff: Ty,
        bs: &[LetBinding],
    ) -> R<Env> {
        guard()?;
        let dmark = self.deferred_mark();
        // 再帰群の束縛は同時に束縛するので、同じ名前を 2 回束縛できない。位置は、2 回目の束縛の名前にする。
        for (k, b) in bs.iter().enumerate() {
            if let PatKind::Var(x) = &b.name.kind
                && bs[..k]
                    .iter()
                    .any(|p| matches!(&p.name.kind, PatKind::Var(y) if y == x))
            {
                return Err(Fail::TypeAt(
                    b.name.meta.span,
                    format!("let rec の再帰群の中で {x} が二重に束縛されています"),
                ));
            }
        }
        let lvl = level + 1;
        let mut tps: Vec<Rigids> = Vec::new();
        for b in bs {
            let r = self.make_rigids(None, lvl, &b.tparams);
            tps.push(at(b.meta.span, r)?);
        }
        // 束縛の名前と、本体を検査する前に決める型。
        let mut names: Vec<(String, Ty)> = Vec::new();
        let mut sigs: Vec<Option<RecFunction>> = Vec::new();
        for (b, rigids) in bs.iter().zip(tps.iter()) {
            match (&b.params, &b.body.kind) {
                (None, ExpKind::Lambda(_)) | (Some(_), _) => {}
                (None, _) => return terr("let rec の右辺は関数でなければなりません"),
            }
            match &b.name.kind {
                PatKind::Var(x) => {
                    let r = (|| -> R<(Ty, Option<RecFunction>)> {
                        let env_ty = env.with_types(rigids);
                        if b.is_pub {
                            self.check_pub_annots(
                                Tc::pub_tparams(env, &b.tparams),
                                b.params.as_deref(),
                                b.ret.as_ref(),
                                b.eff.as_ref(),
                            )?;
                        }
                        if let Some(ps) = &b.params {
                            let eff = match &b.eff {
                                Some(e) => self.elab_eff(&env_ty, lvl, e)?,
                                None if b.is_pub => self.new_pub_pure_row(),
                                None => self.new_eff_var(lvl),
                            };
                            let ret = match &b.ret {
                                Some(t) => {
                                    self.elab_value_type(&env_ty, lvl, "返り値の型注釈", t)?
                                }
                                None => self.new_var(lvl),
                            };
                            let expected = expected_params(self, x)?;
                            let args = self.method_param_tys(lvl, expected, ps);
                            let row = self.closed_item_row(&args);
                            let p = self.record(row);
                            Ok((
                                self.arrow(p, ret, eff),
                                Some(RecFunction { args, ret, eff }),
                            ))
                        } else {
                            let ty = match &b.ret {
                                Some(t) => {
                                    let ty =
                                        self.elab_value_type_outer(&env_ty, lvl, "型注釈", t)?;
                                    let rt = self.repr(ty);
                                    match (&t.kind, self.node(rt)) {
                                        (
                                            TypeExpKind::Arrow(_, _, None),
                                            TyNode::Arrow(a, r, _),
                                        ) if b.is_pub => self.arrow(a, r, self.row_empty),
                                        _ => ty,
                                    }
                                }
                                None => self.new_var(lvl),
                            };
                            Ok((ty, None))
                        }
                    })();
                    let (ty, s) = at(b.meta.span, r)?;
                    let n = (x.clone(), ty);
                    names.push(n);
                    sigs.push(s);
                }
                _ => return terr("let rec の束縛はパターンにできません"),
            }
        }
        let bind_names = |tc: &mut Tc, env: &Env, names: &[(String, Ty)]| -> Env {
            let mut e = env.clone();
            for (b, (x, t)) in bs.iter().zip(names.iter()) {
                e = if top {
                    tc.add_top(&e, x, *t, GRef::Decl(b.meta.id, x.clone()))
                } else {
                    e.add_local(x, *t, tc.type_details.then_some(b.name.meta.span))
                };
            }
            e
        };
        // 完全なシグネチャを持つ束縛は、群の中からも、群の外からと同じ一般化した型で参照する。
        // 完全なシグネチャを持たない束縛は、単相の pre で参照する。
        let mut signatures = Vec::with_capacity(names.len());
        let mut rec_names = Vec::with_capacity(names.len());
        for (b, (x, pre)) in bs.iter().zip(&names) {
            let sig = self.signature_of_binding(env, b)?;
            rec_names.push((x.clone(), sig.unwrap_or(*pre)));
            signatures.push(sig);
        }
        let env_rec = bind_names(self, env, &rec_names);
        // どの本体から参照しても、引数の個数と注釈の型が見えるようにする。
        let mut envs = Vec::with_capacity(bs.len());
        for ((b, rigids), sig) in bs.iter().zip(&tps).zip(&sigs) {
            let mut scope = env_rec.with_types(rigids);
            if let (Some(params), Some(fun)) = (&b.params, sig) {
                let mut seen = Vec::new();
                for (p, &t) in params.iter().zip(&fun.args) {
                    scope = self.elab_pat(&scope, lvl, &mut seen, t, p)?;
                }
            }
            envs.push(scope);
        }
        // 仮引数と返り値から分かるカインドの矛盾は、本体で使う前にその宣言で報告する。
        for (b, rigids) in bs.iter().zip(&tps) {
            let r = self.check_tparam_kinds(rigids);
            at(b.meta.span, r)?;
        }
        self.group_stack.push(GroupRec {
            g_pres: names
                .iter()
                .zip(bs.iter())
                .map(|((_, pre), b)| (*pre, b.meta.id, !b.is_pub && !outer_eff_written(b)))
                .collect(),
            g_cur: None,
            g_refs: Vec::new(),
        });
        let gidx = self.group_stack.len() - 1;
        let mut member_marks: Vec<(NodeId, i64)> = Vec::new();
        let loop_result = (|| -> R<()> {
            for (i, b) in bs.iter().enumerate() {
                let pre = names[i].1;
                let scope = &envs[i];
                let amark = self.deferred_mark();
                let previous = self.shared.enter_binding(b);
                self.group_stack[gidx].g_cur = Some(b.meta.id);
                member_marks.push((b.meta.id, self.hole_mark()));
                self.last_rigid_clash = None;
                let r = (|| -> R<()> {
                    if let Some(fun) = &sigs[i] {
                        let body = self.elab_exp(scope, lvl, fun.eff, &b.body)?;
                        let sub = self.subsume_closed(lvl, body, fun.ret)?;
                        self.unify(fun.ret, sub)?;
                    } else {
                        let body = self.elab_exp(scope, lvl, eff, &b.body)?;
                        let sub = self.subsume_closed(lvl, body, pre)?;
                        if b.is_pub && !outer_eff_written(b) {
                            self.unify_pub_value_annot(pre, sub, &Fail::Type)?;
                        } else {
                            self.unify(pre, sub)?;
                        }
                    }
                    self.set_ty(b.meta.id, pre);
                    Ok(())
                })();
                self.shared.leave_binding(previous);
                match self.at_from(amark, b.meta.span, r) {
                    Err(Fail::TypeAt(loc, msg)) => {
                        let msg = self.rec_error(msg, b.meta.id, bs, &names, &tps, gidx);
                        return Err(Fail::TypeAt(loc, msg));
                    }
                    r => r?,
                }
            }
            Ok(())
        })();
        let g = self.group_stack.remove(gidx);
        loop_result?;
        // 宣言した型パラメータも、最後の本体の検査を終えるまでは具体化しない。
        for rigids in &tps {
            self.release_rigids(rigids)?;
        }
        for (b, rigids) in bs.iter().zip(&tps) {
            let r = self.check_tparam_kinds(rigids);
            at(b.meta.span, r)?;
        }
        for (b, sig) in bs.iter().zip(&sigs) {
            if let (Some(params), Some(fun)) = (&b.params, sig) {
                self.queue_params(params, &fun.args);
            }
        }
        let tys: Vec<Ty> = names.iter().map(|(_, t)| *t).collect();
        let ws = self.ex_drain(level, &tys, true)?;
        for w in ws {
            self.warn(w);
        }
        // 保留した制約も、再帰群の全体について一度に調べる。
        let keep = self.outside(level, &tys)?;
        self.settle_deferred(keep, dmark)?;
        self.check_ambiguity(false, level, &tys)?;
        for t in &tys {
            self.generalize(level, *t)?;
        }
        // シグネチャの辞書パラメータの並びが、本体から決まった並びと一致することを確かめる。
        // トップレベルの群、ブロックの群、インスタンスのメソッドの群のどれも、ここで検査する。
        for ((b, (_, t)), sig) in bs.iter().zip(&names).zip(signatures) {
            if let Some(sg) = sig {
                self.check_signature_dicts(b.meta.span, *t, sg)?;
            }
        }
        self.finish_group_dicts(bs, &names, &tps, &g, &member_marks)?;
        if self.type_details {
            let mut seen = HashSet::default();
            let name = |id| {
                super::display(&names[bs.iter().position(|b| b.meta.id == id).expect("群の束縛")].0)
            };
            for (_, span, caller, target) in &g.g_refs {
                if let Some(from) = caller
                    && from != target
                    && seen.insert((*from, *target))
                {
                    self.later.notes.push(format!(
                        "  {} で {} から {} を参照します。{}",
                        self.shared.files.show(span.start),
                        name(*from),
                        name(*target),
                        rec_advice(name(*target))
                    ));
                }
            }
        }
        let mut result = bind_names(self, env, &names);
        for b in bs {
            result = self.watch_binding(result, b);
        }
        Ok(result)
    }

    /// 衝突した型パラメータを持つ関数を単相で参照していた場合に、シグネチャの補い方を示す。
    fn rec_error(
        &mut self,
        msg: String,
        cur: NodeId,
        bs: &[LetBinding],
        names: &[(String, Ty)],
        tps: &[Rigids],
        gidx: usize,
    ) -> String {
        if !msg.contains("スコープ付きの型が一致しません")
            || msg.contains("は再帰群の中では単相です")
        {
            return msg;
        }
        let Some((x, y)) = self.last_rigid_clash else {
            return msg;
        };
        let clashed = [x, y].map(|t| {
            let t = self.repr(t);
            self.var_cell(t)
        });
        for (_, _, from, target) in self.group_stack[gidx].g_refs.iter().rev() {
            if *from == Some(cur) && *target != cur {
                let index = bs
                    .iter()
                    .position(|b| b.meta.id == *target)
                    .expect("群の束縛");
                if tps[index]
                    .iter()
                    .any(|(_, _, c)| clashed.contains(&Some(*c)))
                {
                    return format!("{msg}({}LangSpec §6.3)", rec_advice(&names[index].0));
                }
            }
        }
        msg
    }

    fn finish_group_dicts(
        &mut self,
        bs: &[LetBinding],
        names: &[(String, Ty)],
        tps: &[Rigids],
        g: &GroupRec,
        member_marks: &[(NodeId, i64)],
    ) -> R<()> {
        let mut dps_of: Vec<(NodeId, Vec<(Oid, Oid)>)> = Vec::new();
        for (b, (_, t)) in bs.iter().zip(names.iter()) {
            dps_of.push((b.meta.id, self.dkeys_of(*t)?));
        }
        for ((id, dps), rigids) in dps_of.iter().zip(tps.iter()) {
            if !dps.is_empty() {
                self.set_dict(*id, DictInfo::Abs(dps.clone()));
            }
            self.check_tparam_constraints(rigids, dps)?;
        }
        let dps_for = |id: NodeId| -> Vec<(Oid, Oid)> {
            dps_of
                .iter()
                .find(|(n, _)| *n == id)
                .map(|(_, d)| d.clone())
                .unwrap_or_default()
        };
        let mut ends: Vec<i64> = member_marks.iter().skip(1).map(|(_, m)| *m).collect();
        ends.push(self.hole_mark());
        for ((bn, lo), hi) in member_marks.iter().zip(ends) {
            let dps = dps_for(*bn);
            match self.solve_holes_range(*lo, hi, &dps) {
                Err(Fail::Unsolved(h)) => {
                    let hd = self.hole(h).clone();
                    return Err(Fail::TypeAt(
                        hd.h_loc.unwrap_or_default(),
                        format!(
                            "曖昧な制約: {} の辞書を、この式を含む再帰群の束縛の型から決められません(再帰群のほかの束縛の型にだけ現れる型変数に制約が付いています。注釈で型を決めてください)",
                            self.display_of(hd.h_cls)
                        ),
                    ));
                }
                r => r?,
            }
        }
        for (node, span, from, tgt) in g.g_refs.iter().rev() {
            let need = dps_for(*tgt);
            if need.is_empty() {
                continue;
            }
            let have = match from {
                Some(f) => dps_for(*f),
                None => Vec::new(),
            };
            let mut hs = Vec::new();
            for k in &need {
                if !have.contains(k) {
                    return Err(Fail::TypeAt(
                        *span,
                        "曖昧な制約: 再帰群の中のこの参照が必要とする辞書を、呼び出し元の束縛の型から決められません(注釈で型を決めてください)".into(),
                    ));
                }
                let h_id = self.new_oid();
                let u = self.t_unit;
                hs.push(self.add_hole(Hole {
                    h_id,
                    h_cls: k.1,
                    h_ty: u,
                    h_loc: Some(*span),
                    h_sol: Some(Evidence::Param(*k)),
                }));
            }
            self.set_dict(*node, DictInfo::Use(hs));
        }
        Ok(())
    }

    /// トップレベルで起こせるエフェクトの行を返す(Diktor の `toplevel_eff` に対応する)。
    /// `names` のうち、組み込みかプレリュードが登録したエフェクトだけを入れる。
    pub(crate) fn toplevel_eff(&mut self, names: &[&str]) -> Ty {
        let mut acc = self.row_empty;
        for n in names.iter().rev() {
            let o = self.intern(n);
            if self.prelude_owned("effect", o) {
                let u = self.t_unit;
                acc = self.extend(o, u, acc);
            }
        }
        acc
    }

    /// 組み込みの値だけを持つ、最初の環境を返す(Diktor の `initial_env` に対応する)。
    pub(crate) fn initial_env(&self) -> Env {
        let refs = self.builtin_value_refs();
        let mut values = super::pmap::PMap::new();
        let mut tops = super::pmap::PMap::new();
        for (n, t, g) in refs {
            values = values.add(Rc::from(n.as_str()), t);
            tops = tops.add(Rc::from(n.as_str()), g);
        }
        Env {
            values,
            shared: super::pmap::PMap::new(),
            types: super::pmap::PMap::new(),
            kind_fixed: Rc::from(Vec::new()),
            param_kinds: super::pmap::PMap::new(),
            resume_ty: None,
            no_resume: None,
            local_sites: super::pmap::PMap::new(),
            nonrec_name: None,
            ambiguous_methods: super::pmap::PMap::new(),
            tops,
        }
    }
}
