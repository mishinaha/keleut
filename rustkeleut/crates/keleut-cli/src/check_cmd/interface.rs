//! 公開表を人が読む一覧または JSON にする。標準エラーに出す診断は含めない。

use keleut_front::types::interface::{Interface, Parameter};
use serde_json::{Value, json};
use std::fmt::Write;

fn binders(ps: &[Parameter]) -> String {
    let parts: Vec<_> = ps.iter().map(Parameter::binder).collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("[{}]", parts.join(", "))
    }
}

fn parameters(ps: &[Parameter]) -> Vec<Value> {
    ps.iter()
        .map(|p| {
            json!({
                "name":p.name, "kind":p.kind, "constraints":p.constraints
            })
        })
        .collect()
}

fn as_json(api: &Interface) -> Value {
    let imports: Vec<_> = api
        .imports
        .iter()
        .map(|i| {
            json!({
                "source":i.source, "names":i.names, "alias":i.alias, "file":i.file, "location":i.location
            })
        })
        .collect();
    let exports: Vec<_> = api
        .exports
        .iter()
        .map(|e| {
            json!({
                "kind":e.kind, "name":e.name, "parameters":parameters(&e.parameters),
                "binders":binders(&e.parameters), "signature":e.signature,
                "location":e.location, "note":e.note
            })
        })
        .collect();
    let instances: Vec<_> = api
        .instances
        .iter()
        .map(|i| {
            json!({
                "class":i.class, "target":i.target, "parameters":parameters(&i.parameters),
                "location":i.location, "relation":i.relation
            })
        })
        .collect();
    let initialization: Vec<_> = api.initialization.iter().map(|i| json!({
        "file":i.file, "relation":i.relation, "has_initializer":i.has_initializer, "effects":i.effects
    })).collect();
    json!({"version":1, "imports":imports, "exports":exports, "instances":instances, "initialization":initialization})
}

pub(super) fn render(api: &Interface, json: bool) -> String {
    if json {
        return format!("{}\n", as_json(api));
    }
    let mut text = String::new();
    for i in &api.imports {
        if let Some(x) = &i.alias {
            writeln!(text, "import {:?} as {x}  // {}", i.source, i.file).unwrap();
            continue;
        }
        writeln!(
            text,
            "from {:?} import {{ {} }}  // {}",
            i.source,
            i.names.join(", "),
            i.file
        )
        .unwrap();
    }
    for e in &api.exports {
        let (kind, suffix) = match e.kind {
            "type EffectRow" => ("type", ": EffectRow"),
            "class" => ("type class", ""),
            k => (k, ""),
        };
        write!(text, "{kind} {}{}{suffix}", e.name, binders(&e.parameters)).unwrap();
        if let Some(t) = &e.signature {
            let sep = if kind == "type" { " = " } else { " : " };
            write!(text, "{sep}{t}").unwrap();
        }
        write!(text, "  // {}", e.location).unwrap();
        if let Some(note) = e.note {
            write!(text, "  {note}").unwrap();
        }
        text.push('\n');
    }
    for i in &api.instances {
        writeln!(
            text,
            "type instance{} {}[{}]  // {} {}",
            binders(&i.parameters),
            i.class,
            i.target,
            i.relation,
            i.location
        )
        .unwrap();
    }
    for i in &api.initialization {
        let effects = if i.has_initializer {
            format!("@ {{{}}}", i.effects.join(", "))
        } else {
            "なし".to_string()
        };
        writeln!(text, "// 初期化 {} {}  {effects}", i.relation, i.file).unwrap();
    }
    text
}
