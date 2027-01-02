//! ファイルごとの名前空間を扱う(Diktor の elab.ml の §11.45)。
//!
//! import のあるプログラムは、単位(ソースファイル 1 つ)の並びとして型検査する。
//! 単位は依存される側が先になる順に並び、最後が起点(コマンド行で渡したファイル)である([`super::load`])。
//! 各単位は次の順に処理する([`super::check`] の `check_units`)。
//!
//! 1. import する名前を import 先の単位の公開表から探し([`Tc::resolve_import_names`])、import どうしの衝突を検査する([`import_claims`])。
//! 2. 単位の宣言を平坦化する。
//! 3. import した名前と、ファイルのトップレベルの宣言との衝突を検査する([`Tc::check_own_clashes`])。
//! 4. 標準環境だけを処理した環境に import した名前を追加して、単位のスコープを作る([`Tc::apply_imports`])。
//! 5. 宣言を型検査する。
//! 6. 起点でない単位なら、公開表を作る([`Tc::public_table`])。
//!
//! 公開表の作成と衝突の検査には平坦化の前の宣言が必要だが、平坦化は宣言の所有権を受け取って消費する。
//! そこで、平坦化の前に、宣言の位置、ノードの番号、`pub` の有無、宣言した名前(コンストラクタとメソッドの名前を含む)だけをコピーした骨組み([`Skel`])を作っておく。

use super::decls::{SpellingKind, mark_spelling};
use super::elab::pat_var_names;
use super::flatten::qualified_clash;
use super::fx::{HashMap, HashSet};
use super::{Env, Fail, GRef, Oid, R, Tc, Ty, UnitId, at, terr};
use crate::ast::{Decl, DeclKind, ImportBindings, ImportDecl, NodeId};
use crate::pos::Span;

/// `let` の束縛 1 つの骨組みである。
/// ノードの番号、`pub` の有無、パターンが束縛する名前を持つ。
#[derive(Clone, Debug)]
pub(crate) struct SkelBind {
    id: NodeId,
    is_pub: bool,
    names: Vec<String>,
}

/// 平坦化の前の宣言 1 つの骨組みである。
/// 公開表の作成と衝突の検査に使う情報だけを持つ。
#[derive(Clone, Debug)]
pub(crate) struct Skel {
    span: Span,
    id: NodeId,
    kind: SkelKind,
}

#[derive(Clone, Debug)]
enum SkelKind {
    Let(Vec<SkelBind>),
    Extern(bool, String),
    Newtype(bool, String, Vec<String>),
    Type(bool, String),
    Effect(bool, String),
    Class(bool, String, Vec<String>),
    Module(bool, String, Vec<Skel>),
    Other,
}

/// 宣言の並びから骨組みを作る。
pub(crate) fn skeleton(decls: &[Decl]) -> Vec<Skel> {
    decls
        .iter()
        .map(|d| {
            let bind = |b: &crate::ast::LetBinding| SkelBind {
                id: b.meta.id,
                is_pub: b.is_pub,
                names: pat_var_names(&b.name),
            };
            let kind = match &d.kind {
                DeclKind::Let(b) => SkelKind::Let(vec![bind(b)]),
                DeclKind::LetRec(bs) => SkelKind::Let(bs.iter().map(bind).collect()),
                DeclKind::Extern(ex) => SkelKind::Extern(ex.is_pub, ex.name.clone()),
                DeclKind::Newtype(n) => SkelKind::Newtype(
                    n.is_pub,
                    n.name.clone(),
                    n.ctors.iter().map(|c| c.name.clone()).collect(),
                ),
                DeclKind::Type(t) => SkelKind::Type(t.is_pub, t.name.clone()),
                DeclKind::Effect(e) => SkelKind::Effect(e.is_pub, e.name.clone()),
                DeclKind::Class(c) => SkelKind::Class(
                    c.is_pub,
                    c.name.clone(),
                    c.vals.iter().map(|v| v.name.clone()).collect(),
                ),
                DeclKind::Module(p, m, body) => SkelKind::Module(*p, m.clone(), skeleton(body)),
                DeclKind::Instance(_) | DeclKind::Exp(_) => SkelKind::Other,
            };
            Skel {
                span: d.meta.span,
                id: d.meta.id,
                kind,
            }
        })
        .collect()
}

/// 公開表の項目(Diktor の `pub_entry`)である。
#[derive(Clone, Debug)]
pub(crate) enum PubEntry {
    /// ファイル別名として束縛する名前。公開表には含めない。
    File(UnitId, Vec<(String, PubEntry)>),
    /// 値の型と、参照先の宣言。
    Value(Ty, GRef),
    /// 型の内部名と、コンストラクタごとの(名前, 内部名)の並び。
    Type(Oid, Vec<(String, Oid)>),
    /// エフェクトの内部名。
    Effect(Oid),
    /// クラスの内部名と、メソッドごとの(名前, 型)の並び。
    Class(Oid, Vec<(String, Ty)>),
    /// module の内部名、公開のメンバーの項目、公開でないものも含めた全メンバーの名前。
    Module(String, Vec<(String, PubEntry)>, Vec<String>),
}

/// 単位の公開表(Diktor の `unit_table`)である。
/// `pubs` は公開の宣言の(名前, 項目)の並びで、`all` は公開でないものも含めた、トップレベルで宣言した名前の並びである。
/// `all` は、import できない理由が「公開されていない」か「宣言がない」かを診断で区別するために使う。
/// `modules` は `pub` の有無によらない module の名前の並びで、`M.x` の `M` が module でないことを診断するために使う。
#[derive(Clone, Debug, Default)]
pub(crate) struct UnitTable {
    pub(super) pubs: Vec<(String, PubEntry)>,
    all: Vec<String>,
    modules: Vec<String>,
}

/// import で束縛する名前 1 つである。
/// (名前, 公開表の項目, import 文の中でのその名前の位置, import 文に書いた import 元のパス)の組で表す。
pub(crate) type Bind = (String, PubEntry, Span, String);

/// import した名前の種類である。
/// 衝突はこの種類ごとに検査する。
/// エフェクトの名前は `Type` に含める。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ImportKind {
    Value,
    Type,
    Ctor,
    Class,
    Module,
    /// 値の修飾名 `M.x`。module の公開の値と、型クラスのメソッドを数える。
    Qual,
}

/// import した名前の表である。
/// キーは(種類, 名前)で、値は(参照先の宣言を識別する文字列, import 元のパス, 持ち主)である。
/// 持ち主は、コンストラクタなら型の名前、修飾名なら `"class"` か `"module"`、ファイル別名なら `"file"`、それ以外は空文字列である。
pub(crate) type Claims = HashMap<(ImportKind, String), (String, String, String)>;

/// 同じ名前の `pub` の値が 2 回以上宣言されていれば、最後の宣言だけを残す(Diktor の `last_values`)。
/// 値でない項目は残す。
fn last_values(entries: Vec<(String, PubEntry)>) -> Vec<(String, PubEntry)> {
    let mut seen: HashSet<String> = HashSet::default();
    let mut out: Vec<(String, PubEntry)> = entries
        .into_iter()
        .rev()
        .filter(|(x, e)| !matches!(e, PubEntry::Value(..)) || seen.insert(x.clone()))
        .collect();
    out.reverse();
    out
}

fn gref_key(g: &GRef) -> String {
    match g {
        GRef::Builtin(s) => format!("b:{s}"),
        GRef::Method(q) => format!("m:{q}"),
        GRef::Decl(o, x) => format!("d:{o}:{x}"),
    }
}

/// import する名前 1 つを [`Claims`] に登録する間の状態である。
/// 登録先の表、診断に付ける位置、import 元のパスを持つ。
struct Claimer<'a> {
    seen: Claims,
    loc: Span,
    src: &'a str,
}

impl Claimer<'_> {
    /// 型の名前 `name` を登録する。
    ///
    /// 標準環境の型、型エイリアス、エフェクトと同じ名前の型は、import を拒否する(LangSpec §15.4)。
    /// モジュールの中ではその名前を宣言できるので、ここで調べないと、
    /// import したファイルの中で `Int32` や `Console` が標準環境と違うものを指す。
    fn claim_type(&mut self, tc: &Tc, name: &str, o: Oid) -> R<()> {
        if tc.std_type_name(name) {
            return Err(Fail::Import(
                self.loc,
                format!(
                    "標準環境の型 {name} と同じ名前の型は import できません(module を import し、修飾名で書いてください)"
                ),
            ));
        }
        self.claim(ImportKind::Type, name, tc.name_of(o).to_string(), "")
    }

    fn claim(&mut self, kind: ImportKind, name: &str, key: String, owner: &str) -> R<()> {
        match self.seen.get(&(kind, name.to_string())) {
            Some((k, _, _)) if *k == key || kind == ImportKind::Ctor => Ok(()),
            Some((_, src0, _)) => Err(Fail::Import(
                self.loc,
                format!("{name} は {src0} からも import しています(別の宣言です)"),
            )),
            None => {
                self.seen.insert(
                    (kind, name.to_string()),
                    (key, self.src.to_string(), owner.to_string()),
                );
                Ok(())
            }
        }
    }

    fn ctors(&mut self, tc: &Tc, cs: &[(String, Oid)], owner: &str) -> R<()> {
        for (c, o) in cs {
            self.claim(ImportKind::Ctor, c, tc.name_of(*o).to_string(), owner)?;
        }
        Ok(())
    }
}

/// import した名前を種類ごとに [`Claims`] に登録し、import どうしの衝突を検査する(Diktor の `import_claims`)。
///
/// 同じ種類の同じ名前が別の宣言を指していれば、import エラーにする。
/// 同じ宣言を 2 回 import するのはエラーにしない。
/// 標準環境の型と同じ名前の型を束縛する import も、import エラーにする。
pub(crate) fn import_claims(tc: &Tc, binds: &[Bind]) -> R<Claims> {
    let mut seen: Claims = HashMap::default();
    for (x, e, loc, src) in binds {
        let mut c = Claimer {
            seen: std::mem::take(&mut seen),
            loc: *loc,
            src,
        };
        match e {
            PubEntry::File(target, _) => {
                if tc.std_type_name(x)
                    || tc
                        .intern_map
                        .get(x.as_str())
                        .is_some_and(|o| tc.std_class(*o))
                    || tc
                        .d
                        .unit_modules
                        .contains_key(&(super::decls::STD_UNIT, x.clone()))
                    || tc
                        .d
                        .builtin_ops
                        .iter()
                        .any(|(q, _)| q.strip_prefix(x).is_some_and(|rest| rest.starts_with('.')))
                {
                    return Err(Fail::Import(
                        *loc,
                        format!("ファイル別名 {x} は標準環境の名前と同じです"),
                    ));
                }
                for kind in [ImportKind::Type, ImportKind::Module, ImportKind::Class] {
                    c.claim(kind, x, format!("file:{target}"), "file")?;
                }
            }
            PubEntry::Value(_, g) => c.claim(ImportKind::Value, x, gref_key(g), "")?,
            PubEntry::Type(o, cs) => {
                c.claim_type(tc, x, *o)?;
                c.ctors(tc, cs, x)?;
            }
            PubEntry::Effect(o) => c.claim_type(tc, x, *o)?,
            PubEntry::Class(o, methods) => {
                let q = tc.name_of(*o).to_string();
                c.claim(ImportKind::Class, x, q.clone(), "")?;
                for (m, _) in methods {
                    let key = format!("m:{q}.{m}");
                    c.claim(ImportKind::Qual, &format!("{x}.{m}"), key, "class")?;
                }
            }
            PubEntry::Module(sm, members, _) => {
                c.claim(ImportKind::Module, x, sm.clone(), "")?;
                for (y, e) in members {
                    match e {
                        PubEntry::Type(o, cs) => {
                            // module と同名の型(コンパニオン型)は module 名で型として参照できるので、型の名前としても登録する。
                            if y == x {
                                c.claim_type(tc, x, *o)?;
                            }
                            c.ctors(tc, cs, y)?;
                        }
                        // キーは宣言ごとでなく修飾名ごとに作る。
                        // 1 個の module は同じ名前の値を 2 回以上宣言でき、それは衝突ではない。
                        PubEntry::Value(..) => {
                            let key = format!("v:{sm}.{y}");
                            c.claim(ImportKind::Qual, &format!("{x}.{y}"), key, "module")?;
                        }
                        _ => {}
                    }
                }
            }
        }
        seen = c.seen;
    }
    Ok(seen)
}

impl Tc {
    /// 単位の公開表を作る(Diktor の `public_table`)。
    pub(crate) fn public_table(&mut self, unit: UnitId, env: &Env, raw: &[Skel]) -> UnitTable {
        let entries = self.scan_public(unit, env, "", raw);
        let table = UnitTable {
            all: entries.iter().map(|(_, x, _)| x.clone()).collect(),
            modules: entries
                .iter()
                .filter(|(_, _, e)| matches!(e, Some(PubEntry::Module(..))))
                .map(|(_, x, _)| x.clone())
                .collect(),
            pubs: last_values(
                entries
                    .into_iter()
                    .filter_map(|(p, x, e)| match e {
                        Some(e) if p => Some((x, e)),
                        _ => None,
                    })
                    .collect(),
            ),
        };
        self.note_public_types(unit, &table.pubs);
        table
    }

    /// 公開表に含まれる型だけを対象にし、非公開のモジュールの中の名前は示さない。
    fn note_public_types(&mut self, unit: UnitId, entries: &[(String, PubEntry)]) {
        for (_, entry) in entries {
            match entry {
                PubEntry::Module(_, members, _) => self.note_public_types(unit, members),
                PubEntry::Type(o, _) => {
                    if let Some(&con) = self.d.abstract_types.get(o)
                        && !self.d.public_origins.contains_key(&con)
                    {
                        let name = format!("{}({})", self.display_of(*o), self.unit_path(unit));
                        self.d.public_origins.insert(con, name);
                    }
                }
                _ => {}
            }
        }
    }

    /// 骨組みを走査し、宣言した名前ごとに(`pub` の有無, 名前, 公開表の項目)を返す。
    ///
    /// `prefix` は内部名の接頭辞である。
    /// module の中では module の内部名に `.` を付けたもの(`%3.M.` など)で、トップレベルでは空である。
    /// 値の型が登録されていない束縛は、項目が `None` になる。
    fn scan_public(
        &mut self,
        unit: UnitId,
        env: &Env,
        prefix: &str,
        decls: &[Skel],
    ) -> Vec<(bool, String, Option<PubEntry>)> {
        let mut out = Vec::new();
        let ty_spell = |x: &str| {
            if prefix.is_empty() {
                mark_spelling(unit, x)
            } else {
                format!("{prefix}{x}")
            }
        };
        for d in decls {
            match &d.kind {
                SkelKind::Let(bs) => {
                    for b in bs {
                        for x in &b.names {
                            let g = GRef::Decl(b.id, format!("{prefix}{x}"));
                            let e = self
                                .top_types
                                .get(&g)
                                .map(|t| PubEntry::Value(t.ty, g.clone()));
                            out.push((b.is_pub, x.clone(), e));
                        }
                    }
                }
                SkelKind::Extern(p, name) => {
                    let g = GRef::Decl(d.id, format!("{prefix}{name}"));
                    let e = self
                        .top_types
                        .get(&g)
                        .map(|t| PubEntry::Value(t.ty, g.clone()));
                    out.push((*p, name.clone(), e));
                }
                SkelKind::Newtype(p, name, ctors) => {
                    // Diktor は `PType (intern …, ctors n)` と書いている。
                    // Diktor をビルドする OCaml の処理系は値コンストラクタ `PType` の引数を右から評価するので、newtype のコンストラクタが型より先に intern される。
                    // 同じ順序になるように、ここでもコンストラクタを先に intern する。
                    let cs: Vec<(String, Oid)> = ctors
                        .iter()
                        .map(|c| (c.clone(), self.intern(&mark_spelling(unit, c))))
                        .collect();
                    let o = self.intern(&ty_spell(name));
                    out.push((*p, name.clone(), Some(PubEntry::Type(o, cs))));
                }
                SkelKind::Type(p, name) => {
                    let o = self.intern(&ty_spell(name));
                    out.push((*p, name.clone(), Some(PubEntry::Type(o, Vec::new()))));
                }
                SkelKind::Effect(p, name) => {
                    let o = self.intern(&mark_spelling(unit, name));
                    out.push((*p, name.clone(), Some(PubEntry::Effect(o))));
                }
                SkelKind::Class(p, name, vals) => {
                    let cs = mark_spelling(unit, name);
                    let methods: Vec<(String, Ty)> = vals
                        .iter()
                        .filter_map(|v| {
                            env.values
                                .get(format!("{cs}.{v}").as_str())
                                .map(|t| (v.clone(), *t))
                        })
                        .collect();
                    let o = self.intern(&cs);
                    out.push((*p, name.clone(), Some(PubEntry::Class(o, methods))));
                }
                SkelKind::Module(p, m, body) => {
                    let sm = mark_spelling(unit, m);
                    let members = self.scan_public(unit, env, &format!("{sm}."), body);
                    let all = members.iter().map(|(_, x, _)| x.clone()).collect();
                    let pubs = members
                        .into_iter()
                        .filter_map(|(p, x, e)| match e {
                            Some(e) if p => Some((x, e)),
                            _ => None,
                        })
                        .collect();
                    out.push((*p, m.clone(), Some(PubEntry::Module(sm, pubs, all))));
                }
                SkelKind::Other => {}
            }
        }
        out
    }

    /// import 文の名前を import 先の公開表から探し、束縛する名前の並びを返す(Diktor の `resolve_import_names`)。
    ///
    /// 名前が公開されていないときと、その名前の宣言がないときは、それぞれのメッセージで import エラーにする。
    pub(crate) fn resolve_import_names(
        target: UnitId,
        tbl: &UnitTable,
        im: &ImportDecl,
    ) -> R<Vec<Bind>> {
        let src = &im.source;
        let mut out = Vec::new();
        let names = match &im.bindings {
            ImportBindings::FileAlias(x, loc) => {
                return Ok(vec![(
                    x.clone(),
                    PubEntry::File(target, tbl.pubs.clone()),
                    *loc,
                    src.clone(),
                )]);
            }
            ImportBindings::Names(ns) => ns,
        };
        for n in names {
            let fail = |msg: String| Err(Fail::Import(n.span, msg));
            let pick = |name: &str,
                        pubs: &[(String, PubEntry)],
                        declared: bool,
                        what: &str,
                        out: &mut Vec<Bind>|
             -> R<()> {
                let es: Vec<&PubEntry> = pubs
                    .iter()
                    .filter(|(y, _)| y == name)
                    .map(|(_, e)| e)
                    .collect();
                if es.is_empty() {
                    if declared {
                        return Err(Fail::Import(
                            n.span,
                            format!("{src} の {what} は公開されていません"),
                        ));
                    }
                    return Err(Fail::Import(
                        n.span,
                        format!("{src} に {what} という公開の宣言はありません"),
                    ));
                }
                for e in es {
                    out.push((name.to_string(), e.clone(), n.span, src.clone()));
                }
                Ok(())
            };
            match n.path.as_slice() {
                [x] => pick(x, &tbl.pubs, tbl.all.iter().any(|y| y == x), x, &mut out)?,
                [m, x] => {
                    // 同じ名前の module のブロックは、全部で 1 個の module である。
                    // すべてのブロックのメンバを、書いた順に並べて探す。
                    let mut found = false;
                    let mut ms: Vec<(String, PubEntry)> = Vec::new();
                    let mut declared = false;
                    for (y, e) in &tbl.pubs {
                        if let PubEntry::Module(_, b_ms, b_all) = e
                            && y == m
                        {
                            found = true;
                            ms.extend(b_ms.iter().filter(|(y, _)| y == x).cloned());
                            declared |= b_all.iter().any(|y| y == x);
                        }
                    }
                    if !found {
                        if tbl.modules.iter().any(|y| y == m) {
                            return fail(format!("{src} の {m} は公開されていません"));
                        }
                        if tbl.all.iter().any(|y| y == m) {
                            return fail(format!("{src} の {m} は module ではありません"));
                        }
                        return fail(format!("{src} に {m} という公開の宣言はありません"));
                    }
                    pick(x, &last_values(ms), declared, &format!("{m}.{x}"), &mut out)?;
                }
                _ => return super::bug("import の名前に含まれる . は 1 個まで"),
            }
        }
        Ok(out)
    }

    /// ファイルのトップレベルの宣言が、import した名前と衝突していないかを検査する(Diktor の `check_own_clashes`)。
    ///
    /// クラスのメソッドとして import された非修飾名は、同じ名前の値を宣言しても衝突にしない。
    /// ファイルの中の module の値(`pub` のないものも含む)と import したクラスのメソッド、ファイルの中のクラスのメソッドと import した module の公開の値が、同じ修飾名を持つことも拒否する。
    pub(crate) fn check_own_clashes(seen: &Claims, raw: &[Skel]) -> R<()> {
        let clash = |kind: ImportKind, name: &str| -> R<()> {
            match seen.get(&(kind, name.to_string())) {
                Some(_) => terr(format!("{name} は import した名前と同じです")),
                None => Ok(()),
            }
        };
        let clash_qual = |owner: &str, m: &str, x: &str| -> R<()> {
            match seen.get(&(ImportKind::Qual, format!("{m}.{x}"))) {
                Some((_, _, o)) if o == owner => qualified_clash(m, x),
                _ => Ok(()),
            }
        };
        let clash_ctors = |ctors: &[String]| -> R<()> {
            for c in ctors {
                if let Some((_, _, owner)) = seen.get(&(ImportKind::Ctor, c.clone())) {
                    return terr(format!(
                        "コンストラクタ {c} は import した型 {owner} のコンストラクタと同じ名前です"
                    ));
                }
            }
            Ok(())
        };
        for d in raw {
            let r = (|| -> R<()> {
                match &d.kind {
                    SkelKind::Let(bs) => {
                        for b in bs {
                            for x in &b.names {
                                clash(ImportKind::Value, x)?;
                            }
                        }
                    }
                    SkelKind::Extern(_, x) => clash(ImportKind::Value, x)?,
                    SkelKind::Newtype(_, n, cs) => {
                        clash(ImportKind::Type, n)?;
                        clash_ctors(cs)?;
                    }
                    SkelKind::Type(_, n) | SkelKind::Effect(_, n) => clash(ImportKind::Type, n)?,
                    SkelKind::Class(_, n, vals) => {
                        clash(ImportKind::Class, n)?;
                        for x in vals {
                            clash_qual("module", n, x)?;
                        }
                    }
                    SkelKind::Module(_, m, body) => {
                        clash(ImportKind::Module, m)?;
                        for b in body {
                            let r = match &b.kind {
                                SkelKind::Let(bs) => bs
                                    .iter()
                                    .flat_map(|b| &b.names)
                                    .try_for_each(|x| clash_qual("class", m, x)),
                                SkelKind::Extern(_, x) => clash_qual("class", m, x),
                                _ => Ok(()),
                            };
                            at(b.span, r)?;
                        }
                        for b in body {
                            if let SkelKind::Newtype(_, _, cs) = &b.kind {
                                clash_ctors(cs)?;
                            }
                        }
                    }
                    SkelKind::Other => {}
                }
                Ok(())
            })();
            at(d.span, r)?;
        }
        Ok(())
    }

    /// import した名前を単位のスコープに登録し、値の束縛を追加した環境を返す(Diktor の `apply_imports`)。
    pub(crate) fn apply_imports(&mut self, unit: UnitId, env: &Env, binds: &[Bind]) -> Env {
        let mut env = env.clone();
        for (x, e, _, _) in binds {
            match e {
                PubEntry::File(_, entries) => {
                    env = self.apply_qualified(unit, env, &format!("{x}."), entries);
                }
                PubEntry::Value(t, g) => env = self.add_top(&env, x, *t, g.clone()),
                PubEntry::Type(o, cs) => {
                    self.note_spelling(unit, *o, false, x);
                    let k = self.intern(x);
                    self.d.unit_synonyms.insert((unit, k), *o);
                    self.apply_ctors(unit, "", cs);
                }
                PubEntry::Effect(o) => {
                    self.note_spelling(unit, *o, false, x);
                    let k = self.intern(x);
                    self.d.unit_synonyms.insert((unit, k), *o);
                }
                PubEntry::Class(o, methods) => {
                    let q = self.name_of(*o).to_string();
                    self.note_spelling(unit, *o, true, x);
                    let k = self.intern(x);
                    self.d.unit_classes.insert((unit, k), *o);
                    for (m, t) in methods {
                        env = self.add_method(&env, &q, m, *t);
                    }
                }
                PubEntry::Module(sm, members, _) => {
                    self.d.unit_modules.insert((unit, x.clone()), sm.clone());
                    for (y, e) in members {
                        match e {
                            PubEntry::Value(t, g) => {
                                env = self.add_top(&env, &format!("{sm}.{y}"), *t, g.clone())
                            }
                            PubEntry::Type(o, cs) => {
                                // module と同名の型(コンパニオン型)は、module 名だけで型として参照できる。
                                if y == x {
                                    self.note_spelling(unit, *o, false, x);
                                    let k = self.intern(x);
                                    self.d.unit_synonyms.insert((unit, k), *o);
                                }
                                // 修飾名 `M.T` で参照できるのは、公開表に入った型だけである。
                                self.note_spelling(unit, *o, false, &format!("{x}.{y}"));
                                let k = self.intern(&format!("{x}.{y}"));
                                self.d.unit_synonyms.insert((unit, k), *o);
                                self.apply_ctors(unit, &format!("{x}."), cs);
                                self.apply_ctors(unit, "", cs);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        env
    }

    /// 別名で修飾した名前だけを登録する。値の参照先、型の内部名、辞書は
    /// ファイルに対して一つで、別名を付けるたびには作らない。
    fn apply_qualified(
        &mut self,
        unit: UnitId,
        mut env: Env,
        prefix: &str,
        entries: &[(String, PubEntry)],
    ) -> Env {
        for (x, e) in entries {
            let q = format!("{prefix}{x}");
            match e {
                PubEntry::Value(t, g) => {
                    self.note_file_name(unit, SpellingKind::Value, &q);
                    env = self.add_top(&env, &q, *t, g.clone());
                }
                PubEntry::Type(o, _) | PubEntry::Effect(o) => {
                    self.note_spelling(unit, *o, false, &q);
                    let k = self.intern(&q);
                    self.d.unit_synonyms.insert((unit, k), *o);
                    if let PubEntry::Type(_, cs) = e {
                        let is_row = self
                            .d
                            .aliases
                            .get(o)
                            .is_some_and(|a| a.al_kind.as_deref() == Some("EffectRow"));
                        self.note_file_name(
                            unit,
                            if is_row {
                                SpellingKind::Effect
                            } else {
                                SpellingKind::Type
                            },
                            &q,
                        );
                        for (c, _) in cs {
                            self.note_file_name(unit, SpellingKind::Ctor, &format!("{prefix}{c}"));
                        }
                        self.apply_ctors(unit, prefix, cs);
                    } else {
                        self.note_file_name(unit, SpellingKind::Effect, &q);
                        for (op, _) in self.d.effects[o].ef_ops.clone() {
                            self.note_file_name(
                                unit,
                                SpellingKind::Op,
                                &format!("{q}.{}", self.name_of(op)),
                            );
                        }
                    }
                }
                PubEntry::Class(o, methods) => {
                    self.note_file_name(unit, SpellingKind::Class, &q);
                    self.note_spelling(unit, *o, true, &q);
                    let k = self.intern(&q);
                    self.d.unit_classes.insert((unit, k), *o);
                    for (m, t) in methods {
                        self.note_file_name(unit, SpellingKind::Value, &format!("{q}.{m}"));
                        let g = GRef::Method(format!("{}.{m}", self.name_of(*o)));
                        env = self.add_top(&env, &format!("{q}.{m}"), *t, g);
                    }
                }
                PubEntry::Module(_, members, _) => {
                    for (y, e) in members {
                        if y == x
                            && let PubEntry::Type(o, _) = e
                        {
                            self.note_spelling(unit, *o, false, &q);
                            let k = self.intern(&q);
                            self.d.unit_synonyms.insert((unit, k), *o);
                        }
                    }
                    env = self.apply_qualified(unit, env, &format!("{q}."), members);
                }
                PubEntry::File(..) => unreachable!("ファイル別名は公開表に入らない"),
            }
        }
        env
    }

    fn apply_ctors(&mut self, unit: UnitId, prefix: &str, cs: &[(String, Oid)]) {
        for (c, o) in cs {
            let q = format!("{prefix}{c}");
            let key = (unit, self.intern(&q));
            if let Some(&other) = self.d.unit_ctors.get(&key)
                && other != *o
            {
                let mut cs = self
                    .d
                    .ambiguous_ctors
                    .get(&key)
                    .cloned()
                    .unwrap_or_else(|| vec![other]);
                if !cs.contains(o) {
                    cs.push(*o);
                    self.d.ambiguous_ctors.insert(key, cs);
                }
            } else {
                self.d.unit_ctors.insert(key, *o);
                if !prefix.is_empty()
                    && self
                        .d
                        .qualified_ctors
                        .get(&(unit, *o))
                        .is_none_or(|old| (q.len(), &q) < (old.len(), old))
                {
                    self.d.qualified_ctors.insert((unit, *o), q);
                }
            }
        }
    }
}
