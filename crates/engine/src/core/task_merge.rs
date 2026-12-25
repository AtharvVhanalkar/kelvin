use std::collections::BTreeMap;
use std::path::{Component, PathBuf};

use serde_json::json;

use super::{Call, DocId, Engine, Parked};
use crate::sexpr::{self, FormatMode};
use crate::vcs::three_way::{Clash, Take, merge_texts};

pub type Snapshot = BTreeMap<PathBuf, String>;

pub enum Prepared {
    Ready(Parked),
    Conflicts(Vec<(PathBuf, Clash)>),
    Unchanged,
}

pub fn snapshot(engine: &Engine) -> Result<Snapshot, String> {
    let design = engine.design();
    let mut files = Snapshot::new();
    for doc in design.documents() {
        if !matches!(doc, DocId::Board | DocId::Screen(_)) {
            continue;
        }
        let name = design.name(doc);
        let path = PathBuf::from(&name);
        if path.components().any(|part| !matches!(part, Component::Normal(_))) || design.dir.join(&path) != design.file(doc) {
            return Err(format!("Design file outside the project or invalid path: {name}"));
        }
        if files.insert(path, design.render(doc)).is_some() {
            return Err(format!("Duplicate design path: {name}"));
        }
    }
    Ok(files)
}

pub fn prepare(engine: &mut Engine, base: &Snapshot, proposed: &Snapshot, choices: &BTreeMap<PathBuf, Take>) -> Result<Prepared, String> {
    let ours = snapshot(engine)?;
    if !base.keys().eq(proposed.keys()) || !base.keys().eq(ours.keys()) {
        return Err("Task merge cannot add, remove or rename design files".into());
    }
    let mut conflicts = Vec::new();
    let mut merged = Snapshot::new();
    for (path, text) in base {
        if text == &proposed[path] {
            continue;
        }
        let joined = merge_texts(path, text, &ours[path], &proposed[path], choices.get(path).unwrap_or(&Take::default()))?;
        conflicts.extend(joined.clashes.into_iter().filter(|c| c.taken.is_none()).map(|c| (path.clone(), c)));
        if joined.text != ours[path] {
            merged.insert(path.clone(), joined.text);
        }
    }
    if !conflicts.is_empty() {
        return Ok(Prepared::Conflicts(conflicts));
    }
    if merged.is_empty() {
        return Ok(Prepared::Unchanged);
    }
    let mut calls = Vec::new();
    for (path, text) in &merged {
        let name = path.to_string_lossy().replace('\\', "/");
        let before = sexpr::parse(&ours[path]).map_err(|e| e.to_string())?;
        let root = sexpr::parse(text).map_err(|e| e.to_string())?;
        let old = items(&before, &ours[path])?;
        let new = items(&root, text)?;
        let removed: Vec<_> = old.keys().filter(|id| !new.contains_key(*id)).collect();
        if !removed.is_empty() {
            calls.push(Call { command: "item.delete".into(), args: json!({"ids":removed}) });
        }
        let mut added = BTreeMap::new();
        for (id, (start, item)) in new {
            match old.get(id) {
                None => { added.insert(start, item); }
                Some((_, previous)) if previous != &item => calls.push(Call { command: "item.replace".into(), args: json!({"id":id,"text":item}) }),
                _ => {}
            }
        }
        if !added.is_empty() {
            let added: Vec<_> = added.into_values().collect();
            let libs = root.child("lib_symbols").map_or("", |list| &text[list.span.clone()]);
            calls.push(Call { command: "item.add".into(), args: json!({"document":name,"text":format!("{libs}\n{}",added.join("\n"))}) });
        }
    }
    let mut draft = engine.begin_draft().map_err(|e| e.to_string())?;
    let result = engine.extend_draft(&mut draft, &calls).map_err(|e| e.to_string()).and_then(|_| snapshot(engine)).and_then(|actual| {
        for (path, before) in &ours {
            let expected = merged.get(path).unwrap_or(before);
            let Some(after) = actual.get(path) else { return Err(format!("Lost {}", path.display())) };
            if expected != after && sexpr::prettify(expected, FormatMode::Normal) != sexpr::prettify(after, FormatMode::Normal) {
                return Err(format!("Unsupported task changes in {}. The edited design differs from the merge.", path.display()));
            }
        }
        if actual.len() != ours.len() {
            return Err("Task merge cannot create sheets".into());
        }
        Ok(actual != ours)
    });
    match result {
        Ok(true) => Ok(Prepared::Ready(engine.park_draft(draft))),
        other => {
            engine.abort_draft(draft);
            other.map(|_| Prepared::Unchanged)
        }
    }
}

fn items<'a>(root: &sexpr::List<'a>, text: &'a str) -> Result<BTreeMap<&'a str, (usize, &'a str)>, String> {
    let mut items = BTreeMap::new();
    for list in root.children() {
        if let Some(id) = list.child("uuid").and_then(|uuid| uuid.atom(0))
            && items.insert(id.raw, (list.span.start, &text[list.span.clone()])).is_some()
        {
            return Err(format!("Duplicate item {}", id.raw));
        }
    }
    Ok(items)
}
