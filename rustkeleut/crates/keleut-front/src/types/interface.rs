//! `check --interface` が表示する公開宣言を集める。
//!
//! import が参照する公開表を起点にも作る。型は検査後の宣言表から引く。
//! 初期化を実行せずに、初期化の検査に必要な行を単位ごとに調べる。

use super::check::{CheckOptions, CheckOutput, Checked, Stop, check_program_inner, fail_to_error};
use super::decls::{ROOT_UNIT, STD_UNIT};
use super::elab::pat_bindings;
use super::elab_bind::TOP_EFFECTS;
use super::fx::{HashMap, HashSet};
use super::load::SourceFs;
use super::units::{Bind, PubEntry, UnitTable};
use super::{Emit, Env, Fail, GRef, Oid, R, TVar, Tc, Ty, TyNode, UnitId, VarInfo};
use crate::ast::{Decl, DeclKind, ImportBindings, ImportDecl, NodeId};
use crate::pos::{Files, Span};

/// 一般化した変数。カインドと制約を別々に保持する。
#[derive(Debug)]
pub struct Parameter {
    pub name: String,
    pub kind: String,
    pub constraints: Vec<String>,
}

impl Parameter {
    /// 型パラメータのリストに書ける形で返す。
    pub fn binder(&self) -> String {
        let mut s = self.name.clone();
        if let Some(holes) = self.kind.strip_suffix(" Type") {
            s.push_str(holes);
        } else if self.kind != "Type" {
            s.push_str(": ");
            s.push_str(&self.kind);
        }
        if !self.constraints.is_empty() {
            s.push_str(": ");
            s.push_str(&self.constraints.join(" + "));
        }
        s
    }
}

/// 1 つの宣言を構成する型を、共通の変数名で表示したもの。
pub(super) struct Signature {
    pub types: Vec<String>,
    pub params: Vec<Parameter>,
    pub note: Option<&'static str>,
}

/// 公開される名前。宣言の種類ごとに型、定義またはコンストラクタのフィールドを添える。
#[derive(Debug)]
pub struct Export {
    pub kind: &'static str,
    pub name: String,
    pub location: String,
    pub parameters: Vec<Parameter>,
    pub signature: Option<String>,
    pub note: Option<&'static str>,
}

/// ファイルの初期化の検査に必要なエフェクト。関数やメソッドの本体だけが使う行を含めない。
#[derive(Debug)]
pub struct Initialization {
    pub file: String,
    pub relation: &'static str,
    pub has_initializer: bool,
    pub effects: Vec<&'static str>,
}

/// 起点の各 import とその解決先。依存ファイルが import した名前は再公開されない。
#[derive(Debug)]
pub struct Import {
    pub source: String,
    pub names: Vec<String>,
    pub alias: Option<String>,
    pub file: String,
    pub location: String,
}

/// 起点から到達するファイルが定義したインスタンス。
#[derive(Debug)]
pub struct Instance {
    pub location: String,
    pub class: String,
    pub target: String,
    pub parameters: Vec<Parameter>,
    pub relation: &'static str,
}

/// 公開宣言とその依存関係。各配列はソースの順か、初期化の順である。
#[derive(Debug, Default)]
pub struct Interface {
    pub imports: Vec<Import>,
    pub exports: Vec<Export>,
    pub initialization: Vec<Initialization>,
    pub instances: Vec<Instance>,
}

#[derive(Default)]
pub(super) struct Capture {
    pub tables: HashMap<UnitId, UnitTable>,
    pub binds: Vec<Bind>,
    modules: HashMap<String, Span>,
    direct: HashSet<UnitId>,
    initializers: Vec<(UnitId, bool, Vec<&'static str>)>,
}

impl Capture {
    pub fn root(&mut self, decls: &[Decl], imports: &[(usize, UnitId, usize)]) {
        for node in decls {
            if let DeclKind::Module(true, name, _) = &node.kind {
                self.modules.entry(name.clone()).or_insert(node.meta.span);
            }
        }
        self.direct.extend(imports.iter().map(|&(_, id, _)| id));
    }

    fn relation(&self, unit: UnitId) -> &'static str {
        if unit == ROOT_UNIT {
            "root"
        } else if self.direct.contains(&unit) {
            "direct"
        } else {
            "indirect"
        }
    }

    /// 行の単一化では、呼び出しに余分なラベルを許す。そのため、検査後の行を読むと
    /// 使わなかったラベルも含む。空の行と各単独のラベルで検査し、毎回元の状態に戻す。
    /// 実際に受理するかどうかと診断は、その後の通常の検査だけで決める。
    pub fn initializer(&mut self, tc: &mut Tc, unit: UnitId, env: &Env, decls: &[Decl]) {
        let has = decls.iter().any(|d| match &d.kind {
            DeclKind::Exp(_) => true,
            DeclKind::Let(b) => b.params.is_none(),
            _ => false,
        });
        let mut effects = Vec::new();
        if has {
            let mut accepts = |labels: &[&str]| {
                let mark = tc.snapshot();
                tc.d.current_unit = unit;
                let r = tc.process_decls(labels, env, decls, Emit::None);
                tc.rollback(mark);
                r.is_ok()
            };
            if !accepts(&[]) {
                for &label in TOP_EFFECTS {
                    if accepts(&[label]) {
                        effects.push(label);
                        break;
                    }
                }
                if effects.is_empty() {
                    effects.extend_from_slice(TOP_EFFECTS);
                }
            }
        }
        self.initializers.push((unit, has, effects));
    }
}

/// 同じ内部名を持つ型と型クラスを区別する。標準環境以外では、公開表か
/// 起点の import に実際にある綴りだけを使う。
#[derive(Default)]
pub(super) struct Names {
    names: HashMap<(Oid, bool), String>,
}

impl Names {
    pub fn get(&self, tc: &Tc, o: Oid, class: bool) -> Option<String> {
        self.names
            .get(&(o, class))
            .cloned()
            .or_else(|| (tc.entity_unit(o) == STD_UNIT).then(|| tc.display_of(o)))
    }

    fn add(&mut self, name: &str, e: &PubEntry) {
        match e {
            PubEntry::Type(o, _) | PubEntry::Effect(o) => {
                self.names
                    .entry((*o, false))
                    .or_insert_with(|| name.to_string());
            }
            PubEntry::Class(o, _) => {
                self.names
                    .entry((*o, true))
                    .or_insert_with(|| name.to_string());
            }
            PubEntry::File(_, members) | PubEntry::Module(_, members, _) => {
                for (y, m) in members {
                    let q = if matches!(e, PubEntry::Module(..))
                        && name.rsplit('.').next() == Some(y)
                    {
                        name.to_string()
                    } else {
                        format!("{name}.{y}")
                    };
                    self.add(&q, m);
                }
            }
            PubEntry::Value(..) => {}
        }
    }
}

/// 同じ名前のモジュールの公開ブロックを一つにまとめる。
/// 値を隠すのは後の公開値だけで、非公開の宣言は公開表には載らない。
fn flatten(table: &UnitTable) -> Vec<(String, &PubEntry)> {
    let mut entries = Vec::new();
    let mut modules = HashSet::default();
    for (x, e) in &table.pubs {
        if let PubEntry::Module(_, members, _) = e {
            if modules.insert(x) {
                entries.push((x.clone(), e));
            }
            for (y, member) in members {
                entries.push((format!("{x}.{y}"), member));
            }
        } else {
            entries.push((x.clone(), e));
        }
    }
    let mut seen = HashSet::default();
    entries.reverse();
    entries.retain(|(x, e)| !matches!(e, PubEntry::Value(..)) || seen.insert(x.clone()));
    entries.reverse();
    entries
}

/// 型の定義を、パラメータも含めて宣言元のスコープで読む。
struct Alias {
    params: Vec<Ty>,
    body: Ty,
    nominal: Option<Oid>,
}

impl Tc {
    fn interface_alias(&mut self, oid: Oid, node: NodeId) -> R<Alias> {
        self.with_decl_scope(node, |tc| {
            let info = tc.d.aliases[&oid].clone();
            let vars = tc.make_rigids(Some(&info.al_kinds), 1, &info.al_params)?;
            let env = tc.initial_env().with_types(&vars);
            let body = if info.al_kind.as_deref() == Some("EffectRow") {
                tc.elab_eff(&env, 1, &info.al_body)?
            } else {
                tc.elab_type(&env, 1, &info.al_body)?
            };
            tc.release_rigids(&vars)?;
            let params: Vec<_> = vars.iter().map(|(_, t, _)| tc.repr(*t)).collect();
            let body = tc.repr(body);
            let nominal = match tc.node(body) {
                TyNode::Con(o, args) if args.as_ref() == params => Some(o),
                _ => None,
            };
            Ok(Alias {
                params,
                body,
                nominal,
            })
        })
    }

    fn interface_vars(&mut self, params: &[VarInfo]) -> Vec<Ty> {
        params
            .iter()
            .map(|v| {
                let c = self.new_cell(TVar::Generic(v.clone()));
                self.tvar(c)
            })
            .collect()
    }
}

impl Export {
    fn new(kind: &'static str, name: String, location: String) -> Self {
        Self {
            kind,
            name,
            location,
            parameters: Vec::new(),
            signature: None,
            note: None,
        }
    }

    fn with_signature(mut self, mut sig: Signature) -> Self {
        if sig.note.is_none() {
            self.signature = sig.types.pop();
        }
        self.parameters = sig.params;
        self.note = sig.note;
        self
    }
}

/// 宣言の位置は修飾名でなく宣言の番号で引く。同じ名前を再宣言できるからである。
#[derive(Default)]
struct Sites {
    values: HashMap<(NodeId, String), Span>,
    decls: HashMap<(Oid, bool), (NodeId, Span)>,
    members: HashMap<(Oid, String, bool), Span>,
    externs: HashSet<NodeId>,
}

impl Sites {
    fn collect(tc: &mut Tc, units: &[Vec<Decl>]) -> Self {
        let mut sites = Self::default();
        for node in units.iter().flatten() {
            let mut binding = |b: &crate::ast::LetBinding| {
                for (x, loc) in pat_bindings(&b.name) {
                    sites.values.insert((b.meta.id, x.to_string()), loc);
                }
            };
            let mut decl = |x: &str, class| {
                let o = tc.intern(x);
                sites
                    .decls
                    .insert((o, class), (node.meta.id, node.meta.span));
                o
            };
            match &node.kind {
                DeclKind::Let(b) => binding(b),
                DeclKind::LetRec(bs) => bs.iter().for_each(binding),
                DeclKind::Extern(ex) => {
                    sites
                        .values
                        .insert((node.meta.id, ex.name.clone()), node.meta.span);
                    sites.externs.insert(node.meta.id);
                }
                DeclKind::Type(d) => {
                    decl(&d.name, false);
                }
                DeclKind::Newtype(d) => {
                    decl(&d.name, false);
                }
                DeclKind::Effect(d) => {
                    let o = decl(&d.name, false);
                    for (n, t) in &d.ops {
                        sites.members.insert((o, n.clone(), false), t.meta.span);
                    }
                }
                DeclKind::Class(d) => {
                    let o = decl(&d.name, true);
                    for v in &d.vals {
                        sites
                            .members
                            .insert((o, v.name.clone(), true), v.ty.meta.span);
                    }
                }
                _ => {}
            }
        }
        sites
    }
}

fn import(im: &ImportDecl, file: String, files: &Files) -> Import {
    Import {
        source: im.source.clone(),
        names: match &im.bindings {
            ImportBindings::Names(ns) => ns.iter().map(|n| n.path.join(".")).collect(),
            ImportBindings::FileAlias(..) => Vec::new(),
        },
        alias: match &im.bindings {
            ImportBindings::FileAlias(x, _) => Some(x.clone()),
            ImportBindings::Names(_) => None,
        },
        file,
        location: files.show(im.span.start),
    }
}

impl Capture {
    fn finish(&self, checked: &mut Checked) -> R<Interface> {
        let Checked {
            tc,
            units,
            files,
            loaded,
            ..
        } = checked;
        let mut api = Interface::default();
        let paths: HashMap<_, _> = loaded.deps.iter().map(|u| (&u.id, &u.display)).collect();
        for u in &loaded.roots {
            for (i, target) in &u.targets {
                api.imports
                    .push(import(&u.imports[*i], paths[target].clone(), files));
            }
        }
        for (unit, has_initializer, effects) in &self.initializers {
            api.initialization.push(Initialization {
                file: tc.unit_path(*unit),
                relation: self.relation(*unit),
                has_initializer: *has_initializer,
                effects: effects.clone(),
            });
        }
        let sites = Sites::collect(tc, units);
        let mut names = Names::default();
        let table = &self.tables[&ROOT_UNIT];
        for (x, e) in &table.pubs {
            names.add(x, e);
        }
        for (x, e, _, _) in &self.binds {
            names.add(x, e);
        }

        // 非公開の名目的な型を、パラメータが同じ順に対応する公開名で表す。
        // 型引数を固定した別名を、すべての具体化に使ってはいけない。
        let mut aliases = HashMap::default();
        let mut abstracts = HashSet::default();
        for (unit, _, _) in &self.initializers {
            for (_, entry) in flatten(&self.tables[unit]) {
                if let PubEntry::Type(o, _) = entry
                    && tc.d.aliases.contains_key(o)
                {
                    let alias = tc.interface_alias(*o, sites.decls[&(*o, false)].0)?;
                    if let Some(con) = alias.nominal
                        && let Some(name) = names.get(tc, *o, false)
                        && names.get(tc, con, false).is_none()
                    {
                        names.names.insert((con, false), name);
                        abstracts.insert(*o);
                    }
                    aliases.insert(*o, alias);
                }
            }
        }

        for (x, e) in flatten(table) {
            match e {
                PubEntry::File(..) => unreachable!("ファイル別名は公開表に入らない"),
                PubEntry::Value(t, GRef::Decl(id, internal)) => {
                    let loc = files.show(sites.values[&(*id, internal.clone())].start);
                    let kind = if sites.externs.contains(id) {
                        "extern"
                    } else {
                        "let"
                    };
                    api.exports.push(
                        Export::new(kind, x, loc)
                            .with_signature(tc.public_signature(&names, &[*t])?),
                    );
                }
                PubEntry::Value(..) => {
                    return Err(Fail::Bug("公開した値に宣言がありません".into()));
                }
                PubEntry::Module(..) => {
                    let loc = files.show(self.modules[&x].start);
                    api.exports.push(Export::new("module", x, loc));
                }
                PubEntry::Type(o, _) => {
                    let loc = files.show(sites.decls[&(*o, false)].1.start);
                    if let Some(alias) = aliases.get(o) {
                        let mut ts = alias.params.clone();
                        let abstract_ = abstracts.contains(o);
                        if !abstract_ {
                            ts.push(alias.body);
                        }
                        let mut sig = tc.public_signature(&names, &ts)?;
                        if abstract_ {
                            sig.types.clear();
                        }
                        let mut item = Export::new("type", x, loc).with_signature(sig);
                        if tc.d.aliases[o].al_kind.as_deref() == Some("EffectRow") {
                            item.kind = "type EffectRow";
                        }
                        api.exports.push(item);
                    } else {
                        let data = tc.d.datas[o].clone();
                        let params = tc.interface_vars(&data.dd_params);
                        let mut decl = Export::new("newtype", x.clone(), loc.clone());
                        decl.parameters = tc.public_signature(&names, &params)?.params;
                        api.exports.push(decl);
                        for c in &data.dd_ctors {
                            let mut ts = params.clone();
                            ts.extend(c.ct_fields.iter().map(|f| f.fi_ty));
                            let mut sig = tc.public_signature(&names, &ts)?;
                            let fields: Vec<_> = c
                                .ct_fields
                                .iter()
                                .zip(&sig.types[params.len()..])
                                .map(|(f, t)| match f.fi_label {
                                    Some(l) => format!("{}: {t}", tc.display_of(l)),
                                    None => t.clone(),
                                })
                                .collect();
                            let constructor = tc.display_of(c.ct_name);
                            let name = x.rsplit_once('.').map_or_else(
                                || constructor.clone(),
                                |(m, _)| format!("{m}.{constructor}"),
                            );
                            let result = names.get(tc, *o, false).unwrap_or_else(|| x.clone());
                            let args = if params.is_empty() {
                                String::new()
                            } else {
                                format!("[{}]", sig.types[..params.len()].join(", "))
                            };
                            sig.types = vec![format!("({}) => {result}{args}", fields.join(", "))];
                            api.exports.push(
                                Export::new("constructor", name, loc.clone()).with_signature(sig),
                            );
                        }
                    }
                }
                PubEntry::Effect(o) => {
                    let loc = files.show(sites.decls[&(*o, false)].1.start);
                    api.exports.push(Export::new("effect", x.clone(), loc));
                    let info = tc.d.effects[o].clone();
                    for (op, ty) in &info.ef_ops {
                        let op = tc.display_of(*op);
                        let loc = files.show(sites.members[&(*o, op.clone(), false)].start);
                        let mut sig = tc.public_signature(&names, &[*ty])?;
                        // 操作の外側は要求と応答の組で、@ は書けない。
                        if let Some(s) = sig.types.last_mut()
                            && let Some(t) = s.strip_suffix(" @ {}")
                        {
                            *s = t.to_string();
                        }
                        api.exports.push(
                            Export::new("operation", format!("{x}.{op}"), loc).with_signature(sig),
                        );
                    }
                }
                PubEntry::Class(o, methods) => {
                    let loc = files.show(sites.decls[&(*o, true)].1.start);
                    let mut decl = Export::new("class", x.clone(), loc);
                    let mut p = tc.d.classes[o].ci_param.clone();
                    p.vcls.clear();
                    let params = tc.interface_vars(&[p]);
                    decl.parameters = tc.public_signature(&names, &params)?.params;
                    api.exports.push(decl);
                    for (m, ty) in methods {
                        let loc = files.show(sites.members[&(*o, m.clone(), true)].start);
                        let sig = tc.public_signature(&names, &[*ty])?;
                        api.exports.push(
                            Export::new("method", format!("{x}.{m}"), loc).with_signature(sig),
                        );
                    }
                }
            }
        }

        // 間接依存のインスタンスも見える。起点から直接参照できない対象は、
        // 元の公開名を使い、それもなければ非公開である旨だけを示す。
        for (unit, _, _) in &self.initializers {
            for (x, e) in &self.tables[unit].pubs {
                names.add(x, e);
            }
        }
        for node in units.iter().flatten() {
            if let DeclKind::Instance(i) = &node.kind {
                tc.with_decl_scope(node.meta.id, |tc| {
                    let (cls, con, holes) = tc.instance_head(i)?;
                    let kind = tc.con_kind(con, holes);
                    let mut parameters = Vec::new();
                    for (p, k) in i.tparams.iter().zip(tc.kind_args(kind)?) {
                        let constraints = tc
                            .class_names_of(p)?
                            .into_iter()
                            .map(|c| names.get(tc, c, true).unwrap_or_else(|| "<非公開>".into()))
                            .collect();
                        parameters.push(Parameter {
                            name: p.name.clone(),
                            kind: tc.show_kind(k)?,
                            constraints,
                        });
                    }
                    let target = names
                        .get(tc, con, false)
                        .unwrap_or_else(|| "<非公開>".into());
                    let target = if holes > 0 {
                        format!("{target}[{}]", vec!["_"; holes].join(", "))
                    } else {
                        target
                    };
                    api.instances.push(Instance {
                        location: files.show(node.meta.span.start),
                        class: names
                            .get(tc, cls, true)
                            .unwrap_or_else(|| "<非公開>".into()),
                        target,
                        parameters,
                        relation: self.relation(tc.d.current_unit),
                    });
                    Ok(())
                })?;
            }
        }
        Ok(api)
    }
}

/// 通常の型検査と同じ条件で検査し、成功時に起点の公開宣言と初期化順を返す。
/// [`super::check::on_check_stack`] のスレッドで呼び出す。
pub fn check_interface(
    opts: &CheckOptions,
    fs: &mut dyn SourceFs,
) -> Result<(CheckOutput, Option<Interface>), Stop> {
    let mut capture = Capture::default();
    let mut checked = check_program_inner(opts, fs, false, Some(&mut capture))?;
    let mut interface = None;
    if checked.output.error.is_none() && checked.output.panic.is_none() {
        match capture.finish(&mut checked) {
            Ok(result) => interface = Some(result),
            Err(e) => match fail_to_error(&checked.files, e) {
                Ok(err) => checked.output.error = Some(err),
                Err(msg) => checked.output.panic = Some(msg),
            },
        }
    }
    Ok((checked.output, interface))
}
